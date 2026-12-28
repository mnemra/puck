//! `#3336` R17/R25: the network boundary `puck upstream docs` fetches
//! through.
//!
//! # The seam sits BELOW classification, not above it
//!
//! [`Fetcher::fetch`] returns a [`RawResponse`] — a status code, an
//! optional `Location` header, an optional `Content-Type` header, and the
//! body as an unread [`Read`] — with no judgment about whether that
//! response is acceptable. [`classify`]
//! is the one function that applies every R17 rule to a [`RawResponse`]
//! and produces either the body bytes or the matching [`FetchError`];
//! it is shared by the real transport and every test double alike, so a
//! double can express any of R17's response-shaped scenarios
//! directly — a 301 with a `Location` header, a 200 with a disallowed
//! `Content-Type`, a 200 with an HTML-shaped body, a 200 with an oversized
//! body, a 404 — by constructing the
//! `RawResponse` the spec's own fixture describes, rather than only
//! being able to hand back an already-classified error. The earlier
//! shape of this module (`fetch` returning `Result<Vec<u8>, FetchError>`
//! directly) put classification INSIDE the seam, where only the `ureq`
//! implementation could ever exercise it — these four rules are this
//! task's security value, and a control only exercised against the live
//! network is a control that will not be exercised. (Correction from
//! Puck, after `#3336` T8 run 1 landed with the wrong shape.)
//!
//! The fifth rule, the 30 s bound, cannot be expressed as a property of
//! a `RawResponse` — a timeout is the ABSENCE of a response, not a
//! judgment about one. [`fetch_bounded`] enforces it separately, over a
//! [`Clock`] rather than the real wall clock directly, so a
//! never-responding double (S-FETCH-6) yields `FetchError::Timeout`
//! deterministically instead of by waiting out the real 30 s.
//!
//! # `fetch` never reached a server is a THIRD outcome, not a `RawResponse`
//!
//! [`Fetcher::fetch`] returns `Result<RawResponse, String>`, not a bare
//! `RawResponse` — a DNS failure, a refused or reset connection, or a
//! failed TLS handshake never obtains a response at all, so there is no
//! status code or body to hand `classify`. The `Err` side carries the
//! transport's own message, unsanitized (R17's byte-filter and 200-byte
//! cut are the caller's job when it builds the printed `error=` line, not
//! this type's). [`classify`] additionally treats a body-read error that
//! happens *after* a response was obtained — the stream breaking mid-read
//! — the same way: both collapse onto [`FetchError::Transport`] (revision
//! 5, Gap A). Correction from Puck, `#3336` T8 green phase: the run-1
//! shape folded a mid-stream read error into an early EOF (see the old
//! doc comment on [`classify`], preserved in git history) — a truncated
//! download would have been written to the cache and stamped `fetched` as
//! a success. `FetchError::Timeout` stays reserved for the 30 s bound
//! elapsing in [`fetch_bounded`]; the same reasoning is why that
//! function's channel-disconnected branch (only reachable if the fetch
//! thread panics) is `Transport`, not `Timeout` — a panic is not a bound
//! that elapsed.
//!
//! # Scope
//!
//! The trait, [`RawResponse`], [`classify`], [`Clock`]/[`SystemClock`],
//! [`fetch_bounded`], the closed §6.5 outcome vocabulary [`FetchError`]
//! names, [`CountingFetcher`] — a decorator any [`Fetcher`], real or a
//! test double, can be wrapped in to record how many times it was called
//! — and [`UreqFetcher`], the production transport (`#3336` T8 green
//! phase): `ureq` configured to never follow a redirect and to never turn
//! a non-2xx status into an `Err` on its own, so every status and every
//! `Location` header reaches [`classify`] unfiltered. It carries no
//! classification logic of its own — a rule duplicated into it would be
//! the one rule nothing tests.

