// The root `clippy.toml` carve-outs reach code inside `#[test]` functions only;
// this file's fixture helpers sit outside them, so they carry their own
// `#[expect]` (the pattern `merge_content_tier.rs` and `home.rs` use).
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "fixture helpers; a broken fixture should panic, not propagate"
)]

//! Black-box RED-PHASE acceptance tests for the agent-memory carry,
//! DELIVERY 1 (task `#3614`; closes `#4138`), written by Glitch from
//! `docs/specs/2026-09-17-agent-memory-carry.md` revision 7 (R29, R30, R6, R7,
//! R31, R34, R8, R21) with `docs/specs/puck-merge.md` R48 and
//! `docs/specs/2026-10-16-puck-home.md` R10, and from nothing the
//! implementation does.
//!
//! Every assertion crosses a process boundary: the built `puck` binary is
//! driven against real git repositories in temp directories, and the result is
//! read back from exit codes, stdout/stderr, and the bytes, inodes and mtimes
//! of files in the primary checkout's store. No `merge_core` type is called and
//! no `cmd/puck` function is called.
//!
//! **Sanctioned reads, declared** (none of them taught an assertion; each was
//! read for plumbing only):
//! - `cmd/puck/tests/merge_content_tier.rs`: the `Fx` fixture (per-test
//!   `HOME` and `XDG_CONFIG_HOME`, R49's isolation probe, `assert_cmd`
//!   plumbing, `RestoreMode`, `run_bounded`, the orphan-worktree builder).
//! - `cmd/puck/tests/home.rs`: what `puck home delete` needs to get past
//!   liveness (the `.git/info/exclude` line, the list file, a worktree at
//!   `.claude/worktrees/<name>` on `worktree-<name>`, `ps`/`lsof`/`git` on
//!   `PATH`, `env_clear`).
//! - `cmd/puck/build.rs` and `cmd/puck/tests/home.rs`: `PUCK_PLUGIN_NAME`, the
//!   segment of `<git-common-dir>/<plugin>/memory-carry/lock` (spec R8 gives
//!   the path; the plugin name is a build-time constant).
//! - `libs/merge-core/error.rs` (`stderr_line`): the first stderr line is
//!   `<reason-id>: <message>`, which is what the "first line" assertions use.
//! - `cmd/puck/home.rs`, `cmd/puck/merge.rs`, `libs/merge-core/memory.rs`:
//!   scanned as TEXT by the static criteria R29 and R31 name (a grep with its
//!   control). No behaviour was learned from them.
//!
//! **Delivery boundary.** S-CARRY-1 to -4, -10 (its precondition is "the hook
//! has already run"), the hook legs of S-CARRY-5 and -15, R8's criteria 2 and
//! 3, and the `hook_reclaim.rs` half of R29's call-site criterion belong to
//! R32 (delivery 2) and are NOT here. `puck-merge.md` §7's count of 16
//! `s_carry_` tests is therefore not reachable from this file alone.
//!
//! **Not here, routed back as white-box** (they call the carry's
//! classify/apply/check step functions or the verb's stderr renderer): S-CARRY-11,
//! -12, -14; R31's interposition criteria; R21's unit and step criteria; R34's
//! unit and step criteria; S-DEL-26 and the library-boundary move of
//! `r21_standin_recovery_output_is_the_manual_cp_line_only`;
//! `error_codes_pin_the_table`; puck-home R10's truncate-before-check
//! criterion. They are given as Given/When/Then in the hand-off report.
//!
//! **Walk order.** Carry spec R30 (amended 2026-10-22) pins
//! the population's order: ascending worktree-relative path, compared component
//! by component, each component by its bytes. S-DEL-41 and the component-wise
//! test below rest on it. The same amendment pins where the `memory:` lines
//! sit on stderr (last), that a FIFO refusal names the entry on its FIRST line,
//! and that worktree index lines are de-duplicated by normalised form.
//!
//! **Second amendment** (2026-10-25): a directory the carry
//! creates gets its own `written:` line (F-WRITTEN); a sidecar counts once, as a
//! conflict (F-COUNT); R48's refusal-path ordering has a black-box fixture
//! (S-DEL-15's `target/locked/`); an R31 temporary file whose removal fails is a
//! written path at exit 4, reachable on macOS through `chflags uappnd`.
//!
//! **Rounds 2-4 of the spec** (the carry spec revision 7 as
//! amended 2026-10-28 three times): the carry's temporary files live in
//! `<primary>/.claude/.puck-carry-tmp/` (R31, F-TMPLOC), named `<pid>-<n>`
//! (R34); the sweep removes only names of that form and names every other entry
//! on a `memory: could not remove` line (R34, F-SWEEP); a created temporary
//! directory is a `written:` path (R31, section 6.2); R29 refuses a key that is
//! not printable and no longer refuses `.puck-carry-tmp-` in a key; R30 no
//! longer reserves a note name; R6 refuses a link on every population file's
//! destination path; and R34's lost-notes criterion is checked by
//! `assert_lost_notes_outcome` below, neutral between fix shapes. Tests whose
//! criterion those amendments retired are removed or rewritten, and each says
//! which requirement did it.
//!
//! Left to the implementer (white-box or grep criteria, not written here): the
//! in-crate tests of R29's key bytes, R30's order and escaping functions, R31's
//! `after_apply` interposition tests and its taken-temporary-name test (the
//! first name the carry tries is `<pid>-0`, and a black-box run cannot know the
//! child's pid), R21's four, R34's name-pattern and step-level tests, every R35
//! criterion (doc examples, `include_str!` test, `cleanup.rs` test, the greps),
//! R29's `fn r29_a_..._infix` and R30's reserved-name function-name greps.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::time::{Duration, Instant, SystemTime};

use assert_cmd::Command;
use tempfile::TempDir;

/// The plugin-name segment of the lock path `<common>/<plugin>/memory-carry/lock`.
const PLUGIN: &str = env!("PUCK_PLUGIN_NAME");

/// An ignored store note, repo-relative.
const NOTE: &str = ".claude/agent-memory/x/note.md";
/// Store-ignored: the whole of `.claude/` is ignored.
const STORE_IGNORED: &str = ".claude/\n";
/// Re-including: `.claude/` content is ignored but the memory store is re-included.
const REINCLUDE: &str = ".claude/*\n!.claude/agent-memory/\n";

// ═══════════════════════════════════════════════════════════════════════
// Fixture plumbing
// ═══════════════════════════════════════════════════════════════════════

/// A primary checkout, a SEPARATE holder directory for linked worktrees (a
/// worktree inside the primary shows up as untracked there), a per-test
/// `HOME`/`XDG_CONFIG_HOME`, and a scratch directory.
struct Fx {
    repo: TempDir,
    wt_holder: TempDir,
    home: TempDir,
    aux: TempDir,
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Out {
    fn first_line(&self) -> String {
        self.stderr.lines().next().unwrap_or_default().to_string()
    }

    fn dump(&self) -> String {
        format!(
            "exit {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.code, self.stdout, self.stderr
        )
    }

    fn stderr_has_line(&self, line: &str) -> bool {
        self.stderr.lines().any(|l| l == line)
    }

    /// The index of the first stderr line equal to `line`.
    fn stderr_pos(&self, line: &str) -> Option<usize> {
        self.stderr.lines().position(|l| l == line)
    }

    /// `line` is on stderr, comes after the last `landed-by:` line, and sits in
    /// the final block: puck-merge R48 (amended 2026-10-22) says that on exit 0
    /// the `memory:` lines "come last, after R36's `landed-by:` line and R46's
    /// `working-tree:` and `ignored-removed:` lines where those are printed", so
    /// no stderr line after `line` is anything but a `memory:` line, and every
    /// non-`memory:` line precedes it.
    fn assert_follows_landed_by(&self, line: &str) {
        let pos = self.stderr_pos(line);
        assert!(pos.is_some(), "no stderr line {line:?}\n{}", self.dump());
        let last_landed = self
            .stderr
            .lines()
            .enumerate()
            .filter(|(_, l)| l.starts_with("landed-by:"))
            .map(|(i, _)| i)
            .max();
        assert!(last_landed.is_some(), "no landed-by line\n{}", self.dump());
        assert!(
            pos > last_landed,
            "{line:?} precedes landed-by\n{}",
            self.dump()
        );
        let first_memory = self
            .stderr
            .lines()
            .position(|l| l.starts_with("memory:"))
            .unwrap_or(usize::MAX);
        for (i, l) in self.stderr.lines().enumerate() {
            assert!(
                i < first_memory || l.starts_with("memory:"),
                "{l:?} follows the first memory line: the memory lines must come last\n{}",
                self.dump()
            );
        }
    }

    /// No stderr line begins `memory:` (R48: the merge verbs print the
    /// `memory:` lines only when the carry's population is non-empty).
    fn assert_no_memory_lines(&self) {
        assert!(
            !self.stderr.lines().any(|l| l.starts_with("memory:")),
            "{}",
            self.dump()
        );
    }
}

fn from_output(o: std::process::Output) -> Out {
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).to_string(),
        stderr: String::from_utf8_lossy(&o.stderr).to_string(),
    }
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn find_tool(name: &str) -> PathBuf {
    for dir in ["/bin", "/usr/bin", "/usr/sbin", "/sbin", "/usr/local/bin"] {
        let p = Path::new(dir).join(name);
        if p.exists() {
            return p;
        }
    }
    panic!("inconclusive: host has no {name}");
}

