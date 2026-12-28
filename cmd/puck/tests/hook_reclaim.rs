// Same carve-out as `skill_check_markers.rs`: clippy.toml's allow-unwrap-in-tests
// covers #[test] fns, not these fixture helpers.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for puck hook reclaim-agent-target (#3992)"
)]

//! Seeded-violation pins, against the BUILT `puck` binary, for the SubagentStop
//! hook that deletes a finished agent worktree's `target/` (#3976, #3992). A
//! port of `scripts/test-reclaim-agent-target.py` (retired with the script):
//! real `git` in throwaway repos with real linked worktrees, real `lsof`
//! against really-open files, no mocks. The injected-seam cases (device
//! compare, delete failure, probe errors) live beside the code in
//! `cmd/puck/hook_reclaim.rs`.
//!
//! Hazards this file is built around:
//! - The test process itself runs inside a LIVE agent worktree
//!   (`.claude/worktrees/agent-*`), so every `puck` spawn pins `current_dir` to a
//!   tempdir, every payload names a fixture worktree, and the agent id is never
//!   a real one.
//! - Spawns with pipes take `SPAWN` so a pipe end is not inherited by a child
//!   forked on a sibling test thread (which would hold an orphan's stdout open).
//!
//! Case map (Python case -> test): happy path `happy_path_*`; subdirectory cwd
//! `subdirectory_cwd_*`; primary checkout `primary_checkout_*`; non-agent linked
//! tree `non_agent_*`; other agent's id `other_agents_id_*`; target not ignored
//! `target_not_ignored_*`; tracked file `tracked_file_*`; symlink `symlinked_*`;
//! cargo lock held `cargo_lock_*`; process cwd inside `process_with_cwd_*`;
//! cwd != resolved tree `cwd_outside_*`; agent_id `"..\n"` `agent_id_with_*`;
//! bad payloads `bad_payload_*` / `unparseable_*`; exhausted/hung probes
//! `exhausted_budget_*` / `hung_lsof_*`; lsof failure `lsof_failure_*`.
//! NEW here: `cargo_target_dir_*` (a build in another tree pointing
//! `CARGO_TARGET_DIR` at this one) and `own_process_cwd_*` (replaces Python's
//! in-process `chdir`, which does not port: cwd is process-global).

mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tempfile::TempDir;

const AGENT: &str = "abc123def4567890";
/// What cargo writes into every `target/` it creates; the hook requires it.
const CARGO_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by cargo.\n";
static SPAWN: Mutex<()> = Mutex::new(());

fn spawn_guard() -> std::sync::MutexGuard<'static, ()> {
    SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Fx {
    _tmp: TempDir,
    base: PathBuf,
}

impl Fx {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir(base.join("home")).unwrap();
        Self { _tmp: tmp, base }
    }

    fn git(&self, dir: &Path, args: &[&str]) {
        let _g = spawn_guard();
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("HOME", self.base.join("home"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo(&self, name: &str, ignore_target: bool) -> PathBuf {
        let repo = self.base.join(name);
        std::fs::create_dir(&repo).unwrap();
        self.git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(
            repo.join(".gitignore"),
            if ignore_target { "/target/\n" } else { "" },
        )
        .unwrap();
        std::fs::write(repo.join("f.txt"), "x\n").unwrap();
        self.git(&repo, &["add", "-A"]);
        self.git(&repo, &["commit", "-qm", "init"]);
        repo
    }

    /// A linked worktree at `<repo>/.claude/worktrees/<name>` with a keep.txt and
    /// (optionally) a target/ holding a blob and a `debug/.cargo-lock`.
    fn worktree(&self, repo: &Path, name: &str, with_target: bool) -> PathBuf {
        let wt = repo.join(".claude/worktrees").join(name);
        self.git(
            repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("b-{name}"),
                wt.to_str().unwrap(),
            ],
        );
        let wt = std::fs::canonicalize(wt).unwrap();
        std::fs::write(wt.join("keep.txt"), "keep\n").unwrap();
        if with_target {
            std::fs::create_dir_all(wt.join("target/debug")).unwrap();
            std::fs::write(wt.join("target/debug/blob"), vec![b'0'; 100_000]).unwrap();
            std::fs::write(wt.join("target/debug/.cargo-lock"), "").unwrap();
            std::fs::write(wt.join("target/CACHEDIR.TAG"), CARGO_TAG).unwrap();
        }
        wt
    }

    fn agent_worktree(&self, dir: &str) -> PathBuf {
        let repo = self.repo(dir, true);
        self.worktree(&repo, &format!("agent-{AGENT}"), true)
    }

    fn puck(
        &self,
        stdin: &str,
        extra_args: &[&str],
        path_prefix: Option<&Path>,
        cwd: Option<&Path>,
    ) -> Output {
        let _g = spawn_guard();
        let mut cmd = support::puck(Some(&self.base.join("home")), true);
        cmd.args(["hook", "reclaim-agent-target"])
            .args(extra_args)
            .current_dir(cwd.unwrap_or(&self.base))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(prefix) = path_prefix {
            let old = std::env::var("PATH").unwrap_or_default();
            cmd.env("PATH", format!("{}:{old}", prefix.display()));
        }
        let mut child = cmd.spawn().unwrap();
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), stdin.as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    }

    fn reclaim(&self, payload: &serde_json::Value) -> Output {
        self.puck(&payload.to_string(), &[], None, None)
    }

    /// Backgrounds ONE long-lived process via a shell that then exits, so the
    /// child is reparented (not our descendant); returns its pid.
    fn orphan(&self, snippet: &str, cwd: Option<&Path>, env: &[(&str, &Path)]) -> u32 {
        let _g = spawn_guard();
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", snippet])
            .current_dir(cwd.unwrap_or(&self.base));
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success());
        let pid = String::from_utf8(out.stdout)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        std::thread::sleep(Duration::from_millis(300)); // let it exec / open its file
        pid
    }
}

