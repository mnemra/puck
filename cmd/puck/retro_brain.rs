//! The tracker door for `puck retro` (R2). The tool reads and writes the tracker only
//! through the `brain` binary that sits beside this one: no path, no database engine,
//! no fallback to `PATH`. `brain`'s stdout is parsed into typed values here; a missing
//! `brain`, a non-zero exit, bad JSON, an absent key or a read that hit its row limit
//! is a refusal, never an empty answer. The locator is gated (R-18): while R-9's verdict
//! is not set up, it refuses `brain-not-set-up` before it looks for `brain`.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::brain_verdict::{Verdict, verdict};
use crate::retro_types::{Refusal, Row, RunRecord, VerdictRecord, flatten};

/// `brain activity list` has no "all" mode; this is the limit the spec names. A read
/// that returns this many rows may have been cut off, so it refuses.
pub const ACTIVITY_LIMIT: usize = 1_000_000;

/// The actor every row this tool writes carries (Data Model).
pub const ACTOR: &str = "puck-retro";
pub const RUN_TYPE: &str = "retro-run";
pub const VERDICT_TYPE: &str = "retro-verdict";

pub struct Brain {
    exe: PathBuf,
}

/// A read that returns as many rows as the limit may have been cut off by it.
pub fn check_limit(returned: usize) -> Result<(), Refusal> {
    if returned >= ACTIVITY_LIMIT {
        Err(Refusal::new(
            "read-truncated",
            format!(
                "brain activity list returned {returned} rows, its limit; the read may be cut off"
            ),
        ))
    } else {
        Ok(())
    }
}

/// What the tool needs of a task: which repo it belongs to, and its title.
pub struct TaskInfo {
    pub repo: Option<String>,
    pub title: String,
}

/// A registered repo: `brain repo list`'s name and path.
pub struct RepoEntry {
    pub name: String,
    pub path: PathBuf,
}

/// `brain carrier root show`'s identity for a cwd.
pub struct CarrierRoot {
    pub repo: String,
    pub name: String,
}

/// A carrier snapshot as `brain carrier get` prints it.
pub struct Carrier {
    pub date: String,
    pub sequence: u64,
    pub body: String,
}

/// An `in_progress` task, as far as `puck status` reads it. `title` and `updated_at` are
/// already flattened.
pub struct ProgressTask {
    pub id: i64,
    pub title: String,
    pub updated_at: String,
    pub repo: Option<String>,
}

impl Brain {
    /// `brain` is the file beside `current_exe`.
    pub fn beside_current_exe() -> Result<Self, Refusal> {
        Self::locate(verdict(), std::env::current_exe())
    }

    /// The R-18 gate, then the locator. Not set up refuses `brain-not-set-up` before
    /// `current_exe` is read or `brain` looked for, so it wins over `brain-missing`. The
    /// message is R-9's closed reason id and nothing else: the verdict's detail (paths,
    /// causes) is not model text (R-11), and this refusal reaches `puck status`'s output.
    /// How `brain` is found beside the binary is unchanged (R-15).
    fn locate(verdict: Verdict, current_exe: io::Result<PathBuf>) -> Result<Self, Refusal> {
        match verdict {
            Verdict::SetUp { .. } => {}
            Verdict::NotSetUp { reason, .. } => {
                return Err(Refusal::new("brain-not-set-up", reason.id()));
            }
        }
        let me = current_exe.map_err(|e| {
            Refusal::new("brain-missing", format!("cannot locate this binary: {e}"))
        })?;
        let dir = me
            .parent()
            .ok_or_else(|| Refusal::new("brain-missing", "this binary has no parent directory"))?;
        let exe = dir.join("brain");
        if exe.is_file() {
            Ok(Self { exe })
        } else {
            Err(Refusal::new(
                "brain-missing",
                format!("no `brain` beside {}", me.display()),
            ))
        }
    }

