//! canon-record-check-core — validates every implementation record under a
//! canon root against `plugin-public/canon/RECORD-FORMAT.md`, schema 1
//! (#3716). `cmd/puck/canon.rs`'s `check-records` subcommand is the thin CLI
//! wrapper; every rule (R1–R18 and R21 of `docs/specs/canon-check-records.md`) lives
//! here so it is unit-testable without spawning a process.
//!
//! ⛔ OWNS ITS OWN EXIT CODE (R13/R14/R15). [`run`] never returns a
//! `Result` — a refusal (apparatus could not evaluate its predicate,
//! exit 2) must be distinguishable from a finding (a real defect, exit 1)
//! at the `just ci` boundary, and this crate's caller has a blanket
//! operational-failure exit code (3) that would swallow that distinction
//! if a refusal were smuggled through `anyhow::Result`'s `Err` arm instead
//! of being a first-class [`Outcome`] variant.
//!
//! ⛔ THE PARSE IS TWO-STAGE, ON PURPOSE. A single `serde`-derived
//! `deny_unknown_fields` struct would lose the offending implementation's
//! own `id` the moment ANY of its other fields also happened to be
//! malformed, because `toml`'s deserializer errors out of the whole
//! document before this code ever sees which entry was mid-parse. Stage
//! one (`text.parse::<toml::Table>()`) catches only outright TOML syntax
//! errors. Stage two walks the resulting `toml::Table` BY HAND, field by
//! field, entry by entry — slower to write, but every finding this
//! produces can name the entry's `id` (or the clause's `id`, when the
//! defect is the clause's own) because the id is read first and carried
//! into every finding raised for that entry afterward.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use toml::Value;
use yaml_rust2::{Yaml, YamlLoader};

// ─────────────────────────────── Public API ────────────────────────────────

/// The whole run's result. Exactly one of three shapes — never a `Result`,
/// per the module doc's exit-code note. `exit_code`/`render` are the only
/// two operations the CLI wrapper needs; everything else stays private so
/// the validation internals can change without moving the public surface.
#[derive(Debug)]
pub enum Outcome {
    /// R14: zero findings, and at least `--min-records` records found.
    Ok(String),
    /// R13: one or more `FAIL` lines. Exit 1.
    Findings(Vec<String>),
    /// R2/R14/R15: the tool could not evaluate its predicate, or the
    /// positive-control floor was not met. Exit 2 — never conflated with a
    /// finding (1) or the caller's operational-failure code (3).
    Refused(String),
}

impl Outcome {
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Outcome::Ok(_) => 0,
            Outcome::Findings(_) => 1,
            Outcome::Refused(_) => 2,
        }
    }

    /// The full stdout text `just ci`/a human reads — every `FAIL` line, or
    /// the one `ok:`/`refused:` line, each newline-terminated.
    #[must_use]
    pub fn render(&self) -> String {
        match self {
            Outcome::Ok(line) => format!("{line}\n"),
            Outcome::Findings(lines) => lines.iter().map(|l| format!("{l}\n")).collect(),
            Outcome::Refused(line) => format!("refused: {line}\n"),
        }
    }
}

/// The closed reason-id set (R13). `Display` renders the exact kebab-case
/// string that appears in a `FAIL` line and in `just ci` output — the only
/// thing R17's "every printed reason id is one of the ten" test checks
/// membership against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasonId {
    MalformedBlock,
    MalformedRecord,
    BadId,
    ClauseNotInStatement,
    PathUnresolved,
    AnchorNotFound,
    StatusFields,
    SkillPreload,
    NoLiveCover,
    WireOnTrunk,
}

impl ReasonId {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ReasonId::MalformedBlock => "malformed-block",
            ReasonId::MalformedRecord => "malformed-record",
            ReasonId::BadId => "bad-id",
            ReasonId::ClauseNotInStatement => "clause-not-in-statement",
            ReasonId::PathUnresolved => "path-unresolved",
            ReasonId::AnchorNotFound => "anchor-not-found",
            ReasonId::StatusFields => "status-fields",
            ReasonId::SkillPreload => "skill-preload",
            ReasonId::NoLiveCover => "no-live-cover",
            ReasonId::WireOnTrunk => "wire-on-trunk",
        }
    }

    /// Every member, for R13's own "printed reason ids are a subset of the
    /// closed ten" test — kept here, next to the enum, so a new variant
    /// cannot be added without this list catching the omission if a test
    /// iterates it.
    pub const ALL: [ReasonId; 10] = [
        ReasonId::MalformedBlock,
        ReasonId::MalformedRecord,
        ReasonId::BadId,
        ReasonId::ClauseNotInStatement,
        ReasonId::PathUnresolved,
        ReasonId::AnchorNotFound,
        ReasonId::StatusFields,
        ReasonId::SkillPreload,
        ReasonId::NoLiveCover,
        ReasonId::WireOnTrunk,
    ];
}

/// One `FAIL` line (R13): `FAIL <canon-path> <id-or-dash> [<clause>]
/// <reason-id>: <detail>`. The `<id-or-dash>` slot carries an
/// implementation id when the defect belongs to one entry, or a clause id
/// when the defect is the clause's own (a duplicate clause id, an
/// uncovered clause) — RECORD-FORMAT.md's clauses and implementations
/// share one namespace-shaped column because a finding is always "about"
/// exactly one thing, and that thing is either a clause or an entry.
#[derive(Debug, Clone)]
struct Finding {
    file: String,
    id: String,
    clause: Option<String>,
    reason: ReasonId,
    detail: String,
}

impl Finding {
    fn render(&self) -> String {
        match &self.clause {
            Some(c) => format!(
                "FAIL {} {} {} {}: {}",
                self.file,
                self.id,
                c,
                self.reason.as_str(),
                self.detail
            ),
            None => format!(
                "FAIL {} {} {}: {}",
                self.file,
                self.id,
                self.reason.as_str(),
                self.detail
            ),
        }
    }
}

/// Runs the whole check (R1–R18) and returns exactly one [`Outcome`].
/// `canon_root`/`repo_root` are used as given, never re-derived from the
/// working directory (R1). Never panics on a malformed record — every
/// malformation becomes a [`Finding`]; only apparatus failure (an
/// unreadable file, a missing directory, `git` failing) becomes a
/// [`Outcome::Refused`].
#[must_use]
pub fn run(canon_root: &Path, repo_root: &Path, min_records: usize) -> Outcome {
    let Scanned {
        mut scan,
        files,
        repo_root_canon,
    } = match scan_tree(canon_root, repo_root) {
        Ok(scanned) => scanned,
        Err(refusal) => return Outcome::Refused(refusal),
    };
    // R18: only pay for a `git` invocation when a wire-status entry
    // actually exists to be judged — the common case has none.
    if !scan.wire_entries.is_empty() {
        match current_branch(&repo_root_canon) {
            Ok(branch) if branch == "main" => {
                for w in &scan.wire_entries {
                    scan.findings.push(Finding {
                        file: w.file.clone(),
                        id: w.id.clone(),
                        clause: None,
                        reason: ReasonId::WireOnTrunk,
                        detail: "status is wire on branch main".to_string(),
                    });
                }
            }
            Ok(_) => {}
            Err(e) => return Outcome::Refused(e),
        }
    }

    if !scan.findings.is_empty() {
        let mut lines: Vec<String> = scan.findings.iter().map(Finding::render).collect();
        lines.sort();
        return Outcome::Findings(lines);
    }

    if scan.record_files < min_records {
        return Outcome::Refused(format!(
            "{} record(s) found, --min-records {min_records}",
            scan.record_files
        ));
    }

    Outcome::Ok(format!(
        "ok: {} record(s) over {} canon file(s); {} clause(s), {} implementation(s), {} edge(s)",
        scan.record_files, files, scan.clauses, scan.implementations, scan.edges
    ))
}

/// One implementation entry that survived R5 and R6, as the R11 live
/// positive control needs to see it: a fact about a PARSED record, never a
/// substring of a file (Warden Q4 — `RECORD-FORMAT.md` carries
/// `kind = "skill"` in prose and is not a record).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplementationEntry {
    /// The canon file, relative to the canon root.
    pub canon_file: String,
    pub id: String,
    pub kind: String,
    pub status: String,
}

/// Runs the same discovery, opt-in scope, R4 block check and R5/R6
/// validation [`run`] does, and returns the implementation entries of the
/// in-scope records that survived them. `Err` is a refusal (R2, R15, R11),
/// worded as [`run`] would print it after `refused: `.
///
/// # Errors
/// The refusal text when the scan could not evaluate its predicate.
pub fn implementation_entries(
    canon_root: &Path,
    repo_root: &Path,
) -> Result<Vec<ImplementationEntry>, String> {
    scan_tree(canon_root, repo_root).map(|scanned| scanned.scan.entries)
}

/// The scan of every canon file: shared by [`run`] and
/// [`implementation_entries`], so the entries the control reads are the ones
/// the gate judged.
struct Scanned {
    scan: Scan,
    files: usize,
    repo_root_canon: PathBuf,
}

fn scan_tree(canon_root: &Path, repo_root: &Path) -> Result<Scanned, String> {
    if !repo_root.is_dir() {
        return Err(format!(
            "--repo-root is not a directory: {}",
            repo_root.display()
        ));
    }
    let repo_root_canon = repo_root
        .canonicalize()
        .map_err(|e| format!("cannot resolve --repo-root {}: {e}", repo_root.display()))?;

    let paths = discover_canon_files(canon_root)?;
    if paths.is_empty() {
        return Err(format!("no canon files under {}", canon_root.display()));
    }
    // Warden M1: computed once here (discovery above already proved
    // `canon_root` exists and is readable) and threaded down to every path
    // resolution, so a record can never anchor to a file inside its own
    // canon root.
    let canon_root_canon = canon_root
        .canonicalize()
        .map_err(|e| format!("cannot resolve --canon-root {}: {e}", canon_root.display()))?;

    let mut scan = Scan::default();
    for path in &paths {
        scan.absorb(scan_file(
            path,
            canon_root,
            &canon_root_canon,
            &repo_root_canon,
        )?);
    }
    Ok(Scanned {
        scan,
        files: paths.len(),
        repo_root_canon,
    })
}

// ───────────────────────────── Aggregate state ──────────────────────────────

#[derive(Default)]
struct Scan {
    findings: Vec<Finding>,
    record_files: usize,
    clauses: usize,
    implementations: usize,
    edges: usize,
    wire_entries: Vec<WireEntry>,
    entries: Vec<ImplementationEntry>,
}

struct WireEntry {
    file: String,
    id: String,
}

struct FileScan {
    findings: Vec<Finding>,
    is_record: bool,
    clauses: usize,
    implementations: usize,
    edges: usize,
    wire_entries: Vec<WireEntry>,
    entries: Vec<ImplementationEntry>,
}

impl Scan {
    fn absorb(&mut self, f: FileScan) {
        self.findings.extend(f.findings);
        if f.is_record {
            self.record_files += 1;
        }
        self.clauses += f.clauses;
        self.implementations += f.implementations;
        self.edges += f.edges;
        self.wire_entries.extend(f.wire_entries);
        self.entries.extend(f.entries);
    }
}

// ──────────────────────────── R2: discovery ────────────────────────────────

/// Every `*.md` under `canon_root`, recursively, skipping any directory
/// whose name starts with `.` — `canon-decisions-core`'s own dot-directory
/// rule, reused rather than re-derived (module doc).
fn discover_canon_files(canon_root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    walk_md_files(canon_root, &mut out)?;
    out.sort();
    Ok(out)
}

