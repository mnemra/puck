//! `#3336` R11/R15: `docs`'s `--check` orchestration — the read/report
//! half T8 owns (plan D10). Walks the selected sets' sources, fetches
//! each through the injected [`Fetcher`] (bounded by the injected
//! [`Clock`], via [`fetch_bounded`]), and builds R15's per-source and
//! per-set report lines. [`run`] **never writes**: it only *reads* an
//! existing cached file, when one exists, to decide
//! `NEW`/`unchanged`/`CHANGED` — keyed on that file alone, never on a
//! manifest (R15, revision 5 Gap D), so `--check` against a fresh state
//! directory reports every successful source `NEW` with no manifest in
//! sight.
//!
//! `#3336` T9 (run 1 of 2, plan D10) adds [`run_writing`]: the same
//! set/source walk and the same per-source/per-set report shape, but a
//! successful fetch is written atomically into `<state>/docs/<set>/`
//! and each set's [`crate::manifest::Manifest`] is rebuilt and written
//! last (R18), with R20's provenance line on every `CHANGED` and R15's
//! `diff:` line after every set.
//!
//! `#3336` T9 run 2 closes the three pieces run 1 left: [`run_writing`]
//! now acquires [`crate::lock::acquire`]'s exclusive advisory lock on
//! `<state>/lock` BEFORE the per-set loop (before the first fetch, R19)
//! and holds it for the rest of the function's body (an RAII
//! [`crate::lock::Guard`], released on return — after the commit on
//! every path that reaches one, earlier on any operational failure that
//! aborts the run first); sweeps any stale `.tmp-*` orphan under
//! `<state>/docs/` once the lock is held and before any fetch (see
//! [`sweep_temp_files`]'s own doc for why no age threshold is needed
//! here, unlike `delta.rs`'s); and, after every set has been processed,
//! opens or initializes the docs cache's own git repository
//! ([`crate::repo::open_or_init`]) and stages-and-commits it
//! ([`crate::repo::stage_and_commit`]) with R14's `refresh <date>:
//! <clauses>` message, built from each processed set's own `+new
//! ~changed !failed` counts — distinct from R15's `changed` (which
//! conflates `NEW` and `CHANGED`; R14's message does not).
//!
//! `Inputs.sources: &SourcesFile` is the only way a URL reaches a
//! [`Fetcher`] here: [`crate::sources::SourcesFile`] is constructible
//! only by [`crate::sources::parse`] (R13), so nothing upstream of this
//! module can hand it a raw path or bare text — R13's own text: "the
//! `docs` orchestration accepts [the validated type], never a path or a
//! text".
//!
//! `#3336` T10 adds a third, independent orchestration for R11's
//! `--index` half: [`resolve_indexed_set`] and [`run_index`]. It shares
//! the `Fetcher`/`Clock` seam [`run`] and [`run_writing`] use but touches
//! neither `state_dir` nor the lock — `--index` fetches exactly one URL
//! (the set's own `index`, never a tracked source) and writes nothing.
//!
//! `#3336` T11 adds R21's own end-of-run report: [`run_writing`] now ends
//! its output, when any source failed, with `failing since <date>: <url>`
//! per source that has failed in every run since its last success (or has
//! never succeeded), followed by the fixed edit-and-deploy sentence — see
//! [`load_failing_since`]'s own doc for why that streak-start date is
//! persisted in a small sidecar file beside `MANIFEST.json` rather than
//! inside it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{SecondsFormat, Utc};
use sha2::{Digest, Sha256};

use crate::fetch::{Clock, FETCH_TIMEOUT, FetchError, Fetcher, fetch_bounded};
use crate::manifest::{self, Manifest, SourceEntry};
use crate::sources::{Set, SourcesFile};

/// What `docs` needs to run (F21: every field an ordinary, injectable
/// option, never a test-only seam). `selected` names the requested sets
/// by name; empty means every declared set (R11). By the time this is
/// constructed, an unknown requested name has already been rejected by
/// [`validate_selection`] — a name in `selected` that matches nothing in
/// `sources.sets` is silently unmatched here rather than erroring a
/// second time.
pub struct Inputs<'a> {
    pub sources: &'a SourcesFile,
    pub selected: &'a [String],
    pub fetcher: Arc<dyn Fetcher>,
    pub clock: &'a dyn Clock,
    pub state_dir: &'a Path,
    /// `--check`: fetch and report, write nothing (R11). [`run`] always
    /// treats this as `true` — it decides only whether the closing
    /// `--check: nothing written.` line is printed. [`run_writing`]
    /// (`#3336` T9) never reads this field at all: calling that function
    /// at all already means "may write", so there is nothing left for a
    /// boolean on this struct to add for it.
    pub check: bool,
}

/// A completed `docs --check` run: the full R15 report, ready to print
/// verbatim, and whether any source failed (R15's exit-1 judgment).
#[derive(Debug)]
pub struct Outcome {
    pub stdout: String,
    pub any_failed: bool,
}

/// R11: "an unknown name is exit 2 naming the known sets" — every known
/// set name, in declared order, for the caller (`cmd/puck/upstream.rs`)
/// to print. `cmd/puck/upstream.rs` calls [`validate_selection`] before
/// `--check`/`--sources` are even consulted, so an unknown set name is
/// rejected regardless of which other flags are present (S-DOCS-2).
pub struct UnknownSet {
    pub known: Vec<String>,
}

impl UnknownSet {
    /// The stderr message: names every known set, comma-joined, so a
    /// caller with a typo sees the full list rather than just "not
    /// found".
    #[must_use]
    pub fn message(&self) -> String {
        format!("unknown set name; known sets: {}", self.known.join(", "))
    }
}

/// Validates every name in `selected` against `sources`'s declared sets.
/// Empty `selected` always passes (R11: "with no set names it refreshes
/// every declared set").
///
/// # Errors
///
/// Returns [`UnknownSet`], naming every known set, on the first name in
/// `selected` that matches none of them.
pub fn validate_selection(sources: &SourcesFile, selected: &[String]) -> Result<(), UnknownSet> {
    let known: Vec<String> = sources.sets().iter().map(|set| set.name.clone()).collect();
    for name in selected {
        if !known.contains(name) {
            return Err(UnknownSet { known });
        }
    }
    Ok(())
}

// ─── `#3336` T10: `docs --index <set>` (R11's index half) ───
//
// A third orchestration, distinct from `run`/`run_writing`: it fetches
// exactly one URL (the set's own `index`, never a tracked source), never
// touches `state_dir`, never writes, and never takes R19's lock (R11:
// "`--index` writes nothing").

/// A [`Set`] already known to carry an `index` URL. [`resolve_indexed_set`]
/// is the only way to build one, so nothing downstream ever needs to
/// re-check `set.index.is_some()` or `.unwrap()`/`.expect()` an
/// `Option<String>` a second time — the same "the type carries the proof,
/// not a convention a caller must recall" shape [`SourcesFile`] already
/// uses for R13/R16.
pub struct IndexedSet<'a> {
    pub set: &'a Set,
    pub index_url: &'a str,
}

