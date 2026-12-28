#![expect(
    clippy::unwrap_used,
    reason = "test fixtures; a broken fixture should panic, not propagate — matches \
              cmd/puck/tests/upstream_test.rs's own file-level suppression"
)]

//! Spec-derived RED-PHASE acceptance suite for `#3336` T11's binary-level
//! (`kind t`) `§5` rows: **S-AGE-1, S-AGE-2, S-AGE-3, S-AGE-4, S-AGE-5,
//! S-AGE-8** — `docs/specs/2026-09-17-upstream-drift.md` R21 (docs health)
//! and R3 (the notice line's byte cap and charset, re-checked here with
//! R21's suffix appended), scoped by
//! the upstream drift plan's T11. One additional
//! test, named descriptively rather than by an S-ID (matching
//! `cmd/puck/tests/upstream_test.rs`'s own convention for spec text §5
//! gives no row for), binds T11's own acceptance-criteria item 8 and
//! finding F-5: the combined reason+suffix line, on the longest producible
//! combination, stays inside R3's 512-byte cap.
//!
//! Every test drives the built `puck` binary via `assert_cmd`, exactly
//! like `upstream_test.rs`. It deliberately DIFFERS from that file's own
//! stated discipline ("no `upstream_core` type is constructed here"): R21
//! is computed by `drift`/`delta` over the REAL COMPILED
//! `cmd/puck/upstream-sources.toml` — neither verb accepts a `--sources`
//! override — so a CLI-level fixture must supply a `MANIFEST.json` naming
//! EVERY one of a set's real declared URLs, or an omitted URL reads as
//! "absent from sources" and spuriously reports that set `failing`.
//! `claude-code` alone declares on the order of forty; hand-typing them
//! (or a hand-copied count) would be unreadable and would silently drift
//! the moment that file's `docs` list changes. This file instead calls
//! `upstream_core::sources::parse` — the REAL, already-landed (T8) parser
//! — on the REAL compiled TOML, purely to enumerate the declared
//! `(url, file)` pairs, and `upstream_core::manifest::{Manifest,
//! SourceEntry, write}` — the REAL, already-landed (T9) manifest writer —
//! to serialize a byte-correct fixture from them. Neither call implements
//! or duplicates any part of R21's (not yet written) health computation;
//! both are already-tested production code used here as fixture plumbing,
//! the same role `docs_test.rs` already gives `upstream_core::sources`
//! and `upstream_core::manifest` at the library layer.
//!
//! Every test still passes `--state-dir`, `--changelog` and
//! `--claude-bin` explicitly (CC-10): nothing here reaches the operator's
//! real `~/.claude/puck/upstream/` or `~/.claude/cache/changelog.md`.
//!
//! Sanctioned reads: `cmd/puck/upstream.rs` (the `docs`/`drift`/`delta`
//! CLI wiring, the `<state>/docs/<set>/` cache-path convention);
//! `cmd/puck/upstream-sources.toml` (to know `model-pricing` declares
//! three sources and `claude-code` declares roughly forty — read for
//! shape, not transcribed: this file derives the exact count and URLs
//! programmatically rather than hardcoding either); `libs/upstream-core/
//! {sources,manifest}.rs` in full; `cmd/puck/tests/upstream_test.rs` (the
//! `Fixture`/`puck()`/`script()`/`line_of`/`reason_of` idiom this file
//! adapts, necessarily duplicated rather than shared — Rust integration
//! test files are separate crates with no shared module here); the spec
//! §4 R3/R21, §5's `S-AGE-*` rows.
//!
//! # A spec finding this file's fixtures surface: the multi-failing-set
//! join format is unspecified
//!
//! R21's suffix template shows the stale/never list joining more than one
//! set explicitly (`<set> <age> days[, <set> never]`) but the failing
//! clause names only ONE `<set> <n> source(s)` with no bracket notation
//! for a second failing set. The worst-case length test below therefore
//! constructs only ONE set as `failing` (with both sets reading `40 days`
//! — the longer stale token — rather than `never`) to avoid asserting a
//! join format the spec does not pin, while still exercising the true
//! worst-case byte length.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use tempfile::TempDir;
use upstream_core::manifest::{Manifest, SourceEntry};
use upstream_core::sources::{self, SourcesFile};
use upstream_core::version_probe::{PROBE_TIMEOUT_OVERRIDE_VAR, TEST_PROBE_TIMEOUT_MS};

// ─── fixture plumbing ───

