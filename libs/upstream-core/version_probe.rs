//! R2: obtain the live Claude Code version by spawning
//! `<claude_bin> --version` with a bounded wall clock, and parsing the
//! first `MAJOR.MINOR.PATCH` match in its stdout. Every failure mode
//! collapses into one of three outcomes ([`ProbeOutcome`]) so the notice
//! builder (R4 rule 2) never needs a fourth case, and the raw child
//! output never survives past this module — [`ProbeOutcome::Unparseable`]
//! carries no data, so there is nothing for a caller to echo even by
//! accident (R2's "no echo of the output").

use std::fmt;
use std::io::Read as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::version::Version;

/// R2's wall-clock bound on the `--version` child, in production.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// How often `probe` polls the child for exit while under the deadline —
/// short enough that a fast `--version` doesn't wait a poll tick to be
/// noticed, long enough not to spin the CPU.
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Internal-only override for [`PROBE_TIMEOUT`] — undocumented, unset in
/// every real invocation, never a CLI flag or `--help` entry (brain
/// #3717). It exists solely because the acceptance tests in
/// `cmd/puck/tests/upstream_test.rs` drive the BUILT `puck` binary and so
/// cannot construct this module's types directly to inject a bound; the
/// only reachable seam from outside the process is the child's own
/// environment. Measured: `cargo test -p puck --test upstream_test`
/// failed 8 of 70 (then, separately, 4 of 70) with `version-unavailable:
/// ... (timeout)` on a fixture that only ever prints a fixed string, at a
/// machine load average of ~24-40 caused by other, unrelated sessions —
/// not synthetic load added for the purpose of this fix. Inferred, not
/// separately measured: the mechanism is scheduling delay on the
/// fixture's own fork+exec, not slowness in the fixture's own work (it
/// does none) or in `probe`'s polling loop.
///
/// Reaches only the `--version` probe, never the fetcher. R26 bans an
/// environment variable that alters the shipped fetcher; this is the one
/// enumerated exclusion in the acceptance suite's S-HERM-1 check, which
/// still fails on any other name with this prefix (brain #3717).
pub const PROBE_TIMEOUT_OVERRIDE_VAR: &str = "PUCK_UPSTREAM_TEST_PROBE_TIMEOUT_MS";

/// The one shared definition of the bound every test that expects a
/// fixture's own live probe to succeed sets through
/// [`PROBE_TIMEOUT_OVERRIDE_VAR`] (brain #3717): a fixture does no real
/// work, but its fork+exec still has to be scheduled, and under heavy
/// machine load that scheduling can exceed the production 5s. Shared so
/// the suites cannot diverge.
pub const TEST_PROBE_TIMEOUT_MS: &str = "20000";

/// Upper bound on an override, so a typo cannot turn the probe into an
/// unbounded wait (or overflow `Instant` arithmetic).
const MAX_OVERRIDE_MS: u64 = 60_000;

/// The raw override. Debug-assertions builds only: `cargo test` and dev
/// builds read it; every `--release` build (every packaging path) returns
/// `None`, so the shipped binary's bound is always [`PROBE_TIMEOUT`]. The
/// gate pins that this is the only read of the variable (S-HERM-1).
#[cfg(debug_assertions)]
fn override_ms() -> Option<String> {
    std::env::var(PROBE_TIMEOUT_OVERRIDE_VAR).ok()
}

/// Release build: the override does not exist.
#[cfg(not(debug_assertions))]
fn override_ms() -> Option<String> {
    None
}

/// Resolves the bound for a production call site: the debug-only
/// override if valid, else [`PROBE_TIMEOUT`]. Called at the call
/// boundary (`cmd/puck/upstream.rs`) and passed down into [`probe`], which
/// itself reads no environment.
#[must_use]
pub fn probe_timeout() -> Duration {
    resolve_timeout(override_ms().as_deref())
}

/// Pure core of [`probe_timeout`], split out so the unset, zero, garbled
/// and absurd cases are testable without mutating the process
/// environment. Zero and unparseable fall back to [`PROBE_TIMEOUT`];
/// anything above [`MAX_OVERRIDE_MS`] is capped to it.
fn resolve_timeout(override_ms: Option<&str>) -> Duration {
    override_ms
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map(|ms| Duration::from_millis(ms.min(MAX_OVERRIDE_MS)))
        .unwrap_or(PROBE_TIMEOUT)
}

/// R2's three failure-cause words for `version-unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnavailableCause {
    /// The child could not be spawned at all (missing executable, not
    /// executable, ...).
    Spawn,
    /// The child exited with this non-zero (or otherwise abnormal) code.
    Exit(i32),
    /// The child did not exit within [`PROBE_TIMEOUT`] and was killed.
    Timeout,
}

impl fmt::Display for UnavailableCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => write!(f, "spawn"),
            Self::Exit(code) => write!(f, "exit={code}"),
            Self::Timeout => write!(f, "timeout"),
        }
    }
}

