// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture helpers.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Acceptance tests for `puck hook retired-variable-notice` (R-8,
//! `docs/specs/2026-11-19-puck-config.md`; plan task T20, brain task #4814), written from
//! the spec's R-8 criteria 1 to 4 before the notice exists. Every test drives the BUILT
//! `puck` with a fixture `HOME` and a fixture payload; nothing reads the runner's real
//! `~/.config`.
//!
//! The three retired variables are removed from every child's environment before the
//! test's own exports apply, so the ambient `PUCK_STASH_DISABLE=1` of a maintainer's shell
//! cannot decide any result.
//!
//! Stdin and stdout go through temp files, never pipes, so a pipe end cannot be inherited
//! by a child forked on a sibling test thread (a known flake of this suite's spawn idiom).

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

const STOPS: &str = "PUCK_STASH_STOPS";
const DISABLE: &str = "PUCK_STASH_DISABLE";
const GUARD: &str = "PUCK_RESUME_GUARD_DISABLE";
/// R-8's closed list, as the criterion states it: variable, replacing setting.
const LIST: [(&str, &str); 3] = [
    (STOPS, "stash_stops"),
    (DISABLE, "stash_disable"),
    (GUARD, "resume_guard_disable"),
];
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
const BOUND: Duration = Duration::from_secs(10);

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

    fn ds1(&self) -> PathBuf {
        self.home().join(".config").join(PLUGIN).join("home.toml")
    }

    fn put_ds1(&self, text: &str) {
        fs::create_dir_all(self.ds1().parent().unwrap()).unwrap();
        fs::write(self.ds1(), text).unwrap();
    }

    /// Runs the verb. `write_ds2` is whether brain is set up under the fixture HOME.
    fn run(&self, stdin: &[u8], env: &[(&str, &str)], write_ds2: bool) -> Run {
        let env: Vec<(&str, &std::ffi::OsStr)> = env
            .iter()
            .map(|(k, v)| (*k, std::ffi::OsStr::new(*v)))
            .collect();
        self.run_os(stdin, &env, write_ds2)
    }

    /// `run` with values that need not be UTF-8.
    fn run_os(&self, stdin: &[u8], env: &[(&str, &std::ffi::OsStr)], write_ds2: bool) -> Run {
        let stdin_path = self.base.join("stdin");
        let out_path = self.base.join("stdout");
        let err_path = self.base.join("stderr");
        fs::write(&stdin_path, stdin).unwrap();
        let mut cmd = support::puck(Some(&self.home()), write_ds2);
        for (name, _) in LIST {
            cmd.env_remove(name);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd
            .args(["hook", "retired-variable-notice"])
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

    /// A well-formed `SessionStart` payload with this `source` (`None`: no `source` key).
    fn start(&self, source: Option<Value>, env: &[(&str, &str)]) -> Run {
        let mut payload = json!({"hook_event_name": "SessionStart", "session_id": "s-1"});
        if let Some(source) = source {
            payload["source"] = source;
        }
        self.run(payload.to_string().as_bytes(), env, true)
    }
}

/// The one `systemMessage` text of a run that must have printed exactly one, with the
/// object's members checked: it is `{"systemMessage": <string>}` and nothing else.
fn message(run: &Run, what: &str) -> String {
    assert_eq!(run.code, Some(0), "{what}: exit code; stderr {:?}", run.err);
    let lines: Vec<&str> = run.out.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "{what}: exactly one stdout line: {:?}",
        run.out
    );
    let v: Value = serde_json::from_str(lines[0]).unwrap();
    let obj = v.as_object().unwrap();
    assert_eq!(
        obj.keys().collect::<Vec<_>>(),
        ["systemMessage"],
        "{what}: only a systemMessage"
    );
    obj["systemMessage"].as_str().unwrap().to_owned()
}

fn assert_silent(run: &Run, what: &str) {
    assert_eq!(run.code, Some(0), "{what}: exit code; stderr {:?}", run.err);
    assert_eq!(run.out, "", "{what}: stdout must be empty");
}

/// A per-run token for a variable's value, never a constant a scanner could flag.
fn token(tag: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{tag}-{}-{nanos}", std::process::id())
}

