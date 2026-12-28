//! `puck hook close-mark` and `puck hook close-verdict` (`#4129`, R5 and R6 of
//! `docs/specs/2026-11-03-subagent-state.md`).
//!
//! `/end-session` is the close. `close-mark` notices it being invoked, by typing
//! (`UserPromptExpansion`) or by the lead's `Skill` call (`PreToolUse`), and drops a marker
//! in the temp directory. `close-verdict` runs at every `Stop`: with no marker it is silent;
//! with one it prints, under the lead's message, what the harness itself lists as running.
//! It is a notice, not a control: nothing here blocks anything.
//!
//! ⛔ BOTH VERBS EXIT 0 ON EVERY INPUT. `close-mark` runs on every slash command and every
//! `Skill` call in every repository, and exit 2 there blocks the command or the call. Both
//! verbs catch a panic. A closed stdout is dropped, not reported.
//!
//! The marker is `<temp dir>/puck-close-<first 16 hex of sha256(session_id)>`, an empty file
//! made by exclusive create (`stash-trigger`'s `state_path` is the precedent; the digest keeps
//! the id out of a directory listing). Its existence is the whole state: it is never opened
//! after creation. `close-verdict` takes an `lstat`, and removes the entry only when it is a
//! regular file at a `[]` Stop whose message ends with [`CLOSING_SENTENCE`]. A `TMPDIR` that is
//! empty or not absolute is refused by both verbs: it would resolve against each hook's cwd,
//! so the two would never meet, and `std::env::temp_dir` does not filter an empty value.
//!
//! `close-mark` dispatches on `hook_event_name` because it is registered on two events that
//! carry the name in different fields and runs on every slash command and `Skill` call, so a
//! payload that is not one of them must not be read as one. `close-verdict` is not event-gated:
//! it is registered on `Stop` only and reads only `session_id`, `background_tasks` and
//! `last_assistant_message`, so a gate would add a way to print nothing without adding a case.
//!
//! Silent failures this design cannot see, named so nobody assumes them covered (spec H5):
//! a session started before the deploy has no hooks; the OS removing the marker, or `TMPDIR`
//! differing between the two hooks, means no verdict; a lead writing the closing line early
//! ends the close at that Stop (never a false clear, since removal needs `[]` from the
//! harness, but later launches get no verdict); a renamed `UserPromptExpansion`, `Skill`'s
//! `skill` or `Stop` leaves nothing printing; a renamed `last_assistant_message` keeps the
//! marker and prints at every Stop. A renamed `background_tasks` is not silent: it prints the
//! UNKNOWN line. A payload over [`STDIN_CAP`] reads as unparseable and is silent (an author's
//! choice, not a measurement).

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::hook_reclaim::is_session_id;
use crate::retro_types::flatten;

/// The last line of a closing message (R8(c)), and the only text that ends a close. Defined
/// here ONCE; `scripts/test-end-session.py` reads it out of this file, so the command's text
/// cannot drift from the match. It carries no apostrophe, dash or character a model restyles,
/// and `scripts/test-end-session.py` reads this definition as a plain string literal.
pub const CLOSING_SENTENCE: &str =
    "Stop hook verdict below. No verdict line below means unverified.";

const UNKNOWN_LINE: &str =
    "UNKNOWN: this Stop's payload has no readable background_tasks; not stoppable on this evidence";
const NO_TASK_LISTED_LINE: &str = "No background task listed: the harness lists no background task at this Stop; a process outside that list, an orphan's included, is not seen";

