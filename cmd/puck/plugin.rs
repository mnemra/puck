//! plugin — checks over this plugin's own agent, skill and command
//! definitions (#3946, first piece of #3997). Replaces
//! `scripts/check-frontmatter.py`.
//!
//! Six verbs, one loader, one exclusions file (`plugin-checks.toml`):
//!
//! - `check-frontmatter` — every agent, skill and command opens and closes a
//!   `---` fence, holds only `key: value` lines, and carries `name` and
//!   `description` (the old script's checks; `claude plugin validate
//!   --strict` misses an absent `name`).
//! - `check-skeleton` — an agent definition's top-level blocks follow
//!   `agent-design`'s `<skeleton>`: the seven names in order, `command-scope`
//!   where it holds `Bash`, `memory` where it declares `memory:`, extras only
//!   between the first standard block and `push-back-when`, which stays last.
//! - `check-roster` — every agent definition has a row in the roster index,
//!   and every hard-coded dispatch string resolves to a definition.
//! - `check-preload` — a skill that declares `agent-preload: never` appears
//!   in no agent's `skills:` list.
//! - `check-collisions` — no command shares an invoked name with a skill,
//!   across both roots together (#4230). A command shadows a same-named skill,
//!   so the skill body never reaches context and nothing reports it.
//! - `check-readonly-agents` — the mail reader `Sift` stays read-only (#4529):
//!   `plugin-public/agents/Sift.md` exists, its `tools:` is EXACTLY the four
//!   Gmail read tools, and its keys are within {name, description, model,
//!   color, tools}; no other agent names a Gmail connector tool; no agent but
//!   the launched actor omits `tools:` (an absent list grants every tool,
//!   connector included). Keyed on the permitted names, not on forbidden ones.
//!   Reads no exclusions file and has none: a per-file excuse would disable the
//!   bar. It reads every agent through R11's layers 1 and 2
//!   (`canon_record_check_core::agent_block`: the line grammar, then the parsed
//!   document; rule 6, `name` = file stem, is left to this verb's own `name`
//!   finding), not through the flat reader below. It exits 2 on any agent they
//!   refuse (a continuation or block-list line, a `>`/`|` scalar, a quote,
//!   `---` inside a line, a colon-space inside a plain value, `*`, a
//!   space-separated list, `null`/`true`/`false` as a roster), so it does not
//!   depend on `check-records` having run. Its tools list is the parsed
//!   document's, never the line's. `advisor` is held by every subagent and `tools:` cannot remove it, so this
//!   check cannot pin it; that stays prose in `Sift.md`.
//!
//!   The check covers `tools:` in `plugin-public/agents/*.md` and
//!   `plugin-private/agents/*.md` only. It does not stop `general-purpose` or
//!   other built-ins, a `--agents` definition, a user or project agent, or a
//!   dispatched `puck:Puck` from reading mail. It proves a property of the
//!   definition tree, not that only Sift reads mail.
//!
//!   Two absences are allowed, for every verb: `plugin-private/` itself (a
//!   public copy) with its floors, and `plugin-private/agents/` with that
//!   root's agent floor (#4769); an existing `agents/` keeps every requirement
//!   and floor. "Absent" is `NotFound` from `symlink_metadata`: a file, a
//!   dangling link or an empty directory there is exit 2. Where
//!   `plugin-private/` and `team/ROSTER.md` are both absent, `check-roster`
//!   checks dispatch strings only and says that rows were not checked.
//!
//! Range is the source trees on DISK, not the staged `plugin/` the Python
//! script read. Staging takes its file list from the git index and each
//! file's content from the working tree, so the shipped set is a subset of
//! what this check reads: an untracked or gitignored file in either tree is
//! checked here though it would not ship. The guards for that gap are
//! `scripts/check_untracked_plugin_sources.py` (fails on an untracked file in
//! either tree) and `just package`'s clean-tree refusal; this check does not
//! replace them, and needs no `stage-plugin` first. Opt-out polarity: every
//! agent, skill and command file in both roots is checked; an exclusion
//! (`plugin-checks.toml`) names one rule and one file and carries a reason,
//! and reconciles both ways (a gone path or a finding that no longer exists
//! fails). Exit codes: 0 clean, 1 findings, 2 the check could not run
//! (unreadable input, a symlink, malformed exclusions, zero files in range, or
//! — for `check-skeleton`, `check-roster`, `check-preload`,
//! `check-collisions` and `check-readonly-agents` — frontmatter they cannot
//! read; the last reads it by R11's stricter grammar, below).
//!
//! The frontmatter reader is deliberately flat: top-level `key: value`, an
//! inline `[a, b]` list, a comma list, a `- item` block list, and indented
//! continuation lines. ⚠ It can still misread silently: `Entry::list` and
//! `Entry::scalar` ignore the continuation lines of a key whose inline value is
//! non-empty, so `tools: a,` followed by an indented `Bash` reads as `[a]`. The
//! five older verbs (`check-frontmatter`, `check-skeleton`, `check-roster`,
//! `check-preload`, `check-collisions`) accept that; `check-readonly-agents`
//! does not use this reader. No YAML crate is added for it (the one in the
//! workspace is pinned to a spec and referenced from `canon-record-check-core`
//! only).
//!
//! ⚠ What a clean run means. `check-skeleton` keys on block NAMES and ORDER;
//! it cannot tell which standard block an extra block extends, nor whether a
//! block earns its place. `check-roster` finds `puck:<ident>` and
//! `subagent_type` strings; a dispatch written any other way is unseen.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Subcommand};

use crate::session_agent::SESSION_AGENT_STEM;

/// An absent root is an unchecked population, not an empty one, so
/// `plugin-public` is required. The two waivers are `load`'s.
const ROOTS: [&str; 2] = ["plugin-public", "plugin-private"];

/// `agent-design`'s `<skeleton>`, in order.
const STANDARD_BLOCKS: [&str; 7] = [
    "role",
    "persona",
    "stance",
    "output",
    "command-scope",
    "memory",
    "push-back-when",
];
const LAST_BLOCK: &str = "push-back-when";

/// The frontmatter key by which a skill refuses to be preloaded into an
/// agent's `skills:` list, and its one accepted value.
const PRELOAD_KEY: &str = "agent-preload";
const PRELOAD_REFUSED: &str = "never";

const SKILL_FILE: &str = "SKILL.md";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verb {
    Frontmatter,
    Skeleton,
    Roster,
    Preload,
}

/// Every rule a verb can raise: (id, owning verb, may an exclusion excuse it).
/// `preload-refused` and every skeleton rule are absolute: `canon-review` is
/// never preloaded and the skeleton has one exemption, the launched actor, so
/// a per-file exclusion would disable the control rather than widen it
/// (control-integrity CI5). Only the two roster rules are excusable. A structural defect in a file's frontmatter, an unclosed block and a stale
/// launched-actor exemption are never excusable - excusing them would hide
/// the very thing the check exists to see.
const RULES: [(&str, Verb, bool); 19] = [
    ("frontmatter-no-open-fence", Verb::Frontmatter, false),
    ("frontmatter-unclosed", Verb::Frontmatter, false),
    ("frontmatter-bad-line", Verb::Frontmatter, false),
    ("frontmatter-bad-value", Verb::Frontmatter, false),
    ("frontmatter-duplicate-key", Verb::Frontmatter, false),
    ("frontmatter-missing-key", Verb::Frontmatter, false),
    ("skeleton-no-blocks", Verb::Skeleton, false),
    ("skeleton-missing-command-scope", Verb::Skeleton, false),
    ("skeleton-missing-memory", Verb::Skeleton, false),
    ("skeleton-order", Verb::Skeleton, false),
    ("skeleton-duplicate", Verb::Skeleton, false),
    ("skeleton-misplaced-extra", Verb::Skeleton, false),
    ("skeleton-unbalanced", Verb::Skeleton, false),
    ("skeleton-exemption-stale", Verb::Skeleton, false),
    ("roster-no-entry", Verb::Roster, true),
    ("roster-dangling-dispatch", Verb::Roster, true),
    ("roster-duplicate-name", Verb::Roster, false),
    ("preload-refused", Verb::Preload, false),
    ("preload-bad-value", Verb::Preload, false),
];
/// Raised only through `--expect-refusing`, which an exclusion cannot reach:
/// the flag is the call-site floor, and excusing it would defeat the floor.
const RULE_PRELOAD_KEY_MISSING: &str = "preload-key-missing";
/// A skill carries the refusal key but `--expect-refusing` does not name it.
const RULE_PRELOAD_KEY_UNEXPECTED: &str = "preload-key-unexpected";
/// A command and a skill answer to the same invoked name. Absolute, like the
/// other non-excusable rules: an exclusion would re-open the silent shadowing.
const RULE_NAME_COLLISION: &str = "name-collision";
/// The `check-readonly-agents` rules. Like `RULE_NAME_COLLISION`, absent from
/// `RULES`: that verb reads no exclusions, so none of them can be excused.
const RULE_SIFT_MISSING: &str = "readonly-sift-missing";
const RULE_SIFT_TOOLS: &str = "readonly-sift-tools";
const RULE_SIFT_KEY: &str = "readonly-sift-key";
const RULE_GMAIL_GRANT: &str = "readonly-gmail-grant";
const RULE_TOOLS_ABSENT: &str = "readonly-tools-absent";

