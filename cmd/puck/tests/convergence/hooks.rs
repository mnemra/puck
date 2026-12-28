// A fixture module: clippy.toml's carve-outs reach only `#[test]` fn bodies.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! R-19 criteria 6 and 7, the hooks: each refused hook does its work set up and nothing with no
//! DS-2; each exempt one keeps its outcome on every R-9 reason fixture.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::fixtures::{Db, REFUSAL, Run, Tree, git_repo, reason_fixtures, run};
use crate::support;

const SESSION: &str = "7d3e91a0-2222-4333-8444-555566667777";
const AGENT: &str = "abc123def4567890";
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");

fn digest16(session: &str) -> String {
    Sha256::digest(session.as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A refused hook: how to run it on its fixture, and what its work looks like when it ran.
struct Hook {
    name: &'static str,
    /// The command and its stdin, built on the tree.
    spawn: fn(&Tree) -> (Command, Vec<u8>),
    /// Whether the work showed: the check of the control, with DS-2 naming an existing database.
    worked: fn(&Tree, &Run) -> bool,
}

pub(crate) fn start_payload(tree: &Tree) -> Vec<u8> {
    json!({
        "hook_event_name": "SessionStart",
        "session_id": SESSION,
        "cwd": tree.repo,
        "source": "startup",
    })
    .to_string()
    .into_bytes()
}

fn marker(tree: &Tree) -> PathBuf {
    tree.tmpdir
        .join(format!("puck-close-{}", digest16(SESSION)))
}

/// The two linked-worktree fixture `upstream drift` speaks from: a repository whose
/// `plugin-public/.claude-plugin/plugin.json` names this plugin, and a lane of it.
fn drift_lane(tree: &Tree) -> (PathBuf, PathBuf) {
    let main = tree.base.join("main-co");
    fs::create_dir_all(main.join("plugin-public/.claude-plugin")).unwrap();
    let repo = git2::Repository::init(&main).unwrap();
    fs::write(
        main.join("plugin-public/.claude-plugin/plugin.json"),
        format!(r#"{{"name":"{PLUGIN}"}}"#),
    )
    .unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_path(Path::new("plugin-public/.claude-plugin/plugin.json"))
        .unwrap();
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    let sig = git2::Signature::now("t", "t@example.invalid").unwrap();
    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        "manifest",
        &repo.find_tree(tree_id).unwrap(),
        &[],
    )
    .unwrap();
    let lane = tree.base.join("lane");
    repo.worktree("lane", &lane, None).unwrap();
    let claude = tree.base.join("claude");
    fs::write(&claude, "#!/bin/sh\nprintf '2.1.1 (Claude Code)\\n'\n").unwrap();
    fs::set_permissions(&claude, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    (lane, claude)
}

fn hooks() -> Vec<Hook> {
    vec![
        Hook {
            name: "stash-load",
            spawn: |t| (t.python_hook("stash-load"), start_payload(t)),
            worked: |t, _| !t.brain_calls().is_empty(),
        },
        Hook {
            name: "task-load",
            spawn: |t| (t.python_hook("task-load"), start_payload(t)),
            worked: |t, _| !t.brain_calls().is_empty(),
        },
        Hook {
            name: "stash-trigger",
            spawn: |t| {
                let payload = json!({
                    "hook_event_name": "Stop",
                    "session_id": SESSION,
                    "cwd": t.repo,
                    "stop_hook_active": false,
                });
                (
                    t.python_hook("stash-trigger"),
                    payload.to_string().into_bytes(),
                )
            },
            worked: |t, _| !t.brain_calls().is_empty(),
        },
        Hook {
            name: "retro-opening",
            spawn: |t| {
                let mut cmd = t.puck();
                cmd.args(["hook", "retro-opening"]);
                (cmd, start_payload(t))
            },
            worked: |t, _| !t.brain_calls().is_empty(),
        },
        Hook {
            name: "canon session-agent",
            spawn: |t| {
                let mut cmd = t.puck();
                cmd.args(["canon", "session-agent"]);
                let payload = json!({"hook_event_name": "SessionStart", "session_id": SESSION, "agent_type": "Other"});
                (cmd, payload.to_string().into_bytes())
            },
            worked: |_, r| r.out.contains("SESSION AGENT: reason=not-session-agent"),
        },
        Hook {
            name: "upstream drift",
            spawn: |t| {
                let (lane, claude) = drift_lane(t);
                let mut cmd = t.puck();
                cmd.args(["upstream", "drift", "--state-dir"])
                    .arg(t.base.join("state"))
                    .arg("--changelog")
                    .arg(t.base.join("changelog.md"))
                    .arg("--claude-bin")
                    .arg(claude);
                let payload =
                    json!({"hook_event_name": "SessionStart", "session_id": SESSION, "cwd": lane});
                (cmd, payload.to_string().into_bytes())
            },
            worked: |_, r| r.out.contains("lane worktree 'lane'"),
        },
        Hook {
            name: "history-guard",
            spawn: |t| {
                let mut cmd = t.puck();
                cmd.args(["hook", "history-guard"]);
                let payload = json!({
                    "hook_event_name": "PreToolUse",
                    "tool_name": "Write",
                    "tool_input": {
                        "file_path": t.repo.join("CLAUDE.md"),
                        "content": "ruled 2031-01-01\n",
                    },
                    "cwd": t.repo,
                });
                (cmd, payload.to_string().into_bytes())
            },
            worked: |_, r| r.out.contains("\"permissionDecision\":\"deny\""),
        },
        Hook {
            name: "close-mark on PreToolUse",
            spawn: |t| {
                let mut cmd = t.puck();
                cmd.args(["hook", "close-mark"]);
                let payload = json!({
                    "hook_event_name": "PreToolUse",
                    "tool_name": "Skill",
                    "tool_input": {"skill": "puck:end-session"},
                    "session_id": SESSION,
                    "cwd": "/nonexistent/fixture",
                });
                (cmd, payload.to_string().into_bytes())
            },
            worked: |t, _| marker(t).exists(),
        },
        Hook {
            name: "close-mark on UserPromptExpansion",
            spawn: |t| {
                let mut cmd = t.puck();
                cmd.args(["hook", "close-mark"]);
                let payload = json!({
                    "hook_event_name": "UserPromptExpansion",
                    "session_id": SESSION,
                    "command_name": "end-session",
                    "cwd": "/nonexistent/fixture",
                });
                (cmd, payload.to_string().into_bytes())
            },
            worked: |t, _| marker(t).exists(),
        },
        Hook {
            name: "close-verdict",
            spawn: |t| {
                fs::write(marker(t), b"").unwrap();
                let mut cmd = t.puck();
                cmd.args(["hook", "close-verdict"]);
                let payload = json!({
                    "hook_event_name": "Stop",
                    "session_id": SESSION,
                    "background_tasks": [],
                    "stop_hook_active": false,
                    "last_assistant_message": "hi",
                });
                (cmd, payload.to_string().into_bytes())
            },
            worked: |_, r| r.out.contains("systemMessage"),
        },
    ]
}

/// One refused hook on `tree`.
fn spawn(hook: &Hook, tree: &Tree) -> Run {
    let (cmd, stdin) = (hook.spawn)(tree);
    run(cmd, &tree.repo, &stdin, &tree.scratch())
}

/// R-19 criterion 6, the control: with DS-2 naming an existing database each refused hook does
/// its work.
#[test]
fn r19_each_refused_hook_does_its_work_when_brain_is_set_up() {
    for hook in hooks() {
        let tree = Tree::new(Db::Existing);
        let ran = spawn(&hook, &tree);
        assert!(
            (hook.worked)(&tree, &ran),
            "{}: no work showed: out {:?} err {:?} brain {:?}",
            hook.name,
            ran.out,
            ran.err,
            tree.brain_calls()
        );
        assert!(!ran.out.contains(REFUSAL), "{}: {:?}", hook.name, ran.out);
    }
}

/// R-19 criterion 6: with no DS-2 each refused hook exits 0 with empty stdout, the `brain`
/// stand-in's log empty, and no file created anywhere under the tree but its scratch area.
#[test]
fn r19_each_refused_hook_does_nothing_with_no_ds2() {
    for hook in hooks() {
        // Given a fixture the hook works on when set up, with no DS-2
        let tree = Tree::new(Db::NoDs2);
        // The two fixtures that must exist before the run (a marker, a lane) are made by the
        // spawn; the snapshot is taken after them, so only the hook's own writes differ.
        let (cmd, stdin) = (hook.spawn)(&tree);
        let before = tree.snapshot();
        // When it runs
        let ran = run(cmd, &tree.repo, &stdin, &tree.scratch());
        // Then it exits 0 and prints nothing, runs no brain and creates no file
        assert_eq!(
            ran.code,
            Some(0),
            "{}: exit; stderr {:?}",
            hook.name,
            ran.err
        );
        assert_eq!(ran.out, "", "{}: stdout", hook.name);
        assert_eq!(tree.brain_calls(), "", "{}: brain was called", hook.name);
        assert_eq!(
            tree.snapshot(),
            before,
            "{}: a file appeared under the tree",
            hook.name
        );
    }
}

/// R-19 criterion 7, on each R-9 reason fixture (the unreadable one skipped as root):
/// `resume-guard` denies a payload that is not a JSON object (S-G1) and `review-model-guard`
/// denies a reviewer dispatch with no `model`.
#[test]
fn r19_the_exempt_guards_deny_on_every_reason_fixture() {
    let fixtures = reason_fixtures(false);
    assert!(fixtures.len() >= 8, "the fixtures");
    for fx in &fixtures {
        for (verb, stdin) in [
            ("resume-guard", "not json at all\n".to_owned()),
            (
                "review-model-guard",
                json!({
                    "hook_event_name": "PreToolUse",
                    "tool_name": "Agent",
                    "tool_input": {"subagent_type": "puck:Warden", "prompt": "p"},
                })
                .to_string(),
            ),
        ] {
            let mut cmd = support::puck(Some(&fx.home), false);
            cmd.args(["hook", verb]);
            let ran = run(cmd, &fx.base, stdin.as_bytes(), &fx.base.join("scratch"));
            assert!(
                !ran.out.contains(REFUSAL) && !ran.err.contains(REFUSAL),
                "{verb} on {}: printed the refusal: {:?} {:?}",
                fx.id,
                ran.out,
                ran.err
            );
            let out: Value = serde_json::from_str(ran.out.trim())
                .unwrap_or_else(|e| panic!("{} on {}: {e}: {:?}", verb, fx.id, ran.out));
            assert_eq!(
                out["hookSpecificOutput"]["permissionDecision"], "deny",
                "{verb} on {}: {:?}",
                fx.id, ran.out
            );
        }
    }
}

/// R-19 criterion 7, no DS-2: `reclaim-agent-target` deletes the ignored `target/` of its own
/// fixture, and `stash-trigger`'s `SessionEnd` cleanup removes its session's state file.
#[test]
fn r19_reclaim_and_the_session_end_cleanup_work_with_no_ds2() {
    let tree = Tree::new(Db::NoDs2);

    // Given an agent worktree whose cargo `target/` is ignored
    let repo_dir = tree.base.join("agents-repo");
    fs::create_dir_all(&repo_dir).unwrap();
    git_repo(&repo_dir);
    fs::write(repo_dir.join(".gitignore"), "/target/\n").unwrap();
    let repo = git2::Repository::open(&repo_dir).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(".gitignore")).unwrap();
    index.write().unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    let sig = git2::Signature::now("t", "t@example.invalid").unwrap();
    let tree_id = index.write_tree().unwrap();
    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        "ignore target",
        &repo.find_tree(tree_id).unwrap(),
        &[&parent],
    )
    .unwrap();
    let wt = repo_dir
        .join(".claude/worktrees")
        .join(format!("agent-{AGENT}"));
    fs::create_dir_all(wt.parent().unwrap()).unwrap();
    repo.worktree(&format!("agent-{AGENT}"), &wt, None).unwrap();
    let wt = fs::canonicalize(wt).unwrap();
    fs::create_dir_all(wt.join("target/debug")).unwrap();
    fs::write(wt.join("target/debug/blob"), vec![b'0'; 4096]).unwrap();
    fs::write(wt.join("target/debug/.cargo-lock"), "").unwrap();
    fs::write(
        wt.join("target/CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by cargo.\n",
    )
    .unwrap();

    // When the SubagentStop hook runs with no DS-2
    let mut cmd = tree.puck();
    cmd.args(["hook", "reclaim-agent-target"]);
    let payload =
        json!({"hook_event_name": "SubagentStop", "cwd": wt, "agent_id": AGENT, "agent_type": "x"});
    let ran = run(
        cmd,
        &tree.base,
        payload.to_string().as_bytes(),
        &tree.scratch(),
    );

    // Then the target is gone and the worktree stays
    assert_eq!(ran.code, Some(0), "{:?}", ran.err);
    assert!(
        !ran.out.contains(REFUSAL) && !ran.err.contains(REFUSAL),
        "reclaim-agent-target printed the refusal: {:?} {:?}",
        ran.out,
        ran.err
    );
    assert!(!wt.join("target").exists(), "{:?} {:?}", ran.out, ran.err);
    assert!(wt.exists());

    // Given a session's state file, and the cleanup payload
    let state = tree
        .tmpdir
        .join(format!("puck-stash-{}.json", digest16(SESSION)));
    fs::write(&state, "{}").unwrap();
    let end = json!({"hook_event_name": "SessionEnd", "session_id": SESSION});
    // When stash-trigger runs it with no DS-2
    let ran = run(
        tree.python_hook("stash-trigger"),
        &tree.repo,
        end.to_string().as_bytes(),
        &tree.scratch(),
    );
    // Then the file is removed and no brain ran
    assert_eq!(ran.code, Some(0), "{:?}", ran.err);
    assert!(
        !state.exists(),
        "the state file survived the SessionEnd cleanup"
    );
    assert_eq!(tree.brain_calls(), "");
}

/// R-19: `guard-off-notice` is exempt: with no DS-2 it exits 0 and prints no refusal.
#[test]
fn r19_guard_off_notice_prints_no_refusal_with_no_ds2() {
    let tree = Tree::new(Db::NoDs2);
    let mut cmd = tree.puck();
    cmd.args(["hook", "guard-off-notice"]);
    let ran = run(cmd, &tree.repo, &start_payload(&tree), &tree.scratch());
    assert_eq!(ran.code, Some(0), "{:?}", ran.err);
    assert!(
        !ran.out.contains(REFUSAL) && !ran.err.contains(REFUSAL),
        "{:?} {:?}",
        ran.out,
        ran.err
    );
    assert_eq!(tree.brain_calls(), "");
}

/// R-19: R-10's notice verb is exempt: with no DS-2 on a `startup` it prints the refusal's
/// notice.
#[test]
fn r19_the_notice_verb_prints_the_refusal_with_no_ds2() {
    let tree = Tree::new(Db::NoDs2);
    let mut cmd = tree.puck();
    cmd.args(["hook", "retired-variable-notice"]);
    let ran = run(cmd, &tree.repo, &start_payload(&tree), &tree.scratch());
    assert_eq!(ran.code, Some(0), "{:?}", ran.err);
    assert!(ran.out.contains(REFUSAL), "{:?}", ran.out);
    assert_eq!(tree.brain_calls(), "");
}
