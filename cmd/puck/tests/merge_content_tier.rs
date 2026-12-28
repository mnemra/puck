// The root `clippy.toml` carve-out (`allow-unwrap-in-tests`) only reaches
// code inside `#[test]` functions themselves; this file's fixture helpers
// sit outside them, so they need their own `#[expect]` — the same pattern
// `cmd/puck/tests/merge_acceptance.rs` and `cmd/puck/tests/merge.rs` use.
#![expect(
    clippy::unwrap_used,
    reason = "test fixtures; a broken fixture should panic, not propagate"
)]

//! Black-box RED-PHASE acceptance tests for `puck merge` revision 5, §4.13
//! (R45–R49) and the strict stand-in for `docs/specs/2026-09-17-agent-memory-carry.md`
//! R21 (Task #3641), written by Glitch from `docs/specs/puck-merge.md`
//! (main's copy) and from nothing else.
//!
//! Every assertion crosses the CLI's process boundary: `assert_cmd` drives
//! the real `puck` binary against real git repositories built with plain
//! `git` subprocess calls in `tempfile::tempdir()`, and results are read back
//! with plain `git` or through the CLI's own stdout/stderr. No `merge_core`
//! type is constructed or called here.
//!
//! **Sanctioned reads, declared:**
//! - `docs/specs/puck-merge.md` (R1–R49, §5) and
//!   `docs/specs/2026-09-17-agent-memory-carry.md` R7 and R21 as on `main` —
//!   the authority. R7 is read only for the sidecar naming
//!   (`<basename>.carried-<key><ext>`) that R21 (c) refers to.
//! - `cmd/puck/tests/merge_acceptance.rs`, read ONLY for fixture plumbing
//!   (the primary/worktree-holder split, the `Snapshot` no-modification
//!   shape, the `commit_file`/`branch_with_worktree` helpers, the
//!   `inconclusive:` precondition idiom). The helpers below mirror that
//!   harness; the one deliberate difference is isolation (next paragraph).
//! - `libs/merge-core/*.rs`, scanned as TEXT by the two static criteria of
//!   R45 (`Command::new("git")` and `blob_path` outside `#[cfg(test)]`) and
//!   the `MemoryUncarried` pin in R48 — the requirement itself specifies those
//!   greps. No behaviour was learned from the source.
//!
//! **Isolation (R49).** `GIT_CONFIG_GLOBAL=/dev/null` does not reach
//! `$XDG_CONFIG_HOME/git/ignore` (measured by the spec, git 2.54.0), and a
//! developer machine very likely ignores `.claude/` globally. Every fixture
//! here therefore sets `HOME` and `XDG_CONFIG_HOME` to a PER-TEST fresh
//! directory, on the fixture's `git` calls AND on the `puck` process, and
//! asserts the probe `.claude/agent-memory/probe/MEMORY.md` reports `??`
//! (`inconclusive:` otherwise) before anything else. Because every `puck` run
//! is a fresh process, R49's "libgit2 resolves its search paths once" concern
//! does not arise at this boundary. Nothing is ever installed into a shared
//! home, so parallel tests cannot see each other's global excludes.
//!
//! **What this file does NOT cover, and why** (library-boundary criteria,
//! routed back to the implementer's own suite): the *class* distinction
//! (`identical` vs `superseded`) is not printed on success, so it is observed
//! here only through exit code and `landed-by: content <F>`; every "seeded
//! control" run (R45's attribution seeds, the dropped-entry seeds, R47's
//! "seeded removal of the guard", R49's six recorded reds) needs a seam in
//! the production build the spec forbids as an always-compiled hook; R49's
//! in-library differential is the implementer's. R49 is covered here by a
//! CLI-level differential against an independent plain-`git` reference.

mod support;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use tempfile::TempDir;

// ═══════════════════════════════════════════════════════════════════════
// Fixture plumbing
// ═══════════════════════════════════════════════════════════════════════

/// A primary checkout, a SEPARATE holder directory for linked worktrees (a
/// worktree inside the primary shows up as untracked there), a per-test
/// `HOME`/`XDG_CONFIG_HOME`, and a scratch directory for markers and links.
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
    fn stderr_lines(&self) -> Vec<String> {
        self.stderr.lines().map(str::to_string).collect()
    }
    fn stdout_lines(&self) -> Vec<String> {
        self.stdout.lines().map(str::to_string).collect()
    }
    fn first_line(&self) -> String {
        self.stderr.lines().next().unwrap_or_default().to_string()
    }
    fn dump(&self) -> String {
        format!(
            "exit {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.code, self.stdout, self.stderr
        )
    }
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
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
        fx.commit_empty(fx.repo_path(), "init #1");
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

    fn git_cmd(&self, dir: &Path, args: &[&str]) -> StdCommand {
        let mut c = StdCommand::new("git");
        c.arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("GIT_AUTHOR_NAME", "glitch-content-tier")
            .env("GIT_AUTHOR_EMAIL", "glitch@example.invalid")
            .env("GIT_COMMITTER_NAME", "glitch-content-tier")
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

    /// stdout, trimmed. Requires success.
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

    /// (success, untrimmed stdout, stderr) — for probes where failure is data.
    fn git_try(&self, dir: &Path, args: &[&str]) -> (bool, String, String) {
        let out = self.git_cmd(dir, args).output().unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn commit_files(&self, dir: &Path, files: &[(&str, &str)], message: &str) {
        for (f, c) in files {
            let p = dir.join(f);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&p, c).unwrap();
            self.git(dir, &["add", "-f", f]);
        }
        self.git(dir, &["commit", "-q", "-m", message]);
    }

    fn commit_file(&self, dir: &Path, file: &str, content: &str, message: &str) {
        self.commit_files(dir, &[(file, content)], message);
    }

    fn commit_empty(&self, dir: &Path, message: &str) {
        self.git(dir, &["commit", "-q", "--allow-empty", "-m", message]);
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

    fn puck(&self) -> Command {
        let mut cmd = Command::from_std(support::puck(Some(self.home.path()), true));
        cmd.env_remove("GIT_CONFIG_GLOBAL")
            .env_remove("GIT_CONFIG_SYSTEM")
            .env_remove("GIT_CONFIG_NOSYSTEM")
            .env_remove("GIT_CONFIG_COUNT")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_DIR")
            .env_remove("GIT_COMMON_DIR")
            .env("XDG_CONFIG_HOME", self.home.path());
        cmd
    }

    fn run(&self, args: &[&str]) -> Out {
        let o = self.puck().args(args).output().unwrap();
        Out {
            code: o.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&o.stdout).to_string(),
            stderr: String::from_utf8_lossy(&o.stderr).to_string(),
        }
    }

    fn delete_branch(&self, branch: &str) -> Out {
        self.run(&[
            "merge",
            "delete-branch",
            "--repo",
            s(self.repo_path()),
            "--branch",
            branch,
        ])
    }

    fn delete_worktree(&self, wt: &Path) -> Out {
        self.run(&[
            "merge",
            "delete-worktree",
            "--repo",
            s(self.repo_path()),
            "--worktree",
            s(wt),
        ])
    }

    /// Appends a pattern to the per-test global excludes file
    /// (`$XDG_CONFIG_HOME/git/ignore`) — never a shared one.
    fn global_ignore(&self, pattern: &str) {
        let dir = self.home.path().join("git");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ignore");
        let mut cur = std::fs::read_to_string(&p).unwrap_or_default();
        cur.push_str(pattern);
        cur.push('\n');
        std::fs::write(p, cur).unwrap();
    }

    /// Appends a pattern to `<common>/info/exclude`.
    fn info_exclude(&self, pattern: &str) {
        let dir = self.repo_path().join(".git/info");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("exclude");
        let mut cur = std::fs::read_to_string(&p).unwrap_or_default();
        cur.push_str(pattern);
        cur.push('\n');
        std::fs::write(p, cur).unwrap();
    }

    /// R49's isolation probe: a fresh repo under THIS fixture's `HOME` and
    /// `XDG_CONFIG_HOME` must report the agent-memory probe file as `??`.
    fn assert_isolation_probe(&self) {
        let probe = self.aux_path("isolation-probe");
        std::fs::create_dir_all(&probe).unwrap();
        self.git(&probe, &["init", "-q", "-b", "main"]);
        let f = probe.join(".claude/agent-memory/probe/MEMORY.md");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "probe\n").unwrap();
        let st = self.git_out(&probe, &["status", "--porcelain", "--untracked-files=all"]);
        assert!(
            st.contains("?? .claude/agent-memory/probe/MEMORY.md"),
            "inconclusive: isolation probe: `.claude/agent-memory/probe/MEMORY.md` did not report `??` \
             under a fresh HOME/XDG_CONFIG_HOME (got {st:?}); an ignore source leaks into this fixture"
        );
    }

    /// The path git has recorded for the worktree whose directory is `wt`.
    fn recorded(&self, wt: &Path) -> String {
        let list = self.git_out(self.repo_path(), &["worktree", "list", "--porcelain"]);
        let want = wt.canonicalize().unwrap();
        let found = list
            .lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .find(|p| Path::new(p).canonicalize().is_ok_and(|c| c == want));
        assert!(
            found.is_some(),
            "fixture: {} is not in `git worktree list`:\n{list}",
            wt.display()
        );
        found.unwrap().to_string()
    }

    /// The absolute registration directory (`<common>/worktrees/<name>`).
    fn reg_dir(&self, wt: &Path) -> PathBuf {
        PathBuf::from(self.git_out(wt, &["rev-parse", "--absolute-git-dir"]))
    }

    fn head(&self, dir: &Path) -> String {
        self.git_out(dir, &["rev-parse", "HEAD"])
    }

    /// The `! ` rows of `git status --porcelain=v2 --untracked-files=all
    /// --ignored=matching`, as git prints them (the command R46 names).
    fn ignored_rows(&self, wt: &Path) -> Vec<String> {
        self.git_out(
            wt,
            &[
                "status",
                "--porcelain=v2",
                "--untracked-files=all",
                "--ignored=matching",
            ],
        )
        .lines()
        .filter_map(|l| l.strip_prefix("! "))
        .map(str::to_string)
        .collect()
    }

    fn assert_not_ignored_by_anything(&self, wt: &Path, rel: &str) {
        let (ok, ..) = self.git_try(wt, &["check-ignore", "-q", "--no-index", rel]);
        assert!(
            !ok,
            "inconclusive: `{rel}` is already ignored in the fixture before the pattern is installed"
        );
    }

    /// R21 / R48 precondition: git honours an ignore for `rel` (any source).
    fn assert_ignored(&self, wt: &Path, rel: &str) {
        let (ok, ..) = self.git_try(wt, &["check-ignore", "-q", rel]);
        assert!(
            ok,
            "inconclusive: `git -C {} check-ignore -q {rel}` did not exit 0 — the fixture is not the ignored-store shape",
            wt.display()
        );
    }
}

/// Everything R6 says a refusal must leave byte-identical, for either verb.
#[derive(Debug, PartialEq, Eq)]
struct Snap {
    main: String,
    branch: Option<String>,
    worktree_list: String,
    repo_status: String,
    wt_status: Option<String>,
    wt_head: Option<String>,
    refs_heads: String,
}

fn snap(fx: &Fx, branch: Option<&str>, wt: Option<&Path>) -> Snap {
    let r = fx.repo_path();
    Snap {
        main: fx.git_out(r, &["rev-parse", "main"]),
        branch: branch.map(|b| fx.git_out(r, &["rev-parse", b])),
        worktree_list: fx.git_out(r, &["worktree", "list", "--porcelain"]),
        repo_status: fx.git_out(r, &["status", "--porcelain"]),
        wt_status: wt.map(|w| fx.git_out(w, &["status", "--porcelain"])),
        wt_head: wt.map(|w| fx.head(w)),
        refs_heads: fx.git_out(r, &["for-each-ref", "refs/heads/"]),
    }
}

/// Restores a directory's mode on drop so `TempDir` cleanup never fails.
struct RestoreMode {
    path: PathBuf,
    mode: u32,
}

impl RestoreMode {
    fn chmod(path: &Path, from: u32, to: u32) -> RestoreMode {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(to)).unwrap();
        RestoreMode {
            path: path.to_path_buf(),
            mode: from,
        }
    }
}

impl Drop for RestoreMode {
    fn drop(&mut self) {
        if let Err(e) =
            std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(self.mode))
        {
            eprintln!("could not restore mode on {}: {e}", self.path.display());
        }
    }
}

fn assert_not_root() {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::geteuid() };
    assert!(
        uid != 0,
        "inconclusive: running as root, so `chmod 000` does not make a path unreadable"
    );
}

fn stderr_is(out: &Out, expected: &[String]) {
    assert_eq!(out.stderr_lines(), expected, "{}", out.dump());
}

/// R46's last criterion, applied to every non-success outcome below: a
/// refusal carries none of the success-only lines.
fn assert_no_success_lines(out: &Out) {
    for l in out.stderr.lines() {
        assert!(
            !l.starts_with("ignored-removed:")
                && !l.starts_with("working-tree:")
                && !l.starts_with("landed-by:"),
            "a non-zero exit carried a success-only line {l:?}\n{}",
            out.dump()
        );
    }
}

fn lns(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_string()).collect()
}

fn cherry_marks(fx: &Fx, upstream: &str, head: &str) -> Vec<char> {
    let (ok, out, _) = fx.git_try(fx.repo_path(), &["cherry", upstream, head]);
    assert!(ok, "inconclusive: `git cherry {upstream} {head}` failed");
    out.lines().filter_map(|l| l.chars().next()).collect()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), &t).unwrap();
        }
    }
}

fn same_path(printed: &str, actual: &Path) -> bool {
    Path::new(printed)
        .canonicalize()
        .is_ok_and(|c| c == actual.canonicalize().unwrap())
}

/// Text scan of `libs/merge-core/*.rs`: occurrences of `needle` on lines
/// before the first `#[cfg(test)]` of each file ("outside test code"), and
/// the count anywhere (the positive control that the scan can hit).
fn scan_merge_core(needle: &str) -> (Vec<String>, usize) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/merge-core");
    let mut outside = Vec::new();
    let mut anywhere = 0usize;
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let mut in_test = false;
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("#[cfg(test)]") {
                in_test = true;
            }
            if line.contains(needle) {
                anywhere += 1;
                if !in_test {
                    outside.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
                }
            }
        }
    }
    (outside, anywhere)
}

// ═══════════════════════════════════════════════════════════════════════
// R45 (a) committed population — classes observed through the CLI
// ═══════════════════════════════════════════════════════════════════════

/// R45 (a)+(c), first criterion — `main` holds f=v1; the branch tip sets
/// f=v2 and adds g=w; `main` gains a squash commit (f=v2, g=w, plus an
/// unrelated file so no patch-id matches) and then f=v3. `git cherry` prints
/// `+` (precondition). The committed population is {f, g}: f *superseded*, g
/// *identical* — both on main, so the delete is allowed with `landed-by:
/// content 2`. The class itself is library-boundary; this is its observable.
#[test]
fn r45_a_squash_then_later_edit_is_on_main_and_deletes_with_content_2() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "f", "v1\n", "base f #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_files(&wt, &[("f", "v2\n"), ("g", "w\n")], "feat: f and g #2");
    fx.commit_files(
        fx.repo_path(),
        &[("f", "v2\n"), ("g", "w\n"), ("extra", "e\n")],
        "squash by hand #3",
    );
    fx.commit_file(fx.repo_path(), "f", "v3\n", "later edit #4");
    assert_eq!(
        cherry_marks(&fx, "main", "feat"),
        vec!['+'],
        "inconclusive: precondition — `git cherry main feat` must print `+` for the branch commit"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(&out, &lns(&["landed-by: content 2"]));
    assert_eq!(out.stdout_lines().len(), 4, "{}", out.dump());
    assert!(
        fx.git_out(fx.repo_path(), &["branch", "--list", "feat"])
            .is_empty()
    );
    assert!(!wt.exists());
}