/// The mail reader and the only agent allowed a Gmail connector tool.
const SIFT_PATH: &str = "plugin-public/agents/Sift.md";
const SIFT_NAME: &str = "Sift";
/// Sift's complete tool list. Set equality: a fifth name, a missing name or a
/// duplicate each fail.
const SIFT_TOOLS: [&str; 4] = [
    "mcp__claude_ai_Gmail__get_message",
    "mcp__claude_ai_Gmail__get_thread",
    "mcp__claude_ai_Gmail__list_labels",
    "mcp__claude_ai_Gmail__search_threads",
];
/// The only frontmatter keys Sift may declare: an allowlist, so a key added by
/// a future harness version fails until reviewed. The ones that matter today:
/// `memory:` appends Read/Write/Edit, `skills:` injects bodies, and
/// `mcpServers` is refused although plugin agents ignore it, because a
/// definition declaring one has left the reviewed shape.
const SIFT_KEYS: [&str; 5] = ["name", "description", "model", "color", "tools"];
/// Prefix of every Gmail connector tool. No trailing `__`: the bare server
/// name grants the whole server, so it must match too (fails closed).
const GMAIL_PREFIX: &str = "mcp__claude_ai_Gmail";

/// `puck plugin <verb>` actions.
#[derive(Subcommand, Debug)]
pub enum PluginAction {
    // #3946
    /// check-frontmatter - fail any agent, skill or command whose frontmatter
    /// is not a closed `---` block of `key: value` lines carrying `name` and
    /// `description`. Wired into `just ci` (`ci-repo`).
    #[command(name = "check-frontmatter")]
    Frontmatter(Scope),
    // #3946
    /// check-skeleton - fail any dispatched agent definition whose blocks
    /// break the seven-name skeleton; no rule is excusable. The
    /// launched session actor is exempt. Wired into `just ci` (`ci-repo`).
    #[command(name = "check-skeleton")]
    Skeleton(Scope),
    // #3946
    /// check-roster - fail an agent definition with no roster-index row, and
    /// any `puck:<name>` / `subagent_type` string that resolves to nothing.
    /// Wired into `just ci` (`ci-repo`).
    #[command(name = "check-roster")]
    Roster {
        #[command(flatten)]
        scope: Scope,
        #[command(flatten)]
        excluded: ExcludeFile,

        /// The roster index. Defaults to `<repo-root>/team/ROSTER.md`.
        #[arg(long)]
        roster: Option<PathBuf>,
    },
    // #3946
    /// check-preload - fail any agent whose `skills:` list names a skill that
    /// declares `agent-preload: never`. Wired into `just ci`
    /// (`ci-repo`).
    #[command(name = "check-preload")]
    Preload {
        #[command(flatten)]
        scope: Scope,

        /// A skill that MUST carry `agent-preload: never`. Repeatable and
        /// required: without it, deleting the key from a skill silently
        /// shrinks the refused set to nothing and the check still passes.
        #[arg(long, required = true)]
        expect_refusing: Vec<String>,
    },
    // #4230
    /// check-collisions - fail any command whose invoked name equals a
    /// skill's, across `plugin-public` and `plugin-private` together:
    /// the command shadows the skill and the skill body never loads. Wired
    /// into `just ci` (`ci-repo`).
    #[command(name = "check-collisions")]
    Collisions(Scope),
    // #4529; the frontmatter grammar is R11's.
    /// check-readonly-agents - fail unless `plugin-public/agents/Sift.md`
    /// holds exactly the four Gmail read tools and only the keys name,
    /// description, model, color and tools, no other agent names a Gmail tool,
    /// and no agent but the launched actor omits `tools:`. An agent the
    /// frontmatter grammar refuses is exit 2. Reads no exclusions. Wired
    /// into `just ci` (`ci-repo`).
    #[command(name = "check-readonly-agents")]
    ReadonlyAgents(Scope),
}

/// The exclusions file. Only on `check-roster`: it is the one verb with an
/// excusable rule, so a flag elsewhere would be accepted and ignored.
#[derive(Args, Debug)]
pub struct ExcludeFile {
    /// Exclusions file (TOML). Defaults to `<repo-root>/plugin-checks.toml`.
    #[arg(long)]
    exclusions: Option<PathBuf>,
}

/// What every verb needs: where to look and the
/// positive-control floors (`skill check-limits --min-skills-per-root`
/// precedent). Required, so each threshold is visible at the call site.
#[derive(Args, Debug)]
pub struct Scope {
    /// Repository root holding `plugin-public` and `plugin-private`.
    /// Required - never derived from CWD.
    #[arg(long)]
    repo_root: PathBuf,

    /// Fewer agent definitions than this under EITHER root is exit 2, except
    /// that an absent `plugin-private/agents/` waives that root's floor; an
    /// existing one keeps it.
    #[arg(long)]
    min_agents: usize,

    /// Fewer `SKILL.md` files than this under EITHER root is exit 2, except
    /// that an absent `plugin-private/` skips that root's skills floor with
    /// the rest of the root.
    #[arg(long)]
    min_skills: usize,

    /// Fewer command files than this in total is exit 2 (`plugin-private` has no
    /// `commands/`, so it cannot be floored per root).
    #[arg(long)]
    min_commands: usize,
}

/// Returns the process exit code directly so a finding (1) and an inoperable
/// check (2) stay distinct, as in `skill check-limits`.
pub fn run(action: PluginAction) -> Result<i32> {
    Ok(match action {
        PluginAction::Frontmatter(scope) => {
            report("check-frontmatter", run_frontmatter(&scope), |n| {
                format!("{n} file(s)")
            })
        }
        PluginAction::Skeleton(scope) => report("check-skeleton", run_skeleton(&scope), |n| {
            format!("{n} agent(s)")
        }),
        PluginAction::Roster {
            scope,
            excluded,
            roster,
        } => report("check-roster", run_roster(&scope, &excluded, roster), |n| {
            format!("{n} agent(s)")
        }),
        PluginAction::Preload {
            scope,
            expect_refusing,
        } => report(
            "check-preload",
            run_preload(&scope, &expect_refusing),
            |n| format!("{n} agent(s)"),
        ),
        PluginAction::Collisions(scope) => {
            report("check-collisions", run_collisions(&scope), |n| {
                format!("{n} command(s)")
            })
        }
        PluginAction::ReadonlyAgents(scope) => {
            report("check-readonly-agents", run_readonly(&scope), |n| {
                format!("{n} agent(s)")
            })
        }
    })
}

/// A verb's result: findings plus the size of the range it covered.
struct Outcome {
    findings: Vec<Finding>,
    checked: usize,
    /// Appended to the ok line, e.g. `, 9 dispatch string(s) resolved`.
    extra: String,
}

fn report(verb: &str, result: Result<Outcome>, describe: impl Fn(usize) -> String) -> i32 {
    match result {
        Ok(o) if o.findings.is_empty() => {
            println!("plugin {verb}: ok ({}{})", describe(o.checked), o.extra);
            0
        }
        Ok(o) => {
            for f in &o.findings {
                println!("{f}");
            }
            println!(
                "plugin {verb}: {} violation(s) ({}{})",
                o.findings.len(),
                describe(o.checked),
                o.extra
            );
            1
        }
        Err(e) => {
            eprintln!("plugin {verb}: cannot run: {e:#}");
            2
        }
    }
}

// ───────────────────────────── Findings ────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    /// Repo-relative, `/`-separated.
    file: String,
    /// 1-based.
    line: Option<usize>,
    rule: &'static str,
    detail: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(n) => write!(f, "{}:{n}: {}: {}", self.file, self.rule, self.detail),
            None => write!(f, "{}: {}: {}", self.file, self.rule, self.detail),
        }
    }
}

fn finding(file: &str, line: Option<usize>, rule: &'static str, detail: String) -> Finding {
    Finding {
        file: file.to_owned(),
        line,
        rule,
        detail,
    }
}