/// Names the close, bare or plugin-qualified (FACT-8: `Skill` passes the bare name).
const CLOSE_NAMES: [&str; 2] = ["puck:end-session", "end-session"];
const MARKER_PREFIX: &str = "puck-close-";
/// Entries listed in a NOT STOPPABLE line, and characters in one `id` or `type`.
const LISTED: usize = 20;
const FIELD_CHARS: usize = 64;
/// An author's choice: a bound on stdin so a runaway pipe cannot fill memory. A payload over it
/// is dropped whole and reads as unparseable, which is silent (S-V1); a Stop carrying a last
/// message past 1 MiB therefore prints nothing and keeps its marker (spec H5).
const STDIN_CAP: usize = 1024 * 1024;
/// Trimmed from each end of the last line, with whitespace, before the byte comparison (R6):
/// `*` `_` backtick `"` `'` curly quotes and `>`. Bold, italic, code, quotes and a blockquote
/// still match; anything else is a miss.
const TRIM: [char; 10] = [
    '*', '_', '`', '"', '\'', '\u{201c}', '\u{201d}', '\u{2018}', '\u{2019}', '>',
];

fn read_stdin() -> Vec<u8> {
    let mut buf = Vec::new();
    // One byte past the cap tells "exactly the cap" from "over it".
    let read = std::io::stdin()
        .lock()
        .take(STDIN_CAP as u64 + 1)
        .read_to_end(&mut buf);
    if read.is_err() || buf.len() > STDIN_CAP {
        buf.clear();
    }
    buf
}

/// One `systemMessage` object on one line. A closed stdout cannot be reported anywhere.
fn print_message(out: &mut dyn std::io::Write, text: &str) {
    drop(writeln!(out, "{}", json!({ "systemMessage": text })));
}

/// `None` when the temp directory is empty or relative (see the module doc).
fn marker_path(session_id: &str) -> Option<PathBuf> {
    let dir = std::env::temp_dir();
    if !dir.is_absolute() {
        return None;
    }
    let digest = Sha256::digest(session_id.as_bytes());
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    Some(dir.join(format!("{MARKER_PREFIX}{hex}")))
}

/// R5's `EEXIST` arm: only a regular file owned by `expected_uid` is this close's own marker.
/// Pure, so the uid arm can be tested without a second user.
fn is_own_marker(is_regular_file: bool, owner_uid: u32, expected_uid: u32) -> bool {
    is_regular_file && owner_uid == expected_uid
}

fn effective_uid() -> u32 {
    // SAFETY: geteuid takes no arguments and touches no memory.
    unsafe { libc::geteuid() }
}

/// A payload as an object, or `None` for unparseable stdin, a non-object and `{}`.
fn non_empty_object(stdin: &[u8]) -> Option<serde_json::Map<String, Value>> {
    match serde_json::from_slice::<Value>(stdin) {
        Ok(Value::Object(m)) if !m.is_empty() => Some(m),
        _ => None,
    }
}

// ── close-mark (R5) ──

/// `puck hook close-mark`. Always returns 0.
pub fn close_mark() -> i32 {
    run_mark(&read_stdin(), mark, &mut std::io::stdout())
}

/// Runs `body` under `catch_unwind`; a panic becomes a notice, never a non-zero exit.
fn run_mark(
    stdin: &[u8],
    body: impl FnOnce(&[u8]) -> Option<String>,
    out: &mut dyn std::io::Write,
) -> i32 {
    let notice = catch_unwind(AssertUnwindSafe(|| body(stdin))).unwrap_or_else(|_| {
        Some("puck close-mark could not evaluate (internal panic); no verdict will print for this close".to_owned())
    });
    if let Some(text) = notice {
        print_message(out, &text);
    }
    0
}

