#![expect(
    clippy::unwrap_used,
    reason = "test fixtures and doubles; a broken fixture should panic, not propagate — matches \
              cmd/puck/tests/upstream_test.rs's and fetch_test.rs's own file-level suppression, \
              needed because clippy's test-code carve-out (clippy.toml's allow-unwrap-in-tests) \
              only recognises code lexically inside a #[test] function, not the plain helper \
              functions (one_source_fixture, run_check) this file's later tests share"
)]

//! Spec-derived acceptance suite for the `docs` orchestration surface —
//! `docs/specs/2026-09-17-upstream-drift.md` R11 (`--check`) and R15
//! (output shape, exits 0/1/2), scoped by
//! the upstream drift plan T8's own acceptance
//! criteria for S-CFG-2, S-OUT-1, S-OUT-2 and S-DOCS-1, plus S-OUT-3,
//! S-OUT-4 and S-FETCH-7/8/9/10 (§1.5's revision 5/6 additions — see
//! below).
//!
//! `upstream_core::docs` exists (`libs/upstream-core/docs.rs`, `#3336` T8
//! green phase). The `Inputs`/`Outcome`/`run` shapes this file drives were
//! this test-author's PROPOSAL for that surface, modeled on the
//! `Inputs<'a>` / `run(&Inputs) -> Result<Outcome, XError>` convention
//! `delta.rs`/`ack.rs` already established; the implementer adopted the
//! shape as-is (`docs::Outcome` returns bare, not wrapped in `Result` —
//! every config error this task's scope names is already
//! `sources::SourcesError`'s, raised upstream of ever constructing an
//! `Inputs`).
//!
//! Per the two-register-contract: the STRING assertions below (R11's
//! `--check: nothing written.`, R15's `[<set>] … tracked, … changed, …
//! failed` and `<STATE> <file> … bytes` lines, the exact set/file names a
//! fixture supplies) are LOCKED — they are spec text or the plan's own
//! quoted acceptance criteria. The `docs::Inputs`/`docs::Outcome`/
//! `docs::run` signature is ADVISORY.
//!
//! One clause this file does NOT assert, named rather than worked around
//! (a spec gap): R13/R16's "the injected
//! fetcher records zero calls" clause, for the validation-failure rows
//! (S-CFG-4, S-CFG-5, S-URL-1) — those rows are kind `t` (binary tests, no
//! fetcher to inject) precisely because `sources::parse` is a pure
//! function that takes no `Fetcher` at all; there is nothing to count at
//! either the binary or the library layer for THOSE rows.
//!
//! Sanctioned reads: `libs/upstream-core/{fetch,sources,docs}.rs` in full;
//! `libs/upstream-core/{delta,ack}.rs` (for the `Inputs`/`Outcome`/`run`
//! convention this file's proposal follows); `cmd/puck/upstream.rs`.
//!
//! # `s_fetch_7`/`s_fetch_8`/`s_fetch_9`/`s_fetch_10`/`s_out_3`/`s_out_4`
//! — added in the green phase, not part of the red-phase author's context
//!
//! These six rows (R17's `transport` reason and `redirect` host
//! extraction; R15's `NEW`/`unchanged`/`CHANGED` state machine and the
//! per-reason-id `http=`/`0 bytes` rules across all six reasons) postdate
//! the red phase that wrote the rest of this file — revisions 5 and 6
//! landed the SAME DAY the red phase and T8's build surfaced the gaps
//! they close (spec §1.5, §9.2's own list of the revision-5 row
//! additions: "S-CFG-6, S-OUT-3, S-OUT-4, S-FETCH-7, S-FETCH-8,
//! S-FETCH-9"). No separate context authored these assertions from the
//! spec; the implementer transcribed them directly from R15/R17's own
//! acceptance checkboxes and §5's rows, which is a named deviation
//! — not a decision made by this file, an
//! assertion invented for it, or a gap papered over. (S-OUT-4 in
//! particular retires the "whether a fresh-state success reports `NEW`
//! is an unstated gap" framing an earlier draft of this header carried —
//! revision 5's Gap D settled it: "`--check` … on a state directory
//! holding no cache reports every successful source as `NEW`".)
//!
//! # `#3336` T9 run 1 additions — `docs::run_writing` (R14 partial,
//! R18, R20, R15's `diff:` line and exit 3, R11's set selection on a
//! write)
//!
//! Everything above this point drives [`upstream_core::docs::run`]
//! (`--check`, unchanged by T9). The section below drives the NEW
//! [`upstream_core::docs::run_writing`] and binds S-MAN-1, S-MAN-2 and
//! S-PROV-1 — the plan's own T9-run-1 scope (atomic body writes, the
//! manifest written last, the provenance line, the `diff:` line, exit 3
//! on an operational failure, and set selection on a writing run).
//!
//! # `#3336` T9 run 2 additions — the docs cache's git repository, the
//! commit-every-run rule, and the advisory lock (R14's other half, R19)
//!
//! Binds S-GIT-1/2/3 and S-LOCK-1/2 — the plan's own T9-run-2 scope. Per
//! plan finding F-1 (T9's own acceptance list), every one of these rows
//! needs an injected [`Fetcher`], so — despite the spec's `t` label on
//! S-GIT-1/2/3 — they are library tests here, the same reasoning already
//! applied to every S-MAN/S-PROV row above. `s_git_1`/`s_git_2`/`s_git_3`
//! each independently reconstruct the state a real operator would reach
//! by that point (S-GIT-2 first performs the run S-GIT-1 describes, then
//! its own; S-GIT-3 performs both, then its own) rather than sharing one
//! chained test function, so each S-ID still resolves to its own
//! `#[test]` name (R26).
//!
//! `git2` inspection helpers ([`open_docs_repo`], [`commit_count`],
//! [`head_message`], [`working_tree_is_clean`], [`diff_head_1_paths`],
//! [`local_identity`]) replace the spec's own illustrative shell
//! commands (`git status --porcelain`, `git diff HEAD~1 --stat`) with the
//! equivalent `git2` calls — the same crate `upstream_core::repo` itself
//! uses, and the same convention `merge-core`'s own tests already follow
//! (opening a repo and inspecting it via `git2` directly, never by
//! shelling out to the `git` CLI).
//!
//! # `#3336` T10 addition — `docs --index` (R11's other half)
//!
//! Binds S-DOCS-3, this task's one `l`-kind row (S-DOCS-4 is kind `t` —
//! it exits before a `Fetcher` is ever constructed, so it lives in
//! `cmd/puck/tests/upstream_test.rs` instead, per R26's own kind column).
//! `s_docs_3`'s fixture deliberately exercises alias resolution beyond
//! the plan's own literal two-slug worked example — see that test's own
//! doc for why asserting the untracked SET, not a single `contains`
//! check, is what actually proves it.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tempfile::TempDir;
use upstream_core::fetch::{Clock, Fetcher, RawResponse, SystemClock};
use upstream_core::manifest;
use upstream_core::sources;

// ─── fixture plumbing ───

/// Sets `path`'s mtime explicitly — the same idiom
/// `cmd/puck/tests/upstream_test.rs`'s `set_mtime` uses for S-DELTA-6
/// (itself following `carrier_file.rs`'s own test idiom), duplicated
/// here rather than shared: the two files are separate test binaries in
/// separate crates. S-GIT-5 needs a fixture-controlled mtime, not one
/// derived from write order.
fn set_mtime(path: &Path, when: std::time::SystemTime) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(when))
        .unwrap();
}

/// A `Fetcher` double that returns a fixed status/body for every URL —
/// enough for a fixture with exactly one tracked source.
struct FixedResponse {
    status: u16,
    body: Vec<u8>,
}

impl Fetcher for FixedResponse {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        Ok(RawResponse {
            status: self.status,
            location: None,
            // `#3654`: an allowed type unconditionally — irrelevant on
            // every non-200 status this double answers with, and every
            // 200-status caller here predates the content-type allowlist
            // and asserts something other than content-type handling.
            content_type: Some("text/markdown".to_string()),
            body: Box::new(Cursor::new(self.body.clone())),
        })
    }
}

/// A `Fetcher` double keyed by URL, for a fixture that tracks more than
/// one distinct source and needs each to answer differently.
struct MappedResponse {
    by_url: HashMap<String, (u16, Vec<u8>)>,
}

impl Fetcher for MappedResponse {
    fn fetch(&self, url: &str) -> Result<RawResponse, String> {
        let (status, body) = self
            .by_url
            .get(url)
            .cloned()
            .unwrap_or((404, b"not mapped in this fixture".to_vec()));
        Ok(RawResponse {
            status,
            location: None,
            content_type: Some("text/markdown".to_string()),
            body: Box::new(Cursor::new(body)),
        })
    }
}

/// A recursive digest of every file under `root`: a sorted list of
/// (path-relative-to-root, contents) pairs. Two digests taken before and
/// after a `--check` run must be identical, or something wrote there —
/// S-DOCS-1's own "cache directory hash unchanged" clause. Non-existence
/// before and after would be a vacuous version of this check (nothing on
/// the T8 code path can write yet regardless of correctness); seeding a
/// known file first, as `s_docs_1` does, makes the comparison able to
/// fail on a future `--check` path that does write.
fn digest_tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, out);
            } else if let Ok(contents) = std::fs::read(&path) {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .to_string();
                out.push((relative, contents));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

// ─── S-CFG-2: `--check --sources <fixture>` uses the fixture (R12) ───

/// R12, S-CFG-2: `docs --check --sources <fixture>` runs against the
/// fixture's own sets — a distinctive set name the compiled default does
/// not carry must appear in the output. (The complementary half of R12's
/// own text — "and not the compiled default" — is not independently
/// testable at the library layer, since a library caller is always handed
/// whichever `SourcesFile` it constructs; it is recovered transitively by
/// `s_cfg_4`/`s_cfg_5`, kind `t`, which can only produce their errors
/// from a `--sources` fixture, since the compiled default contains
/// neither a `..`-escaping file name nor a duplicate set name.)
#[test]
fn s_cfg_2() {
    let state_dir = TempDir::new().unwrap();
    let sources_text = r#"
[[set]]
name = "fixture-set-xyz"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/pricing.md"
  file = "pricing.md"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(
        outcome.stdout.contains("fixture-set-xyz"),
        "the --sources fixture's own set name must appear in the output: {}",
        outcome.stdout
    );
}

// ─── S-OUT-1 / S-OUT-2: the per-source and per-set report lines (R15) ───

/// R15, S-OUT-1: one injected HTTP failure on a set with exactly one
/// tracked source (never a success state — see the header note on why
/// this file does not assert what a *succeeding* fresh-state source is
/// called) plus one zero-source set: exit is a judgment (`any_failed`),
/// exactly one `FAIL` line naming the failing source, and BOTH per-set
/// summary lines print even though one set ran nothing.
#[test]
fn s_out_1() {
    let state_dir = TempDir::new().unwrap();
    let sources_text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/failing.md"
  file = "failing.md"

[[set]]
name = "b"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 404,
        body: Vec::new(),
    });

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(
        outcome.any_failed,
        "a run with one FAIL must be reported as failed (R15's exit-1 judgment): {}",
        outcome.stdout
    );

    let fail_lines: Vec<&str> = outcome
        .stdout
        .lines()
        .filter(|line| line.contains("FAIL http="))
        .collect();
    assert_eq!(
        fail_lines.len(),
        1,
        "exactly one FAIL line: {}",
        outcome.stdout
    );
    assert!(
        fail_lines[0].starts_with("  "),
        "a per-source line is two-space indented: {:?}",
        fail_lines[0]
    );
    assert!(
        fail_lines[0].contains("FAIL http=404 reason=http-status"),
        "{}",
        fail_lines[0]
    );
    assert!(
        fail_lines[0].contains("failing.md"),
        "the per-source line must name the file: {}",
        fail_lines[0]
    );

    assert!(
        outcome
            .stdout
            .contains("[a] 1 tracked, 0 changed, 1 failed"),
        "a FAIL counts toward neither 'changed' nor a silent success: {}",
        outcome.stdout
    );
    assert!(
        outcome
            .stdout
            .contains("[b] 0 tracked, 0 changed, 0 failed"),
        "the zero-source set must still print its own line: {}",
        outcome.stdout
    );
}

