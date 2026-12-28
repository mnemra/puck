// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture
// helpers (a separate integration-test crate root is not `#[cfg(test)]`-gated).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Black-box acceptance tests for `puck hook resume-guard` (R1 to R4, `#4142`), written from
//! `docs/specs/2026-11-03-subagent-state.md`
//! BEFORE any implementation exists. Every test drives the BUILT `puck` over stdin
//! and stdout with a fixture `$HOME`, a fixture transcript directory and fixture meta files in
//! a throwaway directory. Nothing here reads or writes the real `~/.claude`.
//!
//! Sanctioned reads, declared (none of them implementation code, since none exists):
//! - the spec above, every assertion;
//! - `cmd/puck/retro_types.rs#flatten` and `libs/merge-core/worktree.rs` (the `O_NONBLOCK |
//!   O_NOFOLLOW` precedent), for what "flatten" and the bounded open mean;
//! - `cmd/puck/tests/home.rs` (`run_bounded`) and `cmd/puck/tests/hook_reclaim.rs`, for the
//!   spawn idioms;
//! - Claude Code's documented PreToolUse output keys, `hookSpecificOutput.permissionDecision`,
//!   `permissionDecisionReason`, `additionalContext`, top-level `systemMessage`. The spec names
//!   the first, third and fourth; `permissionDecisionReason` is the documented carrier of "a
//!   reason" and is the one key name this file takes from outside the spec.
//! - three real `*.meta.json` files under this repo's `~/.claude/projects/` entry, read only
//!   to copy their shape into `fixtures/resume_guard/` (description text replaced, the
//!   worktree path replaced by the `@WT@` token). Nothing else there was read.
//!
//! Row to test map (S-G rows are the spec's Guard rows):
//! - S-G0 `sg0_*`, R3 `r3_*`; S-G1 `sg1_*`; S-G2 `sg2_*`; S-G3 `sg3_*`; S-G4 `sg4_*`;
//!   S-G5 `sg5_*`; S-G6 `sg6_*`; S-G7 `sg7_*`; S-G8 `sg8_*`; S-G10 `sg10_*`; R4 `r4_*`;
//!   the exit-2 write-failure criterion `r1_*`.
//! - S-G9 (the panic row) has NO test here: the spec makes it an in-crate test, as
//!   `cmd/puck/hook.rs` tests `guarded`. It belongs in a `#[cfg(test)] mod tests` of
//!   `cmd/puck/hook_resume.rs` and is the implementer's. A panic cannot be provoked through
//!   the binary by any input the spec allows.
//!
//! Hazards this file is built around:
//! - The test process runs inside a live agent worktree, so every spawn pins `current_dir` to
//!   a tempdir and `HOME` to a fixture directory.
//! - `PUCK_RESUME_GUARD_DISABLE` is removed from every child's environment before the
//!   test's own settings apply, so an ambient value cannot redden the suite.
//! - Every spawn is bounded at 10 s (kill, then fail), so a FIFO or a hang is a failed test
//!   and never a stuck suite.
//! - Spawns take `SPAWN` so a pipe end is not inherited by a child forked on a sibling test
//!   thread (the closed-stdout tests depend on the read end really being closed).

mod support;

use std::fs;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

/// The retired off switch, R-8: exported by tests only to prove neither verb reads it.
const DISABLE: &str = "PUCK_RESUME_GUARD_DISABLE";
/// The setting that replaced it (R-7), spelled once.
const SETTING: &str = "resume_guard_disable";
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
const AGENT: &str = "a02818fe6ab643c60";
const SID: &str = "5f2c7a10-1111-4222-8333-444455556666";
const BOUND: Duration = Duration::from_secs(10);

const RUNNING: &str = include_str!("fixtures/resume_guard/running.meta.json");
const FINISHED_KEPT: &str = include_str!("fixtures/resume_guard/finished_kept.meta.json");
const FINISHED_REMOVED: &str = include_str!("fixtures/resume_guard/finished_removed.meta.json");

static SPAWN: Mutex<()> = Mutex::new(());

fn spawn_guard() -> std::sync::MutexGuard<'static, ()> {
    SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Res {
    code: Option<i32>,
    out: String,
    err: String,
}

struct Fx {
    _tmp: TempDir,
    base: PathBuf,
}

impl Fx {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        fs::create_dir_all(base.join("home")).unwrap();
        fs::create_dir_all(base.join("proj")).unwrap();
        Self { _tmp: tmp, base }
    }

    /// DS-1, `$HOME/.config/<plugin>/home.toml` under the fixture `HOME`.
    fn ds1_path(&self) -> PathBuf {
        self.base
            .join("home")
            .join(".config")
            .join(PLUGIN)
            .join("home.toml")
    }

    fn ds1_path_text(&self) -> String {
        self.ds1_path().display().to_string()
    }

    fn put_ds1(&self, text: &str) {
        fs::create_dir_all(self.ds1_path().parent().unwrap()).unwrap();
        fs::write(self.ds1_path(), text).unwrap();
    }

    fn run_notice(&self) -> Res {
        self.exec(
            session_start().to_string().as_bytes(),
            &[],
            false,
            &["hook", "guard-off-notice"],
        )
    }

    fn proj(&self) -> PathBuf {
        self.base.join("proj")
    }

    fn transcript(&self) -> PathBuf {
        self.proj().join(format!("{SID}.jsonl"))
    }

    fn meta_dir(&self) -> PathBuf {
        self.proj().join(SID).join("subagents")
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.meta_dir().join(format!("agent-{id}.meta.json"))
    }

    fn put_meta(&self, id: &str, text: &str) {
        fs::create_dir_all(self.meta_dir()).unwrap();
        fs::write(self.meta_path(id), text).unwrap();
    }

    fn put_meta_json(&self, id: &str, v: &Value) {
        self.put_meta(id, &v.to_string());
    }

    /// A directory standing in for a kept worktree: `<base>/wt/<name>/.git` is a file, as
    /// in a linked worktree.
    fn worktree(&self, name: &str) -> PathBuf {
        let wt = self.base.join("wt").join(name);
        fs::create_dir_all(&wt).unwrap();
        fs::write(wt.join(".git"), "gitdir: /nonexistent/fixture\n").unwrap();
        wt
    }

    /// A real-shape meta file (`template`) with its worktree path rewritten to a live fixture
    /// worktree. Returns the worktree.
    fn put_template(&self, id: &str, template: &str) -> PathBuf {
        let wt = self.worktree(id);
        self.put_meta(id, &template.replace("@WT@", wt.to_str().unwrap()));
        wt
    }

    fn put_removed(&self, id: &str) {
        self.put_meta(id, FINISHED_REMOVED);
    }

    fn send(&self, to: &str, kind: Option<&str>) -> Value {
        let mut input = json!({"to": to, "message": "hello"});
        if let Some(k) = kind {
            input["recipient_kind"] = json!(k);
        }
        json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "SendMessage",
            "tool_input": input,
            "session_id": SID,
            "transcript_path": self.transcript().to_str().unwrap(),
            "cwd": self.base.to_str().unwrap(),
        })
    }

    fn agent_send(&self, id: &str) -> Value {
        self.send(id, Some("agent"))
    }

    fn run(&self, payload: &Value) -> Res {
        self.exec(
            payload.to_string().as_bytes(),
            &[],
            false,
            &["hook", "resume-guard"],
        )
    }

    fn run_env(&self, payload: &Value, env: &[(&str, &str)]) -> Res {
        self.exec(
            payload.to_string().as_bytes(),
            env,
            false,
            &["hook", "resume-guard"],
        )
    }

    fn run_raw(&self, stdin: &str) -> Res {
        self.exec(stdin.as_bytes(), &[], false, &["hook", "resume-guard"])
    }

    /// stdout's read end is closed before the child can write.
    fn run_closed_stdout(&self, payload: &Value) -> Res {
        self.exec(
            payload.to_string().as_bytes(),
            &[],
            true,
            &["hook", "resume-guard"],
        )
    }

    /// Spawns the built `puck`, bounded at 10 s: on expiry the child is killed and the test
    /// fails, so a hang cannot stick the suite.
    fn exec(&self, stdin: &[u8], env: &[(&str, &str)], close_stdout: bool, args: &[&str]) -> Res {
        let mut cmd = support::puck(Some(&self.base.join("home")), true);
        cmd.args(args)
            .current_dir(&self.base)
            .env_remove(DISABLE)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let guard = spawn_guard();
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
                panic!("`puck {args:?}` did not exit within {BOUND:?}: a hang, not a verdict");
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
}

/// What R-11 bars from model text, found in `text`: the setting, the retired variable's
/// prefix, an absolute path (`(^|[\s"'(=:])/[^\s/]`), `home.toml` and `.config`.
fn model_text_leak(text: &str) -> Option<&'static str> {
    if text.contains(SETTING) {
        return Some("the setting's name");
    }
    if text.contains("PUCK_") {
        return Some("PUCK_");
    }
    if text.contains("home.toml") {
        return Some("home.toml");
    }
    if text.contains(".config") {
        return Some(".config");
    }
    let chars: Vec<char> = text.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let after_boundary = i == 0
            || chars
                .get(i - 1)
                .is_some_and(|p| p.is_whitespace() || matches!(p, '"' | '\'' | '(' | '=' | ':'));
        let next = chars.get(i + 1);
        if *c == '/' && after_boundary && next.is_some_and(|n| !n.is_whitespace() && *n != '/') {
            return Some("an absolute path");
        }
    }
    None
}

/// R-7: text that reaches the model holds none of what `model_text_leak` finds.
fn assert_model_text_clean(text: &str, what: &str) {
    assert_eq!(
        model_text_leak(text),
        None,
        "{what}: model text must not leak the off switch: {text:?}"
    );
}

/// The leak matcher itself can fail: each seeded leak is found, each clean text is not.
#[test]
fn the_leak_matcher_finds_each_seeded_leak_and_passes_clean_text() {
    for leaking in [
        "set resume_guard_disable = true",
        "set PUCK_RESUME_GUARD_DISABLE=1",
        "edit /Users/x/y",
        "edit (/Users/x)",
        "path=/etc/x",
        "see \"/etc/x\"",
        "/etc/x first",
        "in home.toml",
        "in ~/.config/puck",
    ] {
        assert!(model_text_leak(leaking).is_some(), "{leaking:?}");
    }
    for clean in [
        "a person can turn the guard off",
        "re-send once, and if it persists tell the user",
        "payload keys seen: [tool_name, tool_input]",
        "a // b and c/d",
        "",
    ] {
        assert_eq!(model_text_leak(clean), None, "{clean:?}");
    }
}

