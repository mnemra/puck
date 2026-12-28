#![expect(
    clippy::unwrap_used,
    reason = "test fixtures and doubles; a broken fixture should panic, not propagate — matches \
              cmd/puck/tests/upstream_test.rs's and this crate's own docs_test.rs file-level \
              suppression"
)]

//! Spec-derived acceptance suite for `#3336`'s library-level (`kind l`)
//! `§5` rows in `docs/specs/2026-09-17-upstream-drift.md`:
//! **S-AGE-6, S-AGE-7, S-AGE-9** (R21, scoped by
//! the upstream drift plan's T11) and
//! **S-CTRL-1, S-CTRL-2** (R27(a)/(b), added by spec revision 7 of
//! 2026-09-20, which made all three of R27's seeded controls standing
//! cases rather than runs recorded in a report).
//!
//! # The red phase this file was written in (historical — T11 has since landed)
//!
//! When the `S-AGE-*` rows below were written, `upstream_core::health`
//! **did not exist**. `Inputs`, `Age`, `SetHealth`, `compute` and
//! `build_suffix` were this test-author's PROPOSAL for that surface —
//! modeled on the `Inputs<'a>` /
//! `pub fn run|build|compute(&Inputs) -> …` convention every other module
//! in this crate already uses (`notice::Inputs`, `delta::Inputs`,
//! `docs::Inputs`), with `now` an injected `chrono::DateTime<Utc>` field
//! rather than a bare `Utc::now()` call inside the function — the same
//! F21 discipline (injectable options, never a test-only seam) `docs_test.rs`'s
//! own header names when it proposed `docs::Inputs`/`docs::Outcome`/`docs::run`
//! ahead of T8's build. **The two-register-contract split**: the STRING/
//! NUMERIC assertions below (the exact day counts, `failing_count`, the
//! literal `failing since …`/edit-and-deploy lines) are LOCKED — they are
//! R21's own text or T11's own quoted acceptance criteria. The
//! `health::Inputs`/`Age`/`SetHealth`/`compute`/`build_suffix` shape is
//! ADVISORY: the implementer may rename or reshape it; what must keep
//! holding is the BEHAVIOUR these tests observe.
//!
//! The file therefore did not compile until `upstream_core::health`
//! existed — that was the point of a red phase against a surface the spec
//! describes but no code yet implements (dispatch: "Write against the API
//! the spec implies; the tests will not compile or will fail, and that is
//! the point"). `s_age_9` was the one exception: it drove the
//! already-landed (T9) `upstream_core::docs::run_writing` directly and so
//! compiled from the start, failing only at runtime because the "failing
//! since …"/edit-and-deploy report R21 describes was not yet appended to
//! its stdout. T11's build then took the proposal up as written, so
//! `libs/upstream-core/health.rs` carries that surface today and this file
//! compiles; the paragraphs above are kept as the record of the red phase,
//! not as a present-tense claim about the crate.
//!
//! Sanctioned reads: `libs/upstream-core/{manifest,sources,docs,fetch}.rs`
//! in full (for the `Manifest`/`SourceEntry`/`SourcesFile`/`UrlEntry`
//! shapes and the `Inputs`/`Outcome`/`run` convention this file's
//! `health` proposal follows); `libs/upstream-core/tests/docs_test.rs`
//! (for the `Fetcher`-double and `git2` idioms this file reuses); the spec
//! §4 R21/R27, §5's `S-AGE-*` and `S-CTRL-*` rows, §6.4's manifest
//! schema. Added for S-CTRL-1/S-CTRL-2 (2026-09-20):
//! `libs/upstream-core/health.rs` — read for the landed `Age`/`Inputs`/
//! `SetHealth`/`compute` signatures and for the day arithmetic the two
//! new fixtures have to land inside (`(now - min(fetched)).num_days()`).
//! Read only; nothing in that module is called from here except through
//! `health::compute`, and no part of it is reimplemented below.
//!
//! # Why `now` must be injected for any of the four age fixtures to hold
//!
//! Every age assertion below is a day count computed from the gap between
//! a fixture's `fetched` values and `now`, and those gaps are only pinned
//! if the fixture and the computation agree on the same instant — a real,
//! un-injected `Utc::now()` inside the computation would make the test's
//! OWN expected day counts drift by fractions of a second between fixture
//! construction and the call, which is harmless at day granularity here
//! but is exactly the kind of seam F21 already rules out project-wide.
//! `now` is threaded through explicitly for that reason.
//!
//! # ⚠ What the four age tests establish, and what they do NOT
//!
//! Under spec revision 7's R27 (ruled 2026-09-20): `s_age_6`/`s_age_7`
//! assert by exact equality the values R21's own computation must
//! produce, and their siblings `s_ctrl_1`/`s_ctrl_2` assert, on fixtures
//! derived to isolate them, the values the two reverted readings would
//! select — minimum -> maximum per-source `fetched`, and age read from
//! `run_at` instead of from the per-source `fetched` values.
//!
//! Together that establishes **fixture integrity**: Fixtures B and C
//! still carry the spread that makes each reverted reading land on a
//! different value (1 day against 40, 0 days against 40), so `s_age_6`'s
//! and `s_age_7`'s exact equalities are assertions a reverted reading
//! would flip. It does **not** establish that a mutated
//! `health::compute` returns those other values. Nothing short of
//! mutating `libs/upstream-core/health.rs` or running a mutation-testing
//! tool over it establishes that, and neither is available to a
//! test-authoring role here (R27; §1.5's revision-7 entries reject the
//! wider reading explicitly, and an earlier version of this header made
//! it).
//!
//! # A testability gap this file named — CLOSED by S-AGE-10, without a clock seam (`#3668`)
//!
//! `s_age_9`'s three `docs::run_writing` calls all happen within the same
//! test process, necessarily on the same calendar day. R21's "failing
//! since `<date>`" implies the date is the day the failure STREAK BEGAN,
//! carried forward across runs — but because every call in this test
//! lands on the same day, a persisted "first failure date" and a
//! recomputed "most recent failing run's date" produce an IDENTICAL
//! string here, so `s_age_9` alone cannot distinguish the two.
//!
//! This does NOT need a clock injected into `docs::run_writing`'s
//! calendar-date computation, contrary to what an earlier version of
//! this section said: `S-AGE-10`
//! (`libs/upstream-core/tests/docs_test.rs`'s `s_age_10`, renamed from
//! `failing_since_persists_a_planted_date_and_clears_on_success` — it
//! predates the S-ID naming convention reaching that test, and was
//! always this row's binding) plants `FAILING-SINCE.json`'s persisted
//! date directly on disk, before the process starts, distinguishable
//! from "today" by construction. A run reading and trusting the planted
//! value (rather than recomputing it) proves persistence directly, with
//! no seam needed. `s_age_9` still stands on its own merits — it proves
//! the streak mechanism plants and clears an entry at all — the gap was
//! only ever about the DATE distinction, and that is what S-AGE-10
//! closes.
//!
//! # A second gap this file names: does a source's very first failing run
//! already qualify?
//!
//! R21's own text — "per source that has failed in every run since its
//! last success (**or has never succeeded**)" — reads as though a brand
//! new source's FIRST-EVER fetch, if it fails, already qualifies (it has,
//! trivially, "never succeeded"). T11's own worked acceptance criterion
//! only pins the state AFTER TWO consecutive failures ("failing on two
//! consecutive runs prints … after run 2"), and says nothing about a
//! single first-time failure. `s_age_9` therefore asserts only the two
//! states the spec text and the acceptance criterion both pin — after
//! run 2 (present) and after run 3 (absent) — and deliberately makes no
//! claim about run 1's own stdout.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use tempfile::TempDir;
use upstream_core::fetch::{Fetcher, RawResponse, SystemClock};
use upstream_core::manifest::{self, Manifest, SourceEntry};
use upstream_core::sources::{self, SourcesFile};
use upstream_core::{docs, health};

