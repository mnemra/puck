//! R45 — the content-landed classification, and R46's report types.
//!
//! Separately callable (§6): [`classify`] takes the repository, the trunk
//! identity, a [`Tip`] and, where one exists, the worktree path, and returns
//! both populations with each entry's state and class. It performs no write —
//! it stores no object (bytes are hashed with `Oid::hash_object`, which only
//! computes) and runs no repository-configured command (no filter, no hook).
//!
//! ⛔ **The claim is bounded (R45 (d)).** A class on `main` proves these
//! bytes, at this mode, at this path, are reachable from `main`. It never
//! proves the entry reached `main` from this worktree.
//!
//! ⛔ **Fails toward checked (R45 (b), `control-integrity` CI2).** The
//! closed table of shapes is enumerated, every shape it does not name is
//! exit 3 `operational-failure` with nothing classified, and an entry is
//! *outside* the population only when libgit2 says ignored **and** the
//! tool's own attribution ([`crate::ignore_rules`]) says a `.gitignore`
//! tracked in the tip's tree decided it.
//!
//! Library-versus-tool assignment (R40 (o), (p)), recorded here because the
//! acceptance suite cannot observe it: the **library** supplies tracked
//! changes (`statuses`, untracked and ignored off), the index flags, tree
//! diffs and the "ignored, yes or no" answer; **tool code** supplies the
//! working-directory walk (the library silently skips an unopenable
//! directory), the on-disk hash (raw bytes, no filter), the symlink and
//! mode shape, the directory expansion, and the attribution.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::rc::Rc;

use crate::error::{MergeError, op_err};
use crate::ignore_rules::{RuleSet, Verdict};
use crate::patch_equivalence::Classification;
use crate::refs::ResolvedRef;
use crate::worktree::ResolvedWorktree;

const MODE_FILE: u32 = 0o100_644;
const MODE_EXEC: u32 = 0o100_755;
const MODE_LINK: u32 = 0o120_000;
const MODE_GITLINK: u32 = 0o160_000;

/// The agent-memory store: R21's population, never R45's (R48).
pub(crate) const MEMORY_STORE: &str = ".claude/agent-memory";

/// A tree entry's mode and object id — "a blob, a symlink's target blob, or a
/// gitlink's commit, whatever the mode names".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub mode: u32,
    pub oid: git2::Oid,
}

/// Where an entry was found (R45 (a), (b)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Committed,
    Staged,
    Worktree,
    Untracked,
}

impl State {
    /// The token R46's per-entry line prints.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Committed => "committed",
            Self::Staged => "staged",
            Self::Worktree => "worktree",
            Self::Untracked => "untracked",
        }
    }
}

/// R45 (c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Identical,
    Superseded,
    Absent,
    DeletionNotOnMain,
}

impl Class {
    /// The token R46's per-entry line prints.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Identical => "identical",
            Self::Superseded => "superseded",
            Self::Absent => "absent",
            Self::DeletionNotOnMain => "deletion-not-on-main",
        }
    }

    /// `identical` and `superseded` are on `main`; the other two are not.
    #[must_use]
    pub fn on_main(self) -> bool {
        matches!(self, Self::Identical | Self::Superseded)
    }
}

/// One classified entry. `shape` is `None` for a deletion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub state: State,
    /// The path as it is, unquoted.
    pub path: String,
    /// The path as `git status --porcelain` prints it (quoted where git
    /// would quote) — R46's `<path>`.
    pub shown: String,
    pub shape: Option<Shape>,
    pub class: Class,
}

/// A tip the landed conjunct and the content classification take — the one
/// closed type R36/R47 allow. Constructible only from a resolved branch
/// identity or a resolved worktree identity whose HEAD is detached; never
/// from a raw object id (F13).
#[derive(Debug, Clone)]
pub struct Tip {
    oid: git2::Oid,
    label: String,
}

impl Tip {
    #[must_use]
    pub fn from_branch(branch: &ResolvedRef) -> Self {
        Self {
            oid: branch.target(),
            label: branch.short_name().to_string(),
        }
    }

    /// `None` unless the worktree's HEAD is detached.
    #[must_use]
    pub fn from_detached(worktree: &ResolvedWorktree) -> Option<Self> {
        worktree.detached_oid().map(|oid| Self {
            oid,
            label: oid.to_string(),
        })
    }

    #[must_use]
    pub fn oid(&self) -> git2::Oid {
        self.oid
    }

    /// What `main..<label>` prints: the branch's short name, or the detached
    /// object id (a branchless tip has no name to print).
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// R46's `commits:` block: present only where R42 ran.
#[derive(Debug, Clone)]
pub enum CommitsNote {
    /// R42 classified the range: `commits: <N> of <M> …` and one line per
    /// non-`landed` commit.
    Classified {
        label: String,
        total: usize,
        non_landed: Vec<(Classification, git2::Oid)>,
    },
    /// R42 declined on a merge in range: `commits: not classified — …`.
    MergeInRange { shas: Vec<git2::Oid> },
}

/// One entry R46 names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedEntry {
    pub state: State,
    pub class: Class,
    pub shown: String,
}