/// R-8 c1: all three exported with one value naming none of them: one message naming all
/// three variables and all three settings, and not the value.
#[test]
fn r8_c1_all_three_named_and_the_value_never_printed() {
    // Given all three retired variables exported with a value no field of the message may hold
    let fx = Fx::new();
    let secret = token("secretvalue");
    let env: Vec<(&str, &str)> = LIST.iter().map(|(v, _)| (*v, secret.as_str())).collect();
    // When a session starts
    let run = fx.start(Some(json!("startup")), &env);
    // Then one systemMessage names each variable and each setting and not the value
    let text = message(&run, "all three");
    for (variable, setting) in LIST {
        assert!(text.contains(variable), "{variable} missing: {text}");
        assert!(text.contains(setting), "{setting} missing: {text}");
    }
    // The criterion's literal, not only the whole per-run token: a truncated value leaks too.
    for (what, seen) in [
        ("message", &text),
        ("stdout", &run.out),
        ("stderr", &run.err),
    ] {
        assert!(!seen.contains("secretvalue"), "the value leaked on {what}");
        assert!(!seen.contains(&secret), "the whole value leaked on {what}");
    }
}

/// R-8 c1 as a property: for every non-empty subset of the list and several values, the
/// message names exactly the variables present (and their settings), and holds no value.
#[test]
fn r8_c1_the_message_names_exactly_the_present_variables_for_every_subset() {
    let fx = Fx::new();
    let values = [
        "1".to_owned(),
        "0".to_owned(),
        String::new(),
        token("leakprobe"),
        "has space".to_owned(),
        "true".to_owned(),
    ];
    for mask in 1_u8..8 {
        for value in &values {
            let present: Vec<(&str, &str)> = LIST
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, p)| *p)
                .collect();
            let env: Vec<(&str, &str)> =
                present.iter().map(|(v, _)| (*v, value.as_str())).collect();
            let run = fx.start(Some(json!("startup")), &env);
            let text = message(&run, "subset");
            for (variable, setting) in LIST {
                let named = text.contains(variable);
                assert_eq!(
                    named,
                    present.iter().any(|(v, _)| *v == variable),
                    "{variable} named={named} for mask {mask}: {text}"
                );
                if present.iter().any(|(v, _)| *v == variable) {
                    assert!(
                        text.contains(setting),
                        "{setting} missing for mask {mask}: {text}"
                    );
                    assert!(text.contains("no effect"), "no-effect statement: {text}");
                } else {
                    // An absent variable's setting is not named: the mapping pairs each
                    // variable with its own setting, not another's.
                    assert!(
                        !text.contains(setting),
                        "{setting} named for mask {mask}: {text}"
                    );
                }
            }
            // The distinctive tag, so a truncated value leaks it too; the other values are
            // too short to be told apart from the message's own words.
            if value.starts_with("leakprobe") {
                assert!(!text.contains("leakprobe"), "value leaked: {text}");
                assert!(!run.err.contains("leakprobe"), "value leaked on stderr");
            }
        }
    }
}

/// R-8 c2: no DS-1, `PUCK_STASH_DISABLE=1`: the message holds the variable, the setting,
/// `false` and `built-in default`.
#[test]
fn r8_c2_no_ds1_the_setting_is_false_from_the_built_in_default() {
    let fx = Fx::new();
    let text = message(
        &fx.start(Some(json!("startup")), &[(DISABLE, "1")]),
        "no DS-1",
    );
    for want in [DISABLE, "stash_disable", "false", "built-in default"] {
        assert!(text.contains(want), "{want} missing: {text}");
    }
}

/// R-8 c2: with DS-1 `stash_disable = true` the message holds `true` and DS-1's path, and
/// not the default's source.
#[test]
fn r8_c2_ds1_true_shows_true_and_ds1s_path() {
    let fx = Fx::new();
    fx.put_ds1("stash_disable = true\n");
    let text = message(
        &fx.start(Some(json!("startup")), &[(DISABLE, "1")]),
        "DS-1 true",
    );
    assert!(text.contains("true"), "{text}");
    assert!(
        text.contains(&fx.ds1().display().to_string()),
        "DS-1's path: {text}"
    );
    assert!(!text.contains("built-in default"), "{text}");
}

/// R-8: each setting's own effective value is the one reported, an integer included, and
/// the retired variable's value (here 0, which would have switched the stash off) is not
/// what is reported.
#[test]
fn r8_the_reported_value_is_the_settings_not_the_variables() {
    let fx = Fx::new();
    fx.put_ds1("stash_stops = 40\n");
    let text = message(
        &fx.start(Some(json!("startup")), &[(STOPS, "0")]),
        "stash_stops",
    );
    assert!(text.contains("stash_stops"), "{text}");
    assert!(text.contains("is 40 ("), "{text}");
    assert!(text.contains(&fx.ds1().display().to_string()), "{text}");
}