/// R45 (a)+(c), second criterion — the same fixture with `main`'s squash
/// commit omitted: f and g are both *absent*. R46 body: `2 of 2 entries`,
/// `committed absent f`, `committed absent g` (tree order), the `commits:`
/// block, nothing else. Nothing modified.
#[test]
fn r45_a_same_fixture_without_the_squash_commit_refuses_f_and_g_absent() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "f", "v1\n", "base f #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_files(&wt, &[("f", "v2\n"), ("g", "w\n")], "feat: f and g #2");
    fx.commit_file(fx.repo_path(), "f", "v3\n", "later edit #4");
    let tip = fx.git_out(&wt, &["rev-parse", "HEAD"]);
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 2 of 2 entries are not on main".to_string(),
            "  committed absent f".to_string(),
            "  committed absent g".to_string(),
            "commits: 1 of 1 commits in main..feat are not on main".to_string(),
            format!("  unlanded {tip}"),
        ],
    );
    assert_eq!(out.stdout, "", "{}", out.dump());
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (a)+(c), third criterion, first half — the branch deletes `h` (present
/// at the base) and `main` also deleted it (in a commit that also adds a file,
/// so no patch-id matches): the deletion is *identical* → exit 0, `content 1`.
#[test]
fn r45_a_deletion_main_also_took_is_identical_and_deletes_with_content_1() {
    let fx = Fx::new();
    fx.commit_files(fx.repo_path(), &[("h", "hh\n"), ("k", "kk\n")], "base #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(&wt, &["rm", "-q", "h"]);
    fx.git(&wt, &["commit", "-q", "-m", "feat: drop h #2"]);
    fx.git(fx.repo_path(), &["rm", "-q", "h"]);
    std::fs::write(fx.repo_path().join("other"), "o\n").unwrap();
    fx.git(fx.repo_path(), &["add", "other"]);
    fx.git(
        fx.repo_path(),
        &["commit", "-q", "-m", "main drops h too #3"],
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(&out, &lns(&["landed-by: content 1"]));
}

/// R45 (a)+(c), third criterion, second half — `main` still holds `h`: the
/// deletion is *deletion-not-on-main* and is named as such.
#[test]
fn r45_a_deletion_main_did_not_take_is_deletion_not_on_main() {
    let fx = Fx::new();
    fx.commit_files(fx.repo_path(), &[("h", "hh\n"), ("k", "kk\n")], "base #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(&wt, &["rm", "-q", "h"]);
    fx.git(&wt, &["commit", "-q", "-m", "feat: drop h #2"]);
    fx.commit_file(fx.repo_path(), "other", "o\n", "unrelated #3");
    let tip = fx.git_out(&wt, &["rev-parse", "HEAD"]);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 1 of 1 entries are not on main".to_string(),
            "  committed deletion-not-on-main h".to_string(),
            "commits: 1 of 1 commits in main..feat are not on main".to_string(),
            format!("  unlanded {tip}"),
        ],
    );
}

/// R45 (c)/(d) and S-DEL-21, fourth criterion — the branch sets `f` to the
/// version it had two commits before the base: in `main`'s history, in no
/// commit of `<T>..main` → *absent*; refused on purpose. (The seeded
/// widened-range control is library-boundary and routed back.)
#[test]
fn r45_c_branch_reverting_f_to_a_pre_base_version_is_absent() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "f", "v0\n", "f v0 #1");
    fx.commit_file(fx.repo_path(), "f", "v1\n", "f v1 #2");
    fx.commit_file(fx.repo_path(), "f", "v2\n", "f v2 #3");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, "f", "v0\n", "feat: revert f to v0 #4");
    fx.commit_file(fx.repo_path(), "unrelated", "u\n", "unrelated #5");
    let tip = fx.git_out(&wt, &["rev-parse", "HEAD"]);
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 1 of 1 entries are not on main".to_string(),
            "  committed absent f".to_string(),
            "commits: 1 of 1 commits in main..feat are not on main".to_string(),
            format!("  unlanded {tip}"),
        ],
    );
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (a), orphan criterion, first half — a branch rooted in an unrelated
/// history (`checkout --orphan`, one commit adding `o.txt`), `main` lacking
/// `o.txt`: the population is every entry of the tip tree, *absent* → exit 1.
#[test]
fn r45_a_unrelated_history_with_entry_absent_from_main_refuses() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(&wt, &["checkout", "-q", "--orphan", "feat-tmp"]);
    fx.commit_file(&wt, "o.txt", "orphan\n", "orphan root #2");
    fx.git(fx.repo_path(), &["branch", "-f", "feat", "feat-tmp"]);
    fx.git(&wt, &["checkout", "-q", "feat"]);
    fx.git(fx.repo_path(), &["branch", "-D", "feat-tmp"]);
    fx.commit_file(fx.repo_path(), "m.txt", "m\n", "main moves #3");
    let (ok, ..) = fx.git_try(fx.repo_path(), &["merge-base", "feat", "main"]);
    assert!(
        !ok,
        "inconclusive: precondition — feat and main must share no merge base"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    assert_eq!(
        out.first_line(),
        "branch-not-landed: feat: 1 of 1 entries are not on main",
        "{}",
        out.dump()
    );
    assert!(
        out.stderr.contains("  committed absent o.txt"),
        "{}",
        out.dump()
    );
    assert_no_success_lines(&out);
}

/// R45 (a), orphan criterion, second half — `main` holds a byte-identical
/// `o.txt` at its tip → *identical* → exit 0 `landed-by: content 1`.
#[test]
fn r45_a_unrelated_history_with_entry_identical_on_main_deletes_with_content_1() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(&wt, &["checkout", "-q", "--orphan", "feat-tmp"]);
    fx.commit_file(&wt, "o.txt", "orphan\n", "orphan root #2");
    fx.git(fx.repo_path(), &["branch", "-f", "feat", "feat-tmp"]);
    fx.git(&wt, &["checkout", "-q", "feat"]);
    fx.git(fx.repo_path(), &["branch", "-D", "feat-tmp"]);
    fx.commit_file(fx.repo_path(), "o.txt", "orphan\n", "main holds o.txt #3");
    let (ok, ..) = fx.git_try(fx.repo_path(), &["merge-base", "feat", "main"]);
    assert!(
        !ok,
        "inconclusive: precondition — feat and main must share no merge base"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(&out, &lns(&["landed-by: content 1"]));
}

/// R45 (a), two-merge-base criterion — a criss-cross: the population is the
/// UNION of both diffs. `q` differs only against base x1, `r` only against
/// base m1; both end up *absent* on `main`, so `2 of 2 entries` (a single-base
/// reading would name one of them). R42 declines (a merge in range), so the
/// `commits:` line is the not-classified form naming the merge commit.
#[test]
fn r45_a_two_merge_bases_population_is_the_union_of_both_diffs() {
    let fx = Fx::new();
    fx.commit_files(fx.repo_path(), &[("q", "q0\n"), ("r", "r0\n")], "base #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, "q", "qx\n", "x1 #2");
    let x1 = fx.head(&wt);
    fx.commit_file(fx.repo_path(), "r", "rm\n", "m1 #3");
    let m1 = fx.head(fx.repo_path());
    fx.git(
        fx.repo_path(),
        &["merge", "-q", "--no-ff", "-m", "m2 merges x1 #4", &x1],
    );
    fx.git(&wt, &["merge", "-q", "--no-ff", "--no-commit", &m1]);
    std::fs::write(wt.join("q"), "q0\n").unwrap();
    std::fs::write(wt.join("r"), "r0\n").unwrap();
    fx.git(&wt, &["add", "q", "r"]);
    fx.git(&wt, &["commit", "-q", "-m", "x2 merges m1 #5"]);
    let x2 = fx.head(&wt);
    let bases = fx.git_out(fx.repo_path(), &["merge-base", "--all", "feat", "main"]);
    assert_eq!(
        bases.lines().count(),
        2,
        "inconclusive: precondition — `git merge-base --all feat main` must print two lines, got {bases:?}"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 2 of 2 entries are not on main".to_string(),
            "  committed absent q".to_string(),
            "  committed absent r".to_string(),
            format!("commits: not classified — merge commit(s) in range: {x2}"),
        ],
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R45 (b) working-tree population
// ═══════════════════════════════════════════════════════════════════════

/// R45 (b)/(c), fifth criterion, first half (S-DEL-18) — an untracked `n.md`
/// byte-identical to `main`'s, mode `100644` on both: *identical* → exit 0,
/// `working-tree: 1 uncommitted entries on main`, worktree and branch gone.
#[test]
fn r45_b_untracked_file_identical_to_main_deletes_with_working_tree_line() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(fx.repo_path(), "n.md", "note\n", "main gains n.md #2");
    std::fs::write(wt.join("n.md"), "note\n").unwrap();

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "landed-by: ancestry",
            "working-tree: 1 uncommitted entries on main",
        ]),
    );
    assert_eq!(out.stdout_lines().len(), 4, "{}", out.dump());
    assert!(!wt.exists());
    assert!(
        fx.git_out(fx.repo_path(), &["branch", "--list", "feat"])
            .is_empty()
    );
}

/// R45 (b), fifth criterion, second half — after `chmod +x` on the worktree
/// copy (`core.filemode` true, precondition asserted) the entry's mode differs
/// from `main`'s: *absent* → exit 1.
#[test]
fn r45_b_untracked_file_with_a_different_mode_is_absent() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(fx.repo_path(), "n.md", "note\n", "main gains n.md #2");
    std::fs::write(wt.join("n.md"), "note\n").unwrap();
    std::fs::set_permissions(wt.join("n.md"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let filemode = fx.git_out(&wt, &["config", "--get", "core.filemode"]);
    assert_eq!(
        filemode, "true",
        "inconclusive: precondition — core.filemode must be true"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 1 entries are not on main",
            "  untracked absent n.md",
        ]),
    );
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), sixth criterion — `f` edited, `git add`ed, edited again: two
/// entries for `f`, one staged and one worktree. With the staged content at
/// `main`'s tip and the worktree content nowhere on `main`: the staged one is
/// on main, the worktree one is not → `1 of 2`, line `worktree absent f`.
#[test]
fn r45_b_staged_and_worktree_entries_for_one_path_are_classified_separately() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "f", "base\n", "base f #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(fx.repo_path(), "f", "staged\n", "main takes f #2");
    std::fs::write(wt.join("f"), "staged\n").unwrap();
    fx.git(&wt, &["add", "f"]);
    std::fs::write(wt.join("f"), "worktree only\n").unwrap();
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 2 entries are not on main",
            "  worktree absent f",
        ]),
    );
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), seventh criterion (S-DEL-24) — a worktree left in a real merge
/// conflict: exit 3 `operational-failure`, nothing modified.
#[test]
fn r45_b_worktree_left_in_a_merge_conflict_is_exit_3_nothing_modified() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "x", "base\n", "base x #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(fx.repo_path(), &["branch", "other", "main"]);
    let other = fx.detached("other-wt", "other");
    fx.commit_file(&other, "x", "other\n", "other edits x #2");
    let other_sha = fx.head(&other);
    fx.commit_file(fx.repo_path(), "x", "main\n", "main edits x #3");
    fx.git(&wt, &["merge", "-q", "--ff-only", "main"]);
    let (ok, ..) = fx.git_try(&wt, &["merge", "--no-edit", &other_sha]);
    assert!(
        !ok,
        "inconclusive: the fixture merge was expected to conflict"
    );
    let st = fx.git_out(&wt, &["status", "--porcelain"]);
    assert!(
        st.contains("UU x"),
        "inconclusive: precondition — expected an unmerged `UU x`, got {st:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b) closed table, `u` row in isolation — an unmerged index entry with
/// NO merge in progress (no `MERGE_HEAD`), built with `update-index
/// --index-info`, so the exit 3 cannot be attributed to the registration
/// state guard: the classification itself must refuse, naming the path.
#[test]
fn r45_b_unmerged_index_entry_alone_is_exit_3_naming_the_path() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "u.txt", "base\n", "base #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    let oid = |c: &str| {
        std::fs::write(fx.aux_path("blob"), c).unwrap();
        fx.git_out(&wt, &["hash-object", "-w", s(&fx.aux_path("blob"))])
    };
    let (b1, b2, b3) = (oid("one\n"), oid("two\n"), oid("three\n"));
    let info = format!("100644 {b1} 1\tu.txt\n100644 {b2} 2\tu.txt\n100644 {b3} 3\tu.txt\n");
    std::fs::write(fx.aux_path("index-info"), info).unwrap();
    let out_ui = fx
        .git_cmd(&wt, &["update-index", "--index-info"])
        .stdin(std::fs::File::open(fx.aux_path("index-info")).unwrap())
        .output()
        .unwrap();
    assert!(out_ui.status.success(), "fixture: update-index failed");
    let st = fx.git_out(&wt, &["status", "--porcelain"]);
    assert!(
        st.contains("UU u.txt"),
        "inconclusive: precondition — expected `UU u.txt`, got {st:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("u.txt"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), `target/x.o` criterion (S-DEL-23 shape) — an ignored file under a
/// COMMITTED `.gitignore` is outside the population: exit 0, no `working-tree:`
/// line, `ignored-removed: target/`.
#[test]
fn r45_b_file_ignored_by_a_committed_gitignore_is_outside_the_population() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join("target")).unwrap();
    std::fs::write(wt.join("target/x.o"), "obj").unwrap();

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&["landed-by: ancestry", "ignored-removed: target/"]),
    );
}

/// R45 (b), global-excludes criterion (S-DEL-33), first form — `.claude/
/// settings.local.json` ignored ONLY by the global excludes file the test
/// installs is an *untracked* entry, classified and named if absent.
#[test]
fn r45_b_file_ignored_only_by_the_global_excludes_file_is_classified_untracked() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join(".claude")).unwrap();
    std::fs::write(wt.join(".claude/settings.local.json"), "{}\n").unwrap();
    fx.assert_not_ignored_by_anything(&wt, ".claude/settings.local.json");
    fx.global_ignore("settings.local.json");
    let (_, why, _) = fx.git_try(
        &wt,
        &[
            "check-ignore",
            "-v",
            "--no-index",
            ".claude/settings.local.json",
        ],
    );
    assert!(
        why.contains("git/ignore"),
        "inconclusive: precondition — check-ignore -v must name the global excludes file, got {why:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 1 entries are not on main",
            "  untracked absent .claude/settings.local.json",
        ]),
    );
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), second form — the same pattern in `<common>/info/exclude`.
#[test]
fn r45_b_file_ignored_only_by_info_exclude_is_classified_untracked() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join(".claude")).unwrap();
    std::fs::write(wt.join(".claude/settings.local.json"), "{}\n").unwrap();
    fx.assert_not_ignored_by_anything(&wt, ".claude/settings.local.json");
    fx.info_exclude("settings.local.json");
    let (_, why, _) = fx.git_try(
        &wt,
        &[
            "check-ignore",
            "-v",
            "--no-index",
            ".claude/settings.local.json",
        ],
    );
    assert!(
        why.contains("info/exclude"),
        "inconclusive: precondition — check-ignore -v must name info/exclude, got {why:?}"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 1 entries are not on main",
            "  untracked absent .claude/settings.local.json",
        ]),
    );
}

/// R45 (b), third form — the pattern in a `.gitignore` committed at `T`:
/// outside the population, so the `untracked absent` line is absent and the
/// run succeeds (the ignored path is removed and named by `ignored-removed:`).
#[test]
fn r45_b_file_ignored_by_a_gitignore_committed_at_the_tip_is_not_named() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "settings.local.json\n",
        "ignore settings #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join(".claude")).unwrap();
    std::fs::write(wt.join(".claude/settings.local.json"), "{}\n").unwrap();
    let expected = format!("ignored-removed: {}", fx.ignored_rows(&wt).join(" "));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("untracked absent"), "{}", out.dump());
    stderr_is(&out, &["landed-by: ancestry".to_string(), expected]);
}

/// R45 (b), `.gitignore`-not-tracked criterion — a `.gitignore` present in
/// `<wt>` but not tracked at `T`, ignoring `n.md`: `n.md` is in the population
/// (untracked) and so is the `.gitignore` itself. Both absent → `2 of 2`.
#[test]
fn r45_b_untracked_gitignore_neither_hides_its_target_nor_itself() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::write(wt.join(".gitignore"), "n.md\n").unwrap();
    std::fs::write(wt.join("n.md"), "note\n").unwrap();
    let st = fx.git_out(&wt, &["status", "--porcelain", "--ignored"]);
    assert!(
        st.contains("!! n.md"),
        "inconclusive: precondition — n.md must be ignored by the untracked .gitignore, got {st:?}"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 2 of 2 entries are not on main",
            "  untracked absent .gitignore",
            "  untracked absent n.md",
        ]),
    );
}

/// Shared fixture for the `notes/` directory criteria: `main` holds
/// `notes/a.md`; the worktree holds `notes/a.md` (byte-identical) and
/// `notes/deep/b.md` (absent from `main`).
fn notes_fixture(fx: &Fx) -> PathBuf {
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(
        fx.repo_path(),
        "notes/a.md",
        "a\n",
        "main gains notes/a.md #2",
    );
    std::fs::create_dir_all(wt.join("notes/deep")).unwrap();
    std::fs::write(wt.join("notes/a.md"), "a\n").unwrap();
    std::fs::write(wt.join("notes/deep/b.md"), "b\n").unwrap();
    wt
}

fn assert_one_collapsed_notes_row(fx: &Fx, wt: &Path) {
    let rows = fx.ignored_rows(wt);
    assert_eq!(
        rows,
        vec!["notes/".to_string()],
        "inconclusive: precondition — git must print exactly one `! notes/` row"
    );
}

/// R45 (b), notes criterion (S-DEL-39), first form — a directory hidden by
/// `info/exclude`: git collapses it to ONE `! notes/` row, but the directory is
/// never an entry: the tool expands it, so `notes/deep/b.md` is named, and
/// neither `notes/a.md` (identical) nor `notes/` has a line. `1 of 2`.
#[test]
fn r45_b_directory_hidden_by_info_exclude_is_expanded_and_its_files_classified() {
    let fx = Fx::new();
    fx.info_exclude("notes/");
    let wt = notes_fixture(&fx);
    assert_one_collapsed_notes_row(&fx, &wt);
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 2 entries are not on main",
            "  untracked absent notes/deep/b.md",
        ]),
    );
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
    assert!(wt.join("notes/deep/b.md").exists());
}

