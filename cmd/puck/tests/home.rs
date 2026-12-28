// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture
// helpers (a separate integration-test crate root is not `#[cfg(test)]`-gated).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Black-box acceptance tests for `puck home` (#3902), written from
//! `docs/specs/2026-10-16-puck-home.md` before the implementation. Each test
//! name starts with the R-id whose criterion it carries (R14: every criterion
//! has a named test). The built `puck` runs against real git repositories in
//! temp directories, with the compiled `fake-claude` helper first on `PATH`,
//! a temp `HOME`, and no real `claude` anywhere. The library-boundary
//! criteria (R9's step functions, R4's failing writer, the R1 grammar) live in
//! `cmd/puck/home.rs` and `cmd/puck/tui.rs`.
//!
//! Hazards this file is built around:
//! - The test process runs inside a live agent worktree, so every spawn pins
//!   `current_dir` to a tempdir and clears the environment.
//! - Spawns with pipes take `SPAWN` so a pipe end is not inherited by a child
//!   forked on a sibling test thread.
//! - Only PIDs this file started are ever signalled, never by name.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::os::fd::{FromRawFd as _, OwnedFd};
use std::os::unix::fs::{FileTypeExt as _, PermissionsExt as _, symlink};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tempfile::TempDir;

const FAKE: &str = env!("CARGO_BIN_EXE_fake-claude");
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
const LIST: &str = ".home-worktrees.toml";
static SPAWN: Mutex<()> = Mutex::new(());

fn spawn_guard() -> std::sync::MutexGuard<'static, ()> {
    SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// R18: the agent every launching path names. The plugin half is compile-time
/// (`env!("PUCK_PLUGIN_NAME")`) and the stem is `SESSION_AGENT_STEM`, `Puck`.
fn agent_name() -> String {
    format!("{PLUGIN}:Puck")
}

/// The first argument after `argv[0]` on every launching path.
fn agent_flag() -> &'static str {
    "--agent"
}

/// R18's row for `main` (and for the menu's pick of it).
fn main_argv() -> Vec<String> {
    vec![agent_flag().to_string(), agent_name()]
}

/// R18's row for a listed home, a menu pick of one, and `create <name>`:
/// `--worktree=<name>` is ONE element.
fn home_argv(name: &str) -> Vec<String> {
    let mut argv = main_argv();
    argv.push(format!("--worktree={name}"));
    argv
}

fn find_tool(name: &str) -> PathBuf {
    for dir in ["/bin", "/usr/bin", "/usr/sbin", "/sbin", "/usr/local/bin"] {
        let p = Path::new(dir).join(name);
        if p.exists() {
            return p;
        }
    }
    panic!("host has no {name}");
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A child this file started, killed on drop. Never signals by name.
struct Proc(Child);

impl Proc {
    fn sleeper(cwd: &Path) -> Self {
        Self(
            Command::new("sleep")
                .arg("120")
                .current_dir(cwd)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
    fn pid(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

/// A PID that is certainly not running: a child that exited and was reaped.
fn dead_pid() -> u32 {
    let mut child = Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

struct Fx {
    _tmp: TempDir,
    base: PathBuf,
    root: PathBuf,
    home: PathBuf,
    fakes: PathBuf,
    tools: PathBuf,
    tools_no_lsof: PathBuf,
    log: PathBuf,
}

impl Fx {
    /// A primary checkout on `main` with one commit, `.gitignore` ignoring
    /// `.claude/worktrees/` and `.claude/agent-memory/`, the fake `claude`
    /// on a PATH directory, and `.git/info/exclude` NOT yet carrying the
    /// list (R2 tests need that); use [`Fx::seed_exclude`] for the rest.
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join("repo");
        let home = base.join("home");
        let fakes = base.join("fakes");
        let tools = base.join("tools");
        let tools_no_lsof = base.join("tools-no-lsof");
        for d in [&root, &home, &fakes, &tools, &tools_no_lsof] {
            fs::create_dir_all(d).unwrap();
        }
        git(&root, &["init", "-q", "-b", "main"]);
        fs::write(
            root.join(".gitignore"),
            ".claude/worktrees/\n.claude/agent-memory/\n",
        )
        .unwrap();
        fs::write(root.join("README"), "r\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "init #1"]);
        fs::copy(FAKE, fakes.join("claude")).unwrap();
        for (dir, names) in [
            (&tools, vec!["ps", "lsof", "git"]),
            (&tools_no_lsof, vec!["ps", "git"]),
        ] {
            for n in names {
                symlink(find_tool(n), dir.join(n)).unwrap();
            }
        }
        let log = base.join("fake-claude.log");
        Self {
            _tmp: tmp,
            base,
            root,
            home,
            fakes,
            tools,
            tools_no_lsof,
            log,
        }
    }

    fn seed_exclude(&self) {
        let p = self.root.join(".git/info/exclude");
        let mut s = fs::read_to_string(&p).unwrap_or_default();
        if !s.is_empty() && !s.ends_with('\n') {
            s.push('\n');
        }
        s.push_str("/.home-worktrees.toml\n");
        fs::write(p, s).unwrap();
    }

    fn exclude_bytes(&self) -> Vec<u8> {
        fs::read(self.root.join(".git/info/exclude")).unwrap_or_default()
    }

    fn list_path(&self) -> PathBuf {
        self.root.join(LIST)
    }

    fn write_list(&self, names: &[&str]) {
        let body = names
            .iter()
            .map(|n| format!("\"{n}\""))
            .collect::<Vec<_>>()
            .join(", ");
        fs::write(self.list_path(), format!("homes = [{body}]\n")).unwrap();
    }

    fn list_text(&self) -> Option<String> {
        fs::read_to_string(self.list_path()).ok()
    }

    /// `git worktree add -b worktree-<name> .claude/worktrees/<name>`.
    fn add_wt(&self, name: &str) -> PathBuf {
        git(
            &self.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("worktree-{name}"),
                &format!(".claude/worktrees/{name}"),
            ],
        );
        self.wt(name)
    }

    fn wt(&self, name: &str) -> PathBuf {
        self.root.join(".claude/worktrees").join(name)
    }

    fn lock_path(&self) -> PathBuf {
        self.root.join(".git").join(PLUGIN).join("home.lock")
    }

    /// Everything a refusal must leave byte-identical.
    fn snapshot(&self) -> BTreeMap<&'static str, String> {
        let mut m = BTreeMap::new();
        m.insert("refs", git(&self.root, &["for-each-ref"]));
        m.insert(
            "worktrees",
            git(&self.root, &["worktree", "list", "--porcelain"]),
        );
        m.insert("list", self.list_text().unwrap_or_default());
        let mut locks = String::new();
        if let Ok(rd) = fs::read_dir(self.root.join(".git/worktrees")) {
            let mut names: Vec<_> = rd.flatten().map(|e| e.path()).collect();
            names.sort();
            for d in names {
                locks.push_str(&format!(
                    "{}={:?}\n",
                    d.display(),
                    fs::read_to_string(d.join("locked")).ok()
                ));
            }
        }
        m.insert("locks", locks);
        m
    }

    fn path_of(&self, dirs: &[&Path]) -> String {
        dirs.iter()
            .map(|d| d.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(":")
    }

    /// The default PATH: the fake `claude`, then `ps` and `lsof`.
    fn default_path(&self) -> String {
        self.path_of(&[&self.fakes, &self.tools])
    }

    /// The built `puck`'s path, taken from the shared spawn helper.
    fn puck_exe(&self) -> String {
        support::puck(Some(&self.home), false)
            .get_program()
            .to_string_lossy()
            .into_owned()
    }

    fn command(&self, args: &[&str], cwd: &Path, path: &str) -> Command {
        // `puck home` is exempt from R-19's gate, and these tests probe the states of
        // `$HOME/.config` itself (a regular file, unreadable, absent), so the helper writes
        // no DS-2 into it.
        let mut cmd = support::puck(Some(&self.home), false);
        cmd.args(args)
            .current_dir(cwd)
            .env_clear()
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("PATH", path)
            .env("FAKE_CLAUDE_LOG", &self.log);
        cmd
    }

    fn puck(&self, args: &[&str]) -> Output {
        self.puck_in(args, &self.root.clone(), &self.default_path(), &[])
    }

    fn puck_in(&self, args: &[&str], cwd: &Path, path: &str, env: &[(&str, &str)]) -> Output {
        let mut cmd = self.command(args, cwd, path);
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.stdin(Stdio::null());
        let _g = spawn_guard();
        cmd.output().unwrap()
    }

    fn log_map(&self) -> BTreeMap<String, Vec<String>> {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for line in fs::read_to_string(&self.log).unwrap_or_default().lines() {
            if let Some((k, v)) = line.split_once('=') {
                m.entry(k.to_string()).or_default().push(v.to_string());
            }
        }
        m
    }

    fn log_one(&self, key: &str) -> String {
        self.log_map()
            .get(key)
            .and_then(|v| v.first().cloned())
            .unwrap_or_else(|| panic!("no {key} in the fake-claude log"))
    }
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn first_line(o: &Output) -> String {
    err(o).lines().next().unwrap_or_default().to_string()
}

/// Asserts the exit code and that stderr's first line starts with `id:`.
fn expect_refused(o: &Output, exit: i32, id: &str) {
    assert_eq!(
        (code(o), first_line(o).starts_with(&format!("{id}:"))),
        (exit, true),
        "want exit {exit} {id}; got exit {} stderr={:?} stdout={:?}",
        code(o),
        err(o),
        out(o)
    );
}

// ─── R1 ──────────────────────────────────────────────────────────────────────

#[test]
fn r1_list_parses_and_absent_is_zero_homes() {
    let fx = Fx::new();
    fx.seed_exclude();
    // Absent: zero homes, so `check` has nothing to say.
    let o = fx.puck(&["home", "check"]);
    assert_eq!(
        (code(&o), out(&o), err(&o)),
        (0, String::new(), String::new())
    );
    // `["a", "b"]` parses to exactly a then b: both launchable, both stale in order.
    fx.write_list(&["a", "b"]);
    let o = fx.puck(&["home", "check"]);
    assert_eq!(
        out(&o),
        "stale: a listed, no worktree\nstale: b listed, no worktree\n"
    );
    assert_eq!(code(&o), 0);
    let o = fx.puck(&["home", "b"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = fx.puck(&["home", "c"]);
    expect_refused(&o, 1, "not-a-home");
}

#[test]
fn r1_invalid_forms_exit_2_and_no_verb_runs() {
    for body in [
        "home = [\"a\"]\n",
        "homes = [1]\n",
        "homes = [\"a\", \"a\"]\n",
        "homes = [\"A b\"]\n",
    ] {
        let fx = Fx::new();
        fx.seed_exclude();
        fs::write(fx.list_path(), body).unwrap();
        for args in [
            vec!["home", "check"],
            vec!["home", "main"],
            vec!["home", "create", "zz"],
        ] {
            let o = fx.puck(&args);
            expect_refused(&o, 2, "home-file-invalid");
            let want = format!("home-file-invalid: {}:", fx.list_path().display());
            assert!(
                first_line(&o).starts_with(&want),
                "{body:?} {}",
                first_line(&o)
            );
            assert!(!fx.log.exists(), "{body:?} {args:?}: a verb ran");
        }
        assert_eq!(fs::read_to_string(fx.list_path()).unwrap(), body);
    }
}

#[test]
fn r1_every_verb_reads_the_primarys_list_from_inside_a_worktree() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["h"]);
    let inside = fx.add_wt("x");
    let o = fx.puck_in(&["home", "check"], &inside, &fx.default_path(), &[]);
    let want_stale = "stale: h listed, no worktree";
    assert!(out(&o).lines().any(|l| l == want_stale), "{}", out(&o));
    assert_eq!(code(&o), 0, "{}", err(&o));
}

// ─── R2 ──────────────────────────────────────────────────────────────────────

#[test]
fn r2_exclude_line_added_once_on_its_own_line() {
    let fx = Fx::new();
    fs::write(fx.root.join(".git/info/exclude"), "foo").unwrap();
    let o = fx.puck(&["home", "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        String::from_utf8(fx.exclude_bytes()).unwrap(),
        "foo\n/.home-worktrees.toml\n"
    );
    let o = fx.puck(&["home", "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = String::from_utf8(fx.exclude_bytes()).unwrap();
    assert_eq!(text.matches("/.home-worktrees.toml").count(), 1, "{text:?}");
}

#[test]
fn r2_tracked_list_is_refused_and_nothing_is_written() {
    let fx = Fx::new();
    fx.write_list(&["a"]);
    git(&fx.root, &["add", "-f", LIST]);
    let before = fx.exclude_bytes();
    for args in [vec!["home", "check"], vec!["home", "main"]] {
        let o = fx.puck(&args);
        expect_refused(&o, 1, "home-file-tracked");
        assert_eq!(fx.exclude_bytes(), before);
        assert!(!fx.log.exists());
    }
}

#[test]
fn r2_negated_in_gitignore_is_refused_and_exclude_restored() {
    let fx = Fx::new();
    fs::write(
        fx.root.join(".gitignore"),
        ".claude/worktrees/\n.claude/agent-memory/\n!/.home-worktrees.toml\n",
    )
    .unwrap();
    let before = fx.exclude_bytes();
    let o = fx.puck(&["home", "main"]);
    expect_refused(&o, 1, "home-file-not-ignored");
    assert_eq!(fx.exclude_bytes(), before);
    assert!(!fx.log.exists());
}

#[test]
fn r2_git_absent_from_path_is_a_named_refusal() {
    let fx = Fx::new();
    fx.seed_exclude();
    let path = fx.path_of(&[&fx.fakes]);
    let o = fx.puck_in(&["home", "main"], &fx.root, &path, &[]);
    expect_refused(&o, 3, "git-unavailable");
    assert!(!fx.log.exists());
}

#[test]
fn r2_check_on_a_fresh_repo_reports_and_writes_nothing() {
    let fx = Fx::new();
    let before = fx.exclude_bytes();
    let o = fx.puck(&["home", "check"]);
    assert_eq!(
        (code(&o), out(&o)),
        (0, "exclude: missing\n".to_string()),
        "{}",
        err(&o)
    );
    assert_eq!(fx.exclude_bytes(), before);
}

// ─── R3 ──────────────────────────────────────────────────────────────────────

#[test]
fn r3_create_appends_and_entry_only_delete_removes_in_order() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a", "b"]);
    let o = fx.puck(&["home", "create", "c"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\", \"b\", \"c\"]\n");
    let o = fx.puck(&["home", "delete", "b"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\", \"c\"]\n");
}

#[test]
fn r3_read_only_directory_leaves_the_list_intact_and_exits_3() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a", "b"]);
    let before = fx.list_text().unwrap();
    fs::set_permissions(&fx.root, fs::Permissions::from_mode(0o555)).unwrap();
    let create = fx.puck(&["home", "create", "c"]);
    let delete = fx.puck(&["home", "delete", "b"]);
    fs::set_permissions(&fx.root, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code(&create), 3, "{}", err(&create));
    assert_eq!(code(&delete), 3, "{}", err(&delete));
    assert_eq!(fx.list_text().unwrap(), before);
}

fn spawn_with_sleep(fx: &Fx, args: &[&str], secs: &str, exit: &str) -> Child {
    let mut cmd = fx.command(args, &fx.root, &fx.default_path());
    cmd.env("FAKE_CLAUDE_SLEEP", secs)
        .env("FAKE_CLAUDE_EXIT", exit);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let _g = spawn_guard();
    cmd.spawn().unwrap()
}

#[test]
fn r3_two_creates_of_one_name_exactly_one_wins() {
    let fx = Fx::new();
    fx.seed_exclude();
    let a = spawn_with_sleep(&fx, &["home", "create", "c"], "1", "7");
    let b = spawn_with_sleep(&fx, &["home", "create", "c"], "1", "7");
    let (a, b) = (a.wait_with_output().unwrap(), b.wait_with_output().unwrap());
    let mut codes = [code(&a), code(&b)];
    codes.sort_unstable();
    assert_eq!(codes, [1, 7], "{} / {}", err(&a), err(&b));
    let loser = if code(&a) == 1 { &a } else { &b };
    assert!(
        first_line(loser).starts_with("name-taken:"),
        "{}",
        err(loser)
    );
    let text = fx.list_text().unwrap();
    assert_eq!(text.matches("\"c\"").count(), 1, "{text:?}");
}

#[test]
fn r3_two_creates_of_different_names_both_win() {
    let fx = Fx::new();
    fx.seed_exclude();
    let a = spawn_with_sleep(&fx, &["home", "create", "c"], "1", "7");
    let b = spawn_with_sleep(&fx, &["home", "create", "d"], "1", "7");
    let (a, b) = (a.wait_with_output().unwrap(), b.wait_with_output().unwrap());
    assert_eq!((code(&a), code(&b)), (7, 7), "{} / {}", err(&a), err(&b));
    let text = fx.list_text().unwrap();
    assert!(text.contains("\"c\"") && text.contains("\"d\""), "{text:?}");
}

/// Holds the R3 lock (exclusive `flock`) until dropped.
fn hold_lock(fx: &Fx) -> fs::File {
    fs::create_dir_all(fx.lock_path().parent().unwrap()).unwrap();
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(fx.lock_path())
        .unwrap();
    f.lock().unwrap();
    f
}

#[test]
fn r3_lock_held_makes_create_time_out_with_the_list_unchanged() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let held = hold_lock(&fx);
    // Timed inside the spawn lock, like the R4 test below: `puck` waits 5 s for
    // the R3 lock, and `puck_in` holds `SPAWN` for that whole child lifetime, so
    // timing from before the guard counts every sibling test's spawn as puck's
    // time (#4437: measured 6.0 s waiting for `SPAWN` plus 5.07 s of puck).
    let mut cmd = fx.command(&["home", "create", "x"], &fx.root, &fx.default_path());
    cmd.stdin(Stdio::null());
    let (o, elapsed) = {
        let _g = spawn_guard();
        let began = Instant::now();
        let o = cmd.output().unwrap();
        (o, began.elapsed())
    };
    drop(held);
    expect_refused(&o, 3, "list-lock-timeout");
    // Floor: `lock::acquire` returns `Locked` only at or after its 5 s deadline,
    // and `began` precedes the child's own clock, so this cannot flake. It stops
    // a 0 s "timeout" (a lock that never waited) from passing.
    assert!(
        elapsed >= Duration::from_secs(5),
        "Locked came before the 5 s deadline; took {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(12),
        "the lock bound is 5 s; took {elapsed:?}"
    );
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\"]\n");
}

// ─── R4 ──────────────────────────────────────────────────────────────────────

#[test]
fn r4_no_tty_exits_2_fast_with_the_launch_hint() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    // Timed inside the spawn lock: waiting for a sibling test's 5 s lock
    // timeout to release `SPAWN` is the harness's time, not puck's.
    let mut cmd = fx.command(&["home"], &fx.root, &fx.default_path());
    cmd.stdin(Stdio::null());
    let (o, elapsed) = {
        let _g = spawn_guard();
        let began = Instant::now();
        let o = cmd.output().unwrap();
        (o, began.elapsed())
    };
    assert!(
        elapsed < Duration::from_secs(1),
        "must not hang on a pipe; took {elapsed:?}"
    );
    expect_refused(&o, 2, "not-a-tty");
    let e = err(&o);
    // R17: the hint names the verb-less form, on a line of its own.
    assert!(
        e.lines()
            .any(|l| l.starts_with("launch with: ") && l.ends_with(" home repo-a")),
        "{e}"
    );
    assert!(!fx.log.exists());
}

struct Pty {
    bytes: Vec<u8>,
    exit: Option<i32>,
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    find(hay, needle).is_some()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}

/// Reads whatever the master has within `ms`, appending to `buf`. `false` on
/// EOF (read of 0 or EIO).
fn pump(master: i32, buf: &mut Vec<u8>, ms: i32) -> bool {
    let mut pfd = libc::pollfd {
        fd: master,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `pfd` is a valid pollfd for the duration of the call.
    let ready = unsafe { libc::poll(&raw mut pfd, 1, ms) };
    if ready <= 0 {
        return true;
    }
    let mut chunk = [0_u8; 4096];
    // SAFETY: `chunk` is a valid writable buffer of the stated length.
    let n = unsafe { libc::read(master, chunk.as_mut_ptr().cast(), chunk.len()) };
    if n <= 0 {
        return false;
    }
    buf.extend_from_slice(&chunk[..usize::try_from(n).unwrap()]);
    true
}

/// The child's side of the pty: its own session, the slave as the controlling
/// terminal.
fn child_setup() -> std::io::Result<()> {
    // SAFETY: setsid takes no arguments and touches no memory.
    if unsafe { libc::setsid() } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: fd 0 is the pty slave the parent installed as stdin.
    if unsafe { libc::ioctl(0, libc::TIOCSCTTY as _, 0) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Spawns the BUILT `puck home` on a pty this function opens (24x80), waits
/// for the picker to paint `wait_for`, writes `keys`, and reads until EOF.
/// Kills only the PID it started, only past its deadline.
fn pty_run(fx: &Fx, wait_for: &[u8], keys: &[u8]) -> Pty {
    let _g = spawn_guard();
    let mut master = -1;
    let mut slave = -1;
    let mut ws = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: out-pointers are valid; name and termios are allowed to be null.
    let rc = unsafe {
        libc::openpty(
            &raw mut master,
            &raw mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut ws,
        )
    };
    assert_eq!(rc, 0, "openpty failed");
    // SAFETY: `master` is a valid open fd.
    unsafe { libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC) };
    let dup = || {
        // SAFETY: `slave` is a valid open fd.
        let fresh = unsafe { libc::dup(slave) };
        assert!(fresh >= 0, "dup failed");
        // SAFETY: `fresh` is a new fd that nothing else owns.
        unsafe { OwnedFd::from_raw_fd(fresh) }
    };
    let mut cmd = fx.command(&["home"], &fx.root, &fx.default_path());
    cmd.stdin(Stdio::from(dup()))
        .stdout(Stdio::from(dup()))
        .stderr(Stdio::from(dup()));
    // SAFETY: `child_setup` runs between fork and exec in the child and makes
    // only async-signal-safe calls (setsid, ioctl).
    unsafe { cmd.pre_exec(child_setup) };
    let mut child = cmd.spawn().unwrap();
    drop(cmd);
    // SAFETY: closing the parent's own copy so EOF can arrive.
    unsafe { libc::close(slave) };

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut bytes = Vec::new();
    while !contains(&bytes, wait_for) && Instant::now() < deadline {
        if !pump(master, &mut bytes, 50) {
            break;
        }
    }
    // Give the event loop a moment past the first paint to be in raw mode.
    std::thread::sleep(Duration::from_millis(200));
    // An empty `keys` means the caller expects the child to exit unprompted
    // (R16's refusal); a zero-byte write to a closed slave is -1 on Darwin.
    if !keys.is_empty() {
        // SAFETY: valid fd, valid buffer.
        let wrote = unsafe { libc::write(master, keys.as_ptr().cast(), keys.len()) };
        assert_eq!(
            isize::try_from(keys.len()).unwrap(),
            wrote,
            "the child exited before the picker took input; captured: {:?}",
            String::from_utf8_lossy(&bytes)
        );
    }
    let mut open = true;
    while open && Instant::now() < deadline {
        open = pump(master, &mut bytes, 50);
    }
    if Instant::now() >= deadline {
        drop(child.kill());
    }
    let status = child.wait().unwrap();
    // SAFETY: closing the master we opened.
    unsafe { libc::close(master) };
    Pty {
        bytes,
        exit: status.code(),
    }
}

#[test]
fn r4_pty_down_enter_picks_the_second_entry_and_restores_the_terminal() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    let pty = pty_run(&fx, b"repo-a", b"\x1b[B\r");
    let text = String::from_utf8_lossy(&pty.bytes).into_owned();
    // R18: `--agent` first, then the one-element `--worktree=<name>`.
    assert_eq!(fx.log_one("arg"), agent_flag(), "{text:?}");
    assert_eq!(fx.log_map()["arg"], home_argv("repo-a"), "{text:?}");
    let launching = find(&pty.bytes, b"launching:").expect("launching: line");
    let last_leave = rfind(&pty.bytes, b"\x1b[?1049l").expect("alt screen left");
    assert!(
        last_leave < launching,
        "alt screen left after launching: {text:?}"
    );
    assert!(
        rfind(&pty.bytes, b"\x1b[?1049h").unwrap() < last_leave,
        "alt screen re-entered after the last leave: {text:?}"
    );
    let last_hide = rfind(&pty.bytes, b"\x1b[?25l").expect("cursor hidden while drawing");
    let last_show = rfind(&pty.bytes, b"\x1b[?25h").expect("cursor shown");
    assert!(last_hide < last_show && last_show < launching, "{text:?}");
    assert_eq!(pty.exit, Some(0));
}

#[test]
fn r4_pty_esc_and_ctrl_c_cancel_with_exit_2_and_launch_nothing() {
    for key in [&b"\x1b"[..], &b"\x03"[..]] {
        let fx = Fx::new();
        fx.seed_exclude();
        fx.write_list(&["repo-a"]);
        let pty = pty_run(&fx, b"repo-a", key);
        let text = String::from_utf8_lossy(&pty.bytes).into_owned();
        assert_eq!(pty.exit, Some(2), "{key:?} {text:?}");
        assert!(text.contains("picker-cancelled"), "{key:?} {text:?}");
        assert!(!fx.log.exists(), "{key:?}: something launched");
    }
}

/// Counts lines starting with `pub` — the R4 export check.
fn count_pub_lines(src: &str) -> usize {
    src.lines().filter(|l| l.starts_with("pub")).count()
}

#[test]
fn r4_tui_exports_one_function_and_one_enum() {
    let src = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tui.rs")).unwrap();
    assert_eq!(count_pub_lines(&src), 2);
    let seeded = format!("{src}\npub struct Extra;\n");
    assert_eq!(count_pub_lines(&seeded), 3, "control: the count must move");
}

// ─── R5 ──────────────────────────────────────────────────────────────────────

#[test]
fn r5_name_charset_and_length() {
    let fx = Fx::new();
    fx.seed_exclude();
    let sixty_four = "a".repeat(64);
    let sixty_three = "a".repeat(63);
    for bad in ["Feat-x", "-x", "main", "", sixty_four.as_str()] {
        let o = fx.puck(&["home", "create", "--", bad]);
        expect_refused(&o, 2, "name-invalid");
        assert!(!fx.log.exists(), "{bad:?} launched");
    }
    for good in ["repo-a2", sixty_three.as_str()] {
        let o = fx.puck(&["home", "create", good]);
        assert_eq!(code(&o), 0, "{good}: {}", err(&o));
    }
}

// ─── R6 ──────────────────────────────────────────────────────────────────────

#[test]
fn r6_exec_replaces_the_process_with_argv0_claude() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    let mut cmd = fx.command(&["home", "main"], &fx.root, &fx.default_path());
    cmd.env("CLAUDECODE", "1-nested").stdin(Stdio::null());
    let child = {
        let _g = spawn_guard();
        cmd.stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let spawned = child.id().to_string();
    let o = child.wait_with_output().unwrap();
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.log_one("pid"), spawned, "exec, not spawn");
    assert_eq!(fx.log_one("argv0"), "claude");
    assert_eq!(
        fx.log_map()["arg"],
        main_argv(),
        "main passes the agent alone"
    );
    assert_eq!(fx.log_one("claudecode"), "1-nested");
    fs::remove_file(&fx.log).unwrap();
    let o = fx.puck(&["home", "repo-a"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.log_map()["arg"], home_argv("repo-a"));
}

#[test]
fn r6_a_relative_path_entry_is_absolutised_before_it_is_printed_and_exec_d() {
    let fx = Fx::new();
    fx.seed_exclude();
    let sub = fx.root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    fs::copy(FAKE, sub.join("claude")).unwrap();
    let path = format!(".:{}", fx.default_path());
    let o = fx.puck_in(&["home", "main"], &sub, &path, &[]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let want = sub.join("claude");
    assert_eq!(PathBuf::from(fx.log_one("current_exe")), want);
    let line = err(&o)
        .lines()
        .find(|l| l.starts_with("launching: "))
        .unwrap()
        .to_string();
    // R18: the line is the path followed by the args.
    assert_eq!(
        line,
        format!("launching: {} {}", want.display(), main_argv().join(" "))
    );
}

#[test]
fn r6_the_child_runs_in_the_primary_root_from_anywhere() {
    let fx = Fx::new();
    fx.seed_exclude();
    let sub = fx.root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    let inside = fx.add_wt("x");
    for cwd in [sub, inside] {
        drop(fs::remove_file(&fx.log));
        let o = fx.puck_in(&["home", "main"], &cwd, &fx.default_path(), &[]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        assert_eq!(
            PathBuf::from(fx.log_one("cwd")).canonicalize().unwrap(),
            fx.root,
            "from {}",
            cwd.display()
        );
        // Q2 (#3902): exec sets PWD as a shell cd would; getcwd and $PWD agree.
        assert_eq!(
            PathBuf::from(fx.log_one("pwd_env")).canonicalize().unwrap(),
            fx.root,
            "$PWD from {}",
            cwd.display()
        );
    }
}

#[test]
fn r6_unlisted_name_is_not_a_home_and_nothing_launches() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "nope"]);
    expect_refused(&o, 1, "not-a-home");
    assert!(first_line(&o).contains("nope"));
    assert!(!fx.log.exists());
}

#[test]
fn r6_no_claude_on_path_is_launch_failed() {
    let fx = Fx::new();
    fx.seed_exclude();
    let path = fx.path_of(&[&fx.tools]);
    let o = fx.puck_in(&["home", "main"], &fx.root, &path, &[]);
    expect_refused(&o, 3, "launch-failed");
    assert!(
        first_line(&o).starts_with("launch-failed: claude: "),
        "{}",
        first_line(&o)
    );
}

// ─── R7 ──────────────────────────────────────────────────────────────────────

#[test]
fn r7_create_lists_the_name_then_launches_it() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "create", "newhome"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.list_text().unwrap().contains("\"newhome\""));
    assert_eq!(fx.log_map()["arg"], home_argv("newhome"));
}

#[test]
fn r7_name_taken_on_a_directory_or_a_branch_alone() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    fs::create_dir_all(fx.wt("ghost")).unwrap();
    let o = fx.puck(&["home", "create", "ghost"]);
    expect_refused(&o, 1, "name-taken");
    assert!(
        first_line(&o).starts_with("name-taken: ghost ("),
        "{}",
        first_line(&o)
    );
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\"]\n");

    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    git(&fx.root, &["branch", "worktree-ghost"]);
    let o = fx.puck(&["home", "create", "ghost"]);
    expect_refused(&o, 1, "name-taken");
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\"]\n");
}

#[test]
fn r7_failed_launch_removes_only_its_own_entry() {
    let no_claude = |fx: &Fx| fx.path_of(&[&fx.tools]);
    // Listed before: the entry added by this run goes, the rest stays.
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let o = fx.puck_in(&["home", "create", "x"], &fx.root, &no_claude(&fx), &[]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\"]\n");
    // Absent before: absent after.
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck_in(&["home", "create", "x"], &fx.root, &no_claude(&fx), &[]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert!(fx.list_text().is_none());
}

/// A PATH with no `claude` that takes the resolver long enough to be stopped
/// in: the same nonexistent entry 30,000 times, each searched because
/// `find_on_path` drops no duplicate. About 90,000 bytes, under Linux's 128 KiB
/// cap on one environment string.
fn slow_path_without_claude(fx: &Fx) -> String {
    let mut parts = vec!["/n".to_string(); 30_000];
    parts.push(fx.tools.to_string_lossy().into_owned());
    parts.join(":")
}

fn wait_for_list_to_contain(fx: &Fx, needle: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if fx.list_text().is_some_and(|t| t.contains(needle)) {
            return;
        }
        std::thread::sleep(Duration::from_micros(100));
    }
    panic!("the list never contained {needle}");
}

/// Sends `SIGCONT` on drop, so a failing assertion leaves no stopped process.
struct Resume(i32);

impl Drop for Resume {
    fn drop(&mut self) {
        // SAFETY: a signal to the child this test spawned; no memory is touched.
        unsafe { libc::kill(self.0, libc::SIGCONT) };
    }
}

/// Stops `child` while it does not hold the list lock, so that others can take
/// the lock and it cannot restore the list until the guard drops.
fn stop_outside_the_list_lock(fx: &Fx, child: &Child) -> Resume {
    let pid = i32::try_from(child.id()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        // SAFETY: a signal to the child this test spawned and has not reaped.
        assert_eq!(unsafe { libc::kill(pid, libc::SIGSTOP) }, 0);
        let mut status = 0;
        // SAFETY: `status` is a live `c_int` for the call's duration.
        let waited = unsafe { libc::waitpid(pid, &raw mut status, libc::WUNTRACED) };
        assert!(
            waited == pid && libc::WIFSTOPPED(status),
            "the child exited before it could be stopped"
        );
        let resume = Resume(pid);
        let lock = fs::OpenOptions::new()
            .write(true)
            .open(fx.lock_path())
            .unwrap();
        if lock.try_lock().is_ok() {
            return resume;
        }
        drop(resume);
        std::thread::sleep(Duration::from_micros(100));
    }
    panic!("the child always held the list lock");
}

#[test]
fn r7_a_concurrent_create_survives_the_failed_creates_restore() {
    let fx = Fx::new();
    fx.seed_exclude();
    let mut x = fx.command(
        &["home", "create", "x"],
        &fx.root,
        &slow_path_without_claude(&fx),
    );
    x.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let x = {
        let _g = spawn_guard();
        x.spawn().unwrap()
    };
    wait_for_list_to_contain(&fx, "\"x\"");
    // `x` is held between its append and its restore while `d` appends.
    let stopped = stop_outside_the_list_lock(&fx, &x);
    let d = spawn_with_sleep(&fx, &["home", "create", "d"], "1", "7");
    wait_for_list_to_contain(&fx, "\"d\"");
    let both = fx.list_text().unwrap();
    assert!(
        both.contains("\"x\""),
        "the runs did not overlap: `x` had restored before `d` appended: {both:?}"
    );
    drop(stopped);
    let x = x.wait_with_output().unwrap();
    let d = d.wait_with_output().unwrap();
    assert_eq!(code(&x), 3, "{}", err(&x));
    assert_eq!(code(&d), 7, "{}", err(&d));
    assert_eq!(fx.list_text().unwrap(), "homes = [\"d\"]\n");
}

#[test]
fn r7_restore_that_cannot_lock_is_exit_4_with_a_recover_line_that_works() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["keep"]);
    let mut x = fx.command(
        &["home", "create", "x"],
        &fx.root,
        &slow_path_without_claude(&fx),
    );
    x.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let x = {
        let _g = spawn_guard();
        x.spawn().unwrap()
    };
    wait_for_list_to_contain(&fx, "\"x\"");
    let held = hold_lock(&fx);
    let o = x.wait_with_output().unwrap();
    drop(held);
    expect_refused(&o, 4, "list-lock-timeout");
    assert!(fx.list_text().unwrap().contains("\"x\""));
    let recover = err(&o)
        .lines()
        .find_map(|l| l.strip_prefix("recover: ").map(str::to_string))
        .unwrap_or_else(|| panic!("no recover: line in {}", err(&o)));
    assert!(recover.ends_with(" home delete x"), "{recover}");
    let rerun = {
        let _g = spawn_guard();
        Command::new("/bin/sh")
            .arg("-c")
            .arg(&recover)
            .current_dir(&fx.root)
            .env_clear()
            .env("HOME", &fx.home)
            .env("PATH", fx.default_path())
            .output()
            .unwrap()
    };
    assert_eq!(code(&rerun), 0, "{}", err(&rerun));
    assert!(
        out(&rerun).contains("removed: entry only"),
        "{}",
        out(&rerun)
    );
    assert!(!fx.list_text().unwrap().contains("\"x\""));
}

