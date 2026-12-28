// Fixture helpers below unwrap/index freely; clippy.toml's test carve-outs cover
// only `#[test]` fn bodies (same carve-out as `hook_reclaim.rs`).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::panic,
    clippy::expect_used,
    reason = "fixture helpers for puck retro (#4545)"
)]

//! Black-box acceptance tests for `puck retro` (#4545), derived from
//! `docs/specs/2026-11-02-puck-retro.md` (requirements R1-R10, scenarios S-1 and S-2,
//! TRIG and CONTROL tables in Data Model).
//!
//! Boundary: a COPY of the built `puck` sits in a tempdir beside a copy of the built
//! `brain` ("brain is the file beside current_exe", R2; the spec's acceptance note 1
//! asks for exactly this, so production gains no seam). Every spawn gets a fixture
//! `HOME` and `BRAIN_DB_PATH`, so the live tracker database and the real
//! `~/.claude/projects` are never reachable. The tracker is a throwaway SQLite file
//! created by the real `brain init`.
//!
//! Sanctioned reads, declared:
//! - brain's CLI and its `activity.rs` for the `brain` flags and JSON key
//!   names (`activity_id`, `task_id`, `repo_id`, `created_at`). No other implementation was
//!   read; `puck retro` does not exist.
//! - `scripts/check-project-hooks.py` for its `CHECK_PROJECT_HOOKS_ROOT` seam.
//! - `cmd/puck/tests/hook_reclaim.rs` for the harness idiom.
//! - Claude Code's transcript JSONL shape (`type`, `timestamp`, `message.content`) is an
//!   external format the spec does not pin; see the report's gap list.
//!
//! Build prerequisite: a verified `brain` at `dist/brain` in the brain checkout
//! (R-13: a green `just ci` on main in the brain checkout). A missing or unverified one fails
//! fixture setup naming that path and `scripts/brain-dist-check`.
//!
//! Requirement map (one scenario per test fn, no ordering between them):
//! - R1  `r1_*`        range, `--base`, PENDING, CHAIN BROKEN, repo match
//! - R2  `r2_*`        brain beside exe, `--json`/`--limit`, bad reads refuse, source scan
//! - R3  `r3_*`        row window, repo scope, no-repo count, own target types
//! - R4  `r4_*`        TRIG tiers, CONTROL set, Retro: lines, untagged/memory-only/near
//! - R5  `r5_*`        section order, line shapes, 100-char cap
//! - R6  `r6_*`        transcript duration, sibling dirs, markers never leak
//! - R7  `r7_*`        keyed draw recomputable from the row, failed write refuses
//! - R8  `r8_*`        next, verdict, SIGNALS
//! - R9  `r9_*`        opening, hook retro-opening, hooks.json, check-project-hooks
//! - R10 `r10_*`       runtime text
//! - S-1 `s1_*`, S-2 `s2_*`

#[path = "support/brain_dir.rs"]
mod brain_dir;
mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const TIERS: [&str; 8] = [
    "PARKED",
    "INCIDENT",
    "DEVIATION",
    "SECURITY",
    "DEPENDENCY",
    "SCOPE",
    "OPEN",
    "CONTROL",
];
const PATH_ENV: &str = "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin";
/// Committer time of the first commit; every fixture commit is hours after it.
const EPOCH: i64 = 1_577_836_800; // 2020-01-01T00:00:00Z

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

// ---------------------------------------------------------------- fixture

struct Fx {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    db: PathBuf,
    repo: PathBuf,
    bin: PathBuf,
    real_brain: PathBuf,
    n: std::cell::Cell<i64>,
    base: String,
}

impl Fx {
    /// Registered repo `fx`, base commit dated 2020-01-01.
    fn new() -> Self {
        Self::build(true, EPOCH)
    }

    fn unregistered() -> Self {
        Self::build(false, EPOCH)
    }

    /// Base commit dated `base_epoch` (a far-future date makes every row logged now
    /// predate it).
    fn with_base_epoch(base_epoch: i64) -> Self {
        Self::build(true, base_epoch)
    }

    fn build(register: bool, base_epoch: i64) -> Self {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let repo = root.join("repo");
        let bin = root.join("bin");
        for d in [&home, &repo, &bin] {
            fs::create_dir_all(d).unwrap();
        }
        let puck = PathBuf::from(support::puck(Some(&home), false).get_program());
        let real_brain = real_brain_for(&brain_dir::checkout(&real_home()));
        fs::copy(&puck, bin.join("puck")).unwrap();
        fs::copy(&real_brain, bin.join("brain")).unwrap();
        let db = root.join("tracker.db");
        write_ds2(&home, &db);
        let mut fx = Self {
            _tmp: tmp,
            root,
            home,
            db,
            repo,
            bin,
            real_brain,
            n: std::cell::Cell::new(0),
            base: String::new(),
        };
        // `brain_cmd` clears the environment, then sets the fixture HOME and `BRAIN_DB_PATH`;
        // `--db` names the same file. `root`, its parent, exists.
        let path = fx.db.to_str().unwrap().to_string();
        let i = fx.brain(&["--db", &path, "init"]);
        assert!(i.status.success(), "brain init: {}", text(&i.stderr));
        seed_placeholder_task(&fx.db);
        fx.git(&["init", "-q", "-b", "main"]);
        fx.git(&["config", "commit.gpgsign", "false"]);
        fx.base = fx.commit_at(&["README.md"], "chore: seed", base_epoch);
        if register {
            let p = fx.repo.to_str().unwrap().to_string();
            let r = fx.brain(&["repo", "add", "--name", "fx", "--path", &p]);
            assert!(r.status.success(), "repo add: {}", text(&r.stderr));
        }
        fx
    }

    fn git_out(&self, args: &[&str]) -> Output {
        Command::new("git")
            .current_dir(&self.repo)
            .args(args)
            .env_clear()
            .env("PATH", PATH_ENV)
            .env("HOME", &self.home)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let o = self.git_out(args);
        assert!(o.status.success(), "git {args:?}: {}", text(&o.stderr));
        text(&o.stdout).trim().to_string()
    }

    /// Commit `files` (each rewritten with unique content) with `message`; returns the
    /// full sha. Committer time is monotone: seed + n hours.
    fn commit(&self, files: &[&str], message: &str) -> String {
        let n = self.n.get() + 1;
        self.n.set(n);
        self.commit_at(files, message, EPOCH + n * 3600)
    }

    fn commit_at(&self, files: &[&str], message: &str, epoch: i64) -> String {
        let n = self.n.get();
        for f in files {
            let p = self.repo.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, format!("{f} v{n} {epoch}\n")).unwrap();
        }
        self.git(&["add", "-A"]);
        let msg = self.root.join("COMMIT_MSG.txt");
        fs::write(&msg, message).unwrap();
        let date = format!("@{epoch} +0000");
        let o = Command::new("git")
            .current_dir(&self.repo)
            .args(["commit", "-q", "-F"])
            .arg(&msg)
            .env_clear()
            .env("PATH", PATH_ENV)
            .env("HOME", &self.home)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .output()
            .unwrap();
        assert!(o.status.success(), "git commit: {}", text(&o.stderr));
        self.git(&["rev-parse", "HEAD"])
    }

    /// A commit that fires nothing and is tagged `Retro: routine` (a THEN pool item).
    fn routine(&self, task: i64) -> String {
        let n = self.n.get() + 1;
        self.commit(
            &[&format!("src/f{n}.rs")],
            &format!("feat: work {n} #{task}\n\nRetro: routine\n"),
        )
    }

    // ---- tracker (real brain, fixture db)

    fn brain_cmd(&self, exe: &Path) -> Command {
        let mut c = Command::new(exe);
        c.current_dir(&self.root)
            .env_clear()
            .env("PATH", PATH_ENV)
            .env("HOME", &self.home)
            .env("BRAIN_DB_PATH", &self.db);
        c
    }

    fn brain(&self, args: &[&str]) -> Output {
        self.brain_cmd(&self.real_brain)
            .args(args)
            .output()
            .unwrap()
    }

    fn brain_json(&self, args: &[&str]) -> Value {
        let mut a = args.to_vec();
        a.push("--json");
        let o = self.brain(&a);
        assert!(o.status.success(), "brain {a:?}: {}", text(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }

    fn task(&self, title: &str, repo: Option<&str>) -> i64 {
        let mut a = vec!["task", "create", "--title", title];
        if let Some(r) = repo {
            a.extend(["--repo", r]);
        }
        self.brain_json(&a)["task_id"].as_i64().unwrap()
    }

    fn other_repo(&self) {
        let p = self.root.join("other");
        fs::create_dir_all(&p).unwrap();
        let r = self.brain(&[
            "repo",
            "add",
            "--name",
            "other",
            "--path",
            p.to_str().unwrap(),
        ]);
        assert!(r.status.success(), "{}", text(&r.stderr));
    }

    fn activity(
        &self,
        action: &str,
        task: Option<i64>,
        summary: Option<&str>,
        target_type: Option<&str>,
    ) -> i64 {
        let t = task.map(|t| t.to_string());
        let mut a = vec!["activity", "log", "--actor", "fixture", "--action", action];
        if let Some(t) = &t {
            a.extend(["--task-id", t]);
        }
        if let Some(s) = summary {
            a.extend(["--summary", s]);
        }
        if let Some(tt) = target_type {
            a.extend(["--target-type", tt]);
        }
        self.brain_json(&a)["activity_id"].as_i64().unwrap()
    }

    fn rows(&self, actor: &str, target_type: &str) -> Vec<Value> {
        let v = self.brain_json(&[
            "activity",
            "list",
            "--actor",
            actor,
            "--target-type",
            target_type,
            "--limit",
            "100000",
        ]);
        let mut rows = v.as_array().unwrap().clone();
        rows.sort_by_key(|r| r["id"].as_i64().unwrap());
        rows
    }

    fn runs(&self) -> Vec<(i64, Value)> {
        self.rows("puck-retro", "retro-run")
            .into_iter()
            .map(|r| {
                let id = r["id"].as_i64().unwrap();
                let s = serde_json::from_str(r["summary"].as_str().unwrap()).unwrap();
                (id, s)
            })
            .collect()
    }

    fn verdicts(&self) -> Vec<Value> {
        self.rows("puck-retro", "retro-verdict")
    }

    fn max_activity_id(&self) -> i64 {
        let v = self.brain_json(&["activity", "list", "--limit", "1"]);
        v[0]["id"].as_i64().unwrap_or(0)
    }

    // ---- puck

    fn puck_cmd(&self, cwd: &Path) -> Command {
        let mut c = Command::new(self.bin.join("puck"));
        c.current_dir(cwd)
            .env_clear()
            .env("PATH", PATH_ENV)
            .env("HOME", &self.home)
            .env("BRAIN_DB_PATH", &self.db)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        c
    }

    fn puck(&self, args: &[&str]) -> Output {
        self.puck_cmd(&self.repo).args(args).output().unwrap()
    }

    fn puck_ok(&self, args: &[&str]) -> String {
        let o = self.puck(args);
        assert!(
            o.status.success(),
            "puck {args:?} exited {:?}; stderr: {}",
            o.status.code(),
            text(&o.stderr)
        );
        text(&o.stdout)
    }

    fn draw_first(&self) -> String {
        self.puck_ok(&["retro", "draw", "--base", &self.base])
    }

    fn draw(&self) -> String {
        self.puck_ok(&["retro", "draw"])
    }

    /// Replace the `brain` beside the copied puck with a logging wrapper that execs the
    /// real brain unless `<root>/mode` names a failure (the spec names these failures).
    fn wrap_brain(&self) {
        let script = format!(
            r#"#!/bin/sh
REAL='{real}'
DIR='{dir}'
for a in "$@"; do printf '%s\n' "$a" >> "$DIR/argv.log"; done
printf '%s\n' '--END--' >> "$DIR/argv.log"
has() {{ for a in "$@"; do [ "$a" = "$W" ] && return 0; done; return 1; }}
W=activity; has "$@" && act=1 || act=0
W=list; has "$@" && lst=1 || lst=0
W=log; has "$@" && lg=1 || lg=0
mode=$(cat "$DIR/mode" 2>/dev/null)
case "$mode" in
  list-fail) [ $act = 1 ] && [ $lst = 1 ] && {{ echo boom >&2; exit 3; }} ;;
  list-badjson) [ $act = 1 ] && [ $lst = 1 ] && {{ echo 'not json'; exit 0; }} ;;
  list-nokey) [ $act = 1 ] && [ $lst = 1 ] && {{ echo '[{{"id":5}}]'; exit 0; }} ;;
  log-fail) [ $act = 1 ] && [ $lg = 1 ] && {{ echo boom >&2; exit 4; }} ;;
  all-fail) echo boom >&2; exit 5 ;;
  list-million) [ $act = 1 ] && [ $lst = 1 ] && {{
    awk 'BEGIN{{printf "["; for(i=1;i<=1000000;i++){{ if(i>1) printf ","; printf "{{\"id\":%d,\"actor\":\"a\",\"action\":\"x\",\"task_id\":null,\"target_type\":null,\"target_id\":null,\"summary\":null,\"created_at\":\"2020-01-01 00:00:00\"}}", i }} printf "]"}}'
    exit 0; }} ;;
