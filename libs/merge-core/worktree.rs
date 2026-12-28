//! Finding where a branch is currently checked out — the primary checkout,
//! a linked worktree, or nowhere. R19: **never guessed from a path
//! convention** — discovered from the repository's own worktree list and
//! each worktree's own `HEAD`, because path conventions differ per repo
//! (`SKILL.md` `<preflight>` step 1 measured 0 of 3 matching a guessed
//! template).
//!
//! R19 (revision 2) draws a line the previous build did not: a registered
//! worktree whose DIRECTORY IS ABSENT is treated as no worktree at all —
//! that is the "removed by hand" case R36 already accepts elsewhere — but
//! one whose directory EXISTS and still can't be opened, or whose status
//! can't be read, is an inability to evaluate, and `control-integrity`'s
//! fail-closed rule makes that `operational-failure`, never a silent skip.
//! The discriminator is a plain filesystem existence check on the
//! worktree's own recorded path — not a match on `git2::Error`'s class,
//! which is an internal-library detail this crate does not otherwise rely
//! on for control flow.

use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use crate::error::{MergeError, op_err};
use crate::refs::ResolvedRef;

/// Where a branch is currently checked out (R19, R36).
#[derive(Debug)]
pub enum Location {
    /// Not checked out anywhere this repository knows about.
    None,
    /// Checked out in the primary checkout itself.
    Primary,
    /// Checked out in a linked worktree at this path.
    Linked(PathBuf),
}

/// `HEAD`'s raw symbolic target string, if `HEAD` is symbolic — read from
/// the raw ref rather than `Repository::head()`, which errors on an unborn
/// branch instead of naming it. Compared byte for byte against a
/// [`ResolvedRef`]'s canonical full name (R19) — never against the
/// operator's `--branch` string, and never re-resolved through a lookup
/// that could fold case.
fn head_symbolic_target(repo: &git2::Repository) -> Result<Option<String>, MergeError> {
    let head_ref = repo
        .find_reference("HEAD")
        .map_err(op_err("reading HEAD"))?;
    let target = head_ref
        .symbolic_target()
        .map_err(op_err("reading HEAD's symbolic target"))?;
    Ok(target.map(str::to_string))
}

/// Finds where `branch` is checked out: the primary checkout, exactly one
/// linked worktree (a branch can be checked out in at most one place at a
/// time — `git` itself enforces this), or nowhere. `branch` is a
/// [`ResolvedRef`] — matched by canonical full name, byte for byte,
/// against each candidate's `HEAD`.
///
/// # Errors
///
/// [`MergeError::OperationalFailure`] if a registered worktree's directory
/// exists but its repository can't be opened or its `HEAD` can't be read —
/// inability to evaluate denies rather than silently skipping past R19's
/// cleanliness guard (revision 2; `control-integrity` CI1).
pub fn locate(repo: &git2::Repository, branch: &ResolvedRef) -> Result<Location, MergeError> {
    if head_symbolic_target(repo)?.as_deref() == Some(branch.full_name()) {
        return Ok(Location::Primary);
    }

    for name in &registered_names(repo)? {
        let wt = repo
            .find_worktree(name)
            .map_err(op_err(format!("opening worktree '{name}'")))?;
        if !exists_strict(wt.path())? {
            // Registered but its directory is gone (a stat that answered
            // NotFound — any other answer is an error above): the "removed
            // by hand" case R36 already treats as a no-op elsewhere, not a
            // candidate location for the branch.
            continue;
        }
        let wt_repo = git2::Repository::open_from_worktree(&wt).map_err(op_err(format!(
            "opening worktree '{name}' to check whether it holds the branch"
        )))?;
        if head_symbolic_target(&wt_repo)?.as_deref() == Some(branch.full_name()) {
            return Ok(Location::Linked(wt.path().to_path_buf()));
        }
    }
    Ok(Location::None)
}

/// Three-state stat (#4057, Warden): `Ok(true)` it exists, `Ok(false)` the
/// stat answered NotFound, `Err` anything else. `Path::exists` collapses the
/// third state into "absent", which read an EACCES as "removed by hand".
pub(crate) fn exists_strict(path: &std::path::Path) -> Result<bool, MergeError> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(MergeError::OperationalFailure {
            context: format!("reading the state of {}", path.display()),
            source: Box::new(e),
        }),
    }
}

/// The names of every linked-worktree registration — the one enumeration
/// every caller that asks "is anything checked out here" shares (`puck home`
/// included). ⛔ #4057 (Warden): libgit2's `git_worktree_list` silently drops
/// a registration it cannot validate (unreadable, invalid), so an answer
/// built on it alone is "no such worktree" for exactly the entries that
/// cannot be evaluated. This lists `<commondir>/worktrees/*` itself and
/// refuses ([`MergeError::WorktreeRegistrationUnlisted`]) any directory
/// entry libgit2 did not return. Non-directory entries are not registrations.
pub fn registered_names(repo: &git2::Repository) -> Result<Vec<String>, MergeError> {
    let listed: std::collections::HashSet<String> = repo
        .worktrees()
        .map_err(op_err("enumerating linked worktrees"))?
        .iter()
        .flatten()
        .map(str::to_string)
        .collect();
    let dir = repo.commondir().join("worktrees");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(MergeError::OperationalFailure {
                context: format!("listing {}", dir.display()),
                source: Box::new(e),
            });
        }
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| MergeError::OperationalFailure {
            context: format!("listing {}", dir.display()),
            source: Box::new(e),
        })?;
        let path = entry.path();
        let meta = std::fs::metadata(&path).map_err(|e| MergeError::OperationalFailure {
            context: format!("reading the state of {}", path.display()),
            source: Box::new(e),
        })?;
        if !meta.is_dir() {
            continue;
        }
        let name =
            entry
                .file_name()
                .into_string()
                .map_err(|_raw| MergeError::OperationalFailure {
                    context: format!(
                        "a registration name under {} is not valid UTF-8",
                        dir.display()
                    ),
                    source: Box::new(std::io::Error::other("non-UTF-8 worktree name")),
                })?;
        if !listed.contains(&name) {
            return Err(inspect_unlisted(path));
        }
        names.push(name);
    }
    names.sort();
    Ok(names)
}

/// Builds the refusal for a registration libgit2 did not list, naming which
/// of `commondir`, `gitdir`, `HEAD` is missing (or unreadable) and whether a
/// `locked` entry exists — what the operator needs to get out (#4057).
fn inspect_unlisted(registration: PathBuf) -> MergeError {
    let mut problems = Vec::new();
    for file in ["commondir", "gitdir", "HEAD"] {
        match std::fs::symlink_metadata(registration.join(file)) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                problems.push(format!("{file} missing"));
            }
            Err(e) => problems.push(format!("{file} unreadable: {e}")),
        }
    }
    let locked = std::fs::symlink_metadata(registration.join("locked")).is_ok();
    // The `gitdir` file holds `<worktree>/.git`; its parent is the path
    // `git worktree unlock` takes. Absent or unreadable: the text says so.
    let worktree = std::fs::read_to_string(registration.join("gitdir"))
        .ok()
        .and_then(|s| {
            PathBuf::from(s.trim())
                .parent()
                .map(std::path::Path::to_path_buf)
        });
    MergeError::WorktreeRegistrationUnlisted {
        registration,
        problems,
        locked,
        worktree,
    }
}

/// The registration directory for worktree `name` —
/// `<commondir>/worktrees/<name>`. ⛔ `commondir()`, never `path()`: a
/// repository opened from a linked worktree has `path()` =
/// `<common>/worktrees/<it>`, which holds no registrations, so a lock
/// lookup there finds nothing and the guard passes (#4057, Warden).
pub(crate) fn registration_dir(repo: &git2::Repository, name: &str) -> PathBuf {
    repo.commondir().join("worktrees").join(name)
}

/// The most a worktree's `locked` entry may hold: a lock reason is one line.
/// Equal to the `.git` read's cap (`DOT_GIT_READ_CAP`).
const LOCK_READ_CAP: u64 = 4096;

/// What `<registration>/locked` is, as [`read_lock_entry`] found it (R37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockEntry {
    /// The open failed with `NotFound`, and only that: no lock.
    Absent,
    /// A regular file, read from the open handle. The bytes are exact, a
    /// trailing newline included, and undecoded; an empty file is present
    /// (what `git worktree lock <wt>` writes with no reason).
    Present(Vec<u8>),
    /// Every other outcome: the lock cannot be told from a held one.
    Unreadable(LockUnreadable),
}

/// Why a `locked` entry is unreadable. Typed, because
/// [`lock_git_cannot_read`] answers from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockUnreadable {
    /// `open(2)` failed with something other than `NotFound` or `ELOOP`.
    Open {
        message: String,
        permission_denied: bool,
    },
    /// A link at `locked` (`ELOOP` under `O_NOFOLLOW`). `dangling` is what a
    /// `stat` of the link found, taken to choose the wording only.
    Link { message: String, dangling: bool },
    /// The open handle is not a regular file.
    NotRegular { message: String, kind: HandleKind },
    /// Reading the handle failed.
    Read { message: String },
    /// More than 4096 bytes.
    TooLarge,
}

/// The type of a `locked` handle that is not a regular file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    Fifo,
    Directory,
    Other,
}

impl std::fmt::Display for LockUnreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open { message, .. }
            | Self::Link { message, .. }
            | Self::NotRegular { message, .. }
            | Self::Read { message } => f.write_str(message),
            Self::TooLarge => write!(f, "more than {LOCK_READ_CAP} bytes"),
        }
    }
}

impl LockUnreadable {
    /// The failure was `PermissionDenied`: only then does restoring read
    /// permission lead anywhere.
    #[must_use]
    pub fn permission_denied(&self) -> bool {
        matches!(
            self,
            Self::Open {
                permission_denied: true,
                ..
            }
        )
    }
}