// ───────────────────────────── Frontmatter ─────────────────────────────────

/// One top-level frontmatter key with its inline value and any indented or
/// `-`-led continuation lines (trimmed).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    key: String,
    /// 1-based file line of the key.
    line: usize,
    raw: String,
    cont: Vec<String>,
}

impl Entry {
    fn is_empty(&self) -> bool {
        self.raw.is_empty() && self.cont.is_empty()
    }

    /// A scalar: unquoted, or - for a `>` / `|` block scalar - its
    /// continuation lines joined.
    fn scalar(&self) -> String {
        if self.raw.starts_with(['>', '|']) {
            return self.cont.join(" ");
        }
        unquote(&self.raw)
    }

    /// `[a, b]`, `a, b`, or a block list of `- item` lines.
    fn list(&self) -> Result<Vec<String>, String> {
        if let Some(inner) = self.raw.strip_prefix('[') {
            let inner = inner
                .strip_suffix(']')
                .ok_or_else(|| format!("`{}`: `[` list is never closed", self.key))?;
            return Ok(split_items(inner));
        }
        if self.raw.is_empty() {
            return self
                .cont
                .iter()
                .map(|c| {
                    c.strip_prefix('-')
                        .map(|item| unquote(item.trim()))
                        .ok_or_else(|| {
                            format!("`{}`: block list line is not a `- item`: {c:?}", self.key)
                        })
                })
                .collect();
        }
        Ok(split_items(&self.raw))
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    for q in ['"', '\''] {
        if let Some(inner) = s.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return inner.to_owned();
        }
    }
    s.to_owned()
}

fn split_items(s: &str) -> Vec<String> {
    s.split(',')
        .map(unquote)
        .filter(|item| !item.is_empty())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Parsed {
    entries: Vec<Entry>,
    /// 0-based index of the first line after the closing fence.
    body_start: usize,
}

impl Parsed {
    fn get(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Problem {
    line: Option<usize>,
    rule: &'static str,
    detail: String,
}

fn problem(line: Option<usize>, rule: &'static str, detail: String) -> Problem {
    Problem { line, rule, detail }
}

/// `key: value` -> (key, trimmed value). The colon must be followed by
/// whitespace or end the line: `name:foo` is a plain scalar in YAML, not a
/// mapping, and Claude Code would not read it as a key.
fn split_key_line(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(':')?;
    let key_ok = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let rest_ok = rest.is_empty() || rest.starts_with([' ', '\t']);
    (key_ok && rest_ok).then(|| (key, rest.trim()))
}

fn parse_frontmatter(text: &str) -> Result<Parsed, Vec<Problem>> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return Err(vec![problem(
            Some(1),
            "frontmatter-no-open-fence",
            "does not start with a `---` frontmatter fence".to_owned(),
        )]);
    }
    let Some(close) = lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, l)| l.trim_end() == "---")
        .map(|(i, _)| i)
    else {
        return Err(vec![problem(
            Some(1),
            "frontmatter-unclosed",
            "frontmatter opened with `---` but never closed".to_owned(),
        )]);
    };

    let mut entries: Vec<Entry> = Vec::new();
    let mut problems = Vec::new();
    for (i, line) in lines.iter().enumerate().take(close).skip(1) {
        let n = i + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with([' ', '\t', '-']) {
            match entries.last_mut() {
                Some(e) => e.cont.push(line.trim().to_owned()),
                None => problems.push(problem(
                    Some(n),
                    "frontmatter-bad-line",
                    format!("continuation line before any key: {line:?}"),
                )),
            }
            continue;
        }
        let Some((key, raw)) = split_key_line(line) else {
            problems.push(problem(
                Some(n),
                "frontmatter-bad-line",
                format!("not a `key: value` line: {line:?}"),
            ));
            continue;
        };
        if entries.iter().any(|e| e.key == key) {
            problems.push(problem(
                Some(n),
                "frontmatter-duplicate-key",
                format!("key `{key}` appears more than once"),
            ));
        }
        entries.push(Entry {
            key: key.to_owned(),
            line: n,
            raw: raw.to_owned(),
            cont: Vec::new(),
        });
    }
    let parsed = Parsed {
        entries,
        body_start: close + 1,
    };
    for required in ["name", "description"] {
        if parsed.get(required).is_none_or(Entry::is_empty) {
            problems.push(problem(
                Some(1),
                "frontmatter-missing-key",
                format!("required key `{required}` is absent or empty"),
            ));
        }
    }
    if problems.is_empty() {
        Ok(parsed)
    } else {
        Err(problems)
    }
}

// ───────────────────────────── Components ──────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Agent,
    Skill,
    Command,
}

#[derive(Debug)]
struct Component {
    kind: Kind,
    /// Repo-relative, `/`-separated.
    path: String,
    text: String,
    fm: Result<Parsed, Vec<Problem>>,
}

/// What the skeleton, roster and preload checks read from an agent.
#[derive(Debug)]
struct Agent {
    path: String,
    name: String,
    /// `None` when `tools:` is absent, which means every tool.
    tools: Option<Vec<String>>,
    disallowed: Vec<String>,
    skills: Vec<String>,
    memory_declared: bool,
    body_start: usize,
    text: String,
}

#[derive(Debug)]
struct Skill {
    path: String,
    name: String,
    /// The raw `agent-preload` value, when the key is present.
    preload: Option<String>,
}

fn agent_from(c: &Component, p: &Parsed) -> Result<Agent, Problem> {
    let list_of = |key: &str| -> Result<Option<Vec<String>>, Problem> {
        p.get(key)
            .map(|e| {
                e.list()
                    .map_err(|d| problem(Some(e.line), "frontmatter-bad-value", d))
            })
            .transpose()
    };
    Ok(Agent {
        path: c.path.clone(),
        name: p.get("name").map(Entry::scalar).unwrap_or_default(),
        tools: list_of("tools")?,
        disallowed: list_of("disallowedTools")?.unwrap_or_default(),
        skills: list_of("skills")?.unwrap_or_default(),
        memory_declared: p.get("memory").is_some_and(|e| !e.is_empty()),
        body_start: p.body_start,
        text: c.text.clone(),
    })
}

struct Loaded {
    components: Vec<Component>,
}

/// Sorted directory listing; a symlink or special file is an error, never
/// skipped (a skipped link would read as `ok` while hiding what it points
/// at). `DirEntry::file_type` does not follow links.
fn list_dir(dir: &Path) -> Result<Vec<(String, PathBuf, fs::FileType)>> {
    let mut entries = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("listing {}", dir.display()))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut out = Vec::new();
    for e in entries {
        let ty = e
            .file_type()
            .with_context(|| format!("stat {}", e.path().display()))?;
        if !ty.is_dir() && !ty.is_file() {
            bail!(
                "{} is neither a directory nor a regular file (symlink or special file); \
                 the check does not follow links and will not skip one silently",
                e.path().display()
            );
        }
        out.push((e.file_name().to_string_lossy().into_owned(), e.path(), ty));
    }
    Ok(out)
}

fn read_component(kind: Kind, rel: String, path: &Path) -> Result<Component> {
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let text = String::from_utf8(bytes)
        .map_err(|e| anyhow!("{} is not valid UTF-8: {e}", path.display()))?;
    let fm = parse_frontmatter(&text);
    Ok(Component {
        kind,
        path: rel,
        text,
        fm,
    })
}

/// The root a public copy of the repository drops.
const PRIVATE_ROOT: &str = "plugin-private";
const ROSTER_INDEX: &str = "team/ROSTER.md";

/// Only `NotFound` is an absence; any other stat error is an error.
fn is_absent(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(anyhow!("stat {}: {e}", path.display())),
    }
}

