//! skill — operations over this plugin's own skills (#3777).
//!
//! `check-limits` gates three Claude Code documented limits that fail
//! silently when exceeded:
//!
//! - after auto-compaction CC re-attaches only the first 5,000 tokens of
//!   each invoked skill (code.claude.com/docs/en/skills), so anything later
//!   in `SKILL.md` vanishes with no signal;
//! - Anthropic best practice: a `SKILL.md` body under 500 lines;
//! - a reference file over 100 lines carries a table of contents near the
//!   top, because the model may preview it with `head -100`.
//!
//! Gate shape (Peter): cap plus reviewed exclusions. Opt-out polarity —
//! every `*.md` under both skill roots is measured; nothing is enumerated as
//! included, so a new skill is checked the day it appears. An exclusion
//! (`skill-limits.toml`) carries a non-empty reason and must reconcile with
//! reality in both directions: it may not name a skill that is gone, and it
//! may not excuse a limit the file no longer exceeds (P-TrustworthySignal).
//!
//! `check-markers` (#3784) is the second verb. It ranges wider than the
//! skills, over the instruction markdown an agent loads; its section below
//! says exactly which files. Its scanner, range table and exclusions parser are
//! also what `puck hook history-guard` (#5094, `hook_history.rs`) judges an edit
//! with, so there is one definition of a history marker.
//!
//! The token figure is an ESTIMATE, `ceil(bytes / 3.3)`: no tokenizer is
//! available to the harness, and every printed figure says so. Exit codes:
//! 0 clean, 1 violations, 2 the check could not run (unreadable input,
//! malformed exclusions file, a required root absent or empty).

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;

use crate::escape::{line_at, line_of};

/// The plugin skill roots, relative to the repo root. `check-limits` scans
/// them and requires both, save that the private one is waived where
/// `PRIVATE_DIR` is absent (`skill_roots`): an absent root is otherwise an
/// unchecked population, not an empty one. `check-markers` ranges over `MARKER_ROOTS` and applies the
/// `SKILL.md` floor to these two.
const SKILL_ROOTS: [&str; 2] = ["plugin-public/skills", "plugin-private/skills"];

const TOKEN_CAP: usize = 5_000;
const SKILL_LINE_CAP: usize = 500;
const REFERENCE_LINE_CAP: usize = 100;
/// A table-of-contents heading must appear within this many leading lines.
const TOC_WINDOW: usize = 40;
const SKILL_FILE: &str = "SKILL.md";
const TOKEN_LABEL: &str = "est-tokens(bytes/3.3)";

/// `puck skill <verb>` actions.
#[derive(Subcommand, Debug)]
pub enum SkillAction {
    // #3777
    /// check-limits — fail any skill over the post-compaction token cap or
    /// the 500-line cap, and any long reference file lacking a table of
    /// contents, unless a reviewed exclusion excuses it. Wired into
    /// `just ci` (`ci-repo`).
    CheckLimits {
        // Follows `canon check-records --repo-root`.
        /// Repository root holding `plugin-public/skills` and
        /// `plugin-private/skills`. Required — never derived from CWD.
        #[arg(long)]
        repo_root: PathBuf,

        /// Exclusions file (TOML). Defaults to `<repo-root>/skill-limits.toml`.
        #[arg(long)]
        exclusions: Option<PathBuf>,

        // Follows `canon check-records --min-records`.
        /// The positive-control floor: each skill root must hold at least this many
        /// `SKILL.md` files, or the check refuses (exit 2) rather than
        /// passing over an emptied root. Required, so the threshold is
        /// visible at the call site.
        #[arg(long)]
        min_skills_per_root: usize,
    },
    // #3784, #4219
    /// check-markers — fail any history written into markdown an agent loads
    /// at runtime (ISO date, `#NNN` task ref, `Measured 20NN`, `Ruled by`,
    /// `Origin:`, `Validated:`, history phrases), unless a reviewed exclusion
    /// excuses it. Ranges over `CLAUDE.md` files and the
    /// `skills`, `rules`, `agents` and `commands` of `.claude`,
    /// `plugin-public` and `plugin-private`, and refuses a tracked markdown
    /// directory there that it neither scans nor lists as out of range. Needs
    /// a git repository. A floor, not a completeness check. Wired into
    /// `just ci` (`ci-repo`).
    CheckMarkers {
        /// Repository root. Required — never derived from CWD.
        #[arg(long)]
        repo_root: PathBuf,

        /// Exclusions file (TOML). Defaults to `<repo-root>/skill-markers.toml`.
        #[arg(long)]
        exclusions: Option<PathBuf>,

        /// Positive-control floor, as on `check-limits`: each plugin skill
        /// root that is present must hold at least this many `SKILL.md`
        /// files, or the check refuses (exit 2).
        #[arg(long)]
        min_skills_per_root: usize,
    },
}

/// Returns the process exit code directly so a finding (1) and an
/// inoperable check (2) stay distinct, as in `canon check-records`.
pub fn run(action: SkillAction) -> Result<i32> {
    match action {
        SkillAction::CheckLimits {
            repo_root,
            exclusions,
            min_skills_per_root,
        } => {
            let exclusions = exclusions.unwrap_or_else(|| repo_root.join("skill-limits.toml"));
            match check_limits(&repo_root, &exclusions, min_skills_per_root) {
                Ok(violations) if violations.is_empty() => {
                    println!("skill check-limits: ok");
                    Ok(0)
                }
                Ok(violations) => {
                    for v in &violations {
                        println!("{v}");
                    }
                    println!("skill check-limits: {} violation(s)", violations.len());
                    Ok(1)
                }
                Err(e) => {
                    eprintln!("skill check-limits: cannot run: {e:#}");
                    Ok(2)
                }
            }
        }
        SkillAction::CheckMarkers {
            repo_root,
            exclusions,
            min_skills_per_root,
        } => {
            let exclusions = exclusions.unwrap_or_else(|| repo_root.join("skill-markers.toml"));
            match check_markers(&repo_root, &exclusions, min_skills_per_root) {
                Ok(report) if report.violations.is_empty() => {
                    let absent = if report.absent.is_empty() {
                        String::new()
                    } else {
                        format!("; absent roots: {}", report.absent.join(", "))
                    };
                    println!(
                        "skill check-markers: ok ({} files scanned{absent})",
                        report.files
                    );
                    Ok(0)
                }
                Ok(report) => {
                    for v in &report.violations {
                        println!("{v}");
                    }
                    println!(
                        "skill check-markers: {} violation(s)",
                        report.violations.len()
                    );
                    Ok(1)
                }
                Err(e) => {
                    eprintln!("skill check-markers: cannot run: {e:#}");
                    Ok(2)
                }
            }
        }
    }
}

// ───────────────────────────── Measurement ─────────────────────────────────

/// What was measured about one markdown file under a skill root.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Measured {
    /// Repo-relative, `/`-separated.
    path: String,
    is_skill_md: bool,
    bytes: usize,
    lines: usize,
    has_toc_in_head: bool,
}

/// `ceil(bytes / 3.3)`, in integers: `ceil(bytes * 10 / 33)`.
fn est_tokens(bytes: usize) -> usize {
    (bytes * 10).div_ceil(33)
}

/// `^#+\s*(contents|table of contents)\b`, case-insensitive.
fn is_toc_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('#') else {
        return false;
    };
    let lower = rest.trim_start_matches('#').trim_start().to_lowercase();
    ["table of contents", "contents"].iter().any(|word| {
        lower
            .strip_prefix(word)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

fn measure(path: String, content: &[u8]) -> Measured {
    let text = String::from_utf8_lossy(content);
    Measured {
        is_skill_md: Path::new(&path).file_name().and_then(|n| n.to_str()) == Some(SKILL_FILE),
        bytes: content.len(),
        lines: text.lines().count(),
        has_toc_in_head: text.lines().take(TOC_WINDOW).any(is_toc_heading),
        path,
    }
}

/// Walks `dir`, calling `visit(repo-relative path, fs path)` for every `*.md`
/// file. A symlink or special file is an error, never skipped.
fn walk_md(
    dir: &Path,
    rel: &str,
    visit: &mut dyn FnMut(String, &Path) -> Result<()>,
) -> Result<()> {
    let mut entries = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("listing {}", dir.display()))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let child_rel = format!("{rel}/{name}");
        // `DirEntry::file_type` does not follow symlinks, so a cycle cannot
        // hang the walk.
        let ty = entry
            .file_type()
            .with_context(|| format!("stat {}", entry.path().display()))?;
        if ty.is_dir() {
            walk_md(&entry.path(), &child_rel, visit)?;
        } else if ty.is_file() {
            if name.ends_with(".md") {
                visit(child_rel, &entry.path())?;
            }
        } else {
            // Symlink, FIFO, socket, device: not followed, and not silently
            // skipped either - a skipped link would measure as `ok` while
            // hiding the very file it points at (fail closed).
            bail!(
                "{} is neither a directory nor a regular file (symlink or special file); \
                 the check does not follow links and will not skip one silently",
                entry.path().display()
            );
        }
    }
    Ok(())
}

fn collect_md(dir: &Path, rel: &str, out: &mut Vec<Measured>) -> Result<()> {
    walk_md(dir, rel, &mut |child_rel, path| {
        let content = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        out.push(measure(child_rel, &content));
        Ok(())
    })
}

/// Both roots, or the public one alone where `PRIVATE_DIR` is absent (a public
/// copy). Only absence waives a root, as in `check-markers`.
fn skill_roots(repo_root: &Path) -> Result<Vec<&'static str>> {
    let private = root_type(repo_root, PRIVATE_DIR)?.is_some();
    Ok(SKILL_ROOTS
        .into_iter()
        .filter(|root| private || !root.starts_with(PRIVATE_DIR))
        .collect())
}

fn scan(repo_root: &Path, roots: &[&str]) -> Result<Vec<Measured>> {
    let mut out = Vec::new();
    for root in roots {
        let dir = repo_root.join(root);
        if !dir.is_dir() {
            bail!("skill root {} does not exist", dir.display());
        }
        collect_md(&dir, root, &mut out)?;
    }
    Ok(out)
}

// ───────────────────────────── Exclusions ──────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limit {
    Tokens,
    Lines,
    Toc,
}

impl Limit {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "tokens" => Some(Self::Tokens),
            "lines" => Some(Self::Lines),
            "toc" => Some(Self::Toc),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Tokens => "tokens",
            Self::Lines => "lines",
            Self::Toc => "toc",
        }
    }
}