/// Resolves `name` against `sources`'s declared sets and confirms it
/// carries an `index` URL — both checked before any [`Fetcher`] exists
/// (R26: S-DOCS-4 is kind `t` for exactly this reason, per the plan's own
/// F-1 finding). Self-contained on purpose: earlier revisions folded "no
/// such set" and "that set has no `index`" onto the same
/// `IndexError::NoIndex`, reasoning that the caller always runs
/// [`validate_selection`] first — but that precondition lives only in
/// `cmd/puck/upstream.rs`'s own call order, which nothing here enforces,
/// and a future caller (a test, T11, T12) that reaches this function
/// directly has no way to know it exists. `no-index` would then be
/// reported for a set that was never declared at all — the exact "a
/// lookup that resolves proves something exists under that key, never
/// that it is the thing the key was meant to name" failure. Caught in
/// review before this landed; fixed by giving the two conditions their
/// own [`IndexError`] variants, so this function is correct standing
/// alone regardless of what a caller checked first — and
/// `cmd/puck/upstream.rs`'s own `validate_selection` call became
/// redundant with this fix and was removed rather than kept as a second,
/// now-pointless check.
///
/// # Errors
///
/// [`IndexError::UnknownSet`] (S-DOCS-2's own message) when `name`
/// resolves to no declared set; [`IndexError::NoIndex`] (R11's
/// `no-index`, S-DOCS-4) when it resolves to a set with no `index`
/// declared.
pub fn resolve_indexed_set<'a>(
    sources: &'a SourcesFile,
    name: &str,
) -> Result<IndexedSet<'a>, IndexError> {
    let set = sources
        .sets()
        .iter()
        .find(|set| set.name == name)
        .ok_or_else(|| IndexError::UnknownSet {
            known: sources.sets().iter().map(|set| set.name.clone()).collect(),
        })?;
    let index_url = set.index.as_deref().ok_or_else(|| IndexError::NoIndex {
        name: name.to_string(),
    })?;
    Ok(IndexedSet { set, index_url })
}

/// What one `docs --index` run needs (R11). No `state_dir`: this mode
/// never reads or writes the cache.
pub struct IndexInputs<'a> {
    pub indexed: IndexedSet<'a>,
    pub fetcher: Arc<dyn Fetcher>,
    pub clock: &'a dyn Clock,
}

/// A completed `docs --index` run: the report, ready to print verbatim.
#[derive(Debug)]
pub struct IndexOutcome {
    pub stdout: String,
}

/// Every way `docs --index` is refused, both raised by
/// [`resolve_indexed_set`] before any fetch except
/// [`Fetch`](Self::Fetch). [`UnknownSet`](Self::UnknownSet) and
/// [`NoIndex`](Self::NoIndex) are kept as DISTINCT variants rather than
/// one shared "nothing to diff against" case — see
/// [`resolve_indexed_set`]'s own doc for the review finding that named
/// why the fold was wrong. [`Fetch`](Self::Fetch)'s shape — exit 3,
/// `index-unavailable`, the underlying `FetchError` reported on an R15
/// state line with `<file>` rendered as the literal `index` — is now R11
/// itself (revision 8, `#3655`): the divergence from a tracked source's
/// own exit 1 is deliberate, since `--index` with an unfetchable index has
/// nothing to print, the same shape `changelog-unavailable` already has,
/// not a per-source `FAIL` row's.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    /// Mirrors [`UnknownSet`]'s own message text exactly (S-DOCS-2's
    /// wording, reused rather than duplicated with different phrasing):
    /// `name` resolves to no declared set at all. Distinct from
    /// [`NoIndex`](Self::NoIndex) — "no such set" and "that set has no
    /// index" are different claims even though both are exit 2 today.
    #[error("unknown set name; known sets: {}", known.join(", "))]
    UnknownSet { known: Vec<String> },
    #[error("set {name:?} has no index URL to diff against")]
    NoIndex { name: String },
    /// R11 (revision 8): `index_url` is the URL that could not be
    /// fetched, carried so [`Self::stderr_line`] can print it on its own
    /// leading line ahead of the R15-shaped `FAIL` line `source` renders.
    #[error("index for {name:?} ({index_url}): {source}")]
    Fetch {
        name: String,
        index_url: String,
        #[source]
        source: FetchError,
    },
}

impl IndexError {
    /// §6.5-style reason id: `None` for
    /// [`UnknownSet`](Self::UnknownSet), matching `UnknownSet::message`'s
    /// own bare-message convention (no `<id>:` prefix, the same shape
    /// `validate_selection`'s caller already prints); R11's own
    /// `no-index` for [`NoIndex`](Self::NoIndex); R11's own
    /// `index-unavailable` for [`Fetch`](Self::Fetch) (revision 8,
    /// `#3655`) — the VERB-level reason ("the index could not be read at
    /// all"), distinct from the per-source `FetchError::reason_id` that
    /// still appears, unchanged, inside the `FAIL` line
    /// [`Self::stderr_line`] renders.
    #[must_use]
    pub fn reason_id(&self) -> Option<&'static str> {
        match self {
            Self::UnknownSet { .. } => None,
            Self::NoIndex { .. } => Some("no-index"),
            Self::Fetch { .. } => Some("index-unavailable"),
        }
    }

    /// R11/R15's exit-code table: `2` for `UnknownSet`/`no-index`
    /// (usage/config — the set was misnamed or misconfigured), `3` for a
    /// fetch failure (operational — R11 revision 8, `#3655`: the verb has
    /// no report to print, `changelog-unavailable`'s shape, not a
    /// per-source row's).
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::UnknownSet { .. } | Self::NoIndex { .. } => 2,
            Self::Fetch { .. } => 3,
        }
    }

    /// R11 (revision 8): [`Self::Fetch`] prints
    /// `index-unavailable: <index url>` on its own line, followed by the
    /// R15 state line that URL would receive as a source — `<file>`
    /// rendered as the literal `index` — and, when the underlying
    /// [`FetchError`] defines one, its indented `error=` line. Every other
    /// variant keeps the plain `<id>: <message>`/bare-message shape R15's
    /// other single-line refusals already use.
    #[must_use]
    pub fn stderr_line(&self) -> String {
        if let Self::Fetch {
            index_url, source, ..
        } = self
        {
            let mut lines = format!("index-unavailable: {index_url}\n");
            push_fail_lines(&mut lines, source, "index", index_url);
            return lines.trim_end_matches('\n').to_string();
        }
        match self.reason_id() {
            Some(id) => format!("{id}: {self}"),
            None => self.to_string(),
        }
    }
}

/// R11: fetches `inputs.indexed`'s own `index` URL (through
/// [`fetch_bounded`]/[`classify`] — the same R16-checked, R17-classified
/// path every other fetch in this crate uses, bounded the same 30 s), then
/// [`extract_published_slugs`]'s every URL beginning with the set's
/// `prefix` and ending with its `suffix`, and reports which of those
/// slugs are absent from the set's own `docs` list and its `aliases` —
/// checked against BOTH an alias's key (an old, renamed slug that is
/// still "known", just under a different current name) and its value (the
/// slug it now resolves to), since R11's text names "the set's `docs` and
/// its `aliases`" as one combined "already known" pool, not one specific
/// half of the alias table. Never touches a state directory, a cache file
/// or a manifest — `--index` writes nothing (R11).
///
/// # Errors
///
/// [`IndexError::Fetch`] when the index URL itself could not be fetched —
/// R11, revision 8 (`#3655`).
pub fn run_index(inputs: IndexInputs<'_>) -> Result<IndexOutcome, IndexError> {
    let set = inputs.indexed.set;
    let body = fetch_bounded(
        inputs.fetcher,
        inputs.indexed.index_url,
        inputs.clock,
        FETCH_TIMEOUT,
    )
    .map_err(|source| IndexError::Fetch {
        name: set.name.clone(),
        index_url: inputs.indexed.index_url.to_string(),
        source,
    })?;
    let body_text = String::from_utf8_lossy(&body);

    let prefix = set.prefix.as_deref().unwrap_or_default();
    let suffix = set.suffix.as_deref().unwrap_or_default();
    let published = extract_published_slugs(&body_text, prefix, suffix);

    let mut known: BTreeSet<&str> = set.docs.iter().map(String::as_str).collect();
    for (alias, canonical) in &set.aliases {
        known.insert(alias.as_str());
        known.insert(canonical.as_str());
    }

    let untracked: Vec<&str> = published
        .iter()
        .map(String::as_str)
        .filter(|slug| !known.contains(slug))
        .collect();

    let mut stdout = format!("PUBLISHED BUT UNTRACKED ({})\n", untracked.len());
    for slug in &untracked {
        stdout.push_str(&format!("  {slug}\n"));
    }

    Ok(IndexOutcome { stdout })
}

