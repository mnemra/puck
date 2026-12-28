// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture
// helpers (a separate integration-test crate root is not `#[cfg(test)]`-gated).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "this file is test code; a broken fixture or a failed parse should panic, not propagate"
)]

//! Black-box tests for `puck config show` (#4814, T2), written from
//! `docs/specs/2026-11-19-puck-config.md` R-1 to R-4. The built `puck` runs with
//! a cleared environment, a throwaway `HOME` and a tempdir cwd. Output goes to
//! files, not pipes, so no pipe end is inherited by a child forked on a sibling
//! test thread and a hung child can be killed on a deadline.

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tempfile::TempDir;

const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
const KEYS: [&str; 4] = [
    "maintain_project_working_dir",
    "stash_stops",
    "stash_disable",
    "resume_guard_disable",
];

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Ran {
    fn first_stderr_line(&self) -> &str {
        self.stderr.lines().next().unwrap_or_default()
    }

    /// Stdout split into lines, each split on tabs.
    fn rows(&self) -> Vec<Vec<String>> {
        self.stdout
            .lines()
            .map(|l| l.split('\t').map(str::to_string).collect())
            .collect()
    }
}

/// `puck config show` with a cleared environment plus `env`, in `cwd`.
fn show(cwd: &Path, env: &[(&str, &Path)]) -> Ran {
    run(&["config", "show"], cwd, env)
}

/// `puck <args>` with a cleared environment plus `env`, in `cwd`, killed after
/// 10 s (a hang is a failure, not a stall).
fn run(args: &[&str], cwd: &Path, env: &[(&str, &Path)]) -> Ran {
    let out = cwd.join(".out");
    let err = cwd.join(".err");
    // These tests set `HOME` themselves after the clear (some to an empty or relative value, or
    // to none), and write any DS-2 themselves (what `hook-state` reports is the state they
    // build). The helper writes no DS-2 and is given the `HOME` the spawn runs under when that
    // is an absolute path, so its guard sees it; for an empty, relative or absent `HOME` it is
    // given `cwd`, a directory the test made. The `HOME` it sets is cleared below.
    let home = env
        .iter()
        .find(|(k, v)| *k == "HOME" && v.is_absolute())
        .map_or(cwd, |(_, v)| *v);
    let mut cmd = support::puck(Some(home), false);
    cmd.args(args)
        .env_clear()
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(fs::File::create(&out).unwrap())
        .stderr(fs::File::create(&err).unwrap());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("puck {args:?} hung past 10 s");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ran {
        code: status.code().unwrap(),
        stdout: fs::read_to_string(out).unwrap(),
        stderr: fs::read_to_string(err).unwrap(),
    }
}

/// A fixture: a tempdir holding `home/` and `cwd/`.
struct Fx {
    dir: TempDir,
}

