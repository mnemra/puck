//! The agent-memory carry (`docs/specs/2026-09-17-agent-memory-carry.md`
//! R29): ignored memory files a worktree holds are copied into the primary
//! checkout's store before the worktree is removed, by one operation,
//! [`carry`], that `puck home delete` and `puck merge delete-branch` /
//! `delete-worktree` all run.
//!
//! The read side is `merge_core::memory`: R30's population and R21's check
//! are defined there once, so the carry cannot write a file the check does not
//! read. This module is the write side, in three separately callable steps
//! (R31) so a test can interpose a write between any two:
//!
//! 1. [`classify`] — each population file against the primary's store (R6),
//!    returning the planned writes. Nothing is written.
//! 2. [`apply`] — the writes. Every one is exclusive-create or append-only, so
//!    no byte another writer put in the store between steps 1 and 2 is
//!    replaced (the lost-update race, G5). A placement that meets
//!    `AlreadyExists` is classified again against the bytes now there.
//! 3. [`check`] — R21, over the same population.
//!
//! A destination link or a non-regular destination file is a planned refusal
//! ([`Action::Refuse`]), raised by [`apply`] when its turn comes, so files
//! before it are still carried and the refusal names what was written.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use git2::Repository;
use merge_core::MergeError;
use merge_core::memory::{self, Checked, MemoryCarried, Population};
use upstream_core::lock::{self, LockError};

const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
/// R31: the carry's temporary directory, beside the store and not inside it,
/// so no note's name can reach R34's sweep.
pub(crate) const TMP_REL: &str = ".claude/.puck-carry-tmp";
/// R31: names tried for one temporary file before the carry gives up; a taken
/// name is a crashed run's leftover, which the next run's sweep clears.
const TMP_NAMES_TRIED: u32 = 3;
/// R8: the carry's own text, never `LockError`'s Display (it names the docs
/// cache).
const LOCK_HELD: &str = "the agent-memory store lock is held by another carry";
/// How many times a placement that meets `AlreadyExists` is classified again
/// before the carry gives up; a destination that appears and vanishes this
/// often is not a race, it is something else writing the store.
const RECLASSIFY_LIMIT: u32 = 8;

/// What the carry did (R29's report). The three counts and the written paths
/// are §6.2's.
#[derive(Debug, Default)]
pub(crate) struct Harvest {
    /// How many files R30's population held.
    pub(crate) population: usize,
    pub(crate) copied: usize,
    pub(crate) merged: usize,
    pub(crate) conflicts: usize,
    /// Worktree-relative paths of the links R30 left out.
    pub(crate) skipped_symlinks: Vec<String>,
    /// Every path the carry created or appended to, in the order it did so:
    /// directories before the files below them, and a temporary file whose
    /// removal failed last.
    pub(crate) written: Vec<PathBuf>,
    /// R34: stale temporary files the sweep removed.
    pub(crate) swept: usize,
    /// R34: the sweep's failures, each already a `memory: could not remove`
    /// line.
    pub(crate) sweep_failures: Vec<String>,
    /// R34: the counter in the next temporary file's name. Starts at 0 in each
    /// run, and goes up by one for each name tried.
    pub(crate) next_tmp: u64,
}

/// What the operation returns: the report, and R35's proof that R21's check
/// passed, which the removal step requires.
#[derive(Debug)]
pub(crate) struct Carried {
    pub(crate) report: Harvest,
    pub(crate) proof: MemoryCarried,
}

impl Harvest {
    /// §6.2's lines: one per skipped link, the counts line, then R34's sweep
    /// lines when they apply. `puck home delete` prints these every time.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .skipped_symlinks
            .iter()
            .map(|path| format!("memory: skipped symlink {path}"))
            .collect();
        lines.push(format!(
            "memory: {} copied, {} merged, {} conflicts",
            self.copied, self.merged, self.conflicts
        ));
        if self.swept > 0 {
            lines.push(format!(
                "memory: removed {} stale carry temporary file(s)",
                self.swept
            ));
        }
        lines.extend(self.sweep_failures.iter().cloned());
        lines
    }

    /// The merge verbs' lines (puck-merge R48): the counts line and the sweep
    /// lines only when the population was non-empty, so a worktree with no
    /// ignored memory prints nothing it did not print before. A skipped link
    /// is named regardless, because R30 has every caller name it.
    pub(crate) fn merge_verb_lines(&self) -> Vec<String> {
        if self.population > 0 {
            return self.lines();
        }
        self.skipped_symlinks
            .iter()
            .map(|path| format!("memory: skipped symlink {path}"))
            .collect()
    }
}

/// What the primary store needs for one population file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Byte-identical, already carried (R7), or an index with no line to add.
    Nothing,
    /// Absent from the primary: placed at its own path.
    Copy,
    /// A `MEMORY.md` lacking these lines (normalised, de-duplicated, in
    /// worktree order): appended.
    Append(Vec<String>),
    /// Differs from the primary's: placed beside it as an R7 sidecar.
    Sidecar,
    /// Cannot be carried (a destination link, a non-regular destination, an
    /// unreadable file): refused when [`apply`] reaches it.
    Refuse(String),
}

/// One population file, its bytes as classified, and what to do with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Planned {
    /// Worktree-relative, e.g. `.claude/agent-memory/x/n.md`.
    pub(crate) rel: String,
    bytes: Vec<u8>,
    pub(crate) action: Action,
}

/// The three paths and the key every step needs.
pub(crate) struct Ctx<'a> {
    /// The primary checkout's working directory.
    pub(crate) primary: &'a Path,
    /// The worktree about to be removed.
    pub(crate) worktree: &'a Path,
    /// The sidecar key: the worktree directory's basename (R29).
    pub(crate) key: &'a str,
}

fn at(path: &Path, err: &dyn std::fmt::Display) -> String {
    format!("{}: {err}", path.display())
}