/// R11: extracts every URL in `body` that begins with `prefix` and ends
/// with `suffix`, returning the SLUG each one carries — the inverse of
/// [`crate::sources`]'s own slug expansion (`prefix + slug + suffix`).
/// Returns an empty set when `prefix` or `suffix` is empty (a set with an
/// `index` but no `prefix`/`suffix` declared has nothing this function can
/// bound a slug with — R13 already refuses a `docs` slug list without
/// both, but `index` alone, with neither, is not itself a schema
/// violation; not spec-tested, so treated as "extracts nothing" rather
/// than guessed at further).
///
/// Design choice, unpinned by R11's own text (dogfooder-default,
/// revisitable): a candidate URL is the maximal run of characters this
/// function considers "URL-safe" — ASCII letters and digits, plus
/// `-_./:` — starting at each `prefix` match. That is wide enough to
/// span `prefix` itself (every compiled prefix contains `://`) through a
/// slug and `suffix`, and narrow enough that Markdown's own link
/// delimiters (`[]()<>"'` and whitespace) always end a capture — the
/// shape a real `index` URL (an `llms.txt`-style file) is expected to
/// return — without this function parsing Markdown itself. Revisit if a
/// real index body is observed using a delimiter this charset doesn't
/// stop at.
///
/// Each iteration advances the search position by `prefix.len()` alone,
/// never past the whole captured candidate — a capture that runs past
/// where a real URL ends (nothing delimits two URLs typed back-to-back,
/// with no separator at all, since `:` and `/` are both URL-safe) can
/// still end in `suffix` and yield one garbled slug spanning both; only
/// advancing by `prefix.len()` lets the loop revisit and correctly
/// extract a second `prefix` occurrence embedded inside that same
/// over-long run. Caught in review before this landed: advancing past
/// the whole candidate silently dropped that embedded second slug
/// instead of merely mis-extracting the first
/// (`tests::does_not_swallow_an_embedded_url_after_a_garbled_capture`,
/// below).
fn extract_published_slugs(body: &str, prefix: &str, suffix: &str) -> BTreeSet<String> {
    let mut slugs = BTreeSet::new();
    if prefix.is_empty() || suffix.is_empty() {
        return slugs;
    }
    let mut search_from = 0_usize;
    while let Some(relative) = body.get(search_from..).and_then(|rest| rest.find(prefix)) {
        let start = search_from + relative;
        let candidate = body.get(start..).unwrap_or_default();
        let end = candidate
            .char_indices()
            .find(|(_, c)| !is_url_safe(*c))
            .map_or(candidate.len(), |(index, _)| index);
        let token = candidate.get(..end).unwrap_or_default();
        if let Some(slug) = token
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
            && !slug.is_empty()
        {
            slugs.insert(slug.to_string());
        }
        search_from = start + prefix.len();
    }
    slugs
}

/// The charset [`extract_published_slugs`] treats as part of a candidate
/// URL — see that function's own doc for why this exact set.
fn is_url_safe(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':')
}

/// R15's per-source classification, keyed on the cached file alone.
/// Private: an implementation detail of [`run`]'s line-building, not part
/// of this module's contract.
enum SourceState {
    New(Vec<u8>),
    Unchanged(Vec<u8>),
    Changed {
        body: Vec<u8>,
        old_sha_prefix: String,
    },
    Fail(FetchError),
}

/// Runs one `--check` pass over every selected set (R11, R15). Never
/// writes to disk.
#[must_use]
pub fn run(inputs: &Inputs<'_>) -> Outcome {
    let sets: Vec<&Set> = inputs
        .sources
        .sets()
        .iter()
        .filter(|set| inputs.selected.is_empty() || inputs.selected.contains(&set.name))
        .collect();

    let mut stdout = String::new();
    let mut any_failed = false;

    for set in sets {
        let cache_dir = inputs.state_dir.join("docs").join(&set.name);
        let mut tracked = 0_usize;
        let mut changed = 0_usize;
        let mut failed = 0_usize;
        let mut lines = String::new();

        for entry in &set.urls {
            tracked += 1;
            let cache_path = cache_dir.join(&entry.file);
            let state = fetch_and_classify(
                Arc::clone(&inputs.fetcher),
                &entry.url,
                inputs.clock,
                &cache_path,
            );

            match &state {
                SourceState::New(body) => {
                    changed += 1;
                    push_state_line(&mut lines, "NEW", &entry.file, body.len());
                }
                SourceState::Unchanged(body) => {
                    push_state_line(&mut lines, "unchanged", &entry.file, body.len());
                }
                SourceState::Changed {
                    body,
                    old_sha_prefix,
                } => {
                    changed += 1;
                    push_state_line(
                        &mut lines,
                        &format!("CHANGED (was {old_sha_prefix})"),
                        &entry.file,
                        body.len(),
                    );
                }
                SourceState::Fail(err) => {
                    failed += 1;
                    any_failed = true;
                    push_fail_lines(&mut lines, err, &entry.file, &entry.url);
                }
            }
        }

        stdout.push_str(&format!(
            "[{}] {tracked} tracked, {changed} changed, {failed} failed\n",
            set.name
        ));
        stdout.push_str(&lines);
    }

    if inputs.check {
        stdout.push_str("--check: nothing written.\n");
    }

    Outcome { stdout, any_failed }
}

/// Every way [`run_writing`] can fail operationally (R15 §6.1/§6.5: exit
/// 3). §6.5's closed table names a reason id for every fetch-
/// classification and verb-level outcome; `cache unwritable` and `commit
/// failed` are named only in R15's and §6.1's PROSE, with no
/// `<reason-id>` of their own — same gap class T5 and T6 already flagged
/// for `delta`'s and `ack`'s own unlisted usage refusals (see this
/// crate's completion-report history), not filled in here since
/// inventing one would be a spec change, not an implementer's call.
/// [`Locked`](Self::Locked) is the one exception: §6.5's table names
/// `locked` explicitly (R19), so it is the only variant whose
/// [`RunError::reason_id`] returns `Some`.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{path}: {message}")]
    CacheUnwritable { path: PathBuf, message: String },
    /// R19: the exclusive advisory lock on `<state>/lock` was not
    /// acquired within [`crate::lock`]'s bound. §6.5's `locked` reason
    /// id.
    #[error("the docs cache is locked by another writing run")]
    Locked,
    /// R14: the docs cache's git repository could not be opened,
    /// initialized, staged or committed.
    #[error("{message}")]
    CommitFailed { message: String },
}

impl RunError {
    fn cache_unwritable(path: &Path, message: String) -> Self {
        Self::CacheUnwritable {
            path: path.to_path_buf(),
            message,
        }
    }

