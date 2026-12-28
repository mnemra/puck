// Fixture helpers below unwrap freely; clippy.toml's test carve-outs cover only
// `#[test]` fn bodies (same carve-out as `retro.rs`).
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for the seeded brain-dist legs (#4642)"
)]

//! Black-box acceptance tests for the two steps `brain-cutover` adds (#4642), derived from the brain split spec (not in this repository): R-10 (verify the brain
//! checkout's `dist/` pair), R-11 (refuse a package whose `dist/brain` does not match the
//! brain checkout's `main` tip) and scenarios S-5 to S-14. This is the standing test the spec
//! puts in this repo's gate; it runs under `cargo test --workspace` in `ci-rust`.
//!
//! Boundary: each case builds a fixture `HOME` in a tempdir, holding a fixture
//! `~/work/projects/brain` (a `dist/` pair, and for R-11 a real git repository), and
//! spawns the step as a subprocess with a cleared environment. Every assertion is on
//! exit status, stdout/stderr text, or the fixture tree afterwards. The real `HOME` and
//! the real `~/work/projects/brain` are never read: the environment is cleared and
//! `HOME` is set per case.
//!
//! Sanctioned reads, declared:
//! - `justfile` (`stage-plugin`, `ci-preflight` recipes) and `scripts/disk_preflight.py`,
//!   only to learn what S-6's fixture checkout must carry for `just stage-plugin` to
//!   reach the step (the recipe file and the `scripts/` directory are copied into the
//!   fixture; nothing of this checkout's `plugin/` is).
//! - `cmd/puck/tests/retro.rs` and `floor.rs` for the harness idiom.
//! - These cases were written from the spec before the steps existed.
//!
//! LEVEL-5 CHOICES (the spec names the steps as "one step, runnable alone" without a
//! name; the steps meet them):
//! - the R-10 step is the executable `scripts/brain-dist-check`, no arguments, reading
//!   `$HOME`;
//! - the R-11 step is the executable `scripts/brain-source-check`, no arguments,
//!   reading `$HOME` and the brain checkout at `$HOME/work/projects/brain`;
//! - both are spawned directly (so they carry a shebang and the executable bit).
//!
//! `PUCK_BRAIN_DIR` names the brain checkout's directory in place of
//! `$HOME/work/projects/brain`; `override_*` covers it.
//!
//! Requirement map (one scenario per test fn, no ordering between them):
//! - S-5  `s5_*`   HOME unset, empty, relative
//! - S-6  `s6_*`   no brain checkout directory, through `just stage-plugin`
//! - S-7  `s7_*`   no dist/brain, decoy on PATH, stale plugin/bin/brain
//! - S-8  `s8_*`   dist/brain not executable; SBOM absent
//! - S-9  `s9_*`   SBOM not JSON; bomFormat; component name
//! - S-10 `s10_*`  --version exits non-zero; reports unknown
//! - S-11 `s11_*`  valid pair, cargo shim: passes, prints SHA, shim unrun, tree unchanged
//! - S-12 `s12_*`  HEAD off main; dirty tree; untracked file
//! - S-13 `s13_*`  version SHA not a prefix; under 7 characters; not hex
//! - S-14 `s14_*`  valid repo at tip passes
//! - staged `staged_*`  `scripts/brain-staged-check <tip>` (R-11, run by `just package`
//!   after staging): the staged `plugin/bin/brain` must report a 7+ char lowercase-hex
//!   prefix of the tip

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

/// R-10's required wording on every refusal leg of S-5 to S-10.
const PHRASE: &str = "just ci on main in brain's primary checkout";
const R10_STEP: &str = "scripts/brain-dist-check";
const R11_STEP: &str = "scripts/brain-source-check";
const SYSTEM_PATH: &str = "/usr/bin:/bin";
const OVERRIDE: &str = "PUCK_BRAIN_DIR";
const GOOD_SHA: &str = "abc1234def56";
const SBOM_OK: &str = r#"{"bomFormat":"CycloneDX","specVersion":"1.5","metadata":{"component":{"type":"application","name":"brain"}}}"#;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn write_exec(path: &Path, body: &str, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn version_script(line: &str) -> String {
    format!("#!/bin/sh\nprintf '%s\\n' '{line}'\n")
}

// ------------------------------------------------------------------- fixture

struct Fx {
    _tmp: TempDir,
    root: PathBuf,
    /// Value for `HOME` (absolute, or relative to `cwd` for the relative leg).
    home_value: String,
    /// The absolute directory `HOME` resolves to.
    home: PathBuf,
    cwd: PathBuf,
    /// `$HOME/work/projects/brain`
    repo: PathBuf,
    dist: PathBuf,
}

impl Fx {
    fn new() -> Self {
        Self::build(false)
    }

    /// `HOME` is the relative string `home`, resolved against `cwd` = the fixture
    /// root, where a complete valid pair sits.
    fn relative_home() -> Self {
        Self::build(true)
    }

