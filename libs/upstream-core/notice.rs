//! R4: the notice builder. Chooses exactly one of R4's six rules, in
//! order, and renders the one JSON object R3 defines.
//!
//! Every reason's text is built ONLY from bounded, already-computed
//! values (versions, a heading count, a status word, a resolved path) —
//! never from a changelog block's body text or a stamp's `note` field, so
//! S-NOTE-2's two canaries (`INJECTED-CANARY` in a block,
//! `NOTE-CANARY` in a stamp `note`) have no path into a rendered line by
//! construction, not by a check added afterward. Likewise
//! [`crate::version_probe::ProbeOutcome::Unparseable`] carries no data,
//! so there is nothing to echo even by accident (R2, S-VER-3).
//!
//! One value is the exception to "already-computed": since A3 (`#3971`) the
//! `ORIGIN` sentence echoes the stamp's recorded `acked_from.root`, which is
//! stamp-sourced text. It is passed through [`sanitize_echo`] (an
//! allowlist, a 160-char cap, and only if it is an absolute path) before it
//! reaches a line; the stamp's `note` still never does.
//!
//! `#3336` T11 appends R21's docs-staleness suffix to every reason [`build`]
//! sends to the terminal (`include_system_message == true`) — never to
//! `up-to-date` or `downgrade`, matching R21's own text and R3's "the
//! suffix rides only on a line already on the terminal" ruling. `sources`
//! is `None` when the compiled sources file itself failed to parse (a
//! build/deploy defect this hook must never let jam the notice, F14): the
//! suffix is simply absent, same as an unresolved `state_dir`.

use std::path::Path;

use chrono::Utc;

use crate::health;
use crate::source::{self, SourceStatus};
use crate::sources::SourcesFile;
use crate::stamp::{self, StampRead};
use crate::version::Version;
use crate::version_probe::{self, ProbeOutcome, UnavailableCause};

/// R4 rule 2's fixed remedy sentence, reused verbatim everywhere a
/// notice needs to explain that the live version could not be obtained
/// (rule 2 itself, and rule 1's fallback when the live version is
/// unknown) — one literal, not two independently-drifting phrasings.
const VERSION_REMEDY: &str = "claude must be on PATH for hooks; the puck plugin registers the drift hook (by hand: --claude-bin)";

/// What `build` needs to compute a notice — every field an ordinary,
/// injectable option (F21), never a test-only seam.
pub struct Inputs<'a> {
    pub stamp_path: &'a Path,
    pub harness_changelog_path: &'a Path,
    pub fallback_changelog_path: &'a Path,
    pub claude_bin: &'a Path,
    /// Wall-clock bound on the `--version` child; production passes
    /// [`version_probe::probe_timeout`].
    pub probe_timeout: std::time::Duration,
    /// Where `<state>/docs/<set>/MANIFEST.json` lives, for R21's health
    /// computation (`#3336` T11).
    pub state_dir: &'a Path,
    /// The compiled sources list, or `None` when it failed to parse —
    /// see this module's own doc for why that degrades to "no suffix"
    /// rather than a crash.
    pub sources: Option<&'a SourcesFile>,
}

/// One rendered notice: R4's chosen reason and its line, ready for R3's
/// JSON envelope.
pub struct Notice {
    pub reason: &'static str,
    pub line: String,
    /// R3: `up-to-date` and `downgrade` omit the `systemMessage` key.
    include_system_message: bool,
}

impl Notice {
    fn new(reason: &'static str, line: String, include_system_message: bool) -> Self {
        Self {
            reason,
            line,
            include_system_message,
        }
    }

    /// Renders R3's JSON object: `additionalContext` always carries the
    /// line; `systemMessage` carries the same line, or is omitted
    /// entirely (never `null`) for `up-to-date` and `downgrade`.
    #[must_use]
    pub fn render_json(&self) -> String {
        let mut hook_specific = serde_json::Map::new();
        hook_specific.insert(
            "hookEventName".to_string(),
            serde_json::Value::String("SessionStart".to_string()),
        );
        hook_specific.insert(
            "additionalContext".to_string(),
            serde_json::Value::String(self.line.clone()),
        );

        let mut top = serde_json::Map::new();
        top.insert(
            "hookSpecificOutput".to_string(),
            serde_json::Value::Object(hook_specific),
        );
        if self.include_system_message {
            top.insert(
                "systemMessage".to_string(),
                serde_json::Value::String(self.line.clone()),
            );
        }
        serde_json::Value::Object(top).to_string()
    }
}

