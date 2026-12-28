// A fixture module: clippy.toml's carve-outs reach only `#[test]` fn bodies.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! R-19 criteria 3, 4, 5 and the command half of 7: the commands, spawned.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::fixtures::{REFUSAL, Run, git_repo, run};
use crate::support;

/// R-19 criterion 3's spawn list: each non-exempt command that is not a hook, with arguments it
/// accepts that fail fast (no network, nothing written outside the cwd). Copied by hand from
/// `cmd/puck/gate.rs`'s table; `r19_the_convergence_spawn_lists_agree_with_the_table` there
/// fails when a refused command is missing from this list. That test reads this const by its
/// declaration line and its closing `];` at column 0: keep both.
const REFUSED_COMMANDS: &[&[&str]] = &[
    &["canon", "render", "--decisions", "none", "--dest", "out.md"],
    &[
        "canon",
        "check-records",
        "--canon-root",
        "none",
        "--repo-root",
        "none",
        "--min-records",
        "1",
    ],
    &[
        "skill",
        "check-limits",
        "--repo-root",
        "none",
        "--min-skills-per-root",
        "1",
    ],
    &[
        "skill",
        "check-markers",
        "--repo-root",
        "none",
        "--min-skills-per-root",
        "1",
    ],
    &[
        "plugin",
        "check-frontmatter",
        "--repo-root",
        "none",
        "--min-agents",
        "1",
        "--min-skills",
        "1",
        "--min-commands",
        "1",
    ],
    &[
        "plugin",
        "check-skeleton",
        "--repo-root",
        "none",
        "--min-agents",
        "1",
        "--min-skills",
        "1",
        "--min-commands",
        "1",
    ],
    &[
        "plugin",
        "check-roster",
        "--repo-root",
        "none",
        "--min-agents",
        "1",
        "--min-skills",
        "1",
        "--min-commands",
        "1",
    ],
    &[
        "plugin",
        "check-preload",
        "--repo-root",
        "none",
        "--min-agents",
        "1",
        "--min-skills",
        "1",
        "--min-commands",
        "1",
        "--expect-refusing",
        "s",
    ],
    &[
        "plugin",
        "check-collisions",
        "--repo-root",
        "none",
        "--min-agents",
        "1",
        "--min-skills",
        "1",
        "--min-commands",
        "1",
    ],
    &[
        "plugin",
        "check-readonly-agents",
        "--repo-root",
        "none",
        "--min-agents",
        "1",
        "--min-skills",
        "1",
        "--min-commands",
        "1",
    ],
    &[
        "merge", "land", "--repo", "none", "--branch", "b", "--as-is",
    ],
    &["merge", "delete-branch", "--repo", "none", "--branch", "b"],
    &[
        "merge",
        "delete-worktree",
        "--repo",
        "none",
        "--worktree",
        "none",
    ],
    &[
        "upstream",
        "delta",
        "--state-dir",
        "state",
        "--changelog",
        "none.md",
        "--claude-bin",
        "none",
    ],
    &[
        "upstream",
        "ack",
        "1.0.0",
        "--state-dir",
        "state",
        "--claude-bin",
        "none",
    ],
    // An undeclared set name is refused before anything is fetched (S-DOCS-2).
    &[
        "upstream",
        "docs",
        "--check",
        "--state-dir",
        "state",
        "zzz-no-such-set",
    ],
    &["retro", "draw", "--base", "HEAD"],
    &["retro", "next"],
    &["retro", "verdict", "a:1", "upheld", "--by", "x"],
    &["retro", "opening"],
];

/// The exempt commands that are not hooks, spawned with no DS-2: none prints `brain-not-set-up`
/// but `puck status`. (`puck home`'s launch is its own test; R-10's notice verb is a hook.)
const EXEMPT_COMMANDS: &[&[&str]] = &[
    &["config", "show"],
    &["config", "hook-state"],
    &["config", "setup"],
    &["home", "check"],
    &["home", "create", "x1"],
    &["home", "delete", "zzz-no-such"],
    &["home", "adopt", "zzz-no-such"],
    &["floor", "check"],
];

struct Env {
    _tmp: TempDir,
    base: PathBuf,
    home: PathBuf,
    repo: PathBuf,
}

impl Env {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let home = base.join("home");
        let repo = base.join("repo");
        fs::create_dir_all(&home).unwrap();
        git_repo(&repo);
        Self {
            _tmp: tmp,
            base,
            home,
            repo,
        }
    }

    /// `puck <args>` under this `HOME`, cwd a fresh git repository, stdin empty.
    fn spawn(&self, ds2: bool, args: &[&str]) -> Run {
        let mut cmd = support::puck(Some(&self.home), ds2);
        cmd.args(args);
        run(cmd, &self.repo, b"", &self.base.join("scratch"))
    }
}

