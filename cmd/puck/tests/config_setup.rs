// clippy.toml's allow-unwrap-in-tests reaches `#[test]` fns, not these fixture
// helpers (a separate integration-test crate root is not `#[cfg(test)]`-gated).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Black-box tests for `puck config setup`, the branches that land before `#4811`
//! (#4814, T18), written from `docs/specs/2026-11-19-puck-config.md` R-12 (criteria 1,
//! 3 and 8), R-15 (criterion 1, setup half) and R-11's seven patterns. Every run is of a
//! copy of the built `puck` in `<tmp>/bin/`, with a `brain` stand-in beside it that logs
//! its argv, under a throwaway `HOME`. Nothing here prompts: each run is either under a
//! pty that nothing answers or with no controlling terminal and stdin `/dev/null`.

#[path = "support/patterns.rs"]
mod patterns;
mod support;
use patterns::assert_matches_none_of_the_seven;

use std::fs;
use std::os::fd::{FromRawFd as _, OwnedFd};
use std::os::unix::fs::{FileTypeExt as _, PermissionsExt as _, symlink};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tempfile::TempDir;

/// Serialises fixture writes and spawns, so no pipe or write handle is inherited by a child
/// forked on a sibling test thread (`ETXTBSY` on the copied binary, a hung pty read).
static SPAWN: Mutex<()> = Mutex::new(());

fn spawn_guard() -> std::sync::MutexGuard<'static, ()> {
    SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// A sandbox: `<root>/home`, `<root>/bin/puck` (a copy of the built binary) and, when asked,
/// `<root>/bin/brain`, a stand-in that appends its argv to `<root>/brain.log`.
struct Sb {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    puck: PathBuf,
    log: PathBuf,
}

impl Sb {
    fn new(with_brain: bool) -> Self {
        let _g = spawn_guard();
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let bin = root.join("bin");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&bin).unwrap();
        let puck = bin.join("puck");
        // The helper writes no DS-2 here: each test builds the state it is about.
        fs::copy(support::puck(Some(&home), false).get_program(), &puck).unwrap();
        let log = root.join("brain.log");
        if with_brain {
            let brain = bin.join("brain");
            let script = format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit 0\n",
                log.display()
            );
            fs::write(&brain, script).unwrap();
            fs::set_permissions(&brain, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self {
            _tmp: tmp,
            root,
            home,
            puck,
            log,
        }
    }

    fn ds2(&self) -> PathBuf {
        self.home.join(".config").join("puck").join("brain.toml")
    }

