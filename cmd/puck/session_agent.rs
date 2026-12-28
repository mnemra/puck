//! `puck canon session-agent` — a SessionStart notice hook that reports
//! whether the running session's agent is the session-level actor
//! `puck canon check-records` names (R19, R20 of
//! `docs/specs/canon-check-records.md`; #3716). A resumed session is
//! `inconclusive` (R20 of `docs/specs/2026-10-16-puck-home.md`; #3904).
//!
//! WHY IT EXISTS. `check-records` computes "which agent is session-level"
//! from the tree alone, by the filename `Puck.md` (R11). The wiring that
//! makes an agent the session agent — `agent` in a user-level settings file,
//! or `--agent` — is outside the tree, so a session run as some OTHER agent
//! would have its `skills:` line counted as a preload while nothing loaded
//! the skill. This hook reads the one fact the tree cannot hold, on the
//! machine where it holds, and says so in the user's face.
//!
//! SHAPE. Copied from `puck upstream drift` (`cmd/puck/upstream.rs`): the
//! same exit-zero panic hook (`upstream_core::install_exit_zero_panic_hook`),
//! the same "payload must be a JSON object whose `hook_event_name` is
//! `SessionStart`" gate, the same
//! `{"hookSpecificOutput":{...},"systemMessage":...}` envelope. It is a
//! notice, never a control: exit 0 on EVERY path (exit 2 would only "show
//! stderr to user" on SessionStart and would break `scripts/check-hooks.py`'s
//! lifecycle invariant), opens no socket, and gives up after five seconds. It reads
//! no file of its own; the one file read before it runs is DS-2, by R-19's gate in
//! `main` (`crate::gate`), which refuses this hook silently (exit 0, nothing printed)
//! while brain is not set up.
//!
//! LEAST AUTHORITY (P-LeastAuthority). The payload's `agent_type` is the
//! harness's own statement of the effective agent; reading the operator's
//! settings files (three scopes, plus a flag the hook cannot see) is
//! authority the check does not need.

use std::io::Read as _;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Map, Value};

/// R19: the prefix of the one stderr line a panic produces.
const PANIC_PREFIX: &str = "puck canon session-agent";

/// R19: the stem of the session-level actor's filename in R11 (`Puck.md`).
/// A constant in the binary, read from no file.
pub(crate) const SESSION_AGENT_STEM: &str = "Puck";

/// R19: the line is at most this many bytes, whatever the payload carries.
const MAX_LINE_BYTES: usize = 512;

/// The echoed stem is cut here so the fixed remedy text that follows it is
/// never the part the 512-byte bound removes.
const MAX_ECHOED_STEM_BYTES: usize = 64;

/// R19: the whole run finishes within this bound. Stdin is the only thing
/// that can block, so it is the only thing waited on with a deadline.
const RUN_BOUND: Duration = Duration::from_secs(5);

/// A SessionStart payload is a small JSON object; a stream longer than this
/// is not one, and reading it unbounded is memory the hook has no use for.
const MAX_PAYLOAD_BYTES: u64 = 1 << 20;

/// The bytes a line may carry: `[A-Za-z0-9 .:,;=()<>/_~-]` (R19), plus `?`,
/// the substitute for every other byte of an echoed `agent_type`.
fn is_line_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b" .:,;=()<>/_~-?".contains(&b)
}

/// The reasons `canon-check-records.md` R19 names, plus `Inconclusive`
/// (R20 of `docs/specs/2026-10-16-puck-home.md`), and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reason {
    Ok,
    Inconclusive,
    NotSessionAgent,
    NoAgent,
}

/// One notice: the reason and its single line. `Ok` and `Inconclusive` are
/// model-only (the `systemMessage` key is omitted: `canon-check-records.md`
/// R19 for `Ok`, R20 of `docs/specs/2026-10-16-puck-home.md` for `Inconclusive`); the other two are user-visible, because
/// a harness that stopped sending `agent_type` must not read as green in the
/// very session the check exists for (V-Observability), while a resumed
/// session's `agent_type` is no evidence and a message would be a false alarm.
#[derive(Debug, PartialEq, Eq)]
struct Notice {
    reason: Reason,
    line: String,
}

