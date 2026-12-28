//! `puck hook resume-guard` and `puck hook guard-off-notice` (`#4142`, R1 to R4 of
//! `docs/specs/2026-11-03-subagent-state.md`).
//!
//! The guard is a `PreToolUse` control on `SendMessage`. A send to a subagent whose
//! isolated worktree the harness has removed would resume it in the lead's own checkout
//! with the fence off (FACT-2, FACT-6). The guard reads the agent's meta file and denies
//! that resume.
//!
//! ⛔ EXIT-CODE EXCEPTION. `cmd/puck/hook.rs` says every verb in its group exits 0 on every
//! input, and `guard-off-notice` does. `resume-guard` has exactly one exception: a DENY
//! whose stdout write fails exits 2 with the reason on stderr, which `hooks.md` makes a
//! block. A deny the harness never read would otherwise fail OPEN, which is the failure a
//! control must not have. Every other path, an allow and a notice included, exits 0.
//! `hook.rs`'s `drop(writeln!(..))` form is therefore NOT copied for a deny.
//!
//! Fail closed (control-integrity CI1): a payload, a meta file or a panic the guard cannot
//! evaluate denies. Silent allows are enumerated by row, not defaulted into. The same holds
//! for the off switch (R-7 of `docs/specs/2026-11-19-puck-config.md`): `resume_guard_disable`
//! is read through the resolver, only a resolved boolean `true` turns the guard off, and a
//! resolver error, a panic reading it or a value it cannot read as a boolean leaves it on.
//!
//! Who is told how to turn it off (R-7): the guard constrains the agent whose tools can write
//! DS-1, so text that reaches the model (`permissionDecisionReason`, `additionalContext`) says
//! only that a person can turn the guard off. The setting and DS-1's path appear in
//! `systemMessage` alone, beside the denies that used to name the variable.
//!
//! Residual holes the guard does not close, named so the next reader does not assume them
//! covered (spec H1 to H4, and H2's cases): a name-addressed resume allows; a harness that
//! renames `to` or `recipient_kind` shows up only through S-G1 or S-G3; a renamed
//! `SendMessage` means this hook never fires at all, and nothing in this module can see it;
//! a worktree field dropped with no replacement reads as a never-fenced agent (S-G10) unless
//! another worktree-like key survives (S-G7); the harness ceasing to honour `onFailure`, or
//! changing its key, turns a crash or timeout of `puck` into a silent allow; a meta file in
//! its last second before the directory is removed reads as kept. `puck` failing to start is
//! the registration's `onFailure:"block"`, not this module.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::config_registry::Value as SettingValue;
use crate::config_resolver::{ResolveError, Resolved, home_files, resolve_default};
use crate::escape::escaped;
use crate::hook_reclaim::{is_agent_id, is_session_id};
use crate::retro_types::flatten;

/// The off switch, R-7 of `docs/specs/2026-11-19-puck-config.md`: a registry setting in DS-1,
/// read through the resolver. It replaced a variable the guarded agent could set for itself.
const SETTING: &str = "resume_guard_disable";
/// Meta files are same-uid input: a bounded read, no trust in type.
const META_CAP: u64 = 64 * 1024;
/// Names in one reason or notice, and characters in one name (R1).
const NAME_LIMIT: usize = 20;
const NAME_CHARS: usize = 64;
const EVENT: &str = "PreToolUse";

/// FACT-4's sixteen top-level meta keys, as a closed list (R4). A key off this list is
/// noticed, never denied on its own.
const KNOWN_KEYS: [&str; 16] = [
    "agentType",
    "description",
    "effort",
    "finished",
    "isBuiltIn",
    "launchedWithDefaults",
    "model",
    "pickedEffortModel",
    "requestNonInteractive",
    "requestShape",
    "spawnDepth",
    "spawnedWithWorktree",
    "toolUseId",
    "worktreeBranch",
    "worktreeCleanlyRemoved",
    "worktreePath",
];
/// The fields S-G7 treats as proof a worktree description still exists.
const WORKTREE_FIELDS: [&str; 3] = ["worktreePath", "spawnedWithWorktree", "worktreeBranch"];

/// What the guard concludes about one payload.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Allow, stdout empty.
    Silent,
    /// Allow with a `systemMessage` (R4's unknown-key notice).
    Notice(String),
    /// Allow, with the waiver (S-G0): `system` for the person, naming the setting and DS-1;
    /// `context` for the model, which says only that a person turned the guard off (R-7).
    /// Never `permissionDecision:"allow"`: that would skip a permission prompt.
    Waiver { system: String, context: String },
    /// `permissionDecision:"deny"`; `reason` starts `puck <guard> <id>:` (`resume-guard`, or `review-model-guard`, #4589). `notice` is
    /// R4's unknown-key `systemMessage`, emitted beside `hookSpecificOutput` so a rename is
    /// not lost because the guard also denied.
    Deny {
        reason: String,
        notice: Option<String>,
        /// This deny rides the person-facing hint beside it (R-7): its model text says "a
        /// person can turn the guard off" and the how goes to `systemMessage`. Set from
        /// [`DenyId::hinted`] for `resume-guard` denies, `false` for `review-model-guard`.
        hinted: bool,
    },
}

/// Every deny `resume-guard` can emit (S-G1, S-G3, S-G5 to S-G9). A closed list so a new id
/// forces the hint decision at compile time: [`DenyId::hinted`] matches exhaustively.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DenyId {
    PayloadShape,
    NoMeta,
    MetaUnreadable,
    MetaShape,
    Internal,
    RemovedWorktree,
    WorktreeGone,
}

