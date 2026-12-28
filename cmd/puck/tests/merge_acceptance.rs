// The root `clippy.toml` carve-out (`allow-unwrap-in-tests`) only reaches
// code inside `#[test]` functions themselves; this file's fixture helpers
// sit outside them, so they need their own `#[expect]` — matching
// `cmd/puck/tests/merge.rs`'s identical pattern.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test fixtures; a broken fixture should panic, not propagate"
)]

//! Black-box acceptance tests for `puck merge` (#3514), RE-DERIVED by
//! Glitch from `docs/specs/puck-merge.md` (R1–R43, the S-* scenario table)
//! after the `gix` → `git2` rewrite replaced both the prose skill and the
//! prior suite as authority. Nothing in this file was derived from
//! `plugin-public/skills/merge/SKILL.md` (stale, reconciled separately) or
//! from reading `libs/merge-core/**` / `cmd/puck/merge.rs` for behaviour.
//!
//! Every assertion crosses the CLI's process boundary: `assert_cmd`
//! invokes the real `puck` binary against real git repos built with plain
//! `git` subprocess calls in `tempfile::tempdir()`, and results are read
//! back with plain `git` afterward, or through the CLI's own stdout/stderr.
//! No `merge_core` type is constructed or called here, and no assertion
//! was ported from the implementer's own suite.
//!
//! **Sanctioned reads, declared:**
//! - `docs/specs/puck-merge.md` in full — the spec is the authority this
//!   suite derives from.
//! - `cmd/puck/tests/merge.rs` (the implementer's own black-box suite),
//!   read ONLY for its fixture plumbing, never for expected behaviour: the
//!   `Fixture { repo, wt_holder }` split (a worktree must live OUTSIDE the
//!   primary's own working directory or the primary's own `git status`
//!   sees it as untracked — confirmed the hard way while deriving this
//!   suite independently), the `fake_home()` pattern and its doc comment's
//!   claim that `git2::Repository::signature()` reads config only, never
//!   `GIT_AUTHOR_*`/`GIT_COMMITTER_*` env vars (so identity for a collapse
//!   commit must be set via `git config user.name`/`user.email`, and
//!   isolated via `HOME`/`XDG_CONFIG_HOME` to keep the machine's real
//!   identity from leaking in), and the `Snapshot`/`assert_unchanged`
//!   no-modification-invariant shape. No assertion or fixture value in
//!   this file was copied from that suite's test bodies.
//! - `libs/merge-core/Cargo.toml`, `libs/merge-core/*.rs` (grep only, for
//!   `Command::new("git")` occurrences and their surrounding
//!   `#[cfg(test)]` blocks) and a `cargo deny check` run — these three
//!   reads exist ONLY to execute R10's own three literal acceptance
//!   criteria as written (a manifest dependency check and two grep/tool
//!   commands the requirement itself specifies), never to learn behaviour.
//!   No assertion in this file is drawn from what any `libs/merge-core`
//!   function does.
//! - `libs/merge-core/cleanup.rs` and `libs/merge-core/error.rs`
//!   (`#3704` red-phase pass, "the shipped
//!   implementation … read as evidence of what the predicate computes
//!   today" as revision 3 puts it), read for two things only, AT THAT TIME: (1) confirming `delete_branch`'s predicate
//!   as built then was ancestry-only — `cleanup::predicate` called
//!   `refs::is_ancestor` and returned `BranchNotLanded` with no
//!   patch-equivalence fallback and no `landed-by:` line anywhere in the
//!   crate — so the S-DEL-7…13 tests below were known to be RED at
//!   red-phase for the reason stated, not asserted on faith; and (2) the
//!   wire text of `BranchNotLanded`'s message at that SHA (`error.rs`'s
//!   `#[error(...)]` attribute: `'{branch}' is not an ancestor of 'main' —
//!   {commits_ahead} commit(s) … have not landed`), so the R36 count
//!   criterion tightened below was known to flip an existing GREEN
//!   assertion RED rather than already matching it. No expected value in
//!   this file's new assertions was drawn from what either function's code
//!   did at that SHA — every `N of M` shape, `landed-by:` line and
//!   `  <class> <sha40>` line below is copied verbatim from
//!   `docs/specs/puck-merge.md` revision 3 (R36, R42, R35), never from the
//!   source. ⛔ **Stale as a claim about the PRESENT tense, not as a
//!   provenance record — kept for what it documents, corrected for when:**
//!   Forge's `#3704` implementation (`libs/merge-core/patch_equivalence.rs`)
//!   has since landed the patch-equivalence fallback and `landed-by:` line
//!   this paragraph describes as absent, and the suite is green against it.
//!   This paragraph is retained as the record of what red-phase verified
//!   before writing assertions, not as a description of the current build.
//! - `puck merge --help` / `land --help` / `delete-branch --help`, and a
//!   large number of exploratory invocations of the real built `puck`
//!   binary against throwaway repos — this is the same black-box
//!   interaction the tests below perform, used before writing assertions
//!   to confirm the exact `reason-id:` strings and report shapes the spec
//!   pins, never to infer behaviour the spec leaves open.
//!
//! **R39 (testability boundary):** the three in-process race windows —
//! trunk advanced between preflight and the trunk write (R27); branch
//! advanced between preflight and the branch write (R28 step 4); and
//! branch advanced between `delete-branch`'s predicate and its conditional
//! delete (R37) — are NOT verified at this process boundary. All three
//! require pausing execution mid-invocation to interpose a mutation, which
//! is a library-boundary test the crate itself must carry (R39's own
//! criteria), not something a black-box CLI suite can construct without a
//! test-only seam the spec explicitly forbids adding to the production
//! crate. `S-LAND-5` / `s_land_5_two_concurrent_lands_exactly_one_succeeds`
//! below is the closest black-box approximation (two concurrent
//! process-level invocations) and is explicitly non-gating per R31's own
//! criterion, not a substitute for R39's library-level tests.
//!
//! **A defect found mid-derivation, resolved by a spec amendment
//! (revision 2) rather than by this suite's original
//! expectation:** on a case-insensitive, case-preserving filesystem (this
//! repo's own, and the default on macOS/APFS), `refs/heads/main` and
//! `refs/heads/MAIN` are the SAME loose-ref file. This suite originally
//! expected R16's `branch-is-trunk` check and R36's
//! `branch-checked-out-in-primary` check to compare the case-variant
//! name's CANONICAL identity rather than the operator's raw string, so
//! that a case-insensitive-filesystem invocation would trip the SAME guard
//! as its exact-case counterpart. The amended spec rules differently: R5
//! now resolves every branch name by selecting from the repository's own
//! `refs/heads/*` enumeration by byte equality BEFORE any guard runs, so a
//! case-variant name absent from that enumeration is `branch-not-found` —
//! never `branch-is-trunk`, never `branch-checked-out-in-primary` —
//! because a case-folded resolution is not a stable identifier: the
//! identical invocation on a case-sensitive filesystem is unambiguously
//! `branch-not-found` too, and an identifier that depends on the
//! filesystem it happens to run on is not a stable one (R16's own anchor).
//! See the `// ─── case-variant defect ───` section at the foot of this
//! file for the re-derived scenarios — all GREEN against the amended spec
//! and the current implementation, confirmed directly against the built
//! binary before being written up.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use tempfile::TempDir;

// ═══════════════════════════════════════════════════════════════════════
// Fixture plumbing
// ═══════════════════════════════════════════════════════════════════════

fn git_fixture(dir: &Path, args: &[&str]) {
    let status = StdCommand::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "glitch-acceptance-tests")
        .env(
            "GIT_AUTHOR_EMAIL",
            "glitch-acceptance-tests@example.invalid",
        )
        .env("GIT_COMMITTER_NAME", "glitch-acceptance-tests")
        .env(
            "GIT_COMMITTER_EMAIL",
            "glitch-acceptance-tests@example.invalid",
        )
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
    String::from_utf8(out.stdout)
        .expect("git output was not utf-8")
        .trim()
        .to_string()
}

/// Like `git_out` but does not require success — used for probes where a
/// non-zero exit (e.g. a resolved ref no longer existing) is the point.
fn git_out_allow_failure(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = StdCommand::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .expect("fixture git invocation failed to spawn");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
    )
}

fn commit_file(dir: &Path, file: &str, content: &str, message: &str) {
    std::fs::write(dir.join(file), content).unwrap();
    git_fixture(dir, &["add", file]);
    git_fixture(dir, &["commit", "-q", "-m", message]);
}

fn commit_empty(dir: &Path, message: &str) {
    git_fixture(dir, &["commit", "-q", "--allow-empty", "-m", message]);
}

/// The commit's raw stored message body, parsed from `git cat-file -p`
/// rather than `git log --format=%B` — `git log` appends its own extra
/// trailing newline for terminal display (confirmed empirically:
/// `feat: x\n\n#3514\n` round-trips through `git log -1 --format=%B` as
/// `feat: x\n\n#3514\n\n`, one byte longer than what R23 says is stored).
/// `cat-file -p`'s body — everything after the first blank line — is the
/// exact stored bytes, which is what R23's byte-identical claim needs.
fn raw_commit_body(repo: &Path, rev: &str) -> String {
    let raw = git_out(repo, &["cat-file", "-p", rev]);
    // git_out trims; re-read untrimmed via a fresh subprocess so trailing
    // newlines inside the body are preserved for the exactness check.
    let out = StdCommand::new("git")
        .arg("-C")
        .arg(repo)
        .args(["cat-file", "-p", rev])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .expect("cat-file failed to spawn");
    assert!(out.status.success(), "cat-file -p {rev} failed: {raw}");
    let text = String::from_utf8(out.stdout).expect("cat-file output was not utf-8");
    match text.split_once("\n\n") {
        Some((_header, body)) => body.to_string(),
        None => String::new(),
    }
}

fn write_message(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("MSG");
    std::fs::write(&path, text).unwrap();
    path
}

/// A primary checkout plus a SEPARATE holder directory for linked
/// worktrees. The two must never be the same directory and a worktree
/// must never live inside the primary's own tree: a worktree placed at
/// `<repo>/wt` shows up as an untracked directory in the PRIMARY's own
/// `git status --porcelain`, which silently turns every "primary is
/// clean" scenario into a false `primary-dirty` — this was hit directly
/// while deriving this suite before the fixture was split this way.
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

/// A primary checkout on `main` with repo-local `user.name`/`user.email`
/// set and one commit (`init #1`) — carries a task number because a
/// branch created "from `main`" in several R17/R18 scenarios later gets
/// landed onto a version of `main` that must itself already be a
/// tool-landable ancestor chain (S-PRE-2's "already landed" half).
fn new_repo() -> Fixture {
    let repo = TempDir::new().expect("tempdir");
    git_fixture(repo.path(), &["init", "-q", "-b", "main"]);
    git_fixture(repo.path(), &["config", "user.name", "glitch-tests"]);
    git_fixture(
        repo.path(),
        &["config", "user.email", "glitch-tests@example.invalid"],
    );
    commit_empty(repo.path(), "init #1");
    Fixture {
        repo,
        wt_holder: TempDir::new().expect("tempdir"),
    }
}

/// Like `new_repo` but deliberately configures NO `user.name`/`user.email`
/// at the repo level — for R26's `commit-identity-missing` refusal. The
/// fixture's OWN commit still needs an author, supplied via
/// `GIT_AUTHOR_*`/`GIT_COMMITTER_*` env vars on the fixture's `git`
/// subprocess only (never read by `puck`'s own `git2` calls — see the
/// module doc's sanctioned-read note on `fake_home()`).
fn new_repo_no_identity() -> Fixture {
    let repo = TempDir::new().expect("tempdir");
    git_fixture(repo.path(), &["init", "-q", "-b", "main"]);
    commit_empty(repo.path(), "init #1");
    Fixture {
        repo,
        wt_holder: TempDir::new().expect("tempdir"),
    }
}

/// Like `new_repo`, but the primary checkout is initialised at a
/// caller-chosen path rather than a fresh anonymous `TempDir` — used only
/// where the path's own bytes (R32's shell-quoting criterion needs a
/// literal space) are what a test controls. The caller owns the
/// directory's lifetime.
fn init_repo_at(repo: &Path) {
    std::fs::create_dir_all(repo).unwrap();
    git_fixture(repo, &["init", "-q", "-b", "main"]);
    git_fixture(repo, &["config", "user.name", "glitch-tests"]);
    git_fixture(
        repo,
        &["config", "user.email", "glitch-tests@example.invalid"],
    );
    commit_empty(repo, "init #1");
}

/// Branches `name` off the primary's current `main` and gives it its own
/// linked worktree at `wt_name` — deliberately not a path derived from
/// `name` (R19's own point: discovery must query git, never a naming
/// convention).
fn branch_with_worktree(fx: &Fixture, name: &str, wt_name: &str) -> PathBuf {
    git_fixture(fx.repo_path(), &["branch", name, "main"]);
    let wt = fx.wt(wt_name);
    git_fixture(
        fx.repo_path(),
        &["worktree", "add", "-q", wt.to_str().unwrap(), name],
    );
    wt
}

/// An empty, persistent-for-this-process directory with no `.gitconfig` —
/// `git2`'s global-config lookup reads `$HOME/.gitconfig` directly and
/// does NOT honour `GIT_CONFIG_GLOBAL`/`GIT_CONFIG_SYSTEM` (those are a
/// `git`-the-CLI convention only), so without overriding `HOME` a `puck`
/// process run on this machine would silently resolve the real operator's
/// identity instead of the fixture's.
fn fake_home() -> &'static Path {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join("glitch-merge-acceptance-fake-home");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    })
}

fn puck() -> Command {
    puck_in(fake_home())
}

/// The built `puck` under `home`: the helper writes the fixture DS-2 into the same `HOME`
/// the spawn runs under, so a test that needs its own `HOME` passes it here and never
/// sets a different one afterwards.
fn puck_in(home: &Path) -> Command {
    let mut cmd = Command::from_std(support::puck(Some(home), true));
    cmd.env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env("XDG_CONFIG_HOME", home);
    cmd
}

fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string()
}

fn stdout_of(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&assert.get_output().stdout).to_string()
}

fn stderr_of(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&assert.get_output().stderr).to_string()
}

/// R34/R35's `^[a-z_]+: .+$` shape, checked without pulling in a `regex`
/// dependency this suite does not otherwise need.
fn matches_key_value_shape(line: &str) -> bool {
    let Some((key, rest)) = line.split_once(':') else {
        return false;
    };
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
        return false;
    }
    // `^[a-z_]+: .+$` — exactly one space after the colon, then at least
    // one more character. `strip_prefix` avoids string-index slicing.
    match rest.strip_prefix(' ') {
        Some(value) => !value.is_empty(),
        None => false,
    }
}

/// A positive AND negative control for `matches_key_value_shape` itself —
/// an operator-precedence bug here (`&&` binding tighter than `||`) once
/// made the earlier version accept `mode:xyz` (no space) as valid, which
/// would have made `r34_every_stdout_line_matches_key_value_shape_...`
/// pass on a near-vacuous predicate rather than on the real shape holding.
#[test]
fn matches_key_value_shape_has_a_working_predicate() {
    assert!(matches_key_value_shape("mode: local-ff"));
    assert!(matches_key_value_shape("delivery: abc123 subject text"));
    assert!(
        !matches_key_value_shape("mode:local-ff"),
        "missing space must fail"
    );
    assert!(
        !matches_key_value_shape("Mode: x"),
        "uppercase key must fail"
    );
    assert!(!matches_key_value_shape("mode: "), "empty value must fail");
    assert!(!matches_key_value_shape("mode"), "no colon must fail");
    assert!(!matches_key_value_shape(": x"), "empty key must fail");
}

/// The R6 no-modification invariant: `main`, `<branch>`, the primary's
/// `status --porcelain`, and — where a worktree exists — the worktree's
/// own `status --porcelain` and `symbolic-ref HEAD`, captured before a
/// refused/invalid run and compared after.
struct Snapshot {
    main: String,
    branch: String,
    repo_status: String,
    wt: Option<(String, String)>,
}

fn snapshot(repo: &Path, branch: &str, wt: Option<&Path>) -> Snapshot {
    Snapshot {
        main: git_out(repo, &["rev-parse", "main"]),
        branch: git_out(repo, &["rev-parse", branch]),
        repo_status: git_out(repo, &["status", "--porcelain"]),
        wt: wt.map(|w| {
            (
                git_out(w, &["status", "--porcelain"]),
                git_out(w, &["symbolic-ref", "HEAD"]),
            )
        }),
    }
}

fn assert_unchanged(before: &Snapshot, repo: &Path, branch: &str, wt: Option<&Path>) {
    let after = snapshot(repo, branch, wt);
    assert_eq!(before.main, after.main, "main must be unchanged");
    assert_eq!(before.branch, after.branch, "{branch} must be unchanged");
    assert_eq!(
        before.repo_status, after.repo_status,
        "primary working-tree status must be unchanged"
    );
    assert_eq!(
        before.wt.is_some(),
        after.wt.is_some(),
        "worktree existence must be unchanged"
    );
    if let (Some(b), Some(a)) = (&before.wt, &after.wt) {
        assert_eq!(b.0, a.0, "worktree status must be unchanged");
        assert_eq!(b.1, a.1, "worktree HEAD must be unchanged");
    }
}

/// R5's own testability clause: every scenario conditioned on a
/// case-insensitive filesystem SHALL first assert that precondition (write
/// `a` in a fresh directory, `stat A` succeeds) and, where it does not
/// hold, SHALL fail with a message beginning `inconclusive:` naming the
/// precondition — never pass; never skip, except on Linux, where each such
/// test is ignored with that reason and the CI job `case-insensitive (macos)`
/// runs it (R5) — so a green run cannot be read as covering a regime it never
/// actually exercised. Uses its own fresh
/// `TempDir` (never a shared path) so no run can be affected by a marker
/// left behind by another.
fn assert_case_insensitive_filesystem_precondition() {
    let probe = TempDir::new().unwrap();
    std::fs::write(probe.path().join("a"), b"").unwrap();
    let folds = probe.path().join("A").is_file();
    assert!(
        folds,
        "inconclusive: this suite's case-insensitive-filesystem scenarios require a \
         case-insensitive, case-preserving filesystem (this repo's own default, APFS on macOS); \
         writing `a` in a fresh directory and then `stat`-ing `A` did not resolve to the same \
         file, so this run cannot exercise that regime and its result is not a pass"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// §4.1 — Command surface and invariants (R1–R10)
// ═══════════════════════════════════════════════════════════════════════

/// S-SURF-1 (R1, R2, R3) — Given any repo, when the three `--help` texts
/// are read, then `puck merge --help` lists exactly `land` and
/// `delete-branch`; `puck merge land --help` lists exactly `--repo`,
/// `--branch`, `--message-file`, `--as-is`, `--verify-cmd`; and
/// `puck merge delete-branch --help` lists exactly `--repo`, `--branch`.
#[test]
fn s_surf_1_help_lists_exactly_the_declared_surface() {
    let top = puck().args(["merge", "--help"]).output().unwrap();
    let top_text = String::from_utf8_lossy(&top.stdout);
    assert!(top_text.contains("land"));
    assert!(top_text.contains("delete-branch"));
    // Revision 5 (R1, `#3641`): a third subcommand, `delete-worktree`.
    assert!(
        top_text.contains("delete-worktree"),
        "R1 (revision 5): `puck merge --help` must list delete-worktree: {top_text}"
    );
    for other in ["squash", "cleanup", "rebase", "push"] {
        assert!(
            !top_text.to_lowercase().contains(other),
            "unexpected subcommand-like token {other:?} in: {top_text}"
        );
    }

    let land = puck().args(["merge", "land", "--help"]).output().unwrap();
    let land_text = String::from_utf8_lossy(&land.stdout);
    for opt in [
        "--repo",
        "--branch",
        "--message-file",
        "--as-is",
        "--verify-cmd",
    ] {
        assert!(land_text.contains(opt), "missing {opt} in: {land_text}");
    }
    for absent in ["--base", "--force", "--yes", "--dry-run"] {
        assert!(
            !land_text.contains(absent),
            "unexpected option {absent} in: {land_text}"
        );
    }

    let del = puck()
        .args(["merge", "delete-branch", "--help"])
        .output()
        .unwrap();
    let del_text = String::from_utf8_lossy(&del.stdout);
    assert!(del_text.contains("--repo"));
    assert!(del_text.contains("--branch"));
    for absent in ["--base", "--message-file", "--as-is", "--verify-cmd"] {
        assert!(
            !del_text.contains(absent),
            "unexpected option {absent} in: {del_text}"
        );
    }
}

/// R1 (criterion 2) — Given a landable branch with its own worktree, when
/// `puck merge land` succeeds, then `worktree list` and `branch --list`
/// still show the branch and its worktree (landing never tears down).
#[test]
fn r1_successful_land_leaves_branch_and_worktree_membership_unchanged() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(0);

    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).contains("feat"));
    assert!(git_out(fx.repo_path(), &["worktree", "list"]).contains(wt.to_str().unwrap()));
}

/// S-IN-5 (R2, R3), `--repo` half — Given a valid repo, when `--repo` is
/// omitted, then `land` exits 2 and the fixture repo (present at the
/// child's cwd, to show there is no cwd fallback) is left untouched.
/// Superseded (revision 1 / this suite's own prior note): this doc comment
/// previously said no §5 row cited this criterion; the amended spec's
/// table now carries S-IN-5 for exactly this pair.
#[test]
fn r2_missing_repo_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let before = snapshot(fx.repo_path(), "main", None);

    puck()
        .current_dir(fx.repo_path())
        .args(["merge", "land", "--branch", "main"])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "main", None);
}

/// S-IN-5 (R2, R3), `--branch` half — Given a valid repo and branch, when
/// `--branch` is omitted, then `land` exits 2 and modifies nothing.
#[test]
fn r2_missing_branch_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let before = snapshot(fx.repo_path(), "main", None);

    puck()
        .args(["merge", "land", "--repo", fx.repo_path().to_str().unwrap()])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "main", None);
}

/// S-IN-5 (R2, R3), `delete-branch` `--repo` half — the "either" clause of
/// S-IN-5: the identical refusal for `delete-branch`.
#[test]
fn r2_delete_branch_missing_repo_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let before = snapshot(fx.repo_path(), "main", None);

    puck()
        .current_dir(fx.repo_path())
        .args(["merge", "delete-branch", "--branch", "main"])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "main", None);
}

/// S-IN-5 (R2, R3), `delete-branch` `--branch` half.
#[test]
fn r2_delete_branch_missing_branch_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let before = snapshot(fx.repo_path(), "main", None);

    puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
        ])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "main", None);
}

/// S-IN-4 (R2, R20) — Given a landable branch, when both `--message-file`
/// and `--as-is` are passed, then `land` exits 2 and modifies nothing.
#[test]
fn s_in_4_message_file_and_as_is_together_exits_2_and_modifies_nothing() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

    puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            "/nonexistent",
            "--as-is",
        ])
        .assert()
        .code(2);

    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-DEL-5 (R3) — Given a landed branch, when `delete-branch` is invoked
/// with `--base`, then it exits 2 (clap rejects the unknown flag outright;
/// there is no way to name a different trunk).
#[test]
fn s_del_5_delete_branch_base_option_exits_2() {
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

/// S-IN-1 (R4) — Given a `--repo` path that is not a git repository at
/// all, when `land` runs, then it exits 2 with `not-a-repository:` first.
#[test]
fn s_in_1_repo_not_a_repository_exits_2() {
    let dir = TempDir::new().unwrap();
    let not_a_repo = dir.path().join("plain-dir");
    std::fs::create_dir(&not_a_repo).unwrap();

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            not_a_repo.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(2);

    assert!(first_line(&assert.get_output().stderr).starts_with("not-a-repository:"));
}

/// S-IN-1 (R4), `.git` sibling — Given `--repo <path>/.git` (the
/// repository's OWN internal directory, not its working-directory root),
/// when `land` runs, then it exits 2 `not-a-repository:` naming the `.git`
/// path — R4 requires resolution to the working-directory root with no
/// upward search, and `.git` itself is not that root.
#[test]
fn s_in_1_repo_is_the_dot_git_directory_exits_2() {
    let fx = new_repo();
    let dot_git = fx.repo_path().join(".git");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            dot_git.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(2);

    let stderr = first_line(&assert.get_output().stderr);
    assert!(stderr.starts_with("not-a-repository:"), "{stderr}");
    assert!(stderr.contains(dot_git.to_str().unwrap()), "{stderr}");
}

/// S-PRIM-6 (R4) — Given `--repo` naming a linked worktree, when `land`
/// runs, then it exits 1 `repo-not-primary:` naming the primary's path.
#[test]
fn s_prim_6_repo_is_linked_worktree_land_refused_naming_primary() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            wt.to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("repo-not-primary:"));
    assert!(stderr.contains(fx.repo_path().to_str().unwrap()));
}

/// S-PRIM-6, mirror (R4 "holds for both subcommands") — the identical
/// refusal from `delete-branch`.
#[test]
fn s_prim_6_repo_is_linked_worktree_delete_branch_refused_naming_primary() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

    let assert = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            wt.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("repo-not-primary:"));
    assert!(stderr.contains(fx.repo_path().to_str().unwrap()));
}

/// S-REF-1 (R5) — Given a lightweight tag `feat` shadowing branch `feat`
/// at a different commit, when `land` then `delete-branch` run, then the
/// BRANCH commit lands (never the tag's), and `delete-branch` removes
/// only the branch — the tag survives.
#[test]
fn s_ref_1_shadowing_tag_lands_branch_commit_and_delete_removes_only_branch() {
    let fx = new_repo();
    let tag_target = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let branch_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    assert_ne!(tag_target, branch_tip, "sanity: tag and branch must differ");
    git_fixture(fx.repo_path(), &["tag", "feat", &tag_target]);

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
        .code(0);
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
        .code(0);

    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(git_out(fx.repo_path(), &["tag", "--list", "feat"]).contains("feat"));
}

/// S-IN-2 (R5, R16) — Given `--branch nope` with no `refs/heads/nope` but
/// a tag `nope` present, when `land` runs, then it exits 2
/// `branch-not-found:` naming `nope` — no DWIM fallback to the tag.
#[test]
fn s_in_2_branch_name_with_only_shadowing_tag_is_branch_not_found() {
    let fx = new_repo();
    let target = git_out(fx.repo_path(), &["rev-parse", "main"]);
    git_fixture(fx.repo_path(), &["tag", "nope", &target]);

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "nope",
            "--as-is",
        ])
        .assert()
        .code(2);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("branch-not-found:"));
    assert!(stderr.contains("nope"));
}

/// S-OPS-1 (R6, R7) — Given the branch tip's tree object made unreadable
/// on disk, when `land` runs, then it exits 3, stderr's first line is
/// `operational-failure:`, and `main` is unchanged. `chmod` fault
/// injection at the filesystem level, not a library-boundary construct.
#[test]
fn s_ops_1_unreadable_tree_object_exits_3_operational_failure() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "f.txt", "hi\n", "feat: x #2");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let tree = git_out(fx.repo_path(), &["rev-parse", "feat^{tree}"]);
    let (tree_prefix, tree_rest) = tree.split_at(2);
    let obj_path = fx
        .repo_path()
        .join(".git/objects")
        .join(tree_prefix)
        .join(tree_rest);
    let mut perms = std::fs::metadata(&obj_path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
    std::fs::set_permissions(&obj_path, perms.clone()).unwrap();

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
        .code(3);

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
    std::fs::set_permissions(&obj_path, perms).unwrap();

    assert!(first_line(&assert.get_output().stderr).starts_with("operational-failure:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// R6 (criterion 3, land half) + S-VER-4's failure path — an exit-4 `land`
/// scenario's stderr carries `prev_base: <sha>` (the pre-run `main`) and a
/// `rollback:` line.
#[test]
fn r6_exit_4_land_scenario_reports_prev_base_and_rollback() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
            "--verify-cmd",
            "false | cat",
        ])
        .assert()
        .code(4);

    let stderr = stderr_of(&assert);
    assert!(stderr.contains(&format!("prev_base: {prev_base}")));
    assert!(stderr.lines().any(|l| l.starts_with("rollback:")));
}

/// S-OPS-2, R6 (criterion 3) + R29 — a `checkout-sync-failed` exit-4 IS reachable
/// black-box: a read-only directory in the PRIMARY checkout blocks the
/// post-ref-move checkout sync from writing a new file there, with no
/// library seam needed. `main` has already moved (step 2 of R28 completed
/// before step 3 failed) — the report names what moved. As with R37 below,
/// this is a stronger binding than R29's own "library-boundary test"
/// framing requires — that framing remains sufficient, this just shows it
/// was not necessary for this particular fault.
#[test]
fn r6_exit_4_checkout_sync_failed_is_reachable_via_filesystem_permissions() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    std::fs::create_dir_all(wt.join("newdir")).unwrap();
    commit_file(&wt, "newdir/new.txt", "x\n", "feat: add newdir/new.txt #2");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);
    std::fs::create_dir_all(fx.repo_path().join("newdir")).unwrap();
    let mut perms = std::fs::metadata(fx.repo_path().join("newdir"))
        .unwrap()
        .permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(fx.repo_path().join("newdir"), perms.clone()).unwrap();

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
        .code(4);

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(fx.repo_path().join("newdir"), perms).unwrap();

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("checkout-sync-failed:"));
    assert!(stderr.contains(&format!("prev_base: {prev_base}")));
    assert!(stderr.lines().any(|l| l.starts_with("rollback:")));
    // The trunk write (step 2) already happened before the sync (step 3)
    // failed — "modified, then failed" per R6/R28.
    assert_ne!(git_out(fx.repo_path(), &["rev-parse", "main"]), prev_base);
}

