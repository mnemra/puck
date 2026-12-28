//! R36–R38 — `delete-branch`'s predicate and destructive steps. A separate
//! entry point, never an automatic tail of `land` (F9) — a worktree lives
//! as long as the WORK, not the change.
//!
//! ⭐ **R36, revision 3 (`#3704`) — the `landed` conjunct gained a fallback.**
//! The exact ancestry test ([`refs::is_ancestor`]) is unchanged and never
//! skipped; ONLY when it answers no does [`predicate`] call
//! [`crate::patch_equivalence::classify`] (R42) — every commit in
//! `main..<branch>` classified `Landed`, `Unlanded`, or `WhitespaceDiffers`
//! against `main`'s own commits by patch-id, confirmed per pair (R42 (e)).
//! [`LandedBy`] records which conjunct proved it, carried through
//! [`DeleteReceipt`]/[`DeleteOutcome`] to the CLI's exit-0 `landed-by:`
//! stderr line — R37's conditional delete is UNCHANGED by the fallback,
//! since it keys on the captured object id either way, never on how
//! "landed" was established.
//!
//! ⛔ **R37, revision 2 — the destructive delete is CONDITIONAL, keyed on
//! the identity R36 returned, never re-resolved.** Measured (5035 C2): a
//! commit interposed between [`predicate`] and [`execute`] used to be
//! destroyed silently — `execute` re-resolved `refs/heads/<branch>` fresh
//! and deleted whatever it found, discarding the interposed commit with no
//! reflog on either limb, while the printed `recover:` named the STALE tip
//! `predicate` had captured. [`execute`] now locks the ref via a
//! `git2::Transaction` (R40 probe (f): the library has no
//! `reference_matching`-style CAS for a delete, so this crate provides one
//! itself, atomically, rather than a re-read-then-hope race), reads it
//! while the lock is held, and refuses (`BranchDeleteFailed`, exit 4 — the
//! worktree step has already completed by this point, so that framing
//! stays honest) unless it still holds exactly [`DeleteReceipt`]'s
//! captured object id. This is the same compare-and-swap discipline
//! [`crate::land::fast_forward_main`] already applies to the trunk.
//!
//! ⛔ **5039 H1 — on a refusal the branch SURVIVES, `BranchDeleteFailed`
//! now carries the ref's CURRENT value alongside the captured `tip`, and
//! the CLI's `recover:` line branches on it.** A `current: None` printed a
//! `branch <name> <tip>` recreate — correct, because a competing process
//! genuinely deleted the ref. A `current: Some(_)` used to print the
//! IDENTICAL recreate command against a branch that never left: run
//! verbatim it errors "already exists", and the retry an operator reaches
//! for next (`git branch -f`) silently discards whatever the branch's real
//! current value is. The CLI now prints a worktree re-attach instead in
//! that case (`git worktree add <path> <branch>`), never a recreate.
//!
//! ⚠ **Spec-silent gap, flagged rather than resolved here:** when
//! [`DeleteReceipt::worktree`] is `None` (no worktree ever existed to
//! remove) and the conditional delete below still refuses, NOTHING was
//! modified — R6 pins that shape to exit 1, not exit 4 — but R37's
//! exit-4 clause is the only place `BranchDeleteFailed` is defined and it
//! is conditioned on "a failure AFTER the worktree was removed", which
//! this path never satisfies. Reusing `BranchDeleteFailed` here keeps the
//! reason-id/exit-code table closed (R7) rather than adding a variant no
//! requirement names; the exit code this shape actually reports is 4,
//! which is an open question for `docs/specs/puck-merge.md`, not a defect
//! this pass silently papered over.

use std::path::PathBuf;

use crate::content::{self, CommitsNote, NotLandedReport, Scope, Tip};
use crate::error::{BranchSubject, MergeError, RemoveFailure, RemoveSubject, op_err};
use crate::memory::MemoryCarried;
use crate::patch_equivalence::{self, Classification, Outcome};
use crate::refs::{self, ResolvedRef};
use crate::support;
use crate::worktree::{self, Location, ResolvedWorktree, Verb};

/// Which R36 tier proved `branch` landed — R36's own exit-0 stderr line
/// (`landed-by:`) and R30's differing recovery-trail bound both key on
/// this. Carried on [`DeleteReceipt`] from [`predicate`] through to
/// [`DeleteOutcome`] so the CLI layer prints it only once the destructive
/// steps in [`execute`] actually succeeded (R36: "on exit 0").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandedBy {
    /// `branch`'s tip is an ancestor of `main` — the exact test, unchanged
    /// from revision 2 and never skipped.
    Ancestry,
    /// The R42 fallback, carrying the branch-side commit count every one
    /// of which classified `Landed` — `<M>` in
    /// `landed-by: patch-equivalence <M>`.
    PatchEquivalence(usize),
    /// R45 (revision 5): every entry of the branch's committed population is
    /// on `main`; carries `<F>`, that population's size (`0` where the
    /// commits net to no change, and in the no-commit case).
    Content(usize),
}

impl LandedBy {
    /// The exact stderr line R36 mandates on exit 0 — no prefix, no
    /// trailing newline.
    #[must_use]
    pub fn stderr_line(self) -> String {
        match self {
            Self::Ancestry => "landed-by: ancestry".to_string(),
            Self::PatchEquivalence(m) => format!("landed-by: patch-equivalence {m}"),
            Self::Content(f) => format!("landed-by: content {f}"),
        }
    }
}

/// What `delete_branch` actually did — R35's report fields.
#[derive(Debug)]
pub struct DeleteOutcome {
    pub tip: git2::Oid,
    /// The resolved identity's canonical short name (F13) — R35's
    /// `deleted:` line prints this, never the operator's `--branch` string.
    pub branch: String,
    /// The removed worktree's path, if the branch had one.
    pub removed_worktree: Option<PathBuf>,
    /// What proved the removal safe — the CLI prints it as R36/R46's exit-0
    /// stderr lines (`landed-by:`, `working-tree:`, `ignored-removed:`).
    pub evidence: Evidence,
}

/// What R36's landed tiers and R45 (b) established, carried from the
/// predicate to the exit-0 report. Printed only once the destructive steps
/// succeeded (R36: "on exit 0").
#[derive(Debug, Clone)]
pub struct Evidence {
    /// Which tier proved the commits landed.
    pub landed_by: LandedBy,
    /// `<K>`: the size of the working-tree population, every entry of which
    /// is on `main`. `0` prints no `working-tree:` line.
    pub working_tree: usize,
    /// R46: each `!` row R45 (b) placed outside the population, as git
    /// prints it, read before any destructive step.
    pub ignored_removed: Vec<String>,
}

impl Evidence {
    /// R36/R46's exit-0 stderr lines, in order: `landed-by:`, then
    /// `working-tree:` where the population was non-empty, then
    /// `ignored-removed:` where the removal took ignored content.
    #[must_use]
    pub fn stderr_lines(&self) -> Vec<String> {
        let mut lines = vec![self.landed_by.stderr_line()];
        if self.working_tree > 0 {
            lines.push(format!(
                "working-tree: {} uncommitted entries on main",
                self.working_tree
            ));
        }
        if !self.ignored_removed.is_empty() {
            lines.push(format!(
                "ignored-removed: {}",
                self.ignored_removed.join(" ")
            ));
        }
        lines
    }
}

/// Everything R37's destructive steps need, captured by [`predicate`] with
/// no mutation performed — the library-boundary seam §6 requires between
/// "the delete predicate" and "the destructive steps that follow it".
#[derive(Debug)]
pub struct DeleteReceipt {
    branch: ResolvedRef,
    worktree: Option<PathBuf>,
    evidence: Evidence,
}

impl DeleteReceipt {
    /// The linked worktree [`execute`] will remove, as [`worktree::locate`]
    /// found it by BRANCH, or `None` when the branch has no worktree. A caller
    /// that probed a worktree of its own choosing compares this against it, so
    /// the identity its guards ran on is the identity the destroyer acts on
    /// (`puck home delete`, #3902).
    #[must_use]
    pub fn worktree(&self) -> Option<&std::path::Path> {
        self.worktree.as_deref()
    }
}

/// Evaluates every R36 predicate, in order, before any destructive step:
/// `main` exists, the branch resolves and isn't `main`, the branch isn't
/// the primary's own `HEAD`, where a linked worktree holds it its
/// registration-state guards (R47), then **landed** — the branch is an
/// ancestor of `main`, OR (R42) every commit in `main..<branch>` is
/// patch-equivalent to one on `main`, OR (R45 (a)) every entry of its
/// committed population is on `main` — together with, where the worktree
/// exists, every entry of its working-tree population (R45 (b)). Performs no
/// mutation; [`execute`] is the only function that does.
///
/// ⚠ **This does not carry the agent-memory store.** puck-merge R48 puts the
/// carry (`memory_carry::carry` in `cmd/puck`) after this predicate answered
/// landed and before [`execute`], so a refusal here modifies nothing (R6,
/// exit 1) and a destructive step never runs on an uncarried file. [`execute`]
/// takes the carry's [`MemoryCarried`] proof, which only R21's check (or
/// `memory::no_worktree_proof`) makes, so the order is a type, not a
/// convention.
///
/// # Errors
///
/// See the individual [`MergeError`] variants R36 names.
pub fn predicate(repo: &git2::Repository, branch: &str) -> Result<DeleteReceipt, MergeError> {
    let main = refs::resolve_trunk(repo)?;
    let branch = refs::resolve_branch(repo, branch)?;

    // Located ONCE (5039 LOW): a second `worktree::locate` call to re-ask
    // "where is this checked out" after the primary check below already
    // answered it would carry a `Location::Primary` arm the early return
    // makes unreachable — dead code the compiler cannot see is dead,
    // because it has no way to know the two calls observe the same repo
    // state.
    let worktree = match worktree::locate(repo, &branch)? {
        Location::Primary => {
            return Err(MergeError::BranchCheckedOutInPrimary {
                repo: repo
                    .workdir()
                    .map(std::path::Path::to_path_buf)
                    .unwrap_or_default(),
                branch: branch.short_name().to_string(),
            });
        }
        Location::Linked(path) => Some(path),
        // R36, revision 5: git lists a worktree mid-rebase as holding the
        // branch while its HEAD is detached, so `delete-branch` (and only
        // it — R19's `land` discovery is unchanged) also finds the
        // registration whose `rebase-*/head-name` names this branch; the
        // state guards below then refuse it.
        Location::None => worktree::locate_rebasing(repo, branch.full_name())?,
    };

    // R36's worktree-state guards, before anything is classified: a state the
    // tool will not destroy is not a question about content.
    if let Some(path) = &worktree {
        let resolved = worktree::resolve(repo, path)?;
        worktree::state_guards(repo, &resolved, Verb::DeleteBranch)?;
    }

    let tip = Tip::from_branch(&branch);
    let evidence = prove_landed(
        repo,
        &main,
        Some(&tip),
        worktree.as_deref(),
        &Target::Branch(branch.short_name().to_string()),
    )?;

    Ok(DeleteReceipt {
        branch,
        worktree,
        evidence,
    })
}

/// Whose refusal the content report belongs to.
enum Target {
    Branch(String),
    Worktree(PathBuf),
}

