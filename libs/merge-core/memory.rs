//! The agent-memory carry's library half, from
//! `docs/specs/2026-09-17-agent-memory-carry.md`: R30's population, R21's
//! check, and the two pieces the writer (`cmd/puck/memory_carry.rs`) and the
//! check must agree on — R7's sidecar name and "already carried" predicate,
//! and R21's line normaliser. One definition of each lives here, so the
//! writer cannot add a sidecar the check does not recognise (`P-CheckCoversTheClaim`:
//! the check is keyed on what the carry read).
//!
//! **Population (R30):** the entries under `<wt>/.claude/agent-memory/` that
//! are neither a directory nor a link, are not in the worktree's index, and
//! that git reports ignored by any source it honours (the global excludes
//! file included). A tracked or untracked-but-not-ignored memory file is
//! R45's, with no special case in either direction (puck-merge R48).
//! "Ignored" is [`crate::content::library_ignored`], the predicate R45's walk
//! skips on, fed the trunk's `.gitignore` in the no-commit case (H1), so the
//! two populations cannot diverge. A link is left out and named. An entry in
//! the set that is not a regular file is exit 3, refused from `lstat` alone
//! before anything is read or written (L1).
//!
//! **Check (R21):** passes a file when its bytes equal the primary store's
//! file at the same relative path, or a `.carried-*` sidecar there holds them
//! (R7); a `MEMORY.md` passes when every non-blank line of it is among the
//! primary's, after [`normalise_line`]. Otherwise the file is uncarried and
//! the caller picks the error: exit 1 `memory-uncarried` when the carry wrote
//! nothing, exit 4 `memory-harvest-failed` when it did. Recovery output is the
//! manual `cp` line only: one `carry:` line per file. The key is `carry:` and
//! never `recover:` because exit 1 asserts the tool changed nothing (R37,
//! R44), and a `recover:` line would claim a change it did not make.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

pub use crate::carried::MemoryCarried;
use crate::carried::issue_memory_carried;
use crate::cleanup::DeleteReceipt;
use crate::content::{MEMORY_STORE, cannot_evaluate, feed_committed_policy, library_ignored};
use crate::error::{MergeError, op_err};
use crate::support::shell_quote_path;

/// The file name whose lines are merged rather than copied or sidecarred (R6).
pub const INDEX_FILE: &str = "MEMORY.md";

/// R21's line normaliser: trailing whitespace removed. One function, used by
/// R6's append and R21's check, so a line the writer treats as present is a
/// line the check treats as present.
#[must_use]
pub fn normalise_line(line: &str) -> &str {
    line.trim_end()
}

/// The non-blank normalised lines of an index, in order. A line that is empty
/// once normalised is blank (R6).
pub fn index_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(normalise_line).filter(|l| !l.is_empty())
}

/// Whether `relative` (or a bare file name) names an index file, at any depth.
#[must_use]
pub fn is_index_file(relative: &str) -> bool {
    Path::new(relative)
        .file_name()
        .is_some_and(|name| name == INDEX_FILE)
}

/// R30's set, and the links it leaves out, with what it was computed from: the
/// worktree root and the no-commit policy tree. Only [`population`] makes one,
/// and the check copies both into its proof (R35), so no caller can assemble
/// an empty population to make the check pass.
///
/// ```no_run
/// use merge_core::memory::{self, Population};
/// fn check(primary: &std::path::Path, key: &str, pop: &Population) {
///     memory::check(primary, key, pop);
/// }
/// ```
///
/// ```compile_fail
/// use merge_core::memory::{self, Population};
/// fn check(primary: &std::path::Path, key: &str, pop: &Population) {
///     memory::check(primary, key, &Population { worktree: std::path::PathBuf::new(), policy: None, files: Vec::new(), skipped_symlinks: Vec::new() });
/// }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct Population {
    /// The worktree root the walk read.
    worktree: PathBuf,
    /// The no-commit policy tree the ignore question was fed, if any.
    policy: Option<git2::Oid>,
    /// Worktree-relative paths (`.claude/agent-memory/x/n.md`), in ascending
    /// order compared component by component, each component by its bytes —
    /// the order of a depth-first walk that sorts each directory's entries by
    /// name. R6's classification, R31's writes and the report's written paths
    /// all follow it.
    files: Vec<String>,
    /// Worktree-relative paths of the links left out, in walk order. A link
    /// at `.claude` or `.claude/agent-memory` ends the walk there.
    skipped_symlinks: Vec<String>,
}

impl Population {
    /// The files the carry carries and the check checks, in R30's order.
    #[must_use]
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// The links left out of the set, named on `memory: skipped symlink` lines.
    #[must_use]
    pub fn skipped_symlinks(&self) -> &[String] {
        &self.skipped_symlinks
    }
}

/// One entry the walk met that is neither a directory nor a link.
struct Leaf {
    relative: String,
    regular: bool,
}

