#![expect(
    clippy::unwrap_used,
    reason = "test fixtures; a broken fixture should panic, not propagate"
)]

//! Black-box proof against the BUILT `puck` binary that `upstream drift`
//! speaks only inside puck-plugin, identified by the repository's own
//! `plugin-public/.claude-plugin/plugin.json` and never by directory name
//! (#3994). Self-authored alongside the implementation, not a red-phase suite.

mod support;

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use tempfile::TempDir;
use upstream_core::version_probe::{PROBE_TIMEOUT_OVERRIDE_VAR, TEST_PROBE_TIMEOUT_MS};

const MANIFEST: &str = "plugin-public/.claude-plugin/plugin.json";

/// A manifest naming this plugin, with the name `build.rs` read from the
/// real manifest (#4025) rather than a literal.
fn plugin_manifest() -> String {
    format!(r#"{{"name":"{}"}}"#, env!("PUCK_PLUGIN_NAME"))
}

struct Env {
    _dir: TempDir,
    state: PathBuf,
    changelog: PathBuf,
    claude: PathBuf,
    root: PathBuf,
}

impl Env {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().to_path_buf();
        let claude = root.join("claude");
        std::fs::write(&claude, "#!/bin/sh\nprintf '2.1.1 (Claude Code)\\n'\n").unwrap();
        std::fs::set_permissions(&claude, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let state = root.join("state");
        std::fs::create_dir(&state).unwrap();
        Self {
            changelog: root.join("changelog.md"),
            state,
            claude,
            root,
            _dir: dir,
        }
    }

    /// A git repository at `<tmp>/<name>`, with `manifest` at the identity path if given.
    fn repo(&self, name: &str, manifest: Option<&str>) -> PathBuf {
        let dir = self.root.join(name);
        std::fs::create_dir(&dir).unwrap();
        git2::Repository::init(&dir).unwrap();
        if let Some(body) = manifest {
            write(&dir.join(MANIFEST), body);
        }
        dir
    }

    fn drift(&self, payload: &serde_json::Value, process_cwd: &Path) -> (i32, String) {
        let home = self.root.join(".puck-home");
        let out = Command::from_std(support::puck(Some(&home), true))
            .env(PROBE_TIMEOUT_OVERRIDE_VAR, TEST_PROBE_TIMEOUT_MS)
            .current_dir(process_cwd)
            .args(["upstream", "drift", "--state-dir"])
            .arg(&self.state)
            .arg("--changelog")
            .arg(&self.changelog)
            .arg("--claude-bin")
            .arg(&self.claude)
            .write_stdin(payload.to_string())
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stdout).unwrap(),
        )
    }
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn session_start(cwd: &Path) -> serde_json::Value {
    serde_json::json!({"hook_event_name": "SessionStart", "cwd": cwd})
}

fn assert_drift_notice(code: i32, stdout: &str) {
    assert_eq!(code, 0);
    assert!(
        !stdout.trim().is_empty(),
        "a drift notice was expected, got silence"
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim_end()).unwrap();
    assert_eq!(
        v.pointer("/hookSpecificOutput/hookEventName").unwrap(),
        "SessionStart"
    );
    assert!(
        !stdout.contains("could not decide"),
        "a real drift notice was expected, got the undecidable one: {stdout}"
    );
    // A main checkout, not a lane and not the lane-detection-failed variant.
    for absent in ["could not tell", "lane worktree"] {
        assert!(
            !stdout.contains(absent),
            "a main-checkout notice was expected, found {absent:?}: {stdout}"
        );
    }
    assert!(
        stdout.contains("CLAUDE CODE UPSTREAM: reason="),
        "the real drift notice was expected: {stdout}"
    );
}

#[test]
fn identity_repo_with_any_directory_name_gets_the_drift_notice() {
    let env = Env::new();
    let repo = env.repo("totally-unrelated-name", Some(&plugin_manifest()));
    let (code, out) = env.drift(&session_start(&repo), &env.root);
    assert_drift_notice(code, &out);
}

#[test]
fn subdirectory_cwd_of_the_identity_repo_gets_the_drift_notice() {
    let env = Env::new();
    let repo = env.repo("r", Some(&plugin_manifest()));
    let sub = repo.join("cmd/puck");
    std::fs::create_dir_all(&sub).unwrap();
    let (code, out) = env.drift(&session_start(&sub), &env.root);
    assert_drift_notice(code, &out);
}

#[test]
fn payload_without_cwd_falls_back_to_the_process_cwd() {
    let env = Env::new();
    let repo = env.repo("r", Some(&plugin_manifest()));
    let (code, out) = env.drift(
        &serde_json::json!({"hook_event_name": "SessionStart"}),
        &repo,
    );
    assert_drift_notice(code, &out);
}

