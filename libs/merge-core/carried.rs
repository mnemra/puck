//! The carry's proof (`docs/specs/2026-09-17-agent-memory-carry.md` R35),
//! alone in its own module so the checks that pin its construction range over
//! a file that holds nothing else. The module is private; the type is
//! re-exported as `merge_core::memory::MemoryCarried`.

/// Proof that R21's check passed for one worktree, against one primary
/// checkout, under one ignore policy. Every entry point of
/// `merge_core::cleanup` that can remove a worktree takes one by value and
/// compares all three before it removes anything, so a removal cannot run on
/// an uncarried store, a proof cannot be spent twice, and a proof made for one
/// worktree, primary or policy cannot remove another.
///
/// It is made only by the check and by `memory::no_worktree_proof`; no field
/// is public, and it implements neither `Clone`, `Copy` nor `Default`.
///
/// ```no_run
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, p1);
///     cleanup::execute_staged(repo, r2, p2);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1);
///     cleanup::execute_staged(repo, r2, p2);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, p1);
///     cleanup::execute_staged(repo, r2);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, p1);
///     cleanup::execute_staged(repo, r2, p2);
///     cleanup::worktree_execute(repo, w1);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, MemoryCarried::default());
///     cleanup::execute_staged(repo, r2, p2);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, p1.clone());
///     cleanup::execute_staged(repo, r2, p2);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, p1);
///     cleanup::execute_staged(repo, r2, p1);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::cleanup::{self, DeleteReceipt, WorktreeReceipt};
/// use merge_core::memory::MemoryCarried;
/// fn spend(repo: &git2::Repository, r1: &DeleteReceipt, r2: &DeleteReceipt, w1: &WorktreeReceipt, p1: MemoryCarried, p2: MemoryCarried, p3: MemoryCarried) {
///     cleanup::execute(repo, r1, MemoryCarried { primary: std::path::PathBuf::new(), worktree: None, policy: None });
///     cleanup::execute_staged(repo, r2, p2);
///     cleanup::worktree_execute(repo, w1, p3);
/// }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct MemoryCarried {
    /// The primary checkout's root the check was given. Empty when the proof
    /// records no worktree.
    primary: std::path::PathBuf,
    /// The worktree root the population was computed from; `None` when the
    /// proof is for a branch with no worktree.
    worktree: Option<std::path::PathBuf>,
    /// The no-commit policy tree the population was fed, if any.
    policy: Option<git2::Oid>,
}

impl MemoryCarried {
    /// The primary checkout's root the check was given.
    #[must_use]
    pub fn primary(&self) -> &std::path::Path {
        &self.primary
    }

    /// The worktree root the population was computed from, or `None`.
    #[must_use]
    pub fn worktree(&self) -> Option<&std::path::Path> {
        self.worktree.as_deref()
    }

    /// The policy tree the population was fed, or `None`.
    #[must_use]
    pub fn policy(&self) -> Option<git2::Oid> {
        self.policy
    }
}

/// The one place a [`MemoryCarried`] is built. Called from
/// `libs/merge-core/memory.rs` twice: by the check and by `no_worktree_proof`.
pub(crate) fn issue_memory_carried(
    primary: std::path::PathBuf,
    worktree: Option<std::path::PathBuf>,
    policy: Option<git2::Oid>,
) -> MemoryCarried {
    MemoryCarried {
        primary,
        worktree,
        policy,
    }
}