/// The sidecar key for a worktree: its directory's basename — the home name
/// for a home, `agent-<id>` for an isolated agent (R29).
fn key_of(worktree: &Path) -> String {
    worktree
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

// ─── step 1: classify (R6) ───────────────────────────────────────────────────

/// The first path on the way from `base` down `rel` that is a symlink, by
/// `lstat` on every prefix. A prefix that does not exist ends the search: what
/// is not there cannot be a link.
fn first_symlink(base: &Path, rel: &Path) -> io::Result<Option<PathBuf>> {
    let mut here = base.to_path_buf();
    for part in rel.components() {
        here.push(part);
        match fs::symlink_metadata(&here) {
            Ok(meta) if meta.file_type().is_symlink() => return Ok(Some(here)),
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        }
    }
    Ok(None)
}

fn relative_to(path: &Path, base: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// A link on the destination side REFUSES the carry rather than skipping the
/// file: the file was chosen to be carried, and the removal that follows would
/// destroy the only copy while the run exited 0 (lead decision, `#3902`
/// activity 7308). The source-side skip stays: a link there is not content the
/// worktree owns.
fn blocked(link: &Path, primary: &Path, rel: &str) -> String {
    format!(
        "{}: a symlink blocks carrying {rel}; nothing was removed",
        relative_to(link, primary)
    )
}

/// R6 for one file whose bytes are `bytes`: absent is copied, identical is
/// left, `MEMORY.md` gains the lines it lacks, a file already held under R7 is
/// left, anything else is written beside the primary's as a sidecar. Every
/// lstat of the destination comes before any read of it, so a FIFO is refused,
/// never blocked on.
fn decide(primary: &Path, rel: &str, bytes: &[u8]) -> Action {
    let dest = primary.join(rel);
    let below = dest
        .parent()
        .and_then(|dir| dir.strip_prefix(primary).ok())
        .unwrap_or_else(|| Path::new(""));
    match first_symlink(primary, below) {
        Err(err) => return Action::Refuse(at(&dest, &err)),
        Ok(Some(link)) => return Action::Refuse(blocked(&link, primary, rel)),
        Ok(None) => {}
    }
    let held = match fs::symlink_metadata(&dest) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Action::Refuse(blocked(&dest, primary, rel));
        }
        Ok(meta) if !meta.is_file() => {
            return Action::Refuse(at(&dest, &"the destination is not a regular file"));
        }
        Ok(_) => match fs::read(&dest) {
            Ok(held) => held,
            Err(err) => return Action::Refuse(at(&dest, &err)),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Action::Copy,
        Err(err) => return Action::Refuse(at(&dest, &err)),
    };
    if held == bytes {
        return Action::Nothing;
    }
    if memory::is_index_file(rel) {
        return decide_index(&dest, &held, bytes);
    }
    let dir = dest.parent().unwrap_or(primary);
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match memory::sidecar_matches(dir, &name, bytes) {
        Ok(true) => Action::Nothing,
        Ok(false) => Action::Sidecar,
        Err(err) => Action::Refuse(err.to_string()),
    }
}

/// `MEMORY.md`: each non-blank worktree line whose normalised form is not
/// among the primary's is appended, in worktree order, once, as its normalised
/// form (R6).
fn decide_index(dest: &Path, held: &[u8], bytes: &[u8]) -> Action {
    let (Ok(held), Ok(wanted)) = (std::str::from_utf8(held), std::str::from_utf8(bytes)) else {
        return Action::Refuse(at(dest, &"an index file is not valid UTF-8"));
    };
    let mut seen: HashSet<&str> = memory::index_lines(held).collect();
    let add: Vec<String> = memory::index_lines(wanted)
        .filter(|line| seen.insert(line))
        .map(str::to_string)
        .collect();
    if add.is_empty() {
        Action::Nothing
    } else {
        Action::Append(add)
    }
}

/// Step 1. Reads each population file and classifies it against the primary's
/// store, in population order. Writes nothing; a file that cannot be carried
/// is a planned [`Action::Refuse`], not an error here, so files before it are
/// still carried and the refusal reports what was written.
pub(crate) fn classify(ctx: &Ctx<'_>, files: &[String]) -> Vec<Planned> {
    files
        .iter()
        .map(|rel| {
            let source = ctx.worktree.join(rel);
            let read = match fs::symlink_metadata(&source) {
                Ok(meta) if meta.is_file() => fs::read(&source).map_err(|e| at(&source, &e)),
                Ok(_) => Err(at(&source, &"not a regular file")),
                Err(e) => Err(at(&source, &e)),
            };
            match read {
                Ok(bytes) => {
                    let action = decide(ctx.primary, rel, &bytes);
                    Planned {
                        rel: rel.clone(),
                        bytes,
                        action,
                    }
                }
                Err(why) => Planned {
                    rel: rel.clone(),
                    bytes: Vec::new(),
                    action: Action::Refuse(why),
                },
            }
        })
        .collect()
}

// ─── step 2: apply (R31) ─────────────────────────────────────────────────────

/// R34: `<pid>-<n>`, a temporary file's name.
fn tmp_name(n: u64) -> String {
    format!("{}-{n}", std::process::id())
}

/// R34: a temporary file's path, directly inside the temporary directory.
fn tmp_path(primary: &Path, n: u64) -> PathBuf {
    primary.join(TMP_REL).join(tmp_name(n))
}

/// R34's pattern, `^[1-9][0-9]*-(0|[1-9][0-9]*)$`, compared byte by byte with
/// `[0-9]` the ASCII digits: the grammar R31 writes and nothing wider. One
/// predicate serves the writer's unit test and the sweep, so the two cannot
/// disagree.
fn is_tmp_name(name: &OsStr) -> bool {
    let bytes = name.as_bytes();
    let Some(dash) = bytes.iter().position(|b| *b == b'-') else {
        return false;
    };
    let (pid, rest) = bytes.split_at(dash);
    let Some(counter) = rest.get(1..) else {
        return false;
    };
    let digits = |part: &[u8]| part.iter().all(u8::is_ascii_digit);
    let (Some(pid_first), Some(counter_first)) = (pid.first(), counter.first()) else {
        return false;
    };
    digits(pid)
        && *pid_first != b'0'
        && digits(counter)
        && (counter == b"0" || *counter_first != b'0')
}

/// R31: the temporary directory, created when first needed. Nothing there is
/// created with one `create_dir` and recorded as written (§6.2); a directory
/// there is used; a link or anything else refuses, and nothing is written
/// through it. No run removes the directory.
fn ensure_tmp_dir(primary: &Path, harvest: &mut Harvest) -> Result<PathBuf, String> {
    let dir = primary.join(TMP_REL);
    for attempt in 0..2 {
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.is_dir() => return Ok(dir),
            Ok(_) => {
                return Err(at(
                    &dir,
                    &"a link or a file stands where the carry's temporary directory belongs",
                ));
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound && attempt == 0 => {
                match fs::create_dir(&dir) {
                    Ok(()) => {
                        harvest.written.push(dir.clone());
                        return Ok(dir);
                    }
                    // Another writer made it first: look at what it is.
                    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(err) => return Err(at(&dir, &err)),
                }
            }
            Err(err) => return Err(at(&dir, &err)),
        }
    }
    Err(at(
        &dir,
        &"the temporary directory keeps appearing and vanishing",
    ))
}

/// R31: creates a fresh temporary file. A taken name (whatever is there) moves
/// to the counter's next value, twice at most: three names in all. All three
/// taken refuses, naming the third, with nothing written through any of them.
fn create_tmp(primary: &Path, harvest: &mut Harvest) -> Result<(PathBuf, fs::File), String> {
    let dir = ensure_tmp_dir(primary, harvest)?;
    let mut third = dir;
    for _ in 0..TMP_NAMES_TRIED {
        let path = tmp_path(primary, harvest.next_tmp);
        harvest.next_tmp += 1;
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(handle) => return Ok((path, handle)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => third = path,
            Err(err) => return Err(at(&path, &err)),
        }
    }
    Err(at(&third, &"the temporary name is taken"))
}

/// Creates every missing directory between the primary's root and `rel`'s
/// parent, one `create_dir` at a time, recording each as written (§6.2) so a
/// later failure is exit 4 and lists it. A link met on the way refuses.
fn ensure_dirs(primary: &Path, rel: &str, harvest: &mut Harvest) -> Result<(), String> {
    let Some(parent) = Path::new(rel).parent() else {
        return Ok(());
    };
    let mut here = primary.to_path_buf();
    for part in parent.components() {
        here.push(part);
        for attempt in 0..2 {
            match fs::symlink_metadata(&here) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(blocked(&here, primary, rel));
                }
                Ok(meta) if meta.is_dir() => break,
                Ok(_) => return Err(at(&here, &"not a directory")),
                Err(err) if err.kind() == io::ErrorKind::NotFound && attempt == 0 => {
                    match fs::create_dir(&here) {
                        Ok(()) => {
                            harvest.written.push(here.clone());
                            break;
                        }
                        // Another writer made it first: look at what it is.
                        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                        Err(err) => return Err(at(&here, &err)),
                    }
                }
                Err(err) => return Err(at(&here, &err)),
            }
        }
    }
    Ok(())
}

