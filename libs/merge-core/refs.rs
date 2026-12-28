//! R5, R14, R16 — every operator-supplied branch name is resolved by
//! **selecting from the repository's own `refs/heads/` enumeration**, never
//! by a point lookup of the operator's string.
//!
//! ⛔ **The trap this module exists for, measured directly against `git2`
//! 0.21 on this volume (APFS, case-insensitive/case-preserving) — R40
//! probe (g):** `Repository::find_reference("refs/heads/MAIN")` succeeds
//! when only `refs/heads/main` exists (the filesystem folds the path
//! lookup), and the returned `Reference::name()` echoes back the REQUESTED
//! string `"refs/heads/MAIN"` verbatim — it is not the on-disk name, so
//! comparing a point lookup's reported name against the request is a
//! self-satisfying check (identity-on-a-hit, failing at one remove).
//! `Repository::references_glob("refs/heads/*")`, by contrast, enumerates
//! the CANONICAL stored names — confirmed the same way plain `git` shows it
//! on this volume: `git rev-parse refs/heads/MAIN` folds and prints `main`'s
//! SHA, `git for-each-ref refs/heads/MAIN` prints nothing. [`resolve_branch`]
//! and [`resolve_trunk`] therefore never call `find_reference` with an
//! operator-shaped path; they select a name that already exists in the
//! enumeration by byte equality, then look up that exact (now-guaranteed
//! byte-identical) name — a lookup that cannot fold anything, because
//! nothing about it depends on the operator's casing anymore.
//!
//! F13/R5: the result is a [`ResolvedRef`], constructible only by that
//! selection. No public constructor takes a string — a raw operator string
//! is not a thing any guard, conditional write, or report line in this
//! crate can compare against; the type simply does not exist until the
//! repository's own enumeration has vouched for the name.

use crate::error::{MergeError, op_err};

/// ⛔ 5039 LOW — every `refs/heads/<trunk>` string in this crate is built
/// from this constant (`format!("refs/heads/{TRUNK}")`), never a second
/// hardcoded `"refs/heads/main"` literal — three call sites carried their
/// own copy before this pass, one source of truth after it.
pub const TRUNK: &str = "main";

/// A branch identity resolved by selecting a name out of the repository's
/// own `refs/heads/` enumeration — never by asking a point lookup what it
/// found. Carries the canonical full ref name **as the enumeration reports
/// it** and the object id it resolved to at that moment.
///
/// Constructible only by [`resolve_branch`], [`resolve_trunk`], or (within
/// this crate) [`resolve_head_target`] — there is no `From<&str>` and no
/// public field, so a call site cannot smuggle an unvalidated string in
/// where this type is expected; the guard becomes a type error rather than
/// a review question.
#[derive(Debug, Clone)]
pub struct ResolvedRef {
    full_name: String,
    target: git2::Oid,
}

impl ResolvedRef {
    /// The canonical `refs/heads/...` name, exactly as the repository's own
    /// enumeration reported it — never the operator's original string.
    #[must_use]
    pub fn full_name(&self) -> &str {
        &self.full_name
    }

    /// [`Self::full_name`] with the `refs/heads/` prefix stripped — R34/R35
    /// print this, never the operator's `--branch` argument (F13).
    #[must_use]
    pub fn short_name(&self) -> &str {
        self.full_name
            .strip_prefix("refs/heads/")
            .unwrap_or(&self.full_name)
    }

    #[must_use]
    pub fn target(&self) -> git2::Oid {
        self.target
    }

    /// `true` if this identity's canonical name is the trunk, byte for
    /// byte. Every trunk-identity guard in this crate (R16, R36) is a call
    /// to this method on a [`ResolvedRef`] — never a string compare against
    /// [`TRUNK`] or the operator's argument.
    #[must_use]
    pub fn is_trunk(&self) -> bool {
        self.full_name == format!("refs/heads/{TRUNK}")
    }

    /// Identity comparison: `true` only if both resolutions selected the
    /// SAME canonical name. Deliberately not `PartialEq` and deliberately
    /// not comparing `target` — two resolutions of the same branch taken at
    /// different moments (e.g. HEAD's target vs. a freshly re-resolved
    /// branch) can disagree on `target` after a concurrent commit while
    /// still naming the identical ref, and a same-ref guard must still
    /// fire.
    #[must_use]
    pub fn names_same_ref(&self, other: &Self) -> bool {
        self.full_name == other.full_name
    }
}

