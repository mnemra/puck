//! `puck hook retired-variable-notice` (R-8 and R-10, `docs/specs/2026-11-19-puck-config.md`):
//! `SessionStart` prints, with brain set up, one `systemMessage` naming each retired
//! environment variable that is present, the setting that replaced it and that setting's
//! effective value and source (R-8); with brain not set up, R-10's notice instead: a
//! `systemMessage` for the person (reason id and detail, the refusal, R-19's exempt list, the
//! setup command by this binary's canonical path) on every source but `compact`, and one
//! `additionalContext` line for the model on every source. The model's line is built from
//! the closed reason id alone ([`model_line`]), so no detail, path or variable can reach it.
//!
//! The one place that names the retired variables is [`RETIRED`]: R-8's grep holds the
//! definition to that file, so nothing else in `cmd` or `plugin-public` spells them. Only
//! presence is checked (`var_os(..).is_some()`); a value is never read into the message, a
//! log or an error (R-8: no puck surface reads one). Never blocks: it exits 0 on every
//! input and carries no `onFailure` in `hooks.json`.
//!
//! Level-5 choice (spec Decision levels, R-8's and R-10's notices): a verb of its own, not
//! `guard-off-notice` extended. `guard-off-notice` is R-7's security tripwire and prints on
//! any payload, while this one prints only for a payload R-10's rule accepts; sharing a verb
//! would tie a control's silence to a notice's payload and brain rules. Decided (level 5,
//! lead): T22 puts R-10's brain-not-set-up notice into THIS verb, so it becomes "R-10's notice
//! verb" and R-19's exempt list holds unamended; `hooks.json` keeps one entry for both.

use std::io::{Read as _, Write as _};
use std::panic::catch_unwind;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::brain_verdict::{Reason, Verdict, verdict};
use crate::config_resolver::{ResolveError, Resolved, Source, resolve_default};
use crate::escape::escaped;

/// R-8's closed list: each retired variable and the setting that replaced it.
const RETIRED: [(&str, &str); 3] = [
    ("PUCK_STASH_STOPS", "stash_stops"),
    ("PUCK_STASH_DISABLE", "stash_disable"),
    ("PUCK_RESUME_GUARD_DISABLE", "resume_guard_disable"),
];

/// R-10's payload rule, shared with R-8. A payload is usable only as a JSON object holding a
/// non-empty string `session_id`; anything else prints no R-8 or R-10 text. Of a usable one,
/// only `source` exactly the string `compact` is told apart (an unrecognised string, a
/// non-string value, `null` and an absent key are all `Other`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Payload {
    Unusable,
    Compact,
    Other,
}

fn classify_payload(stdin: &[u8]) -> Payload {
    let Ok(Value::Object(payload)) = serde_json::from_slice::<Value>(stdin) else {
        return Payload::Unusable;
    };
    let has_session = payload
        .get("session_id")
        .and_then(Value::as_str)
        .is_some_and(|id| !id.is_empty());
    if !has_session {
        Payload::Unusable
    } else if payload.get("source").and_then(Value::as_str) == Some("compact") {
        Payload::Compact
    } else {
        Payload::Other
    }
}

/// What the verb prints: R-8's and R-10's `systemMessage` (the person's), and R-10's
/// `additionalContext` line (the model's). Either may be absent.
#[derive(Debug, Default, PartialEq, Eq)]
struct Output {
    system_message: Option<String>,
    additional_context: Option<String>,
}

/// R-10's sentence to the model, fixed by the spec (Decision levels), word for word.
const MODEL_SENTENCE: &str =
    "Run no brain command until then, and do not try to set brain up yourself: tell the person.";

/// R-10's `additionalContext` line. Model text (R-11): the closed reason id only. It takes no
/// detail, no path, no setup command and no variable, so there is nothing of the fixture's
/// for it to carry; the type of `reason` is the closed list.
fn model_line(reason: Reason) -> String {
    format!(
        "brain-not-set-up: {}. puck's commands and hooks refuse until a person sets brain up. \
         {MODEL_SENTENCE}",
        reason.id()
    )
}

