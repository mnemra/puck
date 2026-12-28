//! check-payload-links — fails when a skill or agent in the STAGED PAYLOAD
//! (`plugin/`) references a file that is not there (#3450, #3451).
//!
//! ⛔ THE FAILURE THIS EXISTS FOR. A skill tells an agent to read a file under
//! its `references/` and to work from that file rather than generate an
//! answer. The file exists in SOURCE and is absent from the deployed payload
//! and the release zip. The agent finds nothing, and the guard against
//! inventing the content becomes a licence to invent it, with no error.
//!
//! ⛔ THIS RUNS AGAINST `plugin/` — THE STAGED PAYLOAD — NOT AGAINST
//! `plugin-public/`/`plugin-private/` SOURCE. In the failure above the file
//! is in source and the CUT lacks it, so a source-side check is green while
//! exactly that bug ships.
//! Invoke this AFTER `just stage-plugin` has populated `plugin/` — both
//! `--payload-root` and `--repo-root` are required arguments rather than
//! CWD-derived defaults, so a caller states explicitly which tree it is
//! validating instead of trusting the working directory.
//!
//! ─── WHAT IS SCANNED (opt-out polarity) ──────────────────────────────────
//! Every `.md` file under `plugin/skills/**` and every `.md` file directly
//! under `plugin/agents/` — the whole component, not just its `SKILL.md` /
//! `<Name>.md` entrypoint, so a reference inside a nested reference document
//! is checked too. `plugin/commands/` and `plugin/hooks/` are NOT scanned —
//! the task this ships against scoped "every skill and agent" explicitly;
//! see the justfile wiring comment for why that gap is named rather than
//! silently absorbed. An empty target set REFUSES rather than passing (see
//! `discover_targets`) — the same rule `check-frontmatter.py` and
//! `source_path_check.py` both carry, for the same reason: a gate that
//! ranges over nothing cannot fail, and a moved staging layout must not
//! read as "nothing to check."
//!
//! ─── WHAT COUNTS AS A REFERENCE ──────────────────────────────────────────
//! Two shapes, drawn from the actual corpus (recon on 2026-08-24 against
//! the payload as staged for #3451):
//!   1. `${CLAUDE_PLUGIN_ROOT}/<path>` — an unambiguous, deliberate anchor.
//!      Resolved against the payload root. No file-extension requirement:
//!      `${CLAUDE_PLUGIN_ROOT}/scripts/stash-check` is real (an extensionless
//!      script) and this anchor is never written by accident, so the
//!      precision cost of allowing extensionless targets here is ~zero.
//!   2. A bare relative path inside backtick code-spans or markdown link
//!      targets (`[text](path)`) — `references/positions.md`,
//!      `skills/voice/references/positions.md`. MUST contain a `/` (a bare
//!      `SKILL.md` / `CLAUDE.md` / `Cargo.toml` mention is prose about a
//!      *kind* of file, not an instruction to open one — measured: every
//!      slash-free backtick span in the real corpus is exactly this kind of
//!      generic mention) and MUST end in a segment shaped like `name.ext`
//!      (1–6 alphanumeric characters after the last dot — a SHAPE test, not
//!      a maintained extension allowlist, so `references/data.csv` is
//!      covered without anyone adding a line here).
//!
//! ─── RESOLUTION (the part that must not gate wrong — see #3451 review) ──
//! A relative candidate is tried against TWO bases, UNGATED — either hit is
//! a pass:
//!   - the referencing file's own directory (`references/positions.md` next
//!     to `skills/voice/SKILL.md`)
//!   - the payload root (`skills/voice/references/positions.md` written from
//!     `skills/<other>/SKILL.md`, a cross-skill citation)
//!
//! Both miss → VIOLATION BY DEFAULT. The one suppression: the candidate's
//! first path segment is a directory that exists at the REPOSITORY root
//! (`scratch/`, `libs/`, `docs/`, `team/`, `plugin-public/`,
//! `plugin-private/`, …) — read from the real directory listing at scan
//! time, never a maintained list — which marks it as a citation to a real,
//! un-shipped tree rather than a broken payload reference
//! (`scratch/2026-04-16-cipipeline-synthesis.md`, a "session notes" citation
//! in a since-retired skill, is this shape). Gating resolution
//! itself on that same directory check was the defect an earlier draft of
//! this file shipped with: it would have suppressed `references/x.md`
//! itself, because `references` is not a top-level repo-root directory —
//! exactly the shape of the historical bug this tool exists to catch. Fixed
//! before landing; kept here as the reason resolution is ungated and
//! suppression is a narrow, printed exception (`Report::render` always
//! prints the suppressed list, never just a count — a silent suppressor is
//! the thing this tool exists to prevent).
//!
//! ─── ALSO CHECKED: agent/skill `skills:` frontmatter ─────────────────────
//! `skills: [a, b, c]` in a scanned file's frontmatter — every name must
//! resolve to `plugin/skills/<name>/SKILL.md`. Deliberately not a YAML
//! parser (same reasoning as `check-frontmatter.py`): this repo's frontmatter
//! is flat `key: value` scalars plus the occasional bracketed list, and a
//! real parser is the signal to add one, not the default.
//!
//! ─── NOT IN SCOPE ─────────────────────────────────────────────────────────
//! An agent's `tools:` entries are not checked — tool availability is a
//! harness property, not statically knowable from the payload (#3442 already
//! measured this the hard way). `plugin/commands/` and `plugin/hooks/` are
//! not scanned (see above).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Parser;
use walkdir::WalkDir;

