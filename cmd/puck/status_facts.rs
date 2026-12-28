//! The measurements behind `puck status` (#4183), as typed values. The spec is
//! `docs/specs/2026-11-03-puck-status.md`; `status.rs` holds the arguments and the
//! rendering. Nothing here prints, and nothing here writes: a fact either comes back as
//! a value or as an [`Unmeasured`], which claims nothing (D-3).
//!
//! Shaped to lift into a crate (R2, LD-1): no clap, no stdout, no process exit. The
//! siblings it reaches are `retro_brain` (the tracker door), `retro_types` (the one
//! sanitizer and `short`) and `home` (`parse_lock_pid` and `SystemLiveness`, called, not
//! moved).
//!
//! Read-only (R1). git is read through libgit2 with `update_index(false)`, so no index is
//! refreshed and no `index.lock` is taken; the registration files are read, never opened
//! for write.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::NaiveDate;
use merge_core::MergeError;
use merge_core::cleanup;
use merge_core::refs;
use merge_core::support::dirty_count;
use merge_core::worktree::{self, HeadState, Location, ResolvedWorktree};
use serde_json::Value;

use crate::home::{Liveness as _, SystemLiveness, parse_lock_pid};
use crate::retro_brain::{Brain, Carrier, ProgressTask};
use crate::retro_types::{Refusal, flatten, short};

/// The plugin's name, from the manifest `build.rs` read.
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
/// The marketplace the plugin installs from (`justfile`'s `marketplace`, `CLAUDE.md`).
const MARKETPLACE: &str = "mnemra";
/// Upper bound on concurrent tree workers. Measured 2026-11-03 (spec FACT-2): 8 processes
/// took the 54 predicates from 11.29 s to 2.39 s. A bound, not a test-visible count (LD-3).
const MAX_WORKERS: usize = 8;

/// A fact that could not be measured: it claims nothing. `reason` is one of the closed
/// ids in the spec's Data Model; `detail` is free, already one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmeasured {
    pub reason: &'static str,
    pub detail: String,
}

impl Unmeasured {
    /// An unmeasured fact with `detail` flattened to one line.
    pub fn new(reason: &'static str, detail: impl AsRef<str>) -> Self {
        Self {
            reason,
            detail: flatten(detail.as_ref()),
        }
    }

    /// `merge-core`'s own id: one definition of each reason.
    pub fn from_merge(e: &MergeError) -> Self {
        Self::new(e.reason_id(), e.to_string())
    }

    /// A tracker-door refusal, under its own id.
    pub fn from_refusal(r: &Refusal) -> Self {
        Self::new(r.id, &r.message)
    }
}

// ─── the repository ──────────────────────────────────────────────────────────

/// The primary checkout, reached from any cwd inside the repository.
pub struct Primary {
    pub repo: git2::Repository,
    /// The primary's directory name: the header's `<repo>`.
    pub dir_name: String,
}

/// Opens the primary checkout from `cwd`, whether `cwd` is in it or in a linked tree.
pub fn open_primary(cwd: &Path) -> Result<Primary, Unmeasured> {
    let found = git2::Repository::discover(cwd).map_err(|_not_a_repo| {
        Unmeasured::from_merge(&MergeError::NotARepository {
            path: cwd.to_path_buf(),
        })
    })?;
    let common = found.commondir().to_path_buf();
    let repo = git2::Repository::open(&common).map_err(|e| {
        Unmeasured::new(
            "operational-failure",
            format!("opening the primary checkout at {}: {e}", common.display()),
        )
    })?;
    let workdir = repo.workdir().ok_or_else(|| {
        Unmeasured::new(
            "operational-failure",
            "the repository has no working directory",
        )
    })?;
    let dir_name = workdir
        .file_name()
        .map_or_else(|| "?".to_owned(), |n| flatten(&n.to_string_lossy()));
    Ok(Primary { repo, dir_name })
}

/// R5's `main` line: the `main` ref, and the primary's own HEAD and dirt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainFact {
    pub sha7: String,
    /// The branch the primary's HEAD names, or `detached`.
    pub branch: String,
    pub dirty: usize,
}

pub const DETACHED: &str = "detached";
pub const TRUNK: &str = "main";