/// What an exclusion names. A skill entry excuses `tokens`/`lines` of that
/// skill's `SKILL.md`; a file entry excuses `toc` of one reference file.
/// Exact-match only: no globs, no prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Skill,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Exclusion {
    kind: Kind,
    /// Repo-relative: a skill directory (`plugin-public/skills/merge`) for
    /// `Kind::Skill`, a markdown file path for `Kind::File`.
    skill: String,
    limits: Vec<Limit>,
    reason: String,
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
            .find(|k| !matches!(k.as_str(), "skill" | "file" | "limits" | "reason"))
        {
            bail!("exclude #{n}: unknown key `{key}`");
        }
        let (kind, skill) = match (t.get("skill"), t.get("file")) {
            (Some(v), None) => (Kind::Skill, v),
            (None, Some(v)) => (Kind::File, v),
            _ => bail!("exclude #{n}: exactly one of `skill` or `file` is required"),
        };
        let skill = skill
            .as_str()
            .ok_or_else(|| anyhow!("exclude #{n}: `skill`/`file` must be a string"))?
            .to_owned();
        let raw_limits = t
            .get("limits")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| anyhow!("exclude #{n} ({skill}): `limits` must be an array"))?;
        let mut limits = Vec::new();
        for l in raw_limits {
            let s = l
                .as_str()
                .ok_or_else(|| anyhow!("exclude #{n} ({skill}): limits entries must be strings"))?;
            let limit = Limit::parse(s).ok_or_else(|| {
                anyhow!(
                    "exclude #{n} ({skill}): unknown limit `{s}` (expected `tokens`, `lines` or `toc`)"
                )
            })?;
            let allowed = match kind {
                Kind::Skill => matches!(limit, Limit::Tokens | Limit::Lines),
                Kind::File => limit == Limit::Toc,
            };
            if !allowed {
                bail!(
                    "exclude #{n} ({skill}): limit `{s}` is not valid on this entry kind \
                     (`skill` entries take `tokens`/`lines`; `file` entries take `toc`)"
                );
            }
            if limits.contains(&limit) {
                bail!("exclude #{n} ({skill}): limit `{s}` is listed more than once");
            }
            limits.push(limit);
        }
        // A missing reason is the same defect as an empty one; it surfaces as
        // a violation, not a parse error, so both read identically.
        let reason = match t.get("reason") {
            None => String::new(),
            Some(v) => v
                .as_str()
                .ok_or_else(|| anyhow!("exclude #{n} ({skill}): `reason` must be a string"))?
                .to_owned(),
        };
        out.push(Exclusion {
            kind,
            skill,
            limits,
            reason,
        });
    }
    Ok(out)
}

// ───────────────────────────── Evaluation ──────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
struct Violation {
    file: String,
    rule: &'static str,
    detail: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.file, self.rule, self.detail)
    }
}

fn violation(file: &str, rule: &'static str, detail: String) -> Violation {
    Violation {
        file: file.to_owned(),
        rule,
        detail,
    }
}

fn skill_dir(skill_md_path: &str) -> &str {
    skill_md_path
        .strip_suffix(SKILL_FILE)
        .map_or(skill_md_path, |d| d.trim_end_matches('/'))
}

/// Pure evaluation: measured files and parsed exclusions in, violations out.
/// Errors when the population is too thin - zero `SKILL.md` overall, or a
/// root holding fewer than `min_per_root` - since a pass over an emptied
/// range is indistinguishable from a broken scan.
fn evaluate(
    files: &[Measured],
    roots: &[&str],
    exclusions: &[Exclusion],
    min_per_root: usize,
) -> Result<Vec<Violation>> {
    if !files.iter().any(|m| m.is_skill_md) {
        bail!("found zero {SKILL_FILE} files under {roots:?}; refusing to pass on an empty range");
    }
    for root in roots {
        let prefix = format!("{root}/");
        let found = files
            .iter()
            .filter(|m| m.is_skill_md && m.path.starts_with(&prefix))
            .count();
        if found < min_per_root {
            bail!(
                "found {found} {SKILL_FILE} file(s) under {root}, below --min-skills-per-root {min_per_root}; \
                 refusing to pass over an emptied root"
            );
        }
    }
    let mut out = Vec::new();

    for (i, ex) in exclusions.iter().enumerate() {
        let where_ = &ex.skill;
        if ex.reason.trim().is_empty() {
            out.push(violation(
                where_,
                "exclusion-no-reason",
                "exclusion has an empty reason".to_owned(),
            ));
        }
        if ex.limits.is_empty() {
            out.push(violation(
                where_,
                "exclusion-no-limits",
                "exclusion excuses no limit".to_owned(),
            ));
        }
        if exclusions
            .iter()
            .take(i)
            .any(|earlier| earlier.kind == ex.kind && earlier.skill == ex.skill)
        {
            out.push(violation(
                where_,
                "exclusion-duplicate",
                "path is excluded by more than one entry".to_owned(),
            ));
        }
    }

    for m in files {
        let excused = |limit: Limit| -> bool {
            exclusions.iter().any(|ex| {
                ex.limits.contains(&limit)
                    && match ex.kind {
                        Kind::Skill => m.is_skill_md && ex.skill == skill_dir(&m.path),
                        Kind::File => !m.is_skill_md && ex.skill == m.path,
                    }
            })
        };
        if m.is_skill_md {
            let tokens = est_tokens(m.bytes);
            if tokens > TOKEN_CAP && !excused(Limit::Tokens) {
                out.push(violation(
                    &m.path,
                    "tokens",
                    format!("{TOKEN_LABEL} {tokens} > limit {TOKEN_CAP}"),
                ));
            }
            if m.lines > SKILL_LINE_CAP && !excused(Limit::Lines) {
                out.push(violation(
                    &m.path,
                    "lines",
                    format!("{} lines > limit {SKILL_LINE_CAP}", m.lines),
                ));
            }
        } else if m.lines > REFERENCE_LINE_CAP && !m.has_toc_in_head && !excused(Limit::Toc) {
            out.push(violation(
                &m.path,
                "toc",
                format!(
                    "{} lines > {REFERENCE_LINE_CAP} with no contents heading in the first {TOC_WINDOW} lines",
                    m.lines
                ),
            ));
        }
    }

    for ex in exclusions {
        let target = files.iter().find(|m| match ex.kind {
            Kind::Skill => m.is_skill_md && skill_dir(&m.path) == ex.skill,
            Kind::File => !m.is_skill_md && m.path == ex.skill,
        });
        let Some(m) = target else {
            let what = match ex.kind {
                Kind::Skill => format!("no {SKILL_FILE} exists at this path"),
                Kind::File => "no non-SKILL markdown file exists at this path".to_owned(),
            };
            out.push(violation(&ex.skill, "exclusion-missing-path", what));
            continue;
        };
        for limit in &ex.limits {
            let still_over = match limit {
                Limit::Tokens => est_tokens(m.bytes) > TOKEN_CAP,
                Limit::Lines => m.lines > SKILL_LINE_CAP,
                Limit::Toc => m.lines > REFERENCE_LINE_CAP && !m.has_toc_in_head,
            };
            if !still_over {
                out.push(violation(
                    &ex.skill,
                    "exclusion-stale",
                    format!(
                        "excuses `{}` but {} no longer exceeds it ({TOKEN_LABEL} {}, {} lines)",
                        limit.name(),
                        m.path,
                        est_tokens(m.bytes),
                        m.lines
                    ),
                ));
            }
        }
    }
    Ok(out)
}

fn check_limits(
    repo_root: &Path,
    exclusions_path: &Path,
    min_per_root: usize,
) -> Result<Vec<Violation>> {
    let text = fs::read_to_string(exclusions_path)
        .with_context(|| format!("reading exclusions file {}", exclusions_path.display()))?;
    let exclusions =
        parse_exclusions(&text).with_context(|| format!("in {}", exclusions_path.display()))?;
    let roots = skill_roots(repo_root)?;
    let files = scan(repo_root, &roots)?;
    evaluate(&files, &roots, &exclusions, min_per_root)
}

// ───────────────────────────── check-markers ───────────────────────────────
//
// #3784: provenance (dates, task numbers, "ruled by") belongs in `docs/` and
// git, not in a shipped skill, where an agent reads it as an instruction's
// authority and pays context for it on every load. This verb keeps the sweep
// from being undone.
//
// ⚠ A FLOOR, NOT A COMPLETENESS CHECK. It keys on marker SHAPES only. Known
// misses, by design: prose provenance ("Peter, same session", "an earlier
// draft", "no longer", "previously"), requirement ids (`R-0020`), a task id
// that begins with `0`, "used to" after a form of "be"/"get", a year outside
// 2020-2039 after "until"/"inverted", a phrase broken by a blank line or a
// fence, and any shape in a spelling not listed here. Known false positives: a
// three-digit hex colour with no zero first digit and no letter (`#333`)
// reads as a task ref, and "a tool used to <verb>" (purpose) reads as
// history. The remedy is to reword, or a reasoned exclusion. A clean run
// means no listed shape is present in range, nothing wider.
//
// Range, and nothing wider:
// - `MARKER_ROOTS`: the root `CLAUDE.md` and `CLAUDE.local.md`; `SKILL.md`
//   and `references/**` under each skills root; every `*.md` below each other
//   root.
// - every tracked `CLAUDE.md` or `CLAUDE.local.md` elsewhere in the tree.
// Every directory directly under `RECONCILED_PARENTS` that holds tracked
// markdown must be a marker root or on `OUT_OF_RANGE`; any other is refused.
// Not covered: markdown lying directly in those parents, untracked files
// outside the marker roots, and markdown anywhere else.
//
// In a scanned file, fenced code blocks are skipped (an info string is not),
// as are backtick spans that ARE a marker name (agent-design's form rule
// quotes the banned markers in backticks). A span that merely contains one,
// or holds a task number, is scanned - that is the leak. A date inside a code
// span, or inside a path, URL or filename, is not counted. A reviewed
// exclusion (`skill-markers.toml`) excuses LISTED SHAPES of one file, never
// the file whole. That file ships publicly, so it may not name a private path.
//
// Fail closed: a tree that is not a git repository, an index that does not list
// the root `CLAUDE.md`, a required root that is absent or holds no file in
// range, a symlinked root, an unreadable or non-UTF-8 file, an unparseable
// exclusions file, and a fence left open at EOF (which would hide the rest of
// the file) are each a failure, never a pass.

/// Which markdown under a root is in range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    /// The root is itself the one file.
    TheFile,
    /// `SKILL.md` and `references/**/*.md`.
    Skills,
    /// Every `*.md` below the root.
    AllMarkdown,
}

/// When a root may be absent. A root that exists is always scanned and must
/// hold at least one file in range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    Always,
    /// Required while `PRIVATE_DIR` exists. The public copy of this repository
    /// ships neither `plugin-private/` nor `.claude/`.
    WithPrivate,
    IfPresent,
}

