//! `home` — launch `claude` in the primary checkout or in a declared home
//! worktree, and create or delete a home with the landed-and-clean checks
//! (`docs/specs/2026-10-16-puck-home.md`, #3902).
//!
//! The list of homes is `<root>/.home-worktrees.toml`, kept out of git through
//! `<git-common-dir>/info/exclude` (R1, R2). `home` with no verb is a menu
//! (R4, in `tui.rs`); `home <name>` launches (R17), `--plain` launches `claude` with
//! nothing added (R19), and `create`, `adopt`, `delete` and `check` are its other
//! non-interactive verbs. Exit codes follow `merge` (R6 of
//! `docs/specs/puck-merge.md`): 0 done, 1 refused with nothing moved, 2
//! invalid invocation, 3 operational failure with nothing modified, 4 modified
//! and then failed. Every non-zero exit prints `<reason-id>: <message>` as
//! stderr's first line; the ids are the closed set in §5 of the spec.
//!
//! Names are never literals here (R12, #4025): the binary name is `argv[0]`
//! and the plugin name is `PUCK_PLUGIN_NAME`, read from the manifest by
//! `build.rs`.
//!
//! ⚠ A departure from the spec's text, recorded where it lives: the delete
//! liveness probe resolves `lsof` and `ps` from the inherited `PATH` only. The
//! spec's section 3 says it does so "as `hook_reclaim.rs#search_path` does",
//! but that function appends `/usr/sbin`, which would make R9's criterion
//! "`lsof` absent from `PATH` is `liveness-unknown`" impossible on macOS. A
//! CLI run from a terminal inherits a `PATH` that already carries `/usr/sbin`;
//! a hook's does not, which is why the hook appends it.

use std::fmt::Display;
use std::fs;
use std::io::{self, IsTerminal as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use clap::{Args, Command as ClapCommand, Subcommand};
use git2::Repository;
use merge_core::MergeError;
use merge_core::cleanup::{self, DeleteReceipt};
use merge_core::error::written_line;
use merge_core::memory::{self, MemoryCarried};
use merge_core::support::{shell_quote, shell_quote_path};
use merge_core::worktree::{LockEntry, LockUnreadable, lock_git_cannot_read, read_lock_entry};
use upstream_core::lock::{self, LockError};

use crate::config_registry::Value;
use crate::config_resolver::{ErrorKind, Setting, Source, resolve_default};
use crate::escape::{escaped, line_at, line_of};
use crate::hook_reclaim::{
    Budget, DEFAULT_PROBE_BUDGET_SECS, Tools, cwd_holders_keeping_ancestors, is_agent_id,
};
use crate::memory_carry::{self, Harvest};
use crate::retro_types::flatten;
use crate::session_agent::SESSION_AGENT_STEM;
use crate::tui::{self, Selection};

const LIST_FILE: &str = ".home-worktrees.toml";
const EXCLUDE_LINE: &str = "/.home-worktrees.toml";
const HOMES_KEY: &str = "homes";
const MAIN: &str = "main";
const WORKTREES_REL: &str = ".claude/worktrees";
const BRANCH_PREFIX: &str = "worktree-";
const LIST_LOCK: &str = "home.lock";
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
/// R16: the one variable the user-level file governs, and the one key of the
/// file's registry rows that drives it.
const CWD_VAR: &str = "CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR";
const CWD_KEY: &str = "maintain_project_working_dir";
const AGENT_PREFIX: &str = "agent-";
/// R5: `^[a-z0-9][a-z0-9-]{0,62}$`.
const NAME_MAX: usize = 63;
const PICKER_TITLE: &str = "choose where to launch claude";

#[derive(Args, Debug)]
#[command(disable_help_subcommand = true, args_conflicts_with_subcommands = true)]
pub struct HomeArgs {
    #[command(subcommand)]
    action: Option<HomeAction>,
    /// `main`, or a name on the list: launch `claude` there. A name that
    /// is a verb is that verb.
    name: Option<String>,
    /// Launch `claude` with nothing added, from the directory you are in, with
    /// no list and no repository needed. A settings `agent` key still applies.
    #[arg(long, conflicts_with = "name")]
    plain: bool,
}

#[derive(Subcommand, Debug)]
enum HomeAction {
    /// Validate a name, list it, and launch `claude` in it. The harness cuts
    /// the worktree; the list is rolled back if the launch cannot start.
    Create {
        /// A new home name: `[a-z0-9][a-z0-9-]{0,62}`, not a reserved name.
        name: String,
    },
    /// Delete a home: only when its worktree is landed, clean and unused.
    Delete {
        /// A name on the list.
        name: String,
    },
    /// List an existing harness worktree as a home. Launches nothing.
    Adopt {
        /// The name of a worktree at `.claude/worktrees/<name>` on `worktree-<name>`.
        name: String,
    },
    /// Report stale list state. Writes nothing.
    Check,
}

/// R-19's class: `puck home` is exempt whole (R-16), a launch or any verb. Matched with no
/// wildcard arm so a new verb does not compile until it is classed (`crate::gate`).
pub(crate) fn gate_class(args: &HomeArgs) -> crate::gate::Class {
    match args.action {
        None
        | Some(
            HomeAction::Create { .. }
            | HomeAction::Delete { .. }
            | HomeAction::Adopt { .. }
            | HomeAction::Check,
        ) => crate::gate::Class::Exempt,
    }
}

/// Runs the selected verb and returns the process exit code. After a
/// successful exec the process is `claude` and this never returns.
pub fn run(args: HomeArgs) -> i32 {
    // R19: before `Home::discover`, so no repository, list or R2 write is
    // involved.
    if args.plain {
        return report(&exec_resolved(None, &[], None));
    }
    match dispatch(args.action, args.name) {
        Ok(code) => code,
        Err(refusal) => report(&refusal),
    }
}

fn dispatch(action: Option<HomeAction>, name: Option<String>) -> Res<i32> {
    let cwd =
        std::env::current_dir().map_err(|err| Refusal::op("reading the working directory", err))?;
    let home = Home::discover(&cwd)?;
    match (action, name) {
        (None, None) => menu(&home),
        (None, Some(name)) => launch(&home, &name),
        (Some(action), _) => run_verb(&home, action),
    }
}

fn run_verb(home: &Home, action: HomeAction) -> Res<i32> {
    match action {
        HomeAction::Create { name } => create(home, &name),
        HomeAction::Delete { name } => delete(home, &SystemLiveness, &name),
        HomeAction::Adopt { name } => adopt(home, &name),
        HomeAction::Check => check(home),
    }
}

// ─── refusals ────────────────────────────────────────────────────────────────

/// A refusal or failure: the first stderr line, the exit code, extra stderr
/// lines, and the stdout lines printed with it.
#[derive(Debug)]
pub(crate) struct Refusal {
    pub(crate) first_line: String,
    pub(crate) exit: i32,
    pub(crate) stdout: Vec<String>,
    pub(crate) tail: Vec<String>,
    /// Set only where step (6) of R9 refuses before any removal began (a
    /// guard in front of the first removal). The failure handler routes on
    /// this and on nothing in the reason id or the exit code, both of which
    /// step (7)'s read-back produces for a removal that did happen.
    pub(crate) removal_not_started: bool,
}

pub(crate) type Res<T> = Result<T, Refusal>;

impl Refusal {
    fn new(id: &str, exit: i32, message: impl Display) -> Self {
        Self {
            first_line: format!("{id}: {message}"),
            exit,
            stdout: Vec::new(),
            tail: Vec::new(),
            removal_not_started: false,
        }
    }

    /// A `merge-core` refusal passed through under its own id and exit code.
    fn from_merge(err: &MergeError) -> Self {
        Self {
            first_line: err.stderr_line(),
            exit: err.exit_code(),
            stdout: Vec::new(),
            tail: Vec::new(),
            removal_not_started: false,
        }
    }

    /// A failed carry (`memory_carry::carry`) passed through under its own id
    /// and exit code: the first line of its text is stderr's first line, and
    /// the `written:` and `carry:` lines that follow are the tail.
    fn from_carry(err: &MergeError) -> Self {
        let text = err.stderr_line();
        let mut lines = text.lines();
        Self {
            first_line: lines.next().unwrap_or_default().to_string(),
            exit: err.exit_code(),
            stdout: Vec::new(),
            tail: lines.map(str::to_string).collect(),
            removal_not_started: false,
        }
    }

    /// The reason id: what precedes the first `: ` of the first stderr line.
    fn id(&self) -> &str {
        self.first_line
            .split_once(": ")
            .map_or(self.first_line.as_str(), |(id, _message)| id)
    }

    /// An operational failure that modified nothing (exit 3).
    fn op(context: &str, err: impl Display) -> Self {
        Self::new("operational-failure", 3, format!("{context}: {err}"))
    }

    fn with_stdout(mut self, lines: impl IntoIterator<Item = String>) -> Self {
        self.stdout.extend(lines);
        self
    }
}

/// Prints a refusal: stdout lines, then stderr's first line, then the rest.
fn report(refusal: &Refusal) -> i32 {
    for line in &refusal.stdout {
        println!("{line}");
    }
    for line in stderr_lines(refusal) {
        eprintln!("{line}");
    }
    refusal.exit
}

/// What [`report`] prints to stderr, in order: the first line, then the tail.
fn stderr_lines(refusal: &Refusal) -> impl Iterator<Item = &str> {
    std::iter::once(refusal.first_line.as_str()).chain(refusal.tail.iter().map(String::as_str))
}

/// R4: the exit-3 report for a terminal that failed.
pub(crate) fn terminal_failed(err: &io::Error) -> Refusal {
    Refusal::new("terminal-failed", 3, err)
}

/// R4: the exit-2 report for a cancelled picker.
pub(crate) fn picker_cancelled() -> Refusal {
    Refusal::new("picker-cancelled", 2, "nothing was launched")
}

/// This binary's name as the user typed it, quoted for a printed command.
fn bin() -> String {
    std::env::args_os().next().map_or_else(
        || "<bin>".to_string(),
        |arg| shell_quote(&arg.to_string_lossy()),
    )
}

// ─── the list (R1) ───────────────────────────────────────────────────────────

/// R17: the names no home may take, computed from clap's own table: `main`,
/// then every subcommand name and alias of `HomeAction`. A new verb extends the
/// set with no edit here.
fn reserved_names() -> Vec<String> {
    let table = <HomeAction as Subcommand>::augment_subcommands(ClapCommand::new("x"));
    let mut names = vec![MAIN.to_string()];
    for sub in table.get_subcommands() {
        names.push(sub.get_name().to_string());
        names.extend(sub.get_all_aliases().map(str::to_string));
    }
    names
}

/// R5, R17: a home name.
fn valid_name(name: &str) -> bool {
    !reserved_names().iter().any(|reserved| reserved == name)
        && (1..=NAME_MAX).contains(&name.len())
        && name
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_lowercase() || b.is_ascii_digit() || (i > 0 && b == b'-'))
}

/// R17: why `name` is refused, for `name-invalid` and `home-file-invalid`.
/// `name` is echoed through [`escaped`]; a reserved one is plain ASCII anyway.
fn name_cause(name: &str) -> String {
    let reserved = reserved_names();
    if reserved.iter().any(|taken| taken == name) {
        format!("`{}` is reserved ({})", escaped(name), reserved.join(", "))
    } else {
        format!(
            "`{}` must match [a-z0-9][a-z0-9-]{{0,62}} and not be reserved",
            escaped(name)
        )
    }
}

