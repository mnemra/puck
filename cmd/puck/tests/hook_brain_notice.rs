// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture helpers.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Acceptance tests for R-10's brain-not-set-up notice (`docs/specs/2026-11-19-puck-config.md`;
//! plan task T22, brain task #4814), written from the spec before the notice exists. The
//! notice is printed by `puck hook retired-variable-notice` (lead decision, level 5: that verb
//! is "R-10's notice verb"). Every test drives the BUILT `puck` under a fixture `HOME`;
//! nothing reads the runner's real `~/.config`.
//!
//! The central test is a property: for every R-9 reason id, on its fixture, over every
//! `source` value, the `additionalContext` (model text, R-11) is exactly one line, holds
//! R-10's fixed sentence, is identical across ids once the id is removed, holds nothing the
//! fixture wrote and matches none of R-11's seven patterns (the canned-string control first).
//!
//! Stdin and stdout go through temp files, never pipes (a pipe end can be inherited by a child
//! forked on a sibling test thread).

use std::fs;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

#[path = "support/patterns.rs"]
mod patterns;
mod support;
use patterns::assert_matches_none_of_the_seven;

/// R-10's notice verb, and R-7's, which prints beside it.
const NOTICE: &str = "retired-variable-notice";
const GUARD_NOTICE: &str = "guard-off-notice";
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
const BOUND: Duration = Duration::from_secs(10);
/// R-10's fixed sentence to the model, word for word.
const SENTENCE: &str =
    "Run no brain command until then, and do not try to set brain up yourself: tell the person.";
const RETIRED: [&str; 3] = [
    "PUCK_STASH_STOPS",
    "PUCK_STASH_DISABLE",
    "PUCK_RESUME_GUARD_DISABLE",
];

