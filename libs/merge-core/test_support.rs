//! Test-only fixture support shared by `merge-core`'s unit tests.
//!
//! ⛔ **Isolation (R49).** `GIT_CONFIG_GLOBAL=/dev/null` does not reach
//! `$XDG_CONFIG_HOME/git/ignore` (measured by the spec, git 2.54.0), and
//! libgit2 resolves its own global and XDG search paths in-process, once. A
//! fixture that ignores `.claude/` through a developer's dotfiles would pass
//! or fail by the machine it ran on. So every fixture that classifies calls
//! [`isolate`] first: libgit2's search paths point at one empty directory
//! for the life of the test process, and every `git` subprocess gets `HOME`
//! and `XDG_CONFIG_HOME` pointed at the same directory.

// Redundant with the `#[cfg(test)]` on this module's declaration, and kept on
// purpose: R45's static criterion scans each file for a git subprocess "outside
// `#[cfg(test)]` code" by looking for this attribute line, so a test-support
// file must carry one to be read as test code.
#[cfg(test)]
use std::path::Path;
use std::process::Command;
use std::sync::{Once, OnceLock};

use tempfile::TempDir;

static EMPTY_HOME: OnceLock<TempDir> = OnceLock::new();
static INIT: Once = Once::new();

/// The empty directory standing in for `HOME` and `XDG_CONFIG_HOME`.
pub(crate) fn empty_home() -> &'static Path {
    EMPTY_HOME
        .get_or_init(|| TempDir::new().expect("a temporary directory for the isolated HOME"))
        .path()
}

/// Points libgit2's global, XDG, system and program-data search paths at an
/// empty directory, once per process. Must run before the fixture's first
/// library call.
pub(crate) fn isolate() {
    INIT.call_once(|| {
        for level in [
            git2::ConfigLevel::Global,
            git2::ConfigLevel::XDG,
            git2::ConfigLevel::System,
            git2::ConfigLevel::ProgramData,
        ] {
            // SAFETY: `set_search_path` mutates libgit2's process-global
            // search-path table. It is called exactly once, under `Once`,
            // before this test process's first fixture opens a repository;
            // the directory outlives the process (a `static`).
            unsafe { git2::opts::set_search_path(level, empty_home()) }
                .expect("pointing a libgit2 search path at the isolated HOME");
        }
    });
}

/// A `git` command in `dir` with the isolated environment.
pub(crate) fn git_cmd(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("git");
    c.arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("HOME", empty_home())
        .env("XDG_CONFIG_HOME", empty_home())
        .env("GIT_AUTHOR_NAME", "merge-core-tests")
        .env("GIT_AUTHOR_EMAIL", "merge-core-tests@example.invalid")
        .env("GIT_COMMITTER_NAME", "merge-core-tests")
        .env("GIT_COMMITTER_EMAIL", "merge-core-tests@example.invalid");
    c
}

/// Runs a fixture-building `git` command; a failure is a broken fixture.
pub(crate) fn git(dir: &Path, args: &[&str]) {
    let out = git_cmd(dir, args).output().expect("spawning git");
    assert!(
        out.status.success(),
        "fixture command failed: git -C {} {args:?}\n{}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
}