/// S-OPS-3, R6 (criterion 3, delete-branch half) + R37 — `branch-delete-failed` IS
/// reachable black-box: a read-only `refs/heads/` directory lets the
/// worktree removal (step 1) succeed and then blocks the ref deletion
/// (step 2), producing exactly R37's "failure after the worktree was
/// removed" case with no library seam.
#[test]
fn r6_exit_4_delete_branch_scenario_reports_removed_path_tip_and_recover() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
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
        .code(0);
    let tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let refs_heads = fx.repo_path().join(".git/refs/heads");
    let mut perms = std::fs::metadata(&refs_heads).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&refs_heads, perms.clone()).unwrap();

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
        .code(4);

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&refs_heads, perms).unwrap();

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("branch-delete-failed:"));
    assert!(stderr.contains(wt.to_str().unwrap()));
    assert!(stderr.contains(&format!("tip: {tip}")));
    assert!(stderr.lines().any(|l| l.starts_with("recover:")));
    assert_eq!(stdout_of(&assert), "");
    // The worktree really was removed (step 1 completed) even though the
    // branch ref deletion (step 2) failed.
    assert!(!git_out(fx.repo_path(), &["worktree", "list"]).contains(wt.to_str().unwrap()));
}

/// R7 (criterion 2) — a representative cross-section of exit-1 and exit-2
/// refusals, checked against R7's closed set of reason identifiers. Each
/// identifier is ALSO asserted individually, exactly, in its own scenario
/// test elsewhere in this file; this test additionally re-asserts several
/// of them together and checks none escapes the table (also covers
/// S-REP-2: no two of these are the same string). Range stated per
/// `P-CheckCoversTheClaim`: R7's OTHER criterion — every identifier in the
/// closed set is produced by SOME scenario — is satisfied in this suite in
/// DISTRIBUTED form (each identifier has its own dedicated scenario
/// elsewhere), never by a single automated reconciliation over the whole
/// suite's stderr output; this test's own `TABLE` constant is kept
/// complete against R7's full closed set (including
/// `remote-unenumerable`, which this particular five-scenario
/// cross-section does not itself exercise) so a future identifier drifting
/// out of sync would still be caught here.
#[test]
fn r7_reason_identifiers_observed_are_a_subset_of_the_closed_set() {
    const TABLE: &[&str] = &[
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
        "not-a-repository",
        "branch-not-found",
        "branch-is-trunk",
        "message-unreadable",
        "message-empty-subject",
        "message-task-number-missing",
        "operational-failure",
        "checkout-sync-failed",
        "branch-ref-update-failed",
        "verify-failed",
        "branch-delete-failed",
        // Revision 4: `branch-moved-during-run`, `worktree-remove-failed`.
        // `worktree-lock-unreadable` and `worktree-registration-unlisted`
        // are the `#4057` exit-3 identifiers (S-DEL-27, S-DEL-28).
        "branch-moved-during-run",
        "worktree-remove-failed",
        "worktree-lock-unreadable",
        "worktree-registration-unlisted",
        // `#4346`: a present lock refuses as `worktree-locked`, exit 3 (R7, R37).
        "worktree-locked",
        // Revision 5 (R7): four added, `branch-range-has-merge` retired.
        "worktree-not-landed",
        "worktree-has-branch",
        "worktree-not-found",
        "memory-uncarried",
        "memory-harvest-failed",
        "worktree-contains-worktree",
    ];

    let mut observed: Vec<(&str, String)> = Vec::new();

    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "same-as-main", "wt");
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "same-as-main",
            "--as-is",
        ])
        .assert()
        .code(1);
    observed.push(("branch-not-ahead", first_line(&assert.get_output().stderr)));
    drop(wt);

    let fx2 = new_repo();
    let wt2 = branch_with_worktree(&fx2, "feat", "wt");
    commit_empty(&wt2, "feat: x #2");
    std::fs::write(wt2.join("dirty.txt"), "d").unwrap();
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx2.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .code(1);
    observed.push(("worktree-dirty", first_line(&assert.get_output().stderr)));

    let fx3 = new_repo();
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx3.repo_path().to_str().unwrap(),
            "--branch",
            "nope",
            "--as-is",
        ])
        .assert()
        .code(2);
    observed.push(("branch-not-found", first_line(&assert.get_output().stderr)));

    let fx4 = new_repo();
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx4.repo_path().to_str().unwrap(),
            "--branch",
            "main",
            "--as-is",
        ])
        .assert()
        .code(2);
    observed.push(("branch-is-trunk", first_line(&assert.get_output().stderr)));

    let dir = TempDir::new().unwrap();
    let not_a_repo = dir.path().join("plain");
    std::fs::create_dir(&not_a_repo).unwrap();
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            not_a_repo.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(2);
    observed.push(("not-a-repository", first_line(&assert.get_output().stderr)));

    for (label, line) in &observed {
        let id = line.split(':').next().unwrap_or_default();
        assert!(
            TABLE.contains(&id),
            "{label}: reason identifier {id:?} is not in R7's closed set (line: {line:?})"
        );
    }
    for i in 0..observed.len() {
        for j in (i + 1)..observed.len() {
            assert_ne!(
                observed[i].1, observed[j].1,
                "distinct STOP conditions {} and {} produced identical messages",
                observed[i].0, observed[j].0
            );
        }
    }
}

/// R8 (criterion 1) — Given a repo that is simultaneously CASE 2 (a GitHub
/// remote) and has a dirty worktree, when `land` runs, then it reports
/// `remote-case-unbuilt`, not `worktree-dirty` — topology is evaluated
/// first (R13).
#[test]
fn r8_case2_outranks_worktree_dirty() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    std::fs::write(wt.join("dirty.txt"), "d").unwrap();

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("remote-case-unbuilt:"));
}

/// R8 (criterion 2) — Given a primary parked on a third branch AND a
/// branch that is not ahead, when `land` runs, then it reports
/// `primary-not-on-trunk`, not `branch-not-ahead`.
#[test]
fn r8_primary_not_on_trunk_outranks_branch_not_ahead() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["checkout", "-qb", "scratch-notes"]);
    branch_with_worktree(&fx, "feat", "wt");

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("primary-not-on-trunk:"));
}

/// S-LAND-4, half 1 (R9) — Given an executable `commit-msg` hook that
/// writes a marker and exits 1, when a collapsing `land` runs, then it
/// exits 0, the marker is absent, and stderr carries
/// `not-honoured: hooks/commit-msg`. Positive control in the same test: a
/// plain `git commit` against the identical hook is blocked and the
/// marker IS created — proving the hook itself works and "not invoked" is
/// meaningful.
#[test]
fn s_land_4_commit_msg_hook_is_bypassed_with_inline_positive_control() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let marker = fx.wt("marker-not-in-any-worktree");
    let hooks_dir = fx.repo_path().join(".git/hooks");
    std::fs::create_dir_all(&hooks_dir).unwrap();
    std::fs::write(
        hooks_dir.join("commit-msg"),
        format!("#!/bin/sh\ntouch \"{}\"\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut perms = std::fs::metadata(hooks_dir.join("commit-msg"))
        .unwrap()
        .permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(hooks_dir.join("commit-msg"), perms).unwrap();

    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");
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
        .code(0);

    assert!(!marker.exists(), "hook must not have run");
    assert!(stderr_of(&assert).contains("not-honoured: hooks/commit-msg"));

    // Positive control: the SAME hook against a plain `git commit` blocks
    // it and creates the marker.
    let control = StdCommand::new("git")
        .arg("-C")
        .arg(&wt)
        .args(["commit", "-q", "--allow-empty", "-m", "control"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(
        !control.success(),
        "positive control: hook must block git commit"
    );
    assert!(marker.exists(), "positive control: hook must have run");
}

/// S-LAND-4, half 2 (R9) — Given `commit.gpgsign=true`, when a collapsing
/// `land` runs, then it exits 0, the resulting commit is unsigned
/// (`log --format=%G?` is `N`), and stderr carries
/// `not-honoured: commit.gpgsign`.
#[test]
fn s_land_4_gpgsign_true_is_bypassed_and_commit_is_unsigned() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    git_fixture(fx.repo_path(), &["config", "commit.gpgsign", "true"]);

    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");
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
        .code(0);

    assert!(stderr_of(&assert).contains("not-honoured: commit.gpgsign"));
    assert_eq!(
        git_out(fx.repo_path(), &["log", "-1", "--format=%G?", "main"]),
        "N"
    );
}

/// R9 (criterion 6) — Given no hooks and `commit.gpgsign` unset, when a
/// collapsing `land` runs, then stderr carries no `not-honoured:` line.
#[test]
fn r9_no_hooks_no_gpgsign_no_warning() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");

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
        .code(0);

    assert!(!stderr_of(&assert).contains("not-honoured:"));
}

/// S-LAND-6 (R9, criterion 4) — Given an executable `reference-transaction`
/// hook that writes a marker and exits 1, when an `--as-is` `land` runs (a
/// mode that moves refs but creates no commit, so this is the only hook
/// class an `--as-is` land could still honour), then it exits 0, the
/// marker is absent, and stderr carries
/// `not-honoured: hooks/reference-transaction`. Positive control in the
/// same test: a plain `git update-ref` against the identical hook is
/// blocked (`fatal: ref updates aborted by hook`) and the marker IS
/// created — confirmed directly against the built binary and plain `git`
/// before being written up.
#[test]
fn s_land_6_reference_transaction_hook_is_bypassed_on_as_is_land_with_positive_control() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let marker = fx.wt("marker-not-in-any-worktree");
    let hooks_dir = fx.repo_path().join(".git/hooks");
    std::fs::create_dir_all(&hooks_dir).unwrap();
    std::fs::write(
        hooks_dir.join("reference-transaction"),
        format!("#!/bin/sh\ntouch \"{}\"\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut perms = std::fs::metadata(hooks_dir.join("reference-transaction"))
        .unwrap()
        .permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(hooks_dir.join("reference-transaction"), perms).unwrap();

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
        .code(0);

    assert!(!marker.exists(), "hook must not have run");
    assert!(stderr_of(&assert).contains("not-honoured: hooks/reference-transaction"));

    // Positive control: the SAME hook against a plain `git update-ref`
    // blocks it and creates the marker.
    let target = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let control = StdCommand::new("git")
        .arg("-C")
        .arg(fx.repo_path())
        .args(["update-ref", "refs/heads/probe", &target])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(
        !control.success(),
        "positive control: hook must block update-ref"
    );
    assert!(marker.exists(), "positive control: hook must have run");
}

/// S-LAND-7 (R9, criterion 5) — Given the `.git/hooks` directory made
/// unreadable (`chmod 000`, restored before assertions that could panic),
/// when a landable `land` runs, then it exits 0 and stderr carries a
/// `not-honoured:` line containing `unreadable` — the warning says the
/// hooks state could not be read rather than staying silent about it.
#[test]
fn s_land_7_hooks_directory_unreadable_warns_rather_than_silent() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let hooks_dir = fx.repo_path().join(".git/hooks");
    let mut perms = std::fs::metadata(&hooks_dir).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
    std::fs::set_permissions(&hooks_dir, perms.clone()).unwrap();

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
        .assert();

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&hooks_dir, perms).unwrap();

    let assert = assert.code(0);
    let stderr = stderr_of(&assert);
    assert!(
        stderr.contains("not-honoured:") && stderr.contains("unreadable"),
        "stderr must warn the hooks state could not be read: {stderr}"
    );
}

/// R10 — the crate's manifest depends on `git2` and carries no `gix`
/// dependency (criterion 1). This is a text read of `Cargo.toml`, never a
/// call into the crate. R10's other two criteria — the `Command::new`
/// grep confined to `#[cfg(test)]` code, and a green `cargo deny check`
/// with no new `deny.toml` exception — were run out-of-band via the shell
/// (not as a Rust assertion, to avoid a fragile brace-matching text
/// parser), and are not recorded in this file.
#[test]
fn r10_merge_core_manifest_depends_on_git2_not_gix() {
    let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../libs/merge-core/Cargo.toml")
        .canonicalize()
        .expect("libs/merge-core/Cargo.toml must exist relative to this workspace");
    let manifest = std::fs::read_to_string(&manifest_path).unwrap();
    assert!(
        manifest.contains("git2"),
        "libs/merge-core/Cargo.toml must depend on git2: {manifest}"
    );
    assert!(
        !manifest.to_lowercase().contains("gix"),
        "libs/merge-core/Cargo.toml must not depend on gix: {manifest}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// §4.2 — Topology (R11–R13)
// ═══════════════════════════════════════════════════════════════════════

/// S-TOPO-1 (R11) — Given zero remotes, when `land` runs on a landable
/// branch, then it exits 0 (CASE 1).
#[test]
fn s_topo_1_zero_remotes_lands_case_1() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(0);
}

/// S-TOPO-2 (R11, R12, R13), `land` half — Given one
/// `https://github.com/…` remote, when `land` runs, then it exits 1
/// `remote-case-unbuilt`, names the remote, `owner/repo`, and all five
/// unbuilt phrases, with `gh` never invoked and nothing modified.
#[test]
fn s_topo_2_https_github_remote_refused_land() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("remote-case-unbuilt:"));
    for phrase in [
        "origin",
        "acme/widget",
        "push",
        "PR",
        "merge-method",
        "403",
        "mirror",
    ] {
        assert!(stderr.contains(phrase), "missing {phrase:?} in: {stderr}");
    }
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-TOPO-2 (R13) — the SAME refusal, reached from `delete-branch`,
/// proving the refusal is reachable from every subcommand.
#[test]
fn s_topo_2_https_github_remote_refused_delete_branch() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("remote-case-unbuilt:"));
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).contains("feat"));
}

/// S-TOPO-3 (R11) — the SSH form of the same GitHub remote classifies
/// identically.
#[test]
fn s_topo_3_ssh_github_remote_same_classification() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "origin", "git@github.com:acme/widget.git"],
    );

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("remote-case-unbuilt:"));
    assert!(stderr.contains("acme/widget"));
}

/// S-TOPO-4 (R11, R51, R54) — re-derived 2026-10-31 (F21; first 2026-10-28,
/// F16): `origin` → `acme/widget` and `upstream` → `other/widget` (the
/// `gh repo fork --remote` layout), no role override, is the fork shape under
/// the default role names: `remote-fork-unbuilt`, `truth: upstream
/// other/widget`, `push: origin acme/widget`, nothing modified. With
/// `upstream` renamed `mirror`, the set is outside the closed set:
/// `remote-shape-unrecognised`, naming `origin`, `mirror`, `acme/widget` and
/// `other/widget` (R11's second criterion).
#[test]
fn s_topo_4_two_remotes_naming_different_repos_is_the_fork_shape_by_default() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "origin", "git@github.com:acme/widget.git"],
    );
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "upstream",
            "git@github.com:other/widget.git",
        ],
    );
    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(
        first_line(stderr.as_bytes()).starts_with("remote-fork-unbuilt:"),
        "{stderr}"
    );
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.get(1), Some(&"truth: upstream other/widget"));
    assert_eq!(lines.get(2), Some(&"push: origin acme/widget"));
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-TOPO-4 (R11, R51), second half — the same two repositories with the
/// canonical-role remote renamed `mirror` fall outside the closed set.
#[test]
fn s_topo_4_origin_and_a_mirror_named_remote_is_shape_unrecognised() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "origin", "git@github.com:acme/widget.git"],
    );
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "mirror", "git@github.com:other/widget.git"],
    );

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(
        first_line(stderr.as_bytes()).starts_with("remote-shape-unrecognised:"),
        "{stderr}"
    );
    for needle in ["origin", "mirror", "acme/widget", "other/widget"] {
        assert!(stderr.contains(needle), "missing {needle:?} in: {stderr}");
    }
}

/// S-TOPO-5 (R11) — one non-GitHub-host remote refuses
/// `unsupported-remote-host` naming the host.
#[test]
fn s_topo_5_gitlab_remote_unsupported_host_names_host() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://gitlab.example.com/acme/widget.git",
        ],
    );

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("unsupported-remote-host:"));
    assert!(stderr.contains("gitlab.example.com"));
}

/// S-TOPO-10 (R11, criterion "one remote with no readable fetch URL") — a
/// remote whose `url` config KEY is present but empty refuses
/// `remote-url-unreadable` (confirmed empirically: `git2` surfaces this
/// remote and its URL read fails). Superseded (revision 1 / this suite's
/// own prior note): this doc comment previously said the SIBLING shape —
/// a remote with a `fetch` refspec key but NO `url` key at all — silently
/// classified as CASE 1 and landed, because `git2`'s remote list does not
/// enumerate it. R11 was itself amended in the same revision to close
/// that gap: CASE 1 is now POSITIVELY established by reconciling the
/// enumeration against every `remote.<name>.*` config key, so the
/// orphaned `fetch` key is caught and refused `remote-unenumerable` before
/// the count is ever read — see
/// `s_topo_7_remote_with_fetch_refspec_and_no_url_is_remote_unenumerable`
/// below, confirmed directly against the built binary.
#[test]
fn r11_remote_url_unreadable_is_the_reachable_empty_url_shape() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &["remote", "add", "origin", "https://example.invalid/a/b.git"],
    );
    git_fixture(fx.repo_path(), &["config", "remote.origin.url", ""]);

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("remote-url-unreadable:"));
}

/// S-TOPO-7 (R11) — Given a `remote.origin.fetch` config key with no
/// matching `remote.origin.url`, when `land` or `delete-branch` runs, then
/// it refuses `remote-unenumerable` (exit 1) naming `origin`, and nothing
/// is modified — a `remote.*` section the library's remote enumeration
/// does not return is a topology the tool cannot classify, never evidence
/// that there are no remotes. Confirmed directly against the built binary
/// before being written up: this exact construction previously classified
/// as CASE 1 and landed (see the superseded note on
/// `r11_remote_url_unreadable_is_the_reachable_empty_url_shape` above);
/// R11's amendment closes that gap.
#[test]
fn s_topo_7_remote_with_fetch_refspec_and_no_url_is_remote_unenumerable() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "config",
            "--add",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    );
    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = first_line(&assert.get_output().stderr);
    assert!(stderr.starts_with("remote-unenumerable:"), "{stderr}");
    assert!(stderr.contains("origin"), "{stderr}");
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = first_line(&assert.get_output().stderr);
    assert!(stderr.starts_with("remote-unenumerable:"), "{stderr}");
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-TOPO-8 (R11, R12) — Given a `.git/config` `[remote "\xff"]` section (a
/// non-UTF-8 name, written as raw bytes) carrying a GitHub URL and no other
/// remote, when `land` runs, then R11 says it refuses `remote-case-unbuilt`
/// — the remote is enumerated, not dropped, and the message renders the
/// name escaped rather than empty. Confirmed directly against the built
/// binary before being written up: the CURRENT implementation instead
/// exits 3 `operational-failure` (a UTF-8 conversion error surfaced as an
/// apparatus failure rather than the remote being classified at all), so
/// this assertion is RED — a genuine spec-conformance gap in the
/// implementation, not a test defect.
#[test]
fn s_topo_8_non_utf8_remote_name_with_github_url_is_remote_case_unbuilt() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let mut config = std::fs::read(fx.repo_path().join(".git/config")).unwrap();
    config.extend_from_slice(b"[remote \"\xff\"]\n\turl = https://github.com/acme/widget.git\n");
    std::fs::write(fx.repo_path().join(".git/config"), config).unwrap();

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
        .code(1);

    assert!(
        first_line(&assert.get_output().stderr).starts_with("remote-case-unbuilt:"),
        "{}",
        first_line(&assert.get_output().stderr)
    );
}

/// S-TOPO-9 (R11, R51) — re-derived 2026-10-28 (F16): `origin` -> acme/widget
/// and a non-UTF-8-named remote -> acme/gadget refuse
/// `remote-shape-unrecognised`, naming `origin`, `acme/gadget` and the escaped
/// name — the non-UTF-8 remote is inspected, not silently dropped (dropped,
/// the run would classify CASE 2 on `origin` alone).
#[test]
fn s_topo_9_two_remotes_one_non_utf8_named_is_shape_unrecognised() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    let mut config = std::fs::read(fx.repo_path().join(".git/config")).unwrap();
    config.extend_from_slice(b"[remote \"\xff\"]\n\turl = https://github.com/acme/gadget.git\n");
    std::fs::write(fx.repo_path().join(".git/config"), config).unwrap();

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(
        first_line(stderr.as_bytes()).starts_with("remote-shape-unrecognised:"),
        "{stderr}"
    );
    for needle in ["origin", "acme/gadget", "\\xff"] {
        assert!(stderr.contains(needle), "missing {needle:?} in: {stderr}");
    }
}

/// S-TOPO-6 (R13, R8) — Given CASE 2 AND `--repo` naming a linked
/// worktree, when `land` runs, then it reports `remote-case-unbuilt`, not
/// `repo-not-primary` — topology (R11/R13) is evaluated before the
/// primary check (R4).
#[test]
fn s_topo_6_case2_and_worktree_repo_reports_remote_case_unbuilt() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            wt.to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("remote-case-unbuilt:"));
}

/// R11 (criterion — `gh` never invoked) — Given a `gh` shim on `PATH`
/// that writes a marker and exits 1, when a CASE 2 `land` runs, then it
/// exits 1 without the marker ever appearing, and `origin`'s URL is
/// unchanged. Positive control: invoking the shim directly creates the
/// marker.
#[test]
fn r11_gh_shim_on_path_is_never_invoked() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    git_fixture(
        fx.repo_path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widget.git",
        ],
    );
    // The shim's bin/ and its marker live in SIBLING subdirectories of the
    // SAME TempDir, never in the tempdir's parent (the shared OS temp
    // root) — writing there would leak a stale marker across runs and
    // across this suite's own manual exploration probes, exactly the trap
    // this comment now documents having hit once already.
    let shim_dir = TempDir::new().unwrap();
    let bin_dir = shim_dir.path().join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let gh = bin_dir.join("gh");
    let marker = shim_dir.path().join("gh-marker");
    std::fs::write(
        &gh,
        format!("#!/bin/sh\ntouch \"{}\"\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&gh).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&gh, perms).unwrap();
    let new_path = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let origin_before = git_out(fx.repo_path(), &["remote", "get-url", "origin"]);

    puck()
        .env("PATH", &new_path)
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
        .code(1);

    assert!(
        !marker.exists(),
        "gh must never be invoked for CASE 2 detection"
    );
    assert_eq!(
        git_out(fx.repo_path(), &["remote", "get-url", "origin"]),
        origin_before
    );

    // Positive control: the shim itself works.
    let status = StdCommand::new(&gh).status().unwrap();
    assert!(!status.success());
    assert!(
        marker.exists(),
        "positive control: the shim must create the marker"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// §4.3 — Trunk and primary checkout (R14–R15)
// ═══════════════════════════════════════════════════════════════════════

/// S-TRUNK-1 (R14) — `main` absent is a hard stop, unconditionally: with
/// no `main` ref, with `init.defaultBranch=main` set, and with a `master`
/// branch present alongside that same config — none derive the trunk.
#[test]
fn s_trunk_1_main_absent_is_trunk_missing_regardless_of_default_branch_config() {
    let repo1 = TempDir::new().unwrap();
    git_fixture(repo1.path(), &["init", "-q", "-b", "trunk"]);
    git_fixture(repo1.path(), &["config", "user.name", "t"]);
    git_fixture(repo1.path(), &["config", "user.email", "t@example.invalid"]);
    commit_empty(repo1.path(), "init #1");
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo1.path().to_str().unwrap(),
            "--branch",
            "trunk",
            "--as-is",
        ])
        .assert()
        .code(1);
    assert!(first_line(&assert.get_output().stderr).starts_with("trunk-missing:"));

    let repo2 = TempDir::new().unwrap();
    git_fixture(repo2.path(), &["init", "-q", "-b", "trunk"]);
    git_fixture(repo2.path(), &["config", "user.name", "t"]);
    git_fixture(repo2.path(), &["config", "user.email", "t@example.invalid"]);
    git_fixture(repo2.path(), &["config", "init.defaultBranch", "main"]);
    commit_empty(repo2.path(), "init #1");
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo2.path().to_str().unwrap(),
            "--branch",
            "trunk",
            "--as-is",
        ])
        .assert()
        .code(1);
    assert!(first_line(&assert.get_output().stderr).starts_with("trunk-missing:"));

    let repo3 = TempDir::new().unwrap();
    git_fixture(repo3.path(), &["init", "-q", "-b", "master"]);
    git_fixture(repo3.path(), &["config", "user.name", "t"]);
    git_fixture(repo3.path(), &["config", "user.email", "t@example.invalid"]);
    git_fixture(repo3.path(), &["config", "init.defaultBranch", "main"]);
    commit_empty(repo3.path(), "init #1");
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo3.path().to_str().unwrap(),
            "--branch",
            "master",
            "--as-is",
        ])
        .assert()
        .code(1);
    assert!(first_line(&assert.get_output().stderr).starts_with("trunk-missing:"));
}

/// S-TRUNK-2 (R14, R5) — Given a repo whose ONLY branch is `MAIN` (a case
/// variant of `main`) on a case-insensitive filesystem, when `land` runs,
/// then it exits 1 `trunk-missing` — R14 resolves the trunk by the same
/// byte-equality enumeration as R5, so `MAIN` never satisfies "the
/// enumeration has `refs/heads/main`" regardless of what a case-folding
/// point lookup of that path would return.
#[test]
#[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
fn s_trunk_2_only_branch_is_main_case_variant_is_trunk_missing() {
    assert_case_insensitive_filesystem_precondition();
    let repo = TempDir::new().unwrap();
    git_fixture(repo.path(), &["init", "-q", "-b", "MAIN"]);
    git_fixture(repo.path(), &["config", "user.name", "glitch-tests"]);
    git_fixture(
        repo.path(),
        &["config", "user.email", "glitch-tests@example.invalid"],
    );
    commit_empty(repo.path(), "init #1");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo.path().to_str().unwrap(),
            "--branch",
            "MAIN",
            "--as-is",
        ])
        .assert()
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("trunk-missing:"));
}

/// S-PRIM-1 (R15) — Given the primary parked on `scratch-notes`, when
/// `land` runs, then it exits 1 `primary-not-on-trunk` naming the repo
/// path and `scratch-notes`, and the primary's HEAD/status are unchanged.
#[test]
fn s_prim_1_primary_on_third_branch_refused_naming_path_and_branch() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["checkout", "-qb", "scratch-notes"]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("primary-not-on-trunk:"));
    assert!(stderr.contains(fx.repo_path().to_str().unwrap()));
    assert!(stderr.contains("scratch-notes"));
    assert_eq!(
        git_out(fx.repo_path(), &["symbolic-ref", "HEAD"]),
        "refs/heads/scratch-notes"
    );
    assert_eq!(git_out(fx.repo_path(), &["status", "--porcelain"]), "");
}

/// S-PRIM-2 (R15) — Given the primary on `main`, clean, when `land` runs
/// on a landable branch, then it proceeds with no prompt (this CLI is
/// non-interactive end to end; "no prompt" is checked as "succeeds with
/// no stdin provided").
#[test]
fn s_prim_2_primary_on_main_clean_proceeds_noninteractively() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(0);
}

/// S-PRIM-3 (R15) — Given the primary detached, when `land` runs, then it
/// exits 1 `primary-detached:`.
#[test]
fn s_prim_3_primary_detached_refused() {
    let fx = new_repo();
    let head = git_out(fx.repo_path(), &["rev-parse", "HEAD"]);
    git_fixture(fx.repo_path(), &["checkout", "-q", &head]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("primary-detached:"));
}

/// S-PRIM-4, tracked variant (R15) — a modified tracked file in the
/// primary refuses `primary-dirty`.
#[test]
fn s_prim_4_primary_dirty_tracked_modification_refused() {
    let fx = new_repo();
    commit_file(fx.repo_path(), "a.txt", "hi\n", "chore: setup #9");
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    std::fs::write(fx.repo_path().join("a.txt"), "modified\n").unwrap();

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("primary-dirty:"));
}

/// S-PRIM-4, untracked variant (R15) — an untracked file in the primary
/// also refuses `primary-dirty`.
#[test]
fn s_prim_4_primary_dirty_untracked_file_refused() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    std::fs::write(fx.repo_path().join("untracked.txt"), "d\n").unwrap();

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("primary-dirty:"));
}

/// S-PRIM-5 (R15, positive control for the ignored-file clause) — a file
/// under a directory listed in a COMMITTED `.gitignore` does not count as
/// dirt; `land` proceeds.
#[test]
fn s_prim_5_primary_with_only_ignored_content_proceeds() {
    let fx = new_repo();
    commit_file(
        fx.repo_path(),
        ".gitignore",
        "ignored/\n",
        "chore: gitignore #9",
    );
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    std::fs::create_dir_all(fx.repo_path().join("ignored")).unwrap();
    std::fs::write(fx.repo_path().join("ignored/f.txt"), "z\n").unwrap();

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
        .code(0);
}

// ═══════════════════════════════════════════════════════════════════════
// §4.4 — Branch preflight (R16–R19)
// ═══════════════════════════════════════════════════════════════════════

/// R16 (criterion 1, plain resolution, no shadowing) — a branch name with
/// no matching ref anywhere exits 2 `branch-not-found:` naming it.
#[test]
fn r16_branch_not_found_named_error() {
    let fx = new_repo();

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "totally-nonexistent",
            "--as-is",
        ])
        .assert()
        .code(2);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("branch-not-found:"));
    assert!(stderr.contains("totally-nonexistent"));
}

/// S-IN-3 (R16) — `--branch main` exits 2 `branch-is-trunk`, both for
/// `land` and `delete-branch`.
#[test]
fn s_in_3_branch_main_is_branch_is_trunk_land() {
    let fx = new_repo();
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
            "--as-is",
        ])
        .assert()
        .code(2);
    assert!(first_line(&assert.get_output().stderr).starts_with("branch-is-trunk:"));
}

