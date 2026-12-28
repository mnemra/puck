// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture
// helpers (a separate integration-test crate root is not `#[cfg(test)]`-gated).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Black-box acceptance tests for `puck hook close-mark` (R5) and `puck hook close-verdict`
//! (R6), `#4129`, written from `docs/specs/2026-11-03-subagent-state.md` (main, 2026-11-03)
//! BEFORE any implementation exists. Every test drives the BUILT `puck` over stdin and stdout
//! with a throwaway `TMPDIR` and a fixture `$HOME`. Nothing here reads or writes the real
//! temp directory's markers or the real `~/.claude`: every spawn sets `TMPDIR` explicitly.
//!
//! Sanctioned reads, declared (none of them implementation code, since none exists):
//! - the spec above, every assertion;
//! - `plugin-public/hooks/stash-trigger`'s `state_path`, for what "a digest name as
//!   `stash-trigger`'s `state_path`" means: lowercase hex of the first 16 characters of the
//!   SHA-256 of the session id's UTF-8 bytes. The spec says "first 16 hex of the sha256 of
//!   session_id"; lowercase is the precedent's form and is INFERENCE for this verb;
//! - `cmd/puck/tests/hook_resume_guard.rs`, for the spawn idioms (bounded spawn, closed
//!   stdout, `SPAWN` lock) and `cmd/puck/retro_types.rs#flatten`, for what "flatten" means
//!   (hostile characters become spaces).
//!
//! Row to test map (S-V rows are the spec's Verdict rows; `cm_` is `close-mark`, R5; `cv_`
//! is `close-verdict`, R6):
//! - R5 marker creation, both event shapes: `cm_expansion_*`, `cm_skill_*`; near misses
//!   `cm_near_miss_*`; the exclusive-create rule `cm_existing_*`, `cm_symlink_*`,
//!   `cm_directory_*`, `cm_fifo_*`; never exit 2 `cm_closed_stdout_*`, `cm_tmpdir_*`.
//! - S-V1 `cv_sv1_*`; S-V2 `cv_sv2_*`; S-V3 `cv_sv3_*`; S-V4 `cv_sv4_*`; S-V5 `cv_sv5_*`;
//!   S-V6 `cv_sv6_*`; S-V7 `cv_sv7_*`; chains `cv_chain_*`.
//!
//! ## For the implementer: rows that have NO test here
//! The spec makes these in-crate tests, as `cmd/puck/hook.rs` tests `guarded`; a panic cannot
//! be provoked through the binary by any input the spec allows. Please add, in a
//! `#[cfg(test)] mod tests` of `cmd/puck/hook_close.rs`:
//! - `close_mark_panic_in_the_verb_body_ends_in_exit_0` (R5: "a panic is caught", exit 0);
//! - `close_verdict_panic_after_s_v2_prints_the_s_v3_line` (R6: "a panic after S-V2 prints
//!   the S-V3 line");
//! - `close_verdict_panic_before_s_v2_prints_nothing` (R6: "before it nothing").
//!
//! Also NOT tested, named: a marker whose `st_uid` is another user's (R5's uid arm) cannot be
//! built without root, and faking it would test the fake. R5's other `EEXIST` arms (symlink,
//! directory, FIFO, dangling symlink) are tested and a build that checks only "exists" fails
//! them, but a build that checks type and not uid passes everything here.
//!
//! ## `CLOSING_SENTENCE` has ONE source: the code
//! Forge's `cmd/puck/hook_close.rs` defines `CLOSING_SENTENCE` once, and
//! `scripts/test-end-session.py` reads it from there. This file cannot, because the constant
//! does not exist yet, so [`CLOSING_SENTENCE`] below is the spec's R8(c) text, copied once. If
//! the code's constant ever differs, this file is the stale copy and the code wins; the match
//! tests then fail loudly, they do not drift.
//!
//! ## Inference, labelled (the spec does not pin these; each is the proposed reading)
//! - The verdict leaves the hook as ONE JSON object with a `systemMessage` string equal to the
//!   row's line (FACT-7: "a Stop's `systemMessage` shows directly under the closing message";
//!   D-3: "a plain message, not `decision:block`"), and no `decision` key.
//! - S-V4's `<n>` is the TOTAL count (25 for 25 entries); the printed ids are the first 20, in
//!   payload order, and the line ends with `+<k> more` where k = total - 20. The separator
//!   before `+<k> more` is not pinned, so only the tail is asserted.
//! - The notice for a failed create or a non-regular `EEXIST` entry contains the phrase "no
//!   verdict will print" (case-insensitive). The "another event" and "bad `session_id`"
//!   notices are asserted only as exactly one `systemMessage`.
//! - A `PreToolUse` payload whose `tool_name` is another tool, and a name the verb does not
//!   match, are SILENT no-matches (R5: "Success and no-match both assert empty stdout").
//!   A payload with an unusable name type or no `tool_name` is asserted only as exit 0, nothing
//!   created, and stdout either empty or one JSON object.
//! - The verb dispatches on `hook_event_name` and reads only the field that event names
//!   (`command_name` for `UserPromptExpansion`, `tool_input.skill` for `PreToolUse`).
//! - A last line ending in a newline or `\r\n` is NOT tested: the spec trims the whole
//!   message's trailing whitespace at the harness (FACT-8) and says nothing for the verb.
//!
//! Hazards this file is built around:
//! - The test process runs inside a live agent worktree, so every spawn pins `current_dir` to
//!   a tempdir.
//! - Every spawn sets `TMPDIR`; with none set, `std::env::temp_dir()` would fall back to the
//!   real `/tmp` and a passing close-mark would write a real marker.
//! - Every spawn is bounded at 10 s (kill, then fail), so a FIFO or a hang is a failed test.
//! - Every test asserts the exit code BEFORE anything about stdout or state: while the verbs
//!   are unregistered clap exits 2, and "prints nothing" or "creates nothing" would otherwise
//!   pass vacuously.
//! - The close-verdict tests write the marker directly at its digest path rather than through
//!   `close-mark`, so a verdict test cannot fail for the other verb's absence. Two tests pin
//!   the name form through `close-mark` (`cm_*_creates_marker`), and `cv_chain_*` runs both
//!   verbs on one `TMPDIR` without computing the digest.

mod support;

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::{FileTypeExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tempfile::TempDir;

const SID: &str = "7d3e91a0-2222-4333-8444-555566667777";
const OTHER_SID: &str = "0b9c4d11-aaaa-4bbb-8ccc-ddddeeeeffff";
const BOUND: Duration = Duration::from_secs(10);

/// R8(c)'s closing line, copied once from the spec. The code's `CLOSING_SENTENCE` is the
/// single source of truth; see the module doc.
const CLOSING_SENTENCE: &str = "Stop hook verdict below. No verdict line below means unverified.";

/// S-V3's line, verbatim from the spec.
const UNKNOWN_LINE: &str =
    "UNKNOWN: this Stop's payload has no readable background_tasks; not stoppable on this evidence";
/// S-V5 and S-V6's line, verbatim from the spec.
const NO_TASK_LISTED: &str = "No background task listed: the harness lists no background task at this Stop; a process outside that list, an orphan's included, is not seen";
/// The phrase R5's `EEXIST` notice (a marker entry that is not this user's regular file) carries,
/// by the lead's ruling from Warden: a close that cannot be ended. The failed-create notice keeps
/// [`NO_VERDICT`].
const CANNOT_BE_ENDED: &str = "cannot be ended";
/// Inference, labelled: the stdin cap. The spec text on main does not name one yet; the lead's
/// brief says 1 MiB plus one byte until the spec lands. If the code's cap differs, flag it.
const STDIN_CAP: usize = 1024 * 1024;
/// The phrase R5's failure notices end on.
const NO_VERDICT: &str = "no verdict will print";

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

/// The two event shapes R5 marks on.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// `UserPromptExpansion`, reads `command_name`.
    Expansion,
    /// `PreToolUse` on `Skill`, reads `tool_input.skill`.
    Skill,
}

impl Shape {
    fn payload(self, name: &str, sid: &str) -> Value {
        match self {
            Self::Expansion => json!({
                "hook_event_name": "UserPromptExpansion",
                "session_id": sid,
                "command_name": name,
                "cwd": "/nonexistent/fixture",
            }),
            Self::Skill => json!({
                "hook_event_name": "PreToolUse",
                "tool_name": "Skill",
                "tool_input": {"skill": name},
                "session_id": sid,
                "cwd": "/nonexistent/fixture",
            }),
        }
    }

    fn close(self, sid: &str) -> Value {
        self.payload("puck:end-session", sid)
    }
}

/// Restores a directory's mode on drop so `TempDir` can remove it.
struct ModeGuard(PathBuf);

impl Drop for ModeGuard {
    fn drop(&mut self) {
        drop(fs::set_permissions(
            &self.0,
            fs::Permissions::from_mode(0o755),
        ));
    }
}

struct Fx {
    _tmp: TempDir,
    base: PathBuf,
    /// The throwaway `TMPDIR`: `<base>/tmp/t`, so a write one level up is visible.
    tmp: PathBuf,
}

impl Fx {
    fn new() -> Self {
        let t = TempDir::new().unwrap();
        let base = fs::canonicalize(t.path()).unwrap();
        fs::create_dir_all(base.join("home")).unwrap();
        let tmp = base.join("tmp").join("t");
        fs::create_dir_all(&tmp).unwrap();
        Self { _tmp: t, base, tmp }
    }

    /// `<TMPDIR>/puck-close-<first 16 hex of sha256(session_id)>`, the spec's form.
    fn marker_name(sid: &str) -> String {
        let d = Sha256::digest(sid.as_bytes());
        let hex: String = d.iter().take(8).map(|b| format!("{b:02x}")).collect();
        format!("puck-close-{hex}")
    }

    fn marker(&self) -> PathBuf {
        self.tmp.join(Self::marker_name(SID))
    }

    fn put_marker(&self) {
        fs::write(self.marker(), b"").unwrap();
    }

    fn marker_exists(&self) -> bool {
        fs::symlink_metadata(self.marker()).is_ok()
    }

