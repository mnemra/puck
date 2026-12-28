#![expect(
    clippy::unwrap_used,
    reason = "test fixtures and doubles; a broken fixture should panic, not propagate — matches \
              cmd/puck/tests/upstream_test.rs's own file-level suppression, needed because \
              clippy's test-code carve-out (clippy.toml's allow-unwrap-in-tests) only recognises \
              code lexically inside a #[test] function, not a trait-impl method (InstantlyElapsedClock::now) \
              a test calls into"
)]

//! Spec-derived acceptance suite for R17's five fetch-classification
//! rules (`docs/specs/2026-09-17-upstream-drift.md`), scoped to
//! the upstream drift plan T8 — the classification
//! half T8 owns (redirect / http-status / timeout / size-exceeded /
//! body-html). The persistence half of the same rule (a failed source
//! leaves the cached file byte-identical, does not advance `fetched`, and
//! is listed in `not_found`) is T9's per the plan's CC-7 and is not
//! attempted here — nothing under `<state>/docs/` exists to check yet.
//!
//! `libs/upstream-core/fetch.rs`'s own module doc names this suite by
//! description: "The spec-derived acceptance suite for R17 (S-FETCH-1..6)
//! is a separate context's to author (D6) against `classify` and
//! `fetch_bounded` directly." This file is that context.
//!
//! Every S-ID this file binds is landed already (`#3336` T8 run 1 —
//! `Fetcher`, `RawResponse`, `classify`, `fetch_bounded`, `Clock`,
//! `FetchError`), so every test below is expected to compile and pass. A
//! failure here is a genuine finding against landed work, not a red-phase
//! gap — see the dispatch's own framing.
//!
//! Sanctioned reads for this file: `libs/upstream-core/fetch.rs` in full
//! (signatures and the module's own inline sanity tests, which this suite
//! deliberately duplicates in spirit — the inline tests are the
//! implementer's self-check; this file is the independent, spec-anchored
//! acceptance record R26 requires).

use std::io::{Cursor, Read as _};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use upstream_core::fetch::{
    Clock, FETCH_TIMEOUT, FetchError, Fetcher, RawResponse, classify, fetch_bounded,
};

fn ok_response(status: u16, body: &[u8]) -> RawResponse {
    RawResponse {
        status,
        location: None,
        content_type: Some("text/markdown".to_string()),
        body: Box::new(Cursor::new(body.to_vec())),
    }
}

/// R17, S-FETCH-1: a 301 with a `Location` header classifies as
/// `FetchError::Redirect`, naming the status and the location, with
/// `reason_id()` returning §6.5's `redirect`.
#[test]
fn s_fetch_1() {
    let response = RawResponse {
        status: 301,
        location: Some("https://elsewhere.example/".to_string()),
        content_type: None,
        body: Box::new(std::io::empty()),
    };
    let err = classify(response).unwrap_err();
    assert_eq!(
        err,
        FetchError::Redirect {
            status: 301,
            location: Some("https://elsewhere.example/".to_string()),
        }
    );
    assert_eq!(err.reason_id(), "redirect");
}

/// R17, S-FETCH-2: a 200 response whose body, left-trimmed and
/// lower-cased, starts with `<html` classifies as `FetchError::BodyHtml`.
#[test]
fn s_fetch_2() {
    let err = classify(ok_response(200, b"  <HTML><body>Moved</body>")).unwrap_err();
    assert_eq!(err, FetchError::BodyHtml);
    assert_eq!(err.reason_id(), "body-html");
}

/// R17, S-FETCH-3: a 200 response whose body exceeds the 4 MiB cap
/// classifies as `FetchError::SizeExceeded`. "Nothing written" is T9's
/// persistence half (CC-7, no cache directory exists to check under
/// T8); this test only checks that streaming stops and the reason is
/// reported.
#[test]
fn s_fetch_3() {
    let five_mib = 5 * 1024 * 1024;
    let oversized = std::io::repeat(b'a').take(five_mib);
    let response = RawResponse {
        status: 200,
        location: None,
        content_type: Some("text/markdown".to_string()),
        body: Box::new(oversized),
    };
    let err = classify(response).unwrap_err();
    assert_eq!(err, FetchError::SizeExceeded);
    assert_eq!(err.reason_id(), "size-exceeded");
}

/// R17, S-FETCH-4: a 404 classifies as `FetchError::HttpStatus`.
#[test]
fn s_fetch_4() {
    let err = classify(ok_response(404, b"")).unwrap_err();
    assert_eq!(err, FetchError::HttpStatus { status: 404 });
    assert_eq!(err.reason_id(), "http-status");
}

/// A `Fetcher` whose `fetch` never returns — S-FETCH-6's own fixture. Its
/// background thread parks forever and `fetch_bounded` never joins it,
/// per that function's own documented contract.
struct NeverResponds;

impl Fetcher for NeverResponds {
    fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
        loop {
            std::thread::park();
        }
    }
}

/// A `Clock` whose second and later call already reports the bound
/// elapsed, so `fetch_bounded`'s 30s bound is proven without this test
/// waiting for it — S-FETCH-6's own property.
struct InstantlyElapsedClock {
    start: Instant,
    calls: Mutex<u32>,
}

impl InstantlyElapsedClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            calls: Mutex::new(0),
        }
    }
}

impl Clock for InstantlyElapsedClock {
    fn now(&self) -> Instant {
        let mut calls = self.calls.lock().unwrap();
        *calls += 1;
        if *calls <= 1 {
            self.start
        } else {
            self.start + Duration::from_secs(3600)
        }
    }
}

/// R17, S-FETCH-6: a fetcher that never responds, bounded by an injected
/// `Clock` past `FETCH_TIMEOUT`, produces `FetchError::Timeout` without
/// this test waiting for the real 30s bound.
#[test]
fn s_fetch_6() {
    let clock = InstantlyElapsedClock::new();
    let start = Instant::now();
    let result = fetch_bounded(
        Arc::new(NeverResponds),
        "https://example.com/never",
        &clock,
        FETCH_TIMEOUT,
    );
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "must not actually wait for the 30s bound, took {:?}",
        start.elapsed()
    );
    let err = result.unwrap_err();
    assert_eq!(err, FetchError::Timeout);
    assert_eq!(err.reason_id(), "timeout");
}
