//! `#3336` §6.2, R4 rule 1 / rule 3, R9/R10: the stamp reader and the
//! atomic stamp writer. The reader only ever needs to tell three things
//! apart: the stamp is absent (R4 rule 3, `baseline-missing`), present
//! but unreadable (R4 rule 1, `stamp-unreadable`: an extra key, a parse
//! failure, or a `reviewed_version` that is not a version triple), or
//! present and valid.
//!
//! `#3336` T6 adds [`write`] (R10): a temp file in the stamp's own
//! directory, then rename, with file mode `0600` and the directory at
//! `0700`. `ack` (`upstream_core::ack`) is the only caller — this module
//! does not itself decide *when* to write, only *how* (R10's "`ack` SHALL
//! be the only writer" is enforced by there being exactly one call site,
//! reviewed at T12, not by anything this function checks).

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::version::Version;

/// Exactly §6.2's field set. `#[serde(deny_unknown_fields)]` makes an
/// extra key a deserialize error, which `read` folds into
/// [`StampRead::Unreadable`] the same as any other parse failure (R4
/// rule 1). The three `Option` fields (`previous_version`, `session_id`,
/// `note`) accept either a JSON `null` or the key being absent entirely —
/// `#3336` T6 always writes all seven keys, but a reader that also
/// tolerates a missing optional key costs nothing and is not itself a
/// violation of "exactly these keys" (that clause guards against extra
/// keys; no scenario in this slice exercises a stamp missing one).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStamp {
    schema: u64,
    reviewed_version: String,
    #[serde(default)]
    previous_version: Option<String>,
    reviewed_at: String,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    note: Option<String>,
    binary_version: String,
    /// Schema 2's origin record (A3, #3971). Held as a raw value, with an
    /// absent key (`None`) told apart from an explicit `null`
    /// (`Some(Null)`): `read` requires it absent for schema 1 and a
    /// well-formed [`AckedFrom`] object for schema 2.
    #[serde(default, deserialize_with = "present_value")]
    acked_from: Option<serde_json::Value>,
}

fn present_value<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde_json::Value::deserialize(deserializer).map(Some)
}

/// Where an ack was run from (A3, #3971): the absolute git work-tree root
/// of the acking process's cwd, and whether that work tree is puck-plugin
/// by the SAME identity `drift` uses (never a directory name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AckedFrom {
    /// `None`: the cwd was not inside a git work tree. The key must be
    /// present (`null` is a value); a missing `root` is a malformed record,
    /// which `deserialize_with` makes an error where a bare `Option` would
    /// default to `None`.
    #[serde(deserialize_with = "key_required")]
    pub root: Option<String>,
    /// `false` also when the identity could not be decided — never true by
    /// default.
    pub is_puck_plugin: bool,
}

fn key_required<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer)
}

/// A validated stamp (§6.2), read successfully.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub schema: u64,
    pub reviewed_version: Version,
    pub previous_version: Option<Version>,
    pub reviewed_at: String,
    pub session_id: Option<String>,
    pub note: Option<String>,
    pub binary_version: String,
    /// `None` exactly when `schema` is 1 (origin unrecorded: a pre-#3971
    /// ack, or an older `puck` binary acking from anywhere); `Some` exactly
    /// when `schema` is 2.
    pub acked_from: Option<AckedFrom>,
}

/// The result of reading the stamp file (R4 rule 1 / rule 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StampRead {
    /// No file at the stamp path — R4 rule 3 (`baseline-missing`).
    Missing,
    /// The file exists but does not deserialize into exactly §6.2's
    /// shape, or its `reviewed_version` (or `previous_version`) is not a
    /// version triple — R4 rule 1 (`stamp-unreadable`).
    Unreadable,
    /// A fully valid stamp.
    Present(Stamp),
}