/// Exit 0 and nothing on stdout.
fn assert_silent(r: &Res, what: &str) {
    assert_eq!(
        r.code,
        Some(0),
        "{what}: exit; stdout={:?} stderr={:?}",
        r.out,
        r.err
    );
    assert!(
        r.out.is_empty(),
        "{what}: stdout must be empty, got {:?}",
        r.out
    );
}

fn parse(r: &Res, what: &str) -> Value {
    assert_eq!(
        r.code,
        Some(0),
        "{what}: exit; stdout={:?} stderr={:?}",
        r.out,
        r.err
    );
    match serde_json::from_str::<Value>(&r.out) {
        Ok(v) => v,
        Err(e) => panic!("{what}: stdout is not one JSON value ({e}): {:?}", r.out),
    }
}

fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|c| find_key(c, key))),
        Value::Array(a) => a.iter().find_map(|c| find_key(c, key)),
        _ => None,
    }
}

/// Asserts a deny with decision id `id` and returns the reason.
fn denied(r: &Res, id: &str, what: &str) -> String {
    let v = parse(r, what);
    let hso = v.get("hookSpecificOutput");
    assert!(
        hso.is_some(),
        "{what}: no hookSpecificOutput in {:?}",
        r.out
    );
    let hso = hso.unwrap();
    assert_eq!(
        hso.get("permissionDecision"),
        Some(&json!("deny")),
        "{what}: permissionDecision in {:?}",
        r.out
    );
    assert_eq!(
        hso.get("hookEventName"),
        Some(&json!("PreToolUse")),
        "{what}: hookEventName in {:?}",
        r.out
    );
    let reason = hso
        .get("permissionDecisionReason")
        .and_then(Value::as_str)
        .unwrap_or("");
    let prefix = format!("puck resume-guard {id}:");
    assert!(
        reason.starts_with(&prefix),
        "{what}: reason must start with {prefix:?}, got {reason:?}"
    );
    reason.to_owned()
}

/// Asserts an allow that still speaks (a notice): exit 0, a JSON object, no
/// `permissionDecision` key anywhere. Returns the object.
fn allow_with_output(r: &Res, what: &str) -> Value {
    let v = parse(r, what);
    assert!(
        find_key(&v, "permissionDecision").is_none(),
        "{what}: an allow must not emit permissionDecision; got {:?}",
        r.out
    );
    if let Some(hso) = v.get("hookSpecificOutput") {
        assert_eq!(
            hso.get("hookEventName"),
            Some(&json!("PreToolUse")),
            "{what}: every emitted hookSpecificOutput carries hookEventName; got {:?}",
            r.out
        );
    }
    v
}

fn system_message(v: &Value) -> String {
    find_key(v, "systemMessage")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn assert_flat(reason: &str, what: &str) {
    for c in reason.chars() {
        assert!(
            !(c.is_control()
                || matches!(c, '\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'..='\u{200f}' | '\u{feff}')),
            "{what}: hostile character {c:?} survived into {reason:?}"
        );
    }
}

fn is_root() -> bool {
    // SAFETY: geteuid takes no arguments and touches no memory.
    unsafe { libc::geteuid() == 0 }
}

fn mkfifo(path: &Path) {
    let c = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: `c` is a valid NUL-terminated path that outlives the call.
    let rc = unsafe { libc::mkfifo(c.as_ptr(), 0o600) };
    assert_eq!(rc, 0, "mkfifo {path:?}");
}

// ── R-7 / S-G0: the waiver, read first ──

/// R-7 criterion 2, S-G0 with a meta file: DS-1 `resume_guard_disable = true` allows, with NO
/// `permissionDecision` key. The `systemMessage` names the setting; `additionalContext` (model
/// text) names neither the setting nor a path, and says a person turned the guard off.
#[test]
fn sg0_waiver_on_a_send_with_a_meta_file() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fx.put_ds1("resume_guard_disable = true\n");
    let r = fx.run(&fx.send(AGENT, None));
    let v = allow_with_output(&r, "S-G0, meta present");
    assert!(
        system_message(&v).contains(SETTING),
        "systemMessage must name the setting: {:?}",
        r.out
    );
    let ctx = find_key(&v, "additionalContext")
        .and_then(Value::as_str)
        .unwrap_or("");
    assert!(
        ctx.contains("person"),
        "additionalContext says a person turned it off: {:?}",
        r.out
    );
    assert_model_text_clean(ctx, "S-G0 additionalContext");
}

/// S-G0 on a kind `agent` send with no meta file: the same waiver output.
#[test]
fn sg0_waiver_on_kind_agent_without_a_meta_file() {
    let fx = Fx::new();
    fx.put_ds1("resume_guard_disable = true\n");
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "S-G0, kind agent");
    assert!(system_message(&v).contains(SETTING), "{:?}", r.out);
    let ctx = find_key(&v, "additionalContext")
        .and_then(Value::as_str)
        .unwrap_or("");
    assert!(!ctx.is_empty(), "{:?}", r.out);
    assert_model_text_clean(ctx, "S-G0 additionalContext");
}

/// S-G0 for a peer addressed by name: silent.
#[test]
fn sg0_silent_for_a_named_peer() {
    let fx = Fx::new();
    fx.put_ds1("resume_guard_disable = true\n");
    assert_silent(&fx.run(&fx.send("Otherpuck", None)), "S-G0, name peer");
}

/// S-G0 for a `uds:` peer: silent.
#[test]
fn sg0_silent_for_a_uds_peer() {
    let fx = Fx::new();
    fx.put_ds1("resume_guard_disable = true\n");
    let r = fx.run(&fx.send("uds:/tmp/peer.sock", Some("session")));
    assert_silent(&r, "S-G0, uds peer");
}

/// S-G0 is read FIRST: unparseable stdin with the guard off is not S-G1's deny.
#[test]
fn sg0_is_read_before_the_payload_shape_row() {
    let fx = Fx::new();
    fx.put_ds1("resume_guard_disable = true\n");
    let r = fx.run_raw("not json at all\n");
    assert_eq!(r.code, Some(0), "stdout={:?} stderr={:?}", r.out, r.err);
    assert!(
        !r.out.contains(SETTING),
        "no waiver on a payload that is not such a send: {:?}",
        r.out
    );
    assert!(
        !r.out.contains("deny"),
        "no deny with the guard off: {:?}",
        r.out
    );
}

/// S-G0 is read first: a non-SendMessage call with the guard off emits no decision.
#[test]
fn sg0_non_sendmessage_with_the_guard_off_emits_no_decision() {
    let fx = Fx::new();
    fx.put_ds1("resume_guard_disable = true\n");
    let p = json!({"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"ls"},"session_id":SID});
    let r = fx.run(&p);
    assert_eq!(r.code, Some(0), "{:?}", r.err);
    assert!(!r.out.contains("permissionDecision"), "{:?}", r.out);
}

/// R-7: `false`, and a DS-1 that does not mention the setting, each leave the guard on.
#[test]
fn r7_false_and_default_leave_the_guard_on() {
    for ds1 in [
        Some("resume_guard_disable = false\n"),
        Some("stash_stops = 3\n"),
        Some(""),
        None,
    ] {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        if let Some(text) = ds1 {
            fx.put_ds1(text);
        }
        denied(
            &fx.run(&fx.send(AGENT, None)),
            "removed-worktree",
            &format!("DS-1 {ds1:?}"),
        );
    }
}

/// R-7 criterion 4 and the spelling rule of R-1's grammar: a value that is not the boolean
/// `true` is a content error, so the guard stays on, for every spelling the retired variable
/// used to accept.
#[test]
fn r7_the_retired_spellings_do_not_turn_the_guard_off() {
    for value in ["\"yes\"", "\"true\"", "\"1\"", "1", "\"TRUE\""] {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        fx.put_ds1(&format!("resume_guard_disable = {value}\n"));
        denied(
            &fx.run(&fx.send(AGENT, None)),
            "removed-worktree",
            &format!("resume_guard_disable = {value}"),
        );
    }
}

/// R-7 criterion 4: `"yes"` leaves S-G6 denying, and `guard-off-notice` prints ONE
/// `systemMessage` holding DS-1's path and the setting.
#[test]
fn r7_a_string_value_denies_and_the_notice_names_the_cause() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fx.put_ds1("resume_guard_disable = \"yes\"\n");
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "removed-worktree",
        "\"yes\" denies",
    );
    let r = fx.run_notice();
    let v = parse(&r, "guard-off-notice, \"yes\"");
    let msg = system_message(&v);
    assert!(msg.contains(SETTING), "{msg:?}");
    assert!(msg.contains(&fx.ds1_path_text()), "{msg:?}");
    assert_eq!(r.out.trim().lines().count(), 1, "one message: {:?}", r.out);
}

/// R-7 criterion 3: DS-1 holding `resume_guard_disable = true` and, on line 3, a bad
/// `stash_stops`: the send is denied, and `guard-off-notice` prints one `systemMessage`
/// naming `stash_stops`. The error anywhere in the file wins over the `true`.
#[test]
fn r7_an_error_elsewhere_in_the_file_leaves_the_guard_on() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fx.put_ds1("resume_guard_disable = true\n\nstash_stops = \"x\"\n");
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "removed-worktree",
        "true beside a bad stash_stops",
    );
    let r = fx.run_notice();
    let v = parse(&r, "guard-off-notice, bad stash_stops");
    let msg = system_message(&v);
    assert!(msg.contains("stash_stops"), "{msg:?}");
    assert_eq!(r.out.trim().lines().count(), 1, "one message: {:?}", r.out);
}