    /// The marker is gone (not merely unreadable).
    fn marker_gone(&self) -> bool {
        matches!(
            fs::symlink_metadata(self.marker()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound
        )
    }

    fn mark(&self, payload: &Value) -> Res {
        self.exec(
            "close-mark",
            payload.to_string().as_bytes(),
            &self.tmp,
            false,
        )
    }

    fn mark_in(&self, payload: &Value, tmpdir: &Path) -> Res {
        self.exec("close-mark", payload.to_string().as_bytes(), tmpdir, false)
    }

    fn mark_raw(&self, stdin: &str) -> Res {
        self.exec("close-mark", stdin.as_bytes(), &self.tmp, false)
    }

    fn verdict(&self, payload: &Value) -> Res {
        self.exec(
            "close-verdict",
            payload.to_string().as_bytes(),
            &self.tmp,
            false,
        )
    }

    fn verdict_in(&self, payload: &Value, tmpdir: &Path) -> Res {
        self.exec(
            "close-verdict",
            payload.to_string().as_bytes(),
            tmpdir,
            false,
        )
    }

    fn verdict_raw(&self, stdin: &str) -> Res {
        self.exec("close-verdict", stdin.as_bytes(), &self.tmp, false)
    }

    /// Spawns `puck hook <verb>`, bounded at 10 s: on expiry the child is killed and the test
    /// fails, so a hang cannot stick the suite. `TMPDIR` is always set.
    fn exec(&self, verb: &str, stdin: &[u8], tmpdir: &Path, close_stdout: bool) -> Res {
        self.exec_in(verb, stdin, tmpdir.as_os_str(), &self.base, close_stdout)
    }

    /// As [`Self::exec`] with any `TMPDIR` value (empty, relative) and a chosen cwd.
    fn exec_in(
        &self,
        verb: &str,
        stdin: &[u8],
        tmpdir: &std::ffi::OsStr,
        cwd: &Path,
        close_stdout: bool,
    ) -> Res {
        let mut cmd = support::puck(Some(&self.base.join("home")), true);
        cmd.args(["hook", verb])
            .current_dir(cwd)
            .env("TMPDIR", tmpdir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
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
                panic!("`puck hook {verb}` did not exit within {BOUND:?}: a hang, not a verdict");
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

    /// Every path under `base` other than the fixture home, relative, sorted. Detects a write
    /// outside `TMPDIR` (a traversing session id, the cwd).
    fn tree(&self) -> BTreeSet<String> {
        fn walk(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
            for e in fs::read_dir(dir).unwrap() {
                let e = e.unwrap();
                let p = e.path();
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().into_owned();
                if rel == "home" {
                    continue;
                }
                out.insert(rel);
                if e.file_type().unwrap().is_dir() {
                    walk(&p, base, out);
                }
            }
        }
        let mut out = BTreeSet::new();
        walk(&self.base, &self.base, &mut out);
        out
    }

    /// The tree of a fixture in which nothing was created.
    fn pristine_tree() -> BTreeSet<String> {
        ["tmp", "tmp/t"].iter().map(|s| (*s).to_owned()).collect()
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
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

fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|c| find_key(c, key))),
        Value::Array(a) => a.iter().find_map(|c| find_key(c, key)),
        _ => None,
    }
}

/// Exit 0 and stdout is exactly one JSON object with a `systemMessage` string and no
/// `permissionDecision` or `decision` key anywhere (a stray `allow` skips the permission
/// prompt on every `Skill` call; a `block` bounces the lead, D-3). Returns the message.
fn one_message(r: &Res, what: &str) -> String {
    assert_eq!(
        r.code,
        Some(0),
        "{what}: exit; stdout={:?} stderr={:?}",
        r.out,
        r.err
    );
    assert!(
        !r.out.trim().is_empty(),
        "{what}: expected one systemMessage, stdout is empty"
    );
    assert_eq!(
        r.out.trim_end().lines().count(),
        1,
        "{what}: stdout must be one line: {:?}",
        r.out
    );
    let v: Value = match serde_json::from_str(r.out.trim_end()) {
        Ok(v) => v,
        Err(e) => panic!("{what}: stdout is not one JSON value ({e}): {:?}", r.out),
    };
    assert!(v.is_object(), "{what}: not a JSON object: {:?}", r.out);
    assert!(
        find_key(&v, "permissionDecision").is_none() && find_key(&v, "decision").is_none(),
        "{what}: no permissionDecision or decision key may appear: {:?}",
        r.out
    );
    match v.get("systemMessage").and_then(Value::as_str) {
        Some(m) => m.to_owned(),
        None => panic!("{what}: no systemMessage string in {:?}", r.out),
    }
}

/// The `EEXIST` arm's notice: names a close that cannot be ended.
fn notice_cannot_end(r: &Res, what: &str) -> String {
    let m = one_message(r, what);
    assert!(
        m.to_lowercase().contains(CANNOT_BE_ENDED),
        "{what}: the notice must say {CANNOT_BE_ENDED:?}, got {m:?}"
    );
    m
}

/// A notice that says no verdict will print.
fn notice_no_verdict(r: &Res, what: &str) -> String {
    let m = one_message(r, what);
    assert!(
        m.to_lowercase().contains(NO_VERDICT),
        "{what}: the notice must say {NO_VERDICT:?}, got {m:?}"
    );
    m
}

/// Exit 0, and stdout either empty or one JSON object (for inputs the spec does not say speak).
fn assert_exit0_json_or_empty(r: &Res, what: &str) {
    assert_eq!(
        r.code,
        Some(0),
        "{what}: exit; stdout={:?} stderr={:?}",
        r.out,
        r.err
    );
    if !r.out.trim().is_empty() {
        let v: Result<Value, _> = serde_json::from_str(r.out.trim_end());
        assert!(
            matches!(v, Ok(Value::Object(_))),
            "{what}: non-empty stdout must be one JSON object: {:?}",
            r.out
        );
    }
}

/// A marker that is an empty regular file.
fn assert_empty_regular(p: &Path, what: &str) {
    let m = fs::symlink_metadata(p).unwrap_or_else(|e| panic!("{what}: {p:?} missing ({e})"));
    assert!(m.file_type().is_file(), "{what}: not a regular file: {p:?}");
    assert_eq!(m.len(), 0, "{what}: marker must be empty: {p:?}");
}

fn assert_flat(s: &str, what: &str) {
    for c in s.chars() {
        assert!(
            !(c.is_control()
                || matches!(c, '\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'..='\u{200f}' | '\u{feff}')),
            "{what}: hostile character {c:?} survived into {s:?}"
        );
    }
}

// ── R5: close-mark, a marker per exact name, on each event shape ──

fn creates_marker(shape: Shape, name: &str) {
    let fx = Fx::new();
    let r = fx.mark(&shape.payload(name, SID));
    assert_silent(&r, &format!("{shape:?} {name}"));
    assert_eq!(
        names_in(&fx.tmp),
        vec![Fx::marker_name(SID)],
        "{shape:?} {name}: exactly the digest-named marker, nothing else"
    );
    assert_empty_regular(&fx.marker(), &format!("{shape:?} {name}"));
    assert_eq!(
        fx.tree().len(),
        3,
        "{shape:?} {name}: nothing created outside TMPDIR: {:?}",
        fx.tree()
    );
}

/// R5: typing the close fires `UserPromptExpansion` with the plugin-qualified name.
#[test]
fn cm_expansion_plugin_qualified_name_creates_marker() {
    creates_marker(Shape::Expansion, "puck:end-session");
}

/// R5: a user or project command arrives bare (FACT-8).
#[test]
fn cm_expansion_bare_name_creates_marker() {
    creates_marker(Shape::Expansion, "end-session");
}

/// R5: the `Skill` call with the qualified name.
#[test]
fn cm_skill_plugin_qualified_name_creates_marker() {
    creates_marker(Shape::Skill, "puck:end-session");
}

/// R5: the `Skill` call passes the bare name as given (FACT-8).
#[test]
fn cm_skill_bare_name_creates_marker() {
    creates_marker(Shape::Skill, "end-session");
}

/// R5: "so a listing does not reveal the id": the file name carries a digest, never the id.
#[test]
fn cm_marker_name_does_not_contain_the_session_id() {
    let fx = Fx::new();
    let r = fx.mark(&Shape::Expansion.close(OTHER_SID));
    assert_silent(&r, "close");
    let names = names_in(&fx.tmp);
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(
        !names[0].contains(OTHER_SID) && !names[0].contains("0b9c4d11"),
        "the session id leaks into the marker name {:?}",
        names[0]
    );
    let hex = names[0].strip_prefix("puck-close-").unwrap_or("");
    assert_eq!(hex.len(), 16, "16 hex characters: {:?}", names[0]);
    assert!(
        hex.chars().all(|c| c.is_ascii_hexdigit()),
        "hex only: {:?}",
        names[0]
    );
}

fn near_miss_names() -> Vec<&'static str> {
    vec![
        "xend-session",
        "end-session-old",
        "other:end-session",
        "puck:end-session ",
        " end-session",
        "puck:end-session\n",
        "END-SESSION",
        "Puck:end-session",
        "puck:puck:end-session",
        "end-session:puck",
        "puck:",
        "stash",
        "puck:stash",
        "",
    ]
}

fn near_miss_creates_nothing(shape: Shape) {
    let fx = Fx::new();
    for name in near_miss_names() {
        let r = fx.mark(&shape.payload(name, SID));
        assert_silent(&r, &format!("{shape:?} name {name:?}"));
        assert_eq!(
            fx.tree(),
            Fx::pristine_tree(),
            "{shape:?} name {name:?} created something"
        );
    }
}

/// R5: `xend-session`, `end-session-old`, `other:end-session` and the other near misses create
/// nothing and print nothing, on `UserPromptExpansion`. Catches a substring or prefix match.
#[test]
fn cm_near_miss_names_create_nothing_expansion() {
    near_miss_creates_nothing(Shape::Expansion);
}

/// R5: the same near misses on the `Skill` path.
#[test]
fn cm_near_miss_names_create_nothing_skill() {
    near_miss_creates_nothing(Shape::Skill);
}