/// Selects `requested` (a full `refs/heads/...` path) out of the
/// repository's own enumeration by byte equality — the one primitive every
/// resolution in this crate goes through. Returns `Ok(None)` when no
/// enumerated name matches; never falls back to a tag, a remote-tracking
/// ref, an object-id prefix, or a case-folded point lookup.
fn select_from_enumeration(
    repo: &git2::Repository,
    requested: &str,
) -> Result<Option<ResolvedRef>, MergeError> {
    let refs = repo
        .references_glob("refs/heads/*")
        .map_err(op_err("enumerating local branches"))?;
    for reference in refs {
        let reference = reference.map_err(op_err("reading a local branch reference"))?;
        let name = reference
            .name()
            .map_err(|_source| MergeError::OperationalFailure {
                context: "a local branch ref name is not valid UTF-8".to_string(),
                source: Box::new(std::io::Error::other("non-UTF-8 local branch ref name")),
            })?;
        if name != requested {
            continue;
        }
        let target = reference
            .target()
            .ok_or_else(|| MergeError::OperationalFailure {
                context: format!("'{name}' is a symbolic ref, not a direct one"),
                source: Box::new(std::io::Error::other("unexpected symbolic branch ref")),
            })?;
        return Ok(Some(ResolvedRef {
            full_name: name.to_string(),
            target,
        }));
    }
    Ok(None)
}

/// Resolves the trunk, `refs/heads/main`. Never reads `init.defaultBranch`,
/// the primary checkout's HEAD, or any option — F6/R14 forbid every other
/// candidate.
pub fn resolve_trunk(repo: &git2::Repository) -> Result<ResolvedRef, MergeError> {
    select_from_enumeration(repo, &format!("refs/heads/{TRUNK}"))?.ok_or_else(|| {
        MergeError::TrunkMissing {
            repo: repo.path().to_path_buf(),
            truth: None,
        }
    })
}

/// Resolves `--branch <name>` per R5 — R16's `branch-is-trunk` refusal is
/// evaluated on the RESOLVED identity's canonical name, never on the
/// operator's string, and `branch-not-found` is whatever the enumeration
/// does not contain, regardless of what a point lookup of that string would
/// have returned (this is what makes `--branch MAIN` on a case-insensitive
/// filesystem `branch-not-found`, not a silent resolution to `main`).
pub fn resolve_branch(repo: &git2::Repository, name: &str) -> Result<ResolvedRef, MergeError> {
    let requested = format!("refs/heads/{name}");
    let resolved =
        select_from_enumeration(repo, &requested)?.ok_or_else(|| MergeError::BranchNotFound {
            name: name.to_string(),
        })?;
    if resolved.is_trunk() {
        return Err(MergeError::BranchIsTrunk);
    }
    Ok(resolved)
}

/// `true` if `ancestor` is an ancestor of (or equal to) `descendant`.
pub(crate) fn is_ancestor(
    repo: &git2::Repository,
    ancestor: git2::Oid,
    descendant: git2::Oid,
) -> Result<bool, MergeError> {
    if ancestor == descendant {
        return Ok(true);
    }
    repo.graph_descendant_of(descendant, ancestor)
        .map_err(op_err("computing ancestry"))
}

