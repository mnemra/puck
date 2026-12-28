//! `puck hook` — verbs that exist only to be fired by the harness as hooks
//! (CLAUDE.md: imported hook pieces fold in here). A verb a human also runs by
//! hand does not belong here (`puck upstream drift` stays under `upstream`).
//!
//! Every verb in this group MUST exit 0 on every input, including a panic: a
//! lifecycle hook that exits non-zero degrades the session it ran in, and exit
//! 2 on `SubagentStop` blocks the agent's stop. So `run` returns a bare `i32`
//! with no `Err` path (`main` would map one to a non-zero code), and the verb
//! body runs under `catch_unwind` with the failure turned into a notice.
//! TWO EXCEPTIONS (#4142 `resume-guard`, #4589 `review-model-guard`): each is a `PreToolUse`
//! control, and a deny whose stdout write fails exits 2 with the reason on stderr (a block
//! per `hooks.md`) rather than 0 — see `hook_resume.rs`. Every other path of those verbs,
//! and every other verb, still exits 0.
//! One failure precedes this group and is outside all of the above: `main` restricts libgit2's
//! repository formats before any command runs, and exits 3 if that call errors.
//! ⚠ clap itself exits 2 on a usage error, before this code runs; the only
//! cover for a misspelt verb in a registration is `scripts/check-hooks.py`
//! running the exact registered argv.

use std::io::{Read as _, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use clap::Subcommand;
use serde_json::Value;

use crate::hook_reclaim::{self, Budget, Outcome, Seams, Tools};

#[derive(Subcommand, Debug)]
pub enum HookAction {
    // #3976, #3992
    /// reclaim-agent-target — SubagentStop: delete a finished agent
    /// worktree's git-ignored cargo `target/`. Reads one hook
    /// payload on stdin; prints at most one `systemMessage` JSON line; always
    /// exits 0. Known cost: a resumed agent rebuilds cold (SubagentStop also
    /// fires on resume).
    ReclaimAgentTarget {
        /// Seconds every liveness probe (lsof, ps, df) shares before the stop
        /// is refused with a notice. The registered hook timeout is 120 s;
        /// keep this well under it so the delete has time to finish.
        #[arg(
            long,
            default_value_t = hook_reclaim::DEFAULT_PROBE_BUDGET_SECS,
            value_parser = clap::value_parser!(u64).range(0..=100)
        )]
        probe_budget: u64,
    },
    // #4545
    /// retro-opening — SessionStart: print the unread-retro line when this repo's
    /// latest `puck retro` run has no verdict recorded. Reads one hook payload
    /// on stdin; silent for an unreadable payload, a non-repository directory and an
    /// unregistered repo; always exits 0.
    RetroOpening,
    // #4142
    /// resume-guard — PreToolUse on SendMessage: deny a resume of a subagent whose
    /// worktree the harness removed. Reads one hook payload on stdin; prints at
    /// most one JSON object; exits 0 except a deny whose stdout write fails (exit 2).
    ResumeGuard,
    // #4142, #4814
    /// guard-off-notice — SessionStart: print one `systemMessage` while `resume_guard_disable`,
    /// the setting that turns `resume-guard` off, is true, or while it cannot be read.
    /// Always exits 0.
    GuardOffNotice,
    // R-8, #4814; the not-set-up notice is R-10's.
    /// retired-variable-notice — SessionStart: print one `systemMessage` naming each
    /// retired environment variable present, the setting that replaced it and that
    /// setting's effective value and source, never a variable's value. With
    /// brain not set up it prints a set-up notice instead: the person's `systemMessage` (every
    /// source but `compact`) and the model's one `additionalContext` line (every source; on
    /// `compact` it is all that prints). Always exits 0.
    RetiredVariableNotice,
    // #4589
    /// review-model-guard — PreToolUse on Agent: deny a reviewer dispatch with no `model`,
    /// and a Fable model not acknowledged by a FABLE-FINAL-ROUND prompt line.
    /// Reads one hook payload on stdin; prints at most one JSON object; exits 0 except a
    /// deny whose stdout write fails (exit 2).
    ReviewModelGuard,
    // #5094
    /// history-guard — PreToolUse on Edit and Write: deny an edit that adds history to a
    /// file Claude loads at runtime. Reads one hook payload on stdin; prints at most
    /// one JSON object; always exits 0, and an edit it cannot check goes through with a
    /// `systemMessage`.
    HistoryGuard,
    // #4129
    /// close-mark — UserPromptExpansion and PreToolUse on Skill: mark `/end-session`
    /// as invoked, by an exclusive-create marker in the temp directory. Reads one
    /// hook payload on stdin; prints at most one `systemMessage`; always exits 0, never 2,
    /// since exit 2 would block every slash command or `Skill` call.
    CloseMark,
    // #4129
    /// close-verdict — Stop: while a close is marked, print what the harness lists as
    /// running under the lead's message, and end the close when the message ends with the
    /// closing sentence. Prints at most one `systemMessage`; always exits 0.
    CloseVerdict,
}