esac
exec "$REAL" "$@"
"#,
            real = self.real_brain.display(),
            dir = self.root.display()
        );
        let p = self.bin.join("brain");
        fs::remove_file(&p).unwrap();
        fs::write(&p, script).unwrap();
        make_exec(&p);
    }

    fn set_mode(&self, mode: &str) {
        fs::write(self.root.join("mode"), mode).unwrap();
    }

    fn argv_log(&self) -> String {
        fs::read_to_string(self.root.join("argv.log")).unwrap_or_default()
    }

    // ---- transcripts

    fn enc(&self, checkout: &Path) -> String {
        checkout
            .to_str()
            .unwrap()
            .chars()
            .map(|c| if c == '/' || c == '.' { '-' } else { c })
            .collect()
    }

    /// Write a subagent transcript for `dir_name` under the fixture HOME.
    fn transcript(&self, dir_name: &str, file: &str, first_user: &str, stamps: &[&str]) {
        let d = self
            .home
            .join(".claude/projects")
            .join(dir_name)
            .join("sess1/subagents");
        fs::create_dir_all(&d).unwrap();
        let mut out = String::new();
        for (i, ts) in stamps.iter().enumerate() {
            let line = if i == 0 {
                serde_json::json!({"type":"user","timestamp":ts,
                    "message":{"role":"user","content":first_user}})
            } else if i % 2 == 1 {
                serde_json::json!({"type":"assistant","timestamp":ts,
                    "message":{"role":"assistant","content":[{"type":"tool_use","id":"t1",
                    "name":"Bash","input":{"command":"echo MARKER_TOOL_INPUT"}}]}})
            } else {
                serde_json::json!({"type":"user","timestamp":ts,
                    "message":{"role":"user","content":[{"type":"tool_result",
                    "tool_use_id":"t1","content":"MARKER_TOOL_RESULT"}]}})
            };
            out.push_str(&line.to_string());
            out.push('\n');
        }
        fs::write(d.join(file), out).unwrap();
    }
}

