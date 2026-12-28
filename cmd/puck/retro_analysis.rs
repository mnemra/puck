//! The mechanical middle of `puck retro`: a run's rows and commits in, classified items
//! out (R3, R4), the keyed draw (R7) and the verdict signals (R8). No I/O: callers pass
//! in what `brain` and git returned, so the same function re-derives a recorded run.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::NaiveDateTime;
use sha2::{Digest, Sha256};

use crate::retro_brain::{RUN_TYPE, TaskInfo, VERDICT_TYPE};
use crate::retro_git::CommitInfo;
use crate::retro_trig::{self, RetroValue};
use crate::retro_types::{Row, RunRecord, Tier, VerdictRecord, flatten};

/// How many items a run draws from its pool (PR-8).
pub const DRAW_SIZE: usize = 10;
/// The overturned rate is computed over this many newest drawn items with a verdict.
pub const ROLLING: usize = 30;

/// Where the row window starts. Both end at `Inputs::upper_id`.
#[derive(Debug, Clone, Copy)]
pub enum Lower {
    /// Later runs: ids above the prior run's `max_activity_id`.
    AfterId(i64),
    /// First run: `created_at` at or after this UTC epoch second.
    SinceSecs(i64),
}

pub struct Inputs<'a> {
    pub repo: &'a str,
    pub commits: Vec<CommitInfo>,
    pub rows: &'a [Row],
    pub tasks: &'a HashMap<i64, TaskInfo>,
    pub lower: Lower,
    pub upper_id: i64,
}

/// One READ FIRST line before rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MustItem {
    pub item: String,
    pub tier: Tier,
    pub task: Option<i64>,
    pub text: String,
}

/// A THEN commit that is not memory-only: a pool member.
#[derive(Debug, Clone)]
pub struct ThenCommit {
    pub item: String,
    pub subject: String,
    pub task: Option<i64>,
    /// No valid `Retro:` line.
    pub untagged: bool,
    /// A CONTROL path, cleared by `Retro: routine`.
    pub control: bool,
}

pub struct Analysis {
    pub commit_count: usize,
    pub scanned: usize,
    pub surfaced_rows: usize,
    pub no_repo_rows: usize,
    pub no_repo_tasks: usize,
    pub near: usize,
    pub untagged: usize,
    pub memory_only: usize,
    pub must_read: Vec<MustItem>,
    pub then_commits: Vec<ThenCommit>,
    pub pool: Vec<String>,
    /// First-named task of every commit in range, distinct, in first-seen order;
    /// `None` is the `#?` line.
    pub first_tasks: Vec<Option<i64>>,
    /// Tasks any commit in range names (all of them, not only the first).
    pub named: BTreeSet<i64>,
    /// Every commit in range by item: its flattened subject and first-named task.
    pub commit_text: BTreeMap<String, (String, Option<i64>)>,
}

fn created_secs(row: &Row) -> Option<i64> {
    NaiveDateTime::parse_from_str(&row.created_at, "%Y-%m-%d %H:%M:%S")
        .ok()
        .map(|d| d.and_utc().timestamp())
}

fn in_window(row: &Row, lower: Lower, upper_id: i64) -> bool {
    row.id <= upper_id
        && match lower {
            Lower::AfterId(n) => row.id > n,
            // A created_at that does not parse is read rather than dropped.
            Lower::SinceSecs(s) => created_secs(row).is_none_or(|t| t >= s),
        }
}

fn own_target_type(row: &Row) -> bool {
    matches!(row.target_type.as_deref(), Some(RUN_TYPE | VERDICT_TYPE))
}

/// R3: a task is in scope when it belongs to this repo or a commit in range names it.
pub struct Scope<'a> {
    repo: &'a str,
    tasks: &'a HashMap<i64, TaskInfo>,
    named: &'a BTreeSet<i64>,
}

impl Scope<'_> {
    fn contains(&self, task: i64) -> bool {
        self.named.contains(&task)
            || self
                .tasks
                .get(&task)
                .is_some_and(|t| t.repo.as_deref() == Some(self.repo))
    }

    /// No task, or a task the tracker knows no repo for.
    fn without_repo(&self, task: Option<i64>) -> bool {
        task.is_none_or(|t| self.tasks.get(&t).is_none_or(|i| i.repo.is_none()))
    }
}

/// Text of a READ FIRST row: the summary's first line, from `verbatim:` when that
/// marker starts inside the first 60 characters.
pub fn row_text(summary: Option<&str>) -> String {
    let Some(s) = summary else {
        return "(no summary)".to_owned();
    };
    let start = s
        .find("verbatim:")
        .filter(|at| s.get(..*at).is_some_and(|head| head.chars().count() < 60))
        .unwrap_or(0);
    let line = s.get(start..).unwrap_or(s).lines().next().unwrap_or("");
    let line = flatten(line);
    if line.is_empty() {
        "(no summary)".to_owned()
    } else {
        line
    }
}