/// Builds the notice R4 selects for the current state.
///
/// The version probe runs unconditionally, before any rule is applied —
/// R4 rule 1's own text says so explicitly ("the live version is
/// evaluated before this rule's text is rendered even though rule 2 is
/// ordered after it"). Only after that does rule matching proceed in R4's
/// stated order: 1 (stamp-unreadable) always checked first regardless of
/// the probe outcome; then, for a readable stamp (present or missing), 2
/// (version-unavailable / version-unparseable); then 3 (baseline-missing)
/// / 4 (downgrade) / 5 (drift) / 6 (up-to-date) once a live version is
/// known.
#[must_use]
pub fn build(inputs: &Inputs<'_>) -> Notice {
    let probe = version_probe::probe(inputs.claude_bin, inputs.probe_timeout);
    let stamp = stamp::read(inputs.stamp_path);
    let origin_sentence = match &stamp {
        StampRead::Present(present) => origin_sentence(present),
        StampRead::Missing | StampRead::Unreadable => None,
    };

    let mut notice = match stamp {
        StampRead::Unreadable => rule1_stamp_unreadable(inputs.stamp_path, &probe),
        StampRead::Missing => match probe {
            ProbeOutcome::Unavailable(cause) => rule2_unavailable(cause),
            ProbeOutcome::Unparseable => rule2_unparseable(),
            ProbeOutcome::Live(live) => rule3_baseline_missing(live),
        },
        StampRead::Present(present) => match probe {
            ProbeOutcome::Unavailable(cause) => rule2_unavailable(cause),
            ProbeOutcome::Unparseable => rule2_unparseable(),
            ProbeOutcome::Live(live) => {
                let reviewed = present.reviewed_version;
                if live < reviewed {
                    rule4_downgrade(live, reviewed)
                } else if live == reviewed {
                    let resolution = source::resolve(
                        inputs.harness_changelog_path,
                        inputs.fallback_changelog_path,
                        live,
                    );
                    rule6_up_to_date(live, resolution.status)
                } else {
                    let resolution = source::resolve(
                        inputs.harness_changelog_path,
                        inputs.fallback_changelog_path,
                        live,
                    );
                    let heading_count = resolution.selected.as_ref().map_or(0, |selected| {
                        selected.changelog.range(reviewed, live).blocks.len()
                    });
                    rule5_drift(live, reviewed, heading_count, resolution.status)
                }
            }
        },
    };

    // `#3336` T11, R21: the suffix rides only on a line R3 already sends
    // to the terminal — `include_system_message` is exactly that
    // condition (false only for `up-to-date` and `downgrade`). Decided
    // BEFORE the origin sentence below can force the terminal on, so R21
    // stays true: an ORIGIN sentence does not drag the docs suffix along.
    let docs_suffix_allowed = notice.include_system_message;

    // A3 (#3971): an ack not recorded as puck-plugin's is surfaced on every
    // reason, including the two that are otherwise model-only — the very
    // case it exists for is `up-to-date`, where nothing else would speak.
    if let Some(sentence) = origin_sentence {
        notice.line.push(' ');
        notice.line.push_str(&sentence);
        notice.include_system_message = true;
    }

    if docs_suffix_allowed && let Some(sources) = inputs.sources {
        let report = health::compute(&health::Inputs {
            state_dir: inputs.state_dir,
            sources,
            now: Utc::now(),
        });
        if let Some(suffix) = health::build_suffix(&report) {
            notice.line.push_str(&suffix);
        }
    }

    notice
}

/// Cap on any untrusted text echoed into a notice.
pub const ECHO_MAX_CHARS: usize = 160;

/// What a notice prints in place of a recorded root that is not an absolute
/// path.
const UNRECOGNISED_LOCATION: &str = "an unrecognised location";

