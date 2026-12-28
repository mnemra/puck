//! floor - `puck floor check`: a repository's floor, read-only (#4548, spec
//! `docs/specs/2026-11-03-repo-floor.md`, parent `#4531`).
//!
//! Three checks run and one is held:
//!
//! - `claude-md` - a tracked, non-empty `CLAUDE.md` at the git toplevel.
//! - `hooks` - git would not silently skip a hook: keyed on the `githooks(5)` names.
//! - `secret-scan` - HELD: not built. It prints its line and does
//!   nothing else; no hook is run, no clone is made.
//! - `smoke` - a non-stub `verify-smoke` recipe the repository's gate reaches, read
//!   from the justfile text. Nothing is spawned but `git`.
//!
//! Output contract (the verb's lines and exit codes ARE the interface; another tool may wrap
//! it, D-6): `FLOOR <check> <PASS|RED|UNDECIDED|DECLARED|HELD> <reason-id|-> <detail>`
//! then `GATE floor-partial <PASS|FAIL> red=<n> undecided=<n> declared=<n>
//! held=secret-scan`, both on stdout. Usage errors and refusals go to stderr.
//! Exit 0 on PASS, 1 on any RED, 2 on UNDECIDED with no RED (D-8). Every printed field
//! is escaped, so a hostile tracked name cannot forge a line.
//!
//! What a clean run means, and what it does not. PASS says the three checks above held
//! on this clone at this moment; it is not a floor (`GATE floor-partial`, `held=
//! secret-scan`). In particular:
//!
//! - A MISSING hook is unchecked: `hooks` reds a hook git would silently skip (not
//!   executable, not wired in, a dangling `core.hooksPath`) and says nothing about a
//!   hook that is simply absent, until the secret-scan check lands.
//! - `smoke` is a text walk (D-4), so it costs two false greens: an `echo just x` in a
//!   reached recipe counts as an edge, and a `verify-smoke` that stops spawning stays
//!   green here. R7's seeded reds, run by the adopting repository, are what prove the
//!   gate can fail; whether the spawned thing is real is a review judgment.
//! - `claude-md` proves a non-blank tracked file, not that it is true.
//! - Every `git` call runs with `--no-lazy-fetch -c core.fsmonitor=false`: `ls-files`
//!   would otherwise run the configured fsmonitor hook, and `cat-file` on a missing
//!   object in a partial clone would fetch.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ffi::{CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Result;
use clap::{Args, Subcommand};

use crate::retro_types::is_hostile;

/// `githooks(5)`: the closed list of names git looks up. Keyed on names, never on
/// "every file in the directory" - a repo may keep a sourced, non-executable
/// `secret-patterns.sh` beside its hooks on purpose.
const HOOK_NAMES: &[&str] = &[
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-prepare-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "post-index-change",
];

/// R6's build manifests: any one tracked at any depth means the repository has
/// something to run, so `--no-runnable` is a false claim.
const MANIFEST_NAMES: &[&str] = &["Cargo.toml", "package.json", "go.mod", "pyproject.toml"];

/// Justfile names tried in each directory, in order.
const JUSTFILE_NAMES: &[&str] = &["justfile", "Justfile", ".justfile"];

/// How many manifest paths a `runnable-has-manifest` line names before summarising.
const MANIFEST_DETAIL_CAP: usize = 5;

/// `puck floor` verbs.
#[derive(Subcommand, Debug)]
pub enum FloorAction {
    /// check - report the repository's floor and change nothing. Exit 0 on PASS, 1 on
    /// any RED, 2 on UNDECIDED with no RED.
    Check(CheckArgs),
}

/// Arguments of `puck floor check`.
#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Declare that this repository has no entry point to run, with the reason. The
    /// declaration prints on every run; a tracked build manifest at any depth turns it
    /// RED. A blank reason is a usage error.
    #[arg(long, value_name = "REASON", value_parser = non_blank)]
    no_runnable: Option<String>,
}

fn non_blank(s: &str) -> Result<String, String> {
    if s.trim().is_empty() {
        Err("the reason must not be blank".to_owned())
    } else {
        Ok(s.to_owned())
    }
}

/// Runs the selected verb and returns the process exit code.
pub fn run(action: FloorAction) -> Result<i32> {
    Ok(match action {
        FloorAction::Check(args) => check(&args),
    })
}

