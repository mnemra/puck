//! Small helpers shared across modules.

use std::path::{Path, PathBuf};

use crate::error::{MergeError, op_err};

/// The door to a status. libgit2 otherwise refreshes stale stat information in
/// the index file from one, and a `puck merge` refusal and `puck status` R1 both
/// depend on the file being left alone, so this turns that off whatever `opts`
/// says. `clippy.toml` disallows the direct call.
#[expect(
    clippy::disallowed_methods,
    reason = "this wrapper sets update_index(false)"
)]
pub fn statuses<'repo>(
    repo: &'repo git2::Repository,
    opts: &mut git2::StatusOptions,
) -> Result<git2::Statuses<'repo>, git2::Error> {
    opts.update_index(false);
    repo.statuses(Some(opts))
}

/// [`statuses`]' counterpart for the tree-to-working-directory diff.
#[expect(
    clippy::disallowed_methods,
    reason = "this wrapper sets update_index(false)"
)]
pub(crate) fn diff_tree_to_workdir_with_index<'repo>(
    repo: &'repo git2::Repository,
    tree: &git2::Tree<'_>,
    opts: &mut git2::DiffOptions,
) -> Result<git2::Diff<'repo>, git2::Error> {
    opts.update_index(false);
    repo.diff_tree_to_workdir_with_index(Some(tree), Some(opts))
}

/// The number of entries `git status --porcelain` would print: untracked
/// files count as dirt, ignored files do not. `git2::StatusOptions`
/// defaults to excluding untracked files, so `include_untracked(true)` is
/// load-bearing — every cleanliness guard in this crate (the primary
/// checkout, a branch's linked worktree) needs untracked content to count.
/// Read-only: it goes through [`statuses`].
pub fn dirty_count(repo: &git2::Repository) -> Result<usize, MergeError> {
    let mut opts = git2::StatusOptions::new();
    opts.include_untracked(true)
        .include_ignored(false)
        .recurse_untracked_dirs(true);
    let statuses = statuses(repo, &mut opts).map_err(op_err("reading repository status"))?;
    Ok(statuses.len())
}

/// The porcelain-equivalent of `git status --porcelain` being empty: see
/// [`dirty_count`].
pub(crate) fn is_clean(repo: &git2::Repository) -> Result<bool, MergeError> {
    Ok(dirty_count(repo)? == 0)
}

/// The committer/author signature to write new commits with — read from
/// git's own effective configuration (`user.name`/`user.email`), never
/// invented. A repo with no identity configured refuses here the same way
/// `git commit` itself would.
pub(crate) fn commit_signature(
    repo: &git2::Repository,
) -> Result<git2::Signature<'static>, MergeError> {
    repo.signature()
        .map_err(|_source| MergeError::CommitIdentityMissing)
}

/// Opens `path` as its own repository — used for a worktree-scoped check
/// (like [`is_clean`]) that is relative to a specific working directory and
/// index, not the primary repository handle.
pub(crate) fn open(path: &Path) -> Result<git2::Repository, MergeError> {
    git2::Repository::open(path)
        .map_err(op_err(format!("opening repository at {}", path.display())))
}

