//! R42 — the patch-equivalence classification `delete_branch`'s predicate
//! (`cleanup::predicate`, R36) falls back to once exact ancestry answers no.
//! Separately callable from the predicate (§6): given the repository, the
//! trunk identity and the branch identity, returns one classification per
//! commit in `main..<branch>` — `Landed`, `Unlanded`, or `WhitespaceDiffers`
//! — or an [`Outcome`] decline when the range holds a merge commit or the tips
//! share no merge base (R36 then falls to R45).
//! Performs no write, so R43's differential test drives it directly.
//!
//! ⛔ **Probes R40 (h)–(m), run before this module's classifier (or, for
//! (m), before stage 3's H1 rewrite) was written (`#3704`)** — see the
//! `probes` test module at the bottom, kept as
//! permanent regression pins the same way [`crate::refs`] pins R40 (a)/(g).
//! The measured facts they establish, load-bearing for the design above —
//! several CONTRADICT the hypothesis each probe started from, recorded as
//! measured rather than silently corrected:
//!
//! - **(h)** `git2::Diff::patchid` on a single-file text change agrees with
//!   `git show <sha> | git patch-id --stable`'s first field, and two commits
//!   differing only in leading whitespace on the changed line produce the
//!   SAME patch-id — the whitespace-blindness R42 (e)'s confirmation step
//!   exists to see past is real, not assumed.
//! - **(i)** ⛔ **two commits that set the SAME path to two DIFFERENT binary
//!   blobs produce the IDENTICAL patch-id** (measured, both runs:
//!   `0b2df0d0028495193aac60906625bbcd182a36ec`). A binary delta's patch text
//!   is the boilerplate `Binary files a/<path> and b/<path> differ` line
//!   with no blob content and no blob id in it, so patch-id — a hash over
//!   the diff's TEXT — cannot distinguish one binary edit to a path from
//!   another. **This measurement surfaced a real conflict between R42's
//!   binary criterion and (e)'s own classification rule, reported rather
//!   than resolved unilaterally, and DaVinci locked the fix as R42 (e)'s
//!   `#3704` correction:** the single-class draft ("candidate, no confirmed pair
//!   → `whitespace-differs`") reported a binary edit's failed confirmation
//!   as a whitespace difference, a label that does not mean what it
//!   reports (`P-TrustworthySignal`) — nothing about a binary blob is
//!   whitespace. (e) now stages the comparison (delta sequence, then
//!   binary blob ids, then text content) and the STAGE that first differs
//!   names the class: a delta-sequence or blob-id mismatch is
//!   `unconfirmed` (→ `unlanded`, never `whitespace-differs`), and only a
//!   difference confined to text content is `whitespace-only` (→
//!   `whitespace-differs`). [`confirm_pair`] implements the staged
//!   comparison; [`PairOutcome`] is its three-way result.
//! - **(j)** a mode-only change's (`100644` → `100755`, same blob) patch-id
//!   does **NOT** collide with a different mode-only change on a DIFFERENT
//!   path (measured: `0801bff…` vs `aa57ee…`, distinct) — the diff's file
//!   header (`diff --git a/<path> b/<path>`) carries the path into the
//!   patch-id hash even with no hunk content, unlike the binary case above
//!   (whose header carries only the shared literal path, since both sides
//!   used the SAME path). A mode-only change's patch-id also differs from a
//!   same-path content-only change's, and `git cherry` marks the mode-only
//!   branch commit `+` (unmatched) against a counterparty that changed
//!   content but not mode — no divergence in either half of this probe.
//! - **(k)** `git cherry main <branch>` prints exactly TWO lines for a
//!   three-commit range holding one merge commit — one per NON-merge
//!   commit, and NONE for the merge commit's own line. This is the
//!   OUTCOME, measured directly; the spec's own text offers `cmd_cherry`'s
//!   `max_parents = 1` as the author's RECOLLECTION of the mechanism, and
//!   this probe does not read `cmd_cherry`'s source to confirm that
//!   mechanism — only the printed lines, which is why R42 (b) declines to
//!   evaluate a range holding a merge (revision 5: [`Outcome::MergeInRange`],
//!   R36 falling to R45; revision 3 refused it as `branch-range-has-merge`)
//!   rather than trusting either instrument's silence on the merge commit
//!   itself.
//! - **(l)** ⛔ **`git cherry` DIVERGES depending on what `main` holds**: `+`
//!   (unmatched) for an `--allow-empty` branch commit when `main` has no
//!   empty commit, but `-` (MATCHED) once `main` holds an unrelated empty
//!   commit too — `git`'s own patch-id collapses every empty diff to the
//!   same value exactly as the library's does, so `git cherry` treats two
//!   UNRELATED empty commits as equivalent. This is the false match R42 (d)
//!   ("empty commits never match, unconditionally") exists to refuse, and it
//!   is also R43's real empty-commit divergence case: the test needs `main`
//!   to hold an empty commit too, or tool and `git cherry` trivially agree
//!   and there is nothing to diverge on.
//! - **(m)** ⛔ **Warden's H1 review, `#3704` round 3 — run BEFORE stage 3's
//!   rewrite, against the concatenation-based draft:** for the H1 pair (a
//!   change inserted after a blank line vs the same content inserted
//!   before it) and the end-of-file pair, BOTH `git2::Diff::patchid` and
//!   `git patch-id --stable` give equal ids, and `git cherry` marks both
//!   matched — confirming Warden's inference from reading libgit2's
//!   vendored source (not merely trusting it). The end-of-file pair's
//!   `git cherry` mark is measured but does NOT isolate the branch-vs-
//!   `main`'s-second-commit pair specifically (`main`'s byte-identical
//!   FIRST commit alone explains it) — see the `probes` module's own doc
//!   comment on this probe for the full caveat.

use std::collections::HashMap;

use crate::content::Tip;
use crate::error::{MergeError, op_err};
use crate::refs::ResolvedRef;
use crate::shape::commits_oldest_first;

/// A branch-side commit's outcome under R42 (f).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Landed,
    Unlanded,
    WhitespaceDiffers,
}

impl Classification {
    /// The exact lowercase token R42 (f)'s `  <class> <sha40>` line and
    /// R43's differential test print/compare — never `Debug`'s
    /// `CamelCase`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Landed => "landed",
            Self::Unlanded => "unlanded",
            Self::WhitespaceDiffers => "whitespace-differs",
        }
    }
}

/// One branch-side commit and the classification R42 assigned it, in
/// `git rev-list --reverse main..<branch>` order (oldest first) — the order
/// R42 (f)'s message and R43's differential test both key on.
#[derive(Debug, Clone, Copy)]
pub struct Classified {
    pub commit: git2::Oid,
    pub classification: Classification,
}

/// Resolves the two trees [`commit_diff`] (and, for its own raw-mode
/// lookups, [`fingerprint`]) diff: the commit's own tree, and its sole
/// parent's tree, or `None` for a root commit (R42 (c)).
///
/// L2 fix (`#3704` round 3, Warden): a root commit (genuinely zero
/// parents) is the ONLY case that diffs against the empty tree — decided
/// by `parent_count()`, never by whether `parent(0)` happens to error. The
/// old code folded EVERY `parent(0)` failure into "treat as root", which
/// silently diffed a commit with a real but UNREADABLE parent against the
/// empty tree instead of failing — a wrong diff, not a safe fallback, on a
/// classification step that gates a destructive delete. This is never
/// called on a merge commit by the time `classify` reaches it (R42 (b)
/// declines those first, and counterparty commits are pre-filtered to
/// `parent_count() == 1`), so `parent(0)` here is always "the" parent,
/// never an arbitrary pick among several.
fn commit_trees(
    repo: &git2::Repository,
    id: git2::Oid,
) -> Result<(Option<git2::Tree<'_>>, git2::Tree<'_>), MergeError> {
    let commit = repo.find_commit(id).map_err(op_err(
        "loading a commit for patch-equivalence classification",
    ))?;
    let new_tree = commit
        .tree()
        .map_err(op_err("loading a commit's tree for classification"))?;
    let old_tree = if commit.parent_count() == 0 {
        None
    } else {
        let parent = commit
            .parent(0)
            .map_err(op_err("loading a commit's parent for classification"))?;
        Some(
            parent
                .tree()
                .map_err(op_err("loading a parent commit's tree for classification"))?,
        )
    };
    Ok((old_tree, new_tree))
}

/// Computes the tree diff a commit's own patch-id is drawn from. Default
/// diff options — no whitespace-ignoring flag, no rename detection — so
/// the instrument is exactly `git2::Diff::patchid`'s own default
/// behaviour, never a tuned one.
fn commit_diff<'repo>(
    repo: &'repo git2::Repository,
    id: git2::Oid,
) -> Result<git2::Diff<'repo>, MergeError> {
    let (old_tree, new_tree) = commit_trees(repo, id)?;
    repo.diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), None)
        .map_err(op_err(
            "diffing a commit against its parent for classification",
        ))
}

/// As [`commit_diff`], but also returns the two trees it diffed —
/// [`fingerprint`] needs them for its own raw-mode lookups (L-B, `#3704`
/// round 4), which `git2::DiffDelta`'s own file objects cannot safely give
/// it (see [`fingerprint`]'s doc comment).
fn commit_diff_and_trees<'repo>(
    repo: &'repo git2::Repository,
    id: git2::Oid,
) -> Result<
    (
        git2::Diff<'repo>,
        Option<git2::Tree<'repo>>,
        git2::Tree<'repo>,
    ),
    MergeError,
> {
    let (old_tree, new_tree) = commit_trees(repo, id)?;
    let diff = repo
        .diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), None)
        .map_err(op_err(
            "diffing a commit against its parent for classification",
        ))?;
    Ok((diff, old_tree, new_tree))
}

/// R42 (c): a commit's patch-id over [`commit_diff`]'s tree diff, default
/// options — the ONE instrument every candidate-match test in this module
/// goes through, so a probe that measures a different diff (e.g. one with
/// rename detection enabled) is measuring something else.
fn commit_patchid(repo: &git2::Repository, id: git2::Oid) -> Result<git2::Oid, MergeError> {
    let diff = commit_diff(repo, id)?;
    diff.patchid(None)
        .map_err(op_err("computing a commit's patch-id"))
}

/// One delta's identity for R42 (e)'s confirmation — "the sequence of
/// deltas by (status, old path, new path, old mode, new mode), in diff
/// order". `old_mode`/`new_mode` are the RAW filemode integer (via
/// [`raw_mode_at`], L-B `#3704` round 4 — never `git2::DiffFile::mode()`'s
/// `FileMode` conversion, which panics on an unrecognised raw value), not
/// a display string.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DeltaKey {
    status: git2::Delta,
    old_path: Option<Vec<u8>>,
    new_path: Option<Vec<u8>>,
    old_mode: i32,
    new_mode: i32,
}

/// R42 (e) stage 3's per-line origin, one entry per printed line (or per
/// hunk header) — never joined into a string. `HunkBoundary` has no `git2`
/// `DiffLineType` counterpart; it is synthesised from `foreach`'s own
/// `hunk_cb`, which fires once per hunk before that hunk's lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineOrigin {
    Context,
    Addition,
    Deletion,
    /// Both files have no trailing newline at this line (`git2::DiffLineType::ContextEOFNL`).
    ContextEofNoNewline,
    /// The old side had no trailing newline, the new side does (`AddEOFNL`).
    AdditionEofNoNewline,
    /// The old side had a trailing newline, the new side does not (`DeleteEOFNL`).
    DeletionEofNoNewline,
    /// One hunk header — position only, no content, no line number.
    HunkBoundary,
}

/// One entry in stage 3's per-line sequence: an origin, and — for
/// `Addition`/`Deletion` only — that line's content. Context lines,
/// EOF-marker lines and hunk-boundary entries carry `None`: R42 (e)'s own
/// text ("context lines and hunk headers contribute their origin and no
/// content").
#[derive(Debug, Clone, PartialEq, Eq)]
struct LineEntry {
    origin: LineOrigin,
    content: Option<Vec<u8>>,
}

/// R42 (e)'s per-delta confirmation payload: both blob ids for a binary
/// delta (stage 2), or the per-line origin sequence for every other delta
/// (stage 3).
#[derive(Debug, Clone, PartialEq, Eq)]
enum DeltaConfirm {
    Binary {
        old_id: git2::Oid,
        new_id: git2::Oid,
    },
    Text(Vec<LineEntry>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileEntry {
    key: DeltaKey,
    confirm: DeltaConfirm,
}

/// R42 (e)'s full per-commit fingerprint: every delta, in diff order, keyed
/// and content-tagged as above.
type Fingerprint = Vec<FileEntry>;

/// R42 (e)'s `#3704` correction, then further refined by Warden's H1
/// review (also `#3704`): a candidate pair's outcome
/// once the three staged comparisons below have run — the STAGE that first
/// differs names the class, never a single byte-equality check over the
/// whole fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairOutcome {
    /// Every stage agreed: delta sequence, every binary delta's old- and
    /// new-side blob id, and every text delta's per-line origin sequence
    /// (stage 3a stripped, then stage 3b full bytes).
    Confirmed,
    /// Stage 3a (the origin sequence with `+`/`-` content whitespace
    /// stripped) agreed; stage 3b (full bytes) did not. Provable: stage 3a
    /// already established the origin sequence and every non-whitespace
    /// byte of every changed line are equal, so what 3b sees is whitespace
    /// and nothing else.
    WhitespaceOnly,
    /// Stage 1, stage 2, or stage 3a differed — never a text-content-only
    /// difference, so never `whitespace-differs` for a commit whose only
    /// candidates land here.
    Unconfirmed,
}

/// A byte libgit2's `git__isspace` (and so `git_diff_patchid`'s
/// `strip_spaces`) treats as whitespace: space plus the C `isspace()` range
/// `0x09`–`0x0D` (tab, LF, vertical tab, form feed, CR). Stage 3a strips
/// exactly these bytes — the ones patch-id already discards — so a 3a
/// match proves patch-id's own blindness and nothing more.
fn is_patchid_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | 0x09..=0x0D)
}

/// Stage 3a's view of a line sequence: every `+`/`-` line's content with
/// every whitespace byte removed, every other field unchanged.
fn stripped_lines(lines: &[LineEntry]) -> Vec<LineEntry> {
    lines
        .iter()
        .map(|entry| LineEntry {
            origin: entry.origin,
            content: entry.content.as_ref().map(|bytes| {
                bytes
                    .iter()
                    .copied()
                    .filter(|byte| !is_patchid_whitespace(*byte))
                    .collect()
            }),
        })
        .collect()
}