/// R5: a name that is not a string (hostile input) creates nothing, on the expansion path.
#[test]
fn cm_non_string_command_name_creates_nothing() {
    let fx = Fx::new();
    for bad in [
        json!(7),
        json!(null),
        json!(["end-session"]),
        json!({"a": 1}),
    ] {
        let mut p = Shape::Expansion.close(SID);
        p["command_name"] = bad.clone();
        assert_exit0_json_or_empty(&fx.mark(&p), &format!("command_name {bad}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "command_name {bad}");
    }
}

/// R5: `tool_input` hostile or `skill` not a string creates nothing, on the `Skill` path.
#[test]
fn cm_non_string_skill_creates_nothing() {
    let fx = Fx::new();
    let cases = [
        json!({"skill": 7}),
        json!({"skill": null}),
        json!({"skill": ["end-session"]}),
        json!("end-session"),
        json!(null),
        json!(["end-session"]),
        json!({}),
    ];
    for bad in cases {
        let mut p = Shape::Skill.close(SID);
        p["tool_input"] = bad.clone();
        assert_exit0_json_or_empty(&fx.mark(&p), &format!("tool_input {bad}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "tool_input {bad}");
    }
}

/// R5: "checks `tool_name` is `Skill` rather than trusting the matcher": another `tool_name`
/// carrying the matching skill name creates nothing and prints nothing (inference: silent).
#[test]
fn cm_skill_path_with_another_tool_name_creates_nothing() {
    let fx = Fx::new();
    for tool in ["Bash", "SendMessage", "skill", "Task", "SkillX", ""] {
        let mut p = Shape::Skill.close(SID);
        p["tool_name"] = json!(tool);
        assert_silent(&fx.mark(&p), &format!("tool_name {tool:?}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "tool_name {tool:?}");
    }
}

/// R5: a `PreToolUse` payload with no `tool_name`, or a non-string one, is not a `Skill` call.
#[test]
fn cm_skill_path_without_a_usable_tool_name_creates_nothing() {
    let fx = Fx::new();
    let mut p = Shape::Skill.close(SID);
    p.as_object_mut().unwrap().remove("tool_name");
    assert_exit0_json_or_empty(&fx.mark(&p), "no tool_name");
    assert_eq!(fx.tree(), Fx::pristine_tree(), "no tool_name");
    p["tool_name"] = json!(["Skill"]);
    assert_exit0_json_or_empty(&fx.mark(&p), "array tool_name");
    assert_eq!(fx.tree(), Fx::pristine_tree(), "array tool_name");
}

/// R5 ("dispatches on `hook_event_name`", inference): an expansion payload that carries only a
/// matching `tool_input.skill` creates nothing.
#[test]
fn cm_expansion_event_does_not_read_tool_input_skill() {
    let fx = Fx::new();
    let p = json!({
        "hook_event_name": "UserPromptExpansion",
        "session_id": SID,
        "command_name": "other",
        "tool_input": {"skill": "end-session"},
    });
    assert_exit0_json_or_empty(&fx.mark(&p), "cross-field, expansion");
    assert_eq!(fx.tree(), Fx::pristine_tree());
}

/// R5 (same inference): a `Skill` payload that carries only a matching `command_name` creates
/// nothing.
#[test]
fn cm_skill_event_does_not_read_command_name() {
    let fx = Fx::new();
    let p = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Skill",
        "tool_input": {"skill": "other"},
        "command_name": "end-session",
        "session_id": SID,
    });
    assert_exit0_json_or_empty(&fx.mark(&p), "cross-field, skill");
    assert_eq!(fx.tree(), Fx::pristine_tree());
}

/// R5: another event prints one `systemMessage` and creates nothing.
#[test]
fn cm_another_event_prints_one_notice_and_creates_nothing() {
    let fx = Fx::new();
    for ev in ["SessionStart", "UserPromptSubmit", "Stop", "SubagentStop"] {
        let p = json!({
            "hook_event_name": ev,
            "session_id": SID,
            "command_name": "puck:end-session",
            "tool_name": "Skill",
            "tool_input": {"skill": "puck:end-session"},
        });
        let r = fx.mark(&p);
        one_message(&r, &format!("event {ev}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "event {ev}");
    }
}

/// R5: `{}`, empty and unparseable stdin are silent, exit 0, nothing created.
#[test]
fn cm_empty_object_and_unparseable_stdin_are_silent() {
    let fx = Fx::new();
    for raw in [
        "{}",
        "",
        "not json at all\n",
        "{\"hook_event_name\":",
        "   \n",
    ] {
        assert_silent(&fx.mark_raw(raw), &format!("stdin {raw:?}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "stdin {raw:?}");
    }
}

fn bad_sid_prints_one_notice(shape: Shape) {
    let fx = Fx::new();
    let bad: Vec<Value> = vec![
        json!("../x"),
        json!("a/b"),
        json!("has space"),
        json!("é"),
        json!("x".repeat(65)),
        json!(""),
        json!(123),
        json!(null),
    ];
    for sid in bad {
        let mut p = shape.close(SID);
        p["session_id"] = sid.clone();
        let r = fx.mark(&p);
        one_message(&r, &format!("{shape:?} session_id {sid}"));
        assert_eq!(
            fx.tree(),
            Fx::pristine_tree(),
            "{shape:?} session_id {sid} created something"
        );
    }
}

/// R5: a `session_id` failing `is_session_id` (`../x` among them) creates nothing, inside or
/// outside the temp directory, and prints one `systemMessage`. Expansion path.
#[test]
fn cm_bad_session_id_creates_nothing_expansion() {
    bad_sid_prints_one_notice(Shape::Expansion);
}

/// R5: the same on the `Skill` path, where a stray `permissionDecision` key would also fail.
#[test]
fn cm_bad_session_id_creates_nothing_skill() {
    bad_sid_prints_one_notice(Shape::Skill);
}

/// R5: an absent `session_id` fails `is_session_id` too: nothing is created (the notice is not
/// pinned for this input).
#[test]
fn cm_missing_session_id_creates_nothing() {
    let fx = Fx::new();
    for shape in [Shape::Expansion, Shape::Skill] {
        let mut p = shape.close(SID);
        p.as_object_mut().unwrap().remove("session_id");
        assert_exit0_json_or_empty(&fx.mark(&p), &format!("{shape:?} without session_id"));
        assert_eq!(
            fx.tree(),
            Fx::pristine_tree(),
            "{shape:?} without session_id"
        );
    }
}

/// `is_session_id` is `[A-Za-z0-9-]{1,64}`: 64 characters of every allowed class mark.
#[test]
fn cm_session_id_of_64_allowed_characters_marks() {
    let fx = Fx::new();
    let sid = format!("{}{}{}", "aZ09-".repeat(12), "Q", "z-0");
    assert_eq!(sid.len(), 64);
    assert_silent(&fx.mark(&Shape::Expansion.close(&sid)), "64-char id");
    assert_eq!(names_in(&fx.tmp), vec![Fx::marker_name(&sid)]);
}

/// A one-character id is the lower bound and marks.
#[test]
fn cm_session_id_of_one_character_marks() {
    let fx = Fx::new();
    assert_silent(&fx.mark(&Shape::Skill.close("a")), "1-char id");
    assert_eq!(names_in(&fx.tmp), vec![Fx::marker_name("a")]);
}

/// R5: a second close of the same session finds its own regular marker: exit 0, no output,
/// marker intact, across both event shapes.
#[test]
fn cm_existing_marker_of_this_uid_is_accepted_silently() {
    let fx = Fx::new();
    assert_silent(&fx.mark(&Shape::Expansion.close(SID)), "first");
    assert_silent(&fx.mark(&Shape::Skill.close(SID)), "second, other shape");
    assert_silent(&fx.mark(&Shape::Expansion.close(SID)), "third");
    assert_eq!(names_in(&fx.tmp), vec![Fx::marker_name(SID)]);
    assert_empty_regular(&fx.marker(), "after three closes");
}

/// R5: a pre-placed regular file (this uid) is accepted whatever it holds, and never rewritten.
#[test]
fn cm_preplaced_regular_file_is_accepted_and_not_rewritten() {
    let fx = Fx::new();
    fs::write(fx.marker(), b"keep me").unwrap();
    assert_silent(&fx.mark(&Shape::Expansion.close(SID)), "pre-placed file");
    assert_eq!(fs::read(fx.marker()).unwrap(), b"keep me");
}

fn symlink_prints_notice(shape: Shape) {
    let fx = Fx::new();
    let target = fx.base.join("target.txt");
    fs::write(&target, b"PRECIOUS").unwrap();
    symlink(&target, fx.marker()).unwrap();
    let r = fx.mark(&shape.close(SID));
    notice_cannot_end(&r, &format!("{shape:?} symlink marker"));
    assert_eq!(
        fs::read(&target).unwrap(),
        b"PRECIOUS",
        "the symlink's target must not be written"
    );
    assert!(
        fs::symlink_metadata(fx.marker())
            .unwrap()
            .file_type()
            .is_symlink(),
        "the symlink must stay"
    );
}

/// R5: a pre-placed symlink to a file with content prints the notice and leaves the target
/// unchanged. Expansion path. Catches an open-with-truncate or a `stat` in place of `lstat`.
#[test]
fn cm_symlink_marker_prints_notice_and_target_is_unchanged_expansion() {
    symlink_prints_notice(Shape::Expansion);
}

/// R5: the same on the `Skill` path.
#[test]
fn cm_symlink_marker_prints_notice_and_target_is_unchanged_skill() {
    symlink_prints_notice(Shape::Skill);
}

/// R5: a dangling symlink at the marker path is an `EEXIST` entry that is not a regular file:
/// the notice prints and the link's target is not created (a non-exclusive create would).
#[test]
fn cm_dangling_symlink_marker_prints_notice_and_target_is_not_created() {
    let fx = Fx::new();
    let target = fx.base.join("not-yet");
    symlink(&target, fx.marker()).unwrap();
    notice_cannot_end(&fx.mark(&Shape::Expansion.close(SID)), "dangling symlink");
    assert!(!target.exists(), "the link's target was created");
}

fn directory_prints_notice(shape: Shape) {
    let fx = Fx::new();
    fs::create_dir(fx.marker()).unwrap();
    fs::write(fx.marker().join("inside"), b"x").unwrap();
    notice_cannot_end(&fx.mark(&shape.close(SID)), &format!("{shape:?} directory"));
    assert!(fx.marker().is_dir() && fx.marker().join("inside").is_file());
}

/// R5: a directory at the marker path prints the notice. Expansion path.
#[test]
fn cm_directory_marker_prints_notice_expansion() {
    directory_prints_notice(Shape::Expansion);
}

/// R5: the same on the `Skill` path.
#[test]
fn cm_directory_marker_prints_notice_skill() {
    directory_prints_notice(Shape::Skill);
}

/// R5: a FIFO at the marker path prints the notice, never opened, no hang.
#[test]
fn cm_fifo_marker_prints_notice_without_hanging() {
    let fx = Fx::new();
    mkfifo(&fx.marker());
    notice_cannot_end(&fx.mark(&Shape::Skill.close(SID)), "fifo");
    assert!(
        fs::symlink_metadata(fx.marker())
            .unwrap()
            .file_type()
            .is_fifo()
    );
}

/// R5: "H4: R5 does not skip a payload carrying `agent_id`": the mark is still made.
#[test]
fn cm_payload_carrying_agent_id_still_marks() {
    let fx = Fx::new();
    let mut p = Shape::Skill.close(SID);
    p["agent_id"] = json!("a02818fe6ab643c60");
    assert_silent(&fx.mark(&p), "agent_id present");
    assert_empty_regular(&fx.marker(), "agent_id present");
}

// ── R5: exit 0 always, never 2 ──

fn closed_stdout_exit0(shape: Shape) {
    // A marker that is created: nothing to say, still exit 0.
    let fx = Fx::new();
    let r = fx.exec(
        "close-mark",
        shape.close(SID).to_string().as_bytes(),
        &fx.tmp,
        true,
    );
    assert_eq!(
        r.code,
        Some(0),
        "{shape:?} success, stdout closed: {:?}",
        r.err
    );
    assert_empty_regular(&fx.marker(), "marker still made with stdout closed");
    // Notices that must be written, and cannot be.
    let mut bad = shape.close(SID);
    bad["session_id"] = json!("../x");
    let r = fx.exec("close-mark", bad.to_string().as_bytes(), &fx.tmp, true);
    assert_eq!(
        r.code,
        Some(0),
        "{shape:?} bad session_id, stdout closed: {:?}",
        r.err
    );
    let file = fx.base.join("tmpfile");
    fs::write(&file, b"x").unwrap();
    let r = fx.exec(
        "close-mark",
        shape.close(SID).to_string().as_bytes(),
        &file,
        true,
    );
    assert_eq!(
        r.code,
        Some(0),
        "{shape:?} TMPDIR a file, stdout closed: {:?}",
        r.err
    );
    let mut other = shape.close(SID);
    other["hook_event_name"] = json!("SessionStart");
    let r = fx.exec("close-mark", other.to_string().as_bytes(), &fx.tmp, true);
    assert_eq!(
        r.code,
        Some(0),
        "{shape:?} other event, stdout closed: {:?}",
        r.err
    );
}

/// R5: exit 0 with stdout's read end closed (exit 2 would block every slash command), on
/// each path that writes or tries to, expansion shape.
#[test]
fn cm_closed_stdout_exits_0_expansion() {
    closed_stdout_exit0(Shape::Expansion);
}

/// R5: the same on the `Skill` shape (exit 2 would block every `Skill` call).
#[test]
fn cm_closed_stdout_exits_0_skill() {
    closed_stdout_exit0(Shape::Skill);
}

fn tmpdir_unwritable(shape: Shape) {
    if is_root() {
        return;
    }
    let fx = Fx::new();
    let ro = fx.base.join("ro");
    fs::create_dir(&ro).unwrap();
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
    let _g = ModeGuard(ro.clone());
    let r = fx.mark_in(&shape.close(SID), &ro);
    notice_no_verdict(&r, &format!("{shape:?} unwritable TMPDIR"));
    assert!(names_in(&ro).is_empty(), "nothing created in {ro:?}");
}

/// R5: `TMPDIR` unwritable: exit 0, one notice that no verdict will print, no marker.
#[test]
fn cm_tmpdir_unwritable_exits_0_with_one_notice_expansion() {
    tmpdir_unwritable(Shape::Expansion);
}

/// R5: the same on the `Skill` shape.
#[test]
fn cm_tmpdir_unwritable_exits_0_with_one_notice_skill() {
    tmpdir_unwritable(Shape::Skill);
}

fn tmpdir_is_a_file(shape: Shape) {
    let fx = Fx::new();
    let file = fx.base.join("tmpfile");
    fs::write(&file, b"I am not a directory").unwrap();
    let r = fx.mark_in(&shape.close(SID), &file);
    notice_no_verdict(&r, &format!("{shape:?} TMPDIR names a file"));
    assert_eq!(fs::read(&file).unwrap(), b"I am not a directory");
    assert_eq!(
        fx.tree(),
        ["tmp", "tmp/t", "tmpfile"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect::<BTreeSet<_>>(),
        "no marker anywhere"
    );
}

/// R5: `TMPDIR` naming a file: exit 0, exactly one `systemMessage`, no marker. Expansion shape.
#[test]
fn cm_tmpdir_naming_a_file_exits_0_with_one_notice_expansion() {
    tmpdir_is_a_file(Shape::Expansion);
}

/// R5: the same on the `Skill` shape.
#[test]
fn cm_tmpdir_naming_a_file_exits_0_with_one_notice_skill() {
    tmpdir_is_a_file(Shape::Skill);
}

/// R5: a `TMPDIR` that does not exist is a failed create: one notice, exit 0.
#[test]
fn cm_tmpdir_missing_exits_0_with_one_notice() {
    let fx = Fx::new();
    let gone = fx.base.join("no-such-dir");
    let r = fx.mark_in(&Shape::Expansion.close(SID), &gone);
    notice_no_verdict(&r, "missing TMPDIR");
    assert!(!gone.exists());
}

// ── R6: close-verdict ──

/// The harness's real entry shape: `type` is `subagent` or `shell`, with a `status`; a subagent
/// also carries `agent_type`. Only `id` and `type` are ever read or printed.
fn task(id: &str, ty: &str) -> Value {
    let mut v = json!({"id": id, "type": ty, "status": "running"});
    if ty == "subagent" {
        v["agent_type"] = json!("general-purpose");
    }
    v
}

fn stop(tasks: &Value, msg: Option<&str>) -> Value {
    let mut p = json!({
        "hook_event_name": "Stop",
        "session_id": SID,
        "background_tasks": tasks,
        "stop_hook_active": false,
    });
    if let Some(m) = msg {
        p["last_assistant_message"] = json!(m);
    }
    p
}

fn running_line(items: &[(&str, &str)]) -> String {
    let body: Vec<String> = items.iter().map(|(i, t)| format!("{i} {t}")).collect();
    format!(
        "NOT STOPPABLE: {} running: {}",
        items.len(),
        body.join(", ")
    )
}

fn verdict_is(r: &Res, want: &str, what: &str) {
    assert_eq!(one_message(r, what), want, "{what}");
}

fn marker_kept(fx: &Fx, what: &str) {
    assert_empty_regular(&fx.marker(), what);
}

/// A closing message: some lead text, then the last line.
fn closing_with(last_line: &str) -> String {
    format!("Everything is committed and landed.\n\nNothing is held back.\n{last_line}")
}

// S-V1

/// S-V1: unparseable stdin prints nothing and leaves a present marker alone.
#[test]
fn cv_sv1_unparseable_stdin_is_silent_and_leaves_the_marker() {
    let fx = Fx::new();
    fx.put_marker();
    for raw in ["", "not json at all\n", "{\"background_tasks\":", "   "] {
        assert_silent(&fx.verdict_raw(raw), &format!("stdin {raw:?}"));
        marker_kept(&fx, &format!("stdin {raw:?}"));
    }
}

/// S-V1: `{}` prints nothing and leaves the marker alone.
#[test]
fn cv_sv1_empty_object_is_silent_and_leaves_the_marker() {
    let fx = Fx::new();
    fx.put_marker();
    assert_silent(&fx.verdict_raw("{}"), "{}");
    marker_kept(&fx, "{}");
}

/// S-V1 precedes S-V2 to S-V6: a `session_id` failing `is_session_id` prints nothing and
/// removes nothing, even with a marker at its digest, a running agent, or the closing line.
#[test]
fn cv_sv1_bad_session_id_is_silent_and_removes_nothing() {
    let fx = Fx::new();
    let bad: Vec<Value> = vec![
        json!("../x"),
        json!("a/b"),
        json!("x".repeat(65)),
        json!(""),
        json!(5),
        json!(null),
    ];
    for sid in bad {
        for (tasks, msg) in [
            (json!([task("a1", "subagent")]), None),
            (json!([]), Some(CLOSING_SENTENCE)),
            (json!("not an array"), None),
        ] {
            fx.put_marker();
            let sid_text = sid.as_str().unwrap_or("").to_owned();
            let at_digest = fx.tmp.join(Fx::marker_name(&sid_text));
            fs::write(&at_digest, b"").unwrap();
            let mut p = stop(&tasks, msg);
            p["session_id"] = sid.clone();
            assert_silent(&fx.verdict(&p), &format!("session_id {sid}, tasks {tasks}"));
            marker_kept(&fx, &format!("session_id {sid}"));
            assert!(at_digest.exists(), "the bad id's digest marker was removed");
        }
    }
    let mut p = stop(&json!([]), Some(CLOSING_SENTENCE));
    p.as_object_mut().unwrap().remove("session_id");
    assert_silent(&fx.verdict(&p), "no session_id");
    marker_kept(&fx, "no session_id");
}

// S-V2

/// S-V2: no marker (`ENOENT`) prints nothing, even with an agent running.
#[test]
fn cv_sv2_no_marker_is_silent_with_an_agent_running() {
    let fx = Fx::new();
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    assert_silent(&r, "no marker, one running");
    assert!(fx.marker_gone());
}

/// S-V2 precedes S-V3: no marker and a missing or malformed `background_tasks` is still silent.
#[test]
fn cv_sv2_no_marker_precedes_the_unknown_line() {
    let fx = Fx::new();
    let mut p = stop(&json!([]), None);
    p.as_object_mut().unwrap().remove("background_tasks");
    assert_silent(&fx.verdict(&p), "no marker, no array");
    assert_silent(
        &fx.verdict(&stop(&json!("garbage"), None)),
        "no marker, string for the array",
    );
    assert_silent(
        &fx.verdict(&stop(&json!([{"id": 1}]), None)),
        "no marker, malformed entry",
    );
}

/// S-V2: no marker prints nothing for `[]` and the closing line either.
#[test]
fn cv_sv2_no_marker_is_silent_for_the_closing_line() {
    let fx = Fx::new();
    let r = fx.verdict(&stop(&json!([]), Some(CLOSING_SENTENCE)));
    assert_silent(&r, "no marker, [] and the sentence");
}

/// S-V2: another session's marker does not count for this one.
#[test]
fn cv_sv2_another_sessions_marker_does_not_count() {
    let fx = Fx::new();
    fs::write(fx.tmp.join(Fx::marker_name(OTHER_SID)), b"").unwrap();
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    assert_silent(&r, "another session's marker");
    assert!(fx.tmp.join(Fx::marker_name(OTHER_SID)).exists());
}

/// S-V2 / R5: the marker's name is `puck-close-<first 16 hex of sha256>`: files named with the
/// raw id, a 12-character, a 20-character and a full-length digest do not count.
#[test]
fn cv_sv2_only_the_sixteen_hex_digest_name_counts() {
    let fx = Fx::new();
    let d = Fx::marker_name(SID);
    let hex16 = d.strip_prefix("puck-close-").unwrap().to_owned();
    let full: String = Sha256::digest(SID.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    for wrong in [
        format!("puck-close-{SID}"),
        format!("puck-close-{}", hex16.chars().take(12).collect::<String>()),
        format!("puck-close-{}", full.chars().take(20).collect::<String>()),
        format!("puck-close-{full}"),
        format!("puck-stash-{hex16}"),
        hex16.clone(),
    ] {
        fs::write(fx.tmp.join(&wrong), b"").unwrap();
    }
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    assert_silent(&r, "wrongly named markers");
    fs::write(fx.tmp.join(&d), b"").unwrap();
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    verdict_is(
        &r,
        &running_line(&[("a1", "subagent")]),
        "rightly named marker",
    );
}

/// S-V2: `ENOTDIR` (`TMPDIR` naming a file) is silent and exits 0, so a bad `TMPDIR` cannot
/// print at every Stop in every repo.
#[test]
fn cv_sv2_tmpdir_naming_a_file_is_silent() {
    let fx = Fx::new();
    let file = fx.base.join("tmpfile");
    fs::write(&file, b"not a dir").unwrap();
    for payload in [
        stop(&json!([task("a1", "subagent")]), None),
        stop(&json!([]), Some(CLOSING_SENTENCE)),
        stop(&json!("garbage"), None),
    ] {
        let r = fx.verdict_in(&payload, &file);
        assert_silent(&r, "TMPDIR names a file");
    }
    assert_eq!(fs::read(&file).unwrap(), b"not a dir");
}

/// S-V2: a `TMPDIR` that does not exist (`ENOENT`) is silent.
#[test]
fn cv_sv2_missing_tmpdir_is_silent() {
    let fx = Fx::new();
    let gone = fx.base.join("no-such-dir");
    let r = fx.verdict_in(&stop(&json!([task("a1", "subagent")]), None), &gone);
    assert_silent(&r, "missing TMPDIR");
}

// S-V3

/// S-V3: `background_tasks` missing, null, or not an array prints the UNKNOWN line, marker
/// remains.
#[test]
fn cv_sv3_background_tasks_not_an_array() {
    let fx = Fx::new();
    fx.put_marker();
    let mut missing = stop(&json!([]), None);
    missing.as_object_mut().unwrap().remove("background_tasks");
    verdict_is(&fx.verdict(&missing), UNKNOWN_LINE, "missing array");
    marker_kept(&fx, "missing array");
    for bad in [
        json!(null),
        json!("a1"),
        json!(3),
        json!(true),
        json!({"a1": "subagent"}),
    ] {
        verdict_is(
            &fx.verdict(&stop(&bad, None)),
            UNKNOWN_LINE,
            &format!("{bad}"),
        );
        marker_kept(&fx, &format!("{bad}"));
    }
}

/// S-V3: an entry without a string `id` and `type` (a lone missing or mistyped field, a
/// non-object) prints the UNKNOWN line, marker remains. The whole list is unknown, not a
/// partial print.
#[test]
fn cv_sv3_a_malformed_entry_makes_the_whole_list_unknown() {
    let fx = Fx::new();
    fx.put_marker();
    let good = task("a1", "subagent");
    let bads = [
        json!({"type": "subagent"}),
        json!({"id": "a2"}),
        json!({"id": 7, "type": "subagent"}),
        json!({"id": "a2", "type": 7}),
        json!({"id": null, "type": "subagent"}),
        json!({"id": "a2", "type": null}),
        json!({}),
        json!("a2"),
        json!(null),
        json!(12),
        json!(["a2", "subagent"]),
    ];
    for bad in bads {
        let tasks = json!([good.clone(), bad.clone()]);
        verdict_is(
            &fx.verdict(&stop(&tasks, None)),
            UNKNOWN_LINE,
            &format!("{bad}"),
        );
        marker_kept(&fx, &format!("{bad}"));
        let alone = json!([bad.clone()]);
        verdict_is(
            &fx.verdict(&stop(&alone, Some(CLOSING_SENTENCE))),
            UNKNOWN_LINE,
            &format!("{bad} alone, with the closing line"),
        );
        marker_kept(&fx, &format!("{bad} alone, with the closing line"));
    }
}

// S-V4

/// S-V4: one running agent: the NOT STOPPABLE line with its id and type; marker remains.
#[test]
fn cv_sv4_one_running_agent() {
    let fx = Fx::new();
    fx.put_marker();
    let r = fx.verdict(&stop(&json!([task("a02818fe6ab643c60", "subagent")]), None));
    verdict_is(
        &r,
        "NOT STOPPABLE: 1 running: a02818fe6ab643c60 subagent",
        "one running",
    );
    marker_kept(&fx, "one running");
}

/// S-V4: several entries: count, then `<id> <type>` joined with `, `, payload order.
#[test]
fn cv_sv4_several_entries_in_payload_order() {
    let fx = Fx::new();
    fx.put_marker();
    let tasks = json!([
        task("bq9k2m", "shell"),
        task("a02818fe6ab643c60", "subagent"),
        task("zz1", "subagent"),
    ]);
    let r = fx.verdict(&stop(&tasks, None));
    verdict_is(
        &r,
        &running_line(&[
            ("bq9k2m", "shell"),
            ("a02818fe6ab643c60", "subagent"),
            ("zz1", "subagent"),
        ]),
        "three running",
    );
    marker_kept(&fx, "three running");
}

/// S-V4: a non-empty list with the closing sentence keeps the marker and still says NOT
/// STOPPABLE: the sentence only removes at `[]`.
#[test]
fn cv_sv4_the_closing_sentence_does_not_remove_the_marker() {
    let fx = Fx::new();
    fx.put_marker();
    let r = fx.verdict(&stop(
        &json!([task("a1", "subagent")]),
        Some(&closing_with(CLOSING_SENTENCE)),
    ));
    verdict_is(
        &r,
        &running_line(&[("a1", "subagent")]),
        "running + sentence",
    );
    marker_kept(&fx, "running + sentence");
}

/// R6 / H6: "every Stop of a close prints": the same fixture three times prints three times.
#[test]
fn cv_sv4_prints_at_every_stop() {
    let fx = Fx::new();
    fx.put_marker();
    let p = stop(&json!([task("a1", "subagent")]), None);
    for i in 0..3 {
        verdict_is(
            &fx.verdict(&p),
            &running_line(&[("a1", "subagent")]),
            &format!("stop {i}"),
        );
        marker_kept(&fx, &format!("stop {i}"));
    }
}

/// R6's two-Stop fixture: `[]` with no sentence prints S-V5, then one running prints S-V4.
#[test]
fn cv_two_stops_nothing_running_then_one_running_print_both() {
    let fx = Fx::new();
    fx.put_marker();
    let r1 = fx.verdict(&stop(&json!([]), Some("Working on it.")));
    verdict_is(&r1, NO_TASK_LISTED, "stop 1, []");
    marker_kept(&fx, "stop 1");
    let r2 = fx.verdict(&stop(&json!([task("a1", "subagent")]), Some("Launched.")));
    verdict_is(&r2, &running_line(&[("a1", "subagent")]), "stop 2, running");
    marker_kept(&fx, "stop 2");
}

/// R6: neither `description` nor `command` of a shell entry reaches stdout or the marker.
#[test]
fn cv_sv4_never_prints_description_or_command() {
    let fx = Fx::new();
    fx.put_marker();
    let tasks = json!([
        {"id": "bq9k2m", "type": "shell",
         "command": "rm -rf /SECRET-COMMAND-7731", "description": "SECRET-DESCRIPTION-5528"},
        {"id": "a1", "type": "subagent",
         "description": "SECRET-DESCRIPTION-5528", "prompt": "SECRET-PROMPT-9904"},
    ]);
    let r = fx.verdict(&stop(&tasks, None));
    verdict_is(
        &r,
        &running_line(&[("bq9k2m", "shell"), ("a1", "subagent")]),
        "two with extra fields",
    );
    for leak in [
        "SECRET-COMMAND-7731",
        "SECRET-DESCRIPTION-5528",
        "SECRET-PROMPT-9904",
        "rm -rf",
    ] {
        assert!(!r.out.contains(leak), "{leak} leaked: {:?}", r.out);
        assert!(
            !r.err.contains(leak),
            "{leak} leaked to stderr: {:?}",
            r.err
        );
    }
    marker_kept(&fx, "marker stays empty");
}

/// R6: printed `id` and `type` pass `flatten`: control and bidi characters become spaces.
#[test]
fn cv_sv4_flattens_a_hostile_id_and_type() {
    let fx = Fx::new();
    fx.put_marker();
    let tasks = json!([task("ab\ncd\u{1b}[31mef\u{202e}gh", "ty\npe\u{200b}x")]);
    let r = fx.verdict(&stop(&tasks, None));
    let m = one_message(&r, "hostile id");
    assert!(m.starts_with("NOT STOPPABLE: 1 running: "), "{m:?}");
    assert_flat(&m, "hostile id");
    for frag in ["ab", "cd", "ef", "gh", "ty", "pe"] {
        assert!(m.contains(frag), "{frag} still named: {m:?}");
    }
    marker_kept(&fx, "hostile id");
}

/// R6: `id` and `type` are each cut at 64 characters.
#[test]
fn cv_sv4_cuts_id_and_type_at_64_characters() {
    let fx = Fx::new();
    fx.put_marker();
    let (id, ty) = ("x".repeat(100), "t".repeat(100));
    let r = fx.verdict(&stop(&json!([task(&id, &ty)]), None));
    verdict_is(
        &r,
        &running_line(&[(&"x".repeat(64), &"t".repeat(64))]),
        "100-char id and type",
    );
}

/// R6: the cut counts characters, not bytes.
#[test]
fn cv_sv4_the_cut_counts_characters_not_bytes() {
    let fx = Fx::new();
    fx.put_marker();
    let (id, ty) = ("é".repeat(100), "ü".repeat(100));
    let r = fx.verdict(&stop(&json!([task(&id, &ty)]), None));
    verdict_is(
        &r,
        &running_line(&[(&"é".repeat(64), &"ü".repeat(64))]),
        "100 two-byte characters",
    );
}

/// R6: a value of exactly 64 characters is kept whole.
#[test]
fn cv_sv4_a_value_of_exactly_64_characters_is_kept() {
    let fx = Fx::new();
    fx.put_marker();
    let (id, ty) = ("i".repeat(64), "t".repeat(64));
    let r = fx.verdict(&stop(&json!([task(&id, &ty)]), None));
    verdict_is(&r, &running_line(&[(&id, &ty)]), "64-char values");
}

fn many(n: usize) -> Value {
    Value::Array(
        (0..n)
            .map(|i| task(&format!("agent-{i:02}"), "subagent"))
            .collect(),
    )
}

/// R6: past 20 entries only 20 are printed and the line ends `+<k> more`.
#[test]
fn cv_sv4_a_list_past_twenty_ends_with_k_more() {
    let fx = Fx::new();
    fx.put_marker();
    let r = fx.verdict(&stop(&many(25), None));
    let m = one_message(&r, "25 entries");
    assert!(m.starts_with("NOT STOPPABLE: 25 running: "), "{m:?}");
    assert!(m.ends_with("+5 more"), "{m:?}");
    assert_eq!(
        m.matches(" subagent").count(),
        20,
        "exactly 20 printed: {m:?}"
    );
    assert!(m.contains("agent-00 subagent") && m.contains("agent-19 subagent"));
    assert!(
        !m.contains("agent-20"),
        "the 21st entry is not printed: {m:?}"
    );
    marker_kept(&fx, "25 entries");
}

/// R6: exactly 20 entries print whole, with no `more` tail.
#[test]
fn cv_sv4_exactly_twenty_entries_print_whole() {
    let fx = Fx::new();
    fx.put_marker();
    let r = fx.verdict(&stop(&many(20), None));
    let m = one_message(&r, "20 entries");
    assert!(m.starts_with("NOT STOPPABLE: 20 running: "), "{m:?}");
    assert!(!m.contains("more"), "{m:?}");
    assert_eq!(m.matches(" subagent").count(), 20, "{m:?}");
}

/// R6: 21 entries print 20 and `+1 more`.
#[test]
fn cv_sv4_twenty_one_entries_end_with_one_more() {
    let fx = Fx::new();
    fx.put_marker();
    let r = fx.verdict(&stop(&many(21), None));
    let m = one_message(&r, "21 entries");
    assert!(m.starts_with("NOT STOPPABLE: 21 running: "), "{m:?}");
    assert!(m.ends_with("+1 more"), "{m:?}");
    assert_eq!(m.matches(" subagent").count(), 20, "{m:?}");
}

/// Exit 0 with stdout's read end closed, for the verdict that must be written.
#[test]
fn cv_closed_stdout_exits_0() {
    let fx = Fx::new();
    fx.put_marker();
    let p = stop(&json!([task("a1", "subagent")]), None);
    let r = fx.exec("close-verdict", p.to_string().as_bytes(), &fx.tmp, true);
    assert_eq!(r.code, Some(0), "stderr={:?}", r.err);
    let p = stop(&json!([]), Some(CLOSING_SENTENCE));
    let r = fx.exec("close-verdict", p.to_string().as_bytes(), &fx.tmp, true);
    assert_eq!(r.code, Some(0), "stderr={:?}", r.err);
}

// S-V5

/// S-V5: `[]` and no `last_assistant_message`: the Nothing running line, marker remains.
#[test]
fn cv_sv5_an_absent_message_keeps_the_marker() {
    let fx = Fx::new();
    fx.put_marker();
    verdict_is(
        &fx.verdict(&stop(&json!([]), None)),
        NO_TASK_LISTED,
        "absent",
    );
    marker_kept(&fx, "absent message");
}

/// S-V5: a `last_assistant_message` that is not a string is an absent message.
#[test]
fn cv_sv5_a_non_string_message_keeps_the_marker() {
    let fx = Fx::new();
    fx.put_marker();
    for bad in [
        json!(null),
        json!(7),
        json!(["a"]),
        json!({"text": CLOSING_SENTENCE}),
    ] {
        let mut p = stop(&json!([]), None);
        p["last_assistant_message"] = bad.clone();
        verdict_is(&fx.verdict(&p), NO_TASK_LISTED, &format!("message {bad}"));
        marker_kept(&fx, &format!("message {bad}"));
    }
}

fn s_v5_keeps(fx: &Fx, msg: &str, what: &str) {
    fx.put_marker();
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some(msg))),
        NO_TASK_LISTED,
        what,
    );
    marker_kept(fx, what);
}

/// S-V5: the sentence followed by one more line is not a close.
#[test]
fn cv_sv5_the_sentence_followed_by_one_more_line() {
    let fx = Fx::new();
    s_v5_keeps(
        &fx,
        &format!("{CLOSING_SENTENCE}\nOne more thing."),
        "sentence then a line",
    );
    s_v5_keeps(
        &fx,
        &format!("{CLOSING_SENTENCE}\n\nOne more thing."),
        "sentence, blank, a line",
    );
}

/// S-V5: the sentence mid-message, above other lines.
#[test]
fn cv_sv5_the_sentence_mid_message() {
    let fx = Fx::new();
    s_v5_keeps(
        &fx,
        &format!("Intro.\n{CLOSING_SENTENCE}\nStill talking."),
        "sentence in the middle",
    );
}

/// S-V5: the sentence inside a longer last line, before or after other text.
#[test]
fn cv_sv5_the_sentence_inside_a_longer_last_line() {
    let fx = Fx::new();
    s_v5_keeps(
        &fx,
        &format!("Done.\nNote: {CLOSING_SENTENCE}"),
        "text before",
    );
    s_v5_keeps(
        &fx,
        &format!("Done.\n{CLOSING_SENTENCE} Thanks."),
        "text after",
    );
    s_v5_keeps(
        &fx,
        &format!("Done.\n{CLOSING_SENTENCE}{CLOSING_SENTENCE}"),
        "twice on a line",
    );
}

/// S-V5: one character off is a miss, in every direction a model drifts.
#[test]
fn cv_sv5_one_character_off() {
    let fx = Fx::new();
    let no_period = CLOSING_SENTENCE.trim_end_matches('.');
    let lower = CLOSING_SENTENCE.replacen("Stop", "stop", 1);
    let dbl_space = CLOSING_SENTENCE.replacen("verdict below.", "verdict  below.", 1);
    let typo = CLOSING_SENTENCE.replacen("unverified", "unverifed", 1);
    let em_dash = CLOSING_SENTENCE.replacen("below. No", "below \u{2014} No", 1);
    for (msg, what) in [
        (no_period.to_owned(), "final period dropped"),
        (lower, "first letter lower-cased"),
        (dbl_space, "doubled inner space"),
        (typo, "a letter dropped"),
        (em_dash, "inner punctuation restyled"),
        (format!("{CLOSING_SENTENCE}."), "an extra period"),
        (format!("{CLOSING_SENTENCE}!"), "an exclamation mark"),
    ] {
        s_v5_keeps(&fx, &closing_with(&msg), what);
    }
}

/// S-V5: only the trim set is tolerated at the ends: other wrappers are a miss, so a build
/// that strips all punctuation fails.
#[test]
fn cv_sv5_wrappers_outside_the_trim_set_are_a_miss() {
    let fx = Fx::new();
    for (msg, what) in [
        (format!("({CLOSING_SENTENCE})"), "parentheses"),
        (format!("[{CLOSING_SENTENCE}]"), "brackets"),
        (format!("~~{CLOSING_SENTENCE}~~"), "strikethrough"),
        (format!("- {CLOSING_SENTENCE}"), "a list bullet"),
        (format!("# {CLOSING_SENTENCE}"), "a heading"),
        (format!("{CLOSING_SENTENCE} :)"), "a trailing emoticon"),
        (format!("\u{ab}{CLOSING_SENTENCE}\u{bb}"), "guillemets"),
    ] {
        s_v5_keeps(&fx, &closing_with(&msg), what);
    }
}

/// S-V5: trim-set characters INSIDE the line, not at its ends, are a miss.
#[test]
fn cv_sv5_wrapper_characters_inside_the_line_are_a_miss() {
    let fx = Fx::new();
    let inner = CLOSING_SENTENCE.replacen("No verdict", "*No verdict", 1);
    s_v5_keeps(&fx, &closing_with(&inner), "an asterisk inside");
    let inner = CLOSING_SENTENCE.replacen("below.", "`below`.", 1);
    s_v5_keeps(&fx, &closing_with(&inner), "backticks inside");
}

/// S-V5: a different sentence is a miss.
#[test]
fn cv_sv5_an_unrelated_last_line_is_a_miss() {
    let fx = Fx::new();
    s_v5_keeps(&fx, "It's safe to stop.", "a safe-to-stop claim");
    s_v5_keeps(&fx, "", "an empty message");
    s_v5_keeps(&fx, "   ", "a blank message");
}

// S-V6

fn s_v6_removes(msg: &str, what: &str) {
    let fx = Fx::new();
    fx.put_marker();
    let r = fx.verdict(&stop(&json!([]), Some(msg)));
    verdict_is(&r, NO_TASK_LISTED, what);
    assert!(
        fx.marker_gone(),
        "{what}: the marker must be removed at [] with the match"
    );
}

/// S-V6: the sentence alone, the whole message: the close is over, marker removed.
#[test]
fn cv_sv6_the_sentence_alone() {
    s_v6_removes(CLOSING_SENTENCE, "the sentence alone");
}

/// S-V6: the sentence as the last line after other lines.
#[test]
fn cv_sv6_the_sentence_after_other_lines() {
    s_v6_removes(&closing_with(CLOSING_SENTENCE), "after lines");
    s_v6_removes(
        &format!("Line one.\n\n```\ncode\n```\n\n- a list\n{CLOSING_SENTENCE}"),
        "after a list and a fenced block",
    );
}

/// S-V6: bold.
#[test]
fn cv_sv6_bold() {
    s_v6_removes(&closing_with(&format!("**{CLOSING_SENTENCE}**")), "bold");
}

/// S-V6: italic, both spellings.
#[test]
fn cv_sv6_italic() {
    s_v6_removes(
        &closing_with(&format!("_{CLOSING_SENTENCE}_")),
        "underscore italic",
    );
    s_v6_removes(
        &closing_with(&format!("*{CLOSING_SENTENCE}*")),
        "asterisk italic",
    );
}

/// S-V6: backticks.
#[test]
fn cv_sv6_backticks() {
    s_v6_removes(&closing_with(&format!("`{CLOSING_SENTENCE}`")), "backticks");
}

/// S-V6: straight quotes, double and single.
#[test]
fn cv_sv6_straight_quotes() {
    s_v6_removes(
        &closing_with(&format!("\"{CLOSING_SENTENCE}\"")),
        "double quotes",
    );
    s_v6_removes(
        &closing_with(&format!("'{CLOSING_SENTENCE}'")),
        "single quotes",
    );
}

/// S-V6: curly quotes, double (U+201C U+201D) and single (U+2018 U+2019).
#[test]
fn cv_sv6_curly_quotes() {
    s_v6_removes(
        &closing_with(&format!("\u{201c}{CLOSING_SENTENCE}\u{201d}")),
        "curly double",
    );
    s_v6_removes(
        &closing_with(&format!("\u{2018}{CLOSING_SENTENCE}\u{2019}")),
        "curly single",
    );
}

/// S-V6: a blockquote line.
#[test]
fn cv_sv6_blockquote() {
    s_v6_removes(
        &closing_with(&format!("> {CLOSING_SENTENCE}")),
        "blockquote",
    );
    s_v6_removes(
        &closing_with(&format!(">{CLOSING_SENTENCE}")),
        "blockquote without a space",
    );
    s_v6_removes(
        &closing_with(&format!("> > {CLOSING_SENTENCE}")),
        "nested blockquote",
    );
}

/// S-V6: wrappers stacked, each end a run of trim-set characters and whitespace.
#[test]
fn cv_sv6_stacked_wrappers() {
    s_v6_removes(
        &closing_with(&format!("> **`{CLOSING_SENTENCE}`**")),
        "quote, bold, code",
    );
    s_v6_removes(
        &closing_with(&format!("***{CLOSING_SENTENCE}***")),
        "bold italic",
    );
    s_v6_removes(
        &closing_with(&format!("\"_{CLOSING_SENTENCE}_\"")),
        "quotes around italics",
    );
}

/// S-V6: surrounding whitespace on the line, spaces and tabs.
#[test]
fn cv_sv6_surrounding_whitespace() {
    s_v6_removes(
        &closing_with(&format!("{CLOSING_SENTENCE}   ")),
        "trailing spaces",
    );
    s_v6_removes(
        &closing_with(&format!("{CLOSING_SENTENCE}\t \t")),
        "trailing tabs",
    );
    s_v6_removes(
        &closing_with(&format!("   {CLOSING_SENTENCE}")),
        "leading spaces",
    );
    s_v6_removes(
        &closing_with(&format!("  > ** {CLOSING_SENTENCE} ** \t")),
        "mixed",
    );
}

/// S-V6 removes a marker holding 1 MiB: the content is never read, so it behaves as empty.
#[test]
fn cv_sv6_a_one_mebibyte_marker_is_removed() {
    let fx = Fx::new();
    fs::write(fx.marker(), vec![b'z'; 1024 * 1024]).unwrap();
    let r = fx.verdict(&stop(&json!([]), Some(CLOSING_SENTENCE)));
    verdict_is(&r, NO_TASK_LISTED, "1 MiB marker");
    assert!(fx.marker_gone());
}

/// S-V4 on a 1 MiB marker prints its line and leaves the marker.
#[test]
fn cv_sv4_a_one_mebibyte_marker_behaves_as_an_empty_one() {
    let fx = Fx::new();
    fs::write(fx.marker(), vec![b'z'; 1024 * 1024]).unwrap();
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    verdict_is(&r, &running_line(&[("a1", "subagent")]), "1 MiB marker");
    assert_eq!(fs::metadata(fx.marker()).unwrap().len(), 1024 * 1024);
}

/// S-V6 removes a marker of unparseable bytes (NULs, invalid UTF-8, a half JSON).
#[test]
fn cv_sv6_a_marker_of_unparseable_bytes_is_removed() {
    let fx = Fx::new();
    fs::write(fx.marker(), b"\x00\xff\xfe{\"unterminated\x00\x80").unwrap();
    let r = fx.verdict(&stop(&json!([]), Some(CLOSING_SENTENCE)));
    verdict_is(&r, NO_TASK_LISTED, "binary marker");
    assert!(fx.marker_gone());
}

/// S-V4 on a marker of unparseable bytes prints and keeps it.
#[test]
fn cv_sv4_a_marker_of_unparseable_bytes_behaves_as_an_empty_one() {
    let fx = Fx::new();
    fs::write(fx.marker(), b"\x00\xff\xfe{\"unterminated\x00\x80").unwrap();
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    verdict_is(&r, &running_line(&[("a1", "subagent")]), "binary marker");
    assert!(fx.marker_exists());
}

/// S-V6 then S-V2: after the close ends, the next Stop is silent, whatever it lists.
#[test]
fn cv_sv6_the_next_stop_after_the_close_is_silent() {
    let fx = Fx::new();
    fx.put_marker();
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some(CLOSING_SENTENCE))),
        NO_TASK_LISTED,
        "closing stop",
    );
    assert_silent(
        &fx.verdict(&stop(&json!([task("a1", "subagent")]), None)),
        "the Stop after the close",
    );
}

/// The whole close, the way the spec's D-5 tells it: a mid-close `[]` Stop that misses the
/// match, a launch (a verdict still prints), then the closing message (verdict, marker gone).
#[test]
fn cv_sv6_a_launch_between_an_early_empty_stop_and_the_closing_stop_still_prints() {
    let fx = Fx::new();
    fx.put_marker();
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some("Landing now."))),
        NO_TASK_LISTED,
        "mid-close []",
    );
    marker_kept(&fx, "mid-close []");
    verdict_is(
        &fx.verdict(&stop(
            &json!([task("a1", "subagent")]),
            Some("Launched one."),
        )),
        &running_line(&[("a1", "subagent")]),
        "after a launch",
    );
    marker_kept(&fx, "after a launch");
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some(&closing_with(CLOSING_SENTENCE)))),
        NO_TASK_LISTED,
        "closing stop",
    );
    assert!(fx.marker_gone());
}