/// S-IN-3 mirror (R16) — `delete-branch --branch main`.
#[test]
fn s_in_3_branch_main_is_branch_is_trunk_delete_branch() {
    let fx = new_repo();
    let assert = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "main",
        ])
        .assert()
        .code(2);
    assert!(first_line(&assert.get_output().stderr).starts_with("branch-is-trunk:"));
}

/// S-PRE-1 (R19) — Given a worktree at a path unrelated to the branch's
/// name, when `land` runs, then it still discovers and uses that worktree
/// (queries `worktree list`, never a guessed path pattern) — the report's
/// `worktree:` line names it.
#[test]
fn s_pre_1_worktree_at_arbitrary_path_is_discovered_via_worktree_list() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["branch", "feature/foo-bar", "main"]);
    let wt = fx.wt("zz1928-unrelated-name");
    git_fixture(
        fx.repo_path(),
        &[
            "worktree",
            "add",
            "-q",
            wt.to_str().unwrap(),
            "feature/foo-bar",
        ],
    );
    commit_empty(&wt, "feat: add b #2");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feature/foo-bar",
            "--as-is",
        ])
        .assert()
        .code(0);

    assert!(stdout_of(&assert).contains(wt.to_str().unwrap()));
}

/// S-PRE-2, half 1 (R17) — a branch with zero commits ahead of `main`
/// refuses `branch-not-ahead`.
#[test]
fn s_pre_2_branch_not_ahead_no_commits_refused() {
    let fx = new_repo();
    branch_with_worktree(&fx, "same-as-main", "wt");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "same-as-main",
            "--as-is",
        ])
        .assert()
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("branch-not-ahead:"));
}

/// S-PRE-2, half 2 (R17) — a branch already landed by a prior successful
/// run refuses `branch-not-ahead` on the second attempt, and `main` is
/// unchanged by the refusal.
#[test]
fn s_pre_2_relanding_an_already_landed_branch_is_refused_and_main_unchanged() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let args = [
        "merge",
        "land",
        "--repo",
        fx.repo_path().to_str().unwrap(),
        "--branch",
        "feat",
        "--as-is",
    ];
    puck().args(args).assert().code(0);
    let main_after_first = git_out(fx.repo_path(), &["rev-parse", "main"]);

    let assert = puck().args(args).assert().code(1);
    assert!(first_line(&assert.get_output().stderr).starts_with("branch-not-ahead:"));
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "main"]),
        main_after_first
    );
}

/// S-PRE-3 (R19) — a worktree with an uncommitted, tracked modification
/// refuses `worktree-dirty` naming the worktree; nothing is touched, and
/// the dirty content itself survives untouched.
#[test]
fn s_pre_3_worktree_dirty_tracked_modification_refused_nothing_touched() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "tracked.txt", "original\n", "feat: add tracked.txt #2");
    std::fs::write(wt.join("tracked.txt"), "modified-not-committed\n").unwrap();
    // Snapshot AFTER introducing the dirt: the invariant under test is
    // "nothing changes as a RESULT of the refused run", so the baseline is
    // the state right before invoking `puck`, not before dirtying.
    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("worktree-dirty:"));
    assert!(stderr.contains(wt.to_str().unwrap()));
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
    assert_eq!(
        std::fs::read_to_string(wt.join("tracked.txt")).unwrap(),
        "modified-not-committed\n"
    );
}

/// S-PRE-4 (R19) — a branch with no worktree lands, and the report's
/// `worktree:` line reads `none`.
#[test]
fn s_pre_4_branch_with_no_worktree_lands_worktree_none() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["branch", "feat", "main"]);
    // No worktree for `feat` at all — advance its tip via a DETACHED
    // scratch worktree (never checked out on `feat` itself, so `feat`
    // never becomes a linked worktree), then move `feat`'s ref directly to
    // the new commit's SHA and discard the scratch worktree.
    let scratch = TempDir::new().unwrap();
    git_fixture(
        fx.repo_path(),
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            scratch.path().to_str().unwrap(),
            "main",
        ],
    );
    commit_empty(scratch.path(), "feat: x #2");
    let new_tip = git_out(scratch.path(), &["rev-parse", "HEAD"]);
    git_fixture(fx.repo_path(), &["branch", "-f", "feat", &new_tip]);
    git_fixture(
        fx.repo_path(),
        &[
            "worktree",
            "remove",
            "--force",
            scratch.path().to_str().unwrap(),
        ],
    );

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
        .code(0);

    assert!(stdout_of(&assert).contains("worktree: none"));
}

/// S-PRE-5 (R19, R6) — Given the linked worktree's directory made
/// unreadable (`chmod 000`, restored before assertions that could panic),
/// when `land` runs, then it exits 3 `operational-failure` — an inability
/// to open the worktree to check its status is a deny, never a silent
/// skip — and `main` is unchanged.
#[test]
fn s_pre_5_worktree_directory_unreadable_is_operational_failure() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let mut perms = std::fs::metadata(&wt).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
    std::fs::set_permissions(&wt, perms.clone()).unwrap();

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
        .assert();

    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&wt, perms).unwrap();

    let assert = assert.code(3);
    assert!(first_line(&assert.get_output().stderr).starts_with("operational-failure:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// S-BASE-1 (R18) — Given `main` gains a non-conflicting commit after the
/// branch point, when `land` runs, then it exits 1 `base-moved` naming
/// the count `1` and `rebase main`; nothing is modified.
#[test]
fn s_base_1_trunk_moved_non_conflicting_refused_with_count_and_rebase_hint() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    commit_empty(fx.repo_path(), "chore: unrelated trunk advance #9");
    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("base-moved:"));
    assert!(stderr.contains('1'));
    assert!(stderr.contains("rebase main"));
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-BASE-2 (R18) — Given `main` gains a commit touching the same lines
/// the branch touched, when `land` runs, then it is refused IDENTICALLY
/// to the non-conflicting case (no rebase is ever attempted, so there is
/// no per-path conflict to report — this supersedes the prior suite's
/// "reports the conflicting paths" claim, which the spec explicitly
/// retires) and the worktree stays attached to `feat` (never detached).
#[test]
fn s_base_2_trunk_moved_conflicting_same_refusal_worktree_stays_attached() {
    let fx = new_repo();
    commit_file(fx.repo_path(), "shared.txt", "init\n", "chore: shared #9");
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "shared.txt", "branch-side\n", "feat: touch shared #2");
    commit_file(
        fx.repo_path(),
        "shared.txt",
        "trunk-side\n",
        "chore: trunk touches shared too #9",
    );
    let feat_before = git_out(fx.repo_path(), &["rev-parse", "feat"]);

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("base-moved:"));
    assert_eq!(
        git_out(&wt, &["symbolic-ref", "-q", "HEAD"]),
        "refs/heads/feat"
    );
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "feat"]), feat_before);
}

/// S-BASE-3 (R18) — after the operator runs the printed recovery
/// (`git rebase main` in the worktree), the same invocation exits 0.
#[test]
fn s_base_3_after_operator_rebases_land_succeeds() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    commit_empty(fx.repo_path(), "chore: unrelated trunk advance #9");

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
        .code(1);

    git_fixture(&wt, &["rebase", "-q", "main"]);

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
        .code(0);
}

/// S-BASE-4 (R18, R8) — a `base-moved` refusal, run twice against the
/// same unmodified branch, produces the IDENTICAL refusal both times and
/// the repo state does not drift between runs.
#[test]
fn s_base_4_repeated_refusal_is_identical_and_stable() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    commit_empty(fx.repo_path(), "chore: unrelated trunk advance #9");
    let args = [
        "merge",
        "land",
        "--repo",
        fx.repo_path().to_str().unwrap(),
        "--branch",
        "feat",
        "--as-is",
    ];

    let first = puck().args(args).assert().code(1);
    let stderr1 = stderr_of(&first);
    let main1 = git_out(fx.repo_path(), &["rev-parse", "main"]);

    let second = puck().args(args).assert().code(1);
    let stderr2 = stderr_of(&second);
    let main2 = git_out(fx.repo_path(), &["rev-parse", "main"]);

    assert_eq!(stderr1, stderr2);
    assert_eq!(main1, main2);
}

// ═══════════════════════════════════════════════════════════════════════
// §4.5 — Delivery shape and the commit (R20–R26)
// ═══════════════════════════════════════════════════════════════════════

/// S-SHAPE-1 (R20) — three commits, no flag, exits 1 `shape-undeclared`
/// naming the count `3` and both flag names.
#[test]
fn s_shape_1_three_commits_no_flag_is_shape_undeclared() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    commit_empty(&wt, "wip 3");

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("shape-undeclared:"));
    assert!(stderr.contains('3'));
    assert!(stderr.contains("--message-file"));
    assert!(stderr.contains("--as-is"));
}

/// S-SHAPE-2 (R20, R21) — three WIP commits collapsed via `--message-file`
/// land as ONE commit whose tree is byte-identical to the pre-squash
/// branch tip (`diff --quiet`, not filename presence), whose only parent
/// is the pre-run `main`, and a file deleted on the branch is absent from
/// `ls-tree` on `main`.
#[test]
fn s_shape_2_three_wip_commits_message_file_collapses_to_one() {
    let fx = new_repo();
    commit_file(fx.repo_path(), "keep.txt", "keep\n", "chore: seed #9");
    let wt = branch_with_worktree(&fx, "feat", "wt");
    git_fixture(&wt, &["rm", "-q", "keep.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "wip: remove keep.txt"]);
    commit_file(&wt, "w2.txt", "w2\n", "wip 2");
    commit_file(&wt, "w3.txt", "w3\n", "wip 3");
    let pre_squash_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let pre_run_main = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: the real delivery\n\n#3514\n");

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
        .code(0);

    let main_tip = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let ahead = git_out(
        fx.repo_path(),
        &["rev-list", "--count", &format!("{pre_run_main}..main")],
    );
    assert_eq!(ahead, "1");
    let parents = git_out(fx.repo_path(), &["cat-file", "-p", &main_tip]);
    assert_eq!(
        parents.lines().filter(|l| l.starts_with("parent ")).count(),
        1
    );
    assert!(parents.contains(&format!("parent {pre_run_main}")));
    let (diff_ok, _) = git_out_allow_failure(
        fx.repo_path(),
        &["diff", "--quiet", &pre_squash_tip, "main"],
    );
    assert!(
        diff_ok,
        "collapsed tree must equal pre-squash branch tip's tree exactly"
    );
    let files = git_out(fx.repo_path(), &["ls-tree", "-r", "--name-only", "main"]);
    assert!(
        !files.contains("keep.txt"),
        "deleted file must be absent: {files}"
    );
}

/// S-SHAPE-3 (R20, R22) — three commits each carrying `#N`, landed
/// `--as-is`, lands all three unchanged: `main` equals the branch tip and
/// the ahead-count is `3`.
#[test]
fn s_shape_3_three_numbered_commits_as_is_lands_all_three() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "a #1");
    commit_empty(&wt, "b #2");
    commit_empty(&wt, "c #3");
    let branch_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let pre_run_main = git_out(fx.repo_path(), &["rev-parse", "main"]);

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
        .code(0);

    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), branch_tip);
    let ahead = git_out(
        fx.repo_path(),
        &["rev-list", "--count", &format!("{pre_run_main}..main")],
    );
    assert_eq!(ahead, "3");
}

/// S-SHAPE-4 (R20) — a single commit carrying `#N`, no flag, lands as
/// exactly the branch's own commit (byte-identical SHA and message).
#[test]
fn s_shape_4_single_numbered_commit_no_flag_lands_as_its_own_commit() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: one thing #2");
    let original_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let original_msg = raw_commit_body(fx.repo_path(), "feat");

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
        .code(0);

    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "main"]),
        original_tip
    );
    assert_eq!(raw_commit_body(fx.repo_path(), "main"), original_msg);
}

/// S-SHAPE-5 (R20, R23) — a single commit landed via `--message-file`
/// re-messages it: a NEW commit, same tree, new message.
#[test]
fn s_shape_5_single_commit_message_file_recreates_with_new_message() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "b.txt", "feature\n", "feat: one thing");
    let original_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: renamed delivery\n\n#3514\n");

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
        .code(0);

    let main_tip = git_out(fx.repo_path(), &["rev-parse", "main"]);
    assert_ne!(
        main_tip, original_tip,
        "a re-message must create a new commit"
    );
    let (diff_ok, _) =
        git_out_allow_failure(fx.repo_path(), &["diff", "--quiet", &original_tip, "main"]);
    assert!(diff_ok, "the tree must be unchanged by a re-message");
    assert_eq!(
        raw_commit_body(fx.repo_path(), "main"),
        "feat: renamed delivery\n\n#3514\n"
    );
}

/// S-MSG-1 (R22, R19) — an untracked `MERGE_MESSAGE` file in the worktree
/// is ordinary dirt, not a message-source fallback: with no
/// `--message-file`, `land` refuses `worktree-dirty` and `main` is
/// unchanged.
#[test]
fn s_msg_1_untracked_merge_message_file_is_dirt_not_a_fallback() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);
    std::fs::write(
        wt.join("MERGE_MESSAGE"),
        "feat: from the branch file\n\n#4242\n",
    )
    .unwrap();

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("worktree-dirty:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// S-MSG-2 (R23) — a message file whose `#NNNN` sits at column zero is
/// stored VERBATIM, with `#` lines preserved (not stripped as comments,
/// which differs from `git commit -F`'s default cleanup).
#[test]
fn s_msg_2_message_with_hash_at_column_zero_stored_verbatim() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");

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
        .code(0);

    assert_eq!(
        raw_commit_body(fx.repo_path(), "main"),
        "feat: x\n\n#3514\n"
    );
}

/// R23 (criterion 2) — leading blank lines and trailing whitespace are
/// removed, and a single trailing newline is appended.
#[test]
fn r23_leading_blank_lines_and_trailing_whitespace_cleaned() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "\n\nfeat: x\n#3514\n\n\n");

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
        .code(0);

    assert_eq!(raw_commit_body(fx.repo_path(), "main"), "feat: x\n#3514\n");
}

/// S-MSG-3, empty variant (R23) — an empty message file refuses
/// `message-empty-subject`; nothing modified.
#[test]
fn s_msg_3_empty_message_is_message_empty_subject() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "");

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
        .code(2);

    assert!(first_line(&assert.get_output().stderr).starts_with("message-empty-subject:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// S-MSG-3, whitespace-only variant (R23) — the same refusal.
#[test]
fn s_msg_3_whitespace_only_message_is_message_empty_subject() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "   \n\t\n  ");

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
        .code(2);

    assert!(first_line(&assert.get_output().stderr).starts_with("message-empty-subject:"));
}

/// R23 (criterion 5) — a nonexistent `--message-file` path exits 2
/// `message-unreadable:` naming the path.
#[test]
fn r23_nonexistent_message_path_is_message_unreadable() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--message-file",
            "/nonexistent/path/MSG",
        ])
        .assert()
        .code(2);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("message-unreadable:"));
    assert!(stderr.contains("/nonexistent/path/MSG"));
}

/// R23 (criterion 6) — `git fsck --strict` reports no error on the new
/// collapsed commit.
#[test]
fn r23_fsck_reports_no_error_on_the_collapsed_commit() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");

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
        .code(0);

    let out = StdCommand::new("git")
        .arg("-C")
        .arg(fx.repo_path())
        .args(["fsck", "--strict"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "fsck --strict failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// S-MSG-4 (R24) — a message with no task number exits 2
/// `message-task-number-missing`; nothing modified.
#[test]
fn s_msg_4_message_without_task_number_is_message_task_number_missing() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n");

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
        .code(2);

    assert!(first_line(&assert.get_output().stderr).starts_with("message-task-number-missing:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// R24 (criterion 2) — `#NNNN` in a parenthesised suffix is accepted.
#[test]
fn r24_message_with_number_in_parens_is_accepted() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x (#3514)\n");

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
        .code(0);
}

/// R24 (criterion 3) — `#NNNN` anywhere in the body (`refs #3514`) is
/// accepted.
#[test]
fn r24_message_with_number_in_body_is_accepted() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\nrefs #3514\n");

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
        .code(0);
}

/// S-MSG-5 (R24) — `--as-is` with commits `a #1`, `b`, `c #3`: exits 1
/// `commit-task-number-missing` naming commit `b`'s full SHA and not `a`'s
/// or `c`'s; nothing modified.
#[test]
fn s_msg_5_as_is_one_commit_lacking_number_names_it_and_not_the_others() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "a #1");
    commit_empty(&wt, "b");
    let b_sha = git_out(&wt, &["rev-parse", "HEAD"]);
    commit_empty(&wt, "c #3");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert!(first_line(stderr.as_bytes()).starts_with("commit-task-number-missing:"));
    assert!(stderr.contains(&b_sha), "must name b's SHA: {stderr}");
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// R24 (criterion 5) — a single commit lacking a number, no flag, refuses
/// `commit-task-number-missing` (exit 1, distinct from the collapse
/// path's exit-2 `message-task-number-missing`).
#[test]
fn r24_single_commit_lacking_number_no_flag_is_refused() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x");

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("commit-task-number-missing:"));
}

/// R24 (criterion 6) — the recovery for the previous scenario: the same
/// single commit, landed via `--message-file` carrying a number, succeeds
/// (the re-message path IS the documented recovery).
#[test]
fn r24_single_commit_lacking_number_message_file_recovers() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");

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
        .code(0);
}

/// S-MSG-6, present variant (R25) — a message ending with a
/// `Co-Authored-By` trailer stores it EXACTLY ONCE, verbatim — the tool
/// never deduplicates or edits it.
#[test]
fn s_msg_6_trailer_present_is_preserved_exactly_once() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(
        msg_dir.path(),
        "feat: the real delivery\n\n#3514\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n",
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
        .code(0);

    let body = raw_commit_body(fx.repo_path(), "main");
    assert_eq!(body.matches("Co-Authored-By").count(), 1);
}

/// S-MSG-6, absent variant (R25) — a message without the trailer stores
/// none — the tool never adds it either.
#[test]
fn s_msg_6_trailer_absent_stays_absent() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: the real delivery\n\n#3514\n");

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
        .code(0);

    assert!(!raw_commit_body(fx.repo_path(), "main").contains("Co-Authored-By"));
}

/// S-MSG-7 (R26) — with no committer identity resolving anywhere (repo
/// config unset, and `HOME`/`XDG_CONFIG_HOME` isolated to an empty
/// directory so no ambient identity leaks in), a COLLAPSE refuses
/// `commit-identity-missing`; nothing modified.
#[test]
fn s_msg_7_no_committer_identity_collapse_refused() {
    let fx = new_repo_no_identity();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let main_before = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: x\n\n#3514\n");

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("commit-identity-missing:"));
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), main_before);
}

/// R26 (criterion 2) — the same no-identity repository, a single commit,
/// no flag: no new commit object is created, so no identity is needed and
/// the land succeeds.
#[test]
fn r26_single_commit_no_identity_needed_lands() {
    let fx = new_repo_no_identity();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(0);
}

// ═══════════════════════════════════════════════════════════════════════
// §4.6 — Landing (R27–R31)
// ═══════════════════════════════════════════════════════════════════════

/// S-LAND-1 (R27, R28, R29, R30) — a clean CASE 1 landing: `main` becomes
/// the delivery tip with exactly one parent, the branch equals `main`
/// (collapse path), the primary is synced (HEAD, index, working tree all
/// agree with the new tip and `status --porcelain` is empty), and both
/// `main` and the branch carry a `puck merge land:` reflog entry.
#[test]
fn s_land_1_clean_case_1_lands_and_syncs_and_reflogs() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "wip 1");
    commit_empty(&wt, "wip 2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: the real delivery\n\n#3514\n");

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
        .code(0);

    let main_tip = git_out(fx.repo_path(), &["rev-parse", "main"]);
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "feat"]), main_tip);
    let parents = git_out(fx.repo_path(), &["cat-file", "-p", &main_tip]);
    assert_eq!(
        parents.lines().filter(|l| l.starts_with("parent ")).count(),
        1
    );
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "HEAD"]), main_tip);
    assert_eq!(
        git_out(fx.repo_path(), &["symbolic-ref", "HEAD"]),
        "refs/heads/main"
    );
    assert_eq!(git_out(fx.repo_path(), &["status", "--porcelain"]), "");
    let (diff_ok, _) = git_out_allow_failure(fx.repo_path(), &["diff", "--quiet", "HEAD"]);
    assert!(diff_ok);
    assert!(
        git_out(fx.repo_path(), &["reflog", "show", "main", "-1"]).contains("puck merge land:")
    );
    assert!(
        git_out(fx.repo_path(), &["reflog", "show", "feat", "-1"]).contains("puck merge land:")
    );
}

/// S-LAND-2 (R29) — a delivery that deletes a tracked file leaves that
/// file absent ON DISK in the primary afterward.
#[test]
fn s_land_2_delivery_deletes_a_file_absent_in_primary() {
    let fx = new_repo();
    commit_file(fx.repo_path(), "gone.txt", "x\n", "chore: seed #9");
    let wt = branch_with_worktree(&fx, "feat", "wt");
    git_fixture(&wt, &["rm", "-q", "gone.txt"]);
    git_fixture(&wt, &["commit", "-q", "-m", "feat: remove gone.txt #2"]);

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
        .code(0);

    assert!(!fx.repo_path().join("gone.txt").exists());
}

/// R29 (criterion "a delivery that adds a file in a new subdirectory") —
/// the file exists on disk in the primary with the committed content.
#[test]
fn r29_delivery_adds_file_in_new_subdirectory() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    std::fs::create_dir_all(wt.join("sub/dir")).unwrap();
    commit_file(
        &wt,
        "sub/dir/new.txt",
        "hello\n",
        "feat: add sub/dir/new.txt #2",
    );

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
        .code(0);

    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join("sub/dir/new.txt")).unwrap(),
        "hello\n"
    );
}

/// S-LAND-3 (R27) — with `merge.ff=false` set repo-wide, a landable
/// branch still lands as a fast-forward (a pointer move, never a merge
/// commit) — the tool never shells to a config-dependent `git merge`.
#[test]
fn s_land_3_merge_ff_false_config_does_not_produce_a_merge_commit() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["config", "merge.ff", "false"]);
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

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
        .code(0);

    let main_tip = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let parents = git_out(fx.repo_path(), &["cat-file", "-p", &main_tip]);
    assert_eq!(
        parents.lines().filter(|l| l.starts_with("parent ")).count(),
        1
    );
}

/// S-LAND-5 (R31) — a stress check, NOT CI-gating per R31's own label:
/// two concurrent `land` invocations against two landable branches in the
/// same repo. Marked `#[ignore]` for that reason; run by hand with
/// `cargo test --test merge_acceptance -- --ignored s_land_5`.
#[test]
#[ignore = "R31: non-gating stress check by the spec's own label, not a CI-gating test"]
fn s_land_5_two_concurrent_lands_exactly_one_succeeds() {
    let fx = new_repo();
    let wt_a = branch_with_worktree(&fx, "feat-a", "wt-a");
    commit_empty(&wt_a, "feat: a #1");
    let wt_b = branch_with_worktree(&fx, "feat-b", "wt-b");
    commit_empty(&wt_b, "feat: b #2");

    let mut child_a = support::puck(Some(fake_home()), true)
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env("XDG_CONFIG_HOME", fake_home())
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat-a",
            "--as-is",
        ])
        .spawn()
        .unwrap();
    let mut child_b = support::puck(Some(fake_home()), true)
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env("XDG_CONFIG_HOME", fake_home())
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat-b",
            "--as-is",
        ])
        .spawn()
        .unwrap();
    let status_a = child_a.wait().unwrap();
    let status_b = child_b.wait().unwrap();

    let successes = [status_a.success(), status_b.success()]
        .into_iter()
        .filter(|s| *s)
        .count();
    assert_eq!(
        successes, 1,
        "exactly one of the two concurrent lands must succeed"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// §4.7 — Verify (R32–R33)
// ═══════════════════════════════════════════════════════════════════════

/// S-VER-1 (R32, R34) — with no `--verify-cmd`, the report carries
/// `prev_base:` (the pre-run `main`) and `rollback:` (the exact reset
/// command), and `verify: not run`.
#[test]
fn s_ver_1_no_verify_cmd_reports_prev_base_rollback_verify_not_run() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);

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
        .code(0);

    let stdout = stdout_of(&assert);
    assert!(stdout.contains(&format!("prev_base: {prev_base}")));
    assert!(
        stdout
            .lines()
            .any(|l| l.starts_with("rollback: git -C") && l.contains(&prev_base))
    );
    assert!(stdout.contains("verify: not run"));
}

/// S-VER-2 (R32) — the reported `prev_base` survives a later, unrelated
/// git operation (one that would overwrite `ORIG_HEAD`) — the value is
/// captured at preflight, never re-derived live.
#[test]
fn s_ver_2_reported_prev_base_survives_a_later_unrelated_git_operation() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);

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
        .code(0);
    let stdout = stdout_of(&assert);
    assert!(stdout.contains(&prev_base));

    commit_empty(fx.repo_path(), "chore: unrelated post-land commit #9");

    assert!(stdout.contains(&prev_base));
}

/// S-VER-3 (R32) — running the printed `rollback:` command VERBATIM (not
/// a reconstructed equivalent) returns `main` exactly to `prev_base` and
/// leaves the branch untouched.
#[test]
fn s_ver_3_running_the_printed_rollback_returns_trunk_untouches_branch() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);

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
        .code(0);
    let stdout = stdout_of(&assert);
    let feat_after_land = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    let rollback_line = stdout
        .lines()
        .find(|l| l.starts_with("rollback:"))
        .expect("rollback: line must be present")
        .strip_prefix("rollback: ")
        .unwrap();
    let parts: Vec<&str> = rollback_line.split_whitespace().collect();
    // Parse and execute the printed command rather than reconstructing an
    // equivalent one: `git -C <repo> reset --hard <sha>`.
    let status = StdCommand::new(parts[0])
        .args(&parts[1..])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .expect("printed rollback command must be executable as-is");
    assert!(
        status.success(),
        "printed rollback command must succeed: {rollback_line}"
    );

    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "main"]), prev_base);
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "feat"]),
        feat_after_land
    );
}

/// S-VER-4 (R33) — `--verify-cmd 'false | cat'` exits 4, stderr's first
/// line is `verify-failed:`, the report reads `verify: failed exit 1`,
/// and `main` is NOT rolled back. Positive control in the same test:
/// `bash -c 'false | cat'` WITHOUT `pipefail` exits 0 — proving the tool
/// must set `pipefail` itself for the failure to be observed at all.
#[test]
fn s_ver_4_verify_cmd_pipefail_failure_not_rolled_back_with_positive_control() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
            "--verify-cmd",
            "false | cat",
        ])
        .assert()
        .code(4);

    assert!(first_line(&assert.get_output().stderr).starts_with("verify-failed:"));
    assert!(stdout_of(&assert).contains("verify: failed exit 1"));
    let main_tip = git_out(fx.repo_path(), &["rev-parse", "main"]);
    let branch_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    assert_eq!(
        main_tip, branch_tip,
        "a red verify must not trigger an automatic rollback"
    );

    // Positive control: without `set -o pipefail`, `false | cat` exits 0.
    let control = StdCommand::new("bash")
        .args(["-c", "false | cat"])
        .status()
        .unwrap();
    assert!(
        control.success(),
        "positive control: plain bash -c without pipefail must exit 0"
    );
}

/// S-VER-5 (R33, R34) — a `--verify-cmd` that writes to both its own
/// stdout and stderr has BOTH streams forwarded to the TOOL's stderr;
/// none of it reaches the tool's own stdout, which still carries
/// `verify: passed`.
#[test]
fn s_ver_5_verify_cmd_child_output_isolated_to_stderr() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

    // The report's own `verify: passed \`<cmd>\`` line quotes the verify
    // command's TEXT verbatim (R34), so a naive substring check against
    // stdout for a word that also appears inside the command string would
    // pass even if the child's real output never leaked. Checking for the
    // marker as a STANDALONE LINE distinguishes "the child's own stdout
    // printed this" from "the report echoed the command that mentions it".
    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
            "--verify-cmd",
            "echo GLITCH_STDOUT_MARKER >&1; echo GLITCH_STDERR_MARKER >&2; true",
        ])
        .assert()
        .code(0);

    let stdout = stdout_of(&assert);
    let stderr = stderr_of(&assert);
    assert!(
        !stdout.lines().any(|l| l == "GLITCH_STDOUT_MARKER"),
        "child stdout must not leak to the tool's stdout as its own line: {stdout}"
    );
    assert!(stderr.lines().any(|l| l == "GLITCH_STDOUT_MARKER"));
    assert!(stderr.lines().any(|l| l == "GLITCH_STDERR_MARKER"));
    assert!(stdout.contains("verify: passed"));
}

/// S-VER-6 (R33, R34) — with `PATH` emptied so `bash` itself cannot be
/// located, a `--verify-cmd` spawn failure is exit 4 `verify-failed:`
/// naming the spawn error, and `main` has still moved to the delivery tip
/// (verify runs after step (4) of R28, so a spawn failure is
/// "modified, then failed", not a refusal). Superseded (revision 1 / this
/// suite's own prior assertion): this test previously asserted
/// `verify: not run`, reasoning that the report's states were only
/// `not run` / `passed` / `failed exit <n>` — R33's own criterion and
/// R34's field definition both name a FOURTH state,
/// `` failed spawn `<cmd>` ``, specifically for a process that never
/// started; `not run` means no `--verify-cmd` was given at all, which is
/// not this scenario. Confirmed directly against the built binary before
/// being written up: the CURRENT implementation still prints
/// `verify: not run` here, so this assertion is RED — a genuine
/// spec-conformance gap in the implementation, not a test defect.
#[test]
fn r33_verify_cmd_spawn_failure_is_exit_4_verify_failed() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");

    let assert = puck()
        .env("PATH", "")
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
            "--verify-cmd",
            "true",
        ])
        .assert()
        .code(4);

    assert!(first_line(&assert.get_output().stderr).starts_with("verify-failed:"));
    let stdout = stdout_of(&assert);
    assert!(
        stdout.contains("verify: failed spawn `true`"),
        "R33/R34 require the fourth verify: state on a spawn failure: {stdout}"
    );
    let branch_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "main"]),
        branch_tip,
        "main must still have moved to the delivery tip despite the spawn failure"
    );
}