/// R42 (e)'s three-stage confirmation, in the locked order: delta sequence,
/// then both binary blob ids, then the per-line origin sequence (3a
/// stripped, then 3b full). Stops at the first stage that differs — that
/// stage is what names [`PairOutcome`]. Exposed as its own separately
/// callable library step via [`confirm_commits`] (§6) — R42's own
/// "stage 1 as the refusing stage" criterion needs it callable directly,
/// with no patch-id candidate filter, since a mode difference already
/// changes the patch-id (R40 (j)) and so never reaches this function as a
/// candidate through [`classify`].
fn confirm_pair(branch_fp: &Fingerprint, candidate_fp: &Fingerprint) -> PairOutcome {
    // (d)'s own reasoning, generalized to this primitive directly (M-B,
    // `#3704` round 4): an empty fingerprint (zero deltas) is keyed on
    // nothing, so a match against ANY other empty fingerprint is a match
    // on nothing — without this, two empty `Vec`s compare equal at every
    // stage below (vacuously: an empty sequence trivially "equals" another
    // empty one), so two UNRELATED empty commits would wrongly confirm.
    // `classify`'s own (d) already intercepts an empty BRANCH-side commit
    // before ever reaching here, so this is a backstop for `classify`
    // against a future change to that call site, and the actual guard for
    // `confirm_commits`, which has no such pre-filter of its own.
    if branch_fp.is_empty() || candidate_fp.is_empty() {
        return PairOutcome::Unconfirmed;
    }

    // Stage 1: the sequence of deltas by (status, old path, new path, old
    // mode, new mode), in diff order.
    let branch_keys: Vec<&DeltaKey> = branch_fp.iter().map(|entry| &entry.key).collect();
    let candidate_keys: Vec<&DeltaKey> = candidate_fp.iter().map(|entry| &entry.key).collect();
    if branch_keys != candidate_keys {
        return PairOutcome::Unconfirmed;
    }

    // Stage 2: for every delta libgit2 flags binary, BOTH the old-side and
    // the new-side blob id — an add's identity is its new blob, a delete's
    // is its old blob, and comparing only one side leaves the other side
    // trivially equal (both zero) for exactly the delta shape that needs
    // telling apart. A pair whose two sides disagree on whether a given
    // delta is binary at all is a structural mismatch the key alone did
    // not catch — unconfirmed, never whitespace-only.
    for (branch_entry, candidate_entry) in branch_fp.iter().zip(candidate_fp.iter()) {
        match (&branch_entry.confirm, &candidate_entry.confirm) {
            (
                DeltaConfirm::Binary {
                    old_id: branch_old,
                    new_id: branch_new,
                },
                DeltaConfirm::Binary {
                    old_id: candidate_old,
                    new_id: candidate_new,
                },
            ) => {
                if branch_old != candidate_old || branch_new != candidate_new {
                    return PairOutcome::Unconfirmed;
                }
            }
            (DeltaConfirm::Text(_), DeltaConfirm::Text(_)) => {}
            (DeltaConfirm::Binary { .. }, DeltaConfirm::Text(_))
            | (DeltaConfirm::Text(_), DeltaConfirm::Binary { .. }) => {
                return PairOutcome::Unconfirmed;
            }
        }
    }

    // Stage 3: the per-line origin sequence, compared 3a (stripped) then
    // 3b (full) — per delta, but a 3a difference on ANY delta fails the
    // WHOLE pair immediately (stage 3a is one stage, not one stage per
    // file); only once every delta's 3a matches do we look at 3b.
    let mut any_3b_mismatch = false;
    for (branch_entry, candidate_entry) in branch_fp.iter().zip(candidate_fp.iter()) {
        if let (DeltaConfirm::Text(branch_lines), DeltaConfirm::Text(candidate_lines)) =
            (&branch_entry.confirm, &candidate_entry.confirm)
        {
            if stripped_lines(branch_lines) != stripped_lines(candidate_lines) {
                return PairOutcome::Unconfirmed;
            }
            if branch_lines != candidate_lines {
                any_3b_mismatch = true;
            }
        }
    }
    if any_3b_mismatch {
        PairOutcome::WhitespaceOnly
    } else {
        PairOutcome::Confirmed
    }
}

/// Looks up a path's RAW filemode integer in a tree, never going through
/// `git2::DiffFile::mode()`'s panicking conversion to the `FileMode` enum
/// (L-B, `#3704` round 4: `DiffFile::mode()` panics on a raw mode it does
/// not recognise — `git2` 0.22.0, `src/diff.rs:606`, `panic!("unknown mode:
/// {}", mode)` — reachable from a hand-constructed or otherwise
/// non-standard tree entry such as `100600`, and `DiffFile` exposes no
/// safe raw accessor of its own). `Tree::get_path` plus
/// `TreeEntry::filemode_raw` reads the SAME underlying integer safely, from
/// the tree side rather than the diff side.
///
/// `side_is_absent` decides the `Ok(0)` case (`GIT_FILEMODE_UNREADABLE`,
/// what `DiffFile::mode()` already returns without panicking for a side
/// that does not exist) — an add's old side or a delete's new side — and
/// it is decided from the delta's own STATUS, never from whether the
/// lookup below happens to fail. **The first round-4 draft of this fix
/// had a fail-open here, caught and fixed before hand-back**: that draft treated "the path
/// isn't valid UTF-8" the same as "this side is absent" and returned `0`
/// for both, so two commits setting the SAME non-UTF-8-named path to
/// genuinely DIFFERENT modes (say `100644` vs `100755`) compared EQUAL at
/// stage 1 — silent mode-blindness is strictly worse than the panic this
/// function replaced, on the exact primitive (`confirm_commits`, no
/// patch-id filter) that gates a destructive delete. A side git2 reports
/// as PRESENT must resolve to a real mode or this returns `Err` — it is
/// never folded into `0`, because `0` is a value that compares equal to
/// another `0`, and a lookup failure on a side that should exist is not
/// the same fact as that side genuinely being absent.
fn raw_mode_at(
    tree: Option<&git2::Tree<'_>>,
    path: Option<&[u8]>,
    side_is_absent: bool,
) -> Result<i32, MergeError> {
    if side_is_absent {
        return Ok(0);
    }
    let (Some(tree), Some(path)) = (tree, path) else {
        return Err(MergeError::OperationalFailure {
            context: "a diff side git2 reports as present has no tree or no path to resolve \
                      its filemode against"
                .to_string(),
            source: Box::new(std::io::Error::other(
                "missing tree or path for a present diff side",
            )),
        });
    };
    tree.get_path(raw_path(path).as_path())
        .map(|entry| entry.filemode_raw())
        .map_err(op_err("resolving a diff side's filemode against its tree"))
}

/// Builds a `Path` from a git tree entry's raw path bytes without going
/// through UTF-8 at all — a git path is an arbitrary byte string on a
/// POSIX filesystem, and `Tree::get_path` must be given back the SAME
/// bytes libgit2 stored, not a lossy or validated re-encoding of them.
/// `#[cfg(unix)]` because every target this workspace's own `.cargo/config.toml`
/// configures is one (`x86_64-unknown-linux-gnu`, `x86_64-apple-darwin`,
/// `aarch64-apple-darwin`, plus the musl targets further down that same
/// file); a Windows build of this crate is not supported and this is
/// where that would need its own implementation.
#[cfg(unix)]
fn raw_path(bytes: &[u8]) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::path::PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

/// Builds a commit diff's [`Fingerprint`] in one pass over
/// [`git2::Diff::foreach`]. The file, hunk and line callbacks share
/// `entries` through a `RefCell` — `foreach` takes three independently-typed
/// `FnMut` closures, so a plain `&mut Vec` cannot be captured by all three
/// at once; interior mutability is what lets the hunk and line callbacks
/// append to whichever entry the file callback most recently pushed, which
/// is always well-defined because `git_diff_foreach` calls the file
/// callback for a delta before any of that delta's own hunk or line
/// callbacks, and each hunk callback before that hunk's own lines.
///
/// `old_tree`/`new_tree` are the SAME two trees [`commit_diff_and_trees`]
/// diffed to build `diff` — needed only for [`raw_mode_at`]'s panic-free
/// mode lookups (L-B), nothing else here reads them.
///
/// `callback_error` catches two things `git_diff_foreach`'s own `bool`
/// return can't carry a cause for: a diff-line origin libgit2's own
/// documentation says is print-only (`FileHeader`/`HunkHeader`/`Binary` —
/// never expected via `foreach`, unlike via `Diff::print`), and
/// [`raw_mode_at`] refusing to resolve a side it was told is present. Read
/// BEFORE `foreach`'s own `Result` is mapped, so a specific, named cause
/// is reported rather than folded into the generic "walking a commit
/// diff" context a callback returning `false` would otherwise produce.
fn fingerprint(
    old_tree: Option<&git2::Tree<'_>>,
    new_tree: &git2::Tree<'_>,
    diff: &git2::Diff<'_>,
) -> Result<Fingerprint, MergeError> {
    let entries = std::cell::RefCell::new(Fingerprint::new());
    let callback_error: std::cell::RefCell<Option<MergeError>> = std::cell::RefCell::new(None);

    let foreach_result = diff.foreach(
        &mut |delta, _progress| {
            let old_path = delta.old_file().path_bytes().map(<[u8]>::to_vec);
            let new_path = delta.new_file().path_bytes().map(<[u8]>::to_vec);
            // Status-based absence — never "the lookup happened to fail"
            // — decides which side is allowed to be `0` (see
            // [`raw_mode_at`]'s doc for the fail-open this replaced).
            let old_absent = delta.status() == git2::Delta::Added;
            let new_absent = delta.status() == git2::Delta::Deleted;
            let old_mode = match raw_mode_at(old_tree, old_path.as_deref(), old_absent) {
                Ok(mode) => mode,
                Err(err) => {
                    *callback_error.borrow_mut() = Some(err);
                    return false;
                }
            };
            let new_mode = match raw_mode_at(Some(new_tree), new_path.as_deref(), new_absent) {
                Ok(mode) => mode,
                Err(err) => {
                    *callback_error.borrow_mut() = Some(err);
                    return false;
                }
            };
            let key = DeltaKey {
                status: delta.status(),
                old_path,
                new_path,
                old_mode,
                new_mode,
            };
            let confirm = if delta.flags().is_binary() {
                DeltaConfirm::Binary {
                    old_id: delta.old_file().id(),
                    new_id: delta.new_file().id(),
                }
            } else {
                DeltaConfirm::Text(Vec::new())
            };
            entries.borrow_mut().push(FileEntry { key, confirm });
            true
        },
        None,
        Some(&mut |_delta, _hunk| {
            if let Some(FileEntry {
                confirm: DeltaConfirm::Text(lines),
                ..
            }) = entries.borrow_mut().last_mut()
            {
                lines.push(LineEntry {
                    origin: LineOrigin::HunkBoundary,
                    content: None,
                });
            }
            true
        }),
        Some(&mut |_delta, _hunk, line| {
            let origin = match line.origin_value() {
                git2::DiffLineType::Context => LineOrigin::Context,
                git2::DiffLineType::Addition => LineOrigin::Addition,
                git2::DiffLineType::Deletion => LineOrigin::Deletion,
                git2::DiffLineType::ContextEOFNL => LineOrigin::ContextEofNoNewline,
                git2::DiffLineType::AddEOFNL => LineOrigin::AdditionEofNoNewline,
                git2::DiffLineType::DeleteEOFNL => LineOrigin::DeletionEofNoNewline,
                unexpected @ (git2::DiffLineType::FileHeader
                | git2::DiffLineType::HunkHeader
                | git2::DiffLineType::Binary) => {
                    *callback_error.borrow_mut() = Some(MergeError::OperationalFailure {
                        context: format!(
                            "git_diff_foreach's line callback reported {unexpected:?}, which \
                             libgit2's own documentation states is print-only"
                        ),
                        source: Box::new(std::io::Error::other("unexpected diff line origin")),
                    });
                    return false;
                }
            };
            let content = matches!(origin, LineOrigin::Addition | LineOrigin::Deletion)
                .then(|| line.content().to_vec());
            if let Some(FileEntry {
                confirm: DeltaConfirm::Text(lines),
                ..
            }) = entries.borrow_mut().last_mut()
            {
                lines.push(LineEntry { origin, content });
            }
            true
        }),
    );

    if let Some(err) = callback_error.into_inner() {
        return Err(err);
    }
    foreach_result.map_err(op_err(
        "walking a commit diff for the patch-equivalence confirmation",
    ))?;
    Ok(entries.into_inner())
}

/// R42 (e)'s three-stage confirmation, exposed as its own separately
/// callable library step — §6 (R42, revised for `#3704`) names this the
/// "pair confirmation": given the repository and two single-parent
/// commits, it runs stages 1–3 with NO patch-id candidate filter and
/// returns the pair's outcome as this public type, performing no write.
/// `confirm_commits` has NO production caller — [`classify`] calls
/// [`confirm_pair`] directly, building each side's fingerprint inline,
/// because it already has the commit and needs no parent-count check of
/// its own (R42 (b) already refused a branch-side merge commit before
/// this point, and every counterparty commit was pre-filtered to
/// `parent_count() == 1`). `confirm_commits` exists purely because R42's
/// "stage 1 as the refusing stage" and end-of-file criteria each need a
/// pair `classify` can never form on its own — a mode or EOF-only
/// difference already changes the patch-id (R40 (j)/(m)), so such a pair
/// never becomes a `classify`-level candidate — and `P-TestableByDesign`
/// puts the seam at the design's own boundary rather than in a
/// test-only constructor.
///
/// # Errors
///
/// [`MergeError::OperationalFailure`] when either commit's
/// `parent_count()` is not exactly `1` (M-B, `#3704` round 4 — a root or a
/// merge commit needs the handling `classify` gives its own callers, not
/// this standalone primitive, which refuses rather than silently diffing
/// against the wrong tree or an arbitrarily-chosen parent); or on any
/// underlying `git2` failure, including a `parent(0)` lookup that fails on
/// a commit `git2` itself reports as having a parent (R42's L2 fix:
/// failing closed rather than silently treating an unreadable parent as
/// "no parent").
pub fn confirm_commits(
    repo: &git2::Repository,
    a: git2::Oid,
    b: git2::Oid,
) -> Result<PairOutcome, MergeError> {
    // M-B (`#3704` round 4): this standalone primitive has no caller to
    // pre-filter its inputs the way `classify` pre-filters its own — so it
    // checks for itself, fail closed, rather than silently picking one
    // parent of a merge commit (`commit_diff`'s `parent(0)`) or diffing a
    // root against the empty tree in a context that never asked for that.
    for id in [a, b] {
        let commit = repo
            .find_commit(id)
            .map_err(op_err("loading a commit for pair confirmation"))?;
        if commit.parent_count() != 1 {
            return Err(MergeError::OperationalFailure {
                context: format!(
                    "commit {id} has {} parent(s) — confirm_commits only accepts \
                     single-parent commit pairs; a root or merge commit needs classify()'s \
                     own handling, not this standalone primitive",
                    commit.parent_count()
                ),
                source: Box::new(std::io::Error::other(
                    "unsupported parent count for pair confirmation",
                )),
            });
        }
    }
    let (a_diff, a_old_tree, a_new_tree) = commit_diff_and_trees(repo, a)?;
    let a_fp = fingerprint(a_old_tree.as_ref(), &a_new_tree, &a_diff)?;
    let (b_diff, b_old_tree, b_new_tree) = commit_diff_and_trees(repo, b)?;
    let b_fp = fingerprint(b_old_tree.as_ref(), &b_new_tree, &b_diff)?;
    Ok(confirm_pair(&a_fp, &b_fp))
}

