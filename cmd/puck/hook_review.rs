//! `puck hook review-model-guard` (`#4589`): a `PreToolUse` control on `Agent`.
//!
//! Why it exists: Puck dispatched Warden and Charon with no `model`, so both ran on the
//! author's model, against `reviewer-roster.md`. Prose did not hold; this denies the call.
//!
//! Rows (anything not listed emits nothing and never `permissionDecision:"allow"`, which
//! would skip a permission prompt):
//! - R2: `subagent_type` is a reviewer-only agent and `tool_input.model` is absent, null,
//!   empty or blank: deny, pointing at the roster file.
//! - R3: `tool_input.model` contains `fable` (any case), on any `subagent_type`, and the
//!   prompt has no line reading exactly `FABLE-FINAL-ROUND`: deny.
//! - R5: a payload the guard cannot evaluate denies and names the keys seen.
//!
//! Fail closed (control-integrity CI1): a panic denies; a deny whose stdout write fails
//! exits 2 (`hook_resume::emit`, shared with `resume-guard`). `puck` failing to start is the
//! registration's `onFailure:"block"`, not this module.
//!
//! No off switch, unlike `resume-guard`'s `resume_guard_disable`: no failure has been seen
//! that one would answer, and rolling the plugin back is the way out of a bad guard.
//!
//! Residual holes, named: the hook proves a model was passed, never that it is the right
//! one (the author's model is not in the payload); an `Agent` tool renamed by the harness
//! means this hook never fires; a renamed `subagent_type` reads as absent and turns R2 off
//! silently, and a renamed `model` turns R3 off; a model alias spelt so it does not contain `fable` passes R3;
//! `FABLE-FINAL-ROUND` is a line the dispatching model writes itself, so it is an
//! acknowledgement, not an authorisation. Glitch and Bolt also author, so a missing model is
//! legitimate for them and they are not listed; nor is the user-level writer `Ink`.

use std::io::Read as _;
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde_json::{Map, Value};

use crate::hook_resume::{Decision, emit, payload_keys};

/// The roster file a deny points at, named by skill because the repo path exists only in
/// puck-plugin.
const ROSTER: &str = "the `expert-consultation` skill's `references/reviewer-roster.md`";
/// Reviewer-only agents (R2). Each must resolve to a definition under
/// `plugin-public/agents` or `plugin-private/agents`, or be listed in
/// `OUT_OF_TREE_REVIEWERS` (R7; the unit test below).
const REVIEWERS: [&str; 4] = ["Warden", "Cerberus", "Charon", "Margin"];
/// Reviewers whose definition lives outside this plugin, so R7 cannot see it.
/// `Margin` is a user-level agent installed outside the plugin (#4768); the hook
/// still guards its dispatch because the payload names it bare.
#[cfg(test)]
const OUT_OF_TREE_REVIEWERS: [&str; 1] = ["Margin"];
/// The line that acknowledges a Fable round (R3), compared whole-line and case-sensitively.
const FINAL_ROUND_LINE: &str = "FABLE-FINAL-ROUND";
const PLUGIN_PREFIX: &str = "puck:";

fn deny(id: &str, detail: &str) -> Decision {
    Decision::Deny {
        reason: format!("puck review-model-guard {id}: {detail}"),
        notice: None,
        hinted: false,
    }
}

fn cannot_evaluate(what: &str, stdin: &[u8]) -> Decision {
    deny(
        "payload-shape",
        &format!(
            "{what}. {}. This is a problem in the guard, not in your dispatch; re-send once. If it \
             persists, reinstall an earlier version of the puck plugin and restart.",
            payload_keys(stdin)
        ),
    )
}

/// `subagent_type` with an optional `puck:` prefix removed, then matched exactly against
/// `REVIEWERS`: every observed reviewer dispatch is spelt `puck:<Name>`.
fn is_reviewer(subagent_type: &str) -> bool {
    let bare = subagent_type
        .strip_prefix(PLUGIN_PREFIX)
        .unwrap_or(subagent_type);
    REVIEWERS.contains(&bare)
}

/// True when some line of `prompt` is exactly `FABLE-FINAL-ROUND` (`str::lines` already
/// treats `\r\n` as a line ending).
fn has_final_round_line(prompt: &str) -> bool {
    prompt.lines().any(|line| line == FINAL_ROUND_LINE)
}

/// An optional string field: absent and `null` read as `None`, a non-string cannot be
/// evaluated.
fn optional_str<'a>(input: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("tool_input.{key} is not a string")),
    }
}