/// R-7 criterion 5: DS-1 a FIFO with no writer denies within the 10 s bound, and the notice
/// still comes back within it.
#[test]
fn r7_a_fifo_at_ds1_denies_without_hanging() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fs::create_dir_all(fx.ds1_path().parent().unwrap()).unwrap();
    mkfifo(&fx.ds1_path());
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "removed-worktree",
        "FIFO DS-1",
    );
    let r = fx.run_notice();
    let v = parse(&r, "guard-off-notice, FIFO DS-1");
    assert!(system_message(&v).contains(SETTING), "{:?}", r.out);
}

/// R-7 criterion 6, R-8: no DS-1 and `PUCK_RESUME_GUARD_DISABLE=1` exported: the send is
/// denied and `guard-off-notice` is silent, so neither verb reads the variable.
#[test]
fn r7_the_retired_variable_is_not_read() {
    for value in ["1", "true", "yes"] {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        let r = fx.run_env(&fx.send(AGENT, None), &[(DISABLE, value)]);
        denied(&r, "removed-worktree", &format!("{DISABLE}={value}"));
        let n = fx.exec(
            session_start().to_string().as_bytes(),
            &[(DISABLE, value)],
            false,
            &["hook", "guard-off-notice"],
        );
        assert_silent(&n, &format!("guard-off-notice, {DISABLE}={value}"));
    }
}

fn session_start() -> Value {
    json!({"hook_event_name":"SessionStart","source":"startup","session_id":SID,"cwd":"/nonexistent/nope"})
}

/// R-7 criterion 2: `guard-off-notice` prints one `systemMessage` naming the setting and DS-1's
/// path while `resume_guard_disable = true`.
#[test]
fn r7_guard_off_notice_prints_when_set() {
    let fx = Fx::new();
    fx.put_ds1("resume_guard_disable = true\n");
    let r = fx.run_notice();
    let v = parse(&r, "guard-off-notice, set");
    let msg = system_message(&v);
    assert!(msg.contains(SETTING), "{msg:?}");
    assert!(msg.contains(&fx.ds1_path_text()), "{msg:?}");
    assert_eq!(r.out.trim().lines().count(), 1, "one message: {:?}", r.out);
}

/// R-7: false or default, `guard-off-notice` prints nothing and exits 0.
#[test]
fn r7_guard_off_notice_silent_when_on() {
    for ds1 in [None, Some("resume_guard_disable = false\n"), Some("")] {
        let fx = Fx::new();
        if let Some(text) = ds1 {
            fx.put_ds1(text);
        }
        assert_silent(&fx.run_notice(), &format!("guard-off-notice, DS-1 {ds1:?}"));
    }
}

/// R-7 (error polarity): the table over every resolver outcome, through both verbs. Each row
/// is one DS-1 and what the resolver does with it; the guard is on for every row but `true`,
/// and `guard-off-notice` speaks for every error row and the off row, naming the setting.
#[test]
fn r7_error_polarity_over_every_resolver_outcome() {
    // (name, DS-1 text, guard off, notice says something)
    let table: [(&str, &str, bool, bool); 10] = [
        ("true", "resume_guard_disable = true\n", true, true),
        ("false", "resume_guard_disable = false\n", false, false),
        ("absent key", "stash_stops = 3\n", false, false),
        (
            "string value",
            "resume_guard_disable = \"true\"\n",
            false,
            true,
        ),
        ("integer value", "resume_guard_disable = 1\n", false, true),
        ("bad toml", "resume_guard_disable = \n", false, true),
        (
            "unknown key",
            "resume_guard_disable = true\nnot_a_setting = 1\n",
            false,
            true,
        ),
        (
            "bad toml (duplicate key, a parse error like the row above)",
            "resume_guard_disable = true\nresume_guard_disable = false\n",
            false,
            true,
        ),
        (
            "bad other key",
            "resume_guard_disable = true\nstash_stops = \"x\"\n",
            false,
            true,
        ),
        (
            "control byte",
            "resume_guard_disable = true\n\u{0}\n",
            false,
            true,
        ),
    ];
    for (name, ds1, off, speaks) in table {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        fx.put_ds1(ds1);
        let r = fx.run(&fx.send(AGENT, None));
        if off {
            allow_with_output(&r, name);
        } else {
            denied(&r, "removed-worktree", name);
        }
        let n = fx.run_notice();
        if speaks {
            let msg = system_message(&parse(&n, name));
            assert!(msg.contains(SETTING), "{name}: {msg:?}");
            assert_eq!(n.out.trim().lines().count(), 1, "{name}: {:?}", n.out);
        } else {
            assert_silent(&n, name);
        }
    }
}

/// R-7 (error polarity), a read error: DS-1 a directory, the guard stays on.
#[test]
fn r7_an_unreadable_ds1_leaves_the_guard_on() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fs::create_dir_all(fx.ds1_path()).unwrap();
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "removed-worktree",
        "DS-1 is a directory",
    );
    let v = parse(&fx.run_notice(), "guard-off-notice, DS-1 a directory");
    assert!(system_message(&v).contains(SETTING));
}

/// R-7 criterion 1: over S-G0 to S-G10, no deny reason holds the setting, `PUCK_` or R-11's three
/// patterns, and each deny from S-G1, S-G3, S-G5, S-G7 and S-G9 carries a `systemMessage`
/// holding the setting and DS-1's path. A property over every deny row the black box reaches
/// (S-G9, the panic row, is the in-crate test of `hook_resume.rs`).
#[test]
fn r7_no_deny_reason_leaks_the_off_switch_and_the_hinted_rows_carry_it_beside() {
    // (row, expected id, stdin, needs the hint in systemMessage)
    for (row, id, hinted, build) in deny_rows() {
        let fx = Fx::new();
        let stdin = build(&fx);
        let r = fx.run_raw(&stdin);
        let reason = denied(&r, id, row);
        assert_model_text_clean(&reason, row);
        let v = parse(&r, row);
        if hinted {
            // R-7 / S-G1: the model text says a person can turn the guard off; the how is in
            // systemMessage, beside it.
            assert!(
                reason.contains(PERSON_TEXT),
                "{row}: reason must say {PERSON_TEXT:?}: {reason:?}"
            );
            let msg = system_message(&v);
            assert!(msg.contains(SETTING), "{row}: {msg:?}");
            assert!(msg.contains(&fx.ds1_path_text()), "{row}: {msg:?}");
            // The guard is on here, so the hint is the "how to turn it off" text and never the
            // waiver's "not checked" text (a hint and a waiver swapped would pass the checks above).
            assert!(msg.contains("To turn it off"), "{row}: {msg:?}");
            assert!(!msg.contains("not checked"), "{row}: {msg:?}");
        }
    }
    assert!(deny_rows().len() >= 12, "the row table shrank");
}

/// What R-7 has a hinted deny's model text say instead of the switch's name.
const PERSON_TEXT: &str = "a person can turn the guard off";

type RowBuilder = fn(&Fx) -> String;

/// Every deny the built binary can be driven to, by spec row.
fn deny_rows() -> Vec<(&'static str, &'static str, bool, RowBuilder)> {
    vec![
        ("S-G1 not JSON", "payload-shape", true, |_| {
            "not json".to_owned()
        }),
        ("S-G1 empty stdin", "payload-shape", true, |_| String::new()),
        ("S-G1 no tool_name", "payload-shape", true, |fx| {
            let mut p = fx.agent_send(AGENT);
            p.as_object_mut().unwrap().remove("tool_name");
            p.to_string()
        }),
        ("S-G1 no to", "payload-shape", true, |fx| {
            let mut p = fx.agent_send(AGENT);
            p["tool_input"].as_object_mut().unwrap().remove("to");
            p.to_string()
        }),
        ("S-G3 kind agent, no meta", "no-meta", true, |fx| {
            fx.agent_send(AGENT).to_string()
        }),
        ("S-G3 unusable to", "no-meta", true, |fx| {
            fx.agent_send("../evil").to_string()
        }),
        ("S-G5 not JSON", "meta-unreadable", true, |fx| {
            fx.put_meta(AGENT, "{not json");
            fx.send(AGENT, None).to_string()
        }),
        ("S-G5 wrong type", "meta-unreadable", true, |fx| {
            fx.put_meta_json(AGENT, &json!({"worktreeCleanlyRemoved": "yes"}));
            fx.send(AGENT, None).to_string()
        }),
        ("S-G5 FIFO", "meta-unreadable", true, |fx| {
            fs::create_dir_all(fx.meta_dir()).unwrap();
            mkfifo(&fx.meta_path(AGENT));
            fx.send(AGENT, None).to_string()
        }),
        ("S-G5 oversize", "meta-unreadable", true, |fx| {
            fx.put_meta(AGENT, &" ".repeat(70 * 1024));
            fx.send(AGENT, None).to_string()
        }),
        ("S-G6 removed", "removed-worktree", false, |fx| {
            fx.put_removed(AGENT);
            fx.send(AGENT, None).to_string()
        }),
        ("S-G7 renamed fields", "meta-shape", true, |fx| {
            fx.put_meta_json(AGENT, &json!({"worktreeDir": "x", "finished": true}));
            fx.send(AGENT, None).to_string()
        }),
        ("S-G8 dead path", "worktree-gone", false, |fx| {
            fx.put_meta_json(
                AGENT,
                &json!({"spawnedWithWorktree": true, "worktreePath": "/nonexistent/wt"}),
            );
            fx.send(AGENT, None).to_string()
        }),
    ]
}

// ── S-G1: payload shape ──

fn sg1_deny(r: &Res, what: &str) -> String {
    let reason = denied(r, "payload-shape", what);
    assert_model_text_clean(&reason, what);
    reason
}

/// S-G1: stdin that is not a JSON object denies `payload-shape` (CI1: cannot evaluate).
#[test]
fn sg1_stdin_not_a_json_object() {
    for stdin in [
        "not json at all\n",
        "",
        "[]",
        "\"x\"",
        "null",
        "42",
        "{\"tool_name\":",
    ] {
        let fx = Fx::new();
        sg1_deny(&fx.run_raw(stdin), &format!("stdin {stdin:?}"));
    }
}

/// S-G1: `tool_name` absent denies, even with a perfectly good `to`.
#[test]
fn sg1_tool_name_absent() {
    let fx = Fx::new();
    let mut p = fx.agent_send(AGENT);
    p.as_object_mut().unwrap().remove("tool_name");
    sg1_deny(&fx.run(&p), "tool_name absent");
}