use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// R17's 4 MiB streaming cap ("stop reading ... once 4 MiB have been
/// received").
const SIZE_CAP_BYTES: usize = 4 * 1024 * 1024;
/// R17's HTML-sniff window ("the first 512 bytes, left-trimmed and
/// lower-cased").
const HTML_SNIFF_LEN: usize = 512;
/// R17/`#3654`, revision 8: the only two media types a fetched body may
/// declare, matched on the `Content-Type` header value's part before the
/// first `;`, trimmed and lower-cased. A compiled constant, changed only
/// by a code change — the same shape [`crate::allowlist::ALLOWED_URL_PREFIXES`]
/// (R16) gives the prefix list.
const ALLOWED_CONTENT_TYPES: [&str; 2] = ["text/markdown", "text/plain"];
/// Read chunk size for streaming the body in [`classify`] — small enough
/// that the size cap is enforced promptly past 4 MiB rather than after
/// one large over-read, arbitrary otherwise.
const READ_CHUNK_LEN: usize = 8192;

/// R17's wall-clock bound on a whole fetch attempt.
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
/// How often [`fetch_bounded`] polls for the background fetch to finish
/// while under the deadline — mirrors `version_probe::POLL_INTERVAL`;
/// irrelevant to how fast a test can prove the bound fires (see
/// [`fetch_bounded`]'s own doc).
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// R17's six failure reasons, closed by §6.5. A successful fetch is the
/// `Ok(Vec<u8>)` side of [`classify`]'s `Result`; this is only the `Err`
/// side.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    /// Any 3xx response. `status` is the code R15's `http=<code>` line
    /// prints; `location` is the `Location` header value, when the
    /// response carried one, so the caller can name its host (R17).
    #[error("http {status}: redirect (location: {location:?})")]
    Redirect {
        status: u16,
        location: Option<String>,
    },
    /// Any status other than 200 that is not itself a 3xx.
    #[error("http {status}")]
    HttpStatus { status: u16 },
    /// No response within [`FETCH_TIMEOUT`]. Produced by [`fetch_bounded`]
    /// alone — [`classify`] never returns this variant, since by the
    /// time a `RawResponse` exists, a response was already obtained.
    #[error("request timed out")]
    Timeout,
    /// More than [`SIZE_CAP_BYTES`] were read before the response
    /// completed.
    #[error("response exceeded the 4 MiB size cap")]
    SizeExceeded,
    /// The first [`HTML_SNIFF_LEN`] bytes, left-trimmed and lower-cased,
    /// start with `<html` or `<!doctype`.
    #[error("response body is HTML-shaped")]
    BodyHtml,
    /// R17/`#3654`, revision 8: a 200 whose `Content-Type` header — the
    /// part before the first `;`, trimmed and lower-cased — is not
    /// exactly one of [`ALLOWED_CONTENT_TYPES`]. Checked BEFORE any body
    /// byte is read, so this is produced whether or not the body would
    /// also have failed the [`Self::BodyHtml`] sniff; the sniff stays as
    /// a second layer beneath this one (`P-SecurityLayered`), for a
    /// server that mislabels HTML as text. `value` is the raw header
    /// value, unsanitized (the caller renders R17's `error=` line by
    /// applying the byte filter and the 200-byte cut itself, the same as
    /// [`Self::Transport`]'s `detail`); `None` when the response carried
    /// no `Content-Type` header at all — control-integrity CI1, an
    /// inability to evaluate is a deny.
    #[error("content type not allowed: {value:?}")]
    ContentType { value: Option<String> },
    /// The fetch never reached a server at all (DNS, a refused or reset
    /// connection, a failed TLS handshake — [`Fetcher::fetch`]'s `Err`
    /// side), or a response's body stream broke after the status was
    /// already received ([`classify`]'s own read loop). `detail` is the
    /// transport's message, unsanitized — the caller renders R17's
    /// `error=` line by applying the byte filter and the 200-byte cut
    /// itself (revision 5, Gap A).
    #[error("transport failure: {detail}")]
    Transport { detail: String },
}