    fn build(relative: bool) -> Self {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let (cwd, home_value) = if relative {
            (root.clone(), "home".to_string())
        } else {
            (root.join("cwd/a/b"), home.display().to_string())
        };
        fs::create_dir_all(&cwd).unwrap();
        let repo = home.join("work/projects/brain");
        let dist = repo.join("dist");
        fs::create_dir_all(&repo).unwrap();
        Self {
            _tmp: tmp,
            root,
            home_value,
            home,
            cwd,
            repo,
            dist,
        }
    }

    fn brain_script(&self, line: &str, mode: u32) {
        write_exec(&self.dist.join("brain"), &version_script(line), mode);
    }

    fn sbom(&self, body: &str) {
        fs::create_dir_all(&self.dist).unwrap();
        fs::write(self.dist.join("brain_bin.cdx.json"), body).unwrap();
    }

    /// A valid pair: executable `brain` reporting `GOOD_SHA`, and a CycloneDX SBOM
    /// for component `brain`.
    fn valid_pair(&self) {
        self.pair_reporting(GOOD_SHA);
    }

    fn pair_reporting(&self, sha: &str) {
        self.brain_script(&format!("brain 0.1.0 ({sha})"), 0o755);
        self.sbom(SBOM_OK);
    }

    fn dist_path_text(&self) -> String {
        self.dist.display().to_string()
    }

    // ---- git, for R-11

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(&self.repo)
            .env_clear()
            .env("PATH", format!("{SYSTEM_PATH}:/opt/homebrew/bin"))
            .env("HOME", &self.root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "fx")
            .env("GIT_AUTHOR_EMAIL", "fx@example.invalid")
            .env("GIT_COMMITTER_NAME", "fx")
            .env("GIT_COMMITTER_EMAIL", "fx@example.invalid")
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "fixture setup: git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The brain checkout as a git repository: `main` at one commit, `dist*/` ignored.
    /// Returns the full tip SHA.
    fn git_repo_at_tip(&self) -> String {
        self.git(&["init", "-q", "-b", "main"]);
        fs::write(self.repo.join(".gitignore"), "dist*/\n").unwrap();
        fs::write(self.repo.join("README.md"), "seed\n").unwrap();
        self.git(&["add", ".gitignore", "README.md"]);
        self.git(&["commit", "-q", "-m", "seed"]);
        self.git(&["rev-parse", "HEAD"])
    }
}

fn prefix(sha: &str, n: usize) -> String {
    sha.chars().take(n).collect()
}

// -------------------------------------------------------------------- running

struct Ran {
    out: Output,
}

impl Ran {
    fn code(&self) -> Option<i32> {
        self.out.status.code()
    }
    fn all(&self) -> String {
        format!(
            "{}\n{}",
            String::from_utf8_lossy(&self.out.stdout),
            String::from_utf8_lossy(&self.out.stderr)
        )
    }
}

#[derive(Clone, Copy)]
enum HomeEnv<'a> {
    Unset,
    Value(&'a str),
}

/// Assert the step's presence by name so a missing step reads as "R-10/R-11 step
/// absent", never as a spawn error in the harness.
fn step_path(rel: &str, requirement: &str) -> PathBuf {
    let p = repo_root().join(rel);
    assert!(
        p.is_file(),
        "{requirement} step absent: {rel} does not exist"
    );
    p
}

fn run_step(fx: &Fx, rel: &str, requirement: &str, home: HomeEnv, path_dirs: &[&Path]) -> Ran {
    run_step_with(fx, rel, requirement, home, path_dirs, None)
}

/// The step run with `PUCK_BRAIN_DIR` set to `value`, over `fx`'s own `HOME`.
fn run_overridden(fx: &Fx, rel: &str, value: &str) -> Ran {
    let home = HomeEnv::Value(&fx.home_value);
    run_step_with(fx, rel, OVERRIDE, home, &[], Some(value))
}

fn run_step_with(
    fx: &Fx,
    rel: &str,
    requirement: &str,
    home: HomeEnv,
    path_dirs: &[&Path],
    brain_dir: Option<&str>,
) -> Ran {
    let step = step_path(rel, requirement);
    let mut path = String::new();
    for d in path_dirs {
        path.push_str(&d.display().to_string());
        path.push(':');
    }
    path.push_str(SYSTEM_PATH);
    path.push_str(":/opt/homebrew/bin");
    let mut cmd = Command::new(step);
    cmd.current_dir(&fx.cwd)
        .env_clear()
        .env("PATH", path)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null());
    if let HomeEnv::Value(v) = home {
        cmd.env("HOME", v);
    }
    if let Some(v) = brain_dir {
        cmd.env(OVERRIDE, v);
    }
    Ran {
        out: cmd.output().unwrap(),
    }
}

fn r10(fx: &Fx) -> Ran {
    run_step(fx, R10_STEP, "R-10", HomeEnv::Value(&fx.home_value), &[])
}