    /// Runs `brain <args> --json`. Stdin is closed and stderr is captured, so nothing
    /// `brain` says reaches this process's own stderr ahead of a refusal line.
    fn json(&self, args: &[&str]) -> Result<Value, Refusal> {
        let verb = args.iter().take(2).copied().collect::<Vec<_>>().join(" ");
        let out = Command::new(&self.exe)
            .args(args)
            .arg("--json")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| Refusal::new("brain-failed", format!("cannot run brain {verb}: {e}")))?;
        if !out.status.success() {
            let code = out
                .status
                .code()
                .map_or_else(|| "a signal".to_owned(), |c| format!("exit {c}"));
            let err = String::from_utf8_lossy(&out.stderr);
            let first = flatten(err.lines().next().unwrap_or(""));
            return Err(Refusal::new(
                "brain-failed",
                format!("brain {verb} failed ({code}): {first}"),
            ));
        }
        serde_json::from_slice(&out.stdout).map_err(|e| {
            Refusal::new(
                "brain-bad-json",
                format!("brain {verb} printed invalid JSON: {e}"),
            )
        })
    }

    /// Every activity row, or every row of one actor and target type. Always at the
    /// full limit.
    pub fn activity(&self, only: Option<(&str, &str)>) -> Result<Vec<Row>, Refusal> {
        let limit = ACTIVITY_LIMIT.to_string();
        let mut args = vec!["activity", "list"];
        if let Some((actor, target_type)) = only {
            args.extend(["--actor", actor, "--target-type", target_type]);
        }
        args.extend(["--limit", &limit]);
        let v = self.json(&args)?;
        let arr = v.as_array().ok_or_else(|| {
            Refusal::new(
                "brain-bad-json",
                "brain activity list did not print an array",
            )
        })?;
        check_limit(arr.len())?;
        arr.iter()
            .map(|r| {
                Row::from_value(r).map_err(|why| {
                    Refusal::new("brain-bad-json", format!("brain activity list row: {why}"))
                })
            })
            .collect()
    }

    pub fn repos(&self) -> Result<Vec<RepoEntry>, Refusal> {
        let v = self.json(&["repo", "list"])?;
        let bad = |why: &str| Refusal::new("brain-bad-json", format!("brain repo list: {why}"));
        v.as_array()
            .ok_or_else(|| bad("not an array"))?
            .iter()
            .map(|r| {
                let name = r
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("entry lacks `name`"))?;
                let path = r
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("entry lacks `path`"))?;
                Ok(RepoEntry {
                    name: name.to_owned(),
                    path: PathBuf::from(path),
                })
            })
            .collect()
    }

    /// Every task by id, from one `brain task list`.
    pub fn tasks(&self) -> Result<HashMap<i64, TaskInfo>, Refusal> {
        let v = self.json(&["task", "list"])?;
        let bad = |why: &str| Refusal::new("brain-bad-json", format!("brain task list: {why}"));
        let mut map = HashMap::new();
        for t in v.as_array().ok_or_else(|| bad("not an array"))? {
            let id = t
                .get("id")
                .and_then(Value::as_i64)
                .ok_or_else(|| bad("task lacks `id`"))?;
            let title = t
                .get("title")
                .and_then(Value::as_str)
                .map(flatten)
                .ok_or_else(|| bad("task lacks `title`"))?;
            let repo = match t.get("repo").ok_or_else(|| bad("task lacks `repo`"))? {
                Value::Null => None,
                Value::String(s) => Some(s.clone()),
                _ => return Err(bad("`repo` is neither a string nor null")),
            };
            map.insert(id, TaskInfo { repo, title });
        }
        Ok(map)
    }

    /// The carrier root `brain` resolves `cwd` to (`puck status` R7): the `--repo` and
    /// `--name` its later reads carry. A missing or non-string key is a refusal.
    pub fn carrier_root(&self, cwd: &str) -> Result<CarrierRoot, Refusal> {
        let v = self.json(&["carrier", "root", "show", "--cwd", cwd])?;
        let bad =
            |why: &str| Refusal::new("brain-bad-json", format!("brain carrier root show: {why}"));
        let field = |key: &str| {
            v.get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| bad(&format!("no string `{key}`")))
        };
        Ok(CarrierRoot {
            repo: field("repo")?,
            name: field("name")?,
        })
    }

    /// The newest carrier for `repo`/`name`; `None` for the empty object `brain` prints
    /// when the root has none yet.
    pub fn carrier_latest(&self, repo: &str, name: &str) -> Result<Option<Carrier>, Refusal> {
        let v = self.json(&["carrier", "get", "--repo", repo, "--name", name])?;
        let bad = |why: &str| Refusal::new("brain-bad-json", format!("brain carrier get: {why}"));
        let obj = v.as_object().ok_or_else(|| bad("not an object"))?;
        if obj.is_empty() {
            return Ok(None);
        }
        let date = obj
            .get("date")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("no string `date`"))?
            .to_owned();
        let sequence = obj
            .get("sequence")
            .and_then(Value::as_u64)
            .ok_or_else(|| bad("no integer `sequence`"))?;
        let body = obj
            .get("body")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("no string `body`"))?
            .to_owned();
        Ok(Some(Carrier {
            date,
            sequence,
            body,
        }))
    }

    /// Every `in_progress` task, or those of one repo (`--repo`, by name). Always one
    /// `brain task list`; the unfiltered form is how `puck status` counts null-repo tasks.
    pub fn tasks_in_progress(&self, repo: Option<&str>) -> Result<Vec<ProgressTask>, Refusal> {
        let mut args = vec!["task", "list", "--status", "in_progress"];
        if let Some(r) = repo {
            args.extend(["--repo", r]);
        }
        let v = self.json(&args)?;
        let bad = |why: &str| Refusal::new("brain-bad-json", format!("brain task list: {why}"));
        v.as_array()
            .ok_or_else(|| bad("not an array"))?
            .iter()
            .map(|t| {
                let id = t
                    .get("id")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| bad("task lacks `id`"))?;
                let title = t
                    .get("title")
                    .and_then(Value::as_str)
                    .map(flatten)
                    .ok_or_else(|| bad("task lacks `title`"))?;
                let updated_at = t
                    .get("updated_at")
                    .and_then(Value::as_str)
                    .map(flatten)
                    .ok_or_else(|| bad("task lacks `updated_at`"))?;
                let repo = match t.get("repo").ok_or_else(|| bad("task lacks `repo`"))? {
                    Value::Null => None,
                    Value::String(s) => Some(s.clone()),
                    _ => return Err(bad("`repo` is neither a string nor null")),
                };
                Ok(ProgressTask {
                    id,
                    title,
                    updated_at,
                    repo,
                })
            })
            .collect()
    }

    /// This repo's runs, oldest first. A `retro-run` row that does not parse refuses
    /// when it is this repo's, or when its `repo` cannot be read (it might be): an
    /// unreadable prior tip would otherwise restart the chain unseen. Another repo's bad
    /// row is none of this repo's business.
    pub fn runs(&self, repo: &str) -> Result<Vec<RunRecord>, Refusal> {
        let mut rows = self.activity(Some((ACTOR, RUN_TYPE)))?;
        rows.sort_by_key(|r| r.id);
        let mut runs = Vec::new();
        for row in &rows {
            if RunRecord::repo_of(row).is_some_and(|r| r != repo) {
                continue;
            }
            let run = RunRecord::parse(row).map_err(|why| {
                Refusal::new(
                    "run-row-unparseable",
                    format!("retro-run row {} does not parse: {why}", row.id),
                )
            })?;
            runs.push(run);
        }
        Ok(runs)
    }

    /// Every `retro-verdict` row, parsed where it parses: `(parsed, unparseable ids)`.
    pub fn verdicts(&self) -> Result<(Vec<VerdictRecord>, Vec<Row>), Refusal> {
        let mut rows = self.activity(Some((ACTOR, VERDICT_TYPE)))?;
        rows.sort_by_key(|r| r.id);
        let mut good = Vec::new();
        let mut bad = Vec::new();
        for row in rows {
            match VerdictRecord::parse(&row) {
                Some(v) => good.push(v),
                None => bad.push(row),
            }
        }
        Ok((good, bad))
    }

    /// Logs one row as `puck-retro` and returns its activity id.
    pub fn log(
        &self,
        action_and_type: &str,
        target_id: Option<i64>,
        summary: &str,
    ) -> Result<i64, Refusal> {
        let tid = target_id.map(|t| t.to_string());
        let mut args = vec![
            "activity",
            "log",
            "--actor",
            ACTOR,
            "--action",
            action_and_type,
            "--target-type",
            action_and_type,
        ];
        if let Some(t) = &tid {
            args.extend(["--target-id", t]);
        }
        args.extend(["--summary", summary]);
        let v = self.json(&args).map_err(|r| {
            Refusal::new(
                "write-failed",
                format!("the {action_and_type} row was not written: {}", r.message),
            )
        })?;
        v.get("activity_id")
            .and_then(Value::as_i64)
            .filter(|id| *id > 0)
            .ok_or_else(|| {
                Refusal::new(
                    "write-failed",
                    format!("brain did not return an id for the {action_and_type} row"),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_one_row_under_the_limit_passes_and_one_at_it_refuses() {
        assert_eq!(check_limit(ACTIVITY_LIMIT - 1), Ok(()));
        let at = check_limit(ACTIVITY_LIMIT).unwrap_err();
        assert_eq!(at.id, "read-truncated");
        assert_eq!(check_limit(999_999), Ok(()));
        assert_eq!(check_limit(1_000_000).unwrap_err().id, "read-truncated");
    }

    // ---- T16 / R-18: the gate sits inside the locator; not set up wins over brain-missing.

    use crate::brain_verdict::Reason;

    /// A name, not the literal at each call, so R-18's grep for the locator's join over
    /// `cmd libs` finds the locator's own call alone.
    const BRAIN_FILE: &str = "brain";

    fn exe_in(dir: &std::path::Path) -> io::Result<PathBuf> {
        Ok(dir.join("puck"))
    }

    fn not_set_up(reason: Reason) -> Verdict {
        // A detail that must never reach the refusal (R-11: closed ids only).
        Verdict::NotSetUp {
            reason,
            detail: "/tmp/leaky-detail brain.toml".to_owned(),
        }
    }

    fn set_up() -> Verdict {
        Verdict::SetUp {
            database: PathBuf::from("/db"),
        }
    }

    /// R-18 Rust: with no `brain` beside the binary, every R-9 reason id refuses
    /// `brain-not-set-up` with the id as the whole message, never `brain-missing`.
    #[test]
    fn r18_not_set_up_wins_over_brain_missing_for_every_reason() {
        let dir = tempfile::TempDir::new().unwrap();
        for reason in Reason::ALL {
            let got = Brain::locate(not_set_up(reason), exe_in(dir.path()));
            let r = got.err().expect("a refusal");
            assert_eq!(r.id, "brain-not-set-up", "{reason:?}");
            assert_eq!(r.message, reason.id(), "{reason:?}");
        }
    }

    /// R-18 Rust: not set up refuses even when a `brain` sits beside the binary.
    #[test]
    fn r18_not_set_up_refuses_with_a_brain_present() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join(BRAIN_FILE), b"").unwrap();
        for reason in Reason::ALL {
            let r = Brain::locate(not_set_up(reason), exe_in(dir.path()))
                .err()
                .expect("a refusal");
            assert_eq!(
                (r.id, r.message.as_str()),
                ("brain-not-set-up", reason.id())
            );
        }
    }

    /// R-18 Rust: the gate comes before the locator reads anything, so an unreadable
    /// `current_exe` under a not-set-up verdict is still `brain-not-set-up`.
    #[test]
    fn r18_not_set_up_comes_before_the_current_exe_read() {
        let err = io::Error::other("no exe");
        let r = Brain::locate(not_set_up(Reason::BrainConfigAbsent), Err(err))
            .err()
            .expect("a refusal");
        assert_eq!(r.id, "brain-not-set-up");
        assert_eq!(r.message, "brain-config-absent");
    }

    /// R-18 criterion 3 (DS-2 and no `brain`): set up and no `brain` is `brain-missing`.
    #[test]
    fn r18_set_up_with_no_brain_is_brain_missing() {
        let dir = tempfile::TempDir::new().unwrap();
        let r = Brain::locate(set_up(), exe_in(dir.path()))
            .err()
            .expect("a refusal");
        assert_eq!(r.id, "brain-missing");
    }

    /// R-18: set up and a `brain` beside the binary locates that file, unchanged (R-15).
    #[test]
    fn r18_set_up_with_a_brain_beside_it_locates_it() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join(BRAIN_FILE), b"").unwrap();
        match Brain::locate(set_up(), exe_in(dir.path())) {
            Ok(b) => assert_eq!(b.exe, dir.path().join(BRAIN_FILE)),
            Err(r) => panic!("expected the locator to succeed, got {r}"),
        }
    }
}
