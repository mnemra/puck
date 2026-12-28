//! `puck hook reclaim-agent-target` — SubagentStop hook: delete a FINISHED agent
//! worktree's cargo `target/` so concurrent agents do not fill the disk
//! (#3976, shipped by the plugin to every repo by #3992; a port of the
//! `scripts/reclaim-agent-target.py` it replaces).
//!
//! # Why this is safe to run anywhere
//!
//! Every harness-created agent worktree (`.claude/worktrees/agent-<id>`) builds
//! into its own `target/` (1.8-4.3 GB measured 2026-10-14). The harness
//! `git worktree lock`s the worktree until the session ends, so
//! `puck merge delete-branch` cannot reclaim it mid-session — but the lock
//! blocks worktree REMOVAL, not file deletion. This deletes only the
//! rebuildable, git-ignored build output and nothing else; `git worktree
//! remove` is never run.
//!
//! # KNOWN COST — a resumed agent rebuilds cold
//!
//! SubagentStop also fires when a lead later RESUMES an agent, and "stop" is
//! indistinguishable from "finished" in the payload. So a resumed agent finds
//! its `target/` gone and pays a cold build. Accepted on purpose (Peter,
//! 2026-10-15); the behaviour is not to be changed here.
//!
//! # What is measured and what is assumed about the payload
//!
//! - INHERITED, not re-measured: on CC 2.1.272 (#3614 probe) SubagentStop fires
//!   with `cwd` = the agent's worktree root, plus `agent_type` and `agent_id`.
//! - ASSUMED: `agent_id` equals the `<id>` in the `agent-<id>` directory name.
//!   The worktree is RESOLVED FROM `agent_id` against the repository's linked
//!   worktrees; `cwd` is only the cross-check (it must lie inside the resolved
//!   worktree).
//! - ⚠ RESIDUAL, NOT VISIBLE: if `agent_id` matches no linked worktree AND
//!   `cwd` is not inside an agent-shaped path, the stop is indistinguishable
//!   from a non-isolated agent and is a silent no-op — a hook wrong about BOTH
//!   facts does nothing and says nothing. Checked once after deployment (#4210):
//!   "deleted ignored .../target" notices appeared for several agent worktrees,
//!   so both facts held then. Nothing mechanical re-checks them.
//! - PARKED, with its cadence: a payload the hook cannot parse, or one with no
//!   string `hook_event_name`, is SILENT by design (`scripts/check-hooks.py`
//!   demands silence on `not json` and `{}`), so a harness that renames the
//!   field turns the hook into a quiet no-op. Re-checked by hand during each
//!   release's `puck upstream delta` triage (CLAUDE.md, "Claude Code upstream
//!   review"): confirm the SubagentStop payload still carries
//!   `hook_event_name`, `cwd` and `agent_id`. Nothing mechanical fires it.
//! - ASSUMED: a hook's stdout `systemMessage` reaches the user (stderr does not
//!   reach the lead's transcript), so a notice is written to both.
//!
//! # The guards (every one fails CLOSED — an inability to evaluate refuses)
//!
//! 1. Payload: a JSON object whose `hook_event_name` is `SubagentStop`; `cwd`
//!    an existing absolute directory; `agent_id` fully matching
//!    `[A-Za-z0-9]{6,64}`.
//! 2. Worktree: the LINKED entry (never the primary checkout) named
//!    `agent-<agent_id>` under `.claude/worktrees/`; `cwd` inside it.
//! 3. Candidates (#4542) — the workspace root may sit below the worktree root
//!    (a nested `repo-a/target`). Candidates are the root `target` plus
//!    `<dir>/target` for each `<dir>/Cargo.toml` TRACKED in the worktree's git
//!    index. No directory walk, so no depth or count bound and nothing to
//!    prune: a nested repository's or worktree's manifests are not in this
//!    index, nor are a dependency tree's (unless someone force-tracks one).
//!    Not a complete defence on its own: libgit2 loads an index entry with an
//!    empty first component (`/x/Cargo.toml`), and `join` of an absolute path
//!    discards the root, so a candidate must be a plain relative path and its
//!    canonical form must lie inside the canonical worktree, or it is refused.
//!    COST, stated: an untracked manifest, or a target dir under another name
//!    (`CARGO_TARGET_DIR`), is not reclaimed, exactly as before #4542 — and so
//!    is a nested target in a repository whose index libgit2 cannot read (the
//!    root `target` alone is tried, as before; no notice for the nested one).
//!    The downside is disk, not data. Measured by a
//!    reviewer, inherited here and not re-checked: a nested `Cargo.toml`
//!    is in the primary index.
//!    EACH candidate then gets its own guards, all of which fail closed and each
//!    refusal naming its path: a real directory (not a symlink, resolves to
//!    itself so a symlinked parent is refused, same device as the worktree);
//!    `CACHEDIR.TAG` a regular file (not a link or FIFO, which proves nothing
//!    or blocks) containing `created by cargo` — so the every-repo hook never
//!    deletes another toolchain's ignored `target/`, and a tag that exists but
//!    cannot be read is a NOTICE; no `.git` entry inside, and no linked worktree
//!    at or under it; nothing at or under its path tracked; git (libgit2)
//!    confirms the path is ignored. The filesystem guards are repeated just
//!    before the delete, because the probes can take most of a minute. One
//!    candidate refused never spares or blocks another; the notice has one
//!    entry per path.
//! 4. Liveness — two independent probes, either refuses:
//!    a. no process holds ANY `.cargo-lock` found under that candidate to depth 3
//!    (top level, `<profile>/`, `<triple>/<profile>/`, custom profiles) open.
//!    This holds whichever tree the holder runs in, so a
//!    build elsewhere with `CARGO_TARGET_DIR` pointing here is refused too.
//!    b. no process OUTSIDE this hook's own ancestry and descendants has its cwd
//!    at or under the worktree root (asked once; every candidate shares the
//!    answer until a delete has run; it is then asked again). (a) alone is not
//!    enough: a backgrounded `just ci` spends long stretches holding no cargo
//!    lock. A later SubagentStop of THE SAME agent reclaims, if that agent
//!    stops again; nothing else retries.
//!
//! The lock probe knows cargo only, which is why the tag guard (3) is what keeps
//! another toolchain's ignored `target/` (Maven, sbt) out of reach: it carries
//! no cargo tag, so it is refused before any probe runs.
//!
//! # Silence vs notice
//!
//! Silent (exit 0, no output): a payload that is not a JSON object or has no
//! string `hook_event_name` (`scripts/check-hooks.py` requires a lifecycle hook
//! to say nothing on `not json` and `{}`), a `cwd` outside any git work tree, a
//! stop that matches no agent worktree and is not agent-shaped, and a worktree
//! whose candidates do not exist (or whose manifests are untracked — see 3).
//! EVERYTHING else that does not delete is a NOTICE. Always
//! exits 0 so it can never block the agent's stop. A panic mid-run becomes a
//! notice too, but a target already deleted before it stays deleted.
//!
//! # Time
//!
//! The registered hook has a 120 s wall clock. Every spawn (`lsof`, `ps`, `df`)
//! draws on ONE shared budget (`--probe-budget`, default 60 s) so the probes
//! together cannot exceed it, leaving the rest for the delete. A spawn that
//! overruns is killed and the stop is REFUSED with a notice. The delete itself
//! is unbounded: a hook killed mid-delete leaves a partly-deleted (rebuildable)
//! `target/` and no notice. With several candidates the deletes run one after
//! another inside the same 120 s, and the probe budget is ONE clock for the whole
//! run: a long first delete can use it up, so the next candidate's probe times
//! out and that candidate is REFUSED with a notice (nothing is deleted on a
//! timeout). It is retried only if the same agent stops again. Unmeasured on a
//! real multi-gigabyte pair; fixtures only.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

pub(crate) const DEFAULT_PROBE_BUDGET_SECS: u64 = 60;
/// `target/`-relative cargo lock files; the first two are the profile dirs,
/// the last a top-level lock.
const LOCK_FILE_NAME: &str = ".cargo-lock";
/// Depth below `target/` searched for lock files: `target/.cargo-lock` is 1,
/// `target/<profile>/.cargo-lock` 2, `target/<triple>/<profile>/.cargo-lock` 3.
const LOCK_SEARCH_DEPTH: usize = 3;
/// cargo writes `CACHEDIR.TAG` into every `target/` it creates, containing this.
const CARGO_TAG_FILE: &str = "CACHEDIR.TAG";
const CARGO_TAG_MARKER: &str = "created by cargo";
const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// `lsof` lives in `/usr/sbin` on macOS, which a hook's PATH need not carry.
/// Appended AFTER the inherited PATH so a caller-supplied one still wins.
const FALLBACK_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

/// What the hook decided.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Nothing to say, nothing done.
    Skip,
    /// Evaluated and declined; says why.
    Refuse(String),
    /// Tried to delete and the delete failed.
    Failed(String),
    Reclaimed(String),
    /// More than one candidate produced an
    /// outcome; one entry per path, never `Skip`, never nested.
    Several(Vec<Outcome>),
}

impl Outcome {
    /// The notice text and whether it is loud (stderr as well), or `None` for
    /// silence. A `Several` is loud when any member is not a plain reclaim.
    pub(crate) fn report(&self) -> Option<(String, bool)> {
        match self {
            Self::Skip => None,
            Self::Reclaimed(m) => Some((m.clone(), false)),
            Self::Refuse(m) | Self::Failed(m) => Some((m.clone(), true)),
            Self::Several(all) => {
                let parts: Vec<(String, bool)> = all.iter().filter_map(Self::report).collect();
                if parts.is_empty() {
                    return None;
                }
                let loud = parts.iter().any(|(_, l)| *l);
                let text = parts
                    .into_iter()
                    .map(|(m, _)| m)
                    .collect::<Vec<_>>()
                    .join("\n");
                Some((text, loud))
            }
        }
    }
}