/// R46's body, shared by `branch-not-landed` and `worktree-not-landed`
/// (`V-Consistency`: one body for both verbs).
#[derive(Debug, Clone)]
pub struct NotLandedReport {
    /// `<F>`: the size of the union of the two populations.
    pub total: usize,
    /// The entries not on `main`: committed first, then working tree in
    /// `git status --porcelain` order. `<K>` is its length, `1 ≤ K ≤ F`.
    pub entries: Vec<ReportedEntry>,
    pub commits: Option<CommitsNote>,
}

impl fmt::Display for NotLandedReport {
    /// Everything after `<id>: <target>: ` — `K of F entries are not on main`
    /// then one line per entry, then the optional `commits:` block.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} of {} entries are not on main",
            self.entries.len(),
            self.total
        )?;
        for e in &self.entries {
            write!(f, "\n  {} {} {}", e.state.label(), e.class.label(), e.shown)?;
        }
        match &self.commits {
            None => {}
            Some(CommitsNote::Classified {
                label,
                total,
                non_landed,
            }) => {
                write!(
                    f,
                    "\ncommits: {} of {total} commits in main..{label} are not on main",
                    non_landed.len()
                )?;
                for (class, sha) in non_landed {
                    write!(f, "\n  {} {sha}", class.label())?;
                }
            }
            Some(CommitsNote::MergeInRange { shas }) => {
                write!(
                    f,
                    "\ncommits: not classified — merge commit(s) in range: {}",
                    shas.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" ")
                )?;
            }
        }
        Ok(())
    }
}

/// What [`classify`] evaluates.
#[derive(Debug, Clone, Copy)]
pub struct Scope {
    /// R45 (a): the committed population. `false` when the ancestry or R42
    /// tier already proved the commits landed (R36).
    pub committed: bool,
}

/// Both populations, classified (R45), plus the `!` rows R45 (b) placed
/// outside the population.
#[derive(Debug, Clone, Default)]
pub struct Content {
    pub committed: Vec<Entry>,
    pub working_tree: Vec<Entry>,
    /// Each `!` row of `git status --porcelain=v2 --untracked-files=all
    /// --ignored=matching` that a committed `.gitignore` decided, as git
    /// prints it — R46's `ignored-removed:` list.
    pub outside: Vec<String>,
}

impl Content {
    /// `<F>`.
    #[must_use]
    pub fn total(&self) -> usize {
        self.committed.len() + self.working_tree.len()
    }

    /// The entries not on `main`, in R46's order.
    #[must_use]
    pub fn not_on_main(&self) -> Vec<ReportedEntry> {
        self.committed
            .iter()
            .chain(&self.working_tree)
            .filter(|e| !e.class.on_main())
            .map(|e| ReportedEntry {
                state: e.state,
                class: e.class,
                shown: e.shown.clone(),
            })
            .collect()
    }
}

/// Which source decided that a path is ignored (R45 (b)'s attribution).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attribution {
    /// A `.gitignore` tracked in the tip's tree is decisive.
    Committed,
    /// Anything else — another source, no source, or "cannot decide".
    Other,
}

/// The three instruments R49's seeded controls replace. The production
/// implementation is [`Real`]; a test implements this trait with one method
/// overridden, so a seeded run goes through exactly the code production runs
/// (`P-TestableByDesign`: the seam is the design's own boundary, not a
/// test-only constructor).
pub(crate) trait Instruments {
    /// Attribution of `rel` (a path under the worktree; `is_dir` for a
    /// directory) to a source.
    fn attribute(&self, ctx: &AttrCtx<'_>, rel: &str, is_dir: bool) -> Attribution {
        ctx.attribute(rel, is_dir)
    }

    /// The commits R45 (c) ranges *superseded* over: `<T>..main`, in full,
    /// and nothing wider.
    fn superseded_range(
        &self,
        repo: &git2::Repository,
        tip: Option<git2::Oid>,
        main: git2::Oid,
    ) -> Result<Vec<git2::Oid>, MergeError> {
        match tip {
            None => Ok(Vec::new()),
            Some(tip) => range_between(repo, tip, main),
        }
    }

    /// Whether two entries are the same content *at the same mode*.
    fn same_shape(&self, a: Shape, b: Shape) -> bool {
        a == b
    }
}

/// Production instruments.
pub(crate) struct Real;
impl Instruments for Real {}

fn range_between(
    repo: &git2::Repository,
    hide: git2::Oid,
    push: git2::Oid,
) -> Result<Vec<git2::Oid>, MergeError> {
    let mut walk = repo.revwalk().map_err(op_err("starting a revwalk"))?;
    walk.push(push).map_err(op_err("seeding the revwalk"))?;
    walk.hide(hide)
        .map_err(op_err("hiding the tip from the revwalk"))?;
    walk.collect::<Result<_, _>>()
        .map_err(op_err("enumerating the commits main gained beyond the tip"))
}

/// An exit-3 `operational-failure` naming the path and the shape (R45 (b)).
pub(crate) fn cannot_evaluate(path: impl fmt::Display, shape: impl fmt::Display) -> MergeError {
    MergeError::OperationalFailure {
        context: format!("cannot evaluate `{path}`"),
        source: Box::new(std::io::Error::other(shape.to_string())),
    }
}

