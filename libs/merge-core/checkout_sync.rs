//! R29 — after the trunk ref moves, bring the primary checkout's index and
//! working tree to the delivery tip's tree (additions, modifications, AND
//! deletions), then verify by reading the repository back.
//!
//! ⛔ **Load-bearing invariant, measured under `git2` (R40 probe e):**
//! `Repository::checkout_tree` with no explicit baseline diffs the target
//! tree against the repository's CURRENT ON-DISK INDEX — not `HEAD`. By
//! the time this runs, `HEAD` (symbolic to `refs/heads/main`) already
//! resolves to the delivery tip, because [`crate::land`] moves the ref
//! BEFORE calling this (R28 order). If checkout's baseline were `HEAD`,
//! diffing the target against itself would find nothing to do and this
//! would silently no-op, leaving the working tree at the OLD tip. It
//! isn't: the on-disk index is untouched since preflight's clean-check
//! (nothing between preflight and this call writes to it), so it still
//! reflects `prev_base` and serves as the correct baseline for real. THIS
//! ONLY HOLDS if nothing in the call sequence writes to the primary's
//! index between preflight and this function — a future change that adds
//! such a write would silently break every deletion this function is
//! responsible for, with no compiler or test signal short of the exact
//! scenario in this crate's `land::tests`.
//!
//! R41 (path safety) is inherited from the library for this half: probed
//! directly (a hand-rolled tree object bypassing `TreeBuilder`'s own
//! `..`/`/abs` rejection, forced into the ODB, still fails at
//! `checkout_tree` time) — `libgit2`'s checkout refuses a path escaping the
//! target directory, and that error is already mapped to
//! [`MergeError::CheckoutSyncFailed`] below like any other checkout error.

use crate::error::MergeError;

