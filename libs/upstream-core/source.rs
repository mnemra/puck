//! R6: resolve the changelog source shared by `drift` and `delta` — the
//! harness changelog when it is current for the live version, else the
//! fallback changelog when IT is current, else whichever of the two
//! exists with the higher first heading, else neither. Neither this
//! function nor any caller of it fetches: both paths named here are read
//! from local disk only.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::changelog::Changelog;
use crate::version::Version;

/// R6's `changelog=` status word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    /// The harness changelog exists and its first heading is ≥ the live
    /// version.
    Ok,
    /// The harness changelog was not current; the fallback was, instead.
    Fallback,
    /// Neither source is current for the live version; the named one
    /// (whichever has the higher first heading) is used anyway.
    Behind(Version),
    /// Neither source exists (or neither has any heading at all).
    Missing,
}

impl fmt::Display for SourceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ok => write!(f, "ok"),
            Self::Fallback => write!(f, "fallback"),
            Self::Behind(top) => write!(f, "behind:{top}"),
            Self::Missing => write!(f, "missing"),
        }
    }
}

/// The changelog R6 selected, when one was.
pub struct SelectedChangelog {
    pub path: PathBuf,
    pub changelog: Changelog,
    /// The source file's raw bytes, read once at resolution time (`#3336`
    /// R8: `delta`'s provenance header hashes exactly these bytes — no
    /// second disk read, and no TOCTOU window between resolving the
    /// source and hashing it).
    pub bytes: Vec<u8>,
    /// The source file's mtime, captured at the same moment as `bytes`
    /// (R8's `modified=`).
    pub modified: SystemTime,
}

/// The result of resolving a changelog source (R6).
pub struct SourceResolution {
    pub status: SourceStatus,
    pub selected: Option<SelectedChangelog>,
}

/// Which of the two candidates the resolution picked, tracked separately
/// from `SourceStatus` so the final `(path, Changelog)` extraction below
/// has exactly one fallible step instead of re-deriving the choice from
/// the status enum (`Behind` alone doesn't say which side won).
enum Winner {
    Harness,
    Fallback,
    Neither,
}

/// Reads `path` as a changelog. Any I/O error (including "does not
/// exist") or a file with zero headings is treated identically — R6's
/// "exists" is read as "exists with a first heading to compare against
/// the live version"; a changelog file present on disk but carrying no
/// heading at all cannot answer "is its first heading ≥ live" any more
/// than a missing file can, so it is not a candidate.
///
/// Reads the raw bytes once (rather than `read_to_string`) so the same
/// bytes serve both the UTF-8 parse below and, when this source is the
/// one `delta` selects, R8's `sha256` — a second read of the same file
/// later would open a TOCTOU window between resolving the source and
/// hashing it, for no benefit.
fn load(path: &Path) -> Option<(PathBuf, Changelog, Vec<u8>, SystemTime)> {
    let bytes = fs::read(path).ok()?;
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let text = String::from_utf8(bytes.clone()).ok()?;
    let changelog = Changelog::parse(text);
    changelog.first_heading_version()?;
    Some((path.to_path_buf(), changelog, bytes, modified))
}

/// Resolves the changelog source for `live`, per R6, from the harness
/// changelog (`--changelog`, default `~/.claude/cache/changelog.md`) and
/// the fallback changelog (`<state>/docs/claude-code/CHANGELOG.md`).
#[must_use]
pub fn resolve(harness_path: &Path, fallback_path: &Path, live: Version) -> SourceResolution {
    let harness = load(harness_path);
    let fallback = load(fallback_path);

    let harness_top = harness
        .as_ref()
        .and_then(|(_, cl, _, _)| cl.first_heading_version());
    let fallback_top = fallback
        .as_ref()
        .and_then(|(_, cl, _, _)| cl.first_heading_version());

    let (status, winner) = if harness_top.is_some_and(|top| top >= live) {
        (SourceStatus::Ok, Winner::Harness)
    } else if fallback_top.is_some_and(|top| top >= live) {
        (SourceStatus::Fallback, Winner::Fallback)
    } else {
        match (harness_top, fallback_top) {
            (Some(h), Some(f)) if h >= f => (SourceStatus::Behind(h), Winner::Harness),
            (Some(_), Some(f)) => (SourceStatus::Behind(f), Winner::Fallback),
            (Some(h), None) => (SourceStatus::Behind(h), Winner::Harness),
            (None, Some(f)) => (SourceStatus::Behind(f), Winner::Fallback),
            (None, None) => (SourceStatus::Missing, Winner::Neither),
        }
    };

    let selected = match winner {
        Winner::Harness => harness.map(|(path, changelog, bytes, modified)| SelectedChangelog {
            path,
            changelog,
            bytes,
            modified,
        }),
        Winner::Fallback => fallback.map(|(path, changelog, bytes, modified)| SelectedChangelog {
            path,
            changelog,
            bytes,
            modified,
        }),
        Winner::Neither => None,
    };

    SourceResolution { status, selected }
}