/// S-V6: "A failed removal is ignored, with nothing more printed and exit 0, and the next Stop
/// prints again": a regular marker in a read-only temp directory.
#[test]
fn cv_sv6_a_failed_removal_is_ignored_and_prints_again() {
    if is_root() {
        return;
    }
    let fx = Fx::new();
    fx.put_marker();
    fs::set_permissions(&fx.tmp, fs::Permissions::from_mode(0o555)).unwrap();
    let _g = ModeGuard(fx.tmp.clone());
    let p = stop(&json!([]), Some(CLOSING_SENTENCE));
    verdict_is(&fx.verdict(&p), NO_TASK_LISTED, "removal fails");
    marker_kept(&fx, "removal fails");
    verdict_is(
        &fx.verdict(&p),
        NO_TASK_LISTED,
        "the next Stop prints again",
    );
    marker_kept(&fx, "next Stop");
}

/// A message of about 600 KB (under the stdin cap) whose last line is the sentence: matched,
/// within the bound. (Was 2 MiB; a payload over the cap is silent, see `*_stdin_cap_*`.)
#[test]
fn cv_sv6_a_large_message_under_the_cap_matches_on_its_last_line() {
    let fx = Fx::new();
    fx.put_marker();
    let msg = format!(
        "{}{CLOSING_SENTENCE}",
        "filler filler filler\n".repeat(30_000)
    );
    assert!(msg.len() > 500_000 && msg.len() < STDIN_CAP);
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some(&msg))),
        NO_TASK_LISTED,
        "600 KB",
    );
    assert!(fx.marker_gone());
}