/// Folds per-candidate outcomes: silence when none speak, the outcome itself
/// when one does (so a lone root `target/` reports exactly as it always did).
fn combine(outcomes: Vec<Outcome>) -> Outcome {
    let mut spoken: Vec<Outcome> = outcomes
        .into_iter()
        .filter(|o| *o != Outcome::Skip)
        .collect();
    match spoken.len() {
        0 => Outcome::Skip,
        1 => spoken.remove(0),
        _ => Outcome::Several(spoken),
    }
}

/// A probe that could not give an answer. Always a refusal upstream.
#[derive(Debug)]
pub(crate) struct ProbeError(String);

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One deadline shared by every spawn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    deadline: Instant,
}

impl Budget {
    pub(crate) fn new(total: Duration) -> Self {
        let now = Instant::now();
        Self {
            deadline: now.checked_add(total).unwrap_or(now),
        }
    }

    fn remaining(&self, what: &OsStr) -> Result<Duration, ProbeError> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            Err(ProbeError(format!(
                "TimeoutExpired: probe budget exhausted before {} could run",
                what.to_string_lossy()
            )))
        } else {
            Ok(left)
        }
    }
}

/// The external programs the liveness probes need. Overridable so tests can
/// point them at shims by absolute path instead of mutating process PATH.
#[derive(Debug, Clone)]
pub(crate) struct Tools {
    pub lsof: OsString,
    pub ps: OsString,
    pub df: OsString,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            lsof: "lsof".into(),
            ps: "ps".into(),
            df: "df".into(),
        }
    }
}

struct Captured {
    /// The child's own PID: R21's limb (a) compares a listing's record to it.
    pid: u32,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// The `PATH` every probe child gets, and the one its program is looked up
/// on: the inherited absolute entries, then the fallback directories. An empty
/// entry or a relative one (`.`, `bin`) resolves a bare tool name against the
/// working directory, which an agent can plant a `ps`, `lsof` or `df` in, so
/// neither is kept (`control-integrity`: enumerate the permitted).
fn search_path() -> OsString {
    search_path_from(&std::env::var_os("PATH").unwrap_or_default())
}

/// [`search_path`] over a given inherited `PATH`, so a test needs no process
/// environment.
fn search_path_from(inherited: &OsStr) -> OsString {
    let mut kept: Vec<PathBuf> = std::env::split_paths(inherited)
        .filter(|entry| entry.is_absolute())
        .collect();
    kept.extend(std::env::split_paths(FALLBACK_PATH));
    std::env::join_paths(kept).unwrap_or_else(|_| OsString::from(FALLBACK_PATH))
}

/// Whether a child can be started with its working directory at `dir`: an
/// existing directory with search permission. Used only to tell a failed
/// `chdir` from a missing program after a spawn error, both of which std
/// reports alike.
fn can_enter(dir: &Path) -> bool {
    let Ok(c_dir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `c_dir` is a valid NUL-terminated string that outlives the call;
    // access(2) reads the path and touches no memory of ours.
    let enterable = unsafe { libc::access(c_dir.as_ptr(), libc::X_OK) } == 0;
    enterable && std::fs::metadata(dir).is_ok_and(|md| md.is_dir())
}

fn drain<R: Read>(stream: Option<R>) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(mut s) = stream {
        // A read error leaves a short buffer; every caller treats short or
        // empty output as "cannot tell" and refuses, so the error is safe to
        // fold into the buffer's length.
        drop(s.read_to_end(&mut buf));
    }
    buf
}

/// Runs `program` with `args`, capturing both streams, killing it at the shared
/// deadline. stdout/stderr are drained on threads while waiting: a system-wide
/// `lsof` listing exceeds a pipe buffer and would otherwise deadlock into a
/// timeout, so the hook would always refuse. `cwd`, where given, is the
/// child's working directory (R21: the listing must hold the child's own
/// record, and that record's path is the one the child's cwd gives it).
fn run_bounded(
    program: &OsStr,
    args: &[&OsStr],
    cwd: Option<&Path>,
    budget: &Budget,
) -> Result<Captured, ProbeError> {
    let limit = budget.remaining(program)?;
    let mut command = Command::new(program);
    command
        .args(args)
        .env("PATH", search_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let mut child = command.spawn().map_err(|e| {
        // std reports a failed `chdir` and a missing program alike (NotFound),
        // so a working directory that cannot be entered is named as such.
        let chdir_failed = cwd.is_some_and(|dir| !can_enter(dir));
        ProbeError(format!(
            "could not start {}{}: {e}",
            program.to_string_lossy(),
            if chdir_failed {
                " (its working directory cannot be entered)"
            } else {
                ""
            }
        ))
    })?;
    let pid = child.id();
    let out = child.stdout.take();
    let err = child.stderr.take();
    let out_thread = thread::spawn(move || drain(out));
    let err_thread = thread::spawn(move || drain(err));
    let give_up = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = out_thread.join().unwrap_or_default();
                let stderr = err_thread.join().unwrap_or_default();
                return Ok(Captured {
                    pid,
                    code: status.code(),
                    stdout: String::from_utf8_lossy(&stdout).into_owned(),
                    stderr: String::from_utf8_lossy(&stderr).into_owned(),
                });
            }
            Ok(None) if Instant::now() >= give_up => {
                // Reader threads are deliberately NOT joined: a killed shim's
                // grandchild can hold the pipe open far past the deadline, and
                // waiting for EOF would defeat the bound. They exit when the
                // pipe closes.
                drop(child.kill());
                drop(child.wait());
                return Err(ProbeError(format!(
                    "TimeoutExpired: {} did not finish within the probe budget",
                    program.to_string_lossy()
                )));
            }
            Ok(None) => thread::sleep(POLL_INTERVAL),
            Err(e) => {
                drop(child.kill());
                drop(child.wait());
                return Err(ProbeError(format!(
                    "could not wait for {}: {e}",
                    program.to_string_lossy()
                )));
            }
        }
    }
}

/// PIDs holding any of `files` open.
///
/// `lsof -t a b` exits 1 WHILE PRINTING PIDs when only some of the files are
/// held (real targets carry both `debug/` and `release/` locks, so "one held"
/// is the normal case), exits 0 when all are, and exits 1 with no output when
/// none are. So: output present with exit 0/1 = held; exit 1 with empty stdout
/// AND stderr = nobody; anything else cannot tell us, and is an error.
pub(crate) fn holders_of(
    tools: &Tools,
    files: &[PathBuf],
    budget: &Budget,
) -> Result<Vec<String>, ProbeError> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let mut args: Vec<&OsStr> = vec![OsStr::new("-t"), OsStr::new("--")];
    args.extend(files.iter().map(|f| f.as_os_str()));
    let res = run_bounded(&tools.lsof, &args, None, budget)?;
    let pids: Vec<String> = res.stdout.split_whitespace().map(str::to_owned).collect();
    if matches!(res.code, Some(0 | 1)) && !pids.is_empty() {
        return Ok(pids);
    }
    if res.code == Some(1) && res.stderr.trim().is_empty() {
        return Ok(Vec::new());
    }
    Err(ProbeError(format!(
        "lsof exited {}: {}",
        res.code
            .map_or_else(|| "by signal".to_owned(), |c| c.to_string()),
        if res.stderr.trim().is_empty() {
            res.stdout.trim()
        } else {
            res.stderr.trim()
        }
    )))
}

fn process_table(tools: &Tools, budget: &Budget) -> Result<HashMap<u32, u32>, ProbeError> {
    let res = run_bounded(
        &tools.ps,
        &[OsStr::new("-axo"), OsStr::new("pid=,ppid=")],
        None,
        budget,
    )?;
    let mut table = HashMap::new();
    for line in res.stdout.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(pid), Some(ppid), None) = (parts.next(), parts.next(), parts.next())
            && let (Ok(pid), Ok(ppid)) = (pid.parse::<u32>(), ppid.parse::<u32>())
        {
            table.insert(pid, ppid);
        }
    }
    if res.code != Some(0) || !table.contains_key(&std::process::id()) {
        return Err(ProbeError(format!(
            "ps exited {:?} and did not list this process",
            res.code
        )));
    }
    Ok(table)
}

/// This process, its ancestors, and everything descended from THIS process (the
/// `lsof`/`ps` children the hook starts itself). Siblings of an ancestor are NOT
/// excluded — a backgrounded `just ci` is exactly such a sibling.
fn own_tree(table: &HashMap<u32, u32>, me: u32) -> HashSet<u32> {
    let mut tree = HashSet::from([me]);
    let mut pid = me;
    while let Some(&parent) = table.get(&pid) {
        if parent == 0 || !tree.insert(parent) {
            break;
        }
        pid = parent;
    }
    let mut frontier = vec![me];
    while let Some(parent) = frontier.pop() {
        for (&child, &ppid) in table {
            if ppid == parent && tree.insert(child) {
                frontier.push(child);
            }
        }
    }
    tree
}

/// This process and everything descended from it — [`own_tree`] without the
/// ancestors. `puck home delete` (#3902, R9) is a CLI whose ancestor may be
/// the very session sitting in the target tree, so excluding ancestors would
/// hide the holder it exists to find.
fn descendants_only(table: &HashMap<u32, u32>, me: u32) -> HashSet<u32> {
    let mut tree = HashSet::from([me]);
    let mut frontier = vec![me];
    while let Some(parent) = frontier.pop() {
        for (&child, &ppid) in table {
            if ppid == parent && tree.insert(child) {
                frontier.push(child);
            }
        }
    }
    tree
}