impl DenyId {
    /// The id as it appears after `puck resume-guard ` in a reason.
    const fn as_str(self) -> &'static str {
        match self {
            Self::PayloadShape => "payload-shape",
            Self::NoMeta => "no-meta",
            Self::MetaUnreadable => "meta-unreadable",
            Self::MetaShape => "meta-shape",
            Self::Internal => "internal",
            Self::RemovedWorktree => "removed-worktree",
            Self::WorktreeGone => "worktree-gone",
        }
    }

    /// Whether this deny used to name the off switch in model text (S-G1, S-G3, S-G5, S-G7,
    /// S-G9). R-7 moves the how to `systemMessage`, so exactly these carry a hint beside them.
    const fn hinted(self) -> bool {
        match self {
            Self::PayloadShape
            | Self::NoMeta
            | Self::MetaUnreadable
            | Self::MetaShape
            | Self::Internal => true,
            Self::RemovedWorktree | Self::WorktreeGone => false,
        }
    }
}

/// What the resolver says about `resume_guard_disable` (R-7). The guard is off for exactly
/// one outcome, a resolved boolean `true`; every other outcome leaves it on.
#[derive(Debug, PartialEq, Eq)]
enum GuardState {
    Off,
    On,
    /// The resolver could not say, so the guard is on (an error never turns it off). Holds
    /// R-2's text, for the person: it reaches `systemMessage` only, never model text.
    Unreadable(String),
}

/// R-7: reads the setting out of the resolver's answer. A resolved value that is not a
/// boolean for this key cannot happen under the registry; it is `Unreadable` rather than
/// `On` so a registry change that breaks the guard is visible instead of silent.
fn guard_state_from(resolved: Result<Resolved, ResolveError>) -> GuardState {
    let resolved = match resolved {
        Ok(resolved) => resolved,
        Err(err) => return GuardState::Unreadable(err.to_string()),
    };
    match resolved
        .settings
        .iter()
        .find(|setting| setting.key == SETTING)
        .map(|setting| setting.value)
    {
        Some(Some(SettingValue::Boolean(true))) => GuardState::Off,
        Some(Some(SettingValue::Boolean(false))) => GuardState::On,
        Some(Some(SettingValue::Integer(_)) | None) | None => {
            GuardState::Unreadable(format!("the resolver returned no boolean for `{SETTING}`"))
        }
    }
}

/// The state, read through the resolver on every run (R-7).
fn guard_state() -> GuardState {
    guard_state_from(resolve_default())
}

/// A panic while `read`ing the setting leaves the guard on (control-integrity CI1). The
/// reader is a parameter so the panic arm can be driven.
fn guard_state_or_on(read: impl FnOnce() -> GuardState) -> GuardState {
    catch_unwind(AssertUnwindSafe(read))
        .unwrap_or_else(|_| GuardState::Unreadable("reading the setting panicked".to_owned()))
}

/// DS-1's path from the resolver's own file list, or `None` when `HOME` is unusable.
fn ds1_path() -> Option<PathBuf> {
    home_files().into_iter().find_map(|file| file.path)
}

fn ds1_text(ds1: Option<&Path>) -> String {
    ds1.map_or_else(
        || "the puck home config file (HOME is not usable, so it has no path)".to_owned(),
        |p| escaped(&p.display().to_string()),
    )
}

/// The `systemMessage` that rides beside a hinted deny. While the guard is on it says how to
/// turn it off; while it is off (a deny is then reachable only through a panic) it says the
/// guard is off but failed on this send and so denied it, never the waiver's "not checked".
/// User channel only (R-7): it names the setting and the config file's path, which model text
/// never does.
fn deny_hint(ds1: Option<&Path>, state: &GuardState) -> String {
    let path = ds1_text(ds1);
    match state {
        GuardState::Off => format!(
            "puck resume-guard is OFF ({SETTING} = true in {path}) but failed on this send, so \
             it denied it."
        ),
        GuardState::On => {
            format!("puck resume-guard is ON. To turn it off, set {SETTING} = true in {path}.")
        }
        GuardState::Unreadable(why) => format!(
            "puck resume-guard is ON. To turn it off, set {SETTING} = true in {path}; it could \
             not be read, so nothing turns it off now: {why}"
        ),
    }
}

/// The waiver's `systemMessage` while the guard is off (S-G0), kept apart from [`deny_hint`]
/// so waiver text never rides a deny.
fn waiver_system(ds1: Option<&Path>) -> String {
    format!(
        "puck resume-guard is OFF: {SETTING} = true in {}, so this send to a subagent was not \
         checked against the removed-worktree fence.",
        ds1_text(ds1)
    )
}

/// `decision` with `hint` joined into its `systemMessage` when it is a deny that carries one
/// ([`DenyId::hinted`]); anything else is unchanged.
fn with_hint(decision: Decision, hint: &str) -> Decision {
    let Decision::Deny {
        reason,
        notice,
        hinted,
    } = decision
    else {
        return decision;
    };
    let notice = match (hinted, notice) {
        (true, Some(n)) => Some(format!("{n} {hint}")),
        (true, None) => Some(hint.to_owned()),
        (false, n) => n,
    };
    Decision::Deny {
        reason,
        notice,
        hinted,
    }
}

/// A key name as it may appear in output: hostile characters flattened, then cut.
fn token(raw: &str) -> String {
    flatten(raw).chars().take(NAME_CHARS).collect()
}