// S-V7

#[derive(Clone, Copy, Debug)]
enum Kind {
    Fifo,
    Dir,
    SymlinkToFile,
    SymlinkDangling,
    SymlinkToDir,
}

impl Kind {
    /// Puts the non-regular entry at the marker path.
    fn place(self, fx: &Fx) {
        let m = fx.marker();
        match self {
            Self::Fifo => mkfifo(&m),
            Self::Dir => {
                fs::create_dir(&m).unwrap();
                fs::write(m.join("keep"), b"inside").unwrap();
            }
            Self::SymlinkToFile => {
                fs::write(fx.base.join("target"), b"PRECIOUS").unwrap();
                symlink(fx.base.join("target"), &m).unwrap();
            }
            Self::SymlinkDangling => symlink(fx.base.join("nowhere"), &m).unwrap(),
            Self::SymlinkToDir => {
                fs::create_dir(fx.base.join("targetdir")).unwrap();
                fs::write(fx.base.join("targetdir").join("keep"), b"inside").unwrap();
                symlink(fx.base.join("targetdir"), &m).unwrap();
            }
        }
    }

    /// The entry is still there, as it was, with whatever it points at intact.
    fn assert_untouched(self, fx: &Fx, what: &str) {
        let ft = fs::symlink_metadata(fx.marker())
            .unwrap_or_else(|e| panic!("{self:?} {what}: marker removed ({e})"))
            .file_type();
        match self {
            Self::Fifo => assert!(ft.is_fifo(), "{what}: still a FIFO"),
            Self::Dir => {
                assert!(ft.is_dir(), "{what}: still a directory");
                assert_eq!(fs::read(fx.marker().join("keep")).unwrap(), b"inside");
            }
            Self::SymlinkToFile => {
                assert!(ft.is_symlink(), "{what}: still a symlink");
                assert_eq!(fs::read(fx.base.join("target")).unwrap(), b"PRECIOUS");
            }
            Self::SymlinkDangling => {
                assert!(ft.is_symlink(), "{what}: still a symlink");
                assert!(!fx.base.join("nowhere").exists(), "{what}: target created");
            }
            Self::SymlinkToDir => {
                assert!(ft.is_symlink(), "{what}: still a symlink");
                assert_eq!(
                    fs::read(fx.base.join("targetdir").join("keep")).unwrap(),
                    b"inside"
                );
            }
        }
    }
}