/// The outcome of one version probe (R2, R4 rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// The live version, parsed from the child's stdout.
    Live(Version),
    /// The child could not be run to completion; see [`UnavailableCause`].
    Unavailable(UnavailableCause),
    /// The child ran and exited 0, but its stdout held no
    /// `MAJOR.MINOR.PATCH` triple anywhere. Carries nothing — the raw
    /// stdout is dropped here, never propagated (R2's "no echo").
    Unparseable,
}

/// Runs `<claude_bin> --version`, bounded to `timeout` (production passes
/// [`probe_timeout`]), and reads the live version from its stdout.
///
/// Never blocks past the bound: `Command::wait_with_output` would block
/// forever against a hung child, so this polls `try_wait` instead and
/// kills-then-reaps on timeout (S-VER-2 — "exit 0 within 6 s" against a
/// 30 s-sleeping fixture would otherwise hang the whole process).
#[must_use]
pub fn probe(claude_bin: &Path, timeout: Duration) -> ProbeOutcome {
    let mut child = match Command::new(claude_bin)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return ProbeOutcome::Unavailable(UnavailableCause::Spawn),
    };

    let Some(stdout) = child.stdout.take() else {
        return ProbeOutcome::Unavailable(UnavailableCause::Spawn);
    };
    // Drained on a separate thread so a chatty child can't deadlock this
    // process on a full pipe buffer while we're only polling `try_wait`.
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut stdout = stdout;
        drop(stdout.read_to_end(&mut buf));
        buf
    });

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = reader.join().unwrap_or_default();
                return outcome_from(status.code(), &stdout);
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    drop(child.kill());
                    drop(child.wait());
                    // Deliberately NOT joined: if the killed child had
                    // itself spawned a grandchild that inherited the
                    // stdout pipe (a shell fixture running `sleep N`
                    // without redirecting it, say), the write end stays
                    // open — and this thread's `read_to_end` — until
                    // that grandchild exits on its own, which could be
                    // long after the bound this function promises.
                    // Dropping the handle here detaches the thread; it
                    // finishes harmlessly in the background once the
                    // pipe eventually does close.
                    return ProbeOutcome::Unavailable(UnavailableCause::Timeout);
                }
                thread::sleep(POLL_INTERVAL);
            }
            Err(_) => {
                // Same reasoning as the timeout branch above: don't
                // block this call on a reader thread that may be waiting
                // on a pipe a grandchild process still holds open.
                return ProbeOutcome::Unavailable(UnavailableCause::Spawn);
            }
        }
    }
}