/// What [`classify`] returns (§6): a classification per commit, or one of
/// the two shapes the conjunct *declines* to evaluate — a returned value R36
/// falls through to R45 on, never an error (R42 (a), (b); revision 5 retired
/// `branch-range-has-merge`, so a merge in range is not a refusal).
#[derive(Debug, Clone)]
pub enum Outcome {
    /// One entry per commit in `main..<branch>`, oldest first.
    Classified(Vec<Classified>),
    /// R42 (b): the range holds merge commit(s); every one's id, in
    /// `git rev-list --reverse` order. R46's `commits: not classified` note
    /// names them.
    MergeInRange(Vec<git2::Oid>),
    /// R42 (a): the two tips share no merge base, so the conjunct is not
    /// evaluated and R45 (a) classifies every entry of the tip's tree.
    NoMergeBase,
}

/// R36's third conjunct, exposed separately from the predicate (§6) so
/// R43's differential test drives it directly. Given `main`'s and the
/// branch's resolved identities, returns an [`Outcome`]: one [`Classified`]
/// entry per commit in `main..<branch>`, oldest first, or the
/// merge-in-range / no-merge-base decline. Performs no write.
///
/// # Errors
///
/// [`MergeError::OperationalFailure`] on `main..<branch>` being empty (R42
/// (f), M1 — an invariant every legitimate caller's own ancestry pre-check
/// should have made true) or on any underlying `git2` failure.
pub fn classify(
    repo: &git2::Repository,
    main: &ResolvedRef,
    branch: &ResolvedRef,
) -> Result<Outcome, MergeError> {
    classify_tip(repo, main, &Tip::from_branch(branch))
}

/// [`classify`] for a [`Tip`] — a branch's, or a detached worktree's
/// (R47: R42 runs over `main..<tip>` for `delete-worktree` too).
///
/// # Errors
///
/// As [`classify`].
pub fn classify_tip(
    repo: &git2::Repository,
    main: &ResolvedRef,
    tip: &Tip,
) -> Result<Outcome, MergeError> {
    let main_tip = main.target();
    let branch_tip = tip.oid();

    // (a): no merge base — the conjunct is not evaluated and R36 falls to
    // R45 (revision 5; revision 4 reported every commit `Unlanded`, which
    // contradicted R45's unrelated-history criterion). `git_merge_base`
    // (libgit2) reports this as
    // `ErrorCode::NotFound`, never as a degenerate Oid, so it is
    // distinguished from every other `git2` failure below rather than
    // folded into `OperationalFailure`.
    match repo.merge_base(main_tip, branch_tip) {
        Ok(_) => {}
        Err(e) if e.code() == git2::ErrorCode::NotFound => {
            return Ok(Outcome::NoMergeBase);
        }
        Err(e) => return Err(op_err("computing the merge base for classification")(e)),
    }

    let branch_commits = commits_oldest_first(repo, main_tip, branch_tip)?;

    // (f), M1 (`#3704` round 3, Warden): `M >= 1` is a RUNTIME invariant,
    // enforced here, in the classification step itself — not a debug-only
    // assertion macro a caller's own pre-check happened to make true, and
    // not the caller's job to enforce. Every legitimate caller reaches this
    // point only after its own ancestry test answered no, which makes the
    // range non-empty by construction (R42 (a)'s own reasoning) — a `0`
    // here means that invariant did not hold, which this step cannot
    // itself explain, so it refuses rather than reporting a vacuous
    // `0 of 0` "every commit landed" (`control-integrity` CI1: an
    // inability to evaluate is a deny, in every build profile, which is
    // exactly what distinguishes this from the debug-only assertion it
    // replaces — compiled out under `--release`, this would not be).
    if branch_commits.is_empty() {
        return Err(MergeError::OperationalFailure {
            context: format!(
                "main..{} is empty — the invariant that the range holds a commit does not hold for a \
                 call reaching this conjunct; the branch may be an ancestor of main, which \
                 the caller's own ancestry test should have caught first",
                tip.label()
            ),
            source: Box::new(std::io::Error::other(
                "empty patch-equivalence classification range",
            )),
        });
    }

    // (b): a merge commit anywhere in the branch-side range makes the WHOLE
    // conjunct decline — every such commit returned individually, before any
    // patch-id is computed — and R36 falls to R45.
    let mut merge_shas = Vec::new();
    for id in &branch_commits {
        let commit = repo
            .find_commit(*id)
            .map_err(op_err("loading a branch-side commit for the merge check"))?;
        if commit.parent_count() > 1 {
            merge_shas.push(*id);
        }
    }
    if !merge_shas.is_empty() {
        return Ok(Outcome::MergeInRange(merge_shas));
    }

    // Counterparty set (a): every SINGLE-PARENT commit in `<branch>..main`,
    // enumerated in full — no cap, no truncation. A merge commit on this
    // side is skipped and contributes no patch-id (b).
    let mut by_patchid: HashMap<git2::Oid, Vec<git2::Oid>> = HashMap::new();
    for id in commits_oldest_first(repo, branch_tip, main_tip)? {
        let commit = repo
            .find_commit(id)
            .map_err(op_err("loading a counterparty commit"))?;
        if commit.parent_count() != 1 {
            continue;
        }
        let pid = commit_patchid(repo, id)?;
        by_patchid.entry(pid).or_default().push(id);
    }

    let mut fingerprint_cache: HashMap<git2::Oid, Fingerprint> = HashMap::new();
    let mut out = Vec::with_capacity(branch_commits.len());
    for commit in branch_commits {
        let (diff, old_tree, new_tree) = commit_diff_and_trees(repo, commit)?;

        // (d): an empty diff never consults the counterparty set — its
        // patch-id is keyed on nothing, so a match on it is a match on
        // nothing (R42's own rationale).
        if diff.deltas().len() == 0 {
            out.push(Classified {
                commit,
                classification: Classification::Unlanded,
            });
            continue;
        }

        let pid = diff
            .patchid(None)
            .map_err(op_err("computing a branch commit's patch-id"))?;
        let Some(candidates) = by_patchid.get(&pid) else {
            out.push(Classified {
                commit,
                classification: Classification::Unlanded,
            });
            continue;
        };

        // (e): a patch-id candidate is necessary, not sufficient — confirm
        // per pair, staged, before calling it `landed`. `landed` needs only
        // ONE confirmed candidate; `whitespace-differs` needs every
        // candidate to have failed confirmation with at least one landing
        // on the whitespace-only stage — so a single `Unconfirmed` result
        // never overrides an earlier `WhitespaceOnly` one from a DIFFERENT
        // candidate.
        let branch_fp = fingerprint(old_tree.as_ref(), &new_tree, &diff)?;
        let mut confirmed = false;
        let mut whitespace_only = false;
        for candidate in candidates {
            let candidate_fp = match fingerprint_cache.get(candidate) {
                Some(fp) => fp.clone(),
                None => {
                    let (c_diff, c_old_tree, c_new_tree) = commit_diff_and_trees(repo, *candidate)?;
                    let fp = fingerprint(c_old_tree.as_ref(), &c_new_tree, &c_diff)?;
                    fingerprint_cache.insert(*candidate, fp.clone());
                    fp
                }
            };
            match confirm_pair(&branch_fp, &candidate_fp) {
                PairOutcome::Confirmed => {
                    confirmed = true;
                    break;
                }
                PairOutcome::WhitespaceOnly => whitespace_only = true,
                PairOutcome::Unconfirmed => {}
            }
        }
        out.push(Classified {
            commit,
            classification: if confirmed {
                Classification::Landed
            } else if whitespace_only {
                Classification::WhitespaceDiffers
            } else {
                Classification::Unlanded
            },
        });
    }
    Ok(Outcome::Classified(out))
}

#[cfg(test)]
mod probes {
    //! R40 (h)–(l), run BEFORE `classify` below was written (`#3704`) and
    //! kept as permanent regression pins — see this module's own doc
    //! comment for the measured facts and their consequences for R42's
    //! design.

    use std::path::Path;
    use std::process::{Command, Stdio};

    use tempfile::TempDir;

    use super::*;