fn is_dot_entry(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

fn walk_md_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("cannot read directory {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read directory {}: {e}", dir.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
        // M2: `DirEntry::file_type()` uses `lstat` semantics — a symlink
        // reports `is_symlink()` true and BOTH `is_dir()`/`is_file()` false,
        // so without this check a symlinked canon file or directory was
        // silently dropped from the population rather than counted, walked,
        // or flagged. Refuse rather than guess whether to follow it.
        if file_type.is_symlink() {
            return Err(format!(
                "symlink not allowed under canon root: {}",
                path.display()
            ));
        }
        if file_type.is_dir() {
            if is_dot_entry(&path) {
                continue;
            }
            walk_md_files(&path, out)?;
        } else if file_type.is_file() && path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
    Ok(())
}

/// Strips `root` off the front of `path` for display — generic over which
/// root, so it also relativizes an `Agent.path` (built from
/// `repo_root_canon.join(...)`, hence absolute) against `repo_root_canon`
/// in `validate_skill_preload` (R11 rev 3's `skill-preload` details name a
/// repo-relative path, e.g. `plugin-public/agents/Puck.md`, per
/// `docs/specs/canon-check-records.md` R11's acceptance criteria).
fn relative_display(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

// ────────────────────────── R3/R4: fenced blocks ───────────────────────────

struct Block {
    info: String,
    body: String,
}

/// The result of scanning `text` for fenced code blocks: every CLOSED
/// block, plus (Warden M3) the info string of a fence that opened and
/// never closed before EOF, if any — a file whose last fence is unclosed
/// silently opted itself out of R3/R4 before this was tracked, because
/// nothing downstream ever saw evidence the fence existed at all.
struct BlockScan {
    blocks: Vec<Block>,
    unclosed_info: Option<String>,
}

/// A minimal fenced-code-block scanner — opening fences start with
/// `` ``` `` at any leading whitespace; closing fences are matched with
/// `line.trim()` (Warden M3: `trim_start()` alone left a closing fence
/// with TRAILING whitespace unrecognized, silently swallowing the rest of
/// the file into the block's body). Deliberately not a CommonMark parser:
/// this repo's canon files use plain, unindented triple-backtick fences
/// throughout (`check-payload-links`'s module doc sets the same "not a
/// full parser" precedent for this corpus's markdown).
fn find_fenced_blocks(text: &str) -> BlockScan {
    let mut blocks = Vec::new();
    let mut in_block = false;
    let mut info = String::new();
    let mut body: Vec<&str> = Vec::new();
    for line in text.lines() {
        if !in_block {
            let trimmed_start = line.trim_start();
            if let Some(rest) = trimmed_start.strip_prefix("```") {
                in_block = true;
                info = rest.trim().to_string();
                body.clear();
            }
        } else if line.trim() == "```" {
            blocks.push(Block {
                info: info.clone(),
                body: body.join("\n"),
            });
            in_block = false;
        } else {
            body.push(line);
        }
    }
    BlockScan {
        blocks,
        unclosed_info: if in_block { Some(info) } else { None },
    }
}

// ───────────────────────────── Per-file scan ───────────────────────────────

fn scan_file(
    path: &Path,
    canon_root: &Path,
    canon_root_canon: &Path,
    repo_root_canon: &Path,
) -> Result<FileScan, String> {
    let rel = relative_display(path, canon_root);
    let mut out = FileScan {
        findings: Vec::new(),
        is_record: false,
        clauses: 0,
        implementations: 0,
        edges: 0,
        wire_entries: Vec::new(),
        entries: Vec::new(),
    };

    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;

    let scan = find_fenced_blocks(&text);
    // Warden M3: a `toml`-prefixed fence that never closes before EOF is
    // reported directly rather than silently vanishing from the population
    // — it cannot be validated as a well-formed block either way, so there
    // is nothing to gain by waiting to see if OTHER, closed blocks exist.
    if let Some(info) = &scan.unclosed_info
        && info.starts_with("toml")
    {
        out.findings.push(Finding {
            file: rel.clone(),
            id: "-".to_string(),
            clause: None,
            reason: ReasonId::MalformedBlock,
            detail: "unclosed fence".to_string(),
        });
        return Ok(out);
    }
    let toml_blocks: Vec<&Block> = scan
        .blocks
        .iter()
        .filter(|b| b.info.starts_with("toml"))
        .collect();

    // R3: not in scope at all — counts only toward the population.
    if toml_blocks.is_empty() {
        return Ok(out);
    }

    // R4: exactly one `toml implementation` block.
    if toml_blocks.len() != 1 {
        out.findings.push(Finding {
            file: rel.clone(),
            id: "-".to_string(),
            clause: None,
            reason: ReasonId::MalformedBlock,
            detail: format!("{} toml block(s)", toml_blocks.len()),
        });
        return Ok(out);
    }
    // `toml_blocks.len() == 1` was just checked above; `.first()` instead of
    // indexing avoids a panicking access, and the `None` arm (never actually
    // reached) returns the file as out-of-scope rather than asserting.
    let Some(block) = toml_blocks.first() else {
        return Ok(out);
    };
    if block.info != "toml implementation" {
        out.findings.push(Finding {
            file: rel.clone(),
            id: "-".to_string(),
            clause: None,
            reason: ReasonId::MalformedBlock,
            detail: "info string is not exactly `toml implementation`".to_string(),
        });
        return Ok(out);
    }

    // R5 stage one: syntax only.
    let table = match block.body.parse::<toml::Table>() {
        Ok(t) => t,
        Err(e) => {
            out.findings.push(Finding {
                file: rel.clone(),
                id: "-".to_string(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: e.message().to_string(),
            });
            return Ok(out);
        }
    };

    validate_record(
        &table,
        path,
        &rel,
        canon_root_canon,
        repo_root_canon,
        &mut out,
    )?;
    out.is_record = true;
    Ok(out)
}

// ─────────────────────── R5/R6: structural validation ──────────────────────

const TOP_LEVEL_KEYS: &[&str] = &["schema", "clause", "implementation"];
const CLAUSE_KEYS: &[&str] = &["id", "text"];
const IMPLEMENTATION_KEYS: &[&str] = &[
    "id",
    "kind",
    "class",
    "status",
    "path",
    "note",
    "tracked-by",
    "cadence",
    "actors",
    "step",
    "covers",
    "reaches",
];
const STEP_KEYS: &[&str] = &["path", "anchor"];
const COVERS_KEYS: &[&str] = &["clause", "anchor"];
const REACHES_KEYS: &[&str] = &["clause", "anchor", "scope"];

const KINDS: &[&str] = &["prose", "hook", "gate", "cli", "skill", "agent"];
const CLASSES: &[&str] = &["mechanism", "carrier"];
const STATUSES: &[&str] = &["live", "wire", "parked"];

/// First key in `table` not present in `allowed` — `toml::Table` iterates
/// in sorted key order, so "first" is deterministic across runs.
fn first_unknown_key(table: &toml::Table, allowed: &[&str]) -> Option<String> {
    table
        .keys()
        .find(|k| !allowed.contains(&k.as_str()))
        .cloned()
}

struct ValidClause {
    id: String,
    text: String,
}

struct ValidEdge {
    clause: String,
    anchor: Option<String>,
}

struct ValidImplementation {
    id: String,
    kind: String,
    status: String,
    path: Option<String>,
    tracked_by: Option<String>,
    cadence: Option<String>,
    actors: Option<String>,
    step: Option<(String, String)>, // (path, anchor)
    covers: Vec<ValidEdge>,
    reaches: Vec<ValidEdge>,
}

#[expect(
    clippy::too_many_lines,
    reason = "one linear structural-validation pass over the whole record; splitting it would scatter the R5/R6 closed-key-set logic across files with no reuse to justify the indirection"
)]
fn validate_record(
    table: &toml::Table,
    canon_file: &Path,
    rel: &str,
    canon_root_canon: &Path,
    repo_root_canon: &Path,
    out: &mut FileScan,
) -> Result<(), String> {
    if let Some(key) = first_unknown_key(table, TOP_LEVEL_KEYS) {
        out.findings
            .push(malformed_record(rel, format!("unknown key {key}")));
        return Ok(());
    }

    match table.get("schema") {
        None => out
            .findings
            .push(malformed_record(rel, "missing key schema".to_string())),
        Some(Value::Integer(1)) => {}
        Some(v) => out
            .findings
            .push(malformed_record(rel, format!("schema {v}"))),
    }

    // ─── Clauses ───
    let mut valid_clauses: Vec<ValidClause> = Vec::new();
    let mut seen_clause_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(v) = table.get("clause") {
        match v.as_array() {
            None => out
                .findings
                .push(malformed_record(rel, "clause".to_string())),
            Some(arr) => {
                for item in arr {
                    let Some(ct) = item.as_table() else {
                        out.findings
                            .push(malformed_record(rel, "clause".to_string()));
                        continue;
                    };
                    if let Some(key) = first_unknown_key(ct, CLAUSE_KEYS) {
                        out.findings
                            .push(malformed_record(rel, format!("unknown key {key}")));
                        continue;
                    }
                    let id = match ct.get("id").and_then(Value::as_str) {
                        Some(s) if !s.is_empty() => s.to_string(),
                        Some(_) | None => {
                            out.findings
                                .push(malformed_record(rel, "missing key id".to_string()));
                            continue;
                        }
                    };
                    let text = match ct.get("text").and_then(Value::as_str) {
                        Some(s) if !s.is_empty() => s.to_string(),
                        Some(_) | None => {
                            out.findings.push(Finding {
                                file: rel.to_string(),
                                id: id.clone(),
                                clause: None,
                                reason: ReasonId::MalformedRecord,
                                detail: "missing key text".to_string(),
                            });
                            continue;
                        }
                    };
                    if !is_clause_id_shape(&id) {
                        out.findings.push(bad_id(rel, &id, "malformed id"));
                        continue;
                    }
                    if !seen_clause_ids.insert(id.clone()) {
                        out.findings.push(bad_id(rel, &id, "duplicate"));
                        continue;
                    }
                    valid_clauses.push(ValidClause { id, text });
                }
            }
        }
    }
    out.clauses += valid_clauses.len();

    // ─── Implementations ───
    let mut valid_impls: Vec<ValidImplementation> = Vec::new();
    let mut seen_impl_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(v) = table.get("implementation") {
        let Some(arr) = v.as_array() else {
            out.findings
                .push(malformed_record(rel, "implementation".to_string()));
            return Ok(());
        };
        for item in arr {
            let Some(it) = item.as_table() else {
                out.findings
                    .push(malformed_record(rel, "implementation".to_string()));
                continue;
            };
            let Some(parsed) = validate_implementation(it, rel, out) else {
                continue;
            };
            if !is_impl_id_shape(&parsed.id) {
                out.findings.push(bad_id(rel, &parsed.id, "malformed id"));
                continue;
            }
            if !seen_impl_ids.insert(parsed.id.clone()) {
                out.findings.push(bad_id(rel, &parsed.id, "duplicate"));
                continue;
            }
            valid_impls.push(parsed);
        }
    }

    // Warden H1: `schema = 1` alone parses, contributes to `--min-records`,
    // and prints an `ok:` line that claims coverage over nothing — "ok
    // having checked less than it claims" (P-CheckCoversTheClaim). A record
    // with no clause, or no implementation, at all is malformed, not empty.
    if valid_clauses.is_empty() {
        out.findings
            .push(malformed_record(rel, "no clauses".to_string()));
    }
    if valid_impls.is_empty() {
        out.findings
            .push(malformed_record(rel, "no implementations".to_string()));
    }

    // ─── R6: edges naming a clause that does not exist ───
    let clause_ids: BTreeSet<&str> = valid_clauses.iter().map(|c| c.id.as_str()).collect();
    for imp in &valid_impls {
        for edge in imp.covers.iter().chain(imp.reaches.iter()) {
            if !clause_ids.contains(edge.clause.as_str()) {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: imp.id.clone(),
                    clause: None,
                    reason: ReasonId::BadId,
                    detail: edge.clause.clone(),
                });
            }
        }
    }

    out.implementations += valid_impls.len();
    out.entries
        .extend(valid_impls.iter().map(|i| ImplementationEntry {
            canon_file: rel.to_string(),
            id: i.id.clone(),
            kind: i.kind.clone(),
            status: i.status.clone(),
        }));
    out.edges += valid_impls
        .iter()
        .map(|i| i.covers.len() + i.reaches.len())
        .sum::<usize>();

    // ─── R10: status-fields ───
    for imp in &valid_impls {
        match imp.status.as_str() {
            "live" | "wire" => {
                if imp.path.is_none() {
                    out.findings.push(status_fields(
                        rel,
                        &imp.id,
                        format!("{} needs path", imp.status),
                    ));
                }
            }
            "parked" => {
                let tb_ok = imp.tracked_by.as_deref().is_some_and(is_tracked_by_shape);
                if !tb_ok {
                    out.findings.push(status_fields(
                        rel,
                        &imp.id,
                        "parked needs tracked-by".to_string(),
                    ));
                }
                let cadence_ok = imp.cadence.as_deref().is_some_and(|c| !c.is_empty());
                if !cadence_ok {
                    out.findings.push(status_fields(
                        rel,
                        &imp.id,
                        "parked needs cadence".to_string(),
                    ));
                }
            }
            _ => {}
        }
    }

    // ─── R7: clause text is a substring of this file's own statement ───
    if !valid_clauses.is_empty() {
        match canon_decisions_core::read_statement(canon_file) {
            Ok(statement) => {
                let normalized_statement = normalize_ascii_ws(statement.as_bytes());
                for clause in &valid_clauses {
                    let normalized_text = normalize_ascii_ws(clause.text.as_bytes());
                    if !bytes_contains(&normalized_statement, &normalized_text) {
                        out.findings.push(Finding {
                            file: rel.to_string(),
                            id: clause.id.clone(),
                            clause: None,
                            reason: ReasonId::ClauseNotInStatement,
                            detail: "not found in the item's statement".to_string(),
                        });
                    }
                }
            }
            Err(e) => {
                // M4: an outright I/O failure reading THIS SAME FILE (which
                // `scan_file` just read successfully moments ago to find
                // the fenced block) is an apparatus-level surprise, not a
                // record defect — refuse rather than reporting it as if
                // every clause had drifted from a statement nobody could
                // actually read. A parse-shaped `FileError` (no
                // frontmatter fence, malformed block scalar, ...) stays a
                // finding: the record's own clause can't be checked, but
                // that is the record's problem to fix.
                if let canon_decisions_core::FileError::Io { source, .. } = &e
                    && !is_benign_absence(source)
                {
                    return Err(format!(
                        "cannot read statement from {}: {e}",
                        canon_file.display()
                    ));
                }
                for clause in &valid_clauses {
                    out.findings.push(Finding {
                        file: rel.to_string(),
                        id: clause.id.clone(),
                        clause: None,
                        reason: ReasonId::ClauseNotInStatement,
                        detail: format!("statement unreadable: {e}"),
                    });
                }
            }
        }
    }

    // ─── R8: path resolution, entry.path and step.path ───
    let mut resolved_target: std::collections::HashMap<String, PathBuf> =
        std::collections::HashMap::new();
    for imp in &valid_impls {
        if let Some(p) = &imp.path {
            match resolve_repo_path(p, repo_root_canon, canon_root_canon) {
                Ok(resolved) => {
                    resolved_target.insert(format!("path::{}", imp.id), resolved);
                }
                Err(PathError::Unresolved) => {
                    out.findings.push(Finding {
                        file: rel.to_string(),
                        id: imp.id.clone(),
                        clause: None,
                        reason: ReasonId::PathUnresolved,
                        detail: p.clone(),
                    });
                }
                Err(PathError::Refused(msg)) => return Err(msg),
            }
        }
        if let Some((step_path, _)) = &imp.step {
            match resolve_repo_path(step_path, repo_root_canon, canon_root_canon) {
                Ok(resolved) => {
                    resolved_target.insert(format!("step::{}", imp.id), resolved);
                }
                Err(PathError::Unresolved) => {
                    out.findings.push(Finding {
                        file: rel.to_string(),
                        id: imp.id.clone(),
                        clause: None,
                        reason: ReasonId::PathUnresolved,
                        detail: step_path.clone(),
                    });
                }
                Err(PathError::Refused(msg)) => return Err(msg),
            }
        }
    }

    // ─── R9: anchors, whitespace-normalized byte search ───
    for imp in &valid_impls {
        let Some(target) = resolved_target.get(&format!("path::{}", imp.id)) else {
            continue; // entry has no path, or its path failed R8 — skip, no cascade
        };
        let bytes = match fs::read(target) {
            Ok(b) => b,
            Err(e) if is_benign_absence(&e) => {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: imp.id.clone(),
                    clause: None,
                    reason: ReasonId::PathUnresolved,
                    detail: imp.path.clone().unwrap_or_default(),
                });
                continue;
            }
            Err(e) => return Err(format!("cannot read {}: {e}", target.display())),
        };
        let normalized_target = normalize_ascii_ws(&bytes);
        let display_path = imp.path.clone().unwrap_or_default();
        for edge in imp.covers.iter().chain(imp.reaches.iter()) {
            let Some(anchor) = &edge.anchor else { continue };
            let normalized_anchor = normalize_ascii_ws(anchor.as_bytes());
            if !bytes_contains(&normalized_target, &normalized_anchor) {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: imp.id.clone(),
                    clause: Some(edge.clause.clone()),
                    reason: ReasonId::AnchorNotFound,
                    detail: display_path.clone(),
                });
            }
        }
    }

    // ─── R12: a clause with no `live` covers edge ───
    for clause in &valid_clauses {
        let covered = valid_impls
            .iter()
            .any(|imp| imp.status == "live" && imp.covers.iter().any(|e| e.clause == clause.id));
        if !covered {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: clause.id.clone(),
                clause: None,
                reason: ReasonId::NoLiveCover,
                detail: "no live entry covers this clause".to_string(),
            });
        }
    }

    // ─── R11: skill actor derivation and preload ───
    let skill_impls: Vec<&ValidImplementation> =
        valid_impls.iter().filter(|i| i.kind == "skill").collect();
    if !skill_impls.is_empty() {
        let agents = load_agent_population(repo_root_canon)?;
        for imp in skill_impls {
            validate_skill_preload(imp, &agents, repo_root_canon, canon_root_canon, rel, out)?;
        }
    }

    // ─── R18 candidates: wire-status entries, judged after every file scans ───
    for imp in &valid_impls {
        if imp.status == "wire" {
            out.wire_entries.push(WireEntry {
                file: rel.to_string(),
                id: imp.id.clone(),
            });
        }
    }

    Ok(())
}