const PRIVATE_DIR: &str = "plugin-private";

pub(crate) const MARKER_ROOTS: [(&str, Holds, Need); 14] = [
    ("CLAUDE.md", Holds::TheFile, Need::Always),
    ("CLAUDE.local.md", Holds::TheFile, Need::IfPresent),
    (".claude/rules", Holds::AllMarkdown, Need::IfPresent),
    (".claude/agents", Holds::AllMarkdown, Need::IfPresent),
    (".claude/commands", Holds::AllMarkdown, Need::IfPresent),
    (".claude/skills", Holds::Skills, Need::WithPrivate),
    ("plugin-public/skills", Holds::Skills, Need::Always),
    ("plugin-public/rules", Holds::AllMarkdown, Need::Always),
    ("plugin-public/agents", Holds::AllMarkdown, Need::Always),
    ("plugin-public/commands", Holds::AllMarkdown, Need::Always),
    ("plugin-private/skills", Holds::Skills, Need::WithPrivate),
    (
        "plugin-private/rules",
        Holds::AllMarkdown,
        Need::WithPrivate,
    ),
    ("plugin-private/agents", Holds::AllMarkdown, Need::IfPresent),
    (
        "plugin-private/commands",
        Holds::AllMarkdown,
        Need::IfPresent,
    ),
];

/// Each directory directly under these that holds tracked markdown is a marker
/// root or listed in `OUT_OF_RANGE`.
const RECONCILED_PARENTS: [&str; 3] = [".claude", "plugin-public", PRIVATE_DIR];

/// Markdown directories left unscanned, each with why.
const OUT_OF_RANGE: [(&str, &str); 3] = [
    (
        ".claude/agent-memory",
        "an agent's own notes, dated by design",
    ),
    (
        ".claude/stash",
        "session carriers, dated snapshots by design",
    ),
    (
        "plugin-public/canon",
        "canon source and its records, read on demand and carrying rulings",
    ),
];

/// Files an agent loads from whatever directory holds them.
pub(crate) const PROJECT_FILES: [&str; 2] = ["CLAUDE.md", "CLAUDE.local.md"];

/// A provenance marker shape. Closed set: adding a shape is a reviewed edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Shape {
    IsoDate,
    TaskRef,
    Measured,
    RuledBy,
    Origin,
    Validated,
    HistoryPhrase,
    /// Not a marker: a code fence opened and never closed, so everything
    /// after it was unscanned.
    UnclosedFence,
}

impl Shape {
    pub(crate) fn rule(self) -> &'static str {
        match self {
            Self::IsoDate => "marker-iso-date",
            Self::TaskRef => "marker-task-ref",
            Self::Measured => "marker-measured",
            Self::RuledBy => "marker-ruled-by",
            Self::Origin => "marker-origin",
            Self::Validated => "marker-validated",
            Self::HistoryPhrase => "marker-history-phrase",
            Self::UnclosedFence => "marker-unclosed-fence",
        }
    }

    /// The inverse of `rule` for every shape an exclusion may name.
    /// `UnclosedFence` is deliberately absent: a fence that hides the rest of
    /// a file must never be excusable.
    fn from_rule(name: &str) -> Option<Self> {
        [
            Self::IsoDate,
            Self::TaskRef,
            Self::Measured,
            Self::RuledBy,
            Self::Origin,
            Self::Validated,
            Self::HistoryPhrase,
        ]
        .into_iter()
        .find(|s| s.rule() == name)
    }
}

/// Backtick spans whose whole trimmed text is one of these are quoted marker
/// names and so skippable.
const MARKER_NAMES: [&str; 11] = [
    "(measured",
    "Origin:",
    "Validated:",
    "Surfaced:",
    "Ruled by",
    "Measured",
    "measured",
    "used to",
    "earlier version of this",
    "previous version of this",
    "first version of this",
];

/// History phrases matched whole, in lowercase.
const HISTORY_PHRASES: [&str; 3] = [
    "earlier version of this",
    "previous version of this",
    "first version of this",
];
/// History phrases that a year from 2020 to 2039 follows. The narrow span
/// keeps counts ("until 2048 bytes") out.
const DATED_PHRASES: [&str; 2] = ["inverted ", "until "];
/// Before "used to", these make it passive or "accustomed to", not history.
const BE_FORMS: [&str; 23] = [
    "am", "is", "are", "was", "were", "be", "been", "being", "isn't", "aren't", "wasn't",
    "weren't", "get", "gets", "got", "getting", "it's", "that's", "what's", "there's", "here's",
    "he's", "she's",
];
/// Adverbs (besides `-ly` words) that may sit between a be-form and "used to".
const ADVERBS: [&str; 8] = [
    "also", "often", "then", "not", "still", "now", "never", "always",
];
/// Words of a paragraph kept to match a phrase across line breaks: the longest
/// phrase plus the words looked back over.
const CARRY_WORDS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit {
    /// 1-based.
    pub(crate) line: usize,
    pub(crate) shape: Shape,
    pub(crate) excerpt: String,
    /// Each occurrence of the shape on the line, as the text that matched (a
    /// date, a task ref, a phrase). Empty for `UnclosedFence`.
    pub(crate) found: Vec<String>,
}

/// One in-range file with its shape hits, found before any exclusion applies.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Scanned {
    /// Repo-relative, `/`-separated.
    path: String,
    is_skill_md: bool,
    hits: Vec<Hit>,
}

/// A code fence found on one line: its character, run length and the info
/// string after the run (empty on a closer).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fence {
    ch: char,
    len: usize,
    info: String,
}

/// Strips one leading block-quote or list marker (`>`, `-`/`*`/`+`, `1.`/`1)`
/// followed by a space) from an already left-trimmed line.
fn strip_block_marker(t: &str) -> Option<&str> {
    if let Some(rest) = t.strip_prefix('>') {
        return Some(rest.trim_start());
    }
    let after_bullet = t
        .strip_prefix(['-', '*', '+'])
        .filter(|r| r.starts_with(' '));
    if let Some(rest) = after_bullet {
        return Some(rest.trim_start());
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    let after_num = t
        .get(digits..)
        .filter(|_| digits > 0)
        .and_then(|r| r.strip_prefix(['.', ')']))
        .filter(|r| r.starts_with(' '));
    after_num.map(str::trim_start)
}

/// Columns of leading whitespace, a tab counting four.
fn indent_of(line: &str) -> usize {
    line.chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Updates the content columns of the list items `line` is inside: a non-blank
/// line leaves those it is indented less than, and a list item opens one.
fn track_lists(columns: &mut Vec<usize>, line: &str) {
    let t = line.trim_start();
    if t.is_empty() {
        return;
    }
    let indent = indent_of(line);
    while columns.last().is_some_and(|&column| column > indent) {
        columns.pop();
    }
    if !t.starts_with('>')
        && let Some(rest) = strip_block_marker(t)
    {
        columns.push(indent + t.len() - rest.len());
    }
}

/// The fence a line opens or closes, if any. A leading block-quote or list
/// marker is stripped first (fences live inside list items); a fence indented
/// four or more columns past `base`, the enclosing list item's content column,
/// with no such marker is an indented code block, not a fence; a backtick opener whose info string holds a backtick is inline
/// code, not a fence (CommonMark).
fn fence_run(line: &str, base: usize) -> Option<Fence> {
    let indent = indent_of(line);
    let mut t = line.trim_start();
    let mut marked = false;
    while let Some(rest) = strip_block_marker(t) {
        t = rest;
        marked = true;
    }
    if !marked && indent >= base + 4 {
        return None;
    }
    let ch = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = t.chars().take_while(|&x| x == ch).count();
    if len < 3 {
        return None;
    }
    let info: String = t.chars().skip(len).collect();
    if ch == '`' && info.contains('`') {
        return None;
    }
    Some(Fence { ch, len, info })
}

/// Blanks every backtick span whose trimmed text IS a marker name (a quoted
/// name, not a span that merely mentions one: `Surfaced: 2026-10-06` is data).
fn mask_named_spans(line: &str) -> String {
    blank_spans(line, |inner| MARKER_NAMES.contains(&inner.trim()))
}

/// Blanks every backtick span `blank` picks by its inner text. Works on `char`s
/// with checked access, so no index can land inside a code point.
fn blank_spans(line: &str, blank: impl Fn(&str) -> bool) -> String {
    let cs: Vec<char> = line.chars().collect();
    let text = |a: usize, b: usize| -> String {
        cs.get(a..b).map(|s| s.iter().collect()).unwrap_or_default()
    };
    let run_at = |i: usize| cs.iter().skip(i).take_while(|&&c| c == '`').count();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    let mut copied = 0;
    while i < cs.len() {
        if cs.get(i) != Some(&'`') {
            i += 1;
            continue;
        }
        let open = run_at(i);
        let inner_start = i + open;
        // The closing run must be exactly as long as the opening one.
        let mut j = inner_start;
        let mut close = None;
        while j < cs.len() {
            if cs.get(j) == Some(&'`') {
                let run = run_at(j);
                if run == open {
                    close = Some(j);
                    break;
                }
                j += run;
            } else {
                j += 1;
            }
        }
        match close {
            Some(c) if blank(&text(inner_start, c)) => {
                out.push_str(&text(copied, i));
                out.push_str(&" ".repeat(c + open - i));
                copied = c + open;
                i = copied;
            }
            Some(c) => i = c + open,
            None => i = inner_start,
        }
    }
    out.push_str(&text(copied, cs.len()));
    out
}

/// Whether `token` is a path, a URL or a filename: it holds a slash and a
/// letter, or ends in an extension that holds a letter.
fn is_name(token: &str) -> bool {
    #[cfg(test)]
    BYTES_JUDGED.set(BYTES_JUDGED.get() + token.len());
    let token = token.trim_end_matches(['.', ':', '!', '?']);
    let path = token.contains(['/', '\\']) && token.contains(|c: char| c.is_ascii_alphabetic());
    let extension = token.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && (1..=5).contains(&ext.len())
            && ext.bytes().all(|b| b.is_ascii_alphanumeric())
            && ext.bytes().any(|b| b.is_ascii_alphabetic())
    });
    path || extension
}

/// Every `20\d\d-\d\d-\d\d` not embedded in a longer digit run, and not
/// part of a path, URL or filename. The line is split once, at whitespace and
/// the punctuation that cannot be part of a path (so a date in a link's label
/// is not in its target), and each token is judged once: linear in the line.
fn iso_dates(s: &str) -> Vec<String> {
    let ends = |c: char| c.is_whitespace() || "[](){}<>\"'`|,;*".contains(c);
    s.split(ends)
        .filter(|token| !is_name(token))
        .flat_map(dates_in)
        .collect()
}