/// S-VER-7 (R32 criterion 4, R35) — with `<repo>` containing a space, the
/// printed `rollback:` and `recover:` lines are valid POSIX `sh` commands
/// for that path — R32 requires single-quoting whenever the path contains
/// a character outside `[A-Za-z0-9_./-]`. Running each line through
/// `sh -c` VERBATIM (not a hand-reconstructed equivalent) confirms the
/// quoting actually works rather than merely looking plausible. Two
/// independent repositories are used for the two halves so that rolling
/// `main` back in the first cannot disturb `delete-branch`'s landed
/// predicate (R36) — ancestry first, with R42's patch-equivalence fallback
/// since revision 3 — in the second.
#[test]
fn s_ver_7_repo_path_containing_a_space_rollback_and_recover_are_valid_shell_commands() {
    let outer = TempDir::new().unwrap();

    // `rollback:` half.
    let repo_a = outer.path().join("repo with space");
    init_repo_at(&repo_a);
    let wt_a = outer.path().join("wt-a");
    git_fixture(&repo_a, &["branch", "feat", "main"]);
    git_fixture(
        &repo_a,
        &["worktree", "add", "-q", wt_a.to_str().unwrap(), "feat"],
    );
    commit_empty(&wt_a, "feat: x #2");
    let prev_base = git_out(&repo_a, &["rev-parse", "main"]);

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo_a.to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .code(0);
    let rollback = stdout_of(&assert)
        .lines()
        .find(|l| l.starts_with("rollback:"))
        .expect("rollback: line must be present")
        .strip_prefix("rollback: ")
        .unwrap()
        .to_string();
    let status = StdCommand::new("sh")
        .args(["-c", &rollback])
        .status()
        .unwrap();
    assert!(
        status.success(),
        "printed rollback: line must be a valid sh command: {rollback}"
    );
    assert_eq!(git_out(&repo_a, &["rev-parse", "main"]), prev_base);

    // `recover:` half — a SEPARATE repository, so the rollback above
    // cannot un-land `feat` here.
    let repo_b = outer.path().join("repo with space too");
    init_repo_at(&repo_b);
    let wt_b = outer.path().join("wt-b");
    git_fixture(&repo_b, &["branch", "feat", "main"]);
    git_fixture(
        &repo_b,
        &["worktree", "add", "-q", wt_b.to_str().unwrap(), "feat"],
    );
    commit_empty(&wt_b, "feat: x #2");
    puck()
        .args([
            "merge",
            "land",
            "--repo",
            repo_b.to_str().unwrap(),
            "--branch",
            "feat",
            "--as-is",
        ])
        .assert()
        .code(0);

    let assert = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            repo_b.to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(0);
    let recover = stdout_of(&assert)
        .lines()
        .find(|l| l.starts_with("recover:"))
        .expect("recover: line must be present")
        .strip_prefix("recover: ")
        .unwrap()
        .to_string();
    let status = StdCommand::new("sh")
        .args(["-c", &recover])
        .status()
        .unwrap();
    assert!(
        status.success(),
        "printed recover: line must be a valid sh command: {recover}"
    );
    let (recreated, _) = git_out_allow_failure(&repo_b, &["rev-parse", "refs/heads/feat"]);
    assert!(recreated, "recover: must recreate refs/heads/feat");
}

// ═══════════════════════════════════════════════════════════════════════
// §4.8 — Reports (R34–R35)
// ═══════════════════════════════════════════════════════════════════════

/// S-REP-1 (R34) — four WIP commits collapsed: stdout is EXACTLY nine
/// lines; `commits: 4 -> 1`; the `delivery:` line's SHA equals `main`'s
/// new tip and carries the delivery subject.
#[test]
fn s_rep_1_four_wip_commits_collapsed_report_shape_exact() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    for i in 1..=4 {
        commit_empty(&wt, &format!("wip {i}"));
    }
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: the real delivery\n\n#3514\n");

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
        .code(0);

    let stdout = stdout_of(&assert);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.len(),
        9,
        "stdout must be exactly nine lines: {stdout}"
    );
    assert_eq!(lines[2], "commits: 4 -> 1");
    let main_tip = git_out(fx.repo_path(), &["rev-parse", "main"]);
    assert_eq!(
        lines[3],
        format!("delivery: {main_tip} feat: the real delivery")
    );
}

/// R34 (criterion 2) — three commits landed `--as-is` produce THREE
/// `delivery:` lines, in the order of `rev-list --reverse`.
#[test]
fn r34_as_is_three_commits_reports_three_delivery_lines_in_order() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "a #1");
    commit_empty(&wt, "b #2");
    commit_empty(&wt, "c #3");
    let prev_base = git_out(fx.repo_path(), &["rev-parse", "main"]);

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
        .code(0);

    let stdout = stdout_of(&assert);
    let delivery_lines: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("delivery: "))
        .collect();
    assert_eq!(delivery_lines.len(), 3);
    let expected_order = git_out(
        fx.repo_path(),
        &["rev-list", "--reverse", &format!("{prev_base}..main")],
    );
    let expected_shas: Vec<&str> = expected_order.lines().collect();
    for (line, sha) in delivery_lines.iter().zip(expected_shas.iter()) {
        assert!(
            line.contains(sha),
            "delivery line {line:?} must lead with {sha}"
        );
    }
}

/// R34 (criterion 3) — every stdout line matches `^[a-z_]+: .+$` and no
/// key repeats except `delivery:`.
#[test]
fn r34_every_stdout_line_matches_key_value_shape_no_duplicate_keys_except_delivery() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "a #1");
    commit_empty(&wt, "b #2");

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
        .code(0);

    let stdout = stdout_of(&assert);
    let mut seen_keys: Vec<String> = Vec::new();
    for line in stdout.lines() {
        assert!(
            matches_key_value_shape(line),
            "line does not match key: value shape: {line:?}"
        );
        let key = line.split_once(':').unwrap().0.to_string();
        if key != "delivery" {
            assert!(
                !seen_keys.contains(&key),
                "key {key:?} must not repeat (except delivery): {stdout}"
            );
        }
        seen_keys.push(key);
    }
}

/// S-DEL-3 (R36, R38, R35) — a landed branch whose worktree holds only
/// content ignored by a COMMITTED `.gitignore` proceeds: exit 0, the
/// worktree and branch are gone, `delete-branch`'s stdout is exactly four
/// lines, and RUNNING the printed `recover:` command (parsed, not
/// reconstructed) recreates the branch at the reported tip.
#[test]
fn s_del_3_landed_worktree_only_ignored_content_proceeds_recover_works() {
    let fx = new_repo();
    commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "chore: gitignore #9",
    );
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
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
        .code(0);
    std::fs::create_dir_all(wt.join("target")).unwrap();
    std::fs::write(wt.join("target/f"), "z").unwrap();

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
        .code(0);

    let stdout = stdout_of(&assert);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.len(),
        4,
        "stdout must be exactly four lines: {stdout}"
    );
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(!wt.exists(), "worktree directory must be gone");

    let recover_line = lines
        .iter()
        .find(|l| l.starts_with("recover:"))
        .expect("recover: line must be present")
        .strip_prefix("recover: ")
        .unwrap();
    let parts: Vec<&str> = recover_line.split_whitespace().collect();
    let status = StdCommand::new(parts[0])
        .args(&parts[1..])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .expect("printed recover command must be executable as-is");
    assert!(status.success());
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).contains("feat"));
}

// ═══════════════════════════════════════════════════════════════════════
// §4.9 — delete-branch (R36–R38, R42)
// ═══════════════════════════════════════════════════════════════════════

/// S-DEL-1 (R36, R42, R46) — a branch with one unlanded commit refuses
/// `branch-not-landed`. RE-DERIVED for revision 5 (`#3641`): the first
/// stderr line is now R46's entry count, exactly
/// `branch-not-landed: feat: 1 of 1 entries are not on main`, followed by
/// the entry line `  committed absent x.txt`, then the `commits:` block
/// (`commits: 1 of 1 commits in main..feat are not on main` and
/// `  unlanded <sha40>`) and nothing else; no `landed-by:`; the branch and
/// worktree still exist. Revision 4's fixture was one `--allow-empty` commit;
/// under revision 5 an empty commit contributes no entry, so that fixture
/// now exits 0 with `landed-by: content 0` (R36) — the commit here changes
/// a file, so there is an entry to be absent.
#[test]
fn s_del_1_unlanded_commit_is_branch_not_landed_with_count() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "x.txt", "x\n", "feat: x #2");
    let branch_sha = git_out(&wt, &["rev-parse", "feat"]);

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        vec![
            "branch-not-landed: feat: 1 of 1 entries are not on main".to_string(),
            "  committed absent x.txt".to_string(),
            "commits: 1 of 1 commits in main..feat are not on main".to_string(),
            format!("  unlanded {branch_sha}"),
        ],
        "stderr: {stderr:?}"
    );
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).contains("feat"));
    assert!(wt.exists());
}

/// S-DEL-2 (R36, R45, R46) — a landed branch whose worktree holds an
/// untracked file absent from `main`. RE-DERIVED for revision 5 (`#3641`):
/// the refusal is `branch-not-landed` (the identifier follows the condition,
/// "an entry not on main", not `worktree-dirty`), stderr is EXACTLY
/// `branch-not-landed: feat: 1 of 1 entries are not on main` and
/// `  untracked absent untracked.txt`; the worktree and file are intact.
#[test]
fn s_del_2_landed_worktree_untracked_file_refuses_file_intact() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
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
        .code(0);
    std::fs::write(wt.join("untracked.txt"), "d\n").unwrap();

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        vec![
            "branch-not-landed: feat: 1 of 1 entries are not on main",
            "  untracked absent untracked.txt",
        ],
        "stderr: {stderr:?}"
    );
    assert!(wt.join("untracked.txt").exists());
}

/// S-DEL-4 (R36) — a branch checked out in the primary refuses
/// `branch-checked-out-in-primary`.
#[test]
fn s_del_4_branch_checked_out_in_primary_refused() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["checkout", "-qb", "feat"]);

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
        .code(1);

    assert!(first_line(&assert.get_output().stderr).starts_with("branch-checked-out-in-primary:"));
}

/// S-DEL-6 (R36) — a landed branch whose worktree was already removed by
/// hand: `delete-branch` proceeds, reporting `worktree: none`.
#[test]
fn s_del_6_worktree_already_removed_by_hand_proceeds_worktree_none() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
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
        .code(0);
    std::fs::remove_dir_all(&wt).unwrap();
    git_fixture(fx.repo_path(), &["worktree", "prune"]);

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
        .code(0);

    assert!(stdout_of(&assert).contains("worktree: none"));
}

// ─── revision 3 (`#3704`) — R36's patch-equivalence fallback, R42's
// classification, R35/R36's `landed-by:` line. See the module doc's
// "Sanctioned reads" note for what was read in `libs/merge-core/cleanup.rs`
// and `error.rs` and why: confirming the current build is ancestry-only
// (so these are RED for the stated reason) and the current wire text of
// `BranchNotLanded` (so S-DEL-1's tightened assertion above is known to
// flip). No assertion below was drawn from either file's code — the
// message shapes are copied verbatim from the spec (R36, R42, R35). ───

/// Fixture-construction-only helper: the per-line leading mark (`+`/`-`)
/// `git cherry <upstream> <head>` prints — R43's own reference instrument,
/// used here ONLY to confirm a fixture reached the divergence regime R42
/// targets, never as part of the tool's own classification (which R42
/// requires the tool to compute in-library with no subprocess, R10).
/// Returns `(exited zero, marks)` rather than panicking on a non-zero
/// exit — `git cherry` can rc-128 with no merge base (the exact trap R42's
/// own rationale names, §1.3) or in principle disagree with a fixture's
/// construction on an unfamiliar `git` version, and every caller of this
/// helper is itself asserting a PRECONDITION, so a `git cherry` failure
/// must surface through the caller's own precondition message rather than
/// this helper's generic `git_out` panic text.
fn cherry_marks(repo: &Path, upstream: &str, head: &str) -> (bool, Vec<char>) {
    let (ok, out) = git_out_allow_failure(repo, &["cherry", upstream, head]);
    let marks = out.lines().filter_map(|l| l.chars().next()).collect();
    (ok, marks)
}

/// S-DEL-7 (R36, R42, R35) — Given three non-empty text commits, each
/// cherry-picked onto an advanced `main` so `feat` is NOT an ancestor of
/// `main` even though every commit's content now is, when `delete-branch`
/// runs on a clean worktree, then it exits 0, the branch and worktree are
/// gone, stderr contains EXACTLY one `landed-by:` line reading
/// `landed-by: patch-equivalence 3`, and running the printed `recover:`
/// command immediately afterward recreates `feat` at the reported `tip:`.
/// Mirrors R36's own third criterion and R42 (a)/(c)/(e).
#[test]
fn s_del_7_three_cherry_picked_commits_delete_by_patch_equivalence() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "a.txt", "one\n", "feat: a #2");
    commit_file(&wt, "b.txt", "two\n", "feat: b #2");
    commit_file(&wt, "c.txt", "three\n", "feat: c #2");
    let branch_shas: Vec<String> = git_out(&wt, &["rev-list", "--reverse", "main..feat"])
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(
        branch_shas.len(),
        3,
        "fixture must produce exactly three branch-side commits"
    );

    commit_file(
        fx.repo_path(),
        "unrelated.txt",
        "trunk\n",
        "chore: unrelated trunk advance #9",
    );
    for sha in &branch_shas {
        git_fixture(fx.repo_path(), &["cherry-pick", sha]);
    }

    // Fixture-construction sanity, NOT an environment-dependent instrument
    // quirk (unlike S-DEL-10's whitespace precondition below): the
    // cherry-picks just performed deterministically make `feat` a
    // non-ancestor whose every commit is patch-equivalent to a `main`
    // commit, so this is asserted plainly rather than as `inconclusive:`.
    let (is_ancestor, _) = git_out_allow_failure(
        fx.repo_path(),
        &["merge-base", "--is-ancestor", "feat", "main"],
    );
    assert!(
        !is_ancestor,
        "fixture must leave feat NOT an ancestor of main"
    );
    let (cherry_ok, marks) = cherry_marks(fx.repo_path(), "main", "feat");
    assert!(
        cherry_ok && marks == vec!['-', '-', '-'],
        "fixture must make every branch commit patch-equivalent to a main commit: \
         ok={cherry_ok} marks={marks:?}"
    );
    let pre_delete_tip = git_out(fx.repo_path(), &["rev-parse", "feat"]);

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
        .code(0);

    let stderr = stderr_of(&assert);
    let landed_by: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("landed-by:"))
        .collect();
    assert_eq!(
        landed_by,
        vec!["landed-by: patch-equivalence 3"],
        "stderr must contain exactly this one landed-by: line: {stderr:?}"
    );
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(!wt.exists(), "worktree directory must be gone");

    // R35's four-line stdout contract holds on the patch-equivalence path
    // too — no fifth line, and `landed-by:` never leaks onto stdout
    // (R36's own text: "stdout is R35's four lines and nothing else").
    let stdout = stdout_of(&assert);
    let stdout_lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        stdout_lines.len(),
        4,
        "stdout must be exactly four lines: {stdout:?}"
    );
    assert!(
        !stdout.contains("landed-by:"),
        "landed-by: must be on stderr only: {stdout:?}"
    );
    assert!(
        stdout_lines
            .iter()
            .any(|l| *l == format!("tip: {pre_delete_tip}")),
        "tip: must equal the pre-delete branch tip: {stdout:?}"
    );

    let recover_line = stdout_lines
        .iter()
        .find(|l| l.starts_with("recover:"))
        .expect("recover: line must be present")
        .strip_prefix("recover: ")
        .unwrap();
    let parts: Vec<&str> = recover_line.split_whitespace().collect();
    let status = StdCommand::new(parts[0])
        .args(&parts[1..])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .expect("printed recover command must be executable as-is");
    assert!(status.success());
    // Not just "the branch exists again" — it must be recreated at the
    // EXACT captured tip. On this path that object is unreachable from any
    // ref once the branch and its reflog are gone (R30), so an
    // implementation that recreated `feat` at, say, its own cherry-picked
    // `main` copy would satisfy a bare existence check while failing this
    // one.
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "feat"]),
        pre_delete_tip,
        "recover: must recreate feat at the exact pre-delete tip, not merely re-create the name"
    );
}

/// S-DEL-8 (R36, R42, R46) — S-DEL-7's fixture plus a fourth branch commit
/// whose content is on no `main` commit: `delete-branch` exits 1
/// `branch-not-landed`. RE-DERIVED for revision 5: the first stderr line is
/// R46's `branch-not-landed: feat: 1 of 4 entries are not on main`, then
/// `  committed absent d.txt`, then the `commits: 1 of 4 commits in
/// main..feat are not on main` line and exactly one classed line
/// `  unlanded <sha40>` naming the fourth commit and no other SHA, no
/// `landed-by:` line, and nothing modified.
#[test]
fn s_del_8_one_unlanded_commit_among_cherry_picked_refuses_naming_only_it() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "a.txt", "one\n", "feat: a #2");
    commit_file(&wt, "b.txt", "two\n", "feat: b #2");
    commit_file(&wt, "c.txt", "three\n", "feat: c #2");
    let landed_shas: Vec<String> = git_out(&wt, &["rev-list", "--reverse", "main..feat"])
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(landed_shas.len(), 3);

    commit_file(
        fx.repo_path(),
        "unrelated.txt",
        "trunk\n",
        "chore: unrelated trunk advance #9",
    );
    for sha in &landed_shas {
        git_fixture(fx.repo_path(), &["cherry-pick", sha]);
    }

    commit_file(&wt, "d.txt", "four\n", "feat: d #5");
    let unlanded_sha = git_out(&wt, &["rev-parse", "feat"]);

    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert_eq!(
        first_line(stderr.as_bytes()),
        "branch-not-landed: feat: 1 of 4 entries are not on main",
        "stderr: {stderr:?}"
    );
    assert!(
        stderr.contains("  committed absent d.txt"),
        "stderr: {stderr:?}"
    );
    assert!(
        stderr
            .lines()
            .any(|l| l == "commits: 1 of 4 commits in main..feat are not on main"),
        "stderr: {stderr:?}"
    );
    let expected_line = format!("  unlanded {unlanded_sha}");
    let classed: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("  ") && !l.starts_with("  committed "))
        .collect();
    assert_eq!(
        classed,
        vec![expected_line.as_str()],
        "stderr must name exactly the fourth commit and no other: {stderr:?}"
    );
    for landed in &landed_shas {
        assert!(
            !stderr.contains(landed.as_str()),
            "stderr must not name a landed commit's SHA: {stderr:?}"
        );
    }
    assert!(
        !stderr.contains("landed-by:"),
        "an exit-1 delete-branch scenario must carry no landed-by: line: {stderr:?}"
    );
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-DEL-9 (R36, R42, R45) — Given a branch whose range holds a merge commit
/// (`git merge --no-ff` of a divergent side branch) with every OTHER
/// commit in range cherry-picked onto `main`, when `delete-branch` runs,
/// then (RE-DERIVED for revision 5) R42 declines on the merge and the content
/// tier decides: exit 0, `landed-by: content <F>`, the retired
/// `branch-range-has-merge` identifier appearing nowhere on stderr.
#[test]
fn s_del_9_merge_commit_in_range_is_decided_by_the_content_tier() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "a.txt", "one\n", "feat: a #2");
    let feat_commit_sha = git_out(&wt, &["rev-parse", "feat"]);

    git_fixture(fx.repo_path(), &["branch", "side", "main"]);
    let wt_side = fx.wt("wt-side");
    git_fixture(
        fx.repo_path(),
        &["worktree", "add", "-q", wt_side.to_str().unwrap(), "side"],
    );
    commit_file(&wt_side, "s.txt", "side\n", "chore: side #3");
    let side_commit_sha = git_out(&wt_side, &["rev-parse", "side"]);

    git_fixture(
        &wt,
        &[
            "merge",
            "--no-ff",
            "-q",
            "-m",
            "Merge side into feat #4",
            "side",
        ],
    );
    let merge_sha = git_out(&wt, &["rev-parse", "feat"]);
    git_fixture(
        fx.repo_path(),
        &["worktree", "remove", wt_side.to_str().unwrap()],
    );
    git_fixture(fx.repo_path(), &["branch", "-D", "side"]);

    // "all other commits cherry-picked onto main" (R42's own criterion
    // text) — only the merge commit itself is absent from main.
    //
    // An unrelated trunk advance FIRST (as S-DEL-7, 8 and 11 do): `git_fixture`
    // pins name and email but not the date, so a cherry-pick onto an unmoved
    // `main` inside the same wall-clock second is byte-identical to its
    // source, the merge base moves, and the population drops from 2 to 1
    // (`landed-by: content 1`) — a nondeterminism in the fixture, not the
    // product (#3641, Warden H2).
    commit_empty(fx.repo_path(), "chore: unrelated trunk advance #9");
    git_fixture(fx.repo_path(), &["cherry-pick", &feat_commit_sha]);
    git_fixture(fx.repo_path(), &["cherry-pick", &side_commit_sha]);

    let (is_ancestor, _) = git_out_allow_failure(
        fx.repo_path(),
        &["merge-base", "--is-ancestor", "feat", "main"],
    );
    assert!(
        !is_ancestor,
        "fixture must leave feat NOT an ancestor of main"
    );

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
        .code(0);

    // RE-DERIVED for revision 5 (R36, R42, R45): R42 declines on the merge,
    // the content tier decides. The committed population is the two changed
    // files (`a.txt` from the branch's own commit, `s.txt` brought in by the
    // merge), both identical on `main`, so `landed-by: content 2`; the retired
    // identifier appears nowhere.
    let stderr = stderr_of(&assert);
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        vec!["landed-by: content 2"],
        "stderr: {stderr:?}"
    );
    assert!(
        !stderr.contains("branch-range-has-merge") && !stderr.contains(&merge_sha),
        "the retired merge identifier must not appear: {stderr:?}"
    );
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(!wt.exists());
}

/// S-DEL-10 (R42, R46) — RE-DERIVED for revision 5: the first stderr line is
/// R46's `branch-not-landed: feat: 1 of 1 entries are not on main`, followed by
/// `  committed absent a.py` and the `commits:` block. Given a branch commit that adds `x = 1\n` to `a.py`
/// and a separate `main` commit that adds `    x = 1\n` at the same place
/// (a whitespace-only divergence `git cherry` marks `-`, asserted as a
/// precondition per R42's own criterion — an environment that does not
/// reproduce it fails `inconclusive:` rather than passing or being
/// skipped), when `delete-branch` runs, then it exits 1 `branch-not-landed`
/// naming `1 of 1` and a classed line `  whitespace-differs <sha40>`; and
/// nothing is modified.
#[test]
fn s_del_10_whitespace_only_divergence_refuses_whitespace_differs() {
    let fx = new_repo();
    commit_file(
        fx.repo_path(),
        "a.py",
        "def f():\n    return 1\n",
        "chore: a.py #2",
    );
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "a.py", "def f():\n    return 1\nx = 1\n", "feat: x #3");
    let branch_sha = git_out(&wt, &["rev-parse", "feat"]);
    commit_file(
        fx.repo_path(),
        "a.py",
        "def f():\n    return 1\n    x = 1\n",
        "chore: main x #4",
    );

    let (cherry_ok, marks) = cherry_marks(fx.repo_path(), "main", "feat");
    assert!(
        cherry_ok && marks == vec!['-'],
        "inconclusive: this fixture requires `git cherry main feat` to exit 0 and mark the \
         branch's whitespace-only-divergent commit `-` (patch-id blind to leading whitespace on \
         the changed line) for R42's whitespace-blindness regime to be exercised; got ok={cherry_ok} \
         marks={marks:?}"
    );

    let before = snapshot(fx.repo_path(), "feat", Some(&wt));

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
        .code(1);

    let stderr = stderr_of(&assert);
    assert_eq!(
        first_line(stderr.as_bytes()),
        "branch-not-landed: feat: 1 of 1 entries are not on main",
        "stderr: {stderr:?}"
    );
    assert!(
        stderr.contains("  committed absent a.py"),
        "stderr: {stderr:?}"
    );
    assert!(
        stderr
            .lines()
            .any(|l| l == "commits: 1 of 1 commits in main..feat are not on main"),
        "stderr: {stderr:?}"
    );
    assert!(
        stderr.contains(&format!("  whitespace-differs {branch_sha}")),
        "stderr: {stderr:?}"
    );
    assert!(
        !stderr.contains("landed-by:"),
        "an exit-1 delete-branch scenario must carry no landed-by: line: {stderr:?}"
    );
    assert_unchanged(&before, fx.repo_path(), "feat", Some(&wt));
}

/// S-DEL-11 (R36, R42, R45) — S-DEL-7's fixture plus a fourth, `--allow-empty`
/// branch commit. RE-DERIVED for revision 5: R42 still classifies the empty
/// commit `unlanded` (library boundary), but R45 evaluates the branch by
/// content and the empty commit changes no entry, so `delete-branch` exits 0
/// with `landed-by: content 3` and nothing on stderr names the empty commit.
/// (Revision 4's expectation — exit 1, `1 of 4` — is superseded.)
#[test]
fn s_del_11_empty_commit_among_cherry_picked_is_decided_by_the_content_tier() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "a.txt", "one\n", "feat: a #2");
    commit_file(&wt, "b.txt", "two\n", "feat: b #2");
    commit_file(&wt, "c.txt", "three\n", "feat: c #2");
    let landed_shas: Vec<String> = git_out(&wt, &["rev-list", "--reverse", "main..feat"])
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(landed_shas.len(), 3);

    commit_file(
        fx.repo_path(),
        "unrelated.txt",
        "trunk\n",
        "chore: unrelated trunk advance #9",
    );
    for sha in &landed_shas {
        git_fixture(fx.repo_path(), &["cherry-pick", sha]);
    }

    commit_empty(&wt, "feat: empty #5");
    let empty_sha = git_out(&wt, &["rev-parse", "feat"]);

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
        .code(0);

    let stderr = stderr_of(&assert);
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        vec!["landed-by: content 3"],
        "stderr: {stderr:?}"
    );
    assert!(
        !stderr.contains(&empty_sha),
        "nothing on stderr may name the empty commit: {stderr:?}"
    );
    assert!(git_out(fx.repo_path(), &["branch", "--list", "feat"]).is_empty());
    assert!(!wt.exists());
}

/// S-DEL-12 (R42) — Given a branch rooted in an unrelated history
/// (`git checkout --orphan`, one commit sharing no ancestor with `main`),
/// when `delete-branch` runs, then it exits 1 `branch-not-landed` naming
/// `1 of 1 entries` and (revision 5) the entry line `  committed absent
/// orphan.txt`; nothing is modified.
#[test]
fn s_del_12_orphan_branch_unrelated_history_refuses_branch_not_landed() {
    let fx = new_repo();
    let scratch = branch_with_worktree(&fx, "feat", "orphan-wt");
    git_fixture(&scratch, &["checkout", "-q", "--orphan", "feat-tmp"]);
    commit_file(&scratch, "orphan.txt", "orphan\n", "feat: orphan-root #2");
    let orphan_sha = git_out(&scratch, &["rev-parse", "feat-tmp"]);
    git_fixture(fx.repo_path(), &["branch", "-f", "feat", "feat-tmp"]);
    git_fixture(
        fx.repo_path(),
        &["worktree", "remove", scratch.to_str().unwrap()],
    );
    git_fixture(fx.repo_path(), &["branch", "-D", "feat-tmp"]);
    assert_eq!(git_out(fx.repo_path(), &["rev-parse", "feat"]), orphan_sha);

    let (is_ancestor, _) = git_out_allow_failure(
        fx.repo_path(),
        &["merge-base", "--is-ancestor", "feat", "main"],
    );
    assert!(
        !is_ancestor,
        "fixture must leave feat with no common ancestor with main"
    );

    let before = snapshot(fx.repo_path(), "feat", None);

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
        .code(1);

    // RE-DERIVED for revision 5 (R36, R45, R46): the first line is the entry
    // count, and the orphan tip's one entry is named. Whether R42 runs for a
    // branch with no merge base (and so whether a `commits:` block follows)
    // is not pinned by the spec, so the block is not asserted.
    let stderr = stderr_of(&assert);
    assert_eq!(
        first_line(stderr.as_bytes()),
        "branch-not-landed: feat: 1 of 1 entries are not on main",
        "stderr: {stderr:?}"
    );
    assert!(
        stderr.contains("  committed absent orphan.txt"),
        "stderr: {stderr:?}"
    );
    assert!(
        !stderr.contains("landed-by:"),
        "an exit-1 delete-branch scenario must carry no landed-by: line: {stderr:?}"
    );
    assert_unchanged(&before, fx.repo_path(), "feat", None);
}

/// S-DEL-13 (R36, R35) — Given a branch landed by `puck merge land` with a
/// clean worktree, when `delete-branch` runs, then it exits 0, stderr
/// contains EXACTLY one `landed-by:` line reading `landed-by: ancestry`,
/// and stdout is R35's four lines.
#[test]
fn s_del_13_branch_landed_by_puck_merge_land_reports_landed_by_ancestry() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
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
        .code(0);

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
        .code(0);

    let stderr = stderr_of(&assert);
    let landed_by: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("landed-by:"))
        .collect();
    assert_eq!(
        landed_by,
        vec!["landed-by: ancestry"],
        "stderr must contain exactly this one landed-by: line: {stderr:?}"
    );

    let stdout = stdout_of(&assert);
    assert_eq!(
        stdout.lines().count(),
        4,
        "stdout must be exactly four lines: {stdout:?}"
    );
}