impl FetchError {
    /// §6.5's reason id. R17's closed vocabulary names one for every
    /// variant here.
    #[must_use]
    pub fn reason_id(&self) -> &'static str {
        match self {
            Self::Redirect { .. } => "redirect",
            Self::HttpStatus { .. } => "http-status",
            Self::Timeout => "timeout",
            Self::SizeExceeded => "size-exceeded",
            Self::BodyHtml => "body-html",
            Self::ContentType { .. } => "content-type",
            Self::Transport { .. } => "transport",
        }
    }
}

/// What a fetch attempt that reached a server produces — no judgment
/// about whether it is acceptable. `body` is unread: [`classify`] is
/// what streams it, so a double never has to materialize (or even hold
/// in memory) more than the bytes a test actually wants to hand over.
pub struct RawResponse {
    pub status: u16,
    /// The `Location` header, when the response carried one — read
    /// regardless of `status`, since R17 wants it named only for a 3xx,
    /// which [`classify`] decides.
    pub location: Option<String>,
    /// The `Content-Type` header, when the response carried one — read
    /// regardless of `status`, the same as `location`; [`classify`]
    /// checks it only on the 200 path (`#3654`, revision 8), before any
    /// body byte is read.
    pub content_type: Option<String>,
    pub body: Box<dyn Read + Send>,
}

/// The network boundary a `docs` run fetches through. `Send + Sync` so
/// an `Arc<dyn Fetcher>` can be shared into the background thread
/// [`fetch_bounded`] spawns per call. Injected (F21: "the fetcher
/// injected at the CLI or constructor boundary — an ordinary option with
/// a default, never a test-only environment seam") rather than
/// constructed ambiently, so every caller — production or a test — can
/// substitute a controllable implementation.
pub trait Fetcher: Send + Sync {
    /// Attempts to reach `url`. `Ok` once a response — any status — was
    /// obtained; `Err` carries the transport's own message when one never
    /// was (DNS, a refused or reset connection, a failed TLS handshake —
    /// R17, revision 5 Gap A). A fetch that never *completes at all* is
    /// [`fetch_bounded`]'s concern, not this method's.
    fn fetch(&self, url: &str) -> Result<RawResponse, String>;
}

/// R17: applies every classification rule to an already-obtained
/// `response` — 3xx is [`FetchError::Redirect`]; any other non-200 is
/// [`FetchError::HttpStatus`]; for a 200, the `Content-Type` header is
/// checked against [`ALLOWED_CONTENT_TYPES`] BEFORE any body byte is read
/// (`#3654`, revision 8) — a disallowed or absent type is
/// [`FetchError::ContentType`] and the body reader is never touched; only
/// past that check is the body streamed in [`READ_CHUNK_LEN`] chunks,
/// sniffed for an HTML shape as soon as [`HTML_SNIFF_LEN`] bytes are
/// available (or at EOF, if fewer) — a second layer beneath the
/// content-type allowlist, for a server that mislabels HTML as an
/// allowed type — and
/// capped at [`SIZE_CAP_BYTES`] — stops reading and returns
/// [`FetchError::SizeExceeded`] the moment the cap is crossed, never
/// buffering the whole oversized body first. This is the one place
/// either side of the [`Fetcher`] seam has any classification logic —
/// the real transport and every test double are classified identically.
///
/// A body read error mid-stream is [`FetchError::Transport`] — the
/// stream broke after the status arrived, so whatever bytes were read so
/// far are discarded rather than classified as if they were the whole
/// body (revision 5, Gap A corrects the run-1 shape here, which treated
/// this as an early EOF and would have let a truncated download be
/// written to the cache and stamped `fetched` as a success).
pub fn classify(mut response: RawResponse) -> Result<Vec<u8>, FetchError> {
    if (300..400).contains(&response.status) {
        return Err(FetchError::Redirect {
            status: response.status,
            location: response.location,
        });
    }
    if response.status != 200 {
        return Err(FetchError::HttpStatus {
            status: response.status,
        });
    }
    if !is_allowed_content_type(response.content_type.as_deref()) {
        return Err(FetchError::ContentType {
            value: response.content_type,
        });
    }

    let mut buf = Vec::new();
    let mut chunk = [0_u8; READ_CHUNK_LEN];
    let mut sniffed = false;
    loop {
        let read = match response.body.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(source) => {
                return Err(FetchError::Transport {
                    detail: source.to_string(),
                });
            }
        };
        buf.extend_from_slice(chunk.get(..read).unwrap_or_default());

        if !sniffed && buf.len() >= HTML_SNIFF_LEN {
            sniffed = true;
            if is_html_shaped(&buf) {
                return Err(FetchError::BodyHtml);
            }
        }
        if buf.len() > SIZE_CAP_BYTES {
            return Err(FetchError::SizeExceeded);
        }
    }
    if !sniffed && is_html_shaped(&buf) {
        return Err(FetchError::BodyHtml);
    }
    Ok(buf)
}