/// Writes `bytes` to a temporary file in the carry's temporary directory,
/// then places it at `dest` with `hard_link`, which fails with `AlreadyExists`
/// when the name is taken, and removes the temporary file. `Ok(true)` is placed
/// (and recorded as written), `Ok(false)` is "the name is taken". There is no
/// copy or rename fallback: a placement that fails with anything else, `EXDEV`
/// included, is a write error (R31). A removal that fails is a write error of
/// the carry too: the temporary file is recorded as written, last (§6.2), and
/// the run ends.
fn place_exclusive(
    primary: &Path,
    dest: &Path,
    bytes: &[u8],
    harvest: &mut Harvest,
) -> Result<bool, String> {
    let (tmp, mut handle) = create_tmp(primary, harvest)?;
    let filled = handle.write_all(bytes).and_then(|()| handle.sync_all());
    drop(handle);
    let placed = match filled {
        Ok(()) => match fs::hard_link(&tmp, dest) {
            Ok(()) => {
                harvest.written.push(dest.to_path_buf());
                Ok(true)
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(at(dest, &e)),
        },
        Err(e) => Err(at(&tmp, &e)),
    };
    match fs::remove_file(&tmp) {
        Ok(()) => placed,
        Err(e) => {
            harvest.written.push(tmp.clone());
            let stranded = format!(
                "{}: could not remove the temporary file: {e}",
                tmp.display()
            );
            Err(match placed {
                Ok(_) => stranded,
                Err(first) => format!("{first}; {stranded}"),
            })
        }
    }
}

/// An R7 sidecar for `rel`: `<stem>.carried-<key><ext>`, then `-2`, `-3`, …
/// on the key while the name is taken (`AlreadyExists` moves to the next).
fn place_sidecar(
    primary: &Path,
    key: &str,
    rel: &str,
    bytes: &[u8],
    harvest: &mut Harvest,
) -> Result<(), String> {
    let dest = primary.join(rel);
    let dir = dest.parent().unwrap_or(primary);
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    for n in 1_u32.. {
        let candidate = dir.join(memory::sidecar_file_name(&name, key, n));
        if place_exclusive(primary, &candidate, bytes, harvest)? {
            harvest.conflicts += 1;
            return Ok(());
        }
    }
    Err(at(&dest, &"no free sidecar name"))
}

/// `MEMORY.md`: only the missing lines go in, in one `write` on a descriptor
/// opened for append and without truncation, always preceded by one newline,
/// whatever the file's last byte is — deciding the separator from bytes read
/// earlier would sit inside the window this module exists to close.
fn append_lines(dest: &Path, lines: &[String], harvest: &mut Harvest) -> Result<(), String> {
    let mut text = String::from("\n");
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    let mut handle = fs::OpenOptions::new()
        .append(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dest)
        .map_err(|e| at(dest, &e))?;
    handle
        .write_all(text.as_bytes())
        .map_err(|e| at(dest, &e))?;
    harvest.written.push(dest.to_path_buf());
    harvest.merged += 1;
    Ok(())
}

fn apply_action(
    ctx: &Ctx<'_>,
    rel: &str,
    bytes: &[u8],
    action: &Action,
    reclassified: u32,
    harvest: &mut Harvest,
) -> Result<(), String> {
    match action {
        Action::Nothing => Ok(()),
        Action::Refuse(why) => Err(why.clone()),
        Action::Append(lines) => append_lines(&ctx.primary.join(rel), lines, harvest),
        Action::Sidecar => place_sidecar(ctx.primary, ctx.key, rel, bytes, harvest),
        Action::Copy => {
            ensure_dirs(ctx.primary, rel, harvest)?;
            if place_exclusive(ctx.primary, &ctx.primary.join(rel), bytes, harvest)? {
                harvest.copied += 1;
                return Ok(());
            }
            // The name is taken now: another writer placed it after step 1.
            // Classify again against the bytes that are there (R31).
            if reclassified >= RECLASSIFY_LIMIT {
                return Err(at(
                    &ctx.primary.join(rel),
                    &"the destination keeps appearing and vanishing",
                ));
            }
            let again = decide(ctx.primary, rel, bytes);
            apply_action(ctx, rel, bytes, &again, reclassified + 1, harvest)
        }
    }
}

/// Step 2. Applies the planned writes in order, stopping at the first failure.
/// The `Err` is the reason; what was written before it is in `harvest`.
pub(crate) fn apply(ctx: &Ctx<'_>, plan: &[Planned], harvest: &mut Harvest) -> Result<(), String> {
    for item in plan {
        apply_action(ctx, &item.rel, &item.bytes, &item.action, 0, harvest)?;
    }
    Ok(())
}

// ─── step 3: check (R21) ─────────────────────────────────────────────────────

/// Step 3. R21 over the population: every file is held by the primary's store
/// or the carry fails. With nothing written that is `memory-uncarried` (exit
/// 1); with anything written it is `memory-harvest-failed` (exit 4), because
/// exit 1 asserts nothing changed. `memory-uncarried` is never printed at exit
/// 4.
pub(crate) fn check(
    ctx: &Ctx<'_>,
    population: &Population,
    harvest: &Harvest,
) -> Result<MemoryCarried, MergeError> {
    match memory::check(ctx.primary, ctx.key, population) {
        Ok(Checked::Carried(proof)) => Ok(proof),
        Ok(Checked::Uncarried(uncarried)) if harvest.written.is_empty() => {
            Err(MergeError::MemoryUncarried {
                worktree: ctx.worktree.to_path_buf(),
                files: uncarried,
            })
        }
        Ok(Checked::Uncarried(uncarried)) => Err(MergeError::MemoryHarvestFailed {
            message: memory::uncarried_summary(ctx.worktree, &uncarried),
            written: harvest.written.clone(),
            carry_lines: uncarried
                .iter()
                .map(memory::UncarriedFile::carry_command)
                .collect(),
        }),
        Err(err) if harvest.written.is_empty() => Err(err),
        Err(err) => Err(failed(err.to_string(), harvest)),
    }
}

/// `memory-harvest-failed` for `why`, listing what `harvest` wrote.
pub(crate) fn failed(why: String, harvest: &Harvest) -> MergeError {
    MergeError::MemoryHarvestFailed {
        message: why,
        written: harvest.written.clone(),
        carry_lines: Vec::new(),
    }
}

// ─── R34: the sweep ──────────────────────────────────────────────────────────

/// One `memory: could not remove` line. `rel` is the path below the primary's
/// root, as bytes, escaped with R30's function so an entry's name never puts a
/// raw control byte on a line; the root is printed as it is (G14).
fn could_not_remove(primary: &Path, rel: &[u8], why: &dyn std::fmt::Display) -> String {
    format!(
        "memory: could not remove {}/{}: {why}",
        primary.display(),
        memory::escape_path(rel)
    )
}

/// Removes from the carry's temporary directory the entries whose names match
/// R34's pattern, and nothing else, and nothing outside the directory. Run
/// under the lock after the check passed, where such an entry is stale by
/// construction: R31 removes the carry's own temporary file before the lock is
/// released, and no placement or append of the carry resolves into the
/// directory. It `lstat`s `.claude` and then the directory; a link or a
/// non-directory at either ends the sweep with one line. It never follows a
/// link, never recurses, and never removes the directory. A failure is named
/// and never changes the exit.
fn sweep(primary: &Path, harvest: &mut Harvest) {
    for rel in [".claude", TMP_REL] {
        match fs::symlink_metadata(primary.join(rel)) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                harvest.sweep_failures.push(could_not_remove(
                    primary,
                    rel.as_bytes(),
                    &"not a directory",
                ));
                return;
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => return,
            Err(err) => {
                harvest
                    .sweep_failures
                    .push(could_not_remove(primary, rel.as_bytes(), &err));
                return;
            }
        }
    }
    let dir = primary.join(TMP_REL);
    let reader = match fs::read_dir(&dir) {
        Ok(reader) => reader,
        Err(err) => {
            harvest
                .sweep_failures
                .push(could_not_remove(primary, TMP_REL.as_bytes(), &err));
            return;
        }
    };
    let mut names = Vec::new();
    for entry in reader {
        match entry {
            Ok(entry) => names.push(entry.file_name()),
            Err(err) => {
                harvest
                    .sweep_failures
                    .push(could_not_remove(primary, TMP_REL.as_bytes(), &err))
            }
        }
    }
    names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    for name in names {
        let path = dir.join(&name);
        let rel = [TMP_REL.as_bytes(), b"/", name.as_bytes()].concat();
        // The first rule that applies: a directory is left whatever its name,
        // then a name outside the grammar, then the one `unlink`.
        let failure = match fs::symlink_metadata(&path) {
            Err(err) => Some(could_not_remove(primary, &rel, &err)),
            Ok(meta) if meta.is_dir() => Some(could_not_remove(primary, &rel, &"a directory")),
            Ok(_) if !is_tmp_name(&name) => Some(could_not_remove(
                primary,
                &rel,
                &"not a carry temporary file",
            )),
            Ok(_) => match fs::remove_file(&path) {
                Ok(()) => {
                    harvest.swept += 1;
                    None
                }
                Err(err) => Some(could_not_remove(primary, &rel, &err)),
            },
        };
        harvest.sweep_failures.extend(failure);
    }
}

// ─── the operation ───────────────────────────────────────────────────────────

/// R8: the store lock, under `<git-common-dir>/<plugin>/memory-carry/lock`,
/// the path `puck home` has always used. Held after R30's population came back
/// non-empty, so an empty one takes no lock and leaves no directory behind.
fn take_lock(primary: &Path) -> Result<lock::Guard, MergeError> {
    let nothing_written = |why: String| MergeError::MemoryHarvestFailed {
        message: why,
        written: Vec::new(),
        carry_lines: Vec::new(),
    };
    let repo = Repository::open(primary)
        .map_err(|e| nothing_written(format!("opening the primary checkout: {e}")))?;
    let lock_dir = repo.commondir().join(PLUGIN).join("memory-carry");
    fs::create_dir_all(&lock_dir)
        .map_err(|e| nothing_written(format!("{}: {e}", lock_dir.display())))?;
    lock::acquire(&lock_dir.join("lock")).map_err(|e| match e {
        LockError::Locked => nothing_written(LOCK_HELD.to_string()),
        LockError::Unavailable { .. } => nothing_written(format!("the memory store lock: {e}")),
    })
}

