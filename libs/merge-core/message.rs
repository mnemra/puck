//! R22–R24 — the commit message. `--message-file` is the ONLY input; there
//! is no fallback to an untracked `MERGE_MESSAGE` (R22 — that file is
//! ordinary dirt under R19's worktree-clean check, same as any other
//! untracked file). This module owns reading the file, the exact R23
//! cleanup transform, and the task-number scan R24 shares with the
//! `--as-is`/single-commit path.

use std::path::Path;

use crate::error::MergeError;

/// Reads `path` and applies R23's cleanup: strip leading blank lines and
/// trailing whitespace, append exactly one trailing newline. Lines
/// beginning with `#` are PRESERVED — this differs from `git commit -F`'s
/// default comment-stripping, because `#NNNN` at column 0 is the task
/// number this repo's convention puts there.
///
/// # Errors
///
/// [`MergeError::MessageUnreadable`] if the file can't be read.
/// [`MergeError::MessageEmptySubject`] if the cleaned subject is empty.
pub fn read_and_clean(path: &Path) -> Result<String, MergeError> {
    let raw = std::fs::read_to_string(path).map_err(|source| MergeError::MessageUnreadable {
        path: path.to_path_buf(),
        source,
    })?;
    let cleaned = clean(&raw);
    let subject = cleaned.lines().next().unwrap_or("");
    if subject.trim().is_empty() {
        return Err(MergeError::MessageEmptySubject);
    }
    Ok(cleaned)
}

/// The R23 transform, pure and separately tested: strip leading blank
/// lines and ALL trailing whitespace, then append a single trailing
/// newline. No other transformation — `#`-prefixed lines are untouched.
fn clean(raw: &str) -> String {
    let mut lines: Vec<&str> = raw.split('\n').collect();
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    let joined = lines.join("\n");
    let trimmed = joined.trim_end();
    format!("{trimmed}\n")
}

/// R24's shared predicate: does `text` contain `#` followed by one or more
/// ASCII digits, anywhere?
#[must_use]
pub fn has_task_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes
        .iter()
        .enumerate()
        .any(|(i, &b)| b == b'#' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn preserves_hash_lines_and_normalizes_trailing_newline() {
        assert_eq!(clean("feat: x\n\n#3514\n"), "feat: x\n\n#3514\n");
        assert_eq!(clean("\n\nfeat: x\n#3514\n\n\n"), "feat: x\n#3514\n");
    }

    #[test]
    fn read_and_clean_reads_a_real_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("MSG");
        std::fs::write(&path, "feat: x\n\n#3514\n").unwrap();
        assert_eq!(read_and_clean(&path).unwrap(), "feat: x\n\n#3514\n");
    }

    #[test]
    fn empty_file_is_empty_subject() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("MSG");
        std::fs::write(&path, "").unwrap();
        assert!(matches!(
            read_and_clean(&path),
            Err(MergeError::MessageEmptySubject)
        ));
    }

    #[test]
    fn whitespace_only_file_is_empty_subject() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("MSG");
        std::fs::write(&path, "   \n\n\t\n").unwrap();
        assert!(matches!(
            read_and_clean(&path),
            Err(MergeError::MessageEmptySubject)
        ));
    }

    #[test]
    fn nonexistent_path_is_message_unreadable() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("does-not-exist");
        let err = read_and_clean(&path).unwrap_err();
        let MergeError::MessageUnreadable { path: p, .. } = err else {
            panic!("expected MessageUnreadable: {err:?}");
        };
        assert_eq!(p, path);
    }

    #[test]
    fn has_task_number_finds_hash_digit_anywhere() {
        assert!(has_task_number("feat: x (#3514)"));
        assert!(has_task_number("feat: x\n\nrefs #3514\n"));
        assert!(has_task_number("#1"));
        assert!(!has_task_number("feat: x"));
        assert!(!has_task_number("feat: x #abc"));
        assert!(!has_task_number("no number here #"));
    }
}