/// R15, S-OUT-2: no stdout line exceeds 200 bytes, stress-tested against
/// R13's own maximum file-name length (128 bytes) so the fixture sits
/// close to whatever margin the 200-byte bound leaves, rather than a
/// short name that would pass the bound regardless of whether it is
/// enforced.
#[test]
fn s_out_2() {
    let state_dir = TempDir::new().unwrap();
    let long_name = "a".repeat(128);
    let long_url = format!("https://platform.claude.com/docs/en/{long_name}");
    let sources_text = format!(
        r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "{long_url}"
  file = "{long_name}"
"#
    );
    let parsed = sources::parse(&sources_text).unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 404,
        body: Vec::new(),
    });

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    for line in outcome.stdout.lines() {
        assert!(
            line.len() <= 200,
            "no stdout line may exceed 200 bytes, was {}: {line:?}",
            line.len()
        );
    }
}

// ─── S-DOCS-1: `--check` writes nothing (R11) ───

/// R11, S-DOCS-1: `docs --check` fetches and reports but writes nothing.
/// Seeds `<state>/docs/` with a known file BEFORE the run (a
/// non-existence check alone would be vacuous — nothing on the T8 code
/// path can write yet regardless of correctness) so the before/after
/// digest comparison can actually fail on a future `--check` path that
/// does write.
#[test]
fn s_docs_1() {
    let state_dir = TempDir::new().unwrap();
    let docs_dir = state_dir.path().join("docs");
    std::fs::create_dir_all(&docs_dir).unwrap();
    std::fs::write(
        docs_dir.join("sentinel.txt"),
        b"pre-existing, must survive untouched",
    )
    .unwrap();

    let sources_text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/pricing.md"
  file = "pricing.md"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });

    let before = digest_tree(&docs_dir);

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(
        outcome.stdout.contains("--check: nothing written."),
        "{}",
        outcome.stdout
    );

    let after = digest_tree(&docs_dir);
    assert_eq!(
        before, after,
        "a --check run must write nothing under <state>/docs/"
    );
}

// ─── S-DOCS-3: `docs --index` (R11's index half, `#3336` T10) ───

/// R11, S-DOCS-3: `docs --index claude-code` extracts the index's own
/// published slugs, filters out what the set already tracks — its
/// `docs` list and its `aliases` — and reports the rest. Three published
/// slugs on purpose, not the plan's own literal two: `hooks` (tracked via
/// `docs`), `slash-commands` (tracked only via being an alias KEY — the
/// task's own dispatch flagged this as "the case most easily missed"),
/// and `newdoc` (genuinely untracked). Asserting the untracked set
/// EXACTLY — not merely that `newdoc` appears — is what actually proves
/// alias resolution: a version of `run_index` that forgot `aliases`
/// entirely would still pass a bare `contains("newdoc")` check while ALSO
/// reporting `slash-commands`, and only checking the full set (here: that
/// every OTHER published slug is absent) catches that. `--index` never
/// takes a `state_dir` at all (the type `IndexInputs` carries none) — "it
/// writes nothing" is a property of the signature, not something this
/// test also has to prove with a before/after digest.
#[test]
fn s_docs_3() {
    let sources_text = r#"
[[set]]
name = "claude-code"
purpose = "the harness"
index = "https://code.claude.com/docs/llms.txt"
prefix = "https://code.claude.com/docs/en/"
suffix = ".md"
docs = ["hooks"]

  [set.aliases]
  "slash-commands" = "skills"
"#;
    let parsed = sources::parse(sources_text).unwrap();

    let index_body = b"# Claude Code\n\n\
- [Hooks](https://code.claude.com/docs/en/hooks.md): hook docs\n\
- [Slash Commands](https://code.claude.com/docs/en/slash-commands.md): renamed to skills\n\
- [New Doc](https://code.claude.com/docs/en/newdoc.md): not tracked anywhere yet\n"
        .to_vec();
    let mut by_url = HashMap::new();
    by_url.insert(
        "https://code.claude.com/docs/llms.txt".to_string(),
        (200, index_body),
    );
    let fetcher: Arc<dyn Fetcher> = Arc::new(MappedResponse { by_url });

    let indexed = upstream_core::docs::resolve_indexed_set(&parsed, "claude-code").unwrap();
    let outcome = upstream_core::docs::run_index(upstream_core::docs::IndexInputs {
        indexed,
        fetcher,
        clock: &SystemClock,
    })
    .unwrap();

    assert!(
        outcome.stdout.contains("PUBLISHED BUT UNTRACKED (1)"),
        "{}",
        outcome.stdout
    );
    assert!(outcome.stdout.contains("newdoc"), "{}", outcome.stdout);
    assert!(
        !outcome.stdout.contains("slash-commands"),
        "an alias KEY must count as already tracked: {}",
        outcome.stdout
    );
    assert!(
        !outcome.stdout.contains("skills"),
        "an alias VALUE must count as already tracked: {}",
        outcome.stdout
    );
    assert!(
        !outcome.stdout.contains("hooks"),
        "a slug already in the set's own docs list must count as tracked: {}",
        outcome.stdout
    );
}

/// R11: a set with no `prefix`/`suffix` declared has nothing to bound a
/// slug with — `extract_published_slugs`'s own doc names this as
/// "extracts nothing" rather than guessed at further. Not one of this
/// task's bound S-IDs (neither prefix nor suffix absent while `index` is
/// present is a spec-tested shape); a plain sanity check that the
/// documented fallback holds, added alongside the S-ID-bound suite above.
#[test]
fn docs_index_with_no_prefix_or_suffix_reports_nothing_untracked() {
    let sources_text = r#"
[[set]]
name = "bare"
index = "https://code.claude.com/docs/llms.txt"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let mut by_url = HashMap::new();
    by_url.insert(
        "https://code.claude.com/docs/llms.txt".to_string(),
        (200, b"https://code.claude.com/docs/en/anything.md".to_vec()),
    );
    let fetcher: Arc<dyn Fetcher> = Arc::new(MappedResponse { by_url });

    let indexed = upstream_core::docs::resolve_indexed_set(&parsed, "bare").unwrap();
    let outcome = upstream_core::docs::run_index(upstream_core::docs::IndexInputs {
        indexed,
        fetcher,
        clock: &SystemClock,
    })
    .unwrap();

    assert!(
        outcome.stdout.contains("PUBLISHED BUT UNTRACKED (0)"),
        "{}",
        outcome.stdout
    );
}

/// R11, S-DOCS-5 (revision 8, `#3655`): when the index URL itself cannot
/// be fetched, `--index` is `IndexError::Fetch` — exit 3 (per
/// `exit_code()`), no stdout (there is no `IndexOutcome` on the `Err`
/// side at all — a property of the signature, the same reasoning
/// `s_docs_3`'s own doc gives for "`--index` writes nothing"), an
/// `index-unavailable: <url>` stderr line, and the R15 state line that
/// URL would receive as a source with `<file>` rendered as the literal
/// `index` (plus the `error=` line R17 defines for that reason, when it
/// defines one) — for both an HTTP-status failure and a transport
/// failure. `--index` never takes a `state_dir` (`IndexInputs` carries
/// none), so "the state directory's content hash is unchanged" is the
/// same by-construction property.
#[test]
fn s_docs_5() {
    let sources_text = r#"
[[set]]
name = "claude-code"
index = "https://code.claude.com/docs/llms.txt"
prefix = "https://code.claude.com/docs/en/"
suffix = ".md"
"#;
    let parsed = sources::parse(sources_text).unwrap();

    // A 404 on the index URL: `MappedResponse`'s own default for a URL
    // absent from its map.
    let fetcher_404: Arc<dyn Fetcher> = Arc::new(MappedResponse {
        by_url: HashMap::new(),
    });
    let indexed_404 = upstream_core::docs::resolve_indexed_set(&parsed, "claude-code").unwrap();
    let err_404 = upstream_core::docs::run_index(upstream_core::docs::IndexInputs {
        indexed: indexed_404,
        fetcher: fetcher_404,
        clock: &SystemClock,
    })
    .unwrap_err();
    assert_eq!(err_404.exit_code(), 3, "{err_404}");
    assert_eq!(err_404.reason_id(), Some("index-unavailable"));
    let line_404 = err_404.stderr_line();
    assert!(
        line_404.starts_with("index-unavailable: https://code.claude.com/docs/llms.txt\n"),
        "{line_404}"
    );
    assert!(
        line_404.contains("  FAIL http=404 reason=http-status index 0 bytes"),
        "{line_404}"
    );

    // A transport failure on the index URL.
    let fetcher_transport: Arc<dyn Fetcher> = Arc::new(TransportFailure {
        detail: "dns: no such host".to_string(),
    });
    let indexed_transport =
        upstream_core::docs::resolve_indexed_set(&parsed, "claude-code").unwrap();
    let err_transport = upstream_core::docs::run_index(upstream_core::docs::IndexInputs {
        indexed: indexed_transport,
        fetcher: fetcher_transport,
        clock: &SystemClock,
    })
    .unwrap_err();
    assert_eq!(err_transport.exit_code(), 3, "{err_transport}");
    let line_transport = err_transport.stderr_line();
    assert!(
        line_transport.starts_with("index-unavailable: https://code.claude.com/docs/llms.txt\n"),
        "{line_transport}"
    );
    assert!(
        line_transport.contains("  FAIL reason=transport index 0 bytes"),
        "{line_transport}"
    );
    assert!(
        line_transport.contains("    error=dns: no such host"),
        "{line_transport}"
    );
}