fn make_exec(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = fs::metadata(p).unwrap().permissions();
    perm.set_mode(0o755);
    fs::set_permissions(p, perm).unwrap();
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn sha9(sha: &str) -> String {
    sha[..9].to_string()
}

fn ts(h: u32, m: u32, s: u32) -> String {
    format!("2025-01-01T{h:02}:{m:02}:{s:02}.000Z")
}

// ---------------------------------------------------------------- parsing

#[derive(Debug)]
struct Rf {
    tier: String,
    item: String,
    task: String,
    line: String,
}

#[derive(Debug)]
struct Dr {
    item: String,
    line: String,
}

#[derive(Debug)]
struct Tc {
    item: String,
    marks: String,
    line: String,
}

#[derive(Debug)]
struct Rep {
    lines: Vec<String>,
    header: Vec<String>,
    rf: Vec<Rf>,
    drawn_heading: String,
    drawn: Vec<Dr>,
    then_key: String,
    then_tasks: Vec<String>,
    then_commits: Vec<Tc>,
    signals: Vec<String>,
}

fn drawn_heading_counts(l: &str) -> Option<(usize, usize)> {
    let i = l.find("drawn ")?;
    let rest = &l[i + 6..];
    let k: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let rest = rest[k.len()..].strip_prefix(" of ")?;
    let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((k.parse().ok()?, n.parse().ok()?))
}

fn is_item(t: &str) -> bool {
    (t.starts_with("a:") && t[2..].chars().all(|c| c.is_ascii_digit()) && t.len() > 2)
        || (t.starts_with("c:") && t.len() > 2 && t[2..].chars().all(|c| c.is_ascii_hexdigit()))
}

fn parse(out: &str) -> Rep {
    let lines: Vec<String> = out.lines().map(str::to_string).collect();
    let rf_i = lines
        .iter()
        .position(|l| l.starts_with("READ FIRST"))
        .unwrap_or_else(|| panic!("no READ FIRST section in:\n{out}"));
    let dr_i = lines
        .iter()
        .skip(rf_i + 1)
        .position(|l| l.starts_with("DRAWN") || drawn_heading_counts(l).is_some())
        .map(|p| p + rf_i + 1)
        .unwrap_or_else(|| panic!("no DRAWN section in:\n{out}"));
    let th_i = lines
        .iter()
        .skip(dr_i + 1)
        .position(|l| l.starts_with("THEN"))
        .map(|p| p + dr_i + 1)
        .unwrap_or_else(|| panic!("no THEN section in:\n{out}"));
    let sg_i = lines
        .iter()
        .skip(th_i + 1)
        .position(|l| l.starts_with("SIGNALS"))
        .map(|p| p + th_i + 1)
        .unwrap_or_else(|| panic!("no SIGNALS section in:\n{out}"));

    let mut rf = Vec::new();
    for l in &lines[rf_i + 1..dr_i] {
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.len() >= 3 && TIERS.contains(&t[0]) && is_item(t[1]) {
            rf.push(Rf {
                tier: t[0].to_string(),
                item: t[1].to_string(),
                task: t[2].to_string(),
                line: l.clone(),
            });
        }
    }
    let mut drawn_heading = String::new();
    let mut drawn = Vec::new();
    for l in &lines[dr_i..th_i] {
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.len() >= 3 && t[0] == "DRAWN" && is_item(t[1]) {
            drawn.push(Dr {
                item: t[1].to_string(),
                line: l.clone(),
            });
        } else if drawn_heading.is_empty() {
            drawn_heading = l.clone();
        }
    }
    let mut then_key = lines[th_i].clone();
    let mut then_tasks = Vec::new();
    let mut then_commits = Vec::new();
    let mut in_key = true;
    for l in &lines[th_i + 1..sg_i] {
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.is_empty() {
            continue;
        }
        if t[0].starts_with('#') {
            in_key = false;
            then_tasks.push(l.clone());
        } else if is_item(t[0]) {
            in_key = false;
            let marks = match t.get(1) {
                Some(m) if m.chars().all(|c| "!^*-".contains(c)) => (*m).to_string(),
                _ => String::new(),
            };
            then_commits.push(Tc {
                item: t[0].to_string(),
                marks,
                line: l.clone(),
            });
        } else if in_key {
            then_key.push(' ');
            then_key.push_str(l);
        }
    }
    Rep {
        header: lines[..rf_i].to_vec(),
        rf,
        drawn_heading,
        drawn,
        then_key,
        then_tasks,
        then_commits,
        signals: lines[sg_i..].to_vec(),
        lines,
    }
}

impl Rep {
    fn rf_item(&self, item: &str) -> Option<&Rf> {
        self.rf.iter().find(|r| r.item == item)
    }
    fn then_item(&self, item: &str) -> Option<&Tc> {
        self.then_commits.iter().find(|r| r.item == item)
    }
    fn header_text(&self) -> String {
        self.header.join("\n")
    }
    fn signals_text(&self) -> String {
        self.signals.join("\n")
    }
}

fn assert_refused(o: &Output) {
    assert!(
        !o.status.success(),
        "expected a refusal (non-zero exit); stdout:\n{}",
        text(&o.stdout)
    );
    let err = text(&o.stderr);
    let first = err.lines().next().unwrap_or("");
    let (id, msg) = first.split_once(": ").unwrap_or(("", ""));
    // A clap usage error (`error: unrecognized subcommand 'retro'`) has the same
    // `<word>: <message>` shape; it is the verb being absent, not a refusal.
    assert!(
        !id.eq_ignore_ascii_case("error") && !err.contains("unrecognized subcommand"),
        "generic usage/anyhow error, not a `<reason-id>: <message>` refusal: {first:?}"
    );
    assert!(
        !id.is_empty()
            && !id.contains(' ')
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            && !msg.trim().is_empty(),
        "stderr must open `<reason-id>: <message>`; got {first:?}"
    );
    let out = text(&o.stdout);
    for l in out.lines() {
        assert!(
            !(l.starts_with("READ FIRST")
                || l.starts_with("DRAWN")
                || l.starts_with("THEN")
                || l.starts_with("SIGNALS")),
            "a refusal prints no section; found {l:?}"
        );
    }
}

fn pending_count(out: &str) -> Option<usize> {
    let l = out.lines().find(|l| l.contains("PENDING"))?;
    let rest = &l[l.find("PENDING")? + 7..];
    let d: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    d.parse().ok()
}

fn rank(seed: &str, pool: &[String]) -> Vec<String> {
    let mut keyed: Vec<(String, String)> = pool
        .iter()
        .map(|item| {
            let h = Sha256::digest(format!("{seed}|{item}").as_bytes());
            let hex: String = h.iter().map(|b| format!("{b:02x}")).collect();
            (hex, item.clone())
        })
        .collect();
    keyed.sort();
    keyed.into_iter().map(|(_, i)| i).collect()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn must_read_items(run: &Value) -> Vec<String> {
    run["must_read"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["item"].as_str().unwrap().to_string())
        .collect()
}

// ---------------------------------------------------------------- R1

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r1_first_run_without_base_is_refused_and_writes_no_row() {
    // Given a registered repo with no prior run, when `draw` omits --base, then it refuses.
    let fx = Fx::new();
    fx.commit(&["src/a.rs"], "feat: a\n");
    let o = fx.puck(&["retro", "draw"]);
    assert_refused(&o);
    assert!(fx.runs().is_empty(), "a refusal writes no row");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r1_base_is_refused_after_the_first_run() {
    // Given a recorded run, when `draw --base` is given again, then it refuses and moves nothing.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    let before = fx.runs().len();
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert_refused(&o);
    assert_eq!(fx.runs().len(), before, "no new row");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r1_unmoved_main_prints_pending_rows_that_would_fire_and_writes_no_row() {
    // Given a run, then a firing row and a non-firing `ruling` row logged after it,
    // when main is unmoved and `draw` runs again, then PENDING counts only the firing row.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    fx.activity("parked", Some(t), Some("late parked"), None);
    fx.activity("ruling", Some(t), Some("a ruling"), None);
    let out = fx.draw();
    assert_eq!(pending_count(&out), Some(1), "output:\n{out}");
    assert_eq!(fx.runs().len(), 1, "main unmoved writes no row");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r1_chain_broken_takes_the_merge_base_and_prints_the_marker() {
    // Given a run whose tip M2 is then rolled back (main reset to M1, new commit X),
    // when `draw` runs, then the base is merge-base(M2, X) = M1 and the header prints
    // `CHAIN BROKEN <M2 7 chars>`.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let m1 = fx.routine(t);
    let m2 = fx.routine(t);
    fx.draw_first();
    fx.git(&["reset", "-q", "--hard", &m1]);
    let x = fx.routine(t);
    let out = fx.draw();
    let rep = parse(&out);
    assert!(
        rep.header_text()
            .contains(&format!("CHAIN BROKEN {}", &m2[..7])),
        "header:\n{}",
        rep.header_text()
    );
    let runs = fx.runs();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[1].1["base"].as_str(), Some(m1.as_str()));
    assert_eq!(runs[1].1["tip"].as_str(), Some(x.as_str()));
    assert_eq!(runs[1].1["chain_broken"], Value::Bool(true));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r1_repo_not_in_brain_repo_list_is_refused() {
    // Given a main checkout whose path no `brain repo list` entry carries, then refuse.
    let fx = Fx::unregistered();
    let t = fx.task("T", None);
    fx.routine(t);
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert_refused(&o);
    assert!(fx.runs().is_empty());
}

// ---------------------------------------------------------------- R2

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_missing_brain_beside_the_binary_is_refused() {
    // Given a puck with no `brain` beside it (PATH holds none), then draw refuses.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fs::remove_file(fx.bin.join("brain")).unwrap();
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert_refused(&o);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_activity_read_passes_json_and_limit_one_million() {
    // Given a logging brain, when draw runs, then the activity read carried
    // `--json` and `--limit 1000000` (and the run still succeeds).
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.wrap_brain();
    fx.draw_first();
    let log = fx.argv_log();
    let calls: Vec<&str> = log.split("--END--\n").collect();
    let read = calls
        .iter()
        .find(|c| c.lines().any(|l| l == "activity") && c.lines().any(|l| l == "list"))
        .unwrap_or_else(|| panic!("no `brain activity list` call recorded:\n{log}"));
    let args: Vec<&str> = read.lines().collect();
    assert!(args.contains(&"--json"), "args: {args:?}");
    let i = args.iter().position(|a| *a == "--limit").expect("--limit");
    assert_eq!(args.get(i + 1), Some(&"1000000"), "args: {args:?}");
}

fn refused_on_bad_activity_read(mode: &str) {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.wrap_brain();
    fx.set_mode(mode);
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert_refused(&o);
    assert!(fx.runs().is_empty(), "a bad read writes no row");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_nonzero_brain_exit_on_the_activity_read_is_refused() {
    refused_on_bad_activity_read("list-fail");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_bad_json_from_brain_is_refused() {
    refused_on_bad_activity_read("list-badjson");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_row_missing_a_key_is_refused() {
    refused_on_bad_activity_read("list-nokey");
}

#[test]
#[ignore = "streams one million rows through a stub; run on demand: cargo test -p puck --test retro -- --ignored"]
fn r2_rows_returned_equal_to_the_limit_are_refused() {
    refused_on_bad_activity_read("list-million");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_null_summary_prints_no_summary_and_null_task_counts_as_no_repo() {
    // Given a firing row with a null summary on a repo task, and a firing row with a
    // null task_id, then the table is not refused, the first prints `(no summary)`,
    // and the second is only a no-repo count.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity("parked", Some(t), None, None);
    fx.activity("parked", None, Some("orphan row"), None);
    let rep = parse(&fx.draw_first());
    let item = rep
        .rf_item(&format!("a:{a}"))
        .expect("null-summary row in READ FIRST");
    assert!(item.line.contains("(no summary)"), "{}", item.line);
    assert!(rep.rf.iter().all(|r| !r.line.contains("orphan row")));
    assert!(
        rep.header_text().contains("no-repo 1 rows on"),
        "header:\n{}",
        rep.header_text()
    );
}

#[test]
fn r2_retro_sources_hold_brain_and_none_of_the_forbidden_tokens() {
    // `cmd/puck/retro*.rs` and `libs/retro*/` exist, name `brain`, and hold none of
    // `puck.db`, `work/brain`, `rusqlite`.
    let root = repo_root();
    let mut files: Vec<PathBuf> = Vec::new();
    for e in fs::read_dir(root.join("cmd/puck")).unwrap() {
        let p = e.unwrap().path();
        let n = p.file_name().unwrap().to_str().unwrap().to_string();
        if n.starts_with("retro") && n.ends_with(".rs") {
            files.push(p);
        }
    }
    for e in fs::read_dir(root.join("libs")).unwrap() {
        let p = e.unwrap().path();
        if p.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("retro")
        {
            let mut stack = vec![p];
            while let Some(d) = stack.pop() {
                for e in fs::read_dir(&d).unwrap() {
                    let q = e.unwrap().path();
                    if q.is_dir() {
                        stack.push(q);
                    } else if q.extension().is_some_and(|x| x == "rs") {
                        files.push(q);
                    }
                }
            }
        }
    }
    assert!(
        !files.is_empty(),
        "no cmd/puck/retro*.rs or libs/retro*/ source exists"
    );
    let all: String = files
        .iter()
        .map(|f| fs::read_to_string(f).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("brain"), "retro sources never name `brain`");
    for bad in ["puck.db", "work/brain", "rusqlite"] {
        assert!(
            !all.contains(bad),
            "retro sources hold forbidden token {bad:?}"
        );
    }
}

// ---------------------------------------------------------------- R3

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_first_run_scans_rows_at_or_after_the_base_commit_time() {
    // Given a base commit dated 2099, rows logged now predate it and are not scanned.
    let fx = Fx::with_base_epoch(4_070_908_800);
    let t = fx.task("T", Some("fx"));
    fx.activity("parked", Some(t), Some("too early"), None);
    fx.commit_at(
        &["src/a.rs"],
        &format!("feat: a #{t}\n\nRetro: routine\n"),
        4_070_912_400,
    );
    let rep = parse(&fx.draw_first());
    assert!(
        rep.rf.iter().all(|r| !r.line.contains("too early")),
        "a row older than the base commit time must not surface:\n{}",
        rep.lines.join("\n")
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_first_run_scans_rows_after_the_base_commit_time() {
    // Given a base commit dated 2020, a row logged now (after it) is scanned.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity("parked", Some(t), Some("in window"), None);
    let rep = parse(&fx.draw_first());
    assert!(
        rep.rf_item(&format!("a:{a}")).is_some(),
        "{}",
        rep.lines.join("\n")
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_row_logged_after_the_tip_commit_is_scanned() {
    // Given a row logged after the tip commit but before the draw, then it surfaces.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity("incident", Some(t), Some("after tip"), None);
    let rep = parse(&fx.draw_first());
    let r = rep
        .rf_item(&format!("a:{a}"))
        .expect("row after the tip is scanned");
    assert_eq!(r.tier, "INCIDENT");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_run_records_the_highest_activity_id_read_and_the_next_run_starts_above_it() {
    // Given run 1 over rows up to id N, when run 2 draws, then run 1's max_activity_id is N,
    // run 1's rows are not re-surfaced, and a row logged in between is.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity("parked", Some(t), Some("first window row"), None);
    let top = fx.max_activity_id();
    fx.draw_first();
    assert_eq!(fx.runs()[0].1["max_activity_id"].as_i64(), Some(top));
    fx.routine(t);
    let b = fx.activity("parked", Some(t), Some("second window row"), None);
    let rep = parse(&fx.draw());
    assert!(rep.rf_item(&format!("a:{b}")).is_some());
    assert!(
        rep.rf_item(&format!("a:{a}")).is_none(),
        "run 1's row must not return in run 2"
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_rows_on_another_repos_task_are_neither_items_nor_counted_no_repo() {
    let fx = Fx::new();
    fx.other_repo();
    let t = fx.task("T", Some("fx"));
    let foreign = fx.task("Foreign", Some("other"));
    fx.routine(t);
    fx.activity("parked", Some(foreign), Some("foreign row"), None);
    let rep = parse(&fx.draw_first());
    assert!(rep.rf.iter().all(|r| !r.line.contains("foreign row")));
    let h = rep.header_text();
    assert!(
        !h.contains("no-repo 1 rows"),
        "foreign-repo row counted as no-repo:\n{h}"
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_row_on_a_no_repo_task_named_by_a_commit_in_range_is_an_item() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let norepo = fx.task("Loose", None);
    fx.commit(
        &["src/a.rs"],
        &format!("feat: a #{norepo}\n\nRetro: routine\n"),
    );
    fx.routine(t);
    let a = fx.activity("parked", Some(norepo), Some("named by commit"), None);
    let rep = parse(&fx.draw_first());
    assert!(
        rep.rf_item(&format!("a:{a}")).is_some(),
        "{}",
        rep.lines.join("\n")
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_firing_row_on_an_unnamed_no_repo_task_is_one_header_count_not_an_item() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let loose = fx.task("Loose", None);
    fx.routine(t);
    fx.activity("parked", Some(loose), Some("loose one"), None);
    fx.activity("incident", Some(loose), Some("loose two"), None);
    let rep = parse(&fx.draw_first());
    assert!(rep.rf.iter().all(|r| !r.line.contains("loose")));
    let h = rep.header_text();
    assert!(h.contains("no-repo 2 rows on 1 tasks"), "header:\n{h}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r3_the_tools_own_target_types_are_not_scanned() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.activity("parked", Some(t), Some("own type run"), Some("retro-run"));
    fx.activity(
        "parked",
        Some(t),
        Some("own type verdict"),
        Some("retro-verdict"),
    );
    let rep = parse(&fx.draw_first());
    assert!(rep.rf.iter().all(|r| !r.line.contains("own type")));
}

// ---------------------------------------------------------------- R4: rows

fn row_fires(action: &str, tier: &str) {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity(action, Some(t), Some(&format!("SUM-{action}")), None);
    let rep = parse(&fx.draw_first());
    let hits: Vec<&Rf> = rep
        .rf
        .iter()
        .filter(|r| r.item == format!("a:{a}"))
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "action {action:?}:\n{}",
        rep.lines.join("\n")
    );
    assert_eq!(hits[0].tier, tier, "action {action:?}");
    assert_eq!(hits[0].task, format!("#{t}"));
    assert!(hits[0].line.contains(&format!("SUM-{action}")));
}

fn row_does_not_fire(action: &str) {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity(action, Some(t), Some(&format!("SUM-{action}")), None);
    let rep = parse(&fx.draw_first());
    assert!(
        rep.rf_item(&format!("a:{a}")).is_none(),
        "action {action:?} must never fire:\n{}",
        rep.lines.join("\n")
    );
}

macro_rules! row_tier {
    ($($name:ident: $action:expr => $tier:expr;)*) => {$(
        #[test]
        #[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
        fn $name() { row_fires($action, $tier); }
    )*};
}

row_tier! {
    r4_row_parked_is_parked: "parked" => "PARKED";
    r4_row_parked_for_peter_is_parked: "parked-for-peter" => "PARKED";
    r4_row_retro_item_is_parked: "retro-item" => "PARKED";
    r4_row_hard_stop_is_parked: "hard-stop" => "PARKED";
    r4_row_incident_is_incident: "incident" => "INCIDENT";
    r4_row_deviation_is_deviation: "deviation" => "DEVIATION";
    r4_row_security_is_security: "security" => "SECURITY";
    r4_row_scope_premise_is_scope: "scope-premise" => "SCOPE";
    r4_row_open_decision_is_open: "open-decision" => "OPEN";
    r4_row_open_question_is_open: "open-question" => "OPEN";
    r4_row_action_matches_case_folded: "PARKED" => "PARKED";
}

macro_rules! row_silent {
    ($($name:ident: $action:expr;)*) => {$(
        #[test]
        #[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
        fn $name() { row_does_not_fire($action); }
    )*};
}

row_silent! {
    r4_row_ruling_never_fires: "ruling";
    r4_row_ruled_never_fires: "ruled";
    r4_row_scope_never_fires: "scope";
    r4_row_landed_never_fires: "landed";
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_row_matches_whole_action_only() {
    // `parked-later` holds `park` but is not `parked`, so it is not an item.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity("parked-later", Some(t), Some("not whole"), None);
    let rep = parse(&fx.draw_first());
    assert!(rep.rf_item(&format!("a:{a}")).is_none());
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_near_counts_scanned_rows_outside_trig_holding_the_listed_words() {
    // 8 near-miss actions (one per listed word, plus `open-` prefix) are counted;
    // `ruling`, `scope`, `landed` are not.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    for a in [
        "parking-lot",
        "incidental",
        "deviated",
        "secure-fix",
        "premises",
        "hard-stopped",
        "retro-note",
        "open-thing",
    ] {
        fx.activity(a, Some(t), Some("near"), None);
    }
    for a in ["ruling", "scope", "landed"] {
        fx.activity(a, Some(t), Some("far"), None);
    }
    let rep = parse(&fx.draw_first());
    let h = rep.header_text();
    assert!(h.contains("near 8"), "header:\n{h}");
}

// ---------------------------------------------------------------- R4: commits

fn commit_tier(files: &[&str], body: &str, tier: &str) {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(files, &format!("feat: change #{t}\n\n{body}"));
    let item = format!("c:{}", sha9(&sha));
    let rep = parse(&fx.draw_first());
    let hits: Vec<&Rf> = rep.rf.iter().filter(|r| r.item == item).collect();
    assert_eq!(
        hits.len(),
        1,
        "files {files:?} body {body:?}:\n{}",
        rep.lines.join("\n")
    );
    assert_eq!(hits[0].tier, tier, "files {files:?} body {body:?}");
    assert!(
        rep.then_item(&item).is_none(),
        "a must-read is not a THEN commit"
    );
    assert!(
        rep.drawn.iter().all(|d| d.item != item),
        "a must-read is outside the pool"
    );
}

fn commit_in_then_unmarked_control(files: &[&str]) {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(files, &format!("feat: change #{t}\n\nplain body\n"));
    let item = format!("c:{}", sha9(&sha));
    let rep = parse(&fx.draw_first());
    assert!(
        rep.rf_item(&item).is_none(),
        "files {files:?} are not CONTROL:\n{}",
        rep.lines.join("\n")
    );
    let tc = rep.then_item(&item).expect("fires nothing -> THEN");
    assert!(
        tc.marks.contains('!'),
        "untagged commit is marked `!`: {}",
        tc.line
    );
    assert!(!tc.marks.contains('^'), "not CONTROL: {}", tc.line);
}

macro_rules! commit_cases {
    ($fn:ident, $($name:ident: [$($f:expr),+] => $arg:expr;)*) => {$(
        #[test]
        #[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
        fn $name() { $fn(&[$($f),+], $arg); }
    )*};
}

commit_cases! {
    commit_tier_bridge,
    r4_commit_retro_deviation_is_deviation: ["src/a.rs"] => ("Retro: deviation", "DEVIATION");
    r4_commit_retro_security_is_security: ["src/a.rs"] => ("Retro: security", "SECURITY");
    r4_commit_retro_scope_is_scope: ["src/a.rs"] => ("Retro: scope", "SCOPE");
}

fn commit_tier_bridge(files: &[&str], arg: (&str, &str)) {
    commit_tier(files, arg.0, arg.1);
}

macro_rules! dep_cases {
    ($($name:ident: $file:expr;)*) => {$(
        #[test]
        #[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
        fn $name() { commit_tier(&[$file], "plain body\n", "DEPENDENCY"); }
    )*};
}

dep_cases! {
    r4_dependency_cargo_toml: "crates/x/Cargo.toml";
    r4_dependency_cargo_lock: "Cargo.lock";
    r4_dependency_package_json: "web/package.json";
    r4_dependency_package_lock_json: "web/package-lock.json";
    r4_dependency_pnpm_lock: "web/pnpm-lock.yaml";
    r4_dependency_yarn_lock: "web/yarn.lock";
    r4_dependency_go_mod: "svc/go.mod";
    r4_dependency_go_sum: "svc/go.sum";
    r4_dependency_pyproject: "py/pyproject.toml";
    r4_dependency_uv_lock: "py/uv.lock";
    r4_dependency_deny_toml: "deny.toml";
}

macro_rules! control_cases {
    ($($name:ident: $file:expr;)*) => {$(
        #[test]
        #[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
        fn $name() { commit_tier(&[$file], "plain body\n", "CONTROL"); }
    )*};
}

control_cases! {
    r4_control_dir_hooks: "plugin-public/hooks/x.sh";
    r4_control_dir_agents: "plugin-public/agents/Sift.md";
    r4_control_dir_canon: "plugin-public/canon/p.md";
    r4_control_dir_specs: "docs/specs/s.md";
    r4_control_dir_github: ".github/workflows/ci.yml";
    r4_control_basename_justfile: "justfile";
    r4_control_claude_settings: ".claude/settings.json";
    r4_control_claude_settings_local: ".claude/settings.local.json";
    r4_control_segment_auth: "src/auth.rs";
    r4_control_segment_secret: "src/secret.rs";
    r4_control_segment_secrets: "src/secrets.rs";
    r4_control_segment_credential: "src/credential.rs";
    r4_control_segment_credentials: "src/credentials.rs";
    r4_control_segment_token: "src/token.rs";
    r4_control_segment_tokens: "src/tokens.rs";
    r4_control_segment_guard: "src/guard.rs";
    r4_control_segment_sandbox: "src/sandbox.rs";
    r4_control_segment_permission: "src/permission.rs";
    r4_control_segment_permissions: "src/permissions.rs";
    r4_control_segment_oauth: "src/oauth.rs";
    r4_control_segment_tls: "src/tls.rs";
    r4_control_segment_crypto: "src/crypto.rs";
    r4_control_segment_split_on_non_alphanumerics: "src/my-auth-thing.rs";
    r4_control_segment_in_a_directory_component: "src/auth/mod.rs";
    r4_control_segment_is_case_folded: "src/Auth.rs";
}

macro_rules! not_control_cases {
    ($($name:ident: $file:expr;)*) => {$(
        #[test]
        #[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
        fn $name() { commit_in_then_unmarked_control(&[$file]); }
    )*};
}

not_control_cases! {
    r4_not_control_author_is_not_auth: "src/author.rs";
    r4_not_control_tokenizer_is_not_token: "src/tokenizer.rs";
    r4_not_control_oauth2_is_not_oauth: "src/oauth2.rs";
    r4_not_control_file_named_hooks_is_not_a_hooks_directory: "docs/hooks.md";
    r4_not_control_singular_agent_directory: "docs/agent/x.md";
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_control_commit_with_retro_routine_moves_to_then_marked_caret_and_enters_the_pool() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(
        &["hooks/x.sh"],
        &format!("feat: h #{t}\n\nRetro: routine\n"),
    );
    let item = format!("c:{}", sha9(&sha));
    let rep = parse(&fx.draw_first());
    assert!(rep.rf_item(&item).is_none(), "{}", rep.lines.join("\n"));
    let tc = rep.then_item(&item).expect("in THEN");
    assert!(tc.marks.contains('^'), "{}", tc.line);
    assert!(
        !tc.marks.contains('!'),
        "tagged, so not untagged: {}",
        tc.line
    );
    assert!(fx.runs()[0].1["pool"].to_string().contains(&item));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_retro_routine_never_clears_a_dependency_fire() {
    commit_tier(&["Cargo.toml"], "Retro: routine\n", "DEPENDENCY");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_invalid_retro_line_leaves_a_control_commit_a_must_read() {
    // `Retro: routine please` is not a body line exactly `Retro: routine`.
    commit_tier(&["hooks/x.sh"], "Retro: routine please\n", "CONTROL");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_retro_value_outside_the_four_is_not_valid() {
    commit_tier(&["hooks/x.sh"], "Retro: whatever\n", "CONTROL");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_valid_retro_security_on_a_control_path_is_security_not_control() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(
        &["hooks/x.sh"],
        &format!("feat: h #{t}\n\nRetro: security\n"),
    );
    let item = format!("c:{}", sha9(&sha));
    let rep = parse(&fx.draw_first());
    let hits: Vec<&Rf> = rep.rf.iter().filter(|r| r.item == item).collect();
    assert_eq!(hits.len(), 1, "{}", rep.lines.join("\n"));
    assert_eq!(hits[0].tier, "SECURITY");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_untagged_and_memory_only_counts_over_thens_commits() {
    // THEN holds: one untagged commit, one tagged commit, one memory-only commit.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let untagged = fx.commit(&["src/a.rs"], &format!("feat: a #{t}\n"));
    fx.routine(t);
    let mem = fx.commit(
        &[".claude/agent-memory/x/note.md"],
        &format!("chore: mem #{t}\n"),
    );
    let rep = parse(&fx.draw_first());
    let h = rep.header_text();
    assert!(h.contains("untagged 1"), "header:\n{h}");
    assert!(h.contains("memory-only 1"), "header:\n{h}");
    assert!(
        rep.then_item(&format!("c:{}", sha9(&untagged)))
            .unwrap()
            .marks
            .contains('!'),
        "untagged commit marked `!`"
    );
    assert!(
        rep.then_item(&format!("c:{}", sha9(&mem))).is_none(),
        "memory-only commits are counted, never listed"
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_memory_paths_are_excluded_from_control_matching() {
    // An `auth` name under .claude/agent-memory/ is not a CONTROL path.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(
        &[".claude/agent-memory/puck-Auth/auth.md"],
        &format!("chore: mem #{t}\n"),
    );
    let rep = parse(&fx.draw_first());
    assert!(rep.rf_item(&format!("c:{}", sha9(&sha))).is_none());
    assert!(rep.header_text().contains("memory-only 1"));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r4_commit_touching_memory_and_other_paths_is_not_memory_only() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(
        &[".claude/agent-memory/x/n.md", "src/a.rs"],
        &format!("chore: mixed #{t}\n"),
    );
    let rep = parse(&fx.draw_first());
    let tc = rep
        .then_item(&format!("c:{}", sha9(&sha)))
        .expect("listed in THEN");
    assert!(tc.marks.contains('!'));
    assert!(rep.header_text().contains("memory-only 0"));
}

// ---------------------------------------------------------------- S-1, S-2

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn s1_control_commit_without_retro_is_read_first_and_outside_the_pool() {
    // Given a commit changing agents/Sift.md and no Retro: line.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(&["agents/Sift.md"], &format!("feat: hire Sift #{t}\n"));
    let item = format!("c:{}", sha9(&sha));
    let rep = parse(&fx.draw_first());
    assert_eq!(rep.rf_item(&item).map(|r| r.tier.as_str()), Some("CONTROL"));
    let run = &fx.runs()[0].1;
    assert!(
        !run["pool"].to_string().contains(&item),
        "pool: {}",
        run["pool"]
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn s1_control_commit_with_retro_routine_is_then_caret_and_in_the_pool() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(
        &["agents/Sift.md"],
        &format!("feat: hire Sift #{t}\n\nRetro: routine\n"),
    );
    let item = format!("c:{}", sha9(&sha));
    let rep = parse(&fx.draw_first());
    assert!(rep.rf_item(&item).is_none());
    assert!(rep.then_item(&item).unwrap().marks.contains('^'));
    let pool = strs(&fx.runs()[0].1["pool"]);
    assert!(pool.contains(&item), "pool: {pool:?}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn s2_two_draws_with_main_unmoved_are_byte_identical_and_write_one_row() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.activity("parked", Some(t), Some("p"), None);
    for _ in 0..3 {
        fx.routine(t);
    }
    let first = fx.draw_first();
    let second = fx.draw();
    let keep = |out: &str| -> String {
        let rep = parse(out);
        let rf = rep
            .lines
            .iter()
            .position(|l| l.starts_with("READ FIRST"))
            .unwrap();
        let th = rep
            .lines
            .iter()
            .position(|l| l.starts_with("THEN"))
            .unwrap();
        rep.lines[rf..th]
            .iter()
            .filter(|l| !l.contains("PENDING"))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(keep(&first), keep(&second));
    assert_eq!(fx.runs().len(), 1);
}

// ---------------------------------------------------------------- R5

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_sections_print_in_order_header_read_first_drawn_then_signals() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.activity("parked", Some(t), Some("p"), None);
    fx.routine(t);
    let out = fx.draw_first();
    let rep = parse(&out); // panics unless all four sections exist, in order
    assert!(!rep.header.is_empty(), "header precedes READ FIRST");
    let h = rep.header_text();
    let base7 = &fx.base[..7];
    assert!(
        h.contains(base7),
        "header names the range start {base7}:\n{h}"
    );
    assert!(
        h.contains("rows scanned") || h.contains("scanned"),
        "header:\n{h}"
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_read_first_lines_follow_tier_item_task_text() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity("incident", Some(t), Some("the disk filled"), None);
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("a:{a}")).unwrap();
    assert_eq!(r.line, format!("INCIDENT a:{a} #{t} the disk filled"));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_read_first_text_is_the_summarys_first_line_only() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity(
        "parked",
        Some(t),
        Some("FIRSTLINE here\nSECONDLINE there"),
        None,
    );
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("a:{a}")).unwrap();
    assert!(r.line.contains("FIRSTLINE here"));
    assert!(!r.line.contains("SECONDLINE"), "{}", r.line);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_summary_with_verbatim_marker_in_first_60_characters_starts_there() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let a = fx.activity(
        "parked",
        Some(t),
        Some("Peter ruled on this: verbatim: keep the exact words"),
        None,
    );
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("a:{a}")).unwrap();
    assert_eq!(
        r.line,
        format!("PARKED a:{a} #{t} verbatim: keep the exact words")
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_verbatim_marker_after_character_60_does_not_move_the_text_start() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let lead = "x".repeat(70);
    let a = fx.activity(
        "parked",
        Some(t),
        Some(&format!("{lead} verbatim: late")),
        None,
    );
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("a:{a}")).unwrap();
    assert!(
        r.line.starts_with(&format!("PARKED a:{a} #{t} xxxxxxxxxx")),
        "{}",
        r.line
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_commit_must_read_text_is_the_subject() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.commit(
        &["hooks/x.sh"],
        &format!("feat: SUBJECTMARK #{t}\n\nBODYMARK\n"),
    );
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("c:{}", sha9(&sha))).unwrap();
    assert_eq!(
        r.line,
        format!("CONTROL c:{} #{t} feat: SUBJECTMARK #{t}", sha9(&sha))
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_drawn_line_is_drawn_item_task_subject() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let sha = fx.routine(t);
    let rep = parse(&fx.draw_first());
    let subject = fx.git(&["log", "-1", "--format=%s", &sha]);
    assert_eq!(
        rep.drawn.iter().map(|d| d.line.clone()).collect::<Vec<_>>(),
        vec![format!("DRAWN c:{} #{t} {subject}", sha9(&sha))]
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_then_has_a_key_line_a_task_line_and_a_marked_commit_line() {
    let fx = Fx::new();
    let t = fx.task("Title for T", Some("fx"));
    let sha = fx.routine(t);
    let rep = parse(&fx.draw_first());
    assert!(rep.then_key.contains("estimate"), "{}", rep.then_key);
    assert!(
        rep.then_key.contains("excludes the lead"),
        "{}",
        rep.then_key
    );
    let task_line = rep
        .then_tasks
        .iter()
        .find(|l| l.starts_with(&format!("#{t} ")))
        .unwrap_or_else(|| panic!("no THEN task line for #{t}: {:?}", rep.then_tasks));
    assert!(task_line.ends_with("Title for T"), "{task_line}");
    let tc = rep.then_item(&format!("c:{}", sha9(&sha))).unwrap();
    assert!(
        tc.marks.contains('*'),
        "a drawn commit is marked `*`: {}",
        tc.line
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_then_task_line_is_hash_question_mark_when_the_subject_names_no_task() {
    let fx = Fx::new();
    fx.commit(&["src/a.rs"], "feat: no number here\n\nRetro: routine\n");
    let rep = parse(&fx.draw_first());
    assert!(
        rep.then_tasks.iter().any(|l| l.starts_with("#? ")),
        "{:?}",
        rep.then_tasks
    );
}

fn all_lines_capped(out: &str) {
    for l in out.lines() {
        assert!(
            l.chars().count() <= 100,
            "line over 100 chars ({}): {l}",
            l.chars().count()
        );
    }
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_every_printed_line_is_at_most_100_chars_and_longer_ones_end_in_ellipsis() {
    let fx = Fx::new();
    let long_title = "T".repeat(300);
    let t = fx.task(&long_title, Some("fx"));
    fx.activity("parked", Some(t), Some(&"w".repeat(300)), None);
    fx.commit(
        &["hooks/x.sh"],
        &format!("feat: {} #{t}\n", "s".repeat(300)),
    );
    fx.commit(
        &["src/a.rs"],
        &format!("feat: {} #{t}\n\nRetro: routine\n", "d".repeat(300)),
    );
    let out = fx.draw_first();
    all_lines_capped(&out);
    let rep = parse(&out);
    for l in rep
        .rf
        .iter()
        .map(|r| &r.line)
        .chain(rep.drawn.iter().map(|d| &d.line))
    {
        assert_eq!(l.chars().count(), 100, "{l}");
        assert!(l.ends_with('…'), "{l}");
    }
    assert!(
        rep.then_tasks.iter().any(|l| l.ends_with('…')),
        "{:?}",
        rep.then_tasks
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_a_line_of_exactly_100_chars_is_not_truncated() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    // The prefix needs the row id, known only after the row exists; id ranges are tiny
    // in a fresh db, so size the summary from the id the log call returns on a probe row.
    let probe = fx.activity("ruling", Some(t), Some("probe"), None);
    let next_id = probe + 1;
    let prefix = format!("PARKED a:{next_id} #{t} ");
    let summary = "e".repeat(100 - prefix.chars().count());
    let a = fx.activity("parked", Some(t), Some(&summary), None);
    assert_eq!(a, next_id);
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("a:{a}")).unwrap();
    assert_eq!(r.line, format!("{prefix}{summary}"));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r5_a_line_of_101_chars_ends_in_ellipsis_at_exactly_100() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let probe = fx.activity("ruling", Some(t), Some("probe"), None);
    let next_id = probe + 1;
    let prefix = format!("PARKED a:{next_id} #{t} ");
    let summary = "e".repeat(101 - prefix.chars().count());
    let a = fx.activity("parked", Some(t), Some(&summary), None);
    assert_eq!(a, next_id);
    let rep = parse(&fx.draw_first());
    let r = rep.rf_item(&format!("a:{a}")).unwrap();
    assert_eq!(r.line.chars().count(), 100);
    assert!(r.line.ends_with('…'), "{}", r.line);
}

// ---------------------------------------------------------------- R6

fn then_duration(rep: &Rep, task: i64) -> String {
    let l = rep
        .then_tasks
        .iter()
        .find(|l| l.starts_with(&format!("#{task} ")))
        .unwrap_or_else(|| panic!("no THEN line for #{task}: {:?}", rep.then_tasks));
    l.split_whitespace().nth(1).unwrap().to_string()
}

fn duration_is_minutes(tok: &str, minutes: u32) -> bool {
    let rest = tok.trim_start_matches('~');
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    !digits.is_empty() && digits.parse::<u32>().ok() == Some(minutes)
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_overlapping_transcripts_yield_the_hand_computed_minutes() {
    // A: 10:00:00 10:02:00 10:04:00; B: 10:03:00 10:05:00 10:20:00.
    // Merged: 10:00 10:02 10:03 10:04 10:05 10:20 -> gaps 120+60+60+60 = 300 s; the
    // 900 s gap exceeds 300 s and is dropped. 300 s = 5 minutes.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = fx.enc(&fx.repo);
    let first = format!("Please do #{t}");
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &first,
        &[&ts(10, 0, 0), &ts(10, 2, 0), &ts(10, 4, 0)],
    );
    fx.transcript(
        &e,
        "agent-b.jsonl",
        &first,
        &[&ts(10, 3, 0), &ts(10, 5, 0), &ts(10, 20, 0)],
    );
    let rep = parse(&fx.draw_first());
    let d = then_duration(&rep, t);
    assert!(duration_is_minutes(&d, 5), "duration token {d:?}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_gap_of_exactly_300_seconds_counts_and_301_does_not() {
    // 10:00:00, 10:05:00 (gap 300, counted), 10:10:01 (gap 301, dropped) -> 5 minutes.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = fx.enc(&fx.repo);
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &format!("#{t}"),
        &[&ts(10, 0, 0), &ts(10, 5, 0), &ts(10, 10, 1)],
    );
    let rep = parse(&fx.draw_first());
    let d = then_duration(&rep, t);
    assert!(duration_is_minutes(&d, 5), "duration token {d:?}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_fewer_than_two_timestamps_prints_tilde_question_mark() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = fx.enc(&fx.repo);
    fx.transcript(&e, "agent-a.jsonl", &format!("#{t}"), &[&ts(10, 0, 0)]);
    let rep = parse(&fx.draw_first());
    assert_eq!(then_duration(&rep, t), "~?");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_worktree_rooted_session_directories_are_read() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = format!("{}--claude-worktrees-agent-x", fx.enc(&fx.repo));
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &format!("#{t}"),
        &[&ts(10, 0, 0), &ts(10, 3, 0)],
    );
    let rep = parse(&fx.draw_first());
    let d = then_duration(&rep, t);
    assert!(duration_is_minutes(&d, 3), "duration token {d:?}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_a_sibling_checkouts_directory_is_not_opened() {
    // `<E>-sibling` is another checkout's directory; it must not feed this repo's estimate.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = format!("{}-sibling", fx.enc(&fx.repo));
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &format!("#{t}"),
        &[&ts(10, 0, 0), &ts(10, 3, 0)],
    );
    let rep = parse(&fx.draw_first());
    assert_eq!(then_duration(&rep, t), "~?");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_a_transcript_belongs_to_the_first_task_number_in_its_first_user_message() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = fx.enc(&fx.repo);
    // First `#<3-5 digits>` is #4242, so the transcript is not T's.
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &format!("see #4242 then #{t}"),
        &[&ts(10, 0, 0), &ts(10, 3, 0)],
    );
    let rep = parse(&fx.draw_first());
    assert_eq!(then_duration(&rep, t), "~?");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_a_later_run_counts_only_transcript_time_after_the_prior_drawn_at() {
    // Run 1 sees the 2025 transcripts; run 2's window opens at run 1's drawn_at (now),
    // so the same stamps are outside it.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let e = fx.enc(&fx.repo);
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &format!("#{t}"),
        &[&ts(10, 0, 0), &ts(10, 4, 0)],
    );
    let r1 = parse(&fx.draw_first());
    assert!(duration_is_minutes(&then_duration(&r1, t), 4));
    fx.routine(t);
    let r2 = parse(&fx.draw());
    assert_eq!(then_duration(&r2, t), "~?");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r6_transcript_text_never_reaches_stdout_stderr_or_brain_arguments() {
    // A marker rides in the first user message, a tool input and a tool result. Positive
    // control: the transcript IS read (the duration is computed) and brain args ARE logged.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.wrap_brain();
    let e = fx.enc(&fx.repo);
    let marker_user = "MARKER_USER_QZX81";
    fx.transcript(
        &e,
        "agent-a.jsonl",
        &format!("#{t} {marker_user}"),
        &[&ts(10, 0, 0), &ts(10, 1, 0), &ts(10, 2, 0)],
    );
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    let err = text(&o.stderr);
    let log = fx.argv_log();
    let rep = parse(&out);
    assert!(
        duration_is_minutes(&then_duration(&rep, t), 2),
        "transcript was not read"
    );
    assert!(
        log.contains("retro-run"),
        "positive control: the brain argv log holds no retro-run write"
    );
    for m in [marker_user, "MARKER_TOOL_INPUT", "MARKER_TOOL_RESULT"] {
        assert!(!out.contains(m), "{m} reached stdout");
        assert!(!err.contains(m), "{m} reached stderr");
        assert!(!log.contains(m), "{m} reached a brain argument");
    }
}

// ---------------------------------------------------------------- R7

fn pool_fixture(n: usize) -> (Fx, Vec<String>) {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let shas = (0..n).map(|_| fx.routine(t)).collect();
    (fx, shas)
}

fn assert_draw_is_rederivable(n: usize) {
    let (fx, shas) = pool_fixture(n);
    let tip = shas.last().unwrap().clone();
    let rep = parse(&fx.draw_first());
    let (_, run) = fx.runs().remove(0);
    assert_eq!(
        run["seed"].as_str(),
        Some(format!("{}..{}", fx.base, tip).as_str())
    );
    let pool = strs(&run["pool"]);
    let want_pool: Vec<String> = shas.iter().map(|s| format!("c:{}", sha9(s))).collect();
    let mut sorted_pool = pool.clone();
    sorted_pool.sort();
    let mut sorted_want = want_pool.clone();
    sorted_want.sort();
    assert_eq!(
        sorted_pool, sorted_want,
        "pool is THEN's non-memory commits"
    );
    let expect: Vec<String> = rank(run["seed"].as_str().unwrap(), &pool)
        .into_iter()
        .take(10)
        .collect();
    assert_eq!(
        strs(&run["drawn"]),
        expect,
        "drawn[] re-derived from seed and pool"
    );
    assert_eq!(
        rep.drawn.iter().map(|d| d.item.clone()).collect::<Vec<_>>(),
        expect,
        "printed DRAWN lines are the recorded draw, in rank order"
    );
    let k = n.min(10);
    assert_eq!(
        drawn_heading_counts(&rep.drawn_heading),
        Some((k, n)),
        "{}",
        rep.drawn_heading
    );
    for d in &expect {
        assert!(
            rep.then_item(d).unwrap().marks.contains('*'),
            "drawn item {d} marked `*`"
        );
    }
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r7_draw_of_twelve_is_ten_items_rederivable_from_the_recorded_seed() {
    assert_draw_is_rederivable(12);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r7_draw_of_exactly_ten_has_no_power_warning() {
    let (fx, _) = pool_fixture(10);
    let rep = parse(&fx.draw_first());
    assert_eq!(drawn_heading_counts(&rep.drawn_heading), Some((10, 10)));
    assert!(
        !rep.drawn_heading.contains("power below"),
        "{}",
        rep.drawn_heading
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r7_draw_under_ten_takes_all_and_adds_the_power_warning() {
    let (fx, _) = pool_fixture(3);
    let rep = parse(&fx.draw_first());
    assert_eq!(drawn_heading_counts(&rep.drawn_heading), Some((3, 3)));
    assert!(
        rep.drawn_heading.contains("power below PR-8's 89%"),
        "{}",
        rep.drawn_heading
    );
    assert_draw_is_rederivable_no_setup(&fx);
}

fn assert_draw_is_rederivable_no_setup(fx: &Fx) {
    let (_, run) = fx.runs().remove(0);
    let pool = strs(&run["pool"]);
    assert_eq!(
        strs(&run["drawn"]),
        rank(run["seed"].as_str().unwrap(), &pool),
        "under ten, all drawn in rank order"
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r7_draw_of_eleven_rederives_too() {
    assert_draw_is_rederivable(11);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r7_memory_only_commits_are_not_in_the_pool() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let mem = fx.commit(
        &[".claude/agent-memory/x/n.md"],
        &format!("chore: m #{t}\n"),
    );
    fx.routine(t);
    fx.draw_first();
    let pool = strs(&fx.runs()[0].1["pool"]);
    assert_eq!(pool.len(), 1, "{pool:?}");
    assert!(!pool.contains(&format!("c:{}", sha9(&mem))));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r7_failed_write_of_the_run_row_refuses_and_prints_no_section() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.wrap_brain();
    fx.set_mode("log-fail");
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert_refused(&o);
    assert!(fx.runs().is_empty());
}

// ---------------------------------------------------------------- R8

fn serve_fixture() -> (Fx, i64, String, String) {
    // One PARKED row (multi-line summary), one CONTROL commit, three pool commits.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let row = fx.activity(
        "parked",
        Some(t),
        Some("row line one\nrow line two ROWBODY"),
        None,
    );
    let sha = fx.commit(&["hooks/x.sh"], &format!("feat: ctl #{t}\n\nCOMMITBODY\n"));
    for _ in 0..3 {
        fx.routine(t);
    }
    fx.draw_first();
    (fx, t, format!("a:{row}"), format!("c:{}", sha9(&sha)))
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_next_serves_read_first_in_print_order_then_drawn_in_rank_order_then_completes() {
    let (fx, _t, _row, _ctl) = serve_fixture();
    let (run_id, run) = fx.runs().remove(0);
    let mut expect = must_read_items(&run);
    expect.extend(strs(&run["drawn"]));
    assert_eq!(expect.len(), 2 + 3);
    let printed: Vec<String> = parse(&fx.draw())
        .rf
        .iter()
        .map(|r| r.item.clone())
        .collect();
    assert_eq!(
        printed,
        must_read_items(&run),
        "row order is the print order"
    );
    for item in &expect {
        let out = fx.puck_ok(&["retro", "next"]);
        assert!(
            out.split(|c: char| !(c.is_ascii_alphanumeric() || c == ':'))
                .any(|w| w == item),
            "expected {item} to be served; got:\n{out}"
        );
        assert!(
            out.contains(&format!("retro verdict {item}")),
            "serves its verdict command:\n{out}"
        );
        fx.puck_ok(&["retro", "verdict", item, "upheld", "--by", "Tester"]);
    }
    let done = fx.puck_ok(&["retro", "next"]);
    assert_eq!(done.trim(), format!("retro complete {run_id}"));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_next_without_a_verdict_serves_the_same_item_again() {
    let (fx, ..) = serve_fixture();
    let a = fx.puck_ok(&["retro", "next"]);
    let b = fx.puck_ok(&["retro", "next"]);
    assert_eq!(a, b);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_next_prints_a_rows_whole_summary_and_a_commits_subject_body_paths_and_git_show() {
    let (fx, _t, row, ctl) = serve_fixture();
    let (_, run) = fx.runs().remove(0);
    let order = must_read_items(&run);
    for item in order {
        let out = fx.puck_ok(&["retro", "next"]);
        if item == row {
            assert!(
                out.contains("row line one") && out.contains("row line two ROWBODY"),
                "{out}"
            );
        } else if item == ctl {
            assert!(out.contains("feat: ctl"), "{out}");
            assert!(out.contains("COMMITBODY"), "{out}");
            assert!(out.contains("hooks/x.sh"), "{out}");
            assert!(out.contains(&format!("git show {}", &ctl[2..])), "{out}");
        }
        fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "Tester"]);
    }
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_next_never_serves_a_then_item_that_was_not_drawn() {
    // 12 pool commits: 10 drawn, 2 left in THEN. Served items over a full pass are
    // exactly must-reads + the 10 drawn.
    let (fx, shas) = pool_fixture(12);
    fx.draw_first();
    let (_, run) = fx.runs().remove(0);
    let drawn = strs(&run["drawn"]);
    let undrawn: Vec<String> = shas
        .iter()
        .map(|s| format!("c:{}", sha9(s)))
        .filter(|i| !drawn.contains(i))
        .collect();
    assert_eq!(undrawn.len(), 2);
    let mut served = Vec::new();
    for _ in 0..30 {
        let out = fx.puck_ok(&["retro", "next"]);
        if out.trim().starts_with("retro complete") {
            break;
        }
        let item = drawn
            .iter()
            .find(|d| out.contains(&format!("retro verdict {d} ")))
            .unwrap_or_else(|| panic!("served something outside the draw:\n{out}"))
            .clone();
        served.push(item.clone());
        fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "Tester"]);
    }
    assert_eq!(served, drawn);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_next_with_no_run_prints_retro_no_run_and_exits_zero() {
    let fx = Fx::new();
    let out = fx.puck_ok(&["retro", "next"]);
    assert_eq!(out.trim(), "retro no run");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_verdict_writes_one_row_on_the_run_that_served_the_item() {
    let (fx, ..) = serve_fixture();
    let (run_id, run) = fx.runs().remove(0);
    let item = must_read_items(&run).remove(0);
    fx.puck_ok(&[
        "retro",
        "verdict",
        &item,
        "overturned",
        "--by",
        "Peter",
        "--note",
        "he said no",
    ]);
    let rows = fx.verdicts();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["target_id"].as_i64(), Some(run_id));
    assert_eq!(rows[0]["action"].as_str(), Some("retro-verdict"));
    let s: Value = serde_json::from_str(rows[0]["summary"].as_str().unwrap()).unwrap();
    assert_eq!(s["item"].as_str(), Some(item.as_str()));
    assert_eq!(s["verdict"].as_str(), Some("overturned"));
    assert_eq!(s["by"].as_str(), Some("Peter"));
    assert_eq!(s["note"].as_str(), Some("he said no"));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_overturned_without_a_note_is_refused_and_writes_no_row() {
    let (fx, ..) = serve_fixture();
    let (_, run) = fx.runs().remove(0);
    let item = must_read_items(&run).remove(0);
    let o = fx.puck(&["retro", "verdict", &item, "overturned", "--by", "Peter"]);
    assert_refused(&o);
    assert!(fx.verdicts().is_empty());
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_verdict_on_an_item_no_run_served_is_refused_and_writes_no_row() {
    let (fx, ..) = serve_fixture();
    let o = fx.puck(&["retro", "verdict", "c:000000000", "upheld", "--by", "Peter"]);
    assert_refused(&o);
    assert!(fx.verdicts().is_empty());
}

fn one_drawn_run() -> (Fx, String) {
    let (fx, _) = pool_fixture(1);
    fx.draw_first();
    let item = strs(&fx.runs()[0].1["drawn"]).remove(0);
    (fx, item)
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_later_verdict_appends_and_the_highest_row_governs_upheld_then_overturned() {
    let (fx, item) = one_drawn_run();
    fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "L"]);
    fx.puck_ok(&[
        "retro",
        "verdict",
        &item,
        "overturned",
        "--by",
        "L",
        "--note",
        "n",
    ]);
    assert_eq!(fx.verdicts().len(), 2, "a later verdict appends");
    let rep = parse(&fx.draw());
    assert!(
        rep.signals_text()
            .contains("overturned 1 of 1 (rolling 30 drawn)"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_a_later_verdict_appends_and_the_highest_row_governs_overturned_then_upheld() {
    let (fx, item) = one_drawn_run();
    fx.puck_ok(&[
        "retro",
        "verdict",
        &item,
        "overturned",
        "--by",
        "L",
        "--note",
        "n",
    ]);
    fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "L"]);
    let rep = parse(&fx.draw());
    assert!(
        rep.signals_text()
            .contains("overturned 0 of 1 (rolling 30 drawn)"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_an_overturned_read_first_item_leaves_the_drawn_rate_unchanged() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    let a = fx.activity("parked", Some(t), Some("p"), None);
    fx.routine(t);
    fx.draw_first();
    let rf = format!("a:{a}");
    fx.puck_ok(&[
        "retro",
        "verdict",
        &rf,
        "overturned",
        "--by",
        "L",
        "--note",
        "n",
    ]);
    let drawn = strs(&fx.runs()[0].1["drawn"]).remove(0);
    fx.puck_ok(&["retro", "verdict", &drawn, "upheld", "--by", "L"]);
    let rep = parse(&fx.draw());
    assert!(
        rep.signals_text()
            .contains("overturned 0 of 1 (rolling 30 drawn)"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_rolling_window_is_the_newest_30_drawn_items_with_a_verdict() {
    // Runs draw 1, 10, 10, 10 items = 31 drawn. The single oldest (run 1) is outside the
    // window. Overturn it and one item of run 2: the rate is 1 of 30, not 2 of 31.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    for _ in 0..3 {
        for _ in 0..10 {
            fx.routine(t);
        }
        fx.draw();
    }
    let runs = fx.runs();
    assert_eq!(runs.len(), 4);
    let oldest = strs(&runs[0].1["drawn"]).remove(0);
    let in_window = strs(&runs[1].1["drawn"]).remove(0);
    for (_, run) in &runs {
        for item in strs(&run["drawn"]) {
            if item == oldest || item == in_window {
                fx.puck_ok(&[
                    "retro",
                    "verdict",
                    &item,
                    "overturned",
                    "--by",
                    "L",
                    "--note",
                    "n",
                ]);
            } else {
                fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "L"]);
            }
        }
    }
    let rep = parse(&fx.draw());
    assert!(
        rep.signals_text()
            .contains("overturned 1 of 30 (rolling 30 drawn)"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_signals_count_runs_with_no_parseable_verdict_as_unread_passes() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    fx.routine(t);
    fx.draw();
    let first_item = strs(&fx.runs()[1].1["drawn"]).remove(0);
    fx.puck_ok(&["retro", "verdict", &first_item, "upheld", "--by", "L"]);
    let rep = parse(&fx.draw());
    assert!(
        rep.signals_text()
            .contains("unread passes 1, followed by a later run"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r8_an_unparseable_verdict_row_is_named_by_id_and_counts_as_none() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    let run_id = fx.runs()[0].0.to_string();
    let bad = fx.brain_json(&[
        "activity",
        "log",
        "--actor",
        "puck-retro",
        "--action",
        "retro-verdict",
        "--target-type",
        "retro-verdict",
        "--target-id",
        &run_id,
        "--summary",
        "not json",
    ])["activity_id"]
        .as_i64()
        .unwrap();
    let rep = parse(&fx.draw());
    let s = rep.signals_text();
    assert!(
        s.contains(&bad.to_string()),
        "signals must name row {bad}:\n{s}"
    );
    assert!(
        s.contains("unread passes 1"),
        "an unparseable row counts as none:\n{s}"
    );
}

// ---------------------------------------------------------------- R9

fn unread_line(run_id: i64, fx: &Fx, tip: &str, m: usize) -> String {
    format!(
        "RETRO UNREAD: run {run_id} {}..{} in fx, 0 of {m} verdicts recorded. Continue or narrow this grant.",
        &fx.base[..7],
        &tip[..7]
    )
}

fn opening_fixture() -> (Fx, String) {
    // One PARKED row + two pool commits: m = 1 + 2.
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.activity("parked", Some(t), Some("p"), None);
    fx.routine(t);
    let tip = fx.routine(t);
    fx.draw_first();
    (fx, tip)
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_opening_prints_the_exact_unread_line_when_no_verdict_exists() {
    let (fx, tip) = opening_fixture();
    let run_id = fx.runs()[0].0;
    let out = fx.puck_ok(&["retro", "opening"]);
    assert_eq!(out.trim_end(), unread_line(run_id, &fx, &tip, 3));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_one_parseable_verdict_clears_the_unread_line() {
    let (fx, _) = opening_fixture();
    let item = strs(&fx.runs()[0].1["drawn"]).remove(0);
    fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "L"]);
    assert_eq!(fx.puck_ok(&["retro", "opening"]), "");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_an_unparseable_verdict_row_does_not_clear_the_unread_line() {
    let (fx, tip) = opening_fixture();
    let run_id = fx.runs()[0].0;
    let rid = run_id.to_string();
    fx.brain_json(&[
        "activity",
        "log",
        "--actor",
        "puck-retro",
        "--action",
        "retro-verdict",
        "--target-type",
        "retro-verdict",
        "--target-id",
        &rid,
        "--summary",
        "garbage",
    ]);
    let out = fx.puck_ok(&["retro", "opening"]);
    assert_eq!(out.trim_end(), unread_line(run_id, &fx, &tip, 3));
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_opening_with_no_run_prints_nothing_and_exits_zero() {
    let fx = Fx::new();
    assert_eq!(fx.puck_ok(&["retro", "opening"]), "");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_opening_without_brain_prints_a_line_saying_so_and_exits_zero() {
    let (fx, _) = opening_fixture();
    fs::remove_file(fx.bin.join("brain")).unwrap();
    let out = fx.puck_ok(&["retro", "opening"]);
    assert_eq!(out.trim_end().lines().count(), 1, "{out:?}");
    assert!(out.to_lowercase().contains("brain"), "{out:?}");
    assert!(!out.starts_with("RETRO UNREAD"), "{out:?}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_opening_on_a_tracker_error_prints_a_line_saying_so_and_exits_zero() {
    let (fx, _) = opening_fixture();
    fx.wrap_brain();
    fx.set_mode("all-fail");
    let out = fx.puck_ok(&["retro", "opening"]);
    assert_eq!(out.trim_end().lines().count(), 1, "{out:?}");
    assert!(!out.starts_with("RETRO UNREAD"), "{out:?}");
}

fn hook(fx: &Fx, cwd: &Path) -> Output {
    use std::io::Write;
    let mut child = fx
        .puck_cmd(&fx.root)
        .args(["hook", "retro-opening"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = serde_json::json!({
        "hook_event_name": "SessionStart",
        "session_id": "s1",
        "cwd": cwd.to_str().unwrap(),
    });
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_hook_retro_opening_acts_as_opening_for_the_payloads_cwd() {
    // The hook process runs outside the repo; the payload's cwd names it.
    let (fx, tip) = opening_fixture();
    let run_id = fx.runs()[0].0;
    let o = hook(&fx, &fx.repo);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains(&unread_line(run_id, &fx, &tip, 3)),
        "stdout: {}",
        text(&o.stdout)
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r9_hook_is_silent_for_an_unregistered_repo() {
    let fx = Fx::unregistered();
    let o = hook(&fx, &fx.repo);
    assert!(o.status.success());
    assert_eq!(text(&o.stdout), "");
    assert_eq!(text(&o.stderr), "");
}

// ---------------------------------------------------------------- T16: the brain gate
// (#4814; spec docs/specs/2026-11-19-puck-config.md R-11 criteria 1 and 2, R-18)

impl Fx {
    fn ds2(&self) -> PathBuf {
        self.home.join(".config/puck/brain.toml")
    }

    /// DS-2 naming a database path that does not exist, and returns that path.
    fn ds2_naming_a_missing_database(&self) -> PathBuf {
        let db = self.root.join("absent").join("tracker.db");
        fs::write(
            self.ds2(),
            format!("[database]\npath = {:?}\n", db.display().to_string()),
        )
        .unwrap();
        db
    }
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r18_draw_with_no_ds2_refuses_brain_not_set_up_and_runs_no_brain() {
    // Given a drawable repo, a logging brain beside puck, and no DS-2
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.wrap_brain();
    fs::remove_file(fx.ds2()).unwrap();
    // When draw runs
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    // Then exit 1, nothing on stdout, the one refusal line as the whole stderr, no brain call
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), "");
    assert_eq!(text(&o.stderr), "brain-not-set-up: brain-config-absent\n");
    assert_eq!(fx.argv_log(), "", "brain was invoked");
    assert!(fx.runs().is_empty());
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r11_draw_with_a_missing_database_runs_no_brain_and_creates_no_file() {
    // Given DS-2 naming a database that does not exist, and a logging brain beside puck
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.wrap_brain();
    let db = fx.ds2_naming_a_missing_database();
    // When draw runs
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    // Then the refusal names the id only, the brain log is empty and no file exists at the path
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert_eq!(text(&o.stderr), "brain-not-set-up: database-not-found\n");
    assert_eq!(fx.argv_log(), "", "brain was invoked");
    assert!(!db.exists() && !db.parent().unwrap().exists());
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r11_opening_and_its_hook_with_a_missing_database_run_no_brain() {
    // Given an opening that would print RETRO UNREAD when set up, then DS-2 naming a missing database
    let (fx, _) = opening_fixture();
    fx.wrap_brain();
    let db = fx.ds2_naming_a_missing_database();
    // When `retro opening` and the retro-opening hook run
    let opening = fx.puck(&["retro", "opening"]);
    let hooked = hook(&fx, &fx.repo);
    // Then, by R-19, the command refuses (exit 1, empty stdout, the one id line as its whole
    // stderr, never the path) and the hook refuses silently (exit 0, nothing printed); neither
    // claims an unread run, and no brain ran
    assert_eq!(opening.status.code(), Some(1), "{}", text(&opening.stderr));
    assert_eq!(text(&opening.stdout), "");
    assert_eq!(
        text(&opening.stderr),
        "brain-not-set-up: database-not-found\n"
    );
    assert_eq!(hooked.status.code(), Some(0), "{}", text(&hooked.stderr));
    assert_eq!(text(&hooked.stdout), "");
    assert_eq!(text(&hooked.stderr), "");
    assert_eq!(fx.argv_log(), "", "brain was invoked");
    assert!(!db.exists());
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r11_with_ds2_naming_an_existing_database_no_retro_surface_prints_brain_not_set_up() {
    // Given the set-up fixture
    let (fx, tip) = opening_fixture();
    let run_id = fx.runs()[0].0;
    // When opening, the hook and a second draw run
    let opening = fx.puck_ok(&["retro", "opening"]);
    let hooked = hook(&fx, &fx.repo);
    let draw = fx.puck(&["retro", "draw"]);
    // Then none prints brain-not-set-up, and the brain was reached (the control)
    assert_eq!(opening.trim_end(), unread_line(run_id, &fx, &tip, 3));
    for out in [
        opening,
        text(&hooked.stdout),
        text(&hooked.stderr),
        text(&draw.stdout),
        text(&draw.stderr),
    ] {
        assert!(!out.contains("brain-not-set-up"), "{out:?}");
    }
}

fn plugin_hooks() -> Value {
    serde_json::from_str(
        &fs::read_to_string(repo_root().join("plugin-public/hooks/hooks.json")).unwrap(),
    )
    .unwrap()
}

fn retro_hook_registrations(doc: &Value) -> Vec<(String, Value, Value)> {
    let mut found = Vec::new();
    for (event, groups) in doc["hooks"].as_object().unwrap() {
        for g in groups.as_array().unwrap() {
            for h in g["hooks"].as_array().unwrap() {
                if h["args"] == serde_json::json!(["hook", "retro-opening"]) {
                    found.push((event.clone(), g.clone(), h.clone()));
                }
            }
        }
    }
    found
}

#[test]
fn r9_hooks_json_registers_retro_opening_exactly_once_under_session_start() {
    let found = retro_hook_registrations(&plugin_hooks());
    assert_eq!(found.len(), 1, "registrations: {found:?}");
    let (event, group, hook) = &found[0];
    assert_eq!(event, "SessionStart");
    assert_eq!(hook["type"].as_str(), Some("command"));
    assert_eq!(
        hook["command"].as_str(),
        Some("${CLAUDE_PLUGIN_ROOT}/bin/puck")
    );
    assert!(
        group.get("matcher").is_none(),
        "must fire on every session start"
    );
}

fn run_project_hooks_check(root: &Path) -> Output {
    Command::new("python3")
        .current_dir(repo_root())
        .arg("scripts/check-project-hooks.py")
        .env("CHECK_PROJECT_HOOKS_ROOT", root)
        .output()
        .unwrap()
}

#[test]
fn r9_check_project_hooks_fails_a_hooks_json_without_retro_opening() {
    // Seed: the real hooks.json with every retro-opening registration removed.
    let mut doc = plugin_hooks();
    for groups in doc["hooks"].as_object_mut().unwrap().values_mut() {
        for g in groups.as_array_mut().unwrap() {
            g["hooks"]
                .as_array_mut()
                .unwrap()
                .retain(|h| h["args"] != serde_json::json!(["hook", "retro-opening"]));
        }
    }
    let tmp = TempDir::new().unwrap();
    let d = tmp.path().join("plugin-public/hooks");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("hooks.json"), doc.to_string()).unwrap();
    let o = run_project_hooks_check(tmp.path());
    assert!(
        !o.status.success(),
        "check-project-hooks must require retro-opening; stdout: {} stderr: {}",
        text(&o.stdout),
        text(&o.stderr)
    );
}

#[test]
fn r9_check_project_hooks_passes_the_real_hooks_json() {
    let o = run_project_hooks_check(&repo_root());
    assert!(o.status.success(), "{}", text(&o.stderr));
    let script = fs::read_to_string(repo_root().join("scripts/check-project-hooks.py")).unwrap();
    assert!(
        script.contains("retro-opening"),
        "REQUIRED does not name the hook"
    );
}

// ---------------------------------------------------------------- R10

#[test]
fn r10_puck_md_no_longer_says_not_built() {
    let s = fs::read_to_string(repo_root().join("plugin-public/agents/Puck.md")).unwrap();
    for retired in [
        "The script it calls for is not built",
        "`#4531` builds it",
        "the unread-retro line cannot emit",
    ] {
        assert!(
            !s.contains(retired),
            "retired sentence is back: {retired:?}"
        );
    }
}

#[test]
fn r10_elicitation_envelope_no_longer_says_not_built() {
    let s = fs::read_to_string(
        repo_root().join("plugin-public/skills/brief/references/elicitation-envelope.md"),
    )
    .unwrap();
    for retired in ["The script is not built", "the unread line cannot emit"] {
        assert!(
            !s.contains(retired),
            "retired sentence is back: {retired:?}"
        );
    }
}

#[test]
fn r10_puck_md_opens_a_grants_reply_with_opening_and_names_trigs_row_actions() {
    let s = fs::read_to_string(repo_root().join("plugin-public/agents/Puck.md")).unwrap();
    assert!(s.contains("puck retro opening"));
    for a in [
        "parked",
        "parked-for-peter",
        "retro-item",
        "hard-stop",
        "incident",
        "deviation",
        "security",
        "scope-premise",
        "open-decision",
        "open-question",
    ] {
        assert!(s.contains(a), "Puck.md must name TRIG action {a:?}");
    }
}

#[test]
fn r10_merge_skill_names_the_four_retro_line_values() {
    let s = fs::read_to_string(repo_root().join("plugin-public/skills/merge/SKILL.md")).unwrap();
    assert!(s.contains("Retro:"), "no `Retro:` line named");
    let named: BTreeMap<&str, bool> = ["security", "scope", "deviation", "routine"]
        .iter()
        .map(|v| {
            (
                *v,
                s.contains(&format!("Retro: {v}")) || s.contains(&format!("`{v}`")),
            )
        })
        .collect();
    assert!(
        named.values().all(|b| *b),
        "values named as Retro: values: {named:?}"
    );
}

// ---------------------------------------------------------------- fix round (#4545)
//
// Added after review; the tests above are the red suite and are unchanged except the
// lead-authorised edits (the standing Cargo.lock test removed, R10 pinned to the retired
// sentences, the R6 marker control keyed to the run row, header and comment wording).

control_cases! {
    r4_control_segment_hook: "src/hook.rs";
    r4_control_segment_check: "scripts/check-foo.py";
    r4_control_segment_gate: "src/gate.rs";
    r4_control_dir_rules: "plugin-public/rules/x.md";
    r4_control_dir_cargo: ".cargo/config.toml";
}

/// The oracle for "must not reach the output", written apart from the code under test.
fn hostile(c: char) -> bool {
    (c.is_control() && c != '\n')
        || matches!(
            c,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
                | '\u{E0000}'..='\u{E007F}'
        )
}

fn assert_no_hostile(what: &str, out: &str) {
    for c in out.chars() {
        assert!(!hostile(c), "{what} carries U+{:04X}:\n{out}", c as u32);
    }
}

const H: &str = "\u{1b}[2J\u{9b}\u{202a}\u{202e}\u{2066}\u{2069}\u{200b}\u{200f}\u{2028}\u{2029}\u{feff}\u{e0041}\u{e007f}";

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn m4_hostile_text_in_every_untrusted_field_never_reaches_draw_or_next_raw() {
    let fx = Fx::new();
    let t = fx.task(&format!("Title{H}end"), Some("fx"));
    fx.activity(
        "parked",
        Some(t),
        Some(&format!("sum{H}mary\nFORGED row line {H}")),
        None,
    );
    let path = format!("hooks/a{H}b\nc.sh");
    fx.commit(
        &[&path],
        &format!("feat: sub{H}ject #{t}\n\nbody{H}line\nFORGED body line\n"),
    );
    fx.routine(t);
    let out = fx.draw_first();
    assert_no_hostile("draw", &out);
    let mut seen = 0;
    for _ in 0..8 {
        let out = fx.puck_ok(&["retro", "next"]);
        if out.trim().starts_with("retro complete") {
            break;
        }
        seen += 1;
        assert_no_hostile("next", &out);
        let tool_prefixes = [
            "untrusted data follows",
            "end of untrusted data",
            "git show ",
            "puck retro verdict ",
        ];
        for (i, l) in out.lines().enumerate() {
            let data = l.starts_with("| ") || l == "|";
            let tool = i == 0 || tool_prefixes.iter().any(|p| l.starts_with(p));
            assert!(data || tool, "unprefixed line {l:?} in:\n{out}");
            if l.contains("FORGED") {
                assert!(data, "an untrusted line without the data prefix: {l:?}");
            }
        }
        let item = out
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .to_string();
        fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "L"]);
    }
    assert!(
        seen >= 3,
        "the row, the control commit and a drawn commit were served"
    );
}

fn run_row_json(repo: &str) -> String {
    serde_json::json!({
        "repo": repo,
        "base": "a".repeat(40),
        "tip": "b".repeat(40),
        "seed": format!("{}..{}", "a".repeat(40), "b".repeat(40)),
        "drawn_at": "2026-01-01T00:00:00Z",
        "max_activity_id": 0,
        "chain_broken": false,
        "must_read": [{"item": "a:1", "tier": "PARKED"}],
        "pool": [],
        "drawn": [],
    })
    .to_string()
}

fn log_run_row(fx: &Fx, summary: &str) {
    fx.brain_json(&[
        "activity",
        "log",
        "--actor",
        "puck-retro",
        "--action",
        "retro-run",
        "--target-type",
        "retro-run",
        "--summary",
        summary,
    ]);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn a_second_repos_run_is_ignored_by_draw_next_verdict_and_opening() {
    let fx = Fx::new();
    fx.other_repo();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    log_run_row(&fx, &run_row_json("other"));
    assert_eq!(fx.puck_ok(&["retro", "next"]).trim(), "retro no run");
    assert_eq!(fx.puck_ok(&["retro", "opening"]), "");
    let v = fx.puck(&["retro", "verdict", "a:1", "upheld", "--by", "L"]);
    assert_refused(&v);
    assert!(
        text(&v.stderr).starts_with("item-not-served"),
        "{}",
        text(&v.stderr)
    );
    assert!(fx.verdicts().is_empty());
    // The other repo's run is not this repo's prior run: a first run still needs --base.
    let d = fx.puck(&["retro", "draw"]);
    assert_refused(&d);
    assert!(
        text(&d.stderr).starts_with("base-required"),
        "{}",
        text(&d.stderr)
    );
    fx.draw_first();
    let mine: Vec<_> = fx
        .runs()
        .into_iter()
        .filter(|(_, r)| r["repo"] == "fx")
        .collect();
    assert_eq!(mine.len(), 1);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn another_repos_unparseable_run_row_does_not_stop_this_repo_but_an_unreadable_one_does() {
    let fx = Fx::new();
    fx.other_repo();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    log_run_row(&fx, r#"{"repo":"other","tip":"not a sha"}"#);
    fx.draw_first();
    log_run_row(&fx, "not json at all");
    let o = fx.puck(&["retro", "next"]);
    assert_refused(&o);
    assert!(
        text(&o.stderr).starts_with("run-row-unparseable"),
        "{}",
        text(&o.stderr)
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn a_reprint_comes_from_the_record_when_a_task_loses_its_repo_afterwards() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.activity("parked", Some(t), Some("kept row"), None);
    let first = fx.draw_first();
    let moved = fx.brain(&["task", "update", &t.to_string(), "--repo", "none"]);
    assert!(moved.status.success(), "{}", text(&moved.stderr));
    let again = fx.draw();
    let region = |out: &str| -> Vec<String> {
        let lines: Vec<String> = out.lines().map(str::to_string).collect();
        let a = lines
            .iter()
            .position(|l| l.starts_with("READ FIRST"))
            .unwrap();
        let b = lines.iter().position(|l| l.starts_with("THEN")).unwrap();
        lines[a + 1..b].to_vec()
    };
    assert_eq!(region(&first), region(&again));
    assert!(again.contains("kept row"), "{again}");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn a_run_with_nothing_to_read_is_silent_and_not_an_unread_pass() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.commit(
        &[".claude/agent-memory/x/n.md"],
        &format!("chore: m #{t}\n"),
    );
    fx.draw_first();
    let run = &fx.runs()[0].1;
    assert!(run["must_read"].as_array().unwrap().is_empty());
    assert!(run["drawn"].as_array().unwrap().is_empty());
    assert_eq!(fx.puck_ok(&["retro", "opening"]), "");
    let rep = parse(&fx.draw());
    assert!(
        rep.signals_text()
            .contains("unread passes 0, followed by a later run 0"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn a_registered_repo_git_cannot_open_prints_the_unavailable_line_not_silence() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    let cfg = fx.repo.join(".git/config");
    let mut c = fs::read_to_string(&cfg).unwrap();
    c.push_str("[core]\n\trepositoryformatversion = 1\n[extensions]\n\tbogusextension = true\n");
    fs::write(&cfg, c).unwrap();
    let out = fx.puck_ok(&["retro", "opening"]);
    assert!(
        out.starts_with("RETRO: opening check unavailable"),
        "{out:?}"
    );
    assert_eq!(out.trim_end().lines().count(), 1);
    let h = hook(&fx, &fx.repo);
    assert!(h.status.success());
    assert!(
        text(&h.stdout).starts_with("RETRO: opening check unavailable"),
        "{}",
        text(&h.stdout)
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn verdict_note_file_is_read_and_conflicts_with_note() {
    let (fx, item) = one_drawn_run();
    let nf = fx.root.join("note.txt");
    fs::write(&nf, "a long note\nwith 'quotes' and \"more\"\n").unwrap();
    fx.puck_ok(&[
        "retro",
        "verdict",
        &item,
        "overturned",
        "--by",
        "L",
        "--note-file",
        nf.to_str().unwrap(),
    ]);
    let s: Value = serde_json::from_str(fx.verdicts()[0]["summary"].as_str().unwrap()).unwrap();
    assert_eq!(
        s["note"].as_str(),
        Some("a long note\nwith 'quotes' and \"more\"")
    );
    let both = fx.puck(&[
        "retro",
        "verdict",
        &item,
        "overturned",
        "--by",
        "L",
        "--note",
        "x",
        "--note-file",
        nf.to_str().unwrap(),
    ]);
    assert!(!both.status.success());
    let missing = fx.puck(&[
        "retro",
        "verdict",
        &item,
        "overturned",
        "--by",
        "L",
        "--note-file",
        "/nonexistent/n",
    ]);
    assert_refused(&missing);
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn next_prints_two_concrete_verdict_commands_and_the_full_sha() {
    let (fx, item) = one_drawn_run();
    let out = fx.puck_ok(&["retro", "next"]);
    assert!(
        out.contains(&format!("puck retro verdict {item} upheld --by <name>\n")),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "puck retro verdict {item} overturned --by <name> --note <text>\n"
        )),
        "{out}"
    );
    assert!(!out.contains("upheld|overturned"));
    let full = out
        .lines()
        .find_map(|l| l.strip_prefix("git show "))
        .expect("git show line");
    assert_eq!(full.len(), 40, "{full}");
    assert!(full.starts_with(&item[2..]));
}

fn stub_brain(fx: &Fx, verb: (&str, &str), stdout: &str) {
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = '{}' ] && [ \"$2\" = '{}' ]; then printf '%s' '{}'; exit 0; fi\nexec '{}' \"$@\"\n",
        verb.0,
        verb.1,
        stdout,
        fx.real_brain.display()
    );
    let p = fx.bin.join("brain");
    drop(fs::remove_file(&p));
    fs::write(&p, script).unwrap();
    make_exec(&p);
}

fn refused_with(fx: &Fx, id: &str) {
    let o = fx.puck(&["retro", "draw", "--base", &fx.base]);
    assert_refused(&o);
    assert!(text(&o.stderr).starts_with(id), "{}", text(&o.stderr));
    assert!(fx.runs().is_empty(), "a bad read writes no row");
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn r2_every_absent_key_in_a_brain_read_is_refused() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let row = serde_json::json!({"id":5,"actor":"a","action":"x","task_id":null,
        "target_type":null,"target_id":null,"summary":null,"created_at":"2020-01-01 00:00:00"});
    for key in [
        "id",
        "actor",
        "action",
        "task_id",
        "target_type",
        "target_id",
        "summary",
        "created_at",
    ] {
        let mut r = row.clone();
        r.as_object_mut().unwrap().remove(key);
        stub_brain(
            &fx,
            ("activity", "list"),
            &serde_json::json!([r]).to_string(),
        );
        refused_with(&fx, "brain-bad-json");
    }
    for (verb, body) in [
        (("task", "list"), r#"[{"id":1001,"title":"T"}]"#),
        (("task", "list"), r#"[{"id":1001,"repo":null}]"#),
        (("task", "list"), r#"[{"title":"T","repo":null}]"#),
        (("repo", "list"), r#"[{"name":"fx"}]"#),
        (("repo", "list"), r#"[{"path":"/x"}]"#),
    ] {
        stub_brain(&fx, verb, body);
        refused_with(&fx, "brain-bad-json");
    }
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn header_counts_pin_commits_rows_scanned_rows_surfaced() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.routine(t);
    fx.commit(&["src/a.rs"], &format!("feat: a #{t}\n"));
    fx.activity("parked", Some(t), Some("p"), None);
    fx.activity("ruling", Some(t), Some("r"), None);
    fx.activity("landed", Some(t), Some("l"), None);
    let rep = parse(&fx.draw_first());
    assert!(
        rep.header_text()
            .contains("commits 3, rows scanned 3, rows surfaced 1"),
        "{}",
        rep.header_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn read_first_prints_in_trig_order_whatever_the_age_of_its_items() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.commit(&["hooks/x.sh"], &format!("feat: ctl #{t}\n"));
    fx.commit(&["Cargo.toml"], &format!("feat: dep #{t}\n"));
    fx.activity("incident", Some(t), Some("i"), None);
    fx.activity("parked", Some(t), Some("p"), None);
    let rep = parse(&fx.draw_first());
    let tiers: Vec<&str> = rep.rf.iter().map(|r| r.tier.as_str()).collect();
    assert_eq!(tiers, ["PARKED", "INCIDENT", "DEPENDENCY", "CONTROL"]);
}

fn three_runs(verdict_on_run: usize) -> Rep {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    fx.draw_first();
    for _ in 0..2 {
        fx.routine(t);
        fx.draw();
    }
    let item = strs(&fx.runs()[verdict_on_run].1["drawn"]).remove(0);
    fx.puck_ok(&["retro", "verdict", &item, "upheld", "--by", "L"]);
    parse(&fx.draw())
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn unread_passes_followed_by_a_later_run_counts_the_unread_runs_a_later_run_followed() {
    // A verdict only on run 3: runs 1 and 2 are unread and both were followed.
    let rep = three_runs(2);
    assert!(
        rep.signals_text()
            .contains("unread passes 2, followed by a later run 2"),
        "{}",
        rep.signals_text()
    );
    // A verdict only on run 1: runs 2 and 3 are unread, and only run 2 was followed.
    let rep = three_runs(0);
    assert!(
        rep.signals_text()
            .contains("unread passes 2, followed by a later run 1"),
        "{}",
        rep.signals_text()
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn draw_and_the_hook_work_from_a_linked_worktree() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let wt = fx.root.join("lane");
    fx.git(&["worktree", "add", "-q", wt.to_str().unwrap(), "-b", "lane"]);
    let o = fx
        .puck_cmd(&wt)
        .args(["retro", "draw", "--base", &fx.base])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let runs = fx.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].1["repo"], "fx");
    let h = hook(&fx, &wt);
    assert!(h.status.success());
    assert!(
        text(&h.stdout).starts_with("RETRO UNREAD: run"),
        "{}",
        text(&h.stdout)
    );
}

fn raw_transcript(fx: &Fx, file: &str, lines: &[Vec<u8>]) -> PathBuf {
    let d = fx
        .home
        .join(".claude/projects")
        .join(fx.enc(&fx.repo))
        .join("sess1/subagents");
    fs::create_dir_all(&d).unwrap();
    let mut bytes = Vec::new();
    for l in lines {
        bytes.extend_from_slice(l);
        bytes.push(b'\n');
    }
    fs::write(d.join(file), bytes).unwrap();
    d.join(file)
}

fn stamp_line(kind: &str, content: &str, when: &str) -> Vec<u8> {
    serde_json::json!({"type": kind, "timestamp": when,
        "message": {"role": kind, "content": content}})
    .to_string()
    .into_bytes()
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn a_non_utf8_line_and_an_oversized_line_do_not_end_the_transcript() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let huge = format!(
        "{{\"type\":\"user\",\"x\":\"{}\"}}",
        "z".repeat(9 * 1024 * 1024)
    );
    raw_transcript(
        &fx,
        "agent-a.jsonl",
        &[
            stamp_line("user", &format!("#{t}"), &ts(10, 0, 0)),
            stamp_line("assistant", "a", &ts(10, 2, 0)),
            b"\xff\xfe not utf-8 \xff".to_vec(),
            huge.into_bytes(),
            stamp_line("assistant", "b", &ts(10, 4, 0)),
        ],
    );
    let rep = parse(&fx.draw_first());
    assert!(
        duration_is_minutes(&then_duration(&rep, t), 4),
        "{:?}",
        rep.then_tasks
    );
}

#[test]
#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]
fn a_transcript_last_modified_before_the_window_is_not_read() {
    let fx = Fx::new();
    let t = fx.task("T", Some("fx"));
    fx.routine(t);
    let p = raw_transcript(
        &fx,
        "agent-a.jsonl",
        &[
            stamp_line("user", &format!("#{t}"), &ts(10, 0, 0)),
            stamp_line("assistant", "a", &ts(10, 3, 0)),
        ],
    );
    let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
    // 2001, before the fixture's 2020 base commit.
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    let rep = parse(&fx.draw_first());
    assert_eq!(then_duration(&rep, t), "~?");
}

// ------------------------------------------------------------------ S-16 / R-13
// The setup helper for a test that needs a real `brain` (#4642).
// R-13: take `dist/brain` in the brain checkout; fail setup, naming that path and
// R-10's command (`scripts/brain-dist-check`), when it is absent, not executable, or
// its `--version` fails or reports `unknown`; never skip. The checkout is a parameter
// so no case touches process environment or the real checkout.
// Never the `brain` beside the built `puck`, never PATH, and no skip branch.
fn real_brain_for(repo: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let dist_brain = repo.join("dist/brain");
    let refuse = |why: &str| -> ! {
        panic!(
            "fixture setup: {} {why}; run `scripts/brain-dist-check` (R-10), which means \
             `just ci on main in brain's primary checkout`",
            dist_brain.display()
        )
    };
    let meta = fs::metadata(&dist_brain).unwrap_or_else(|_| refuse("is absent"));
    if !meta.is_file() {
        refuse("is not a regular file");
    }
    if meta.permissions().mode() & 0o111 == 0 {
        refuse("is not executable");
    }
    let out = std::process::Command::new(&dist_brain)
        .arg("--version")
        .env_clear()
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap_or_else(|_| refuse("could not run --version"));
    if !out.status.success() {
        refuse("--version failed");
    }
    // The same parse R-10's step uses: a trailing `(<sha>)` group with no whitespace or
    // parentheses inside, and the SHA is not `unknown`.
    let stdout = String::from_utf8_lossy(&out.stdout);
    let sha = stdout
        .trim()
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once('('))
        .map(|(_, sha)| sha)
        .filter(|sha| {
            !sha.is_empty() && !sha.contains(|c: char| c.is_whitespace() || c == '(' || c == ')')
        });
    match sha {
        None => refuse("--version printed no (<sha>)"),
        Some("unknown") => refuse("--version reports unknown"),
        Some(_) => {}
    }
    dist_brain
}

/// The runner's real home, for the fixtures that need a real `brain`: `PUCK_RUNNER_HOME`
/// when `just ci-rust` set it (its `cargo test` runs under a fixture `HOME`, R-20), else
/// `HOME`. Setup fails, naming both, when the value is unset or relative.
fn real_home() -> PathBuf {
    match std::env::var_os("PUCK_RUNNER_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
    {
        Some(h) if h.is_absolute() => h,
        other => panic!(
            "fixture setup: PUCK_RUNNER_HOME and HOME are unset or relative ({other:?}); cannot resolve dist/brain"
        ),
    }
}

/// Inserts task 1000, so the fixture's tasks get ids from 1001 (R6 matches `#<3-5 digits>`);
/// `brain task create` takes no id. The workspace carries no SQLite crate, so the one row
/// is written by `python3 -I` and its stdlib `sqlite3`.
fn seed_placeholder_task(db: &Path) {
    let out = Command::new("python3")
        .args([
            "-I",
            "-c",
            "import sqlite3, sys; c = sqlite3.connect(sys.argv[1]); c.execute(sys.argv[2]); c.commit()",
        ])
        .arg(db)
        .arg(
            "INSERT INTO tasks (id, title, created_by, created_at, updated_at) \
             VALUES (1000, 'placeholder', 'fixture', '2026-11-03 04:18:03', '2026-11-03 04:18:03')",
        )
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "inserting the placeholder task: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// R-18 (#4814): a DS-2 naming the fixture's database, so the fixture's brain reads as set
/// up. Written by the fixture, not the shared spawn helper, because the database is the
/// fixture's own `tracker.db`, not the file the helper names.
fn write_ds2(home: &Path, db: &Path) {
    let dir = home.join(".config").join("puck");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("brain.toml"),
        format!("[database]\npath = {:?}\n", db.display().to_string()),
    )
    .unwrap();
}

/// Run the helper against `repo`; return the panic message of the setup failure, or
/// `None` when setup did not fail.
fn r13_setup_failure(repo: &Path) -> Option<String> {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| real_brain_for(repo)));
    res.err().map(|p| {
        p.downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_string()))
            .unwrap_or_default()
    })
}

/// A fixture checkout whose `dist/brain` is `script` at `mode` (`None`: no file at all).
fn r13_home(script: Option<(&str, u32)>) -> (TempDir, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;
    let tmp = TempDir::new().unwrap();
    let repo = fs::canonicalize(tmp.path()).unwrap().join("brain");
    let dist_brain = repo.join("dist/brain");
    fs::create_dir_all(dist_brain.parent().unwrap()).unwrap();
    if let Some((body, mode)) = script {
        fs::write(&dist_brain, body).unwrap();
        fs::set_permissions(&dist_brain, fs::Permissions::from_mode(mode)).unwrap();
    }
    (tmp, repo, dist_brain)
}

fn r13_assert_setup_fails_naming(repo: &Path, dist_brain: &Path) {
    let msg = r13_setup_failure(repo).unwrap_or_else(|| {
        panic!(
            "setup did not fail for a bad {}: the helper returned a path (a skip or a silent pass)",
            dist_brain.display()
        )
    });
    assert!(
        msg.contains(&dist_brain.display().to_string()),
        "setup failure does not name {}: {msg}",
        dist_brain.display()
    );
    assert!(
        msg.contains("brain-dist-check"),
        "setup failure does not name R-10's command (scripts/brain-dist-check): {msg}"
    );
}

#[test]
fn s16_dist_brain_absent_fails_setup_naming_the_path() {
    // Given a checkout with no dist/brain
    let (_tmp, repo, dist_brain) = r13_home(None);
    // When setup runs / Then it fails naming the path and R-10's command, no skip
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_dist_brain_not_executable_fails_setup_naming_the_path() {
    // Given a dist/brain with mode 0644
    let (_tmp, repo, dist_brain) =
        r13_home(Some(("#!/bin/sh\necho 'brain 0.1.0 (abc1234)'\n", 0o644)));
    // When setup runs / Then it fails naming the path and R-10's command
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_dist_brain_version_reporting_unknown_fails_setup_naming_the_path() {
    // Given a dist/brain whose --version reports `unknown`
    let (_tmp, repo, dist_brain) =
        r13_home(Some(("#!/bin/sh\necho 'brain 0.1.0 (unknown)'\n", 0o755)));
    // When setup runs / Then it fails naming the path and R-10's command
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_dist_brain_version_failing_fails_setup_naming_the_path() {
    // Given a dist/brain whose --version exits 1 (R-13: "its --version fails")
    let (_tmp, repo, dist_brain) = r13_home(Some(("#!/bin/sh\nexit 1\n", 0o755)));
    // When setup runs / Then it fails naming the path and R-10's command
    r13_assert_setup_fails_naming(&repo, &dist_brain);
}

#[test]
fn s16_control_valid_dist_brain_is_the_one_setup_returns() {
    // Given a valid dist/brain under the fixture checkout
    let (_tmp, repo, dist_brain) =
        r13_home(Some(("#!/bin/sh\necho 'brain 0.1.0 (abc1234)'\n", 0o755)));
    // When setup runs
    let got = r13_setup_failure(&repo);
    // Then it does not fail, and it takes that path, not the brain beside puck
    assert_eq!(got, None, "setup failed on a valid dist/brain");
    assert_eq!(real_brain_for(&repo), dist_brain);
}
