//! Printing for `puck retro draw` (R5): header, READ FIRST, DRAWN, THEN, SIGNALS, every
//! line at most 100 characters (`…` replaces the overflow). Text from the tracker and
//! from commits is flattened to one physical line before it reaches this module.

use std::collections::BTreeMap;

use crate::retro_analysis::{Analysis, DRAW_SIZE, ROLLING, Signals, ThenCommit};
use crate::retro_types::{flatten, short};

/// Line cap for every printed line except `next`'s.
pub const LINE_CAP: usize = 100;

/// `line` unchanged when it fits; otherwise its first 99 characters and `…`.
pub fn cap(line: &str) -> String {
    if line.chars().count() <= LINE_CAP {
        line.to_owned()
    } else {
        let mut out: String = line.chars().take(LINE_CAP - 1).collect();
        out.push('…');
        out
    }
}

/// Task minutes -> the token THEN prints.
pub fn duration_token(minutes: Option<i64>) -> String {
    minutes.map_or_else(|| "~?".to_owned(), |m| format!("~{m}m"))
}

fn then_by_item(commits: &[ThenCommit]) -> BTreeMap<&str, &ThenCommit> {
    commits.iter().map(|c| (c.item.as_str(), c)).collect()
}

fn task_ref(task: Option<i64>) -> String {
    task.map_or_else(|| "#?".to_owned(), |t| format!("#{t}"))
}

pub struct ThenTask {
    pub task: Option<i64>,
    pub minutes: Option<i64>,
    pub title: String,
}

pub struct Report<'a> {
    pub run_id: i64,
    pub repo: &'a str,
    pub base: &'a str,
    pub tip: &'a str,
    /// The prior tip, when the chain broke.
    pub chain_broken_from: Option<&'a str>,
    pub analysis: &'a Analysis,
    /// Drawn items in rank order.
    pub drawn: &'a [String],
    pub then_tasks: &'a [ThenTask],
    /// `Some` when an unmoved `main` re-prints a recorded run.
    pub pending: Option<usize>,
    pub signals: &'a Signals,
}

pub fn render(r: &Report<'_>) -> String {
    let a = r.analysis;
    let mut lines: Vec<String> = Vec::new();

    lines.push(format!(
        "RETRO run {} {}..{} in {}",
        r.run_id,
        short(r.base),
        short(r.tip),
        flatten(r.repo)
    ));
    if let Some(prior) = r.chain_broken_from {
        lines.push(format!("CHAIN BROKEN {}", short(prior)));
    }
    lines.push(format!(
        "commits {}, rows scanned {}, rows surfaced {}",
        a.commit_count, a.scanned, a.surfaced_rows
    ));
    lines.push(format!(
        "no-repo {} rows on {} tasks",
        a.no_repo_rows, a.no_repo_tasks
    ));
    lines.push(format!(
        "untagged {}, memory-only {}, near {}",
        a.untagged, a.memory_only, a.near
    ));
    if let Some(n) = r.pending {
        lines.push(format!("PENDING {n}"));
    }

    lines.push(format!("READ FIRST ({})", a.must_read.len()));
    for m in &a.must_read {
        lines.push(format!(
            "{} {} {} {}",
            m.tier.label(),
            m.item,
            task_ref(m.task),
            m.text
        ));
    }

    let pool = a.pool.len();
    let k = r.drawn.len();
    let warn = if k < DRAW_SIZE {
        ", power below PR-8's 89%"
    } else {
        ""
    };
    lines.push(format!("DRAWN: drawn {k} of {pool}{warn}"));
    let by_item = then_by_item(&a.then_commits);
    for item in r.drawn {
        if let Some(c) = by_item.get(item.as_str()) {
            lines.push(format!(
                "DRAWN {} {} {}",
                c.item,
                task_ref(c.task),
                c.subject
            ));
        }
    }

    lines.push(
        "THEN (rest): task time is an estimate from subagent transcripts; excludes the lead"
            .to_owned(),
    );
    lines.push("marks: ! untagged  ^ CONTROL path, tagged routine  * drawn  - none".to_owned());
    for t in r.then_tasks {
        lines.push(format!(
            "{} {} {}",
            task_ref(t.task),
            duration_token(t.minutes),
            t.title
        ));
    }
    for c in &a.then_commits {
        let mut marks = String::new();
        if c.untagged {
            marks.push('!');
        }
        if c.control {
            marks.push('^');
        }
        if r.drawn.contains(&c.item) {
            marks.push('*');
        }
        if marks.is_empty() {
            marks.push('-');
        }
        lines.push(format!("{} {} {}", c.item, marks, c.subject));
    }

    let s = r.signals;
    lines.push("SIGNALS".to_owned());
    lines.push(format!(
        "overturned {} of {} (rolling {ROLLING} drawn)",
        s.overturned, s.of
    ));
    lines.push(format!(
        "unread passes {}, followed by a later run {}",
        s.unread, s.followed
    ));
    if !s.unparseable.is_empty() {
        let ids: Vec<String> = s.unparseable.iter().map(i64::to_string).collect();
        lines.extend(wrap(
            "verdict rows that do not parse, counted as none:",
            &ids,
        ));
    }

    let mut out = String::new();
    for l in lines {
        out.push_str(&cap(&l));
        out.push('\n');
    }
    out
}

/// `head` then `items` comma-joined, broken across lines so none exceeds the cap.
fn wrap(head: &str, items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = head.to_owned();
    for (i, item) in items.iter().enumerate() {
        let piece = if i + 1 < items.len() {
            format!(" {item},")
        } else {
            format!(" {item}")
        };
        if cur.chars().count() + piece.chars().count() > LINE_CAP {
            out.push(std::mem::replace(&mut cur, String::from("  ")));
        }
        cur.push_str(&piece);
    }
    out.push(cur);
    out
}

/// Durations for the THEN task lines: one entry per first-named task.
pub fn then_tasks(
    first_tasks: &[Option<i64>],
    minutes: &BTreeMap<i64, i64>,
    titles: &BTreeMap<i64, String>,
) -> Vec<ThenTask> {
    first_tasks
        .iter()
        .map(|t| match t {
            Some(id) => ThenTask {
                task: Some(*id),
                minutes: minutes.get(id).copied(),
                title: titles
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| "(unknown task)".to_owned()),
            },
            None => ThenTask {
                task: None,
                minutes: None,
                title: "(no task named)".to_owned(),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_keeps_100_and_marks_101_with_an_ellipsis_at_exactly_100() {
        let exact = "e".repeat(100);
        assert_eq!(cap(&exact), exact);
        let over = cap(&"e".repeat(101));
        assert_eq!(over.chars().count(), 100);
        assert!(over.ends_with('…'));
    }

    #[test]
    fn wrap_never_exceeds_the_cap() {
        let ids: Vec<String> = (10_000..10_060).map(|n| n.to_string()).collect();
        for line in wrap("verdict rows:", &ids) {
            assert!(line.chars().count() <= LINE_CAP, "{line}");
        }
    }
}
