//! Renders every canon item's reviewed `statement` field into a single
//! generated rules file (#3398, #3403). Values and principles already reach
//! every session and every dispatch through rendered rule files installed
//! into `~/.claude/rules/`; decisions had no equivalent when this crate was
//! first built — it has since widened to cover every tier canon holds
//! (`canon/decisions/`, `canon/values/`, `canon/principles/`, and any future
//! tier directory), because none of them are enforced anywhere else either.
//! `cmd/puck` is what makes this a `puck canon` subcommand.
//!
//! ⚠ VOCABULARY LEFT STALE ON PURPOSE (#3403). The crate name
//! (`canon_decisions_core`), the [`Decision`] type, and `cmd/puck/canon.rs`'s
//! `--decisions` flag all still say "decisions" even though every one of
//! them now covers values and principles too. Renaming any of the three was
//! out of scope for the change that widened their behavior — that is a
//! decision about public naming, not a mechanical follow-on, and it was
//! reported rather than made silently inside that diff. Standing
//! recommendation: rename all three together to something tier-neutral
//! (`canon-items-core` / `CanonItem` / `--root`, or similar) once that is
//! ruled, so the name and the behavior agree again.
//!
//! ⚠ DISCOVERY IS BY FILENAME PATTERN, NOT A HARDCODED TIER LIST (#3403).
//! Any file named `<prefix>-<rootname>.md` — both halves non-empty, `prefix`
//! the text before the FIRST `-` — is a canon item, found by walking every
//! SUBDIRECTORY of the given root recursively. A file sitting directly in
//! the root is never a canon item, deliberately: `canon/`'s own root holds
//! the compiled per-tier documents (`architecture-principles.md`,
//! `architecture-values.md`, `constraint-edges.md`) which happen to match
//! the same `<prefix>-<rootname>.md` shape, and collecting them would fail
//! this generator permanently and silently on every run (they carry no
//! frontmatter fence at all). `README.md` and `CHANGELOG.md` inside a tier
//! directory are excluded the same way every other non-matching name is —
//! by the pattern, not by a name check.
//!
//! ⚠ THIS CRATE DOES NO SUMMARIZING. Peter, 2026-08-20: *"i'll want to
//! review the summaries before they are put in."* The `statement` field is
//! authored and reviewed by Peter as part of the item itself; this crate
//! only extracts it VERBATIM and fails loudly when it is absent or
//! malformed. An item missing its statement is an item missing from the
//! generated file — never a skip, never a placeholder, because a
//! silently-omitted item is invisible, which is exactly the failure this
//! whole task exists to fix.
//!
//! ⛔ FAIL CLOSED ON AN UNAPPROVED ITEM (#3403). Peter: *"the rendering
//! doesn't render unapproved items, that was supposed to be in there"* and
//! *"it will fail, which is why i need to approve them."* An item whose
//! `last-reviewed` is YAML `null`, empty, or absent from its frontmatter
//! entirely is a parse failure (`FileError::Unreviewed`), folded into the
//! same `CollectError::Invalid` batch as every other per-file failure — one
//! review pass surfaces every unapproved item in a single run rather than
//! one at a time. ⚠ MEASURED ON THE LIVE CORPUS, 2026-08-27: all 45 items
//! that match the discovery pattern (17 values, 26 principles, 2 decisions)
//! carry a `statement:` key, and 44 of the 45 carry `last-reviewed: null`.
//! `render` therefore refuses to run on this repo's own corpus right now,
//! entirely on review status — that is this change doing its job, not a
//! defect in it.
//!
//! ⚠ NO LENGTH BOUND, DELIBERATELY. An earlier draft of this crate
//! enforced a hard character cap. Peter reversed that after hand-drafting
//! a statement for a different decision and compressing it to fit a
//! similar target: the compression dropped two of the decision's five
//! rulings, not rationale. A statement carries every ruling and nothing
//! but rulings — length is an output of how many rulings a decision
//! contains, not a target, and a mechanical cap cannot tell a dropped
//! ruling from trimmed prose. It would enforce exactly that failure,
//! silently, on content Peter is meant to be reviewing.
//!
//! Frontmatter parsing is deliberately NOT a full YAML parser, mirroring
//! `scripts/check-frontmatter.py`'s own reasoning for this repo's
//! flat-`key: value`-scalar frontmatter: a real parser is one dependency
//! short of justified for the shape of content this file format actually
//! carries. Three keys are read (`name`, `statement`, `last-reviewed`);
//! everything else in the frontmatter block is ignored.
//!
//! A value is either a single quoted (or bare) line, or a bare YAML literal
//! block scalar (`statement: |`, with indented continuation lines) — the
//! second form exists BECAUSE of the no-length-bound rule above: a
//! five-ruling statement has to be writable without cramming it onto one
//! line, and cramming is exactly the failure that produced the reversal.
//! Folding (`>`) and any chomping/indentation indicator (`|-`, `|+`, `|2`)
//! are unsupported and rejected loudly rather than silently misread. This
//! shape rule governs `name` and `statement` only; `last-reviewed` is read
//! more loosely (see [`is_reviewed`]) because its only job is
//! distinguishing "has a value" from "null, empty, or absent" — it never
//! needs the block-scalar machinery a multi-ruling statement does.
//!
//! ⛔ A DE-INDENTED CONTINUATION LINE IS A REFUSAL, NEVER A SILENT
//! TRUNCATION (#3495). `decode_block_scalar` used to `break` the instant a
//! continuation line's indentation dropped below the block's own reference
//! indent, with no check on WHY — so one accidentally de-indented ruling
//! silently ended the block right there, dropping every ruling after it,
//! while `collect`/`render` still succeeded and printed a plain item
//! count. Measured on this repo's own corpus during the canon values
//! authoring pass: de-indenting one continuation line of `V-Decomposition`
//! dropped its last two rulings and `puck canon render` exited 0. The fix
//! distinguishes a legitimate end to the block (the next column-0 line is
//! a member of [`FRONTMATTER_KEYS`], a genuine top-level frontmatter key)
//! from anything else (refused as [`FileError::MalformedBlockScalar`],
//! naming the file, the field, and the exact line). A shape-guessing
//! heuristic ("starts with a bare word then a colon") was tried and
//! rejected: canon ruling prose reads `Word: rest of sentence` often
//! enough that the guess would misclassify a genuine de-indented
//! continuation line as a valid key, reproducing the exact defect this
//! exists to close — see [`FRONTMATTER_KEYS`]'s own doc comment for the
//! trade the closed list makes instead.
//!
//! ⛔ DOT-DIRECTORIES ARE NEVER WALKED (#3495). Any subdirectory whose name
//! starts with `.` — `.git`, `.claude`, an agent-memory directory derived
//! from cwd, or any other dotfile-convention directory — is skipped at
//! every depth, never recursed into. A canon-item-shaped filename landing
//! inside one by accident (an agent-memory directory did, once, during a
//! live authoring pass — empty and gitignored that time, so nothing
//! shipped) would otherwise be collected as a canon item and fail the
//! render carrying no frontmatter fence, breaking every future render
//! until removed by hand and naming a file nobody thinks of as canon.