impl Notice {
    fn render_json(&self) -> String {
        let mut hook_specific = Map::new();
        hook_specific.insert(
            "hookEventName".to_string(),
            Value::String("SessionStart".to_string()),
        );
        hook_specific.insert(
            "additionalContext".to_string(),
            Value::String(self.line.clone()),
        );
        let mut top = Map::new();
        top.insert(
            "hookSpecificOutput".to_string(),
            Value::Object(hook_specific),
        );
        if !matches!(self.reason, Reason::Ok | Reason::Inconclusive) {
            top.insert(
                "systemMessage".to_string(),
                Value::String(self.line.clone()),
            );
        }
        Value::Object(top).to_string()
    }
}

/// What the payload said about `agent_type`.
enum AgentType<'a> {
    Absent,
    NotAString,
    Text(&'a str),
}

/// Entry point. Installs the exit-zero panic hook first, then reads one
/// payload from stdin under the five-second bound. Every path returns `0`:
/// that is enforced by the return type, not by convention.
pub fn run() -> i32 {
    upstream_core::install_exit_zero_panic_hook(PANIC_PREFIX);
    let Some(payload) = read_payload() else {
        return 0;
    };
    if let Some(notice) = notice_for(&payload, build_notice) {
        println!("{}", notice.render_json());
    }
    0
}

/// Reads stdin on a helper thread so a stdin that never closes cannot hold
/// the session past R19's bound. `None` covers a read error and a timeout
/// alike: both are "emit nothing".
fn read_payload() -> Option<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut payload = String::new();
        let read = std::io::stdin()
            .take(MAX_PAYLOAD_BYTES)
            .read_to_string(&mut payload);
        // The receiver has gone if the bound already passed; nothing to do.
        drop(tx.send(read.ok().map(|_| payload)));
    });
    rx.recv_timeout(RUN_BOUND).ok().flatten()
}