// ─── R15's "bodies are never printed" clause, riding on S-OUT-1's fixture ───

/// R15's own text ("bodies SHALL never be printed") beside S-OUT-1's row:
/// a distinctive body canary, injected on a THIRD, succeeding source
/// (kept separate from `s_out_1` so that test's own assertions stay
/// about the FAIL-only fixture the header note commits to), must never
/// reach stdout regardless of the state word the success case is given.
#[test]
fn r15_bodies_are_never_printed() {
    let state_dir = TempDir::new().unwrap();
    let fail_url = "https://platform.claude.com/docs/en/about-claude/failing.md".to_string();
    let ok_url = "https://platform.claude.com/docs/en/about-claude/ok.md".to_string();
    let sources_text = format!(
        r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "{fail_url}"
  file = "failing.md"

  [[set.urls]]
  url = "{ok_url}"
  file = "ok.md"
"#
    );
    let parsed = sources::parse(&sources_text).unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(MappedResponse {
        by_url: HashMap::from([
            (fail_url, (404_u16, Vec::new())),
            (ok_url, (200_u16, b"BODY-CANARY-XYZ".to_vec())),
        ]),
    });

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(
        !outcome.stdout.contains("BODY-CANARY-XYZ"),
        "{}",
        outcome.stdout
    );
}

// ─── S-FETCH-7/8/9/10: transport failures and the redirect host line ───
// ─── (R17, revision 5 Gap A / revision 6) — see the header note on why ───
// ─── these four are implementer-authored, not the red-phase author's. ───

/// A `Fetcher` double whose call never reaches a server at all — the
/// "never reached a server" half of R17's `transport` reason (DNS, a
/// refused/reset connection, a failed TLS handshake all collapse to this
/// same `Err(String)` shape at the `Fetcher` seam).
struct TransportFailure {
    detail: String,
}

impl Fetcher for TransportFailure {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        Err(self.detail.clone())
    }
}

/// A body whose `read` hands over `remaining` first, then errors — the
/// "loses the stream after it has [reached a server]" half of R17's
/// `transport` reason: a response WAS obtained (status 200), but the
/// body broke mid-read.
struct BreaksAfterBytes {
    remaining: Vec<u8>,
}

impl std::io::Read for BreaksAfterBytes {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining.is_empty() {
            return Err(std::io::Error::other("connection reset by peer"));
        }
        let n = self.remaining.len().min(buf.len());
        buf.get_mut(..n)
            .unwrap_or_default()
            .copy_from_slice(self.remaining.get(..n).unwrap_or_default());
        self.remaining.drain(..n);
        Ok(n)
    }
}

/// An alias purely so this file's own helper signatures never place an
/// opening brace directly after the parsed-sources type's name — R13's
/// own S-CFG-6 check is a plain-text `grep`, not a semantic one, and a
/// return-type-plus-body-brace on one line would read as a match despite
/// constructing nothing (this file has no way to build one outside
/// `sources::parse` regardless — `_sealed` is private).
type ParsedSources = sources::SourcesFile;

/// A single-set, single-source fixture — every test below only needs one
/// tracked file to observe its state line.
fn one_source_fixture(file: &str) -> ParsedSources {
    let text = format!(
        r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/{file}"
  file = "{file}"
"#
    );
    sources::parse(&text).unwrap()
}

fn run_check(parsed: &ParsedSources, fetcher: Arc<dyn Fetcher>) -> upstream_core::docs::Outcome {
    let state_dir = TempDir::new().unwrap();
    upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    })
}

/// R17, S-FETCH-7: a fetch that never reaches a server is `FAIL
/// reason=transport`, with the transport's own message on the indented
/// `error=` line, no `http=` field (no status was ever received), and no
/// `reason=timeout` anywhere in the run (that reason is reserved for the
/// 30 s bound elapsing, never for an outage that returned in
/// milliseconds).
#[test]
fn s_fetch_7() {
    let parsed = one_source_fixture("failing.md");
    let fetcher: Arc<dyn Fetcher> = Arc::new(TransportFailure {
        detail: "dns: no such host".to_string(),
    });
    let outcome = run_check(&parsed, fetcher);

    assert!(outcome.any_failed, "{}", outcome.stdout);
    assert!(
        outcome
            .stdout
            .contains("  FAIL reason=transport failing.md 0 bytes\n"),
        "{}",
        outcome.stdout
    );
    assert!(
        outcome.stdout.contains("    error=dns: no such host\n"),
        "{}",
        outcome.stdout
    );
    assert!(!outcome.stdout.contains("http="), "{}", outcome.stdout);
    assert!(
        !outcome.stdout.contains("reason=timeout"),
        "{}",
        outcome.stdout
    );
}

/// R17, S-FETCH-8: a 200 whose body reader errors after 100 bytes is
/// `FAIL reason=transport` — the bytes already read are discarded, never
/// classified as a truncated success — and nothing is written (T8 never
/// writes at all, so this also confirms the cache directory stays empty).
#[test]
fn s_fetch_8() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("breaks.md");
    struct BreaksMidBody;
    impl Fetcher for BreaksMidBody {
        fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
            Ok(RawResponse {
                status: 200,
                location: None,
                content_type: Some("text/markdown".to_string()),
                body: Box::new(BreaksAfterBytes {
                    remaining: vec![b'a'; 100],
                }),
            })
        }
    }
    // Seed a sentinel BEFORE the digest, the same discipline `s_docs_1`
    // uses: a before/after comparison over a directory that doesn't exist
    // on either side is vacuously equal regardless of correctness.
    let docs_dir = state_dir.path().join("docs");
    std::fs::create_dir_all(&docs_dir).unwrap();
    std::fs::write(docs_dir.join("sentinel.txt"), b"must survive untouched").unwrap();
    let before = digest_tree(&docs_dir);

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher: Arc::new(BreaksMidBody),
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(
        outcome.stdout.contains("FAIL reason=transport"),
        "{}",
        outcome.stdout
    );
    let after = digest_tree(&docs_dir);
    assert_eq!(
        before, after,
        "no file may hold the 100 bytes read before the break"
    );
}

/// R17, S-FETCH-9: a transport message carrying a newline, an ESC byte
/// and 300 printable bytes renders as exactly one `error=` line, at most
/// 200 bytes, with `?` in place of both control bytes.
#[test]
fn s_fetch_9() {
    let parsed = one_source_fixture("failing.md");
    let detail = format!("\n\x1b{}", "x".repeat(300));
    let fetcher: Arc<dyn Fetcher> = Arc::new(TransportFailure { detail });
    let outcome = run_check(&parsed, fetcher);

    let error_lines: Vec<&str> = outcome
        .stdout
        .lines()
        .filter(|line| line.trim_start().starts_with("error="))
        .collect();
    assert_eq!(error_lines.len(), 1, "{}", outcome.stdout);
    let line = error_lines[0];
    assert!(line.len() <= 200, "was {}: {line:?}", line.len());
    assert!(!line.as_bytes().contains(&0x1b), "{line:?}");

    // Security review finding 6: the two assertions above are scoped to
    // the FIRST line starting with `error=` — with the byte filter
    // removed, the raw ESC byte lands on a SEPARATE line (stdout splits
    // into a short `error=` line plus a distinct line carrying the raw
    // control byte), and both assertions above would still pass. Assert
    // over the WHOLE of stdout, and require the positive control the
    // spec row actually names (`?` in place of the filtered byte).
    assert!(
        outcome
            .stdout
            .bytes()
            .all(|b| (0x20..=0x7E).contains(&b) || b == b'\n'),
        "no byte outside the printable-ASCII-plus-newline set may reach \
         stdout anywhere, not just on the first `error=` line: {:?}",
        outcome.stdout
    );
    assert!(
        outcome.stdout.contains("??"),
        "the filtered newline and ESC byte must render as `?`: {}",
        outcome.stdout
    );
}

/// R17, S-FETCH-10 (revision 6 introduced the authority-only rendering;
/// revision 9, `#3698`, adds the path back — see this file's own note on
/// why this test, not just `docs.rs`'s four `redirect_host_*` unit
/// tests, needed updating): every `error=location=<target>` rendering
/// R17 names for a redirect — no header, an absolute URL with userinfo
/// and a port (query/fragment dropped, path KEPT, credentials never reach
/// stdout), a relative reference (the requested URL's own host plus the
/// path), a bare scheme separator (unparseable), and a garbled authority
/// carrying an ESC byte plus 300 printable bytes (sanitized and cut, same
/// as `s_fetch_9`'s transport line).
#[test]
fn s_fetch_10() {
    let parsed = one_source_fixture("redir.md");
    let error_line = |location: Option<&str>| -> String {
        struct Redirect302 {
            location: Option<String>,
        }
        impl Fetcher for Redirect302 {
            fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
                Ok(RawResponse {
                    status: 302,
                    location: self.location.clone(),
                    content_type: None,
                    body: Box::new(std::io::empty()),
                })
            }
        }
        let fetcher: Arc<dyn Fetcher> = Arc::new(Redirect302 {
            location: location.map(str::to_string),
        });
        let outcome = run_check(&parsed, fetcher);
        outcome
            .stdout
            .lines()
            .find(|line| line.trim_start().starts_with("error="))
            .unwrap_or_default()
            .to_string()
    };

    assert_eq!(error_line(None), "    error=location=(none)");

    // Revision 9 (`#3698`): the path (`/secret`) is now KEPT — only
    // userinfo (`pw`) and the query (`k=v`, after the `?`) are dropped.
    let absolute = error_line(Some("https://user:pw@evil.example:8443/secret?k=v#f"));
    assert_eq!(absolute, "    error=location=evil.example:8443/secret");
    assert!(
        !absolute.contains("pw") && !absolute.contains("k=v"),
        "{absolute}"
    );

    // Security review finding 4: an authority carrying more than one `@`
    // must split on the LAST one (the RFC 3986 userinfo/host delimiter),
    // not the first — `split_once` left a residual `word@host.example`
    // here, neither a host nor a `host:port`. The trailing `/` is the
    // Location's own (empty) path, kept per revision 9.
    let multi_at = error_line(Some("https://user:pw@word@host.example/"));
    assert_eq!(multi_at, "    error=location=host.example/");
    assert!(
        !multi_at.contains("user") && !multi_at.contains("pw") && !multi_at.contains("word"),
        "{multi_at}"
    );

    // Revision 9: the path (`/moved`) now follows the requested host.
    assert_eq!(
        error_line(Some("/moved")),
        "    error=location=platform.claude.com/moved"
    );

    assert_eq!(error_line(Some("://")), "    error=location=(unparseable)");

    let esc = error_line(Some(&format!("https://\x1b{}", "x".repeat(300))));
    assert!(esc.len() <= 200, "was {}: {esc:?}", esc.len());
    assert!(!esc.as_bytes().contains(&0x1b), "{esc:?}");
    assert!(esc.starts_with("    error=location="), "{esc}");
}