/// Canonicalizes `path`, falling back to the input unchanged if the
/// filesystem call fails (used only for display/comparison, never for a
/// security-relevant decision on its own).
pub(crate) fn canonical_or(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// R32/R35's quoting rule for a value interpolated into a printed `sh`
/// command (`rollback:`, `recover:`): single-quoted whenever it contains
/// any character outside `[A-Za-z0-9_./-]`, bare otherwise. A single quote
/// inside the value itself is escaped `'"'"'` (the standard POSIX-`sh`
/// idiom: close the quote, emit an escaped quote, reopen it) — rare, but
/// unescaped it would terminate the quoting early and let the rest of the
/// value run in the command's own token stream.
///
/// ⛔ **5039 M1 — the one primitive every interpolated value routes
/// through, never an enumerated list of "forbidden" shapes.** Measured:
/// `git` accepts `x;id>/tmp/pwn`, `x$(id)`, backtick forms, `x&y`, `x|y`,
/// `x'y`, `x"y` as branch names — `check-ref-format` forbids space and
/// `~^:?*[\`, not shell metacharacters — so an operator-controlled branch
/// name is exactly as dangerous unquoted in a printed recovery command as
/// an operator-controlled path (5035 LOW, the original finding this
/// primitive existed for). A class that re-lands one interpolation site
/// over from the last fix is a signal to route through a shared
/// primitive, not to enumerate the next known-bad shape.
#[must_use]
pub fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
    {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', r#"'"'"'"#))
}

/// [`shell_quote`] for a [`Path`] — kept as a separate entry point because
/// the two call sites differ in what they hold (a path vs. an arbitrary
/// operator string), not in how they must be quoted.
#[must_use]
pub fn shell_quote_path(path: &Path) -> String {
    shell_quote(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use tempfile::TempDir;

    use super::*;

    fn git_fixture(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "merge-core-tests")
            .env("GIT_AUTHOR_EMAIL", "merge-core-tests@example.invalid")
            .env("GIT_COMMITTER_NAME", "merge-core-tests")
            .env("GIT_COMMITTER_EMAIL", "merge-core-tests@example.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn init_repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        git_fixture(dir.path(), &["commit", "-q", "--allow-empty", "-m", "init"]);
        dir
    }

    #[test]
    fn clean_repo_is_clean() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(is_clean(&repo).unwrap());
    }

    /// A repository with one committed, unchanged file whose cached stat in
    /// the index is stale.
    fn stale_index_repo() -> TempDir {
        let dir = init_repo();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "a\n").unwrap();
        git_fixture(dir.path(), &["add", "a.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "a"]);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000))
            .unwrap();
        dir
    }

    /// libgit2 2.0 refreshes a stale index entry from a status by default.
    /// A refusal built on [`dirty_count`] promises the index file is untouched.
    #[test]
    fn dirty_count_leaves_a_stale_index_untouched() {
        let dir = stale_index_repo();
        let index = dir.path().join(".git/index");
        let before = std::fs::read(&index).unwrap();

        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_eq!(dirty_count(&repo).unwrap(), 0);
        assert_eq!(std::fs::read(&index).unwrap(), before);

        // Positive control: the same fixture does get rewritten by a status
        // left at the library's default, so the assertion above can fail.
        #[expect(clippy::disallowed_methods, reason = "the control needs the default")]
        let _refreshing = repo.statuses(None).unwrap();
        assert_ne!(std::fs::read(&index).unwrap(), before);
    }

    /// The same for the tree-to-working-directory diff and its wrapper.
    #[test]
    fn workdir_diff_leaves_a_stale_index_untouched() {
        let dir = stale_index_repo();
        let index = dir.path().join(".git/index");
        let before = std::fs::read(&index).unwrap();

        let repo = git2::Repository::open(dir.path()).unwrap();
        let tree = repo.head().unwrap().peel_to_tree().unwrap();
        let mut opts = git2::DiffOptions::new();
        let diff = diff_tree_to_workdir_with_index(&repo, &tree, &mut opts).unwrap();
        assert_eq!(diff.deltas().len(), 0);
        assert_eq!(std::fs::read(&index).unwrap(), before);

        // Positive control: the same call left at the library's default does
        // rewrite this index.
        #[expect(clippy::disallowed_methods, reason = "the control needs the default")]
        let _refreshing = repo
            .diff_tree_to_workdir_with_index(Some(&tree), None)
            .unwrap();
        assert_ne!(std::fs::read(&index).unwrap(), before);
    }

    /// ⛔ The seeded violation this guard exists for: `git2::Repository::is_dirty`
    /// (or an equivalent that skips untracked files) would call this clean.
    /// The porcelain-equivalent check must not.
    #[test]
    fn untracked_file_counts_as_dirt() {
        let dir = init_repo();
        std::fs::write(dir.path().join("untracked.txt"), "x").unwrap();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(!is_clean(&repo).unwrap());
    }

    #[test]
    fn ignored_file_does_not_count_as_dirt() {
        let dir = init_repo();
        std::fs::write(dir.path().join(".gitignore"), "ignored.txt\n").unwrap();
        git_fixture(dir.path(), &["add", ".gitignore"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "-m", "chore: add gitignore #1"],
        );
        std::fs::write(dir.path().join("ignored.txt"), "x").unwrap();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(is_clean(&repo).unwrap());
    }

    #[test]
    fn modified_tracked_file_counts_as_dirt() {
        let dir = init_repo();
        std::fs::write(dir.path().join("a.txt"), "a").unwrap();
        git_fixture(dir.path(), &["add", "a.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "feat: a #1"]);
        std::fs::write(dir.path().join("a.txt"), "b").unwrap();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(!is_clean(&repo).unwrap());
    }

    #[test]
    fn shell_quote_path_leaves_a_safe_path_bare() {
        assert_eq!(
            shell_quote_path(Path::new("/tmp/some-repo_1/x.y")),
            "/tmp/some-repo_1/x.y"
        );
    }

    #[test]
    fn shell_quote_path_quotes_a_path_with_a_space() {
        assert_eq!(
            shell_quote_path(Path::new("/tmp/some repo")),
            "'/tmp/some repo'"
        );
    }

    #[test]
    fn shell_quote_path_escapes_an_embedded_single_quote() {
        assert_eq!(
            shell_quote_path(Path::new("/tmp/it's a repo")),
            r#"'/tmp/it'"'"'s a repo'"#
        );
    }

    #[test]
    fn shell_quote_leaves_a_safe_string_bare() {
        assert_eq!(shell_quote("feat-123"), "feat-123");
    }

    #[test]
    fn shell_quote_quotes_a_string_with_a_space() {
        assert_eq!(shell_quote("feat 123"), "'feat 123'");
    }

    /// ⛔ 5039 M1, seeded-violation with an inline positive control:
    /// `check-ref-format` accepts a branch name containing shell
    /// metacharacters (measured: `git branch` refuses only space and
    /// `~^:?*[\`), so a printed recovery command built from the operator's
    /// branch name is exactly as dangerous unquoted as the path finding
    /// this primitive was first built for. Positive control: the SAME
    /// unquoted interpolation, run through `sh`, actually executes the
    /// injected command — proving the trap is real before proving
    /// [`shell_quote`] defeats it.
    #[test]
    fn shell_quote_defeats_command_injection_via_a_hostile_branch_name() {
        let dir = tempfile::TempDir::new().unwrap();
        let marker = dir.path().join("pwned");
        let hostile = format!("x;touch {}", marker.display());

        // Positive control: the unquoted reconstruction actually runs the
        // injected `touch`. `current_dir(dir.path())`: `touch`'s trailing
        // argument (the literal word `deadbeef`, standing in for a `<tip>`
        // SHA in the real recovery line) is ALSO a relative-path argument
        // to the injected `touch` once `;` splits the command in two — this
        // contains that stray file inside the tempdir instead of wherever
        // the test binary's own cwd happens to be.
        let unquoted = format!("git -C /tmp branch {hostile} deadbeef");
        std::process::Command::new("sh")
            .arg("-c")
            .arg(&unquoted)
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(
            marker.exists(),
            "control: the unquoted form must actually execute the injected command"
        );
        std::fs::remove_file(&marker).unwrap();

        // The mitigation: routed through `shell_quote`, the same command
        // string no longer executes the injected `touch` — it is consumed
        // as one (nonsensical, refused) branch-name argument instead.
        let quoted = format!("git -C /tmp branch {} deadbeef", shell_quote(&hostile));
        std::process::Command::new("sh")
            .arg("-c")
            .arg(&quoted)
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(
            !marker.exists(),
            "shell_quote must defeat the injection: {quoted}"
        );
    }

    // `commit_signature`'s no-identity-configured path (R26) is NOT unit
    // tested here: `git2::Repository::signature()` walks the FULL config
    // chain (repo-local -> global -> system), and reliably blanking the
    // global/system levels needs process-wide env vars
    // (`GIT_CONFIG_GLOBAL`/`GIT_CONFIG_SYSTEM=/dev/null`) that would race
    // every other test in this binary if set here. R26 is exercised at the
    // CLI acceptance layer instead, where each test already spawns the
    // `puck` binary as its own process with those two variables pinned.
}