/// Up to `budget` names from `keys`, spending the budget; returns the shown names and how
/// many were left out.
fn take_names<'a>(
    keys: impl Iterator<Item = &'a String>,
    budget: &mut usize,
) -> (Vec<String>, usize) {
    let mut shown = Vec::new();
    let mut hidden = 0_usize;
    for key in keys {
        if *budget == 0 {
            hidden += 1;
        } else {
            *budget -= 1;
            shown.push(token(key));
        }
    }
    (shown, hidden)
}

fn names_text(shown: &[String], hidden: usize) -> String {
    let more = if hidden > 0 {
        format!(" (+{hidden} more)")
    } else {
        String::new()
    };
    format!("[{}]{more}", shown.join(", "))
}

/// The payload keys a deny names: top-level keys, and `tool_input`'s when it is an
/// object. Names only, never values.
pub(crate) fn payload_keys(stdin: &[u8]) -> String {
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(stdin) else {
        return "payload keys seen: none (stdin is not a JSON object)".to_owned();
    };
    let mut budget = NAME_LIMIT;
    let (shown, hidden) = take_names(top.keys(), &mut budget);
    let mut text = format!("payload keys seen: {}", names_text(&shown, hidden));
    if let Some(Value::Object(inner)) = top.get("tool_input") {
        let (shown, hidden) = take_names(inner.keys(), &mut budget);
        text.push_str(&format!(
            "; tool_input keys: {}",
            names_text(&shown, hidden)
        ));
    }
    text
}

/// What R-7 has a hinted deny's model text say in place of the switch's name. Appended by
/// [`deny`] for exactly the ids [`DenyId::hinted`] names, so there is one source for both.
const PERSON_TEXT: &str = "a person can turn the guard off";

fn deny(id: DenyId, detail: &str) -> Decision {
    let person = if id.hinted() {
        format!("; {PERSON_TEXT}")
    } else {
        String::new()
    };
    Decision::Deny {
        reason: format!("puck resume-guard {}: {detail}{person}", id.as_str()),
        notice: None,
        hinted: id.hinted(),
    }
}

/// `decision` with R4's notice attached when it is a deny; any other decision is unchanged.
fn with_notice(decision: Decision, notice: Option<String>) -> Decision {
    match decision {
        Decision::Deny { reason, hinted, .. } => Decision::Deny {
            reason,
            notice,
            hinted,
        },
        other => other,
    }
}

/// A deny for a state the guard cannot evaluate, naming the payload keys seen (built here,
/// on the deny path only, so an allow never pays for a second parse) and the way out.
fn deny_cannot_evaluate(id: DenyId, what: &str, stdin: &[u8]) -> Decision {
    deny(
        id,
        &format!(
            "{what}. {}. This is a problem in the resume guard, not in your message; \
             re-send once, and if it persists tell the user",
            payload_keys(stdin)
        ),
    )
}

/// Runs `body`, turning a panic into the S-G9 deny (never a silent exit, CI1).
fn guarded(body: impl FnOnce() -> Decision, stdin: &[u8]) -> Decision {
    catch_unwind(AssertUnwindSafe(body))
        .unwrap_or_else(|_| deny_cannot_evaluate(DenyId::Internal, "the guard panicked", stdin))
}

/// A `SendMessage` payload as `parse_payload` reads it. Names are not kept: a deny that
/// needs the payload's keys re-reads stdin for them.
struct Send {
    to: String,
    /// `tool_input.recipient_kind` is exactly `"agent"`.
    kind_agent: bool,
    /// The composed meta path, `None` when `to`, `session_id` or `transcript_path` is
    /// unusable (R1). Composed only from validated parts; `tool_input` is hostile.
    meta: Option<PathBuf>,
}

enum Parsed {
    /// S-G1: cannot evaluate.
    Shape,
    /// S-G2: outside the control.
    NotSend,
    Send(Send),
}

fn parse_payload(stdin: &[u8]) -> Parsed {
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(stdin) else {
        return Parsed::Shape;
    };
    let Some(tool) = top.get("tool_name").and_then(Value::as_str) else {
        return Parsed::Shape;
    };
    if tool != "SendMessage" {
        return Parsed::NotSend;
    }
    let Some(input) = top.get("tool_input").and_then(Value::as_object) else {
        return Parsed::Shape;
    };
    let Some(to) = input.get("to").and_then(Value::as_str) else {
        return Parsed::Shape;
    };
    let kind_agent = input.get("recipient_kind").and_then(Value::as_str) == Some("agent");
    Parsed::Send(Send {
        to: to.to_owned(),
        kind_agent,
        meta: meta_path(&top, to),
    })
}

/// `dirname(transcript_path)/<session_id>/subagents/agent-<to>.meta.json`, composed only
/// from parts that passed their grammar.
fn meta_path(top: &Map<String, Value>, to: &str) -> Option<PathBuf> {
    if !is_agent_id(to) {
        return None;
    }
    let sid = top.get("session_id").and_then(Value::as_str)?;
    if !is_session_id(sid) {
        return None;
    }
    let transcript = Path::new(top.get("transcript_path").and_then(Value::as_str)?);
    if !transcript.is_absolute() || transcript.file_name()?.to_str()? != format!("{sid}.jsonl") {
        return None;
    }
    Some(
        transcript
            .parent()?
            .join(sid)
            .join("subagents")
            .join(format!("agent-{to}.meta.json")),
    )
}