#[test]
fn repo_named_puck_plugin_without_the_manifest_is_silent() {
    let env = Env::new();
    let repo = env.repo("puck-plugin", None);
    let (code, out) = env.drift(&session_start(&repo), &env.root);
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn manifest_naming_another_plugin_is_silent() {
    let env = Env::new();
    let repo = env.repo("puck-plugin", Some(r#"{"name":"someone-elses"}"#));
    let (code, out) = env.drift(&session_start(&repo), &env.root);
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn directory_outside_any_git_repository_is_silent() {
    let env = Env::new();
    let plain = env.root.join("plain");
    write(&plain.join(MANIFEST), &plugin_manifest());
    let (code, out) = env.drift(&session_start(&plain), &env.root);
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn nonexistent_cwd_is_silent() {
    let env = Env::new();
    let (code, out) = env.drift(&session_start(Path::new("/nonexistent/nope")), &env.root);
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn malformed_manifest_inside_a_repo_is_a_visible_notice_not_silence() {
    let env = Env::new();
    let repo = env.repo("r", Some("{ not json"));
    let (code, out) = env.drift(&session_start(&repo), &env.root);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(out.trim_end()).unwrap();
    let sys = v.pointer("/systemMessage").unwrap().as_str().unwrap();
    let ctx = v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert_eq!(
        v.pointer("/hookSpecificOutput/hookEventName").unwrap(),
        "SessionStart"
    );
    assert_eq!(sys, ctx);
    assert!(
        sys.contains("could not decide whether this repository is the puck source repository"),
        "{sys}"
    );
    assert!(sys.contains("not valid JSON"), "{sys}");
}

#[test]
fn manifest_without_a_name_inside_a_repo_is_a_visible_notice() {
    let env = Env::new();
    let repo = env.repo("r", Some(r#"{"version":"1"}"#));
    let (code, out) = env.drift(&session_start(&repo), &env.root);
    assert_eq!(code, 0);
    assert!(out.contains("could not decide"), "{out}");
}

/// Commits the identity manifest so a linked worktree checks it out too.
fn commit_manifest(repo_dir: &Path) {
    let repo = git2::Repository::open(repo_dir).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(MANIFEST)).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = git2::Signature::now("t", "t@example.invalid").unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "manifest", &tree, &[])
        .unwrap();
}

/// A linked worktree `<tmp>/<lane>` of `main`, which must have a commit.
fn add_lane(env: &Env, main: &Path, lane: &str) -> PathBuf {
    let path = env.root.join(lane);
    git2::Repository::open(main)
        .unwrap()
        .worktree(lane, &path, None)
        .unwrap();
    path
}

/// #4132: the review belongs to the main checkout's session.
#[test]
fn main_checkout_that_has_a_lane_still_gets_the_drift_notice() {
    let env = Env::new();
    let main = env.repo("main-co", Some(&plugin_manifest()));
    commit_manifest(&main);
    add_lane(&env, &main, "router");
    let (code, out) = env.drift(&session_start(&main), &env.root);
    assert_drift_notice(code, &out);
}

#[test]
fn lane_worktree_gets_only_a_pointer_line_naming_the_lane() {
    let env = Env::new();
    let main = env.repo("main-co", Some(&plugin_manifest()));
    commit_manifest(&main);
    let lane = add_lane(&env, &main, "router");
    assert!(
        lane.join(MANIFEST).is_file(),
        "fixture: lane holds the manifest"
    );
    let (code, out) = env.drift(&session_start(&lane), &env.root);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(out.trim_end()).unwrap();
    let line = v["systemMessage"].as_str().unwrap();
    assert_eq!(
        line,
        v["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
    );
    assert_eq!(
        line,
        "puck upstream drift: this is the lane worktree 'router'; the Claude Code upstream-changelog review belongs to the main checkout's session."
    );
}

#[test]
fn subdirectory_of_a_lane_is_still_a_lane() {
    let env = Env::new();
    let main = env.repo("main-co", Some(&plugin_manifest()));
    commit_manifest(&main);
    let lane = add_lane(&env, &main, "router");
    let sub = lane.join("plugin-public");
    let (code, out) = env.drift(&session_start(&sub), &env.root);
    assert_eq!(code, 0);
    assert!(out.contains("lane worktree 'router'"), "{out}");
}

/// A `--separate-git-dir` checkout keeps its git dir elsewhere but is still
/// the main checkout: git-dir == git-common-dir.
#[test]
fn separate_git_dir_main_checkout_gets_the_drift_notice() {
    let env = Env::new();
    let work = env.root.join("sep-work");
    let gitdir = env.root.join("sep-gitdir");
    std::fs::create_dir(&work).unwrap();
    let mut opts = git2::RepositoryInitOptions::new();
    opts.workdir_path(&work).unwrap();
    let repo = git2::Repository::init_opts(&gitdir, &opts).unwrap();
    // libgit2 records `core.worktree`; `git init --separate-git-dir` does not.
    // Drop it so the layout is the git CLI's, where the work tree is known only
    // from the `.git` pointer file.
    repo.config().unwrap().remove("core.worktree").unwrap();
    write(&work.join(MANIFEST), &plugin_manifest());
    assert!(
        work.join(".git").is_file(),
        "fixture: .git is a pointer file"
    );
    let (code, out) = env.drift(&session_start(&work), &env.root);
    assert_drift_notice(code, &out);
}