/// R-19's exempt list as the person is told it. The one place this verb spells it.
pub(crate) const EXEMPT: &str = "puck config show, hook-state and setup; resume-guard, guard-off-notice \
     and review-model-guard; puck status; puck home; puck hook reclaim-agent-target; puck floor \
     check; this notice (puck hook retired-variable-notice); stash-trigger's SessionEnd \
     cleanup; and --help and --version";

/// `text` as one POSIX shell word: single-quoted, each embedded `'` closed, escaped and
/// reopened. The person pastes the setup command into a shell, and a path may hold a space,
/// `;` or `$(..)` that must neither split the word nor run.
fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// R-10's `systemMessage`, for the person: the reason id and detail, the refusal, R-19's
/// exempt list and the setup command as the running `puck`'s canonical path (R-15), which
/// says what to do next but cannot yet set brain up (R-12). Only this
/// channel carries the detail and the path.
fn person_notice(reason: Reason, detail: &str, running_puck: &Result<PathBuf, String>) -> String {
    let setup = match running_puck {
        Ok(path) => format!(
            "{} config setup",
            shell_quoted(&escaped(&path.display().to_string()))
        ),
        Err(cause) => format!("(this puck's own path could not be read: {cause}) config setup"),
    };
    format!(
        "puck: brain is not set up ({}: {detail}). Every puck command and hook refuses until \
         brain is set up, except {EXEMPT}. To see what to do next, run in a terminal: {setup}",
        reason.id()
    )
}

/// The canonicalised `current_exe`, as the Python hooks resolve theirs (R-15).
fn running_puck() -> Result<PathBuf, String> {
    std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|err| escaped(&err.to_string()))
}

/// The effective value and source of `setting`, or why it could not be read.
fn describe(setting: &str, resolved: &Result<Resolved, ResolveError>) -> String {
    let resolved = match resolved {
        Ok(resolved) => resolved,
        Err(err) => return format!("could not be read ({err})"),
    };
    let Some(found) = resolved.settings.iter().find(|s| s.key == setting) else {
        return "could not be read (the registry holds no such row)".to_owned();
    };
    let value = found
        .value
        .map_or_else(|| "not set".to_owned(), |v| v.to_string());
    let source = match &found.source {
        Source::File(path) => escaped(&path.display().to_string()),
        Source::BuiltInDefault => "built-in default".to_owned(),
        Source::NotSet => "not set".to_owned(),
    };
    format!("is {value} ({source})")
}

/// The message for the variables `present` says are set, or `None` when none is.
fn notice_text(
    present: impl Fn(&str) -> bool,
    resolved: &Result<Resolved, ResolveError>,
) -> Option<String> {
    let lines: Vec<String> = RETIRED
        .iter()
        .filter(|(variable, _)| present(variable))
        .map(|(variable, setting)| {
            format!(
                "{variable} is set in the environment and has no effect; its replacement, the \
                 setting {setting}, {}.",
                describe(setting, resolved)
            )
        })
        .collect();
    (!lines.is_empty()).then(|| format!("puck retired variables: {}", lines.join(" ")))
}

fn evaluate(stdin: &[u8]) -> Output {
    let payload = classify_payload(stdin);
    if payload == Payload::Unusable {
        return Output::default();
    }
    // The person's `systemMessage` shows on every source but `compact`; the model's line
    // repeats on `compact` too, because compaction can drop it (R-10).
    let shows_message = payload == Payload::Other;
    match verdict() {
        Verdict::NotSetUp { reason, detail } => Output {
            system_message: shows_message.then(|| person_notice(reason, &detail, &running_puck())),
            additional_context: Some(model_line(reason)),
        },
        // R-19: R-8's text is not printed while brain is not set up; set up, R-10 prints nothing.
        Verdict::SetUp { .. } => Output {
            system_message: shows_message
                .then(|| {
                    notice_text(
                        |variable| std::env::var_os(variable).is_some(),
                        &resolve_default(),
                    )
                })
                .flatten(),
            additional_context: None,
        },
    }
}

/// The one stdout object, or `None` when there is nothing to print.
fn render(output: &Output) -> Option<Value> {
    let mut object = serde_json::Map::new();
    if let Some(text) = &output.system_message {
        object.insert("systemMessage".to_owned(), json!(text));
    }
    if let Some(line) = &output.additional_context {
        object.insert(
            "hookSpecificOutput".to_owned(),
            json!({ "hookEventName": "SessionStart", "additionalContext": line }),
        );
    }
    (!object.is_empty()).then_some(Value::Object(object))
}

