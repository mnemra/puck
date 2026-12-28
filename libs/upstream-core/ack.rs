//! `#3336` R9: `ack` — validate the version, bound it at the live
//! version, enforce the `--rewind` guard, move an unparseable stamp
//! aside and proceed, write the fresh stamp via [`crate::stamp::write`],
//! then delete every acknowledged `<state>/delta/*.md` file (R9's own
//! scope: `<to>` at or below the acked version, never a temp file or a
//! higher range).
//!
//! The ack records a version; per F11/R9 it is deliberately **not**
//! bound to any hash of what was read, and nothing here — including this
//! module's own doc comments and the CLI help text `cmd/puck/upstream.rs`
//! attaches to `ack`'s arguments — describes it as proof that anything
//! was read (R9's own closing sentence; `V-Honesty`).

use std::fs;
use std::path::{Path, PathBuf};

use crate::stamp::{self, AckedFrom, StampRead, StampWriteError, WriteInputs};
use crate::version::Version;
use crate::version_probe::{self, ProbeOutcome};

/// R9's `--note` cap, in bytes (not characters — `str::len()` is already
/// a byte count, matching "at most 200 bytes" literally).
const MAX_NOTE_BYTES: usize = 200;

/// Every way `ack` can refuse or fail. One variant per §6.5 reason id
/// this verb owns (`version-unparseable`, `version-ahead-of-live`,
/// `version-unavailable`, `rewind-required`, `stamp-unwritable`), plus
/// the note-length refusal, which — like `delta`'s own unlisted usage
/// refusals — the closed table gives no reason id, so
/// [`AckError::reason_id`] returns `None` for it.
#[derive(Debug, thiserror::Error)]
pub enum AckError {
    #[error("'{input}' is not a MAJOR.MINOR.PATCH version")]
    VersionUnparseable { input: String },

    #[error("--note must be at most {MAX_NOTE_BYTES} bytes, was {bytes}")]
    NoteTooLong { bytes: usize },

    #[error("{version} is ahead of the live version {live}")]
    VersionAheadOfLive { version: Version, live: Version },

    #[error("the live version could not be obtained ({detail})")]
    VersionUnavailable { detail: String },

    #[error("{version} is behind the recorded {recorded}; pass --rewind to override")]
    RewindRequired { version: Version, recorded: Version },

    #[error(transparent)]
    StampUnwritable(#[from] StampWriteError),
}

impl AckError {
    /// §6.5's reason id, where the table gives `ack` one. `None` for the
    /// note-length refusal — the closed table names no id for it (the
    /// same shape as `delta`'s `FromRequired`/`RangeNotBeforeTo`).
    #[must_use]
    pub fn reason_id(&self) -> Option<&'static str> {
        match self {
            Self::VersionUnparseable { .. } => Some("version-unparseable"),
            Self::NoteTooLong { .. } => None,
            Self::VersionAheadOfLive { .. } => Some("version-ahead-of-live"),
            Self::VersionUnavailable { .. } => Some("version-unavailable"),
            Self::RewindRequired { .. } => Some("rewind-required"),
            Self::StampUnwritable(inner) => Some(inner.reason_id()),
        }
    }

    /// §6.1's exit-code table: `2` (usage) for the two input-validation
    /// refusals, `1` (judgment) for the ahead-of-live and rewind cases,
    /// `3` (operational) for the two that can't be evaluated or written.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::VersionUnparseable { .. } | Self::NoteTooLong { .. } => 2,
            Self::VersionAheadOfLive { .. } | Self::RewindRequired { .. } => 1,
            Self::VersionUnavailable { .. } => 3,
            Self::StampUnwritable(inner) => inner.exit_code(),
        }
    }

    /// `<reason-id>: <message>` where a reason id exists, matching
    /// `DeltaError::stderr_line`'s convention; the bare message where R9
    /// names none.
    #[must_use]
    pub fn stderr_line(&self) -> String {
        match self.reason_id() {
            Some(id) => format!("{id}: {self}"),
            None => self.to_string(),
        }
    }
}