/// The `main` line's facts. Dirt is counted by [`main_dirty`], which reads what libgit2
/// would drop.
pub fn main_fact(primary: &git2::Repository) -> Result<MainFact, Unmeasured> {
    let trunk = refs::resolve_trunk(primary).map_err(|e| Unmeasured::from_merge(&e))?;
    let head = primary.find_reference("HEAD").map_err(|e| {
        Unmeasured::new(
            "operational-failure",
            format!("reading the primary's HEAD: {e}"),
        )
    })?;
    let target = head.symbolic_target().map_err(|e| {
        Unmeasured::new(
            "operational-failure",
            format!("reading the primary's HEAD target: {e}"),
        )
    })?;
    let branch = target.map_or_else(
        || DETACHED.to_owned(),
        |t| flatten(t.strip_prefix("refs/heads/").unwrap_or(t)),
    );
    let dirty = main_dirty(primary)?;
    Ok(MainFact {
        sha7: short(&trunk.target().to_string()),
        branch,
        dirty,
    })
}

/// The primary's dirt for the `main` line, which claims `clean`: `dirty_count`'s count
/// with unreadable entries included, plus a walk of every non-ignored directory. libgit2
/// treats an untracked directory it cannot read as absent, so a count alone can call a
/// dirty tree clean; any directory that cannot be read is `UNMEASURED` instead. Kept
/// apart from `dirty_count`, whose behaviour `land` relies on. Assume-unchanged and
/// skip-worktree entries are not looked for (the spec names them as not seen).
fn main_dirty(repo: &git2::Repository) -> Result<usize, Unmeasured> {
    let fail = |what: &str, e: &dyn std::fmt::Display| {
        Unmeasured::new("operational-failure", format!("{what}: {e}"))
    };
    let mut opts = git2::StatusOptions::new();
    opts.include_untracked(true)
        .include_ignored(false)
        .include_unreadable(true)
        .recurse_untracked_dirs(true);
    let count = merge_core::support::statuses(repo, &mut opts)
        .map_err(|e| fail("reading the primary's status", &e))?
        .len();
    let root = repo.workdir().ok_or_else(|| {
        fail(
            "reading the primary's working directory",
            &"bare repository",
        )
    })?;
    walk_readable(repo, root, root)?;
    Ok(count)
}

fn walk_readable(repo: &git2::Repository, root: &Path, dir: &Path) -> Result<(), Unmeasured> {
    let fail = |path: &Path, e: &std::io::Error| {
        Unmeasured::new(
            "operational-failure",
            format!("cannot read {}: {e}", path.display()),
        )
    };
    for entry in std::fs::read_dir(dir).map_err(|e| fail(dir, &e))? {
        let entry = entry.map_err(|e| fail(dir, &e))?;
        let path = entry.path();
        if entry.file_name() == ".git" {
            continue;
        }
        // A symlink is not followed: `file_type` does not resolve it.
        if !entry.file_type().map_err(|e| fail(&path, &e))?.is_dir() {
            continue;
        }
        let rel = path.strip_prefix(root).unwrap_or(&path);
        let ignored = repo.status_should_ignore(rel).map_err(|e| {
            Unmeasured::new(
                "operational-failure",
                format!("asking whether {} is ignored: {e}", path.display()),
            )
        })?;
        if !ignored {
            walk_readable(repo, root, &path)?;
        }
    }
    Ok(())
}

// ─── trees ───────────────────────────────────────────────────────────────────

/// Whether a tree's work is on `main`, by the verdict `puck merge` uses (R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Landed,
    /// `k` of `f` entries are not on `main`; both count uncommitted entries.
    Unlanded {
        k: usize,
        f: usize,
    },
}

/// `<registration>/locked`, read without ever blocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    None,
    Live(i32),
    Dead(i32),
    /// Locked, but the reason names no PID.
    Unknown,
}

/// A tree's tip commit: the committer's epoch seconds and the subject, sanitized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    pub committed: i64,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub name: String,
    pub verdict: Verdict,
    pub dirty: usize,
    pub lock: Lock,
    /// `None`: the tree has no commit yet.
    pub tip: Option<Tip>,
}

/// One tree's outcome; a failure here leaves the other trees intact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeFact {
    Measured(Tree),
    Unmeasured { name: String, why: Unmeasured },
}