fn kill(pid: u32) {
    let _g = spawn_guard();
    Command::new("kill")
        .args(["-9", &pid.to_string()])
        .output()
        .unwrap();
}

fn payload(cwd: &Path, agent_id: &str) -> serde_json::Value {
    serde_json::json!({"hook_event_name": "SubagentStop", "cwd": cwd, "agent_id": agent_id, "agent_type": "x"})
}

fn notice(out: &Output) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    Some(v.get("systemMessage")?.as_str()?.to_owned())
}

fn expect_silent(name: &str, out: &Output) {
    assert_eq!(out.status.code(), Some(0), "{name}");
    assert!(
        out.stdout.is_empty(),
        "{name}: stdout {:?}",
        String::from_utf8_lossy(&out.stdout)
    );
}

fn expect_refused(name: &str, out: &Output, target: &Path, needle: &str) {
    assert_eq!(out.status.code(), Some(0), "{name}: must exit 0");
    let msg = notice(out);
    assert!(
        msg.is_some(),
        "{name}: no notice, stdout {:?}",
        String::from_utf8_lossy(&out.stdout)
    );
    let msg = msg.unwrap();
    assert!(msg.contains(needle), "{name}: {msg:?} lacks {needle:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("reclaim-agent-target:"),
        "{name}: stderr"
    );
    assert!(target.exists(), "{name}: target/ was deleted");
}

// ── happy paths ──────────────────────────────────────────────────────────────

#[test]
fn happy_path_deletes_only_target_and_leaves_the_worktree_registered() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let out = fx.reclaim(&payload(&wt, AGENT));
    assert_eq!(out.status.code(), Some(0));
    assert!(!wt.join("target").exists());
    assert_eq!(
        std::fs::read_to_string(wt.join("keep.txt")).unwrap(),
        "keep\n"
    );
    assert!(wt.join(".git").exists());
    let listing = Command::new("git")
        .current_dir(wt.parent().unwrap())
        .args(["worktree", "list"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&listing.stdout).contains(wt.to_str().unwrap()));
    assert!(notice(&out).unwrap().contains("deleted ignored"));
    assert!(
        String::from_utf8_lossy(&out.stderr).is_empty(),
        "a reclaim is not a refusal: no stderr"
    );
}

#[test]
fn subdirectory_cwd_still_reclaims() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    std::fs::create_dir(wt.join("sub")).unwrap();
    fx.reclaim(&payload(&wt.join("sub"), AGENT));
    assert!(!wt.join("target").exists());
}

#[test]
fn own_process_cwd_inside_the_worktree_does_not_block_reclaim() {
    // The hook is spawned by the harness with cwd = the agent's worktree, so
    // the cwd probe must exclude the hook's own process and the lsof it starts.
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let out = fx.puck(&payload(&wt, AGENT).to_string(), &[], None, Some(&wt));
    assert_eq!(out.status.code(), Some(0));
    assert!(!wt.join("target").exists(), "{:?}", notice(&out));
}

// ── resolution: which worktree, which stops are silent ───────────────────────

#[test]
fn primary_checkout_is_untouched_and_silent() {
    let fx = Fx::new();
    let repo = fx.repo("c", true);
    std::fs::create_dir(repo.join("target")).unwrap();
    std::fs::write(repo.join("target/blob"), "p").unwrap();
    let out = fx.reclaim(&payload(&repo, AGENT));
    expect_silent("primary", &out);
    assert!(repo.join("target/blob").exists());
}