/// R-8: the setting could not be read: the message says so, still names the variable and
/// setting, and the verb exits 0.
#[test]
fn r8_an_unreadable_setting_is_said_so_and_the_variable_still_named() {
    let fx = Fx::new();
    fx.put_ds1("stash_disable = \"not a boolean\"\n");
    let run = fx.start(Some(json!("startup")), &[(DISABLE, "1")]);
    let text = message(&run, "bad DS-1");
    assert!(
        text.contains(DISABLE) && text.contains("stash_disable"),
        "{text}"
    );
    assert!(text.contains("could not be read"), "{text}");
    // R-2's cause is appended: it names DS-1's file and the line of the bad value.
    assert!(
        text.contains(&format!("{}:1", fx.ds1().display())),
        "R-2's cause missing: {text}"
    );
}

/// R-8 c4: `PUCK_STASH_STOPS=` (empty) alone: the message names it.
#[test]
fn r8_c4_an_empty_value_is_named() {
    let fx = Fx::new();
    let text = message(
        &fx.start(Some(json!("startup")), &[(STOPS, "")]),
        "empty value",
    );
    assert!(
        text.contains(STOPS) && text.contains("stash_stops"),
        "{text}"
    );
    assert!(!text.contains(DISABLE) && !text.contains(GUARD), "{text}");
}

/// R-8 c4: none exported, DS-2 naming an existing database: stdout is empty.
#[test]
fn r8_c4_none_present_is_silent() {
    let fx = Fx::new();
    assert_silent(&fx.start(Some(json!("startup")), &[]), "none exported");
}

/// R-8 c4: all three exported, no DS-2: no R-8 text. The verb is also R-10's notice verb, so
/// with no DS-2 it prints R-10's text (T22); R-8's absence is that neither channel names a
/// retired variable or the setting that replaced it.
#[test]
fn r8_c4_no_ds2_prints_no_r8_text() {
    let fx = Fx::new();
    let payload = json!({"session_id": "s-1", "source": "startup"}).to_string();
    let env = [(STOPS, "1"), (DISABLE, "1"), (GUARD, "1")];
    let run = fx.run(payload.as_bytes(), &env, false);
    assert_eq!(run.code, Some(0), "stderr {:?}", run.err);
    for (variable, setting) in LIST {
        assert!(!run.out.contains(variable), "{variable} named: {}", run.out);
        assert!(!run.out.contains(setting), "{setting} named: {}", run.out);
    }
}

/// R-8 c4, the source rule: `source` exactly the string `compact` is silent; every other
/// source prints the message. Listed values, then a generated family around `compact`.
#[test]
fn r8_c4_the_source_rule_over_every_listed_source_value() {
    let fx = Fx::new();
    let all: Vec<(&str, &str)> = LIST.iter().map(|(v, _)| (*v, "1")).collect();
    // Given all three exported and each source value the criterion lists
    let prints = [
        Some(json!("resume")),
        Some(json!("clear")),
        Some(json!("fork")),
        Some(json!("teleport")),
        Some(json!("Compact")),
        Some(json!(5)),
        Some(json!(null)),
        None,
    ];
    for source in prints {
        // When the session starts / Then the message prints
        let text = message(
            &fx.start(source.clone(), &all),
            &format!("source {source:?}"),
        );
        for (variable, _) in LIST {
            assert!(text.contains(variable), "{source:?}: {variable} missing");
        }
    }
    // `startup` is the control and `compact` the one silent value
    message(&fx.start(Some(json!("startup")), &all), "source startup");
    assert_silent(&fx.start(Some(json!("compact")), &all), "source compact");
}

/// R-8 c4, the source rule as a property: only the exact string `compact` is silent.
/// Near misses (case, padding, NUL, a prefix or suffix), the other JSON types and a
/// container holding `compact` all print.
#[test]
fn r8_c4_only_the_exact_string_compact_is_silent() {
    let fx = Fx::new();
    let all: Vec<(&str, &str)> = LIST.iter().map(|(v, _)| (*v, "1")).collect();
    let near = [
        json!("COMPACT"),
        json!("Compact"),
        json!(" compact"),
        json!("compact "),
        json!("compact\n"),
        json!("compact\u{0}"),
        json!("compac"),
        json!("compactx"),
        json!("xcompact"),
        json!("com\u{2060}pact"),
        json!(""),
        json!(true),
        json!(false),
        json!(0),
        json!(1.5),
        json!([]),
        json!({}),
        json!(["compact"]),
        json!({"source": "compact"}),
    ];
    for source in near {
        message(
            &fx.start(Some(source.clone()), &all),
            &format!("source {source}"),
        );
    }
    assert_silent(&fx.start(Some(json!("compact")), &all), "exact compact");
}

