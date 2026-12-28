// Same trap `tests/canon_check_records.rs` documents: `clippy.toml`'s
// `allow-unwrap-in-tests` covers `#[test]` fns, not a `tests/*.rs` crate's
// own helpers.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for puck canon session-agent (#3716); clippy.toml's \
              allow-unwrap-in-tests covers #[test] fns only, not these helpers"
)]

//! Black-box tests for `puck canon session-agent` (R19 of
//! `docs/specs/canon-check-records.md`, #3716): the BUILT binary, driven over
//! stdin, under an emptied environment (a SessionStart hook is spawned by the
//! harness with almost none of the operator's).

mod support;

use std::sync::{Mutex, MutexGuard, PoisonError};

use assert_cmd::Command;

/// Held while a child is spawned, by every test in this file. On macOS and
/// other targets without `pipe2`, std creates a pipe with `pipe()` and only
/// then marks it close-on-exec (`sys/pipe/unix.rs`, the non-`pipe2` arm, as
/// traced in review), and `posix_spawnp` does not set
/// `POSIX_SPAWN_CLOEXEC_DEFAULT`; a child spawned by another test thread in
/// that window inherits both ends. Two leaks were measured: S-AGT-8's dropped
/// stdout read end stayed open in a sibling, so `println!` succeeded and no
/// panic fired; and the stdin write end held by S-AGT-7's child kept the run
/// bound firing. With the spawns serialised the same binary failed 0 of 60
/// runs (4 of 40 before).
static SPAWN: Mutex<()> = Mutex::new(());

/// A `HOME` for the spawns, at a FIXED path under cargo's per-target scratch directory
/// (`cargo clean` removes it). Not a tempdir at the call site: `spawn_with_pipes` returns
/// a child that outlives its function.
fn home() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("canon_session_agent-home")
    })
}

fn spawn_guard() -> MutexGuard<'static, ()> {
    SPAWN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(stdin: &str) -> assert_cmd::assert::Assert {
    let _spawn = spawn_guard();
    Command::from_std(support::puck(Some(home()), true))
        .env_clear()
        .env("HOME", home())
        .args(["canon", "session-agent"])
        .write_stdin(stdin.to_string())
        .assert()
}

fn json_of(assert: &assert_cmd::assert::Assert) -> serde_json::Value {
    serde_json::from_slice(&assert.get_output().stdout).unwrap()
}

fn context_of(v: &serde_json::Value) -> String {
    v.get("hookSpecificOutput")
        .and_then(|h| h.get("additionalContext"))
        .and_then(serde_json::Value::as_str)
        .unwrap()
        .to_string()
}