/// R36 (criterion 2)'s collapse half — S-DEL-13 above only exercises
/// `--as-is`; the criterion text itself says "(collapse or `--as-is`)", so
/// this covers the other landing shape: given a branch landed by a
/// COLLAPSING `puck merge land --message-file`, when `delete-branch` runs
/// on the clean worktree, then it exits 0, stderr contains EXACTLY one
/// `landed-by: ancestry` line, and stdout is R35's four lines. The message
/// file lives in its own `TempDir`, never in the repo or worktree root
/// (a message file dropped there reads as worktree/primary dirt before
/// message resolution ever runs).
#[test]
fn r36_criterion_2_collapse_path_also_reports_landed_by_ancestry() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_file(&wt, "a.txt", "one\n", "feat: a #2");
    commit_file(&wt, "b.txt", "two\n", "feat: b #2");
    let msg_dir = TempDir::new().unwrap();
    let msg = write_message(msg_dir.path(), "feat: collapsed #3\n");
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
        .code(0);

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
        .code(0);

    let stderr = stderr_of(&assert);
    let landed_by: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("landed-by:"))
        .collect();
    assert_eq!(
        landed_by,
        vec!["landed-by: ancestry"],
        "stderr must contain exactly this one landed-by: line: {stderr:?}"
    );

    let stdout = stdout_of(&assert);
    assert_eq!(
        stdout.lines().count(),
        4,
        "stdout must be exactly four lines: {stdout:?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// §4.10 — Testability and probes (R37, R39, R40) — disposition notes
// ═══════════════════════════════════════════════════════════════════════

/// R37 (order + failure-after-worktree-removed criterion) — the
/// SUCCESSFUL ordering (worktree removed, then branch deleted) is already
/// asserted by every passing `delete-branch` scenario above (the worktree
/// directory is gone AND the branch ref is gone). The FAILURE half of
/// R37's own criterion — the destructive branch-delete step seeded to
/// fail — is asserted above too, in
/// `r6_exit_4_delete_branch_scenario_reports_removed_path_tip_and_recover`,
/// via a filesystem-permission fault injection rather than a library
/// seam. This is a STRONGER binding than the criterion asks for, not a
/// defect in it: the spec's own "library-boundary test" framing
/// (§4.6/§4.9's prose) is SUFFICIENT — a black-box fault injection also
/// reaches the identical code path, which the spec did not need to
/// promise and does not contradict by not promising it.
#[test]
#[ignore = "disposition note: real coverage is in the R6 exit-4 delete-branch test; this exists only so R37 has a doc-comment hit, and is ignored so it is not counted as an assertion"]
fn r37_disposition_note_failure_path_is_reachable_black_box_see_r6_test() {
    // Deliberately a no-op assertion; the real coverage lives in
    // `r6_exit_4_delete_branch_scenario_reports_removed_path_tip_and_recover`.
    // This function exists so R37 appears in at least one test's doc
    // comment per the spec's own verify contract (§7 item 1), pointing at
    // where the actual assertion lives rather than duplicating it.
}

/// R40 — six of the seven named probes have an OUTCOME-level black-box
/// scenario in this suite: (a) R5 exact-ref resolution with a shadowing
/// tag (`s_ref_1_shadowing_tag_lands_branch_commit_and_delete_removes_only_branch`);
/// (b) R9 no hook execution including `reference-transaction`
/// (`s_land_4_commit_msg_hook_is_bypassed_with_inline_positive_control`,
/// `s_land_6_reference_transaction_hook_is_bypassed_on_as_is_land_with_positive_control`);
/// (c) R23 empty-message rejection
/// (`s_msg_3_empty_message_is_message_empty_subject`); (d) R27 conditional
/// reference update (`s_land_1_clean_case_1_lands_and_syncs_and_reflogs`);
/// (e) R29 checkout semantics for index/working-tree/deletions
/// (`s_land_2_delivery_deletes_a_file_absent_in_primary`/
/// `r29_delivery_adds_file_in_new_subdirectory`); (g) R5 name reporting on
/// a case-insensitive filesystem, at the outcome level — a case-variant
/// name is `branch-not-found` and the exact-case ref survives untouched
/// (`case_variant_delete_branch_main_should_refuse_branch_not_found` and
/// its siblings in the case-variant section). (f) R37's conditional
/// reference delete has no outcome-level black-box scenario of its own in
/// THIS suite beyond the general delete-failure path
/// (`r6_exit_4_delete_branch_scenario_reports_removed_path_tip_and_recover`);
/// the interposed-commit race the criterion actually probes is R39's third
/// window and is stated there as library-boundary-only. What this suite
/// CANNOT verify for any of (a)–(g) is R40's own literal claim — WHICH
/// library call produced each outcome (a conditional-reference-update
/// primitive versus tool-authored lock/re-read/compare/write, for
/// instance, or whether a case-insensitive point lookup remains reachable
/// anywhere in the resolution path for (g)) — because that requires
/// reading `libs/merge-core`'s internals, which this suite is fenced from
/// doing. That specific claim is this suite's one confirmed
/// spec-completeness gap: R40 asks a black-box suite to report something
/// only a source read or a reviewer can establish.
///
/// **Revision 3 adds six more probes, (h)–(m), and NONE of them has an
/// outcome-level black-box scenario in this suite at all** — unlike (a)–(g)
/// above, which at least have a CLI-observable outcome even though the
/// "which call produced it" half is unreachable, (h)–(m) are entirely
/// library-internal facts about `git2::Diff::patchid`'s agreement (or not)
/// with plain `git patch-id`/`git cherry` on whitespace, binary, mode-only,
/// and (added in the `#3704` round-3 pass, Warden's H1 review) blank-line
/// and end-of-file placement — R40's own text states each is "a throwaway
/// repository driven by plain `git` … and by the built library …,
/// recorded in the completion report" (in the spec's words), never a CLI invocation this suite
/// could assert against. What each probe FEEDS is a mixed picture at the
/// `delete-branch` level: (h) (whitespace-blindness) and (l) (empty
/// commits) feed classifications this suite exercises black-box —
/// S-DEL-10 (whitespace), S-DEL-11 (empty commit, also S-DEL-1's fixture);
/// (k) (merge-commit handling) feeds S-DEL-9, where R42 declines on the merge
/// and the content tier decides (revision 5 retired `branch-range-has-merge`).
/// **(i) (binary-blob pairs), (j) (mode-only changes), and (m)
/// (blank-line/end-of-file placement, H1) feed NO scenario in this suite
/// at all** — R42's own criteria for these are worded as library-level
/// "classification returns" claims with no stated CLI wrapping (H1's own
/// `delete-branch`-level half IS black-box observable and lives in the
/// implementer's own `cmd/puck/tests/merge.rs`, not here), the `#3704`
/// dispatch named R42's "library-level classification returns" criteria as
/// out of this suite's scope, and no S-ID row exists for any of the three.
/// Their delete-branch-level CONSEQUENCES (exit code, the
/// `unlanded`/`landed` classed line, `landed-by:`) would be black-box
/// observable if written; this is a named,
/// undecided gap rather than a silent omission. The probes (h)–(m)
/// themselves, and R43's differential test that binds their git-side
/// expectations, are `libs/merge-core`'s to carry (R43's own criteria; out
/// of this suite's scope per the `#3704` dispatch).
#[test]
#[ignore = "disposition note only: no-op body, exists so R40 has a doc-comment hit; ignored so it is not counted as a passing assertion"]
fn r40_disposition_note_the_library_vs_tool_code_claim_is_not_black_box_observable() {
    // Deliberately a no-op assertion; see the doc comment above for what
    // this requirement's outcome-level half already has covered, and why
    // its literal "which call" half cannot be tested from outside.
}

/// R42 (the first classification-returns criterion, the classification
/// half of the second, the binary-pair criterion's `img.bin` case, and the
/// mode-only criterion's `run.sh` case) and R43 — R42's own criteria for
/// these four are worded as a library-level "classification returns
/// `landed`/`unlanded`" claim against the classification function §6
/// exposes ("given the repository, the trunk identity and the branch
/// identity, it returns … `landed`, `unlanded`, `whitespace-differs` …"),
/// not a CLI outcome — this suite can only observe what `delete-branch`
/// does with that return value, never call the classifier directly without
/// constructing a `merge_core` type (forbidden to a black-box suite). The
/// second criterion's classification half is otherwise covered black-box:
/// its DELETE-BRANCH-LEVEL half (exit 1, `1 of 4`, the `unlanded` line) is
/// S-DEL-8 above. The binary-pair and mode-only criteria have no black-box
/// scenario in this suite at all — see the R40 disposition note above;
/// that is a named gap. ⛔ **`#3704` round 3
/// (Warden's review) added seven MORE library-level criteria this suite
/// does not reach either, for the same reason** (H1, end-of-file, binary
/// add/delete, binary↔text both directions, stage-1-as-the-refusing-stage,
/// `M >= 1`) — all in `libs/merge-core/patch_equivalence.rs`'s own test
/// module, except H1's `delete-branch`-level half, which IS black-box
/// observable and lives in the implementer's OWN suite
/// (`cmd/puck/tests/merge.rs`), not here, since this file is Glitch's and
/// is authorised for doc-comment correction only, not new assertions.
/// R42's OWN last criterion — the `Command::new("git")` grep, re-asserted
/// over whatever module implements R42 — is checked the same way R10's
/// own identical criterion is (out-of-band via the shell, per
/// `r10_merge_core_manifest_depends_on_git2_not_gix`'s own doc comment),
/// not recorded as a Rust assertion
/// here. ⛔ **Stale claim corrected:** at the time this suite was WRITTEN
/// no R42 module existed, so the grep was vacuous then; `#3704` has since
/// landed `libs/merge-core/patch_equivalence.rs`, so the same grep is now
/// a real, meaningful check over that module (still never a Rust
/// assertion in this black-box file).
/// R43's differential test against `git cherry` is explicitly
/// `libs/merge-core`'s own `#[cfg(test)]` suite (R43's text: "a
/// differential test … run in the test as a subprocess"; §7's verify
/// contract item 2 lists it under `cargo test -p merge-core`, never under
/// `--test merge_acceptance`) — no outcome-level black-box scenario in
/// this suite, by the spec's own construction, not by an oversight here.
#[test]
#[ignore = "disposition note only: no-op body, exists so R42's library-classification criteria and R43 have a doc-comment hit; ignored so it is not counted as a passing assertion"]
fn r42_r43_disposition_note_library_classification_and_differential_test_are_forges() {
    // Deliberately a no-op assertion; R42's DELETE-BRANCH-LEVEL outcomes
    // are covered by S-DEL-7..12 above. R42's library-boundary
    // classification-returns criteria (1, 2's classification half, 7, 8)
    // and R43's differential test against `git cherry` live in
    // `libs/merge-core`'s own suite — see the doc comment above.
}

/// R5 (last criterion) — a `compile_fail` doc-test in `libs/merge-core`
/// showing the resolved-branch identity cannot be constructed from a
/// string literal outside the resolution step. This is a WHITE-BOX,
/// compile-time property of the library crate's own public types,
/// reviewer-checked against the public signatures per the criterion's own
/// text — it has no outcome this suite could observe across the CLI's
/// process boundary even in principle, unlike R40's probes above (which
/// are outcome-testable black-box even though the "which call" half is
/// not). This suite does not attempt it and does not claim it; it is the
/// implementer's and reviewer's responsibility, alongside R40's probes.
#[test]
#[ignore = "disposition note only: no-op body, exists so R5's compile_fail criterion has a doc-comment hit; ignored so it is not counted as a passing assertion"]
fn r5_disposition_note_compile_fail_doctest_is_not_black_box_observable() {
    // Deliberately a no-op assertion; the compile_fail doc-test lives in
    // libs/merge-core and is out of this suite's fence — see the doc
    // comment above.
}

/// R41 — path-safety during checkout sync and worktree removal. Ordinary
/// git tooling (`git add`, `git commit`, `git worktree add`) refuses to
/// create a tree entry containing `..` or an absolute path in the first
/// place, so there is no way to construct the R41 fixture (a tree-diff
/// entry named `../escape`) through this suite's black-box surface — the
/// spec's own criterion names it a "library-boundary test" for exactly
/// this reason. This requirement cannot produce a testable scenario from
/// outside the process.
#[test]
#[ignore = "disposition note only: no-op body, exists so R41 has a doc-comment hit; ignored so it is not counted as a passing assertion"]
fn r41_disposition_note_not_constructible_through_ordinary_git_tooling() {
    // Deliberately a no-op assertion; R41 is not black-box testable — see
    // the doc comment above.
}

// ═══════════════════════════════════════════════════════════════════════
// Case-variant defect (S-REF-2, S-REF-3) — RE-DERIVED from the amended
// spec (revision 2) after R5/R16/R36 were rewritten to resolve
// every branch name by selecting from the repository's own `refs/heads/*`
// enumeration, byte-for-byte, before any other guard runs. The four tests
// below carried a DIFFERENT expectation under revision 1 — that a
// case-variant name would trip the SAME guard as its exact-case
// counterpart (`branch-is-trunk`, `branch-checked-out-in-primary`) — which
// the amendment explicitly rejects: that answer is only what a
// case-FOLDING resolution could give, and the identical invocation on a
// case-sensitive filesystem is unambiguously `branch-not-found`, so an
// identifier that depends on the filesystem it happens to run on is not a
// stable one. All tests below are GREEN against the amended spec and the
// current implementation; each was confirmed directly against the built
// binary before being written up. This
// reproduces on a case-insensitive, case-preserving filesystem (this
// repo's own — macOS/APFS by default), which is why every test here opens
// with `assert_case_insensitive_filesystem_precondition()` per R5's own
// testability clause.
// ═══════════════════════════════════════════════════════════════════════

/// S-REF-2 (R5, R16), `delete-branch` half — Given a repo whose only
/// branch is the trunk, when `delete-branch --branch MAIN` (a case variant
/// of `main`) runs on a case-insensitive filesystem, then it refuses
/// `branch-not-found` (exit 2) naming `MAIN` — never `branch-is-trunk` —
/// because `MAIN` is simply absent from the repository's own
/// `refs/heads/*` enumeration, and `refs/heads/main` and its reflog
/// survive untouched. Superseded (revision 1 / this suite's own prior
/// expectation): `branch-is-trunk`, satisfied only by a case-folding point
/// lookup — rejected by R16's own anchor because the same invocation on a
/// case-sensitive filesystem could never produce it.
#[test]
#[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
fn case_variant_delete_branch_main_should_refuse_branch_not_found() {
    assert_case_insensitive_filesystem_precondition();
    let fx = new_repo();
    let pre_run_main = git_out(fx.repo_path(), &["for-each-ref", "refs/heads/main"]);

    let assert = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "MAIN",
        ])
        .assert()
        .code(2);

    let stderr = first_line(&assert.get_output().stderr);
    assert!(stderr.starts_with("branch-not-found:"), "{stderr}");
    assert!(stderr.contains("MAIN"), "{stderr}");
    assert_eq!(
        git_out(fx.repo_path(), &["for-each-ref", "refs/heads/main"]),
        pre_run_main,
        "refs/heads/main must still print the pre-run SHA"
    );
    assert!(
        !git_out(fx.repo_path(), &["reflog", "show", "main"]).is_empty(),
        "refs/heads/main's reflog must survive"
    );
}

/// S-REF-2 (R5, R16), `land` half — as the `delete-branch` half above:
/// `land --branch MAIN` on a case-insensitive filesystem refuses
/// `branch-not-found`, not `branch-is-trunk` and not `branch-not-ahead` —
/// R5's resolution runs before R16's trunk-identity guard, so an absent
/// name never reaches it. Superseded (revision 1 / this suite's own prior
/// expectation): `branch-is-trunk` — this suite originally expected R16 to
/// fire on the case-variant name; the amendment makes resolution fail
/// first instead.
#[test]
#[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
fn case_variant_land_main_should_refuse_branch_not_found() {
    assert_case_insensitive_filesystem_precondition();
    let fx = new_repo();
    let pre_run_main = git_out(fx.repo_path(), &["for-each-ref", "refs/heads/main"]);

    let assert = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "MAIN",
            "--as-is",
        ])
        .assert()
        .code(2);

    let stderr = first_line(&assert.get_output().stderr);
    assert!(stderr.starts_with("branch-not-found:"), "{stderr}");
    assert!(stderr.contains("MAIN"), "{stderr}");
    assert_eq!(
        git_out(fx.repo_path(), &["for-each-ref", "refs/heads/main"]),
        pre_run_main,
        "refs/heads/main must still print the pre-run SHA"
    );
    assert!(
        !git_out(fx.repo_path(), &["reflog", "show", "main"]).is_empty(),
        "refs/heads/main's reflog must survive"
    );
}

/// S-REF-3 (R5, R36), primary-HEAD half — Given a branch checked out in
/// the primary (not yet landed), when `delete-branch` names it by its
/// EXACT case, then it refuses `branch-checked-out-in-primary` (kept here
/// as the positive control proving that guard still fires on a name that
/// actually resolves); when the SAME branch is named with a DIFFERENT case
/// on a case-insensitive filesystem, then it refuses `branch-not-found`
/// instead, before the primary-HEAD guard is ever reached, and
/// `refs/heads/feat` is untouched. Superseded (revision 1 / this suite's
/// own prior expectation): this suite previously expected the SAME
/// `branch-checked-out-in-primary` identifier for both cases; R5's
/// resolve-before-any-guard ordering means an unresolved name is
/// `branch-not-found`, not a different guard falling through to
/// `branch-not-landed` (the pre-amendment defect this scenario reproduced)
/// and not the primary-HEAD guard either.
#[test]
#[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
fn case_variant_delete_branch_checked_out_in_primary_should_refuse_branch_not_found() {
    assert_case_insensitive_filesystem_precondition();
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["checkout", "-qb", "feat"]);
    commit_empty(fx.repo_path(), "feat: x #2");

    let exact = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(1);
    assert!(first_line(&exact.get_output().stderr).starts_with("branch-checked-out-in-primary:"));

    let pre_run_feat = git_out(fx.repo_path(), &["for-each-ref", "refs/heads/feat"]);
    let variant = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "FEAT",
        ])
        .assert()
        .code(2);

    let stderr = first_line(&variant.get_output().stderr);
    assert!(
        stderr.starts_with("branch-not-found:"),
        "a case variant of an unresolved name must report branch-not-found, before any other \
         guard runs: {stderr}"
    );
    assert_eq!(
        git_out(fx.repo_path(), &["for-each-ref", "refs/heads/feat"]),
        pre_run_feat,
        "refs/heads/feat must be unchanged"
    );
}

/// S-REF-3 (R5, R19, R36), worktree half — Given branch `feat` present
/// with a linked worktree (not yet landed), when either subcommand is
/// invoked naming it `FEAT` on a case-insensitive filesystem, then both
/// refuse `branch-not-found`, and `refs/heads/feat`, its reflog and its
/// worktree registration are all left exactly as they were — the
/// still-existing worktree is neither found nor touched, because `FEAT`
/// never resolves to anything R19's discovery could match against.
/// Superseded (revision 1 / this suite's own prior expectation): this
/// suite previously drove `land` then `delete-branch --branch FEAT` to
/// exit 0 and checked the report's canonical-name field and the worktree's
/// removal — reachable only because revision 1's guards accepted the
/// case-folded name. Under the amendment `FEAT` is `branch-not-found`
/// before any write, so that scenario no longer exists; the
/// canonical-name-reporting and worktree-removal properties it protected
/// are re-derived on an EXACT-case branch in
/// `delete_branch_reports_canonical_name_byte_exact_and_removes_the_worktree`
/// below.
#[test]
#[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
fn case_variant_feat_with_worktree_should_refuse_branch_not_found_leaving_worktree_registered() {
    assert_case_insensitive_filesystem_precondition();
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    let pre_run_feat = git_out(fx.repo_path(), &["for-each-ref", "refs/heads/feat"]);
    let pre_run_worktree_list = git_out(fx.repo_path(), &["worktree", "list"]);

    let delete = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "FEAT",
        ])
        .assert()
        .code(2);
    assert!(first_line(&delete.get_output().stderr).starts_with("branch-not-found:"));

    let land = puck()
        .args([
            "merge",
            "land",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "FEAT",
            "--as-is",
        ])
        .assert()
        .code(2);
    assert!(first_line(&land.get_output().stderr).starts_with("branch-not-found:"));

    assert_eq!(
        git_out(fx.repo_path(), &["for-each-ref", "refs/heads/feat"]),
        pre_run_feat,
        "refs/heads/feat must be unchanged"
    );
    assert!(
        !git_out(fx.repo_path(), &["reflog", "show", "feat"]).is_empty(),
        "refs/heads/feat's reflog must survive"
    );
    assert_eq!(
        git_out(fx.repo_path(), &["worktree", "list"]),
        pre_run_worktree_list,
        "the worktree registration must be untouched"
    );
    assert!(wt.exists(), "the worktree directory must still exist");
}

/// R34 (criterion 5) and R35 (criterion 3) — new criteria this revision
/// adds: `landed:` and `deleted:` name the resolved identity's canonical
/// name byte-for-byte against the pre-run
/// `git for-each-ref --format='%(refname:short)'` output, not merely
/// "whatever happens to look right". Exercised on an EXACT-case branch
/// because the case-variant path this suite originally used to probe
/// canonical-name reporting (`--branch FEAT`) no longer reaches a report
/// at all under the amended spec — see
/// `case_variant_feat_with_worktree_should_refuse_branch_not_found_leaving_worktree_registered`
/// above for that half. This also re-derives what that superseded test
/// protected on its second axis: the worktree is fully removed
/// (registration and directory), regardless of case questions.
#[test]
fn delete_branch_reports_canonical_name_byte_exact_and_removes_the_worktree() {
    let fx = new_repo();
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    let canonical_feat = git_out(
        fx.repo_path(),
        &[
            "for-each-ref",
            "--format=%(refname:short)",
            "refs/heads/feat",
        ],
    );

    let land = puck()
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
        .code(0);
    let land_stdout = stdout_of(&land);
    assert!(
        land_stdout.contains(&format!("landed: {canonical_feat} -> main")),
        "landed: must name the resolved canonical ref byte-for-byte: {land_stdout}"
    );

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
        .code(0);

    let stdout = stdout_of(&assert);
    assert!(
        stdout.contains(&format!("deleted: {canonical_feat}")),
        "deleted: must name the resolved canonical ref byte-for-byte: {stdout}"
    );
    assert!(!wt.exists(), "the worktree directory must be removed");
    assert!(
        !git_out(fx.repo_path(), &["worktree", "list"]).contains(wt.to_str().unwrap()),
        "the worktree registration must be removed"
    );
}

/// Restores a directory's mode on drop, so a failing assertion cannot leave a
/// `555` directory the tempdir teardown cannot delete.
struct ModeGuard {
    path: PathBuf,
    restore: u32,
}

impl Drop for ModeGuard {
    fn drop(&mut self) {
        if let Ok(meta) = std::fs::metadata(&self.path) {
            let mut perms = meta.permissions();
            std::os::unix::fs::PermissionsExt::set_mode(&mut perms, self.restore);
            if let Err(e) = std::fs::set_permissions(&self.path, perms) {
                eprintln!("ModeGuard: restoring mode failed: {e}");
            }
        }
    }
}

fn set_mode(path: &Path, mode: u32) {
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, mode);
    std::fs::set_permissions(path, perms).unwrap();
}