// ------------------------------------------------------------------ output

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Pass,
    Red,
    Undecided,
    Declared,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Red => "RED",
            Self::Undecided => "UNDECIDED",
            Self::Declared => "DECLARED",
        }
    }
}

/// One check's result: `FLOOR <check> <status> <reason|-> <detail>`.
struct Line {
    check: &'static str,
    status: Status,
    reason: &'static str,
    detail: String,
}

impl Line {
    fn new(check: &'static str, status: Status, reason: &'static str, detail: String) -> Self {
        Self {
            check,
            status,
            reason,
            detail,
        }
    }

    fn pass(check: &'static str, detail: String) -> Self {
        Self::new(check, Status::Pass, "-", detail)
    }

    fn red(check: &'static str, reason: &'static str, detail: String) -> Self {
        Self::new(check, Status::Red, reason, detail)
    }

    /// A check's own failure is its UNDECIDED (R1), never a silent pass.
    fn failed(check: &'static str, detail: String) -> Self {
        Self::new(check, Status::Undecided, "check-failed", detail)
    }

    fn not_a_repo(check: &'static str, detail: &str) -> Self {
        Self::new(check, Status::Undecided, "not-a-repo", detail.to_owned())
    }

    fn render(&self) -> String {
        format!(
            "FLOOR {} {} {} {}",
            self.check,
            self.status.word(),
            self.reason,
            escape(&self.detail)
        )
        .trim_end()
        .to_owned()
    }
}