impl Fx {
    /// A primary on `main` with an identity and one commit, a fresh home, and
    /// R49's isolation probe asserted.
    fn new() -> Fx {
        let fx = Fx {
            repo: TempDir::new().unwrap(),
            wt_holder: TempDir::new().unwrap(),
            home: TempDir::new().unwrap(),
            aux: TempDir::new().unwrap(),
        };
        fx.git(fx.repo_path(), &["init", "-q", "-b", "main"]);
        fx.git(fx.repo_path(), &["config", "user.name", "glitch-tests"]);
        fx.git(
            fx.repo_path(),
            &["config", "user.email", "glitch-tests@example.invalid"],
        );
        fx.git(
            fx.repo_path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        fx.assert_isolation_probe();
        fx
    }

    fn repo_path(&self) -> &Path {
        self.repo.path()
    }

    fn wt(&self, name: &str) -> PathBuf {
        self.wt_holder.path().join(name)
    }

    fn aux_path(&self, name: &str) -> PathBuf {
        self.aux.path().join(name)
    }

    fn primary_store(&self) -> PathBuf {
        self.repo_path().join(".claude/agent-memory")
    }

    /// The carry's temporary directory, beside the store (R31, F-TMPLOC).
    fn carry_tmp(&self) -> PathBuf {
        self.repo_path().join(".claude/.puck-carry-tmp")
    }

    fn git_cmd(&self, dir: &Path, args: &[&str]) -> StdCommand {
        let mut c = StdCommand::new("git");
        c.arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("GIT_AUTHOR_NAME", "glitch-memory-carry")
            .env("GIT_AUTHOR_EMAIL", "glitch@example.invalid")
            .env("GIT_COMMITTER_NAME", "glitch-memory-carry")
            .env("GIT_COMMITTER_EMAIL", "glitch@example.invalid");
        c
    }

    fn git(&self, dir: &Path, args: &[&str]) {
        let out = self.git_cmd(dir, args).output().unwrap();
        assert!(
            out.status.success(),
            "fixture command failed: git -C {} {args:?}\nstderr: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn git_out(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.git_cmd(dir, args).output().unwrap();
        assert!(
            out.status.success(),
            "fixture command failed: git -C {} {args:?}\nstderr: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// Whether the command succeeded; failure is data here.
    fn git_ok(&self, dir: &Path, args: &[&str]) -> bool {
        self.git_cmd(dir, args).output().unwrap().status.success()
    }

    fn commit_file(&self, dir: &Path, file: &str, content: &str, message: &str) {
        write_in(dir, file, content);
        self.git(dir, &["add", "-f", file]);
        self.git(dir, &["commit", "-q", "-m", message]);
    }

    /// A branch `name` cut from the primary's current `main`, with its own
    /// linked worktree. The branch is an ancestor of `main` until either moves.
    fn branch_with_worktree(&self, name: &str, wt_name: &str) -> PathBuf {
        self.git(self.repo_path(), &["branch", name, "main"]);
        let wt = self.wt(wt_name);
        self.git(self.repo_path(), &["worktree", "add", "-q", s(&wt), name]);
        wt
    }

    /// A detached linked worktree at `rev`.
    fn detached(&self, wt_name: &str, rev: &str) -> PathBuf {
        let wt = self.wt(wt_name);
        self.git(
            self.repo_path(),
            &["worktree", "add", "-q", "--detach", s(&wt), rev],
        );
        wt
    }

    fn branch_exists(&self, branch: &str) -> bool {
        self.git_ok(
            self.repo_path(),
            &[
                "rev-parse",
                "--verify",
                "-q",
                &format!("refs/heads/{branch}"),
            ],
        )
    }

    /// The merge verbs: the primary is named with `--repo`, so the cwd is a
    /// scratch directory (the test process itself may sit in a live worktree).
    fn puck(&self) -> Command {
        let mut cmd = Command::from_std(support::puck(Some(self.home.path()), true));
        cmd.current_dir(self.aux.path())
            .env_remove("GIT_CONFIG_GLOBAL")
            .env_remove("GIT_CONFIG_SYSTEM")
            .env_remove("GIT_CONFIG_NOSYSTEM")
            .env_remove("GIT_CONFIG_COUNT")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_DIR")
            .env_remove("GIT_COMMON_DIR")
            .env("XDG_CONFIG_HOME", self.home.path());
        cmd
    }

    fn delete_branch_args<'a>(&'a self, branch: &'a str) -> Vec<&'a str> {
        vec![
            "merge",
            "delete-branch",
            "--repo",
            s(self.repo_path()),
            "--branch",
            branch,
        ]
    }

    fn delete_worktree_args<'a>(&'a self, wt: &'a Path) -> Vec<&'a str> {
        vec![
            "merge",
            "delete-worktree",
            "--repo",
            s(self.repo_path()),
            "--worktree",
            s(wt),
        ]
    }

    fn delete_branch(&self, branch: &str) -> Out {
        from_output(
            self.puck()
                .args(self.delete_branch_args(branch))
                .output()
                .unwrap(),
        )
    }

    fn delete_worktree(&self, wt: &Path) -> Out {
        from_output(
            self.puck()
                .args(self.delete_worktree_args(wt))
                .output()
                .unwrap(),
        )
    }

    /// `delete-branch` under a ceiling. A FIFO read hangs forever, and a hang
    /// is the failure under test, so it is reported as one.
    fn delete_branch_bounded(&self, branch: &str, secs: u64) -> Out {
        let args = self.delete_branch_args(branch);
        self.bounded(&args, secs)
    }

    fn delete_worktree_bounded(&self, wt: &Path, secs: u64) -> Out {
        let args = self.delete_worktree_args(wt);
        self.bounded(&args, secs)
    }

    fn bounded(&self, args: &[&str], secs: u64) -> Out {
        let res = self
            .puck()
            .args(args)
            .timeout(Duration::from_secs(secs))
            .output();
        match res {
            // assert_cmd kills the child at the ceiling and returns its output
            // with a signal exit status (no exit code), not an `Err`.
            Ok(o) if o.status.code().is_none() => panic!(
                "`puck {args:?}` did not exit within {secs}s and was killed ({:?}): it blocked",
                o.status
            ),
            Ok(o) => from_output(o),
            Err(e) => panic!("`puck {args:?}` did not finish within {secs}s: {e}"),
        }
    }

    /// `puck home delete <name>` run the way `home.rs`'s harness runs it: the
    /// primary as cwd, a cleared environment, and `ps`/`lsof`/`git` on PATH so
    /// the liveness probe is not a wrong-reason refusal.
    fn home_delete(&self, name: &str) -> Out {
        let tools = self.aux_path("tools");
        if !tools.exists() {
            fs::create_dir_all(&tools).unwrap();
            for n in ["ps", "lsof", "git"] {
                symlink(find_tool(n), tools.join(n)).unwrap();
            }
        }
        let mut cmd = Command::from_std(support::puck(Some(self.home.path()), true));
        cmd.args(["home", "delete", name])
            .current_dir(self.repo_path())
            .env_clear()
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("PATH", &tools)
            .write_stdin("");
        from_output(cmd.output().unwrap())
    }

    /// R49's isolation probe: a fresh repo under THIS fixture's `HOME` and
    /// `XDG_CONFIG_HOME` must report the agent-memory probe file as `??`.
    fn assert_isolation_probe(&self) {
        let probe = self.aux_path("isolation-probe");
        fs::create_dir_all(&probe).unwrap();
        self.git(&probe, &["init", "-q", "-b", "main"]);
        write_in(&probe, ".claude/agent-memory/probe/MEMORY.md", "probe\n");
        let st = self.git_out(&probe, &["status", "--porcelain", "--untracked-files=all"]);
        assert!(
            st.contains("?? .claude/agent-memory/probe/MEMORY.md"),
            "inconclusive: isolation probe: the probe file did not report `??` under a fresh \
             HOME/XDG_CONFIG_HOME (got {st:?}); an ignore source leaks into this fixture"
        );
    }

    /// Precondition: git honours an ignore for `rel` (any source).
    fn assert_ignored(&self, wt: &Path, rel: &str) {
        assert!(
            self.git_ok(wt, &["check-ignore", "-q", rel]),
            "inconclusive: `git -C {} check-ignore -q {rel}` did not exit 0 — not the ignored-store shape",
            wt.display()
        );
    }

    // ── fixture shapes ────────────────────────────────────────────────

    /// Commits `.gitignore` with `patterns` on `main`.
    fn commit_ignore(&self, patterns: &str) {
        self.commit_file(self.repo_path(), ".gitignore", patterns, "ignore #1");
    }

    /// Store-ignored, landed branch `feat` at worktree `wt` holding the
    /// ignored note `NOTE` and no primary copy.
    fn store_ignored_branch(&self) -> PathBuf {
        self.commit_ignore(STORE_IGNORED);
        let wt = self.branch_with_worktree("feat", "wt");
        write_in(&wt, NOTE, "a note\n");
        self.assert_ignored(&wt, NOTE);
        wt
    }

    /// Store-ignored, a clean detached worktree `det` on `main` holding `NOTE`.
    fn store_ignored_detached(&self) -> PathBuf {
        self.commit_ignore(STORE_IGNORED);
        let wt = self.detached("det", "main");
        write_in(&wt, NOTE, "a note\n");
        self.assert_ignored(&wt, NOTE);
        wt
    }

    /// Store-ignored orphan worktree (no commit, so no `.gitignore` on disk)
    /// holding `NOTE`: `delete-worktree`'s no-commit case.
    fn store_ignored_orphan(&self) -> PathBuf {
        self.commit_ignore(STORE_IGNORED);
        self.assert_ignored(self.repo_path(), NOTE);
        let wt = self.wt("orphan-wt");
        self.git(
            self.repo_path(),
            &["worktree", "add", "-q", "--orphan", "-b", "orph", s(&wt)],
        );
        assert!(
            !self.branch_exists("orph"),
            "inconclusive: the orphan branch must not exist as a ref yet"
        );
        assert!(
            !wt.join(".gitignore").exists(),
            "inconclusive: the orphan checkout must hold no .gitignore on disk"
        );
        write_in(&wt, NOTE, "a note\n");
        wt
    }

    /// `puck home delete`'s setup: a listed, landed, clean home `h`.
    fn home_fixture(&self, patterns: &str) -> PathBuf {
        self.commit_ignore(patterns);
        let exclude = self.repo_path().join(".git/info/exclude");
        let mut text = fs::read_to_string(&exclude).unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("/.home-worktrees.toml\n");
        fs::write(&exclude, text).unwrap();
        fs::write(
            self.repo_path().join(".home-worktrees.toml"),
            "homes = [\"h\"]\n",
        )
        .unwrap();
        self.git(
            self.repo_path(),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "worktree-h",
                ".claude/worktrees/h",
            ],
        );
        self.repo_path().join(".claude/worktrees/h")
    }
}

fn write_in(dir: &Path, rel: &str, content: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn mkfifo(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let st = StdCommand::new("mkfifo").arg(path).status().unwrap();
    assert!(
        st.success(),
        "inconclusive: mkfifo {} failed",
        path.display()
    );
}

/// Restores a directory's mode on drop so `TempDir` cleanup never fails.
struct RestoreMode {
    path: PathBuf,
    mode: u32,
}

impl RestoreMode {
    fn chmod(path: &Path, from: u32, to: u32) -> RestoreMode {
        fs::set_permissions(path, fs::Permissions::from_mode(to)).unwrap();
        RestoreMode {
            path: path.to_path_buf(),
            mode: from,
        }
    }
}

impl Drop for RestoreMode {
    fn drop(&mut self) {
        if let Err(e) = fs::set_permissions(&self.path, fs::Permissions::from_mode(self.mode)) {
            eprintln!("could not restore mode on {}: {e}", self.path.display());
        }
    }
}

fn assert_not_root() {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::geteuid() };
    assert!(
        uid != 0,
        "inconclusive: running as root, so `chmod 0500` does not make a path unwritable"
    );
}

/// One entry of the primary store, as `lstat` sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    Dir,
    File(Vec<u8>),
    Link(PathBuf),
    Other,
}

/// Every path under `<root>/.claude/agent-memory`, relative to it, by `lstat`
/// and without following a link. An absent store is an empty map.
fn store_snapshot(root: &Path) -> BTreeMap<String, Entry> {
    let base = root.join(".claude/agent-memory");
    let mut out = BTreeMap::new();
    walk_store(&base, &base, &mut out);
    out
}

fn walk_store(base: &Path, dir: &Path, out: &mut BTreeMap<String, Entry>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for e in rd {
        let p = e.unwrap().path();
        let rel = p.strip_prefix(base).unwrap().to_string_lossy().to_string();
        let md = fs::symlink_metadata(&p).unwrap();
        if md.file_type().is_symlink() {
            out.insert(rel, Entry::Link(fs::read_link(&p).unwrap()));
        } else if md.is_dir() {
            out.insert(rel, Entry::Dir);
            walk_store(base, &p, out);
        } else if md.is_file() {
            out.insert(rel, Entry::File(fs::read(&p).unwrap()));
        } else {
            out.insert(rel, Entry::Other);
        }
    }
}

/// R6's last criterion, applied in every scenario that carries: every path in
/// the primary store before the run still exists after it, with its bytes
/// unchanged — except a `MEMORY.md`, whose prior bytes are a prefix of its new
/// bytes.
fn assert_store_only_grew(
    before: &BTreeMap<String, Entry>,
    after: &BTreeMap<String, Entry>,
    ctx: &str,
) {
    for (path, was) in before {
        let now = after.get(path);
        assert!(
            now.is_some(),
            "primary store path {path:?} existed before the run and is gone\n{ctx}"
        );
        let is_index = path == "MEMORY.md" || path.ends_with("/MEMORY.md");
        match (was, now.unwrap()) {
            (Entry::File(b), Entry::File(a)) if is_index => assert!(
                a.starts_with(b),
                "{path:?}: its prior bytes are not a prefix of its new bytes\n{ctx}"
            ),
            (w, n) => assert_eq!(w, n, "{path:?} changed\n{ctx}"),
        }
    }
}

/// A fixed point well in the past, so a rewrite always shows in `mtime`.
fn set_old_mtime(path: &Path) {
    let f = fs::OpenOptions::new().write(true).open(path).unwrap();
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000))
        .unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

// ═══════════════════════════════════════════════════════════════════════
// R29 / R31 — static criteria (a grep, with its control)
// ═══════════════════════════════════════════════════════════════════════

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// `grep -c -e <p1> -e <p2> …`: lines containing any pattern.
fn count_lines_with(text: &str, patterns: &[&str]) -> usize {
    text.lines()
        .filter(|l| patterns.iter().any(|p| l.contains(p)))
        .count()
}

/// R29 criterion 1 — `cmd/puck/memory_carry.rs` exists and
/// `grep -c -e 'fn merge_index' -e 'fn carry_one' -e 'fn first_symlink' -e
/// 'fn sidecar' cmd/puck/home.rs` prints 0. Control: a seeded text holding one
/// definition of each counts 4.
#[test]
fn r29_the_harvest_moved_out_of_home_rs_into_memory_carry_rs() {
    const MOVED: &[&str] = &[
        "fn merge_index",
        "fn carry_one",
        "fn first_symlink",
        "fn sidecar",
    ];
    let seeded = "fn merge_index() {}\nfn carry_one() {}\nfn first_symlink() {}\nfn sidecar() {}\n";
    assert_eq!(
        count_lines_with(seeded, MOVED),
        4,
        "inconclusive: the control grep did not print 4"
    );
    assert!(
        manifest_dir().join("memory_carry.rs").is_file(),
        "cmd/puck/memory_carry.rs does not exist"
    );
    let home = read(&manifest_dir().join("home.rs"));
    assert_eq!(
        count_lines_with(&home, MOVED),
        0,
        "cmd/puck/home.rs still defines a moved function"
    );
}

/// R31 / puck-home R10 — `grep -c 'fs::rename\|write_atomic\|fs::copy'
/// cmd/puck/memory_carry.rs` prints 0 (`fs::copy` added by the 2026-10-28
/// amendment: R31 falls back to no copy). Control: a seeded line naming each
/// counts 3.
#[test]
fn r31_memory_carry_rs_has_no_rename_and_no_write_atomic() {
    const FORBIDDEN: &[&str] = &["fs::rename", "write_atomic", "fs::copy"];
    let seeded = "fs::rename(a, b);\nwrite_atomic(p, body);\nfs::copy(a, b);\n";
    assert_eq!(
        count_lines_with(seeded, FORBIDDEN),
        3,
        "inconclusive: the control grep did not print 3"
    );
    let path = manifest_dir().join("memory_carry.rs");
    assert!(path.is_file(), "cmd/puck/memory_carry.rs does not exist");
    assert_eq!(
        count_lines_with(&read(&path), FORBIDDEN),
        0,
        "memory_carry.rs renames or copies over a destination (the G5 race)"
    );
}

/// Source text before the first `#[cfg(test)]` line ("outside test code").
fn non_test_text(path: &Path) -> String {
    let text = read(path);
    let mut out = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// R29 criterion 3, delivery-1 form — outside test code the carry is called
/// from `home.rs` and `merge.rs`, and from no file other than `hook_reclaim.rs`
/// (delivery 2) and the module itself. Positive control: the scan finds the
/// existing `mod home` declaration in `main.rs`.
#[test]
fn r29_the_carry_is_called_from_home_and_merge_and_no_other_module() {
    let dir = manifest_dir();
    let hits = |f: &str| non_test_text(&dir.join(f)).matches("memory_carry").count();
    // Positive control, independent of the build under test: the same scan finds
    // an existing module declaration in main.rs.
    assert!(
        non_test_text(&dir.join("main.rs"))
            .matches("mod home")
            .count()
            > 0,
        "control: the scan found no `mod home` in main.rs"
    );
    assert!(
        hits("main.rs") > 0,
        "main.rs does not declare the `memory_carry` module"
    );
    assert!(hits("home.rs") > 0, "home.rs does not call memory_carry");
    assert!(hits("merge.rs") > 0, "merge.rs does not call memory_carry");
    let mut offenders = Vec::new();
    for e in fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs") {
            continue;
        }
        let allowed = [
            "main.rs",
            "home.rs",
            "merge.rs",
            "hook_reclaim.rs",
            "memory_carry.rs",
        ];
        if !allowed.contains(&name.as_str()) && hits(&name) > 0 {
            offenders.push(name);
        }
    }
    assert!(
        offenders.is_empty(),
        "files that mention memory_carry outside test code: {offenders:?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R30 — one population; the tracked-memory repository writes nothing
// ═══════════════════════════════════════════════════════════════════════

/// S-CARRY-5 (R30), three callers — re-including repository (the store is
/// re-included, so nothing in it is ignored): the population is empty, the
/// primary store is untouched and `git status --porcelain` is byte-identical.
/// The hook leg (the fourth caller) is delivery 2.
#[test]
fn s_carry_5_a_tracked_memory_repository_is_untouched_by_each_caller() {
    const LESSON: &str = ".claude/agent-memory/puck-X/n.md";

    // delete-branch: the lesson is untracked in the worktree and identical on
    // main, so the delete proceeds; the carry's population is empty.
    {
        let fx = Fx::new();
        fx.commit_ignore(REINCLUDE);
        let wt = fx.branch_with_worktree("feat", "wt");
        fx.commit_file(fx.repo_path(), LESSON, "n\n", "main holds the lesson #2");
        write_in(&wt, LESSON, "n\n");
        let store = store_snapshot(fx.repo_path());
        let status = fx.git_out(fx.repo_path(), &["status", "--porcelain"]);
        let out = fx.delete_branch("feat");
        assert_eq!(out.code, 0, "delete-branch\n{}", out.dump());
        out.assert_no_memory_lines();
        assert_eq!(store, store_snapshot(fx.repo_path()), "{}", out.dump());
        assert_eq!(
            status,
            fx.git_out(fx.repo_path(), &["status", "--porcelain"]),
            "{}",
            out.dump()
        );
    }

    // delete-worktree: the same on a clean detached worktree behind main.
    {
        let fx = Fx::new();
        fx.commit_ignore(REINCLUDE);
        let wt = fx.detached("det", "main");
        fx.commit_file(fx.repo_path(), LESSON, "n\n", "main holds the lesson #2");
        write_in(&wt, LESSON, "n\n");
        let store = store_snapshot(fx.repo_path());
        let status = fx.git_out(fx.repo_path(), &["status", "--porcelain"]);
        let out = fx.delete_worktree(&wt);
        assert_eq!(out.code, 0, "delete-worktree\n{}", out.dump());
        out.assert_no_memory_lines();
        assert_eq!(store, store_snapshot(fx.repo_path()), "{}", out.dump());
        assert_eq!(
            status,
            fx.git_out(fx.repo_path(), &["status", "--porcelain"]),
            "{}",
            out.dump()
        );
    }

    // home delete, untracked note (the spec's literal case): step (3) refuses
    // the dirty tree, and the primary store is untouched either way.
    {
        let fx = Fx::new();
        let wt = fx.home_fixture(REINCLUDE);
        write_in(&wt, LESSON, "n\n");
        let store = store_snapshot(fx.repo_path());
        let status = fx.git_out(fx.repo_path(), &["status", "--porcelain"]);
        let out = fx.home_delete("h");
        assert_eq!(store, store_snapshot(fx.repo_path()), "{}", out.dump());
        assert_eq!(
            status,
            fx.git_out(fx.repo_path(), &["status", "--porcelain"]),
            "{}",
            out.dump()
        );
        assert!(
            !out.stdout.contains("memory-harvest-failed"),
            "{}",
            out.dump()
        );
    }

    // home delete, note committed on the branch and merged: the delete
    // proceeds, the population is empty, and nothing lands in the primary.
    {
        let fx = Fx::new();
        let wt = fx.home_fixture(REINCLUDE);
        write_in(&wt, LESSON, "n\n");
        fx.git(&wt, &["add", "-f", LESSON]);
        fx.git(&wt, &["commit", "-q", "-m", "lesson #3"]);
        fx.git(fx.repo_path(), &["merge", "-q", "--ff-only", "worktree-h"]);
        let store = store_snapshot(fx.repo_path());
        let status = fx.git_out(fx.repo_path(), &["status", "--porcelain"]);
        let out = fx.home_delete("h");
        assert_eq!(out.code, 0, "home delete\n{}", out.dump());
        assert_eq!(store, store_snapshot(fx.repo_path()), "{}", out.dump());
        assert_eq!(
            status,
            fx.git_out(fx.repo_path(), &["status", "--porcelain"]),
            "{}",
            out.dump()
        );
    }
}

/// R30 criterion 1 — a no-commit worktree (`delete-worktree`'s case) holds an
/// ignored note, ignored only by the trunk's committed `.gitignore`, with no
/// primary copy: `delete-worktree` copies it and exits 0, and stderr carries
/// no `memory-uncarried`.
#[test]
fn r30_a_no_commit_worktree_note_ignored_only_by_the_trunk_gitignore_is_copied() {
    let fx = Fx::new();
    let wt = fx.store_ignored_orphan();
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert_eq!(
        read(&fx.repo_path().join(NOTE)),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(out.stderr_has_line("memory: 1 copied, 0 merged, 0 conflicts"));
    assert!(!wt.exists(), "{}", out.dump());
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

const LINK_LINE: &str = "memory: skipped symlink .claude/agent-memory/x/l.md";

/// The worktree holds the note `n.md`, carried, and `l.md`, a symlink to it.
fn plant_note_and_link(wt: &Path) {
    write_in(wt, ".claude/agent-memory/x/n.md", "a note\n");
    symlink("n.md", wt.join(".claude/agent-memory/x/l.md")).unwrap();
}

/// What a skipped link must leave: the note carried, the link not.
fn assert_link_skipped(fx: &Fx, out: &Out, channel: &str) {
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(
        channel.lines().any(|l| l == LINK_LINE),
        "no {LINK_LINE:?} on the expected channel\n{}",
        out.dump()
    );
    assert!(
        fs::symlink_metadata(fx.primary_store().join("x/l.md")).is_err(),
        "the link was carried into the primary store\n{}",
        out.dump()
    );
    assert_eq!(
        read(&fx.primary_store().join("x/n.md")),
        "a note\n",
        "{}",
        out.dump()
    );
}

/// S-CARRY-13 (R30), each verb — a symlink in the ignored store is skipped and
/// named by every caller: exit 0, `memory: skipped symlink <path>` on the §6.2
/// channel (stdout for `puck home delete`, stderr for the merge verbs), and no
/// link in the primary store.
#[test]
fn s_carry_13_a_symlink_in_the_store_is_skipped_and_named_by_each_verb() {
    {
        let fx = Fx::new();
        fx.commit_ignore(STORE_IGNORED);
        let wt = fx.branch_with_worktree("feat", "wt");
        plant_note_and_link(&wt);
        let out = fx.delete_branch("feat");
        assert_link_skipped(&fx, &out, &out.stderr);
        out.assert_follows_landed_by(LINK_LINE);
    }
    {
        let fx = Fx::new();
        fx.commit_ignore(STORE_IGNORED);
        let wt = fx.detached("det", "main");
        plant_note_and_link(&wt);
        let out = fx.delete_worktree(&wt);
        assert_link_skipped(&fx, &out, &out.stderr);
    }
    {
        let fx = Fx::new();
        let wt = fx.home_fixture(STORE_IGNORED);
        plant_note_and_link(&wt);
        let out = fx.home_delete("h");
        assert_link_skipped(&fx, &out, &out.stdout);
    }
}

/// R30 criterion 5, `delete-branch` — a FIFO as the only ignored store entry
/// of a landed branch's worktree: exit 3, stderr's first line begins
/// `operational-failure:` and names the FIFO, and nothing is written to the
/// primary store. Bounded: a read of the FIFO blocks forever.
#[test]
fn r30_a_fifo_as_the_only_ignored_store_entry_is_exit_3_operational_failure_naming_it() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    let fifo = ".claude/agent-memory/x/pipe";
    mkfifo(&wt.join(fifo));
    fx.assert_ignored(&wt, fifo);
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch_bounded("feat", 20);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(
        out.first_line().contains(fifo),
        "the first line must name the FIFO by its worktree-relative path {fifo:?}\n{}",
        out.dump()
    );
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

/// R30 — the population function refuses a FIFO from `lstat` alone, before any
/// file is read or written, so exit 3 keeps R6's meaning of nothing modified:
/// a copyable note beside the FIFO is NOT carried. `delete-worktree` form.
#[test]
fn r30_a_fifo_refuses_the_whole_population_before_any_note_is_written() {
    let fx = Fx::new();
    let wt = fx.store_ignored_detached();
    let fifo = ".claude/agent-memory/x/pipe";
    mkfifo(&wt.join(fifo));
    fx.assert_ignored(&wt, fifo);
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_worktree_bounded(&wt, 20);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(
        out.first_line().contains(fifo),
        "the first line must name the FIFO by its worktree-relative path {fifo:?}\n{}",
        out.dump()
    );
    assert!(
        !fx.repo_path().join(NOTE).exists(),
        "the note was carried although the population was refused\n{}",
        out.dump()
    );
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(wt.join(NOTE).exists(), "{}", out.dump());
}

// ═══════════════════════════════════════════════════════════════════════
// R29 — the merge verbs carry (S-CARRY-6 to -9)
// ═══════════════════════════════════════════════════════════════════════

/// S-CARRY-6 (R29 R6) — Store-ignored fixture, landed branch, ignored note,
/// no primary copy: `delete-branch` exits 0, the note is in the primary
/// byte-identical, and stderr carries `memory: 1 copied, 0 merged, 0 conflicts`
/// after the `landed-by:` line, with stdout (R35's) free of `memory:` lines.
#[test]
fn s_carry_6_delete_branch_carries_the_ignored_note_and_reports_the_counts() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.repo_path().join(NOTE)),
        "a note\n",
        "{}",
        out.dump()
    );
    out.assert_follows_landed_by("memory: 1 copied, 0 merged, 0 conflicts");
    assert!(!out.stdout.contains("memory:"), "{}", out.dump());
    assert!(!wt.exists(), "{}", out.dump());
    assert!(!fx.branch_exists("feat"), "{}", out.dump());
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// S-CARRY-7 (R29 R6) — the same note in a clean detached worktree on `main`:
/// `delete-worktree` exits 0 and the note is carried.
#[test]
fn s_carry_7_delete_worktree_carries_the_ignored_note_from_a_detached_worktree() {
    let fx = Fx::new();
    let wt = fx.store_ignored_detached();
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.repo_path().join(NOTE)),
        "a note\n",
        "{}",
        out.dump()
    );
    out.assert_follows_landed_by("memory: 1 copied, 0 merged, 0 conflicts");
    assert!(!out.stdout.contains("memory:"), "{}", out.dump());
    assert!(!wt.exists(), "{}", out.dump());
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// S-CARRY-8 (R29) — S-CARRY-6 with the branch not landed: exit 1
/// `branch-not-landed`, and the primary store is untouched, because exit 1
/// asserts nothing changed and the carry runs only after the landed predicate.
#[test]
fn s_carry_8_an_unlanded_branch_refuses_before_the_carry_writes_anything() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    fx.commit_file(&wt, "f.txt", "x\n", "feat: f #2");
    write_in(fx.repo_path(), ".claude/agent-memory/x/keep.md", "keep\n");
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    assert!(
        out.first_line().starts_with("branch-not-landed:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(!fx.repo_path().join(NOTE).exists(), "{}", out.dump());
    out.assert_no_memory_lines();
    assert!(
        wt.join(NOTE).exists() && fx.branch_exists("feat"),
        "{}",
        out.dump()
    );
}

/// S-CARRY-9 (R8 R21) — S-CARRY-6 with the primary store `0500`:
/// `delete-branch` exits 3 `memory-harvest-failed`; nothing is written and the
/// worktree and branch are intact.
#[test]
fn s_carry_9_a_read_only_primary_store_refuses_delete_branch_with_nothing_written() {
    assert_not_root();
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    fs::create_dir_all(fx.primary_store()).unwrap();
    let before = store_snapshot(fx.repo_path());
    let restore = RestoreMode::chmod(&fx.primary_store(), 0o755, 0o500);
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    assert!(
        !out.stderr.lines().any(|l| l.starts_with("written:")),
        "{}",
        out.dump()
    );
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(wt.join(NOTE).exists(), "{}", out.dump());
    assert!(fx.branch_exists("feat"), "{}", out.dump());
    drop(restore);
}

/// S-DEL-40 (puck-merge R48 R7), `delete-worktree` — the same read-only primary
/// store: exit 3 `memory-harvest-failed`; nothing written; worktree intact.
#[test]
fn r48_a_read_only_primary_store_refuses_delete_worktree_with_nothing_written() {
    assert_not_root();
    let fx = Fx::new();
    let wt = fx.store_ignored_detached();
    fs::create_dir_all(fx.primary_store()).unwrap();
    let before = store_snapshot(fx.repo_path());
    let restore = RestoreMode::chmod(&fx.primary_store(), 0o755, 0o500);
    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(wt.join(NOTE).exists(), "{}", out.dump());
    drop(restore);
}

/// S-DEL-41 (puck-merge R48 R44 R7) — two ignored notes, `x/a.md` and
/// `y/b.md`; the primary's `x/` exists and is writable but `.claude/agent-memory/`
/// is `0500`, so `y/` cannot be created. Exit 4 `memory-harvest-failed`; stderr
/// carries `written:` naming `x/a.md`, and no R44 line; the worktree (and
/// branch) still exist. Assumes `x` is carried before `y`.
///
/// Changed by carry R31 + section 6.2 (2026-10-28 amendments): the carry's
/// temporary directory `<primary>/.claude/.puck-carry-tmp/` is absent here and
/// the first placement creates it, and a created directory is a written path.
/// So the exact `written:` lines are the temporary directory, then `x/a.md`
/// (the criterion's own text only requires `x/a.md` to be named).
fn s_del_41(branch_form: bool) {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = if branch_form {
        fx.branch_with_worktree("feat", "wt")
    } else {
        fx.detached("det", "main")
    };
    write_in(&wt, ".claude/agent-memory/x/a.md", "first\n");
    write_in(&wt, ".claude/agent-memory/y/b.md", "second\n");
    fs::create_dir_all(fx.primary_store().join("x")).unwrap();
    let before = store_snapshot(fx.repo_path());
    let restore = RestoreMode::chmod(&fx.primary_store(), 0o755, 0o500);
    let out = if branch_form {
        fx.delete_branch("feat")
    } else {
        fx.delete_worktree(&wt)
    };
    assert_eq!(out.code, 4, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    let written: Vec<&str> = out
        .stderr
        .lines()
        .filter(|l| l.starts_with("written:"))
        .collect();
    assert_eq!(written.len(), 2, "{}", out.dump());
    assert!(
        written
            .first()
            .is_some_and(|l| l.ends_with("/.claude/.puck-carry-tmp")),
        "{}",
        out.dump()
    );
    assert!(
        written.get(1).is_some_and(|l| l.ends_with("x/a.md")),
        "{}",
        out.dump()
    );
    for r44 in [
        "directory:",
        "registration:",
        "tip:",
        "recover:",
        "current:",
    ] {
        assert!(
            !out.stderr.lines().any(|l| l.starts_with(r44)),
            "an R44 line {r44:?} follows a refusal that touched no worktree\n{}",
            out.dump()
        );
    }
    assert!(wt.exists(), "{}", out.dump());
    if branch_form {
        assert!(fx.branch_exists("feat"), "{}", out.dump());
    }
    let mut want = before;
    want.insert("x/a.md".to_string(), Entry::File(b"first\n".to_vec()));
    assert_eq!(want, store_snapshot(fx.repo_path()), "{}", out.dump());
    drop(restore);
}

#[test]
fn r48_s_del_41_a_partial_carry_is_exit_4_naming_the_written_file_on_delete_branch() {
    s_del_41(true);
}

#[test]
fn r48_s_del_41_a_partial_carry_is_exit_4_naming_the_written_file_on_delete_worktree() {
    s_del_41(false);
}

/// R30 order criterion, black-box form — the population is carried in ascending
/// worktree-relative path order compared COMPONENT BY COMPONENT: `x/b.md`, then
/// `x-y/a.md`, then `y/c.md`. A whole-string sort would put `x-y/a.md` first
/// (`-` sorts before `/`). The primary's `x/` exists and is writable but
/// `.claude/agent-memory/` is `0500`, so `x-y/` cannot be created: the carry
/// fails on `x-y/a.md` AFTER writing `x/b.md`. Component-wise: exit 4, with
/// `x/b.md` the one written store file. Whole-string: exit 3, nothing written.
///
/// Changed by carry R31 + section 6.2: the first placement also creates the
/// temporary directory `<primary>/.claude/.puck-carry-tmp/`, which is a written
/// path, so the `written:` lines are the temporary directory, then `x/b.md`.
#[test]
fn r30_the_population_is_carried_in_component_wise_byte_order() {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/y/c.md", "third\n");
    write_in(&wt, ".claude/agent-memory/x-y/a.md", "second\n");
    write_in(&wt, ".claude/agent-memory/x/b.md", "first\n");
    fs::create_dir_all(fx.primary_store().join("x")).unwrap();
    let before = store_snapshot(fx.repo_path());
    let restore = RestoreMode::chmod(&fx.primary_store(), 0o755, 0o500);
    let out = fx.delete_branch("feat");
    assert_eq!(
        out.code,
        4,
        "x/b.md must be written before x-y/a.md is attempted\n{}",
        out.dump()
    );
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    let written: Vec<&str> = out
        .stderr
        .lines()
        .filter(|l| l.starts_with("written:"))
        .collect();
    assert_eq!(written.len(), 2, "{}", out.dump());
    assert!(
        written[0].ends_with("/.claude/.puck-carry-tmp"),
        "{}",
        out.dump()
    );
    assert!(written[1].ends_with("x/b.md"), "{}", out.dump());
    let mut want = before;
    want.insert("x/b.md".to_string(), Entry::File(b"first\n".to_vec()));
    assert_eq!(want, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
    drop(restore);
}

// ═══════════════════════════════════════════════════════════════════════
// R6 — classification against the primary store
// ═══════════════════════════════════════════════════════════════════════

const INDEX: &str = ".claude/agent-memory/x/MEMORY.md";

/// R6 criterion 1 — the worktree's `x/MEMORY.md` holds `h`, `x`, `x` with two
/// trailing spaces, and an empty line; the primary's holds `h\ny\n`. The
/// primary's bytes become `h\ny\n\nx\n` (non-blank lines exactly `h`, `y`,
/// `x`) and its inode is unchanged, because an append keeps the inode and every
/// form of rename replaces it.
#[test]
fn r6_memory_index_gets_only_its_missing_lines_appended_and_keeps_its_inode() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, INDEX, "h\nx\nx  \n\n");
    write_in(fx.repo_path(), INDEX, "h\ny\n");
    let target = fx.repo_path().join(INDEX);
    let ino = fs::metadata(&target).unwrap().ino();
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(read(&target), "h\ny\n\nx\n", "{}", out.dump());
    assert_eq!(
        fs::metadata(&target).unwrap().ino(),
        ino,
        "the index was replaced, not appended to\n{}",
        out.dump()
    );
    out.assert_follows_landed_by("memory: 1 copied, 1 merged, 0 conflicts");
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// R6 (amended 2026-10-22) — worktree index lines are also de-duplicated among
/// themselves by normalised form: only the first occurrence of a missing line
/// is appended, written as its normalised form (trailing whitespace removed)
/// followed by `\n`; a line empty once normalised (here, spaces only) is blank
/// and never appended. Primary `h\n`; worktree `a  `, `   `, `a`, `b `, `b`.
#[test]
fn r6_duplicate_worktree_index_lines_are_appended_once_in_normalised_form() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, INDEX, "a  \n   \na\nb \nb\n");
    write_in(fx.repo_path(), INDEX, "h\n");
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.repo_path().join(INDEX)),
        "h\n\na\nb\n",
        "{}",
        out.dump()
    );
}

