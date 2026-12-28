//! The crate-wide error type.
//!
//! One variant per reason identifier in `docs/specs/puck-merge.md` R7's
//! table, no more and no fewer — [`MergeError::reason_id`] and
//! [`MergeError::exit_code`] are the two methods a caller needs, and the
//! `error_codes_pin_the_table` test below (R6's own pinning requirement)
//! fails if a variant's `exit_code()` ever drifts from R7's table.
//!
//! `OperationalFailure` is the one catch-all — a `git2` call that failed
//! for a reason unrelated to any guard here (corrupt object, I/O failure,
//! malformed config). Every other variant is a distinct, named guard a
//! caller matches on or a test asserts against.

use std::path::PathBuf;

use crate::content::NotLandedReport;
use crate::topology::{
    Declaration, DeclarationFailure, RemoteRef, RoleSource, Roles, RolesFailure, UnsupportedWhy,
};

/// Every way `puck merge` can refuse, fail, or partially fail — see the
/// module doc for the one-variant-per-R7-identifier discipline.
#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    // ─── exit 1: refused — a guard predicate answered no ───
    /// R11's environment refusal: the tool's own process environment carries
    /// a variable that makes git read config, or a repository, libgit2 at
    /// `NO_SEARCH` does not. `present` holds only names, in R11's order —
    /// never a value, because `GIT_CONFIG_PARAMETERS` can carry a credential.
    #[error(
        "{} set in this process's environment — git reads config, or opens a repository, that \
         this tool's classification never sees. They must be unset for the whole procedure: \
         absent from the environment in which this call and every git command after it run, \
         not only this call's",
        present.join(", ")
    )]
    GitEnvUnsupported { present: Vec<&'static str> },

    /// R12 — CASE 2 (one remote). Line 1 names the unbuilt pieces; the three
    /// keyed lines follow. The declaration state is always `none` here,
    /// because a declaring CASE 2 refuses earlier (R53 (7), (8)).
    #[error(
        "'{}' names the GitHub repository {} — CASE 2 (GitHub-backed) is detected but not built \
         in `puck merge`. Unbuilt: push, PR creation, the merge-method intersection (repo flags \
         \u{2229} rulesets), the 403-is-not-absence check, and the post-merge mirror identity \
         assertion. Land this one by hand, or wait for CASE 2 support.\n\
         truth: {} {}\n\
         push: {} {}\n\
         declaration: none",
        remote.name, remote.owner_repo,
        remote.name, remote.owner_repo,
        remote.name, remote.owner_repo
    )]
    RemoteCaseUnbuilt { remote: RemoteRef },

    /// R12 — CASE 2-fork (the fork-role remote plus the canonical-role remote,
    /// R54). Line 1 gives each remote its role and whether that role's name is
    /// the default or the clone's override. The two fork-only pieces are the
    /// cross-repository `--head <owner>:<branch>` and the `gh api` identity
    /// check.
    #[error(
        "'{}' ({}) holds the canonical role ({} name) and '{}' ({}) holds the fork role ({} \
         name) — CASE 2-fork (a fork of the canonical repository) is detected but not built in \
         `puck merge`. Unbuilt: push, PR creation (the cross-repository `--head \
         <owner>:<branch>`), the merge-method intersection (repo flags \u{2229} rulesets), the \
         403-is-not-absence check, the post-merge mirror identity assertion, and the `gh api` \
         identity check that the fork is GitHub's fork of the canonical repository. STOP and \
         hand back with this reason id: no procedure for this shape is available yet.\n\
         truth: {} {}\n\
         push: {} {}\n\
         declaration: {}",
        truth.name, truth.owner_repo, roles.canonical().source().word(),
        push.name, push.owner_repo, roles.fork().source().word(),
        truth.name, truth.owner_repo,
        push.name, push.owner_repo,
        declaration.as_line_value()
    )]
    RemoteForkUnbuilt {
        truth: RemoteRef,
        push: RemoteRef,
        /// Boxed: with the roles inline this is the variant that pushes
        /// `MergeError` past `clippy::result_large_err`, and every
        /// `Result<_, MergeError>` in the crate pays for its size.
        roles: Box<Roles>,
        declaration: Declaration,
    },

    /// R53 (8): `main` declares the fork shape and the remotes are CASE 1 or
    /// CASE 2. One line, no keyed lines.
    #[error(
        "`.puck-merge.toml` on main declares `landing = \"fork\"`, but {} — this repository \
         expects remotes {fork} and {canonical}, where {canonical} (the canonical-role remote) \
         names the canonical repository and {fork} (the fork-role remote) names a repository \
         with the same name under another owner. Configure both remotes under those names.",
        remotes_clause(remotes),
        fork = roles.fork().as_str(),
        canonical = roles.canonical().as_str()
    )]
    RemoteForkRequired {
        remotes: Vec<RemoteRef>,
        roles: Roles,
    },

    /// R53 (7): a declaring repository whose canonical-role remote names
    /// another repository than the declaration's `canonical`. `role_source`
    /// is where the canonical-role name came from (R54).
    #[error(
        "`.puck-merge.toml` on main names `canonical` = {canonical}, but the canonical-role \
         remote '{}' ({} name) names {} — set that remote to the canonical repository's URL, \
         {}or land a corrected `canonical` on main.",
        remote.name, role_source.word(), remote.owner_repo,
        if matches!(role_source, RoleSource::Override) { "correct the override, " } else { "" }
    )]
    RemoteNotCanonical {
        remote: RemoteRef,
        role_source: RoleSource,
        canonical: String,
    },

    /// R54: the clone's role override is outside its grammar, at the wrong
    /// level, or names one remote for both roles. One line; the remedy is
    /// `git config --local`, not a commit on `main`.
    #[error("failed: {}: {} — {}", failed.class(), failed.detail(), failed.remedy())]
    RemoteRolesInvalid { failed: RolesFailure },

    /// R53 (4), (6): the declaration is not a regular file, or its content
    /// is outside the two-key grammar. Names the class, never a byte of the
    /// blob.
    #[error(
        "`.puck-merge.toml` on main is not a valid declaration (failed: {}){} — land a corrected \
         `.puck-merge.toml` on main.",
        failed.class(),
        if matches!(failed, DeclarationFailure::Mode) { ": the entry is not a regular file" } else { "" }
    )]
    MergeDeclarationInvalid { failed: DeclarationFailure },

    #[error(
        "remote '{name}' resolves to host '{host}', not github.com — this is a third case \
         `puck merge` does not implement"
    )]
    UnsupportedRemoteHost { name: String, host: String },

    /// R51: a set of remotes outside the closed set. Every remote is named
    /// with its normalised `owner/repo`, in ascending byte order of name, and
    /// the message gives the two role names and where each came from (R54).
    #[error(
        "the configured remotes ({}) are not a shape `puck merge` accepts. The one accepted \
         shape with more than one remote is the fork-role remote '{}' ({} name) plus the \
         canonical-role remote '{}' ({} name), naming one repository name under two owners; a \
         repository reached over several transports keeps one remote.",
        remotes.iter().map(|r| format!("{} -> {}", r.name, r.owner_repo)).collect::<Vec<_>>().join(", "),
        roles.fork().as_str(), roles.fork().source().word(),
        roles.canonical().as_str(), roles.canonical().source().word()
    )]
    RemoteShapeUnrecognised {
        remotes: Vec<RemoteRef>,
        roles: Roles,
    },

    #[error("remote '{name}' has no readable fetch URL")]
    RemoteUrlUnreadable { name: String },

    /// R50 (c): userinfo may be a credential, so the URL is never echoed.
    #[error(
        "remote '{name}' has a URL that carries userinfo, which may be a credential — use the \
         same URL without it (`git remote set-url`)"
    )]
    RemoteUrlUserinfo { name: String },

    /// R50 (b), (d), (e), (g). The message says which in words and quotes
    /// no URL byte.
    #[error("remote '{name}' {}", why.message())]
    RemoteUrlUnsupported { name: String, why: UnsupportedWhy },

    #[error(
        "'{key}' is configured but the remote it names was not returned by the repository's own \
         remote enumeration — CASE 1 cannot be established positively"
    )]
    RemoteUnenumerable { key: String },

    #[error(
        "{repo} is a linked worktree, not the primary checkout — run this from the primary \
         checkout at {primary}"
    )]
    RepoNotPrimary { repo: PathBuf, primary: PathBuf },

    /// R14 / R53 (1). `truth` is `Some` where the repository has a remote: the
    /// refusal then carries R12's `truth:` line, so the skill's route can
    /// check git's resolved URL before it contacts the remote.
    #[error(
        "refs/heads/main does not exist in {repo}{}",
        truth.as_ref().map_or_else(String::new, |t| format!("\ntruth: {} {}", t.name, t.owner_repo))
    )]
    TrunkMissing {
        repo: PathBuf,
        truth: Option<RemoteRef>,
    },

    #[error("the primary checkout at {repo} is detached (no branch checked out)")]
    PrimaryDetached { repo: PathBuf },

    #[error("the primary checkout at {repo} is on '{branch}', not 'main'")]
    PrimaryNotOnTrunk { repo: PathBuf, branch: String },

    #[error("the primary checkout at {repo} is not clean")]
    PrimaryDirty { repo: PathBuf },

    #[error("'{branch}' has no commits ahead of 'main' — nothing to land")]
    BranchNotAhead { branch: String },

    #[error(
        "'main' is not an ancestor of '{branch}' — {commits_on_main} commit(s) landed on 'main' \
         since this branch started. Recover with: `{rebase_cmd}`, then re-run `puck merge land`."
    )]
    BaseMoved {
        branch: String,
        commits_on_main: usize,
        rebase_cmd: String,
    },

    #[error("worktree at {path} is not clean")]
    WorktreeDirty { path: PathBuf },

    #[error(
        "'{branch}' carries {count} commits ahead of 'main' and neither --message-file nor \
         --as-is was given — the landed shape must be declared explicitly"
    )]
    ShapeUndeclared { branch: String, count: usize },

    #[error(
        "the following commit(s) on '{branch}' carry no task number (`#` followed by digits): \
         {}",
        offending.join(", ")
    )]
    CommitTaskNumberMissing {
        branch: String,
        offending: Vec<String>,
    },

    #[error("no committer identity configured (user.name / user.email)")]
    CommitIdentityMissing,

    #[error("'main' moved during this run — re-run `puck merge land`")]
    TrunkMovedDuringRun,

    #[error("'{branch}' is checked out in the primary checkout at {repo}")]
    BranchCheckedOutInPrimary { repo: PathBuf, branch: String },

    /// R36's `landed` conjunct answered no: an entry of the branch's
    /// committed population (R45 (a)) or of its worktree's working-tree
    /// population (R45 (b)) is not on `main`. R46's body, one report for both
    /// populations.
    #[error("{branch}: {report}")]
    BranchNotLanded {
        branch: String,
        report: Box<NotLandedReport>,
    },

    /// R47's sibling of [`MergeError::BranchNotLanded`]: the same body, the
    /// worktree's recorded path as its target.
    #[error("{}: {report}", path.display())]
    WorktreeNotLanded {
        path: PathBuf,
        report: Box<NotLandedReport>,
    },

    /// R47: `delete-worktree` was given a worktree whose HEAD is a branch.
    /// That branch's own predicate must run, so the verb is `delete-branch`.
    #[error(
        "the worktree at {} holds branch '{branch}' — remove the branch and its worktree together \
         with `puck merge delete-branch --branch {}`",
        path.display(),
        crate::support::shell_quote(branch)
    )]
    WorktreeHasBranch { path: PathBuf, branch: String },

    /// `#3641` M1 (spec-silent; a sibling of `base-moved` and
    /// `trunk-moved-during-run`): `delete-worktree` re-read the worktree's
    /// registered HEAD immediately before its first destructive step and it
    /// is no longer what the predicate proved landed. Exit 1 — nothing was
    /// modified.
    #[error(
        "the worktree at {} moved after it was checked ({was} -> {now}) — nothing was removed; \
         re-run `puck merge delete-worktree` to check the new state",
        path.display()
    )]
    WorktreeMoved {
        path: PathBuf,
        was: String,
        now: String,
    },

    /// R48 / `docs/specs/2026-09-17-agent-memory-carry.md` R21 (the check after
    /// the carry, `#4138`): an ignored file under `.claude/agent-memory/` that
    /// is neither byte-equal to the primary store's copy nor held by a
    /// `.carried-*` sidecar there (a `MEMORY.md` passes by line containment),
    /// when the carry wrote nothing. Exit 1 — nothing was modified, so the
    /// recovery lines are keyed `carry:` and never `recover:` (R37, R44).
    /// When the carry did write, the same failure is `MemoryHarvestFailed`.
    #[error("{}", memory_uncarried_message(worktree, files))]
    MemoryUncarried {
        worktree: PathBuf,
        files: Vec<crate::memory::UncarriedFile>,
    },

    /// `docs/specs/2026-09-17-agent-memory-carry.md` R29 / R31 / R21 (puck-merge
    /// R48): the carry failed. Exit 3 when it wrote nothing into the primary
    /// store, exit 4 when it wrote anything — a created directory, a placed or
    /// appended file, or a temporary file it could not remove (§6.2). The
    /// message is the reason; stderr carries one `written: <path>` line per
    /// written path, then the `carry:` lines of any file R21's check failed.
    #[error("{}", memory_harvest_failed_message(message, written, carry_lines))]
    MemoryHarvestFailed {
        message: String,
        written: Vec<PathBuf>,
        carry_lines: Vec<String>,
    },

    /// R47: another registration's directory lies under the worktree to be
    /// removed, and R38's removal would take it with it.
    #[error(
        "the worktree at {} contains another registered worktree at {} — removing it would \
         delete that one too",
        path.display(),
        nested.display()
    )]
    WorktreeContainsWorktree { path: PathBuf, nested: PathBuf },

    // ─── exit 2: invalid invocation ───
    #[error("{path} is not the root of a git repository")]
    NotARepository { path: PathBuf },

    #[error("no such branch '{name}' (refs/heads/{name})")]
    BranchNotFound { name: String },

    #[error("'main' is the trunk, not a branch to land or delete")]
    BranchIsTrunk,

    /// R47: `--worktree` names no registration, or names one whose directory
    /// is gone (`registration` is then `Some`, and `git worktree prune` is
    /// the operator's command for it).
    #[error("{}", worktree_not_found_message(path, registration.as_deref(), repo))]
    WorktreeNotFound {
        path: PathBuf,
        registration: Option<PathBuf>,
        repo: PathBuf,
    },

    #[error("failed to read message file {path}: {source}")]
    MessageUnreadable {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("the message file is empty or whitespace-only after cleanup — no subject")]
    MessageEmptySubject,

    #[error("the message carries no task number (`#` followed by digits)")]
    MessageTaskNumberMissing,

    // ─── exit 3: operational failure — the tool cannot determine the answer ───
    #[error("{context}: {source}")]
    OperationalFailure {
        context: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },

    /// #4057 — the worktree's `locked` entry exists but cannot be read, so
    /// whether the worktree is locked cannot be determined (R6 exit 3: the
    /// tool cannot determine the answer, and nothing was modified). libgit2's
    /// own prune would have treated this as prunable.
    #[error(
        "the lock on the worktree at {} ({}) exists but cannot be read ({reason}) — nothing was \
         removed. {}",
        path.display(),
        lock.display(),
        lock_recovery(lock, reason, *permission_denied, *git_cannot_read)
    )]
    WorktreeLockUnreadable {
        path: PathBuf,
        lock: PathBuf,
        reason: String,
        /// The failure was `PermissionDenied`: only then does restoring
        /// read permission lead anywhere. A dangling symlink, a FIFO or a
        /// directory is not a permission problem.
        permission_denied: bool,
        /// `worktree::lock_git_cannot_read` of the cause (R37): `rm -r` is
        /// offered only where git itself cannot read the entry.
        git_cannot_read: bool,
    },

    /// `#4346` — the worktree's `locked` entry is a readable regular file:
    /// the worktree is held. A guard's no, not an apparatus failure (R6
    /// exit 3, R7), and nothing was modified. `reason` is the file's exact
    /// bytes; the text drops one trailing newline and renders the rest with
    /// [`crate::memory::escape_path`]. Names no verb (`MergeError` does not
    /// know its caller, `#4405`).
    #[error("{}", worktree_locked_message(path, commondir, reason))]
    WorktreeLocked {
        path: PathBuf,
        commondir: PathBuf,
        reason: Vec<u8>,
    },

    /// #4057 (Warden) — an entry under `<commondir>/worktrees/` that libgit2's
    /// worktree list did not return (it silently drops a registration it
    /// cannot validate). Whether it holds a branch cannot be determined, so
    /// nothing is removed or deleted (R6 exit 3).
    #[error(
        "the worktree registration {} exists on disk but libgit2's worktree list does not \
         return it ({}) — whether it holds a branch cannot be determined, nothing was \
         changed. {}",
        registration.display(),
        problems_clause(problems),
        registration_recovery(registration, *locked, worktree.as_deref())
    )]
    WorktreeRegistrationUnlisted {
        registration: PathBuf,
        /// What is missing or unreadable among `commondir`, `gitdir`, `HEAD`.
        problems: Vec<String>,
        /// A `locked` entry exists (a crashed `git worktree add` leaves
        /// `initializing`); `git worktree prune` alone does nothing then.
        locked: bool,
        /// The worktree path, when the registration's `gitdir` file names it.
        worktree: Option<PathBuf>,
    },

    // ─── exit 4: modified, then failed ───
    /// A worktree removal step started and did not complete (R37, R44,
    /// R47). One identifier, one variant: the state the failure left is the
    /// [`RemoveFailure`] field. Both verbs run steps (1) and (2) as tool code
    /// (directory first, then registration, each read back), so the two
    /// states R44 makes reachable are the only values, and the combination it
    /// makes unreachable (directory standing, registration gone) has none.
    /// `delete-branch` carries a [`RemoveSubject::Branch`]; `delete-worktree`
    /// a [`RemoveSubject::Detached`].
    #[error("{}", remove_failed_message(path, *failure, cause.as_deref()))]
    WorktreeRemoveFailed {
        path: PathBuf,
        registration: PathBuf,
        subject: RemoveSubject,
        failure: RemoveFailure,
        /// The failing entry and the OS error, where step (1) or (2) has one
        /// to name (R37: the first line names the entry that could not go).
        cause: Option<Box<str>>,
    },

    #[error("syncing the primary checkout to the delivery tip failed: {reason}")]
    CheckoutSyncFailed { reason: String },

    #[error("'main' landed at the delivery tip, but updating '{branch}' to match failed")]
    BranchRefUpdateFailed { branch: String },

    #[error("verify command exited {status}: `{command}`")]
    VerifyFailed { command: String, status: i32 },

    #[error("failed to spawn the verify command `{command}`: {source}")]
    VerifySpawnFailed {
        command: String,
        #[source]
        source: std::io::Error,
    },

    #[error(
        "{}deleting '{branch}' failed — expected tip {tip}, current value {}",
        worktree_clause(path.as_deref()),
        current.map_or_else(|| "none (the ref no longer exists)".to_string(), |c| c.to_string())
    )]
    BranchDeleteFailed {
        path: Option<PathBuf>,
        branch: String,
        /// The branch's tip SHA, captured before the destructive steps —
        /// the CLI layer's `recover:`/`tip:` stderr lines need it and the
        /// branch ref no longer resolves to anything once this fires.
        tip: git2::Oid,
        /// R37 revision 2 — the ref's CURRENT value at the moment the
        /// delete refused: `None` when a competing process deleted it
        /// outright; `Some` (equal to `tip` or not) when it survives.
        /// This is what lets the CLI print a re-attach instruction
        /// instead of a `branch <name> <tip>` recreate that would error
        /// "already exists" against a branch that never left (5039 H1).
        current: Option<git2::Oid>,
    },
}