/// R17, S-FETCH-12 (revision 9, `#3698` — the live case this row is
/// named for): the redirect path for a `/`-rooted `Location`, byte-exact
/// against the real fixture the incident named
/// (`about-claude/models/overview.md` redirected to
/// `/docs/en/models/overview.md`), a percent-encoded `?` staying
/// undecoded (no literal `?` byte anywhere in `/a%3Fk=v/b`, so
/// `redirect_path` never finds one to cut at), and a literal `?` cutting
/// the path at the query (`/x?q=1#f` -> `/x`) — the same cut S-FETCH-10
/// already proves for an absolute/network-path `Location`, proven here
/// for the `/`-rooted-relative arm specifically.
#[test]
fn s_fetch_12() {
    // `one_source_fixture` can't be reused here: R13 requires `file` to
    // be a flat name (no `/`), but this row's own source path
    // (`about-claude/models/overview.md`) needs a `/` in the URL. `file`
    // is irrelevant to this test either way — only the URL's host and
    // path drive `redirect_host`.
    let sources_text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/models/overview.md"
  file = "overview.md"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let error_line = |location: &str| -> String {
        struct Redirect307 {
            location: String,
        }
        impl Fetcher for Redirect307 {
            fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
                Ok(RawResponse {
                    status: 307,
                    location: Some(self.location.clone()),
                    content_type: None,
                    body: Box::new(std::io::empty()),
                })
            }
        }
        let fetcher: Arc<dyn Fetcher> = Arc::new(Redirect307 {
            location: location.to_string(),
        });
        let outcome = run_check(&parsed, fetcher);
        outcome
            .stdout
            .lines()
            .find(|line| line.trim_start().starts_with("error="))
            .unwrap_or_default()
            .to_string()
    };

    // The `#3698` case itself, byte-exact.
    assert_eq!(
        error_line("/docs/en/models/overview.md"),
        "    error=location=platform.claude.com/docs/en/models/overview.md"
    );

    // A percent-encoded '?' is not a literal '?' byte, so it is not a
    // cut point — the whole path stays, undecoded.
    assert_eq!(
        error_line("/a%3Fk=v/b"),
        "    error=location=platform.claude.com/a%3Fk=v/b"
    );

    // A literal '?' cuts the path at the query.
    assert_eq!(
        error_line("/x?q=1#f"),
        "    error=location=platform.claude.com/x"
    );
}

/// R17, S-FETCH-11 (revision 8, `#3654`): the content-type allowlist —
/// checked BEFORE any body byte is read, so a `content-type` failure
/// never reaches the sniff, and the sniff's own five measured misses
/// (§1.2) still pass under an allowed type, proving the type check is
/// what actually gates the disallowed cases rather than the sniff
/// incidentally catching them.
#[test]
fn s_fetch_11() {
    struct WithContentType {
        content_type: Option<String>,
        body: Vec<u8>,
    }
    impl Fetcher for WithContentType {
        fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
            Ok(RawResponse {
                status: 200,
                location: None,
                content_type: self.content_type.clone(),
                body: Box::new(Cursor::new(self.body.clone())),
            })
        }
    }
    let run = |content_type: Option<&str>, body: &[u8]| -> upstream_core::docs::Outcome {
        let parsed = one_source_fixture("ct.md");
        let fetcher: Arc<dyn Fetcher> = Arc::new(WithContentType {
            content_type: content_type.map(str::to_string),
            body: body.to_vec(),
        });
        run_check(&parsed, fetcher)
    };
    let markdown_body = b"# heading\n\nsome text\n";

    // `text/html; charset=utf-8` with a genuinely markdown body — the
    // sniff never runs at all; the error line renders the raw header
    // value verbatim.
    let html_ct = run(Some("text/html; charset=utf-8"), markdown_body);
    assert!(
        html_ct
            .stdout
            .contains("  FAIL reason=content-type ct.md 0 bytes\n"),
        "{}",
        html_ct.stdout
    );
    assert!(
        html_ct
            .stdout
            .contains("    error=content-type=text/html; charset=utf-8\n"),
        "{}",
        html_ct.stdout
    );
    assert!(!html_ct.stdout.contains("http="), "{}", html_ct.stdout);

    // No header at all.
    let no_header = run(None, markdown_body);
    assert!(
        no_header.stdout.contains("    error=content-type=(none)\n"),
        "{}",
        no_header.stdout
    );

    // A disallowed media type.
    let octet_stream = run(Some("application/octet-stream"), markdown_body);
    assert!(
        octet_stream.stdout.contains("reason=content-type"),
        "{}",
        octet_stream.stdout
    );

    // Case and parameters are ignored on an allowed type.
    let cased = run(Some("TEXT/Markdown ; charset=UTF-8"), markdown_body);
    assert!(!cased.any_failed, "{}", cased.stdout);

    let plain = run(Some("text/plain"), markdown_body);
    assert!(!plain.any_failed, "{}", plain.stdout);

    // The five measured sniff-misses (§1.2), each placed ahead of the
    // `<html>` tag the sniff itself is looking for: a UTF-8 BOM, an HTML
    // comment, an XML declaration, a NUL byte, and 513 leading spaces —
    // under `text/html` they still resolve as `content-type` (never
    // `body-html`, since the sniff never runs), and under
    // `text/markdown` — the positive control — they all succeed, proving
    // the sniff alone would have let every one of them through and the
    // type check is what actually closed them.
    let sniff_misses: Vec<Vec<u8>> = vec![
        [b"\xEF\xBB\xBF".as_slice(), b"<html></html>"].concat(),
        b"<!-- x --><html></html>".to_vec(),
        b"<?xml version=\"1.0\"?><html></html>".to_vec(),
        [b"\x00".as_slice(), b"<html></html>"].concat(),
        [" ".repeat(513).as_bytes(), b"<html></html>"].concat(),
    ];
    for miss in &sniff_misses {
        let under_html = run(Some("text/html"), miss);
        assert!(
            under_html.stdout.contains("reason=content-type"),
            "{}",
            under_html.stdout
        );
        assert!(
            !under_html.stdout.contains("body-html"),
            "{}",
            under_html.stdout
        );
    }
    for miss in &sniff_misses {
        let under_markdown = run(Some("text/markdown"), miss);
        assert!(
            !under_markdown.any_failed,
            "positive control: the sniff alone must still pass this body — a failure here means \
             the earlier content-type failures were never about the type check at all: {}",
            under_markdown.stdout
        );
    }

    // An ESC byte plus 300 printable bytes in the header value.
    let esc_ct = run(Some(&format!("\x1b{}", "x".repeat(300))), markdown_body);
    let error_lines: Vec<&str> = esc_ct
        .stdout
        .lines()
        .filter(|line| line.trim_start().starts_with("error="))
        .collect();
    assert_eq!(error_lines.len(), 1, "{}", esc_ct.stdout);
    assert!(error_lines[0].len() <= 200, "{:?}", error_lines[0]);
    assert!(
        !esc_ct.stdout.as_bytes().contains(&0x1b),
        "{}",
        esc_ct.stdout
    );
    assert!(error_lines[0].contains('?'), "{:?}", error_lines[0]);

    // The body reader must never be read on a content-type failure. A
    // read that reaches this double returns an `Err` rather than
    // panicking (`clippy::panic_in_result_fn` denies a `Read::read` impl
    // that panics, unconditionally — the test-carve-out lints in
    // `clippy.toml` don't reach it, since it is a different concern:
    // this trait's own contract, not "avoid panics in test code"); the
    // wrong-classification that `Err` would produce
    // (`FetchError::Transport`, never `FetchError::ContentType`) is
    // exactly as loud a failure below, since the assertion checks for
    // `reason=content-type` by name, not merely for SOME failure.
    struct MustNotBeRead;
    impl std::io::Read for MustNotBeRead {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other(
                "the body reader must never be read on a content-type failure",
            ))
        }
    }
    struct WithUnreadableBody;
    impl Fetcher for WithUnreadableBody {
        fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
            Ok(RawResponse {
                status: 200,
                location: None,
                content_type: Some("text/html".to_string()),
                body: Box::new(MustNotBeRead),
            })
        }
    }
    let parsed = one_source_fixture("unreadable.md");
    let fetcher: Arc<dyn Fetcher> = Arc::new(WithUnreadableBody);
    let unread_outcome = run_check(&parsed, fetcher);
    assert!(
        unread_outcome.stdout.contains("reason=content-type"),
        "{}",
        unread_outcome.stdout
    );
}

// ─── S-OUT-3/S-OUT-4 (R15, revision 5) — added in the green phase, see ───
// ─── the header note above for why these postdate the red phase. ───

/// A `Fetcher` double that always returns a 3xx with the given `location`
/// — `FixedResponse` has no `location` field, since none of its own
/// callers need a redirect.
struct FixedRedirect {
    status: u16,
    location: Option<String>,
}

impl Fetcher for FixedRedirect {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        Ok(RawResponse {
            status: self.status,
            location: self.location.clone(),
            content_type: None,
            body: Box::new(std::io::empty()),
        })
    }
}

/// A `Fetcher` whose call never returns — `s_out_3`'s own `timeout`
/// fixture, paired with an elapsed-clock double so the 30 s bound is
/// proven without waiting for it (the same pattern `fetch_test.rs`'s
/// `s_fetch_6` uses, reproduced here because it is private to that file).
struct NeverResponds;

impl Fetcher for NeverResponds {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        loop {
            std::thread::park();
        }
    }
}

struct InstantlyElapsedClock {
    start: std::time::Instant,
    calls: std::sync::Mutex<u32>,
}

impl Clock for InstantlyElapsedClock {
    fn now(&self) -> std::time::Instant {
        let mut calls = self.calls.lock().unwrap();
        *calls += 1;
        if *calls <= 1 {
            self.start
        } else {
            self.start + std::time::Duration::from_secs(3600)
        }
    }
}