// ─── R8 ──────────────────────────────────────────────────────────────────────

#[test]
fn r8_entry_only_delete_touches_nothing_under_git() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["gone"]);
    let before = git(&fx.root, &["for-each-ref"]) + &git(&fx.root, &["worktree", "list"]);
    let o = fx.puck(&["home", "delete", "gone"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).contains("removed: entry only"), "{}", out(&o));
    assert!(!fx.list_text().unwrap().contains("gone"));
    let after = git(&fx.root, &["for-each-ref"]) + &git(&fx.root, &["worktree", "list"]);
    assert_eq!(before, after);
}

#[test]
fn r8_head_mismatch_is_refused_before_anything_moves() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["h"]);
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "other",
            ".claude/worktrees/h",
        ],
    );
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    expect_refused(&o, 1, "worktree-head-mismatch");
    assert_eq!(fx.snapshot(), before);
    assert!(fx.wt("h").exists());
}

#[test]
fn r8_unlisted_name_is_not_a_home() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let o = fx.puck(&["home", "delete", "b"]);
    expect_refused(&o, 1, "not-a-home");
}

// ─── R9 ──────────────────────────────────────────────────────────────────────

/// A listed, landed, clean home `h` with its worktree.
fn home_h(fx: &Fx) -> PathBuf {
    fx.seed_exclude();
    fx.write_list(&["h"]);
    fx.add_wt("h")
}

#[test]
fn r9_a_process_with_cwd_inside_blocks_delete() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    let sleeper = Proc::sleeper(&wt);
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    expect_refused(&o, 1, "worktree-in-use");
    assert!(
        first_line(&o).contains(&sleeper.pid().to_string()),
        "{}",
        first_line(&o)
    );
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r9_an_ancestor_with_cwd_inside_is_not_excluded() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    let before = fx.snapshot();
    let script = format!(
        // The spec's literal `...; :` would make the outer sh exit 0 whatever
        // puck returned; capturing and re-raising the status keeps the intent
        // (the outer sh stays alive as puck's parent) and lets the exit code
        // be asserted.
        "echo $$ > {}; cd {} || exit 90; (cd {} && exec {} home delete h); r=$?; :; exit $r",
        fx.base.join("outer-sh.pid").display(),
        wt.display(),
        fx.root.display(),
        fx.puck_exe()
    );
    let o = {
        let _g = spawn_guard();
        Command::new("/bin/sh")
            .arg("-c")
            .arg(&script)
            .env_clear()
            .env("HOME", &fx.home)
            .env("PATH", fx.default_path())
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    expect_refused(&o, 1, "worktree-in-use");
    let outer = fs::read_to_string(fx.base.join("outer-sh.pid")).unwrap();
    assert!(
        first_line(&o).contains(outer.trim()),
        "must name the outer sh pid {}: {}",
        outer.trim(),
        first_line(&o)
    );
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r9_run_from_inside_the_target_is_refused() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    let before = fx.snapshot();
    let o = fx.puck_in(&["home", "delete", "h"], &wt, &fx.default_path(), &[]);
    expect_refused(&o, 1, "delete-from-inside");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r9_lock_naming_a_live_pid_refuses() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    let sleeper = Proc::sleeper(&fx.base);
    let reason = format!("claude session h (pid {} start x)", sleeper.pid());
    git(
        &fx.root,
        &[
            "worktree",
            "lock",
            "--reason",
            &reason,
            ".claude/worktrees/h",
        ],
    );
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    expect_refused(&o, 1, "worktree-in-use");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r9_unparseable_lock_reason_refuses_with_the_lock_intact() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    git(
        &fx.root,
        &[
            "worktree",
            "lock",
            "--reason",
            "manual",
            ".claude/worktrees/h",
        ],
    );
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    expect_refused(&o, 1, "lock-reason-unknown");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r9_dead_pid_lock_landed_and_clean_deletes_everything() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    let reason = format!("claude session h (pid {} start x)", dead_pid());
    git(
        &fx.root,
        &[
            "worktree",
            "lock",
            "--reason",
            &reason,
            ".claude/worktrees/h",
        ],
    );
    let tip = git(&fx.root, &["rev-parse", "worktree-h"])
        .trim()
        .to_string();
    let o = fx.puck(&["home", "delete", "h"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let stdout = out(&o);
    assert!(
        stdout.contains(&format!("removed: {}", wt.display())),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("branch: worktree-h {tip}")),
        "{stdout}"
    );
    assert!(
        stdout.lines().any(|l| l.starts_with("memory: ")
            && l.contains(" copied, ")
            && l.contains(" merged, ")
            && l.ends_with(" conflicts")),
        "{stdout}"
    );
    assert!(!wt.exists());
    assert!(
        git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty()
    );
    assert!(!fx.list_text().unwrap().contains("\"h\""));
}

#[test]
fn r9_dirty_worktree_is_refused_and_no_memory_was_copied() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    fs::write(wt.join("untracked.txt"), "x").unwrap();
    let mem = wt.join(".claude/agent-memory/puck-X");
    fs::create_dir_all(&mem).unwrap();
    fs::write(mem.join("n.md"), "note\n").unwrap();
    let o = fx.puck(&["home", "delete", "h"]);
    // `puck home delete` passes `merge-core`'s predicate refusal through under
    // its own id. Since `puck-merge` revision 5 (R36, `#3641`) that id for an
    // uncommitted entry not on `main` is `branch-not-landed` with R46's entry
    // report; `worktree-dirty` is `land`'s (R19) alone.
    expect_refused(&o, 1, "branch-not-landed");
    assert!(
        err(&o).contains("  untracked absent untracked.txt"),
        "{}",
        err(&o)
    );
    assert!(!fx.root.join(".claude/agent-memory").exists());
}