pub fn analyze(inp: &Inputs<'_>) -> Analysis {
    struct Fact<'c> {
        info: &'c CommitInfo,
        tier: Option<Tier>,
        tagged: bool,
        first_task: Option<i64>,
        memory_only: bool,
        control: bool,
    }
    let facts: Vec<Fact<'_>> = inp
        .commits
        .iter()
        .map(|c| {
            let values = retro_trig::retro_values(&c.message);
            let nums = retro_trig::task_numbers(&c.subject);
            Fact {
                info: c,
                tier: retro_trig::commit_tier(&c.paths, &values),
                tagged: !values.is_empty(),
                first_task: nums.first().copied(),
                memory_only: retro_trig::memory_only(&c.paths),
                control: c.paths.iter().any(|p| retro_trig::is_control_path(p))
                    && values.contains(&RetroValue::Routine),
            }
        })
        .collect();

    let named: BTreeSet<i64> = inp
        .commits
        .iter()
        .flat_map(|c| retro_trig::task_numbers(&c.subject))
        .collect();
    let scope = Scope {
        repo: inp.repo,
        tasks: inp.tasks,
        named: &named,
    };

    // (tier, kind: rows before commits, order within kind) -> sorted into print order.
    let mut keyed: Vec<((Tier, u8, i64), MustItem)> = Vec::new();
    let (mut scanned, mut surfaced_rows, mut near) = (0, 0, 0);
    let mut no_repo_rows = 0;
    let mut no_repo_tasks: BTreeSet<Option<i64>> = BTreeSet::new();
    for row in inp
        .rows
        .iter()
        .filter(|r| in_window(r, inp.lower, inp.upper_id) && !own_target_type(r))
    {
        let tier = retro_trig::row_tier(&row.action);
        match row.task_id.filter(|t| scope.contains(*t)) {
            Some(task) => {
                scanned += 1;
                if let Some(tier) = tier {
                    surfaced_rows += 1;
                    keyed.push((
                        (tier, 0, row.id),
                        MustItem {
                            item: format!("a:{}", row.id),
                            tier,
                            task: Some(task),
                            text: row_text(row.summary.as_deref()),
                        },
                    ));
                } else if retro_trig::is_near(&row.action) {
                    near += 1;
                }
            }
            None => {
                if tier.is_some() && scope.without_repo(row.task_id) {
                    no_repo_rows += 1;
                    no_repo_tasks.insert(row.task_id);
                }
            }
        }
    }

    let mut then_commits = Vec::new();
    let (mut untagged, mut memory_only) = (0, 0);
    for (order, f) in (0_i64..).zip(&facts) {
        if let Some(tier) = f.tier {
            keyed.push((
                (tier, 1, order),
                MustItem {
                    item: f.info.item.clone(),
                    tier,
                    task: f.first_task,
                    text: flatten(&f.info.subject),
                },
            ));
        } else if f.memory_only {
            memory_only += 1;
        } else {
            let is_untagged = !f.tagged;
            if is_untagged {
                untagged += 1;
            }
            then_commits.push(ThenCommit {
                item: f.info.item.clone(),
                subject: flatten(&f.info.subject),
                task: f.first_task,
                untagged: is_untagged,
                control: f.control,
            });
        }
    }
    keyed.sort_by_key(|(k, _)| *k);

    let mut first_tasks: Vec<Option<i64>> = Vec::new();
    for f in &facts {
        if !first_tasks.contains(&f.first_task) {
            first_tasks.push(f.first_task);
        }
    }

    Analysis {
        commit_count: facts.len(),
        scanned,
        surfaced_rows,
        no_repo_rows,
        no_repo_tasks: no_repo_tasks.len(),
        near,
        untagged,
        memory_only,
        must_read: keyed.into_iter().map(|(_, m)| m).collect(),
        pool: then_commits.iter().map(|t| t.item.clone()).collect(),
        then_commits,
        first_tasks,
        named,
        commit_text: facts
            .iter()
            .map(|f| {
                (
                    f.info.item.clone(),
                    (flatten(&f.info.subject), f.first_task),
                )
            })
            .collect(),
    }
}

/// PENDING: in-scope rows logged above `after_id` that would fire READ FIRST.
pub fn pending(
    repo: &str,
    rows: &[Row],
    tasks: &HashMap<i64, TaskInfo>,
    named: &BTreeSet<i64>,
    after_id: i64,
) -> usize {
    let scope = Scope { repo, tasks, named };
    rows.iter()
        .filter(|r| r.id > after_id && !own_target_type(r))
        .filter(|r| r.task_id.is_some_and(|t| scope.contains(t)))
        .filter(|r| retro_trig::row_tier(&r.action).is_some())
        .count()
}