/// R30: whether a name cannot be printed on one report line — it holds a
/// control character (`char::is_control`: U+0000 to U+001F, U+007F to U+009F)
/// or is not valid UTF-8.
#[must_use]
pub fn is_unprintable_name(name: &OsStr) -> bool {
    name.to_str()
        .is_none_or(|valid| valid.chars().any(char::is_control))
}

/// R30's escaping of a path's bytes for a refusal's first line: a control
/// character becomes `\x` and its code point as two lowercase hex digits, a
/// byte outside any valid UTF-8 sequence becomes `\x` and the byte, a `\`
/// becomes `\\`, and every other character is unchanged. No raw control byte
/// reaches the line, so a name cannot forge another one.
#[must_use]
pub fn escape_path(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                c if c.is_control() => out.push_str(&format!("\\x{:02x}", u32::from(c))),
                c => out.push(c),
            }
        }
        for byte in chunk.invalid() {
            out.push_str(&format!("\\x{byte:02x}"));
        }
    }
    out
}

/// Every non-directory, non-link entry under `<root>/<rel>`, by `lstat`,
/// depth first with each directory's entries sorted by name, compared as bytes
/// so a name that is not UTF-8 still has a place. Links are collected apart
/// and never followed. A name that cannot be printed on a report line (R30)
/// refuses here, at the first such entry in that order — file, directory or
/// link — before any entry is classified.
fn walk(
    root: &Path,
    rel: &str,
    leaves: &mut Vec<Leaf>,
    links: &mut Vec<String>,
) -> Result<(), MergeError> {
    let reader = std::fs::read_dir(root.join(rel))
        .map_err(|e| cannot_evaluate(rel, format!("directory cannot be opened: {e}")))?;
    let mut entries = Vec::new();
    for entry in reader {
        let entry =
            entry.map_err(|e| cannot_evaluate(rel, format!("directory cannot be read: {e}")))?;
        entries.push((entry.file_name(), entry));
    }
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    for (name, entry) in entries {
        if is_unprintable_name(&name) {
            let mut path = rel.as_bytes().to_vec();
            path.push(b'/');
            path.extend_from_slice(name.as_bytes());
            return Err(cannot_evaluate(
                escape_path(&path),
                "its name holds a control character or is not valid UTF-8",
            ));
        }
        let child = format!("{rel}/{}", name.to_string_lossy());
        let kind = entry.file_type().map_err(|e| {
            cannot_evaluate(
                escape_path(child.as_bytes()),
                format!("cannot lstat it: {e}"),
            )
        })?;
        if kind.is_symlink() {
            links.push(child);
        } else if kind.is_dir() {
            walk(root, &child, leaves, links)?;
        } else {
            leaves.push(Leaf {
                relative: child,
                regular: kind.is_file(),
            });
        }
    }
    Ok(())
}

/// R30: the files the carry will carry and the check will check — one set,
/// computed from the worktree alone. `policy` is R47's no-commit case: the
/// primary repository and the trunk's tree, whose root `.gitignore` is fed to
/// the library in memory so it answers as the content walk does (H1).
///
/// # Errors
///
/// Exit 3 [`MergeError::OperationalFailure`] naming the worktree-relative
/// path for an entry in the set that is not a regular file, a name that is not
/// UTF-8, or anything that cannot be listed, opened or asked about.
pub fn population(
    worktree: &Path,
    policy: Option<(&git2::Repository, git2::Oid)>,
) -> Result<Population, MergeError> {
    let mut population = Population {
        worktree: worktree.to_path_buf(),
        policy: policy.map(|(_repo, tree)| tree),
        files: Vec::new(),
        skipped_symlinks: Vec::new(),
    };

    // lstat every component of the store's path: a link anywhere on it would
    // walk somewhere the worktree does not own.
    let mut here = worktree.to_path_buf();
    let mut shown = String::new();
    for part in MEMORY_STORE.split('/') {
        here.push(part);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(part);
        match std::fs::symlink_metadata(&here) {
            Ok(md) if md.file_type().is_symlink() => {
                population.skipped_symlinks.push(shown);
                return Ok(population);
            }
            Ok(md) if md.is_dir() => {}
            Ok(_) => return Ok(population),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(population),
            Err(e) => {
                return Err(cannot_evaluate(
                    &shown,
                    format!("the agent-memory store cannot be read: {e}"),
                ));
            }
        }
    }

    let wt_repo = git2::Repository::open(worktree).map_err(op_err(format!(
        "opening the worktree at {}",
        worktree.display()
    )))?;
    if let Some((repo, policy_tree)) = policy {
        feed_committed_policy(repo, policy_tree, &wt_repo)?;
    }
    let index = wt_repo
        .index()
        .map_err(op_err("reading the worktree's index"))?;

    let mut leaves = Vec::new();
    walk(
        worktree,
        MEMORY_STORE,
        &mut leaves,
        &mut population.skipped_symlinks,
    )?;
    for leaf in leaves {
        // Tracked content travels through git: the index is asked first,
        // because the ignore predicate does not consult it, so a tracked
        // file matching an ignore pattern would otherwise be taken.
        if index.get_path(Path::new(&leaf.relative), 0).is_some() {
            continue;
        }
        if !library_ignored(&wt_repo, &leaf.relative)? {
            continue;
        }
        if !leaf.regular {
            return Err(cannot_evaluate(
                &leaf.relative,
                "not a regular file (a FIFO, socket or device in the agent-memory store)",
            ));
        }
        population.files.push(leaf.relative);
    }
    Ok(population)
}