/// `puck hook retired-variable-notice`, `SessionStart`: always exits 0. It asks nothing and
/// writes nothing but its stdout (R-10).
pub fn retired_variable_notice() -> i32 {
    let mut stdin = Vec::new();
    // An unreadable stdin is an unusable payload: the notice does not print (R-10's rule).
    let readable = std::io::stdin()
        .lock()
        .take(1 << 20)
        .read_to_end(&mut stdin)
        .is_ok();
    let output = if readable {
        catch_unwind(|| evaluate(&stdin)).unwrap_or_else(|_| Output {
            system_message: Some(
                "puck retired-variable-notice could not evaluate (internal panic)".to_owned(),
            ),
            additional_context: None,
        })
    } else {
        Output::default()
    };
    if let Some(object) = render(&output) {
        // A closed stdout cannot be reported anywhere; the exit code stays 0.
        drop(writeln!(std::io::stdout(), "{object}"));
    }
    0
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::config_registry::Value as Setting;
    use crate::config_resolver::Setting as Row;

    fn resolved_with(stash_disable: bool) -> Result<Resolved, ResolveError> {
        Ok(Resolved {
            settings: vec![Row {
                key: "stash_disable",
                value: Some(Setting::Boolean(stash_disable)),
                source: Source::File(PathBuf::from("/h/home.toml")),
            }],
        })
    }

    /// R-10: the model line is the fixed sentence plus the id, for every closed reason, and
    /// is one string once the id is removed.
    #[test]
    fn the_model_line_holds_the_fixed_sentence_and_differs_only_by_id() {
        let shape = |reason: Reason| model_line(reason).replace(reason.id(), "");
        for reason in Reason::ALL {
            let line = model_line(reason);
            assert!(
                line.contains(MODEL_SENTENCE) && line.contains(reason.id()),
                "{line}"
            );
            assert!(!line.contains('\n'), "{line}");
            assert_eq!(shape(reason), shape(Reason::ALL[0]));
        }
    }

    /// R-10's payload rule: only an object with a non-empty string `session_id` is usable,
    /// and only `source` exactly `compact` is told apart.
    #[test]
    fn the_payload_rule_tells_compact_apart_only_on_a_usable_payload() {
        let usable = |source: &str| format!(r#"{{"session_id":"s"{source}}}"#);
        assert_eq!(
            classify_payload(usable(r#","source":"compact""#).as_bytes()),
            Payload::Compact
        );
        for other in [
            r#","source":"Compact""#,
            r#","source":5"#,
            r#","source":null"#,
            "",
        ] {
            assert_eq!(
                classify_payload(usable(other).as_bytes()),
                Payload::Other,
                "{other}"
            );
        }
        for bad in [
            "",
            "[]",
            "null",
            "{}",
            r#"{"session_id":""}"#,
            r#"{"session_id":5}"#,
            "x",
        ] {
            assert_eq!(classify_payload(bad.as_bytes()), Payload::Unusable, "{bad}");
        }
    }

    /// R-8's closed list is three rows, each variable paired with a distinct setting.
    #[test]
    fn the_closed_list_pairs_three_variables_with_three_distinct_settings() {
        assert_eq!(RETIRED.len(), 3);
        let mut settings: Vec<&str> = RETIRED.iter().map(|(_, s)| *s).collect();
        settings.sort_unstable();
        settings.dedup();
        assert_eq!(
            settings,
            ["resume_guard_disable", "stash_disable", "stash_stops"]
        );
    }

    /// With none present the message is `None`; each present variable is named with its
    /// setting and no other is. The presence predicate is the only input about a variable,
    /// so no value can reach the text.
    #[test]
    fn nothing_present_prints_nothing_and_each_present_is_named() {
        let resolved = resolved_with(true);
        assert_eq!(notice_text(|_| false, &resolved), None);
        for (variable, setting) in RETIRED {
            let text = notice_text(|v| v == variable, &resolved).unwrap();
            assert!(text.contains(variable) && text.contains(setting), "{text}");
            for (other, _) in RETIRED.iter().filter(|(v, _)| *v != variable) {
                assert!(
                    !text.contains(other),
                    "{other} named for {variable}: {text}"
                );
            }
        }
    }
}