use std::path::{Path, PathBuf};

/// A single canon item, ready to render: its short name (from the
/// frontmatter `name` field, matching the file it came from) and its
/// ruling, copied verbatim from the frontmatter `statement` field. `prefix`
/// is read off the item's own filename at discovery time (`D`, `V`, `P`, or
/// any future tier — never hardcoded); `source_dir` is the directory it was
/// found in, relative to the collection root (`decisions`, `values`,
/// `principles`, ...), used so a rendered section can point back at its own
/// source rather than a single fixed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub name: String,
    pub statement: String,
    pub prefix: String,
    pub source_dir: String,
}

/// One canon item file failed to parse, or has not yet been reviewed. Every
/// variant carries the offending path so a run over many items can name
/// exactly which one, and `field` (where present) distinguishes `name` from
/// `statement` without a doubled set of variants that could name the wrong
/// field in its own message.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("{path}: does not start with a `---` frontmatter fence")]
    NoFrontmatterFence { path: PathBuf },

    #[error("{path}: frontmatter opened with `---` but was never closed")]
    UnclosedFrontmatter { path: PathBuf },

    #[error("{path}: missing required frontmatter key `{field}`")]
    MissingField { path: PathBuf, field: &'static str },

    #[error(
        "{path}: `{field}` is empty, or uses an unsupported value shape — this generator \
         supports a single quoted line, or a bare `{field}: |` block scalar for a multi-line, \
         multi-ruling value. YAML folding (`>`) and chomping/indentation indicators (`|-`, \
         `|+`, `|2`) are not supported"
    )]
    UnsupportedValueShape { path: PathBuf, field: &'static str },

    #[error("{path}: `{field}` has an unbalanced quote — starts or ends with `\"` but not both")]
    UnbalancedQuote { path: PathBuf, field: &'static str },

    #[error(
        "{path}: `{field}` is empty — either quoted as `\"\"`, or a `{field}: |` block scalar with no content lines"
    )]
    EmptyField { path: PathBuf, field: &'static str },

    #[error(
        "{path}: `{field}` block scalar's continuation stops at line {line}, which is \
         indented less than `{field}`'s own first content line and does not match any \
         known top-level frontmatter key. This is either a de-indented continuation line — \
         which would otherwise silently drop the rest of `{field}` — or a genuinely new \
         frontmatter key this generator does not yet recognize (see FRONTMATTER_KEYS in \
         canon-decisions-core). Refusing rather than guessing which"
    )]
    MalformedBlockScalar {
        path: PathBuf,
        field: &'static str,
        line: usize,
    },

    #[error(
        "{path}: not yet reviewed — `last-reviewed` is null, empty, or absent from this \
         file's frontmatter. Peter reviews this item's `statement` and sets \
         `last-reviewed`/`reviewed-by` before it renders; an unreviewed item is refused, \
         never skipped"
    )]
    Unreviewed { path: PathBuf },

    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// [`collect`] failed. Distinct from [`FileError`]: this is about the
/// directory as a whole (unreadable, or nothing in it looked like a canon
/// item) or about the aggregate of every per-file failure inside it — never
/// about one specific file in isolation.
#[derive(Debug, thiserror::Error)]
pub enum CollectError {
    #[error("reading canon directory {dir}: {source}")]
    Io {
        dir: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error(
        "no `<prefix>-<rootname>.md` canon item files found under {dir} — refusing to render \
         an empty rules file"
    )]
    NoDecisions { dir: PathBuf },

    #[error("{n} canon item file(s) failed to parse or have not been reviewed:\n{detail}")]
    Invalid { n: usize, detail: String },
}

/// Collects every canon item under `dir`'s SUBDIRECTORIES — never a file
/// sitting directly in `dir` itself, which is where `canon/`'s own compiled
/// per-tier documents live (see the module doc). Sorted by full path for a
/// deterministic render. Fails loudly rather than silently on every edge
/// case that would otherwise produce an incomplete or wrong rules file: an
/// unreadable directory, zero matching files, or ANY item that fails to
/// parse OR has not yet been reviewed — every failure across the whole tree
/// is collected and reported together (`CollectError::Invalid`), not just
/// the first one, so a review pass can fix every item in one round.
pub fn collect(dir: &Path) -> Result<Vec<Decision>, CollectError> {
    let mut items = find_item_paths(dir)?;
    items.sort();

    if items.is_empty() {
        return Err(CollectError::NoDecisions {
            dir: dir.to_path_buf(),
        });
    }

    let mut decisions = Vec::with_capacity(items.len());
    let mut errors = Vec::new();
    for (path, prefix) in items {
        match parse_canon_item_file(dir, &path, prefix) {
            Ok(decision) => decisions.push(decision),
            Err(err) => errors.push(err),
        }
    }

    if !errors.is_empty() {
        let detail = errors
            .iter()
            .map(|e| format!("  - {e}"))
            .collect::<Vec<_>>()
            .join("\n");
        return Err(CollectError::Invalid {
            n: errors.len(),
            detail,
        });
    }

    Ok(decisions)
}

/// Renders every item into the generated rules file's full text: one
/// do-not-edit header, then one section per prefix (sorted), each section's
/// items in the order `collect` returned them, closed by a footer pointing
/// at THAT section's own source directory — never one global footer, since
/// different prefixes live under different tier directories. Each entry
/// copies its `statement` verbatim — no reformatting beyond the surrounding
/// heading.
#[must_use]
pub fn render(decisions: &[Decision]) -> String {
    let mut out = String::from(HEADER);

    let mut prefixes: Vec<&str> = decisions.iter().map(|d| d.prefix.as_str()).collect();
    prefixes.sort_unstable();
    prefixes.dedup();

    for prefix in prefixes {
        out.push_str("# ");
        out.push_str(prefix);
        out.push_str("\n\n");

        let mut section_source_dir: Option<&str> = None;
        for decision in decisions.iter().filter(|d| d.prefix == prefix) {
            if let Some(dir) = section_source_dir {
                // Every item under one prefix is expected to live in the
                // same tier directory. The footer below names ONE directory
                // for the whole section, so a corpus that ever mixed a
                // prefix across two directories would need this catching
                // eyes, not a silently wrong pointer for half the section.
                debug_assert_eq!(
                    dir,
                    decision.source_dir.as_str(),
                    "prefix `{prefix}` spans more than one source directory"
                );
            } else {
                section_source_dir = Some(decision.source_dir.as_str());
            }

            out.push_str("## ");
            out.push_str(&decision.name);
            out.push_str("\n\n");
            out.push_str(&decision.statement);
            out.push_str("\n\n");
        }

        if let Some(dir) = section_source_dir {
            out.push_str(&section_footer(dir));
            out.push_str("\n\n");
        }
    }

    out
}