const SESSION_START: &str = r#"{"hook_event_name":"SessionStart"}"#;
const COMPILED_SOURCES_TOML: &str = include_str!("../upstream-sources.toml");

/// Same shared load-independence override as `upstream_test.rs` (brain
/// #3717): a fixture's fork+exec can exceed the production 5s probe bound
/// under machine load.
fn puck() -> Command {
    let mut cmd = Command::from_std(support::puck(Some(home()), true));
    cmd.env(PROBE_TIMEOUT_OVERRIDE_VAR, TEST_PROBE_TIMEOUT_MS);
    // #3994: `drift` speaks only inside puck-plugin, decided from the session
    // cwd. The payloads here carry no `cwd`, so the process cwd decides: pin
    // it to a fixture main checkout whose `plugin-public/.claude-plugin/plugin.json`
    // names `puck`. #4132: NOT this crate's source directory — when the suite
    // runs in a lane worktree that is a lane, and drift rightly speaks only a
    // pointer line there. The scope decision itself is pinned in
    // `upstream_scope_test.rs`.
    cmd.current_dir(main_checkout());
    cmd
}

/// A `HOME` for the spawns, at a FIXED path under cargo's per-target scratch
/// directory (`cargo clean` removes it), as `main_checkout` is. These tests passed
/// none before, so every spawn shared the runner's.
fn home() -> &'static Path {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| Path::new(env!("CARGO_TARGET_TMPDIR")).join("upstream_health_test-home"))
}

/// A throwaway main checkout of a repository whose manifest names this plugin,
/// rebuilt once per test process at a FIXED path under cargo's per-target
/// scratch directory (`cargo clean` removes it), so runs replace it rather than
/// accumulate temp directories. The path is unique to this test binary.
fn main_checkout() -> &'static Path {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("upstream_health_test-main-checkout");
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        git2::Repository::init(&dir).unwrap();
        let manifest = dir.join("plugin-public/.claude-plugin/plugin.json");
        std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
        std::fs::write(
            manifest,
            format!(r#"{{"name":"{}"}}"#, env!("PUCK_PLUGIN_NAME")),
        )
        .unwrap();
        dir
    })
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&path, perms).unwrap();
    path
}

fn claude_bin_reporting(dir: &Path, version: &str) -> PathBuf {
    script(
        dir,
        "claude",
        &format!("printf '{version} (Claude Code)\\n'"),
    )
}

struct Fixture {
    _state_holder: TempDir,
    _other_holder: TempDir,
    state_dir: PathBuf,
    changelog_path: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let state_holder = TempDir::new().unwrap();
        let other_holder = TempDir::new().unwrap();
        let changelog_path = other_holder.path().join("changelog.md");
        Self {
            state_dir: state_holder.path().to_path_buf(),
            changelog_path,
            _state_holder: state_holder,
            _other_holder: other_holder,
        }
    }

    fn other_dir(&self) -> &Path {
        self._other_holder.path()
    }

    fn stamp(&self, reviewed_version: &str) {
        let path = self.state_dir.join("reviewed.json");
        std::fs::write(
            &path,
            format!(
                r#"{{"schema":2,"reviewed_version":"{reviewed_version}","previous_version":null,
                   "reviewed_at":"2026-09-17T12:00:00Z","session_id":null,"note":null,
                   "binary_version":"0.6.18",
                   "acked_from":{{"root":"/work/puck-plugin","is_puck_plugin":true}}}}"#
            ),
        )
        .unwrap();
    }

    fn write_changelog(&self, contents: &str) {
        std::fs::write(&self.changelog_path, contents).unwrap();
    }
}