// ─── fixture plumbing ───

/// A tiny, ad hoc `SourcesFile` with one set and the given `(url, file)`
/// rows — every URL under `https://platform.claude.com/docs/en/…` so it
/// clears R16's allowlist without needing the real compiled
/// `cmd/puck/upstream-sources.toml` (this file tests R21's computation in
/// isolation on data it fully controls, unlike
/// `cmd/puck/tests/upstream_health_test.rs`'s CLI-level rows, which are
/// forced onto the real compiled list because `drift`/`delta` accept no
/// `--sources` override).
fn tiny_sources(set_name: &str, urls: &[(&str, &str)]) -> SourcesFile {
    let mut text = format!("[[set]]\nname = \"{set_name}\"\n");
    for (url, file) in urls {
        text.push_str(&format!(
            "\n  [[set.urls]]\n  url = \"https://platform.claude.com/docs/en/{url}\"\n  file = \"{file}\"\n"
        ));
    }
    sources::parse(&text).unwrap()
}

fn iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn days_ago(now: DateTime<Utc>, days: i64) -> DateTime<Utc> {
    now - Duration::days(days)
}

fn fetched_entry(file: &str, when: DateTime<Utc>) -> SourceEntry {
    SourceEntry {
        file: file.to_string(),
        sha256: Some("0".repeat(64)),
        bytes: Some(1),
        http: Some(200),
        fetched: Some(iso(when)),
    }
}

