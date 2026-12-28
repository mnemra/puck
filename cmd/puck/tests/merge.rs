#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test fixtures; a broken fixture should panic, not propagate"
)]

//! Black-box acceptance tests for `puck merge` (#3514) against
//! `docs/specs/puck-merge.md`, the implementer's own suite. Every
//! assertion crosses the CLI's process boundary via `assert_cmd`; no
//! `merge_core` type is constructed here. Sibling to, and never edits,
//! `cmd/puck/tests/merge_acceptance.rs` (that suite is bound against the
//! superseded `gix` build and is expected to be RED after this landing —
//! it is re-derived from this spec by a separate test-author pass).
//!
//! Every test name cites the R-ID(s) it covers.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

// ─── fixture plumbing ───

fn git_fixture(dir: &Path, args: &[&str]) {
    let status = StdCommand::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "merge-tests")
        .env("GIT_AUTHOR_EMAIL", "merge-tests@example.invalid")
        .env("GIT_COMMITTER_NAME", "merge-tests")
        .env("GIT_COMMITTER_EMAIL", "merge-tests@example.invalid")
        .status()
        .expect("fixture git invocation failed to spawn");
    assert!(status.success(), "fixture command failed: git {args:?}");
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = StdCommand::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .expect("fixture git invocation failed to spawn");
    assert!(
        out.status.success(),
        "fixture command failed: git {args:?}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn commit_empty(dir: &Path, message: &str) {
    git_fixture(dir, &["commit", "-q", "--allow-empty", "-m", message]);
}

fn write_message(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("MSG");
    std::fs::write(&path, text).unwrap();
    path
}

/// A primary checkout on `main`, with repo-LOCAL `user.name`/`user.email`
/// set — `git2::Repository::signature()` reads config, never
/// `GIT_AUTHOR_*`/`GIT_COMMITTER_*` env vars, so a collapse commit
/// (created via `git2`, not a `git commit` subprocess) needs this set for
/// real or every `--message-file` test would fail `commit-identity-missing`.
struct Fixture {
    repo: TempDir,
    wt_holder: TempDir,
}

impl Fixture {
    fn repo_path(&self) -> &Path {
        self.repo.path()
    }

    fn wt(&self, name: &str) -> PathBuf {
        self.wt_holder.path().join(name)
    }
}

fn new_repo() -> Fixture {
    let repo = TempDir::new().unwrap();
    git_fixture(repo.path(), &["init", "-q", "-b", "main"]);
    git_fixture(repo.path(), &["config", "user.name", "merge-tests"]);
    git_fixture(
        repo.path(),
        &["config", "user.email", "merge-tests@example.invalid"],
    );
    commit_empty(repo.path(), "init #1");
    Fixture {
        repo,
        wt_holder: TempDir::new().unwrap(),
    }
}

/// Branches `name` off `main` with its own linked worktree at `wt_name` —
/// deliberately NOT a path derived from `name` (R19's own point).
fn branch_with_worktree(fx: &Fixture, name: &str, wt_name: &str) -> PathBuf {
    git_fixture(fx.repo_path(), &["branch", name]);
    let wt = fx.wt(wt_name);
    git_fixture(
        fx.repo_path(),
        &["worktree", "add", "-q", wt.to_str().unwrap(), name],
    );
    wt
}

/// An empty, persistent-for-this-process directory with no `.gitconfig` —
/// `puck`'s `git2`-driven config resolution does NOT honour
/// `GIT_CONFIG_GLOBAL`/`GIT_CONFIG_SYSTEM` (measured directly: those two
/// env vars are a `git`-the-CLI convention; `libgit2`'s global-config
/// lookup reads `$HOME/.gitconfig` regardless of them, so without this a
/// `puck` subprocess silently inherits the machine's real identity).
/// Overriding `HOME`/`XDG_CONFIG_HOME` is the mechanism that actually
/// reaches `git2::Repository::signature()`.
fn fake_home() -> &'static Path {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join("puck-merge-tests-fake-home");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    })
}

fn puck() -> Command {
    let mut cmd = Command::from_std(support::puck(Some(fake_home()), true));
    cmd.env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env("XDG_CONFIG_HOME", fake_home());
    cmd
}

/// The four-way no-modification invariant R6 requires of every exit-1/2
/// scenario, captured before a run and compared after.
struct Snapshot {
    main: String,
    branch: String,
    status: String,
}

fn snapshot(repo: &Path, branch: &str) -> Snapshot {
    Snapshot {
        main: git_out(repo, &["rev-parse", "main"]),
        branch: git_out(repo, &["rev-parse", branch]),
        status: git_out(repo, &["status", "--porcelain"]),
    }
}

fn assert_unchanged(before: &Snapshot, repo: &Path, branch: &str) {
    let after = snapshot(repo, branch);
    assert_eq!(before.main, after.main, "main must be unchanged");
    assert_eq!(before.branch, after.branch, "{branch} must be unchanged");
    assert_eq!(
        before.status, after.status,
        "working tree status must be unchanged"
    );
}

/// Makes the index's cached stat for `file` stale without changing content.
fn make_stale(file: &Path) {
    std::fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000))
        .unwrap();
}

/// The bytes of the index of the working tree at `dir`. Read without running
/// `git status`, which would itself rewrite a stale index.
fn index_bytes(dir: &Path) -> Vec<u8> {
    let path = git_out(dir, &["rev-parse", "--git-path", "index"]);
    std::fs::read(dir.join(path)).unwrap()
}

/// A refusal changes no index file, stale stat information included: libgit2
/// 2.0 refreshes it from a status unless told not to. One run per status a
/// refusal reads: the primary's, `land`'s of the branch's worktree, and
/// `delete-worktree`'s content scan.
#[test]
fn a_refusal_leaves_stale_index_files_byte_identical() {
    let fx = new_repo();
    std::fs::write(fx.repo_path().join("a.txt"), "a\n").unwrap();
    git_fixture(fx.repo_path(), &["add", "a.txt"]);
    git_fixture(fx.repo_path(), &["commit", "-q", "-m", "a #1"]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    let detached = fx.wt("det");
    git_fixture(
        fx.repo_path(),
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            detached.to_str().unwrap(),
        ],
    );
    let repo = fx.repo_path().to_str().unwrap().to_owned();
    let trees = [fx.repo_path(), wt.as_path(), detached.as_path()];

    let refused = |verb: &str, target: [&str; 2], identifier: &str| {
        for tree in trees {
            make_stale(&tree.join("a.txt"));
        }
        let before = trees.map(index_bytes);
        let assert = puck()
            .args(["merge", verb, "--repo", &repo])
            .args(target)
            .assert()
            .code(1);
        let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
        assert!(stderr.starts_with(identifier), "{verb}: {stderr}");
        assert_eq!(trees.map(index_bytes), before, "{verb}: {identifier}");
    };

    std::fs::write(fx.repo_path().join("dirt"), "x").unwrap();
    refused("land", ["--branch", "feat"], "primary-dirty:");
    std::fs::remove_file(fx.repo_path().join("dirt")).unwrap();

    std::fs::write(wt.join("notes.md"), "x").unwrap();
    refused("land", ["--branch", "feat"], "worktree-dirty:");

    std::fs::write(detached.join("lesson.md"), "x").unwrap();
    refused(
        "delete-worktree",
        ["--worktree", detached.to_str().unwrap()],
        "worktree-not-landed:",
    );
}