/// R1: one key `homes`, an array of valid, distinct names; unknown keys,
/// non-string elements and duplicates are rejected. An empty file is zero
/// homes. The line reported for a semantic error is the line of the offending
/// entry or key, because the `toml` table API carries spans only for syntax
/// errors.
pub(crate) fn parse_list(path: &Path, text: &str) -> Res<Vec<String>> {
    let invalid = |line: usize, cause: String| {
        Refusal::new(
            "home-file-invalid",
            2,
            format!("{}:{line} {cause}", path.display()),
        )
    };
    let table: toml::Table = text.parse().map_err(|err: toml::de::Error| {
        let line = err.span().map_or(1, |span| line_at(text, span.start));
        invalid(line, escaped(err.message()))
    })?;
    if let Some(key) = table.keys().find(|key| key.as_str() != HOMES_KEY) {
        return Err(invalid(
            line_of(text, key),
            format!("unknown key `{}`", escaped(key)),
        ));
    }
    let Some(value) = table.get(HOMES_KEY) else {
        return Ok(Vec::new());
    };
    let homes_line = line_of(text, HOMES_KEY);
    let toml::Value::Array(items) = value else {
        return Err(invalid(
            homes_line,
            format!("`{HOMES_KEY}` must be an array of strings"),
        ));
    };
    let mut names: Vec<String> = Vec::new();
    for item in items {
        let Some(name) = item.as_str() else {
            return Err(invalid(homes_line, "an entry is not a string".to_string()));
        };
        let line = line_of(text, &format!("\"{name}\""));
        if !valid_name(name) {
            return Err(invalid(line, name_cause(name)));
        }
        if names.iter().any(|seen| seen == name) {
            return Err(invalid(
                line,
                format!("`{}` is listed twice", escaped(name)),
            ));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// Writes `bytes` to `dest` through a temp file created `O_EXCL` beside it,
/// then a rename. A failure removes the temp file.
fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = dest.parent().unwrap_or_else(|| Path::new("."));
    let file = dest
        .file_name()
        .map_or_else(|| "file".into(), |name| name.to_string_lossy().into_owned());
    let tmp = dir.join(format!(
        ".{file}.tmp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let written = (|| {
        let mut handle = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        handle.write_all(bytes)?;
        handle.sync_all()?;
        fs::rename(&tmp, dest)
    })();
    if written.is_err() {
        drop(fs::remove_file(&tmp));
    }
    written
}

// ─── the repository ──────────────────────────────────────────────────────────

/// The primary checkout and what a verb needs of it. Opened from the common
/// directory, so a verb run inside a linked worktree reaches the primary.
pub(crate) struct Home {
    repo: Repository,
    /// The primary checkout's working directory, canonical.
    pub(crate) root: PathBuf,
    /// The repository's common git directory, canonical.
    common: PathBuf,
}

impl Home {
    pub(crate) fn discover(cwd: &Path) -> Res<Self> {
        let not_a_repo = || {
            Refusal::from_merge(&MergeError::NotARepository {
                path: cwd.to_path_buf(),
            })
        };
        let found = Repository::discover(cwd).map_err(|_source| not_a_repo())?;
        let common = found.commondir().to_path_buf();
        let repo = Repository::open(&common).map_err(|_source| not_a_repo())?;
        let root = repo
            .workdir()
            .ok_or_else(not_a_repo)?
            .canonicalize()
            .map_err(|err| Refusal::op("resolving the primary checkout", err))?;
        let common = common
            .canonicalize()
            .map_err(|err| Refusal::op("resolving the git directory", err))?;
        Ok(Self { repo, root, common })
    }

    fn list_path(&self) -> PathBuf {
        self.root.join(LIST_FILE)
    }

    fn worktrees_dir(&self) -> PathBuf {
        self.root.join(WORKTREES_REL)
    }

    fn lock_dir(&self) -> PathBuf {
        self.common.join(PLUGIN)
    }

    fn registration(&self, name: &str) -> PathBuf {
        self.common.join("worktrees").join(name)
    }

    fn branch_ref(name: &str) -> String {
        format!("refs/heads/{BRANCH_PREFIX}{name}")
    }

    /// The home branch's tip. Only "not found" means the branch is absent; any
    /// other failure reading the ref store is an error, never "not in use".
    fn branch_tip(&self, name: &str) -> Res<Option<git2::Oid>> {
        match self.repo.find_reference(&Self::branch_ref(name)) {
            Ok(reference) => Ok(reference.target()),
            Err(err) if err.code() == git2::ErrorCode::NotFound => Ok(None),
            Err(err) => Err(Refusal::op("reading the branch", err)),
        }
    }

    /// Whether the list is ignored. libgit2 answers first; an "ignored" answer
    /// is then confirmed by git itself.
    ///
    /// ⚠ A narrow, documented exception to libgit2-only (lead decision on #3902, activity 7290 Q1, not Peter's):
    /// libgit2 2.0.0 ranks `info/exclude` above a `.gitignore` negation
    /// (`!/.home-worktrees.toml`), where git ranks the `.gitignore` above it,
    /// so libgit2 alone calls a file ignored that git lists as untracked — a
    /// dirty primary that blocks `package` and `land`. `git check-ignore -q
    /// --no-index` exits 0 when ignored, 1 when not. `git` is resolved from
    /// `PATH` like the `lsof` and `ps` probes; absent, unrunnable or any other
    /// exit is the refusal `git-unavailable`, never a guess.
    fn ignored(&self, repo: &Repository) -> Res<bool> {
        let libgit2 = repo
            .is_path_ignored(LIST_FILE)
            .map_err(|err| Refusal::op("asking git whether the home list is ignored", err))?;
        if !libgit2 {
            return Ok(false);
        }
        let unavailable =
            |why: String| Refusal::new("git-unavailable", 3, format!("git check-ignore: {why}"));
        let cwd = std::env::current_dir().map_err(|err| unavailable(err.to_string()))?;
        let git = find_on_path("git", &cwd)
            .ok_or_else(|| unavailable("git was not found on PATH".to_string()))?;
        let status = Command::new(git)
            .arg("-C")
            .arg(&self.root)
            .args(["check-ignore", "-q", "--no-index", LIST_FILE])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|err| unavailable(err.to_string()))?;
        match status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            other => Err(unavailable(format!("exited {other:?}"))),
        }
    }

    /// R2, run first by every verb: refuse a tracked list; then make sure the
    /// list is excluded (writing `info/exclude` only when `write`).
    fn ensure_excluded(&self, write: bool) -> Res<Excluded> {
        let index = self
            .repo
            .index()
            .map_err(|err| Refusal::op("reading the index", err))?;
        if index.get_path(Path::new(LIST_FILE), 0).is_some() {
            return Err(Refusal::new(
                "home-file-tracked",
                1,
                format!("{LIST_FILE} is in the index; untrack it (git rm --cached) first"),
            ));
        }
        if self.ignored(&self.repo)? {
            return Ok(Excluded::Present);
        }
        if !write {
            return Ok(Excluded::Missing);
        }
        let path = self.common.join("info").join("exclude");
        let original = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
            Err(err) => return Err(Refusal::op("reading info/exclude", err)),
        };
        let mut next = original.clone().unwrap_or_default();
        if !next.is_empty() && !next.ends_with(b"\n") {
            next.push(b'\n');
        }
        next.extend_from_slice(EXCLUDE_LINE.as_bytes());
        next.push(b'\n');
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|err| Refusal::op("creating info/", err))?;
        }
        fs::write(&path, &next).map_err(|err| Refusal::op("writing info/exclude", err))?;
        let undo = ExcludeUndo { path, original };
        // A fresh handle: the first one may hold ignore rules it read before
        // the append.
        let fresh = Repository::open(&self.common)
            .map_err(|err| Refusal::op("reopening the repository", err))?;
        let confirmed = match self.ignored(&fresh) {
            Ok(confirmed) => confirmed,
            Err(refusal) => {
                undo.restore();
                return Err(refusal);
            }
        };
        if confirmed {
            Ok(Excluded::Appended(undo))
        } else {
            undo.restore();
            Err(Refusal::new(
                "home-file-not-ignored",
                1,
                format!(
                    "{LIST_FILE} is still not ignored after adding it to info/exclude; a .gitignore negates it"
                ),
            ))
        }
    }

    /// Runs `body` after R2; a refusal from `body` restores `info/exclude` to
    /// its original bytes. `body` receives whether the exclude line is missing
    /// (only possible when `write` is false).
    fn with_exclude(&self, write: bool, body: impl FnOnce(bool) -> Res<i32>) -> Res<i32> {
        let excluded = self.ensure_excluded(write)?;
        let outcome = body(matches!(excluded, Excluded::Missing));
        // Exit 4 means something was modified, so the exclude line stays: the
        // primary is not left dirty by an unignored list.
        if let Err(refusal) = &outcome
            && refusal.exit != 4
            && let Excluded::Appended(undo) = &excluded
        {
            undo.restore();
        }
        outcome
    }

    /// R3: the exclusive list lock. `exit` is the code a failure maps to.
    fn lock_list(&self, exit: i32) -> Res<lock::Guard> {
        let dir = self.lock_dir();
        fs::create_dir_all(&dir).map_err(|err| {
            Refusal::new(
                "list-write-failed",
                exit,
                format!("{}: {err}", dir.display()),
            )
        })?;
        lock::acquire(&dir.join(LIST_LOCK)).map_err(|err| match err {
            LockError::Locked => Refusal::new(
                "list-lock-timeout",
                exit,
                format!(
                    "{}: held by another run for 5 s",
                    dir.join(LIST_LOCK).display()
                ),
            ),
            LockError::Unavailable { path, message } => Refusal::new(
                "list-write-failed",
                exit,
                format!("{}: {message}", path.display()),
            ),
        })
    }

    fn read_list(&self) -> Res<Vec<String>> {
        let path = self.list_path();
        match fs::read_to_string(&path) {
            Ok(text) => parse_list(&path, &text),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(err) => Err(Refusal::op("reading the home list", err)),
        }
    }

    fn write_list(&self, names: &[String], exit: i32) -> Res<()> {
        let body = format!(
            "{HOMES_KEY} = [{}]\n",
            names
                .iter()
                .map(|name| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let path = self.list_path();
        write_atomic(&path, body.as_bytes()).map_err(|err| {
            Refusal::new(
                "list-write-failed",
                exit,
                format!("{}: {err}", path.display()),
            )
        })
    }

    /// Removes `name` from the list under the lock; an entry already absent is
    /// a no-op. `delete_if_empty` removes the file when nothing is left.
    fn remove_entry(&self, name: &str, exit: i32, delete_if_empty: bool) -> Res<()> {
        let _guard = self.lock_list(exit)?;
        let mut names = self.read_list()?;
        names.retain(|listed| listed != name);
        if names.is_empty() && delete_if_empty {
            return match fs::remove_file(self.list_path()) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(Refusal::new("list-write-failed", exit, err)),
            };
        }
        self.write_list(&names, exit)
    }
}

enum Excluded {
    Present,
    Missing,
    Appended(ExcludeUndo),
}

/// What it takes to put `info/exclude` back the way this run found it.
struct ExcludeUndo {
    path: PathBuf,
    original: Option<Vec<u8>>,
}

impl ExcludeUndo {
    fn restore(&self) {
        let outcome = match &self.original {
            Some(bytes) => fs::write(&self.path, bytes),
            None => fs::remove_file(&self.path),
        };
        if let Err(err) = outcome {
            eprintln!("warning: could not restore {}: {err}", self.path.display());
        }
    }
}

// ─── identity (R8, R15, R11) ─────────────────────────────────────────────────

/// What `lstat` says stands at `<root>/.claude/worktrees/<name>`.
enum Standing {
    Absent,
    Symlink,
    NotDirectory,
    Directory,
}

/// The facts about `<root>/.claude/worktrees/<name>` that decide whether it is
/// this home's worktree, read once and read-only (`Identity::read`). R8's
/// resolve, R15's `adopt` and R11's hint decision all consume it — three
/// mappings of one derivation, so `check` predicts exactly what `adopt` does
/// and `adopt` lists exactly what `delete` will later resolve. It reads
/// neither the harness lock, liveness, cleanliness nor landed state: none is
/// evidence of identity.
struct Identity {
    /// `<root>/.claude/worktrees/<name>`.
    target: PathBuf,
    standing: Standing,
    /// The registration whose canonical path is the canonical target.
    registered: Option<String>,
    /// Whether `refs/heads/worktree-<name>` exists.
    branch_exists: bool,
    /// A registered worktree OTHER than the target that holds the branch, and
    /// whether its path could not be statted (see `branch_held_elsewhere`).
    held_elsewhere: Option<(PathBuf, bool)>,
    /// Whether the target's symbolic HEAD is the home's branch; read only when
    /// a registration stands at an existing directory.
    on_branch: Option<bool>,
}

impl Identity {
    /// Every read happens before any fact is mapped, so a read error — the
    /// `lstat`, the registry, the ref store, any sibling's HEAD — is this
    /// function's `Err` and outranks whatever the other facts say (R15 row
    /// (a)). Nothing here short-circuits on a fact: a symlink does not skip the
    /// registry read, and an absent target does not skip the sibling scan.
    fn read(home: &Home, name: &str) -> Res<Self> {
        let target = home.worktrees_dir().join(name);
        let standing = match fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_symlink() => Standing::Symlink,
            Ok(meta) if meta.is_dir() => Standing::Directory,
            Ok(_) => Standing::NotDirectory,
            Err(err) if err.kind() == io::ErrorKind::NotFound => Standing::Absent,
            Err(err) => {
                return Err(Refusal::new(
                    "operational-failure",
                    3,
                    format!("{}: {err}", target.display()),
                ));
            }
        };
        // A symlink at the target would make `canonicalize` resolve to the tree
        // it points at, and every later comparison would call that tree "the
        // target" — so a link is compared as itself.
        let want = if matches!(standing, Standing::Symlink) {
            target.clone()
        } else {
            canonical_or(&target)
        };
        let names = merge_core::worktree::registered_names(&home.repo)
            .map_err(|err| Refusal::from_merge(&err))?;
        let held_elsewhere = home.branch_held_elsewhere(name, &want, &names)?;
        let mut registered = None;
        for reg in &names {
            let wt = home
                .repo
                .find_worktree(reg)
                .map_err(|err| Refusal::op("opening a worktree", err))?;
            if canonical_or(wt.path()) == want {
                registered = Some((reg.clone(), wt));
                break;
            }
        }
        let branch_exists = home.branch_tip(name)?.is_some();
        let on_branch = match (&registered, &standing) {
            (Some((_reg, wt)), Standing::Directory) => {
                let wt_repo = Repository::open_from_worktree(wt)
                    .map_err(|err| Refusal::op("opening the worktree", err))?;
                let head = wt_repo
                    .find_reference("HEAD")
                    .map_err(|err| Refusal::op("reading the worktree HEAD", err))?;
                let symbolic = head
                    .symbolic_target()
                    .map_err(|err| Refusal::op("reading the worktree HEAD", err))?;
                Some(symbolic == Some(Home::branch_ref(name).as_str()))
            }
            _ => None,
        };
        Ok(Self {
            target,
            standing,
            registered: registered.map(|(reg, _wt)| reg),
            branch_exists,
            held_elsewhere,
            on_branch,
        })
    }

    /// R8's order: the first fact that makes what stands (or is held) here not
    /// this home's worktree. Applies in every arm — a holder elsewhere is a
    /// mismatch even when the target's own directory is gone, because
    /// merge-core acts on the first existing worktree that holds the branch,
    /// wherever it is.
    fn mismatch(&self, name: &str) -> Option<String> {
        let target = self.target.display();
        match self.standing {
            Standing::Symlink => {
                return Some(format!("{target} is a symlink, not a worktree directory"));
            }
            Standing::NotDirectory => {
                return Some(format!("{target} exists but is not a directory"));
            }
            Standing::Absent | Standing::Directory => {}
        }
        if let Some((other, unreadable)) = &self.held_elsewhere {
            return Some(if *unreadable {
                format!(
                    "{} cannot be read; it may hold {}",
                    other.display(),
                    Home::branch_ref(name)
                )
            } else {
                format!(
                    "{} is checked out at {}, not only at {target}",
                    Home::branch_ref(name),
                    other.display(),
                )
            });
        }
        match (&self.standing, &self.registered, self.on_branch) {
            (Standing::Directory, None, _) => Some(format!(
                "{target} exists but is not a registered worktree of this repository"
            )),
            (Standing::Directory, Some(reg), Some(false)) => Some(format!(
                "{target} (registration {reg}) is not on {}",
                Home::branch_ref(name)
            )),
            _ => None,
        }
    }

    /// R15's rows (b) to (d); row (a) is `read`'s `Err`.
    fn adopt_verdict(&self, name: &str) -> Res<()> {
        if matches!(self.standing, Standing::Absent) {
            let detail = match &self.registered {
                Some(reg) => format!("registration {reg}"),
                None if self.branch_exists => format!("branch {BRANCH_PREFIX}{name}"),
                None => "nothing".to_string(),
            };
            return Err(Refusal::new(
                "not-a-worktree",
                1,
                format!(
                    "{name} ({detail}; no directory at {})",
                    self.target.display()
                ),
            ));
        }
        match self.mismatch(name) {
            Some(why) => Err(Refusal::new("worktree-head-mismatch", 1, why)),
            None => Ok(()),
        }
    }
}

/// Whether `adopt <name>` would accept the worktree at `name` — R15's
/// identity function and mapping, called by `adopt` and by `check`'s hint.
fn adoptable(home: &Home, name: &str) -> Res<()> {
    Identity::read(home, name)?.adopt_verdict(name)
}

/// R5-and-agent shape: `agent-` followed by what `is_agent_id` accepts.
fn agent_shaped(name: &str) -> bool {
    name.strip_prefix(AGENT_PREFIX).is_some_and(is_agent_id)
}

// ─── adopt (R15) ─────────────────────────────────────────────────────────────

/// R15: lists an existing harness worktree as a home and launches nothing. The
/// list is the only thing written, under R3's lock, which is held from the
/// list read to the write so a concurrent writer's entry is never lost.
fn adopt(home: &Home, name: &str) -> Res<i32> {
    home.with_exclude(true, |_missing| {
        if !valid_name(name) {
            return Err(Refusal::new("name-invalid", 2, name_cause(name)));
        }
        let guard = home.lock_list(3)?;
        let mut list = home.read_list()?;
        if list.iter().any(|listed| listed == name) {
            return Err(Refusal::new("name-taken", 1, format!("{name} (listed)")));
        }
        if agent_shaped(name) {
            return Err(Refusal::new(
                "agent-task-worktree",
                1,
                format!("{name} is a task worktree the harness owns; it is not adopted as a home"),
            ));
        }
        adoptable(home, name)?;
        list.push(name.to_string());
        home.write_list(&list, 3)?;
        drop(guard);
        println!("adopted: {}", home.worktrees_dir().join(name).display());
        Ok(0)
    })
}

// ─── check (R11) ─────────────────────────────────────────────────────────────