const HEADER: &str = "\
# Canon — GENERATED, DO NOT EDIT BY HAND

Rendered by `puck canon render` from every canon item's `statement` field, grouped into a
section per prefix (`D-*` decisions, `V-*` values, `P-*` principles today — nothing here
hardcodes which prefixes exist, so a new tier directory renders with no code change). An
edit made directly to this file is silently overwritten the next time the generator runs —
each item's own source file is the record, not this one.

This is injected recall, not enforcement. Nothing below is checked or gated by any
tool; treat each line as a claim to verify against its source before relying on it,
the same as any other inherited context.

Each entry is an item's name and its ruling, copied verbatim from that item's own
`statement` field. An item that has not yet been reviewed (`last-reviewed` null, empty,
or absent) is refused rather than rendered, not silently skipped.

";

/// The closing note for one rendered section, naming THAT section's own
/// source directory — never a single fixed path, since different prefixes
/// live under different tier directories.
fn section_footer(source_dir: &str) -> String {
    format!(
        "For the reasoning behind any item above, the alternatives considered and its \
         changelog, read that item's own file: `canon/{source_dir}/<name>.md`, in THIS SAME \
         installed plugin — the directory two levels up from wherever `puck` itself is \
         running from (its own `bin/` directory's parent). This rules file loads in every \
         session in every project, so a repo-relative path would only resolve inside \
         the puck source repository; this one resolves wherever the plugin is installed.\n"
    )
}

/// Splits a filename into `(prefix, rootname)` under the discovery pattern:
/// `<prefix>-<rootname>.md`, prefix the text before the FIRST `-`, both
/// halves non-empty. No hardcoded prefix list — any prefix that satisfies
/// this shape is a canon item; `README.md` and `CHANGELOG.md` (no `-` at
/// all), `-Foo.md` (empty prefix) and `D-.md` (empty rootname) are all
/// excluded by this shape check alone, never by naming them.
fn split_canon_filename(name: &str) -> Option<(&str, &str)> {
    let stem = name.strip_suffix(".md")?;
    let (prefix, rootname) = stem.split_once('-')?;
    if prefix.is_empty() || rootname.is_empty() {
        return None;
    }
    Some((prefix, rootname))
}