    fn git_fixture(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn git_out(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?} failed: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git show <sha> | git patch-id --stable`, both isolated the same way
    /// [`git_out`] is. Returns the first whitespace-separated field (the
    /// patch-id) of `git patch-id`'s output.
    fn git_patch_id_stable(dir: &Path, sha: &str) -> String {
        let mut show = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["show", sha])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["patch-id", "--stable"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdin(Stdio::from(show.stdout.take().unwrap()))
            .output()
            .unwrap();
        // `show`'s own stdout pipe was moved into `patch-id`'s stdin above,
        // but the `Child` handle itself still needs a `wait()` or it leaks
        // as a zombie process (clippy::zombie_processes) once `patch-id`
        // has already consumed everything `show` wrote.
        assert!(show.wait().unwrap().success(), "git show {sha} failed");
        assert!(
            out.status.success(),
            "git patch-id --stable failed: {out:?}"
        );
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .expect("git patch-id --stable printed nothing")
            .to_string()
    }

    /// `git cherry <upstream> <head>`'s per-line leading marks, allowing a
    /// non-zero exit (no merge base is a real, probed-for outcome).
    fn git_cherry_marks(dir: &Path, upstream: &str, head: &str) -> (i32, Vec<char>) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["cherry", upstream, head])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        let code = out.status.code().unwrap_or(-1);
        let marks = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.chars().next())
            .collect();
        (code, marks)
    }

    fn chmod_executable(path: &Path) {
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(path, perms).unwrap();
    }

    fn init_repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        dir
    }

    /// R40 (h), first half: `git2::Diff::patchid` on a single-file text
    /// change agrees with `git show | git patch-id --stable`'s own output
    /// for the identical commit — the assumption R43's differential test
    /// rests its whole comparison on.
    #[test]
    fn r40_probe_h_patchid_agrees_with_git_patch_id_stable_on_a_text_change() {
        let dir = init_repo();
        std::fs::write(dir.path().join("a.py"), "def f():\n    return 1\n").unwrap();
        git_fixture(dir.path(), &["add", "a.py"]);
        git_fixture(dir.path(), &["commit", "-q", "-m", "init #1"]);
        std::fs::write(dir.path().join("a.py"), "def f():\n    return 1\nx = 1\n").unwrap();
        git_fixture(dir.path(), &["commit", "-aq", "-m", "feat: x #2"]);
        let sha = git_out(dir.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(dir.path()).unwrap();
        let id = git2::Oid::from_str(&sha).unwrap();
        let library_patchid = commit_patchid(&repo, id).unwrap().to_string();
        let git_patchid = git_patch_id_stable(dir.path(), &sha);

        println!(
            "R40 probe (h), first half: git2::Diff::patchid = {library_patchid}, \
             `git show {sha} | git patch-id --stable` = {git_patchid}"
        );
        assert_eq!(
            library_patchid, git_patchid,
            "libgit2's patchid must agree with git's own `patch-id --stable` on a text change"
        );
    }

    /// R40 (h), second half: two commits differing only in LEADING
    /// WHITESPACE on the one changed line produce the SAME
    /// `git2::Diff::patchid` — measured under the library, not assumed from
    /// git's documentation. This is the blindness R42 (e)'s confirmation
    /// step exists to see past.
    #[test]
    fn r40_probe_h_patchid_is_blind_to_leading_whitespace_on_a_changed_line() {
        let base = init_repo();
        std::fs::write(base.path().join("a.py"), "def f():\n    return 1\n").unwrap();
        git_fixture(base.path(), &["add", "a.py"]);
        git_fixture(base.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(base.path(), &["rev-parse", "HEAD"]);

        // Two independent clones of the same base commit, each adding one
        // variant of the changed line — kept as separate repos rather than
        // two branches so `commit_diff`'s parent lookup needs no branching
        // logic of its own.
        let no_ws = TempDir::new().unwrap();
        git_fixture(
            no_ws.path(),
            &["clone", "-q", base.path().to_str().unwrap(), "."],
        );
        std::fs::write(no_ws.path().join("a.py"), "def f():\n    return 1\nx = 1\n").unwrap();
        git_fixture(no_ws.path(), &["commit", "-aq", "-m", "feat: x #2"]);
        let no_ws_sha = git_out(no_ws.path(), &["rev-parse", "HEAD"]);
        assert_eq!(
            git_out(no_ws.path(), &["rev-parse", "HEAD^"]),
            base_sha,
            "fixture sanity: both variants must share the identical parent"
        );

        let with_ws = TempDir::new().unwrap();
        git_fixture(
            with_ws.path(),
            &["clone", "-q", base.path().to_str().unwrap(), "."],
        );
        std::fs::write(
            with_ws.path().join("a.py"),
            "def f():\n    return 1\n    x = 1\n",
        )
        .unwrap();
        git_fixture(
            with_ws.path(),
            &["commit", "-aq", "-m", "feat: x indented #2"],
        );
        let with_ws_sha = git_out(with_ws.path(), &["rev-parse", "HEAD"]);

        let no_ws_repo = git2::Repository::open(no_ws.path()).unwrap();
        let no_ws_id = git2::Oid::from_str(&no_ws_sha).unwrap();
        let with_ws_repo = git2::Repository::open(with_ws.path()).unwrap();
        let with_ws_id = git2::Oid::from_str(&with_ws_sha).unwrap();

        let no_ws_patchid = commit_patchid(&no_ws_repo, no_ws_id).unwrap();
        let with_ws_patchid = commit_patchid(&with_ws_repo, with_ws_id).unwrap();

        println!(
            "R40 probe (h), second half: no-leading-whitespace patchid = {no_ws_patchid}, \
             leading-whitespace-variant patchid = {with_ws_patchid}"
        );
        assert_eq!(
            no_ws_patchid, with_ws_patchid,
            "git2::Diff::patchid must be blind to leading whitespace on the changed line \
             (R42 (e)'s confirmation step exists because of this)"
        );
    }

    /// R40 (i), reproducing R42's own criterion 7 fixture shape exactly:
    /// branch commit A sets `img.bin` to blob A and is cherry-picked onto
    /// `main`; branch commit B (on top of A) sets `img.bin` to a DIFFERENT
    /// blob B and is NOT cherry-picked. Measures whether B's patch-id
    /// collides with main's cherry-picked copy of A, and what `git cherry`
    /// reports for both branch commits against `main`.
    #[test]
    fn r40_probe_i_binary_blob_pairs_and_criterion_7s_own_fixture_shape() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);

        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("img.bin"), [9u8, 9, 9, 0, 1, 2]).unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "feat: blob a #2"]);
        let commit_a_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        std::fs::write(fx.path().join("img.bin"), [7u8, 7, 7, 7, 7, 7, 7]).unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "feat: blob b #3"]);
        let commit_b_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // Only commit A's edit is cherry-picked onto main — commit B's blob
        // never lands there, exactly R42's own criterion 7 text ("the first
        // cherry-picked onto main, the second not"). An unrelated advance on
        // `main` FIRST is load-bearing, not decoration: without it, main's
        // cherry-pick of commit A shares A's own parent (`init`) and, with
        // fixture identity/committer env fixed, produces a BYTE-IDENTICAL
        // commit object — same SHA as commit A itself — which then makes
        // `main..feat` collapse to one commit instead of two (measured the
        // hard way: the unrelated advance is what makes this a genuine
        // cherry-pick onto a DIFFERENT parent, as any real one is).
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &commit_a_sha]);
        let main_copy_of_a_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        assert_ne!(
            main_copy_of_a_sha, commit_a_sha,
            "fixture sanity: the cherry-picked copy must be a genuinely different commit"
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let commit_a_id = git2::Oid::from_str(&commit_a_sha).unwrap();
        let commit_b_id = git2::Oid::from_str(&commit_b_sha).unwrap();
        let main_copy_id = git2::Oid::from_str(&main_copy_of_a_sha).unwrap();

        let commit_a_patchid = commit_patchid(&repo, commit_a_id).unwrap();
        let commit_b_patchid = commit_patchid(&repo, commit_b_id).unwrap();
        let main_copy_patchid = commit_patchid(&repo, main_copy_id).unwrap();

        let (cherry_code, cherry_marks) = git_cherry_marks(fx.path(), "main", "feat");

        println!(
            "R40 probe (i): commit A (blob A, cherry-picked) patchid = {commit_a_patchid}; \
             commit B (blob B, not cherry-picked) patchid = {commit_b_patchid}; main's \
             cherry-picked copy of A patchid = {main_copy_patchid}; `git cherry main feat` \
             exit={cherry_code} marks={cherry_marks:?}"
        );
        assert_eq!(
            commit_a_patchid, main_copy_patchid,
            "fixture sanity: a literal cherry-pick must reproduce the same patch-id"
        );
        assert_eq!(
            commit_b_patchid, main_copy_patchid,
            "⛔ MEASURED, not assumed: `git2::Diff::patchid` (default options) gives two \
             different binary blobs at the SAME path the SAME patch-id — its input for a \
             binary delta is just the path-bearing header, no blob content and (unlike git's \
             own rendered patch text) no blob id either. This conflicts with \
             R42's own criterion 7."
        );
        assert_eq!(
            cherry_marks,
            vec!['-', '+'],
            "⛔ MEASURED, not assumed: `git cherry` does NOT collide here — it marks commit A \
             matched and commit B unmatched, DIVERGING from git2::Diff::patchid's own collision \
             above. This is the OUTCOME, measured directly (also confirmed with `git show \
             <sha> | git patch-id --stable` on both commits in the manual reproduction this \
             probe is pinned from: db191a57… vs 6d793edf…, distinct). The MECHANISM offered \
             here — that git's rendered patch for a binary delta carries an `index \
             <old>..<new>` line with each side's abbreviated blob hash, and git's internal \
             patch-id computation folds that line into the hash where git2's does not — is \
             this module's own INFERENCE from the outcome, not a claim confirmed by reading \
             git's patch-id source; only the outcome is measured: exit={cherry_code} \
             marks={cherry_marks:?}"
        );
    }

    /// R40 (j): a mode-only change (`100644` → `100755`, same blob).
    /// (1) Its patchid vs. ANOTHER mode-only change's patchid (different
    /// path, same shape) — both empty-hunk diffs. (2) Its patchid vs. a
    /// same-path commit that changes CONTENT but not mode. (3) What
    /// `git cherry` reports for the mode-only branch commit against the
    /// content-only counterparty.
    #[test]
    fn r40_probe_j_mode_only_change_patchid_and_git_cherry() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\n").unwrap();
        std::fs::write(fx.path().join("other.sh"), "echo bye\n").unwrap();
        git_fixture(fx.path(), &["add", "run.sh", "other.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // Branch commit: mode-only change on run.sh. A REAL filesystem
        // chmod, not `git update-index --chmod` alone — the latter only
        // touches the index, leaving the working tree's actual mode
        // mismatched with what gets committed, which then makes the next
        // `checkout` refuse ("local changes … would be overwritten").
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        chmod_executable(&fx.path().join("run.sh"));
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: chmod run.sh #2"]);
        let mode_only_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // Second, independent mode-only change on a DIFFERENT path, cloned
        // from the same base, to compare patchid-to-patchid.
        let other_mode = TempDir::new().unwrap();
        git_fixture(
            other_mode.path(),
            &["clone", "-q", fx.path().to_str().unwrap(), "."],
        );
        git_fixture(other_mode.path(), &["checkout", "-q", &base_sha]);
        chmod_executable(&other_mode.path().join("other.sh"));
        git_fixture(other_mode.path(), &["add", "other.sh"]);
        git_fixture(
            other_mode.path(),
            &["commit", "-q", "-m", "chore: chmod other.sh #3"],
        );
        let other_mode_sha = git_out(other_mode.path(), &["rev-parse", "HEAD"]);

        // main-side commit: content change on run.sh, mode unchanged.
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("run.sh"), "echo changed\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "chore: run.sh content #4"],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let mode_only_id = git2::Oid::from_str(&mode_only_sha).unwrap();
        let mode_only_patchid = commit_patchid(&repo, mode_only_id).unwrap();
        let content_only_patchid = commit_patchid(&repo, refs_head(&repo, "main")).unwrap();

        let other_repo = git2::Repository::open(other_mode.path()).unwrap();
        let other_mode_id = git2::Oid::from_str(&other_mode_sha).unwrap();
        let other_mode_patchid = commit_patchid(&other_repo, other_mode_id).unwrap();

        let (cherry_code, cherry_marks) = git_cherry_marks(fx.path(), "main", "feat");

        println!(
            "R40 probe (j): mode-only(run.sh) patchid = {mode_only_patchid}, \
             mode-only(other.sh) patchid = {other_mode_patchid} (equal: {}); \
             content-only(run.sh) patchid = {content_only_patchid} (equal to mode-only: {}); \
             `git cherry main feat` exit={cherry_code} marks={cherry_marks:?}",
            mode_only_patchid == other_mode_patchid,
            mode_only_patchid == content_only_patchid
        );
        // MEASURED, not the hypothesis this test started from: a mode-only
        // change's patch-id is NOT the fixed, path-blind value the binary
        // case (probe (i)) and the empty-commit case (R42 (d)'s own
        // rationale) both produce. The diff's file-header line (`diff --git
        // a/<path> b/<path>`) carries the PATH into the patch-id hash even
        // when there is no hunk content, so two mode-only changes on
        // DIFFERENT paths do not collide — only a same-path, same-shape
        // empty-hunk diff (binary or mode-only) would.
        assert_ne!(
            mode_only_patchid, other_mode_patchid,
            "two mode-only changes on DIFFERENT paths must NOT share a patch-id — the file \
             header's path is part of the hash even with no hunk content"
        );
        assert_ne!(
            mode_only_patchid, content_only_patchid,
            "a mode-only change and a same-path content change must not share a patch-id"
        );
        assert_eq!(
            cherry_marks,
            vec!['+'],
            "git cherry must mark the mode-only branch commit unmatched against a \
             content-only counterparty: exit={cherry_code} marks={cherry_marks:?}"
        );
    }

    fn refs_head(repo: &git2::Repository, name: &str) -> git2::Oid {
        repo.find_reference(&format!("refs/heads/{name}"))
            .unwrap()
            .target()
            .unwrap()
    }

