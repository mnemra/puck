// clippy.toml's allow-unwrap-in-tests covers `#[test]` fn bodies, not these re-exec helpers.
#![expect(
    clippy::unwrap_used,
    reason = "test support for the re-exec cases; a failed spawn should panic the test"
)]

//! The shared spawn helper's own tests (R-20 criterion 3, #4814): it refuses a spawn that
//! passes no `HOME`, and it writes the fixture DS-2 into the `HOME` it is given.

mod support;

use std::fs;

#[test]
#[should_panic(expected = "HOME")]
fn the_helper_refuses_a_spawn_that_passes_no_home() {
    let _ = support::puck(None, true);
}

#[test]
#[should_panic(expected = "the process's own HOME")]
fn the_helper_refuses_the_process_own_home() {
    let own = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    let _ = support::puck(Some(&own), false);
}

const CHILD: &str = "SPAWN_HELPER_CHILD";

/// Re-runs the named test as a child of this one with `envs` set and `SPAWN_HELPER_CHILD`
/// exported, and returns its stdout. The child is where a guard under test runs, so a guard that
/// regressed writes into directories the parent made, never into a real one.
fn reexec(name: &str, envs: &[(&str, &std::ffi::OsStr)]) -> String {
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "child failed: {stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

/// What `support::puck(Some(home), false)` did in this (child) process, as one line: the panic
/// message, or `NO PANIC`.
fn outcome(home: &std::path::Path) -> String {
    let result = std::panic::catch_unwind(|| {
        let _ = support::puck(Some(home), false);
    });
    match result {
        Ok(()) => "NO PANIC".to_string(),
        Err(p) => p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_string()))
            .unwrap_or_default(),
    }
}