fn r11(fx: &Fx) -> Ran {
    run_step(fx, R11_STEP, "R-11", HomeEnv::Value(&fx.home_value), &[])
}

/// A refusal: non-zero, and every needle appears in the combined output.
fn assert_refuses(ran: &Ran, needles: &[&str]) {
    assert_ne!(ran.code(), Some(0), "the step passed:\n{}", ran.all());
    let all = ran.all();
    for n in needles {
        assert!(all.contains(n), "refusal does not name `{n}`:\n{all}");
    }
}

/// An R-11 refusal on S-12 and S-13: a deliberate refusal (exit 1 with `REFUSED:`), not a
/// crash of the step (`internal error` absent), and it names the leg that failed.
fn assert_r11_refuses(ran: &Ran, reason: &str) {
    assert_eq!(ran.code(), Some(1), "not a refusal exit:\n{}", ran.all());
    let all = ran.all();
    assert!(all.contains("REFUSED:"), "no `REFUSED:` in:\n{all}");
    assert!(
        !all.contains("internal error"),
        "the step crashed rather than refused:\n{all}"
    );
    assert!(
        all.contains(reason),
        "refusal does not name `{reason}`:\n{all}"
    );
}

/// Every R-10 refusal on S-6 to S-10 names the dist path and R-10's phrase.
fn assert_r10_refuses(fx: &Fx, ran: &Ran) {
    assert_refuses(ran, &[&fx.dist_path_text(), PHRASE]);
}

/// A byte-exact snapshot of a tree: path, kind, mode, size, mtime and content hash.
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().display().to_string();
            let md = fs::symlink_metadata(&p).unwrap();
            let mtime = md.modified().unwrap();
            let kind = if md.is_dir() { "dir" } else { "file" };
            let digest = if md.is_file() {
                Sha256::digest(fs::read(&p).unwrap())
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            } else {
                String::new()
            };
            out.insert(
                rel,
                format!(
                    "{kind} {:o} {} {mtime:?} {digest}",
                    md.permissions().mode(),
                    md.len()
                ),
            );
            if md.is_dir() {
                walk(&p, root, out);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

// ---------------------------------------------------------------------- S-5

#[test]
fn s5_home_unset_refuses_naming_home() {
    // Given HOME is unset (a valid pair exists at a path no HOME can point to)
    let fx = Fx::new();
    fx.valid_pair();
    // When the R-10 step runs
    let ran = run_step(&fx, R10_STEP, "R-10", HomeEnv::Unset, &[]);
    // Then it refuses naming HOME and the brain command
    assert_refuses(&ran, &["HOME", PHRASE]);
}

#[test]
fn s5_home_empty_refuses_naming_home() {
    // Given HOME is the empty string
    let fx = Fx::new();
    fx.valid_pair();
    // When the R-10 step runs
    let ran = run_step(&fx, R10_STEP, "R-10", HomeEnv::Value(""), &[]);
    // Then it refuses naming HOME and the brain command
    assert_refuses(&ran, &["HOME", PHRASE]);
}

#[test]
fn s5_home_relative_refuses_naming_home() {
    // Given HOME is the relative path `home`, and a valid pair sits where that path
    // resolves from the working directory
    let fx = Fx::relative_home();
    fx.valid_pair();
    // When the R-10 step runs from that directory
    let ran = r10(&fx);
    // Then it refuses naming HOME: relativeness is the only failing leg
    assert_refuses(&ran, &["HOME", PHRASE]);
}

// ---------------------------------------------------------------------- S-6

/// Copy `src` into `dst` recursively, skipping bytecode caches.
fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for e in fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let name = e.file_name();
        if name == "__pycache__" {
            continue;
        }
        let to = dst.join(&name);
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &to);
        } else {
            fs::copy(e.path(), &to).unwrap();
        }
    }
}

/// A copy of the justfile and `scripts/` under `root`, so `plugin/` and `rm -rf plugin`
/// can only ever mean the fixture's, holding an existing staged `plugin/`.
fn fixture_checkout(root: &Path) -> PathBuf {
    let real = repo_root();
    assert!(
        !root.starts_with(&real) && !real.starts_with(root),
        "fixture must be disjoint from this checkout"
    );
    let checkout = root.join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    fs::copy(real.join("justfile"), checkout.join("justfile")).unwrap();
    copy_tree(&real.join("scripts"), &checkout.join("scripts"));
    let staged = checkout.join("plugin");
    fs::create_dir_all(staged.join("bin")).unwrap();
    fs::write(staged.join("KEEP"), "existing staged payload\n").unwrap();
    fs::write(staged.join("bin/brain"), "stale\n").unwrap();
    checkout
}

/// A `cargo` that records that it ran and fails. Returns its directory and the record.
fn refusing_cargo_shim(root: &Path) -> (PathBuf, PathBuf) {
    let shims = root.join("shims");
    let marker = root.join("cargo-ran");
    write_exec(
        &shims.join("cargo"),
        &format!(
            "#!/bin/sh\nprintf ran > '{}'\necho 'cargo shim: must not run' >&2\nexit 1\n",
            marker.display()
        ),
        0o755,
    );
    (shims, marker)
}