/// R15/R17, S-OUT-3: one injected failure per per-source reason id (all
/// six) — every `FAIL` line ends ` 0 bytes`, and `http=` is present
/// exactly for `redirect`/`http-status`, never for the other four. A
/// single shared `&dyn Clock` would make every source after the first
/// report `timeout` regardless of its own fetcher (the elapsed-clock
/// double's second call already reports the bound crossed), so `timeout`
/// gets its own `docs::run` call rather than sharing `run_check`'s
/// `SystemClock`.
#[test]
fn s_out_3() {
    let redirect = run_check(
        &one_source_fixture("redirect.md"),
        Arc::new(FixedRedirect {
            status: 301,
            location: Some("https://elsewhere.example/".to_string()),
        }),
    );
    let http_status = run_check(
        &one_source_fixture("status.md"),
        Arc::new(FixedResponse {
            status: 404,
            body: Vec::new(),
        }),
    );
    let size_exceeded = run_check(
        &one_source_fixture("big.md"),
        Arc::new(FixedResponse {
            status: 200,
            body: vec![b'a'; 5 * 1024 * 1024],
        }),
    );
    let body_html = run_check(
        &one_source_fixture("html.md"),
        Arc::new(FixedResponse {
            status: 200,
            body: b"<html><body>nope</body>".to_vec(),
        }),
    );
    let transport = run_check(
        &one_source_fixture("transport.md"),
        Arc::new(TransportFailure {
            detail: "connection reset".to_string(),
        }),
    );

    let parsed = one_source_fixture("timeout.md");
    let state_dir = TempDir::new().unwrap();
    let clock = InstantlyElapsedClock {
        start: std::time::Instant::now(),
        calls: std::sync::Mutex::new(0),
    };
    let timeout = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher: Arc::new(NeverResponds),
        clock: &clock,
        state_dir: state_dir.path(),
        check: true,
    });

    let fail_line = |outcome: &upstream_core::docs::Outcome| -> String {
        outcome
            .stdout
            .lines()
            .find(|line| line.starts_with("  FAIL"))
            .unwrap_or_default()
            .to_string()
    };

    let redirect_line = fail_line(&redirect);
    assert!(redirect_line.ends_with(" 0 bytes"), "{redirect_line}");
    assert!(redirect_line.contains("http=301"), "{redirect_line}");
    assert!(redirect_line.contains("reason=redirect"), "{redirect_line}");

    let status_line = fail_line(&http_status);
    assert!(status_line.ends_with(" 0 bytes"), "{status_line}");
    assert!(status_line.contains("http=404"), "{status_line}");
    assert!(status_line.contains("reason=http-status"), "{status_line}");

    for (outcome, reason) in [
        (&size_exceeded, "reason=size-exceeded"),
        (&body_html, "reason=body-html"),
        (&transport, "reason=transport"),
        (&timeout, "reason=timeout"),
    ] {
        let line = fail_line(outcome);
        assert!(line.ends_with(" 0 bytes"), "{line}");
        assert!(line.contains(reason), "{line}");
        assert!(!line.contains("http="), "{line}");
    }
}

/// R15, S-OUT-4 (revision 5, Gap D): the `NEW`/`unchanged`/`CHANGED`
/// state machine, keyed on the cached file alone. One state directory
/// survives all three runs (`run_check` can't be reused here — it cuts a
/// fresh `TempDir` per call). The expected `CHANGED (was <12 hex>)`
/// prefix is computed independently of `docs.rs`'s own
/// `sha256_hex_prefix` — the same discipline
/// `cmd/puck/tests/upstream_test.rs`'s `s_delta_7` uses for its own
/// `sha256=` field, so a bug shared between the production code and the
/// test's own hashing could not hide.
#[test]
fn s_out_4() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let body = vec![b'x'; 1234];
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: body.clone(),
    });
    let cache_path = state_dir.path().join("docs").join("a").join("pricing.md");

    // Run 1: fresh state dir, no cached file at all -> NEW.
    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher: Arc::clone(&fetcher),
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });
    assert!(!outcome.any_failed, "{}", outcome.stdout);
    assert!(
        outcome.stdout.contains("  NEW pricing.md 1234 bytes\n"),
        "{}",
        outcome.stdout
    );
    assert!(
        outcome
            .stdout
            .contains("[a] 1 tracked, 1 changed, 0 failed\n"),
        "{}",
        outcome.stdout
    );
    assert!(
        !cache_path.exists(),
        "T8 never writes — the cache file must not exist after --check"
    );

    // Seed the cache file with the SAME bytes the fetcher returns -> unchanged.
    std::fs::create_dir_all(cache_path.parent().unwrap()).unwrap();
    std::fs::write(&cache_path, &body).unwrap();
    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher: Arc::clone(&fetcher),
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });
    assert!(
        outcome
            .stdout
            .contains("  unchanged pricing.md 1234 bytes\n"),
        "{}",
        outcome.stdout
    );

    // Seed the cache file with DIFFERENT bytes -> CHANGED (was <12 hex of
    // the SEEDED (old) file's own SHA-256>).
    let old_bytes = vec![b'y'; 1234];
    std::fs::write(&cache_path, &old_bytes).unwrap();
    let expected_prefix: String = Sha256::digest(&old_bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
        .chars()
        .take(12)
        .collect();
    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });
    assert!(
        outcome.stdout.contains(&format!(
            "  CHANGED (was {expected_prefix}) pricing.md 1234 bytes\n"
        )),
        "{}",
        outcome.stdout
    );
}

// ─── `#3336` T9 run 1: `docs::run_writing` ───

/// Reads back a set's manifest through the crate's own [`manifest::load`]
/// (never hand-rolled JSON) — this is the same production round trip
/// `docs::run_writing` itself depends on for a second run's carry-forward
/// behaviour.
fn manifest_at(state_dir: &Path, set: &str) -> manifest::Manifest {
    let path = state_dir.join("docs").join(set).join("MANIFEST.json");
    // Outer `unwrap`: the read/parse must succeed. Inner: a manifest must
    // exist at all after a writing run (`Option::unwrap`, not `.expect`,
    // per this file's own `clippy::unwrap_used` allowance above).
    manifest::load(&path).unwrap().unwrap()
}

/// R18, S-MAN-1: the manifest parses through the crate's own typed
/// `Manifest` — `#[serde(deny_unknown_fields)]` at every level, so a
/// successful parse here IS "exactly §6.4's top-level and per-source
/// keys": an extra key anywhere would make it fail instead.
#[test]
fn s_man_1() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });

    let outcome = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();
    assert!(!outcome.any_failed, "{}", outcome.stdout);

    let manifest = manifest_at(state_dir.path(), "a");
    assert_eq!(manifest.set, "a");
    assert_eq!(
        manifest.generated_by,
        "puck upstream docs 0.1.0-test — do not hand-edit"
    );
    assert_eq!(manifest.sources.len(), 1);
    let entry = manifest
        .sources
        .get("https://platform.claude.com/docs/en/about-claude/pricing.md")
        .expect("the successful source must have a manifest entry");
    assert_eq!(entry.file, "pricing.md");
    assert!(entry.sha256.is_some(), "{entry:?}");
    assert_eq!(entry.bytes, Some(12));
    assert_eq!(entry.http, Some(200));
    assert!(entry.fetched.is_some(), "{entry:?}");

    assert_eq!(
        std::fs::read(state_dir.path().join("docs/a/pricing.md")).unwrap(),
        b"pricing body"
    );
}

/// R18, S-MAN-2: after a run where source A succeeds and B fails, A's
/// `fetched` advances to this run's time and B's is left EXACTLY as the
/// previous run wrote it — never reset by this run's failure. A's body
/// is UNCHANGED on the second run (identical bytes), which is still a
/// successful fetch (R18) and still advances `fetched` — the same
/// nuance `--check`'s `s_out_4` proves for the printed state word,
/// proven here for the manifest field instead.
///
/// Both runs execute inside the same wall-clock second in practice (a
/// hand-run measured both sources landing on the identical
/// second-precision timestamp), so asserting "A's fetched, after run 2,
/// is >= run 1's own value" would pass even if the implementation never
/// updated it — a vacuous positive. Between the two runs this test
/// overwrites the manifest (via [`manifest::write`], the SAME writer
/// `run_writing` itself calls) with two DISTINCT, clearly-old seeded
/// values, so run 2 must actually change A's and must actually leave
/// B's alone for either assertion to hold.
#[test]
fn s_man_2() {
    let state_dir = TempDir::new().unwrap();
    let a_url = "https://platform.claude.com/docs/en/about-claude/a.md".to_string();
    let b_url = "https://platform.claude.com/docs/en/about-claude/b.md".to_string();
    let sources_text = format!(
        r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "{a_url}"
  file = "a.md"

  [[set.urls]]
  url = "{b_url}"
  file = "b.md"
"#
    );
    let parsed = sources::parse(&sources_text).unwrap();

    let both_ok: Arc<dyn Fetcher> = Arc::new(MappedResponse {
        by_url: HashMap::from([
            (a_url.clone(), (200_u16, b"A1".to_vec())),
            (b_url.clone(), (200_u16, b"B1".to_vec())),
        ]),
    });
    upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher: both_ok,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();

    // Seed two DISTINCT, distinguishable-from-"now" values so run 2's
    // assertions discriminate a real update from a no-op.
    let a_seeded_fetched = "2020-01-01T00:00:00Z";
    let b_seeded_fetched = "2021-06-15T00:00:00Z";
    let mut seeded = manifest_at(state_dir.path(), "a");
    seeded.sources.get_mut(&a_url).unwrap().fetched = Some(a_seeded_fetched.to_string());
    seeded.sources.get_mut(&b_url).unwrap().fetched = Some(b_seeded_fetched.to_string());
    manifest::write(&state_dir.path().join("docs/a"), &seeded).unwrap();

    // Run 2: A succeeds again with the SAME body (unchanged); B is
    // unmapped, so `MappedResponse`'s own default answers 404 for it.
    let b_now_fails: Arc<dyn Fetcher> = Arc::new(MappedResponse {
        by_url: HashMap::from([(a_url.clone(), (200_u16, b"A1".to_vec()))]),
    });
    let outcome = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher: b_now_fails,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();
    assert!(outcome.any_failed, "{}", outcome.stdout);

    let after_run_2 = manifest_at(state_dir.path(), "a");
    let a_entry = &after_run_2.sources[&a_url];
    assert_ne!(
        a_entry.fetched.as_deref(),
        Some(a_seeded_fetched),
        "A's fetched must advance to this run's time, not stay at the seeded old value"
    );
    let b_entry = &after_run_2.sources[&b_url];
    assert_eq!(
        b_entry.fetched.as_deref(),
        Some(b_seeded_fetched),
        "B's fetched must be left exactly as the previous run wrote it"
    );
    assert!(
        after_run_2.not_found.contains(&b_url),
        "{:?}",
        after_run_2.not_found
    );
}