/// R19: emit nothing unless the payload parses as a JSON object whose
/// `hook_event_name` is exactly `"SessionStart"`. On one, `build` chooses the
/// notice from the `agent_type` and `source` fields. `build` is a parameter so a test can
/// make it panic and observe the hook; production passes [`build_notice`].
fn notice_for(
    payload: &str,
    build: impl FnOnce(&AgentType<'_>, Option<&str>) -> Notice,
) -> Option<Notice> {
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(payload) else {
        return None;
    };
    if object.get("hook_event_name").and_then(Value::as_str) != Some("SessionStart") {
        return None;
    }
    let agent_type = match object.get("agent_type") {
        None => AgentType::Absent,
        Some(Value::String(s)) => AgentType::Text(s),
        Some(_) => AgentType::NotAString,
    };
    // Only a string `source` is a source; `7` is as good as absent.
    let source = object.get("source").and_then(Value::as_str);
    Some(build(&agent_type, source))
}

/// The one `source` value R20 treats as no evidence, matched exactly.
const RESUME_SOURCE: &str = "resume";

/// The fixed R20 line: ASCII, inside the charset, 512 bytes or fewer.
const RESUME_LINE: &str = "SESSION AGENT: reason=inconclusive source=resume; agent_type on a \
    resumed session is not evidence of the agent; Puck not confirmed";

/// R19's choice of reason and its line, after R20: a resumed session's
/// `agent_type` is no evidence of the agent, so whatever it holds the reason is
/// `inconclusive` and never `ok`.
fn build_notice(agent_type: &AgentType<'_>, source: Option<&str>) -> Notice {
    if source == Some(RESUME_SOURCE) {
        return Notice {
            reason: Reason::Inconclusive,
            line: RESUME_LINE.to_string(),
        };
    }
    match agent_type {
        AgentType::Absent => Notice {
            reason: Reason::NoAgent,
            line: "SESSION AGENT: reason=no-agent no agent_type in the SessionStart payload; \
                   this session is not running as Puck"
                .to_string(),
        },
        AgentType::NotAString => Notice {
            reason: Reason::NotSessionAgent,
            line: bounded(&format!(
                "SESSION AGENT: reason=not-session-agent agent_type is not a string, \
                 expected stem {SESSION_AGENT_STEM}; {REMEDY}"
            )),
        },
        AgentType::Text(value) => {
            // The stem is the text after the last `:` (`puck:Puck` -> `Puck`);
            // a value with no `:` is its own stem.
            let stem = value.rsplit(':').next().unwrap_or(value);
            if stem == SESSION_AGENT_STEM {
                Notice {
                    reason: Reason::Ok,
                    line: format!("SESSION AGENT: reason=ok session agent is {SESSION_AGENT_STEM}"),
                }
            } else {
                let echoed = sanitize(stem, MAX_ECHOED_STEM_BYTES);
                Notice {
                    reason: Reason::NotSessionAgent,
                    line: bounded(&format!(
                        "SESSION AGENT: reason=not-session-agent read stem {echoed} \
                         expected {SESSION_AGENT_STEM}; {REMEDY}"
                    )),
                }
            }
        }
    }
}

/// The fixed remainder of the `not-session-agent` line. It carries no
/// apostrophe: R19's character set has none, and the criterion that pins the
/// whole line against that set would fail on one.
const REMEDY: &str = "puck canon check-records assumes Puck.md is the session agent; \
    a skills: line on this agent definition would count as preload; \
    set agent to puck:Puck";

/// Every byte outside the line charset becomes `?`, per BYTE (a multi-byte
/// character becomes several), THEN the result is cut to `max` bytes. Doing
/// it in that order leaves only ASCII, so the cut can never split a
/// character.
fn sanitize(raw: &str, max: usize) -> String {
    raw.bytes()
        .map(|b| if is_line_byte(b) { char::from(b) } else { '?' })
        .take(max)
        .collect()
}

/// R19's last bound: at most 512 bytes. Every byte here is already ASCII
/// (the fixed text is, and the echo was sanitised), so the cut is safe.
fn bounded(line: &str) -> String {
    line.chars().take(MAX_LINE_BYTES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_start(agent_type: Option<&str>) -> String {
        match agent_type {
            Some(v) => {
                serde_json::json!({"hook_event_name": "SessionStart", "agent_type": v}).to_string()
            }
            None => r#"{"hook_event_name":"SessionStart"}"#.to_string(),
        }
    }

    fn notice(payload: &str) -> Option<Notice> {
        notice_for(payload, build_notice)
    }

    fn reason_of(agent_type: &str) -> Reason {
        notice(&session_start(Some(agent_type))).unwrap().reason
    }

    /// R19: not JSON, `{}`, another event, a non-object — nothing.
    #[test]
    fn s_agt_1_other_inputs_emit_nothing() {
        for payload in [
            "not json at all\n",
            "{}",
            r#"{"hook_event_name":"Stop","agent_type":"puck:Forge"}"#,
            "[]",
            r#""SessionStart""#,
            "",
        ] {
            assert_eq!(notice(payload), None, "emitted for {payload:?}");
        }
    }

    /// R19: the stem is the text after the LAST `:`; a value with no `:` is
    /// its own stem; only the stem `Puck` is `ok`.
    #[test]
    fn s_agt_2_stem_is_the_text_after_the_last_colon() {
        assert_eq!(reason_of("puck:Puck"), Reason::Ok);
        assert_eq!(reason_of("Puck"), Reason::Ok);
        assert_eq!(reason_of("a:b:Puck"), Reason::Ok);
        assert_eq!(reason_of("puck:Forge"), Reason::NotSessionAgent);
        assert_eq!(reason_of("Forge"), Reason::NotSessionAgent);
        assert_eq!(reason_of("Puck:Forge"), Reason::NotSessionAgent);
        assert_eq!(reason_of("puck:"), Reason::NotSessionAgent);
        assert_eq!(reason_of(""), Reason::NotSessionAgent);
        assert_eq!(reason_of("puck:puck"), Reason::NotSessionAgent);
    }

    /// R19: present and not a string is `not-session-agent`; absent is
    /// `no-agent`.
    #[test]
    fn s_agt_3_non_string_agent_type_is_not_session_agent_and_absence_is_no_agent() {
        for value in ["7", "null", "true", "[]", "{}", "[\"puck:Puck\"]"] {
            let payload = format!(r#"{{"hook_event_name":"SessionStart","agent_type":{value}}}"#);
            let n = notice(&payload).unwrap();
            assert_eq!(n.reason, Reason::NotSessionAgent, "for {value}");
            assert!(
                n.line
                    .starts_with("SESSION AGENT: reason=not-session-agent")
            );
        }
        let n = notice(&session_start(None)).unwrap();
        assert_eq!(n.reason, Reason::NoAgent);
        assert_eq!(
            n.line,
            "SESSION AGENT: reason=no-agent no agent_type in the SessionStart payload; \
             this session is not running as Puck"
        );
    }

    /// R19: `ok` is model-only; the other two carry the same line in both
    /// fields. (`inconclusive` is model-only too: `r20_resume_is_inconclusive`.)
    #[test]
    fn s_agt_4_ok_omits_the_system_message_and_the_visible_two_carry_it() {
        let ok: Value = serde_json::from_str(
            &notice(&session_start(Some("puck:Puck")))
                .unwrap()
                .render_json(),
        )
        .unwrap();
        assert!(ok.get("systemMessage").is_none());
        assert_eq!(ok["hookSpecificOutput"]["hookEventName"], "SessionStart");
        assert!(
            ok["hookSpecificOutput"]["additionalContext"]
                .as_str()
                .unwrap()
                .starts_with("SESSION AGENT: reason=ok")
        );

        for payload in [session_start(Some("puck:Forge")), session_start(None)] {
            let v: Value = serde_json::from_str(&notice(&payload).unwrap().render_json()).unwrap();
            assert_eq!(
                v["systemMessage"],
                v["hookSpecificOutput"]["additionalContext"]
            );
        }
    }

    /// R19: the `not-session-agent` line names the stem read and the expected
    /// `Puck`, and continues with the fixed remedy.
    #[test]
    fn not_session_agent_line_names_the_stem_and_the_expectation() {
        let line = notice(&session_start(Some("puck:Forge"))).unwrap().line;
        assert!(line.starts_with("SESSION AGENT: reason=not-session-agent "));
        assert!(line.contains("Forge"));
        assert!(line.contains("expected Puck"));
        assert!(line.ends_with(
            "puck canon check-records assumes Puck.md is the session agent; a skills: \
             line on this agent definition would count as preload; set agent to puck:Puck"
        ));
    }

    /// R19: every byte of the line is in the charset; every other byte of an
    /// echoed `agent_type` is replaced by `?` per byte, and a long value is
    /// bounded to 512 bytes.
    #[test]
    fn echoed_agent_type_is_sanitised_and_the_line_is_bounded() {
        let line = notice(&session_start(Some("puck:Pu\"ck\n"))).unwrap().line;
        assert!(line.contains("Pu?ck?"), "{line}");
        assert!(line.bytes().all(is_line_byte), "{line}");

        let line = notice(&session_start(Some("é✓"))).unwrap().line;
        // Per byte: two bytes for é, three for ✓.
        assert!(line.contains("?????"), "{line}");
        assert!(line.bytes().all(is_line_byte), "{line}");

        let long = "A".repeat(2000);
        let line = notice(&session_start(Some(&long))).unwrap().line;
        assert!(line.len() <= MAX_LINE_BYTES, "{} bytes", line.len());
        assert!(line.starts_with("SESSION AGENT: reason=not-session-agent"));
        // The remedy survives the bound; the echo, not the remedy, is cut.
        assert!(line.ends_with("set agent to puck:Puck"));

        let non_string = notice(r#"{"hook_event_name":"SessionStart","agent_type":7}"#)
            .unwrap()
            .line;
        assert!(non_string.bytes().all(is_line_byte), "{non_string}");
    }

    /// The two bounds pinned on their own: the echo cap (applied after the
    /// per-byte substitution) and the final 512-byte cut. Each is redundant
    /// with the other through `build_notice`, so neither can be pinned there.
    #[test]
    fn the_echo_cap_and_the_line_bound_each_cut_on_their_own() {
        let cut = sanitize(&"é".repeat(100), MAX_ECHOED_STEM_BYTES);
        assert_eq!(cut.len(), MAX_ECHOED_STEM_BYTES);
        assert!(cut.bytes().all(|b| b == b'?'));
        assert_eq!(bounded(&"a".repeat(1000)).len(), MAX_LINE_BYTES);
        assert_eq!(bounded("short"), "short");
    }

    /// Every fixed line, whichever the reason, is inside the charset.
    #[test]
    fn every_fixed_line_is_inside_the_charset() {
        for line in [
            notice(&session_start(Some("puck:Puck"))).unwrap().line,
            notice(&session_start(Some("puck:Forge"))).unwrap().line,
            notice(&session_start(None)).unwrap().line,
        ] {
            assert!(line.bytes().all(is_line_byte), "{line}");
            assert!(line.len() <= MAX_LINE_BYTES);
        }
    }

    /// R20: only the exact string `"resume"` is no evidence, whatever
    /// `agent_type` holds; the line is model-only.
    #[test]
    fn r20_resume_is_inconclusive_and_only_the_exact_string() {
        for agent in [None, Some("puck:Puck"), Some("puck:Forge")] {
            let mut v: Value = serde_json::from_str(&session_start(agent)).unwrap();
            v["source"] = Value::from("resume");
            let n = notice(&v.to_string()).unwrap();
            assert_eq!(n.reason, Reason::Inconclusive, "{agent:?}");
            assert_eq!(n.line, RESUME_LINE);
            assert!(n.line.bytes().all(is_line_byte));
            let out: Value = serde_json::from_str(&n.render_json()).unwrap();
            assert!(out.get("systemMessage").is_none());
        }
        for source in [
            Value::from("Resume"),
            Value::from("resumed"),
            Value::from(7),
        ] {
            let mut v: Value = serde_json::from_str(&session_start(Some("puck:Puck"))).unwrap();
            v["source"] = source.clone();
            assert_eq!(
                notice(&v.to_string()).unwrap().reason,
                Reason::Ok,
                "{source}"
            );
        }
    }

    /// The env var that makes the child test below actually panic. Read only
    /// by this test module; production code has no panic trigger.
    const CHILD_ENV: &str = "PUCK_SESSION_AGENT_TEST_PANIC_CHILD";

    /// R19: a panic inside the line builder is exit 0 with one stderr line
    /// prefixed `puck canon session-agent:`. The hook `process::exit`s, so the
    /// panic is provoked in a CHILD process — this test binary re-run on the
    /// one test below with `CHILD_ENV` set.
    #[test]
    fn a_panic_in_the_line_builder_exits_zero_with_a_prefixed_stderr_line() {
        let exe = std::env::current_exe().unwrap();
        let out = std::process::Command::new(exe)
            .args([
                "--exact",
                "session_agent::tests::panic_child",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_ENV, "1")
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr
                .lines()
                .any(|l| l.starts_with("puck canon session-agent:")),
            "no prefixed line in: {stderr}"
        );
    }

    /// The child half of the test above. A no-op unless `CHILD_ENV` is set,
    /// so an ordinary run passes it without doing anything.
    #[test]
    fn panic_child() {
        if std::env::var_os(CHILD_ENV).is_none() {
            return;
        }
        upstream_core::install_exit_zero_panic_hook(PANIC_PREFIX);
        drop(notice_for(&session_start(Some("puck:Puck")), |_, _| {
            panic!("deliberate panic inside the line builder")
        }));
        // Reached only if the panic did not exit the process: fail loudly.
        std::process::exit(9);
    }
}
