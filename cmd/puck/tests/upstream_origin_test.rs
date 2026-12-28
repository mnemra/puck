#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test fixtures; a broken fixture should panic, not propagate"
)]

//! Black-box proof against the BUILT `puck` binary of #3971 (spec Amendment
//! A3): `ack` records where it ran (`acked_from`), and `drift` — in
//! puck-plugin only — surfaces an ack that is not a recorded puck-plugin ack,
//! even when the versions match. Every repository, state directory and
//! `claude` stub is a temp fixture; nothing reaches the live stamp.
//! Self-authored alongside the implementation, not a red-phase suite.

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
const LIVE: &str = "2.1.1";

struct Env {
    _dir: TempDir,
    root: PathBuf,
    state: PathBuf,
    changelog: PathBuf,
    claude: PathBuf,
}

struct Run {
    status: i32,
    stdout: String,
    stderr: String,
}

impl Env {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        // Canonical, so a recorded root compares equal on macOS' symlinked tmp.
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let claude = root.join("claude");
        std::fs::write(
            &claude,
            format!("#!/bin/sh\nprintf '{LIVE} (Claude Code)\\n'\n"),
        )
        .unwrap();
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

    fn repo(&self, name: &str, manifest: Option<&str>) -> PathBuf {
        let dir = self.root.join(name);
        std::fs::create_dir(&dir).unwrap();
        git2::Repository::init(&dir).unwrap();
        if let Some(body) = manifest {
            let path = dir.join(MANIFEST);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        dir
    }

    fn puck_plugin(&self) -> PathBuf {
        self.repo("pp", Some(&plugin_manifest()))
    }

    fn stamp_path(&self) -> PathBuf {
        self.state.join("reviewed.json")
    }

    /// `acked_from` is the raw JSON text of the key's value, or `None` to omit it.
    fn seed_stamp(&self, schema: u64, reviewed: &str, acked_from: Option<&str>) {
        let tail = acked_from.map_or_else(String::new, |v| format!(r#","acked_from":{v}"#));
        std::fs::write(
            self.stamp_path(),
            format!(
                r#"{{"schema":{schema},"reviewed_version":"{reviewed}","previous_version":null,
                   "reviewed_at":"2026-10-16T00:00:00Z","session_id":null,"note":null,
                   "binary_version":"puck 0.7.16"{tail}}}"#
            ),
        )
        .unwrap();
    }

    fn stamp(&self) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(self.stamp_path()).unwrap()).unwrap()
    }

    fn puck(&self, cwd: &Path) -> Command {
        let home = self.root.join(".puck-home");
        let mut cmd = Command::from_std(support::puck(Some(&home), true));
        cmd.env(PROBE_TIMEOUT_OVERRIDE_VAR, TEST_PROBE_TIMEOUT_MS)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .current_dir(cwd);
        cmd
    }

    /// `drift` for a session whose cwd is `session_cwd`; returns the parsed notice.
    fn drift(&self, session_cwd: &Path) -> Option<serde_json::Value> {
        let payload = serde_json::json!({"hook_event_name": "SessionStart", "cwd": session_cwd});
        let out = self
            .puck(&self.root)
            .args(["upstream", "drift", "--state-dir"])
            .arg(&self.state)
            .arg("--changelog")
            .arg(&self.changelog)
            .arg("--claude-bin")
            .arg(&self.claude)
            .write_stdin(payload.to_string())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "drift must always exit 0");
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(stdout.trim().is_empty() || stdout.trim_end().lines().count() == 1);
        (!stdout.trim().is_empty()).then(|| serde_json::from_str(stdout.trim_end()).unwrap())
    }

    fn ack(&self, cwd: &Path, version: &str) -> Run {
        let out = self
            .puck(cwd)
            .args(["upstream", "ack", version, "--state-dir"])
            .arg(&self.state)
            .arg("--claude-bin")
            .arg(&self.claude)
            .output()
            .unwrap();
        Run {
            status: out.status.code().unwrap(),
            stdout: String::from_utf8(out.stdout).unwrap(),
            stderr: String::from_utf8(out.stderr).unwrap(),
        }
    }
}

fn context(notice: &serde_json::Value) -> &str {
    notice
        .pointer("/hookSpecificOutput/additionalContext")
        .and_then(serde_json::Value::as_str)
        .unwrap()
}