/// R6 / R31 — lines are appended in worktree order, behind one newline always.
#[test]
fn r6_appended_index_lines_keep_worktree_order() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, INDEX, "h\nc\nb\n");
    write_in(fx.repo_path(), INDEX, "h\n");
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.repo_path().join(INDEX)),
        "h\n\nc\nb\n",
        "{}",
        out.dump()
    );
}

/// R31 — the separator is always written, whatever the primary's last byte is:
/// a primary index with no final newline still gets its appended line on a line
/// of its own (the rejected design joined `h` and `x` as `hx`), and keeps its
/// inode.
#[test]
fn r31_an_index_with_no_final_newline_still_gets_the_line_on_its_own_line() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, INDEX, "h\nx\n");
    write_in(fx.repo_path(), INDEX, "h");
    let target = fx.repo_path().join(INDEX);
    let ino = fs::metadata(&target).unwrap().ino();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(read(&target), "h\nx\n", "{}", out.dump());
    assert_eq!(fs::metadata(&target).unwrap().ino(), ino, "{}", out.dump());
}

/// R6 criterion 3 — a worktree-only `y/n.md` is copied byte-identical, and a
/// primary-identical `z/k.md` is not rewritten: its inode number and mtime are
/// unchanged (the mtime is set to a fixed past time first, so a rewrite shows).
#[test]
fn r6_an_absent_file_is_copied_and_an_identical_one_is_not_rewritten() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, ".claude/agent-memory/y/n.md", "only here\n");
    write_in(&wt, ".claude/agent-memory/z/k.md", "same\n");
    write_in(fx.repo_path(), ".claude/agent-memory/z/k.md", "same\n");
    let k = fx.repo_path().join(".claude/agent-memory/z/k.md");
    set_old_mtime(&k);
    let (ino, mtime) = {
        let md = fs::metadata(&k).unwrap();
        (md.ino(), md.modified().unwrap())
    };
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.repo_path().join(".claude/agent-memory/y/n.md")),
        "only here\n",
        "{}",
        out.dump()
    );
    let md = fs::metadata(&k).unwrap();
    assert_eq!(
        md.ino(),
        ino,
        "an identical file was replaced\n{}",
        out.dump()
    );
    assert_eq!(
        md.modified().unwrap(),
        mtime,
        "an identical file was rewritten\n{}",
        out.dump()
    );
    out.assert_follows_landed_by("memory: 2 copied, 0 merged, 0 conflicts");
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// R6 criterion 4 — a worktree `t.md` that differs from the primary's leaves the
/// primary's `t.md` byte-identical, and `t.carried-<key>.md` holds the
/// worktree's bytes (the key is the worktree directory's basename, `wt`).
#[test]
fn r6_a_differing_note_leaves_the_primary_and_lands_as_a_key_sidecar() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, ".claude/agent-memory/x/t.md", "worktree text\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/t.md",
        "primary text\n",
    );
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    let dir = fx.primary_store().join("x");
    assert_eq!(read(&dir.join("t.md")), "primary text\n", "{}", out.dump());
    assert_eq!(
        read(&dir.join("t.carried-wt.md")),
        "worktree text\n",
        "{}",
        out.dump()
    );
    out.assert_follows_landed_by("memory: 1 copied, 0 merged, 1 conflicts");
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// R6 criterion 4, counts (F-COUNT) — with `t.md` the ONLY population file, a
/// sidecar counts once, as a conflict: `memory: 0 copied, 0 merged, 1 conflicts`.
#[test]
fn r6_a_sole_differing_note_counts_as_one_conflict_and_no_copy() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/t.md", "worktree text\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/t.md",
        "primary text\n",
    );
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    let dir = fx.primary_store().join("x");
    assert_eq!(read(&dir.join("t.md")), "primary text\n", "{}", out.dump());
    assert_eq!(
        read(&dir.join("t.carried-wt.md")),
        "worktree text\n",
        "{}",
        out.dump()
    );
    out.assert_follows_landed_by("memory: 0 copied, 0 merged, 1 conflicts");
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// R6 criterion 2 — a FIFO at the primary's `x/t.md`, with a worktree `x/t.md`
/// to carry: the carry refuses with `memory-harvest-failed` before the 10 s
/// timeout expires. A run that blocks on the FIFO fails by the timeout.
#[test]
fn r6_a_fifo_at_the_destination_refuses_without_blocking() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    let source = ".claude/agent-memory/x/t.md";
    write_in(&wt, source, "worktree text\n");
    fx.assert_ignored(&wt, source);
    mkfifo(&fx.primary_store().join("x/t.md"));
    let out = fx.delete_branch_bounded("feat", 10);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    assert!(
        wt.join(source).exists() && fx.branch_exists("feat"),
        "{}",
        out.dump()
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R7 — sidecars
// ═══════════════════════════════════════════════════════════════════════

/// R7 criterion 1 — the primary holds `t.md` (bytes y) and `t.carried-other.md`
/// (bytes x), and the worktree's `t.md` holds x: nothing is written (a sidecar
/// under ANY key counts as carried), and the check passes (the delete proceeds).
#[test]
fn r7_a_sidecar_under_any_key_counts_as_carried() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, ".claude/agent-memory/x/t.md", "x\n");
    write_in(fx.repo_path(), ".claude/agent-memory/x/t.md", "y\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/t.carried-other.md",
        "x\n",
    );
    write_in(fx.repo_path(), NOTE, "a note\n");
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    out.assert_follows_landed_by("memory: 0 copied, 0 merged, 0 conflicts");
    assert!(!wt.exists(), "{}", out.dump());
}