#[test]
fn r9_lsof_absent_is_liveness_unknown_and_nothing_changes() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    let before = fx.snapshot();
    let path = fx.path_of(&[&fx.tools_no_lsof]);
    let o = fx.puck_in(&["home", "delete", "h"], &fx.root, &path, &[]);
    expect_refused(&o, 3, "liveness-unknown");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r9_list_lock_held_across_step_8_is_exit_4_with_a_working_recover_line() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    let tip = git(&fx.root, &["rev-parse", "worktree-h"])
        .trim()
        .to_string();
    let held = hold_lock(&fx);
    let o = fx.puck(&["home", "delete", "h"]);
    drop(held);
    expect_refused(&o, 4, "list-lock-timeout");
    assert!(!wt.exists());
    assert!(
        git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty()
    );
    let stdout = out(&o);
    assert!(stdout.contains("removed: "), "{stdout}");
    assert!(
        stdout.contains(&format!("branch: worktree-h {tip}")),
        "{stdout}"
    );
    let recover = err(&o)
        .lines()
        .find_map(|l| l.strip_prefix("recover: ").map(str::to_string))
        .unwrap_or_else(|| panic!("no recover: in {}", err(&o)));
    assert!(recover.ends_with(" home delete h"), "{recover}");
    let rerun = {
        let _g = spawn_guard();
        Command::new("/bin/sh")
            .arg("-c")
            .arg(&recover)
            .current_dir(&fx.root)
            .env_clear()
            .env("HOME", &fx.home)
            .env("PATH", fx.default_path())
            .output()
            .unwrap()
    };
    assert_eq!(code(&rerun), 0, "{}", err(&rerun));
    assert!(
        out(&rerun).contains("removed: entry only"),
        "{}",
        out(&rerun)
    );
}

// ─── R10 ─────────────────────────────────────────────────────────────────────

/// A home `h` whose `.gitignore` ignores only `puck-X/` and `puck-Y/` under
/// the memory store, so `puck-Z/` can carry a tracked, non-ignored file.
fn memory_fixture(fx: &Fx) -> PathBuf {
    fs::write(
        fx.root.join(".gitignore"),
        ".claude/worktrees/\n.claude/agent-memory/puck-X/\n.claude/agent-memory/puck-Y/\n",
    )
    .unwrap();
    git(&fx.root, &["add", ".gitignore"]);
    git(&fx.root, &["commit", "-q", "-m", "ignore two stores #1"]);
    home_h(fx)
}

fn store(root: &Path) -> PathBuf {
    root.join(".claude/agent-memory")
}

fn put(base: &Path, rel: &str, body: &str) {
    let p = base.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn delete_h(fx: &Fx) -> Output {
    fx.puck(&["home", "delete", "h"])
}

fn carried_files(dir: &Path, stem: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.retain(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(&format!("{stem}.carried-")))
    });
    v.sort();
    v
}

#[test]
fn r10_ignored_memory_is_copy_merged_never_overwritten() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    let wmem = store(&wt);
    let pmem = store(&fx.root);
    put(&wmem, "puck-X/MEMORY.md", "h\nx\n");
    put(&pmem, "puck-X/MEMORY.md", "h\ny\n");
    put(&wmem, "puck-X/t.md", "worktree text\n");
    put(&pmem, "puck-X/t.md", "primary text\n");
    put(&wmem, "puck-Y/n.md", "only here\n");
    let o = delete_h(&fx);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        fs::read_to_string(pmem.join("puck-X/MEMORY.md")).unwrap(),
        "h\ny\n\nx\n"
    );
    assert_eq!(
        fs::read_to_string(pmem.join("puck-X/t.md")).unwrap(),
        "primary text\n"
    );
    let sidecars = carried_files(&pmem.join("puck-X"), "t");
    assert_eq!(sidecars.len(), 1, "{sidecars:?}");
    assert_eq!(fs::read_to_string(&sidecars[0]).unwrap(), "worktree text\n");
    assert!(sidecars[0].to_string_lossy().ends_with(".md"));
    assert_eq!(
        fs::read_to_string(pmem.join("puck-Y/n.md")).unwrap(),
        "only here\n"
    );
    let line = out(&o)
        .lines()
        .find(|l| l.starts_with("memory: "))
        .unwrap()
        .to_string();
    assert_eq!(
        line,
        "memory: 1 copied, 1 merged, 1 conflicts",
        "{}",
        out(&o)
    );
}

#[test]
fn r10_sidecar_is_uniquified_and_an_identical_one_is_skipped() {
    // A different sidecar already present: the new one gets a -2 suffix.
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/t.md", "worktree text\n");
    put(&store(&fx.root), "puck-X/t.md", "primary text\n");
    let first = delete_h(&fx);
    assert_eq!(code(&first), 0, "{}", err(&first));
    let pmem = store(&fx.root).join("puck-X");
    let one = carried_files(&pmem, "t");
    assert_eq!(one.len(), 1);
    let name = one[0].file_name().unwrap().to_string_lossy().into_owned();

    // Same worktree name recreated with other bytes: `-2`.
    let wt = fx.add_wt("h");
    fx.write_list(&["h"]);
    put(&store(&wt), "puck-X/t.md", "second text\n");
    let o = delete_h(&fx);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let two = carried_files(&pmem, "t");
    assert_eq!(two.len(), 2, "{two:?}");
    let second = two
        .iter()
        .find(|p| p.file_name().unwrap().to_string_lossy() != name)
        .unwrap();
    assert!(second.to_string_lossy().contains("-2"), "{second:?}");
    assert_eq!(fs::read_to_string(second).unwrap(), "second text\n");

    // The first bytes again: an identical sidecar exists, so nothing is written.
    let wt = fx.add_wt("h");
    fx.write_list(&["h"]);
    put(&store(&wt), "puck-X/t.md", "worktree text\n");
    let o = delete_h(&fx);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(carried_files(&pmem, "t").len(), 2, "no third sidecar");
}

#[test]
fn r10_tracked_files_travel_through_git_and_are_not_copied() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    // Tracked, not ignored.
    put(&store(&wt), "puck-Z/k.md", "tracked in the worktree\n");
    // Tracked AND matching an ignore pattern (added with -f).
    put(&store(&wt), "puck-X/forced.md", "forced\n");
    git(
        &wt,
        &[
            "add",
            "-f",
            ".claude/agent-memory/puck-Z/k.md",
            ".claude/agent-memory/puck-X/forced.md",
        ],
    );
    git(&wt, &["commit", "-q", "-m", "memory #1"]);
    git(&fx.root, &["merge", "-q", "--ff-only", "worktree-h"]);
    // The primary's copy then differs (an uncommitted edit).
    put(&store(&fx.root), "puck-Z/k.md", "primary edit\n");
    put(&store(&fx.root), "puck-X/forced.md", "primary edit\n");
    let o = delete_h(&fx);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let pmem = store(&fx.root);
    assert_eq!(
        fs::read_to_string(pmem.join("puck-Z/k.md")).unwrap(),
        "primary edit\n"
    );
    assert_eq!(
        fs::read_to_string(pmem.join("puck-X/forced.md")).unwrap(),
        "primary edit\n"
    );
    assert!(carried_files(&pmem.join("puck-Z"), "k").is_empty());
    assert!(carried_files(&pmem.join("puck-X"), "forced").is_empty());
}

#[test]
fn r10_a_symlink_is_skipped_and_named() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    fs::create_dir_all(store(&wt).join("puck-X")).unwrap();
    symlink("/etc/hosts", store(&wt).join("puck-X/link")).unwrap();
    let o = delete_h(&fx);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let line = out(&o)
        .lines()
        .find(|l| l.starts_with("memory: skipped symlink "))
        .unwrap_or_else(|| panic!("no skipped-symlink line in {}", out(&o)))
        .to_string();
    assert!(line.ends_with("puck-X/link"), "{line}");
    assert!(!store(&fx.root).join("puck-X/link").exists());
}

#[test]
fn r10_read_only_store_is_exit_3_when_nothing_was_written() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/n.md", "note\n");
    fs::create_dir_all(store(&fx.root)).unwrap();
    fs::set_permissions(store(&fx.root), fs::Permissions::from_mode(0o555)).unwrap();
    let before = fx.snapshot();
    let o = delete_h(&fx);
    fs::set_permissions(store(&fx.root), fs::Permissions::from_mode(0o755)).unwrap();
    expect_refused(&o, 3, "memory-harvest-failed");
    assert_eq!(fx.snapshot(), before);
    assert!(wt.exists());
}

#[test]
fn r10_read_only_after_one_write_is_exit_4_naming_the_written_file() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/a.md", "first\n");
    put(&store(&wt), "puck-Y/b.md", "second\n");
    fs::create_dir_all(store(&fx.root).join("puck-X")).unwrap();
    fs::create_dir_all(store(&fx.root).join("puck-Y")).unwrap();
    fs::set_permissions(
        store(&fx.root).join("puck-Y"),
        fs::Permissions::from_mode(0o555),
    )
    .unwrap();
    let before = fx.snapshot();
    let o = delete_h(&fx);
    fs::set_permissions(
        store(&fx.root).join("puck-Y"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    expect_refused(&o, 4, "memory-harvest-failed");
    assert!(err(&o).contains("puck-X/a.md"), "{}", err(&o));
    assert!(store(&fx.root).join("puck-X/a.md").exists());
    assert_eq!(fx.snapshot(), before);
    assert!(wt.exists());
}

// ─── Warden's review of #3902 ────────────────────────────────────────────────

fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only tests that the PID exists.
    unsafe { libc::kill(i32::try_from(pid).unwrap(), 0) == 0 }
}

/// CRITICAL: the guards located the worktree by path while merge-core's
/// predicate and execute locate it by BRANCH, so a home moved with
/// `git worktree move` was deleted with a live session inside it.
#[test]
fn r8_a_home_moved_elsewhere_is_refused_and_nothing_is_touched() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    let moved = fx.base.join("moved");
    git(
        &fx.root,
        &[
            "worktree",
            "move",
            ".claude/worktrees/h",
            moved.to_str().unwrap(),
        ],
    );
    let note = moved.join(".claude/agent-memory/puck-X/n.md");
    fs::create_dir_all(note.parent().unwrap()).unwrap();
    fs::write(&note, "precious\n").unwrap();
    let sleeper = Proc::sleeper(&moved);
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    let still_alive = alive(sleeper.pid());
    expect_refused(&o, 1, "worktree-head-mismatch");
    assert!(still_alive, "the session inside the moved tree was killed");
    assert_eq!(fx.snapshot(), before);
    assert_eq!(fs::read(&note).unwrap(), b"precious\n");
    assert!(moved.exists());
    assert!(
        !git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty()
    );
}

#[test]
fn r7_an_unreadable_ref_store_is_exit_3_not_a_free_name() {
    let fx = Fx::new();
    fx.seed_exclude();
    fs::write(fx.root.join(".git/packed-refs"), "not a packed-refs file\n").unwrap();
    let o = fx.puck(&["home", "create", "ghost"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(fx.list_text().is_none());
    assert!(!fx.log.exists());
}

#[test]
fn r7_an_unreadable_worktree_registry_is_exit_3_not_a_free_name() {
    let fx = Fx::new();
    fx.seed_exclude();
    // libgit2 reads a missing or non-directory registry as empty, so the
    // read has to fail for real: a directory nobody may list.
    let registry = fx.root.join(".git/worktrees");
    fs::create_dir_all(&registry).unwrap();
    fs::set_permissions(&registry, fs::Permissions::from_mode(0o000)).unwrap();
    let o = fx.puck(&["home", "create", "ghost"]);
    fs::set_permissions(&registry, fs::Permissions::from_mode(0o755)).unwrap();
    expect_refused(&o, 3, "operational-failure");
    assert!(fx.list_text().is_none());
    assert!(!fx.log.exists());
}

#[test]
fn r2_an_exit_4_keeps_the_exclude_line_so_the_primary_is_not_left_dirty() {
    let fx = Fx::new();
    fx.write_list(&["h"]);
    fx.add_wt("h");
    let held = hold_lock(&fx);
    let o = fx.puck(&["home", "delete", "h"]);
    drop(held);
    expect_refused(&o, 4, "list-lock-timeout");
    let text = String::from_utf8(fx.exclude_bytes()).unwrap();
    assert!(text.contains("/.home-worktrees.toml"), "{text:?}");
}

#[test]
fn r10_a_symlinked_source_root_is_skipped_and_listed_not_followed() {
    let fx = Fx::new();
    fs::write(
        fx.root.join(".gitignore"),
        ".claude/worktrees/\n.claude/agent-memory\n",
    )
    .unwrap();
    git(&fx.root, &["add", ".gitignore"]);
    git(&fx.root, &["commit", "-q", "-m", "ignore the store #1"]);
    let wt = home_h(&fx);
    let elsewhere = fx.base.join("elsewhere");
    put(&elsewhere, "puck-X/s.md", "outside\n");
    fs::create_dir_all(wt.join(".claude")).unwrap();
    symlink(&elsewhere, wt.join(".claude/agent-memory")).unwrap();
    let o = fx.puck(&["home", "delete", "h"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        !store(&fx.root).join("puck-X/s.md").exists(),
        "followed the link"
    );
    assert!(
        out(&o)
            .lines()
            .any(|l| l == "memory: skipped symlink .claude/agent-memory"),
        "{}",
        out(&o)
    );
    assert!(
        elsewhere.join("puck-X/s.md").exists(),
        "the delete followed the link"
    );
}

/// A destination-side link blocks a file the harvest decided to carry. The
/// prune would then destroy that file with exit 0, so the harvest refuses
/// before step (5) instead of skipping (lead decision, #3902 activity 7308).
fn assert_harvest_refused_and_source_intact(
    fx: &Fx,
    wt: &Path,
    o: &Output,
    exit: i32,
    rel: &str,
    body: &str,
) {
    expect_refused(o, exit, "memory-harvest-failed");
    assert_eq!(fs::read_to_string(store(wt).join(rel)).unwrap(), body);
    assert!(wt.exists(), "the worktree was removed");
    assert!(
        !git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty(),
        "the branch was deleted"
    );
}

#[test]
fn r10_a_symlinked_destination_directory_refuses_the_harvest_and_keeps_the_source() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/a.md", "carried\n");
    let outside = fx.base.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(store(&fx.root)).unwrap();
    symlink(&outside, store(&fx.root).join("puck-X")).unwrap();
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    assert_harvest_refused_and_source_intact(&fx, &wt, &o, 3, "puck-X/a.md", "carried\n");
    assert!(!outside.join("a.md").exists(), "wrote through the link");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r10_a_symlinked_primary_store_refuses_the_harvest_and_keeps_the_source() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/a.md", "carried\n");
    let outside = fx.base.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(fx.root.join(".claude")).unwrap();
    symlink(&outside, store(&fx.root)).unwrap();
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    assert_harvest_refused_and_source_intact(&fx, &wt, &o, 3, "puck-X/a.md", "carried\n");
    assert!(!outside.join("puck-X").exists(), "wrote through the link");
    assert_eq!(fx.snapshot(), before);
}

#[test]
fn r10_a_link_after_a_write_is_exit_4_naming_what_was_written() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/a.md", "first\n");
    put(&store(&wt), "puck-Y/b.md", "second\n");
    let outside = fx.base.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(store(&fx.root)).unwrap();
    symlink(&outside, store(&fx.root).join("puck-Y")).unwrap();
    let o = fx.puck(&["home", "delete", "h"]);
    assert_harvest_refused_and_source_intact(&fx, &wt, &o, 4, "puck-Y/b.md", "second\n");
    assert!(err(&o).contains("puck-X/a.md"), "{}", err(&o));
    assert!(!outside.join("b.md").exists());
}

/// Runs `puck home delete h` under a 20 s ceiling. A read of a FIFO in the
/// store blocks forever, and a hang is the failure under test.
fn delete_h_bounded(fx: &Fx) -> Output {
    let mut cmd = fx.command(
        &["home", "delete", "h"],
        &fx.root.clone(),
        &fx.default_path(),
    );
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = {
        let _g = spawn_guard();
        cmd.spawn().unwrap()
    };
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(20) {
            drop(child.kill());
            drop(child.wait());
            panic!("`puck home delete h` did not exit within 20s: it blocked on the FIFO");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

/// puck-home R10 (rev 5; carry spec R30) — an ignored FIFO in the worktree's
/// store: exit 3 `operational-failure` naming it on its first line (carry
/// spec R30, amended 2026-10-22), nothing written (not even
/// the copyable note beside it), and the worktree and branch intact. This is a
/// behaviour change: revision 4's walk skipped the FIFO without a word.
#[test]
fn r10_a_fifo_in_the_store_is_exit_3_operational_failure_naming_it_and_nothing_is_written() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/n.md", "note\n");
    let fifo = store(&wt).join("puck-X/p");
    let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success(), "inconclusive: mkfifo failed");
    let before = fx.snapshot();
    let o = delete_h_bounded(&fx);
    expect_refused(&o, 3, "operational-failure");
    assert!(
        first_line(&o).contains(".claude/agent-memory/puck-X/p"),
        "the refusal's first line must name the entry by its worktree-relative path: {}",
        err(&o)
    );
    assert!(
        !store(&fx.root).join("puck-X/n.md").exists(),
        "the note was carried although the population was refused"
    );
    assert!(wt.exists(), "the worktree was removed");
    assert!(
        !git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty(),
        "the branch was deleted"
    );
    assert_eq!(fx.snapshot(), before);
}

/// Two worktrees on one branch: merge-core's `locate` returns the first
/// existing one by name, so the guard must see every holder, not just the
/// one at the target.
#[test]
fn r8_a_second_worktree_on_the_branch_is_refused_and_untouched() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    let other = fx.base.join("a");
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-f",
            other.to_str().unwrap(),
            "worktree-h",
        ],
    );
    let note = other.join(".claude/agent-memory/puck-X/n.md");
    fs::create_dir_all(note.parent().unwrap()).unwrap();
    fs::write(&note, "precious\n").unwrap();
    let sleeper = Proc::sleeper(&other);
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    let still_alive = alive(sleeper.pid());
    expect_refused(&o, 1, "worktree-head-mismatch");
    assert!(
        first_line(&o).contains(&other.display().to_string()),
        "{}",
        first_line(&o)
    );
    assert!(still_alive, "the session in the second worktree was killed");
    assert_eq!(fx.snapshot(), before);
    assert_eq!(fs::read(&note).unwrap(), b"precious\n");
    assert!(other.exists());
}

/// A symlink left at the target path points canonicalisation at the moved
/// tree, so the path guard would call the moved tree "the target".
#[test]
fn r8_a_symlink_at_the_target_path_is_refused_and_nothing_is_touched() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    let moved = fx.base.join("moved");
    git(
        &fx.root,
        &[
            "worktree",
            "move",
            ".claude/worktrees/h",
            moved.to_str().unwrap(),
        ],
    );
    symlink(&moved, &wt).unwrap();
    let note = moved.join(".claude/agent-memory/puck-X/n.md");
    fs::create_dir_all(note.parent().unwrap()).unwrap();
    fs::write(&note, "precious\n").unwrap();
    let sleeper = Proc::sleeper(&moved);
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    let still_alive = alive(sleeper.pid());
    expect_refused(&o, 1, "worktree-head-mismatch");
    assert!(still_alive, "the session in the moved tree was killed");
    assert_eq!(fx.snapshot(), before);
    assert_eq!(fs::read(&note).unwrap(), b"precious\n");
    assert!(moved.exists());
    assert!(fs::symlink_metadata(&wt).unwrap().file_type().is_symlink());
}

#[test]
fn r8_a_second_worktree_beside_a_registration_whose_directory_is_gone_is_refused() {
    let fx = Fx::new();
    let wt = home_h(&fx);
    fs::remove_dir_all(&wt).unwrap();
    let other = fx.base.join("z");
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-f",
            other.to_str().unwrap(),
            "worktree-h",
        ],
    );
    let note = other.join(".claude/agent-memory/puck-X/n.md");
    fs::create_dir_all(note.parent().unwrap()).unwrap();
    fs::write(&note, "precious\n").unwrap();
    let sleeper = Proc::sleeper(&other);
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    let still_alive = alive(sleeper.pid());
    expect_refused(&o, 1, "worktree-head-mismatch");
    assert!(still_alive, "the session in the second worktree was killed");
    assert_eq!(fx.snapshot(), before);
    assert_eq!(fs::read(&note).unwrap(), b"precious\n");
    assert!(other.exists());
}

// ─── R15 (rev 4, #4088) ──────────────────────────────────────────────────────

/// Restores a mode on drop, so a failing assertion cannot leave a directory
/// that `TempDir`'s cleanup cannot remove.
struct Mode(PathBuf, u32);

impl Mode {
    fn set(path: &Path, from: u32, to: u32) -> Self {
        fs::set_permissions(path, fs::Permissions::from_mode(to)).unwrap();
        Self(path.to_path_buf(), from)
    }
}

impl Drop for Mode {
    fn drop(&mut self) {
        drop(fs::set_permissions(
            &self.0,
            fs::Permissions::from_mode(self.1),
        ));
    }
}