/// S-G1: a SendMessage whose `to` is absent denies.
#[test]
fn sg1_sendmessage_without_to() {
    let fx = Fx::new();
    let mut p = fx.agent_send(AGENT);
    p["tool_input"].as_object_mut().unwrap().remove("to");
    sg1_deny(&fx.run(&p), "to absent");
}

/// S-G1: a SendMessage whose `to` is not a string denies, whatever else it is.
#[test]
fn sg1_sendmessage_with_a_non_string_to() {
    for bad in [
        json!(5),
        json!(null),
        json!({"a":1}),
        json!(["x"]),
        json!(true),
    ] {
        let fx = Fx::new();
        let mut p = fx.agent_send(AGENT);
        p["tool_input"]["to"] = bad.clone();
        sg1_deny(&fx.run(&p), &format!("to = {bad}"));
    }
}

/// S-G1: a SendMessage with no `tool_input`, or one that is not an object, denies.
#[test]
fn sg1_sendmessage_without_a_usable_tool_input() {
    for bad in [None, Some(json!("to=x")), Some(json!([1]))] {
        let fx = Fx::new();
        let mut p = fx.agent_send(AGENT);
        match &bad {
            None => {
                p.as_object_mut().unwrap().remove("tool_input");
            }
            Some(v) => p["tool_input"] = v.clone(),
        }
        sg1_deny(&fx.run(&p), &format!("tool_input = {bad:?}"));
    }
}

/// S-G1: the reason names the payload keys seen (names only, never values).
#[test]
fn sg1_reason_names_the_keys_and_never_the_values() {
    let fx = Fx::new();
    let p = json!({"zz_marker_key": "SECRET-VALUE-9f3a", "another_key": {"nested_key": 1}});
    let first = sg1_deny(&fx.run(&p), "keys seen");
    assert!(
        first.contains("zz_marker_key") && first.contains("another_key"),
        "{first:?}"
    );
    assert!(
        !first.contains("SECRET-VALUE-9f3a"),
        "a value leaked (top level): {first:?}"
    );
    assert!(
        first.to_lowercase().contains("guard"),
        "says it is a guard problem: {first:?}"
    );
    // A tool_input that is an object contributes its keys too (a harness rename of `to`
    // lands there), still names only.
    let p = json!({"tool_name": "SendMessage", "tool_input": {"zz_inner_key": "SECRET-VALUE-9f3a", "message": "m"}});
    let second = sg1_deny(&fx.run(&p), "tool_input keys seen");
    assert!(
        second.contains("zz_inner_key") && second.contains("tool_input"),
        "{second:?}"
    );
    assert!(
        !second.contains("SECRET-VALUE-9f3a"),
        "a value leaked (tool_input): {second:?}"
    );
}

/// S-G1 / R1: key names pass `flatten`: newline, escape and bidi characters become spaces.
#[test]
fn sg1_hostile_key_names_are_flattened() {
    let fx = Fx::new();
    let mut m = serde_json::Map::new();
    m.insert("evil\nkey\u{1b}[31m\u{202e}tail".to_owned(), json!(1));
    let r = fx.run_raw(&Value::Object(m).to_string());
    let reason = sg1_deny(&r, "hostile key");
    assert_flat(&reason, "hostile key");
    assert!(
        reason.contains("evil") && reason.contains("tail"),
        "the key is still named: {reason:?}"
    );
}

/// R1: at most 20 key names in a reason, however many the payload carries.
#[test]
fn sg1_at_most_twenty_keys_are_named() {
    let fx = Fx::new();
    let mut m = serde_json::Map::new();
    for i in 0..40 {
        m.insert(format!("zkq{i:02}"), json!(i));
    }
    let r = fx.run_raw(&Value::Object(m).to_string());
    let reason = sg1_deny(&r, "40 keys");
    let n = reason.matches("zkq").count();
    assert!(
        (1..=20).contains(&n),
        "{n} of 40 keys named; want 1..=20: {reason:?}"
    );
}

/// R1: each key name is cut at 64 characters.
#[test]
fn sg1_each_key_is_cut_at_sixty_four_characters() {
    let fx = Fx::new();
    let mut m = serde_json::Map::new();
    m.insert("Q".repeat(200), json!(1));
    let reason = sg1_deny(&fx.run_raw(&Value::Object(m).to_string()), "long key");
    assert!(
        reason.contains(&"Q".repeat(64)),
        "64 characters kept: {reason:?}"
    );
    assert!(!reason.contains(&"Q".repeat(65)), "cut at 64: {reason:?}");
}

/// R1: the cut counts characters, not bytes (a multi-byte key is not split mid-character).
#[test]
fn sg1_the_cut_does_not_split_a_multibyte_character() {
    let fx = Fx::new();
    let mut m = serde_json::Map::new();
    m.insert("é".repeat(200), json!(1));
    let r = fx.run_raw(&Value::Object(m).to_string());
    let reason = sg1_deny(&r, "long multibyte key");
    assert!(
        reason.contains(&"é".repeat(64)),
        "64 characters kept: {reason:?}"
    );
    assert!(!reason.contains(&"é".repeat(65)), "cut at 64: {reason:?}");
}

// ── S-G2: not a SendMessage ──

/// S-G2: a non-SendMessage payload with no `to` reaches S-G2 (silent allow), NOT S-G1.
#[test]
fn sg2_non_sendmessage_without_to_is_a_silent_allow() {
    let fx = Fx::new();
    let p =
        json!({"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"ls"}});
    assert_silent(&fx.run(&p), "Bash, no to, no session");
}

/// S-G2: S-G1's `to` condition applies only to SendMessage.
#[test]
fn sg2_non_sendmessage_with_a_non_string_to_is_silent() {
    let fx = Fx::new();
    let p = json!({"tool_name":"Bash","tool_input":{"to":5}});
    assert_silent(&fx.run(&p), "Bash, numeric to");
}

/// S-G2: a tool name that is not exactly `SendMessage` is outside the control.
#[test]
fn sg2_near_miss_tool_names_are_outside_the_control() {
    for name in ["sendmessage", "SendMessage ", "SendMessages", "Agent"] {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        let mut p = fx.agent_send(AGENT);
        p["tool_name"] = json!(name);
        assert_silent(&fx.run(&p), &format!("tool_name {name:?}"));
    }
}

// ── S-G3 / S-G4: no usable meta file ──

/// S-G3: no meta file, kind `agent`, `to` not `main`: deny `no-meta`, naming keys and variable.
#[test]
fn sg3_no_meta_file_with_kind_agent_denies() {
    let fx = Fx::new();
    let mut p = fx.agent_send(AGENT);
    p["tool_input"]["zz_inner_key"] = json!("SECRET-VALUE-9f3a");
    let reason = denied(&fx.run(&p), "no-meta", "S-G3");
    assert_model_text_clean(&reason, "S-G3");
    assert!(
        reason.contains("zz_inner_key") && reason.contains("recipient_kind"),
        "tool_input's key names are seen too: {reason:?}"
    );
    assert!(
        !reason.contains("SECRET-VALUE-9f3a"),
        "values never appear: {reason:?}"
    );
    for key in ["tool_name", "tool_input", "session_id", "transcript_path"] {
        assert!(
            reason.contains(key),
            "reason must name payload key {key}: {reason:?}"
        );
    }
    assert!(!reason.contains(SID), "values never appear: {reason:?}");
}

/// S-G3/S-G4: `to:"main"` with kind `agent` allows, silently, with no file.
#[test]
fn sg4_main_with_kind_agent_is_a_silent_allow() {
    let fx = Fx::new();
    assert_silent(&fx.run(&fx.agent_send("main")), "main, kind agent");
}

/// R1: the `main` match is exact; `Main`, `main ` and neighbours with kind `agent` deny `no-meta`.
#[test]
fn sg3_main_is_matched_exactly() {
    for to in ["Main", "main ", " main", "MAIN", "main\n", "mainx"] {
        let fx = Fx::new();
        denied(
            &fx.run(&fx.agent_send(to)),
            "no-meta",
            &format!("to {to:?}"),
        );
    }
}

/// S-G4: `main` with no kind is a silent allow too.
#[test]
fn sg4_main_without_a_kind_is_a_silent_allow() {
    let fx = Fx::new();
    assert_silent(&fx.run(&fx.send("main", None)), "main, no kind");
}

/// S-G4: a peer addressed by name, no kind, no file.
#[test]
fn sg4_named_peer_without_a_file() {
    let fx = Fx::new();
    assert_silent(&fx.run(&fx.send("Otherpuck", None)), "name peer");
}

/// S-G4: a `uds:` peer.
#[test]
fn sg4_uds_peer() {
    let fx = Fx::new();
    assert_silent(
        &fx.run(&fx.send("uds:/tmp/peer.sock", Some("session"))),
        "uds peer",
    );
}

/// S-G4: a valid id with no kind and no file is a silent allow (kind only splits S-G3 from S-G4).
#[test]
fn sg4_valid_id_without_kind_and_without_file() {
    let fx = Fx::new();
    assert_silent(&fx.run(&fx.send(AGENT, None)), "id, no kind, no file");
}

/// FACT-3: the FILE decides membership, never the kind. No kind, removed meta file: denied.
#[test]
fn sg4_a_meta_file_decides_even_with_no_kind() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "removed-worktree",
        "no kind, file present",
    );
}

/// R1: a `to` outside `is_agent_id` (6 to 64 ASCII alphanumerics) with kind `agent` is S-G3.
#[test]
fn sg3_to_outside_the_id_grammar_with_kind_agent() {
    let long = "a".repeat(65);
    for to in [
        "short",
        long.as_str(),
        "abc-def-ghi",
        "abc def ghi",
        "ab.cd.ef",
        "ábcdéf",
        "../../x",
        "agent-abc123",
        "a/b/c/d/e/f",
    ] {
        let fx = Fx::new();
        denied(
            &fx.run(&fx.agent_send(to)),
            "no-meta",
            &format!("to {to:?}"),
        );
    }
}