/// One ignored store file the primary store does not hold.
#[derive(Debug, Clone)]
pub struct UncarriedFile {
    /// Relative to the worktree root, e.g. `.claude/agent-memory/x/note.md`.
    pub relative: String,
    /// The file in the worktree.
    pub source: PathBuf,
    /// Where `cp` should put it in the primary store: the primary's own path
    /// when it holds no copy, a `.carried-` sidecar when it holds a different
    /// one (a bare `cp` would overwrite the primary's version).
    pub destination: PathBuf,
    /// The destination's directory, when the primary store lacks it.
    pub make_directory: Option<PathBuf>,
}

impl UncarriedFile {
    /// The manual recovery command — pinned form, one line per file:
    /// `[mkdir -p <dir> && ]cp <source> <destination>`, paths quoted per R32.
    #[must_use]
    pub fn carry_command(&self) -> String {
        let cp = format!(
            "cp {} {}",
            shell_quote_path(&self.source),
            shell_quote_path(&self.destination)
        );
        match &self.make_directory {
            Some(dir) => format!("mkdir -p {} && {cp}", shell_quote_path(dir)),
            None => cp,
        }
    }
}

/// `(stem, extension-with-dot)` of a file name, the carry spec's R7 split.
#[must_use]
pub fn split_name(name: &str) -> (String, String) {
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .to_string();
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map_or_else(String::new, |e| format!(".{e}"));
    (stem, ext)
}

/// R7's sidecar file name for `name`: `<stem>.carried-<key><ext>`, and for
/// `n >= 2` `<stem>.carried-<key>-<n><ext>`. The writer and the printed
/// recovery line both build the name here.
#[must_use]
pub fn sidecar_file_name(name: &str, key: &str, n: u32) -> String {
    let (stem, ext) = split_name(name);
    if n <= 1 {
        format!("{stem}.carried-{key}{ext}")
    } else {
        format!("{stem}.carried-{key}-{n}{ext}")
    }
}

/// R7: whether a `.carried-` sidecar of `name` in `dir` holds exactly `bytes`.
/// The writer (to write nothing) and the check (to pass the file) both ask
/// this function.
///
/// # Errors
///
/// Exit 3 when the directory exists and cannot be read.
pub fn sidecar_matches(dir: &Path, name: &str, bytes: &[u8]) -> Result<bool, MergeError> {
    let (stem, ext) = split_name(name);
    let prefix = format!("{stem}.carried-");
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(cannot_evaluate(
                dir.display(),
                format!("the primary store directory cannot be read: {e}"),
            ));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|e| {
            cannot_evaluate(
                dir.display(),
                format!("the primary store directory cannot be read: {e}"),
            )
        })?;
        let file_name = entry.file_name();
        let Some(candidate) = file_name.to_str() else {
            continue;
        };
        let keyed = candidate
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix(ext.as_str()));
        if keyed.is_none_or(str::is_empty) {
            continue;
        }
        // A non-regular candidate (a FIFO would block the read) is no proof.
        if std::fs::symlink_metadata(entry.path()).is_ok_and(|m| m.is_file())
            && std::fs::read(entry.path()).is_ok_and(|b| b == bytes)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A store entry whose bytes are read must be a regular file: `fs::read` on a
/// FIFO blocks forever and on a symlink reads its target, so anything else is
/// exit 3 naming the entry, before any read (L1; R45 (b)'s closed table
/// treats a shape it cannot classify the same way).
fn require_regular(path: &Path, shown: &impl std::fmt::Display) -> Result<(), MergeError> {
    let md = std::fs::symlink_metadata(path)
        .map_err(|e| cannot_evaluate(shown, format!("cannot lstat it: {e}")))?;
    if md.is_file() {
        Ok(())
    } else {
        Err(cannot_evaluate(
            shown,
            "not a regular file (a FIFO, socket, device or symlink in the agent-memory store)",
        ))
    }
}