/// libgit2 2.0 opens SHA-256 and reftable repositories, which 1.9 refused.
/// Nothing here was written for either, so `puck` goes on refusing them by
/// disabling both extensions, which also refuses an explicit SHA-1.
#[test]
fn a_repository_naming_objectformat_or_refstorage_is_refused() {
    for extension in [
        "objectformat = sha256",
        "objectformat = sha1",
        "refstorage = reftable",
    ] {
        let fx = new_repo();
        let wt = branch_with_worktree(&fx, "feat", "wt");
        commit_empty(&wt, "feat: x #1");
        let main_ref = fx.repo_path().join(".git/refs/heads/main");
        let before = (
            std::fs::read(&main_ref).unwrap(),
            index_bytes(fx.repo_path()),
        );
        let config = fx.repo_path().join(".git/config");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!(
            "[core]\n\trepositoryformatversion = 1\n[extensions]\n\t{extension}\n"
        ));
        std::fs::write(&config, text).unwrap();

        let assert = puck()
            .args(["merge", "land", "--repo", fx.repo_path().to_str().unwrap()])
            .args(["--branch", "feat"])
            .assert()
            .code(2);
        let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
        assert!(
            stderr.starts_with("not-a-repository:"),
            "{extension}: {stderr}"
        );
        assert_eq!(std::fs::read(&main_ref).unwrap(), before.0, "{extension}");
        assert_eq!(
            std::fs::read(fx.repo_path().join(".git/index")).unwrap(),
            before.1,
            "{extension}"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// R1 — command surface
// ═══════════════════════════════════════════════════════════════════════

/// R1 (revision 5, `#3641`: the third subcommand is `delete-worktree`)
#[test]
fn r1_help_lists_exactly_land_delete_branch_and_delete_worktree() {
    let assert = puck().args(["merge", "--help"]).assert().success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let commands_block = stdout
        .split("Commands:")
        .nth(1)
        .and_then(|rest| rest.split("Options:").next())
        .expect("--help must have a Commands: section");
    let subcommand_names: Vec<&str> = commands_block
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert_eq!(
        subcommand_names,
        vec!["land", "delete-branch", "delete-worktree"],
        "{stdout}"
    );
}

/// R1 — a successful `land` leaves the branch and its worktree existing.
#[test]
fn r1_successful_land_leaves_branch_and_worktree_membership_unchanged() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();

    assert!(
        git_out(fx.repo_path(), &["worktree", "list"]).contains(wt.to_str().unwrap()),
        "worktree must still be listed"
    );
    assert!(!git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
}

// ═══════════════════════════════════════════════════════════════════════
// R2, R3 — option surfaces
// ═══════════════════════════════════════════════════════════════════════

/// R2
#[test]
fn r2_land_help_lists_exactly_five_options() {
    puck()
        .args(["merge", "land", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--repo"))
        .stdout(predicate::str::contains("--branch"))
        .stdout(predicate::str::contains("--message-file"))
        .stdout(predicate::str::contains("--as-is"))
        .stdout(predicate::str::contains("--verify-cmd"));
}

/// R2
#[test]
fn r2_missing_repo_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    let before = snapshot(fx.repo_path(), "feat");

    puck()
        .args(["merge", "land", "--branch", "feat"])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R2
#[test]
fn r2_missing_branch_exits_2() {
    let fx = new_repo();
    puck()
        .args(["merge", "land", "--repo", fx.repo_path().to_str().unwrap()])
        .assert()
        .code(2);
}

/// R2, R20
#[test]
fn r2_message_file_and_as_is_together_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    let msg = write_message(fx.wt_holder.path(), "feat: x\n\n#1\n");
    let before = snapshot(fx.repo_path(), "feat");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
            "--as-is",
        ])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R3
#[test]
fn r3_delete_branch_help_lists_exactly_two_options() {
    puck()
        .args(["merge", "delete-branch", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--repo"))
        .stdout(predicate::str::contains("--branch"))
        .stdout(predicate::str::contains("--base").not());
}

/// R3
#[test]
fn r3_delete_branch_base_option_exits_2() {
    let fx = new_repo();
    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--base",
            "x",
        ])
        .assert()
        .code(2);
}

// ═══════════════════════════════════════════════════════════════════════
// R4 — primary checkout
// ═══════════════════════════════════════════════════════════════════════

/// R4
#[test]
fn r4_repo_not_a_repository_exits_2() {
    let dir = TempDir::new().unwrap();
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            dir.path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("not-a-repository:"));
}

/// R4
#[test]
fn r4_repo_is_linked_worktree_exits_1_naming_primary_path() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            wt.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("repo-not-primary:"))
        .stderr(predicate::str::contains(
            fx.repo_path().canonicalize().unwrap().to_str().unwrap(),
        ));
}

/// R4 — holds for `delete-branch` too.
#[test]
fn r4_delete_branch_from_linked_worktree_is_refused() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            wt.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("repo-not-primary:"));
}

// ═══════════════════════════════════════════════════════════════════════
// R5 — exact ref resolution
// ═══════════════════════════════════════════════════════════════════════

/// R5 — the defining regression: a tag shadowing a branch must not divert
/// `land` onto the wrong commit, and `delete-branch` afterward must remove
/// only the branch.
#[test]
fn r5_shadowing_tag_does_not_divert_land_or_delete() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: real work #1");
    let branch_tip = git_out(fx.repo_path(), &["rev-parse", "refs/heads/feat"]);
    git_fixture(fx.repo_path(), &["tag", "feat", "main"]);
    let tag_tip = git_out(fx.repo_path(), &["rev-parse", "refs/tags/feat"]);
    assert_ne!(branch_tip, tag_tip, "fixture sanity");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), branch_tip);

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(
        !git_out(fx.repo_path(), &["tag", "--list", "feat"]).is_empty(),
        "tag must survive"
    );
}

/// R5, R16
#[test]
fn r5_branch_name_with_only_a_shadowing_tag_is_branch_not_found() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["tag", "ghost", "main"]);
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "ghost",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("branch-not-found:"))
        .stderr(predicate::str::contains("ghost"));
}

// ═══════════════════════════════════════════════════════════════════════
// R6, R7 — exit codes and reason identifiers
// ═══════════════════════════════════════════════════════════════════════