impl Fx {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("home")).unwrap();
        fs::create_dir(dir.path().join("cwd")).unwrap();
        Self { dir }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn cwd(&self) -> PathBuf {
        self.dir.path().join("cwd")
    }

    fn ds1(&self) -> PathBuf {
        self.home().join(".config").join(PLUGIN).join("home.toml")
    }

    fn write_ds1(&self, bytes: &[u8]) {
        let path = self.ds1();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn show(&self) -> Ran {
        show(&self.cwd(), &[("HOME", &self.home())])
    }

    fn hook_state(&self) -> Ran {
        self.hook_state_with(&[])
    }

    fn hook_state_with(&self, extra: &[(&str, &Path)]) -> Ran {
        let home = self.home();
        let mut env = vec![("HOME", home.as_path())];
        env.extend_from_slice(extra);
        run(&["config", "hook-state"], &self.cwd(), &env)
    }

    fn ds2(&self) -> PathBuf {
        self.home().join(".config").join("puck").join("brain.toml")
    }

    fn write_ds2(&self, bytes: &[u8]) {
        let path = self.ds2();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// An existing regular file to serve as the database, named by a DS-2.
    fn set_up_brain(&self) -> PathBuf {
        let db = self.dir.path().join("brain.db");
        fs::write(&db, b"").unwrap();
        self.write_ds2(format!("[database]\npath = {:?}\n", db.display().to_string()).as_bytes());
        db
    }
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// The four rows, as (key, value, source) triples sorted by key. R-4 pins the
/// fields and their separator, not the order of the lines.
fn sorted(rows: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut rows = rows.to_vec();
    rows.sort();
    rows
}

fn row(key: &str, value: &str, source: &str) -> Vec<String> {
    vec![key.into(), value.into(), source.into()]
}

fn defaults() -> Vec<Vec<String>> {
    sorted(&[
        row("maintain_project_working_dir", "not set", "not set"),
        row("stash_stops", "12", "built-in default"),
        row("stash_disable", "false", "built-in default"),
        row("resume_guard_disable", "false", "built-in default"),
    ])
}

/// R-1 criterion 1, R-4 criterion 1: with no DS-1, exactly four rows, one per
/// key, three tab-separated fields each, at their defaults.
#[test]
fn r4_no_ds1_prints_the_four_default_rows_and_no_other() {
    let fx = Fx::new();
    let ran = fx.show();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(ran.stderr, "");
    assert_eq!(ran.stdout.lines().count(), 4, "{}", ran.stdout);
    assert!(ran.stdout.ends_with('\n'));
    assert_eq!(sorted(&ran.rows()), defaults());
}

/// R-4 criterion 2: a key DS-1 sets shows its value and DS-1's path.
#[test]
fn r4_a_set_key_names_ds1s_path_as_its_source() {
    let fx = Fx::new();
    fx.write_ds1(b"maintain_project_working_dir = true\n");
    let ran = fx.show();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let path = fx.ds1().display().to_string();
    let mut want = defaults();
    want.retain(|r| r[0] != "maintain_project_working_dir");
    want.push(row("maintain_project_working_dir", "true", &path));
    assert_eq!(sorted(&ran.rows()), sorted(&want));
}

/// R-4 / R-1: each registry value type prints as its TOML value: an integer
/// in decimal, a boolean as `true` or `false`, with the file as source.
#[test]
fn r4_every_key_set_shows_each_value_with_ds1_as_source() {
    let fx = Fx::new();
    fx.write_ds1(
        b"maintain_project_working_dir = false\nstash_stops = 40\nstash_disable = true\nresume_guard_disable = true\n",
    );
    let ran = fx.show();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let p = fx.ds1().display().to_string();
    let want = sorted(&[
        row("maintain_project_working_dir", "false", &p),
        row("stash_stops", "40", &p),
        row("stash_disable", "true", &p),
        row("resume_guard_disable", "true", &p),
    ]);
    assert_eq!(sorted(&ran.rows()), want);
}

/// R-1 criterion 2: line 3 setting each key to the string `"1"` exits 2
/// `puck-config-invalid: <path>:3 <cause>`, the cause naming the key, with
/// nothing on stdout (R-4).
#[test]
fn r1_a_string_for_each_key_exits_2_naming_the_path_line_and_key() {
    for key in KEYS {
        let fx = Fx::new();
        fx.write_ds1(format!("# c\n\n{key} = \"1\"\n").as_bytes());
        let ran = fx.show();
        assert_eq!(ran.code, 2, "{key}: {}", ran.stderr);
        assert_eq!(ran.stdout, "", "{key}");
        let first = ran.first_stderr_line();
        let prefix = format!("puck-config-invalid: {}:3 ", fx.ds1().display());
        assert!(first.starts_with(&prefix), "{key}: {first}");
        assert!(
            first
                .strip_prefix(&prefix)
                .is_some_and(|cause| cause.contains(key)),
            "{key}: {first}"
        );
    }
}

/// R-1 criterion 4: `XDG_CONFIG_HOME` holding `<plugin>/home.toml` with
/// `stash_disable = true`, and no DS-1 under `HOME`: the key is at its default.
#[test]
fn r1_xdg_config_home_is_ignored() {
    let fx = Fx::new();
    let xdg = fx.dir.path().join("xdg");
    fs::create_dir_all(xdg.join(PLUGIN)).unwrap();
    fs::write(
        xdg.join(PLUGIN).join("home.toml"),
        b"stash_disable = true\n",
    )
    .unwrap();
    let ran = show(
        &fx.cwd(),
        &[("HOME", &fx.home()), ("XDG_CONFIG_HOME", &xdg)],
    );
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(sorted(&ran.rows()), defaults());
}

/// R-2 criterion 1: a FIFO with no writer at DS-1 exits 3 `operational-failure`
/// within the bound (`show` itself kills nothing: a hang fails at 10 s).
#[test]
fn r2_a_fifo_at_ds1_exits_3_without_blocking() {
    let fx = Fx::new();
    let path = fx.ds1();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let made = Command::new("mkfifo").arg(&path).status().unwrap();
    assert!(made.success(), "inconclusive: mkfifo failed");
    let started = Instant::now();
    let ran = fx.show();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(ran.code, 3, "{}", ran.stderr);
    assert_eq!(ran.stdout, "");
    assert!(
        ran.first_stderr_line().starts_with("operational-failure: "),
        "{}",
        ran.stderr
    );
}

/// R-2 criterion 1: DS-1 of 65537 bytes exits 3; one of 65536 bytes (comment
/// lines, then `stash_stops = 5`) reads and `stash_stops` is effective 5.
#[test]
fn r2_ds1_over_64_kib_exits_3_and_at_64_kib_reads() {
    let tail = "stash_stops = 5\n";
    let body = |n: usize| format!("#{}\n{tail}", "a".repeat(n - tail.len() - 2));

    let fx = Fx::new();
    fx.write_ds1(body(65_537).as_bytes());
    let ran = fx.show();
    assert_eq!(ran.code, 3, "{}", ran.stderr);
    assert_eq!(ran.stdout, "");
    assert!(ran.first_stderr_line().starts_with("operational-failure: "));

    let fx = Fx::new();
    fx.write_ds1(body(65_536).as_bytes());
    assert_eq!(fs::metadata(fx.ds1()).unwrap().len(), 65_536);
    let ran = fx.show();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let p = fx.ds1().display().to_string();
    assert!(
        ran.rows().contains(&row("stash_stops", "5", &p)),
        "{}",
        ran.stdout
    );
}

/// R-2: EACCES is a read error (exit 3), never an absent file.
#[test]
fn r2_an_unreadable_ds1_exits_3() {
    if is_root() {
        println!("skipped: running as root");
        return;
    }
    let fx = Fx::new();
    fx.write_ds1(b"stash_stops = 5\n");
    fs::set_permissions(fx.ds1(), fs::Permissions::from_mode(0o000)).unwrap();
    let ran = fx.show();
    assert_eq!(ran.code, 3, "{}", ran.stderr);
    assert_eq!(ran.stdout, "");
    assert!(ran.first_stderr_line().starts_with("operational-failure: "));
}

/// R-2 criterion 2: `stash_stops = 5` on line 2 and `other = true` on line 3
/// exits 2 and prints no row for `stash_stops`; stdout is empty (R-4).
#[test]
fn r2_an_error_on_line_3_suppresses_the_valid_row_on_line_2() {
    let fx = Fx::new();
    fx.write_ds1(b"# c\nstash_stops = 5\nother = true\n");
    let ran = fx.show();
    assert_eq!(ran.code, 2, "{}", ran.stderr);
    assert_eq!(ran.stdout, "");
    let first = ran.first_stderr_line();
    assert!(
        first.starts_with(&format!("puck-config-invalid: {}:3 ", fx.ds1().display())),
        "{first}"
    );
    assert!(first.contains("other"), "{first}");
}

/// R-2 criterion 3: `HOME` unset, `HOME=` and `HOME=rel` (from a cwd holding
/// `rel/.config/<plugin>/home.toml` with `stash_disable = true`) exit 0 with
/// every row at its default or `not set`.
#[test]
fn r2_an_unusable_home_reads_as_absent() {
    let fx = Fx::new();
    let planted = fx.cwd().join("rel").join(".config").join(PLUGIN);
    fs::create_dir_all(&planted).unwrap();
    fs::write(planted.join("home.toml"), b"stash_disable = true\n").unwrap();
    for env in [
        vec![],
        vec![("HOME", Path::new(""))],
        vec![("HOME", Path::new("rel"))],
    ] {
        let ran = show(&fx.cwd(), &env);
        assert_eq!(ran.code, 0, "{env:?}: {}", ran.stderr);
        assert_eq!(sorted(&ran.rows()), defaults(), "{env:?}");
    }
}

/// R-3 criterion 4: a `brain.toml` holding `stash_stops = 5` beside DS-1
/// holding the same key is not read: exit 0, and `stash_stops` comes from DS-1.
#[test]
fn r3_a_brain_toml_beside_ds1_is_not_read() {
    let fx = Fx::new();
    fx.write_ds1(b"stash_stops = 5\n");
    fs::write(
        fx.home().join(".config").join(PLUGIN).join("brain.toml"),
        b"stash_stops = 5\n",
    )
    .unwrap();
    let dot_puck = fx.home().join(".config").join("puck");
    fs::create_dir_all(&dot_puck).unwrap();
    fs::write(dot_puck.join("brain.toml"), b"stash_stops = 5\n[bogus\n").unwrap();
    let ran = fx.show();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let p = fx.ds1().display().to_string();
    assert!(
        ran.rows().contains(&row("stash_stops", "5", &p)),
        "{}",
        ran.stdout
    );
}

// ---- `puck config hook-state` (T3: R-5, R-9, the API Contract) ---------------

fn json(ran: &Ran) -> serde_json::Value {
    serde_json::from_str(&ran.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {:?}", ran.stdout))
}

fn brain_reason(ran: &Ran) -> serde_json::Value {
    json(ran)["brain"].clone()
}

/// API Contract: stdout is one JSON object with exactly the members `stash` and
/// `brain`; with no DS-1 the stash is threshold 12 and with no DS-2 brain is
/// not set up, `brain-config-absent`. Exit 0.
#[test]
fn hook_state_prints_the_contract_object_and_exits_0() {
    let fx = Fx::new();
    let ran = fx.hook_state();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(ran.stdout.lines().count(), 1, "{:?}", ran.stdout);
    let got = json(&ran);
    assert_eq!(
        got,
        serde_json::json!({
            "stash": {"state": "threshold", "stops": 12},
            "brain": {"set_up": false, "reason": "brain-config-absent"},
        })
    );
}

/// R-5 criterion 1 through the built binary: the clamp table and the winner.
#[test]
fn r5_hook_state_stash_member_for_each_threshold() {
    let cases: [(&str, serde_json::Value); 8] = [
        ("stash_stops = 0\n", serde_json::json!({"state": "off"})),
        (
            "stash_stops = 1\n",
            serde_json::json!({"state": "threshold", "stops": 3}),
        ),
        (
            "stash_stops = 2\n",
            serde_json::json!({"state": "threshold", "stops": 3}),
        ),
        (
            "stash_stops = 3\n",
            serde_json::json!({"state": "threshold", "stops": 3}),
        ),
        (
            "stash_stops = -5\n",
            serde_json::json!({"state": "threshold", "stops": 3}),
        ),
        (
            "stash_stops = 40\n",
            serde_json::json!({"state": "threshold", "stops": 40}),
        ),
        ("", serde_json::json!({"state": "threshold", "stops": 12})),
        (
            "stash_stops = 40\nstash_disable = true\n",
            serde_json::json!({"state": "off"}),
        ),
    ];
    for (ds1, want) in cases {
        let fx = Fx::new();
        fx.write_ds1(ds1.as_bytes());
        let ran = fx.hook_state();
        assert_eq!(ran.code, 0, "{ds1:?}: {}", ran.stderr);
        assert_eq!(json(&ran)["stash"], want, "{ds1:?}");
    }
}

/// R-5 criterion 2: `stash_stops = "x"` exits 0 and the stash state is an
/// error whose text holds DS-1's path, the line and `stash_stops`.
#[test]
fn r5_hook_state_a_string_stash_stops_is_an_error_state_with_exit_0() {
    let fx = Fx::new();
    fx.write_ds1(b"# c\nstash_stops = \"x\"\n");
    let ran = fx.hook_state();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let stash = json(&ran)["stash"].clone();
    assert_eq!(
        stash,
        serde_json::json!({
            "state": "error",
            "message": format!(
                "stash_stops: {}:2 `stash_stops` must be an integer",
                fx.ds1().display()
            ),
        })
    );
}

/// R-5: a read error in DS-1 is also an error state, exit 0.
#[test]
fn r5_hook_state_a_read_error_is_an_error_state_with_exit_0() {
    let fx = Fx::new();
    let path = fx.ds1();
    fs::create_dir_all(&path).unwrap();
    let ran = fx.hook_state();
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let stash = json(&ran)["stash"].clone();
    assert_eq!(stash["state"], "error");
    assert!(stash["message"].as_str().unwrap().contains("stash_stops"));
}

/// R-5 criterion 3: with the retired variables exported and no DS-1, the
/// threshold is 12.
#[test]
fn r5_hook_state_ignores_the_retired_variables() {
    let fx = Fx::new();
    let ran = fx.hook_state_with(&[
        ("PUCK_STASH_STOPS", Path::new("0")),
        ("PUCK_STASH_DISABLE", Path::new("1")),
        ("PUCK_RESUME_GUARD_DISABLE", Path::new("1")),
    ]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(
        json(&ran)["stash"],
        serde_json::json!({"state": "threshold", "stops": 12})
    );
}

/// R-9 criterion 1 and the contract: DS-2 naming an existing regular file is
/// `{"set_up": true}`, exactly.
#[test]
fn r9_hook_state_a_live_shaped_ds2_is_set_up() {
    let fx = Fx::new();
    let db = fx.set_up_brain();
    let mut ds2 = fs::read_to_string(fx.ds2()).unwrap();
    ds2.push_str("\n# comment block\n[file]\nroot = \"/x/files\"\n");
    fs::write(fx.ds2(), ds2).unwrap();
    assert!(db.is_file());
    let ran = fx.hook_state();
    assert_eq!(brain_reason(&ran), serde_json::json!({"set_up": true}));
}

/// R-9 criterion 2: `BRAIN_DB_PATH` naming an existing file is not applied
/// when DS-2's `path` names a missing one.
#[test]
fn r9_hook_state_does_not_apply_brain_db_path() {
    let fx = Fx::new();
    let elsewhere = fx.dir.path().join("elsewhere.db");
    fs::write(&elsewhere, b"").unwrap();
    let missing = fx.dir.path().join("missing.db");
    fx.write_ds2(format!("[database]\npath = {:?}\n", missing.display().to_string()).as_bytes());
    let ran = fx.hook_state_with(&[("BRAIN_DB_PATH", &elsewhere)]);
    assert_eq!(
        brain_reason(&ran),
        serde_json::json!({"set_up": false, "reason": "database-not-found"})
    );
}

/// R-9 criterion 3: each reason id on a fixture, DS-2's bytes and modification
/// time unchanged after the run.
#[test]
fn r9_hook_state_each_file_reason_id_leaves_ds2_untouched() {
    let big = format!("#{}\n", "a".repeat(65_540));
    let fixtures: Vec<(&str, Vec<u8>)> = vec![
        ("brain-config-unreadable", big.into_bytes()),
        ("brain-config-unparseable", b"[database\n".to_vec()),
        ("database-path-missing", b"[file]\nroot = \"/x\"\n".to_vec()),
        (
            "database-path-relative",
            b"[database]\npath = \"a/b/c.db\"\n".to_vec(),
        ),
        (
            "database-not-found",
            b"[database]\npath = \"/nonexistent-zq/brain.db\"\n".to_vec(),
        ),
        (
            "database-not-a-file",
            b"[database]\npath = \"/\"\n".to_vec(),
        ),
    ];
    for (id, bytes) in fixtures {
        let fx = Fx::new();
        fx.write_ds2(&bytes);
        let before = fs::metadata(fx.ds2()).unwrap().modified().unwrap();
        let ran = fx.hook_state();
        assert_eq!(ran.code, 0, "{id}: {}", ran.stderr);
        assert_eq!(
            brain_reason(&ran),
            serde_json::json!({"set_up": false, "reason": id}),
            "{id}"
        );
        assert_eq!(fs::read(fx.ds2()).unwrap(), bytes, "{id}: bytes");
        assert_eq!(
            fs::metadata(fx.ds2()).unwrap().modified().unwrap(),
            before,
            "{id}: mtime"
        );
    }
    // `brain-config-absent` has no file to compare; `no-usable-home` has no HOME.
    let fx = Fx::new();
    let ran = run(&["config", "hook-state"], &fx.cwd(), &[]);
    assert_eq!(
        brain_reason(&ran),
        serde_json::json!({"set_up": false, "reason": "no-usable-home"})
    );
    assert_eq!(
        json(&ran)["stash"],
        serde_json::json!({"state": "threshold", "stops": 12})
    );
}

/// R-9 criterion 4: a database path that is a FIFO with no writer is
/// `database-not-a-file` within the bound (`run` kills at 10 s and fails).
#[test]
fn r9_hook_state_a_fifo_database_is_not_a_file_without_blocking() {
    let fx = Fx::new();
    let fifo = fx.dir.path().join("fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    fx.write_ds2(format!("[database]\npath = {:?}\n", fifo.display().to_string()).as_bytes());
    let before = (
        fs::read(fx.ds2()).unwrap(),
        fs::metadata(fx.ds2()).unwrap().modified().unwrap(),
    );
    let ran = fx.hook_state();
    assert_eq!(
        brain_reason(&ran),
        serde_json::json!({"set_up": false, "reason": "database-not-a-file"})
    );
    let after = (
        fs::read(fx.ds2()).unwrap(),
        fs::metadata(fx.ds2()).unwrap().modified().unwrap(),
    );
    assert_eq!(after, before, "DS-2 bytes and mtime unchanged");
}

/// R-9 criterion 5: a database path under a mode-000 directory is
/// `database-path-unreadable`. Skipped as root.
#[test]
fn r9_hook_state_a_database_under_a_mode_000_directory_is_unreadable() {
    if is_root() {
        println!("skipped: running as root");
        return;
    }
    let fx = Fx::new();
    let locked = fx.dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::write(locked.join("db"), b"").unwrap();
    fx.write_ds2(
        format!(
            "[database]\npath = {:?}\n",
            locked.join("db").display().to_string()
        )
        .as_bytes(),
    );
    let before = (
        fs::read(fx.ds2()).unwrap(),
        fs::metadata(fx.ds2()).unwrap().modified().unwrap(),
    );
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let ran = fx.hook_state();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        brain_reason(&ran),
        serde_json::json!({"set_up": false, "reason": "database-path-unreadable"})
    );
    let after = (
        fs::read(fx.ds2()).unwrap(),
        fs::metadata(fx.ds2()).unwrap().modified().unwrap(),
    );
    assert_eq!(after, before, "DS-2 bytes and mtime unchanged");
}

/// R-9 criterion 6 (reader half) through the binary: the 1001-line DS-2 is not
/// set up, `brain-config-unparseable`, and the model-facing object carries the
/// closed id only: neither the line number nor the offending token.
#[test]
fn r9_hook_state_the_1001_line_ds2_is_unparseable_and_leaks_no_detail() {
    let fx = Fx::new();
    let mut ds2 = "# c\n".repeat(1000);
    ds2.push_str("path = \"zqxj-line-token\n");
    fx.write_ds2(ds2.as_bytes());
    let ran = fx.hook_state();
    assert_eq!(
        brain_reason(&ran),
        serde_json::json!({"set_up": false, "reason": "brain-config-unparseable"})
    );
    assert!(!ran.stdout.contains("zqxj-line-token"));
    assert!(!ran.stdout.contains("1001"));
}

/// Through the binary: a DS-2 with the same quoted key twice is
/// `brain-config-unparseable`, and the wire object carries the closed id only,
/// so the token is in neither stdout nor stderr. This pins the object's shape, not
/// the detail: `hook-state` never printed the detail, so this cannot fail for the
/// T3 leak. The in-crate `r9_a_duplicate_key_detail_carries_the_line_and_not_the_key`
/// is the oracle for the detail itself.
#[test]
fn r9_hook_state_a_duplicate_key_in_ds2_leaks_no_file_text() {
    let fx = Fx::new();
    fx.write_ds2(b"# c\n\"zqxj-line-token\" = 1\n\"zqxj-line-token\" = 1\n");
    let ran = fx.hook_state();
    assert_eq!(
        brain_reason(&ran),
        serde_json::json!({"set_up": false, "reason": "brain-config-unparseable"})
    );
    assert!(!ran.stdout.contains("zqxj-line-token"), "{}", ran.stdout);
    assert!(!ran.stderr.contains("zqxj-line-token"), "{}", ran.stderr);
}

/// W3: a path with a tab or a newline in it (from `HOME`) is escaped in `show`'s
/// source field, so R-4's three tab-separated fields and four lines stay intact.
#[test]
fn r4_a_control_byte_in_the_ds1_path_cannot_break_the_row_format() {
    let dir = TempDir::new().unwrap();
    let cwd = dir.path().join("cwd");
    fs::create_dir(&cwd).unwrap();
    for name in ["h\tm", "h\nm"] {
        let home = dir.path().join(name);
        let ds1 = home.join(".config").join(PLUGIN).join("home.toml");
        fs::create_dir_all(ds1.parent().unwrap()).unwrap();
        fs::write(&ds1, b"stash_disable = true\n").unwrap();
        let ran = show(&cwd, &[("HOME", &home)]);
        assert_eq!(ran.code, 0, "{name:?}: {}", ran.stderr);
        assert_eq!(ran.stdout.lines().count(), 4, "{name:?}: {:?}", ran.stdout);
        for line in ran.stdout.lines() {
            assert_eq!(line.split('\t').count(), 3, "{name:?}: {line:?}");
        }
        let escaped_name = name.replace('\t', "\\t").replace('\n', "\\n");
        let row = ran
            .rows()
            .into_iter()
            .find(|r| r[0] == "stash_disable")
            .unwrap();
        assert_eq!(row[1], "true");
        assert!(row[2].contains(&escaped_name), "{name:?}: {:?}", row[2]);
    }
}