enum MetaRead {
    /// `ENOENT` on the open, and nothing else.
    Absent,
    /// S-G5, with what was wrong.
    Unreadable(String),
    Object(Map<String, Value>),
}

/// `O_RDONLY|O_NONBLOCK|O_NOFOLLOW` (precedent `libs/merge-core/worktree.rs`): a FIFO swapped
/// in cannot hang the open, a symlink is `ELOOP`. `fstat` on the handle, not the path, must
/// say regular file; the read stops one byte past the cap.
fn read_meta(path: &Path) -> MetaRead {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return MetaRead::Absent,
        Err(e) => return MetaRead::Unreadable(format!("cannot be opened ({e})")),
    };
    match file.metadata() {
        Ok(md) if md.is_file() => {}
        Ok(_) => return MetaRead::Unreadable("is not a regular file".to_owned()),
        Err(e) => return MetaRead::Unreadable(format!("cannot be inspected ({e})")),
    }
    let mut bytes = Vec::new();
    if let Err(e) = file.take(META_CAP + 1).read_to_end(&mut bytes) {
        return MetaRead::Unreadable(format!("cannot be read ({e})"));
    }
    if bytes.len() as u64 > META_CAP {
        return MetaRead::Unreadable("is over 64 KiB".to_owned());
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(m)) => MetaRead::Object(m),
        Ok(_) => MetaRead::Unreadable("is not a JSON object".to_owned()),
        Err(_) => MetaRead::Unreadable("is not valid JSON".to_owned()),
    }
}

/// The three fields the guard reads, validated once so no later row re-checks a type.
struct Fields {
    removed: bool,
    spawned: bool,
    path: Option<PathBuf>,
}

fn bool_field(m: &Map<String, Value>, key: &str) -> Result<bool, String> {
    match m.get(key) {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("has {key} of the wrong type")),
    }
}

fn read_fields(m: &Map<String, Value>) -> Result<Fields, String> {
    let removed = bool_field(m, "worktreeCleanlyRemoved")?;
    let spawned = bool_field(m, "spawnedWithWorktree")?;
    let path = match m.get("worktreePath") {
        None => None,
        Some(Value::String(s)) if Path::new(s).is_absolute() => Some(PathBuf::from(s)),
        Some(_) => return Err("has worktreePath that is not an absolute path string".to_owned()),
    };
    Ok(Fields {
        removed,
        spawned,
        path,
    })
}

fn unknown_keys(m: &Map<String, Value>) -> Vec<&String> {
    m.keys()
        .filter(|k| !KNOWN_KEYS.contains(&k.as_str()))
        .collect()
}

/// R4: the rows after a parse, with the unknown-key notice attached to whatever they
/// decide: beside a deny, or alone on an allow.
fn rows_after_read(to: &str, meta: &Map<String, Value>) -> Decision {
    let unknown = unknown_keys(meta);
    let notice = if unknown.is_empty() {
        None
    } else {
        let mut budget = NAME_LIMIT;
        let (shown, hidden) = take_names(unknown.iter().copied(), &mut budget);
        Some(format!(
            "puck resume-guard: the meta file for {to} carries key(s) not on the guard's known list {}; \
             the harness may have renamed a field, so tell the user.",
            names_text(&shown, hidden)
        ))
    };
    match (rows(to, meta, &unknown), notice) {
        (Decision::Silent, Some(n)) => Decision::Notice(n),
        (decision, n) => with_notice(decision, n),
    }
}

fn rows(to: &str, meta: &Map<String, Value>, unknown: &[&String]) -> Decision {
    let fields = match read_fields(meta) {
        Ok(f) => f,
        Err(what) => {
            return deny(
                DenyId::MetaUnreadable,
                &format!(
                    "the meta file for {to} {what}; re-send once, and if it persists tell the user"
                ),
            );
        }
    };
    if fields.removed {
        return deny(
            DenyId::RemovedWorktree,
            &format!(
                "{to}'s worktree was removed; a resume would run in this checkout with the fence off. \
                 Dispatch a fresh agent with what the old one reported."
            ),
        );
    }
    let unknown_worktree: Vec<&String> = unknown
        .iter()
        .copied()
        .filter(|k| k.to_lowercase().contains("worktree"))
        .collect();
    let has_known_field = WORKTREE_FIELDS.iter().any(|f| meta.contains_key(*f));
    if !unknown_worktree.is_empty() && !has_known_field {
        let mut budget = NAME_LIMIT;
        let (shown, hidden) = take_names(unknown_worktree.iter().copied(), &mut budget);
        return deny(
            DenyId::MetaShape,
            &format!(
                "the meta file for {to} has worktree-like key(s) {} and none of the known worktree \
                 fields, so the harness may have renamed them. This is a problem in the resume \
                 guard; re-send once, and if it persists tell the user",
                names_text(&shown, hidden)
            ),
        );
    }
    if worktree_gone(&fields) {
        return deny(
            DenyId::WorktreeGone,
            &format!(
                "{to}'s worktree is gone or unreadable; a resume would run in this checkout with the \
                 fence off. Dispatch a fresh agent with what the old one reported."
            ),
        );
    }
    Decision::Silent
}

/// S-G8, read as two independent clauses: spawned with no path, OR a path whose `.git`
/// cannot be lstat-ed. The second does not wait on the spawned flag: a file that dropped
/// `spawnedWithWorktree` but kept a dead `worktreePath` is not S-G10's "`.git` present"
/// and must not fall through to an allow.
fn worktree_gone(fields: &Fields) -> bool {
    match &fields.path {
        None => fields.spawned,
        Some(p) => fs::symlink_metadata(p.join(".git")).is_err(),
    }
}

