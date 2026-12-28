//! R27–R30 — the landing writes themselves, in R28's exact order:
//! (1) the delivery commit object (already created by [`crate::shape`] if
//! collapsing, before this module runs), (2) `refs/heads/main` -> delivery,
//! (3) checkout sync, (4) for a collapse only, `refs/heads/<branch>` ->
//! delivery. Verify (5) is the CLI layer's job — it needs the operator's
//! `--verify-cmd` string, which this crate never sees.
//!
//! ⛔ **R40 probe (d), library-provided:** `Repository::reference_matching`
//! IS a true compare-and-swap — measured directly: a stale expected value
//! returns `Err` (`old reference value does not match`) with the ref
//! provably unchanged; the correct expected value succeeds. That call is
//! what R27 calls "the landing primitive itself" — it enforces the CAS
//! regardless of what `preflight` already checked. What it does NOT do is
//! verify the NEW value descends from the OLD one (a CAS checks identity
//! of the current value, not ancestry of the incoming one), so
//! [`fast_forward_main`] runs an explicit, independently seedable ancestry
//! check first — R27's own "seeded removal makes the test fail" AC is
//! about exactly this line, not about `reference_matching` itself.

use crate::checkout_sync;
use crate::error::MergeError;
use crate::refs::{self, ResolvedRef, TRUNK};

const LAND_LOG_PREFIX: &str = "puck merge land:";

/// R9(b), revision 2 — names for the `not-honoured:` warning, on EVERY
/// successful `land` (collapse or `--as-is` alike — both move `main`, so
/// both are within scope; `creates_commit` narrows the second group to the
/// path that actually calls `git2`'s commit API):
///
/// - `reference-transaction`, `post-merge` — hooks that would fire on ANY
///   ref-moving landing, `reference-transaction` most of all: it is the one
///   hook class that can VETO a ref update, and the shape the planned
///   task-number hook takes (5035 M1).
/// - `pre-commit`, `commit-msg`, `post-commit`, `commit.gpgsign=true` —
///   would fire only on the commit-creating path (a collapse); checked
///   only when `creates_commit` is `true`, so an `--as-is` land is not
///   asked about a commit it never creates.
///
/// Checked against the repository's EFFECTIVE state (`core.hooksPath` if
/// set, else `<git-dir>/hooks`; the merged config's `commit.gpgsign`),
/// never hardcoded to the default location alone. Where the hooks
/// directory or the config genuinely can't be read (not merely "the key or
/// file is absent" — that's the normal no-hook case), a warning SAYS SO
/// rather than staying silent (5035 M5: an observability control that
/// fails open on a read error is worse than none — `P-SecurityLayered`).
#[must_use]
pub fn hook_bypass_warnings(repo: &git2::Repository, creates_commit: bool) -> Vec<String> {
    let mut warnings = Vec::new();
    let hooks_dir = effective_hooks_dir(repo);

    let mut candidates: Vec<&str> = vec!["reference-transaction", "post-merge"];
    if creates_commit {
        candidates.extend(["pre-commit", "commit-msg", "post-commit"]);
    }

    let mut hooks_dir_unreadable = false;
    for hook in candidates {
        match check_hook(&hooks_dir.join(hook)) {
            HookCheck::Present => warnings.push(format!("hooks/{hook}")),
            HookCheck::Absent => {}
            HookCheck::Unreadable => hooks_dir_unreadable = true,
        }
    }
    if hooks_dir_unreadable {
        warnings.push(format!("hooks unreadable: {}", hooks_dir.display()));
    }

    if creates_commit {
        match repo.config().and_then(|c| c.get_bool("commit.gpgsign")) {
            Ok(true) => warnings.push("commit.gpgsign".to_string()),
            Ok(false) => {}
            // A missing key is the ordinary "gpgsign never configured"
            // case, not a read failure - only anything else is unreadable.
            Err(e) if e.code() == git2::ErrorCode::NotFound => {}
            Err(_) => warnings.push("commit.gpgsign unreadable".to_string()),
        }
    }
    warnings
}