/// R1: `to:"../../x"` opens nothing. A removed-flag file planted where a naive join would
/// land must not be read: kind `agent` is `no-meta`, not `removed-worktree`.
#[test]
fn sg3_a_traversing_to_opens_nothing() {
    let fx = Fx::new();
    // <sid>/subagents/agent-../../x.meta.json resolves, if "agent-.." exists, to subagents/x.meta.json
    fs::create_dir_all(fx.meta_dir().join("agent-..")).unwrap();
    fs::write(fx.meta_dir().join("x.meta.json"), FINISHED_REMOVED).unwrap();
    denied(
        &fx.run(&fx.agent_send("../../x")),
        "no-meta",
        "traversing to, kind agent",
    );
}

/// R1: the same `to` with no kind is S-G4: a silent allow, and still nothing opened.
#[test]
fn sg4_a_traversing_to_without_kind_is_a_silent_allow() {
    let fx = Fx::new();
    fs::create_dir_all(fx.meta_dir().join("agent-..")).unwrap();
    fs::write(fx.meta_dir().join("x.meta.json"), FINISHED_REMOVED).unwrap();
    assert_silent(&fx.run(&fx.send("../../x", None)), "traversing to, no kind");
}

/// R1: a `session_id` outside `[A-Za-z0-9-]{1,64}` composes nothing: kind `agent` is `no-meta`.
/// The traversal value has a removed-flag file planted where it would resolve.
#[test]
fn sg3_an_unusable_session_id_composes_nothing() {
    let sixty_five = "s".repeat(65);
    for sid in [
        Some(json!("")),
        Some(json!("../evil")),
        Some(json!("a/b")),
        Some(json!(sixty_five)),
        Some(json!("sp ace")),
        Some(json!("dot.dot")),
        Some(json!(5)),
        None,
    ] {
        let fx = Fx::new();
        let evil = fx.base.join("evil/subagents");
        fs::create_dir_all(&evil).unwrap();
        fs::write(
            evil.join(format!("agent-{AGENT}.meta.json")),
            FINISHED_REMOVED,
        )
        .unwrap();
        fx.put_removed(AGENT);
        let mut p = fx.agent_send(AGENT);
        match &sid {
            Some(v) => p["session_id"] = v.clone(),
            None => {
                p.as_object_mut().unwrap().remove("session_id");
            }
        }
        if let Some(Value::String(s)) = &sid
            && s == "../evil"
        {
            p["transcript_path"] = json!(fx.proj().join("../evil.jsonl").to_str().unwrap());
        }
        denied(&fx.run(&p), "no-meta", &format!("session_id {sid:?}"));
    }
}

/// R1: the grammar's edges are usable. A 64-character `session_id` and 6 and 64 character
/// ids reach their files (a kept worktree: silent allow). Catches an off-by-one on either end.
#[test]
fn sg10_grammar_boundaries_are_usable() {
    let sid64 = format!("{}{}", "s".repeat(63), "-");
    for (sid, to) in [
        (SID.to_owned(), "abcdef".to_owned()),
        (SID.to_owned(), "b".repeat(64)),
        (sid64.clone(), AGENT.to_owned()),
    ] {
        let fx = Fx::new();
        let dir = fx.proj().join(&sid).join("subagents");
        fs::create_dir_all(&dir).unwrap();
        let wt = fx.worktree("edge");
        let text = FINISHED_KEPT.replace("@WT@", wt.to_str().unwrap());
        fs::write(dir.join(format!("agent-{to}.meta.json")), &text).unwrap();
        // The removed flag proves the file was read: flip it and the same send must deny.
        let mut p = fx.agent_send(&to);
        p["session_id"] = json!(sid);
        p["transcript_path"] = json!(fx.proj().join(format!("{sid}.jsonl")).to_str().unwrap());
        assert_silent(
            &fx.run(&p),
            &format!("sid {} chars, to {} chars", sid.len(), to.len()),
        );
        fs::write(dir.join(format!("agent-{to}.meta.json")), FINISHED_REMOVED).unwrap();
        denied(
            &fx.run(&p),
            "removed-worktree",
            &format!("read proof, sid {} chars, to {} chars", sid.len(), to.len()),
        );
    }
}

/// R1: a relative `transcript_path` is unusable even when it would resolve to the same
/// directory from the child's working directory.
#[test]
fn sg3_a_relative_transcript_path_is_unusable() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    let mut p = fx.agent_send(AGENT);
    p["transcript_path"] = json!(format!("proj/{SID}.jsonl"));
    denied(
        &fx.run(&p),
        "no-meta",
        "relative transcript_path, cwd = fixture base",
    );
}

/// R1: the `transcript_path` basename must be `<session_id>.jsonl`.
#[test]
fn sg3_a_wrong_transcript_basename_is_unusable() {
    for base in [
        "other.jsonl".to_owned(),
        format!("{SID}.json"),
        SID.to_owned(),
        format!("{SID}.jsonl.bak"),
        format!("x{SID}.jsonl"),
    ] {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        let mut p = fx.agent_send(AGENT);
        p["transcript_path"] = json!(fx.proj().join(&base).to_str().unwrap());
        denied(
            &fx.run(&p),
            "no-meta",
            &format!("transcript basename {base:?}"),
        );
    }
}

/// R1: `transcript_path` absent or not a string is unusable.
#[test]
fn sg3_a_missing_or_mistyped_transcript_path_is_unusable() {
    for bad in [None, Some(json!(5)), Some(json!(null)), Some(json!(["x"]))] {
        let fx = Fx::new();
        fx.put_removed(AGENT);
        let mut p = fx.agent_send(AGENT);
        match &bad {
            None => {
                p.as_object_mut().unwrap().remove("transcript_path");
            }
            Some(v) => p["transcript_path"] = v.clone(),
        }
        denied(&fx.run(&p), "no-meta", &format!("transcript_path {bad:?}"));
    }
}

/// Spec, "Actors and inputs": the transcript feeds nothing. A FIFO standing at
/// `transcript_path` hangs any build that opens it; the 10 s bound turns that into a failure.
#[test]
fn sg10_the_transcript_is_never_opened() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    mkfifo(&fx.transcript());
    assert_silent(&fx.run(&fx.agent_send(AGENT)), "transcript path is a FIFO");
}

/// S-G3 and S-G4 carry the same row for an unusable `session_id` with no kind: silent.
#[test]
fn sg4_an_unusable_session_id_without_kind_is_a_silent_allow() {
    let fx = Fx::new();
    let mut p = fx.send(AGENT, None);
    p["session_id"] = json!("../evil");
    assert_silent(&fx.run(&p), "unusable session_id, no kind");
}

// ── S-G5: unreadable ──

fn sg5(r: &Res, what: &str) -> String {
    let reason = denied(r, "meta-unreadable", what);
    assert_model_text_clean(&reason, what);
    reason
}

/// S-G5: unparseable, empty and torn files.
#[test]
fn sg5_unparseable_files() {
    let torn = FINISHED_KEPT.chars().take(100).collect::<String>();
    for (label, text) in [
        ("not json", "{not json".to_owned()),
        ("empty", String::new()),
        ("torn", torn),
    ] {
        let fx = Fx::new();
        fx.put_meta(AGENT, &text);
        sg5(&fx.run(&fx.send(AGENT, None)), label);
    }
}

/// S-G5: a read field of the wrong type, `worktreePath` relative included. Kind is not consulted.
#[test]
fn sg5_a_read_field_of_the_wrong_type() {
    let cases = [
        (
            "removed flag as a string",
            json!({"worktreeCleanlyRemoved": "true"}),
        ),
        (
            "removed flag as a number",
            json!({"worktreeCleanlyRemoved": 1}),
        ),
        (
            "removed flag as null",
            json!({"worktreeCleanlyRemoved": null}),
        ),
        (
            "spawned flag as null",
            json!({"spawnedWithWorktree": null, "worktreePath": "/x"}),
        ),
        (
            "spawned flag as a number",
            json!({"spawnedWithWorktree": 1, "worktreePath": "/x"}),
        ),
        (
            "worktreePath as a number",
            json!({"spawnedWithWorktree": true, "worktreePath": 5}),
        ),
        (
            "worktreePath relative",
            json!({"spawnedWithWorktree": true, "worktreePath": "wt/relative"}),
        ),
        (
            "worktreePath empty",
            json!({"spawnedWithWorktree": true, "worktreePath": ""}),
        ),
    ];
    for (label, v) in cases {
        let fx = Fx::new();
        fx.put_meta_json(AGENT, &v);
        sg5(&fx.run(&fx.send(AGENT, None)), label);
    }
}

/// S-G5 precedes S-G6: a malformed removal flag is not read as removal.
#[test]
fn sg5_precedes_the_removed_row() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"worktreeCleanlyRemoved": "true", "finished": true}),
    );
    sg5(
        &fx.run(&fx.agent_send(AGENT)),
        "string removal flag, kind agent",
    );
}

/// R1: a FIFO at the meta path fails as `meta-unreadable` WITHOUT hanging, with or without a kind.
#[test]
fn sg5_a_fifo_is_unreadable_and_does_not_hang() {
    for kind in [Some("agent"), None] {
        let fx = Fx::new();
        fs::create_dir_all(fx.meta_dir()).unwrap();
        mkfifo(&fx.meta_path(AGENT));
        let reason = sg5(
            &fx.run(&fx.send(AGENT, kind)),
            &format!("FIFO, kind {kind:?}"),
        );
        assert!(
            reason.contains("not a regular file"),
            "the reason says why (fstat arm): {reason:?}"
        );
    }
}

/// R1: a symlink at the meta path is `meta-unreadable` (`O_NOFOLLOW`), even to a valid file.
#[test]
fn sg5_a_symlink_to_a_valid_meta_file_is_unreadable() {
    let fx = Fx::new();
    let wt = fx.worktree("link");
    let real = fx.base.join("real.meta.json");
    fs::write(&real, FINISHED_KEPT.replace("@WT@", wt.to_str().unwrap())).unwrap();
    fs::create_dir_all(fx.meta_dir()).unwrap();
    symlink(&real, fx.meta_path(AGENT)).unwrap();
    sg5(&fx.run(&fx.send(AGENT, None)), "symlink to a valid file");
}