/// Whether git itself cannot read this entry, so `rm -r` of it removes only
/// something git fails on (R37). True for a FIFO, a directory, `EACCES` and a
/// dangling link; false for everything else, a regular file over the cap and a
/// link to a regular file among them, which git reads as a lock. The
/// allowlist is the four shapes (`P-SecurityLayered`).
#[must_use]
pub fn lock_git_cannot_read(cause: &LockUnreadable) -> bool {
    match cause {
        LockUnreadable::Open {
            permission_denied, ..
        } => *permission_denied,
        LockUnreadable::Link { dangling, .. } => *dangling,
        LockUnreadable::NotRegular { kind, .. } => {
            matches!(kind, HandleKind::Fifo | HandleKind::Directory)
        }
        LockUnreadable::Read { .. } | LockUnreadable::TooLarge => false,
    }
}

/// Whether the link at `lock` points at nothing: a `stat` that chooses a
/// refusal's wording. Not a lock read; `lock` is already unreadable.
fn link_dangles(lock: &std::path::Path) -> bool {
    matches!(std::fs::metadata(lock), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// The one read of a worktree's lock by `puck merge` and `puck home` (R37),
/// given the registration `<reg>`. ⛔ Not `git2::Worktree::is_locked`: it
/// hangs on a FIFO, panics on a reason that is not UTF-8 and reads a dangling
/// link as unlocked (`docs/specs/2026-10-16-puck-home.md` §1.4).
///
/// Opens `<reg>/locked` once, read-only, `O_NONBLOCK | O_NOFOLLOW`, judges the
/// type on the open handle and reads from that same handle, at most
/// `LOCK_READ_CAP` bytes: the shape of [`guard_target_identity`]'s `.git` read,
/// so a FIFO swapped in after any by-name check cannot hang it.
#[must_use]
pub fn read_lock_entry(registration: &std::path::Path) -> LockEntry {
    let lock = registration.join("locked");
    let file = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(&lock)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LockEntry::Absent,
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => {
            return LockEntry::Unreadable(LockUnreadable::Link {
                message: e.to_string(),
                dangling: link_dangles(&lock),
            });
        }
        Err(e) => {
            return LockEntry::Unreadable(LockUnreadable::Open {
                message: e.to_string(),
                permission_denied: e.kind() == std::io::ErrorKind::PermissionDenied,
            });
        }
    };
    let handle_md = match file.metadata() {
        Ok(md) => md,
        Err(e) => {
            return LockEntry::Unreadable(LockUnreadable::Read {
                message: e.to_string(),
            });
        }
    };
    if !handle_md.is_file() {
        let kind = if handle_md.is_dir() {
            HandleKind::Directory
        } else if std::os::unix::fs::FileTypeExt::is_fifo(&handle_md.file_type()) {
            HandleKind::Fifo
        } else {
            HandleKind::Other
        };
        return LockEntry::Unreadable(LockUnreadable::NotRegular {
            message: "not a regular file".to_string(),
            kind,
        });
    }
    let mut bytes = Vec::new();
    let mut capped = std::io::Read::take(file, LOCK_READ_CAP + 1);
    if let Err(e) = std::io::Read::read_to_end(&mut capped, &mut bytes) {
        return LockEntry::Unreadable(LockUnreadable::Read {
            message: e.to_string(),
        });
    }
    if bytes.len() as u64 > LOCK_READ_CAP {
        return LockEntry::Unreadable(LockUnreadable::TooLarge);
    }
    LockEntry::Present(bytes)
}

/// ⛔ **#4057 — fails closed on the worktree's lock.** Re-read immediately
/// before any removal (libgit2's prune reads an unreadable lock as "prunable",
/// in 1.9.7 and, by its source, 2.0.0; the removal is tool code now, so this
/// guard is the only lock check).
/// Built on [`read_lock_entry`]: absent passes, present refuses as
/// `worktree-locked`, unreadable as `worktree-lock-unreadable`. Both are exit
/// 3 and nothing has been touched when either refuses
/// (`control-integrity` CI1/CI2: enumerate the permitted).
///
/// ⚠ **Named residual:** this is a check followed by a removal, not one atomic
/// step: a lock created in the gap is not seen. No worktree-removal primitive
/// takes an expected lock state.
pub(crate) fn guard_lock(
    repo: &git2::Repository,
    name: &str,
    wt_path: &std::path::Path,
) -> Result<(), MergeError> {
    let registration = registration_dir(repo, name);
    match read_lock_entry(&registration) {
        LockEntry::Absent => Ok(()),
        LockEntry::Present(bytes) => Err(MergeError::WorktreeLocked {
            path: wt_path.to_path_buf(),
            commondir: repo.commondir().to_path_buf(),
            reason: bytes,
        }),
        LockEntry::Unreadable(cause) => Err(MergeError::WorktreeLockUnreadable {
            path: wt_path.to_path_buf(),
            lock: registration.join("locked"),
            permission_denied: cause.permission_denied(),
            git_cannot_read: lock_git_cannot_read(&cause),
            reason: cause.to_string(),
        }),
    }
}

// ─── R47: the resolved-worktree identity, its guards and its removal ───────

/// A worktree's HEAD, as its registration records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadState {
    /// A detached HEAD at this commit.
    Detached(git2::Oid),
    /// A symbolic HEAD; `exists` says whether its target ref does (an
    /// unborn or hand-deleted branch is the no-commit case, R47).
    Symbolic { exists: bool },
}

/// A registered worktree resolved from the operator's `--worktree` string
/// (R47, F13). Constructible only by [`resolve`], which selects it from
/// [`registered_names`]'s enumeration by byte equality of canonical paths;
/// the operator's string is the key and appears nowhere else.
#[derive(Debug, Clone)]
pub struct ResolvedWorktree {
    name: String,
    path: PathBuf,
    registration: PathBuf,
    head: HeadState,
    head_branch: Option<String>,
}

impl ResolvedWorktree {
    /// The recorded path — the parent of the path in `<reg>/gitdir`, exactly
    /// as `git worktree list` prints it.
    #[must_use]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// `<commondir>/worktrees/<name>`.
    #[must_use]
    pub fn registration(&self) -> &std::path::Path {
        &self.registration
    }

    /// The registration's name (also the carry sidecar key).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn head(&self) -> HeadState {
        self.head
    }

    /// The detached HEAD's object id, `None` for a symbolic HEAD.
    #[must_use]
    pub fn detached_oid(&self) -> Option<git2::Oid> {
        match self.head {
            HeadState::Detached(oid) => Some(oid),
            HeadState::Symbolic { .. } => None,
        }
    }

    /// The short name of the branch a symbolic HEAD names, whether or not it
    /// exists.
    #[must_use]
    pub fn head_branch(&self) -> Option<&str> {
        self.head_branch.as_deref()
    }
}

/// `path` with every symlink resolved and `.`/`..` removed, even where the
/// tail does not exist: the deepest existing ancestor is canonicalised and
/// the rest re-appended (a worktree removed by hand has no directory to
/// canonicalise, and `/var` → `/private/var` must still agree on both sides
/// of a comparison).
pub(crate) fn lenient_canonical(path: &std::path::Path) -> PathBuf {
    let mut tail = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        if let Ok(c) = cur.canonicalize() {
            let mut out = c;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (
            cur.file_name().map(std::ffi::OsStr::to_os_string),
            cur.parent(),
        ) {
            (Some(name), Some(parent)) => {
                tail.push(name);
                cur = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// The recorded worktree path in `<registration>/gitdir`.
fn recorded_path(registration: &std::path::Path) -> Result<PathBuf, MergeError> {
    let gitdir = registration.join("gitdir");
    let text = std::fs::read_to_string(&gitdir).map_err(|e| MergeError::OperationalFailure {
        context: format!("reading {}", gitdir.display()),
        source: Box::new(e),
    })?;
    // `worktree.useRelativePaths` (git 2.48+) writes this relative to the
    // registration directory; a relative path is joined to its own base,
    // never to the process's working directory.
    against(registration, text.trim_end_matches(['\n', '\r']))
        .parent()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| MergeError::OperationalFailure {
            context: format!("reading {}", gitdir.display()),
            source: Box::new(std::io::Error::other("no worktree path recorded")),
        })
}

/// `text` as a path: absolute as written, relative to `base` otherwise.
fn against(base: &std::path::Path, text: &str) -> PathBuf {
    let p = std::path::Path::new(text);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base.join(p)
    }
}

fn read_head(
    repo: &git2::Repository,
    registration: &std::path::Path,
) -> Result<(HeadState, Option<String>), MergeError> {
    let file = registration.join("HEAD");
    let text = std::fs::read_to_string(&file).map_err(|e| MergeError::OperationalFailure {
        context: format!("reading {}", file.display()),
        source: Box::new(e),
    })?;
    let text = text.trim_end_matches(['\n', '\r']);
    if let Some(target) = text.strip_prefix("ref: ") {
        // Only NotFound is an unborn branch; any other lookup error means the
        // tool cannot tell a branch from no branch, and the no-commit path
        // would remove the tree (L3).
        let exists = match repo.find_reference(target) {
            Ok(_) => true,
            Err(e) if e.code() == git2::ErrorCode::NotFound => false,
            Err(e) => return Err(op_err(format!("reading the ref `{target}` HEAD names"))(e)),
        };
        let branch = target
            .strip_prefix("refs/heads/")
            .unwrap_or(target)
            .to_string();
        return Ok((HeadState::Symbolic { exists }, Some(branch)));
    }
    let oid = git2::Oid::from_str(text).map_err(op_err(format!("parsing {}", file.display())))?;
    Ok((HeadState::Detached(oid), None))
}

/// M1 (`#3641`): re-reads `<registration>/HEAD` and refuses
/// [`MergeError::WorktreeMoved`] when it is not the state `wt` was resolved
/// with — the compare half of `delete-worktree`'s compare-and-swap, run
/// immediately before the first destructive step. ⚠ A check followed by a
/// removal, not one atomic step: a commit landing inside the gap between the
/// two is the named residual (no worktree-removal primitive takes an expected
/// HEAD).
pub(crate) fn assert_head_unchanged(
    repo: &git2::Repository,
    wt: &ResolvedWorktree,
) -> Result<(), MergeError> {
    let (head, branch) = read_head(repo, wt.registration())?;
    if head == wt.head() && branch.as_deref() == wt.head_branch() {
        return Ok(());
    }
    Err(MergeError::WorktreeMoved {
        path: wt.path().to_path_buf(),
        was: describe_head(wt.head(), wt.head_branch()),
        now: describe_head(head, branch.as_deref()),
    })
}

fn describe_head(head: HeadState, branch: Option<&str>) -> String {
    match (head, branch) {
        (HeadState::Detached(oid), _) => format!("detached at {oid}"),
        (HeadState::Symbolic { exists }, Some(b)) => {
            format!("branch {b}, {}", if exists { "born" } else { "unborn" })
        }
        (HeadState::Symbolic { .. }, None) => "symbolic".to_string(),
    }
}

/// R47's resolution step: the operator's path, canonicalised, against every
/// registration's recorded path, canonicalised the same way.
///
/// # Errors
///
/// [`MergeError::WorktreeNotFound`] (exit 2) for a path matching no
/// registration — the primary checkout and a directory inside a worktree
/// included — or one whose directory does not exist.
pub fn resolve(
    repo: &git2::Repository,
    operator_path: &std::path::Path,
) -> Result<ResolvedWorktree, MergeError> {
    let key = lenient_canonical(operator_path);
    for name in registered_names(repo)? {
        let registration = registration_dir(repo, &name);
        let recorded = recorded_path(&registration)?;
        if lenient_canonical(&recorded) != key {
            continue;
        }
        if !exists_strict(&recorded)? {
            return Err(MergeError::WorktreeNotFound {
                path: recorded,
                registration: Some(registration),
                repo: primary_workdir(repo),
            });
        }
        let (head, head_branch) = read_head(repo, &registration)?;
        return Ok(ResolvedWorktree {
            name,
            path: recorded,
            registration,
            head,
            head_branch,
        });
    }
    Err(MergeError::WorktreeNotFound {
        path: operator_path.to_path_buf(),
        registration: None,
        repo: primary_workdir(repo),
    })
}

fn primary_workdir(repo: &git2::Repository) -> PathBuf {
    repo.workdir()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default()
}

/// Which verb is evaluating the guards: a rebase in progress is a worktree
/// that holds a branch to `delete-worktree` (exit 1) and a state to refuse
/// to `delete-branch` (exit 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    DeleteBranch,
    DeleteWorktree,
}

const ALLOWED: &[&str] = &[
    "HEAD",
    "ORIG_HEAD",
    "FETCH_HEAD",
    "COMMIT_EDITMSG",
    "index",
    "commondir",
    "gitdir",
    "locked",
    "config.worktree",
    "logs",
];

/// In-progress markers: their presence beside `AUTO_MERGE` or `REBASE_HEAD`
/// means those two are not stale leftovers.
const MARKERS: &[&str] = &[
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "BISECT_LOG",
    "MERGE_MSG",
    "sequencer",
    "rebase-merge",
    "rebase-apply",
];

fn end_state_command(entry: &str) -> Option<&'static str> {
    match entry {
        "MERGE_HEAD" | "MERGE_MODE" | "MERGE_MSG" | "AUTO_MERGE" => Some("git merge --abort"),
        "CHERRY_PICK_HEAD" | "sequencer" => Some("git cherry-pick --abort"),
        "REVERT_HEAD" => Some("git revert --abort"),
        "BISECT_LOG" | "BISECT_START" | "BISECT_TERMS" | "BISECT_NAMES" => Some("git bisect reset"),
        "rebase-merge" | "rebase-apply" | "REBASE_HEAD" => Some("git rebase --abort"),
        _ => None,
    }
}