/// R-19 criterion 3: with no DS-2, each refused command exits 1, prints nothing on stdout and
/// prints as its whole stderr `brain-not-set-up: brain-config-absent` and a newline.
#[test]
fn r19_every_refused_command_refuses_with_no_ds2() {
    // Given no DS-2
    let env = Env::new();
    for args in REFUSED_COMMANDS {
        // When the command runs
        let ran = env.spawn(false, args);
        // Then it refuses, with nothing but the one line
        assert_eq!(ran.code, Some(1), "{args:?}: exit; stderr {:?}", ran.err);
        assert_eq!(ran.out, "", "{args:?}: stdout");
        assert_eq!(
            ran.err, "brain-not-set-up: brain-config-absent\n",
            "{args:?}: stderr"
        );
    }
}

/// R-19 criterion 3, the control: with DS-2 naming an existing regular file none refuses.
#[test]
fn r19_no_refused_command_refuses_with_ds2() {
    let env = Env::new();
    for args in REFUSED_COMMANDS {
        let ran = env.spawn(true, args);
        assert!(
            !ran.out.contains(REFUSAL) && !ran.err.contains(REFUSAL),
            "{args:?} refused with DS-2: {:?} {:?}",
            ran.out,
            ran.err
        );
    }
}

/// R-19 criterion 3: no exempt command but `puck status` prints `brain-not-set-up`; `puck status`
/// prints it as R-11 says, on `UNMEASURED` lines (the control that the run is not silent).
#[test]
fn r19_exempt_commands_print_no_refusal_but_status() {
    let env = Env::new();
    for args in EXEMPT_COMMANDS {
        let ran = env.spawn(false, args);
        assert!(
            !ran.out.contains(REFUSAL) && !ran.err.contains(REFUSAL),
            "{args:?} printed the refusal: {:?} {:?}",
            ran.out,
            ran.err
        );
    }
    let status = env.spawn(false, &["status"]);
    assert!(
        status.out.lines().any(|line| {
            line.starts_with("UNMEASURED ")
                && line.ends_with("brain-not-set-up: brain-config-absent")
        }),
        "status: {:?} {:?}",
        status.out,
        status.err
    );
}

/// R-19 criterion 4: with no DS-2, `--help`, `--version` and `merge --help` exit 0.
#[test]
fn r19_help_and_version_answer_with_no_ds2() {
    let env = Env::new();
    for args in [&["--help"][..], &["--version"], &["merge", "--help"]] {
        let ran = env.spawn(false, args);
        assert_eq!(ran.code, Some(0), "{args:?}: {:?}", ran.err);
        assert!(!ran.out.is_empty(), "{args:?}: stdout");
        assert!(!ran.err.contains(REFUSAL), "{args:?}: {:?}", ran.err);
    }
}

/// R-19 criterion 5: with no DS-2 in a git repository, `puck floor check` prints at least one
/// `FLOOR ` line and no `brain-not-set-up`, whatever its exit code; `puck merge land` in the
/// same environment refuses (the control).
#[test]
fn r19_floor_check_runs_and_merge_land_refuses_with_no_ds2() {
    let env = Env::new();
    let floor = env.spawn(false, &["floor", "check"]);
    assert!(
        floor.out.lines().any(|line| line.starts_with("FLOOR ")),
        "floor check printed no FLOOR line: {:?} {:?}",
        floor.out,
        floor.err
    );
    assert!(
        !floor.out.contains(REFUSAL) && !floor.err.contains(REFUSAL),
        "{:?} {:?}",
        floor.out,
        floor.err
    );
    let land = env.spawn(
        false,
        &[
            "merge", "land", "--repo", "none", "--branch", "b", "--as-is",
        ],
    );
    assert_eq!(land.err, "brain-not-set-up: brain-config-absent\n");
}

/// R-19 criterion 7, `puck home`: with no DS-2, `puck home main` launches the `claude`
/// stand-in.
#[test]
fn r19_home_main_launches_the_claude_stand_in_with_no_ds2() {
    // Given a `claude` stand-in first on PATH and no DS-2
    let env = Env::new();
    let fakes = env.base.join("fakes");
    fs::create_dir_all(&fakes).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_fake-claude"), fakes.join("claude")).unwrap();
    let log = env.base.join("claude.log");
    // When `puck home main` runs in the repository
    let mut cmd = support::puck(Some(&env.home), false);
    cmd.args(["home", "main"])
        .env("PATH", format!("{}:/usr/bin:/bin", fakes.display()))
        .env("FAKE_CLAUDE_LOG", &log);
    let ran = run(cmd, &env.repo, b"", &env.base.join("scratch"));
    // Then the stand-in ran, as `claude`
    let logged = fs::read_to_string(&log).unwrap_or_default();
    assert!(
        logged.lines().any(|line| line == "argv0=claude"),
        "claude did not launch: log {logged:?}; {:?} {:?}",
        ran.out,
        ran.err
    );
    assert!(!ran.err.contains(REFUSAL), "{:?}", ran.err);
}