fn evaluate(stdin: &[u8]) -> Decision {
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(stdin) else {
        return cannot_evaluate("stdin is not a JSON object", stdin);
    };
    let Some(tool) = top.get("tool_name").and_then(Value::as_str) else {
        return cannot_evaluate("the payload has no string tool_name", stdin);
    };
    if tool != "Agent" {
        return Decision::Silent;
    }
    let Some(input) = top.get("tool_input").and_then(Value::as_object) else {
        return cannot_evaluate("an Agent call without a tool_input object", stdin);
    };
    let (subagent_type, model) = match (
        optional_str(input, "subagent_type"),
        optional_str(input, "model"),
    ) {
        (Ok(s), Ok(m)) => (s, m.map(str::trim).filter(|m| !m.is_empty())),
        (Err(what), _) | (_, Err(what)) => return cannot_evaluate(&what, stdin),
    };
    if let (Some(sub), None) = (subagent_type, model)
        && is_reviewer(sub)
    {
        return deny(
            "missing-model",
            &format!(
                "this reviewer dispatch passes no model. Pass `model` on the Agent call (alias \
                 only: opus or sonnet), taken from the Model by lens table in {ROSTER} (the row \
                 whose model is not the author's), then dispatch again."
            ),
        );
    }
    if let Some(m) = model
        && m.to_lowercase().contains("fable")
    {
        let acknowledged =
            matches!(input.get("prompt"), Some(Value::String(p)) if has_final_round_line(p));
        if !acknowledged {
            return deny(
                "fable-model",
                &format!(
                    "this model is Fable, which {ROSTER} reserves for one final confirming \
                     security review. For that round, add a line reading exactly \
                     {FINAL_ROUND_LINE} to the prompt; otherwise pass `model` opus or sonnet \
                     from the roster table."
                ),
            );
        }
    }
    Decision::Silent
}

/// Runs `body`, turning a panic into a deny (never a silent exit, CI1).
fn guarded(body: impl FnOnce() -> Decision, stdin: &[u8]) -> Decision {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|_| {
        deny(
            "internal",
            &format!(
                "the guard panicked. {}. This is a problem in the guard, not in your dispatch; \
                 re-send once. If it persists, reinstall an earlier version of \
                 the puck plugin and restart.",
                payload_keys(stdin)
            ),
        )
    })
}

/// `puck hook review-model-guard`. Returns the process exit code: 0, except 2 for a deny
/// whose stdout write failed.
pub fn review_model_guard() -> i32 {
    let mut stdin = Vec::new();
    // Uncapped like `resume-guard`: a cap would deny a long legitimate prompt, and
    // `timeout:10` with `onFailure:"block"` bounds the pathological case.
    if std::io::stdin().lock().read_to_end(&mut stdin).is_err() {
        stdin.clear();
    }
    emit(&guarded(|| evaluate(&stdin), &stdin))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        Decision, OUT_OF_TREE_REVIEWERS, REVIEWERS, guarded, has_final_round_line, is_reviewer,
    };

    /// R7: names in `names` with no `<Name>.md` under either agents directory.
    fn missing_definitions<'a>(repo: &Path, names: &[&'a str]) -> Vec<&'a str> {
        names
            .iter()
            .copied()
            .filter(|n| {
                !["plugin-public", "plugin-private"].iter().any(|root| {
                    repo.join(root)
                        .join("agents")
                        .join(format!("{n}.md"))
                        .is_file()
                })
            })
            .collect()
    }

    fn repo_root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn reviewers_without_a_plugin_definition_are_exactly_the_out_of_tree_list() {
        assert_eq!(
            missing_definitions(&repo_root(), &REVIEWERS),
            OUT_OF_TREE_REVIEWERS.to_vec()
        );
    }

    #[test]
    fn a_seeded_missing_reviewer_name_is_reported() {
        let seeded = ["Warden", "Nonesuch", "Charon", "Alsomissing"];
        assert_eq!(
            missing_definitions(&repo_root(), &seeded),
            vec!["Nonesuch", "Alsomissing"]
        );
    }

    #[test]
    fn reviewer_matching_strips_the_plugin_prefix_and_is_exact() {
        for yes in ["Warden", "puck:Warden", "puck:Charon", "Cerberus", "Margin"] {
            assert!(is_reviewer(yes), "{yes:?}");
        }
        for no in [
            "Glitch",
            "Bolt",
            "Ink",
            "general-purpose",
            "puck:Forge",
            "",
            "puck:",
            "Wardens",
            "warden",
            " Warden",
        ] {
            assert!(!is_reviewer(no), "{no:?}");
        }
    }

    #[test]
    fn the_final_round_line_must_be_a_whole_line() {
        assert!(has_final_round_line("a\nFABLE-FINAL-ROUND\nb"));
        assert!(has_final_round_line("FABLE-FINAL-ROUND"));
        assert!(has_final_round_line("a\r\nFABLE-FINAL-ROUND\r\n"));
        for no in [
            "",
            "FABLE-FINAL-ROUND ",
            "FABLE-FINAL-ROUND please",
            " FABLE-FINAL-ROUND",
            "fable-final-round",
            "XFABLE-FINAL-ROUND",
        ] {
            assert!(!has_final_round_line(no), "{no:?}");
        }
    }

    #[test]
    fn a_panic_in_the_guard_body_becomes_the_internal_deny() {
        let out = guarded(|| panic!("seeded"), br#"{"tool_name":"Agent"}"#);
        let Decision::Deny { reason, .. } = out else {
            panic!("a panic must deny, got {out:?}");
        };
        assert!(
            reason.starts_with("puck review-model-guard internal:"),
            "{reason}"
        );
        assert!(reason.contains("tool_name"), "{reason}");
    }
}