/// Writes `<state_dir>/docs/<set_name>/MANIFEST.json` via the REAL,
/// already-landed (T9) `manifest::write` — this is fixture plumbing, not
/// a port of R21's own (not yet written) computation: it only builds a
/// byte-correct input file for that computation to read.
fn write_manifest(
    state_dir: &Path,
    set_name: &str,
    run_at: DateTime<Utc>,
    sources_map: BTreeMap<String, SourceEntry>,
    not_found: Vec<String>,
) {
    let dir = state_dir.join("docs").join(set_name);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = Manifest {
        run_at: iso(run_at),
        set: set_name.to_string(),
        purpose: None,
        generated_by: "puck upstream docs 0.0.0-test — do not hand-edit".to_string(),
        sources: sources_map,
        aliases: BTreeMap::new(),
        index: None,
        not_found,
    };
    manifest::write(&dir, &manifest).unwrap();
}

// ─── S-AGE-6 (R21, R27) ───

/// R21, S-AGE-6: Fixture B — one set, two declared sources, `fetched`
/// 1 day and 40 days before `now`, `run_at` = `now`. R21 keys age on
/// `now - min(fetched)`: the MINIMUM TIMESTAMP is the OLDEST (least
/// recent) fetch, so the set's age is the WORST of its sources — 40 days
/// — never the best.
///
/// The reverted reading R27(a) is concerned with replaces that minimum
/// with a maximum, which would read the freshest source (1 day) instead.
/// This assertion is exact equality against `Age::Days(40)`, so it is an
/// assertion that reading would flip — `1 != 40`. R27(a)'s own standing
/// control is the sibling [`s_ctrl_1`] below, which observes `Days(1)` on
/// Fixture B′ and thereby establishes that this fixture still carries the
/// spread; neither test establishes what a mutated `health::compute`
/// actually returns (see this file's header).
#[test]
fn s_age_6() {
    let now = Utc::now();
    let sources = tiny_sources("onlyset", &[("a.md", "a.md"), ("b.md", "b.md")]);
    let state = TempDir::new().unwrap();

    let mut sources_map = BTreeMap::new();
    sources_map.insert(
        "https://platform.claude.com/docs/en/a.md".to_string(),
        fetched_entry("a.md", days_ago(now, 1)),
    );
    sources_map.insert(
        "https://platform.claude.com/docs/en/b.md".to_string(),
        fetched_entry("b.md", days_ago(now, 40)),
    );
    write_manifest(state.path(), "onlyset", now, sources_map, Vec::new());

    let report = health::compute(&health::Inputs {
        state_dir: state.path(),
        sources: &sources,
        now,
    });
    let found = report.iter().find(|s| s.name == "onlyset");
    assert!(
        found.is_some(),
        "health::compute must report the one declared set: {report:?}"
    );
    let onlyset = found.unwrap();
    assert_eq!(
        onlyset.age,
        health::Age::Days(40),
        "the STALEST declared source sets the whole set's age (now - MIN(fetched), the oldest \
         timestamp) — a min→max reading would select Days(1) here, and this exact equality \
         rejects that value (R21; R27(a)'s sibling control is s_ctrl_1)"
    );
}

// ─── S-CTRL-1 (R27(a)) ───

/// R27(a), S-CTRL-1 — the sibling control of [`s_age_6`]. Fixture B′ is
/// Fixture B with the stale source dropped: one declared set, one
/// declared source, `fetched` 1 day before `now`, `run_at` = `now`.
///
/// The reading this value belongs to is the min→max swap — R21's
/// per-source MINIMUM `fetched` replaced by the maximum, which on
/// Fixture B would select the fresher of its two sources and report
/// `Age::Days(1)` where `s_age_6` asserts `Age::Days(40)`.
///
/// ⚠ **What this establishes is fixture integrity, and it claims nothing
/// wider** (R27, ruled 2026-09-20). Observing `Age::Days(1)` here,
/// through UNMUTATED production code, establishes that Fixture B still
/// carries the 1-day-against-40-day spread which makes that swap
/// observable — so `s_age_6`'s exact equality against `Age::Days(40)` is
/// an assertion the swapped reading would flip. **It does not establish
/// that a mutated `health::compute` returns `Age::Days(1)`.** Nothing
/// short of mutating `libs/upstream-core/health.rs` or running a
/// mutation-testing tool over it establishes that, and neither is
/// available to a test-authoring role here.
#[test]
fn s_ctrl_1() {
    let now = Utc::now();
    let sources = tiny_sources("onlyset", &[("a.md", "a.md")]);
    let state = TempDir::new().unwrap();

    let mut sources_map = BTreeMap::new();
    sources_map.insert(
        "https://platform.claude.com/docs/en/a.md".to_string(),
        fetched_entry("a.md", days_ago(now, 1)),
    );
    write_manifest(state.path(), "onlyset", now, sources_map, Vec::new());

    let report = health::compute(&health::Inputs {
        state_dir: state.path(),
        sources: &sources,
        now,
    });
    let found = report.iter().find(|s| s.name == "onlyset");
    assert!(
        found.is_some(),
        "health::compute must report the one declared set: {report:?}"
    );
    let onlyset = found.unwrap();
    assert_eq!(
        onlyset.age,
        health::Age::Days(1),
        "Fixture B′'s sole declared source was fetched 1 day before `now`, so Days(1) is the \
         value a min→max reading would select on Fixture B — this is the spread s_age_6 rests \
         on, not evidence about a mutated health::compute (R27(a))"
    );
}