fn outcome_from(exit_code: Option<i32>, stdout: &[u8]) -> ProbeOutcome {
    match exit_code {
        Some(0) => {
            let text = String::from_utf8_lossy(stdout);
            Version::find_first(&text).map_or(ProbeOutcome::Unparseable, ProbeOutcome::Live)
        }
        Some(code) => ProbeOutcome::Unavailable(UnavailableCause::Exit(code)),
        // Terminated by a signal, no exit code of its own — still an
        // abnormal exit, bucketed with the numeric-exit cause since R2
        // names no fourth word for it.
        None => ProbeOutcome::Unavailable(UnavailableCause::Exit(-1)),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::{
        MAX_OVERRIDE_MS, PROBE_TIMEOUT, PROBE_TIMEOUT_OVERRIDE_VAR, ProbeOutcome,
        TEST_PROBE_TIMEOUT_MS, UnavailableCause, probe, probe_timeout, resolve_timeout,
    };
    use crate::version::Version;
    use std::time::Duration;

    /// The production bound is 5s when the test-only override is unset —
    /// nothing in THIS binary's own tests sets it (brain #3717's override
    /// is set only by the CLI acceptance tests in `cmd/puck`, a different
    /// process entirely), so this reads the ambient environment rather
    /// than mutating it, which keeps it safe under a parallel runner.
    #[test]
    fn probe_timeout_defaults_to_five_seconds_when_unset() {
        assert!(
            std::env::var(PROBE_TIMEOUT_OVERRIDE_VAR).is_err(),
            "this test's premise (the override is unset) does not hold in this environment"
        );
        assert_eq!(probe_timeout(), PROBE_TIMEOUT);
    }

    /// Release builds ignore the override. Compiled only without
    /// debug-assertions, so the default gate (`cargo test`) never runs it;
    /// run it as `PUCK_UPSTREAM_TEST_PROBE_TIMEOUT_MS=200 cargo test
    /// --release -p upstream-core --lib release_build_ignores_the_override`.
    /// It fails if the `cfg(debug_assertions)` gate on `override_ms` is
    /// removed (measured when added, brain #3717).
    #[cfg(not(debug_assertions))]
    #[test]
    fn release_build_ignores_the_override() {
        assert_eq!(
            std::env::var(PROBE_TIMEOUT_OVERRIDE_VAR).as_deref(),
            Ok("200"),
            "run with the override set to 200, or this test proves nothing"
        );
        assert_eq!(probe_timeout(), PROBE_TIMEOUT);
    }

    /// Production bound is exactly 5s, and an unset or unparseable
    /// override leaves it untouched; a valid one replaces it.
    #[test]
    fn resolve_timeout_is_five_seconds_unless_override_parses() {
        assert_eq!(PROBE_TIMEOUT, std::time::Duration::from_secs(5));
        assert_eq!(resolve_timeout(None), PROBE_TIMEOUT);
        assert_eq!(resolve_timeout(Some("")), PROBE_TIMEOUT);
        assert_eq!(resolve_timeout(Some("abc")), PROBE_TIMEOUT);
        assert_eq!(resolve_timeout(Some("-5")), PROBE_TIMEOUT);
        assert_eq!(resolve_timeout(Some("0")), PROBE_TIMEOUT);
        assert_eq!(
            resolve_timeout(Some("200")),
            std::time::Duration::from_millis(200)
        );
        let cap = Duration::from_millis(MAX_OVERRIDE_MS);
        assert_eq!(resolve_timeout(Some(&u64::MAX.to_string())), cap);
        assert_eq!(
            resolve_timeout(Some(&(MAX_OVERRIDE_MS + 1).to_string())),
            cap
        );
        assert_eq!(resolve_timeout(Some(&MAX_OVERRIDE_MS.to_string())), cap);
    }

    /// The shared test bound ([`TEST_PROBE_TIMEOUT_MS`]) as a `Duration`,
    /// for fixtures that expect the probe to succeed.
    fn generous() -> Duration {
        Duration::from_millis(TEST_PROBE_TIMEOUT_MS.parse().unwrap())
    }

    /// Writes an executable `#!/bin/sh` script at `dir/name` with `body`
    /// as its content.
    fn script(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).unwrap();
        path
    }

    /// R2, S-VER-1: a well-behaved `--version` output yields `Live`.
    #[test]
    fn probe_parses_live_version() {
        let dir = tempfile::tempdir().unwrap();
        let bin = script(dir.path(), "claude", "printf '2.1.274 (Claude Code)\\n'");
        assert_eq!(
            probe(&bin, generous()),
            ProbeOutcome::Live(Version::new(2, 1, 274))
        );
    }

    /// R2, S-VER-3: unparseable output never echoes the raw text — the
    /// outcome variant itself carries no data to echo.
    #[test]
    fn probe_reports_unparseable_on_no_match() {
        let dir = tempfile::tempdir().unwrap();
        let bin = script(dir.path(), "claude", "printf 'banana\\033[31m\\n'");
        assert_eq!(probe(&bin, generous()), ProbeOutcome::Unparseable);
    }

    /// R2, S-VER-4: a nonexistent executable is `Unavailable(Spawn)`.
    #[test]
    fn probe_reports_spawn_failure() {
        let bin = std::path::Path::new("/nonexistent-upstream-core-probe-test");
        assert_eq!(
            probe(bin, generous()),
            ProbeOutcome::Unavailable(UnavailableCause::Spawn)
        );
    }

    /// R2: a nonzero exit is `Unavailable(Exit(n))`.
    #[test]
    fn probe_reports_nonzero_exit() {
        let dir = tempfile::tempdir().unwrap();
        let bin = script(dir.path(), "claude", "exit 7");
        assert_eq!(
            probe(&bin, generous()),
            ProbeOutcome::Unavailable(UnavailableCause::Exit(7))
        );
    }

    /// R2, S-VER-2: a hung child is killed at the bound rather than
    /// blocking `probe` past it. The explicit bound is 1s against a
    /// 30s-sleeping fixture, so the outcome cannot depend on scheduler
    /// load (the child cannot exit first). The elapsed ceiling sits well
    /// under the 5s production default, so a `probe` that ignored its
    /// parameter and used that default would fail here.
    #[test]
    fn probe_times_out_on_a_hung_child() {
        let dir = tempfile::tempdir().unwrap();
        let bin = script(dir.path(), "claude", "sleep 30");
        let start = std::time::Instant::now();
        let outcome = probe(&bin, Duration::from_secs(1));
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "probe must stop at its 1s bound, took {:?}",
            start.elapsed()
        );
        assert_eq!(
            outcome,
            ProbeOutcome::Unavailable(UnavailableCause::Timeout)
        );
    }

    /// `UnavailableCause`'s `Display` renders exactly R2's three words.
    #[test]
    fn unavailable_cause_display_words() {
        assert_eq!(UnavailableCause::Spawn.to_string(), "spawn");
        assert_eq!(UnavailableCause::Exit(7).to_string(), "exit=7");
        assert_eq!(UnavailableCause::Timeout.to_string(), "timeout");
    }
}