/// R11: one line per listed name with no worktree directory, one per
/// unlisted linked worktree under `.claude/worktrees/` (agent-shaped names
/// collapsed to one count line, carrying no hint), preceded by R2's
/// `exclude: missing`. Each unlisted line ends in `adopt`'s verdict (rev 4).
fn stale_report(home: &Home, list: &[String], exclude_missing: bool) -> Res<Vec<String>> {
    let mut lines = Vec::new();
    if exclude_missing {
        lines.push("exclude: missing".to_string());
    }
    let dir = home.worktrees_dir();
    for name in list {
        if !exists_strict(&dir.join(name), 3)? {
            lines.push(format!("stale: {name} listed, no worktree"));
        }
    }
    let registered = merge_core::worktree::registered_names(&home.repo)
        .map_err(|err| Refusal::from_merge(&err))?;
    let mut unlisted: Vec<String> = Vec::new();
    let mut agents = 0_usize;
    for name in &registered {
        let wt = home
            .repo
            .find_worktree(name)
            .map_err(|err| Refusal::op("opening a worktree", err))?;
        let path = canonical_or(wt.path());
        if path.parent() != Some(canonical_or(&dir).as_path()) {
            continue;
        }
        let Some(dir_name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if list.contains(&dir_name) {
            continue;
        }
        if agent_shaped(&dir_name) {
            agents += 1;
        } else {
            unlisted.push(dir_name);
        }
    }
    unlisted.sort();
    for dir_name in &unlisted {
        // R11 (rev 4): the hint only where `adopt` would accept; otherwise the
        // refusal it would return. A read error for ONE tree is that tree's
        // line, not the end of the report.
        let verdict = if valid_name(dir_name) {
            match adoptable(home, dir_name) {
                Ok(()) => format!("adopt with: {} home adopt {dir_name}", bin()),
                Err(refusal) => format!("not adoptable: {}", refusal.id()),
            }
        } else {
            "not adoptable: name-invalid".to_string()
        };
        lines.push(format!(
            "unlisted: {} ({verdict})",
            dir.join(dir_name).display()
        ));
    }
    if agents > 0 {
        lines.push(format!("unlisted: {agents} agent worktrees"));
    }
    Ok(lines)
}

fn check(home: &Home) -> Res<i32> {
    home.with_exclude(false, |missing| {
        let list = home.read_list()?;
        for line in stale_report(home, &list, missing)? {
            println!("{line}");
        }
        Ok(0)
    })
}

// ─── the launch environment (R16) ────────────────────────────────────────────

/// R16: a present `maintain_project_working_dir` key and the path it was read
/// from. Absence of the key, of the file, or of a usable `$HOME` is `None`, and
/// `None` leaves the environment as R6 passes it.
struct LaunchEnv {
    maintain: bool,
    path: PathBuf,
}

impl LaunchEnv {
    /// The `launch-env:` stderr line.
    fn line(&self) -> String {
        let state = if self.maintain { "=1" } else { " unset" };
        format!(
            "launch-env: {CWD_VAR}{state} ({})",
            escaped(&self.path.display().to_string())
        )
    }
}

/// R16: reads DS-1 through the settings resolver (R-2 of the puck-config spec),
/// whose registry is the file's grammar. Only `maintain_project_working_dir`
/// matters here: set means `Some`, anything else (no file, no usable `$HOME`,
/// the key absent) is `None` and leaves the environment as R6 passes it. A
/// content error anywhere in the file is exit 2 `home-config-invalid`, in any
/// row, and a read error is exit 3 `operational-failure`.
fn read_launch_env() -> Res<Option<LaunchEnv>> {
    let resolved = match resolve_default() {
        Ok(resolved) => resolved,
        Err(err) => {
            return Err(match err.kind() {
                ErrorKind::Content => Refusal::new("home-config-invalid", 2, err),
                ErrorKind::Read => Refusal::new("operational-failure", 3, err),
            });
        }
    };
    let setting = resolved
        .settings
        .into_iter()
        .find(|setting| setting.key == CWD_KEY);
    Ok(match setting {
        Some(Setting {
            value: Some(Value::Boolean(maintain)),
            source: Source::File(path),
            ..
        }) => Some(LaunchEnv { maintain, path }),
        _ => None,
    })
}

// ─── launch (R6) and the menu (R4) ───────────────────────────────────────────

/// Resolves `name` on `PATH` as a shell would, against `cwd`, and returns an
/// absolute, normalised path to an executable regular file.
fn find_on_path(name: &str, cwd: &Path) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let dir = if dir.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            dir
        };
        let candidate = dir.join(name);
        let absolute = if candidate.is_absolute() {
            candidate
        } else {
            cwd.join(candidate)
        };
        // `components()` drops an interior `.`, so `<cwd>/./claude` prints and
        // execs as `<cwd>/claude`.
        let normal: PathBuf = absolute.components().collect();
        if let Ok(meta) = fs::metadata(&normal)
            && meta.is_file()
            && meta.permissions().mode() & 0o111 != 0
        {
            return Some(normal);
        }
    }
    None
}

/// R6, R18: replaces this process with `claude` and R18's args for `target`,
/// run in the primary root. Returns only on failure.
fn exec_claude(home: &Home, target: &str, launch_env: Option<&LaunchEnv>) -> Refusal {
    exec_resolved(Some(&home.root), &launch_args(target), launch_env)
}

/// R18's table: the args after `argv[0]` for `main` or a home.
fn launch_args(target: &str) -> Vec<String> {
    let mut args = vec![
        "--agent".to_string(),
        format!("{PLUGIN}:{SESSION_AGENT_STEM}"),
    ];
    if target != MAIN {
        // One element: `-w, --worktree [name]` takes an optional value (§8).
        args.push(format!("--worktree={target}"));
    }
    args
}

/// R6, R19: prints `launching:` (the absolute path, then each arg after a
/// single space, then R16's `launch-env:` when the file carries the key) and
/// replaces this process with `claude`. With a `root` it runs there with `PWD`
/// set and R16's variable applied; with none (`--plain`) the invoked cwd and the
/// environment stay as they are. Returns only on failure.
fn exec_resolved(root: Option<&Path>, args: &[String], launch_env: Option<&LaunchEnv>) -> Refusal {
    let failed = |err: &dyn Display| Refusal::new("launch-failed", 3, format!("claude: {err}"));
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(err) => return Refusal::op("reading the working directory", err),
    };
    let Some(claude) = find_on_path("claude", &cwd) else {
        return failed(&io::Error::from_raw_os_error(libc::ENOENT));
    };
    let shown: String = args.iter().map(|arg| format!(" {arg}")).collect();
    eprintln!("launching: {}{shown}", claude.display());
    if let Some(launch_env) = launch_env {
        eprintln!("{}", launch_env.line());
    }
    // Nothing runs after the exec, so everything buffered goes out first.
    drop(io::stdout().flush());
    drop(io::stderr().flush());
    let mut command = Command::new(&claude);
    command.arg0("claude").args(args);
    if let Some(root) = root {
        // `PWD` follows the directory change, as a shell's `cd` would leave it
        // (Q2, #3902).
        command.current_dir(root).env("PWD", root);
    }
    // `CWD_VAR` is set or removed as R16's file says; the rest of the
    // environment passes through unchanged.
    match launch_env {
        Some(LaunchEnv { maintain: true, .. }) => {
            command.env(CWD_VAR, "1");
        }
        Some(LaunchEnv {
            maintain: false, ..
        }) => {
            command.env_remove(CWD_VAR);
        }
        None => {}
    }
    failed(&command.exec())
}

fn launch(home: &Home, name: &str) -> Res<i32> {
    home.with_exclude(true, |_missing| {
        let list = home.read_list()?;
        if name != MAIN && !list.iter().any(|listed| listed == name) {
            let mut refusal = Refusal::new(
                "not-a-home",
                1,
                format!("{} is not on the list", flatten(name)),
            );
            let known: Vec<&str> = std::iter::once(MAIN)
                .chain(list.iter().map(String::as_str))
                .collect();
            refusal.tail.push(format!("known: {}", known.join(" ")));
            return Err(refusal);
        }
        let launch_env = read_launch_env()?;
        Err(exec_claude(home, name, launch_env.as_ref()))
    })
}

fn menu(home: &Home) -> Res<i32> {
    home.with_exclude(true, |missing| {
        let list = home.read_list()?;
        let report_lines = stale_report(home, &list, missing)?;
        let mut items = vec![MAIN.to_string()];
        items.extend(list);
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            let mut refusal = Refusal::new(
                "not-a-tty",
                2,
                "the menu needs a terminal on stdin and stdout",
            );
            refusal.tail.extend(report_lines);
            for item in &items {
                refusal
                    .tail
                    .push(format!("launch with: {} home {item}", bin()));
            }
            return Err(refusal);
        }
        let launch_env = match read_launch_env() {
            Ok(launch_env) => launch_env,
            Err(mut refusal) => {
                refusal.tail.extend(report_lines);
                return Err(refusal);
            }
        };
        for line in &report_lines {
            eprintln!("{line}");
        }
        match tui::select(io::stdout(), PICKER_TITLE, &items) {
            Ok(Selection::Picked(index)) => match items.get(index) {
                Some(target) => Err(exec_claude(home, target, launch_env.as_ref())),
                None => Err(Refusal::op("the picker", "picked an index past the list")),
            },
            Ok(Selection::Cancelled) => Err(picker_cancelled()),
            Err(err) => Err(terminal_failed(&err)),
        }
    })
}

// ─── create (R7) ─────────────────────────────────────────────────────────────

fn create(home: &Home, name: &str) -> Res<i32> {
    home.with_exclude(true, |_missing| {
        if !valid_name(name) {
            return Err(Refusal::new("name-invalid", 2, name_cause(name)));
        }
        let launch_env = read_launch_env()?;
        let existed = exists_strict(&home.list_path(), 3)?;
        let guard = home.lock_list(3)?;
        let mut list = home.read_list()?;
        if let Some(surface) = home.name_taken(name, &list)? {
            return Err(Refusal::new("name-taken", 1, format!("{name} ({surface})")));
        }
        list.push(name.to_string());
        home.write_list(&list, 3)?;
        drop(guard);

        let launch_failure = exec_claude(home, name, launch_env.as_ref());
        // The exec returned: take our own entry back out, and only ours — a
        // concurrent `create` may have appended since.
        match home.remove_entry(name, 4, !existed) {
            Ok(()) => Err(launch_failure),
            Err(mut restore_failure) => {
                restore_failure.tail.push(launch_failure.first_line.clone());
                restore_failure
                    .tail
                    .push(format!("recover: {} home delete {name}", bin()));
                Err(restore_failure)
            }
        }
    })
}

impl Home {
    /// The path of a registered worktree OTHER than `want` (canonical) that
    /// holds the home's branch, if any — found the way merge-core finds it
    /// (by branch, over every worktree whose directory exists), so a guard
    /// keyed on the target cannot disagree with the destroyer, which acts on
    /// the first such worktree it meets. A worktree whose directory is gone
    /// (NotFound) is skipped, as merge-core skips it. One whose path cannot be
    /// statted for any other reason counts as a holder: it may be holding the
    /// branch, and "cannot tell" is a refusal, not absence.
    ///
    /// Every sibling is read even after a holder is found: a later sibling's
    /// read error outranks a holder (R15 row (a)), so the scan never stops
    /// early. `names` is merge-core's shared enumeration, which refuses a
    /// registration libgit2's own list silently drops (#4057) — that drop
    /// would otherwise read as "holds nothing".
    fn branch_held_elsewhere(
        &self,
        name: &str,
        want: &Path,
        names: &[String],
    ) -> Res<Option<(PathBuf, bool)>> {
        let want_ref = Self::branch_ref(name);
        let mut holder = None;
        for reg in names {
            let wt = self
                .repo
                .find_worktree(reg)
                .map_err(|err| Refusal::op("opening a worktree", err))?;
            if canonical_or(wt.path()) == want {
                continue;
            }
            match fs::metadata(wt.path()) {
                Ok(_) => {}
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(_unreadable) => {
                    holder.get_or_insert((wt.path().to_path_buf(), true));
                    continue;
                }
            }
            let wt_repo = Repository::open_from_worktree(&wt)
                .map_err(|err| Refusal::op("opening a worktree to read its HEAD", err))?;
            let head = wt_repo
                .find_reference("HEAD")
                .map_err(|err| Refusal::op("reading a worktree HEAD", err))?;
            let symbolic = head
                .symbolic_target()
                .map_err(|err| Refusal::op("reading a worktree HEAD", err))?;
            if symbolic == Some(want_ref.as_str()) {
                holder.get_or_insert((wt.path().to_path_buf(), false));
            }
        }
        Ok(holder)
    }

    /// A surface that cannot be read is an error (exit 3), never a free name.
    fn name_taken(&self, name: &str, list: &[String]) -> Res<Option<&'static str>> {
        if list.iter().any(|listed| listed == name) {
            return Ok(Some("listed"));
        }
        let registered = merge_core::worktree::registered_names(&self.repo)
            .map_err(|err| Refusal::from_merge(&err))?;
        if registered.iter().any(|reg| reg == name) {
            return Ok(Some("registered worktree"));
        }
        match fs::symlink_metadata(self.worktrees_dir().join(name)) {
            Ok(_) => return Ok(Some("directory")),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(Refusal::op("looking for the worktree directory", err)),
        }
        if self.branch_tip(name)?.is_some() {
            return Ok(Some("branch"));
        }
        Ok(None)
    }
}

// ─── liveness (R9, R14 seam 2) ───────────────────────────────────────────────

/// The process-table collaborator: whether a PID is alive, and who has a cwd
/// inside a directory. Substituted only at this system boundary.
pub(crate) trait Liveness {
    fn pid_alive(&self, pid: i32) -> bool;
    /// PIDs with a cwd at or under `root`, excluding this process and its
    /// descendants but NOT its ancestors.
    fn cwd_holders(&self, root: &Path) -> Result<Vec<u32>, String>;
}

pub(crate) struct SystemLiveness;

impl Liveness for SystemLiveness {
    fn pid_alive(&self, pid: i32) -> bool {
        // SAFETY: signal 0 delivers nothing; the call only checks that the PID
        // exists and may be signalled.
        let rc = unsafe { libc::kill(pid, 0) };
        // EPERM means it exists and belongs to someone else: alive.
        rc == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    fn cwd_holders(&self, root: &Path) -> Result<Vec<u32>, String> {
        let cwd = std::env::current_dir().map_err(|err| err.to_string())?;
        let tool = |name: &str| {
            find_on_path(name, &cwd)
                .map(PathBuf::into_os_string)
                .ok_or_else(|| format!("{name} was not found on PATH"))
        };
        let tools = Tools {
            lsof: tool("lsof")?,
            ps: tool("ps")?,
            df: "df".into(),
        };
        let budget = Budget::new(Duration::from_secs(DEFAULT_PROBE_BUDGET_SECS));
        cwd_holders_keeping_ancestors(&tools, root, &budget).map_err(|err| err.to_string())
    }
}

/// R9 (2): the PID a harness lock reason names, from `\(pid (\d+) `. A PID
/// that is not positive or does not fit `pid_t` is no PID: `kill(0, …)` and
/// `kill(-n, …)` address process groups.
pub(crate) fn parse_lock_pid(reason: &str) -> Option<i32> {
    let (_, rest) = reason.split_once("(pid ")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if !rest.get(digits.len()..)?.starts_with(' ') {
        return None;
    }
    let pid: i32 = digits.parse().ok()?;
    (pid > 0).then_some(pid)
}

// ─── delete (R8 to R10) ──────────────────────────────────────────────────────

fn delete(home: &Home, live: &dyn Liveness, name: &str) -> Res<i32> {
    home.with_exclude(true, |_missing| {
        let list = home.read_list()?;
        if !list.iter().any(|listed| listed == name) {
            return Err(Refusal::new(
                "not-a-home",
                1,
                format!("{} is not on the list", flatten(name)),
            ));
        }
        let Some(run) = DeleteRun::resolve(home, name, live)? else {
            home.remove_entry(name, 3, false)?;
            println!("removed: entry only");
            return Ok(0);
        };
        run.run()
    })
}

/// What the landed predicate proved: the receipt `execute` consumes, and the
/// branch tip it captured (read again here, because the receipt is opaque).
pub(crate) struct Landed {
    receipt: DeleteReceipt,
    pub(crate) tip: git2::Oid,
}

/// One `delete`: R9's steps as separately callable functions (R14 seam 1),
/// each refusing before the next.
pub(crate) struct DeleteRun<'a> {
    home: &'a Home,
    name: &'a str,
    live: &'a dyn Liveness,
    /// `refs/heads/worktree-<name>`'s short name.
    branch: String,
    /// `<root>/.claude/worktrees/<name>`.
    target: PathBuf,
    /// The registered worktree whose path is `target`.
    registered: Option<String>,
}

impl<'a> DeleteRun<'a> {
    /// R8: resolves the worktree BY PATH from the repository's own
    /// enumeration and requires its HEAD to be the home's branch. `Ok(None)`
    /// when neither a worktree nor the branch exists (entry only).
    pub(crate) fn resolve(
        home: &'a Home,
        name: &'a str,
        live: &'a dyn Liveness,
    ) -> Res<Option<Self>> {
        let id = Identity::read(home, name)?;
        if let Some(why) = id.mismatch(name) {
            return Err(Refusal::new("worktree-head-mismatch", 1, why));
        }
        // Neither a worktree nor the branch: the entry alone is stale.
        if id.registered.is_none() && !id.branch_exists && matches!(id.standing, Standing::Absent) {
            return Ok(None);
        }
        Ok(Some(Self {
            home,
            name,
            live,
            branch: format!("{BRANCH_PREFIX}{name}"),
            target: id.target,
            registered: id.registered,
        }))
    }