struct Run {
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
        Self { _tmp: tmp, base }
    }

    fn home(&self) -> PathBuf {
        self.base.join("home")
    }

    fn ds2(&self) -> PathBuf {
        self.home().join(".config").join("puck").join("brain.toml")
    }

    fn put_ds2(&self, bytes: &[u8]) {
        fs::create_dir_all(self.ds2().parent().unwrap()).unwrap();
        fs::write(self.ds2(), bytes).unwrap();
    }

    /// DS-2 naming an existing empty regular file: brain is set up.
    fn set_up(&self) {
        let db = self.home().join("brain.db");
        fs::write(&db, b"").unwrap();
        self.put_ds2(format!("[database]\npath = {:?}\n", db.display().to_string()).as_bytes());
    }

    fn put_ds1(&self, text: &str) {
        let path = self.home().join(".config").join(PLUGIN).join("home.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A `Command` made by the shared spawn helper (R-20 c3), with no DS-2 written (a test
    /// that wants one puts it itself) and the retired variables removed. `program`, when given,
    /// replaces the helper's binary and keeps its environment: the symlink and the copied
    /// binary tests run `puck` from a path of their own.
    fn command(&self, program: Option<&Path>, home: &Path) -> Command {
        let helper = support::puck(Some(home), false);
        let mut cmd = match program {
            None => helper,
            Some(program) => {
                let mut cmd = Command::new(program);
                for (key, value) in helper.get_envs() {
                    match value {
                        Some(value) => cmd.env(key, value),
                        None => cmd.env_remove(key),
                    };
                }
                cmd
            }
        };
        for name in RETIRED {
            cmd.env_remove(name);
        }
        cmd
    }

    fn run_with(
        &self,
        program: Option<&Path>,
        home: &Path,
        verb: &str,
        stdin: &[u8],
        env: &[(&str, &str)],
    ) -> Run {
        let stdin_path = self.base.join("stdin");
        let out_path = self.base.join("stdout");
        let err_path = self.base.join("stderr");
        fs::write(&stdin_path, stdin).unwrap();
        let mut cmd = self.command(program, home);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd
            .args(["hook", verb])
            .current_dir(&self.base)
            .stdin(Stdio::from(fs::File::open(&stdin_path).unwrap()))
            .stdout(Stdio::from(fs::File::create(&out_path).unwrap()))
            .stderr(Stdio::from(fs::File::create(&err_path).unwrap()))
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if started.elapsed() > BOUND {
                drop(child.kill());
                drop(child.wait());
                panic!("the verb did not exit within {BOUND:?}: a hang, not a verdict");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        Run {
            code: status.code(),
            out: String::from_utf8_lossy(&fs::read(&out_path).unwrap()).into_owned(),
            err: String::from_utf8_lossy(&fs::read(&err_path).unwrap()).into_owned(),
        }
    }

    fn run(&self, stdin: &[u8], env: &[(&str, &str)]) -> Run {
        self.run_with(None, &self.home(), NOTICE, stdin, env)
    }

    /// The path of the built `puck`, as the shared helper names it.
    fn built_puck(&self) -> PathBuf {
        PathBuf::from(support::puck(Some(&self.home()), false).get_program())
    }

    fn start(&self, source: Option<Value>) -> Run {
        self.run(start_payload(source).as_bytes(), &[])
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        // The mode-000 fixture must be removable by the TempDir's own cleanup.
        let locked = self.base.join("locked");
        if locked.exists() {
            drop(fs::set_permissions(
                &locked,
                fs::Permissions::from_mode(0o755),
            ));
        }
    }
}

fn start_payload(source: Option<Value>) -> String {
    let mut payload = json!({"hook_event_name": "SessionStart", "session_id": "s-1"});
    if let Some(source) = source {
        payload["source"] = source;
    }
    payload.to_string()
}

/// What one stdout holds: the object's members, checked, and its two texts.
struct Printed {
    members: Vec<String>,
    system_message: Option<String>,
    additional_context: Option<String>,
}

/// Parses a run that must have printed exactly one JSON object line, exit 0, nothing on stderr.
fn printed(run: &Run, what: &str) -> Printed {
    assert_eq!(run.code, Some(0), "{what}: exit code; stderr {:?}", run.err);
    assert_eq!(run.err, "", "{what}: stderr");
    let lines: Vec<&str> = run.out.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "{what}: exactly one stdout line: {:?}",
        run.out
    );
    let v: Value = serde_json::from_str(lines[0]).unwrap();
    let obj = v.as_object().unwrap();
    let mut members: Vec<String> = obj.keys().cloned().collect();
    members.sort();
    let hso = obj
        .get("hookSpecificOutput")
        .map(|h| h.as_object().unwrap());
    if let Some(h) = hso {
        assert_eq!(
            h.get("hookEventName").and_then(Value::as_str),
            Some("SessionStart"),
            "{what}: hookSpecificOutput names its event"
        );
    }
    Printed {
        members,
        system_message: obj
            .get("systemMessage")
            .map(|s| s.as_str().unwrap().to_owned()),
        additional_context: hso.and_then(|h| h.get("additionalContext")).map(|s| {
            s.as_str()
                .unwrap_or_else(|| panic!("{what}: additionalContext is not a string"))
                .to_owned()
        }),
    }
}

fn assert_silent(run: &Run, what: &str) {
    assert_eq!(run.code, Some(0), "{what}: exit code; stderr {:?}", run.err);
    assert_eq!(run.out, "", "{what}: stdout must be empty");
}

// ---- one fixture per R-9 reason id ----

struct Reason {
    id: &'static str,
    /// DS-2 body, or `None` for no DS-2.
    ds2: fn(&Fx) -> Option<Vec<u8>>,
    /// HOME is the empty string.
    empty_home: bool,
}

fn reasons() -> Vec<Reason> {
    vec![
        Reason {
            id: "no-usable-home",
            ds2: |_| None,
            empty_home: true,
        },
        Reason {
            id: "brain-config-absent",
            ds2: |_| None,
            empty_home: false,
        },
        Reason {
            id: "brain-config-unreadable",
            // Over R16's 64 KiB.
            ds2: |_| Some(format!("#{}\n", "a".repeat(65_540)).into_bytes()),
            empty_home: false,
        },
        Reason {
            id: "brain-config-unparseable",
            ds2: |fx| {
                Some(
                    format!(
                        "[database]\npath = \"{}\n",
                        fx.home().join("zqxj.db").display()
                    )
                    .into_bytes(),
                )
            },
            empty_home: false,
        },
        Reason {
            id: "database-path-missing",
            ds2: |_| Some(b"[file]\nroot = \"/zqxj-root\"\n".to_vec()),
            empty_home: false,
        },
        Reason {
            id: "database-path-relative",
            ds2: |_| Some(b"[database]\npath = \"a/b/c.db\"\n".to_vec()),
            empty_home: false,
        },
        Reason {
            id: "database-not-found",
            ds2: |fx| {
                Some(
                    format!(
                        "[database]\npath = \"{}\"\n",
                        fx.base.join("gone-zqxj.db").display()
                    )
                    .into_bytes(),
                )
            },
            empty_home: false,
        },
        Reason {
            id: "database-not-a-file",
            ds2: |fx| Some(format!("[database]\npath = \"{}\"\n", fx.base.display()).into_bytes()),
            empty_home: false,
        },
    ]
}

/// The ninth reason: a database under a directory at mode 000. `None` when running as root
/// (R-9 skips it there, as it prints `skipped: running as root`).
fn unreadable_fixture() -> Option<Fx> {
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        println!("skipped: running as root");
        return None;
    }
    let fx = Fx::new();
    let locked = fx.base.join("locked");
    fs::create_dir_all(&locked).unwrap();
    let db = locked.join("brain.db");
    fx.put_ds2(format!("[database]\npath = \"{}\"\n", db.display()).as_bytes());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    Some(fx)
}