/// PIDs outside this hook's own tree whose cwd is `root` or under it.
///
/// An empty whole-system cwd listing is an ERROR, not "nobody": this very
/// process always has a cwd, so no output means lsof failed to see anything (the
/// positive control that makes an empty result mean something).
pub(crate) fn cwd_holders(
    tools: &Tools,
    root: &Path,
    budget: &Budget,
) -> Result<Vec<u32>, ProbeError> {
    cwd_holders_excluding(tools, root, budget, own_tree)
}

/// [`cwd_holders`] for a caller whose ancestors must count as holders: only
/// this process and its descendants are excluded.
pub(crate) fn cwd_holders_keeping_ancestors(
    tools: &Tools,
    root: &Path,
    budget: &Budget,
) -> Result<Vec<u32>, ProbeError> {
    cwd_holders_excluding(tools, root, budget, descendants_only)
}

fn cwd_holders_excluding(
    tools: &Tools,
    root: &Path,
    budget: &Budget,
    exclude: fn(&HashMap<u32, u32>, u32) -> HashSet<u32>,
) -> Result<Vec<u32>, ProbeError> {
    let me = std::process::id();
    let mine = exclude(&process_table(tools, budget)?, me);
    // R21: the child runs with its cwd at `root`, so the listing it prints must
    // hold the child's own record under `root`. A listing that does not names
    // a probe that cannot see this root, not an empty tree.
    let res = run_bounded(
        &tools.lsof,
        &[
            OsStr::new("-a"),
            OsStr::new("-d"),
            OsStr::new("cwd"),
            OsStr::new("-FpRn"),
        ],
        Some(root),
        budget,
    )?;
    if !matches!(res.code, Some(0 | 1)) || res.stdout.trim().is_empty() {
        return Err(ProbeError(format!(
            "lsof exited {:?} with {} output: {}",
            res.code,
            if res.stdout.trim().is_empty() {
                "no"
            } else {
                "some"
            },
            res.stderr.trim()
        )));
    }
    let records = parse_cwd_records(&res.stdout);
    require_own_record(&records, res.pid, me, root)?;
    let mut found: Vec<u32> = records
        .iter()
        .filter(|record| {
            // Also excludes the lsof child just started, absent from `table`, and
            // that child's own children: Linux `lsof` forks a helper that
            // inherits its cwd, `root`.
            !mine.contains(&record.pid)
                && record.ppid != Some(me)
                && record.ppid != Some(res.pid)
                && record
                    .paths
                    .iter()
                    .any(|path| Path::new(path).starts_with(root))
        })
        .map(|record| record.pid)
        .collect();
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

/// One process's entry in `lsof -a -d cwd -FpRn`.
struct CwdRecord {
    pid: u32,
    ppid: Option<u32>,
    paths: Vec<String>,
}

/// Reads `-FpRn` output: a `p` line opens a record, `R` and `n` belong to it.
/// A `p` that is not a PID opens no record, so its lines are dropped.
fn parse_cwd_records(stdout: &str) -> Vec<CwdRecord> {
    let mut records: Vec<CwdRecord> = Vec::new();
    let mut open = false;
    for line in stdout.lines() {
        let (tag, rest) = line.split_at_checked(1).unwrap_or(("", ""));
        match tag {
            "p" => {
                open = match rest.parse() {
                    Ok(pid) => {
                        records.push(CwdRecord {
                            pid,
                            ppid: None,
                            paths: Vec::new(),
                        });
                        true
                    }
                    Err(_) => false,
                };
            }
            "R" if open => {
                if let Some(record) = records.last_mut() {
                    record.ppid = rest.parse().ok();
                }
            }
            "n" if open => {
                if let Some(record) = records.last_mut() {
                    record.paths.push(rest.to_owned());
                }
            }
            _ => {}
        }
    }
    records
}

/// R21: the listing holds a record meeting three limbs, tested in order so the
/// error names the first that failed: (a) its PID is the `lsof` child's, (b)
/// its `R` is this process, (c) one of its `n` values satisfies
/// `Path::starts_with(root)`. The error holds no `lsof` output and no path.
fn require_own_record(
    records: &[CwdRecord],
    child: u32,
    me: u32,
    root: &Path,
) -> Result<(), ProbeError> {
    let own: Vec<&CwdRecord> = records.iter().filter(|r| r.pid == child).collect();
    if own.is_empty() {
        return Err(ProbeError(
            "lsof's listing holds no record of itself".into(),
        ));
    }
    let own: Vec<&CwdRecord> = own.into_iter().filter(|r| r.ppid == Some(me)).collect();
    if own.is_empty() {
        return Err(ProbeError("lsof's own record names another parent".into()));
    }
    if own
        .iter()
        .any(|r| r.paths.iter().any(|p| Path::new(p).starts_with(root)))
    {
        return Ok(());
    }
    let hint = if root.as_os_str().as_bytes().is_ascii() {
        ""
    } else {
        "; outside a UTF-8 locale lsof rewrites this path: set a UTF-8 LC_ALL"
    };
    Err(ProbeError(format!(
        "lsof's own record does not name this root{hint}"
    )))
}

/// Free kilobytes on the volume holding `path`, best effort (`df -Pk`). Only
/// feeds the notice's size figure; never gates the delete.
fn free_kb(tools: &Tools, path: &Path, budget: &Budget) -> Option<u64> {
    let res = run_bounded(
        &tools.df,
        &[OsStr::new("-Pk"), path.as_os_str()],
        None,
        budget,
    )
    .ok()?;
    if res.code != Some(0) {
        return None;
    }
    res.stdout
        .lines()
        .nth(1)?
        .split_whitespace()
        .nth(3)?
        .parse()
        .ok()
}

type Seam<'a, In, Out> = Box<dyn Fn(&In) -> Out + 'a>;

/// The side effects the decision rests on, injectable at the seams where a real
/// failure cannot be produced portably (an unlistable process table, a
/// cross-device mount, a delete that fails halfway).
pub(crate) struct Seams<'a> {
    pub holders: Seam<'a, [PathBuf], Result<Vec<String>, ProbeError>>,
    pub cwd_probe: Seam<'a, Path, Result<Vec<u32>, ProbeError>>,
    pub remove: Seam<'a, Path, io::Result<()>>,
    pub free_kb: Seam<'a, Path, Option<u64>>,
    pub dev_of: Seam<'a, Path, io::Result<u64>>,
}

impl<'a> Seams<'a> {
    pub(crate) fn real(tools: &'a Tools, budget: &'a Budget) -> Self {
        Self {
            holders: Box::new(move |files| holders_of(tools, files, budget)),
            cwd_probe: Box::new(move |root| cwd_holders(tools, root, budget)),
            remove: Box::new(|target| std::fs::remove_dir_all(target)),
            free_kb: Box::new(move |p| free_kb(tools, p, budget)),
            dev_of: Box::new(|p| std::fs::metadata(p).map(|m| m.dev())),
        }
    }
}

/// Every `.cargo-lock` under `dir`, to `depth` levels, never following symlinks.
/// An unreadable directory is an error: an incomplete list could miss a held lock.
fn find_cargo_locks(dir: &Path, depth: usize) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    if depth == 0 {
        return Ok(found);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            found.extend(find_cargo_locks(&entry.path(), depth - 1)?);
        } else if kind.is_file() && entry.file_name() == OsStr::new(LOCK_FILE_NAME) {
            found.push(entry.path());
        }
    }
    Ok(found)
}

/// Whether `target/CACHEDIR.TAG` names cargo: `Ok(true)` it does, `Ok(false)` it
/// is absent or names something else, `Err` it exists but cannot be trusted or
/// read (the caller refuses with a notice, never silence). The tag is statted
/// without following links first: a symlinked tag proves nothing about this
/// directory, and `open` on a FIFO would block the hook to its timeout.
fn cargo_tag(target: &Path) -> Result<bool, String> {
    let tag = target.join(CARGO_TAG_FILE);
    match std::fs::symlink_metadata(&tag) {
        Ok(meta) if meta.file_type().is_file() => {}
        Ok(_) => return Err(format!("{} is not a regular file", tag.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("could not stat {}: {e}", tag.display())),
    }
    let file =
        std::fs::File::open(&tag).map_err(|e| format!("could not open {}: {e}", tag.display()))?;
    let mut head = Vec::new();
    file.take(1024)
        .read_to_end(&mut head)
        .map_err(|e| format!("could not read {}: {e}", tag.display()))?;
    Ok(String::from_utf8_lossy(&head).contains(CARGO_TAG_MARKER))
}

/// Worktree-relative `target` paths worth examining: the root's, plus
/// `<dir>/target` for every `<dir>/Cargo.toml` the worktree's git index tracks.
///
/// Deliberately the index and not a directory walk: a nested repository's or
/// worktree's manifests are not in THIS index, nor are a dependency tree's, so
/// they are not candidates, and nothing is bounded or pruned. The
/// cost is disk, not data: an untracked manifest, or a target dir with another
/// name, is not reclaimed (as before this existed).
///
/// An index that cannot be read (corrupt, sparse or split in a way libgit2
/// refuses) yields the root `target` ALONE, as the hook behaved before nested
/// targets: a nested target in such a repository goes unreclaimed WITH NO
/// NOTICE (disk, not data), and the root candidate's own tracked-files guard
/// refuses loudly only if a root `target` exists. The index also holds paths
/// libgit2 accepts that are not plain relative ones (an empty first component
/// makes `/x/Cargo.toml`); those are refused later, per candidate, not here.
fn candidates(root: &Path) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::from([PathBuf::from("target")]);
    let Ok(repo) = git2::Repository::open(root) else {
        return found;
    };
    let Ok(index) = repo.index() else {
        return found;
    };
    for entry in index.iter() {
        let path = Path::new(OsStr::from_bytes(&entry.path));
        if path.file_name() == Some(OsStr::new("Cargo.toml"))
            && let Some(dir) = path.parent()
        {
            found.insert(dir.join("target"));
        }
    }
    found
}