    /// R40 (k): what `git cherry main <branch>` prints for a merge commit
    /// in `main..<branch>` — a `+` line, a `-` line, or nothing at all.
    #[test]
    fn r40_probe_k_git_cherry_prints_nothing_for_a_merge_commit_in_range() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "feat: a #2"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "side", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "side: s #3"],
        );
        git_fixture(fx.path(), &["checkout", "-q", "feat"]);
        git_fixture(
            fx.path(),
            &[
                "merge",
                "--no-ff",
                "-q",
                "-m",
                "Merge side into feat #4",
                "side",
            ],
        );

        let (code, marks) = git_cherry_marks(fx.path(), "main", "feat");
        println!("R40 probe (k): `git cherry main feat` exit={code} marks={marks:?}");
        // Three commits sit in `main..feat` (feat's own commit, side's
        // commit, and the merge commit joining them) — `git cherry` prints
        // exactly TWO lines, one per non-merge commit; the merge commit's
        // OWN line is what never appears (`cmd_cherry`'s `max_parents = 1`
        // silently excludes it from evaluation, matching the author's
        // recollection this probe existed to confirm rather than assume).
        assert_eq!(
            marks,
            vec!['+', '+'],
            "git cherry must print one line per non-merge commit and none for the merge \
             commit's own line: exit={code} marks={marks:?}"
        );
    }

    /// R40 (l): what `git cherry` prints for an `--allow-empty` commit on
    /// the branch, first when `main` holds no empty commit, then when it
    /// holds one too. MEASURED, not the hypothesis this test started from:
    /// the two cases DIVERGE — `git cherry` marks the branch's empty commit
    /// `+` (unmatched) when `main` has none, but `-` (MATCHED) once `main`
    /// holds an empty commit too. `git`'s own patch-id, like the library's,
    /// collapses every empty diff to the same value, so `git cherry` treats
    /// two UNRELATED empty commits as equivalent — exactly the false match
    /// R42 (d)'s "never consult the counterparty set, classify `unlanded`
    /// unconditionally" rule exists to refuse regardless of what `main`
    /// holds. This is the real divergence R43's empty-commit test needs:
    /// the `main`-also-has-an-empty-commit configuration, not the
    /// no-empty-commit one (where tool and `git cherry` already agree and
    /// there is nothing to differ on).
    #[test]
    fn r40_probe_l_git_cherry_marks_for_an_empty_commit_on_the_branch() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "feat: empty #2"],
        );

        let (code_no_main_empty, marks_no_main_empty) = git_cherry_marks(fx.path(), "main", "feat");

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &[
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "chore: also empty #3",
            ],
        );
        let (code_with_main_empty, marks_with_main_empty) =
            git_cherry_marks(fx.path(), "main", "feat");

        println!(
            "R40 probe (l): no main-side empty commit: exit={code_no_main_empty} \
             marks={marks_no_main_empty:?}; with a main-side empty commit too: \
             exit={code_with_main_empty} marks={marks_with_main_empty:?}"
        );
        assert_eq!(
            marks_no_main_empty,
            vec!['+'],
            "an empty branch commit against a main with no empty commit must be unmatched"
        );
        assert_eq!(
            marks_with_main_empty,
            vec!['-'],
            "git cherry must FLIP to matched once main holds an empty commit too — two \
             unrelated empty diffs share git's own patch-id the same way they share the \
             library's, which is the false match R42 (d) exists to refuse unconditionally"
        );
    }

    /// R40 (m), run BEFORE stage 3's rewrite (Warden's H1 review, `#3704`
    /// round 3) — measured once, then pinned as a permanent regression
    /// below (the same discipline R40 (a)/(g) already established in
    /// [`crate::refs`]), never left as a bare, unasserted observation. Two
    /// pairs: the H1 pair (a change
    /// inserted after a blank line vs the same content inserted before
    /// it), and the end-of-file pair (a branch commit that drops a file's
    /// trailing newline vs `main`'s SECOND commit, which restores one after
    /// an intermediate commit dropped it too) — for each, whether
    /// `git2::Diff::patchid` gives equal ids and whether
    /// `git show <sha> | git patch-id --stable` does, comparing the branch
    /// commit against that SPECIFIC main-side commit by SHA in both cases.
    /// ⚠ **`git cherry`'s mark is a DIFFERENT measurement, not of the same
    /// pair:** it reports one mark for the branch commit against `main`'s
    /// WHOLE history, and for the end-of-file fixture `main`'s FIRST
    /// commit is a byte-identical match to the branch commit (both remove
    /// the same trailing newline from the same base) — so the mark is
    /// fully explained by that unrelated exact match and says nothing
    /// about the branch commit's relationship to `main`'s second commit
    /// specifically. Recorded anyway, honestly labelled, because R42's own
    /// EOF criterion cites `git cherry`'s mark without distinguishing
    /// which main-side commit produces it.
    #[test]
    fn r40_probe_m_h1_and_eof_pairs_patchid_and_git_cherry() {
        // ── H1 pair ──
        let h1 = TempDir::new().unwrap();
        git_fixture(h1.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(h1.path().join("f"), "a\n\nb\n").unwrap();
        git_fixture(h1.path(), &["add", "f"]);
        git_fixture(h1.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(h1.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(h1.path().join("f"), "a\n\nx\nb\n").unwrap();
        git_fixture(
            h1.path(),
            &["commit", "-aq", "-m", "feat: x after blank #2"],
        );
        let feat_sha = git_out(h1.path(), &["rev-parse", "HEAD"]);
        git_fixture(h1.path(), &["checkout", "-q", "main"]);
        std::fs::write(h1.path().join("f"), "a\nx\n\nb\n").unwrap();
        git_fixture(
            h1.path(),
            &["commit", "-aq", "-m", "chore: x before blank #3"],
        );
        let main_sha = git_out(h1.path(), &["rev-parse", "HEAD"]);

        let h1_repo = git2::Repository::open(h1.path()).unwrap();
        let feat_id = git2::Oid::from_str(&feat_sha).unwrap();
        let main_id = git2::Oid::from_str(&main_sha).unwrap();
        let h1_git2_equal = commit_patchid(&h1_repo, feat_id).unwrap()
            == commit_patchid(&h1_repo, main_id).unwrap();
        let h1_git_equal =
            git_patch_id_stable(h1.path(), &feat_sha) == git_patch_id_stable(h1.path(), &main_sha);
        let (h1_cherry_code, h1_marks) = git_cherry_marks(h1.path(), "main", "feat");

        // ── end-of-file pair ── branch drops the trailing newline from the
        // base; main's SECOND commit restores it after main's first commit
        // dropped it too (mirroring the branch's own edit, then reversing
        // it) — the pair R42's EOF criterion compares.
        let eof = TempDir::new().unwrap();
        git_fixture(eof.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(eof.path().join("f"), "a\nb\n").unwrap();
        git_fixture(eof.path(), &["add", "f"]);
        git_fixture(eof.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(eof.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(eof.path().join("f"), "a\nb").unwrap();
        git_fixture(
            eof.path(),
            &["commit", "-aq", "-m", "feat: drop trailing newline #2"],
        );
        let branch_sha = git_out(eof.path(), &["rev-parse", "HEAD"]);
        git_fixture(eof.path(), &["checkout", "-q", "main"]);
        std::fs::write(eof.path().join("f"), "a\nb").unwrap();
        git_fixture(
            eof.path(),
            &["commit", "-aq", "-m", "chore: drop trailing newline #3"],
        );
        std::fs::write(eof.path().join("f"), "a\nb\n").unwrap();
        git_fixture(
            eof.path(),
            &["commit", "-aq", "-m", "chore: restore trailing newline #4"],
        );
        let m2_sha = git_out(eof.path(), &["rev-parse", "HEAD"]);

        let eof_repo = git2::Repository::open(eof.path()).unwrap();
        let branch_id = git2::Oid::from_str(&branch_sha).unwrap();
        let m2_id = git2::Oid::from_str(&m2_sha).unwrap();
        let eof_git2_equal = commit_patchid(&eof_repo, branch_id).unwrap()
            == commit_patchid(&eof_repo, m2_id).unwrap();
        let eof_git_equal = git_patch_id_stable(eof.path(), &branch_sha)
            == git_patch_id_stable(eof.path(), &m2_sha);
        let (eof_cherry_code, eof_marks) = git_cherry_marks(eof.path(), "main", "feat");

        println!(
            "R40 probe (m): H1 pair — git2::Diff::patchid equal={h1_git2_equal}, \
             `git patch-id --stable` equal={h1_git_equal}, `git cherry main feat` \
             exit={h1_cherry_code} marks={h1_marks:?}; end-of-file pair (branch's \
             drop-the-newline commit vs main's SECOND, restore-the-newline commit, compared \
             by SHA directly) — git2::Diff::patchid equal={eof_git2_equal}, \
             `git patch-id --stable` equal={eof_git_equal}; `git cherry main feat`'s mark \
             (branch vs ALL of main, main's byte-identical FIRST commit included, so this \
             does NOT isolate the second-commit pair above) exit={eof_cherry_code} \
             marks={eof_marks:?}"
        );

        // MEASURED (both runs): Warden's reading of libgit2 1.9.7's vendored
        // source predicted equal ids and `-` for both pairs — confirmed
        // directly, not merely inferred, for the H1 pair and for the
        // end-of-file pair's PATCH-ID comparison (computed directly by SHA,
        // branch commit vs main's second commit). Both patch-id instruments
        // (git2's and git's own) treat both pairs as "the same patch"; only
        // stage 3's per-line origin sequence, examined directly rather than
        // through a patch-id, can tell them apart.
        assert!(
            h1_git2_equal && h1_git_equal,
            "H1 pair: both patch-id instruments must agree the patch-ids collide"
        );
        assert_eq!(
            (h1_cherry_code, h1_marks),
            (0, vec!['-']),
            "H1 pair: git cherry must mark it matched"
        );
        assert!(
            eof_git2_equal && eof_git_equal,
            "end-of-file pair (branch vs main's SECOND commit, by SHA): both patch-id \
             instruments must agree the patch-ids collide"
        );
        // NOT a measurement of the branch-vs-second-commit pair above — see
        // this test's own doc comment. Recorded because R42's EOF criterion
        // cites `git cherry`'s mark without that distinction, and pinned
        // here rather than left unrecorded.
        assert_eq!(
            (eof_cherry_code, eof_marks),
            (0, vec!['-']),
            "the branch's one commit, matched against ALL of main (explained by main's \
             byte-identical FIRST commit, not specifically by its second)"
        );
    }

    /// ⛔ **NAMED RESIDUAL (Warden's M-A finding, `#3704` round 4) —
    /// MEASURED here, not merely inferred from source, and NOT a claim
    /// that the measured outcome is correct.** Whether and how to close
    /// this gap (a backup-ref before the delete, or accepting the residual
    /// as named and bounded) is Peter's decision, not resolved by this
    /// test — this test is DELIBERATELY not wired to fail on the current
    /// behaviour; if a future change alters what is measured below, THIS
    /// TEST is meant to be flipped on purpose, not read as a regression a
    /// fix broke.
    ///
    /// Patch-id and R42 (e)'s stage-3 origin sequence together pin
    /// everything about a text change EXCEPT its absolute location: line
    /// numbers are dropped by patch-id (by design — see
    /// [`crate::patch_equivalence`]'s own probes (h)/(m) on blank-line and
    /// EOF-marker placement) and hunk line numbers never enter the origin
    /// sequence either (also by design — a rebase's line-number shift must
    /// not refuse a genuinely landed commit). Neither layer records WHERE
    /// in the file a hunk sits, only what it contains. So the SAME
    /// insertion made into a SECOND, textually-identical context block (a
    /// repeated stanza, separated from the first by unrelated lines) is
    /// indistinguishable to this classifier from the branch's own
    /// insertion landing at the FIRST occurrence: same patch-id, same
    /// stage-1 delta key, same stage-3 origin sequence (content included —
    /// this is not a whitespace-only match, every byte agrees).
    ///
    /// Fixture: a file with two copies of an identical 6-line stanza,
    /// separated by 7 unrelated "gap" lines (more than 6, per the finding).
    /// The branch inserts `X` after line 3 of the FIRST copy; `main`
    /// separately inserts `X` after line 3 of the SECOND copy — a
    /// different, unrelated edit that happens to be textually identical
    /// once reduced to "3 lines of context, one inserted line, 3 lines of
    /// context".
    #[test]
    fn m_a_same_insertion_into_a_repeated_stanza_is_a_named_residual() {
        let stanza = "line1\nline2\nline3\nline4\nline5\nline6\n";
        let gap = "gap1\ngap2\ngap3\ngap4\ngap5\ngap6\ngap7\n";

        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("f"), format!("{stanza}{gap}{stanza}")).unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);

        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(
            fx.path().join("f"),
            format!("line1\nline2\nline3\nX\nline4\nline5\nline6\n{gap}{stanza}"),
        )
        .unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: insert X in stanza one #2"],
        );
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(
            fx.path().join("f"),
            format!("{stanza}{gap}line1\nline2\nline3\nX\nline4\nline5\nline6\n"),
        )
        .unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "chore: insert X in stanza two #3"],
        );
        let main_sha = git_out(fx.path(), &["rev-parse", "main"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let branch_id = git2::Oid::from_str(&branch_sha).unwrap();
        let main_id = git2::Oid::from_str(&main_sha).unwrap();

        let git2_patchid_equal =
            commit_patchid(&repo, branch_id).unwrap() == commit_patchid(&repo, main_id).unwrap();
        let git_patchid_equal = git_patch_id_stable(fx.path(), &branch_sha)
            == git_patch_id_stable(fx.path(), &main_sha);
        let confirm_outcome = confirm_commits(&repo, branch_id, main_id).unwrap();
        let (cherry_code, cherry_marks) = git_cherry_marks(fx.path(), "main", "feat");

        let main_ref = crate::refs::resolve_trunk(&repo).unwrap();
        let branch_ref = crate::refs::resolve_branch(&repo, "feat").unwrap();
        let Outcome::Classified(classified) = classify(&repo, &main_ref, &branch_ref).unwrap()
        else {
            panic!("expected a classification");
        };
        let classification = classified
            .into_iter()
            .map(|c| c.classification.label())
            .collect::<Vec<_>>();

        println!(
            "M-A: git2::Diff::patchid equal={git2_patchid_equal}, `git patch-id --stable` \
             equal={git_patchid_equal}, confirm_commits={confirm_outcome:?}, \
             `git cherry main feat` exit={cherry_code} marks={cherry_marks:?}, \
             classify={classification:?}"
        );

        // MEASURED, reproducing Warden's inference exactly: every layer
        // this classifier has agrees the two commits are "the same
        // change", because none of them records WHERE the change is.
        assert!(
            git2_patchid_equal && git_patchid_equal,
            "both patch-id instruments must agree the patch-ids collide across stanzas"
        );
        assert_eq!(
            confirm_outcome,
            PairOutcome::Confirmed,
            "stage 1 (delta key) and stage 3 (origin sequence, full bytes) must both agree — \
             this is a genuine byte-for-byte confirmation, not a whitespace-only one"
        );
        assert_eq!(
            classification,
            vec!["landed"],
            "⛔ NAMED RESIDUAL, not a correctness claim: classify() reports `landed` for an \
             insertion at the WRONG stanza because nothing in this classifier records hunk \
             location — see this test's own doc comment. If this assertion ever needs to \
             change, that is R42 being deliberately amended to close the residual, not a \
             regression."
        );
        assert_eq!(
            (cherry_code, cherry_marks),
            (0, vec!['-']),
            "git cherry independently agrees — the residual is not an artifact of this \
             library's own instrument"
        );
    }
}

#[cfg(test)]
mod tests {
    //! R42's own "classification returns …" criteria, exercised against
    //! the real, public [`classify`] end to end — never a stub — plus
    //! R43's differential test against `git cherry`, the reference
    //! instrument the `#3704` measurement itself used.

    use std::path::Path;
    use std::process::Command;

    use tempfile::TempDir;

    use super::*;
    use crate::refs;

    fn git_fixture(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn git_out(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?} failed: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git cherry <upstream> <head>`'s exit code and per-line leading
    /// marks — never panics on a non-zero exit, since "no merge base"
    /// (rc 128) is itself a real, distinguishable outcome.
    fn git_cherry(dir: &Path, upstream: &str, head: &str) -> (i32, Vec<char>) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["cherry", upstream, head])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        let code = out.status.code().unwrap_or(-1);
        let marks = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.chars().next())
            .collect();
        (code, marks)
    }

    fn chmod_executable(path: &Path) {
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(path, perms).unwrap();
    }

    fn identities(repo: &git2::Repository, branch: &str) -> (ResolvedRef, ResolvedRef) {
        (
            refs::resolve_trunk(repo).unwrap(),
            refs::resolve_branch(repo, branch).unwrap(),
        )
    }

    /// `classify` for a fixture that must be classified (neither declined nor
    /// an error).
    fn classified_of(
        repo: &git2::Repository,
        main: &ResolvedRef,
        branch: &ResolvedRef,
    ) -> Vec<Classified> {
        match classify(repo, main, branch).unwrap() {
            Outcome::Classified(c) => c,
            other => panic!("expected a classification, got {other:?}"),
        }
    }

    fn labels(classified: &[Classified]) -> Vec<&'static str> {
        classified
            .iter()
            .map(|c| c.classification.label())
            .collect()
    }

    /// R43's own per-commit assertion, for the four ORDINARY fixtures only
    /// (no merge, no empty commit, no whitespace-only or binary/mode-only
    /// divergence — those are R43's separate "deliberate divergence"
    /// tests, each asserting both instruments independently rather than
    /// requiring them to agree). Keyed on SHA throughout, against an
    /// INDEPENDENT oracle (`git rev-list --reverse main..feat`) — never on
    /// position or on `classified.len()` itself, which would make a
    /// classifier that drops or reorders a commit invisible to this check
    /// (the git-side marks would just zip against however many entries
    /// `classified` happened to have, and a fixture whose label sequence
    /// reads the same reversed would give an order check that asserts
    /// nothing). Three things are verified, in order: (1) `classified`'s
    /// own SHA sequence equals the rev-list oracle's, exactly — a HARD
    /// failure, not `inconclusive:`, since a mismatch here is a classifier
    /// defect, not an apparatus one; (2) `git cherry`'s own listed SHA
    /// sequence (parsed as `<mark> <sha>` per line, never assumed to align
    /// positionally) equals the same oracle — `inconclusive:` if not,
    /// since that is the instrument failing to reproduce the regime, per
    /// R43's own precondition; (3) for every SHA, `classified`'s
    /// classification matches the mark `git cherry` printed for that exact
    /// SHA — `-` ⇔ `landed`, `+` ⇔ `unlanded`.
    fn assert_matches_git_cherry_ordinary(dir: &Path, classified: &[Classified]) {
        let oracle: Vec<String> = git_out(dir, &["rev-list", "--reverse", "main..feat"])
            .lines()
            .map(str::to_string)
            .collect();

        let classified_shas: Vec<String> =
            classified.iter().map(|c| c.commit.to_string()).collect();
        assert_eq!(
            classified_shas, oracle,
            "classify() must enumerate exactly `git rev-list --reverse main..feat`'s own \
             sequence, in the same order — a classifier defect, not an apparatus one"
        );

        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["cherry", "main", "feat"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        let mut cherry_order = Vec::new();
        let mut mark_by_sha = std::collections::HashMap::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let mut parts = line.split_whitespace();
            let (Some(mark_str), Some(sha)) = (parts.next(), parts.next()) else {
                panic!("inconclusive: unparseable `git cherry` line: {line:?}");
            };
            let mark = mark_str
                .chars()
                .next()
                .unwrap_or_else(|| panic!("inconclusive: empty mark on line {line:?}"));
            cherry_order.push(sha.to_string());
            mark_by_sha.insert(sha.to_string(), mark);
        }
        assert!(
            out.status.success() && cherry_order == oracle,
            "inconclusive: `git cherry main feat` must exit 0 and list exactly {oracle:?} in \
             that order, got success={} order={cherry_order:?}",
            out.status.success()
        );

        for c in classified {
            let sha = c.commit.to_string();
            let mark = mark_by_sha[&sha];
            let expected = match mark {
                '-' => Classification::Landed,
                '+' => Classification::Unlanded,
                other => panic!("inconclusive: unexpected git cherry mark {other:?} for {sha}"),
            };
            assert_eq!(
                c.classification, expected,
                "commit {sha} classified {:?}, git cherry marked {mark}",
                c.classification
            );
        }
    }

    /// R36's third criterion / R42 criterion 1's own fixture, and R43's
    /// ordinary fixture (i): three non-empty text commits on `feat`, each
    /// cherry-picked onto an ADVANCED `main` (one unrelated commit first),
    /// so `feat` is NOT an ancestor of `main` even though every commit's
    /// content now is. Returns the repo directory and the three
    /// branch-side SHAs, oldest first.
    fn three_cherry_picked_commits_fixture() -> (TempDir, Vec<String>) {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        for (name, content, msg) in [
            ("a.txt", "one\n", "feat: a #2"),
            ("b.txt", "two\n", "feat: b #2"),
            ("c.txt", "three\n", "feat: c #2"),
        ] {
            std::fs::write(fx.path().join(name), content).unwrap();
            git_fixture(fx.path(), &["add", name]);
            git_fixture(fx.path(), &["commit", "-q", "-m", msg]);
        }
        let branch_shas: Vec<String> = git_out(fx.path(), &["rev-list", "--reverse", "main..feat"])
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(branch_shas.len(), 3, "fixture sanity");

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        for sha in &branch_shas {
            git_fixture(fx.path(), &["cherry-pick", sha]);
        }
        (fx, branch_shas)
    }

    // ─── R42 (a)-(f): "classification returns …" criteria ───

    /// R42 criterion 1 / R43 ordinary fixture (i).
    #[test]
    fn r42_criterion_1_and_r43_fixture_i_three_cherry_picked_commits_all_landed() {
        let (fx, _) = three_cherry_picked_commits_fixture();
        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed", "landed", "landed"]);
        assert_matches_git_cherry_ordinary(fx.path(), &classified);
    }

    /// R42 criterion 2's classification half / R43 ordinary fixture (ii).
    #[test]
    fn r42_criterion_2_and_r43_fixture_ii_a_fourth_unrelated_commit_is_unlanded() {
        let (fx, _) = three_cherry_picked_commits_fixture();
        git_fixture(fx.path(), &["checkout", "-q", "feat"]);
        std::fs::write(fx.path().join("d.txt"), "four\n").unwrap();
        git_fixture(fx.path(), &["add", "d.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: d #5"]);
        let fourth_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(
            labels(&classified),
            vec!["landed", "landed", "landed", "unlanded"]
        );
        assert_eq!(classified.last().unwrap().commit.to_string(), fourth_sha);
        assert_matches_git_cherry_ordinary(fx.path(), &classified);
    }

    /// R43 ordinary fixture (iii) — the POSITIVE CONTROL: a branch wholly
    /// unlanded, `main` unmoved. Every mark MUST be `+`/`unlanded`; a run
    /// in which this test is not red under a seeded all-`landed` classifier
    /// does not count. The seeded-run record is not in this repository.
    #[test]
    fn r43_fixture_iii_wholly_unlanded_branch_positive_control() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("a.txt"), "one\n").unwrap();
        git_fixture(fx.path(), &["add", "a.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: a #2"]);
        std::fs::write(fx.path().join("b.txt"), "two\n").unwrap();
        git_fixture(fx.path(), &["add", "b.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: b #3"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded", "unlanded"]);
        assert_matches_git_cherry_ordinary(fx.path(), &classified);
    }

    /// R43 ordinary fixture (iv): a branch partly cherry-picked (first and
    /// third commits), with `main` ALSO carrying its own unrelated commits
    /// interspersed between the two cherry-picks — not just one, and not
    /// contiguous with the branch-side commits' own order.
    #[test]
    fn r43_fixture_iv_partly_cherry_picked_with_main_carrying_unrelated_commits() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("x.txt"), "x\n").unwrap();
        git_fixture(fx.path(), &["add", "x.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: x #2"]);
        let x_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        std::fs::write(fx.path().join("y.txt"), "y\n").unwrap();
        git_fixture(fx.path(), &["add", "y.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: y #3"]);
        std::fs::write(fx.path().join("z.txt"), "z\n").unwrap();
        git_fixture(fx.path(), &["add", "z.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: z #4"]);
        let z_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: trunk-1 #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &x_sha]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: trunk-2 #10"],
        );
        git_fixture(fx.path(), &["cherry-pick", &z_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed", "unlanded", "landed"]);
        assert_matches_git_cherry_ordinary(fx.path(), &classified);
    }

    /// R42 criterion 3 / R43's whitespace-only DELIBERATE DIVERGENCE:
    /// asserts BOTH instruments' outputs — tool: `whitespace-differs`;
    /// git: `-` (matched), asserted as a PRECONDITION (`inconclusive:` if
    /// the fixture does not reproduce the patch-id blindness R40 probe (h)
    /// measured, never a silent pass).
    #[test]
    fn r42_criterion_3_and_r43_divergence_whitespace_only() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("a.py"), "def f():\n    return 1\n").unwrap();
        git_fixture(fx.path(), &["add", "a.py"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "chore: a.py #2"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("a.py"), "def f():\n    return 1\nx = 1\n").unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "feat: x #3"]);
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(
            fx.path().join("a.py"),
            "def f():\n    return 1\n    x = 1\n",
        )
        .unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "chore: main x #4"]);

        let (cherry_code, marks) = git_cherry(fx.path(), "main", "feat");
        assert!(
            cherry_code == 0 && marks == vec!['-'],
            "inconclusive: this fixture requires `git cherry main feat` to exit 0 and mark the \
             whitespace-only-divergent commit `-` for R42's whitespace-blindness regime to be \
             exercised; got code={cherry_code} marks={marks:?}"
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["whitespace-differs"]);
        assert_eq!(classified[0].commit.to_string(), branch_sha);
    }

    /// R42 criterion 4 (the merge-in-range decline, revision 5) / R43's merge
    /// DELIBERATE DIVERGENCE: the tool returns the merge-in-range outcome
    /// naming the merge commit's full SHA (`#3641`: no longer an error, so R36
    /// can fall through to R45); git (R40 probe (k), re-asserted here) marks
    /// the range's two NON-merge commits `+` `+` and prints nothing for the
    /// merge commit's own line.
    #[test]
    fn r42_criterion_4_and_r43_divergence_merge_in_range() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "feat: a #2"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "side", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "side: s #3"],
        );
        git_fixture(fx.path(), &["checkout", "-q", "feat"]);
        git_fixture(
            fx.path(),
            &[
                "merge",
                "--no-ff",
                "-q",
                "-m",
                "Merge side into feat #4",
                "side",
            ],
        );
        let merge_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let outcome = classify(&repo, &main, &branch).unwrap();
        let Outcome::MergeInRange(shas) = &outcome else {
            panic!("expected the merge-in-range decline: {outcome:?}");
        };
        assert_eq!(
            shas.iter().map(ToString::to_string).collect::<Vec<_>>(),
            vec![merge_sha]
        );

        let (cherry_code, marks) = git_cherry(fx.path(), "main", "feat");
        assert_eq!(
            (cherry_code, marks),
            (0, vec!['+', '+']),
            "R40 probe (k)'s own recorded outcome, re-asserted here"
        );
    }

    /// R42 criterion 5 (`--allow-empty` never consults the counterparty
    /// set) / R43's empty-commit DELIBERATE DIVERGENCE: `main` ALSO holds
    /// an unrelated empty commit — the configuration R40 probe (l) found
    /// makes `git cherry` FLIP to matched (`-`) — and the tool still
    /// classifies `unlanded` regardless, per (d)'s unconditional rule.
    #[test]
    fn r42_criterion_5_and_r43_divergence_empty_commit() {
        let (fx, _) = three_cherry_picked_commits_fixture();
        git_fixture(fx.path(), &["checkout", "-q", "feat"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "feat: empty #5"],
        );
        let empty_sha = git_out(fx.path(), &["rev-parse", "feat"]);
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &[
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "chore: also empty #6",
            ],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(
            labels(&classified),
            vec!["landed", "landed", "landed", "unlanded"]
        );
        assert_eq!(classified.last().unwrap().commit.to_string(), empty_sha);

        let (cherry_code, marks) = git_cherry(fx.path(), "main", "feat");
        assert_eq!(
            (cherry_code, marks.last().copied()),
            (0, Some('-')),
            "R40 probe (l)'s own recorded divergence, re-asserted here: git cherry must mark \
             the empty commit matched once main holds one too, which is exactly the false \
             match R42 (d) exists to refuse"
        );
    }

    /// R42's H1 criterion (Warden's review, `#3704` round 3) — a branch
    /// commit inserts `x` AFTER a blank line; `main` inserts the SAME
    /// content BEFORE it. R40 probe (m) measured both patch-id instruments
    /// (`git2::Diff::patchid` and `git patch-id --stable`) AND `git cherry`
    /// treating this as a matched patch — yet the two edits produce
    /// DIFFERENT FILE CONTENT, and blank-line placement is meaningful in
    /// Markdown, YAML and Python literals. Stage 3's per-line origin
    /// sequence is what tells them apart (at 3a, before whitespace-stripped
    /// content is even compared): the branch's sequence is
    /// `[ctx, ctx, +, ctx]` and main's is `[ctx, +, ctx, ctx]` — different
    /// positions for the same content.
    #[test]
    fn r42_h1_blank_line_placement_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("f"), "a\n\nb\n").unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("f"), "a\n\nx\nb\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: x after blank #2"],
        );
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("f"), "a\nx\n\nb\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "chore: x before blank #3"],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        // The classification assertion is NOT conditioned on git cherry's
        // mark, per R42's own H1 criterion text ("the test records what
        // `git cherry` prints ... and does not condition on it") — this
        // line runs and is checked regardless of what the assertion below
        // finds.
        assert_eq!(labels(&classified), vec!["unlanded"]);
        assert_eq!(classified[0].commit.to_string(), branch_sha);

        // R43's own H1 deliberate-divergence criterion: assert BOTH
        // instruments' outputs, git-side expectation cited from R40 (m)'s
        // own recorded, pinned value — not from recollection, and not left
        // as a mere `println!` (a divergence test asserts, it does not
        // just observe).
        assert_eq!(
            git_cherry(fx.path(), "main", "feat"),
            (0, vec!['-']),
            "R40 probe (m)'s own recorded outcome, re-asserted here: git cherry marks this \
             matched even though the tool refuses it — stage 3's origin sequence is what \
             refuses where neither patch-id instrument does"
        );
    }

    /// R42's end-of-file CRITERION, as amended by Peter (`#3704`):
    /// `main`'s FIRST commit now ALSO adds an unrelated file
    /// (`other.txt`) in the same commit — without it, the branch commit and
    /// `main`'s first commit are the identical diff from the identical
    /// parent tree to the identical target tree, every stage agrees, and
    /// `classify()` correctly returns `landed` (§3's "landed on `main`,
    /// then reverted there" residual — MEASURED on the fixture as first
    /// written, before this amendment: `["landed"]`, not the criterion's
    /// then-stated `unlanded`). The extra file separates `main`'s first commit
    /// from the branch's at stage 1, leaving `main`'s SECOND commit
    /// (restoring the trailing newline) as the only candidate that reaches
    /// stage 3a, where the delete-side and add-side "no newline" markers
    /// differ in both variant and position (MEASURED, raw `LineEntry`
    /// dump): branch (drops the newline) is
    /// `[hunk, ctx, -"b\n", +"b", DeletionEofNoNewline]`; `main`'s second
    /// commit (restores it) is
    /// `[hunk, ctx, -"b", AdditionEofNoNewline, +"b\n"]` — even though R40
    /// probe (m) measured both patch-id instruments giving this pair equal
    /// ids. Asserts both halves the criterion now names: the `classify()`
    /// outcome, and the library-boundary pair confirmations, bypassing the
    /// patch-id candidate filter entirely via the now-public
    /// `confirm_commits` (§6).
    #[test]
    fn r42_end_of_file_criterion_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("f"), "a\nb\n").unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("f"), "a\nb").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: drop trailing newline #2"],
        );
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        // main's first commit: drops the newline AND, in the SAME commit,
        // adds `other.txt` — the amendment that separates it from the
        // branch's commit at stage 1.
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("f"), "a\nb").unwrap();
        std::fs::write(fx.path().join("other.txt"), "unrelated\n").unwrap();
        git_fixture(fx.path(), &["add", "other.txt"]);
        git_fixture(
            fx.path(),
            &[
                "commit",
                "-aq",
                "-m",
                "chore: drop trailing newline, also add other.txt #3",
            ],
        );
        let m1_sha = git_out(fx.path(), &["rev-parse", "main"]);
        std::fs::write(fx.path().join("f"), "a\nb\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "chore: restore trailing newline #4"],
        );
        let m2_sha = git_out(fx.path(), &["rev-parse", "main"]);

        // A throwaway commit, from the SAME base, reproducing main's first
        // commit WITH `other.txt` removed — the exact positive control
        // R42's own criterion text names ("against main's first commit,
        // with other.txt removed from it, the pair is confirmed"),
        // demonstrating that `other.txt` specifically is what separates it
        // from the branch commit, not some other accidental difference.
        git_fixture(fx.path(), &["checkout", "-qb", "control", &base_sha]);
        std::fs::write(fx.path().join("f"), "a\nb").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "control: drop trailing newline #2"],
        );
        let m1_without_other_sha = git_out(fx.path(), &["rev-parse", "control"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let branch_id = git2::Oid::from_str(&branch_sha).unwrap();
        let m1_id = git2::Oid::from_str(&m1_sha).unwrap();
        let m2_id = git2::Oid::from_str(&m2_sha).unwrap();
        let m1_without_other_id = git2::Oid::from_str(&m1_without_other_sha).unwrap();

        // The classify()-level half R42's criterion states directly.
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded"]);
        assert_eq!(classified[0].commit.to_string(), branch_sha);

        // The library-boundary half: against main's REAL first commit
        // (with other.txt), stage 1's delta sequence already differs (two
        // deltas vs the branch's one) — unconfirmed before stage 3 is ever
        // reached.
        assert_eq!(
            confirm_commits(&repo, branch_id, m1_id).unwrap(),
            PairOutcome::Unconfirmed,
            "main's real first commit carries an extra delta (other.txt) that the branch \
             commit does not — stage 1 refuses before stage 3 ever runs"
        );

        // Against main's second commit: stage 1 and stage 2 agree (no
        // binary deltas here), but stage 3a's origin sequence does not —
        // the property the criterion is actually about.
        assert_eq!(
            confirm_commits(&repo, branch_id, m2_id).unwrap(),
            PairOutcome::Unconfirmed,
            "the delete-side and add-side EOF markers must differ in variant and position at \
             stage 3a"
        );

        // Positive control: main's first commit WITH other.txt REMOVED is
        // exactly the branch's own diff, and confirms outright — proving
        // `other.txt` is what the amendment's separation depends on, not
        // an accident of the fixture.
        assert_eq!(
            confirm_commits(&repo, branch_id, m1_without_other_id).unwrap(),
            PairOutcome::Confirmed,
            "with other.txt removed, main's first commit is byte-for-byte the branch's own diff"
        );
    }

    /// R42 (a), revision 5 (no merge base — the conjunct is not evaluated and
    /// R36 falls to R45, which classifies the whole tip tree): an orphan branch
    /// sharing no history with `main` at all.
    #[test]
    fn r42_criterion_6_orphan_branch_with_no_merge_base_declines() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-q", "--orphan", "feat"]);
        std::fs::write(fx.path().join("orphan.txt"), "orphan\n").unwrap();
        git_fixture(fx.path(), &["add", "orphan.txt"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: orphan-root #2"]);
        let orphan_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let outcome = classify(&repo, &main, &branch).unwrap();
        assert!(
            matches!(outcome, Outcome::NoMergeBase),
            "the conjunct must decline (orphan commit {orphan_sha}): {outcome:?}"
        );
    }

    /// R42's binary criterion / R43's binary-pair DELIBERATE DIVERGENCE,
    /// exercised against the REAL [`classify`] end to end — this crate's
    /// only coverage per the `#3704` dispatch (no black-box scenario
    /// reaches it). The second commit (blob B, not cherry-picked) is a
    /// patch-id CANDIDATE against main's cherry-picked copy of commit A
    /// (R40 probe (i)'s measured collision), but fails confirmation at
    /// (e)'s STAGE 2 (the blob ids differ) — before stage 3 (text content)
    /// ever runs — so it classifies `unlanded`, never `whitespace-differs`:
    /// a stage-2 failure is a structural mismatch, not a text-only one.
    /// This is the corrected reading DaVinci locked as R42 (e)'s `#3704`
    /// correction, after Forge reported the draft (e)'s single-class rule
    /// contradicted this criterion; the earlier build of this test asserted
    /// `WhitespaceDiffers` here and is superseded by this version.
    #[test]
    fn r42_criterion_7_and_r43_divergence_binary_pair() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("img.bin"), [9u8, 9, 9, 0, 1, 2]).unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "feat: blob a #2"]);
        let commit_a_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        std::fs::write(fx.path().join("img.bin"), [7u8, 7, 7, 7, 7, 7, 7]).unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "feat: blob b #3"]);
        let commit_b_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // An unrelated advance on main FIRST — without it, main's
        // cherry-pick of commit A shares its parent and (fixture identity
        // fixed) reproduces the SAME sha as commit A, collapsing the range
        // to one commit instead of two (measured the hard way — see the
        // `probes` module's `r40_probe_i` doc comment).
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &commit_a_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(classified[0].commit.to_string(), commit_a_sha);
        assert_eq!(classified[0].classification, Classification::Landed);
        assert_eq!(classified[1].commit.to_string(), commit_b_sha);
        assert_eq!(
            classified[1].classification,
            Classification::Unlanded,
            "a blob-id mismatch is a STAGE-2 failure (structural), not a stage-3 (text-only) \
             one — R42 (e)'s `#3704` correction means this is `unlanded`, never \
             `whitespace-differs`"
        );

        // R43's own binary-pair divergence framing (R42 (e)'s `#3704` correction): the
        // two instruments now AGREE on commit B's class (tool: `unlanded`;
        // git: `+`, both meaning "not landed") even though their patch-ids
        // disagree — the agreement is manufactured by (e)'s blob-id stage,
        // not by the patch-id instrument itself.
        let (cherry_code, marks) = git_cherry(fx.path(), "main", "feat");
        assert_eq!(
            (cherry_code, marks),
            (0, vec!['-', '+']),
            "R40 probe (i)'s own recorded outcome, re-asserted here: git's own patch-id (via \
             the rendered patch's index line) tells the two blobs apart even though \
             git2::Diff::patchid with default options does not"
        );
    }

    /// R42 criterion 8, first half: a mode-only change cherry-picked
    /// verbatim onto `main` classifies `landed`.
    #[test]
    fn r42_criterion_8_mode_only_change_cherry_picked_verbatim_is_landed() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\n").unwrap();
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        chmod_executable(&fx.path().join("run.sh"));
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: chmod run.sh #2"]);
        let mode_only_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &mode_only_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed"]);
    }

    /// R42 criterion 8, second half: the SAME mode-only change against a
    /// `main` that instead changed `run.sh`'s CONTENT, not its mode,
    /// classifies `unlanded` — no candidate at all (R40 probe (j): the
    /// two patch-ids differ), so this half needs no confirmation-level
    /// tie-breaking to get right.
    #[test]
    fn r42_criterion_8_mode_only_change_against_content_only_counterpart_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\n").unwrap();
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        chmod_executable(&fx.path().join("run.sh"));
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: chmod run.sh #2"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("run.sh"), "echo changed\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "chore: run.sh content #3"],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded"]);
    }

    // ─── L4: binary add, binary delete, binary <-> text transitions ───

    /// L4: a binary add, cherry-picked onto `main` verbatim, is `landed`.
    #[test]
    fn l4_binary_add_cherry_picked_is_landed() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "feat: add img.bin #2"]);
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &branch_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed"]);
    }

    /// L4: a binary add against a DIFFERENT blob at the same path is
    /// `unlanded` — stage 2's new-side blob id is what tells them apart,
    /// the old side being trivially equal (zero) on both.
    #[test]
    fn l4_binary_add_different_blob_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "-m", "feat: add img.bin B1 #2"],
        );

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("img.bin"), [9u8, 9, 9, 0, 1, 2]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "-m", "chore: add img.bin B2 #3"],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded"]);
    }

    /// L4: a binary delete, cherry-picked onto `main` verbatim, is
    /// `landed`.
    #[test]
    fn l4_binary_delete_cherry_picked_is_landed() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        git_fixture(fx.path(), &["rm", "-q", "img.bin"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "-m", "feat: delete img.bin #2"],
        );
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &branch_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed"]);
    }

    /// L4: a binary delete of one blob, against `main` first replacing it
    /// with a DIFFERENT blob and then deleting THAT — `unlanded` either
    /// way (a candidate that fails at stage 2's old-side blob id, or no
    /// candidate at all, per R42's own criterion text); this test asserts
    /// only the class, not which path produced it.
    #[test]
    fn l4_binary_delete_different_blob_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        git_fixture(fx.path(), &["rm", "-q", "img.bin"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "-m", "feat: delete img.bin #2"],
        );

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("img.bin"), [9u8, 9, 9, 0, 1, 2]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "-m", "chore: replace img.bin with B2 #3"],
        );
        git_fixture(fx.path(), &["rm", "-q", "img.bin"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "-m", "chore: delete img.bin #4"],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded"]);
    }

    /// L4: a text file replaced with content libgit2 flags binary,
    /// cherry-picked onto `main` verbatim, is `landed`.
    #[test]
    fn l4_text_to_binary_cherry_picked_is_landed() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("f"), "hello world\n").unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("f"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: f becomes binary #2"],
        );
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &branch_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed"]);
    }

    /// L4: the same text-to-binary transition against a DIFFERENT binary
    /// replacement on `main` is `unlanded`.
    #[test]
    fn l4_text_to_binary_different_content_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("f"), "hello world\n").unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("f"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: f becomes binary #2"],
        );

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("f"), [7u8, 7, 7, 7, 7]).unwrap();
        git_fixture(
            fx.path(),
            &[
                "commit",
                "-aq",
                "-m",
                "chore: f becomes different binary #3",
            ],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded"]);
    }

    /// L4, the reverse transition: a binary file replaced with text,
    /// cherry-picked onto `main` verbatim, is `landed`.
    #[test]
    fn l4_binary_to_text_cherry_picked_is_landed() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("img.bin"), "hello\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: img.bin becomes text #2"],
        );
        let branch_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &branch_sha]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed"]);
    }

    /// L4: the same binary-to-text transition against DIFFERENT text on
    /// `main` is `unlanded`.
    #[test]
    fn l4_binary_to_text_different_content_is_unlanded() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
        git_fixture(fx.path(), &["add", "img.bin"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("img.bin"), "hello\n").unwrap();
        git_fixture(
            fx.path(),
            &["commit", "-aq", "-m", "feat: img.bin becomes text #2"],
        );

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        std::fs::write(fx.path().join("img.bin"), "goodbye\n").unwrap();
        git_fixture(
            fx.path(),
            &[
                "commit",
                "-aq",
                "-m",
                "chore: img.bin becomes different text #3",
            ],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["unlanded"]);
    }

    // ─── Stage 1 as the refusing stage; M >= 1; L2 ───

    /// R42's "stage 1 as the refusing stage" criterion: under R40 (j), a
    /// mode difference already changes the libgit2 patch-id, so
    /// `classify()`'s own candidate filter never lets two commits differing
    /// ONLY in mode reach confirmation as a pair at all — this property is
    /// therefore tested directly against [`confirm_commits`], with no
    /// candidate filter (§6), the property R40 (i) showed cannot be
    /// assumed from the instrument.
    #[test]
    fn r42_stage_1_mode_mismatch_refuses_at_the_library_boundary() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\n").unwrap();
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // Commit A: content change AND mode change.
        git_fixture(fx.path(), &["checkout", "-qb", "a"]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\necho more\n").unwrap();
        chmod_executable(&fx.path().join("run.sh"));
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "a: content and mode #2"]);
        let a_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // Commit B: the IDENTICAL content change, mode unchanged.
        git_fixture(fx.path(), &["checkout", "-qb", "b", &base_sha]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\necho more\n").unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "b: content only #2"]);
        let b_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        // Commit C: the IDENTICAL content change AND the SAME mode change —
        // the positive control.
        git_fixture(fx.path(), &["checkout", "-qb", "c", &base_sha]);
        std::fs::write(fx.path().join("run.sh"), "echo hi\necho more\n").unwrap();
        chmod_executable(&fx.path().join("run.sh"));
        git_fixture(fx.path(), &["add", "run.sh"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "c: content and mode #2"]);
        let c_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let a_id = git2::Oid::from_str(&a_sha).unwrap();
        let b_id = git2::Oid::from_str(&b_sha).unwrap();
        let c_id = git2::Oid::from_str(&c_sha).unwrap();

        assert_eq!(
            confirm_commits(&repo, a_id, b_id).unwrap(),
            PairOutcome::Unconfirmed,
            "a mode mismatch must refuse at stage 1, even with identical content"
        );
        assert_eq!(
            confirm_commits(&repo, a_id, c_id).unwrap(),
            PairOutcome::Confirmed,
            "positive control: identical content AND identical mode change must confirm"
        );
    }

    /// R42 (f), M1's own library-boundary criterion: `classify()` called
    /// directly with a branch identity that IS an ancestor of `main` (an
    /// empty `main..<branch>` range) refuses `OperationalFailure` — never a
    /// `0 of 0` "every commit landed" result. This bypasses
    /// `cleanup::predicate`'s own ancestry pre-check entirely, which is the
    /// whole point: the invariant belongs to `classify` itself, not to
    /// whichever caller happens to check ancestry first.
    #[test]
    fn r42_m_at_least_one_fails_closed_at_the_library_boundary() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        // `feat` is an ancestor of `main` by construction: branched off
        // main, then main alone advances.
        git_fixture(fx.path(), &["branch", "feat"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: advance #2"],
        );

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let err = classify(&repo, &main, &branch).unwrap_err();
        assert!(
            matches!(err, MergeError::OperationalFailure { .. }),
            "{err:?}"
        );
        assert_eq!(err.exit_code(), 3, "{err:?}");
        assert_eq!(err.reason_id(), "operational-failure", "{err:?}");
    }

    /// R42's L2 fix, tested directly: a commit whose PARENT OBJECT is
    /// unreadable (not absent — `parent_count()` still reports 1) must fail
    /// closed (`OperationalFailure`), never be silently treated as a root
    /// commit diffed against the empty tree. Reached via [`confirm_commits`]
    /// rather than [`classify`]'s own revwalk, which would fail first (on
    /// the SAME unreadable object, for a different reason: it needs to
    /// enumerate the parent to walk past it) and never isolate
    /// `commit_diff`'s own `parent(0)` call specifically.
    #[test]
    fn r42_l2_unreadable_parent_object_fails_closed_not_silently_a_root() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        let parent_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        std::fs::write(fx.path().join("f"), "x\n").unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "child #2"]);
        let child_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        let child_id = git2::Oid::from_str(&child_sha).unwrap();

        // Positive control, BEFORE the chmod: the parent is readable, so
        // this succeeds.
        {
            let repo = git2::Repository::open(fx.path()).unwrap();
            confirm_commits(&repo, child_id, child_id).unwrap();
        }

        let (dir_part, file_part) = parent_sha.split_at(2);
        let object_path = fx
            .path()
            .join(".git/objects")
            .join(dir_part)
            .join(file_part);
        let mut perms = std::fs::metadata(&object_path).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o000);
        std::fs::set_permissions(&object_path, perms.clone()).unwrap();

        // A FRESH repository handle, so nothing from the positive control's
        // read is cached across the permission change.
        let repo = git2::Repository::open(fx.path()).unwrap();
        let err = confirm_commits(&repo, child_id, child_id).unwrap_err();

        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
        std::fs::set_permissions(&object_path, perms).unwrap();

        assert!(
            matches!(err, MergeError::OperationalFailure { .. }),
            "{err:?}"
        );
    }

    /// M-B (`#3704` round 4): `confirm_commits` refuses `OperationalFailure`
    /// when a commit has more than one parent — never silently diffs
    /// against just `parent(0)`, which would compare the merge against an
    /// ARBITRARILY CHOSEN side of it rather than refusing an operation this
    /// standalone primitive has no principled way to perform.
    #[test]
    fn r42_m_b_confirm_commits_refuses_a_merge_commit() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(fx.path(), &["checkout", "-qb", "side"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "side #2"],
        );
        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "main #3"],
        );
        let single_parent_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        git_fixture(
            fx.path(),
            &["merge", "--no-ff", "-q", "-m", "merge #4", "side"],
        );
        let merge_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let merge_id = git2::Oid::from_str(&merge_sha).unwrap();
        let single_parent_id = git2::Oid::from_str(&single_parent_sha).unwrap();

        let err = confirm_commits(&repo, merge_id, single_parent_id).unwrap_err();
        assert!(
            matches!(err, MergeError::OperationalFailure { .. }),
            "{err:?}"
        );

        // Positive control: a genuine single-parent commit (compared with
        // itself) still works — the guard refuses parent count, not the
        // call shape.
        confirm_commits(&repo, single_parent_id, single_parent_id).unwrap();
    }

    /// M-B (`#3704` round 4): two UNRELATED empty commits — same
    /// zero-delta shape, nothing else in common — must never confirm.
    /// Without the empty-fingerprint guard in `confirm_pair`, two empty
    /// `Vec`s compare equal at every stage (vacuously), so this pair would
    /// wrongly `Confirmed` before the guard was added.
    #[test]
    fn r42_m_b_confirm_commits_of_two_empty_commits_is_unconfirmed() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "empty a #2"],
        );
        let empty_a_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "empty b #3"],
        );
        let empty_b_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let empty_a_id = git2::Oid::from_str(&empty_a_sha).unwrap();
        let empty_b_id = git2::Oid::from_str(&empty_b_sha).unwrap();

        assert_eq!(
            confirm_commits(&repo, empty_a_id, empty_b_id).unwrap(),
            PairOutcome::Unconfirmed,
            "two unrelated empty commits must never confirm — an empty fingerprint is keyed \
             on nothing"
        );
    }

    /// L-B (`#3704` round 4, Warden): a tree entry carrying a raw filemode
    /// `git2::DiffFile::mode()` does not recognise (`100600` here) must not
    /// panic `fingerprint`. ⛔ `git2::TreeBuilder::insert` REJECTS an
    /// unrecognised mode outright (`"invalid filemode for file"`, measured
    /// directly) — it is stricter than the tree PARSER `DiffFile::mode()`
    /// sits behind, so reaching the panic needs a tree object written
    /// beneath that validation, via the raw object database, exactly as a
    /// foreign tool or a hand-edited repository could produce one. Two
    /// commits sharing the SAME odd mode on the same path confirm
    /// (raw-mode equality, not `FileMode` equality, is what stage 1
    /// compares); a third with a DIFFERENT odd mode does not.
    #[test]
    fn r42_l_b_unrecognised_filemode_does_not_panic_and_still_compares() {
        const MODE_100600: i32 = 0o100_600;
        const MODE_100700: i32 = 0o100_700;

        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("f"), "hi\n").unwrap();
        git_fixture(fx.path(), &["add", "f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let sig = git2::Signature::now("t", "t@t.invalid").unwrap();
        let base_id = git2::Oid::from_str(&base_sha).unwrap();
        let base_commit = repo.find_commit(base_id).unwrap();

        // Writes a tree object's raw bytes directly to the object
        // database — the git tree format for one entry is
        // `<mode as octal ASCII> <name>\0<20 raw SHA-1 bytes>` — bypassing
        // `TreeBuilder`'s mode validation entirely, the same way a tool
        // that speaks the object format directly (not through libgit2's or
        // git's own porcelain) could produce a tree with a mode neither
        // ever meant to validate.
        let odb = repo.odb().unwrap();
        let write_raw_tree_with_mode = |mode: i32, content: &str| -> git2::Oid {
            let blob_id = repo.blob(content.as_bytes()).unwrap();
            let mut data = format!("{mode:o} f").into_bytes();
            data.push(0);
            data.extend_from_slice(blob_id.as_bytes());
            odb.write(git2::ObjectType::Tree, &data).unwrap()
        };
        let build_odd_mode_commit = |content: &str, mode: i32| -> git2::Oid {
            let tree_id = write_raw_tree_with_mode(mode, content);
            let tree = repo.find_tree(tree_id).unwrap();
            repo.commit(None, &sig, &sig, "odd mode #2", &tree, &[&base_commit])
                .unwrap()
        };

        let odd_a = build_odd_mode_commit("hi there\n", MODE_100600);
        let odd_b = build_odd_mode_commit("hi there\n", MODE_100600);
        let odd_different_mode = build_odd_mode_commit("hi there\n", MODE_100700);

        // No panic on any of these calls is itself part of what this test
        // proves — a panic would abort the test process, not merely fail
        // an assertion.
        assert_eq!(
            confirm_commits(&repo, odd_a, odd_b).unwrap(),
            PairOutcome::Confirmed,
            "identical content AND identical (if unrecognised) mode must still confirm"
        );
        assert_eq!(
            confirm_commits(&repo, odd_a, odd_different_mode).unwrap(),
            PairOutcome::Unconfirmed,
            "identical content but a DIFFERENT raw mode must refuse at stage 1"
        );
    }

    /// L-B fail-open: the first round-4 draft of `raw_mode_at`, caught and
    /// fixed before hand-back. That draft folded "this path is not valid
    /// UTF-8" into the SAME `0` return as "this side is absent", so two
    /// commits setting the SAME non-UTF-8-named path to genuinely
    /// DIFFERENT modes (`100644` vs `100755`) compared EQUAL at stage 1
    /// and could falsely `Confirmed`. `confirm_commits` has no patch-id
    /// filter of its own, so stage 1 is the only mode check standing
    /// between this and a destructive delete accepting a branch that
    /// never landed. The fixed `raw_mode_at` decides absence from the
    /// delta's own status, never from whether a lookup happened to fail,
    /// and resolves a present side's path as raw bytes
    /// ([`raw_path`]) rather than requiring UTF-8.
    #[test]
    fn r42_l_b_non_utf8_path_does_not_hide_a_real_mode_difference() {
        const MODE_100644: i32 = 0o100_644;
        const MODE_100755: i32 = 0o100_755;
        // A git path is an arbitrary byte string on a POSIX filesystem;
        // `\xFF` is not valid UTF-8 on its own, which is exactly the shape
        // the buggy draft mishandled. Hand-built via the raw ODB below,
        // never through `git add` — a non-UTF-8 name can't round-trip
        // through the working tree/porcelain portably anyway.
        let non_utf8_name: &[u8] = b"f\xff";

        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("placeholder"), "x\n").unwrap();
        git_fixture(fx.path(), &["add", "placeholder"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let sig = git2::Signature::now("t", "t@t.invalid").unwrap();
        let base_id = git2::Oid::from_str(&base_sha).unwrap();
        let base_commit = repo.find_commit(base_id).unwrap();

        // `base` has no entry under `non_utf8_name` at all, so each commit
        // below introduces it as an ADDED delta — `old_absent` is decided
        // correctly either way, and it is the NEW side's mode lookup (a
        // side git2 reports present) where the bug this test pins used to
        // hide a real difference.
        let odb = repo.odb().unwrap();
        let write_raw_tree = |mode: i32, content: &str| -> git2::Oid {
            let blob_id = repo.blob(content.as_bytes()).unwrap();
            let mut data = format!("{mode:o} ").into_bytes();
            data.extend_from_slice(non_utf8_name);
            data.push(0);
            data.extend_from_slice(blob_id.as_bytes());
            odb.write(git2::ObjectType::Tree, &data).unwrap()
        };
        let build_commit = |content: &str, mode: i32| -> git2::Oid {
            let tree_id = write_raw_tree(mode, content);
            let tree = repo.find_tree(tree_id).unwrap();
            repo.commit(None, &sig, &sig, "non-utf8 path #2", &tree, &[&base_commit])
                .unwrap()
        };

        let commit_a = build_commit("b\n", MODE_100644);
        let commit_b = build_commit("b\n", MODE_100755);

        assert_eq!(
            confirm_commits(&repo, commit_a, commit_b).unwrap(),
            PairOutcome::Unconfirmed,
            "same non-UTF-8 path, same content, but a REAL mode difference (100644 vs 100755) \
             must refuse at stage 1 — a silent `0` fallback for an undecodable path would hide \
             this and falsely confirm"
        );
    }

    /// L-B's fail-closed branch (a diff side git2 reports PRESENT that
    /// still fails to resolve against its tree) had no coverage — every
    /// other L-B test exercises either the absent-side `Ok(0)` path or a
    /// present side that DOES resolve. A raw tree entry literally named
    /// `a/b` (the byte `/` inside one entry's name, never git's own
    /// hierarchical decomposition into entries `a` then `b`) reaches it:
    /// `TreeBuilder::insert` refuses it outright (measured: `"invalid name
    /// for a tree entry - a/b"`), and ordinary `git` porcelain has no way
    /// to ask for it either — a POSIX path can't have `/` inside one
    /// component to begin with, so there is no filesystem state `git add`
    /// could ever be pointed at (measured: `git add a/b` against a
    /// same-named plain FILE `a` reports "pathspec did not match any
    /// files", the closest a working tree comes to representing the
    /// shape). It is written via the same raw-ODB technique as the
    /// unrecognised-filemode fixture above, and only reachable the same
    /// way — a tool speaking the object format directly, not libgit2's or
    /// git's own porcelain. `git2::Diff` still reports it as
    /// a normal `Added` delta with path bytes `a/b` (measured directly),
    /// but `Tree::get_path("a/b")` tries to descend into a subdirectory
    /// `a` that does not exist and fails — exactly the "present per the
    /// delta, absent per the tree" shape `raw_mode_at` must refuse rather
    /// than silently read as `0`.
    #[test]
    fn r42_l_b_a_present_side_that_still_fails_to_resolve_is_an_operational_failure() {
        let flat_name_containing_a_slash: &[u8] = b"a/b";

        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(fx.path().join("placeholder"), "x\n").unwrap();
        git_fixture(fx.path(), &["add", "placeholder"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);
        let base_sha = git_out(fx.path(), &["rev-parse", "HEAD"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let sig = git2::Signature::now("t", "t@t.invalid").unwrap();
        let base_id = git2::Oid::from_str(&base_sha).unwrap();
        let base_commit = repo.find_commit(base_id).unwrap();

        let odb = repo.odb().unwrap();
        let blob_id = repo.blob(b"hi\n").unwrap();
        let mut data = format!("{:o} ", 0o100_644).into_bytes();
        data.extend_from_slice(flat_name_containing_a_slash);
        data.push(0);
        data.extend_from_slice(blob_id.as_bytes());
        let tree_id = odb.write(git2::ObjectType::Tree, &data).unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let commit_id = repo
            .commit(
                None,
                &sig,
                &sig,
                "flat name containing a slash #2",
                &tree,
                &[&base_commit],
            )
            .unwrap();

        let err = confirm_commits(&repo, commit_id, commit_id).unwrap_err();
        let MergeError::OperationalFailure { context, .. } = err else {
            panic!("expected OperationalFailure, got {err:?}");
        };
        assert!(
            context.contains("resolving a diff side's filemode against its tree"),
            "must fail via raw_mode_at's own refusal, not some other operational error: {context}"
        );
    }

    /// L-B positive control: every other fixture that reaches
    /// `fingerprint`'s file callback in this module uses a TOP-LEVEL
    /// path — the L-B panic/fail-open tests above hand-build a flat tree
    /// on purpose, and every `classify()`-level R42/R43 fixture writes
    /// `a.txt`/`b.txt`/`img.bin`/etc. directly under the repo root. None
    /// of them exercises `Tree::get_path` actually descending through a
    /// real intermediate tree entry the way an everyday `dir/file` path
    /// would. A green run here IS the evidence: `raw_mode_at`'s failure
    /// mode is `Err`, so a regression that broke ordinary nested-path
    /// resolution would make `classify()`/`confirm_commits` refuse with
    /// `OperationalFailure` on almost every real branch — no seed is
    /// needed to show that, the assertion itself is the check.
    #[test]
    fn r42_l_b_a_nested_path_resolves_its_mode_normally() {
        let fx = TempDir::new().unwrap();
        git_fixture(fx.path(), &["init", "-q", "-b", "main"]);
        std::fs::create_dir(fx.path().join("dir")).unwrap();
        std::fs::write(fx.path().join("dir/f"), "a\n").unwrap();
        git_fixture(fx.path(), &["add", "dir/f"]);
        git_fixture(fx.path(), &["commit", "-q", "-m", "init #1"]);

        git_fixture(fx.path(), &["checkout", "-qb", "feat"]);
        std::fs::write(fx.path().join("dir/f"), "b\n").unwrap();
        git_fixture(fx.path(), &["commit", "-aq", "-m", "feat: change dir/f #2"]);
        let feat_sha = git_out(fx.path(), &["rev-parse", "feat"]);

        git_fixture(fx.path(), &["checkout", "-q", "main"]);
        git_fixture(
            fx.path(),
            &["commit", "-q", "--allow-empty", "-m", "chore: unrelated #9"],
        );
        git_fixture(fx.path(), &["cherry-pick", &feat_sha]);
        let main_sha = git_out(fx.path(), &["rev-parse", "main"]);

        let repo = git2::Repository::open(fx.path()).unwrap();
        let (main, branch) = identities(&repo, "feat");
        let classified = classified_of(&repo, &main, &branch);
        assert_eq!(labels(&classified), vec!["landed"]);

        let feat_id = git2::Oid::from_str(&feat_sha).unwrap();
        let main_id = git2::Oid::from_str(&main_sha).unwrap();
        assert_eq!(
            confirm_commits(&repo, feat_id, main_id).unwrap(),
            PairOutcome::Confirmed,
            "an ordinary nested path must resolve through Tree::get_path normally, never refuse"
        );
    }
}