/// True when two paths name the same existing file-system entry (macOS
/// tempdirs surface as `/var/...` and `/private/var/...`).
fn same_path(a: &str, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Whether `git worktree list --porcelain` names `wt` as a registered worktree.
fn worktree_listed(repo: &Path, wt: &Path) -> bool {
    git_out(repo, &["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|l| l.strip_prefix("worktree "))
        .any(|p| same_path(p, wt))
}

/// S-DEL-15 (`delete-branch` half), R37 + R44 + R6 (`#4311`) — a landed
/// branch, clean worktree, holding an ignored `target/locked/` at mode `555`
/// with a regular file inside it. The directory removal (step 1) fails, so
/// the registration must still be intact (R37: directory before registration),
/// the run is exit 4 `worktree-remove-failed` (never exit 3 "nothing
/// modified"), and stderr is R7's first line plus R44's five lines in order.
/// Then, after `chmod 755`, the printed `recover:` command exits 0 and a
/// second `delete-branch` exits 0 with `worktree: none`.
#[test]
fn s_del_15_delete_branch_locked_ignored_dir_is_exit_4_with_registration_intact() {
    let fx = new_repo();
    commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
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
        .code(0);
    let tip = git_out(fx.repo_path(), &["rev-parse", "refs/heads/feat"]);
    let locked = wt.join("target/locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("f"), "x").unwrap();
    let reg = fx.repo_path().join(".git/worktrees/wt");
    assert!(
        reg.exists(),
        "inconclusive: precondition — registration must exist"
    );
    assert!(
        git_out(&wt, &["status", "--porcelain"]).is_empty(),
        "inconclusive: precondition — the worktree must be clean (target/ ignored)"
    );
    set_mode(&locked, 0o555);
    let guard = ModeGuard {
        path: locked.clone(),
        restore: 0o755,
    };

    let assert = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert();
    let out = assert.get_output().clone();
    let code = out.status.code();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let dump = format!("exit={code:?}\nstderr:\n{stderr}");

    assert_eq!(code, Some(4), "{dump}");
    let lines: Vec<&str> = stderr.lines().collect();
    assert!(
        lines
            .first()
            .is_some_and(|l| l.starts_with("worktree-remove-failed:")),
        "{dump}"
    );
    assert!(
        lines.first().is_some_and(|l| l.contains("target/locked")),
        "first line must name target/locked\n{dump}"
    );
    assert_eq!(
        lines.len(),
        6,
        "first line plus exactly R44's five lines\n{dump}"
    );
    assert!(
        lines
            .get(1)
            .and_then(|l| l.strip_prefix("directory: "))
            .and_then(|l| l.strip_suffix(" not completed"))
            .is_some_and(|p| same_path(p, &wt)),
        "{dump}"
    );
    assert!(
        lines
            .get(2)
            .and_then(|l| l.strip_prefix("registration: "))
            .and_then(|l| l.strip_suffix(" intact"))
            .is_some_and(|p| same_path(p, &reg)),
        "{dump}"
    );
    assert_eq!(
        lines.get(3).copied(),
        Some(format!("tip: {tip}").as_str()),
        "{dump}"
    );
    assert_eq!(
        lines.get(4).copied(),
        Some(format!("current: {tip}").as_str()),
        "current must equal tip\n{dump}"
    );
    let recover = lines.get(5).copied().unwrap_or_default().to_string();
    assert!(
        recover.starts_with("recover: git -C ") && recover.contains(" worktree remove --force "),
        "{dump}"
    );
    assert_eq!(stdout_of(&assert), "", "stdout must be empty on failure");

    // Observed state: nothing was half-removed.
    assert!(
        worktree_listed(fx.repo_path(), &wt),
        "worktree list must still name <wt>\n{dump}"
    );
    assert!(
        reg.exists(),
        "registration directory must still exist\n{dump}"
    );
    assert!(wt.exists(), "worktree directory must still exist\n{dump}");
    assert_eq!(
        git_out(fx.repo_path(), &["rev-parse", "refs/heads/feat"]),
        tip,
        "branch ref must be intact\n{dump}"
    );

    // The printed recovery handle works once the entry is removable, and the
    // ordinary command still works afterwards.
    set_mode(&locked, 0o755);
    let cmd = recover.strip_prefix("recover: ").unwrap_or_default();
    let recovered = StdCommand::new("sh")
        .arg("-c")
        .arg(cmd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .expect("sh runs");
    assert!(recovered.success(), "recover: command failed: {cmd}");
    assert!(!worktree_listed(fx.repo_path(), &wt));
    let again = puck()
        .args([
            "merge",
            "delete-branch",
            "--repo",
            fx.repo_path().to_str().unwrap(),
            "--branch",
            "feat",
        ])
        .assert()
        .code(0);
    assert!(stdout_of(&again).contains("worktree: none"));
    drop(guard);
}

// ═══════════════════════════════════════════════════════════════════════
// §4.2 topology amendments of 2026-10-28 / 2026-10-31 (`#3598`, `#3410`)
// R11, R12, R13, R14 (the `truth:` line), R50, R51, R53, R54;
// S-TOPO-11 … 60
// ═══════════════════════════════════════════════════════════════════════
//
// RED-PHASE DECLARATION (Glitch, #3598 / #3410). Every test below is derived
// from `docs/specs/puck-merge.md` on `main` (R11, R12, R13,
// R14, R50, R51, R53, R54, F16–F23, §7 item 15, the S-TOPO rows 1–60).
// Re-derived on 2026-11-03 from the first red suite, which was written for
// the 2026-09-15 names (`origin` canonical, `fork` the push remote);
// F21 reversed them (`origin` is the fork, `upstream` the
// canonical repository, both overridable per clone), R54 is new, and
// `remote-origin-not-canonical` is now `remote-not-canonical`. Nothing was
// read from `libs/merge-core/**` or `cmd/puck/merge.rs` for behaviour. The
// only reads outside the spec were this file's own existing fixture helpers
// (`new_repo`, `branch_with_worktree`, `snapshot`, the `gh`-shim pattern),
// declared in the module header above, and the two tool-half source files
// the R52 no-operator-names criterion names, grepped for two literal
// strings (`r52_tool_half_names_no_operator`). Every other assertion crosses
// the process boundary: exit code, stderr bytes, and `git` read-backs.
//
// Fixture rules these tests keep, each from the spec or a measured trap:
// - Every topology fixture has a commit on `main` (R53 resolves `main` in
//   all three shapes), except S-TOPO-42 and S-TOPO-48.
// - A global-level fixture gets its own per-test `TempDir` as `HOME` and
//   `XDG_CONFIG_HOME`. `fake_home()` is one shared directory and is never
//   written into.
// - A byte-identical comparison runs one repository twice (run, mutate, run)
//   so no tempdir path can differ between the two stderr captures.
// - Declarations are committed to `main` BEFORE the work branch is cut.

/// One `puck` run, captured whole.
struct Run {
    code: i32,
    stderr: Vec<u8>,
}

impl Run {
    fn err(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }

    fn lines(&self) -> Vec<String> {
        self.err().lines().map(str::to_string).collect()
    }

    fn line(&self, n: usize) -> String {
        self.lines().get(n - 1).cloned().unwrap_or_default()
    }
}

fn exec(mut cmd: Command) -> Run {
    let out = cmd.output().expect("puck spawns");
    Run {
        code: out.status.code().unwrap_or(-1),
        stderr: out.stderr,
    }
}

/// A primary on `main` with an optional committed `.puck-merge.toml`, a work
/// branch `feat` one commit ahead, and its linked worktree `wt`.
struct Topo {
    fx: Fixture,
    wt: PathBuf,
}

const DECL: &str = "landing = \"fork\"\ncanonical = \"acme/widget\"\n";
const DECL_FILE: &str = ".puck-merge.toml";

fn topo(decl: Option<&[u8]>) -> Topo {
    topo_setup(|repo| {
        if let Some(bytes) = decl {
            std::fs::write(repo.join(DECL_FILE), bytes).unwrap();
            git_fixture(repo, &["add", DECL_FILE]);
            git_fixture(repo, &["commit", "-q", "-m", "declare #1"]);
        }
    })
}

impl Topo {
    fn repo(&self) -> &Path {
        self.fx.repo_path()
    }

    fn remote(&self, name: &str, url: &str) {
        git_fixture(self.repo(), &["remote", "add", name, url]);
    }

    fn append_config(&self, bytes: &[u8]) {
        let path = self.repo().join(".git/config");
        let mut config = std::fs::read(&path).unwrap();
        config.extend_from_slice(bytes);
        std::fs::write(&path, config).unwrap();
    }

    fn run_on(&self, sub: &str, repo: &Path, f: impl FnOnce(&mut Command)) -> Run {
        self.run_in(sub, repo, fake_home(), f)
    }

    /// `run_on` under `home`, which the helper writes the fixture DS-2 into.
    fn run_in(&self, sub: &str, repo: &Path, home: &Path, f: impl FnOnce(&mut Command)) -> Run {
        let mut cmd = puck_in(home);
        cmd.args(["merge", sub, "--repo", repo.to_str().unwrap()]);
        let rest: Vec<&str> = match sub {
            "land" => vec!["--branch", "feat", "--as-is"],
            "delete-branch" => vec!["--branch", "feat"],
            _ => vec!["--worktree", self.wt.to_str().unwrap()],
        };
        cmd.args(rest);
        f(&mut cmd);
        exec(cmd)
    }

    fn run(&self, sub: &str) -> Run {
        self.run_on(sub, self.repo(), |_| {})
    }

    fn land(&self) -> Run {
        self.run("land")
    }

    fn snap(&self) -> Snapshot {
        snapshot(self.repo(), "feat", Some(&self.wt))
    }

    fn assert_unchanged(&self, before: &Snapshot) {
        assert_unchanged(before, self.repo(), "feat", Some(&self.wt));
    }
}

/// A CASE 2 fixture (`origin` only) with no declaration.
fn case2(url: &str) -> Topo {
    case_2_named("origin", url)
}

/// A CASE 2 fixture with one remote of the given name and no declaration.
fn case_2_named(name: &str, url: &str) -> Topo {
    let t = topo(None);
    t.remote(name, url);
    t
}

/// The fork fixture of R12 under F21's default role names: `upstream` (the
/// canonical-role remote) → acme/widget, `origin` (the fork-role remote) →
/// peter/widget. No role override.
fn fork_fixture(decl: Option<&[u8]>) -> Topo {
    let t = topo(decl);
    t.remote("upstream", "git@github.com:acme/widget.git");
    t.remote("origin", "git@github.com:peter/widget.git");
    t
}

/// Sets one `puck-roles.<variable>` at the local level through `git config`.
fn set_role(t: &Topo, variable: &str, value: &str) {
    git_fixture(
        t.repo(),
        &[
            "config",
            "--local",
            &format!("puck-roles.{variable}"),
            value,
        ],
    );
}

/// The 2026-09-15 layout of R12's override criterion: `origin` → acme/widget
/// and `fork` → peter/widget, with `puck-roles.fork = fork` and
/// `puck-roles.canonical = origin` at the local level.
fn override_fixture(decl: Option<&[u8]>) -> Topo {
    let t = topo(decl);
    t.remote("origin", "git@github.com:acme/widget.git");
    t.remote("fork", "git@github.com:peter/widget.git");
    set_role(&t, "fork", "fork");
    set_role(&t, "canonical", "origin");
    t
}

fn assert_refusal(run: &Run, code: i32, id: &str) {
    assert_eq!(
        run.code,
        code,
        "expected exit {code}; stderr: {}",
        run.err()
    );
    assert!(
        run.line(1).starts_with(&format!("{id}:")),
        "expected first line to begin `{id}:`; stderr: {}",
        run.err()
    );
}

/// R50's closing criterion: across every topology scenario, no `://` and no
/// `@` reaches stderr.
fn assert_no_url_bytes(run: &Run) {
    let err = run.err();
    assert!(!err.contains("://"), "stderr carries `://`: {err}");
    assert!(!err.contains('@'), "stderr carries `@`: {err}");
}

fn assert_no_line_begins(run: &Run, prefixes: &[&str]) {
    for l in run.lines() {
        for p in prefixes {
            assert!(!l.starts_with(p), "unexpected `{p}` line: {l}");
        }
    }
}

/// An empty per-test directory used as the tool's `HOME` and
/// `XDG_CONFIG_HOME`, with files written into it.
fn home_with(files: &[(&str, &str)]) -> TempDir {
    let home = TempDir::new().unwrap();
    for (name, content) in files {
        std::fs::write(home.path().join(name), content).unwrap();
    }
    home
}

/// Commits `bytes` as `.puck-merge.toml` on `main` with the given raw mode,
/// built with `git mktree` so a mode `git add` would never write (`100664`)
/// can be stored. Returns the root tree id.
fn commit_decl_with_mode(repo: &Path, bytes: &[u8], mode: &str) -> String {
    let blob = {
        let mut child = StdCommand::new("git")
            .arg("-C")
            .arg(repo)
            .args(["hash-object", "-w", "--stdin"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(child.stdin.as_mut().unwrap(), bytes).unwrap();
        let out = child.wait_with_output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let head_tree = git_out(repo, &["ls-tree", "HEAD"]);
    let head_entries = if head_tree.is_empty() {
        String::new()
    } else {
        format!("{head_tree}\n")
    };
    let listing = format!("{head_entries}{mode} blob {blob}\t{DECL_FILE}\n");
    let mut child = StdCommand::new("git")
        .arg("-C")
        .arg(repo)
        .arg("mktree")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), listing.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    let tree = String::from_utf8(out.stdout).unwrap().trim().to_string();
    let commit = git_out(
        repo,
        &["commit-tree", &tree, "-p", "HEAD", "-m", "declare #1"],
    );
    git_fixture(repo, &["update-ref", "refs/heads/main", &commit]);
    git_fixture(repo, &["reset", "-q", "--hard", "main"]);
    tree
}

// ─── R11 / R50: the URL grammar and what each refusal prints ───────────

/// S-TOPO-11 (R50, R12) — each accepted URL form, as the sole remote
/// `origin`, is CASE 2 with the normalised `truth:` line.
#[test]
fn s_topo_11_every_accepted_url_form_normalises_to_the_same_truth_line() {
    for url in [
        "https://github.com/acme/widget.git",
        "https://github.com/acme/widget",
        "https://github.com/acme/widget/",
        "https://github.com/acme/widget.git/",
        "ssh://git@github.com/acme/widget.git",
        "git@github.com:acme/widget.git",
        "git@GitHub.COM:Acme/Widget.git",
    ] {
        for sub in ["land", "delete-branch"] {
            let t = case2(url);
            let run = t.run(sub);
            assert_refusal(&run, 1, "remote-case-unbuilt");
            assert_eq!(run.line(2), "truth: origin acme/widget", "{sub} / {url}");
            assert_no_url_bytes(&run);
        }
    }
}

/// S-TOPO-12 (R50) — one `.git` is removed, not all of them.
#[test]
fn s_topo_12_only_one_trailing_dot_git_is_removed() {
    let t = case2("https://github.com/acme/widget.git.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-case-unbuilt");
    assert_eq!(run.line(2), "truth: origin acme/widget.git");
}

/// S-TOPO-13 (R50 (c), R7) — userinfo in any of five forms is
/// `remote-url-userinfo`, naming `origin`, never echoing the token.
#[test]
fn s_topo_13_userinfo_urls_refuse_without_echoing_the_token() {
    for url in [
        "https://u:SECRETTOKEN@github.com/acme/widget.git",
        "https://SECRETTOKEN@github.com/acme/widget.git",
        "ssh://git:SECRETTOKEN@github.com/acme/widget.git",
        "ssh://SECRETTOKEN@github.com/acme/widget.git",
        "SECRETTOKEN@github.com:acme/widget.git",
    ] {
        let t = case2(url);
        let run = t.land();
        assert_refusal(&run, 1, "remote-url-userinfo");
        assert!(run.err().contains("origin"), "{url}: {}", run.err());
        assert!(!run.err().contains("SECRETTOKEN"), "{url}: {}", run.err());
    }
}

/// S-TOPO-14 (R50) — a token in the host position is still userinfo, and
/// neither the token nor an `@` is printed.
#[test]
fn s_topo_14_token_in_host_position_prints_neither_token_nor_at() {
    let t = case2("https://github.com@SECRETTOKEN.example/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-userinfo");
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());
    assert!(!run.err().contains('@'), "{}", run.err());
}

/// S-TOPO-15 (R50 (f)) — a host that merely starts with `github.com` is not
/// `github.com`.
#[test]
fn s_topo_15_lookalike_host_is_unsupported_remote_host() {
    let t = case2("https://github.com.evil.example/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "unsupported-remote-host");
    assert!(
        run.err().contains("github.com.evil.example"),
        "{}",
        run.err()
    );
}

/// S-TOPO-16 (R50, R7) — each of R50's thirteen refused forms is
/// `remote-url-unsupported`, naming `origin`, never echoing the token.
#[test]
fn s_topo_16_each_refused_url_form_is_remote_url_unsupported() {
    for url in [
        "http://github.com/acme/widget.git",
        "HTTPS://github.com/acme/widget.git",
        "https://github.com:443/acme/widget.git",
        "ssh://git@github.com:22/acme/widget.git",
        "ssh://github.com/acme/widget.git",
        "git@github.com:/acme/widget.git",
        "https://github.com/acme/widget/extra",
        "https://github.com//widget.git",
        "https://github.com/acme/..",
        "https://github.com/acme/widget.git?t=SECRETTOKEN",
        "https://github.com/acme/wid%67et.git",
        "/srv/git/widget.git",
        "file:///srv/git/widget.git",
    ] {
        let t = case2(url);
        let run = t.land();
        assert_refusal(&run, 1, "remote-url-unsupported");
        assert!(run.err().contains("origin"), "{url}: {}", run.err());
        assert!(!run.err().contains("SECRETTOKEN"), "{url}: {}", run.err());
    }
}

/// S-TOPO-17 (R50, R6) — a non-UTF-8 byte in a URL is a determinable answer:
/// exit 1, not 3.
#[test]
fn s_topo_17_non_utf8_url_byte_is_exit_1_not_3() {
    let t = topo(None);
    t.append_config(b"[remote \"origin\"]\n\turl = https://github.com/acme/wid\xffget.git\n");
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");
}

/// S-TOPO-18 (R50 (b)) — a second `url` value, and separately any
/// `pushurl`, are `remote-url-unsupported`.
#[test]
fn s_topo_18_second_url_value_and_pushurl_are_unsupported() {
    let t = case2("https://github.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "--add",
            "remote.origin.url",
            "https://github.com/other/widget.git",
        ],
    );
    assert_refusal(&t.land(), 1, "remote-url-unsupported");

    let t = case2("https://github.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "remote.origin.pushurl",
            "git@github.com:acme/widget.git",
        ],
    );
    assert_refusal(&t.land(), 1, "remote-url-unsupported");
}

/// S-TOPO-19 (R50 (d)) — a rewrite that applies is refused at the local and
/// global levels, for `insteadOf` and `pushInsteadOf`; a rewrite whose value
/// is not a prefix is the positive control and classifies as CASE 2.
#[test]
fn s_topo_19_applicable_rewrites_refuse_and_a_non_prefix_rewrite_does_not() {
    let url = "https://github.com/acme/widget.git";

    let t = case2(url);
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.insteadOf",
            "https://github.com/acme/",
        ],
    );
    assert_refusal(&t.land(), 1, "remote-url-unsupported");

    let t = case2(url);
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.pushInsteadOf",
            "https://github.com/acme/",
        ],
    );
    assert_refusal(&t.land(), 1, "remote-url-unsupported");

    let t = case2(url);
    let home = home_with(&[(
        ".gitconfig",
        "[url \"https://github.com/other/\"]\n\tinsteadOf = https://github.com/acme/\n",
    )]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-url-unsupported");

    // Positive control, same shape: a value that is not a prefix of the URL.
    let t = case2(url);
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://gitlab.example.com/.insteadOf",
            "https://gitlab.example.org/",
        ],
    );
    assert_refusal(&t.land(), 1, "remote-case-unbuilt");
}

/// S-TOPO-54 (R50 (d)) — the message names the key and the level it was read
/// at, gives the `--show-origin` remedy, and prints no URL byte. An empty
/// `insteadOf` is a prefix of every URL.
#[test]
fn s_topo_54_rewrite_refusal_names_the_key_and_the_level() {
    let url = "https://github.com/acme/widget.git";
    let remedy = "git config --show-origin --get-regexp insteadof";

    let t = case2(url);
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.insteadOf",
            "https://github.com/acme/",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.line(1).contains("insteadOf at the local level"),
        "{}",
        run.err()
    );
    assert!(run.line(1).contains(remedy), "{}", run.err());
    assert_no_url_bytes(&run);

    let t = case2(url);
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.pushInsteadOf",
            "https://github.com/acme/",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.line(1).contains("pushInsteadOf at the local level"),
        "{}",
        run.err()
    );
    assert!(run.line(1).contains(remedy), "{}", run.err());
    assert_no_url_bytes(&run);

    let t = case2(url);
    let home = home_with(&[(
        ".gitconfig",
        "[url \"https://github.com/other/\"]\n\tinsteadOf = https://github.com/acme/\n",
    )]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.line(1).contains("insteadOf at the global level"),
        "{}",
        run.err()
    );
    assert!(run.line(1).contains(remedy), "{}", run.err());
    assert_no_url_bytes(&run);

    // An empty value is a prefix of every URL.
    let t = case2(url);
    git_fixture(
        t.repo(),
        &["config", "url.https://github.com/other/.insteadOf", ""],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.line(1).contains("insteadOf at the local level"),
        "{}",
        run.err()
    );
}

/// R50 (d), highest-level-wins criterion — an `insteadOf` at the global level
/// and a `pushInsteadOf` at the local level both match; the message names
/// the local one only.
#[test]
fn r50_d_message_names_the_highest_level_entry_only() {
    let t = case2("https://github.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.pushInsteadOf",
            "https://github.com/acme/",
        ],
    );
    let home = home_with(&[(
        ".gitconfig",
        "[url \"https://github.com/other/\"]\n\tinsteadOf = https://github.com/acme/\n",
    )]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.err().contains("pushInsteadOf at the local level"),
        "{}",
        run.err()
    );
    assert!(!run.err().contains("at the global level"), "{}", run.err());
}

/// S-TOPO-55 (R50, §3 residual 2) — a `hasconfig:` conditional include is
/// invisible to the tool, so the run classifies CASE 2 normally. The
/// positive control asks git itself, with the same HOME and no git variable
/// set, where a push goes; if git does not honour the include the test is
/// `inconclusive:`, never a pass.
#[test]
fn s_topo_55_hasconfig_include_is_invisible_to_the_tool() {
    let t = case2("https://github.com/acme/widget.git");
    let home = home_with(&[]);
    let inc = home.path().join("inc.cfg");
    std::fs::write(
        &inc,
        "[url \"https://github.com/other/\"]\n\tpushInsteadOf = https://github.com/acme/\n",
    )
    .unwrap();
    std::fs::write(
        home.path().join(".gitconfig"),
        format!(
            "[includeIf \"hasconfig:remote.*.url:https://github.com/acme/**\"]\n\tpath = {}\n",
            inc.display()
        ),
    )
    .unwrap();

    let control = StdCommand::new("git")
        .arg("-C")
        .arg(t.repo())
        .args(["remote", "get-url", "--push", "--all", "origin"])
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&control.stdout).trim().to_string();
    assert!(
        printed == "https://github.com/other/widget.git",
        "inconclusive: git does not apply the hasconfig include here (printed {printed:?})"
    );

    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-case-unbuilt");
    assert_eq!(run.line(2), "truth: origin acme/widget");
}

// ─── R51 / R12: the closed set of shapes ───────────────────────────────

/// S-TOPO-20 (R51) — `origin` and `ssh_origin` naming one repository are
/// not accepted: the same-repository collapse was struck.
#[test]
fn s_topo_20_one_repository_over_two_transports_is_shape_unrecognised() {
    for sub in ["land", "delete-branch"] {
        let t = topo(None);
        t.remote("origin", "https://github.com/acme/widget.git");
        t.remote("ssh_origin", "git@github.com:acme/widget.git");
        let before = t.snap();
        let run = t.run(sub);
        assert_refusal(&run, 1, "remote-shape-unrecognised");
        for needle in ["origin", "ssh_origin", "acme/widget"] {
            assert!(run.err().contains(needle), "{sub}: {}", run.err());
        }
        assert_no_line_begins(&run, &["truth:"]);
        assert_no_url_bytes(&run);
        t.assert_unchanged(&before);
    }
}

/// S-TOPO-21 (R51, R50) — the names are compared normalised, and the
/// message prints the normalised form, never the configured spelling.
#[test]
fn s_topo_21_message_prints_the_normalised_form_never_the_configured_one() {
    let t = topo(None);
    t.remote("origin", "https://github.com/Acme/Widget");
    t.remote("mirror", "git@github.com:acme/widget.git/");
    let run = t.land();
    assert_refusal(&run, 1, "remote-shape-unrecognised");
    for needle in ["origin", "mirror", "acme/widget"] {
        assert!(run.err().contains(needle), "{}", run.err());
    }
    assert!(!run.err().contains("Acme/Widget"), "{}", run.err());
}

/// S-TOPO-22 (R51) — two remotes for one repository and no `origin`.
#[test]
fn s_topo_22_no_origin_is_shape_unrecognised() {
    let t = topo(None);
    t.remote("left", "https://github.com/acme/widget.git");
    t.remote("right", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-shape-unrecognised");
    for needle in ["left", "right", "acme/widget"] {
        assert!(run.err().contains(needle), "{}", run.err());
    }
}

/// S-TOPO-23 (R51, R12, R13, R54), `land` and `delete-branch` — the fork shape
/// under the default role names is `remote-fork-unbuilt`: stderr is exactly
/// four lines, line 1 names the seven pieces and marks the roles `default`
/// (never `override`), lines 2–4 are the keyed lines, and `gh` is never run.
#[test]
fn s_topo_23_fork_shape_refuses_with_exactly_four_keyed_lines() {
    for sub in ["land", "delete-branch"] {
        let t = fork_fixture(None);
        let before = t.snap();
        let run = t.run(sub);
        assert_refusal(&run, 1, "remote-fork-unbuilt");
        assert_eq!(run.lines().len(), 4, "{sub}: {}", run.err());
        for needle in [
            "upstream",
            "acme/widget",
            "origin",
            "peter/widget",
            "push",
            "PR",
            "merge-method",
            "403",
            "mirror",
            "--head",
            "gh api",
            "default",
        ] {
            assert!(
                run.line(1).contains(needle),
                "{sub}: line 1 lacks {needle:?}: {}",
                run.line(1)
            );
        }
        assert!(
            !run.line(1).contains("override"),
            "{sub}: no override is set, yet line 1 says so: {}",
            run.line(1)
        );
        assert_eq!(run.line(2), "truth: upstream acme/widget");
        assert_eq!(run.line(3), "push: origin peter/widget");
        assert_eq!(run.line(4), "declaration: none");
        assert_no_url_bytes(&run);
        t.assert_unchanged(&before);
    }
}

/// S-TOPO-23 / R51 criterion — `delete-worktree` reaches the same refusal.
#[test]
fn s_topo_23_delete_worktree_reaches_the_fork_refusal() {
    let t = fork_fixture(None);
    let run = t.run("delete-worktree");
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(2), "truth: upstream acme/widget");
    assert_eq!(run.line(3), "push: origin peter/widget");
}

/// R12 — the single-remote CASE 2 refusal is exactly four lines too, the
/// last being `declaration: none`, from both subcommands.
#[test]
fn r12_case_2_refusal_is_exactly_four_keyed_lines() {
    for sub in ["land", "delete-branch"] {
        let t = case2("https://github.com/acme/widget.git");
        let run = t.run(sub);
        assert_refusal(&run, 1, "remote-case-unbuilt");
        assert_eq!(run.lines().len(), 4, "{sub}: {}", run.err());
        for needle in [
            "origin",
            "acme/widget",
            "push",
            "PR",
            "merge-method",
            "403",
            "mirror",
        ] {
            assert!(
                run.line(1).contains(needle),
                "{sub}: line 1 lacks {needle:?}"
            );
        }
        assert_eq!(run.line(2), "truth: origin acme/widget");
        assert_eq!(run.line(3), "push: origin acme/widget");
        assert_eq!(run.line(4), "declaration: none");
        assert_no_url_bytes(&run);
    }
}

