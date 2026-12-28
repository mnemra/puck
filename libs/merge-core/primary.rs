//! R4 (the repository handle must be the primary checkout) and R15 (the
//! primary must be clean and on the trunk) — the two guards that stop this
//! tool from ever moving a checkout the operator is not standing in, or
//! moving one out from under them.

use std::path::PathBuf;

use crate::error::{MergeError, op_err};
use crate::refs::TRUNK;
use crate::support::{self, canonical_or};

/// The primary checkout's own working-directory path.
pub fn workdir(repo: &git2::Repository) -> Result<PathBuf, MergeError> {
    repo.workdir()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| MergeError::OperationalFailure {
            context: "resolving the repository's working directory".to_string(),
            source: Box::new(std::io::Error::other("repository is bare")),
        })
}

/// Refuses `repo-not-primary` when `repo` is a linked worktree rather than
/// the primary checkout. The discriminator is exactly the one `git`
/// exposes as `--git-common-dir` vs `--git-dir`: for the primary checkout
/// the two are the same directory; for a linked worktree, `--git-dir` is
/// `<primary>/.git/worktrees/<name>`.
///
/// # Errors
///
/// [`MergeError::RepoNotPrimary`] naming the primary checkout's own path,
/// resolved by re-opening the common git directory.
pub fn assert_primary(repo: &git2::Repository) -> Result<(), MergeError> {
    let common = canonical_or(repo.commondir());
    let this_gitdir = canonical_or(repo.path());
    if common == this_gitdir {
        return Ok(());
    }
    let primary_repo = support::open(&common)?;
    let primary_workdir = workdir(&primary_repo)?;
    Err(MergeError::RepoNotPrimary {
        repo: workdir(repo).unwrap_or_else(|_| repo.path().to_path_buf()),
        primary: primary_workdir,
    })
}

/// Refuses unless the primary checkout (a) has a symbolic `HEAD`, (b) that
/// `HEAD` is exactly `refs/heads/main`, and (c) the working tree and index
/// are clean (untracked counts as dirt, ignored does not — [`support::is_clean`]).
/// Never checks out `main` itself.
pub fn assert_on_trunk_and_clean(repo: &git2::Repository) -> Result<(), MergeError> {
    let repo_path = workdir(repo)?;
    // Read the raw HEAD reference rather than `Repository::head()`, which
    // resolves through the symbolic target and errors on an unborn branch —
    // `symbolic_target()` gives the branch name even when that branch has
    // no commits yet, and `None` unambiguously means a detached HEAD.
    let head_ref = repo
        .find_reference("HEAD")
        .map_err(op_err("reading the primary checkout's HEAD"))?;
    let symbolic = head_ref
        .symbolic_target()
        .map_err(op_err("reading HEAD's symbolic target"))?;
    let Some(target) = symbolic else {
        return Err(MergeError::PrimaryDetached { repo: repo_path });
    };
    if target != format!("refs/heads/{TRUNK}") {
        let branch = target
            .strip_prefix("refs/heads/")
            .unwrap_or(target)
            .to_string();
        return Err(MergeError::PrimaryNotOnTrunk {
            repo: repo_path,
            branch,
        });
    }
    if !support::is_clean(repo)? {
        return Err(MergeError::PrimaryDirty { repo: repo_path });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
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
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn init_repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        dir
    }

    // ─── assert_primary ───

    #[test]
    fn the_primary_checkout_itself_passes() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_primary(&repo).unwrap();
    }

    #[test]
    fn a_linked_worktree_is_refused_naming_the_primary_path() {
        let dir = init_repo();
        git_fixture(dir.path(), &["branch", "feat"]);
        let wt_holder = TempDir::new().unwrap();
        let wt = wt_holder.path().join("wt");
        git_fixture(
            dir.path(),
            &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
        );

        let wt_repo = git2::Repository::open(&wt).unwrap();
        let err = assert_primary(&wt_repo).unwrap_err();
        let MergeError::RepoNotPrimary { primary, .. } = err else {
            panic!("expected RepoNotPrimary: {err:?}");
        };
        assert_eq!(primary, dir.path().canonicalize().unwrap());
    }

    // ─── assert_on_trunk_and_clean ───

    #[test]
    fn clean_primary_on_main_passes() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_on_trunk_and_clean(&repo).unwrap();
    }

    #[test]
    fn primary_on_another_branch_is_refused_naming_it() {
        let dir = init_repo();
        git_fixture(dir.path(), &["checkout", "-qb", "scratch-notes"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = assert_on_trunk_and_clean(&repo).unwrap_err();
        assert!(
            matches!(err, MergeError::PrimaryNotOnTrunk { ref branch, .. } if branch == "scratch-notes"),
            "{err:?}"
        );
    }

    #[test]
    fn detached_primary_is_refused() {
        let dir = init_repo();
        let head = {
            let repo = git2::Repository::open(dir.path()).unwrap();
            repo.head().unwrap().target().unwrap().to_string()
        };
        git_fixture(dir.path(), &["checkout", "-q", &head]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(matches!(
            assert_on_trunk_and_clean(&repo),
            Err(MergeError::PrimaryDetached { .. })
        ));
    }

    #[test]
    fn init_default_branch_config_is_never_consulted_here_either() {
        let dir = init_repo();
        git_fixture(dir.path(), &["config", "init.defaultBranch", "wrong-trunk"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_on_trunk_and_clean(&repo).unwrap();
    }

    #[test]
    fn dirty_primary_via_untracked_file_is_refused() {
        let dir = init_repo();
        std::fs::write(dir.path().join("untracked.txt"), "x").unwrap();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(matches!(
            assert_on_trunk_and_clean(&repo),
            Err(MergeError::PrimaryDirty { .. })
        ));
    }

    #[test]
    fn only_ignored_content_still_passes() {
        let dir = init_repo();
        std::fs::write(dir.path().join(".gitignore"), "ignored.txt\n").unwrap();
        git_fixture(dir.path(), &["add", ".gitignore"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "chore: gitignore #1"]);
        std::fs::write(dir.path().join("ignored.txt"), "x").unwrap();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert_on_trunk_and_clean(&repo).unwrap();
    }
}