/// The waiver's model text: that a person turned the guard off, and nothing about how.
const WAIVER_CONTEXT: &str = "puck resume-guard is OFF: a person turned the guard off, so this \
                              send to a subagent was not checked against the removed-worktree fence.";

/// Every row of the spec's Guard table except S-G9, which is `guarded`. `off_system` is the
/// waiver's `systemMessage` (see [`waiver_system`]).
fn evaluate(stdin: &[u8], off: bool, off_system: &str) -> Decision {
    let parsed = parse_payload(stdin);
    if off {
        // S-G0, read first: an unparseable payload is no deny here. The waiver is spoken
        // only on a send that would have reached the guard.
        let Parsed::Send(send) = parsed else {
            return Decision::Silent;
        };
        let has_file = send
            .meta
            .as_ref()
            .is_some_and(|p| fs::symlink_metadata(p).is_ok());
        return if send.kind_agent || has_file {
            Decision::Waiver {
                system: off_system.to_owned(),
                context: WAIVER_CONTEXT.to_owned(),
            }
        } else {
            Decision::Silent
        };
    }
    let send = match parsed {
        Parsed::Shape => {
            return deny_cannot_evaluate(
                DenyId::PayloadShape,
                "this payload has no tool_name, or a SendMessage without a string `to`",
                stdin,
            );
        }
        Parsed::NotSend => return Decision::Silent,
        Parsed::Send(s) => s,
    };
    let unmatched = if send.kind_agent && send.to != "main" {
        deny_cannot_evaluate(
            DenyId::NoMeta,
            "the recipient is addressed as an agent but its meta file is missing or its address is unusable",
            stdin,
        )
    } else {
        Decision::Silent
    };
    let Some(path) = &send.meta else {
        return unmatched;
    };
    match read_meta(path) {
        MetaRead::Absent => unmatched,
        MetaRead::Unreadable(what) => deny(
            DenyId::MetaUnreadable,
            &format!(
                "the meta file for {} {what}; re-send once, and if it persists tell the user",
                send.to
            ),
        ),
        MetaRead::Object(meta) => rows_after_read(&send.to, &meta),
    }
}

fn output(decision: &Decision) -> Option<String> {
    let value = match decision {
        Decision::Silent => return None,
        Decision::Notice(msg) => json!({ "systemMessage": msg }),
        Decision::Waiver { system, context } => json!({
            "systemMessage": system,
            "hookSpecificOutput": { "hookEventName": EVENT, "additionalContext": context },
        }),
        Decision::Deny { reason, notice, .. } => {
            let mut v = json!({
                "hookSpecificOutput": {
                    "hookEventName": EVENT,
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason,
                },
            });
            if let (Some(n), Some(obj)) = (notice, v.as_object_mut()) {
                obj.insert("systemMessage".to_owned(), json!(n));
            }
            v
        }
    };
    Some(value.to_string())
}

fn write_stdout(line: &str) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(line.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}

/// `puck hook resume-guard`. Returns the process exit code: 0, except 2 for a deny whose
/// stdout write failed.
pub fn resume_guard() -> i32 {
    let mut stdin = Vec::new();
    // Uncapped on purpose: `tool_input` is model-authored and so untrusted, but a cap would
    // deny a long legitimate message, and `timeout:10` with `onFailure:"block"` bounds the
    // pathological case.
    if std::io::stdin().lock().read_to_end(&mut stdin).is_err() {
        stdin.clear();
    }
    let state = guard_state_or_on(guard_state);
    let ds1 = ds1_path();
    let waiver = waiver_system(ds1.as_deref());
    let hint = deny_hint(ds1.as_deref(), &state);
    let off = state == GuardState::Off;
    let decision = with_hint(guarded(|| evaluate(&stdin, off, &waiver), &stdin), &hint);
    emit(&decision)
}

/// Writes `decision` and returns the exit code: 0, except 2 for a deny whose stdout write
/// failed. Shared with `hook_review.rs`, so both PreToolUse controls fail closed alike.
pub(crate) fn emit(decision: &Decision) -> i32 {
    let Some(line) = output(decision) else {
        return 0;
    };
    if write_stdout(&line).is_ok() {
        return 0;
    }
    match decision {
        Decision::Deny { reason, .. } => {
            // The deny never reached the harness; stderr plus exit 2 is the documented block.
            drop(writeln!(std::io::stderr(), "{reason}"));
            2
        }
        Decision::Silent | Decision::Notice(_) | Decision::Waiver { .. } => 0,
    }
}

/// The one `systemMessage` of `guard-off-notice`: the guard being off, or the reason it
/// could not be read (then it is on). Silent when the guard is simply on.
fn notice_text(state: &GuardState, ds1: Option<&Path>) -> Option<String> {
    let path = ds1_text(ds1);
    match state {
        GuardState::On => None,
        GuardState::Off => Some(format!(
            "puck resume-guard is OFF for this session: {SETTING} = true in {path}, so a resume \
             of a subagent whose worktree was removed will not be denied. Set it to false or \
             remove it to re-arm."
        )),
        GuardState::Unreadable(why) => Some(format!(
            "puck resume-guard is ON, but {SETTING} in {path} could not be read ({why}). \
             Nothing turns the guard off until that is fixed."
        )),
    }
}

