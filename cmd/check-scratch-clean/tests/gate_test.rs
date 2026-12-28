// ─── Test-helper lint carve-out ─────────────────────────────────────────────
// `clippy.toml`'s `allow-unwrap-in-tests` only suppresses `unwrap_used` inside
// functions the compiler sees as test code (a `#[cfg(test)]`-gated module, or
// a `#[test]` fn). This file is a SEPARATE integration-test crate root under
// `tests/`, not wrapped in `#[cfg(test)]`, so its helper functions (`run_git`,
// `init_repo`, `commit_file`) are not covered even though the whole file only
// ever compiles under `cargo test` — same trap recorded for
// brain's test suite and its shared `common/mod.rs`.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for check-scratch-clean's end-to-end gate test (#3379); \
              clippy.toml's allow-unwrap-in-tests covers #[test] fns only, not these helpers"
)]

//! End-to-end proof that `check-scratch-clean` gates what `just ci` actually
//! runs: the BUILT BINARY's exit code against a real, throwaway git
//! repository — not just the `Report`/`is_violation` logic `main.rs`'s own
//! unit tests already pin. `P-TrustworthySignal`: an enumeration that gates
//! what runs ships its reconciliation check in the same change, demonstrably
//! failing on a seeded violation — a clean-tree run alone cannot distinguish
//! "nothing to flag" from "the check is broken and flags nothing ever."
//! Both polarities below use the identical fixture shape, differing only in
//! whether the violating file was committed.

use std::path::Path;
use std::process::Command as StdCommand;

use assert_cmd::Command;
use predicates::prelude::*;

fn run_git(dir: &Path, args: &[&str]) {
    let status = StdCommand::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

/// `git init` on the branch under test, pinned explicitly rather than left to
/// `init.defaultBranch` — a runner configured to default to `master` must
/// not change which branch this fixture is on.
fn init_repo(dir: &Path, branch: &str) {
    run_git(dir, &["init", "-q", "-b", branch]);
    run_git(dir, &["config", "user.email", "test@example.com"]);
    run_git(dir, &["config", "user.name", "Test"]);
}

fn commit_file(dir: &Path, rel_path: &str, contents: &str) {
    let path = dir.join(rel_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, contents).unwrap();
    run_git(dir, &["add", rel_path]);
    run_git(dir, &["commit", "-q", "-m", "add"]);
}

/// Positive control: `main` with a tracked `scratch/` file fails the built
/// binary, and the message names the offending path plus what to do.
#[test]
fn seeded_violation_on_main_fails_the_built_binary() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path(), "main");
    commit_file(dir.path(), "scratch/draft.md", "working notes\n");

    Command::cargo_bin("check-scratch-clean")
        .unwrap()
        .arg("--repo-root")
        .arg(dir.path())
        .assert()
        .failure()
        .stdout(predicate::str::contains("scratch/draft.md"))
        .stdout(predicate::str::contains("belong in a worktree"));
}

/// The other polarity, same fixture shape: no tracked file under `scratch/`
/// on `main` passes — an empty result is a real pass, not a broken
/// instrument reporting nothing regardless of input.
#[test]
fn clean_main_passes_the_built_binary() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path(), "main");
    commit_file(dir.path(), "README.md", "hello\n");

    Command::cargo_bin("check-scratch-clean")
        .unwrap()
        .arg("--repo-root")
        .arg(dir.path())
        .assert()
        .success();
}

/// Same seeded violation as the positive control, on a branch that is not
/// `main` — passes, per requirement 2: a worktree legitimately carries
/// tracked `scratch/` files until they are promoted or removed.
#[test]
fn seeded_violation_on_a_feature_branch_passes() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path(), "worktree-agent-example");
    commit_file(dir.path(), "scratch/draft.md", "working notes\n");

    Command::cargo_bin("check-scratch-clean")
        .unwrap()
        .arg("--repo-root")
        .arg(dir.path())
        .assert()
        .success();
}

/// A `--repo-root` that is not a git repository at all refuses (non-zero
/// exit) rather than silently reporting a pass — fail-closed per the module
/// doc.
#[test]
fn non_git_directory_refuses() {
    let dir = tempfile::tempdir().unwrap();
    // No `git init`.

    Command::cargo_bin("check-scratch-clean")
        .unwrap()
        .arg("--repo-root")
        .arg(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("REFUSING"));
}