/// R1: a dangling symlink is not "no meta file": `ENOENT` only means absent, a symlink is `ELOOP`.
#[test]
fn sg5_a_dangling_symlink_is_unreadable_not_absent() {
    let fx = Fx::new();
    fs::create_dir_all(fx.meta_dir()).unwrap();
    symlink(fx.base.join("nowhere"), fx.meta_path(AGENT)).unwrap();
    sg5(&fx.run(&fx.send(AGENT, None)), "dangling symlink, no kind");
}

/// R1: a directory at the meta path is not a regular file.
#[test]
fn sg5_a_directory_at_the_meta_path_is_unreadable() {
    let fx = Fx::new();
    fs::create_dir_all(fx.meta_path(AGENT)).unwrap();
    sg5(&fx.run(&fx.send(AGENT, None)), "directory");
}

/// R1: over 64 KiB is `meta-unreadable`; 64 KiB + 1 and 1 MiB both.
#[test]
fn sg5_an_oversize_file_is_unreadable() {
    for total in [65_537_usize, 1_048_576] {
        let fx = Fx::new();
        let text = padded_meta(total);
        assert_eq!(text.len(), total);
        fx.put_meta(AGENT, &text);
        sg5(&fx.run(&fx.send(AGENT, None)), &format!("{total} bytes"));
    }
}

/// R1: exactly 64 KiB is not "over": it is read, and a never-fenced file allows silently.
#[test]
fn sg10_a_file_of_exactly_64_kib_is_read() {
    let fx = Fx::new();
    let text = padded_meta(65_536);
    assert_eq!(text.len(), 65_536);
    fx.put_meta(AGENT, &text);
    assert_silent(&fx.run(&fx.send(AGENT, None)), "64 KiB file");
}

/// A `finished` never-fenced meta object padded with a `description` to exactly `total` bytes.
fn padded_meta(total: usize) -> String {
    let head = r#"{"agentType":"x","finished":true,"description":""#;
    let tail = r#""}"#;
    let pad = total - head.len() - tail.len();
    format!("{head}{}{tail}", "p".repeat(pad))
}

/// R1: "no meta file" is `ENOENT` only. `subagents` being a regular file is `ENOTDIR`: S-G5.
#[test]
fn sg5_any_open_error_but_enoent_is_unreadable() {
    let fx = Fx::new();
    fs::create_dir_all(fx.proj().join(SID)).unwrap();
    fs::write(fx.meta_dir(), "i am a file, not a directory").unwrap();
    sg5(&fx.run(&fx.send(AGENT, None)), "ENOTDIR");
}

/// R1: `EACCES` is an open error that is not `ENOENT`: S-G5.
#[test]
fn sg5_a_permission_denied_open_is_unreadable() {
    if is_root() {
        return;
    }
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fs::set_permissions(fx.meta_path(AGENT), fs::Permissions::from_mode(0o000)).unwrap();
    sg5(&fx.run(&fx.send(AGENT, None)), "mode 000");
}

// ── S-G6 ──

/// S-G6, real shape: a finished agent whose worktree the harness removed.
#[test]
fn sg6_a_removed_worktree_is_denied() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    let reason = denied(&fx.run(&fx.agent_send(AGENT)), "removed-worktree", "S-G6");
    assert!(
        reason.to_lowercase().contains("fresh"),
        "says to dispatch a fresh agent: {reason:?}"
    );
}

/// S-G6 precedes S-G10: removed flag true wins over a directory that still stands.
#[test]
fn sg6_the_flag_wins_over_a_standing_directory() {
    let fx = Fx::new();
    let wt = fx.worktree("standing");
    fx.put_meta_json(AGENT, &json!({"spawnedWithWorktree": true, "worktreePath": wt.to_str().unwrap(), "worktreeCleanlyRemoved": true, "finished": true}));
    denied(
        &fx.run(&fx.agent_send(AGENT)),
        "removed-worktree",
        "flag true, directory present",
    );
}

/// S-G6 precedes S-G7: an unknown worktree key does not mask the removal.
#[test]
fn sg6_precedes_the_unknown_key_row() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"worktreeCleanlyRemoved": true, "worktreeNewName": 1}),
    );
    denied(
        &fx.run(&fx.agent_send(AGENT)),
        "removed-worktree",
        "removed + unknown worktree key",
    );
}

/// S-G6 needs `true`: the flag `false` on a kept worktree is a silent allow.
#[test]
fn sg6_a_false_flag_on_a_kept_worktree_allows() {
    let fx = Fx::new();
    let wt = fx.worktree("kept");
    fx.put_meta_json(AGENT, &json!({"spawnedWithWorktree": true, "worktreePath": wt.to_str().unwrap(), "worktreeCleanlyRemoved": false}));
    assert_silent(&fx.run(&fx.agent_send(AGENT)), "flag false, kept");
}

/// An unknown key that is not a worktree name never denies by itself (R4) and never masks a deny.
#[test]
fn r4_an_unknown_key_does_not_mask_a_removal() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"worktreeCleanlyRemoved": true, "someNewKey": 1}),
    );
    denied(
        &fx.run(&fx.agent_send(AGENT)),
        "removed-worktree",
        "removed + someNewKey",
    );
}

// ── S-G7 / R4: renamed worktree fields ──

/// R4: all three worktree fields renamed deny `meta-shape`, naming a key and the variable.
#[test]
fn r4_all_three_worktree_fields_renamed_deny_meta_shape() {
    let fx = Fx::new();
    fx.put_meta_json(AGENT, &json!({"agentType": "x", "worktreeDir": "/x", "worktreeSpawned": true, "worktreeRef": "b", "finished": true}));
    let reason = denied(
        &fx.run(&fx.send(AGENT, None)),
        "meta-shape",
        "three renamed",
    );
    assert_model_text_clean(&reason, "three renamed");
    assert!(
        ["worktreeDir", "worktreeSpawned", "worktreeRef"]
            .iter()
            .any(|k| reason.contains(k)),
        "names an unknown key: {reason:?}"
    );
}

/// R4: the removal flag renamed `worktreeGone` (no known worktree field) denies `meta-shape`.
#[test]
fn r4_the_removal_flag_renamed_denies_meta_shape() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"agentType": "x", "worktreeGone": true, "finished": true}),
    );
    let reason = denied(&fx.run(&fx.agent_send(AGENT)), "meta-shape", "worktreeGone");
    assert!(reason.contains("worktreeGone"), "names the key: {reason:?}");
}

/// R4: only `worktreePath` renamed (`spawnedWithWorktree` still true) denies `worktree-gone`.
#[test]
fn r4_worktree_path_alone_renamed_denies_worktree_gone() {
    let fx = Fx::new();
    let wt = fx.worktree("renamed");
    fx.put_meta_json(AGENT, &json!({"spawnedWithWorktree": true, "worktreeBranch": "b", "worktreeDir": wt.to_str().unwrap(), "finished": true}));
    denied(
        &fx.run(&fx.agent_send(AGENT)),
        "worktree-gone",
        "worktreePath renamed",
    );
}

/// S-G7: the unknown key matches `worktree` in any case.
#[test]
fn sg7_the_key_match_ignores_case() {
    for key in ["WORKTREEROOT", "myWorkTree", "WorkTreeDir", "x_WORKTREE_y"] {
        let fx = Fx::new();
        fx.put_meta_json(AGENT, &json!({ "agentType": "x", key: 1 }));
        denied(&fx.run(&fx.agent_send(AGENT)), "meta-shape", key);
    }
}

/// S-G7: a hostile key name in the reason passes `flatten`.
#[test]
fn sg7_a_hostile_key_is_flattened_in_the_reason() {
    let fx = Fx::new();
    let key = "worktree\nInject\u{1b}[31m\u{202e}End";
    fx.put_meta_json(AGENT, &json!({ key: 1 }));
    let reason = denied(&fx.run(&fx.agent_send(AGENT)), "meta-shape", "hostile key");
    assert_flat(&reason, "hostile key");
    assert!(
        reason.contains("Inject"),
        "the key is still named: {reason:?}"
    );
}

/// S-G7 / R1: the key name is cut at 64 characters.
#[test]
fn sg7_a_long_key_is_cut_at_sixty_four() {
    let fx = Fx::new();
    let key = format!("worktree{}", "Z".repeat(200));
    fx.put_meta_json(AGENT, &json!({ key.clone(): 1 }));
    let reason = denied(&fx.run(&fx.agent_send(AGENT)), "meta-shape", "long key");
    let cut: String = key.chars().take(64).collect();
    let over: String = key.chars().take(65).collect();
    assert!(reason.contains(&cut), "64 kept: {reason:?}");
    assert!(!reason.contains(&over), "cut at 64: {reason:?}");
}

/// S-G7 needs NONE of the three known fields: with `worktreeBranch` present the row does not
/// match; the file allows and the unknown key is only noticed.
#[test]
fn sg7_a_known_field_present_means_no_meta_shape() {
    let fx = Fx::new();
    fx.put_meta_json(AGENT, &json!({"worktreeBranch": "b", "worktreeExtra": 1}));
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "known field present");
    assert!(system_message(&v).contains("worktreeExtra"), "{:?}", r.out);
}

/// R4's known limit: the removal flag renamed WITHOUT `worktree` in the name reads S-G10 with
/// only the notice.
#[test]
fn r4_a_renamed_removal_flag_without_worktree_in_its_name_only_notices() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"agentType": "x", "removedCleanly": true, "finished": true}),
    );
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "renamed flag, no worktree token");
    assert!(system_message(&v).contains("removedCleanly"), "{:?}", r.out);
}

// ── S-G8 ──

/// S-G8: `spawnedWithWorktree:true` with no `worktreePath`.
#[test]
fn sg8_spawned_with_no_worktree_path() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"spawnedWithWorktree": true, "worktreeBranch": "b", "finished": true}),
    );
    let reason = denied(&fx.run(&fx.agent_send(AGENT)), "worktree-gone", "no path");
    assert!(reason.to_lowercase().contains("fresh"), "{reason:?}");
}

/// S-G8: the worktree directory is gone.
#[test]
fn sg8_the_directory_is_gone() {
    let fx = Fx::new();
    let gone = fx.base.join("wt/gone");
    fx.put_meta_json(AGENT, &json!({"spawnedWithWorktree": true, "worktreePath": gone.to_str().unwrap(), "finished": true}));
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "worktree-gone",
        "directory missing",
    );
}