#[test]
fn unlinked_checkout_at_an_agent_shaped_path_is_refused_untouched() {
    let fx = Fx::new();
    let shaped = fx
        .base
        .join("shaped/.claude/worktrees")
        .join(format!("agent-{AGENT}"));
    std::fs::create_dir_all(&shaped).unwrap();
    fx.git(&shaped, &["init", "-q", "-b", "main"]);
    std::fs::write(shaped.join(".gitignore"), "/target/\n").unwrap();
    std::fs::create_dir(shaped.join("target")).unwrap();
    std::fs::write(shaped.join("target/blob"), "p").unwrap();
    let out = fx.reclaim(&payload(&shaped, AGENT));
    expect_refused(
        "unlinked agent-shaped",
        &out,
        &shaped.join("target"),
        "agent-shaped",
    );
}

#[test]
fn non_agent_linked_worktree_is_untouched_and_silent() {
    let fx = Fx::new();
    let repo = fx.repo("c", true);
    let hand = fx.worktree(&repo, "handcut", true);
    let out = fx.reclaim(&payload(&hand, AGENT));
    expect_silent("non-agent worktree", &out);
    assert!(hand.join("target").exists());
}

#[test]
fn other_agents_id_is_refused_while_the_owner_is_in_the_path() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let out = fx.reclaim(&payload(&wt, "zzzzzzzzzzzz9999"));
    expect_refused("other agent's id", &out, &wt.join("target"), "agent-shaped");
}

#[test]
fn agent_named_worktree_outside_dot_claude_is_untouched_and_silent() {
    let fx = Fx::new();
    let repo = fx.repo("m", true);
    let plain = repo.join("worktrees").join(format!("agent-{AGENT}"));
    fx.git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "b-plain",
            plain.to_str().unwrap(),
        ],
    );
    let plain = std::fs::canonicalize(plain).unwrap();
    std::fs::create_dir_all(plain.join("target/debug")).unwrap();
    std::fs::write(plain.join("target/debug/blob"), "p").unwrap();
    let out = fx.reclaim(&payload(&plain, AGENT));
    expect_silent("outside .claude/worktrees", &out);
    assert!(plain.join("target/debug/blob").exists());
}

#[test]
fn cwd_outside_the_resolved_worktree_is_refused() {
    // agent_id resolves the worktree; cwd is only the cross-check.
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let repo = wt
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let out = fx.reclaim(&payload(&repo, AGENT));
    expect_refused(
        "cwd is the primary",
        &out,
        &wt.join("target"),
        "not inside it",
    );
}

#[test]
fn no_target_directory_is_silent() {
    let fx = Fx::new();
    let repo = fx.repo("a", true);
    let wt = fx.worktree(&repo, &format!("agent-{AGENT}"), false);
    expect_silent("no target", &fx.reclaim(&payload(&wt, AGENT)));
}

// ── target preconditions ─────────────────────────────────────────────────────

#[test]
fn target_not_ignored_is_refused() {
    let fx = Fx::new();
    let repo = fx.repo("d", false);
    let wt = fx.worktree(&repo, &format!("agent-{AGENT}"), true);
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused("not ignored", &out, &wt.join("target"), "does not confirm");
}

#[test]
fn tracked_file_inside_target_is_refused() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("e");
    fx.git(&wt, &["add", "-f", "target/debug/blob"]);
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused("tracked file inside", &out, &wt.join("target"), "tracked");
}

#[test]
fn symlinked_target_is_refused_and_its_destination_untouched() {
    let fx = Fx::new();
    let repo = fx.repo("f", true);
    let wt = fx.worktree(&repo, &format!("agent-{AGENT}"), false);
    let elsewhere = fx.base.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("precious"), "keep").unwrap();
    std::os::unix::fs::symlink(&elsewhere, wt.join("target")).unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused("symlink", &out, &wt.join("target"), "symlink");
    assert!(elsewhere.join("precious").exists());
}

// ── nested targets (#4542): a workspace root below the worktree root ─────────

const NESTED: &str = "repo-a/target";

/// A worktree with NO root `target/`, so only a nested one can be reclaimed.
fn bare_agent_worktree(fx: &Fx, dir: &str) -> PathBuf {
    let repo = fx.repo(dir, true);
    fx.worktree(&repo, &format!("agent-{AGENT}"), false)
}