/// `just stage-plugin` in `checkout`, with `shims` first on PATH. A runner's own
/// `PUCK_BRAIN_DIR` never reaches it.
fn stage_plugin(checkout: &Path, home: &Path, shims: &Path, brain_dir: Option<&str>) -> Ran {
    let inherited = std::env::var("PATH").unwrap_or_default();
    let mut cmd = Command::new("just");
    cmd.current_dir(checkout)
        .env("HOME", home)
        .env("PATH", format!("{}:{inherited}", shims.display()))
        .env_remove(OVERRIDE)
        .arg("stage-plugin")
        .stdin(Stdio::null());
    if let Some(v) = brain_dir {
        cmd.env(OVERRIDE, v);
    }
    Ran {
        out: cmd.output().unwrap(),
    }
}

#[test]
fn s6_no_new_repo_directory_through_just_stage_plugin_refuses_and_keeps_plugin() {
    // Given a fixture checkout (a copy of the justfile and scripts/ in a tempdir, so
    // `plugin/` and `rm -rf plugin` can only ever mean the fixture's), holding an
    // existing staged plugin/, and a HOME with no ~/work/projects/brain at all
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let checkout = fixture_checkout(&root);
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let staged = checkout.join("plugin");
    let (shims, marker) = refusing_cargo_shim(&root);
    let before = snapshot(&staged);

    // When `just stage-plugin` runs in that checkout
    let ran = stage_plugin(&checkout, &home, &shims, None);

    // Then it refuses, naming the dist path and the command; the existing plugin/ is
    // untouched, and nothing after the step (cargo) ran
    let dist = home.join("work/projects/brain/dist").display().to_string();
    assert_refuses(&ran, &[&dist, PHRASE]);
    assert_eq!(snapshot(&staged), before, "plugin/ changed:\n{}", ran.all());
    assert!(
        !marker.exists(),
        "cargo ran before the R-10 step refused:\n{}",
        ran.all()
    );
}

// ---------------------------------------------------------------------- S-7

#[test]
fn s7_no_dist_brain_ignores_path_decoy_and_stale_plugin_bin() {
    // Given an SBOM but no dist/brain; a decoy `brain` first on PATH; a stale
    // plugin/bin/brain in the working directory; a brain in ~/.cargo/bin
    let fx = Fx::new();
    fx.sbom(SBOM_OK);
    let decoy_dir = fx.root.join("decoy-bin");
    let marker = fx.root.join("decoy-ran");
    let decoy = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$0\" >> '{}'\nprintf '%s\\n' 'brain 0.1.0 (decoy00)'\n",
        marker.display()
    );
    write_exec(&decoy_dir.join("brain"), &decoy, 0o755);
    write_exec(&fx.cwd.join("plugin/bin/brain"), &decoy, 0o755);
    write_exec(&fx.home.join(".cargo/bin/brain"), &decoy, 0o755);
    // When the R-10 step runs with that PATH
    let ran = run_step(
        &fx,
        R10_STEP,
        "R-10",
        HomeEnv::Value(&fx.home_value),
        &[&decoy_dir, &fx.home.join(".cargo/bin")],
    );
    // Then it refuses naming the path and the command, and no decoy ran
    assert_r10_refuses(&fx, &ran);
    assert!(
        !marker.exists(),
        "a decoy brain ran: {}",
        fs::read_to_string(&marker).unwrap_or_default()
    );
}

// ---------------------------------------------------------------------- S-8

#[test]
fn s8_dist_brain_not_executable_refuses() {
    // Given a valid pair except that dist/brain has mode 0644
    let fx = Fx::new();
    fx.valid_pair();
    fs::set_permissions(fx.dist.join("brain"), fs::Permissions::from_mode(0o644)).unwrap();
    // When the R-10 step runs / Then it refuses
    let ran = r10(&fx);
    assert_r10_refuses(&fx, &ran);
}

#[test]
fn s8_sbom_absent_refuses() {
    // Given an executable dist/brain and no SBOM
    let fx = Fx::new();
    fx.brain_script(&format!("brain 0.1.0 ({GOOD_SHA})"), 0o755);
    // When the R-10 step runs / Then it refuses
    let ran = r10(&fx);
    assert_r10_refuses(&fx, &ran);
}

// ---------------------------------------------------------------------- S-9

fn s9(sbom: &str) {
    // Given a valid dist/brain and an SBOM that fails exactly one check
    let fx = Fx::new();
    fx.valid_pair();
    fx.sbom(sbom);
    // When the R-10 step runs / Then it refuses
    let ran = r10(&fx);
    assert_r10_refuses(&fx, &ran);
}

#[test]
fn s9_sbom_not_json_refuses() {
    s9("this is not json {");
}

