#![expect(
    clippy::unwrap_used,
    reason = "test fixtures; a broken fixture should panic, not propagate — matches this \
              crate's own health_test.rs/fetch_test.rs file-level suppression"
)]

//! R25, S-HOME-1: `cargo test -p upstream-core` runs green with `HOME`
//! set under a tempdir, and a test asserts the spawned child's own
//! environment actually sees that value — the library-level half of
//! R26's hermeticity clause (`docs/specs/2026-09-17-upstream-drift.md`
//! R25's own checklist: "a test asserts the child environment").
//! `cmd/puck/tests/upstream_test.rs::r26_child_env_is_hermetic` is the
//! binary-level half: it drives the built `puck upstream drift` process
//! (which spawns the `--claude-bin` child one layer down), where this
//! test instead calls `upstream_core::version_probe::probe` directly —
//! the unit R26 actually names, not a wrapper around it.
//!
//! This file holds exactly one test on purpose. Each `tests/*.rs` file
//! compiles to its own separate `cargo test` binary/process, so the
//! process-global `HOME` mutation below cannot race any other test in
//! this crate — the smallest mechanism that keeps this hermetic, no
//! `LazyLock<Mutex<()>>` guard needed (contrast the `db.rs` in brain, whose
//! `ENV_LOCK`, needed there because many tests share one binary).

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use upstream_core::version::Version;
use upstream_core::version_probe::{ProbeOutcome, TEST_PROBE_TIMEOUT_MS, probe};

/// Writes an executable `#!/bin/sh` script at `dir/name` with `body` as
/// its content — same idiom `version_probe`'s own test module uses.
fn script(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();
    path
}

/// R25, S-HOME-1: `probe` sets no environment of its own on the child it
/// spawns, so the child inherits exactly this process's environment.
/// Redirecting `HOME` to a tempdir here and having the child echo back
/// what it saw proves the crate's own hermeticity claim at the library
/// level — not merely that some binary wrapping it happens to be
/// launched with a scrubbed `HOME`.
#[test]
fn s_home_1() {
    let home = tempfile::tempdir().unwrap();
    let marker_dir = tempfile::tempdir().unwrap();
    let marker = marker_dir.path().join("env-observed");
    let bin = script(
        marker_dir.path(),
        "claude",
        &format!(
            "printf \"HOME=$HOME\\n\" > {}\nprintf '2.1.274\\n'\n",
            marker.display()
        ),
    );

    let original_home = std::env::var_os("HOME");
    // SAFETY: this file holds exactly one #[test] (its own cargo-test
    // binary/process), so no other thread in this process reads or
    // mutates `HOME` concurrently with this mutation.
    unsafe {
        std::env::set_var("HOME", home.path());
    }
    let outcome = probe(
        &bin,
        std::time::Duration::from_millis(TEST_PROBE_TIMEOUT_MS.parse().unwrap()),
    );
    match &original_home {
        // SAFETY: this file holds exactly one #[test] (its own
        // cargo-test binary/process), so no other thread in this
        // process reads or mutates `HOME` concurrently with this
        // restore.
        Some(value) => unsafe { std::env::set_var("HOME", value) },
        // SAFETY: same as above.
        None => unsafe { std::env::remove_var("HOME") },
    }

    assert_eq!(outcome, ProbeOutcome::Live(Version::new(2, 1, 274)));
    let observed = fs::read_to_string(&marker).expect("the claude-bin fixture must have run");
    let expected = format!("HOME={}\n", home.path().display());
    assert_eq!(
        observed, expected,
        "the spawned claude-bin's HOME must be exactly the tempdir this test set, proving \
         probe's child inherits this process's own environment rather than some \
         separately-scrubbed value"
    );
}