fn has_ref_files(dir: &std::path::Path) -> Result<bool, MergeError> {
    let reader = std::fs::read_dir(dir).map_err(|e| MergeError::OperationalFailure {
        context: format!("reading {}", dir.display()),
        source: Box::new(e),
    })?;
    for entry in reader {
        let entry = entry.map_err(|e| MergeError::OperationalFailure {
            context: format!("reading {}", dir.display()),
            source: Box::new(e),
        })?;
        let md = std::fs::symlink_metadata(entry.path()).map_err(|e| {
            MergeError::OperationalFailure {
                context: format!("reading {}", entry.path().display()),
                source: Box::new(e),
            }
        })?;
        if !md.is_dir() || has_ref_files(&entry.path())? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// R47's registration allow-list: every entry of `<reg>` must be one of the
/// enumerated shapes, because R37 step (2) destroys the registration and a
/// commit reachable only from an unlisted state is outside R45's range
/// (`control-integrity` CI2 — an allow-list, so a state nobody foresaw
/// refuses rather than passes). Returns the offending entries, each with the
/// reason it is not allowed.
fn registration_offenders(registration: &std::path::Path) -> Result<Vec<String>, MergeError> {
    let reader = std::fs::read_dir(registration).map_err(|e| MergeError::OperationalFailure {
        context: format!("reading {}", registration.display()),
        source: Box::new(e),
    })?;
    let mut names = Vec::new();
    for entry in reader {
        let entry = entry.map_err(|e| MergeError::OperationalFailure {
            context: format!("reading {}", registration.display()),
            source: Box::new(e),
        })?;
        names.push(entry.file_name().to_string_lossy().to_string());
    }
    names.sort();
    let marker_present = names.iter().any(|n| MARKERS.contains(&n.as_str()));
    let mut offenders = Vec::new();
    for name in &names {
        let path = registration.join(name);
        let bad: Option<String> = match name.as_str() {
            n if ALLOWED.contains(&n) => None,
            "refs" => has_ref_files(&path)?.then(|| "a ref under refs/".to_string()),
            "CLAUDE_BASE" => {
                let content = std::fs::read(&path).unwrap_or_default();
                let body = content.strip_suffix(b"\n").unwrap_or(&content);
                let ok =
                    body.len() == 40 && body.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
                (!ok).then(|| "not 40 lowercase hex digits".to_string())
            }
            "MERGE_RR" => {
                let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(1);
                (len != 0).then(|| "a non-empty rerere record of an unresolved merge".to_string())
            }
            "AUTO_MERGE" | "REBASE_HEAD" => {
                marker_present.then(|| "an in-progress operation's file".to_string())
            }
            "modules" => Some(
                "a submodule's git directory (submodule): removing the registration destroys \
                 any commit only it holds"
                    .to_string(),
            ),
            other => Some(end_state_command(other).map_or_else(
                || "not a state this tool knows".to_string(),
                |c| format!("ends with `{c}`"),
            )),
        };
        if let Some(why) = bad {
            offenders.push(format!("{name} ({why})"));
        }
    }
    Ok(offenders)
}

/// The most a worktree's `.git` file may hold before the identity guard
/// refuses it unread: a gitdir file is one short line.
const DOT_GIT_READ_CAP: u64 = 4096;

/// The identity half of [`removal_target_guard`], re-run immediately before
/// the first removal beside [`guard_lock`] (R37, #4311 — the libgit2 prune
/// that used to re-check it is gone): `path` is a real directory (not a link
/// or a file) whose `.git` file names `registration`. A missing or foreign
/// `.git` refuses, exit 3, with nothing modified (`control-integrity`: the
/// permitted state is enumerated, every other outcome denies).
///
/// ⚠ **Named residual:** a check followed by a removal, not one atomic step.
pub(crate) fn guard_target_identity(
    path: &std::path::Path,
    registration: &std::path::Path,
) -> Result<(), MergeError> {
    let refuse = |why: String| MergeError::OperationalFailure {
        context: format!(
            "the registration {} records {} as its worktree, and it will not be removed",
            registration.display(),
            path.display()
        ),
        source: Box::new(std::io::Error::other(why)),
    };
    let md =
        std::fs::symlink_metadata(path).map_err(|e| refuse(format!("it cannot be read: {e}")))?;
    if !md.is_dir() {
        return Err(refuse(
            "it is not a directory (a link or a file)".to_string(),
        ));
    }
    let dot_git = path.join(".git");
    // Enumerate the permitted (control-integrity CI2): a regular file, not a
    // link to one, and short. The file is opened ONCE, non-blocking and
    // without following a link, and the type is judged on the HANDLE: a
    // FIFO swapped in after any by-name check would otherwise hang open(2)
    // (#4311 round 3, L1), and a by-name re-open is a second look at a path
    // that may have changed. The cap is read from the same handle.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(&dot_git)
        .map_err(|e| refuse(format!("its .git file cannot be opened: {e}")))?;
    let handle_md = file
        .metadata()
        .map_err(|e| refuse(format!("its .git file cannot be read: {e}")))?;
    if !handle_md.is_file() {
        return Err(refuse("its .git is not a regular file".to_string()));
    }
    let mut text = String::new();
    std::io::Read::read_to_string(
        &mut std::io::Read::take(file, DOT_GIT_READ_CAP + 1),
        &mut text,
    )
    .map_err(|e| refuse(format!("its .git file cannot be read: {e}")))?;
    if text.len() as u64 > DOT_GIT_READ_CAP {
        return Err(refuse(format!(
            "its .git file is longer than {DOT_GIT_READ_CAP} bytes"
        )));
    }
    let named = text
        .trim_end_matches(['\n', '\r'])
        .strip_prefix("gitdir: ")
        .map(|p| lenient_canonical(&against(path, p)));
    if named != Some(lenient_canonical(registration)) {
        return Err(refuse(
            "its .git file does not name this registration".to_string(),
        ));
    }
    Ok(())
}

/// The directory R38 will remove recursively is read from the registration's
/// own `gitdir` file — text anyone with write access to `.git/worktrees/`
/// controls. So before a recursive delete is keyed on it, it must be what the
/// registration says it is (`control-integrity` CI2, a permit enumerated):
/// a real directory (not a link), whose `.git` file names this registration,
/// and which holds neither the primary checkout nor the common directory.
fn removal_target_guard(repo: &git2::Repository, wt: &ResolvedWorktree) -> Result<(), MergeError> {
    guard_target_identity(wt.path(), wt.registration())?;
    let refuse = |why: String| MergeError::OperationalFailure {
        context: format!(
            "the registration {} records {} as its worktree, and it will not be removed",
            wt.registration().display(),
            wt.path().display()
        ),
        source: Box::new(std::io::Error::other(why)),
    };
    let me = lenient_canonical(wt.path());
    let held = [
        lenient_canonical(&primary_workdir(repo)),
        lenient_canonical(repo.commondir()),
    ];
    if holds_repository(&me, &[held[0].as_path(), held[1].as_path()]) {
        return Err(refuse(
            "it holds the primary checkout or the common directory — removing it would delete \
             the repository"
                .to_string(),
        ));
    }
    Ok(())
}

/// Whether `dir` is, or contains, any of the canonical `held` paths.
fn holds_repository(dir: &std::path::Path, held: &[&std::path::Path]) -> bool {
    held.iter().any(|h| h.starts_with(dir))
}

/// The worktree-state guards R36 and R47 share, in R47's order. Exit 3
/// `operational-failure` for two registrations recording one path and for a
/// registration state outside the allow-list; exit 1 for a nested
/// registration and (under `delete-worktree`) for a worktree holding a
/// branch.
///
/// # Errors
///
/// See above.
pub fn state_guards(
    repo: &git2::Repository,
    wt: &ResolvedWorktree,
    verb: Verb,
) -> Result<(), MergeError> {
    removal_target_guard(repo, wt)?;
    let me = lenient_canonical(wt.path());
    let mut nested = None;
    for name in registered_names(repo)? {
        if name == wt.name() {
            continue;
        }
        let other_reg = registration_dir(repo, &name);
        let other = lenient_canonical(&recorded_path(&other_reg)?);
        if other == me {
            return Err(MergeError::OperationalFailure {
                context: format!(
                    "two registrations record the worktree path {}: {} and {}",
                    wt.path().display(),
                    wt.registration().display(),
                    other_reg.display()
                ),
                source: Box::new(std::io::Error::other(
                    "one directory, two registrations — remove the stale one with `git worktree prune` or by hand",
                )),
            });
        }
        if other != me && other.starts_with(&me) && nested.is_none() {
            nested = Some(recorded_path(&other_reg)?);
        }
    }

    let rebase_name = ["rebase-merge", "rebase-apply"]
        .iter()
        .map(|d| wt.registration().join(d).join("head-name"))
        .find_map(|p| std::fs::read_to_string(p).ok());
    let rebasing = ["rebase-merge", "rebase-apply"]
        .iter()
        .any(|d| std::fs::symlink_metadata(wt.registration().join(d)).is_ok());
    if rebasing && verb == Verb::DeleteWorktree {
        let branch = rebase_name
            .as_deref()
            .map(str::trim)
            .and_then(|n| n.strip_prefix("refs/heads/"))
            .ok_or_else(|| MergeError::OperationalFailure {
                context: format!(
                    "the worktree at {} is mid-rebase and its head-name is unreadable",
                    wt.path().display()
                ),
                source: Box::new(std::io::Error::other("cannot name the rebased branch")),
            })?;
        return Err(MergeError::WorktreeHasBranch {
            path: wt.path().to_path_buf(),
            branch: branch.to_string(),
        });
    }

    let offenders = registration_offenders(wt.registration())?;
    if !offenders.is_empty() {
        let fix: Vec<&str> = offenders
            .iter()
            .filter_map(|o| o.split(' ').next())
            .filter_map(end_state_command)
            .collect();
        let fix = fix.first().map_or_else(String::new, |c| {
            format!(
                " — end it with `git -C {} {}` first",
                crate::support::shell_quote_path(wt.path()),
                c.trim_start_matches("git ")
            )
        });
        return Err(MergeError::OperationalFailure {
            context: format!(
                "the registration of the worktree at {} holds state the tool will not destroy",
                wt.path().display()
            ),
            source: Box::new(std::io::Error::other(format!(
                "{}{fix}",
                offenders.join(", ")
            ))),
        });
    }

    if let Some(nested) = nested {
        return Err(MergeError::WorktreeContainsWorktree {
            path: wt.path().to_path_buf(),
            nested,
        });
    }

    if verb == Verb::DeleteWorktree
        && let (HeadState::Symbolic { exists: true }, Some(branch)) = (wt.head(), wt.head_branch())
    {
        return Err(MergeError::WorktreeHasBranch {
            path: wt.path().to_path_buf(),
            branch: branch.to_string(),
        });
    }
    Ok(())
}

/// The linked worktree whose registration records a rebase of `branch`
/// (`rebase-merge/head-name` or `rebase-apply/head-name` names it) — git
/// lists such a worktree as holding the branch while its HEAD is detached.
/// R36 extends `delete-branch`'s discovery to it; `land`'s (R19) is not.
///
/// # Errors
///
/// Exit 3 on a registration that cannot be read.
pub fn locate_rebasing(
    repo: &git2::Repository,
    branch_full_name: &str,
) -> Result<Option<PathBuf>, MergeError> {
    for name in registered_names(repo)? {
        let registration = registration_dir(repo, &name);
        for dir in ["rebase-merge", "rebase-apply"] {
            let Ok(head_name) = std::fs::read_to_string(registration.join(dir).join("head-name"))
            else {
                continue;
            };
            if head_name.trim() == branch_full_name {
                let recorded = recorded_path(&registration)?;
                if exists_strict(&recorded)? {
                    return Ok(Some(recorded));
                }
            }
        }
    }
    Ok(None)
}

/// R38's removal as tool code: every entry below `path`, in full, ignored
/// content included, no symlink followed (a link is removed as a link),
/// no permission or flag changed. The error names the entry that could not
/// go.
pub(crate) fn remove_tree(path: &std::path::Path) -> Result<(), String> {
    let md = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !md.is_dir() {
        return std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()));
    }
    let reader = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    for entry in reader {
        let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
        remove_tree(&entry.path())?;
    }
    std::fs::remove_dir(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// R38's step (1) for a worktree directory: every top-level entry except
/// `.git` through [`remove_tree`], then `.git`, then the directory, whatever
/// order the filesystem lists them in (#4311, Warden H1). `.git` is what R44's
/// `recover:` for a directory that stands needs in order to find the
/// registration; unlinking it mid-walk, before an entry that then fails to
/// go, would leave a directory no command can name.
pub(crate) fn remove_worktree_directory(path: &std::path::Path) -> Result<(), String> {
    remove_worktree_directory_with(path, || ())
}

/// [`remove_worktree_directory`] with `between_walk_and_relist` run after the
/// first pass over the entries and before the re-list that decides whether
/// `.git` may go. Production passes a no-op; a test creates an entry there,
/// which is the race the re-list exists for.
///
/// ⚠ The re-list narrows the window in which an entry created mid-walk costs
/// `.git`; it does not close it (a check followed by a removal). What it
/// guarantees is that an entry the walk missed and the re-list saw leaves
/// `.git` in place.
fn remove_worktree_directory_with(
    path: &std::path::Path,
    between_walk_and_relist: impl FnOnce(),
) -> Result<(), String> {
    let md = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !md.is_dir() {
        return remove_tree(path);
    }
    let reader = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    for entry in reader {
        let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
        if entry.file_name() == ".git" {
            continue;
        }
        remove_tree(&entry.path())?;
    }
    between_walk_and_relist();
    let reader = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    for entry in reader {
        let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
        if entry.file_name() != ".git" {
            return Err(format!(
                "{}: appeared while the directory was being emptied; .git was left in place",
                entry.path().display()
            ));
        }
    }
    let dot_git = path.join(".git");
    match std::fs::symlink_metadata(&dot_git) {
        Ok(_) => remove_tree(&dot_git)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", dot_git.display())),
    }
    std::fs::remove_dir(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Re-reads the lock before any removal (#4057): see [`guard_lock`].
pub(crate) fn assert_unlocked(
    repo: &git2::Repository,
    wt: &ResolvedWorktree,
) -> Result<(), MergeError> {
    guard_lock(repo, wt.name(), wt.path())
}

/// The worktree NAME (as `Repository::worktrees()`/`find_worktree` use it)
/// whose path is `path`, if any is registered.
pub(crate) fn name_for_path(
    repo: &git2::Repository,
    path: &std::path::Path,
) -> Result<Option<String>, MergeError> {
    let target = crate::support::canonical_or(path);
    for name in registered_names(repo)? {
        let wt = repo
            .find_worktree(&name)
            .map_err(op_err(format!("opening worktree '{name}'")))?;
        if crate::support::canonical_or(wt.path()) == target {
            return Ok(Some(name));
        }
    }
    Ok(None)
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
        let repo = TempDir::new().unwrap();
        git_fixture(repo.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            repo.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(repo.path(), &["branch", "feat"]);
        let wt_holder = TempDir::new().unwrap();
        let fx = Fixture { repo, wt_holder };
        let wt = fx.wt();
        git_fixture(
            fx.repo.path(),
            &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
        );
        fx
    }

    #[test]
    fn finds_the_branchs_own_worktree_not_a_guessed_path() {
        let fx = build();
        let repo = fx.open();
        let feat = crate::refs::resolve_branch(&repo, "feat").unwrap();
        let loc = locate(&repo, &feat).unwrap();
        let Location::Linked(path) = loc else {
            panic!("expected Linked: {loc:?}");
        };
        assert_eq!(
            path.canonicalize().unwrap(),
            fx.wt().canonicalize().unwrap()
        );
    }

    #[test]
    fn branch_with_no_worktree_is_none() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "no-worktree-for-this-one"]);
        let repo = fx.open();
        let branch = crate::refs::resolve_branch(&repo, "no-worktree-for-this-one").unwrap();
        assert!(matches!(locate(&repo, &branch).unwrap(), Location::None));
    }

    #[test]
    fn branch_checked_out_in_primary_is_detected() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "on-primary"]);
        git_fixture(fx.repo.path(), &["checkout", "-q", "on-primary"]);
        let repo = fx.open();
        let branch = crate::refs::resolve_branch(&repo, "on-primary").unwrap();
        assert!(matches!(locate(&repo, &branch).unwrap(), Location::Primary));
    }

    /// R19 revision 2: a registered worktree whose DIRECTORY IS ABSENT
    /// (removed by hand, without `git worktree remove`) is `Location::None`
    /// for a DIFFERENT branch's lookup — not an error. The registration
    /// itself stays behind; only the working directory is gone.
    #[test]
    fn worktree_with_directory_removed_by_hand_is_skipped_not_errored() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "other"]);
        std::fs::remove_dir_all(fx.wt()).unwrap();
        let repo = fx.open();
        let other = crate::refs::resolve_branch(&repo, "other").unwrap();
        assert!(matches!(locate(&repo, &other).unwrap(), Location::None));
    }

    /// R19 revision 2, the fail-closed half: a registered worktree whose
    /// directory EXISTS but can't be opened is `operational-failure`, never
    /// a silent skip — inability to evaluate denies (`control-integrity`
    /// CI1). Seeded violation: reverting to a bare `continue` on any open
    /// failure would make this return `Location::None` instead.
    #[test]
    fn worktree_directory_present_but_unopenable_is_operational_failure() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "other"]);
        let mut perms = std::fs::metadata(fx.wt()).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
        std::fs::set_permissions(fx.wt(), perms.clone()).unwrap();

        let repo = fx.open();
        let other = crate::refs::resolve_branch(&repo, "other").unwrap();
        let err = locate(&repo, &other);

        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(fx.wt(), perms).unwrap();

        assert!(
            matches!(err, Err(MergeError::OperationalFailure { .. })),
            "{err:?}"
        );
    }

    fn reg(fx: &Fixture, name: &str) -> PathBuf {
        fx.repo.path().join(".git").join("worktrees").join(name)
    }

    /// #4057 (Warden, High): a DANGLING-SYMLINK `locked` made `fs::read` say
    /// NotFound, so the guard passed and the tree was removed where git
    /// itself refuses. Anything that is not a regular file refuses.
    #[test]
    fn a_dangling_symlink_lock_refuses_and_removes_nothing() {
        let fx = build();
        let repo = fx.open();
        std::os::unix::fs::symlink("/nonexistent-4057-target", reg(&fx, "wt").join("locked"))
            .unwrap();

        let err = guard_lock(&repo, "wt", &fx.wt()).expect_err("must refuse");

        assert_eq!(err.reason_id(), "worktree-lock-unreadable", "{err:?}");
    }

    /// #4057 (Warden, High): a FIFO `locked` hung the guard in `read`. The
    /// guard must answer within a bound, and refuse.
    #[test]
    fn a_fifo_lock_refuses_within_a_bound_instead_of_hanging() {
        let fx = build();
        let status = Command::new("mkfifo")
            .arg(reg(&fx, "wt").join("locked"))
            .status()
            .unwrap();
        assert!(status.success(), "fixture: mkfifo");
        let repo_path = fx.repo.path().to_path_buf();
        let wt_path = fx.wt();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let repo = git2::Repository::open(repo_path).unwrap();
            drop(tx.send(guard_lock(&repo, "wt", &wt_path)));
        });

        let result = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the lock guard hung on a FIFO");

        let err = result.expect_err("must refuse");
        assert_eq!(err.reason_id(), "worktree-lock-unreadable", "{err:?}");
    }

    /// #4057 (Warden, Medium 2): a repository opened FROM a linked worktree
    /// has `path()` = `<common>/worktrees/<it>`, so the registrations are not
    /// under it; the lock must be looked up under `commondir()`.
    #[test]
    fn the_lock_guard_holds_when_the_repo_was_opened_from_a_linked_worktree() {
        let fx = build();
        let other = fx.wt_holder.path().join("other");
        git_fixture(
            fx.repo.path(),
            &["worktree", "add", "-q", "-b", "o", other.to_str().unwrap()],
        );
        std::fs::create_dir(reg(&fx, "other").join("locked")).unwrap();
        let from_linked = git2::Repository::open(fx.wt()).unwrap();

        let err = guard_lock(&from_linked, "other", &other).expect_err("must refuse");

        assert_eq!(err.reason_id(), "worktree-lock-unreadable", "{err:?}");
    }

    /// #4057 (Warden, Medium 3a): libgit2's `worktrees()` silently drops a
    /// registration it cannot validate (here: mode 600). `locate` must
    /// refuse rather than conclude the branch is held nowhere.
    #[test]
    fn locate_refuses_a_registration_libgit2_does_not_list() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "other"]);
        let repo = fx.open();
        let other = crate::refs::resolve_branch(&repo, "other").unwrap();
        let mut perms = std::fs::metadata(reg(&fx, "wt")).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o600);
        std::fs::set_permissions(reg(&fx, "wt"), perms.clone()).unwrap();

        let result = locate(&repo, &other);

        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(reg(&fx, "wt"), perms).unwrap();
        let err = result.expect_err("must refuse");
        assert_eq!(err.reason_id(), "worktree-registration-unlisted", "{err:?}");
        assert_eq!(err.exit_code(), 3);
    }

    /// #4057 (Warden, Medium 3b): `wt.path().exists()` read a stat error as
    /// "removed by hand". The tree's parent at mode 600 makes the stat fail
    /// with EACCES; that is an inability to evaluate, not an absence.
    #[test]
    fn locate_refuses_a_tree_whose_path_cannot_be_statted() {
        let fx = build();
        git_fixture(fx.repo.path(), &["branch", "other"]);
        let repo = fx.open();
        let other = crate::refs::resolve_branch(&repo, "other").unwrap();
        let mut perms = std::fs::metadata(fx.wt_holder.path())
            .unwrap()
            .permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o600);
        std::fs::set_permissions(fx.wt_holder.path(), perms.clone()).unwrap();

        let result = locate(&repo, &other);

        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(fx.wt_holder.path(), perms).unwrap();
        let err = result.expect_err("must refuse");
        assert_eq!(err.reason_id(), "operational-failure", "{err:?}");
    }

    /// #4057 (Warden round 2, Medium 1): a crashed `git worktree add` leaves
    /// a registration holding only `locked` = "initializing". The refusal
    /// stays, but its recovery must lead somewhere: it says libgit2 (git's own
    /// CLI does list the entry), names what is missing, gives unlock-then-
    /// prune for a locked entry, and warns about prune on an untraversable one.
    #[test]
    fn a_crashed_add_registration_is_refused_with_a_way_out() {
        let fx = build();
        let crashed = reg(&fx, "crashed");
        std::fs::create_dir(&crashed).unwrap();
        std::fs::write(crashed.join("locked"), "initializing\n").unwrap();
        let repo = fx.open();

        let err = registered_names(&repo).expect_err("must refuse");

        assert_eq!(err.reason_id(), "worktree-registration-unlisted", "{err:?}");
        let text = err.stderr_line();
        assert!(text.contains("libgit2"), "{text}");
        assert!(!text.contains("git's own worktree list"), "{text}");
        for missing in ["commondir", "gitdir", "HEAD"] {
            assert!(text.contains(&format!("{missing} missing")), "{text}");
        }
        assert!(text.contains("worktree unlock"), "{text}");
        assert!(text.contains("then `git worktree prune`"), "{text}");
        assert!(
            text.contains("treats a registration it cannot traverse as stale"),
            "{text}"
        );
    }

    /// #4057 (Warden round 2, Low): the recovery wording follows the kind of
    /// failure. A permission failure leads with restoring permission; a
    /// dangling symlink or FIFO does not.
    #[test]
    fn the_unreadable_lock_recovery_leads_with_permission_only_for_a_permission_failure() {
        let fx = build();
        let repo = fx.open();
        let lock = reg(&fx, "wt").join("locked");
        std::fs::write(&lock, "reason").unwrap();
        let mut perms = std::fs::metadata(&lock).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
        std::fs::set_permissions(&lock, perms.clone()).unwrap();
        let denied = guard_lock(&repo, "wt", &fx.wt());
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
        std::fs::set_permissions(&lock, perms).unwrap();
        let denied = denied.expect_err("must refuse").stderr_line();
        assert!(
            denied.contains("Recover: restore read permission on "),
            "{denied}"
        );

        std::fs::remove_file(&lock).unwrap();
        std::os::unix::fs::symlink("/nonexistent-4057-target", &lock).unwrap();
        let dangling = guard_lock(&repo, "wt", &fx.wt())
            .expect_err("must refuse")
            .stderr_line();
        assert!(!dangling.contains("restore read permission"), "{dangling}");
        for text in [&denied, &dangling] {
            assert!(
                text.contains("once you have confirmed the lock is stale"),
                "{text}"
            );
            assert!(text.contains("directory, symlink or FIFO"), "{text}");
        }
    }

    // ─── #4346: read_lock_entry, guard_lock, lock_git_cannot_read ───

    fn lock_of(fx: &Fixture) -> PathBuf {
        reg(fx, "wt").join("locked")
    }

    fn read_lock(fx: &Fixture) -> LockEntry {
        read_lock_entry(&reg(fx, "wt"))
    }

    /// `read_lock_entry` on its own thread, so a FIFO that hangs it fails the
    /// test instead of the run.
    fn read_lock_bounded(fx: &Fixture) -> LockEntry {
        let registration = reg(fx, "wt");
        bounded(move || read_lock_entry(&registration))
    }

    /// `f` on its own thread; the test fails if it has not returned in 10 s.
    fn bounded<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || drop(tx.send(f())));
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .expect("the lock read hung")
    }

    fn make_fifo(path: &Path) {
        let status = Command::new("mkfifo").arg(path).status().unwrap();
        assert!(status.success(), "fixture: mkfifo");
    }

    fn is_root() -> bool {
        // SAFETY: geteuid has no preconditions and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

    /// R37 criterion: `read_lock_entry` over every shape of `locked`.
    #[test]
    fn read_lock_entry_classifies_every_shape_of_locked() {
        let fx = build();
        assert_eq!(read_lock(&fx), LockEntry::Absent, "absent");

        git_fixture(
            fx.repo.path(),
            &[
                "worktree",
                "lock",
                "--reason",
                "claude session h (pid 1 start x)",
                fx.wt().to_str().unwrap(),
            ],
        );
        assert_eq!(
            read_lock(&fx),
            LockEntry::Present(b"claude session h (pid 1 start x)\n".to_vec()),
            "written by git"
        );
        git_fixture(
            fx.repo.path(),
            &["worktree", "unlock", fx.wt().to_str().unwrap()],
        );

        git_fixture(
            fx.repo.path(),
            &["worktree", "lock", fx.wt().to_str().unwrap()],
        );
        assert_eq!(read_lock(&fx), LockEntry::Present(Vec::new()), "empty");
        git_fixture(
            fx.repo.path(),
            &["worktree", "unlock", fx.wt().to_str().unwrap()],
        );

        std::fs::write(lock_of(&fx), vec![b'x'; 4096]).unwrap();
        assert_eq!(
            read_lock(&fx),
            LockEntry::Present(vec![b'x'; 4096]),
            "exactly the cap"
        );

        std::fs::write(lock_of(&fx), vec![b'x'; 4097]).unwrap();
        assert_eq!(
            read_lock(&fx),
            LockEntry::Unreadable(LockUnreadable::TooLarge),
            "one over the cap"
        );
        std::fs::remove_file(lock_of(&fx)).unwrap();

        std::fs::create_dir(lock_of(&fx)).unwrap();
        assert!(
            matches!(
                read_lock(&fx),
                LockEntry::Unreadable(LockUnreadable::NotRegular {
                    kind: HandleKind::Directory,
                    ..
                })
            ),
            "directory"
        );
        std::fs::remove_dir(lock_of(&fx)).unwrap();

        std::os::unix::fs::symlink("/nonexistent-4346-target", lock_of(&fx)).unwrap();
        assert!(
            matches!(
                read_lock(&fx),
                LockEntry::Unreadable(LockUnreadable::Link { dangling: true, .. })
            ),
            "dangling link"
        );
        std::fs::remove_file(lock_of(&fx)).unwrap();

        let target = fx.wt_holder.path().join("lock-target");
        std::fs::write(&target, "held\n").unwrap();
        std::os::unix::fs::symlink(&target, lock_of(&fx)).unwrap();
        assert!(
            matches!(
                read_lock(&fx),
                LockEntry::Unreadable(LockUnreadable::Link {
                    dangling: false,
                    ..
                })
            ),
            "link to a regular file"
        );
        std::fs::remove_file(lock_of(&fx)).unwrap();

        make_fifo(&lock_of(&fx));
        assert!(
            matches!(
                read_lock_bounded(&fx),
                LockEntry::Unreadable(LockUnreadable::NotRegular {
                    kind: HandleKind::Fifo,
                    ..
                })
            ),
            "fifo"
        );
        std::fs::remove_file(lock_of(&fx)).unwrap();
    }

    /// Mode `000`: the open fails `EACCES`, which is a permission failure.
    #[test]
    fn read_lock_entry_reads_mode_000_as_a_permission_failure() {
        if is_root() {
            eprintln!("skipped: running as root, mode 000 does not stop the open");
            return;
        }
        let fx = build();
        std::fs::write(lock_of(&fx), "reason\n").unwrap();
        let mut perms = std::fs::metadata(lock_of(&fx)).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
        std::fs::set_permissions(lock_of(&fx), perms.clone()).unwrap();
        let entry = read_lock(&fx);
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
        std::fs::set_permissions(lock_of(&fx), perms).unwrap();
        let LockEntry::Unreadable(cause) = entry else {
            panic!("expected unreadable: {entry:?}");
        };
        assert!(cause.permission_denied(), "{cause:?}");
        assert!(lock_git_cannot_read(&cause), "{cause:?}");
    }

    /// R37 criterion: the guard's refusals and their texts.
    #[test]
    fn guard_lock_refuses_a_link_unreadable_and_a_regular_file_as_locked() {
        let fx = build();
        let repo = fx.open();
        let wt = fx.wt();

        let target = fx.wt_holder.path().join("lock-target");
        std::fs::write(&target, "held\n").unwrap();
        std::os::unix::fs::symlink(&target, lock_of(&fx)).unwrap();
        let err = guard_lock(&repo, "wt", &wt).expect_err("a link refuses");
        assert_eq!(err.reason_id(), "worktree-lock-unreadable", "{err:?}");
        assert_eq!(err.exit_code(), 3);
        let link_text = err.stderr_line();
        std::fs::remove_file(lock_of(&fx)).unwrap();

        std::fs::write(lock_of(&fx), b"pid \xff\n").unwrap();
        let err = guard_lock(&repo, "wt", &wt).expect_err("non-UTF-8 is a lock");
        assert_eq!(err.reason_id(), "worktree-locked", "{err:?}");
        assert_eq!(err.exit_code(), 3);
        let utf8_text = err.stderr_line();
        assert!(utf8_text.contains("pid \\xff"), "{utf8_text}");

        std::fs::write(lock_of(&fx), b"a\nb\n").unwrap();
        let err = guard_lock(&repo, "wt", &wt).expect_err("a lock");
        let multiline_text = err.stderr_line();
        assert!(multiline_text.contains("(a\\x0ab)"), "{multiline_text}");
        assert_eq!(multiline_text.lines().count(), 1, "{multiline_text}");

        std::fs::write(lock_of(&fx), b"").unwrap();
        let err = guard_lock(&repo, "wt", &wt).expect_err("an empty lock is a lock");
        assert_eq!(err.reason_id(), "worktree-locked", "{err:?}");
        assert_eq!(err.exit_code(), 3);
        let empty_text = err.stderr_line();
        assert!(!empty_text.contains("is locked ("), "{empty_text}");

        for text in [&link_text, &utf8_text, &multiline_text, &empty_text] {
            assert!(text.contains("then re-run the command"), "{text}");
            assert!(!text.contains("delete-branch"), "{text}");
        }
    }

    /// R37 criterion: `lock_git_cannot_read` and `lock_recovery`'s `rm -r`
    /// clause, over the six shapes.
    #[test]
    fn lock_git_cannot_read_is_true_for_four_shapes_and_gates_the_rm_clause() {
        let fx = build();
        let target = fx.wt_holder.path().join("lock-target");
        std::fs::write(&target, "held\n").unwrap();
        // Both calls run bounded: a FIFO that hung either would fail the test.
        let refusal = |fx: &Fixture| {
            let repo_path = fx.repo.path().to_path_buf();
            let wt = fx.wt();
            let text = bounded(move || {
                let repo = git2::Repository::open(repo_path).unwrap();
                guard_lock(&repo, "wt", &wt)
                    .expect_err("must refuse")
                    .stderr_line()
            });
            (text, read_lock_bounded(fx))
        };

        // (name, make, git cannot read it)
        type Make = fn(&Path, &Path);
        let shapes: [(&str, Make, bool); 6] = [
            ("fifo", |lock, _| make_fifo(lock), true),
            (
                "directory",
                |lock, _| std::fs::create_dir(lock).unwrap(),
                true,
            ),
            (
                "mode 000",
                |lock, _| {
                    std::fs::write(lock, "r\n").unwrap();
                    let mut perms = std::fs::metadata(lock).unwrap().permissions();
                    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
                    std::fs::set_permissions(lock, perms).unwrap();
                },
                true,
            ),
            (
                "dangling link",
                |lock, _| std::os::unix::fs::symlink("/nonexistent-4346-target", lock).unwrap(),
                true,
            ),
            (
                "4097 bytes",
                |lock, _| std::fs::write(lock, vec![b'x'; 4097]).unwrap(),
                false,
            ),
            (
                "link to a regular file",
                |lock, target| std::os::unix::fs::symlink(target, lock).unwrap(),
                false,
            ),
        ];
        for (name, make, cannot_read) in shapes {
            if name == "mode 000" && is_root() {
                continue;
            }
            make(&lock_of(&fx), &target);
            let (text, entry) = refusal(&fx);
            let LockEntry::Unreadable(cause) = entry else {
                panic!("{name}: expected unreadable: {entry:?}");
            };
            assert_eq!(
                lock_git_cannot_read(&cause),
                cannot_read,
                "{name}: {cause:?}"
            );
            assert_eq!(text.contains("rm -r"), cannot_read, "{name}: {text}");
            assert_eq!(text.contains("inspect"), !cannot_read, "{name}: {text}");
            // Restore permissions, then clear the entry for the next shape.
            let mut perms = std::fs::symlink_metadata(lock_of(&fx))
                .unwrap()
                .permissions();
            if !std::fs::symlink_metadata(lock_of(&fx))
                .unwrap()
                .is_symlink()
            {
                std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
                std::fs::set_permissions(lock_of(&fx), perms).unwrap();
            }
            if std::fs::symlink_metadata(lock_of(&fx)).unwrap().is_dir() {
                std::fs::remove_dir(lock_of(&fx)).unwrap();
            } else {
                std::fs::remove_file(lock_of(&fx)).unwrap();
            }
        }
    }

    /// The text of the function `name` in this file: from its signature to the
    /// closing brace at column 0.
    fn body_of(source: &str, name: &str) -> String {
        let start = source
            .find(&format!("fn {name}("))
            .unwrap_or_else(|| panic!("no fn {name}"));
        let rest = source.get(start..).expect("a char boundary");
        let end = rest.find("\n}\n").expect("fn end");
        rest.get(..end).expect("a char boundary").to_string()
    }

    /// The lines of `body` that still hold a by-name read of a path, after the
    /// two handle forms are removed. `needles` are assembled from parts so
    /// this test does not match itself.
    fn by_name_reads(body: &str) -> usize {
        let needles = [
            ["fs::", "read"].concat(),
            ["fs::", "metadata"].concat(),
            ["fs::", "symlink_metadata"].concat(),
            ["exi", "sts("].concat(),
            ["try_exi", "sts("].concat(),
            ["is_", "file("].concat(),
            ["meta", "data("].concat(),
            ["read_to_", "string"].concat(),
            ["read_", "link"].concat(),
        ];
        let handle_forms = [
            ["file.", "metadata()"].concat(),
            ["handle_md.", "is_file()"].concat(),
        ];
        body.lines()
            .map(|line| {
                let mut line = line.to_string();
                for form in &handle_forms {
                    line = line.replace(form.as_str(), "");
                }
                line
            })
            .filter(|line| needles.iter().any(|needle| line.contains(needle.as_str())))
            .count()
    }

    /// R37 criterion: neither `guard_lock` nor `read_lock_entry` looks the lock
    /// up by name after the open. Control: a seeded copy of the body holding a
    /// by-name check counts 1.
    #[test]
    fn the_lock_read_has_no_by_name_lookup_after_the_open() {
        let source = include_str!("worktree.rs");
        let guard = body_of(source, "guard_lock");
        let read = body_of(source, "read_lock_entry");
        assert_eq!(by_name_reads(&read), 0, "{read}");
        assert_eq!(by_name_reads(&guard), 0, "{guard}");
        assert!(guard.contains("read_lock_entry("), "{guard}");

        let seeded = read.replacen(
            "let lock = registration.join(\"locked\");",
            &format!(
                "let lock = registration.join(\"locked\");\n    let _ = lock.{}(",
                ["exi", "sts"].concat()
            ),
            1,
        );
        assert_ne!(seeded, read, "the seed did not apply");
        assert_eq!(by_name_reads(&seeded), 1, "{seeded}");
    }

    /// The lines of `body` holding a call to `open`, assembled from parts.
    fn opens(body: &str) -> usize {
        let needle = ["op", "en("].concat();
        body.lines().filter(|l| l.contains(needle.as_str())).count()
    }

    /// R37: "opens `<reg>/locked` once" is the claim, so `read_lock_entry`'s
    /// body holds exactly one `open(` (its handle is then judged and read, never
    /// opened again by name) and `guard_lock`'s holds none. Control: a seeded
    /// second open counts 2.
    #[test]
    fn read_lock_entry_opens_the_lock_exactly_once() {
        let source = include_str!("worktree.rs");
        let read = body_of(source, "read_lock_entry");
        assert_eq!(opens(&read), 1, "{read}");
        assert_eq!(opens(&body_of(source, "guard_lock")), 0);
        let seeded = read.replacen(
            "let handle_md",
            &format!(
                "let _again = std::fs::File::{}(&lock);\n    let handle_md",
                ["op", "en"].concat()
            ),
            1,
        );
        assert_ne!(seeded, read, "the seed did not apply");
        assert_eq!(opens(&seeded), 2, "{seeded}");
    }

    /// R37 cap: a sparse regular file of 1 TiB is `TooLarge` after reading
    /// 4097 bytes, not read to its end.
    #[test]
    fn a_sparse_lock_file_is_too_large_without_being_read_to_its_end() {
        let fx = build();
        let file = std::fs::File::create(lock_of(&fx)).unwrap();
        file.set_len(1 << 40).unwrap();
        drop(file);
        assert_eq!(
            read_lock_bounded(&fx),
            LockEntry::Unreadable(LockUnreadable::TooLarge)
        );
    }

    /// `permission_denied` is true only for `EACCES`: a registration that is a
    /// regular file fails the open with `ENOTDIR`, which git cannot be said to
    /// fail on either.
    #[test]
    fn an_open_error_that_is_not_eacces_is_not_a_permission_failure() {
        let fx = build();
        let not_a_dir = fx.wt_holder.path().join("a-file");
        std::fs::write(&not_a_dir, "x").unwrap();
        let LockEntry::Unreadable(cause) = read_lock_entry(&not_a_dir) else {
            panic!("expected unreadable");
        };
        assert!(matches!(cause, LockUnreadable::Open { .. }), "{cause:?}");
        assert!(!cause.permission_denied(), "{cause:?}");
        assert!(!lock_git_cannot_read(&cause), "{cause:?}");
    }

    /// `lock_git_cannot_read` by direct call: the allowlist is the four
    /// shapes, so a read error, a handle of another type and a too-large file
    /// are false, and a FIFO or directory handle is true.
    #[test]
    fn lock_git_cannot_read_answers_each_arm_by_direct_call() {
        let msg = || "m".to_string();
        let handle = |kind| LockUnreadable::NotRegular {
            message: msg(),
            kind,
        };
        assert!(lock_git_cannot_read(&handle(HandleKind::Fifo)));
        assert!(lock_git_cannot_read(&handle(HandleKind::Directory)));
        assert!(!lock_git_cannot_read(&handle(HandleKind::Other)));
        assert!(!lock_git_cannot_read(&LockUnreadable::Read {
            message: msg()
        }));
        assert!(!lock_git_cannot_read(&LockUnreadable::TooLarge));
        assert!(lock_git_cannot_read(&LockUnreadable::Open {
            message: msg(),
            permission_denied: true
        }));
        assert!(!lock_git_cannot_read(&LockUnreadable::Open {
            message: msg(),
            permission_denied: false
        }));
        assert!(lock_git_cannot_read(&LockUnreadable::Link {
            message: msg(),
            dangling: true
        }));
        assert!(!lock_git_cannot_read(&LockUnreadable::Link {
            message: msg(),
            dangling: false
        }));
    }

    /// `link_dangles` on a link loop: the `stat` fails `ELOOP`, not `NotFound`,
    /// so the link is not called dangling and the recovery says to inspect.
    #[test]
    fn a_link_loop_is_not_dangling() {
        let fx = build();
        let a = fx.wt_holder.path().join("a");
        let b = fx.wt_holder.path().join("b");
        std::os::unix::fs::symlink(&b, &a).unwrap();
        std::os::unix::fs::symlink(&a, &b).unwrap();
        assert!(!link_dangles(&a));
        std::fs::remove_file(&b).unwrap();
        assert!(link_dangles(&a), "control: with b gone the link dangles");
    }

    #[test]
    fn name_for_path_resolves_the_registered_name() {
        let fx = build();
        let repo = fx.open();
        assert_eq!(
            name_for_path(&repo, &fx.wt()).unwrap(),
            Some("wt".to_string())
        );
    }

    // ─── R47: resolution and the registration allow-list ───

    #[test]
    fn resolve_selects_by_canonical_path_and_prints_the_recorded_one() {
        let fx = build();
        let repo = fx.open();
        let link = fx.wt_holder.path().join("link-to-wt");
        std::os::unix::fs::symlink(fx.wt(), &link).unwrap();
        let via_link = resolve(&repo, &link).unwrap();
        let direct = resolve(&repo, &fx.wt()).unwrap();
        assert_eq!(via_link.name(), "wt");
        assert_eq!(via_link.path(), direct.path());
        assert_eq!(
            via_link.head_branch(),
            Some("feat"),
            "a symbolic HEAD names its branch"
        );
    }

    #[test]
    fn resolve_refuses_the_primary_a_subdirectory_and_an_unrelated_path() {
        let fx = build();
        let repo = fx.open();
        std::fs::create_dir_all(fx.wt().join("sub")).unwrap();
        for path in [
            fx.repo.path().to_path_buf(),
            fx.wt().join("sub"),
            fx.wt_holder.path().join("nowhere"),
        ] {
            let err = resolve(&repo, &path).unwrap_err();
            assert_eq!(err.reason_id(), "worktree-not-found", "{path:?}: {err:?}");
            assert_eq!(err.exit_code(), 2);
        }
    }

    #[test]
    fn resolve_names_worktree_prune_when_the_directory_was_removed_by_hand() {
        let fx = build();
        let repo = fx.open();
        std::fs::remove_dir_all(fx.wt()).unwrap();
        let err = resolve(&repo, &fx.wt()).unwrap_err();
        assert_eq!(err.reason_id(), "worktree-not-found");
        assert!(err.to_string().contains("worktree prune"), "{err}");
        assert!(
            fx.repo.path().join(".git/worktrees/wt").exists(),
            "the registration is untouched"
        );
    }

    fn registration(fx: &Fixture) -> PathBuf {
        fx.repo.path().join(".git").join("worktrees").join("wt")
    }

    /// The recursive delete is keyed on a path read from `<reg>/gitdir`, so
    /// the directory must name this registration back.
    #[test]
    fn a_worktree_whose_git_file_names_another_registration_is_refused() {
        let fx = build();
        let repo = fx.open();
        std::fs::write(fx.wt().join(".git"), "gitdir: /elsewhere\n").unwrap();
        let wt = resolve(&repo, &fx.wt()).unwrap();
        let err = state_guards(&repo, &wt, Verb::DeleteWorktree).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert!(err.to_string().contains(".git file does not name"), "{err}");
        assert!(fx.wt().exists(), "nothing is modified");
    }

    /// `worktree.useRelativePaths` (git 2.48+) writes the worktree's `.git`
    /// file and `<reg>/gitdir` as RELATIVE paths. Each is resolved against its
    /// own base (the worktree, the registration directory), never the
    /// process's working directory — or resolution and the removal-target
    /// guard would refuse every such tree.
    #[test]
    fn relative_gitdir_and_dot_git_paths_resolve_against_their_own_base() {
        let fx = build();
        let repo = fx.open();
        let reg = registration(&fx);
        let wt = fx.wt();
        let tmp_of = |p: &Path| p.file_name().unwrap().to_string_lossy().to_string();
        // <wt>/.git -> <repo>/.git/worktrees/wt ; <reg>/gitdir -> <wt>/.git.
        std::fs::write(
            wt.join(".git"),
            format!(
                "gitdir: ../../{}/.git/worktrees/wt\n",
                tmp_of(fx.repo.path())
            ),
        )
        .unwrap();
        std::fs::write(
            reg.join("gitdir"),
            format!("../../../../{}/wt/.git\n", tmp_of(fx.wt_holder.path())),
        )
        .unwrap();

        let resolved = resolve(&repo, &wt).unwrap();
        assert_eq!(
            lenient_canonical(resolved.path()),
            lenient_canonical(&wt),
            "the recorded path is the worktree, not a path relative to the cwd"
        );
        state_guards(&repo, &resolved, Verb::DeleteBranch).unwrap();
    }

    /// A recorded directory that HOLDS the primary checkout or the common
    /// directory is refused: removing it would delete the repository.
    #[test]
    fn a_directory_that_holds_the_repository_is_recognised() {
        let primary = Path::new("/work/outer/primary");
        let common = Path::new("/work/outer/primary/.git");
        assert!(holds_repository(
            Path::new("/work/outer"),
            &[primary, common]
        ));
        assert!(holds_repository(
            Path::new("/work/outer/primary"),
            &[primary, common]
        ));
        assert!(!holds_repository(Path::new("/work/wt"), &[primary, common]));
        assert!(!holds_repository(
            Path::new("/work/outer/pri"),
            &[primary, common]
        ));
    }

    #[test]
    fn the_allow_list_accepts_a_quiescent_harness_registration() {
        let fx = build();
        let reg = registration(&fx);
        let sha = "0123456789abcdef0123456789abcdef01234567";
        std::fs::write(reg.join("CLAUDE_BASE"), format!("{sha}\n")).unwrap();
        std::fs::write(reg.join("MERGE_RR"), "").unwrap();
        std::fs::write(reg.join("AUTO_MERGE"), format!("{sha}\n")).unwrap();
        std::fs::write(reg.join("REBASE_HEAD"), format!("{sha}\n")).unwrap();
        assert_eq!(registration_offenders(&reg).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn the_allow_list_names_each_entry_that_fails_its_rule() {
        let fx = build();
        let reg = registration(&fx);
        std::fs::write(reg.join("CLAUDE_BASE"), "not-a-sha\n").unwrap();
        std::fs::write(reg.join("MERGE_RR"), "x").unwrap();
        std::fs::write(reg.join("PUCK_PROBE"), "x").unwrap();
        std::fs::write(reg.join("AUTO_MERGE"), "tree\n").unwrap();
        std::fs::write(reg.join("CHERRY_PICK_HEAD"), "c\n").unwrap();
        let offenders = registration_offenders(&reg).unwrap().join("|");
        for name in [
            "CLAUDE_BASE",
            "MERGE_RR",
            "PUCK_PROBE",
            "AUTO_MERGE",
            "CHERRY_PICK_HEAD",
        ] {
            assert!(offenders.contains(name), "{name} missing from {offenders}");
        }
    }

    /// R40 (q): the built check, **read-only**, over every registration under
    /// THIS repository's own `.git/worktrees/*/` — the census that derived the
    /// allow-list. Expects zero offenders on trees no operation is running in;
    /// a refusal on a quiescent tree is a missing allow-list member and a
    /// spec revision, never a test edit. Run by hand
    /// (`cargo test -p merge-core r40_q_census -- --ignored --nocapture`):
    /// other sessions' worktrees are live, so a mid-operation tree is a
    /// legitimate refusal here and the count is the datum, not a CI gate.
    #[test]
    #[ignore = "R40 (q): a read-only census over this repository's live registrations, run by hand"]
    fn r40_q_census_over_this_repositorys_registrations() {
        // The production handle is the PRIMARY checkout's: `discover` from
        // inside a linked worktree opens that worktree, so go through the
        // common directory to its working directory.
        let linked = git2::Repository::discover(env!("CARGO_MANIFEST_DIR")).unwrap();
        let repo = git2::Repository::open(linked.commondir().parent().unwrap()).unwrap();
        let names = registered_names(&repo).unwrap();
        let mut refused = 0usize;
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for name in &names {
            let reg = registration_dir(&repo, name);
            for e in std::fs::read_dir(&reg).unwrap() {
                seen.insert(e.unwrap().file_name().to_string_lossy().to_string());
            }
            // The whole guard sequence `delete-branch` runs on a worktree —
            // resolution, the removal-target guard, duplicates, the
            // allow-list, nesting — not the allow-list alone: a guard
            // checked against fixtures and never against real trees is the
            // round-3 mistake R47 records.
            let verdict = recorded_path(&reg)
                .and_then(|p| resolve(&repo, &p))
                .and_then(|wt| state_guards(&repo, &wt, Verb::DeleteBranch));
            if verdict.is_err() {
                refused += 1;
            }
            println!(
                "census {name}: {}",
                match verdict {
                    Ok(()) => "ok".to_string(),
                    Err(e) => e.to_string(),
                }
            );
        }
        println!(
            "census: {} registrations enumerated, {refused} refused",
            names.len()
        );
        println!("census entry names: {seen:?}");
    }

    /// R38 (#4311, Warden H1): `.git` goes last, whatever order the directory
    /// lists. Each round locks one top-level directory (its child cannot be
    /// unlinked) under a different name, so `.git` sits on both sides of the
    /// failing entry in some listing; the removal fails every time and
    /// `.git` must survive every time.
    #[test]
    fn remove_worktree_directory_never_unlinks_dot_git_before_a_failing_entry() {
        use std::os::unix::fs::PermissionsExt as _;
        for locked in ["a", "m", "z", "target", "~", "0"] {
            let tmp = TempDir::new().unwrap();
            let wt = tmp.path().join("wt");
            std::fs::create_dir(&wt).unwrap();
            std::fs::write(wt.join(".git"), "gitdir: /x\n").unwrap();
            for other in ["b", "n", "y", "plain.txt"] {
                std::fs::write(wt.join(other), "x").unwrap();
            }
            let dir = wt.join(locked);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join("f"), "x").unwrap();
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();

            let result = remove_worktree_directory(&wt);

            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            let cause = result.expect_err("a locked entry cannot go");
            assert!(cause.contains(&format!("{locked}/f")), "{locked}: {cause}");
            assert!(
                wt.join(".git").exists(),
                "{locked}: .git was unlinked early"
            );
        }
    }

    #[test]
    fn remove_worktree_directory_removes_everything_including_dot_git() {
        let tmp = TempDir::new().unwrap();
        let wt = tmp.path().join("wt");
        std::fs::create_dir_all(wt.join("target/deep")).unwrap();
        std::fs::write(wt.join(".git"), "gitdir: /x\n").unwrap();
        std::fs::write(wt.join("target/deep/f"), "x").unwrap();

        remove_worktree_directory(&wt).unwrap();

        assert!(!wt.exists());
    }

    /// R38 (#4311, Warden round 2, Medium): an entry created after the walk
    /// and before `.git` goes (an editor's swap file, `.DS_Store`) must leave
    /// `.git` in place and be named, not cost `.git` and then fail the rmdir.
    #[test]
    fn remove_worktree_directory_keeps_dot_git_when_an_entry_appears_mid_walk() {
        let tmp = TempDir::new().unwrap();
        let wt = tmp.path().join("wt");
        std::fs::create_dir(&wt).unwrap();
        std::fs::write(wt.join(".git"), "gitdir: /x\n").unwrap();
        std::fs::write(wt.join("plain.txt"), "x").unwrap();

        let late = wt.join(".DS_Store");
        let cause = remove_worktree_directory_with(&wt, || {
            std::fs::write(&late, "x").unwrap();
        })
        .expect_err("an entry the walk missed must stop the removal");

        assert!(cause.contains(".DS_Store"), "{cause}");
        assert!(wt.join(".git").exists(), ".git was unlinked: {cause}");
        assert!(late.exists());
        assert!(!wt.join("plain.txt").exists(), "the walk's own work stands");
    }

    /// The worktree and registration directories the identity guard compares.
    fn identity_fixture(tmp: &TempDir) -> (PathBuf, PathBuf) {
        let wt = tmp.path().join("wt");
        let reg = tmp.path().join("reg");
        std::fs::create_dir(&wt).unwrap();
        std::fs::create_dir(&reg).unwrap();
        (wt, reg)
    }

    #[test]
    fn guard_target_identity_passes_a_short_gitdir_file_naming_the_registration() {
        let tmp = TempDir::new().unwrap();
        let (wt, reg) = identity_fixture(&tmp);
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", reg.display())).unwrap();

        guard_target_identity(&wt, &reg).expect("a healthy target passes");
    }

    /// Warden round 2, Low: a FIFO at `<wt>/.git` blocked `read_to_string`
    /// forever. The guard must answer within a bound, and refuse at exit 3.
    #[test]
    fn guard_target_identity_refuses_a_fifo_dot_git_within_a_bound() {
        let tmp = TempDir::new().unwrap();
        let (wt, reg) = identity_fixture(&tmp);
        let status = Command::new("mkfifo")
            .arg(wt.join(".git"))
            .status()
            .unwrap();
        assert!(status.success(), "fixture: mkfifo");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || drop(tx.send(guard_target_identity(&wt, &reg))));

        let result = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the identity guard hung on a FIFO");

        let err = result.expect_err("a FIFO is not a gitdir file");
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert!(format!("{err:?}").contains("not a regular file"), "{err:?}");
    }

    /// Warden round 2, Low: an oversized `.git` is refused past the cap, even
    /// when its first line names the registration.
    #[test]
    fn guard_target_identity_refuses_an_oversized_dot_git() {
        let tmp = TempDir::new().unwrap();
        let (wt, reg) = identity_fixture(&tmp);
        let mut text = format!("gitdir: {}\n", reg.display());
        text.push_str(&"x".repeat(usize::try_from(DOT_GIT_READ_CAP).unwrap()));
        std::fs::write(wt.join(".git"), text).unwrap();

        let err = guard_target_identity(&wt, &reg).expect_err("an oversized .git must refuse");

        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert!(format!("{err:?}").contains("longer than"), "{err:?}");
    }

    #[test]
    fn guard_target_identity_refuses_a_dot_git_that_is_a_link() {
        let tmp = TempDir::new().unwrap();
        let (wt, reg) = identity_fixture(&tmp);
        let real = tmp.path().join("real-gitdir");
        std::fs::write(&real, format!("gitdir: {}\n", reg.display())).unwrap();
        std::os::unix::fs::symlink(&real, wt.join(".git")).unwrap();

        let err = guard_target_identity(&wt, &reg).expect_err("a linked .git must refuse");

        assert_eq!(err.exit_code(), 3, "{err:?}");
    }

    /// A link inside the tree is removed as a link, never followed.
    #[test]
    fn remove_worktree_directory_does_not_follow_a_link() {
        let tmp = TempDir::new().unwrap();
        let keep = tmp.path().join("keep");
        std::fs::create_dir(&keep).unwrap();
        std::fs::write(keep.join("f"), "mine").unwrap();
        let wt = tmp.path().join("wt");
        std::fs::create_dir(&wt).unwrap();
        std::fs::write(wt.join(".git"), "gitdir: /x\n").unwrap();
        std::os::unix::fs::symlink(&keep, wt.join("link")).unwrap();

        remove_worktree_directory(&wt).unwrap();

        assert!(!wt.exists());
        assert!(keep.join("f").exists());
    }
}
