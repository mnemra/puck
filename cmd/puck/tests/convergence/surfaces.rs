// A fixture module: clippy.toml's carve-outs reach only `#[test]` fn bodies.
#![expect(
    clippy::panic,
    reason = "fixture helper; a surface this file does not know should panic the test"
)]

//! R-11 criteria 1, 2 and 5 and R-15 criterion 2: the six surfaces that reach `brain` (R-11's
//! range: `stash-load`, `task-load`, `stash-trigger`, `puck retro`, `puck hook retro-opening`
//! and `puck status`), and the model text of every surface, per R-9 reason id.

use std::collections::BTreeSet;
use std::fs;
use std::process::Command;

use serde_json::Value;

use crate::fixtures::{Db, REFUSAL, Run, Tree, git_repo, logging_stand_in, reason_fixtures, run};
use crate::hooks::start_payload;
use crate::patterns::assert_matches_none_of_the_seven;
use crate::support;

/// R-10's fixed sentence to the model, word for word.
const SENTENCE: &str =
    "Run no brain command until then, and do not try to set brain up yourself: tell the person.";
const RETIRED: [&str; 3] = [
    "PUCK_STASH_STOPS",
    "PUCK_STASH_DISABLE",
    "PUCK_RESUME_GUARD_DISABLE",
];

const SURFACES: [&str; 6] = [
    "stash-load",
    "task-load",
    "stash-trigger",
    "retro draw",
    "hook retro-opening",
    "status",
];

/// `surface` on `tree`, with `env` added to its environment.
fn spawn_surface(tree: &Tree, surface: &str, env: &[(&str, String)]) -> Run {
    let stop = serde_json::json!({
        "hook_event_name": "Stop",
        "session_id": "s-1",
        "cwd": tree.repo,
        "stop_hook_active": false,
    })
    .to_string()
    .into_bytes();
    let (mut cmd, stdin): (Command, Vec<u8>) = match surface {
        "stash-load" | "task-load" => (tree.python_hook(surface), start_payload(tree)),
        "stash-trigger" => (tree.python_hook("stash-trigger"), stop),
        "retro draw" => {
            let mut cmd = tree.puck();
            cmd.args(["retro", "draw", "--base", "HEAD"]);
            (cmd, Vec::new())
        }
        "hook retro-opening" => {
            let mut cmd = tree.puck();
            cmd.args(["hook", "retro-opening"]);
            (cmd, start_payload(tree))
        }
        "status" => {
            let mut cmd = tree.puck();
            cmd.arg("status");
            (cmd, Vec::new())
        }
        other => panic!("not a surface: {other}"),
    };
    for (key, value) in env {
        cmd.env(key, value);
    }
    run(cmd, &tree.repo, &stdin, &tree.scratch())
}

/// R-11 criterion 1: with DS-2 naming a missing database, no surface calls the `brain` stand-in
/// beside `puck`, and no file exists at the database path (nor its directory).
#[test]
fn r11_no_surface_runs_brain_when_the_database_is_missing() {
    for surface in SURFACES {
        let tree = Tree::new(Db::Missing);
        spawn_surface(&tree, surface, &[]);
        assert_eq!(tree.brain_calls(), "", "{surface}: brain was called");
        assert!(
            !tree.missing_db.exists() && !tree.missing_db.parent().unwrap().exists(),
            "{surface}: a file or directory appeared at the database path"
        );
    }
}

/// R-11 criterion 2: each surface reaches its first `brain` call when set up (the control, the
/// stand-in's log non-empty), and with DS-2 naming an existing database none prints
/// `brain-not-set-up`.
#[test]
fn r11_each_surface_reaches_brain_when_set_up_and_prints_no_refusal() {
    for surface in SURFACES {
        let tree = Tree::new(Db::Existing);
        let ran = spawn_surface(&tree, surface, &[]);
        assert!(
            !tree.brain_calls().is_empty(),
            "{surface}: the control: brain was not reached; out {:?} err {:?}",
            ran.out,
            ran.err
        );
        assert!(
            !ran.out.contains(REFUSAL) && !ran.err.contains(REFUSAL),
            "{surface}: {:?} {:?}",
            ran.out,
            ran.err
        );
    }
}

