// Fixture helpers below unwrap/index freely; clippy.toml's test carve-outs cover
// only `#[test]` fn bodies (same carve-out as `retro.rs`).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "fixture helpers for puck floor check (#4548)"
)]

//! Black-box acceptance tests for `puck floor check` and this repository's smoke
//! gate (#4548, red phase), derived from `docs/specs/2026-11-03-repo-floor.md`
//! (R1-R3, R5-R9, scenarios S-1 to S-4). No implementation exists; none was read.
//!
//! Boundary: a COPY of the built `puck` sits in a tempdir and is spawned against real
//! git repositories and real justfiles built there (the spec's acceptance note 1).
//! Every spawn gets a fixture `HOME`, `GIT_CONFIG_GLOBAL`/`GIT_CONFIG_SYSTEM` pointed
//! at `/dev/null`, so no machine git config reaches a fixture. Every assertion is on
//! stdout/stderr text, exit code, or fixture-repo state read back with `git`.
//!
//! Sanctioned reads, declared:
//! - `justfile` and `scripts/test-ci-plugin-deps.py` of THIS repo, for the `just
//!   --dump --dump-format json` shape (`recipes.<name>.dependencies[].recipe`, `body`,
//!   `parameters[].name/default`) the R8 standing tests parse, and for the existing
//!   `ci-plugin` body the new `scripts/test-verify-smoke.py` line joins.
//! - `cmd/puck/tests/retro.rs` and `plugin_checks.rs` for the harness idiom, and
//!   `cmd/puck/Cargo.toml` for the dev-dependencies (no new one is added).
//! - `plugin-public/skills/dev-loop/SKILL.md` of THIS repo (R9 reads it at test time).
//!   No sibling repository is read at test time, and no implementation was read.
//!
//! Build prerequisite for the R8 stub runs: a verified `brain` at
//! `dist/brain` in the brain checkout (R-13: a green `just ci` on main in the new
//! repo); a missing or unverified one fails setup naming that path and
//! `scripts/brain-dist-check`.
//!
//! Stream: the spec does not say whether `FLOOR`/`GATE` lines go to stdout or stderr.
//! Lines are read from stdout and stderr together; see the report's gap list.
//!
//! Requirement map (one scenario per test fn, no ordering between them):
//! - R1  `r1_*`  order, HELD, GATE line, exit codes, not-a-repo, read-only, escaping
//! - R2  `r2_*`  claude-md
//! - R3  `r3_*`, S-1, S-2  hooks
//! - R5  `r5_*`, S-3, S-4  smoke read
//! - R6  `r6_*`  no-runnable
//! - R7  call-site seeded reds are per-adopting-repo and not testable from this repo
//!   (report: gaps)
//! - R8  `r8_*`  this repo's ci wiring and the four stub runs
//! - R9  `r9_*`  runtime text

#[path = "support/brain_dir.rs"]
mod brain_dir;
mod support;

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::TempDir;

const PATH_ENV: &str = "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

// ------------------------------------------------------------------ run result

struct Run {
    out: Output,
}

impl Run {
    fn all(&self) -> String {
        format!(
            "{}\n{}",
            String::from_utf8_lossy(&self.out.stdout),
            String::from_utf8_lossy(&self.out.stderr)
        )
    }

    fn code(&self) -> i32 {
        self.out.status.code().unwrap_or(-1)
    }

    fn expect_code(&self, want: i32) {
        assert_eq!(self.code(), want, "exit code; output was:\n{}", self.all());
    }

    /// Every `FLOOR `-prefixed line, in print order.
    fn floor_lines(&self) -> Vec<String> {
        self.all()
            .lines()
            .filter(|l| l.starts_with("FLOOR "))
            .map(str::to_owned)
            .collect()
    }

    fn gate_lines(&self) -> Vec<String> {
        self.all()
            .lines()
            .filter(|l| l.starts_with("GATE "))
            .map(str::to_owned)
            .collect()
    }

    /// The one `FLOOR <check> ...` line; panics (naming the output) when absent.
    fn line(&self, check: &str) -> String {
        let want = format!("FLOOR {check} ");
        let hits: Vec<String> = self
            .floor_lines()
            .into_iter()
            .filter(|l| l.starts_with(&want))
            .collect();
        assert_eq!(
            hits.len(),
            1,
            "expected exactly one `FLOOR {check} ` line; output was:\n{}",
            self.all()
        );
        hits[0].clone()
    }

    fn gate(&self) -> String {
        let g = self.gate_lines();
        assert_eq!(
            g.len(),
            1,
            "expected exactly one GATE line; output was:\n{}",
            self.all()
        );
        g[0].clone()
    }

    /// `FLOOR <check> <status> <reason> <detail>` as fields (detail kept whole).
    fn parts(&self, check: &str) -> (String, String, String) {
        let l = self.line(check);
        let mut it = l.splitn(5, ' ');
        it.next();
        it.next();
        let status = it.next().unwrap_or("").to_owned();
        let reason = it.next().unwrap_or("").to_owned();
        let detail = it.next().unwrap_or("").to_owned();
        (status, reason, detail)
    }

    fn assert_check(&self, check: &str, status: &str, reason: &str) {
        let (s, r, _) = self.parts(check);
        assert!(
            s == status && r == reason,
            "FLOOR {check}: want {status} {reason}, got `{}`; output was:\n{}",
            self.line(check),
            self.all()
        );
    }

    fn detail(&self, check: &str) -> String {
        self.parts(check).2
    }
}

fn gate_line(red: u32, undecided: u32, declared: u32) -> String {
    let verdict = if red > 0 || undecided > 0 {
        "FAIL"
    } else {
        "PASS"
    };
    format!(
        "GATE floor-partial {verdict} red={red} undecided={undecided} declared={declared} held=secret-scan"
    )
}

// ------------------------------------------------------------------ fixture

struct Sandbox {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    puck: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let bin = root.join("bin");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&bin).unwrap();
        let puck = bin.join("puck");
        fs::copy(support::puck(Some(&home), true).get_program(), &puck).unwrap();
        Self {
            _tmp: tmp,
            root,
            home,
            puck,
        }
    }

    fn cmd(&self, program: &Path) -> Command {
        let mut c = Command::new(program);
        c.env_clear()
            .env("PATH", PATH_ENV)
            .env("HOME", &self.home)
            .env("LANG", "C")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .stdin(Stdio::null());
        c
    }

    fn floor_in(&self, cwd: &Path, path_env: Option<&str>, args: &[&str]) -> Run {
        let mut c = self.cmd(&self.puck);
        c.current_dir(cwd).arg("floor").arg("check").args(args);
        if let Some(p) = path_env {
            c.env("PATH", p);
        }
        Run {
            out: c.output().unwrap(),
        }
    }
}

struct Repo {
    sb: Sandbox,
    root: PathBuf,
}

/// A justfile whose recipe `ci` holds the floor line and depends on a real
/// `verify-smoke`: the smallest tree on which `smoke` passes.
const JF_PASS: &str = "ci: verify-smoke\n    ./plugin/bin/puck floor check\n\nverify-smoke:\n    ./target/release/tool --go\n";
/// The head every S-4 fixture shares: root `ci` holds the floor line and reaches
/// `verify-smoke` by dependency.
const JF_HEAD: &str = "ci: verify-smoke\n    ./plugin/bin/puck floor check\n\n";
/// Root `ci` holds the floor line and calls nothing.
const JF_ROOT_ONLY: &str = "ci:\n    ./plugin/bin/puck floor check\n";

impl Repo {
    /// An initialised repo with nothing in it.
    fn empty() -> Self {
        let sb = Sandbox::new();
        let root = sb.root.join("repo");
        fs::create_dir_all(&root).unwrap();
        let r = Self { sb, root };
        r.git(&["init", "-q", "-b", "main"]);
        r
    }

    /// Tracked non-empty `CLAUDE.md` and a tracked passing justfile, committed.
    fn green() -> Self {
        let r = Self::empty();
        r.tracked("CLAUDE.md", "# project\n");
        r.tracked("justfile", JF_PASS);
        r.git(&["commit", "-q", "-m", "init"]);
        r
    }