#[cfg(test)]
mod tests {
    use super::{SourceStatus, resolve};
    use crate::version::Version;

    fn write(dir: &std::path::Path, name: &str, contents: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, contents).unwrap();
        path
    }

    /// R6, S-SRC-1: harness top ≥ live -> `ok`, harness path selected.
    #[test]
    fn s_src_1() {
        let dir = tempfile::tempdir().unwrap();
        let harness = write(dir.path(), "changelog.md", "## 2.1.274\n\n- a\n");
        let fallback = dir.path().join("fallback.md");
        let resolution = resolve(&harness, &fallback, Version::new(2, 1, 274));
        assert_eq!(resolution.status, SourceStatus::Ok);
        let selected = resolution.selected.expect("harness must be selected");
        assert_eq!(selected.path, harness);
    }

    /// R6, S-SRC-2: harness behind, fallback current -> `fallback`.
    #[test]
    fn s_src_2() {
        let dir = tempfile::tempdir().unwrap();
        let harness = write(dir.path(), "changelog.md", "## 2.1.273\n\n- a\n");
        let fallback = write(dir.path(), "fallback.md", "## 2.1.274\n\n- a\n");
        let resolution = resolve(&harness, &fallback, Version::new(2, 1, 274));
        assert_eq!(resolution.status, SourceStatus::Fallback);
        let selected = resolution.selected.expect("fallback must be selected");
        assert_eq!(selected.path, fallback);
    }

    /// R6, S-SRC-3: harness behind, no fallback -> `behind:<top>`, using
    /// the harness anyway.
    #[test]
    fn s_src_3() {
        let dir = tempfile::tempdir().unwrap();
        let harness = write(dir.path(), "changelog.md", "## 2.1.273\n\n- a\n");
        let fallback = dir.path().join("fallback.md");
        let resolution = resolve(&harness, &fallback, Version::new(2, 1, 274));
        assert_eq!(
            resolution.status,
            SourceStatus::Behind(Version::new(2, 1, 273))
        );
        let selected = resolution.selected.expect("harness must still be selected");
        assert_eq!(selected.path, harness);
    }

    /// R6, S-SRC-4: both absent -> `missing`, nothing selected.
    #[test]
    fn s_src_4() {
        let dir = tempfile::tempdir().unwrap();
        let harness = dir.path().join("changelog.md");
        let fallback = dir.path().join("fallback.md");
        let resolution = resolve(&harness, &fallback, Version::new(2, 1, 274));
        assert_eq!(resolution.status, SourceStatus::Missing);
        assert!(resolution.selected.is_none());
    }

    /// A changelog file that exists but holds zero headings behaves like
    /// an absent one — documented scope decision above `load`.
    #[test]
    fn a_headingless_file_behaves_like_absent() {
        let dir = tempfile::tempdir().unwrap();
        let harness = write(dir.path(), "changelog.md", "# Changelog\n\nnothing yet\n");
        let fallback = dir.path().join("fallback.md");
        let resolution = resolve(&harness, &fallback, Version::new(2, 1, 274));
        assert_eq!(resolution.status, SourceStatus::Missing);
    }

    #[test]
    fn display_words_match_r6() {
        assert_eq!(SourceStatus::Ok.to_string(), "ok");
        assert_eq!(SourceStatus::Fallback.to_string(), "fallback");
        assert_eq!(
            SourceStatus::Behind(Version::new(2, 1, 273)).to_string(),
            "behind:2.1.273"
        );
        assert_eq!(SourceStatus::Missing.to_string(), "missing");
    }
}