/// R45 (b), notes criterion, second form — the same directory hidden by a
/// `.gitignore` committed at `T`: one collapsed entry OUTSIDE the population;
/// exit 0 with `ignored-removed: notes/`.
#[test]
fn r45_b_directory_hidden_by_a_committed_gitignore_is_one_outside_entry() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), ".gitignore", "notes/\n", "ignore notes #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join("notes/deep")).unwrap();
    std::fs::write(wt.join("notes/a.md"), "a\n").unwrap();
    std::fs::write(wt.join("notes/deep/b.md"), "b\n").unwrap();
    assert_one_collapsed_notes_row(&fx, &wt);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&["landed-by: ancestry", "ignored-removed: notes/"]),
    );
}

/// R45 (b), notes criterion, third form — `deep/` at mode `000`: the tool's
/// own walk cannot open it → exit 3 naming `notes/deep`; nothing removed.
#[test]
fn r45_b_unopenable_directory_inside_a_hidden_directory_is_exit_3() {
    assert_not_root();
    let fx = Fx::new();
    fx.info_exclude("notes/");
    let wt = notes_fixture(&fx);
    let _restore = RestoreMode::chmod(&wt.join("notes/deep"), 0o755, 0o000);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("notes/deep"), "{}", out.dump());
    assert!(wt.exists() && wt.join("notes/a.md").exists());
}

/// R45 (b), intent-to-add row (S-DEL-30) — `git add -N ita.txt` is a shape the
/// table names as an inability to evaluate: exit 3, message contains
/// `ita.txt` and `intent-to-add`, nothing modified.
#[test]
fn r45_b_intent_to_add_entry_is_exit_3_naming_path_and_shape() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::write(wt.join("ita.txt"), "x\n").unwrap();
    fx.git(&wt, &["add", "-N", "ita.txt"]);
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("ita.txt"), "{}", out.dump());
    assert!(out.stderr.contains("intent-to-add"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), unopenable-directory row (S-DEL-31, first half) — an untracked
/// `notes/` at mode `000` holding `lesson.md`: `git status` exits 0 and prints
/// no `notes/` line (precondition), the library silently skips it, and the
/// tool's own walk must refuse: exit 3 naming `notes`; the directory and its
/// file survive. (The seeded removal of the walk is routed back.)
#[test]
fn r45_b_untracked_unopenable_directory_is_exit_3_and_survives() {
    assert_not_root();
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join("notes")).unwrap();
    std::fs::write(wt.join("notes/lesson.md"), "lesson\n").unwrap();
    let restore = RestoreMode::chmod(&wt.join("notes"), 0o755, 0o000);
    let (ok, stdout, _) = fx.git_try(&wt, &["status", "--porcelain"]);
    assert!(
        ok && !stdout.contains("notes"),
        "inconclusive: precondition — `git status --porcelain` must exit 0 and print no notes/ line, got {stdout:?}"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("notes"), "{}", out.dump());
    drop(restore);
    assert!(wt.exists(), "worktree must survive");
    assert_eq!(
        std::fs::read_to_string(wt.join("notes/lesson.md")).unwrap(),
        "lesson\n"
    );
}

/// R45 (b), unreadable-entry row (S-DEL-31, second half) — an untracked file
/// `locked.txt` at mode `000`: exit 3, message contains `locked.txt`, nothing
/// modified.
#[test]
fn r45_b_untracked_unreadable_file_is_exit_3_naming_it() {
    assert_not_root();
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::write(wt.join("locked.txt"), "x\n").unwrap();
    let restore = RestoreMode::chmod(&wt.join("locked.txt"), 0o644, 0o000);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("locked.txt"), "{}", out.dump());
    drop(restore);
    assert!(wt.join("locked.txt").exists());
    assert!(
        fx.git_out(fx.repo_path(), &["branch", "--list", "feat"])
            .contains("feat")
    );
}

/// R45 (b), `assume-unchanged` row (S-DEL-32) — a tracked file with the bit
/// set and its on-disk bytes changed is hidden from `git status`
/// (precondition): exit 3 naming the path and the bit; nothing modified.
#[test]
fn r45_b_assume_unchanged_index_bit_is_exit_3_naming_path_and_bit() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "au.txt", "orig\n", "tracked au #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(&wt, &["update-index", "--assume-unchanged", "au.txt"]);
    std::fs::write(wt.join("au.txt"), "changed on disk\n").unwrap();
    let st = fx.git_out(&wt, &["status", "--porcelain"]);
    assert!(
        !st.contains("au.txt"),
        "inconclusive: precondition — status must print no line for au.txt, got {st:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("au.txt"), "{}", out.dump());
    assert!(out.stderr.contains("assume-unchanged"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), `skip-worktree` row (S-DEL-32) — same with `--skip-worktree`.
#[test]
fn r45_b_skip_worktree_index_bit_is_exit_3_naming_path_and_bit() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "au.txt", "orig\n", "tracked au #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(&wt, &["update-index", "--skip-worktree", "au.txt"]);
    std::fs::write(wt.join("au.txt"), "changed on disk\n").unwrap();
    let st = fx.git_out(&wt, &["status", "--porcelain"]);
    assert!(
        !st.contains("au.txt"),
        "inconclusive: precondition — status must print no line for au.txt, got {st:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("au.txt"), "{}", out.dump());
    assert!(out.stderr.contains("skip-worktree"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), gitlink row, first half (S-DEL-34) — an untracked nested
/// repository `inner/`: exit 3 naming `inner`; nothing modified.
#[test]
fn r45_b_untracked_nested_repository_is_exit_3_naming_it() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    let inner = wt.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    fx.git(&inner, &["init", "-q", "-b", "main"]);
    std::fs::write(inner.join("file.txt"), "x\n").unwrap();
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("inner"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R45 (b), gitlink row, second half (S-DEL-34) — a committed submodule whose
/// working tree is modified (a gitlink row in status): exit 3.
#[test]
fn r45_b_modified_committed_submodule_is_exit_3() {
    let fx = Fx::new();
    let subsrc = fx.aux_path("subsrc");
    std::fs::create_dir_all(&subsrc).unwrap();
    fx.git(&subsrc, &["init", "-q", "-b", "main"]);
    fx.commit_file(&subsrc, "s.txt", "s\n", "sub init");
    fx.git(
        fx.repo_path(),
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            s(&subsrc),
            "sub",
        ],
    );
    fx.git(fx.repo_path(), &["commit", "-q", "-m", "add submodule #2"]);
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.git(
        &wt,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "update",
            "-q",
            "--init",
        ],
    );
    fx.commit_empty(&wt.join("sub"), "sub moves");
    let st = fx.git_out(&wt, &["status", "--porcelain"]);
    assert!(
        st.contains("sub"),
        "inconclusive: precondition — status must show the modified gitlink, got {st:?}"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("sub"), "{}", out.dump());
    assert_no_success_lines(&out);
}

/// R45 (b)/(c), symlink criterion, first half — an untracked symlink `link` →
/// `f`, with `main` holding `link` as a symlink to `f`: *identical*.
#[test]
fn r45_b_untracked_symlink_matching_a_symlink_on_main_is_identical() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::os::unix::fs::symlink("f", fx.repo_path().join("link")).unwrap();
    fx.git(fx.repo_path(), &["add", "link"]);
    fx.git(
        fx.repo_path(),
        &["commit", "-q", "-m", "main gains link #2"],
    );
    std::os::unix::fs::symlink("f", wt.join("link")).unwrap();

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "landed-by: ancestry",
            "working-tree: 1 uncommitted entries on main",
        ]),
    );
}

/// R45 (b)/(c), symlink criterion, second half — `main` holds `link` as a
/// REGULAR file containing `f` (same blob, different mode): *absent*.
#[test]
fn r45_b_untracked_symlink_against_a_regular_file_on_main_is_absent() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(fx.repo_path(), "link", "f", "main holds link as a file #2");
    std::os::unix::fs::symlink("f", wt.join("link")).unwrap();

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 1 entries are not on main",
            "  untracked absent link",
        ]),
    );
}

/// Shared fixture for the clean-filter criteria (S-DEL-35): a committed
/// `.gitattributes` declaring `*.txt filter=strip` and a repository config
/// whose `clean` driver touches a marker and strips a `STRIP` line. `main`
/// holds `t.txt` = `keep\n`, committed BEFORE the driver is configured. The
/// marker is asserted absent before the run. No `git status`/`add` is run in
/// the fixture after the driver is configured (they would run it).
fn filter_fixture(fx: &Fx) -> (PathBuf, PathBuf) {
    fx.commit_file(
        fx.repo_path(),
        ".gitattributes",
        "*.txt filter=strip\n",
        "attributes #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(fx.repo_path(), "t.txt", "keep\n", "main gains t.txt #2");
    let marker = fx.aux_path("filter-ran");
    let cmd = format!("touch '{}' && sed '/^STRIP$/d'", marker.display());
    fx.git(fx.repo_path(), &["config", "filter.strip.clean", &cmd]);
    assert!(
        !marker.exists(),
        "inconclusive: the clean driver already ran during fixture construction"
    );
    (wt, marker)
}

/// R45 (b), filter criterion, first half — untracked `t.txt` whose on-disk
/// bytes equal `main`'s blob is *identical*, and the driver never ran.
#[test]
fn r45_b_clean_filter_never_runs_and_identical_bytes_are_identical() {
    let fx = Fx::new();
    let (wt, marker) = filter_fixture(&fx);
    std::fs::write(wt.join("t.txt"), "keep\n").unwrap();

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "landed-by: ancestry",
            "working-tree: 1 uncommitted entries on main",
        ]),
    );
    assert!(
        !marker.exists(),
        "the clean filter driver ran: marker present"
    );
}

/// R45 (b), filter criterion, second half + positive control — on-disk bytes
/// that differ from `main`'s blob only by the line the driver would strip are
/// *absent* (keyed on raw bytes), the marker is absent after the run, and
/// `git add t.txt` afterwards DOES create the marker (the control: the driver
/// works, so its absence proves the tool never ran it).
#[test]
fn r45_b_clean_filter_is_not_applied_so_a_strippable_difference_is_absent() {
    let fx = Fx::new();
    let (wt, marker) = filter_fixture(&fx);
    std::fs::write(wt.join("t.txt"), "keep\nSTRIP\n").unwrap();

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 1 entries are not on main",
            "  untracked absent t.txt",
        ]),
    );
    assert!(
        !marker.exists(),
        "the clean filter driver ran: marker present"
    );
    fx.git(&wt, &["add", "t.txt"]);
    assert!(
        marker.exists(),
        "positive control failed: `git add` did not run the clean driver, so the marker proves nothing"
    );
}

/// R45 last criterion, first grep — `Command::new("git")` returns no match in
/// `libs/merge-core` outside `#[cfg(test)]` code, over every module including
/// the new classifier. The scan's positive control is the in-test hits.
#[test]
fn r45_no_git_subprocess_outside_cfg_test_in_merge_core() {
    let (outside, anywhere) = scan_merge_core("Command::new(\"git\")");
    assert!(
        anywhere > 0,
        "inconclusive: the scan found no `Command::new(\"git\")` anywhere — the scanner is broken"
    );
    assert!(
        outside.is_empty(),
        "R10/R45: git subprocess outside cfg(test): {outside:#?}"
    );
}

/// R45 last criterion, second grep — `blob_path` returns no match outside
/// `#[cfg(test)]` code (the library call that writes into the object store).
/// Probably green today; kept as the guard over the new module. Positive
/// control: the same scanner finds `git2` on production lines.
#[test]
fn r45_no_blob_path_outside_cfg_test_in_merge_core() {
    let (git2_outside, _) = scan_merge_core("git2");
    assert!(
        !git2_outside.is_empty(),
        "inconclusive: the scan found no production `git2` line — the scanner is broken"
    );
    let (outside, _) = scan_merge_core("blob_path");
    assert!(
        outside.is_empty(),
        "R45: `blob_path` (writes an object) outside cfg(test): {outside:#?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// R46 — the report
// ═══════════════════════════════════════════════════════════════════════

/// R46 criterion 1 (S-DEL-2) — landed branch (ancestry), `<wt>` holding
/// untracked `a.md` (absent) and `b.md` (identical to `main`'s): exit 1
/// `branch-not-landed`; stderr is EXACTLY two lines; nothing modified.
#[test]
fn r46_untracked_absent_entry_is_the_whole_report_when_the_rest_is_on_main() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(fx.repo_path(), "b.md", "b\n", "main gains b.md #2");
    std::fs::write(wt.join("a.md"), "a\n").unwrap();
    std::fs::write(wt.join("b.md"), "b\n").unwrap();
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "branch-not-landed: feat: 1 of 2 entries are not on main",
            "  untracked absent a.md",
        ]),
    );
    assert_eq!(out.stdout, "");
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
    assert!(wt.join("a.md").exists());
}

/// R46 criterion 2 (S-DEL-22) — one branch commit changing `x.py` (not on
/// `main`) plus untracked `c.md` (absent): exit 1; `2 of 2`; committed entry
/// first, then the working-tree entry; then the `commits:` block; stdout empty.
#[test]
fn r46_every_entry_in_one_report_committed_first_then_working_tree_with_commits_block() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, "x.py", "x = 1\n", "feat: x #2");
    let tip = fx.head(&wt);
    std::fs::write(wt.join("c.md"), "c\n").unwrap();
    fx.commit_file(fx.repo_path(), "unrelated", "u\n", "main moves #3");

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 2 of 2 entries are not on main".to_string(),
            "  committed absent x.py".to_string(),
            "  untracked absent c.md".to_string(),
            "commits: 1 of 1 commits in main..feat are not on main".to_string(),
            format!("  unlanded {tip}"),
        ],
    );
    assert_eq!(out.stdout, "", "{}", out.dump());
}

/// R46 criterion 3 (S-DEL-23) — a landed branch whose worktree holds only
/// ignored `target/` and `out/` under a committed `.gitignore`: exit 0;
/// `landed-by: ancestry` and `ignored-removed:` listing each `!` row AS GIT
/// PRINTS THEM; no `working-tree:` line.
///
/// SPEC CONTRADICTION (reported): the criterion's literal text is
/// `ignored-removed: target/ plugin/` while the requirement says the rows are
/// listed "as git prints it" — which for this fixture is git's sorted order.
/// This test keys on the requirement's rule (git's own order, read from the
/// same command before the run), not on the example's literal order.
#[test]
fn r46_ignored_removed_lists_the_bang_rows_in_git_order_and_no_working_tree_line() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\nout/\n",
        "ignore build output #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::create_dir_all(wt.join("target")).unwrap();
    std::fs::create_dir_all(wt.join("out")).unwrap();
    std::fs::write(wt.join("target/x"), "x").unwrap();
    std::fs::write(wt.join("out/y"), "y").unwrap();
    let rows = fx.ignored_rows(&wt);
    assert_eq!(
        rows.len(),
        2,
        "inconclusive: expected two `!` rows, got {rows:?}"
    );
    let expected = format!("ignored-removed: {}", rows.join(" "));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(&out, &["landed-by: ancestry".to_string(), expected]);
}

/// R46 criterion 4 — landed branch, clean worktree, no ignored content:
/// stderr is exactly `landed-by: ancestry`.
#[test]
fn r46_clean_landed_branch_stderr_is_exactly_landed_by_ancestry() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, "a.txt", "a\n", "feat: a #2");
    let land = fx.run(&[
        "merge",
        "land",
        "--repo",
        s(fx.repo_path()),
        "--branch",
        "feat",
        "--as-is",
    ]);
    assert_eq!(land.code, 0, "{}", land.dump());

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(out.stderr, "landed-by: ancestry\n", "{}", out.dump());
}

/// R46 criterion 5 — an untracked, absent file whose path contains a space and
/// a non-ASCII byte: the per-entry line's `<path>` byte-equals the path field
/// of the matching `git status --porcelain` line (quoted as git quotes it).
#[test]
fn r46_path_with_space_and_non_ascii_byte_is_rendered_as_git_status_renders_it() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::write(wt.join("a b \u{e9}.md"), "x\n").unwrap();
    let porcelain = fx.git_out(&wt, &["status", "--porcelain"]);
    let path_field = porcelain
        .strip_prefix("?? ")
        .unwrap_or_default()
        .to_string();
    assert!(
        path_field.starts_with('"'),
        "inconclusive: precondition — git must quote this path, got {porcelain:?}"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 1 of 1 entries are not on main".to_string(),
            format!("  untracked absent {path_field}"),
        ],
    );
}

