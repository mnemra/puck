//! Fixtures the convergence tests share (`commands.rs`, `hooks.rs`, `surfaces.rs`; R-19, R-11
//! and R-15 of `docs/specs/2026-11-19-puck-config.md`): a bounded run that reads output from
//! files and never from a pipe (a pipe end can be inherited by a child forked on a sibling
//! test thread), a throwaway git repository, and R-9's nine reason ids each on its fixture.
//!
//! The spawn of the built `puck` is `support::puck`, in `support/mod.rs`, and nowhere here.

// Fixture helpers: clippy.toml's carve-outs reach only `#[test]` fn bodies, and a fixture that
// cannot be built should panic the test.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support; a broken fixture should panic, not propagate"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tempfile::TempDir;

pub const BOUND: Duration = Duration::from_secs(10);
pub const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");
/// The R-10 refusal line, R-19's one stderr line, up to its id.
pub const REFUSAL: &str = "brain-not-set-up";

pub struct Run {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Runs `cmd` in `cwd` with `stdin` on its standard input, bounded at [`BOUND`]: a child still
/// running then is killed and the test fails. Streams go through files in `scratch`.
pub fn run(mut cmd: Command, cwd: &Path, stdin: &[u8], scratch: &Path) -> Run {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    fs::create_dir_all(scratch).unwrap();
    let (si, so, se) = (
        scratch.join(format!("stdin.{n}")),
        scratch.join(format!("stdout.{n}")),
        scratch.join(format!("stderr.{n}")),
    );
    fs::write(&si, stdin).unwrap();
    let mut child = cmd
        .current_dir(cwd)
        .stdin(if stdin.is_empty() {
            // R-19 c3: stdin is `/dev/null` for a command that is given none.
            Stdio::null()
        } else {
            Stdio::from(fs::File::open(&si).unwrap())
        })
        .stdout(Stdio::from(fs::File::create(&so).unwrap()))
        .stderr(Stdio::from(fs::File::create(&se).unwrap()))
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > BOUND {
            drop(child.kill());
            drop(child.wait());
            panic!("{cmd:?} did not exit within {BOUND:?}: a hang, not a verdict");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Run {
        code: status.code(),
        out: String::from_utf8_lossy(&fs::read(&so).unwrap()).into_owned(),
        err: String::from_utf8_lossy(&fs::read(&se).unwrap()).into_owned(),
    }
}

/// `dst` takes `src`'s environment edits (set and removed variables), so a `Command` for a
/// copied or symlinked `puck` runs under the shared helper's `HOME` and `BRAIN_*` handling.
pub fn copy_env(src: &Command, dst: &mut Command) {
    for (key, value) in src.get_envs() {
        match value {
            Some(value) => dst.env(key, value),
            None => dst.env_remove(key),
        };
    }
}

/// A git repository at `dir` with one commit, so `HEAD` resolves.
pub fn git_repo(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let repo = git2::Repository::init(dir).unwrap();
    fs::write(dir.join("README.md"), "x\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("README.md")).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = git2::Signature::now("t", "t@example.invalid").unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "seed", &tree, &[])
        .unwrap();
}

/// `dir`'s files, recursively, as sorted `(path, size)` pairs: what a "no file created" check
/// compares before and after.
pub fn listing(dir: &Path) -> Vec<(PathBuf, u64)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, u64)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).unwrap();
            out.push((path.clone(), meta.len()));
            if meta.is_dir() {
                walk(&path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out.sort();
    out
}

/// A DS-2 body naming `database`.
pub fn ds2_body(database: &Path) -> String {
    format!("[database]\npath = {:?}\n", database.display().to_string())
}

/// One of R-9's nine reason ids on its fixture. `home` is the `HOME` a spawn gets (empty for
/// `no-usable-home`); `base` holds everything the fixture wrote, so a test can check no
/// string of it reaches the model.
pub struct ReasonFx {
    pub id: &'static str,
    pub base: PathBuf,
    pub home: PathBuf,
    _tmp: TempDir,
}

impl Drop for ReasonFx {
    fn drop(&mut self) {
        // The mode-000 fixture must be removable by the TempDir's own cleanup.
        let locked = self.base.join("locked");
        if locked.exists() {
            drop(fs::set_permissions(
                &locked,
                fs::Permissions::from_mode(0o755),
            ));
        }
    }
}

/// R-9's reason ids on their fixtures, `database-path-unreadable` skipped as root as R-9's own
/// criterion is. With `ds1_guard_off`, DS-1 holds `resume_guard_disable = true` (R-11 c5's
/// fixture); without it, no DS-1 is written.
pub fn reason_fixtures(ds1_guard_off: bool) -> Vec<ReasonFx> {
    let ids = [
        "no-usable-home",
        "brain-config-absent",
        "brain-config-unreadable",
        "brain-config-unparseable",
        "database-path-missing",
        "database-path-relative",
        "database-not-found",
        "database-not-a-file",
        "database-path-unreadable",
    ];
    let mut all = Vec::new();
    for id in ids {
        // SAFETY: geteuid has no preconditions and cannot fail.
        if id == "database-path-unreadable" && unsafe { libc::geteuid() } == 0 {
            println!("skipped: running as root");
            continue;
        }
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let home = base.join("home");
        fs::create_dir_all(home.join(".config").join("puck")).unwrap();
        let ds2 = home.join(".config").join("puck").join("brain.toml");
        let body: Option<Vec<u8>> = match id {
            "no-usable-home" | "brain-config-absent" => None,
            // Over R16's 64 KiB.
            "brain-config-unreadable" => Some(format!("#{}\n", "a".repeat(65_540)).into_bytes()),
            // The database path is on the offending line.
            "brain-config-unparseable" => Some(
                format!("[database]\npath = \"{}\n", home.join("zqxj.db").display()).into_bytes(),
            ),
            "database-path-missing" => Some(b"[file]\nroot = \"/zqxj-root\"\n".to_vec()),
            "database-path-relative" => Some(b"[database]\npath = \"a/b/c.db\"\n".to_vec()),
            "database-not-found" => Some(ds2_body(&base.join("gone-zqxj.db")).into_bytes()),
            "database-not-a-file" => Some(ds2_body(&base).into_bytes()),
            _ => {
                let locked = base.join("locked");
                fs::create_dir_all(&locked).unwrap();
                let body = ds2_body(&locked.join("brain.db")).into_bytes();
                fs::write(&ds2, &body).unwrap();
                fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
                None
            }
        };
        if let Some(body) = body {
            fs::write(&ds2, body).unwrap();
        }
        if ds1_guard_off && id != "no-usable-home" {
            let ds1 = home.join(".config").join(PLUGIN).join("home.toml");
            fs::create_dir_all(ds1.parent().unwrap()).unwrap();
            fs::write(ds1, "resume_guard_disable = true\n").unwrap();
        }
        let spawn_home = if id == "no-usable-home" {
            PathBuf::new()
        } else {
            home
        };
        all.push(ReasonFx {
            id,
            base,
            home: spawn_home,
            _tmp: tmp,
        });
    }
    all
}

/// What DS-2 names in a [`Tree`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Db {
    /// No DS-2 at all.
    NoDs2,
    /// An existing empty regular file.
    Existing,
    /// A path whose parent directory does not exist.
    Missing,
}

/// A plugin tree as the hooks resolve it (R-15): `<plugin>/bin/puck` a copy of the built
/// `puck`, `<plugin>/bin/brain` a stand-in that logs its arguments, and the real hooks and
/// their scripts copied beside them. `home`, `repo` and `tmpdir` are directories the test made.
pub struct Tree {
    _tmp: TempDir,
    pub base: PathBuf,
    pub home: PathBuf,
    pub repo: PathBuf,
    pub tmpdir: PathBuf,
    pub plugin: PathBuf,
    /// The path DS-2 names when it names a missing database.
    pub missing_db: PathBuf,
}

/// The plugin's source tree, `plugin-public/`.
fn plugin_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin-public")
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap().flatten() {
        let name = entry.file_name();
        if name == "__pycache__" {
            continue;
        }
        let to = dst.join(&name);
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// A stand-in script at `path` that appends its arguments to `<its dir>/<log>` and exits 0.
pub fn logging_stand_in(path: &Path, log: &str) {
    fs::write(
        path,
        format!("#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/{log}\"\nexit 0\n"),
    )
    .unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Tree {
    pub fn new(db: Db) -> Self {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, repo, tmpdir, plugin) = (
            base.join("home"),
            base.join("repo"),
            base.join("tmp"),
            base.join("plugin"),
        );
        for dir in [&home, &tmpdir, &plugin.join("bin")] {
            fs::create_dir_all(dir).unwrap();
        }
        git_repo(&repo);
        copy_dir(&plugin_source().join("hooks"), &plugin.join("hooks"));
        copy_dir(&plugin_source().join("scripts"), &plugin.join("scripts"));
        let built = PathBuf::from(crate::support::puck(Some(&home), false).get_program());
        fs::copy(built, plugin.join("bin").join("puck")).unwrap();
        logging_stand_in(&plugin.join("bin").join("brain"), "brain.log");
        let missing_db = base.join("nodb").join("brain.db");
        let tree = Self {
            _tmp: tmp,
            base,
            home,
            repo,
            tmpdir,
            plugin,
            missing_db,
        };
        tree.write_ds2(db);
        tree
    }

    fn write_ds2(&self, db: Db) {
        let named = match db {
            Db::NoDs2 => return,
            Db::Missing => self.missing_db.clone(),
            Db::Existing => {
                let path = self.home.join("brain.db");
                fs::write(&path, b"").unwrap();
                path
            }
        };
        let dir = self.home.join(".config").join("puck");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("brain.toml"), ds2_body(&named)).unwrap();
    }

    pub fn scratch(&self) -> PathBuf {
        self.base.join("scratch")
    }

    /// The tree's copied `puck`, under the shared helper's `HOME` and `BRAIN_*` handling, with
    /// `TMPDIR` the tree's own.
    pub fn puck(&self) -> Command {
        let mut cmd = Command::new(self.plugin.join("bin").join("puck"));
        copy_env(&crate::support::puck(Some(&self.home), false), &mut cmd);
        cmd.env("TMPDIR", &self.tmpdir);
        cmd
    }

    /// `python3 <plugin>/hooks/<name>`, as `hooks.json` registers it, in the same environment.
    pub fn python_hook(&self, name: &str) -> Command {
        let mut cmd = Command::new("python3");
        cmd.arg(self.plugin.join("hooks").join(name));
        copy_env(&crate::support::puck(Some(&self.home), false), &mut cmd);
        cmd.env("TMPDIR", &self.tmpdir);
        cmd
    }

    /// What the `brain` beside the tree's `puck` was called with, one line per call.
    pub fn brain_calls(&self) -> String {
        fs::read_to_string(self.plugin.join("bin").join("brain.log")).unwrap_or_default()
    }

    /// Every file under the tree's base but its scratch area (where `run` keeps the child's
    /// captures), for a before-and-after comparison: a write anywhere else, a hook's state
    /// directory or its payload `cwd` included, shows. `__pycache__` is left out too: the
    /// interpreter writes bytecode beside a Python hook's imports, whatever the hook does.
    pub fn snapshot(&self) -> Vec<(PathBuf, u64)> {
        let scratch = self.scratch();
        listing(&self.base)
            .into_iter()
            .filter(|(path, _)| {
                !path.starts_with(&scratch)
                    && !path.components().any(|c| c.as_os_str() == "__pycache__")
            })
            // A directory's own size changes with its entries, which are listed themselves.
            .map(|(path, len)| {
                if path.is_dir() {
                    (path, 0)
                } else {
                    (path, len)
                }
            })
            .collect()
    }
}