/// `git status --porcelain`'s rendering of a path (`quote_path`): C-style
/// quoting where the path holds a control byte, `"`, `\`, a byte ≥ 0x80
/// (under `core.quotePath`, the default) or — with `quote_sp` — a space.
#[must_use]
pub fn quote_path(path: &str, quote_sp: bool, quote_high: bool) -> String {
    let needs = path.bytes().any(|b| {
        b < 0x20
            || b == 0x7f
            || b == b'"'
            || b == b'\\'
            || (quote_high && b >= 0x80)
            || (quote_sp && b == b' ')
    });
    if !needs {
        return path.to_string();
    }
    let mut out = String::from("\"");
    for b in path.bytes() {
        match b {
            b'\x07' => out.push_str("\\a"),
            b'\x08' => out.push_str("\\b"),
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            b'\x0b' => out.push_str("\\v"),
            b'\x0c' => out.push_str("\\f"),
            b'\r' => out.push_str("\\r"),
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b if b < 0x20 || b == 0x7f || (quote_high && b >= 0x80) => {
                out.push_str(&format!("\\{b:03o}"));
            }
            b => out.push(char::from(b)),
        }
    }
    out.push('"');
    out
}

/// `T`-side state shared by both populations: `main`'s tip tree and the
/// range `<T>..main`.
struct Ctx<'r> {
    repo: &'r git2::Repository,
    main: git2::Oid,
    main_tree: git2::Tree<'r>,
    range: Vec<git2::Oid>,
    range_trees: OnceCell<Vec<git2::Tree<'r>>>,
}

impl<'r> Ctx<'r> {
    fn entry_in(tree: &git2::Tree<'_>, path: &str) -> Result<Option<Shape>, MergeError> {
        match tree.get_path(Path::new(path)) {
            Ok(e) => Ok(Some(Shape {
                mode: u32::try_from(e.filemode()).unwrap_or(0),
                oid: e.id(),
            })),
            Err(e) if e.code() == git2::ErrorCode::NotFound => Ok(None),
            Err(e) => Err(op_err(format!("looking up `{path}` in a tree"))(e)),
        }
    }

    fn class_of<I: Instruments>(
        &self,
        inst: &I,
        path: &str,
        shape: Option<Shape>,
    ) -> Result<Class, MergeError> {
        let on_main = Self::entry_in(&self.main_tree, path)?;
        let Some(shape) = shape else {
            return Ok(if on_main.is_none() {
                Class::Identical
            } else {
                Class::DeletionNotOnMain
            });
        };
        if on_main.is_some_and(|m| inst.same_shape(m, shape)) {
            return Ok(Class::Identical);
        }
        for tree in self.range_trees()? {
            if Self::entry_in(tree, path)?.is_some_and(|m| inst.same_shape(m, shape)) {
                return Ok(Class::Superseded);
            }
        }
        Ok(Class::Absent)
    }