/// What `ack` needs to run, every field an ordinary, injectable option
/// (F21) — mirrors [`crate::delta::Inputs`]'s shape. `version` is the
/// raw CLI text rather than a pre-parsed [`Version`]: R9 wants
/// `version-unparseable` as this module's own reason id, which a clap
/// `value_parser` rejection can't carry (`cmd/puck/upstream.rs` passes
/// the argument through unparsed for exactly that reason).
pub struct Inputs<'a> {
    pub stamp_path: &'a Path,
    /// `<state>/delta/` — read to find files to delete; never created if
    /// absent (nothing to delete then).
    pub delta_dir: &'a Path,
    pub claude_bin: &'a Path,
    /// Wall-clock bound on the `--version` child.
    pub probe_timeout: std::time::Duration,
    pub version: &'a str,
    pub rewind: bool,
    pub note: Option<&'a str>,
    pub session_id: Option<&'a str>,
    pub binary_version: &'a str,
    /// Where this ack runs from (A3, #3971). Decided by the caller, which
    /// owns the puck-plugin identity check; recorded, never used to refuse.
    pub acked_from: AckedFrom,
}

/// A completed `ack`.
pub struct Outcome {
    pub reviewed_version: Version,
    pub previous_version: Option<Version>,
    /// Where an unreadable stamp was moved aside, when one was (R9: "an
    /// ack moves it aside... saying so on stderr" — the message itself
    /// is `cmd/puck/upstream.rs`'s to print).
    pub moved_unreadable_stamp: Option<PathBuf>,
    /// Every `<state>/delta/*.md` file this ack deleted.
    pub deleted_delta_files: Vec<PathBuf>,
}

/// Runs `ack` per R9/R10.
///
/// # Errors
///
/// Returns [`AckError`] for every refusal or failure R9 names — see the
/// variant docs. Every *refusal* condition (a bad version, a too-long
/// note, ahead-of-live, rewind-required) is checked before any mutation.
/// One failure mode still lands mid-sequence: if
/// [`move_unreadable_stamp_aside`] succeeds but the following
/// [`stamp::write`] then fails, the old stamp is already moved aside and
/// no new one is written — nothing is destroyed (the moved copy still
/// holds the original bytes) and the next `drift` reads
/// `baseline-missing`, itself a state with a way out, but this is not
/// "no mutation on any error path."
pub fn run(inputs: &Inputs<'_>) -> Result<Outcome, AckError> {
    let version =
        Version::parse_exact(inputs.version).ok_or_else(|| AckError::VersionUnparseable {
            input: inputs.version.to_string(),
        })?;

    if let Some(note) = inputs.note
        && note.len() > MAX_NOTE_BYTES
    {
        return Err(AckError::NoteTooLong { bytes: note.len() });
    }

    let live = probe_live_version(inputs.claude_bin, inputs.probe_timeout)?;
    if version > live {
        return Err(AckError::VersionAheadOfLive { version, live });
    }

    let stamp = stamp::read(inputs.stamp_path);
    let (previous_version, stamp_is_unreadable) = match &stamp {
        StampRead::Missing => (None, false),
        StampRead::Unreadable => (None, true),
        StampRead::Present(present) => {
            if version < present.reviewed_version && !inputs.rewind {
                return Err(AckError::RewindRequired {
                    version,
                    recorded: present.reviewed_version,
                });
            }
            (Some(present.reviewed_version), false)
        }
    };

    // Every check above is read-only. From here on `ack` mutates the
    // filesystem, and does so only because every refusal condition R9
    // names has already been ruled out.
    let moved_unreadable_stamp = if stamp_is_unreadable {
        Some(move_unreadable_stamp_aside(inputs.stamp_path)?)
    } else {
        None
    };

    let write_inputs = WriteInputs {
        reviewed_version: version,
        previous_version,
        session_id: inputs.session_id,
        note: inputs.note,
        binary_version: inputs.binary_version,
        acked_from: inputs.acked_from.clone(),
    };
    stamp::write(inputs.stamp_path, &write_inputs)?;

    let deleted_delta_files = delete_acknowledged_delta_files(inputs.delta_dir, version);

    Ok(Outcome {
        reviewed_version: version,
        previous_version,
        moved_unreadable_stamp,
        deleted_delta_files,
    })
}