/// Two waivers for every verb, both read with `symlink_metadata` so that only
/// `NotFound` is an absence; a file, a dangling link or an unreadable path is
/// an error:
/// - an absent `plugin-private`, with its floors: a public copy of the
///   repository has no private half;
/// - where `plugin-private` is a real directory, an absent
///   `plugin-private/agents` and that root's agent floor (#4769); an existing
///   `agents/` keeps every requirement and floor.
///
/// A symlinked `plugin-private` is refused on purpose (the root itself is read
/// with `symlink_metadata`; its `agents/`, `skills/` and `commands/` follow
/// links, as `plugin-public`'s do).
fn load(scope: &Scope) -> Result<Loaded> {
    let mut components = Vec::new();
    let mut absent_roots: Vec<&str> = Vec::new();
    // Roots whose `agents/` is absent, so their agent floor is waived (#4769).
    let mut agentless_roots: Vec<&str> = Vec::new();
    for root in ROOTS {
        let base = scope.repo_root.join(root);
        if root == PRIVATE_ROOT {
            match fs::symlink_metadata(&base) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    absent_roots.push(root);
                    continue;
                }
                Err(e) => bail!("stat {}: {e}", base.display()),
                Ok(m) if !m.is_dir() => bail!(
                    "{} is not a directory; the private source root is required",
                    base.display()
                ),
                Ok(_) => {}
            }
        }
        for (dirname, kind, required) in [
            ("agents", Kind::Agent, true),
            ("skills", Kind::Skill, true),
            ("commands", Kind::Command, false),
        ] {
            let dir = base.join(dirname);
            // Sift was the last private agent and git cannot track an empty
            // directory, so an ABSENT `plugin-private/agents` is legitimate.
            // Absence only, read with `symlink_metadata`: an empty directory,
            // a file or a dangling link there keeps every requirement.
            if root == PRIVATE_ROOT
                && kind == Kind::Agent
                && matches!(fs::symlink_metadata(&dir),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            {
                agentless_roots.push(root);
                continue;
            }
            if !dir.is_dir() {
                if required {
                    // The root guard's split: a file or dangling link is not
                    // "does not exist", and the message must not say it is.
                    match fs::symlink_metadata(&dir) {
                        Ok(_) => bail!("{} is not a directory", dir.display()),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                            bail!("{} does not exist", dir.display())
                        }
                        Err(e) => bail!("stat {}: {e}", dir.display()),
                    }
                }
                continue;
            }
            for (name, path, ty) in list_dir(&dir)? {
                let rel = format!("{root}/{dirname}/{name}");
                match kind {
                    Kind::Skill if ty.is_dir() => {
                        let skill_md = path.join(SKILL_FILE);
                        // `symlink_metadata` so a link at SKILL.md is seen.
                        match fs::symlink_metadata(&skill_md) {
                            Ok(meta) if meta.is_file() => components.push(read_component(
                                kind,
                                format!("{rel}/{SKILL_FILE}"),
                                &skill_md,
                            )?),
                            Ok(_) => bail!(
                                "{} is not a regular file; the check will not follow or skip it",
                                skill_md.display()
                            ),
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                            Err(e) => bail!("stat {}: {e}", skill_md.display()),
                        }
                    }
                    Kind::Agent | Kind::Command if ty.is_file() && name.ends_with(".md") => {
                        components.push(read_component(kind, rel, &path)?);
                    }
                    // A subdirectory is refused, never skipped: the harness
                    // invokes `commands/utils/helper.md` as `/helper`, so a
                    // skipped one would be an unchecked population.
                    Kind::Agent | Kind::Command if ty.is_dir() => bail!(
                        "{} is a directory under `{dirname}/`; the check does not descend into \
                         it and will not skip it silently",
                        path.display()
                    ),
                    _ => {}
                }
            }
        }
    }
    // Agents and skills are floored PER ROOT, as `skill check-limits` does: a
    // summed floor lets one emptied root hide behind the other. Commands are
    // floored in total, since `plugin-private` has no `commands/` at all.
    let count = |kind: Kind, root: Option<&str>| {
        components
            .iter()
            .filter(|c| c.kind == kind && root.is_none_or(|r| c.path.starts_with(&format!("{r}/"))))
            .count()
    };
    for (kind, label, floor, per_root) in [
        (Kind::Agent, "agent definition", scope.min_agents, true),
        (Kind::Skill, "SKILL.md", scope.min_skills, true),
        (Kind::Command, "command", scope.min_commands, false),
    ] {
        let scopes: Vec<Option<&str>> = if per_root {
            ROOTS
                .iter()
                .copied()
                .filter(|r| !absent_roots.contains(r))
                .map(Some)
                .collect()
        } else {
            vec![None]
        };
        for root in scopes {
            if kind == Kind::Agent && root.is_some_and(|r| agentless_roots.contains(&r)) {
                continue;
            }
            let found = count(kind, root);
            if found == 0 || found < floor {
                bail!(
                    "found {found} {label} file(s) under {}, below the required {} \
                     (zero is never a pass); refusing to pass over an emptied range",
                    root.unwrap_or("both roots"),
                    floor.max(1)
                );
            }
        }
    }
    Ok(Loaded { components })
}

impl Loaded {
    fn of(&self, kind: Kind) -> impl Iterator<Item = &Component> {
        self.components.iter().filter(move |c| c.kind == kind)
    }

    /// Frontmatter the other three verbs can read, or an error: they cannot
    /// judge a file they cannot parse, and `check-frontmatter` is where that
    /// is reported.
    fn agents(&self) -> Result<Vec<Agent>> {
        self.of(Kind::Agent)
            .map(|c| {
                let p = c.fm.as_ref().map_err(|ps| unreadable(&c.path, ps))?;
                agent_from(c, p).map_err(|pr| unreadable(&c.path, &[pr]))
            })
            .collect()
    }

    fn skills(&self) -> Result<Vec<Skill>> {
        self.of(Kind::Skill)
            .map(|c| {
                let p = c.fm.as_ref().map_err(|ps| unreadable(&c.path, ps))?;
                Ok(Skill {
                    path: c.path.clone(),
                    name: p.get("name").map(Entry::scalar).unwrap_or_default(),
                    preload: p.get(PRELOAD_KEY).map(Entry::scalar),
                })
            })
            .collect()
    }
}

fn unreadable(path: &str, problems: &[Problem]) -> anyhow::Error {
    let first = problems
        .first()
        .map(|p| format!("{}: {}", p.rule, p.detail))
        .unwrap_or_default();
    anyhow!("{path}: frontmatter cannot be read ({first}); run `puck plugin check-frontmatter`")
}

// ───────────────────────────── Exclusions ──────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
struct Exclusion {
    rule: &'static str,
    file: String,
    reason: String,
}

fn rule_entry(id: &str) -> Option<&'static (&'static str, Verb, bool)> {
    RULES.iter().find(|(r, _, _)| *r == id)
}

fn parse_exclusions(text: &str) -> Result<Vec<Exclusion>> {
    let table: toml::Table = text.parse().context("parsing exclusions TOML")?;
    if let Some(key) = table.keys().find(|k| k.as_str() != "exclude") {
        bail!("unknown top-level key `{key}` (only `[[exclude]]` entries are allowed)");
    }
    let Some(entries) = table.get("exclude") else {
        return Ok(Vec::new());
    };
    let entries = entries
        .as_array()
        .ok_or_else(|| anyhow!("`exclude` must be an array of tables (`[[exclude]]`)"))?;
    let mut out = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let n = i + 1;
        let t = entry
            .as_table()
            .ok_or_else(|| anyhow!("exclude #{n}: not a table"))?;
        if let Some(key) = t
            .keys()
            .find(|k| !matches!(k.as_str(), "rule" | "file" | "reason"))
        {
            bail!("exclude #{n}: unknown key `{key}`");
        }
        let string = |key: &str| -> Result<&str> {
            t.get(key)
                .and_then(toml::Value::as_str)
                .ok_or_else(|| anyhow!("exclude #{n}: `{key}` must be a string"))
        };
        let rule_name = string("rule")?;
        let Some((rule, _, excusable)) = rule_entry(rule_name) else {
            bail!("exclude #{n}: unknown rule `{rule_name}`");
        };
        if !excusable {
            bail!(
                "exclude #{n}: rule `{rule_name}` can never be excluded \
                 (it reports a structural defect the check exists to see)"
            );
        }
        // A missing reason surfaces as a finding, like an empty one.
        let reason = match t.get("reason") {
            None => String::new(),
            Some(v) => v
                .as_str()
                .ok_or_else(|| anyhow!("exclude #{n}: `reason` must be a string"))?
                .to_owned(),
        };
        out.push(Exclusion {
            rule,
            file: string("file")?.to_owned(),
            reason,
        });
    }
    Ok(out)
}

fn load_exclusions(scope: &Scope, excluded: &ExcludeFile) -> Result<Vec<Exclusion>> {
    let path = excluded
        .exclusions
        .clone()
        .unwrap_or_else(|| scope.repo_root.join("plugin-checks.toml"));
    let text = fs::read_to_string(&path)
        .with_context(|| format!("reading exclusions file {}", path.display()))?;
    parse_exclusions(&text).with_context(|| format!("in {}", path.display()))
}

