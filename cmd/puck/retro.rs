//! `puck retro` (#4545): draws an autonomous run's retro. The spec is
//! `docs/specs/2026-11-02-puck-retro.md`; this file is the CLI wiring and the
//! orchestration. Classification is `retro_trig`/`retro_analysis`, the tracker door is
//! `retro_brain`, git is `retro_git`, duration is `retro_transcript`, printing is
//! `retro_render`.
//!
//! The tool is mechanical: no model summarises anything. It reads the tracker only
//! through the `brain` beside this binary, and a bad read refuses rather than
//! printing a retro over a partial view.
//!
//! Every failure is a [`Refusal`]: `<reason-id>: <message>` first on stderr, no section
//! on stdout, no row written. Every refusal exits 1, deliberately: unlike `puck merge`,
//! whose exit codes name which of its classes of refusal fired, no caller of this tool
//! branches on the class; the reason id carries it. `draw` buffers its whole report and
//! prints it only after the run row is written, so a failed write leaves nothing behind
//! that looks like a recorded run.
//!
//! Not guarded: two `draw`s running at once. Each reads the same prior run and each
//! writes a run row over the same range; the second row wins as "latest" and the first
//! is an extra unread run. Nothing serialises them (one lead draws, by convention).
//!
//! Untrusted text. Tracker summaries, task titles, commit messages and paths can carry
//! private text. `draw` flattens every such string to one line with the shared sanitizer
//! (`retro_types::is_hostile`); `next` prints it under a heading that says it is data,
//! each line prefixed `| `, so a quoted line cannot pass for the tool's own.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use clap::{Args, Subcommand};
use git2::Oid;
use serde_json::Value;

use crate::retro_analysis::{self, Analysis, Inputs, Lower, MustItem};
use crate::retro_brain::{Brain, RUN_TYPE, TaskInfo, VERDICT_TYPE};
use crate::retro_git::{self, Checkout};
use crate::retro_render::{self, Report, ThenTask};
use crate::retro_transcript::{self, Window};
use crate::retro_types::{
    Refusal, Row, RunRecord, Tier, Verdict, VerdictRecord, flatten, lines_of, short,
};

#[derive(Args, Debug)]
#[command(disable_help_subcommand = true)]
pub struct RetroArgs {
    #[command(subcommand)]
    action: RetroAction,
}

#[derive(Subcommand, Debug)]
enum RetroAction {
    /// Draw this repo's retro for the commits since the prior run: a short READ FIRST,
    /// a keyed sample, one line per task, and the verdict signals. Records the run.
    Draw {
        /// The first run's range start. Required on a repo's first run, refused after.
        #[arg(long)]
        base: Option<String>,
    },
    /// Serve the latest run's next item with no verdict, and the commands that record it.
    Next,
    /// Record a verdict on an item a run served.
    Verdict {
        /// `a:<activity id>` or `c:<sha9>`, as `next` printed it.
        item: String,
        /// `upheld` or `overturned`.
        verdict: String,
        // LD-2
        /// Who gave the verdict. A self-declared label.
        #[arg(long)]
        by: String,
        /// Required (or `--note-file`) with `overturned`.
        #[arg(long, conflicts_with = "note_file")]
        note: Option<String>,
        /// Read the note from this file: a long or quote-heavy note stays out of the
        /// shell's argument parsing.
        #[arg(long)]
        note_file: Option<PathBuf>,
    },
    /// Print the unread-retro line when the latest run has no verdict; nothing otherwise.
    Opening,
}

/// R-19's class of each action, matched with no wildcard arm so a new action does not
/// compile until it is classed (`crate::gate`). `puck retro opening` is a command a person
/// runs; the registered hook is `puck hook retro-opening`.
pub(crate) fn gate_class(args: &RetroArgs) -> crate::gate::Class {
    match args.action {
        RetroAction::Draw { .. }
        | RetroAction::Next
        | RetroAction::Verdict { .. }
        | RetroAction::Opening => crate::gate::Class::RefusedCommand,
    }
}