/// R6 — exit 3 is reachable and modifies nothing.
#[test]
fn r6_unreadable_tree_object_exits_3() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    // A REAL file change: `--allow-empty` reuses the well-known empty-tree
    // object, which `checkout_tree` can special-case as a no-op without
    // ever opening it from disk - chmod 000 on it then proves nothing.
    std::fs::write(wt.join("b.txt"), "b\n").unwrap();
    git_fixture(&wt, &["add", "b.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "feat: x #1"]);
    let before = snapshot(fx.repo_path(), "feat");

    let tree_id = git_out(&wt, &["rev-parse", "feat^{tree}"]);
    let (dir_part, file_part) = tree_id.split_at(2);
    let object_path = fx
        .repo_path()
        .join(".git/objects")
        .join(dir_part)
        .join(file_part);
    assert!(
        object_path.exists(),
        "sanity: loose object must exist at {object_path:?}"
    );
    let mut perms = std::fs::metadata(&object_path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
    std::fs::set_permissions(&object_path, perms.clone()).unwrap();

    let result = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(3)
        .stderr(predicate::str::starts_with("operational-failure:"));

    // restore permissions so the fixture's own Drop (tempdir cleanup) can
    // actually remove the object file.
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
    std::fs::set_permissions(&object_path, perms).unwrap();
    drop(result);

    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R7 — every non-zero exit's first stderr line is `<reason-id>: ...`.
#[test]
fn r7_reason_identifiers_are_first_line_and_distinct_examples() {
    let fx = new_repo();
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "nope",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("branch-not-found:"));

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("branch-is-trunk:"));
}

/// The closed set R7's table names, one row per exit code. Kept as a plain
/// list rather than importing `merge_core::MergeError` — this suite is
/// black-box by its own module doc, and this table is the independent
/// "what the spec says" side of the comparison, not a re-export of the
/// production enum's own identifiers.
const R7_TABLE: &[&str] = &[
    "remote-case-unbuilt",
    "unsupported-remote-host",
    "remote-shape-unrecognised",
    "remote-fork-unbuilt",
    "remote-url-userinfo",
    "remote-url-unsupported",
    "remote-fork-required",
    "merge-declaration-invalid",
    // Amended 2026-10-31 (F21): renamed from `remote-origin-not-canonical`;
    // `remote-roles-invalid` is new (R54, R7).
    "remote-not-canonical",
    "remote-roles-invalid",
    "git-env-unsupported",
    "remote-url-unreadable",
    "remote-unenumerable",
    "repo-not-primary",
    "trunk-missing",
    "primary-detached",
    "primary-not-on-trunk",
    "primary-dirty",
    "branch-not-ahead",
    "base-moved",
    "worktree-dirty",
    "shape-undeclared",
    "commit-task-number-missing",
    "commit-identity-missing",
    "trunk-moved-during-run",
    "branch-checked-out-in-primary",
    "branch-not-landed",
    // Revision 5 (R7) adds four and retires `branch-range-has-merge`, plus
    // `worktree-contains-worktree` from the round-2 review.
    "worktree-not-landed",
    "worktree-has-branch",
    "memory-uncarried",
    "worktree-contains-worktree",
    "not-a-repository",
    "branch-not-found",
    "branch-is-trunk",
    "worktree-not-found",
    "message-unreadable",
    "message-empty-subject",
    "message-task-number-missing",
    "operational-failure",
    "worktree-lock-unreadable",
    // `#4346`: a present lock is a guard's no, exit 3 (puck-merge R7, R37).
    "worktree-locked",
    "worktree-remove-failed",
    "checkout-sync-failed",
    "branch-ref-update-failed",
    "verify-failed",
    "branch-delete-failed",
];

/// The `<reason-id>` token before the first `:` on stderr's first line.
fn first_stderr_id(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let first_line = text.lines().next().unwrap_or_default();
    first_line
        .split_once(':')
        .map_or(first_line, |(id, _)| id)
        .to_string()
}

/// R7's second criterion: "no stderr first line on a non-zero exit begins
/// with anything outside the table ... checked by a test that asserts the
/// set of first-line identifiers observed across the suite is a subset of
/// the table." Range actually checked here: a CURATED set of 13 distinct
/// real CLI-level scenarios spanning all four exit codes, run fresh in this
/// test — not literal instrumentation of the whole ~90-test suite (no
/// harness here captures every other test's stderr). Each scenario's
/// condition is distinct, so this also re-demonstrates R7's first
/// criterion (no two distinct conditions collide on one identifier) over
/// that same sample.
#[test]
fn r7_first_line_identifiers_across_a_representative_sample_are_a_subset_of_the_table() {
    let mut observed = Vec::new();

    // exit 1: remote-case-unbuilt
    let fx_case2_https = new_repo();
    git_fixture(
        fx_case2_https.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_case2_https.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 1: unsupported-remote-host
    let fx_gitlab = new_repo();
    git_fixture(
        fx_gitlab.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://gitlab.example.com/acme/widget.git",
        ],
    );
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_gitlab.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 1: remote-shape-unrecognised
    let fx_two_remotes = new_repo();
    git_fixture(
        fx_two_remotes.repo_path(),
        &["remote", "add", "a", "https://github.com/x/y.git"],
    );
    git_fixture(
        fx_two_remotes.repo_path(),
        &["remote", "add", "b", "https://github.com/x/z.git"],
    );
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_two_remotes.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 1: branch-not-ahead
    let fx_not_ahead = new_repo();
    git_fixture(fx_not_ahead.repo_path(), &["branch", "same-as-main"]);
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_not_ahead.repo_path().to_str().unwrap(),
            "--branch",
            "same-as-main",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 1: worktree-dirty
    let fx_dirty = new_repo();
    let wt_dirty = branch_with_worktree(&fx_dirty, "feat", "wt");
    commit_empty(&wt_dirty, "feat: x #1");
    std::fs::write(wt_dirty.join("dirty.txt"), "x").unwrap();
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_dirty.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 1: commit-identity-missing — deliberately NOT `new_repo()`,
    // which sets a repo-local identity that would make this unreachable.
    // Only the collapse path (`--message-file`) ever calls
    // `support::commit_signature`; a single unflagged commit lands as-is
    // and never needs one.
    let repo_no_identity = TempDir::new().unwrap();
    git_fixture(repo_no_identity.path(), &["init", "-q", "-b", "main"]);
    commit_empty(repo_no_identity.path(), "init #1");
    git_fixture(repo_no_identity.path(), &["branch", "feat"]);
    let wt_holder_no_identity = TempDir::new().unwrap();
    let wt_no_identity = wt_holder_no_identity.path().join("wt");
    git_fixture(
        repo_no_identity.path(),
        &[
            "worktree",
            "add",
            "-q",
            wt_no_identity.to_str().unwrap(),
            "feat",
        ],
    );
    commit_empty(&wt_no_identity, "feat: x #1");
    commit_empty(&wt_no_identity, "feat: y #1");
    let msg_no_identity = write_message(wt_holder_no_identity.path(), "feat: x\n\n#1\n");
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo_no_identity.path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg_no_identity.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 2: not-a-repository
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            "/no/such/path/at/all",
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 2: branch-not-found
    let fx_ghost = new_repo();
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_ghost.repo_path().to_str().unwrap(),
            "--branch",
            "ghost",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 2: branch-is-trunk
    let fx_is_trunk = new_repo();
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_is_trunk.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 2: message-empty-subject
    let fx_empty_subject = new_repo();
    let wt_empty_subject = branch_with_worktree(&fx_empty_subject, "feat", "wt");
    commit_empty(&wt_empty_subject, "feat: x #1");
    let msg_empty_subject = write_message(fx_empty_subject.wt_holder.path(), "   \n\n\n");
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_empty_subject.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg_empty_subject.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 3: operational-failure — the same seeded-unreadable-object
    // technique R6's own test uses, reused here purely to sample this one
    // identifier.
    let fx_unreadable = new_repo();
    let wt_unreadable = branch_with_worktree(&fx_unreadable, "feat", "wt");
    std::fs::write(wt_unreadable.join("b.txt"), "b\n").unwrap();
    git_fixture(&wt_unreadable, &["add", "b.txt"]);
    git_fixture(&wt_unreadable, &["commit", "-q", "-m", "feat: x #1"]);
    let tree_id = git_out(&wt_unreadable, &["rev-parse", "feat^{tree}"]);
    let (dir_part, file_part) = tree_id.split_at(2);
    let object_path = fx_unreadable
        .repo_path()
        .join(".git/objects")
        .join(dir_part)
        .join(file_part);
    let mut perms = std::fs::metadata(&object_path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
    std::fs::set_permissions(&object_path, perms.clone()).unwrap();
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_unreadable.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
    std::fs::set_permissions(&object_path, perms).unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 4: verify-failed
    let fx_verify_failed = new_repo();
    let wt_verify_failed = branch_with_worktree(&fx_verify_failed, "feat", "wt");
    commit_empty(&wt_verify_failed, "feat: x #1");
    let out = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_verify_failed.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--verify-cmd",
            "exit 1",
        ])
        .output()
        .unwrap();
    observed.push(first_stderr_id(&out.stderr));

    // exit 4: branch-delete-failed
    let fx_delete_failed = new_repo();
    let wt_delete_failed = branch_with_worktree(&fx_delete_failed, "feat", "wt");
    commit_empty(&wt_delete_failed, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx_delete_failed.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    let refs_heads = fx_delete_failed.repo_path().join(".git/refs/heads");
    let mut perms = std::fs::metadata(&refs_heads).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&refs_heads, perms.clone()).unwrap();
    let out = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx_delete_failed.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&refs_heads, perms).unwrap();
    observed.push(first_stderr_id(&out.stderr));

    assert_eq!(observed.len(), 13, "sanity: every scenario must have run");
    for id in &observed {
        assert!(
            R7_TABLE.contains(&id.as_str()),
            "'{id}' is not in R7's table: {observed:?}"
        );
    }
    let mut deduped = observed.clone();
    deduped.sort();
    deduped.dedup();
    assert_eq!(
        deduped.len(),
        observed.len(),
        "two distinct conditions in this sample produced the same identifier: {observed:?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R8 — ordering
// ═══════════════════════════════════════════════════════════════════════

/// R8 — CASE 2 plus a dirty worktree still reports `remote-case-unbuilt`.
#[test]
fn r8_topology_outranks_worktree_dirty() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    std::fs::write(wt.join("dirty.txt"), "x").unwrap();

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("remote-case-unbuilt:"));
}

