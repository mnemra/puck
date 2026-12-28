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
//! isn't: the on-disk index's entries are unchanged since preflight's
//! clean-check, so they still reflect `prev_base` and serve as the correct
//! baseline for real. THIS ONLY HOLDS if nothing changes the primary
//! index's ENTRIES between preflight and the checkout. The one permitted
//! write is this function's own rewrite, which drops extensions and keeps
//! every entry. A future change that alters the entries would silently break
//! every deletion this function is responsible for, with no compiler or test
//! signal short of the exact scenario in this crate's `land::tests`.
//!
//! R41 (path safety) is inherited from the library for this half: probed
//! directly (a hand-rolled tree object bypassing `TreeBuilder`'s own
//! `..`/`/abs` rejection, forced into the ODB, still fails at
//! `checkout_tree` time) — `libgit2`'s checkout refuses a path escaping the
//! target directory, and that error is already mapped to
//! [`MergeError::CheckoutSyncFailed`] below like any other checkout error.

use crate::error::MergeError;

/// Rewrites `repo`'s index file without the extensions libgit2 does not parse.
///
/// libgit2 2.0 keeps a raw copy of an optional extension it does not know and
/// writes it back unchanged. Some (`FSMN`, `UNTR`, `IEOT`, `EOIE`) describe
/// entries by position or offset, so one carried over a checkout no longer
/// matches the entries, and git can abort on the file. `git2` wraps no way to
/// remove one, but clearing an index drops them all: collect the entries,
/// clear, add them back, write.
///
/// The work is done on a private [`git2::Index`], not the repository's cached
/// one, so a failure up to and including the write leaves the file and `repo`'s
/// view of it unchanged; the write replaces the file by rename. A failure to
/// restore the mtime comes after that, with the file already replaced. The tree
/// cache and the resolve-undo records go too. A missing index file has nothing
/// to drop.
fn drop_unparsed_index_extensions(repo: &git2::Repository) -> Result<(), String> {
    let cached = repo
        .index()
        .map_err(|e| format!("opening the index: {e}"))?;
    let path = cached.path().ok_or("the index has no file")?;
    // The index file's mtime is what makes git re-read a file changed in the
    // same instant as its entry was recorded, so the rewrite keeps it.
    let written_at = match std::fs::metadata(path).and_then(|metadata| metadata.modified()) {
        Ok(time) => time,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("reading the index file's time: {e}")),
    };

    let mut index = git2::Index::open(path).map_err(|e| format!("reading the index: {e}"))?;
    let entries: Vec<git2::IndexEntry> = index.iter().collect();
    index
        .clear()
        .map_err(|e| format!("clearing the index: {e}"))?;
    for entry in &entries {
        index
            .add(entry)
            .map_err(|e| format!("re-adding an index entry: {e}"))?;
    }
    // `add` replaces whatever collides with the new entry, so count them.
    if index.len() != entries.len() {
        return Err(format!(
            "rebuilding the index kept {} of {} entries",
            index.len(),
            entries.len()
        ));
    }
    index
        .write()
        .map_err(|e| format!("writing the index: {e}"))?;

    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(written_at))
        .map_err(|e| format!("restoring the index file's time: {e}"))
}