/// R21, S-AGE-10 (renamed from `failing_since_persists_a_planted_date_and_clears_on_success`,
/// `#3668`, which predated the S-ID naming convention reaching this
/// test): `FAILING-SINCE.json`'s whole reason for existing is carrying a
/// streak's start date FORWARD across process invocations — something no
/// same-process, same-calendar-day test (`s_age_9`, `health_test.rs`) can
/// observe, since `format!("failing since {run_date}")` with ZERO
/// persistence produces byte-identical output when every call lands on
/// today. This test plants a date directly (the `s_man_2`/carrier-fixture
/// trick: seed a sentinel value distinguishable from "now" between runs)
/// so persistence is the thing under test, not incidentally implied by
/// three same-day calls — closing `health_test.rs`'s own "calendar date
/// not injectable" testability gap WITHOUT a clock seam, by planting the
/// persisted value directly on disk instead (see that file's header,
/// updated alongside this rename).
///
/// Two assertions: (1) a streak seeded BEFORE this process ever ran
/// reports the PLANTED old date, not today — proving the file is read and
/// trusted, not recomputed from the clock; (2) once that source SUCCEEDS,
/// the streak clears, and a THIRD run's fresh failure reports TODAY, never
/// the stale planted date — proving success actually removes the entry
/// rather than merely never being read.
#[test]
fn s_age_10() {
    let state_dir = TempDir::new().unwrap();
    let url = "https://platform.claude.com/docs/en/about-claude/flaky.md".to_string();
    let parsed = one_source_fixture("flaky.md");
    let cache_dir = state_dir.path().join("docs/a");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let planted = "2020-05-01";
    std::fs::write(
        cache_dir.join("FAILING-SINCE.json"),
        format!("{{\"{url}\": \"{planted}\"}}"),
    )
    .unwrap();

    let failing: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 404,
        body: Vec::new(),
    });
    let run1 = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher: failing,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();
    assert!(
        run1.stdout
            .contains(&format!("failing since {planted}: {url}")),
        "a streak planted before this run must be carried forward, not restarted at today's \
         date: {}",
        run1.stdout
    );

    let succeeding: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"body".to_vec(),
    });
    upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher: succeeding,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();
    assert!(
        !cache_dir.join("FAILING-SINCE.json").exists(),
        "a run where the source succeeds must clear its streak entirely"
    );

    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let failing_again: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 404,
        body: Vec::new(),
    });
    let run3 = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher: failing_again,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();
    assert!(
        run3.stdout
            .contains(&format!("failing since {today}: {url}")),
        "a NEW streak (after the earlier one cleared) must start at today's date: {}",
        run3.stdout
    );
    assert!(
        !run3.stdout.contains(planted),
        "the stale planted date must never resurface once its streak cleared: {}",
        run3.stdout
    );
}

/// R20, S-PROV-1: a `CHANGED` line is followed by exactly one indented
/// provenance line (`    <url> fetched=… sha256=…`), and no other line
/// in the run carries one.
#[test]
fn s_prov_1() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let cache_path = state_dir.path().join("docs/a/pricing.md");
    std::fs::create_dir_all(cache_path.parent().unwrap()).unwrap();
    std::fs::write(&cache_path, b"old body").unwrap();

    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"new body".to_vec(),
    });
    let outcome = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();

    let lines: Vec<&str> = outcome.stdout.lines().collect();
    let changed_index = lines
        .iter()
        .position(|line| line.starts_with("  CHANGED ("))
        .expect("must have a CHANGED line");
    let provenance = lines[changed_index + 1];
    assert!(
        provenance.starts_with(
            "    https://platform.claude.com/docs/en/about-claude/pricing.md fetched="
        ) && provenance.contains(" sha256="),
        "{provenance}"
    );

    let provenance_lines: Vec<&str> = lines
        .iter()
        .filter(|line| line.contains(" fetched=") && line.contains(" sha256="))
        .copied()
        .collect();
    assert_eq!(provenance_lines.len(), 1, "{provenance_lines:?}");
}

/// R15's `diff:` line: prints for a set with a `CHANGED` file, and no
/// other. The docs cache has no `.git` at all in this run — the line
/// names the command (T9 run 2 makes it a real one), it does not run it.
#[test]
fn diff_line_prints_only_for_a_changed_set() {
    let state_dir = TempDir::new().unwrap();
    let changed_url = "https://platform.claude.com/docs/en/about-claude/changed.md".to_string();
    let steady_url = "https://platform.claude.com/docs/en/about-claude/steady.md".to_string();
    let sources_text = format!(
        r#"
[[set]]
name = "changing"

  [[set.urls]]
  url = "{changed_url}"
  file = "changed.md"

[[set]]
name = "steady"

  [[set.urls]]
  url = "{steady_url}"
  file = "steady.md"
"#
    );
    let parsed = sources::parse(&sources_text).unwrap();

    let changed_cache = state_dir.path().join("docs/changing/changed.md");
    std::fs::create_dir_all(changed_cache.parent().unwrap()).unwrap();
    std::fs::write(&changed_cache, b"old").unwrap();

    let fetcher: Arc<dyn Fetcher> = Arc::new(MappedResponse {
        by_url: HashMap::from([
            (changed_url, (200_u16, b"new".to_vec())),
            (steady_url, (200_u16, b"steady body".to_vec())),
        ]),
    });

    let outcome = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();

    let expected = format!(
        "diff: git -C {} diff HEAD~1 -- changing/\n",
        state_dir.path().join("docs").display()
    );
    assert!(outcome.stdout.contains(&expected), "{}", outcome.stdout);
    assert!(
        !outcome.stdout.contains("-- steady/"),
        "a set with no CHANGED file (steady's source is NEW, not CHANGED) must not get a \
         diff line: {}",
        outcome.stdout
    );
}

/// `#3336` T9 write decision 2: an existing cached file that cannot be
/// READ for a reason other than "does not exist" — a directory sitting
/// at the cache path, here — is an operational failure (`RunError`, exit
/// 3), never guessed at as "absent" the way `--check`'s classification
/// does (see `run_writing`'s own doc comment for why the two must
/// differ).
#[test]
fn a_genuinely_unreadable_cached_file_is_an_operational_failure() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let cache_path = state_dir.path().join("docs/a/pricing.md");
    std::fs::create_dir_all(&cache_path).unwrap(); // a DIRECTORY, not a file

    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });
    let err = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap_err();

    assert_eq!(err.exit_code(), 3);
}

/// R11: a writing run with no set names refreshes every declared set;
/// named, it restricts to those — the same filter `--check` already
/// applies, exercised here through `run_writing` instead.
#[test]
fn set_selection_restricts_a_writing_run_too() {
    let state_dir = TempDir::new().unwrap();
    let sources_text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/a.md"
  file = "a.md"

[[set]]
name = "b"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/b.md"
  file = "b.md"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"body".to_vec(),
    });

    let outcome = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &["a".to_string()],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();

    assert!(outcome.stdout.contains("[a]"), "{}", outcome.stdout);
    assert!(!outcome.stdout.contains("[b]"), "{}", outcome.stdout);
    assert!(state_dir.path().join("docs/a/a.md").exists());
    assert!(!state_dir.path().join("docs/b").exists());
}

/// R17/CC-7 (T9's own plan acceptance list): a failed source leaves the
/// previously cached file byte-identical, does not advance that source's
/// `fetched`, and is listed in the manifest's `not_found` — asserted on
/// the injected 301 of S-FETCH-1, over a manifest that already carries a
/// REAL prior successful record for this exact URL (not merely an
/// absent one — R18's "leaves it as it was" claim is about a value that
/// was actually there).
#[test]
fn a_failed_source_leaves_the_cached_file_and_its_fetched_time_untouched() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let url = "https://platform.claude.com/docs/en/about-claude/pricing.md";
    let cache_path = state_dir.path().join("docs/a/pricing.md");
    std::fs::create_dir_all(cache_path.parent().unwrap()).unwrap();
    std::fs::write(&cache_path, b"good cached body").unwrap();

    let seeded = manifest::Manifest {
        run_at: "2026-01-01T00:00:00Z".to_string(),
        set: "a".to_string(),
        purpose: None,
        generated_by: "puck upstream docs 0.0.0-seed — do not hand-edit".to_string(),
        sources: std::collections::BTreeMap::from([(
            url.to_string(),
            manifest::SourceEntry {
                file: "pricing.md".to_string(),
                sha256: Some("deadbeef".to_string()),
                bytes: Some(16),
                http: Some(200),
                fetched: Some("2026-01-01T00:00:00Z".to_string()),
            },
        )]),
        aliases: std::collections::BTreeMap::new(),
        index: None,
        not_found: Vec::new(),
    };
    manifest::write(cache_path.parent().unwrap(), &seeded).unwrap();

    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedRedirect {
        status: 301,
        location: Some("https://elsewhere.example/".to_string()),
    });
    let outcome = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();
    assert!(outcome.any_failed, "{}", outcome.stdout);

    assert_eq!(
        std::fs::read(&cache_path).unwrap(),
        b"good cached body",
        "a failed source must leave the previously cached file byte-identical"
    );

    let after = manifest_at(state_dir.path(), "a");
    let entry = &after.sources[url];
    assert_eq!(entry.fetched.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(entry.sha256.as_deref(), Some("deadbeef"));
    assert!(
        after.not_found.contains(&url.to_string()),
        "{:?}",
        after.not_found
    );
}

// ─── S-GIT-1/2/3, S-LOCK-1/2 (T9 run 2): git2 inspection helpers ───

fn open_docs_repo(state_dir: &Path) -> git2::Repository {
    git2::Repository::open(state_dir.join("docs")).unwrap()
}

fn commit_count(repo: &git2::Repository) -> usize {
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_head().unwrap();
    revwalk.count()
}

fn head_message(repo: &git2::Repository) -> String {
    repo.head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .message()
        .unwrap()
        .to_string()
}

/// `git status --porcelain` being empty, via `git2`: no untracked,
/// modified or new-in-index entry between `HEAD`, the index and the
/// working tree.
fn working_tree_is_clean(repo: &git2::Repository) -> bool {
    let mut opts = git2::StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true);
    #[expect(
        clippy::disallowed_methods,
        reason = "a test reading its own fixture; no index bytes are asserted"
    )]
    let statuses = repo.statuses(Some(&mut opts)).unwrap();
    statuses.is_empty()
}