/// R46 criterion 6 — across exit-1, exit-2 and exit-3 outcomes of BOTH verbs,
/// stderr carries no `ignored-removed:`, `working-tree:` or `landed-by:` line.
/// Five refusals, each built in its own fixture; the same helper is applied to
/// every refusal test above.
#[test]
fn r46_no_refusal_of_either_verb_carries_a_success_only_line() {
    // exit 1, delete-branch
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    std::fs::write(wt.join("a.md"), "a\n").unwrap();
    let o = fx.delete_branch("feat");
    assert_eq!(o.code, 1, "{}", o.dump());
    assert_no_success_lines(&o);
    // exit 2, delete-branch
    let o = fx.delete_branch("nope");
    assert_eq!(o.code, 2, "{}", o.dump());
    assert_no_success_lines(&o);
    // exit 3, delete-branch
    std::fs::remove_file(wt.join("a.md")).unwrap();
    std::fs::write(wt.join("ita.txt"), "x\n").unwrap();
    fx.git(&wt, &["add", "-N", "ita.txt"]);
    let o = fx.delete_branch("feat");
    assert_eq!(o.code, 3, "{}", o.dump());
    assert_no_success_lines(&o);
    // exit 1 and exit 2, delete-worktree
    let fx2 = Fx::new();
    let d = fx2.detached("det", "main");
    std::fs::write(d.join("lesson.md"), "l\n").unwrap();
    let o = fx2.delete_worktree(&d);
    assert_eq!(o.code, 1, "{}", o.dump());
    assert!(
        o.first_line().starts_with("worktree-not-landed:"),
        "{}",
        o.dump()
    );
    assert_no_success_lines(&o);
    let o = fx2.delete_worktree(fx2.repo_path());
    assert_eq!(o.code, 2, "{}", o.dump());
    assert!(
        o.first_line().starts_with("worktree-not-found:"),
        "{}",
        o.dump()
    );
    assert_no_success_lines(&o);
}

// ═══════════════════════════════════════════════════════════════════════
// R47 — delete-worktree
// ═══════════════════════════════════════════════════════════════════════

/// R47 criterion 1 — `delete-worktree --help` exits 0 and lists `--repo` and
/// `--worktree` and no other option. (This also anchors the "omit an option"
/// tests below: an unknown subcommand would exit 2 for the wrong reason.)
#[test]
fn r47_help_lists_repo_and_worktree_and_no_other_option() {
    let fx = Fx::new();
    let out = fx.run(&["merge", "delete-worktree", "--help"]);
    assert_eq!(out.code, 0, "{}", out.dump());
    // The options are the long flags that start an option line of the help
    // (`  --repo <REPO>`, `  -h, --help`); prose mentioning another verb's
    // flags is not an option of this one.
    let options: BTreeSet<String> = out
        .stdout
        .lines()
        .filter(|l| l.trim_start().starts_with('-'))
        .flat_map(|l| l.split_whitespace())
        .map(|t| t.trim_end_matches(',').to_string())
        .filter(|t| t.starts_with("--"))
        .collect();
    let expected: BTreeSet<String> = ["--repo", "--worktree", "--help"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(
        options, expected,
        "R47: exactly --repo and --worktree (plus the parser's --help)\n{}",
        out.stdout
    );
}

/// R1 (revision 5) — `puck merge --help` lists exactly three subcommands,
/// `land`, `delete-branch` and `delete-worktree`.
#[test]
fn r1_top_level_help_lists_delete_worktree() {
    let fx = Fx::new();
    let out = fx.run(&["merge", "--help"]);
    assert_eq!(out.code, 0, "{}", out.dump());
    for sub in ["land", "delete-branch", "delete-worktree"] {
        assert!(out.stdout.contains(sub), "missing {sub}: {}", out.stdout);
    }
}

/// R47 criterion 1, omission half — `--worktree` omitted exits 2 and modifies
/// nothing; the parser's text names the missing option. Anchored by the help
/// test above (the subcommand exists).
#[test]
fn r47_omitting_worktree_exits_2_and_modifies_nothing() {
    let fx = Fx::new();
    let anchor = fx.run(&["merge", "delete-worktree", "--help"]);
    assert_eq!(
        anchor.code,
        0,
        "anchor: subcommand must exist\n{}",
        anchor.dump()
    );
    let before = snap(&fx, None, None);
    let out = fx.run(&["merge", "delete-worktree", "--repo", s(fx.repo_path())]);
    assert_eq!(out.code, 2, "{}", out.dump());
    assert!(out.stderr.contains("--worktree"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, None));
}

/// R47 criterion 1, omission half — `--repo` omitted exits 2 and modifies
/// nothing (R4: no default to the current directory).
#[test]
fn r47_omitting_repo_exits_2_and_modifies_nothing() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let anchor = fx.run(&["merge", "delete-worktree", "--help"]);
    assert_eq!(
        anchor.code,
        0,
        "anchor: subcommand must exist\n{}",
        anchor.dump()
    );
    let before = snap(&fx, None, Some(&wt));
    let out = fx.run(&["merge", "delete-worktree", "--worktree", s(&wt)]);
    assert_eq!(out.code, 2, "{}", out.dump());
    assert!(out.stderr.contains("--repo"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R47 criterion 2 (S-DWT-1) — a detached worktree at an ancestor of `main`,
/// clean: exit 0; stdout is EXACTLY `worktree:`, `tip:`, `recover:`; the
/// worktree no longer listed; `<wt>` and `<reg>` gone; `refs/heads/`
/// byte-identical; stderr exactly `landed-by: ancestry`.
#[test]
fn r47_detached_worktree_at_an_ancestor_of_main_is_removed_with_three_stdout_lines() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "a.txt", "a\n", "main moves #2");
    let wt = fx.detached("det", "main~1");
    let rec = fx.recorded(&wt);
    let reg = fx.reg_dir(&wt);
    let tip = fx.head(&wt);
    let heads_before = fx.git_out(fx.repo_path(), &["for-each-ref", "refs/heads/"]);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        out.stdout_lines()
            .iter()
            .take(2)
            .cloned()
            .collect::<Vec<_>>(),
        vec![format!("worktree: removed {rec}"), format!("tip: {tip}")],
        "{}",
        out.dump()
    );
    assert_eq!(out.stdout_lines().len(), 3, "{}", out.dump());
    let recover = out.stdout_lines().get(2).cloned().unwrap_or_default();
    assert!(
        recover.starts_with("recover: git -C ")
            && recover.ends_with(&format!(" worktree add --detach {rec} {tip}")),
        "{}",
        out.dump()
    );
    assert_eq!(out.stderr, "landed-by: ancestry\n", "{}", out.dump());
    assert!(!wt.exists(), "worktree directory must be gone");
    assert!(!reg.exists(), "registration directory must be gone");
    assert!(
        !fx.git_out(fx.repo_path(), &["worktree", "list"])
            .contains("det")
    );
    assert_eq!(
        heads_before,
        fx.git_out(fx.repo_path(), &["for-each-ref", "refs/heads/"])
    );
}

/// R47 criterion 3 (S-DWT-2) — a detached worktree at a commit not on `main`
/// whose one changed file is byte-identical at `main`'s tip (a squash landed by
/// hand): exit 0, stderr `landed-by: content 1`, and running the printed
/// `recover:` at once recreates a detached worktree whose HEAD equals `tip:`.
#[test]
fn r47_detached_at_a_commit_whose_file_main_holds_deletes_and_recover_recreates_it() {
    let fx = Fx::new();
    fx.git(fx.repo_path(), &["branch", "tmp", "main"]);
    let tmp = fx.wt("tmp-wt");
    fx.git(fx.repo_path(), &["worktree", "add", "-q", s(&tmp), "tmp"]);
    fx.commit_file(&tmp, "s.txt", "squashed\n", "work #2");
    let c = fx.head(&tmp);
    fx.git(fx.repo_path(), &["worktree", "remove", "--force", s(&tmp)]);
    let wt = fx.detached("det", &c);
    fx.git(fx.repo_path(), &["branch", "-D", "tmp"]);
    fx.commit_files(
        fx.repo_path(),
        &[("s.txt", "squashed\n"), ("more.txt", "m\n")],
        "squash by hand #3",
    );
    let rec = fx.recorded(&wt);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(out.stderr, "landed-by: content 1\n", "{}", out.dump());
    assert!(!wt.exists());
    let lines = out.stdout_lines();
    assert_eq!(lines.len(), 3, "{}", out.dump());
    assert_eq!(
        lines.first().map(String::as_str),
        Some(format!("worktree: removed {rec}").as_str())
    );
    let tip = lines[1].strip_prefix("tip: ").unwrap().to_string();
    assert_eq!(tip, c);
    let recover = lines[2].strip_prefix("recover: ").unwrap().to_string();
    let status = StdCommand::new("sh")
        .arg("-c")
        .arg(&recover)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("HOME", fx.home.path())
        .env("XDG_CONFIG_HOME", fx.home.path())
        .status()
        .unwrap();
    assert!(
        status.success(),
        "the printed recover: command failed: {recover}"
    );
    assert_eq!(
        fx.head(&wt),
        tip,
        "recover: must recreate a detached tree at tip:"
    );
}

/// R47 criterion 4 (S-DWT-3) — a detached worktree at a commit whose one
/// changed file is absent from `main`: exit 1 `worktree-not-landed`; first line
/// `worktree-not-landed: <abs-path>: 1 of 1 entries are not on main`;
/// `committed absent <path>`; a `commits:` block; nothing modified. (The
/// `commits:` line's `main..<name>` text is unspecified for a branchless tip —
/// reported as a spec gap — so only its stable prefix/suffix is asserted.)
#[test]
fn r47_detached_at_a_commit_whose_file_is_absent_from_main_refuses() {
    let fx = Fx::new();
    fx.git(fx.repo_path(), &["branch", "tmp", "main"]);
    let tmp = fx.wt("tmp-wt");
    fx.git(fx.repo_path(), &["worktree", "add", "-q", s(&tmp), "tmp"]);
    fx.commit_file(&tmp, "only-here.txt", "x\n", "work #2");
    let c = fx.head(&tmp);
    fx.git(fx.repo_path(), &["worktree", "remove", "--force", s(&tmp)]);
    let wt = fx.detached("det", &c);
    fx.git(fx.repo_path(), &["branch", "-D", "tmp"]);
    fx.commit_file(fx.repo_path(), "unrelated", "u\n", "main moves #3");
    let rec = fx.recorded(&wt);
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    let lines = out.stderr_lines();
    assert_eq!(
        lines.first().map(String::as_str),
        Some(format!("worktree-not-landed: {rec}: 1 of 1 entries are not on main").as_str()),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines.get(1).map(String::as_str),
        Some("  committed absent only-here.txt")
    );
    let commits = lines.get(2).cloned().unwrap_or_default();
    assert!(
        commits.starts_with("commits: 1 of 1 commits in main..")
            && commits.ends_with(" are not on main"),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines.get(3).cloned(),
        Some(format!("  unlanded {c}")),
        "{}",
        out.dump()
    );
    assert_eq!(lines.len(), 4, "{}", out.dump());
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, None, Some(&wt)));
}

/// R47 criterion 5 (S-DWT-4) — a detached worktree whose tip is on `main`,
/// holding untracked `lesson.md` absent from `main`: exit 1
/// `worktree-not-landed`; `untracked absent lesson.md`; the file survives.
#[test]
fn r47_detached_worktree_with_an_untracked_absent_file_refuses_and_keeps_it() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::write(wt.join("lesson.md"), "lesson\n").unwrap();
    let rec = fx.recorded(&wt);
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            format!("worktree-not-landed: {rec}: 1 of 1 entries are not on main"),
            "  untracked absent lesson.md".to_string(),
        ],
    );
    assert_eq!(out.stdout, "");
    assert!(wt.join("lesson.md").exists());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
}

/// R47 criterion 6 (S-DWT-5) — a worktree with a branch checked out: exit 1
/// `worktree-has-branch`; the message contains the branch's short name and
/// `delete-branch`; the worktree list and branch list are unchanged.
#[test]
fn r47_worktree_with_a_branch_checked_out_is_worktree_has_branch() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    let before = snap(&fx, Some("feat"), Some(&wt));
    let branches = fx.git_out(fx.repo_path(), &["branch", "--list"]);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-has-branch:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("feat"), "{}", out.dump());
    assert!(out.stderr.contains("delete-branch"), "{}", out.dump());
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
    assert_eq!(branches, fx.git_out(fx.repo_path(), &["branch", "--list"]));
}

/// R47 criterion 7, first form (S-DWT-6) — `--worktree <repo>` (the primary,
/// which has no registration): exit 2 `worktree-not-found`.
#[test]
fn r47_the_primary_checkout_is_worktree_not_found() {
    let fx = Fx::new();
    let before = snap(&fx, None, None);
    let out = fx.delete_worktree(fx.repo_path());
    assert_eq!(out.code, 2, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-not-found:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, snap(&fx, None, None));
}

/// R47 criterion 7, second form (S-DWT-7) — `--worktree <link>` where `<link>`
/// is a symlink to `<wt>` proceeds as `--worktree <wt>` does, and stdout names
/// `<wt>`'s recorded path.
#[test]
fn r47_a_symlink_to_the_worktree_resolves_to_its_registration() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let rec = fx.recorded(&wt);
    let link = fx.aux_path("link-to-wt");
    std::os::unix::fs::symlink(&wt, &link).unwrap();

    let out = fx.delete_worktree(&link);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        out.stdout_lines().first().cloned(),
        Some(format!("worktree: removed {rec}")),
        "{}",
        out.dump()
    );
    assert!(!wt.exists());
}

/// R47 criterion 7, third form (S-DWT-6) — `--worktree <wt>/sub`, a directory
/// inside the worktree: exit 2 `worktree-not-found`; nothing modified.
#[test]
fn r47_a_directory_inside_a_worktree_is_worktree_not_found() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt.join("sub"));
    assert_eq!(out.code, 2, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-not-found:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R47 criterion 8 (S-DWT-6) — a registration whose directory was removed by
/// hand: exit 2 `worktree-not-found`; the message names `worktree prune`; the
/// registration is untouched.
#[test]
fn r47_registration_whose_directory_is_gone_names_worktree_prune() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let reg = fx.reg_dir(&wt);
    std::fs::remove_dir_all(&wt).unwrap();

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 2, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-not-found:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("worktree prune"), "{}", out.dump());
    assert!(reg.exists(), "the registration must be untouched");
}

/// R47 criterion 9 (S-DWT-8) — a detached worktree holding a readable `locked`
/// file: exit 3 `worktree-locked` (`operational-failure` until `#4346`);
/// nothing modified.
#[test]
fn r47_a_readable_lock_file_is_exit_3_operational_failure() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::write(fx.reg_dir(&wt).join("locked"), "held by another hand\n").unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-locked:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R37 (`#4346`) — an EMPTY `locked`, which is what `git worktree lock <wt>`
/// writes with no reason: a lock, so exit 3 `worktree-locked`, nothing modified.
/// Catches an empty file read as unreadable (`worktree-lock-unreadable`) or as
/// no lock at all (the worktree removed).
#[test]
fn r37_an_empty_lock_file_is_exit_3_worktree_locked() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::write(fx.reg_dir(&wt).join("locked"), "").unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-locked:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R37 (`#4346`) — a LINK at `locked` to a regular file is unreadable, not a
/// lock: the open is `O_NOFOLLOW`, so it fails with `ELOOP`. Exit 3
/// `worktree-lock-unreadable`, nothing modified. Catches a read that follows the
/// link and reports the target's bytes as a held lock (`worktree-locked`).
#[test]
fn r37_a_link_at_locked_to_a_regular_file_is_exit_3_lock_unreadable() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let reg = fx.reg_dir(&wt);
    // The target lives OUTSIDE the registration: an extra file inside it is a
    // different refusal (the registration's population is closed).
    let target = wt.parent().unwrap().join("lock-target");
    std::fs::write(&target, "held by another hand\n").unwrap();
    std::os::unix::fs::symlink(&target, reg.join("locked")).unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-lock-unreadable:"),
        "{}",
        out.dump()
    );
    // `lock_git_cannot_read` is false for a link to a regular file (git reads it
    // as a lock), so the recovery names no `rm -r` and says to inspect.
    assert_inspect_not_rm(&out);
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R37 recovery text (`lock_recovery`): `rm -r` appears only where git cannot
/// read the entry; otherwise the text says `inspect` and holds no `rm -r`.
fn assert_inspect_not_rm(out: &Out) {
    assert!(out.stderr.contains("inspect"), "{}", out.dump());
    assert!(
        !out.stderr.contains("rm -r"),
        "a lock git reads as a lock must not be offered for `rm -r`\n{}",
        out.dump()
    );
}