/// R3's `systemMessage` carries the same text as `additionalContext`.
fn assert_on_terminal(notice: &serde_json::Value) {
    assert_eq!(
        notice
            .get("systemMessage")
            .and_then(serde_json::Value::as_str),
        Some(context(notice)),
        "{notice}"
    );
}

// ─── drift: the origin notice ───

#[test]
fn drift_schema_2_foreign_ack_names_version_root_and_remedy_even_when_versions_match() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(
        2,
        LIVE,
        Some(r#"{"root":"/work/projects/repo-a","is_puck_plugin":false}"#),
    );
    let notice = env.drift(&pp).expect("a foreign ack must be heard");
    let line = context(&notice);
    assert!(line.contains("reason=up-to-date"), "{line}");
    assert!(
        line.contains(&format!(
            "ORIGIN reason=foreign-ack {LIVE} was acknowledged from /work/projects/repo-a, which is not the puck source repository"
        )),
        "{line}"
    );
    assert!(
        line.contains(&format!(
            "run from the puck source repository: puck upstream ack {LIVE}"
        )),
        "{line}"
    );
    assert_on_terminal(&notice);
}

#[test]
fn drift_schema_2_ack_from_outside_any_repository_says_so() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(2, LIVE, Some(r#"{"root":null,"is_puck_plugin":false}"#));
    let notice = env.drift(&pp).expect("must be heard");
    let line = context(&notice);
    assert!(
        line.contains(&format!(
            "{LIVE} was acknowledged from outside any git repository"
        )),
        "{line}"
    );
    assert!(
        line.contains(&format!("puck upstream ack {LIVE}")),
        "{line}"
    );
    assert_on_terminal(&notice);
}

#[test]
fn drift_schema_2_puck_plugin_ack_with_matching_versions_is_silent_about_origin() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(
        2,
        LIVE,
        Some(r#"{"root":"/work/projects/puck-plugin","is_puck_plugin":true}"#),
    );
    let notice = env
        .drift(&pp)
        .expect("up-to-date still prints its model line");
    let line = context(&notice);
    assert!(line.contains("reason=up-to-date"), "{line}");
    assert!(!line.contains("ORIGIN"), "{line}");
    assert!(notice.get("systemMessage").is_none(), "{notice}");
}

#[test]
fn drift_schema_1_says_the_origin_is_unrecorded_even_when_versions_match() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(1, LIVE, None);
    let notice = env.drift(&pp).expect("schema 1 must be heard");
    let line = context(&notice);
    assert!(line.contains("reason=up-to-date"), "{line}");
    assert!(
        line.contains("ORIGIN reason=ack-origin-unrecorded the ack of 2.1.1 records no origin"),
        "{line}"
    );
    assert!(
        line.contains(&format!(
            "run from the puck source repository: puck upstream ack {LIVE}"
        )),
        "{line}"
    );
    assert_on_terminal(&notice);
}

#[test]
fn drift_foreign_ack_rides_alongside_a_real_drift_reason() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(
        2,
        "2.1.0",
        Some(r#"{"root":"/work/projects/repo-a","is_puck_plugin":false}"#),
    );
    let notice = env.drift(&pp).expect("must be heard");
    let line = context(&notice);
    assert!(
        line.contains("reason=drift installed 2.1.1, reviewed 2.1.0"),
        "{line}"
    );
    assert!(line.contains("ORIGIN reason=foreign-ack 2.1.0"), "{line}");
}

#[test]
fn drift_schema_2_without_acked_from_is_stamp_unreadable() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(2, LIVE, None);
    let notice = env.drift(&pp).expect("an unreadable stamp must be heard");
    assert!(
        context(&notice).contains("reason=stamp-unreadable"),
        "{notice}"
    );
}