/// Reconciles this verb's exclusions against reality and drops the findings
/// they excuse. `range` is every file path a finding of this verb may name.
fn apply_exclusions(
    verb: Verb,
    range: &BTreeSet<String>,
    findings: Vec<Finding>,
    exclusions: &[Exclusion],
) -> Vec<Finding> {
    let mine: Vec<&Exclusion> = exclusions
        .iter()
        .filter(|e| rule_entry(e.rule).is_some_and(|(_, v, _)| *v == verb))
        .collect();
    let mut out = Vec::new();
    for (i, ex) in mine.iter().enumerate() {
        let at = |rule: &'static str, detail: String| finding(&ex.file, None, rule, detail);
        if ex.reason.trim().is_empty() {
            out.push(at(
                "exclusion-no-reason",
                format!("exclusion of `{}` has an empty reason", ex.rule),
            ));
        }
        if mine
            .iter()
            .take(i)
            .any(|e| e.rule == ex.rule && e.file == ex.file)
        {
            out.push(at(
                "exclusion-duplicate",
                format!(
                    "`{}` is excluded for this file by more than one entry",
                    ex.rule
                ),
            ));
        }
        if !range.contains(&ex.file) {
            out.push(at(
                "exclusion-missing-path",
                "no file in this check's range exists at this path".to_owned(),
            ));
        } else if !findings
            .iter()
            .any(|f| f.rule == ex.rule && f.file == ex.file)
        {
            out.push(at(
                "exclusion-stale",
                format!("excuses `{}` but the file no longer raises it", ex.rule),
            ));
        }
    }
    out.extend(
        findings
            .into_iter()
            .filter(|f| !mine.iter().any(|e| e.rule == f.rule && e.file == f.file)),
    );
    out
}

// ───────────────────────────── check-frontmatter ───────────────────────────

fn run_frontmatter(scope: &Scope) -> Result<Outcome> {
    let loaded = load(scope)?;
    let mut findings = Vec::new();
    for c in &loaded.components {
        let problems = match &c.fm {
            Err(ps) => ps.clone(),
            Ok(p) if c.kind == Kind::Agent => agent_from(c, p).err().into_iter().collect(),
            Ok(_) => Vec::new(),
        };
        findings.extend(
            problems
                .into_iter()
                .map(|p| finding(&c.path, p.line, p.rule, p.detail)),
        );
    }
    Ok(Outcome {
        findings,
        checked: loaded.components.len(),
        extra: String::new(),
    })
}

// ───────────────────────────── check-skeleton ──────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
struct Block {
    name: String,
    /// 1-based.
    line: usize,
}

/// `<name>` / `</name>` alone on a column-0 line.
fn tag(line: &str) -> Option<(bool, &str)> {
    let inner = line.trim_end().strip_prefix('<')?.strip_suffix('>')?;
    let (closing, name) = match inner.strip_prefix('/') {
        Some(n) => (true, n),
        None => (false, inner),
    };
    let mut chars = name.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    let rest_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    (first_ok && rest_ok).then_some((closing, name))
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// Top-level blocks in order, plus unbalanced-tag problems. Tags inside a
/// fenced code block are not blocks; a nested tag is tracked for balance but
/// is not a skeleton block.
fn top_level_blocks(lines: &[&str], start: usize) -> (Vec<Block>, Vec<(usize, String)>) {
    let mut blocks = Vec::new();
    let mut problems = Vec::new();
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut in_fence = false;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let n = i + 1;
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let Some((closing, name)) = tag(line) else {
            continue;
        };
        if !closing {
            if stack.is_empty() {
                blocks.push(Block {
                    name: name.to_owned(),
                    line: n,
                });
            }
            stack.push((name.to_owned(), n));
            continue;
        }
        match stack.pop() {
            Some((open, _)) if open == name => {}
            Some((open, at)) => problems.push((
                n,
                format!("`</{name}>` closes while `<{open}>` (line {at}) is still open"),
            )),
            None => problems.push((
                n,
                format!("`</{name}>` closes a block that was never opened"),
            )),
        }
    }
    for (name, at) in stack {
        problems.push((at, format!("`<{name}>` is never closed")));
    }
    if in_fence {
        problems.push((
            lines.len(),
            "a code fence is never closed; tags after it were not read".to_owned(),
        ));
    }
    (blocks, problems)
}

fn standard_index(name: &str) -> Option<usize> {
    STANDARD_BLOCKS.iter().position(|b| *b == name)
}

/// `Bash` is held when it is named in `tools:` (`Bash` or `Bash(...)`), or
/// when `tools:` is absent - every tool, Bash included - and `Bash` is not
/// in `disallowedTools:`. Only an exact `Bash` there removes it: a pattern
/// such as `Bash(rm:*)` blocks one command shape, not the tool.
fn holds_bash(tools: Option<&[String]>, disallowed: &[String]) -> bool {
    if disallowed.iter().any(|t| t == "Bash") {
        return false;
    }
    tools.is_none_or(|ts| ts.iter().any(|t| t == "Bash" || t.starts_with("Bash(")))
}

fn skeleton_findings(a: &Agent) -> Vec<Finding> {
    let lines: Vec<&str> = a.text.lines().collect();
    let (blocks, unbalanced) = top_level_blocks(&lines, a.body_start);
    let mut out: Vec<Finding> = unbalanced
        .into_iter()
        .map(|(n, d)| finding(&a.path, Some(n), "skeleton-unbalanced", d))
        .collect();

    let standard: Vec<(&Block, usize)> = blocks
        .iter()
        .filter_map(|b| standard_index(&b.name).map(|i| (b, i)))
        .collect();
    if standard.is_empty() {
        out.push(finding(
            &a.path,
            None,
            "skeleton-no-blocks",
            format!("no standard block of {STANDARD_BLOCKS:?} found"),
        ));
        return out;
    }

    let mut seen = BTreeSet::new();
    for b in &blocks {
        if !seen.insert(b.name.as_str()) {
            out.push(finding(
                &a.path,
                Some(b.line),
                "skeleton-duplicate",
                format!("`<{}>` appears more than once", b.name),
            ));
        }
    }

    let mut furthest: Option<(usize, &Block)> = None;
    for (b, idx) in &standard {
        match furthest {
            Some((fi, fb)) if *idx < fi => out.push(finding(
                &a.path,
                Some(b.line),
                "skeleton-order",
                format!(
                    "`<{}>` follows `<{}>` (line {}); standard order is {STANDARD_BLOCKS:?}",
                    b.name, fb.name, fb.line
                ),
            )),
            _ => furthest = Some((*idx, *b)),
        }
    }

    let first_standard = blocks
        .iter()
        .position(|b| standard_index(&b.name).is_some());
    let last_block = blocks.iter().position(|b| b.name == LAST_BLOCK);
    for (j, b) in blocks.iter().enumerate() {
        if standard_index(&b.name).is_some() {
            continue;
        }
        if first_standard.is_some_and(|f| j < f) {
            out.push(finding(
                &a.path,
                Some(b.line),
                "skeleton-misplaced-extra",
                format!(
                    "extra block `<{}>` precedes the first standard block; \
                     an extra sits directly after the standard block it extends",
                    b.name
                ),
            ));
        }
        if last_block.is_some_and(|l| j > l) {
            out.push(finding(
                &a.path,
                Some(b.line),
                "skeleton-misplaced-extra",
                format!(
                    "extra block `<{}>` follows `<{LAST_BLOCK}>`, which stays last",
                    b.name
                ),
            ));
        }
    }

    let has = |name: &str| blocks.iter().any(|b| b.name == name);
    if holds_bash(a.tools.as_deref(), &a.disallowed) && !has("command-scope") {
        out.push(finding(
            &a.path,
            None,
            "skeleton-missing-command-scope",
            "holds `Bash` (or declares no `tools:`, which is every tool) but has no `<command-scope>`"
                .to_owned(),
        ));
    }
    if a.memory_declared && !has("memory") {
        out.push(finding(
            &a.path,
            None,
            "skeleton-missing-memory",
            "declares `memory:` but has no `<memory>`".to_owned(),
        ));
    }
    out
}

fn file_stem(path: &str) -> &str {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
}

/// The launched session actor: file stem AND `name:` both the session stem.
/// One definition for `check-skeleton` and `check-readonly-agents`.
fn is_launched(name: &str, path: &str) -> bool {
    name == SESSION_AGENT_STEM && file_stem(path) == SESSION_AGENT_STEM
}