/// S-V7: under an S-V4 payload and an S-V6 payload the row's line prints, the entry is left,
/// never opened or removed, and nothing hangs.
fn s_v7(kind: Kind) {
    let fx = Fx::new();
    kind.place(&fx);
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    verdict_is(
        &r,
        &running_line(&[("a1", "subagent")]),
        &format!("{kind:?} S-V4"),
    );
    kind.assert_untouched(&fx, "after S-V4");
    let r = fx.verdict(&stop(&json!([]), Some(CLOSING_SENTENCE)));
    verdict_is(&r, NO_TASK_LISTED, &format!("{kind:?} S-V6"));
    kind.assert_untouched(&fx, "after S-V6");
}

/// S-V7: a FIFO at the marker path (a read of it would hang).
#[test]
fn cv_sv7_fifo_prints_the_row_line_and_is_left() {
    s_v7(Kind::Fifo);
}

/// S-V7: a directory at the marker path (an unlink would fail, a recursive removal would not).
#[test]
fn cv_sv7_directory_prints_the_row_line_and_is_left() {
    s_v7(Kind::Dir);
}

/// S-V7: a symlink to a regular file (a `stat` would call it regular and remove the link).
#[test]
fn cv_sv7_symlink_to_a_file_prints_the_row_line_and_is_left() {
    s_v7(Kind::SymlinkToFile);
}

