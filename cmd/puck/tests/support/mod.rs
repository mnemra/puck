// A fixture helper, not a test: a failed write or a missing HOME should panic, and
// clippy.toml's test carve-outs reach only `#[test]` fn bodies.
#![expect(
    clippy::expect_used,
    reason = "this file is test support; a fixture that cannot be written should panic the test"
)]

//! The one place a test in `cmd/puck/tests` spawns the built `puck` (R-20, #4814).
//!
//! Every spawn goes through [`puck`], which takes the `HOME` the test wants, writes the
//! fixture DS-2 into it, and sets `HOME` on the command. It refuses a test that passes no
//! `HOME`, so it can never write a DS-2 into an inherited one (the runner's own). A test
//! that wants no DS-2 says so; a test that needs the binary's path takes it from the
//! returned command's `get_program`.
//!
//! The fixture DS-2 is `$HOME/.config/puck/brain.toml` whose `[database].path` names an
//! empty regular file `$HOME/brain.db`, the same shape `just ci-repo`, `just ci-rust` and
//! `just verify-smoke` write.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const PUCK: &str = env!("CARGO_BIN_EXE_puck");

/// A `Command` for the built `puck` with `HOME` set to `home`. With `write_ds2` the fixture
/// DS-2 is written into `home` first; without it, none is (a test of the not-set-up state).
///
/// Panics, naming `HOME`, when `home` is `None`.
pub fn puck(home: Option<&Path>, write_ds2: bool) -> Command {
    let home =
        home.expect("support::puck: the test passed no HOME; pass the HOME the spawn runs under");
    refuse_a_runner_home(home);
    if write_ds2 {
        write_fixture_ds2(home);
    }
    let mut cmd = Command::new(PUCK);
    cmd.env("HOME", home);
    // A runner's `BRAIN_*` variables reach brain ahead of a DS-2; the spawn sees none of them.
    // A test that wants one sets it on the returned command.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("BRAIN_") {
            cmd.env_remove(name);
        }
    }
    cmd
}

/// Panics, naming HOME, when `home` is this process's own `HOME` or `PUCK_RUNNER_HOME`
/// (compared resolved): writing the fixture into either would put it in the runner's real
/// home, or in the directory the whole suite runs under. Nothing is created before the
/// comparison: a path that does not exist yet (`<HOME>/nonexistent/..`) is resolved by
/// [`resolve_without_creating`], so a refused path leaves no directory behind, in the runner's
/// real home or anywhere else.
fn refuse_a_runner_home(home: &Path) {
    let wanted = resolve_without_creating(home);
    for var in ["HOME", "PUCK_RUNNER_HOME"] {
        if let Some(own) = std::env::var_os(var).and_then(|v| fs::canonicalize(v).ok()) {
            assert!(
                wanted != own,
                "support::puck: the HOME passed is the process's own {var} ({}); pass a directory the test made",
                own.display()
            );
        }
    }
}

/// `path` made absolute and resolved the way the filesystem would, creating nothing: `..`
/// after an existing directory is taken physically (through any symlink), after a missing one
/// lexically (a missing directory is no symlink), and the longest existing prefix is
/// canonicalised with the missing tail appended.
fn resolve_without_creating(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .expect("support::puck: could not read the working directory")
            .join(path)
    };
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::ParentDir => {
                if let Ok(real) = fs::canonicalize(&out) {
                    out = real;
                }
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    let mut tail = Vec::new();
    let mut base = out.as_path();
    loop {
        if let Ok(real) = fs::canonicalize(base) {
            return tail.iter().rev().fold(real, |acc, part| acc.join(part));
        }
        let (parent, name) = base
            .parent()
            .zip(base.file_name())
            .expect("support::puck: could not resolve the HOME passed");
        tail.push(name.to_owned());
        base = parent;
    }
}

/// Writes the fixture DS-2 into `home`. Safe to call again and from several threads on
/// one `home`: each write goes to a name of its own and is renamed into place.
fn write_fixture_ds2(home: &Path) {
    fs::create_dir_all(home).expect("support::puck: could not create the HOME directory");
    let db = home.join("brain.db");
    if !db.exists() {
        fs::write(&db, b"").expect("support::puck: could not create the empty database file");
    }
    let dir = home.join(".config").join("puck");
    fs::create_dir_all(&dir).expect("support::puck: could not create $HOME/.config/puck");
    let body = format!("[database]\npath = {:?}\n", db.display().to_string());
    let tmp = dir.join(format!(
        ".brain.toml.{}.{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::write(&tmp, body).expect("support::puck: could not write the fixture DS-2");
    fs::rename(&tmp, dir.join("brain.toml"))
        .expect("support::puck: could not move the fixture DS-2 into place");
}