/// R7 criterion 2 — when `t.carried-<key>.md` exists with other bytes,
/// `t.carried-<key>-2.md` is written and the existing sidecar is untouched.
#[test]
fn r7_a_taken_sidecar_name_moves_to_the_next_number() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    write_in(&wt, ".claude/agent-memory/x/t.md", "x\n");
    write_in(fx.repo_path(), ".claude/agent-memory/x/t.md", "y\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/t.carried-wt.md",
        "z\n",
    );
    write_in(fx.repo_path(), NOTE, "a note\n");
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    let dir = fx.primary_store().join("x");
    assert_eq!(read(&dir.join("t.carried-wt.md")), "z\n", "{}", out.dump());
    assert_eq!(
        read(&dir.join("t.carried-wt-2.md")),
        "x\n",
        "{}",
        out.dump()
    );
    assert_eq!(read(&dir.join("t.md")), "y\n", "{}", out.dump());
    assert_store_only_grew(&before, &store_snapshot(fx.repo_path()), &out.dump());
}

/// R29 criterion 4 (home half) — a sidecar written by `puck home delete h` is
/// named `<stem>.carried-h<ext>`: the key is the worktree directory's basename.
#[test]
fn r29_puck_home_delete_names_its_sidecar_with_the_home_name() {
    let fx = Fx::new();
    let wt = fx.home_fixture(STORE_IGNORED);
    write_in(&wt, ".claude/agent-memory/x/t.md", "worktree text\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/t.md",
        "primary text\n",
    );
    let out = fx.home_delete("h");
    assert_eq!(out.code, 0, "{}", out.dump());
    let dir = fx.primary_store().join("x");
    assert_eq!(read(&dir.join("t.md")), "primary text\n", "{}", out.dump());
    assert_eq!(
        read(&dir.join("t.carried-h.md")),
        "worktree text\n",
        "{}",
        out.dump()
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R8 — the lock
// ═══════════════════════════════════════════════════════════════════════

/// S-CARRY-15 (R8), `delete-branch` leg; R8 criterion 1 — the lock at
/// `<git-common-dir>/<plugin>/memory-carry/lock` is held by the test. The carry
/// waits `acquire`'s 5 s, then `delete-branch` exits 3 `memory-harvest-failed`
/// with the carry's own text (never `LockError`'s, which names the docs
/// cache), nothing written, and the worktree and branch still exist.
#[test]
fn s_carry_15_a_held_store_lock_refuses_delete_branch_with_the_carrys_own_message() {
    let fx = Fx::new();
    let wt = fx.store_ignored_branch();
    let lock_path = fx
        .repo_path()
        .join(".git")
        .join(PLUGIN)
        .join("memory-carry")
        .join("lock");
    fs::create_dir_all(lock_path.parent().unwrap()).unwrap();
    let held = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .unwrap();
    held.lock().unwrap();
    let before = store_snapshot(fx.repo_path());
    let started = Instant::now();
    let out = fx.delete_branch("feat");
    let waited = started.elapsed();
    drop(held);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    assert!(
        out.stderr
            .contains("the agent-memory store lock is held by another carry"),
        "{}",
        out.dump()
    );
    assert!(!out.stderr.contains("docs cache"), "{}", out.dump());
    assert!(
        waited < Duration::from_secs(12),
        "the bound is 5 s: {waited:?}"
    );
    assert_eq!(before, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(
        wt.join(NOTE).exists() && fx.branch_exists("feat"),
        "{}",
        out.dump()
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R34 — stale temporary files
// ═══════════════════════════════════════════════════════════════════════

/// A fixture with exactly one note to carry (`x/n.md`, not `store_ignored_branch`'s
/// second), a landed branch `feat` and the carry's temporary directory made
/// ready: R34's sweep fixtures all start here.
fn sweep_fixture(fx: &Fx) -> (PathBuf, PathBuf) {
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    let tmp = fx.carry_tmp();
    fs::create_dir_all(&tmp).unwrap();
    (wt, tmp)
}

/// The `memory: could not remove ` lines, in order.
fn could_not_remove(out: &Out) -> Vec<&str> {
    out.stderr
        .lines()
        .filter(|l| l.starts_with("memory: could not remove "))
        .collect()
}

/// S-CARRY-16 (R34, F-SWEEP) — one note to carry. The primary's
/// `.claude/.puck-carry-tmp/` holds five entries: a regular file `4242-0`, a
/// regular file `keep.md`, a symlink `1-1` to a file outside the store, a
/// symlink `2-2` to a directory outside the primary's `.claude/` that holds a
/// regular file `8-8`, and a directory `7-3/` holding `9-9`; the store's `x/` holds a regular file
/// `.n.md.puck-carry-tmp-4242-0`. After `delete-branch` exits 0 the directory
/// holds only `keep.md` and `7-3/`, `keep.md` keeps its bytes, `7-3/9-9` still
/// exists, both links' targets (`8-8` included) and the store's stray file are
/// unchanged, and stderr carries `memory: removed 3 stale carry temporary file(s)` plus one
/// `could not remove` line for `keep.md` (`not a carry temporary file`) and one
/// for `7-3` (`a directory`); no stderr line contains `2-2: a directory`, which is
/// what tells a sweep that uses `lstat` from one that follows the link with
/// `stat`.
///
/// Rewritten from the delivery-1 S-CARRY-16 test, whose temporary directory was
/// `x/` itself and whose name pattern was `.<file>.puck-carry-tmp-<pid>-<n>`:
/// retired by R34 (temporary directory, pattern `<pid>-<n>`) and R31 (F-TMPLOC).
#[test]
fn s_carry_16_the_sweep_removes_only_temporary_names_and_names_what_it_leaves() {
    let fx = Fx::new();
    let (wt, tmp) = sweep_fixture(&fx);
    write_in(&tmp, "4242-0", "stale\n");
    write_in(&tmp, "keep.md", "keep\n");
    let outside = fx.aux_path("outside.md");
    fs::write(&outside, "outside\n").unwrap();
    symlink(&outside, tmp.join("1-1")).unwrap();
    let outside_dir = fx.aux_path("outside-dir");
    write_in(&outside_dir, "8-8", "eight\n");
    symlink(&outside_dir, tmp.join("2-2")).unwrap();
    write_in(&tmp, "7-3/9-9", "inner\n");
    let x = fx.primary_store().join("x");
    write_in(&x, ".n.md.puck-carry-tmp-4242-0", "old scheme\n");
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    let mut left: Vec<String> = fs::read_dir(&tmp)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(left, vec!["7-3", "keep.md"], "{}", out.dump());
    assert_eq!(read(&tmp.join("keep.md")), "keep\n", "{}", out.dump());
    assert_eq!(read(&tmp.join("7-3/9-9")), "inner\n", "{}", out.dump());
    assert_eq!(read(&outside), "outside\n", "{}", out.dump());
    assert_eq!(read(&outside_dir.join("8-8")), "eight\n", "{}", out.dump());
    assert_eq!(
        read(&x.join(".n.md.puck-carry-tmp-4242-0")),
        "old scheme\n",
        "{}",
        out.dump()
    );
    assert_eq!(read(&x.join("n.md")), "a note\n", "{}", out.dump());
    assert!(
        out.stderr_has_line("memory: removed 3 stale carry temporary file(s)"),
        "{}",
        out.dump()
    );
    let named = could_not_remove(&out);
    assert!(
        named
            .iter()
            .any(|l| l.ends_with("/.claude/.puck-carry-tmp/keep.md: not a carry temporary file")),
        "{}",
        out.dump()
    );
    assert!(
        named
            .iter()
            .any(|l| l.ends_with("/.claude/.puck-carry-tmp/7-3: a directory")),
        "{}",
        out.dump()
    );
    assert_eq!(named.len(), 2, "{}", out.dump());
    assert!(
        !out.stderr.lines().any(|l| l.contains("2-2: a directory")),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// R34 (F-SWEEP) — `007-1`, `1-1.md`, `4242-0x` and `.git`, each holding `k`,
/// in the temporary directory: none matches the grammar R31 writes, so all four
/// are left and each is named on its own `could not remove` line, and no
/// `memory: removed` line prints.
#[test]
fn r34_names_the_carry_never_writes_are_left_and_each_is_named() {
    let fx = Fx::new();
    let (wt, tmp) = sweep_fixture(&fx);
    let names = ["007-1", "1-1.md", "4242-0x", ".git"];
    for n in names {
        write_in(&tmp, n, "k");
    }
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    for n in names {
        assert_eq!(read(&tmp.join(n)), "k", "{n} was removed\n{}", out.dump());
    }
    let named = could_not_remove(&out);
    assert_eq!(named.len(), 4, "{}", out.dump());
    for n in names {
        let tail = format!("/.claude/.puck-carry-tmp/{n}: not a carry temporary file");
        assert!(
            named.iter().any(|l| l.ends_with(&tail)),
            "no line for {n}\n{}",
            out.dump()
        );
    }
    assert!(
        !out.stderr.lines().any(|l| l.starts_with("memory: removed")),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// R34 (escaping, Warden's L1) — the temporary directory holds only a directory
/// named `d`, LF, `e`: the sweep names it on one line ending
/// `/.claude/.puck-carry-tmp/d\x0ae: a directory`, escaped, so no stderr line
/// begins `e: `.
#[test]
fn r34_a_swept_entry_name_is_escaped_so_it_cannot_forge_a_line() {
    let fx = Fx::new();
    let (_wt, tmp) = sweep_fixture(&fx);
    fs::create_dir_all(tmp.join("d\ne")).unwrap();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(
        could_not_remove(&out)
            .iter()
            .any(|l| l.ends_with("/.claude/.puck-carry-tmp/d\\x0ae: a directory")),
        "{}",
        out.dump()
    );
    assert!(
        !out.stderr.lines().any(|l| l.starts_with("e: ")),
        "{}",
        out.dump()
    );
}

/// R34 — a note byte-identical to the primary's, so nothing is placed, and the
/// primary's `.claude/.puck-carry-tmp` is a SYMLINK to a directory outside
/// `.claude/` holding `1-0`: `delete-branch` exits 0, stderr names
/// `/.claude/.puck-carry-tmp: not a directory`, and `1-0` in the target is still
/// there (the sweep never follows the link).
#[test]
fn r34_a_temporary_directory_that_is_a_link_is_named_and_never_followed() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    write_in(fx.repo_path(), ".claude/agent-memory/x/n.md", "a note\n");
    let outside = fx.aux_path("outside-dir");
    write_in(&outside, "1-0", "L");
    symlink(&outside, fx.carry_tmp()).unwrap();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(
        could_not_remove(&out)
            .iter()
            .any(|l| l.ends_with("/.claude/.puck-carry-tmp: not a directory")),
        "{}",
        out.dump()
    );
    assert_eq!(read(&outside.join("1-0")), "L", "{}", out.dump());
}

/// R31 + R34 (F-TMPLOC) — a worktree note stored at the store-relative path
/// `.puck-carry-tmp/1-0` holding `b` is an ordinary note: it is carried to the
/// primary's `.claude/agent-memory/.puck-carry-tmp/1-0`, the REAL temporary
/// directory `.claude/.puck-carry-tmp/` (holding the stale `4242-0`) is swept
/// empty, and stderr says `memory: removed 1 stale carry temporary file(s)`. A
/// build that keeps its temporary directory inside the store fails on any
/// volume: it either refuses the note or sweeps it.
#[test]
fn r31_a_note_in_a_store_directory_named_like_the_temporary_directory_is_carried() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/.puck-carry-tmp/1-0", "b");
    write_in(&fx.carry_tmp(), "4242-0", "L");
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.primary_store().join(".puck-carry-tmp/1-0")),
        "b",
        "{}",
        out.dump()
    );
    assert_eq!(
        fs::read_dir(fx.carry_tmp()).unwrap().count(),
        0,
        "the temporary directory was not swept empty\n{}",
        out.dump()
    );
    assert!(
        out.stderr_has_line("memory: removed 1 stale carry temporary file(s)"),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

// ═══════════════════════════════════════════════════════════════════════
// R34 / R31 — written paths (F-WRITTEN)
// ═══════════════════════════════════════════════════════════════════════

/// R34 + R31 + section 6.2 (F-WRITTEN, F-TMPLOC) — notes `x/a.md` and `y/b.md`,
/// no primary copy. The primary's `.claude/agent-memory/` is writable and holds
/// no `x/`, and the primary's `.claude/` holds no `.puck-carry-tmp/`; its `y/`
/// exists at mode `0500`. The carry creates `x/`, then the temporary directory,
/// places `x/a.md`, then fails on `y/b.md`. `delete-branch` exits 4, and stderr
/// carries exactly three `written:` lines, in that order.
///
/// Rewritten from the delivery-1 test, which pinned two lines: R31 now creates
/// `.claude/.puck-carry-tmp/` when first needed and reports it (the 2026-10-28
/// amendments).
#[test]
fn r34_a_created_directory_gets_its_own_written_line_before_its_file() {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/a.md", "first\n");
    write_in(&wt, ".claude/agent-memory/y/b.md", "second\n");
    fs::create_dir_all(fx.primary_store().join("y")).unwrap();
    assert!(!fx.carry_tmp().exists(), "fixture: no temporary directory");
    let before = store_snapshot(fx.repo_path());
    let restore = RestoreMode::chmod(&fx.primary_store().join("y"), 0o755, 0o500);
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 4, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    let written: Vec<&str> = out
        .stderr
        .lines()
        .filter(|l| l.starts_with("written: "))
        .collect();
    assert_eq!(written.len(), 3, "{}", out.dump());
    assert!(
        written[0].ends_with("/.claude/agent-memory/x"),
        "the created note directory comes first\n{}",
        out.dump()
    );
    assert!(
        written[1].ends_with("/.claude/.puck-carry-tmp"),
        "then the created temporary directory\n{}",
        out.dump()
    );
    assert!(
        written[2].ends_with("/.claude/agent-memory/x/a.md"),
        "{}",
        out.dump()
    );
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
    let mut want = before;
    want.insert("x".to_string(), Entry::Dir);
    want.insert("x/a.md".to_string(), Entry::File(b"first\n".to_vec()));
    assert_eq!(want, store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(
        fx.carry_tmp().is_dir() && fs::read_dir(fx.carry_tmp()).unwrap().count() == 0,
        "the temporary directory should exist and be empty\n{}",
        out.dump()
    );
    drop(restore);
}

/// Clears `uappnd` on drop, so the fixture's `TempDir` can be removed even when
/// an assertion panics first.
#[cfg(target_os = "macos")]
struct ClearAppendOnly {
    path: PathBuf,
}

#[cfg(target_os = "macos")]
impl Drop for ClearAppendOnly {
    fn drop(&mut self) {
        let st = StdCommand::new(find_tool("chflags"))
            .arg("nouappnd")
            .arg(&self.path)
            .status();
        if !matches!(st, Ok(s) if s.success()) {
            eprintln!("could not clear uappnd on {}", self.path.display());
        }
    }
}

/// R31 (amended 2026-10-28), macOS only — the carry places `x/a.md` through a
/// temporary file in the primary's `.claude/.puck-carry-tmp/`, which is empty
/// and carries the user flag `uappnd`: create and `link` succeed, `unlink` of
/// the temporary file fails. That is a write error of the carry: exit 4
/// `memory-harvest-failed`, two `written:` lines (`x/a.md`, then the stranded
/// temporary file `<pid>-<n>` in the temporary directory), and neither sweep
/// line.
///
/// Rewritten from the delivery-1 test, which flagged `x/` and expected the
/// temporary file beside its destination under `.<file>.puck-carry-tmp-<pid>-<n>`:
/// retired by R31 (F-TMPLOC) and R34 (`<pid>-<n>`).
#[cfg(target_os = "macos")]
#[test]
fn r31_an_unremovable_temporary_file_is_written_and_exit_4() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/a.md", "first\n");
    let x = fx.primary_store().join("x");
    fs::create_dir_all(&x).unwrap();
    let tmp = fx.carry_tmp();
    fs::create_dir_all(&tmp).unwrap();
    let st = StdCommand::new(find_tool("chflags"))
        .arg("uappnd")
        .arg(&tmp)
        .status()
        .unwrap();
    assert!(st.success(), "inconclusive: chflags uappnd failed");
    let _clear = ClearAppendOnly { path: tmp.clone() };
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 4, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:"),
        "{}",
        out.dump()
    );
    let written: Vec<&str> = out
        .stderr
        .lines()
        .filter(|l| l.starts_with("written: "))
        .collect();
    assert_eq!(written.len(), 2, "{}", out.dump());
    assert!(
        written[0].ends_with("/.claude/agent-memory/x/a.md"),
        "{}",
        out.dump()
    );
    let (dir, tmp_name) = written[1]
        .trim_start_matches("written: ")
        .rsplit_once('/')
        .map(|(d, n)| (d.to_string(), n.to_string()))
        .unwrap_or_default();
    assert!(
        dir.ends_with("/.claude/.puck-carry-tmp") && is_carry_tmp_name(&tmp_name),
        "second written path is not a temporary file of R34's form: {:?}\n{}",
        written[1],
        out.dump()
    );
    assert!(
        !out.stderr
            .lines()
            .any(|l| l.starts_with("memory: removed") || l.starts_with("memory: could not remove")),
        "{}",
        out.dump()
    );
    assert_eq!(read(&x.join("a.md")), "first\n", "{}", out.dump());
    let names = |d: &Path| -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    };
    assert_eq!(names(&x), vec!["a.md".to_string()], "{}", out.dump());
    assert_eq!(names(&tmp), vec![tmp_name], "{}", out.dump());
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

/// `^[0-9]+-[0-9]+$` (R34's `<pid>-<n>`), matched by hand.
#[cfg(target_os = "macos")]
fn is_carry_tmp_name(name: &str) -> bool {
    let Some((pid, n)) = name.split_once('-') else {
        return false;
    };
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    digits(pid) && digits(n)
}

// ═══════════════════════════════════════════════════════════════════════
// R48 — where the `memory:` lines sit after an exit-4 refusal that came
// after the carry (S-DEL-15's fixture)
// ═══════════════════════════════════════════════════════════════════════

const REFUSAL_IGNORE: &str = "target/\n.claude/\n";
const REFUSAL_NOTE: &str = ".claude/agent-memory/x/n.md";
const REFUSAL_BYTES: &str = "the note's bytes\n";

/// The refusal's stderr: the reason line, R44's lines (each by the prefix it
/// must begin with, in order), then the counts line, and nothing else.
fn assert_refusal_shape(out: &Out, r44: &[&str]) {
    assert_eq!(out.code, 4, "{}", out.dump());
    let lines: Vec<&str> = out.stderr.lines().collect();
    assert_eq!(
        lines.len(),
        r44.len() + 2,
        "first line, R44's lines, then the counts line\n{}",
        out.dump()
    );
    assert!(
        lines
            .first()
            .is_some_and(|l| l.starts_with("worktree-remove-failed:")),
        "{}",
        out.dump()
    );
    for (i, prefix) in r44.iter().enumerate() {
        assert!(
            lines.get(i + 1).is_some_and(|l| l.starts_with(prefix)),
            "line {} should begin {prefix:?}\n{}",
            i + 2,
            out.dump()
        );
    }
    assert_eq!(
        lines.last().copied(),
        Some("memory: 1 copied, 0 merged, 0 conflicts"),
        "{}",
        out.dump()
    );
}

/// S-DEL-15's fixture: an ignored `target/locked/` at mode `555` holding a
/// file, `.claude/` ignored, and one ignored note with no primary copy.
fn refusal_fixture(fx: &Fx, branch_form: bool) -> (PathBuf, RestoreMode) {
    fx.commit_ignore(REFUSAL_IGNORE);
    let wt = if branch_form {
        fx.branch_with_worktree("feat", "wt")
    } else {
        fx.detached("det", "main")
    };
    let locked = wt.join("target/locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("f"), "x").unwrap();
    write_in(&wt, REFUSAL_NOTE, REFUSAL_BYTES);
    fx.assert_ignored(&wt, REFUSAL_NOTE);
    // The bytes are read BEFORE the run: the failed removal may delete the note.
    assert_eq!(read(&wt.join(REFUSAL_NOTE)), REFUSAL_BYTES);
    let restore = RestoreMode::chmod(&locked, 0o755, 0o555);
    (wt, restore)
}

/// R48 criterion, `delete-branch` — exit 4 `worktree-remove-failed`; stderr is
/// exactly seven lines: the reason line, R44's five in order, then the counts
/// line. The primary holds the note.
#[test]
fn r48_a_failed_directory_removal_prints_the_memory_line_after_r44_on_delete_branch() {
    assert_not_root();
    let fx = Fx::new();
    let (_wt, restore) = refusal_fixture(&fx, true);
    let out = fx.delete_branch("feat");
    assert_refusal_shape(
        &out,
        &[
            "directory: ",
            "registration: ",
            "tip: ",
            "current: ",
            "recover: ",
        ],
    );
    assert_eq!(
        read(&fx.primary_store().join("x/n.md")),
        REFUSAL_BYTES,
        "{}",
        out.dump()
    );
    drop(restore);
}

/// R48 criterion, `delete-worktree` — the same fixture on a clean detached
/// worktree at `main`'s tip: exit 4, stderr exactly six lines (no `current:`).
#[test]
fn r48_a_failed_directory_removal_prints_the_memory_line_after_r44_on_delete_worktree() {
    assert_not_root();
    let fx = Fx::new();
    let (wt, restore) = refusal_fixture(&fx, false);
    let out = fx.delete_worktree(&wt);
    assert_refusal_shape(
        &out,
        &["directory: ", "registration: ", "tip: ", "recover: "],
    );
    assert_eq!(
        read(&fx.primary_store().join("x/n.md")),
        REFUSAL_BYTES,
        "{}",
        out.dump()
    );
    drop(restore);
}

// ═══════════════════════════════════════════════════════════════════════
// Round-1 review fixes (`#3614` activity 8563 and 8551): the criteria the
// spec pinned after the first red phase. Added after the fact by the fix-round
// implementer. When they were added no test above this line was edited; the
// 2026-10-28 amendments later rewrote or removed the ones they retired.
// ═══════════════════════════════════════════════════════════════════════

/// The refusal every R30/R29 name check shares: exit 3, `operational-failure:`
/// first, nothing written to the primary store, and the worktree and branch
/// still there.
fn assert_name_refusal(
    fx: &Fx,
    out: &Out,
    wt: &Path,
    before: &BTreeMap<String, Entry>,
    named: &str,
) {
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(out.first_line().contains(named), "{}", out.dump());
    assert_eq!(before, &store_snapshot(fx.repo_path()), "{}", out.dump());
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

/// R30, printable names — a name holding ESC is refused naming it escaped, and
/// the refusal holds no ESC byte; a symlink named `l<LF>m` is refused the same
/// way, and stderr stays one line (the newline cannot forge a line).
#[test]
fn r30_a_control_character_in_a_name_is_exit_3_naming_it_escaped() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    write_in(&wt, ".claude/agent-memory/x/a\u{1b}b.md", "esc\n");
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_name_refusal(&fx, &out, &wt, &before, ".claude/agent-memory/x/a\\x1bb.md");
    assert!(!out.stderr.contains('\u{1b}'), "{:?}", out.stderr);

    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    symlink("n.md", wt.join(".claude/agent-memory/x/l\nm")).unwrap();
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_name_refusal(&fx, &out, &wt, &before, ".claude/agent-memory/x/l\\x0am");
    assert_eq!(out.stderr.lines().count(), 1, "{:?}", out.stderr);
}

/// R30, printable names, tracked — in a re-including fixture a TRACKED store
/// file named `a<LF>b.md` refuses the carry too (the walk reads every name),
/// and stderr is exactly one line.
#[test]
fn r30_a_tracked_file_with_a_newline_in_its_name_is_exit_3_one_line() {
    let fx = Fx::new();
    fx.commit_ignore(REINCLUDE);
    fx.commit_file(
        fx.repo_path(),
        ".claude/agent-memory/x/a\nb.md",
        "tracked\n",
        "memory #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_name_refusal(&fx, &out, &wt, &before, ".claude/agent-memory/x/a\\x0ab.md");
    assert_eq!(out.stderr.lines().count(), 1, "{:?}", out.stderr);
}

// ═══════════════════════════════════════════════════════════════════════
// R34 — lost notes, neutral between fix shapes
// ═══════════════════════════════════════════════════════════════════════
//
// Retires `r30_a_note_named_like_a_carry_temporary_file_*` (the delivery-1
// test of R30's reserved-name refusal): the 2026-10-28 amendment drops that
// refusal, and its function-name grep must print nothing. R34's criterion on
// lost notes covers a note with such a name instead.

/// A run of `delete-branch` passes when one of two outcomes holds, and fails on
/// any other (R34's criterion on lost notes):
/// - it exits 0, a file outside the carry's temporary directory
///   (`<primary>/.claude/.puck-carry-tmp/`) but under the primary's
///   `.claude/agent-memory/` holds `b` afterwards, and every primary-store file
///   that existed before the run holds its prior bytes;
/// - it exits 3 or 4, the worktree and branch still exist, the worktree's note
///   still holds `b`, and every path on a `written:` line exists afterwards.
fn assert_lost_notes_outcome(
    fx: &Fx,
    wt: &Path,
    note_rel: &str,
    before: &BTreeMap<String, Entry>,
    out: &Out,
) {
    match out.code {
        0 => {
            let after = store_snapshot(fx.repo_path());
            assert!(
                after
                    .values()
                    .any(|e| matches!(e, Entry::File(bytes) if bytes == b"b")),
                "exit 0, but no file under the primary store holds `b`: the note was lost\n{}",
                out.dump()
            );
            assert_store_only_grew(before, &after, &out.dump());
        }
        3 | 4 => {
            assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
            assert_eq!(read(&wt.join(note_rel)), "b", "{}", out.dump());
            for l in out.stderr.lines().filter(|l| l.starts_with("written: ")) {
                let path = l.trim_start_matches("written: ");
                assert!(
                    fs::symlink_metadata(path).is_ok(),
                    "{path:?} is on a `written:` line and does not exist\n{}",
                    out.dump()
                );
            }
        }
        _ => panic!("neither outcome holds\n{}", out.dump()),
    }
}

/// Lost notes, fixture 1 — the primary holds `x/..puck-carry-tmp-1-0` (`a`) and
/// the worktree's `x/..puck-carry-tmp-1-0` holds `b`. Warden's H1: the sidecar
/// of such a name is itself named like a temporary file of the old scheme.
#[test]
fn r34_lost_notes_a_differing_note_named_with_a_leading_dot_pair() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    let rel = ".claude/agent-memory/x/..puck-carry-tmp-1-0";
    write_in(&wt, rel, "b");
    write_in(fx.repo_path(), rel, "a");
    fx.assert_ignored(&wt, rel);
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_lost_notes_outcome(&fx, &wt, rel, &before, &out);
}

/// Lost notes, fixture 2 — the worktree directory is `wt.puck-carry-tmp-1`; the
/// primary holds `x/.n` (`a`) and `x/.n.carried-wt.puck-carry-tmp-1` (`c`), and
/// the worktree's `x/.n` holds `b`.
#[test]
fn r34_lost_notes_a_worktree_key_that_holds_the_old_temporary_infix() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt.puck-carry-tmp-1");
    let rel = ".claude/agent-memory/x/.n";
    write_in(&wt, rel, "b");
    write_in(fx.repo_path(), rel, "a");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/.n.carried-wt.puck-carry-tmp-1",
        "c",
    );
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_lost_notes_outcome(&fx, &wt, rel, &before, &out);
}

/// Lost notes, fixture 3 — the worktree holds `x/.n.md.puck-carry-tmp-1-0`
/// (`b`) and the primary has no copy: a note named like a temporary file of the
/// old scheme.
#[test]
fn r34_lost_notes_a_note_named_like_an_old_scheme_temporary_file() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    let rel = ".claude/agent-memory/x/.n.md.puck-carry-tmp-1-0";
    write_in(&wt, rel, "b");
    fx.assert_ignored(&wt, rel);
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_lost_notes_outcome(&fx, &wt, rel, &before, &out);
}

/// Lost notes, fixture 4 — the worktree holds `.puck-carry-tmp/k.md`
/// (store-relative, `b`) and the primary's store holds the same file with `b`,
/// so the note is classified byte-identical and nothing is written for it
/// (Warden's spec-stage H1: a temporary directory inside the store would sweep
/// it at exit 0).
#[test]
fn r34_lost_notes_a_byte_identical_note_under_the_stores_temporary_named_directory() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    let rel = ".claude/agent-memory/.puck-carry-tmp/k.md";
    write_in(&wt, rel, "b");
    write_in(fx.repo_path(), rel, "b");
    fx.assert_ignored(&wt, rel);
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_lost_notes_outcome(&fx, &wt, rel, &before, &out);
}

// ═══════════════════════════════════════════════════════════════════════
// R29 — the key is the worktree directory's basename
// ═══════════════════════════════════════════════════════════════════════

/// R29 (2026-10-28, L1/L2) — a landed branch whose worktree directory is `wt`,
/// ESC, `x`, holding an ignored `x/n.md` with no primary copy: `delete-branch`
/// exits 3; stderr is exactly one line beginning `operational-failure:`
/// containing `wt\x1bx`, not containing the path of the directory that holds the
/// worktree, and holding no ESC byte; nothing is written; the worktree and
/// branch remain. Control: the same fixture with the directory `wtx` exits 0
/// and carries the note.
#[test]
fn r29_a_key_holding_a_control_character_is_refused_naming_it_escaped() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt\u{1b}x");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    let before = store_snapshot(fx.repo_path());
    let out = fx.delete_branch("feat");
    assert_name_refusal(&fx, &out, &wt, &before, "wt\\x1bx");
    assert_eq!(out.stderr.lines().count(), 1, "{:?}", out.stderr);
    assert!(
        !out.stderr.contains('\u{1b}'),
        "a raw ESC byte reached stderr: {:?}",
        out.stderr
    );
    assert!(
        !out.stderr.contains(s(fx.wt_holder.path())),
        "the refusal line prints the worktree's root\n{}",
        out.dump()
    );
    assert!(
        !fx.carry_tmp().exists(),
        "something was written\n{}",
        out.dump()
    );
}

/// R29 control — the same fixture with the directory named `wtx`.
#[test]
fn r29_control_a_printable_key_is_carried() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wtx");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(read(&fx.primary_store().join("x/n.md")), "a note\n");
    assert!(!wt.exists(), "{}", out.dump());
}

/// R29 (2026-10-28) — a worktree directory named `wt.puck-carry-tmp-1` is an
/// ordinary key: `delete-branch` exits 0 and the primary's `x/n.md` is
/// byte-identical to the worktree's. Retires the delivery-1 refusal of a key
/// holding `.puck-carry-tmp-` (R29 superseded it: the temporary files left the
/// namespace sidecars share).
#[test]
fn r29_a_worktree_directory_named_with_the_old_marker_is_carried() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt.puck-carry-tmp-1");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        read(&fx.primary_store().join("x/n.md")),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

// ═══════════════════════════════════════════════════════════════════════
// R6 — a link on the destination's path refuses, whatever the classification
// ═══════════════════════════════════════════════════════════════════════

/// R6 (2026-10-28, Warden's H1) — the worktree holds only the ignored `x/k.md`
/// (`b`). The primary's `.claude/agent-memory/x` is a symlink to a directory
/// OUTSIDE the primary's `.claude/` holding a regular `k.md` (`b`), so the note
/// would classify byte-identical and need no write. `delete-branch` exits 3,
/// stderr's first line begins `memory-harvest-failed:` and contains
/// `.claude/agent-memory/x`, the target directory holds only `k.md` (`b`), and
/// the worktree and branch remain.
#[test]
fn r6_a_linked_destination_directory_refuses_even_a_byte_identical_note() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/k.md", "b");
    let outside = fx.aux_path("outside-x");
    write_in(&outside, "k.md", "b");
    fs::create_dir_all(fx.primary_store()).unwrap();
    symlink(&outside, fx.primary_store().join("x")).unwrap();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:")
            && out.first_line().contains(".claude/agent-memory/x"),
        "{}",
        out.dump()
    );
    let mut left: Vec<String> = fs::read_dir(&outside)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(left, vec!["k.md"], "{}", out.dump());
    assert_eq!(read(&outside.join("k.md")), "b", "{}", out.dump());
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