/// `puck hook guard-off-notice`, `SessionStart`: one `systemMessage` while the guard is off
/// or its setting cannot be read, silent otherwise. Always exits 0.
pub fn guard_off_notice() -> i32 {
    // Run under `catch_unwind` like its siblings in `hook.rs`: a panic is a notice, never a
    // non-zero SessionStart exit.
    let message = catch_unwind(|| {
        drop(std::io::copy(
            &mut std::io::stdin().lock().take(1 << 20),
            &mut std::io::sink(),
        ));
        notice_text(&guard_state(), ds1_path().as_deref())
    })
    .unwrap_or_else(|_| {
        Some(format!(
            "puck guard-off-notice could not evaluate (internal panic); check {SETTING} in the puck home config file"
        ))
    });
    if let Some(text) = message {
        // A closed stdout cannot be reported anywhere; the exit code stays 0.
        drop(writeln!(
            std::io::stdout(),
            "{}",
            json!({ "systemMessage": text })
        ));
    }
    0
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use serde_json::{Map, Value as Json, json};

    use super::{
        Decision, DenyId, Fields, GuardState, deny_hint, evaluate, guard_state_from,
        guard_state_or_on, guarded, notice_text, rows, waiver_system, with_hint, worktree_gone,
    };
    use crate::config_registry::{DS1, REGISTRY, Value};
    use crate::config_resolver::{ListedFile, Resolved, Setting, Source, resolve};

    const SETTING: &str = "resume_guard_disable";

    /// The resolver's own answer for a DS-1 holding `text` (`None`: no file).
    fn resolved_from(text: Option<&str>) -> (TempDir, std::path::PathBuf) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("home.toml");
        if let Some(text) = text {
            fs::write(&path, text).unwrap();
        }
        (dir, path)
    }

    fn state_for(text: Option<&str>) -> GuardState {
        let (_dir, path) = resolved_from(text);
        guard_state_from(resolve(
            REGISTRY,
            &[ListedFile {
                name: DS1,
                path: Some(path),
            }],
        ))
    }

    /// R-7: the guard is off for exactly one resolver outcome, a boolean `true`; every other
    /// outcome, an error included, leaves it on. A table over each outcome the resolver has.
    #[test]
    fn r7_the_guard_is_off_only_for_a_resolved_true() {
        assert_eq!(
            state_for(Some("resume_guard_disable = true\n")),
            GuardState::Off
        );
        assert_eq!(
            state_for(Some("resume_guard_disable = false\n")),
            GuardState::On
        );
        assert_eq!(
            state_for(None),
            GuardState::On,
            "no DS-1 is the default, false"
        );
        assert_eq!(state_for(Some("stash_stops = 3\n")), GuardState::On);
        for (name, text) in [
            ("string", "resume_guard_disable = \"true\"\n"),
            ("integer", "resume_guard_disable = 1\n"),
            ("syntax", "resume_guard_disable = \n"),
            ("unknown key", "resume_guard_disable = true\nzzz = 1\n"),
            (
                "bad other key",
                "resume_guard_disable = true\nstash_stops = \"x\"\n",
            ),
        ] {
            let GuardState::Unreadable(text) = state_for(Some(text)) else {
                panic!("{name}: an error must leave the guard on and say why");
            };
            assert!(!text.is_empty(), "{name}");
        }
    }

    /// R-7: the error text is R-2's, so an error on another key names that key.
    #[test]
    fn r7_an_error_on_another_key_names_that_key() {
        let GuardState::Unreadable(text) =
            state_for(Some("resume_guard_disable = true\nstash_stops = \"x\"\n"))
        else {
            panic!("must be unreadable");
        };
        assert!(text.contains("stash_stops"), "{text}");
    }

    /// R-7: a read error (DS-1 a directory) leaves the guard on.
    #[test]
    fn r7_a_read_error_leaves_the_guard_on() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("home.toml");
        fs::create_dir(&path).unwrap();
        let state = guard_state_from(resolve(
            REGISTRY,
            &[ListedFile {
                name: DS1,
                path: Some(path),
            }],
        ));
        assert!(matches!(state, GuardState::Unreadable(_)), "{state:?}");
    }

    fn resolved_with(value: Option<Value>) -> Resolved {
        Resolved {
            settings: vec![Setting {
                key: SETTING,
                value,
                source: Source::BuiltInDefault,
            }],
        }
    }

    /// R-7: an `Ok` the guard cannot read a boolean out of (no value, an integer, no row at
    /// all) is not a `true`, so the guard stays on and says it could not tell.
    #[test]
    fn r7_an_ok_without_a_boolean_for_the_setting_leaves_the_guard_on() {
        assert_eq!(
            guard_state_from(Ok(resolved_with(Some(Value::Boolean(false))))),
            GuardState::On
        );
        assert_eq!(
            guard_state_from(Ok(resolved_with(Some(Value::Boolean(true))))),
            GuardState::Off
        );
        for odd in [
            resolved_with(None),
            resolved_with(Some(Value::Integer(1))),
            Resolved { settings: vec![] },
        ] {
            let state = guard_state_from(Ok(odd));
            assert!(matches!(state, GuardState::Unreadable(_)), "{state:?}");
        }
    }

    #[test]
    fn a_panic_in_the_guard_body_becomes_the_internal_deny() {
        let out = guarded(|| panic!("seeded"), br#"{"tool_name":"SendMessage"}"#);
        let Decision::Deny { reason, .. } = out else {
            panic!("a panic must deny, got {out:?}");
        };
        assert!(
            reason.starts_with("puck resume-guard internal:"),
            "{reason}"
        );
        assert!(!reason.contains(SETTING), "{reason}");
        assert!(!reason.contains("PUCK_"), "{reason}");
        assert!(reason.contains("tool_name"), "{reason}");
    }

    const DS1_SHOWN: &str = "/h/.config/p/home.toml";
    const PERSON_TEXT: &str = "a person can turn the guard off";

    /// R-7 criterion 1, S-G9: the panic row's deny carries the hint beside it, in
    /// `systemMessage` only, naming the setting and the config file's path.
    #[test]
    fn the_panic_row_carries_the_hint_beside_the_deny() {
        let hint = deny_hint(Some(Path::new(DS1_SHOWN)), &GuardState::On);
        assert!(hint.contains(SETTING) && hint.contains(DS1_SHOWN), "{hint}");
        let out = with_hint(
            guarded(|| panic!("seeded"), br#"{"tool_name":"SendMessage"}"#),
            &hint,
        );
        let Decision::Deny { reason, notice, .. } = out else {
            panic!("a panic must deny");
        };
        assert!(!reason.contains(SETTING), "{reason}");
        assert!(notice.is_some_and(|n| n.contains(SETTING)));
    }

    /// Every id the code emits, listed once. `DenyId::hinted`, `as_str` and `drive` match
    /// exhaustively, so a new variant fails to compile until each handles it. Residual: nothing
    /// forces the variant into this list, so one driven but not listed escapes the property.
    const ALL: [DenyId; 7] = [
        DenyId::PayloadShape,
        DenyId::NoMeta,
        DenyId::MetaUnreadable,
        DenyId::MetaShape,
        DenyId::Internal,
        DenyId::RemovedWorktree,
        DenyId::WorktreeGone,
    ];

    fn meta(v: &Json) -> Map<String, Json> {
        v.as_object().unwrap().clone()
    }

    /// The real code path that emits `id`.
    fn drive(id: DenyId) -> Decision {
        let key = "worktreeDir".to_owned();
        match id {
            DenyId::PayloadShape => evaluate(b"not json", false, ""),
            DenyId::NoMeta => evaluate(
                br#"{"tool_name":"SendMessage","tool_input":{"to":"abc123","recipient_kind":"agent"}}"#,
                false,
                "",
            ),
            DenyId::MetaUnreadable => rows("abc123", &meta(&json!({"spawnedWithWorktree": "x"})), &[]),
            DenyId::MetaShape => rows("abc123", &meta(&json!({"worktreeDir": "x"})), &[&key]),
            DenyId::Internal => guarded(|| panic!("seeded"), br#"{"tool_name":"SendMessage"}"#),
            DenyId::RemovedWorktree => rows(
                "abc123",
                &meta(&json!({"worktreeCleanlyRemoved": true})),
                &[],
            ),
            DenyId::WorktreeGone => {
                rows("abc123", &meta(&json!({"spawnedWithWorktree": true})), &[])
            }
        }
    }

    /// R-11's patterns, the same scan as `model_text_leak` in `tests/hook_resume_guard.rs`: the
    /// setting, `PUCK_`, `home.toml`, `.config`, and an absolute path, which is a `/` at the
    /// start or after whitespace or one of `"'(=:`, followed by a character that is neither
    /// whitespace nor `/` (`(^|[\s"'(=:])/[^\s/]`).
    fn leaks(text: &str) -> bool {
        if [SETTING, "PUCK_", "home.toml", ".config"]
            .iter()
            .any(|p| text.contains(p))
        {
            return true;
        }
        let chars: Vec<char> = text.chars().collect();
        chars.iter().enumerate().any(|(i, c)| {
            let after_boundary = i == 0
                || chars.get(i - 1).is_some_and(|p| {
                    p.is_whitespace() || matches!(p, '"' | '\'' | '(' | '=' | ':')
                });
            *c == '/'
                && after_boundary
                && chars
                    .get(i + 1)
                    .is_some_and(|n| !n.is_whitespace() && *n != '/')
        })
    }

    /// R-7 criterion 1, over every `DenyId`: the reason leaks none of the off switch; a hinted
    /// id says a person can turn the guard off (and the hint rides beside it), an unhinted one
    /// carries no hint. Which ids are hinted is the spec's list, S-G1, S-G3, S-G5, S-G7, S-G9.
    #[test]
    fn r7_every_deny_id_keeps_the_switch_out_of_model_text_and_hints_beside() {
        let spec_hinted = [
            DenyId::PayloadShape,
            DenyId::NoMeta,
            DenyId::MetaUnreadable,
            DenyId::MetaShape,
            DenyId::Internal,
        ];
        for id in ALL {
            let Decision::Deny {
                reason,
                notice,
                hinted,
            } = drive(id)
            else {
                panic!("{id:?} must deny");
            };
            assert!(
                reason.starts_with(&format!("puck resume-guard {}:", id.as_str())),
                "{id:?}: {reason}"
            );
            assert!(!leaks(&reason), "{id:?}: {reason}");
            assert_eq!(hinted, spec_hinted.contains(&id), "{id:?}");
            assert_eq!(reason.contains(PERSON_TEXT), hinted, "{id:?}: {reason}");
            let with = with_hint(
                Decision::Deny {
                    reason,
                    notice,
                    hinted,
                },
                "HINT",
            );
            let Decision::Deny { notice, .. } = with else {
                panic!("deny stays a deny");
            };
            assert_eq!(notice.as_deref() == Some("HINT"), hinted, "{id:?}");
        }
    }

    /// Each seeded leak is found by `leaks`, each clean text is not.
    #[test]
    fn the_in_crate_leak_matcher_can_fail() {
        for text in [
            "set resume_guard_disable = true",
            "set PUCK_X=1",
            "in home.toml",
            "in ~/.config/p",
            "edit /Users/x",
            "edit (/Users/x)",
            "path=/etc/x",
            "see \"/etc/x\"",
            "/etc/x first",
            "a:/etc/x",
        ] {
            assert!(leaks(text), "{text}");
        }
        for clean in [PERSON_TEXT, "a // b and c/d", ""] {
            assert!(!leaks(clean), "{clean:?}");
        }
    }

    /// R-7: while the guard is off, a deny (reachable only through a panic) still carries a
    /// `systemMessage` beside it. It names the setting and the path and says the guard failed on
    /// this send and denied it, and it is not the waiver's "not checked" text.
    #[test]
    fn an_off_guard_deny_says_it_failed_and_denied_never_not_checked() {
        let ds1 = Some(Path::new(DS1_SHOWN));
        let hint = deny_hint(ds1, &GuardState::Off);
        assert!(
            hint.contains("OFF") && hint.contains("failed on this send"),
            "{hint}"
        );
        assert!(hint.contains("denied"), "{hint}");
        assert!(hint.contains(SETTING) && hint.contains(DS1_SHOWN), "{hint}");
        assert!(!hint.contains("not checked"), "{hint}");
        let Decision::Deny { notice, .. } = with_hint(drive(DenyId::Internal), &hint) else {
            panic!("deny");
        };
        assert_eq!(notice.as_deref(), Some(hint.as_str()));
        assert!(waiver_system(ds1).contains("was not checked"));
        for state in [GuardState::On, GuardState::Unreadable("why".to_owned())] {
            let hint = deny_hint(ds1, &state);
            assert!(!hint.contains("not checked"), "{hint}");
            assert!(hint.contains("To turn it off"), "{hint}");
        }
    }

    /// Person-facing text never says the spec token "DS-1"; with `HOME` unusable it says so
    /// in plain words (`ds1_path()` is `None`).
    #[test]
    fn person_text_names_the_path_or_says_home_is_unusable_never_ds1() {
        let unusable = [
            deny_hint(None, &GuardState::On),
            deny_hint(None, &GuardState::Unreadable("why".to_owned())),
            waiver_system(None),
            notice_text(&GuardState::Off, None).unwrap(),
            notice_text(&GuardState::Unreadable("why".to_owned()), None).unwrap(),
        ];
        for text in &unusable {
            assert!(text.contains("HOME is not usable"), "{text}");
            assert!(!text.contains("DS-1"), "{text}");
            assert!(!text.contains("is the puck home"), "{text}");
        }
        let known = [
            deny_hint(Some(Path::new(DS1_SHOWN)), &GuardState::On),
            waiver_system(Some(Path::new(DS1_SHOWN))),
            notice_text(&GuardState::Off, Some(Path::new(DS1_SHOWN))).unwrap(),
            notice_text(
                &GuardState::Unreadable("why".to_owned()),
                Some(Path::new(DS1_SHOWN)),
            )
            .unwrap(),
        ];
        for text in &known {
            assert!(text.contains(DS1_SHOWN), "{text}");
            assert!(!text.contains("DS-1"), "{text}");
        }
    }

    /// CI1: a reader that panics leaves the guard on and says so; it never reads as off.
    #[test]
    fn a_panicking_reader_leaves_the_guard_on_never_off() {
        let state = guard_state_or_on(|| panic!("seeded"));
        assert!(matches!(state, GuardState::Unreadable(_)), "{state:?}");
        assert_eq!(guard_state_or_on(|| GuardState::Off), GuardState::Off);
        assert_eq!(guard_state_or_on(|| GuardState::On), GuardState::On);
    }

    /// A hint beside R4's unknown-key notice keeps both.
    #[test]
    fn the_hint_keeps_an_existing_notice() {
        let d = Decision::Deny {
            reason: "puck resume-guard meta-shape: x".to_owned(),
            notice: Some("NOTICE".to_owned()),
            hinted: true,
        };
        let Decision::Deny { notice, .. } = with_hint(d, "HINT") else {
            panic!("deny");
        };
        let n = notice.unwrap();
        assert!(n.contains("NOTICE") && n.contains("HINT"), "{n}");
    }

    /// Implementer-authored (no locked test pairs a path with no spawned flag).
    #[test]
    fn a_dead_path_without_the_spawned_flag_is_still_gone() {
        // TempDir removes itself on drop, so a failed assert below leaves nothing behind.
        let tmp = tempfile::TempDir::new().unwrap();
        let dir = tmp.path().to_path_buf();
        let fields = |spawned, path: Option<&std::path::Path>| Fields {
            removed: false,
            spawned,
            path: path.map(std::path::Path::to_path_buf),
        };
        assert!(
            worktree_gone(&fields(false, Some(&dir))),
            "dir without .git"
        );
        assert!(worktree_gone(&fields(true, None)));
        assert!(!worktree_gone(&fields(false, None)), "never fenced");
        std::fs::write(dir.join(".git"), "gitdir: x\n").unwrap();
        assert!(!worktree_gone(&fields(false, Some(&dir))));
    }

    #[test]
    fn a_normal_decision_passes_through_unchanged() {
        assert_eq!(guarded(|| Decision::Silent, b""), Decision::Silent);
    }
}