/// `true` for a directory (or any path) whose file name starts with `.`
/// — `.git`, `.claude`, or any other dotfile-convention directory that is
/// not itself canon and must never be walked (#3495: an agent-memory
/// directory derived from cwd landed under the canon root during a live
/// authoring pass; empty and gitignored that time, but nothing stopped a
/// hyphenated filename inside it from breaking every future render).
fn is_dot_entry(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

/// Every canon-item path found under `dir`'s subdirectories, each paired
/// with the prefix its filename matched — captured once, here, so nothing
/// downstream re-derives it from a path that already proved it exists. A
/// file sitting directly in `dir` is never inspected: see the module doc
/// for why `canon/`'s own root must be excluded, not just its non-matching
/// files. A dot-directory (`.git`, `.claude`, ...) is never recursed into
/// — see the module doc and [`is_dot_entry`].
fn find_item_paths(dir: &Path) -> Result<Vec<(PathBuf, String)>, CollectError> {
    let mut items = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|source| CollectError::Io {
        dir: dir.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| CollectError::Io {
            dir: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() && !is_dot_entry(&path) {
            find_item_paths_recursive(&path, &mut items)?;
        }
    }
    Ok(items)
}

/// Recurses arbitrarily deep under `dir` (already known to be a subdirectory
/// of the collection root, never the root itself) collecting every matching
/// file at any depth. A dot-directory found at any depth is skipped, never
/// recursed into — see [`is_dot_entry`].
fn find_item_paths_recursive(
    dir: &Path,
    out: &mut Vec<(PathBuf, String)>,
) -> Result<(), CollectError> {
    let entries = std::fs::read_dir(dir).map_err(|source| CollectError::Io {
        dir: dir.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| CollectError::Io {
            dir: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            if is_dot_entry(&path) {
                continue;
            }
            find_item_paths_recursive(&path, out)?;
        } else if path.is_file() {
            let prefix = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(split_canon_filename)
                .map(|(prefix, _)| prefix.to_string());
            if let Some(prefix) = prefix {
                out.push((path, prefix));
            }
        }
    }
    Ok(())
}

/// Reads one canon item file's `statement` field verbatim, WITHOUT the
/// `last-reviewed` gate `collect`/`parse_canon_item_file` enforce (#3716,
/// `RECORD-FORMAT.md` R7). An implementation record's clause text is
/// checked against the statement a file actually carries right now,
/// reviewed or not — gating this read on review status would make the
/// record-check tool refuse on every one of this repo's 44 unreviewed
/// items, which is not what R7 asks for. `collect`'s own fail-closed
/// behaviour on an unapproved item is UNCHANGED: this is a new, additional
/// entry point, not a relaxation of the existing one.
pub fn read_statement(path: &Path) -> Result<String, FileError> {
    let body = read_frontmatter_body(path)?;
    extract_scalar(path, &body, "statement")
}

/// Parses one already-matched canon item file: its `name` and `statement`
/// frontmatter fields (verbatim, no summarizing — see the module doc), then
/// its review status (`last-reviewed` must be present and non-null/non-empty
/// — see [`is_reviewed`]). `root` is the directory `collect` was called
/// with, used only to compute `source_dir` relative to it.
fn parse_canon_item_file(root: &Path, path: &Path, prefix: String) -> Result<Decision, FileError> {
    let body = read_frontmatter_body(path)?;
    let name = extract_scalar(path, &body, "name")?;
    let statement = extract_scalar(path, &body, "statement")?;
    if !is_reviewed(&body) {
        return Err(FileError::Unreviewed {
            path: path.to_path_buf(),
        });
    }
    Ok(Decision {
        name,
        statement,
        prefix,
        source_dir: source_dir_relative(root, path),
    })
}

/// `true` once `last-reviewed` names an actual value — anything other than
/// absent, bare YAML `null`, or an empty (possibly quoted-empty) string.
/// Does NOT validate that the value is a well-formed date: the fail-closed
/// guarantee this exists for is "has Peter touched this field at all," not
/// "is this a well-formed date."
fn is_reviewed(body: &[String]) -> bool {
    let Some((_, raw)) = frontmatter_key_line(body, "last-reviewed") else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return false;
    }
    match strip_matching_quotes(trimmed) {
        Some(unquoted) => !unquoted.is_empty(),
        // An unbalanced quote is a value this function cannot read with
        // confidence. Fail closed rather than treat an unparseable value as
        // an approval — this check exists to gate rendering, not to police
        // quoting shape.
        None => false,
    }
}

/// `path`'s parent directory, relative to `root`, rendered with `/`
/// separators regardless of platform — used only so a rendered section's
/// footer can point at the tier directory its items actually came from
/// (`decisions`, `values`, `principles`, ...) rather than a hardcoded one.
fn source_dir_relative(root: &Path, path: &Path) -> String {
    let parent = path.parent().unwrap_or(root);
    let relative = parent.strip_prefix(root).unwrap_or(parent);
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// The frontmatter block's lines, with the opening and closing `---`
/// fences removed. Errors if the file does not open with a bare `---` on
/// its first line, or never closes one.
fn read_frontmatter_body(path: &Path) -> Result<Vec<String>, FileError> {
    let text = std::fs::read_to_string(path).map_err(|source| FileError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return Err(FileError::NoFrontmatterFence {
            path: path.to_path_buf(),
        });
    }
    let mut body = Vec::new();
    for line in lines {
        if line == "---" {
            return Ok(body);
        }
        body.push(line.to_string());
    }
    Err(FileError::UnclosedFrontmatter {
        path: path.to_path_buf(),
    })
}

/// The top-level (column-0) line index and raw text after `<key>:` for the
/// first line that starts with it. A line indented with leading whitespace
/// is a continuation or nested value, never a top-level key, and is
/// skipped by construction — `starts_with` on the untrimmed line only
/// matches a line that begins with the key itself.
fn frontmatter_key_line<'a>(body: &'a [String], key: &str) -> Option<(usize, &'a str)> {
    let prefix = format!("{key}:");
    body.iter().enumerate().find_map(|(idx, line)| {
        line.strip_prefix(prefix.as_str())
            .map(|rest| (idx, rest.trim()))
    })
}

/// Extracts a required scalar field: either a single quoted (or bare) line,
/// or a bare YAML literal block scalar (`{field}: |`) whose de-indented
/// continuation lines are joined with `\n`. Shared between `name` and
/// `statement` so both are held to the same parsing rule rather than two
/// subtly different ones — `name` in practice only ever uses the
/// single-line form, but nothing here assumes that.
fn extract_scalar(path: &Path, body: &[String], field: &'static str) -> Result<String, FileError> {
    let (key_line_idx, head) =
        frontmatter_key_line(body, field).ok_or_else(|| FileError::MissingField {
            path: path.to_path_buf(),
            field,
        })?;

    if head == "|" {
        let content = decode_block_scalar(path, field, body, key_line_idx + 1)?;
        return if content.is_empty() {
            Err(FileError::EmptyField {
                path: path.to_path_buf(),
                field,
            })
        } else {
            Ok(content.join("\n"))
        };
    }

    if head.is_empty() || head.starts_with('|') || head.starts_with('>') {
        return Err(FileError::UnsupportedValueShape {
            path: path.to_path_buf(),
            field,
        });
    }

    let unquoted = strip_matching_quotes(head).ok_or_else(|| FileError::UnbalancedQuote {
        path: path.to_path_buf(),
        field,
    })?;

    if unquoted.is_empty() {
        return Err(FileError::EmptyField {
            path: path.to_path_buf(),
            field,
        });
    }

    Ok(unquoted)
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn leading_spaces(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

/// Every top-level frontmatter key this corpus is known to use, as of
/// #3495 — derived from the real corpus, not guessed:
///
/// ```sh
/// grep -rhoE '^[A-Za-z][A-Za-z0-9_-]*:' plugin-public/canon/{values,principles,decisions} \
///   | sort -u
/// ```
///
/// [`decode_block_scalar`] uses this list for exactly one purpose: telling
/// a legitimate end to a `key: |` block scalar (the next column-0 line is
/// a real frontmatter key) apart from a de-indented continuation line that
/// merely looks like one might. A column-0 line whose key part is NOT on
/// this list is never treated as a valid terminator — it is refused as
/// [`FileError::MalformedBlockScalar`], on purpose.
///
/// The cost of a closed list over a shape guess: a genuinely new
/// frontmatter key added to this corpus must be added here too, or every
/// item that uses it immediately after a `statement: |` block fails to
/// render — refusing loudly, naming the file and the unrecognized line,
/// which is the trade this list is for. The corpus is not one flat
/// schema — `decisions/` alone carries eight keys (`consulted`, `date`,
/// `decision-makers`, `former-id`, `informed`, `seq`, `superseded_by`,
/// `supersedes`) that `values/`/`principles/` never use — so this list is
/// the union across every tier, not a single tier's schema.
const FRONTMATTER_KEYS: &[&str] = &[
    "anchors",
    "consulted",
    "date",
    "decision-makers",
    "former-id",
    "informed",
    "last-modified",
    "last-reviewed",
    "name",
    "reviewed-by",
    "seq",
    "statement",
    "status",
    "superseded_by",
    "supersedes",
    "tier",
    "title",
];

/// `true` if `line`'s key part (the text before its first `:`) is a
/// member of [`FRONTMATTER_KEYS`]. The only basis [`decode_block_scalar`]
/// uses for accepting a column-0 line as a legitimate end to a block
/// scalar, rather than a de-indented continuation line.
fn is_known_frontmatter_key(line: &str) -> bool {
    let Some((key, _rest)) = line.split_once(':') else {
        return false;
    };
    FRONTMATTER_KEYS.contains(&key)
}

/// Decodes a YAML literal block scalar's continuation lines, starting at
/// `body[start..]` (the lines immediately after the `{field}: |` line
/// itself — never indexed directly; iteration starts from a `skip`, so an
/// out-of-range `start` at the very end of `body` just yields nothing).
/// Reference indentation is set by the FIRST non-blank line; a
/// continuation is anything blank (kept as an empty output line) or
/// anything indented at least that far (de-indented and kept). The block
/// ends legitimately in exactly two ways: running out of `body` (EOF), or
/// reaching a column-0 line that is a member of [`FRONTMATTER_KEYS`] (the
/// closing `---` fence itself was already stripped from `body` by
/// [`read_frontmatter_body`], so it never appears here). ANY other drop in
/// indentation — a line indented less than the block's reference but more
/// than zero, or a column-0 line that is not a recognized frontmatter key
/// — is refused as [`FileError::MalformedBlockScalar`] rather than
/// silently ending the block there (#3495; see the module doc and
/// [`FRONTMATTER_KEYS`]'s own doc comment for why a shape guess was
/// rejected in favor of a closed list). Leading and trailing blank output
/// lines are trimmed; an empty return means the block scalar had no
/// content at all. Only the bare `|` form is decoded here — the caller is
/// responsible for having already rejected `>` and any chomping/
/// indentation indicator before reaching this function.
fn decode_block_scalar(
    path: &Path,
    field: &'static str,
    body: &[String],
    start: usize,
) -> Result<Vec<String>, FileError> {
    let mut reference_indent: Option<usize> = None;
    let mut lines = Vec::new();

    for (idx, line) in body.iter().enumerate().skip(start) {
        if is_blank(line) {
            lines.push(String::new());
            continue;
        }

        let indent = leading_spaces(line);

        if indent == 0 {
            if is_known_frontmatter_key(line) {
                // A genuine top-level frontmatter key: the block ends
                // here, legitimately, whether or not any content was
                // collected yet.
                break;
            }
            return Err(FileError::MalformedBlockScalar {
                path: path.to_path_buf(),
                field,
                // `body[0]` is the file's second line — its first line
                // (the opening `---` fence) was already consumed by
                // `read_frontmatter_body` before `body` was built.
                line: idx + 2,
            });
        }

        let reference = *reference_indent.get_or_insert(indent);
        if indent < reference {
            // Indented, but less than the block's own reference indent —
            // never a valid top-level key (those are always at column
            // 0), so this can only be a de-indented continuation line.
            return Err(FileError::MalformedBlockScalar {
                path: path.to_path_buf(),
                field,
                line: idx + 2,
            });
        }

        lines.push(line.chars().skip(reference).collect());
    }

    while lines.first().is_some_and(String::is_empty) {
        lines.remove(0);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    Ok(lines)
}

/// Strips a MATCHING pair of double quotes (outer whitespace is the
/// caller's job — `frontmatter_raw_value` already trims). `None` on an
/// unbalanced quote — starts with `"` but does not end with one, ends with
/// one but does not start with one, or is exactly one `"` character — so
/// the caller can turn that into a loud error instead of a silent partial
/// strip. No escape handling: this reads a flat, single-line scalar, the
/// same convention `scripts/check-frontmatter.py` already uses for this
/// file format.
fn strip_matching_quotes(value: &str) -> Option<String> {
    match (value.starts_with('"'), value.ends_with('"')) {
        (true, true) => value
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .map(str::to_string),
        (false, false) => Some(value.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CollectError, Decision, FileError, collect, read_statement, render, split_canon_filename,
        strip_matching_quotes,
    };
    use std::path::Path;

    // ─── strip_matching_quotes: pure-function edge cases ───

    #[test]
    fn strips_a_balanced_pair() {
        assert_eq!(
            strip_matching_quotes("\"a project is a repo\""),
            Some("a project is a repo".to_string())
        );
    }

    #[test]
    fn passes_through_an_unquoted_value() {
        assert_eq!(
            strip_matching_quotes("a project is a repo"),
            Some("a project is a repo".to_string())
        );
    }

    #[test]
    fn refuses_a_leading_quote_with_no_trailing_one() {
        assert_eq!(strip_matching_quotes("\"a project is a repo"), None);
    }

    #[test]
    fn refuses_a_trailing_quote_with_no_leading_one() {
        assert_eq!(strip_matching_quotes("a project is a repo\""), None);
    }

    #[test]
    fn refuses_a_single_stray_quote_character() {
        assert_eq!(strip_matching_quotes("\""), None);
    }

    #[test]
    fn strips_a_pair_around_an_otherwise_empty_value() {
        assert_eq!(strip_matching_quotes("\"\""), Some(String::new()));
    }

    // ─── split_canon_filename: the discovery pattern's own edge cases ───

    #[test]
    fn splits_a_simple_prefix_and_rootname() {
        assert_eq!(
            split_canon_filename("D-ProjectIsARepo.md"),
            Some(("D", "ProjectIsARepo"))
        );
    }

    /// The exact real-corpus collision this pattern has to tolerate: a
    /// multi-word, lowercase prefix. Discovery does not special-case single
    /// uppercase letters.
    #[test]
    fn splits_on_the_first_hyphen_only() {
        assert_eq!(
            split_canon_filename("architecture-principles.md"),
            Some(("architecture", "principles"))
        );
    }

    #[test]
    fn refuses_readme() {
        assert_eq!(split_canon_filename("README.md"), None);
    }

    #[test]
    fn refuses_changelog() {
        assert_eq!(split_canon_filename("CHANGELOG.md"), None);
    }

    #[test]
    fn refuses_an_empty_prefix() {
        assert_eq!(split_canon_filename("-Foo.md"), None);
    }

    #[test]
    fn refuses_an_empty_rootname() {
        assert_eq!(split_canon_filename("D-.md"), None);
    }

    // ─── collect(): fixture-driven, through the production entry point ───

    /// Writes a fixture at `root/relative_path`, creating any intermediate
    /// directories `relative_path` implies — lets a test express its own
    /// tier layout (`"decisions/D-First.md"`) inline at the call site.
    fn write(root: &Path, relative_path: &str, body: &str) {
        let full = root.join(relative_path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).expect("fixture parent dirs must be creatable");
        }
        std::fs::write(full, body).expect("fixture write must succeed");
    }

    /// Builds a minimal, valid canon-item fixture body. `last_reviewed`
    /// mirrors the real corpus's two live shapes: `Some(date)` for an
    /// approved item, `None` for `last-reviewed: null` (the shape 44 of the
    /// 45 real matching items currently carry).
    fn item_body(name: &str, statement: &str, last_reviewed: Option<&str>) -> String {
        let review = match last_reviewed {
            Some(date) => format!("last-reviewed: \"{date}\"\nreviewed-by: \"Peter Manahan\"\n"),
            None => "last-reviewed: null\nreviewed-by: null\n".to_string(),
        };
        format!(
            "---\nname: \"{name}\"\nstatus: \"accepted\"\nstatement: \"{statement}\"\n{review}---\n\n# {name}\n"
        )
    }

    #[test]
    fn collects_and_renders_two_decisions_in_filename_order() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-Second.md",
            &item_body("D-Second", "The second ruling.", Some("2026-08-20")),
        );
        write(
            dir.path(),
            "decisions/D-First.md",
            &item_body("D-First", "The first ruling.", Some("2026-08-20")),
        );
        // A non-matching file in the same tier directory must be ignored.
        write(dir.path(), "decisions/README.md", "not a canon item");

        let decisions = collect(dir.path()).expect("collect must succeed on a valid fixture set");
        assert_eq!(
            decisions,
            vec![
                Decision {
                    name: "D-First".to_string(),
                    statement: "The first ruling.".to_string(),
                    prefix: "D".to_string(),
                    source_dir: "decisions".to_string(),
                },
                Decision {
                    name: "D-Second".to_string(),
                    statement: "The second ruling.".to_string(),
                    prefix: "D".to_string(),
                    source_dir: "decisions".to_string(),
                },
            ]
        );

        let rendered = render(&decisions);
        assert!(rendered.starts_with("# Canon — GENERATED, DO NOT EDIT BY HAND"));
        assert!(rendered.contains("\n# D\n\n## D-First"));
        assert!(rendered.contains("The first ruling."));
        assert!(rendered.contains("## D-Second"));
        assert!(rendered.contains("The second ruling."));
        // The pointer resolves from wherever the plugin is installed, not
        // from a puck-plugin-repo-relative path this rules file's other
        // installs (every other project) could never satisfy.
        assert!(rendered.contains("canon/decisions/<name>.md"));
        assert!(rendered.contains("THIS SAME"));
        assert!(!rendered.contains("plugin-public/"));
        // Recall, not enforcement, must be stated in the agent's own words.
        assert!(rendered.contains("not enforcement"));
    }

    /// No length bound, deliberately (see the module doc). A long,
    /// multi-sentence statement must survive verbatim, not just a short one.
    #[test]
    fn a_long_multi_sentence_statement_survives_verbatim() {
        let dir = tempfile::tempdir().expect("tempdir");
        let long_statement = "First ruling. Second ruling. Third ruling. Fourth ruling. \
             Fifth ruling, spelled out in full because trimming it would have dropped one \
             of the five.";
        write(
            dir.path(),
            "decisions/D-Long.md",
            &item_body("D-Long", long_statement, Some("2026-08-20")),
        );

        let decisions = collect(dir.path()).expect("a long statement must not be rejected");
        assert_eq!(decisions[0].statement, long_statement);
    }

    #[test]
    fn refuses_an_empty_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = collect(dir.path()).expect_err("an empty directory must be refused");
        assert!(matches!(err, CollectError::NoDecisions { .. }));
    }

    #[test]
    fn refuses_a_missing_directory() {
        let missing = Path::new("/nonexistent/does-not-exist-3398");
        let err = collect(missing).expect_err("a missing directory must be refused");
        assert!(matches!(err, CollectError::Io { .. }));
    }

    /// The correction that closes the exact gap discovered while building
    /// this: `canon/`'s own root holds compiled per-tier documents
    /// (`architecture-principles.md`, `architecture-values.md`,
    /// `constraint-edges.md`) that match the `<prefix>-<rootname>.md`
    /// pattern but carry no frontmatter at all. If the walk ever reached a
    /// file sitting directly in the passed root, this would be a permanent,
    /// silent failure on every future render.
    #[test]
    fn refuses_a_prefixed_file_sitting_directly_at_the_canon_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "architecture-principles.md",
            "# Architecture Principles\n\nNot a canon item — no frontmatter at all.\n",
        );
        write(
            dir.path(),
            "decisions/D-Real.md",
            &item_body("D-Real", "A real ruling.", Some("2026-08-20")),
        );

        let decisions = collect(dir.path())
            .expect("a root-level file matching the pattern must be skipped, not collected");
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].name, "D-Real");
    }

    #[test]
    fn a_decision_missing_its_statement_field_is_a_loud_named_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-NoStatement.md",
            "---\nname: \"D-NoStatement\"\nstatus: \"accepted\"\nlast-reviewed: \"2026-08-20\"\n\
             reviewed-by: \"Peter Manahan\"\n---\n\n# D-NoStatement\n",
        );

        let err = collect(dir.path()).expect_err("a missing statement field must be refused");
        let CollectError::Invalid { n, detail } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert_eq!(n, 1);
        assert!(detail.contains("D-NoStatement.md"));
        assert!(detail.contains("statement"));
    }

    #[test]
    fn a_decision_missing_its_name_field_is_a_loud_named_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-NoName.md",
            "---\nstatus: \"accepted\"\nstatement: \"a ruling\"\nlast-reviewed: \"2026-08-20\"\n\
             reviewed-by: \"Peter Manahan\"\n---\n\n# D-NoName\n",
        );

        let err = collect(dir.path()).expect_err("a missing name field must be refused");
        let CollectError::Invalid { n, detail } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert_eq!(n, 1);
        assert!(detail.contains("D-NoName.md"));
        assert!(detail.contains("name"));
    }

    /// The exact shape the length-bound reversal was about: a statement
    /// that has to carry several distinct rulings, not one sentence
    /// trimmed to fit. `statement: |` is the escape hatch — cramming this
    /// onto one quoted line is exactly what produced the dropped-ruling
    /// defect that reversed the cap.
    #[test]
    fn a_block_scalar_statement_carries_every_ruling_as_its_own_line() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-FiveRulings.md",
            "---\nname: \"D-FiveRulings\"\nstatement: |\n  First ruling.\n  Second ruling.\n  \
             Third ruling.\n  Fourth ruling.\n  Fifth ruling.\nlast-reviewed: \"2026-08-20\"\n\
             reviewed-by: \"Peter Manahan\"\n---\n\n# D-FiveRulings\n",
        );

        let decisions = collect(dir.path()).expect("a bare `|` block scalar must be accepted");
        assert_eq!(
            decisions[0].statement,
            "First ruling.\nSecond ruling.\nThird ruling.\nFourth ruling.\nFifth ruling."
        );
    }

    #[test]
    fn a_block_scalar_statement_with_no_content_lines_is_an_empty_field_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-EmptyBlock.md",
            "---\nname: \"D-EmptyBlock\"\nstatement: |\nstatus: \"accepted\"\n---\n\n# D-EmptyBlock\n",
        );

        let err = collect(dir.path()).expect_err("an empty block scalar must be refused");
        let CollectError::Invalid { detail, .. } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert!(detail.contains("D-EmptyBlock.md"));
        assert!(detail.contains("no content lines"));
    }

    /// #3495 — THE SEEDED VIOLATION, keyed to this parser's own line
    /// extractor, not to any YAML notion of validity (the trap DaVinci hit
    /// first: a YAML-shaped violation proves nothing about a parser that
    /// isn't YAML). The fixture below is exactly the mechanism measured on
    /// the shipping generator: a `statement: |` block whose reference
    /// indent is 2 spaces, with ONE mid-block continuation line
    /// de-indented all the way to column 0. Before #3495's fix,
    /// `decode_block_scalar` treated that line's zero indentation as an
    /// unconditional block end and silently dropped it AND every ruling
    /// physically after it, while `collect`/`render` still succeeded.
    ///
    /// The fixture is written as a left-flushed raw string rather than
    /// this file's usual `\n`-joined literal: the whole point under test
    /// is leading-whitespace shape, and indenting the fixture to match
    /// the surrounding Rust code would silently change what it tests.
    #[test]
    fn a_deindented_continuation_line_is_refused_naming_the_file_and_line() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "values/V-Fixture.md",
            r#"---