/// Every linked tree, in registration-name order. The enumeration is
/// `worktree::registered_names`, the one that refuses a registration libgit2 drops; its
/// refusal is the whole answer (R4). Trees are read by concurrent workers, each with its
/// own `git2::Repository` (a handle is not `Sync`).
pub fn trees(primary: &git2::Repository) -> Result<Vec<TreeFact>, Unmeasured> {
    let names = worktree::registered_names(primary).map_err(|e| Unmeasured::from_merge(&e))?;
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let common = primary.commondir().to_path_buf();
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(MAX_WORKERS)
        .min(names.len());
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, TreeFact)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| scope.spawn(|| work(&common, &names, &next)))
            .collect();
        let mut all = Vec::with_capacity(names.len());
        for h in handles {
            match h.join() {
                Ok(part) => all.extend(part),
                // A tree's own panic is caught in `work`; one that gets here is the
                // worker's loop itself, a defect, not a measurement: re-raise it.
                Err(payload) => std::panic::resume_unwind(payload),
            }
        }
        all
    });
    done.sort_by_key(|(i, _)| *i);
    Ok(done.into_iter().map(|(_, f)| f).collect())
}

fn work(common: &Path, names: &[String], next: &AtomicUsize) -> Vec<(usize, TreeFact)> {
    let repo = git2::Repository::open(common).map_err(|e| {
        Unmeasured::new(
            "operational-failure",
            format!("opening {} for a tree worker: {e}", common.display()),
        )
    });
    let mut out = Vec::new();
    loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(name) = names.get(i) else { break };
        let fact = match &repo {
            Ok(r) => match isolate(name, || measure(r, name)) {
                Ok(t) => TreeFact::Measured(t),
                Err(why) => TreeFact::Unmeasured {
                    name: name.clone(),
                    why,
                },
            },
            Err(why) => TreeFact::Unmeasured {
                name: name.clone(),
                why: why.clone(),
            },
        };
        out.push((i, fact));
    }
    out
}

fn measure(repo: &git2::Repository, name: &str) -> Result<Tree, Unmeasured> {
    let wt = repo.find_worktree(name).map_err(|e| {
        Unmeasured::new(
            "operational-failure",
            format!("opening worktree '{name}': {e}"),
        )
    })?;
    // `resolve` first: a gone directory is `worktree-not-found` whatever its branch's
    // ancestry says, never `landed` (R4).
    let resolved = worktree::resolve(repo, wt.path()).map_err(|e| Unmeasured::from_merge(&e))?;
    let lock = read_lock(&resolved)?;
    let verdict = verdict(repo, &resolved)?;
    let tree_repo = git2::Repository::open(resolved.path()).map_err(|e| {
        Unmeasured::new(
            "operational-failure",
            format!("opening {}: {e}", resolved.path().display()),
        )
    })?;
    let dirty = dirty_count(&tree_repo).map_err(|e| Unmeasured::from_merge(&e))?;
    let tip = tip(repo, &resolved)?;
    Ok(Tree {
        name: name.to_owned(),
        verdict,
        dirty,
        lock,
        tip,
    })
}

/// A symbolic HEAD whose ref exists asks `cleanup::predicate` (the `delete-branch`
/// verdict); any other tree asks `worktree_predicate` (the `delete-worktree` one).
fn verdict(repo: &git2::Repository, resolved: &ResolvedWorktree) -> Result<Verdict, Unmeasured> {
    let outcome = match (resolved.head(), resolved.head_branch()) {
        (HeadState::Symbolic { exists: true }, Some(branch)) => {
            // `predicate` finds its tree by BRANCH, so with two trees on one branch the
            // later one would be given the earlier one's verdict. The tree it will
            // examine must be this one before it runs (a landed AND an unlanded answer
            // both describe that tree), and the receipt must agree after.
            holder_is_this_tree(repo, resolved, branch)?;
            cleanup::predicate(repo, branch)
                .map(|receipt| receipt.worktree().map(Path::to_path_buf))
        }
        _ => cleanup::worktree_predicate(repo, resolved.clone())
            .map(|receipt| Some(receipt.path().to_path_buf())),
    };
    match outcome {
        Ok(examined) => {
            if examined.as_deref().map(canonical) != Some(canonical(resolved.path())) {
                return Err(Unmeasured::new(
                    "operational-failure",
                    format!(
                        "the verdict examined {}, not {}",
                        examined
                            .as_deref()
                            .map_or_else(|| "no worktree".to_owned(), |p| p.display().to_string()),
                        resolved.path().display()
                    ),
                ));
            }
            Ok(Verdict::Landed)
        }
        Err(
            MergeError::BranchNotLanded { report, .. }
            | MergeError::WorktreeNotLanded { report, .. },
        ) => Ok(Verdict::Unlanded {
            k: report.entries.len(),
            f: report.total,
        }),
        Err(e) => Err(Unmeasured::from_merge(&e)),
    }
}