/// R37 (`#4346`) — a regular `locked` of 4097 bytes is over the 4096-byte cap:
/// unreadable, exit 3 `worktree-lock-unreadable`, nothing modified. Git reads
/// such a file as a lock, so the recovery text says `inspect` and offers no
/// `rm -r`. Catches a regular over-size lock printed with `rm -r` (deleting a
/// lock git honours) and one read as a held lock (`worktree-locked`).
#[test]
fn r37_a_lock_file_of_4097_bytes_is_unreadable_and_not_offered_for_rm() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::write(fx.reg_dir(&wt).join("locked"), vec![b'x'; 4097]).unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-lock-unreadable:"),
        "{}",
        out.dump()
    );
    assert_inspect_not_rm(&out);
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R37 (`#4346`) — the other side of the cap: a regular `locked` of exactly 4096
/// bytes is present, a held lock: exit 3 `worktree-locked`, nothing modified.
/// Catches a cap off by one (`>=` for `>`).
#[test]
fn r37_a_lock_file_of_exactly_4096_bytes_is_a_held_lock() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::write(fx.reg_dir(&wt).join("locked"), vec![b'x'; 4096]).unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-locked:"),
        "{}",
        out.dump()
    );
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists());
}

/// R47 criterion 10, rebase half (S-DWT-10) — a worktree mid-`rebase` (HEAD
/// detached, `git worktree list` names the branch — precondition): exit 1
/// `worktree-has-branch` naming the branch taken from `rebase-merge/head-name`;
/// nothing modified.
#[test]
fn r47_mid_rebase_worktree_is_worktree_has_branch_naming_the_rebased_branch() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "x", "base\n", "base x #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, "x", "feat\n", "feat edits x #2");
    fx.commit_file(fx.repo_path(), "x", "main\n", "main edits x #3");
    let (ok, ..) = fx.git_try(&wt, &["rebase", "main"]);
    assert!(
        !ok,
        "inconclusive: the fixture rebase was expected to stop on a conflict"
    );
    let (sym_ok, ..) = fx.git_try(&wt, &["symbolic-ref", "HEAD"]);
    // Measured on git 2.54.0: neither `worktree list` (plain `detached`) nor
    // `branch --list` (no `+` marker) names the branch mid-rebase — the spec's
    // "`git worktree list` names the branch" precondition is inaccurate for
    // this git. The attribution the requirement actually keys on is the
    // registration's `rebase-merge/head-name`, which is asserted instead.
    let head_name =
        std::fs::read_to_string(fx.reg_dir(&wt).join("rebase-merge/head-name")).unwrap_or_default();
    assert!(
        !sym_ok && head_name.trim() == "refs/heads/feat",
        "inconclusive: precondition — HEAD must be detached with rebase-merge/head-name = refs/heads/feat, got {head_name:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-has-branch:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("feat"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// The names `<reg>` may hold under R47's allow-list (the `logs/` and `refs/`
/// directories qualified separately).
const REG_ALLOW: &[&str] = &[
    "HEAD",
    "ORIG_HEAD",
    "FETCH_HEAD",
    "COMMIT_EDITMSG",
    "index",
    "commondir",
    "gitdir",
    "locked",
    "config.worktree",
    "logs",
    "refs",
    "CLAUDE_BASE",
    "MERGE_RR",
    "AUTO_MERGE",
    "REBASE_HEAD",
];

/// Asserts the exit-3 allow-list refusal for `wt`: exit 3, and the message
/// names at least one registration entry outside the allow-list (computed from
/// the registration itself, so the assertion is not keyed on the author's guess
/// of which file git leaves).
fn assert_state_refused(fx: &Fx, wt: &Path) {
    let reg = fx.reg_dir(wt);
    let offenders: Vec<String> = std::fs::read_dir(&reg)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| !REG_ALLOW.contains(&n.as_str()))
        .collect();
    assert!(
        !offenders.is_empty(),
        "inconclusive: precondition — the registration holds no entry outside the allow-list"
    );
    let before = snap(fx, None, Some(wt));
    let out = fx.delete_worktree(wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        offenders.iter().any(|o| out.stderr.contains(o.as_str())),
        "stderr names none of the offending entries {offenders:?}\n{}",
        out.dump()
    );
    assert_eq!(before, snap(fx, None, Some(wt)));
    assert!(wt.exists());
}

/// R47 criterion 10, merge half (S-DWT-10) — a detached worktree mid-merge
/// (`MERGE_HEAD` present): exit 3 naming an entry outside the allow-list.
#[test]
fn r47_mid_merge_detached_worktree_is_exit_3_naming_the_state() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "x", "base\n", "base x #1");
    fx.git(fx.repo_path(), &["branch", "other", "main"]);
    let other = fx.wt("other-wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", s(&other), "other"],
    );
    fx.commit_file(&other, "x", "other\n", "other edits x #2");
    fx.commit_file(fx.repo_path(), "x", "main\n", "main edits x #3");
    let wt = fx.detached("det", "main");
    let (ok, ..) = fx.git_try(&wt, &["merge", "--no-edit", "other"]);
    assert!(
        !ok,
        "inconclusive: the fixture merge was expected to conflict"
    );
    assert!(
        fx.reg_dir(&wt).join("MERGE_HEAD").exists(),
        "inconclusive: no MERGE_HEAD"
    );
    assert_state_refused(&fx, &wt);
}

/// R47 criterion 10, bisect half (S-DWT-10) — mid-bisect (`BISECT_LOG`
/// present): exit 3 naming an entry outside the allow-list.
#[test]
fn r47_mid_bisect_detached_worktree_is_exit_3_naming_the_state() {
    let fx = Fx::new();
    for i in 2..=5 {
        fx.commit_file(
            fx.repo_path(),
            "n",
            &format!("{i}\n"),
            &format!("step {i} #{i}"),
        );
    }
    let wt = fx.detached("det", "main");
    fx.git(&wt, &["bisect", "start", "HEAD", "main~4"]);
    assert!(
        fx.reg_dir(&wt).join("BISECT_LOG").exists(),
        "inconclusive: no BISECT_LOG"
    );
    assert_state_refused(&fx, &wt);
}

/// R47 criterion 10, sequencer half (S-DWT-13) — a detached worktree stopped
/// between the picks of a two-commit `git cherry-pick` (`sequencer/` present —
/// precondition): exit 3 naming an entry outside the allow-list.
#[test]
fn r47_cherry_pick_between_picks_is_exit_3_naming_the_state() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "x", "base\n", "base x #1");
    fx.git(fx.repo_path(), &["branch", "pick", "main"]);
    let pick = fx.wt("pick-wt");
    fx.git(fx.repo_path(), &["worktree", "add", "-q", s(&pick), "pick"]);
    fx.commit_file(&pick, "x", "A\n", "A edits x #2");
    fx.commit_file(&pick, "y", "B\n", "B adds y #3");
    fx.commit_file(fx.repo_path(), "x", "main\n", "main edits x #4");
    let wt = fx.detached("det", "main");
    let (ok, ..) = fx.git_try(&wt, &["cherry-pick", "pick~1", "pick"]);
    assert!(
        !ok,
        "inconclusive: the fixture cherry-pick was expected to stop"
    );
    assert!(
        fx.reg_dir(&wt).join("sequencer").exists(),
        "inconclusive: precondition — no sequencer/ in the registration"
    );
    assert_state_refused(&fx, &wt);
}

/// R47 criterion 10, last sentence (S-DWT-13) — a registration holding an
/// unforeseen file `PUCK_PROBE`: exit 3 naming `PUCK_PROBE` (the list is an
/// allow-list, not a deny-list).
#[test]
fn r47_unforeseen_registration_file_is_exit_3_naming_it() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    std::fs::write(fx.reg_dir(&wt).join("PUCK_PROBE"), "x\n").unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("PUCK_PROBE"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
}

/// Writes the four files a Claude Code harness leaves in a quiescent
/// registration (R47's census): `CLAUDE_BASE` (40 hex), `MERGE_RR` (0 bytes),
/// `AUTO_MERGE` (a tree id) and `REBASE_HEAD` (a commit id), no marker beside
/// them.
fn write_quiescent_registration(fx: &Fx, wt: &Path) -> PathBuf {
    let reg = fx.reg_dir(wt);
    let commit = fx.head(wt);
    let tree = fx.git_out(wt, &["rev-parse", "HEAD^{tree}"]);
    std::fs::write(reg.join("CLAUDE_BASE"), format!("{commit}\n")).unwrap();
    std::fs::write(reg.join("MERGE_RR"), "").unwrap();
    std::fs::write(reg.join("AUTO_MERGE"), format!("{tree}\n")).unwrap();
    std::fs::write(reg.join("REBASE_HEAD"), format!("{commit}\n")).unwrap();
    reg
}

/// R47 criterion 11, positive (S-DWT-15) — a quiescent harness-shaped
/// registration: exit 0, `<wt>` and `<reg>` gone, stderr `landed-by: ancestry`.
#[test]
fn r47_quiescent_harness_registration_is_removed() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let reg = write_quiescent_registration(&fx, &wt);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(out.stderr, "landed-by: ancestry\n", "{}", out.dump());
    assert!(!wt.exists() && !reg.exists());
}

/// R47 criterion 11, first negative — `CLAUDE_BASE` holding `not-a-sha`: exit 3
/// naming `CLAUDE_BASE`; nothing modified.
#[test]
fn r47_claude_base_failing_its_content_rule_is_exit_3() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let reg = write_quiescent_registration(&fx, &wt);
    std::fs::write(reg.join("CLAUDE_BASE"), "not-a-sha\n").unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("CLAUDE_BASE"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
}

/// R47 criterion 11, second negative — `MERGE_RR` holding one byte: exit 3
/// naming `MERGE_RR`; nothing modified.
#[test]
fn r47_non_empty_merge_rr_is_exit_3() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let reg = write_quiescent_registration(&fx, &wt);
    std::fs::write(reg.join("MERGE_RR"), "x").unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("MERGE_RR"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
}

/// R47 criterion 11, third negative — `AUTO_MERGE` beside a `CHERRY_PICK_HEAD`:
/// exit 3 naming `CHERRY_PICK_HEAD`; nothing modified.
#[test]
fn r47_auto_merge_beside_an_in_progress_marker_is_exit_3() {
    let fx = Fx::new();
    let wt = fx.detached("det", "main");
    let reg = write_quiescent_registration(&fx, &wt);
    std::fs::write(reg.join("CHERRY_PICK_HEAD"), format!("{}\n", fx.head(&wt))).unwrap();
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("CHERRY_PICK_HEAD"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
}

/// R47 criterion 11, last sentence — the same four-file registration under
/// `delete-branch` (worktree holding a landed branch): exit 0.
#[test]
fn r47_quiescent_harness_registration_is_accepted_by_delete_branch_too() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    write_quiescent_registration(&fx, &wt);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!wt.exists());
}

/// R47 criterion 12 (S-DWT-14) — the no-commit case (HEAD a symbolic ref to a
/// missing branch) whose worktree holds only a built `target/` that `main`'s
/// committed `.gitignore` ignores: exit 0; `ignored-removed: target/`;
/// `tip: none`.
#[test]
fn r47_no_commit_worktree_with_only_ignored_build_output_is_removed() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = fx.wt("orphan-wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--orphan", "-b", "orph", s(&wt)],
    );
    std::fs::create_dir_all(wt.join("target")).unwrap();
    std::fs::write(wt.join("target/x"), "x").unwrap();
    let (has_branch, ..) = fx.git_try(
        fx.repo_path(),
        &["rev-parse", "--verify", "-q", "refs/heads/orph"],
    );
    assert!(
        !has_branch,
        "inconclusive: precondition — the orphan branch must not exist as a ref yet"
    );

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(
        out.stdout_lines().iter().any(|l| l == "tip: none"),
        "{}",
        out.dump()
    );
    assert!(
        out.stderr.lines().any(|l| l == "ignored-removed: target/"),
        "{}",
        out.dump()
    );
    assert!(!wt.exists());
}

/// R47 criterion 14, first half (S-DWT-12) — a worktree whose HEAD is a
/// symbolic ref to a branch that does not exist, holding untracked `n.md`
/// byte-identical to `main`'s: exit 0; stdout `worktree: removed <abs-path>`,
/// `tip: none`, `recover: none`; stderr `landed-by: content 0` and
/// `working-tree: 1 uncommitted entries on main`.
#[test]
fn r47_no_commit_worktree_with_an_untracked_file_identical_to_main_is_removed() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "n.md", "note\n", "main holds n.md #1");
    let wt = fx.wt("orphan-wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--orphan", "-b", "orph", s(&wt)],
    );
    std::fs::write(wt.join("n.md"), "note\n").unwrap();
    let rec = fx.recorded(&wt);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        out.stdout_lines(),
        vec![
            format!("worktree: removed {rec}"),
            "tip: none".to_string(),
            "recover: none".to_string(),
        ],
        "{}",
        out.dump()
    );
    stderr_is(
        &out,
        &lns(&[
            "landed-by: content 0",
            "working-tree: 1 uncommitted entries on main",
        ]),
    );
    assert!(!wt.exists());
}

/// R47 criterion 14, second half — the same with `n.md` absent from `main`:
/// exit 1 `worktree-not-landed`, `untracked absent n.md`.
#[test]
fn r47_no_commit_worktree_with_an_untracked_file_absent_from_main_refuses() {
    let fx = Fx::new();
    let wt = fx.wt("orphan-wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--orphan", "-b", "orph", s(&wt)],
    );
    std::fs::write(wt.join("n.md"), "note\n").unwrap();
    let rec = fx.recorded(&wt);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            format!("worktree-not-landed: {rec}: 1 of 1 entries are not on main"),
            "  untracked absent n.md".to_string(),
        ],
    );
    assert!(wt.join("n.md").exists());
}

/// R45 (b) / R47 criterion 14 (Warden round 2, N1) — an entry is outside the
/// population only when the library says ignored AND the attribution agrees.
/// No-commit worktree; `main` commits `sub/.gitignore` containing `x`; the
/// worktree holds an untracked `sub/x` that `main` lacks. The worktree has no
/// `sub/.gitignore` of its own, so the library does not ignore `sub/x`; only
/// the attribution (main's committed rule) would. Expected: exit 1
/// `worktree-not-landed`, `untracked absent sub/x`, nothing modified.
#[test]
fn r45_b_no_commit_file_ignored_only_by_the_attribution_is_classified_untracked() {
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), "sub/.gitignore", "x\n", "ignore x #1");
    let wt = fx.wt("orphan-wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--orphan", "-b", "orph", s(&wt)],
    );
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    std::fs::write(wt.join("sub/x"), "x\n").unwrap();
    let rec = fx.recorded(&wt);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            format!("worktree-not-landed: {rec}: 1 of 1 entries are not on main"),
            "  untracked absent sub/x".to_string(),
        ],
    );
    assert_eq!(out.stdout, "");
    assert_eq!(std::fs::read_to_string(wt.join("sub/x")).unwrap(), "x\n");
    assert!(fx.reg_dir(&wt).exists());
}

/// R47 criterion 13 (S-DWT-11) — two registrations whose `gitdir` files name
/// the same directory (the second written by hand): exit 3 naming both
/// registration directories; nothing modified.
#[test]
fn r47_two_registrations_for_one_directory_are_exit_3_naming_both() {
    let fx = Fx::new();
    let wt = fx.detached("dirA", "main");
    let reg = fx.reg_dir(&wt);
    assert_eq!(
        reg.file_name().unwrap().to_string_lossy(),
        "dirA",
        "inconclusive: precondition — git names the registration after the directory"
    );
    let dup = reg.parent().unwrap().join("zz-copy");
    copy_dir(&reg, &dup);
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(out.stderr.contains("worktrees/dirA"), "{}", out.dump());
    assert!(out.stderr.contains("worktrees/zz-copy"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.exists() && reg.exists() && dup.exists());
}

/// R47 criterion 15, `delete-worktree` half (S-DEL-37) — a second worktree
/// registered at `<wt>/target/nested` (ignored by `<wt>`'s committed
/// `.gitignore`): exit 1 `worktree-contains-worktree` naming it; nothing
/// modified. (The seeded removal of the guard is routed back.)
#[test]
fn r47_nested_registration_under_the_worktree_is_refused_by_delete_worktree() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = fx.detached("det", "main");
    let nested = wt.join("target/nested");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--detach", s(&nested), "main"],
    );
    let before = snap(&fx, None, Some(&wt));

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 1, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-contains-worktree:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("nested"), "{}", out.dump());
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(nested.exists(), "the nested worktree must survive");
}

/// R47 criterion 15, `delete-branch` half (S-DEL-37) — the same nested
/// registration under a landed branch's worktree: exit 1
/// `worktree-contains-worktree`.
#[test]
fn r47_nested_registration_under_the_worktree_is_refused_by_delete_branch() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    let nested = wt.join("target/nested");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--detach", s(&nested), "main"],
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-contains-worktree:"),
        "{}",
        out.dump()
    );
    assert!(out.stderr.contains("nested"), "{}", out.dump());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
    assert!(nested.exists());
}