/// The dates in one token. `d` in the template stands for any ASCII digit.
fn dates_in(token: &str) -> Vec<String> {
    const TEMPLATE: &[u8; 10] = b"20dd-dd-dd";
    let mut padded = vec![b' '];
    padded.extend_from_slice(token.as_bytes());
    padded.push(b' ');
    padded
        .windows(12)
        .filter_map(|w| {
            let body = w.get(1..11)?;
            let dated = body.iter().zip(TEMPLATE).all(|(c, t)| {
                if *t == b'd' {
                    c.is_ascii_digit()
                } else {
                    c == t
                }
            }) && w.first().is_some_and(|c| !c.is_ascii_digit())
                && w.last().is_some_and(|c| !c.is_ascii_digit());
            // A match is all ASCII digits and hyphens, so nothing is replaced.
            dated.then(|| String::from_utf8_lossy(body).into_owned())
        })
        .collect()
}

/// `#` + 3-5 digits, first digit non-zero, on word boundaries. The non-zero
/// first digit is what keeps `#000` (a hex colour) out; `AC#7` is out by
/// length, `#fff` by having no digits, `#1a2b3c` by the trailing letter. A
/// hex colour of three non-zero digits (`#333`) WOULD match - a known edge
/// (an exclusion file entry is the remedy).
fn task_refs(s: &str) -> Vec<String> {
    let found = |i: usize| {
        let prev_alnum = s
            .get(..i)
            .and_then(|p| p.chars().next_back())
            .is_some_and(char::is_alphanumeric);
        let rest = s.get(i + 1..).unwrap_or_default();
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let after_ok = rest
            .as_bytes()
            .get(digits)
            .is_none_or(|a| !a.is_ascii_alphanumeric() && *a != b'_');
        let is_ref = !prev_alnum
            && (3..=5).contains(&digits)
            && rest.bytes().next() != Some(b'0')
            && after_ok;
        is_ref.then(|| format!("#{}", rest.get(..digits).unwrap_or_default()))
    };
    s.match_indices('#').filter_map(|(i, _)| found(i)).collect()
}

/// `Measured 20NN`, or `(measured` in any case.
fn measured(s: &str) -> Vec<String> {
    let dated = s.match_indices("Measured 20").filter_map(|(i, m)| {
        let rest = s.get(i + m.len()..).unwrap_or_default();
        let year: String = rest.chars().take(2).filter(char::is_ascii_digit).collect();
        (year.len() == 2).then(|| format!("{m}{year}"))
    });
    let lower = s.to_ascii_lowercase();
    let parenthesised = lower.match_indices("(measured").map(|(_, m)| m.to_owned());
    dated.chain(parenthesised).collect()
}

fn excerpt(line: &str) -> String {
    let t = line.trim();
    match t.char_indices().nth(100) {
        Some((cut, _)) => format!("{}...", t.get(..cut).unwrap_or(t)),
        None => t.to_owned(),
    }
}