#[test]
fn s9_sbom_bomformat_not_cyclonedx_refuses() {
    s9(
        r#"{"bomFormat":"SPDX","specVersion":"1.5","metadata":{"component":{"type":"application","name":"brain"}}}"#,
    );
}

#[test]
fn s9_sbom_component_name_not_brain_refuses() {
    s9(
        r#"{"bomFormat":"CycloneDX","specVersion":"1.5","metadata":{"component":{"type":"application","name":"puck"}}}"#,
    );
}

// --------------------------------------------------------------------- S-10

#[test]
fn s10_version_exits_non_zero_refuses() {
    // Given a valid SBOM and a dist/brain whose --version prints a valid version line
    // and then exits 1, so the exit status is the only failing leg
    let fx = Fx::new();
    fx.valid_pair();
    write_exec(
        &fx.dist.join("brain"),
        &format!("#!/bin/sh\necho 'brain 0.1.0 ({GOOD_SHA})'\necho 'boom' >&2\nexit 1\n"),
        0o755,
    );
    // When the R-10 step runs / Then it refuses, on the exit status
    let ran = r10(&fx);
    assert_r10_refuses(&fx, &ran);
    assert!(
        ran.all().contains("exited 1"),
        "refusal does not name the exit status:\n{}",
        ran.all()
    );
}

#[test]
fn s10_version_reports_unknown_refuses() {
    // Given a valid SBOM and a dist/brain reporting `unknown` as its SHA
    let fx = Fx::new();
    fx.valid_pair();
    fx.brain_script("brain 0.1.0 (unknown)", 0o755);
    // When the R-10 step runs / Then it refuses
    let ran = r10(&fx);
    assert_r10_refuses(&fx, &ran);
}

// --------------------------------------------------------------------- S-11

#[test]
fn s11_valid_pair_passes_prints_sha_runs_no_cargo_and_writes_nothing() {
    // Given a valid pair and a cargo shim on PATH
    let fx = Fx::new();
    fx.valid_pair();
    let shim_dir = fx.root.join("shim-bin");
    let marker = fx.root.join("cargo-ran");
    write_exec(
        &shim_dir.join("cargo"),
        &format!("#!/bin/sh\nprintf ran > '{}'\nexit 1\n", marker.display()),
        0o755,
    );
    let before = snapshot(&fx.root);
    // When the R-10 step runs
    let ran = run_step(
        &fx,
        R10_STEP,
        "R-10",
        HomeEnv::Value(&fx.home_value),
        &[&shim_dir],
    );
    // Then it passes and prints the SHA; the shim never ran; the fixture is unchanged
    assert_eq!(ran.code(), Some(0), "the step refused:\n{}", ran.all());
    assert!(
        ran.all().contains(GOOD_SHA),
        "the SHA {GOOD_SHA} is not printed:\n{}",
        ran.all()
    );
    assert!(!marker.exists(), "the cargo shim ran");
    assert_eq!(snapshot(&fx.root), before, "the step wrote in the fixture");
}

// --------------------------------------------------------------------- S-12

/// A valid brain checkout at its tip, `dist/` reporting a prefix of that tip.
fn repo_at_tip(fx: &Fx) -> String {
    let tip = fx.git_repo_at_tip();
    fx.pair_reporting(&prefix(&tip, 12));
    tip
}

#[test]
fn s12_head_off_main_refuses() {
    // Given the brain checkout with HEAD on a branch one commit past main, clean, and
    // dist/brain reporting a prefix of main's tip
    let fx = Fx::new();
    repo_at_tip(&fx);
    fx.git(&["checkout", "-q", "-b", "side"]);
    fs::write(fx.repo.join("side.txt"), "x\n").unwrap();
    fx.git(&["add", "side.txt"]);
    fx.git(&["commit", "-q", "-m", "side"]);
    // When the R-11 step runs / Then it refuses, on the HEAD leg
    let ran = r11(&fx);
    assert_r11_refuses(&ran, "is not main's tip");
}

#[test]
fn s12_dirty_tree_refuses() {
    // Given the brain checkout at main's tip with a modified tracked file
    let fx = Fx::new();
    repo_at_tip(&fx);
    fs::write(fx.repo.join("README.md"), "changed\n").unwrap();
    // When the R-11 step runs / Then it refuses, on the clean-tree leg
    let ran = r11(&fx);
    assert_r11_refuses(&ran, "working tree is not clean");
}

#[test]
fn s12_untracked_file_refuses() {
    // Given the brain checkout at main's tip with an untracked, non-ignored file
    let fx = Fx::new();
    repo_at_tip(&fx);
    fs::write(fx.repo.join("untracked.txt"), "x\n").unwrap();
    // When the R-11 step runs / Then it refuses, on the clean-tree leg
    let ran = r11(&fx);
    assert_r11_refuses(&ran, "working tree is not clean");
}

// --------------------------------------------------------------------- S-13