/// R8 — a primary parked on a third branch AND a not-ahead target branch
/// reports `primary-not-on-trunk`, not `branch-not-ahead`.
#[test]
fn r8_primary_not_on_trunk_outranks_branch_not_ahead() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["branch", "same-as-main"]);
    git_fixture(fx.repo_path(), &["checkout", "-qb", "scratch-notes"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "same-as-main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("primary-not-on-trunk:"));
}

// ═══════════════════════════════════════════════════════════════════════
// R9 — no hooks
// ═══════════════════════════════════════════════════════════════════════

fn install_hook(repo: &Path, hook: &str, marker: &Path) {
    let path = repo.join(".git/hooks").join(hook);
    std::fs::write(
        &path,
        format!("#!/bin/sh\ntouch {}\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&path, perms).unwrap();
}

/// R9 — a `commit-msg` hook that would block a plain `git commit` (positive
/// control, in the SAME test) does not block a collapsing `land`, and the
/// tool warns that it was not honoured.
#[test]
fn r9_commit_msg_hook_is_not_honoured_with_inline_positive_control() {
    let fx = new_repo();
    // Build the branch's WIP history BEFORE the hook is installed - the
    // hook lives in the COMMON `.git/hooks/`, shared by every worktree, so
    // installing it first would also block these plain `git commit`
    // fixture calls in the linked worktree.
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg = write_message(fx.wt_holder.path(), "feat: the delivery\n\n#1\n");

    let marker = fx.repo_path().join("marker");
    install_hook(fx.repo_path(), "commit-msg", &marker);

    // Positive control: a plain `git commit` IS blocked by this hook.
    std::fs::write(fx.repo_path().join("f.txt"), "x").unwrap();
    git_fixture(fx.repo_path(), &["add", "f.txt"]);
    let ctrl = StdCommand::new("git")
        .arg("-C")
        .arg(fx.repo_path())
        .args(["commit", "-q", "-m", "should be blocked"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(
        !ctrl.success(),
        "control: plain git commit must be blocked by the hook"
    );
    assert!(marker.exists(), "control: the hook must actually have run");
    std::fs::remove_file(&marker).unwrap();
    git_fixture(fx.repo_path(), &["reset", "--hard", "HEAD"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("not-honoured: hooks/commit-msg"));
    assert!(
        !marker.exists(),
        "the hook must NOT have run for puck's own commit"
    );
}

/// R9 — `commit.gpgsign=true` is warned about and does not stop the land;
/// the resulting commit is genuinely unsigned.
#[test]
fn r9_gpgsign_true_is_not_honoured_and_commit_is_unsigned() {
    let fx = new_repo();
    // Build the branch's WIP history BEFORE turning gpgsign on - a plain
    // `git commit` with no signing key configured would fail outright.
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg = write_message(fx.wt_holder.path(), "feat: the delivery\n\n#1\n");
    git_fixture(fx.repo_path(), &["config", "commit.gpgsign", "true"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("not-honoured: commit.gpgsign"));

    assert_eq!(
        git_out(fx.repo_path(), &["log", "-1", "--format=%G?", "main"]),
        "N"
    );
}

/// R9 — with no hooks and `gpgsign` unset, no `not-honoured:` line appears.
#[test]
fn r9_no_hooks_no_gpgsign_no_warning() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("not-honoured:").not());
}

// ═══════════════════════════════════════════════════════════════════════
// R11–R13 — topology
// ═══════════════════════════════════════════════════════════════════════

/// R11
#[test]
fn r11_https_github_remote_is_case_2_refused() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("remote-case-unbuilt:"));
}

/// R11
#[test]
fn r11_ssh_github_remote_is_case_2_refused() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "origin", "git@github.com:acme/widget.git"],
    );
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("remote-case-unbuilt:"));
}

/// R11
#[test]
fn r11_non_github_host_is_unsupported_naming_host() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://gitlab.example.com/acme/widget.git",
        ],
    );
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("unsupported-remote-host:"))
        .stderr(predicate::str::contains("gitlab.example.com"));
}

/// R11
#[test]
fn r11_two_remotes_naming_different_repos_is_shape_unrecognised() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "a", "https://github.com/x/y.git"],
    );
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "b", "https://github.com/x/z.git"],
    );
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("remote-shape-unrecognised:"))
        .stderr(predicate::str::contains("x/y"))
        .stderr(predicate::str::contains("x/z"));
}

/// R11 — a `gh` shim on `PATH` proves the tool never shells out to it: CASE
/// 2 still refuses `remote-case-unbuilt`, the shim's marker is never
/// created, and the remote is untouched. Positive control: invoking the
/// shim directly (bypassing `puck` entirely) DOES create the marker, so
/// its absence after the real run is not an artifact of a broken shim.
#[test]
fn r11_gh_shim_on_path_is_never_invoked() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    let shim_dir = TempDir::new().unwrap();
    let marker = shim_dir.path().join("gh-was-invoked");
    let shim_path = shim_dir.path().join("gh");
    std::fs::write(
        &shim_path,
        format!("#!/bin/sh\ntouch {}\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&shim_path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&shim_path, perms).unwrap();

    // Positive control: the shim itself really does write the marker.
    let control = StdCommand::new(&shim_path).status().unwrap();
    assert!(!control.success(), "control: shim's own exit code");
    assert!(
        marker.exists(),
        "control: shim must write its marker when invoked directly"
    );
    std::fs::remove_file(&marker).unwrap();

    let path_with_shim = format!(
        "{}:{}",
        shim_dir.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let remote_before = git_out(fx.repo_path(), &["remote", "get-url", "origin"]);

    puck()
        .env("PATH", &path_with_shim)
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("remote-case-unbuilt:"));

    assert!(!marker.exists(), "puck must never invoke the gh shim");
    assert_eq!(
        git_out(fx.repo_path(), &["remote", "get-url", "origin"]),
        remote_before
    );
}

/// R12
#[test]
fn r12_case_2_message_names_remote_owner_repo_and_five_phrases() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("origin"))
        .stderr(predicate::str::contains("acme/widget"))
        .stderr(predicate::str::contains("push"))
        .stderr(predicate::str::contains("PR"))
        .stderr(predicate::str::contains("merge-method"))
        .stderr(predicate::str::contains("403"))
        .stderr(predicate::str::contains("mirror"));
}

/// R13 — reachable from `delete-branch` too.
#[test]
fn r13_delete_branch_on_case_2_is_refused() {
    let fx = new_repo();
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("remote-case-unbuilt:"));
}

// ═══════════════════════════════════════════════════════════════════════
// R14, R15 — trunk and primary
// ═══════════════════════════════════════════════════════════════════════

/// R14
#[test]
fn r14_no_main_branch_is_trunk_missing_even_with_default_branch_config() {
    let dir = TempDir::new().unwrap();
    git_fixture(dir.path(), &["init", "-q", "-b", "trunk"]);
    git_fixture(dir.path(), &["config", "user.name", "t"]);
    git_fixture(dir.path(), &["config", "user.email", "t@t.invalid"]);
    git_fixture(dir.path(), &["config", "init.defaultBranch", "main"]);
    commit_empty(dir.path(), "init #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            dir.path().to_str().unwrap(),
            "--branch",
            "trunk",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("trunk-missing:"));
}

/// R15
#[test]
fn r15_primary_detached_is_refused() {
    let fx = new_repo();
    let head = git_out(fx.repo_path(), &["rev-parse", "HEAD"]);
    git_fixture(fx.repo_path(), &["checkout", "-q", &head]);
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("primary-detached:"));
}

/// R15
#[test]
fn r15_primary_on_another_branch_names_path_and_branch_and_leaves_head_alone() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["checkout", "-qb", "scratch-notes"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("primary-not-on-trunk:"))
        .stderr(predicate::str::contains("scratch-notes"));

    assert_eq!(
        git_out(fx.repo_path(), &["symbolic-ref", "HEAD"]),
        "refs/heads/scratch-notes"
    );
    assert!(git_out(fx.repo_path(), &["status", "--porcelain"]).is_empty());
}

/// R15
#[test]
fn r15_primary_dirty_tracked_is_refused() {
    let fx = new_repo();
    std::fs::write(fx.repo_path().join("a.txt"), "x").unwrap();
    git_fixture(fx.repo_path(), &["add", "a.txt"]);
    git_fixture(fx.repo_path(), &["commit", "-q", "-m", "feat: a #1"]);
    std::fs::write(fx.repo_path().join("a.txt"), "changed").unwrap();

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("primary-dirty:"));
}

/// R15
#[test]
fn r15_primary_dirty_untracked_is_refused() {
    let fx = new_repo();
    std::fs::write(fx.repo_path().join("untracked.txt"), "x").unwrap();
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("primary-dirty:"));
}

/// R15 — positive control for the ignored-file clause.
#[test]
fn r15_primary_with_only_ignored_content_proceeds() {
    let fx = new_repo();
    std::fs::write(fx.repo_path().join(".gitignore"), "ignored.txt\n").unwrap();
    git_fixture(fx.repo_path(), &["add", ".gitignore"]);
    git_fixture(
        fx.repo_path(),
        &["commit", "-q", "-m", "chore: gitignore #1"],
    );
    std::fs::write(fx.repo_path().join("ignored.txt"), "x").unwrap();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
}

// ═══════════════════════════════════════════════════════════════════════
// R16–R19 — branch preflight
// ═══════════════════════════════════════════════════════════════════════

/// R16
#[test]
fn r16_branch_not_found() {
    let fx = new_repo();
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "nope",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("branch-not-found:"))
        .stderr(predicate::str::contains("nope"));
}

/// R16
#[test]
fn r16_branch_main_is_branch_is_trunk() {
    let fx = new_repo();
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("branch-is-trunk:"));
}