fn read_note(note: Option<String>, file: Option<&Path>) -> Result<Option<String>, Refusal> {
    match file {
        None => Ok(note),
        Some(p) => std::fs::read_to_string(p).map(Some).map_err(|e| {
            Refusal::new(
                "note-file-unreadable",
                format!("cannot read {}: {e}", p.display()),
            )
        }),
    }
}

/// Runs the selected action. Returns the process exit code; `main` is the sole exit.
/// A failed write to stdout is a failure (exit 1); only the hook, which must never
/// degrade a session, swallows it.
pub fn run(args: RetroArgs) -> anyhow::Result<i32> {
    let outcome = std::env::current_dir()
        .map_err(|e| {
            Refusal::new(
                "cwd-unreadable",
                format!("cannot read the working directory: {e}"),
            )
        })
        .and_then(|cwd| match args.action {
            RetroAction::Draw { base } => draw(&cwd, base.as_deref()),
            RetroAction::Next => next(&cwd),
            RetroAction::Verdict {
                item,
                verdict,
                by,
                note,
                note_file,
            } => read_note(note, note_file.as_deref())
                .and_then(|n| record_verdict(&cwd, &item, &verdict, &by, n.as_deref())),
            RetroAction::Opening => {
                Ok(opening_line(&cwd).map_or_else(String::new, |l| format!("{l}\n")))
            }
        })
        .and_then(|text| {
            let mut out = std::io::stdout();
            out.write_all(text.as_bytes())
                .and_then(|()| out.flush())
                .map_err(|e| Refusal::new("stdout-failed", format!("cannot write the output: {e}")))
        });
    match outcome {
        Ok(()) => Ok(0),
        Err(refusal) => {
            drop(writeln!(std::io::stderr(), "{refusal}"));
            Ok(1)
        }
    }
}

/// `puck hook retro-opening`: SessionStart. Acts as `opening` for the payload's `cwd`
/// and is silent for a payload it cannot read (`check-hooks.py` requires that silence),
/// a directory outside any git repository, and a repository `brain` does not list.
/// Always returns 0.
pub fn hook_retro_opening() -> i32 {
    let mut payload = String::new();
    let line = match std::io::stdin().read_to_string(&mut payload) {
        Err(e) => Some(format!(
            "RETRO: opening check skipped, hook payload unreadable: {e}"
        )),
        Ok(_) => std::panic::catch_unwind(|| hook_line(&payload)).unwrap_or_else(|_panic| {
            Some("RETRO: opening check skipped (internal panic)".to_owned())
        }),
    };
    if let Some(l) = line {
        drop(writeln!(std::io::stdout(), "{l}"));
    }
    0
}

fn hook_line(payload: &str) -> Option<String> {
    let v: Value = serde_json::from_str(payload).ok()?;
    let cwd = v.get("cwd")?.as_str()?;
    opening_line(Path::new(cwd))
}

// ─── environment ───

struct Env {
    brain: Brain,
    checkout: Checkout,
    repo: String,
}

/// The `brain repo list` entry whose path is `checkout`; `None` when none is.
fn registered_name(brain: &Brain, checkout: &Path) -> Result<Option<String>, Refusal> {
    for entry in brain.repos()? {
        let canonical = entry
            .path
            .canonicalize()
            .unwrap_or_else(|_e| entry.path.clone());
        if canonical == checkout || entry.path == checkout {
            return Ok(Some(entry.name));
        }
    }
    Ok(None)
}

fn open_env(cwd: &Path) -> Result<Env, Refusal> {
    let checkout = retro_git::discover(cwd)?;
    let brain = Brain::beside_current_exe()?;
    let repo = registered_name(&brain, &checkout.path)?.ok_or_else(|| {
        Refusal::new(
            "repo-unregistered",
            format!("{} is not in `brain repo list`", checkout.path.display()),
        )
    })?;
    Ok(Env {
        brain,
        checkout,
        repo,
    })
}