/// R17/`#3654`, revision 8: `header_value` is allowed when it is present
/// and, once its part before the first `;` is trimmed of ASCII
/// whitespace and lower-cased, matches exactly one of
/// [`ALLOWED_CONTENT_TYPES`]. A missing header and an empty value both
/// fail — control-integrity CI1, an inability to evaluate is a deny.
fn is_allowed_content_type(header_value: Option<&str>) -> bool {
    let Some(value) = header_value else {
        return false;
    };
    let media_type = value
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    ALLOWED_CONTENT_TYPES.contains(&media_type.as_str())
}

/// R17: "the first 512 bytes, left-trimmed and lower-cased, start with
/// `<html` or `<!doctype`" — checked against exactly the first
/// [`HTML_SNIFF_LEN`] bytes of `buf` (or all of it, if shorter),
/// regardless of how much more `buf` holds by the time this runs.
fn is_html_shaped(buf: &[u8]) -> bool {
    let prefix_len = HTML_SNIFF_LEN.min(buf.len());
    let prefix = buf.get(..prefix_len).unwrap_or_default();
    let lowered = String::from_utf8_lossy(prefix)
        .trim_start()
        .to_ascii_lowercase();
    lowered.starts_with("<html") || lowered.starts_with("<!doctype")
}

/// A source of `Instant`s, injected so [`fetch_bounded`]'s 30 s bound can
/// be proven without waiting for it (S-FETCH-6). Two calls a real clock
/// makes 20 ms apart are 20 ms apart; two calls a test's `Clock` makes
/// can already be 31 s apart on paper.
pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