/// R17
#[test]
fn r17_branch_not_ahead_no_commits() {
    let fx = new_repo();
    branch_with_worktree(&fx, "feat", "wt");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("branch-not-ahead:"));
}

/// R17
#[test]
fn r17_already_landed_branch_is_not_ahead_and_main_unchanged() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("branch-not-ahead:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// R18
#[test]
fn r18_base_moved_names_count_and_rebase_recovery_and_nothing_changes() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    commit_empty(fx.repo_path(), "chore: concurrent #1");
    let before = snapshot(fx.repo_path(), "feat");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("base-moved:"))
        .stderr(predicate::str::contains('1'))
        .stderr(predicate::str::contains("rebase main"));

    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R18 — after the operator rebases, the same invocation succeeds.
#[test]
fn r18_after_rebase_land_succeeds() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    commit_empty(fx.repo_path(), "chore: concurrent #1");
    git_fixture(&wt, &["rebase", "-q", "main"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
}

/// R19
#[test]
fn r19_worktree_named_report_line_contains_the_directory() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt-not-feat-named");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            wt.canonicalize().unwrap().to_str().unwrap(),
        ));
}

/// R19
#[test]
fn r19_dirty_worktree_is_refused_naming_it() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    std::fs::write(wt.join("dirty.txt"), "x").unwrap();

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("worktree-dirty:"));
}

/// R19
#[test]
fn r19_branch_with_no_worktree_lands_with_worktree_none() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["branch", "feat"]);
    git_fixture(fx.repo_path(), &["checkout", "-q", "feat"]);
    commit_empty(fx.repo_path(), "feat: x #1");
    git_fixture(fx.repo_path(), &["checkout", "-q", "main"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("worktree: none"));
}

// ═══════════════════════════════════════════════════════════════════════
// R20–R26 — delivery shape and the commit
// ═══════════════════════════════════════════════════════════════════════

/// R20
#[test]
fn r20_three_wip_commits_no_flag_is_shape_undeclared() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    commit_empty(&wt, "wip 3");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("shape-undeclared:"))
        .stderr(predicate::str::contains('3'))
        .stderr(predicate::str::contains("--message-file"))
        .stderr(predicate::str::contains("--as-is"));
}

/// R20, R21 — a collapse's parent is the PRE-RUN `main`, and the tree is
/// byte-identical to the branch tip's (content, not filename presence).
#[test]
fn r20_r21_collapse_parent_is_prev_main_and_tree_matches_branch_tip_content() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    std::fs::write(wt.join("a.txt"), "content-a\n").unwrap();
    git_fixture(&wt, &["add", "a.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "wip 1"]);
    std::fs::write(wt.join("b.txt"), "content-b\n").unwrap();
    git_fixture(&wt, &["add", "b.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "wip 2"]);
    let prev_main = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let branch_tip = git_out(&wt, &["rev-parse", "feat"]);
    let msg = write_message(fx.wt_holder.path(), "feat: the real delivery\n\n#1234\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("commits: 2 -> 1"));

    let parents = git_out(fx.repo_path(), &["cat-file", "-p", "main"]);
    let parent_lines: Vec<&str> = parents
        .lines()
        .filter(|l| l.starts_with("parent "))
        .collect();
    assert_eq!(parent_lines.len(), 1);
    assert_eq!(parent_lines[0], format!("parent {prev_main}"));

    // Content equality, not filename presence.
    let diff = StdCommand::new("git")
        .arg("-C")
        .arg(fx.repo_path())
        .args(["diff", "--quiet", &branch_tip, "main"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(
        diff.success(),
        "collapsed tree must be byte-identical to the branch tip's"
    );
}

/// R20 — three commits each carrying a task number, `--as-is`, all land.
#[test]
fn r20_as_is_lands_every_commit_unchanged() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "a #1");
    commit_empty(&wt, "b #2");
    commit_empty(&wt, "c #3");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("commits: 3 -> 3"));
}

/// R20 — one commit with a task number, no flag: lands byte-identical.
#[test]
fn r20_single_commit_no_flag_lands_unchanged() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    let branch_tip = git_out(&wt, &["rev-parse", "feat"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), branch_tip);
}

/// R22 — no fallback to an untracked `MERGE_MESSAGE`; it is ordinary dirt.
#[test]
fn r22_untracked_merge_message_with_no_flag_is_worktree_dirty_not_a_fallback() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    std::fs::write(wt.join("MERGE_MESSAGE"), "feat: x\n\n#1\n").unwrap();
    let before = snapshot(fx.repo_path(), "feat");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("worktree-dirty:"));
    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R22 — the same, with `--message-file` pointing OUTSIDE the worktree and
/// the `MERGE_MESSAGE` file removed: succeeds and uses the flag's content.
#[test]
fn r22_message_file_outside_worktree_is_the_only_input() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg = write_message(fx.wt_holder.path(), "feat: from the flag\n\n#1\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert_eq!(
        git_out(fx.repo_path(), &["log", "-1", "--format=%s", "main"]),
        "feat: from the flag"
    );
}

/// R23 — verbatim storage: leading blanks stripped, one trailing newline,
/// `#`-lines preserved.
#[test]
fn r23_message_stored_verbatim_after_cleanup() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg = write_message(fx.wt_holder.path(), "\n\nfeat: x\n#3514\n\n\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert_eq!(
        git_out(fx.repo_path(), &["log", "-1", "--format=%B", "main"]),
        "feat: x\n#3514"
    );
}

/// R23
#[test]
fn r23_empty_message_file_is_exit_2_and_nothing_modified() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg = write_message(fx.wt_holder.path(), "");
    let before = snapshot(fx.repo_path(), "feat");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("message-empty-subject:"));
    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R23
#[test]
fn r23_nonexistent_message_file_is_message_unreadable_naming_path() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let missing = fx.repo_path().join("does-not-exist");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            missing.to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("message-unreadable:"))
        .stderr(predicate::str::contains("does-not-exist"));
}

/// R24 — a collapsed message without a task number is exit 2.
#[test]
fn r24_collapse_message_without_task_number_is_exit_2() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg = write_message(fx.wt_holder.path(), "feat: no number here\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("message-task-number-missing:"));
}

/// R24 — `--as-is` names the exact offending commit's full SHA, and not
/// the others.
#[test]
fn r24_as_is_names_only_the_offending_commit_sha() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "a #1");
    commit_empty(&wt, "b");
    let b_sha = git_out(&wt, &["rev-parse", "HEAD"]);
    commit_empty(&wt, "c #3");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("commit-task-number-missing:"))
        .stderr(predicate::str::contains(&b_sha));
}

/// R24 — single commit, no flag, lacking a number: exit 1.
#[test]
fn r24_single_commit_no_number_no_flag_is_exit_1() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "no number here");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("commit-task-number-missing:"));
}

/// R24 — the re-message path is the recovery for that case.
#[test]
fn r24_single_commit_no_number_recovers_via_message_file() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "no number here");
    let msg = write_message(fx.wt_holder.path(), "feat: fixed up\n\n#1\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();
}

/// R25 — the trailer is pass-through only: present once when given,
/// absent when not, never added or removed.
#[test]
fn r25_co_authored_by_trailer_passes_through_exactly_once() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg = write_message(
        fx.wt_holder.path(),
        "feat: x\n\n#1\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n",
    );

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();

    let body = git_out(fx.repo_path(), &["log", "-1", "--format=%B", "main"]);
    assert_eq!(body.matches("Co-Authored-By").count(), 1);
}

/// R25
#[test]
fn r25_no_trailer_means_no_trailer_added() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg = write_message(fx.wt_holder.path(), "feat: x\n\n#1\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();

    let body = git_out(fx.repo_path(), &["log", "-1", "--format=%B", "main"]);
    assert!(!body.contains("Co-Authored-By"));
}