/// The notice to print, if any. Order matters: the event (a non-empty payload with none is
/// "another event" and prints), then whether the name is the close (anything else is silent,
/// since this runs on every slash command and `Skill` call, whatever its `session_id`), and
/// only then the session id, `TMPDIR` and the create.
fn mark(stdin: &[u8]) -> Option<String> {
    let payload = non_empty_object(stdin)?;
    let event = payload.get("hook_event_name").and_then(Value::as_str);
    let name = match event {
        Some("UserPromptExpansion") => payload.get("command_name").and_then(Value::as_str),
        Some("PreToolUse") => {
            // The matcher is not trusted to have filtered.
            if payload.get("tool_name").and_then(Value::as_str) != Some("Skill") {
                return None;
            }
            payload
                .get("tool_input")
                .and_then(|t| t.get("skill"))
                .and_then(Value::as_str)
        }
        other => {
            let shown: String = flatten(other.unwrap_or(""))
                .chars()
                .take(FIELD_CHARS)
                .collect();
            return Some(format!(
                "puck close-mark is registered on an event it does not handle ({shown:?}); no close was marked"
            ));
        }
    };
    if !name.is_some_and(|n| CLOSE_NAMES.contains(&n)) {
        return None;
    }
    let Some(session_id) = payload
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|s| is_session_id(s))
    else {
        return Some(
            "puck close-mark: this payload's session_id is missing or not a harness id, so the close was not marked; no verdict will print".to_owned(),
        );
    };
    let Some(path) = marker_path(session_id) else {
        return Some(
            "puck close-mark: TMPDIR is empty or not an absolute path, so the close was not marked; no verdict will print".to_owned(),
        );
    };
    create_marker(&path)
}

/// Exclusive create. `create_new` is `O_CREAT|O_EXCL`, which does not follow a symlink, so a
/// pre-placed link is `EEXIST` and its target is never touched. On `EEXIST` the entry is
/// `lstat`ed, never opened: only this user's regular file is accepted.
fn create_marker(path: &Path) -> Option<String> {
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Ok(_) => None,
        // Verdicts still print over such an entry (S-V7), but it is never removed.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => match fs::symlink_metadata(path) {
            Ok(m) if is_own_marker(m.file_type().is_file(), m.uid(), effective_uid()) => None,
            Ok(_) => Some(
                "puck close-mark: the close's marker path holds something other than this user's regular file; verdicts may print, but this close cannot be ended".to_owned(),
            ),
            Err(e) => Some(format!(
                "puck close-mark: could not inspect the close's marker ({}); this close cannot be ended",
                e.kind()
            )),
        },
        Err(e) => Some(format!(
            "puck close-mark: could not create the close's marker ({}); no verdict will print",
            e.kind()
        )),
    }
}

// ── close-verdict (R6) ──

/// What S-V1 and S-V2 learned: a close is marked, and what the marker is.
struct Armed {
    payload: serde_json::Map<String, Value>,
    path: PathBuf,
    /// An `lstat` that says a regular file. Anything else (S-V7) is left alone, never opened
    /// or removed, and only makes a true line print.
    regular: bool,
}

/// `puck hook close-verdict`. Always returns 0.
pub fn close_verdict() -> i32 {
    run_verdict(&read_stdin(), arm, line, &mut std::io::stdout())
}

/// `arm` is S-V1 and S-V2; `row` is S-V3 to S-V7. A panic in `arm` prints nothing, as the
/// spec orders it; a panic in `row` is past S-V2, so it prints the S-V3 line.
fn run_verdict(
    stdin: &[u8],
    arm: impl FnOnce(&[u8]) -> Option<Armed>,
    row: impl FnOnce(Armed) -> String,
    out: &mut dyn std::io::Write,
) -> i32 {
    let Ok(Some(armed)) = catch_unwind(AssertUnwindSafe(|| arm(stdin))) else {
        return 0;
    };
    let text =
        catch_unwind(AssertUnwindSafe(|| row(armed))).unwrap_or_else(|_| UNKNOWN_LINE.to_owned());
    print_message(out, &text);
    0
}

fn arm(stdin: &[u8]) -> Option<Armed> {
    let payload = non_empty_object(stdin)?;
    let session_id = payload
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|s| is_session_id(s))?;
    let path = marker_path(session_id)?;
    let regular = match fs::symlink_metadata(&path) {
        Ok(m) => m.file_type().is_file(),
        // No marker can exist under a non-directory: a bad TMPDIR must not print at every Stop.
        Err(e) if e.kind() == ErrorKind::NotFound || e.raw_os_error() == Some(libc::ENOTDIR) => {
            return None;
        }
        // EACCES and the rest: the marker may be there, so a true line still prints.
        Err(_) => false,
    };
    Some(Armed {
        payload,
        path,
        regular,
    })
}