/// What a worktree removal was removing the worktree *for* (R44's `tip:`).
#[derive(Debug, Clone)]
pub enum RemoveSubject {
    /// `delete-branch`: the branch, the tip it captured, and the ref's value
    /// read back after the failure (R44's `current:`; `None` is `gone`).
    Branch(Box<BranchSubject>),
    /// `delete-worktree`: the detached HEAD's object id, `None` in the
    /// no-commit case (`tip: none`).
    Detached { tip: Option<git2::Oid> },
}

/// [`RemoveSubject::Branch`]'s payload, boxed so [`MergeError`] stays under
/// clippy's `result_large_err` bound.
#[derive(Debug, Clone)]
pub struct BranchSubject {
    pub name: String,
    pub tip: git2::Oid,
    /// The ref's value read back after the failure (`None` is `gone`).
    pub current: Option<git2::Oid>,
}

/// The state a failed removal left — R44's reachable rows. R44's
/// `removed` / `removed` row is a success, not a failure, so it is not a
/// value of this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveFailure {
    /// `directory: … not completed`, `registration: … intact` — step (1)
    /// failed.
    DirectoryNotCompleted,
    /// `directory: … removed`, `registration: … intact` — step (2) failed.
    RegistrationIntact,
}

fn remove_failed_message(
    path: &std::path::Path,
    failure: RemoveFailure,
    cause: Option<&str>,
) -> String {
    let because = cause.map_or_else(String::new, |c| format!(" ({c})"));
    match failure {
        RemoveFailure::DirectoryNotCompleted => format!(
            "removing the directory of the worktree at {} did not complete{because} — its \
             registration is intact",
            path.display()
        ),
        RemoveFailure::RegistrationIntact => format!(
            "the directory of the worktree at {} was removed but removing its registration did \
             not complete{because}",
            path.display()
        ),
    }
}