/// The number of commits reachable from `ahead_of` but not from `base` —
/// `git rev-list --count base..ahead_of`.
pub(crate) fn count_ahead(
    repo: &git2::Repository,
    base: git2::Oid,
    ahead_of: git2::Oid,
) -> Result<usize, MergeError> {
    let (ahead, _behind) = repo
        .graph_ahead_behind(ahead_of, base)
        .map_err(op_err("counting commits ahead"))?;
    Ok(ahead)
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

    fn git_out(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).trim().to_string()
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

    /// ⛔ R40 probe (a), pinned as a regression test: a tag that shadows a
    /// branch must resolve to the BRANCH via `resolve_branch`, never the tag.
    #[test]
    fn shadowing_tag_does_not_win_over_the_branch() {
        let dir = init_repo();
        git_fixture(dir.path(), &["branch", "feat"]);
        git_fixture(dir.path(), &["checkout", "-q", "feat"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "feat work #1"],
        );
        git_fixture(dir.path(), &["checkout", "-q", "main"]);
        let branch_tip = git_out(dir.path(), &["rev-parse", "refs/heads/feat"]);
        git_fixture(dir.path(), &["tag", "feat", "main"]);
        let tag_tip = git_out(dir.path(), &["rev-parse", "refs/tags/feat"]);
        assert_ne!(
            branch_tip, tag_tip,
            "fixture sanity: tag and branch must differ"
        );

        let repo = git2::Repository::open(dir.path()).unwrap();
        let resolved = resolve_branch(&repo, "feat").unwrap();
        assert_eq!(resolved.target().to_string(), branch_tip);
        assert_eq!(resolved.full_name(), "refs/heads/feat");
    }

    #[test]
    fn branch_main_is_branch_is_trunk() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(matches!(
            resolve_branch(&repo, "main"),
            Err(MergeError::BranchIsTrunk)
        ));
    }

    #[test]
    fn unknown_name_is_branch_not_found_even_with_a_shadowing_tag() {
        let dir = init_repo();
        git_fixture(dir.path(), &["tag", "nope", "main"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = resolve_branch(&repo, "nope").unwrap_err();
        assert!(matches!(err, MergeError::BranchNotFound { ref name } if name == "nope"));
    }

    /// R5/R16, revision 2 — ⛔ measured 2026-09-07 with plain `git` on this
    /// volume (APFS, case-insensitive/case-preserving): `git rev-parse
    /// refs/heads/MAIN` folds and prints `main`'s SHA, `git for-each-ref
    /// refs/heads/MAIN` prints nothing. Only a fixture actually run on a
    /// case-insensitive filesystem exercises the fold this test is for —
    /// asserted as a precondition (R5's own AC) so a run on a case-sensitive
    /// filesystem reports `inconclusive:` rather than a vacuous pass. Linux
    /// ignores it, and the CI job `case-insensitive (macos)` runs it (R5).
    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
    fn case_variant_of_trunk_is_branch_not_found_never_branch_is_trunk() {
        let dir = init_repo();
        let a = dir.path().join("a");
        std::fs::write(&a, b"x").unwrap();
        let folds = dir.path().join("A").exists();
        if !folds {
            panic!(
                "inconclusive: this filesystem is case-sensitive ({:?} does not fold to 'a'), so the \
                 case-variant regime this test covers did not run. R5's own AC requires \
                 this SHALL fail rather than pass vacuously; run on a case-insensitive \
                 filesystem (e.g. macOS default APFS), not docker/testbed (Linux)",
                dir.path().join("A")
            );
        }
        let repo = git2::Repository::open(dir.path()).unwrap();
        let err = resolve_branch(&repo, "MAIN").unwrap_err();
        assert!(
            matches!(err, MergeError::BranchNotFound { ref name } if name == "MAIN"),
            "{err:?}"
        );
        // The trunk itself, and its reflog, must be untouched by a refusal
        // that never wrote anything.
        let main_tip = git_out(dir.path(), &["rev-parse", "refs/heads/main"]);
        assert!(!main_tip.is_empty());
        assert!(!git_out(dir.path(), &["reflog", "show", "main"]).is_empty());
    }

    /// R5's own probe (g), recorded here as a regression test: the same
    /// case-insensitive fold that defeats a point lookup must NOT defeat
    /// selection from the enumeration — `references_glob` reports the
    /// canonical stored name (`main`), never the requested one (`MAIN`),
    /// so a byte-equality selection against the requested full path
    /// correctly reports no match.
    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a case-insensitive filesystem")]
    fn enumeration_reports_the_canonical_name_not_the_requested_one() {
        let dir = init_repo();
        let a = dir.path().join("a");
        std::fs::write(&a, b"x").unwrap();
        if !dir.path().join("A").exists() {
            panic!(
                "inconclusive: this filesystem is case-sensitive, so the case-variant regime this test \
                 covers did not run. Run on a case-insensitive filesystem (e.g. macOS \
                 default APFS), not docker/testbed (Linux)"
            );
        }
        let repo = git2::Repository::open(dir.path()).unwrap();
        let names: Vec<String> = repo
            .references_glob("refs/heads/*")
            .unwrap()
            .map(|r| r.unwrap().name().unwrap().to_string())
            .collect();
        assert_eq!(names, vec!["refs/heads/main".to_string()]);
    }

    #[test]
    fn trunk_missing_when_no_main_branch_exists() {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "trunk"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(matches!(
            resolve_trunk(&repo),
            Err(MergeError::TrunkMissing { .. })
        ));
    }

    #[test]
    fn init_default_branch_config_is_never_consulted() {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "trunk"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(dir.path(), &["config", "init.defaultBranch", "trunk"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        assert!(matches!(
            resolve_trunk(&repo),
            Err(MergeError::TrunkMissing { .. })
        ));
    }

    #[test]
    fn is_ancestor_true_for_equal_and_true_ancestor() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        let c1 = resolve_trunk(&repo).unwrap().target();
        assert!(is_ancestor(&repo, c1, c1).unwrap());

        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "c2 #1"],
        );
        let c2 = resolve_trunk(&repo).unwrap().target();
        assert!(is_ancestor(&repo, c1, c2).unwrap());
        assert!(!is_ancestor(&repo, c2, c1).unwrap());
    }

    #[test]
    fn count_ahead_counts_only_the_new_side() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = resolve_trunk(&repo).unwrap().target();
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "c2 #1"],
        );
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "c3 #1"],
        );
        let tip = resolve_trunk(&repo).unwrap().target();
        assert_eq!(count_ahead(&repo, base, tip).unwrap(), 2);
    }

    /// R5's `names_same_ref` identity check: same canonical name compares
    /// equal even when `target` has since diverged; a different name never
    /// compares equal even at the identical commit.
    #[test]
    fn names_same_ref_compares_identity_not_target() {
        let dir = init_repo();
        let repo = git2::Repository::open(dir.path()).unwrap();
        let main_now = resolve_trunk(&repo).unwrap();
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "c2 #1"],
        );
        let main_later = resolve_trunk(&repo).unwrap();
        assert_ne!(main_now.target(), main_later.target());
        assert!(main_now.names_same_ref(&main_later));

        git_fixture(dir.path(), &["branch", "feat", "main"]);
        let feat = resolve_branch(&repo, "feat").unwrap();
        assert_eq!(feat.target(), main_later.target());
        assert!(!feat.names_same_ref(&main_later));
    }
}