fn s13(version_sha: impl FnOnce(&str) -> String, reason: &str) {
    // Given the brain checkout clean at main's tip and dist/brain reporting a SHA that
    // fails exactly one leg
    let fx = Fx::new();
    let tip = fx.git_repo_at_tip();
    fx.pair_reporting(&version_sha(&tip));
    // When the R-11 step runs / Then it refuses, naming that leg
    let ran = r11(&fx);
    assert_r11_refuses(&ran, reason);
}

#[test]
fn s13_version_sha_not_a_prefix_of_the_tip_refuses() {
    s13(
        |_| "deadbeefcafe".to_string(),
        "is not a prefix of main's tip",
    );
}

#[test]
fn s13_version_sha_under_seven_characters_refuses() {
    // six characters, a true prefix of the tip
    s13(|tip| prefix(tip, 6), "is under 7 characters");
}

#[test]
fn s13_version_sha_not_hex_refuses() {
    s13(|_| "xyzxyzxyzxyz".to_string(), "is not lowercase hex");
}

// --------------------------------------------------------------------- S-14

#[test]
fn s14_valid_repo_at_tip_passes() {
    // Given the brain checkout clean at main's tip, HEAD on main, and dist/brain reporting
    // a 12-character prefix of the tip
    let fx = Fx::new();
    let tip = repo_at_tip(&fx);
    // When the R-11 step runs
    let ran = r11(&fx);
    // Then it passes and prints the full tip SHA, which `just package` records
    assert_eq!(ran.code(), Some(0), "the step refused:\n{}", ran.all());
    assert_eq!(
        String::from_utf8_lossy(&ran.out.stdout).trim(),
        tip,
        "stdout is not the full tip SHA:\n{}",
        ran.all()
    );
}

// ---------------------------------------------------- staged check (R-11, package)

const STAGED_STEP: &str = "scripts/brain-staged-check";
const STAGED_TIP: &str = "0123456789abcdef0123456789abcdef01234567";

/// Run `scripts/brain-staged-check` with `args`, from the fixture's `cwd`, under a
/// cleared environment. The stub under test is `cwd/plugin/bin/brain`.
fn run_staged(fx: &Fx, args: &[&str]) -> Ran {
    let step = step_path(STAGED_STEP, "R-11 staged");
    Ran {
        out: Command::new(step)
            .current_dir(&fx.cwd)
            .env_clear()
            .env("PATH", format!("{SYSTEM_PATH}:/opt/homebrew/bin"))
            .env("HOME", &fx.home)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap(),
    }
}

/// A fixture whose staged `plugin/bin/brain` is `script` at `mode`.
fn staged_fx(script: &str, mode: u32) -> Fx {
    let fx = Fx::new();
    write_exec(&fx.cwd.join("plugin/bin/brain"), script, mode);
    fx
}

fn staged_reporting(line: &str) -> Fx {
    staged_fx(&version_script(line), 0o755)
}

fn staged_passes(line: &str) {
    let fx = staged_reporting(line);
    let ran = run_staged(&fx, &[STAGED_TIP]);
    assert_eq!(ran.code(), Some(0), "the step refused:\n{}", ran.all());
}

fn staged_refuses(fx: &Fx, args: &[&str], reason: &str) {
    let ran = run_staged(fx, args);
    assert_r11_refuses(&ran, reason);
}

#[test]
fn staged_twelve_character_prefix_passes() {
    staged_passes(&format!("brain 0.1.0 ({})", prefix(STAGED_TIP, 12)));
}

#[test]
fn staged_seven_character_prefix_passes() {
    // R-11's boundary: "a prefix of at least 7 characters" (what `--short` prints in a small repo).
    staged_passes(&format!("brain 0.1.0 ({})", prefix(STAGED_TIP, 7)));
}

#[test]
fn staged_full_length_prefix_passes() {
    staged_passes(&format!("brain 0.1.0 ({STAGED_TIP})"));
}

#[test]
fn staged_another_tip_refuses_naming_both_values() {
    let fx = staged_reporting("brain 0.1.0 (deadbeefcafe)");
    let ran = run_staged(&fx, &[STAGED_TIP]);
    assert_r11_refuses(&ran, "not a prefix of brain_tip");
    assert!(
        ran.all().contains("deadbeefcafe") && ran.all().contains(STAGED_TIP),
        "the refusal does not name both values:\n{}",
        ran.all()
    );
}

#[test]
fn staged_six_character_sha_refuses() {
    // a true prefix of the tip, one character short
    let fx = staged_reporting(&format!("brain 0.1.0 ({})", prefix(STAGED_TIP, 6)));
    staged_refuses(&fx, &[STAGED_TIP], "is under 7 characters");
}

#[test]
fn staged_unknown_sha_refuses() {
    let fx = staged_reporting("brain 0.1.0 (unknown)");
    staged_refuses(&fx, &[STAGED_TIP], "reports unknown");
}

#[test]
fn staged_no_sha_refuses() {
    let fx = staged_reporting("brain 0.1.0");
    staged_refuses(&fx, &[STAGED_TIP], "printed no (<sha>)");
}