/// R2-shaped probe, collapsed to `ack`'s own two outcomes: `ack` names no
/// reason id for "the live version's output didn't parse" distinct from
/// "the probe couldn't run at all" (§6.5 gives `ack` only
/// `version-unavailable`, unlike `drift`'s separate
/// `version-unparseable` rule) — the same collapse
/// `delta::probe_live_version` already performs for its own `--to`
/// default, kept here as its own small copy rather than a shared
/// abstraction (two call sites, not yet a third).
fn probe_live_version(
    claude_bin: &Path,
    timeout: std::time::Duration,
) -> Result<Version, AckError> {
    match version_probe::probe(claude_bin, timeout) {
        ProbeOutcome::Live(v) => Ok(v),
        ProbeOutcome::Unavailable(cause) => Err(AckError::VersionUnavailable {
            detail: cause.to_string(),
        }),
        ProbeOutcome::Unparseable => Err(AckError::VersionUnavailable {
            detail: "output not a version triple".to_string(),
        }),
    }
}

/// R9: renames the unreadable stamp to `reviewed.json.unreadable-<UTC
/// timestamp>` in the same directory. The timestamp is basic ISO-8601
/// (`%Y%m%dT%H%M%SZ`, no colons) rather than the `reviewed_at`/`modified=`
/// field's extended form (`to_rfc3339_opts` with `:` separators) — R9
/// names no exact format, and a colon-free suffix is unconditionally
/// filesystem-safe rather than merely usually so.
fn move_unreadable_stamp_aside(stamp_path: &Path) -> Result<PathBuf, AckError> {
    let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let mut file_name = stamp_path.file_name().unwrap_or_default().to_os_string();
    file_name.push(format!(".unreadable-{timestamp}"));
    let dest = stamp_path.with_file_name(file_name);

    fs::rename(stamp_path, &dest).map_err(|source| {
        AckError::StampUnwritable(StampWriteError::Unwritable {
            path: stamp_path.to_path_buf(),
            message: format!(
                "moving unreadable stamp aside to {}: {source}",
                dest.display()
            ),
        })
    })?;
    Ok(dest)
}

/// R9: deletes every `<delta_dir>/<from>-to-<to>.md` whose `<to>` is at
/// or below `acked`, and no other file. Best-effort — an absent
/// `delta_dir` (nothing acknowledged yet) is not an error, and a
/// per-file deletion failure is skipped rather than aborting the rest:
/// `ack`'s durable side effect (the stamp) has already succeeded by the
/// time this runs, and §6.5 names no reason id for a cleanup failure
/// here the way it does for the write itself.
fn delete_acknowledged_delta_files(delta_dir: &Path, acked: Version) -> Vec<PathBuf> {
    let mut deleted = Vec::new();
    let Ok(entries) = fs::read_dir(delta_dir) else {
        return deleted;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let Some(to) = parse_delta_to_version(&name) else {
            continue;
        };
        if to <= acked && fs::remove_file(entry.path()).is_ok() {
            deleted.push(entry.path());
        }
    }
    deleted
}

/// Parses a delta file name of the exact shape `delta::run` writes
/// (`<from>-to-<to>.md`) and returns its `<to>` version, or `None` for
/// anything else — a temp file (`*.tmp-*`), a higher-range file with a
/// different suffix, or any name that doesn't split cleanly. Both halves
/// are validated as version triples (not just the `<to>` half) so a
/// look-alike name that happens to end in a parseable `<to>` but has a
/// garbage `<from>` is left alone rather than deleted.
fn parse_delta_to_version(name: &str) -> Option<Version> {
    let stem = name.strip_suffix(".md")?;
    let (from, to) = stem.split_once("-to-")?;
    Version::parse_exact(from)?;
    Version::parse_exact(to)
}

#[cfg(test)]
mod tests {
    use super::parse_delta_to_version;
    use crate::version::Version;

    #[test]
    fn parse_delta_to_version_matches_delta_shaped_names() {
        assert_eq!(
            parse_delta_to_version("2.1.272-to-2.1.274.md"),
            Some(Version::new(2, 1, 274))
        );
    }

    #[test]
    fn parse_delta_to_version_rejects_non_delta_names() {
        assert_eq!(parse_delta_to_version("z.tmp-9"), None);
        assert_eq!(
            parse_delta_to_version("2.1.272-to-2.1.274.md.tmp-123"),
            None,
            "a temp file for a delta write must not parse as a finished delta file"
        );
        assert_eq!(parse_delta_to_version("MANIFEST.json"), None);
        assert_eq!(
            parse_delta_to_version("garbage-to-2.1.274.md"),
            None,
            "the <from> half must also be a version triple"
        );
    }
}
