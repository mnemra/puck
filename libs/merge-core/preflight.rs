//! R16–R19 — branch preflight: resolve the branch, confirm it's ahead,
//! confirm the trunk hasn't diverged from it, and find (and check) its
//! worktree if one exists. Everything here runs before any modification.

use std::path::PathBuf;

use crate::error::MergeError;
use crate::refs::{self, ResolvedRef, TRUNK};
use crate::support::{self, shell_quote_path};
use crate::worktree::{self, Location};

/// What `land` needs from R16–R19, once every guard has passed.
#[derive(Debug)]
pub struct Preflight {
    /// `main`'s tip at the moment this ran — the value every later
    /// conditional write is CAS'd against, and the rollback handle.
    pub prev_base: git2::Oid,
    /// The branch's resolved identity (F13, R5) — its canonical name is
    /// what every later report line and conditional write uses, never the
    /// operator's `--branch` string.
    pub branch: ResolvedRef,
    /// The number of commits on the branch ahead of `main` (R20's `<N>`).
    pub commits_ahead: usize,
    /// The branch's own linked worktree, if one exists.
    pub worktree: Option<PathBuf>,
}

/// Runs R16–R19 against `repo`/`branch`, in exactly that numeric order
/// (R8): branch resolves and isn't the trunk (R16, done by
/// [`refs::resolve_branch`] as the first step here) · not-ahead (R17) ·
/// base-moved (R18) · worktree-dirty (R19). `repo` must already have
/// passed topology (R11), primary (R4), trunk (R14), and
/// on-trunk-and-clean (R15).
///
/// ⛔ **Locating the worktree is not itself a guard** — only ITS
/// cleanliness check (R19) is — so the location is resolved before R18's
/// check runs (R18's message needs the worktree path for its recovery
/// command) without jumping R19's dirty-refusal ahead of R18 in the order
/// a caller observes.
pub fn run(repo: &git2::Repository, branch: &str) -> Result<Preflight, MergeError> {
    let branch = refs::resolve_branch(repo, branch)?;
    let prev_base = refs::resolve_trunk(repo)?.target();

    if refs::is_ancestor(repo, branch.target(), prev_base)? {
        // main's tip equals the branch tip, or is ahead of it — nothing to land.
        return Err(MergeError::BranchNotAhead {
            branch: branch.short_name().to_string(),
        });
    }

    let worktree_path = match worktree::locate(repo, &branch)? {
        Location::Linked(path) => Some(path),
        Location::Primary | Location::None => None,
    };

    if !refs::is_ancestor(repo, prev_base, branch.target())? {
        let commits_on_main = refs::count_ahead(repo, branch.target(), prev_base)?;
        // 5039 M1 — the worktree path is operator-controlled (it can
        // contain a space or a shell metacharacter) and is interpolated
        // into a printed `sh` command exactly like `rollback:`/`recover:`;
        // it goes through the same quoting primitive they do.
        let rebase_cmd = worktree_path.as_ref().map_or_else(
            || "git rebase main".to_string(),
            |wt| format!("git -C {} rebase {TRUNK}", shell_quote_path(wt)),
        );
        return Err(MergeError::BaseMoved {
            branch: branch.short_name().to_string(),
            commits_on_main,
            rebase_cmd,
        });
    }

    if let Some(path) = &worktree_path {
        let wt_repo = support::open(path)?;
        if !support::is_clean(&wt_repo)? {
            return Err(MergeError::WorktreeDirty { path: path.clone() });
        }
    }

    let commits_ahead = refs::count_ahead(repo, prev_base, branch.target())?;

    Ok(Preflight {
        prev_base,
        branch,
        commits_ahead,
        worktree: worktree_path,
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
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

    struct Fixture {
        repo: TempDir,
        wt_holder: TempDir,
    }

    impl Fixture {
        fn wt(&self) -> PathBuf {
            self.wt_holder.path().join("wt")
        }

        fn open(&self) -> git2::Repository {
            git2::Repository::open(self.repo.path()).unwrap()
        }
    }

    fn build() -> Fixture {
        let repo = TempDir::new().unwrap();
        git_fixture(repo.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            repo.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(repo.path(), &["branch", "feat"]);
        let wt_holder = TempDir::new().unwrap();
        let fx = Fixture { repo, wt_holder };
        let wt = fx.wt();
        git_fixture(
            fx.repo.path(),
            &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
        );
        git_fixture(
            &wt,
            &["commit", "-q", "--allow-empty", "-m", "feat: something #1"],
        );
        fx
    }

    #[test]
    fn full_preflight_succeeds_on_a_clean_ahead_branch_with_a_worktree() {
        let fx = build();
        let repo = fx.open();
        let pre = run(&repo, "feat").unwrap();
        assert_eq!(pre.commits_ahead, 1);
        assert_eq!(
            pre.worktree.unwrap().canonicalize().unwrap(),
            fx.wt().canonicalize().unwrap()
        );
    }

    #[test]
    fn branch_with_no_worktree_still_succeeds() {
        let fx = build();
        // Points at the same (ahead-of-main) commit as "feat", but is
        // checked out nowhere - neither the primary nor any worktree.
        git_fixture(fx.repo.path(), &["branch", "no-wt", "feat"]);
        let repo = fx.open();
        let pre = run(&repo, "no-wt").unwrap();
        assert!(pre.worktree.is_none());
    }

    #[test]
    fn branch_not_ahead_of_trunk_is_refused() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "same-as-main"]);
        let repo = fx.open();
        let err = run(&repo, "same-as-main").unwrap_err();
        assert!(matches!(err, MergeError::BranchNotAhead { .. }), "{err:?}");
    }

    #[test]
    fn already_landed_branch_is_not_ahead() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        let repo = fx.open();
        let err = run(&repo, "feat").unwrap_err();
        assert!(matches!(err, MergeError::BranchNotAhead { .. }), "{err:?}");
    }

    #[test]
    fn dirty_worktree_is_refused() {
        let fx = build();
        std::fs::write(fx.wt().join("untracked.txt"), b"dirty").unwrap();
        let repo = fx.open();
        let err = run(&repo, "feat").unwrap_err();
        assert!(matches!(err, MergeError::WorktreeDirty { .. }), "{err:?}");
    }

    /// R8: R18 (base-moved) is evaluated BEFORE R19 (worktree-dirty) — a
    /// fixture that is simultaneously both reports `base-moved`.
    #[test]
    fn base_moved_takes_priority_over_worktree_dirty() {
        let fx = build();
        std::fs::write(fx.repo.path().join("concurrent.txt"), "C1\n").unwrap();
        git_fixture(fx.repo.path(), &["add", "concurrent.txt"]);
        git_fixture(
            fx.repo.path(),
            &["commit", "-q", "-m", "chore: concurrent #1"],
        );
        std::fs::write(fx.wt().join("untracked.txt"), b"dirty").unwrap();

        let repo = fx.open();
        let err = run(&repo, "feat").unwrap_err();
        assert!(matches!(err, MergeError::BaseMoved { .. }), "{err:?}");
    }

    #[test]
    fn base_moved_names_the_commit_count_and_worktree_rebase_command() {
        let fx = build();
        std::fs::write(fx.repo.path().join("concurrent.txt"), "C1\n").unwrap();
        git_fixture(fx.repo.path(), &["add", "concurrent.txt"]);
        git_fixture(
            fx.repo.path(),
            &["commit", "-q", "-m", "chore: concurrent #1"],
        );

        let repo = fx.open();
        let err = run(&repo, "feat").unwrap_err();
        let MergeError::BaseMoved {
            commits_on_main,
            rebase_cmd,
            ..
        } = err
        else {
            panic!("expected BaseMoved: {err:?}");
        };
        assert_eq!(commits_on_main, 1);
        assert!(rebase_cmd.contains("rebase main"), "{rebase_cmd}");
        assert!(
            rebase_cmd.contains(&fx.wt().display().to_string()),
            "{rebase_cmd}"
        );
    }

    #[test]
    fn after_operator_rebases_preflight_succeeds() {
        let fx = build();
        std::fs::write(fx.repo.path().join("concurrent.txt"), "C1\n").unwrap();
        git_fixture(fx.repo.path(), &["add", "concurrent.txt"]);
        git_fixture(
            fx.repo.path(),
            &["commit", "-q", "-m", "chore: concurrent #1"],
        );
        git_fixture(&fx.wt(), &["rebase", "-q", "main"]);

        let repo = fx.open();
        run(&repo, "feat").unwrap();
    }
}