fn effective_hooks_dir(repo: &git2::Repository) -> std::path::PathBuf {
    let custom = repo
        .config()
        .and_then(|c| c.get_string("core.hooksPath"))
        .ok();
    match custom {
        Some(path) if std::path::Path::new(&path).is_absolute() => std::path::PathBuf::from(path),
        Some(path) => repo.workdir().unwrap_or_else(|| repo.path()).join(path),
        None => repo.path().join("hooks"),
    }
}

enum HookCheck {
    Present,
    Absent,
    /// The stat itself failed for a reason other than "not there" — a
    /// permission-denied hooks directory, most plausibly. This is the
    /// case `unwrap_or(false)` used to fold into "absent", suppressing the
    /// warning it exists to give (5035 M5).
    Unreadable,
}

fn check_hook(path: &std::path::Path) -> HookCheck {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() && m.permissions().mode() & 0o111 != 0 => HookCheck::Present,
        Ok(_) => HookCheck::Absent,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => HookCheck::Absent,
        Err(_) => HookCheck::Unreadable,
    }
}

/// R27+R28 steps (2)-(3): CAS `refs/heads/main` from `prev_base` to
/// `delivery`, verifying ancestry first, then sync the primary checkout.
///
/// ⚠ **5035 LOW, named rather than fixed:** a `TrunkMovedDuringRun` refusal
/// here (exit 1, "nothing modified" per R6) is true of every REF, but a
/// collapse's delivery commit OBJECT was already written by
/// `shape::decide` before this function ran (R28 step 1) and is not
/// deleted on this path — it survives as a dangling, unreferenced object
/// until a future `git gc`. This has no observable effect on repository
/// state (nothing reachable from any ref changed) and R6's own invariant
/// is about refs/index/working-tree, not the object database's contents,
/// so it is not a defect against R6 — named here because a reader auditing
/// "nothing modified" against `git count-objects` would otherwise be
/// surprised by it.
///
/// # Errors
///
/// [`MergeError::TrunkMovedDuringRun`] if the ancestry check or the CAS
/// itself fails — either means `main` is not in the state this run
/// prepared for. [`MergeError::CheckoutSyncFailed`] if the ref moved but
/// the working-directory sync could not complete or verify; `main` is
/// already at `delivery` at that point.
pub fn fast_forward_main(
    repo: &git2::Repository,
    prev_base: git2::Oid,
    delivery: git2::Oid,
) -> Result<(), MergeError> {
    // R6's own exit-3 AC: a corrupt/unreadable object surfaces BEFORE any
    // ref moves. For a collapse this is already guaranteed (`shape::decide`
    // reads the tree to build the new commit); for as-is/single-commit,
    // `delivery` IS the branch tip unchanged, so NOTHING reads its tree
    // until `checkout_sync` — which runs AFTER the ref CAS below. Reading
    // it here, uniformly, keeps "operational failure" from ever landing
    // after a ref write regardless of which path constructed `delivery`.
    repo.find_commit(delivery)
        .and_then(|c| c.tree())
        .map_err(crate::error::op_err("loading the delivery commit's tree"))?;

    // The independently-seedable ancestry check R27's AC names: a CAS
    // alone only confirms the CURRENT value, never that the INCOMING one
    // is a descendant of it.
    if !refs::is_ancestor(repo, prev_base, delivery)? {
        return Err(MergeError::TrunkMovedDuringRun);
    }

    repo.reference_matching(
        &format!("refs/heads/{TRUNK}"),
        delivery,
        true,
        prev_base,
        &format!("{LAND_LOG_PREFIX} main -> delivery"),
    )
    .map_err(|_source| MergeError::TrunkMovedDuringRun)?;

    checkout_sync::sync(repo, delivery)
}