impl Target {
    fn refuse(self_: &Self, report: NotLandedReport) -> MergeError {
        match self_ {
            Self::Branch(branch) => MergeError::BranchNotLanded {
                branch: branch.clone(),
                report: Box::new(report),
            },
            Self::Worktree(path) => MergeError::WorktreeNotLanded {
                path: path.clone(),
                report: Box::new(report),
            },
        }
    }
}

/// R36's three landed tiers, shared by both verbs: ancestry, then R42 over
/// `main..<tip>`, then R45 (a) — together with R45 (b) over the working tree
/// whenever there is one, the two populations evaluated in one pass so one
/// refusal names every entry that is not on `main`. `tip` is `None` only in
/// R47's no-commit case: no ancestry, no R42, an empty committed population,
/// and `landed-by: content 0`.
///
/// R42 (f), M1 (`#3704` round 3, Warden): `classify` itself refuses
/// `OperationalFailure` when `main..<branch>` is empty, so a vacuous
/// `0 of 0` never reaches a caller.
fn prove_landed(
    repo: &git2::Repository,
    main: &ResolvedRef,
    tip: Option<&Tip>,
    worktree: Option<&std::path::Path>,
    target: &Target,
) -> Result<Evidence, MergeError> {
    let mut exact: Option<LandedBy> = None;
    let mut note: Option<CommitsNote> = None;
    if let Some(tip) = tip {
        if refs::is_ancestor(repo, tip.oid(), main.target())? {
            exact = Some(LandedBy::Ancestry);
        } else {
            match patch_equivalence::classify_tip(repo, main, tip)? {
                Outcome::Classified(classified) => {
                    let non_landed: Vec<(Classification, git2::Oid)> = classified
                        .iter()
                        .filter(|c| c.classification != Classification::Landed)
                        .map(|c| (c.classification, c.commit))
                        .collect();
                    if non_landed.is_empty() {
                        exact = Some(LandedBy::PatchEquivalence(classified.len()));
                    }
                    note = Some(CommitsNote::Classified {
                        label: tip.label().to_string(),
                        total: classified.len(),
                        non_landed,
                    });
                }
                Outcome::MergeInRange(shas) => note = Some(CommitsNote::MergeInRange { shas }),
                Outcome::NoMergeBase => {}
            }
        }
    }
    let committed = exact.is_none() && tip.is_some();
    let content = content::classify(repo, main, tip, worktree, Scope { committed })?;
    let not_on_main = content.not_on_main();
    if !not_on_main.is_empty() {
        return Err(Target::refuse(
            target,
            NotLandedReport {
                total: content.total(),
                entries: not_on_main,
                commits: note,
            },
        ));
    }
    Ok(Evidence {
        landed_by: exact.unwrap_or(LandedBy::Content(content.committed.len())),
        working_tree: content.working_tree.len(),
        ignored_removed: content.outside,
    })
}

/// R37's destructive steps, run only after [`predicate`] returned a
/// receipt: remove the linked worktree if the receipt names one — the
/// directory first, then the registration, each read back (tool code, shared
/// with `delete-worktree`; never libgit2's prune, #4311) — then
/// CONDITIONALLY delete `refs/heads/<branch>` — refusing if the ref no longer holds the object id [`predicate`]
/// proved landed. **Any** failure to complete the branch-ref deletion —
/// the CAS mismatch included, and the ref having gone missing entirely
/// underneath this call — is reported as [`MergeError::BranchDeleteFailed`],
/// because R37 makes exit 4 the outcome for a branch-delete failure "after
/// the worktree was removed" with no exception for why the delete itself
/// failed; the worktree removal is not undone on this path.
///
/// # Errors
///
/// [`MergeError::BranchDeleteFailed`] as above; an [`MergeError`] mapping a
/// worktree-removal failure otherwise.
pub fn execute(
    repo: &git2::Repository,
    receipt: &DeleteReceipt,
    proof: MemoryCarried,
) -> Result<DeleteOutcome, MergeError> {
    require_proof(repo, &proof, receipt.worktree(), None)?;
    execute_with(
        repo,
        receipt,
        worktree::remove_worktree_directory,
        worktree::remove_tree,
    )
}

/// R35: refuses, before any guard and any removal, a proof that was not made
/// for this removal. The proof must record the receipt's worktree (or none, for
/// a receipt that names none), the repository's own primary checkout when it
/// records a worktree, and `policy` — the no-commit tree a worktree receipt
/// carries, `None` for a branch receipt. Paths are compared canonicalised: the
/// carry is given `puck home delete`'s canonical target but the merge verbs
/// give it the receipt's own path.
///
/// # Errors
///
/// Exit 3 `operational-failure`, with nothing modified.
fn require_proof(
    repo: &git2::Repository,
    proof: &MemoryCarried,
    worktree: Option<&std::path::Path>,
    policy: Option<git2::Oid>,
) -> Result<(), MergeError> {
    let refuse = |what: &str| MergeError::OperationalFailure {
        context: "checking the agent-memory carry's proof against the removal".to_string(),
        source: Box::new(std::io::Error::other(format!(
            "the proof was not made for this removal: {what} differs; nothing was removed"
        ))),
    };
    let canonical = |path: &std::path::Path| worktree::lenient_canonical(path);
    match (proof.worktree(), worktree) {
        (None, None) => {}
        (Some(carried), Some(receipt)) if canonical(carried) == canonical(receipt) => {
            let primary = crate::primary::workdir(repo)?;
            if canonical(proof.primary()) != canonical(&primary) {
                return Err(refuse("the primary checkout"));
            }
        }
        _ => return Err(refuse("the worktree")),
    }
    if proof.policy() != policy {
        return Err(refuse("the ignore policy"));
    }
    Ok(())
}

/// Where [`execute_staged`] stopped, said by type so a caller never has to
/// infer it from a reason id: the same [`MergeError`] shapes come out of the
/// guards before the first removal and out of the steps after it.
#[derive(Debug)]
pub enum ExecuteError {
    /// A guard refused before step (1): nothing was removed or modified.
    NothingModified(MergeError),
    /// Step (1) onward ran, and failed: the worktree may be partly or wholly
    /// gone.
    Started(MergeError),
}

impl ExecuteError {
    /// The underlying refusal, the stage forgotten.
    #[must_use]
    pub fn into_merge(self) -> MergeError {
        match self {
            Self::NothingModified(err) | Self::Started(err) => err,
        }
    }
}

/// [`execute`] reporting which side of the first removal a failure fell on.
/// `puck home delete` needs it: the race-only second guard pass (a lock or a
/// `.git` that changed after its own guard) is a refusal that modified
/// nothing, and a failure after step (1) is not (R6, R9).
///
/// # Errors
///
/// [`ExecuteError::NothingModified`] when a guard refused, otherwise
/// [`ExecuteError::Started`], each carrying what [`execute`] returns.
pub fn execute_staged(
    repo: &git2::Repository,
    receipt: &DeleteReceipt,
    proof: MemoryCarried,
) -> Result<DeleteOutcome, ExecuteError> {
    require_proof(repo, &proof, receipt.worktree(), None).map_err(ExecuteError::NothingModified)?;
    execute_staged_with(
        repo,
        receipt,
        worktree::remove_worktree_directory,
        worktree::remove_tree,
    )
}

/// R37's pre-removal guards for the receipt's worktree, if it names one: the
/// lock, then the target's identity (a real directory whose `.git` names the
/// registration). Run by [`execute`] immediately before step (1); exposed so
/// `puck home delete` can tell this refusal — nothing removed — from a
/// failure after the removal began (R9 step (6)).
///
/// # Errors
///
/// Exit 3 with nothing modified: [`MergeError::WorktreeLocked`] for a present
/// lock, [`MergeError::WorktreeLockUnreadable`] for one that cannot be read, or
/// [`MergeError::OperationalFailure`] for the identity guard.
pub fn guard_removal(repo: &git2::Repository, receipt: &DeleteReceipt) -> Result<(), MergeError> {
    match &receipt.worktree {
        Some(path) => guarded_registration(repo, path).map(drop),
        None => Ok(()),
    }
}

/// The registration of the worktree at `path`, after the lock and identity
/// guards pass.
fn guarded_registration(
    repo: &git2::Repository,
    path: &std::path::Path,
) -> Result<std::path::PathBuf, MergeError> {
    let name =
        worktree::name_for_path(repo, path)?.ok_or_else(|| MergeError::OperationalFailure {
            context: format!("resolving the worktree name for {}", path.display()),
            source: Box::new(std::io::Error::other("worktree not found by path")),
        })?;
    worktree::guard_lock(repo, &name, path)?;
    let registration = worktree::registration_dir(repo, &name);
    worktree::guard_target_identity(path, &registration)?;
    Ok(registration)
}

/// [`execute`] with the two removals injected, so a test drives the real
/// sequence and read-backs with a removal that fails, or that reports success
/// and leaves the entry standing (R37's library-boundary criteria) — the same
/// seam as [`execute_steps`]. Production passes
/// [`worktree::remove_worktree_directory`] and [`worktree::remove_tree`].
fn execute_with(
    repo: &git2::Repository,
    receipt: &DeleteReceipt,
    remove_directory: impl Fn(&std::path::Path) -> Result<(), String>,
    remove_registration: impl Fn(&std::path::Path) -> Result<(), String>,
) -> Result<DeleteOutcome, MergeError> {
    execute_staged_with(repo, receipt, remove_directory, remove_registration)
        .map_err(ExecuteError::into_merge)
}

/// [`execute_with`] keeping the stage: the guards are `NothingModified`,
/// everything from step (1) on is `Started`.
fn execute_staged_with(
    repo: &git2::Repository,
    receipt: &DeleteReceipt,
    remove_directory: impl Fn(&std::path::Path) -> Result<(), String>,
    remove_registration: impl Fn(&std::path::Path) -> Result<(), String>,
) -> Result<DeleteOutcome, ExecuteError> {
    let registration = match &receipt.worktree {
        Some(path) => {
            Some(guarded_registration(repo, path).map_err(ExecuteError::NothingModified)?)
        }
        None => None,
    };
    remove_and_delete(
        repo,
        receipt,
        registration,
        remove_directory,
        remove_registration,
    )
    .map_err(ExecuteError::Started)
}