// ─── S-AGE-7 (R21, R27) ───

/// R21, S-AGE-7: Fixture C — one set, both declared sources `fetched` 40
/// days before `now` and both listed in this run's `not_found` (a source
/// can carry a `fetched` from its last success and still be currently
/// failing, R18). `run_at` is `now` (today).
///
/// The reverted reading R27(b) is concerned with takes the age from
/// `run_at` instead of the per-source `fetched` values, which on this
/// fixture would report `Age::Days(0)`/fresh. This assertion's exact
/// equality against `Age::Days(40)` is an assertion that reading would
/// flip — `0 != 40`. R27(b)'s own standing control is the sibling
/// [`s_ctrl_2`] below, which observes `Days(0)` on Fixture C′ and thereby
/// establishes that this fixture still carries the spread; neither test
/// establishes what a mutated `health::compute` actually returns (see
/// this file's header). `failing_count` is asserted separately: both
/// declared sources are in `not_found`.
#[test]
fn s_age_7() {
    let now = Utc::now();
    let urls = [
        "https://platform.claude.com/docs/en/a.md",
        "https://platform.claude.com/docs/en/b.md",
    ];
    let sources = tiny_sources("onlyset", &[("a.md", "a.md"), ("b.md", "b.md")]);
    let state = TempDir::new().unwrap();

    let mut sources_map = BTreeMap::new();
    sources_map.insert(
        urls[0].to_string(),
        fetched_entry("a.md", days_ago(now, 40)),
    );
    sources_map.insert(
        urls[1].to_string(),
        fetched_entry("b.md", days_ago(now, 40)),
    );
    write_manifest(
        state.path(),
        "onlyset",
        now,
        sources_map,
        urls.iter().map(|u| (*u).to_string()).collect(),
    );

    let report = health::compute(&health::Inputs {
        state_dir: state.path(),
        sources: &sources,
        now,
    });
    let found = report.iter().find(|s| s.name == "onlyset");
    assert!(
        found.is_some(),
        "health::compute must report the one declared set: {report:?}"
    );
    let onlyset = found.unwrap();
    assert_eq!(
        onlyset.age,
        health::Age::Days(40),
        "age must come from the per-source `fetched` values, never from the manifest's `run_at` \
         (today, here) — an age-from-`run_at` reading would select Days(0)/fresh, and this exact \
         equality rejects that value (R21; R27(b)'s sibling control is s_ctrl_2)"
    );
    assert_eq!(
        onlyset.failing_count, 2,
        "both declared sources are in this run's not_found"
    );
}

// ─── S-CTRL-2 (R27(b)) ───