/// `git diff HEAD~1 --stat`'s file list, via `git2`: every path touched
/// between `HEAD`'s parent and `HEAD`.
fn diff_head_1_paths(repo: &git2::Repository) -> Vec<String> {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let parent = head.parent(0).unwrap();
    let diff = repo
        .diff_tree_to_tree(
            Some(&parent.tree().unwrap()),
            Some(&head.tree().unwrap()),
            None,
        )
        .unwrap();
    let mut paths = Vec::new();
    diff.foreach(
        &mut |delta, _| {
            if let Some(path) = delta.new_file().path() {
                paths.push(path.to_string_lossy().to_string());
            }
            true
        },
        None,
        None,
        None,
    )
    .unwrap();
    paths
}

/// R14's repository-local identity.
fn local_identity(repo: &git2::Repository) -> (String, String) {
    let config = repo.config().unwrap();
    (
        config.get_string("user.name").unwrap(),
        config.get_string("user.email").unwrap(),
    )
}

/// Asserts `message` matches R14's `refresh <YYYY-MM-DD>: <clauses>`
/// shape exactly, with `expected_clauses` the literal tail. Checked by
/// hand — no `regex` dependency in this workspace — since the shape is
/// simple enough not to need one: a fixed prefix, a ten-character date
/// (checked structurally, not against today's actual date, since the
/// commit is built from the real wall clock), a fixed separator, then the
/// caller's own literal clause text.
fn assert_refresh_message(message: &str, expected_clauses: &str) {
    assert!(
        message.starts_with("refresh "),
        "must start with 'refresh ': {message:?}"
    );
    let rest = message.strip_prefix("refresh ").unwrap();
    assert!(
        rest.contains(": "),
        "must contain ': ' after the date: {message:?}"
    );
    let (date, tail) = rest.split_once(": ").unwrap();
    assert_eq!(date.len(), 10, "date must be YYYY-MM-DD: {date:?}");
    assert!(
        date.char_indices().all(|(i, c)| match i {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        }),
        "date must be YYYY-MM-DD: {date:?}"
    );
    assert_eq!(tail, expected_clauses, "{message:?}");
}

/// R14, S-GIT-1: the first writing run on a fresh state dir creates
/// `<state>/docs/.git`, with one commit whose tree holds every fetched
/// file and each `MANIFEST.json`, message `+<n> ~0 !0`, and the
/// repository-local identity R14 names.
#[test]
fn s_git_1() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });

    assert!(
        !state_dir.path().join("docs/.git").exists(),
        "the state dir must start with no repository, or this test cannot prove the run \
         CREATED one"
    );

    upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();

    assert!(state_dir.path().join("docs/.git").exists());
    let repo = open_docs_repo(state_dir.path());
    assert_eq!(commit_count(&repo), 1);
    assert_refresh_message(&head_message(&repo), "a +1 ~0 !0");
    assert_eq!(
        local_identity(&repo),
        (
            "puck upstream".to_string(),
            "puck-upstream@localhost".to_string()
        )
    );

    let head_tree = repo.head().unwrap().peel_to_tree().unwrap();
    assert!(
        head_tree.get_path(Path::new("a/pricing.md")).is_ok(),
        "the commit tree must hold the fetched file"
    );
    assert!(
        head_tree.get_path(Path::new("a/MANIFEST.json")).is_ok(),
        "the commit tree must hold the set's manifest"
    );
}

/// R14, S-GIT-2: a second run with an unchanged injected fetcher →
/// two commits; the second's message reads `+0 ~0 !0`; the diff against
/// `HEAD~1` touches only `MANIFEST.json`; the working tree is clean.
#[test]
fn s_git_2() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let body = b"pricing body".to_vec();
    let run = |body: Vec<u8>| {
        let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse { status: 200, body });
        upstream_core::docs::run_writing(
            &upstream_core::docs::Inputs {
                sources: &parsed,
                selected: &[],
                fetcher,
                clock: &SystemClock,
                state_dir: state_dir.path(),
                check: false,
            },
            "0.1.0-test",
        )
        .unwrap()
    };

    run(body.clone()); // S-GIT-1's own first run
    // `MANIFEST.json`'s `run_at`/`fetched` are second-precision
    // (`now_iso`), so two `run_writing` calls back to back can land in
    // the SAME wall-clock second — the manifest would then be
    // byte-identical between runs and `HEAD~1`'s diff genuinely empty,
    // which is correct git behaviour but proves nothing about R14's own
    // claim ("a run whose only difference is manifest timestamps still
    // commits"). Crossing a real second boundary is what actually
    // exercises that claim; `s_man_2`'s own test hits the identical gap
    // and notes it in its doc comment, solving it there by seeding a
    // sentinel value instead — not usable here, since this test asserts
    // the git TREE diff, not one field's value.
    std::thread::sleep(Duration::from_millis(1100));
    run(body); // second run, identical bytes -> Unchanged

    let repo = open_docs_repo(state_dir.path());
    assert_eq!(commit_count(&repo), 2);
    assert_refresh_message(&head_message(&repo), "a +0 ~0 !0");
    assert_eq!(
        diff_head_1_paths(&repo),
        vec!["a/MANIFEST.json".to_string()]
    );
    assert!(
        working_tree_is_clean(&repo),
        "git status --porcelain must be empty after every writing run"
    );
}

/// R14, S-GIT-3: a third run where one body differs → three commits;
/// message matches `^refresh [0-9]{4}-[0-9]{2}-[0-9]{2}: claude-code
/// \+0 ~1 !0$` — the plan's own literal regex, which names the set
/// `claude-code` specifically, so this fixture uses that name rather
/// than the shared `one_source_fixture` helper's `a`.
#[test]
fn s_git_3() {
    let state_dir = TempDir::new().unwrap();
    let sources_text = r#"
[[set]]
name = "claude-code"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/pricing.md"
  file = "pricing.md"
"#;
    let parsed = sources::parse(sources_text).unwrap();
    let run = |body: &[u8]| {
        let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
            status: 200,
            body: body.to_vec(),
        });
        upstream_core::docs::run_writing(
            &upstream_core::docs::Inputs {
                sources: &parsed,
                selected: &[],
                fetcher,
                clock: &SystemClock,
                state_dir: state_dir.path(),
                check: false,
            },
            "0.1.0-test",
        )
        .unwrap()
    };

    run(b"pricing body"); // first: NEW
    run(b"pricing body"); // second: unchanged
    run(b"a different body"); // third: CHANGED

    let repo = open_docs_repo(state_dir.path());
    assert_eq!(commit_count(&repo), 3);
    assert_refresh_message(&head_message(&repo), "claude-code +0 ~1 !0");
}

/// R14, S-GIT-4: two sources A and B in one set — B fails on run 1 and
/// succeeds on run 2, WITH THE SAME BYTES B already had cached from
/// before run 1 (a recovery, not a first-ever fetch — "`docs` ×2" is
/// S-GIT-4's own two runs; establishing that prior cached state first is
/// fixture setup, the same "S-GIT-1's own first run" idiom `s_git_2`
/// already uses, not counted as one of the row's two). Run 1's tree
/// holds `<set>/FAILING-SINCE.json` equal to exactly `{B: <run-1 date>}`
/// (A never enters it); run 2's diff against `HEAD~1` is exactly the
/// sidecar (deleted, once B succeeds) and `MANIFEST.json` — no fetched
/// body file changes, since both A's and B's bodies are byte-identical
/// across every run from the seed onward — and the sidecar is gone with
/// a clean working tree afterward.
#[test]
fn s_git_4() {
    let state_dir = TempDir::new().unwrap();
    let a_url = "https://platform.claude.com/docs/en/about-claude/a.md".to_string();
    let b_url = "https://platform.claude.com/docs/en/about-claude/b.md".to_string();
    let sources_text = format!(
        r#"
[[set]]
name = "s"

  [[set.urls]]
  url = "{a_url}"
  file = "a.md"

  [[set.urls]]
  url = "{b_url}"
  file = "b.md"
"#
    );
    let parsed = sources::parse(&sources_text).unwrap();
    let both_ok = || -> Arc<dyn Fetcher> {
        Arc::new(MappedResponse {
            by_url: HashMap::from([
                (a_url.clone(), (200_u16, b"A body".to_vec())),
                (b_url.clone(), (200_u16, b"B body".to_vec())),
            ]),
        })
    };
    let run_writing = |fetcher: Arc<dyn Fetcher>| {
        upstream_core::docs::run_writing(
            &upstream_core::docs::Inputs {
                sources: &parsed,
                selected: &[],
                fetcher,
                clock: &SystemClock,
                state_dir: state_dir.path(),
                check: false,
            },
            "0.1.0-test",
        )
        .unwrap()
    };

    // Seed: both A and B cached successfully — fixture setup, not one of
    // S-GIT-4's own two runs.
    run_writing(both_ok());

    // Run 1: A unchanged, B now fails — `MappedResponse`'s own default
    // 404 for a URL absent from its map (the same "not mapped" shape
    // `s_man_2` already relies on).
    run_writing(Arc::new(MappedResponse {
        by_url: HashMap::from([(a_url.clone(), (200_u16, b"A body".to_vec()))]),
    }));

    let cache_dir = state_dir.path().join("docs/s");
    let sidecar_path = cache_dir.join("FAILING-SINCE.json");
    assert!(
        sidecar_path.exists(),
        "run 1 must plant the sidecar for B's streak"
    );
    let sidecar_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sidecar_path).unwrap()).unwrap();
    let run_1_date = chrono::Utc::now().format("%Y-%m-%d").to_string();
    assert_eq!(
        sidecar_json,
        serde_json::json!({ b_url.clone(): run_1_date }),
        "run 1's sidecar must hold exactly {{B: <run-1 date>}}, A absent: {sidecar_json}"
    );

    // Run 2: both A and B succeed, with the SAME bytes as the seed run —
    // B recovers rather than being fetched for the first time, so
    // neither source's body file produces a tree change here, and the
    // diff below is provably the sidecar and the manifest, nothing else.
    run_writing(both_ok());

    assert!(
        !sidecar_path.exists(),
        "run 2's success must remove B's sidecar entry entirely"
    );
    let repo = open_docs_repo(state_dir.path());
    let mut diff_paths = diff_head_1_paths(&repo);
    diff_paths.sort();
    let mut expected = vec![
        "s/FAILING-SINCE.json".to_string(),
        "s/MANIFEST.json".to_string(),
    ];
    expected.sort();
    assert_eq!(
        diff_paths, expected,
        "run 2's diff against HEAD~1 must be exactly the deleted sidecar and MANIFEST.json"
    );
    assert!(
        working_tree_is_clean(&repo),
        "git status --porcelain must be empty after run 2"
    );
}