/// S-TOPO-24 (R51, R50) — the fork's URL is normalised like any other.
#[test]
fn s_topo_24_fork_url_is_normalised() {
    let t = topo(None);
    t.remote("upstream", "https://github.com/acme/widget.git");
    t.remote("origin", "git@github.com:Peter/Widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(2), "truth: upstream acme/widget");
    assert_eq!(run.line(3), "push: origin peter/widget");
}

/// S-TOPO-25 (R51, R54) — the six sets outside the closed set, no override,
/// each refused `remote-shape-unrecognised` naming every remote, and naming
/// `origin` and `upstream` as the expected role names. (R51 says the message
/// states whether each is the default or an override but pins no spelling, so
/// the spelling is not asserted; see the report's spec gaps.)
#[test]
fn s_topo_25_sets_outside_the_closed_set_are_shape_unrecognised() {
    let sets: Vec<Vec<(&str, &str)>> = vec![
        vec![
            ("upstream", "git@github.com:acme/widget.git"),
            ("origin", "git@github.com:peter/gadget.git"),
        ],
        vec![
            ("upstream", "git@github.com:acme/widget.git"),
            ("origin", "https://github.com/acme/widget.git"),
        ],
        vec![
            ("Upstream", "git@github.com:acme/widget.git"),
            ("origin", "git@github.com:peter/widget.git"),
        ],
        vec![
            ("upstream", "git@github.com:acme/widget.git"),
            ("origins", "git@github.com:peter/widget.git"),
        ],
        vec![
            ("upstream", "git@github.com:acme/widget.git"),
            ("origin", "git@github.com:peter/widget.git"),
            ("ssh_upstream", "git@github.com:acme/widget.git"),
        ],
        // The 2026-09-15 names, with no override: outside the set (F21).
        vec![
            ("origin", "git@github.com:acme/widget.git"),
            ("fork", "git@github.com:peter/widget.git"),
        ],
    ];
    for set in sets {
        let t = topo(None);
        for (n, u) in &set {
            t.remote(n, u);
        }
        let run = t.land();
        assert_refusal(&run, 1, "remote-shape-unrecognised");
        for (n, _) in &set {
            assert!(run.err().contains(n), "{set:?}: {}", run.err());
        }
        // `Upstream` differs from the role name only by case, so the lower-case
        // word can come only from the role names the message must give.
        for role_name in ["origin", "upstream"] {
            assert!(run.err().contains(role_name), "{set:?}: {}", run.err());
        }
        assert_no_url_bytes(&run);
    }
}

/// S-TOPO-26 (R51) — classification reads neither `branch.main.remote` nor
/// `remote.pushDefault`: one repository, run, add both keys, run, byte-equal.
#[test]
fn s_topo_26_tracking_and_push_default_keys_change_nothing() {
    let t = fork_fixture(None);
    let first = t.land();
    assert_refusal(&first, 1, "remote-fork-unbuilt");
    git_fixture(t.repo(), &["config", "branch.main.remote", "origin"]);
    git_fixture(t.repo(), &["config", "remote.pushDefault", "upstream"]);
    let second = t.land();
    assert_eq!(first.stderr, second.stderr);
}

/// S-TOPO-27 (R51, §3 residual 1) — the swapped roles classify as a fork
/// where `main` declares nothing: the offline limit, pinned. Also under the
/// swapping override `puck-roles.fork = upstream` and
/// `puck-roles.canonical = origin` over the default-layout remotes.
#[test]
fn s_topo_27_swapped_roles_without_a_declaration_are_the_offline_limit() {
    let t = topo(None);
    t.remote("upstream", "git@github.com:peter/widget.git");
    t.remote("origin", "git@github.com:acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(2), "truth: upstream peter/widget");
    assert_eq!(run.line(3), "push: origin acme/widget");

    let t = fork_fixture(None);
    set_role(&t, "fork", "upstream");
    set_role(&t, "canonical", "origin");
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(2), "truth: origin peter/widget");
    assert_eq!(run.line(3), "push: upstream acme/widget");
}

/// S-TOPO-28 (R50 (f), R11) — a non-GitHub second remote refuses at R50,
/// naming that remote and its host, before R51 classifies.
#[test]
fn s_topo_28_a_gitlab_backup_remote_refuses_by_name() {
    let t = topo(None);
    t.remote("origin", "git@github.com:acme/widget.git");
    t.remote("backup", "https://gitlab.example.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "unsupported-remote-host");
    assert!(run.err().contains("backup"), "{}", run.err());
    assert!(run.err().contains("gitlab.example.com"), "{}", run.err());
}

/// S-TOPO-29 (R11, R50, R8) — remotes are checked in ascending name order;
/// the first failing remote is the one reported; an orphan beside a userinfo
/// `origin` is `remote-unenumerable`; no token ever reaches stderr.
#[test]
fn s_topo_29_first_failing_remote_in_name_order_is_reported() {
    let t = topo(None);
    t.remote("alpha", "https://gitlab.example.com/acme/widget.git");
    t.remote("beta", "https://u:SECRETTOKEN@github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "unsupported-remote-host");
    assert!(run.err().contains("alpha"), "{}", run.err());
    assert!(!run.err().contains("beta"), "{}", run.err());
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());

    let t = topo(None);
    t.remote("alpha", "https://u:SECRETTOKEN@github.com/acme/widget.git");
    t.remote("beta", "https://gitlab.example.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-userinfo");
    assert!(run.err().contains("alpha"), "{}", run.err());
    assert!(!run.err().contains("beta"), "{}", run.err());
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());

    let t = topo(None);
    t.remote("origin", "https://u:SECRETTOKEN@github.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "remote.ghost.fetch",
            "+refs/heads/*:refs/remotes/ghost/*",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-unenumerable");
    assert!(run.err().contains("ghost"), "{}", run.err());
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());
}

/// S-TOPO-30 (R13, R8) — the fork refusal precedes `repo-not-primary`.
#[test]
fn s_topo_30_fork_refusal_precedes_repo_not_primary() {
    let t = fork_fixture(None);
    let run = t.run_on("land", &t.wt, |_| {});
    assert_refusal(&run, 1, "remote-fork-unbuilt");
}

/// R12 / S-TOPO-53 (last clause) — a remote name holding a space: the
/// keyed lines carry it, and a reader splitting on the last space recovers
/// both halves.
#[test]
fn r12_remote_name_with_a_space_is_carried_in_the_keyed_lines() {
    let t = topo(None);
    git_fixture(
        t.repo(),
        &[
            "config",
            "remote.a b.url",
            "https://github.com/acme/widget.git",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-case-unbuilt");
    assert_eq!(run.line(2), "truth: a b acme/widget");
    assert_eq!(run.line(3), "push: a b acme/widget");
}

/// R11 (criterion — `gh` never invoked), fork half — with a `gh` shim on
/// PATH the fork refusal exits 1, the marker is absent and `origin` is
/// unchanged. Positive control: the shim, run directly, creates the marker.
#[test]
fn r11_gh_shim_is_never_invoked_for_the_fork_shape() {
    let t = fork_fixture(None);
    let shim_dir = TempDir::new().unwrap();
    let bin_dir = shim_dir.path().join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let gh = bin_dir.join("gh");
    let marker = shim_dir.path().join("gh-marker");
    std::fs::write(
        &gh,
        format!("#!/bin/sh\ntouch \"{}\"\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&gh).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&gh, perms).unwrap();
    let new_path = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let origin_before = git_out(t.repo(), &["remote", "get-url", "origin"]);

    let run = t.run_on("land", t.repo(), |c| {
        c.env("PATH", &new_path);
    });
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert!(!marker.exists(), "gh must never be invoked for CASE 2-fork");
    assert_eq!(
        git_out(t.repo(), &["remote", "get-url", "origin"]),
        origin_before
    );

    let status = StdCommand::new(&gh).status().unwrap();
    assert!(!status.success());
    assert!(
        marker.exists(),
        "positive control: the shim must create the marker"
    );
}

/// R50 (closing criterion) over the ORIGINAL S-TOPO rows — the fixtures of
/// S-TOPO-2, -3, -5 and -10 also print no `://` and no `@`.
#[test]
fn r50_original_topology_rows_print_no_url_bytes() {
    for url in [
        "https://github.com/acme/widget.git",
        "git@github.com:acme/widget.git",
        "https://gitlab.example.com/acme/widget.git",
    ] {
        let t = case2(url);
        assert_no_url_bytes(&t.land());
    }
    let t = case2("https://github.com/acme/widget.git");
    git_fixture(t.repo(), &["config", "remote.origin.url", ""]);
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unreadable");
    assert_no_url_bytes(&run);
}

/// S-TOPO-53 (R11, R12) — remote names are rendered byte by byte: `\xff` and
/// `\xfe` stay distinct, a backslash doubles, a tab becomes `\x09`, and no
/// raw tab reaches stderr.
#[test]
fn s_topo_53_remote_names_are_rendered_injectively() {
    let t = topo(None);
    t.append_config(
        b"[remote \"\xff\"]\n\turl = https://github.com/acme/widget.git\n[remote \"\xfe\"]\n\turl = https://github.com/acme/widget.git\n",
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-shape-unrecognised");
    assert!(run.err().contains("\\xff"), "{}", run.err());
    assert!(run.err().contains("\\xfe"), "{}", run.err());

    let t = topo(None);
    t.remote("origin", "https://github.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "remote.a\\b.url",
            "https://github.com/acme/gadget.git",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-shape-unrecognised");
    assert!(run.err().contains("a\\\\b"), "{}", run.err());

    let t = topo(None);
    t.remote("origin", "https://github.com/acme/widget.git");
    t.append_config(b"[remote \"a\tc\"]\n\turl = https://github.com/acme/gadget.git\n");
    let run = t.land();
    assert_refusal(&run, 1, "remote-shape-unrecognised");
    assert!(run.err().contains("a\\x09c"), "{}", run.err());
    assert!(!run.stderr.contains(&b'\t'), "a raw tab reached stderr");
}

/// S-TOPO-8 tightened (R11, R12) — a non-UTF-8 remote name is carried into
/// the keyed lines escaped, never empty.
#[test]
fn s_topo_8_keyed_lines_carry_the_escaped_non_utf8_name() {
    let t = topo(None);
    t.append_config(b"[remote \"\xff\"]\n\turl = https://github.com/acme/widget.git\n");
    let run = t.land();
    assert_refusal(&run, 1, "remote-case-unbuilt");
    assert_eq!(run.line(2), "truth: \\xff acme/widget");
    assert_eq!(run.line(3), "push: \\xff acme/widget");
}

// ─── R53 / F17 / F18: the declaration and the canonical repository ─────

/// Like `topo`, but `setup` shapes `main` itself (a symlink, a directory, a
/// stored mode) before the work branch is cut.
fn topo_setup(setup: impl FnOnce(&Path)) -> Topo {
    let fx = new_repo();
    setup(fx.repo_path());
    let wt = branch_with_worktree(&fx, "feat", "wt");
    commit_empty(&wt, "feat: x #2");
    Topo { fx, wt }
}

fn declaring_case2(url_name: &str, url: &str) -> Topo {
    let t = topo(Some(DECL.as_bytes()));
    t.remote(url_name, url);
    t
}

fn assert_single_line_refusal(run: &Run, id: &str) {
    assert_refusal(run, 1, id);
    assert_eq!(
        run.lines().len(),
        1,
        "expected one stderr line: {}",
        run.err()
    );
    assert_no_line_begins(run, &["truth:", "push:", "declaration:"]);
    assert_no_url_bytes(run);
}

/// S-TOPO-31 (R53, R51, R7, R13) — a declaring repository with one `origin`
/// refuses `remote-fork-required` from every subcommand: exactly one stderr
/// line carrying the five facts, no keyed lines, nothing modified.
#[test]
fn s_topo_31_declaring_case_2_is_remote_fork_required() {
    for sub in ["land", "delete-branch", "delete-worktree"] {
        let t = declaring_case2("origin", "https://github.com/acme/widget.git");
        let before = t.snap();
        let run = t.run(sub);
        assert_single_line_refusal(&run, "remote-fork-required");
        for needle in [
            ".puck-merge.toml",
            "landing = \"fork\"",
            "origin",
            "acme/widget",
            "expects remotes origin and upstream",
        ] {
            assert!(
                run.err().contains(needle),
                "{sub}: lacks {needle:?}: {}",
                run.err()
            );
        }
        t.assert_unchanged(&before);
    }
}

/// S-TOPO-31 / R13 — with `--repo` a linked worktree, `land` reports
/// `remote-fork-required`, not `repo-not-primary`.
#[test]
fn s_topo_31_declaring_refusal_precedes_repo_not_primary() {
    let t = declaring_case2("origin", "https://github.com/acme/widget.git");
    let run = t.run_on("land", &t.wt, |_| {});
    assert_refusal(&run, 1, "remote-fork-required");
}

/// S-TOPO-32 (R53, R51, R54), first half — a declaring repository whose one
/// remote carries the canonical-role name `upstream` and names the declared
/// canonical repository is `remote-fork-required`, naming the remote, its
/// repository and the expected shape.
#[test]
fn s_topo_32_one_upstream_remote_naming_the_canonical_repo_is_fork_required() {
    let t = declaring_case2("upstream", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_single_line_refusal(&run, "remote-fork-required");
    for needle in [
        "upstream",
        "acme/widget",
        "expects remotes origin and upstream",
    ] {
        assert!(
            run.err().contains(needle),
            "lacks {needle:?}: {}",
            run.err()
        );
    }
}

/// S-TOPO-32 (R53 step 7, R51) — second half: the same single `upstream`
/// remote naming another repository than `canonical` is `remote-not-canonical`
/// (it carries the canonical-role name, so there is something to compare),
/// never `remote-fork-required`, naming the remote and both repositories.
#[test]
fn s_topo_32_one_upstream_remote_naming_another_repo_is_not_canonical() {
    let t = declaring_case2("upstream", "https://github.com/other/widget.git");
    let run = t.land();
    assert_single_line_refusal(&run, "remote-not-canonical");
    for needle in ["upstream", "other/widget", "acme/widget"] {
        assert!(
            run.err().contains(needle),
            "lacks {needle:?}: {}",
            run.err()
        );
    }
}

/// R51 criterion (R12, R54) — one remote named `upstream`, `main` holding no
/// declaration: `remote-case-unbuilt` (a single remote is CASE 2 whatever its
/// name), with `truth:` and `push:` both naming `upstream`.
#[test]
fn r51_one_upstream_remote_without_a_declaration_is_case_2() {
    let t = case_2_named("upstream", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-case-unbuilt");
    assert_eq!(run.line(2), "truth: upstream acme/widget");
    assert_eq!(run.line(3), "push: upstream acme/widget");
}

/// S-TOPO-33 (R53, R51, R6) — a declaring repository with no remote does not
/// land locally.
#[test]
fn s_topo_33_declaring_case_1_is_fork_required_and_main_is_unchanged() {
    let t = topo(Some(DECL.as_bytes()));
    let main_before = git_out(t.repo(), &["rev-parse", "main"]);
    let run = t.land();
    assert_single_line_refusal(&run, "remote-fork-required");
    assert!(run.err().contains(".puck-merge.toml"), "{}", run.err());
    assert!(
        run.err().contains("expects remotes origin and upstream"),
        "{}",
        run.err()
    );
    assert_eq!(git_out(t.repo(), &["rev-parse", "main"]), main_before);
}

/// S-TOPO-34 (R53, R51, R12) — the fork shape in a declaring repository: the
/// refusal is still `remote-fork-unbuilt`; lines 1–3 equal the undeclared
/// run's; line 4 says `declaration: fork`.
#[test]
fn s_topo_34_declaring_fork_shape_differs_only_in_the_declaration_line() {
    let plain = fork_fixture(None).land();
    let declared = fork_fixture(Some(DECL.as_bytes())).land();
    assert_refusal(&declared, 1, "remote-fork-unbuilt");
    assert_eq!(declared.lines().len(), 4, "{}", declared.err());
    assert_eq!(declared.lines()[..3], plain.lines()[..3]);
    assert_eq!(plain.line(4), "declaration: none");
    assert_eq!(declared.line(4), "declaration: fork");
}

/// S-TOPO-45 (R53, R12) — `canonical` is compared lowercased, so `Acme/Widget`
/// still declares.
#[test]
fn s_topo_45_mixed_case_canonical_still_declares() {
    let t = fork_fixture(Some(b"landing = \"fork\"\ncanonical = \"Acme/Widget\"\n"));
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(4), "declaration: fork");
}

/// S-TOPO-35 (R53), in turn — what does NOT declare: the file only on the
/// branch, the file only untracked in the primary, and a local
/// `puck.landing` config key. Each run's stderr is byte-identical to the same
/// repository's run before the change.
#[test]
fn s_topo_35_a_declaration_committed_only_on_the_branch_is_not_read() {
    let t = case2("https://github.com/acme/widget.git");
    let baseline = t.land();
    assert_refusal(&baseline, 1, "remote-case-unbuilt");
    commit_file(&t.wt, DECL_FILE, DECL, "declare on branch #3");
    let after = t.land();
    assert_eq!(baseline.stderr, after.stderr);
}

#[test]
fn s_topo_35_an_untracked_declaration_in_the_primary_is_not_read() {
    let t = case2("https://github.com/acme/widget.git");
    let baseline = t.land();
    assert_refusal(&baseline, 1, "remote-case-unbuilt");
    std::fs::write(t.repo().join(DECL_FILE), DECL).unwrap();
    let after = t.land();
    assert_eq!(baseline.stderr, after.stderr);
}

#[test]
fn s_topo_35_a_local_puck_landing_config_key_is_not_read() {
    let t = case2("https://github.com/acme/widget.git");
    let baseline = t.land();
    assert_refusal(&baseline, 1, "remote-case-unbuilt");
    git_fixture(t.repo(), &["config", "--local", "puck.landing", "fork"]);
    let after = t.land();
    assert_eq!(baseline.stderr, after.stderr);
}

/// S-TOPO-35, no-remote half — with no remote, a declaration only on the
/// branch does not stop the landing.
#[test]
fn s_topo_35_branch_only_declaration_with_no_remote_still_lands() {
    let t = topo(None);
    commit_file(&t.wt, DECL_FILE, DECL, "declare on branch #3");
    let run = t.land();
    assert_eq!(run.code, 0, "{}", run.err());
}

/// S-TOPO-36 (R53) — the declaration is switched off only by a commit on
/// `main`: an uncommitted delete, a staged delete and a branch that deletes
/// it all leave it declaring.
#[test]
fn s_topo_36_uncommitted_delete_in_the_primary_still_declares() {
    let t = declaring_case2("origin", "https://github.com/acme/widget.git");
    std::fs::remove_file(t.repo().join(DECL_FILE)).unwrap();
    assert_refusal(&t.land(), 1, "remote-fork-required");
}

#[test]
fn s_topo_36_staged_delete_in_the_primary_still_declares() {
    let t = declaring_case2("origin", "https://github.com/acme/widget.git");
    git_fixture(t.repo(), &["rm", "-q", DECL_FILE]);
    assert_refusal(&t.land(), 1, "remote-fork-required");
}

#[test]
fn s_topo_36_a_branch_that_deletes_the_declaration_still_declares() {
    let t = declaring_case2("origin", "https://github.com/acme/widget.git");
    git_fixture(&t.wt, &["rm", "-q", DECL_FILE]);
    git_fixture(&t.wt, &["commit", "-q", "-m", "drop declaration #3"]);
    assert_refusal(&t.land(), 1, "remote-fork-required");
}

/// R53 step (6), the twenty-two malformed contents (S-TOPO-37) — each is
/// `merge-declaration-invalid` naming the file and the `failed:` class,
/// on one stderr line, never as another identifier, never echoing a byte of
/// the blob.
#[test]
fn s_topo_37_each_malformed_declaration_names_its_failed_class() {
    let canon = "canonical = \"acme/widget\"\n";
    let with = |first: &str| -> Vec<u8> { format!("{first}\n{canon}").into_bytes() };
    let cases: Vec<(Vec<u8>, &str)> = vec![
        (b"".to_vec(), "keys"),
        (b"landing = \"fork\"\n".to_vec(), "keys"),
        (canon.as_bytes().to_vec(), "keys"),
        (
            format!("landing = \"fork\"\n{canon}mode = \"x\"\n").into_bytes(),
            "keys",
        ),
        (with("Landing = \"fork\""), "keys"),
        (
            b"landing = \"fork\"\nCanonical = \"acme/widget\"\n".to_vec(),
            "keys",
        ),
        (with("landing = \"Fork\""), "landing"),
        (with("landing = \"forks\""), "landing"),
        (with("landing = \"SECRETVALUE\""), "landing"),
        (with("landing = true"), "landing"),
        (with("landing = [\"fork\"]"), "landing"),
        (
            format!("{canon}[landing]\nfork = true\n").into_bytes(),
            "landing",
        ),
        (b"landing: fork\n".to_vec(), "toml"),
        (b"\xff".to_vec(), "utf-8"),
        (
            b"landing = \"fork\"\ncanonical = \"acme\"\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = \"acme/widget/extra\"\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = \"https://github.com/acme/widget\"\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = \"acme/..\"\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = \"acme/wid get\"\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = \"acme/widget/\"\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = [\"acme/widget\"]\n".to_vec(),
            "canonical",
        ),
        (
            b"landing = \"fork\"\ncanonical = \"SECRETVALUE\"\n".to_vec(),
            "canonical",
        ),
    ];
    assert_eq!(cases.len(), 22, "R53 names twenty-two malformed contents");
    for (content, class) in &cases {
        let t = topo(Some(content));
        t.remote("origin", "https://github.com/acme/widget.git");
        let run = t.land();
        let shown = String::from_utf8_lossy(content).into_owned();
        assert_refusal(&run, 1, "merge-declaration-invalid");
        assert_eq!(run.lines().len(), 1, "{shown:?}: {}", run.err());
        assert!(run.err().contains(DECL_FILE), "{shown:?}: {}", run.err());
        assert!(
            run.err().contains(&format!("failed: {class}")),
            "{shown:?}: expected `failed: {class}`; got: {}",
            run.err()
        );
        assert_no_line_begins(
            &run,
            &[
                "remote-case-unbuilt",
                "remote-fork-required",
                "remote-not-canonical",
            ],
        );
        assert!(
            !run.err().contains("SECRETVALUE"),
            "{shown:?}: {}",
            run.err()
        );
        assert!(
            !run.err().contains("secretvalue"),
            "{shown:?}: {}",
            run.err()
        );
    }
}

/// R53 step (6), last clause — with no remote at all, the first two malformed
/// contents refuse the same way.
#[test]
fn s_topo_37_malformed_declaration_refuses_with_no_remote_too() {
    for content in [&b""[..], &b"landing = \"fork\"\n"[..]] {
        let t = topo(Some(content));
        let run = t.land();
        assert_refusal(&run, 1, "merge-declaration-invalid");
        assert!(run.err().contains("failed: keys"), "{}", run.err());
    }
}

/// R53 step (6), order of the classes — `landing` fails before `canonical`.
#[test]
fn s_topo_37_landing_class_is_reported_before_canonical() {
    let t = topo(Some(b"landing = \"forks\"\ncanonical = \"acme\"\n"));
    t.remote("origin", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "merge-declaration-invalid");
    assert!(run.err().contains("failed: landing"), "{}", run.err());
    assert!(!run.err().contains("failed: canonical"), "{}", run.err());
}

/// S-TOPO-38 (R53 step 4) — a symlink to a valid declaration is not a
/// regular file.
#[test]
fn s_topo_38_symlink_declaration_is_failed_mode() {
    let t = topo_setup(|repo| {
        std::fs::write(repo.join("real.toml"), DECL).unwrap();
        std::os::unix::fs::symlink("real.toml", repo.join(DECL_FILE)).unwrap();
        git_fixture(repo, &["add", "real.toml", DECL_FILE]);
        git_fixture(repo, &["commit", "-q", "-m", "declare via symlink #1"]);
    });
    t.remote("origin", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "merge-declaration-invalid");
    assert!(run.err().contains("failed: mode"), "{}", run.err());
    assert!(run.err().contains("regular file"), "{}", run.err());
}

/// S-TOPO-38 (R53 step 4) — a directory of that name is not a regular file.
#[test]
fn s_topo_38_directory_declaration_is_failed_mode() {
    let t = topo_setup(|repo| {
        std::fs::create_dir_all(repo.join(DECL_FILE)).unwrap();
        std::fs::write(repo.join(DECL_FILE).join("inner.toml"), DECL).unwrap();
        git_fixture(repo, &["add", DECL_FILE]);
        git_fixture(repo, &["commit", "-q", "-m", "declare via directory #1"]);
    });
    t.remote("origin", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "merge-declaration-invalid");
    assert!(run.err().contains("failed: mode"), "{}", run.err());
    assert!(run.err().contains("regular file"), "{}", run.err());
}

/// S-TOPO-39 (R53) — nine accepted spellings of the two-key declaration all
/// read as declaring.
#[test]
fn s_topo_39_every_accepted_spelling_of_the_declaration_declares() {
    let forms: Vec<Vec<u8>> = vec![
        b"landing = \"fork\"\ncanonical = \"acme/widget\"".to_vec(),
        b"landing=\"fork\"\ncanonical=\"acme/widget\"\n".to_vec(),
        b"landing = 'fork'\ncanonical = 'acme/widget'\n".to_vec(),
        b"\"landing\" = \"fork\"\n\"canonical\" = \"acme/widget\"\n".to_vec(),
        b"landing = \"fork\" # declared\ncanonical = \"acme/widget\" # declared\n".to_vec(),
        b"landing = \"fork\"\r\ncanonical = \"acme/widget\"\r\n".to_vec(),
        b"canonical = \"acme/widget\"\nlanding = \"fork\"\n".to_vec(),
        b"landing = \"fork\"\ncanonical = \"Acme/Widget\"\n".to_vec(),
    ];
    for content in &forms {
        let t = topo(Some(content));
        t.remote("origin", "https://github.com/acme/widget.git");
        let run = t.land();
        assert_refusal(&run, 1, "remote-fork-required");
    }
    // The ninth form: the two-key declaration committed with mode 100755.
    let t = topo_setup(|repo| {
        std::fs::write(repo.join(DECL_FILE), DECL).unwrap();
        git_fixture(repo, &["add", DECL_FILE]);
        git_fixture(repo, &["update-index", "--chmod=+x", DECL_FILE]);
        git_fixture(repo, &["commit", "-q", "-m", "declare executable #1"]);
    });
    t.remote("origin", "https://github.com/acme/widget.git");
    assert_refusal(&t.land(), 1, "remote-fork-required");
}

/// Restores a path's mode on drop so the tempdir can be removed even when an
/// assertion panics.
struct DeclModeGuard(PathBuf);

impl Drop for DeclModeGuard {
    fn drop(&mut self) {
        std::fs::set_permissions(&self.0, std::os::unix::fs::PermissionsExt::from_mode(0o644))
            .unwrap_or_default();
    }
}

/// S-TOPO-40 (R53 step 5, R6) — an unreadable declaration blob is exit 3,
/// naming the file, never read as "no declaration".
#[test]
fn s_topo_40_unreadable_declaration_blob_is_exit_3() {
    let t = declaring_case2("origin", "https://github.com/acme/widget.git");
    let oid = git_out(t.repo(), &["rev-parse", &format!("main:{DECL_FILE}")]);
    let (oid_dir, oid_rest) = oid.split_at(2);
    let loose = t.repo().join(".git/objects").join(oid_dir).join(oid_rest);
    assert!(
        loose.is_file(),
        "inconclusive: the declaration blob is not a loose object"
    );
    let main_before = git_out(t.repo(), &["rev-parse", "main"]);
    std::fs::set_permissions(&loose, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    let _guard = DeclModeGuard(loose.clone());
    let run = t.land();
    assert_refusal(&run, 3, "operational-failure");
    assert!(run.err().contains(DECL_FILE), "{}", run.err());
    drop(_guard);
    assert_eq!(git_out(t.repo(), &["rev-parse", "main"]), main_before);
}

/// S-TOPO-41 (R53, R11, R8) — the declaration changes neither the
/// shape-unrecognised nor the unsupported-host refusal.
#[test]
fn s_topo_41_declaration_does_not_change_earlier_refusals() {
    let t = topo(Some(DECL.as_bytes()));
    t.remote("origin", "https://github.com/acme/widget.git");
    t.remote("ssh_origin", "git@github.com:acme/widget.git");
    assert_refusal(&t.land(), 1, "remote-shape-unrecognised");

    let t = topo(Some(DECL.as_bytes()));
    t.remote("origin", "https://gitlab.example.com/acme/widget.git");
    assert_refusal(&t.land(), 1, "unsupported-remote-host");
}

/// Builds a repository whose only branch is `trunk`, with `remotes`, and runs
/// `land` against it.
fn trunk_only_land(remotes: &[(&str, &str)]) -> Run {
    let repo = TempDir::new().unwrap();
    git_fixture(repo.path(), &["init", "-q", "-b", "trunk"]);
    git_fixture(repo.path(), &["config", "user.name", "t"]);
    git_fixture(repo.path(), &["config", "user.email", "t@example.invalid"]);
    commit_empty(repo.path(), "init #1");
    for (n, u) in remotes {
        git_fixture(repo.path(), &["remote", "add", n, u]);
    }
    let mut cmd = puck();
    cmd.args([
        "merge",
        "land",
        "--repo",
        repo.path().to_str().unwrap(),
        "--branch",
        "trunk",
        "--as-is",
    ]);
    exec(cmd)
}

/// S-TOPO-42 (R53 step 1, R14, R12) — no `main` in a CASE 2 repository is
/// `trunk-missing`, never `remote-case-unbuilt`, and stderr is exactly two
/// lines, the second naming the truth remote.
#[test]
fn s_topo_42_trunk_missing_in_case_2_carries_the_truth_line() {
    let run = trunk_only_land(&[("origin", "https://github.com/acme/widget.git")]);
    assert_refusal(&run, 1, "trunk-missing");
    assert_eq!(run.lines().len(), 2, "{}", run.err());
    assert_eq!(run.line(2), "truth: origin acme/widget");
    assert_no_line_begins(&run, &["remote-case-unbuilt"]);
    assert_no_url_bytes(&run);
}

/// R53 step 1 — the `truth:` line takes the remote's own name, and with no
/// remote stderr is the one line.
#[test]
fn s_topo_42_truth_line_uses_the_remotes_name_and_case_1_has_none() {
    let run = trunk_only_land(&[("upstream", "https://github.com/acme/widget.git")]);
    assert_refusal(&run, 1, "trunk-missing");
    assert_eq!(run.line(2), "truth: upstream acme/widget");

    let run = trunk_only_land(&[]);
    assert_refusal(&run, 1, "trunk-missing");
    assert_eq!(run.lines().len(), 1, "{}", run.err());
}

/// S-TOPO-48 (R53 step 1, R14, R12) — no `main` in a CASE 2-fork repository
/// is `trunk-missing`, never `remote-fork-unbuilt`: two lines, the second the
/// truth line, no `push:` and no `declaration:`.
#[test]
fn s_topo_48_trunk_missing_in_the_fork_shape_carries_only_the_truth_line() {
    let run = trunk_only_land(&[
        ("upstream", "git@github.com:acme/widget.git"),
        ("origin", "git@github.com:peter/widget.git"),
    ]);
    assert_refusal(&run, 1, "trunk-missing");
    assert_eq!(run.lines().len(), 2, "{}", run.err());
    assert_eq!(run.line(2), "truth: upstream acme/widget");
    assert_no_line_begins(&run, &["push:", "declaration:", "remote-fork-unbuilt"]);
}

/// S-TOPO-43 (R53 step 7, F18, F21) — swapped roles in a declaring repository
/// refuse offline as `remote-not-canonical`: the canonical-role remote
/// (`upstream`, the default) names `peter/widget`, not the declared
/// `acme/widget`. (R53 says the line states whether the role name is the
/// default or an override but pins no spelling outside R12, so the spelling
/// is not asserted here; see the report's spec gaps.)
#[test]
fn s_topo_43_swapped_roles_in_a_declaring_repository_are_not_canonical() {
    for sub in ["land", "delete-branch"] {
        let t = topo(Some(DECL.as_bytes()));
        t.remote("upstream", "git@github.com:peter/widget.git");
        t.remote("origin", "git@github.com:acme/widget.git");
        let before = t.snap();
        let run = t.run(sub);
        assert_single_line_refusal(&run, "remote-not-canonical");
        for needle in [
            ".puck-merge.toml",
            "canonical",
            "upstream",
            "peter/widget",
            "acme/widget",
        ] {
            assert!(
                run.err().contains(needle),
                "{sub}: lacks {needle:?}: {}",
                run.err()
            );
        }
        t.assert_unchanged(&before);
    }
}

/// S-TOPO-44 (R53 step 7) — a canonical-role remote naming a third repository.
#[test]
fn s_topo_44_upstream_naming_another_repository_is_not_canonical() {
    let t = topo(Some(DECL.as_bytes()));
    t.remote("upstream", "git@github.com:other/widget.git");
    t.remote("origin", "git@github.com:peter/widget.git");
    let run = t.land();
    assert_single_line_refusal(&run, "remote-not-canonical");
    assert!(run.err().contains("other/widget"), "{}", run.err());
    assert!(run.err().contains("acme/widget"), "{}", run.err());
}

/// S-TOPO-46 (R53 steps 7 and 8, R8) — a single `origin` naming the wrong
/// repository holds no canonical role (the canonical-role name is
/// `upstream`), so there is nothing to compare: `remote-fork-required`, never
/// `remote-not-canonical`.
#[test]
fn s_topo_46_single_wrong_origin_is_fork_required_not_not_canonical() {
    let t = declaring_case2("origin", "https://github.com/other/widget.git");
    assert_single_line_refusal(&t.land(), "remote-fork-required");
}

/// S-TOPO-47 (R53 step 4) — a blob stored under raw mode `100664` is not a
/// regular file by the tool's reading, even though libgit2 would normalise
/// it. Precondition asserted: the tree object really stores `100664`.
#[test]
fn s_topo_47_raw_mode_100664_is_failed_mode() {
    let mut tree_id = String::new();
    let t = topo_setup(|repo| {
        tree_id = commit_decl_with_mode(repo, DECL.as_bytes(), "100664");
    });
    let raw = StdCommand::new("git")
        .arg("-C")
        .arg(t.repo())
        .args(["cat-file", "tree", &tree_id])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(
        raw.stdout.starts_with(b"100664 "),
        "inconclusive: the tree does not store mode 100664"
    );
    t.remote("origin", "https://github.com/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "merge-declaration-invalid");
    assert!(run.err().contains("failed: mode"), "{}", run.err());
}

// ─── R11: the environment refusal ──────────────────────────────────────

const R11_VARS: [(&str, &str); 7] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_SYSTEM", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_COUNT", "1"),
    ("GIT_CONFIG_PARAMETERS", "'core.x'='y'"),
    ("GIT_DIR", "/dev/null"),
    ("GIT_COMMON_DIR", "/dev/null"),
];

/// S-TOPO-49 (R11, R6, R7) — each of the seven variables, set alone, makes
/// `land` refuse `git-env-unsupported`, naming that variable (and no other),
/// carrying `unset for the whole procedure`, and printing no value.
#[test]
fn s_topo_49_each_of_the_seven_variables_is_refused_by_name() {
    for (var, value) in R11_VARS {
        let t = topo(None);
        let main_before = git_out(t.repo(), &["rev-parse", "main"]);
        let run = t.run_on("land", t.repo(), |c| {
            c.env(var, value);
        });
        assert_refusal(&run, 1, "git-env-unsupported");
        let err = run.err();
        assert!(err.contains(var), "{var}: {err}");
        assert!(
            err.contains("unset for the whole procedure"),
            "{var}: {err}"
        );
        for (other, _) in R11_VARS {
            if other != var {
                assert!(!err.contains(other), "{var} run also names {other}: {err}");
            }
        }
        if value.len() > 1 {
            assert!(!err.contains(value), "{var}: a value was printed: {err}");
        }
        assert_eq!(git_out(t.repo(), &["rev-parse", "main"]), main_before);
    }
}

/// S-TOPO-49 (R11) — with `GIT_CONFIG_GLOBAL` set, `delete-branch` on a landed
/// branch and `delete-worktree` on a detached worktree refuse too, and
/// neither the branch nor the worktree is touched.
#[test]
fn s_topo_49_env_refusal_reaches_delete_branch_and_delete_worktree() {
    let fx = new_repo();
    git_fixture(fx.repo_path(), &["branch", "landed"]);
    let mut cmd = puck();
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null").args([
        "merge",
        "delete-branch",
        "--repo",
        fx.repo_path().to_str().unwrap(),
        "--branch",
        "landed",
    ]);
    let run = exec(cmd);
    assert_refusal(&run, 1, "git-env-unsupported");
    assert!(git_out(fx.repo_path(), &["branch", "--list", "landed"]).contains("landed"));

    let wt = fx.wt("detached");
    git_fixture(
        fx.repo_path(),
        &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()],
    );
    let mut cmd = puck();
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null").args([
        "merge",
        "delete-worktree",
        "--repo",
        fx.repo_path().to_str().unwrap(),
        "--worktree",
        wt.to_str().unwrap(),
    ]);
    let run = exec(cmd);
    assert_refusal(&run, 1, "git-env-unsupported");
    assert!(wt.is_dir(), "the worktree must still exist");
}

/// S-TOPO-50 (R11) — presence, not value: an empty `GIT_DIR` and
/// `GIT_CONFIG_NOSYSTEM=0` both refuse.
#[test]
fn s_topo_50_presence_not_value_decides() {
    for (var, value) in [("GIT_DIR", ""), ("GIT_CONFIG_NOSYSTEM", "0")] {
        let t = topo(None);
        let run = t.run_on("land", t.repo(), |c| {
            c.env(var, value);
        });
        assert_refusal(&run, 1, "git-env-unsupported");
        assert!(run.err().contains(var), "{var}: {}", run.err());
    }
}

/// S-TOPO-50 (R11, R8) — when several are present, `GIT_CONFIG_SYSTEM` is
/// named before `GIT_DIR`.
#[test]
fn s_topo_50_variables_are_named_in_the_specs_order() {
    let t = topo(None);
    let run = t.run_on("land", t.repo(), |c| {
        c.env("GIT_DIR", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
    });
    assert_refusal(&run, 1, "git-env-unsupported");
    let err = run.err();
    let system = err
        .find("GIT_CONFIG_SYSTEM")
        .expect("names GIT_CONFIG_SYSTEM");
    let dir = err.find("GIT_DIR").expect("names GIT_DIR");
    assert!(system < dir, "GIT_CONFIG_SYSTEM must come first: {err}");
}

/// S-TOPO-50 (R11) — a credential carried in `GIT_CONFIG_PARAMETERS` is never
/// echoed, and no `://` reaches stderr.
#[test]
fn s_topo_50_parameters_credential_is_not_echoed() {
    let t = topo(None);
    let run = t.run_on("land", t.repo(), |c| {
        c.env(
            "GIT_CONFIG_PARAMETERS",
            "'url.https://u:SECRETTOKEN@github.com/.insteadof'='https://github.com/'",
        );
    });
    assert_refusal(&run, 1, "git-env-unsupported");
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());
    assert!(!run.err().contains("://"), "{}", run.err());
}

/// S-TOPO-50 (R11, R8) — the environment is checked before any remote is
/// read, so a userinfo `origin` does not change the identifier.
#[test]
fn s_topo_50_env_refusal_precedes_the_userinfo_refusal() {
    let t = case2("https://u:SECRETTOKEN@github.com/acme/widget.git");
    let run = t.run_on("land", t.repo(), |c| {
        c.env("GIT_CONFIG_GLOBAL", "/dev/null");
    });
    assert_refusal(&run, 1, "git-env-unsupported");
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());
}

/// S-TOPO-51 (R11) — the list of seven is closed: `GIT_CONFIG_KEY_0` with
/// `GIT_CONFIG_VALUE_0`, and `GIT_CONFIG` alone, do not refuse.
#[test]
fn s_topo_51_variables_outside_the_seven_do_not_refuse() {
    let t = topo(None);
    let run = t.run_on("land", t.repo(), |c| {
        c.env("GIT_CONFIG_KEY_0", "core.x")
            .env("GIT_CONFIG_VALUE_0", "y");
    });
    assert_eq!(run.code, 0, "{}", run.err());

    let t = topo(None);
    let run = t.run_on("land", t.repo(), |c| {
        c.env("GIT_CONFIG", "/dev/null");
    });
    assert_eq!(run.code, 0, "{}", run.err());
}

/// S-TOPO-52 (R13, R11, R8) — the environment refusal precedes
/// `repo-not-primary`.
#[test]
fn s_topo_52_env_refusal_precedes_repo_not_primary() {
    let t = topo(None);
    let run = t.run_on("land", &t.wt, |c| {
        c.env("GIT_CONFIG_GLOBAL", "/dev/null");
    });
    assert_refusal(&run, 1, "git-env-unsupported");
}

/// S-TOPO-52 (R11) — a `--repo` that cannot be opened is still exit 2
/// `not-a-repository`, whatever the environment.
#[test]
fn s_topo_52_unopenable_repo_is_not_a_repository_whatever_the_environment() {
    let nowhere = TempDir::new().unwrap();
    let mut cmd = puck();
    cmd.env("GIT_DIR", "/dev/null").args([
        "merge",
        "land",
        "--repo",
        nowhere.path().to_str().unwrap(),
        "--branch",
        "feat",
        "--as-is",
    ]);
    let run = exec(cmd);
    assert_refusal(&run, 2, "not-a-repository");
}

// ─── R54 / F21: the role names are configuration ───────────────────────

const R54_REMEDY_UNSET: &str = "git config --local --unset-all";
const R54_REMEDY_FIND: &str = "git config --show-origin --get-regexp '^puck-roles\\.'";

/// R54's refusal shape: exit 1, `remote-roles-invalid`, exactly one stderr
/// line, `failed: <class>`, and both remedies the spec gives.
fn assert_roles_invalid(run: &Run, class: &str) {
    assert_single_line_refusal(run, "remote-roles-invalid");
    assert!(
        run.line(1).contains(&format!("failed: {class}")),
        "expected `failed: {class}`; stderr: {}",
        run.err()
    );
    assert!(run.err().contains(R54_REMEDY_FIND), "{}", run.err());
    // Lead's ruling: a local `--unset-all` cannot clear a global entry, so
    // class (a) `level` names `--show-origin` only; (b) to (f) name both.
    if class == "level" {
        assert!(
            !run.err().contains("--unset-all"),
            "level must not offer --unset-all: {}",
            run.err()
        );
    } else {
        assert!(run.err().contains(R54_REMEDY_UNSET), "{}", run.err());
    }
}

/// S-TOPO-56 (R54, R51, R12) — `origin` → acme/widget and `fork` →
/// peter/widget with `puck-roles.fork = fork` and `puck-roles.canonical =
/// origin` at the local level, `main` holding no declaration: from `land` and
/// `delete-branch`, `remote-fork-unbuilt`, four lines, line 1 marking the
/// roles `override`, `truth: origin acme/widget`, `push: fork peter/widget`.
#[test]
fn s_topo_56_an_override_assigns_the_roles_and_line_1_says_override() {
    for sub in ["land", "delete-branch"] {
        let t = override_fixture(None);
        let before = t.snap();
        let run = t.run(sub);
        assert_refusal(&run, 1, "remote-fork-unbuilt");
        assert_eq!(run.lines().len(), 4, "{sub}: {}", run.err());
        assert!(run.line(1).contains("override"), "{sub}: {}", run.line(1));
        assert_eq!(run.line(2), "truth: origin acme/widget");
        assert_eq!(run.line(3), "push: fork peter/widget");
        assert_eq!(run.line(4), "declaration: none");
        assert_no_url_bytes(&run);
        t.assert_unchanged(&before);
    }
}

/// R12 (last fork criterion) — the same two remotes with no override are the
/// 2026-09-15 names, outside the closed set.
#[test]
fn s_topo_56_the_same_remotes_without_the_override_are_shape_unrecognised() {
    let t = topo(None);
    t.remote("origin", "git@github.com:acme/widget.git");
    t.remote("fork", "git@github.com:peter/widget.git");
    assert_refusal(&t.land(), 1, "remote-shape-unrecognised");
}

/// R12 (R54) — line 1 marks EACH role `default` or `override`: with only the
/// fork role overridden (`puck-roles.fork = fork`, the canonical role left at
/// `upstream`), the line carries both words.
#[test]
fn r12_one_overridden_role_and_one_default_role_both_appear_in_line_1() {
    let t = topo(None);
    t.remote("upstream", "git@github.com:acme/widget.git");
    t.remote("fork", "git@github.com:peter/widget.git");
    set_role(&t, "fork", "fork");
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert!(run.line(1).contains("default"), "{}", run.line(1));
    assert!(run.line(1).contains("override"), "{}", run.line(1));
    assert_eq!(run.line(2), "truth: upstream acme/widget");
    assert_eq!(run.line(3), "push: fork peter/widget");
}

/// Applies the bad override named by `label` to the default-layout fork
/// fixture. The labels are S-TOPO-57's nine cases in the spec's order,
/// except `level`, which needs a global file and is driven separately.
fn apply_bad_override(t: &Topo, label: &str) {
    match label {
        "forks" => set_role(t, "forks", "origin"),
        "subsection" => set_role(t, "x.fork", "origin"),
        "values" => {
            for _ in 0..2 {
                git_fixture(
                    t.repo(),
                    &["config", "--local", "--add", "puck-roles.fork", "origin"],
                );
            }
        }
        "dash" => t.append_config(b"[puck-roles]\n\tfork = -x\n"),
        "space" => set_role(t, "fork", "a b"),
        "bare" => t.append_config(b"[puck-roles]\n\tfork\n"),
        "roles" => set_role(t, "fork", "upstream"),
        "missing" => set_role(t, "canonical", "mirror"),
        other => assert!(other.is_empty(), "unknown override label {other}"),
    }
}

/// S-TOPO-57 (R54, R7) — over S-TOPO-23's remotes, each bad override is
/// exit 1 `remote-roles-invalid`, one stderr line, the class the spec gives,
/// the value `-x` never printed, `mirror` printed for `missing`, nothing
/// modified.
#[test]
fn s_topo_57_each_bad_override_names_its_failed_class() {
    for (label, class) in [
        ("forks", "keys"),
        ("subsection", "keys"),
        ("values", "values"),
        ("dash", "name"),
        ("space", "name"),
        ("bare", "name"),
        ("roles", "roles"),
        ("missing", "missing"),
    ] {
        let t = fork_fixture(None);
        apply_bad_override(&t, label);
        let before = t.snap();
        let run = t.land();
        assert_roles_invalid(&run, class);
        if label == "dash" {
            assert!(!run.err().contains("-x"), "{label}: {}", run.err());
        }
        if label == "missing" {
            assert!(run.err().contains("mirror"), "{label}: {}", run.err());
        }
        if label == "forks" {
            assert!(run.err().contains("forks"), "{label}: {}", run.err());
        }
        t.assert_unchanged(&before);
    }
}

/// S-TOPO-57, first case — `puck-roles.fork` in a global `.gitconfig` under a
/// temporary `HOME` passed to the tool's process: `failed: level`, the line
/// naming `puck-roles.fork` and `global`.
#[test]
fn s_topo_57_an_entry_at_the_global_level_is_failed_level() {
    let t = fork_fixture(None);
    let home = home_with(&[(".gitconfig", "[puck-roles]\n\tfork = origin\n")]);
    let before = t.snap();
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_roles_invalid(&run, "level");
    assert!(run.err().contains("puck-roles.fork"), "{}", run.err());
    assert!(run.err().contains("global"), "{}", run.err());
    t.assert_unchanged(&before);
}

/// R54 — the classes are checked in the stated order, `level`, `keys`,
/// `values`, `name`, `roles`, `missing`, and the first that holds is the one
/// reported.
#[test]
fn r54_the_first_failing_class_in_the_stated_order_is_reported() {
    // level before keys
    let t = fork_fixture(None);
    set_role(&t, "forks", "origin");
    let home = home_with(&[(".gitconfig", "[puck-roles]\n\tfork = origin\n")]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_roles_invalid(&run, "level");

    // keys before values
    let t = fork_fixture(None);
    t.append_config(b"[puck-roles]\n\tforks = x\n\tfork = origin\n\tfork = origin\n");
    assert_roles_invalid(&t.land(), "keys");

    // values before name
    let t = fork_fixture(None);
    t.append_config(b"[puck-roles]\n\tfork = origin\n\tfork = -x\n");
    assert_roles_invalid(&t.land(), "values");

    // name before roles
    let t = fork_fixture(None);
    t.append_config(b"[puck-roles]\n\tfork = -x\n\tcanonical = -x\n");
    assert_roles_invalid(&t.land(), "name");

    // roles before missing
    let t = fork_fixture(None);
    t.append_config(b"[puck-roles]\n\tfork = ghost\n\tcanonical = ghost\n");
    assert_roles_invalid(&t.land(), "roles");
}

/// S-TOPO-58 (R53 step 7, R54, R51) — over the correct default-layout remotes
/// with a declaration (`canonical = "acme/widget"`), the swapping override
/// `puck-roles.fork = upstream`, `puck-roles.canonical = origin` makes the
/// canonical-role remote `origin`, which names `peter/widget`: from `land` and
/// `delete-branch`, `remote-not-canonical` on one line naming `origin`,
/// `peter/widget`, `acme/widget` and `override`, with no `push:` line. The
/// same override with no declaration is `remote-fork-unbuilt` with `truth:
/// origin peter/widget` and `push: upstream acme/widget`, the residual R52's
/// identity check covers.
#[test]
fn s_topo_58_a_swapping_override_in_a_declaring_repository_is_not_canonical() {
    for sub in ["land", "delete-branch"] {
        let t = fork_fixture(Some(DECL.as_bytes()));
        set_role(&t, "fork", "upstream");
        set_role(&t, "canonical", "origin");
        let before = t.snap();
        let run = t.run(sub);
        assert_single_line_refusal(&run, "remote-not-canonical");
        for needle in ["origin", "peter/widget", "acme/widget", "override"] {
            assert!(
                run.err().contains(needle),
                "{sub}: lacks {needle:?}: {}",
                run.err()
            );
        }
        t.assert_unchanged(&before);
    }

    let t = fork_fixture(None);
    set_role(&t, "fork", "upstream");
    set_role(&t, "canonical", "origin");
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(2), "truth: origin peter/widget");
    assert_eq!(run.line(3), "push: upstream acme/widget");
}

/// S-TOPO-59 (R54 (e), (f)) — one remote `origin` → acme/widget: with no
/// override, `remote-case-unbuilt` (a default is never checked by (f)); with
/// `puck-roles.canonical = upstream`, `remote-roles-invalid` `failed:
/// missing`; with `puck-roles.canonical = origin`, `failed: roles`
/// ((e) applies in a one-remote clone), nothing modified.
#[test]
fn s_topo_59_a_one_remote_clone_is_refused_only_for_an_override_that_cannot_apply() {
    let t = case2("https://github.com/acme/widget.git");
    assert_refusal(&t.land(), 1, "remote-case-unbuilt");

    let t = case2("https://github.com/acme/widget.git");
    set_role(&t, "canonical", "upstream");
    let before = t.snap();
    let run = t.land();
    assert_roles_invalid(&run, "missing");
    assert!(run.err().contains("upstream"), "{}", run.err());
    t.assert_unchanged(&before);

    let t = case2("https://github.com/acme/widget.git");
    set_role(&t, "canonical", "origin");
    let before = t.snap();
    let run = t.land();
    assert_roles_invalid(&run, "roles");
    t.assert_unchanged(&before);
}

/// S-TOPO-59, second half — the section name is matched case-insensitively:
/// `PUCK-ROLES.fork = origin` with `puck-roles.canonical = upstream`, equal to
/// the defaults, over S-TOPO-23's remotes, classifies as that fixture does.
#[test]
fn s_topo_59_the_section_name_is_matched_case_insensitively() {
    let t = fork_fixture(None);
    git_fixture(
        t.repo(),
        &["config", "--local", "PUCK-ROLES.fork", "origin"],
    );
    set_role(&t, "canonical", "upstream");
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert_eq!(run.line(2), "truth: upstream acme/widget");
    assert_eq!(run.line(3), "push: origin peter/widget");
}

/// S-TOPO-60 (R54, R50, R51, R8) — `origin` and `ssh_origin` both naming
/// acme/widget, with `puck-roles.forks = origin`: `remote-roles-invalid`,
/// never `remote-shape-unrecognised`. With `origin` carrying `SECRETTOKEN`
/// userinfo as well: `remote-url-userinfo`, R50 first, no token on stderr.
#[test]
fn s_topo_60_role_errors_precede_classification_and_follow_url_errors() {
    let t = topo(None);
    t.remote("origin", "https://github.com/acme/widget.git");
    t.remote("ssh_origin", "git@github.com:acme/widget.git");
    set_role(&t, "forks", "origin");
    assert_roles_invalid(&t.land(), "keys");

    let t = topo(None);
    t.remote("origin", "https://SECRETTOKEN@github.com/acme/widget.git");
    t.remote("ssh_origin", "git@github.com:acme/widget.git");
    set_role(&t, "forks", "origin");
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-userinfo");
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());
}

/// R11 (order: environment, R50, R54, R51, R53) — the environment refusal
/// precedes the role check.
#[test]
fn r11_the_environment_refusal_precedes_the_role_check() {
    let t = fork_fixture(None);
    set_role(&t, "forks", "origin");
    let run = t.run_on("land", t.repo(), |c| {
        c.env("GIT_CONFIG_GLOBAL", "/dev/null");
    });
    assert_refusal(&run, 1, "git-env-unsupported");
}

/// R11 (order) — the role check precedes the declaration read: a malformed
/// declaration (an empty file) beside a bad override reports the override.
#[test]
fn r11_the_role_check_precedes_the_declaration_read() {
    let t = topo(Some(b""));
    t.remote("origin", "https://github.com/acme/widget.git");
    set_role(&t, "forks", "origin");
    assert_roles_invalid(&t.land(), "keys");
}

/// R54 — it runs in every shape: a clone with no remote and a misspelt
/// variable is refused, `main` unchanged; and every subcommand, and `land`
/// with `--repo` a linked worktree (R13), reaches it.
#[test]
fn r54_runs_in_every_shape_and_from_every_subcommand() {
    let t = topo(None);
    set_role(&t, "forks", "origin");
    let main_before = git_out(t.repo(), &["rev-parse", "main"]);
    assert_roles_invalid(&t.land(), "keys");
    assert_eq!(git_out(t.repo(), &["rev-parse", "main"]), main_before);

    let t = fork_fixture(None);
    set_role(&t, "forks", "origin");
    for sub in ["land", "delete-branch", "delete-worktree"] {
        assert_roles_invalid(&t.run(sub), "keys");
    }
    let run = t.run_on("land", &t.wt, |_| {});
    assert_roles_invalid(&run, "keys");
}

/// R54 — a `puck-roles` subsection name holding the byte 0x1b is rendered
/// escaped: `failed: keys`, stderr holds the four characters `\x1b` and no
/// 0x1b byte.
#[test]
fn r54_a_subsection_name_is_rendered_byte_by_byte() {
    let t = fork_fixture(None);
    t.append_config(b"[puck-roles \"a\x1bb\"]\n\tfork = origin\n");
    let run = t.land();
    assert_roles_invalid(&run, "keys");
    assert!(run.err().contains("\\x1b"), "{}", run.err());
    assert!(!run.stderr.contains(&0x1b), "a raw ESC reached stderr");
}

// ─── R52 criterion, tool half: no operator names ───────────────────────

/// Every file under `dir`, recursively, whose bytes (lower-cased) hold one of
/// `needles`. Returns the paths that hit, and the number of files read.
fn files_naming(dir: &Path, needles: &[&str]) -> (Vec<PathBuf>, usize) {
    let mut hits = Vec::new();
    let mut read = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        if next.is_dir() {
            for entry in std::fs::read_dir(&next).unwrap() {
                stack.push(entry.unwrap().path());
            }
        } else {
            let text = String::from_utf8_lossy(&std::fs::read(&next).unwrap()).to_lowercase();
            read += 1;
            if needles.iter().any(|n| text.contains(*n)) {
                hits.push(next);
            }
        }
    }
    (hits, read)
}