/// A cargo-shaped `<wt>/<rel>` (rel ends in `target`), plus source files beside
/// it that must survive. `ignored` writes the parent's `.gitignore`.
fn nested_target(wt: &Path, rel: &str, ignored: bool) -> PathBuf {
    let target = wt.join(rel);
    let parent = target.parent().unwrap();
    std::fs::create_dir_all(target.join("debug")).unwrap();
    std::fs::write(target.join("debug/blob"), vec![b'0'; 100_000]).unwrap();
    std::fs::write(target.join("debug/.cargo-lock"), "").unwrap();
    std::fs::write(target.join("CACHEDIR.TAG"), CARGO_TAG).unwrap();
    std::fs::write(parent.join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::create_dir_all(parent.join("src")).unwrap();
    std::fs::write(parent.join("src/main.rs"), "fn main() {}\n").unwrap();
    if ignored {
        std::fs::write(parent.join(".gitignore"), "/target/\n").unwrap();
    }
    target
}

/// [`nested_target`] with its manifest in the worktree's git index, which is how
/// the hook finds it.
fn tracked_nested(fx: &Fx, wt: &Path, rel: &str, ignored: bool) -> PathBuf {
    let target = nested_target(wt, rel, ignored);
    let manifest = target.parent().unwrap().join("Cargo.toml");
    fx.git(wt, &["add", manifest.to_str().unwrap()]);
    target
}

#[test]
fn nested_target_is_deleted_and_its_siblings_stay() {
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n1");
    let target = tracked_nested(&fx, &wt, NESTED, true);
    let out = fx.reclaim(&payload(&wt, AGENT));
    assert_eq!(out.status.code(), Some(0));
    assert!(!target.exists(), "{:?}", notice(&out));
    for kept in ["Cargo.toml", "src/main.rs", ".gitignore"] {
        assert!(wt.join("repo-a").join(kept).exists(), "{kept} was deleted");
    }
    assert!(wt.join("keep.txt").exists());
    assert!(notice(&out).unwrap().contains(target.to_str().unwrap()));
}

#[test]
fn root_and_nested_targets_are_each_reported_by_path() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("n2");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let out = fx.reclaim(&payload(&wt, AGENT));
    assert!(!wt.join("target").exists() && !nested.exists());
    let msg = notice(&out).unwrap();
    for gone in [wt.join("target"), nested] {
        assert!(
            msg.contains(&format!("deleted ignored {}", gone.display())),
            "{msg:?} lacks {gone:?}"
        );
    }
    assert!(
        String::from_utf8_lossy(&out.stderr).is_empty(),
        "two reclaims are not a refusal"
    );
}

#[test]
fn a_partial_result_names_the_reclaimed_path_and_the_refused_one() {
    // Root target is free; the nested one has a lock held. The stop must not
    // lose either fact.
    let fx = Fx::new();
    let wt = fx.agent_worktree("n3");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let holder = fx.orphan(
        &format!(
            "(exec 9<'{}'; exec sleep 60) >/dev/null 2>&1 & echo $!",
            nested.join("debug/.cargo-lock").display()
        ),
        None,
        &[],
    );
    let out = fx.reclaim(&payload(&wt, AGENT));
    kill(holder);
    assert_eq!(out.status.code(), Some(0), "must exit 0");
    let msg = notice(&out).unwrap();
    assert!(
        msg.contains(&format!("deleted ignored {}", wt.join("target").display())),
        "{msg:?}"
    );
    assert!(
        msg.contains("hold cargo lock files") && msg.contains(nested.to_str().unwrap()),
        "{msg:?}"
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("reclaim-agent-target:"));
    assert!(!wt.join("target").exists(), "the free target was reclaimed");
    assert!(nested.exists(), "the held target was kept");
}

#[test]
fn nested_target_with_a_lock_held_is_refused() {
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n4");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let holder = fx.orphan(
        &format!(
            "(exec 9<'{}'; exec sleep 60) >/dev/null 2>&1 & echo $!",
            nested.join("debug/.cargo-lock").display()
        ),
        None,
        &[],
    );
    let out = fx.reclaim(&payload(&wt, AGENT));
    kill(holder);
    expect_refused("nested lock held", &out, &nested, "hold cargo lock files");
}

#[test]
fn process_with_cwd_beside_a_nested_target_blocks_reclaim() {
    // Cargo runs with cwd = the workspace root, which is below the worktree
    // root; the cwd probe must still see it.
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n5");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let sleeper = fx.orphan(
        "sleep 60 >/dev/null 2>&1 & echo $!",
        Some(&wt.join("repo-a/src")),
        &[],
    );
    let out = fx.reclaim(&payload(&wt, AGENT));
    kill(sleeper);
    expect_refused("nested cwd inside", &out, &nested, "cwd inside");
}

#[test]
fn nested_target_not_ignored_is_refused() {
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n6");
    let nested = tracked_nested(&fx, &wt, NESTED, false);
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused("nested not ignored", &out, &nested, "does not confirm");
}

#[test]
fn tracked_file_inside_a_nested_target_is_refused() {
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n7");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    fx.git(&wt, &["add", "-f", "repo-a/target/debug/blob"]);
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused("nested tracked file", &out, &nested, "tracked");
}