name: "V-Fixture"
statement: |
  First ruling about the mechanism.
  Second ruling about the constraint.
Third ruling that sits between the other four.
  Fourth ruling that would have been dropped without the fix.
  Fifth ruling that would also have been dropped without the fix.
last-reviewed: "2026-08-20"
reviewed-by: "Peter Manahan"
---

# V-Fixture
"#,
        );

        let err = collect(dir.path()).expect_err("a de-indented continuation line must refuse");
        let CollectError::Invalid { n, detail } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert_eq!(n, 1);
        assert!(detail.contains("V-Fixture.md"));
        assert!(detail.contains("statement"));
        // Line 6 in the fixture above (1-indexed, counting the opening
        // `---` as line 1): the de-indented "Third ruling" line itself —
        // pinned literally so an off-by-one in the `idx + 2` fence-offset
        // arithmetic is caught, not just "some error happened".
        assert!(
            detail.contains("line 6"),
            "expected the error to name line 6, got: {detail}"
        );
    }

    /// The byte-identical twin of the test above, differing ONLY in the
    /// one line's indentation (2 spaces instead of 0) — the positive
    /// control this repo's `puck-check-covers-the-claim` discipline
    /// requires for a refusal-on-a-violation test: proof the refusal
    /// above is actually keyed to the de-indentation, not to some other
    /// property of the fixture. Asserts on the RENDERED OUTPUT, not a
    /// parse status (#3495's own stated trap): every ruling, INCLUDING
    /// the two that sat after the fixed line and would have been
    /// silently dropped by the pre-fix parser, must appear verbatim.
    #[test]
    fn the_same_statement_correctly_indented_renders_every_ruling_after_the_fixed_line() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "values/V-Fixture.md",
            r#"---