    /// The trees of `<T>..main`, loaded once and only if an entry needs them.
    fn range_trees(&self) -> Result<&[git2::Tree<'r>], MergeError> {
        if let Some(trees) = self.range_trees.get() {
            return Ok(trees);
        }
        let loaded = self
            .range
            .iter()
            .map(|id| {
                self.repo
                    .find_commit(*id)
                    .and_then(|c| c.tree())
                    .map_err(op_err("loading a commit main gained beyond the tip"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self.range_trees.get_or_init(|| loaded))
    }
}

/// R45, separately callable. See the module docs.
///
/// # Errors
///
/// Exit 3 [`MergeError::OperationalFailure`] naming the path and shape for
/// every shape R45 (b)'s closed table does not classify, and for any library
/// failure.
pub fn classify(
    repo: &git2::Repository,
    main: &ResolvedRef,
    tip: Option<&Tip>,
    worktree: Option<&Path>,
    scope: Scope,
) -> Result<Content, MergeError> {
    classify_with(&Real, repo, main, tip, worktree, scope)
}

pub(crate) fn classify_with<I: Instruments>(
    inst: &I,
    repo: &git2::Repository,
    main: &ResolvedRef,
    tip: Option<&Tip>,
    worktree: Option<&Path>,
    scope: Scope,
) -> Result<Content, MergeError> {
    let main_tree = repo
        .find_commit(main.target())
        .and_then(|c| c.tree())
        .map_err(op_err("loading main's tip tree"))?;
    let ctx = Ctx {
        repo,
        main: main.target(),
        main_tree,
        range: inst.superseded_range(repo, tip.map(Tip::oid), main.target())?,
        range_trees: OnceCell::new(),
    };
    let mut content = Content::default();
    if scope.committed
        && let Some(tip) = tip
    {
        content.committed = committed_population(inst, &ctx, tip)?;
    }
    if let Some(wt) = worktree {
        // The committed `.gitignore` files are the repository's policy: the
        // tip's tree, or — with no commit — the trunk's (R45 (b)).
        let policy_tree = match tip {
            Some(t) => repo
                .find_commit(t.oid())
                .and_then(|c| c.tree())
                .map_err(op_err("loading the tip's tree"))?,
            None => ctx.main_tree.clone(),
        };
        let scanned = scan_working_tree(inst, &ctx, wt, &policy_tree, tip.is_none())?;
        content.working_tree = scanned.entries;
        content.outside = scanned.outside;
    }
    Ok(content)
}

// ─── R45 (a) ──────────────────────────────────────────────────────────────

/// Entries (`Some`) and deletions (`None`) of `T`'s tree against every merge
/// base, no rename detection; with no merge base, every entry of `T`'s tree.
fn committed_entries(
    repo: &git2::Repository,
    tip: git2::Oid,
    main: git2::Oid,
) -> Result<BTreeMap<String, Option<Shape>>, MergeError> {
    let tip_tree = repo
        .find_commit(tip)
        .and_then(|c| c.tree())
        .map_err(op_err("loading the tip's tree"))?;
    let bases = match repo.merge_bases(tip, main) {
        Ok(b) => b.iter().copied().collect::<Vec<_>>(),
        Err(e) if e.code() == git2::ErrorCode::NotFound => Vec::new(),
        Err(e) => return Err(op_err("computing the merge bases")(e)),
    };
    let mut out: BTreeMap<String, Option<Shape>> = BTreeMap::new();
    let mut put = |path: String, shape: Option<Shape>| match out.get(&path) {
        // An addition at the path beats the deletion half of a type change.
        Some(Some(_)) if shape.is_none() => {}
        _ => {
            out.insert(path, shape);
        }
    };
    if bases.is_empty() {
        let mut failure: Option<MergeError> = None;
        tip_tree
            .walk(git2::TreeWalkMode::PreOrder, |root, entry| {
                let kind = entry.kind();
                if kind == Some(git2::ObjectType::Tree) {
                    return git2::TreeWalkResult::Ok;
                }
                match entry.name() {
                    Ok(name) => put(
                        format!("{root}{name}"),
                        Some(Shape {
                            mode: u32::try_from(entry.filemode()).unwrap_or(0),
                            oid: entry.id(),
                        }),
                    ),
                    Err(_) => {
                        failure = Some(cannot_evaluate(
                            format!("{root}<non-UTF-8 name>"),
                            "path is not valid UTF-8",
                        ));
                        return git2::TreeWalkResult::Abort;
                    }
                }
                git2::TreeWalkResult::Ok
            })
            .map_err(op_err("walking the tip's tree"))?;
        if let Some(f) = failure {
            return Err(f);
        }
        return Ok(out);
    }
    for base in bases {
        let base_tree = repo
            .find_commit(base)
            .and_then(|c| c.tree())
            .map_err(op_err("loading a merge base's tree"))?;
        let diff = repo
            .diff_tree_to_tree(Some(&base_tree), Some(&tip_tree), None)
            .map_err(op_err("diffing a merge base against the tip"))?;
        for delta in diff.deltas() {
            let new = delta.new_file();
            let old = delta.old_file();
            let path_bytes = match delta.status() {
                git2::Delta::Deleted => old.path_bytes(),
                _ => new.path_bytes(),
            };
            let path = path_bytes
                .and_then(|b| std::str::from_utf8(b).ok())
                .ok_or_else(|| cannot_evaluate("<path>", "path is not valid UTF-8"))?
                .to_string();
            match delta.status() {
                git2::Delta::Deleted => put(path, None),
                git2::Delta::Unmodified => {}
                _ => put(
                    path,
                    Some(Shape {
                        mode: new.mode().into(),
                        oid: new.id(),
                    }),
                ),
            }
        }
    }
    Ok(out)
}

/// `core.quotePath` as `git status` reads it.
struct Quote {
    high: bool,
}

impl Quote {
    fn of(repo: &git2::Repository) -> Self {
        Self {
            high: repo
                .config()
                .and_then(|c| c.get_bool("core.quotepath"))
                .unwrap_or(true),
        }
    }

    /// `git status --porcelain` (v1): a space also forces quoting.
    fn status(&self, path: &str) -> String {
        quote_path(path, true, self.high)
    }

    /// `git status --porcelain=v2`'s `! <path>` rows.
    fn row(&self, path: &str) -> String {
        quote_path(path, false, self.high)
    }
}

fn committed_population<I: Instruments>(
    inst: &I,
    ctx: &Ctx<'_>,
    tip: &Tip,
) -> Result<Vec<Entry>, MergeError> {
    let quote = Quote::of(ctx.repo);
    committed_entries(ctx.repo, tip.oid(), ctx.main)?
        .into_iter()
        .map(|(path, shape)| {
            let class = ctx.class_of(inst, &path, shape)?;
            Ok(Entry {
                state: State::Committed,
                shown: quote.status(&path),
                path,
                shape,
                class,
            })
        })
        .collect()
}

// ─── R45 (b) ──────────────────────────────────────────────────────────────

/// Attribution state for one worktree: reads the `.gitignore` files on disk
/// and in the policy tree, and `info/exclude`.
pub(crate) struct AttrCtx<'a> {
    repo: &'a git2::Repository,
    policy_tree: git2::Oid,
    wt: &'a Path,
    ignore_case: bool,
    policy_only: bool,
    info_exclude: Option<RuleSet>,
    sources: RefCell<HashMap<String, Rc<Source>>>,
}

enum Source {
    /// No `.gitignore` here, on disk or in the policy tree.
    Absent,
    /// On disk and byte-identical to the policy tree's blob.
    Committed(RuleSet),
    /// On disk and not in the policy tree.
    Foreign(RuleSet),
    /// On disk and different from the policy tree's, only in the policy
    /// tree, or unreadable: no claim can be made.
    Untrusted,
}

enum Step {
    Committed,
    Other,
    Continue,
}

impl<'a> AttrCtx<'a> {
    fn new(
        repo: &'a git2::Repository,
        policy_tree: git2::Oid,
        wt: &'a Path,
        ignore_case: bool,
        policy_only: bool,
    ) -> Self {
        let info = repo.commondir().join("info").join("exclude");
        let info_exclude = std::fs::read_to_string(info)
            .ok()
            .map(|t| RuleSet::parse(&t, ignore_case));
        Self {
            repo,
            policy_tree,
            wt,
            ignore_case,
            policy_only,
            info_exclude,
            sources: RefCell::new(HashMap::new()),
        }
    }

    fn blob_in_policy_tree(&self, path: &str) -> Option<Option<Vec<u8>>> {
        let tree = self.repo.find_tree(self.policy_tree).ok()?;
        match tree.get_path(Path::new(path)) {
            Ok(e) if e.kind() == Some(git2::ObjectType::Blob) => {
                Some(Some(self.repo.find_blob(e.id()).ok()?.content().to_vec()))
            }
            Ok(_) => None,
            Err(e) if e.code() == git2::ErrorCode::NotFound => Some(None),
            Err(_) => None,
        }
    }

    /// The ignore file of directory `dir_rel`, read once per walk.
    fn source(&self, dir_rel: &str) -> Rc<Source> {
        if let Some(s) = self.sources.borrow().get(dir_rel) {
            return Rc::clone(s);
        }
        let built = Rc::new(self.build_source(dir_rel));
        self.sources
            .borrow_mut()
            .insert(dir_rel.to_string(), Rc::clone(&built));
        built
    }

    fn build_source(&self, dir_rel: &str) -> Source {
        let rel = if dir_rel.is_empty() {
            ".gitignore".to_string()
        } else {
            format!("{dir_rel}/.gitignore")
        };
        let disk = match std::fs::read(self.wt.join(&rel)) {
            Ok(b) => Some(b),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                None
            }
            Err(_) => return Source::Untrusted,
        };
        let Some(blob) = self.blob_in_policy_tree(&rel) else {
            return Source::Untrusted;
        };
        match (disk, blob) {
            (None, None) => Source::Absent,
            (Some(d), None) => match String::from_utf8(d) {
                Ok(t) => Source::Foreign(RuleSet::parse(&t, self.ignore_case)),
                Err(_) => Source::Untrusted,
            },
            (Some(d), Some(b)) if d == b => match String::from_utf8(d) {
                Ok(t) => Source::Committed(RuleSet::parse(&t, self.ignore_case)),
                Err(_) => Source::Untrusted,
            },
            // R47's no-commit case: the worktree was created empty, so the
            // trunk's `.gitignore` is not on disk — the committed blob is the
            // policy, and its absence from disk is not a divergence.
            (None, Some(b)) if self.policy_only => match String::from_utf8(b) {
                Ok(t) => Source::Committed(RuleSet::parse(&t, self.ignore_case)),
                Err(_) => Source::Untrusted,
            },
            (None, Some(_)) | (Some(_), Some(_)) => Source::Untrusted,
        }
    }

    fn decide(&self, prefix: &[&str], is_dir: bool) -> Step {
        for k in (0..prefix.len()).rev() {
            let dir_rel = prefix.get(..k).unwrap_or(&[]).join("/");
            let below = prefix.get(k..).unwrap_or(&[]);
            match &*self.source(&dir_rel) {
                Source::Absent => {}
                Source::Untrusted => return Step::Other,
                Source::Committed(rules) => match rules.verdict(below, is_dir) {
                    Verdict::Ignored => return Step::Committed,
                    Verdict::NotIgnored => return Step::Continue,
                    Verdict::NoMatch => {}
                    Verdict::Undecided => return Step::Other,
                },
                Source::Foreign(rules) => match rules.verdict(below, is_dir) {
                    Verdict::Ignored | Verdict::Undecided => return Step::Other,
                    Verdict::NotIgnored => return Step::Continue,
                    Verdict::NoMatch => {}
                },
            }
        }
        match &self.info_exclude {
            Some(rules) => match rules.verdict(prefix, is_dir) {
                Verdict::Ignored | Verdict::Undecided => Step::Other,
                Verdict::NotIgnored | Verdict::NoMatch => Step::Continue,
            },
            None => Step::Continue,
        }
    }

    /// A path is ignored when it or any ancestor directory is; the topmost
    /// ignoring ancestor is the one whose source decides.
    pub(crate) fn attribute(&self, rel: &str, is_dir: bool) -> Attribution {
        let comps: Vec<&str> = rel.split('/').collect();
        for depth in 1..=comps.len() {
            let prefix = comps.get(..depth).unwrap_or(&[]);
            let dir_here = depth < comps.len() || is_dir;
            match self.decide(prefix, dir_here) {
                Step::Committed => return Attribution::Committed,
                Step::Other => return Attribution::Other,
                Step::Continue => {}
            }
        }
        Attribution::Other
    }
}

struct Scanned {
    entries: Vec<Entry>,
    outside: Vec<String>,
}

/// A raw (state, path, shape) before classification.
type Raw = (State, String, Option<Shape>);

/// The on-disk shape of `abs`: the file's bytes hashed with no filter applied
/// (`git hash-object --no-filters`; R40 (o) — `Oid::hash_file` is the
/// library's unfiltered hash, pinned against the subprocess by this module's
/// tests), a symlink's target for a link, and the mode git would record under
/// `core.filemode`. Nothing is written to the object database.
fn hash_on_disk(
    abs: &Path,
    rel: &str,
    filemode: bool,
    index_mode: Option<u32>,
) -> Result<Shape, MergeError> {
    let md = std::fs::symlink_metadata(abs)
        .map_err(|e| cannot_evaluate(rel, format!("cannot lstat it: {e}")))?;
    if md.file_type().is_symlink() {
        let target = std::fs::read_link(abs)
            .map_err(|e| cannot_evaluate(rel, format!("unreadable symlink: {e}")))?;
        let oid = git2::Oid::hash_object(git2::ObjectType::Blob, target.as_os_str().as_bytes())
            .map_err(op_err(format!("hashing `{rel}`")))?;
        return Ok(Shape {
            mode: MODE_LINK,
            oid,
        });
    }
    if !md.is_file() {
        return Err(cannot_evaluate(
            rel,
            "neither a regular file nor a symlink (a directory, socket or device)",
        ));
    }
    let oid = git2::Oid::hash_file(git2::ObjectType::Blob, abs)
        .map_err(|e| cannot_evaluate(rel, format!("unreadable file: {e}")))?;
    let mode = if filemode {
        if md.permissions().mode() & 0o111 != 0 {
            MODE_EXEC
        } else {
            MODE_FILE
        }
    } else {
        index_mode
            .filter(|m| *m == MODE_FILE || *m == MODE_EXEC)
            .unwrap_or(MODE_FILE)
    };
    Ok(Shape { mode, oid })
}

/// The tool's own walk of `<wt>`, the tracked-change read and the index-flag
/// scan, folded into R45 (b)'s closed table.
fn scan_working_tree<I: Instruments>(
    inst: &I,
    ctx: &Ctx<'_>,
    wt: &Path,
    policy_tree: &git2::Tree<'_>,
    policy_only: bool,
) -> Result<Scanned, MergeError> {
    let wt_repo = git2::Repository::open(wt)
        .map_err(op_err(format!("opening the worktree at {}", wt.display())))?;
    let config = wt_repo
        .config()
        .map_err(op_err("reading the worktree's config"))?;
    let filemode = config.get_bool("core.filemode").unwrap_or(true);
    let ignore_case = config.get_bool("core.ignorecase").unwrap_or(false);
    let quote = Quote::of(&wt_repo);

    // (1) The index, flag by flag: libgit2 reports an assume-unchanged or
    // skip-worktree path as unmodified whatever is on disk, so these shapes
    // are read here and refused before the status is trusted.
    let index = wt_repo
        .index()
        .map_err(op_err("reading the worktree's index"))?;
    let mut tracked: HashMap<String, Shape> = HashMap::new();
    let mut tracked_dirs: HashSet<String> = HashSet::new();
    let mut gitlinks: HashSet<String> = HashSet::new();
    for e in index.iter() {
        let path = String::from_utf8(e.path.clone())
            .map_err(|_source| cannot_evaluate("<index path>", "path is not valid UTF-8"))?;
        let stage = (e.flags >> 12) & 0x3;
        if stage != 0 {
            return Err(cannot_evaluate(&path, "unmerged path"));
        }
        let ext = git2::IndexEntryExtendedFlag::from_bits_truncate(e.flags_extended);
        if ext.contains(git2::IndexEntryExtendedFlag::INTENT_TO_ADD) {
            return Err(cannot_evaluate(
                &path,
                "intent-to-add entry (`git add -N`); commit it or `git rm --cached` it first",
            ));
        }
        if ext.contains(git2::IndexEntryExtendedFlag::SKIP_WORKTREE) {
            return Err(cannot_evaluate(
                &path,
                "skip-worktree bit set (`git update-index --no-skip-worktree`)",
            ));
        }
        if git2::IndexEntryFlag::from_bits_truncate(e.flags).contains(git2::IndexEntryFlag::VALID) {
            return Err(cannot_evaluate(
                &path,
                "assume-unchanged bit set (`git update-index --no-assume-unchanged`)",
            ));
        }
        if e.mode == MODE_GITLINK {
            gitlinks.insert(path.clone());
        }
        let mut dir = path.as_str();
        while let Some((parent, _)) = dir.rsplit_once('/') {
            tracked_dirs.insert(parent.to_string());
            dir = parent;
        }
        tracked.insert(
            path,
            Shape {
                mode: e.mode,
                oid: e.id,
            },
        );
    }

    let head_tree = wt_repo.head().ok().and_then(|h| h.peel_to_tree().ok());
    let mut raw: Vec<Raw> = Vec::new();

    // (2) Tracked changes, from the library's status with untracked and
    // ignored off and renames off.
    let mut so = git2::StatusOptions::new();
    so.show(git2::StatusShow::IndexAndWorkdir)
        .include_untracked(false)
        .include_ignored(false)
        .include_unmodified(false)
        .include_unreadable(true)
        .renames_head_to_index(false)
        .renames_index_to_workdir(false)
        .exclude_submodules(false);
    let statuses = crate::support::statuses(&wt_repo, &mut so)
        .map_err(op_err("reading the worktree's status"))?;
    for s in statuses.iter() {
        let path = s
            .path()
            .map_err(|_source| cannot_evaluate("<status path>", "path is not valid UTF-8"))?
            .to_string();
        let st = s.status();
        if st.contains(git2::Status::CONFLICTED) {
            return Err(cannot_evaluate(&path, "unmerged path"));
        }
        if st.intersects(git2::Status::INDEX_RENAMED | git2::Status::WT_RENAMED) {
            return Err(cannot_evaluate(&path, "rename or copy row"));
        }
        if st.contains(git2::Status::WT_UNREADABLE) {
            return Err(cannot_evaluate(&path, "unreadable entry"));
        }
        let head_gitlink = head_tree
            .as_ref()
            .and_then(|t| t.get_path(Path::new(&path)).ok())
            .is_some_and(|e| u32::try_from(e.filemode()).ok() == Some(MODE_GITLINK));
        if gitlinks.contains(&path) || head_gitlink {
            return Err(cannot_evaluate(&path, "gitlink (submodule) with changes"));
        }
        let index_shape = tracked.get(&path).copied();
        if st.intersects(
            git2::Status::INDEX_NEW | git2::Status::INDEX_MODIFIED | git2::Status::INDEX_TYPECHANGE,
        ) {
            raw.push((State::Staged, path.clone(), index_shape));
        } else if st.contains(git2::Status::INDEX_DELETED) {
            raw.push((State::Staged, path.clone(), None));
        }
        if st.intersects(git2::Status::WT_MODIFIED | git2::Status::WT_TYPECHANGE) {
            let shape = hash_on_disk(
                &wt.join(&path),
                &path,
                filemode,
                index_shape.map(|s| s.mode),
            )?;
            raw.push((State::Worktree, path.clone(), Some(shape)));
        } else if st.contains(git2::Status::WT_DELETED) {
            raw.push((State::Worktree, path, None));
        }
    }
    raw.sort_by(|a, b| a.1.cmp(&b.1).then((a.0 as u8).cmp(&(b.0 as u8))));

    // (3) The walk: untracked and ignored paths, with every directory opened
    // by the tool itself.
    let attr = AttrCtx::new(ctx.repo, policy_tree.id(), wt, ignore_case, policy_only);
    if policy_only {
        feed_committed_policy(ctx.repo, policy_tree.id(), &wt_repo)?;
    }
    let mut walk = Walk {
        inst,
        wt,
        wt_repo: &wt_repo,
        attr: &attr,
        tracked: &tracked,
        tracked_dirs: &tracked_dirs,
        gitlinks: &gitlinks,
        filemode,
        quote: &quote,
        untracked: Vec::new(),
        outside: Vec::new(),
    };
    walk.dir("")?;
    let Walk {
        untracked, outside, ..
    } = walk;

    let mut entries = Vec::with_capacity(raw.len() + untracked.len());
    for (state, path, shape) in raw.into_iter().chain(
        untracked
            .into_iter()
            .map(|(p, s)| (State::Untracked, p, Some(s))),
    ) {
        let class = ctx.class_of(inst, &path, shape)?;
        entries.push(Entry {
            state,
            shown: quote.status(&path),
            path,
            shape,
            class,
        });
    }
    Ok(Scanned { entries, outside })
}

/// "Ignored, yes or no" for the walk AND the agent-memory population (R45 (b),
/// R48; the carry spec's R30): the one predicate both use, so a path R45 skips
/// as ignored is a path the carry sees as ignored. The library alone answers; in R47's no-commit case it has
/// been fed the trunk's root `.gitignore` by [`feed_committed_policy`], so the
/// tool's own parser never decides on its own (R45 (b): the library AND the
/// attribution).
pub(crate) fn library_ignored(wt_repo: &git2::Repository, rel: &str) -> Result<bool, MergeError> {
    wt_repo
        .status_should_ignore(Path::new(rel))
        .map_err(op_err(format!("asking whether `{rel}` is ignored")))
}

/// R47's no-commit case: the worktree was created empty, so the library
/// cannot see the trunk's `.gitignore`. Its root file is handed to the library
/// in memory (`add_ignore_rule`; nothing is written to disk). A nested
/// `.gitignore` is not fed — its rules are directory-relative and the
/// library's in-memory rules are root-relative — so a path only a nested file
/// ignores reads as not ignored: classified by R45, never skipped. The error
/// direction is toward checked.
///
/// # Errors
///
/// Exit 3 when the policy tree cannot be read or the library refuses the rule
/// text.
pub(crate) fn feed_committed_policy(
    repo: &git2::Repository,
    policy_tree: git2::Oid,
    wt_repo: &git2::Repository,
) -> Result<(), MergeError> {
    let tree = repo
        .find_tree(policy_tree)
        .map_err(op_err("loading the policy tree"))?;
    let entry = match tree.get_path(Path::new(".gitignore")) {
        Ok(e) if e.kind() == Some(git2::ObjectType::Blob) => e,
        Ok(_) => return Ok(()),
        Err(e) if e.code() == git2::ErrorCode::NotFound => return Ok(()),
        Err(e) => return Err(op_err("reading the trunk's .gitignore")(e)),
    };
    let blob = repo
        .find_blob(entry.id())
        .map_err(op_err("reading the trunk's .gitignore"))?;
    // Not UTF-8: nothing is fed, the library sees no rule, and the walk
    // classifies the path (toward checked).
    if let Ok(text) = std::str::from_utf8(blob.content()) {
        wt_repo
            .add_ignore_rule(text)
            .map_err(op_err("feeding the trunk's .gitignore to the library"))?;
    }
    Ok(())
}

struct Walk<'a, I: Instruments> {
    inst: &'a I,
    wt: &'a Path,
    wt_repo: &'a git2::Repository,
    attr: &'a AttrCtx<'a>,
    tracked: &'a HashMap<String, Shape>,
    tracked_dirs: &'a HashSet<String>,
    gitlinks: &'a HashSet<String>,
    filemode: bool,
    quote: &'a Quote,
    untracked: Vec<(String, Shape)>,
    outside: Vec<String>,
}