fn run_drift(fx: &Fixture, claude_bin: &Path) -> (usize, serde_json::Value) {
    let output = puck()
        .args(["upstream", "drift"])
        .arg("--state-dir")
        .arg(&fx.state_dir)
        .arg("--changelog")
        .arg(&fx.changelog_path)
        .arg("--claude-bin")
        .arg(claude_bin)
        .write_stdin(format!("{SESSION_START}\n"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "drift must always exit 0 (R1, F14)"
    );
    let stdout_len = output.stdout.len();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: Result<serde_json::Value, _> = serde_json::from_str(stdout.trim_end());
    assert!(
        parsed.is_ok(),
        "stdout must be one JSON object: {parsed:?}: {stdout:?}"
    );
    (stdout_len, parsed.unwrap())
}

fn line_of(notice: &serde_json::Value) -> String {
    let value = notice
        .get("hookSpecificOutput")
        .and_then(|hook_specific| hook_specific.get("additionalContext"))
        .and_then(serde_json::Value::as_str);
    assert!(
        value.is_some(),
        "additionalContext must be a string: {notice}"
    );
    value.unwrap().to_string()
}

fn reason_of(notice: &serde_json::Value) -> String {
    let line = line_of(notice);
    let rest = line.strip_prefix("CLAUDE CODE UPSTREAM: reason=");
    assert!(rest.is_some(), "line must carry reason=<id>: {line}");
    rest.unwrap()
        .chars()
        .take_while(|c| c.is_ascii_lowercase() || *c == '-')
        .collect()
}

fn run_delta(fx: &Fixture, from: &str, to: &str) -> String {
    let output = puck()
        .args(["upstream", "delta"])
        .arg("--state-dir")
        .arg(&fx.state_dir)
        .arg("--changelog")
        .arg(&fx.changelog_path)
        .arg("--from")
        .arg(from)
        .arg("--to")
        .arg(to)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "delta must exit 0 for a well-formed range: {output:?}"
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The REAL compiled default sources file (`cmd/puck/upstream-sources.toml`),
/// parsed through the already-landed (T8) `sources::parse` — see this
/// file's header for why fixture construction reads it programmatically
/// rather than transcribing its URLs by hand.
fn compiled_sources() -> SourcesFile {
    sources::parse(COMPILED_SOURCES_TOML).unwrap()
}

/// Every `(url, file)` pair the compiled default declares for `set_name`.
fn declared_urls(sources: &SourcesFile, set_name: &str) -> Vec<(String, String)> {
    let found = sources.sets().iter().find(|set| set.name == set_name);
    assert!(
        found.is_some(),
        "the compiled sources file must still declare a {set_name:?} set"
    );
    found
        .unwrap()
        .urls
        .iter()
        .map(|entry| (entry.url.clone(), entry.file.clone()))
        .collect()
}

fn iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Writes `<state_dir>/docs/<set_name>/MANIFEST.json` through the REAL,
/// already-landed (T9) `manifest::write`. `entries` names every declared
/// `(url, file)` pair and, per pair, `Some(days_ago)` for a source that
/// succeeded that many days before `now` or `None` for a source with NO
/// entry in `sources` at all — the shape a source that has never once
/// succeeded actually has (an entry is inserted only on a successful
/// fetch, `libs/upstream-core/docs.rs`'s `run_writing`; nothing here
/// invents a "present but null `fetched`" shape the real writer would
/// never produce). `not_found` lists which of those URLs this run's
/// manifest also records as currently failing (independent of whether
/// they also carry a `fetched` from an earlier success, R18).
fn write_manifest(
    state_dir: &Path,
    set_name: &str,
    now: DateTime<Utc>,
    entries: &[(String, String, Option<i64>)],
    not_found: &[&str],
) {
    let mut sources_map = BTreeMap::new();
    for (url, file, days_ago) in entries {
        if let Some(days) = days_ago {
            sources_map.insert(
                url.clone(),
                SourceEntry {
                    file: file.clone(),
                    sha256: Some("0".repeat(64)),
                    bytes: Some(1),
                    http: Some(200),
                    fetched: Some(iso(now - Duration::days(*days))),
                },
            );
        }
    }
    let dir = state_dir.join("docs").join(set_name);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = Manifest {
        run_at: iso(now),
        set: set_name.to_string(),
        purpose: None,
        generated_by: "puck upstream docs 0.0.0-test — do not hand-edit".to_string(),
        sources: sources_map,
        aliases: BTreeMap::new(),
        index: None,
        not_found: not_found.iter().map(|s| (*s).to_string()).collect(),
    };
    upstream_core::manifest::write(&dir, &manifest).unwrap();
}

/// Every one of `set_name`'s REAL declared sources fetched `days_ago`
/// days before `now`, none failing — R21's own Fixture A operation
/// ("`claude-code` all sources fetched 1 day ago" is exactly this with
/// `days_ago = 1`). Used to keep a set out of the suffix entirely so a
/// fixture can isolate the one set actually under test.
fn write_all_fresh(
    sources: &SourcesFile,
    state_dir: &Path,
    set_name: &str,
    now: DateTime<Utc>,
    days_ago: i64,
) {
    let entries: Vec<(String, String, Option<i64>)> = declared_urls(sources, set_name)
        .into_iter()
        .map(|(url, file)| (url, file, Some(days_ago)))
        .collect();
    write_manifest(state_dir, set_name, now, &entries, &[]);
}

// ─── Negative control: no suffix when nothing is stale, never or failing ───

/// R21's own Test Expectations line: "Assert … its absence when no set is
/// stale or never." No `S-AGE-*` row names this directly, so it is named
/// descriptively. Both declared sets fresh (every declared source fetched
/// 1 day ago); `drift`'s reason=drift line must end with the PLAIN R4
/// rule-5 template and carry none of R21's suffix vocabulary at all.
///
/// ⚠ This test is expected to be GREEN in the red phase, not red: with no
/// suffix builder wired in at all, the line naturally ends with the plain
/// R4 template today. It is a negative control, not a defect in this
/// suite — without it, an implementation that unconditionally appends a
/// suffix to every `drift` line would pass every OTHER test in this file.
#[test]
fn drift_line_carries_no_suffix_when_every_declared_set_is_fresh() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();
    write_all_fresh(&sources, &fx.state_dir, "claude-code", now, 1);
    write_all_fresh(&sources, &fx.state_dir, "model-pricing", now, 1);

    let (_, notice) = run_drift(&fx, &claude_bin);
    assert_eq!(reason_of(&notice), "drift");
    let line = line_of(&notice);
    assert!(
        line.ends_with("Run: puck upstream delta ; then: puck upstream ack 2.1.274"),
        "with every declared set fresh, the line must end with R4 rule 5's plain template and \
         carry no suffix at all: {line}"
    );
    assert!(
        !line.contains("docs stale") && !line.contains("docs failing") && !line.contains("never"),
        "no suffix vocabulary must appear when nothing is stale, never or failing: {line}"
    );
}

// ─── S-AGE-1 ───

/// R21, S-AGE-1: Fixture A — `claude-code` fresh (every declared source
/// fetched 1 day ago), `model-pricing` uniformly stale (every declared
/// source fetched 40 days ago). `drift`'s reason=drift terminal line must
/// end with T11's own quoted suffix, verbatim.
#[test]
fn s_age_1() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();
    write_all_fresh(&sources, &fx.state_dir, "claude-code", now, 1);
    write_all_fresh(&sources, &fx.state_dir, "model-pricing", now, 40);

    let (_, notice) = run_drift(&fx, &claude_bin);
    assert_eq!(reason_of(&notice), "drift");
    let line = line_of(&notice);
    assert!(
        line.ends_with("; docs stale: model-pricing 40 days - run: puck upstream docs"),
        "the drift line must end with R21's suffix, verbatim: {line}"
    );
}