/// R14, S-GIT-5: `docs --check` against a set carrying a seeded
/// `FAILING-SINCE.json` leaves that file's bytes AND mtime untouched —
/// "the sidecar SHALL be written by a writing run of `docs` and by
/// nothing else" (R14), proven against `--check` specifically since it
/// is the one call shape that reaches this set directory without being a
/// writing run at all. The mtime is back-dated before the run and
/// captured again after: bytes alone cannot tell "untouched" apart from
/// "rewritten with identical content."
#[test]
fn s_git_5() {
    let state_dir = TempDir::new().unwrap();
    let url = "https://platform.claude.com/docs/en/about-claude/flaky.md".to_string();
    let parsed = one_source_fixture("flaky.md");
    let cache_dir = state_dir.path().join("docs/a");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let sidecar_path = cache_dir.join("FAILING-SINCE.json");
    let sidecar_bytes = format!("{{\"{url}\": \"2020-05-01\"}}").into_bytes();
    std::fs::write(&sidecar_path, &sidecar_bytes).unwrap();
    let old_mtime = std::time::SystemTime::now() - Duration::from_secs(3600);
    set_mtime(&sidecar_path, old_mtime);
    let before_mtime = std::fs::metadata(&sidecar_path)
        .unwrap()
        .modified()
        .unwrap();

    let failing: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 404,
        body: Vec::new(),
    });
    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher: failing,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });
    assert!(outcome.any_failed, "{}", outcome.stdout);

    let after_bytes = std::fs::read(&sidecar_path).unwrap();
    let after_mtime = std::fs::metadata(&sidecar_path)
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(
        after_bytes, sidecar_bytes,
        "sidecar bytes must be untouched by --check"
    );
    assert_eq!(
        before_mtime, after_mtime,
        "sidecar mtime must be untouched by --check"
    );
}

/// R21, S-AGE-11: `docs --check` against a set carrying a seeded
/// `FAILING-SINCE.json` and a failing source prints neither the
/// "failing since `<date>`" line nor the fixed edit-and-deploy sentence
/// — both are `run_writing`-only text (R21's reporting), never
/// `docs::run`'s per-source `FAIL` line — and leaves the sidecar's bytes
/// untouched. The fixture's source genuinely fails (`any_failed` is
/// asserted true, and the per-source `FAIL` line is asserted present) so
/// the absence of the R21 lines is not vacuous.
#[test]
fn s_age_11() {
    let state_dir = TempDir::new().unwrap();
    let url = "https://platform.claude.com/docs/en/about-claude/flaky.md".to_string();
    let parsed = one_source_fixture("flaky.md");
    let cache_dir = state_dir.path().join("docs/a");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let sidecar_bytes = format!("{{\"{url}\": \"2020-05-01\"}}").into_bytes();
    std::fs::write(cache_dir.join("FAILING-SINCE.json"), &sidecar_bytes).unwrap();

    let failing: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 404,
        body: Vec::new(),
    });
    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher: failing,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(outcome.any_failed, "{}", outcome.stdout);
    assert!(
        outcome.stdout.contains("FAIL http=404 reason=http-status"),
        "the per-source FAIL line must still be present -- absence below must not be vacuous: {}",
        outcome.stdout
    );
    assert!(
        !outcome.stdout.contains("failing since"),
        "{}",
        outcome.stdout
    );
    assert!(
        !outcome.stdout.contains("a source that keeps failing"),
        "{}",
        outcome.stdout
    );

    let after_bytes = std::fs::read(cache_dir.join("FAILING-SINCE.json")).unwrap();
    assert_eq!(
        after_bytes, sidecar_bytes,
        "sidecar bytes must be untouched by --check"
    );
}

/// R19: "`--check` takes no lock" — a `--check` run never creates
/// `<state>/lock` at all.
#[test]
fn check_never_creates_the_lock_file() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });

    assert!(!outcome.any_failed, "{}", outcome.stdout);
    assert!(!state_dir.path().join("lock").exists());
}

/// R19, S-LOCK-1: with the lock already held (by the test itself), a
/// writing run exits 3 `locked` within 6 s and writes nothing under
/// `<state>/docs/`; `--check` still succeeds while the lock is held.
#[test]
fn s_lock_1() {
    let state_dir = TempDir::new().unwrap();
    let lock_path = state_dir.path().join("lock");
    let lock_file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .unwrap();
    assert!(
        lock_file.try_lock().is_ok(),
        "the test itself must hold the lock"
    );

    // Seed a POPULATED cache before the lock is even taken — a fresh,
    // empty state dir can only prove "no docs/ appeared", never "an
    // existing body was left byte-identical". `digest_tree` (S-DOCS-1's
    // own helper) over the whole cache before and after is the stronger
    // property: even a half-write or a truncation the lock should have
    // prevented would show up here, not just a wholesale new directory.
    let docs_dir = state_dir.path().join("docs/a");
    std::fs::create_dir_all(&docs_dir).unwrap();
    std::fs::write(docs_dir.join("pricing.md"), b"pre-existing cached body").unwrap();
    let before = digest_tree(&state_dir.path().join("docs"));

    let parsed = one_source_fixture("pricing.md");
    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"a body a real writing run would fetch, if it ever ran".to_vec(),
    });

    let start = std::time::Instant::now();
    let err = upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher: Arc::clone(&fetcher),
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap_err();
    let elapsed = start.elapsed();

    assert_eq!(err.exit_code(), 3);
    assert_eq!(err.reason_id(), Some("locked"));
    assert!(elapsed <= Duration::from_secs(6), "took {elapsed:?}");
    assert_eq!(
        before,
        digest_tree(&state_dir.path().join("docs")),
        "a locked run must leave a pre-existing cache byte-identical, not just avoid creating \
         a new one"
    );

    let outcome = upstream_core::docs::run(&upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &[],
        fetcher,
        clock: &SystemClock,
        state_dir: state_dir.path(),
        check: true,
    });
    assert!(
        !outcome.any_failed,
        "--check must still succeed while the lock is held: {}",
        outcome.stdout
    );
}

/// A `Fetcher` double that sleeps `delay` before returning a fixed 200
/// response — S-LOCK-2's own fixture shape ("injected fetcher with a ...
/// delay"), used to hold the advisory lock for a controlled span.
struct SlowFetcher {
    delay: Duration,
    body: Vec<u8>,
}

impl Fetcher for SlowFetcher {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        std::thread::sleep(self.delay);
        Ok(RawResponse {
            status: 200,
            location: None,
            content_type: Some("text/markdown".to_string()),
            body: Box::new(Cursor::new(self.body.clone())),
        })
    }
}

/// R19, S-LOCK-2: two writing runs started concurrently on the same
/// state dir — exactly one `Ok`, one `Err` carrying the `locked` reason
/// id, and the cache holds exactly one commit. Asserted by outcome pair
/// plus commit count, never by elapsed time (`dev-loop`'s own
/// discipline: "assert concurrency by outcome pair plus a single commit,
/// never by timing alone").
///
/// The injected delay is 7 s here, not the plan's illustrative "2 s" —
/// because at 2 s the LOSER's own 5 s
/// acquisition wait outlives the WINNER's ~2 s hold, so the loser would
/// also eventually acquire the lock and complete its own run, producing
/// two commits and two `Ok`s. The stated outcome (one commit) is only
/// reachable when the winner's hold exceeds R19's own 5 s bound.
#[test]
fn s_lock_2() {
    let state_dir = TempDir::new().unwrap();
    let parsed = Arc::new(one_source_fixture("pricing.md"));
    let barrier = Arc::new(std::sync::Barrier::new(2));

    let handles: Vec<_> = (0..2)
        .map(|_| {
            let parsed = Arc::clone(&parsed);
            let state_dir_path = state_dir.path().to_path_buf();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                let fetcher: Arc<dyn Fetcher> = Arc::new(SlowFetcher {
                    delay: Duration::from_secs(7),
                    body: b"pricing body".to_vec(),
                });
                barrier.wait();
                upstream_core::docs::run_writing(
                    &upstream_core::docs::Inputs {
                        sources: &parsed,
                        selected: &[],
                        fetcher,
                        clock: &SystemClock,
                        state_dir: &state_dir_path,
                        check: false,
                    },
                    "0.1.0-test",
                )
            })
        })
        .collect();

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

    let ok_count = results.iter().filter(|r| r.is_ok()).count();
    let locked_count = results
        .iter()
        .filter(|r| matches!(r, Err(err) if err.reason_id() == Some("locked")))
        .count();
    assert_eq!(ok_count, 1, "{results:?}");
    assert_eq!(locked_count, 1, "{results:?}");

    let repo = open_docs_repo(state_dir.path());
    assert_eq!(commit_count(&repo), 1);
}

/// R14: a `.tmp-<pid>` orphan left behind under a set's cache dir (as if
/// a prior writing run crashed between its own temp write and rename) is
/// swept before this run's own writes begin. Proven with a POSITIVE
/// CONTROL, not just an absence: the orphan is planted next to real
/// sibling content the run DOES touch, so a sweep that matched nothing
/// would still leave it sitting there rather than in an otherwise-empty
/// directory where its disappearance could be a coincidence.
#[test]
fn a_stale_temp_file_is_swept_before_the_run_commits() {
    let state_dir = TempDir::new().unwrap();
    let parsed = one_source_fixture("pricing.md");
    let cache_dir = state_dir.path().join("docs/a");
    std::fs::create_dir_all(&cache_dir).unwrap();
    let orphan = cache_dir.join("pricing.md.tmp-999999");
    std::fs::write(&orphan, b"leftover from a crashed run").unwrap();

    let fetcher: Arc<dyn Fetcher> = Arc::new(FixedResponse {
        status: 200,
        body: b"pricing body".to_vec(),
    });
    upstream_core::docs::run_writing(
        &upstream_core::docs::Inputs {
            sources: &parsed,
            selected: &[],
            fetcher,
            clock: &SystemClock,
            state_dir: state_dir.path(),
            check: false,
        },
        "0.1.0-test",
    )
    .unwrap();

    assert!(!orphan.exists(), "the stale temp file must be swept");
    let repo = open_docs_repo(state_dir.path());
    assert!(
        working_tree_is_clean(&repo),
        "a swept orphan must not leave a dirty tree behind"
    );
    let head_tree = repo.head().unwrap().peel_to_tree().unwrap();
    assert!(
        head_tree
            .get_path(Path::new("a/pricing.md.tmp-999999"))
            .is_err(),
        "the orphan must never reach the commit tree"
    );
}