/// Syncs `repo`'s primary checkout to `delivery`'s tree and verifies the
/// result by reading the repository back.
///
/// # Errors
///
/// [`MergeError::CheckoutSyncFailed`] if the checkout call itself fails,
/// if the index cannot be rewritten without the extensions libgit2 does not
/// parse, or if the post-sync self-check finds `HEAD`/index/workdir don't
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
    // Before the checkout, so that a rewrite that fails or is cut short stops
    // the sync while the index still matches the working tree. The checkout's
    // deletions come from the index's entries, which the rewrite keeps; it
    // reloads the changed file, so the dropped extensions do not come back.
    // Gap: another git process with fsmonitor on could write `FSMN` back
    // between the rewrite and the checkout's read.
    drop_unparsed_index_extensions(repo).map_err(fail)?;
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
    let diff = crate::support::diff_tree_to_workdir_with_index(repo, &tree, &mut diff_opts)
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

    /// Runs `git` and returns its exit success and combined output.
    fn git_output(dir: &Path, args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), text)
    }

    /// Appends optional extensions to the index file. The trailing checksum is
    /// written as zeros, which git and libgit2 accept (`index.skipHash`).
    fn append_index_extensions(index: &Path, extensions: &[(&[u8; 4], Vec<u8>)]) {
        let mut bytes = std::fs::read(index).unwrap();
        bytes.truncate(bytes.len() - 20);
        for (signature, body) in extensions {
            bytes.extend_from_slice(*signature);
            bytes.extend_from_slice(&u32::try_from(body.len()).unwrap().to_be_bytes());
            bytes.extend_from_slice(body);
        }
        bytes.extend_from_slice(&[0; 20]);
        std::fs::write(index, bytes).unwrap();
    }

    /// An `FSMN` (version 2) body whose dirty bitmap marks the entry at
    /// `position`, which must be below 64.
    fn fsmonitor_extension_marking(position: u32) -> Vec<u8> {
        let mut body = 2u32.to_be_bytes().to_vec();
        body.extend_from_slice(b"token\0");
        // EWAH: bit size, word count, one run-length word announcing one
        // literal word, the literal word, the run-length word's position.
        let mut bitmap = (position + 1).to_be_bytes().to_vec();
        bitmap.extend_from_slice(&2u32.to_be_bytes());
        bitmap.extend_from_slice(&(1u64 << 33).to_be_bytes());
        bitmap.extend_from_slice(&(1u64 << position).to_be_bytes());
        bitmap.extend_from_slice(&0u32.to_be_bytes());
        body.extend_from_slice(&u32::try_from(bitmap.len()).unwrap().to_be_bytes());
        body.extend_from_slice(&bitmap);
        body
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    /// R29: the synced index carries no extension libgit2 does not parse. An
    /// `FSMN` bitmap is keyed by entry position, so one carried over a delivery
    /// that deletes files makes git abort on the primary checkout.
    #[test]
    fn sync_drops_unparsed_index_extensions_so_git_can_read_a_shrunken_index() {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        for name in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(dir.path().join(name), "x\n").unwrap();
        }
        git_fixture(dir.path(), &["add", "."]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "c1 #1"]);
        git_fixture(dir.path(), &["checkout", "-q", "-b", "side"]);
        git_fixture(dir.path(), &["rm", "-q", "a.txt", "b.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "c2 #1"]);
        git_fixture(dir.path(), &["checkout", "-q", "main"]);

        let index = dir.path().join(".git/index");
        append_index_extensions(
            &index,
            &[
                (b"FSMN", fsmonitor_extension_marking(2)),
                (b"ZZZZ", b"opaque".to_vec()),
            ],
        );
        // Control: the hand-built index is one git reads before the delivery.
        let (ok, text) = git_output(dir.path(), &["ls-files"]);
        assert!(ok, "fixture index is unreadable: {text}");

        let repo = git2::Repository::open(dir.path()).unwrap();
        let delivery = repo
            .find_reference("refs/heads/side")
            .unwrap()
            .target()
            .unwrap();
        repo.find_reference("refs/heads/main")
            .unwrap()
            .set_target(delivery, "test: land")
            .unwrap();

        sync(&repo, delivery).unwrap();

        // Read before any git call: `git status` rewrites the index and drops
        // both extensions itself.
        let bytes = std::fs::read(&index).unwrap();
        assert!(!contains(&bytes, b"FSMN"), "FSMN survived the sync");
        assert!(!contains(&bytes, b"ZZZZ"), "ZZZZ survived the sync");
        let (ok, text) = git_output(dir.path(), &["ls-files"]);
        assert!(ok, "git ls-files failed after sync: {text}");
        let (ok, text) = git_output(dir.path(), &["status", "--porcelain"]);
        assert!(ok, "git status failed after sync: {text}");
        assert_eq!(text, "");
    }

    /// The rewrite changes no entry: cached stat data, mode, object id, the
    /// assume-unchanged and skip-worktree bits, the on-disk version and the
    /// file's own mtime all survive.
    #[test]
    fn rewriting_the_index_keeps_every_entry_the_version_and_the_mtime() {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        std::fs::create_dir(dir.path().join("d")).unwrap();
        for name in ["plain", "assumed", "skipped", "d/nested"] {
            std::fs::write(dir.path().join(name), "x\n").unwrap();
        }
        std::fs::write(dir.path().join("run"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(
            dir.path().join("run"),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        std::os::unix::fs::symlink("plain", dir.path().join("link")).unwrap();
        git_fixture(dir.path(), &["add", "."]);
        git_fixture(dir.path(), &["update-index", "--index-version", "4"]);
        git_fixture(
            dir.path(),
            &["update-index", "--assume-unchanged", "assumed"],
        );
        git_fixture(dir.path(), &["update-index", "--skip-worktree", "skipped"]);
        let index = dir.path().join(".git/index");
        let mtime = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&index)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        let listing = || {
            let (ok, text) =
                git_output(dir.path(), &["ls-files", "--stage", "--debug", "-t", "-v"]);
            assert!(ok, "{text}");
            text
        };
        let before = listing();

        let repo = git2::Repository::open(dir.path()).unwrap();
        drop_unparsed_index_extensions(&repo).unwrap();

        assert_eq!(
            std::fs::metadata(&index).unwrap().modified().unwrap(),
            mtime
        );
        assert_eq!(std::fs::read(&index).unwrap()[4..8], 4u32.to_be_bytes());
        assert_eq!(listing(), before);
    }

    /// A rewrite that cannot finish leaves the index file as it was.
    #[test]
    fn a_failed_index_rewrite_leaves_the_file_as_it_was() {
        let (dir, _c1, _c2) = build_with_pending_delivery();
        let index = dir.path().join(".git/index");
        append_index_extensions(&index, &[(b"ZZZZ", b"opaque".to_vec())]);
        let before = std::fs::read(&index).unwrap();
        std::fs::write(dir.path().join(".git/index.lock"), "").unwrap();

        let repo = git2::Repository::open(dir.path()).unwrap();
        let reason = drop_unparsed_index_extensions(&repo).unwrap_err();

        assert!(reason.starts_with("writing the index"), "{reason}");
        assert_eq!(std::fs::read(&index).unwrap(), before);
    }

    /// The rewrite comes before the checkout: one that fails leaves the working
    /// tree and the index as the sync found them.
    #[test]
    fn sync_stops_before_the_checkout_when_the_index_cannot_be_rewritten() {
        let (dir, _c1, c2) = build_with_pending_delivery();
        let repo = git2::Repository::open(dir.path()).unwrap();
        repo.find_reference("refs/heads/main")
            .unwrap()
            .set_target(c2, "test: land")
            .unwrap();
        let index = dir.path().join(".git/index");
        let before = std::fs::read(&index).unwrap();
        std::fs::write(dir.path().join(".git/index.lock"), "").unwrap();

        let err = sync(&repo, c2).unwrap_err();

        let MergeError::CheckoutSyncFailed { reason } = err else {
            panic!("expected CheckoutSyncFailed, got {err:?}");
        };
        assert!(reason.starts_with("writing the index"), "{reason}");
        assert!(dir.path().join("a.txt").exists(), "a.txt was deleted");
        assert_eq!(std::fs::read(&index).unwrap(), before);
    }

    /// A trunk with an empty tree can be clean with no index file at all.
    #[test]
    fn sync_succeeds_when_there_is_no_index_file() {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "c1 #1"],
        );
        git_fixture(dir.path(), &["checkout", "-q", "-b", "side"]);
        std::fs::write(dir.path().join("c.txt"), "C\n").unwrap();
        git_fixture(dir.path(), &["add", "c.txt"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "c2 #1"]);
        git_fixture(dir.path(), &["checkout", "-q", "main"]);
        let index = dir.path().join(".git/index");
        match std::fs::remove_file(&index) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("{e}"),
            _ => {}
        }

        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(crate::support::is_clean(&repo).unwrap(), "control: clean");
        let delivery = repo
            .find_reference("refs/heads/side")
            .unwrap()
            .target()
            .unwrap();
        repo.find_reference("refs/heads/main")
            .unwrap()
            .set_target(delivery, "test: land")
            .unwrap();
        assert!(!index.exists(), "control: no index file before the sync");

        sync(&repo, delivery).unwrap();

        assert!(dir.path().join("c.txt").exists(), "c.txt must be created");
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