fn session_start(agent_type: &str) -> String {
    format!(r#"{{"hook_event_name":"SessionStart","agent_type":{agent_type}}}"#)
}

/// S-AGT-1: not JSON, `{}`, another event — exit 0, empty stdout.
#[test]
fn session_agent_s_agt_1_other_inputs_exit_zero_with_empty_stdout() {
    for stdin in [
        "not json at all\n",
        "{}\n",
        r#"{"hook_event_name":"Stop","agent_type":"puck:Forge"}"#,
        "",
    ] {
        let a = run(stdin).success().code(0);
        assert!(
            a.get_output().stdout.is_empty(),
            "stdout for {stdin:?}: {:?}",
            String::from_utf8_lossy(&a.get_output().stdout)
        );
    }
}

/// S-AGT-2: `puck:Puck` (and the bare `Puck`) is `ok`, model-only.
#[test]
fn session_agent_s_agt_2_puck_is_ok_and_carries_no_system_message() {
    for agent_type in [r#""puck:Puck""#, r#""Puck""#] {
        let a = run(&session_start(agent_type)).success().code(0);
        let v = json_of(&a);
        assert!(context_of(&v).starts_with("SESSION AGENT: reason=ok"));
        assert!(v.get("systemMessage").is_none(), "{v}");
    }
}

/// S-AGT-3: another agent, and a non-string `agent_type`, is
/// `not-session-agent`; the line names the stem and `Puck`, and
/// `systemMessage` equals `additionalContext`.
#[test]
fn session_agent_s_agt_3_another_agent_is_not_session_agent_and_user_visible() {
    let a = run(&session_start(r#""puck:Forge""#)).success().code(0);
    let v = json_of(&a);
    let line = context_of(&v);
    assert!(
        line.starts_with("SESSION AGENT: reason=not-session-agent"),
        "{line}"
    );
    assert!(line.contains("Forge") && line.contains("Puck"), "{line}");
    assert_eq!(
        v.get("systemMessage").and_then(serde_json::Value::as_str),
        Some(line.as_str())
    );

    let a = run(&session_start("7")).success().code(0);
    assert!(context_of(&json_of(&a)).starts_with("SESSION AGENT: reason=not-session-agent"));
}

/// S-AGT-4: no `agent_type` — including the gate's own event-shaped input —
/// is `no-agent`, user-visible.
#[test]
fn session_agent_s_agt_4_no_agent_type_is_no_agent_and_user_visible() {
    let a = run(
        r#"{"hook_event_name":"SessionStart","cwd":"/nonexistent/nope","session_id":"check-hooks"}"#,
    )
    .success()
    .code(0);
    let v = json_of(&a);
    let line = context_of(&v);
    assert!(line.starts_with("SESSION AGENT: reason=no-agent"), "{line}");
    assert_eq!(
        v.get("systemMessage").and_then(serde_json::Value::as_str),
        Some(line.as_str())
    );
}

/// R19: an echoed `agent_type` is sanitised to the line's charset (a quote
/// and a newline each become `?`), and a two-thousand-byte one is bounded.
#[test]
fn session_agent_echoed_agent_type_is_sanitised_and_bounded() {
    let a = run(&session_start(r#""puck:Pu\"ck\n""#)).success().code(0);
    let line = context_of(&json_of(&a));
    assert!(line.contains("Pu?ck?"), "{line}");
    assert!(
        line.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" .:,;=()<>/_~?-".contains(&b)),
        "{line}"
    );

    let long = format!("\"{}\"", "A".repeat(2000));
    let a = run(&session_start(&long)).success().code(0);
    let line = context_of(&json_of(&a));
    assert!(line.len() <= 512, "{} bytes", line.len());
}

// ── R19: the stdin bound, the cap, and the panic hook through the binary ──
//
// These spawn the built binary with a stdin pipe the TEST holds, so end of
// input is never delivered by the harness closing it: a build whose bound
// rests on stdin closing is red here (Warden F5, F6).

use std::io::Write as _;
use std::process::{Child, ExitStatus, Stdio};
use std::time::{Duration, Instant};

fn spawn_with_pipes() -> Child {
    let _spawn = spawn_guard();
    support::puck(Some(home()), true)
        .env_clear()
        .env("HOME", home())
        .args(["canon", "session-agent"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Waits for `child` up to `deadline`. A child still running at the deadline
/// is killed (so a red run leaves no process behind) and reported as `None`.
fn wait_within(child: &mut Child, deadline: Duration) -> Option<ExitStatus> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        if start.elapsed() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn read_all(pipe: &mut impl std::io::Read) -> Vec<u8> {
    let mut out = Vec::new();
    pipe.read_to_end(&mut out).unwrap();
    out
}

/// A SessionStart payload for `puck:Puck` with a `pad` member of `pad_len`
/// `A` characters.
fn padded_payload(pad_len: usize) -> Vec<u8> {
    format!(
        r#"{{"hook_event_name":"SessionStart","agent_type":"puck:Puck","pad":"{}"}}"#,
        "A".repeat(pad_len)
    )
    .into_bytes()
}

/// S-AGT-6: a payload over the 1 MiB cap, with stdin HELD OPEN after it. The
/// read returns at the cap without waiting for end of input; the cut text is
/// not a JSON object, so nothing is emitted, and the child exits 0 before a
/// 3 s deadline that sits below the 5 s bound. A build without the cap reads
/// on until the bound, misses the deadline, and is red.
#[test]
fn session_agent_s_agt_6_a_payload_past_the_cap_ends_the_read_with_stdin_held_open() {
    let mut child = spawn_with_pipes();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    // The child may stop reading at the cap and exit before the write ends;
    // that is a broken pipe, not a failure of this test.
    if let Err(e) = stdin.write_all(&padded_payload(1 << 20)) {
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "write: {e}");
    }
    // `stdin` stays alive, unclosed, until after the wait.
    let status = wait_within(&mut child, Duration::from_secs(3));
    drop(stdin);
    let status = status.expect("no exit within 3 s: the 1 MiB cap did not end the read");
    assert_eq!(status.code(), Some(0));
    assert!(read_all(&mut stdout).is_empty());
}

/// S-AGT-6's control: the same payload with a 1 024-character `pad`, stdin
/// CLOSED after the write, is read whole and emits `reason=ok` — so the cap is
/// what the case above measured, not the extra member.
#[test]
fn session_agent_s_agt_6_control_a_small_padded_payload_with_stdin_closed_is_ok() {
    let mut child = spawn_with_pipes();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    stdin.write_all(&padded_payload(1024)).unwrap();
    drop(stdin);
    let status = wait_within(&mut child, Duration::from_secs(10)).expect("no exit within 10 s");
    assert_eq!(status.code(), Some(0));
    let out: serde_json::Value = serde_json::from_slice(&read_all(&mut stdout)).unwrap();
    assert!(context_of(&out).starts_with("SESSION AGENT: reason=ok"));
}

/// S-AGT-7: stdin held open, never written, never closed. The timed wait is
/// what ends the run: exit 0, empty stdout, inside a 10 s deadline. A build
/// that waits on the read itself never exits and is red. Costs about 5 s of
/// wall time, the price of the bound being tested rather than asserted.
#[test]
fn session_agent_s_agt_7_a_stdin_that_never_closes_cannot_hold_the_hook_past_the_bound() {
    let mut child = spawn_with_pipes();
    let stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let status = wait_within(&mut child, Duration::from_secs(10));
    drop(stdin);
    let status = status.expect("no exit within 10 s: the 5 s bound is not enforced");
    assert_eq!(status.code(), Some(0));
    assert!(read_all(&mut stdout).is_empty());
}

/// S-AGT-8: the panic hook, through the binary. With the stdout read end
/// dropped, the notice's `println!` fails with a broken pipe and panics; the
/// exit-zero hook turns that into exit 0 and one stderr line prefixed
/// `puck canon session-agent:`. Red if the hook is installed after the
/// notice is printed, or never — which the unit test that injects a
/// panic into the line builder cannot see.
#[test]
fn session_agent_s_agt_8_a_closed_stdout_panics_into_exit_zero_with_the_prefixed_line() {
    let mut child = spawn_with_pipes();
    let mut stdin = child.stdin.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    drop(child.stdout.take());
    stdin
        .write_all(br#"{"hook_event_name":"SessionStart","agent_type":"puck:Forge"}"#)
        .unwrap();
    drop(stdin);
    let status = wait_within(&mut child, Duration::from_secs(10)).expect("no exit within 10 s");
    assert_eq!(status.code(), Some(0), "the panic did not become exit 0");
    let text = String::from_utf8_lossy(&read_all(&mut stderr)).into_owned();
    let first = text.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("puck canon session-agent:"),
        "stderr's first line: {first:?}"
    );
}

// ── R20 of docs/specs/2026-10-16-puck-home.md (#3904): a resume is no evidence ──
//
// Reads declared: that spec's R20 and `docs/specs/canon-check-records.md`
// R19 (the clause it amends); no implementation file was read.

/// The one line R20 fixes for a resume, verbatim.
const RESUME_LINE: &str = "SESSION AGENT: reason=inconclusive source=resume; agent_type on a \
resumed session is not evidence of the agent; Puck not confirmed";

fn payload(source: Option<&str>, agent_type: Option<&str>) -> String {
    let mut s = String::from(r#"{"hook_event_name":"SessionStart""#);
    if let Some(src) = source {
        s.push_str(&format!(r#","source":{src}"#));
    }
    if let Some(agent) = agent_type {
        s.push_str(&format!(r#","agent_type":{agent}"#));
    }
    s.push('}');
    s
}

/// `source:"resume"` with this `agent_type`: the fixed line in
/// `additionalContext`, no `systemMessage` key, and `reason=ok` nowhere.
fn assert_resume_is_inconclusive(agent_type: Option<&str>) {
    let a = run(&payload(Some(r#""resume""#), agent_type))
        .success()
        .code(0);
    let v = json_of(&a);
    assert_eq!(context_of(&v), RESUME_LINE, "agent_type {agent_type:?}");
    assert!(
        v.get("systemMessage").is_none(),
        "agent_type {agent_type:?}: {v}"
    );
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(!stdout.contains("reason=ok"), "{stdout}");
}

/// R20: a resume with NO `agent_type` is inconclusive.
/// Catches: a build that still reports `no-agent` (a false alarm on every
/// shell `--resume`, where Bolt measured the field absent).
#[test]
fn r20_resume_with_no_agent_type_is_inconclusive() {
    assert_resume_is_inconclusive(None);
}

/// R20: a resume that claims Puck is inconclusive, never `ok`.
/// Catches: a build that trusts the field (`ok` on a `/resume` that dropped
/// the agent while the payload still claims it).
#[test]
fn r20_resume_claiming_puck_is_inconclusive_not_ok() {
    assert_resume_is_inconclusive(Some(r#""puck:Puck""#));
}

/// R20: a resume naming another agent is inconclusive.
/// Catches: a build that still raises `not-session-agent` on a resume (a
/// user-visible false alarm).
#[test]
fn r20_resume_naming_another_agent_is_inconclusive() {
    assert_resume_is_inconclusive(Some(r#""puck:Forge""#));
}

/// R20: a resume with a non-string `agent_type` is inconclusive.
/// Catches: a build that checks the field's type before the source.
#[test]
fn r20_resume_with_a_non_string_agent_type_is_inconclusive() {
    assert_resume_is_inconclusive(Some("7"));
}

/// R20: `source` absent, `"startup"` and a non-string `7` keep R19's choice
/// (`ok`, `not-session-agent`, `no-agent`) and its `systemMessage` rule.
/// Catches: a build that treats everything but `resume` as inconclusive, or
/// a missing `source` as one.
#[test]
fn r20_startup_absent_and_non_string_sources_keep_the_choice() {
    for source in [None, Some(r#""startup""#), Some("7")] {
        let ok = json_of(&run(&payload(source, Some(r#""puck:Puck""#))).success());
        assert!(
            context_of(&ok).starts_with("SESSION AGENT: reason=ok"),
            "source {source:?}: {ok}"
        );
        assert!(ok.get("systemMessage").is_none(), "source {source:?}: {ok}");

        let none = json_of(&run(&payload(source, None)).success());
        let line = context_of(&none);
        assert!(
            line.starts_with("SESSION AGENT: reason=no-agent"),
            "source {source:?}: {line}"
        );
        assert_eq!(
            none.get("systemMessage")
                .and_then(serde_json::Value::as_str),
            Some(line.as_str()),
            "source {source:?}"
        );

        let other = json_of(&run(&payload(source, Some(r#""puck:Forge""#))).success());
        assert!(
            context_of(&other).starts_with("SESSION AGENT: reason=not-session-agent"),
            "source {source:?}: {other}"
        );
    }
}

/// R20: `clear`, `compact` and `fork` are unchanged (spec: unmeasured, and a
/// false alarm there is a visible message, so they keep R19's choice).
/// Catches: a build that widened the inconclusive set beyond `resume`.
#[test]
fn r20_clear_compact_and_fork_keep_the_choice() {
    for source in [r#""clear""#, r#""compact""#, r#""fork""#] {
        let ok = json_of(&run(&payload(Some(source), Some(r#""puck:Puck""#))).success());
        assert!(
            context_of(&ok).starts_with("SESSION AGENT: reason=ok"),
            "source {source}: {ok}"
        );
        assert!(ok.get("systemMessage").is_none(), "source {source}: {ok}");

        let none = json_of(&run(&payload(Some(source), None)).success());
        assert!(
            context_of(&none).starts_with("SESSION AGENT: reason=no-agent"),
            "source {source}: {none}"
        );

        let other = json_of(&run(&payload(Some(source), Some(r#""puck:Forge""#))).success());
        assert!(
            context_of(&other).starts_with("SESSION AGENT: reason=not-session-agent"),
            "source {source}: {other}"
        );
    }
}

/// R20: only the exact string `"resume"` counts. Near misses keep the choice.
/// Catches: a case-insensitive, trimmed, prefix or substring match.
#[test]
fn r20_only_the_exact_string_resume_is_inconclusive() {
    for source in [
        r#""Resume""#,
        r#""RESUME""#,
        r#""resumed""#,
        r#"" resume""#,
        r#""""#,
    ] {
        let v = json_of(&run(&payload(Some(source), Some(r#""puck:Puck""#))).success());
        assert!(
            context_of(&v).starts_with("SESSION AGENT: reason=ok"),
            "source {source}: {v}"
        );
    }
}