fn worktree_not_found_message(
    path: &std::path::Path,
    registration: Option<&std::path::Path>,
    repo: &std::path::Path,
) -> String {
    match registration {
        None => format!(
            "no registered worktree is at {} (the primary checkout and a directory inside a \
             worktree are not worktrees)",
            path.display()
        ),
        Some(reg) => format!(
            "the worktree registered at {} ({}) has no directory — nothing to classify; clear \
             the registration with `git -C {} worktree prune`",
            path.display(),
            reg.display(),
            crate::support::shell_quote_path(repo)
        ),
    }
}

fn memory_uncarried_message(
    worktree: &std::path::Path,
    files: &[crate::memory::UncarriedFile],
) -> String {
    let mut out = crate::memory::uncarried_summary(worktree, files);
    for f in files {
        out.push_str("\ncarry: ");
        out.push_str(&f.carry_command());
    }
    out
}

/// The `written: <path>` line the carry's refusals print for each path it
/// wrote (carry spec §6.2), formatted in this one place so the verbs and the
/// error text cannot drift apart.
#[must_use]
pub fn written_line(path: &std::path::Path) -> String {
    format!("written: {}", path.display())
}

/// [`MergeError::MemoryHarvestFailed`]'s text: the reason, then one
/// `written:` line per written path in the order the carry wrote them, then
/// the `carry:` lines.
fn memory_harvest_failed_message(
    message: &str,
    written: &[PathBuf],
    carry_lines: &[String],
) -> String {
    let mut out = message.to_string();
    for path in written {
        out.push('\n');
        out.push_str(&written_line(path));
    }
    for line in carry_lines {
        out.push_str("\ncarry: ");
        out.push_str(line);
    }
    out
}

/// [`MergeError::WorktreeLockUnreadable`]'s recovery sentence. Restoring
/// permission leads only where the failure was a permission one; the `rm`
/// fallback always carries the stale-lock caveat — the lock may be live.
fn lock_recovery(
    lock: &std::path::Path,
    cause: &str,
    permission_denied: bool,
    git_cannot_read: bool,
) -> String {
    let q = crate::support::shell_quote_path(lock);
    if !git_cannot_read {
        // Git reads this entry as a lock (or the cause is not one it fails
        // on): `rm -r` would delete a lock git honours.
        return format!("Recover: {cause}; inspect {q}, then re-run the command");
    }
    let rm = format!(
        "once you have confirmed the lock is stale, `rm -r {q}` removes a lock that is a \
         directory, symlink or FIFO"
    );
    if permission_denied {
        format!(
            "Recover: restore read permission on {q} (the lock's reason then shows); or {rm}, \
             then re-run the command"
        )
    } else {
        format!("Recover: {rm}, then re-run the command")
    }
}

/// [`MergeError::WorktreeLocked`]'s one-line text: the reason (one trailing
/// newline removed, the rest escaped; none named when the file is empty) and
/// the unlock handle.
fn worktree_locked_message(
    path: &std::path::Path,
    commondir: &std::path::Path,
    reason: &[u8],
) -> String {
    let shown = reason.strip_suffix(b"\n").unwrap_or(reason);
    let named = if shown.is_empty() {
        String::new()
    } else {
        format!(" ({})", crate::memory::escape_path(shown))
    };
    format!(
        "the worktree at {} is locked{named} — not removed. Recover with: `git --git-dir {} \
         worktree unlock {}` if the lock is stale, then re-run the command",
        path.display(),
        crate::support::shell_quote_path(commondir),
        crate::support::shell_quote_path(path),
    )
}