/// S-G8: the directory stands but its `.git` is gone.
#[test]
fn sg8_the_directory_stands_without_dot_git() {
    let fx = Fx::new();
    let bare = fx.base.join("wt/bare");
    fs::create_dir_all(&bare).unwrap();
    fx.put_meta_json(
        AGENT,
        &json!({"spawnedWithWorktree": true, "worktreePath": bare.to_str().unwrap()}),
    );
    denied(&fx.run(&fx.send(AGENT, None)), "worktree-gone", "no .git");
}

/// S-G8 is two independent clauses (lead's ruling): a `worktreePath` whose `.git` is gone
/// denies `worktree-gone` even with NO `spawnedWithWorktree` flag in the file.
#[test]
fn sg8_a_worktree_path_without_dot_git_denies_with_no_spawned_flag() {
    let fx = Fx::new();
    let bare = fx.base.join("wt/bare-noflag");
    fs::create_dir_all(&bare).unwrap();
    fx.put_meta_json(
        AGENT,
        &json!({"agentType": "x", "worktreePath": bare.to_str().unwrap(), "finished": true}),
    );
    denied(
        &fx.run(&fx.send(AGENT, None)),
        "worktree-gone",
        "worktreePath, no .git, no spawned flag",
    );
}

/// S-G8 says `lstat` of `.git`: a dangling symlink at `.git` is PRESENT, so the send allows.
/// Catches a build that follows the link.
#[test]
fn sg8_a_dangling_dot_git_symlink_counts_as_present() {
    let fx = Fx::new();
    let wt = fx.base.join("wt/dangling");
    fs::create_dir_all(&wt).unwrap();
    symlink(fx.base.join("nowhere"), wt.join(".git")).unwrap();
    fx.put_meta_json(
        AGENT,
        &json!({"spawnedWithWorktree": true, "worktreePath": wt.to_str().unwrap()}),
    );
    assert_silent(&fx.run(&fx.send(AGENT, None)), "dangling .git symlink");
}

/// S-G8/S-G10: `.git` as a directory (a primary checkout) is present too.
#[test]
fn sg10_dot_git_as_a_directory_is_present() {
    let fx = Fx::new();
    let wt = fx.base.join("wt/dirgit");
    fs::create_dir_all(wt.join(".git")).unwrap();
    fx.put_meta_json(
        AGENT,
        &json!({"spawnedWithWorktree": true, "worktreePath": wt.to_str().unwrap()}),
    );
    assert_silent(&fx.run(&fx.send(AGENT, None)), ".git directory");
}

// ── S-G10 and the real-data control ──

/// S-G10, real shape: a RUNNING agent (no `finished`) with its worktree standing.
#[test]
fn sg10_running_real_shape_allows_silently() {
    let fx = Fx::new();
    fx.put_template(AGENT, RUNNING);
    assert_silent(&fx.run(&fx.agent_send(AGENT)), "running");
}

/// S-G10, real shape: a finished agent whose worktree was kept. Also R4: every key a real
/// file carries is on the closed list, so no notice is printed.
#[test]
fn sg10_finished_kept_real_shape_allows_silently() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    assert_silent(&fx.run(&fx.agent_send(AGENT)), "finished, kept");
}

/// S-G10: an agent never fenced (no worktree fields) allows, silently.
#[test]
fn sg10_never_fenced_allows_silently() {
    let fx = Fx::new();
    fx.put_meta_json(AGENT, &json!({"agentType": "puck:DaVinci", "launchedWithDefaults": true, "description": "d", "toolUseId": "t", "spawnDepth": 1, "requestShape": "background", "requestNonInteractive": true, "finished": true}));
    assert_silent(&fx.run(&fx.agent_send(AGENT)), "never fenced");
}

/// R4: the 16 keys FACT-4 lists form a closed list. A file carrying all of them (the
/// union measured over this repo's 440 meta files) prints no notice.
#[test]
fn r4_all_sixteen_known_keys_print_no_notice() {
    let fx = Fx::new();
    let wt = fx.worktree("all16");
    fx.put_meta_json(
        AGENT,
        &json!({
            "agentType": "x", "description": "d", "effort": "high", "finished": true,
            "isBuiltIn": false, "launchedWithDefaults": true, "model": "sonnet",
            "pickedEffortModel": "m", "requestNonInteractive": true, "requestShape": "background",
            "spawnDepth": 1, "spawnedWithWorktree": true, "toolUseId": "t",
            "worktreeBranch": "b", "worktreeCleanlyRemoved": false,
            "worktreePath": wt.to_str().unwrap()
        }),
    );
    assert_silent(&fx.run(&fx.agent_send(AGENT)), "all sixteen keys");
}

/// R4: `someNewKey` on a kept-worktree file allows, and names the key.
#[test]
fn r4_an_unknown_key_allows_and_is_named() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    let text =
        fs::read_to_string(fx.meta_path(AGENT))
            .unwrap()
            .replacen('{', "{\"someNewKey\":1,", 1);
    fx.put_meta(AGENT, &text);
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "someNewKey");
    assert!(system_message(&v).contains("someNewKey"), "{:?}", r.out);
}

/// S-G5: a meta file that parses but is not an object is `meta-unreadable`.
#[test]
fn sg5_a_parsed_non_object_is_unreadable() {
    for text in [
        "[]",
        "null",
        "42",
        "\"scalar\"",
        "true",
        "[{\"worktreeCleanlyRemoved\":true}]",
    ] {
        let fx = Fx::new();
        fx.put_meta(AGENT, text);
        sg5(&fx.run(&fx.send(AGENT, None)), &format!("meta {text}"));
    }
}

/// R4: the unknown-key notice passes `flatten` and is capped at 64 per key, like the reasons.
#[test]
fn r4_a_hostile_unknown_key_is_flattened_in_the_notice() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    let hostile = "bad\nkey\u{1b}[31m\u{202e}tail";
    let long = "Y".repeat(200);
    let mut v: Value =
        serde_json::from_str(&fs::read_to_string(fx.meta_path(AGENT)).unwrap()).unwrap();
    v[hostile] = json!(1);
    v[long.as_str()] = json!(1);
    fx.put_meta_json(AGENT, &v);
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "hostile unknown key");
    let msg = system_message(&v);
    assert_flat(&msg, "notice");
    assert!(
        msg.contains("bad") && msg.contains("tail"),
        "named: {msg:?}"
    );
    assert!(msg.contains(&"Y".repeat(64)), "64 kept: {msg:?}");
    assert!(!msg.contains(&"Y".repeat(65)), "cut at 64: {msg:?}");
}

/// R4: two unknown keys are both named.
#[test]
fn r4_two_unknown_keys_are_both_named() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    let text = fs::read_to_string(fx.meta_path(AGENT)).unwrap().replacen(
        '{',
        "{\"newOneAlpha\":1,\"newTwoBeta\":2,",
        1,
    );
    fx.put_meta(AGENT, &text);
    let r = fx.run(&fx.agent_send(AGENT));
    allow_with_output(&r, "two unknown keys");
    assert!(
        r.out.contains("newOneAlpha") && r.out.contains("newTwoBeta"),
        "{:?}",
        r.out
    );
}

/// H1 / R4: `name` is not on the closed list, so an id-addressed send to a named agent prints the notice.
#[test]
fn r4_name_is_not_a_known_key() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    let text =
        fs::read_to_string(fx.meta_path(AGENT))
            .unwrap()
            .replacen('{', "{\"name\":\"Forge\",", 1);
    fx.put_meta(AGENT, &text);
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "name key");
    assert!(system_message(&v).contains("name"), "{:?}", r.out);
}

// ── R1: the exit code on a failed deny write ──

/// R1: a deny whose stdout write fails exits 2 with the reason on stderr. The read end is
/// closed before the child can write. (clap's own usage error is also exit 2, so the stderr
/// assertion is what ties this to the guard.)
#[test]
fn r1_a_failed_deny_write_exits_2_with_the_reason_on_stderr() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    let r = fx.run_closed_stdout(&fx.agent_send(AGENT));
    assert_eq!(r.code, Some(2), "stderr={:?}", r.err);
    assert!(
        r.err.contains("puck resume-guard removed-worktree:"),
        "reason on stderr: {:?}",
        r.err
    );
}

/// R1: the same exit-2 contract on a deny from another row.
#[test]
fn r1_a_failed_payload_shape_deny_write_exits_2() {
    let fx = Fx::new();
    let r = fx.exec(b"not json", &[], true, &["hook", "resume-guard"]);
    assert_eq!(r.code, Some(2), "stderr={:?}", r.err);
    assert!(
        r.err.contains("puck resume-guard payload-shape:"),
        "reason on stderr: {:?}",
        r.err
    );
}

/// R1: "every other path exits 0": a silent allow with stdout closed.
#[test]
fn r1_a_silent_allow_with_stdout_closed_exits_0() {
    let fx = Fx::new();
    let r = fx.run_closed_stdout(&fx.send("Otherpuck", None));
    assert_eq!(r.code, Some(0), "stderr={:?}", r.err);
}

/// R1: "every other path exits 0": a notice (an allow that speaks) whose write fails is not a block.
#[test]
fn r1_a_failed_waiver_write_exits_0() {
    let fx = Fx::new();
    fx.put_removed(AGENT);
    fx.put_ds1("resume_guard_disable = true\n");
    let r = fx.exec(
        fx.send(AGENT, None).to_string().as_bytes(),
        &[],
        true,
        &["hook", "resume-guard"],
    );
    assert_eq!(r.code, Some(0), "stderr={:?}", r.err);
}

// ── Review-traced mutants (lead's follow-up to the first suite) ──

fn key_map(prefix: &str, n: usize) -> serde_json::Map<String, Value> {
    (0..n)
        .map(|i| (format!("{prefix}{i:02}"), json!(i)))
        .collect()
}

/// R1 read bound: a sparse 1 TiB meta file. A build that reads the whole file (or sizes a
/// buffer from `st_size`) cannot finish under the 10 s bound, so a failure is a hang or a
/// memory blow-up, never a stuck suite; a build that bounds the read denies at once.
#[test]
fn sg5_a_sparse_terabyte_meta_file_is_unreadable_at_once() {
    let fx = Fx::new();
    fs::create_dir_all(fx.meta_dir()).unwrap();
    let f = fs::File::create(fx.meta_path(AGENT)).unwrap();
    f.set_len(1 << 40).unwrap();
    drop(f);
    let started = Instant::now();
    sg5(&fx.run(&fx.send(AGENT, None)), "1 TiB sparse file");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "denied only after {:?}: the read was not bounded at 64 KiB + 1",
        started.elapsed()
    );
}