/// R47 criterion 16 (S-DWT-9), black-box stand-in — the library-boundary
/// criterion seeds step (1) to fail; here a real failure is provoked the way
/// S-DEL-15 does: an ignored `target/locked/` at mode `555` holding a file.
/// Exit 4 `worktree-remove-failed`; stderr is EXACTLY the first line plus the
/// four R44 `delete-worktree` lines in order — `directory: <wt> not completed`,
/// `registration: <reg> intact`, `tip: <sha40>`, `recover: git -C <repo>
/// worktree remove --force <wt>` — and no `current:` line.
#[test]
fn r47_failed_directory_removal_reports_the_four_r44_lines_and_no_current() {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = fx.detached("det", "main");
    let locked = wt.join("target/locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("f"), "x").unwrap();
    let rec = fx.recorded(&wt);
    let reg = fx.reg_dir(&wt);
    let tip = fx.head(&wt);
    let restore = RestoreMode::chmod(&locked, 0o755, 0o555);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 4, "{}", out.dump());
    let lines = out.stderr_lines();
    assert!(
        out.first_line().starts_with("worktree-remove-failed:"),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines.len(),
        5,
        "first line plus exactly four lines\n{}",
        out.dump()
    );
    assert_eq!(
        lines.get(1).cloned(),
        Some(format!("directory: {rec} not completed")),
        "{}",
        out.dump()
    );
    let reg_line = lines.get(2).cloned().unwrap_or_default();
    assert!(
        reg_line
            .strip_prefix("registration: ")
            .and_then(|r| r.strip_suffix(" intact"))
            .is_some_and(|p| same_path(p, &reg)),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines.get(3).cloned(),
        Some(format!("tip: {tip}")),
        "{}",
        out.dump()
    );
    let recover = lines.get(4).cloned().unwrap_or_default();
    assert!(
        recover.starts_with("recover: git -C ") && recover.contains(" worktree remove --force "),
        "{}",
        out.dump()
    );
    assert!(recover.contains(&rec), "{}", out.dump());
    assert!(!out.stderr.contains("current:"), "{}", out.dump());
    drop(restore);
}

// ═══════════════════════════════════════════════════════════════════════
// R48 — agent memory placement
// ═══════════════════════════════════════════════════════════════════════

const LESSON: &str = ".claude/agent-memory/puck-Charon/lesson.md";

/// A re-including repository: a committed `.gitignore` that ignores `.claude/`
/// content but re-includes the agent-memory store.
fn reinclude_fixture(fx: &Fx) {
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        ".claude/*\n!.claude/agent-memory/\n",
        "re-including ignore #1",
    );
}

fn write_in(dir: &Path, rel: &str, content: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

/// R48 criterion 1, first half (S-DEL-25) — re-including fixture, landed
/// branch, an UNTRACKED `lesson.md` absent from `main`: classified by R45, not
/// by the memory guard → exit 1 `branch-not-landed` with `untracked absent
/// <path>`; the file survives. (Guards against the stand-in over-reaching.)
#[test]
fn r48_reinclude_shaped_untracked_lesson_absent_from_main_is_branch_not_landed() {
    let fx = Fx::new();
    reinclude_fixture(&fx);
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, LESSON, "lesson\n");
    let st = fx.git_out(&wt, &["status", "--porcelain", "--untracked-files=all"]);
    assert!(
        st.contains(&format!("?? {LESSON}")),
        "inconclusive: precondition — the lesson must be untracked, not ignored, got {st:?}"
    );
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 1, "{}", out.dump());
    stderr_is(
        &out,
        &[
            "branch-not-landed: feat: 1 of 1 entries are not on main".to_string(),
            format!("  untracked absent {LESSON}"),
        ],
    );
    assert!(wt.join(LESSON).exists());
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
}

/// R48 criterion 1, second half — the same file byte-identical at `main`'s tip:
/// exit 0 with `working-tree: 1 uncommitted entries on main`.
#[test]
fn r48_reinclude_shaped_untracked_lesson_identical_on_main_proceeds() {
    let fx = Fx::new();
    reinclude_fixture(&fx);
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(
        fx.repo_path(),
        LESSON,
        "lesson\n",
        "main holds the lesson #2",
    );
    write_in(&wt, LESSON, "lesson\n");

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "landed-by: ancestry",
            "working-tree: 1 uncommitted entries on main",
        ]),
    );
    assert!(!wt.exists());
}

/// R48 criterion 2 — the same fixture with the lesson COMMITTED on the branch
/// and the branch squashed onto `main` by hand (the squash also carries an
/// unrelated file so patch-equivalence does not match): exit 0, `landed-by:
/// content 1`.
#[test]
fn r48_reinclude_shaped_lesson_committed_on_the_branch_and_squashed_by_hand_is_content_1() {
    let fx = Fx::new();
    reinclude_fixture(&fx);
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, LESSON, "lesson\n", "feat: lesson #2");
    fx.commit_files(
        fx.repo_path(),
        &[(LESSON, "lesson\n"), ("other.txt", "o\n")],
        "squash by hand #3",
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(&out, &lns(&["landed-by: content 1"]));
}

/// Store-ignored: `.claude/` ignored by the committed `.gitignore`. Returns
/// the landed branch's worktree with an ignored store note and the repo-relative
/// path of that note.
const NOTE: &str = ".claude/agent-memory/x/note.md";

fn store_ignored_branch(fx: &Fx) -> PathBuf {
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        ".claude/\n",
        "store ignore #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, NOTE, "a note\n");
    fx.assert_ignored(&wt, NOTE);
    wt
}

/// R48 criterion 3 (S-CARRY-6), `delete-branch` — an ignored store note with no
/// primary copy is CARRIED (carry spec R29): exit 0, the note is in the primary
/// byte-identical, stderr carries `memory: 1 copied, 0 merged, 0 conflicts`,
/// and the branch and worktree are gone. Rewritten from the revision-5
/// `..._is_memory_uncarried` refusal.
#[test]
fn r48_store_ignored_note_with_no_primary_copy_delete_branch_is_carried() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert!(
        !out.stderr.contains("entries are not on main"),
        "{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join(NOTE)).unwrap(),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(
        out.stderr_lines()
            .iter()
            .any(|l| l == "memory: 1 copied, 0 merged, 0 conflicts"),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// R48 criterion 3 (S-CARRY-7), `delete-worktree` — the same ignored note on a
/// clean detached tip is carried: exit 0, note in the primary, worktree gone.
/// Rewritten from the revision-5 `..._is_memory_uncarried` refusal.
#[test]
fn r48_store_ignored_note_with_no_primary_copy_delete_worktree_is_carried() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        ".claude/\n",
        "store ignore #1",
    );
    let wt = fx.detached("det", "main");
    write_in(&wt, NOTE, "a note\n");
    fx.assert_ignored(&wt, NOTE);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert!(
        !out.stderr.contains("entries are not on main"),
        "{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join(NOTE)).unwrap(),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(
        out.stderr_lines()
            .iter()
            .any(|l| l == "memory: 1 copied, 0 merged, 0 conflicts"),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// R48 criterion 3, second half — with a byte-identical primary copy,
/// `delete-worktree` on a clean detached tip on `main` exits 0 and
/// `ignored-removed:` lists `.claude/`. Sanctioned edit (R48, three more test
/// edits): the byte-identical note is in the carry's population, so the
/// population is non-empty and stderr gains a third and last line, the counts
/// line `memory: 0 copied, 0 merged, 0 conflicts`.
#[test]
fn r48_store_ignored_note_with_a_byte_identical_primary_copy_proceeds_naming_claude_dir() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        ".claude/\n",
        "store ignore #1",
    );
    let wt = fx.detached("det", "main");
    write_in(&wt, NOTE, "a note\n");
    write_in(fx.repo_path(), NOTE, "a note\n");
    fx.assert_ignored(&wt, NOTE);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    stderr_is(
        &out,
        &lns(&[
            "landed-by: ancestry",
            "ignored-removed: .claude/",
            "memory: 0 copied, 0 merged, 0 conflicts",
        ]),
    );
    assert!(!wt.exists());
}

/// R48 / S-DEL-26 pin — `libs/merge-core/error.rs` declares a `MemoryUncarried`
/// variant whose reason identifier is `memory-uncarried` (R6's exhaustive pin
/// then covers it). Static text check; the pin test itself
/// (`error_codes_pin_the_table`) lives in the implementer's `error.rs` and is
/// run by `cargo test -p merge-core`. Red until the variant exists.
#[test]
fn r48_error_rs_declares_memory_uncarried_with_its_reason_identifier() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/merge-core/error.rs");
    let text = std::fs::read_to_string(path).unwrap();
    assert!(
        text.contains("MemoryUncarried"),
        "libs/merge-core/error.rs has no `MemoryUncarried` variant"
    );
    assert!(
        text.contains("memory-uncarried"),
        "libs/merge-core/error.rs never spells the reason identifier `memory-uncarried`"
    );
}

/// R48 criterion 5 (S-DEL-38), first half — `.claude/agent-memory/` ignored
/// ONLY by a global excludes file the test installs (after R49's isolation
/// probe), no primary copy: the note is CARRIED and the delete proceeds (carry
/// spec R29; puck-merge R48 criterion 5), never `untracked absent`. Rewritten
/// from the revision-5 `..._is_memory_uncarried` refusal.
#[test]
fn r48_store_ignored_only_by_the_global_excludes_file_with_no_copy_is_carried() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, NOTE, "a note\n");
    fx.assert_not_ignored_by_anything(&wt, NOTE);
    fx.global_ignore(".claude/agent-memory/");
    fx.assert_ignored(&wt, NOTE);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert!(!out.stderr.contains("untracked absent"), "{}", out.dump());
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join(NOTE)).unwrap(),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// R48 criterion 5, second half — with a byte-identical primary copy the entry
/// is in NEITHER R45 population and the delete proceeds: never `untracked
/// absent`.
#[test]
fn r48_store_ignored_only_globally_with_a_primary_copy_proceeds_never_untracked_absent() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    write_in(&wt, NOTE, "a note\n");
    write_in(fx.repo_path(), NOTE, "a note\n");
    fx.global_ignore(".claude/agent-memory/");
    fx.assert_ignored(&wt, NOTE);

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("untracked absent"), "{}", out.dump());
    assert!(!out.stderr.contains("working-tree:"), "{}", out.dump());
    assert!(!wt.exists());
}

// ─── The R21 stand-in (Peter, brain activity 7805/7806, 2026-10-19) ───
//
// In repos that ignore agent memory, refuse unless every IGNORED store file is
// byte-identical in the primary store OR byte-equal to a `.carried-*` sidecar
// at that path in the primary store (carry-spec R7 naming:
// `<basename>.carried-<key><ext>`). Otherwise both verbs exit 1
// `memory-uncarried`, evaluated before R45 and before any destructive step,
// nothing modified; recovery output is the manual `cp` line only.

/// Stand-in, pass (a) via `delete-branch` — the byte-identical primary copy
/// passes the guard and the delete proceeds.
#[test]
fn r21_standin_byte_identical_primary_copy_lets_delete_branch_proceed() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    write_in(fx.repo_path(), NOTE, "a note\n");

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert!(!wt.exists());
}

/// "BYTE-EQUAL, not merely present" — a primary copy that exists but differs
/// is neither overwritten nor a pass: the carry (R6) keeps the primary's bytes
/// and writes the worktree's as the sidecar `note.carried-wt.md` (key = the
/// worktree directory's basename), then the delete proceeds. Rewritten from the
/// revision-5 `..._does_not_pass` refusal.
#[test]
fn r21_standin_a_primary_copy_that_differs_is_kept_and_the_worktrees_bytes_land_as_a_sidecar() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    write_in(fx.repo_path(), NOTE, "a different note\n");

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join(NOTE)).unwrap(),
        "a different note\n",
        "the primary's note was overwritten\n{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(
            fx.repo_path()
                .join(".claude/agent-memory/x/note.carried-wt.md")
        )
        .unwrap(),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// Stand-in, pass (c) — the primary file differs (a conflict was carried out)
/// but a `.carried-*` sidecar at that path holds the worktree's bytes: passes.
#[test]
fn r21_standin_a_byte_equal_carried_sidecar_passes() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    write_in(fx.repo_path(), NOTE, "the primary's note\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/note.carried-agent1.md",
        "a note\n",
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert!(!wt.exists());
}

/// "A sidecar that exists but differs does not pass" — a sidecar under another
/// key holding other bytes does not make the worktree's note carried (R7): the
/// carry writes the worktree's bytes as `note.carried-wt.md`, leaves the
/// existing sidecar and the primary note untouched, and the delete proceeds.
/// Rewritten from the revision-5 `..._does_not_pass` refusal.
#[test]
fn r21_standin_a_carried_sidecar_that_differs_gets_a_new_sidecar_beside_it() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    write_in(fx.repo_path(), NOTE, "the primary's note\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/note.carried-agent1.md",
        "some other bytes\n",
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    let x = fx.repo_path().join(".claude/agent-memory/x");
    assert_eq!(
        std::fs::read_to_string(x.join("note.md")).unwrap(),
        "the primary's note\n",
        "{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(x.join("note.carried-agent1.md")).unwrap(),
        "some other bytes\n",
        "{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(x.join("note.carried-wt.md")).unwrap(),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// Every file — two ignored store files, one already in the primary and one
/// not: the other is COPIED (R6) and the delete proceeds. Rewritten from the
/// revision-5 `..._refuses_naming_it` refusal.
#[test]
fn r21_standin_one_uncarried_file_among_carried_ones_is_copied_and_the_delete_proceeds() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    write_in(&wt, ".claude/agent-memory/x/other.md", "uncarried\n");
    write_in(fx.repo_path(), NOTE, "a note\n");

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join(".claude/agent-memory/x/other.md")).unwrap(),
        "uncarried\n",
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

// ─── #3641 round 2: Warden's merge-gate findings (H1, L1, L2, L3) ───
//
// Derived from the spec's R47 (the no-commit case reads `main`'s tip for the
// committed `.gitignore`), R48 / carry-spec R21 ("never loses, at worst
// refuses", Peter, activity 7805) and R6 (a refusal modifies nothing). The
// FIFO, sidecar-clobber and corrupt-ref scenarios are spec-silent on exact
// wording; the lead's brief pins the observable (a refusal naming the entry
// without hanging; a non-clobbering carry command; exit 3 `operational-failure`
// for a bad ref).

/// An orphan worktree (HEAD a symbolic ref to an unborn branch) in a repo
/// whose COMMITTED `.gitignore` ignores `.claude/`, holding the ignored store
/// note and no `.gitignore` on disk (an orphan checkout has none). The
/// ignore precondition is checked against the primary, which does check out
/// `main`'s `.gitignore`.
fn store_ignored_orphan_worktree(fx: &Fx) -> PathBuf {
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        ".claude/\n",
        "store ignore #1",
    );
    fx.assert_ignored(fx.repo_path(), NOTE);
    let wt = fx.wt("orphan-wt");
    fx.git(
        fx.repo_path(),
        &["worktree", "add", "-q", "--orphan", "-b", "orph", s(&wt)],
    );
    let (has_branch, ..) = fx.git_try(
        fx.repo_path(),
        &["rev-parse", "--verify", "-q", "refs/heads/orph"],
    );
    assert!(
        !has_branch,
        "inconclusive: precondition — the orphan branch must not exist as a ref yet"
    );
    assert!(
        !wt.join(".gitignore").exists(),
        "inconclusive: precondition — the orphan checkout must hold no .gitignore on disk"
    );
    write_in(&wt, NOTE, "a note\n");
    wt
}

/// H1 (Warden, blocker) — a no-commit worktree holding an IGNORED agent-memory
/// note with no primary copy: R48 / carry-spec R21 apply to `delete-worktree`
/// exactly as to a worktree with a commit. Expected: the note CARRIED (carry
/// spec R29, R30 criterion 1; puck-merge R48): the
/// policy tree is fed, so the note is in the population, and `delete-worktree`
/// exits 0 with the note byte-identical in the primary and no `memory-uncarried`
/// on stderr. (The original defect: exit 0 with the note simply gone, because
/// the ignore rules are read from the worktree on disk and an orphan checkout
/// has none.) Rewritten from the revision-5 `..._is_memory_uncarried` refusal.
#[test]
fn r48_no_commit_worktree_with_an_ignored_note_and_no_primary_copy_is_carried() {
    let fx = Fx::new();
    let wt = store_ignored_orphan_worktree(&fx);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert_eq!(
        std::fs::read_to_string(fx.repo_path().join(NOTE)).unwrap(),
        "a note\n",
        "the ignored note was deleted with the worktree, uncarried\n{}",
        out.dump()
    );
    assert!(
        out.stderr_lines()
            .iter()
            .any(|l| l == "memory: 1 copied, 0 merged, 0 conflicts"),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

/// H1, control — the same no-commit fixture with a byte-identical primary copy
/// passes the guard: exit 0, the worktree is removed, `tip: none`.
#[test]
fn r48_no_commit_worktree_with_an_ignored_note_and_a_byte_identical_primary_copy_is_removed() {
    let fx = Fx::new();
    let wt = store_ignored_orphan_worktree(&fx);
    write_in(fx.repo_path(), NOTE, "a note\n");

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 0, "{}", out.dump());
    assert!(
        out.stdout_lines().iter().any(|l| l == "tip: none"),
        "{}",
        out.dump()
    );
    assert!(!out.stderr.contains("memory-uncarried"), "{}", out.dump());
    assert!(!wt.exists(), "{}", out.dump());
}

/// Makes a FIFO at `path`, creating parents.
fn mkfifo(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let st = StdCommand::new("mkfifo").arg(path).status().unwrap();
    assert!(
        st.success(),
        "inconclusive: mkfifo {} failed",
        path.display()
    );
}

const FIFO_REL: &str = ".claude/agent-memory/x/pipe";

/// Runs `args` under a 20-second ceiling. A hang is the failure under test, so
/// it is reported as one rather than left to the harness's own timeout.
#[expect(
    clippy::panic,
    reason = "a hang is the failure under test and is reported as a panic; this helper is not a #[test] fn so the workspace carve-out does not reach it"
)]
fn run_bounded(fx: &Fx, args: &[&str]) -> Out {
    let res = fx
        .puck()
        .args(args)
        .timeout(std::time::Duration::from_secs(20))
        .output();
    match res {
        // assert_cmd kills the child at the ceiling and returns its output with
        // a signal exit status (no exit code), not an `Err`.
        Ok(o) if o.status.code().is_none() => panic!(
            "`puck {args:?}` did not exit within 20s and was killed ({:?}): a FIFO read hangs forever",
            o.status
        ),
        Ok(o) => Out {
            code: o.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&o.stdout).to_string(),
            stderr: String::from_utf8_lossy(&o.stderr).to_string(),
        },
        Err(e) => {
            panic!("`puck {args:?}` did not finish within 20s (a FIFO read hangs forever): {e}")
        }
    }
}