fn canonical(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// `worktree::locate` is what `cleanup::predicate` uses to find the tree it examines.
fn holder_is_this_tree(
    repo: &git2::Repository,
    resolved: &ResolvedWorktree,
    branch: &str,
) -> Result<(), Unmeasured> {
    let r = refs::resolve_branch(repo, branch).map_err(|e| Unmeasured::from_merge(&e))?;
    match worktree::locate(repo, &r).map_err(|e| Unmeasured::from_merge(&e))? {
        Location::Linked(p) if canonical(&p) == canonical(resolved.path()) => Ok(()),
        Location::Linked(p) => Err(Unmeasured::new(
            "operational-failure",
            format!(
                "branch '{branch}' is checked out in {} as well; the verdict would describe that tree",
                p.display()
            ),
        )),
        Location::Primary | Location::None => Err(Unmeasured::new(
            "operational-failure",
            format!(
                "branch '{branch}' is not found checked out in {}",
                resolved.path().display()
            ),
        )),
    }
}

/// Runs one tree's measurement so a panic inside it (merge-core's `DiffFile::mode`
/// panics on a file mode it does not know) becomes that tree's `UNMEASURED` and leaves
/// the other trees, and the report, intact.
fn isolate<T>(
    name: &str,
    measure: impl FnOnce() -> Result<T, Unmeasured>,
) -> Result<T, Unmeasured> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(measure)).unwrap_or_else(|payload| {
        let why = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic with no message".to_owned());
        Err(Unmeasured::new(
            "operational-failure",
            format!("measuring '{name}' panicked: {why}"),
        ))
    })
}

/// `<registration>/locked` by lstat, then stat-must-be-regular, then read (R4): never
/// `Worktree::is_locked`, which panics on a non-UTF-8 reason, and never a `read` of a
/// FIFO, which blocks forever.
fn read_lock(resolved: &ResolvedWorktree) -> Result<Lock, Unmeasured> {
    let lock = resolved.registration().join("locked");
    // `git_cannot_read` is what `merge_core::worktree::lock_git_cannot_read`
    // answers for the same shape, set per arm: this read keeps its own shape
    // (`puck-status` R4, a FIFO must not hang a read-only report), so it cannot
    // call `read_lock_entry`. `#4571` moves it; a shape added here needs its
    // own answer, and the default below is the fail-closed `false` (inspect).
    let unreadable = |reason: String, permission_denied: bool, git_cannot_read: bool| {
        Unmeasured::from_merge(&MergeError::WorktreeLockUnreadable {
            path: resolved.path().to_path_buf(),
            lock: lock.clone(),
            reason,
            permission_denied,
            git_cannot_read,
        })
    };
    let denied = |e: &std::io::Error| e.kind() == std::io::ErrorKind::PermissionDenied;
    match std::fs::symlink_metadata(&lock) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Lock::None),
        Err(e) => return Err(unreadable(e.to_string(), denied(&e), denied(&e))),
        Ok(_) => {}
    }
    match std::fs::metadata(&lock) {
        // A link whose target is missing dangles; git fails on it.
        Err(e) => {
            let dangling = e.kind() == std::io::ErrorKind::NotFound;
            return Err(unreadable(
                e.to_string(),
                denied(&e),
                dangling || denied(&e),
            ));
        }
        // A FIFO or a directory: git hangs or fails on either.
        Ok(meta) if !meta.is_file() => {
            return Err(unreadable("not a regular file".to_owned(), false, true));
        }
        Ok(_) => {}
    }
    let bytes =
        std::fs::read(&lock).map_err(|e| unreadable(e.to_string(), denied(&e), denied(&e)))?;
    let reason = String::from_utf8_lossy(&bytes);
    Ok(match parse_lock_pid(&reason) {
        Some(pid) if SystemLiveness.pid_alive(pid) => Lock::Live(pid),
        Some(pid) => Lock::Dead(pid),
        None => Lock::Unknown,
    })
}