fn malformed_record(rel: &str, detail: String) -> Finding {
    Finding {
        file: rel.to_string(),
        id: "-".to_string(),
        clause: None,
        reason: ReasonId::MalformedRecord,
        detail,
    }
}

fn bad_id(rel: &str, id: &str, detail: &str) -> Finding {
    Finding {
        file: rel.to_string(),
        id: id.to_string(),
        clause: None,
        reason: ReasonId::BadId,
        detail: detail.to_string(),
    }
}

fn status_fields(rel: &str, id: &str, detail: String) -> Finding {
    Finding {
        file: rel.to_string(),
        id: id.to_string(),
        clause: None,
        reason: ReasonId::StatusFields,
        detail,
    }
}

fn is_clause_id_shape(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('c') else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

fn is_impl_id_shape(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_tracked_by_shape(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('#') else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

/// Parses one `[[implementation]]` table: reads `id` first (so every
/// finding raised below can name it), validates the closed key set, then
/// every recognized field. Returns `None` when the entry has no usable
/// `id` at all — nothing downstream can attribute a finding to it, so the
/// entry contributes only the one `missing key id` finding already
/// pushed and is otherwise dropped, never silently counted as valid.
fn validate_implementation(
    it: &toml::Table,
    rel: &str,
    out: &mut FileScan,
) -> Option<ValidImplementation> {
    // `id` is read FIRST, before the closed-key-set check below, so that an
    // entry with an unknown key alongside a perfectly good `id` still gets
    // that id attached to its finding (R5: `FAIL <file> <impl-id>
    // malformed-record: unknown key covered`) rather than reporting `-`.
    let id = match it.get("id").and_then(Value::as_str) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => {
            out.findings
                .push(malformed_record(rel, "missing key id".to_string()));
            return None;
        }
    };

    if let Some(key) = first_unknown_key(it, IMPLEMENTATION_KEYS) {
        out.findings.push(Finding {
            file: rel.to_string(),
            id: id.clone(),
            clause: None,
            reason: ReasonId::MalformedRecord,
            detail: format!("unknown key {key}"),
        });
        return None;
    }

    let kind = match it.get("kind").and_then(Value::as_str) {
        Some(s) if KINDS.contains(&s) => s.to_string(),
        _ => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "kind".to_string(),
            });
            return None;
        }
    };

    let class = match it.get("class").and_then(Value::as_str) {
        Some(s) if CLASSES.contains(&s) => s.to_string(),
        _ => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "class".to_string(),
            });
            return None;
        }
    };
    let _ = class; // read for validation; not carried further today (no downstream rule keys on it)

    let status = match it.get("status").and_then(Value::as_str) {
        Some(s) if STATUSES.contains(&s) => s.to_string(),
        _ => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "status".to_string(),
            });
            return None;
        }
    };

    let path = match it.get("path") {
        None => None,
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "path".to_string(),
            });
            return None;
        }
    };

    let tracked_by = match it.get("tracked-by") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "tracked-by".to_string(),
            });
            return None;
        }
    };

    let cadence = match it.get("cadence") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "cadence".to_string(),
            });
            return None;
        }
    };

    let actors = match it.get("actors") {
        None => {
            if kind == "skill" {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.clone(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: "missing key actors".to_string(),
                });
                return None;
            }
            None
        }
        Some(Value::String(s)) if is_actors_shape(s) => {
            // R11: the record cannot be evaluated until Claude Code's alias
            // map is applied (Warden N2), so the first record that reaches
            // the `Task` -> `Agent` residual fires here, in `just ci`.
            if let Some(name) = aliased_tool_actor(s) {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.clone(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: format!("actors tool:{name} is an aliased tool name"),
                });
                return None;
            }
            // R11: the `memory:` grant of `Read`/`Write`/`Edit` sits behind a
            // user setting the tree cannot see, so a set over one of the three
            // would differ per machine. Refused rather than modelled.
            if let Some(name) = auto_granted_tool_actor(s) {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.clone(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: format!("actors tool:{name} is an auto-granted tool name"),
                });
                return None;
            }
            Some(s.clone())
        }
        Some(_) => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "actors".to_string(),
            });
            return None;
        }
    };

    let step = match it.get("step") {
        None => None,
        Some(Value::Table(st)) => {
            if let Some(key) = first_unknown_key(st, STEP_KEYS) {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.clone(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: format!("unknown key step.{key}"),
                });
                return None;
            }
            let sp = st.get("path").and_then(Value::as_str);
            let sa = st.get("anchor").and_then(Value::as_str);
            match (sp, sa) {
                (Some(p), Some(a)) if !p.is_empty() && !a.is_empty() => {
                    Some((p.to_string(), a.to_string()))
                }
                _ => {
                    out.findings.push(Finding {
                        file: rel.to_string(),
                        id: id.clone(),
                        clause: None,
                        reason: ReasonId::MalformedRecord,
                        detail: "step needs path and anchor".to_string(),
                    });
                    return None;
                }
            }
        }
        Some(_) => {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.clone(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: "step".to_string(),
            });
            return None;
        }
    };

    // R5 rev 4: a skill entry whose `path` names no skill is malformed under
    // EVERY status, so R11 never runs for it — under `skill-preload` a
    // `parked` declaration would pass with nothing computed (Warden P1).
    if kind == "skill"
        && let Some(p) = &path
        && skill_name_from_path(p).is_none()
    {
        out.findings.push(Finding {
            file: rel.to_string(),
            id: id.clone(),
            clause: None,
            reason: ReasonId::MalformedRecord,
            detail: format!("path {p} names no skill"),
        });
        return None;
    }

    let has_path = path.is_some();
    let covers = parse_edges(it, "covers", &id, rel, has_path, out)?;
    let reaches = parse_edges(it, "reaches", &id, rel, has_path, out)?;

    if covers.is_empty() && reaches.is_empty() {
        out.findings.push(Finding {
            file: rel.to_string(),
            id: id.clone(),
            clause: None,
            reason: ReasonId::MalformedRecord,
            detail: "no edges".to_string(),
        });
        return None;
    }

    Some(ValidImplementation {
        id,
        kind,
        status,
        path,
        tracked_by,
        cadence,
        actors,
        step,
        covers,
        reaches,
    })
}

fn is_actors_shape(s: &str) -> bool {
    s == "all" || s == "can-dispatch" || s.strip_prefix("tool:").is_some_and(|n| !n.is_empty())
}

/// The tool names Claude Code's alias map is known to fold together
/// (`Task` -> `Agent`, Warden N2, Claude Code 2.1.284, unverified). An
/// actor spec naming either is refused; the rest of the map is parked (spec
/// §6).
const ALIASED_TOOL_NAMES: [&str; 2] = ["Agent", "Task"];

fn aliased_tool_actor(actors: &str) -> Option<&str> {
    actors
        .strip_prefix("tool:")
        .filter(|name| ALIASED_TOOL_NAMES.contains(name))
}

/// The tool names Claude Code appends to a definition's granted tools when it
/// carries a `memory:` line and an explicit `tools:` line (Claude Code
/// 2.1.284, behind a setting; Warden F2, not measured by a run). The
/// grant depends on a user setting (`autoMemoryEnabled`), so an actor spec
/// naming one is refused instead of evaluated (R11).
const AUTO_GRANTED_TOOL_NAMES: [&str; 3] = ["Read", "Write", "Edit"];

fn auto_granted_tool_actor(actors: &str) -> Option<&str> {
    actors
        .strip_prefix("tool:")
        .filter(|name| AUTO_GRANTED_TOOL_NAMES.contains(name))
}

/// Parses `implementation.<key>` (`covers` or `reaches`) into edges.
/// `anchor` is required exactly when the owning entry has a `path`
/// (RECORD-FORMAT.md's Schema comment); `reaches` additionally requires
/// `scope` unconditionally, but `scope` itself is read only to validate
/// its presence — nothing downstream keys on its content.
fn parse_edges(
    it: &toml::Table,
    key: &str,
    id: &str,
    rel: &str,
    entry_has_path: bool,
    out: &mut FileScan,
) -> Option<Vec<ValidEdge>> {
    let allowed = if key == "covers" {
        COVERS_KEYS
    } else {
        REACHES_KEYS
    };
    let Some(v) = it.get(key) else {
        return Some(Vec::new());
    };
    let Some(arr) = v.as_array() else {
        out.findings.push(Finding {
            file: rel.to_string(),
            id: id.to_string(),
            clause: None,
            reason: ReasonId::MalformedRecord,
            detail: key.to_string(),
        });
        return None;
    };
    let mut edges = Vec::new();
    for item in arr {
        let Some(et) = item.as_table() else {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.to_string(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: key.to_string(),
            });
            return None;
        };
        if let Some(unknown) = first_unknown_key(et, allowed) {
            out.findings.push(Finding {
                file: rel.to_string(),
                id: id.to_string(),
                clause: None,
                reason: ReasonId::MalformedRecord,
                detail: format!("unknown key {unknown}"),
            });
            return None;
        }
        let clause = match et.get("clause").and_then(Value::as_str) {
            Some(c) if !c.is_empty() => c.to_string(),
            _ => {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.to_string(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: "missing key clause".to_string(),
                });
                return None;
            }
        };
        let anchor = match et.get("anchor") {
            None if entry_has_path => {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.to_string(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: "missing key anchor".to_string(),
                });
                return None;
            }
            None => None,
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            Some(_) => {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: id.to_string(),
                    clause: None,
                    reason: ReasonId::MalformedRecord,
                    detail: "anchor".to_string(),
                });
                return None;
            }
        };
        if key == "reaches" {
            match et.get("scope").and_then(Value::as_str) {
                Some(s) if !s.is_empty() => {}
                _ => {
                    out.findings.push(Finding {
                        file: rel.to_string(),
                        id: id.to_string(),
                        clause: None,
                        reason: ReasonId::MalformedRecord,
                        detail: "missing key scope".to_string(),
                    });
                    return None;
                }
            }
        }
        edges.push(ValidEdge { clause, anchor });
    }
    Some(edges)
}

// ────────────────────────────── R8: path rules ─────────────────────────────

/// `resolve_repo_path`'s two failure shapes (Warden M4): a path that is
/// simply not there, not a directory somewhere along the way, or resolves
/// outside the confines this check enforces is a FINDING the record itself
/// can fix (`path-unresolved`). Every other I/O failure — permission
/// denied, and anything else this check cannot itself diagnose — is an
/// apparatus failure this check must refuse on (R15) rather than silently
/// fold into a finding or, worse, a narrowed population.
enum PathError {
    Unresolved,
    Refused(String),
}