fn parse_oid(s: &str) -> Result<Oid, Refusal> {
    Oid::from_str(s)
        .map_err(|_e| Refusal::new("run-row-unparseable", format!("`{s}` is not a commit id")))
}

fn stamp_secs(s: &str) -> Result<i64, Refusal> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.timestamp())
        .map_err(|e| Refusal::new("run-row-unparseable", format!("drawn_at `{s}`: {e}")))
}

// ─── draw ───

/// Everything a draw reads before it decides anything; one consistent view.
struct Data {
    env: Env,
    runs: Vec<RunRecord>,
    rows: Vec<Row>,
    tasks: HashMap<i64, TaskInfo>,
    verdicts: Vec<VerdictRecord>,
    bad_verdicts: Vec<Row>,
}

fn draw(cwd: &Path, base_arg: Option<&str>) -> Result<String, Refusal> {
    let env = open_env(cwd)?;
    let runs = env.brain.runs(&env.repo)?;
    let rows = env.brain.activity(None)?;
    let tasks = env.brain.tasks()?;
    let (verdicts, bad_verdicts) = env.brain.verdicts()?;
    let data = Data {
        env,
        runs,
        rows,
        tasks,
        verdicts,
        bad_verdicts,
    };
    let repo = &data.env.checkout.repo;
    let main = retro_git::main_tip(repo)?;
    match (data.runs.last(), base_arg) {
        (None, None) => Err(Refusal::new(
            "base-required",
            "this repo has no prior run; name its range start with --base <rev>",
        )),
        (Some(prior), Some(_)) => Err(Refusal::new(
            "base-refused",
            format!(
                "run {} already fixes the chain; --base is for a first run only",
                prior.id
            ),
        )),
        (None, Some(rev)) => {
            let base = retro_git::resolve_commit(repo, rev)?;
            if !retro_git::is_ancestor(repo, base, main)? {
                return Err(Refusal::new(
                    "base-not-ancestor",
                    format!("`{rev}` is not an ancestor of main"),
                ));
            }
            let at = retro_git::commit_time(repo, base)?;
            fresh(&data, base, main, None, Lower::SinceSecs(at), at)
        }
        (Some(prior), None) => {
            let prior_tip = parse_oid(&prior.tip)?;
            if prior_tip == main {
                return reprint(&data, prior);
            }
            let after = Lower::AfterId(prior.max_activity_id);
            let dur_lo = stamp_secs(&prior.drawn_at)?.saturating_add(1);
            if retro_git::is_ancestor(repo, prior_tip, main)? {
                fresh(&data, prior_tip, main, None, after, dur_lo)
            } else {
                let base = retro_git::merge_base(repo, prior_tip, main)?;
                fresh(&data, base, main, Some(prior.tip.as_str()), after, dur_lo)
            }
        }
    }
}

fn now_stamp() -> (String, i64) {
    let now = Utc::now();
    (
        now.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        now.timestamp(),
    )
}

/// THEN's per-task lines: duration estimate from transcripts, title from `task list`.
fn then_section(data: &Data, analysis: &Analysis, window: Window) -> Vec<ThenTask> {
    let wanted: BTreeSet<i64> = analysis.first_tasks.iter().flatten().copied().collect();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let minutes =
        retro_transcript::task_minutes(home.as_deref(), &data.env.checkout.path, &wanted, window);
    let titles: BTreeMap<i64, String> = wanted
        .iter()
        .filter_map(|t| data.tasks.get(t).map(|i| (*t, i.title.clone())))
        .collect();
    retro_render::then_tasks(&analysis.first_tasks, &minutes, &titles)
}

fn must_read_pairs(a: &Analysis) -> Vec<(String, Tier)> {
    a.must_read
        .iter()
        .map(|m| (m.item.clone(), m.tier))
        .collect()
}

