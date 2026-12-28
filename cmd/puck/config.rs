//! `puck config` (`docs/specs/2026-11-19-puck-config.md`): the person's verbs
//! over puck's settings. `show` is R-4, `hook-state` is R-5 and `setup` is
//! R-12 (its branches that land before `#4811`, in `config_setup.rs`).

use clap::Subcommand;
use serde_json::{Value as Json, json};

use crate::brain_verdict::{Verdict, verdict};
use crate::config_resolver::{ErrorKind, Resolved, Source, resolve_default};
use crate::config_stash::{StashState, stash_state};
use crate::escape::escaped;

#[derive(Subcommand, Debug)]
pub(crate) enum ConfigAction {
    // R-4
    /// show — every setting's effective value and where it came from.
    Show,
    // R-5
    /// hook-state — the stash state and brain's set-up verdict, as one JSON
    /// object on stdout for the hooks.
    HookState,
    // R-12; it asks nothing until R-14 is unheld.
    /// setup — not finished: prints brain's database path when brain is set up, otherwise says why not. Changes nothing.
    Setup,
}

pub(crate) fn run(action: ConfigAction) -> i32 {
    match action {
        ConfigAction::Show => show(),
        ConfigAction::HookState => hook_state(),
        ConfigAction::Setup => crate::config_setup::run(),
    }
}

/// R-4's lines: key, effective value, source, one tab between each. A row with
/// neither a value nor a default prints `not set` in both of the last two.
fn lines(resolved: &Resolved) -> Vec<String> {
    resolved
        .settings
        .iter()
        .map(|setting| {
            let value = setting
                .value
                .map_or_else(|| "not set".to_string(), |v| v.to_string());
            let source = match &setting.source {
                Source::File(path) => escaped(&path.display().to_string()),
                Source::BuiltInDefault => "built-in default".to_string(),
                Source::NotSet => "not set".to_string(),
            };
            format!("{}\t{value}\t{source}", setting.key)
        })
        .collect()
}

/// R-4: every row from one resolver call. On a resolver error nothing goes to
/// stdout: exit 2 `puck-config-invalid` for a content error, 3
/// `operational-failure` for a read error, as R-2 gives them.
fn show() -> i32 {
    match resolve_default() {
        Ok(resolved) => {
            for line in lines(&resolved) {
                println!("{line}");
            }
            0
        }
        Err(err) => {
            let (id, exit) = match err.kind() {
                ErrorKind::Content => ("puck-config-invalid", 2),
                ErrorKind::Read => ("operational-failure", 3),
            };
            eprintln!("{id}: {err}");
            exit
        }
    }
}

/// The API Contract's wire object: exactly `stash` and `brain`.
/// Only the closed reason id crosses: the verdict's detail is not model text
/// (R-11) and is never in this object.
fn hook_state_json(stash: &StashState, verdict: &Verdict) -> Json {
    let stash = match stash {
        StashState::Off => json!({"state": "off"}),
        StashState::Threshold(stops) => json!({"state": "threshold", "stops": stops}),
        StashState::Error(message) => json!({"state": "error", "message": message}),
    };
    let brain = match verdict {
        Verdict::SetUp { .. } => json!({"set_up": true}),
        Verdict::NotSetUp { reason, .. } => json!({"set_up": false, "reason": reason.id()}),
    };
    json!({"stash": stash, "brain": brain})
}

/// R-5: always exits 0 once the object is printed. A resolver error is the
/// stash member's error state, not a failure of the verb.
fn hook_state() -> i32 {
    let stash = stash_state(&resolve_default());
    println!("{}", hook_state_json(&stash, &verdict()));
    0
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::brain_verdict::Reason;

    fn members(v: &Json) -> Vec<String> {
        let mut keys: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    }

    /// API Contract: the object has exactly two members, `stash` and `brain`.
    #[test]
    fn hook_state_object_has_exactly_the_members_stash_and_brain() {
        let out = hook_state_json(
            &StashState::Off,
            &Verdict::SetUp {
                database: PathBuf::from("/d"),
            },
        );
        assert_eq!(members(&out), ["brain", "stash"]);
    }

    /// API Contract: `stash` is one of three exact shapes.
    #[test]
    fn hook_state_stash_member_has_the_three_contract_shapes() {
        let set_up = Verdict::SetUp {
            database: PathBuf::from("/d"),
        };
        let get = |s: StashState| hook_state_json(&s, &set_up)["stash"].clone();
        assert_eq!(get(StashState::Off), json!({"state": "off"}));
        assert_eq!(
            get(StashState::Threshold(7)),
            json!({"state": "threshold", "stops": 7})
        );
        assert_eq!(
            get(StashState::Error("stash_stops: boom".into())),
            json!({"state": "error", "message": "stash_stops: boom"})
        );
    }

    /// API Contract: `brain` is `{"set_up": true}` or `{"set_up": false,
    /// "reason": <one of R-9's nine ids>}` and nothing else: the detail never
    /// appears (R-11's model text).
    #[test]
    fn hook_state_brain_member_has_the_two_contract_shapes_for_every_reason() {
        let off = StashState::Off;
        let up = hook_state_json(
            &off,
            &Verdict::SetUp {
                database: PathBuf::from("/secret/db"),
            },
        );
        assert_eq!(up["brain"], json!({"set_up": true}));
        for reason in Reason::ALL {
            let out = hook_state_json(
                &off,
                &Verdict::NotSetUp {
                    reason,
                    detail: "/secret/path 1001".into(),
                },
            );
            assert_eq!(
                out["brain"],
                json!({"set_up": false, "reason": reason.id()}),
                "{reason:?}"
            );
        }
    }
}