#[test]
fn nested_symlinked_target_is_refused_and_its_destination_untouched() {
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n8");
    let elsewhere = fx.base.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("precious"), "keep").unwrap();
    std::fs::write(elsewhere.join("CACHEDIR.TAG"), CARGO_TAG).unwrap();
    std::fs::create_dir(wt.join("repo-a")).unwrap();
    std::fs::write(wt.join("repo-a/.gitignore"), "/target\n").unwrap();
    std::fs::write(wt.join("repo-a/Cargo.toml"), "[workspace]\n").unwrap();
    fx.git(&wt, &["add", "repo-a/Cargo.toml"]);
    std::os::unix::fs::symlink(&elsewhere, wt.join(NESTED)).unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused("nested symlink", &out, &wt.join(NESTED), "symlink");
    assert!(elsewhere.join("precious").exists());
}

#[test]
fn nested_directory_named_target_without_the_cargo_tag_is_refused_with_a_notice() {
    // A tracked manifest beside it makes it a candidate; no tag, so it stays.
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n9");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    std::fs::remove_file(nested.join("CACHEDIR.TAG")).unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused(
        "untagged nested target",
        &out,
        &nested,
        "repo-a/target/ is not a cargo cache dir",
    );
}

#[test]
fn nested_target_beside_an_untracked_manifest_is_not_reclaimed() {
    // The stated cost of finding candidates through the index: disk, not data.
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n10");
    let nested = nested_target(&wt, NESTED, true);
    expect_silent("untracked manifest", &fx.reclaim(&payload(&wt, AGENT)));
    assert!(nested.exists());
}

#[test]
fn target_inside_a_nested_git_repository_is_left_alone() {
    // The nested repository's manifests are not in THIS index.
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n11");
    let inner = wt.join("vendored");
    std::fs::create_dir(&inner).unwrap();
    fx.git(&inner, &["init", "-q", "-b", "main"]);
    let dep = nested_target(&wt, "vendored/target", true);
    fx.git(&inner, &["add", "Cargo.toml"]);
    expect_silent("nested repository", &fx.reclaim(&payload(&wt, AGENT)));
    assert!(dep.exists());
}

#[test]
fn target_inside_a_nested_worktree_is_left_alone() {
    let fx = Fx::new();
    let repo = fx.repo("n12", true);
    let wt = fx.worktree(&repo, &format!("agent-{AGENT}"), false);
    fx.git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "b-inner",
            wt.join("inner").to_str().unwrap(),
        ],
    );
    let dep = nested_target(&wt, "inner/target", true);
    fx.git(&wt.join("inner"), &["add", "Cargo.toml"]);
    expect_silent("nested worktree", &fx.reclaim(&payload(&wt, AGENT)));
    assert!(dep.exists());
}

#[test]
fn a_tracked_manifest_directory_replaced_by_a_link_is_refused_and_the_destination_untouched() {
    // The index still names repo-a/Cargo.toml; the directory is now a link.
    let fx = Fx::new();
    let wt = bare_agent_worktree(&fx, "n16");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let elsewhere = fx.base.join("elsewhere-repo-a");
    std::fs::rename(wt.join("repo-a"), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, wt.join("repo-a")).unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused(
        "parent replaced by a link",
        &out,
        &nested,
        "resolves elsewhere",
    );
    assert!(elsewhere.join("target/debug/blob").exists());
}

#[test]
fn an_unreadable_index_leaves_the_root_target_with_a_notice() {
    // Falls back to the root candidate alone; its tracked-files guard cannot
    // read the index either and refuses. A nested target is silently skipped.
    let fx = Fx::new();
    let wt = fx.agent_worktree("n17");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let pointer = std::fs::read_to_string(wt.join(".git")).unwrap();
    let admin = PathBuf::from(pointer.trim().trim_start_matches("gitdir: "));
    std::fs::write(admin.join("index"), b"not an index at all").unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused(
        "garbage index",
        &out,
        &wt.join("target"),
        "index could not be read",
    );
    assert!(nested.exists(), "the nested target was never a candidate");
}

#[test]
fn a_refused_root_target_does_not_spare_or_block_a_free_nested_one() {
    // The other order from the lock-held partial result: root refused first.
    let fx = Fx::new();
    let wt = fx.agent_worktree("n14");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    fx.git(&wt, &["add", "-f", "target/debug/blob"]);
    let out = fx.reclaim(&payload(&wt, AGENT));
    assert_eq!(out.status.code(), Some(0));
    assert!(wt.join("target").exists(), "tracked root target kept");
    assert!(!nested.exists(), "{:?}", notice(&out));
    let msg = notice(&out).unwrap();
    assert!(msg.contains("target/ holds tracked files"), "{msg:?}");
    assert!(msg.contains(&format!("deleted ignored {}", nested.display())));
}