/// `true` for the two `std::io::Error` kinds R15/M4 treat as a benign,
/// reportable absence rather than an apparatus failure: the target simply
/// isn't there, or a path component along the way isn't a directory.
/// Every other kind (permission denied, and anything this check cannot
/// itself diagnose) is NOT benign and must refuse.
fn is_benign_absence(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

/// Resolves a repo-relative path per R8: relative, no `..` component,
/// canonicalizes to a regular file under the canonicalized repo root, and
/// (Warden M1) NOT under the canonicalized canon root — a record anchoring
/// to its own canon file would find every anchor trivially, since that
/// file contains each one verbatim by construction. `Err(PathError)`
/// distinguishes a resolvable-by-fixing-the-record finding from an
/// apparatus refusal (see [`PathError`], M4).
fn resolve_repo_path(
    raw: &str,
    repo_root_canon: &Path,
    canon_root_canon: &Path,
) -> Result<PathBuf, PathError> {
    let candidate = Path::new(raw);
    if candidate.is_absolute() {
        return Err(PathError::Unresolved);
    }
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(PathError::Unresolved);
    }
    let joined = repo_root_canon.join(candidate);
    let canon = match joined.canonicalize() {
        Ok(p) => p,
        Err(e) if is_benign_absence(&e) => return Err(PathError::Unresolved),
        Err(e) => {
            return Err(PathError::Refused(format!(
                "cannot resolve {}: {e}",
                joined.display()
            )));
        }
    };
    if !canon.starts_with(repo_root_canon) {
        return Err(PathError::Unresolved);
    }
    if canon.starts_with(canon_root_canon) {
        return Err(PathError::Unresolved);
    }
    match fs::metadata(&canon) {
        Ok(meta) if meta.is_file() => Ok(canon),
        Ok(_) => Err(PathError::Unresolved),
        Err(e) if is_benign_absence(&e) => Err(PathError::Unresolved),
        Err(e) => Err(PathError::Refused(format!(
            "cannot stat {}: {e}",
            canon.display()
        ))),
    }
}

// ─────────────────────────── R9: byte normalization ────────────────────────

/// Collapses every run of ASCII whitespace (space, tab, CR, LF) to a
/// single space and trims the ends — the exact rule RECORD-FORMAT.md's
/// Anchors section states, shared verbatim by R7 (clause text vs.
/// statement) and R9 (anchor vs. target file). Operates on raw bytes, not
/// a decoded `&str`: R9 requires a byte comparison "with no decoding", and
/// none of the four whitespace bytes this collapses ever appears as part
/// of a multi-byte UTF-8 sequence (those are all `>= 0x80`), so running
/// this over UTF-8 text bytes is equally safe.
fn normalize_ascii_ws(bytes: &[u8]) -> Vec<u8> {
    let parts: Vec<&[u8]> = bytes
        .split(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .filter(|p| !p.is_empty())
        .collect();
    parts.join(&b' ')
}

fn bytes_contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

// ─────────────────────────── R11: skill actors ─────────────────────────────

struct Agent {
    path: PathBuf,
    /// The full `disallowedTools:` roster (empty when the line is absent or
    /// empty) — kept as the raw list, not a single `Agent`-only bool,
    /// because R11 rev 3's `tool:<Name>` exclusion needs to test membership
    /// of an arbitrary name, not just `Agent`.
    disallowed_tools: Vec<String>,
    /// `None` when the file has no `tools:` line at all (inherits every
    /// tool); `Some(list)`, possibly empty, when the line is present.
    /// Ruled 2026-09-28 (Warden M5): collapsing these to one `Vec` left a
    /// no-`tools:`-line agent indistinguishable from one with an empty
    /// list, so it was excluded from every `tool:<Name>` set — including
    /// its own, session-level one.
    tools: Option<Vec<String>>,
    skills: Vec<String>,
    /// R11 rev 3: the definition whose filename is exactly `Puck.md`,
    /// directly under either agents directory — the lead runs as the
    /// session agent, not a dispatched subagent, so its `skills:` line is
    /// never evidence of a preload (RECORD-FORMAT.md "Skills and the actor
    /// that performs the act").
    is_session_level: bool,
}

/// Every `*.md` directly under `plugin-public/agents/` and
/// `plugin-private/agents/` beneath `repo_root_canon` — not recursive
/// (R11: "directly under"). Refuses (as an apparatus error, not a
/// finding) when the combined population is empty, per R11's own
/// refusal clause.
fn load_agent_population(repo_root_canon: &Path) -> Result<Vec<Agent>, String> {
    let mut paths = Vec::new();
    for dir_name in ["plugin-public/agents", "plugin-private/agents"] {
        let dir = repo_root_canon.join(dir_name);
        // M4: `!dir.is_dir()` swallows every stat error as "absent", which
        // would silently narrow the population on e.g. a permission error
        // instead of refusing. `NotFound` (and `NotADirectory`, if
        // something odd sits at that path) are the only benign skips.
        match fs::metadata(&dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => continue,
            Err(e) if is_benign_absence(&e) => continue,
            Err(e) => return Err(format!("cannot stat {}: {e}", dir.display())),
        }
        let entries =
            fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "md") {
                paths.push(path);
            }
        }
    }
    let agents = read_definitions_in_byte_order(paths, |path| {
        let text =
            fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let rel = relative_display(path, repo_root_canon);
        let stem = path
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("cannot read {}: file name is not UTF-8", path.display()))?;
        let frontmatter = parse_frontmatter(&text, stem).map_err(|r| r.render(&rel))?;
        let is_session_level = path.file_name().and_then(|n| n.to_str()) == Some("Puck.md");
        Ok(Agent {
            path: path.to_path_buf(),
            disallowed_tools: frontmatter.disallowed_tools.unwrap_or_default(),
            // `tools` stays an `Option`: a missing line and a present one
            // are different facts for `tool:<Name>` (see the field doc).
            tools: frontmatter.tools,
            skills: frontmatter.skills.unwrap_or_default(),
            is_session_level,
        })
    })?;
    if agents.is_empty() {
        return Err("no agent definitions".to_string());
    }
    Ok(agents)
}

/// R11 order: definitions are taken in byte order of their path, and the
/// first one `read` refuses names the refusal. `read_dir` order is
/// unspecified, so a refusal chosen in that order could name a different
/// file on rerun. The order is chosen here over an in-memory list, apart
/// from any directory read, so a test can seed it without depending on the
/// filesystem (P-TestableByDesign).
fn read_definitions_in_byte_order<T>(
    mut paths: Vec<PathBuf>,
    mut read: impl FnMut(&Path) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    paths.sort_by(|a, b| {
        a.as_os_str()
            .as_encoded_bytes()
            .cmp(b.as_os_str().as_encoded_bytes())
    });
    paths.iter().map(|p| read(p)).collect()
}

/// The three roster values of one definition. `None` means the key has no
/// line in the block.
#[derive(Debug, PartialEq, Eq)]
struct Frontmatter {
    tools: Option<Vec<String>>,
    skills: Option<Vec<String>>,
    disallowed_tools: Option<Vec<String>>,
}

/// Why a frontmatter block was refused (R11's refusal forms).
#[derive(Debug, PartialEq, Eq)]
enum FrontmatterRefusal {
    /// The failing line's text begins with a roster key and a colon, or
    /// layer 2 rule 3 failed for that key.
    Roster(String),
    /// Any other failing line, by its 1-based line number in the file.
    Line(usize),
    NoClosingFence,
    /// Layer 2 rule 1: zero documents, more than one, or not a mapping.
    NoMapping,
    /// Layer 2 rule 6: no `name` key, or a `name` that is not the filename
    /// stem (carried here). The value is not echoed.
    NameNotStem(String),
}

impl FrontmatterRefusal {
    fn render(&self, agent_path: &str) -> String {
        match self {
            Self::Roster(key) => format!("unparsed {key} in {agent_path}"),
            Self::Line(n) => format!("unparsed frontmatter in {agent_path}: line {n}"),
            Self::NoClosingFence => {
                format!("unparsed frontmatter in {agent_path}: no closing fence")
            }
            Self::NoMapping => format!("unparsed frontmatter in {agent_path}: no mapping"),
            Self::NameNotStem(stem) => {
                format!("unparsed frontmatter in {agent_path}: name is not {stem}")
            }
        }
    }
}

const ROSTER_KEYS: [&str; 3] = ["tools", "skills", "disallowedTools"];

/// R11 reserved tokens: the YAML 1.2 core-schema null and boolean forms,
/// refused by TEXT at every position (layer 2 rules 2–4). Not redundant with
/// the crate's own typing: `yaml-rust2` 0.13.0 resolves `Null` and `NULL` to
/// `Yaml::String`, while the core schema (and Bun's parser, per its source) null
/// them.
const RESERVED_TOKENS: [&str; 10] = [
    "null", "Null", "NULL", "~", "true", "True", "TRUE", "false", "False", "FALSE",
];

fn is_reserved_token(s: &str) -> bool {
    RESERVED_TOKENS.contains(&s)
}

/// `[A-Za-z][A-Za-z0-9_-]*` — the key grammar and the roster element grammar.
fn is_name_token(s: &str) -> bool {
    let mut bytes = s.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A block layer 1 accepted: the bytes layer 2 parses (each block line
/// followed by LF) and the block's line keys, top-down, one per line.
#[derive(Debug, PartialEq, Eq)]
struct AcceptedBlock<'a> {
    text: String,
    keys: Vec<&'a str>,
}

/// File line of the first line of the block: the opening fence is line 1.
const FIRST_BLOCK_LINE: usize = 2;

/// R11 reader: layer 1 (the line grammar, over bytes), then — only over a
/// block layer 1 accepted — layer 2 (a `yaml-rust2` parse plus type rules).
/// The unit accepted or refused is the whole block; the roster lists the
/// derivation uses come from the parsed document, never from the lines.
///
/// `stem` is the definition's filename with its `.md` suffix removed. Rule 6
/// (the `name` must equal it) runs here, after `parse_layer`'s rules 1-5, so
/// it is reported only for a block that parsed, typed and reconciled.
fn parse_frontmatter(text: &str, stem: &str) -> Result<Frontmatter, FrontmatterRefusal> {
    let block = line_grammar(text)?;
    let parsed = parse_layer(&block.text, &block.keys, FIRST_BLOCK_LINE)?;
    if parsed.name.as_deref() != Some(stem) {
        return Err(FrontmatterRefusal::NameNotStem(stem.to_string()));
    }
    Ok(parsed.frontmatter)
}

/// What `puck plugin check-readonly-agents` reads from one agent definition:
/// the parsed document's values, never the lines'.
#[derive(Debug, PartialEq, Eq)]
pub struct AgentBlock {
    /// Line keys, top-down (layer 1 makes each block line one entry).
    pub keys: Vec<String>,
    /// The `name` value, when the mapping holds one.
    pub name: Option<String>,
    /// The parsed `tools` roster; `None` when the block has no `tools` line.
    pub tools: Option<Vec<String>>,
}

/// R11 layers 1 and 2 over an agent definition, rule 6 (the `name` equals the
/// filename stem) left out: the caller judges the name itself, so a wrong
/// name is its finding rather than a refusal. For a caller that must read a
/// definition without depending on any other check having run first (`puck
/// plugin check-readonly-agents`, #4529). Refuses by the same rules as
/// `check-records`: a line the grammar rejects, a YAML scan error (a colon
/// inside a plain value), a reserved token (`null`, `true`) anywhere, and a
/// roster that is not a list of name tokens (no `*`, no space-separated list).
///
/// # Errors
///
/// The refusal rendered as `check-records` renders it.
pub fn agent_block(text: &str, agent_path: &str) -> Result<AgentBlock, String> {
    let block = line_grammar(text).map_err(|r| r.render(agent_path))?;
    let parsed = parse_layer(&block.text, &block.keys, FIRST_BLOCK_LINE)
        .map_err(|r| r.render(agent_path))?;
    Ok(AgentBlock {
        keys: block.keys.iter().map(|k| (*k).to_string()).collect(),
        name: parsed.name,
        tools: parsed.frontmatter.tools,
    })
}

/// R11 layer 1 — the line grammar, predicates 1–8. Fences are checked over
/// the file first (the block exists only once both are found); then the
/// block's lines top-down, the first failing line naming the refusal.
///
/// Deliberately not a YAML parser: the grammar is the closed set of blocks
/// layer 2 is allowed to see (control-integrity CI2), which shrinks the
/// surface on which the crate and Claude Code's parser must agree.
fn line_grammar(text: &str) -> Result<AcceptedBlock<'_>, FrontmatterRefusal> {
    let lines: Vec<&str> = text.split('\n').collect();
    // Predicate 1: both fences are exactly `---`. A CRLF file's first line is
    // `---` followed by CR, so it fails here as `line 1`; there is no
    // tolerance for a CR on the opening fence.
    if lines.first() != Some(&"---") {
        return Err(FrontmatterRefusal::Line(1));
    }
    let after_open = lines.iter().skip(1);
    let Some(close) = after_open.clone().position(|l| *l == "---") else {
        return Err(FrontmatterRefusal::NoClosingFence);
    };
    let block: Vec<&str> = after_open.take(close).copied().collect();

    let mut keys: Vec<&str> = Vec::with_capacity(block.len());
    for (i, line) in block.iter().enumerate() {
        let n = i + FIRST_BLOCK_LINE;
        // A line whose text begins with a roster key and a colon is named by
        // the key; every other line by its number.
        let refusal = || {
            ROSTER_KEYS
                .iter()
                .find(|k| line.strip_prefix(**k).is_some_and(|r| r.starts_with(':')))
                .map_or(FrontmatterRefusal::Line(n), |k| {
                    FrontmatterRefusal::Roster((*k).to_string())
                })
        };
        // Predicate 2.
        let Some((key, value)) = split_key_value(line) else {
            return Err(refusal());
        };
        // Predicate 3 (no in-block `---`), predicate 6 (no control byte but
        // TAB, no 0x7F), predicate 4 (no duplicate key — any key).
        if line.contains("---") || line.bytes().any(is_refused_control_byte) || keys.contains(&key)
        {
            return Err(refusal());
        }
        if ROSTER_KEYS.contains(&key) {
            // Predicate 5.
            if !roster_shape(value) {
                return Err(refusal());
            }
        } else {
            // Predicate 8: a key that normalises to a roster key must be
            // spelled exactly. (A roster key itself takes the arm above.)
            if is_near_roster_key(key) {
                return Err(refusal());
            }
            // Predicate 7: a non-roster value begins with a letter — a
            // one-line plain scalar and nothing else. Permitted bytes are
            // enumerated; every YAML indicator and every core-schema numeric
            // form begins with something else (control-integrity CI2).
            if !value
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic())
            {
                return Err(refusal());
            }
        }
        keys.push(key);
    }

    let mut text = String::new();
    for line in &block {
        text.push_str(line);
        text.push('\n');
    }
    Ok(AcceptedBlock { text, keys })
}