// ─── S-AGE-2 ───

/// R21, S-AGE-2: Fixture B — within-set spread. `model-pricing`'s
/// declared sources are NOT uniform: one fetched 40 days ago, the rest 1
/// day ago. R21 keys age on `now - min(fetched)` — the MINIMUM TIMESTAMP
/// is the OLDEST (least recent) fetch, so one stale source drags the
/// WHOLE set's reported age to 40 days even though most of it is fresh.
/// `claude-code` stays fresh throughout so it never appears in the
/// suffix, isolating the assertion to the one property under test.
#[test]
fn s_age_2() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();
    write_all_fresh(&sources, &fx.state_dir, "claude-code", now, 1);

    let mp_urls = declared_urls(&sources, "model-pricing");
    assert!(
        mp_urls.len() >= 2,
        "model-pricing must declare at least two sources for a within-set spread fixture, \
         declared: {mp_urls:?}"
    );
    let entries: Vec<(String, String, Option<i64>)> = mp_urls
        .iter()
        .enumerate()
        .map(|(i, (url, file))| (url.clone(), file.clone(), Some(if i == 0 { 40 } else { 1 })))
        .collect();
    write_manifest(&fx.state_dir, "model-pricing", now, &entries, &[]);

    let (_, notice) = run_drift(&fx, &claude_bin);
    let line = line_of(&notice);
    assert!(
        line.ends_with("; docs stale: model-pricing 40 days - run: puck upstream docs"),
        "the set's WORST (stalest) source must set its reported age, never the freshest: {line}"
    );
}

// ─── S-AGE-3 ───

/// R21, S-AGE-3: Fixture E — neither declared set has ever had a `docs`
/// run (`<state>/docs/` is never created). Both must read `never`
/// (R21: "a set is never when its manifest is absent…"), and neither is
/// `failing` — R21's failing clause fires only "while the manifest
/// exists", and here neither one does.
#[test]
fn s_age_3() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");
    // No manifest written for either set at all.

    let (_, notice) = run_drift(&fx, &claude_bin);
    let line = line_of(&notice);
    assert!(line.contains("model-pricing never"), "{line}");
    assert!(line.contains("claude-code never"), "{line}");
    assert!(
        !line.contains("failing"),
        "an unattempted set is never, not failing (R21: the failing clause requires the \
         manifest to exist): {line}"
    );
    assert!(line.ends_with(" - run: puck upstream docs"), "{line}");
}