/// Lowercased, emphasis marks dropped, block-quote markers stripped, runs of
/// whitespace collapsed: the form history phrases are matched in.
fn words_of(text: &str) -> String {
    text.trim_start_matches(|c: char| c == '>' || c.is_whitespace())
        .replace(['*', '_'], "")
        .replace('\u{2019}', "'")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn bare_word(w: &str) -> &str {
    w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
}

/// Whether "used to <next>", preceded by `before`, describes a former state.
fn is_former_state(before: &str, after: &str) -> bool {
    let mut back = before.split_whitespace().rev().map(bare_word);
    let is_be = |w: &str| BE_FORMS.contains(&w) || w.ends_with("'re") || w.ends_with("'m");
    let passive = match back.next() {
        Some(w) if is_be(w) => true,
        Some(w) if ADVERBS.contains(&w) || w.ends_with("ly") => back.next().is_some_and(is_be),
        _ => false,
    };
    let verb = after.split_whitespace().next().map_or("", bare_word);
    !passive && !verb.is_empty()
}

/// Byte ranges of every history phrase in `text` (the `words_of` form). A
/// range ends after the last word the decision read.
fn history_ranges(text: &str) -> Vec<(usize, usize)> {
    let starts_word = |i: usize| {
        !text
            .get(..i)
            .and_then(|p| p.chars().next_back())
            .is_some_and(char::is_alphanumeric)
    };
    let rest = |i: usize| text.get(i..).unwrap_or_default();
    let mut out = Vec::new();
    for phrase in HISTORY_PHRASES {
        for (i, m) in text.match_indices(phrase) {
            let end = i + m.len();
            if starts_word(i) && !rest(end).starts_with(char::is_alphanumeric) {
                out.push((i, end));
            }
        }
    }
    for phrase in DATED_PHRASES {
        for (i, m) in text.match_indices(phrase) {
            let year = rest(i + m.len());
            let dated = matches!(year.as_bytes(), [b'2', b'0', b'2' | b'3', d, ..] if d.is_ascii_digit())
                && !year
                    .get(4..)
                    .unwrap_or_default()
                    .starts_with(char::is_alphanumeric);
            if starts_word(i) && dated {
                out.push((i, i + m.len() + 4));
            }
        }
    }
    for (i, m) in text.match_indices("used to ") {
        let after = rest(i + m.len());
        let before = text.get(..i).unwrap_or_default();
        if starts_word(i) && is_former_state(before, after) {
            let verb = after.split(' ').next().map_or(0, str::len);
            out.push((i, i + m.len() + verb));
        }
    }
    out
}

/// Every history phrase that ends on this line, each with whether it started on
/// an earlier one. `carry` holds the tail of the paragraph so far and is updated.
fn history_phrases(carry: &mut String, line: &str) -> Vec<(String, bool)> {
    let current = words_of(line);
    if current.is_empty() {
        carry.clear();
        return Vec::new();
    }
    let carried = carry.len();
    let joined = if carry.is_empty() {
        current
    } else {
        format!("{carry} {current}")
    };
    let found = history_ranges(&joined)
        .into_iter()
        .filter(|&(_, end)| end > carried)
        .map(|(start, end)| {
            // Punctuation after the verb is not part of the phrase.
            let phrase = joined
                .get(start..end)
                .unwrap_or_default()
                .trim_end_matches(|c: char| !c.is_alphanumeric())
                .to_owned();
            (phrase, start < carried)
        })
        .collect();
    let words: Vec<&str> = joined.split(' ').collect();
    *carry = words
        .iter()
        .skip(words.len().saturating_sub(CARRY_WORDS))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    found
}

#[cfg(test)]
thread_local! {
    /// Lines handed to `scan_line` on this thread: a test bounds work by it.
    pub(crate) static LINES_SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Bytes handed to `is_name` on this thread: a test bounds work by it.
    static BYTES_JUDGED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Records every marker shape on one line of prose (or on a fence's info
/// string). `text` is what is scanned; `line` is the original line for the
/// excerpt.
fn scan_line(n: usize, text: &str, line: &str, carry: &mut String, hits: &mut Vec<Hit>) {
    #[cfg(test)]
    LINES_SCANNED.set(LINES_SCANNED.get() + 1);
    let masked = mask_named_spans(text);
    let history = history_phrases(carry, &masked);
    let mut push = |shape, excerpt, found: Vec<String>| {
        if !found.is_empty() {
            hits.push(Hit {
                line: n,
                shape,
                excerpt,
                found,
            });
        }
    };
    let literal = |marker: &str| {
        masked
            .matches(marker)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    // A date inside a code span is data, not prose.
    let prose = blank_spans(&masked, |_| true);
    push(Shape::IsoDate, excerpt(line), iso_dates(&prose));
    push(Shape::TaskRef, excerpt(line), task_refs(&masked));
    push(Shape::Measured, excerpt(line), measured(&masked));
    push(Shape::RuledBy, excerpt(line), literal("Ruled by"));
    // `Access-Control-Allow-Origin:` is a header name.
    let origins = masked
        .match_indices("Origin:")
        .filter(|&(i, _)| !masked.get(..i).is_some_and(|head| head.ends_with('-')))
        .map(|(_, m)| m.to_owned())
        .collect();
    push(Shape::Origin, excerpt(line), origins);
    push(Shape::Validated, excerpt(line), literal("Validated:"));
    let shown = match history.first() {
        Some((_, true)) => format!("(wrapped from the line above) {}", excerpt(line)),
        _ => excerpt(line),
    };
    push(
        Shape::HistoryPhrase,
        shown,
        history.into_iter().map(|(phrase, _)| phrase).collect(),
    );
}

/// Every line read as prose, fences ignored: what `hook_history` does with the
/// lines past a fence that never closes.
pub(crate) fn scan_prose(text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut carry = String::new();
    for (idx, line) in text.lines().enumerate() {
        scan_line(idx + 1, line, line, &mut carry, &mut hits);
    }
    hits
}

pub(crate) fn scan_markers_in(text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut carry = String::new();
    let mut open: Option<(char, usize)> = None;
    let mut fence_line = 0;
    let mut lists = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let n = idx + 1;
        if open.is_none() {
            track_lists(&mut lists, line);
        }
        match (open, fence_run(line, lists.last().copied().unwrap_or(0))) {
            (Some((c, len)), Some(f)) if f.ch == c && f.len >= len => {
                // A closing fence carries nothing after the run.
                if f.info.trim().is_empty() {
                    open = None;
                }
                continue;
            }
            (Some(_), _) => continue,
            (None, Some(f)) => {
                open = Some((f.ch, f.len));
                fence_line = n;
                carry.clear();
                // The info string is prose the reader sees, not code.
                scan_line(n, &f.info, line, &mut String::new(), &mut hits);
                continue;
            }
            (None, None) => {}
        }
        scan_line(n, line, line, &mut carry, &mut hits);
    }
    if open.is_some() {
        hits.push(Hit {
            line: fence_line,
            shape: Shape::UnclosedFence,
            excerpt: "code fence opened here is never closed; the rest of the file was not scanned"
                .to_owned(),
            found: Vec::new(),
        });
    }
    hits
}

/// In range: a `SKILL.md`, or any `*.md` below a `references` directory.
pub(crate) fn in_marker_range(path: &str) -> bool {
    let mut parts = path.split('/').collect::<Vec<_>>();
    let Some(file) = parts.pop() else {
        return false;
    };
    file == SKILL_FILE || parts.contains(&"references")
}

/// What `rel` under `repo_root` is, without following links: `None` when it
/// does not exist. A symlink in any component, and any error other than "not
/// found", is inoperable, never absent.
fn root_type(repo_root: &Path, rel: &str) -> Result<Option<fs::FileType>> {
    let mut path = repo_root.to_path_buf();
    let mut found = None;
    for part in rel.split('/') {
        path.push(part);
        let ty = match fs::symlink_metadata(&path) {
            Ok(meta) => meta.file_type(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("stat {}", path.display())),
        };
        if ty.is_symlink() {
            bail!(
                "{} is a symlink; the check does not follow links",
                path.display()
            );
        }
        found = Some(ty);
    }
    Ok(found)
}

/// Everything in range, and which roots exist and which do not.
struct Population {
    files: Vec<Scanned>,
    present: Vec<&'static str>,
    absent: Vec<&'static str>,
}

/// The index of the git repository at `repo_root`, as `/`-separated paths.
fn tracked_paths(repo_root: &Path) -> Result<Vec<String>> {
    let index = git2::Repository::open(repo_root)
        .and_then(|repo| repo.index())
        .with_context(|| {
            format!(
                "reading the index of the git repository at {}",
                repo_root.display()
            )
        })?;
    index
        .iter()
        .map(|e| String::from_utf8(e.path).context("a tracked path is not valid UTF-8"))
        .collect()
}

fn under(root: &str, path: &str) -> bool {
    path.strip_prefix(root)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Refuses a tracked markdown file in a directory that is neither scanned nor
/// listed as out of range.
fn reconcile_range(tracked: &[String]) -> Result<()> {
    for path in tracked.iter().filter(|p| p.ends_with(".md")) {
        let mut parts = path.splitn(3, '/');
        let (Some(parent), Some(child), Some(_)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !RECONCILED_PARENTS.contains(&parent) {
            continue;
        }
        let dir = format!("{parent}/{child}");
        let listed = MARKER_ROOTS.iter().any(|(root, ..)| *root == dir)
            || OUT_OF_RANGE.iter().any(|(out, _)| *out == dir);
        if !listed {
            bail!(
                "{dir} holds markdown but is neither a marker root nor listed out of range \
                 ({path}); add it to MARKER_ROOTS or OUT_OF_RANGE"
            );
        }
    }
    Ok(())
}

fn read_marked(rel: String, file: &Path) -> Result<Scanned> {
    // `read_to_string`, not lossy: a non-UTF-8 file is unreadable to this
    // check and must fail, not be scanned as mangled text.
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    Ok(Scanned {
        is_skill_md: Path::new(&rel).file_name().and_then(|n| n.to_str()) == Some(SKILL_FILE),
        hits: scan_markers_in(&text),
        path: rel,
    })
}

fn scan_markers(repo_root: &Path) -> Result<Population> {
    let tracked = tracked_paths(repo_root)?;
    reconcile_range(&tracked)?;
    let private = root_type(repo_root, PRIVATE_DIR)?.is_some();
    let mut out = Vec::new();
    let mut present = Vec::new();
    let mut absent = Vec::new();
    for (root, holds, need) in MARKER_ROOTS {
        let path = repo_root.join(root);
        let Some(ty) = root_type(repo_root, root)? else {
            if need == Need::Always || (need == Need::WithPrivate && private) {
                bail!("marker root {root} does not exist at {}", path.display());
            }
            absent.push(root);
            continue;
        };
        present.push(root);
        let mut visit = |rel: String, file: &Path| -> Result<()> {
            if holds == Holds::Skills && !in_marker_range(&rel) {
                return Ok(());
            }
            out.push(read_marked(rel, file)?);
            Ok(())
        };
        match holds {
            Holds::TheFile if ty.is_file() => visit(root.to_owned(), &path)?,
            Holds::Skills | Holds::AllMarkdown if ty.is_dir() => walk_md(&path, root, &mut visit)?,
            _ => bail!("marker root {root} is not the expected file or directory"),
        }
    }
    // libgit2 reads a missing index file as an empty index, which leaves the
    // reconciliation above and the sweep below ranging over nothing.
    if !tracked.iter().any(|p| p == "CLAUDE.md") {
        bail!(
            "the git index of {} does not list CLAUDE.md; refusing to pass over a missing \
             or partial index",
            repo_root.display()
        );
    }
    for rel in tracked {
        let name = rel.rsplit('/').next().unwrap_or_default();
        let wanted = PROJECT_FILES.contains(&name) && !out.iter().any(|f| f.path == rel);
        // A tracked file deleted from the tree loads nowhere.
        if wanted && root_type(repo_root, &rel)?.is_some() {
            let path = repo_root.join(&rel);
            out.push(read_marked(rel, &path)?);
        }
    }
    Ok(Population {
        files: out,
        present,
        absent,
    })
}

/// The positive controls: every present plugin skill root meets the
/// `SKILL.md` floor, and every present root holds a file in range. A pass over
/// an emptied range is indistinguishable from a broken scan.
fn require_populated(files: &[Scanned], present: &[&str], min_per_root: usize) -> Result<()> {
    for root in SKILL_ROOTS {
        if !present.contains(&root) {
            continue;
        }
        let found = files
            .iter()
            .filter(|f| f.is_skill_md && under(root, &f.path))
            .count();
        if found < min_per_root {
            bail!(
                "found {found} {SKILL_FILE} file(s) under {root}, below --min-skills-per-root {min_per_root}; \
                 refusing to pass over an emptied root"
            );
        }
    }
    for root in present {
        if !files.iter().any(|f| under(root, &f.path)) {
            bail!("found zero files in range under {root}; refusing to pass on an empty range");
        }
    }
    Ok(())
}

/// One reviewed exclusion: one file, the listed shapes only. Exact path, no
/// globs. `UnclosedFence` can never be listed (see `parse_marker_exclusions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarkerExclusion {
    pub(crate) file: String,
    pub(crate) shapes: Vec<Shape>,
    pub(crate) reason: String,
}

/// Why an exclusions file did not parse. `detail` quotes the file, for the gate;
/// `line` and `reason` never do, for a reader that must not echo it.
#[derive(Debug)]
pub(crate) struct ExclusionsError {
    pub(crate) line: usize,
    pub(crate) reason: &'static str,
    detail: String,
}

impl fmt::Display for ExclusionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for ExclusionsError {}

pub(crate) fn parse_marker_exclusions(text: &str) -> Result<Vec<MarkerExclusion>, ExclusionsError> {
    let err = |line: usize, reason: &'static str, detail: String| ExclusionsError {
        line,
        reason,
        detail,
    };
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        err(
            e.span().map_or(1, |span| line_at(text, span.start)),
            "not valid TOML",
            format!("parsing exclusions TOML: {e}"),
        )
    })?;
    if let Some(key) = table.keys().find(|k| k.as_str() != "exclude") {
        return Err(err(
            line_of(text, key),
            "an unknown top-level key",
            format!("unknown top-level key `{key}` (only `[[exclude]]` entries are allowed)"),
        ));
    }
    let Some(entries) = table.get("exclude") else {
        return Ok(Vec::new());
    };
    let entries = entries.as_array().ok_or_else(|| {
        err(
            line_of(text, "exclude"),
            "`exclude` is not an array of tables",
            "`exclude` must be an array of tables (`[[exclude]]`)".to_owned(),
        )
    })?;
    let mut out = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let n = i + 1;
        // The line of this entry's header; line 1 for an inline array.
        let line = text
            .lines()
            .enumerate()
            .filter(|(_, l)| l.trim_start().starts_with("[[exclude]]"))
            .nth(i)
            .map_or(1, |(at, _)| at + 1);
        let bad = |reason: &'static str, detail: String| err(line, reason, detail);
        let t = entry.as_table().ok_or_else(|| {
            bad(
                "an entry is not a table",
                format!("exclude #{n}: not a table"),
            )
        })?;
        if let Some(key) = t
            .keys()
            .find(|k| !matches!(k.as_str(), "file" | "shapes" | "reason"))
        {
            return Err(bad(
                "an entry has an unknown key",
                format!("exclude #{n}: unknown key `{key}`"),
            ));
        }
        let file = t
            .get("file")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| {
                bad(
                    "an entry's `file` is not a string",
                    format!("exclude #{n}: `file` must be a string"),
                )
            })?
            .to_owned();
        let raw_shapes = t
            .get("shapes")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| {
                bad(
                    "an entry's `shapes` is not an array",
                    format!("exclude #{n} ({file}): `shapes` must be an array"),
                )
            })?;
        let mut shapes = Vec::new();
        for s in raw_shapes {
            let name = s.as_str().ok_or_else(|| {
                bad(
                    "a shape is not a string",
                    format!("exclude #{n} ({file}): shapes entries must be strings"),
                )
            })?;
            let shape = Shape::from_rule(name).ok_or_else(|| {
                bad(
                    "an unknown or non-excusable shape",
                    format!(
                        "exclude #{n} ({file}): unknown or non-excusable shape `{name}` \
                         (a marker rule name such as `marker-iso-date`; \
                         `marker-unclosed-fence` can never be excluded)"
                    ),
                )
            })?;
            if shapes.contains(&shape) {
                return Err(bad(
                    "a shape is listed twice",
                    format!("exclude #{n} ({file}): shape `{name}` is listed more than once"),
                ));
            }
            shapes.push(shape);
        }
        // A missing reason surfaces as a violation, like an empty one.
        let reason = match t.get("reason") {
            None => String::new(),
            Some(v) => v
                .as_str()
                .ok_or_else(|| {
                    bad(
                        "an entry's `reason` is not a string",
                        format!("exclude #{n} ({file}): `reason` must be a string"),
                    )
                })?
                .to_owned(),
        };
        out.push(MarkerExclusion {
            file,
            shapes,
            reason,
        });
    }
    Ok(out)
}

/// Pure evaluation of a population `require_populated` has accepted.
fn evaluate_markers(files: &[Scanned], exclusions: &[MarkerExclusion]) -> Vec<Violation> {
    let mut out = Vec::new();

    for (i, ex) in exclusions.iter().enumerate() {
        if ex.reason.trim().is_empty() {
            out.push(violation(
                &ex.file,
                "exclusion-no-reason",
                "exclusion has an empty reason".to_owned(),
            ));
        }
        if ex.shapes.is_empty() {
            out.push(violation(
                &ex.file,
                "exclusion-no-shapes",
                "exclusion excuses no shape".to_owned(),
            ));
        }
        if exclusions.iter().take(i).any(|e| e.file == ex.file) {
            out.push(violation(
                &ex.file,
                "exclusion-duplicate",
                "path is excluded by more than one entry".to_owned(),
            ));
        }
        let Some(f) = files.iter().find(|f| f.path == ex.file) else {
            out.push(violation(
                &ex.file,
                "exclusion-missing-path",
                "no in-range file exists at this path".to_owned(),
            ));
            continue;
        };
        for shape in &ex.shapes {
            if !f.hits.iter().any(|h| h.shape == *shape) {
                out.push(violation(
                    &ex.file,
                    "exclusion-stale",
                    format!(
                        "excuses `{}` but the file no longer holds it; delete it from `shapes`",
                        shape.rule()
                    ),
                ));
            }
        }
    }

    for f in files {
        for h in &f.hits {
            let excused = exclusions
                .iter()
                .any(|e| e.file == f.path && e.shapes.contains(&h.shape));
            if !excused {
                out.push(violation(
                    &format!("{}:{}", f.path, h.line),
                    h.shape.rule(),
                    h.excerpt.clone(),
                ));
            }
        }
    }
    out
}