/// The one sanitiser for text a notice echoes that it did not compute: an
/// allowlist `[A-Za-z0-9/._~@+ -]`, every other character (control, line
/// separator U+2028, bidi override, zero-width and the rest) becomes `?`,
/// capped at [`ECHO_MAX_CHARS`] characters. An allowlist, not a control
/// filter, because the set of invisible-but-meaningful characters is open.
#[must_use]
pub fn sanitize_echo(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "/._~@+ -".contains(c) {
                c
            } else {
                '?'
            }
        })
        .take(ECHO_MAX_CHARS)
        .collect()
}

/// The recorded root as a notice may print it: sanitised if it is an
/// absolute path, otherwise [`UNRECOGNISED_LOCATION`].
fn echo_root(root: &str) -> String {
    if std::path::Path::new(root).is_absolute() {
        sanitize_echo(root)
    } else {
        UNRECOGNISED_LOCATION.to_string()
    }
}

/// A3 (#3971): the sentence appended when the stamp's ack is not a recorded
/// puck-plugin ack. `None` only for a schema 2 ack recorded from puck-plugin.
/// Schema 1 records no origin and is reported as such, on purpose: sessions
/// still on an older `puck` write schema 1 from anywhere.
fn origin_sentence(stamp: &stamp::Stamp) -> Option<String> {
    let reviewed = stamp.reviewed_version;
    match &stamp.acked_from {
        Some(origin) if origin.is_puck_plugin => None,
        Some(origin) => {
            let place = match &origin.root {
                Some(root) => format!(
                    "from {}, which is not the puck source repository",
                    echo_root(root)
                ),
                None => "from outside any git repository".to_string(),
            };
            Some(format!(
                "ORIGIN reason=foreign-ack {reviewed} was acknowledged {place}, so it may not have been reviewed here. \
                 Re-review here, then run from the puck source repository: puck upstream ack {reviewed}"
            ))
        }
        None => Some(format!(
            "ORIGIN reason=ack-origin-unrecorded the ack of {reviewed} records no origin (an ack from an older puck), so it may not have been reviewed here. \
             Re-review here, then run from the puck source repository: puck upstream ack {reviewed}"
        )),
    }
}

/// R4 rule 1: `stamp-unreadable`.
fn rule1_stamp_unreadable(stamp_path: &Path, probe: &ProbeOutcome) -> Notice {
    let ack = match probe {
        ProbeOutcome::Live(live) => format!("puck upstream ack {live}"),
        ProbeOutcome::Unavailable(_) | ProbeOutcome::Unparseable => {
            format!("puck upstream ack <version>. {VERSION_REMEDY}")
        }
    };
    let line = format!(
        "CLAUDE CODE UPSTREAM: reason=stamp-unreadable stamp {} unreadable, an ack moves it aside. Run: {ack}",
        stamp_path.display()
    );
    Notice::new("stamp-unreadable", line, true)
}

/// R4 rule 2: `version-unavailable`.
fn rule2_unavailable(cause: UnavailableCause) -> Notice {
    let line =
        format!("CLAUDE CODE UPSTREAM: reason=version-unavailable cause={cause}. {VERSION_REMEDY}");
    Notice::new("version-unavailable", line, true)
}

/// R4 rule 2: `version-unparseable`.
fn rule2_unparseable() -> Notice {
    let line = format!(
        "CLAUDE CODE UPSTREAM: reason=version-unparseable output not a version triple. {VERSION_REMEDY}"
    );
    Notice::new("version-unparseable", line, true)
}

/// R4 rule 3: `baseline-missing`.
fn rule3_baseline_missing(live: Version) -> Notice {
    let line = format!(
        "CLAUDE CODE UPSTREAM: reason=baseline-missing no reviewed-version stamp found. Run: puck upstream ack {live}"
    );
    Notice::new("baseline-missing", line, true)
}

/// R4 rule 4: `downgrade` (model only — no `systemMessage`).
fn rule4_downgrade(live: Version, reviewed: Version) -> Notice {
    let line = format!(
        "CLAUDE CODE UPSTREAM: reason=downgrade installed {live}, reviewed {reviewed} is ahead. \
         Run: puck upstream ack {live} --rewind"
    );
    Notice::new("downgrade", line, false)
}

