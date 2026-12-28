//! check-scratch-clean — fails when the branch checked out at `--repo-root`
//! is `main` and `git ls-files` reports any tracked file under `scratch/`
//! (#3379).
//!
//! ⛔ WHY THIS EXISTS. `D-ScratchFileHandling` rules `scratch/` a per-session
//! temp directory: a working file the session does not intend to keep is
//! written there and swept — moved out or removed — at session end. Working
//! in a worktree is the standard, so a session legitimately commits interim
//! files there while the branch is alive; the violation is that survival
//! reaching `main`. Nothing previously enforced that as anything stronger
//! than recall — measured 2026-08-25: `git worktree remove` deletes a
//! gitignored `scratch/` file with `rc=0`, no refusal, no warning, while an
//! untracked one makes it refuse. `P-GuaranteeByMechanism`: a guarantee is
//! enforced with something that fails loudly, never a convention a future
//! reader has to recall. This binary is that mechanism; see
//! `plugin-public/canon/decisions/D-ScratchFileHandling.md` for the ruling
//! and `.gitignore`'s own comment above its `/scratch/` line, which names
//! the exact predicate this binary computes: *"the two regimes coexist and
//! `git ls-files scratch/` is what tells them apart."*
//!
//! ─── SCOPE (the predicate is branch-scoped, not repo-wide) ───────────────
//! A feature-branch worktree legitimately carries tracked `scratch/` files
//! — that is the point of committing working files there before they are
//! promoted or removed. The violation is `main` carrying any. The branch is
//! READ from the checkout via `git branch --show-current`, never assumed —
//! a worktree's own branch is what decides, not the fact that it is a
//! worktree at all. This repo's trunk is `main` (`CLAUDE.md`); every other
//! branch name is out of scope by construction.
//!
//! ─── FAIL-CLOSED ──────────────────────────────────────────────────────────
//! A `git` invocation that errors — not a repository, `git` missing, any
//! other subprocess failure — REFUSES rather than reporting success, same
//! posture as `check-payload-links`'s `discover_targets`: a control that
//! cannot evaluate its predicate must deny, not pass through
//! (`puck-security-layered`).
//!
//! ─── WHY `git branch --show-current`, NOT `rev-parse --abbrev-ref HEAD` ──
//! Measured 2026-08-25: `git rev-parse --abbrev-ref HEAD` fails with exit
//! 128 (`fatal: ambiguous argument 'HEAD': unknown revision`) on an unborn
//! branch — a fresh `git init -b main` with no commits yet. `git branch
//! --show-current` resolves correctly there (prints `main`), and prints
//! nothing (not an error) on a detached `HEAD` — which is exactly the
//! "not `main`, so out of scope" behavior this gate wants, with no special
//! case needed.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{Context, Result};
use clap::Parser;

/// The one branch this gate governs. Every other branch — including every
/// worktree branch — is out of scope by construction (see module doc).
const TRUNK_BRANCH: &str = "main";

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about = "Fail when `main` carries any tracked file under scratch/"
)]
struct Cli {
    /// Root of the git checkout to inspect. Required rather than defaulted
    /// to CWD — matches `check-payload-links`'s `--repo-root`: a caller
    /// states explicitly which tree it is checking instead of trusting the
    /// working directory.
    #[arg(long)]
    repo_root: PathBuf,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match scan(&cli.repo_root) {
        Ok(report) => {
            print!("{}", report.render());
            if report.is_violation() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(err) => {
            eprintln!("check-scratch-clean: REFUSING — {err:?}");
            ExitCode::FAILURE
        }
    }
}

// `Debug` only — `unwrap_err()` in the test below requires it on the `Ok`
// side of the `Result` it unwraps. No `PartialEq`/`Eq`: nothing compares two
// `Report`s for equality: tests assert on `is_violation()`/`render()`/the
// individual fields instead.
#[derive(Debug)]
struct Report {
    branch: String,
    tracked: Vec<String>,
}

impl Report {
    /// The gate's entire predicate, in one place: on `TRUNK_BRANCH` and at
    /// least one tracked file under `scratch/`. Every other combination —
    /// any other branch, or `TRUNK_BRANCH` with nothing tracked — passes.
    fn is_violation(&self) -> bool {
        self.branch == TRUNK_BRANCH && !self.tracked.is_empty()
    }

    fn render(&self) -> String {
        if self.branch != TRUNK_BRANCH {
            return format!(
                "check-scratch-clean: on branch `{}` — tracked scratch/ files are only in \
                 scope on `{TRUNK_BRANCH}`, nothing to check here\n",
                self.branch
            );
        }
        if self.tracked.is_empty() {
            return format!(
                "check-scratch-clean: on `{TRUNK_BRANCH}`, 0 tracked file(s) under scratch/\n"
            );
        }
        let mut out = format!(
            "check-scratch-clean: on `{TRUNK_BRANCH}`, {} tracked file(s) under scratch/ — \
             `{TRUNK_BRANCH}` must carry none:\n",
            self.tracked.len()
        );
        for f in &self.tracked {
            out.push_str(&format!("  {f}\n"));
        }
        out.push_str(
            "check-scratch-clean: these belong in a worktree, not on `main` — move each file to \
             its real destination in the repo, or file it with `brain file` as reference, then remove it \
             from scratch/ before landing (see D-ScratchFileHandling).\n",
        );
        out
    }
}

fn scan(repo_root: &Path) -> Result<Report> {
    Ok(Report {
        branch: current_branch(repo_root)?,
        tracked: tracked_scratch_files(repo_root)?,
    })
}

/// `git branch --show-current` — resolves on an unborn branch (no commits
/// yet, where `rev-parse --abbrev-ref HEAD` fails) and prints an empty
/// string, not an error, on a detached `HEAD`. See module doc.
fn current_branch(repo_root: &Path) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(["branch", "--show-current"])
        .output()
        .context("failed to run `git branch --show-current`")?;
    if !output.status.success() {
        anyhow::bail!(
            "`git branch --show-current` in {} failed: {}",
            repo_root.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)
        .context("git branch output was not valid UTF-8")?
        .trim()
        .to_string())
}

