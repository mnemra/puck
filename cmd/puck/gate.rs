//! R-19's gate (`docs/specs/2026-11-19-puck-config.md`, brain task #4814): while R-9's
//! verdict is not set up, every `puck` command and hook refuses except a closed list.
//!
//! It runs once, in `main`, after clap has parsed the arguments, so `--help` and `--version`
//! (clap answers them before `main` has a command) are never gated. [`class_of`] matches the
//! parsed command down to its action with no wildcard arm: a new command or action does not
//! compile until someone classes it. [`gate`] classifies before it reads: only a refused
//! class takes R-9's verdict, so an exempt command never waits on DS-2 or the database path
//! for the gate. The classes this module holds are checked, member by member, against the
//! clap tree and `plugin-public/hooks/hooks.json` by this file's reconciliation test.

use std::io::Write as _;

use crate::Command;
use crate::brain_verdict::{Reason, Verdict};
use crate::canon::CanonAction;
use crate::config::ConfigAction;
use crate::floor::FloorAction;
use crate::hook::HookAction;
use crate::plugin::PluginAction;
use crate::skill::SkillAction;

/// What R-19 says a parsed command does while brain is not set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    /// Runs as it does set up.
    Exempt,
    /// Refuses: exit 1, nothing on stdout, `brain-not-set-up: <id>` as the whole stderr.
    RefusedCommand,
    /// A registered hook, refusing silently: exit 0, nothing printed (it must never block a
    /// session).
    RefusedHook,
}

/// What `main` does with the parsed command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    Proceed,
    /// The command refuses; `hook` says whether it does so silently with exit 0.
    Refuse {
        hook: bool,
        reason: Reason,
    },
}

/// R-19's class of a parsed command. Every arm names its variant: there is no `_`.
pub(crate) fn class_of(command: &Command) -> Class {
    match command {
        Command::Canon { action } => match action {
            CanonAction::Render { .. } | CanonAction::CheckRecords { .. } => Class::RefusedCommand,
            CanonAction::SessionAgent => Class::RefusedHook,
        },
        Command::Skill { action } => match action {
            SkillAction::CheckLimits { .. } | SkillAction::CheckMarkers { .. } => {
                Class::RefusedCommand
            }
        },
        Command::Plugin { action } => match action {
            PluginAction::Frontmatter(_)
            | PluginAction::Skeleton(_)
            | PluginAction::Roster { .. }
            | PluginAction::Preload { .. }
            | PluginAction::Collisions(_)
            | PluginAction::ReadonlyAgents(_) => Class::RefusedCommand,
        },
        Command::Merge(args) => crate::merge::gate_class(args),
        Command::Upstream(args) => crate::upstream::gate_class(args),
        Command::Hook { action } => match action {
            HookAction::ReclaimAgentTarget { .. }
            | HookAction::ResumeGuard
            | HookAction::GuardOffNotice
            | HookAction::RetiredVariableNotice
            | HookAction::ReviewModelGuard => Class::Exempt,
            HookAction::RetroOpening
            | HookAction::HistoryGuard
            | HookAction::CloseMark
            | HookAction::CloseVerdict => Class::RefusedHook,
        },
        Command::Retro(args) => crate::retro::gate_class(args),
        Command::Config { action } => match action {
            ConfigAction::Show | ConfigAction::HookState | ConfigAction::Setup => Class::Exempt,
        },
        Command::Home(args) => crate::home::gate_class(args),
        Command::Floor { action } => match action {
            FloorAction::Check(_) => Class::Exempt,
        },
        Command::Status(_) => Class::Exempt,
    }
}

/// The process exit code of a refusal, after printing what R-19 lets it print: a command
/// exits 1 with `brain-not-set-up: <R-9 reason id>` as its whole stderr, a hook exits 0 and
/// prints nothing. The line carries the closed id only (R-11's model text); a closed stderr
/// cannot be reported anywhere.
pub(crate) fn refuse(hook: bool, reason: Reason) -> i32 {
    if hook {
        return 0;
    }
    drop(writeln!(
        std::io::stderr(),
        "brain-not-set-up: {}",
        reason.id()
    ));
    1
}