/// L1 (Warden), `delete-branch` — a FIFO under `<wt>/.claude/agent-memory/` in
/// an ignored-memory repo, with the real note carried (byte-identical primary
/// copy) so the FIFO alone is the cause: the verb must not hang; it refuses
/// (exit 1 or 3) naming the entry, and modifies nothing.
#[test]
fn l1_fifo_in_the_ignored_store_does_not_hang_delete_branch_and_is_refused_naming_it() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    write_in(fx.repo_path(), NOTE, "a note\n");
    mkfifo(&wt.join(FIFO_REL));
    fx.assert_ignored(&wt, FIFO_REL);
    let before = snap(&fx, Some("feat"), Some(&wt));

    let out = run_bounded(
        &fx,
        &[
            "merge",
            "delete-branch",
            "--repo",
            s(fx.repo_path()),
            "--branch",
            "feat",
        ],
    );
    assert!(out.code == 1 || out.code == 3, "{}", out.dump());
    assert!(out.stderr.contains("pipe"), "{}", out.dump());
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, Some("feat"), Some(&wt)));
    assert!(wt.join(FIFO_REL).exists() && wt.join(NOTE).exists());
}

/// L1, `delete-worktree` — the same on a clean detached tip on `main`.
#[test]
fn l1_fifo_in_the_ignored_store_does_not_hang_delete_worktree_and_is_refused_naming_it() {
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        ".claude/\n",
        "store ignore #1",
    );
    let wt = fx.detached("det", "main");
    write_in(&wt, NOTE, "a note\n");
    write_in(fx.repo_path(), NOTE, "a note\n");
    mkfifo(&wt.join(FIFO_REL));
    fx.assert_ignored(&wt, FIFO_REL);
    let before = snap(&fx, None, Some(&wt));

    let out = run_bounded(
        &fx,
        &[
            "merge",
            "delete-worktree",
            "--repo",
            s(fx.repo_path()),
            "--worktree",
            s(&wt),
        ],
    );
    assert!(out.code == 1 || out.code == 3, "{}", out.dump());
    assert!(out.stderr.contains("pipe"), "{}", out.dump());
    assert_no_success_lines(&out);
    assert_eq!(before, snap(&fx, None, Some(&wt)));
    assert!(wt.join(FIFO_REL).exists() && wt.join(NOTE).exists());
}

/// A landed branch `feat` checked out in a linked worktree, plus the loose ref
/// file git keeps for it.
fn landed_branch_ref(fx: &Fx) -> (PathBuf, PathBuf) {
    let wt = fx.branch_with_worktree("feat", "wt");
    let r = fx.repo_path().join(".git/refs/heads/feat");
    assert!(
        r.is_file(),
        "inconclusive: precondition — `feat` must be a loose ref at {}",
        r.display()
    );
    (wt, r)
}

/// L3 (Warden), corrupt — the worktree's HEAD is symbolic to `refs/heads/feat`
/// and that ref file holds garbage: the tool cannot tell a branch from no
/// branch, so exit 3 `operational-failure` with nothing on stdout, never the
/// no-commit path (which would remove the tree and its registration).
#[test]
fn l3_corrupt_branch_ref_in_worktree_head_is_operational_failure_not_the_no_commit_path() {
    let fx = Fx::new();
    let (wt, r) = landed_branch_ref(&fx);
    let reg = fx.reg_dir(&wt);
    std::fs::write(&r, "this is not an object id\n").unwrap();

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert_eq!(out.stdout, "", "{}", out.dump());
    assert_no_success_lines(&out);
    assert!(wt.exists() && reg.exists(), "{}", out.dump());
    assert_eq!(
        std::fs::read_to_string(&r).unwrap(),
        "this is not an object id\n"
    );
}

/// L3, empty — the same ref file truncated to zero bytes.
#[test]
fn l3_empty_branch_ref_in_worktree_head_is_operational_failure_not_the_no_commit_path() {
    let fx = Fx::new();
    let (wt, r) = landed_branch_ref(&fx);
    let reg = fx.reg_dir(&wt);
    std::fs::write(&r, "").unwrap();

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert_eq!(out.stdout, "", "{}", out.dump());
    assert!(wt.exists() && reg.exists(), "{}", out.dump());
}

/// L3, unreadable — the same ref file at mode 000.
#[test]
fn l3_unreadable_branch_ref_in_worktree_head_is_operational_failure_not_the_no_commit_path() {
    assert_not_root();
    let fx = Fx::new();
    let (wt, r) = landed_branch_ref(&fx);
    let reg = fx.reg_dir(&wt);
    let _restore = RestoreMode::chmod(&r, 0o644, 0o000);

    let out = fx.delete_worktree(&wt);
    assert_eq!(out.code, 3, "{}", out.dump());
    assert!(
        out.first_line().starts_with("operational-failure:"),
        "{}",
        out.dump()
    );
    assert_eq!(out.stdout, "", "{}", out.dump());
    assert_no_success_lines(&out);
    assert!(wt.exists() && reg.exists(), "{}", out.dump());
}

/// L2 (Warden), rewritten per puck-merge R48 (three more test edits) from
/// `l2_the_printed_carry_command_does_not_overwrite_an_existing_different_sidecar`.
/// Given the store-ignored landed branch `feat` whose ignored `x/note.md` differs
/// from the primary's, and the primary's `x/note.carried-<key>.md` holding other
/// bytes (`<key>` the worktree directory's basename, `wt`): `delete-branch`
/// exits 0; the primary's `x/note.md` and `x/note.carried-wt.md` are
/// byte-unchanged; `x/note.carried-wt-2.md` holds the worktree's bytes; and
/// stderr carries `memory: 0 copied, 0 merged, 1 conflicts`.
#[test]
fn l2_the_carry_never_overwrites_an_existing_different_sidecar() {
    let fx = Fx::new();
    let wt = store_ignored_branch(&fx);
    let x = fx.repo_path().join(".claude/agent-memory/x");
    write_in(fx.repo_path(), NOTE, "the primary's note\n");
    write_in(
        fx.repo_path(),
        ".claude/agent-memory/x/note.carried-wt.md",
        "foreign bytes that must survive\n",
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 0, "{}", out.dump());
    assert_eq!(
        std::fs::read_to_string(x.join("note.md")).unwrap(),
        "the primary's note\n",
        "the primary's note changed\n{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(x.join("note.carried-wt.md")).unwrap(),
        "foreign bytes that must survive\n",
        "the carry overwrote an existing sidecar\n{}",
        out.dump()
    );
    assert_eq!(
        std::fs::read_to_string(x.join("note.carried-wt-2.md")).unwrap(),
        "a note\n",
        "{}",
        out.dump()
    );
    assert!(
        out.stderr_lines()
            .iter()
            .any(|l| l == "memory: 0 copied, 0 merged, 1 conflicts"),
        "{}",
        out.dump()
    );
    assert!(!wt.exists(), "{}", out.dump());
}

// ═══════════════════════════════════════════════════════════════════════
// R49 — CLI-level differential against an independent plain-git reference
// ═══════════════════════════════════════════════════════════════════════

type Entry = (String, String, String); // (state, class, path)

fn ls_tree_entry(fx: &Fx, rev: &str, path: &str) -> Option<(String, String)> {
    let out = fx.git_out(fx.repo_path(), &["ls-tree", rev, "--", path]);
    let line = out.lines().next()?;
    let mut it = line.split_whitespace();
    let mode = it.next()?.to_string();
    let _kind = it.next()?;
    let oid = it.next()?.to_string();
    Some((mode, oid))
}

/// R49 stage 2, from git alone.
fn reference_class(
    fx: &Fx,
    tip: &str,
    path: &str,
    entry: Option<&(String, String)>,
) -> &'static str {
    let main_entry = ls_tree_entry(fx, "main", path);
    match entry {
        None => {
            if main_entry.is_none() {
                "identical"
            } else {
                "deletion-not-on-main"
            }
        }
        Some(e) => {
            if main_entry.as_ref() == Some(e) {
                return "identical";
            }
            let range = format!("{tip}..main");
            let commits = fx.git_out(fx.repo_path(), &["rev-list", &range]);
            for c in commits.lines() {
                if ls_tree_entry(fx, c, path).as_ref() == Some(e) {
                    return "superseded";
                }
            }
            "absent"
        }
    }
}

/// R49 stage 1+2 reference for a worktree: every (state, class, path) plus
/// whether each is on main, derived with plain git only.
fn reference_entries(fx: &Fx, wt: &Path, tip: &str) -> Vec<Entry> {
    let mut all: Vec<Entry> = Vec::new();
    let bases = fx.git_out(fx.repo_path(), &["merge-base", "--all", tip, "main"]);
    for b in bases.lines() {
        let raw = fx.git_out(fx.repo_path(), &["diff", "--raw", "--no-renames", b, tip]);
        for rec in raw.lines() {
            let Some((meta, path)) = rec.split_once('\t') else {
                continue;
            };
            let f: Vec<&str> = meta.trim_start_matches(':').split_whitespace().collect();
            let (nm, no, st) = (
                f.get(1).copied().unwrap_or_default(),
                f.get(3).copied().unwrap_or_default(),
                f.get(4).copied().unwrap_or_default(),
            );
            let entry = if st.starts_with('D') {
                None
            } else {
                Some((nm.to_string(), no.to_string()))
            };
            let class = reference_class(fx, tip, path, entry.as_ref());
            let e = ("committed".to_string(), class.to_string(), path.to_string());
            if !all.contains(&e) {
                all.push(e);
            }
        }
    }
    let status = fx.git_out(
        wt,
        &[
            "status",
            "--porcelain=v2",
            "--untracked-files=all",
            "--no-renames",
            "--ignored=matching",
        ],
    );
    let hash = |p: &str| fx.git_out(wt, &["hash-object", "--no-filters", "--", p]);
    for row in status.lines() {
        if let Some(path) = row.strip_prefix("? ") {
            let exec = std::fs::metadata(wt.join(path))
                .unwrap()
                .permissions()
                .mode()
                & 0o111
                != 0;
            let entry = (
                if exec { "100755" } else { "100644" }.to_string(),
                hash(path),
            );
            let class = reference_class(fx, tip, path, Some(&entry));
            all.push(("untracked".to_string(), class.to_string(), path.to_string()));
        } else if row.starts_with("1 ") {
            let f: Vec<&str> = row.splitn(9, ' ').collect();
            let xy = f.get(1).copied().unwrap_or("..");
            let (x, y) = (xy.get(0..1).unwrap_or("."), xy.get(1..2).unwrap_or("."));
            let (mw, path) = (
                f.get(5).copied().unwrap_or_default(),
                f.get(8).copied().unwrap_or_default(),
            );
            if x != "." {
                let staged = fx.git_out(wt, &["ls-files", "-s", "--", path]);
                let mut it = staged.split_whitespace();
                let (sm, so) = (
                    it.next().unwrap_or_default().to_string(),
                    it.next().unwrap_or_default().to_string(),
                );
                let entry = if x == "D" { None } else { Some((sm, so)) };
                let class = reference_class(fx, tip, path, entry.as_ref());
                all.push(("staged".to_string(), class.to_string(), path.to_string()));
            }
            if y != "." {
                let entry = if y == "D" {
                    None
                } else {
                    Some((mw.to_string(), hash(path)))
                };
                let class = reference_class(fx, tip, path, entry.as_ref());
                all.push(("worktree".to_string(), class.to_string(), path.to_string()));
            }
        } else if let Some(path) = row.strip_prefix("! ") {
            // Files only in this fixture (no directory rows): attribute the
            // decisive rule with `check-ignore -v --no-index`.
            let why = fx.git_out(wt, &["check-ignore", "-v", "--no-index", "--", path]);
            let source = why.split(':').next().unwrap_or_default().to_string();
            let (ls_ok, ls_out, _) = fx.git_try(wt, &["ls-tree", tip, "--", &source]);
            let tracked = ls_ok && !ls_out.trim().is_empty();
            if tracked {
                continue; // outside the population
            }
            let exec = std::fs::metadata(wt.join(path))
                .unwrap()
                .permissions()
                .mode()
                & 0o111
                != 0;
            let entry = (
                if exec { "100755" } else { "100644" }.to_string(),
                hash(path),
            );
            let class = reference_class(fx, tip, path, Some(&entry));
            all.push(("untracked".to_string(), class.to_string(), path.to_string()));
        }
    }
    all
}

fn tool_entries_not_on_main(out: &Out) -> BTreeSet<Entry> {
    out.stderr
        .lines()
        .filter_map(|l| l.strip_prefix("  "))
        .filter_map(|l| {
            let mut it = l.splitn(3, ' ');
            let state = it.next()?;
            let class = it.next()?;
            let path = it.next()?;
            matches!(state, "committed" | "staged" | "worktree" | "untracked")
                .then(|| (state.to_string(), class.to_string(), path.to_string()))
        })
        .collect()
}

fn assert_matches_reference(fx: &Fx, wt: &Path, branch: &str) {
    let tip = fx.git_out(fx.repo_path(), &["rev-parse", branch]);
    let reference = reference_entries(fx, wt, &tip);
    let ref_not_on_main: BTreeSet<Entry> = reference
        .iter()
        .filter(|(_, c, _)| c == "absent" || c == "deletion-not-on-main")
        .cloned()
        .collect();
    assert!(
        !ref_not_on_main.is_empty(),
        "inconclusive: the reference found nothing absent — the fixture has no positive control"
    );
    let out = fx.delete_branch(branch);
    assert_eq!(out.code, 1, "{}", out.dump());
    assert_eq!(
        tool_entries_not_on_main(&out),
        ref_not_on_main,
        "R49 stage 1/2: the tool's not-on-main entries differ from the plain-git reference\n{}",
        out.dump()
    );
    let first = out.first_line();
    let want = format!(
        "branch-not-landed: {branch}: {} of {} entries are not on main",
        ref_not_on_main.len(),
        reference.len()
    );
    assert_eq!(
        first,
        want,
        "K of F must equal the reference counts\n{}",
        out.dump()
    );
}

/// R49 fixture (ii), the positive control — a branch wholly unlanded: every
/// entry is *absent*. The tool's entry set must equal the plain-git reference
/// and be non-empty (a run of all-identical would prove nothing).
#[test]
fn r49_differential_wholly_unlanded_branch_every_entry_absent() {
    let fx = Fx::new();
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_files(&wt, &[("a.txt", "a\n"), ("b.txt", "b\n")], "feat: a b #2");
    fx.commit_file(fx.repo_path(), "unrelated", "u\n", "main moves #3");
    assert_matches_reference(&fx, &wt, "feat");
}

/// R49 fixture (iii) — a mixed working tree: an untracked identical entry, an
/// untracked absent entry, a staged and a worktree entry for one path, a
/// worktree deletion, a file ignored only by `info/exclude`, a file ignored by
/// a committed `.gitignore`. The tool's not-on-main set and its `K of F`
/// counts must equal the independent plain-git reference, entry for entry.
#[test]
fn r49_differential_mixed_working_tree_matches_the_plain_git_reference() {
    let fx = Fx::new();
    fx.commit_files(
        fx.repo_path(),
        &[(".gitignore", "*.log\n"), ("f", "base\n"), ("d.txt", "d\n")],
        "base #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_files(
        fx.repo_path(),
        &[("f", "staged\n"), ("ident.md", "same\n")],
        "main moves #2",
    );
    fx.info_exclude("scratch.tmp");
    std::fs::write(wt.join("ident.md"), "same\n").unwrap();
    std::fs::write(wt.join("absent.md"), "only here\n").unwrap();
    std::fs::write(wt.join("f"), "staged\n").unwrap();
    fx.git(&wt, &["add", "f"]);
    std::fs::write(wt.join("f"), "worktree edit\n").unwrap();
    std::fs::remove_file(wt.join("d.txt")).unwrap();
    std::fs::write(wt.join("scratch.tmp"), "hidden by info/exclude\n").unwrap();
    std::fs::write(wt.join("build.log"), "hidden by committed gitignore\n").unwrap();
    assert_matches_reference(&fx, &wt, "feat");
}