/// Reads the stamp at `path`.
///
/// Any I/O error other than "file does not exist" — permission denied, a
/// directory sitting at that path, and so on — is folded into
/// [`StampRead::Unreadable`] rather than propagated: the notice builder
/// has no separate channel to report an I/O error from a malformed
/// stamp, and R4 rule 1's remedy ("an ack moves it aside") is the right
/// advice either way.
#[must_use]
pub fn read(path: &Path) -> StampRead {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return StampRead::Missing,
        Err(_) => return StampRead::Unreadable,
    };

    let Ok(raw) = serde_json::from_slice::<RawStamp>(&bytes) else {
        return StampRead::Unreadable;
    };

    let Some(reviewed_version) = Version::parse_exact(&raw.reviewed_version) else {
        return StampRead::Unreadable;
    };
    let previous_version = match raw.previous_version.as_deref() {
        None => None,
        Some(text) => match Version::parse_exact(text) {
            Some(version) => Some(version),
            None => return StampRead::Unreadable,
        },
    };

    let acked_from = match (raw.schema, raw.acked_from) {
        (1, None) => None,
        (2, Some(value @ serde_json::Value::Object(_))) => {
            match serde_json::from_value::<AckedFrom>(value) {
                // "In puck-plugin" with no work-tree root is self-contradictory.
                Ok(origin) if origin.is_puck_plugin && origin.root.is_none() => {
                    return StampRead::Unreadable;
                }
                Ok(origin) => Some(origin),
                Err(_) => return StampRead::Unreadable,
            }
        }
        // Schema 1 carrying the key (even `null`), schema 2 without or with
        // a non-object one, or any other schema: not a shape this reader
        // knows.
        _ => return StampRead::Unreadable,
    };

    StampRead::Present(Stamp {
        schema: raw.schema,
        reviewed_version,
        previous_version,
        reviewed_at: raw.reviewed_at,
        session_id: raw.session_id,
        note: raw.note,
        binary_version: raw.binary_version,
        acked_from,
    })
}

/// §6.2's `schema` value as written: 2 since A3 (#3971). `read` accepts 1
/// (no `acked_from`) and 2 (`acked_from` required); any other value is
/// `stamp-unreadable`.
const SCHEMA_VERSION: u64 = 2;

/// What [`write`] needs to produce §6.2's eight keys. `reviewed_at` is
/// computed inside `write` itself (R10 gives it no caller-supplied
/// value) — the same "the domain layer reads its own wall clock" shape
/// [`crate::delta`]'s `format_mtime`/`sweep_stale_temp_files` already
/// use, rather than threading a clock through as a seam nothing needs to
/// substitute.
pub struct WriteInputs<'a> {
    pub reviewed_version: Version,
    /// What the stamp held before this write, or `None` when there was
    /// no readable prior stamp (R9: a fresh state, or an unreadable
    /// stamp moved aside and treated as absent).
    pub previous_version: Option<Version>,
    pub session_id: Option<&'a str>,
    pub note: Option<&'a str>,
    pub binary_version: &'a str,
    pub acked_from: AckedFrom,
}

/// Exactly §6.2's eight keys, in the table's own order (`serde_json`
/// preserves struct-declaration field order on a `derive(Serialize)`
/// type, unlike `serde_json::json!`'s alphabetical order).
#[derive(Serialize)]
struct RawStampOut<'a> {
    schema: u64,
    reviewed_version: String,
    previous_version: Option<String>,
    reviewed_at: String,
    session_id: Option<&'a str>,
    note: Option<&'a str>,
    binary_version: &'a str,
    acked_from: &'a AckedFrom,
}

/// Every way [`write`] can fail (R10's `stamp-unwritable`, exit 3).
#[derive(Debug, thiserror::Error)]
pub enum StampWriteError {
    #[error("{path}: {message}")]
    Unwritable { path: PathBuf, message: String },
}

impl StampWriteError {
    /// §6.5's reason id — the stamp writer has exactly one failure mode.
    #[must_use]
    pub fn reason_id(&self) -> &'static str {
        "stamp-unwritable"
    }

    /// §6.1's exit-code table: `3`, operational.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        3
    }

    #[must_use]
    pub fn stderr_line(&self) -> String {
        format!("{}: {self}", self.reason_id())
    }
}

/// Writes the stamp at `path` atomically (R10): creates its parent
/// directory at mode `0700`, writes a temp file at mode `0600` in that
/// same directory, then renames it onto `path`. On any failure the temp
/// file is removed before returning, so a failed write never leaves one
/// behind.
///
/// # Errors
///
/// Returns [`StampWriteError::Unwritable`] for a directory-creation,
/// permission, serialization, write or rename failure.
pub fn write(path: &Path, inputs: &WriteInputs<'_>) -> Result<(), StampWriteError> {
    write_inner(path, inputs, |_tmp_path| {})
}