#[test]
fn staged_empty_output_refuses() {
    let fx = staged_fx("#!/bin/sh\nexit 0\n", 0o755);
    staged_refuses(&fx, &[STAGED_TIP], "printed no (<sha>)");
}

#[test]
fn staged_uppercase_sha_refuses() {
    let fx = staged_reporting(&format!(
        "brain 0.1.0 ({})",
        prefix(STAGED_TIP, 12).to_uppercase()
    ));
    staged_refuses(&fx, &[STAGED_TIP], "is not lowercase hex");
}

#[test]
fn staged_valid_line_then_exit_1_refuses() {
    // the exit status is the only failing leg
    let fx = staged_fx(
        &format!(
            "#!/bin/sh\necho 'brain 0.1.0 ({})'\nexit 1\n",
            prefix(STAGED_TIP, 12)
        ),
        0o755,
    );
    staged_refuses(&fx, &[STAGED_TIP], "exited 1");
}

#[test]
fn staged_binary_missing_refuses() {
    let fx = Fx::new();
    staged_refuses(&fx, &[STAGED_TIP], "is not a regular file");
}

#[test]
fn staged_binary_not_executable_refuses() {
    let fx = staged_fx(
        &version_script(&format!("brain 0.1.0 ({})", prefix(STAGED_TIP, 12))),
        0o644,
    );
    staged_refuses(&fx, &[STAGED_TIP], "is not executable");
}

#[test]
fn staged_bad_or_missing_argument_refuses() {
    // a valid binary throughout, so the argument is the only failing leg
    let fx = staged_reporting(&format!("brain 0.1.0 ({})", prefix(STAGED_TIP, 12)));
    staged_refuses(&fx, &[], "expected exactly one argument");
    staged_refuses(
        &fx,
        &[STAGED_TIP, STAGED_TIP],
        "expected exactly one argument",
    );
    staged_refuses(&fx, &["not-a-sha"], "not a full lowercase hex SHA");
    staged_refuses(
        &fx,
        &[&prefix(STAGED_TIP, 12)],
        "not a full lowercase hex SHA",
    );
}

// ------------------------------------------------------------- PUCK_BRAIN_DIR

/// `fx` with a default location that passes both steps, so a refusal can only come from
/// the override, and a fallback to the default would pass.
fn fx_with_good_default() -> (Fx, String) {
    let fx = Fx::new();
    let tip = repo_at_tip(&fx);
    (fx, tip)
}

#[test]
fn override_dist_check_reads_the_named_directory() {
    // Given no brain under HOME, and a valid pair in another directory
    let fx = Fx::new();
    let other = Fx::new();
    other.valid_pair();
    // When the R-10 step runs with the override naming that directory
    let ran = run_overridden(&fx, R10_STEP, &other.repo.display().to_string());
    // Then it passes and names the dist/ it checked
    assert_eq!(ran.code(), Some(0), "the step refused:\n{}", ran.all());
    assert!(
        ran.all().contains(&other.dist_path_text()),
        "the pass does not name the overridden dist:\n{}",
        ran.all()
    );
}

#[test]
fn override_source_check_reads_the_named_directory() {
    // Given no brain under HOME, and a valid repository at its tip elsewhere
    let fx = Fx::new();
    let other = Fx::new();
    let tip = repo_at_tip(&other);
    // When the R-11 step runs with the override naming it
    let ran = run_overridden(&fx, R11_STEP, &other.repo.display().to_string());
    // Then it passes and prints that repository's tip
    assert_eq!(ran.code(), Some(0), "the step refused:\n{}", ran.all());
    assert_eq!(String::from_utf8_lossy(&ran.out.stdout).trim(), tip);
}

/// Both steps refuse `value`, naming the variable and `reason`, though the default passes.
fn assert_override_refused(fx: &Fx, value: &str, reason: &str) {
    for step in [R10_STEP, R11_STEP] {
        let ran = run_overridden(fx, step, value);
        assert_r11_refuses(&ran, reason);
        assert!(
            ran.all().contains(OVERRIDE),
            "{step} does not name {OVERRIDE}:\n{}",
            ran.all()
        );
    }
}

#[test]
fn override_empty_refuses_and_never_uses_the_default() {
    let (fx, _tip) = fx_with_good_default();
    assert_override_refused(&fx, "", "is set but empty");
}

#[test]
fn override_relative_refuses_even_when_it_resolves() {
    // Given a relative value naming a directory with a valid pair from the working dir
    let (fx, _tip) = fx_with_good_default();
    let dist = fx.cwd.join("rel-brain/dist");
    write_exec(
        &dist.join("brain"),
        &version_script("brain 0.1.0 (abc1234def56)"),
        0o755,
    );
    fs::write(dist.join("brain_bin.cdx.json"), SBOM_OK).unwrap();
    assert_override_refused(&fx, "rel-brain", "is relative");
}