name: "V-Fixture"
statement: |
  First ruling about the mechanism.
  Second ruling about the constraint.
  Third ruling that sits between the other four.
  Fourth ruling that would have been dropped without the fix.
  Fifth ruling that would also have been dropped without the fix.
last-reviewed: "2026-08-20"
reviewed-by: "Peter Manahan"
---

# V-Fixture
"#,
        );

        let decisions = collect(dir.path()).expect("a properly indented block scalar must collect");
        assert_eq!(
            decisions[0].statement,
            "First ruling about the mechanism.\nSecond ruling about the constraint.\nThird \
             ruling that sits between the other four.\nFourth ruling that would have been \
             dropped without the fix.\nFifth ruling that would also have been dropped \
             without the fix."
        );

        let rendered = render(&decisions);
        assert!(rendered.contains("Fourth ruling that would have been dropped without the fix."));
        assert!(
            rendered.contains("Fifth ruling that would also have been dropped without the fix.")
        );
    }

    /// The OTHER de-indentation shape #3495's fix has to cover: a
    /// continuation line indented LESS than the block's own reference
    /// indent but still greater than zero — never a valid top-level key
    /// (those are always at column 0), so this must always refuse, with
    /// no ambiguity and no need for `FRONTMATTER_KEYS` at all.
    #[test]
    fn a_partially_deindented_continuation_line_is_also_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "principles/P-Fixture.md",
            r#"---