/// Every regular file under `dir`, relative path to bytes.
fn dump_dir(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(base, &path, into);
            } else if kind.is_file() {
                into.insert(
                    path.strip_prefix(base).unwrap().display().to_string(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut into = BTreeMap::new();
    walk(dir, dir, &mut into);
    into
}

/// Everything R15's first criterion says must be byte-identical.
fn tree_state(fx: &Fx, wt: &Path, name: &str) -> BTreeMap<&'static str, String> {
    let mut m = BTreeMap::new();
    m.insert("status", git(wt, &["status", "--porcelain"]));
    m.insert("head", git(wt, &["rev-parse", "HEAD"]));
    m.insert("symbolic", git(wt, &["symbolic-ref", "HEAD"]));
    m.insert(
        "tip",
        git(&fx.root, &["rev-parse", &format!("worktree-{name}")]),
    );
    m.insert("files", format!("{:?}", dump_dir(wt)));
    m.insert(
        "registration",
        format!("{:?}", dump_dir(&fx.root.join(".git/worktrees").join(name))),
    );
    m
}

#[test]
fn r15_a_dirty_unlanded_locked_live_home_is_adopted_and_left_byte_identical() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let wt = fx.add_wt("feat-x");
    fs::write(wt.join("unlanded.txt"), "not on main\n").unwrap();
    git(&wt, &["add", "unlanded.txt"]);
    git(&wt, &["commit", "-q", "-m", "unlanded #1"]);
    fs::write(wt.join("README"), "modified, uncommitted\n").unwrap();
    fs::write(wt.join("untracked.txt"), "untracked\n").unwrap();
    let sleeper = Proc::sleeper(&wt);
    let reason = format!("claude session feat-x (pid {} start x)", sleeper.pid());
    git(
        &fx.root,
        &[
            "worktree",
            "lock",
            "--reason",
            &reason,
            ".claude/worktrees/feat-x",
        ],
    );
    // A baseline taken after one `status`, which refreshes the index.
    git(&wt, &["status", "--porcelain"]);
    let before = tree_state(&fx, &wt, "feat-x");
    assert!(
        before["status"].contains("untracked.txt") && before["status"].contains(" M README"),
        "fixture must be dirty: {}",
        before["status"]
    );
    let o = fx.puck(&["home", "adopt", "feat-x"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), format!("adopted: {}\n", wt.display()));
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\", \"feat-x\"]\n");
    assert!(!fx.log.exists(), "adopt launched something");
    assert_eq!(tree_state(&fx, &wt, "feat-x"), before);
    // The lock reason is inside the registration dump above; name it too.
    let locked = fs::read_to_string(fx.root.join(".git/worktrees/feat-x/locked")).unwrap();
    assert!(locked.starts_with(&reason), "{locked:?}");
}

fn expect_not_adopted(fx: &Fx, o: &Output, exit: i32, id: &str, list_before: &Option<String>) {
    expect_refused(o, exit, id);
    assert_eq!(&fx.list_text(), list_before, "the list moved");
    assert!(!fx.log.exists());
}

#[test]
fn r15_nothing_at_all_is_not_a_worktree() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let before = fx.list_text();
    let o = fx.puck(&["home", "adopt", "nope"]);
    expect_not_adopted(&fx, &o, 1, "not-a-worktree", &before);
    assert!(
        first_line(&o).contains("nope (nothing"),
        "{}",
        first_line(&o)
    );
}

#[test]
fn r15_a_branch_alone_is_not_a_worktree_and_create_still_refuses_it() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    git(&fx.root, &["branch", "worktree-ghost"]);
    let before = fx.list_text();
    let o = fx.puck(&["home", "adopt", "ghost"]);
    expect_not_adopted(&fx, &o, 1, "not-a-worktree", &before);
    assert!(
        first_line(&o).contains("branch worktree-ghost"),
        "{}",
        first_line(&o)
    );
    let o = fx.puck(&["home", "create", "ghost"]);
    expect_refused(&o, 1, "name-taken");
}

#[test]
fn r15_a_registration_whose_directory_was_removed_is_not_a_worktree() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let wt = fx.add_wt("gone");
    fs::remove_dir_all(&wt).unwrap();
    let before = fx.list_text();
    let git_before = fx.snapshot();
    let o = fx.puck(&["home", "adopt", "gone"]);
    expect_not_adopted(&fx, &o, 1, "not-a-worktree", &before);
    let line = first_line(&o);
    assert!(line.contains("registration gone"), "{line}");
    assert!(line.contains(&wt.display().to_string()), "{line}");
    // The R3 lock file under `.git/<plugin>/` is created by design; the
    // refs, registrations and locks are what must not move
    // (`r8_entry_only_delete_touches_nothing_under_git` is the precedent).
    assert_eq!(fx.snapshot(), git_before);
}

/// Something stands at the target that is not this home's worktree.
fn head_mismatch_case(setup: impl FnOnce(&Fx)) {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    setup(&fx);
    let before = fx.list_text();
    let o = fx.puck(&["home", "adopt", "feat-x"]);
    expect_not_adopted(&fx, &o, 1, "worktree-head-mismatch", &before);
}

#[test]
fn r15_a_directory_that_is_not_a_registered_worktree_is_a_head_mismatch() {
    head_mismatch_case(|fx| fs::create_dir_all(fx.wt("feat-x")).unwrap());
}

#[test]
fn r15_a_regular_file_at_the_target_is_a_head_mismatch() {
    head_mismatch_case(|fx| {
        fs::create_dir_all(fx.root.join(".claude/worktrees")).unwrap();
        fs::write(fx.wt("feat-x"), "not a directory\n").unwrap();
    });
}

#[test]
fn r15_a_worktree_at_the_target_on_another_branch_is_a_head_mismatch() {
    head_mismatch_case(|fx| {
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "other",
                ".claude/worktrees/feat-x",
            ],
        );
    });
}

#[test]
fn r15_a_symlink_to_a_worktree_elsewhere_is_a_head_mismatch() {
    head_mismatch_case(|fx| {
        let elsewhere = fx.base.join("elsewhere");
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "worktree-feat-x",
                elsewhere.to_str().unwrap(),
            ],
        );
        fs::create_dir_all(fx.root.join(".claude/worktrees")).unwrap();
        symlink(&elsewhere, fx.wt("feat-x")).unwrap();
    });
}

/// Warden L3: the link's target holds no `worktree-feat-x`, so only the
/// symlink fact can refuse it.
#[test]
fn r15_a_symlink_to_a_plain_directory_is_a_head_mismatch() {
    head_mismatch_case(|fx| {
        let plain = fx.base.join("plain");
        fs::create_dir_all(&plain).unwrap();
        fs::create_dir_all(fx.root.join(".claude/worktrees")).unwrap();
        symlink(&plain, fx.wt("feat-x")).unwrap();
    });
}

#[test]
fn r15_a_symlink_to_a_worktree_on_another_branch_is_a_head_mismatch() {
    head_mismatch_case(|fx| {
        let elsewhere = fx.base.join("elsewhere");
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "other",
                elsewhere.to_str().unwrap(),
            ],
        );
        fs::create_dir_all(fx.root.join(".claude/worktrees")).unwrap();
        symlink(&elsewhere, fx.wt("feat-x")).unwrap();
    });
}

#[test]
fn r15_the_branch_held_at_a_second_worktree_outside_is_a_head_mismatch() {
    head_mismatch_case(|fx| {
        fx.add_wt("feat-x");
        let outside = fx.base.join("outside");
        git(
            &fx.root,
            &[
                "worktree",
                "add",
                "-q",
                "-f",
                outside.to_str().unwrap(),
                "worktree-feat-x",
            ],
        );
    });
}

#[test]
fn r15_agent_shape_boundary_agent_abcdef_refused_agent_abcde_adopted() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    fx.add_wt("agent-abcdef");
    fx.add_wt("agent-abcde");
    let before = fx.list_text();
    let o = fx.puck(&["home", "adopt", "agent-abcdef"]);
    expect_not_adopted(&fx, &o, 1, "agent-task-worktree", &before);
    assert!(
        first_line(&o).starts_with("agent-task-worktree: agent-abcdef"),
        "{}",
        first_line(&o)
    );
    let o = fx.puck(&["home", "adopt", "agent-abcde"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        fx.list_text().unwrap(),
        "homes = [\"a\", \"agent-abcde\"]\n"
    );
}

#[test]
fn r15_an_already_listed_name_is_name_taken_and_nothing_is_written() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["feat-x"]);
    fx.add_wt("feat-x");
    let before = fx.list_text();
    let o = fx.puck(&["home", "adopt", "feat-x"]);
    expect_not_adopted(&fx, &o, 1, "name-taken", &before);
    assert_eq!(first_line(&o), "name-taken: feat-x (listed)");
}

#[test]
fn r15_an_invalid_name_is_exit_2() {
    let fx = Fx::new();
    fx.seed_exclude();
    for name in ["Feat-x", "main"] {
        let o = fx.puck(&["home", "adopt", name]);
        expect_refused(&o, 2, "name-invalid");
    }
    assert!(fx.list_text().is_none());
}

#[test]
fn r15_the_list_is_read_under_the_lock_not_before_it() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    fx.add_wt("feat-x");
    let held = hold_lock(&fx);
    let mut cmd = fx.command(&["home", "adopt", "feat-x"], &fx.root, &fx.default_path());
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = {
        let _g = spawn_guard();
        cmd.spawn().unwrap()
    };
    // adopt is now in acquire's poll with ~3.8 s of its 5 s left; a read taken
    // before the lock has already happened and saw ["a"].
    std::thread::sleep(Duration::from_millis(1200));
    fx.write_list(&["a", "c"]);
    drop(held);
    let o = child.wait_with_output().unwrap();
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        fx.list_text().unwrap(),
        "homes = [\"a\", \"c\", \"feat-x\"]\n"
    );
}

#[test]
fn r15_a_fresh_repo_gets_the_exclude_line_once() {
    let fx = Fx::new();
    fx.add_wt("feat-x");
    let o = fx.puck(&["home", "adopt", "feat-x"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = String::from_utf8(fx.exclude_bytes()).unwrap();
    assert_eq!(text.matches("/.home-worktrees.toml").count(), 1, "{text:?}");
    assert_eq!(fx.list_text().unwrap(), "homes = [\"feat-x\"]\n");
}

#[test]
fn r15_a_held_lock_times_out_with_the_list_unchanged() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    fx.add_wt("feat-x");
    let held = hold_lock(&fx);
    let o = fx.puck(&["home", "adopt", "feat-x"]);
    drop(held);
    expect_refused(&o, 3, "list-lock-timeout");
    assert_eq!(fx.list_text().unwrap(), "homes = [\"a\"]\n");
}

#[test]
fn r15_a_read_only_directory_is_list_write_failed_and_the_list_is_intact() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    fx.add_wt("feat-x");
    let before = fx.list_text();
    let o = {
        let _ro = Mode::set(&fx.root, 0o755, 0o555);
        fx.puck(&["home", "adopt", "feat-x"])
    };
    expect_not_adopted(&fx, &o, 3, "list-write-failed", &before);
}

/// Read-error fixtures: there is NO `feat-x` worktree, directory or branch, so a
/// build that tests NotFound before the reads reports `not-a-worktree`.
fn read_error_case(id: &str, context: &str, setup: impl FnOnce(&Fx) -> Vec<Mode>) {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let before = fx.list_text();
    let restore = setup(&fx);
    let o = fx.puck(&["home", "adopt", "feat-x"]);
    drop(restore);
    expect_not_adopted(&fx, &o, 3, id, &before);
    assert!(
        first_line(&o).contains(context),
        "want {context:?} in {}",
        first_line(&o)
    );
}

#[test]
fn r15_a_corrupt_ref_store_is_operational_failure_not_nothing_to_adopt() {
    read_error_case("operational-failure", "reading the branch", |fx| {
        fs::write(fx.root.join(".git/packed-refs"), "not a packed-refs file\n").unwrap();
        Vec::new()
    });
}

#[test]
fn r15_an_unlistable_worktree_registry_is_operational_failure() {
    read_error_case(
        "operational-failure",
        "enumerating linked worktrees",
        |fx| {
            let registry = fx.root.join(".git/worktrees");
            fs::create_dir_all(&registry).unwrap();
            vec![Mode::set(&registry, 0o755, 0o000)]
        },
    );
}

#[test]
fn r15_a_registration_libgit2_drops_is_worktree_registration_unlisted() {
    read_error_case(
        "worktree-registration-unlisted",
        "worktree-registration-unlisted",
        |fx| {
            fx.add_wt("z");
            vec![Mode::set(&fx.root.join(".git/worktrees/z"), 0o755, 0o600)]
        },
    );
}

/// §9's state: a sibling worktree whose `.git` file is gone.
fn sibling_without_dot_git(fx: &Fx) {
    let sib = fx.base.join("sib");
    git(
        &fx.root,
        &["worktree", "add", "-q", "-b", "sib", sib.to_str().unwrap()],
    );
    fs::remove_file(sib.join(".git")).unwrap();
}

#[test]
fn r15_a_sibling_worktree_without_dot_git_is_operational_failure() {
    read_error_case(
        "operational-failure",
        "opening a worktree to read its HEAD",
        |fx| {
            sibling_without_dot_git(fx);
            Vec::new()
        },
    );
}

/// Warden M1(i): a read error wins "whatever lstat returned" (spec N1), so a
/// symlink or a regular file at the target must not skip the registry read.
#[test]
fn r15_a_symlink_target_with_an_unlistable_registry_is_exit_3_not_a_mismatch() {
    read_error_case(
        "operational-failure",
        "enumerating linked worktrees",
        |fx| {
            let plain = fx.base.join("plain");
            fs::create_dir_all(&plain).unwrap();
            fs::create_dir_all(fx.root.join(".claude/worktrees")).unwrap();
            symlink(&plain, fx.wt("feat-x")).unwrap();
            let registry = fx.root.join(".git/worktrees");
            fs::create_dir_all(&registry).unwrap();
            vec![Mode::set(&registry, 0o755, 0o000)]
        },
    );
}

#[test]
fn r15_a_regular_file_target_with_an_unlistable_registry_is_exit_3_not_a_mismatch() {
    read_error_case(
        "operational-failure",
        "enumerating linked worktrees",
        |fx| {
            fs::create_dir_all(fx.root.join(".claude/worktrees")).unwrap();
            fs::write(fx.wt("feat-x"), "not a directory\n").unwrap();
            let registry = fx.root.join(".git/worktrees");
            fs::create_dir_all(&registry).unwrap();
            vec![Mode::set(&registry, 0o755, 0o000)]
        },
    );
}

/// Warden M1(ii): a holder found at an early sibling must not end the scan; a
/// later sibling's read error outranks it.
#[test]
fn r15_a_holder_at_an_early_sibling_does_not_hide_a_later_siblings_read_error() {
    read_error_case(
        "operational-failure",
        "opening a worktree to read its HEAD",
        |fx| {
            // Registrations sort: `outside` (holds the branch) before `sib`.
            fx.add_wt("feat-x");
            let outside = fx.base.join("outside");
            git(
                &fx.root,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "-f",
                    outside.to_str().unwrap(),
                    "worktree-feat-x",
                ],
            );
            sibling_without_dot_git(fx);
            Vec::new()
        },
    );
}

/// Warden M1(iii): the target's own HEAD read.
#[test]
fn r15_a_registered_target_with_an_unreadable_head_is_exit_3() {
    read_error_case("operational-failure", "HEAD", |fx| {
        fx.add_wt("feat-x");
        let head = fx.root.join(".git/worktrees/feat-x/HEAD");
        vec![Mode::set(&head, 0o644, 0o000)]
    });
}

/// Warden M1(iii): a non-NotFound `lstat` error on the target.
#[test]
fn r15_an_unstattable_target_is_exit_3_not_nothing_to_adopt() {
    read_error_case("operational-failure", "feat-x", |fx| {
        let dir = fx.root.join(".claude/worktrees");
        fs::create_dir_all(&dir).unwrap();
        vec![Mode::set(&dir, 0o755, 0o000)]
    });
}

/// Warden L4: `delete` shares the identity function, so a later sibling's read
/// error now outranks a holder found earlier (exit 3; it was exit 1).
#[test]
fn r8_a_holder_at_an_early_sibling_does_not_hide_a_later_siblings_read_error() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    let outside = fx.base.join("a");
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-f",
            outside.to_str().unwrap(),
            "worktree-h",
        ],
    );
    sibling_without_dot_git(&fx);
    let before = fx.snapshot();
    let o = fx.puck(&["home", "delete", "h"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(
        first_line(&o).contains("opening a worktree to read its HEAD"),
        "{}",
        first_line(&o)
    );
    assert_eq!(fx.snapshot(), before);
}

// ─── R11 ─────────────────────────────────────────────────────────────────────

#[test]
fn r11_check_reports_stale_unlisted_and_collapsed_agent_worktrees_in_order() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let b = fx.add_wt("b");
    fx.add_wt("agent-abc12345");
    fx.add_wt("agent-def67890");
    let list_before = fx.list_text();
    let exclude_before = fx.exclude_bytes();
    let worktrees_before = git(&fx.root, &["worktree", "list", "--porcelain"]);
    let puck = fx.puck_exe();
    let o = fx.puck(&["home", "check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        out(&o),
        format!(
            "stale: a listed, no worktree\nunlisted: {} (adopt with: {puck} home adopt b)\nunlisted: 2 agent worktrees\n",
            b.display()
        )
    );
    assert_eq!(fx.list_text(), list_before);
    assert_eq!(fx.exclude_bytes(), exclude_before);
    assert_eq!(
        git(&fx.root, &["worktree", "list", "--porcelain"]),
        worktrees_before
    );
}

#[test]
fn r11_nothing_stale_prints_nothing() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["h"]);
    fx.add_wt("h");
    let o = fx.puck(&["home", "check"]);
    assert_eq!(
        (code(&o), out(&o), err(&o)),
        (0, String::new(), String::new())
    );
}

#[test]
fn r11_the_adopt_hint_is_a_command_that_works_and_the_menu_report_carries_it() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let b = fx.add_wt("b");
    fx.add_wt("agent-abc12345");
    fx.add_wt("agent-def67890");
    let puck = fx.puck_exe();
    let hint = format!(
        "unlisted: {} (adopt with: {puck} home adopt b)",
        b.display()
    );
    let o = fx.puck(&["home", "check"]);
    let text = out(&o);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.get(1), Some(&hint.as_str()), "{text}");
    assert_eq!(lines.get(2), Some(&"unlisted: 2 agent worktrees"), "{text}");
    // The menu's pre-picker report (stderr, R4's not-a-tty tail) carries it.
    let menu = fx.puck(&["home"]);
    expect_refused(&menu, 2, "not-a-tty");
    assert!(err(&menu).lines().any(|l| l == hint), "{}", err(&menu));
    // Run the parenthesised command exactly as printed.
    let command = hint
        .split_once("(adopt with: ")
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .unwrap();
    let words: Vec<&str> = command.split_whitespace().collect();
    assert_eq!(words.first(), Some(&puck.as_str()));
    let o = fx.puck(&words[1..]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let after = out(&fx.puck(&["home", "check"]));
    assert_eq!(
        after,
        "stale: a listed, no worktree\nunlisted: 2 agent worktrees\n"
    );
    assert!(!after.lines().any(|l| l.contains("worktrees/b")), "{after}");
}

#[test]
fn r11_an_unadoptable_tree_names_its_refusal_not_a_command() {
    let fx = Fx::new();
    fx.seed_exclude();
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "worktree-Foo_x",
            ".claude/worktrees/Foo_x",
        ],
    );
    git(
        &fx.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "other",
            ".claude/worktrees/h",
        ],
    );
    let list_before = fx.list_text();
    let exclude_before = fx.exclude_bytes();
    let worktrees_before = git(&fx.root, &["worktree", "list", "--porcelain"]);
    let o = fx.puck(&["home", "check"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let dir = fx.root.join(".claude/worktrees");
    assert_eq!(
        out(&o),
        format!(
            "unlisted: {0}/Foo_x (not adoptable: name-invalid)\nunlisted: {0}/h (not adoptable: worktree-head-mismatch)\n",
            dir.display()
        )
    );
    assert!(!out(&o).contains("adopt with:"));
    assert_eq!(fx.list_text(), list_before);
    assert_eq!(fx.exclude_bytes(), exclude_before);
    assert_eq!(
        git(&fx.root, &["worktree", "list", "--porcelain"]),
        worktrees_before
    );
}

/// N2's fixture: listed `a` with no directory, unlisted `b` on `worktree-b`,
/// and a sibling outside `.claude/worktrees/` whose `.git` file is gone.
fn n2_fixture() -> (Fx, String) {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["a"]);
    let b = fx.add_wt("b");
    sibling_without_dot_git(&fx);
    let lines = format!(
        "stale: a listed, no worktree\nunlisted: {} (not adoptable: operational-failure)\n",
        b.display()
    );
    (fx, lines)
}

#[test]
fn r11_a_per_tree_read_error_is_that_trees_line_and_check_still_exits_0() {
    let (fx, lines) = n2_fixture();
    let o = fx.puck(&["home", "check"]);
    assert_eq!((code(&o), out(&o)), (0, lines.clone()), "{}", err(&o));
    // The line predicted the verb.
    let o = fx.puck(&["home", "adopt", "b"]);
    expect_refused(&o, 3, "operational-failure");
    // The menu's report survives the same state (the not-a-tty form).
    let o = fx.puck(&["home"]);
    expect_refused(&o, 2, "not-a-tty");
    assert!(err(&o).contains(&lines), "{}", err(&o));
}

#[test]
fn r11_the_menu_report_with_a_per_tree_read_error_reaches_the_picker() {
    let (fx, lines) = n2_fixture();
    // The title is painted a cell at a time; the first item row is `main`,
    // which no report line contains.
    let pty = pty_run(&fx, b"main", b"\x1b");
    let text = String::from_utf8_lossy(&pty.bytes).into_owned();
    assert_eq!(pty.exit, Some(2), "{text:?}");
    assert!(text.contains("picker-cancelled"), "{text:?}");
    assert!(text.contains(&lines.replace('\n', "\r\n")), "{text:?}");
}