fn tip(repo: &git2::Repository, resolved: &ResolvedWorktree) -> Result<Option<Tip>, Unmeasured> {
    let fail = |e: git2::Error| {
        Unmeasured::new(
            "operational-failure",
            format!("reading the tip of '{}': {e}", resolved.name()),
        )
    };
    let commit = match (resolved.head(), resolved.head_branch()) {
        (HeadState::Detached(oid), _) => repo.find_commit(oid).map_err(fail)?,
        (HeadState::Symbolic { exists: true }, Some(branch)) => repo
            .find_reference(&format!("refs/heads/{branch}"))
            .and_then(|r| r.peel_to_commit())
            .map_err(fail)?,
        (HeadState::Symbolic { exists: false }, _) => return Ok(None),
        (HeadState::Symbolic { exists: true }, None) => {
            return Err(Unmeasured::new(
                "operational-failure",
                format!(
                    "'{}' has a symbolic HEAD that names no branch",
                    resolved.name()
                ),
            ));
        }
    };
    Ok(Some(Tip {
        committed: commit.committer().when().seconds(),
        subject: flatten(&String::from_utf8_lossy(
            commit.summary_bytes().unwrap_or(b""),
        )),
    }))
}

// ─── plugin ──────────────────────────────────────────────────────────────────

/// R6: where the CLI resolves versions, not where the source tree says.
pub struct PluginFact {
    pub activated: Result<String, Unmeasured>,
    pub deployed: Result<String, Unmeasured>,
}

fn read_json(path: &Path) -> Result<Value, Unmeasured> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        Unmeasured::new(
            "plugin-file-unreadable",
            format!("reading {}: {e}", path.display()),
        )
    })?;
    serde_json::from_str(&text).map_err(|e| {
        Unmeasured::new(
            "plugin-file-unreadable",
            format!("{} is not JSON: {e}", path.display()),
        )
    })
}

fn string_at<'a>(v: &'a Value, what: &str, path: &Path) -> Result<&'a str, Unmeasured> {
    v.as_str().ok_or_else(|| {
        Unmeasured::new(
            "plugin-file-unreadable",
            format!("{what} in {} is not a string", path.display()),
        )
    })
}

/// The activated and deployed plugin versions, each measured or `UNMEASURED` alone.
pub fn plugin(home: Option<&Path>) -> PluginFact {
    let Some(home) = home else {
        let why = Unmeasured::new("plugin-file-unreadable", "HOME is not set");
        return PluginFact {
            activated: Err(why.clone()),
            deployed: Err(why),
        };
    };
    let dir = home.join(".claude/plugins");
    PluginFact {
        activated: activated(&dir.join("installed_plugins.json")),
        deployed: deployed(&dir.join("known_marketplaces.json")),
    }
}

/// `.version` of the `scope == "user"` entry, as `scripts/activate_verify.py` selects it;
/// any count but one is `plugin-key-count`.
fn activated(path: &Path) -> Result<String, Unmeasured> {
    let data = read_json(path)?;
    let key = format!("{PLUGIN}@{MARKETPLACE}");
    let users: Vec<&Value> = data
        .get("plugins")
        .and_then(|p| p.get(&key))
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|e| e.get("scope").and_then(Value::as_str) == Some("user"))
                .collect()
        })
        .unwrap_or_default();
    let [entry] = users.as_slice() else {
        return Err(Unmeasured::new(
            "plugin-key-count",
            format!(
                "{} has {} scope=user entries for {key}, not one",
                path.display(),
                users.len()
            ),
        ));
    };
    let version = entry.get("version").unwrap_or(&Value::Null);
    string_at(version, "the user entry's version", path).map(flatten)
}

/// `version` in `<installLocation>/<source>/.claude-plugin/plugin.json`.
fn deployed(known: &Path) -> Result<String, Unmeasured> {
    let data = read_json(known)?;
    let location = data
        .get(MARKETPLACE)
        .and_then(|m| m.get("installLocation"))
        .unwrap_or(&Value::Null);
    let location = PathBuf::from(string_at(location, "installLocation", known)?);
    let market = location.join(".claude-plugin/marketplace.json");
    let manifest = read_json(&market)?;
    let source = manifest
        .get("plugins")
        .and_then(Value::as_array)
        .and_then(|ps| {
            ps.iter()
                .find(|p| p.get("name").and_then(Value::as_str) == Some(PLUGIN))
        })
        .and_then(|p| p.get("source"))
        .unwrap_or(&Value::Null);
    let source = Path::new(string_at(source, "the plugin's source", &market)?);
    // The source is a path under the location; one that escapes it is not a layout this
    // reads.
    if source.components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::RootDir
        )
    }) {
        return Err(Unmeasured::new(
            "plugin-file-unreadable",
            format!(
                "the source in {} leaves the install location",
                market.display()
            ),
        ));
    }
    let plugin_json = location.join(source).join(".claude-plugin/plugin.json");
    let data = read_json(&plugin_json)?;
    let version = data.get("version").unwrap_or(&Value::Null);
    string_at(version, "version", &plugin_json).map(flatten)
}