/// Syncs `repo`'s primary checkout to `delivery`'s tree and verifies the
/// result by reading the repository back.
///
/// # Errors
///
/// [`MergeError::CheckoutSyncFailed`] if the checkout call itself fails,
/// or if the post-sync self-check finds `HEAD`/index/workdir don't
/// actually match `delivery`.
pub fn sync(repo: &git2::Repository, delivery: git2::Oid) -> Result<(), MergeError> {
    let fail = |reason: String| MergeError::CheckoutSyncFailed { reason };

    let commit = repo
        .find_commit(delivery)
        .map_err(|e| fail(format!("loading the delivery commit: {e}")))?;
    let tree = commit
        .tree()
        .map_err(|e| fail(format!("reading the delivery tree: {e}")))?;

    let mut opts = git2::build::CheckoutBuilder::new();
    opts.force();
    repo.checkout_tree(tree.as_object(), Some(&mut opts))
        .map_err(|e| fail(format!("checkout_tree: {e}")))?;

    // R29: verify by reading HEAD back, not `refs/heads/main` directly —
    // R15 already guarantees HEAD is symbolic to that ref, and reading HEAD
    // is the independent instrument the requirement actually names (5035
    // LOW: the previous read was a weaker re-derivation of the same fact).
    let head = repo
        .head()
        .map_err(|e| fail(format!("reading back HEAD: {e}")))?
        .target();
    if head != Some(delivery) {
        return Err(fail(format!(
            "post-sync check: HEAD is {head:?}, expected {delivery}"
        )));
    }

    // R29, revision 2: the self-check ranges over UNTRACKED entries — the
    // same instrument `support::is_clean` already gets right. Without
    // `include_untracked`/`recurse_untracked_dirs`, a file the delivery
    // deletes that somehow survives on disk is invisible to this diff
    // (measured, 5035 H1: self-check deltas 0 where `support::is_clean` on
    // the identical state returned `false`) — the untracked survivor is
    // exactly the failure mode a deletion pass can produce.
    let mut diff_opts = git2::DiffOptions::new();
    diff_opts
        .include_untracked(true)
        .recurse_untracked_dirs(true);
    let diff = repo
        .diff_tree_to_workdir_with_index(Some(&tree), Some(&mut diff_opts))
        .map_err(|e| fail(format!("post-sync diff: {e}")))?;
    let delta_count = diff.deltas().len();
    if delta_count != 0 {
        return Err(fail(format!(
            "post-sync check: {delta_count} path(s) still differ from the delivery tree"
        )));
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

    /// Builds a repo whose `main` has c1 (a.txt, b.txt), and a c2 built on
    /// a SIDE branch (never checked out in the primary) that deletes a.txt
    /// and adds c.txt — mirroring the real order: the primary's index is
    /// never touched by the c2 commit itself.
    fn build_with_pending_delivery() -> (TempDir, git2::Oid, git2::Oid) {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(dir.path().join("a.txt"), "A\n").unwrap();
        std::fs::write(dir.path().join("b.txt"), "B\n").unwrap();
        git_fixture(dir.path(), &["add", "."]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "c1 #1"]);

        git_fixture(dir.path(), &["branch", "side"]);
        git_fixture(dir.path(), &["checkout", "-q", "side"]);
        std::fs::remove_file(dir.path().join("a.txt")).unwrap();
        std::fs::write(dir.path().join("c.txt"), "C\n").unwrap();
        git_fixture(dir.path(), &["add", "-A"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "c2 #1"]);
        git_fixture(dir.path(), &["checkout", "-q", "main"]);

        let repo = git2::Repository::open(dir.path()).unwrap();
        let c1 = repo
            .find_reference("refs/heads/main")
            .unwrap()
            .target()
            .unwrap();
        let c2 = repo
            .find_reference("refs/heads/side")
            .unwrap()
            .target()
            .unwrap();
        git_fixture(dir.path(), &["branch", "-D", "side"]);
        (dir, c1, c2)
    }

    #[test]
    fn deletes_added_and_modified_correctly_after_the_ref_has_already_moved() {
        let (dir, c1, c2) = build_with_pending_delivery();
        let repo = git2::Repository::open(dir.path()).unwrap();

        // Mirror R28: move the ref FIRST (CAS), sync SECOND.
        let mut main_ref = repo.find_reference("refs/heads/main").unwrap();
        main_ref.set_target(c2, "test: land").unwrap();
        assert_eq!(
            repo.find_reference("refs/heads/main").unwrap().target(),
            Some(c2)
        );

        sync(&repo, c2).unwrap();

        assert!(!dir.path().join("a.txt").exists(), "a.txt must be deleted");
        assert!(dir.path().join("c.txt").exists(), "c.txt must be created");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
            "B\n"
        );
        let _ = c1;
    }

    #[test]
    fn self_check_confirms_clean_status_after_sync() {
        let (dir, _c1, c2) = build_with_pending_delivery();
        let repo = git2::Repository::open(dir.path()).unwrap();
        let mut main_ref = repo.find_reference("refs/heads/main").unwrap();
        main_ref.set_target(c2, "test: land").unwrap();

        sync(&repo, c2).unwrap();

        assert!(crate::support::is_clean(&repo).unwrap());
    }

    /// ⛔ 5035 H1, pinned as a regression test — the test asserts on the
    /// self-check `sync` ITSELF computes, not on `support::is_clean` (a
    /// stronger, independent instrument that could pass while `sync`'s own
    /// diff missed the exact same defect). Re-running `sync` against a
    /// workdir carrying an untracked leftover the delivery tree does not
    /// want must fail — before the `include_untracked` fix, this diff
    /// reported zero deltas (a false green) even though `is_clean` on the
    /// identical state already returned `false`. Positive control: the
    /// first `sync` call above, against the identical delivery with no
    /// leftover, succeeds.
    #[test]
    fn self_check_catches_an_untracked_survivor_the_diff_would_otherwise_miss() {
        let (dir, _c1, c2) = build_with_pending_delivery();
        let repo = git2::Repository::open(dir.path()).unwrap();
        let mut main_ref = repo.find_reference("refs/heads/main").unwrap();
        main_ref.set_target(c2, "test: land").unwrap();
        sync(&repo, c2).unwrap();

        // Plant a leftover that is untracked in `c2`'s tree - simulating a
        // file that "survives on disk" despite the delivery not wanting it.
        std::fs::write(dir.path().join("leftover.txt"), "should not be here\n").unwrap();
        assert!(
            !crate::support::is_clean(&repo).unwrap(),
            "fixture sanity: the leftover must register as dirt"
        );

        // Re-sync against the SAME delivery (checkout_tree is a no-op this
        // time; the self-check is what must fire).
        let err = sync(&repo, c2).unwrap_err();
        assert!(
            matches!(err, MergeError::CheckoutSyncFailed { .. }),
            "{err:?}"
        );
    }

    /// ⛔ 5039 M5, library-boundary — R41's own criterion needs a
    /// hand-written tree object carrying an entry path `../escape`, the
    /// shape `git2::build::TreeBuilder::insert` itself refuses to build
    /// (R40's own probe), reached here by writing the malformed tree
    /// object directly to the ODB and wrapping it in an ordinary commit —
    /// `sync`'s only path to a tree is through a commit. Positive control,
    /// INLINE: the identical raw-ODB-write construction with an ordinary
    /// entry name checks out fine, proving the refusal below is about the
    /// escaping PATH, not about writing a tree by hand at all.
    #[test]
    fn library_boundary_a_hand_written_tree_entry_escaping_the_target_directory_is_refused() {
        // Nested inside this test's OWN `TempDir` (never a path relative to
        // the shared OS temp root, where a
        // marker would leak into other tests) so the escape-target assertion
        // below checks a location this test fully owns.
        let holder = TempDir::new().unwrap();
        let repo_dir = holder.path().join("repo");
        std::fs::create_dir_all(&repo_dir).unwrap();
        git_fixture(&repo_dir, &["init", "-q", "-b", "main"]);
        std::fs::write(repo_dir.join("a.txt"), "A\n").unwrap();
        git_fixture(&repo_dir, &["add", "."]);
        git_fixture(&repo_dir, &["commit", "-q", "-m", "c1 #1"]);

        let repo = git2::Repository::open(&repo_dir).unwrap();
        let odb = repo.odb().unwrap();
        let sig = git2::Signature::now("t", "t@t.invalid").unwrap();
        let parent = repo
            .find_reference("refs/heads/main")
            .unwrap()
            .peel_to_commit()
            .unwrap();

        let blob = odb.write(git2::ObjectType::Blob, b"payload\n").unwrap();

        // Positive control: the SAME raw-ODB tree-write path, with an
        // ORDINARY entry name, produces a tree `checkout_tree` accepts.
        let ok_tree_id = odb
            .write(git2::ObjectType::Tree, &raw_tree_entry("safe.txt", blob))
            .unwrap();
        let ok_tree = repo.find_tree(ok_tree_id).unwrap();
        let ok_commit = repo
            .commit(None, &sig, &sig, "ok #1", &ok_tree, &[&parent])
            .unwrap();
        // `sync`'s own post-condition reads HEAD back and requires it to
        // already equal `delivery` (R28's real order moves the ref BEFORE
        // syncing) — mirrored here exactly as this file's other tests do.
        repo.find_reference("refs/heads/main")
            .unwrap()
            .set_target(ok_commit, "test: land")
            .unwrap();
        sync(&repo, ok_commit).expect("control: an ordinary hand-written tree must sync cleanly");
        assert!(repo_dir.join("safe.txt").exists());

        // The escaping entry — `TreeBuilder::insert("../escape", ...)`
        // refuses this outright, so it is written directly to the ODB
        // instead, exactly the bypass R40's probe used. The malformed
        // object still PARSES without complaint (R40's own finding),
        // confirmed here rather than assumed.
        let escape_tree_id = odb
            .write(git2::ObjectType::Tree, &raw_tree_entry("../escape", blob))
            .unwrap();
        let escape_tree = repo
            .find_tree(escape_tree_id)
            .expect("a malformed tree object is still readable — R40's own finding");
        let malicious_commit = repo
            .commit(None, &sig, &sig, "malicious #1", &escape_tree, &[&parent])
            .unwrap();
        repo.find_reference("refs/heads/main")
            .unwrap()
            .set_target(malicious_commit, "test: land")
            .unwrap();

        let err = sync(&repo, malicious_commit).unwrap_err();
        assert!(
            matches!(err, MergeError::CheckoutSyncFailed { .. }),
            "{err:?}"
        );
        // The escape must not have landed one level up from the repo root
        // — inside THIS test's own tempdir, never the shared OS temp root.
        assert!(!holder.path().join("escape").exists());
    }

    /// A single-entry raw git tree object's byte payload:
    /// `<mode> <name>\0<20-byte oid>` — the format
    /// [`git2::build::TreeBuilder`] itself refuses to construct for a path
    /// like `../escape`, but the ODB accepts as raw bytes.
    fn raw_tree_entry(name: &str, oid: git2::Oid) -> Vec<u8> {
        let mut data = format!("100644 {name}\0").into_bytes();
        data.extend_from_slice(oid.as_bytes());
        data
    }
}