/// The first sidecar name in `dir` that does not exist, for the printed
/// recovery line, so the command never overwrites a sidecar holding other
/// bytes (L2). A name that appears between this check and the `cp` is the
/// residual; the line stays a plain `cp`.
fn free_sidecar(dir: &Path, name: &str, key: &str) -> PathBuf {
    let first = dir.join(sidecar_file_name(name, key, 1));
    if std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    (2_u32..)
        .map(|n| dir.join(sidecar_file_name(name, key, n)))
        .find(|p| std::fs::symlink_metadata(p).is_err())
        .unwrap_or(first)
}

/// Whether every non-blank normalised line of `worktree_bytes` is among the
/// primary's (R21's `MEMORY.md` rule).
fn index_covered(
    worktree_bytes: &[u8],
    primary_bytes: &[u8],
    shown: &str,
) -> Result<bool, MergeError> {
    fn utf8<'a>(bytes: &'a [u8], shown: &str) -> Result<&'a str, MergeError> {
        std::str::from_utf8(bytes)
            .map_err(|_source| cannot_evaluate(shown, "an index file is not valid UTF-8"))
    }
    let wanted = utf8(worktree_bytes, shown)?;
    let held: std::collections::HashSet<&str> = index_lines(utf8(primary_bytes, shown)?).collect();
    Ok(index_lines(wanted).all(|line| held.contains(line)))
}

/// What R21's check found: the proof R35 requires of every removal when the
/// whole population passed (an empty one included), otherwise the files the
/// primary store does not hold.
#[derive(Debug)]
pub enum Checked {
    /// Every file passed.
    Carried(MemoryCarried),
    /// The files that failed, in the population's order.
    Uncarried(Vec<UncarriedFile>),
}

/// R35: the proof for a branch that has no worktree, so no store to carry.
/// `None` when the receipt names a worktree: that removal needs the check's
/// proof for that worktree, never this one.
#[must_use]
pub fn no_worktree_proof(receipt: &DeleteReceipt) -> Option<MemoryCarried> {
    match receipt.worktree() {
        Some(_) => None,
        None => Some(issue_memory_carried(PathBuf::new(), None, None)),
    }
}

/// R21: checks every file of the population against the primary store. `key`
/// is the sidecar key a recovery line uses (the worktree directory's name).
/// The proof binds `primary`, the population's worktree and its policy.
///
/// # Errors
///
/// Exit 3 [`MergeError::OperationalFailure`] for any file the check cannot
/// read or that is not a regular file; the caller decides whether that is
/// exit 3 or, when the carry already wrote, exit 4.
pub fn check(primary: &Path, key: &str, population: &Population) -> Result<Checked, MergeError> {
    let uncarried = find_uncarried(primary, &population.worktree, key, &population.files)?;
    if uncarried.is_empty() {
        Ok(Checked::Carried(issue_memory_carried(
            primary.to_path_buf(),
            Some(population.worktree.clone()),
            population.policy,
        )))
    } else {
        Ok(Checked::Uncarried(uncarried))
    }
}

fn find_uncarried(
    primary: &Path,
    worktree: &Path,
    key: &str,
    files: &[String],
) -> Result<Vec<UncarriedFile>, MergeError> {
    let mut uncarried = Vec::new();
    for rel in files {
        let source = worktree.join(rel);
        require_regular(&source, rel)?;
        let bytes = std::fs::read(&source)
            .map_err(|e| cannot_evaluate(rel, format!("unreadable store file: {e}")))?;
        let primary_file = primary.join(rel);
        let primary_bytes = match std::fs::symlink_metadata(&primary_file) {
            Ok(_) => {
                require_regular(&primary_file, &primary_file.display())?;
                let held = std::fs::read(&primary_file).map_err(|e| {
                    cannot_evaluate(
                        primary_file.display(),
                        format!("the primary store file cannot be read: {e}"),
                    )
                })?;
                Some(held)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                return Err(cannot_evaluate(
                    primary_file.display(),
                    format!("the primary store file cannot be read: {e}"),
                ));
            }
        };
        let dir = primary_file
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let name = primary_file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let index = is_index_file(rel);
        if let Some(held) = &primary_bytes {
            if *held == bytes {
                continue;
            }
            if index && index_covered(&bytes, held, rel)? {
                continue;
            }
        }
        if !index && sidecar_matches(&dir, &name, &bytes)? {
            continue;
        }
        let (destination, make_directory) = if primary_bytes.is_some() {
            (free_sidecar(&dir, &name, key), None)
        } else {
            let missing = !dir.exists();
            (primary_file.clone(), missing.then(|| dir.clone()))
        };
        uncarried.push(UncarriedFile {
            relative: rel.clone(),
            source,
            destination,
            make_directory,
        });
    }
    Ok(uncarried)
}