#[test]
fn a_busy_cwd_refusal_names_every_candidate_it_refuses() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("n15");
    let nested = tracked_nested(&fx, &wt, NESTED, true);
    let sleeper = fx.orphan("sleep 60 >/dev/null 2>&1 & echo $!", Some(&wt), &[]);
    let out = fx.reclaim(&payload(&wt, AGENT));
    kill(sleeper);
    assert_eq!(out.status.code(), Some(0));
    let msg = notice(&out).unwrap();
    for target in [wt.join("target"), nested.clone()] {
        assert!(
            msg.lines().any(|l| l.contains("cwd inside")
                && l.contains(&format!("leaving {}", target.display()))),
            "{msg:?} has no cwd line for {target:?}"
        );
    }
    assert!(wt.join("target").exists() && nested.exists());
}

// ── liveness ─────────────────────────────────────────────────────────────────

#[test]
fn cargo_lock_held_is_refused_for_either_profile_then_reclaims_once_released() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("g");
    std::fs::create_dir(wt.join("target/release")).unwrap();
    std::fs::write(wt.join("target/release/.cargo-lock"), "").unwrap();
    // Both lock files exist; only ONE is held. `lsof -t a b` exits 1 while
    // printing the pid in that case — both orderings are pinned.
    for profile in ["debug", "release"] {
        let lock = wt.join("target").join(profile).join(".cargo-lock");
        let holder = fx.orphan(
            &format!(
                "(exec 9<'{}'; exec sleep 60) >/dev/null 2>&1 & echo $!",
                lock.display()
            ),
            None,
            &[],
        );
        let out = fx.reclaim(&payload(&wt, AGENT));
        kill(holder);
        expect_refused(
            &format!("{profile} lock held"),
            &out,
            &wt.join("target"),
            "hold cargo lock files",
        );
    }
    std::thread::sleep(Duration::from_millis(300));
    fx.reclaim(&payload(&wt, AGENT));
    assert!(!wt.join("target").exists(), "lock released: now deleted");
}

#[test]
fn cargo_target_dir_build_in_another_tree_is_refused_by_the_lock_probe() {
    // A build whose cwd is in a DIFFERENT tree but whose CARGO_TARGET_DIR points
    // here holds this target's lock; the cwd probe cannot see it, the lock
    // probe must. The asserted reason is the lock one, so a cwd-probe refusal
    // cannot satisfy this test.
    let fx = Fx::new();
    let wt = fx.agent_worktree("g");
    let other_tree = fx.base.join("other-tree");
    std::fs::create_dir(&other_tree).unwrap();
    let target = wt.join("target");
    // Standard profile, a custom profile (`target/<profile>/`), and a
    // `--target <triple>` layout three levels down: the probe passes every
    // `.cargo-lock` it finds, not a fixed pair.
    for rel in [
        "debug/.cargo-lock",
        "myprofile/.cargo-lock",
        "x86_64-unknown-linux-gnu/release/.cargo-lock",
    ] {
        let lock = target.join(rel);
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, "").unwrap();
        let holder = fx.orphan(
            &format!(
                "(exec 9<\"$CARGO_TARGET_DIR/{rel}\"; exec sleep 60) >/dev/null 2>&1 & echo $!"
            ),
            Some(&other_tree),
            &[("CARGO_TARGET_DIR", &target)],
        );
        let out = fx.reclaim(&payload(&wt, AGENT));
        kill(holder);
        expect_refused(
            &format!("CARGO_TARGET_DIR elsewhere ({rel})"),
            &out,
            &target,
            "hold cargo lock files",
        );
    }
}

#[test]
fn ignored_target_without_the_cargo_tag_is_left_alone_with_a_notice() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    std::fs::remove_file(wt.join("target/CACHEDIR.TAG")).unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused(
        "no CACHEDIR.TAG",
        &out,
        &wt.join("target"),
        "target/ is not a cargo cache dir; left alone",
    );
}

#[test]
fn target_that_is_a_regular_file_is_refused() {
    let fx = Fx::new();
    let repo = fx.repo("f", true);
    let wt = fx.worktree(&repo, &format!("agent-{AGENT}"), false);
    std::fs::write(wt.join("target"), "not a dir").unwrap();
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused(
        "regular-file target",
        &out,
        &wt.join("target"),
        "symlink or not a directory",
    );
}

#[test]
fn same_agent_name_under_dot_claude_but_not_worktrees_is_silent() {
    let fx = Fx::new();
    let repo = fx.repo("o", true);
    let other = repo.join(".claude/other").join(format!("agent-{AGENT}"));
    fx.git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "b-other",
            other.to_str().unwrap(),
        ],
    );
    let other = std::fs::canonicalize(other).unwrap();
    std::fs::create_dir_all(other.join("target")).unwrap();
    std::fs::write(other.join("target/CACHEDIR.TAG"), CARGO_TAG).unwrap();
    expect_silent(
        "parent is not `worktrees`",
        &fx.reclaim(&payload(&other, AGENT)),
    );
    assert!(other.join("target").exists());
}