    /// Maps a lock-acquisition failure onto this type: contention becomes
    /// [`Self::Locked`] (the §6.5 reason id); any other failure to even
    /// open the lock file is folded into the same "operational,
    /// unwritable" family every other cache I/O failure here uses.
    fn from_lock_error(err: crate::lock::LockError) -> Self {
        match err {
            crate::lock::LockError::Locked => Self::Locked,
            crate::lock::LockError::Unavailable { path, message } => {
                Self::cache_unwritable(&path, message)
            }
        }
    }

    /// §6.5's reason id, where the table gives one — see this type's own
    /// doc for which variants return `None` and why.
    #[must_use]
    pub fn reason_id(&self) -> Option<&'static str> {
        match self {
            Self::CacheUnwritable { .. } | Self::CommitFailed { .. } => None,
            Self::Locked => Some("locked"),
        }
    }

    /// §6.1's exit-code table: `3`, operational, for every variant.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::CacheUnwritable { .. } | Self::Locked | Self::CommitFailed { .. } => 3,
        }
    }

    #[must_use]
    pub fn stderr_line(&self) -> String {
        match self.reason_id() {
            Some(id) => format!("{id}: {self}"),
            None => self.to_string(),
        }
    }
}

/// Turns `--check` into a run that WRITES. Same set/source walk and the
/// same per-source/per-set report shape as [`run`], but every successful
/// fetch is written atomically into `<state>/docs/<set>/` (R18), each
/// set's manifest is rebuilt from its previous copy (when one exists —
/// see [`manifest::load`]'s own doc for why a genuinely unreadable
/// previous manifest is an operational failure here rather than a silent
/// reset) and written last (R18), a `CHANGED` line carries R20's
/// provenance line, and R15's `diff:` line prints, after every set, for
/// each one that had at least one `CHANGED` source. Set selection (R11:
/// no names refreshes every declared set; names restrict to those)
/// reuses the same filter [`run`] does.
///
/// `#3336` T9 run 2 (R14, R19): before any of the above, this function
/// creates `<state>/` if needed and acquires [`crate::lock`]'s exclusive
/// advisory lock on `<state>/lock` — before the first fetch, per R19 —
/// binding it to a local so it is held for the rest of this function's
/// body (dropped, and so released, on every return path: after the
/// commit on success, earlier if an operational error aborts the run
/// first). Once held, [`sweep_temp_files`] clears any stale `.tmp-*`
/// orphan under `<state>/docs/`. After every set has been processed,
/// [`crate::repo::open_or_init`] and [`crate::repo::stage_and_commit`]
/// commit the whole cache — R14's `refresh <date>: <clauses>` message,
/// one clause per processed set, built from THIS run's own `+new
/// ~changed !failed` counts (distinct from R15's `changed`, which
/// conflates `NEW` and `CHANGED` for the per-set report line above; R14's
/// message does not). The comma-separated join between clauses when more
/// than one set is refreshed in the same run is this implementation's own
/// choice — the spec's own worked examples (S-GIT-1/2/3) only ever show a
/// single clause, so the multi-set case is unpinned.
///
/// # `#3336` T9 write decision 1 — an empty 200 body is written like any
/// other successful fetch
///
/// R17's closed classification (`classify`, this crate's `fetch` module)
/// has no minimum-body-size rule, and §6.5 is a closed reason
/// vocabulary an implementer may not extend (the same constraint T5/F-3
/// and the spec's own revision 5 both hold to: adding a new fetch-outcome
/// reason such as `empty-body` is the spec author's call). So a 0-byte
/// 200 response classifies as an ordinary success and this function
/// writes it exactly like any other body, even over a non-empty
/// previously-cached file (reported as `CHANGED (was <sha>)`, same as
/// any other content change). **Named as a residual, not silently
/// accepted as fine forever**: if a real source is ever observed
/// returning a transient empty 200, the fix is a spec revision opening
/// §6.5 to a new reason id — not a guess made inside this function.
///
/// # Errors
///
/// [`RunError`] on an operational failure: the advisory lock was not
/// acquired within its bound ([`RunError::Locked`], R19), a set's cache
/// directory could not be created, an already-cached file exists but
/// could not be read for a reason other than "does not exist" (`#3336`
/// T9 write decision 2, below), a body could not be written or renamed
/// into place, a previous manifest exists but could not be read, a
/// manifest could not be written, or the docs cache's git repository
/// could not be opened, initialized, staged or committed
/// ([`RunError::CommitFailed`], R14). The whole run stops at the first
/// one — matching `delta`'s and `ack`'s own operational-failure
/// discipline (one unwritable path aborts the command; it does not skip
/// ahead and keep going).
///
/// # `#3336` T9 write decision 2 — a genuine cache-read error is an
/// operational failure here, not "absent"
///
/// `--check`'s own classification (`fetch_and_classify`, below) folds
/// ANY read error on the cached file — including a permissions failure —
/// into "no cached file" (`NEW`), and says so in its own doc comment as
/// safe only because nothing on that path ever writes. Once writing is
/// live, that fold would let this function overwrite a file it could
/// not even read, on a path whose actual state it does not understand.
/// So here: `ErrorKind::NotFound` alone means "no cached file yet"
/// (proceed as `NEW`); any other read error is [`RunError::CacheUnwritable`]
/// and stops the whole run (control-integrity CI1 — an inability to
/// evaluate existing state is a deny, not a guess).
pub fn run_writing(inputs: &Inputs<'_>, binary_version: &str) -> Result<Outcome, RunError> {
    std::fs::create_dir_all(inputs.state_dir).map_err(|source| {
        RunError::cache_unwritable(
            inputs.state_dir,
            format!("creating {}: {source}", inputs.state_dir.display()),
        )
    })?;
    // R19: acquired before the first fetch below, held (an RAII guard —
    // never read past this point, hence `_lock`) until this function
    // returns, whichever path that is.
    let _lock =
        crate::lock::acquire(&inputs.state_dir.join("lock")).map_err(RunError::from_lock_error)?;

    let docs_dir = inputs.state_dir.join("docs");
    sweep_temp_files(&docs_dir);

    let sets: Vec<&Set> = inputs
        .sources
        .sets()
        .iter()
        .filter(|set| inputs.selected.is_empty() || inputs.selected.contains(&set.name))
        .collect();

    let run_date = Utc::now().format("%Y-%m-%d").to_string();
    let mut stdout = String::new();
    let mut any_failed = false;
    let mut changed_sets: Vec<String> = Vec::new();
    let mut set_summaries: Vec<SetRefreshSummary> = Vec::new();
    // R21, `#3336` T11: `(url, since-date)` for every source failing THIS
    // run, across every set processed — the report at the very end of
    // this function's output.
    let mut failing_report: Vec<(String, String)> = Vec::new();

    for set in sets {
        let cache_dir = docs_dir.join(&set.name);
        std::fs::create_dir_all(&cache_dir).map_err(|source| {
            RunError::cache_unwritable(
                &cache_dir,
                format!("creating {}: {source}", cache_dir.display()),
            )
        })?;

        let manifest_path = cache_dir.join("MANIFEST.json");
        let mut sources_map: BTreeMap<String, SourceEntry> = match manifest::load(&manifest_path) {
            Ok(Some(existing)) => existing.sources,
            Ok(None) => BTreeMap::new(),
            Err(err) => return Err(RunError::cache_unwritable(&manifest_path, err.to_string())),
        };

        let run_time = now_iso();
        let mut tracked = 0_usize;
        let mut changed = 0_usize;
        let mut failed = 0_usize;
        // R14's own `+new ~changed !failed` counters — distinct from
        // `changed` above (R15's, which counts `NEW` and `CHANGED`
        // together for the per-set report line).
        let mut new_count = 0_usize;
        let mut changed_count = 0_usize;
        let mut lines = String::new();
        let mut not_found: Vec<String> = Vec::new();
        let mut set_changed = false;

        for entry in &set.urls {
            tracked += 1;
            let cache_path = cache_dir.join(&entry.file);
            let outcome = fetch_and_write(
                Arc::clone(&inputs.fetcher),
                &entry.url,
                inputs.clock,
                &cache_path,
            )?;

            match outcome {
                WriteOutcome::New { body, sha256 } => {
                    changed += 1;
                    new_count += 1;
                    push_state_line(&mut lines, "NEW", &entry.file, body.len());
                    sources_map.insert(
                        entry.url.clone(),
                        SourceEntry {
                            file: entry.file.clone(),
                            sha256: Some(sha256),
                            bytes: Some(body.len() as u64),
                            http: Some(200),
                            fetched: Some(run_time.clone()),
                        },
                    );
                }
                WriteOutcome::Unchanged { body, sha256 } => {
                    push_state_line(&mut lines, "unchanged", &entry.file, body.len());
                    sources_map.insert(
                        entry.url.clone(),
                        SourceEntry {
                            file: entry.file.clone(),
                            sha256: Some(sha256),
                            bytes: Some(body.len() as u64),
                            http: Some(200),
                            fetched: Some(run_time.clone()),
                        },
                    );
                }
                WriteOutcome::Changed {
                    body,
                    sha256,
                    old_sha_prefix,
                } => {
                    changed += 1;
                    changed_count += 1;
                    set_changed = true;
                    push_state_line(
                        &mut lines,
                        &format!("CHANGED (was {old_sha_prefix})"),
                        &entry.file,
                        body.len(),
                    );
                    push_provenance_line(&mut lines, &entry.url, &run_time, &sha256);
                    sources_map.insert(
                        entry.url.clone(),
                        SourceEntry {
                            file: entry.file.clone(),
                            sha256: Some(sha256),
                            bytes: Some(body.len() as u64),
                            http: Some(200),
                            fetched: Some(run_time.clone()),
                        },
                    );
                }
                WriteOutcome::Fail(err) => {
                    failed += 1;
                    any_failed = true;
                    push_fail_lines(&mut lines, &err, &entry.file, &entry.url);
                    not_found.push(entry.url.clone());
                }
            }
        }

        // R21, `#3336` T11: carries each currently-failing source's streak
        // forward (or starts it today — see [`load_failing_since`]'s own
        // doc on why run 1's own failure already qualifies), and clears
        // any source that succeeded this run.
        let mut failing_since = load_failing_since(&cache_dir);
        for entry in &set.urls {
            if not_found.contains(&entry.url) {
                let since = failing_since
                    .entry(entry.url.clone())
                    .or_insert_with(|| run_date.clone())
                    .clone();
                failing_report.push((entry.url.clone(), since));
            } else {
                failing_since.remove(&entry.url);
            }
        }
        write_failing_since(&cache_dir, &failing_since)
            .map_err(|message| RunError::cache_unwritable(&cache_dir, message))?;

        let manifest = Manifest {
            run_at: run_time,
            set: set.name.clone(),
            purpose: set.purpose.clone(),
            generated_by: format!("puck upstream docs {binary_version} — do not hand-edit"),
            sources: sources_map,
            aliases: set.aliases.clone(),
            index: set.index.clone(),
            not_found,
        };
        manifest::write(&cache_dir, &manifest)
            .map_err(|message| RunError::cache_unwritable(&manifest_path, message))?;

        stdout.push_str(&format!(
            "[{}] {tracked} tracked, {changed} changed, {failed} failed\n",
            set.name
        ));
        stdout.push_str(&lines);

        if set_changed {
            changed_sets.push(set.name.clone());
        }
        set_summaries.push(SetRefreshSummary {
            name: set.name.clone(),
            new: new_count,
            changed: changed_count,
            failed,
        });
    }

    for set_name in &changed_sets {
        stdout.push_str(&format!(
            "diff: git -C {} diff HEAD~1 -- {set_name}/\n",
            docs_dir.display()
        ));
    }

    // R21, `#3336` T11: ends this run's output with every currently
    // failing source's streak, when there is at least one.
    if !failing_report.is_empty() {
        for (url, since) in &failing_report {
            stdout.push_str(&format!("failing since {since}: {url}\n"));
        }
        stdout.push_str(
            "a source that keeps failing is fixed by editing cmd/puck/upstream-sources.toml \
             and deploying\n",
        );
    }

    let message = build_commit_message(&run_date, &set_summaries);
    commit_writing_run(&docs_dir, &message)?;

    Ok(Outcome { stdout, any_failed })
}