    fn write_ds2(&self, bytes: &[u8]) {
        let path = self.ds2();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn write_ds2_naming(&self, database: &Path) {
        self.write_ds2(
            format!("[database]\npath = {:?}\n", database.display().to_string()).as_bytes(),
        );
    }

    /// DS-2 naming an existing regular file; returns that file.
    fn set_up_brain(&self) -> PathBuf {
        let db = self.root.join("brain.db");
        fs::write(&db, b"").unwrap();
        self.write_ds2_naming(&db);
        db
    }

    fn ds2_bytes(&self) -> Option<Vec<u8>> {
        fs::read(self.ds2()).ok()
    }

    /// Whether the `brain` stand-in was invoked.
    fn brain_invoked(&self) -> bool {
        self.log.exists()
    }

    fn command(&self, puck: &Path, home: Option<&Path>) -> Command {
        let mut cmd = Command::new(puck);
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .args(["config", "setup"])
            .current_dir(&self.root);
        if let Some(home) = home {
            cmd.env("HOME", home);
        }
        cmd
    }
}

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

/// `puck config setup` with no controlling terminal (`setsid`) and stdin `/dev/null`,
/// output to files, killed past 10 s.
fn run_no_tty(sb: &Sb, puck: &Path, home: Option<&Path>) -> Ran {
    let out = sb.root.join(".out");
    let err = sb.root.join(".err");
    let mut cmd = sb.command(puck, home);
    cmd.stdin(Stdio::null())
        .stdout(fs::File::create(&out).unwrap())
        .stderr(fs::File::create(&err).unwrap());
    // SAFETY: `new_session` runs between fork and exec and makes only async-signal-safe calls.
    unsafe { cmd.pre_exec(new_session) };
    let mut child = {
        let _g = spawn_guard();
        cmd.spawn().unwrap()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("puck config setup hung past 10 s");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ran {
        code: status.code().unwrap(),
        stdout: fs::read_to_string(out).unwrap(),
        stderr: fs::read_to_string(err).unwrap(),
    }
}

struct Pty {
    text: String,
    code: i32,
}

/// The child's side of a run with no controlling terminal: its own session, none attached.
fn new_session() -> std::io::Result<()> {
    // SAFETY: setsid takes no arguments and touches no memory.
    if unsafe { libc::setsid() } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// The child's side of the pty: its own session, the slave as the controlling terminal.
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

/// Reads whatever the master has within `ms`, appending to `buf`. `true` when it read bytes.
fn pump(master: i32, buf: &mut Vec<u8>, ms: i32) -> bool {
    let mut pfd = libc::pollfd {
        fd: master,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `pfd` is a valid pollfd for the duration of the call.
    let ready = unsafe { libc::poll(&raw mut pfd, 1, ms) };
    if ready <= 0 {
        return false;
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

/// `puck config setup` on a pty this function opens (24x80), the child's controlling
/// terminal. Nothing is ever written to the master: a run that asks anything waits for an
/// answer that never comes and is killed past 10 s, which fails the test on `finished`.
fn run_pty(sb: &Sb, puck: &Path, home: Option<&Path>) -> Pty {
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
    let mut cmd = sb.command(puck, home);
    cmd.stdin(Stdio::from(dup()))
        .stdout(Stdio::from(dup()))
        .stderr(Stdio::from(dup()));
    // SAFETY: `child_setup` runs between fork and exec and makes only async-signal-safe calls.
    unsafe { cmd.pre_exec(child_setup) };
    let mut child = cmd.spawn().unwrap();
    drop(cmd);
    // The parent keeps its slave fd until the child has exited and the master is drained:
    // on Darwin, output still queued when the last slave fd closes can be dropped, which
    // read as an empty refusal under load. There is no EOF to wait for, so the end is "the
    // child exited and a poll that began after the exit was seen found nothing more": the
    // exit is checked before each pump, so output written just before the exit is still read.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut bytes = Vec::new();
    let mut status = None;
    while Instant::now() < deadline {
        if status.is_none() {
            status = child.try_wait().unwrap();
        }
        let exit_seen_before_pump = status.is_some();
        let got = pump(master, &mut bytes, 50);
        if exit_seen_before_pump && !got {
            break;
        }
    }
    let finished = status.is_some();
    if !finished {
        drop(child.kill());
    }
    let status = child.wait().unwrap();
    // SAFETY: closing the slave this function opened.
    unsafe { libc::close(slave) };
    // SAFETY: closing the master this function opened.
    unsafe { libc::close(master) };
    assert!(
        finished,
        "puck config setup waited past 10 s on a pty nothing answers"
    );
    Pty {
        text: String::from_utf8_lossy(&bytes).replace("\r\n", "\n"),
        code: status.code().unwrap(),
    }
}

/// The whole of `text` is one line beginning `<id>: ` and ending in a newline.
fn assert_one_line_beginning(text: &str, id: &str) {
    assert!(text.starts_with(&format!("{id}: ")), "{text:?}");
    assert!(text.ends_with('\n'), "{text:?}");
    assert_eq!(text.matches('\n').count(), 1, "{text:?}");
}

/// What a refusal looks like from outside, with a terminal and without: the exit code, the
/// reason id first, and (pty) nothing written but that one line, so no prompt. The `brain`
/// stand-in is never invoked.
fn assert_refusal(sb: &Sb, home: Option<&Path>, id: &str, code: i32) {
    let plain = run_no_tty(sb, &sb.puck, home);
    assert_eq!(plain.code, code, "no terminal: {}", plain.stderr);
    assert!(plain.stdout.is_empty(), "{:?}", plain.stdout);
    assert!(
        plain.stderr.starts_with(&format!("{id}: ")),
        "no terminal: {:?}",
        plain.stderr
    );
    assert!(!sb.brain_invoked(), "no terminal: the stand-in was invoked");
    let tty = run_pty(sb, &sb.puck, home);
    assert_eq!(tty.code, code, "pty: {}", tty.text);
    assert_one_line_beginning(&tty.text, id);
    assert!(!sb.brain_invoked(), "pty: the stand-in was invoked");
}

// ---- R-12 criterion 1: the two asking branches refuse `brain-setup-pending` ----

/// R-12 c1: no DS-2, `brain` beside `puck`, under a pty: exit 1, nothing written but the
/// refusal (no prompt), the stand-in uninvoked, DS-2 still absent.
#[test]
fn r12_c1_no_ds2_under_a_pty_refuses_pending_without_a_prompt() {
    let sb = Sb::new(true);
    let tty = run_pty(&sb, &sb.puck, Some(&sb.home));
    assert_eq!(tty.code, 1, "{}", tty.text);
    assert_one_line_beginning(&tty.text, "brain-setup-pending");
    assert!(!sb.brain_invoked());
    assert_eq!(sb.ds2_bytes(), None);
}

/// R-12 c1: DS-2 naming a missing database, under a pty: the same, DS-2's bytes unchanged.
#[test]
fn r12_c1_a_missing_database_under_a_pty_refuses_pending_and_leaves_ds2() {
    let sb = Sb::new(true);
    sb.write_ds2_naming(&sb.root.join("not-there.db"));
    let before = sb.ds2_bytes();
    let tty = run_pty(&sb, &sb.puck, Some(&sb.home));
    assert_eq!(tty.code, 1, "{}", tty.text);
    assert_one_line_beginning(&tty.text, "brain-setup-pending");
    assert!(!sb.brain_invoked());
    assert_eq!(sb.ds2_bytes(), before);
}

/// R-9: ENOTDIR on the database path is `database-not-found`, so it asks, and refuses pending.
#[test]
fn r12_c1_a_database_path_through_a_file_refuses_pending() {
    let sb = Sb::new(true);
    let file = sb.root.join("plain-file");
    fs::write(&file, b"").unwrap();
    sb.write_ds2_naming(&file.join("brain.db"));
    let before = sb.ds2_bytes();
    let tty = run_pty(&sb, &sb.puck, Some(&sb.home));
    assert_eq!(tty.code, 1, "{}", tty.text);
    assert_one_line_beginning(&tty.text, "brain-setup-pending");
    assert!(!sb.brain_invoked());
    assert_eq!(sb.ds2_bytes(), before);
}

/// R-12 c1, no terminal and stdin `/dev/null`: the whole stderr is one line beginning
/// `brain-setup-pending: ` matching none of R-11's seven patterns (the control first), for
/// each of the two asking branches.
#[test]
fn r12_c1_with_no_terminal_the_whole_stderr_is_one_clean_pending_line() {
    for database_missing in [false, true] {
        let sb = Sb::new(true);
        if database_missing {
            sb.write_ds2_naming(&sb.root.join("not-there.db"));
        }
        let before = sb.ds2_bytes();
        let ran = run_no_tty(&sb, &sb.puck, Some(&sb.home));
        assert_eq!(ran.code, 1, "{}", ran.stderr);
        assert!(ran.stdout.is_empty(), "{:?}", ran.stdout);
        assert_one_line_beginning(&ran.stderr, "brain-setup-pending");
        assert_matches_none_of_the_seven(&ran.stderr);
        let expected = if database_missing {
            "brain has a config file, but the database it names is missing: tell the person to restore the database or correct the path it names; brain's getting-started steps would replace the config file"
        } else {
            "this command can't set brain up yet, and setting it up is the person's decision, not an agent's: tell the person, and leave the getting-started steps at https://github.com/prmanahan/brain to them"
        };
        assert_eq!(ran.stderr, format!("brain-setup-pending: {expected}\n"));
        assert_eq!(
            ran.stderr.contains("https://github.com/prmanahan/brain"),
            !database_missing
        );
        assert!(!sb.brain_invoked());
        assert_eq!(sb.ds2_bytes(), before);
    }
}

// ---- R-12 criterion 3: set up, and `brain` missing ----

/// R-12 c3 (first half): set up with no `brain` beside `puck` exits 0 printing the database
/// path, DS-2 unchanged. R-12 "Set up": nothing is checked or changed.
#[test]
fn r12_c3_set_up_with_no_brain_exits_0_and_prints_the_database_path() {
    let sb = Sb::new(false);
    let db = sb.set_up_brain();
    let before = sb.ds2_bytes();
    let ran = run_no_tty(&sb, &sb.puck, Some(&sb.home));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(ran.stdout, format!("{}\n", db.display()));
    assert_eq!(ran.stderr, "");
    assert_eq!(sb.ds2_bytes(), before);
}

/// R-12 c3 (second half): no DS-2 and no `brain`: exit 3 `brain-setup-missing` under a pty
/// and with no terminal, before any prompt, and not `brain-setup-pending` (the `brain`
/// check comes before the refusal).
#[test]
fn r12_c3_no_ds2_and_no_brain_exits_3_missing_with_and_without_a_terminal() {
    let sb = Sb::new(false);
    assert_refusal(&sb, Some(&sb.home), "brain-setup-missing", 3);
    assert_eq!(sb.ds2_bytes(), None);
}

/// R-12: the other asking branch checks `brain` first too.
#[test]
fn r12_c3_a_missing_database_and_no_brain_exits_3_missing() {
    let sb = Sb::new(false);
    sb.write_ds2_naming(&sb.root.join("not-there.db"));
    let before = sb.ds2_bytes();
    assert_refusal(&sb, Some(&sb.home), "brain-setup-missing", 3);
    assert_eq!(sb.ds2_bytes(), before);
}

/// R-12: "a `brain` binary beside `puck`" is a file: a directory named `brain` is missing.
#[test]
fn r12_a_directory_named_brain_is_no_brain_exit_3_missing() {
    let sb = Sb::new(false);
    fs::create_dir(sb.puck.parent().unwrap().join("brain")).unwrap();
    assert_refusal(&sb, Some(&sb.home), "brain-setup-missing", 3);
}

/// A `brain` whose `stat` fails for a reason other than absence (a symlink loop) is not
/// known to be absent: exit 3 `operational-failure`, not `brain-setup-missing`.
#[test]
fn r12_a_brain_that_cannot_be_statted_is_operational_failure_not_missing() {
    let sb = Sb::new(false);
    let brain = sb.puck.parent().unwrap().join("brain");
    symlink("brain", &brain).unwrap();
    assert_refusal(&sb, Some(&sb.home), "operational-failure", 3);
}

// ---- R-12 criterion 8: the eight cases, DS-2's bytes unchanged, the stand-in uninvoked ----

fn case_with_ds2(body: &[u8], id: &str, code: i32) {
    let sb = Sb::new(true);
    sb.write_ds2(body);
    assert_refusal(&sb, Some(&sb.home), id, code);
    assert_eq!(sb.ds2_bytes().as_deref(), Some(body));
}

#[test]
fn r12_c8_unparseable_ds2_exits_2_brain_config_invalid() {
    case_with_ds2(b"[database", "brain-config-invalid", 2);
}

#[test]
fn r12_c8_ds2_with_no_database_table_exits_2_brain_config_invalid() {
    case_with_ds2(b"[other]\nkey = 1\n", "brain-config-invalid", 2);
}

#[test]
fn r12_c8_a_non_string_path_exits_2_brain_config_invalid() {
    case_with_ds2(b"[database]\npath = 5\n", "brain-config-invalid", 2);
}

#[test]
fn r12_c8_a_relative_path_exits_2_brain_config_invalid() {
    case_with_ds2(
        b"[database]\npath = \"rel.db\"\n",
        "brain-config-invalid",
        2,
    );
}

#[test]
fn r12_c8_a_directory_at_the_database_path_exits_1_brain_database_invalid() {
    let sb = Sb::new(true);
    let dir = sb.root.join("a-directory");
    fs::create_dir(&dir).unwrap();
    sb.write_ds2_naming(&dir);
    let before = sb.ds2_bytes();
    assert_refusal(&sb, Some(&sb.home), "brain-database-invalid", 1);
    // R-12: "naming the path".
    let ran = run_no_tty(&sb, &sb.puck, Some(&sb.home));
    assert!(
        ran.stderr.contains(&dir.display().to_string()),
        "{:?}",
        ran.stderr
    );
    assert_eq!(sb.ds2_bytes(), before);
    assert!(dir.is_dir());
}

/// R-12: a non-asking branch never looks for `brain`: an unparseable DS-2 with no `brain`
/// beside `puck` is exit 2 `brain-config-invalid`, not exit 3 `brain-setup-missing`.
#[test]
fn r12_c8_a_non_asking_branch_with_no_brain_does_not_report_it_missing() {
    let sb = Sb::new(false);
    sb.write_ds2(b"[database");
    assert_refusal(&sb, Some(&sb.home), "brain-config-invalid", 2);
}

/// Positive control for every "the stand-in was not invoked" above: running the stand-in
/// makes its log appear, holding its argv.
#[test]
fn the_brain_stand_in_logs_when_it_is_run() {
    let sb = Sb::new(true);
    assert!(!sb.brain_invoked());
    let status = {
        let _g = spawn_guard();
        Command::new(sb.puck.parent().unwrap().join("brain"))
            .arg("probe")
            .status()
            .unwrap()
    };
    assert!(status.success());
    assert_eq!(fs::read_to_string(&sb.log).unwrap(), "probe\n");
}

/// Puts a directory back to mode 755 when dropped, so a failed assertion leaves a TempDir
/// that can still be removed.
struct RestoreMode(PathBuf);

impl Drop for RestoreMode {
    fn drop(&mut self) {
        drop(fs::set_permissions(
            &self.0,
            fs::Permissions::from_mode(0o755),
        ));
    }
}

/// DS-2 a FIFO with no writer: exit 3 `operational-failure` without blocking (the runner
/// kills a run past 10 s, which fails the test).
#[test]
fn r12_c8_a_fifo_for_ds2_exits_3_operational_failure_without_blocking() {
    let sb = Sb::new(true);
    let ds2 = sb.ds2();
    fs::create_dir_all(ds2.parent().unwrap()).unwrap();
    let c_path = std::ffi::CString::new(ds2.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: `c_path` is a valid NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
    assert_refusal(&sb, Some(&sb.home), "operational-failure", 3);
    assert!(fs::symlink_metadata(&ds2).unwrap().file_type().is_fifo());
}

/// `HOME` unset: exit 1 `no-usable-home`.
#[test]
fn r12_c8_home_unset_exits_1_no_usable_home() {
    let sb = Sb::new(true);
    assert_refusal(&sb, None, "no-usable-home", 1);
}

/// `HOME` set but empty or relative reads the same (R-9's `no-usable-home`).
#[test]
fn r12_c8_home_empty_or_relative_exits_1_no_usable_home() {
    let sb = Sb::new(true);
    assert_refusal(&sb, Some(Path::new("")), "no-usable-home", 1);
    assert_refusal(&sb, Some(Path::new("relative/home")), "no-usable-home", 1);
}

/// `path` under a directory at mode 000: exit 3 `operational-failure`, and no prompt.
/// Skipped as root, as R-9's case is.
#[test]
fn r12_c8_a_database_under_a_mode_000_directory_exits_3_operational_failure() {
    if is_root() {
        eprintln!("skipped: running as root");
        return;
    }
    let sb = Sb::new(true);
    let locked = sb.root.join("locked");
    fs::create_dir(&locked).unwrap();
    sb.write_ds2_naming(&locked.join("brain.db"));
    let before = sb.ds2_bytes();
    let _restore = RestoreMode(locked.clone());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    assert_refusal(&sb, Some(&sb.home), "operational-failure", 3);
    assert_eq!(sb.ds2_bytes(), before);
}

/// R-12 "DS-2 unreadable": a directory where DS-2 should be is a read error, exit 3.
#[test]
fn r12_ds2_that_is_a_directory_exits_3_operational_failure() {
    let sb = Sb::new(true);
    fs::create_dir_all(sb.ds2()).unwrap();
    assert_refusal(&sb, Some(&sb.home), "operational-failure", 3);
}

/// R-12 "DS-2 present but unparseable": bytes that are not UTF-8 are the same exit 2.
#[test]
fn r12_ds2_that_is_not_utf8_exits_2_brain_config_invalid() {
    case_with_ds2(b"[database]\npath = \"\xff\"\n", "brain-config-invalid", 2);
}

// ---- R-15 criterion 1, setup half: the locator is canonicalised ----

/// R-15 c1: `puck` run through a symlink in another directory, `brain` beside the symlink's
/// target only, no DS-2: exit 1 `brain-setup-pending`, not `brain-setup-missing`. Only on
/// macOS does this discriminate a locator that skips `canonicalize`: Linux's `current_exe`
/// (`/proc/self/exe`) is already resolved, so there the test passes either way.
#[test]
fn r15_c1_a_symlinked_puck_finds_the_brain_beside_its_target() {
    let sb = Sb::new(true);
    let other = sb.root.join("other");
    fs::create_dir(&other).unwrap();
    let link = other.join("puck");
    symlink(&sb.puck, &link).unwrap();
    assert!(!other.join("brain").exists());
    let ran = run_no_tty(&sb, &link, Some(&sb.home));
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert_one_line_beginning(&ran.stderr, "brain-setup-pending");
    let tty = run_pty(&sb, &link, Some(&sb.home));
    assert_eq!(tty.code, 1, "{}", tty.text);
    assert_one_line_beginning(&tty.text, "brain-setup-pending");
    assert!(!sb.brain_invoked());
}