// ═══════════════════════════════════════════════════════════════════════
// #4311 round 2 — R38 `.git` removed last (both verbs), R37 patch-equivalence
// ═══════════════════════════════════════════════════════════════════════
//
// Written by Glitch (red phase) from `docs/specs/puck-merge.md` R37, R38 and
// R44 as amended, and from nothing else.
//
// Sanctioned reads, declared: none beyond this file's own fixture plumbing
// (`Fx`, `RestoreMode`, `same_path`) and the existing S-DEL-15 test in
// `merge_acceptance.rs` for the exit-4 line shape. No implementation file was
// read for these tests.
//
// Out of scope here, by design: R37's identity interposition and S-HOME-9 (a)
// need a pause between the predicate and the destructive steps (R14 seam (1)),
// which no process-boundary test can reach; they are the implementer's.

/// Top-level names under which an undeletable ignored directory is planted.
/// They sort and hash differently (R38's criterion). Which of them list after
/// `.git` in `readdir` order depends on the volume, so where none does, more
/// (`lk-<n>`) are generated until one does.
const LOCKED_TOPS: [&str; 3] = [".a", "m", "z"];

/// Ignores every name the R38 fixtures can plant.
const LOCKED_IGNORE: &str = ".a/\nm/\nz/\nlk-*/\n";

/// Bound on the generated names, in batches of [`GENERATED_BATCH`]. ext4 lists
/// in a per-volume hash order, so about one volume in 8,000 puts `.git` after
/// every one of them.
const GENERATED_BOUND: usize = 8192;
const GENERATED_BATCH: usize = 64;

/// Which of [`LOCKED_TOPS`] are made undeletable.
#[derive(Clone, Copy)]
enum Planting {
    /// All three, as the spec's R38 criterion words it, plus any name that had
    /// to be generated. On a volume where a locked name lists BEFORE `.git`, a
    /// readdir-order walk stops there and never reaches `.git`, so this variant
    /// can pass against the defect.
    AllThree,
    /// Only the names that list AFTER `.git` in raw `readdir` order here, so
    /// that a readdir-order walk unlinks `.git` before its first failure. The
    /// discriminating variant: the assertions are identical and order-free.
    OnlyAfterDotgit,
}

/// Top-level names of `wt` in raw `readdir` order (`ls -f`, unsorted).
fn raw_listing(wt: &Path) -> Vec<String> {
    let out = StdCommand::new("ls").arg("-f").arg(wt).output().unwrap();
    assert!(out.status.success(), "fixture: `ls -f` failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

/// The names that list after `.git` once `make` has created them: from
/// [`LOCKED_TOPS`], or, where none of those does, from generated names, a batch
/// at a time. Panics at [`GENERATED_BOUND`]: with every candidate before `.git`
/// the test could not exhibit the defect, so it would be vacuous rather than red.
fn tops_listing_after_dotgit(
    mut make: impl FnMut(&str),
    mut listing: impl FnMut() -> Vec<String>,
) -> Vec<String> {
    let mut batch: Vec<String> = LOCKED_TOPS.map(String::from).to_vec();
    let mut generated = 0;
    loop {
        for name in &batch {
            make(name);
        }
        let names = listing();
        let git_at = names.iter().position(|n| n == ".git");
        assert!(
            git_at.is_some(),
            "fixture: `.git` missing from the raw listing {names:?}"
        );
        let git_at = git_at.unwrap();
        let after: Vec<String> = batch
            .into_iter()
            .filter(|t| {
                names
                    .iter()
                    .position(|n| n == t)
                    .is_some_and(|i| i > git_at)
            })
            .collect();
        if !after.is_empty() {
            return after;
        }
        assert!(
            generated < GENERATED_BOUND,
            "fixture: no name lists after `.git` in readdir order here, with {generated} generated; \
             this volume cannot exhibit the defect, so the test would be vacuous (try another \
             TMPDIR). `.git` is at position {git_at} of {}; the listing begins {:?}",
            names.len(),
            names.iter().take(10).collect::<Vec<_>>()
        );
        batch = (generated..generated + GENERATED_BATCH)
            .map(|n| format!("lk-{n}"))
            .collect();
        generated += GENERATED_BATCH;
    }
}

/// R38 fixture: where no fixed name lists after `.git`, names are generated
/// until one does. The listing is supplied, so this runs on any volume.
#[test]
fn r38_fixture_generates_names_until_one_lists_after_dotgit() {
    let made = RefCell::new(Vec::<String>::new());
    let after = tops_listing_after_dotgit(
        |name| made.borrow_mut().push(name.to_string()),
        // Creation order, with `.git` just before `lk-70` once that exists.
        || {
            let mut names = made.borrow().clone();
            let at = names.iter().position(|n| n == "lk-70");
            names.insert(at.unwrap_or(names.len()), ".git".to_string());
            names
        },
    );
    let expected: Vec<String> = (70..128).map(|n| format!("lk-{n}")).collect();
    assert_eq!(after, expected);
}

/// R38 fixture: the generation is bounded and fails loudly, never vacuously.
#[test]
#[should_panic(expected = "no name lists after `.git`")]
fn r38_fixture_fails_loud_when_no_name_ever_lists_after_dotgit() {
    let made = RefCell::new(Vec::<String>::new());
    tops_listing_after_dotgit(
        |name| made.borrow_mut().push(name.to_string()),
        || {
            let mut names = made.borrow().clone();
            names.push(".git".to_string());
            names
        },
    );
}

/// Creates the candidate names under `wt`, then plants `<top>/locked/f` in the
/// ones `which` selects and locks each `locked` directory at mode `555` (so `f`
/// cannot be unlinked). Returns the locked directories and the guards that
/// restore `755` on drop.
fn plant_undeletable(wt: &Path, which: Planting) -> (Vec<PathBuf>, Vec<RestoreMode>) {
    let after = tops_listing_after_dotgit(
        |top| std::fs::create_dir_all(wt.join(top)).unwrap(),
        || raw_listing(wt),
    );
    let selected: Vec<String> = match which {
        Planting::AllThree => {
            let mut all = LOCKED_TOPS.map(String::from).to_vec();
            all.extend(
                after
                    .into_iter()
                    .filter(|t| !LOCKED_TOPS.contains(&t.as_str())),
            );
            all
        }
        Planting::OnlyAfterDotgit => after,
    };
    let mut dirs = Vec::new();
    let mut guards = Vec::new();
    for top in selected {
        let locked = wt.join(top).join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::write(locked.join("f"), "x").unwrap();
        guards.push(RestoreMode::chmod(&locked, 0o755, 0o555));
        dirs.push(locked);
    }
    (dirs, guards)
}

/// Whether `git worktree list` names `rec` (the path git recorded, captured
/// before the run: the directory may be gone afterwards, so no canonicalizing).
fn worktree_is_listed(fx: &Fx, rec: &str) -> bool {
    fx.git_out(fx.repo_path(), &["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|l| l.strip_prefix("worktree "))
        .any(|p| p == rec)
}

/// The shared R38 `.git`-last assertions, run after a failed removal.
fn assert_dotgit_last_then_recover(
    fx: &Fx,
    out: &Out,
    wt: &Path,
    rec: &str,
    reg: &Path,
    locked_dirs: &[PathBuf],
) {
    assert_eq!(out.code, 4, "{}", out.dump());
    assert!(
        out.first_line().starts_with("worktree-remove-failed:"),
        "{}",
        out.dump()
    );
    assert!(
        std::fs::symlink_metadata(wt.join(".git")).is_ok(),
        "R38: `<wt>/.git` must still exist after a failed removal (it is removed after every other \
         top-level entry)\n{}",
        out.dump()
    );
    assert!(reg.exists(), "<reg> must exist\n{}", out.dump());
    assert!(
        out.stderr_lines().iter().any(|l| l
            .strip_prefix("registration: ")
            .and_then(|r| r.strip_suffix(" intact"))
            .is_some_and(|p| same_path(p, reg))),
        "stderr must carry `registration: <reg> intact`\n{}",
        out.dump()
    );
    let recover = out
        .stderr_lines()
        .into_iter()
        .find(|l| l.starts_with("recover: "))
        .unwrap_or_default();
    assert!(
        recover.starts_with("recover: git -C ") && recover.contains(" worktree remove --force "),
        "stderr must carry `recover: git -C <repo> worktree remove --force <wt>`\n{}",
        out.dump()
    );
    assert!(
        worktree_is_listed(fx, rec),
        "worktree list must still name <wt>\n{}",
        out.dump()
    );

    for d in locked_dirs {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let cmd = recover.strip_prefix("recover: ").unwrap_or_default();
    let status = StdCommand::new("sh")
        .arg("-c")
        .arg(cmd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("HOME", fx.home.path())
        .env("XDG_CONFIG_HOME", fx.home.path())
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "the printed recover: command must exit 0 once the modes are restored: {cmd}\nstderr: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    assert!(
        !worktree_is_listed(fx, rec),
        "after recover:, worktree list must no longer name <wt>"
    );
}

/// R38 `.git`-last criterion, `delete-branch` half — a landed branch whose
/// clean worktree holds ignored `.a/locked/`, `m/locked/` and `z/locked/`, each
/// at mode `555` with a file inside. Exit 4 `worktree-remove-failed`; `<wt>/.git`
/// and `<reg>` still exist; stderr carries `registration: <reg> intact` and the
/// `recover: … worktree remove --force` line; after `chmod 755` the printed
/// command exits 0 and the worktree is no longer listed. Independent of
/// `readdir` order: the fixture fails loudly unless some name lists after `.git`.
#[test]
fn r38_delete_branch_failed_removal_leaves_dotgit_and_recover_works() {
    r38_delete_branch(Planting::AllThree);
}

/// R38 `.git`-last, `delete-branch`, discriminating variant: only the names that
/// list after `.git` here are undeletable, so a walk in `readdir` order unlinks
/// `.git` before it fails. Same assertions as the spec-literal test above.
#[test]
fn r38_delete_branch_dotgit_survives_when_only_later_listed_entries_are_locked() {
    r38_delete_branch(Planting::OnlyAfterDotgit);
}

fn r38_delete_branch(which: Planting) {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), ".gitignore", LOCKED_IGNORE, "ignore #1");
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_empty(&wt, "feat: x #2");
    fx.git(fx.repo_path(), &["merge", "-q", "--ff-only", "feat"]);
    let reg = fx.reg_dir(&wt);
    let rec = fx.recorded(&wt);
    let (locked, _guards) = plant_undeletable(&wt, which);
    assert!(
        fx.git_out(&wt, &["status", "--porcelain"]).is_empty(),
        "inconclusive: precondition — the worktree must be clean (the planted dirs are ignored)"
    );

    let out = fx.delete_branch("feat");
    assert_dotgit_last_then_recover(&fx, &out, &wt, &rec, &reg, &locked);
}

/// R38 `.git`-last criterion, `delete-worktree` half — the same three locked
/// ignored directories in a clean detached worktree at `main`'s tip.
#[test]
fn r38_delete_worktree_failed_removal_leaves_dotgit_and_recover_works() {
    r38_delete_worktree(Planting::AllThree);
}

/// R38 `.git`-last, `delete-worktree`, discriminating variant (see the
/// `delete-branch` one): only the names listing after `.git` are undeletable.
#[test]
fn r38_delete_worktree_dotgit_survives_when_only_later_listed_entries_are_locked() {
    r38_delete_worktree(Planting::OnlyAfterDotgit);
}

fn r38_delete_worktree(which: Planting) {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_file(fx.repo_path(), ".gitignore", LOCKED_IGNORE, "ignore #1");
    let wt = fx.detached("det", "main");
    let reg = fx.reg_dir(&wt);
    let rec = fx.recorded(&wt);
    let (locked, _guards) = plant_undeletable(&wt, which);
    assert!(
        fx.git_out(&wt, &["status", "--porcelain"]).is_empty(),
        "inconclusive: precondition — the worktree must be clean (the planted dirs are ignored)"
    );

    let out = fx.delete_worktree(&wt);
    assert_dotgit_last_then_recover(&fx, &out, &wt, &rec, &reg, &locked);
}

/// R37 criterion (M3), `delete-branch` — the step-(1)-seeded failure test run
/// on a fixture R36 proves by patch-equivalence (S-DEL-7's three cherry-picked
/// commits onto an advanced `main`), with a real undeletable ignored
/// `target/locked/` (mode `555`) as the black-box stand-in for the seed. The
/// outcome is identical to S-DEL-15's ancestry-path one: exit 4, the same
/// identifier, and exactly R7's first line plus R44's five lines in order;
/// the removal order does not depend on which conjunct proved the branch landed.
#[test]
fn r37_step_one_failure_on_a_patch_equivalence_branch_is_the_same_exit_4() {
    assert_not_root();
    let fx = Fx::new();
    fx.commit_file(
        fx.repo_path(),
        ".gitignore",
        "target/\n",
        "ignore target #1",
    );
    let wt = fx.branch_with_worktree("feat", "wt");
    fx.commit_file(&wt, "a.txt", "one\n", "feat: a #2");
    fx.commit_file(&wt, "b.txt", "two\n", "feat: b #2");
    fx.commit_file(&wt, "c.txt", "three\n", "feat: c #2");
    let shas: Vec<String> = fx
        .git_out(&wt, &["rev-list", "--reverse", "main..feat"])
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(shas.len(), 3, "fixture: three branch-side commits");
    fx.commit_file(
        fx.repo_path(),
        "unrelated.txt",
        "trunk\n",
        "chore: trunk #9",
    );
    for sha in &shas {
        fx.git(fx.repo_path(), &["cherry-pick", sha]);
    }
    let (is_ancestor, _, _) = fx.git_try(
        fx.repo_path(),
        &["merge-base", "--is-ancestor", "feat", "main"],
    );
    assert!(
        !is_ancestor,
        "fixture: feat must NOT be an ancestor of main"
    );
    let (_, cherry, _) = fx.git_try(fx.repo_path(), &["cherry", "main", "feat"]);
    let marks: Vec<char> = cherry.lines().filter_map(|l| l.chars().next()).collect();
    assert_eq!(
        marks,
        vec!['-', '-', '-'],
        "fixture: every branch commit must be patch-equivalent to a main commit"
    );

    let tip = fx.git_out(fx.repo_path(), &["rev-parse", "refs/heads/feat"]);
    let rec = fx.recorded(&wt);
    let reg = fx.reg_dir(&wt);
    let locked = wt.join("target/locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("f"), "x").unwrap();
    let _guard = RestoreMode::chmod(&locked, 0o755, 0o555);
    assert!(
        fx.git_out(&wt, &["status", "--porcelain"]).is_empty(),
        "inconclusive: precondition — the worktree must be clean (target/ ignored)"
    );

    let out = fx.delete_branch("feat");
    assert_eq!(out.code, 4, "{}", out.dump());
    let lines = out.stderr_lines();
    assert!(
        out.first_line().starts_with("worktree-remove-failed:")
            && out.first_line().contains("target/locked"),
        "first line must be worktree-remove-failed naming target/locked\n{}",
        out.dump()
    );
    assert_eq!(
        lines.len(),
        6,
        "first line plus exactly R44's five lines\n{}",
        out.dump()
    );
    assert_eq!(
        lines.get(1).cloned(),
        Some(format!("directory: {rec} not completed")),
        "{}",
        out.dump()
    );
    assert!(
        lines
            .get(2)
            .and_then(|l| l.strip_prefix("registration: "))
            .and_then(|l| l.strip_suffix(" intact"))
            .is_some_and(|p| same_path(p, &reg)),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines.get(3).cloned(),
        Some(format!("tip: {tip}")),
        "{}",
        out.dump()
    );
    assert_eq!(
        lines.get(4).cloned(),
        Some(format!("current: {tip}")),
        "{}",
        out.dump()
    );
    assert!(
        lines.get(5).is_some_and(|l| {
            l.starts_with("recover: git -C ") && l.contains(" worktree remove --force ")
        }),
        "{}",
        out.dump()
    );
    assert_eq!(out.stdout, "", "stdout must be empty on failure");
    assert!(wt.exists(), "worktree directory must still exist");
    assert!(reg.exists(), "registration must still exist");
    assert_eq!(
        fx.git_out(fx.repo_path(), &["rev-parse", "refs/heads/feat"]),
        tip,
        "branch ref must be intact"
    );
}