/// The row's line, removing the marker at S-V6.
fn line(armed: Armed) -> String {
    let Some(tasks) = running(armed.payload.get("background_tasks")) else {
        return UNKNOWN_LINE.to_owned();
    };
    if !tasks.is_empty() {
        return not_stoppable(&tasks);
    }
    let closing = armed
        .payload
        .get("last_assistant_message")
        .and_then(Value::as_str)
        .is_some_and(closes);
    if closing && armed.regular {
        // A failed removal is ignored: the next Stop prints again.
        drop(fs::remove_file(&armed.path));
    }
    NO_TASK_LISTED_LINE.to_owned()
}

/// Every entry's `(id, type)`, flattened and cut; `None` when the array or any entry is
/// unreadable, since a partly printed list would read as the whole list.
fn running(tasks: Option<&Value>) -> Option<Vec<(String, String)>> {
    let field = |entry: &Value, key: &str| -> Option<String> {
        entry
            .get(key)
            .and_then(Value::as_str)
            .map(|s| flatten(s).chars().take(FIELD_CHARS).collect())
    };
    tasks?
        .as_array()?
        .iter()
        .map(|e| Some((field(e, "id")?, field(e, "type")?)))
        .collect()
}

fn not_stoppable(tasks: &[(String, String)]) -> String {
    let listed: Vec<String> = tasks
        .iter()
        .take(LISTED)
        .map(|(id, ty)| format!("{id} {ty}"))
        .collect();
    let mut text = format!(
        "NOT STOPPABLE: {} running: {}",
        tasks.len(),
        listed.join(", ")
    );
    if let Some(more) = tasks.len().checked_sub(LISTED).filter(|k| *k > 0) {
        text.push_str(&format!(", +{more} more"));
    }
    text
}

/// R6's closing match: the message's last line, trimmed of whitespace and [`TRIM`] at both
/// ends, equals [`CLOSING_SENTENCE`] byte for byte.
fn closes(message: &str) -> bool {
    message.lines().next_back().is_some_and(|l| {
        l.trim_matches(|c: char| c.is_whitespace() || TRIM.contains(&c)) == CLOSING_SENTENCE
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Armed, CLOSING_SENTENCE, UNKNOWN_LINE, closes, effective_uid, is_own_marker, run_mark,
        run_verdict,
    };

    fn armed() -> Armed {
        Armed {
            payload: serde_json::Map::new(),
            path: std::path::PathBuf::new(),
            regular: false,
        }
    }

    #[test]
    fn close_mark_panic_in_the_verb_body_ends_in_exit_0() {
        let mut out = Vec::new();
        let code = run_mark(b"{}", |_| panic!("seeded"), &mut out);
        assert_eq!(code, 0);
        let text = String::from_utf8(out).unwrap_or_default();
        assert!(
            text.contains("internal panic") && text.contains("no verdict will print"),
            "{text}"
        );
    }

    #[test]
    fn close_verdict_panic_after_s_v2_prints_the_s_v3_line() {
        let mut out = Vec::new();
        let code = run_verdict(b"{}", |_| Some(armed()), |_| panic!("seeded"), &mut out);
        assert_eq!(code, 0);
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["systemMessage"], UNKNOWN_LINE);
    }

    #[test]
    fn close_verdict_panic_before_s_v2_prints_nothing() {
        let mut out = Vec::new();
        let code = run_verdict(b"{}", |_| panic!("seeded"), |_| String::new(), &mut out);
        assert_eq!(code, 0);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn a_marker_owned_by_another_uid_is_not_this_close_s() {
        let me = effective_uid();
        assert!(is_own_marker(true, me, me));
        assert!(!is_own_marker(true, me.wrapping_add(1), me));
        assert!(!is_own_marker(false, me, me));
    }

    #[test]
    fn the_match_is_the_last_line_only_and_a_final_newline_does_not_matter() {
        assert!(closes(&format!("a\n{CLOSING_SENTENCE}\n")));
        assert!(!closes(&format!("{CLOSING_SENTENCE}\nb")));
        assert!(!closes(""));
    }
}