/// R6, same criterion, the other link — `.claude/agent-memory` itself is a
/// symlink to a directory holding `x/k.md` (`b`): exit 3, the first line
/// begins `memory-harvest-failed:` and contains `.claude/agent-memory`, and that
/// directory is unchanged.
#[test]
fn r6_a_linked_store_refuses_even_a_byte_identical_note() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/k.md", "b");
    let outside = fx.aux_path("outside-store");
    write_in(&outside, "x/k.md", "b");
    fs::create_dir_all(fx.repo_path().join(".claude")).unwrap();
    symlink(&outside, fx.primary_store()).unwrap();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:")
            && out.first_line().contains(".claude/agent-memory"),
        "{}",
        out.dump()
    );
    assert_eq!(read(&outside.join("x/k.md")), "b", "{}", out.dump());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1, "{}", out.dump());
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

// ═══════════════════════════════════════════════════════════════════════
// R31 — the temporary directory is a directory, or the carry refuses
// ═══════════════════════════════════════════════════════════════════════

/// R31 (F-TMPLOC) — the worktree holds the ignored `x/n.md` with no primary
/// copy; the primary's `x/` exists and `.claude/.puck-carry-tmp` is a SYMLINK
/// to a directory outside `.claude/`. `delete-branch` exits 3, stderr's first
/// line begins `memory-harvest-failed:` and contains `.claude/.puck-carry-tmp`,
/// the target directory is unchanged, the primary holds no `x/n.md`, and the
/// worktree and branch remain.
#[test]
fn r31_a_temporary_directory_that_is_a_link_refuses_the_carry() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    fs::create_dir_all(fx.primary_store().join("x")).unwrap();
    let outside = fx.aux_path("outside-tmp");
    fs::create_dir_all(&outside).unwrap();
    symlink(&outside, fx.carry_tmp()).unwrap();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:")
            && out.first_line().contains(".claude/.puck-carry-tmp"),
        "{}",
        out.dump()
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0, "{}", out.dump());
    assert!(
        !fx.primary_store().join("x/n.md").exists(),
        "{}",
        out.dump()
    );
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