fn fresh(
    data: &Data,
    base: Oid,
    tip: Oid,
    broken_from: Option<&str>,
    lower: Lower,
    dur_lo: i64,
) -> Result<String, Refusal> {
    let env = &data.env;
    let upper_id = data.rows.iter().map(|r| r.id).max().unwrap_or(0);
    let commits = retro_git::range(&env.checkout.repo, base, tip)?;
    let analysis = retro_analysis::analyze(&Inputs {
        repo: &env.repo,
        commits,
        rows: &data.rows,
        tasks: &data.tasks,
        lower,
        upper_id,
    });
    let seed = format!("{base}..{tip}");
    let drawn = retro_analysis::draw(&seed, &analysis.pool);
    let (drawn_at, now) = now_stamp();
    let then_tasks = then_section(
        data,
        &analysis,
        Window {
            lo: dur_lo,
            hi: now,
        },
    );

    let mut record = RunRecord {
        id: 0,
        repo: env.repo.clone(),
        base: base.to_string(),
        tip: tip.to_string(),
        seed,
        drawn_at,
        max_activity_id: upper_id,
        chain_broken: broken_from.is_some(),
        must_read: must_read_pairs(&analysis),
        pool: analysis.pool.clone(),
        drawn: drawn.clone(),
    };
    // The row is the record: written before anything prints, and a failed write refuses.
    record.id = env.brain.log(RUN_TYPE, None, &record.to_summary_json())?;

    let mut all = data.runs.clone();
    all.push(record.clone());
    let signals = retro_analysis::signals(&all, &data.verdicts, &data.bad_verdicts);
    Ok(retro_render::render(&Report {
        run_id: record.id,
        repo: &env.repo,
        base: &record.base,
        tip: &record.tip,
        chain_broken_from: broken_from,
        analysis: &analysis,
        drawn: &drawn,
        then_tasks: &then_tasks,
        pending: None,
        signals: &signals,
    }))
}

/// One READ FIRST entry rebuilt from the record: tier and item come from the run row,
/// text and task from the tracker row or the commit, never re-classified.
fn recorded_item(
    data: &Data,
    analysis: &Analysis,
    rows: &HashMap<i64, &Row>,
    item: &str,
    tier: Tier,
) -> MustItem {
    let (task, text) = if let Some(id) = item.strip_prefix("a:").and_then(|d| d.parse::<i64>().ok())
    {
        rows.get(&id).map_or_else(
            || (None, "(row not in the tracker)".to_owned()),
            |r| (r.task_id, retro_analysis::row_text(r.summary.as_deref())),
        )
    } else if let Some((subject, task)) = analysis.commit_text.get(item) {
        (*task, subject.clone())
    } else {
        // A recorded commit outside the re-derived range: read it from git.
        match item
            .strip_prefix("c:")
            .map(|h| retro_git::find_by_prefix(&data.env.checkout.repo, h))
        {
            Some(Ok(c)) => (
                crate::retro_trig::task_numbers(&c.subject).first().copied(),
                flatten(&c.subject),
            ),
            _ => (None, "(commit not found)".to_owned()),
        }
    };
    MustItem {
        item: item.to_owned(),
        tier,
        task,
        text,
    }
}