/// Every (id, fixture, HOME) the property ranges over.
fn fixtures() -> Vec<(&'static str, Fx, PathBuf)> {
    let mut all = Vec::new();
    for reason in reasons() {
        let fx = Fx::new();
        if let Some(bytes) = (reason.ds2)(&fx) {
            fx.put_ds2(&bytes);
        }
        let home = if reason.empty_home {
            PathBuf::new()
        } else {
            fx.home()
        };
        all.push((reason.id, fx, home));
    }
    if let Some(fx) = unreadable_fixture() {
        let home = fx.home();
        all.push(("database-path-unreadable", fx, home));
    }
    all
}

/// The text of one shell word, as `sh` reads it: the setup command's path must survive being
/// pasted into a shell, so the test has the shell read it rather than parse the quoting itself.
/// `sh` also proves nothing in the word is evaluated: a substitution in it would run.
fn shell_word(word: &str, cwd: &Path) -> String {
    let out = Command::new("sh")
        .args(["-c", &format!("printf %s {word}")])
        .current_dir(cwd)
        .output()
        .unwrap();
    assert!(out.status.success(), "sh refused {word:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// The setup command's path, as a shell reads it, from the person's message: the word between
/// "run in a terminal: " and " config setup".
fn setup_path(message: &str, cwd: &Path) -> String {
    let (_, tail) = message
        .split_once("run in a terminal: ")
        .unwrap_or_else(|| panic!("no setup command: {message}"));
    let (word, _) = tail
        .rsplit_once(" config setup")
        .unwrap_or_else(|| panic!("no setup command: {message}"));
    shell_word(word, cwd)
}

/// The notice's own wording of R-19's exempt list (the spec states the list, not this
/// sentence), pinned whole so a deleted or reworded member fails.
const EXEMPT_CLAUSE: &str = "puck config show, hook-state and setup; resume-guard, guard-off-notice and review-model-guard; puck status; puck home; puck hook reclaim-agent-target; puck floor check; this notice (puck hook retired-variable-notice); stash-trigger's SessionEnd cleanup; and --help and --version";

/// Every `source` value R-10's criteria list; `compact` is the one that prints no
/// `systemMessage`.
fn sources() -> Vec<(Option<Value>, bool)> {
    vec![
        (Some(json!("startup")), false),
        (Some(json!("resume")), false),
        (Some(json!("clear")), false),
        (Some(json!("fork")), false),
        (Some(json!("teleport")), false),
        (Some(json!("Compact")), false),
        (Some(json!(5)), false),
        (Some(Value::Null), false),
        (None, false),
        (Some(json!("compact")), true),
    ]
}

/// R-10 + R-11 c5, the property. For every reason id on its fixture and every source: the
/// `additionalContext` is one line holding `brain-not-set-up`, the id and R-10's sentence
/// exactly; with the id removed it is the same string for every id and source; it holds no
/// string the fixture wrote and no OS error text; it matches none of the seven patterns.
#[test]
fn r10_the_model_line_over_every_reason_id_fixture_and_source() {
    // Given each R-9 reason id on its fixture, with all three retired variables exported
    let env: Vec<(&str, &str)> = RETIRED.iter().map(|v| (*v, "1")).collect();
    let mut shapes: Vec<(String, String)> = Vec::new();
    let all = fixtures();
    // Nine ids; the mode-000 one is skipped as root, as R-9's is.
    // SAFETY: geteuid has no preconditions and cannot fail.
    let is_root = unsafe { libc::geteuid() } == 0;
    assert_eq!(all.len(), if is_root { 8 } else { 9 }, "the fixtures");
    for (id, fx, home) in &all {
        fx.put_ds1("resume_guard_disable = true\n");
        for (source, is_compact) in sources() {
            let what = format!("{id} / {source:?}");
            // When a session starts
            let run = fx.run_with(None, home, NOTICE, start_payload(source).as_bytes(), &env);
            let out = printed(&run, &what);
            // Then the line is the model's one text
            let line = out
                .additional_context
                .unwrap_or_else(|| panic!("{what}: no additionalContext: {:?}", run.out));
            assert!(
                line.starts_with(&format!("brain-not-set-up: {id}. ")),
                "{what}: opens with the closed id: {line:?}"
            );
            assert!(!line.contains('\n'), "{what}: one line: {line:?}");
            assert!(line.contains("brain-not-set-up"), "{what}: {line:?}");
            assert!(line.contains(id), "{what}: names the id: {line:?}");
            assert!(
                line.contains(SENTENCE),
                "{what}: the fixed sentence: {line:?}"
            );
            for word in ["refuse", "commands", "hooks"] {
                assert!(line.contains(word), "{what}: says {word}: {line:?}");
            }
            // And it holds nothing the fixture wrote, no cause, no variable, no path
            for forbidden in [
                fx.base.to_str().unwrap(),
                "zqxj",
                "a/b/c.db",
                "Permission denied",
                "No such file",
                "os error",
                "resume_guard_disable",
                "PUCK_",
            ] {
                assert!(
                    !line.contains(forbidden),
                    "{what}: holds {forbidden:?}: {line:?}"
                );
            }
            assert_matches_none_of_the_seven(&line);
            shapes.push((what.clone(), line.replace(id, "")));
            // And the members are the channel's: compact prints the context alone
            let want: &[&str] = if is_compact {
                &["hookSpecificOutput"]
            } else {
                &["hookSpecificOutput", "systemMessage"]
            };
            assert_eq!(out.members, want, "{what}: members");
            assert_eq!(out.system_message.is_some(), !is_compact, "{what}");
        }
    }
    let first = &shapes[0].1;
    for (what, shape) in &shapes {
        assert_eq!(
            shape, first,
            "{what}: not identical across ids once the id is removed"
        );
    }
}

/// R-10 c1: no DS-2, `startup`: one `systemMessage` whose setup command is an absolute path
/// that `stat`s as the `puck` under test. The message also names the reason id, that puck
/// refuses until brain is set up, and R-19's exempt list.
#[test]
fn r10_c1_the_setup_command_is_the_absolute_path_of_the_puck_under_test() {
    let fx = Fx::new();
    let out = printed(&fx.start(Some(json!("startup"))), "startup");
    let text = out.system_message.unwrap();
    let path = setup_path(&text, &fx.base);
    assert!(Path::new(&path).is_absolute(), "{path:?}");
    let found = fs::metadata(&path).unwrap();
    let built = fs::metadata(fx.built_puck()).unwrap();
    assert_eq!(
        (found.dev(), found.ino()),
        (built.dev(), built.ino()),
        "{path}"
    );
    // The command says what to do next; it cannot yet set brain up (R-12).
    assert!(
        text.contains("To see what to do next, run in a terminal: "),
        "{text}"
    );
    // The reason id and its detail, as the person reads them: `(<id>: <detail>)`.
    assert!(text.contains("(brain-config-absent: "), "{text}");
    // It says puck refuses, and names R-19's whole exempt list: the clause is pinned byte for
    // byte, so deleting any member (or `setup`, which the command also spells) fails here.
    assert!(
        text.contains(&format!(
            "Every puck command and hook refuses until brain is set up, except {EXEMPT_CLAUSE}."
        )),
        "{text}"
    );
}

/// R-10 c1 and R-15: the setup command is safe to paste. A `puck` at a path holding a space,
/// a quote, `;` and a command substitution: the shell reads the command's path back as that
/// exact path, and the substitution does not run.
#[test]
fn r10_the_setup_command_survives_a_shell_for_a_hostile_path() {
    let fx = Fx::new();
    let dir = fx.base.join("sp ace's;$(touch pwned)");
    fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("puck");
    fs::copy(fx.built_puck(), &copy).unwrap();
    let run = fx.run_with(
        Some(&copy),
        &fx.home(),
        NOTICE,
        start_payload(Some(json!("startup"))).as_bytes(),
        &[],
    );
    let message = printed(&run, "hostile path").system_message.unwrap();
    assert_eq!(
        setup_path(&message, &fx.base),
        copy.canonicalize().unwrap().display().to_string(),
        "{message}"
    );
    assert!(
        !fx.base.join("pwned").exists() && !dir.join("pwned").exists(),
        "a substitution in the path ran"
    );
}

/// R-10 c2: no DS-2, a session id, each `source` listed: `systemMessage` plus
/// `additionalContext` holding `brain-not-set-up`; `compact` prints the context alone. Set up,
/// `startup`: stdout empty.
#[test]
fn r10_c2_every_listed_source_prints_both_and_compact_only_the_context() {
    let fx = Fx::new();
    for (source, is_compact) in sources() {
        let what = format!("{source:?}");
        let out = printed(&fx.start(source), &what);
        assert!(
            out.additional_context.unwrap().contains("brain-not-set-up"),
            "{what}"
        );
        assert_eq!(out.system_message.is_some(), !is_compact, "{what}");
    }
    let up = Fx::new();
    up.set_up();
    assert_silent(&up.start(Some(json!("startup"))), "set up");
    assert_silent(&up.start(Some(json!("compact"))), "set up, compact");
}

/// R-10 c3 (this verb's half): with all three retired variables exported and DS-1
/// `resume_guard_disable = true`, a payload that is not a JSON object holding a non-empty
/// string `session_id` prints no R-10 text with no DS-2 and no R-8 text with DS-2 naming a
/// database; the valid control prints it in each state.
#[test]
fn r10_c3_malformed_payloads_print_nothing_and_the_control_prints() {
    let env: Vec<(&str, &str)> = RETIRED.iter().map(|v| (*v, "1")).collect();
    let bad: [&[u8]; 8] = [
        b"not json at all",
        b"{}",
        b"null",
        b"[]",
        br#"{"source":"startup"}"#,
        br#"{"session_id":5,"source":"startup"}"#,
        br#"{"session_id":"","source":"startup"}"#,
        br#"{"session_id":null,"source":"startup"}"#,
    ];
    let control: &[u8] = br#"{"session_id":"s","source":"startup"}"#;
    for set_up in [false, true] {
        let fx = Fx::new();
        if set_up {
            fx.set_up();
        }
        fx.put_ds1("resume_guard_disable = true\n");
        for stdin in bad {
            let what = format!("set_up={set_up} {:?}", String::from_utf8_lossy(stdin));
            assert_silent(&fx.run(stdin, &env), &what);
            // R-7's notice prints beside it, on the same input (it is no part of R-10's rule).
            let guard = fx.run_with(None, &fx.home(), GUARD_NOTICE, stdin, &env);
            let guard = printed(&guard, &format!("guard-off-notice, {what}"));
            let said = guard.system_message.unwrap_or_default();
            assert!(
                said.starts_with("puck resume-guard is OFF for this session"),
                "{what}: {said}"
            );
        }
        let text = fx.run(control, &env);
        let out = printed(&text, &format!("control set_up={set_up}"));
        let message = out.system_message.unwrap();
        // The control names the brain notice when not set up and the retired variables when set up.
        let want = if set_up {
            "PUCK_STASH_STOPS"
        } else {
            "brain-config-absent"
        };
        assert!(message.contains(want), "set_up={set_up}: {message}");
        assert_eq!(out.additional_context.is_some(), !set_up);
    }
}

/// R-8 and R-19: while brain is not set up the retired-variable text is not printed, so
/// neither channel names a retired variable or its setting.
#[test]
fn r10_the_notice_names_no_retired_variable_while_brain_is_not_set_up() {
    let fx = Fx::new();
    let env: Vec<(&str, &str)> = RETIRED.iter().map(|v| (*v, "1")).collect();
    let run = fx.run(start_payload(Some(json!("startup"))).as_bytes(), &env);
    printed(&run, "not set up");
    for name in RETIRED.iter().chain(&["stash_stops", "stash_disable"]) {
        assert!(!run.out.contains(name), "{name} named: {}", run.out);
    }
}

/// R-9 c6, its `SessionStart` half: DS-2 with 1000 comment lines then an unterminated string
/// on line 1001: the `systemMessage` holds `1001` and not `zqxj-line-token`; the model line
/// holds neither.
#[test]
fn r9_c6_the_system_message_holds_the_line_number_and_not_the_token() {
    let fx = Fx::new();
    let mut body = "# comment\n".repeat(1000);
    body.push_str("path = \"zqxj-line-token\n");
    fx.put_ds2(body.as_bytes());
    let out = printed(&fx.start(Some(json!("startup"))), "line 1001");
    let message = out.system_message.unwrap();
    assert!(message.contains("(brain-config-unparseable: "), "{message}");
    assert!(message.contains("1001"), "{message}");
    assert!(!message.contains("zqxj-line-token"), "{message}");
    let line = out.additional_context.unwrap();
    assert!(
        !line.contains("1001") && !line.contains("zqxj-line-token"),
        "{line}"
    );
}

/// R-15 c1, its R-10 half: `puck` run through a symlink in another directory; the setup
/// command names the target's path, not the link's.
#[test]
fn r15_c1_through_a_symlink_the_setup_command_names_the_targets_path() {
    let fx = Fx::new();
    let linkdir = fx.base.join("elsewhere");
    fs::create_dir_all(&linkdir).unwrap();
    let link = linkdir.join("puck");
    let built = fx.built_puck();
    std::os::unix::fs::symlink(&built, &link).unwrap();
    let run = fx.run_with(
        Some(&link),
        &fx.home(),
        NOTICE,
        start_payload(Some(json!("startup"))).as_bytes(),
        &[],
    );
    let message = printed(&run, "symlink").system_message.unwrap();
    let target = fs::canonicalize(&built).unwrap();
    assert_eq!(
        setup_path(&message, &fx.base),
        target.display().to_string(),
        "{message}"
    );
    assert_ne!(
        setup_path(&message, &fx.base),
        link.display().to_string(),
        "names the link"
    );
}

/// Every entry under `root` with its length and mtime, to compare before and after.
fn tree(root: &Path) -> Vec<(PathBuf, u64, i64)> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                stack.push(path.clone());
            }
            found.push((
                path,
                meta.len(),
                meta.mtime_nsec() + meta.mtime() * 1_000_000_000,
            ));
        }
    }
    found.sort();
    found
}

/// R-10 c4: after the run, no DS-2 and no file at any database path exist that did not
/// exist before: the fixture tree (HOME and the cwd) is unchanged, with no DS-2 and with
/// DS-2 naming a missing database.
#[test]
fn r10_c4_the_notice_writes_nothing() {
    for ds2 in [None, Some("database-not-found")] {
        let fx = Fx::new();
        let db = fx.base.join("never-made.db");
        if ds2.is_some() {
            fx.put_ds2(format!("[database]\npath = \"{}\"\n", db.display()).as_bytes());
        }
        let before = tree(&fx.base);
        let run = fx.start(Some(json!("startup")));
        printed(&run, "no writes");
        let after = tree(&fx.base.clone())
            .into_iter()
            .filter(|(p, ..)| !["stdin", "stdout", "stderr"].iter().any(|n| p.ends_with(n)))
            .collect::<Vec<_>>();
        assert_eq!(after, before, "{ds2:?}: the tree changed");
        assert_eq!(fx.ds2().exists(), ds2.is_some(), "{ds2:?}: DS-2");
        assert!(!db.exists(), "a database was created");
    }
}