fn run_skeleton(scope: &Scope) -> Result<Outcome> {
    let loaded = load(scope)?;
    let agents = loaded.agents()?;
    let mut findings = Vec::new();
    let launched: Vec<&Agent> = agents
        .iter()
        .filter(|a| is_launched(&a.name, &a.path))
        .collect();
    for a in agents
        .iter()
        .filter(|a| !(launched.len() == 1 && is_launched(&a.name, &a.path)))
    {
        findings.extend(skeleton_findings(a));
    }
    // The launched actor receives no dispatch envelope and takes the shape
    // its role needs (`agent-design` `<launched-vs-dispatched>`). It is
    // identified by the stem `puck canon session-agent` already treats as the
    // session agent, not by a second list here. An exemption for an agent
    // that no longer exists would silently exempt whoever is next named so.
    // The exemption needs exactly one agent whose file stem AND frontmatter
    // name are both the stem; with none it is stale, with several nobody is
    // exempt, so a second file claiming the name cannot ride the exemption.
    if launched.len() != 1 {
        findings.push(finding(
            "(launched-actor exemption)",
            None,
            "skeleton-exemption-stale",
            format!(
                "expected exactly one agent definition whose file stem and `name:` are both \
                 `{SESSION_AGENT_STEM}` (the exempt launched actor), found {}",
                launched.len()
            ),
        ));
    }
    Ok(Outcome {
        findings,
        checked: agents.len(),
        extra: String::new(),
    })
}

// ───────────────────────────── check-roster ────────────────────────────────