/// Steps (1) to (3) of [`execute_with`], once its guards have passed;
/// `registration` is the guarded registration when the receipt names a
/// worktree.
fn remove_and_delete(
    repo: &git2::Repository,
    receipt: &DeleteReceipt,
    registration: Option<std::path::PathBuf>,
    remove_directory: impl Fn(&std::path::Path) -> Result<(), String>,
    remove_registration: impl Fn(&std::path::Path) -> Result<(), String>,
) -> Result<DeleteOutcome, MergeError> {
    let fail = |current: Option<git2::Oid>| MergeError::BranchDeleteFailed {
        path: receipt.worktree.clone(),
        branch: receipt.branch.short_name().to_string(),
        tip: receipt.branch.target(),
        current,
    };
    // A plain, lock-free read of the ref's current value — used only to
    // REPORT what happened on a path that never got as far as the CAS
    // itself (a lock failure, most plausibly R37's own black-box scenario
    // of a read-only `refs/heads/`), never as a guard: reading needs no
    // permission the failed write already lacked, so this stays reachable
    // even when the write is not.
    let read_current = || -> Option<git2::Oid> {
        repo.find_reference(receipt.branch.full_name())
            .ok()
            .and_then(|r| r.target())
    };

    // R37 steps (1) and (2): tool code, directory first, each read back.
    // libgit2's prune removes the registration first (R40 (n), #3520) and
    // cannot be told otherwise, so it is not used here.
    if let (Some(path), Some(registration)) = (&receipt.worktree, registration) {
        remove_directory_then_registration(
            path,
            &registration,
            remove_directory,
            remove_registration,
        )
        .map_err(|(failure, cause)| MergeError::WorktreeRemoveFailed {
            path: path.clone(),
            registration,
            subject: RemoveSubject::Branch(Box::new(BranchSubject {
                name: receipt.branch.short_name().to_string(),
                tip: receipt.branch.target(),
                current: read_current(),
            })),
            failure,
            cause: Some(cause.into_boxed_str()),
        })?;
    }

    // The CAS: `git2` has no `reference_matching`-style compare-and-swap
    // for a DELETE (only for a target update — R40 probe (f), measured:
    // `Reference::delete` takes no expected-value parameter), so this
    // acquires the ref's OWN lock via a transaction, reads its CURRENT
    // value while holding it (nothing else can move the ref until this
    // transaction commits or is dropped — `git2`'s own test suite confirms
    // a locked ref rejects a competing direct write with `ErrorCode::Locked`),
    // and removes it only if that value still matches what `predicate`
    // proved landed. This is a real lock, not a re-read-then-hope: no
    // window remains between the compare and the delete. Nothing
    // re-resolves the NAME here — `receipt.branch.full_name()` is the
    // identity R36 already established.
    //
    // A transaction that cannot start is a failed ref delete after both
    // removals, so it is `branch-delete-failed` (exit 4, the handler runs),
    // as a failed `lock_ref` below is; an exit-3 `op_err` here would skip the
    // handler and leave a lock `puck home` lifted unrestored. ⚠ No seam
    // reaches this arm: `Repository::transaction` is not injectable, so no
    // test drives it; it is the same mapping as `lock_ref`'s.
    let mut tx = repo.transaction().map_err(|_source| fail(read_current()))?;
    tx.lock_ref(receipt.branch.full_name())
        .map_err(|_source| fail(read_current()))?;
    let current = read_current();
    if current != Some(receipt.branch.target()) {
        // Dropping `tx` here releases the lock without touching the ref.
        return Err(fail(current));
    }
    tx.remove(receipt.branch.full_name())
        .map_err(|_source| fail(Some(receipt.branch.target())))?;
    tx.commit()
        .map_err(|_source| fail(Some(receipt.branch.target())))?;

    Ok(DeleteOutcome {
        tip: receipt.branch.target(),
        branch: receipt.branch.short_name().to_string(),
        removed_worktree: receipt.worktree.clone(),
        evidence: receipt.evidence.clone(),
    })
}

/// Runs R36's predicate followed by R37's destructive steps in one call. It
/// exists only in test builds: it carries nothing, so a production caller of it
/// would delete ignored memory with no signal and no refusal. The CLI runs
/// [`predicate`], then the agent-memory carry, then [`execute`] (puck-merge
/// R48).
///
/// # Errors
///
/// See [`predicate`] and [`execute`].
#[cfg(test)]
fn delete_branch(repo: &git2::Repository, branch: &str) -> Result<DeleteOutcome, MergeError> {
    let receipt = predicate(repo, branch)?;
    let proof = test_proof(repo, &receipt);
    execute(repo, &receipt, proof)
}

/// The proof of a passing R21 check on `worktree`'s population, where the
/// check was given `primary` and the population was fed `policy`. Made through
/// the production population and check, as a test of a removal must (R35).
#[cfg(test)]
fn proof_with(
    repo: &git2::Repository,
    primary: &std::path::Path,
    worktree: &std::path::Path,
    policy: Option<git2::Oid>,
) -> MemoryCarried {
    let population = crate::memory::population(worktree, policy.map(|tree| (repo, tree))).unwrap();
    match crate::memory::check(primary, "k", &population).unwrap() {
        crate::memory::Checked::Carried(proof) => proof,
        crate::memory::Checked::Uncarried(files) => {
            panic!("fixture holds uncarried memory: {files:?}")
        }
    }
}

/// [`proof_with`] against the repository's own primary checkout.
#[cfg(test)]
fn carried_proof(
    repo: &git2::Repository,
    worktree: &std::path::Path,
    policy: Option<git2::Oid>,
) -> MemoryCarried {
    let primary = crate::primary::workdir(repo).unwrap();
    proof_with(repo, &primary, worktree, policy)
}

/// The proof `receipt`'s removal needs: the check's for its worktree, or the
/// no-worktree proof.
#[cfg(test)]
fn test_proof(repo: &git2::Repository, receipt: &DeleteReceipt) -> MemoryCarried {
    match receipt.worktree() {
        Some(path) => carried_proof(repo, path, None),
        None => crate::memory::no_worktree_proof(receipt).unwrap(),
    }
}

/// [`test_proof`] for `delete-worktree`'s receipt, fed its no-commit policy.
#[cfg(test)]
fn worktree_proof(repo: &git2::Repository, receipt: &WorktreeReceipt) -> MemoryCarried {
    carried_proof(repo, receipt.path(), receipt.no_commit_policy())
}

// ─── R47: delete-worktree ───

/// Everything `delete-worktree`'s destructive steps need, captured by
/// [`worktree_predicate`] with no mutation performed. Keyed on the resolved
/// identity; nothing after it re-resolves the operator's string (F13).
#[derive(Debug)]
pub struct WorktreeReceipt {
    worktree: ResolvedWorktree,
    tip: Option<Tip>,
    evidence: Evidence,
    /// R47's no-commit case: the trunk's tree, whose root `.gitignore` is the
    /// ignore policy of a worktree created empty. `None` when it has a tip.
    no_commit_policy: Option<git2::Oid>,
}

impl WorktreeReceipt {
    /// The worktree [`worktree_execute`] will remove. The carry reads its
    /// agent-memory store before that, from this path.
    #[must_use]
    pub fn path(&self) -> &std::path::Path {
        self.worktree.path()
    }

    /// The trunk's tree to feed the carry's ignore question in R47's no-commit
    /// case (H1); `None` otherwise.
    #[must_use]
    pub fn no_commit_policy(&self) -> Option<git2::Oid> {
        self.no_commit_policy
    }
}

/// What `delete_worktree` did — R47's stdout fields.
#[derive(Debug)]
pub struct WorktreeOutcome {
    /// The recorded path, as `git worktree list` prints it.
    pub path: PathBuf,
    /// The detached HEAD's object id; `None` in the no-commit case.
    pub tip: Option<git2::Oid>,
    pub evidence: Evidence,
}

/// R47's evaluation order after resolution, before any destructive step:
/// `main` exists; the worktree-state guards; the lock; then **landed** —
/// R36's three tiers with the detached object id in the branch identity's
/// place. (R11/R13 topology and R4 primary are the caller's, as for
/// `delete-branch`.) Like [`predicate`], it does not carry the agent-memory
/// store: the caller does, between this and [`worktree_execute`] (R48).
///
/// # Errors
///
/// See [`MergeError`]: exit 1 `worktree-has-branch`,
/// `worktree-contains-worktree`, `worktree-not-landed`; exit 3 for a state or
/// shape the tool will not classify.
pub fn worktree_predicate(
    repo: &git2::Repository,
    worktree: ResolvedWorktree,
) -> Result<WorktreeReceipt, MergeError> {
    let main = refs::resolve_trunk(repo)?;
    worktree::state_guards(repo, &worktree, Verb::DeleteWorktree)?;
    worktree::assert_unlocked(repo, &worktree)?;
    let tip = Tip::from_detached(&worktree);
    // R47's no-commit case reads the trunk's `.gitignore` as policy; the
    // carry asks the library the same question the content walk does (H1), so
    // the tree is kept on the receipt for the caller to feed it.
    let no_commit_policy = if tip.is_none() {
        Some(
            repo.find_commit(main.target())
                .map(|c| c.tree_id())
                .map_err(op_err("loading main's tip tree"))?,
        )
    } else {
        None
    };
    let evidence = prove_landed(
        repo,
        &main,
        tip.as_ref(),
        Some(worktree.path()),
        &Target::Worktree(worktree.path().to_path_buf()),
    )?;
    Ok(WorktreeReceipt {
        worktree,
        tip,
        evidence,
        no_commit_policy,
    })
}

/// R37's steps (1) and (2) for a worktree with no ref: the directory in
/// full, read back; then the registration, read back. Tool code, directory
/// first — libgit2's prune removes the registration first (R40 (n)), which
/// would leave a directory no git command can name.
///
/// # Errors
///
/// [`MergeError::WorktreeRemoveFailed`] (exit 4) with the state the failure
/// left.
pub fn worktree_execute(
    repo: &git2::Repository,
    receipt: &WorktreeReceipt,
    proof: MemoryCarried,
) -> Result<WorktreeOutcome, MergeError> {
    require_proof(
        repo,
        &proof,
        Some(receipt.path()),
        receipt.no_commit_policy(),
    )?;
    // M1: the predicate proved a tip landed; refuse, with nothing modified,
    // if the registration's HEAD or lock changed since (the compare half of
    // `delete-branch`'s compare-and-swap).
    worktree::assert_head_unchanged(repo, &receipt.worktree)?;
    worktree::assert_unlocked(repo, &receipt.worktree)?;
    worktree::guard_target_identity(receipt.worktree.path(), receipt.worktree.registration())?;
    execute_steps(
        receipt,
        worktree::remove_worktree_directory,
        worktree::remove_tree,
    )
}

/// Steps (1) and (2) with the two removals injected, so a test drives the
/// real sequence and read-backs with a removal that fails, or that reports
/// success and leaves the entry standing (R37's library-boundary criteria).
/// Production passes [`worktree::remove_worktree_directory`] and
/// [`worktree::remove_tree`].
fn execute_steps(
    receipt: &WorktreeReceipt,
    remove_directory: impl Fn(&std::path::Path) -> Result<(), String>,
    remove_registration: impl Fn(&std::path::Path) -> Result<(), String>,
) -> Result<WorktreeOutcome, MergeError> {
    let wt = &receipt.worktree;
    let tip = receipt.tip.as_ref().map(Tip::oid);
    remove_directory_then_registration(
        wt.path(),
        wt.registration(),
        remove_directory,
        remove_registration,
    )
    .map_err(|(failure, cause)| MergeError::WorktreeRemoveFailed {
        path: wt.path().to_path_buf(),
        registration: wt.registration().to_path_buf(),
        subject: RemoveSubject::Detached { tip },
        failure,
        cause: Some(cause.into_boxed_str()),
    })?;

    Ok(WorktreeOutcome {
        path: wt.path().to_path_buf(),
        tip,
        evidence: receipt.evidence.clone(),
    })
}

/// R37 steps (1) and (2), shared by both verbs: the directory in full, read
/// back; then the registration, read back. The `Err` is the state the failure
/// left and the entry that could not go; a stat that cannot answer is the
/// step's failure too, never a pass.
fn remove_directory_then_registration(
    path: &std::path::Path,
    registration: &std::path::Path,
    remove_directory: impl Fn(&std::path::Path) -> Result<(), String>,
    remove_registration: impl Fn(&std::path::Path) -> Result<(), String>,
) -> Result<(), (RemoveFailure, String)> {
    let step = |failure: RemoveFailure,
                target: &std::path::Path,
                remove: &dyn Fn(&std::path::Path) -> Result<(), String>| {
        remove(target).map_err(|cause| (failure, cause))?;
        match worktree::exists_strict(target) {
            Ok(false) => Ok(()),
            Ok(true) => Err((
                failure,
                format!("{} is still present after its removal", target.display()),
            )),
            Err(e) => Err((failure, e.to_string())),
        }
    };
    step(
        RemoveFailure::DirectoryNotCompleted,
        path,
        &remove_directory,
    )?;
    step(
        RemoveFailure::RegistrationIntact,
        registration,
        &remove_registration,
    )
}