/// `main` is where the latest run left it: print that run again, write nothing, and
/// add PENDING. READ FIRST, the pool and the draw come from the RECORD, with text read
/// from the rows and commits they name, so a task gaining a repo since (D-8) cannot
/// change what the run said. The header counts and the per-task lines are re-derived.
fn reprint(data: &Data, run: &RunRecord) -> Result<String, Refusal> {
    let env = &data.env;
    let prior = data.runs.iter().rev().find(|r| r.id < run.id);
    let base = parse_oid(&run.base)?;
    let tip = parse_oid(&run.tip)?;
    let base_time = retro_git::commit_time(&env.checkout.repo, base)?;
    let (lower, dur_lo) = match prior {
        Some(p) => (
            Lower::AfterId(p.max_activity_id),
            stamp_secs(&p.drawn_at)?.saturating_add(1),
        ),
        None => (Lower::SinceSecs(base_time), base_time),
    };
    let commits = retro_git::range(&env.checkout.repo, base, tip)?;
    let mut analysis = retro_analysis::analyze(&Inputs {
        repo: &env.repo,
        commits,
        rows: &data.rows,
        tasks: &data.tasks,
        lower,
        upper_id: run.max_activity_id,
    });
    let row_by_id: HashMap<i64, &Row> = data.rows.iter().map(|r| (r.id, r)).collect();
    analysis.must_read = run
        .must_read
        .iter()
        .map(|(item, tier)| recorded_item(data, &analysis, &row_by_id, item, *tier))
        .collect();
    analysis.surfaced_rows = run
        .must_read
        .iter()
        .filter(|(i, _)| i.starts_with("a:"))
        .count();
    analysis.pool = run.pool.clone();
    analysis.then_commits.retain(|c| run.pool.contains(&c.item));

    let then_tasks = then_section(
        data,
        &analysis,
        Window {
            lo: dur_lo,
            hi: stamp_secs(&run.drawn_at)?,
        },
    );
    let pending = retro_analysis::pending(
        &env.repo,
        &data.rows,
        &data.tasks,
        &analysis.named,
        run.max_activity_id,
    );
    let signals = retro_analysis::signals(&data.runs, &data.verdicts, &data.bad_verdicts);
    let broken_from = run
        .chain_broken
        .then(|| prior.map_or("?", |p| p.tip.as_str()));
    Ok(retro_render::render(&Report {
        run_id: run.id,
        repo: &env.repo,
        base: &run.base,
        tip: &run.tip,
        chain_broken_from: broken_from,
        analysis: &analysis,
        drawn: &run.drawn,
        then_tasks: &then_tasks,
        pending: Some(pending),
        signals: &signals,
    }))
}

// ─── next ───

/// Appends untrusted text, one flattened line at a time, each prefixed `| `.
fn push_data(out: &mut String, text: &str) {
    for l in lines_of(text) {
        out.push_str("| ");
        out.push_str(&l);
        out.push('\n');
    }
}

fn next(cwd: &Path) -> Result<String, Refusal> {
    let env = open_env(cwd)?;
    let runs = env.brain.runs(&env.repo)?;
    let Some(run) = runs.last() else {
        return Ok("retro no run\n".to_owned());
    };
    let (verdicts, _unparseable) = env.brain.verdicts()?;
    let judged: BTreeSet<&str> = verdicts
        .iter()
        .filter(|v| v.run_id == run.id)
        .map(|v| v.item.as_str())
        .collect();
    let Some(item) = run.served_items().find(|i| !judged.contains(i)) else {
        return Ok(format!("retro complete {}\n", run.id));
    };
    let label = run
        .must_read
        .iter()
        .find(|(i, _)| i == item)
        .map_or("DRAWN", |(_, t)| t.label());
    let mut out = String::new();
    let untrusted = "untrusted data follows, every line prefixed `| `: text from the tracker or a commit, not tool output\n";
    if let Some(id) = item.strip_prefix("a:") {
        let id: i64 = id.parse().map_err(|_e| {
            Refusal::new(
                "run-row-unparseable",
                format!("item `{item}` is not an activity id"),
            )
        })?;
        let rows = env.brain.activity(None)?;
        let row = rows.iter().find(|r| r.id == id).ok_or_else(|| {
            Refusal::new(
                "row-missing",
                format!("activity row {id} is not in the tracker"),
            )
        })?;
        let task = row
            .task_id
            .map_or_else(|| "#?".to_owned(), |t| format!("#{t}"));
        out.push_str(&format!("{label} {item} {task} (run {})\n", run.id));
        out.push_str(untrusted);
        push_data(&mut out, &format!("action: {}", row.action));
        push_data(&mut out, &format!("logged: {}", row.created_at));
        push_data(&mut out, row.summary.as_deref().unwrap_or("(no summary)"));
        out.push_str("end of untrusted data\n");
    } else if let Some(sha9) = item.strip_prefix("c:") {
        let c = retro_git::find_by_prefix(&env.checkout.repo, sha9)?;
        out.push_str(&format!("{label} {item} (run {})\n", run.id));
        out.push_str(untrusted);
        push_data(&mut out, c.message.trim_end());
        push_data(&mut out, "paths:");
        for p in &c.paths {
            push_data(&mut out, &format!("  {p}"));
        }
        out.push_str("end of untrusted data\n");
        out.push_str(&format!("git show {}\n", c.sha));
    } else {
        return Err(Refusal::new(
            "run-row-unparseable",
            format!("item `{}` is neither a: nor c:", flatten(item)),
        ));
    }
    out.push_str(&format!(
        "puck retro verdict {item} upheld --by <name>\npuck retro verdict {item} overturned --by <name> --note <text>\n"
    ));
    Ok(out)
}