impl<I: Instruments> Walk<'_, I> {
    fn lib_ignored(&self, rel: &str) -> Result<bool, MergeError> {
        library_ignored(self.wt_repo, rel)
    }

    /// Opens `rel` (a directory under `<wt>`) and visits its children in
    /// git's order — a directory sorts as `name/`.
    fn dir(&mut self, rel: &str) -> Result<(), MergeError> {
        let abs = if rel.is_empty() {
            self.wt.to_path_buf()
        } else {
            self.wt.join(rel)
        };
        let shown = if rel.is_empty() { "." } else { rel };
        let reader = std::fs::read_dir(&abs)
            .map_err(|e| cannot_evaluate(shown, format!("directory cannot be opened: {e}")))?;
        let mut children: Vec<(String, bool)> = Vec::new();
        for child in reader {
            let child = child
                .map_err(|e| cannot_evaluate(shown, format!("directory cannot be read: {e}")))?;
            let name = child
                .file_name()
                .into_string()
                .map_err(|_source| cannot_evaluate(shown, "an entry name is not valid UTF-8"))?;
            if rel.is_empty() && name == ".git" {
                continue;
            }
            let md = std::fs::symlink_metadata(child.path()).map_err(|e| {
                cannot_evaluate(format!("{shown}/{name}"), format!("cannot lstat it: {e}"))
            })?;
            children.push((name, md.is_dir()));
        }
        children.sort_by_cached_key(|(n, is_dir)| {
            let mut k = n.clone();
            if *is_dir {
                k.push('/');
            }
            k
        });
        for (name, is_dir) in children {
            let child_rel = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            if is_dir {
                self.visit_dir(&child_rel)?;
            } else {
                self.visit_file(&child_rel)?;
            }
        }
        Ok(())
    }

    fn visit_dir(&mut self, rel: &str) -> Result<(), MergeError> {
        if self.gitlinks.contains(rel) {
            return Ok(());
        }
        if !self.tracked_dirs.contains(rel) {
            if self.lib_ignored(rel)? {
                if self.inst.attribute(self.attr, rel, true) == Attribution::Committed {
                    self.outside.push(format!("{}/", self.quote.row(rel)));
                    return Ok(());
                }
            } else if std::fs::symlink_metadata(self.wt.join(rel).join(".git")).is_ok() {
                return Err(cannot_evaluate(
                    rel,
                    "untracked nested repository (a gitlink)",
                ));
            }
        }
        self.dir(rel)
    }

    fn visit_file(&mut self, rel: &str) -> Result<(), MergeError> {
        if self.tracked.contains_key(rel) {
            return Ok(());
        }
        let ignored = self.lib_ignored(rel)?;
        if ignored {
            // The store is R21's population, never R45's (R48).
            if rel.starts_with(".claude/agent-memory/") {
                return Ok(());
            }
            if self.inst.attribute(self.attr, rel, false) == Attribution::Committed {
                self.outside.push(self.quote.row(rel));
                return Ok(());
            }
        }
        let shape = hash_on_disk(&self.wt.join(rel), rel, self.filemode, None)?;
        self.untracked.push((rel.to_string(), shape));
        Ok(())
    }
}

#[cfg(test)]
#[path = "content_tests.rs"]
mod tests;