/// What a completed run found, and what it ranged over.
struct MarkerReport {
    violations: Vec<Violation>,
    files: usize,
    absent: Vec<&'static str>,
}

/// Whether an exclusions entry for `file` is one `check-markers` refuses.
pub(crate) fn names_private_path(file: &str) -> bool {
    file.split('/')
        .any(|part| part == PRIVATE_DIR || part == ".claude")
}

fn check_markers(
    repo_root: &Path,
    exclusions_path: &Path,
    min_per_root: usize,
) -> Result<MarkerReport> {
    let text = fs::read_to_string(exclusions_path)
        .with_context(|| format!("reading exclusions file {}", exclusions_path.display()))?;
    let exclusions = parse_marker_exclusions(&text)
        .with_context(|| format!("in {}", exclusions_path.display()))?;
    // This repository's copy of the file is published, so it may not name a
    // private path. Another repository's file is its own.
    for (i, ex) in exclusions.iter().enumerate() {
        if names_private_path(&ex.file) {
            bail!(
                "in {}: exclude #{} ({}): skill-markers.toml ships publicly, so it may not name \
                 a path under `{PRIVATE_DIR}/` or `.claude/`; reword the file instead",
                exclusions_path.display(),
                i + 1,
                ex.file
            );
        }
    }
    let Population {
        files,
        present,
        absent,
    } = scan_markers(repo_root)?;
    require_populated(&files, &present, min_per_root)?;
    Ok(MarkerReport {
        violations: evaluate_markers(&files, &exclusions),
        files: files.len(),
        absent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Most cases are about the rules, not the per-root floor.
    fn evaluate(files: &[Measured], exclusions: &[Exclusion]) -> Result<Vec<Violation>> {
        super::evaluate(files, &SKILL_ROOTS, exclusions, 0)
    }

    fn skill(path: &str, bytes: usize, lines: usize) -> Measured {
        Measured {
            path: path.to_owned(),
            is_skill_md: true,
            bytes,
            lines,
            has_toc_in_head: false,
        }
    }

    fn reference(path: &str, lines: usize, toc: bool) -> Measured {
        Measured {
            path: path.to_owned(),
            is_skill_md: false,
            bytes: lines * 40,
            lines,
            has_toc_in_head: toc,
        }
    }

    fn ex(skill: &str, limits: &[Limit], reason: &str) -> Exclusion {
        Exclusion {
            kind: Kind::Skill,
            skill: skill.to_owned(),
            limits: limits.to_vec(),
            reason: reason.to_owned(),
        }
    }

    fn fx(file: &str, limits: &[Limit], reason: &str) -> Exclusion {
        Exclusion {
            kind: Kind::File,
            ..ex(file, limits, reason)
        }
    }

    const R: &str = "plugin-private/skills/editor/SKILL.redline.md";

    const A: &str = "plugin-public/skills/a/SKILL.md";
    const A_DIR: &str = "plugin-public/skills/a";

    fn rules(v: &[Violation]) -> Vec<&'static str> {
        v.iter().map(|v| v.rule).collect()
    }

    #[test]
    fn token_estimate_is_ceil_bytes_over_3_3() {
        assert_eq!(est_tokens(0), 0);
        assert_eq!(est_tokens(33), 10);
        assert_eq!(est_tokens(34), 11);
        assert_eq!(est_tokens(16_500), 5_000);
        assert_eq!(est_tokens(16_501), 5_001);
    }

    #[test]
    fn skill_at_token_cap_passes_and_one_byte_over_fails() {
        let at = [skill(A, 16_500, 10)];
        assert!(evaluate(&at, &[]).unwrap().is_empty());
        let over = [skill(A, 16_501, 10)];
        let v = evaluate(&over, &[]).unwrap();
        assert_eq!(rules(&v), ["tokens"]);
        assert_eq!(
            v[0].to_string(),
            format!("{A}: tokens: est-tokens(bytes/3.3) 5001 > limit 5000")
        );
    }

    #[test]
    fn skill_line_cap_is_500_inclusive() {
        assert!(evaluate(&[skill(A, 100, 500)], &[]).unwrap().is_empty());
        let v = evaluate(&[skill(A, 100, 501)], &[]).unwrap();
        assert_eq!(rules(&v), ["lines"]);
        assert_eq!(v[0].detail, "501 lines > limit 500");
    }

    #[test]
    fn reference_over_100_lines_needs_a_toc() {
        let r = "plugin-public/skills/a/references/x.md";
        let files = |lines, toc| [skill(A, 100, 10), reference(r, lines, toc)];
        assert!(evaluate(&files(100, false), &[]).unwrap().is_empty());
        assert!(evaluate(&files(101, true), &[]).unwrap().is_empty());
        let v = evaluate(&files(101, false), &[]).unwrap();
        assert_eq!(rules(&v), ["toc"]);
        assert_eq!(v[0].file, r);
    }

    #[test]
    fn toc_heading_matches_the_spec_regex() {
        for yes in [
            "# Contents",
            "## Table of Contents",
            "#contents",
            "### CONTENTS:",
            "# Contents (index)",
        ] {
            assert!(is_toc_heading(yes), "{yes}");
        }
        for no in [
            "Contents",
            "# Contentsx",
            "# Contents_of",
            "# The contents",
            "# Table of contentsish",
            "",
            "#",
        ] {
            assert!(!is_toc_heading(no), "{no}");
        }
    }

    #[test]
    fn toc_must_be_within_the_first_40_lines() {
        let mut inside = "x\n".repeat(39);
        inside.push_str("# Contents\n");
        inside.push_str(&"y\n".repeat(80));
        assert!(measure("r.md".to_owned(), inside.as_bytes()).has_toc_in_head);
        let mut outside = "x\n".repeat(40);
        outside.push_str("# Contents\n");
        assert!(!measure("r.md".to_owned(), outside.as_bytes()).has_toc_in_head);
    }

    #[test]
    fn exclusion_excuses_only_the_named_limit() {
        let files = [skill(A, 20_000, 600)];
        let v = evaluate(&files, &[ex(A_DIR, &[Limit::Tokens], "because")]).unwrap();
        assert_eq!(rules(&v), ["lines"]);
        let v = evaluate(
            &files,
            &[ex(A_DIR, &[Limit::Tokens, Limit::Lines], "because")],
        )
        .unwrap();
        assert!(v.is_empty());
    }

    #[test]
    fn empty_or_whitespace_reason_is_a_violation() {
        let files = [skill(A, 20_000, 10)];
        for reason in ["", "  \t\n"] {
            let v = evaluate(&files, &[ex(A_DIR, &[Limit::Tokens], reason)]).unwrap();
            assert_eq!(rules(&v), ["exclusion-no-reason"], "{reason:?}");
        }
    }

    #[test]
    fn exclusion_naming_a_missing_path_is_a_violation() {
        let files = [skill(A, 100, 10)];
        let v = evaluate(
            &files,
            &[ex("plugin-public/skills/gone", &[Limit::Tokens], "r")],
        )
        .unwrap();
        assert_eq!(rules(&v), ["exclusion-missing-path"]);
    }

    #[test]
    fn exclusion_for_a_limit_no_longer_exceeded_is_stale() {
        let files = [skill(A, 100, 10)];
        let v = evaluate(&files, &[ex(A_DIR, &[Limit::Tokens, Limit::Lines], "r")]).unwrap();
        assert_eq!(rules(&v), ["exclusion-stale", "exclusion-stale"]);
    }

    #[test]
    fn stale_is_judged_per_limit() {
        let files = [skill(A, 20_000, 10)];
        let v = evaluate(&files, &[ex(A_DIR, &[Limit::Tokens, Limit::Lines], "r")]).unwrap();
        assert_eq!(rules(&v), ["exclusion-stale"]);
        assert!(v[0].detail.starts_with("excuses `lines`"));
    }

    #[test]
    fn empty_limits_and_duplicate_entries_are_violations() {
        let files = [skill(A, 20_000, 10)];
        let v = evaluate(&files, &[ex(A_DIR, &[], "r")]).unwrap();
        assert!(rules(&v).contains(&"exclusion-no-limits"));
        let dup = [
            ex(A_DIR, &[Limit::Tokens], "r"),
            ex(A_DIR, &[Limit::Tokens], "r"),
        ];
        let v = evaluate(&files, &dup).unwrap();
        assert_eq!(rules(&v), ["exclusion-duplicate"]);
    }

    #[test]
    fn zero_skill_md_is_an_error_not_a_pass() {
        let e = evaluate(&[], &[]).unwrap_err();
        assert!(e.to_string().contains("zero SKILL.md"), "{e}");
        let only_ref = [reference("plugin-public/skills/a/r.md", 5, false)];
        let e = evaluate(&only_ref, &[]).unwrap_err();
        assert!(e.to_string().contains("zero SKILL.md"), "{e}");
    }

    #[test]
    fn per_root_floor_refuses_below_and_passes_at_the_threshold() {
        let one_root = [skill(A, 100, 10)];
        let e = super::evaluate(&one_root, &SKILL_ROOTS, &[], 1).unwrap_err();
        assert!(
            e.to_string().contains("under plugin-private/skills")
                && e.to_string().contains("--min-skills-per-root 1"),
            "{e}"
        );
        let both = [
            skill(A, 100, 10),
            skill("plugin-private/skills/b/SKILL.md", 100, 10),
        ];
        assert!(
            super::evaluate(&both, &SKILL_ROOTS, &[], 1)
                .unwrap()
                .is_empty()
        );
        let e = super::evaluate(&both, &SKILL_ROOTS, &[], 2).unwrap_err();
        assert!(e.to_string().contains("found 1"), "{e}");
    }

    #[test]
    fn file_exclusion_excuses_toc_only_for_that_exact_file() {
        let files = [skill(A, 100, 10), reference(R, 143, false)];
        assert_eq!(rules(&evaluate(&files, &[]).unwrap()), ["toc"]);
        assert!(
            evaluate(&files, &[fx(R, &[Limit::Toc], "why")])
                .unwrap()
                .is_empty()
        );
        let v = evaluate(
            &files,
            &[fx("plugin-private/skills/editor", &[Limit::Toc], "why")],
        )
        .unwrap();
        assert_eq!(rules(&v), ["toc", "exclusion-missing-path"]);
    }

    #[test]
    fn file_exclusion_reconciles_like_a_skill_exclusion() {
        let over = [skill(A, 100, 10), reference(R, 143, false)];
        let v = evaluate(&over, &[fx(R, &[Limit::Toc], " ")]).unwrap();
        assert_eq!(rules(&v), ["exclusion-no-reason"]);
        let v = evaluate(&over, &[fx("gone.md", &[Limit::Toc], "r")]).unwrap();
        assert!(rules(&v).contains(&"exclusion-missing-path"));
        let with_toc = [skill(A, 100, 10), reference(R, 143, true)];
        let v = evaluate(&with_toc, &[fx(R, &[Limit::Toc], "r")]).unwrap();
        assert_eq!(rules(&v), ["exclusion-stale"]);
        let short = [skill(A, 100, 10), reference(R, 100, false)];
        let v = evaluate(&short, &[fx(R, &[Limit::Toc], "r")]).unwrap();
        assert_eq!(rules(&v), ["exclusion-stale"]);
        let dup = [fx(R, &[Limit::Toc], "r"), fx(R, &[Limit::Toc], "r")];
        let v = evaluate(&over, &dup).unwrap();
        assert_eq!(rules(&v), ["exclusion-duplicate"]);
    }

    #[test]
    fn a_file_entry_cannot_name_a_skill_md_nor_a_skill_entry_a_reference() {
        let files = [skill(A, 20_000, 10), reference(R, 143, false)];
        let v = evaluate(&files, &[fx(A, &[Limit::Toc], "r")]).unwrap();
        assert!(rules(&v).contains(&"exclusion-missing-path"));
        assert!(rules(&v).contains(&"tokens"));
    }

    #[test]
    fn parse_accepts_a_well_formed_file_and_rejects_bad_ones() {
        let ok =
            "[[exclude]]\nskill = \"p/s/a\"\nlimits = [\"tokens\", \"lines\"]\nreason = \"why\"\n";
        let parsed = parse_exclusions(ok).unwrap();
        assert_eq!(parsed, [ex("p/s/a", &[Limit::Tokens, Limit::Lines], "why")]);
        assert!(parse_exclusions("").unwrap().is_empty());
        let missing_reason = "[[exclude]]\nskill = \"p\"\nlimits = [\"tokens\"]\n";
        assert_eq!(parse_exclusions(missing_reason).unwrap()[0].reason, "");
        let file_ok = "[[exclude]]\nfile = \"p/r.md\"\nlimits = [\"toc\"]\nreason = \"why\"\n";
        assert_eq!(
            parse_exclusions(file_ok).unwrap(),
            [fx("p/r.md", &[Limit::Toc], "why")]
        );
        for (bad, needle) in [
            (
                "[[exclude]]\nskill = \"p\"\nlimits = [\"toc\"]\nreason = \"r\"\n",
                "not valid on this entry kind",
            ),
            (
                "[[exclude]]\nfile = \"p.md\"\nlimits = [\"tokens\"]\nreason = \"r\"\n",
                "not valid on this entry kind",
            ),
            (
                "[[exclude]]\nskill = \"p\"\nlimits = [\"tokens\", \"tokens\"]\nreason = \"r\"\n",
                "more than once",
            ),
            (
                "[[exclude]]\nskill = \"p\"\nfile = \"q\"\nlimits = [\"tokens\"]\nreason = \"r\"\n",
                "exactly one of",
            ),
        ] {
            let e = parse_exclusions(bad).unwrap_err();
            assert!(e.to_string().contains(needle), "{bad}: {e}");
        }
        for bad in [
            "[[exclude]]\nskill = \"p\"\nlimits = [\"bytes\"]\nreason = \"r\"\n",
            "[[exclude]]\nskill = \"p\"\nlimits = [\"tokens\"]\nreason = \"r\"\nextra = 1\n",
            "[[exclude]]\nlimits = [\"tokens\"]\nreason = \"r\"\n",
            "stray = 1\n",
            "exclude = 3\n",
            "not toml [",
        ] {
            parse_exclusions(bad).unwrap_err();
        }
    }

    #[test]
    fn skill_dir_strips_the_filename() {
        assert_eq!(skill_dir(A), A_DIR);
    }
}

#[cfg(test)]
mod marker_tests {
    use super::*;

    fn shapes(text: &str) -> Vec<Shape> {
        scan_markers_in(text).iter().map(|h| h.shape).collect()
    }

    fn scanned(path: &str, text: &str) -> Scanned {
        Scanned {
            path: path.to_owned(),
            is_skill_md: path.ends_with("SKILL.md"),
            hits: scan_markers_in(text),
        }
    }

    fn mex(file: &str, shapes: &[Shape], reason: &str) -> MarkerExclusion {
        MarkerExclusion {
            file: file.to_owned(),
            shapes: shapes.to_vec(),
            reason: reason.to_owned(),
        }
    }

    const A: &str = "plugin-public/skills/a/SKILL.md";
    const R: &str = "plugin-public/skills/a/references/x.md";

    fn rules(v: &[Violation]) -> Vec<&'static str> {
        v.iter().map(|v| v.rule).collect()
    }

    #[test]
    fn each_listed_shape_is_found() {
        assert_eq!(shapes("ruled 2026-10-06 here"), [Shape::IsoDate]);
        assert_eq!(shapes("open as #3518."), [Shape::TaskRef]);
        assert_eq!(shapes("Measured 2026 on a probe"), [Shape::Measured]);
        assert_eq!(shapes("a rate (measured on 40 runs)"), [Shape::Measured]);
        assert_eq!(shapes("Ruled by Peter"), [Shape::RuledBy]);
        assert_eq!(shapes("Origin: a session"), [Shape::Origin]);
        assert_eq!(shapes("Validated: twice"), [Shape::Validated]);
    }

    #[test]
    fn hex_colours_and_short_refs_and_plain_words_do_not_match() {
        for clean in [
            "Use #000 or #fff sparingly",
            "tint #1a2b3c, not #123456",
            "criterion AC#7 holds",
            "a #12 and a #123456 are not task refs",
            "the value was measured against the cap",
            "ruled by nothing; Measured values differ",
            "version 2026 and 2026-10 and 12026-10-06-1",
            "#3518a is not a ref",
        ] {
            assert!(shapes(clean).is_empty(), "{clean}");
        }
    }

    #[test]
    fn task_ref_boundaries() {
        assert_eq!(shapes("(#3518)"), [Shape::TaskRef]);
        assert_eq!(shapes("#1234 and #99999"), [Shape::TaskRef]);
        assert!(shapes("#100000").is_empty());
        assert!(shapes("x#3518").is_empty());
    }

    #[test]
    fn fenced_blocks_are_skipped_in_both_fence_styles() {
        let t = "```\n2026-10-06 #3518\n```\n~~~sh\nRuled by x\n~~~\nafter 2026-10-06\n";
        let hits = scan_markers_in(t);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 7);
    }

    #[test]
    fn a_longer_fence_is_not_closed_by_a_shorter_one() {
        let t = "````\n```\n2026-10-06\n```\n````\n";
        assert!(scan_markers_in(t).is_empty());
    }

    #[test]
    fn an_unclosed_fence_fails_rather_than_hiding_the_rest() {
        let hits = scan_markers_in("ok\n```\n2026-10-06\n");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].shape, Shape::UnclosedFence);
        assert_eq!(hits[0].line, 2);
    }

    #[test]
    fn list_item_fences_open_and_close_and_prose_between_them_is_scanned() {
        let t =
            "- ```\n  code 2026-01-01\n  ```\n\nprose ruled 2026-10-06\n\n1. ```sh\n   x\n   ```\n";
        let hits = scan_markers_in(t);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!((hits[0].line, hits[0].shape), (5, Shape::IsoDate));
        // A block-quote prefix is stripped the same way.
        assert!(scan_markers_in("> ```\n> 2026-10-06\n> ```\n").is_empty());
    }

    #[test]
    fn the_info_string_is_scanned() {
        let hits = scan_markers_in("```sh 2026-10-06\ncode\n```\n");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!((hits[0].line, hits[0].shape), (1, Shape::IsoDate));
    }

    #[test]
    fn a_backtick_opener_with_a_backtick_in_its_info_is_inline_code_not_a_fence() {
        let hits = scan_markers_in("```x` ruled 2026-10-06\nnext\n");
        assert_eq!(shapes_of(&hits), [Shape::IsoDate]);
        assert_eq!(hits[0].line, 1);
    }

    #[test]
    fn four_space_indent_is_an_indented_code_block_not_a_fence() {
        let hits = scan_markers_in("    ```\n2026-10-06\n");
        assert_eq!(shapes_of(&hits), [Shape::IsoDate]);
        assert_eq!(hits[0].line, 2);
    }

    fn shapes_of(hits: &[Hit]) -> Vec<Shape> {
        hits.iter().map(|h| h.shape).collect()
    }

    #[test]
    fn only_a_span_that_is_a_marker_name_is_skipped() {
        // agent-design's form rule quotes the banned markers like this.
        assert!(
            shapes("the `Origin:` / `Validated:` / `Surfaced:` tail and `Ruled by`").is_empty()
        );
        assert!(shapes("a ` Measured ` span and a `(measured` span").is_empty());
        // A span merely CONTAINING a marker name is scanned, for everything
        // but a date.
        assert_eq!(shapes("a `Measured 2026-10-06` span"), [Shape::Measured]);
        assert_eq!(shapes("`Surfaced: 2026-10-06 #3518`"), [Shape::TaskRef]);
        assert_eq!(shapes("unmeasured 2026-10-06"), [Shape::IsoDate]);
        // Bare data in a span is the leak, a date aside.
        assert_eq!(shapes("see `#3518` and `2026-10-06`"), [Shape::TaskRef]);
        assert_eq!(shapes("`Origin:` then Origin: bare"), [Shape::Origin]);
        assert_eq!(shapes("unmatched ` tick Origin: x"), [Shape::Origin]);
        assert_eq!(shapes("``a ` Origin: b`` not a name"), [Shape::Origin]);
    }

    #[test]
    fn a_date_in_a_path_url_or_filename_is_not_history() {
        for name in [
            "see docs/reviews/2026-09-06-routing.md",
            "read `notes` in 2026-09-06-notes.md.",
            "from https://example.invalid/posts/2026-09-06/x",
            "[the report](../2026-09-06.md)",
            "backup-2026-09-06.tar holds it",
        ] {
            assert!(shapes(name).is_empty(), "{name}");
        }
        for prose in [
            "ruled 2026-09-06.",
            "(2026-09-06)",
            "between 2026-09-06/07",
            "[ruled 2026-09-06](docs/x.md)",
            "docs/x.md changed 2026-09-06",
            "stamped 2026-09-06T12:00",
            "on 2026-09-06, e.g. a.b",
        ] {
            assert_eq!(shapes(prose), [Shape::IsoDate], "{prose}");
        }
    }

    #[test]
    fn a_long_line_of_dates_is_judged_once_per_token() {
        let dates = 20_000;
        let line = "2026-01-01a".repeat(dates);
        BYTES_JUDGED.set(0);
        assert_eq!(iso_dates(&line).len(), dates);
        assert!(BYTES_JUDGED.get() <= line.len(), "{}", BYTES_JUDGED.get());
        // The counter did count: a zero would pass the bound above.
        assert!(BYTES_JUDGED.get() > 0);
    }

    #[test]
    fn a_date_in_a_code_span_is_not_history_and_one_beside_it_is() {
        assert!(shapes("a `2026-09-06` value and ``since 2026-09-06``").is_empty());
        assert_eq!(shapes("`date` printed 2026-09-06"), [Shape::IsoDate]);
        assert_eq!(shapes("an unmatched ` tick, 2026-09-06"), [Shape::IsoDate]);
    }

    #[test]
    fn origin_after_a_hyphen_is_a_header_name() {
        assert!(shapes("Access-Control-Allow-Origin: *").is_empty());
        for prose in ["Origin: a session", "- Origin: x", "**Origin:** x"] {
            assert_eq!(shapes(prose), [Shape::Origin], "{prose}");
        }
    }

    #[test]
    fn a_fence_indented_under_a_list_item_is_a_fence() {
        for fenced in [
            "1. Run it:\n\n    ```\n    2026-01-01\n    ```\n",
            "- a\n  - b\n\n      ~~~\n      #3518\n      ~~~\n",
        ] {
            assert!(shapes(fenced).is_empty(), "{fenced:?}");
        }
        // Past the list, or four columns past the item's content, it is not.
        for prose in [
            "1. Run it:\n\nText.\n\n    ```\n2026-01-01\n",
            "- a\n\n      ```\n2026-01-01\n",
        ] {
            assert_eq!(shapes(prose), [Shape::IsoDate], "{prose:?}");
        }
    }

    #[test]
    fn seeded_violation_fails_with_path_line_and_rule() {
        let files = [scanned(A, "clean\nnow ruled 2026-10-06\n")];
        let v = evaluate_markers(&files, &[]);
        assert_eq!(rules(&v), ["marker-iso-date"]);
        assert_eq!(
            v[0].to_string(),
            format!("{A}:2: marker-iso-date: now ruled 2026-10-06")
        );
    }

    #[test]
    fn clean_files_pass() {
        let files = [scanned(A, "# a\nbody\n"), scanned(R, "ref\n")];
        assert!(evaluate_markers(&files, &[]).is_empty());
    }

    #[test]
    fn an_exclusion_excuses_only_its_file_and_only_its_listed_shapes() {
        let files = [
            scanned(A, "2026-10-06"),
            scanned(R, "2026-10-06 and #3518\n"),
        ];
        let ex = [mex(R, &[Shape::IsoDate], "published text")];
        let v = evaluate_markers(&files, &ex);
        assert_eq!(rules(&v), ["marker-iso-date", "marker-task-ref"]);
        assert!(v[0].file.starts_with(A));
        assert!(v[1].file.starts_with(R));
    }

    #[test]
    fn a_stale_shape_fails_loud_per_listed_shape() {
        let files = [scanned(A, "# a\n"), scanned(R, "clean\n")];
        let ex = [mex(R, &[Shape::IsoDate], "was dated")];
        let v = evaluate_markers(&files, &ex);
        assert_eq!(rules(&v), ["exclusion-stale"]);
        // One shape still occurs, one does not: only the latter is stale.
        let files = [scanned(A, "# a\n"), scanned(R, "2026-10-06\n")];
        let ex = [mex(R, &[Shape::IsoDate, Shape::TaskRef], "r")];
        let v = evaluate_markers(&files, &ex);
        assert_eq!(rules(&v), ["exclusion-stale"]);
        assert!(v[0].detail.contains("marker-task-ref"), "{}", v[0].detail);
    }

    #[test]
    fn an_exclusion_for_a_missing_path_fails() {
        let files = [scanned(A, "# a\n")];
        let ex = [mex(
            "plugin-public/skills/gone/SKILL.md",
            &[Shape::IsoDate],
            "r",
        )];
        let v = evaluate_markers(&files, &ex);
        assert_eq!(rules(&v), ["exclusion-missing-path"]);
    }

    #[test]
    fn empty_reason_empty_shapes_and_duplicates_fail() {
        let files = [scanned(A, "2026-10-06")];
        let v = evaluate_markers(&files, &[mex(A, &[Shape::IsoDate], "  ")]);
        assert_eq!(rules(&v), ["exclusion-no-reason"]);
        let v = evaluate_markers(&files, &[mex(A, &[], "r")]);
        assert_eq!(rules(&v), ["exclusion-no-shapes", "marker-iso-date"]);
        let dup = [
            mex(A, &[Shape::IsoDate], "r"),
            mex(A, &[Shape::IsoDate], "r"),
        ];
        let v = evaluate_markers(&files, &dup);
        assert_eq!(rules(&v), ["exclusion-duplicate"]);
    }

    #[test]
    fn an_unclosed_fence_is_never_excusable() {
        let files = [scanned(A, "```\nx\n")];
        let e = parse_marker_exclusions(
            "[[exclude]]\nfile = \"p\"\nshapes = [\"marker-unclosed-fence\"]\nreason = \"r\"\n",
        )
        .unwrap_err();
        assert!(e.to_string().contains("can never be excluded"), "{e}");
        let v = evaluate_markers(&files, &[mex(A, &[Shape::IsoDate], "r")]);
        assert!(rules(&v).contains(&"marker-unclosed-fence"));
    }

    const SKILLS_PRESENT: [&str; 2] = ["plugin-public/skills", "plugin-private/skills"];

    #[test]
    fn zero_files_in_range_is_an_error_not_a_pass() {
        let e = require_populated(&[], &SKILLS_PRESENT, 0).unwrap_err();
        assert!(e.to_string().contains("zero files in range"), "{e}");
    }

    #[test]
    fn per_root_floor_refuses_below_and_passes_at_threshold() {
        let one = [scanned(A, "x")];
        let e = require_populated(&one, &SKILLS_PRESENT, 1).unwrap_err();
        assert!(e.to_string().contains("under plugin-private/skills"), "{e}");
        let both = [
            scanned(A, "x"),
            scanned("plugin-private/skills/b/SKILL.md", "x"),
        ];
        require_populated(&both, &SKILLS_PRESENT, 1).unwrap();
    }

    /// `used to` is history unless passive.
    #[test]
    fn used_to_is_history_unless_passive() {
        for verb in ["be", "carry", "prune", "guarantee", "read", "live"] {
            let text = format!("The gate used to {verb} it");
            assert_eq!(shapes(&text), [Shape::HistoryPhrase], "{text}");
        }
        for before in BE_FORMS {
            for text in [
                format!("It {before} used to carry"),
                format!("It {before} only used to carry"),
                format!("It {before} commonly used to carry"),
            ] {
                assert!(shapes(&text).is_empty(), "{text}");
            }
        }
    }

    #[test]
    fn a_history_phrase_is_reported_once_on_the_line_it_ends() {
        let hits = scan_markers_in("this used to\nbe here\nand stays\n");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits.first().map(|h| h.line), Some(2));
    }

    #[test]
    fn a_history_phrase_does_not_cross_a_blank_line_or_a_fence() {
        assert!(shapes("this used to\n\nbe here\n").is_empty());
        assert!(shapes("this used to\n```\nx\n```\nbe here\n").is_empty());
        assert!(shapes("> this used to\n>\n> be here\n").is_empty());
    }

    #[test]
    fn dated_phrases_need_a_four_digit_year() {
        assert_eq!(shapes("inverted 2031"), [Shape::HistoryPhrase]);
        assert_eq!(shapes("until 2031."), [Shape::HistoryPhrase]);
        for clean in [
            "until 20 minutes pass",
            "inverted 200 of them",
            "until then",
        ] {
            assert!(shapes(clean).is_empty(), "{clean}");
        }
    }

    #[test]
    fn range_is_skill_md_and_references_only() {
        assert!(in_marker_range("plugin-public/skills/a/SKILL.md"));
        assert!(in_marker_range("plugin-public/skills/a/references/x.md"));
        assert!(in_marker_range(
            "plugin-public/skills/a/references/deep/y.md"
        ));
        assert!(!in_marker_range("plugin-public/skills/a/notes.md"));
        assert!(!in_marker_range(
            "plugin-private/skills/editor/SKILL.redline.md"
        ));
    }

    #[test]
    fn exclusions_parse_and_reject_malformed_input() {
        let ok =
            "[[exclude]]\nfile = \"p/r.md\"\nshapes = [\"marker-iso-date\"]\nreason = \"why\"\n";
        assert_eq!(
            parse_marker_exclusions(ok).unwrap(),
            [mex("p/r.md", &[Shape::IsoDate], "why")]
        );
        assert!(parse_marker_exclusions("").unwrap().is_empty());
        let no_reason = "[[exclude]]\nfile = \"p\"\nshapes = []\n";
        assert_eq!(parse_marker_exclusions(no_reason).unwrap()[0].reason, "");
        for bad in [
            "[[exclude]]\nshapes = [\"marker-iso-date\"]\nreason = \"r\"\n",
            "[[exclude]]\nfile = \"p\"\nreason = \"r\"\n",
            "[[exclude]]\nfile = \"p\"\nshapes = [\"marker-bogus\"]\nreason = \"r\"\n",
            "[[exclude]]\nfile = \"p\"\nshapes = [\"marker-iso-date\", \"marker-iso-date\"]\nreason = \"r\"\n",
            "[[exclude]]\nfile = \"p\"\nshapes = [3]\nreason = \"r\"\n",
            "[[exclude]]\nfile = \"p\"\nshapes = []\nreason = \"r\"\nextra = 1\n",
            "[[exclude]]\nfile = 3\nshapes = []\nreason = \"r\"\n",
            "[[exclude]]\nfile = \"p\"\nshapes = []\nreason = 3\n",
            "stray = 1\n",
            "exclude = 3\n",
            "not toml [",
        ] {
            parse_marker_exclusions(bad).unwrap_err();
        }
    }

    #[test]
    fn excerpt_truncates_on_a_char_boundary() {
        let long = format!("{}é2026-10-06", "x".repeat(99));
        let hits = scan_markers_in(&long);
        assert!(hits[0].excerpt.ends_with("..."));
    }
}