/// The real wall clock — what every caller outside a test uses.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Runs `fetcher.fetch(url)` on a background thread and [`classify`]s
/// whatever [`RawResponse`] it produces, bounded at `bound` as measured
/// through `clock` — never the real wall clock directly. A response
/// that arrives before the bound is classified normally; a bound that
/// elapses first is [`FetchError::Timeout`], and the still-running fetch
/// thread is deliberately never joined — the same reasoning
/// `version_probe::probe` uses for a hung child: joining would re-impose
/// the wait this function exists to let a test avoid. A production
/// caller passes [`SystemClock`] and [`FETCH_TIMEOUT`] and gets the real
/// 30 s bound; a test can pass a `Clock` whose second call already
/// reports elapsed time past `bound`, so a never-responding double
/// (S-FETCH-6) returns `Timeout` on this function's very first check,
/// with no real sleep at all.
pub fn fetch_bounded(
    fetcher: Arc<dyn Fetcher>,
    url: &str,
    clock: &dyn Clock,
    bound: Duration,
) -> Result<Vec<u8>, FetchError> {
    let url = url.to_string();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let outcome = fetcher.fetch(&url);
        drop(tx.send(outcome));
    });

    let start = clock.now();
    loop {
        match rx.try_recv() {
            Ok(Ok(response)) => return classify(response),
            Ok(Err(detail)) => return Err(FetchError::Transport { detail }),
            // The channel disconnects with no value only if the spawned
            // fetch thread panicked before sending one — never because
            // the 30 s bound elapsed, which the check below covers on its
            // own. Reporting THIS as `Timeout` would claim a bound that
            // never elapsed (revision 5, Gap A's own reasoning for why
            // `transport` is not folded into `timeout`), so a panicked
            // fetch thread is `Transport` instead.
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(FetchError::Transport {
                    detail: "the fetch thread ended without producing a response (panicked)"
                        .to_string(),
                });
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if clock.now().saturating_duration_since(start) >= bound {
            return Err(FetchError::Timeout);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Wraps any [`Fetcher`] and counts how many times [`Fetcher::fetch`]
/// was called through it — the mechanism every `#3336` test that must
/// prove a path fetches nothing uses (R6 S-SRC-5; R13 S-CFG-4; R16
/// S-URL-1): construct one over a double, run the code under test, and
/// read [`CountingFetcher::call_count`].
pub struct CountingFetcher<F> {
    inner: F,
    calls: AtomicUsize,
}

impl<F> CountingFetcher<F> {
    /// Wraps `inner`, starting its call count at zero.
    pub fn new(inner: F) -> Self {
        Self {
            inner,
            calls: AtomicUsize::new(0),
        }
    }

    /// How many times [`Fetcher::fetch`] has been called on this
    /// instance so far.
    #[must_use]
    pub fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl<F: Fetcher> Fetcher for CountingFetcher<F> {
    fn fetch(&self, url: &str) -> Result<RawResponse, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.fetch(url)
    }
}

/// R17/F9: the production transport. `ureq`, configured so `classify`
/// alone decides what a response means:
///
/// - `max_redirects(0)` — a 3xx is always returned as-is, never silently
///   followed, so it always reaches [`classify`] as a `RawResponse`.
///   (Security review finding 3: nothing previously asserted this
///   configuration landed — see [`ureq_config_matches_r17`].)
/// - `http_status_as_error(false)` — `ureq`'s own default turns a 4xx/5xx
///   into an `Err` before this code ever sees it; disabled so every
///   status, not only the ones `ureq` didn't already reject, reaches
///   [`classify`].
/// - `TlsConfig::builder().root_certs(RootCerts::PlatformVerifier)` — F9's
///   "certificate verification uses the operating system's root store".
///   `ureq`'s own default (`RootCerts::WebPki`) would panic on the first
///   HTTPS request under this workspace's feature set, which deliberately
///   does not enable `rustls-webpki-roots` (root `Cargo.toml`'s own
///   comment on the `ureq` dependency: that feature pulls in the
///   `webpki-roots` crate, a second CDLA-Permissive-2.0 licence F22's
///   ruled `deny.toml` exception does not cover).
/// - `timeout_global(Some(FETCH_TIMEOUT))` — security review finding 1:
///   [`fetch_bounded`]'s own 30 s bound covers only `Fetcher::fetch`
///   itself, which for this transport returns once the STATUS and
///   headers arrive; [`classify`]'s body-read loop then runs on the
///   CALLING thread, outside that bound entirely. `ureq`'s own timeouts
///   default to `None` (measured: a peer completing the body returned in
///   30 ms; a peer sending `200 OK` and then stalling the body was still
///   running at 45 s under a test harness SIGALRM). `timeout_global` is
///   end-to-end per `ureq`'s own doc ("from DNS lookup to finishing
///   reading the response body"), so it bounds the STALLING-BODY case
///   even though the read happens after `fetch` already returned:
///   `Body`'s reader carries the same deadline forward, and a read past
///   it surfaces as a plain `io::Error`, which [`classify`]'s corrected
///   read loop already reports as [`FetchError::Transport`] rather than
///   silent EOF. This also bounds [`fetch_bounded`]'s spawned thread,
///   which is deliberately never joined: without a transport-level
///   timeout that thread could park forever inside a stalled `ureq` call;
///   with one, it always returns within roughly [`FETCH_TIMEOUT`].
///
/// No option here disables certificate verification itself (S-FETCH-5's
/// grep).
pub struct UreqFetcher {
    agent: ureq::Agent,
}

impl UreqFetcher {
    #[must_use]
    pub fn new() -> Self {
        let tls_config = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .tls_config(tls_config)
            .timeout_global(Some(FETCH_TIMEOUT))
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Default for UreqFetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fetcher for UreqFetcher {
    /// Complete mediation (security review finding 2): even though the
    /// only route a URL should ever reach this method through is a
    /// validated `SourcesFile` (R13's construction seal), that seal bars
    /// *construction*, not mutation of an already-validated instance in
    /// place through its own `pub` fields — measured directly: a URL
    /// mutated after `parse` returned reached this method with no error.
    /// Re-checking the allowlist here, at the one place a network call
    /// actually happens, fails closed regardless of how a disallowed URL
    /// got here — a second, independent layer, not a substitute for R13
    /// catching it earlier (`P-SecurityLayered`: layers compose, they
    /// don't substitute). This should never fire on a `SourcesFile`
    /// nothing downstream of `parse` has mutated; if it does, the `Err`
    /// is a config-shaped refusal folded into `transport`; no request is
    /// sent.
    fn fetch(&self, url: &str) -> Result<RawResponse, String> {
        if !crate::allowlist::is_allowed(url) {
            return Err(format!(
                "url rejected by the transport's own allowlist check (should never fire on a \
                 validated SourcesFile): {url}"
            ));
        }
        match self.agent.get(url).call() {
            Ok(response) => {
                let status = response.status().as_u16();
                let location = response.headers().get("location").map(|value| {
                    value
                        .to_str()
                        .map(str::to_string)
                        .unwrap_or_else(|_| String::from_utf8_lossy(value.as_bytes()).into_owned())
                });
                let content_type = response.headers().get("content-type").map(|value| {
                    value
                        .to_str()
                        .map(str::to_string)
                        .unwrap_or_else(|_| String::from_utf8_lossy(value.as_bytes()).into_owned())
                });
                let body = response.into_body().into_reader();
                Ok(RawResponse {
                    status,
                    location,
                    content_type,
                    body: Box::new(body),
                })
            }
            Err(source) => Err(source.to_string()),
        }
    }
}

// The spec-derived acceptance suite for R17 (S-FETCH-1..6) is a separate
// context's to author (D6) against `classify` and `fetch_bounded`
// directly — that's the whole point of moving the seam below
// classification. What follows is a minimal sanity check on this
// module's own mechanics, kept small on purpose so it doesn't shadow
// that suite.
#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Read as _};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::{
        Clock, CountingFetcher, FETCH_TIMEOUT, FetchError, Fetcher, RawResponse, SIZE_CAP_BYTES,
        SystemClock, UreqFetcher, classify, fetch_bounded,
    };

    fn ok_response(body: &[u8]) -> RawResponse {
        RawResponse {
            status: 200,
            location: None,
            content_type: Some("text/markdown".to_string()),
            body: Box::new(Cursor::new(body.to_vec())),
        }
    }

    #[test]
    fn classify_returns_the_body_on_a_plain_200() {
        assert_eq!(classify(ok_response(b"hello")), Ok(b"hello".to_vec()));
    }

    #[test]
    fn classify_reports_a_3xx_as_redirect_naming_the_location() {
        let response = RawResponse {
            status: 301,
            location: Some("https://elsewhere.example/".to_string()),
            content_type: None,
            body: Box::new(std::io::empty()),
        };
        assert_eq!(
            classify(response),
            Err(FetchError::Redirect {
                status: 301,
                location: Some("https://elsewhere.example/".to_string()),
            })
        );
    }

    #[test]
    fn classify_reports_a_non_200_non_3xx_status_as_http_status() {
        let response = RawResponse {
            status: 404,
            location: None,
            content_type: None,
            body: Box::new(std::io::empty()),
        };
        assert_eq!(
            classify(response),
            Err(FetchError::HttpStatus { status: 404 })
        );
    }

    #[test]
    fn classify_reports_an_html_shaped_body_as_body_html() {
        assert_eq!(
            classify(ok_response(b"  <HTML><body>Moved</body>")),
            Err(FetchError::BodyHtml)
        );
    }

    #[test]
    fn classify_stops_and_reports_size_exceeded_past_the_cap() {
        let oversized = std::io::repeat(b'a').take(SIZE_CAP_BYTES as u64 + 1);
        let response = RawResponse {
            status: 200,
            location: None,
            content_type: Some("text/markdown".to_string()),
            body: Box::new(oversized),
        };
        assert_eq!(classify(response), Err(FetchError::SizeExceeded));
    }

    /// A fixed-outcome double, only to exercise `CountingFetcher` and
    /// `fetch_bounded` themselves — not the shape any later slice's
    /// richer test double will need.
    struct AlwaysFails;

    impl Fetcher for AlwaysFails {
        fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
            Ok(RawResponse {
                status: 404,
                location: None,
                content_type: None,
                body: Box::new(std::io::empty()),
            })
        }
    }

    #[test]
    fn counting_fetcher_starts_at_zero_and_counts_every_call() {
        let fetcher = CountingFetcher::new(AlwaysFails);
        assert_eq!(fetcher.call_count(), 0);
        drop(fetcher.fetch("https://example.com/a"));
        drop(fetcher.fetch("https://example.com/b"));
        assert_eq!(fetcher.call_count(), 2);
    }

    #[test]
    fn counting_fetcher_forwards_the_inner_response_through_classify() {
        let fetcher = CountingFetcher::new(AlwaysFails);
        let response = fetcher.fetch("https://example.com/a").unwrap();
        assert_eq!(
            classify(response),
            Err(FetchError::HttpStatus { status: 404 })
        );
    }

    #[test]
    fn reason_ids_match_the_closed_vocabulary() {
        assert_eq!(
            FetchError::Redirect {
                status: 301,
                location: None
            }
            .reason_id(),
            "redirect"
        );
        assert_eq!(
            FetchError::HttpStatus { status: 404 }.reason_id(),
            "http-status"
        );
        assert_eq!(FetchError::Timeout.reason_id(), "timeout");
        assert_eq!(FetchError::SizeExceeded.reason_id(), "size-exceeded");
        assert_eq!(FetchError::BodyHtml.reason_id(), "body-html");
        assert_eq!(
            FetchError::ContentType {
                value: Some("text/html".to_string())
            }
            .reason_id(),
            "content-type"
        );
        assert_eq!(
            FetchError::Transport {
                detail: "dns: no such host".to_string()
            }
            .reason_id(),
            "transport"
        );
    }

    /// A body whose `read` fails mid-stream after handing over some bytes
    /// first — S-FETCH-8's own shape, checked directly against `classify`
    /// here (the full `docs --check` version lives in
    /// `tests/docs_test.rs`). Correction #1 of `#3336` T8's green phase:
    /// this used to be silently treated as an early EOF.
    struct BreaksAfter {
        good: &'static [u8],
        sent_good: bool,
    }

    impl std::io::Read for BreaksAfter {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.sent_good {
                self.sent_good = true;
                let n = self.good.len().min(buf.len());
                buf.get_mut(..n)
                    .unwrap_or_default()
                    .copy_from_slice(self.good.get(..n).unwrap_or_default());
                return Ok(n);
            }
            Err(io::Error::other("connection reset by peer"))
        }
    }

    #[test]
    fn classify_reports_a_mid_stream_read_error_as_transport_not_eof() {
        let response = RawResponse {
            status: 200,
            location: None,
            content_type: Some("text/markdown".to_string()),
            body: Box::new(BreaksAfter {
                good: b"partial",
                sent_good: false,
            }),
        };
        let err = classify(response).unwrap_err();
        assert!(
            matches!(err, FetchError::Transport { .. }),
            "a mid-stream read error must be `transport`, not a truncated success: {err:?}"
        );
        assert_eq!(err.reason_id(), "transport");
    }

    /// A fetcher that never returns — its background thread parks
    /// forever and is never joined, matching `fetch_bounded`'s own
    /// documented contract for a bound that elapses first.
    struct NeverResponds;

    impl Fetcher for NeverResponds {
        fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
            loop {
                std::thread::park();
            }
        }
    }

    /// A `Clock` whose second and later call already reports the bound
    /// elapsed, so [`fetch_bounded`] proves its timeout without this
    /// test waiting for one — S-FETCH-6's own property, demonstrated
    /// against `NeverResponds` rather than a real network double.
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

    #[test]
    fn fetch_bounded_times_out_on_a_never_responding_fetcher_without_waiting() {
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
        assert_eq!(result, Err(FetchError::Timeout));
    }

    #[test]
    fn fetch_bounded_classifies_a_response_that_arrives_before_the_bound() {
        struct Immediate;
        impl Fetcher for Immediate {
            fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
                Ok(RawResponse {
                    status: 200,
                    location: None,
                    content_type: Some("text/markdown".to_string()),
                    body: Box::new(Cursor::new(b"ok".to_vec())),
                })
            }
        }
        let result = fetch_bounded(
            Arc::new(Immediate),
            "https://example.com/ok",
            &SystemClock,
            FETCH_TIMEOUT,
        );
        assert_eq!(result, Ok(b"ok".to_vec()));
    }

    /// A fetcher whose call panics — the spawned thread ends without
    /// sending anything, so `fetch_bounded`'s channel disconnects with no
    /// value. This must be `Transport`, never `Timeout`: the 30 s bound
    /// never elapsed, and reporting it as `Timeout` would claim a bound
    /// that did not (revision 5, Gap A's own reasoning, applied to the
    /// one branch this correction changed). The panic unwinds on the
    /// spawned thread only (Rust's default, `panic = "unwind"` — this
    /// workspace sets no `panic = "abort"` profile) and prints to stderr;
    /// it never reaches this test's own thread, which only observes
    /// `fetch_bounded`'s return value.
    #[test]
    fn fetch_bounded_reports_a_panicked_fetch_thread_as_transport_not_timeout() {
        struct Panics;
        impl Fetcher for Panics {
            #[expect(
                clippy::panic_in_result_fn,
                reason = "the panic IS the fixture — this test exists to prove a panicked \
                          fetch thread is reported as `transport`, not `timeout`"
            )]
            fn fetch(&self, _url: &str) -> Result<RawResponse, String> {
                panic!("this fetcher always panics");
            }
        }
        let result = fetch_bounded(
            Arc::new(Panics),
            "https://example.com/boom",
            &SystemClock,
            FETCH_TIMEOUT,
        );
        assert!(
            matches!(result, Err(FetchError::Transport { .. })),
            "a panicked fetch thread must be `transport`, not `timeout`: {result:?}"
        );
    }

    /// Security review finding 3: `max_redirects(0)` is the entire
    /// redirect containment and nothing tested it — deleting it, the
    /// workspace's own test suite still passes, since every OTHER test
    /// drives `classify`/`fetch_bounded` directly against an injected
    /// double and never touches the real `ureq::Agent` this constructs.
    /// Reads every setting back off the BUILT agent (all four getters are
    /// public; no network call is made) rather than re-asserting the
    /// builder call was written, which a copy-paste refactor could still
    /// silently drop.
    #[test]
    fn ureq_config_matches_r17() {
        let fetcher = UreqFetcher::new();
        let config = fetcher.agent.config();

        assert_eq!(
            config.max_redirects(),
            0,
            "R17: a 3xx must never be silently followed"
        );
        assert!(
            !config.http_status_as_error(),
            "R17: classify, not ureq, must decide what a 4xx/5xx means"
        );
        assert!(
            !config.tls_config().disable_verification(),
            "F9: certificate verification must never be disabled"
        );
        assert!(
            matches!(
                config.tls_config().root_certs(),
                ureq::tls::RootCerts::PlatformVerifier
            ),
            "F9: certificate verification must use the OS root store"
        );
        assert_eq!(
            config.timeouts().global,
            Some(FETCH_TIMEOUT),
            "security review finding 1: the whole call, including the body \
             read classify performs after `fetch` returns, must be bounded \
             at the transport level"
        );
    }
}