#[test]
fn process_with_cwd_inside_holds_no_lock_yet_blocks_reclaim_until_it_exits() {
    // e.g. a backgrounded `just ci` between cargo steps: no lock file open.
    let fx = Fx::new();
    let wt = fx.agent_worktree("i");
    let sleeper = fx.orphan("sleep 60 >/dev/null 2>&1 & echo $!", Some(&wt), &[]);
    let out = fx.reclaim(&payload(&wt, AGENT));
    kill(sleeper);
    expect_refused("cwd inside", &out, &wt.join("target"), "cwd inside");
    std::thread::sleep(Duration::from_millis(300));
    fx.reclaim(&payload(&wt, AGENT));
    assert!(!wt.join("target").exists(), "cwd holder gone: now deleted");
}

#[test]
fn process_with_cwd_in_a_subdirectory_blocks_reclaim() {
    // Live cargo test binaries run with cwd=<wt>/cmd/puck while the lock is free.
    let fx = Fx::new();
    let wt = fx.agent_worktree("k");
    std::fs::create_dir_all(wt.join("cmd/puck")).unwrap();
    let sleeper = fx.orphan(
        "sleep 60 >/dev/null 2>&1 & echo $!",
        Some(&wt.join("cmd/puck")),
        &[],
    );
    let out = fx.reclaim(&payload(&wt, AGENT));
    kill(sleeper);
    expect_refused(
        "cwd in subdirectory",
        &out,
        &wt.join("target"),
        "cwd inside",
    );
}

#[test]
fn lsof_failure_refuses_end_to_end() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let shims = fx.base.join("shims");
    std::fs::create_dir(&shims).unwrap();
    std::fs::write(shims.join("lsof"), "#!/bin/sh\nexit 2\n").unwrap();
    std::fs::set_permissions(
        shims.join("lsof"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let out = fx.puck(&payload(&wt, AGENT).to_string(), &[], Some(&shims), None);
    expect_refused(
        "lsof exit 2",
        &out,
        &wt.join("target"),
        "could not check for a running build",
    );
}

#[test]
fn hung_lsof_is_cut_off_by_the_budget_with_a_notice() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let shims = fx.base.join("shims");
    std::fs::create_dir(&shims).unwrap();
    std::fs::write(shims.join("lsof"), "#!/bin/sh\nsleep 30\n").unwrap();
    std::fs::set_permissions(
        shims.join("lsof"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let started = Instant::now();
    let out = fx.puck(
        &payload(&wt, AGENT).to_string(),
        &["--probe-budget", "2"],
        Some(&shims),
        None,
    );
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "took {:?}",
        started.elapsed()
    );
    expect_refused("hung lsof", &out, &wt.join("target"), "TimeoutExpired");
}

#[test]
fn exhausted_budget_refuses_before_any_probe_runs() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let out = fx.puck(
        &payload(&wt, AGENT).to_string(),
        &["--probe-budget", "0"],
        None,
        None,
    );
    expect_refused("budget 0", &out, &wt.join("target"), "TimeoutExpired");
}

// ── payloads ─────────────────────────────────────────────────────────────────

#[test]
fn unparseable_payloads_are_silent_and_delete_nothing() {
    // scripts/check-hooks.py requires silence on exactly `not json` and `{}`.
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    for (label, text) in [
        ("garbage", "not json at all\n"),
        ("empty", ""),
        ("array", "[1]"),
        ("object without event", "{}\n"),
    ] {
        let out = fx.puck(text, &[], None, None);
        expect_silent(label, &out);
        assert!(wt.join("target").exists(), "{label}");
    }
}

#[test]
fn bad_payloads_with_an_event_name_are_a_notice_and_delete_nothing() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("a");
    let target = wt.join("target");
    let good = payload(&wt, AGENT);
    let mutated = |key: &str, value: serde_json::Value| {
        let mut p = good.clone();
        p[key] = value;
        p
    };
    let without = |key: &str| {
        let mut p = good.clone();
        p.as_object_mut().unwrap().remove(key);
        p
    };
    for (label, p, needle) in [
        (
            "wrong event",
            mutated("hook_event_name", "Stop".into()),
            "not 'SubagentStop'",
        ),
        ("no cwd", without("cwd"), "absolute directory"),
        (
            "relative cwd",
            mutated("cwd", "relative/path".into()),
            "absolute directory",
        ),
        (
            "nonexistent cwd",
            mutated("cwd", "/nonexistent/nope".into()),
            "absolute directory",
        ),
        ("no agent_id", without("agent_id"), "malformed"),
        (
            "hostile agent_id",
            mutated("agent_id", "../../x".into()),
            "malformed",
        ),
        (
            "agent_id with trailing newline",
            mutated("agent_id", format!("{AGENT}\n").into()),
            "malformed",
        ),
        (
            "agent_id too short",
            mutated("agent_id", "abc".into()),
            "malformed",
        ),
    ] {
        expect_refused(
            &format!("bad payload ({label})"),
            &fx.reclaim(&p),
            &target,
            needle,
        );
    }
}