/// R-19's gate. `read` is R-9's verdict, taken in this run; it is called only for a command
/// whose class refuses, and then once.
///
/// A panic inside `read` (the TOML parser on DS-2 bytes is the plausible source) refuses as
/// `brain-config-unparseable`, the existing closed reason: a Rust panic exit (101, a panic
/// message) would break R-19's one-line refusal and a hook's exit-0 invariant.
pub(crate) fn gate(command: &Command, read: impl FnOnce() -> Verdict) -> Decision {
    let hook = match class_of(command) {
        Class::Exempt => return Decision::Proceed,
        Class::RefusedCommand => false,
        Class::RefusedHook => true,
    };
    // The panic payload is dropped on purpose: the refusal carries the closed reason id only.
    let verdict =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or_else(|_| {
            Verdict::NotSetUp {
                reason: Reason::BrainConfigUnparseable,
                detail: String::new(),
            }
        });
    match verdict {
        Verdict::SetUp { .. } => Decision::Proceed,
        Verdict::NotSetUp { reason, .. } => Decision::Refuse { hook, reason },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use clap::{CommandFactory as _, Parser as _};

    use super::*;
    use crate::Cli;

    /// R-19's table: every command and action in `puck`'s clap tree, the argv a spawn
    /// parses it from (arguments it accepts), and its class.
    const TABLE: &[(&str, &[&str], Class)] = &[
        ("canon render", &["canon", "render"], Class::RefusedCommand),
        (
            "canon check-records",
            &[
                "canon",
                "check-records",
                "--canon-root",
                "c",
                "--repo-root",
                "r",
                "--min-records",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "canon session-agent",
            &["canon", "session-agent"],
            Class::RefusedHook,
        ),
        (
            "skill check-limits",
            &[
                "skill",
                "check-limits",
                "--repo-root",
                "r",
                "--min-skills-per-root",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "skill check-markers",
            &[
                "skill",
                "check-markers",
                "--repo-root",
                "r",
                "--min-skills-per-root",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "plugin check-frontmatter",
            &[
                "plugin",
                "check-frontmatter",
                "--repo-root",
                "r",
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "plugin check-skeleton",
            &[
                "plugin",
                "check-skeleton",
                "--repo-root",
                "r",
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "plugin check-roster",
            &[
                "plugin",
                "check-roster",
                "--repo-root",
                "r",
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "plugin check-preload",
            &[
                "plugin",
                "check-preload",
                "--repo-root",
                "r",
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
                "--expect-refusing",
                "s",
            ],
            Class::RefusedCommand,
        ),
        (
            "plugin check-collisions",
            &[
                "plugin",
                "check-collisions",
                "--repo-root",
                "r",
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "plugin check-readonly-agents",
            &[
                "plugin",
                "check-readonly-agents",
                "--repo-root",
                "r",
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
            ],
            Class::RefusedCommand,
        ),
        (
            "merge land",
            &["merge", "land", "--repo", "r", "--branch", "b", "--as-is"],
            Class::RefusedCommand,
        ),
        (
            "merge delete-branch",
            &["merge", "delete-branch", "--repo", "r", "--branch", "b"],
            Class::RefusedCommand,
        ),
        (
            "merge delete-worktree",
            &["merge", "delete-worktree", "--repo", "r", "--worktree", "p"],
            Class::RefusedCommand,
        ),
        ("upstream drift", &["upstream", "drift"], Class::RefusedHook),
        (
            "upstream delta",
            &["upstream", "delta"],
            Class::RefusedCommand,
        ),
        (
            "upstream ack",
            &["upstream", "ack", "1.0.0"],
            Class::RefusedCommand,
        ),
        (
            "upstream docs",
            &["upstream", "docs", "--check"],
            Class::RefusedCommand,
        ),
        (
            "hook reclaim-agent-target",
            &["hook", "reclaim-agent-target"],
            Class::Exempt,
        ),
        (
            "hook retro-opening",
            &["hook", "retro-opening"],
            Class::RefusedHook,
        ),
        (
            "hook resume-guard",
            &["hook", "resume-guard"],
            Class::Exempt,
        ),
        (
            "hook guard-off-notice",
            &["hook", "guard-off-notice"],
            Class::Exempt,
        ),
        (
            "hook retired-variable-notice",
            &["hook", "retired-variable-notice"],
            Class::Exempt,
        ),
        (
            "hook review-model-guard",
            &["hook", "review-model-guard"],
            Class::Exempt,
        ),
        (
            "hook history-guard",
            &["hook", "history-guard"],
            Class::RefusedHook,
        ),
        (
            "hook close-mark",
            &["hook", "close-mark"],
            Class::RefusedHook,
        ),
        (
            "hook close-verdict",
            &["hook", "close-verdict"],
            Class::RefusedHook,
        ),
        ("retro draw", &["retro", "draw"], Class::RefusedCommand),
        ("retro next", &["retro", "next"], Class::RefusedCommand),
        (
            "retro verdict",
            &["retro", "verdict", "a:1", "upheld", "--by", "x"],
            Class::RefusedCommand,
        ),
        (
            "retro opening",
            &["retro", "opening"],
            Class::RefusedCommand,
        ),
        ("config show", &["config", "show"], Class::Exempt),
        (
            "config hook-state",
            &["config", "hook-state"],
            Class::Exempt,
        ),
        ("config setup", &["config", "setup"], Class::Exempt),
        ("home", &["home", "main"], Class::Exempt),
        ("home create", &["home", "create", "x"], Class::Exempt),
        ("home delete", &["home", "delete", "x"], Class::Exempt),
        ("home adopt", &["home", "adopt", "x"], Class::Exempt),
        ("home check", &["home", "check"], Class::Exempt),
        ("floor check", &["floor", "check"], Class::Exempt),
        ("status", &["status"], Class::Exempt),
    ];

    // ---- the reconciliation (R-19, "Reconciliation") --------------------------------------

    /// A `puck` member of the table.
    #[derive(Clone)]
    struct Member {
        path: String,
        class: Class,
    }

    /// One of the three Python hooks' `hooks.json` entries.
    #[derive(Clone)]
    struct PyHook {
        event: &'static str,
        name: &'static str,
        class: Class,
    }

    /// The closed table: every command and action of the clap tree, plus the three Python
    /// hooks' entries, each with its class.
    #[derive(Clone)]
    struct Table {
        puck: Vec<Member>,
        python: Vec<PyHook>,
    }

    impl Table {
        fn real() -> Self {
            Self {
                puck: TABLE
                    .iter()
                    .map(|(path, _, class)| Member {
                        path: (*path).to_owned(),
                        class: *class,
                    })
                    .collect(),
                python: vec![
                    PyHook {
                        event: "SessionStart",
                        name: "stash-load",
                        class: Class::RefusedHook,
                    },
                    PyHook {
                        event: "SessionStart",
                        name: "task-load",
                        class: Class::RefusedHook,
                    },
                    PyHook {
                        event: "Stop",
                        name: "stash-trigger",
                        class: Class::RefusedHook,
                    },
                    PyHook {
                        event: "SessionEnd",
                        name: "stash-trigger",
                        class: Class::Exempt,
                    },
                ],
            }
        }

        fn with_class(&self, path: &str, class: Class) -> Self {
            let mut copy = self.clone();
            for m in &mut copy.puck {
                if m.path == path {
                    m.class = class;
                }
            }
            copy
        }
    }

    /// R-19's exempt list, copied by hand from the requirement: each exempt table member's
    /// path, and the words the person-facing list (`hook_retired::EXEMPT`) must hold for it.
    const EXEMPT_PUCK: &[(&str, &str)] = &[
        ("config show", "puck config show"),
        ("config hook-state", "hook-state"),
        ("config setup", "setup"),
        ("hook resume-guard", "resume-guard"),
        ("hook guard-off-notice", "guard-off-notice"),
        ("hook review-model-guard", "review-model-guard"),
        ("status", "puck status"),
        ("home", "puck home"),
        ("home create", "puck home"),
        ("home delete", "puck home"),
        ("home adopt", "puck home"),
        ("home check", "puck home"),
        (
            "hook reclaim-agent-target",
            "puck hook reclaim-agent-target",
        ),
        ("floor check", "puck floor check"),
        (
            "hook retired-variable-notice",
            "puck hook retired-variable-notice",
        ),
    ];
    /// The exempt Python entry, as (event, hook name), and its words in the person-facing list.
    const EXEMPT_PYTHON: &[(&str, &str, &str)] =
        &[("SessionEnd", "stash-trigger", "stash-trigger's SessionEnd")];
    /// Words the person-facing list holds that no table member carries.
    const EXEMPT_ANYWHERE: &[&str] = &["--help", "--version"];
    /// R-19's closed list of events whose output cannot deny or block (R-7's pinned
    /// `hooks.md`): every other event, a new one included, counts as able to. Re-check
    /// against `hooks.md` at commit `7fa5ff82c6d63acea8c489c3721cbe0ae9cfb369`, the
    /// exit-code table, lines 1020 and 1022; the upstream-review triage in `CLAUDE.md`
    /// repeats the re-check when that table or the decision-control tables change.
    const CANNOT_DENY: &[&str] = &["SessionStart", "SessionEnd"];
    /// R-19's closed refusing list: (event, entry key), where the key is a `puck` member's
    /// path or a Python hook's name. Each refuses without opening a control.
    const REFUSING: &[(&str, &str)] = &[
        ("PreToolUse", "hook close-mark"),
        ("PreToolUse", "hook history-guard"),
        ("UserPromptExpansion", "hook close-mark"),
        ("Stop", "hook close-verdict"),
        ("Stop", "stash-trigger"),
    ];

    /// R-19's reconciliation: the table, the clap tree's runnable paths, a parsed
    /// `hooks.json` and the two closed lists agree. Every disagreement is one line.
    fn reconcile(
        table: &Table,
        tree: &[String],
        hooks: &serde_json::Value,
    ) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();

        // The table names exactly the tree's runnable members.
        let in_table: BTreeSet<&str> = table.puck.iter().map(|m| m.path.as_str()).collect();
        let in_tree: BTreeSet<&str> = tree.iter().map(String::as_str).collect();
        for path in in_tree.difference(&in_table) {
            errs.push(format!("tree member `{path}` is not in the table"));
        }
        for path in in_table.difference(&in_tree) {
            errs.push(format!("table member `{path}` is not in the tree"));
        }

        // The exempt set is exactly R-19's closed list.
        let want: BTreeSet<String> = EXEMPT_PUCK
            .iter()
            .map(|(path, _)| (*path).to_owned())
            .chain(
                EXEMPT_PYTHON
                    .iter()
                    .map(|(event, name, _)| format!("{event} {name}")),
            )
            .collect();
        let have: BTreeSet<String> = table
            .puck
            .iter()
            .filter(|m| m.class == Class::Exempt)
            .map(|m| m.path.clone())
            .chain(
                table
                    .python
                    .iter()
                    .filter(|h| h.class == Class::Exempt)
                    .map(|h| format!("{} {}", h.event, h.name)),
            )
            .collect();
        for member in have.difference(&want) {
            errs.push(format!(
                "`{member}` is exempt in the table, not in R-19's list"
            ));
        }
        for member in want.difference(&have) {
            errs.push(format!(
                "`{member}` is in R-19's exempt list, not exempt in the table"
            ));
        }

        // Every `hooks.json` entry is a table member of an allowed class on its event.
        let mut registered_puck: BTreeSet<String> = BTreeSet::new();
        let mut registered_python: BTreeSet<(String, String)> = BTreeSet::new();
        let Some(events) = hooks.get("hooks").and_then(serde_json::Value::as_object) else {
            errs.push("hooks.json has no `hooks` object".to_owned());
            return Err(errs);
        };
        for (event, groups) in events {
            let Some(groups) = groups.as_array() else {
                errs.push(format!("{event}: the value is not an array"));
                continue;
            };
            let mut entries = Vec::new();
            for group in groups {
                match group.get("hooks").and_then(serde_json::Value::as_array) {
                    Some(found) => entries.extend(found),
                    None => errs.push(format!("{event}: a matcher group has no `hooks` array")),
                }
            }
            for entry in entries {
                let command = entry
                    .get("command")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let (key, class) = if command == "${CLAUDE_PLUGIN_ROOT}/bin/puck" {
                    let args: Vec<&str> = entry
                        .get("args")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(serde_json::Value::as_str)
                        .collect();
                    // The longest table path that is a prefix of the argv.
                    let found = table
                        .puck
                        .iter()
                        .filter(|m| {
                            let words: Vec<&str> = m.path.split(' ').collect();
                            args.starts_with(&words)
                        })
                        .max_by_key(|m| m.path.len());
                    let Some(member) = found else {
                        errs.push(format!("{event}: puck argv {args:?} names no table member"));
                        continue;
                    };
                    registered_puck.insert(member.path.clone());
                    (member.path.clone(), member.class)
                } else if let Some(name) = command
                    .strip_prefix("python3 \"${CLAUDE_PLUGIN_ROOT}/hooks/")
                    .and_then(|rest| rest.strip_suffix('"'))
                {
                    let Some(row) = table
                        .python
                        .iter()
                        .find(|h| h.event == event && h.name == name)
                    else {
                        errs.push(format!("{event}: Python hook `{name}` has no table row"));
                        continue;
                    };
                    registered_python.insert((event.clone(), name.to_owned()));
                    (name.to_owned(), row.class)
                } else {
                    errs.push(format!(
                        "{event}: `{command}` is neither a puck argv nor one of the Python hooks"
                    ));
                    continue;
                };
                if class == Class::RefusedCommand {
                    errs.push(format!(
                        "{event}: `{key}` is a refused command, not a hook, and is registered"
                    ));
                }
                // Opt-out polarity: an event outside the cannot-deny list can deny or block.
                if !CANNOT_DENY.contains(&event.as_str()) && class != Class::Exempt {
                    if !REFUSING.contains(&(event.as_str(), key.as_str())) {
                        errs.push(format!(
                            "{event}: `{key}` refuses on an event that can deny and is not on the refusing list"
                        ));
                    }
                    if entry.get("onFailure").and_then(serde_json::Value::as_str) == Some("block") {
                        errs.push(format!(
                            "{event}: `{key}` refuses and carries onFailure: block"
                        ));
                    }
                }
            }
        }

        // A refused hook, and every `puck hook` action, is registered by some entry.
        for member in &table.puck {
            let is_hook = member.class == Class::RefusedHook || member.path.starts_with("hook ");
            if is_hook && !registered_puck.contains(&member.path) {
                errs.push(format!("hook `{}` is registered by no entry", member.path));
            }
        }
        for row in &table.python {
            if !registered_python.contains(&(row.event.to_owned(), row.name.to_owned())) {
                errs.push(format!(
                    "Python hook `{}` on {} is registered by no entry",
                    row.name, row.event
                ));
            }
        }

        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }

    /// The person-facing exempt list (`hook_retired::EXEMPT`) agrees with the exempt set.
    fn exempt_text_agrees(table: &Table, text: &str) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();
        for member in &table.puck {
            match (
                member.class,
                EXEMPT_PUCK.iter().find(|(p, _)| *p == member.path),
            ) {
                (Class::Exempt, Some((_, needle))) if !text.contains(needle) => {
                    errs.push(format!("the list lacks `{needle}` for `{}`", member.path));
                }
                (Class::Exempt, None) => errs.push(format!(
                    "`{}` is exempt and has no wording in R-19's list",
                    member.path
                )),
                // The bare path covers `puck <path>` too.
                (Class::RefusedCommand | Class::RefusedHook, _) if text.contains(&member.path) => {
                    errs.push(format!("the list names the refused `{}`", member.path));
                }
                _ => {}
            }
        }
        for (_, _, needle) in EXEMPT_PYTHON {
            if !text.contains(needle) {
                errs.push(format!("the list lacks `{needle}`"));
            }
        }
        for needle in EXEMPT_ANYWHERE {
            if !text.contains(needle) {
                errs.push(format!("the list lacks `{needle}`"));
            }
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }

    fn real_hooks() -> serde_json::Value {
        serde_json::from_str(include_str!("../../plugin-public/hooks/hooks.json")).unwrap()
    }

    /// `hooks` with `entry` registered under `event` in its own matcher group.
    fn with_entry(
        hooks: &serde_json::Value,
        event: &str,
        entry: serde_json::Value,
    ) -> serde_json::Value {
        let mut copy = hooks.clone();
        let groups = copy["hooks"]
            .as_object_mut()
            .unwrap()
            .entry(event)
            .or_insert_with(|| serde_json::json!([]));
        groups
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"hooks": [entry]}));
        copy
    }

    fn puck_entry(args: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "type": "command",
            "command": "${CLAUDE_PLUGIN_ROOT}/bin/puck",
            "args": args,
            "timeout": 10
        })
    }

    fn py_entry(name: &str) -> serde_json::Value {
        serde_json::json!({
            "type": "command",
            "command": format!("python3 \"${{CLAUDE_PLUGIN_ROOT}}/hooks/{name}\""),
            "timeout": 10
        })
    }

    #[test]
    fn r19_the_reconciliation_passes_the_real_inputs_and_fails_each_seeded_one() {
        let table = Table::real();
        let tree = tree_paths();
        let hooks = real_hooks();
        assert_eq!(
            reconcile(&table, &tree, &hooks),
            Ok(()),
            "the real inputs must pass"
        );

        let without_floor = Table {
            puck: table
                .puck
                .iter()
                .filter(|m| m.path != "floor check")
                .cloned()
                .collect(),
            python: table.python.clone(),
        };
        let mut with_zzz = table.clone();
        with_zzz.puck.push(Member {
            path: "zzz".into(),
            class: Class::RefusedCommand,
        });

        // Each seeded input, named for what it seeds, must fail.
        let mut close_mark_blocks = hooks.clone();
        close_mark_blocks["hooks"]["PreToolUse"][2]["hooks"][0]["onFailure"] =
            serde_json::json!("block");
        let mut python_zzz = hooks.clone();
        python_zzz["hooks"]["SessionStart"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"hooks": [{
                "type": "command",
                "command": "python3 \"${CLAUDE_PLUGIN_ROOT}/hooks/zzz\"",
                "timeout": 10
            }]}));
        // `resume-guard` is the one entry of its `PreToolUse` group on `SendMessage`.
        let mut without_resume_guard = hooks.clone();
        without_resume_guard["hooks"]["PreToolUse"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        let mut with_python_row = table.clone();
        with_python_row.python.push(PyHook {
            event: "SessionStart",
            name: "zzz",
            class: Class::RefusedHook,
        });
        let mut event_not_array = hooks.clone();
        event_not_array["hooks"]["ZzzEvent"] = serde_json::json!("not-an-array");
        let mut group_without_hooks = hooks.clone();
        group_without_hooks["hooks"]["ZzzEvent"] = serde_json::json!([{"matcher": "x"}]);
        let seeded: Vec<(&str, Table, Vec<String>, serde_json::Value)> = vec![
            (
                "table lacks `floor check`",
                without_floor,
                tree.clone(),
                hooks.clone(),
            ),
            ("table adds `zzz`", with_zzz, tree.clone(), hooks.clone()),
            (
                "`merge land` classed exempt",
                table.with_class("merge land", Class::Exempt),
                tree.clone(),
                hooks.clone(),
            ),
            (
                "`floor check` classed refused",
                table.with_class("floor check", Class::RefusedCommand),
                tree.clone(),
                hooks.clone(),
            ),
            (
                "`hook close-verdict` on PreToolUse",
                table.clone(),
                tree.clone(),
                with_entry(&hooks, "PreToolUse", puck_entry(&["hook", "close-verdict"])),
            ),
            (
                "`hook close-verdict` on a new event",
                table.clone(),
                tree.clone(),
                with_entry(&hooks, "ZzzEvent", puck_entry(&["hook", "close-verdict"])),
            ),
            (
                "`onFailure: block` on close-mark",
                table.clone(),
                tree.clone(),
                close_mark_blocks,
            ),
            (
                "`merge land` registered on SessionStart",
                table.clone(),
                tree.clone(),
                with_entry(&hooks, "SessionStart", puck_entry(&["merge", "land"])),
            ),
            (
                "`hook zzz` registered on SessionStart",
                table.clone(),
                tree.clone(),
                with_entry(&hooks, "SessionStart", puck_entry(&["hook", "zzz"])),
            ),
            (
                "`merge land` classed a hook no entry registers",
                table.with_class("merge land", Class::RefusedHook),
                tree.clone(),
                hooks.clone(),
            ),
            (
                "a python3 entry for hooks/zzz",
                table.clone(),
                tree.clone(),
                python_zzz,
            ),
            (
                "a `puck hook` action no entry registers",
                table.clone(),
                tree.clone(),
                without_resume_guard,
            ),
            (
                "a Python hook row no entry registers",
                with_python_row,
                tree.clone(),
                hooks.clone(),
            ),
            // The (event, name) pair is the key: `stash-trigger` has rows on Stop and
            // SessionEnd, none on SessionStart.
            (
                "`stash-trigger` registered on SessionStart",
                table.clone(),
                tree.clone(),
                with_entry(&hooks, "SessionStart", py_entry("stash-trigger")),
            ),
            // The longest table path wins: `home create`, not its prefix `home`.
            (
                "`home create`, classed refused, registered on SessionStart",
                table.with_class("home create", Class::RefusedCommand),
                tree.clone(),
                with_entry(&hooks, "SessionStart", puck_entry(&["home", "create"])),
            ),
            // A trailing flag does not stop the argv naming its member.
            (
                "`hook close-mark --x` registered on Stop",
                table.clone(),
                tree.clone(),
                with_entry(&hooks, "Stop", puck_entry(&["hook", "close-mark", "--x"])),
            ),
            (
                "an event whose value is not an array",
                table.clone(),
                tree.clone(),
                event_not_array,
            ),
            (
                "a matcher group with no `hooks` array",
                table.clone(),
                tree.clone(),
                group_without_hooks,
            ),
        ];
        // Each must fail for the reason it seeds, not for another.
        let reasons = [
            "tree member `floor check` is not in the table",
            "table member `zzz` is not in the tree",
            "`merge land` is exempt in the table, not in R-19's list",
            "`floor check` is in R-19's exempt list, not exempt in the table",
            "PreToolUse: `hook close-verdict` refuses on an event that can deny",
            "ZzzEvent: `hook close-verdict` refuses on an event that can deny",
            "PreToolUse: `hook close-mark` refuses and carries onFailure: block",
            "SessionStart: `merge land` is a refused command, not a hook, and is registered",
            "puck argv [\"hook\", \"zzz\"] names no table member",
            "hook `merge land` is registered by no entry",
            "Python hook `zzz` has no table row",
            "hook `hook resume-guard` is registered by no entry",
            "Python hook `zzz` on SessionStart is registered by no entry",
            "SessionStart: Python hook `stash-trigger` has no table row",
            "SessionStart: `home create` is a refused command, not a hook, and is registered",
            "Stop: `hook close-mark` refuses on an event that can deny and is not on the refusing list",
            "ZzzEvent: the value is not an array",
            "ZzzEvent: a matcher group has no `hooks` array",
        ];
        assert_eq!(seeded.len(), reasons.len());
        for ((what, table, tree, hooks), reason) in seeded.into_iter().zip(reasons) {
            let Err(errs) = reconcile(&table, &tree, &hooks) else {
                panic!("seeded input must fail: {what}");
            };
            assert!(
                errs.iter().any(|e| e.contains(reason)),
                "seeded input `{what}` failed, but not for `{reason}`: {errs:?}"
            );
        }
    }

    /// The person-facing exempt list holds every exempt member and no refused one; seeded
    /// texts that lack `puck floor check`, or add `puck merge land`, fail.
    #[test]
    fn r19_the_person_facing_exempt_list_agrees_with_the_exempt_set() {
        let table = Table::real();
        let text = crate::hook_retired::EXEMPT;
        assert_eq!(exempt_text_agrees(&table, text), Ok(()));
        // Each seeded text fails for the reason it seeds.
        let seeded: [(&str, String, String); 5] = [
            (
                "lacks floor check",
                text.replace("puck floor check", ""),
                "the list lacks `puck floor check` for `floor check`".to_owned(),
            ),
            (
                "adds `puck merge land`",
                format!("{text}, puck merge land"),
                "the list names the refused `merge land`".to_owned(),
            ),
            (
                "adds a bare `merge land`",
                format!("{text}, merge land"),
                "the list names the refused `merge land`".to_owned(),
            ),
            (
                "lacks the exempt Python entry",
                text.replace("stash-trigger's SessionEnd", ""),
                "the list lacks `stash-trigger's SessionEnd`".to_owned(),
            ),
            (
                "lacks `--help`",
                text.replace("--help", ""),
                "the list lacks `--help`".to_owned(),
            ),
        ];
        for (what, seeded_text, reason) in seeded {
            let Err(errs) = exempt_text_agrees(&table, &seeded_text) else {
                panic!("seeded text must fail: {what}");
            };
            assert!(
                errs.iter().any(|e| e.contains(&reason)),
                "seeded text `{what}` failed, but not for `{reason}`: {errs:?}"
            );
        }
    }

    /// A panic inside R-9's read (the TOML parser on DS-2 bytes) must not become a Rust panic
    /// exit: R-19's refusal is one line, and a hook never exits non-zero. The injected reader
    /// panics; the gate refuses with the existing `brain-config-unparseable` id, as a command
    /// and as a hook.
    #[test]
    fn r19_a_panicking_reader_refuses_with_brain_config_unparseable() {
        for (path, argv, class) in TABLE.iter().filter(|(_, _, c)| *c != Class::Exempt) {
            let full: Vec<&str> = std::iter::once("puck")
                .chain(argv.iter().copied())
                .collect();
            let cli = Cli::try_parse_from(&full).unwrap();
            let decision = gate(&cli.command, || -> Verdict {
                panic!("injected reader panic")
            });
            assert_eq!(
                decision,
                Decision::Refuse {
                    hook: *class == Class::RefusedHook,
                    reason: Reason::BrainConfigUnparseable,
                },
                "{path}"
            );
        }
    }

    /// The string literals of each `&[..]` entry of the array `marker` opens in `src`, in order.
    /// The spawn lists hold plain literals (no escapes), one entry per spawn.
    fn spawn_entries(src: &str, marker: &str) -> Vec<Vec<String>> {
        let (_, after_marker) = src.split_once(marker).expect("the marker is in the source");
        let (body, _) = after_marker.split_once("\n];").expect("the array ends");
        let mut entries = Vec::new();
        let (mut depth, mut current, mut in_str) = (0_u32, Vec::<String>::new(), None::<String>);
        for line in body.lines().filter(|l| !l.trim_start().starts_with("//")) {
            for ch in line.chars() {
                match (&mut in_str, ch) {
                    (Some(text), '"') => {
                        current.push(std::mem::take(text));
                        in_str = None;
                    }
                    (Some(text), c) => text.push(c),
                    (None, '"') if depth == 1 => in_str = Some(String::new()),
                    (None, '[') => depth += 1,
                    (None, ']') => {
                        depth -= 1;
                        if depth == 0 {
                            entries.push(std::mem::take(&mut current));
                        }
                    }
                    (None, _) => {}
                }
            }
        }
        entries
    }

    /// The convergence test crate's spawn lists agree with the table: each refused command of
    /// the table has a spawn entry, each entry names one, and the same for the refused hooks
    /// against the `hooks()` list's names.
    fn spawn_lists_agree(
        table: &Table,
        commands_src: &str,
        hooks_src: &str,
    ) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();

        let want: BTreeSet<&str> = table
            .puck
            .iter()
            .filter(|m| m.class == Class::RefusedCommand)
            .map(|m| m.path.as_str())
            .collect();
        let mut have: BTreeSet<&str> = BTreeSet::new();
        for words in spawn_entries(commands_src, "REFUSED_COMMANDS: &[&[&str]] = &[") {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let found = table
                .puck
                .iter()
                .filter(|m| {
                    let path: Vec<&str> = m.path.split(' ').collect();
                    words.starts_with(&path)
                })
                .max_by_key(|m| m.path.len());
            match found {
                Some(m) if m.class == Class::RefusedCommand => {
                    have.insert(m.path.as_str());
                }
                Some(m) => errs.push(format!(
                    "spawn entry {words:?} names `{}`, which is not a refused command",
                    m.path
                )),
                None => errs.push(format!("spawn entry {words:?} names no table member")),
            }
        }
        for path in want.difference(&have) {
            errs.push(format!("refused command `{path}` is in no spawn list"));
        }

        let refused_hooks: BTreeSet<&str> = table
            .puck
            .iter()
            .filter(|m| m.class == Class::RefusedHook)
            .map(|m| m.path.as_str())
            .chain(
                table
                    .python
                    .iter()
                    .filter(|h| h.class == Class::RefusedHook)
                    .map(|h| h.name),
            )
            .collect();
        let (_, from_hooks) = hooks_src
            .split_once("fn hooks()")
            .expect("hooks() is in the source");
        let mut named: BTreeSet<&str> = BTreeSet::new();
        for line in from_hooks.lines() {
            let Some(rest) = line.trim().strip_prefix("name: \"") else {
                continue;
            };
            let name = rest.split('"').next().unwrap_or("");
            let key = name.split(" on ").next().unwrap_or("");
            let hook_path = format!("hook {key}");
            match refused_hooks
                .iter()
                .find(|k| **k == key || **k == hook_path)
            {
                Some(k) => {
                    named.insert(k);
                }
                None => errs.push(format!("hooks() entry `{name}` names no refused hook")),
            }
        }
        for key in refused_hooks.difference(&named) {
            errs.push(format!("refused hook `{key}` is in no hooks() entry"));
        }

        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }

    /// The spawn lists of `tests/convergence/` hold every refused member of the table and
    /// nothing else; a member dropped from a list, or added to one, fails here.
    #[test]
    fn r19_the_convergence_spawn_lists_agree_with_the_table() {
        let table = Table::real();
        let commands = include_str!("tests/convergence/commands.rs");
        let hooks = include_str!("tests/convergence/hooks.rs");
        assert_eq!(spawn_lists_agree(&table, commands, hooks), Ok(()));

        // Each seeded list fails for the reason it seeds.
        let seeded: [(&str, String, String, &str); 4] = [
            (
                "`retro next` dropped from the command list",
                commands.replace("&[\"retro\", \"next\"],", ""),
                hooks.to_owned(),
                "refused command `retro next` is in no spawn list",
            ),
            (
                "an unknown command added",
                commands.replace(
                    "&[\"retro\", \"next\"],",
                    "&[\"retro\", \"next\"],\n    &[\"zzz\"],",
                ),
                hooks.to_owned(),
                "spawn entry [\"zzz\"] names no table member",
            ),
            (
                "`close-verdict` dropped from hooks()",
                commands.to_owned(),
                hooks.replace("name: \"close-verdict\"", "name: \"close-verdictx\""),
                "refused hook `hook close-verdict` is in no hooks() entry",
            ),
            (
                "an unknown hook added",
                commands.to_owned(),
                hooks.replace("name: \"close-verdict\"", "name: \"zzz\""),
                "hooks() entry `zzz` names no refused hook",
            ),
        ];
        for (what, commands, hooks, reason) in seeded {
            let Err(errs) = spawn_lists_agree(&table, &commands, &hooks) else {
                panic!("seeded lists must fail: {what}");
            };
            assert!(
                errs.iter().any(|e| e.contains(reason)),
                "seeded `{what}` failed, but not for `{reason}`: {errs:?}"
            );
        }
    }

    fn not_set_up() -> Verdict {
        Verdict::NotSetUp {
            reason: Reason::BrainConfigAbsent,
            detail: String::new(),
        }
    }

    /// Every runnable node of the clap tree below the root, as its space-joined path:
    /// a leaf, or a node a person can run without naming a subcommand. `help` is clap's own.
    fn tree_paths() -> Vec<String> {
        fn walk(cmd: &clap::Command, prefix: &str, out: &mut Vec<String>) {
            for sub in cmd.get_subcommands() {
                if sub.get_name() == "help" {
                    continue;
                }
                let path = if prefix.is_empty() {
                    sub.get_name().to_owned()
                } else {
                    format!("{prefix} {}", sub.get_name())
                };
                if !sub.is_subcommand_required_set() {
                    out.push(path.clone());
                }
                walk(sub, &path, out);
            }
        }
        let mut root = Cli::command();
        root.build();
        let mut out = Vec::new();
        walk(&root, "", &mut out);
        out
    }

    #[test]
    fn r19_the_table_names_exactly_the_clap_trees_runnable_members() {
        let mut tree = tree_paths();
        let mut table: Vec<String> = TABLE.iter().map(|(p, _, _)| (*p).to_owned()).collect();
        tree.sort();
        table.sort();
        assert_eq!(tree, table);
    }

    /// The table's argv are arguments each command accepts: every one parses.
    #[test]
    fn r19_every_table_argv_parses() {
        let mut bad = Vec::new();
        for (path, argv, _) in TABLE {
            let full: Vec<&str> = std::iter::once("puck")
                .chain(argv.iter().copied())
                .collect();
            if let Err(err) = Cli::try_parse_from(&full) {
                bad.push(format!(
                    "{path}: {}",
                    err.to_string().lines().next().unwrap_or("")
                ));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// R-19: each `puck` member of the table, parsed from the argv a spawn uses and run
    /// through the gate, gets the table's class; the injected reader is called 0 times for an
    /// exempt member and once for a refused one.
    #[test]
    fn r19_the_gate_classes_every_member_as_the_table_does_and_reads_only_to_refuse() {
        for (path, argv, class) in TABLE {
            let full: Vec<&str> = std::iter::once("puck")
                .chain(argv.iter().copied())
                .collect();
            let cli = Cli::try_parse_from(&full)
                .unwrap_or_else(|err| panic!("{path}: {full:?} does not parse: {err}"));
            let calls = std::cell::Cell::new(0_u32);
            let decision = gate(&cli.command, || {
                calls.set(calls.get() + 1);
                not_set_up()
            });
            let (want, want_calls) = match class {
                Class::Exempt => (Decision::Proceed, 0),
                Class::RefusedCommand => (
                    Decision::Refuse {
                        hook: false,
                        reason: Reason::BrainConfigAbsent,
                    },
                    1,
                ),
                Class::RefusedHook => (
                    Decision::Refuse {
                        hook: true,
                        reason: Reason::BrainConfigAbsent,
                    },
                    1,
                ),
            };
            assert_eq!(decision, want, "{path}: {class:?}");
            assert_eq!(calls.get(), want_calls, "{path}: reader calls");
        }
    }

    /// A refused member proceeds when the reader says set up (the control).
    #[test]
    fn r19_a_refused_member_proceeds_when_brain_is_set_up() {
        for (path, argv, class) in TABLE.iter().filter(|(_, _, c)| *c != Class::Exempt) {
            let full: Vec<&str> = std::iter::once("puck")
                .chain(argv.iter().copied())
                .collect();
            let cli = Cli::try_parse_from(&full).unwrap();
            let decision = gate(&cli.command, || Verdict::SetUp {
                database: "/d".into(),
            });
            assert_eq!(decision, Decision::Proceed, "{path}: {class:?}");
        }
    }
}