/// The success-path `recover:` value (R47): a detached re-attach at the
/// tip, or `none` where there is no commit to re-attach.
#[must_use]
pub fn detached_recover_command(
    repo: &std::path::Path,
    path: &std::path::Path,
    tip: Option<git2::Oid>,
) -> String {
    match tip {
        Some(tip) => format!(
            "git -C {} worktree add --detach {} {tip}",
            support::shell_quote_path(repo),
            support::shell_quote_path(path)
        ),
        None => "none".to_string(),
    }
}

/// R44's `delete-worktree` stderr lines after R7's first line: exactly
/// `directory:`, `registration:`, `tip:`, `recover:` — never `current:`.
/// The recover command is the table's for the state the first two describe.
#[must_use]
pub fn detached_remove_failed_lines(
    repo: &std::path::Path,
    path: &std::path::Path,
    registration: &std::path::Path,
    tip: Option<git2::Oid>,
    failure: RemoveFailure,
) -> Vec<String> {
    let (directory, registration_state, recover) = match failure {
        RemoveFailure::DirectoryNotCompleted => (
            "not completed",
            "intact",
            format!(
                "git -C {} worktree remove --force {}",
                support::shell_quote_path(repo),
                support::shell_quote_path(path)
            ),
        ),
        RemoveFailure::RegistrationIntact => (
            "removed",
            "intact",
            format!("git -C {} worktree prune", support::shell_quote_path(repo)),
        ),
    };
    vec![
        format!("directory: {} {directory}", path.display()),
        format!(
            "registration: {} {registration_state}",
            registration.display()
        ),
        format!(
            "tip: {}",
            tip.map_or_else(|| "none".to_string(), |t| t.to_string())
        ),
        format!("recover: {recover}"),
    ]
}

/// The `recover: git -C <repo> branch <branch> <tip>` recreate line — the
/// correct recovery whenever the ref is genuinely gone, and also the shape
/// a SUCCESSFUL delete's own `recover:` line uses (the branch really was
/// just deleted). Exposed on its own, separate from [`recover_command`], so
/// the always-`Some` success-path caller never needs to unwrap an `Option`
/// whose `None` arm cannot apply there.
#[must_use]
pub fn recreate_command(repo: &std::path::Path, branch: &str, tip: git2::Oid) -> String {
    format!(
        "git -C {} branch {} {tip}",
        support::shell_quote_path(repo),
        support::shell_quote(branch)
    )
}

/// R44's five stderr lines, in order, for a `delete-branch`
/// [`MergeError::WorktreeRemoveFailed`]: the first line `err.stderr_line()` is
/// printed separately. `current` is the ref read back after the failure
/// (`None` prints `gone`) and `recover:` is the table's command for the state
/// `failure` and `current` describe.
#[must_use]
pub fn worktree_remove_failed_lines(
    repo: &std::path::Path,
    path: &std::path::Path,
    registration: &std::path::Path,
    tip: git2::Oid,
    current: Option<git2::Oid>,
    failure: RemoveFailure,
) -> Vec<String> {
    let (directory, registration_state, recover) = match failure {
        RemoveFailure::DirectoryNotCompleted => (
            "not completed",
            "intact",
            format!(
                "git -C {} worktree remove --force {}",
                support::shell_quote_path(repo),
                support::shell_quote_path(path)
            ),
        ),
        RemoveFailure::RegistrationIntact => (
            "removed",
            "intact",
            format!("git -C {} worktree prune", support::shell_quote_path(repo)),
        ),
    };
    vec![
        format!("directory: {} {directory}", path.display()),
        format!(
            "registration: {} {registration_state}",
            registration.display()
        ),
        format!("tip: {tip}"),
        format!(
            "current: {}",
            current.map_or_else(|| "gone".to_string(), |c| c.to_string())
        ),
        format!("recover: {recover}"),
    ]
}