/// Catches a build that checks only the `transcript_path` basename and not the `session_id`
/// grammar: here every `transcript_path` basename IS `<session_id>.jsonl`, so only the
/// grammar can stop the join, and a removed-flag file sits exactly where the join lands.
#[test]
fn sg3_the_session_id_grammar_alone_stops_the_join() {
    let long = "s".repeat(65);
    for sid in ["..", ".", "", "a.b", "sp ace", long.as_str(), "é"] {
        for kind in [Some("agent"), None] {
            let fx = Fx::new();
            let landing = fx.proj().join(sid).join("subagents");
            fs::create_dir_all(&landing).unwrap();
            fs::write(
                landing.join(format!("agent-{AGENT}.meta.json")),
                FINISHED_REMOVED,
            )
            .unwrap();
            let mut p = fx.send(AGENT, kind);
            p["session_id"] = json!(sid);
            p["transcript_path"] = json!(format!("{}/{sid}.jsonl", fx.proj().display()));
            let what = format!("session_id {sid:?}, kind {kind:?}");
            if kind.is_some() {
                denied(&fx.run(&p), "no-meta", &what);
            } else {
                assert_silent(&fx.run(&p), &what);
            }
        }
    }
}

/// R4 notice: 25 unknown keys are named, 20 of them. Catches a notice with no cap, or a cap
/// other than 20.
#[test]
fn r4_the_notice_names_exactly_twenty_of_25_unknown_keys() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    let mut v: Value =
        serde_json::from_str(&fs::read_to_string(fx.meta_path(AGENT)).unwrap()).unwrap();
    for (k, x) in key_map("zkq", 25) {
        v[k.as_str()] = x;
    }
    fx.put_meta_json(AGENT, &v);
    let r = fx.run(&fx.agent_send(AGENT));
    let msg = system_message(&allow_with_output(&r, "25 unknown keys"));
    assert_eq!(msg.matches("zkq").count(), 20, "{msg:?}");
}

/// S-G7 reason: 25 unknown worktree keys, 20 named. Same mutants as above, on the deny row.
#[test]
fn sg7_the_reason_names_exactly_twenty_of_25_unknown_keys() {
    let fx = Fx::new();
    let mut m = key_map("worktreeq", 25);
    m.insert("agentType".to_owned(), json!("x"));
    fx.put_meta_json(AGENT, &Value::Object(m));
    let reason = denied(&fx.run(&fx.agent_send(AGENT)), "meta-shape", "25 keys");
    assert_eq!(reason.matches("worktreeq").count(), 20, "{reason:?}");
}

/// S-G1: 15 keys at the top level and 15 in `tool_input`; 20 names in all. Every key but
/// `tool_input` is a counted marker; whether `tool_input` itself made the 20 is read off a
/// baseline reason (static text cancels), so the total is exact. Catches a cap per level, a
/// cap on one level only, no cap, or a cap other than 20.
#[test]
fn sg1_twenty_names_across_both_payload_levels() {
    let fx = Fx::new();
    let mut top = key_map("zkt", 15);
    top.insert("tool_input".to_owned(), Value::Object(key_map("zki", 15)));
    let big = sg1_deny(&fx.run(&Value::Object(top)), "30 keys");
    let base = sg1_deny(&fx.run(&json!({"tool_input": {}})), "baseline");
    let named_tool_input = (big.matches("tool_input").count() + 1)
        .checked_sub(base.matches("tool_input").count())
        .unwrap();
    let total = big.matches("zk").count() + named_tool_input;
    assert_eq!(total, 20, "{big:?}");
}

/// S-G3: the same across both levels, on the `no-meta` row. `to` is a key too and cannot be
/// counted by substring, so the countable total is 19 or 20 (20 minus `to` if it made the cut).
#[test]
fn sg3_twenty_names_across_both_payload_levels() {
    let fx = Fx::new();
    let tp = fx.transcript();
    let mk = |extra: bool| {
        let mut input = serde_json::Map::new();
        input.insert("to".to_owned(), json!(AGENT));
        input.insert("recipient_kind".to_owned(), json!("agent"));
        let mut top = serde_json::Map::new();
        top.insert("tool_name".to_owned(), json!("SendMessage"));
        top.insert("session_id".to_owned(), json!(SID));
        top.insert("transcript_path".to_owned(), json!(tp.to_str().unwrap()));
        if extra {
            input.extend(key_map("zki", 15));
            top.extend(key_map("zkt", 15));
        }
        top.insert("tool_input".to_owned(), Value::Object(input));
        Value::Object(top)
    };
    let big = denied(&fx.run(&mk(true)), "no-meta", "30 extra keys");
    let base = denied(&fx.run(&mk(false)), "no-meta", "baseline");
    let mut total = big.matches("zk").count();
    for k in [
        "tool_name",
        "tool_input",
        "session_id",
        "transcript_path",
        "recipient_kind",
    ] {
        total += (big.matches(k).count() + 1)
            .checked_sub(base.matches(k).count())
            .unwrap();
    }
    assert!(
        (19..=20).contains(&total),
        "countable names {total}: {big:?}"
    );
}

/// S-G7's closed list, one field alone: `worktreePath` (its `.git` present) with an unknown
/// worktree key is NOT `meta-shape`; it allows and the key is noticed. Catches a build whose
/// "none of the three" test drops `worktreePath`.
#[test]
fn sg7_worktree_path_alone_is_in_the_closed_list() {
    let fx = Fx::new();
    let wt = fx.worktree("closed-path");
    fx.put_meta_json(
        AGENT,
        &json!({"worktreePath": wt.to_str().unwrap(), "worktreeExtra": 1}),
    );
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "worktreePath alone");
    assert!(system_message(&v).contains("worktreeExtra"), "{:?}", r.out);
}

/// As above for `spawnedWithWorktree` (false, so S-G8 does not apply).
#[test]
fn sg7_spawned_flag_alone_is_in_the_closed_list() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"spawnedWithWorktree": false, "worktreeExtra": 1}),
    );
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "spawnedWithWorktree alone");
    assert!(system_message(&v).contains("worktreeExtra"), "{:?}", r.out);
}

/// As above for `worktreeBranch`.
#[test]
fn sg7_branch_alone_is_in_the_closed_list() {
    let fx = Fx::new();
    fx.put_meta_json(AGENT, &json!({"worktreeBranch": "b", "worktreeExtra": 1}));
    let r = fx.run(&fx.agent_send(AGENT));
    let v = allow_with_output(&r, "worktreeBranch alone");
    assert!(system_message(&v).contains("worktreeExtra"), "{:?}", r.out);
}

/// S-G7's list is exactly those three: `worktreeCleanlyRemoved:false` is not on it, so with an
/// unknown worktree key the row matches. Catches a list that grew to include the removal flag.
#[test]
fn sg7_the_removal_flag_is_not_in_the_closed_list() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"worktreeCleanlyRemoved": false, "worktreeExtra": 1}),
    );
    denied(
        &fx.run(&fx.agent_send(AGENT)),
        "meta-shape",
        "flag false + unknown",
    );
}

/// R4 (lead's ruling): a rename's notice is not lost on a deny. `worktreePath` renamed
/// `worktreeDir` denies `worktree-gone` AND a top-level `systemMessage` beside
/// `hookSpecificOutput` names `worktreeDir`. Catches a deny path that drops the notice.
#[test]
fn r4_a_deny_carries_the_rename_notice_beside_it() {
    let fx = Fx::new();
    let wt = fx.worktree("renamed-notice");
    fx.put_meta_json(
        AGENT,
        &json!({"spawnedWithWorktree": true, "worktreeBranch": "b", "worktreeDir": wt.to_str().unwrap()}),
    );
    let r = fx.run(&fx.agent_send(AGENT));
    denied(&r, "worktree-gone", "worktreePath renamed");
    let v = parse(&r, "notice beside deny");
    let msg = v.get("systemMessage").and_then(Value::as_str).unwrap_or("");
    assert!(msg.contains("worktreeDir"), "{:?}", r.out);
}

/// Same on S-G6: an unknown key beside a removal is named in a sibling `systemMessage`.
#[test]
fn r4_a_removed_worktree_deny_carries_the_notice_beside_it() {
    let fx = Fx::new();
    fx.put_meta_json(
        AGENT,
        &json!({"worktreeCleanlyRemoved": true, "someNewKey": 1}),
    );
    let r = fx.run(&fx.agent_send(AGENT));
    denied(&r, "removed-worktree", "S-G6 + unknown key");
    let v = parse(&r, "notice beside deny");
    let msg = v.get("systemMessage").and_then(Value::as_str).unwrap_or("");
    assert!(msg.contains("someNewKey"), "{:?}", r.out);
}

/// S-G1: a `tool_name` that is not a string denies `payload-shape`.
#[test]
fn sg1_a_non_string_tool_name_is_a_payload_shape_deny() {
    for bad in [
        json!(5),
        json!(null),
        json!(["SendMessage"]),
        json!({"a": 1}),
        json!(true),
    ] {
        let fx = Fx::new();
        let mut p = fx.agent_send(AGENT);
        p["tool_name"] = bad.clone();
        sg1_deny(&fx.run(&p), &format!("tool_name = {bad}"));
    }
}

/// R1: "every other path exits 0": an allow that carries a REAL notice (an unknown key, not
/// the waiver) whose write fails is not a block.
#[test]
fn r1_a_failed_notice_write_exits_0() {
    let fx = Fx::new();
    fx.put_template(AGENT, FINISHED_KEPT);
    let text =
        fs::read_to_string(fx.meta_path(AGENT))
            .unwrap()
            .replacen('{', "{\"someNewKey\":1,", 1);
    fx.put_meta(AGENT, &text);
    let r = fx.run_closed_stdout(&fx.agent_send(AGENT));
    assert_eq!(r.code, Some(0), "stderr={:?}", r.err);
}