/// R28 step (4): for a collapse only, CAS `refs/heads/<branch>` from its
/// preflight value to `delivery`, so the branch and `main` agree
/// afterward. Never called for an as-is landing — `main` was already
/// fast-forwarded to the branch's own tip, so they're trivially equal.
///
/// # Errors
///
/// [`MergeError::BranchRefUpdateFailed`] if the branch moved between
/// preflight and this call. `main` is already at `delivery`; the CLI
/// layer's report names the recovery.
pub fn update_branch_ref(
    repo: &git2::Repository,
    branch: &ResolvedRef,
    delivery: git2::Oid,
) -> Result<(), MergeError> {
    repo.reference_matching(
        branch.full_name(),
        delivery,
        true,
        branch.target(),
        &format!("{LAND_LOG_PREFIX} branch -> delivery"),
    )
    .map_err(|_source| MergeError::BranchRefUpdateFailed {
        branch: branch.short_name().to_string(),
    })?;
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

    fn build() -> (TempDir, git2::Oid, git2::Oid) {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
        git_fixture(dir.path(), &["add", "a.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(dir.path(), &["branch", "feat"]);
        git_fixture(dir.path(), &["checkout", "-q", "feat"]);
        std::fs::write(dir.path().join("b.txt"), "feature\n").unwrap();
        git_fixture(dir.path(), &["add", "b.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "feat: add b #1"]);
        git_fixture(dir.path(), &["checkout", "-q", "main"]);

        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = repo
            .find_reference("refs/heads/main")
            .unwrap()
            .target()
            .unwrap();
        let branch_tip = repo
            .find_reference("refs/heads/feat")
            .unwrap()
            .target()
            .unwrap();
        (dir, base, branch_tip)
    }

    #[test]
    fn fast_forwards_the_ref_and_syncs_the_working_directory() {
        let (dir, base, branch_tip) = build();
        let repo = git2::Repository::open(dir.path()).unwrap();

        fast_forward_main(&repo, base, branch_tip).unwrap();

        assert_eq!(
            repo.find_reference("refs/heads/main").unwrap().target(),
            Some(branch_tip)
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
            "feature\n"
        );
    }

    #[test]
    fn a_moved_trunk_is_refused_via_the_cas() {
        let (dir, base, branch_tip) = build();
        let repo = git2::Repository::open(dir.path()).unwrap();

        std::fs::write(dir.path().join("concurrent.txt"), "C1\n").unwrap();
        git_fixture(dir.path(), &["add", "concurrent.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "chore: concurrent #1"]);

        let err = fast_forward_main(&repo, base, branch_tip).unwrap_err();
        assert!(matches!(err, MergeError::TrunkMovedDuringRun), "{err:?}");
        assert!(dir.path().join("concurrent.txt").exists());
        assert!(!dir.path().join("b.txt").exists());
    }

    /// R27's own AC: the landing primitive verifies ancestry ITSELF,
    /// regardless of what the caller already checked. This IS the positive
    /// case (ancestry holds — the guard as written is exercised on every CI
    /// invocation via this test's own negative assertion below).
    ///
    /// ⚠ **5035's unverifiable-claim finding, dispositioned here rather
    /// than retried:** an earlier version of this doc comment claimed the
    /// seeded-OUT negative (temporarily deleting the `is_ancestor` guard so
    /// a non-descendant target is wrongly accepted) "was run by hand and
    /// recorded in the crate's completion report" — a claim the reviewer
    /// could not corroborate against anything in the repository. R39 forbids a test-only seam
    /// (`cfg(test)`-gated or otherwise) for this exact guard, so the seeded
    /// negative genuinely CANNOT be captured as a standing automated test —
    /// only demonstrated by hand, and this file makes no claim about a
    /// specific past demonstration it cannot show evidence for.
    ///
    /// ⛔ **5039 M3 — this comment's own reproduction steps were FALSE, in
    /// the direction that understates what the test protects.** It used to
    /// say commenting out the ancestry-check block makes this test pass
    /// falsely. Confirmed by running: it does not — it makes the test
    /// FAIL. `git checkout --orphan` RETAINS THE INDEX, so `unrelated`'s
    /// tree ends up byte-identical to `main`'s; with the ancestry guard
    /// gone, the CAS below succeeds, `checkout_sync::sync` has nothing to
    /// change and returns `Ok`, `fast_forward_main` returns `Ok(())`, and
    /// this test's `unwrap_err()` panics. That IS the seeded-out negative —
    /// a guard whose removal makes THIS test fail is exactly what R39
    /// requires, and the corrected reproduction below is what actually
    /// demonstrates it. To reproduce it yourself: comment out the `if
    /// !refs::is_ancestor(repo, prev_base, delivery)` block in
    /// [`fast_forward_main`], re-run this test, observe it now FAILS
    /// (`unwrap_err()` panics on an `Ok`), then revert.
    #[test]
    fn library_boundary_target_not_descending_from_prev_base_is_refused() {
        let (dir, base, _branch_tip) = build();

        // An unrelated commit, present in the SAME object database, but
        // with no ancestry relationship to `base` (an orphan branch shares
        // no history with anything).
        git_fixture(dir.path(), &["checkout", "-q", "--orphan", "unrelated"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "unrelated #1"],
        );
        git_fixture(dir.path(), &["checkout", "-q", "main"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let unrelated_tip = repo
            .find_reference("refs/heads/unrelated")
            .unwrap()
            .target()
            .unwrap();

        let err = fast_forward_main(&repo, base, unrelated_tip).unwrap_err();
        assert!(matches!(err, MergeError::TrunkMovedDuringRun), "{err:?}");
        assert_eq!(
            repo.find_reference("refs/heads/main").unwrap().target(),
            Some(base)
        );
    }

    #[test]
    fn update_branch_ref_succeeds_when_branch_unchanged() {
        let (dir, base, branch_tip) = build();
        let repo = git2::Repository::open(dir.path()).unwrap();
        fast_forward_main(&repo, base, branch_tip).unwrap();
        let feat = refs::resolve_branch(&repo, "feat").unwrap();
        update_branch_ref(&repo, &feat, branch_tip).unwrap();
        assert_eq!(
            repo.find_reference("refs/heads/feat").unwrap().target(),
            Some(branch_tip)
        );
    }

    #[test]
    fn update_branch_ref_refuses_when_branch_moved_since_preflight() {
        let (dir, base, branch_tip) = build();
        let repo = git2::Repository::open(dir.path()).unwrap();
        fast_forward_main(&repo, base, branch_tip).unwrap();
        // The identity "preflight" resolved, captured BEFORE the interposed
        // commit below - exactly what `Preflight::branch` would hold.
        let feat_before = refs::resolve_branch(&repo, "feat").unwrap();

        // Simulate a commit landing in the branch's worktree between
        // preflight and this write (R39's second race window).
        git_fixture(dir.path(), &["checkout", "-q", "feat"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "late #1"],
        );
        git_fixture(dir.path(), &["checkout", "-q", "main"]);

        let err = update_branch_ref(&repo, &feat_before, branch_tip).unwrap_err();
        assert!(
            matches!(err, MergeError::BranchRefUpdateFailed { .. }),
            "{err:?}"
        );
        // main is unaffected by this failure - it already landed.
        assert_eq!(
            repo.find_reference("refs/heads/main").unwrap().target(),
            Some(branch_tip)
        );
    }

    #[test]
    fn reflog_entries_start_with_the_puck_merge_land_prefix() {
        let (dir, base, branch_tip) = build();
        let repo = git2::Repository::open(dir.path()).unwrap();
        fast_forward_main(&repo, base, branch_tip).unwrap();

        let reflog = repo.reflog("refs/heads/main").unwrap();
        let entry = reflog.get(0).unwrap();
        let message = entry.message().unwrap().unwrap();
        assert!(message.starts_with(LAND_LOG_PREFIX), "{message}");
    }

    fn write_hook(dir: &Path, name: &str) {
        let hooks = dir.join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        std::fs::write(hooks.join(name), "#!/bin/sh\nexit 0\n").unwrap();
        let mut perms = std::fs::metadata(hooks.join(name)).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(hooks.join(name), perms).unwrap();
    }

    /// R9(b), revision 2 — `reference-transaction` is checked on an
    /// `--as-is` land (`creates_commit = false`), because every landing
    /// moves a ref regardless of whether it creates a commit. This is the
    /// exact gap 5035 M1 found: the previous build gated the whole warning
    /// set on the collapse path, so `--as-is` warned about nothing.
    #[test]
    fn reference_transaction_hook_warns_even_when_no_commit_is_created() {
        let (dir, _base, _branch_tip) = build();
        write_hook(dir.path(), "reference-transaction");
        let repo = git2::Repository::open(dir.path()).unwrap();
        let warnings = hook_bypass_warnings(&repo, false);
        assert!(
            warnings.iter().any(|w| w == "hooks/reference-transaction"),
            "{warnings:?}"
        );
    }

    #[test]
    fn post_merge_hook_is_in_the_always_checked_set() {
        let (dir, _base, _branch_tip) = build();
        write_hook(dir.path(), "post-merge");
        let repo = git2::Repository::open(dir.path()).unwrap();
        let warnings = hook_bypass_warnings(&repo, false);
        assert!(
            warnings.iter().any(|w| w == "hooks/post-merge"),
            "{warnings:?}"
        );
    }

    /// A commit-only hook is NOT asked about on an `--as-is` land, since
    /// that path never calls the commit API at all.
    #[test]
    fn commit_only_hooks_are_not_checked_when_no_commit_is_created() {
        let (dir, _base, _branch_tip) = build();
        write_hook(dir.path(), "pre-commit");
        git_fixture(dir.path(), &["config", "commit.gpgsign", "true"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let warnings = hook_bypass_warnings(&repo, false);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn commit_only_hooks_are_checked_when_a_commit_is_created() {
        let (dir, _base, _branch_tip) = build();
        write_hook(dir.path(), "commit-msg");
        git_fixture(dir.path(), &["config", "commit.gpgsign", "true"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let warnings = hook_bypass_warnings(&repo, true);
        assert!(
            warnings.iter().any(|w| w == "hooks/commit-msg"),
            "{warnings:?}"
        );
        assert!(
            warnings.iter().any(|w| w == "commit.gpgsign"),
            "{warnings:?}"
        );
    }

    #[test]
    fn no_hooks_no_gpgsign_warns_nothing() {
        let (dir, _base, _branch_tip) = build();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(hook_bypass_warnings(&repo, true).is_empty());
    }

    /// ⛔ The seeded violation this guard exists for (5035 M5): an unreadable
    /// hooks directory used to be indistinguishable from "no hooks here" via
    /// `unwrap_or(false)`, silently suppressing the very warning meant to
    /// tell the operator a hook was bypassed. Positive control: the same
    /// fixture with normal permissions warns nothing (the test above).
    #[test]
    fn unreadable_hooks_directory_warns_rather_than_staying_silent() {
        let (dir, _base, _branch_tip) = build();
        let hooks = dir.path().join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        let mut perms = std::fs::metadata(&hooks).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
        std::fs::set_permissions(&hooks, perms.clone()).unwrap();

        let repo = git2::Repository::open(dir.path()).unwrap();
        let warnings = hook_bypass_warnings(&repo, true);

        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(&hooks, perms).unwrap();

        assert!(
            warnings.iter().any(|w| w.contains("unreadable")),
            "{warnings:?}"
        );
    }
}