    fn registration_name(&self) -> &str {
        self.registered.as_deref().unwrap_or(self.name)
    }

    /// Whether there is a registered tree on disk to probe and harvest. A
    /// target that cannot be statted is an error, never "no tree".
    fn has_tree(&self) -> Res<bool> {
        Ok(self.registered.is_some() && exists_strict(&self.target, 3)?)
    }

    /// Step (1), run unconditionally: refuse from inside the target and on any
    /// holder of a cwd inside it. A probe that cannot answer is an error.
    pub(crate) fn probe_liveness(&self) -> Res<()> {
        if !self.has_tree()? {
            return Ok(());
        }
        let target = canonical_or(&self.target);
        let here = std::env::current_dir()
            .map(|cwd| canonical_or(&cwd))
            .map_err(|err| Refusal::op("reading the working directory", err))?;
        if here.starts_with(&target) {
            return Err(Refusal::new(
                "delete-from-inside",
                1,
                format!("run it from outside {}", target.display()),
            ));
        }
        match self.live.cwd_holders(&target) {
            Err(why) => Err(Refusal::new("liveness-unknown", 3, why)),
            Ok(pids) if pids.is_empty() => Ok(()),
            Ok(pids) => Err(Refusal::new(
                "worktree-in-use",
                1,
                format!(
                    "{} is the cwd of pid {}",
                    target.display(),
                    pids.iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )),
        }
    }

    /// The one read of the lock (`puck-merge.md` R37): `None` when no worktree
    /// is registered, otherwise `merge_core`'s `read_lock_entry` of its
    /// registration. Steps (2), (5) and (6) read through here; the failure
    /// handler reads the same function on the registration it still finds.
    fn lock_entry(&self) -> Option<LockEntry> {
        let reg = self.registered.as_ref()?;
        Some(read_lock_entry(&self.home.registration(reg)))
    }

    fn refuse_if_pid_alive(&self, reason: &str) -> Res<()> {
        let pid = parse_lock_pid(reason).ok_or_else(|| {
            Refusal::new(
                "lock-reason-unknown",
                1,
                format!("the worktree lock reason names no PID: {reason:?}"),
            )
        })?;
        if self.live.pid_alive(pid) {
            return Err(Refusal::new(
                "worktree-in-use",
                1,
                format!("the worktree lock names pid {pid}, which is alive"),
            ));
        }
        Ok(())
    }

    /// Step (2): the lock. `Ok(Some(reason))` is a lock whose PID is dead, the
    /// reason being the file's exact bytes. A lock that cannot be read, or
    /// whose bytes are not UTF-8, is `worktree-lock-unreadable`: such a reason
    /// can be neither parsed for a PID nor written back by the restore.
    pub(crate) fn read_lock(&self) -> Res<Option<String>> {
        match self.lock_entry() {
            None | Some(LockEntry::Absent) => Ok(None),
            Some(LockEntry::Unreadable(cause)) => Err(lock_unreadable(&cause)),
            Some(LockEntry::Present(bytes)) => {
                let reason = String::from_utf8(bytes)
                    .map_err(|_not_utf8| lock_unreadable(&"its bytes are not UTF-8"))?;
                self.refuse_if_pid_alive(&reason)?;
                Ok(Some(reason))
            }
        }
    }

    /// Step (3): `merge_core`'s landed-and-clean predicate, refusals passed
    /// through under their own ids.
    pub(crate) fn predicate(&self) -> Res<Landed> {
        let receipt = cleanup::predicate(&self.home.repo, &self.branch)
            .map_err(|err| Refusal::from_merge(&err))?;
        // Structural guard: the worktree merge-core will destroy must be the
        // one steps (1) and (2) probed. `resolve` already refuses any other
        // holder; this keeps the two identities equal even if a worktree
        // appears in between or `resolve`'s enumeration is ever wrong.
        let probed = if self.has_tree()? {
            Some(canonical_or(&self.target))
        } else {
            None
        };
        let destroyed = receipt.worktree().map(canonical_or);
        if destroyed != probed {
            return Err(Refusal::new(
                "worktree-head-mismatch",
                1,
                format!(
                    "merge-core would remove {} but the guards probed {}",
                    destroyed
                        .as_deref()
                        .map_or_else(|| "no worktree".to_string(), |p| p.display().to_string()),
                    probed
                        .as_deref()
                        .map_or_else(|| "no worktree".to_string(), |p| p.display().to_string()),
                ),
            ));
        }
        let tip = self
            .home
            .branch_tip(self.name)?
            .ok_or_else(|| Refusal::op("reading the branch tip", &self.branch))?;
        Ok(Landed { receipt, tip })
    }

    /// Step (4): R10, the harvest of ignored agent memory — the carry spec's
    /// R29 operation, keyed on the home's name, with no policy tree, ending in
    /// R21's check. Its refusals pass through under their own ids.
    ///
    /// Also returns R35's proof that R21's check passed for the tree, which
    /// step (6) spends. A home with no tree on disk runs no carry and makes no
    /// proof: step (6) takes the proof for no worktree instead.
    pub(crate) fn harvest(&self) -> Res<(Harvest, Option<MemoryCarried>)> {
        if !self.has_tree()? {
            return Ok((Harvest::default(), None));
        }
        let carried = memory_carry::carry(&self.home.root, &self.target, None)
            .map_err(|err| Refusal::from_carry(&err))?;
        Ok((carried.report, Some(carried.proof)))
    }

    /// Step (5): re-probe, re-read the lock, compare its reason byte for byte
    /// with step (2)'s, re-test its PID, then unlock. A refusal here comes
    /// after the harvest and still prints the `memory:` lines. When step (4)
    /// wrote, each refusal is exit 4 under its own id, with one `written:` line
    /// per written path and nothing else: the harvest's additive copies are
    /// modifications, which exit 1 and 3 deny (`puck-merge.md` R6, R48). The
    /// choice is made here, given the harvest, so a test that calls the step
    /// functions in order exercises it.
    pub(crate) fn unlock(&self, step2: &Option<String>, harvest: &Harvest) -> Res<()> {
        let with_memory = |mut refusal: Refusal| {
            refusal = refusal.with_stdout(harvest.lines());
            if !harvest.written.is_empty() {
                refusal.exit = 4;
                refusal.tail = harvest
                    .written
                    .iter()
                    .map(|path| written_line(path))
                    .collect();
            }
            refusal
        };
        self.probe_liveness().map_err(with_memory)?;
        let current = match self.lock_entry() {
            None | Some(LockEntry::Absent) => None,
            Some(LockEntry::Present(bytes)) => Some(bytes),
            Some(LockEntry::Unreadable(cause)) => {
                return Err(with_memory(lock_unreadable(&cause)));
            }
        };
        let changed = |why: &str| {
            with_memory(Refusal::new(
                "lock-changed",
                1,
                format!("the worktree lock {why} since it was first read"),
            ))
        };
        match (step2, current) {
            (None, None) => Ok(()),
            (None, Some(_)) => Err(changed("appeared")),
            (Some(_), None) => Err(changed("disappeared")),
            (Some(first), Some(now)) => {
                // Bytes, not text: a lock rewritten to something that is not
                // UTF-8 has changed.
                if now != first.as_bytes() {
                    return Err(changed("changed"));
                }
                self.refuse_if_pid_alive(first).map_err(with_memory)?;
                let reg = self.registration_name();
                self.home
                    .repo
                    .find_worktree(reg)
                    .and_then(|wt| wt.unlock())
                    .map_err(|err| {
                        with_memory(Refusal::new(
                            "worktree-unlock-failed",
                            3,
                            format!("could not unlock the worktree: {err}"),
                        ))
                    })
            }
        }
    }

    /// Step (6): `merge_core`'s destructive steps. An `Err` is exit 4, except
    /// the refusals made before anything is removed: this function's own lock
    /// re-read and `merge_core`'s guards
    /// (the lock, and the target's identity, `puck-merge.md` R37), run here and
    /// again inside [`cleanup::execute_staged`] as its first act. Those are
    /// exit 3 when step (2) found no lock and step (4) wrote nothing, so
    /// nothing was modified, and exit 4 keeping their own id when step (5)
    /// unlocked the tree or step (4) wrote (S-HOME-9). Either way they carry
    /// `removal_not_started`, which is what the failure handler routes on.
    /// The choice is made here, given those two inputs, so a test that calls
    /// the step functions in order exercises it.
    ///
    /// ⚠ Fail-closed lock re-read first (control-integrity): a `locked` entry
    /// that is present or cannot be read refuses. The guards inside
    /// `cleanup::execute_staged` check it again; since #4311 no libgit2 prune
    /// is involved, so nothing else checks the lock at the moment of removal.
    ///
    /// `proof` is step (4)'s (R35). A home with no tree on disk has none, and
    /// gets `memory::no_worktree_proof` for step (3)'s receipt; if that returns
    /// none the receipt names a worktree step (4) did not carry, and the
    /// removal is refused like any proof that does not match.
    pub(crate) fn execute(
        &self,
        landed: &Landed,
        step2: &Option<String>,
        harvest: &Harvest,
        proof: Option<MemoryCarried>,
    ) -> Res<()> {
        // These refusals fire before any removal, so they carry the same
        // `removal_not_started` marker and exit rule as the guards below
        // (puck-merge R6: exit 1/3 means nothing was modified).
        match self.lock_entry() {
            None | Some(LockEntry::Absent) => {}
            Some(LockEntry::Present(_)) => {
                return Err(mark_not_started(
                    Refusal::new("worktree-locked", 3, "the worktree was locked again"),
                    step2,
                    harvest,
                ));
            }
            Some(LockEntry::Unreadable(cause)) => {
                return Err(mark_not_started(lock_unreadable(&cause), step2, harvest));
            }
        }
        if let Err(err) = cleanup::guard_removal(&self.home.repo, &landed.receipt) {
            return Err(refusal_before_removal(&err, step2, harvest));
        }
        let Some(proof) = proof.or_else(|| memory::no_worktree_proof(&landed.receipt)) else {
            let missing = MergeError::OperationalFailure {
                context: "checking the agent-memory carry's proof against the removal".to_string(),
                source: Box::new(io::Error::other(
                    "the receipt names a worktree and step (4) made no proof for it; nothing was removed",
                )),
            };
            return Err(refusal_before_removal(&missing, step2, harvest));
        };
        Self::classify_execute(
            cleanup::execute_staged(&self.home.repo, &landed.receipt, proof),
            step2,
            harvest,
        )
    }

    /// Maps what `cleanup::execute_staged` returned onto step (6)'s outcome.
    /// Its second guard pass (a lock or `.git` that changed between the guard
    /// in [`Self::execute`] and the first removal) removed nothing, so it is
    /// the same refusal as the first pass. A failure past step (1) passes
    /// through under `merge-core`'s own id: `worktree-remove-failed` for a
    /// removal (the directory goes before the registration), or
    /// `branch-delete-failed` for the ref delete after both.
    fn classify_execute(
        result: Result<cleanup::DeleteOutcome, cleanup::ExecuteError>,
        step2: &Option<String>,
        harvest: &Harvest,
    ) -> Res<()> {
        match result {
            Ok(_) => Ok(()),
            Err(cleanup::ExecuteError::NothingModified(err)) => {
                Err(refusal_before_removal(&err, step2, harvest))
            }
            // `merge-core` names which limb failed: `worktree-remove-failed` for
            // a removal, `branch-delete-failed` for the ref delete after both.
            Err(cleanup::ExecuteError::Started(err)) => Err(Refusal::from_merge(&err)),
        }
    }

    /// Step (7): the registration and the directory are both gone, read back.
    pub(crate) fn verify_gone(&self) -> Res<()> {
        // Something has moved by now, so a path that cannot be statted is
        // exit 4, and never "gone".
        let dir = exists_strict(&self.target, 4)?;
        let reg = exists_strict(&self.home.registration(self.registration_name()), 4)?;
        if dir || reg {
            return Err(Refusal::new(
                "worktree-survived",
                4,
                format!(
                    "directory {} registration {}",
                    if dir { "still stands" } else { "is gone" },
                    if reg { "is intact" } else { "is gone" }
                ),
            ));
        }
        Ok(())
    }

    /// Step (8): the entry goes last, under the list lock.
    pub(crate) fn drop_entry(&self) -> Res<()> {
        self.home.remove_entry(self.name, 4, false)
    }

    /// The failure handler's function for an exit 4 from step (6) or (7),
    /// given the refusal. A refusal marked `removal_not_started` (step (6)'s
    /// guards, S-HOME-9) started no removal, so it prints the lock line where
    /// one prints, then one `written:` line per path step (4) wrote, and none
    /// of R44's lines. Any other refusal gets [`Self::failure_lines`], step
    /// (7)'s read-back included: it follows a removal, and `tip:` and
    /// `recover:` are then the only way back to a deleted branch.
    pub(crate) fn failure_handler(
        &self,
        refusal: &Refusal,
        step2: &Option<String>,
        landed: &Landed,
        harvest: &Harvest,
    ) -> Vec<String> {
        if !refusal.removal_not_started {
            return self.failure_lines(step2, landed);
        }
        let mut lines = self.lock_lines(step2);
        lines.extend(harvest.written.iter().map(|path| written_line(path)));
        lines
    }

    /// The failure handler after an exit 4 from step (6) or (7): the lock's
    /// state (restored when puck unlocked it and the tree survived), then
    /// R44's state lines and the one recovery command that fits them.
    pub(crate) fn failure_lines(&self, step2: &Option<String>, landed: &Landed) -> Vec<String> {
        let repo_arg = shell_quote_path(&self.home.root);
        let wt_arg = shell_quote_path(&self.target);
        let mut lines = self.lock_lines(step2);
        let reg_path = self.home.registration(self.registration_name());
        // Three states: only NotFound is "removed". Any other error is
        // "unknown", printed as such, and no recovery command is offered.
        let state = |path: &Path| match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(err) => Err(err.to_string()),
        };
        let reg_state = state(&reg_path);
        let reg_exists = reg_state.as_ref().map_or(true, |exists| *exists);

        let dir_state = state(&self.target);
        let current = self.home.branch_tip(self.name);
        let dir_exists = dir_state.as_ref().map_or(true, |exists| *exists);
        lines.push(match &dir_state {
            Err(why) => format!("directory: {} unknown: {why}", self.target.display()),
            Ok(true) => format!("directory: {} not completed", self.target.display()),
            Ok(false) => format!("directory: {} removed", self.target.display()),
        });
        lines.push(match &reg_state {
            Err(why) => format!("registration: {} unknown: {why}", reg_path.display()),
            Ok(true) => format!("registration: {} intact", reg_path.display()),
            Ok(false) => format!("registration: {} removed", reg_path.display()),
        });
        let unreadable = dir_state.is_err() || reg_state.is_err();
        lines.push(format!("tip: {}", landed.tip));
        let current = match current {
            Ok(current) => current,
            Err(why) => {
                // Fail closed: a branch that cannot be read is neither gone
                // nor present, so no command is offered.
                lines.push(format!("current: unknown: {}", why.first_line));
                lines.push("recover: none (the branch could not be read)".to_string());
                return lines;
            }
        };
        lines.push(format!(
            "current: {}",
            current.map_or_else(|| "gone".to_string(), |oid| oid.to_string())
        ));
        if unreadable {
            lines.push("recover: none (a path could not be read)".to_string());
            return lines;
        }
        let branch = shell_quote(&self.branch);
        let recover = match (dir_exists, reg_exists, current) {
            (true, true, _) => format!("git -C {repo_arg} worktree remove --force {wt_arg}"),
            (false, true, _) => format!("git -C {repo_arg} worktree prune"),
            (false, false, Some(_)) => format!("git -C {repo_arg} worktree add {wt_arg} {branch}"),
            // The directory stands with no registration: R44 says the tool
            // does not print this combination, and the removal order (the
            // directory first) no longer produces it. The state is read from
            // disk, so a registration that vanished some other way still gets
            // the true account: the directory is reported as not completed,
            // never as removed; the recovery is the branch's, and the
            // directory is the operator's to remove.
            (true | false, false, None) => {
                format!("git -C {repo_arg} branch {branch} {}", landed.tip)
            }
            (true, false, Some(_)) => {
                format!("none (remove {wt_arg} by hand; the branch {branch} survives)")
            }
        };
        lines.push(format!("recover: {recover}"));
        lines
    }