/// Every path `git` currently tracks under `scratch/` at the repo root —
/// sorted, so the report and its tests read deterministically regardless of
/// git's index order. `-C repo_root` makes the `scratch/` pathspec relative
/// to `repo_root` itself, the same anchoring `.gitignore`'s `/scratch/` line
/// uses — a nested directory that happens to share the name
/// (`docs/scratch/`) is out of scope (pinned by
/// `tracked_scratch_files_lists_only_files_under_scratch_at_repo_root`).
fn tracked_scratch_files(repo_root: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(["ls-files", "--", "scratch/"])
        .output()
        .context("failed to run `git ls-files -- scratch/`")?;
    if !output.status.success() {
        anyhow::bail!(
            "`git ls-files -- scratch/` in {} failed: {}",
            repo_root.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let stdout =
        String::from_utf8(output.stdout).context("git ls-files output was not valid UTF-8")?;
    let mut files: Vec<String> = stdout.lines().map(str::to_string).collect();
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── Pure logic on constructed `Report`s — no subprocess, no fixture.
    // The end-to-end proof against the BUILT BINARY lives in
    // `tests/gate_test.rs`; these pin `is_violation`/`render` directly so a
    // regression there is attributable without a git fixture in the loop.

    #[test]
    fn main_with_tracked_files_is_a_violation() {
        let report = Report {
            branch: TRUNK_BRANCH.to_string(),
            tracked: vec!["scratch/draft.md".to_string()],
        };
        assert!(report.is_violation());
        let rendered = report.render();
        assert!(rendered.contains("scratch/draft.md"));
        assert!(rendered.contains("belong in a worktree"));
    }

    #[test]
    fn main_with_no_tracked_files_is_not_a_violation() {
        let report = Report {
            branch: TRUNK_BRANCH.to_string(),
            tracked: vec![],
        };
        assert!(!report.is_violation());
        assert!(report.render().contains("0 tracked file(s)"));
    }

    #[test]
    fn a_feature_branch_with_tracked_files_is_not_a_violation() {
        let report = Report {
            branch: "worktree-agent-example".to_string(),
            tracked: vec!["scratch/draft.md".to_string()],
        };
        assert!(!report.is_violation());
        assert!(report.render().contains("nothing to check here"));
    }

    fn run_git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(dir)
            .args(args)
            .status()
            .expect("failed to spawn git");
        assert!(status.success(), "git {args:?} failed in {}", dir.display());
    }

    /// `git init` on the branch under test, pinned explicitly rather than
    /// left to `init.defaultBranch` — a runner configured to default to
    /// `master` must not change which branch this fixture is on.
    fn init_repo(dir: &Path, branch: &str) {
        run_git(dir, &["init", "-q", "-b", branch]);
        run_git(dir, &["config", "user.email", "test@example.com"]);
        run_git(dir, &["config", "user.name", "Test"]);
    }

    fn commit_file(dir: &Path, rel_path: &str, contents: &str) {
        let path = dir.join(rel_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("failed to create fixture dirs");
        }
        std::fs::write(&path, contents).expect("failed to write fixture file");
        run_git(dir, &["add", rel_path]);
        run_git(dir, &["commit", "-q", "-m", "add"]);
    }

    #[test]
    fn current_branch_resolves_on_an_unborn_branch() {
        let dir = tempfile::tempdir().expect("tempdir");
        init_repo(dir.path(), "main");
        // No commit at all — `rev-parse --abbrev-ref HEAD` fails here;
        // `branch --show-current` must not.
        assert_eq!(current_branch(dir.path()).unwrap(), "main");
    }

    #[test]
    fn tracked_scratch_files_lists_only_files_under_scratch_at_repo_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        init_repo(dir.path(), "main");
        commit_file(dir.path(), "scratch/a.md", "a\n");
        commit_file(dir.path(), "docs/scratch/b.md", "b\n");
        commit_file(dir.path(), "README.md", "hello\n");

        let tracked = tracked_scratch_files(dir.path()).unwrap();

        assert_eq!(tracked, vec!["scratch/a.md".to_string()]);
    }

    #[test]
    fn non_git_directory_refuses_rather_than_passing() {
        let dir = tempfile::tempdir().expect("tempdir");
        // No `git init` — not a repository at all.
        scan(dir.path()).unwrap_err();
    }
}