/// R31, same criterion — `.claude/.puck-carry-tmp` is a regular file: exit 3,
/// the same first line, the file's bytes unchanged.
#[test]
fn r31_a_temporary_directory_that_is_a_regular_file_refuses_the_carry() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    fs::create_dir_all(fx.primary_store().join("x")).unwrap();
    fs::write(fx.carry_tmp(), "not a directory\n").unwrap();
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("memory-harvest-failed:")
            && out.first_line().contains(".claude/.puck-carry-tmp"),
        "{}",
        out.dump()
    );
    assert_eq!(read(&fx.carry_tmp()), "not a directory\n", "{}", out.dump());
    assert!(
        !fx.primary_store().join("x/n.md").exists(),
        "{}",
        out.dump()
    );
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
}

/// R30 / R48, a store holding only a link — `delete-branch` and
/// `delete-worktree` each exit 0; stderr's last line is the skipped-symlink
/// line, no other line begins `memory:`, and no lock directory was made.
#[test]
fn r48_a_store_holding_only_a_link_prints_the_skipped_line_and_no_counts() {
    for branch_form in [true, false] {
        let fx = Fx::new();
        fx.commit_ignore(STORE_IGNORED);
        let wt = if branch_form {
            fx.branch_with_worktree("feat", "wt")
        } else {
            fx.detached("det", "main")
        };
        let outside = fx.aux_path("outside.md");
        fs::write(&outside, "elsewhere\n").unwrap();
        fs::create_dir_all(wt.join(".claude/agent-memory/x")).unwrap();
        symlink(&outside, wt.join(".claude/agent-memory/x/l.md")).unwrap();
        let out = if branch_form {
            fx.delete_branch("feat")
        } else {
            fx.delete_worktree(&wt)
        };
        assert_eq!(out.code, 0, "{}", out.dump());
        assert_eq!(out.stderr.lines().last(), Some(LINK_LINE), "{}", out.dump());
        assert_eq!(
            out.stderr
                .lines()
                .filter(|l| l.starts_with("memory:"))
                .count(),
            1,
            "{}",
            out.dump()
        );
        assert!(
            !fx.repo_path()
                .join(".git")
                .join(PLUGIN)
                .join("memory-carry")
                .exists(),
            "{}",
            out.dump()
        );
    }
}