/// R14's own `+<new> ~<changed> !<failed>` counters for one processed
/// set — a run's OWN commit-message clause, distinct from R15's `changed`
/// (the per-set report line's count, which conflates `NEW` and
/// `CHANGED`).
struct SetRefreshSummary {
    name: String,
    new: usize,
    changed: usize,
    failed: usize,
}

/// R14: `refresh <YYYY-MM-DD>: <set> +<new> ~<changed> !<failed>`, one
/// clause per processed set. The join between clauses when more than one
/// set is refreshed in the same run (`, `) is this implementation's own
/// choice — see [`run_writing`]'s own doc for why the spec leaves it
/// unpinned.
fn build_commit_message(date: &str, summaries: &[SetRefreshSummary]) -> String {
    let clauses: Vec<String> = summaries
        .iter()
        .map(|s| format!("{} +{} ~{} !{}", s.name, s.new, s.changed, s.failed))
        .collect();
    format!("refresh {date}: {}", clauses.join(", "))
}

/// R14: opens or initializes the docs cache's own git repository and
/// commits `message` — the tail of every [`run_writing`] call, whether or
/// not any source actually changed (a run whose only difference is
/// `MANIFEST.json`'s `run_at` still commits).
///
/// # Errors
///
/// [`RunError::CommitFailed`] on any `git2` failure.
fn commit_writing_run(docs_dir: &Path, message: &str) -> Result<(), RunError> {
    std::fs::create_dir_all(docs_dir).map_err(|source| {
        RunError::cache_unwritable(
            docs_dir,
            format!("creating {}: {source}", docs_dir.display()),
        )
    })?;
    let repo = crate::repo::open_or_init(docs_dir).map_err(|source| RunError::CommitFailed {
        message: format!("opening or initializing {}: {source}", docs_dir.display()),
    })?;
    crate::repo::stage_and_commit(&repo, message).map_err(|source| RunError::CommitFailed {
        message: format!("staging/committing in {}: {source}", docs_dir.display()),
    })?;
    Ok(())
}

/// R14: sweeps any stale `.tmp-*` orphan under `docs_dir` before this
/// run's own writes begin. Unlike `delta.rs::sweep_stale_temp_files`
/// (age-gated at one hour, because nothing there holds a lock across
/// concurrent writers), this sweep runs unconditionally, with no age
/// threshold: by the time this is called, [`run_writing`] already holds
/// R19's advisory lock, so any `.tmp-*` file found here cannot belong to
/// a live concurrent writer — it can only be an orphan a PRIOR run left
/// behind (e.g. a crash between a temp write and its rename). Left
/// unswept, such a file would either be committed into the cache's git
/// history (if staged) or leave `git status --porcelain` permanently
/// non-empty (if excluded from staging instead) — R14's "clean tree"
/// property would break exactly once and stay broken. Skips `.git`
/// entirely: nothing under a repository's own internals uses this
/// crate's `.tmp-<pid>` naming, and there is no reason to walk into it.
/// A sweep failure on one stray file (e.g. a permissions problem) is
/// dropped rather than aborting the run — cleaning up after a PRIOR
/// run's leftovers is not worth failing THIS one over.
fn sweep_temp_files(docs_dir: &Path) {
    fn walk(dir: &Path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().and_then(|name| name.to_str()) == Some(".git") {
                continue;
            }
            if path.is_dir() {
                walk(&path);
                continue;
            }
            let is_stale_temp = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(".tmp-"));
            if is_stale_temp {
                drop(std::fs::remove_file(&path));
            }
        }
    }
    walk(docs_dir);
}