/// The one anchor a candidate can carry that means "resolve against the
/// payload root, no exceptions" — see the module doc's resolution section.
const PLUGIN_ROOT_TOKEN: &str = "${CLAUDE_PLUGIN_ROOT}";

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about = "Fail when a staged skill/agent in plugin/ references a file the payload does not have"
)]
struct Cli {
    /// Root of the STAGED plugin payload to validate — `plugin/`, never
    /// `plugin-public/` or `plugin-private/`. Required rather than defaulted
    /// to a CWD-relative guess: a
    /// caller states explicitly which tree it is validating.
    #[arg(long)]
    payload_root: PathBuf,

    /// Repository root — used ONLY to tell a citation to a real, un-shipped
    /// tree (`scratch/`, `libs/`, …) apart from a broken payload reference.
    /// See the module doc's resolution section.
    #[arg(long)]
    repo_root: PathBuf,
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    match scan(&cli.payload_root, &cli.repo_root) {
        Ok(report) => {
            print!("{}", report.render());
            if report.violations.is_empty() {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            }
        }
        Err(err) => {
            eprintln!("check-payload-links: REFUSING — {err:?}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Violation {
    file: PathBuf,
    line: usize,
    reference: String,
    tried: Vec<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
struct Suppressed {
    file: PathBuf,
    line: usize,
    reference: String,
    repo_dir: String,
}

#[derive(Debug)]
struct Report {
    files_scanned: usize,
    violations: Vec<Violation>,
    suppressed: Vec<Suppressed>,
}

impl Report {
    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "check-payload-links: {} file(s) scanned\n",
            self.files_scanned
        ));
        if self.violations.is_empty() {
            out.push_str("check-payload-links: 0 broken reference(s)\n");
        } else {
            out.push_str(&format!(
                "check-payload-links: {} broken reference(s):\n",
                self.violations.len()
            ));
            for v in &self.violations {
                out.push_str(&format!(
                    "  {}:{}: `{}` — no file at any of: {}\n",
                    v.file.display(),
                    v.line,
                    v.reference,
                    v.tried
                        .iter()
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        // Always printed, never gated behind a flag — a silent suppressor is
        // the failure class this tool exists to prevent (see module doc).
        out.push_str(&format!(
            "check-payload-links: {} reference(s) suppressed as citations to un-shipped repo paths:\n",
            self.suppressed.len()
        ));
        for s in &self.suppressed {
            out.push_str(&format!(
                "  {}:{}: `{}` (matched repo-root dir `{}`)\n",
                s.file.display(),
                s.line,
                s.reference,
                s.repo_dir
            ));
        }
        out
    }
}

/// Every `.md` file under `payload_root/skills/**` and directly under
/// `payload_root/agents/` — recursive for skills (a nested reference
/// document is scanned too), flat for agents (they are never directories).
/// Refuses on an empty set: `check-frontmatter.py` and `source_path_check.py`
/// both carry this rule for the same reason — a gate ranging over nothing
/// cannot fail, and a moved staging layout must not read as "nothing to
/// check."
fn discover_targets(payload_root: &Path) -> Result<Vec<PathBuf>> {
    let mut targets = Vec::new();

    let skills_dir = payload_root.join("skills");
    if skills_dir.is_dir() {
        for entry in WalkDir::new(&skills_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() && entry.path().extension().is_some_and(|e| e == "md") {
                targets.push(entry.path().to_path_buf());
            }
        }
    }

    let agents_dir = payload_root.join("agents");
    if agents_dir.is_dir() {
        for entry in fs::read_dir(&agents_dir)
            .with_context(|| format!("failed to read {}", agents_dir.display()))?
        {
            let path = entry?.path();
            if path.is_file() && path.extension().is_some_and(|e| e == "md") {
                targets.push(path);
            }
        }
    }

    targets.sort();
    if targets.is_empty() {
        anyhow::bail!(
            "no {}/skills/**/*.md or {}/agents/*.md found — refusing to report success on an \
             empty target set; the staging layout has probably moved",
            payload_root.display(),
            payload_root.display()
        );
    }
    Ok(targets)
}

/// Top-level directory names that exist at the repository root right now —
/// read from the real listing, never maintained as a literal set. This is
/// what lets `resolve` recognise `scratch/…`, `libs/…` as citations to real,
/// un-shipped trees rather than broken payload references (see module doc).
fn repo_root_top_level_dirs(repo_root: &Path) -> Result<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    let entries = fs::read_dir(repo_root)
        .with_context(|| format!("failed to read repo root {}", repo_root.display()))?;
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(name) = entry.file_name().to_str()
        {
            set.insert(name.to_string());
        }
    }
    Ok(set)
}

#[derive(Debug, PartialEq, Eq, Clone)]
enum Candidate {
    /// Resolved against the payload root, no exceptions — see PLUGIN_ROOT_TOKEN.
    PluginRoot(String),
    /// Resolved against the referencing file's own directory OR the payload
    /// root — see `resolve`.
    Relative(String),
}

/// Every backtick-delimited code span in `line`, as CLOSED pairs only — an
/// odd trailing backtick with no closer contributes no span rather than
/// swallowing the rest of the line. `parts.len() - 1` is the total backtick
/// count; `num_pairs` closed pairs sit at odd `parts` indices
/// `1, 3, 5, …, 2*num_pairs - 1`.
fn extract_backtick_spans(line: &str) -> Vec<String> {
    let parts: Vec<&str> = line.split('`').collect();
    let backtick_count = parts.len().saturating_sub(1);
    let num_pairs = backtick_count / 2;
    parts
        .into_iter()
        .skip(1)
        .step_by(2)
        .take(num_pairs)
        .map(str::to_string)
        .collect()
}

/// Every markdown link TARGET in `line` — the `(path)` half of `[text](path)`.
/// Deliberately not a full markdown parser (same posture as
/// `check-frontmatter.py`'s frontmatter reader): no nested-paren handling,
/// scans to the next `)` after `](`. This repo's skills/agents don't nest
/// parens inside link targets today; if one does, that's the signal to grow
/// this, not a reason to add it unused.
fn extract_md_link_targets(line: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut rest = line;
    while let Some((_, after)) = rest.split_once("](") {
        match after.split_once(')') {
            Some((target, remainder)) => {
                targets.push(target.to_string());
                rest = remainder;
            }
            None => break,
        }
    }
    targets
}

fn is_path_charset(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
}

/// The final path segment is shaped like `name.ext` — a dot followed by
/// 1–6 alphanumeric characters. A SHAPE test, not a maintained extension
/// list: `references/data.csv` is covered without a line added here, and
/// `references/`, `plugin/bin`, `.git/config` (no alnum after the dot) are
/// correctly excluded. See module doc for why this matters.
fn has_file_extension_shape(candidate: &str) -> bool {
    let last_segment = candidate.rsplit('/').next().unwrap_or(candidate);
    let Some((_, ext)) = last_segment.rsplit_once('.') else {
        return false;
    };
    !ext.is_empty() && ext.len() <= 6 && ext.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Classifies a raw extracted span as a payload-reference candidate, or
/// `None` if its shape rules it out as prose. See the module doc's
/// "WHAT COUNTS AS A REFERENCE" section for the full rule and why each test
/// exists — this function is the single seam every exclusion class goes
/// through, so the unit tests below pin each one individually.
fn classify(raw: &str) -> Option<Candidate> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    if let Some(tail) = raw.strip_prefix(PLUGIN_ROOT_TOKEN) {
        let tail = tail.trim_start_matches('/');
        if tail.is_empty() || !is_path_charset(tail) || tail.ends_with('/') {
            return None;
        }
        return Some(Candidate::PluginRoot(tail.to_string()));
    }

    // A stray '$' outside the anchor above is a shell/env interpolation,
    // not a path this checker can resolve.
    if raw.contains('$') {
        return None;
    }
    // No slash: a bare `SKILL.md` / `CLAUDE.md` / `Cargo.toml` mention is
    // prose naming a KIND of file, not an instruction to open one — see
    // module doc.
    if !raw.contains('/') {
        return None;
    }
    // Absolute OS path (not `~`, which is already excluded by the charset
    // test below) — out of scope, not a payload-relative claim.
    if raw.starts_with('/') {
        return None;
    }
    // Kills URLs (`:`), placeholders (`<var>`), globs (`*`), home paths
    // (`~`), whitespace, and every other non-path character in one test.
    if !is_path_charset(raw) {
        return None;
    }
    // A directory reference, not a file.
    if raw.ends_with('/') {
        return None;
    }
    if !has_file_extension_shape(raw) {
        return None;
    }
    Some(Candidate::Relative(raw.to_string()))
}

enum Resolution {
    Ok,
    Suppressed(String),
    Violation(Vec<PathBuf>),
}

/// Resolves a classified candidate found in `file` against `payload_root`,
/// consulting `repo_top_dirs` only for the narrow suppression case. See the
/// module doc's resolution section for why this is UNGATED (both bases
/// always tried) with suppression as the exception, not the rule.
fn resolve(
    candidate: &Candidate,
    file: &Path,
    payload_root: &Path,
    repo_top_dirs: &BTreeSet<String>,
) -> Resolution {
    match candidate {
        Candidate::PluginRoot(tail) => {
            let target = payload_root.join(tail);
            if target.exists() {
                Resolution::Ok
            } else {
                Resolution::Violation(vec![target])
            }
        }
        Candidate::Relative(rel) => {
            let own_dir = file.parent().unwrap_or(payload_root);
            let own_target = own_dir.join(rel);
            let payload_target = payload_root.join(rel);
            if own_target.exists() || payload_target.exists() {
                return Resolution::Ok;
            }
            let first_segment = rel.split('/').next().unwrap_or(rel);
            if repo_top_dirs.contains(first_segment) {
                Resolution::Suppressed(first_segment.to_string())
            } else {
                Resolution::Violation(vec![own_target, payload_target])
            }
        }
    }
}

/// Returns the (1-indexed) line number and the parsed skill names from a
/// `skills: [a, b, c]` line inside `text`'s frontmatter fence, if present.
/// Deliberately not a YAML parser — see module doc.
fn find_skills_declaration(text: &str) -> Option<(usize, Vec<String>)> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.first() != Some(&"---") {
        return None;
    }
    let close_offset = lines.iter().skip(1).position(|&l| l == "---")?;
    // `close_offset` is an index into `lines[1..]`; the frontmatter body is
    // `lines[1 ..= close_offset]`.
    for (offset, line) in lines.iter().enumerate().skip(1).take(close_offset) {
        if let Some(rest) = line.strip_prefix("skills:") {
            return Some((offset + 1, parse_bracket_list(rest)));
        }
    }
    None
}

fn parse_bracket_list(s: &str) -> Vec<String> {
    let s = s.trim();
    match s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(inner) => inner
            .split(',')
            .map(|item| item.trim().trim_matches('"').trim_matches('\'').to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        // A bare unbracketed value — not observed in this repo's current
        // frontmatter, but handled rather than silently dropped.
        None if !s.is_empty() => vec![s.trim_matches('"').trim_matches('\'').to_string()],
        None => Vec::new(),
    }
}

fn scan(payload_root: &Path, repo_root: &Path) -> Result<Report> {
    let targets = discover_targets(payload_root)?;
    let repo_top_dirs = repo_root_top_level_dirs(repo_root)?;

    let mut violations = Vec::new();
    let mut suppressed = Vec::new();

    for file in &targets {
        let text = fs::read_to_string(file)
            .with_context(|| format!("failed to read {}", file.display()))?;

        for (idx, line) in text.lines().enumerate() {
            let lineno = idx + 1;
            let mut raw_candidates = extract_backtick_spans(line);
            raw_candidates.extend(extract_md_link_targets(line));

            for raw in raw_candidates {
                let Some(candidate) = classify(&raw) else {
                    continue;
                };
                match resolve(&candidate, file, payload_root, &repo_top_dirs) {
                    Resolution::Ok => {}
                    Resolution::Suppressed(repo_dir) => suppressed.push(Suppressed {
                        file: file.clone(),
                        line: lineno,
                        reference: raw,
                        repo_dir,
                    }),
                    Resolution::Violation(tried) => violations.push(Violation {
                        file: file.clone(),
                        line: lineno,
                        reference: raw,
                        tried,
                    }),
                }
            }
        }

        if let Some((lineno, skills)) = find_skills_declaration(&text) {
            for skill in skills {
                let target = payload_root.join("skills").join(&skill).join("SKILL.md");
                if !target.exists() {
                    violations.push(Violation {
                        file: file.clone(),
                        line: lineno,
                        reference: format!("skills: [{skill}]"),
                        tried: vec![target],
                    });
                }
            }
        }
    }

    Ok(Report {
        files_scanned: targets.len(),
        violations,
        suppressed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// A fixture repo root with a `plugin/` payload beneath it, so tests
    /// exercise the same two-root shape the real invocation does (repo root
    /// for suppression, payload root for staged content) rather than
    /// collapsing them.
    struct Fixture {
        _dir: TempDir,
        repo_root: PathBuf,
        payload_root: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = TempDir::new().expect("tempdir");
            let repo_root = dir.path().to_path_buf();
            let payload_root = repo_root.join("plugin");
            fs::create_dir_all(payload_root.join("skills")).unwrap();
            fs::create_dir_all(payload_root.join("agents")).unwrap();
            Self {
                _dir: dir,
                repo_root,
                payload_root,
            }
        }

        fn write_skill(&self, name: &str, body: &str) -> PathBuf {
            let dir = self.payload_root.join("skills").join(name);
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join("SKILL.md");
            fs::write(&path, body).unwrap();
            path
        }

        fn write_skill_file(&self, skill: &str, rel: &str, body: &str) {
            let path = self.payload_root.join("skills").join(skill).join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, body).unwrap();
        }

        fn write_agent(&self, name: &str, body: &str) -> PathBuf {
            let path = self.payload_root.join("agents").join(format!("{name}.md"));
            fs::write(&path, body).unwrap();
            path
        }

        fn mkdir_at_repo_root(&self, name: &str) {
            fs::create_dir_all(self.repo_root.join(name)).unwrap();
        }

        fn scan(&self) -> Report {
            scan(&self.payload_root, &self.repo_root).expect("scan should not refuse")
        }
    }

    fn frontmatter(body: &str) -> String {
        format!("---\nname: x\ndescription: x\n---\n\n{body}\n")
    }

    // ─── The positive control: the historical #3450 shape ──────────────────

    #[test]
    fn seeded_missing_reference_is_flagged_non_zero() {
        let fx = Fixture::new();
        fx.write_skill(
            "voice",
            &frontmatter(
                "read `references/positions.md` and attribute from it, rather than \
                 generating a plausible one.",
            ),
        );
        // references/positions.md deliberately NOT written — the seeded violation.
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
        assert_eq!(report.violations[0].reference, "references/positions.md");
        assert!(report.suppressed.is_empty());
    }

    #[test]
    fn same_reference_passes_once_the_sibling_file_exists() {
        let fx = Fixture::new();
        fx.write_skill(
            "voice",
            &frontmatter("read `references/positions.md` and attribute from it."),
        );
        fx.write_skill_file("voice", "references/positions.md", "positions\n");
        let report = fx.scan();
        assert!(report.violations.is_empty());
    }

    // ─── Cross-skill, payload-root-relative citation (composition -> voice) ─

    #[test]
    fn cross_skill_payload_root_relative_reference_resolves() {
        let fx = Fixture::new();
        fx.write_skill(
            "composition",
            &frontmatter(
                "The related document: `skills/voice/references/positions.md` — the \
                 stated positions.",
            ),
        );
        fx.write_skill_file("voice", "references/positions.md", "positions\n");
        let report = fx.scan();
        assert!(report.violations.is_empty(), "{:?}", report.violations);
    }

    // ─── ${CLAUDE_PLUGIN_ROOT} anchor, extensionless target ─────────────────

    #[test]
    fn plugin_root_anchor_extensionless_target_resolves() {
        let fx = Fixture::new();
        fx.write_skill(
            "stash",
            &frontmatter("`${CLAUDE_PLUGIN_ROOT}/scripts/stash-check` is the checker."),
        );
        fs::create_dir_all(fx.payload_root.join("scripts")).unwrap();
        fs::write(fx.payload_root.join("scripts/stash-check"), "#!/bin/sh\n").unwrap();
        let report = fx.scan();
        assert!(report.violations.is_empty(), "{:?}", report.violations);
    }

    #[test]
    fn plugin_root_anchor_missing_target_is_flagged() {
        let fx = Fixture::new();
        fx.write_skill(
            "stash",
            &frontmatter("`${CLAUDE_PLUGIN_ROOT}/scripts/stash-check` is the checker."),
        );
        // scripts/stash-check deliberately not written.
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
    }

    // ─── Suppression: citation to a real, un-shipped repo-root tree ────────

    #[test]
    fn citation_to_unshipped_repo_root_tree_is_suppressed_not_flagged() {
        let fx = Fixture::new();
        fx.mkdir_at_repo_root("scratch");
        fx.write_skill(
            "composition",
            &frontmatter(
                "synthesis: `scratch/2026-04-16-cipipeline-synthesis.md` (session notes).",
            ),
        );
        let report = fx.scan();
        assert!(report.violations.is_empty(), "{:?}", report.violations);
        assert_eq!(report.suppressed.len(), 1);
        assert_eq!(report.suppressed[0].repo_dir, "scratch");
    }

    #[test]
    fn without_the_repo_root_directory_the_same_reference_is_a_violation() {
        // Differ-by-one-feature pair with the test above: same candidate,
        // `scratch/` NOT created at repo root this time.
        let fx = Fixture::new();
        fx.write_skill(
            "composition",
            &frontmatter(
                "synthesis: `scratch/2026-04-16-cipipeline-synthesis.md` (session notes).",
            ),
        );
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
        assert!(report.suppressed.is_empty());
    }

    #[test]
    fn suppression_does_not_apply_to_the_plugin_root_anchor() {
        // The anchor is unambiguous by construction — no repo-root
        // suppression should ever apply to it, even if the first segment
        // after it happens to match a repo-root directory name.
        let fx = Fixture::new();
        fx.mkdir_at_repo_root("scripts");
        fx.write_skill(
            "stash",
            &frontmatter("`${CLAUDE_PLUGIN_ROOT}/scripts/stash-check` is the checker."),
        );
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
        assert!(report.suppressed.is_empty());
    }

    // ─── classify(): one test per exclusion class, each paired with a  ─────
    // ─── minimal edit that flips it back to a real candidate.          ─────

    #[test]
    fn bare_filename_with_no_slash_is_not_a_candidate() {
        assert_eq!(classify("SKILL.md"), None);
        assert_eq!(classify("CLAUDE.md"), None);
        // Add a directory component: now a candidate.
        assert!(classify("skills/SKILL.md").is_some());
    }

    #[test]
    fn angle_bracket_placeholder_is_not_a_candidate() {
        assert_eq!(classify("cmd/<binary>/main.rs"), None);
        // Same string, placeholder replaced with a real segment: a candidate.
        assert!(classify("cmd/binary/main.rs").is_some());
    }

    #[test]
    fn glob_wildcard_is_not_a_candidate() {
        assert_eq!(classify("canon/principles/P-*.md"), None);
        assert!(classify("canon/principles/P-Foo.md").is_some());
    }

    #[test]
    fn home_relative_path_is_not_a_candidate() {
        assert_eq!(
            classify("~/.claude/rules/puck-architecture-values.md"),
            None
        );
        assert!(classify("rules/puck-architecture-values.md").is_some());
    }

    #[test]
    fn url_scheme_is_not_a_candidate() {
        assert_eq!(
            classify("https://github.com/cosai-oasis/project-codeguard"),
            None
        );
        assert!(classify("github.com/project-codeguard.md").is_some());
    }

    #[test]
    fn leading_slash_absolute_path_is_not_a_candidate() {
        assert_eq!(classify("/etc/passwd.conf"), None);
        assert!(classify("etc/passwd.conf").is_some());
    }

    #[test]
    fn directory_reference_with_no_extension_is_not_a_candidate() {
        assert_eq!(classify("plugin-private/agents/"), None);
        assert!(classify("plugin-private/agents/Name.md").is_some());
    }

    #[test]
    fn extensionless_non_anchor_reference_is_not_a_candidate() {
        // Same target as the stash-check case, but WITHOUT the ${CLAUDE_PLUGIN_ROOT}
        // anchor — extensionless bare-relative paths are too noisy to trust
        // (bin/, canon/decisions/, etc. all end this way) so this class is
        // deliberately not covered outside the anchored form. See module doc.
        assert_eq!(classify("scripts/stash-check"), None);
        assert!(classify(&format!("{PLUGIN_ROOT_TOKEN}/scripts/stash-check")).is_some());
    }

    #[test]
    fn shell_interpolation_is_not_a_candidate() {
        assert_eq!(classify("$HOME/skills/voice/references/x.md"), None);
    }

    #[test]
    fn plugin_root_anchor_with_no_remainder_is_not_a_candidate() {
        assert_eq!(classify(PLUGIN_ROOT_TOKEN), None);
    }

    // ─── extension shape test: a shape rule, not a maintained allowlist ────

    #[test]
    fn extension_shape_accepts_an_extension_not_on_any_hardcoded_list() {
        // .csv is nowhere in this file — the shape test alone must accept it.
        assert!(has_file_extension_shape("references/data.csv"));
    }

    #[test]
    fn extension_shape_rejects_seven_plus_characters() {
        assert!(!has_file_extension_shape("weird/file.abcdefg"));
    }

    // ─── markdown link syntax ────────────────────────────────────────────

    #[test]
    fn markdown_link_url_is_not_flagged() {
        let fx = Fixture::new();
        fx.write_skill(
            "security",
            &frontmatter(
                "[CoSAI CodeGuard](https://github.com/cosai-oasis/project-codeguard) and \
                 [OWASP Top 10](https://github.com/OWASP/Top10).",
            ),
        );
        let report = fx.scan();
        assert!(report.violations.is_empty(), "{:?}", report.violations);
        assert!(report.suppressed.is_empty());
    }

    #[test]
    fn markdown_link_relative_path_is_checked() {
        let fx = Fixture::new();
        fx.write_skill(
            "voice",
            &frontmatter("see [positions](references/positions.md) for detail."),
        );
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
        assert_eq!(report.violations[0].reference, "references/positions.md");
    }

    // ─── skills: frontmatter check ───────────────────────────────────────

    #[test]
    fn agent_frontmatter_names_a_skill_not_in_the_payload() {
        let fx = Fixture::new();
        fx.write_agent(
            "Warden",
            "---\nname: Warden\ndescription: x\nskills: [security]\n---\n\nbody\n",
        );
        // plugin/skills/security/SKILL.md deliberately not created.
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
        assert!(report.violations[0].reference.contains("security"));
    }

    #[test]
    fn agent_frontmatter_names_a_skill_that_exists() {
        let fx = Fixture::new();
        fx.write_agent(
            "Warden",
            "---\nname: Warden\ndescription: x\nskills: [security]\n---\n\nbody\n",
        );
        fx.write_skill("security", &frontmatter("security content"));
        let report = fx.scan();
        assert!(report.violations.is_empty(), "{:?}", report.violations);
    }

    #[test]
    fn agent_frontmatter_with_multiple_skills_checks_each() {
        let fx = Fixture::new();
        fx.write_agent(
            "Rune",
            "---\nname: Rune\ndescription: x\nskills: [dev-loop, review-core, svelte-review]\n\
             ---\n\nbody\n",
        );
        fx.write_skill("dev-loop", &frontmatter("x"));
        fx.write_skill("review-core", &frontmatter("x"));
        // svelte-review deliberately missing.
        let report = fx.scan();
        assert_eq!(report.violations.len(), 1);
        assert!(report.violations[0].reference.contains("svelte-review"));
    }

    // ─── empty target set refuses rather than passing ───────────────────

    #[test]
    fn empty_target_set_refuses() {
        let dir = TempDir::new().unwrap();
        let repo_root = dir.path().to_path_buf();
        let payload_root = repo_root.join("plugin");
        fs::create_dir_all(&payload_root).unwrap();
        // No skills/ or agents/ directory at all.
        let result = scan(&payload_root, &repo_root);
        assert!(result.is_err());
        let msg = format!("{:#}", result.unwrap_err());
        assert!(msg.contains("empty target set"), "{msg}");
    }

    // ─── discover_targets: recursive for skills, flat for agents ─────────

    #[test]
    fn discover_targets_walks_skill_subdirectories() {
        let fx = Fixture::new();
        fx.write_skill("voice", &frontmatter("x"));
        fx.write_skill_file("voice", "references/positions.md", "x\n");
        let targets = discover_targets(&fx.payload_root).unwrap();
        assert_eq!(targets.len(), 2);
    }

    #[test]
    fn discover_targets_does_not_recurse_into_agent_files() {
        let fx = Fixture::new();
        fx.write_agent("Warden", "---\nname: Warden\ndescription: x\n---\n\nbody\n");
        let targets = discover_targets(&fx.payload_root).unwrap();
        assert_eq!(targets.len(), 1);
    }

    // ─── backtick span extraction: closed pairs only ──────────────────────

    #[test]
    fn unclosed_trailing_backtick_contributes_no_span() {
        let spans = extract_backtick_spans("see `a/b.md` and then `dangling");
        assert_eq!(spans, vec!["a/b.md".to_string()]);
    }

    #[test]
    fn two_closed_pairs_both_extracted() {
        let spans = extract_backtick_spans("`a/b.md` and `c/d.md`");
        assert_eq!(spans, vec!["a/b.md".to_string(), "c/d.md".to_string()]);
    }
}