    /// The failure handler's lock line (`lock: restored`, `present`, `gone
    /// with registration`, `restore-failed`, `unknown`) and the `recover:`
    /// line the last two carry (`relock_command`, or `unknown_recovery`'s
    /// `rm -r … &&` / `inspect` forms). Re-locks the tree with the step-(2)
    /// bytes when puck unlocked it and nobody else has locked it.
    fn lock_lines(&self, step2: &Option<String>) -> Vec<String> {
        let mut lines = Vec::new();
        if self.registered.is_none() {
            return lines;
        }
        let reg_path = self.home.registration(self.registration_name());
        // Only NotFound is "gone"; any other answer treats the registration as
        // present, so the lock is read (and a failure to read is `unknown`).
        let reg_exists = fs::symlink_metadata(&reg_path)
            .map_or_else(|err| err.kind() != io::ErrorKind::NotFound, |_| true);
        if !reg_exists {
            lines.push("lock: gone with registration".to_string());
            return lines;
        }
        match read_lock_entry(&reg_path) {
            LockEntry::Unreadable(cause) => {
                // Nothing is written over an entry the re-read could not read.
                lines.push(format!("lock: unknown: {cause}"));
                lines.push(self.unknown_recovery(&reg_path.join("locked"), &cause, step2));
            }
            LockEntry::Present(_) => lines.push("lock: present".to_string()),
            LockEntry::Absent => {
                if let Some(reason) = step2 {
                    let restored = self
                        .home
                        .repo
                        .find_worktree(self.registration_name())
                        .and_then(|wt| wt.lock(Some(reason)));
                    match restored {
                        Ok(()) => lines.push("lock: restored".to_string()),
                        Err(err) => {
                            lines.push(format!("lock: restore-failed: {err}"));
                            let (Ok(command) | Err(command)) = self.relock_command(reason);
                            lines.push(format!("recover: {command}"));
                        }
                    }
                }
            }
        }
        lines
    }

    /// The command that locks the worktree again with step (2)'s bytes, or the
    /// `none (…)` that stands in its place. `git worktree lock --reason R`
    /// writes `R` and one newline, so it restores exactly the bytes that end
    /// in one; bytes that do not cannot be restored by git, and the command is
    /// not printed.
    fn relock_command(&self, reason: &str) -> Result<String, String> {
        match reason.strip_suffix('\n') {
            Some(printed) => Ok(format!(
                "git -C {} worktree lock --reason {} {}",
                shell_quote_path(&self.home.root),
                single_quoted(printed),
                shell_quote_path(&self.target)
            )),
            None => Err(format!(
                "none (a lock reason cannot be printed: {})",
                memory::escape_path(reason.as_bytes())
            )),
        }
    }

    /// The `recover:` line after `lock: unknown`. `rm -r <lock>` goes first
    /// only where git itself cannot read the entry (`lock_git_cannot_read`),
    /// since git's own CLI hangs or fails on it; where git reads it as a lock,
    /// `rm -r` would delete a lock git honours, and the line says to inspect.
    fn unknown_recovery(
        &self,
        lock: &Path,
        cause: &LockUnreadable,
        step2: &Option<String>,
    ) -> String {
        let lock_arg = shell_quote_path(lock);
        if !lock_git_cannot_read(cause) {
            return format!("recover: none ({cause}; inspect {lock_arg})");
        }
        match step2 {
            None => format!("recover: rm -r {lock_arg}"),
            Some(reason) => match self.relock_command(reason) {
                Ok(relock) => format!("recover: rm -r {lock_arg} && {relock}"),
                Err(none) => format!("recover: {none}"),
            },
        }
    }

    /// R9 start to finish.
    fn run(&self) -> Res<i32> {
        self.probe_liveness()?;
        let step2 = self.read_lock()?;
        let landed = self.predicate()?;
        let (harvest, proof) = self.harvest()?;
        self.unlock(&step2, &harvest)?;
        if let Err(mut refusal) = self
            .execute(&landed, &step2, &harvest, proof)
            .and_then(|()| self.verify_gone())
        {
            refusal.stdout.extend(harvest.lines());
            // Exit 3 is a step (6) refusal raised before any removal, with
            // nothing modified (a guard, or the lock re-read): no lock to
            // restore, no removal to describe.
            if refusal.exit == 4 {
                let lines = self.failure_handler(&refusal, &step2, &landed, &harvest);
                refusal.tail.extend(lines);
            }
            return Err(refusal);
        }
        let mut summary = vec![
            format!(
                "removed: {}",
                if self.registered.is_some() {
                    self.target.display().to_string()
                } else {
                    "none".to_string()
                }
            ),
            format!("branch: {} {}", self.branch, landed.tip),
        ];
        summary.extend(harvest.lines());
        match self.drop_entry() {
            Ok(()) => {
                for line in summary {
                    println!("{line}");
                }
                Ok(0)
            }
            Err(mut refusal) => {
                refusal.stdout = summary;
                refusal
                    .tail
                    .push(format!("recover: {} home delete {}", bin(), self.name));
                Err(refusal)
            }
        }
    }
}

/// R9 steps (2), (5) and (6): the lock cannot be read (or, at step (2), its
/// bytes cannot be decoded), exit 3, `merge-core`'s id for the state.
fn lock_unreadable(why: &dyn Display) -> Refusal {
    Refusal::new(
        "worktree-lock-unreadable",
        3,
        format!("the worktree lock cannot be read: {why}"),
    )
}

/// A guard's refusal at step (6), raised before any removal began: exit 3
/// when step (2) found no lock and step (4) wrote nothing (nothing was
/// modified), exit 4 keeping the guard's own id when step (5) unlocked the
/// tree or step (4) wrote (S-HOME-9(b)). Marked `removal_not_started`, so the
/// failure handler prints no R44 state for a removal that never ran.
fn refusal_before_removal(err: &MergeError, step2: &Option<String>, harvest: &Harvest) -> Refusal {
    mark_not_started(Refusal::from_merge(err), step2, harvest)
}

/// Marks `refusal` as raised before any removal began, and sets its exit by
/// the S-HOME-9(b) rule: raised to 4 when step (5) unlocked the tree or step
/// (4) wrote, otherwise left as the caller built it (3, nothing modified).
fn mark_not_started(mut refusal: Refusal, step2: &Option<String>, harvest: &Harvest) -> Refusal {
    refusal.removal_not_started = true;
    if step2.is_some() || !harvest.written.is_empty() {
        refusal.exit = 4;
    }
    refusal
}

/// Whether `path` exists, by `lstat`. Only NotFound is absence; any other
/// error (EACCES on a parent, say) is a refusal with `exit`, never "absent" —
/// reading it as absent would skip the probes that exist to protect the tree.
fn exists_strict(path: &Path, exit: i32) -> Res<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(Refusal::new(
            "operational-failure",
            exit,
            format!("{}: {err}", path.display()),
        )),
    }
}

fn canonical_or(path: &Path) -> PathBuf {
    path.canonicalize()
        .unwrap_or_else(|_source| path.to_path_buf())
}