/// R4 rule 5: `drift`, exact template.
fn rule5_drift(
    live: Version,
    reviewed: Version,
    heading_count: usize,
    status: SourceStatus,
) -> Notice {
    let line = format!(
        "CLAUDE CODE UPSTREAM: reason=drift installed {live}, reviewed {reviewed}, \
         {heading_count} changelog heading(s) unreviewed, changelog={status}. \
         Run: puck upstream delta ; then: puck upstream ack {live}"
    );
    Notice::new("drift", line, true)
}

/// R4 rule 6: `up-to-date` (model only — no `systemMessage`), exact
/// template.
fn rule6_up_to_date(live: Version, status: SourceStatus) -> Notice {
    let line =
        format!("CLAUDE CODE UPSTREAM: reason=up-to-date {live} reviewed, changelog={status}");
    Notice::new("up-to-date", line, false)
}

#[cfg(test)]
mod tests {
    use super::{ECHO_MAX_CHARS, Inputs, build, echo_root, sanitize_echo};

    /// A3: the allowlist keeps `[A-Za-z0-9/._~@+ -]` and turns everything
    /// else into `?` — including the characters a control filter misses
    /// (U+2028 line separator, U+202E bidi override, U+200B zero-width).
    #[test]
    fn sanitize_echo_is_an_allowlist() {
        assert_eq!(
            sanitize_echo("/Users/a.b_c~d@e+f g-h"),
            "/Users/a.b_c~d@e+f g-h"
        );
        assert_eq!(sanitize_echo("/x\u{2028}y"), "/x?y");
        assert_eq!(sanitize_echo("/x\u{202E}y"), "/x?y");
        assert_eq!(sanitize_echo("/x\u{200B}y"), "/x?y");
        assert_eq!(sanitize_echo("/x\ny\u{7}z"), "/x?y?z");
        assert_eq!(sanitize_echo("/x:y`z\"w"), "/x?y?z?w");
    }

    #[test]
    fn sanitize_echo_caps_at_the_limit() {
        let out = sanitize_echo(&"a".repeat(ECHO_MAX_CHARS + 40));
        assert_eq!(out.chars().count(), ECHO_MAX_CHARS);
    }

    #[test]
    fn echo_root_requires_an_absolute_path() {
        assert_eq!(echo_root("/work/repo-a"), "/work/repo-a");
        assert_eq!(echo_root("work/repo-a"), "an unrecognised location");
        assert_eq!(echo_root(""), "an unrecognised location");
        assert_eq!(echo_root("\u{202E}/work"), "an unrecognised location");
    }

    fn write(dir: &std::path::Path, name: &str, contents: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, contents).unwrap();
        path
    }

    /// R3: `render_json` structure — `systemMessage` present and equal to
    /// `additionalContext` for a reason that carries it (`baseline-missing`
    /// here), absent entirely for one that does not (`up-to-date`).
    #[test]
    fn render_json_omits_system_message_only_where_r3_says_to() {
        let dir = tempfile::tempdir().unwrap();
        let stamp = dir.path().join("reviewed.json"); // absent -> baseline-missing
        let changelog = dir.path().join("changelog.md");
        let fallback = dir.path().join("fallback.md");
        let claude_bin = write(dir.path(), "claude", "#!/bin/sh\nprintf '2.1.274\\n'\n");
        let mut perms = std::fs::metadata(&claude_bin).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(&claude_bin, perms).unwrap();

        let notice = build(&Inputs {
            stamp_path: &stamp,
            harness_changelog_path: &changelog,
            fallback_changelog_path: &fallback,
            claude_bin: &claude_bin,
            probe_timeout: std::time::Duration::from_millis(
                super::version_probe::TEST_PROBE_TIMEOUT_MS.parse().unwrap(),
            ),
            state_dir: dir.path(),
            sources: None,
        });
        assert_eq!(notice.reason, "baseline-missing");
        let json: serde_json::Value = serde_json::from_str(&notice.render_json()).unwrap();
        assert_eq!(
            json["systemMessage"],
            json["hookSpecificOutput"]["additionalContext"]
        );
    }
}