/// R11 predicate 6: a C0 control byte other than TAB, or `0x7F`. CR and NUL
/// are the two instances whose readings by the crate and by Bun were
/// compared; the rest are refused because they were not.
fn is_refused_control_byte(b: u8) -> bool {
    (b <= 0x1F && b != b'\t') || b == 0x7F
}

/// R11 predicate 8: the key, with every `-` and `_` removed and lowercased,
/// is a roster key, yet is not spelled exactly as one. Claude Code 2.1.284
/// has key normalising of this shape that does not apply to agent
/// definitions (unverified); refused now so a version that applies it cannot make
/// the two readers disagree on a key this check accepted.
fn is_near_roster_key(key: &str) -> bool {
    // Unreachable from `line_grammar` (an exact roster key never gets here);
    // kept as documentation of the predicate.
    if ROSTER_KEYS.contains(&key) {
        return false;
    }
    let normalised: String = key
        .chars()
        .filter(|c| *c != '-' && *c != '_')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    ROSTER_KEYS
        .iter()
        .any(|k| k.to_ascii_lowercase() == normalised)
}

/// `^[A-Za-z][A-Za-z0-9_-]*: ` followed by at least one character that is
/// not ASCII whitespace; returns the key and everything after the single
/// space.
fn split_key_value(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(':')?;
    let value = rest.strip_prefix(' ')?;
    let first = value.bytes().next()?;
    (is_name_token(key) && !matches!(first, b' ' | b'\t' | b'\r')).then_some((key, value))
}

/// Predicate 5: `roster := '[' list ']' | list`; `list := element (',' ' '?
/// element)*`, matched to the end of the value with no leading or trailing
/// whitespace. A validator only: the elements the derivation uses come from
/// layer 2.
fn roster_shape(value: &str) -> bool {
    let inner = match value.strip_prefix('[') {
        Some(after) => match after.strip_suffix(']') {
            Some(inner) => inner,
            None => return false,
        },
        None => value,
    };
    inner.split(',').enumerate().all(|(i, part)| {
        let element = if i == 0 {
            part
        } else {
            part.strip_prefix(' ').unwrap_or(part)
        };
        is_name_token(element)
    })
}