/// Runs the verb; the return value is the process exit code: 0, except `resume-guard`'s
/// failed-deny-write 2.
pub fn run(action: HookAction) -> i32 {
    match action {
        HookAction::ReclaimAgentTarget { probe_budget } => reclaim_agent_target(probe_budget),
        HookAction::RetroOpening => crate::retro::hook_retro_opening(),
        HookAction::ResumeGuard => crate::hook_resume::resume_guard(),
        HookAction::GuardOffNotice => crate::hook_resume::guard_off_notice(),
        HookAction::RetiredVariableNotice => crate::hook_retired::retired_variable_notice(),
        HookAction::ReviewModelGuard => crate::hook_review::review_model_guard(),
        HookAction::HistoryGuard => crate::hook_history::history_guard(),
        HookAction::CloseMark => crate::hook_close::close_mark(),
        HookAction::CloseVerdict => crate::hook_close::close_verdict(),
    }
}

fn reclaim_agent_target(probe_budget: u64) -> i32 {
    let mut stdin_text = String::new();
    let outcome = match std::io::stdin().read_to_string(&mut stdin_text) {
        Err(e) => Outcome::Refuse(format!(
            "could not read the hook payload: {e}; nothing deleted"
        )),
        Ok(_) => guarded(|| evaluate(&stdin_text, probe_budget)),
    };
    emit(&outcome);
    0
}

/// Runs `body`, turning a panic into a refusal notice (never a silent exit).
fn guarded(body: impl FnOnce() -> Outcome) -> Outcome {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|_| {
        Outcome::Refuse("could not evaluate (internal panic); a target already deleted before the panic stays deleted".to_owned())
    })
}

fn evaluate(stdin_text: &str, probe_budget: u64) -> Outcome {
    let Ok(payload) = serde_json::from_str::<Value>(stdin_text) else {
        return Outcome::Skip;
    };
    let tools = Tools::default();
    let budget = Budget::new(Duration::from_secs(probe_budget));
    hook_reclaim::reclaim(&payload, &Seams::real(&tools, &budget))
}

fn emit(outcome: &Outcome) {
    let Some((message, loud)) = outcome.report() else {
        return;
    };
    let notice = serde_json::json!({
        "systemMessage": format!("agent-worktree target/ reclaim: {message}"),
    });
    // A closed stdout/stderr cannot be reported anywhere; the exit code stays 0.
    drop(writeln!(std::io::stdout(), "{notice}"));
    if loud {
        drop(writeln!(
            std::io::stderr(),
            "reclaim-agent-target: {message}"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, guarded};

    #[test]
    fn a_panic_in_the_verb_body_becomes_a_refusal_notice() {
        let out = guarded(|| panic!("seeded"));
        assert!(
            matches!(&out, Outcome::Refuse(m) if m.contains("internal panic")),
            "{out:?}"
        );
    }

    #[test]
    fn a_normal_outcome_passes_through_unchanged() {
        assert_eq!(guarded(|| Outcome::Skip), Outcome::Skip);
    }
}
