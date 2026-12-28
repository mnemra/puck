//! Per-task duration for `puck retro` (R6): an ESTIMATE from this repo's subagent
//! transcripts, never an authoritative figure.
//!
//! Data minimisation (V-DataMinimization): transcripts may hold private text. This module
//! reads a line's `type` and `timestamp`, and for the FIRST user message only, scans
//! its text for the first `#<3-5 digits>`. It keeps timestamps and that one number;
//! no transcript text is stored, printed, logged or passed to `brain`.
//!
//! Sources, and only these: `~/.claude/projects/<E>/*/subagents/agent-*.jsonl` and the
//! same under `<E>--claude-worktrees-*`, where `<E>` is the main checkout's path with
//! `/` and `.` as `-`. A sibling checkout's directory (`<E>-sibling`) is not opened.
//! An unreadable directory or file contributes nothing: the estimate then prints `~?`,
//! which is also what the 30-day cull of old transcripts looks like.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::DateTime;
use serde_json::Value;

use crate::retro_trig::task_numbers;

/// A transcript line longer than this is skipped unread: a tool result can be huge and
/// its timestamp is not worth holding it in memory.
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

/// A gap longer than this between merged timestamps is idle time, not work.
const MAX_GAP_SECS: i64 = 300;

/// Timestamps in `[lo, hi]` (epoch seconds, both inclusive) count.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub lo: i64,
    pub hi: i64,
}

/// `<E>`: the checkout path with `/` and `.` replaced by `-`.
pub fn encode_checkout(checkout: &Path) -> String {
    checkout
        .to_string_lossy()
        .chars()
        .map(|c| if c == '/' || c == '.' { '-' } else { c })
        .collect()
}

fn session_dirs(projects: &Path, enc: &str) -> Vec<PathBuf> {
    let worktree_prefix = format!("{enc}--claude-worktrees-");
    let Ok(entries) = std::fs::read_dir(projects) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name == enc || name.starts_with(&worktree_prefix)
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs
}

fn transcript_files(project_dir: &Path) -> Vec<PathBuf> {
    let Ok(sessions) = std::fs::read_dir(project_dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for session in sessions.filter_map(Result::ok) {
        let Ok(agents) = std::fs::read_dir(session.path().join("subagents")) else {
            continue;
        };
        for f in agents.filter_map(Result::ok) {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.starts_with("agent-") && name.ends_with(".jsonl") {
                files.push(f.path());
            }
        }
    }
    files.sort();
    files
}

/// The first user message's text (a string, or the `text` blocks of an array).
fn user_text(v: &Value) -> String {
    match v.get("message").and_then(|m| m.get("content")) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

enum Next {
    Line,
    TooLong,
    End,
}

/// Reads the next line as BYTES into `buf` (a non-UTF-8 line must not end the file),
/// never holding more than `MAX_LINE_BYTES`; an over-long line is drained and reported.
fn next_line<R: BufRead>(r: &mut R, buf: &mut Vec<u8>) -> std::io::Result<Next> {
    buf.clear();
    let cap = MAX_LINE_BYTES as u64 + 1;
    let n = r.by_ref().take(cap).read_until(b'\n', buf)?;
    if n == 0 {
        return Ok(Next::End);
    }
    if buf.len() > MAX_LINE_BYTES && buf.last() != Some(&b'\n') {
        loop {
            buf.clear();
            let m = r.by_ref().take(cap).read_until(b'\n', buf)?;
            if m == 0 || buf.last() == Some(&b'\n') {
                break;
            }
        }
        buf.clear();
        return Ok(Next::TooLong);
    }
    Ok(Next::Line)
}

/// One transcript: the task it belongs to and its timestamps inside `window`. Stops at
/// the first user message when that names no task in `wanted`.
fn read_transcript(path: &Path, window: Window, wanted: &BTreeSet<i64>) -> (Option<i64>, Vec<i64>) {
    let Ok(file) = File::open(path) else {
        return (None, Vec::new());
    };
    let mut reader = BufReader::new(file);
    let mut buf = Vec::new();
    let mut task = None;
    let mut seen_user = false;
    let mut stamps = Vec::new();
    // A read error ends the file, like EOF: the estimate is then low, never invented.
    while let Ok(next) = next_line(&mut reader, &mut buf) {
        match next {
            Next::End => break,
            Next::TooLong => continue,
            Next::Line => {}
        }
        let Ok(v) = serde_json::from_slice::<Value>(&buf) else {
            continue;
        };
        if !seen_user && v.get("type").and_then(Value::as_str) == Some("user") {
            seen_user = true;
            task = task_numbers(&user_text(&v)).into_iter().next();
            if !task.is_some_and(|t| wanted.contains(&t)) {
                return (task, Vec::new());
            }
        }
        if let Some(secs) = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
            .map(|d| d.timestamp())
            && secs >= window.lo
            && secs <= window.hi
        {
            stamps.push(secs);
        }
    }
    (task, stamps)
}

/// True when the file was last modified before the window opened: it cannot hold a
/// timestamp inside it.
fn older_than(file: &Path, window: Window) -> bool {
    std::fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .is_some_and(|d| i64::try_from(d.as_secs()).is_ok_and(|secs| secs < window.lo))
}

/// Sum of the gaps of at most 300 s between consecutive merged timestamps.
fn active_seconds(stamps: &[i64]) -> i64 {
    let mut sorted = stamps.to_vec();
    sorted.sort_unstable();
    sorted
        .windows(2)
        .map(|w| match w {
            [a, b] => b - a,
            _ => 0,
        })
        .filter(|gap| *gap <= MAX_GAP_SECS)
        .sum()
}

/// Minutes (rounded to the nearest) per task in `tasks`; a task with fewer than two
/// timestamps in the window has no entry.
pub fn task_minutes(
    home: Option<&Path>,
    checkout: &Path,
    tasks: &BTreeSet<i64>,
    window: Window,
) -> BTreeMap<i64, i64> {
    let Some(home) = home else {
        return BTreeMap::new();
    };
    let projects = home.join(".claude").join("projects");
    let mut by_task: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for dir in session_dirs(&projects, &encode_checkout(checkout)) {
        for file in transcript_files(&dir) {
            if older_than(&file, window) {
                continue;
            }
            let (task, stamps) = read_transcript(&file, window, tasks);
            if let Some(t) = task.filter(|t| tasks.contains(t)) {
                by_task.entry(t).or_default().extend(stamps);
            }
        }
    }
    by_task
        .into_iter()
        .filter(|(_, s)| s.len() >= 2)
        .map(|(t, s)| (t, (active_seconds(&s) + 30) / 60))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkout_encoding_replaces_slash_and_dot() {
        assert_eq!(encode_checkout(Path::new("/a/b.c/d")), "-a-b-c-d");
    }

    #[test]
    fn gaps_over_300_seconds_are_dropped_and_exactly_300_counts() {
        assert_eq!(active_seconds(&[0, 300, 601]), 300);
        assert_eq!(active_seconds(&[0, 120, 180, 240, 300, 1200]), 300);
        assert_eq!(active_seconds(&[5]), 0);
    }
}