// ─── R12, R13 ────────────────────────────────────────────────────────────────

/// Counts lines matching `"[^"]*<needle>[^"]*"` — the R12 grep, by hand.
fn count_literal_lines(src: &str, needle: &str) -> usize {
    src.lines()
        .filter(|line| {
            line.match_indices(needle).any(|(p, _)| {
                line.get(..p).is_some_and(|before| before.contains('"'))
                    && line
                        .get(p + needle.len()..)
                        .is_some_and(|after| after.contains('"'))
            })
        })
        .count()
}

#[test]
fn r12_home_rs_has_no_string_literal_naming_the_plugin() {
    let src = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("home.rs")).unwrap();
    assert_eq!(count_literal_lines(&src, PLUGIN), 0);
    let seeded = format!("{src}\nconst X: &str = \"{PLUGIN}-x\";\n");
    assert_eq!(
        count_literal_lines(&seeded, PLUGIN),
        1,
        "control: the count must move"
    );
}

#[test]
fn r13_deny_toml_denies_yanked_crates_explicitly() {
    let src =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deny.toml")).unwrap();
    let count = |s: &str| {
        s.lines()
            .filter(|l| l.starts_with("yanked = \"deny\""))
            .count()
    };
    assert_eq!(count(&src), 1);
    assert_eq!(
        count(&src.replace("yanked = \"deny\"", "# removed")),
        0,
        "control"
    );
}

// ─── Carry spec rounds 2-4 (`#3614`, amended 2026-10-28), black-box halves ───

/// Locks home `h` with a dead PID, the way
/// `r9_dead_pid_lock_landed_and_clean_deletes_everything` does, so the lock is
/// liftable and step (5) has an unlock to attempt.
fn lock_h(fx: &Fx) {
    let reason = format!("claude session h (pid {} start x)", dead_pid());
    git(
        &fx.root,
        &[
            "worktree",
            "lock",
            "--reason",
            &reason,
            ".claude/worktrees/h",
        ],
    );
}

/// puck-home R9 step (5) + S-HOME-20 (amended 2026-10-28, `#3614` activity
/// 8865) — step (4) wrote exactly one path (the primary's `puck-X/` and the
/// carry's `.claude/.puck-carry-tmp/` already exist), then step (5)'s unlock
/// cannot write (the registration is `0500`): exit 4 `worktree-unlock-failed`.
/// Stderr is exactly two lines: the refusal's own first line, then one
/// `written: <path>` line naming the carried note; no `lock:` line and none of
/// R44's. Stdout carries the `memory:` line, the lock is still present, and
/// the home and its branch remain.
#[test]
fn s_home_20_an_unlock_failure_after_the_harvest_wrote_is_exit_4_with_a_written_line() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    put(&store(&wt), "puck-X/n.md", "note\n");
    fs::create_dir_all(store(&fx.root).join("puck-X")).unwrap();
    fs::create_dir_all(fx.root.join(".claude/.puck-carry-tmp")).unwrap();
    lock_h(&fx);
    let reg = fx.root.join(".git/worktrees/h");
    fs::set_permissions(&reg, fs::Permissions::from_mode(0o500)).unwrap();
    let o = delete_h(&fx);
    fs::set_permissions(&reg, fs::Permissions::from_mode(0o755)).unwrap();
    expect_refused(&o, 4, "worktree-unlock-failed");
    let lines: Vec<String> = err(&o).lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 2, "{}", err(&o));
    assert!(
        lines[1].starts_with("written: ")
            && lines[1].ends_with("/.claude/agent-memory/puck-X/n.md"),
        "{}",
        err(&o)
    );
    for prefix in [
        "lock:",
        "directory:",
        "registration:",
        "tip:",
        "current:",
        "recover:",
    ] {
        assert!(
            !lines.iter().any(|l| l.starts_with(prefix)),
            "a {prefix:?} line follows a refusal that removed nothing\n{}",
            err(&o)
        );
    }
    assert!(
        out(&o).lines().any(|l| l.starts_with("memory: ")),
        "{}",
        out(&o)
    );
    assert!(reg.join("locked").exists(), "the lock was lifted");
    assert!(wt.exists());
    assert!(
        !git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty()
    );
}

/// The same fixture with nothing to carry: the harvest wrote nothing, so the
/// refusal keeps exit 3 (puck-home R9 step (5), unchanged by the amendment) and
/// stderr is its first line only.
#[test]
fn s_home_20_control_an_unlock_failure_with_nothing_written_stays_exit_3() {
    let fx = Fx::new();
    let wt = memory_fixture(&fx);
    lock_h(&fx);
    let reg = fx.root.join(".git/worktrees/h");
    fs::set_permissions(&reg, fs::Permissions::from_mode(0o500)).unwrap();
    let o = delete_h(&fx);
    fs::set_permissions(&reg, fs::Permissions::from_mode(0o755)).unwrap();
    expect_refused(&o, 3, "worktree-unlock-failed");
    assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));
    assert!(reg.join("locked").exists(), "the lock was lifted");
    assert!(wt.exists());
}

/// puck-home R9 step (6) (M5, `#3614` activity 8948) — a listed home `h`
/// whose worktree, unlocked, was removed with plain `git worktree remove`, so
/// none is registered or on disk, and whose branch `worktree-h` is landed:
/// `puck home delete h` exits 0, the branch is gone and the list no longer
/// names `h`. Step (4) runs no carry for a home with no tree, and step (6) must
/// then pass the proof for no worktree: a build that demanded a carry's proof
/// bound to the missing tree would refuse this delete. (Passes today; it pins
/// the regression the proof token could introduce.)
#[test]
fn r9_a_home_with_no_tree_on_disk_still_deletes_with_its_landed_branch() {
    let fx = Fx::new();
    let _wt = home_h(&fx);
    git(&fx.root, &["worktree", "remove", ".claude/worktrees/h"]);
    assert!(!fx.wt("h").exists(), "fixture: the tree is gone");
    let o = delete_h(&fx);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(
        git(&fx.root, &["branch", "--list", "worktree-h"])
            .trim()
            .is_empty(),
        "the branch survived"
    );
    assert!(!fx.list_text().unwrap().contains("\"h\""));
}

// ─── R16 (`#4554`) — the user-level `maintain_project_working_dir` setting ───
//
// Written from `docs/specs/2026-10-16-puck-home.md` R16 and its entries in
// §1.4, §1.6, §3 (S-HOME-21..23), §4, §5 and §7, before any implementation.
// Reads declared: the spec, and this file's own harness (`Fx`, `pty_run`,
// `expect_refused`) and `fake_claude.rs`. `cmd/puck/home.rs` was not read.
// The reference-text criterion reads `case-2-github.md` the way R12 and R13
// above read their files.
//
// Cases named `as_now` assert today's behaviour (no config, an unusable
// `$HOME`, a bad location) and must stay green before and after R16. Their
// value is against a build that refuses or reads where the spec says absent.

const VAR: &str = "CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR";
const KEY: &str = "maintain_project_working_dir";

impl Fx {
    /// `$HOME/.config/<plugin>/home.toml`, the one path R16 reads.
    fn cfg_path(&self) -> PathBuf {
        self.home.join(".config").join(PLUGIN).join("home.toml")
    }

    fn write_cfg(&self, body: impl AsRef<[u8]>) {
        let p = self.cfg_path();
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    /// What the stand-in logged for the variable: one entry per launch that
    /// had it in its environment, none otherwise.
    fn maintain_env(&self) -> Vec<String> {
        self.log_map().remove("maintain_env").unwrap_or_default()
    }

    /// The stand-in ran (so an absent `maintain_env` is a real absence).
    fn launched(&self) -> bool {
        self.log_map().contains_key("argv0")
    }
}

/// The `launch-env:` line R16 prints for `state` (`"=1"` or `" unset"`).
fn launch_env_line(fx: &Fx, state: &str) -> String {
    format!("launch-env: {VAR}{state} ({})", fx.cfg_path().display())
}

/// R16: the stderr line directly after `launching:` is exactly `want`, and
/// there is exactly one `launch-env:` line.
fn assert_launch_env_follows_launching(o: &Output, want: &str) {
    let e = err(o);
    let lines: Vec<&str> = e.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("launching: "))
        .unwrap_or_else(|| panic!("no launching: line; stderr={e:?}"));
    assert_eq!(lines.get(at + 1), Some(&want), "stderr={e:?}");
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("launch-env:"))
            .count(),
        1,
        "stderr={e:?}"
    );
}

fn assert_no_launch_env(o: &Output) {
    assert!(
        !err(o).lines().any(|l| l.starts_with("launch-env:")),
        "a launch-env: line where none is due; stderr={:?}",
        err(o)
    );
}

/// Runs the built `puck` with `setup` applied to the command after the
/// fixture's environment, stdin null.
fn run(fx: &Fx, args: &[&str], cwd: &Path, setup: impl FnOnce(&mut Command)) -> Output {
    let mut cmd = fx.command(args, cwd, &fx.default_path());
    setup(&mut cmd);
    cmd.stdin(Stdio::null());
    let _g = spawn_guard();
    cmd.output().unwrap()
}

/// As [`run`] from the root under the spec's own 10 s bound: spawn, poll
/// `try_wait`, kill and fail on expiry, so a hang fails the test and cannot
/// hang the suite.
fn run_bounded(fx: &Fx, args: &[&str]) -> Output {
    let mut cmd = fx.command(args, &fx.root.clone(), &fx.default_path());
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = {
        let _g = spawn_guard();
        cmd.spawn().unwrap()
    };
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(10) {
            drop(child.kill());
            drop(child.wait());
            panic!("`puck {args:?}` did not exit within 10s: it blocked on the config path");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    child.wait_with_output().unwrap()
}

/// A fixture with the list's exclude line seeded, nothing else.
fn launch_fx() -> Fx {
    let fx = Fx::new();
    fx.seed_exclude();
    fx
}

fn launch_main_with(fx: &Fx, exported: Option<&str>) -> Output {
    run(fx, &["home", "main"], &fx.root.clone(), |c| {
        if let Some(v) = exported {
            c.env(VAR, v);
        }
    })
}

fn is_root() -> bool {
    // SAFETY: geteuid takes no arguments and touches no memory.
    unsafe { libc::geteuid() == 0 }
}

/// Comment lines then the `true` key, exactly `total` bytes.
fn padded_true_file(total: usize) -> Vec<u8> {
    let key = format!("{KEY} = true\n");
    let pad = total - key.len();
    let lines = pad / 64;
    let mut s = String::new();
    for i in 0..lines {
        let width = if i == 0 { 64 + pad % 64 } else { 64 };
        s.push('#');
        s.push_str(&"x".repeat(width - 2));
        s.push('\n');
    }
    s.push_str(&key);
    assert_eq!(s.len(), total, "fixture size");
    s.into_bytes()
}

// ── The variable: absent, true, false (criterion 2) ──

/// No file, variable exported `0`. Catches a build that sets, clears or
/// rewrites the variable when no file exists (the lead's "behaves as now").
#[test]
fn r16_as_now_no_file_keeps_an_exported_zero_and_prints_no_launch_env() {
    let fx = launch_fx();
    let o = launch_main_with(&fx, Some("0"));
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["0"]);
    assert_no_launch_env(&o);
}

/// No file, variable unexported. Catches a build that exports the variable by
/// default (the open question the spec closed as "absent leaves it as R6
/// passes it").
#[test]
fn r16_as_now_no_file_unexported_logs_no_maintain_env() {
    let fx = launch_fx();
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_no_launch_env(&o);
}

/// An empty file is "no key": exported `0` stays `0`. Catches a build that
/// treats an empty file as invalid, or as `false`.
#[test]
fn r16_as_now_an_empty_file_is_no_key_exported_zero() {
    let fx = launch_fx();
    fx.write_cfg("");
    let o = launch_main_with(&fx, Some("0"));
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["0"]);
    assert_no_launch_env(&o);
}

#[test]
fn r16_as_now_an_empty_file_is_no_key_unexported() {
    let fx = launch_fx();
    fx.write_cfg("");
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_no_launch_env(&o);
}

/// `true` over an exported `0`: the variable is `1` and the line is the `=1`
/// form directly after `launching:` (S-HOME-21). Catches a build that ignores
/// the file, one that leaves the inherited `0`, and one that sets any value
/// but `1` (`true`, `yes`).
#[test]
fn r16_true_sets_one_over_an_exported_zero_and_the_line_follows_launching() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = true\n"));
    let o = launch_main_with(&fx, Some("0"));
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["1"]);
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, "=1"));
}

/// `true`, variable unexported: the build must set it, not merely rewrite an
/// inherited one.
#[test]
fn r16_true_sets_one_when_nothing_was_exported() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = true\n"));
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["1"]);
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, "=1"));
}

/// `false` over an exported `1`: the variable is gone from `claude`'s
/// environment (no `maintain_env` line at all) and the `unset` line prints.
/// Catches a build that leaves an exported variable alive on `false`, one that
/// sets it to `0`, and one that prints no line over a surviving export.
#[test]
fn r16_false_removes_an_exported_one_and_prints_the_unset_line() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = false\n"));
    let o = launch_main_with(&fx, Some("1"));
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, " unset"));
}

/// Derived from "`false` removes the variable": any inherited value goes, not
/// only `1`. Catches a build that removes only a value equal to `1`.
#[test]
fn r16_false_removes_an_exported_zero_too() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = false\n"));
    let o = launch_main_with(&fx, Some("0"));
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, " unset"));
}

/// "A present key prints": `false` with nothing exported still prints the
/// `unset` line and still logs no variable.
#[test]
fn r16_false_with_nothing_exported_still_prints_the_unset_line() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = false\n"));
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, " unset"));
}

/// `launch repo-a` under `true`: the `--worktree` path carries the setting.
#[test]
fn r16_true_reaches_launch_of_a_listed_home() {
    let fx = launch_fx();
    fx.write_list(&["repo-a"]);
    fx.write_cfg(format!("{KEY} = true\n"));
    let o = run(&fx, &["home", "repo-a"], &fx.root.clone(), |_| {});
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.log_map()["arg"], home_argv("repo-a"));
    assert_eq!(fx.maintain_env(), ["1"]);
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, "=1"));
}

/// `create newhome` under `true`: create's launch carries the setting.
#[test]
fn r16_true_reaches_create() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = true\n"));
    let o = run(
        &fx,
        &["home", "create", "newhome"],
        &fx.root.clone(),
        |_| {},
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.log_map()["arg"], home_argv("newhome"));
    assert_eq!(fx.maintain_env(), ["1"]);
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, "=1"));
}

/// The menu's pick under `true`, on a pty. Streams merge, so order is byte
/// order over the one capture: the last `\x1b[?1049l`, then `launching:`, then
/// `launch-env:` as the very next line.
#[test]
fn r16_true_reaches_the_pty_pick_and_launch_env_follows_launching_after_the_screen_leaves() {
    let fx = launch_fx();
    fx.write_list(&["repo-a"]);
    fx.write_cfg(format!("{KEY} = true\n"));
    let pty = pty_run(&fx, b"repo-a", b"\x1b[B\r");
    let text = String::from_utf8_lossy(&pty.bytes).into_owned();
    assert_eq!(pty.exit, Some(0), "{text:?}");
    assert_eq!(fx.log_map()["arg"], home_argv("repo-a"), "{text:?}");
    assert_eq!(fx.maintain_env(), ["1"], "{text:?}");
    let last_leave = rfind(&pty.bytes, b"\x1b[?1049l").expect("alt screen left");
    let launching = find(&pty.bytes, b"launching:").expect("launching: line");
    assert!(last_leave < launching, "{text:?}");
    let tail = String::from_utf8_lossy(&pty.bytes[launching..]).into_owned();
    let after: Vec<&str> = tail.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    assert_eq!(
        after.get(1),
        Some(&launch_env_line(&fx, "=1").as_str()),
        "launch-env: must be the line directly after launching:; {text:?}"
    );
}

// ── A bad file stops the launch (criteria 3, 4, 5) ──

/// A file whose line 1 is a comment naming the key and `other`, line 2 blank,
/// line 3 `line3`.
fn bad_file_fx(line3: &str) -> Fx {
    let fx = launch_fx();
    fx.write_cfg(format!("# {KEY} and other\n\n{line3}\n"));
    fx
}

fn assert_config_invalid_at_line_3(fx: &Fx, o: &Output) {
    expect_refused(o, 2, "home-config-invalid");
    let head = format!("home-config-invalid: {}:3 ", fx.cfg_path().display());
    let first = first_line(o);
    assert!(
        first.starts_with(&head) && first.len() > head.len(),
        "want {head:?} then a cause; got {first:?}"
    );
    assert!(!fx.log.exists(), "something launched");
}

/// One of the four bad line-3 forms: exit 2, the first stderr line names the
/// path and line 3 (not the comment on line 1), nothing launches. Catches a
/// build that accepts `"1"` or `1` as true, one that ignores unknown keys, one
/// that warns and launches, and one that reports the comment line (`:1`).
fn bad_file_case(line3: &str) {
    let fx = bad_file_fx(line3);
    let o = launch_main_with(&fx, None);
    assert_config_invalid_at_line_3(&fx, &o);
}

#[test]
fn r16_a_quoted_string_value_is_invalid_at_line_3() {
    bad_file_case(&format!("{KEY} = \"1\""));
}

#[test]
fn r16_an_integer_value_is_invalid_at_line_3() {
    bad_file_case(&format!("{KEY} = 1"));
}

#[test]
fn r16_an_unknown_key_is_invalid_at_line_3() {
    bad_file_case("other = true");
}

#[test]
fn r16_a_syntax_error_is_invalid_at_line_3() {
    bad_file_case(&format!("{KEY} = @"));
}

/// The `"1"` file refuses `create x` and leaves the list, the exclude file,
/// the refs, and the lock file exactly as they were: R16's read precedes R3's
/// lock.
#[test]
fn r16_create_with_a_bad_file_exits_2_and_writes_nothing_and_takes_no_lock() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    let (snap, exclude) = (fx.snapshot(), fx.exclude_bytes());
    let o = run(&fx, &["home", "create", "x"], &fx.root.clone(), |_| {});
    assert_config_invalid_at_line_3(&fx, &o);
    assert_eq!(fx.snapshot(), snap);
    assert_eq!(fx.exclude_bytes(), exclude);
    assert!(!fx.lock_path().exists(), "R3's lock was taken");
}

/// R5 precedes R16's read in `create`: an invalid name is `name-invalid`.
#[test]
fn r16_create_with_a_bad_name_is_name_invalid_not_config_invalid() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    let o = run(&fx, &["home", "create", "Feat-x"], &fx.root.clone(), |_| {});
    expect_refused(&o, 2, "name-invalid");
    assert!(!fx.log.exists());
}

/// R16's read precedes the `name-taken` check inside R3's lock.
#[test]
fn r16_create_of_a_taken_name_with_a_bad_file_is_config_invalid_not_name_taken() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    git(&fx.root, &["branch", "worktree-ghost"]);
    let o = run(&fx, &["home", "create", "ghost"], &fx.root.clone(), |_| {});
    assert_config_invalid_at_line_3(&fx, &o);
}

/// The read follows `not-a-home` in `launch`.
#[test]
fn r16_launch_of_an_unlisted_name_with_a_bad_file_is_not_a_home() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    let o = run(&fx, &["home", "nope"], &fx.root.clone(), |_| {});
    expect_refused(&o, 1, "not-a-home");
    assert!(!fx.log.exists());
}

/// `check` does not read the file.
#[test]
fn r16_check_ignores_a_bad_file() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    let o = run(&fx, &["home", "check"], &fx.root.clone(), |_| {});
    assert_eq!((code(&o), err(&o)), (0, String::new()), "{}", out(&o));
}

/// An entry-only `delete` does not read the file.
#[test]
fn r16_entry_only_delete_ignores_a_bad_file() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    fx.write_list(&["gone"]);
    let o = run(&fx, &["home", "delete", "gone"], &fx.root.clone(), |_| {});
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).contains("removed: entry only"), "{}", out(&o));
}

/// An adoptable `adopt` does not read the file.
#[test]
fn r16_adopt_ignores_a_bad_file() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    let wt = fx.add_wt("feat-x");
    let o = run(&fx, &["home", "adopt", "feat-x"], &fx.root.clone(), |_| {});
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), format!("adopted: {}\n", wt.display()));
}

/// A menu refusing `not-a-tty` does not read the file.
#[test]
fn r16_a_menu_refusing_not_a_tty_ignores_a_bad_file() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    let o = run(&fx, &["home"], &fx.root.clone(), |_| {});
    expect_refused(&o, 2, "not-a-tty");
    assert!(!err(&o).contains("home-config-invalid"), "{}", err(&o));
}