/// The elements of one roster value as layer 2 rule 3 reads them: a
/// `Yaml::String` is the bare comma-list form (split on `,` with the one
/// optional following space removed); a `Yaml::Array` is the flow-sequence
/// form and every member must be a `Yaml::String`. Every element matches the
/// element grammar and is not a reserved token; zero elements is outside it.
fn roster_elements(value: &Yaml) -> Option<Vec<String>> {
    let raw: Vec<&str> = match value {
        Yaml::String(s) => s
            .split(',')
            .enumerate()
            .map(|(i, part)| {
                if i == 0 {
                    part
                } else {
                    part.strip_prefix(' ').unwrap_or(part)
                }
            })
            .collect(),
        Yaml::Array(members) => members
            .iter()
            .map(|m| match m {
                Yaml::String(s) => Some(s.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<&str>>>()?,
        _ => return None,
    };
    if raw.is_empty() {
        return None;
    }
    raw.into_iter()
        .map(|e| (is_name_token(e) && !is_reserved_token(e)).then(|| e.to_string()))
        .collect()
}

/// What layer 2's rules 1-5 accept: the roster lists, and the text of the
/// `name` value when the mapping holds one (rule 6 compares it, in
/// `parse_frontmatter`).
#[derive(Debug, PartialEq, Eq)]
struct ParsedBlock {
    frontmatter: Frontmatter,
    name: Option<String>,
}

/// R11 layer 2 — the parse layer, over a block layer 1 accepted (callable
/// directly so a test can reach the rules layer 1 makes unreachable).
/// `block_text` is the block's lines, each followed by LF; `line_keys` the
/// line keys top-down; `first_block_line` the file line of the block's first
/// line (2 in production: the opening fence is line 1). Rules run in order,
/// each over the whole mapping, and the first failure names the refusal:
///
/// 1. exactly one document, a mapping (a `ScanError` — a duplicate key
///    included — is a `line <n>`, the crate's 1-based marker mapped into the
///    file);
/// 2. every key a non-reserved `Yaml::String`;
/// 3. every roster value a string list or an array of strings in the
///    element grammar;
/// 4. every other value a non-reserved `Yaml::String`;
/// 5. the parsed keys, in order, equal the line keys — the parser saw every
///    line the grammar saw, and no more.
///
/// Rule 6 (the `name` equals the filename stem) is `parse_frontmatter`'s: it
/// needs the stem, and it must run after all of these.
///
/// A key's line is `first_block_line` plus its position, which holds because
/// layer 1 makes every block line one `key: value` entry.
fn parse_layer(
    block_text: &str,
    line_keys: &[&str],
    first_block_line: usize,
) -> Result<ParsedBlock, FrontmatterRefusal> {
    // Rule 1.
    let mut documents = YamlLoader::load_from_str(block_text)
        .map_err(|e| FrontmatterRefusal::Line(e.marker().line() + first_block_line - 1))?;
    if documents.len() != 1 {
        return Err(FrontmatterRefusal::NoMapping);
    }
    let Some(Yaml::Hash(mapping)) = documents.pop() else {
        return Err(FrontmatterRefusal::NoMapping);
    };
    let entries: Vec<(&Yaml, &Yaml)> = mapping.iter().collect();
    let line_of = |position: usize| FrontmatterRefusal::Line(first_block_line + position);

    // Rule 2.
    for (position, (key, _)) in entries.iter().enumerate() {
        match key {
            Yaml::String(k) if !is_reserved_token(k) => {}
            _ => return Err(line_of(position)),
        }
    }

    // Rule 3.
    let mut found = Frontmatter {
        tools: None,
        skills: None,
        disallowed_tools: None,
    };
    for (key, value) in &entries {
        let Yaml::String(k) = key else {
            continue;
        };
        if !ROSTER_KEYS.contains(&k.as_str()) {
            continue;
        }
        let list = roster_elements(value).ok_or_else(|| FrontmatterRefusal::Roster(k.clone()))?;
        match k.as_str() {
            "tools" => found.tools = Some(list),
            "skills" => found.skills = Some(list),
            _ => found.disallowed_tools = Some(list),
        }
    }

    // Rule 4.
    for (position, (key, value)) in entries.iter().enumerate() {
        if matches!(key, Yaml::String(k) if ROSTER_KEYS.contains(&k.as_str())) {
            continue;
        }
        match value {
            Yaml::String(v) if !is_reserved_token(v) => {}
            _ => return Err(line_of(position)),
        }
    }

    // Rule 5. A parsed key beyond the line keys is unreachable while layer 1
    // holds; it names the line after the last one the grammar saw.
    for position in 0..entries.len().max(line_keys.len()) {
        let parsed = entries.get(position).and_then(|(k, _)| match k {
            Yaml::String(s) => Some(s.as_str()),
            _ => None,
        });
        if parsed != line_keys.get(position).copied() {
            return Err(line_of(position));
        }
    }

    // Rule 4 has run, so a `name` value is already a non-reserved string.
    let name = entries.iter().find_map(|(k, v)| match (k, v) {
        (Yaml::String(k), Yaml::String(v)) if k == "name" => Some(v.clone()),
        _ => None,
    });
    Ok(ParsedBlock {
        frontmatter: found,
        name,
    })
}

fn actor_set<'a>(agents: &'a [Agent], actors: &str) -> Vec<&'a Agent> {
    if actors == "all" {
        return agents.iter().collect();
    }
    if actors == "can-dispatch" {
        return agents
            .iter()
            .filter(|a| !a.disallowed_tools.iter().any(|t| t == "Agent"))
            .collect();
    }
    if let Some(name) = actors.strip_prefix("tool:") {
        // Ruled 2026-09-28 (Warden M5): a definition with NO `tools:` line
        // inherits every tool, so it belongs in the set on that ground
        // alone — an explicit `tools:` list that omits `name` is the only
        // way OUT. `disallowedTools:` still removes it either way; the
        // omission this errs toward including is an actor that performs
        // the act and would otherwise silently sit outside the set.
        return agents
            .iter()
            .filter(|a| {
                let listed_or_no_line = match &a.tools {
                    None => true,
                    Some(list) => list.iter().any(|t| t == name),
                };
                listed_or_no_line && !a.disallowed_tools.iter().any(|t| t == name)
            })
            .collect();
    }
    Vec::new()
}

fn skill_name_from_path(path: &str) -> Option<&str> {
    Path::new(path).parent()?.file_name()?.to_str()
}

fn validate_skill_preload(
    imp: &ValidImplementation,
    agents: &[Agent],
    repo_root_canon: &Path,
    canon_root_canon: &Path,
    rel: &str,
    out: &mut FileScan,
) -> Result<(), String> {
    // No `path` is not a refusal: `parked` legitimately omits it (R10), and
    // for `live`/`wire` R10 has already printed `status-fields`.
    let Some(path) = &imp.path else {
        return Ok(());
    };
    // R11 (Warden N3): both branches below are unreachable while R5 holds.
    // They refuse rather than return, because a control that cannot evaluate
    // an entry must not let it pass with nothing computed.
    let Some(actors_spec) = &imp.actors else {
        return Err(format!("{} in {rel}: no actors", imp.id));
    };
    let Some(skill_name) = skill_name_from_path(path) else {
        return Err(format!("{} in {rel}: no skill name from {path}", imp.id));
    };
    let set = actor_set(agents, actors_spec);
    let (session_level, non_session): (Vec<&Agent>, Vec<&Agent>) =
        set.iter().copied().partition(|a| a.is_session_level);
    // A vacuous actor set (e.g. `tool:NoSuchTool`) must never read as
    // "every actor preloads it" — an empty `.all()` over zero elements is
    // vacuously true, which would let a declared `live` entry pass with
    // NOTHING actually loading the skill; R11 rev 3 states this floor
    // explicitly (`actors` SHALL be non-empty). A session-level actor in
    // the set makes this route false regardless of its own or any other
    // actor's `skills:` line — only a `step` can compute live for it.
    let preloaded_by_population = !set.is_empty()
        && session_level.is_empty()
        && set.iter().all(|a| a.skills.iter().any(|s| s == skill_name));

    // M4: an unreadable step file (exists, but e.g. permission-denied) used
    // to be swallowed as "not live via step" — silently downgrading what
    // should be a refusal into either a wrong-flavoured finding or, worse,
    // a clean `ok:` when the entry happened to be declared `parked`.
    let live_via_step = match &imp.step {
        Some((step_path, step_anchor)) => {
            match resolve_repo_path(step_path, repo_root_canon, canon_root_canon) {
                Ok(resolved) => match fs::read(&resolved) {
                    Ok(bytes) => {
                        let normalized_target = normalize_ascii_ws(&bytes);
                        let normalized_anchor = normalize_ascii_ws(step_anchor.as_bytes());
                        bytes_contains(&normalized_target, &normalized_anchor)
                            && step_anchor.contains(skill_name)
                    }
                    Err(e) if is_benign_absence(&e) => false,
                    Err(e) => return Err(format!("cannot read {}: {e}", resolved.display())),
                },
                Err(PathError::Unresolved) => false,
                Err(PathError::Refused(msg)) => return Err(msg),
            }
        }
        None => false,
    };

    let computes_live = preloaded_by_population || live_via_step;

    match (imp.status.as_str(), computes_live) {
        ("live", false) => {
            if set.is_empty() {
                out.findings.push(Finding {
                    file: rel.to_string(),
                    id: imp.id.clone(),
                    clause: None,
                    reason: ReasonId::SkillPreload,
                    detail: "computed actor set is empty".to_string(),
                });
            } else {
                // R11 rev 4 (ruled 2026-09-29): once a session-level actor is
                // in the set only a step can make the entry live, so a
                // "does not list" line for any other actor names a fix that
                // cannot flip the result. One line per session-level actor,
                // and none for the rest.
                if session_level.is_empty() {
                    for a in &non_session {
                        if !a.skills.iter().any(|s| s == skill_name) {
                            out.findings.push(Finding {
                                file: rel.to_string(),
                                id: imp.id.clone(),
                                clause: None,
                                reason: ReasonId::SkillPreload,
                                detail: format!(
                                    "{} does not list {skill_name}",
                                    relative_display(&a.path, repo_root_canon)
                                ),
                            });
                        }
                    }
                } else {
                    for a in &session_level {
                        out.findings.push(Finding {
                            file: rel.to_string(),
                            id: imp.id.clone(),
                            clause: None,
                            reason: ReasonId::SkillPreload,
                            detail: format!(
                                "{} is session-level, only a step counts",
                                relative_display(&a.path, repo_root_canon)
                            ),
                        });
                    }
                }
            }
        }
        ("wire" | "parked", true) => {
            let via = if live_via_step && !preloaded_by_population {
                "computes live via step"
            } else {
                "computes live"
            };
            out.findings.push(Finding {
                file: rel.to_string(),
                id: imp.id.clone(),
                clause: None,
                reason: ReasonId::SkillPreload,
                detail: via.to_string(),
            });
        }
        _ => {}
    }
    Ok(())
}

// ─────────────────────────────── R18: branch ───────────────────────────────

fn current_branch(repo_root_canon: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_root_canon)
        .args(["branch", "--show-current"])
        .output()
        .map_err(|e| format!("failed to run `git branch --show-current`: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "`git branch --show-current` failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim().to_string())
        .map_err(|e| format!("git branch output was not valid UTF-8: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_collapses_and_trims() {
        assert_eq!(normalize_ascii_ws(b"  a  b\tc\r\nd  "), b"a b c d".to_vec());
    }

    #[test]
    fn bytes_contains_finds_a_needle() {
        assert!(bytes_contains(b"hello world", b"lo wo"));
        assert!(!bytes_contains(b"hello world", b"xyz"));
    }

    #[test]
    fn clause_id_shape() {
        assert!(is_clause_id_shape("c1"));
        assert!(is_clause_id_shape("c42"));
        assert!(!is_clause_id_shape("C1"));
        assert!(!is_clause_id_shape("clause1"));
        assert!(!is_clause_id_shape("c"));
    }

    #[test]
    fn impl_id_shape() {
        assert!(is_impl_id_shape("resident-rule-3"));
        assert!(is_impl_id_shape("a1"));
        assert!(!is_impl_id_shape("-leading-dash"));
        assert!(!is_impl_id_shape("Has-Capital"));
    }

    #[test]
    fn tracked_by_shape() {
        assert!(is_tracked_by_shape("#3716"));
        assert!(!is_tracked_by_shape("3716"));
        assert!(!is_tracked_by_shape("#"));
    }

    #[test]
    fn actors_shape() {
        assert!(is_actors_shape("all"));
        assert!(is_actors_shape("can-dispatch"));
        assert!(is_actors_shape("tool:Agent"));
        assert!(!is_actors_shape("tool:"));
        assert!(!is_actors_shape("everyone"));
    }

    fn fm(lines: &[&str]) -> String {
        format!("---\n{}\n---\nbody\n", lines.join("\n"))
    }

    /// `parse_frontmatter` for a definition whose filename is `B.md`.
    fn parse_b(text: &str) -> Result<Frontmatter, FrontmatterRefusal> {
        parse_frontmatter(text, "B")
    }

    #[test]
    fn agent_block_returns_keys_name_and_parsed_tools_and_leaves_rule_6_out() {
        // The name is not the stem (rule 6 would refuse); the export does not.
        let got = agent_block(
            &fm(&["name: Other", "description: d", "tools: [Read, Grep]"]),
            "X.md",
        );
        assert_eq!(
            got,
            Ok(AgentBlock {
                keys: vec!["name".into(), "description".into(), "tools".into()],
                name: Some("Other".into()),
                tools: Some(vec!["Read".into(), "Grep".into()]),
            })
        );
        let bare = agent_block(&fm(&["description: d", "tools: Read, Grep"]), "X.md").unwrap();
        assert_eq!(
            (bare.name, bare.tools.unwrap()),
            (None, vec!["Read".into(), "Grep".into()])
        );
        assert_eq!(agent_block(&fm(&["name: B"]), "X.md").unwrap().tools, None);
    }

    #[test]
    fn agent_block_refuses_what_layer_2_refuses_and_layer_1_accepts() {
        // A colon-space inside a plain value is a scan error; `null`/`true`/
        // `false` as a roster is a reserved token.
        for (line, expected) in [
            ("description: Reads mail. Returns: a report", "line 3"),
            ("tools: null", "unparsed tools"),
            ("tools: true", "unparsed tools"),
            ("tools: false", "unparsed tools"),
            ("tools: Read, null", "unparsed tools"),
        ] {
            assert!(
                line_grammar(&fm(&["name: B", line])).is_ok(),
                "{line}: layer 1 should accept, or this case tests the wrong layer"
            );
            let err = agent_block(&fm(&["name: B", line]), "X.md").unwrap_err();
            assert!(err.contains(expected), "{line}: {err}");
        }
    }

    #[test]
    fn agent_block_refuses_a_layer_1_form_too() {
        let err = agent_block(&fm(&["name: B", "tools: *"]), "X.md").unwrap_err();
        assert!(err.contains("unparsed tools"), "{err}");
    }

    #[test]
    fn frontmatter_accepts_bracketed_and_bare_rosters() {
        let got = parse_b(&fm(&[
            "name: B",
            "tools: Read, Grep,Skill",
            "skills: [dev-loop, review-core]",
            "disallowedTools: [Agent]",
        ]));
        assert_eq!(
            got,
            Ok(Frontmatter {
                tools: Some(vec!["Read".into(), "Grep".into(), "Skill".into()]),
                skills: Some(vec!["dev-loop".into(), "review-core".into()]),
                disallowed_tools: Some(vec!["Agent".into()]),
            })
        );
    }

    #[test]
    fn frontmatter_absent_roster_keys_read_as_none() {
        let got = parse_b(&fm(&["name: B"]));
        assert_eq!(
            got,
            Ok(Frontmatter {
                tools: None,
                skills: None,
                disallowed_tools: None
            })
        );
    }

    #[test]
    fn frontmatter_refuses_every_roster_value_outside_the_grammar_by_key() {
        for bad in [
            "tools: Read, *",
            "tools: []",
            "tools: [ ]",
            "tools: Read, # c",
            "tools: Read, Agent(Forge, Rune)",
            "tools: >",
            "tools: |",
            "tools: \"Read\", Write",
            "tools: 'Read'",
            "tools: [Read, Write",
            "tools: Read]",
            "tools: Read, [Write]",
            "tools: [Read], Write",
            "tools: [[Read]]",
            "tools: Read,, Write",
            "tools: Read, ",
            "tools: Read Write",
            "tools: Read,  Write",
            "tools: Read ,Write",
            "tools: [ Read]",
            "tools: [Read ]",
            "tools: Read ",
            "tools: Read\r",
            "tools:",
            "tools:Read",
            "tools:  Read",
            "tools: 1Read",
            "tools: Réad",
            "tools: Read --- Write",
        ] {
            assert_eq!(
                parse_b(&fm(&["name: B", bad])),
                Err(FrontmatterRefusal::Roster("tools".into())),
                "accepted or mislocated {bad:?}"
            );
        }
    }

    #[test]
    fn frontmatter_names_the_roster_key_of_each_of_the_three() {
        for key in ROSTER_KEYS {
            let line = format!("{key}: a, *");
            assert_eq!(
                parse_b(&fm(&[&line])),
                Err(FrontmatterRefusal::Roster(key.to_string()))
            );
        }
    }

    #[test]
    fn frontmatter_refuses_a_repeated_key_at_the_second_line() {
        assert_eq!(
            parse_b(&fm(&["name: B", "color: red", "name: C"])),
            Err(FrontmatterRefusal::Line(4))
        );
        assert_eq!(
            parse_b(&fm(&["tools: Read", "name: B", "tools: Read"])),
            Err(FrontmatterRefusal::Roster("tools".into()))
        );
    }

    #[test]
    fn frontmatter_block_wide_failures_carry_a_line_locator() {
        assert_eq!(parse_b("name: B\n---\n"), Err(FrontmatterRefusal::Line(1)));
        assert_eq!(parse_b(""), Err(FrontmatterRefusal::Line(1)));
        assert_eq!(
            parse_b("---\nname: B\n"),
            Err(FrontmatterRefusal::NoClosingFence)
        );
        for (bad, n) in [
            ("", 3),
            ("# comment", 3),
            ("color:red", 3),
            ("  Bash, Skill", 3),
            ("  color: red", 3),
            ("- item", 3),
            ("color:", 3),
            ("color: ", 3),
            ("description: A --- B", 3),
            ("----", 3),
        ] {
            assert_eq!(
                parse_b(&fm(&["name: B", bad])),
                Err(FrontmatterRefusal::Line(n)),
                "accepted or mislocated {bad:?}"
            );
        }
    }

    /// R11 predicate 1, rev-5 amendment: both fences are held to the same
    /// exact match, so a CRLF file (its first line is `---` then CR) refuses
    /// at line 1 — no tolerance for a CR on the opening fence.
    #[test]
    fn frontmatter_crlf_file_refuses_at_line_1() {
        assert_eq!(
            parse_b("---\r\nname: B\r\n---\r\n"),
            Err(FrontmatterRefusal::Line(1))
        );
    }

    /// The opening fence is exactly `---`: a trailing space or a fourth
    /// dash is not a fence either.
    #[test]
    fn frontmatter_opening_fence_must_match_exactly() {
        for bad in [
            "--- \nname: B\n---\n",
            "----\nname: B\n---\n",
            " ---\nname: B\n---\n",
        ] {
            assert_eq!(
                parse_b(bad),
                Err(FrontmatterRefusal::Line(1)),
                "accepted {bad:?}"
            );
        }
    }

    /// R11 rev-5 amendment: fences before lines. With an opening fence and no
    /// closing fence the block does not exist, so `no closing fence` wins
    /// even when a line after the opening fence would fail predicates 2-5.
    #[test]
    fn frontmatter_fences_are_checked_before_any_line() {
        assert_eq!(
            parse_b("---\nname: B\n  indented\n"),
            Err(FrontmatterRefusal::NoClosingFence)
        );
        // And a file whose first line is not the fence refuses as line 1
        // whatever follows it, including a would-be line failure.
        assert_eq!(
            parse_b("name: B\n  indented\n---\n"),
            Err(FrontmatterRefusal::Line(1))
        );
    }

    /// R11 predicate 6: any CR byte in a block line refuses, on its own
    /// line's locator; a roster line names its key. Pinned at layer 1
    /// directly so layer 2 cannot mask its removal.
    #[test]
    fn line_grammar_refuses_a_cr_anywhere_in_the_block() {
        assert_eq!(
            line_grammar(&fm(&["name: B", "description: d\r\"x"])),
            Err(FrontmatterRefusal::Line(3))
        );
        assert_eq!(
            line_grammar(&fm(&["name: B", "description: d\r"])),
            Err(FrontmatterRefusal::Line(3))
        );
        assert_eq!(
            line_grammar(&fm(&["name: B", "tools: Read\r, Write"])),
            Err(FrontmatterRefusal::Roster("tools".into()))
        );
        // A CR after the closing fence is outside what the check reads.
        line_grammar("---\nname: B\n---\nbody\r\nmore\r\n").unwrap();
    }

    /// The CR-splitting hazard that predicate 6 closes: a line the LF split
    /// reads as one is two lines to the parser. Through both layers, with the
    /// CR in the middle of a value, the refusal is the line's.
    #[test]
    fn frontmatter_lone_cr_refuses_through_both_layers() {
        assert_eq!(
            parse_b(&fm(&["name: B", "description: d\rcolor: red"])),
            Err(FrontmatterRefusal::Line(3))
        );
    }

    /// R11 predicate 6, widened: every C0 control byte but TAB, and `0x7F`,
    /// refuses anywhere in a block line. LF is the separator the lines were
    /// split on, so it is never inside one and is not in this sweep. A roster
    /// line names its key. Pinned at layer 1 so layer 2 cannot mask removal.
    #[test]
    fn line_grammar_refuses_every_control_byte_but_tab_and_0x7f_in_a_block_line() {
        let mut refused = 0;
        for b in (0x00_u8..=0x1F).chain([0x7F]) {
            if b == b'\t' || b == b'\n' {
                continue;
            }
            let c = b as char;
            assert_eq!(
                line_grammar(&fm(&["name: B", &format!("description: a{c}b")])),
                Err(FrontmatterRefusal::Line(3)),
                "accepted 0x{b:02X} in a description"
            );
            assert_eq!(
                line_grammar(&fm(&["name: B", &format!("tools: Read{c}")])),
                Err(FrontmatterRefusal::Roster("tools".into())),
                "accepted 0x{b:02X} on a roster line"
            );
            refused += 1;
        }
        // 0x00-0x1F is 32 bytes, less TAB and LF, plus 0x7F.
        assert_eq!(refused, 31);
    }

    /// The NUL case that rule 5 cannot catch: `yaml-rust2` reads NUL as end
    /// of input, so the parse succeeds with every line key present. Layer 1
    /// is the only thing that refuses it; the last block line is the shape
    /// the spec names.
    #[test]
    fn line_grammar_refuses_a_nul_on_the_last_block_line() {
        assert_eq!(
            line_grammar(&fm(&["name: B", "color: red\0"])),
            Err(FrontmatterRefusal::Line(3))
        );
        assert_eq!(
            parse_b(&fm(&["name: B", "color: red\0"])),
            Err(FrontmatterRefusal::Line(3))
        );
    }

    /// A TAB inside a value is not a refused control byte, and a NUL, ESC or
    /// DEL in the body after the closing fence is outside what is read.
    #[test]
    fn line_grammar_accepts_a_tab_inside_a_value_and_controls_in_the_body() {
        line_grammar(&fm(&["name: B", "description: Plain\ttext"])).unwrap();
        line_grammar("---\nname: B\n---\nbody\0\x1b\x7f\n").unwrap();
    }

    /// R11 predicate 7, positive form: a non-roster value's first byte is in
    /// `[A-Za-z]`. Every printable non-letter ASCII first byte refuses — a
    /// sweep, not a list of the nineteen indicators plus the numeric
    /// members — so a byte the list would have missed is caught.
    #[test]
    fn line_grammar_refuses_every_non_letter_first_byte_of_a_non_roster_value() {
        let mut refused = 0;
        for b in 0x21_u8..=0x7E {
            if b.is_ascii_alphabetic() {
                continue;
            }
            let line = format!("description: {}x", b as char);
            assert_eq!(
                line_grammar(&fm(&["name: B", &line])),
                Err(FrontmatterRefusal::Line(3)),
                "accepted {line:?}"
            );
            refused += 1;
        }
        // 94 printable bytes, less 52 letters.
        assert_eq!(refused, 42);
        // A non-ASCII first byte is not a letter either.
        assert_eq!(
            line_grammar(&fm(&["name: B", "description: éa"])),
            Err(FrontmatterRefusal::Line(3))
        );
        for line in [
            "description: \"quoted\"",
            "description: 'quoted'",
            "description: |",
            "description: >",
            "description: [a]",
            "description: {a: b}",
            "description: !!str foo",
            "description: &a foo",
            "description: *a",
            "description: # c",
            // The byte-level class (Warden F1): numbers to Bun, strings to
            // the crate.
            "description: +0x1F",
            "description: +0o17",
            "description: 0x8000000000000000",
            "description: 0o1000000000000000000000",
            "description: 1.0",
            "description: 3",
            "description: -1",
            "description: .inf",
            "description: .nan",
            "description: 7 days",
            "description: -x",
        ] {
            assert_eq!(
                line_grammar(&fm(&["name: B", line])),
                Err(FrontmatterRefusal::Line(3)),
                "accepted {line:?}"
            );
        }
    }

    /// Predicate 7's control: a value that begins with a letter passes, and
    /// what follows the first byte is not the predicate's business. A roster
    /// value is governed by predicate 5 (its one bracket pair).
    #[test]
    fn line_grammar_accepts_letter_first_prose_and_bracketed_rosters() {
        line_grammar(&fm(&[
            "name: B",
            "description: Plain text with 7 digits and a dash - inside",
            "color: a - b # c",
            "tools: [Read]",
        ]))
        .unwrap();
    }

    /// R11 predicate 8: a key that normalises to a roster key (`-` and `_`
    /// removed, lowercased) refuses unless spelled exactly. Pinned at layer 1
    /// as the third block line, file line 4.
    #[test]
    fn line_grammar_refuses_a_near_roster_key_and_accepts_the_exact_spelling() {
        for line in [
            "Tools: Read",
            "tool_s: Read",
            "disallowed_tools: Agent",
            "disallowed-tools: Agent",
            "DisallowedTools: Agent",
            "SKILLS: a-skill",
            "Skills: a-skill",
            "disallowedtools: Agent",
            "TOOLS: Read",
        ] {
            assert_eq!(
                line_grammar(&fm(&["name: B", "description: d", line])),
                Err(FrontmatterRefusal::Line(4)),
                "accepted {line:?}"
            );
        }
        for line in [
            "tools: Read",
            "skills: a-skill",
            "disallowedTools: Agent",
            "toolset: x",
            "tool: x",
        ] {
            line_grammar(&fm(&["name: B", "description: d", line])).unwrap();
        }
    }

    /// The multi-line quoted non-roster value of §1.9: refused by predicate 7
    /// at its first line.
    #[test]
    fn frontmatter_multi_line_quoted_value_refuses_at_its_first_line() {
        assert_eq!(
            parse_b(&fm(&[
                "name: B",
                "description: \"foo",
                "skills: a-skill",
                "color: bar\""
            ])),
            Err(FrontmatterRefusal::Line(3))
        );
    }

    #[test]
    fn frontmatter_first_failing_line_names_the_refusal() {
        assert_eq!(
            parse_b(&fm(&[
                "tools: Read",
                "skills: [a-skill, *]",
                "disallowedTools: Agent # keep"
            ])),
            Err(FrontmatterRefusal::Roster("skills".into()))
        );
        assert_eq!(
            parse_b(&fm(&[
                "tools: Read",
                "disallowedTools: Agent # keep",
                "skills: [a-skill, *]"
            ])),
            Err(FrontmatterRefusal::Roster("disallowedTools".into()))
        );
    }

    #[test]
    fn frontmatter_refusal_renders_both_forms() {
        assert_eq!(
            FrontmatterRefusal::Roster("tools".into()).render("plugin-public/agents/B.md"),
            "unparsed tools in plugin-public/agents/B.md"
        );
        assert_eq!(
            FrontmatterRefusal::Line(4).render("plugin-public/agents/B.md"),
            "unparsed frontmatter in plugin-public/agents/B.md: line 4"
        );
        assert_eq!(
            FrontmatterRefusal::NoClosingFence.render("plugin-public/agents/B.md"),
            "unparsed frontmatter in plugin-public/agents/B.md: no closing fence"
        );
        assert_eq!(
            FrontmatterRefusal::NameNotStem("B".into()).render("plugin-public/agents/B.md"),
            "unparsed frontmatter in plugin-public/agents/B.md: name is not B"
        );
    }

    /// R11 order: the first offending definition is first in BYTE order of
    /// the path. The list, not a directory, is the input, so removing the
    /// sort fails this on every run.
    #[test]
    fn first_offending_definition_is_first_in_byte_order() {
        let paths = vec![
            PathBuf::from("plugin-public/agents/A.md"),
            PathBuf::from("plugin-private/agents/Z.md"),
            PathBuf::from("plugin-public/agents/b.md"),
            PathBuf::from("plugin-public/agents/B.md"),
        ];
        let got: Result<Vec<()>, String> =
            read_definitions_in_byte_order(paths, |p| Err(p.display().to_string()));
        assert_eq!(got, Err("plugin-private/agents/Z.md".to_string()));
    }

    #[test]
    fn definitions_are_read_in_byte_order() {
        let paths = vec![
            PathBuf::from("plugin-public/agents/b.md"),
            PathBuf::from("plugin-public/agents/B.md"),
            PathBuf::from("plugin-private/agents/Z.md"),
            PathBuf::from("plugin-public/agents/A.md"),
        ];
        let got = read_definitions_in_byte_order(paths, |p| Ok(p.display().to_string()));
        assert_eq!(
            got,
            Ok(vec![
                "plugin-private/agents/Z.md".to_string(),
                "plugin-public/agents/A.md".to_string(),
                "plugin-public/agents/B.md".to_string(),
                "plugin-public/agents/b.md".to_string(),
            ])
        );
    }

    fn skill_impl(path: &str, actors: Option<&str>) -> ValidImplementation {
        ValidImplementation {
            id: "some-skill".to_string(),
            kind: "skill".to_string(),
            status: "parked".to_string(),
            path: Some(path.to_string()),
            tracked_by: Some("#1".to_string()),
            cadence: Some("weekly".to_string()),
            actors: actors.map(str::to_string),
            step: None,
            covers: Vec::new(),
            reaches: Vec::new(),
        }
    }

    fn empty_file_scan() -> FileScan {
        FileScan {
            findings: Vec::new(),
            is_record: true,
            clauses: 0,
            implementations: 0,
            edges: 0,
            wire_entries: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// N3: constructed directly, bypassing R5, so the derivation branch is
    /// reached. It must refuse, never return `Ok(())`.
    #[test]
    fn preload_with_no_derivable_skill_name_refuses() {
        let imp = skill_impl("SKILL.md", Some("all"));
        let mut out = empty_file_scan();
        let got = validate_skill_preload(
            &imp,
            &[],
            Path::new("/repo"),
            Path::new("/canon"),
            "principles/P-X.md",
            &mut out,
        );
        assert_eq!(
            got,
            Err("some-skill in principles/P-X.md: no skill name from SKILL.md".to_string())
        );
        assert!(out.findings.is_empty());
    }

    #[test]
    fn preload_with_no_actors_refuses() {
        let imp = skill_impl("plugin-public/skills/a-skill/SKILL.md", None);
        let mut out = empty_file_scan();
        let got = validate_skill_preload(
            &imp,
            &[],
            Path::new("/repo"),
            Path::new("/canon"),
            "principles/P-X.md",
            &mut out,
        );
        assert_eq!(
            got,
            Err("some-skill in principles/P-X.md: no actors".to_string())
        );
        assert!(out.findings.is_empty());
    }

    /// N3, order: presence before derivation. An entry with no `actors` AND a
    /// `path` that names no skill refuses `no actors`, never `no skill name`.
    #[test]
    fn preload_with_no_actors_and_a_nameless_path_refuses_no_actors() {
        let imp = skill_impl("SKILL.md", None);
        let mut out = empty_file_scan();
        let got = validate_skill_preload(
            &imp,
            &[],
            Path::new("/repo"),
            Path::new("/canon"),
            "principles/P-X.md",
            &mut out,
        );
        assert_eq!(
            got,
            Err("some-skill in principles/P-X.md: no actors".to_string())
        );
        assert!(out.findings.is_empty());
    }

    /// N3, order: no `path` returns first — R10 has already ruled on it — so
    /// an entry with neither `path` nor `actors` is `Ok(())` with no finding.
    #[test]
    fn preload_with_no_path_and_no_actors_returns_without_a_finding() {
        let mut imp = skill_impl("SKILL.md", None);
        imp.path = None;
        let mut out = empty_file_scan();
        let got = validate_skill_preload(
            &imp,
            &[],
            Path::new("/repo"),
            Path::new("/canon"),
            "principles/P-X.md",
            &mut out,
        );
        assert_eq!(got, Ok(()));
        assert!(out.findings.is_empty());
    }

    #[test]
    fn actor_set_can_dispatch_excludes_disallowed() {
        let agents = vec![
            Agent {
                path: PathBuf::from("plugin-public/agents/Puck.md"),
                disallowed_tools: vec![],
                tools: None,
                skills: vec![],
                is_session_level: true,
            },
            Agent {
                path: PathBuf::from("plugin-public/agents/Forge.md"),
                disallowed_tools: vec!["Agent".to_string()],
                tools: None,
                skills: vec![],
                is_session_level: false,
            },
        ];
        let set = actor_set(&agents, "can-dispatch");
        assert_eq!(set.len(), 1);
        assert_eq!(set[0].path, PathBuf::from("plugin-public/agents/Puck.md"));
    }

    /// Warden M5 / R11 rev 3: an agent with NO `tools:` line at all must be
    /// included in a `tool:<Name>` set — it inherits every tool — and
    /// `disallowedTools:` still removes it even with no `tools:` line.
    #[test]
    fn actor_set_tool_includes_no_tools_line_and_respects_disallowed() {
        let agents = vec![
            Agent {
                path: PathBuf::from("plugin-public/agents/A.md"),
                disallowed_tools: vec![],
                tools: Some(vec!["Read".to_string()]),
                skills: vec![],
                is_session_level: false,
            },
            Agent {
                path: PathBuf::from("plugin-public/agents/B.md"),
                disallowed_tools: vec![],
                tools: None,
                skills: vec![],
                is_session_level: false,
            },
            Agent {
                path: PathBuf::from("plugin-public/agents/C.md"),
                disallowed_tools: vec!["Read".to_string()],
                tools: None,
                skills: vec![],
                is_session_level: false,
            },
            Agent {
                path: PathBuf::from("plugin-public/agents/D.md"),
                disallowed_tools: vec![],
                tools: Some(vec!["Write".to_string()]),
                skills: vec![],
                is_session_level: false,
            },
        ];
        let set = actor_set(&agents, "tool:Read");
        let paths: Vec<&Path> = set.iter().map(|a| a.path.as_path()).collect();
        assert_eq!(
            paths,
            vec![
                Path::new("plugin-public/agents/A.md"),
                Path::new("plugin-public/agents/B.md"),
            ]
        );
    }

    // ─── R11 layer 2: the parse layer ───

    fn block(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\n")).collect()
    }

    /// The layer-2 function called directly, as production calls it (the
    /// block's first line is file line 2).
    fn layer2(lines: &[&str]) -> Result<Frontmatter, FrontmatterRefusal> {
        let keys: Vec<&str> = lines
            .iter()
            .map(|l| l.split_once(':').map_or(*l, |(k, _)| k))
            .collect();
        parse_layer(&block(lines), &keys, FIRST_BLOCK_LINE).map(|p| p.frontmatter)
    }

    /// A value the YAML 1.2 core schema types refuses at its line. The
    /// boolean and null rows are rule 4's; the numeric rows are now refused
    /// at layer 1 by predicate 7 with the same locator, and rule 4's numeric
    /// arms are pinned at the seam instead. The file line is 3 (`name: B` is
    /// 2).
    #[test]
    fn layer2_refuses_every_non_string_non_roster_value_at_its_line() {
        for bad in [
            "color: True",
            "color: true",
            "color: FALSE",
            "color: ~",
            "color: null",
            "model: 1.0",
            "model: .inf",
            "effort: 3",
            "effort: 0x1F",
            "effort: 0o7",
        ] {
            assert_eq!(
                parse_b(&fm(&["name: B", bad])),
                Err(FrontmatterRefusal::Line(3)),
                "accepted {bad:?}"
            );
        }
    }

    /// `Null` and `NULL` are the divergence the reserved-token rule exists
    /// for: `yaml-rust2` 0.13.0 resolves both to `Yaml::String`, so a build
    /// resting on the crate alone accepts them.
    #[test]
    fn layer2_refuses_null_and_upper_null_which_the_crate_leaves_as_strings() {
        for text in ["Null", "NULL"] {
            let docs = YamlLoader::load_from_str(&format!("color: {text}\n")).unwrap();
            let Some(Yaml::Hash(h)) = docs.first() else {
                panic!("not a mapping");
            };
            assert_eq!(
                h.values().next(),
                Some(&Yaml::String(text.to_string())),
                "the crate now types {text}: R21's re-read is due"
            );
            assert_eq!(
                parse_b(&fm(&["name: B", &format!("color: {text}")])),
                Err(FrontmatterRefusal::Line(3)),
                "accepted {text}"
            );
        }
    }

    /// `yes` is a string under the core schema and under the crate; a YAML 1.1
    /// parser would type it, so this is the pin that catches a crate swap.
    #[test]
    fn layer2_accepts_yes_and_ordinary_plain_scalars() {
        parse_b(&fm(&["name: B", "color: yes", "description: foo # bar"])).unwrap();
        parse_b(&fm(&["name: B", "tools: inf"])).unwrap();
    }

    /// Rule 2: a key that is not a non-reserved string. `true` is a
    /// `Yaml::Boolean` key; `Null` is a reserved string.
    #[test]
    fn layer2_refuses_a_reserved_or_typed_key_at_its_line() {
        assert_eq!(
            parse_b(&fm(&["name: B", "true: a"])),
            Err(FrontmatterRefusal::Line(3))
        );
        assert_eq!(
            parse_b(&fm(&["name: B", "Null: a"])),
            Err(FrontmatterRefusal::Line(3))
        );
    }

    /// Rule 1 before rule 2: `true` and `True` are one YAML key, which the
    /// crate reports as a `ScanError`. The locator is the crate's marker
    /// mapped into the file (+1), computed here from the same parse.
    #[test]
    fn layer2_a_duplicate_key_under_two_spellings_is_the_crates_scan_error() {
        let lines = ["name: B", "true: a", "True: b"];
        let err = YamlLoader::load_from_str(&block(&lines)).unwrap_err();
        assert_eq!(
            parse_b(&fm(&lines)),
            Err(FrontmatterRefusal::Line(err.marker().line() + 1))
        );
    }

    /// `description: a: b` — the shape in `Pixel.md` and `Wyrd.md` before
    /// this change: the crate's `ScanError`, marker on block line 2, file
    /// line 3.
    #[test]
    fn layer2_a_colon_space_inside_a_plain_scalar_is_a_scan_error_at_its_line() {
        assert_eq!(
            parse_b(&fm(&["name: B", "description: a: b"])),
            Err(FrontmatterRefusal::Line(3))
        );
    }

    /// Rule 3, the roster forms and their typed members.
    #[test]
    fn layer2_refuses_typed_or_reserved_roster_members_by_key() {
        for (line, key) in [
            ("skills: [a-skill, true]", "skills"),
            ("skills: null", "skills"),
            ("skills: ~", "skills"),
            ("tools: Read, null", "tools"),
            ("tools: Read, Null", "tools"),
            ("tools: [Read, NULL]", "tools"),
            ("disallowedTools: [Agent, FALSE]", "disallowedTools"),
            ("disallowedTools: false", "disallowedTools"),
            ("tools: [Read, 3]", "tools"),
        ] {
            assert_eq!(
                parse_b(&fm(&["name: B", line])),
                Err(FrontmatterRefusal::Roster(key.to_string())),
                "accepted {line:?}"
            );
        }
    }

    /// The derivation reads the parsed elements: bracketed and bare forms give
    /// the same list.
    #[test]
    fn layer2_reads_roster_elements_from_the_parsed_document() {
        let bare = parse_b(&fm(&["name: B", "tools: Read,Write, Edit"])).unwrap();
        let flow = parse_b(&fm(&["name: B", "tools: [Read, Write,Edit]"])).unwrap();
        assert_eq!(bare, flow);
        assert_eq!(
            bare.tools,
            Some(vec!["Read".into(), "Write".into(), "Edit".into()])
        );
    }

    /// Rules run as sequential passes over the whole mapping, not one combined
    /// check per key: the typed KEY on line 3 (rule 2) wins over the typed
    /// VALUE on line 2 (rule 4).
    #[test]
    fn layer2_rules_run_in_order_over_the_whole_mapping() {
        assert_eq!(
            layer2(&["color: True", "Null: x"]),
            Err(FrontmatterRefusal::Line(FIRST_BLOCK_LINE + 1))
        );
        // Rule 3 before rule 4: the roster failure wins over the earlier
        // typed non-roster value.
        assert_eq!(
            layer2(&["color: True", "tools: Read, null"]),
            Err(FrontmatterRefusal::Roster("tools".into()))
        );
    }

    /// Rule 1's document shape: zero documents, more than one, or a document
    /// that is not a mapping is `no mapping`.
    #[test]
    fn layer2_refuses_zero_many_or_non_mapping_documents_as_no_mapping() {
        // Layer 1 accepts an empty block vacuously; layer 2 refuses it.
        line_grammar("---\n---\nbody\n").unwrap();
        assert_eq!(
            parse_b("---\n---\nbody\n"),
            Err(FrontmatterRefusal::NoMapping)
        );
        assert_eq!(
            parse_layer("a: b\n---\nc: d\n", &["a", "c"], FIRST_BLOCK_LINE),
            Err(FrontmatterRefusal::NoMapping)
        );
        assert_eq!(
            parse_layer("- a\n- b\n", &[], FIRST_BLOCK_LINE),
            Err(FrontmatterRefusal::NoMapping)
        );
        assert_eq!(
            parse_layer("just a scalar\n", &[], FIRST_BLOCK_LINE),
            Err(FrontmatterRefusal::NoMapping)
        );
    }

    /// Rule 5, reached by the layer-2 seam (layer 1 makes it unreachable): a
    /// value that swallows the lines below it parses cleanly and drops those
    /// keys from the mapping. The locator is the first block line whose key
    /// the parser did not report; the block here sits at file line 3.
    #[test]
    fn layer2_reconciliation_names_the_first_line_the_parser_did_not_report() {
        let swallowed = "description: \"foo\n  skills: a-skill\n  color: bar\"\n";
        // The indented continuation is what lets the quoted scalar span lines.
        let docs = YamlLoader::load_from_str(swallowed).unwrap();
        let Some(Yaml::Hash(h)) = docs.first() else {
            panic!("not a mapping");
        };
        assert_eq!(h.len(), 1, "the parser reported more than one key");
        assert_eq!(
            parse_layer(swallowed, &["description", "skills", "color"], 3),
            Err(FrontmatterRefusal::Line(4))
        );
    }

    #[test]
    fn layer2_reconciliation_accepts_a_clean_block() {
        parse_layer(
            "description: foo\nskills: a-skill\ncolor: bar\n",
            &["description", "skills", "color"],
            3,
        )
        .unwrap();
    }

    /// The spec's own three-line example, at column 0, is NOT a rule-5 case
    /// under `yaml-rust2` 0.13.0: a quoted continuation at column 0 is an
    /// indentation error, so rule 1 refuses it before reconciliation runs,
    /// with the marker on the quoted scalar's opening line (block line 1,
    /// file line 3). Asserted as the exact locator: `line 4` here would mean
    /// the crate folded it, which is the drift R21's pin exists to announce.
    #[test]
    fn layer2_a_column_zero_quoted_continuation_is_a_scan_error_not_a_swallow() {
        assert_eq!(
            parse_layer(
                "description: \"foo\nskills: a-skill\ncolor: bar\"\n",
                &["description", "skills", "color"],
                3
            ),
            Err(FrontmatterRefusal::Line(3))
        );
    }

    /// Rule 5, the "more keys than lines" branch: the parser reports two keys
    /// the line-key list does not hold, and the locator is the line after the
    /// last line key (the closing fence's line), not an unstated one.
    #[test]
    fn layer2_reconciliation_names_the_line_after_the_last_when_the_parser_saw_more() {
        assert_eq!(
            parse_layer(
                "description: foo\nskills: a-skill\ncolor: bar\n",
                &["description"],
                3
            ),
            Err(FrontmatterRefusal::Line(4))
        );
    }

    /// Rule 4's numeric arms, reached only by seam since predicate 7 refuses
    /// a digit-first value before layer 2 runs: `Yaml::Integer` and
    /// `Yaml::Real`, each at the key's line (block starts at file line 3).
    /// The seam takes no stem and applies no rule 6: a `name` that is not any
    /// stem is returned as written.
    #[test]
    fn layer2_takes_no_stem_and_returns_the_name_text_unchecked() {
        let parsed = parse_layer("name: C\n", &["name"], 3).unwrap();
        assert_eq!(parsed.name.as_deref(), Some("C"));
    }

    #[test]
    fn layer2_rule_4_refuses_an_integer_at_the_seam() {
        assert_eq!(
            parse_layer("name: B\neffort: 3\n", &["name", "effort"], 3),
            Err(FrontmatterRefusal::Line(4))
        );
    }

    #[test]
    fn layer2_rule_4_refuses_a_real_at_the_seam() {
        assert_eq!(
            parse_layer("name: B\nmodel: 1.0\n", &["name", "model"], 3),
            Err(FrontmatterRefusal::Line(4))
        );
    }

    /// R11 rule 6: the `name` equals the filename stem, byte for byte. A
    /// missing `name`, a differing case and the plugin-qualified form all
    /// refuse with the stem; the value is not echoed.
    #[test]
    fn rule_6_refuses_a_name_that_is_not_the_stem() {
        for lines in [
            vec!["name: C"],
            vec!["name: b"],
            vec!["name: puck:B"],
            vec!["description: d"],
        ] {
            assert_eq!(
                parse_frontmatter(&fm(&lines), "B"),
                Err(FrontmatterRefusal::NameNotStem("B".into())),
                "accepted {lines:?}"
            );
        }
        parse_frontmatter(&fm(&["name: B"]), "B").unwrap();
    }

    /// Rule 6 runs last: a block that fails an earlier rule, or layer 1,
    /// names that failure even when its `name` is wrong too.
    #[test]
    fn rule_6_runs_after_every_other_rule() {
        assert_eq!(
            parse_b(&fm(&["name: C", "color: True"])),
            Err(FrontmatterRefusal::Line(3))
        );
        assert_eq!(
            parse_b(&fm(&["name: C", "  indented"])),
            Err(FrontmatterRefusal::Line(3))
        );
        // Rule 3 before rule 6.
        assert_eq!(
            parse_b(&fm(&["name: C", "tools: Read, null"])),
            Err(FrontmatterRefusal::Roster("tools".into()))
        );
    }

    /// Aliased actor specs: `tool:Agent` and `tool:Task` only.
    #[test]
    fn aliased_tool_actor_names_agent_and_task_only() {
        assert_eq!(aliased_tool_actor("tool:Agent"), Some("Agent"));
        assert_eq!(aliased_tool_actor("tool:Task"), Some("Task"));
        assert_eq!(aliased_tool_actor("tool:Read"), None);
        assert_eq!(aliased_tool_actor("tool:Agents"), None);
        assert_eq!(aliased_tool_actor("can-dispatch"), None);
        assert_eq!(aliased_tool_actor("all"), None);
    }

    /// Auto-granted actor specs: `tool:Read`, `tool:Write` and `tool:Edit`
    /// only; every other name is evaluated literally.
    #[test]
    fn auto_granted_tool_actor_names_read_write_and_edit_only() {
        for name in ["Read", "Write", "Edit"] {
            assert_eq!(auto_granted_tool_actor(&format!("tool:{name}")), Some(name));
        }
        for spec in ["tool:Bash", "tool:Glob", "tool:Agent", "tool:Reads", "all"] {
            assert_eq!(auto_granted_tool_actor(spec), None, "{spec}");
        }
    }

    // ─── implementation_entries: the live positive control's reader ───

    /// A canon item carrying `record` in a fence with `info`, and a valid
    /// statement.
    fn canon_item_text(info: &str, record: &str) -> String {
        format!(
            "---\nname: \"P-X\"\nstatement: |\n  Do the thing.\nlast-reviewed: null\nreviewed-by: null\n---\n\n```{info}\n{record}\n```\n"
        )
    }

    const SKILL_RECORD: &str = "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"Do the thing\"\n\n[[implementation]]\nid = \"a-skill\"\nkind = \"skill\"\nclass = \"carrier\"\nstatus = \"parked\"\npath = \"skills/a-skill/SKILL.md\"\ntracked-by = \"#1\"\ncadence = \"weekly\"\nactors = \"all\"\n\n[[implementation.covers]]\nclause = \"c1\"\nanchor = \"do it\"\n";

    fn repo_with_agent() -> tempfile::TempDir {
        let repo = tempfile::tempdir().unwrap();
        fs::create_dir_all(repo.path().join("skills/a-skill")).unwrap();
        fs::write(repo.path().join("skills/a-skill/SKILL.md"), "do it\n").unwrap();
        fs::create_dir_all(repo.path().join("plugin-public/agents")).unwrap();
        fs::write(
            repo.path().join("plugin-public/agents/A.md"),
            "---\nname: A\n---\n",
        )
        .unwrap();
        repo
    }

    /// A parsed record's entries are returned; prose that merely contains
    /// `kind = "skill"` is not a record and yields none (Warden Q4).
    #[test]
    fn implementation_entries_are_keyed_on_a_parsed_record_not_on_a_substring() {
        let repo = repo_with_agent();

        let with_record = tempfile::tempdir().unwrap();
        fs::write(
            with_record.path().join("P-X.md"),
            canon_item_text("toml implementation", SKILL_RECORD),
        )
        .unwrap();
        let entries = implementation_entries(with_record.path(), repo.path()).unwrap();
        assert_eq!(
            entries,
            vec![ImplementationEntry {
                canon_file: "P-X.md".to_string(),
                id: "a-skill".to_string(),
                kind: "skill".to_string(),
                status: "parked".to_string(),
            }]
        );

        // The same text in a `text` fence: the file is out of scope, so the
        // substring is there and no entry is.
        let prose_only = tempfile::tempdir().unwrap();
        fs::write(
            prose_only.path().join("RECORD-FORMAT.md"),
            canon_item_text("text", SKILL_RECORD),
        )
        .unwrap();
        assert!(
            fs::read_to_string(prose_only.path().join("RECORD-FORMAT.md"))
                .unwrap()
                .contains("kind = \"skill\"")
        );
        assert_eq!(
            implementation_entries(prose_only.path(), repo.path()),
            Ok(Vec::new())
        );
    }

    #[test]
    fn reason_ids_render_the_exact_kebab_strings() {
        assert_eq!(ReasonId::MalformedBlock.as_str(), "malformed-block");
        assert_eq!(ReasonId::NoLiveCover.as_str(), "no-live-cover");
        assert_eq!(ReasonId::WireOnTrunk.as_str(), "wire-on-trunk");
    }
}