/// R5's own AC: the resolved-branch identity cannot be constructed from a
/// string literal outside the resolution step in this module — there is no
/// `From<&str>`, no public field, and no other constructor.
///
/// ⛔ 5039 M4 — this `compile_fail` had no positive control, so a green
/// `cargo test` could not say WHY it passed: it would fail identically if
/// `refs` were made private, `ResolvedRef` renamed, or the crate itself
/// renamed, none of which is the property being asserted. Paired below
/// with a `no_run` block exercising the SAME path/module/type/function
/// signature this negative depends on (P-CheckCoversTheClaim's positive-
/// control rule) — a rename or move anywhere along that path now turns
/// BOTH doc-tests red instead of leaving the negative's pass unexplained.
///
/// ```compile_fail
/// let _ = merge_core::refs::ResolvedRef::from("refs/heads/main");
/// ```
///
/// Positive control — the real, public construction path this negative's
/// absence depends on staying reachable (`no_run`: typechecked, never
/// executed, so no live repository is needed):
///
/// ```no_run
/// let repo = git2::Repository::open(".").unwrap();
/// let resolved = merge_core::refs::resolve_branch(&repo, "feat").unwrap();
/// let _name: &str = resolved.full_name();
/// ```
///
/// A second, INDEPENDENT negative: field privacy, not the missing
/// `From<&str>` impl, is what blocks a struct-literal construction — the
/// two are different escape routes and a fix to one does not imply the
/// other stays closed.
///
/// ```compile_fail
/// let _ = merge_core::refs::ResolvedRef {
///     full_name: "refs/heads/main".to_string(),
///     target: git2::Oid::ZERO_SHA1,
/// };
/// ```
#[cfg(doctest)]
struct ResolvedRefHasNoStringConstructor;