/// The hook's shape: the primary's root and the worktree's root, as `carry()`
/// received them.
#[cfg(test)]
type Hook = Box<dyn Fn(&Path, &Path)>;

// R31's test-only seam: a hook `carry()` calls between the apply step and the
// check step. Thread-local so parallel tests do not see each other's. It does
// not exist outside test builds, so no production code can call it.
#[cfg(test)]
thread_local! {
    static AFTER_APPLY: std::cell::RefCell<Option<Hook>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn run_after_apply(primary: &Path, worktree: &Path) {
    AFTER_APPLY.with(|hook| {
        if let Some(hook) = &*hook.borrow() {
            hook(primary, worktree);
        }
    });
}

/// Sets this thread's [`AFTER_APPLY`] hook; the returned guard unsets it.
#[cfg(test)]
pub(crate) fn set_after_apply(hook: impl Fn(&Path, &Path) + 'static) -> AfterApplyGuard {
    AFTER_APPLY.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
    AfterApplyGuard
}

/// Unsets the hook on drop, so a failing test cannot leave it set.
#[cfg(test)]
pub(crate) struct AfterApplyGuard;

#[cfg(test)]
impl Drop for AfterApplyGuard {
    fn drop(&mut self) {
        AFTER_APPLY.with(|slot| *slot.borrow_mut() = None);
    }
}

/// R29: carries the worktree's ignored memory into the primary checkout's
/// store, then checks it (R21), then sweeps stale temporaries (R34). The
/// population (R30) is computed first, without the lock, from the worktree
/// alone; an empty one returns there, taking no lock and writing nothing, with
/// R35's proof. `no_commit_policy` is the trunk's tree in `delete-worktree`'s
/// no-commit case (H1).
///
/// # Errors
///
/// A [`MergeError`]: exit 3 `operational-failure` from R30 (a non-regular
/// entry, a name that cannot be printed, an unreadable store) or for a key that
/// cannot be printed, `memory-harvest-failed` at exit 3 when nothing was
/// written and 4 otherwise, or `memory-uncarried` (exit 1) from the check when
/// nothing was written.
pub(crate) fn carry(
    primary: &Path,
    worktree: &Path,
    no_commit_policy: Option<git2::Oid>,
) -> Result<Carried, MergeError> {
    let policy_repo = match no_commit_policy {
        Some(tree) => {
            let repo = Repository::open(primary).map_err(|e| {
                MergeError::from_operational(
                    "opening the primary checkout for the ignore policy",
                    e,
                )
            })?;
            Some((repo, tree))
        }
        None => None,
    };
    let population = memory::population(
        worktree,
        policy_repo.as_ref().map(|(repo, tree)| (repo, *tree)),
    )?;
    let mut harvest = Harvest {
        population: population.files().len(),
        skipped_symlinks: population.skipped_symlinks().to_vec(),
        ..Harvest::default()
    };
    // Derived here from the same `worktree` the byte check below tests, so the
    // key sidecars are named from cannot differ from the name that was checked.
    // On the empty-population path it is never printed or written.
    let key = key_of(worktree);
    let ctx = Ctx {
        primary,
        worktree,
        key: &key,
    };
    if population.files().is_empty() {
        let proof = check(&ctx, &population, &harvest)?;
        return Ok(Carried {
            report: harvest,
            proof,
        });
    }
    refuse_unprintable_key(worktree)?;

    let _guard = take_lock(primary)?;
    let plan = classify(&ctx, population.files());
    if let Err(why) = apply(&ctx, &plan, &mut harvest) {
        return Err(failed(why, &harvest));
    }
    #[cfg(test)]
    run_after_apply(primary, worktree);
    let proof = check(&ctx, &population, &harvest)?;
    sweep(primary, &mut harvest);
    Ok(Carried {
        report: harvest,
        proof,
    })
}

/// R29: a key that cannot be printed on a line is exit 3 `operational-failure`,
/// before the lock and any write. A sidecar's path carries the key and is
/// printed on `written:` and `carry:` lines that scripts key on, so a key
/// holding a newline would forge one. The key is the worktree directory's
/// basename, tested as its bytes before any conversion to a string (a lossy
/// conversion would hide the invalid byte from the predicate). The line names
/// the key escaped as R30 escapes a path, and never prints the worktree's root,
/// whose last component is the key.
fn refuse_unprintable_key(worktree: &Path) -> Result<(), MergeError> {
    let Some(name) = worktree.file_name() else {
        return Ok(());
    };
    if !memory::is_unprintable_name(name) {
        return Ok(());
    }
    Err(MergeError::OperationalFailure {
        context: format!(
            "cannot evaluate the sidecar key `{}`",
            memory::escape_path(name.as_bytes())
        ),
        source: Box::new(io::Error::other(
            "it holds a control character or is not valid UTF-8",
        )),
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt as _;

    use merge_core::support::shell_quote_path;
    use tempfile::TempDir;

    use super::*;

    const KEY: &str = "agent-abc123";
    const MEMORY_REL: &str = ".claude/agent-memory";

    /// A primary checkout's root and a worktree's root, both plain
    /// directories: the apply step reads and writes files and needs no git.
    struct Fx {
        primary: TempDir,
        worktree: TempDir,
    }

    impl Fx {
        fn new() -> Self {
            Self {
                primary: TempDir::new().unwrap(),
                worktree: TempDir::new().unwrap(),
            }
        }

        fn ctx(&self) -> Ctx<'_> {
            Ctx {
                primary: self.primary.path(),
                worktree: self.worktree.path(),
                key: KEY,
            }
        }

        fn store(&self) -> PathBuf {
            self.primary.path().join(MEMORY_REL)
        }

        /// The carry's temporary directory (R31).
        fn tmp_dir(&self) -> PathBuf {
            self.primary.path().join(TMP_REL)
        }

        fn put_wt(&self, store_rel: &str, body: &str) -> String {
            let rel = format!("{MEMORY_REL}/{store_rel}");
            put(self.worktree.path(), &rel, body);
            rel
        }

        fn put_primary(&self, store_rel: &str, body: &str) -> PathBuf {
            put(
                self.primary.path(),
                &format!("{MEMORY_REL}/{store_rel}"),
                body,
            )
        }

        /// R30's population of the worktree, which must be a git repository
        /// that ignores `.claude/` (see [`git_fx`]).
        fn population(&self) -> Population {
            memory::population(self.worktree.path(), None).unwrap()
        }
    }

    fn put(root: &Path, rel: &str, body: &str) -> PathBuf {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        path
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// A primary and a worktree that are each a git repository whose
    /// `.gitignore` ignores `.claude/`, which `carry()` needs to compute its
    /// population and to take the store lock.
    fn git_fx() -> Fx {
        let fx = Fx::new();
        Repository::init(fx.primary.path()).unwrap();
        Repository::init(fx.worktree.path()).unwrap();
        fs::write(fx.worktree.path().join(".gitignore"), ".claude/\n").unwrap();
        fx
    }

    /// S-CARRY-11 (R31, first criterion) — the primary's `MEMORY.md` holds
    /// `h\n` and the worktree's holds `h` and `x`. Classify, then append the
    /// single byte-string `z` with no final newline to the primary file
    /// itself, then apply. Afterwards the primary's bytes are `h\nz\nx\n`:
    /// three separate lines, and the inode is unchanged.
    #[test]
    fn s_carry_11_an_index_append_after_another_writers_unterminated_line_keeps_both() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/MEMORY.md", "h\nx\n");
        let primary = fx.put_primary("x/MEMORY.md", "h\n");
        let inode = fs::metadata(&primary).unwrap().ino();

        let files = [rel.clone()];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].action, Action::Append(vec!["x".to_string()]));

        // The interposed write: another writer appends `z`, no final newline.
        let mut other = fs::OpenOptions::new().append(true).open(&primary).unwrap();
        other.write_all(b"z").unwrap();
        drop(other);

        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        let bytes = fs::read(&primary).unwrap();
        assert_eq!(bytes, b"h\nz\nx\n");
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(text.lines().collect::<Vec<_>>(), ["h", "z", "x"]);
        assert_eq!(fs::metadata(&primary).unwrap().ino(), inode);
        assert_eq!(harvest.merged, 1);
        assert_eq!(harvest.written, vec![primary]);
        assert!(!fx.tmp_dir().exists(), "an append writes no temporary file");
    }

    /// S-CARRY-12 (R31, second criterion) — a worktree note `n.md` is
    /// classified as absent. The test then creates the primary's `n.md` with
    /// other bytes, then applies. Afterwards the primary's `n.md` holds the
    /// test's bytes, `n.carried-<key>.md` holds the worktree's, and the report
    /// counts 0 copied and 1 conflict.
    #[test]
    fn s_carry_12_a_note_created_after_classification_is_kept_and_the_carry_becomes_a_sidecar() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/n.md", "the worktree's\n");
        fs::create_dir_all(fx.store().join("x")).unwrap();

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan[0].action, Action::Copy);

        let theirs = fx.put_primary("x/n.md", "the test's bytes\n");

        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        assert_eq!(fs::read_to_string(&theirs).unwrap(), "the test's bytes\n");
        let sidecar = fx.store().join(format!("x/n.carried-{KEY}.md"));
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), "the worktree's\n");
        assert_eq!(
            (harvest.copied, harvest.merged, harvest.conflicts),
            (0, 0, 1)
        );
        // The temporary directory was created for the attempt (a written
        // path), and the temporary file the placement used is gone.
        assert_eq!(harvest.written, vec![fx.tmp_dir(), sidecar]);
        assert!(entries(&fx.tmp_dir()).is_empty());
        assert_eq!(
            entries(&fx.store().join("x")),
            vec![format!("n.carried-{KEY}.md"), "n.md".to_string()]
        );
    }

    /// R31, third criterion — the same, with the test's `n.md` identical to the
    /// worktree's: no note is written and the report counts 0 copied. The
    /// attempt wrote a temporary file, so the temporary directory was created
    /// and is the one written path (R31: created when first needed).
    #[test]
    fn r31_a_note_created_identically_after_classification_writes_no_note() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/n.md", "same\n");
        fs::create_dir_all(fx.store().join("x")).unwrap();

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan[0].action, Action::Copy);

        let theirs = fx.put_primary("x/n.md", "same\n");

        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        assert_eq!(
            (harvest.copied, harvest.merged, harvest.conflicts),
            (0, 0, 0)
        );
        assert_eq!(harvest.written, vec![fx.tmp_dir()]);
        assert!(entries(&fx.tmp_dir()).is_empty());
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "same\n");
        assert_eq!(entries(&fx.store().join("x")), vec!["n.md".to_string()]);
    }

    /// R31, third criterion, literal reading — the same, with
    /// `.claude/.puck-carry-tmp/` already in the store's parent: nothing is
    /// written, so `written` is empty. The attempt made no directory.
    #[test]
    fn r31_a_note_created_identically_after_classification_writes_nothing() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/n.md", "same\n");
        fs::create_dir_all(fx.store().join("x")).unwrap();
        fs::create_dir_all(fx.tmp_dir()).unwrap();

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan[0].action, Action::Copy);

        let theirs = fx.put_primary("x/n.md", "same\n");

        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        assert_eq!(
            (harvest.copied, harvest.merged, harvest.conflicts),
            (0, 0, 0)
        );
        assert!(harvest.written.is_empty(), "{:?}", harvest.written);
        assert!(entries(&fx.tmp_dir()).is_empty());
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "same\n");
        assert_eq!(entries(&fx.store().join("x")), vec!["n.md".to_string()]);
    }

    /// R31, fourth criterion — a sidecar `t.carried-<key>.md` is planned. The
    /// test creates that name, then applies. Afterwards the test's file is
    /// unchanged and the worktree's bytes are at `t.carried-<key>-2.md`.
    #[test]
    fn r31_a_sidecar_name_taken_after_classification_moves_to_the_next_number() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/t.md", "the worktree's\n");
        fx.put_primary("x/t.md", "the primary's\n");

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan[0].action, Action::Sidecar);

        let taken = fx.put_primary(&format!("x/t.carried-{KEY}.md"), "someone else's\n");

        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        assert_eq!(fs::read_to_string(&taken).unwrap(), "someone else's\n");
        let second = fx.store().join(format!("x/t.carried-{KEY}-2.md"));
        assert_eq!(fs::read_to_string(&second).unwrap(), "the worktree's\n");
        assert_eq!(harvest.conflicts, 1);
        assert_eq!(harvest.written, vec![fx.tmp_dir(), second]);
    }

    /// R21, third criterion = `puck-merge.md` S-DEL-26, carrying the assertions
    /// of `r21_standin_recovery_output_is_the_manual_cp_line_only` — the harvest
    /// step returns with nothing written (the primary already holds the note);
    /// the test deletes the primary copy; the check returns `memory-uncarried`
    /// (exit 1). Rendered through the verb's stderr function, its first line
    /// begins `memory-uncarried:`, and its recovery output is the manual `cp`
    /// line only.
    #[test]
    fn s_del_26_a_primary_copy_deleted_between_apply_and_check_is_memory_uncarried() {
        let fx = git_fx();
        let rel = fx.put_wt("x/note.md", "a note\n");
        let primary = fx.put_primary("x/note.md", "a note\n");

        let population = fx.population();
        let plan = classify(&fx.ctx(), population.files());
        assert_eq!(plan[0].action, Action::Nothing);
        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();
        assert!(harvest.written.is_empty());

        fs::remove_file(&primary).unwrap();

        let err = check(&fx.ctx(), &population, &harvest).unwrap_err();
        assert_eq!(err.exit_code(), 1, "{err:?}");
        let text = err.stderr_line();
        assert!(
            text.lines()
                .next()
                .unwrap()
                .starts_with("memory-uncarried:"),
            "{text}"
        );
        assert!(!text.contains("memory-carry --recover"), "{text}");
        let carry: Vec<&str> = text.lines().filter(|l| l.starts_with("carry: ")).collect();
        assert_eq!(
            carry,
            vec![format!(
                "carry: cp {} {}",
                shell_quote_path(&fx.worktree.path().join(&rel)),
                shell_quote_path(&primary)
            )]
        );
        assert!(
            carry[0].contains(".claude/agent-memory/x/note.md"),
            "{carry:?}"
        );
        assert!(
            !text.lines().any(|l| l.starts_with("written:")),
            "memory-uncarried is never printed at exit 4: {text}"
        );
    }

    /// S-CARRY-14 (R21, fourth criterion) — the harvest step appends to
    /// `MEMORY.md`; the test truncates the primary `MEMORY.md` to zero bytes;
    /// the check returns `memory-harvest-failed` (exit 4). Rendered through the
    /// verb's stderr function, its tail carries the line `written: <path>` for
    /// the primary's `MEMORY.md` and a `carry:` line for `MEMORY.md`.
    #[test]
    fn s_carry_14_an_index_truncated_after_the_append_is_exit_4_with_the_written_path() {
        let fx = git_fx();
        let rel = fx.put_wt("x/MEMORY.md", "h\nx\n");
        let primary = fx.put_primary("x/MEMORY.md", "h\n");

        let population = fx.population();
        let plan = classify(&fx.ctx(), population.files());
        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();
        assert_eq!(fs::read_to_string(&primary).unwrap(), "h\n\nx\n");
        assert_eq!(harvest.written, vec![primary.clone()]);

        fs::write(&primary, "").unwrap();

        let err = check(&fx.ctx(), &population, &harvest).unwrap_err();
        assert_eq!(err.exit_code(), 4, "{err:?}");
        let text = err.stderr_line();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("memory-harvest-failed:"), "{text}");
        assert!(
            !text.contains("memory-uncarried"),
            "memory-uncarried is never printed at exit 4: {text}"
        );
        // Exactly the written line, then exactly one `carry:` line: the
        // worktree's index and the free sidecar name beside the primary's.
        assert_eq!(
            lines[1..],
            [
                format!("written: {}", primary.display()),
                format!(
                    "carry: cp {} {}",
                    shell_quote_path(&fx.worktree.path().join(&rel)),
                    shell_quote_path(&fx.store().join(format!("x/MEMORY.carried-{KEY}.md")))
                ),
            ]
        );
    }

    /// R34, first criterion — the name the carry builds is `<pid>-<n>` inside
    /// the temporary directory and matches the pattern; the sweep's test
    /// accepts exactly the grammar R31 writes.
    #[test]
    fn r34_the_temporary_name_matches_the_pattern_and_the_sweeps_test_accepts_only_that_grammar() {
        let path = tmp_path(Path::new("/primary"), 0);
        assert_eq!(
            path.parent(),
            Some(Path::new("/primary/.claude/.puck-carry-tmp"))
        );
        let name = path.file_name().unwrap();
        assert!(is_tmp_name(name), "{name:?}");
        assert_eq!(name.to_str().unwrap(), format!("{}-0", std::process::id()));

        for accepted in ["1-0", "12-10", "4242-0", "4294967295-18446744073709551615"] {
            assert!(is_tmp_name(OsStr::new(accepted)), "{accepted}");
        }
        for rejected in [
            "0-0",
            "007-1",
            "1-01",
            "1-",
            "-1",
            "1-1.md",
            "keep.md",
            "1_1",
            ".git",
            "1-1-1",
            "\u{661}-\u{660}",
        ] {
            assert!(!is_tmp_name(OsStr::new(rejected)), "{rejected}");
        }
        assert!(!is_tmp_name(OsStr::from_bytes(b"1-\xff")));
    }

    /// R34, step-level — note `x/n.md` with the primary's store present, its
    /// `x/` absent and its temporary directory absent. After apply, the written
    /// paths are `<store>/x`, `<primary>/.claude/.puck-carry-tmp` and
    /// `<store>/x/n.md`, in that order.
    #[test]
    fn r34_a_directory_the_carry_creates_is_a_written_path_before_its_file() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/n.md", "a note\n");
        fs::create_dir_all(fx.store()).unwrap();

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        assert_eq!(
            harvest.written,
            vec![
                fx.store().join("x"),
                fx.tmp_dir(),
                fx.store().join("x/n.md")
            ]
        );
        assert_eq!(harvest.copied, 1);
        assert_eq!(
            fs::read_to_string(fx.store().join("x/n.md")).unwrap(),
            "a note\n"
        );
        assert!(
            entries(&fx.tmp_dir()).is_empty(),
            "the directory stays, empty"
        );
    }

    /// R34 — a directory the carry creates among missing ancestors is listed
    /// parent first, `.claude/` and `.claude/agent-memory/` included, and the
    /// temporary directory comes after the first destination's directories.
    #[test]
    fn r34_every_missing_ancestor_the_carry_creates_is_written_parent_first() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/n.md", "a note\n");

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        let root = fx.primary.path();
        assert_eq!(
            harvest.written,
            vec![
                root.join(".claude"),
                root.join(".claude/agent-memory"),
                root.join(".claude/agent-memory/x"),
                root.join(".claude/.puck-carry-tmp"),
                root.join(".claude/agent-memory/x/n.md"),
            ]
        );
    }

    /// R6 — a destination link is a planned refusal, raised in turn: the file
    /// before it is carried and listed, nothing is written through the link.
    #[test]
    fn r6_a_destination_link_refuses_in_turn_after_the_earlier_file_was_written() {
        let fx = Fx::new();
        let a = fx.put_wt("x/a.md", "first\n");
        let b = fx.put_wt("y/b.md", "second\n");
        let outside = TempDir::new().unwrap();
        fs::create_dir_all(fx.store()).unwrap();
        std::os::unix::fs::symlink(outside.path(), fx.store().join("y")).unwrap();

        let files = [a, b];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan[0].action, Action::Copy);
        assert!(matches!(plan[1].action, Action::Refuse(_)), "{:?}", plan[1]);

        let mut harvest = Harvest::default();
        let why = apply(&fx.ctx(), &plan, &mut harvest).unwrap_err();
        assert!(why.contains("a symlink blocks carrying"), "{why}");
        assert_eq!(
            harvest.written,
            vec![
                fx.store().join("x"),
                fx.tmp_dir(),
                fx.store().join("x/a.md")
            ]
        );
        assert!(entries(outside.path()).is_empty(), "wrote through the link");
        let err = failed(why, &harvest);
        assert_eq!(err.exit_code(), 4);
    }

    /// R6 — the first file refused with nothing written is exit 3.
    #[test]
    fn r6_a_refusal_with_nothing_written_is_exit_3() {
        let fx = Fx::new();
        let rel = fx.put_wt("y/b.md", "second\n");
        let outside = TempDir::new().unwrap();
        fs::create_dir_all(fx.store()).unwrap();
        std::os::unix::fs::symlink(outside.path(), fx.store().join("y")).unwrap();

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        let mut harvest = Harvest::default();
        let why = apply(&fx.ctx(), &plan, &mut harvest).unwrap_err();
        assert!(harvest.written.is_empty());
        assert_eq!(failed(why, &harvest).exit_code(), 3);
    }

    /// R6 — de-duplication among worktree lines, by normalised form: only the
    /// first is appended, as its normalised form, in worktree order.
    #[test]
    fn r6_index_lines_are_deduplicated_normalised_and_kept_in_order() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/MEMORY.md", "h\nx\nx  \n\nw\n");
        let primary = fx.put_primary("x/MEMORY.md", "h\ny\n");

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(
            plan[0].action,
            Action::Append(vec!["x".to_string(), "w".to_string()])
        );
        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();
        assert_eq!(fs::read_to_string(&primary).unwrap(), "h\ny\n\nx\nw\n");
    }

    /// R34 — the sweep removes the entries of the temporary directory whose
    /// names match the pattern and names every other entry: a directory (not
    /// descended into), a name outside the grammar, and a link, which is
    /// removed without touching its target when its name matches. Nothing in
    /// the store is touched.
    #[test]
    fn r34_the_sweep_removes_only_pattern_names_and_names_what_it_leaves() {
        let fx = Fx::new();
        let tmp = fx.tmp_dir();
        put(&tmp, "4242-0", "stale\n");
        put(&tmp, "keep.md", "keep\n");
        put(&tmp, "007-1", "padded\n");
        put(&tmp, "7-3/9-9", "inside a directory\n");
        let outside = TempDir::new().unwrap();
        let target = put(outside.path(), "outside.md", "outside\n");
        std::os::unix::fs::symlink(&target, tmp.join("1-1")).unwrap();
        // A matching name that links to a directory: `symlink_metadata` sees a
        // link and unlinks it; `metadata` would see a directory and leave it.
        std::os::unix::fs::symlink(outside.path(), tmp.join("2-2")).unwrap();
        // Pattern-named and old-scheme-named notes in the store: the sweep
        // reads the temporary directory only, so both must survive it.
        fx.put_primary(
            "x/.n.md.puck-carry-tmp-4242-0",
            "a note of the old scheme\n",
        );
        fx.put_primary("x/5-5", "a note whose name matches the grammar\n");

        let mut harvest = Harvest::default();
        sweep(fx.primary.path(), &mut harvest);

        assert_eq!(harvest.swept, 3);
        assert_eq!(entries(&tmp), vec!["007-1", "7-3", "keep.md"]);
        assert!(tmp.join("7-3/9-9").exists());
        assert_eq!(fs::read_to_string(&target).unwrap(), "outside\n");
        assert!(
            outside.path().is_dir(),
            "a linked directory is not followed"
        );
        for kept in ["x/.n.md.puck-carry-tmp-4242-0", "x/5-5"] {
            assert!(
                fx.store().join(kept).exists(),
                "the store is never swept: {kept}"
            );
        }
        let root = fx.primary.path().display().to_string();
        assert_eq!(
            harvest.sweep_failures,
            vec![
                format!(
                    "memory: could not remove {root}/.claude/.puck-carry-tmp/007-1: not a carry temporary file"
                ),
                format!("memory: could not remove {root}/.claude/.puck-carry-tmp/7-3: a directory"),
                format!(
                    "memory: could not remove {root}/.claude/.puck-carry-tmp/keep.md: not a carry temporary file"
                ),
            ]
        );
        assert_eq!(
            harvest.lines(),
            [
                "memory: 0 copied, 0 merged, 0 conflicts".to_string(),
                "memory: removed 3 stale carry temporary file(s)".to_string(),
            ]
            .into_iter()
            .chain(harvest.sweep_failures.iter().cloned())
            .collect::<Vec<_>>()
        );
    }

    /// R34 — a name holding a newline is escaped, so it cannot forge a line; a
    /// link where the directory belongs (and one at `.claude`) ends the sweep
    /// with one `not a directory` line and removes nothing through it.
    #[test]
    fn r34_an_escaped_name_and_a_linked_directory_are_named_and_never_followed() {
        let fx = Fx::new();
        put(&fx.tmp_dir(), "d\ne/inner", "x\n");
        let mut harvest = Harvest::default();
        sweep(fx.primary.path(), &mut harvest);
        let root = fx.primary.path().display().to_string();
        assert_eq!(
            harvest.sweep_failures,
            vec![format!(
                "memory: could not remove {root}/.claude/.puck-carry-tmp/d\\x0ae: a directory"
            )]
        );

        let linked = Fx::new();
        let outside = TempDir::new().unwrap();
        put(outside.path(), "1-0", "x\n");
        fs::create_dir_all(linked.primary.path().join(".claude")).unwrap();
        std::os::unix::fs::symlink(outside.path(), linked.tmp_dir()).unwrap();
        let mut harvest = Harvest::default();
        sweep(linked.primary.path(), &mut harvest);
        assert_eq!(harvest.swept, 0);
        assert!(outside.path().join("1-0").exists());
        assert_eq!(
            harvest.sweep_failures,
            vec![format!(
                "memory: could not remove {}/.claude/.puck-carry-tmp: not a directory",
                linked.primary.path().display()
            )]
        );

        let dot_claude = Fx::new();
        std::os::unix::fs::symlink(outside.path(), dot_claude.primary.path().join(".claude"))
            .unwrap();
        let mut harvest = Harvest::default();
        sweep(dot_claude.primary.path(), &mut harvest);
        assert_eq!(
            harvest.sweep_failures,
            vec![format!(
                "memory: could not remove {}/.claude: not a directory",
                dot_claude.primary.path().display()
            )]
        );

        let nothing = Fx::new();
        let mut harvest = Harvest::default();
        sweep(nothing.primary.path(), &mut harvest);
        assert!(harvest.sweep_failures.is_empty() && harvest.swept == 0);
    }

    /// §6.2 — a sidecar is counted once, as a conflict, and the merge verbs'
    /// lines are empty for an empty population but name a skipped link.
    #[test]
    fn the_report_lines_follow_section_6_2() {
        let full = Harvest {
            population: 1,
            conflicts: 1,
            skipped_symlinks: vec![".claude/agent-memory/x/l.md".into()],
            ..Harvest::default()
        };
        assert_eq!(
            full.merge_verb_lines(),
            vec![
                "memory: skipped symlink .claude/agent-memory/x/l.md".to_string(),
                "memory: 0 copied, 0 merged, 1 conflicts".to_string(),
            ]
        );
        let empty = Harvest::default();
        assert!(empty.merge_verb_lines().is_empty());
        assert_eq!(
            empty.lines(),
            vec!["memory: 0 copied, 0 merged, 0 conflicts".to_string()]
        );
    }

    /// R31 (reclassification) — a `MEMORY.md` classified as absent, then
    /// created by another writer with other lines before `apply`: the
    /// placement meets `AlreadyExists`, is classified again against those
    /// bytes, and appends only the line the primary lacks (counted as merged,
    /// not copied). Nothing the other writer put there is replaced.
    #[test]
    fn r31_an_index_created_after_classification_gets_the_missing_lines_appended() {
        let fx = Fx::new();
        let rel = fx.put_wt("x/MEMORY.md", "h\nx\n");
        fs::create_dir_all(fx.store().join("x")).unwrap();

        let files = [rel];
        let plan = classify(&fx.ctx(), &files);
        assert_eq!(plan[0].action, Action::Copy);

        let theirs = fx.put_primary("x/MEMORY.md", "h\ny\n");
        let inode = fs::metadata(&theirs).unwrap().ino();

        let mut harvest = Harvest::default();
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();

        assert_eq!(fs::read_to_string(&theirs).unwrap(), "h\ny\n\nx\n");
        assert_eq!(fs::metadata(&theirs).unwrap().ino(), inode);
        assert_eq!(
            (harvest.copied, harvest.merged, harvest.conflicts),
            (0, 1, 0)
        );
        assert_eq!(harvest.written, vec![fx.tmp_dir(), theirs]);
        assert_eq!(
            entries(&fx.store().join("x")),
            vec!["MEMORY.md".to_string()]
        );
    }

    /// The primary's `x/MEMORY.md` holds `h\n`, the worktree's holds `h` and
    /// `x`, and the primary's temporary directory holds a stale `4242-0`.
    fn index_and_stale_fx() -> (Fx, PathBuf, PathBuf) {
        let fx = git_fx();
        fx.put_wt("x/MEMORY.md", "h\nx\n");
        let index = fx.put_primary("x/MEMORY.md", "h\n");
        let stale = put(&fx.tmp_dir(), "4242-0", "stale\n");
        (fx, index, stale)
    }

    /// R31, in-crate test of `carry()` — the hook truncates the primary's
    /// `x/MEMORY.md` between apply and check: exit 4 `memory-harvest-failed`
    /// whose written paths include that file, and the sweep did not run (the
    /// stale temporary file is still there). Control: with the hook unset
    /// `carry()` returns the report and the file is gone.
    #[test]
    fn r31_carry_returns_exit_4_when_the_index_is_truncated_after_apply_and_does_not_sweep() {
        let (fx, index, stale) = index_and_stale_fx();
        let truncating = {
            let index = index.clone();
            set_after_apply(move |_primary, _worktree| fs::write(&index, "").unwrap())
        };
        let err = carry(fx.primary.path(), fx.worktree.path(), None).unwrap_err();
        drop(truncating);

        assert_eq!(err.exit_code(), 4, "{err:?}");
        assert!(
            err.stderr_line().starts_with("memory-harvest-failed: "),
            "{err:?}"
        );
        let MergeError::MemoryHarvestFailed { written, .. } = &err else {
            panic!("not memory-harvest-failed: {err:?}");
        };
        assert!(written.contains(&index), "{written:?}");
        assert!(stale.exists(), "the sweep ran after a failed check");

        let (fx, index, stale) = index_and_stale_fx();
        let carried = carry(fx.primary.path(), fx.worktree.path(), None).unwrap();
        assert_eq!(fs::read_to_string(&index).unwrap(), "h\n\nx\n");
        assert_eq!(carried.report.swept, 1);
        assert!(!stale.exists(), "the sweep did not run on a passing check");
    }

    /// R31, in-crate test of `carry()` — a note byte-identical to the
    /// primary's writes nothing; the hook deletes the primary's copy between
    /// apply and check: exit 1 `memory-uncarried`, nothing written. The
    /// hook's roots are the ones `carry()` received.
    #[test]
    fn r31_carry_returns_exit_1_when_a_primary_copy_vanishes_after_apply_with_nothing_written() {
        let fx = git_fx();
        fx.put_wt("x/n.md", "same\n");
        let theirs = fx.put_primary("x/n.md", "same\n");
        let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
        let hook = {
            let seen = std::rc::Rc::clone(&seen);
            let theirs = theirs.clone();
            set_after_apply(move |primary, worktree| {
                *seen.borrow_mut() = Some((primary.to_path_buf(), worktree.to_path_buf()));
                fs::remove_file(&theirs).unwrap();
            })
        };
        let err = carry(fx.primary.path(), fx.worktree.path(), None).unwrap_err();
        drop(hook);

        assert_eq!(err.exit_code(), 1, "{err:?}");
        assert!(
            err.stderr_line().starts_with("memory-uncarried: "),
            "{err:?}"
        );
        assert!(!err.stderr_line().contains("written:"), "{err:?}");
        assert_eq!(
            *seen.borrow(),
            Some((
                fx.primary.path().to_path_buf(),
                fx.worktree.path().to_path_buf()
            ))
        );
    }

    /// R31, in-crate test of `carry()` — the worktree holds `x/n.md` with no
    /// primary copy; the primary's `x/` exists and is empty; its temporary
    /// directory holds a regular file `<p>-0` (`<p>` the test process's id)
    /// with the bytes `L`. The carry takes the next name, and the sweep removes
    /// the leftover. The same with `<p>-0` and `<p>-1`. With `<p>-0`, `<p>-1`
    /// and `<p>-2` all taken the carry refuses at exit 3 naming `<p>-2`, with
    /// nothing written and each file still holding `L`.
    #[test]
    fn r31_a_taken_temporary_name_moves_to_the_next_value_twice_at_most() {
        let pid = std::process::id();
        for taken in [1_u32, 2] {
            let fx = git_fx();
            fx.put_wt("x/n.md", "the note\n");
            fs::create_dir_all(fx.store().join("x")).unwrap();
            for n in 0..taken {
                put(&fx.tmp_dir(), &format!("{pid}-{n}"), "L");
            }
            let carried = carry(fx.primary.path(), fx.worktree.path(), None).unwrap();
            assert_eq!(carried.report.copied, 1);
            assert_eq!(
                fs::read_to_string(fx.store().join("x/n.md")).unwrap(),
                "the note\n"
            );
            assert!(
                entries(&fx.tmp_dir()).is_empty(),
                "the sweep removes the leftovers: {:?}",
                entries(&fx.tmp_dir())
            );
        }

        let fx = git_fx();
        fx.put_wt("x/n.md", "the note\n");
        fs::create_dir_all(fx.store().join("x")).unwrap();
        for n in 0..3 {
            put(&fx.tmp_dir(), &format!("{pid}-{n}"), "L");
        }
        let err = carry(fx.primary.path(), fx.worktree.path(), None).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert!(
            err.stderr_line().starts_with("memory-harvest-failed: "),
            "{err:?}"
        );
        let MergeError::MemoryHarvestFailed {
            message, written, ..
        } = &err
        else {
            panic!("not memory-harvest-failed: {err:?}");
        };
        assert!(message.contains(&format!("{pid}-2")), "{message}");
        assert!(!message.contains(&format!("{pid}-3")), "{message}");
        assert!(written.is_empty(), "{written:?}");
        assert!(!fx.store().join("x/n.md").exists());
        for n in 0..3 {
            assert_eq!(
                fs::read_to_string(fx.tmp_dir().join(format!("{pid}-{n}"))).unwrap(),
                "L"
            );
        }
    }

    /// R31 — the counter starts at 0 in each run, and goes up by one for each
    /// name tried, so the next temporary file starts after the last name tried.
    #[test]
    fn r31_the_counter_starts_at_zero_each_run_and_continues_across_temporary_files() {
        let fx = Fx::new();
        let a = fx.put_wt("x/a.md", "a\n");
        let b = fx.put_wt("x/b.md", "b\n");
        let pid = std::process::id();
        fs::create_dir_all(fx.tmp_dir()).unwrap();
        put(&fx.tmp_dir(), &format!("{pid}-0"), "L");

        let mut harvest = Harvest::default();
        assert_eq!(harvest.next_tmp, 0);
        let files = [a, b];
        let plan = classify(&fx.ctx(), &files);
        apply(&fx.ctx(), &plan, &mut harvest).unwrap();
        // `a.md` tried `-0` (taken) and `-1`; `b.md` started at `-2`.
        assert_eq!(harvest.next_tmp, 3);
        assert_eq!(entries(&fx.tmp_dir()), vec![format!("{pid}-0")]);
    }

    /// R31 — a link or a regular file where the temporary directory belongs
    /// refuses, naming it, and nothing is written through it.
    #[test]
    fn r31_a_link_or_a_file_at_the_temporary_directory_refuses_and_writes_nothing_through_it() {
        let outside = TempDir::new().unwrap();
        for make in [
            (|fx: &Fx, outside: &Path| {
                std::os::unix::fs::symlink(outside, fx.tmp_dir()).unwrap();
            }) as fn(&Fx, &Path),
            |fx: &Fx, _outside: &Path| fs::write(fx.tmp_dir(), "bytes").unwrap(),
        ] {
            let fx = Fx::new();
            let rel = fx.put_wt("x/n.md", "a note\n");
            fs::create_dir_all(fx.store().join("x")).unwrap();
            make(&fx, outside.path());
            let files = [rel];
            let plan = classify(&fx.ctx(), &files);
            let mut harvest = Harvest::default();
            let why = apply(&fx.ctx(), &plan, &mut harvest).unwrap_err();
            assert!(why.contains(".claude/.puck-carry-tmp"), "{why}");
            assert!(harvest.written.is_empty());
            assert!(!fx.store().join("x/n.md").exists());
            assert!(entries(outside.path()).is_empty());
        }
    }

    /// R30 / R29 — the empty population returns at once with R35's proof: no
    /// lock, no directory under the git directory, nothing written.
    #[test]
    fn r29_an_empty_population_returns_a_proof_and_takes_no_lock() {
        let fx = git_fx();
        let carried = carry(fx.primary.path(), fx.worktree.path(), None).unwrap();
        assert_eq!(carried.report.population, 0);
        assert_eq!(carried.proof.worktree(), Some(fx.worktree.path()));
        assert_eq!(carried.proof.primary(), fx.primary.path());
        assert!(!fx.primary.path().join(".git").join(PLUGIN).exists());
        assert!(!fx.primary.path().join(".claude").exists());
    }

    /// R29, unit (APFS refuses a non-UTF-8 name, R30): the key test refuses
    /// the basename bytes `a`, `0xff`, `b` and `a`, `0x0a`, `b`, and accepts
    /// `agent-abc123` and `café`. It is given the basename as bytes.
    #[test]
    fn r29_the_key_test_refuses_names_that_cannot_be_printed() {
        let under = |name: &[u8]| Path::new("/r/.claude/worktrees").join(OsStr::from_bytes(name));
        assert!(refuse_unprintable_key(&under(b"a\xffb")).is_err());
        assert!(refuse_unprintable_key(&under(b"a\nb")).is_err());
        refuse_unprintable_key(&under(b"agent-abc123")).unwrap();
        refuse_unprintable_key(&under("café".as_bytes())).unwrap();

        let err = refuse_unprintable_key(&under(b"wt\x1bx")).unwrap_err();
        let text = err.stderr_line();
        assert_eq!(text.lines().count(), 1, "{text:?}");
        assert!(text.starts_with("operational-failure:"), "{text}");
        assert!(text.contains("wt\\x1bx"), "{text}");
        assert!(!text.contains('\u{1b}'), "{text:?}");
        assert!(!text.contains("/r/.claude/worktrees"), "{text}");
    }

    /// R29 — `carry()` refuses a worktree whose directory name holds a control
    /// character at exit 3 before the lock and any write; the line names the
    /// key escaped and prints no root. A key holding the old temporary infix is
    /// an ordinary key now.
    #[test]
    fn r29_carry_refuses_an_unprintable_key_and_carries_one_holding_the_old_infix() {
        let primary = TempDir::new().unwrap();
        Repository::init(primary.path()).unwrap();
        let holder = TempDir::new().unwrap();
        let wt = holder.path().join("wt\u{1b}x");
        fs::create_dir(&wt).unwrap();
        Repository::init(&wt).unwrap();
        fs::write(wt.join(".gitignore"), ".claude/\n").unwrap();
        put(&wt, ".claude/agent-memory/x/n.md", "a note\n");

        let err = carry(primary.path(), &wt, None).unwrap_err();
        assert_eq!(err.exit_code(), 3, "{err:?}");
        let text = err.stderr_line();
        assert_eq!(text.lines().count(), 1, "{text:?}");
        assert!(text.contains("wt\\x1bx"), "{text}");
        assert!(!text.contains('\u{1b}'), "{text:?}");
        assert!(
            !text.contains(&holder.path().display().to_string()),
            "{text}"
        );
        assert!(!primary.path().join(".claude").exists());
        assert!(!primary.path().join(".git").join(PLUGIN).exists());

        let infix = holder.path().join("wt.puck-carry-tmp-1");
        fs::create_dir(&infix).unwrap();
        Repository::init(&infix).unwrap();
        fs::write(infix.join(".gitignore"), ".claude/\n").unwrap();
        put(&infix, ".claude/agent-memory/x/n.md", "a note\n");
        put(primary.path(), ".claude/agent-memory/x/n.md", "other\n");
        let carried = carry(primary.path(), &infix, None).unwrap();
        assert_eq!(carried.report.conflicts, 1);
        assert!(
            primary
                .path()
                .join(".claude/agent-memory/x/n.carried-wt.puck-carry-tmp-1.md")
                .exists()
        );
    }

    #[test]
    fn the_key_is_the_worktree_directorys_basename() {
        assert_eq!(
            key_of(Path::new("/r/.claude/worktrees/agent-abc123")),
            "agent-abc123"
        );
        assert_eq!(key_of(Path::new("/r/.claude/worktrees/h")), "h");
    }
}