#[test]
fn override_missing_directory_refuses() {
    let (fx, _tip) = fx_with_good_default();
    let absent = fx.root.join("absent").display().to_string();
    assert_override_refused(&fx, &absent, "is not an existing directory");
}

#[test]
fn override_naming_a_file_refuses() {
    let (fx, _tip) = fx_with_good_default();
    let file = fx.root.join("a-file");
    fs::write(&file, "x\n").unwrap();
    assert_override_refused(
        &fx,
        &file.display().to_string(),
        "is not an existing directory",
    );
}

#[test]
fn override_is_held_to_the_dist_checks() {
    // Given an override whose dist/ is absent, then not executable, then has no SBOM,
    // then an SBOM for another component
    let (fx, _tip) = fx_with_good_default();
    let other = Fx::new();
    let value = other.repo.display().to_string();
    let refuses = |reason: &str| {
        let ran = run_overridden(&fx, R10_STEP, &value);
        assert_r11_refuses(&ran, reason);
        assert!(ran.all().contains(&other.dist_path_text()), "{}", ran.all());
    };
    refuses("does not exist");
    other.brain_script("brain 0.1.0 (abc1234def56)", 0o644);
    other.sbom(SBOM_OK);
    refuses("is not executable");
    other.brain_script("brain 0.1.0 (abc1234def56)", 0o755);
    fs::remove_file(other.dist.join("brain_bin.cdx.json")).unwrap();
    refuses("is not a regular file");
    other.sbom(&SBOM_OK.replace("\"name\":\"brain\"", "\"name\":\"other\""));
    refuses("metadata.component.name is not brain");
}

#[test]
fn override_is_held_to_the_source_checks() {
    // Given an override repository with a valid pair but a dirty tree
    let (fx, _tip) = fx_with_good_default();
    let other = Fx::new();
    repo_at_tip(&other);
    fs::write(other.repo.join("README.md"), "changed\n").unwrap();
    // When the R-11 step runs / Then the clean-tree leg refuses
    let ran = run_overridden(&fx, R11_STEP, &other.repo.display().to_string());
    assert_r11_refuses(&ran, "working tree is not clean");
}

#[test]
fn override_missing_through_just_stage_plugin_refuses_and_keeps_plugin() {
    // Given a valid default pair and an override naming no directory
    let (fx, _tip) = fx_with_good_default();
    let checkout = fixture_checkout(&fx.root);
    let (shims, marker) = refusing_cargo_shim(&fx.root);
    let staged = checkout.join("plugin");
    let before = snapshot(&staged);
    let absent = fx.root.join("absent").display().to_string();
    // When `just stage-plugin` runs
    let ran = stage_plugin(&checkout, &fx.home, &shims, Some(&absent));
    // Then it refuses before anything else, leaving plugin/ alone
    assert_refuses(&ran, &[OVERRIDE, "is not an existing directory"]);
    assert_eq!(snapshot(&staged), before, "plugin/ changed:\n{}", ran.all());
    assert!(!marker.exists(), "cargo ran:\n{}", ran.all());
}

#[test]
fn override_is_the_pair_just_stage_plugin_copies() {
    // Given two valid pairs, one under HOME and one at the override, and a cargo that
    // only writes the outputs the recipe expects of it
    let fx = Fx::new();
    fx.pair_reporting("aaaaaaaaaaaa");
    let other = Fx::new();
    other.pair_reporting("bbbbbbbbbbbb");
    let checkout = fixture_checkout(&fx.root);
    fs::create_dir_all(checkout.join("cmd/puck")).unwrap();
    fs::create_dir_all(checkout.join("plugin-public")).unwrap();
    fs::write(checkout.join("plugin-public/README.md"), "x\n").unwrap();
    for args in [&["init", "-q"][..], &["add", "plugin-public"][..]] {
        let status = Command::new("git")
            .current_dir(&checkout)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "fixture setup: git {args:?}");
    }
    let shims = fx.root.join("shims");
    write_exec(
        &shims.join("cargo"),
        "#!/bin/sh\n\
         case \"$1\" in\n\
         build) mkdir -p target/release && : > target/release/puck ;;\n\
         cyclonedx) : > cmd/puck/puck_bin.cdx.json ;;\n\
         *) exit 1 ;;\n\
         esac\n",
        0o755,
    );
    // When `just stage-plugin` runs with the override
    let value = other.repo.display().to_string();
    let ran = stage_plugin(&checkout, &fx.home, &shims, Some(&value));
    // Then the staged brain and its SBOM are the override's, byte for byte
    assert_eq!(ran.code(), Some(0), "staging failed:\n{}", ran.all());
    let staged = checkout.join("plugin");
    for (copy, source) in [
        ("bin/brain", "brain"),
        ("sbom/brain_bin.cdx.json", "brain_bin.cdx.json"),
    ] {
        assert_eq!(
            fs::read(staged.join(copy)).unwrap(),
            fs::read(other.dist.join(source)).unwrap(),
            "the staged {copy} is not the override's"
        );
    }
}