/// S-HOME-22: the pty menu with the `"1"` file and a listed home that has no
/// worktree. Exit 2, no alternate screen, nothing launched; in the one merged
/// stream `home-config-invalid:` precedes `stale:`, with no `stale:` before it
/// and no `launch with:` anywhere.
#[test]
fn r16_the_pty_menu_with_a_bad_file_refuses_before_the_report_and_the_picker() {
    let fx = bad_file_fx(&format!("{KEY} = \"1\""));
    fx.write_list(&["repo-a"]);
    let pty = pty_run(&fx, b"home-config-invalid:", b"");
    let text = String::from_utf8_lossy(&pty.bytes).into_owned();
    assert_eq!(pty.exit, Some(2), "{text:?}");
    assert!(!fx.log.exists(), "something launched: {text:?}");
    assert!(
        !contains(&pty.bytes, b"\x1b[?1049h"),
        "picker drawn: {text:?}"
    );
    let refused = find(&pty.bytes, b"home-config-invalid:").expect("the refusal");
    let stale = find(&pty.bytes, b"stale: repo-a listed, no worktree")
        .expect("R11's report must follow as the refusal's tail");
    assert!(refused < stale, "stale: came first: {text:?}");
    assert!(!contains(&pty.bytes, b"launch with:"), "{text:?}");
}

// ── Locations and unusable $HOME: read as absent (criterion 6) ──

/// Common body: exported `0`; the run must launch, log `0`, and print no
/// `launch-env:`.
fn absent_case(fx: &Fx, o: &Output) {
    assert_eq!(code(o), 0, "{}", err(o));
    assert_eq!(fx.maintain_env(), ["0"], "stderr={}", err(o));
    assert_no_launch_env(o);
}

const BAD_BODY: &str = "maintain_project_working_dir = \"1\"\n";

#[test]
fn r16_as_now_home_removed_reads_as_absent() {
    let fx = launch_fx();
    let o = run(&fx, &["home", "main"], &fx.root.clone(), |c| {
        c.env_remove("HOME").env(VAR, "0");
    });
    absent_case(&fx, &o);
}

/// `HOME=` from a cwd that holds `.config/<plugin>/home.toml`: catches a build
/// that joins `""` and reads the cwd-relative file.
#[test]
fn r16_as_now_empty_home_reads_as_absent_not_the_cwd_relative_file() {
    let fx = launch_fx();
    let sub = fx.root.join("sub");
    let p = sub.join(".config").join(PLUGIN);
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("home.toml"), BAD_BODY).unwrap();
    let o = run(&fx, &["home", "main"], &sub, |c| {
        c.env("HOME", "").env(VAR, "0");
    });
    absent_case(&fx, &o);
}

/// `HOME=rel` from a cwd holding `rel/.config/<plugin>/home.toml`: catches a
/// build that reads a relative `$HOME`.
#[test]
fn r16_as_now_relative_home_reads_as_absent_not_the_cwd_relative_file() {
    let fx = launch_fx();
    let sub = fx.root.join("sub");
    let p = sub.join("rel/.config").join(PLUGIN);
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("home.toml"), BAD_BODY).unwrap();
    let o = run(&fx, &["home", "main"], &sub, |c| {
        c.env("HOME", "rel").env(VAR, "0");
    });
    absent_case(&fx, &o);
}

/// `HOME=/dev/null`: ENOTDIR on the path is absent, not `operational-failure`.
#[test]
fn r16_as_now_home_dev_null_reads_as_absent() {
    let fx = launch_fx();
    let o = run(&fx, &["home", "main"], &fx.root.clone(), |c| {
        c.env("HOME", "/dev/null").env(VAR, "0");
    });
    absent_case(&fx, &o);
}

/// `$HOME/.config` a regular file: ENOTDIR, absent.
#[test]
fn r16_as_now_home_config_a_regular_file_reads_as_absent() {
    let fx = launch_fx();
    fs::write(fx.home.join(".config"), "not a directory\n").unwrap();
    let o = launch_main_with(&fx, Some("0"));
    absent_case(&fx, &o);
}

/// The key in `.home-worktrees.toml` is R1's unknown key.
#[test]
fn r16_as_now_the_key_in_the_per_repository_list_is_home_file_invalid() {
    let fx = launch_fx();
    fs::write(fx.list_path(), format!("homes = []\n{KEY} = true\n")).unwrap();
    let o = launch_main_with(&fx, None);
    expect_refused(&o, 2, "home-file-invalid");
    assert!(!fx.log.exists());
}

/// `$XDG_CONFIG_HOME` pointed away from `$HOME/.config` and holding a `true`
/// file, nothing under `HOME`: not read. Catches a build that resolves the
/// path through `$XDG_CONFIG_HOME`.
#[test]
fn r16_as_now_xdg_config_home_is_not_read() {
    let fx = launch_fx();
    let xdg = fx.base.join("xdg");
    fs::create_dir_all(xdg.join(PLUGIN)).unwrap();
    fs::write(
        xdg.join(PLUGIN).join("home.toml"),
        format!("{KEY} = true\n"),
    )
    .unwrap();
    let o = run(&fx, &["home", "main"], &fx.root.clone(), |c| {
        c.env("XDG_CONFIG_HOME", &xdg);
    });
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_no_launch_env(&o);
}

/// "and no other location": near-miss paths holding a `true` file are not read.
#[test]
fn r16_as_now_near_miss_locations_are_not_read() {
    let fx = launch_fx();
    let truth = format!("{KEY} = true\n");
    for rel in [
        format!(".config/{PLUGIN}/config.toml"),
        ".config/home.toml".to_string(),
        format!(".config/{PLUGIN}.toml"),
        format!("{PLUGIN}/home.toml"),
        "home.toml".to_string(),
    ] {
        let p = fx.home.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, &truth).unwrap();
    }
    for rel in [
        "home.toml".to_string(),
        format!(".config/{PLUGIN}/home.toml"),
    ] {
        let p = fx.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, &truth).unwrap();
    }
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_no_launch_env(&o);
}

// ── Non-regular files, mode, size (criteria 7, 8) ──