/// R52 criterion (F17) — the tool half names no operator: neither
/// `cmd/puck/merge.rs` nor any file under `libs/merge-core/` matches
/// `prmanahan` or `mnemra`, case-insensitively. The scan is shown to hit on a
/// seeded file (positive control) and to have read the crate's files.
/// (The same criterion's `SKILL.md` and `case-2-github.md` half waits with
/// the skill-text tests.)
#[test]
fn r52_tool_half_names_no_operator() {
    let needles = ["prmanahan", "mnemra"];

    let control = TempDir::new().unwrap();
    std::fs::write(control.path().join("seed.rs"), "// MnEmRa\n").unwrap();
    std::fs::write(control.path().join("clean.rs"), "// acme\n").unwrap();
    let (seeded, read) = files_naming(control.path(), &needles);
    assert_eq!(read, 2);
    assert_eq!(seeded, vec![control.path().join("seed.rs")]);

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (crate_hits, crate_files) = files_naming(&root.join("../../libs/merge-core"), &needles);
    assert!(crate_files >= 10, "scan read only {crate_files} files");
    assert!(
        crate_hits.is_empty(),
        "libs/merge-core names an operator in: {crate_hits:?}"
    );

    let merge_rs = root.join("merge.rs");
    let text = std::fs::read_to_string(&merge_rs).unwrap().to_lowercase();
    assert!(
        needles.iter().all(|n| !text.contains(n)),
        "cmd/puck/merge.rs names an operator"
    );
}

// ─── Code-review additions (lead's rulings 1–6, 2026-11-03) ─────────────
//
// Derived from the lead's rulings, not from spec
// text alone; where a ruling goes past the spec the test says so.

/// Ruling 1 (R11, R12 rendering) — `remote-unenumerable` renders the remote
/// name byte by byte: a name holding ESC and BEL prints `\x1b` and `\x07`,
/// no raw control byte reaches stderr, and `\xff` and `\xfe` print distinctly.
#[test]
fn r11_remote_unenumerable_renders_its_name_byte_by_byte() {
    let t = topo(None);
    t.append_config(b"[remote \"a\x1b]0;x\x07b\"]\n\tfetch = +refs/heads/*:refs/remotes/x/*\n");
    let run = t.land();
    assert_refusal(&run, 1, "remote-unenumerable");
    assert!(run.err().contains("\\x1b"), "{}", run.err());
    assert!(run.err().contains("\\x07"), "{}", run.err());
    assert!(!run.stderr.contains(&0x1b), "a raw ESC reached stderr");
    assert!(!run.stderr.contains(&0x07), "a raw BEL reached stderr");

    let mut seen = Vec::new();
    for (bytes, shown) in [(&b"\xff"[..], "\\xff"), (&b"\xfe"[..], "\\xfe")] {
        let t = topo(None);
        let mut cfg = b"[remote \"".to_vec();
        cfg.extend_from_slice(bytes);
        cfg.extend_from_slice(b"\"]\n\tfetch = +refs/heads/*:refs/remotes/x/*\n");
        t.append_config(&cfg);
        let run = t.land();
        assert_refusal(&run, 1, "remote-unenumerable");
        assert!(run.err().contains(shown), "{}", run.err());
        seen.push(run.stderr);
    }
    assert_ne!(seen.first(), seen.get(1), "\\xff and \\xfe rendered alike");
}

/// Ruling 2 (R54) — class (a) `level` offers `--show-origin` and not
/// `--unset-all` (a local unset cannot clear a global entry); classes (b) to
/// (f) offer both. Pinned in `assert_roles_invalid`; this test drives (a)
/// and one of (b) to (f) through it directly.
#[test]
fn r54_level_remedy_omits_unset_all_and_the_other_classes_keep_it() {
    let t = fork_fixture(None);
    let home = home_with(&[(".gitconfig", "[puck-roles]\n\tfork = origin\n")]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_roles_invalid(&run, "level");
    assert!(!run.err().contains("--unset-all"), "{}", run.err());

    let t = fork_fixture(None);
    set_role(&t, "forks", "origin");
    let run = t.land();
    assert_roles_invalid(&run, "keys");
    assert!(run.err().contains("--unset-all"), "{}", run.err());
}

/// Ruling 3 (R50) — a `pushurl` at the GLOBAL level, under a tool-process
/// `HOME`, refuses `remote-url-unsupported`; the same home without it leaves
/// `remote-case-unbuilt` (positive control).
#[test]
fn r50_a_global_pushurl_refuses() {
    let t = case2("https://github.com/acme/widget.git");
    let home = home_with(&[(
        ".gitconfig",
        "[remote \"origin\"]\n\tpushurl = git@github.com:acme/widget.git\n",
    )]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert_no_url_bytes(&run);

    let t = case2("https://github.com/acme/widget.git");
    let home = home_with(&[(".gitconfig", "[user]\n\tname = t\n")]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-case-unbuilt");
}

/// Ruling 3 (R50 order) — a rewrite combined with a userinfo URL, a bad form
/// and another host pins (c), (d), (e), (f) in that order.
#[test]
fn r50_checks_run_in_the_stated_order_c_d_e_f() {
    // (c) before (d): userinfo URL that a rewrite also matches.
    let t = case2("https://u:SECRETTOKEN@github.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.insteadOf",
            "https://u:",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-userinfo");
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());

    // (d) before (e): a bad form (port) that a rewrite also matches.
    let t = case2("https://github.com:443/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.insteadOf",
            "https://github.com:443/",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.err().contains("insteadOf at the local level"),
        "{}",
        run.err()
    );

    // (d) before (f): another host that a rewrite also matches.
    let t = case2("https://gitlab.example.com/acme/widget.git");
    git_fixture(
        t.repo(),
        &[
            "config",
            "url.https://github.com/other/.insteadOf",
            "https://gitlab.example.com/",
        ],
    );
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");
    assert!(
        run.err().contains("insteadOf at the local level"),
        "{}",
        run.err()
    );

    // (e) before (f): another host written in a bad form.
    let t = case2("https://gitlab.example.com:443/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-unsupported");

    // (c) before (e): userinfo in a bad form.
    let t = case2("https://u:SECRETTOKEN@github.com:443/acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-url-userinfo");
    assert!(!run.err().contains("SECRETTOKEN"), "{}", run.err());
}

/// Ruling 4 (R50 (b)) — `remote.<name>.vcs` refuses `remote-url-unsupported`
/// beside `pushurl`, at the local level and at the global level.
#[test]
fn r50_a_vcs_key_refuses_at_any_level() {
    let t = case2("https://github.com/acme/widget.git");
    git_fixture(t.repo(), &["config", "remote.origin.vcs", "svn"]);
    assert_refusal(&t.land(), 1, "remote-url-unsupported");

    let t = case2("https://github.com/acme/widget.git");
    let home = home_with(&[(".gitconfig", "[remote \"origin\"]\n\tvcs = svn\n")]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-url-unsupported");
}

/// Ruling 4 — an EMPTY `XDG_CONFIG_HOME` refuses (libgit2 and git disagree
/// about it). The ruling names no identifier, so this pins exit 1 and that the
/// run does not reach CASE 2; positive control: a non-empty value classifies.
#[test]
fn r50_an_empty_xdg_config_home_refuses() {
    let t = case2("https://github.com/acme/widget.git");
    let home = home_with(&[]);
    let run = t.run_in("land", t.repo(), home.path(), |_| {});
    assert_refusal(&run, 1, "remote-case-unbuilt");

    let run = t.run_in("land", t.repo(), home.path(), |c| {
        c.env("XDG_CONFIG_HOME", "");
    });
    assert_eq!(run.code, 1, "{}", run.err());
    assert!(
        !run.line(1).starts_with("remote-case-unbuilt:"),
        "an empty XDG_CONFIG_HOME was classified: {}",
        run.err()
    );
}

/// Ruling 5 (R53) — `remote-not-canonical` with the default canonical-role
/// name prints `(default name)` and no `override`; with an override it
/// prints the override. (R53's spec text puts "correct the override" in the
/// remedy, which this ruling supersedes for the default case.)
#[test]
fn r53_not_canonical_says_default_name_or_override_exactly() {
    let t = topo(Some(DECL.as_bytes()));
    t.remote("upstream", "git@github.com:peter/widget.git");
    t.remote("origin", "git@github.com:acme/widget.git");
    let run = t.land();
    assert_single_line_refusal(&run, "remote-not-canonical");
    assert!(run.err().contains("(default name)"), "{}", run.err());
    assert!(!run.err().contains("override"), "{}", run.err());

    let t = fork_fixture(Some(DECL.as_bytes()));
    set_role(&t, "fork", "upstream");
    set_role(&t, "canonical", "origin");
    let run = t.land();
    assert_single_line_refusal(&run, "remote-not-canonical");
    assert!(!run.err().contains("(default name)"), "{}", run.err());
    assert!(run.err().contains("override"), "{}", run.err());
    assert!(run.err().contains("origin"), "{}", run.err());
}

/// Ruling 5 (R53) — `remote-fork-required` with an overriding canonical role
/// names that role's name in `expects remotes`.
#[test]
fn r53_fork_required_names_an_overriding_role_in_expects_remotes() {
    let t = topo(Some(DECL.as_bytes()));
    t.remote("mirror", "https://github.com/acme/widget.git");
    set_role(&t, "canonical", "mirror");
    let run = t.land();
    assert_single_line_refusal(&run, "remote-fork-required");
    assert!(
        run.err().contains("expects remotes origin and mirror"),
        "{}",
        run.err()
    );
}

/// Ruling 5 (R51) — `remote-shape-unrecognised` under an override names its
/// source (`override`).
#[test]
fn r51_shape_unrecognised_with_an_override_names_the_override() {
    let t = override_fixture(None);
    t.remote("extra", "git@github.com:acme/widget.git");
    let run = t.land();
    assert_refusal(&run, 1, "remote-shape-unrecognised");
    assert!(run.err().contains("override"), "{}", run.err());
}

/// Ruling 6 (R12) — the fork refusal's line 1 does not say `by hand`, and
/// says it is a hand-back. (Interpretation: `hand back` or `hand-back`.)
#[test]
fn r12_fork_refusal_line_1_is_a_hand_back_not_by_hand() {
    let t = fork_fixture(None);
    let run = t.land();
    assert_refusal(&run, 1, "remote-fork-unbuilt");
    assert!(!run.line(1).contains("by hand"), "{}", run.line(1));
    assert!(
        run.line(1).contains("hand back") || run.line(1).contains("hand-back"),
        "{}",
        run.line(1)
    );
}