/// The process's own `BRAIN_*` variables are removed from the spawn. Positive control: the test
/// re-runs itself with two made-up `BRAIN_*` variables exported and asserts the child saw both
/// and removed both (a check over an environment that holds none would pass whatever the helper
/// did).
#[test]
fn the_helper_removes_brain_variables_from_the_spawn() {
    let name = "the_helper_removes_brain_variables_from_the_spawn";
    if std::env::var_os(CHILD).is_none() {
        let stdout = reexec(
            name,
            &[
                ("BRAIN_DB_PATH", "/nonexistent/brain.db".as_ref()),
                ("BRAIN_X_MADE_UP", "1".as_ref()),
            ],
        );
        for var in ["BRAIN_DB_PATH", "BRAIN_X_MADE_UP"] {
            assert!(
                stdout.contains(&format!("removed {var}")),
                "the child did not remove {var}: {stdout}"
            );
        }
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let cmd = support::puck(Some(home.path()), false);
    for var in ["BRAIN_DB_PATH", "BRAIN_X_MADE_UP"] {
        let got = cmd.get_envs().find(|(k, _)| *k == var).map(|(_, v)| v);
        assert_eq!(got, Some(None), "{var} was not removed from the spawn");
        println!("removed {var}");
    }
}

/// A HOME that does not exist yet and resolves to the process's own HOME (`<HOME>/nonexistent/..`)
/// is refused, and nothing is created on the way to the refusal: the guard resolves the path
/// without making a directory. Run in a child whose `HOME` is a tempdir; the child reports
/// whether `nonexistent` exists afterwards, so a guard that regressed to create-then-compare
/// fails the parent's assertion and creates the directory only in that tempdir.
#[test]
fn the_helper_refuses_a_nonexistent_path_that_resolves_to_the_process_home() {
    let name = "the_helper_refuses_a_nonexistent_path_that_resolves_to_the_process_home";
    if std::env::var_os(CHILD).is_none() {
        let own = tempfile::tempdir().unwrap();
        let stdout = reexec(name, &[("HOME", own.path().as_os_str())]);
        assert!(
            stdout.contains("the process's own HOME"),
            "the guard did not refuse: {stdout}"
        );
        assert!(
            stdout.contains("created nonexistent: false"),
            "the guard created a directory before refusing: {stdout}"
        );
        return;
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    println!("{}", outcome(&home.join("nonexistent").join("..")));
    println!("created nonexistent: {}", home.join("nonexistent").exists());
}

/// The `PUCK_RUNNER_HOME` arm of the same guard: the child's `PUCK_RUNNER_HOME` is a tempdir and
/// it passes exactly that directory, so the panic must name `PUCK_RUNNER_HOME`.
#[test]
fn the_helper_refuses_the_runner_home() {
    let name = "the_helper_refuses_the_runner_home";
    if std::env::var_os(CHILD).is_none() {
        let runner = tempfile::tempdir().unwrap();
        let process_home = tempfile::tempdir().unwrap();
        let stdout = reexec(
            name,
            &[
                ("PUCK_RUNNER_HOME", runner.path().as_os_str()),
                ("HOME", process_home.path().as_os_str()),
            ],
        );
        assert!(
            stdout.contains("PUCK_RUNNER_HOME"),
            "the guard did not name PUCK_RUNNER_HOME: {stdout}"
        );
        assert!(
            !stdout.contains("NO PANIC"),
            "the guard did not refuse: {stdout}"
        );
        return;
    }
    let runner = std::path::PathBuf::from(std::env::var_os("PUCK_RUNNER_HOME").unwrap());
    println!("{}", outcome(&runner));
}

#[test]
fn the_helper_writes_a_ds2_naming_an_empty_regular_file_in_the_home() {
    let home = tempfile::tempdir().unwrap();
    let cmd = support::puck(Some(home.path()), true);
    let ds2 = home.path().join(".config/puck/brain.toml");
    let table: toml::Table = fs::read_to_string(&ds2).unwrap().parse().unwrap();
    let db = table["database"]["path"].as_str().unwrap();
    assert_eq!(db, home.path().join("brain.db").to_str().unwrap());
    let meta = fs::metadata(db).unwrap();
    assert!(
        meta.is_file() && meta.len() == 0,
        "{db} is not an empty regular file"
    );
    let home_env = cmd
        .get_envs()
        .find(|(k, _)| *k == "HOME")
        .and_then(|(_, v)| v);
    assert_eq!(home_env, Some(home.path().as_os_str()));
}

/// Every `.rs` file under `dir`, `target` directories skipped.
fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_none_or(|n| n != "target") {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether `text` names the built `puck` the way a test would to spawn it: the cargo-provided
/// path variable, or assert_cmd's `cargo_bin` function and its two macros, where the statement
/// (up to its `)` or `;`, at most 80 characters) holds `puck`. That also catches a split
/// literal such as `concat!("<var>", "puck")`, and leaves other binaries' lookups alone
/// (`fake-claude`, `check-scratch-clean`). A split inside the variable's own name is not caught.
/// The markers are assembled from pieces so this file does not name them whole.
fn names_the_built_puck(text: &str) -> bool {
    let markers = [["CARGO_BIN", "_EXE_"].concat(), ["cargo", "_bin"].concat()];
    markers.iter().any(|marker| {
        text.match_indices(marker.as_str()).any(|(at, _)| {
            let statement: String = text
                .get(at..)
                .unwrap_or_default()
                .chars()
                .take(80)
                .take_while(|c| !matches!(c, ')' | ';'))
                .collect();
            statement.contains("puck")
        })
    })
}

/// The controls for [`names_the_built_puck`]: each form of naming `puck` is caught, and another
/// binary's lookup is not.
#[test]
fn the_spawn_site_pin_catches_each_form_and_only_puck() {
    let var = ["CARGO_BIN", "_EXE_"].concat();
    let func = ["cargo", "_bin"].concat();
    for caught in [
        format!("env!(\"{var}puck\")"),
        format!("concat!(\"{var}\", \"puck\")"),
        format!("Command::{func}(\"puck\")"),
        format!("{func}!(\"puck\")"),
        format!("{func}_cmd!(\"puck\")"),
        format!("{func}(\n    \"puck\",\n)"),
    ] {
        assert!(names_the_built_puck(&caught), "{caught}");
    }
    for ignored in [
        format!("env!(\"{var}fake-claude\")"),
        format!("Command::{func}(\"check-scratch-clean\")"),
        "let x = 1;".to_string(),
    ] {
        assert!(!names_the_built_puck(&ignored), "{ignored}");
    }
}

/// R-20 criterion 3: no file under `cmd` and `libs` but `cmd/puck/tests/support/mod.rs` names
/// the built `puck` (see [`names_the_built_puck`]). A tree walk, not the spec's `git grep`: it
/// reads only `.rs` files, skips `target` directories, and counts an untracked new file, which
/// `git grep` does not. A spawn that takes the helper's `get_program()` and builds its own
/// `Command::new` must copy the helper's environment onto it (as `hook_brain_notice.rs` does):
/// this test cannot see that, and a bare `Command::new` of that path would skip the helper's
/// `HOME` and `BRAIN_*` handling. The control: the helper itself must be found, or the walk
/// ranged over nothing.
#[test]
fn only_the_spawn_helper_names_the_built_puck() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for top in ["cmd", "libs"] {
        rust_files(&root.join(top), &mut files);
    }
    let mut hits: Vec<String> = files
        .iter()
        .filter(|f| {
            let text = fs::read(f).unwrap();
            names_the_built_puck(&String::from_utf8_lossy(&text))
        })
        .map(|f| {
            f.canonicalize()
                .unwrap()
                .strip_prefix(root.canonicalize().unwrap())
                .unwrap()
                .display()
                .to_string()
        })
        .collect();
    hits.sort();
    assert!(
        hits.contains(&"cmd/puck/tests/support/mod.rs".to_string()),
        "control: the walk must find the helper: {hits:?}"
    );
    assert_eq!(
        hits,
        ["cmd/puck/tests/support/mod.rs"],
        "a second file spawns puck itself"
    );
}

#[test]
fn a_spawn_that_asks_for_no_ds2_gets_none() {
    let home = tempfile::tempdir().unwrap();
    let _ = support::puck(Some(home.path()), false);
    assert!(
        !home.path().join(".config").exists(),
        "a DS-2 was written under $HOME/.config"
    );
    assert!(!home.path().join("brain.db").exists());
}