#[test]
fn r16_a_directory_at_the_path_is_operational_failure() {
    let fx = launch_fx();
    fs::create_dir_all(fx.cfg_path()).unwrap();
    let o = launch_main_with(&fx, Some("0"));
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// The file at mode `000`: EACCES is `operational-failure`. Root bypasses
/// mode, so as root this prints the spec's skip line and returns; the fixture
/// control below proves, for the unprivileged run, that the file is unreadable.
#[test]
fn r16_a_mode_000_file_is_operational_failure() {
    if is_root() {
        println!("skipped: running as root");
        return;
    }
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = true\n"));
    let _restore = Mode::set(&fx.cfg_path(), 0o644, 0o000);
    assert!(
        fs::read(fx.cfg_path()).is_err(),
        "fixture control: mode 000 must be unreadable here"
    );
    let o = launch_main_with(&fx, Some("0"));
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// A FIFO with no writer: a plain `open` blocks, so a build that opens before
/// it checks the type hangs; the 10 s bound turns that into a failure.
#[test]
fn r16_a_fifo_with_no_writer_is_operational_failure_and_does_not_hang() {
    let fx = launch_fx();
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    let made = Command::new("mkfifo").arg(fx.cfg_path()).status().unwrap();
    assert!(made.success(), "inconclusive: mkfifo failed");
    let o = run_bounded(&fx, &["home", "main"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// A symlink to `/dev/zero`: the type is taken from the opened handle, not an
/// `lstat` (which sees only a symlink).
#[test]
fn r16_a_symlink_to_dev_zero_is_operational_failure_within_the_bound() {
    let fx = launch_fx();
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    symlink("/dev/zero", fx.cfg_path()).unwrap();
    let o = run_bounded(&fx, &["home", "main"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// Derived from "anything but a regular file (a directory, FIFO or device)":
/// `/dev/null` reads as zero bytes, so a build that only caps the read and
/// never checks the type would call it an empty file and launch.
#[test]
fn r16_a_symlink_to_dev_null_is_a_device_and_operational_failure() {
    let fx = launch_fx();
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    symlink("/dev/null", fx.cfg_path()).unwrap();
    let o = run_bounded(&fx, &["home", "main"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// A symlink to a regular `true` file is followed (fstat on the handle).
/// Catches a build that refuses every symlink.
#[test]
fn r16_a_symlink_to_a_regular_true_file_is_read() {
    let fx = launch_fx();
    let target = fx.base.join("elsewhere.toml");
    fs::write(&target, format!("{KEY} = true\n")).unwrap();
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    symlink(&target, fx.cfg_path()).unwrap();
    let o = run_bounded(&fx, &["home", "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["1"]);
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, "=1"));
}

/// 65536 bytes of comment lines then the `true` key is within the bound.
/// Catches an off-by-one cap that refuses 64 KiB itself.
#[test]
fn r16_a_65536_byte_file_is_read() {
    let fx = launch_fx();
    fx.write_cfg(padded_true_file(65536));
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["1"]);
}

/// 65537 bytes is over the bound: `operational-failure`, no launch. Catches a
/// build with no cap, and one that truncates at 64 KiB and carries on.
#[test]
fn r16_a_65537_byte_file_is_operational_failure() {
    let fx = launch_fx();
    fx.write_cfg(padded_true_file(65537));
    let o = launch_main_with(&fx, None);
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

// ── The merge skill's reference (criterion 9) ──

fn lines_containing(src: &str, needle: &str) -> usize {
    src.lines().filter(|l| l.contains(needle)).count()
}

/// `grep -c 'as its own Bash call'` prints `0` and `grep -c 'cd <worktree> &&
/// <gate>'` prints `1` on `case-2-github.md`, with the counter proved to move
/// on a seeded string.
#[test]
fn r16_the_merge_reference_runs_the_gate_in_one_call() {
    let src = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugin-public/skills/merge/references/case-2-github.md"),
    )
    .unwrap();
    let (old, new) = ("as its own Bash call", "cd <worktree> && <gate>");
    let seeded = format!("{src}\n{old}\n{new}\n");
    assert_eq!(
        (
            lines_containing(&seeded, old) - lines_containing(&src, old),
            lines_containing(&seeded, new) - lines_containing(&src, new)
        ),
        (1, 1),
        "control: the counter must move"
    );
    assert_eq!(
        lines_containing(&src, old),
        0,
        "the two-call wording remains"
    );
    assert_eq!(
        lines_containing(&src, new),
        1,
        "the one-call wording is absent"
    );
}

// ── Review-traced additions (`#4554`, Cerberus's surviving mutants) ──

fn assert_config_invalid_at(fx: &Fx, o: &Output, line: u32) {
    expect_refused(o, 2, "home-config-invalid");
    let head = format!("home-config-invalid: {}:{line} ", fx.cfg_path().display());
    let first = first_line(o);
    assert!(
        first.starts_with(&head) && first.len() > head.len(),
        "want {head:?} then a cause; got {first:?}"
    );
    assert!(!fx.log.exists(), "something launched");
}

/// A sparse regular file of 1 TiB: the read is bounded, so the refusal is
/// immediate. Catches a build with no read bound (it times out under the 10 s
/// bound or exhausts memory) and one that sizes its buffer from `st_size`.
#[test]
fn r16_a_sparse_terabyte_file_is_operational_failure_at_once() {
    let fx = launch_fx();
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    let f = fs::File::create(fx.cfg_path()).unwrap();
    f.set_len(1 << 40).unwrap();
    drop(f);
    let o = run_bounded(&fx, &["home", "main"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// The valid key on line 1 and an unknown key on line 2: the whole file is
/// checked. Catches a build that returns on the valid key before scanning for
/// unknown ones.
#[test]
fn r16_a_valid_key_then_an_unknown_key_is_invalid_at_the_unknown_line() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = true\nother = 1\n"));
    let o = launch_main_with(&fx, None);
    assert_config_invalid_at(&fx, &o, 2);
}

/// The unknown key first, the valid key second: the refusal names line 1.
/// Catches a build that applies the valid key and reports nothing, or that
/// reports the valid key's line.
#[test]
fn r16_an_unknown_key_then_a_valid_key_is_invalid_at_the_unknown_line() {
    let fx = launch_fx();
    fx.write_cfg(format!("other = 1\n{KEY} = true\n"));
    let o = launch_main_with(&fx, None);
    assert_config_invalid_at(&fx, &o, 1);
}

/// A bad byte on line 3: `not valid UTF-8`, at that line, nothing launched.
/// Catches a build that reads lossily and carries on, one that reports
/// `operational-failure`, and one that reports no line.
#[test]
fn r16_invalid_utf8_on_line_3_is_config_invalid_not_valid_utf8() {
    let fx = launch_fx();
    let mut body = b"# one\n\n# bad: ".to_vec();
    body.push(0xff);
    body.extend_from_slice(format!("\n{KEY} = true\n").as_bytes());
    fx.write_cfg(body);
    let o = launch_main_with(&fx, None);
    expect_refused(&o, 2, "home-config-invalid");
    assert_eq!(
        first_line(&o),
        format!(
            "home-config-invalid: {}:3 not valid UTF-8",
            fx.cfg_path().display()
        )
    );
    assert!(!fx.log.exists(), "something launched");
}

/// `create` on a repo whose exclude line is NOT seeded: a bad file refuses and
/// `info/exclude` is at its pre-run bytes, with no list, no lock and no
/// launch. Catches a build whose R2 append survives the refusal (the seeded
/// fixtures cannot fail this).
#[test]
fn r16_create_with_a_bad_file_on_an_unseeded_repo_leaves_exclude_at_its_bytes() {
    let fx = Fx::new();
    fx.write_cfg(format!("# {KEY}\n\n{KEY} = \"1\"\n"));
    let before = fx.exclude_bytes();
    assert!(
        !String::from_utf8_lossy(&before).contains(LIST),
        "fixture: the exclude line must not be seeded"
    );
    let o = run(&fx, &["home", "create", "x"], &fx.root.clone(), |_| {});
    assert_config_invalid_at_line_3(&fx, &o);
    assert_eq!(fx.exclude_bytes(), before, "info/exclude was written");
    assert!(fx.list_text().is_none(), "the list was written");
    assert!(!fx.lock_path().exists(), "R3's lock was taken");
}

/// Indented comments naming the key sit above the bad line 3. Catches a build
/// whose comment skipping does not recognise an indented `#`, which would name
/// line 1 or 2.
#[test]
fn r16_indented_comments_naming_the_key_still_pin_the_bad_line() {
    let fx = launch_fx();
    fx.write_cfg(format!("  # {KEY}\n\t# {KEY} and other\n{KEY} = \"1\"\n"));
    let o = launch_main_with(&fx, None);
    assert_config_invalid_at_line_3(&fx, &o);
}

/// An unusable `$HOME` with a bad file under `$XDG_CONFIG_HOME`: launches, the
/// file is not read. Catches a build that falls back to `$XDG_CONFIG_HOME`
/// when `$HOME` is unusable.
fn unusable_home_with_xdg_bad_file(set: impl FnOnce(&mut Command)) {
    let fx = launch_fx();
    let xdg = fx.base.join("xdg");
    fs::create_dir_all(xdg.join(PLUGIN)).unwrap();
    fs::write(xdg.join(PLUGIN).join("home.toml"), BAD_BODY).unwrap();
    let o = run(&fx, &["home", "main"], &fx.root.clone(), |c| {
        c.env("XDG_CONFIG_HOME", &xdg).env(VAR, "0");
        set(c);
    });
    absent_case(&fx, &o);
}

#[test]
fn r16_as_now_home_removed_does_not_fall_back_to_xdg() {
    unusable_home_with_xdg_bad_file(|c| {
        c.env_remove("HOME");
    });
}

#[test]
fn r16_as_now_empty_home_does_not_fall_back_to_xdg() {
    unusable_home_with_xdg_bad_file(|c| {
        c.env("HOME", "");
    });
}

#[test]
fn r16_as_now_relative_home_does_not_fall_back_to_xdg() {
    unusable_home_with_xdg_bad_file(|c| {
        c.env("HOME", "rel");
    });
}

/// A symlink to itself (ELOOP) is a read error, not an absent file. Catches a
/// build that maps every `open` error to absent.
#[test]
fn r16_a_self_referencing_symlink_is_operational_failure_not_absent() {
    let fx = launch_fx();
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    symlink(fx.cfg_path(), fx.cfg_path()).unwrap();
    let o = run_bounded(&fx, &["home", "main"]);
    expect_refused(&o, 3, "operational-failure");
    assert!(!fx.log.exists(), "launched despite the refusal");
}

/// An escape sequence in a key never reaches stderr as a control byte, and the
/// refusal is still exit 2. Catches a build that echoes the key raw.
#[test]
fn r16_an_escape_byte_in_a_key_never_reaches_stderr() {
    let fx = launch_fx();
    fx.write_cfg("\"\\u001b[31m\" = true\n");
    let o = launch_main_with(&fx, None);
    expect_refused(&o, 2, "home-config-invalid");
    assert!(
        !o.stderr.contains(&0x1b),
        "a raw ESC reached stderr: {:?}",
        err(&o)
    );
    assert!(!fx.log.exists(), "something launched");
}

/// A newline in a key cannot forge a second stderr line: the refusal is one
/// line and nothing begins `launch-env:`. Catches a build that echoes the key raw.
#[test]
fn r16_a_newline_in_a_key_cannot_forge_a_launch_env_line() {
    let fx = launch_fx();
    fx.write_cfg("\"x\\nlaunch-env: forged\" = true\n");
    let o = launch_main_with(&fx, None);
    expect_refused(&o, 2, "home-config-invalid");
    let e = err(&o);
    assert_eq!(e.trim_end_matches('\n').lines().count(), 1, "{e:?}");
    assert_no_launch_env(&o);
    assert!(!fx.log.exists(), "something launched");
}

// ─── R17, R18, R19 (#4089, #3904, #4561) ─────────────────────────────────────
//
// Written from `docs/specs/2026-10-16-puck-home.md` R17-R19 and §8, before any
// implementation. Reads declared: the spec; this file's own harness; and, for
// today's shapes only, `cmd/puck/home.rs` (`HomeArgs`, `HomeAction`, the
// `launching:` format and the `launch with:` hint) to know which of the
// migrated tests go red and why. No assertion below is derived from it.
//
// What each test catches is stated on it as "Catches:".

/// The five names R17 requires in the reserved set (`main` plus the four
/// verbs). A later verb enlarges the set, so containment, not equality.
const RESERVED: [&str; 5] = ["main", "create", "adopt", "delete", "check"];

/// The `arg=` lines the stand-in logged, in order; empty if it did not run.
fn args_logged(fx: &Fx) -> Vec<String> {
    fx.log_map().remove("arg").unwrap_or_default()
}

fn claude_in_fakes(fx: &Fx) -> PathBuf {
    fx.fakes.join("claude")
}

/// The `launching:` line, or empty.
fn launching_line(o: &Output) -> String {
    err(o)
        .lines()
        .find(|l| l.starts_with("launching: "))
        .unwrap_or_default()
        .to_string()
}

/// R18: the line is `launching: <path>` then the args, space separated.
fn expected_launching(fx: &Fx, argv: &[String]) -> String {
    let mut line = format!("launching: {}", claude_in_fakes(fx).display());
    for a in argv {
        line.push(' ');
        line.push_str(a);
    }
    line
}

/// A directory under the fixture that is not inside any repository.
fn plain_dir(fx: &Fx) -> PathBuf {
    let p = fx.base.join("plain");
    fs::create_dir_all(&p).unwrap();
    p
}

/// As [`run_bounded`] from `cwd`, with `setup` applied after the fixture env.
fn run_bounded_at(fx: &Fx, args: &[&str], cwd: &Path, setup: impl FnOnce(&mut Command)) -> Output {
    let mut cmd = fx.command(args, cwd, &fx.default_path());
    setup(&mut cmd);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = {
        let _g = spawn_guard();
        cmd.spawn().unwrap()
    };
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(10) {
            drop(child.kill());
            drop(child.wait());
            panic!(
                "`puck {args:?}` did not exit within 10s: it blocked on an input it must not read"
            );
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    child.wait_with_output().unwrap()
}

/// First line holds `` `<name>` is reserved (<set>) `` with all of
/// [`RESERVED`] inside the set, and not the pattern text.
fn assert_reserved_refusal(o: &Output, exit: i32, id: &str, name: &str) {
    expect_refused(o, exit, id);
    let line = first_line(o);
    assert!(
        line.contains(&format!("`{name}` is reserved (")),
        "{name}: {line}"
    );
    let set = line
        .split_once("is reserved (")
        .map_or("", |(_, rest)| rest);
    for r in RESERVED {
        assert!(set.contains(r), "{name}: {r} missing from the set: {line}");
    }
    assert!(!line.contains("a-z0-9"), "{name}: pattern text: {line}");
}

// ── R17 ──

/// R17: `puck home <name>` launches a listed home, and `main`.
/// Catches: a build that kept `launch` as the only way to launch.
#[test]
fn r17_home_name_launches_a_listed_home_and_main() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    let o = fx.puck(&["home", "repo-a"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(args_logged(&fx), home_argv("repo-a"));
    fs::remove_file(&fx.log).unwrap();
    let o = fx.puck(&["home", "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(args_logged(&fx), main_argv());
}

/// R17: bare `puck home` stays R4's menu.
/// Catches: a build that gives the bare form a default (launching `main`).
#[test]
fn r17_bare_home_stays_the_menu() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    let o = fx.puck(&["home"]);
    expect_refused(&o, 2, "not-a-tty");
    assert!(!fx.log.exists(), "bare `puck home` launched something");
}

/// R17: the verb is gone; a second positional is clap's exit 2.
/// Catches: a build that kept the verb (it would launch `main`: exit 0, log).
#[test]
fn r17_launch_is_no_longer_a_verb() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "launch", "main"]);
    assert_eq!(code(&o), 2, "stderr={}", err(&o));
    assert!(!fx.log.exists(), "a launch happened");
    assert!(!first_line(&o).starts_with("not-a-home:"), "{}", err(&o));
}

/// R17: a home named `launch` launches, with the usual row.
/// Catches: a build that keeps the word special (as a verb or as reserved).
#[test]
fn r17_a_home_named_launch_launches() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["launch"]);
    let name = "launch";
    let o = fx.puck(&["home", name]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(args_logged(&fx), home_argv("launch"));
}

/// R17: `launch` is an ordinary name for `create` too (not reserved).
/// Catches: a reserved set that still holds the retired verb.
#[test]
fn r17_launch_is_not_a_reserved_name() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "create", "launch"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.list_text().unwrap().contains("\"launch\""));
}

/// R17: `create` refuses each reserved name with the `is reserved` cause that
/// lists the set. Catches: a set of `main` alone; a set missing one verb; the
/// old pattern text in place of the cause.
#[test]
fn r17_create_refuses_every_reserved_name() {
    let fx = Fx::new();
    fx.seed_exclude();
    for r in RESERVED {
        let o = fx.puck(&["home", "create", r]);
        assert_reserved_refusal(&o, 2, "name-invalid", r);
    }
    assert!(!fx.log.exists(), "a reserved name launched");
    assert!(fx.list_text().is_none(), "a reserved name was listed");
}

/// R17: `adopt` refuses each reserved name the same way.
/// Catches: a reserved check wired into `create` only.
#[test]
fn r17_adopt_refuses_every_reserved_name() {
    let fx = Fx::new();
    fx.seed_exclude();
    for r in RESERVED {
        let o = fx.puck(&["home", "adopt", r]);
        assert_reserved_refusal(&o, 2, "name-invalid", r);
    }
    assert!(fx.list_text().is_none(), "a reserved name was listed");
}

/// R17: R1's parse refuses a list holding a reserved name, so no verb runs on
/// it. Catches: a reserved check outside `parse_list`; a parse that keeps the
/// pattern text for the new names.
#[test]
fn r17_the_list_parse_refuses_every_reserved_name() {
    for r in RESERVED {
        let fx = Fx::new();
        fx.seed_exclude();
        let body = format!("homes = [\"{r}\"]\n");
        fs::write(fx.list_path(), &body).unwrap();
        let o = fx.puck(&["home", "check"]);
        assert_reserved_refusal(&o, 2, "home-file-invalid", r);
        assert_eq!(fs::read_to_string(fx.list_path()).unwrap(), body);
    }
}

/// R17: a pattern failure is not called reserved and does not list the set.
/// Catches: a build that answers every refusal with the reserved text.
#[test]
fn r17_a_pattern_failure_is_not_called_reserved() {
    let fx = Fx::new();
    fx.seed_exclude();
    for args in [["home", "create", "Feat-x"], ["home", "adopt", "Feat-x"]] {
        let o = fx.puck(&args);
        expect_refused(&o, 2, "name-invalid");
        let line = first_line(&o);
        assert!(!line.contains("is reserved"), "{args:?}: {line}");
        for verb in ["create", "adopt", "delete", "check"] {
            assert!(!line.contains(verb), "{args:?}: the set leaked: {line}");
        }
    }
    fs::write(fx.list_path(), "homes = [\"Feat-x\"]\n").unwrap();
    let o = fx.puck(&["home", "check"]);
    expect_refused(&o, 2, "home-file-invalid");
    assert!(!first_line(&o).contains("is reserved"), "{}", err(&o));
}

/// R17: an unlisted name is `not-a-home` and `known:` follows, in file order,
/// with no offer to create. Catches: no `known:` line; sorted names; `main`
/// missing; a hint to create.
#[test]
fn r17_an_unknown_name_is_not_a_home_and_names_the_known_ones() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a", "alpha"]);
    let o = fx.puck(&["home", "nope"]);
    assert_eq!(code(&o), 1, "stderr={}", err(&o));
    let e = err(&o);
    let lines: Vec<&str> = e.lines().collect();
    assert_eq!(
        lines.first(),
        Some(&"not-a-home: nope is not on the list"),
        "{e:?}"
    );
    assert_eq!(lines.get(1), Some(&"known: main repo-a alpha"), "{e:?}");
    assert!(!e.contains("create"), "an offer to create: {e:?}");
    assert!(!fx.log.exists());
}

/// R17: with an empty list `known:` names `main` alone (`known: main`
/// followed by zero listed names).
/// Catches: a `known:` line that is dropped or empty on an empty list.
#[test]
fn r17_known_names_main_alone_on_an_empty_list() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "nope"]);
    assert_eq!(code(&o), 1, "stderr={}", err(&o));
    let e = err(&o);
    let lines: Vec<&str> = e.lines().collect();
    assert_eq!(
        lines.get(1).map(|l| l.trim_end()),
        Some("known: main"),
        "{e:?}"
    );
}

/// R17: a hostile name is flattened in the echo: no raw ESC, RLO or LS, and
/// the echo stays one line. Catches: an echo of raw argv; `escaped` alone
/// (Cc only: it lets U+202E and U+2028 through).
#[test]
fn r17_a_hostile_name_is_flattened_in_the_not_a_home_echo() {
    for name in ["a\x1b[31mb", "a\u{202E}b", "a\u{2028}b", "a\nb"] {
        let fx = Fx::new();
        fx.seed_exclude();
        fx.write_list(&["repo-a"]);
        let o = fx.puck(&["home", name]);
        assert_eq!(code(&o), 1, "{name:?}: stderr={}", err(&o));
        let e = err(&o);
        for bad in ['\x1b', '\u{202E}', '\u{2028}'] {
            assert!(!e.contains(bad), "{name:?}: raw {bad:?} in {e:?}");
        }
        let first = e.lines().next().unwrap_or_default();
        assert!(
            first.starts_with("not-a-home: a") && first.ends_with("b is not on the list"),
            "{name:?}: {e:?}"
        );
        assert!(
            e.lines().any(|l| l == "known: main repo-a"),
            "{name:?}: {e:?}"
        );
        assert!(!fx.log.exists());
    }
}

// ── R18 ──

/// R18, `main` row: `--agent <plugin>:Puck` alone, and the `launching:` line.
/// Catches: no agent; a stray element; a hardcoded plugin name.
#[test]
fn r18_main_passes_the_agent_alone() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(args_logged(&fx), [agent_flag().to_string(), agent_name()]);
    assert_eq!(launching_line(&o), expected_launching(&fx, &main_argv()));
}

/// R18, home row: the agent, then `--worktree=<name>` as ONE element.
/// Catches: the spaced two-element form; the agent after the worktree; a
/// missing agent; a `launching:` line that omits the args.
#[test]
fn r18_a_listed_home_passes_the_agent_then_one_worktree_element() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    let o = fx.puck(&["home", "repo-a"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let logged = args_logged(&fx);
    assert_eq!(logged, home_argv("repo-a"));
    assert_eq!(logged.len(), 3, "{logged:?}");
    assert!(!logged.iter().any(|a| a == "--worktree"), "{logged:?}");
    assert_eq!(
        launching_line(&o),
        expected_launching(&fx, &home_argv("repo-a"))
    );
}

/// R18, `create <new>` row: the home row.
/// Catches: `create` left on the old argv while the verb moved.
#[test]
fn r18_create_passes_the_agent_then_one_worktree_element() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", "create", "newhome"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(args_logged(&fx), home_argv("newhome"));
    assert_eq!(
        launching_line(&o),
        expected_launching(&fx, &home_argv("newhome"))
    );
}

/// R18, menu pick of `main`: Enter on the first entry logs the agent alone.
/// Catches: a picker that launches `main` with no agent, or with a worktree.
#[test]
fn r18_pty_pick_of_main_logs_the_agent_alone() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    let pty = pty_run(&fx, b"repo-a", b"\r");
    let text = String::from_utf8_lossy(&pty.bytes).into_owned();
    assert_eq!(pty.exit, Some(0), "{text:?}");
    assert_eq!(args_logged(&fx), main_argv(), "{text:?}");
}

/// R18: the agent is not read from a settings file. A tracked project `agent`
/// key and a user one both name Forge; the argv is unchanged.
/// Catches: a build that forwards or reads the settings `agent`.
#[test]
fn r18_the_agent_is_not_read_from_settings() {
    let fx = Fx::new();
    fs::create_dir_all(fx.root.join(".claude")).unwrap();
    fs::write(
        fx.root.join(".claude/settings.json"),
        format!("{{\"agent\":\"{PLUGIN}:Forge\"}}\n"),
    )
    .unwrap();
    git(&fx.root, &["add", "-f", ".claude/settings.json"]);
    git(&fx.root, &["commit", "-q", "-m", "settings #1"]);
    fx.seed_exclude();
    fs::create_dir_all(fx.home.join(".claude")).unwrap();
    fs::write(
        fx.home.join(".claude/settings.json"),
        format!("{{\"agent\":\"{PLUGIN}:Forge\"}}\n"),
    )
    .unwrap();
    let o = fx.puck(&["home", "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(args_logged(&fx), main_argv());
}

// ── R19 ──

/// R19: from a directory in no repository, `--plain` execs `claude` with no
/// arguments in the invoked cwd; `launching:` is the path alone.
/// Catches: a build that runs `Home::discover` first (exit on no repository);
/// one that passes `--agent`; one that chdirs.
#[test]
fn r19_plain_from_a_non_repo_launches_claude_with_no_arguments() {
    let fx = Fx::new();
    let plain = plain_dir(&fx);
    let o = fx.puck_in(&["home", "--plain"], &plain, &fx.default_path(), &[]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.log_one("argv0"), "claude");
    assert_eq!(args_logged(&fx), Vec::<String>::new());
    assert_eq!(
        PathBuf::from(fx.log_one("cwd")).canonicalize().unwrap(),
        plain
    );
    assert_eq!(launching_line(&o), expected_launching(&fx, &[]));
}

/// R19: the environment passes unchanged, `PWD` included (R6 rewrites it to
/// the root; `--plain` does not chdir). A sentinel `PWD` survives.
/// Catches: a `--plain` that reuses R6's exec and sets `PWD`.
#[test]
fn r19_plain_leaves_the_environment_unchanged() {
    let fx = Fx::new();
    let plain = plain_dir(&fx);
    let o = fx.puck_in(
        &["home", "--plain"],
        &plain,
        &fx.default_path(),
        &[("PWD", "/sentinel-pwd-r19"), ("CLAUDECODE", "nested-r19")],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.log_one("pwd_env"), "/sentinel-pwd-r19");
    assert_eq!(fx.log_one("claudecode"), "nested-r19");
}

/// R19: no R16 read. A FIFO at `home.toml` (which blocks a reader) and the
/// variable exported `0` under the 10 s bound: it launches, the `0` stays, no
/// `launch-env:`. Catches: a `--plain` that opens the file (hang, then kill).
#[test]
fn r19_plain_does_not_read_home_toml_a_fifo_there_does_not_block_it() {
    let fx = Fx::new();
    let plain = plain_dir(&fx);
    fs::create_dir_all(fx.cfg_path().parent().unwrap()).unwrap();
    let made = Command::new("mkfifo").arg(fx.cfg_path()).status().unwrap();
    assert!(made.success(), "inconclusive: mkfifo failed");
    let o = run_bounded_at(&fx, &["home", "--plain"], &plain, |c| {
        c.env(VAR, "0");
    });
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["0"]);
    assert_no_launch_env(&o);
    assert_eq!(args_logged(&fx), Vec::<String>::new());
}

/// R19: no R16 read, second form: a syntactically bad `home.toml` present.
/// Catches: a `--plain` that parses the file and refuses `home-config-invalid`.
#[test]
fn r19_plain_with_a_bad_home_toml_still_launches() {
    let fx = Fx::new();
    let plain = plain_dir(&fx);
    fx.write_cfg("not = [valid\n");
    let o = fx.puck_in(&["home", "--plain"], &plain, &fx.default_path(), &[]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_no_launch_env(&o);
}

/// R19: in a repository whose list is invalid (`homes = [1]`), from `sub`:
/// launches there; no list read, no R2 write (the exclude is byte-identical,
/// no lock directory is made, the list is untouched).
/// Catches: a `--plain` that reads the list or appends the exclude line.
#[test]
fn r19_plain_in_a_repo_reads_no_list_and_writes_nothing() {
    let fx = Fx::new();
    let sub = fx.root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    fs::write(fx.list_path(), "homes = [1]\n").unwrap();
    let exclude = fx.exclude_bytes();
    let o = fx.puck_in(&["home", "--plain"], &sub, &fx.default_path(), &[]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        PathBuf::from(fx.log_one("cwd")).canonicalize().unwrap(),
        sub
    );
    assert_eq!(args_logged(&fx), Vec::<String>::new());
    assert_eq!(fx.exclude_bytes(), exclude, "R2 wrote the exclude line");
    assert_eq!(fs::read_to_string(fx.list_path()).unwrap(), "homes = [1]\n");
    assert!(!fx.lock_path().exists(), "the list lock was taken");
}

/// R19: `--plain` with a name or a verb is clap's exit 2, a CONFLICT (not the
/// unknown-flag error a build without the flag also gives), and nothing runs.
/// Catches: a build where `--plain` and a name or verb combine; a build with no
/// flag at all (its exit 2 reads `unexpected argument`).
#[test]
fn r19_plain_with_a_name_or_a_verb_is_a_clap_conflict() {
    let fx = Fx::new();
    fx.seed_exclude();
    fx.write_list(&["repo-a"]);
    for args in [
        vec!["home", "--plain", "repo-a"],
        vec!["home", "repo-a", "--plain"],
        vec!["home", "--plain", "check"],
        vec!["home", "--plain", "create", "x"],
    ] {
        let o = fx.puck(&args);
        let e = err(&o);
        assert_eq!(code(&o), 2, "{args:?}: stderr={e}");
        assert!(e.contains("--plain"), "{args:?}: {e}");
        assert!(!e.contains("unexpected argument"), "{args:?}: {e}");
        assert!(!fx.log.exists(), "{args:?}: a launch happened");
        assert_eq!(fx.list_text().unwrap(), "homes = [\"repo-a\"]\n");
    }
}

/// R19: no `claude` on `PATH` is `launch-failed`, exit 3.
/// Catches: a `--plain` that swallows the resolution failure.
#[test]
fn r19_plain_with_no_claude_on_path_is_launch_failed() {
    let fx = Fx::new();
    let plain = plain_dir(&fx);
    let path = fx.path_of(&[&fx.tools]);
    let o = fx.puck_in(&["home", "--plain"], &plain, &path, &[]);
    expect_refused(&o, 3, "launch-failed");
    assert!(
        first_line(&o).starts_with("launch-failed: claude: "),
        "{}",
        err(&o)
    );
}

/// R19, §8: `puck home --help` lists `--plain` and no `--bare` (#4575: the
/// old name clashed with claude's minimal mode and has no alias).
/// Catches: a help that keeps the old flag name or lacks the new one.
#[test]
fn r19_help_names_plain_and_not_bare() {
    let fx = Fx::new();
    let o = fx.puck_in(
        &["home", "--help"],
        &fx.base.clone(),
        &fx.default_path(),
        &[],
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = out(&o);
    assert!(
        text.lines()
            .any(|l| l.trim_start().starts_with('-') && l.contains("--plain")),
        "no --plain entry in the help: {text}"
    );
    assert!(
        !text.contains("--bare"),
        "old flag name in the help: {text}"
    );
}

// ── Code-review additions: echo escaping, pattern cause, delete, deleted cwd ──

/// A refusal whose echo carried a hostile name: no ESC byte anywhere on
/// stderr, and the whole refusal is one line.
fn assert_echo_is_safe(o: &Output, tag: &str) {
    let e = err(o);
    assert!(!e.as_bytes().contains(&0x1b), "{tag}: raw ESC in {e:?}");
    assert_eq!(e.trim_end_matches('\n').lines().count(), 1, "{tag}: {e:?}");
}

/// R17/R1: a list name holding ESC or a newline is refused `home-file-invalid`
/// with the name escaped. Catches: a parse that echoes the name unescaped
/// (deleting `escaped` in that arm).
#[test]
fn r17_the_list_parse_escapes_a_hostile_name_in_its_refusal() {
    for (tag, body) in [
        ("esc", "homes = [\"a\\u001bb\"]\n"),
        ("newline", "homes = [\"a\\nb\"]\n"),
    ] {
        let fx = Fx::new();
        fx.seed_exclude();
        fs::write(fx.list_path(), body).unwrap();
        let o = fx.puck(&["home", "check"]);
        expect_refused(&o, 2, "home-file-invalid");
        assert_echo_is_safe(&o, tag);
    }
}

/// `create` of an ESC or newline name: `name-invalid`, echo escaped.
/// Catches: a refusal that echoes the raw argv name.
#[test]
fn r17_create_escapes_a_hostile_name_in_name_invalid() {
    for (tag, name) in [("esc", "a\x1bb"), ("newline", "a\nb")] {
        let fx = Fx::new();
        fx.seed_exclude();
        let o = fx.puck(&["home", "create", name]);
        expect_refused(&o, 2, "name-invalid");
        assert_echo_is_safe(&o, tag);
        assert!(!fx.log.exists(), "{tag}: launched");
    }
}

/// `adopt` of an ESC or newline name: `name-invalid`, echo escaped.
/// Catches: a refusal that echoes the raw argv name.
#[test]
fn r17_adopt_escapes_a_hostile_name_in_name_invalid() {
    for (tag, name) in [("esc", "a\x1bb"), ("newline", "a\nb")] {
        let fx = Fx::new();
        fx.seed_exclude();
        let o = fx.puck(&["home", "adopt", name]);
        expect_refused(&o, 2, "name-invalid");
        assert_echo_is_safe(&o, tag);
    }
}

/// The pattern-failure cause names the pattern: its first line holds
/// `[a-z0-9]`, for `create`, `adopt` and the list parse alike.
/// Catches: a pattern failure reworded to any text that drops the pattern.
#[test]
fn r17_a_pattern_failure_names_the_pattern() {
    let fx = Fx::new();
    fx.seed_exclude();
    for args in [["home", "create", "Feat-x"], ["home", "adopt", "Feat-x"]] {
        let o = fx.puck(&args);
        expect_refused(&o, 2, "name-invalid");
        assert!(first_line(&o).contains("[a-z0-9]"), "{args:?}: {}", err(&o));
    }
    fs::write(fx.list_path(), "homes = [\"Feat-x\"]\n").unwrap();
    let o = fx.puck(&["home", "check"]);
    expect_refused(&o, 2, "home-file-invalid");
    assert!(first_line(&o).contains("[a-z0-9]"), "{}", err(&o));
}

/// Lead's ruling: `delete`'s `not-a-home` flattens its echo as the launch
/// form does. A hostile name leaves no raw ESC, RLO or LS.
/// Catches: a `delete` that echoes the raw name.
#[test]
fn r17_delete_flattens_a_hostile_name_in_not_a_home() {
    for name in ["a\x1b[31mb", "a\u{202E}b", "a\u{2028}b", "a\nb"] {
        let fx = Fx::new();
        fx.seed_exclude();
        fx.write_list(&["repo-a"]);
        let o = fx.puck(&["home", "delete", name]);
        expect_refused(&o, 1, "not-a-home");
        let e = err(&o);
        for bad in ['\x1b', '\u{202E}', '\u{2028}'] {
            assert!(!e.contains(bad), "{name:?}: raw {bad:?} in {e:?}");
        }
        assert_eq!(
            e.trim_end_matches('\n').lines().count(),
            1,
            "{name:?}: {e:?}"
        );
    }
}

/// R19: `--plain` from a working directory that was removed under the process
/// (macOS allows removing a held cwd; the test builds it with a shell that
/// `cd`s in, removes the directory, then execs puck, and is inconclusive if
/// the removal is refused). The failure names the working directory and does
/// not blame `claude`. Catches: a `--plain` whose cwd failure reads
/// `launch-failed: claude: No such file or directory`.
#[test]
fn r19_plain_from_a_deleted_cwd_names_the_working_directory() {
    let fx = Fx::new();
    let gone = fx.base.join("gone");
    fs::create_dir_all(&gone).unwrap();
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg("cd \"$1\" && /bin/rmdir \"$1\" || exit 99; shift; exec \"$@\"")
        .arg("sh")
        .arg(&gone)
        .arg(fx.puck_exe())
        .args(["home", "--plain"])
        .current_dir(&fx.base)
        .env_clear()
        .env("HOME", &fx.home)
        .env("XDG_CONFIG_HOME", fx.home.join(".config"))
        .env("PATH", fx.default_path())
        .env("FAKE_CLAUDE_LOG", &fx.log)
        .stdin(Stdio::null());
    let o = {
        let _g = spawn_guard();
        cmd.output().unwrap()
    };
    assert_ne!(
        code(&o),
        99,
        "inconclusive: the platform refused to remove a held cwd"
    );
    let e = err(&o);
    assert_ne!(code(&o), 0, "{e}");
    assert!(e.contains("working directory"), "{e:?}");
    assert!(!e.contains("claude: "), "blames claude: {e:?}");
    assert!(!fx.log.exists(), "claude ran");
}

/// An empty name is refused `not-a-home`, exit 1 (only the exit and the id
/// are pinned).
/// Catches: an empty positional launching `main`, or a clap-level error.
#[test]
fn r17_an_empty_name_is_not_a_home() {
    let fx = Fx::new();
    fx.seed_exclude();
    let o = fx.puck(&["home", ""]);
    expect_refused(&o, 1, "not-a-home");
    assert!(!fx.log.exists());
}

// ─── Home hardening, delivery one: #4346 #4347 #4404 #4316 ──────────────────
//
// Written from `docs/specs/2026-10-16-puck-home.md` R9 (steps 2, 5, 6, 7), R21,
// S-HOME-7, S-HOME-27 to S-HOME-29 and §5, and `puck-merge.md` R37, before the
// build that satisfies them. Sanctioned reads, declared: `cmd/puck/home.rs`
// `probe_liveness` (that the probe's error text rides on a `liveness-unknown`
// refusal, which these tests do NOT assert on) and `cmd/puck/hook_reclaim.rs`
// `cwd_holders_excluding` (that `lsof` is run as `-a -d cwd -FpRn` and read as
// one `p`, `R` and `n` line per record, which the shims reproduce). Nothing else.
//
// Hazards: a `locked` entry that is a FIFO hangs `git worktree list` and a
// by-name read, so no fixture of that kind goes through `Fx::snapshot()` or the
// git CLI. Post-state is read with `symlink_metadata`, `read_dir` and plain file
// reads (`frozen`), and every run is bounded (`delete_h_bounded`, 20 s, the test
// failing on the bound). A FIFO is removed on drop so a later `git` cannot touch
// it. Mode-based tests restore the mode on drop and skip as root with a line.

/// `<common>/worktrees/h`: the registration of the home `h`.
fn reg_h(fx: &Fx) -> PathBuf {
    fx.root.join(".git/worktrees/h")
}

/// A landed, clean home `h` whose worktree holds an ignored
/// `.claude/agent-memory/x/n.md` with no primary copy: step (4) would write.
fn home_with_note(fx: &Fx) -> PathBuf {
    let wt = home_h(fx);
    put(&wt, ".claude/agent-memory/x/n.md", "note\n");
    wt
}

/// Removes a FIFO left at the path when the test ends, pass or fail.
struct FifoGuard(PathBuf);

impl Drop for FifoGuard {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.0).is_ok_and(|m| m.file_type().is_fifo()) {
            drop(fs::remove_file(&self.0));
        }
    }
}

/// What a refusal must leave as it found it, read without the git CLI and
/// without opening `locked` by name: every entry of the registration by its own
/// type (a link by its target, a FIFO as a FIFO, a regular file by its bytes),
/// the branch ref, the list, the worktree and the note in it, and whether the
/// primary holds a memory store at all.
fn frozen(fx: &Fx, wt: &Path) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    m.insert(
        "ref".to_string(),
        fs::read_to_string(fx.root.join(".git/refs/heads/worktree-h")).unwrap_or_default(),
    );
    m.insert("list".to_string(), fx.list_text().unwrap_or_default());
    m.insert("worktree".to_string(), wt.is_dir().to_string());
    m.insert(
        "worktree note".to_string(),
        format!(
            "{:?}",
            fs::read(wt.join(".claude/agent-memory/x/n.md")).ok()
        ),
    );
    m.insert(
        "primary store".to_string(),
        fs::symlink_metadata(store(&fx.root)).is_ok().to_string(),
    );
    for e in fs::read_dir(reg_h(fx)).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        let ft = fs::symlink_metadata(&p).unwrap().file_type();
        let what = if ft.is_symlink() {
            format!("link -> {:?}", fs::read_link(&p).unwrap())
        } else if ft.is_fifo() {
            "fifo".to_string()
        } else if ft.is_file() {
            format!("file {:?}", fs::read(&p).unwrap())
        } else if ft.is_dir() {
            "dir".to_string()
        } else {
            "other".to_string()
        };
        m.insert(
            format!("registration/{}", e.file_name().to_string_lossy()),
            what,
        );
    }
    m
}

/// S-HOME-27's shared body: `make` puts the unreadable entry at `locked`; the
/// run is bounded; it exits 3 `worktree-lock-unreadable`, never 101, harvests
/// nothing and leaves every entry of `frozen` as it was.
fn lock_unreadable_case(make: impl FnOnce(&Path)) {
    let fx = Fx::new();
    let wt = home_with_note(&fx);
    let locked = reg_h(&fx).join("locked");
    make(&locked);
    let _fifo = FifoGuard(locked);
    let before = frozen(&fx, &wt);
    let o = delete_h_bounded(&fx);
    assert_ne!(
        code(&o),
        101,
        "the run panicked instead of refusing: {}",
        err(&o)
    );
    expect_refused(&o, 3, "worktree-lock-unreadable");
    assert!(
        !store(&fx.root).exists(),
        "step (4) ran: the primary holds a memory store"
    );
    assert_eq!(frozen(&fx, &wt), before);
}

/// S-HOME-27, R9 step (2), `#4346`: `locked` is a FIFO. Catches a lock read by
/// name, or through libgit2's `is_locked`, before the handle is judged: the run
/// blocks on the FIFO and the 20 s bound fails the test.
#[test]
fn s_home_27_a_fifo_lock_is_exit_3_lock_unreadable_within_the_bound() {
    lock_unreadable_case(|locked| {
        let made = Command::new("mkfifo").arg(locked).status().unwrap();
        assert!(made.success(), "inconclusive: mkfifo failed");
    });
}

/// S-HOME-27, R9 step (2), `#4346`: `locked` is a dangling link. Catches a
/// read that reports it unlocked (`access(F_OK)` on the target): the run goes
/// on to harvest and remove the tree instead of refusing.
#[test]
fn s_home_27_a_dangling_link_lock_is_exit_3_lock_unreadable() {
    lock_unreadable_case(|locked| {
        symlink("/nonexistent-4346-target", locked).unwrap();
    });
}

/// S-HOME-27, R9 step (2), `#4346`: a regular `locked` whose bytes are not UTF-8,
/// naming pid 1 (alive, `EPERM`). Catches a decode that panics (exit 101) and a
/// lossy decode that reads pid 1 and refuses `worktree-in-use` (exit 1): the
/// bytes can be neither parsed nor written back, so the refusal is the
/// unreadable one.
#[test]
fn s_home_27_a_lock_that_is_not_utf8_is_exit_3_lock_unreadable_never_a_panic() {
    lock_unreadable_case(|locked| {
        fs::write(locked, b"claude session h (pid 1 start \xff)\n").unwrap();
    });
}

/// R9 step (2), `#4346`: `git worktree lock <wt>` with no reason leaves an empty
/// `locked`, the commonest real lock. It is a lock with no PID to parse:
/// exit 1 `lock-reason-unknown`, the file still empty, nothing changed.
/// Catches an empty file treated as unreadable (exit 3
/// `worktree-lock-unreadable`) and one treated as no lock (a deletion).
#[test]
fn r9_an_empty_lock_is_lock_reason_unknown_not_unreadable() {
    let fx = Fx::new();
    let wt = home_with_note(&fx);
    git(&fx.root, &["worktree", "lock", ".claude/worktrees/h"]);
    let locked = reg_h(&fx).join("locked");
    assert_eq!(
        fs::metadata(&locked).map(|m| (m.is_file(), m.len())).ok(),
        Some((true, 0)),
        "inconclusive: git did not leave an empty regular file"
    );
    let before = frozen(&fx, &wt);
    let o = delete_h_bounded(&fx);
    expect_refused(&o, 1, "lock-reason-unknown");
    assert_eq!(
        fs::metadata(&locked).map(|m| m.len()).ok(),
        Some(0),
        "the lock was changed"
    );
    assert!(!store(&fx.root).exists(), "step (4) ran");
    assert_eq!(frozen(&fx, &wt), before);
}

/// S-HOME-29 (`#4316`, black-box half), R9 step (6) and the failure handler:
/// `<common>/refs/heads` at mode 555, so the ref delete after both removals
/// fails. Exit 4 `branch-delete-failed`; the handler's lines are the true
/// state: no registration to lock, the directory and registration removed, the
/// branch kept at its tip, and the recovery that re-attaches it.
/// Catches a handler that prints the wrong state (`not completed`, `intact`,
/// `lock: restored`), drops a line, or names another tip.
#[test]
fn s_home_29_a_read_only_refs_heads_is_branch_delete_failed_with_the_true_state() {
    if is_root() {
        eprintln!("skipped: running as root, mode 555 does not stop the ref delete");
        return;
    }
    let fx = Fx::new();
    let wt = home_h(&fx);
    let reg = reg_h(&fx);
    let tip = fs::read_to_string(fx.root.join(".git/refs/heads/worktree-h"))
        .unwrap()
        .trim()
        .to_string();
    assert_eq!(tip.len(), 40, "inconclusive: the branch is not a loose ref");
    let o = {
        let _heads = Mode::set(&fx.root.join(".git/refs/heads"), 0o755, 0o555);
        delete_h_bounded(&fx)
    };
    expect_refused(&o, 4, "branch-delete-failed");
    let lines: Vec<String> = err(&o).lines().map(str::to_string).collect();
    for want in [
        "lock: gone with registration".to_string(),
        format!("directory: {} removed", wt.display()),
        format!("registration: {} removed", reg.display()),
        format!("tip: {tip}"),
        format!("current: {tip}"),
        format!(
            "recover: git -C {} worktree add {} worktree-h",
            fx.root.display(),
            wt.display()
        ),
    ] {
        assert!(lines.contains(&want), "no line {want:?} in:\n{}", err(&o));
    }
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("lock:")).count(),
        1,
        "{}",
        err(&o)
    );
    assert!(!wt.exists() && !reg.exists(), "the removals did not happen");
    assert_eq!(
        fs::read_to_string(fx.root.join(".git/refs/heads/worktree-h"))
            .unwrap()
            .trim(),
        tip,
        "the branch moved"
    );
    assert!(
        fx.list_text().unwrap().contains("\"h\""),
        "step (8) ran after an exit-4 refusal"
    );
}