/// S-V7: a dangling symlink is an entry that exists, not S-V2's `ENOENT`.
#[test]
fn cv_sv7_dangling_symlink_prints_the_row_line_and_is_left() {
    s_v7(Kind::SymlinkDangling);
}

/// S-V7: a symlink to a directory.
#[test]
fn cv_sv7_symlink_to_a_directory_prints_the_row_line_and_is_left() {
    s_v7(Kind::SymlinkToDir);
}

/// S-V7 applies to S-V3 and S-V5 as well: S-V3's line over a directory, S-V5's over a symlink.
#[test]
fn cv_sv7_applies_to_the_unknown_and_nothing_running_rows() {
    let fx = Fx::new();
    Kind::Dir.place(&fx);
    verdict_is(
        &fx.verdict(&stop(&json!("garbage"), None)),
        UNKNOWN_LINE,
        "S-V3 over a directory",
    );
    Kind::Dir.assert_untouched(&fx, "after S-V3");
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some("Landing."))),
        NO_TASK_LISTED,
        "S-V5 over a directory",
    );
    Kind::Dir.assert_untouched(&fx, "after S-V5");
    let fx = Fx::new();
    Kind::SymlinkToFile.place(&fx);
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some("Landing."))),
        NO_TASK_LISTED,
        "S-V5 over a symlink",
    );
    Kind::SymlinkToFile.assert_untouched(&fx, "after S-V5");
}

/// S-V7: `EACCES` from the `lstat` (a `TMPDIR` without its search bit) takes the row's line:
/// the marker may be there, unreadable by path, so a true line still prints.
#[test]
fn cv_sv7_eacces_from_the_lstat_prints_the_row_line() {
    if is_root() {
        return;
    }
    let fx = Fx::new();
    fx.put_marker();
    fs::set_permissions(&fx.tmp, fs::Permissions::from_mode(0o000)).unwrap();
    let _g = ModeGuard(fx.tmp.clone());
    assert!(
        fs::symlink_metadata(fx.marker()).is_err(),
        "fixture: the lstat must fail"
    );
    let r = fx.verdict(&stop(&json!([task("a1", "subagent")]), None));
    verdict_is(&r, &running_line(&[("a1", "subagent")]), "EACCES, S-V4");
    let r = fx.verdict(&stop(&json!([]), Some(CLOSING_SENTENCE)));
    verdict_is(&r, NO_TASK_LISTED, "EACCES, S-V6");
    drop(fs::set_permissions(
        &fx.tmp,
        fs::Permissions::from_mode(0o755),
    ));
    marker_kept(&fx, "EACCES");
}

// ── Chains: both verbs on one TMPDIR, no digest computed ──

fn chain(shape: Shape) {
    let fx = Fx::new();
    // Before the close: no marker, no verdict, whatever runs.
    assert_silent(
        &fx.verdict(&stop(&json!([task("a1", "subagent")]), None)),
        "before the close",
    );
    // The close is invoked.
    assert_silent(&fx.mark(&shape.close(SID)), "mark");
    // The wait path: NOT STOPPABLE, then the notification turn's Nothing running, which misses.
    verdict_is(
        &fx.verdict(&stop(&json!([task("a1", "subagent")]), Some("Waiting."))),
        &running_line(&[("a1", "subagent")]),
        "waiting",
    );
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some("The agent finished."))),
        NO_TASK_LISTED,
        "notification turn",
    );
    // The closing message.
    verdict_is(
        &fx.verdict(&stop(&json!([]), Some(&closing_with(CLOSING_SENTENCE)))),
        NO_TASK_LISTED,
        "closing message",
    );
    assert!(
        names_in(&fx.tmp).is_empty(),
        "marker gone: {:?}",
        names_in(&fx.tmp)
    );
    assert_silent(
        &fx.verdict(&stop(&json!([task("b2", "shell")]), None)),
        "after the close",
    );
}