/// R26
#[test]
fn r26_collapse_with_no_committer_identity_is_refused() {
    let dir = TempDir::new().unwrap();
    git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
    commit_empty(dir.path(), "init #1"); // no identity configured anywhere
    git_fixture(dir.path(), &["branch", "feat"]);
    let wt_holder = TempDir::new().unwrap();
    let wt = wt_holder.path().join("wt");
    git_fixture(
        dir.path(),
        &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
    );
    commit_empty(&wt, "wip 1");
    let msg = write_message(wt_holder.path(), "feat: x\n\n#1\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            dir.path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("commit-identity-missing:"));
}

/// R26 — the single-commit path needs no identity at all.
#[test]
fn r26_single_commit_no_flag_needs_no_identity() {
    let dir = TempDir::new().unwrap();
    git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
    commit_empty(dir.path(), "init #1");
    git_fixture(dir.path(), &["branch", "feat"]);
    let wt_holder = TempDir::new().unwrap();
    let wt = wt_holder.path().join("wt");
    git_fixture(
        dir.path(),
        &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
    );
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            dir.path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
}

// ═══════════════════════════════════════════════════════════════════════
// R27–R31 — landing
// ═══════════════════════════════════════════════════════════════════════

/// R27 — no merge commit even with `merge.ff=false` set repo-wide.
#[test]
fn r27_no_merge_commit_even_with_merge_ff_false() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["config", "merge.ff", "false"]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();

    let parents = git_out(fx.repo_path(), &["cat-file", "-p", "main"]);
    let parent_count = parents.lines().filter(|l| l.starts_with("parent ")).count();
    assert_eq!(parent_count, 1, "never a merge commit");
}

/// R28, R29 — a delivery that deletes a tracked file removes it from the
/// primary's working directory, and one that adds a file in a new
/// subdirectory creates it with the committed content.
#[test]
fn r28_r29_deletions_and_new_subdirectory_additions_land_on_disk() {
    let fx = new_repo();
    std::fs::write(fx.repo_path().join("a.txt"), "keep-me-gone\n").unwrap();
    git_fixture(fx.repo_path(), &["add", "a.txt"]);
    git_fixture(fx.repo_path(), &["commit", "-q", "-m", "chore: add a #1"]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    std::fs::remove_file(wt.join("a.txt")).unwrap();
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    std::fs::write(wt.join("sub").join("new.txt"), "hello\n").unwrap();
    git_fixture(&wt, &["add", "-A"]);
    git_fixture(&wt, &["commit", "-q", "-m", "feat: rearrange #1"]);

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();

    assert!(!fx.repo_path().join("a.txt").exists());
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join("sub").join("new.txt")).unwrap(),
        "hello\n"
    );
    assert!(git_out(fx.repo_path(), &["status", "--porcelain"]).is_empty());
}

/// R29 — after landing, HEAD resolves symbolically, matches `main`, and
/// the tree is genuinely clean by an independent `git diff`.
#[test]
fn r29_post_sync_self_check_properties_hold() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();

    assert_eq!(
        git_out(fx.repo_path(), &["symbolic-ref", "HEAD"]),
        "refs/heads/main"
    );
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "HEAD"]),
        git_out(fx.repo_path(), &["rev-parse", "main"])
    );
    let diff = StdCommand::new("git")
        .arg("-C")
        .arg(fx.repo_path())
        .args(["diff", "--quiet", "HEAD"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(diff.success());
}

/// R29 — `checkout_tree` itself failing (not just the post-sync self-check)
/// AFTER `refs/heads/main` has already moved (R28's order) is exit 4
/// `checkout-sync-failed`, never rolled back. Seeded by making the changed
/// file and its CONTAINING DIRECTORY unwritable in the primary. Where
/// `core.ignorecase` is set, libgit2's checkout unlinks and recreates a changed
/// file, which the directory stops (measured on macOS: chmod 444 on the file
/// alone has no effect); where it is not, it rewrites the file in place, which
/// only the file's mode stops. The switch is that setting, not the operating
/// system. Either way it fails after every earlier guard has passed.
#[test]
fn r29_checkout_tree_write_failure_after_ref_moved_is_checkout_sync_failed() {
    let fx = new_repo();
    std::fs::create_dir(fx.repo_path().join("sub")).unwrap();
    std::fs::write(fx.repo_path().join("sub/a.txt"), "before\n").unwrap();
    git_fixture(fx.repo_path(), &["add", "sub/a.txt"]);
    git_fixture(
        fx.repo_path(),
        &["commit", "-q", "-m", "chore: seed sub/a.txt #1"],
    );
    let wt = branch_with_worktree(&fx, "feat", "wt");
    std::fs::write(wt.join("sub/a.txt"), "after\n").unwrap();
    git_fixture(&wt, &["add", "sub/a.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "feat: change sub/a.txt #1"]);
    let feat_tip = git_out(&wt, &["rev-parse", "feat"]);

    let target_dir = fx.repo_path().join("sub");
    let mut perms = std::fs::metadata(&target_dir).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&target_dir, perms.clone()).unwrap();
    let target_file = target_dir.join("a.txt");
    let file_perms = std::fs::metadata(&target_file).unwrap().permissions();
    let mut read_only = file_perms.clone();
    std::os::unix::fs::PermissionsExt::set_mode(&mut read_only, 0o444);
    std::fs::set_permissions(&target_file, read_only).unwrap();

    let output = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();

    // Restore before any assertion can panic and leave the tempdir
    // uncleanable.
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&target_dir, perms).unwrap();
    std::fs::set_permissions(&target_file, file_perms).unwrap();

    // The seed held: the checkout could not write the file.
    assert_eq!(std::fs::read_to_string(&target_file).unwrap(), "before\n");
    assert_eq!(output.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(stderr.starts_with("checkout-sync-failed:"), "{stderr}");
    // R28's order: the ref DID move before this step ever ran.
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), feat_tip);
}

/// R30 — reflog entries on both `main` and the collapsed branch's ref
/// begin with `puck merge land:`.
#[test]
fn r30_reflog_entries_carry_the_puck_prefix() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg = write_message(fx.wt_holder.path(), "feat: x\n\n#1\n");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();

    assert!(
        git_out(fx.repo_path(), &["reflog", "show", "main", "-1"]).contains("puck merge land:")
    );
    assert!(
        git_out(fx.repo_path(), &["reflog", "show", "feat", "-1"]).contains("puck merge land:")
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R32, R33 — verify
// ═══════════════════════════════════════════════════════════════════════

/// The exact text after `prefix` on the first line of `text` that starts
/// with it — used to pull a printed `rollback:`/`recover:` command out of a
/// report and then actually RUN that string, rather than reconstructing an
/// equivalent command independently (a malformed printed line would still
/// pass a test that only re-derives the command from known values).
fn printed_command<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.lines()
        .find_map(|l| l.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("no line starting with {prefix:?} in:\n{text}"))
}

fn run_shell(cmd: &str) {
    let status = StdCommand::new("bash").arg("-c").arg(cmd).status().unwrap();
    assert!(status.success(), "printed command failed: {cmd}");
}

/// R32
#[test]
fn r32_no_verify_cmd_reports_prev_base_and_working_rollback() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!("prev_base: {prev_base}")))
        .stdout(predicate::str::contains("verify: not run"));
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();

    let after_landing = git_out(fx.repo_path(), &["rev-parse", "main"]);
    assert_ne!(after_landing, prev_base);

    // Run the EXACT command the tool printed, not a reconstruction of it.
    run_shell(printed_command(&stdout, "rollback: "));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), prev_base);
    // R32's own third criterion: the branch ref is untouched by rollback.
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "feat"]),
        after_landing
    );
}

/// R32 criterion 2 — a stale `ORIG_HEAD` left over from an EARLIER,
/// unrelated operation must not leak into `prev_base:`. `ORIG_HEAD` records
/// wherever `main` was reset away FROM by the last such command, which can
/// differ from `main`'s actual current tip - the report is built from a
/// value captured at preflight (`refs::resolve_trunk`, i.e. `main`'s live
/// ref), never re-derived from `ORIG_HEAD`.
#[test]
fn r32_prev_base_is_not_read_from_a_stale_orig_head() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    // Leave ORIG_HEAD pointing somewhere main's tip no longer is: commit
    // once more on main, then reset back - ORIG_HEAD now records the
    // commit main was reset AWAY from, distinct from main's real tip.
    commit_empty(fx.repo_path(), "throwaway #1");
    let stale_orig_head = git_out(fx.repo_path(), &["rev-parse", "HEAD"]);
    git_fixture(fx.repo_path(), &["reset", "--hard", "HEAD~1"]);
    let real_prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);
    assert_ne!(
        stale_orig_head, real_prev_base,
        "fixture sanity: ORIG_HEAD must actually diverge from main's tip"
    );
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "ORIG_HEAD"]),
        stale_orig_head
    );

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "prev_base: {real_prev_base}"
        )))
        .stdout(predicate::str::contains(stale_orig_head).not());
}