// ─── R21 (`#4404`): the liveness probe proves it can see ────────────────────

/// A primary at `<tmp>/<name>` instead of `<tmp>/repo`, moved before any
/// worktree exists so no registration records the old path.
fn fx_at(name: &str) -> Fx {
    let mut fx = Fx::new();
    let moved = fx.base.join(name);
    fs::rename(&fx.root, &moved).unwrap();
    fx.root = moved;
    fx
}

/// A PATH whose first `lsof` is a shell script with the given body.
fn shim_path(fx: &Fx, body: &str) -> String {
    let dir = fx.base.join("shims");
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join("lsof");
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    fx.path_of(&[&dir, &fx.fakes, &fx.tools])
}

/// A live process holds a cwd in the landed, clean home `h`; the run, with this
/// PATH and environment, must be `liveness-unknown` (exit 3) and change nothing.
fn live_holder_probe_cannot_see(fx: &Fx, path: &str, env: &[(&str, &str)]) {
    let wt = home_h(fx);
    let _sleeper = Proc::sleeper(&wt);
    let before = fx.snapshot();
    let o = fx.puck_in(&["home", "delete", "h"], &fx.root.clone(), path, env);
    expect_refused(&o, 3, "liveness-unknown");
    assert!(
        wt.exists(),
        "the tree with a live process in it was removed"
    );
    assert_eq!(fx.snapshot(), before);
}

/// R21, S-HOME-28: the primary's path holds an ESC byte, which `lsof` prints as
/// `^[`, so the listing never names this root. Measured: the holder is then
/// missed and the tree removed. Catches a probe that reads "no record under the
/// root" as "nobody holds it".
#[test]
fn r21_a_primary_path_lsof_prints_differently_is_liveness_unknown() {
    let fx = fx_at("ro\u{1b}ot");
    let path = fx.default_path();
    live_holder_probe_cannot_see(&fx, &path, &[]);
}

/// R21, S-HOME-28: a non-ASCII primary under `LC_ALL=C`, which `lsof` inherits
/// and which rewrites every non-ASCII byte. Same hole, different cause.
#[test]
fn r21_a_non_ascii_primary_under_lc_all_c_is_liveness_unknown() {
    let fx = fx_at("caf\u{e9}");
    let path = fx.default_path();
    live_holder_probe_cannot_see(&fx, &path, &[("LC_ALL", "C")]);
}

/// R21: the same non-ASCII primary under a UTF-8 locale prints faithfully, so
/// the probe works and the live process is found: exit 1 `worktree-in-use`.
/// Catches an ASCII allowlist on the root (the spec's rejected design), which
/// would refuse a path the probe can see.
#[test]
fn r21_a_non_ascii_primary_under_utf8_is_still_probed_and_finds_the_holder() {
    let fx = fx_at("caf\u{e9}");
    let wt = home_h(&fx);
    let sleeper = Proc::sleeper(&wt);
    let o = fx.puck_in(
        &["home", "delete", "h"],
        &fx.root.clone(),
        &fx.default_path(),
        &[("LC_ALL", "en_US.UTF-8")],
    );
    expect_refused(&o, 1, "worktree-in-use");
    assert!(
        first_line(&o).contains(&sleeper.pid().to_string()),
        "{}",
        first_line(&o)
    );
    assert!(wt.exists());
}

/// R21 control, real `lsof`, a plain primary: exit 1 `worktree-in-use` naming
/// the sleeper. Without it the rows above would pass for any refusal at all.
#[test]
fn r21_control_a_plain_primary_with_real_lsof_finds_the_holder() {
    let fx = fx_at("plain");
    let wt = home_h(&fx);
    let sleeper = Proc::sleeper(&wt);
    let o = fx.puck(&["home", "delete", "h"]);
    expect_refused(&o, 1, "worktree-in-use");
    assert!(
        first_line(&o).contains(&sleeper.pid().to_string()),
        "{}",
        first_line(&o)
    );
    assert!(wt.exists());
}

/// R21 limb (a): a listing whose only record has another PID than the `lsof`
/// child's. Catches a build that drops limb (a): the shim then passes as
/// "nobody holds it" and the tree is deleted.
#[test]
fn r21_a_listing_with_no_record_of_the_child_is_liveness_unknown() {
    let fx = fx_at("plain");
    let path = shim_path(&fx, r#"printf 'p1\nR%s\nn%s\n' "$PPID" "$(pwd -P)""#);
    live_holder_probe_cannot_see(&fx, &path, &[]);
}

/// R21 limb (b): the child's own record, but its parent is not this process.
/// Catches a build that drops limb (b).
#[test]
fn r21_a_record_of_the_child_with_another_parent_is_liveness_unknown() {
    let fx = fx_at("plain");
    let path = shim_path(&fx, r#"printf 'p%s\nR1\nn%s\n' "$$" "$(pwd -P)""#);
    live_holder_probe_cannot_see(&fx, &path, &[]);
}

/// R21 limb (c): the child's own record, parent right, path not under the root.
/// Catches a build that drops limb (c).
#[test]
fn r21_a_record_of_the_child_that_does_not_name_the_root_is_liveness_unknown() {
    let fx = fx_at("plain");
    let path = shim_path(&fx, r#"printf 'p%s\nR%s\nn/elsewhere\n' "$$" "$PPID""#);
    live_holder_probe_cannot_see(&fx, &path, &[]);
}

/// R21: no self-record at all (`p1`, `R1`, `n/elsewhere`) is liveness-unknown.
/// Catches a build that treats a listing without its own record as a clean one.
#[test]
fn r21_a_listing_with_no_self_record_is_liveness_unknown() {
    let fx = fx_at("plain");
    let path = shim_path(&fx, r#"printf 'p1\nR1\nn/elsewhere\n'"#);
    live_holder_probe_cannot_see(&fx, &path, &[]);
}

/// R21 control for the limb shims: a listing meeting all three limbs and naming
/// no other holder is a clean answer, so the landed, clean home goes (exit 0).
/// Without it the limb rows would pass for a probe that always errs.
#[test]
fn r21_control_a_listing_meeting_all_three_limbs_is_a_clean_answer() {
    let fx = fx_at("plain");
    let wt = home_h(&fx);
    let _sleeper = Proc::sleeper(&wt);
    let path = shim_path(&fx, r#"printf 'p%s\nR%s\nn%s\n' "$$" "$PPID" "$(pwd -P)""#);
    let o = fx.puck_in(&["home", "delete", "h"], &fx.root.clone(), &path, &[]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(!wt.exists());
}

// ─── puck config: R16 reads DS-1 through the resolver (#4814, T5) ───────────────
//
// Written from `docs/specs/2026-11-19-puck-config.md` R-16 and R-1 criterion 5
// (its `puck home` half), before `puck home` read through the resolver.

/// R-16 criterion 1: a DS-1 also holding `stash_stops = 5` logs `maintain_env=1`.
/// Catches a build that still refuses every key but its own.
#[test]
fn r16_cfg_a_registry_key_beside_the_launch_key_is_admitted_and_ignored() {
    let fx = launch_fx();
    fx.write_cfg(format!("{KEY} = true\nstash_stops = 5\n"));
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(fx.maintain_env(), ["1"]);
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, "=1"));
}

/// Every registry key is admitted, whatever its type, and none changes the launch.
#[test]
fn r16_cfg_every_registry_key_is_admitted() {
    let fx = launch_fx();
    fx.write_cfg(format!(
        "stash_stops = 40\nstash_disable = true\nresume_guard_disable = true\n{KEY} = false\n"
    ));
    let o = launch_main_with(&fx, Some("1"));
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(fx.launched(), "the stand-in must have run");
    assert!(!fx.log_map().contains_key("maintain_env"));
    assert_launch_env_follows_launching(&o, &launch_env_line(&fx, " unset"));
}

/// R-16 criterion 2: `stash_stops = "5"` on line 3 beside the valid key exits 2
/// `home-config-invalid: <path>:3 <cause>`, the cause naming `stash_stops`, with
/// no launch; the same for each other registry row's wrong type.
#[test]
fn r16_cfg_a_wrong_type_in_another_row_refuses_at_its_line_naming_the_key() {
    for (key, bad) in [
        ("stash_stops", "\"5\""),
        ("stash_stops", "true"),
        ("stash_disable", "\"yes\""),
        ("stash_disable", "1"),
        ("resume_guard_disable", "\"no\""),
        ("resume_guard_disable", "0"),
    ] {
        let fx = launch_fx();
        fx.write_cfg(format!("{KEY} = true\n\n{key} = {bad}\n"));
        let o = launch_main_with(&fx, None);
        assert_config_invalid_at(&fx, &o, 3);
        // The type cause itself, which the pre-resolver build (an unknown key)
        // never produced: it refused these rows as ``unknown key `<key>` ``.
        let kind = if key == "stash_stops" {
            "an integer"
        } else {
            "a boolean"
        };
        assert_eq!(
            first_line(&o),
            format!(
                "home-config-invalid: {}:3 `{key}` must be {kind}",
                fx.cfg_path().display()
            ),
            "{key} = {bad}"
        );
    }
}

/// Warden L1: a newline in `HOME` cannot start a second stderr line after
/// `launch-env:`; the path in that line is escaped, as in every other refusal.
#[test]
fn r16_cfg_a_newline_in_home_cannot_split_the_launch_env_line() {
    let fx = launch_fx();
    let odd = fx.root.join("h\nm");
    let cfg = odd.join(".config").join(PLUGIN).join("home.toml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(&cfg, format!("{KEY} = true\n")).unwrap();
    let o = run(&fx, &["home", "main"], &fx.root.clone(), |c| {
        c.env("HOME", &odd);
    });
    assert_eq!(code(&o), 0, "{}", err(&o));
    let want = format!(
        "launch-env: {VAR}=1 ({})",
        cfg.display().to_string().replace('\n', "\\n")
    );
    assert!(
        err(&o).lines().any(|line| line == want),
        "want the whole line {want:?} in {:?}",
        err(&o)
    );
    for line in err(&o).lines() {
        assert!(!line.starts_with("m/"), "a split-off line: {line:?}");
    }
}

/// R-1 criterion 5 (the `puck home` half): all four keys set, with `stash_stops =
/// 987654`. The stand-in's logged argv and environment are non-empty and hold no
/// `987654`: no registry value reaches the process puck launches.
#[test]
fn r1_cfg_no_registry_value_reaches_the_launched_argv_or_environment() {
    let fx = launch_fx();
    fx.write_cfg(format!(
        "stash_stops = 987654\n{KEY} = true\nstash_disable = true\nresume_guard_disable = true\n"
    ));
    let o = launch_main_with(&fx, None);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let log = fx.log_map();
    let argv = log.get("arg").cloned().unwrap_or_default();
    let env = log.get("env").cloned().unwrap_or_default();
    assert!(!argv.is_empty(), "the logged argv is empty: {log:?}");
    assert!(!env.is_empty(), "the logged environment is empty");
    assert_eq!(fx.maintain_env(), ["1"]);
    for text in argv.iter().chain(env.iter()) {
        assert!(!text.contains("987654"), "{text}");
    }
}