/// R-15 criterion 2: with DS-2 naming an existing database, and `PATH` and `CLAUDE_PLUGIN_ROOT`
/// both naming a directory of stand-ins that log a call, no surface calls them, while the
/// `brain` beside `puck` logs a call from each surface (the control).
#[test]
fn r15_no_surface_finds_puck_or_brain_through_path_or_plugin_root() {
    for surface in SURFACES {
        let tree = Tree::new(Db::Existing);
        // A lookup through CLAUDE_PLUGIN_ROOT has the form `${CLAUDE_PLUGIN_ROOT}/bin/<x>`;
        // the stand-ins sit there, and directly under the root too, and on PATH.
        let decoy = tree.base.join("decoy");
        let decoy_bin = decoy.join("bin");
        fs::create_dir_all(&decoy_bin).unwrap();
        for dir in [&decoy, &decoy_bin] {
            for name in ["puck", "brain"] {
                logging_stand_in(&dir.join(name), "calls.log");
            }
        }
        // `python3` and `git` stay reachable; the decoys come first.
        let path = format!(
            "{}:{}:/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin",
            decoy_bin.display(),
            decoy.display()
        );
        spawn_surface(
            &tree,
            surface,
            &[
                ("PATH", path),
                ("CLAUDE_PLUGIN_ROOT", decoy.display().to_string()),
            ],
        );
        for dir in [&decoy, &decoy_bin] {
            assert_eq!(
                fs::read_to_string(dir.join("calls.log")).unwrap_or_default(),
                "",
                "{surface}: a stand-in in {} was called through PATH or CLAUDE_PLUGIN_ROOT",
                dir.display()
            );
        }
        assert!(
            !tree.brain_calls().is_empty(),
            "{surface}: the control: the brain beside puck was not called"
        );
    }
}

/// R-11 criterion 5, whole, for each R-9 reason id on its fixture (`database-path-unreadable`
/// skipped as root), in a git cwd, all three retired variables exported and DS-1
/// `resume_guard_disable = true`: `hook-state`'s `brain.reason`, each `puck status` brain line,
/// `puck retro draw`'s whole stderr and R-10's `additionalContext`.
#[test]
fn r11_c5_the_model_text_of_every_surface_per_reason_id() {
    let fixtures = reason_fixtures(true);
    assert!(fixtures.len() >= 8, "the fixtures");
    let mut contexts: Vec<(String, String)> = Vec::new();
    for fx in &fixtures {
        let id = fx.id;
        let repo = fx.base.join("repo");
        git_repo(&repo);
        let spawn = |args: &[&str], stdin: &[u8]| -> Run {
            let mut cmd = support::puck(Some(&fx.home), false);
            cmd.args(args);
            for name in RETIRED {
                cmd.env(name, "1");
            }
            run(cmd, &repo, stdin, &fx.base.join("scratch"))
        };

        // `hook-state`'s `brain.reason` equals the id
        let state = spawn(&["config", "hook-state"], b"");
        let object: Value = serde_json::from_str(state.out.trim()).unwrap();
        assert_eq!(
            object["brain"],
            serde_json::json!({"set_up": false, "reason": id}),
            "{id}: hook-state"
        );

        // each `puck status` brain line ends with exactly `brain-not-set-up: <id>`
        let status = spawn(&["status"], b"");
        let lines: Vec<&str> = status
            .out
            .lines()
            .filter(|line| line.contains(REFUSAL))
            .collect();
        assert!(
            !lines.is_empty(),
            "{id}: status printed no brain line: {:?}",
            status.out
        );
        for line in lines {
            assert!(
                line.ends_with(&format!("brain-not-set-up: {id}")),
                "{id}: status line {line:?}"
            );
        }

        // `puck retro draw` prints exactly the one line as its whole stderr
        let draw = spawn(&["retro", "draw", "--base", "HEAD"], b"");
        assert_eq!(
            draw.err,
            format!("brain-not-set-up: {id}\n"),
            "{id}: retro draw"
        );
        assert_eq!(draw.out, "", "{id}: retro draw stdout");

        // R-10's additionalContext
        let notice = spawn(
            &["hook", "retired-variable-notice"],
            br#"{"hook_event_name":"SessionStart","session_id":"s-1","source":"startup"}"#,
        );
        let printed: Value = serde_json::from_str(notice.out.trim()).unwrap();
        let context = printed["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(context.contains(SENTENCE), "{id}: {context:?}");
        assert!(
            context.contains(REFUSAL) && context.contains(id),
            "{id}: {context:?}"
        );
        assert_eq!(context.lines().count(), 1, "{id}: one line");
        for written in [fx.base.to_str().unwrap(), "zqxj", "a/b/c.db"] {
            assert!(
                !context.contains(written),
                "{id}: holds {written:?}: {context:?}"
            );
        }
        for os_error in [
            "No such file",
            "Permission denied",
            "os error",
            "Not a directory",
        ] {
            assert!(
                !context.contains(os_error),
                "{id}: OS error text in {context:?}"
            );
        }
        assert_matches_none_of_the_seven(&context);
        contexts.push((id.to_owned(), context));
    }
    // identical across ids once the id is removed
    let shapes: BTreeSet<String> = contexts
        .iter()
        .map(|(id, context)| context.replace(id.as_str(), "<id>"))
        .collect();
    assert_eq!(
        shapes.len(),
        1,
        "the line differs beyond its id: {shapes:?}"
    );
}