pub(crate) fn is_agent_id(id: &str) -> bool {
    (6..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A harness `session_id`: `[A-Za-z0-9-]{1,64}`. Composed into a path only after this.
pub(crate) fn is_session_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// True when `path` has a `.claude/worktrees/agent-*` run of components.
fn agent_shaped(path: &Path) -> bool {
    let parts: Vec<_> = path.components().map(|c| c.as_os_str()).collect();
    parts.windows(3).any(|w| {
        matches!(w, [a, b, c]
            if *a == OsStr::new(".claude")
                && *b == OsStr::new("worktrees")
                && c.to_string_lossy().starts_with("agent-"))
    })
}

fn is_harness_agent_dir(path: &Path, want: &str) -> bool {
    path.file_name() == Some(OsStr::new(want))
        && path.parent().and_then(Path::file_name) == Some(OsStr::new("worktrees"))
        && path
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            == Some(OsStr::new(".claude"))
}

enum Linked {
    NotARepo,
    Worktrees(Vec<PathBuf>),
}

/// Linked worktrees of `cwd`'s repository. The primary checkout is never in this
/// list (libgit2 enumerates only linked entries), which is what keeps the
/// primary out of reach of the delete.
fn linked_worktrees(cwd: &Path) -> Result<Linked, String> {
    let repo = match git2::Repository::discover(cwd) {
        Ok(repo) => repo,
        Err(e) if e.code() == git2::ErrorCode::NotFound => return Ok(Linked::NotARepo),
        Err(e) => {
            return Err(format!(
                "could not open the git repository at {}: {e}",
                cwd.display()
            ));
        }
    };
    let names = repo
        .worktrees()
        .map_err(|e| format!("could not list worktrees: {e}"))?;
    let mut paths = Vec::new();
    for name in names.iter() {
        let Some(name) = name.map_err(|_bytes| "a worktree name is not valid UTF-8".to_owned())?
        else {
            return Err("a worktree name is missing".to_owned());
        };
        let wt = repo
            .find_worktree(name)
            .map_err(|e| format!("could not read worktree {name:?}: {e}"))?;
        let raw = wt.path().to_path_buf();
        paths.push(std::fs::canonicalize(&raw).unwrap_or(raw));
    }
    Ok(Linked::Worktrees(paths))
}

/// True when the index tracks `rel` (worktree-relative) or anything under it.
fn tracked_under(root: &Path, rel: &Path) -> Result<bool, String> {
    let repo = git2::Repository::open(root)
        .map_err(|e| format!("could not open {}: {e}", root.display()))?;
    let index = repo
        .index()
        .map_err(|e| format!("could not read the index: {e}"))?;
    let exact = rel.as_os_str().as_bytes();
    let mut prefix = exact.to_vec();
    prefix.push(b'/');
    Ok(index
        .iter()
        .any(|entry| entry.path == exact || entry.path.starts_with(&prefix)))
}

fn is_ignored(root: &Path, rel: &Path) -> Result<bool, String> {
    let repo = git2::Repository::open(root)
        .map_err(|e| format!("could not open {}: {e}", root.display()))?;
    repo.status_should_ignore(rel).map_err(|e| format!("{e}"))
}

/// Decides and, when every guard passes, deletes. See the module doc for the
/// guards; each `Refuse` below is one of them.
pub(crate) fn reclaim(payload: &Value, seams: &Seams<'_>) -> Outcome {
    let Some(object) = payload.as_object() else {
        return Outcome::Skip;
    };
    match object.get("hook_event_name") {
        Some(Value::String(event)) if event == "SubagentStop" => {}
        Some(Value::String(event)) => {
            return Outcome::Refuse(format!(
                "payload hook_event_name is {event:?}, not 'SubagentStop'"
            ));
        }
        _ => return Outcome::Skip,
    }
    let cwd = match object.get("cwd") {
        Some(Value::String(c)) if Path::new(c).is_absolute() && Path::new(c).is_dir() => {
            Path::new(c)
        }
        other => {
            return Outcome::Refuse(format!(
                "payload cwd is not an existing absolute directory: {other:?}"
            ));
        }
    };
    let agent_id = match object.get("agent_id") {
        Some(Value::String(id)) if is_agent_id(id) => id.as_str(),
        other => {
            return Outcome::Refuse(format!(
                "payload agent_id is missing or malformed: {other:?}"
            ));
        }
    };
    let real_cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());

    let linked = match linked_worktrees(&real_cwd) {
        Ok(Linked::NotARepo) => return Outcome::Skip,
        Ok(Linked::Worktrees(paths)) => paths,
        Err(why) => return Outcome::Refuse(why),
    };
    let want = format!("agent-{agent_id}");
    let matches: Vec<&PathBuf> = linked
        .iter()
        .filter(|w| is_harness_agent_dir(w, &want))
        .collect();
    let root = match matches.as_slice() {
        [] => {
            return if agent_shaped(&real_cwd) {
                Outcome::Refuse(format!(
                    "cwd {} sits in an agent-shaped path but agent {agent_id:?} owns no linked worktree there; \
                     either another agent is running there or agent_id does not match the directory name",
                    real_cwd.display()
                ))
            } else {
                Outcome::Skip
            };
        }
        [one] => (*one).clone(),
        many => {
            return Outcome::Refuse(format!(
                "agent_id {agent_id:?} matches more than one worktree: {many:?}"
            ));
        }
    };
    if !real_cwd.starts_with(&root) {
        return Outcome::Refuse(format!(
            "agent {agent_id:?} resolves to worktree {} but payload cwd {} is not inside it",
            root.display(),
            real_cwd.display()
        ));
    }

    let rels = candidates(&root);
    // The cwd probe ranges over the whole root, so candidates share its answer
    // until a delete changes what is running or on disk; `reclaim_target`
    // discards it after every remove.
    let mut cwd_answer: Option<Result<Vec<u32>, ProbeError>> = None;
    let outcomes: Vec<Outcome> = rels
        .iter()
        .map(|rel| reclaim_target(&root, rel, &linked, seams, &mut cwd_answer))
        .collect();
    combine(outcomes)
}

/// The guards that read the filesystem, run before the probes AND again
/// immediately before the delete (the probes can take most of a minute).
fn fs_guards(
    root: &Path,
    target: &Path,
    label: &str,
    linked: &[PathBuf],
    seams: &Seams<'_>,
) -> Result<(), Outcome> {
    let meta = match std::fs::symlink_metadata(target) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Outcome::Skip),
        Err(e) => {
            return Err(Outcome::Refuse(format!(
                "could not stat {}: {e}",
                target.display()
            )));
        }
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(Outcome::Refuse(format!(
            "{} is a symlink or not a directory",
            target.display()
        )));
    }
    let canonical = std::fs::canonicalize(target).ok();
    if canonical.as_deref() != Some(target) {
        return Err(Outcome::Refuse(format!(
            "{} resolves elsewhere",
            target.display()
        )));
    }
    // Equality above only proves `target` is canonical, not that it is INSIDE
    // the worktree: require that against the canonical root as well.
    match (canonical, std::fs::canonicalize(root)) {
        (Some(t), Ok(r)) if t.starts_with(&r) => {}
        _ => {
            return Err(Outcome::Refuse(format!(
                "{} is not inside the worktree {}",
                target.display(),
                root.display()
            )));
        }
    }
    match ((seams.dev_of)(target), (seams.dev_of)(root)) {
        (Ok(t), Ok(r)) if t == r => {}
        (Ok(_), Ok(_)) => {
            return Err(Outcome::Refuse(format!(
                "{} is a mount point or on a different device from its worktree",
                target.display()
            )));
        }
        (Err(e), _) | (_, Err(e)) => {
            return Err(Outcome::Refuse(format!(
                "could not compare devices for {}: {e}",
                target.display()
            )));
        }
    }
    match cargo_tag(target) {
        Ok(true) => {}
        Ok(false) => {
            return Err(Outcome::Refuse(format!(
                "{label} is not a cargo cache dir; left alone"
            )));
        }
        Err(why) => {
            return Err(Outcome::Refuse(format!(
                "{label} has a CACHEDIR.TAG that cannot be trusted ({why}); left alone"
            )));
        }
    }
    // A directory with its own `.git` is a repository, not build output; a
    // linked worktree at or under the target is a checkout someone is using.
    match std::fs::symlink_metadata(target.join(".git")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Ok(_) => {
            return Err(Outcome::Refuse(format!(
                "{label} holds a .git entry (a repository or worktree); left alone"
            )));
        }
        Err(e) => {
            return Err(Outcome::Refuse(format!(
                "could not tell whether {label} holds a .git entry: {e}; left alone"
            )));
        }
    }
    if let Some(inside) = linked.iter().find(|l| l.starts_with(target)) {
        return Err(Outcome::Refuse(format!(
            "{label} contains the linked worktree {}; left alone",
            inside.display()
        )));
    }
    Ok(())
}

