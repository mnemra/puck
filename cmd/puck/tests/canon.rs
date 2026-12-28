//! Integration tests for `puck canon` (#3398, #3403).
//!
//! Two shapes exercised: the CLI surface with explicit `--decisions`/
//! `--dest` overrides (this repo's own build-pipeline caller), and the
//! self-contained DEFAULT resolution derived from the running binary's own
//! path (an installed-plugin caller). The second needs a real, distinct
//! `plugin/bin/<exe>` layout on disk — `current_exe()` cannot be injected —
//! so those tests copy the already-built test binary into a synthetic one.
//!
//! ⚠ `--decisions` NOW NAMES A CANON ROOT, NOT A FLAT DIRECTORY OF FILES
//! (#3403) — fixtures below live under a `decisions/` subdirectory of
//! whatever path is passed, matching `canon_decisions_core::collect`'s
//! subdirectories-only walk (a file sitting directly at the passed root is
//! never a canon item — see that crate's module doc for why).

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;

/// Returns rather than panics — clippy's test carve-out
/// (`allow-expect-in-tests`) only covers functions directly annotated
/// `#[test]`, not a shared helper called by one, so this propagates and
/// lets each `#[test]` call site `.expect()` on the result itself.
/// `last_reviewed` mirrors the crate's own fail-closed gate: `Some(date)`
/// for an approved item, `None` for `last-reviewed: null`.
fn write_decision(
    dir: &Path,
    filename: &str,
    name: &str,
    statement: &str,
    last_reviewed: Option<&str>,
) -> std::io::Result<()> {
    let review = match last_reviewed {
        Some(date) => format!("last-reviewed: \"{date}\"\nreviewed-by: \"Peter Manahan\"\n"),
        None => "last-reviewed: null\nreviewed-by: null\n".to_string(),
    };
    let body = format!(
        "---\nname: \"{name}\"\nstatus: \"accepted\"\nstatement: \"{statement}\"\n{review}---\n\n# {name}\n"
    );
    if let Some(parent) = dir.join(filename).parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(dir.join(filename), body)
}

// ─── explicit --decisions/--dest (the build-pipeline caller) ───

#[test]
fn renders_two_decisions_via_explicit_flags() {
    let src = tempfile::tempdir().expect("tempdir");
    write_decision(
        src.path(),
        "decisions/D-First.md",
        "D-First",
        "The first ruling.",
        Some("2026-08-20"),
    )
    .expect("fixture write must succeed");
    write_decision(
        src.path(),
        "decisions/D-Second.md",
        "D-Second",
        "The second ruling.",
        Some("2026-08-20"),
    )
    .expect("fixture write must succeed");
    let dest_dir = tempfile::tempdir().expect("tempdir");
    let dest = dest_dir.path().join("puck-canon-decisions.md");

    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args([
            "canon",
            "render",
            "--decisions",
            src.path().to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("2 canon item(s) rendered"));

    let rendered = fs::read_to_string(&dest).expect("dest file must have been written");
    assert!(rendered.contains("## D-First"));
    assert!(rendered.contains("The first ruling."));
    assert!(rendered.contains("## D-Second"));
    assert!(rendered.contains("The second ruling."));
    assert!(rendered.contains("GENERATED, DO NOT EDIT BY HAND"));
    assert!(rendered.contains("not enforcement"));
}

/// The exact demonstration Peter asked to see: a decision file with no
/// `statement` field is a loud, non-zero, file-naming error — never a
/// skip, never a rendered placeholder.
#[test]
fn a_decision_missing_statement_fails_loudly_and_names_the_file() {
    let src = tempfile::tempdir().expect("tempdir");
    let decisions_dir = src.path().join("decisions");
    fs::create_dir_all(&decisions_dir).expect("creating a decisions/ subdirectory");
    fs::write(
        decisions_dir.join("D-NoStatement.md"),
        "---\nname: \"D-NoStatement\"\nstatus: \"accepted\"\n---\n\n# D-NoStatement\n",
    )
    .expect("fixture write must succeed");
    let dest = tempfile::tempdir()
        .expect("tempdir")
        .path()
        .join("puck-canon-decisions.md");

    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args([
            "canon",
            "render",
            "--decisions",
            src.path().to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("D-NoStatement.md"))
        .stderr(predicate::str::contains("statement"));

    assert!(
        !dest.exists(),
        "a failed render must not leave a partial output file"
    );
}

#[test]
fn an_empty_decisions_directory_fails_loudly() {
    let src = tempfile::tempdir().expect("tempdir");
    let dest = tempfile::tempdir()
        .expect("tempdir")
        .path()
        .join("puck-canon-decisions.md");

    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args([
            "canon",
            "render",
            "--decisions",
            src.path().to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "no `<prefix>-<rootname>.md` canon item files found",
        ));
}

// ─── self-contained default resolution (the installed-plugin caller) ───

/// A plain dev invocation with no `--decisions`/`--dest` must refuse
/// rather than silently resolving something wrong: `target/debug/puck`'s
/// parent directory is `debug`, not `bin`, so this is exactly the "not an
/// installed plugin layout" case the default resolution is supposed to
/// catch.
#[test]
fn default_resolution_refuses_from_a_plain_dev_build() {
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args(["canon", "render"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("is not named `bin`"));
}

/// Builds a synthetic `<root>/plugin/bin/puck` by copying the already-
/// compiled test binary (`std::fs::copy` preserves the executable bit on
/// Unix), alongside `<root>/plugin/canon/decisions/`. Running THAT COPY
/// with no flags exercises the real default-resolution path end to end —
/// not just the pure path arithmetic unit-tested in `canon.rs` itself.
#[test]
fn default_resolution_finds_canon_and_writes_dest_from_an_installed_style_layout() {
    let root = tempfile::tempdir().expect("tempdir");
    let bin_dir = root.path().join("plugin").join("bin");
    fs::create_dir_all(&bin_dir).expect("creating a synthetic bin/ dir");
    let decisions_dir = root.path().join("plugin").join("canon").join("decisions");
    fs::create_dir_all(&decisions_dir).expect("creating a synthetic canon/decisions/ dir");
    write_decision(
        &decisions_dir,
        "D-Installed.md",
        "D-Installed",
        "Resolved from the installed plugin's own layout.",
        Some("2026-08-20"),
    )
    .expect("fixture write must succeed");

    // The helper writes the fixture DS-2 into `home`; the copy below runs under it.
    let home = root.path().join("home");
    let real_exe = PathBuf::from(support::puck(Some(&home), true).get_program());
    let copied_exe = bin_dir.join("puck");
    fs::copy(&real_exe, &copied_exe).expect("copying the compiled test binary");

    let output = std::process::Command::new(&copied_exe)
        .env("HOME", &home)
        .args(["canon", "render"])
        .output()
        .expect("running the copied binary");
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let dest = root
        .path()
        .join("plugin")
        .join("rules")
        .join("puck-canon-decisions.md");
    let rendered = fs::read_to_string(&dest)
        .expect("default --dest must have been resolved to the plugin root's own rules directory");
    assert!(rendered.contains("## D-Installed"));
    assert!(rendered.contains("Resolved from the installed plugin's own layout."));
}