    /// Tracked `CLAUDE.md` and a tracked justfile with the given text, committed.
    fn with_justfile(jf: &str) -> Self {
        let r = Self::empty();
        r.tracked("CLAUDE.md", "# project\n");
        r.tracked("justfile", jf);
        r.git(&["commit", "-q", "-m", "init"]);
        r
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn git_out(&self, args: &[&str]) -> Output {
        self.sb
            .cmd(Path::new("/usr/bin/git"))
            .current_dir(&self.root)
            .args(args)
            .output()
            .unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let o = self.git_out(args);
        assert!(
            o.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    fn write(&self, rel: &str, body: &str, mode: u32) {
        let p = self.path(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, body).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// Write at mode 0644 and `git add`.
    fn tracked(&self, rel: &str, body: &str) {
        self.tracked_mode(rel, body, 0o644);
    }

    fn tracked_mode(&self, rel: &str, body: &str, mode: u32) {
        self.write(rel, body, mode);
        self.git(&["add", "--", rel]);
    }

    fn set_hooks_path(&self, p: &Path) {
        self.git(&["config", "core.hooksPath", p.to_str().unwrap()]);
    }

    fn floor(&self, args: &[&str]) -> Run {
        self.sb.floor_in(&self.root, None, args)
    }

    fn floor_from(&self, sub: &str, args: &[&str]) -> Run {
        self.sb.floor_in(&self.path(sub), None, args)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            porcelain: self.git(&["status", "--porcelain"]),
            config: fs::read(self.path(".git/config")).unwrap(),
            objects: count_files(&self.path(".git/objects")),
            hooks: list_dir(&self.path(".git/hooks")),
            top: list_dir(&self.root),
        }
    }
}

#[derive(PartialEq, Debug)]
struct Snapshot {
    porcelain: String,
    config: Vec<u8>,
    objects: usize,
    hooks: BTreeSet<String>,
    top: BTreeSet<String>,
}

fn count_files(dir: &Path) -> usize {
    let mut n = 0;
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            n += count_files(&p);
        } else {
            n += 1;
        }
    }
    n
}

fn list_dir(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// A repo with a tracked `CLAUDE.md` and the given justfile text; returns the run.
fn smoke_of(jf: &str) -> Run {
    Repo::with_justfile(jf).floor(&[])
}

const HOOK_FAIL: &str = "#!/bin/sh\nexit 1\n";

// ======================================================================= R1

#[test]
fn r1_help_names_the_no_runnable_option() {
    // Positive control: the verb exists and takes the option the spec names.
    let sb = Sandbox::new();
    let out = sb
        .cmd(&sb.puck)
        .args(["floor", "check", "--help"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "puck floor check --help: {text}");
    assert!(text.contains("--no-runnable"), "help was:\n{text}");
}

#[test]
fn r1_prints_the_four_checks_in_order_then_the_gate_line_last() {
    // Given a repository, when floor check runs, then the lines print in the order
    // claude-md, hooks, secret-scan, smoke and the GATE line is last.
    let r = Repo::green();
    let run = r.floor(&[]);
    let order: Vec<String> = run
        .floor_lines()
        .iter()
        .map(|l| l.split(' ').nth(1).unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        order,
        ["claude-md", "hooks", "secret-scan", "smoke"],
        "output was:\n{}",
        run.all()
    );
    let all = run.all();
    let last = all.lines().rfind(|l| !l.trim().is_empty()).unwrap();
    assert!(last.starts_with("GATE floor-partial "), "last line: {last}");
}

#[test]
fn s2_all_three_checks_met_with_no_hook_at_all_passes_with_secret_scan_held() {
    // S-2 second half: a tree meeting all three checks and no hook at all.
    let r = Repo::green();
    let run = r.floor(&[]);
    run.assert_check("claude-md", "PASS", "-");
    run.assert_check("hooks", "PASS", "-");
    run.assert_check("smoke", "PASS", "-");
    let held = run.line("secret-scan");
    assert!(
        held.starts_with("FLOOR secret-scan HELD"),
        "held line: {held}"
    );
    assert!(held.contains("not checked"), "held line: {held}");
    assert_eq!(run.gate(), gate_line(0, 0, 0));
    run.expect_code(0);
}

#[test]
fn r1_secret_scan_held_is_counted_nowhere_when_everything_else_is_red() {
    // A repository with nothing: three REDs. HELD adds to neither red nor undecided.
    let r = Repo::empty();
    let run = r.floor(&[]);
    run.assert_check("claude-md", "RED", "no-claude-md");
    run.assert_check("smoke", "RED", "no-justfile");
    assert!(
        run.line("secret-scan")
            .starts_with("FLOOR secret-scan HELD")
    );
    assert_eq!(run.gate(), gate_line(2, 0, 0));
    run.expect_code(1);
}

#[test]
fn r1_red_makes_the_gate_fail_and_exits_1() {
    let r = Repo::green();
    fs::remove_file(r.path("CLAUDE.md")).unwrap();
    r.git(&["rm", "-q", "--cached", "CLAUDE.md"]);
    let run = r.floor(&[]);
    run.assert_check("claude-md", "RED", "no-claude-md");
    assert_eq!(run.gate(), gate_line(1, 0, 0));
    run.expect_code(1);
}

#[test]
fn r1_undecided_without_red_exits_2() {
    // A column-0 `mod` and no verify-smoke recipe: UNDECIDED, nothing RED.
    let run = smoke_of(&format!("mod tools\n\n{JF_ROOT_ONLY}"));
    run.assert_check("smoke", "UNDECIDED", "smoke-undecided");
    assert_eq!(run.gate(), gate_line(0, 1, 0));
    run.expect_code(2);
}

#[test]
fn r1_red_outranks_undecided_for_the_exit_code() {
    let r = Repo::with_justfile(&format!("mod tools\n\n{JF_ROOT_ONLY}"));
    r.git(&["rm", "-q", "--cached", "CLAUDE.md"]);
    let run = r.floor(&[]);
    run.assert_check("claude-md", "RED", "no-claude-md");
    run.assert_check("smoke", "UNDECIDED", "smoke-undecided");
    assert_eq!(run.gate(), gate_line(1, 1, 0));
    run.expect_code(1);
}

#[test]
fn r1_outside_a_work_tree_each_of_the_three_reads_undecided_not_a_repo() {
    let sb = Sandbox::new();
    let plain = sb.root.join("plain");
    fs::create_dir_all(&plain).unwrap();
    let mut c = sb.cmd(&sb.puck);
    c.current_dir(&plain)
        .args(["floor", "check"])
        .env("GIT_CEILING_DIRECTORIES", &sb.root);
    let run = Run {
        out: c.output().unwrap(),
    };
    run.assert_check("claude-md", "UNDECIDED", "not-a-repo");
    run.assert_check("hooks", "UNDECIDED", "not-a-repo");
    run.assert_check("smoke", "UNDECIDED", "not-a-repo");
    assert!(
        run.line("secret-scan")
            .starts_with("FLOOR secret-scan HELD")
    );
    assert_eq!(run.gate(), gate_line(0, 3, 0));
    run.expect_code(2);
}

#[test]
fn r1_with_git_unrunnable_each_of_the_three_reads_undecided_not_a_repo() {
    let r = Repo::green();
    let empty = r.sb.root.join("empty-path");
    fs::create_dir_all(&empty).unwrap();
    let run = r.sb.floor_in(&r.root, Some(empty.to_str().unwrap()), &[]);
    run.assert_check("claude-md", "UNDECIDED", "not-a-repo");
    run.assert_check("hooks", "UNDECIDED", "not-a-repo");
    run.assert_check("smoke", "UNDECIDED", "not-a-repo");
    assert_eq!(run.gate(), gate_line(0, 3, 0));
    run.expect_code(2);
}

#[test]
fn r1_changes_nothing_status_config_and_object_count_are_unchanged() {
    // The fixture carries every input the verb reads: an executable hook, a tracked
    // non-executable hook under the toplevel .githooks, a justfile, an untracked file.
    let r = Repo::green();
    r.write(".git/hooks/pre-commit", HOOK_FAIL, 0o755);
    r.tracked(".githooks/commit-msg", HOOK_FAIL);
    r.write("scratch.txt", "untracked\n", 0o644);
    let before = r.snapshot();
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
    assert_eq!(r.snapshot(), before, "fixture changed during floor check");
}

#[test]
fn r1_runs_no_hook_and_no_recipe() {
    // The fixture hooks and the recipes touch marker files; none may appear.
    let r = Repo::empty();
    let marker = r.sb.root.join("RAN");
    let touch = format!("#!/bin/sh\ntouch {}\n", marker.display());
    r.tracked("CLAUDE.md", "# p\n");
    r.tracked(
        "justfile",
        &format!(
            "ci: verify-smoke\n    ./plugin/bin/puck floor check\n    touch {m}\n\nverify-smoke:\n    touch {m}\n",
            m = marker.display()
        ),
    );
    r.git(&["commit", "-q", "-m", "init"]);
    for h in ["pre-commit", "commit-msg", "post-checkout", "pre-push"] {
        r.write(&format!(".git/hooks/{h}"), &touch, 0o755);
    }
    let run = r.floor(&[]);
    run.assert_check("smoke", "PASS", "-");
    assert!(!marker.exists(), "a hook or recipe ran during floor check");
}

#[test]
fn r1_spawns_only_git() {
    // The only program on PATH ahead of /usr/bin is a `git` shim that logs its argv and
    // execs the real git (#4548 fix round: replaces the deny-list of other names). Every
    // logged call must carry the two safety flags, and nothing else is shimmed.
    let r = Repo::green();
    let (path, log) = git_shim(&r);
    let run = r.sb.floor_in(&r.root, Some(&path), &[]);
    run.assert_check("smoke", "PASS", "-");
    let calls = fs::read_to_string(&log).unwrap_or_default();
    assert!(!calls.trim().is_empty(), "the git shim was never called");
    for call in calls.lines() {
        assert!(
            call.starts_with("--no-lazy-fetch -c core.fsmonitor=false "),
            "git call without both safety flags: `{call}`\nall calls:\n{calls}"
        );
    }
}

/// A PATH whose first entry holds a `git` that appends its argv to a log, then execs
/// the real git. Returns the PATH value and the log file.
fn git_shim(r: &Repo) -> (String, PathBuf) {
    let shim = r.sb.root.join("git-shim");
    fs::create_dir_all(&shim).unwrap();
    let log = r.sb.root.join("git-argv.log");
    let p = shim.join("git");
    fs::write(
        &p,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> {}\nexec /usr/bin/git \"$@\"\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    (format!("{}:/usr/bin", shim.display()), log)
}

#[test]
fn r1_a_configured_fsmonitor_hook_is_not_run() {
    // `git ls-files` runs `core.fsmonitor`; the verb must not (R1: runs no hook).
    let r = Repo::green();
    let marker = r.sb.root.join("FSMONITOR-RAN");
    let script = r.sb.root.join("fsm.sh");
    fs::write(
        &script,
        format!("#!/bin/sh\ntouch {}\nprintf ''\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    r.git(&["config", "core.fsmonitor", script.to_str().unwrap()]);
    // Positive control: git itself runs the hook for a plain `ls-files` here.
    r.git(&["ls-files"]);
    assert!(
        marker.exists(),
        "control failed: git did not run the fsmonitor fixture"
    );
    fs::remove_file(&marker).unwrap();
    let run = r.floor(&[]);
    run.assert_check("smoke", "PASS", "-");
    assert!(!marker.exists(), "floor check ran core.fsmonitor");
}

#[test]
fn r1_a_tracked_name_holding_a_newline_prints_on_one_line() {
    let r = Repo::green();
    r.tracked("x\nFLOOR claude-md PASS - forged/Cargo.toml", "[package]\n");
    let run = r.floor(&["--no-runnable", "library"]);
    run.assert_check("smoke", "RED", "runnable-has-manifest");
    let floor = run.floor_lines();
    assert_eq!(floor.len(), 4, "output was:\n{}", run.all());
    assert_eq!(run.gate_lines().len(), 1, "output was:\n{}", run.all());
    let forged = floor
        .iter()
        .filter(|l| l.starts_with("FLOOR claude-md "))
        .count();
    assert_eq!(forged, 1, "a tracked name forged a line:\n{}", run.all());
}

#[test]
fn r1_control_characters_in_a_printed_field_are_escaped() {
    let r = Repo::green();
    r.tracked("a\u{1b}[31mb\u{7}/Cargo.toml", "[package]\n");
    let run = r.floor(&["--no-runnable", "library"]);
    run.assert_check("smoke", "RED", "runnable-has-manifest");
    let bad: Vec<u8> = run
        .out
        .stdout
        .iter()
        .chain(run.out.stderr.iter())
        .copied()
        .filter(|b| (*b < 0x20 && *b != b'\n') || *b == 0x7f)
        .collect();
    assert!(bad.is_empty(), "raw control bytes printed: {bad:?}");
}

#[test]
fn r1_the_unsuffixed_gate_floor_line_is_retired() {
    // LD-2 retired `GATE floor`; only `GATE floor-partial` prints.
    let run = Repo::green().floor(&[]);
    assert!(run.gate().starts_with("GATE floor-partial "));
    assert!(
        run.all().lines().all(|l| !l.starts_with("GATE floor ")),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r1_the_held_probe_never_runs_so_its_reasons_never_print() {
    // R1: the secret-scan probe's reasons (no-pre-commit, scan-off, layer-1 only) are not built.
    let run = Repo::green().floor(&[]);
    let all = run.all();
    assert!(
        run.line("secret-scan")
            .starts_with("FLOOR secret-scan HELD")
    );
    for retired in ["no-pre-commit", "scan-off", "layer-1 only"] {
        assert!(!all.contains(retired), "`{retired}` printed:\n{all}");
    }
}

// ======================================================================= R2

#[test]
fn r2_tracked_non_empty_claude_md_at_the_toplevel_passes() {
    let run = Repo::green().floor(&[]);
    run.assert_check("claude-md", "PASS", "-");
}

#[test]
fn r2_the_toplevel_is_read_when_run_from_a_subdirectory() {
    let r = Repo::green();
    fs::create_dir_all(r.path("deep/er")).unwrap();
    let run = r.floor_from("deep/er", &[]);
    run.assert_check("claude-md", "PASS", "-");
}

#[test]
fn r2_absent_claude_md_is_red() {
    let r = Repo::green();
    r.git(&["rm", "-q", "-f", "CLAUDE.md"]);
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r2_untracked_claude_md_is_red() {
    let r = Repo::green();
    r.git(&["rm", "-q", "--cached", "CLAUDE.md"]);
    assert!(r.path("CLAUDE.md").is_file());
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r2_empty_claude_md_is_red() {
    let r = Repo::green();
    r.tracked("CLAUDE.md", "");
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r2_claude_md_only_in_a_subdirectory_is_red() {
    let r = Repo::green();
    r.git(&["rm", "-q", "-f", "CLAUDE.md"]);
    r.tracked("docs/CLAUDE.md", "# docs\n");
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

// ======================================================================= R3

#[test]
fn s1_tracked_commit_msg_at_100644_under_hooks_path_commits_yet_reds() {
    // Given a tracked commit-msg at 100644 under core.hooksPath, git commit exits 0
    // (git silently skips it) and the check reds hook-not-executable.
    let r = Repo::green();
    let dir = r.path(".githooks");
    r.set_hooks_path(&dir);
    r.tracked(".githooks/commit-msg", HOOK_FAIL);
    let commit = r.git_out(&["commit", "-q", "-m", "add the hook"]);
    assert_eq!(
        commit.status.code(),
        Some(0),
        "git commit: {}",
        String::from_utf8_lossy(&commit.stderr)
    );
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
    assert!(
        run.detail("hooks").contains("commit-msg"),
        "output was:\n{}",
        run.all()
    );
    assert_eq!(run.gate(), gate_line(1, 0, 0));
    run.expect_code(1);
}

#[test]
fn s2_hooks_path_naming_an_absent_directory_is_red_hooks_dir_missing() {
    let r = Repo::green();
    let gone = r.sb.root.join("no-such-hooks-dir");
    r.set_hooks_path(&gone);
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hooks-dir-missing");
    assert!(
        run.detail("hooks").contains(gone.to_str().unwrap()),
        "the configured path is not printed:\n{}",
        run.all()
    );
}

#[test]
fn r3_an_untracked_hook_this_user_cannot_execute_is_red_naming_its_path() {
    let r = Repo::green();
    r.write(".git/hooks/pre-commit", HOOK_FAIL, 0o644);
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
    assert!(
        run.detail("hooks").contains(".git/hooks/pre-commit"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r3_a_tracked_hook_in_the_toplevel_githooks_at_100644_is_red_without_hooks_path() {
    // `.githooks/` is read whether or not core.hooksPath points there.
    let r = Repo::green();
    r.tracked(".githooks/pre-push", HOOK_FAIL);
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
    assert!(
        run.detail("hooks").contains(".githooks/pre-push"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r3_the_index_mode_decides_not_the_disk_mode() {
    // Control for "keyed on the index mode": executable on disk, 100644 in the index.
    let r = Repo::green();
    r.tracked_mode(".githooks/commit-msg", HOOK_FAIL, 0o755);
    r.git(&["update-index", "--chmod=-x", ".githooks/commit-msg"]);
    assert_eq!(
        r.git(&["ls-files", "-s", ".githooks/commit-msg"])
            .split(' ')
            .next(),
        Some("100644")
    );
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
}

fn repo_a_tree(commit_msg_mode: u32) -> Repo {
    // Three hook-named entries under .githooks plus the
    // sourced-never-run secret-patterns.sh at 100644 on purpose. The spec names the
    // modes of commit-msg but not the other two entries; pre-commit and pre-push stand in.
    let r = Repo::green();
    r.set_hooks_path(&r.path(".githooks"));
    r.tracked_mode(".githooks/commit-msg", HOOK_FAIL, commit_msg_mode);
    r.tracked_mode(".githooks/pre-commit", HOOK_FAIL, 0o755);
    r.tracked_mode(".githooks/pre-push", HOOK_FAIL, 0o755);
    r.tracked_mode(".githooks/secret-patterns.sh", "PATTERNS=''\n", 0o644);
    r
}

#[test]
fn r3_repo_a_modes_red_on_commit_msg_alone() {
    let run = repo_a_tree(0o644).floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
    let d = run.detail("hooks");
    assert!(d.contains("commit-msg"), "output was:\n{}", run.all());
    assert!(!d.contains("pre-commit"), "output was:\n{}", run.all());
    assert!(!d.contains("pre-push"), "output was:\n{}", run.all());
    assert!(!d.contains("secret-patterns"), "output was:\n{}", run.all());
}

#[test]
fn r3_repo_a_modes_pass() {
    let run = repo_a_tree(0o755).floor(&[]);
    run.assert_check("hooks", "PASS", "-");
}

#[test]
fn r3_a_non_hook_name_at_100644_never_fires() {
    let r = Repo::green();
    r.write(".git/hooks/pre-commit.sample", HOOK_FAIL, 0o644);
    r.write(".git/hooks/commit-msg.bak", HOOK_FAIL, 0o644);
    r.write(".git/hooks/README", "x\n", 0o644);
    r.tracked(".githooks/secret-patterns.sh", "P=1\n");
    r.floor(&[]).assert_check("hooks", "PASS", "-");
}

#[test]
fn r3_pass_detail_holds_checked_zero_with_no_hook() {
    let run = Repo::green().floor(&[]);
    run.assert_check("hooks", "PASS", "-");
    assert!(
        run.detail("hooks").contains("checked=0"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r3_pass_detail_counts_the_hook_named_entries_read() {
    // Two hook-named entries and two non-hook names in .git/hooks: checked=2.
    let r = Repo::green();
    r.write(".git/hooks/pre-commit", HOOK_FAIL, 0o755);
    r.write(".git/hooks/commit-msg", HOOK_FAIL, 0o755);
    r.write(".git/hooks/pre-commit.sample", HOOK_FAIL, 0o644);
    r.write(".git/hooks/helper.sh", "x\n", 0o644);
    let run = r.floor(&[]);
    run.assert_check("hooks", "PASS", "-");
    assert!(
        run.detail("hooks").contains("checked=2"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r3_from_a_linked_worktree_the_common_dir_hooks_are_read() {
    // R3: `git rev-parse --git-path hooks` returns the common dir from a linked
    // worktree; a 644 hook there reds.
    let r = Repo::green();
    let wt = r.sb.root.join("wt");
    r.git(&["worktree", "add", "-q", wt.to_str().unwrap(), "-b", "lane"]);
    r.write(".git/hooks/pre-commit", HOOK_FAIL, 0o644);
    let run = r.sb.floor_in(&wt, None, &[]);
    run.assert_check("hooks", "RED", "hook-not-executable");
}

// ======================================================================= R5 / S-3 / S-4

fn body(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("    {l}\n")).collect()
}

fn with_recipe(header: &str, lines: &[&str]) -> String {
    format!("{JF_HEAD}{header}\n{}", body(lines))
}

#[test]
fn r5_no_justfile_is_red_no_justfile() {
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    r.floor(&[]).assert_check("smoke", "RED", "no-justfile");
}

#[test]
fn r5_a_justfile_without_a_verify_smoke_recipe_is_red_no_smoke_recipe() {
    smoke_of(JF_ROOT_ONLY).assert_check("smoke", "RED", "no-smoke-recipe");
}

#[test]
fn r5_a_reached_non_stub_verify_smoke_passes_recipe_reached_not_run() {
    let run = smoke_of(JF_PASS);
    run.assert_check("smoke", "PASS", "-");
    assert!(
        run.detail("smoke").contains("recipe reached, not run"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn s4_found_no_exit_message_over_a_header_with_quoted_defaults_and_a_dependency() {
    let jf = format!(
        "{JF_HEAD}[no-exit-message]\nverify-smoke a='x:y' b=\"z\": dep\n    ./bin/tool --go\n\ndep:\n    cargo build\n"
    );
    smoke_of(&jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s4_stub_if_true_echo_pass_else_fail_is_a_stub() {
    // A real repository's recipe text, header comments included (#4548 fix round).
    let jf = format!(
        "{JF_HEAD}{}",
        "# Verify: smoke tests\n# scaffold: real smoke gate lands in Task 27\nverify-smoke:\n    #!/usr/bin/env bash\n    set -euo pipefail\n    # scaffold: the `true` placeholder always passes; Task 27 swaps it for the real\n    # end-to-end smoke command. The FAIL branch holds the GATE contract shape\n    # (one GATE line + correct exit) so Task 27 only swaps the condition.\n    # NOTE: the FAIL branch is unreachable until Task 27 supplies a fallible command.\n    if true; then\n        echo \"GATE smoke PASS\"\n    else\n        echo \"GATE smoke FAIL\"\n        exit 1\n    fi\n"
    );
    smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
}

#[test]
fn s4_stub_one_line_if_true_then_echo_pass_fi_is_a_stub() {
    let jf = with_recipe("verify-smoke:", &["if true; then echo PASS; fi"]);
    smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
}

#[test]
fn s4_stub_empty_body_with_no_dependency_is_a_stub() {
    let jf = format!("{JF_HEAD}verify-smoke:\n");
    smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
}

#[test]
fn r5_stub_exit_1_is_a_stub() {
    // R7's walking-skeleton seed: a stub exiting 1.
    let jf = with_recipe("verify-smoke:", &["exit 1"]);
    smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
}

#[test]
fn r5_stub_lines_after_stripping_at_and_dash_are_still_no_ops() {
    let jf = with_recipe(
        "verify-smoke:",
        &["@echo smoke", "-true", "@printf ok", ":"],
    );
    smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
}

#[test]
fn s4_not_a_stub_echo_piped_into_the_target() {
    let jf = with_recipe("verify-smoke:", &["echo ok | target/x"]);
    smoke_of(&jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s4_not_a_stub_echo_of_a_command_substitution() {
    let jf = with_recipe("verify-smoke:", &["echo $(target/x --go)"]);
    smoke_of(&jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s4_not_a_stub_empty_body_with_a_dependency() {
    let jf = format!("{JF_HEAD}verify-smoke: build\n\nbuild:\n    cargo build\n");
    smoke_of(&jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn r5_a_no_op_line_beside_a_real_command_is_not_a_stub() {
    let jf = with_recipe("verify-smoke:", &["echo starting", "./target/x --go"]);
    smoke_of(&jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s4_pass_reaches_verify_smoke_through_just_chain_default() {
    // R5: `ci chain='_ci-verify-chain'` reaches the recipe through
    // `if just {{chain}}; then`, and the chain recipe calls `just verify-smoke`.
    let jf = "ci chain='_ci-verify-chain':\n    ./plugin/bin/puck floor check\n    if just {{chain}}; then\n        echo ok\n    else\n        exit 1\n    fi\n\n_ci-verify-chain:\n    cargo test\n    just verify-smoke\n\nverify-smoke:\n    cargo test -p host --test smoke_e2e\n";
    smoke_of(jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s4_pass_reaches_verify_smoke_by_at_just_under_no_exit_message() {
    // R5: reached by `@just verify-smoke` under `[no-exit-message]`; the recipe
    // runs `--version`, which R5 passes (and R7 fails).
    let jf = "[no-exit-message]\nci:\n    ./plugin/bin/puck floor check\n    @just verify-smoke\n\nverify-smoke:\n    @./target/debug/tool --version\n";
    smoke_of(jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s3_a_help_only_verify_smoke_passes_r5() {
    // S-3 first half: R5 passes a recipe running only `--help`.
    let jf = with_recipe("verify-smoke:", &["./target/debug/tool --help"]);
    smoke_of(&jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn s4_red_an_uncalled_recipe_is_not_in_gate_printing_the_root() {
    let jf = "zz-root:\n    ./plugin/bin/puck floor check\n\nverify-smoke:\n    ./target/x --go\n";
    let run = smoke_of(jf);
    run.assert_check("smoke", "RED", "smoke-not-in-gate");
    assert!(
        run.detail("smoke").contains("from zz-root"),
        "the root is not printed:\n{}",
        run.all()
    );
}

#[test]
fn s4_red_a_recipe_named_only_in_a_comment_is_not_in_gate() {
    let jf = "ci:\n    ./plugin/bin/puck floor check\n    # just verify-smoke\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "RED", "smoke-not-in-gate");
}

#[test]
fn r5_the_root_is_the_recipe_holding_the_floor_line_not_ci() {
    // ci reaches verify-smoke, but the floor line sits in `gate`, which does not.
    let jf = "ci: verify-smoke\n    echo ci\n\nzz-root:\n    puck floor check\n\nverify-smoke:\n    ./target/x --go\n";
    let run = smoke_of(jf);
    run.assert_check("smoke", "RED", "smoke-not-in-gate");
    assert!(
        run.detail("smoke").contains("from zz-root"),
        "{}",
        run.all()
    );
}

#[test]
fn r5_a_floor_line_in_a_comment_does_not_make_a_root() {
    // The only floor line is a comment, so the root falls back to `ci`.
    let jf = "ci: verify-smoke\n    echo ci\n\ngate:\n    # puck floor check\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn r5_with_no_floor_line_and_no_ci_the_root_is_check() {
    let jf = "check: verify-smoke\n    echo check\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn r5_the_floor_line_ignores_any_path_prefix() {
    let jf = "gate: verify-smoke\n    /abs/path/to/bin/puck floor check\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn r5_a_transitive_dependency_and_body_call_chain_reaches_verify_smoke() {
    let jf = "ci: a\n    ./plugin/bin/puck floor check\n\na: b\n    echo a\n\nb:\n    just verify-smoke\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "PASS", "-");
}

#[test]
fn r5_a_stub_is_judged_before_reachability_first_match_wins() {
    // An unreached stub: smoke-stub precedes smoke-not-in-gate in the stated order.
    let jf = format!("{JF_ROOT_ONLY}\nverify-smoke:\n    exit 1\n");
    smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
}

#[test]
fn s4_undecided_just_param_with_no_default_resolves_to_no_name() {
    let jf = "ci chain:\n    ./plugin/bin/puck floor check\n    just {{chain}}\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "UNDECIDED", "smoke-undecided");
}

#[test]
fn s4_undecided_a_column_0_mod_and_no_recipe() {
    let jf = format!("mod tools\n\n{JF_ROOT_ONLY}");
    smoke_of(&jf).assert_check("smoke", "UNDECIDED", "smoke-undecided");
}

#[test]
fn r5_undecided_a_column_0_import_and_a_recipe_not_reached() {
    let jf = "import 'common.just'\n\nci:\n    ./plugin/bin/puck floor check\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "UNDECIDED", "smoke-undecided");
}

#[test]
fn s4_red_import_only_in_a_comment_is_no_smoke_recipe() {
    let jf = format!("# import 'common.just'\n{JF_ROOT_ONLY}");
    smoke_of(&jf).assert_check("smoke", "RED", "no-smoke-recipe");
}

#[test]
fn s4_red_import_only_in_a_python_body_is_no_smoke_recipe() {
    let jf = format!("{JF_ROOT_ONLY}\nhelper:\n    #!/usr/bin/env python3\n    import os\n");
    smoke_of(&jf).assert_check("smoke", "RED", "no-smoke-recipe");
}

#[test]
fn r5_the_word_mod_in_a_recipe_body_is_no_smoke_recipe_not_undecided() {
    let jf = "ci:\n    ./plugin/bin/puck floor check\n    echo mod\n";
    smoke_of(jf).assert_check("smoke", "RED", "no-smoke-recipe");
}

#[test]
fn r5_the_nearest_justfile_from_cwd_up_to_the_toplevel_is_read() {
    // sub/justfile has no verify-smoke; the toplevel one passes. Run from sub: RED.
    let r = Repo::green();
    r.tracked("sub/justfile", JF_ROOT_ONLY);
    r.floor_from("sub", &[])
        .assert_check("smoke", "RED", "no-smoke-recipe");
}

#[test]
fn r5_a_justfile_above_cwd_is_found_from_a_subdirectory() {
    let r = Repo::green();
    fs::create_dir_all(r.path("sub")).unwrap();
    r.floor_from("sub", &[]).assert_check("smoke", "PASS", "-");
}

// ======================================================================= R6

#[test]
fn r6_no_runnable_prints_the_declared_line_and_counts_it() {
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    let run = r.floor(&["--no-runnable", "docs only"]);
    assert_eq!(
        run.line("smoke"),
        "FLOOR smoke DECLARED no-runnable docs only"
    );
    assert_eq!(run.gate(), gate_line(0, 0, 1));
    run.expect_code(0);
}

#[test]
fn r6_the_declared_line_prints_on_every_run() {
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    let first = r.floor(&["--no-runnable", "docs only"]);
    let second = r.floor(&["--no-runnable", "docs only"]);
    assert_eq!(first.line("smoke"), second.line("smoke"));
    assert_eq!(
        second.line("smoke"),
        "FLOOR smoke DECLARED no-runnable docs only"
    );
}

#[test]
fn r6_a_blank_reason_is_a_usage_error() {
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    let run = r.floor(&["--no-runnable", ""]);
    let all = run.all();
    run.expect_code(2);
    assert!(
        all.contains("no-runnable"),
        "stderr should name the option:\n{all}"
    );
    assert!(
        !all.contains("unrecognized subcommand"),
        "verb absent:\n{all}"
    );
    assert!(
        run.gate_lines().is_empty(),
        "a usage error prints no GATE line:\n{all}"
    );
}

fn manifest_is_red(rel: &str) {
    let r = Repo::green();
    r.tracked(rel, "x\n");
    let run = r.floor(&["--no-runnable", "docs only"]);
    run.assert_check("smoke", "RED", "runnable-has-manifest");
    assert!(
        run.detail("smoke").contains(rel),
        "the manifest path is not printed:\n{}",
        run.all()
    );
}

#[test]
fn r6_cargo_toml_at_the_root_with_no_runnable_is_red() {
    manifest_is_red("Cargo.toml");
}

#[test]
fn r6_package_json_nested_deep_with_no_runnable_is_red() {
    manifest_is_red("web/app/package.json");
}

#[test]
fn r6_go_mod_with_no_runnable_is_red() {
    manifest_is_red("go.mod");
}

#[test]
fn r6_pyproject_toml_with_no_runnable_is_red() {
    manifest_is_red("tools/pyproject.toml");
}

#[test]
fn r6_an_untracked_manifest_does_not_red_the_declaration() {
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    r.write("Cargo.toml", "[package]\n", 0o644);
    let run = r.floor(&["--no-runnable", "docs only"]);
    run.assert_check("smoke", "DECLARED", "no-runnable");
}

// ======================================================================= R8

fn just_dump() -> Value {
    let out = Command::new("just")
        .current_dir(repo_root())
        .args(["--dump", "--dump-format", "json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "just --dump: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn recipe(dump: &Value, name: &str) -> Value {
    let r = &dump["recipes"][name];
    assert!(!r.is_null(), "justfile has no `{name}` recipe");
    r.clone()
}

fn dep_names(r: &Value) -> Vec<String> {
    r["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["recipe"].as_str().unwrap().to_owned())
        .collect()
}

/// Body lines with interpolations dropped, fragments joined.
fn body_lines(r: &Value) -> Vec<String> {
    r["body"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            line.as_array()
                .unwrap()
                .iter()
                .filter_map(|frag| frag.as_str())
                .collect::<String>()
        })
        .collect()
}

#[test]
fn r8_ci_full_lists_verify_smoke_after_ci_plugin() {
    // #4574: `ci` runs the skip check, then `just ci-full`, which holds the dependency list.
    let d = just_dump();
    let deps = dep_names(&recipe(&d, "ci-full"));
    let plugin = deps.iter().position(|n| n == "ci-plugin");
    let smoke = deps.iter().position(|n| n == "verify-smoke");
    assert!(plugin.is_some(), "ci-full deps: {deps:?}");
    assert!(
        smoke.is_some() && smoke > plugin,
        "ci-full must list verify-smoke after ci-plugin; deps: {deps:?}"
    );
}

#[test]
fn r8_ci_body_calls_ci_full() {
    let d = just_dump();
    let lines = body_lines(&recipe(&d, "ci"));
    assert!(
        lines
            .iter()
            .any(|l| l.trim_start_matches(['@', ' ']) == "just ci-full"),
        "ci body must call `just ci-full`; body: {lines:?}"
    );
}

/// The gate line a `ci` body must hold. `@` (quiet) is allowed; `-` is just's
/// ignore-errors mark and would let `ci` go green on every RED, so it is not.
fn is_gate_line(l: &str) -> bool {
    l.trim_start_matches(['@', ' ']) == "./plugin/bin/puck floor check"
}

#[test]
fn r8_ci_holds_the_floor_check_line_on_plugin_bin() {
    let d = just_dump();
    let lines = body_lines(&recipe(&d, "ci"));
    assert!(lines.iter().any(|l| is_gate_line(l)), "ci body: {lines:?}");
}

#[test]
fn r8_the_gate_line_pin_rejects_the_ignore_errors_form() {
    assert!(is_gate_line("./plugin/bin/puck floor check"));
    assert!(is_gate_line("@./plugin/bin/puck floor check"));
    assert!(!is_gate_line("-./plugin/bin/puck floor check"));
    assert!(!is_gate_line("@-./plugin/bin/puck floor check"));
}

#[test]
fn r8_ci_full_calls_verify_smoke_with_its_defaults_only() {
    let d = just_dump();
    for dep in recipe(&d, "ci-full")["dependencies"].as_array().unwrap() {
        if dep["recipe"] == "verify-smoke" {
            assert!(
                dep["arguments"].as_array().unwrap().is_empty(),
                "ci-full passes arguments to verify-smoke: {dep}"
            );
        }
    }
}

#[test]
fn r8_verify_smoke_takes_the_binaries_as_parameters_defaulting_to_plugin_bin() {
    let d = just_dump();
    let r = recipe(&d, "verify-smoke");
    let params = r["parameters"].as_array().unwrap();
    assert!(params.len() >= 2, "parameters: {params:?}");
    for p in params {
        let default = p["default"].to_string();
        assert!(
            default.contains("plugin/bin"),
            "parameter {} defaults to {default}, not plugin/bin",
            p["name"]
        );
    }
}

#[test]
fn r8_verify_smoke_has_no_stage_plugin_dependency_direct_or_transitive() {
    let d = just_dump();
    let mut seen = BTreeSet::new();
    let mut todo = dep_names(&recipe(&d, "verify-smoke"));
    while let Some(n) = todo.pop() {
        if seen.insert(n.clone()) {
            todo.extend(dep_names(&recipe(&d, &n)));
        }
    }
    assert!(
        !seen.contains("stage-plugin"),
        "verify-smoke reaches stage-plugin via {seen:?}"
    );
}

#[test]
fn r8_ci_plugin_runs_the_standing_verify_smoke_test_script() {
    let d = just_dump();
    let lines = body_lines(&recipe(&d, "ci-plugin"));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("scripts/test-verify-smoke.py")),
        "ci-plugin body does not run scripts/test-verify-smoke.py: {lines:?}"
    );
    assert!(repo_root().join("scripts/test-verify-smoke.py").is_file());
}

/// Positional argument order for `just verify-smoke`: puck first or brain first,
/// read from the parameter names. The spec fixes neither name nor order.
fn smoke_arg_order() -> (usize, usize) {
    let d = just_dump();
    let r = recipe(&d, "verify-smoke");
    let names: Vec<String> = r["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect();
    let at = |needle: &str| {
        names
            .iter()
            .position(|n| n.contains(needle))
            .unwrap_or_else(|| panic!("no parameter naming `{needle}`: {names:?}"))
    };
    (at("puck"), at("brain"))
}

struct Stubs {
    _sb: Sandbox,
    fail: PathBuf,
    silent: PathBuf,
    real_puck: PathBuf,
    real_brain: PathBuf,
}

fn stubs() -> Stubs {
    let sb = Sandbox::new();
    let mk = |name: &str, code: i32| {
        let p = sb.root.join(name);
        fs::write(&p, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    let fail = mk("stub-exit-1", 1);
    let silent = mk("stub-silent-exit-0", 0);
    let real_puck = PathBuf::from(support::puck(Some(&sb.home), true).get_program());
    let real_brain = real_brain_for(&brain_dir::checkout(&real_home()));
    Stubs {
        _sb: sb,
        fail,
        silent,
        real_puck,
        real_brain,
    }
}

fn run_verify_smoke(puck: &Path, brain: &Path) -> Run {
    let (pi, bi) = smoke_arg_order();
    let mut args = [String::new(), String::new()];
    args[pi] = puck.display().to_string();
    args[bi] = brain.display().to_string();
    let out = Command::new("just")
        .current_dir(repo_root())
        .arg("verify-smoke")
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Run { out }
}

fn assert_stub_run_fails(run: &Run) {
    assert_ne!(run.code(), 0, "a stub passed the gate:\n{}", run.all());
    assert!(
        run.all().contains("verify-smoke"),
        "the failure does not name verify-smoke:\n{}",
        run.all()
    );
}

fn need_brain(s: &Stubs) {
    assert!(
        s.real_brain.is_file(),
        "fixture setup: {} is not a file - run `scripts/brain-dist-check` (R-10)",
        s.real_brain.display()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_stub_puck_exiting_1_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    assert_stub_run_fails(&run_verify_smoke(&s.fail, &s.real_brain));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_silent_stub_puck_exiting_0_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    assert_stub_run_fails(&run_verify_smoke(&s.silent, &s.real_brain));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_stub_brain_exiting_1_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    assert_stub_run_fails(&run_verify_smoke(&s.real_puck, &s.fail));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_silent_stub_brain_exiting_0_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    assert_stub_run_fails(&run_verify_smoke(&s.real_puck, &s.silent));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_the_real_pair_passes_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    let run = run_verify_smoke(&s.real_puck, &s.real_brain);
    run.expect_code(0);
}

// ======================================================================= fix round (#4548)

/// Tracked symlink `CLAUDE.md -> target` (mode 120000), committed over a green repo.
fn claude_md_symlink(target: &str, write: Option<(&str, &str)>) -> Repo {
    let r = Repo::green();
    r.git(&["rm", "-q", "-f", "CLAUDE.md"]);
    if let Some((rel, body)) = write {
        r.tracked(rel, body);
    }
    std::os::unix::fs::symlink(target, r.path("CLAUDE.md")).unwrap();
    r.git(&["add", "--", "CLAUDE.md"]);
    assert_eq!(
        r.git(&["ls-files", "-s", "CLAUDE.md"]).split(' ').next(),
        Some("120000")
    );
    r
}

#[test]
fn r2_a_tracked_symlink_to_a_non_empty_regular_file_passes() {
    let r = claude_md_symlink("docs/real.md", Some(("docs/real.md", "# real\n")));
    r.floor(&[]).assert_check("claude-md", "PASS", "-");
}

#[test]
fn r2_a_tracked_symlink_to_nothing_is_red() {
    let r = claude_md_symlink("docs/gone.md", None);
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r2_a_tracked_symlink_to_a_directory_is_red() {
    let r = claude_md_symlink("docs", Some(("docs/x.md", "x\n")));
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r2_a_tracked_symlink_to_a_whitespace_only_file_is_red() {
    let r = claude_md_symlink("docs/blank.md", Some(("docs/blank.md", " \n\t\n")));
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r2_a_whitespace_only_claude_md_is_red() {
    let r = Repo::green();
    r.tracked("CLAUDE.md", "  \n\t \r\n\n");
    r.floor(&[])
        .assert_check("claude-md", "RED", "no-claude-md");
}

#[test]
fn r3_a_tracked_executable_githooks_hook_with_no_hooks_path_is_not_wired() {
    // A fresh clone: the hook is tracked and executable, git never looks there.
    let r = Repo::green();
    r.tracked_mode(".githooks/pre-commit", HOOK_FAIL, 0o755);
    let run = r.floor(&[]);
    run.assert_check("hooks", "RED", "hook-not-wired");
    assert!(
        run.detail("hooks").contains(".githooks/pre-commit"),
        "output was:\n{}",
        run.all()
    );
    assert_eq!(run.gate(), gate_line(1, 0, 0));
    run.expect_code(1);
}

#[test]
fn s1_a_fresh_clone_of_a_repo_with_tracked_githooks_reds_not_wired() {
    let src = Repo::green();
    src.set_hooks_path(&src.path(".githooks"));
    // A passing hook: the source repo's own `git commit` runs it.
    src.tracked_mode(".githooks/commit-msg", "#!/bin/sh\nexit 0\n", 0o755);
    src.git(&["commit", "-q", "-m", "hooks"]);
    src.floor(&[]).assert_check("hooks", "PASS", "-");
    let dst = src.sb.root.join("clone");
    let o = src
        .sb
        .cmd(Path::new("/usr/bin/git"))
        .current_dir(&src.sb.root)
        .args(["clone", "-q", src.root.to_str().unwrap(), "clone"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let run = src.sb.floor_in(&dst, None, &[]);
    run.assert_check("hooks", "RED", "hook-not-wired");
}

#[test]
fn r3_a_same_named_executable_copy_in_the_effective_dir_wires_it() {
    let r = Repo::green();
    r.tracked_mode(".githooks/pre-commit", HOOK_FAIL, 0o755);
    r.write(".git/hooks/pre-commit", HOOK_FAIL, 0o755);
    r.floor(&[]).assert_check("hooks", "PASS", "-");
}

#[test]
fn r3_a_hooks_path_elsewhere_without_the_hook_leaves_githooks_not_wired() {
    let r = Repo::green();
    let other = r.sb.root.join("other-hooks");
    fs::create_dir_all(&other).unwrap();
    r.set_hooks_path(&other);
    r.tracked_mode(".githooks/pre-push", HOOK_FAIL, 0o755);
    r.floor(&[]).assert_check("hooks", "RED", "hook-not-wired");
}

#[test]
fn r3_a_hooks_dir_it_cannot_read_is_undecided_check_failed() {
    let r = Repo::green();
    let hooks = r.path(".git/hooks");
    fs::set_permissions(&hooks, fs::Permissions::from_mode(0o000)).unwrap();
    let run = r.floor(&[]);
    fs::set_permissions(&hooks, fs::Permissions::from_mode(0o755)).unwrap();
    run.assert_check("hooks", "UNDECIDED", "check-failed");
    assert_eq!(run.gate(), gate_line(0, 1, 0));
    run.expect_code(2);
}

#[test]
fn r5_a_tracked_justfile_missing_from_disk_is_undecided_check_failed() {
    let r = Repo::green();
    fs::remove_file(r.path("justfile")).unwrap();
    let run = r.floor(&[]);
    run.assert_check("smoke", "UNDECIDED", "check-failed");
    assert_eq!(run.gate(), gate_line(0, 1, 0));
    run.expect_code(2);
}

#[test]
fn r5_a_tracked_justfile_that_is_a_fifo_is_undecided_not_a_hang() {
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    let fifo = r.path("the-fifo");
    let o = Command::new("/usr/bin/mkfifo").arg(&fifo).output().unwrap();
    assert!(o.status.success());
    std::os::unix::fs::symlink("the-fifo", r.path("justfile")).unwrap();
    r.git(&["add", "--", "justfile"]);
    let mut c = r.sb.cmd(&r.sb.puck);
    c.current_dir(&r.root)
        .args(["floor", "check"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > std::time::Duration::from_secs(15) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("floor check hung reading a FIFO justfile");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert_eq!(status.code(), Some(2));
}

#[test]
fn r5_an_untracked_justfile_is_no_justfile() {
    // The gate must exist in a clone, so a justfile only on disk is not one.
    let r = Repo::empty();
    r.tracked("CLAUDE.md", "# p\n");
    r.write("justfile", JF_PASS, 0o644);
    r.floor(&[]).assert_check("smoke", "RED", "no-justfile");
}

#[test]
fn r1_a_literal_backslash_in_a_printed_field_does_not_read_as_an_escape() {
    let r = Repo::green();
    r.tracked("a\\x41b/Cargo.toml", "[package]\n");
    let run = r.floor(&["--no-runnable", "library"]);
    run.assert_check("smoke", "RED", "runnable-has-manifest");
    assert!(
        run.detail("smoke").contains("a\\\\x41b/Cargo.toml"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r5_a_dash_marked_floor_line_is_not_a_root() {
    // `-` is just's ignore-errors mark: a gate that cannot fail is not the gate.
    let jf = "ci:\n    echo ci\n\nzz-root: verify-smoke\n    -./plugin/bin/puck floor check\n\nverify-smoke:\n    ./target/x --go\n";
    let run = smoke_of(jf);
    run.assert_check("smoke", "RED", "smoke-not-in-gate");
    assert!(
        run.detail("smoke").contains("from ci"),
        "output was:\n{}",
        run.all()
    );
}

#[test]
fn r5_colon_todo_exit_zero_comment_and_bare_exit_are_stubs() {
    for line in [": todo", "exit 0 # todo", "exit"] {
        let jf = with_recipe("verify-smoke:", &[line]);
        smoke_of(&jf).assert_check("smoke", "RED", "smoke-stub");
    }
}

#[test]
fn r5_a_dash_or_at_marked_comment_naming_the_recipe_is_not_an_edge() {
    let jf = "ci:\n    ./plugin/bin/puck floor check\n    @# just verify-smoke\n\nverify-smoke:\n    ./target/x --go\n";
    smoke_of(jf).assert_check("smoke", "RED", "smoke-not-in-gate");
}

/// An executable `name` in a fresh dir that runs `body` (sh) with the script's `$@`.
fn script_stub(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_puck_that_lints_but_cannot_land_exiting_1_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    let stub = script_stub(
        &s._sb.root,
        "puck-lints-only-1",
        "case \"$1 $2\" in \"plugin check-frontmatter\") echo 'plugin check-frontmatter: ok (stub)'; exit 0;; esac\nexit 1",
    );
    assert_stub_run_fails(&run_verify_smoke(&stub, &s.real_brain));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_puck_that_lints_and_lands_nothing_silently_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    let stub = script_stub(
        &s._sb.root,
        "puck-lints-only-0",
        "case \"$1 $2\" in \"plugin check-frontmatter\") echo 'plugin check-frontmatter: ok (stub)';; esac\nexit 0",
    );
    assert_stub_run_fails(&run_verify_smoke(&stub, &s.real_brain));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_brain_that_passes_the_no_db_control_and_prints_nothing_fails_the_gate() {
    let s = stubs();
    smoke_arg_order();
    need_brain(&s);
    let stub = script_stub(
        &s._sb.root,
        "brain-silent-with-db",
        "case \"$1\" in --db) exit 0;; *) exit 1;; esac",
    );
    assert_stub_run_fails(&run_verify_smoke(&s.real_puck, &stub));
}

// ======================================================================= R9

#[test]
fn r9_one_dev_loop_line_names_floor_check_verify_smoke_and_walking_skeleton() {
    let text =
        fs::read_to_string(repo_root().join("plugin-public/skills/dev-loop/SKILL.md")).unwrap();
    let hit = text.lines().any(|l| {
        l.contains("puck floor check")
            && l.contains("verify-smoke")
            && l.contains("walking skeleton")
    });
    assert!(
        hit,
        "no single line of dev-loop/SKILL.md holds all three phrases"
    );
}

// ------------------------------------------------------------------ S-16 / R-13
// The setup helper for a test that needs a real `brain` (#4642).
// R-13: take `dist/brain` in the brain checkout; fail setup, naming that path and
// R-10's command (`scripts/brain-dist-check`), when it is absent, not executable, or
// its `--version` fails or reports `unknown`; never skip. The checkout is a parameter
// so no case touches process environment or the real checkout.
// Never the `brain` beside the built `puck`, never PATH, and no skip branch.
fn real_brain_for(repo: &Path) -> PathBuf {
    let dist_brain = repo.join("dist/brain");
    let refuse = |why: &str| -> ! {
        panic!(
            "fixture setup: {} {why}; run `scripts/brain-dist-check` (R-10), which means \
             `just ci on main in brain's primary checkout`",
            dist_brain.display()
        )
    };
    let meta = fs::metadata(&dist_brain).unwrap_or_else(|_| refuse("is absent"));
    if !meta.is_file() {
        refuse("is not a regular file");
    }
    if meta.permissions().mode() & 0o111 == 0 {
        refuse("is not executable");
    }
    let out = Command::new(&dist_brain)
        .arg("--version")
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|_| refuse("could not run --version"));
    if !out.status.success() {
        refuse("--version failed");
    }
    // The same parse R-10's step uses: a trailing `(<sha>)` group with no whitespace or
    // parentheses inside, and the SHA is not `unknown`.
    let stdout = String::from_utf8_lossy(&out.stdout);
    let sha = stdout
        .trim()
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once('('))
        .map(|(_, sha)| sha)
        .filter(|sha| {
            !sha.is_empty() && !sha.contains(|c: char| c.is_whitespace() || c == '(' || c == ')')
        });
    match sha {
        None => refuse("--version printed no (<sha>)"),
        Some("unknown") => refuse("--version reports unknown"),
        Some(_) => {}
    }
    dist_brain
}

/// The runner's real home, for the fixtures that need a real `brain`: `PUCK_RUNNER_HOME`
/// when `just ci-rust` set it (its `cargo test` runs under a fixture `HOME`, R-20), else
/// `HOME`. Setup fails, naming both, when the value is unset or relative.
fn real_home() -> PathBuf {
    match std::env::var_os("PUCK_RUNNER_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
    {
        Some(h) if h.is_absolute() => h,
        other => panic!(
            "fixture setup: PUCK_RUNNER_HOME and HOME are unset or relative ({other:?}); cannot resolve dist/brain"
        ),
    }
}

/// Run the helper against `repo`; return the panic message of the setup failure, or
/// `None` when setup did not fail.
fn r13_setup_failure(repo: &Path) -> Option<String> {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| real_brain_for(repo)));
    res.err().map(|p| {
        p.downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_string()))
            .unwrap_or_default()
    })
}

/// A fixture checkout whose `dist/brain` is `script` at `mode` (`None`: no file at all).
fn r13_home(script: Option<(&str, u32)>) -> (TempDir, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;
    let tmp = TempDir::new().unwrap();
    let repo = fs::canonicalize(tmp.path()).unwrap().join("brain");
    let dist_brain = repo.join("dist/brain");
    fs::create_dir_all(dist_brain.parent().unwrap()).unwrap();
    if let Some((body, mode)) = script {
        fs::write(&dist_brain, body).unwrap();
        fs::set_permissions(&dist_brain, fs::Permissions::from_mode(mode)).unwrap();
    }
    (tmp, repo, dist_brain)
}

fn r13_assert_setup_fails_naming(repo: &Path, dist_brain: &Path) {
    let msg = r13_setup_failure(repo).unwrap_or_else(|| {
        panic!(
            "setup did not fail for a bad {}: the helper returned a path (a skip or a silent pass)",
            dist_brain.display()
        )
    });
    assert!(
        msg.contains(&dist_brain.display().to_string()),
        "setup failure does not name {}: {msg}",
        dist_brain.display()
    );
    assert!(
        msg.contains("brain-dist-check"),
        "setup failure does not name R-10's command (scripts/brain-dist-check): {msg}"
    );
}

#[test]
fn s16_dist_brain_absent_fails_setup_naming_the_path() {
    // Given a checkout with no dist/brain
    let (_tmp, repo, dist_brain) = r13_home(None);
    // When setup runs / Then it fails naming the path and R-10's command, no skip
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_dist_brain_not_executable_fails_setup_naming_the_path() {
    // Given a dist/brain with mode 0644
    let (_tmp, repo, dist_brain) =
        r13_home(Some(("#!/bin/sh\necho 'brain 0.1.0 (abc1234)'\n", 0o644)));
    // When setup runs / Then it fails naming the path and R-10's command
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_dist_brain_version_reporting_unknown_fails_setup_naming_the_path() {
    // Given a dist/brain whose --version reports `unknown`
    let (_tmp, repo, dist_brain) =
        r13_home(Some(("#!/bin/sh\necho 'brain 0.1.0 (unknown)'\n", 0o755)));
    // When setup runs / Then it fails naming the path and R-10's command
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_dist_brain_version_failing_fails_setup_naming_the_path() {
    // Given a dist/brain whose --version exits 1 (R-13: "its --version fails")
    let (_tmp, repo, dist_brain) = r13_home(Some(("#!/bin/sh\nexit 1\n", 0o755)));
    // When setup runs / Then it fails naming the path and R-10's command
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_control_valid_dist_brain_is_the_one_setup_returns() {
    // Given a valid dist/brain under the fixture checkout
    let (_tmp, repo, dist_brain) =
        r13_home(Some(("#!/bin/sh\necho 'brain 0.1.0 (abc1234)'\n", 0o755)));
    // When setup runs
    let got = r13_setup_failure(&repo);
    // Then it does not fail, and it takes that path, not the brain beside puck
    assert_eq!(got, None, "setup failed on a valid dist/brain");
    assert_eq!(real_brain_for(&repo), dist_brain);
}