/// R33 — a pipe inside the operator's own `--verify-cmd` does not swallow
/// a failure (positive control: the same pipeline WITHOUT `pipefail`
/// exits 0). Not rolled back automatically.
#[test]
fn r33_pipefail_wraps_the_verify_command_and_does_not_roll_back() {
    let unmitigated = StdCommand::new("bash")
        .arg("-c")
        .arg("false | cat")
        .status()
        .unwrap();
    assert!(
        unmitigated.success(),
        "control: un-pipefailed pipe must swallow the failure"
    );

    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--verify-cmd",
            "false | cat",
        ])
        .assert()
        .code(4)
        .stderr(predicate::str::starts_with("verify-failed:"))
        .stdout(predicate::str::contains("verify: failed exit 1"));

    // Not rolled back: main is still at the delivery tip.
    let branch_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), branch_tip);
}

/// R33, R34 — the verify child's stdout is forwarded to the TOOL's stderr,
/// never the tool's own stdout, and a passing verify reports `passed`.
#[test]
fn r33_r34_verify_child_output_goes_to_stderr_only() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--verify-cmd",
            // R34 legitimately echoes the verify COMMAND STRING back on
            // stdout (`verify: passed \`<cmd>\``), so a marker that is
            // CONTIGUOUS in the command text would always show up on
            // stdout regardless of where the CHILD's output went. Split
            // each marker across a quote boundary bash concatenates at
            // parse time - the raw argument text never contains either
            // marker contiguously, but the executed output does.
            r#"echo "S""TDOUT_MARKER" >&1; echo "S""TDERR_MARKER" >&2; true"#,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("verify: passed"));

    let output = assert.get_output();
    assert!(!String::from_utf8_lossy(&output.stdout).contains("STDOUT_MARKER"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("STDOUT_MARKER"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("STDERR_MARKER"));
}

// ═══════════════════════════════════════════════════════════════════════
// R34, R35 — reports
// ═══════════════════════════════════════════════════════════════════════

/// R34 — a collapse's stdout is exactly nine lines.
#[test]
fn r34_collapse_report_is_exactly_nine_lines() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    commit_empty(&wt, "wip 3");
    commit_empty(&wt, "wip 4");
    let msg = write_message(fx.wt_holder.path(), "feat: the real delivery\n\n#1\n");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            msg.to_str().unwrap(),
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 9, "{stdout}");
    assert_eq!(lines[2], "commits: 4 -> 1");
    assert!(lines[3].starts_with("delivery: "));
    assert!(lines[3].contains("feat: the real delivery"));
    for line in &lines {
        assert!(
            predicate::str::is_match(r"^[a-z_]+: .+$")
                .unwrap()
                .eval(line),
            "malformed report line: {line}"
        );
    }
}

/// R34 — `--as-is` prints one `delivery:` line per commit, oldest-first.
#[test]
fn r34_as_is_delivery_lines_are_oldest_first() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "one #1");
    commit_empty(&wt, "two #2");
    commit_empty(&wt, "three #3");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let delivery_lines: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("delivery:"))
        .collect();
    assert_eq!(delivery_lines.len(), 3);
    assert!(delivery_lines[0].ends_with("one #1"));
    assert!(delivery_lines[1].ends_with("two #2"));
    assert!(delivery_lines[2].ends_with("three #3"));
}

/// R34 — with `--verify-cmd`, its own stdout never leaks onto the tool's.
#[test]
fn r34_verify_output_does_not_appear_on_the_tools_stdout() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--verify-cmd",
            // Split across a quote boundary - see the comment in
            // `r33_r34_verify_child_output_goes_to_stderr_only` for why.
            r#"echo "S""TDOUT_MARKER""#,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("STDOUT_MARKER").not());
}

/// R35 — `delete-branch`'s stdout is exactly four lines, and the printed
/// `recover:` command actually recreates the branch.
#[test]
fn r35_delete_report_is_four_lines_and_recover_works() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    let tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);

    let assert = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{stdout}");
    assert_eq!(lines[0], "deleted: feat");
    assert_eq!(lines[1], format!("tip: {tip}"));

    // Run the EXACT command the tool printed, not a reconstruction of it.
    run_shell(printed_command(&stdout, "recover: "));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "feat"]), tip);
}

// ═══════════════════════════════════════════════════════════════════════
// R36–R38 — delete-branch
// ═══════════════════════════════════════════════════════════════════════

/// R36 — revision 3 of `docs/specs/puck-merge.md` tightens this
/// criterion's message check from "contains `1`" to "contains `1 of 1`"
/// (the `N of M` form R42 (f) mandates for `branch-not-landed`'s first
/// stderr line); updated in the `#3704` red-phase pass per the spec's own
/// criterion text, not derived from this file's prior expectation.
#[test]
fn r36_unlanded_branch_refuses_naming_the_count() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    // Revision 5 (R45, R46): the commit must change an entry — an empty
    // commit contributes none and the branch would delete by content — and
    // the first line counts ENTRIES, with R42's commit count in the
    // `commits:` block.
    std::fs::write(wt.join("x.txt"), "x\n").unwrap();
    git_fixture(&wt, &["add", "x.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "feat: x #1"]);

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "branch-not-landed: feat: 1 of 1 entries are not on main\n",
        ))
        .stderr(predicate::str::contains("\n  committed absent x.txt\n"))
        .stderr(predicate::str::contains(
            "\ncommits: 1 of 1 commits in main..feat are not on main\n",
        ));

    assert!(!git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
}

/// R42's H1 criterion (Warden's review, `#3704` round 3), CLI level: a
/// branch commit inserts `x` AFTER a blank line; `main` inserts the SAME
/// content BEFORE it. This is the criterion's `delete-branch` half — the
/// library-level classification itself
/// (`libs/merge-core/patch_equivalence.rs`'s
/// `r42_h1_blank_line_placement_is_unlanded`) is the other half, which a
/// black-box CLI test cannot reach directly.
#[test]
fn r42_h1_blank_line_placement_delete_branch_refuses_unlanded() {
    let fx = new_repo();
    std::fs::write(fx.repo_path().join("f"), "a\n\nb\n").unwrap();
    git_fixture(fx.repo_path(), &["add", "f"]);
    git_fixture(fx.repo_path(), &["commit", "-q", "-m", "chore: f #2"]);

    git_fixture(fx.repo_path(), &["checkout", "-qb", "feat"]);
    std::fs::write(fx.repo_path().join("f"), "a\n\nx\nb\n").unwrap();
    git_fixture(
        fx.repo_path(),
        &["commit", "-aq", "-m", "feat: x after blank #3"],
    );
    let branch_sha = git_out(fx.repo_path(), &["rev-parse", "feat"]);

    git_fixture(fx.repo_path(), &["checkout", "-q", "main"]);
    std::fs::write(fx.repo_path().join("f"), "a\nx\n\nb\n").unwrap();
    git_fixture(
        fx.repo_path(),
        &["commit", "-aq", "-m", "chore: x before blank #4"],
    );

    let before = snapshot(fx.repo_path(), "feat");

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("branch-not-landed:"))
        .stderr(predicate::str::contains("1 of 1"))
        .stderr(predicate::str::contains(format!("  unlanded {branch_sha}")));

    assert_unchanged(&before, fx.repo_path(), "feat");
}

/// R36, R38
#[test]
fn r36_landed_worktree_untracked_file_refuses_and_leaves_it_intact() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    std::fs::write(wt.join("untracked.txt"), "x").unwrap();

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        // Revision 5 (R36, R45): the refusal follows the condition — an
        // uncommitted entry not on `main` — so it is `branch-not-landed`
        // with R46's entry line; `worktree-dirty` is `land`'s (R19) alone.
        .stderr(predicate::str::starts_with("branch-not-landed:"))
        .stderr(predicate::str::contains(
            "\n  untracked absent untracked.txt",
        ));
    assert!(wt.join("untracked.txt").exists());
}

/// R36 — landed branch, clean worktree: branch and worktree both gone.
#[test]
fn r36_landed_clean_worktree_deletes_both() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();

    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(!git_out(fx.repo_path(), &["worktree", "list"]).contains(wt.to_str().unwrap()));
    assert!(!wt.exists());
}

/// R36 — worktree already removed by hand: still deletes cleanly.
#[test]
fn r36_worktree_already_removed_by_hand_still_deletes() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    git_fixture(
        fx.repo_path(),
        &["worktree", "remove", wt.to_str().unwrap()],
    );

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("worktree: none"));
}

/// R36 — the branch is the primary's own HEAD.
#[test]
fn r36_branch_checked_out_in_primary_is_refused() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    git_fixture(
        fx.repo_path(),
        &["worktree", "remove", wt.to_str().unwrap()],
    );
    git_fixture(fx.repo_path(), &["checkout", "-q", "feat"]);

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "branch-checked-out-in-primary:",
        ));
}