/// `'…'` with embedded single quotes escaped, always — a lock reason holds
/// spaces and parentheses, and the printed command must paste back whole.
fn single_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use tempfile::TempDir;

    use super::*;

    /// The launch arg is built from `SESSION_AGENT_STEM`: a literal in its
    /// place, or a second spelling of the plugin name, would differ here.
    #[test]
    fn r18_agent_arg_is_the_plugin_and_the_session_agent_stem() {
        let main = launch_args(MAIN);
        let expect = format!("{PLUGIN}:{SESSION_AGENT_STEM}");
        assert_eq!(main, ["--agent", expect.as_str()]);
        let home = launch_args("feat-x");
        assert_eq!(home, ["--agent", expect.as_str(), "--worktree=feat-x"]);
    }

    /// R17: the reserved set is walked from clap's table, `HomeAction`'s
    /// subcommand names and `get_all_aliases()`, not from a list written here,
    /// and `valid_name` refuses every member.
    #[test]
    fn r17_valid_name_refuses_every_clap_subcommand_name_and_alias() {
        let table = <HomeAction as Subcommand>::augment_subcommands(ClapCommand::new("x"));
        let mut walked: Vec<String> = Vec::new();
        for sub in table.get_subcommands() {
            walked.push(sub.get_name().to_string());
            walked.extend(sub.get_all_aliases().map(str::to_string));
        }
        assert!(walked.len() >= 4, "walked {walked:?}");
        assert!(!walked.iter().any(|name| name == "launch"), "{walked:?}");
        for name in walked.iter().map(String::as_str).chain([MAIN]) {
            assert!(!valid_name(name), "{name} accepted");
            assert!(
                name_cause(name).starts_with(&format!("`{name}` is reserved (")),
                "{}",
                name_cause(name)
            );
        }
        assert!(valid_name("repo-a2"));
        assert!(!name_cause("Feat-x").contains("is reserved"));
    }

    /// Runs step (4) on `run` and returns only its proof (R35), made by the
    /// production carry. For a run that never went through [`through_unlock`]
    /// (another home's tree, as in the proof-binding test); a run that did
    /// takes the proof `through_unlock` returned, so a fixture change made
    /// after step (4) cannot change what the proof was made from. `None` for a
    /// home with no tree on disk.
    fn proof_for(run: &DeleteRun<'_>) -> Option<MemoryCarried> {
        run.harvest()
            .unwrap_or_else(|r| panic!("(4) {}", r.first_line))
            .1
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn dead_pid() -> u32 {
        let mut child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        pid
    }

    /// A primary on `main` with a landed, clean home `h` whose worktree is
    /// locked naming a dead PID.
    struct Fx {
        _tmp: TempDir,
        root: PathBuf,
        reason: String,
    }

    impl Fx {
        fn new() -> Self {
            let tmp = TempDir::new().unwrap();
            let root = tmp.path().canonicalize().unwrap().join("repo");
            fs::create_dir_all(&root).unwrap();
            git(&root, &["init", "-q", "-b", "main"]);
            fs::write(
                root.join(".gitignore"),
                ".claude/worktrees/\n.claude/agent-memory/\n",
            )
            .unwrap();
            git(&root, &["add", "."]);
            git(&root, &["commit", "-q", "-m", "init #1"]);
            git(
                &root,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "-b",
                    "worktree-h",
                    ".claude/worktrees/h",
                ],
            );
            let reason = format!("claude session h (pid {} start x)", dead_pid());
            git(
                &root,
                &[
                    "worktree",
                    "lock",
                    "--reason",
                    &reason,
                    ".claude/worktrees/h",
                ],
            );
            Self {
                _tmp: tmp,
                root,
                reason,
            }
        }
        fn wt(&self) -> PathBuf {
            self.root.join(".claude/worktrees/h")
        }
        fn reg(&self) -> PathBuf {
            self.root.join(".git/worktrees/h")
        }
    }

    struct Dead;

    impl Liveness for Dead {
        fn pid_alive(&self, _pid: i32) -> bool {
            false
        }
        fn cwd_holders(&self, _root: &Path) -> Result<Vec<u32>, String> {
            Ok(Vec::new())
        }
    }

    /// Answers dead on the first PID question and alive on every later one.
    struct DeadThenAlive(Cell<u32>);

    impl Liveness for DeadThenAlive {
        fn pid_alive(&self, _pid: i32) -> bool {
            let n = self.0.get();
            self.0.set(n + 1);
            n >= 1
        }
        fn cwd_holders(&self, _root: &Path) -> Result<Vec<u32>, String> {
            Ok(Vec::new())
        }
    }

    /// Runs steps (1) to (5) on the fixture's home `h`, returning step (2)'s
    /// lock reason, step (3)'s receipt and the proof step (4) made.
    fn through_unlock<'a>(
        home: &'a Home,
        live: &'a dyn Liveness,
    ) -> (DeleteRun<'a>, Option<String>, Landed, Option<MemoryCarried>) {
        let run = DeleteRun::resolve(home, "h", live)
            .unwrap_or_else(|r| panic!("resolve: {}", r.first_line))
            .expect("the worktree exists");
        run.probe_liveness()
            .unwrap_or_else(|r| panic!("(1) {}", r.first_line));
        let step2 = run
            .read_lock()
            .unwrap_or_else(|r| panic!("(2) {}", r.first_line));
        let landed = run
            .predicate()
            .unwrap_or_else(|r| panic!("(3) {}", r.first_line));
        let (harvest, proof) = run
            .harvest()
            .unwrap_or_else(|r| panic!("(4) {}", r.first_line));
        run.unlock(&step2, &harvest)
            .unwrap_or_else(|r| panic!("(5) {}", r.first_line));
        (run, step2, landed, proof)
    }

    #[test]
    fn r1_grammar_accepts_a_list_and_an_empty_file() {
        let p = Path::new("/x/.home-worktrees.toml");
        assert_eq!(
            parse_list(p, "homes = [\"a\", \"b\"]\n").unwrap(),
            vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(parse_list(p, "homes = []\n").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn r1_grammar_rejects_every_malformed_shape_with_the_path_and_a_line() {
        let p = Path::new("/x/.home-worktrees.toml");
        for body in [
            "home = [\"a\"]\n",
            "homes = [1]\n",
            "homes = [\"a\", \"a\"]\n",
            "homes = [\"A b\"]\n",
            "homes = [\"main\"]\n",
            "homes = \"a\"\n",
            "homes = [\"a\"\n",
            "homes = [\"a\"]\nextra = 1\n",
        ] {
            let r = parse_list(p, body).expect_err(body);
            assert_eq!(r.exit, 2, "{body}");
            assert!(
                r.first_line
                    .starts_with("home-file-invalid: /x/.home-worktrees.toml:"),
                "{body}: {}",
                r.first_line
            );
        }
    }

    #[test]
    fn r9_lock_pid_is_parsed_only_from_the_harness_grammar() {
        assert_eq!(
            parse_lock_pid("claude session repo-a (pid 54050 start Thu Oct 16)"),
            Some(54050)
        );
        for bad in [
            "manual",
            "",
            "(pid  start x)",
            "(pid 0 start x)",
            "(pid -5 start x)",
            "(pid 99999999999 start x)",
            "(pid 12start x)",
        ] {
            assert_eq!(parse_lock_pid(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn r4_terminal_failure_and_cancel_have_their_ids_and_exit_codes() {
        let io = std::io::Error::from_raw_os_error(libc::EIO);
        let r = terminal_failed(&io);
        assert_eq!(r.exit, 3);
        assert_eq!(r.first_line, format!("terminal-failed: {io}"));
        let c = picker_cancelled();
        assert_eq!(c.exit, 2);
        assert!(
            c.first_line.starts_with("picker-cancelled:"),
            "{}",
            c.first_line
        );
    }

    #[test]
    fn r9_relock_between_5_and_6_fails_the_remove_and_reports_lock_present() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        git(
            &fx.root,
            &[
                "worktree",
                "lock",
                "--reason",
                "other",
                ".claude/worktrees/h",
            ],
        );
        let harvest = Harvest::default();
        let err = run
            .execute(&landed, &step2, &harvest, proof)
            .expect_err("a re-locked tree must not be removed");
        // Step (5) unlocked it, so S-HOME-9(b) keeps exit 4; the refusal is
        // raised before any removal, so the handler prints no R44 lines.
        assert_eq!(err.exit, 4);
        assert!(err.removal_not_started);
        assert!(
            err.first_line.starts_with("worktree-locked: "),
            "{}",
            err.first_line
        );
        assert!(
            err.first_line.contains("locked again"),
            "{}",
            err.first_line
        );
        let lines = run.failure_handler(&err, &step2, &landed, &harvest);
        assert!(lines.iter().any(|l| l == "lock: present"), "{lines:?}");
        assert!(
            !lines.iter().any(|l| l.starts_with("directory: ")),
            "{lines:?}"
        );
        assert_eq!(
            fs::read_to_string(fx.reg().join("locked"))
                .unwrap()
                .trim_end(),
            "other"
        );
    }

    /// #4311 round 3 L2: the lock re-read refusals fire before any removal,
    /// so on a never-locked tree with nothing written they are exit 3
    /// (puck-merge R6: nothing modified), marked not-started.
    #[test]
    fn r9_a_relock_on_a_never_locked_tree_is_exit_3_not_started() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        assert_eq!(step2, None, "the fixture is unlocked");
        git(
            &fx.root,
            &[
                "worktree",
                "lock",
                "--reason",
                "other",
                ".claude/worktrees/h",
            ],
        );

        let err = run
            .execute(&landed, &step2, &Harvest::default(), proof)
            .expect_err("a re-locked tree must not be removed");

        assert_eq!(err.exit, 3, "{}", err.first_line);
        assert!(err.removal_not_started);
        assert!(fx.wt().exists() && fx.reg().exists());
        assert!(
            err.first_line.starts_with("worktree-locked: "),
            "{}",
            err.first_line
        );
        assert!(
            err.first_line.contains("locked again"),
            "{}",
            err.first_line
        );
    }

    #[test]
    fn r9_an_unreadable_lock_on_a_never_locked_tree_is_exit_3_not_started() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        assert_eq!(step2, None, "the fixture is unlocked");
        fs::create_dir(fx.reg().join("locked")).unwrap();

        let err = run
            .execute(&landed, &step2, &Harvest::default(), proof)
            .expect_err("an unreadable lock must refuse");

        assert_eq!(err.exit, 3, "{}", err.first_line);
        assert!(err.removal_not_started);
        assert!(fx.wt().exists() && fx.reg().exists());
        assert!(
            err.first_line.starts_with("worktree-lock-unreadable: "),
            "{}",
            err.first_line
        );
        assert!(
            err.first_line.contains("lock cannot be read"),
            "{}",
            err.first_line
        );
    }

    #[test]
    fn r9_removal_failure_after_unlock_restores_the_lock_with_the_step_2_bytes() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o300)).unwrap();
        let result = run.execute(&landed, &step2, &Harvest::default(), proof);
        let lines = run.failure_lines(&step2, &landed);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o755)).unwrap();
        let err = result.expect_err("the removal must fail under 0300");
        assert!(
            err.first_line.starts_with("worktree-remove-failed:"),
            "{}",
            err.first_line
        );
        assert!(lines.iter().any(|l| l == "lock: restored"), "{lines:?}");
        assert_eq!(
            fs::read_to_string(fx.reg().join("locked"))
                .unwrap()
                .trim_end(),
            fx.reason
        );
    }

    #[test]
    fn r9_a_failed_relock_prints_restore_failed_and_the_recover_line() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o500)).unwrap();
        let result = run.execute(&landed, &step2, &Harvest::default(), proof);
        let lines = run.failure_lines(&step2, &landed);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err(), "the removal must fail under 0500");
        let restore = lines
            .iter()
            .position(|l| l.starts_with("lock: restore-failed: "))
            .unwrap_or_else(|| panic!("{lines:?}"));
        let want = format!(
            "recover: git -C {} worktree lock --reason '{}' {}",
            fx.root.display(),
            fx.reason,
            fx.wt().display()
        );
        assert_eq!(lines.get(restore + 1), Some(&want), "{lines:?}");
    }

    #[test]
    fn r9_an_unreadable_lock_prints_unknown_and_the_recover_line() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        fs::create_dir(fx.reg().join("locked")).unwrap();
        let harvest = Harvest::default();
        let err = run
            .execute(&landed, &step2, &harvest, proof)
            .expect_err("the removal must refuse an unreadable lock");
        // The refusal is raised before any removal: exit 4 (step 5 unlocked
        // it), not started, so the handler prints no R44 directory line.
        assert_eq!(err.exit, 4, "{}", err.first_line);
        assert!(err.removal_not_started);
        let lines = run.failure_handler(&err, &step2, &landed, &harvest);
        assert!(
            !lines.iter().any(|l| l.starts_with("directory: ")),
            "{lines:?}"
        );
        let unknown = lines
            .iter()
            .position(|l| l.starts_with("lock: unknown: "))
            .unwrap_or_else(|| panic!("{lines:?}"));
        let want = format!(
            "recover: rm -r {} && git -C {} worktree lock --reason '{}' {}",
            shell_quote_path(&fx.reg().join("locked")),
            fx.root.display(),
            fx.reason,
            fx.wt().display()
        );
        assert_eq!(lines.get(unknown + 1), Some(&want), "{lines:?}");
    }

    #[test]
    fn r9_a_lock_reason_changed_between_2_and_5_is_lock_changed_and_still_locked() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        run.probe_liveness().unwrap();
        let step2 = run.read_lock().unwrap();
        let landed = run.predicate().unwrap();
        let (harvest, _proof) = run.harvest().unwrap();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        git(
            &fx.root,
            &[
                "worktree",
                "lock",
                "--reason",
                "changed",
                ".claude/worktrees/h",
            ],
        );
        let err = run
            .unlock(&step2, &harvest)
            .expect_err("a changed reason must refuse");
        assert_eq!(err.exit, 1);
        assert!(
            err.first_line.starts_with("lock-changed:"),
            "{}",
            err.first_line
        );
        assert!(
            err.stdout.iter().any(|l| l.starts_with("memory: ")),
            "{:?}",
            err.stdout
        );
        assert!(fx.reg().join("locked").exists());
        drop(landed);
    }

    /// Structural guard: after step (3) the receipt merge-core will destroy
    /// from must name exactly the worktree the guards ran on. Here a second
    /// worktree appears on the branch after `resolve`. Independent of the
    /// order `readdir` lists registrations in (APFS is not alphabetical): the
    /// target's own directory is deleted after `resolve`, so merge-core,
    /// which skips a worktree whose directory is gone, can only find the
    /// second one.
    #[test]
    fn r8_a_receipt_naming_another_worktree_is_refused_after_step_3() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        fs::remove_dir_all(fx.wt()).unwrap();
        let other = fx.root.parent().unwrap().join("a");
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-f",
                other.to_str().unwrap(),
                "worktree-h",
            ],
        );
        let err = run
            .predicate()
            .err()
            .expect("the receipt names a worktree the guards never probed");
        assert_eq!(err.exit, 1);
        assert!(
            err.first_line.starts_with("worktree-head-mismatch:"),
            "{}",
            err.first_line
        );
        assert!(other.exists());
    }

    /// Runs `f` with `dir` at mode 000, restoring it afterwards.
    fn unreadable<T>(dir: &Path, f: impl FnOnce() -> T) -> T {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).unwrap();
        let out = f();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
        out
    }

    /// Fail-closed: an lstat that fails for any reason but NotFound is not
    /// "absent". A mode-000 `.claude/worktrees` makes the target unstat-able.
    #[test]
    fn r8_an_unstatable_target_is_exit_3_in_resolve_not_an_absent_tree() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let result = unreadable(&fx.root.join(".claude/worktrees"), || {
            DeleteRun::resolve(&home, "h", &Dead).map(|_| ())
        });
        let err = result.expect_err("EACCES is not absence");
        assert_eq!(err.exit, 3, "{}", err.first_line);
        assert!(
            err.first_line.starts_with("operational-failure:"),
            "{}",
            err.first_line
        );
    }

    #[test]
    fn r8_another_worktree_whose_path_cannot_be_statted_counts_as_a_holder() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let parent = fx.root.parent().unwrap().join("locked");
        fs::create_dir_all(&parent).unwrap();
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "other",
                parent.join("z").to_str().unwrap(),
            ],
        );
        let result = unreadable(&parent, || {
            DeleteRun::resolve(&home, "h", &Dead).map(|_| ())
        });
        let err = result.expect_err("an unstat-able worktree must be treated as a holder");
        assert_eq!(err.exit, 1, "{}", err.first_line);
        assert!(
            err.first_line.contains("cannot be read; it may hold"),
            "{}",
            err.first_line
        );
        assert!(
            err.first_line.starts_with("worktree-head-mismatch:"),
            "{}",
            err.first_line
        );
    }

    /// #4057 (Warden, Medium 3): libgit2's `worktrees()` silently drops a
    /// registration it cannot validate (mode 600 here), so a worktree that may
    /// hold the branch was invisible to `branch_held_elsewhere`. It must refuse.
    #[test]
    fn r8_a_registration_libgit2_does_not_list_is_refused_not_ignored() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let parent = fx.root.parent().unwrap().join("elsewhere");
        fs::create_dir_all(&parent).unwrap();
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "other",
                parent.join("z").to_str().unwrap(),
            ],
        );
        let reg = fx.root.join(".git/worktrees/z");
        fs::set_permissions(&reg, fs::Permissions::from_mode(0o600)).unwrap();

        let result = DeleteRun::resolve(&home, "h", &Dead).map(|_| ());

        fs::set_permissions(&reg, fs::Permissions::from_mode(0o755)).unwrap();
        let err = result.expect_err("an unlisted registration must refuse");
        assert_eq!(err.exit, 3, "{}", err.first_line);
        assert!(
            err.first_line
                .starts_with("worktree-registration-unlisted:"),
            "{}",
            err.first_line
        );
        assert!(fx.wt().exists(), "nothing was touched");
    }

    #[test]
    fn r9_an_unstatable_tree_is_an_error_in_the_liveness_probe_not_no_tree() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        let result = unreadable(&fx.root.join(".claude/worktrees"), || run.probe_liveness());
        let err = result.expect_err("a tree that cannot be statted cannot be called absent");
        assert_eq!(err.exit, 3, "{}", err.first_line);
    }

    #[test]
    fn r9_verify_gone_does_not_pass_on_a_target_it_cannot_stat() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        run.execute(&landed, &step2, &Harvest::default(), proof)
            .unwrap();
        let result = unreadable(&fx.root.join(".claude/worktrees"), || run.verify_gone());
        let err = result.expect_err("EACCES must not read as removed");
        assert_eq!(err.exit, 4, "{}", err.first_line);
    }

    #[test]
    fn r9_failure_lines_never_print_removed_for_a_directory_they_cannot_stat() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        run.execute(&landed, &step2, &Harvest::default(), proof)
            .unwrap();
        let lines = unreadable(&fx.root.join(".claude/worktrees"), || {
            run.failure_lines(&step2, &landed)
        });
        let dir = lines
            .iter()
            .find(|l| l.starts_with("directory: "))
            .unwrap_or_else(|| panic!("{lines:?}"));
        assert!(dir.contains("unknown"), "{dir}");
        assert!(!dir.ends_with("removed"), "{dir}");
    }

    /// An unlock that fails has run nothing destructive: exit 3 with its own
    /// id, never exit 4.
    #[test]
    fn r9_an_unlock_that_cannot_write_is_exit_3_with_a_named_id() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        run.probe_liveness().unwrap();
        let step2 = run.read_lock().unwrap();
        let _landed = run.predicate().unwrap();
        let (harvest, _proof) = run.harvest().unwrap();
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o500)).unwrap();
        let result = run.unlock(&step2, &harvest);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o755)).unwrap();
        let err = result.expect_err("an unlock that cannot remove the lock must fail");
        assert_eq!(err.exit, 3, "{}", err.first_line);
        assert!(
            err.first_line.starts_with("worktree-unlock-failed:"),
            "{}",
            err.first_line
        );
        assert!(err.stdout.iter().any(|l| l.starts_with("memory: ")));
        assert!(fx.reg().join("locked").exists(), "the lock is still there");
    }

    #[test]
    fn r9_a_pid_that_comes_alive_between_2_and_5_refuses_at_5() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let live = DeadThenAlive(Cell::new(0));
        let run = DeleteRun::resolve(&home, "h", &live).unwrap().unwrap();
        run.probe_liveness().unwrap();
        let step2 = run.read_lock().unwrap();
        let _landed = run.predicate().unwrap();
        let (harvest, _proof) = run.harvest().unwrap();
        let err = run
            .unlock(&step2, &harvest)
            .expect_err("a live PID must refuse");
        assert_eq!(err.exit, 1);
        assert!(
            err.first_line.starts_with("worktree-in-use:"),
            "{}",
            err.first_line
        );
        assert!(fx.reg().join("locked").exists(), "still locked");
    }

    /// S-HOME-9 (a), #4311: a tree never locked, nothing harvested, `<wt>/.git`
    /// deleted between (5) and (6). Step (6) refuses with exit 3
    /// `operational-failure` before any removal: nothing was modified, so
    /// there is nothing for the failure handler to describe or restore.
    #[test]
    fn r9_a_missing_dot_git_on_a_never_locked_tree_is_exit_3_and_modifies_nothing() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        assert_eq!(step2, None, "the fixture is unlocked");
        let tip = git(&fx.root, &["rev-parse", "refs/heads/worktree-h"]);
        fs::remove_file(fx.wt().join(".git")).unwrap();

        let refusal = run
            .execute(&landed, &step2, &Harvest::default(), proof)
            .expect_err("a tree with no .git must not be removed");

        assert_eq!(refusal.exit, 3, "{}", refusal.first_line);
        assert!(
            refusal.first_line.starts_with("operational-failure: "),
            "{}",
            refusal.first_line
        );
        assert!(fx.wt().exists() && fx.reg().exists());
        assert!(!fx.reg().join("locked").exists());
        assert_eq!(git(&fx.root, &["rev-parse", "refs/heads/worktree-h"]), tip);
    }

    /// S-HOME-9 (b), #4311, R9 criterion 1: the same refusal after step (5)
    /// unlocked the tree is exit 4 keeping its id, and the failure handler
    /// restores the lock with the step-(2) bytes and prints none of R44's
    /// lines, because no removal started.
    #[test]
    fn r9_a_missing_dot_git_after_an_unlock_is_exit_4_and_the_handler_restores_the_lock() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        assert_eq!(
            step2.as_deref().map(str::trim_end),
            Some(fx.reason.as_str())
        );
        assert!(!fx.reg().join("locked").exists(), "step (5) unlocked it");
        let tip = git(&fx.root, &["rev-parse", "refs/heads/worktree-h"]);
        fs::remove_file(fx.wt().join(".git")).unwrap();
        let harvest = Harvest::default();

        let refusal = run
            .execute(&landed, &step2, &harvest, proof)
            .expect_err("a tree with no .git must not be removed");
        let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);

        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert_eq!(refusal.id(), "operational-failure");
        assert_eq!(lines, vec!["lock: restored".to_string()]);
        assert_eq!(
            fs::read_to_string(fx.reg().join("locked"))
                .unwrap()
                .trim_end(),
            fx.reason
        );
        assert!(fx.wt().exists() && fx.reg().exists());
        assert_eq!(git(&fx.root, &["rev-parse", "refs/heads/worktree-h"]), tip);
    }

    /// S-HOME-9 (b), the harvest half at the step function: a harvest that
    /// wrote makes the same refusal exit 4 even on a never-locked tree, and
    /// the handler prints the `written:` lines and nothing else.
    #[test]
    fn r9_a_missing_dot_git_after_a_harvest_that_wrote_is_exit_4_with_written_lines() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        fs::remove_file(fx.wt().join(".git")).unwrap();
        let note = fx.root.join(".claude/agent-memory/x/note.md");
        let harvest = Harvest {
            written: vec![note.clone()],
            ..Harvest::default()
        };

        let refusal = run
            .execute(&landed, &step2, &harvest, proof)
            .expect_err("a tree with no .git must not be removed");
        let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);

        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert_eq!(refusal.id(), "operational-failure");
        assert_eq!(lines, vec![format!("written: {}", note.display())]);
        assert!(fx.wt().exists() && fx.reg().exists());
    }

    /// #4311 round 3 (Warden HIGH): step (7)'s read-back emits the same
    /// exit-4 `operational-failure` pair as step (6)'s identity refusal, but
    /// after a REAL removal. It must reach R44's lines: on a patch-equivalence
    /// landing `tip:` and `recover:` are the only way back to the deleted
    /// branch.
    #[test]
    fn r9_a_step_7_read_back_failure_prints_r44s_lines_through_the_handler() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        let harvest = Harvest::default();
        run.execute(&landed, &step2, &harvest, proof).unwrap();

        let (refusal, lines) = unreadable(&fx.root.join(".claude/worktrees"), || {
            let refusal = run
                .verify_gone()
                .expect_err("EACCES must not read as removed");
            let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);
            (refusal, lines)
        });

        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert_eq!(refusal.id(), "operational-failure");
        assert!(!refusal.removal_not_started);
        let has = |prefix: &str| lines.iter().any(|l| l.starts_with(prefix));
        assert!(has("directory: "), "{lines:?}");
        assert!(has("registration: "), "{lines:?}");
        assert!(lines.contains(&format!("tip: {}", landed.tip)), "{lines:?}");
        assert!(lines.contains(&"current: gone".to_string()), "{lines:?}");
        assert!(has("recover: "), "{lines:?}");
    }

    /// #4311 round 3 (Warden HIGH, the reverse leak): a lock-unreadable
    /// refusal raised by the guards before any removal prints the lock line
    /// and none of R44's state lines.
    #[test]
    fn r9_a_raised_lock_unreadable_refusal_prints_no_r44_lines() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        assert!(step2.is_some(), "the fixture was locked, then unlocked");
        fs::create_dir(fx.reg().join("locked")).unwrap();
        let harvest = Harvest::default();

        let result = cleanup::execute_staged(&home.repo, &landed.receipt, proof.unwrap());
        let refusal = DeleteRun::classify_execute(result, &step2, &harvest)
            .expect_err("an unreadable lock must refuse");
        let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);

        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert_eq!(refusal.id(), "worktree-lock-unreadable");
        assert!(refusal.removal_not_started);
        for prefix in ["directory: ", "registration: ", "tip: ", "current: "] {
            assert!(
                !lines.iter().any(|l| l.starts_with(prefix)),
                "{prefix}: {lines:?}"
            );
        }
        assert!(
            lines.iter().any(|l| l.starts_with("lock: unknown: ")),
            "{lines:?}"
        );
        assert!(fx.wt().exists() && fx.reg().exists());
    }

    /// #4311 round 3 (Warden LOW): the race-only second guard pass inside
    /// `cleanup::execute_staged` refused before any removal, so it is the
    /// same refusal as the first pass (R6): exit 3 when nothing was
    /// modified, never `worktree-remove-failed` at exit 4.
    #[test]
    fn r9_the_race_only_second_guard_refusal_on_a_never_locked_tree_is_exit_3() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (_, step2, landed, proof) = through_unlock(&home, &Dead);
        assert_eq!(step2, None, "the fixture is unlocked");
        let proof = proof.unwrap();
        fs::remove_file(fx.wt().join(".git")).unwrap();

        let result = cleanup::execute_staged(&home.repo, &landed.receipt, proof);
        let refusal = DeleteRun::classify_execute(result, &step2, &Harvest::default())
            .expect_err("a tree with no .git must not be removed");

        assert_eq!(refusal.exit, 3, "{}", refusal.first_line);
        assert!(
            refusal.first_line.starts_with("operational-failure: "),
            "{}",
            refusal.first_line
        );
        assert!(refusal.removal_not_started);
        assert!(fx.wt().exists() && fx.reg().exists());
    }

    /// S-HOME-9(b) raise rule for the same race: after step (5) unlocked the
    /// tree the refusal is exit 4 keeping its id, the handler restores the
    /// lock and prints none of R44's lines.
    #[test]
    fn r9_the_race_only_second_guard_refusal_after_an_unlock_is_exit_4_and_restores_the_lock() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        let proof = proof.unwrap();
        fs::remove_file(fx.wt().join(".git")).unwrap();
        let harvest = Harvest::default();

        let result = cleanup::execute_staged(&home.repo, &landed.receipt, proof);
        let refusal = DeleteRun::classify_execute(result, &step2, &harvest)
            .expect_err("a tree with no .git must not be removed");
        let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);

        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert_eq!(refusal.id(), "operational-failure");
        assert_eq!(lines, vec!["lock: restored".to_string()]);
        assert!(fx.wt().exists() && fx.reg().exists());
    }

    /// puck-home R10 (added rev 5, `#4138`), through `DeleteRun::run()` — the
    /// harvest appends to the primary `x/MEMORY.md`; the carry spec's R31
    /// `after_apply` hook then truncates that file before the check. The delete
    /// exits 4 `memory-harvest-failed` with a `written:` line for the file and
    /// one `carry:` line; the worktree, lock, branch and list entry are
    /// unchanged, because `run` stops at step (4).
    #[test]
    fn r10_a_primary_index_truncated_between_apply_and_check_is_exit_4_naming_the_file() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let list = home.list_path();
        fs::write(&list, "homes = [\"h\"]\n").unwrap();
        let wt_index = fx.wt().join(".claude/agent-memory/x/MEMORY.md");
        let primary_index = fx.root.join(".claude/agent-memory/x/MEMORY.md");
        fs::create_dir_all(wt_index.parent().unwrap()).unwrap();
        fs::create_dir_all(primary_index.parent().unwrap()).unwrap();
        fs::write(&wt_index, "h\nx\n").unwrap();
        fs::write(&primary_index, "h\n").unwrap();

        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        let seen_at_truncation = std::rc::Rc::new(Cell::new(String::new()));
        let hook = {
            let primary_index = primary_index.clone();
            let seen = std::rc::Rc::clone(&seen_at_truncation);
            memory_carry::set_after_apply(move |_primary, _worktree| {
                seen.set(fs::read_to_string(&primary_index).unwrap());
                fs::write(&primary_index, "").unwrap();
            })
        };
        let refusal = run.run().expect_err("the check must refuse");
        drop(hook);

        // The hook ran between apply and check: the append had landed.
        assert_eq!(seen_at_truncation.take(), "h\n\nx\n");
        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert!(
            refusal.first_line.starts_with("memory-harvest-failed:"),
            "{}",
            refusal.first_line
        );
        assert_eq!(
            refusal.tail,
            vec![
                format!("written: {}", primary_index.display()),
                format!(
                    "carry: cp {} {}",
                    shell_quote_path(&wt_index),
                    shell_quote_path(&fx.root.join(".claude/agent-memory/x/MEMORY.carried-h.md"))
                ),
            ]
        );

        // Nothing destructive ran: the worktree, its lock, the branch and the
        // list entry are as they were.
        assert!(fx.wt().exists(), "the worktree was removed");
        assert!(fx.reg().join("locked").exists(), "the lock was lifted");
        assert!(
            git(&fx.root, &["branch", "--list", "worktree-h"]).contains("worktree-h"),
            "the branch was deleted"
        );
        assert_eq!(fs::read_to_string(&list).unwrap(), "homes = [\"h\"]\n");
        assert_eq!(fs::read_to_string(&wt_index).unwrap(), "h\nx\n");
    }

    /// What the test above cannot show, because it calls the carry's steps by
    /// hand: `DeleteRun::run` itself stops at step (4) when the harvest fails
    /// after a write. A destination link met after `x/a.md` was carried is
    /// exit 4 `memory-harvest-failed` naming what was written, and the
    /// worktree, its lock, the branch and the list entry are as they were —
    /// step (6)'s removal never ran. The same sequence through the binary is
    /// `tests/home.rs`'s `r10_a_link_after_a_write_is_exit_4_naming_what_was_written`.
    #[test]
    fn r10_run_stops_at_step_4_when_the_harvest_fails_after_a_write() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let list = home.list_path();
        fs::write(&list, "homes = [\"h\"]\n").unwrap();
        for note in ["x/a.md", "y/b.md"] {
            let path = fx.wt().join(".claude/agent-memory").join(note);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "note\n").unwrap();
        }
        let outside = TempDir::new().unwrap();
        let store = fx.root.join(".claude/agent-memory");
        fs::create_dir_all(&store).unwrap();
        std::os::unix::fs::symlink(outside.path(), store.join("y")).unwrap();

        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        let refusal = run.run().expect_err("the harvest must refuse");

        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert!(
            refusal.first_line.starts_with("memory-harvest-failed:"),
            "{}",
            refusal.first_line
        );
        assert_eq!(
            refusal.tail,
            vec![
                format!("written: {}", store.join("x").display()),
                format!("written: {}", fx.root.join(memory_carry::TMP_REL).display()),
                format!("written: {}", store.join("x/a.md").display()),
            ]
        );
        assert!(
            fs::read_dir(outside.path()).unwrap().next().is_none(),
            "wrote through the link"
        );
        assert!(fx.wt().exists(), "the worktree was removed");
        assert!(fx.reg().join("locked").exists(), "the lock was lifted");
        assert!(
            git(&fx.root, &["branch", "--list", "worktree-h"]).contains("worktree-h"),
            "the branch was deleted"
        );
        assert_eq!(fs::read_to_string(&list).unwrap(), "homes = [\"h\"]\n");
    }

    /// An ignored note `x/note.md` in `h`'s tree with no primary copy, and the
    /// primary's `x/` and the carry's temporary directory already present, so
    /// step (4) writes exactly one path: the primary's `x/note.md`.
    fn note_with_directories_ready(fx: &Fx) -> PathBuf {
        let wt_note = fx.wt().join(".claude/agent-memory/x/note.md");
        fs::create_dir_all(wt_note.parent().unwrap()).unwrap();
        fs::write(&wt_note, "note\n").unwrap();
        fs::create_dir_all(fx.root.join(".claude/agent-memory/x")).unwrap();
        fs::create_dir_all(fx.root.join(memory_carry::TMP_REL)).unwrap();
        fx.root.join(".claude/agent-memory/x/note.md")
    }

    /// R9 step (5) after a harvest that wrote (`#3614` activity 8865): the
    /// lock reason changed between (2) and (5) is `lock-changed` at exit 4, and
    /// the stderr it renders is its own line and one `written:` line naming
    /// the carried note; stdout carries the `memory:` line, and the tree is
    /// still locked.
    #[test]
    fn r9_step_5_refusals_after_a_harvest_that_wrote_are_exit_4_with_a_written_line() {
        let fx = Fx::new();
        let note = note_with_directories_ready(&fx);
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        run.probe_liveness().unwrap();
        let step2 = run.read_lock().unwrap();
        run.predicate().unwrap();
        let (harvest, _proof) = run.harvest().unwrap();
        assert_eq!(harvest.written, vec![note.clone()]);
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        git(
            &fx.root,
            &[
                "worktree",
                "lock",
                "--reason",
                "changed",
                ".claude/worktrees/h",
            ],
        );

        let err = run
            .unlock(&step2, &harvest)
            .expect_err("a changed reason must refuse");

        assert_eq!(err.exit, 4, "{}", err.first_line);
        let lines: Vec<&str> = stderr_lines(&err).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].starts_with("lock-changed: "), "{lines:?}");
        assert_eq!(lines[1], format!("written: {}", note.display()));
        assert!(err.stdout.iter().any(|l| l.starts_with("memory: ")));
        assert!(fx.reg().join("locked").exists(), "the lock was lifted");

        // The unlock failing, reason unchanged, is the same shape under its id.
        let fx = Fx::new();
        let note = note_with_directories_ready(&fx);
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        run.probe_liveness().unwrap();
        let step2 = run.read_lock().unwrap();
        run.predicate().unwrap();
        let (harvest, _proof) = run.harvest().unwrap();
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o500)).unwrap();
        let result = run.unlock(&step2, &harvest);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o755)).unwrap();
        let err = result.expect_err("an unlock that cannot write must refuse");
        assert_eq!(err.exit, 4, "{}", err.first_line);
        let lines: Vec<&str> = stderr_lines(&err).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[0].starts_with("worktree-unlock-failed: "),
            "{lines:?}"
        );
        assert_eq!(lines[1], format!("written: {}", note.display()));
        assert!(fx.reg().join("locked").exists(), "the lock was lifted");
    }

    /// R35 at step (6): two landed, clean homes `g` and `h`, never locked. Given
    /// `h`'s receipt and the proof of a passing carry on `g`'s tree, step (6)
    /// refuses `operational-failure` with its `removal_not_started` marker set
    /// and `h` intact: exit 3 when step (4) wrote nothing, exit 4 with the
    /// refusal and one `written:` line when it wrote one path.
    #[test]
    fn r35_step_6_refuses_a_proof_made_for_another_home() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "worktree-g",
                ".claude/worktrees/g",
            ],
        );
        let home = Home::discover(&fx.root).unwrap();
        let g = DeleteRun::resolve(&home, "g", &Dead).unwrap().unwrap();
        let h = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        let landed = h.predicate().unwrap();

        let refusal = h
            .execute(&landed, &None, &Harvest::default(), proof_for(&g))
            .expect_err("g's proof must not remove h");
        assert_eq!(refusal.exit, 3, "{}", refusal.first_line);
        assert_eq!(refusal.id(), "operational-failure");
        assert!(refusal.removal_not_started);

        let note = fx.root.join(".claude/agent-memory/x/note.md");
        let wrote = Harvest {
            written: vec![note.clone()],
            ..Harvest::default()
        };
        let mut refusal = h
            .execute(&landed, &None, &wrote, proof_for(&g))
            .expect_err("g's proof must not remove h");
        refusal
            .tail
            .extend(h.failure_handler(&refusal, &None, &landed, &wrote));
        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        let lines: Vec<&str> = stderr_lines(&refusal).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].starts_with("operational-failure: "), "{lines:?}");
        assert!(lines[1].starts_with("written: "), "{lines:?}");
        assert!(!lines.iter().any(|l| l.starts_with("directory:")));
        assert!(fx.wt().exists() && fx.reg().exists());
        assert!(git(&fx.root, &["branch", "--list", "worktree-h"]).contains("worktree-h"));
    }

    // ─── #4346 #4347 #4316: the lock read, the raised ids, the true state ───

    /// Runs `f` on its own thread and fails the test if it has not returned in
    /// 10 s: a FIFO at `locked` hangs a by-name read, so a hang is the failure
    /// this bound exists to name.
    fn within_10s<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || drop(tx.send(f())));
        rx.recv_timeout(Duration::from_secs(10))
            .expect("the step hung on the lock")
    }

    /// Removes a FIFO left at the path when the test ends, pass or fail, so no
    /// later `git` call touches it.
    struct FifoGuard(PathBuf);

    impl Drop for FifoGuard {
        fn drop(&mut self) {
            use std::os::unix::fs::FileTypeExt as _;
            if fs::symlink_metadata(&self.0).is_ok_and(|m| m.file_type().is_fifo()) {
                drop(fs::remove_file(&self.0));
            }
        }
    }

    fn make_fifo(path: &Path) {
        let made = Command::new("mkfifo").arg(path).status().unwrap();
        assert!(made.success(), "inconclusive: mkfifo failed");
    }

    fn running_as_root() -> bool {
        // SAFETY: geteuid has no preconditions and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

    /// Runs `command` (a printed `recover:` line without its prefix) under
    /// `sh -c`, bounded, and returns whether it exited 0.
    fn sh_succeeds(command: &str) -> bool {
        let command = command.to_string();
        within_10s(move || {
            Command::new("sh")
                .arg("-c")
                .arg(command)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                // `rm -r` of an unwritable file prompts when stdin is a
                // terminal; a null stdin refuses instead of waiting on a key.
                .stdin(Stdio::null())
                .status()
                .unwrap()
                .success()
        })
    }

    /// Steps (1) to (4) on the fixture's locked home, then `swap` replaces the
    /// lock, then step (5)'s function; all on one bounded thread. Returns step
    /// (2)'s reason and step (5)'s refusal.
    fn step_5_after(root: &Path, swap: impl FnOnce(&Path) + Send + 'static) -> (String, Refusal) {
        let root = root.to_path_buf();
        within_10s(move || {
            let home = Home::discover(&root).unwrap();
            let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
            run.probe_liveness().unwrap();
            let step2 = run.read_lock().unwrap();
            run.predicate().unwrap();
            let (harvest, _proof) = run.harvest().unwrap();
            swap(&root.join(".git/worktrees/h/locked"));
            let refusal = run
                .unlock(&step2, &harvest)
                .expect_err("step (5) must refuse");
            (step2.unwrap(), refusal)
        })
    }

    /// S-HOME-27 at step (5): the lock became a FIFO after step (2) read it.
    /// A by-name re-read hangs; the bound fails the test.
    #[test]
    fn r9_step_5_on_a_fifo_lock_is_exit_3_unreadable_within_the_bound() {
        let fx = Fx::new();
        let locked = fx.reg().join("locked");
        let _guard = FifoGuard(locked.clone());
        let (_step2, refusal) = step_5_after(&fx.root, |lock| {
            fs::remove_file(lock).unwrap();
            make_fifo(lock);
        });
        assert_eq!(refusal.id(), "worktree-lock-unreadable");
        assert_eq!(refusal.exit, 3, "{}", refusal.first_line);
        let ty = fs::symlink_metadata(&locked).unwrap().file_type();
        assert!(std::os::unix::fs::FileTypeExt::is_fifo(&ty), "still a FIFO");
    }

    /// R9 step (5): the step-(2) bytes with one byte replaced by `\xff` have
    /// changed, even though the lossy decode of both reads the same PID.
    #[test]
    fn r9_step_5_on_a_lock_rewritten_to_non_utf8_is_lock_changed() {
        let fx = Fx::new();
        let (step2, refusal) = step_5_after(&fx.root, |lock| {
            let mut bytes = fs::read(lock).unwrap();
            let at = bytes.iter().position(|b| *b == b'x').unwrap();
            bytes[at] = 0xff;
            fs::write(lock, bytes).unwrap();
        });
        assert!(!step2.is_empty());
        assert_eq!(refusal.id(), "lock-changed");
        assert_eq!(refusal.exit, 1, "{}", refusal.first_line);
    }

    /// R9 step (2): a lock that is not UTF-8 is unreadable, not a PID read
    /// through a lossy decode.
    #[test]
    fn r9_step_2_on_a_lock_that_is_not_utf8_is_unreadable_not_a_pid() {
        let fx = Fx::new();
        fs::write(
            fx.reg().join("locked"),
            b"claude session h (pid 1 start \xff)\n",
        )
        .unwrap();
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        let refusal = run.read_lock().expect_err("must refuse");
        assert_eq!(refusal.id(), "worktree-lock-unreadable");
        assert_eq!(refusal.exit, 3, "{}", refusal.first_line);
    }

    /// R9 step (2): an empty lock is a lock with no PID.
    #[test]
    fn r9_step_2_on_an_empty_lock_is_lock_reason_unknown() {
        let fx = Fx::new();
        fs::write(fx.reg().join("locked"), b"").unwrap();
        let home = Home::discover(&fx.root).unwrap();
        let run = DeleteRun::resolve(&home, "h", &Dead).unwrap().unwrap();
        let refusal = run.read_lock().expect_err("must refuse");
        assert_eq!(refusal.id(), "lock-reason-unknown");
        assert_eq!(refusal.exit, 1, "{}", refusal.first_line);
    }

    /// Steps (1) to (5) on the fixture's home, `shape` replacing the lock after
    /// step (5) unlocked it, then step (6)'s function and the failure handler's
    /// function, both on one bounded thread. Returns the refusal and the lines.
    fn step_6_after(
        root: &Path,
        shape: impl FnOnce(&Path) + Send + 'static,
    ) -> (String, Refusal, Vec<String>) {
        let root = root.to_path_buf();
        within_10s(move || {
            let home = Home::discover(&root).unwrap();
            let (run, step2, landed, proof) = through_unlock(&home, &Dead);
            shape(&root.join(".git/worktrees/h/locked"));
            let harvest = Harvest::default();
            let refusal = run
                .execute(&landed, &step2, &harvest, proof)
                .expect_err("step (6) must refuse");
            let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);
            (step2.unwrap(), refusal, lines)
        })
    }

    /// The `recover:` command a handler line holds, prefix removed.
    fn recover_command(lines: &[String]) -> String {
        lines
            .iter()
            .find_map(|l| l.strip_prefix("recover: "))
            .unwrap_or_else(|| panic!("no recover line: {lines:?}"))
            .to_string()
    }

    /// What step (6) and the handler do for every unreadable shape of `locked`
    /// after step (5) unlocked the tree. `rm` says whether git cannot read the
    /// entry (`lock_git_cannot_read`); then the printed command clears it and
    /// restores the step-(2) bytes, and otherwise the line says to inspect and
    /// nothing is offered for removal.
    fn unreadable_shape(shape: impl FnOnce(&Path) + Send + 'static, rm: bool) {
        let fx = Fx::new();
        let locked = fx.reg().join("locked");
        let _guard = FifoGuard(locked.clone());
        let (step2, refusal, lines) = step_6_after(&fx.root, shape);
        assert_eq!(refusal.id(), "worktree-lock-unreadable");
        assert_eq!(refusal.exit, 4, "{}", refusal.first_line);
        assert!(refusal.removal_not_started);
        assert!(lines[0].starts_with("lock: unknown: "), "{lines:?}");
        assert!(
            !lines.iter().any(|l| l.starts_with("directory:")),
            "{lines:?}"
        );
        assert!(fx.wt().exists() && fx.reg().exists());
        // Read from the ref file, not through `git`: a FIFO at `locked` hangs
        // the git CLI's worktree enumeration, and this call has no bound.
        assert!(
            fx.root.join(".git/refs/heads/worktree-h").is_file(),
            "the branch ref is gone"
        );
        let printed = recover_command(&lines);
        if rm {
            let want = format!(
                "rm -r {} && git -C {} worktree lock --reason '{}' {}",
                shell_quote_path(&locked),
                fx.root.display(),
                step2.trim_end_matches('\n'),
                fx.wt().display()
            );
            assert_eq!(printed, want);
            assert!(sh_succeeds(&printed), "the printed command failed");
            assert_eq!(fs::read_to_string(&locked).unwrap(), step2);
        } else {
            assert!(printed.starts_with("none ("), "{printed}");
            assert!(
                printed.ends_with(&format!("; inspect {})", locked.display())),
                "{printed}"
            );
            assert!(!lines.iter().any(|l| l.contains("rm -r")), "{lines:?}");
            // Untouched: the 4097-byte file keeps its bytes, the link its target.
            if fs::symlink_metadata(&locked).unwrap().is_symlink() {
                assert_eq!(
                    fs::read_link(&locked).unwrap(),
                    locked.parent().unwrap().join("lock-target")
                );
            } else {
                assert_eq!(fs::read(&locked).unwrap(), vec![b'x'; 4097]);
            }
        }
    }

    /// R9 step (6), S-HOME-27: a FIFO.
    #[test]
    fn r9_step_6_on_a_fifo_lock_prints_unknown_and_the_rm_recover_within_the_bound() {
        unreadable_shape(make_fifo, true);
    }

    #[test]
    fn r9_step_6_on_a_dangling_link_lock_prints_unknown_and_the_rm_recover() {
        unreadable_shape(
            |lock| std::os::unix::fs::symlink("/nonexistent-4346-target", lock).unwrap(),
            true,
        );
    }

    #[test]
    fn r9_step_6_on_a_mode_000_lock_prints_unknown_and_the_rm_recover() {
        if running_as_root() {
            eprintln!("skipped: running as root, mode 000 does not stop the open");
            return;
        }
        unreadable_shape(
            |lock| {
                fs::write(lock, b"x\n").unwrap();
                fs::set_permissions(lock, fs::Permissions::from_mode(0o000)).unwrap();
            },
            true,
        );
    }

    /// A directory at `locked`, the shape R9's older criterion pinned.
    #[test]
    fn r9_step_6_on_a_directory_lock_prints_unknown_and_the_rm_recover() {
        unreadable_shape(|lock| fs::create_dir(lock).unwrap(), true);
    }

    /// 4097 bytes: git reads it as a lock, so the line says to inspect.
    #[test]
    fn r9_step_6_on_a_4097_byte_lock_prints_inspect_and_offers_no_rm() {
        unreadable_shape(|lock| fs::write(lock, vec![b'x'; 4097]).unwrap(), false);
    }

    /// A link to a regular file: git follows it and reads a lock.
    #[test]
    fn r9_step_6_on_a_link_to_a_regular_file_prints_inspect_and_offers_no_rm() {
        unreadable_shape(
            |lock| {
                let target = lock.parent().unwrap().join("lock-target");
                fs::write(&target, "held\n").unwrap();
                std::os::unix::fs::symlink(target, lock).unwrap();
            },
            false,
        );
    }

    /// R9: after a `chmod 0500` restore failure, the printed command holds the
    /// reason with one trailing newline removed, and run once the cause clears
    /// it leaves `R\n` byte for byte.
    #[test]
    fn r9_a_failed_relock_prints_a_command_that_restores_the_bytes_exactly() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o500)).unwrap();
        let result = run.execute(&landed, &step2, &Harvest::default(), proof);
        let lines = run.failure_lines(&step2, &landed);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err(), "the removal must fail under 0500");
        let restore = lines
            .iter()
            .position(|l| l.starts_with("lock: restore-failed: "))
            .unwrap_or_else(|| panic!("{lines:?}"));
        let printed = &lines[restore + 1];
        assert!(
            printed.contains(&format!("--reason '{}'", fx.reason)),
            "{lines:?}"
        );
        let command = printed.strip_prefix("recover: ").unwrap().to_string();
        assert!(sh_succeeds(&command), "the printed command failed");
        assert_eq!(
            fs::read(fx.reg().join("locked")).unwrap(),
            format!("{}\n", fx.reason).into_bytes()
        );
    }

    /// R9: step (2)'s bytes with no trailing newline cannot be restored by
    /// git, so no command is printed.
    #[test]
    fn r9_a_failed_relock_of_bytes_without_a_newline_prints_none() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, _step2, landed, proof) = through_unlock(&home, &Dead);
        let step2 = Some("R".to_string());
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o500)).unwrap();
        let result = run.execute(&landed, &step2, &Harvest::default(), proof);
        let lines = run.failure_lines(&step2, &landed);
        fs::set_permissions(fx.reg(), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err(), "the removal must fail under 0500");
        let restore = lines
            .iter()
            .position(|l| l.starts_with("lock: restore-failed: "))
            .unwrap_or_else(|| panic!("{lines:?}"));
        assert_eq!(
            lines.get(restore + 1).map(String::as_str),
            Some("recover: none (a lock reason cannot be printed: R)"),
            "{lines:?}"
        );
    }

    /// `lock: unknown` with no lock at step (2): `rm -r <lock>` alone.
    #[test]
    fn r9_an_unreadable_lock_on_a_never_locked_tree_prints_rm_alone() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, _proof) = through_unlock(&home, &Dead);
        assert_eq!(step2, None);
        fs::create_dir(fx.reg().join("locked")).unwrap();
        let lines = run.failure_lines(&step2, &landed);
        assert_eq!(
            recover_command(&lines),
            format!("rm -r {}", shell_quote_path(&fx.reg().join("locked")))
        );
    }

    /// #4347: the lock re-read's ids at step (6) when step (5) unlocked nothing
    /// and step (4) wrote nothing, so exit 3 and nothing modified. A readable
    /// lock is `worktree-locked`, never `worktree-remove-failed`.
    #[test]
    fn r9_step_6_lock_reread_ids_are_worktree_locked_and_lock_unreadable_at_exit_3() {
        let fx = Fx::new();
        git(&fx.root, &["worktree", "unlock", ".claude/worktrees/h"]);
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        fs::write(fx.reg().join("locked"), b"late lock\n").unwrap();
        let err = run
            .execute(&landed, &step2, &Harvest::default(), proof)
            .expect_err("must refuse");
        assert_eq!((err.id(), err.exit), ("worktree-locked", 3));
        assert!(err.removal_not_started);
    }

    /// #4316, library boundary: the tree recreated after step (6) returned
    /// `Ok` is `worktree-survived` at exit 4, and the handler's lines are the
    /// true state. Control: without the recreated directory step (7) is `Ok`.
    #[test]
    fn r9_step_7_on_a_recreated_directory_is_survived_with_the_true_state() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        let harvest = Harvest::default();
        run.execute(&landed, &step2, &harvest, proof).unwrap();
        run.verify_gone().expect("control: nothing recreated");

        fs::create_dir(fx.wt()).unwrap();
        let refusal = run.verify_gone().expect_err("the directory is back");
        assert_eq!((refusal.id(), refusal.exit), ("worktree-survived", 4));
        let lines = run.failure_handler(&refusal, &step2, &landed, &harvest);
        let tip = landed.tip;
        assert_eq!(
            lines,
            [
                "lock: gone with registration".to_string(),
                format!("directory: {} not completed", fx.wt().display()),
                format!("registration: {} removed", fx.reg().display()),
                format!("tip: {tip}"),
                "current: gone".to_string(),
                format!(
                    "recover: git -C {} branch worktree-h {tip}",
                    fx.root.display()
                ),
            ]
        );
    }

    /// #4316: a ref delete that fails after both removals comes back as
    /// `branch-delete-failed`, not `worktree-remove-failed`, and the handler
    /// re-attaches the branch at its tip.
    #[test]
    fn r9_a_failed_branch_delete_after_the_removals_is_branch_delete_failed() {
        if running_as_root() {
            eprintln!("skipped: running as root, mode 555 does not stop the ref delete");
            return;
        }
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, step2, landed, proof) = through_unlock(&home, &Dead);
        let heads = fx.root.join(".git/refs/heads");
        fs::set_permissions(&heads, fs::Permissions::from_mode(0o555)).unwrap();
        let result = run.execute(&landed, &step2, &Harvest::default(), proof);
        fs::set_permissions(&heads, fs::Permissions::from_mode(0o755)).unwrap();
        let refusal = result.expect_err("the ref delete must fail under 0555");
        assert_eq!((refusal.id(), refusal.exit), ("branch-delete-failed", 4));
        assert!(!refusal.removal_not_started);
        let lines = run.failure_handler(&refusal, &step2, &landed, &Harvest::default());
        assert!(
            lines.contains(&"lock: gone with registration".to_string()),
            "{lines:?}"
        );
        assert!(
            lines.contains(&format!(
                "recover: git -C {} worktree add {} worktree-h",
                fx.root.display(),
                fx.wt().display()
            )),
            "{lines:?}"
        );
    }

    /// R9 step (5) compares BYTES. Step (2) holds U+FFFD (valid UTF-8, bytes
    /// `EF BF BD`); the lock is rewritten with `\xff` in its place, whose lossy
    /// decode reads the same text. A text compare would let it through.
    #[test]
    fn r9_step_5_compares_bytes_not_the_lossy_text() {
        let fx = Fx::new();
        let first = format!("claude session h (pid {} start \u{fffd})\n", dead_pid());
        fs::write(fx.reg().join("locked"), &first).unwrap();
        let (step2, refusal) = step_5_after(&fx.root, |lock| {
            let bytes = fs::read(lock).unwrap();
            let at = bytes
                .windows(3)
                .position(|w| w == [0xef, 0xbf, 0xbd])
                .expect("U+FFFD in the lock");
            let (head, tail) = bytes.split_at(at);
            let mut out = head.to_vec();
            out.push(0xff);
            out.extend_from_slice(&tail[3..]);
            fs::write(lock, out).unwrap();
        });
        assert_eq!(step2, first);
        assert_eq!(refusal.id(), "lock-changed");
        assert_eq!(refusal.exit, 1, "{}", refusal.first_line);
    }

    /// `unknown_recovery` with no trailing newline in step (2)'s bytes and a
    /// shape git cannot read: no command is printed, in the `none (…)` form.
    #[test]
    fn r9_unknown_recovery_for_bytes_without_a_newline_prints_none() {
        let fx = Fx::new();
        let home = Home::discover(&fx.root).unwrap();
        let (run, _step2, landed, _proof) = through_unlock(&home, &Dead);
        fs::create_dir(fx.reg().join("locked")).unwrap();
        let lines = run.failure_lines(&Some("R".to_string()), &landed);
        assert_eq!(lines[0].split(':').next(), Some("lock"));
        assert_eq!(
            recover_command(&lines),
            "none (a lock reason cannot be printed: R)",
            "{lines:?}"
        );
    }
}