/// Runs every guard against ONE candidate (`rel`, worktree-relative) and deletes
/// it only if all pass. Every `Refuse` names the candidate it is about.
fn reclaim_target(
    root: &Path,
    rel: &Path,
    linked: &[PathBuf],
    seams: &Seams<'_>,
    cwd_answer: &mut Option<Result<Vec<u32>, ProbeError>>,
) -> Outcome {
    let label = format!("{}/", rel.display());
    // `root.join` DISCARDS root for an absolute `rel`, and the index can name
    // one (an empty first component loads): only plain relative paths pass.
    if rel.as_os_str().is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Outcome::Refuse(format!(
            "{label} is not a plain path below the worktree; left alone"
        ));
    }
    let target = root.join(rel);
    if let Err(outcome) = fs_guards(root, &target, &label, linked, seams) {
        return outcome;
    }

    match tracked_under(root, rel) {
        Ok(false) => {}
        Ok(true) => return Outcome::Refuse(format!("{label} holds tracked files; leaving it")),
        Err(why) => {
            return Outcome::Refuse(format!(
                "{label} holds tracked files (or the index could not be read: {why}); leaving it"
            ));
        }
    }
    match is_ignored(root, rel) {
        Ok(true) => {}
        Ok(false) => {
            return Outcome::Refuse(format!("git does not confirm {label} is ignored"));
        }
        Err(why) => {
            return Outcome::Refuse(format!("git does not confirm {label} is ignored ({why})"));
        }
    }

    let lock_paths = match find_cargo_locks(&target, LOCK_SEARCH_DEPTH) {
        Ok(paths) => paths,
        Err(e) => {
            return Outcome::Refuse(format!(
                "could not look for cargo lock files in {label}: {e}"
            ));
        }
    };
    match (seams.holders)(&lock_paths) {
        Err(e) => {
            return Outcome::Refuse(format!(
                "could not check for a running build in {label}: {e}"
            ));
        }
        Ok(pids) if !pids.is_empty() => {
            return Outcome::Refuse(format!(
                "process(es) {} hold cargo lock files in {}; a build is running",
                pids.join(","),
                target.display()
            ));
        }
        Ok(_) => {}
    }
    match cwd_answer.get_or_insert_with(|| (seams.cwd_probe)(root)) {
        Err(e) => {
            return Outcome::Refuse(format!(
                "could not check for processes working in {} (for {label}): {e}",
                root.display()
            ));
        }
        Ok(busy) if !busy.is_empty() => {
            let list: Vec<String> = busy.iter().map(u32::to_string).collect();
            return Outcome::Refuse(format!(
                "process(es) {} have their cwd inside {} (e.g. a backgrounded `just ci`); \
                 leaving {} — a later SubagentStop of this same agent reclaims it, if it stops again",
                list.join(","),
                root.display(),
                target.display()
            ));
        }
        Ok(_) => {}
    }
    // `df` spawns, so it runs BEFORE the final look at the disk: nothing but the
    // guards sits between them and the delete.
    let before = (seams.free_kb)(root);
    // The probes above can take most of a minute: look at the disk again.
    if let Err(outcome) = fs_guards(root, &target, &label, linked, seams) {
        return outcome;
    }
    let removed = (seams.remove)(&target);
    // A delete, finished or not, changes what a cwd answer ranges over.
    *cwd_answer = None;
    if let Err(e) = removed {
        return Outcome::Failed(format!(
            "deleting {} FAILED ({e}); it may now be PARTLY deleted — the next build will repair it",
            target.display()
        ));
    }
    if std::fs::symlink_metadata(&target).is_ok() {
        return Outcome::Failed(format!(
            "{} still exists after deletion was reported complete",
            target.display()
        ));
    }
    let freed = match (before, (seams.free_kb)(root)) {
        (Some(b), Some(a)) => {
            let delta = i128::from(a) - i128::from(b);
            // KiB to GiB for a human-readable figure; precision loss is fine.
            #[expect(
                clippy::cast_precision_loss,
                reason = "approximate figure for a notice"
            )]
            let gb = delta as f64 / (1024.0 * 1024.0);
            format!("free space on its volume changed by {gb:+.1} GB (approximate)")
        }
        _ => "free-space change unavailable".to_owned(),
    };
    Outcome::Reclaimed(format!("deleted ignored {}; {freed}", target.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command as Cmd;

    const AGENT: &str = "abc123def4567890";
    const CARGO_TAG_BODY: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by cargo.\n";

    #[test]
    fn session_id_grammar_is_alnum_and_dash_up_to_64() {
        assert!(is_session_id("5f2c7a10-1111-4222-8333-444455556666"));
        assert!(is_session_id("a") && is_session_id(&"-".repeat(64)));
        assert!(!is_session_id("") && !is_session_id(&"a".repeat(65)));
        for bad in ["../x", "a/b", "a b", "a.b", "é", "a_b"] {
            assert!(!is_session_id(bad), "{bad:?}");
        }
    }

    fn git(dir: &Path, args: &[&str]) {
        let out = Cmd::new("git")
            .current_dir(dir)
            .args(args)
            .env("HOME", dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A repo with `/target/` ignored and one agent worktree carrying a target/.
    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base.join("repo");
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join(".gitignore"), "/target/\n").unwrap();
        std::fs::write(repo.join("f.txt"), "x\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-qm", "init"]);
        let wt = repo
            .join(".claude/worktrees")
            .join(format!("agent-{AGENT}"));
        git(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "b-agent",
                wt.to_str().unwrap(),
            ],
        );
        let wt = std::fs::canonicalize(wt).unwrap();
        std::fs::create_dir_all(wt.join("target/debug")).unwrap();
        std::fs::write(wt.join("target/debug/blob"), vec![b'0'; 1000]).unwrap();
        std::fs::write(wt.join("target/debug/.cargo-lock"), "").unwrap();
        std::fs::write(wt.join("target/CACHEDIR.TAG"), CARGO_TAG_BODY).unwrap();
        (tmp, wt)
    }

    fn payload(wt: &Path, agent: &str) -> Value {
        serde_json::json!({"hook_event_name": "SubagentStop", "cwd": wt, "agent_id": agent})
    }

    fn quiet<'a>() -> Seams<'a> {
        Seams {
            holders: Box::new(|_| Ok(Vec::new())),
            cwd_probe: Box::new(|_| Ok(Vec::new())),
            remove: Box::new(|t| std::fs::remove_dir_all(t)),
            free_kb: Box::new(|_| None),
            dev_of: Box::new(|p| std::fs::metadata(p).map(|m| m.dev())),
        }
    }

    fn refusal(o: &Outcome) -> &str {
        match o {
            Outcome::Refuse(m) => m,
            other => panic!("expected Refuse, got {other:?}"),
        }
    }

    #[test]
    fn agent_id_with_trailing_newline_is_malformed_not_matched() {
        let (_t, wt) = fixture();
        let out = reclaim(&payload(&wt, &format!("{AGENT}\n")), &quiet());
        assert!(refusal(&out).contains("malformed"), "{out:?}");
        assert!(wt.join("target").exists());
    }

    #[test]
    fn lock_probe_error_refuses_and_keeps_target() {
        let (_t, wt) = fixture();
        let mut s = quiet();
        s.holders = Box::new(|_| Err(ProbeError("lsof missing".into())));
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(
            refusal(&out).contains("could not check for a running build"),
            "{out:?}"
        );
        assert!(wt.join("target").exists());
    }

    #[test]
    fn cwd_probe_error_refuses_and_keeps_target() {
        let (_t, wt) = fixture();
        let mut s = quiet();
        s.cwd_probe = Box::new(|_| Err(ProbeError("ps missing".into())));
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(
            refusal(&out).contains("could not check for processes"),
            "{out:?}"
        );
        assert!(wt.join("target").exists());
    }

    #[test]
    fn different_device_refuses() {
        let (_t, wt) = fixture();
        let mut s = quiet();
        let root = wt.clone();
        s.dev_of = Box::new(move |p| Ok(if p == root { 1 } else { 2 }));
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(refusal(&out).contains("mount point"), "{out:?}");
        assert!(wt.join("target").exists());
    }

    #[test]
    fn dev_of_error_refuses() {
        let (_t, wt) = fixture();
        let mut s = quiet();
        s.dev_of = Box::new(|_| Err(io::Error::other("EIO")));
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(
            refusal(&out).contains("could not compare devices"),
            "{out:?}"
        );
    }

    #[test]
    fn remover_failure_is_reported_as_failed_with_partial_state_named() {
        let (_t, wt) = fixture();
        let mut s = quiet();
        s.remove = Box::new(|_| Err(io::Error::other("EBUSY")));
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(
            matches!(&out, Outcome::Failed(m) if m.contains("PARTLY")),
            "{out:?}"
        );
    }

    #[test]
    fn happy_path_deletes_only_target() {
        let (_t, wt) = fixture();
        let out = reclaim(&payload(&wt, AGENT), &quiet());
        assert!(matches!(out, Outcome::Reclaimed(_)), "{out:?}");
        assert!(!wt.join("target").exists());
        assert!(wt.join("f.txt").exists());
    }

    #[test]
    fn exhausted_budget_makes_real_probes_refuse() {
        let (_t, wt) = fixture();
        let tools = Tools::default();
        let budget = Budget::new(Duration::ZERO);
        let out = reclaim(&payload(&wt, AGENT), &Seams::real(&tools, &budget));
        assert!(refusal(&out).contains("TimeoutExpired"), "{out:?}");
        assert!(wt.join("target").exists());
    }

    fn shim(dir: &Path, name: &str, body: &str) -> OsString {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        p.into_os_string()
    }

    fn holders_with(body: &str) -> Result<Vec<String>, ProbeError> {
        let tmp = tempfile::tempdir().map_err(|e| ProbeError(e.to_string()))?;
        let tools = Tools {
            lsof: shim(tmp.path(), "lsof", body),
            ..Tools::default()
        };
        holders_of(
            &tools,
            &[PathBuf::from("/x")],
            &Budget::new(Duration::from_secs(30)),
        )
    }

    #[test]
    fn lsof_exit_codes_are_read_as_documented() {
        holders_with("exit 2").unwrap_err();
        assert_eq!(holders_with("echo 4242; exit 1").unwrap(), ["4242"]);
        assert_eq!(holders_with("echo 4242; exit 0").unwrap(), ["4242"]);
        assert!(holders_with("exit 1").unwrap().is_empty());
        holders_with("echo boom >&2; exit 1").unwrap_err();
        holders_with("exit 0").unwrap_err();
    }

    #[test]
    fn cwd_listing_that_is_empty_or_failed_is_an_error_not_nobody() {
        let (_t, wt) = fixture();
        for body in ["exit 2", "exit 0", "exit 1"] {
            let tmp = tempfile::tempdir().unwrap();
            let tools = Tools {
                lsof: shim(tmp.path(), "lsof", body),
                ..Tools::default()
            };
            let got = cwd_holders(&tools, &wt, &Budget::new(Duration::from_secs(30)));
            assert!(got.is_err(), "shim `{body}` gave {got:?}");
        }
    }

    #[test]
    fn hung_lsof_is_cut_off_by_the_deadline() {
        let tmp = tempfile::tempdir().unwrap();
        let tools = Tools {
            lsof: shim(tmp.path(), "lsof", "sleep 30"),
            ..Tools::default()
        };
        let started = Instant::now();
        let got = holders_of(
            &tools,
            &[PathBuf::from("/x")],
            &Budget::new(Duration::from_secs(1)),
        );
        assert!(
            matches!(&got, Err(e) if e.0.contains("TimeoutExpired")),
            "{got:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn own_tree_excludes_ancestors_and_descendants_but_not_siblings() {
        // 1 <- 10 <- 20 (me) <- 30 ; 10 <- 21 (sibling of me, child of my parent)
        let table = HashMap::from([(10, 1), (20, 10), (30, 20), (21, 10), (1, 0)]);
        let tree = own_tree(&table, 20);
        assert!(
            tree.contains(&20) && tree.contains(&30) && tree.contains(&10) && tree.contains(&1)
        );
        assert!(
            !tree.contains(&21),
            "a sibling (a backgrounded `just ci`) must stay visible"
        );
    }

    #[test]
    fn agent_shape_requires_all_three_components() {
        assert!(agent_shaped(Path::new("/r/.claude/worktrees/agent-x/sub")));
        assert!(!agent_shaped(Path::new("/r/worktrees/agent-x")));
        assert!(!agent_shaped(Path::new("/r/.claude/worktrees/hand")));
    }

    #[test]
    fn untagged_ignored_target_is_left_alone_with_a_notice() {
        let (_t, wt) = fixture();
        std::fs::remove_file(wt.join("target/CACHEDIR.TAG")).unwrap();
        let out = reclaim(&payload(&wt, AGENT), &quiet());
        assert_eq!(
            out,
            Outcome::Refuse("target/ is not a cargo cache dir; left alone".to_owned())
        );
        assert!(wt.join("target/debug/blob").exists());
    }

    #[test]
    fn tag_that_does_not_name_cargo_is_left_alone() {
        let (_t, wt) = fixture();
        std::fs::write(
            wt.join("target/CACHEDIR.TAG"),
            "Signature: x\n# made by maven\n",
        )
        .unwrap();
        let out = reclaim(&payload(&wt, AGENT), &quiet());
        assert!(refusal(&out).contains("not a cargo cache dir"), "{out:?}");
        assert!(wt.join("target").exists());
    }

    #[test]
    fn tagged_target_is_reclaimed() {
        let (_t, wt) = fixture();
        assert!(matches!(
            reclaim(&payload(&wt, AGENT), &quiet()),
            Outcome::Reclaimed(_)
        ));
        assert!(!wt.join("target").exists());
    }

    #[test]
    fn find_cargo_locks_reaches_depth_three_and_no_further() {
        let tmp = tempfile::tempdir().unwrap();
        let t = tmp.path();
        for rel in [
            ".cargo-lock",
            "debug/.cargo-lock",
            "x86/release/.cargo-lock",
            "custom/.cargo-lock",
            "a/b/c/.cargo-lock",
        ] {
            let p = t.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        }
        let mut got: Vec<String> = find_cargo_locks(t, LOCK_SEARCH_DEPTH)
            .unwrap()
            .iter()
            .map(|p| p.strip_prefix(t).unwrap().display().to_string())
            .collect();
        got.sort();
        assert_eq!(
            got,
            [
                ".cargo-lock",
                "custom/.cargo-lock",
                "debug/.cargo-lock",
                "x86/release/.cargo-lock"
            ]
        );
    }

    #[test]
    fn target_that_is_a_regular_file_is_refused() {
        let (_t, wt) = fixture();
        std::fs::remove_dir_all(wt.join("target")).unwrap();
        std::fs::write(wt.join("target"), "not a dir").unwrap();
        let out = reclaim(&payload(&wt, AGENT), &quiet());
        assert!(
            refusal(&out).contains("symlink or not a directory"),
            "{out:?}"
        );
        assert!(wt.join("target").exists());
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let dest = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &dest);
            } else {
                std::fs::copy(entry.path(), dest).unwrap();
            }
        }
    }

    #[test]
    fn two_registrations_of_one_agent_worktree_are_refused() {
        // A second admin entry pointing at the same worktree path.
        let (_t, wt) = fixture();
        let pointer = std::fs::read_to_string(wt.join(".git")).unwrap();
        let admin_dir = PathBuf::from(pointer.trim().trim_start_matches("gitdir: "));
        let dup = admin_dir.parent().unwrap().join("dup-registration");
        copy_dir(&admin_dir, &dup);
        let out = reclaim(&payload(&wt, AGENT), &quiet());
        assert!(refusal(&out).contains("more than one worktree"), "{out:?}");
        assert!(wt.join("target").exists());
    }

    /// `fixture()` (root target kept) plus a cargo-shaped, ignored
    /// `x-repo/target` whose `x-repo/Cargo.toml` is in the worktree's index.
    fn nested_fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let (t, wt) = fixture();
        let nested = wt.join("x-repo/target");
        std::fs::create_dir_all(nested.join("debug")).unwrap();
        std::fs::write(nested.join("debug/blob"), "x").unwrap();
        std::fs::write(nested.join("CACHEDIR.TAG"), CARGO_TAG_BODY).unwrap();
        std::fs::write(wt.join("x-repo/.gitignore"), "/target/\n").unwrap();
        std::fs::write(wt.join("x-repo/Cargo.toml"), "[workspace]\n").unwrap();
        git(&wt, &["add", "x-repo/Cargo.toml"]);
        (t, wt, nested)
    }

    /// Counts cwd probes; answers `busy`.
    fn counting_probe<'a>(
        count: &'a std::cell::Cell<u32>,
        busy: &'a [u32],
    ) -> Seam<'a, Path, Result<Vec<u32>, ProbeError>> {
        Box::new(move |_| {
            count.set(count.get() + 1);
            Ok(busy.to_vec())
        })
    }

    #[test]
    fn cwd_answer_is_asked_again_after_each_delete() {
        let (_t, wt, nested) = nested_fixture();
        let count = std::cell::Cell::new(0);
        let mut s = quiet();
        s.cwd_probe = counting_probe(&count, &[]);
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(
            matches!(&out, Outcome::Several(v) if v.len() == 2),
            "{out:?}"
        );
        assert!(!wt.join("target").exists() && !nested.exists());
        assert_eq!(count.get(), 2, "one probe per delete");
    }

    #[test]
    fn cwd_answer_is_reused_while_nothing_has_been_deleted_and_each_refusal_names_its_path() {
        let (_t, wt, nested) = nested_fixture();
        let count = std::cell::Cell::new(0);
        let mut s = quiet();
        s.cwd_probe = counting_probe(&count, &[42]);
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert_eq!(count.get(), 1, "a busy answer is shared, not re-asked");
        let Outcome::Several(all) = &out else {
            panic!("expected two refusals, got {out:?}");
        };
        let lines: Vec<&str> = all.iter().map(refusal).collect();
        assert!(
            lines
                .iter()
                .any(|l| l.contains(&format!("leaving {}", wt.join("target").display()))),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains(&format!("leaving {}", nested.display()))),
            "{lines:?}"
        );
        assert!(wt.join("target").exists() && nested.exists());
    }

    #[test]
    fn a_remove_error_still_discards_the_cwd_answer() {
        let (_t, wt, nested) = nested_fixture();
        let count = std::cell::Cell::new(0);
        let mut s = quiet();
        s.cwd_probe = counting_probe(&count, &[]);
        s.remove = Box::new(|_| Err(io::Error::other("EBUSY")));
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(
            matches!(&out, Outcome::Several(v) if v.len() == 2 && v.iter().all(|o| matches!(o, Outcome::Failed(_)))),
            "{out:?}"
        );
        assert_eq!(count.get(), 2, "a failed delete changes things too");
        assert!(wt.join("target").exists() && nested.exists());
    }

    #[test]
    fn an_absolute_candidate_is_refused_and_the_directory_stays_intact() {
        // libgit2 loads an index entry `/x/Cargo.toml`; `root.join("/x/target")`
        // would discard the root. The directory below is tagged and ignorable
        // by every other guard's standards.
        let (_t, wt) = fixture();
        let outside = wt.parent().unwrap().join("outside-target");
        std::fs::create_dir_all(outside.join("debug")).unwrap();
        std::fs::write(outside.join("debug/blob"), "x").unwrap();
        std::fs::write(outside.join("CACHEDIR.TAG"), CARGO_TAG_BODY).unwrap();
        let out = reclaim_target(&wt, &outside, &[], &quiet(), &mut None);
        assert!(refusal(&out).contains("not a plain path"), "{out:?}");
        assert!(outside.join("debug/blob").exists());
        let dotdot = reclaim_target(
            &wt,
            Path::new("../outside-target"),
            &[],
            &quiet(),
            &mut None,
        );
        assert!(refusal(&dotdot).contains("not a plain path"), "{dotdot:?}");
        assert!(outside.join("debug/blob").exists());
    }

    #[test]
    fn the_guards_are_repeated_after_the_probes_and_catch_a_change_during_them() {
        // Both changes happen INSIDE the lock probe, after the first look.
        let (_t, wt, nested) = nested_fixture();
        let tag = nested.join("CACHEDIR.TAG");
        let calls = std::cell::Cell::new(0);
        let mut s = quiet();
        s.holders = Box::new(|_| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                // The nested candidate's probe: its tag vanishes.
                std::fs::remove_file(&tag).unwrap();
            }
            Ok(Vec::new())
        });
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(!wt.join("target").exists(), "the first candidate is fine");
        assert!(nested.join("debug/blob").exists(), "{out:?}");
        assert!(
            format!("{out:?}").contains("x-repo/target/ is not a cargo cache dir"),
            "{out:?}"
        );

        // A parent swapped for a link during the probe.
        let (_t, wt, nested) = nested_fixture();
        let real = wt.join("x-repo");
        let moved = wt.parent().unwrap().join("moved-x-repo");
        let calls = std::cell::Cell::new(0);
        let mut s = quiet();
        s.holders = Box::new(|_| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                std::fs::rename(&real, &moved).unwrap();
                std::os::unix::fs::symlink(&moved, &real).unwrap();
            }
            Ok(Vec::new())
        });
        let out = reclaim(&payload(&wt, AGENT), &s);
        assert!(moved.join("target/debug/blob").exists(), "{out:?}");
        assert!(format!("{out:?}").contains("resolves elsewhere"), "{out:?}");
        assert!(nested.exists());
    }

    #[test]
    fn a_symlinked_parent_resolves_elsewhere_and_the_destination_is_untouched() {
        // Git never tracks THROUGH a link, but a tracked directory can be
        // replaced by one after the index was written (the integration test
        // does exactly that); the guard is for any candidate whose PARENT is a
        // link, however it got named.
        let (_t, wt) = fixture();
        let elsewhere = wt.parent().unwrap().join("elsewhere");
        std::fs::create_dir_all(elsewhere.join("target")).unwrap();
        std::fs::write(elsewhere.join("target/CACHEDIR.TAG"), CARGO_TAG_BODY).unwrap();
        std::fs::write(elsewhere.join("target/blob"), "x").unwrap();
        std::os::unix::fs::symlink(&elsewhere, wt.join("link")).unwrap();
        let out = reclaim_target(&wt, Path::new("link/target"), &[], &quiet(), &mut None);
        assert!(refusal(&out).contains("resolves elsewhere"), "{out:?}");
        assert!(elsewhere.join("target/blob").exists());
    }

    #[test]
    fn a_target_holding_a_dot_git_entry_is_refused() {
        let (_t, wt) = fixture();
        std::fs::write(wt.join("target/.git"), "gitdir: /elsewhere\n").unwrap();
        let out = reclaim(&payload(&wt, AGENT), &quiet());
        assert!(refusal(&out).contains(".git entry"), "{out:?}");
        assert!(wt.join("target/debug/blob").exists());
    }

    #[test]
    fn a_target_containing_a_linked_worktree_is_refused() {
        let (_t, wt) = fixture();
        let inside = wt.join("target/checkout");
        let out = reclaim_target(&wt, Path::new("target"), &[inside], &quiet(), &mut None);
        assert!(refusal(&out).contains("linked worktree"), "{out:?}");
        assert!(wt.join("target/debug/blob").exists());
    }

    #[test]
    fn a_tag_that_exists_but_cannot_be_trusted_is_a_notice() {
        let tag_problem = |prepare: &dyn Fn(&Path)| {
            let (_t, wt) = fixture();
            let tag = wt.join("target/CACHEDIR.TAG");
            std::fs::remove_file(&tag).unwrap();
            prepare(&tag);
            let started = Instant::now();
            let out = reclaim(&payload(&wt, AGENT), &quiet());
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "blocked on the tag"
            );
            assert!(wt.join("target/debug/blob").exists());
            refusal(&out).to_owned()
        };
        // A symlinked tag, even to a valid one.
        let msg = tag_problem(&|tag| {
            let real = tag.parent().unwrap().join("real-tag");
            std::fs::write(&real, CARGO_TAG_BODY).unwrap();
            std::os::unix::fs::symlink(&real, tag).unwrap();
        });
        assert!(
            msg.contains("cannot be trusted") && msg.contains("not a regular file"),
            "{msg}"
        );
        // A FIFO: `open` on it would block until a writer appears.
        let msg = tag_problem(&|tag| {
            let made = Cmd::new("mkfifo").arg(tag).status().unwrap();
            assert!(made.success());
        });
        assert!(msg.contains("not a regular file"), "{msg}");
        // A regular file that cannot be read.
        let msg = tag_problem(&|tag| {
            std::fs::write(tag, CARGO_TAG_BODY).unwrap();
            std::fs::set_permissions(tag, std::os::unix::fs::PermissionsExt::from_mode(0o000))
                .unwrap();
        });
        assert!(
            msg.contains("cannot be trusted") && msg.contains("could not open"),
            "{msg}"
        );
    }

    #[test]
    fn worktree_under_dot_claude_but_not_worktrees_is_silent() {
        // The `worktrees` parent half of the harness-dir test: the same
        // `agent-<id>` name one level over must not match.
        let (_t, wt) = fixture();
        let repo = wt
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        git(
            &repo,
            &["worktree", "remove", "--force", wt.to_str().unwrap()],
        );
        let other = repo.join(".claude/other").join(format!("agent-{AGENT}"));
        git(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "b-other",
                other.to_str().unwrap(),
            ],
        );
        let other = std::fs::canonicalize(other).unwrap();
        std::fs::create_dir_all(other.join("target")).unwrap();
        std::fs::write(other.join("target/CACHEDIR.TAG"), CARGO_TAG_BODY).unwrap();
        let out = reclaim(&payload(&other, AGENT), &quiet());
        assert_eq!(out, Outcome::Skip);
        assert!(other.join("target").exists());
    }

    // ─── R21 (#4404): the cwd listing must prove it can see this root ───

    /// A canonical directory `name` inside a fresh temp directory.
    fn root_named(name: &str) -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap().join(name);
        std::fs::create_dir(&root).unwrap();
        (tmp, root)
    }

    /// `cwd_holders` against a `lsof` shim running `body`.
    fn holders_listing(root: &Path, body: &str) -> Result<Vec<u32>, ProbeError> {
        let shims = tempfile::tempdir().map_err(|e| ProbeError(e.to_string()))?;
        let tools = Tools {
            lsof: shim(shims.path(), "lsof", body),
            ..Tools::default()
        };
        cwd_holders(&tools, root, &Budget::new(Duration::from_secs(30)))
    }

    const OWN_RECORD: &str = r#"printf 'p%s\nR%s\nn%s\n' "$$" "$PPID" "$(pwd -P)""#;

    /// The child's cwd is `root` and `run_bounded` returns the child's PID: the
    /// two facts limbs (a) and (c) compare a listing against.
    #[test]
    fn run_bounded_starts_the_child_in_the_cwd_and_returns_its_pid() {
        let (_t, root) = root_named("here");
        let shims = tempfile::tempdir().unwrap();
        let program = shim(shims.path(), "who", r#"pwd -P; echo $$"#);
        let got = run_bounded(
            &program,
            &[],
            Some(&root),
            &Budget::new(Duration::from_secs(30)),
        )
        .unwrap();
        let mut lines = got.stdout.lines();
        assert_eq!(lines.next(), Some(root.to_str().unwrap()));
        assert_eq!(lines.next(), Some(got.pid.to_string().as_str()));
    }

    /// Limbs (a), (b), (c) each fail alone with their own text, in order; the
    /// control that meets all three is a clean, empty answer.
    #[test]
    fn each_limb_of_the_own_record_check_fails_with_its_own_text() {
        let (_t, root) = root_named("plain");
        let a = holders_listing(&root, r"printf 'p1\nR1\nn/elsewhere\n'").unwrap_err();
        assert_eq!(a.0, "lsof's listing holds no record of itself");
        // The true limb (a) shape: another process, right parent, right path.
        let a_only =
            holders_listing(&root, r#"printf 'p1\nR%s\nn%s\n' "$PPID" "$(pwd -P)""#).unwrap_err();
        assert_eq!(a_only.0, "lsof's listing holds no record of itself");
        let b = holders_listing(&root, r#"printf 'p%s\nR1\nn%s\n' "$$" "$(pwd -P)""#).unwrap_err();
        assert_eq!(b.0, "lsof's own record names another parent");
        let c =
            holders_listing(&root, r#"printf 'p%s\nR%s\nn/elsewhere\n' "$$" "$PPID""#).unwrap_err();
        assert_eq!(c.0, "lsof's own record does not name this root");
        assert_eq!(
            holders_listing(&root, OWN_RECORD).unwrap(),
            Vec::<u32>::new()
        );
    }

    /// A record of the child that is also a holder under the root by another
    /// process: the other process is reported, the child never is.
    #[test]
    fn a_holder_beside_the_own_record_is_reported_and_the_own_record_is_not() {
        let (_t, root) = root_named("plain");
        let body = format!(r#"{OWN_RECORD}; printf 'p%s\nR1\nn%s\n' 4000000 "$(pwd -P)/sub""#);
        assert_eq!(holders_listing(&root, &body).unwrap(), vec![4_000_000]);
    }

    /// Linux `lsof` forks a helper that inherits its cwd, the root: a child of
    /// the `lsof` process (the shim's `$$`) is part of the probe, not a holder.
    /// The records are printed by the shim, so this runs on any system.
    #[test]
    fn a_child_of_the_lsof_process_is_not_a_holder() {
        let (_t, root) = root_named("plain");
        let body = format!(r#"{OWN_RECORD}; printf 'p4000001\nR%s\nn%s\n' "$$" "$(pwd -P)""#);
        assert_eq!(holders_listing(&root, &body).unwrap(), Vec::<u32>::new());
    }

    /// Beside that helper, every holder that is not `lsof`'s own child is still
    /// reported: another parent, no parent listed, and the helper's own child.
    #[test]
    fn a_holder_that_is_not_a_child_of_lsof_is_reported_beside_its_helper() {
        let (_t, root) = root_named("plain");
        let body = format!(
            r#"{OWN_RECORD}
d="$(pwd -P)"
printf 'p4000001\nR%s\nn%s\n' "$$" "$d"
printf 'p4000002\nR1\nn%s\n' "$d"
printf 'p4000003\nn%s\n' "$d"
printf 'p4000004\nR4000001\nn%s\n' "$d""#
        );
        assert_eq!(
            holders_listing(&root, &body).unwrap(),
            vec![4_000_002, 4_000_003, 4_000_004]
        );
    }

    /// The error holds no raw `lsof` output and no path.
    #[test]
    fn the_limb_errors_hold_neither_the_listing_nor_the_root() {
        let (_t, root) = root_named("zq-unique-root");
        let noisy = r#"printf 'p1\nR1\nn/zq-secret-listing\n'"#;
        for body in [noisy, r#"printf 'p%s\nR1\nn/zq-secret-listing\n' "$$""#] {
            let err = holders_listing(&root, body).unwrap_err();
            assert!(!err.0.contains("zq"), "{}", err.0);
            assert!(!err.0.contains('/'), "{}", err.0);
        }
    }

    /// A root holding a non-ASCII byte adds the locale hint to the limb that
    /// names the root; a plain root, and a limb that is not about the path, do
    /// not carry it.
    #[test]
    fn a_non_ascii_root_adds_the_utf8_locale_hint_to_limb_c_only() {
        let hint = "outside a UTF-8 locale lsof rewrites this path: set a UTF-8 LC_ALL";
        let (_t, cafe) = root_named("caf\u{e9}");
        let c =
            holders_listing(&cafe, r#"printf 'p%s\nR%s\nn/elsewhere\n' "$$" "$PPID""#).unwrap_err();
        assert!(c.0.contains(hint), "{}", c.0);
        assert!(c.0.starts_with("lsof's own record does not name this root"));
        let a = holders_listing(&cafe, r"printf 'p1\nR1\nn/elsewhere\n'").unwrap_err();
        assert!(!a.0.contains(hint), "{}", a.0);
        let (_t, plain) = root_named("plain");
        let c = holders_listing(&plain, r#"printf 'p%s\nR%s\nn/elsewhere\n' "$$" "$PPID""#)
            .unwrap_err();
        assert!(!c.0.contains(hint), "{}", c.0);
    }

    /// A process with its cwd in a directory, killed on drop. Started by a
    /// shell that exits, so it is reparented: the probe excludes this test
    /// process's descendants, and a plain child would never be a holder.
    struct Sleeper(u32);

    impl Sleeper {
        fn in_dir(dir: &Path) -> Self {
            let out = Command::new("sh")
                .args(["-c", "sleep 60 >/dev/null 2>&1 </dev/null & echo $!"])
                .current_dir(dir)
                .output()
                .unwrap();
            let pid = String::from_utf8(out.stdout)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            Self(pid)
        }
    }

    impl Drop for Sleeper {
        fn drop(&mut self) {
            if let Ok(pid) = i32::try_from(self.0) {
                // SAFETY: SIGKILL to the PID this guard started; no memory is touched.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
        }
    }

    /// Real `lsof`, a plain root: a live process with its cwd in the root is
    /// found, and with none the answer is empty. The second half is the
    /// positive control for the rows below that expect a refusal.
    #[test]
    fn real_lsof_finds_a_holder_in_a_plain_root_and_answers_empty_without_one() {
        let (_t, root) = root_named("plain");
        let tools = Tools::default();
        let budget = Budget::new(Duration::from_secs(30));
        assert_eq!(
            cwd_holders(&tools, &root, &budget).unwrap(),
            Vec::<u32>::new()
        );
        let sleeper = Sleeper::in_dir(&root);
        let found = cwd_holders(&tools, &root, &Budget::new(Duration::from_secs(30))).unwrap();
        assert_eq!(found, vec![sleeper.0]);
    }

    /// Real `lsof`, a root whose name holds ESC, which `lsof` prints as `^[`:
    /// the listing never names the root, so the answer is an error and never
    /// "nobody" (the measured hole: a live process there was missed).
    #[test]
    fn real_lsof_on_a_root_it_prints_differently_is_an_error_with_a_holder_inside() {
        let (_t, root) = root_named("zq\u{1b}x");
        let _sleeper = Sleeper::in_dir(&root);
        let got = cwd_holders(
            &Tools::default(),
            &root,
            &Budget::new(Duration::from_secs(30)),
        );
        let err = got.expect_err("an unnameable root must not read as no holder");
        assert_eq!(err.0, "lsof's own record does not name this root");
        assert!(!err.0.contains("zq"), "{}", err.0);
    }

    /// The probe `puck home delete` uses: ancestors count as holders.
    fn real_keeping_ancestors(root: &Path) -> Result<Vec<u32>, ProbeError> {
        cwd_holders_keeping_ancestors(
            &Tools::default(),
            root,
            &Budget::new(Duration::from_secs(30)),
        )
    }

    /// R21, real `lsof`, through `cwd_holders_keeping_ancestors`: a backslash
    /// in the root is printed as an escape, so the listing does not name it.
    #[test]
    fn real_lsof_on_a_root_with_a_backslash_is_an_error() {
        let (_t, root) = root_named("a\\b");
        let err = real_keeping_ancestors(&root).expect_err("a backslash root is unnameable");
        assert_eq!(err.0, "lsof's own record does not name this root");
    }

    /// R21: `lsof` prints a cwd's real path, so a root that is a link to a
    /// directory is not named by the listing and is an error.
    #[test]
    fn real_lsof_on_a_root_that_is_a_link_is_an_error() {
        let (tmp, plain) = root_named("plain");
        let link = plain.parent().unwrap().join("link");
        std::os::unix::fs::symlink(&plain, &link).unwrap();
        let _holder = Sleeper::in_dir(&plain);
        let err = real_keeping_ancestors(&link).expect_err("a link root is unnameable");
        assert_eq!(err.0, "lsof's own record does not name this root");
        drop(tmp);
    }

    /// R21: an ESC in a directory BELOW a plain root does not hide the holder:
    /// the listing's escaped path still starts with the root, so the holder is
    /// named. The reverse of the ESC-root row: the control that the check
    /// refuses only what it cannot see.
    #[test]
    fn real_lsof_names_a_holder_in_a_directory_below_the_root_holding_esc() {
        let (_t, plain) = root_named("plain");
        let below = plain.join("a \u{1b} b");
        std::fs::create_dir(&below).unwrap();
        let holder = Sleeper::in_dir(&below);
        assert_eq!(real_keeping_ancestors(&plain).unwrap(), vec![holder.0]);
    }

    /// A `p` line that is not a PID opens no record, so the `R` and `n` lines
    /// after it are dropped rather than credited to the record before it.
    #[test]
    fn a_p_line_that_is_not_a_pid_opens_no_record() {
        let records = parse_cwd_records("pabc\nR1\nn/x\np5\nR1\nn/y\n");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].pid, 5);
        assert_eq!(records[0].ppid, Some(1));
        assert_eq!(records[0].paths, vec!["/y".to_string()]);
    }

    /// The probe `PATH` keeps absolute entries only: an empty entry or a
    /// relative one resolves a bare tool name in the working directory.
    #[test]
    fn the_probe_path_keeps_absolute_entries_and_appends_the_fallback() {
        let got = search_path_from(OsStr::new(":.:bin:/opt/x::/usr/local/bin"));
        let want = format!("/opt/x:/usr/local/bin:{FALLBACK_PATH}");
        assert_eq!(got, OsString::from(want));
        assert_eq!(
            search_path_from(OsStr::new("")),
            OsString::from(FALLBACK_PATH)
        );
    }

    /// A working directory that cannot be entered is not reported as the
    /// program being missing; a missing program in a good directory still is.
    #[test]
    fn a_failed_chdir_is_not_read_as_a_missing_program() {
        let (_t, root) = root_named("plain");
        let budget = Budget::new(Duration::from_secs(30));
        let gone = root.join("not-there");
        let err = run_bounded(OsStr::new("true"), &[], Some(&gone), &budget)
            .err()
            .expect("a missing cwd must fail");
        assert!(
            err.0.contains("working directory cannot be entered"),
            "{}",
            err.0
        );
        assert!(!err.0.contains("not-there"), "{}", err.0);
        let err = run_bounded(OsStr::new("/no/such/program"), &[], Some(&root), &budget)
            .err()
            .expect("a missing program must fail");
        assert!(!err.0.contains("working directory"), "{}", err.0);
    }
}
