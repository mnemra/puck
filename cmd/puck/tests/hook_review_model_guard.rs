// A separate integration-test crate root is not `#[cfg(test)]`-gated, so clippy.toml's
// allow-unwrap-in-tests does not reach these fixture helpers.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Acceptance tests for `puck hook review-model-guard` (`#4589`, R2 to R5), driving the BUILT
//! `puck` over stdin and stdout with `HOME` and the working directory pinned to a tempdir.
//! Self-authored with the implementation (the dispatch asked for it); the row-to-test map is
//! the test names: `r2_*` missing reviewer model, `r3_*` Fable, `r4_*` silent allows,
//! `r5_*` payloads it cannot evaluate, `exit2_*` a deny whose stdout write fails.
//! R7 (every reviewer name has a definition, with a seeded missing name) is a unit test in
//! `cmd/puck/hook_review.rs`, since it checks a constant, not a payload.

mod support;

use std::io::{Read as _, Write as _};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

const PREFIX: &str = "puck review-model-guard";
const ROSTER: &str = "the `expert-consultation` skill's `references/reviewer-roster.md`";
const BOUND: Duration = Duration::from_secs(10);

/// Spawns hold this so a pipe end is not inherited by a child forked on a sibling test thread
/// (the closed-stdout test depends on the read end really being closed).
static SPAWN: Mutex<()> = Mutex::new(());

struct Res {
    code: Option<i32>,
    out: String,
    err: String,
}