/// puck-merge R48, a refusal raised to exit 4 — a landed branch whose clean
/// worktree was locked before the run, holding an ignored `x/n.md`. The
/// primary's `.claude/agent-memory/` exists, is writable and holds no `x/`, and
/// the primary's `.claude/` holds no `.puck-carry-tmp/`. The carry writes (`x/`,
/// the temporary directory, `x/n.md`), then R37 refuses on the lock, and the run
/// exits 4 with the refusal's own reason line, one `written:` line per written
/// path and the counts line: FIVE lines, nothing on stdout. Control: the same
/// fixture without the note exits 3 with exactly one line.
///
/// Changed from four lines by the 2026-10-28 amendments (R31 creates
/// `.claude/.puck-carry-tmp/` when first needed and reports it, F-TMPLOC).
#[test]
fn r48_a_refusal_after_the_carry_wrote_is_raised_to_exit_4_with_written_lines() {
    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, ".claude/agent-memory/x/n.md", "a note\n");
    fs::create_dir_all(fx.primary_store()).unwrap();
    assert!(!fx.carry_tmp().exists(), "fixture: no temporary directory");
    fx.git(
        fx.repo_path(),
        &["worktree", "lock", "--reason", "other", s(&wt)],
    );
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 4, "{}", out.dump());
    assert!(out.stdout.is_empty(), "{}", out.dump());
    let lines: Vec<&str> = out.stderr.lines().collect();
    assert_eq!(lines.len(), 5, "{}", out.dump());
    assert!(lines[0].starts_with("worktree-locked:"), "{}", out.dump());
    assert!(
        lines[1].starts_with("written: ") && lines[1].ends_with("/.claude/agent-memory/x"),
        "{}",
        out.dump()
    );
    assert!(
        lines[2].starts_with("written: ") && lines[2].ends_with("/.claude/.puck-carry-tmp"),
        "{}",
        out.dump()
    );
    assert!(
        lines[3].starts_with("written: ") && lines[3].ends_with("/.claude/agent-memory/x/n.md"),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines[4],
        "memory: 1 copied, 0 merged, 0 conflicts",
        "{}",
        out.dump()
    );
    assert!(wt.exists() && fx.branch_exists("feat"), "{}", out.dump());
    assert!(
        fx.repo_path().join(".git/worktrees/wt/locked").exists(),
        "{}",
        out.dump()
    );
    assert_eq!(read(&fx.primary_store().join("x/n.md")), "a note\n");

    let fx = Fx::new();
    fx.commit_ignore(STORE_IGNORED);
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "lock", "--reason", "other", s(&wt)],
    );
    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert_eq!(out.stderr.lines().count(), 1, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-locked:"),
        "{}",
        out.dump()
    );
}