/// R5 + R6 end to end, a typed close: marked at expansion, a verdict at each Stop, removed at
/// the closing message.
#[test]
fn cv_chain_typed_close() {
    chain(Shape::Expansion);
}

/// R5 + R6 end to end, a `Skill` close.
#[test]
fn cv_chain_skill_close() {
    chain(Shape::Skill);
}

// ── Additions from the code reviews of the closing verdict ──

fn non_close_name_with_bad_session_id_is_silent(shape: Shape) {
    let fx = Fx::new();
    let bad: Vec<Value> = vec![
        json!("../x"),
        json!("a/b"),
        json!("x".repeat(65)),
        json!(""),
        json!(5),
    ];
    for name in ["other", "stash", "xend-session", "puck:stash", ""] {
        for sid in &bad {
            let mut p = shape.payload(name, SID);
            p["session_id"] = sid.clone();
            assert_silent(&fx.mark(&p), &format!("{shape:?} name {name:?} sid {sid}"));
            assert_eq!(fx.tree(), Fx::pristine_tree(), "{name:?} sid {sid}");
        }
        let mut p = shape.payload(name, SID);
        p.as_object_mut().unwrap().remove("session_id");
        assert_silent(&fx.mark(&p), &format!("{shape:?} name {name:?} no sid"));
    }
}

/// R5, check order: the NAME is checked before the id. A slash command or `Skill` call that is
/// not the close must stay silent whatever its `session_id` looks like; checking the id first
/// would print a notice on every one of them the day the harness's id format changes.
#[test]
fn cm_a_non_close_name_with_a_bad_session_id_is_silent_expansion() {
    non_close_name_with_bad_session_id_is_silent(Shape::Expansion);
}

/// R5, check order, `Skill` path.
#[test]
fn cm_a_non_close_name_with_a_bad_session_id_is_silent_skill() {
    non_close_name_with_bad_session_id_is_silent(Shape::Skill);
}

/// R5: "unparseable stdin is silent": JSON that is not an object (`[1]`, `5`, `null`, `"x"`)
/// is silent, exit 0, nothing created.
#[test]
fn cm_json_non_objects_are_silent() {
    let fx = Fx::new();
    for raw in ["[1]", "5", "null", "\"x\""] {
        assert_silent(&fx.mark_raw(raw), &format!("stdin {raw}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "stdin {raw}");
    }
}

/// R6 / S-V1: the same non-objects are silent for `close-verdict` and leave a present marker.
#[test]
fn cv_json_non_objects_are_silent_and_leave_the_marker() {
    let fx = Fx::new();
    fx.put_marker();
    for raw in ["[1]", "5", "null", "\"x\""] {
        assert_silent(&fx.verdict_raw(raw), &format!("stdin {raw}"));
        marker_kept(&fx, &format!("stdin {raw}"));
    }
}

/// R5: a non-empty payload with no `hook_event_name` is "another event": one notice, nothing
/// created, even when it carries a close-shaped name.
#[test]
fn cm_a_payload_without_hook_event_name_prints_one_notice() {
    let fx = Fx::new();
    let payloads = [
        json!({"session_id": SID, "command_name": "puck:end-session"}),
        json!({"session_id": SID, "tool_name": "Skill", "tool_input": {"skill": "end-session"}}),
        json!({"unrelated": 1}),
    ];
    for p in payloads {
        one_message(&fx.mark(&p), &format!("payload {p}"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "payload {p}");
    }
}

/// S-V5, pinned choice: the harness trims a message's trailing whitespace, so a last line that
/// is EMPTY (the sentence then blank lines) is not the closing line. Misses, marker kept.
#[test]
fn cv_sv5_the_sentence_followed_by_blank_lines_is_a_miss() {
    let fx = Fx::new();
    s_v5_keeps(
        &fx,
        &format!("{CLOSING_SENTENCE}\n\n"),
        "sentence, two newlines",
    );
    s_v5_keeps(
        &fx,
        &format!("{}\n\n", closing_with(CLOSING_SENTENCE)),
        "closing message, two newlines",
    );
}

/// `v` serialised with a `pad` string field sized so the whole payload is exactly `total` bytes.
fn padded(mut v: Value, total: usize) -> Vec<u8> {
    v["pad"] = json!("");
    let base = v.to_string().len();
    assert!(base < total, "fixture bigger than the target size");
    v["pad"] = json!("x".repeat(total - base));
    let s = v.to_string();
    assert_eq!(s.len(), total);
    s.into_bytes()
}

fn mark_raw_bytes(fx: &Fx, b: &[u8]) -> Res {
    fx.exec("close-mark", b, &fx.tmp, false)
}

fn verdict_raw_bytes(fx: &Fx, b: &[u8]) -> Res {
    fx.exec("close-verdict", b, &fx.tmp, false)
}

/// R5 control for the cap tests: a padded close well under the cap still marks, so the
/// over-cap silence below is the cap and not a broken fixture.
#[test]
fn cm_a_padded_close_under_the_stdin_cap_still_marks() {
    let fx = Fx::new();
    let r = mark_raw_bytes(&fx, &padded(Shape::Skill.close(SID), 100_000));
    assert_silent(&r, "100 KB close");
    assert_empty_regular(&fx.marker(), "100 KB close");
}

/// R5, stdin cap (INFERENCE: 1 MiB, the spec on main names none yet): a payload one byte over
/// the cap is silent, exit 0, and creates nothing, on each event shape.
#[test]
fn cm_stdin_cap_plus_one_is_silent_and_creates_nothing() {
    for shape in [Shape::Expansion, Shape::Skill] {
        let fx = Fx::new();
        let r = mark_raw_bytes(&fx, &padded(shape.close(SID), STDIN_CAP + 1));
        assert_silent(&r, &format!("{shape:?} cap+1"));
        assert_eq!(fx.tree(), Fx::pristine_tree(), "{shape:?} cap+1");
    }
}

/// R6 control: a padded S-V4 payload under the cap prints its line.
#[test]
fn cv_a_padded_payload_under_the_stdin_cap_still_prints() {
    let fx = Fx::new();
    fx.put_marker();
    let p = stop(&json!([task("a1", "subagent")]), None);
    let r = verdict_raw_bytes(&fx, &padded(p, 100_000));
    verdict_is(&r, &running_line(&[("a1", "subagent")]), "100 KB payload");
}

/// R6, stdin cap (INFERENCE as above): one byte over is silent, exit 0, and the marker is
/// neither read into a line nor removed, for an S-V4 and for an S-V6 payload.
#[test]
fn cv_stdin_cap_plus_one_is_silent_and_removes_nothing() {
    let fx = Fx::new();
    fx.put_marker();
    let running = stop(&json!([task("a1", "subagent")]), None);
    assert_silent(
        &verdict_raw_bytes(&fx, &padded(running, STDIN_CAP + 1)),
        "S-V4 payload, cap+1",
    );
    marker_kept(&fx, "S-V4 payload, cap+1");
    let closing = stop(&json!([]), Some(CLOSING_SENTENCE));
    assert_silent(
        &verdict_raw_bytes(&fx, &padded(closing, STDIN_CAP + 1)),
        "S-V6 payload, cap+1",
    );
    marker_kept(&fx, "S-V6 payload, cap+1");
}

/// A cwd with an empty `rel` directory inside it and nothing else.
fn cwd_fixture(fx: &Fx) -> PathBuf {
    let cwd = fx.base.join("cwd");
    fs::create_dir(&cwd).unwrap();
    fs::create_dir(cwd.join("rel")).unwrap();
    cwd
}

fn assert_cwd_untouched(cwd: &Path, what: &str) {
    assert_eq!(
        names_in(cwd),
        vec!["rel".to_owned()],
        "{what}: cwd gained entries"
    );
    assert!(
        names_in(&cwd.join("rel")).is_empty(),
        "{what}: ./rel gained entries"
    );
}

/// A session id used only by the relative-`TMPDIR` tests: a wrong build that falls back to the
/// real `/tmp` leaves a stray marker, and this id makes it identifiable.
const PROBE_SID: &str = "tmpdir-probe-4129";

fn relative_tmpdir_mark(value: &str) {
    for shape in [Shape::Expansion, Shape::Skill] {
        let fx = Fx::new();
        let cwd = cwd_fixture(&fx);
        let p = shape.close(PROBE_SID);
        let r = fx.exec_in(
            "close-mark",
            p.to_string().as_bytes(),
            std::ffi::OsStr::new(value),
            &cwd,
            false,
        );
        one_message(&r, &format!("{shape:?} TMPDIR={value:?}"));
        assert_cwd_untouched(&cwd, &format!("{shape:?} TMPDIR={value:?}"));
    }
}

/// A marker where a relative `TMPDIR` would resolve it: a build that honours it prints.
fn relative_tmpdir_verdict(value: &str) {
    let fx = Fx::new();
    let cwd = cwd_fixture(&fx);
    let dir = if value == "rel" {
        cwd.join("rel")
    } else {
        cwd.clone()
    };
    let at = dir.join(Fx::marker_name(PROBE_SID));
    fs::write(&at, b"").unwrap();
    let mut running = stop(&json!([task("a1", "subagent")]), None);
    running["session_id"] = json!(PROBE_SID);
    let mut closing = stop(&json!([]), Some(CLOSING_SENTENCE));
    closing["session_id"] = json!(PROBE_SID);
    for (p, what) in [(running, "S-V4 payload"), (closing, "S-V6 payload")] {
        let r = fx.exec_in(
            "close-verdict",
            p.to_string().as_bytes(),
            std::ffi::OsStr::new(value),
            &cwd,
            false,
        );
        assert_silent(&r, &format!("TMPDIR={value:?} {what}"));
        assert!(
            at.exists(),
            "TMPDIR={value:?} {what}: the marker was removed"
        );
    }
}

/// R5 (lead's ruling from Warden): an empty `TMPDIR` writes nothing into the cwd; one notice.
#[test]
fn cm_an_empty_tmpdir_writes_nothing_into_the_cwd() {
    relative_tmpdir_mark("");
}

/// R5: `TMPDIR=.` writes nothing into the cwd; one notice.
#[test]
fn cm_a_dot_tmpdir_writes_nothing_into_the_cwd() {
    relative_tmpdir_mark(".");
}

/// R5: `TMPDIR=rel` (a relative path that exists in the cwd) writes nothing into the cwd; one notice.
#[test]
fn cm_a_relative_tmpdir_writes_nothing_into_the_cwd() {
    relative_tmpdir_mark("rel");
}

/// R6 (S-V2): an empty `TMPDIR` is no marker: silent, and a marker in the cwd is not found.
#[test]
fn cv_an_empty_tmpdir_is_silent_and_finds_no_marker_in_the_cwd() {
    relative_tmpdir_verdict("");
}

/// R6: `TMPDIR=.` is silent.
#[test]
fn cv_a_dot_tmpdir_is_silent_and_finds_no_marker_in_the_cwd() {
    relative_tmpdir_verdict(".");
}

/// R6: `TMPDIR=rel` is silent.
#[test]
fn cv_a_relative_tmpdir_is_silent_and_finds_no_marker_in_the_cwd() {
    relative_tmpdir_verdict("rel");
}