fn problems_clause(problems: &[String]) -> String {
    if problems.is_empty() {
        "cause not determined".to_string()
    } else {
        problems.join(", ")
    }
}

/// [`MergeError::WorktreeRegistrationUnlisted`]'s way out. `git worktree
/// prune` does nothing for a locked entry, and treats a registration it
/// cannot traverse as stale (Warden saw it try to delete a live worktree's
/// registration under mode 600) — both belong in the text.
fn registration_recovery(
    registration: &std::path::Path,
    locked: bool,
    worktree: Option<&std::path::Path>,
) -> String {
    let wt = worktree.map_or_else(
        || "<worktree path>".to_string(),
        crate::support::shell_quote_path,
    );
    let warn = format!(
        "⚠ `git worktree prune` treats a registration it cannot traverse as stale: restore \
         read/search permission on {} first, and never prune while a live worktree's \
         registration is unreadable",
        crate::support::shell_quote_path(registration)
    );
    if locked {
        format!(
            "Recover: the entry is locked, so prune alone does nothing — `git worktree unlock {wt}` \
             then `git worktree prune`, then re-run. {warn}"
        )
    } else {
        format!(
            "Recover: restore permission on it, or `git worktree prune` if it is stale, then re-run. {warn}"
        )
    }
}

/// The remotes clause of [`MergeError::RemoteForkRequired`] (R53 (8)): each
/// configured remote with its normalised `owner/repo`, or the statement that
/// there is none.
fn remotes_clause(remotes: &[RemoteRef]) -> String {
    if remotes.is_empty() {
        return "the repository has no remote".to_string();
    }
    let each: Vec<String> = remotes
        .iter()
        .map(|r| format!("'{}' ({})", r.name, r.owner_repo))
        .collect();
    format!("the configured remote is {}", each.join(", "))
}

/// The leading clause of [`MergeError::BranchDeleteFailed`]'s message: what
/// the worktree limb actually did before the ref delete failed.
fn worktree_clause(path: Option<&std::path::Path>) -> String {
    path.map_or_else(String::new, |p| {
        format!("worktree at {} was removed, but ", p.display())
    })
}

impl MergeError {
    /// The process exit code R6's table maps this variant to.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::GitEnvUnsupported { .. }
            | Self::RemoteCaseUnbuilt { .. }
            | Self::RemoteForkUnbuilt { .. }
            | Self::RemoteForkRequired { .. }
            | Self::RemoteNotCanonical { .. }
            | Self::RemoteRolesInvalid { .. }
            | Self::MergeDeclarationInvalid { .. }
            | Self::UnsupportedRemoteHost { .. }
            | Self::RemoteShapeUnrecognised { .. }
            | Self::RemoteUrlUnreadable { .. }
            | Self::RemoteUrlUserinfo { .. }
            | Self::RemoteUrlUnsupported { .. }
            | Self::RemoteUnenumerable { .. }
            | Self::RepoNotPrimary { .. }
            | Self::TrunkMissing { .. }
            | Self::PrimaryDetached { .. }
            | Self::PrimaryNotOnTrunk { .. }
            | Self::PrimaryDirty { .. }
            | Self::BranchNotAhead { .. }
            | Self::BaseMoved { .. }
            | Self::WorktreeDirty { .. }
            | Self::ShapeUndeclared { .. }
            | Self::CommitTaskNumberMissing { .. }
            | Self::CommitIdentityMissing
            | Self::TrunkMovedDuringRun
            | Self::BranchCheckedOutInPrimary { .. }
            | Self::BranchNotLanded { .. }
            | Self::WorktreeNotLanded { .. }
            | Self::WorktreeHasBranch { .. }
            | Self::WorktreeMoved { .. }
            | Self::MemoryUncarried { .. }
            | Self::WorktreeContainsWorktree { .. } => 1,

            Self::NotARepository { .. }
            | Self::BranchNotFound { .. }
            | Self::BranchIsTrunk
            | Self::WorktreeNotFound { .. }
            | Self::MessageUnreadable { .. }
            | Self::MessageEmptySubject
            | Self::MessageTaskNumberMissing => 2,

            Self::OperationalFailure { .. }
            | Self::WorktreeLocked { .. }
            | Self::WorktreeLockUnreadable { .. }
            | Self::WorktreeRegistrationUnlisted { .. } => 3,

            // Keyed on what the tool can read back: nothing written is 3, a
            // written path (a created directory included) is 4 (R6).
            Self::MemoryHarvestFailed { written, .. } => {
                if written.is_empty() {
                    3
                } else {
                    4
                }
            }

            Self::CheckoutSyncFailed { .. }
            | Self::WorktreeRemoveFailed { .. }
            | Self::BranchRefUpdateFailed { .. }
            | Self::VerifyFailed { .. }
            | Self::VerifySpawnFailed { .. }
            | Self::BranchDeleteFailed { .. } => 4,
        }
    }

    /// The stable `<reason-id>` R7 requires as the first token of stderr's
    /// first line. Closed set — every variant maps to exactly one.
    #[must_use]
    pub fn reason_id(&self) -> &'static str {
        match self {
            Self::GitEnvUnsupported { .. } => "git-env-unsupported",
            Self::RemoteCaseUnbuilt { .. } => "remote-case-unbuilt",
            Self::RemoteForkUnbuilt { .. } => "remote-fork-unbuilt",
            Self::RemoteForkRequired { .. } => "remote-fork-required",
            Self::RemoteNotCanonical { .. } => "remote-not-canonical",
            Self::RemoteRolesInvalid { .. } => "remote-roles-invalid",
            Self::MergeDeclarationInvalid { .. } => "merge-declaration-invalid",
            Self::UnsupportedRemoteHost { .. } => "unsupported-remote-host",
            Self::RemoteShapeUnrecognised { .. } => "remote-shape-unrecognised",
            Self::RemoteUrlUnreadable { .. } => "remote-url-unreadable",
            Self::RemoteUrlUserinfo { .. } => "remote-url-userinfo",
            Self::RemoteUrlUnsupported { .. } => "remote-url-unsupported",
            Self::RemoteUnenumerable { .. } => "remote-unenumerable",
            Self::RepoNotPrimary { .. } => "repo-not-primary",
            Self::TrunkMissing { .. } => "trunk-missing",
            Self::PrimaryDetached { .. } => "primary-detached",
            Self::PrimaryNotOnTrunk { .. } => "primary-not-on-trunk",
            Self::PrimaryDirty { .. } => "primary-dirty",
            Self::BranchNotAhead { .. } => "branch-not-ahead",
            Self::BaseMoved { .. } => "base-moved",
            Self::WorktreeDirty { .. } => "worktree-dirty",
            Self::ShapeUndeclared { .. } => "shape-undeclared",
            Self::CommitTaskNumberMissing { .. } => "commit-task-number-missing",
            Self::CommitIdentityMissing => "commit-identity-missing",
            Self::TrunkMovedDuringRun => "trunk-moved-during-run",
            Self::BranchCheckedOutInPrimary { .. } => "branch-checked-out-in-primary",
            Self::BranchNotLanded { .. } => "branch-not-landed",
            Self::WorktreeNotLanded { .. } => "worktree-not-landed",
            Self::WorktreeHasBranch { .. } => "worktree-has-branch",
            Self::WorktreeMoved { .. } => "worktree-moved",
            Self::MemoryUncarried { .. } => "memory-uncarried",
            Self::MemoryHarvestFailed { .. } => "memory-harvest-failed",
            Self::WorktreeContainsWorktree { .. } => "worktree-contains-worktree",

            Self::NotARepository { .. } => "not-a-repository",
            Self::BranchNotFound { .. } => "branch-not-found",
            Self::BranchIsTrunk => "branch-is-trunk",
            Self::WorktreeNotFound { .. } => "worktree-not-found",
            Self::MessageUnreadable { .. } => "message-unreadable",
            Self::MessageEmptySubject => "message-empty-subject",
            Self::MessageTaskNumberMissing => "message-task-number-missing",

            Self::OperationalFailure { .. } => "operational-failure",
            Self::WorktreeLocked { .. } => "worktree-locked",
            Self::WorktreeLockUnreadable { .. } => "worktree-lock-unreadable",
            Self::WorktreeRegistrationUnlisted { .. } => "worktree-registration-unlisted",

            Self::WorktreeRemoveFailed { .. } => "worktree-remove-failed",
            Self::CheckoutSyncFailed { .. } => "checkout-sync-failed",
            Self::BranchRefUpdateFailed { .. } => "branch-ref-update-failed",
            Self::VerifyFailed { .. } | Self::VerifySpawnFailed { .. } => "verify-failed",
            Self::BranchDeleteFailed { .. } => "branch-delete-failed",
        }
    }

    /// Formats the required `<reason-id>: <message>` first stderr line.
    #[must_use]
    pub fn stderr_line(&self) -> String {
        format!("{}: {self}", self.reason_id())
    }

    /// Builds an [`MergeError::OperationalFailure`] — the public
    /// constructor for the CLI layer (`cmd/puck/merge.rs`), which performs
    /// its own read-only `git2` calls (e.g. reading a delivered commit's
    /// summary for the report) and needs the same catch-all mapping this
    /// crate's internal `op_err` gives every other module.
    #[must_use]
    pub fn from_operational(context: impl Into<String>, source: git2::Error) -> Self {
        Self::OperationalFailure {
            context: context.into(),
            source: Box::new(source),
        }
    }
}