name: "P-Fixture"
statement: |
    First ruling with a four-space reference indent.
  Second ruling de-indented to two spaces, not zero.
    Third ruling that would have been dropped without the fix.
last-reviewed: "2026-08-20"
reviewed-by: "Peter Manahan"
---

# P-Fixture
"#,
        );

        let err =
            collect(dir.path()).expect_err("a partially de-indented continuation must refuse");
        let CollectError::Invalid { n, detail } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert_eq!(n, 1);
        assert!(detail.contains("P-Fixture.md"));
        assert!(
            detail.contains("line 5"),
            "expected the error to name line 5, got: {detail}"
        );
    }

    /// #3495, related sighting: the collector must never walk a
    /// dot-directory — `.git`, `.claude`, an agent-memory directory
    /// derived from cwd, or any other dotfile-convention directory. This
    /// exercises `find_item_paths`'s own skip: the dot-directory sits
    /// directly under the collection root. The planted file inside it has
    /// no frontmatter fence at all, so if the skip regresses, `collect`
    /// fails naming a file nobody thinks of as canon instead of quietly
    /// succeeding — the fixture is a positive control on the skip, not
    /// just an absence.
    #[test]
    fn a_dot_directory_directly_under_the_root_is_never_walked() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            ".claude/agent-memory/puck-Forge/D-Ghost.md",
            "not a canon item — no frontmatter fence at all\n",
        );
        write(
            dir.path(),
            "decisions/D-Real.md",
            &item_body("D-Real", "A real ruling.", Some("2026-08-20")),
        );

        let decisions = collect(dir.path())
            .expect("a dot-directory under the root must be skipped, not walked");
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].name, "D-Real");
    }

    /// The other call site: a dot-directory found while already
    /// recursing (`find_item_paths_recursive`), nested a level below the
    /// collection root. Same positive-control shape as the test above.
    #[test]
    fn a_dot_directory_nested_below_a_tier_directory_is_never_walked() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/.stray/D-Ghost.md",
            "not a canon item — no frontmatter fence at all\n",
        );
        write(
            dir.path(),
            "decisions/D-Real.md",
            &item_body("D-Real", "A real ruling.", Some("2026-08-20")),
        );

        let decisions =
            collect(dir.path()).expect("a nested dot-directory must be skipped, not walked");
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].name, "D-Real");
    }

    /// Folding (`>`) and chomping/indentation indicators (`|-`, `|+`,
    /// `|2`) are deliberately unsupported — only the bare `|` form is
    /// decoded. This must still fail loudly, never silently misread.
    #[test]
    fn a_folded_block_scalar_is_an_unsupported_shape_not_silently_misread() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-Folded.md",
            "---\nname: \"D-Folded\"\nstatement: >\n  a folded ruling\n---\n\n# D-Folded\n",
        );

        let err = collect(dir.path()).expect_err("a folded block scalar must be refused");
        let CollectError::Invalid { detail, .. } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert!(detail.contains("D-Folded.md"));
        assert!(detail.contains("unsupported value shape"));
    }

    #[test]
    fn an_unbalanced_quote_in_the_statement_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-BadQuote.md",
            "---\nname: \"D-BadQuote\"\nstatement: \"an unterminated ruling\n---\n\n# D-BadQuote\n",
        );

        let err = collect(dir.path()).expect_err("an unbalanced quote must be refused");
        let CollectError::Invalid { detail, .. } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert!(detail.contains("D-BadQuote.md"));
        assert!(detail.contains("unbalanced quote"));
    }

    #[test]
    fn all_violations_across_a_directory_are_collected_in_one_run() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-First.md",
            "---\nname: \"D-First\"\nstatus: \"accepted\"\n---\n\n# D-First\n",
        );
        write(
            dir.path(),
            "decisions/D-Second.md",
            "---\nname: \"D-Second\"\nstatus: \"accepted\"\n---\n\n# D-Second\n",
        );

        let err = collect(dir.path()).expect_err("both fixtures are missing `statement`");
        let CollectError::Invalid { n, detail } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert_eq!(
            n, 2,
            "one run must report both violations, not stop at the first"
        );
        assert!(detail.contains("D-First.md"));
        assert!(detail.contains("D-Second.md"));
    }

    /// Fail-closed core test (#3403): `last-reviewed: null` is the shape 44
    /// of the 45 real matching items carry right now, and it must refuse,
    /// naming the file, not skip it.
    #[test]
    fn an_item_with_last_reviewed_null_is_refused_by_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "values/V-Unreviewed.md",
            &item_body("V-Unreviewed", "An unapproved ruling.", None),
        );

        let err = collect(dir.path()).expect_err("last-reviewed: null must be refused");
        let CollectError::Invalid { n, detail } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert_eq!(n, 1);
        assert!(detail.contains("V-Unreviewed.md"));
        assert!(detail.contains("not yet reviewed"));
    }

    /// Positive control for the test above (`puck-check-covers-the-claim`'s
    /// positive-control-on-a-zero discipline): the IDENTICAL fixture,
    /// differing only in `last-reviewed` carrying a real value, must
    /// render — proving the refusal above is actually keyed on review
    /// status, not on some other property of the fixture.
    #[test]
    fn the_same_item_renders_once_last_reviewed_is_set() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "values/V-Unreviewed.md",
            &item_body("V-Unreviewed", "An unapproved ruling.", Some("2026-08-27")),
        );

        let decisions =
            collect(dir.path()).expect("an item with a real last-reviewed value must render");
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].name, "V-Unreviewed");
    }

    #[test]
    fn an_item_with_no_last_reviewed_key_at_all_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "principles/P-NoKey.md",
            "---\nname: \"P-NoKey\"\nstatement: \"a ruling\"\n---\n\n# P-NoKey\n",
        );

        let err = collect(dir.path()).expect_err("an absent last-reviewed key must be refused");
        let CollectError::Invalid { detail, .. } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert!(detail.contains("P-NoKey.md"));
        assert!(detail.contains("not yet reviewed"));
    }

    #[test]
    fn an_item_with_an_empty_last_reviewed_value_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "principles/P-EmptyReview.md",
            "---\nname: \"P-EmptyReview\"\nstatement: \"a ruling\"\nlast-reviewed: \"\"\n\
             ---\n\n# P-EmptyReview\n",
        );

        let err = collect(dir.path()).expect_err("an empty last-reviewed value must be refused");
        let CollectError::Invalid { detail, .. } = err else {
            panic!("expected CollectError::Invalid, got {err:?}");
        };
        assert!(detail.contains("P-EmptyReview.md"));
        assert!(detail.contains("not yet reviewed"));
    }

    /// Proves discovery and grouping read the corpus rather than a
    /// hardcoded D/V/P list: an invented tier, an invented prefix, and a
    /// directory name with no relationship to that prefix letter. Also
    /// proves sections sort by prefix and each carries its own directory
    /// pointer.
    #[test]
    fn render_groups_by_prefix_alphabetically_with_a_directory_specific_footer_per_section() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "decisions/D-Only.md",
            &item_body("D-Only", "A decision ruling.", Some("2026-08-20")),
        );
        write(
            dir.path(),
            "widgets/Q-Only.md",
            &item_body("Q-Only", "A widget ruling.", Some("2026-08-20")),
        );

        let decisions = collect(dir.path()).expect("both invented tiers must collect");
        let rendered = render(&decisions);

        let d_pos = rendered.find("\n# D\n\n").expect("a D section heading");
        let q_pos = rendered.find("\n# Q\n\n").expect("a Q section heading");
        assert!(d_pos < q_pos, "D section must render before Q");
        assert!(rendered.contains("\n# D\n\n## D-Only"));
        assert!(rendered.contains("\n# Q\n\n## Q-Only"));
        assert!(rendered.contains("canon/decisions/<name>.md"));
        assert!(rendered.contains("canon/widgets/<name>.md"));
    }

    // ─── read_statement: the R7 ungated reader (#3716) ───

    #[test]
    fn read_statement_returns_the_statement_of_an_unreviewed_item() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "principles/P-Unreviewed.md",
            &item_body("P-Unreviewed", "An unreviewed ruling.", None),
        );

        let statement = read_statement(&dir.path().join("principles/P-Unreviewed.md"))
            .expect("read_statement must not gate on last-reviewed");
        assert_eq!(statement, "An unreviewed ruling.");

        // `collect`'s own fail-closed behaviour is unchanged by this new
        // entry point: the same file still refuses under the gated path.
        let err = collect(dir.path()).expect_err("collect must still refuse the unreviewed item");
        assert!(matches!(err, CollectError::Invalid { .. }));
    }

    #[test]
    fn read_statement_still_refuses_a_missing_statement_field() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            "principles/P-NoStatement.md",
            "---\nname: \"P-NoStatement\"\n---\n\n# P-NoStatement\n",
        );

        let err = read_statement(&dir.path().join("principles/P-NoStatement.md"))
            .expect_err("a missing statement field must still be refused");
        assert!(matches!(
            err,
            FileError::MissingField {
                field: "statement",
                ..
            }
        ));
    }

    #[test]
    fn file_error_display_names_the_field_it_actually_failed_on() {
        // A regression guard for the shared `field`-parameterized variants:
        // a `name` failure must say `name`, never a copy-pasted `statement`.
        let err = FileError::MissingField {
            path: Path::new("D-Example.md").to_path_buf(),
            field: "name",
        };
        assert_eq!(
            err.to_string(),
            "D-Example.md: missing required frontmatter key `name`"
        );
    }
}