/// Escapes every character `is_hostile` names (the one predicate `retro*` shares) so a
/// field stays on one line and carries no live escape sequence: `\xNN` below U+0100,
/// `\u{...}` above.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\\' {
            // A literal backslash must not read as the start of one of our escapes.
            out.push_str("\\\\");
        } else if is_hostile(c) {
            let n = u32::from(c);
            if n <= 0xFF {
                out.push_str(&format!("\\x{n:02x}"));
            } else {
                out.push_str(&format!("\\u{{{n:x}}}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn show(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

// ------------------------------------------------------------------ git

/// The work tree the verb reads: its toplevel and the invocation's offset below it.
struct Repo {
    top: PathBuf,
    prefix: PathBuf,
}

fn git_raw(dir: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    // `ls-files` runs `core.fsmonitor` and `cat-file` lazily fetches in a partial clone;
    // either would break R1 (changes nothing, runs no hook).
    Command::new("git")
        .current_dir(dir)
        .args(["--no-lazy-fetch", "-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))
}

/// Stdout of a git invocation that must succeed.
fn git_out(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = git_raw(dir, args)?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!(
            "git {} exited {}: {}",
            args.join(" "),
            out.status
                .code()
                .map_or_else(|| "by signal".to_owned(), |c| c.to_string()),
            err.lines().next().unwrap_or("")
        ))
    }
}

/// `git rev-parse --show-toplevel --show-prefix` from the working directory. Any
/// failure - git absent, not a work tree, a bare repo - is "not a repo".
fn locate() -> Option<Repo> {
    let cwd = std::env::current_dir().ok()?;
    let out = git_out(&cwd, &["rev-parse", "--show-toplevel", "--show-prefix"]).ok()?;
    let split = out.iter().position(|b| *b == b'\n')?;
    let (top, rest) = out.split_at(split);
    let prefix = rest.get(1..)?;
    let prefix = prefix.strip_suffix(b"\n").unwrap_or(prefix);
    if top.is_empty() {
        return None;
    }
    Some(Repo {
        top: PathBuf::from(OsStr::from_bytes(top)),
        prefix: PathBuf::from(OsStr::from_bytes(prefix)),
    })
}

/// One `git ls-files -s -z` entry.
struct Entry {
    mode: String,
    oid: String,
    path: PathBuf,
}

/// Tracked entries of the index, paths taken from `-z` so a name holding a newline
/// stays one entry.
fn index(repo: &Repo) -> Result<Vec<Entry>, String> {
    let out = git_out(&repo.top, &["ls-files", "-s", "-z"])?;
    let mut entries = Vec::new();
    for raw in out.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let tab = raw
            .iter()
            .position(|b| *b == b'\t')
            .ok_or_else(|| "git ls-files -s -z: an entry holds no tab".to_owned())?;
        let (head, tail) = raw.split_at(tab);
        let head = String::from_utf8_lossy(head);
        let mut f = head.split_whitespace();
        let (Some(mode), Some(oid)) = (f.next(), f.next()) else {
            return Err("git ls-files -s -z: an entry holds no mode and object".to_owned());
        };
        entries.push(Entry {
            mode: mode.to_owned(),
            oid: oid.to_owned(),
            path: PathBuf::from(OsStr::from_bytes(tail.get(1..).unwrap_or_default())),
        });
    }
    Ok(entries)
}

// ------------------------------------------------------------------ claude-md

fn check_claude_md(repo: &Repo, idx: &Result<Vec<Entry>, String>) -> Line {
    let entries = match idx {
        Ok(e) => e,
        Err(e) => return Line::failed("claude-md", e.clone()),
    };
    let want = Path::new("CLAUDE.md");
    for e in entries.iter().filter(|e| e.path == want) {
        // A file that says nothing is not a CLAUDE.md: it needs a non-whitespace byte.
        let content = match e.mode.as_str() {
            "100644" | "100755" => match git_out(&repo.top, &["cat-file", "blob", &e.oid]) {
                Ok(b) => Some(b),
                Err(err) => return Line::failed("claude-md", err),
            },
            // The blob of a symlink is its target path, so read what it resolves to.
            "120000" => {
                let full = repo.top.join(&e.path);
                match full.metadata() {
                    Ok(m) if m.is_file() => match std::fs::read(&full) {
                        Ok(b) => Some(b),
                        Err(err) => {
                            return Line::failed(
                                "claude-md",
                                format!("read {}: {err}", show(&full)),
                            );
                        }
                    },
                    Ok(_) | Err(_) => None,
                }
            }
            _ => None,
        };
        if let Some(b) = content
            && b.iter().any(|c| !c.is_ascii_whitespace())
        {
            return Line::pass("claude-md", format!("CLAUDE.md tracked, {} bytes", b.len()));
        }
    }
    Line::red(
        "claude-md",
        "no-claude-md",
        format!("no tracked, non-empty CLAUDE.md at {}", show(&repo.top)),
    )
}

// ------------------------------------------------------------------ hooks

fn is_hook_name(p: &Path) -> bool {
    p.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| HOOK_NAMES.contains(&n))
}

/// Whether the current user can execute `p` (a file, after following links) - the same
/// question git asks before it runs a hook.
fn can_execute(p: &Path) -> bool {
    if !p.metadata().is_ok_and(|m| m.is_file()) {
        return false;
    }
    let Ok(c) = CString::new(p.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `c` is a NUL-terminated path that outlives the call, and access(2) only
    // reads it.
    unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
}

fn check_hooks(repo: &Repo, idx: &Result<Vec<Entry>, String>) -> Line {
    let entries = match idx {
        Ok(e) => e,
        Err(e) => return Line::failed("hooks", e.clone()),
    };
    let path = match git_out(&repo.top, &["rev-parse", "--git-path", "hooks"]) {
        Ok(p) => p,
        Err(e) => return Line::failed("hooks", e),
    };
    let path = path.strip_suffix(b"\n").unwrap_or(&path);
    let dir = repo.top.join(OsStr::from_bytes(path));
    let configured = match git_raw(&repo.top, &["config", "--get", "core.hooksPath"]) {
        Ok(o) => match o.status.code() {
            Some(0) => true,
            Some(1) => false,
            _ => return Line::failed("hooks", "git config --get core.hooksPath failed".to_owned()),
        },
        Err(e) => return Line::failed("hooks", e),
    };

    let mut checked = 0usize;
    let mut offenders: BTreeSet<PathBuf> = BTreeSet::new();
    // An unset `core.hooksPath` over a repository with no hooks directory has no hook to
    // skip; a configured one naming nothing is git's silent skip (R3).
    let listable = match dir.metadata() {
        Ok(m) => m.is_dir(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Line::failed("hooks", format!("stat {}: {e}", show(&dir))),
    };
    if listable {
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) => return Line::failed("hooks", format!("read {}: {e}", show(&dir))),
        };
        for ent in rd {
            let p = match ent {
                Ok(e) => e.path(),
                Err(e) => return Line::failed("hooks", format!("read {}: {e}", show(&dir))),
            };
            if is_hook_name(&p) {
                checked += 1;
                if !can_execute(&p) {
                    offenders.insert(p);
                }
            }
        }
    } else if configured {
        return Line::red(
            "hooks",
            "hooks-dir-missing",
            format!("core.hooksPath names no directory: {}", show(&dir)),
        );
    }

    // Tracked hook-named files in the effective dir or the toplevel `.githooks/` must be
    // 100755 in the INDEX: that is what a fresh clone gets.
    let dir_rel = dir.strip_prefix(&repo.top).ok().map(Path::to_path_buf);
    for e in entries {
        if !is_hook_name(&e.path) || e.mode == "100755" {
            continue;
        }
        let parent = e.path.parent().map(Path::to_path_buf);
        let in_scope = parent.as_deref() == Some(Path::new(".githooks"))
            || (parent.is_some() && parent == dir_rel);
        if in_scope {
            offenders.insert(repo.top.join(&e.path));
        }
    }

    // An executable tracked `.githooks/<hook>` that git will never look up: the fresh
    // clone of a repo whose `core.hooksPath` is local state. Offenders above already
    // cover a file that is itself not executable, so only mode-100755 entries are asked.
    let mut unwired: BTreeSet<PathBuf> = BTreeSet::new();
    for e in entries {
        let in_githooks = e.path.parent() == Some(Path::new(".githooks"));
        if !in_githooks || !is_hook_name(&e.path) || e.mode != "100755" {
            continue;
        }
        if let Some(name) = e.path.file_name()
            && !can_execute(&dir.join(name))
        {
            unwired.insert(repo.top.join(&e.path));
        }
    }

    if !offenders.is_empty() {
        let list: Vec<String> = offenders.iter().map(|p| show(p)).collect();
        Line::red("hooks", "hook-not-executable", list.join(", "))
    } else if !unwired.is_empty() {
        let list: Vec<String> = unwired.iter().map(|p| show(p)).collect();
        Line::red(
            "hooks",
            "hook-not-wired",
            format!("{} not wired into {}", list.join(", "), show(&dir)),
        )
    } else {
        Line::pass("hooks", format!("{} checked={checked}", show(&dir)))
    }
}

// ------------------------------------------------------------------ smoke

fn check_smoke(repo: &Repo, idx: &Result<Vec<Entry>, String>, no_runnable: Option<&str>) -> Line {
    let entries = match idx {
        Ok(e) => e,
        Err(e) => return Line::failed("smoke", e.clone()),
    };
    if let Some(reason) = no_runnable {
        let manifests: Vec<String> = entries
            .iter()
            .filter(|e| {
                e.path
                    .file_name()
                    .and_then(OsStr::to_str)
                    .is_some_and(|n| MANIFEST_NAMES.contains(&n))
            })
            .map(|e| show(&e.path))
            .collect();
        if manifests.is_empty() {
            return Line::new("smoke", Status::Declared, "no-runnable", reason.to_owned());
        }
        let more = manifests.len().saturating_sub(MANIFEST_DETAIL_CAP);
        let mut detail = manifests
            .iter()
            .take(MANIFEST_DETAIL_CAP)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if more > 0 {
            detail.push_str(&format!(" (+{more} more)"));
        }
        return Line::red("smoke", "runnable-has-manifest", detail);
    }

    // The nearest tracked justfile from the invocation directory up to the toplevel.
    let tracked: HashSet<&Path> = entries.iter().map(|e| e.path.as_path()).collect();
    let mut dir = repo.prefix.clone();
    let found = loop {
        let hit = JUSTFILE_NAMES
            .iter()
            .map(|n| dir.join(n))
            .find(|c| tracked.contains(c.as_path()));
        if hit.is_some() {
            break hit;
        }
        if !dir.pop() {
            break None;
        }
    };
    let Some(rel) = found else {
        return Line::red(
            "smoke",
            "no-justfile",
            format!(
                "no tracked justfile at or above {}",
                show(&repo.top.join(&repo.prefix))
            ),
        );
    };
    let full = repo.top.join(&rel);
    // A symlink to a FIFO would block `read` forever, so ask what it resolves to first.
    match full.metadata() {
        Ok(m) if m.is_file() => {}
        Ok(_) => {
            return Line::failed("smoke", format!("{} is not a regular file", show(&rel)));
        }
        Err(e) => return Line::failed("smoke", format!("stat {}: {e}", show(&rel))),
    }
    let text = match std::fs::read(&full) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return Line::failed("smoke", format!("read {}: {e}", show(&rel))),
    };
    match analyse(&text) {
        Smoke::NoRecipe => Line::red(
            "smoke",
            "no-smoke-recipe",
            format!("no verify-smoke recipe in {}", show(&rel)),
        ),
        Smoke::Stub => Line::red(
            "smoke",
            "smoke-stub",
            format!("verify-smoke in {} runs nothing", show(&rel)),
        ),
        Smoke::NotInGate(root) => Line::red(
            "smoke",
            "smoke-not-in-gate",
            format!("verify-smoke is not reached from {root}"),
        ),
        Smoke::Undecided(why) => Line::new("smoke", Status::Undecided, "smoke-undecided", why),
        Smoke::Pass(root) => Line::pass(
            "smoke",
            format!("verify-smoke reached from {root}; recipe reached, not run"),
        ),
    }
}

/// The text-only read of a justfile ("The smoke read"): nothing is run.
#[derive(Debug, PartialEq, Eq)]
enum Smoke {
    NoRecipe,
    Stub,
    NotInGate(String),
    Undecided(String),
    Pass(String),
}

struct Recipe {
    name: String,
    params: Vec<(String, Option<String>)>,
    deps: Vec<String>,
    body: Vec<String>,
}

struct Justfile {
    recipes: Vec<Recipe>,
    /// A column-0 `import` or `mod`: recipes may live in a file this read does not open.
    has_import: bool,
}

fn analyse(text: &str) -> Smoke {
    let jf = parse(text);
    let Some(smoke) = jf.recipes.iter().find(|r| r.name == "verify-smoke") else {
        return if jf.has_import {
            Smoke::Undecided(
                "no verify-smoke recipe, and the justfile imports or mounts another".to_owned(),
            )
        } else {
            Smoke::NoRecipe
        };
    };
    if is_stub(smoke) {
        return Smoke::Stub;
    }
    let root = jf
        .recipes
        .iter()
        .find(|r| r.body.iter().any(|l| holds_floor_line(l)))
        .or_else(|| jf.recipes.iter().find(|r| r.name == "ci"))
        .or_else(|| jf.recipes.iter().find(|r| r.name == "check"));
    let Some(root) = root else {
        return Smoke::Undecided(
            "no recipe holds the floor line, and there is no ci or check".to_owned(),
        );
    };

    let by_name: HashMap<&str, &Recipe> = jf
        .recipes
        .iter()
        .rev()
        .map(|r| (r.name.as_str(), r))
        .collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut queue: VecDeque<&Recipe> = VecDeque::from([root]);
    let mut unresolved = false;
    while let Some(r) = queue.pop_front() {
        if !seen.insert(r.name.as_str()) {
            continue;
        }
        let (names, unres) = body_calls(r);
        unresolved |= unres;
        for n in r.deps.iter().chain(names.iter()) {
            if let Some(next) = by_name.get(n.as_str()) {
                queue.push_back(next);
            }
        }
    }
    if seen.contains("verify-smoke") {
        Smoke::Pass(root.name.clone())
    } else if unresolved || jf.has_import {
        Smoke::Undecided(format!(
            "verify-smoke is not reached from {}, but a `just` call there names no recipe, or the justfile imports another",
            root.name
        ))
    } else {
        Smoke::NotInGate(root.name.clone())
    }
}

fn parse(text: &str) -> Justfile {
    let mut jf = Justfile {
        recipes: Vec::new(),
        has_import: false,
    };
    let mut open = false;
    for line in text.lines() {
        if line.starts_with([' ', '\t']) {
            let t = line.trim();
            if open
                && !t.is_empty()
                && let Some(r) = jf.recipes.last_mut()
            {
                r.body.push(t.to_owned());
            }
            continue;
        }
        if line.is_empty() || line.starts_with(['#', '[']) {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        if matches!(first, "import" | "import?" | "mod" | "mod?") {
            jf.has_import = true;
            open = false;
            continue;
        }
        match parse_header(line) {
            Some(r) => {
                jf.recipes.push(r);
                open = true;
            }
            None => open = false,
        }
    }
    jf
}

/// Splits on whitespace outside quotes and parentheses, keeping quotes in the tokens.
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    for c in s.chars() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None if matches!(c, '\'' | '"' | '`') => {
                quote = Some(c);
                cur.push(c);
            }
            None if c == '(' => {
                depth += 1;
                cur.push(c);
            }
            None if c == ')' => {
                depth = depth.saturating_sub(1);
                cur.push(c);
            }
            None if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn is_ident(s: &str) -> bool {
    let mut it = s.chars();
    it.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && it.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn unquote(s: &str) -> Option<String> {
    let mut it = s.chars();
    let (first, last) = (it.next()?, s.chars().next_back()?);
    (s.chars().count() >= 2 && first == last && matches!(first, '\'' | '"'))
        .then(|| s.chars().skip(1).take(s.chars().count() - 2).collect())
}

/// A column-0 recipe header, or None for an assignment, `set`, `alias` or anything else.
fn parse_header(line: &str) -> Option<Recipe> {
    let mut quote: Option<char> = None;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None if matches!(c, '\'' | '"' | '`') => quote = Some(c),
            None if c == ':' => {
                colon = Some(i);
                break;
            }
            None => {}
        }
    }
    let i = colon?;
    let (left, right) = (line.get(..i)?, line.get(i + 1..)?);
    if right.starts_with('=') {
        return None;
    }
    let mut left_tokens = tokens(left).into_iter();
    let name = left_tokens.next()?;
    let name = name.trim_start_matches('@').to_owned();
    if !is_ident(&name) {
        return None;
    }
    let params = left_tokens
        .map(|t| {
            let t = t.trim_start_matches(['+', '*', '$']);
            match t.split_once('=') {
                Some((n, d)) => (n.to_owned(), unquote(d)),
                None => (t.to_owned(), None),
            }
        })
        .collect();
    let mut deps = Vec::new();
    for t in tokens(right) {
        if t.starts_with('#') {
            break;
        }
        if t == "&&" {
            continue;
        }
        let inner = t.trim_start_matches('(');
        if let Some(n) = inner.split_whitespace().next() {
            let n = n.trim_end_matches(')');
            if is_ident(n) {
                deps.push(n.to_owned());
            }
        }
    }
    Some(Recipe {
        name,
        params,
        deps,
        body: Vec::new(),
    })
}

fn strip_marks(line: &str) -> &str {
    line.trim().trim_start_matches(['@', '-']).trim_start()
}

/// Only `@` (quiet) is stripped. `-` is just's ignore-errors mark: a floor line carrying
/// it cannot fail the recipe, so it is not the gate and roots nothing.
fn holds_floor_line(line: &str) -> bool {
    let l = line.trim().trim_start_matches('@').trim_start();
    if l.starts_with(['#', '-']) {
        return false;
    }
    let toks: Vec<&str> = l.split_whitespace().collect();
    toks.windows(3).any(|w| {
        matches!(w, [p, "floor", "check"] if Path::new(p).file_name().is_some_and(|n| n == "puck"))
    })
}

fn has_meta(s: &str) -> bool {
    ["|", ";", "&&", "$(", "`", "<", ">"]
        .iter()
        .any(|m| s.contains(m))
}

/// A line that spawns nothing: the spec's no-op list. A line holding a pipe, a
/// separator, a command substitution or a redirect is never one, so `echo ok | x` and
/// `echo $(x)` are real.
fn is_noop(raw: &str) -> bool {
    let l = strip_marks(raw);
    if l.starts_with('#') {
        return true;
    }
    // A trailing shell comment (`exit 0 # todo`) says nothing about what runs.
    let l = l
        .find(" #")
        .and_then(|i| l.get(..i))
        .map_or(l, str::trim_end);
    if matches!(l, "if true; then" | "else" | "fi") {
        return true;
    }
    if let Some(words) = l
        .strip_prefix("if true; then echo ")
        .and_then(|r| r.strip_suffix("; fi"))
    {
        return !has_meta(words);
    }
    if has_meta(l) {
        return false;
    }
    let mut it = l.split_whitespace();
    match it.next() {
        Some(":" | "set" | "echo" | "printf" | "true") => true,
        Some("exit") => match (it.next(), it.next()) {
            (None, _) => true,
            (Some(n), None) => n.chars().all(|c| c.is_ascii_digit()),
            _ => false,
        },
        _ => false,
    }
}

fn is_stub(r: &Recipe) -> bool {
    if r.body.is_empty() {
        r.deps.is_empty()
    } else {
        r.body.iter().all(|l| is_noop(l))
    }
}

/// Recipe names a recipe's body calls through `just`, and whether any `just` call there
/// names no recipe. `just {{param}}` resolves through the parameter's quoted default.
fn body_calls(r: &Recipe) -> (Vec<String>, bool) {
    let mut names = Vec::new();
    let mut unresolved = false;
    for line in r.body.iter().filter(|l| !strip_marks(l).starts_with('#')) {
        for (i, _) in line.match_indices("just") {
            let before = line.get(..i).and_then(|b| b.chars().next_back());
            let after = line.get(i + 4..).unwrap_or_default();
            let boundary_before =
                before.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.')));
            let boundary_after = after.chars().next().is_none_or(char::is_whitespace);
            if !boundary_before || !boundary_after {
                continue;
            }
            match called_name(after, r) {
                Some(n) => names.push(n),
                None => unresolved = true,
            }
        }
    }
    (names, unresolved)
}

fn called_name(after_just: &str, r: &Recipe) -> Option<String> {
    let mut rest = after_just.trim_start();
    while rest.starts_with('-') {
        rest = rest
            .split_once(char::is_whitespace)
            .map_or("", |(_, t)| t.trim_start());
    }
    if let Some(inner) = rest.strip_prefix("{{") {
        let param = inner.split_once("}}")?.0.trim();
        return r
            .params
            .iter()
            .find(|(n, _)| n == param)
            .and_then(|(_, d)| d.clone())
            .filter(|d| is_ident(d));
    }
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .collect();
    is_ident(&name).then_some(name)
}

// ------------------------------------------------------------------ the verb

fn check(args: &CheckArgs) -> i32 {
    let (claude, hooks, smoke) = match locate() {
        None => (
            Line::not_a_repo("claude-md", "not inside a git work tree, or git cannot run"),
            Line::not_a_repo("hooks", "not inside a git work tree, or git cannot run"),
            Line::not_a_repo("smoke", "not inside a git work tree, or git cannot run"),
        ),
        Some(repo) => {
            let idx = index(&repo);
            (
                check_claude_md(&repo, &idx),
                check_hooks(&repo, &idx),
                check_smoke(&repo, &idx, args.no_runnable.as_deref()),
            )
        }
    };

    println!("{}", claude.render());
    println!("{}", hooks.render());
    // R1: not built. This line counts nowhere and nothing runs.
    println!("FLOOR secret-scan HELD - not checked");
    println!("{}", smoke.render());

    let all = [&claude, &hooks, &smoke];
    let count = |s: Status| all.iter().filter(|l| l.status == s).count();
    let (red, undecided, declared) = (
        count(Status::Red),
        count(Status::Undecided),
        count(Status::Declared),
    );
    let verdict = if red > 0 || undecided > 0 {
        "FAIL"
    } else {
        "PASS"
    };
    println!(
        "GATE floor-partial {verdict} red={red} undecided={undecided} declared={declared} held=secret-scan"
    );
    if red > 0 {
        1
    } else if undecided > 0 {
        2
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_renders_controls_as_hex_and_leaves_text() {
        assert_eq!(escape("a\nb\u{1b}[0m"), "a\\x0ab\\x1b[0m");
        assert_eq!(escape("plain/path"), "plain/path");
        assert_eq!(escape("a\u{202e}b"), "a\\u{202e}b");
    }

    #[test]
    fn a_comment_only_body_is_a_stub() {
        let jf = parse("verify-smoke:\n    # nothing yet\n    @echo hi\n");
        assert!(is_stub(&jf.recipes[0]));
    }

    #[test]
    fn analyse_passes_a_reached_recipe_and_names_the_root_when_unreached() {
        let reached = "ci: verify-smoke\n    puck floor check\n\nverify-smoke:\n    ./t --go\n";
        assert_eq!(analyse(reached), Smoke::Pass("ci".to_owned()));
        let unreached = "ci:\n    puck floor check\n\nverify-smoke:\n    ./t --go\n";
        assert_eq!(analyse(unreached), Smoke::NotInGate("ci".to_owned()));
    }
}