fn exec(stdin: &[u8], close_stdout: bool) -> Res {
    let tmp = TempDir::new().unwrap();
    let mut cmd = support::puck(Some(&tmp.path().join("home")), true);
    cmd.args(["hook", "review-model-guard"])
        .current_dir(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let guard = SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut child = cmd.spawn().unwrap();
    let so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let out_reader = if close_stdout {
        drop(so);
        None
    } else {
        let mut so = so;
        Some(std::thread::spawn(move || {
            let mut b = Vec::new();
            drop(so.read_to_end(&mut b));
            b
        }))
    };
    drop(guard);
    let err_reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        drop(se.read_to_end(&mut b));
        b
    });
    let mut si = child.stdin.take().unwrap();
    drop(si.write_all(stdin));
    drop(si);
    let started = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if started.elapsed() > BOUND {
            drop(child.kill());
            drop(child.wait());
            panic!(
                "`puck hook review-model-guard` did not exit within {BOUND:?}: a hang, not a verdict"
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let out = out_reader.map_or_else(Vec::new, |h| h.join().unwrap());
    let err = err_reader.join().unwrap();
    Res {
        code: status.code(),
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

fn run(payload: &Value) -> Res {
    exec(payload.to_string().as_bytes(), false)
}

fn agent(input: &Value) -> Value {
    json!({"hook_event_name": "PreToolUse", "tool_name": "Agent", "tool_input": input})
}

/// Exit 0 and an empty stdout: no `permissionDecision` of any kind.
fn assert_silent(r: &Res, what: &str) {
    assert_eq!(
        r.code,
        Some(0),
        "{what}: exit; stdout={:?} stderr={:?}",
        r.out,
        r.err
    );
    assert_eq!(r.out, "", "{what}: stdout must be empty");
}

/// Exit 0, one JSON object, `permissionDecision` exactly `deny`, reason starting with the
/// counting prefix. Returns the reason.
fn assert_deny(r: &Res, what: &str) -> String {
    assert_eq!(
        r.code,
        Some(0),
        "{what}: exit; stdout={:?} stderr={:?}",
        r.out,
        r.err
    );
    let v: Value =
        serde_json::from_str(r.out.trim()).unwrap_or_else(|e| panic!("{what}: {e}: {:?}", r.out));
    let h = &v["hookSpecificOutput"];
    assert_eq!(h["hookEventName"], "PreToolUse", "{what}");
    assert_eq!(h["permissionDecision"], "deny", "{what}");
    let reason = h["permissionDecisionReason"].as_str().unwrap().to_owned();
    assert!(reason.starts_with(PREFIX), "{what}: {reason}");
    reason
}

#[test]
fn r2_every_listed_reviewer_with_no_model_is_denied_with_or_without_the_prefix() {
    for name in ["Warden", "Cerberus", "Charon", "Margin"] {
        for sub in [name.to_owned(), format!("puck:{name}")] {
            let r = run(&agent(
                &json!({"subagent_type": sub, "prompt": "review it"}),
            ));
            let reason = assert_deny(&r, &sub);
            assert!(
                reason.starts_with(&format!("{PREFIX} missing-model:")),
                "{reason}"
            );
            assert!(reason.contains(ROSTER), "{reason}");
            assert!(reason.contains("Pass `model`"), "{reason}");
        }
    }
}

#[test]
fn r2_an_empty_blank_or_null_model_counts_as_absent() {
    for model in [json!(""), json!("   "), Value::Null] {
        let r = run(&agent(
            &json!({"subagent_type": "puck:Warden", "model": model}),
        ));
        let reason = assert_deny(&r, &format!("model {model}"));
        assert!(
            reason.starts_with(&format!("{PREFIX} missing-model:")),
            "model {model}: {reason}"
        );
    }
}

#[test]
fn r4_a_reviewer_with_a_model_passes_silently() {
    for model in ["opus", "sonnet"] {
        let r = run(&agent(
            &json!({"subagent_type": "puck:Warden", "model": model, "prompt": "p"}),
        ));
        assert_silent(&r, model);
    }
}

#[test]
fn r4_an_author_agent_with_no_model_passes_silently() {
    for sub in ["Glitch", "puck:Bolt", "Ink", "Forge", "general-purpose"] {
        let r = run(&agent(&json!({"subagent_type": sub, "prompt": "p"})));
        assert_silent(&r, sub);
    }
}

#[test]
fn r4_an_author_agent_with_a_null_model_passes_silently() {
    let r = run(&agent(&json!({"subagent_type": "Forge", "model": null})));
    assert_silent(&r, "Forge, null model");
}

#[test]
fn r4_an_agent_call_with_no_subagent_type_and_no_model_passes_silently() {
    assert_silent(&run(&agent(&json!({"prompt": "p"}))), "no subagent_type");
}

#[test]
fn r4_a_tool_other_than_agent_passes_silently_even_with_a_fable_model() {
    let payload =
        json!({"tool_name": "Bash", "tool_input": {"model": "fable", "subagent_type": "Warden"}});
    assert_silent(&run(&payload), "Bash");
}

#[test]
fn r3_a_fable_model_is_denied_on_a_reviewer_and_on_any_other_agent_in_any_case() {
    for (sub, model) in [
        ("puck:Warden", "fable"),
        ("Cerberus", "Fable"),
        ("general-purpose", "FABLE"),
        ("Forge", "claude-fable-5"),
        ("puck:Charon", "  fable  "),
    ] {
        let r = run(&agent(
            &json!({"subagent_type": sub, "model": model, "prompt": "p"}),
        ));
        let reason = assert_deny(&r, model);
        assert!(
            reason.starts_with(&format!("{PREFIX} fable-model:")),
            "{reason}"
        );
        assert!(reason.contains("FABLE-FINAL-ROUND"), "{reason}");
        assert!(reason.contains(ROSTER), "{reason}");
    }
}

#[test]
fn r3_a_fable_model_with_no_prompt_or_a_non_string_prompt_is_denied() {
    assert_deny(
        &run(&agent(
            &json!({"subagent_type": "Warden", "model": "fable"}),
        )),
        "no prompt",
    );
    assert_deny(
        &run(&agent(
            &json!({"subagent_type": "Warden", "model": "fable", "prompt": 7}),
        )),
        "numeric prompt",
    );
}

#[test]
fn r3_a_prompt_line_reading_exactly_the_marker_lets_fable_through() {
    for prompt in [
        "FABLE-FINAL-ROUND",
        "Final security review.\nFABLE-FINAL-ROUND\nSpec: ...",
        "x\r\nFABLE-FINAL-ROUND\r\ny",
    ] {
        let r = run(&agent(
            &json!({"subagent_type": "puck:Warden", "model": "fable", "prompt": prompt}),
        ));
        assert_silent(&r, prompt);
    }
}

#[test]
fn r3_a_near_miss_of_the_marker_does_not_let_fable_through() {
    for prompt in [
        "FABLE-FINAL-ROUND please",
        " FABLE-FINAL-ROUND",
        "FABLE-FINAL-ROUND ",
        "fable-final-round",
        "this is not a FABLE-FINAL-ROUND line",
    ] {
        let r = run(&agent(
            &json!({"subagent_type": "Warden", "model": "fable", "prompt": prompt}),
        ));
        assert_deny(&r, prompt);
    }
}

#[test]
fn r3_the_marker_does_not_excuse_a_missing_model() {
    let r = run(&agent(
        &json!({"subagent_type": "Warden", "prompt": "FABLE-FINAL-ROUND"}),
    ));
    let reason = assert_deny(&r, "marker, no model");
    assert!(reason.contains("missing-model"), "{reason}");
}

#[test]
fn r5_a_payload_it_cannot_evaluate_denies_and_names_the_keys_seen() {
    let cases: [(&str, String); 7] = [
        ("not json", "not json at all".to_owned()),
        ("empty stdin", String::new()),
        ("json array", "[1,2]".to_owned()),
        (
            "no tool_name",
            json!({"hook_event_name": "PreToolUse", "tool_input": {}}).to_string(),
        ),
        (
            "tool_name not a string",
            json!({"tool_name": 3}).to_string(),
        ),
        (
            "Agent without tool_input",
            json!({"tool_name": "Agent", "cwd": "/x"}).to_string(),
        ),
        (
            "Agent with tool_input a string",
            json!({"tool_name": "Agent", "tool_input": "x"}).to_string(),
        ),
    ];
    for (what, stdin) in cases {
        let reason = assert_deny(&exec(stdin.as_bytes(), false), what);
        assert!(
            reason.starts_with(&format!("{PREFIX} payload-shape:")),
            "{what}: {reason}"
        );
        assert!(reason.contains("payload keys seen"), "{what}: {reason}");
    }
    let reason = assert_deny(
        &run(
            &json!({"tool_name": "Agent", "cwd": "/x", "tool_input": {"zzz_key": 1, "subagent_type": 1}}),
        ),
        "keys named",
    );
    assert!(
        reason.contains("tool_name") && reason.contains("cwd"),
        "{reason}"
    );
    assert!(
        reason.contains("tool_input keys: [subagent_type, zzz_key]"),
        "{reason}"
    );
}

#[test]
fn r5_a_non_string_model_or_subagent_type_denies_as_unevaluable() {
    for input in [
        json!({"subagent_type": "Warden", "model": 5}),
        json!({"subagent_type": "Warden", "model": ["opus"]}),
        json!({"subagent_type": ["Warden"], "model": "opus"}),
        json!({"subagent_type": 1}),
    ] {
        let reason = assert_deny(&run(&agent(&input)), &input.to_string());
        assert!(reason.contains("payload-shape"), "{reason}");
        assert!(reason.contains("not a string"), "{reason}");
    }
}

#[test]
fn r5_the_deny_never_echoes_input_values() {
    let r = run(&agent(
        &json!({"subagent_type": "Warden", "model": 5, "prompt": "SECRET-PROMPT-TEXT"}),
    ));
    let reason = assert_deny(&r, "no echo");
    assert!(!reason.contains("SECRET-PROMPT-TEXT"), "{reason}");
}

#[test]
fn exit2_a_deny_whose_stdout_write_fails_exits_2_with_the_reason_on_stderr() {
    let payload = agent(&json!({"subagent_type": "Warden"}));
    let r = exec(payload.to_string().as_bytes(), true);
    assert_eq!(r.code, Some(2), "stderr={:?}", r.err);
    assert!(r.err.starts_with(PREFIX), "{:?}", r.err);
}

#[test]
fn exit2_an_unevaluable_payload_deny_with_stdout_closed_also_exits_2() {
    let r = exec(b"not json", true);
    assert_eq!(r.code, Some(2), "stderr={:?}", r.err);
    assert!(r.err.starts_with(PREFIX), "{:?}", r.err);
}

#[test]
fn exit2_a_silent_allow_with_stdout_closed_exits_0() {
    let payload = agent(&json!({"subagent_type": "Warden", "model": "opus"}));
    let r = exec(payload.to_string().as_bytes(), true);
    assert_eq!(r.code, Some(0), "stderr={:?}", r.err);
}