// ─── verdict ───

fn record_verdict(
    cwd: &Path,
    item: &str,
    verdict: &str,
    by: &str,
    note: Option<&str>,
) -> Result<String, Refusal> {
    let verdict = Verdict::parse(verdict).ok_or_else(|| {
        Refusal::new(
            "bad-verdict",
            format!("`{verdict}` is not upheld or overturned"),
        )
    })?;
    let by = by.trim();
    if by.is_empty() {
        return Err(Refusal::new(
            "by-required",
            "--by must name who gave the verdict",
        ));
    }
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    if verdict == Verdict::Overturned && note.is_none() {
        return Err(Refusal::new(
            "note-required",
            "an overturned verdict needs --note (or --note-file) saying why",
        ));
    }
    let env = open_env(cwd)?;
    let runs = env.brain.runs(&env.repo)?;
    let run = runs
        .iter()
        .rev()
        .find(|r| r.served_items().any(|i| i == item))
        .ok_or_else(|| {
            Refusal::new(
                "item-not-served",
                format!(
                    "no run of {} served `{}` (READ FIRST or drawn items only)",
                    env.repo,
                    flatten(item)
                ),
            )
        })?;
    let summary = serde_json::json!({
        "item": item,
        "verdict": verdict.label(),
        "by": by,
        "note": note,
    })
    .to_string();
    let row = env.brain.log(VERDICT_TYPE, Some(run.id), &summary)?;
    Ok(format!(
        "verdict {} recorded: {item} on run {} (row {row})\n",
        verdict.label(),
        run.id
    ))
}

// ─── opening ───

/// R9: the unread line, or `None` when there is nothing to say. Silent only where there
/// is nothing to check: no git repository at `cwd` (`not-a-repository`), a repository
/// `brain` does not list, no run, or a run already judged (or with nothing to judge).
/// A repository git cannot open, a missing `brain` or a tracker error says so in one
/// line, because silence there would read as "all read".
fn opening_line(cwd: &Path) -> Option<String> {
    let unavailable =
        |r: &Refusal| Some(format!("RETRO: opening check unavailable: {}", r.message));
    let checkout = match retro_git::discover(cwd) {
        Ok(c) => c,
        Err(r) if r.id == "not-a-repository" => return None,
        Err(r) => return unavailable(&r),
    };
    match opening_for(&checkout) {
        Ok(line) => line,
        Err(r) => unavailable(&r),
    }
}

fn opening_for(checkout: &Checkout) -> Result<Option<String>, Refusal> {
    let brain = Brain::beside_current_exe()?;
    let Some(repo) = registered_name(&brain, &checkout.path)? else {
        return Ok(None);
    };
    let runs = brain.runs(&repo)?;
    let Some(run) = runs.last() else {
        return Ok(None);
    };
    let m = run.must_read.len() + run.drawn.len();
    if m == 0 {
        return Ok(None);
    }
    let (verdicts, _unparseable) = brain.verdicts()?;
    if verdicts.iter().any(|v| v.run_id == run.id) {
        return Ok(None);
    }
    Ok(Some(format!(
        "RETRO UNREAD: run {} {}..{} in {}, 0 of {m} verdicts recorded. Continue or narrow this grant.",
        run.id,
        short(&run.base),
        short(&run.tip),
        flatten(&repo),
    )))
}