/// [`write`]'s real body, taking a `before_rename` hook that runs after
/// the temp file is written (and mode-set) but before the rename is
/// attempted. Production code (`write`) passes a no-op; R10/S-ACK-8's
/// library test is the only caller that passes a real one, to observe —
/// from inside the call, at the layer a verb-level unreadable-stamp
/// rename-aside can't intercept — that the temp file exists before the
/// rename step runs (Warden M-B).
fn write_inner(
    path: &Path,
    inputs: &WriteInputs<'_>,
    before_rename: impl FnOnce(&Path),
) -> Result<(), StampWriteError> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let unwritable = |message: String| StampWriteError::Unwritable {
        path: path.to_path_buf(),
        message,
    };

    fs::create_dir_all(dir)
        .map_err(|source| unwritable(format!("creating {}: {source}", dir.display())))?;
    set_mode(dir, 0o700).map_err(|source| {
        unwritable(format!(
            "setting permissions on {}: {source}",
            dir.display()
        ))
    })?;

    let raw = RawStampOut {
        schema: SCHEMA_VERSION,
        reviewed_version: inputs.reviewed_version.to_string(),
        previous_version: inputs.previous_version.map(|v| v.to_string()),
        reviewed_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        session_id: inputs.session_id,
        note: inputs.note,
        binary_version: inputs.binary_version,
        acked_from: &inputs.acked_from,
    };
    let bytes = serde_json::to_vec_pretty(&raw)
        .map_err(|source| unwritable(format!("serializing stamp: {source}")))?;

    let tmp_path = dir.join(format!("reviewed.json.tmp-{}", std::process::id()));
    fs::write(&tmp_path, &bytes)
        .map_err(|source| unwritable(format!("writing {}: {source}", tmp_path.display())))?;
    if let Err(source) = set_mode(&tmp_path, 0o600) {
        drop(fs::remove_file(&tmp_path));
        return Err(unwritable(format!(
            "setting permissions on {}: {source}",
            tmp_path.display()
        )));
    }

    before_rename(&tmp_path);

    if let Err(source) = fs::rename(&tmp_path, path) {
        drop(fs::remove_file(&tmp_path));
        return Err(unwritable(format!(
            "renaming {} to {}: {source}",
            tmp_path.display(),
            path.display()
        )));
    }

    Ok(())
}

/// `chmod` idiom shared by the directory and the temp file — the same
/// small local helper [`crate::delta::set_private_mode`] carries for its
/// own single 0700 case; this one takes the mode as a parameter since
/// R10 needs two different values (`0700` on the directory, `0600` on
/// the file) rather than one.
fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(test)]
mod tests {
    // `write` (this module's own atomic writer) is deliberately NOT
    // brought into scope unqualified — the test helper immediately below
    // is already named `write` (a raw-bytes test fixture writer that
    // predates this task); every test of the real writer calls it as
    // `super::write(..)` instead, so neither shadows the other.
    use super::{AckedFrom, StampRead, StampWriteError, WriteInputs, read, write_inner};
    use crate::version::Version;

    fn write(dir: &std::path::Path, contents: &str) -> std::path::PathBuf {
        let path = dir.join("reviewed.json");
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn missing_file_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reviewed.json");
        assert_eq!(read(&path), StampRead::Missing);
    }