/// R27(b), S-CTRL-2 — the sibling control of [`s_age_7`]. Fixture C′ is
/// derived from Fixture C: one declared set, one declared source whose
/// `fetched` EQUALS the manifest's `run_at`, which is `now`. Fixture C's
/// `not_found` listing is C's own and R27(b) states C′ as the
/// `fetched`-equals-`run_at` case and nothing more, so this test asserts
/// on `age` alone and makes no `failing_count` claim.
///
/// The reading this value belongs to is the age-from-`run_at` swap —
/// R21's age taken from the manifest's `run_at` instead of the per-source
/// `fetched` values, which on Fixture C (whose `run_at` is today) would
/// report `Age::Days(0)` where `s_age_7` asserts `Age::Days(40)`.
///
/// ⚠ **What this establishes is fixture integrity, and it claims nothing
/// wider** (R27, ruled 2026-09-20). Observing `Age::Days(0)` here,
/// through UNMUTATED production code, establishes that Fixture C still
/// carries the 0-days-against-40-days spread which makes that swap
/// observable — so `s_age_7`'s exact equality against `Age::Days(40)` is
/// an assertion the swapped reading would flip. **It does not establish
/// that a mutated `health::compute` returns `Age::Days(0)`.** Nothing
/// short of mutating `libs/upstream-core/health.rs` or running a
/// mutation-testing tool over it establishes that, and neither is
/// available to a test-authoring role here.
#[test]
fn s_ctrl_2() {
    let now = Utc::now();
    let sources = tiny_sources("onlyset", &[("a.md", "a.md")]);
    let state = TempDir::new().unwrap();

    let mut sources_map = BTreeMap::new();
    sources_map.insert(
        "https://platform.claude.com/docs/en/a.md".to_string(),
        fetched_entry("a.md", now),
    );
    write_manifest(state.path(), "onlyset", now, sources_map, Vec::new());

    let report = health::compute(&health::Inputs {
        state_dir: state.path(),
        sources: &sources,
        now,
    });
    let found = report.iter().find(|s| s.name == "onlyset");
    assert!(
        found.is_some(),
        "health::compute must report the one declared set: {report:?}"
    );
    let onlyset = found.unwrap();
    assert_eq!(
        onlyset.age,
        health::Age::Days(0),
        "Fixture C′'s sole declared source carries the manifest's own `run_at` as its `fetched`, \
         so Days(0) is the value an age-from-`run_at` reading would select on Fixture C — this \
         is the spread s_age_7 rests on, not evidence about a mutated health::compute (R27(b))"
    );
}

// ─── S-AGE-9 (R21) ───

/// A `Fetcher` returning HTTP 404 (a failure `docs::run_writing` records
/// in `not_found`) for its first `fail_until` calls, then 200 with a
/// fixed body thereafter — one call per `docs::run_writing` invocation
/// against the fixture's single tracked source.
struct FlakyThenGood {
    calls: AtomicUsize,
    fail_until: usize,
}

impl Fetcher for FlakyThenGood {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        if call <= self.fail_until {
            Ok(RawResponse {
                status: 404,
                location: None,
                content_type: None,
                body: Box::new(Cursor::new(Vec::new())),
            })
        } else {
            Ok(RawResponse {
                status: 200,
                location: None,
                content_type: Some("text/markdown".to_string()),
                body: Box::new(Cursor::new(b"body".to_vec())),
            })
        }
    }
}

/// R21, S-AGE-9: a source failing on two consecutive `docs` writing runs,
/// then succeeding on a third. After run 2, `docs`' own stdout must end
/// with `failing since <date>: <url>` (kept to today's date — see this
/// file's header note on why a same-process test cannot distinguish "the
/// streak's first day" from "today") and the fixed edit-and-deploy
/// sentence, verbatim; after run 3 (a success), neither line.
#[test]
fn s_age_9() {
    let url = "https://platform.claude.com/docs/en/flaky.md";
    let sources = tiny_sources("onlyset", &[("flaky.md", "flaky.md")]);
    let state = TempDir::new().unwrap();
    let fetcher: Arc<dyn Fetcher> = Arc::new(FlakyThenGood {
        calls: AtomicUsize::new(0),
        fail_until: 2,
    });
    let today = Utc::now().format("%Y-%m-%d").to_string();

    let run = || {
        docs::run_writing(
            &docs::Inputs {
                sources: &sources,
                selected: &[],
                fetcher: Arc::clone(&fetcher),
                clock: &SystemClock,
                state_dir: state.path(),
                check: false,
            },
            "0.0.0-test",
        )
        .unwrap()
    };

    // Run 1: the source's first-ever fetch, and it fails. Deliberately no
    // assertion on this run's stdout — see this file's header note on
    // the "does a first failure already qualify" gap.
    let _run1 = run();

    let run2 = run();
    assert!(
        run2.stdout
            .contains(&format!("failing since {today}: {url}")),
        "two consecutive failures must report the streak: {}",
        run2.stdout
    );
    assert!(
        run2.stdout.contains(
            "a source that keeps failing is fixed by editing cmd/puck/upstream-sources.toml and \
             deploying"
        ),
        "the fixed edit-and-deploy sentence must follow the failing-since line(s), verbatim: {}",
        run2.stdout
    );

    let run3 = run();
    assert!(
        !run3.stdout.contains("failing since"),
        "a run that finally succeeds must clear the streak: {}",
        run3.stdout
    );
    assert!(
        !run3.stdout.contains("a source that keeps failing"),
        "{}",
        run3.stdout
    );
}