/// Items by ascending hex of sha256 of `<seed>|<item>`: re-derivable from a run row's
/// `seed` and `pool[]` alone.
pub fn rank(seed: &str, pool: &[String]) -> Vec<String> {
    let mut keyed: Vec<(String, &String)> = pool
        .iter()
        .map(|item| {
            let digest = Sha256::digest(format!("{seed}|{item}").as_bytes());
            let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            (hex, item)
        })
        .collect();
    keyed.sort();
    keyed.into_iter().map(|(_, i)| i.clone()).collect()
}

pub fn draw(seed: &str, pool: &[String]) -> Vec<String> {
    rank(seed, pool).into_iter().take(DRAW_SIZE).collect()
}

pub struct Signals {
    pub overturned: usize,
    pub of: usize,
    pub unread: usize,
    /// Unread runs a later run followed.
    pub followed: usize,
    /// Verdict rows that do not parse, each counting as no verdict.
    pub unparseable: Vec<i64>,
}

/// `runs` oldest first; `bad` is every `retro-verdict` row that did not parse.
pub fn signals(runs: &[RunRecord], verdicts: &[VerdictRecord], bad: &[Row]) -> Signals {
    // The highest row id governs an item's verdict.
    let mut governing: HashMap<(i64, &str), (i64, bool)> = HashMap::new();
    for v in verdicts {
        let overturned = v.verdict == crate::retro_types::Verdict::Overturned;
        let slot = governing
            .entry((v.run_id, v.item.as_str()))
            .or_insert((v.row_id, overturned));
        if v.row_id >= slot.0 {
            *slot = (v.row_id, overturned);
        }
    }
    // Newest first: highest run id, then lowest rank within the run.
    let (mut of, mut overturned) = (0, 0);
    'runs: for run in runs.iter().rev() {
        for item in &run.drawn {
            if of == ROLLING {
                break 'runs;
            }
            if let Some((_, over)) = governing.get(&(run.id, item.as_str())) {
                of += 1;
                if *over {
                    overturned += 1;
                }
            }
        }
    }
    let with_verdict: BTreeSet<i64> = verdicts.iter().map(|v| v.run_id).collect();
    let run_ids: BTreeSet<i64> = runs.iter().map(|r| r.id).collect();
    let unread_idx: Vec<usize> = runs
        .iter()
        .enumerate()
        // A run with nothing to read cannot go unread, and could never be cleared.
        .filter(|(_, r)| !r.must_read.is_empty() || !r.drawn.is_empty())
        .filter(|(_, r)| !with_verdict.contains(&r.id))
        .map(|(i, _)| i)
        .collect();
    let last = runs.len().saturating_sub(1);
    Signals {
        overturned,
        of,
        unread: unread_idx.len(),
        followed: unread_idx.iter().filter(|i| **i < last).count(),
        unparseable: bad
            .iter()
            .filter(|r| r.target_id.is_none_or(|t| run_ids.contains(&t)))
            .map(|r| r.id)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_is_the_ascending_hex_of_sha256_over_seed_pipe_item() {
        let pool: Vec<String> = ["c:aaa", "c:bbb", "c:ccc"].map(String::from).to_vec();
        let a = rank("s", &pool);
        let mut again = pool.clone();
        again.reverse();
        assert_eq!(a, rank("s", &again), "input order does not matter");
        assert_ne!(a, rank("t", &pool), "the seed keys the order");
        assert_eq!(draw("s", &pool).len(), 3);
    }

    #[test]
    fn a_verbatim_marker_starts_the_text_only_inside_the_first_60_characters() {
        assert_eq!(
            row_text(Some("lead verbatim: exact words\nmore")),
            "verbatim: exact words"
        );
        let late = format!("{} verbatim: late", "x".repeat(70));
        assert!(row_text(Some(&late)).starts_with("xxxx"));
        assert_eq!(row_text(None), "(no summary)");
    }

    fn row(id: i64, action: &str, task: Option<i64>) -> Row {
        Row {
            id,
            action: action.into(),
            task_id: task,
            target_type: None,
            target_id: None,
            summary: Some("s".into()),
            created_at: "2026-01-01 00:00:00".into(),
        }
    }

    #[test]
    fn pending_counts_only_in_scope_rows_that_fire() {
        let info = |repo: &str| TaskInfo {
            repo: Some(repo.to_owned()),
            title: "t".to_owned(),
        };
        let tasks = HashMap::from([(1, info("fx")), (2, info("other"))]);
        let rows = vec![
            row(5, "parked", Some(1)),
            row(6, "ruling", Some(1)),
            row(7, "parked", Some(2)),
            row(8, "parked", None),
            row(2, "parked", Some(1)),
        ];
        assert_eq!(pending("fx", &rows, &tasks, &BTreeSet::new(), 4), 1);
    }
}