/// The first line of both uncarried errors: how many files and which.
#[must_use]
pub fn uncarried_summary(worktree: &Path, files: &[UncarriedFile]) -> String {
    let names = files
        .iter()
        .map(|f| f.relative.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{}: {} ignored agent-memory file(s) are not carried to the primary store: {names}",
        worktree.display(),
        files.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{git, isolate};

    #[test]
    fn name_split_is_the_carry_specs_basename_and_extension() {
        assert_eq!(
            split_name("note.md"),
            ("note".to_string(), ".md".to_string())
        );
        assert_eq!(split_name("MEMORY"), ("MEMORY".to_string(), String::new()));
        assert_eq!(
            split_name("a.tar.gz"),
            ("a.tar".to_string(), ".gz".to_string())
        );
    }

    #[test]
    fn the_sidecar_name_numbers_the_key_from_two() {
        assert_eq!(sidecar_file_name("t.md", "k", 1), "t.carried-k.md");
        assert_eq!(sidecar_file_name("t.md", "k", 2), "t.carried-k-2.md");
        assert_eq!(
            sidecar_file_name("MEMORY.md", "k", 3),
            "MEMORY.carried-k-3.md"
        );
    }

    #[test]
    fn the_carry_line_quotes_paths_and_makes_a_missing_directory() {
        let f = UncarriedFile {
            relative: ".claude/agent-memory/x/note.md".into(),
            source: "/wt a/.claude/agent-memory/x/note.md".into(),
            destination: "/repo/.claude/agent-memory/x/note.md".into(),
            make_directory: Some("/repo/.claude/agent-memory/x".into()),
        };
        assert_eq!(
            f.carry_command(),
            "mkdir -p /repo/.claude/agent-memory/x && cp '/wt a/.claude/agent-memory/x/note.md' /repo/.claude/agent-memory/x/note.md"
        );
    }

    /// A repository whose committed `.gitignore` ignores `.claude/`, with the
    /// given store files written (never added), and no other file.
    fn ignored_store(files: &[&str]) -> tempfile::TempDir {
        let bodies: Vec<(&str, String)> =
            files.iter().map(|rel| (*rel, format!("{rel}\n"))).collect();
        ignored_store_with(&bodies)
    }

    /// [`ignored_store`] with each file's bytes given.
    fn ignored_store_with(files: &[(&str, String)]) -> tempfile::TempDir {
        isolate();
        let dir = tempfile::TempDir::new().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(dir.path().join(".gitignore"), ".claude/\n").unwrap();
        git(dir.path(), &["add", ".gitignore"]);
        git(dir.path(), &["commit", "-q", "-m", "init #1"]);
        for (rel, body) in files {
            let path = dir.path().join(MEMORY_STORE).join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        dir
    }

    /// R30, order criterion — the ignored files `y/c.md`, `x-y/a.md` and
    /// `x/b.md` come back as `x/b.md`, `x-y/a.md`, `y/c.md`. A sort on the
    /// whole path string would put `x-y/a.md` first, because `-` sorts before
    /// `/`.
    #[test]
    fn r30_the_population_is_ordered_component_by_component() {
        let dir = ignored_store(&["y/c.md", "x-y/a.md", "x/b.md"]);
        let population = population(dir.path(), None).unwrap();
        assert_eq!(
            population.files(),
            [
                ".claude/agent-memory/x/b.md".to_string(),
                ".claude/agent-memory/x-y/a.md".to_string(),
                ".claude/agent-memory/y/c.md".to_string(),
            ]
        );
        assert!(population.skipped_symlinks().is_empty());
    }

    /// R30 — a tracked store file is not in the set, even though an ignore
    /// pattern matches it (the index is asked first).
    #[test]
    fn r30_a_tracked_file_matching_an_ignore_pattern_is_not_in_the_population() {
        let dir = ignored_store(&["x/tracked.md", "x/loose.md"]);
        git(
            dir.path(),
            &["add", "-f", ".claude/agent-memory/x/tracked.md"],
        );
        let population = population(dir.path(), None).unwrap();
        assert_eq!(
            population.files(),
            [".claude/agent-memory/x/loose.md".to_string()]
        );
    }

    /// R30 — a link below the store is named and left out, and not followed.
    #[test]
    fn r30_a_link_is_skipped_named_and_not_followed() {
        let dir = ignored_store(&["x/n.md"]);
        std::os::unix::fs::symlink("n.md", dir.path().join(MEMORY_STORE).join("x").join("l.md"))
            .unwrap();
        let population = population(dir.path(), None).unwrap();
        assert_eq!(
            population.files(),
            [".claude/agent-memory/x/n.md".to_string()]
        );
        assert_eq!(
            population.skipped_symlinks(),
            [".claude/agent-memory/x/l.md".to_string()]
        );
    }

    /// R30 — a link at the store root ends the walk there and is named.
    #[test]
    fn r30_a_linked_store_root_is_named_and_nothing_is_walked() {
        let dir = ignored_store(&[]);
        let outside = tempfile::TempDir::new().unwrap();
        std::fs::write(outside.path().join("n.md"), "n\n").unwrap();
        std::fs::create_dir_all(dir.path().join(".claude")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(MEMORY_STORE)).unwrap();
        let population = population(dir.path(), None).unwrap();
        assert!(population.files().is_empty());
        assert_eq!(population.skipped_symlinks(), [MEMORY_STORE.to_string()]);
    }

    /// R30 — a FIFO in the set is exit 3 naming its worktree-relative path on
    /// the error's first line, before any file is read.
    #[test]
    fn r30_a_fifo_in_the_set_is_exit_3_naming_it() {
        let dir = ignored_store(&["x/n.md"]);
        let fifo = dir.path().join(MEMORY_STORE).join("x").join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success(), "inconclusive: mkfifo failed");
        let err = population(dir.path(), None).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert_eq!(err.reason_id(), "operational-failure");
        let first = err.stderr_line();
        let first = first.lines().next().unwrap();
        assert!(first.contains(".claude/agent-memory/x/pipe"), "{first}");
    }

    /// R30 — no name is reserved in the store: a note that looks like a
    /// temporary file of an earlier design is an ordinary note, and so is one
    /// under a `.puck-carry-tmp` directory of the store.
    #[test]
    fn r30_no_name_is_reserved_in_the_store() {
        let dir = ignored_store(&[
            "x/n.md",
            "x/.n.md.puck-carry-tmp-1-0",
            ".puck-carry-tmp/1-0",
        ]);
        let population = population(dir.path(), None).unwrap();
        assert_eq!(
            population.files(),
            [
                ".claude/agent-memory/.puck-carry-tmp/1-0".to_string(),
                ".claude/agent-memory/x/.n.md.puck-carry-tmp-1-0".to_string(),
                ".claude/agent-memory/x/n.md".to_string(),
            ]
        );
    }

    /// R30, name criterion — a file named `a<ESC>b.md` is exit 3 naming
    /// `a\x1bb.md`, and the line holds no ESC byte; a symlink named
    /// `l<LF>m` does the same and leaves the error on one line.
    #[test]
    fn r30_a_control_character_in_a_name_is_exit_3_naming_it_escaped() {
        let dir = ignored_store(&["x/n.md", "x/a\u{1b}b.md"]);
        let err = population(dir.path(), None).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        let text = err.stderr_line();
        assert!(text.contains(".claude/agent-memory/x/a\\x1bb.md"), "{text}");
        assert!(!text.contains('\u{1b}'), "{text:?}");

        let linked = ignored_store(&["x/n.md"]);
        std::os::unix::fs::symlink(
            "n.md",
            linked.path().join(MEMORY_STORE).join("x").join("l\nm"),
        )
        .unwrap();
        let err = population(linked.path(), None).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        let text = err.stderr_line();
        assert_eq!(text.lines().count(), 1, "{text:?}");
        assert!(text.contains(".claude/agent-memory/x/l\\x0am"), "{text}");
    }

    /// R30, unit — a name that is not UTF-8 cannot be created on APFS, so the
    /// escape and the predicate are tested on bytes.
    #[test]
    fn r30_the_escape_and_the_name_predicate_handle_bytes_that_are_not_utf_8() {
        assert_eq!(
            escape_path(b".claude/agent-memory/x/a\xffb"),
            ".claude/agent-memory/x/a\\xffb"
        );
        assert_eq!(escape_path(b"a\\b"), "a\\\\b");
        assert_eq!(escape_path("café.md".as_bytes()), "café.md");
        assert_eq!(escape_path(b"a\x1bb\x7f\xc2\x85"), "a\\x1bb\\x7f\\x85");
        assert!(is_unprintable_name(OsStr::from_bytes(b"a\xffb")));
        assert!(is_unprintable_name(OsStr::new("a\nb")));
        assert!(is_unprintable_name(OsStr::new("a\u{85}b")));
        assert!(!is_unprintable_name(OsStr::new("café.md")));
    }

    fn primary_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        for (rel, body) in files {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        dir
    }

    /// An ignored worktree store holding the given files with the given bytes.
    fn worktree_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let bodies: Vec<(&str, String)> = files
            .iter()
            .map(|(rel, body)| {
                let store_rel = rel.strip_prefix(".claude/agent-memory/").unwrap_or(rel);
                (store_rel, (*body).to_string())
            })
            .collect();
        ignored_store_with(&bodies)
    }

    /// Runs R21's check on `wt`'s population against `primary`, returning the
    /// files that failed (empty when a proof came back). The population must
    /// hold a file: over an empty one the check passes by construction, so a
    /// "passes" half would say nothing about the comparison it names.
    fn uncarried(primary: &Path, wt: &Path) -> Vec<UncarriedFile> {
        let population = population(wt, None).unwrap();
        assert!(
            !population.files().is_empty(),
            "the fixture's population is empty, so a pass is vacuous"
        );
        match check(primary, "k", &population).unwrap() {
            Checked::Carried(_) => Vec::new(),
            Checked::Uncarried(files) => files,
        }
    }

    const INDEX: &str = ".claude/agent-memory/x/MEMORY.md";

    /// R21, unit — a worktree `MEMORY.md` holding `a` and `b` with one trailing
    /// space passes against a primary holding `a` and `b`.
    #[test]
    fn r21_an_index_passes_by_line_containment_after_normalising() {
        let wt = worktree_with(&[(INDEX, "a\nb \n")]);
        let primary = primary_with(&[(INDEX, "a\nb\n")]);
        let failed = uncarried(primary.path(), wt.path());
        assert!(failed.is_empty(), "{failed:?}");

        // The trailing space on the primary's side instead: a check that
        // normalised only the worktree's lines would fail this one.
        let wt = worktree_with(&[(INDEX, "a\nb\n")]);
        let primary = primary_with(&[(INDEX, "a\nb \n")]);
        let failed = uncarried(primary.path(), wt.path());
        assert!(failed.is_empty(), "{failed:?}");
    }

    /// R21, unit — a worktree `MEMORY.md` holding `a` and `b` against a primary
    /// holding `a` fails, naming `MEMORY.md`. Blank worktree lines are never
    /// required.
    #[test]
    fn r21_an_index_missing_a_line_fails_naming_the_index() {
        let wt = worktree_with(&[(INDEX, "a\n\nb\n")]);
        let primary = primary_with(&[(INDEX, "a\n")]);
        let failed = uncarried(primary.path(), wt.path());
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert_eq!(failed[0].relative, INDEX);
        assert!(failed[0].carry_command().contains("MEMORY"));

        // Blank lines alone are never required.
        let wt_blank = worktree_with(&[(INDEX, "a\n\n  \n")]);
        let failed = uncarried(primary.path(), wt_blank.path());
        assert!(failed.is_empty(), "{failed:?}");
    }

    /// R21 — a plain file passes on byte identity or on any-key sidecar
    /// (R7), and fails on a differing copy.
    #[test]
    fn r21_a_note_passes_by_identity_or_sidecar_and_fails_on_a_differing_copy() {
        let rel = ".claude/agent-memory/x/t.md";
        let wt = worktree_with(&[(rel, "x\n")]);
        let same = primary_with(&[(rel, "x\n")]);
        assert!(uncarried(same.path(), wt.path()).is_empty());
        let carried = primary_with(&[
            (rel, "y\n"),
            (".claude/agent-memory/x/t.carried-other.md", "x\n"),
        ]);
        assert!(uncarried(carried.path(), wt.path()).is_empty());
        let differs = primary_with(&[(rel, "y\n")]);
        let failed = uncarried(differs.path(), wt.path());
        assert_eq!(failed.len(), 1);
        assert!(failed[0].carry_command().contains("t.carried-k.md"));
        let absent = primary_with(&[]);
        let failed = uncarried(absent.path(), wt.path());
        assert_eq!(failed.len(), 1);
        assert!(failed[0].carry_command().starts_with("mkdir -p "));
    }

    /// R35, unit — the check over a population holding one file with no
    /// primary copy returns no proof, and returns that file as uncarried; over
    /// an empty population it returns a proof that records the worktree and the
    /// primary it was given and no policy.
    #[test]
    fn r35_the_check_returns_a_proof_only_when_every_file_passes() {
        let wt = worktree_with(&[(INDEX, "a\n")]);
        let primary = primary_with(&[]);
        let pop = population(wt.path(), None).unwrap();
        match check(primary.path(), "k", &pop).unwrap() {
            Checked::Carried(proof) => panic!("a proof for an uncarried file: {proof:?}"),
            Checked::Uncarried(files) => {
                assert_eq!(files.len(), 1, "{files:?}");
                assert_eq!(files[0].relative, INDEX);
            }
        }

        let empty = ignored_store(&[]);
        let pop = population(empty.path(), None).unwrap();
        assert!(pop.files().is_empty());
        let Checked::Carried(proof) = check(primary.path(), "k", &pop).unwrap() else {
            panic!("an empty population must pass");
        };
        assert_eq!(proof.worktree(), Some(empty.path()));
        assert_eq!(proof.primary(), primary.path());
        assert_eq!(proof.policy(), None);
    }

    /// The fenced examples in the doc comment above `pub struct <item>`, as
    /// (info string, lines).
    fn doc_examples(source: &str, item: &str) -> Vec<(String, Vec<String>)> {
        let lines: Vec<&str> = source.lines().collect();
        let header = format!("pub struct {item} ");
        let at = lines
            .iter()
            .position(|l| l.starts_with(&header))
            .unwrap_or_else(|| panic!("no `{header}` line"));
        let mut start = at;
        while start > 0
            && (lines[start - 1].starts_with("///") || lines[start - 1].starts_with("#["))
        {
            start -= 1;
        }
        let mut examples = Vec::new();
        let mut open: Option<(String, Vec<String>)> = None;
        for line in &lines[start..at] {
            let Some(doc) = line.strip_prefix("///") else {
                continue;
            };
            let doc = doc.strip_prefix(' ').unwrap_or(doc);
            match (&mut open, doc.strip_prefix("```")) {
                (Some(_), Some(_)) => examples.extend(open.take()),
                (None, Some(info)) => open = Some((info.to_string(), Vec::new())),
                (Some((_, body)), None) => body.push(doc.to_string()),
                (None, None) => {}
            }
        }
        examples
    }

    /// R35 — each `compile_fail` example is its item's `no_run` example with
    /// exactly one line changed, so the failure is tied to that edit
    /// (stable rustdoc does not check a `compile_fail` example's error code).
    #[test]
    fn r35_each_compile_fail_example_is_its_baseline_with_one_line_changed() {
        for (source, item, failing) in [
            (include_str!("carried.rs"), "MemoryCarried", 7),
            (include_str!("memory.rs"), "Population", 1),
        ] {
            let examples = doc_examples(source, item);
            let baselines: Vec<_> = examples
                .iter()
                .filter(|(info, _)| info == "no_run")
                .collect();
            assert_eq!(baselines.len(), 1, "{item}: exactly one no_run example");
            let baseline = &baselines[0].1;
            let fails: Vec<_> = examples
                .iter()
                .filter(|(info, _)| info == "compile_fail")
                .collect();
            assert_eq!(fails.len(), failing, "{item}: compile_fail example count");
            for (_, body) in fails {
                assert_eq!(body.len(), baseline.len(), "{item}: line count");
                let changed = body.iter().zip(baseline).filter(|(a, b)| a != b).count();
                assert_eq!(changed, 1, "{item}: lines changed from the baseline");
            }
        }
    }

    /// `source`'s lines with the comment lines dropped, as the spec's
    /// `grep -v '^ *//'` does.
    fn code_lines(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter(|line| !line.trim_start_matches(' ').starts_with("//"))
            .collect()
    }

    /// Lines of `lines` with `needle` after a return arrow, as
    /// `grep -E -- '-> .*<needle>'` counts them. The arrow is assembled here so
    /// this test's own source holds no such line.
    fn arrow_returns(lines: &[&str], needle: &str) -> usize {
        let arrow = concat!("-", "> ");
        lines
            .iter()
            .filter(|line| {
                line.split_once(arrow)
                    .is_some_and(|(_, after)| after.contains(needle))
            })
            .count()
    }

    /// R35, the construction criteria §7 runs as greps, run here so `just ci`
    /// gates them: `MemoryCarried` has one struct expression, no `Self`, no
    /// trait impl and one return site; `issue_memory_carried` has its
    /// declaration and two calls in `libs/merge-core`; `Population` has one
    /// return site. The needles are assembled from parts so this test's source
    /// is not one of the lines it counts. The positive control is each count
    /// being the exact non-zero the spec names where the spec names one.
    #[test]
    fn r35_the_proofs_construction_sites_are_counted() {
        let carried = code_lines(include_str!("carried.rs"));
        let word_self = carried
            .iter()
            .filter(|line| {
                line.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|w| w == concat!("Se", "lf"))
            })
            .count();
        assert_eq!(word_self, 0, "`Self` in carried.rs");

        let impls_for = carried
            .iter()
            .filter(|line| line.starts_with("impl") && line.contains(" for "))
            .count();
        assert_eq!(impls_for, 0, "`impl … for` in carried.rs");

        let literal = concat!("MemoryCarried", " {");
        let declarations = ["struct", "impl", "for", concat!("-", ">")];
        let struct_expressions = carried
            .iter()
            .filter(|line| line.contains(literal))
            .filter(|line| {
                !declarations
                    .iter()
                    .any(|prefix| line.contains(&format!("{prefix} {literal}")))
            })
            .count();
        assert_eq!(struct_expressions, 1, "MemoryCarried struct expressions");

        assert_eq!(
            arrow_returns(&carried, "MemoryCarried"),
            1,
            "return sites naming MemoryCarried in carried.rs"
        );
        let memory = code_lines(include_str!("memory.rs"));
        assert_eq!(
            arrow_returns(&memory, "Population"),
            1,
            "return sites naming Population in memory.rs"
        );

        let call = concat!("issue_memory_carried", "(");
        let mut sites = 0;
        for entry in std::fs::read_dir(env!("CARGO_MANIFEST_DIR")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ext| ext == "rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                sites += code_lines(&source)
                    .iter()
                    .filter(|line| line.contains(call))
                    .count();
            }
        }
        assert_eq!(
            sites, 3,
            "the declaration in carried.rs and two calls in memory.rs"
        );
    }
}