#[test]
fn cwd_that_is_not_in_a_git_work_tree_is_silent() {
    let fx = Fx::new();
    let plain = fx.base.join("plain");
    std::fs::create_dir(&plain).unwrap();
    expect_silent("not a repo", &fx.reclaim(&payload(&plain, AGENT)));
}

/// puck-home R21 / S-HOME-28 (`#4404`), the hook half: the agent worktree sits
/// under a path holding an ESC byte, which `lsof` prints as `^[`, so its listing
/// never names the root. With no holder at all, that zero is not yet an answer:
/// the hook exits 0 with a refusal notice (the decoded `systemMessage` says it
/// could not check for processes) and `target/` stands. Catches a probe that
/// reads "no record under the root" as "nobody holds it" and deletes `target/`.
/// The notice's rendering of the path is `#4369`'s, a later delivery, and is not
/// asserted here.
#[test]
fn an_agent_worktree_under_a_path_lsof_prints_differently_keeps_target_with_a_notice() {
    let fx = Fx::new();
    let wt = fx.agent_worktree("ho\u{1b}ld");
    let out = fx.reclaim(&payload(&wt, AGENT));
    expect_refused(
        "esc in the path",
        &out,
        &wt.join("target"),
        "could not check for processes",
    );
}

/// Warden's review of the lock and liveness build: the hook starts `ps`, `lsof`
/// and `df` by bare name, so an empty or relative `PATH` entry resolves them
/// against the process's working directory, which can be inside the agent's
/// worktree (an agent can plant files there). For each of those three tools, a
/// planted executable of that name in the worktree root writes a marker OUTSIDE
/// the tree; the hook runs with its cwd in the worktree and, in turn, an empty
/// first `PATH` entry and a `.` first. The marker must stay absent. A build that
/// resolves tools only from absolute entries passes. Red today: the planted
/// program runs and the marker appears, which is also the proof that the plant
/// is reachable. The run is bounded at 60 s and killed on the bound.
fn planted_tool_must_not_run(tool: &str) {
    let mut ran: Vec<String> = Vec::new();
    for (label, first) in [("empty entry", ""), ("relative entry", ".")] {
        let fx = Fx::new();
        let wt = fx.agent_worktree("a");
        let marker = fx.base.join(format!("marker-{tool}"));
        let planted = wt.join(tool);
        std::fs::write(
            &planted,
            format!("#!/bin/sh\ntouch '{}'\nexit 2\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(
            &planted,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let path = format!("{first}:/usr/bin:/bin:/usr/sbin:/sbin");
        let mut cmd = support::puck(Some(&fx.base.join("home")), true);
        cmd.args(["hook", "reclaim-agent-target"])
            .current_dir(&wt)
            .env_clear()
            .env("HOME", fx.base.join("home"))
            .env("PATH", &path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = {
            let _g = spawn_guard();
            cmd.spawn().unwrap()
        };
        std::io::Write::write_all(
            &mut child.stdin.take().unwrap(),
            payload(&wt, AGENT).to_string().as_bytes(),
        )
        .unwrap();
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() {
            let timed_out = started.elapsed() > Duration::from_secs(60);
            if timed_out {
                drop(child.kill());
                drop(child.wait());
            }
            assert!(
                !timed_out,
                "{tool}, {label}: the hook did not exit within 60s"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        drop(child.wait_with_output());
        if marker.exists() {
            ran.push(format!("{label} first on PATH ({path:?})"));
        }
    }
    assert!(
        ran.is_empty(),
        "the planted `{tool}` in the worktree ran with: {ran:?}"
    );
}

#[test]
fn a_planted_ps_in_the_worktree_is_not_run_via_an_empty_or_relative_path_entry() {
    planted_tool_must_not_run("ps");
}

#[test]
fn a_planted_lsof_in_the_worktree_is_not_run_via_an_empty_or_relative_path_entry() {
    planted_tool_must_not_run("lsof");
}

#[test]
fn a_planted_df_in_the_worktree_is_not_run_via_an_empty_or_relative_path_entry() {
    planted_tool_must_not_run("df");
}