/// R-8 (with R-10's payload rule): a payload that is not a JSON object holding a non-empty
/// string `session_id` prints no R-8 text, and the same env with a valid payload does.
#[test]
fn r8_malformed_payloads_print_no_text_and_the_control_prints() {
    let fx = Fx::new();
    let all: Vec<(&str, &str)> = LIST.iter().map(|(v, _)| (*v, "1")).collect();
    let bad: [&[u8]; 9] = [
        b"not json at all",
        b"",
        b"{}",
        b"null",
        b"[]",
        br#"{"source":"startup"}"#,
        br#"{"session_id":5,"source":"startup"}"#,
        br#"{"session_id":"","source":"startup"}"#,
        br#"{"session_id":null,"source":"startup"}"#,
    ];
    for stdin in bad {
        let run = fx.run(stdin, &all, true);
        assert_silent(&run, &format!("{:?}", String::from_utf8_lossy(stdin)));
    }
    let control = fx.run(br#"{"session_id":"s","source":"startup"}"#, &all, true);
    message(&control, "control");
}

/// A non-UTF-8 variable value is still a present variable, named and not printed.
#[test]
fn r8_a_non_utf8_value_still_counts_as_present() {
    use std::os::unix::ffi::OsStrExt as _;
    let fx = Fx::new();
    let value = std::ffi::OsStr::from_bytes(b"\xff\xfe-binary");
    let run = fx.run_os(
        br#"{"session_id":"s","source":"startup"}"#,
        &[(GUARD, value)],
        true,
    );
    let text = message(&run, "non-UTF-8 value");
    assert!(
        text.contains(GUARD) && text.contains("resume_guard_disable"),
        "{text}"
    );
    assert!(!text.contains("binary"), "{text}");
}

/// Every file the criterion's pathspec covers, as `git grep` would see it plus untracked
/// files that are not ignored: `git ls-files --cached --others --exclude-standard`, so a
/// build-output or ignored file is not read and a new uncommitted file is.
fn candidate_files(root: &Path) -> Vec<PathBuf> {
    let out = std::process::Command::new("git")
        .current_dir(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "cmd",
            "plugin-public",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "git ls-files failed: {out:?}");
    out.stdout
        .split(|b| *b == 0)
        .filter(|rel| !rel.is_empty())
        .map(|rel| root.join(String::from_utf8(rel.to_vec()).unwrap()))
        // The criterion's `:!cmd/puck/tests`.
        .filter(|path| !path.starts_with(root.join("cmd/puck/tests")))
        .collect()
}

/// R-8 c3: the retired variables' names appear, under `cmd` and `plugin-public` (not
/// `cmd/puck/tests`), only on the closed list's definition lines and all in one file: the
/// grep `git grep -nE 'PUCK_(STASH_STOPS|STASH_DISABLE|RESUME_GUARD_DISABLE)' -- cmd
/// plugin-public ':!cmd/puck/tests'`, over the working tree. Searches bytes, so a file that
/// is not UTF-8 is searched too; a file that cannot be read fails the test.
#[test]
fn r8_c3_the_names_appear_only_in_the_closed_lists_definition_in_one_file() {
    let root = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let mut hits: Vec<(PathBuf, usize, String)> = Vec::new();
    for file in candidate_files(&root) {
        // A symlink is not a file of the tree's own text (git grep does not follow it).
        if fs::symlink_metadata(&file)
            .unwrap()
            .file_type()
            .is_symlink()
        {
            continue;
        }
        let bytes = fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        for (i, line) in bytes.split(|b| *b == b'\n').enumerate() {
            let line = String::from_utf8_lossy(line);
            if LIST.iter().any(|(v, _)| line.contains(v)) {
                hits.push((file.clone(), i + 1, line.into_owned()));
            }
        }
    }
    // The control: the instrument sees the definition, one line per variable.
    assert_eq!(
        hits.len(),
        3,
        "the closed list's definition is three lines: {hits:#?}"
    );
    let one_file: std::collections::BTreeSet<_> = hits.iter().map(|(p, _, _)| p).collect();
    assert_eq!(one_file.len(), 1, "all in one file: {hits:#?}");
    assert_eq!(
        hits[0].0,
        root.join("cmd/puck/hook_retired.rs"),
        "the one file is the verb's own"
    );
    for (variable, _) in LIST {
        assert_eq!(
            hits.iter().filter(|(_, _, l)| l.contains(variable)).count(),
            1,
            "{variable}: one definition line: {hits:#?}"
        );
    }
}