/// `#3336` T11, R21: `<cache_dir>/FAILING-SINCE.json` — a small sidecar
/// persisting, per URL currently in an unbroken failing streak, the date
/// (`YYYY-MM-DD`) that streak began.
///
/// Deliberately NOT a field on [`Manifest`]: R18's own text says
/// `MANIFEST.json` is written "with exactly §6.4's fields", and that
/// table's schema is a LOCKED, already-tested contract from an earlier
/// task (R18's own acceptance criterion: "each manifest parses with
/// exactly §6.4's top-level keys") — this task may extend `docs`'s own
/// report, never that schema. A manifest-keyed field would not even be
/// able to hold the fact R21 needs for every case either: a source that
/// has NEVER succeeded has no entry in `sources` at all (`#3336` T9's own
/// write decision 1), yet R21 explicitly counts that source among those
/// reported ("or has never succeeded") — so the persisted fact has to
/// live somewhere a source's ABSENCE from the manifest cannot erase it.
///
/// Committed into the docs cache's own git history like every other path
/// under `<state>/docs/` (R14's `add_all(["*"])`) — an ordinary state
/// file, not a manifest; a read failure (missing, or unparseable) is
/// folded into "no streak recorded yet" rather than aborting the run —
/// this file backs a display line, not a control boundary, and a
/// genuinely corrupt `MANIFEST.json` is still `run_writing`'s own
/// [`RunError::CacheUnwritable`] regardless of what this sidecar holds.
fn load_failing_since(cache_dir: &Path) -> BTreeMap<String, String> {
    let Ok(bytes) = std::fs::read(cache_dir.join("FAILING-SINCE.json")) else {
        return BTreeMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Writes [`load_failing_since`]'s map back, atomically (temp file then
/// rename, this crate's own idiom) — or removes the sidecar entirely when
/// `map` is empty, so a state directory with no active failing streak
/// carries no stray file for `git status --porcelain` to ever see.
///
/// # Errors
///
/// A message describing a serialization, write or rename failure; the
/// caller maps it onto [`RunError::CacheUnwritable`].
fn write_failing_since(cache_dir: &Path, map: &BTreeMap<String, String>) -> Result<(), String> {
    let path = cache_dir.join("FAILING-SINCE.json");
    if map.is_empty() {
        drop(std::fs::remove_file(&path));
        return Ok(());
    }

    let tmp_path = cache_dir.join(format!("FAILING-SINCE.json.tmp-{}", std::process::id()));
    let bytes = serde_json::to_vec_pretty(map)
        .map_err(|source| format!("serializing failing-since: {source}"))?;
    std::fs::write(&tmp_path, &bytes)
        .map_err(|source| format!("writing {}: {source}", tmp_path.display()))?;
    if let Err(source) = std::fs::rename(&tmp_path, &path) {
        drop(std::fs::remove_file(&tmp_path));
        return Err(format!(
            "renaming {} to {}: {source}",
            tmp_path.display(),
            path.display()
        ));
    }
    Ok(())
}

/// What a successful, WRITTEN fetch produced — [`run_writing`]'s own
/// per-source outcome, parallel to [`SourceState`] but carrying the
/// FULL sha256 hex (R18's manifest field, R20's provenance line) rather
/// than the 12-char prefix R15's state line alone needs.
enum WriteOutcome {
    New {
        body: Vec<u8>,
        sha256: String,
    },
    Unchanged {
        body: Vec<u8>,
        sha256: String,
    },
    Changed {
        body: Vec<u8>,
        sha256: String,
        old_sha_prefix: String,
    },
    Fail(FetchError),
}

/// Fetches `url`, and on success writes the body atomically to
/// `cache_path` (R18) before classifying it against whatever was there
/// before — see [`run_writing`]'s own doc for write decision 2, the
/// reason this function's cache-read handling differs from
/// [`fetch_and_classify`]'s. The fetch timestamp itself is the caller's
/// concern (R18/S-MAN-2: "A's fetched equals THE RUN TIME" — one value
/// shared by every source a set's pass touches, not a fresh clock read
/// per source), so this function returns only the body and its hash.
///
/// # Errors
///
/// [`RunError::CacheUnwritable`] when the existing cache file could not
/// be read for a reason other than "does not exist", or when the atomic
/// write itself fails. A fetch failure is not an error from this
/// function's own point of view — it is [`WriteOutcome::Fail`], R15's
/// per-source judgment, which never touches the cache path or the
/// manifest entry at all.
fn fetch_and_write(
    fetcher: Arc<dyn Fetcher>,
    url: &str,
    clock: &dyn Clock,
    cache_path: &Path,
) -> Result<WriteOutcome, RunError> {
    let body = match fetch_bounded(fetcher, url, clock, FETCH_TIMEOUT) {
        Ok(body) => body,
        Err(err) => return Ok(WriteOutcome::Fail(err)),
    };

    let previous = match std::fs::read(cache_path) {
        Ok(existing) => Some(existing),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => {
            return Err(RunError::cache_unwritable(
                cache_path,
                format!("reading existing cache file before write: {err}"),
            ));
        }
    };

    write_body_atomically(cache_path, &body)
        .map_err(|message| RunError::cache_unwritable(cache_path, message))?;

    let sha256 = sha256_hex(&body);

    Ok(match previous {
        None => WriteOutcome::New { body, sha256 },
        Some(existing) if existing == body => WriteOutcome::Unchanged { body, sha256 },
        Some(existing) => WriteOutcome::Changed {
            body,
            sha256,
            old_sha_prefix: sha256_hex_prefix(&existing),
        },
    })
}

/// R18: writes `body` to a `.tmp-<pid>` temp file beside `final_path`,
/// then renames it into place — the same idiom [`crate::delta`]'s
/// `write_delta_file` and [`crate::stamp`]'s `write_inner` already use.
/// `final_path`'s parent directory is assumed to already exist
/// ([`run_writing`] creates each set's cache directory before this is
/// ever called).
fn write_body_atomically(final_path: &Path, body: &[u8]) -> Result<(), String> {
    let dir = final_path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = final_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("body");
    let tmp_path = dir.join(format!("{file_name}.tmp-{}", std::process::id()));

    std::fs::write(&tmp_path, body)
        .map_err(|source| format!("writing {}: {source}", tmp_path.display()))?;
    if let Err(source) = std::fs::rename(&tmp_path, final_path) {
        drop(std::fs::remove_file(&tmp_path));
        return Err(format!(
            "renaming {} to {}: {source}",
            tmp_path.display(),
            final_path.display()
        ));
    }
    Ok(())
}

/// R20: the provenance line following every `CHANGED` state line — the
/// new (just-written) fetch time and sha256, not the file's previous
/// ones. Unlike the `error=`/`error=location=` lines R17 defines, `url`
/// and `sha256` here are our OWN declared/computed values, never
/// peer-controlled text, so neither the byte filter nor the 200-byte cut
/// those lines need applies here.
fn push_provenance_line(out: &mut String, url: &str, fetched_at: &str, sha256: &str) {
    out.push_str(&format!("    {url} fetched={fetched_at} sha256={sha256}\n"));
}

/// UTC ISO-8601 seconds — the same `to_rfc3339_opts(SecondsFormat::Secs,
/// true)` idiom [`crate::stamp::write`] and [`crate::delta`]'s
/// `format_mtime` already use, read fresh here rather than threaded
/// through as an injected clock: the domain layer reading its own wall
/// clock for a provenance timestamp is the same shape those two already
/// take.
fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Fetches `url` (bounded by `clock`/[`FETCH_TIMEOUT`]) and classifies
/// the result against whatever bytes already sit at `cache_path` —
/// without writing anything (R15, keyed on the cached file alone, never
/// on a manifest).
fn fetch_and_classify(
    fetcher: Arc<dyn Fetcher>,
    url: &str,
    clock: &dyn Clock,
    cache_path: &Path,
) -> SourceState {
    match fetch_bounded(fetcher, url, clock, FETCH_TIMEOUT) {
        Ok(body) => match std::fs::read(cache_path) {
            Ok(existing) if existing == body => SourceState::Unchanged(body),
            Ok(existing) => SourceState::Changed {
                old_sha_prefix: sha256_hex_prefix(&existing),
                body,
            },
            // Any read failure — including "does not exist", the common
            // case on a fresh state directory — is treated as no cached
            // file. This path never writes (`--check` is T8's whole
            // scope), so the worst case of folding a genuine read error
            // (e.g. a permissions problem) into "absent" is a
            // wrong-but-harmless NEW line under a read-only run, never a
            // write or a security decision.
            Err(_) => SourceState::New(body),
        },
        Err(err) => SourceState::Fail(err),
    }
}

/// The full lower-hex SHA-256 of `bytes` — R18's manifest `sha256` field
/// and R20's provenance-line `sha256=` field. Matches the small local
/// `hex_encode` idiom `delta.rs` already uses
/// rather than a `hex` crate dependency for one digest per source.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The first 12 hex characters of [`sha256_hex`] — R15's `was <sha>`
/// field.
fn sha256_hex_prefix(bytes: &[u8]) -> String {
    sha256_hex(bytes).chars().take(12).collect()
}

/// R15: `  <STATE> <file> <bytes> bytes`. Not itself cut to the 200-byte
/// bound — R13 already caps `file` at 128 bytes and `bytes` is at most 8
/// digits (the 4 MiB cap), so this line is bounded by construction (the
/// spec's own arithmetic, R15's anchors); only the `error=` line R17 adds
/// carries peer- or transport-controlled text and needs an explicit cut.
fn push_state_line(out: &mut String, state: &str, file: &str, bytes: usize) {
    out.push_str(&format!("  {state} {file} {bytes} bytes\n"));
}

/// R15/R17: the `  FAIL [http=<code> ]reason=<id> <file> 0 bytes` line,
/// plus the indented `error=` line R17 requires for `transport`,
/// `redirect` and `content-type` (and no other reason — R15, Gap A;
/// revision 8 adds `content-type`, which is about a header and not a
/// status, so it joins `transport`/`redirect` on the `error=` line but
/// never gets the `http=` prefix).
fn push_fail_lines(out: &mut String, err: &FetchError, file: &str, requested_url: &str) {
    let http_prefix = match err {
        FetchError::Redirect { status, .. } | FetchError::HttpStatus { status } => {
            format!("http={status} ")
        }
        FetchError::Timeout | FetchError::SizeExceeded | FetchError::BodyHtml => String::new(),
        FetchError::ContentType { .. } => String::new(),
        FetchError::Transport { .. } => String::new(),
    };
    push_state_line(
        out,
        &format!("FAIL {http_prefix}reason={}", err.reason_id()),
        file,
        0,
    );

    match err {
        FetchError::Transport { detail } => {
            push_capped_line(out, &format!("    error={}", sanitize(detail)));
        }
        FetchError::Redirect { location, .. } => {
            let host = redirect_host(location.as_deref(), requested_url);
            push_capped_line(out, &format!("    error=location={}", sanitize(&host)));
        }
        FetchError::ContentType { value } => {
            let rendered = value.as_deref().map_or("(none)".to_string(), sanitize);
            push_capped_line(out, &format!("    error=content-type={rendered}"));
        }
        FetchError::HttpStatus { .. }
        | FetchError::Timeout
        | FetchError::SizeExceeded
        | FetchError::BodyHtml => {}
    }
}

/// R17's 200-byte bound on the `error=`/`error=location=` line: appends
/// `line`, cut to 200 bytes if longer, plus a trailing newline. `line` is
/// assumed already sanitized to pure ASCII (via [`sanitize`]) — cutting a
/// byte-filtered ASCII string on a byte index is always a char-boundary
/// cut, which cutting an un-filtered UTF-8 string is not guaranteed to
/// be.
fn push_capped_line(out: &mut String, line: &str) {
    let capped: String = line.chars().take(200).collect();
    out.push_str(&capped);
    out.push('\n');
}

/// R17: every byte outside 0x20–0x7E becomes `?`, applied at the BYTE
/// level and before any cut — so the result is pure ASCII and safe to
/// truncate by byte/char index afterward without risking a char-boundary
/// panic on a multi-byte UTF-8 sequence in the original message.
fn sanitize(raw: &str) -> String {
    raw.bytes()
        .map(|byte| {
            if (0x20..=0x7E).contains(&byte) {
                byte
            } else {
                b'?'
            }
        })
        .map(char::from)
        .collect()
}

/// R17 (revision 6 introduced the authority-only reading; revision 9,
/// `#3698`, adds the path): the redirect target for the printed
/// `error=location=<target>` line — an authority (host or `host:port`,
/// userinfo stripped, unchanged since revision 6) followed by its path,
/// cut at the first `?` or `#` and rendered exactly as sent, with no
/// percent-decoding (an encoded `%3F` stays encoded). Scheme, userinfo,
/// query and fragment are never emitted — revision 6's data-minimization
/// argument bit on the query, which stays stripped; the path is the same
/// class of peer-chosen bytes the `transport` and `content-type` `error=`
/// lines already carry under one rule, and dropping it cost the exact
/// fact the line exists to report (`#3698`: a captured `Location:
/// /docs/en/models/overview.md` rendered as bare `platform.claude.com`,
/// and a research dispatch re-derived the destination the header already
/// named). Returns the RAW (unsanitized) token; the caller applies
/// [`sanitize`] uniformly, the same filter the `transport` and
/// `content-type` details get, since a `Location` header value is bytes
/// the peer chooses.
fn redirect_host(location: Option<&str>, requested_url: &str) -> String {
    let Some(value) = location else {
        return "(none)".to_string();
    };
    if let Some((scheme, rest)) = value.split_once("://") {
        return authority_host(scheme, rest).unwrap_or_else(|| "(unparseable)".to_string());
    }
    if let Some(rest) = value.strip_prefix("//") {
        // A network-path reference (protocol-relative: `//host/path`,
        // no scheme of its own) — not one of R17's own fixtures, but the
        // same authority-extraction rule applies.
        return host_and_path(rest).unwrap_or_else(|| "(unparseable)".to_string());
    }
    // R17 names this arm for "a `/`-rooted relative reference" only — a
    // bare `docs/x.md` or an empty value is none of the four shapes R17
    // lists and is `(unparseable)`, the same as a malformed absolute or
    // network-path value. Without this guard the branch below would
    // fabricate a destination the peer never sent (revision 9 made this
    // observable: once the path is rendered, treating an arbitrary
    // non-`/`-rooted value as if it were host-relative silently drops or
    // reshapes bytes the header held, exactly the class of loss `#3698`
    // itself was filed on).
    if !value.starts_with('/') {
        return "(unparseable)".to_string();
    }
    // `requested_url` is always one of R16's allowlisted, well-formed
    // `https://` URLs, so this is expected to succeed. `value` itself is
    // already the path (it starts with `/` by construction — see
    // [`redirect_path`]'s own doc for why the same cut-at-`?`/`#` logic
    // applies unchanged).
    let Some(host) = request_host(requested_url) else {
        return "(unparseable)".to_string();
    };
    format!("{host}{}", redirect_path(value))
}

/// `scheme://rest` already split apart: an empty `scheme` (the literal
/// value `"://"`) is unparseable by construction — a valid scheme is at
/// least one character — matching R17's own fixture.
fn authority_host(scheme: &str, rest: &str) -> Option<String> {
    if scheme.is_empty() {
        return None;
    }
    host_and_path(rest)
}

/// [`host_from_authority`]'s host plus [`redirect_path`]'s path, both
/// read from the same `after_scheme_or_slashes` string — the shared tail
/// of the `scheme://` and bare `//` branches.
fn host_and_path(after_scheme_or_slashes: &str) -> Option<String> {
    let host = host_from_authority(after_scheme_or_slashes)?;
    Some(format!("{host}{}", redirect_path(after_scheme_or_slashes)))
}

/// Extracts `host` or `host:port` from an authority component (everything
/// up to the first `/`, `?` or `#`), with any `userinfo@` prefix stripped
/// (R17: "any userinfo removed"). `None` when what remains is empty.
///
/// Splits on the LAST `@` (security review finding 4), not the first: per
/// RFC 3986 the userinfo/host delimiter is the final `@` in the
/// authority, and userinfo may itself legally contain an unencoded `@`
/// only in the sense that a naive parser will find one — `split_once`
/// (first `@`) left a residual `word@host.example` for
/// `user:pw@word@host.example`, neither a host nor a `host:port`, and
/// widened the peer-controlled channel on the printed line to roughly
/// 180 bytes of arbitrary printable ASCII (whatever a real userinfo
/// component can hold) instead of just a host.
fn host_from_authority(after_scheme_or_slashes: &str) -> Option<String> {
    let authority = after_scheme_or_slashes
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

/// R17 (revision 9, `#3698`): the path RFC 3986 attaches to whatever
/// authority `s` begins with — the substring starting at the first `/`
/// that itself precedes any `?` or `#` in `s`, cut at the next `?` or `#`
/// (or the end of `s`), returned exactly as sent (no percent-decoding).
/// Empty when `s` carries no path at all: no `/` anywhere, or a `?`/`#`
/// reached before the first `/` (the authority is followed directly by a
/// query or fragment, so a later `/` — inside that query string — is not
/// a path). Works uniformly on the authority-plus-remainder string an
/// absolute or network-path `Location` carries, and on a `/`-rooted
/// relative `Location` value itself, which already starts at its own
/// path's first byte (so the "first `/`" it finds is byte 0).
fn redirect_path(s: &str) -> &str {
    let Some(slash) = s.find('/') else {
        return "";
    };
    if let Some(query_or_fragment) = s.find(['?', '#'])
        && query_or_fragment < slash
    {
        return "";
    }
    // `slash` is a byte offset `.find` returned for a single-byte ASCII
    // char, so it is always a valid `&str` char boundary — `.get` (never
    // panics) is used over `[]` indexing purely to satisfy
    // `clippy::string_slice`'s blanket rule against the indexing
    // operator, not because this offset could actually be invalid.
    let from_slash = s.get(slash..).unwrap_or_default();
    let end = from_slash.find(['?', '#']).unwrap_or(from_slash.len());
    from_slash.get(..end).unwrap_or_default()
}

/// The requesting URL's own host, for a relative redirect.
fn request_host(url: &str) -> Option<String> {
    let (_scheme, rest) = url.split_once("://")?;
    host_from_authority(rest)
}

#[cfg(test)]
mod tests {
    use super::{authority_host, extract_published_slugs, redirect_host, sanitize};

    /// R11, `#3336` T10: a caught-in-review regression. No delimiter
    /// separates two URLs typed back-to-back (`:` and `/` are both
    /// URL-safe by this function's own charset), so the first `prefix`
    /// match's capture runs straight through the second URL and still
    /// happens to end in `suffix` — one garbled slug, not a parse
    /// failure. Advancing the search position past that WHOLE captured
    /// span (rather than by `prefix.len()` alone) would then never
    /// revisit the second URL's own independently valid boundary, so it
    /// silently disappears rather than merely being mis-extracted
    /// alongside a correct one.
    #[test]
    fn does_not_swallow_an_embedded_url_after_a_garbled_capture() {
        let body = "https://code.claude.com/docs/en/onehttps://code.claude.com/docs/en/two.md";
        let slugs = extract_published_slugs(body, "https://code.claude.com/docs/en/", ".md");
        assert!(
            slugs.contains("two"),
            "the embedded second URL must still be found: {slugs:?}"
        );
    }

    /// Revision 9 (`#3698`): the path is now KEPT (not stripped), cut at
    /// the first `?` or `#` — only userinfo, query and fragment are
    /// stripped.
    #[test]
    fn redirect_host_absolute_strips_userinfo_keeps_path_strips_query_and_fragment() {
        assert_eq!(
            redirect_host(
                Some("https://user:pw@evil.example:8443/secret?k=v#f"),
                "https://code.claude.com/docs/en/x.md"
            ),
            "evil.example:8443/secret"
        );
    }

    #[test]
    fn redirect_host_relative_uses_the_requested_host_and_keeps_the_path() {
        assert_eq!(
            redirect_host(Some("/moved"), "https://code.claude.com/docs/en/x.md"),
            "code.claude.com/moved"
        );
    }

    #[test]
    fn redirect_host_none_when_no_header() {
        assert_eq!(
            redirect_host(None, "https://code.claude.com/docs/en/x.md"),
            "(none)"
        );
    }

    #[test]
    fn redirect_host_unparseable_on_a_bare_scheme_separator() {
        assert_eq!(
            redirect_host(Some("://"), "https://code.claude.com/docs/en/x.md"),
            "(unparseable)"
        );
        assert_eq!(authority_host("", "anything"), None);
    }

    /// R17 names the relative-reference arm for a `/`-ROOTED value only
    /// ("when the value is a `/`-rooted relative reference"). Revision 9
    /// made a missing guard here observable: without it, a bare
    /// `docs/x.md` or an empty `Location` would fall through to the
    /// relative branch and render a fabricated `<requested
    /// host>docs/x.md`/`<requested host>` destination the peer never
    /// sent, rather than `(unparseable)`.
    #[test]
    fn redirect_host_unparseable_on_a_non_root_relative_value() {
        assert_eq!(
            redirect_host(Some("docs/en/x.md"), "https://code.claude.com/docs/en/x.md"),
            "(unparseable)"
        );
        assert_eq!(
            redirect_host(Some(""), "https://code.claude.com/docs/en/x.md"),
            "(unparseable)"
        );
    }

    #[test]
    fn sanitize_replaces_every_non_printable_byte() {
        assert_eq!(sanitize("ok\x1b[31m\n"), "ok?[31m?");
    }
}