/// The `recover:` line for a [`MergeError::BranchDeleteFailed`] refusal —
/// exposed so the CLI layer and tests assert on the exact text rather than
/// re-deriving it (mirrors [`crate::verify::rollback_command`]'s role for
/// `land`). `None` means nothing was modified and there is nothing to
/// recover.
///
/// - The ref is genuinely GONE (`current` is `None`): [`recreate_command`]
///   is a real recovery.
/// - The ref SURVIVES (`current` is `Some`, whether or not it still equals
///   `tip`) and its worktree was removed: re-attach one, never recreate a
///   branch that never left — the shape R37 revision 2 names for a
///   conditional-delete refusal. 5039 H1: the old unconditional recreate
///   command errored "already exists" against a branch still standing
///   there, and an operator's natural retry (`git branch -f`) silently
///   discarded whatever the branch's real current value was.
/// - The ref survives and no worktree was ever touched: nothing was
///   modified and nothing needs recovering (a spec-silent shape — see this
///   module's own doc comment).
#[must_use]
pub fn recover_command(
    repo: &std::path::Path,
    path: Option<&std::path::Path>,
    branch: &str,
    tip: git2::Oid,
    current: Option<git2::Oid>,
) -> Option<String> {
    match (path, current) {
        (_, None) => Some(recreate_command(repo, branch, tip)),
        (Some(wt), Some(_)) => Some(format!(
            "git -C {} worktree add {} {}",
            support::shell_quote_path(repo),
            support::shell_quote_path(wt),
            support::shell_quote(branch)
        )),
        (None, Some(_)) => None,
    }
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
            .env("HOME", crate::test_support::empty_home())
            .env("XDG_CONFIG_HOME", crate::test_support::empty_home())
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn branch_exists(dir: &Path, branch: &str) -> bool {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["branch", "--list", branch])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        !String::from_utf8_lossy(&out.stdout).trim().is_empty()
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
        // R49: libgit2 and the git subprocesses read no developer dotfiles.
        crate::test_support::isolate();
        let repo = TempDir::new().unwrap();
        git_fixture(repo.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(repo.path().join("a.txt"), "init\n").unwrap();
        git_fixture(repo.path(), &["add", "a.txt"]);
        git_fixture(repo.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(repo.path(), &["branch", "feat"]);
        let wt_holder = TempDir::new().unwrap();
        let fx = Fixture { repo, wt_holder };
        let wt = fx.wt();
        git_fixture(
            fx.repo.path(),
            &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
        );
        std::fs::write(wt.join("feature.txt"), "the delivery\n").unwrap();
        git_fixture(&wt, &["add", "feature.txt"]);
        git_fixture(&wt, &["commit", "-q", "-m", "feat: something #1"]);
        fx
    }

    #[test]
    fn a_landed_branch_with_its_own_worktree_still_present_is_removed_and_deleted() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        let repo = fx.open();
        // The worktree still exists when `delete_branch` reads it, so
        // canonicalize the EXPECTED path now - it won't exist to
        // canonicalize afterward, which is the whole point of this test.
        let expected_wt = fx.wt().canonicalize().unwrap();

        let outcome = delete_branch(&repo, "feat").unwrap();
        assert_eq!(outcome.removed_worktree.unwrap(), expected_wt);
        assert!(
            !branch_exists(fx.repo.path(), "feat"),
            "branch must be gone"
        );
        assert!(!fx.wt().exists(), "worktree directory must be gone");
    }

    #[test]
    fn an_already_removed_worktree_still_deletes_cleanly() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(
            fx.repo.path(),
            &["worktree", "remove", fx.wt().to_str().unwrap()],
        );
        let repo = fx.open();

        let outcome = delete_branch(&repo, "feat").unwrap();
        assert!(outcome.removed_worktree.is_none());
        assert!(!branch_exists(fx.repo.path(), "feat"));
    }

    #[test]
    fn an_unlanded_commit_refuses_deletion_naming_the_count() {
        let fx = build();
        git_fixture(
            fx.repo.path(),
            &["worktree", "remove", fx.wt().to_str().unwrap()],
        );
        let repo = fx.open();

        let err = delete_branch(&repo, "feat").unwrap_err();
        let MergeError::BranchNotLanded { report, .. } = &err else {
            panic!("expected BranchNotLanded: {err:?}");
        };
        // R46: the first line counts ENTRIES (revision 5), the commits block
        // carries R42's classification.
        assert_eq!(report.total, 1, "{err:?}");
        assert_eq!(
            report
                .entries
                .iter()
                .map(|e| (e.state.label(), e.class.label(), e.shown.as_str()))
                .collect::<Vec<_>>(),
            vec![("committed", "absent", "feature.txt")],
            "{err:?}"
        );
        let Some(CommitsNote::Classified {
            total, non_landed, ..
        }) = &report.commits
        else {
            panic!("expected R42's commits block: {err:?}");
        };
        assert_eq!(*total, 1, "{err:?}");
        assert_eq!(
            non_landed
                .iter()
                .map(|(class, _)| class.label())
                .collect::<Vec<_>>(),
            vec!["unlanded"],
            "{err:?}"
        );
        assert!(
            branch_exists(fx.repo.path(), "feat"),
            "refusal must be a no-op"
        );
    }

    #[test]
    fn a_dirty_linked_worktree_refuses_removal_and_deletion() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        std::fs::write(fx.wt().join("untracked.txt"), "dirty").unwrap();
        let repo = fx.open();

        // Revision 5 (R36, R45): the refusal is keyed on the entry not being
        // on `main` — `branch-not-landed` naming it — not on the tree being
        // dirty (`worktree-dirty` stays `land`'s, R19).
        let err = delete_branch(&repo, "feat").unwrap_err();
        let MergeError::BranchNotLanded { report, .. } = &err else {
            panic!("expected BranchNotLanded: {err:?}");
        };
        assert_eq!(
            report
                .entries
                .iter()
                .map(|e| (e.state.label(), e.class.label(), e.shown.as_str()))
                .collect::<Vec<_>>(),
            vec![("untracked", "absent", "untracked.txt")],
            "{err:?}"
        );
        assert!(
            branch_exists(fx.repo.path(), "feat"),
            "refusal must be a no-op"
        );
        assert!(
            fx.wt().exists(),
            "the dirty worktree must be left exactly as it was"
        );
    }

    #[test]
    fn branch_checked_out_in_primary_is_refused() {
        let fx = build();
        git_fixture(
            fx.repo.path(),
            &["worktree", "remove", fx.wt().to_str().unwrap()],
        );
        git_fixture(fx.repo.path(), &["checkout", "-q", "feat"]);
        let repo = fx.open();

        let err = delete_branch(&repo, "feat").unwrap_err();
        assert!(
            matches!(err, MergeError::BranchCheckedOutInPrimary { .. }),
            "{err:?}"
        );
        assert!(branch_exists(fx.repo.path(), "feat"));
    }

    /// R37, §6 — library-boundary test: the branch ref is removed OUT FROM
    /// UNDER `execute` by a plain-`git` mutation interposed between
    /// `predicate` and `execute`, so the delete step it performs fails.
    /// Positive control: the same sequence with no interposed mutation
    /// succeeds (every other test in this module is that control).
    #[test]
    fn library_boundary_branch_ref_removed_between_predicate_and_execute_is_branch_delete_failed() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        let repo = fx.open();

        let receipt = predicate(&repo, "feat").unwrap();
        let proof = test_proof(&repo, &receipt);
        // Interposed mutation: something else deletes the branch ref
        // between the predicate read and the destructive steps.
        git_fixture(fx.repo.path(), &["update-ref", "-d", "refs/heads/feat"]);

        let err = execute(&repo, &receipt, proof).unwrap_err();
        let MergeError::BranchDeleteFailed { current, .. } = err else {
            panic!("expected BranchDeleteFailed: {err:?}");
        };
        // 5039 H1 — the ref is genuinely GONE, not merely moved: `current`
        // must be `None`, which is what makes a `branch <name> <tip>`
        // recreate the CORRECT recovery for this specific shape.
        assert_eq!(current, None);
        // The worktree WAS already removed as `execute`'s first step, even
        // though the branch-ref delete that followed it then failed - R37's
        // own wording ("a failure AFTER the worktree was removed").
        assert!(!fx.wt().exists(), "worktree removal must have already run");
    }

    /// R37, revision 2 — the CAS: a NEW commit lands on `refs/heads/feat`
    /// (an interposed mutation, not a deletion) between `predicate` and
    /// `execute`. Before the fix, `execute` re-resolved the ref fresh and
    /// deleted it at its NEW tip, discarding the interposed commit with no
    /// reflog on either limb and printing a `recover:` that named the STALE
    /// tip. Now: the delete refuses, the ref survives at the interposed
    /// commit, and `tip:`/`recover:` (via `DeleteOutcome`/the error) still
    /// name the value `predicate` captured — a real, honest recovery
    /// target. Positive control: every other test in this module runs the
    /// identical sequence with no interposed commit and succeeds.
    #[test]
    fn a_commit_interposed_between_predicate_and_execute_refuses_instead_of_discarding_it() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        let repo = fx.open();

        let receipt = predicate(&repo, "feat").unwrap();
        let proof = test_proof(&repo, &receipt);
        let pre_interposition_tip = git_fixture_rev_parse(fx.repo.path(), "feat");

        // Interposed mutation: a NEW commit lands on the branch's own ref,
        // in its worktree, between the predicate read and the destructive
        // steps - not a deletion, so a naive re-resolve-and-delete would
        // silently discard it.
        git_fixture(
            &fx.wt(),
            &["commit", "-q", "--allow-empty", "-m", "late #2"],
        );
        let interposed_tip = git_fixture_rev_parse(fx.repo.path(), "feat");
        assert_ne!(pre_interposition_tip, interposed_tip, "fixture sanity");

        let err = execute(&repo, &receipt, proof).unwrap_err();
        let MergeError::BranchDeleteFailed { tip, current, .. } = err else {
            panic!("expected BranchDeleteFailed: {err:?}");
        };
        assert_eq!(
            tip.to_string(),
            pre_interposition_tip,
            "tip: must still name the value the predicate captured"
        );
        // 5039 blocker (R37 rev 2) — `current` must name the ref's REAL
        // current value (the interposed commit), not merely be non-`None`.
        // This is the field the CLI's `current:` line and the R37-mandated
        // re-attach recovery both read.
        assert_eq!(
            current.map(|c| c.to_string()),
            Some(interposed_tip.clone()),
            "current: must name the interposed commit, not the stale tip"
        );
        assert!(branch_exists(fx.repo.path(), "feat"), "branch must survive");
        assert_eq!(
            git_fixture_rev_parse(fx.repo.path(), "feat"),
            interposed_tip,
            "the interposed commit must not be discarded"
        );
    }

    /// ⛔ 5039 H2, code-only half — with NO worktree ever registered for
    /// the branch (`receipt.worktree` is `None`, so `execute`'s removal step
    /// never runs and nothing is modified before the CAS mismatch below),
    /// the reported error must not claim a worktree removal that never
    /// happened. Exit code stays the module doc's disclosed spec-silent
    /// gap — this test is scoped to the message shape, not to R6's
    /// exit-1-vs-4 framing, which `docs/specs/puck-merge.md` does not yet
    /// rule on for this precondition.
    #[test]
    fn a_cas_mismatch_with_no_worktree_never_claims_a_removal() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(
            fx.repo.path(),
            &["worktree", "remove", fx.wt().to_str().unwrap()],
        );
        let repo = fx.open();

        let receipt = predicate(&repo, "feat").unwrap();
        let proof = test_proof(&repo, &receipt);
        assert!(receipt.worktree.is_none(), "fixture sanity");

        // Interposed mutation directly on the bare ref — no worktree
        // exists to commit in, so `feat` is moved by hand.
        git_fixture(
            fx.repo.path(),
            &["commit", "-q", "--allow-empty", "-m", "late #2"],
        );
        let interposed_tip = git_fixture_rev_parse(fx.repo.path(), "main");
        git_fixture(
            fx.repo.path(),
            &["update-ref", "refs/heads/feat", &interposed_tip],
        );

        let err = execute(&repo, &receipt, proof).unwrap_err();
        let MergeError::BranchDeleteFailed { path, current, .. } = &err else {
            panic!("expected BranchDeleteFailed: {err:?}");
        };
        assert_eq!(*path, None);
        assert_eq!(current.map(|c| c.to_string()), Some(interposed_tip));
        let message = err.to_string();
        assert!(!message.contains("removed"), "{message}");
        assert!(!message.contains("(none)"), "{message}");
    }

    fn git_fixture_rev_parse(dir: &Path, rev: &str) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", rev])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn ignored_only_worktree_content_deletes_without_prompting() {
        let fx = build();
        // Committed ON THE BRANCH (in its own worktree) so the ignore rule
        // is present in that worktree's own checked-out tree - a
        // `.gitignore` that only exists on `main` would not apply there.
        std::fs::write(fx.wt().join(".gitignore"), "target/\n").unwrap();
        git_fixture(&fx.wt(), &["add", ".gitignore"]);
        git_fixture(&fx.wt(), &["commit", "-q", "-m", "chore: gitignore #1"]);
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        std::fs::create_dir_all(fx.wt().join("target")).unwrap();
        std::fs::write(fx.wt().join("target").join("build-output"), "x").unwrap();
        let repo = fx.open();

        let outcome = delete_branch(&repo, "feat").unwrap();
        assert!(outcome.removed_worktree.is_some());
        assert!(!fx.wt().exists());
    }

    // ─── #4057: the lock re-read before prune ───

    /// The registration directory `git worktree add` made for `wt`.
    fn registration(fx: &Fixture) -> PathBuf {
        fx.repo.path().join(".git").join("worktrees").join("wt")
    }

    /// #4057, the defect: libgit2's `git_worktree_prune` (1.9.7 and, by its
    /// source, 2.0.0) reads a NEGATIVE return from
    /// `git_worktree_is_prunable` as "prunable", so a `locked` entry that
    /// exists but cannot be read (here, a directory) was pruned and its tree
    /// removed. Nothing may be removed.
    #[test]
    fn an_unreadable_lock_refuses_and_removes_nothing() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        std::fs::create_dir(registration(&fx).join("locked")).unwrap();
        let repo = fx.open();

        let result = delete_branch(&repo, "feat");
        let err = result.expect_err("must refuse");
        assert_eq!(err.reason_id(), "worktree-lock-unreadable", "{err:?}");
        assert_eq!(err.exit_code(), 3);
        let line = err.stderr_line();
        assert!(
            line.contains("once you have confirmed the lock is stale"),
            "{line}"
        );
        assert!(line.contains("`rm -r "), "{line}");
        assert!(line.contains("worktrees/wt/locked"), "{line}");
        assert!(fx.wt().exists(), "the tree must survive");
        assert!(registration(&fx).exists(), "the registration must survive");
        assert!(branch_exists(fx.repo.path(), "feat"), "branch must survive");
    }

    /// #4057 control: a READABLE lock refuses, exit 3 `worktree-locked`
    /// (`operational-failure` until `#4346`), nothing removed.
    #[test]
    fn a_readable_lock_refuses_and_removes_nothing() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(
            fx.repo.path(),
            &[
                "worktree",
                "lock",
                "--reason",
                "other",
                fx.wt().to_str().unwrap(),
            ],
        );
        let repo = fx.open();

        let err = delete_branch(&repo, "feat").unwrap_err();

        assert_eq!(err.reason_id(), "worktree-locked", "{err:?}");
        assert_eq!(err.exit_code(), 3);
        assert!(err.stderr_line().contains("is locked (other)"), "{err:?}");
        assert!(
            err.stderr_line().contains("Recover with: `git --git-dir "),
            "{err:?}"
        );
        assert!(fx.wt().exists(), "the tree must survive");
        assert!(registration(&fx).join("locked").is_file());
        assert!(branch_exists(fx.repo.path(), "feat"), "branch must survive");
    }

    /// R37's identity re-check (#4311, Warden M1) at the library boundary:
    /// a `<wt>/.git` that is missing, names another registration, or is not a
    /// real directory refuses BEFORE step (1) — exit 3, nothing modified, and
    /// neither injected removal is called (the interposition criterion).
    fn assert_delete_branch_refuses_before_any_removal(fx: &Fixture, receipt: &DeleteReceipt) {
        let repo = fx.open();
        let removed = std::cell::Cell::new(false);
        let err = execute_with(
            &repo,
            receipt,
            |_| {
                removed.set(true);
                Ok(())
            },
            |_| {
                removed.set(true);
                Ok(())
            },
        )
        .expect_err("the identity re-check must refuse");
        assert!(
            matches!(err, MergeError::OperationalFailure { .. }),
            "{err:?}"
        );
        assert_eq!(err.exit_code(), 3);
        assert!(
            err.stderr_line().contains("it will not be removed"),
            "{err:?}"
        );
        assert!(!removed.get(), "no removal may start");
        assert!(registration(fx).exists(), "the registration must survive");
        assert!(branch_exists(fx.repo.path(), "feat"), "branch untouched");
    }

    #[test]
    fn delete_branch_refuses_a_target_whose_dot_git_is_missing() {
        let fx = build();
        let (_repo, receipt) = landed_receipt(&fx);
        std::fs::remove_file(fx.wt().join(".git")).unwrap();

        assert_delete_branch_refuses_before_any_removal(&fx, &receipt);

        assert!(fx.wt().join("feature.txt").exists(), "content untouched");
    }

    /// #4311 round 3: `execute_staged` says by type that a guard refusal
    /// modified nothing, and that a failure past step (1) did not.
    #[test]
    fn execute_staged_types_a_guard_refusal_as_nothing_modified() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);
        let proof = test_proof(&repo, &receipt);
        std::fs::remove_file(fx.wt().join(".git")).unwrap();

        let err = execute_staged(&repo, &receipt, proof).expect_err("a missing .git refuses");

        assert!(
            matches!(
                err,
                ExecuteError::NothingModified(MergeError::OperationalFailure { .. })
            ),
            "{err:?}"
        );
        assert!(fx.wt().join("feature.txt").exists(), "content untouched");
    }

    #[test]
    fn execute_staged_types_a_failure_after_step_one_as_started() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);

        let err = execute_staged_with(
            &repo,
            &receipt,
            |_| Err("injected".to_string()),
            worktree::remove_tree,
        )
        .expect_err("the removal fails");

        assert!(
            matches!(
                err,
                ExecuteError::Started(MergeError::WorktreeRemoveFailed { .. })
            ),
            "{err:?}"
        );
    }

    #[test]
    fn delete_branch_refuses_a_target_whose_dot_git_names_another_registration() {
        let fx = build();
        let (_repo, receipt) = landed_receipt(&fx);
        std::fs::write(
            fx.wt().join(".git"),
            format!(
                "gitdir: {}\n",
                fx.repo.path().join(".git/worktrees/elsewhere").display()
            ),
        )
        .unwrap();

        assert_delete_branch_refuses_before_any_removal(&fx, &receipt);

        assert!(fx.wt().join("feature.txt").exists(), "content untouched");
    }

    #[test]
    fn delete_branch_refuses_a_target_that_became_a_link() {
        let fx = build();
        let (_repo, receipt) = landed_receipt(&fx);
        let elsewhere = TempDir::new().unwrap();
        std::fs::write(elsewhere.path().join("keep.txt"), "mine\n").unwrap();
        let moved = fx.wt_holder.path().join("moved");
        std::fs::rename(fx.wt(), &moved).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), fx.wt()).unwrap();

        assert_delete_branch_refuses_before_any_removal(&fx, &receipt);

        assert!(elsewhere.path().join("keep.txt").exists());
    }

    /// The same re-check guards `delete-worktree` (R47) and so, through the
    /// shared `cleanup::execute` guards, `puck home delete`.
    #[test]
    fn delete_worktree_refuses_a_target_whose_dot_git_is_missing() {
        let fx = build();
        let wt = detached(&fx);
        let repo = fx.open();
        let r = receipt(&fx, &wt);
        let proof = worktree_proof(&repo, &r);
        std::fs::remove_file(wt.join(".git")).unwrap();

        let err =
            worktree_execute(&repo, &r, proof).expect_err("the identity re-check must refuse");

        assert!(
            matches!(err, MergeError::OperationalFailure { .. }),
            "{err:?}"
        );
        assert_eq!(err.exit_code(), 3);
        assert!(wt.exists(), "the directory must survive");
        assert!(det_registration(&fx).exists(), "the registration survives");
    }

    #[test]
    fn delete_worktree_refuses_a_target_whose_dot_git_names_another_registration() {
        let fx = build();
        let wt = detached(&fx);
        let repo = fx.open();
        let r = receipt(&fx, &wt);
        let proof = worktree_proof(&repo, &r);
        std::fs::write(
            wt.join(".git"),
            format!(
                "gitdir: {}\n",
                fx.repo.path().join(".git/worktrees/elsewhere").display()
            ),
        )
        .unwrap();

        let err =
            worktree_execute(&repo, &r, proof).expect_err("the identity re-check must refuse");

        assert_eq!(err.exit_code(), 3);
        assert!(wt.exists() && det_registration(&fx).exists());
    }

    /// `guard_removal` is the same refusal, exposed for `puck home delete`.
    #[test]
    fn guard_removal_refuses_before_execute_and_passes_a_healthy_target() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);
        guard_removal(&repo, &receipt).expect("a healthy target passes");

        std::fs::remove_file(fx.wt().join(".git")).unwrap();

        let err = guard_removal(&repo, &receipt).expect_err("a missing .git refuses");
        assert_eq!(err.exit_code(), 3);
    }

    fn with_mode<T>(path: &Path, mode: u32, f: impl FnOnce() -> T) -> T {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        let out = f();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        out
    }

    /// #4057 (Warden, Medium 3a), end to end: the branch's own registration is
    /// at mode 600, libgit2 does not list it, and `locate` used to answer
    /// "no worktree" — the branch was deleted under a locked, checked-out tree.
    #[test]
    fn an_unlisted_registration_of_the_branchs_own_worktree_refuses_the_delete() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(
            fx.repo.path(),
            &["worktree", "lock", fx.wt().to_str().unwrap()],
        );
        let repo = fx.open();

        let result = with_mode(&registration(&fx), 0o600, || delete_branch(&repo, "feat"));

        let err = result.expect_err("must refuse");
        assert_eq!(err.reason_id(), "worktree-registration-unlisted", "{err:?}");
        assert!(branch_exists(fx.repo.path(), "feat"), "branch must survive");
        assert!(fx.wt().exists(), "the tree must survive");
    }

    /// #4057 (Warden, Medium 3b), end to end: the tree's parent is at mode
    /// 600, so `exists()` read EACCES as "removed by hand".
    #[test]
    fn a_tree_whose_parent_cannot_be_statted_refuses_the_delete() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(
            fx.repo.path(),
            &["worktree", "lock", fx.wt().to_str().unwrap()],
        );
        let repo = fx.open();

        let result = with_mode(fx.wt_holder.path(), 0o600, || delete_branch(&repo, "feat"));

        let err = result.expect_err("must refuse");
        assert_eq!(err.reason_id(), "operational-failure", "{err:?}");
        assert!(branch_exists(fx.repo.path(), "feat"), "branch must survive");
        assert!(fx.wt().exists(), "the tree must survive");
    }

    // ─── R47 / R44: delete-worktree at the library boundary ───

    /// A detached worktree of `main` named `det`, beside `build()`'s branch
    /// worktree; returns its path.
    fn detached(fx: &Fixture) -> PathBuf {
        let wt = fx.wt_holder.path().join("det");
        git_fixture(
            fx.repo.path(),
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                wt.to_str().unwrap(),
                "main",
            ],
        );
        wt
    }

    fn receipt(fx: &Fixture, wt: &Path) -> WorktreeReceipt {
        let repo = fx.open();
        worktree_predicate(&repo, worktree::resolve(&repo, wt).unwrap()).unwrap()
    }

    fn det_registration(fx: &Fixture) -> PathBuf {
        fx.repo.path().join(".git").join("worktrees").join("det")
    }

    /// R44's `delete-worktree` rows: the three reachable ones, byte for byte,
    /// with `<repo>` and `<wt>` holding a space (R32 quoting). The
    /// `removed` / `removed` rows are not values of [`RemoveFailure`] — there
    /// is nothing to construct or reject, which is the point of the type.
    #[test]
    fn r44_detached_rows_print_the_tables_recover_command_byte_for_byte() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        let repo = Path::new("/repo with space");
        let wt = Path::new("/wt with space");
        let reg = Path::new("/repo with space/.git/worktrees/wt");

        let lines = |failure, tip| detached_remove_failed_lines(repo, wt, reg, tip, failure);

        assert_eq!(
            lines(RemoveFailure::DirectoryNotCompleted, Some(tip)),
            vec![
                "directory: /wt with space not completed".to_string(),
                "registration: /repo with space/.git/worktrees/wt intact".to_string(),
                format!("tip: {tip}"),
                "recover: git -C '/repo with space' worktree remove --force '/wt with space'"
                    .to_string(),
            ]
        );
        assert_eq!(
            lines(RemoveFailure::RegistrationIntact, Some(tip)),
            vec![
                "directory: /wt with space removed".to_string(),
                "registration: /repo with space/.git/worktrees/wt intact".to_string(),
                format!("tip: {tip}"),
                "recover: git -C '/repo with space' worktree prune".to_string(),
            ]
        );
        // The no-commit case: `tip: none`.
        let none = lines(RemoveFailure::DirectoryNotCompleted, None);
        assert_eq!(none.get(2).map(String::as_str), Some("tip: none"));
        // Never a `current:` line: the verb has no ref.
        for failure in [
            RemoveFailure::DirectoryNotCompleted,
            RemoveFailure::RegistrationIntact,
        ] {
            assert!(
                lines(failure, Some(tip))
                    .iter()
                    .all(|l| !l.starts_with("current:"))
            );
        }
    }

    /// M1 (`#3641`, Warden): a commit made in the detached worktree AFTER the
    /// predicate proved its tip landed must refuse `worktree-moved` with
    /// nothing modified — the directory, the registration and the new commit
    /// all survive. The control is the next test (no interposed commit
    /// removes the worktree).
    #[test]
    fn a_commit_made_in_the_worktree_after_the_predicate_refuses_and_modifies_nothing() {
        let fx = build();
        let wt = detached(&fx);
        let repo = fx.open();
        let r = receipt(&fx, &wt);
        let proof = worktree_proof(&repo, &r);
        git_fixture(
            &wt,
            &["commit", "-q", "--allow-empty", "-m", "late work #2"],
        );
        let late = git_fixture_rev_parse(&wt, "HEAD");

        let err = worktree_execute(&repo, &r, proof).unwrap_err();
        let MergeError::WorktreeMoved { was, now, .. } = &err else {
            panic!("expected WorktreeMoved: {err:?}");
        };
        assert!(now.contains(&late), "now: {now}");
        assert!(!was.contains(&late), "was: {was}");
        assert_eq!(err.exit_code(), 1);
        assert_eq!(err.reason_id(), "worktree-moved");
        assert!(wt.exists(), "the directory must survive");
        assert!(
            det_registration(&fx).exists(),
            "the registration must survive"
        );
        assert_eq!(git_fixture_rev_parse(&wt, "HEAD"), late);
    }

    /// M1, a lock taken after the predicate refuses with nothing modified.
    #[test]
    fn a_lock_taken_after_the_predicate_refuses_and_modifies_nothing() {
        let fx = build();
        let wt = detached(&fx);
        let repo = fx.open();
        let r = receipt(&fx, &wt);
        let proof = worktree_proof(&repo, &r);
        std::fs::write(det_registration(&fx).join("locked"), "late lock\n").unwrap();

        let err = worktree_execute(&repo, &r, proof).unwrap_err();
        assert!(matches!(err, MergeError::WorktreeLocked { .. }), "{err:?}");
        assert!(wt.exists() && det_registration(&fx).exists());
    }

    #[test]
    fn a_detached_worktree_is_removed_directory_first_then_registration() {
        let fx = build();
        let wt = detached(&fx);
        let repo = fx.open();
        let r = receipt(&fx, &wt);
        let proof = worktree_proof(&repo, &r);
        let outcome = worktree_execute(&repo, &r, proof).unwrap();
        assert_eq!(outcome.evidence.landed_by, LandedBy::Ancestry);
        assert!(!wt.exists(), "step (1)");
        assert!(!det_registration(&fx).exists(), "step (2)");
    }

    /// R37 step (1) seeded to fail: the removal returns an error. The
    /// registration is intact and the directory stands — the order is what
    /// keeps every git command able to name it.
    #[test]
    fn step_1_failing_leaves_the_registration_intact_and_the_directory_standing() {
        let fx = build();
        let wt = detached(&fx);
        let r = receipt(&fx, &wt);
        let err = execute_steps(
            &r,
            |_| Err("boom: target/locked".to_string()),
            worktree::remove_tree,
        )
        .unwrap_err();
        let MergeError::WorktreeRemoveFailed { failure, cause, .. } = &err else {
            panic!("expected WorktreeRemoveFailed: {err:?}");
        };
        assert_eq!(*failure, RemoveFailure::DirectoryNotCompleted);
        assert_eq!(cause.as_deref(), Some("boom: target/locked"));
        assert_eq!(err.exit_code(), 4);
        assert!(err.to_string().contains("did not complete"), "{err}");
        assert!(wt.exists());
        assert!(det_registration(&fx).exists());
    }

    /// R37's read-back: a removal that returns success with the directory
    /// still present is the step's failure.
    #[test]
    fn a_removal_that_succeeds_and_leaves_the_directory_is_still_step_1_failing() {
        let fx = build();
        let wt = detached(&fx);
        let r = receipt(&fx, &wt);
        let err = execute_steps(&r, |_| Ok(()), worktree::remove_tree).unwrap_err();
        let MergeError::WorktreeRemoveFailed { failure, .. } = &err else {
            panic!("expected WorktreeRemoveFailed: {err:?}");
        };
        assert_eq!(*failure, RemoveFailure::DirectoryNotCompleted);
        assert!(wt.exists());
        assert!(det_registration(&fx).exists());
    }

    /// R37 step (2) seeded to fail after step (1) completed: the directory is
    /// gone, the registration intact, and the printed `recover:` —
    /// `git worktree prune` — clears it.
    #[test]
    fn step_2_failing_after_step_1_is_cleared_by_worktree_prune() {
        let fx = build();
        let wt = detached(&fx);
        let r = receipt(&fx, &wt);
        let err = execute_steps(&r, worktree::remove_tree, |_| Err("nope".into())).unwrap_err();
        let MergeError::WorktreeRemoveFailed {
            failure,
            path,
            registration,
            subject: RemoveSubject::Detached { tip },
            ..
        } = &err
        else {
            panic!("expected a detached WorktreeRemoveFailed: {err:?}");
        };
        assert_eq!(*failure, RemoveFailure::RegistrationIntact);
        assert!(!wt.exists());
        assert!(det_registration(&fx).exists());
        let lines =
            detached_remove_failed_lines(fx.repo.path(), path, registration, *tip, *failure);
        assert_eq!(
            lines.last().map(String::as_str),
            Some(
                format!(
                    "recover: git -C {} worktree prune",
                    fx.repo.path().display()
                )
                .as_str()
            )
        );
        git_fixture(fx.repo.path(), &["worktree", "prune"]);
        assert!(!det_registration(&fx).exists(), "the recover command works");
    }

    /// R47 seeded control: a worktree registered under `<wt>/target/` (ignored
    /// by a committed `.gitignore`) makes `worktree_predicate` refuse
    /// `worktree-contains-worktree`; a receipt built WITHOUT that guard (the
    /// seeded removal) removes the nested worktree's directory with the
    /// outer one. The second half is the recorded red: it is what the guard
    /// prevents.
    #[test]
    fn the_nested_worktree_guard_is_what_keeps_the_inner_directory() {
        let fx = build();
        std::fs::write(fx.repo.path().join(".gitignore"), "target/\n").unwrap();
        git_fixture(fx.repo.path(), &["add", ".gitignore"]);
        git_fixture(fx.repo.path(), &["commit", "-q", "-m", "ignore target #2"]);
        let wt = detached(&fx);
        let nested = wt.join("target").join("nested");
        git_fixture(
            fx.repo.path(),
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                nested.to_str().unwrap(),
                "main",
            ],
        );
        let repo = fx.open();

        let err = worktree_predicate(&repo, worktree::resolve(&repo, &wt).unwrap()).unwrap_err();
        assert_eq!(err.reason_id(), "worktree-contains-worktree", "{err:?}");
        assert!(wt.exists() && nested.exists(), "the guard modifies nothing");

        // Seeded: skip the guard, and the inner directory goes too.
        let resolved = worktree::resolve(&repo, &wt).unwrap();
        let main = refs::resolve_trunk(&repo).unwrap();
        let tip = Tip::from_detached(&resolved);
        let evidence = prove_landed(
            &repo,
            &main,
            tip.as_ref(),
            Some(resolved.path()),
            &Target::Worktree(resolved.path().to_path_buf()),
        )
        .unwrap();
        let unguarded = WorktreeReceipt {
            worktree: resolved,
            tip,
            evidence,
            no_commit_policy: None,
        };
        let proof = worktree_proof(&repo, &unguarded);
        worktree_execute(&repo, &unguarded, proof).unwrap();
        assert!(
            !nested.exists(),
            "without the guard the nested worktree's directory is removed"
        );
    }

    #[test]
    fn a_registration_state_outside_the_allow_list_is_exit_3_naming_the_entry() {
        let fx = build();
        let wt = detached(&fx);
        std::fs::write(det_registration(&fx).join("PUCK_PROBE"), "x\n").unwrap();
        let repo = fx.open();
        let err = worktree_predicate(&repo, worktree::resolve(&repo, &wt).unwrap()).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert!(err.to_string().contains("PUCK_PROBE"), "{err}");
        assert!(wt.exists());
    }

    // ─── recover_command / recreate_command (5039 H1) ───

    const TIP: &str = "abc123abc123abc123abc123abc123abc123abcd";
    const CURRENT: &str = "1111111111111111111111111111111111111a";

    /// R44's table, `delete-branch` rows 1, 2 and 5: five keyed lines in
    /// order, `current:` read back, `recover:` the table's command for the
    /// state.
    #[test]
    fn worktree_remove_failed_lines_are_r44s_five_keyed_lines_in_order() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        let current = git2::Oid::from_str(CURRENT).unwrap();
        let lines = |current, failure| {
            worktree_remove_failed_lines(
                Path::new("/repo with space"),
                Path::new("/wt"),
                Path::new("/repo with space/.git/worktrees/wt"),
                tip,
                current,
                failure,
            )
        };
        assert_eq!(
            lines(Some(current), RemoveFailure::DirectoryNotCompleted),
            vec![
                "directory: /wt not completed".to_string(),
                "registration: /repo with space/.git/worktrees/wt intact".to_string(),
                format!("tip: {tip}"),
                format!("current: {current}"),
                "recover: git -C '/repo with space' worktree remove --force /wt".to_string(),
            ]
        );
        assert_eq!(
            lines(None, RemoveFailure::RegistrationIntact),
            vec![
                "directory: /wt removed".to_string(),
                "registration: /repo with space/.git/worktrees/wt intact".to_string(),
                format!("tip: {tip}"),
                "current: gone".to_string(),
                "recover: git -C '/repo with space' worktree prune".to_string(),
            ]
        );
    }

    // ─── #4311: delete-branch's steps (1) and (2), each failure point ───

    /// A landed `feat` with its worktree, predicate run: the receipt
    /// `execute_with` consumes.
    fn landed_receipt(fx: &Fixture) -> (git2::Repository, DeleteReceipt) {
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        let repo = fx.open();
        let receipt = predicate(&repo, "feat").unwrap();
        (repo, receipt)
    }

    /// Unpacks a `delete-branch` step-(1)/(2) failure, asserting it is exit 4
    /// `worktree-remove-failed` for the branch subject and that the ref read
    /// back is still the captured tip (steps before (3) never touch it).
    fn branch_remove_failure(
        err: &MergeError,
        receipt: &DeleteReceipt,
    ) -> (RemoveFailure, Option<String>) {
        let MergeError::WorktreeRemoveFailed {
            failure,
            cause,
            subject: RemoveSubject::Branch(subject),
            path,
            ..
        } = err
        else {
            panic!("expected a branch WorktreeRemoveFailed: {err:?}");
        };
        let BranchSubject { name, tip, current } = &**subject;
        assert_eq!(err.exit_code(), 4);
        assert_eq!(err.reason_id(), "worktree-remove-failed");
        assert_eq!(name, "feat");
        assert_eq!(*tip, receipt.branch.target());
        assert_eq!(*current, Some(receipt.branch.target()));
        assert_eq!(Some(path), receipt.worktree.as_ref());
        (*failure, cause.as_deref().map(str::to_string))
    }

    /// R37 step (1) failing (S-DEL-15's mechanism): the registration is
    /// intact, the directory stands, the ref is untouched, and the
    /// registration removal never ran — the order is what keeps every git
    /// command able to name the tree.
    #[test]
    fn delete_branch_step_1_failing_leaves_the_registration_intact_and_never_runs_step_2() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);
        let step_2_ran = std::cell::Cell::new(false);

        let err = execute_with(
            &repo,
            &receipt,
            |_| Err("boom: target/locked".to_string()),
            |_| {
                step_2_ran.set(true);
                Ok(())
            },
        )
        .expect_err("step 1 failed");

        let (failure, cause) = branch_remove_failure(&err, &receipt);
        assert_eq!(failure, RemoveFailure::DirectoryNotCompleted);
        assert_eq!(cause.as_deref(), Some("boom: target/locked"));
        assert!(err.to_string().contains("did not complete"), "{err}");
        assert!(!step_2_ran.get(), "the registration is removed last");
        assert!(fx.wt().exists());
        assert!(registration(&fx).exists());
        assert!(branch_exists(fx.repo.path(), "feat"), "branch untouched");
    }

    /// R37's read-back at step (1): a removal that returns success with the
    /// directory standing is the step's failure.
    #[test]
    fn delete_branch_step_1_reporting_success_with_the_directory_standing_is_step_1_failing() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);

        let err = execute_with(&repo, &receipt, |_| Ok(()), worktree::remove_tree)
            .expect_err("the read-back must catch it");

        let (failure, cause) = branch_remove_failure(&err, &receipt);
        assert_eq!(failure, RemoveFailure::DirectoryNotCompleted);
        assert!(
            cause.is_some_and(|c| c.contains("is still present after its removal")),
            "the cause names the read-back"
        );
        assert!(fx.wt().exists());
        assert!(registration(&fx).exists());
        assert!(branch_exists(fx.repo.path(), "feat"));
    }

    /// R37's read-back at step (1), the third state: a stat that cannot answer
    /// (the tree's parent at mode 600) is the step's failure, never a pass.
    #[test]
    fn delete_branch_step_1_whose_read_back_cannot_stat_is_step_1_failing() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);
        let holder = fx.wt_holder.path().to_path_buf();

        let result = execute_with(
            &repo,
            &receipt,
            |p| {
                worktree::remove_tree(p)?;
                set_mode(&holder, 0o600);
                Ok(())
            },
            worktree::remove_tree,
        );
        set_mode(&holder, 0o755);

        let err = result.expect_err("an unanswerable stat is a failure");
        let (failure, cause) = branch_remove_failure(&err, &receipt);
        assert_eq!(failure, RemoveFailure::DirectoryNotCompleted);
        assert!(cause.is_some(), "the stat error is named");
        assert!(registration(&fx).exists());
        assert!(branch_exists(fx.repo.path(), "feat"));
    }

    /// R37 step (2) failing after step (1) completed: the directory is gone,
    /// the registration intact and listed `prunable`, the ref untouched, and
    /// the printed `recover:` — `git worktree prune` — clears it so a re-run
    /// deletes the branch.
    #[test]
    fn delete_branch_step_2_failing_is_cleared_by_worktree_prune() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);

        let err = execute_with(&repo, &receipt, worktree::remove_tree, |_| {
            Err("nope".to_string())
        })
        .expect_err("step 2 failed");

        let (failure, cause) = branch_remove_failure(&err, &receipt);
        assert_eq!(failure, RemoveFailure::RegistrationIntact);
        assert_eq!(cause.as_deref(), Some("nope"));
        assert!(!fx.wt().exists(), "step (1) completed");
        assert!(registration(&fx).exists());
        assert!(branch_exists(fx.repo.path(), "feat"), "branch untouched");

        git_fixture(fx.repo.path(), &["worktree", "prune"]);
        assert!(!registration(&fx).exists(), "the recover command works");
        let rerun = delete_branch(&fx.open(), "feat").expect("a re-run deletes the branch");
        assert!(rerun.removed_worktree.is_none());
        assert!(!branch_exists(fx.repo.path(), "feat"));
    }

    /// R37's read-back at step (2): success reported, registration standing.
    #[test]
    fn delete_branch_step_2_reporting_success_with_the_registration_standing_is_step_2_failing() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);

        let err = execute_with(&repo, &receipt, worktree::remove_tree, |_| Ok(()))
            .expect_err("the read-back must catch it");

        let (failure, cause) = branch_remove_failure(&err, &receipt);
        assert_eq!(failure, RemoveFailure::RegistrationIntact);
        assert!(cause.is_some_and(|c| c.contains("is still present after its removal")));
        assert!(!fx.wt().exists());
        assert!(registration(&fx).exists());
        assert!(branch_exists(fx.repo.path(), "feat"));
    }

    /// R37's read-back at step (2), the third state: `.git/worktrees` at mode
    /// 600 after the removal — the registration cannot be statted.
    #[test]
    fn delete_branch_step_2_whose_read_back_cannot_stat_is_step_2_failing() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);
        let worktrees_dir = fx.repo.path().join(".git").join("worktrees");

        let result = execute_with(&repo, &receipt, worktree::remove_tree, |p| {
            worktree::remove_tree(p)?;
            set_mode(&worktrees_dir, 0o600);
            Ok(())
        });
        set_mode(&worktrees_dir, 0o755);

        let err = result.expect_err("an unanswerable stat is a failure");
        let (failure, cause) = branch_remove_failure(&err, &receipt);
        assert_eq!(failure, RemoveFailure::RegistrationIntact);
        assert!(cause.is_some(), "the stat error is named");
        assert!(!fx.wt().exists());
        assert!(branch_exists(fx.repo.path(), "feat"));
    }

    /// The `current:` line is the ref read back AFTER the failure, not the
    /// captured tip: another hand deleted the ref during step (1)'s failure.
    #[test]
    fn delete_branch_step_failure_reports_the_ref_read_back_after_it() {
        let fx = build();
        let (repo, receipt) = landed_receipt(&fx);

        let err = execute_with(
            &repo,
            &receipt,
            |_| {
                git_fixture(fx.repo.path(), &["update-ref", "-d", "refs/heads/feat"]);
                Err("boom".to_string())
            },
            worktree::remove_tree,
        )
        .expect_err("step 1 failed");

        let MergeError::WorktreeRemoveFailed {
            subject: RemoveSubject::Branch(subject),
            failure,
            ..
        } = &err
        else {
            panic!("expected a branch WorktreeRemoveFailed: {err:?}");
        };
        let BranchSubject { current, tip, .. } = &**subject;
        assert_eq!(*failure, RemoveFailure::DirectoryNotCompleted);
        assert_eq!(*tip, receipt.branch.target());
        assert_eq!(*current, None, "gone is reported as gone");
    }

    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn recreate_command_builds_the_exact_recovery_line() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        assert_eq!(
            recreate_command(Path::new("/repo"), "feat", tip),
            format!("git -C /repo branch feat {tip}")
        );
    }

    #[test]
    fn recover_command_recreates_the_branch_when_the_ref_is_genuinely_gone() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        let cmd = recover_command(
            Path::new("/repo"),
            Some(Path::new("/wt")),
            "feat",
            tip,
            None,
        )
        .unwrap();
        assert_eq!(cmd, format!("git -C /repo branch feat {tip}"));
    }

    #[test]
    fn recover_command_reattaches_a_worktree_when_the_branch_survives() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        let current = Some(git2::Oid::from_str(CURRENT).unwrap());
        let cmd = recover_command(
            Path::new("/repo"),
            Some(Path::new("/wt")),
            "feat",
            tip,
            current,
        )
        .unwrap();
        assert_eq!(cmd, "git -C /repo worktree add /wt feat");
        assert!(
            !cmd.contains("branch"),
            "5039 H1: must never print a recreate against a branch that never left: {cmd}"
        );
    }

    #[test]
    fn recover_command_is_none_when_nothing_was_ever_touched() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        let current = Some(git2::Oid::from_str(CURRENT).unwrap());
        assert_eq!(
            recover_command(Path::new("/repo"), None, "feat", tip, current),
            None
        );
    }

    #[test]
    fn recover_command_quotes_every_interpolated_value() {
        let tip = git2::Oid::from_str(TIP).unwrap();
        let current = Some(git2::Oid::from_str(CURRENT).unwrap());
        let cmd = recover_command(
            Path::new("/repo with space"),
            Some(Path::new("/wt with space")),
            "x;touch pwn",
            tip,
            current,
        )
        .unwrap();
        assert_eq!(
            cmd,
            "git -C '/repo with space' worktree add '/wt with space' 'x;touch pwn'"
        );
    }

    // ─── R35: the proof is held to the receipt it is spent on ───

    /// `cause` is the comparison that failed (`require_proof`'s `{what}`), so a
    /// refusal for the wrong comparison does not pass for the right one.
    fn assert_proof_refusal(err: &MergeError, cause: &str) {
        assert!(
            matches!(err, MergeError::OperationalFailure { .. }),
            "{err:?}"
        );
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert_eq!(err.reason_id(), "operational-failure");
        let text = err.stderr_line();
        assert!(
            text.contains(&format!("{cause} differs")),
            "{cause}: {text}"
        );
    }

    /// R35, in-crate: two linked worktrees A and B of landed branches, two
    /// clean detached worktrees D and E, and an orphan worktree C (R47's
    /// no-commit case). Each proof made for something other than the receipt
    /// it is spent on is refused `operational-failure` at exit 3 with the
    /// directory, the registration and the branch in place; the matching proof
    /// removes the worktree.
    #[test]
    fn r35_a_proof_made_for_another_worktree_primary_or_policy_is_refused() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(fx.repo.path(), &["branch", "feat2"]);
        git_fixture(fx.repo.path(), &["branch", "feat3"]);
        let b_path = fx.wt_holder.path().join("b");
        git_fixture(
            fx.repo.path(),
            &["worktree", "add", "-q", b_path.to_str().unwrap(), "feat2"],
        );
        let d = fx.wt_holder.path().join("d");
        let e = fx.wt_holder.path().join("e");
        for path in [&d, &e] {
            git_fixture(
                fx.repo.path(),
                &[
                    "worktree",
                    "add",
                    "-q",
                    "--detach",
                    path.to_str().unwrap(),
                    "main",
                ],
            );
        }
        let c = fx.wt_holder.path().join("c");
        git_fixture(
            fx.repo.path(),
            &[
                "worktree",
                "add",
                "-q",
                "--orphan",
                "-b",
                "orph",
                c.to_str().unwrap(),
            ],
        );
        let repo = fx.open();
        let primary = crate::primary::workdir(&repo).unwrap();
        let main_tree = repo
            .find_reference("refs/heads/main")
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .tree_id();

        let a = predicate(&repo, "feat").unwrap();
        let b = predicate(&repo, "feat2").unwrap();
        let no_tree = predicate(&repo, "feat3").unwrap();
        assert!(a.worktree().is_some() && b.worktree().is_some() && no_tree.worktree().is_none());
        let a_path = a.worktree().unwrap().to_path_buf();
        let survives_a_and_b = || {
            assert!(a_path.exists() && b_path.exists());
            assert!(
                branch_exists(fx.repo.path(), "feat") && branch_exists(fx.repo.path(), "feat2")
            );
            for name in ["wt", "b"] {
                assert!(fx.repo.path().join(".git/worktrees").join(name).exists());
            }
        };

        // execute: B's receipt with A's proof, and with the no-worktree proof.
        let err = execute(&repo, &b, test_proof(&repo, &a)).unwrap_err();
        assert_proof_refusal(&err, "the worktree");
        let none_proof = crate::memory::no_worktree_proof(&no_tree).unwrap();
        let err = execute(&repo, &b, none_proof).unwrap_err();
        assert_proof_refusal(&err, "the worktree");
        // execute_staged: the same two, typed as nothing modified.
        for wrong in [
            test_proof(&repo, &a),
            crate::memory::no_worktree_proof(&no_tree).unwrap(),
        ] {
            let Err(ExecuteError::NothingModified(err)) = execute_staged(&repo, &b, wrong) else {
                panic!("expected NothingModified");
            };
            assert_proof_refusal(&err, "the worktree");
        }
        // The primary: a check that was given A's own root as its primary.
        let err = execute(&repo, &a, proof_with(&repo, &a_path, &a_path, None)).unwrap_err();
        assert_proof_refusal(&err, "the primary checkout");
        // The policy: A's population fed main's tip tree.
        let err = execute(
            &repo,
            &a,
            proof_with(&repo, &primary, &a_path, Some(main_tree)),
        )
        .unwrap_err();
        assert_proof_refusal(&err, "the ignore policy");
        let Err(ExecuteError::NothingModified(err)) = execute_staged(
            &repo,
            &a,
            proof_with(&repo, &primary, &a_path, Some(main_tree)),
        ) else {
            panic!("expected NothingModified");
        };
        assert_proof_refusal(&err, "the ignore policy");
        survives_a_and_b();

        // worktree_execute: D and E.
        let rd = receipt(&fx, &d);
        let re = receipt(&fx, &e);
        let err = worktree_execute(&repo, &re, worktree_proof(&repo, &rd)).unwrap_err();
        assert_proof_refusal(&err, "the worktree");
        let err = worktree_execute(&repo, &rd, proof_with(&repo, &d, &d, None)).unwrap_err();
        assert_proof_refusal(&err, "the primary checkout");
        // C: the no-commit case carries the trunk's tree as its policy.
        let rc = receipt(&fx, &c);
        assert_eq!(rc.no_commit_policy(), Some(main_tree));
        let err = worktree_execute(&repo, &rc, proof_with(&repo, &primary, &c, None)).unwrap_err();
        assert_proof_refusal(&err, "the ignore policy");
        for (path, name) in [(&d, "d"), (&e, "e"), (&c, "c")] {
            assert!(path.exists(), "{name}");
            assert!(
                fx.repo.path().join(".git/worktrees").join(name).exists(),
                "{name}"
            );
        }

        // Controls: the matching proofs remove.
        execute(&repo, &a, proof_with(&repo, &primary, &a_path, None)).unwrap();
        assert!(!a_path.exists() && !branch_exists(fx.repo.path(), "feat"));
        worktree_execute(&repo, &rc, worktree_proof(&repo, &rc)).unwrap();
        assert!(!c.exists());
        assert!(b_path.exists(), "B was never the target");
    }

    /// R35, unit: `no_worktree_proof` returns none for a receipt that names a
    /// worktree. For a landed branch with no worktree it returns a proof, and
    /// `execute` given that proof deletes the branch.
    #[test]
    fn r35_the_no_worktree_proof_exists_only_for_a_receipt_with_no_worktree() {
        let fx = build();
        git_fixture(fx.repo.path(), &["merge", "-q", "--ff-only", "feat"]);
        git_fixture(fx.repo.path(), &["branch", "bare"]);
        let repo = fx.open();
        let with_tree = predicate(&repo, "feat").unwrap();
        assert!(crate::memory::no_worktree_proof(&with_tree).is_none());

        let bare = predicate(&repo, "bare").unwrap();
        let proof = crate::memory::no_worktree_proof(&bare).expect("a branch with no worktree");
        execute(&repo, &bare, proof).unwrap();
        assert!(!branch_exists(fx.repo.path(), "bare"));
    }
}