#[test]
fn drift_schema_2_with_malformed_acked_from_is_stamp_unreadable() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(2, LIVE, Some(r#"{"root":"/x"}"#));
    let notice = env.drift(&pp).expect("must be heard");
    assert!(
        context(&notice).contains("reason=stamp-unreadable"),
        "{notice}"
    );
}

#[test]
fn drift_bounds_the_recorded_root_in_the_notice() {
    let env = Env::new();
    let pp = env.puck_plugin();
    // JSON escapes: newline, BEL, U+2028, bidi override U+202E, zero-width U+200B.
    let hostile = format!("/x\\n\\u0007\\u2028\\u202e\\u200b{}", "a".repeat(500));
    env.seed_stamp(
        2,
        LIVE,
        Some(&format!(r#"{{"root":"{hostile}","is_puck_plugin":false}}"#)),
    );
    let notice = env.drift(&pp).expect("must be heard");
    let line = context(&notice);
    // Each of the five hostile characters became exactly one `?`, and the
    // 160-character cap leaves 160 - 7 = 153 of the 500 `a`s.
    let echoed = format!(
        "from /x?????{}, which is not the puck source repository",
        "a".repeat(153)
    );
    assert!(line.contains(&echoed), "{line:?}");
    assert!(!line.contains(&"a".repeat(154)), "{line:?}");
}

/// A recorded root that is not an absolute path is not echoed at all.
#[test]
fn drift_prints_an_unrecognised_location_for_a_non_absolute_root() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(
        2,
        LIVE,
        Some(r#"{"root":"relative/repo-a","is_puck_plugin":false}"#),
    );
    let notice = env.drift(&pp).expect("must be heard");
    let line = context(&notice);
    assert!(
        line.contains("from an unrecognised location, which is not the puck source repository"),
        "{line}"
    );
    assert!(!line.contains("relative/repo-a"), "{line}");
}

/// S4 + L1: a downgrade with a foreign origin carries the ORIGIN sentence
/// on the terminal, and neither it nor the up-to-date line drags the docs
/// suffix along (R21); a real drift line still does (positive control).
#[test]
fn drift_origin_forces_the_terminal_but_not_the_docs_suffix() {
    let foreign = Some(r#"{"root":"/work/projects/repo-a","is_puck_plugin":false}"#);

    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(2, "2.1.2", foreign);
    let downgrade = env.drift(&pp).expect("must be heard");
    let line = context(&downgrade);
    assert!(line.contains("reason=downgrade"), "{line}");
    assert!(line.contains("ORIGIN reason=foreign-ack 2.1.2"), "{line}");
    assert_on_terminal(&downgrade);
    assert!(!line.contains("docs stale"), "{line}");

    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(2, LIVE, foreign);
    let up_to_date = env.drift(&pp).expect("must be heard");
    assert!(!context(&up_to_date).contains("docs stale"), "{up_to_date}");

    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(2, "2.1.0", foreign);
    let drift = env.drift(&pp).expect("must be heard");
    assert!(
        context(&drift).contains("docs stale"),
        "positive control: a drift line carries the suffix: {drift}"
    );
}

/// S2: a linked worktree of a repository that commits the manifest is
/// puck-plugin, and records its OWN work-tree root (not the main checkout's).
#[test]
fn linked_worktree_of_the_identity_repo_records_its_own_root_and_drift_is_quiet() {
    let env = Env::new();
    let main = env.repo("main-checkout", None);
    let repo = git2::Repository::open(&main).unwrap();
    let manifest = main.join(MANIFEST);
    std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    std::fs::write(&manifest, plugin_manifest()).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(MANIFEST)).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = git2::Signature::now("t", "t@example.invalid").unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "manifest", &tree, &[])
        .unwrap();
    let wt = env.root.join("linked-worktree");
    repo.worktree("wt", &wt, None).unwrap();
    let wt = std::fs::canonicalize(&wt).unwrap();
    let sub = wt.join("cmd/puck");
    std::fs::create_dir_all(&sub).unwrap();

    let run = env.ack(&sub, LIVE);
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert_eq!(
        *acked_from(&env.stamp()),
        serde_json::json!({"root": wt.to_str().unwrap(), "is_puck_plugin": true})
    );
    let notice = env
        .drift(&sub)
        .expect("up-to-date still prints its model line");
    assert!(!context(&notice).contains("ORIGIN"), "{notice}");
}

#[test]
fn drift_outside_puck_plugin_stays_silent_whatever_the_stamp_origin() {
    let env = Env::new();
    let other = env.repo("other", Some(r#"{"name":"not-puck"}"#));
    env.seed_stamp(1, LIVE, None);
    assert!(env.drift(&other).is_none());
}

// ─── ack: the origin record ───

fn acked_from(stamp: &serde_json::Value) -> &serde_json::Value {
    stamp
        .get("acked_from")
        .expect("schema 2 carries acked_from")
}

#[test]
fn ack_from_puck_plugin_records_schema_2_root_and_true() {
    let env = Env::new();
    let pp = env.puck_plugin();
    let sub = pp.join("cmd/puck");
    std::fs::create_dir_all(&sub).unwrap();
    let run = env.ack(&sub, LIVE);
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert_eq!(run.stdout, format!("acknowledged {LIVE}\n"));
    assert!(run.stderr.is_empty(), "{}", run.stderr);
    let stamp = env.stamp();
    assert_eq!(stamp["schema"], 2);
    assert_eq!(
        *acked_from(&stamp),
        serde_json::json!({"root": pp.to_str().unwrap(), "is_puck_plugin": true})
    );
}

#[test]
fn ack_from_another_repository_records_its_root_and_false_and_says_so() {
    let env = Env::new();
    let other = env.repo("repo-a", Some(r#"{"name":"not-puck"}"#));
    let run = env.ack(&other, LIVE);
    assert_eq!(
        run.status, 0,
        "ack records and surfaces, never refuses: {}",
        run.stderr
    );
    assert_eq!(
        *acked_from(&env.stamp()),
        serde_json::json!({"root": other.to_str().unwrap(), "is_puck_plugin": false})
    );
    assert!(
        run.stderr
            .contains("which is not the puck source repository")
            && run.stderr.contains(other.to_str().unwrap()),
        "{}",
        run.stderr
    );
}

#[test]
fn ack_outside_any_git_work_tree_records_null_root_and_false() {
    let env = Env::new();
    let plain = env.root.join("plain");
    std::fs::create_dir(&plain).unwrap();
    let run = env.ack(&plain, LIVE);
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert_eq!(
        *acked_from(&env.stamp()),
        serde_json::json!({"root": null, "is_puck_plugin": false})
    );
    assert!(
        run.stderr.contains("acked from outside any git repository"),
        "{}",
        run.stderr
    );
}

#[test]
fn ack_with_undecidable_identity_records_false_never_true_and_says_why() {
    let env = Env::new();
    let broken = env.repo("broken", Some("{ not json"));
    let run = env.ack(&broken, LIVE);
    assert_eq!(run.status, 0, "{}", run.stderr);
    let stamp = env.stamp();
    assert_eq!(acked_from(&stamp)["is_puck_plugin"], false, "{stamp}");
    assert_eq!(acked_from(&stamp)["root"], broken.to_str().unwrap());
    assert!(
        run.stderr
            .contains("could not decide whether this is the puck source repository"),
        "{}",
        run.stderr
    );
}

#[test]
fn ack_of_a_bare_repository_records_null_root_and_false() {
    let env = Env::new();
    let bare = env.root.join("bare.git");
    git2::Repository::init_bare(&bare).unwrap();
    let run = env.ack(&bare, LIVE);
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert_eq!(
        *acked_from(&env.stamp()),
        serde_json::json!({"root": null, "is_puck_plugin": false})
    );
}

// ─── the loop: a foreign ack is cleared by re-acking the same version from puck-plugin ───

#[test]
fn same_version_reack_from_puck_plugin_succeeds_and_clears_the_notice() {
    let env = Env::new();
    let pp = env.puck_plugin();
    let other = env.repo("repo-a", None);

    assert_eq!(env.ack(&other, LIVE).status, 0);
    let before = env.drift(&pp).expect("foreign ack must be heard");
    assert!(
        context(&before).contains("ORIGIN reason=foreign-ack"),
        "{before}"
    );

    let reack = env.ack(&pp, LIVE);
    assert_eq!(reack.status, 0, "{}", reack.stderr);
    assert_eq!(
        reack.stdout,
        format!("acknowledged {LIVE} (previous {LIVE})\n")
    );
    let after = env
        .drift(&pp)
        .expect("up-to-date still prints its model line");
    assert!(!context(&after).contains("ORIGIN"), "{after}");
    assert!(after.get("systemMessage").is_none(), "{after}");
}

#[test]
fn ack_over_a_schema_1_stamp_upgrades_it_and_clears_the_unrecorded_notice() {
    let env = Env::new();
    let pp = env.puck_plugin();
    env.seed_stamp(1, "2.1.0", None);
    assert!(context(&env.drift(&pp).unwrap()).contains("ack-origin-unrecorded"));
    let run = env.ack(&pp, LIVE);
    assert_eq!(run.status, 0, "{}", run.stderr);
    let stamp = env.stamp();
    assert_eq!(stamp["schema"], 2);
    assert_eq!(stamp["previous_version"], "2.1.0");
    assert!(!context(&env.drift(&pp).unwrap()).contains("ORIGIN"));
}