/// Names in the `Name` column of the first markdown table that has one.
fn parse_roster_index(text: &str) -> Result<BTreeSet<String>> {
    let mut col: Option<usize> = None;
    let mut names = BTreeSet::new();
    for line in text.lines() {
        let t = line.trim();
        if !t.starts_with('|') {
            if col.is_some() {
                break;
            }
            continue;
        }
        let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
        let Some(c) = col else {
            col = cells.iter().position(|cell| *cell == "Name");
            continue;
        };
        if cells
            .iter()
            .all(|cell| cell.chars().all(|ch| matches!(ch, '-' | ':')))
        {
            continue;
        }
        if let Some(cell) = cells.get(c) {
            let name = cell.trim_matches('*').trim();
            if !name.is_empty() {
                names.insert(name.to_owned());
            }
        }
    }
    if col.is_none() {
        bail!("no markdown table with a `Name` header column");
    }
    if names.is_empty() {
        bail!("the table has a `Name` column but no rows");
    }
    Ok(names)
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Hard-coded dispatch strings on one line: (name, must-be-an-agent).
/// `puck:<ident>` may name an agent, skill or command; `subagent_type` must
/// name an agent. A `<placeholder>` is not a name and yields nothing.
fn dispatch_strings(line: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for (at, _) in line.match_indices("puck:") {
        let before_ok = line
            .get(..at)
            .and_then(|s| s.chars().next_back())
            .is_none_or(|c| !is_ident_char(c));
        let ident: String = line
            .get(at + "puck:".len()..)
            .unwrap_or_default()
            .chars()
            .take_while(|c| is_ident_char(*c))
            .collect();
        if before_ok && !ident.is_empty() {
            out.push((ident, false));
        }
    }
    for (at, token) in line.match_indices("subagent_type") {
        let rest = line.get(at + token.len()..).unwrap_or_default();
        let after = rest.trim_start_matches(['"', '\'', '`', ' ', '\t']);
        if !after.starts_with([':', '=']) {
            continue;
        }
        let after = after.trim_start_matches([':', '=', '"', '\'', '`', ' ', '\t']);
        let ident: String = after
            .chars()
            .take_while(|c| is_ident_char(*c) || *c == ':')
            .collect();
        let name = ident.strip_prefix("puck:").unwrap_or(&ident).to_owned();
        if !name.is_empty() {
            out.push((name, true));
        }
    }
    out
}

/// Every regular file under both roots, as (repo-relative path, lossy text).
/// Opt-out: no extension filter, so a dispatch string in a hook script is as
/// visible as one in a skill. Binary bytes decode lossily; a token is ASCII.
fn scan_tree(repo_root: &Path) -> Result<Vec<(String, String)>> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, String)>) -> Result<()> {
        for (name, path, ty) in list_dir(dir)? {
            let child = format!("{rel}/{name}");
            if ty.is_dir() {
                walk(&path, &child, out)?;
            } else {
                let bytes =
                    fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
                out.push((child, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    for root in ROOTS {
        // `load` has already refused a private root that is present but not a
        // directory.
        if root == PRIVATE_ROOT && is_absent(&repo_root.join(root))? {
            continue;
        }
        walk(&repo_root.join(root), root, &mut out)?;
    }
    Ok(out)
}

fn roster_findings(
    agents: &[Agent],
    others: &BTreeSet<String>,
    index: Option<&BTreeSet<String>>,
    texts: &[(String, String)],
) -> (Vec<Finding>, usize) {
    let mut out = Vec::new();
    let mut resolved = 0;
    let mut seen = BTreeSet::new();
    for a in agents {
        if !seen.insert(a.name.as_str()) {
            out.push(finding(
                &a.path,
                None,
                "roster-duplicate-name",
                format!("agent name `{}` is defined by more than one file", a.name),
            ));
        }
        if index.is_some_and(|i| !i.contains(&a.name)) {
            out.push(finding(
                &a.path,
                None,
                "roster-no-entry",
                format!("agent `{}` has no row in the roster index", a.name),
            ));
        }
    }
    let agent_names: BTreeSet<&str> = agents.iter().map(|a| a.name.as_str()).collect();
    let mut dangling = BTreeSet::new();
    for (path, text) in texts {
        for (i, line) in text.lines().enumerate() {
            for (name, agent_only) in dispatch_strings(line) {
                let resolves =
                    agent_names.contains(name.as_str()) || (!agent_only && others.contains(&name));
                if resolves {
                    resolved += 1;
                } else {
                    dangling.insert((path.clone(), i + 1, name));
                }
            }
        }
    }
    out.extend(dangling.into_iter().map(|(path, n, name)| {
        finding(
            &path,
            Some(n),
            "roster-dangling-dispatch",
            format!("dispatch string names `{name}`, which is no agent definition"),
        )
    }));
    (out, resolved)
}

fn run_roster(scope: &Scope, excluded: &ExcludeFile, roster: Option<PathBuf>) -> Result<Outcome> {
    let loaded = load(scope)?;
    let exclusions = load_exclusions(scope, excluded)?;
    let agents = loaded.agents()?;
    // A public copy has neither the private root nor the roster index. Only
    // the default path is waived, and only when both are `NotFound`.
    let public_copy = roster.is_none()
        && is_absent(&scope.repo_root.join(PRIVATE_ROOT))?
        && is_absent(&scope.repo_root.join(ROSTER_INDEX))?;
    let roster_path = roster.unwrap_or_else(|| scope.repo_root.join(ROSTER_INDEX));
    let index = if public_copy {
        None
    } else {
        let text = fs::read_to_string(&roster_path)
            .with_context(|| format!("reading roster index {}", roster_path.display()))?;
        let index =
            parse_roster_index(&text).with_context(|| format!("in {}", roster_path.display()))?;
        Some((index, text))
    };

    let others: BTreeSet<String> = loaded
        .of(Kind::Skill)
        .chain(loaded.of(Kind::Command))
        .filter_map(|c| c.fm.as_ref().ok())
        .filter_map(|p| p.get("name").map(Entry::scalar))
        .collect();
    let mut texts = scan_tree(&scope.repo_root)?;
    let rows_note = if index.is_some() {
        ""
    } else {
        ", roster index absent: rows not checked"
    };
    let index = index.map(|(index, text)| {
        // The roster index is itself a hard-coded enumeration of dispatch strings.
        let roster_rel = roster_path.strip_prefix(&scope.repo_root).map_or_else(
            |_| roster_path.display().to_string(),
            |p| p.display().to_string(),
        );
        texts.push((roster_rel, text));
        index
    });

    let (findings, resolved) = roster_findings(&agents, &others, index.as_ref(), &texts);
    let range: BTreeSet<String> = agents
        .iter()
        .map(|a| a.path.clone())
        .chain(texts.iter().map(|(p, _)| p.clone()))
        .collect();
    Ok(Outcome {
        findings: apply_exclusions(Verb::Roster, &range, findings, &exclusions),
        checked: agents.len(),
        extra: format!(", {resolved} dispatch string(s) resolved{rows_note}"),
    })
}

// ───────────────────────────── check-preload ───────────────────────────────

/// `puck:canon-review` and `canon-review` name the same skill.
fn skill_ref(entry: &str) -> &str {
    entry.rsplit_once(':').map_or(entry, |(_, name)| name)
}

fn preload_findings(agents: &[Agent], skills: &[Skill], expect: &[String]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut refusing: BTreeSet<&str> = BTreeSet::new();
    for s in skills {
        match s.preload.as_deref() {
            None => {}
            Some(PRELOAD_REFUSED) => {
                refusing.insert(s.name.as_str());
            }
            Some(other) => out.push(finding(
                &s.path,
                None,
                "preload-bad-value",
                format!(
                    "`{PRELOAD_KEY}: {other}` - the only accepted value is `{PRELOAD_REFUSED}`"
                ),
            )),
        }
    }
    for want in expect {
        if !refusing.contains(want.as_str()) {
            let file = skills
                .iter()
                .find(|s| s.name == *want)
                .map_or_else(|| format!("(skill {want})"), |s| s.path.clone());
            out.push(finding(
                &file,
                None,
                RULE_PRELOAD_KEY_MISSING,
                format!("expected skill `{want}` to declare `{PRELOAD_KEY}: {PRELOAD_REFUSED}`"),
            ));
        }
    }
    // The refusing set must EQUAL the expected set: losing the key and gaining
    // an unlisted one both fail, so the refused set cannot drift either way.
    for s in skills {
        if s.preload.as_deref() == Some(PRELOAD_REFUSED) && !expect.contains(&s.name) {
            out.push(finding(
                &s.path,
                None,
                RULE_PRELOAD_KEY_UNEXPECTED,
                format!(
                    "skill `{}` declares `{PRELOAD_KEY}: {PRELOAD_REFUSED}` but no `--expect-refusing` names it",
                    s.name
                ),
            ));
        }
    }
    for a in agents {
        for entry in &a.skills {
            let name = skill_ref(entry);
            if refusing.contains(name) {
                out.push(finding(
                    &a.path,
                    None,
                    "preload-refused",
                    format!("`skills:` lists `{entry}`, which declares `{PRELOAD_KEY}: {PRELOAD_REFUSED}`"),
                ));
            }
        }
    }
    out
}

fn run_preload(scope: &Scope, expect: &[String]) -> Result<Outcome> {
    let loaded = load(scope)?;
    let agents = loaded.agents()?;
    let skills = loaded.skills()?;
    Ok(Outcome {
        findings: preload_findings(&agents, &skills, expect),
        checked: agents.len(),
        extra: String::new(),
    })
}

// ───────────────────────────── check-collisions ────────────────────────────

/// Every name a component could be invoked by. The harness's keying is not
/// verified here (a command is addressed by its file stem, a skill by its
/// `name:` falling back to its directory), so both spellings are compared and
/// a match on either is a collision.
fn invoked_names(c: &Component) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    match c.kind {
        Kind::Command => {
            names.insert(file_stem(&c.path).to_owned());
        }
        // `<root>/skills/<dir>/SKILL.md`
        _ => {
            if let Some(dir) = c.path.split('/').nth(2) {
                names.insert(dir.to_owned());
            }
        }
    }
    // Frontmatter that cannot be read is exit 2, as in the sibling verbs: a
    // dropped `name:` would be an unchecked name.
    let p = c.fm.as_ref().map_err(|ps| unreadable(&c.path, ps))?;
    if let Some(e) = p.get("name") {
        names.insert(e.scalar());
    }
    names.remove("");
    // Case-insensitive: fails safe on a filesystem or harness that folds case.
    Ok(names.into_iter().map(|n| n.to_lowercase()).collect())
}

fn collision_findings(commands: &[&Component], skills: &[&Component]) -> Result<Vec<Finding>> {
    let mut out = Vec::new();
    for cmd in commands {
        let cmd_names = invoked_names(cmd)?;
        for skill in skills {
            let shared: Vec<String> = invoked_names(skill)?
                .intersection(&cmd_names)
                .cloned()
                .collect();
            if !shared.is_empty() {
                out.push(finding(
                    &cmd.path,
                    None,
                    RULE_NAME_COLLISION,
                    format!(
                        "command shares the invoked name `{}` with skill {}; the command shadows the skill and its body never loads",
                        shared.join("`, `"),
                        skill.path
                    ),
                ));
            }
        }
    }
    Ok(out)
}

fn run_collisions(scope: &Scope) -> Result<Outcome> {
    let loaded = load(scope)?;
    let commands: Vec<&Component> = loaded.of(Kind::Command).collect();
    let skills: Vec<&Component> = loaded.of(Kind::Skill).collect();
    let findings = collision_findings(&commands, &skills)?;
    Ok(Outcome {
        extra: format!(
            ", {} skill(s), {} collision(s)",
            skills.len(),
            findings.len()
        ),
        checked: commands.len(),
        findings,
    })
}

// ───────────────────────────── check-readonly-agents ───────────────────────

/// An agent as `check-readonly-agents` reads it: through R11's layers 1 and 2
/// (`canon_record_check_core::agent_block`: the line grammar, then the parsed
/// document), never through this module's flat reader, which can drop a
/// continuation line. The tools list is the parsed document's, as the crate
/// requires. A form the harness's reader could read differently, or that
/// layer 2 refuses, is exit 2 instead of being interpreted.
#[derive(Debug)]
struct LineAgent {
    path: String,
    name: String,
    keys: Vec<String>,
    /// `None` when there is no `tools:` line, which grants every tool.
    tools: Option<Vec<String>>,
}

fn line_agent(c: &Component) -> Result<LineAgent> {
    let block = canon_record_check_core::agent_block(&c.text, &c.path)
        .map_err(|refusal| anyhow!("{refusal} (`check-readonly-agents` reads no other form)"))?;
    Ok(LineAgent {
        path: c.path.clone(),
        name: block.name.unwrap_or_default(),
        keys: block.keys,
        tools: block.tools,
    })
}

fn holds_gmail(a: &LineAgent) -> bool {
    a.tools
        .as_deref()
        .is_some_and(|ts| ts.iter().any(|t| t.starts_with(GMAIL_PREFIX)))
}

fn readonly_findings(agents: &[LineAgent]) -> Vec<Finding> {
    let mut out = Vec::new();
    match agents.iter().find(|a| a.path == SIFT_PATH) {
        Some(a) => {
            if a.name != SIFT_NAME {
                out.push(finding(
                    &a.path,
                    None,
                    RULE_SIFT_MISSING,
                    format!("`name:` is `{}`, expected `{SIFT_NAME}`", a.name),
                ));
            }
            match a.tools.as_deref() {
                None => out.push(finding(
                    &a.path,
                    None,
                    RULE_SIFT_TOOLS,
                    "`tools:` is absent, which grants every tool".to_owned(),
                )),
                Some(ts) => {
                    let mut got: Vec<&str> = ts.iter().map(String::as_str).collect();
                    got.sort_unstable();
                    // SIFT_TOOLS is declared sorted; a duplicate in `got` fails.
                    if got != SIFT_TOOLS {
                        out.push(finding(
                            &a.path,
                            None,
                            RULE_SIFT_TOOLS,
                            format!(
                                "`tools:` must be exactly [{}], found [{}]",
                                SIFT_TOOLS.join(", "),
                                got.join(", ")
                            ),
                        ));
                    }
                }
            }
            for key in a.keys.iter().filter(|k| !SIFT_KEYS.contains(&k.as_str())) {
                out.push(finding(
                    &a.path,
                    None,
                    RULE_SIFT_KEY,
                    format!(
                        "`{key}` is not in the permitted key set [{}]",
                        SIFT_KEYS.join(", ")
                    ),
                ));
            }
        }
        None => out.push(finding(
            SIFT_PATH,
            None,
            RULE_SIFT_MISSING,
            "the read-only mail agent definition is missing".to_owned(),
        )),
    }
    for a in agents.iter().filter(|a| a.path != SIFT_PATH) {
        if holds_gmail(a) {
            out.push(finding(
                &a.path,
                None,
                RULE_GMAIL_GRANT,
                format!("names a Gmail connector tool; only {SIFT_PATH} may hold one"),
            ));
        }
    }
    // Same exemption rule as `check-skeleton`: exactly one agent whose stem and
    // `name:` are both the session stem, else nobody is exempt.
    let launched = agents
        .iter()
        .filter(|a| is_launched(&a.name, &a.path))
        .count();
    for a in agents {
        let exempt = launched == 1 && is_launched(&a.name, &a.path);
        if !exempt && a.tools.is_none() {
            out.push(finding(
                &a.path,
                None,
                RULE_TOOLS_ABSENT,
                "`tools:` is absent; an absent list grants every tool, connector included"
                    .to_owned(),
            ));
        }
    }
    out
}

fn run_readonly(scope: &Scope) -> Result<Outcome> {
    let loaded = load(scope)?;
    // Any agent R11's layers 1 and 2 refuse is exit 2: this verb does not lean
    // on `check-records` having run first.
    let agents = loaded
        .of(Kind::Agent)
        .map(line_agent)
        .collect::<Result<Vec<_>>>()?;
    let findings = readonly_findings(&agents);
    let gmail = agents.iter().filter(|a| holds_gmail(a)).count();
    Ok(Outcome {
        findings,
        checked: agents.len(),
        extra: format!(", {gmail} agent(s) holding a Gmail tool"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(text: &str, tools: Option<&[&str]>, memory: bool) -> Agent {
        let body_start = text
            .lines()
            .enumerate()
            .skip(1)
            .find(|(_, l)| *l == "---")
            .map_or(0, |(i, _)| i + 1);
        Agent {
            path: "plugin-public/agents/X.md".to_owned(),
            name: "X".to_owned(),
            tools: tools.map(|ts| ts.iter().map(|t| (*t).to_owned()).collect()),
            disallowed: Vec::new(),
            skills: Vec::new(),
            memory_declared: memory,
            body_start,
            text: text.to_owned(),
        }
    }

    fn rules(fs: &[Finding]) -> Vec<&'static str> {
        fs.iter().map(|f| f.rule).collect()
    }

    const FULL: &str = "---\nname: X\n---\n<role>\n</role>\n<persona>\n</persona>\n<stance>\n</stance>\n<output>\n</output>\n<command-scope>\n</command-scope>\n<memory>\n</memory>\n<push-back-when>\n</push-back-when>\n";

    #[test]
    fn full_skeleton_is_clean() {
        assert_eq!(
            skeleton_findings(&agent(FULL, Some(&["Bash"]), true)),
            Vec::new()
        );
    }

    #[test]
    fn rule_ids_are_all_registered() {
        let ids: BTreeSet<&str> = RULES.iter().map(|(r, _, _)| *r).collect();
        assert_eq!(ids.len(), RULES.len(), "duplicate rule id");
        assert!(!ids.contains(RULE_PRELOAD_KEY_MISSING));
        assert!(!ids.contains(RULE_PRELOAD_KEY_UNEXPECTED));
    }

    #[test]
    fn frontmatter_parses_lists_and_block_scalars() {
        let p = parse_frontmatter(
            "---\nname: A\ndescription: >\n  one\n  two\nskills: [a, \"b\"]\ntools: Read, Bash\ndisallowedTools:\n  - Agent\n---\nbody\n",
        )
        .unwrap();
        assert_eq!(p.get("description").unwrap().scalar(), "one two");
        assert_eq!(p.get("skills").unwrap().list().unwrap(), ["a", "b"]);
        assert_eq!(p.get("tools").unwrap().list().unwrap(), ["Read", "Bash"]);
        assert_eq!(p.get("disallowedTools").unwrap().list().unwrap(), ["Agent"]);
        assert_eq!(p.body_start, 10);
    }

    #[test]
    fn unterminated_inline_list_is_an_error_not_an_empty_list() {
        let e = Entry {
            key: "skills".to_owned(),
            line: 2,
            raw: "[a, b".to_owned(),
            cont: Vec::new(),
        };
        e.list().unwrap_err();
    }

    #[test]
    fn missing_bash_scope_is_flagged_and_absent_tools_count_as_bash() {
        let text = "---\nname: X\n---\n<role>\n</role>\n";
        assert_eq!(
            rules(&skeleton_findings(&agent(
                text,
                Some(&["Read", "Bash"]),
                false
            ))),
            ["skeleton-missing-command-scope"]
        );
        assert_eq!(
            rules(&skeleton_findings(&agent(text, None, false))),
            ["skeleton-missing-command-scope"]
        );
        assert!(skeleton_findings(&agent(text, Some(&["Read"]), false)).is_empty());
        let mut a = agent(text, None, false);
        a.disallowed = vec!["Bash".to_owned()];
        assert!(skeleton_findings(&a).is_empty());
    }

    #[test]
    fn tags_inside_a_code_fence_are_not_blocks() {
        let text = "---\nname: X\n---\n<role>\n```\n<memory>\n```\n</role>\n";
        assert_eq!(
            skeleton_findings(&agent(text, Some(&["Read"]), false)),
            Vec::new()
        );
    }

    #[test]
    fn roster_index_reads_the_name_column() {
        let t = "intro\n\n| Avatar | Name | Role |\n|---|---|---|\n| x | **Sage** | r |\n| y | Forge | r |\n\nafter | not | table\n";
        let names = parse_roster_index(t).unwrap();
        assert_eq!(names.into_iter().collect::<Vec<_>>(), ["Forge", "Sage"]);
        parse_roster_index("no table here\n").unwrap_err();
        parse_roster_index("| Name |\n|---|\n").unwrap_err();
    }

    #[test]
    fn dispatch_strings_cover_both_forms_and_skip_placeholders() {
        assert_eq!(
            dispatch_strings("use `puck:Forge` or /puck:msg, not puck:<Name>"),
            [("Forge".to_owned(), false), ("msg".to_owned(), false)]
        );
        assert_eq!(
            dispatch_strings("dispatch as `subagent_type: Sage`; subagent_type=\"puck:Rune\""),
            // The `puck:` scan also sees the prefixed value (agent-or-skill); the
            // `subagent_type` scan then requires an agent.
            [
                ("Rune".to_owned(), false),
                ("Sage".to_owned(), true),
                ("Rune".to_owned(), true)
            ]
        );
        assert!(dispatch_strings("the `subagent_type` field, then <Name>").is_empty());
        assert!(dispatch_strings("subagent_type: <Name>").is_empty());
    }

    #[test]
    fn skill_ref_strips_the_plugin_prefix() {
        assert_eq!(skill_ref("puck:canon-review"), "canon-review");
        assert_eq!(skill_ref("canon-review"), "canon-review");
    }

    #[test]
    fn exclusion_parse_rejects_unknown_and_structural_rules() {
        parse_exclusions("[[exclude]]\nrule = \"nope\"\nfile = \"a\"\nreason = \"r\"\n")
            .unwrap_err();
        parse_exclusions(
            "[[exclude]]\nrule = \"frontmatter-unclosed\"\nfile = \"a\"\nreason = \"r\"\n",
        )
        .unwrap_err();
        parse_exclusions("[[exclude]]\nrule = \"roster-no-entry\"\nfile = \"a\"\nbogus = 1\n")
            .unwrap_err();
        assert_eq!(
            parse_exclusions(
                "[[exclude]]\nrule = \"roster-no-entry\"\nfile = \"a\"\nreason = \"r\"\n"
            )
            .unwrap()
            .len(),
            1
        );
    }

    #[test]
    fn absolute_rules_are_refused_at_parse() {
        for rule in [
            "preload-refused",
            "skeleton-order",
            "skeleton-duplicate",
            "skeleton-missing-command-scope",
            "skeleton-missing-memory",
            "skeleton-no-blocks",
            "skeleton-misplaced-extra",
        ] {
            let toml = format!("[[exclude]]\nrule = \"{rule}\"\nfile = \"a\"\nreason = \"r\"\n");
            let err = parse_exclusions(&toml).unwrap_err();
            assert!(
                format!("{err:#}").contains("can never be excluded"),
                "{rule}: {err:#}"
            );
        }
    }

    #[test]
    fn sift_tools_const_is_sorted_for_the_set_comparison() {
        let mut sorted = SIFT_TOOLS;
        sorted.sort_unstable();
        assert_eq!(sorted, SIFT_TOOLS);
    }

    #[test]
    fn entry_list_reads_comma_bracket_and_block_forms_the_same() {
        let read = |fm: &str| {
            parse_frontmatter(&format!("---\nname: A\ndescription: d\n{fm}---\n"))
                .unwrap()
                .get("tools")
                .unwrap()
                .list()
                .unwrap()
        };
        let comma = read("tools: mcp__a, mcp__b\n");
        assert_eq!(comma, read("tools: [mcp__a, mcp__b]\n"));
        assert_eq!(comma, read("tools: [ \"mcp__a\" ,'mcp__b' ]\n"));
        assert_eq!(comma, read("tools:\n  - mcp__a\n  - mcp__b\n"));
        assert_eq!(comma, ["mcp__a", "mcp__b"]);
    }

    #[test]
    fn only_an_exact_bash_in_disallowed_tools_removes_bash() {
        let tools = vec!["Read".to_owned(), "Bash".to_owned()];
        assert!(holds_bash(Some(&tools), &["Bash(rm:*)".to_owned()]));
        assert!(!holds_bash(Some(&tools), &["Bash".to_owned()]));
    }
}