// ─── tracker and carrier ─────────────────────────────────────────────────────

/// R7's tasks: this root's `in_progress` tasks newest first, and how many have no repo.
pub struct TasksFact {
    pub here: Vec<ProgressTask>,
    pub no_repo: usize,
}

/// This root's `in_progress` tasks (newest `updated_at` first, then id), and the count of
/// null-repo tasks from a second, unfiltered read.
pub fn tasks(brain: &Brain, repo: &str) -> Result<TasksFact, Unmeasured> {
    let mut here = brain
        .tasks_in_progress(Some(repo))
        .map_err(|r| Unmeasured::from_refusal(&r))?;
    let all = brain
        .tasks_in_progress(None)
        .map_err(|r| Unmeasured::from_refusal(&r))?;
    here.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
    Ok(TasksFact {
        here,
        no_repo: all.iter().filter(|t| t.repo.is_none()).count(),
    })
}

/// R7's `next`: inherited from the newest carrier, not measured here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextFact {
    NoCarrier {
        repo: String,
        name: String,
    },
    Line {
        /// Parsed, so it prints through the format and not as the tracker sent it.
        date: NaiveDate,
        sequence: u64,
        age_days: i64,
        text: String,
    },
}

const NEXT_HEADING: &str = "NEXT ACTION";

/// The `next` fact from the newest carrier (`None`: the root has none). `today` is the
/// local calendar date: carrier dates are the local date `stash_format.py` stamps.
pub fn next(
    carrier: Option<Carrier>,
    repo: &str,
    name: &str,
    today: NaiveDate,
) -> Result<NextFact, Unmeasured> {
    let Some(c) = carrier else {
        return Ok(NextFact::NoCarrier {
            repo: flatten(repo),
            name: flatten(name),
        });
    };
    let text = first_line_under(&c.body, NEXT_HEADING).ok_or_else(|| {
        Unmeasured::new(
            "section-missing",
            format!("the carrier has no non-empty line under `## {NEXT_HEADING}`"),
        )
    })?;
    let date = NaiveDate::parse_from_str(&c.date, "%Y-%m-%d").map_err(|e| {
        Unmeasured::new(
            "brain-bad-json",
            format!("brain carrier get: date `{}`: {e}", flatten(&c.date)),
        )
    })?;
    Ok(NextFact::Line {
        date,
        sequence: c.sequence,
        // Whole days, clamped like a tree's age: a carrier dated after `today` is 0d.
        age_days: (today - date).num_days().max(0),
        text,
    })
}

/// A second copy of the heading rule in `plugin-public/scripts/stash_format.py`
/// (`^##\s+name\s*$`); the `section-missing` refusal makes drift loud (D-1).
fn is_heading(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("##")?;
    rest.starts_with(char::is_whitespace).then(|| rest.trim())
}

fn first_line_under(body: &str, heading: &str) -> Option<String> {
    let mut lines = body.lines();
    lines.find(|l| is_heading(l) == Some(heading))?;
    lines
        .take_while(|l| is_heading(l).is_none())
        .map(flatten)
        .find(|l| !l.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_in_one_measurement_is_that_trees_unmeasured() {
        let boom: Result<(), Unmeasured> = isolate("t", || panic!("unknown mode 100600"));
        let why = boom.unwrap_err();
        assert_eq!(why.reason, "operational-failure");
        assert!(
            why.detail.contains("'t' panicked: unknown mode 100600"),
            "{why:?}"
        );
        assert_eq!(isolate("t", || Ok::<_, Unmeasured>(7)), Ok(7));
    }

    #[test]
    fn first_line_under_stops_at_the_next_heading() {
        let body = "# t\n\n## NEXT ACTION\n\n\nreal\nmore\n\n## OTHER\nx\n";
        assert_eq!(
            first_line_under(body, "NEXT ACTION").as_deref(),
            Some("real")
        );
        assert_eq!(
            first_line_under("## NEXT ACTION\n\n## OTHER\nx\n", "NEXT ACTION"),
            None
        );
        assert_eq!(
            first_line_under("### NEXT ACTION\nx\n", "NEXT ACTION"),
            None
        );
    }
}