/// Wraps a `git2` call that failed for an operational reason unrelated to
/// any named guard (corrupt object, I/O, malformed config) into
/// [`MergeError::OperationalFailure`].
pub(crate) fn op_err(context: impl Into<String>) -> impl FnOnce(git2::Error) -> MergeError {
    let context = context.into();
    move |source| MergeError::OperationalFailure {
        context,
        source: Box::new(source),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{Class, ReportedEntry, State};

    /// R6's revised pinning requirement (revision 2): every variant's exit
    /// code is asserted against R7's table via an EXHAUSTIVE match, not a
    /// hand-maintained `(&str, i32)` list keyed on `reason_id()`. ⛔ The
    /// defect this replaces (5035 M3): 30 variants against 29 samples,
    /// `VerifySpawnFailed` in neither list, invisible because it shares its
    /// `reason_id` ("verify-failed") with `VerifyFailed` — the OLD test's
    /// own lookup (`find(|(id, _)| *id == sample.reason_id())`) can never
    /// notice a variant with no sample at all, because a variant that is
    /// never constructed never asks the lookup anything. Keying on the
    /// variant itself, via a `match` the compiler refuses to accept as
    /// non-exhaustive, makes a forgotten arm a compile error rather than a
    /// silently-passing gap: add a variant to `MergeError` without adding
    /// an arm here and this file stops building.
    fn expected_exit_code(e: &MergeError) -> i32 {
        match e {
            MergeError::GitEnvUnsupported { .. } => 1,
            MergeError::RemoteCaseUnbuilt { .. } => 1,
            MergeError::RemoteForkUnbuilt { .. } => 1,
            MergeError::RemoteForkRequired { .. } => 1,
            MergeError::RemoteNotCanonical { .. } => 1,
            MergeError::RemoteRolesInvalid { .. } => 1,
            MergeError::MergeDeclarationInvalid { .. } => 1,
            MergeError::UnsupportedRemoteHost { .. } => 1,
            MergeError::RemoteShapeUnrecognised { .. } => 1,
            MergeError::RemoteUrlUnreadable { .. } => 1,
            MergeError::RemoteUrlUserinfo { .. } => 1,
            MergeError::RemoteUrlUnsupported { .. } => 1,
            MergeError::RemoteUnenumerable { .. } => 1,
            MergeError::RepoNotPrimary { .. } => 1,
            MergeError::TrunkMissing { .. } => 1,
            MergeError::PrimaryDetached { .. } => 1,
            MergeError::PrimaryNotOnTrunk { .. } => 1,
            MergeError::PrimaryDirty { .. } => 1,
            MergeError::BranchNotAhead { .. } => 1,
            MergeError::BaseMoved { .. } => 1,
            MergeError::WorktreeDirty { .. } => 1,
            MergeError::ShapeUndeclared { .. } => 1,
            MergeError::CommitTaskNumberMissing { .. } => 1,
            MergeError::CommitIdentityMissing => 1,
            MergeError::TrunkMovedDuringRun => 1,
            MergeError::BranchCheckedOutInPrimary { .. } => 1,
            MergeError::BranchNotLanded { .. } => 1,
            MergeError::WorktreeNotLanded { .. } => 1,
            MergeError::WorktreeHasBranch { .. } => 1,
            MergeError::WorktreeMoved { .. } => 1,
            MergeError::MemoryUncarried { .. } => 1,
            MergeError::WorktreeContainsWorktree { .. } => 1,

            MergeError::NotARepository { .. } => 2,
            MergeError::BranchNotFound { .. } => 2,
            MergeError::BranchIsTrunk => 2,
            MergeError::WorktreeNotFound { .. } => 2,
            MergeError::MessageUnreadable { .. } => 2,
            MergeError::MessageEmptySubject => 2,
            MergeError::MessageTaskNumberMissing => 2,

            MergeError::OperationalFailure { .. } => 3,
            MergeError::WorktreeLocked { .. } => 3,
            MergeError::WorktreeLockUnreadable { .. } => 3,
            MergeError::WorktreeRegistrationUnlisted { .. } => 3,
            MergeError::MemoryHarvestFailed { written, .. } => {
                if written.is_empty() {
                    3
                } else {
                    4
                }
            }

            MergeError::WorktreeRemoveFailed { .. } => 4,
            MergeError::CheckoutSyncFailed { .. } => 4,
            MergeError::BranchRefUpdateFailed { .. } => 4,
            MergeError::VerifyFailed { .. } => 4,
            MergeError::VerifySpawnFailed { .. } => 4,
            MergeError::BranchDeleteFailed { .. } => 4,
        }
    }

    /// One constructed sample per variant. Nothing here PROVES this list is
    /// exhaustive on its own (Rust has no way to enumerate an enum's
    /// variants without a derive this workspace doesn't carry) — the
    /// exhaustiveness guarantee lives in [`expected_exit_code`]'s `match`;
    /// this list exists to exercise it and R7's uniqueness/closed-set
    /// checks below.
    fn sample_report() -> NotLandedReport {
        NotLandedReport {
            total: 2,
            entries: vec![ReportedEntry {
                state: State::Untracked,
                class: Class::Absent,
                shown: "a.md".into(),
            }],
            commits: None,
        }
    }

    fn remote_ref(name: &str, owner_repo: &str) -> RemoteRef {
        RemoteRef {
            name: name.into(),
            owner_repo: owner_repo.into(),
        }
    }

    fn all_variant_samples() -> Vec<MergeError> {
        vec![
            MergeError::GitEnvUnsupported {
                present: vec!["GIT_CONFIG_SYSTEM", "GIT_DIR"],
            },
            MergeError::RemoteCaseUnbuilt {
                remote: remote_ref("origin", "o/r"),
            },
            MergeError::RemoteForkUnbuilt {
                truth: remote_ref("upstream", "o/r"),
                push: remote_ref("origin", "p/r"),
                roles: Box::new(Roles::defaults()),
                declaration: Declaration::None,
            },
            MergeError::RemoteForkRequired {
                remotes: vec![remote_ref("origin", "o/r")],
                roles: Roles::defaults(),
            },
            MergeError::RemoteNotCanonical {
                remote: remote_ref("upstream", "p/r"),
                role_source: RoleSource::Default,
                canonical: "o/r".into(),
            },
            MergeError::RemoteRolesInvalid {
                failed: RolesFailure::Keys {
                    key: "puck-roles.forks".into(),
                },
            },
            MergeError::MergeDeclarationInvalid {
                failed: DeclarationFailure::Keys,
            },
            MergeError::UnsupportedRemoteHost {
                name: "origin".into(),
                host: "gitlab.com".into(),
            },
            MergeError::RemoteShapeUnrecognised {
                remotes: vec![remote_ref("a", "o/r"), remote_ref("b", "o/r")],
                roles: Roles::defaults(),
            },
            MergeError::RemoteUrlUnreadable {
                name: "origin".into(),
            },
            MergeError::RemoteUrlUserinfo {
                name: "origin".into(),
            },
            MergeError::RemoteUrlUnsupported {
                name: "origin".into(),
                why: UnsupportedWhy::Form,
            },
            MergeError::RemoteUnenumerable {
                key: "remote.orphan.fetch".into(),
            },
            MergeError::RepoNotPrimary {
                repo: "/wt".into(),
                primary: "/repo".into(),
            },
            MergeError::TrunkMissing {
                repo: "/repo".into(),
                truth: None,
            },
            MergeError::PrimaryDetached {
                repo: "/repo".into(),
            },
            MergeError::PrimaryNotOnTrunk {
                repo: "/repo".into(),
                branch: "x".into(),
            },
            MergeError::PrimaryDirty {
                repo: "/repo".into(),
            },
            MergeError::BranchNotAhead { branch: "x".into() },
            MergeError::BaseMoved {
                branch: "x".into(),
                commits_on_main: 1,
                rebase_cmd: "git rebase main".into(),
            },
            MergeError::WorktreeDirty { path: "/wt".into() },
            MergeError::ShapeUndeclared {
                branch: "x".into(),
                count: 3,
            },
            MergeError::CommitTaskNumberMissing {
                branch: "x".into(),
                offending: vec!["abc".into()],
            },
            MergeError::CommitIdentityMissing,
            MergeError::TrunkMovedDuringRun,
            MergeError::BranchCheckedOutInPrimary {
                repo: "/repo".into(),
                branch: "x".into(),
            },
            MergeError::BranchNotLanded {
                branch: "x".into(),
                report: Box::new(sample_report()),
            },
            MergeError::WorktreeNotLanded {
                path: "/wt".into(),
                report: Box::new(sample_report()),
            },
            MergeError::WorktreeHasBranch {
                path: "/wt".into(),
                branch: "x".into(),
            },
            MergeError::WorktreeMoved {
                path: "/wt".into(),
                was: "detached at abc".into(),
                now: "detached at def".into(),
            },
            MergeError::MemoryUncarried {
                worktree: "/wt".into(),
                files: vec![crate::memory::UncarriedFile {
                    relative: ".claude/agent-memory/x/note.md".into(),
                    source: "/wt/.claude/agent-memory/x/note.md".into(),
                    destination: "/repo/.claude/agent-memory/x/note.md".into(),
                    make_directory: None,
                }],
            },
            // Both shapes of the one identifier: nothing written (exit 3) and
            // something written (exit 4).
            MergeError::MemoryHarvestFailed {
                message: "the agent-memory store lock is held by another carry".into(),
                written: vec![],
                carry_lines: vec![],
            },
            MergeError::MemoryHarvestFailed {
                message: "/repo/.claude/agent-memory/y: Permission denied".into(),
                written: vec!["/repo/.claude/agent-memory/x/a.md".into()],
                carry_lines: vec![],
            },
            MergeError::WorktreeContainsWorktree {
                path: "/wt".into(),
                nested: "/wt/target/nested".into(),
            },
            MergeError::NotARepository { path: "/x".into() },
            MergeError::BranchNotFound { name: "x".into() },
            MergeError::BranchIsTrunk,
            MergeError::WorktreeNotFound {
                path: "/wt".into(),
                registration: None,
                repo: "/repo".into(),
            },
            MergeError::MessageUnreadable {
                path: "/msg".into(),
                source: std::io::Error::other("x"),
            },
            MergeError::MessageEmptySubject,
            MergeError::MessageTaskNumberMissing,
            MergeError::OperationalFailure {
                context: "x".into(),
                source: Box::new(std::io::Error::other("x")),
            },
            MergeError::WorktreeLockUnreadable {
                path: "/wt".into(),
                lock: "/repo/.git/worktrees/wt/locked".into(),
                reason: "Is a directory (os error 21)".into(),
                permission_denied: false,
                git_cannot_read: true,
            },
            MergeError::WorktreeLocked {
                path: "/wt".into(),
                commondir: "/repo/.git".into(),
                reason: b"other\n".to_vec(),
            },
            MergeError::WorktreeRegistrationUnlisted {
                registration: "/repo/.git/worktrees/wt".into(),
                problems: vec!["commondir missing".into()],
                locked: true,
                worktree: None,
            },
            MergeError::WorktreeRemoveFailed {
                path: "/wt".into(),
                registration: "/repo/.git/worktrees/wt".into(),
                subject: RemoveSubject::Branch(Box::new(BranchSubject {
                    name: "x".into(),
                    tip: git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap(),
                    current: None,
                })),
                failure: RemoveFailure::DirectoryNotCompleted,
                cause: None,
            },
            MergeError::CheckoutSyncFailed { reason: "x".into() },
            MergeError::BranchRefUpdateFailed { branch: "x".into() },
            MergeError::VerifyFailed {
                command: "x".into(),
                status: 1,
            },
            MergeError::VerifySpawnFailed {
                command: "x".into(),
                source: std::io::Error::other("spawn failed"),
            },
            MergeError::BranchDeleteFailed {
                path: Some("/wt".into()),
                branch: "x".into(),
                tip: git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap(),
                current: Some(
                    git2::Oid::from_str("1111111111111111111111111111111111111a").unwrap(),
                ),
            },
            // 5039 blocker — the `path: None` (no worktree ever existed)
            // shape is a DISTINCT sample: `all_variant_samples` exists to
            // exercise every `expected_exit_code` arm, and R6's exit-4
            // framing on this specific shape is a spec-silent gap this
            // pass flags rather than resolves —
            // kept here as one sample, not two, since both share a
            // variant and an exit code; the field combination itself is
            // exercised directly by `cleanup`'s own unit tests.
            MergeError::BranchDeleteFailed {
                path: None,
                branch: "x".into(),
                tip: git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap(),
                current: None,
            },
        ]
    }

    #[test]
    fn error_codes_pin_the_table() {
        for sample in &all_variant_samples() {
            assert_eq!(
                sample.exit_code(),
                expected_exit_code(sample),
                "{} ({sample:?}) mapped to {} but the exhaustive table says {}",
                sample.reason_id(),
                sample.exit_code(),
                expected_exit_code(sample)
            );
        }
        // puck-merge R48: `MemoryHarvestFailed` is sampled once with no
        // written path (exit 3) and once with one (exit 4), and both carry the
        // one identifier.
        let harvest: Vec<(i32, &str)> = all_variant_samples()
            .iter()
            .filter(|s| matches!(s, MergeError::MemoryHarvestFailed { .. }))
            .map(|s| (s.exit_code(), s.reason_id()))
            .collect();
        assert_eq!(
            harvest,
            vec![(3, "memory-harvest-failed"), (4, "memory-harvest-failed")]
        );
    }

    /// The variant names in this file's own `pub enum MergeError` body: the
    /// population R6's last criterion derives the sample set from.
    fn declared_variants() -> std::collections::BTreeSet<&'static str> {
        let source = include_str!("error.rs");
        let body = source
            .split_once("pub enum MergeError {\n")
            .and_then(|(_, rest)| rest.split_once("\n}\n"))
            .map(|(body, _)| body)
            .expect("the enum body is found");
        body.lines()
            .filter(|line| {
                line.starts_with("    ")
                    && line.chars().nth(4).is_some_and(|c| c.is_ascii_uppercase())
            })
            .map(|line| {
                let name = line.trim_start();
                let end = name
                    .find(|c: char| !c.is_ascii_alphanumeric())
                    .unwrap_or(name.len());
                name.get(..end).unwrap_or(name)
            })
            .collect()
    }

    /// Declared variants that `samples` holds none of, by `Debug` name.
    fn variants_without_a_sample(samples: &[MergeError]) -> Vec<&'static str> {
        let sampled: std::collections::BTreeSet<String> = samples
            .iter()
            .map(|sample| {
                let debug = format!("{sample:?}");
                let end = debug
                    .find(|c: char| !c.is_ascii_alphanumeric())
                    .unwrap_or(debug.len());
                debug.get(..end).unwrap_or(&debug).to_string()
            })
            .collect();
        declared_variants()
            .into_iter()
            .filter(|name| !sampled.contains(*name))
            .collect()
    }

    /// R6's last criterion: the sample set is derived from the enum, not from
    /// the hand list alone. A variant with an arm in [`expected_exit_code`] but
    /// no sample is the gap the exhaustive match cannot see (5035 M3).
    #[test]
    fn every_variant_of_the_enum_has_a_sample() {
        let declared = declared_variants();
        // Positive control: the scan finds the variants this change added and
        // a long-standing one, and a population of the size the enum has.
        assert!(declared.contains("RemoteRolesInvalid"), "{declared:?}");
        assert!(declared.contains("BranchDeleteFailed"), "{declared:?}");
        assert!(declared.len() >= 45, "{} variants found", declared.len());
        let missing = variants_without_a_sample(&all_variant_samples());
        assert!(missing.is_empty(), "variants with no sample: {missing:?}");
    }

    /// The seeded control for the test above: with one variant's samples
    /// removed, the reconciliation names exactly that variant.
    #[test]
    fn a_seeded_missing_sample_is_reported() {
        let without: Vec<MergeError> = all_variant_samples()
            .into_iter()
            .filter(|sample| !matches!(sample, MergeError::RemoteRolesInvalid { .. }))
            .collect();
        assert_eq!(
            variants_without_a_sample(&without),
            vec!["RemoteRolesInvalid"]
        );
    }

    /// Roles for a test: each role overridden by the given name, or default.
    fn roles_of(fork: Option<&str>, canonical: Option<&str>) -> Roles {
        let defaults = Roles::defaults();
        let name = |given: Option<&str>, default: &crate::topology::RoleName| {
            given
                .and_then(|n| crate::topology::RoleName::overriding(n.as_bytes()))
                .unwrap_or_else(|| default.clone())
        };
        Roles::pair(
            name(fork, defaults.fork()),
            name(canonical, defaults.canonical()),
        )
        .expect("distinct names")
    }

    const FIND: &str = "`git config --show-origin --get-regexp '^puck-roles\\.'` lists every \
                        entry with the file it sits in";

    /// Exact text of the topology messages, written from R12, R51, R53 and
    /// R54, so a swapped `default`/`override` word, a dropped source or a
    /// reworded line goes red. The mixed cases (one role overridden, one
    /// default) are the ones a swapped `.source()` cannot satisfy.
    #[test]
    fn the_fork_refusal_text_is_exact_for_default_and_mixed_sources() {
        let tail = " — CASE 2-fork (a fork of the canonical repository) is detected but not built \
                    in `puck merge`. Unbuilt: push, PR creation (the cross-repository `--head \
                    <owner>:<branch>`), the merge-method intersection (repo flags \u{2229} \
                    rulesets), the 403-is-not-absence check, the post-merge mirror identity \
                    assertion, and the `gh api` identity check that the fork is GitHub's fork of \
                    the canonical repository. STOP and hand back with this reason id: no \
                    procedure for this shape is available yet.";
        let fork = |roles: Roles, declaration| MergeError::RemoteForkUnbuilt {
            truth: remote_ref("upstream", "o/r"),
            push: remote_ref("origin", "p/r"),
            roles: Box::new(roles),
            declaration,
        };
        let default = fork(Roles::defaults(), Declaration::None).stderr_line();
        assert_eq!(
            default,
            format!(
                "remote-fork-unbuilt: 'upstream' (o/r) holds the canonical role (default name) \
                 and 'origin' (p/r) holds the fork role (default name){tail}\n\
                 truth: upstream o/r\npush: origin p/r\ndeclaration: none"
            )
        );
        assert!(!default.contains("override"), "{default}");
        assert!(!default.contains("by hand"), "{default}");

        let canonical_overridden = fork(roles_of(None, Some("upstream")), Declaration::Declared);
        assert_eq!(
            canonical_overridden.stderr_line(),
            format!(
                "remote-fork-unbuilt: 'upstream' (o/r) holds the canonical role (override name) \
                 and 'origin' (p/r) holds the fork role (default name){tail}\n\
                 truth: upstream o/r\npush: origin p/r\ndeclaration: fork"
            )
        );
        let fork_overridden = fork(roles_of(Some("origin"), None), Declaration::None);
        assert_eq!(
            fork_overridden.stderr_line(),
            format!(
                "remote-fork-unbuilt: 'upstream' (o/r) holds the canonical role (default name) \
                 and 'origin' (p/r) holds the fork role (override name){tail}\n\
                 truth: upstream o/r\npush: origin p/r\ndeclaration: none"
            )
        );
    }

    #[test]
    fn the_case_2_and_trunk_missing_text_is_exact() {
        assert_eq!(
            MergeError::RemoteCaseUnbuilt {
                remote: remote_ref("origin", "o/r")
            }
            .stderr_line(),
            "remote-case-unbuilt: 'origin' names the GitHub repository o/r — CASE 2 \
             (GitHub-backed) is detected but not built in `puck merge`. Unbuilt: push, PR \
             creation, the merge-method intersection (repo flags \u{2229} rulesets), the \
             403-is-not-absence check, and the post-merge mirror identity assertion. Land this \
             one by hand, or wait for CASE 2 support.\n\
             truth: origin o/r\npush: origin o/r\ndeclaration: none"
        );
        assert_eq!(
            MergeError::TrunkMissing {
                repo: "/repo".into(),
                truth: Some(remote_ref("upstream", "o/r")),
            }
            .stderr_line(),
            "trunk-missing: refs/heads/main does not exist in /repo\ntruth: upstream o/r"
        );
    }

    #[test]
    fn the_declaration_and_canonical_text_is_exact_for_each_source() {
        let required = |remotes: Vec<RemoteRef>, roles: Roles| {
            MergeError::RemoteForkRequired { remotes, roles }.stderr_line()
        };
        assert_eq!(
            required(vec![remote_ref("origin", "o/r")], Roles::defaults()),
            "remote-fork-required: `.puck-merge.toml` on main declares `landing = \"fork\"`, but \
             the configured remote is 'origin' (o/r) — this repository expects remotes origin \
             and upstream, where upstream (the canonical-role remote) names the canonical \
             repository and origin (the fork-role remote) names a repository with the same name \
             under another owner. Configure both remotes under those names."
        );
        assert_eq!(
            required(Vec::new(), roles_of(Some("fork"), Some("mirror"))),
            "remote-fork-required: `.puck-merge.toml` on main declares `landing = \"fork\"`, but \
             the repository has no remote — this repository expects remotes fork and mirror, \
             where mirror (the canonical-role remote) names the canonical repository and fork \
             (the fork-role remote) names a repository with the same name under another owner. \
             Configure both remotes under those names."
        );
        let not_canonical = |role_source| {
            MergeError::RemoteNotCanonical {
                remote: remote_ref("upstream", "p/r"),
                role_source,
                canonical: "o/r".into(),
            }
            .stderr_line()
        };
        let default = not_canonical(RoleSource::Default);
        assert_eq!(
            default,
            "remote-not-canonical: `.puck-merge.toml` on main names `canonical` = o/r, but the \
             canonical-role remote 'upstream' (default name) names p/r — set that remote to the \
             canonical repository's URL, or land a corrected `canonical` on main."
        );
        assert!(!default.contains("override"), "{default}");
        assert_eq!(
            not_canonical(RoleSource::Override),
            "remote-not-canonical: `.puck-merge.toml` on main names `canonical` = o/r, but the \
             canonical-role remote 'upstream' (override name) names p/r — set that remote to the \
             canonical repository's URL, correct the override, or land a corrected `canonical` \
             on main."
        );
        assert_eq!(
            MergeError::MergeDeclarationInvalid {
                failed: DeclarationFailure::Keys
            }
            .stderr_line(),
            "merge-declaration-invalid: `.puck-merge.toml` on main is not a valid declaration \
             (failed: keys) — land a corrected `.puck-merge.toml` on main."
        );
        assert_eq!(
            MergeError::MergeDeclarationInvalid {
                failed: DeclarationFailure::Mode
            }
            .stderr_line(),
            "merge-declaration-invalid: `.puck-merge.toml` on main is not a valid declaration \
             (failed: mode): the entry is not a regular file — land a corrected \
             `.puck-merge.toml` on main."
        );
    }

    #[test]
    fn the_shape_and_url_text_is_exact_for_default_and_mixed_sources() {
        let shape = |roles: Roles| {
            MergeError::RemoteShapeUnrecognised {
                remotes: vec![remote_ref("a", "o/r"), remote_ref("b", "o/r")],
                roles,
            }
            .stderr_line()
        };
        assert_eq!(
            shape(Roles::defaults()),
            "remote-shape-unrecognised: the configured remotes (a -> o/r, b -> o/r) are not a \
             shape `puck merge` accepts. The one accepted shape with more than one remote is the \
             fork-role remote 'origin' (default name) plus the canonical-role remote 'upstream' \
             (default name), naming one repository name under two owners; a repository reached \
             over several transports keeps one remote."
        );
        assert_eq!(
            shape(roles_of(Some("fork"), None)),
            "remote-shape-unrecognised: the configured remotes (a -> o/r, b -> o/r) are not a \
             shape `puck merge` accepts. The one accepted shape with more than one remote is the \
             fork-role remote 'fork' (override name) plus the canonical-role remote 'upstream' \
             (default name), naming one repository name under two owners; a repository reached \
             over several transports keeps one remote."
        );
        assert_eq!(
            shape(roles_of(None, Some("mirror"))),
            "remote-shape-unrecognised: the configured remotes (a -> o/r, b -> o/r) are not a \
             shape `puck merge` accepts. The one accepted shape with more than one remote is the \
             fork-role remote 'origin' (default name) plus the canonical-role remote 'mirror' \
             (override name), naming one repository name under two owners; a repository reached \
             over several transports keeps one remote."
        );
        assert_eq!(
            MergeError::RemoteUrlUserinfo {
                name: "origin".into()
            }
            .stderr_line(),
            "remote-url-userinfo: remote 'origin' has a URL that carries userinfo, which may be \
             a credential — use the same URL without it (`git remote set-url`)"
        );
        assert_eq!(
            MergeError::GitEnvUnsupported {
                present: vec!["GIT_CONFIG_SYSTEM", "GIT_DIR"]
            }
            .stderr_line(),
            "git-env-unsupported: GIT_CONFIG_SYSTEM, GIT_DIR set in this process's environment \
             — git reads config, or opens a repository, that this tool's classification never \
             sees. They must be unset for the whole procedure: absent from the environment in \
             which this call and every git command after it run, not only this call's"
        );
    }

    #[test]
    fn the_roles_refusal_text_is_exact_and_level_offers_no_local_unset() {
        let line = |failed| MergeError::RemoteRolesInvalid { failed }.stderr_line();
        assert_eq!(
            line(RolesFailure::Keys {
                key: "puck-roles.forks".into()
            }),
            format!(
                "remote-roles-invalid: failed: keys: puck-roles.forks at the local level is not \
                 one of puck-roles.fork or puck-roles.canonical — unset it with `git config \
                 --local --unset-all puck-roles.forks`; {FIND}"
            )
        );
        let level = line(RolesFailure::Level {
            key: "puck-roles.fork".into(),
            level: "global",
        });
        assert_eq!(
            level,
            format!(
                "remote-roles-invalid: failed: level: puck-roles.fork is set at the global level \
                 — it is read at the local level only — remove the entry from the file it sits \
                 in: {FIND}"
            )
        );
        assert!(!level.contains("--unset-all"), "{level}");
        assert_eq!(
            line(RolesFailure::Values {
                variable: crate::topology::RoleVariable::Fork
            }),
            format!(
                "remote-roles-invalid: failed: values: puck-roles.fork at the local level has \
                 more than one value — unset it with `git config --local --unset-all \
                 puck-roles.fork`; {FIND}"
            )
        );
        assert_eq!(
            line(RolesFailure::Roles {
                name: "upstream".into(),
                variable: crate::topology::RoleVariable::Fork
            }),
            format!(
                "remote-roles-invalid: failed: roles: puck-roles.fork and puck-roles.canonical \
                 at the local level resolve to the same name, upstream — unset it with `git \
                 config --local --unset-all puck-roles.fork`; {FIND}"
            )
        );
        assert_eq!(
            line(RolesFailure::Missing {
                variable: crate::topology::RoleVariable::Canonical,
                name: "mirror".into()
            }),
            format!(
                "remote-roles-invalid: failed: missing: puck-roles.canonical at the local level \
                 names mirror, which is no configured remote — unset it with `git config --local \
                 --unset-all puck-roles.canonical`; {FIND}"
            )
        );
    }

    /// The text of a failed carry: the reason on the first line, then one
    /// `written:` line per path in the order given, then the `carry:` lines.
    #[test]
    fn memory_harvest_failed_renders_reason_then_written_then_carry_lines() {
        let err = MergeError::MemoryHarvestFailed {
            message: "1 ignored agent-memory file(s) are not carried".into(),
            written: vec!["/p/x".into(), "/p/x/a.md".into()],
            carry_lines: vec!["cp /wt/a /p/a".into()],
        };
        assert_eq!(
            err.stderr_line(),
            "memory-harvest-failed: 1 ignored agent-memory file(s) are not carried\n\
             written: /p/x\nwritten: /p/x/a.md\ncarry: cp /wt/a /p/a"
        );
    }

    /// R7's closed-set requirement: every sample's `reason_id()` is one of
    /// the identifiers R7's table names, and `VerifyFailed`/`VerifySpawnFailed`
    /// sharing `verify-failed` is an intentional, checked identity — not an
    /// accident a missing sample could hide (that class of gap is what the
    /// exhaustive match above closes).
    #[test]
    fn every_reason_id_is_in_r7s_closed_set() {
        const TABLE: &[&str] = &[
            "git-env-unsupported",
            "remote-case-unbuilt",
            "remote-fork-unbuilt",
            "remote-fork-required",
            "remote-not-canonical",
            "remote-roles-invalid",
            "merge-declaration-invalid",
            "unsupported-remote-host",
            "remote-shape-unrecognised",
            "remote-url-unreadable",
            "remote-url-userinfo",
            "remote-url-unsupported",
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
            "worktree-not-landed",
            "worktree-has-branch",
            "worktree-moved",
            "memory-uncarried",
            "memory-harvest-failed",
            "worktree-contains-worktree",
            "not-a-repository",
            "branch-not-found",
            "branch-is-trunk",
            "worktree-not-found",
            "message-unreadable",
            "message-empty-subject",
            "message-task-number-missing",
            "operational-failure",
            "worktree-locked",
            "worktree-lock-unreadable",
            "worktree-registration-unlisted",
            "worktree-remove-failed",
            "checkout-sync-failed",
            "branch-ref-update-failed",
            "verify-failed",
            "branch-delete-failed",
        ];
        for sample in &all_variant_samples() {
            assert!(
                TABLE.contains(&sample.reason_id()),
                "{:?} produced {:?}, not in R7's closed set",
                sample,
                sample.reason_id()
            );
        }
    }

    #[test]
    fn stderr_line_is_reason_id_colon_message() {
        let err = MergeError::BranchIsTrunk;
        assert_eq!(
            err.stderr_line(),
            "branch-is-trunk: 'main' is the trunk, not a branch to land or delete"
        );
    }

    /// ⛔ 5039 H2, code-only half: with no worktree ever touched, the
    /// message must not assert a removal that never happened — the shape
    /// the old hand-maintained `"worktree at {} was removed, but ..."`
    /// text always produced, rendering `(none)` in place of a path.
    #[test]
    fn branch_delete_failed_with_no_worktree_does_not_claim_a_removal() {
        let err = MergeError::BranchDeleteFailed {
            path: None,
            branch: "feat".into(),
            tip: git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap(),
            current: None,
        };
        let message = err.to_string();
        assert!(!message.contains("removed"), "{message}");
        assert!(!message.contains("(none)"), "{message}");
    }

    /// R37 revision 2's own criterion: the message contains the ref's
    /// CURRENT value (here, the interposed commit a CAS mismatch caught) —
    /// not only the stale `tip:` the predicate captured.
    #[test]
    fn branch_delete_failed_message_contains_the_current_value() {
        let current = git2::Oid::from_str("1111111111111111111111111111111111111a").unwrap();
        let err = MergeError::BranchDeleteFailed {
            path: Some("/wt".into()),
            branch: "feat".into(),
            tip: git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap(),
            current: Some(current),
        };
        assert!(err.to_string().contains(&current.to_string()));
    }

    /// R37: exactly one trailing newline is dropped from a lock reason; a
    /// second one is a character of the reason and is escaped like any other.
    #[test]
    fn worktree_locked_drops_one_trailing_newline_and_escapes_the_rest() {
        let text = |reason: &[u8]| {
            MergeError::WorktreeLocked {
                path: "/wt".into(),
                commondir: "/repo/.git".into(),
                reason: reason.to_vec(),
            }
            .to_string()
        };
        assert!(
            text(b"R\n\n").contains("is locked (R\\x0a)"),
            "{}",
            text(b"R\n\n")
        );
        assert!(text(b"R\n").contains("is locked (R)"));
        assert!(text(b"R").contains("is locked (R)"));
        assert!(!text(b"\n").contains("is locked ("), "{}", text(b"\n"));
    }
}
