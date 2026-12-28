//! `#3336` R14/R18: `<state>/docs/<set>/MANIFEST.json` — the read/merge/
//! write half T9 owns (plan D10, run 1 of 2). [`crate::docs::run_writing`]
//! is the only writer (R18: "by this subcommand only"); loading a
//! previous manifest is how a failed source's `fetched` is left exactly
//! as it was rather than reset (R18; R21's own "a failed run cannot
//! reset the age" — R21 itself is T11's, but the property it depends on
//! is built here).
//!
//! Distinct from [`crate::sources`] (R12/R13's compiled *input* — what to
//! fetch) and [`crate::source`] (R6's *changelog* resolution): this
//! module is the *output* record of what a writing run actually did.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One source's provenance record (§6.4's `sources` value shape). Every
/// field but `file` is optional: a source that has never once succeeded
/// carries no `sha256`, `bytes`, `http` or `fetched` at all — R18's own
/// text ("a failed fetch leaves [`fetched`] as it was (or absent)")
/// describes the whole record this way, not just the one field.
/// [`crate::docs::run_writing`] only ever inserts or overwrites an entry
/// here on a SUCCESSFUL fetch (an `Unchanged` classification still
/// counts — it is still a successful fetch, R18); on a failure the
/// previous entry, if any, is left completely untouched, which is what
/// makes "or absent" and "as it was" both true depending on whether one
/// existed before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceEntry {
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched: Option<String>,
}

/// §6.4's whole manifest shape — exactly these eight keys, in the
/// table's own order (`serde_json` preserves struct-declaration field
/// order on a `derive(Serialize)` type, the same discipline
/// [`crate::stamp::RawStampOut`] already follows, unlike
/// `serde_json::json!`'s alphabetical order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub run_at: String,
    pub set: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    pub generated_by: String,
    pub sources: BTreeMap<String, SourceEntry>,
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<String>,
    #[serde(default)]
    pub not_found: Vec<String>,
}

/// Every way [`load`] can fail to read a manifest that IS there — kept
/// distinct from "no file at this path", which is `Ok(None)`, not an
/// error (see [`load`]'s own doc for why the two must not collapse into
/// one another here).
#[derive(Debug, thiserror::Error)]
#[error("{path}: {message}")]
pub struct ManifestLoadError {
    pub path: PathBuf,
    pub message: String,
}

/// Reads the manifest at `path`. `Ok(None)` when no file exists there —
/// a set's first-ever writing run, or a set new to the sources file.
///
/// Any OTHER read or parse failure — permissions, a directory sitting at
/// that path, an extra or misshapen key `#[serde(deny_unknown_fields)]`
/// catches — is [`ManifestLoadError`] rather than folded into "absent".
/// This is deliberately STRICTER than `docs --check`'s own cached-body
/// classification (`crate::docs`'s `fetch_and_classify`, which folds a
/// genuine read error into "no cached file" because nothing downstream
/// of it ever writes): a caller here is about to WRITE a merged
/// manifest, and guessing "empty" at a manifest this function could not
/// actually read would silently discard every source's carried-forward
/// `fetched` value — exactly the failure R21 is written to guard against
/// ("a failed run cannot reset the age"), just reached from the write
/// side instead of a failed fetch. Control-integrity CI1: an inability
/// to evaluate the existing state is a deny, not a guess.
///
/// # Errors
///
/// See above.
pub fn load(path: &Path) -> Result<Option<Manifest>, ManifestLoadError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(ManifestLoadError {
                path: path.to_path_buf(),
                message: err.to_string(),
            });
        }
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|err| ManifestLoadError {
            path: path.to_path_buf(),
            message: err.to_string(),
        })
}

/// Writes `manifest` at `<dir>/MANIFEST.json` atomically — a temp file in
/// `dir`, then rename (R18) — matching [`crate::delta`]'s and
/// [`crate::stamp`]'s own `<name>.tmp-<pid>` idiom. The caller
/// (`docs::run_writing`) is responsible for calling this LAST, after
/// every body under `dir` this run touched has already been written
/// (R18: "written last"); this function only guarantees that its own
/// write is atomic, not when it runs relative to anything else.
///
/// # Errors
///
/// Returns a message describing a serialization, write or rename
/// failure; the caller maps it onto [`crate::docs::RunError`].
pub fn write(dir: &Path, manifest: &Manifest) -> Result<(), String> {
    let final_path = dir.join("MANIFEST.json");
    let tmp_path = dir.join(format!("MANIFEST.json.tmp-{}", std::process::id()));

    let bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|source| format!("serializing manifest: {source}"))?;
    fs::write(&tmp_path, &bytes)
        .map_err(|source| format!("writing {}: {source}", tmp_path.display()))?;
    if let Err(source) = fs::rename(&tmp_path, &final_path) {
        drop(fs::remove_file(&tmp_path));
        return Err(format!(
            "renaming {} to {}: {source}",
            tmp_path.display(),
            final_path.display()
        ));
    }
    Ok(())
}

// A minimal sanity check on this module's own read/write mechanics —
// the spec-derived acceptance suite (S-MAN-1, S-MAN-2) drives this
// through `docs::run_writing`'s public behaviour instead, in
// `libs/upstream-core/tests/docs_test.rs` (R26: a docs row that needs a
// fetcher is a library test at that layer, not this one).
#[cfg(test)]
mod tests {
    use super::{Manifest, SourceEntry, load, write};

    fn sample() -> Manifest {
        Manifest {
            run_at: "2026-09-20T00:00:00Z".to_string(),
            set: "claude-code".to_string(),
            purpose: Some("the harness".to_string()),
            generated_by: "puck upstream docs 0.1.0 — do not hand-edit".to_string(),
            sources: std::collections::BTreeMap::from([(
                "https://example.com/a.md".to_string(),
                SourceEntry {
                    file: "a.md".to_string(),
                    sha256: Some("abcd".to_string()),
                    bytes: Some(4),
                    http: Some(200),
                    fetched: Some("2026-09-20T00:00:00Z".to_string()),
                },
            )]),
            aliases: std::collections::BTreeMap::new(),
            index: None,
            not_found: Vec::new(),
        }
    }

    #[test]
    fn missing_file_loads_as_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(&dir.path().join("MANIFEST.json")).unwrap(), None);
    }

    #[test]
    fn write_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &sample()).unwrap();
        let loaded = load(&dir.path().join("MANIFEST.json")).unwrap();
        assert_eq!(loaded, Some(sample()));
    }

    #[test]
    fn an_unknown_top_level_key_is_a_load_error_not_absence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("MANIFEST.json");
        std::fs::write(&path, r#"{"run_at":"x","set":"a","generated_by":"g","sources":{},"aliases":{},"not_found":[],"unexpected":1}"#).unwrap();
        load(&path).unwrap_err();
    }

    #[test]
    fn a_directory_at_the_manifest_path_is_a_load_error_not_absence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("MANIFEST.json");
        std::fs::create_dir(&path).unwrap();
        load(&path).unwrap_err();
    }

    #[test]
    fn write_removes_no_stray_directory_entries() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &sample()).unwrap();
        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["MANIFEST.json"], "{entries:?}");
    }
}