// ─── S-AGE-4 ───

/// R21, S-AGE-4: Fixture C — every one of `model-pricing`'s declared
/// sources succeeded 40 days ago (so each carries a `fetched`) and every
/// one is ALSO listed in THIS run's `not_found` (a source can have a
/// `fetched` from its last success and still be currently failing, R18).
/// `run_at` is today — exactly what R27(b)'s control would misread as
/// "fresh" if age were computed from it instead of the per-source
/// `fetched` values.
#[test]
fn s_age_4() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();
    write_all_fresh(&sources, &fx.state_dir, "claude-code", now, 1);

    let mp_urls = declared_urls(&sources, "model-pricing");
    let entries: Vec<(String, String, Option<i64>)> = mp_urls
        .iter()
        .map(|(url, file)| (url.clone(), file.clone(), Some(40)))
        .collect();
    let not_found: Vec<&str> = mp_urls.iter().map(|(url, _)| url.as_str()).collect();
    write_manifest(&fx.state_dir, "model-pricing", now, &entries, &not_found);

    let (_, notice) = run_drift(&fx, &claude_bin);
    let line = line_of(&notice);
    let expected_suffix = format!(
        "; docs stale: model-pricing 40 days; docs failing: model-pricing {} source(s) - fix \
         the sources list and deploy - run: puck upstream docs",
        mp_urls.len()
    );
    assert!(
        line.ends_with(&expected_suffix),
        "expected the line to end with {expected_suffix:?}, got: {line}"
    );
}

// ─── S-AGE-5 ───

/// R21, S-AGE-5: Fixture A drives the three assertions this one scenario
/// row bundles — (1) `drift`'s reason=drift line ends with the suffix and
/// stays inside R3's charset; (2) `drift`'s reason=up-to-date line, same
/// manifests, carries neither a `systemMessage` key nor any suffix text
/// (R21: "never to up-to-date or downgrade"); (3) `delta` prints
/// `docs cache: docs stale: model-pricing 40 days - run: puck upstream docs`
/// on the same manifests, and `docs cache: fresh` once `model-pricing` is
/// fresh too.
#[test]
fn s_age_5() {
    let fx = Fixture::new();
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();
    write_all_fresh(&sources, &fx.state_dir, "claude-code", now, 1);
    write_all_fresh(&sources, &fx.state_dir, "model-pricing", now, 40);

    // (1) reason=drift.
    fx.stamp("2.1.272");
    let (stdout_len, notice) = run_drift(&fx, &claude_bin);
    assert_eq!(reason_of(&notice), "drift");
    let line = line_of(&notice);
    assert!(
        line.ends_with("; docs stale: model-pricing 40 days - run: puck upstream docs"),
        "{line}"
    );
    assert!(
        line.len() <= 512,
        "line must stay <= 512 bytes with the suffix appended, was {}: {line}",
        line.len()
    );
    assert!(
        stdout_len < 1024,
        "stdout must stay < 1024 bytes, was {stdout_len}"
    );
    assert!(
        line.bytes().all(|b| b.is_ascii_alphanumeric()
            || matches!(
                b,
                b' ' | b'.'
                    | b':'
                    | b','
                    | b';'
                    | b'='
                    | b'('
                    | b')'
                    | b'<'
                    | b'>'
                    | b'/'
                    | b'_'
                    | b'~'
                    | b'-'
            )),
        "the composed line (reason + suffix) must stay inside R3's charset — an em dash in the \
         suffix would fail this: {line}"
    );

    // (2) reason=up-to-date, same manifests.
    fx.stamp("2.1.274");
    let (_, notice) = run_drift(&fx, &claude_bin);
    assert_eq!(reason_of(&notice), "up-to-date");
    assert!(
        notice.get("systemMessage").is_none(),
        "up-to-date must never reach the terminal, suffix or not: {notice}"
    );
    let line = line_of(&notice);
    assert!(
        !line.contains("docs stale")
            && !line.contains("docs failing")
            && !line.contains("puck upstream docs"),
        "R21: the suffix rides ONLY on a line R3 already sends to the terminal — up-to-date \
         never gets one: {line}"
    );

    // (3) `delta`'s `docs cache:` line.
    let stdout = run_delta(&fx, "2.1.272", "2.1.274");
    assert!(
        stdout.contains("docs cache: docs stale: model-pricing 40 days - run: puck upstream docs"),
        "{stdout}"
    );

    write_all_fresh(&sources, &fx.state_dir, "model-pricing", now, 1);
    let stdout = run_delta(&fx, "2.1.272", "2.1.274");
    assert!(stdout.contains("docs cache: fresh"), "{stdout}");
}

