//! R32–R33 — `<verify>` handoff: running the operator-supplied gate command
//! against the just-landed trunk, and reporting its REAL exit status.
//!
//! `puck merge` cannot know an arbitrary target repo's own gate (`just ci`
//! is this repo's, not every repo's), so the command stays an operator
//! input via `--verify-cmd`, run verbatim through `bash -c 'set -o
//! pipefail; <cmd>'` — the string the operator wrote reaches `bash`
//! completely unmodified.
//!
//! **Forwarding "as produced" (R33), without capturing anything:** the
//! child's stdout is redirected to a CLONE of this process's own stderr
//! file descriptor before spawning, and its stderr is left inherited. Both
//! streams then go straight to the OS-level fd this process's stderr
//! already is — no buffering, no polling, and nothing on the tool's own
//! stdout ever originates from the child (verified: `Command::status`
//! blocks until the child exits and returns its real `ExitStatus`, so
//! there is no pipe on *our* side to lose an exit code to either).

use std::io::stderr;
use std::os::fd::AsFd;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::error::MergeError;
use crate::support::shell_quote_path;

/// The verify child's real exit status (R33) — never a pipe's.
pub struct VerifyOutcome {
    pub status: i32,
}

impl VerifyOutcome {
    #[must_use]
    pub fn passed(&self) -> bool {
        self.status == 0
    }
}

/// Runs `command` via `bash -c 'set -o pipefail; <command>'` with its
/// working directory `dir`, forwarding both the child's stdout and stderr
/// to this process's stderr as they are produced.
///
/// # Errors
///
/// [`MergeError::VerifySpawnFailed`] if `bash` itself could not be
/// started, or if this process's own stderr fd could not be duplicated.
pub fn run(dir: &Path, command: &str) -> Result<VerifyOutcome, MergeError> {
    let spawn_failed = |source: std::io::Error| MergeError::VerifySpawnFailed {
        command: command.to_string(),
        source,
    };

    let stdout_target = stderr()
        .as_fd()
        .try_clone_to_owned()
        .map_err(spawn_failed)?;
    let script = format!("set -o pipefail; {command}");
    let status = Command::new("bash")
        .arg("-c")
        .arg(&script)
        .current_dir(dir)
        .stdout(Stdio::from(stdout_target))
        .status()
        .map_err(spawn_failed)?;

    Ok(VerifyOutcome {
        status: status.code().unwrap_or(-1),
    })
}

/// The rollback command an operator runs by hand on a red verify — never
/// executed automatically (R33: "no automatic rollback"). Exposed so the
/// CLI layer and tests assert on the exact text rather than re-deriving it.
/// `repo` is quoted per R32 so a path containing a space still runs as a
/// single `sh` command doing what it reads as (5035 LOW).
#[must_use]
pub fn rollback_command(repo: &Path, prev_base: git2::Oid) -> String {
    format!("git -C {} reset --hard {prev_base}", shell_quote_path(repo))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn success_reports_zero() {
        let dir = TempDir::new().unwrap();
        let out = run(dir.path(), "true").unwrap();
        assert!(out.passed());
    }

    #[test]
    fn captures_the_real_exit_status() {
        let dir = TempDir::new().unwrap();
        let out = run(dir.path(), "exit 7").unwrap();
        assert_eq!(out.status, 7);
    }

    /// ⛔ The seeded violation this guard exists for: an operator-supplied
    /// command that itself pipes a failing step into a succeeding one.
    /// Positive control run INLINE, every time — proves the trap is real
    /// before proving the mitigation defeats it.
    #[test]
    fn a_pipe_inside_the_operator_supplied_command_does_not_swallow_the_failure() {
        let dir = TempDir::new().unwrap();

        let unmitigated = Command::new("bash")
            .arg("-c")
            .arg("false | cat")
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(
            unmitigated.success(),
            "control: an un-pipefailed pipe must swallow the failure"
        );

        let out = run(dir.path(), "false | cat").unwrap();
        assert!(
            !out.passed(),
            "run() must surface false's exit code despite the internal pipe"
        );
    }

    #[test]
    fn rollback_command_names_the_exact_recovery_line() {
        let oid = git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap();
        assert_eq!(
            rollback_command(Path::new("/tmp/some-repo"), oid),
            format!("git -C /tmp/some-repo reset --hard {oid}")
        );
    }

    /// ⛔ 5035 LOW, pinned as a regression test: a repo path containing a
    /// space, left unquoted, used to produce a command that runs something
    /// OTHER than what it prints — `sh` would split `-C /tmp/some repo` into
    /// two tokens. Positive control: the command above, over a space-free
    /// path, is unaffected by quoting.
    ///
    /// ⛔ **5039 LOW — strengthened from an absence check to a real
    /// behavioural one.** The original version only asserted `sh`'s stderr
    /// did not contain two SPECIFIC substrings ("too many arguments",
    /// "unknown option") — text that is shell/git-version-dependent, so a
    /// genuine quoting regression could easily produce a THIRD error shape
    /// (e.g. "not a git repository") and pass this check regardless. This
    /// version builds a REAL repo with two REAL commits at a space-containing
    /// path, runs the printed `rollback:` line through `sh -c` VERBATIM, and
    /// asserts it actually reset `HEAD` to the exact first commit — a claim
    /// that can only hold if the whole path reached `git -C` as one argument.
    #[test]
    fn rollback_command_quotes_a_repo_path_containing_a_space() {
        let pinned_oid = git2::Oid::from_str("abc123abc123abc123abc123abc123abc123abcd").unwrap();
        assert_eq!(
            rollback_command(Path::new("/tmp/some repo"), pinned_oid),
            "git -C '/tmp/some repo' reset --hard abc123abc123abc123abc123abc123abc123abcd"
        );

        let holder = tempfile::TempDir::new().unwrap();
        let repo_with_space = holder.path().join("some repo");
        std::fs::create_dir_all(&repo_with_space).unwrap();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo_with_space)
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
                .status()
                .unwrap();
            assert!(status.success(), "fixture command failed: git {args:?}");
        };
        let rev_parse_head = || -> String {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo_with_space)
                .args(["rev-parse", "HEAD"])
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "c1"]);
        let first_sha = rev_parse_head();
        git(&["commit", "-q", "--allow-empty", "-m", "c2"]);
        assert_ne!(first_sha, rev_parse_head(), "fixture sanity");

        let first_oid = git2::Oid::from_str(&first_sha).unwrap();
        let cmd = rollback_command(&repo_with_space, first_oid);
        let status = std::process::Command::new("sh")
            .arg("-c")
            .arg(&cmd)
            .status()
            .unwrap();
        assert!(
            status.success(),
            "the printed rollback: line must run cleanly: {cmd}"
        );
        assert_eq!(
            rev_parse_head(),
            first_sha,
            "the quoted `-C <path>` must have targeted the actual space-containing repo, \
             not a split fragment: {cmd}"
        );
    }
}