    #[test]
    fn valid_stamp_is_present() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            r#"{"schema":1,"reviewed_version":"2.1.274","previous_version":null,
               "reviewed_at":"2026-09-17T12:00:00Z","session_id":null,"note":null,
               "binary_version":"0.6.18"}"#,
        );
        let StampRead::Present(stamp) = read(&path) else {
            panic!("expected a present, valid stamp");
        };
        assert_eq!(stamp.reviewed_version, Version::new(2, 1, 274));
        assert_eq!(stamp.previous_version, None);
        assert_eq!(stamp.schema, 1);
        assert_eq!(stamp.acked_from, None, "schema 1 records no origin");
    }

    const S2_PREFIX: &str = r#""reviewed_version":"2.1.274","previous_version":null,
        "reviewed_at":"2026-09-17T12:00:00Z","session_id":null,"note":null,
        "binary_version":"0.7.16""#;

    /// A3: a schema 2 stamp with a well-formed `acked_from` reads back with it.
    #[test]
    fn schema_2_with_acked_from_is_present() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            &format!(
                r#"{{"schema":2,{S2_PREFIX},"acked_from":{{"root":"/x/repo-a","is_puck_plugin":false}}}}"#
            ),
        );
        let StampRead::Present(stamp) = read(&path) else {
            panic!("expected a present stamp");
        };
        assert_eq!(
            stamp.acked_from,
            Some(AckedFrom {
                root: Some("/x/repo-a".to_string()),
                is_puck_plugin: false
            })
        );
    }

    /// A3: `root: null` (an ack from outside any git work tree) is valid.
    #[test]
    fn schema_2_with_null_root_is_present() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            &format!(
                r#"{{"schema":2,{S2_PREFIX},"acked_from":{{"root":null,"is_puck_plugin":false}}}}"#
            ),
        );
        assert!(matches!(read(&path), StampRead::Present(_)));
    }

    /// A3: every malformed schema 2 `acked_from` is unreadable — absent,
    /// `null`, not an object, a missing or extra inner key, a wrong type.
    #[test]
    fn schema_2_with_missing_or_malformed_acked_from_is_unreadable() {
        let cases = [
            String::new(),
            r#","acked_from":null"#.to_string(),
            r#","acked_from":"x""#.to_string(),
            r#","acked_from":{"root":"/x"}"#.to_string(),
            r#","acked_from":{"is_puck_plugin":true}"#.to_string(),
            r#","acked_from":{"root":"/x","is_puck_plugin":"yes"}"#.to_string(),
            r#","acked_from":{"root":7,"is_puck_plugin":true}"#.to_string(),
            r#","acked_from":{"root":"/x","is_puck_plugin":true,"extra":1}"#.to_string(),
        ];
        for tail in cases {
            let dir = tempfile::tempdir().unwrap();
            let path = write(dir.path(), &format!(r#"{{"schema":2,{S2_PREFIX}{tail}}}"#));
            assert_eq!(read(&path), StampRead::Unreadable, "tail: {tail}");
        }
    }

    /// A3: the extra-key strictness holds on schema 2 too, and schema 1
    /// carrying `acked_from`, or an unknown schema, is unreadable.
    #[test]
    fn schema_2_extra_key_and_foreign_schemas_are_unreadable() {
        let good = r#","acked_from":{"root":"/x","is_puck_plugin":true}"#;
        let cases = [
            format!(r#"{{"schema":2,{S2_PREFIX}{good},"foo":1}}"#),
            format!(r#"{{"schema":1,{S2_PREFIX}{good}}}"#),
            format!(r#"{{"schema":3,{S2_PREFIX}{good}}}"#),
            format!(r#"{{"schema":0,{S2_PREFIX}}}"#),
        ];
        for body in cases {
            let dir = tempfile::tempdir().unwrap();
            let path = write(dir.path(), &body);
            assert_eq!(read(&path), StampRead::Unreadable, "body: {body}");
        }
    }

    /// A3 (L2): schema 1 with an explicit `"acked_from": null` is not the
    /// schema 1 shape (the key is absent there) — unreadable.
    #[test]
    fn schema_1_with_null_acked_from_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            &format!(r#"{{"schema":1,{S2_PREFIX},"acked_from":null}}"#),
        );
        assert_eq!(read(&path), StampRead::Unreadable);
    }

    /// A3 (L3): `is_puck_plugin: true` with a `null` root contradicts
    /// itself — unreadable, not silently trusted as a puck-plugin ack.
    #[test]
    fn schema_2_puck_plugin_true_with_null_root_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            &format!(
                r#"{{"schema":2,{S2_PREFIX},"acked_from":{{"root":null,"is_puck_plugin":true}}}}"#
            ),
        );
        assert_eq!(read(&path), StampRead::Unreadable);
    }

    /// R4 rule 1, S-REAS-1: an extra key makes the stamp unreadable.
    #[test]
    fn extra_key_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            r#"{"schema":1,"reviewed_version":"2.1.274","previous_version":null,
               "reviewed_at":"2026-09-17T12:00:00Z","session_id":null,"note":null,
               "binary_version":"0.6.18","foo":1}"#,
        );
        assert_eq!(read(&path), StampRead::Unreadable);
    }

    /// R4 rule 1: `reviewed_version` not a triple is unreadable.
    #[test]
    fn non_triple_reviewed_version_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            r#"{"schema":1,"reviewed_version":"not-a-version","previous_version":null,
               "reviewed_at":"2026-09-17T12:00:00Z","session_id":null,"note":null,
               "binary_version":"0.6.18"}"#,
        );
        assert_eq!(read(&path), StampRead::Unreadable);
    }

    #[test]
    fn malformed_json_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), "not json at all");
        assert_eq!(read(&path), StampRead::Unreadable);
    }

    #[test]
    fn a_directory_at_the_stamp_path_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reviewed.json");
        std::fs::create_dir(&path).unwrap();
        assert_eq!(read(&path), StampRead::Unreadable);
    }

    /// R10: a fresh write round-trips through [`read`] with every field
    /// intact, at mode `0600` on the file and `0700` on its directory.
    #[test]
    fn write_then_read_round_trips() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/reviewed.json");
        let inputs = WriteInputs {
            reviewed_version: Version::new(2, 1, 274),
            previous_version: Some(Version::new(2, 1, 272)),
            session_id: Some("sess-123"),
            note: Some("filed #3700"),
            binary_version: "puck 0.1.0",
            acked_from: AckedFrom {
                root: Some("/work/puck-plugin".to_string()),
                is_puck_plugin: true,
            },
        };
        super::write(&path, &inputs).unwrap();

        let StampRead::Present(stamp) = read(&path) else {
            panic!("a freshly written stamp must read back as Present");
        };
        assert_eq!(stamp.reviewed_version, Version::new(2, 1, 274));
        assert_eq!(stamp.previous_version, Some(Version::new(2, 1, 272)));
        assert_eq!(stamp.session_id.as_deref(), Some("sess-123"));
        assert_eq!(stamp.note.as_deref(), Some("filed #3700"));
        assert_eq!(stamp.binary_version, "puck 0.1.0");
        assert_eq!(stamp.schema, 2);
        assert_eq!(
            stamp.acked_from,
            Some(AckedFrom {
                root: Some("/work/puck-plugin".to_string()),
                is_puck_plugin: true,
            })
        );

        let file_mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(file_mode, 0o600, "{file_mode:o}");
        let dir_mode = std::fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700, "{dir_mode:o}");
    }

    /// R10, S-ACK-8: with a **directory** sitting at the target path, the
    /// temp file is observed (via the hook) to exist before the rename is
    /// attempted; the rename then fails against the directory, `write`
    /// returns `Unwritable`, and no `.tmp` entry remains afterwards. This
    /// is a library test of `write_inner` directly — the verb-level path
    /// (a directory named `reviewed.json` is R4-rule-1 unreadable and
    /// takes `ack`'s rename-aside branch before ever reaching this
    /// function) is exercised separately, at `ack` level.
    #[test]
    fn s_ack_8() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reviewed.json");
        std::fs::create_dir(&path).unwrap();

        let mut observed_tmp_exists = false;
        let inputs = WriteInputs {
            reviewed_version: Version::new(2, 1, 274),
            previous_version: None,
            session_id: None,
            note: None,
            binary_version: "puck 0.1.0",
            acked_from: AckedFrom {
                root: None,
                is_puck_plugin: false,
            },
        };
        let result = write_inner(&path, &inputs, |tmp_path| {
            observed_tmp_exists = tmp_path.exists();
        });

        assert!(
            observed_tmp_exists,
            "the temp file must exist before the rename is attempted"
        );
        assert!(
            matches!(result, Err(StampWriteError::Unwritable { .. })),
            "{result:?}"
        );

        let remaining_tmp: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(std::result::Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(
            remaining_tmp.is_empty(),
            "no temp file may remain: {remaining_tmp:?}"
        );
    }
}