// ─── S-AGE-8 ───

/// R21, S-AGE-8: Fixture D — every one of `model-pricing`'s declared
/// sources is entirely ABSENT from `sources` (the manifest exists, but
/// carries no entry for any of them) and none is in `not_found` — the
/// shape a source that has never once succeeded actually has in a real
/// manifest (per the dispatch's own inherited fact: the writer never
/// produces a "present but null `fetched`" entry — an entry exists only
/// once a source has succeeded — so this is hand-authored rather than
/// produced through a `docs` run). No declared source has a `fetched` ->
/// `never`; every declared source is absent from `sources` while the
/// manifest exists -> `failing`.
#[test]
fn s_age_8() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();
    write_all_fresh(&sources, &fx.state_dir, "claude-code", now, 1);

    let mp_urls = declared_urls(&sources, "model-pricing");
    let entries: Vec<(String, String, Option<i64>)> = mp_urls
        .iter()
        .map(|(url, file)| (url.clone(), file.clone(), None))
        .collect();
    write_manifest(&fx.state_dir, "model-pricing", now, &entries, &[]);

    let (_, notice) = run_drift(&fx, &claude_bin);
    let line = line_of(&notice);
    assert!(line.contains("model-pricing never"), "{line}");
    assert!(
        line.contains(&format!(
            "docs failing: model-pricing {} source(s)",
            mp_urls.len()
        )),
        "{line}"
    );
}

// ─── R3 + R21 combined length (T11's own acceptance item 8; F-5) ───

/// No S-ID names this row — it is the plan's own cross-cutting acceptance
/// criterion (T11 item 8), not a §5 scenario, so it is named
/// descriptively (matching `upstream_test.rs`'s own convention for spec
/// text §5 gives no S-ID for). Worst case constructed: BOTH declared sets
/// read `40 days` — a longer token than `never` (7 bytes versus 5), so
/// this is the actual longest stale-list rendering the two real sets can
/// produce — and `claude-code` (the set with far more declared sources)
/// is ALSO `failing` in full. `model-pricing` is left `40 days`-but-not-
/// failing to avoid the unspecified multi-failing-set join format (see
/// this file's header finding) while still exercising the true
/// worst-case length: two stale entries plus one full failing clause.
#[test]
fn drift_line_with_suffix_stays_under_r3_bound_on_the_worst_case() {
    let fx = Fixture::new();
    fx.stamp("2.1.272");
    fx.write_changelog("## 2.1.274\n\n- a\n\n## 2.1.273\n\n- b\n");
    let claude_bin = claude_bin_reporting(fx.other_dir(), "2.1.274");

    let sources = compiled_sources();
    let now = Utc::now();

    let cc_urls = declared_urls(&sources, "claude-code");
    let cc_entries: Vec<(String, String, Option<i64>)> = cc_urls
        .iter()
        .map(|(url, file)| (url.clone(), file.clone(), Some(40)))
        .collect();
    let cc_not_found: Vec<&str> = cc_urls.iter().map(|(url, _)| url.as_str()).collect();
    write_manifest(
        &fx.state_dir,
        "claude-code",
        now,
        &cc_entries,
        &cc_not_found,
    );
    write_all_fresh(&sources, &fx.state_dir, "model-pricing", now, 40);

    let (stdout_len, notice) = run_drift(&fx, &claude_bin);
    let line = line_of(&notice);
    assert!(line.contains("claude-code 40 days"), "{line}");
    assert!(line.contains("model-pricing 40 days"), "{line}");
    assert!(
        line.contains(&format!(
            "docs failing: claude-code {} source(s)",
            cc_urls.len()
        )),
        "{line}"
    );
    assert!(
        line.len() <= 512,
        "the worst-case reason+suffix combination must stay <= 512 bytes, was {}: {line}",
        line.len()
    );
    assert!(
        stdout_len < 1024,
        "stdout must stay < 1024 bytes, was {stdout_len}"
    );
}