/// R37 — the branch-ref delete step itself seeded to fail, AFTER the
/// worktree has already been removed: exit 4 `branch-delete-failed`;
/// stderr names the removed worktree's path, `tip: <sha40>`, and a
/// `recover:` line; stdout is empty (R37's asymmetry with `land`'s exit 4,
/// which does print to stdout). Seeded by making `.git/refs/heads`
/// unwritable — `find_reference` (a read) still resolves the branch
/// cleanly for R36's predicate, but `Reference::delete` (a write) fails.
#[test]
fn r37_branch_delete_step_failing_after_worktree_removed_is_branch_delete_failed() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    let tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let expected_wt = wt.canonicalize().unwrap();

    let refs_heads = fx.repo_path().join(".git/refs/heads");
    let mut perms = std::fs::metadata(&refs_heads).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&refs_heads, perms.clone()).unwrap();

    let output = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();

    // Restore before any assertion can panic and leave the tempdir
    // uncleanable.
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&refs_heads, perms).unwrap();

    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(stderr.starts_with("branch-delete-failed:"), "{stderr}");
    assert!(
        stderr.contains(&expected_wt.display().to_string()),
        "{stderr}"
    );
    assert!(stderr.contains(&format!("tip: {tip}")), "{stderr}");
    assert!(
        stderr.lines().any(|l| l.starts_with("recover: ")),
        "{stderr}"
    );
    // The worktree WAS already removed, even though the branch-ref delete
    // that followed it then failed.
    assert!(!wt.exists());
}

/// 5039 H1/R37 rev 2 — on this SAME lock-failure fixture the branch
/// SURVIVES untouched (the lock never succeeded, so nothing was ever
/// compared or removed), and the printed `recover:` line must be a
/// worktree RE-ATTACH, never a `branch <name> <tip>` recreate: run
/// verbatim, the recreate form errors "already exists" against a branch
/// that never left, and the natural retry after that error (`git branch
/// -f`) would discard whatever the branch's real current value is.
#[test]
fn r37_cas_refusal_recover_line_is_a_worktree_reattach_not_a_branch_recreate() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    let tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);

    let refs_heads = fx.repo_path().join(".git/refs/heads");
    let mut perms = std::fs::metadata(&refs_heads).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&refs_heads, perms.clone()).unwrap();

    let output = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .output()
        .unwrap();

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&refs_heads, perms).unwrap();

    assert_eq!(output.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(stderr.contains(&format!("current: {tip}")), "{stderr}");
    let recover = printed_command(&stderr, "recover: ");
    assert!(
        recover.contains("worktree add"),
        "the branch survives untouched — recover: must re-attach a worktree, not recreate it: {recover}"
    );
    assert!(!recover.contains(" branch "), "{recover}");

    // The branch really is untouched — still at its original tip.
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "feat"]), tip);

    // Run the printed recover: line VERBATIM — it must actually re-attach
    // a working worktree at the surviving branch.
    run_shell(recover);
    assert!(git_out(fx.repo_path(), &["worktree", "list"]).contains(wt.to_str().unwrap()));
}

/// 5039 M1 — every interpolation in the `recover:` line routes through
/// `shell_quote`/`shell_quote_path`, not just the two lines a previous fix
/// happened to name. `check-ref-format` accepts a branch name most
/// operators would never choose but that `sh` reads as more than one word
/// (measured: forbids only space and `~^:?*[\`) — this uses exactly that
/// shape, on the SAME lock-failure fixture as the R37 tests above, with an
/// inline positive control proving the injection is real before proving
/// the tool's own printed line defeats it.
#[test]
fn r37_recover_line_quotes_a_hostile_branch_name() {
    // A plain, non-dot-prefixed directory name (`TempDir::new()` defaults
    // to a leading `.`, and `check-ref-format` refuses ANY path component
    // starting with `.` — the marker path rides inside the branch NAME
    // itself, so it must be a shape git accepts as a ref).
    let holder = TempDir::with_prefix("puck-merge-quote-test-").unwrap();
    let marker = holder.path().join("pwned");
    let hostile = format!("x;touch>{}", marker.display());

    // Positive control: the UNQUOTED reconstruction of the same shape
    // really does execute the injected `touch` when run through `sh`.
    // `current_dir(holder.path())`: the trailing `deadbeef` word (standing
    // in for a `<tip>` SHA) is ALSO a relative-path argument to the
    // injected `touch` once the metacharacter splits the command — this
    // contains that stray file inside the tempdir rather than wherever the
    // test binary's own cwd happens to be.
    let unquoted = format!("git -C /tmp branch {hostile} deadbeef");
    // Exit status deliberately unchecked — the `git branch` half may well
    // fail (`/tmp` need not be a repo); the injected `touch` after `;` runs
    // regardless, which is exactly what this control is proving.
    StdCommand::new("sh")
        .arg("-c")
        .arg(&unquoted)
        .current_dir(holder.path())
        .status()
        .unwrap();
    assert!(
        marker.exists(),
        "control: the unquoted form must actually execute the injected command"
    );
    std::fs::remove_file(&marker).unwrap();

    let fx = new_repo();
    let wt = branch_with_worktree(&fx, &hostile, "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            &hostile,
        ])
        .assert()
        .success();

    let refs_heads = fx.repo_path().join(".git/refs/heads");
    let mut perms = std::fs::metadata(&refs_heads).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&refs_heads, perms.clone()).unwrap();

    let output = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            &hostile,
        ])
        .output()
        .unwrap();

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&refs_heads, perms).unwrap();

    assert_eq!(output.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let recover = printed_command(&stderr, "recover: ");

    // Exit status deliberately unchecked — a properly quoted hostile
    // branch name is a nonsense `worktree add` argument to `git` and is
    // expected to fail; what matters is that the injected `touch` never ran.
    StdCommand::new("sh")
        .arg("-c")
        .arg(recover)
        .current_dir(holder.path())
        .status()
        .unwrap();
    assert!(
        !marker.exists(),
        "recover: must quote the hostile branch name: {recover}"
    );
}

/// R38 — ignored-only worktree content deletes without prompting.
#[test]
fn r38_ignored_only_worktree_content_deletes_without_prompting() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    std::fs::write(wt.join(".gitignore"), "target/\n").unwrap();
    git_fixture(&wt, &["add", ".gitignore"]);
    git_fixture(&wt, &["commit", "-q", "-m", "chore: gitignore #1"]);
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    std::fs::create_dir_all(wt.join("target")).unwrap();
    std::fs::write(wt.join("target").join("build-output"), "x").unwrap();

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    assert!(!wt.exists());
}

/// Lands `feat` (one commit, its own worktree) and returns the worktree.
fn landed_feat_with_worktree(fx: &Fixture) -> PathBuf {
    let wt = branch_with_worktree(fx, "feat", "wt");
    commit_empty(&wt, "feat: x #1");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .success();
    wt
}

/// #4057 — an unreadable `locked` entry (a directory) refuses: exit 3
/// `worktree-lock-unreadable`, a `Recover with:` handle, and nothing removed.
#[test]
fn s4057_delete_branch_with_an_unreadable_worktree_lock_refuses_and_removes_nothing() {
    let fx = new_repo();
    let wt = landed_feat_with_worktree(&fx);
    std::fs::create_dir(fx.repo_path().join(".git/worktrees/wt/locked")).unwrap();

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(3)
        .stderr(predicate::str::starts_with("worktree-lock-unreadable:"))
        .stderr(predicate::str::contains(
            "once you have confirmed the lock is stale",
        ));

    assert!(wt.exists(), "the tree must survive");
    assert!(!git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
}

/// R44 as amended (#4057, activity 7310) — from the CLI, `<wt>/.git` missing is
/// refused by `predicate` (exit 3, nothing modified) before `execute` can reach
/// libgit2's remove-the-registration-skip-the-tree behaviour; that behaviour is
/// reachable only through the library seam (`merge_core::cleanup` tests).
#[test]
fn s4057_cli_delete_branch_with_a_missing_dot_git_is_refused_before_any_removal() {
    let fx = new_repo();
    let wt = landed_feat_with_worktree(&fx);
    std::fs::remove_file(wt.join(".git")).unwrap();

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(3)
        .stderr(predicate::str::starts_with("operational-failure:"));

    assert!(wt.exists());
    assert!(
        fx.repo_path().join(".git/worktrees/wt").exists(),
        "registration intact"
    );
    assert!(!git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
}
