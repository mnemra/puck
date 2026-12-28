//! R45's library-boundary criteria and R49's differential test of the
//! classification against plain `git`.
//!
//! The differential runs in two stages. **Stage 1** derives the populations
//! from `git` alone (`diff --raw`, `status --porcelain=v2 -z`, `ls-files`,
//! `hash-object --no-filters`, `check-ignore -v --no-index`, `ls-tree`) and
//! asserts set equality on `(state, path, mode, object id)` with the tool's
//! before any class is compared. **Stage 2** compares the classes entry for
//! entry. A `git` call that fails makes the run `inconclusive:`, never a
//! pass and never a skip. Every fixture first asserts R49's isolation probe.
//!
//! Each seeded control is its own permanent test asserting the differential
//! (or the criterion it controls) goes red under the seed and names the
//! failing assertion — the "recorded run" R49 asks for is this test's
//! existence and its green: a seed that stops failing the check fails the
//! suite.

// The root `clippy.toml` carve-out covers `unwrap`/`expect`/`panic` in test
// code, but not the two lints that fire on a `Result`-returning FUNCTION: the
// seeded controls return `Result<(), String>` so a red is a value a test can
// assert on, and their fixture setup unwraps on purpose — a broken fixture
// should panic, not become a (false) red.
#![expect(
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn,
    reason = "test fixtures inside Result-returning seeded controls; a broken fixture must panic"
)]

use std::collections::BTreeSet;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tempfile::TempDir;

use super::*;
use crate::refs;
use crate::test_support::{git, git_cmd, isolate};

// ─── fixture ───

struct Fx {
    repo: TempDir,
    holder: TempDir,
}

impl Fx {
    fn new() -> Self {
        isolate();
        let fx = Self {
            repo: TempDir::new().unwrap(),
            holder: TempDir::new().unwrap(),
        };
        git(fx.p(), &["init", "-q", "-b", "main"]);
        git(fx.p(), &["config", "user.name", "merge-core-tests"]);
        git(fx.p(), &["config", "user.email", "t@example.invalid"]);
        git(fx.p(), &["commit", "-q", "--allow-empty", "-m", "init #1"]);
        fx.assert_isolation_probe();
        fx
    }

    fn p(&self) -> &Path {
        self.repo.path()
    }

    fn wt_path(&self, name: &str) -> PathBuf {
        self.holder.path().join(name)
    }

    /// R49: a probe file under `.claude/agent-memory/` must report `??` from
    /// `git status` AND untracked from the library; anything else means an
    /// ignore source leaks in and the run is `inconclusive:`.
    fn assert_isolation_probe(&self) {
        let probe = self.holder.path().join("isolation-probe");
        std::fs::create_dir_all(&probe).unwrap();
        git(&probe, &["init", "-q", "-b", "main"]);
        let rel = ".claude/agent-memory/probe/MEMORY.md";
        std::fs::create_dir_all(probe.join(".claude/agent-memory/probe")).unwrap();
        std::fs::write(probe.join(rel), "probe\n").unwrap();
        let status = self.rg(&probe, &["status", "--porcelain", "--untracked-files=all"]);
        assert!(
            status.contains(&format!("?? {rel}")),
            "inconclusive: git reports the isolation probe as {status:?}, not `??`"
        );
        let repo = git2::Repository::open(&probe).unwrap();
        assert!(
            !repo.status_should_ignore(Path::new(rel)).unwrap(),
            "inconclusive: the library reports the isolation probe ignored"
        );
    }

    fn write_commit(&self, dir: &Path, files: &[(&str, &str)], msg: &str) {
        for (f, c) in files {
            let path = dir.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, c).unwrap();
            git(dir, &["add", "-f", f]);
        }
        git(dir, &["commit", "-q", "-m", msg]);
    }

    /// Branch `name` cut from `main`, with its own linked worktree.
    fn branch_wt(&self, name: &str, dir: &str) -> PathBuf {
        git(self.p(), &["branch", name, "main"]);
        let wt = self.wt_path(dir);
        git(
            self.p(),
            &["worktree", "add", "-q", wt.to_str().unwrap(), name],
        );
        wt
    }

    fn tool<I: Instruments>(
        &self,
        inst: &I,
        branch: &str,
        wt: Option<&Path>,
    ) -> Result<Content, MergeError> {
        let repo = git2::Repository::open(self.p()).unwrap();
        let main = refs::resolve_trunk(&repo).unwrap();
        let b = refs::resolve_branch(&repo, branch).unwrap();
        let tip = Tip::from_branch(&b);
        classify_with(
            inst,
            &repo,
            &main,
            Some(&tip),
            wt,
            Scope { committed: true },
        )
    }

    // ─── the plain-git reference (R49 stage 1 and 2) ───

    /// A `git` call that must succeed; otherwise the run is `inconclusive:`.
    fn rg(&self, dir: &Path, args: &[&str]) -> String {
        let out = git_cmd(dir, args).output().unwrap();
        assert!(
            out.status.success(),
            "inconclusive: `git -C {} {args:?}` exited {:?}: {}",
            dir.display(),
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn rg_try(&self, dir: &Path, args: &[&str]) -> Option<String> {
        let out = git_cmd(dir, args).output().unwrap();
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn ls_tree(&self, rev: &str, path: &str) -> Option<(u32, String)> {
        let out = self.rg(self.p(), &["ls-tree", rev, "--", path]);
        let (meta, _) = out.lines().next()?.split_once('\t')?;
        let mut it = meta.split(' ');
        let mode = u32::from_str_radix(it.next()?, 8).ok()?;
        it.next()?;
        Some((mode, it.next()?.to_string()))
    }

    fn ref_class(&self, tip: &str, path: &str, entry: Option<&(u32, String)>) -> &'static str {
        let on_main = self.ls_tree("main", path);
        match entry {
            None => {
                if on_main.is_none() {
                    "identical"
                } else {
                    "deletion-not-on-main"
                }
            }
            Some(e) => {
                if on_main.as_ref() == Some(e) {
                    return "identical";
                }
                let range = format!("{tip}..main");
                for c in self.rg(self.p(), &["rev-list", &range]).lines() {
                    if self.ls_tree(c, path).as_ref() == Some(e) {
                        return "superseded";
                    }
                }
                "absent"
            }
        }
    }

    fn hash_file(&self, wt: &Path, path: &str) -> (u32, String) {
        let abs = wt.join(path);
        let md = std::fs::symlink_metadata(&abs).unwrap();
        if md.file_type().is_symlink() {
            let target = std::fs::read_link(&abs).unwrap();
            let mut child = git_cmd(wt, &["hash-object", "--stdin"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(target.to_str().unwrap().as_bytes())
                .unwrap();
            let out = child.wait_with_output().unwrap();
            assert!(out.status.success(), "inconclusive: hash-object --stdin");
            return (
                0o120_000,
                String::from_utf8(out.stdout).unwrap().trim().to_string(),
            );
        }
        let mode = if md.permissions().mode() & 0o111 != 0 {
            0o100_755
        } else {
            0o100_644
        };
        let oid = self
            .rg(wt, &["hash-object", "--no-filters", "--", path])
            .trim()
            .to_string();
        (mode, oid)
    }

    /// The decisive ignore source of `path` is a `.gitignore` tracked at `tip`.
    fn decisive_is_tracked(&self, wt: &Path, tip: &str, path: &str) -> bool {
        let why = self
            .rg_try(wt, &["check-ignore", "-v", "--no-index", "--", path])
            .unwrap_or_default();
        let source = why.split(':').next().unwrap_or_default();
        if source.is_empty() || source.starts_with('/') {
            return false;
        }
        self.rg_try(self.p(), &["ls-tree", tip, "--", source])
            .is_some_and(|o| !o.trim().is_empty())
    }

    fn reference(&self, branch: &str, wt: &Path) -> Reference {
        let tip = self.rg(self.p(), &["rev-parse", branch]).trim().to_string();
        let mut entries: Vec<(Ref, &'static str)> = Vec::new();
        let mut push = |r: Ref, class: &'static str| {
            if !entries.iter().any(|(e, _)| *e == r) {
                entries.push((r, class));
            }
        };

        let bases = self
            .rg_try(self.p(), &["merge-base", "--all", &tip, "main"])
            .unwrap_or_default();
        for base in bases.lines() {
            let raw = self.rg(
                self.p(),
                &[
                    "diff",
                    "--raw",
                    "--no-abbrev",
                    "--no-renames",
                    "-z",
                    base,
                    &tip,
                ],
            );
            let mut toks = raw.split('\0');
            while let Some(head) = toks.next() {
                if head.is_empty() {
                    continue;
                }
                let path = toks.next().unwrap().to_string();
                let f: Vec<&str> = head.trim_start_matches(':').split(' ').collect();
                let entry = if f[4].starts_with('D') {
                    None
                } else {
                    Some((u32::from_str_radix(f[1], 8).unwrap(), f[3].to_string()))
                };
                let class = self.ref_class(&tip, &path, entry.as_ref());
                push(Ref::new("committed", &path, entry.as_ref()), class);
            }
        }

        let flags = self.rg(wt, &["ls-files", "-v"]);
        assert!(
            !flags
                .lines()
                .any(|l| l.starts_with("h ") || l.starts_with("S ")),
            "inconclusive: the fixture sets an assume-unchanged or skip-worktree bit"
        );
        let status = self.rg(
            wt,
            &[
                "status",
                "--porcelain=v2",
                "-z",
                "--untracked-files=all",
                "--no-renames",
                "--ignored=matching",
            ],
        );
        let ignored_files: Vec<String> = self
            .rg(wt, &["ls-files", "-o", "-i", "--exclude-standard"])
            .lines()
            .map(str::to_string)
            .collect();
        let mut outside_rows: BTreeSet<String> = BTreeSet::new();
        let mut untracked: Vec<String> = Vec::new();
        for row in status.split('\0').filter(|r| !r.is_empty()) {
            if let Some(path) = row.strip_prefix("? ") {
                untracked.push(path.to_string());
            } else if row.starts_with("1 ") {
                let f: Vec<&str> = row.splitn(9, ' ').collect();
                let (x, y) = (f[1].get(0..1).unwrap_or("."), f[1].get(1..2).unwrap_or("."));
                let (m_w, path) = (f[5], f[8]);
                if x != "." {
                    let entry = if x == "D" {
                        None
                    } else {
                        let ls = self.rg(wt, &["ls-files", "-s", "--", path]);
                        let mut it = ls.split_whitespace();
                        let mode = u32::from_str_radix(it.next().unwrap(), 8).unwrap();
                        Some((mode, it.next().unwrap().to_string()))
                    };
                    let class = self.ref_class(&tip, path, entry.as_ref());
                    push(Ref::new("staged", path, entry.as_ref()), class);
                }
                if y != "." {
                    let entry = if y == "D" {
                        None
                    } else {
                        let (_, oid) = self.hash_file(wt, path);
                        Some((u32::from_str_radix(m_w, 8).unwrap(), oid))
                    };
                    let class = self.ref_class(&tip, path, entry.as_ref());
                    push(Ref::new("worktree", path, entry.as_ref()), class);
                }
            } else if let Some(path) = row.strip_prefix("! ") {
                if self.decisive_is_tracked(wt, &tip, path) {
                    outside_rows.insert(path.to_string());
                    continue;
                }
                // A hidden directory is one row: expand it into its files.
                let files: Vec<String> = if path.ends_with('/') {
                    ignored_files
                        .iter()
                        .filter(|f| f.starts_with(path))
                        .cloned()
                        .collect()
                } else {
                    vec![path.to_string()]
                };
                untracked.extend(files);
            }
        }
        // Every ignored file a tracked `.gitignore` decided lies under an
        // outside row — an implementer never compares a file to a directory.
        let mut lower_bound_violations = Vec::new();
        for f in &ignored_files {
            if self.decisive_is_tracked(wt, &tip, f)
                && !outside_rows
                    .iter()
                    .any(|r| r == f || (r.ends_with('/') && f.starts_with(r.as_str())))
            {
                lower_bound_violations.push(f.clone());
            }
        }
        for path in untracked {
            let (mode, oid) = self.hash_file(wt, &path);
            let entry = (mode, oid);
            let class = self.ref_class(&tip, &path, Some(&entry));
            push(Ref::new("untracked", &path, Some(&entry)), class);
        }
        Reference {
            entries,
            outside: outside_rows,
            lower_bound_violations,
        }
    }
}

/// `(state, path, mode, oid)` — a deletion has mode `0` and no oid.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Ref {
    state: &'static str,
    path: String,
    mode: u32,
    oid: String,
}

impl Ref {
    fn new(state: &'static str, path: &str, entry: Option<&(u32, String)>) -> Self {
        Self {
            state,
            path: path.to_string(),
            mode: entry.map_or(0, |e| e.0),
            oid: entry.map_or_else(String::new, |e| e.1.clone()),
        }
    }

    fn of(e: &Entry) -> Self {
        Self {
            state: e.state.label(),
            path: e.path.clone(),
            mode: e.shape.map_or(0, |s| s.mode),
            oid: e.shape.map_or_else(String::new, |s| s.oid.to_string()),
        }
    }
}

struct Reference {
    entries: Vec<(Ref, &'static str)>,
    outside: BTreeSet<String>,
    lower_bound_violations: Vec<String>,
}

/// R49's two stages. The error's first words name the failing assertion and
/// the entry.
fn compare(tool: &Content, reference: &Reference) -> Result<(), String> {
    let tool_entries: Vec<&Entry> = tool.committed.iter().chain(&tool.working_tree).collect();
    let tool_set: BTreeSet<Ref> = tool_entries.iter().map(|e| Ref::of(e)).collect();
    let ref_set: BTreeSet<Ref> = reference.entries.iter().map(|(r, _)| r.clone()).collect();
    if let Some(extra) = tool_set.difference(&ref_set).next() {
        return Err(format!(
            "stage 1: entry {extra:?} is in the tool's population and not the reference's (reference population: {ref_set:?})"
        ));
    }
    if let Some(missing) = ref_set.difference(&tool_set).next() {
        return Err(format!(
            "stage 1: entry {missing:?} is in the reference's population and not the tool's"
        ));
    }
    let tool_outside: BTreeSet<String> = tool.outside.iter().cloned().collect();
    if tool_outside != reference.outside {
        return Err(format!(
            "stage 1: outside paths differ — tool {tool_outside:?}, reference {:?}",
            reference.outside
        ));
    }
    if let Some(v) = reference.lower_bound_violations.first() {
        return Err(format!(
            "stage 1: ignored file {v:?} is under no outside row"
        ));
    }
    for (r, class) in &reference.entries {
        let tool_class = tool_entries
            .iter()
            .find(|e| Ref::of(e) == *r)
            .map(|e| e.class.label());
        if tool_class != Some(*class) {
            return Err(format!(
                "stage 2: entry {r:?} is {tool_class:?} in the tool and {class:?} in the reference"
            ));
        }
    }
    Ok(())
}

fn differential<I: Instruments>(
    fx: &Fx,
    inst: &I,
    branch: &str,
    wt: &Path,
    mutate: impl FnOnce(&mut Content),
) -> Result<(), String> {
    let reference = fx.reference(branch, wt);
    let mut tool = fx
        .tool(inst, branch, Some(wt))
        .map_err(|e| format!("the tool refused: {e}"))?;
    mutate(&mut tool);
    compare(&tool, &reference)
}

// ─── seeded instruments ───

struct AttributeAllCommitted;
impl Instruments for AttributeAllCommitted {
    fn attribute(&self, _ctx: &AttrCtx<'_>, _rel: &str, _is_dir: bool) -> Attribution {
        Attribution::Committed
    }
}

struct AttributeNone;
impl Instruments for AttributeNone {
    fn attribute(&self, _ctx: &AttrCtx<'_>, _rel: &str, _is_dir: bool) -> Attribution {
        Attribution::Other
    }
}

/// The range bound removed: all of `main` is searched.
struct WidenedRange;
impl Instruments for WidenedRange {
    fn superseded_range(
        &self,
        repo: &git2::Repository,
        _tip: Option<git2::Oid>,
        main: git2::Oid,
    ) -> Result<Vec<git2::Oid>, MergeError> {
        let mut walk = repo.revwalk().unwrap();
        walk.push(main).unwrap();
        Ok(walk.map(Result::unwrap).collect())
    }
}

/// Mode comparison removed: the object id alone decides.
struct IgnoreMode;
impl Instruments for IgnoreMode {
    fn same_shape(&self, a: Shape, b: Shape) -> bool {
        a.oid == b.oid
    }
}

// ─── fixtures (i)–(iv) ───

/// (i) R45's squash-then-edit: `f` *superseded*, `g` *identical*.
fn fixture_i() -> (Fx, PathBuf) {
    let fx = Fx::new();
    fx.write_commit(fx.p(), &[("f", "v1\n")], "base #1");
    let wt = fx.branch_wt("feat", "wt-i");
    fx.write_commit(&wt, &[("f", "v2\n"), ("g", "w\n")], "feat #2");
    fx.write_commit(
        fx.p(),
        &[("f", "v2\n"), ("g", "w\n"), ("x", "x\n")],
        "squash #3",
    );
    fx.write_commit(fx.p(), &[("f", "v3\n")], "later #4");
    (fx, wt)
}

/// (ii) a branch wholly unlanded: every entry *absent* — the positive control.
fn fixture_ii() -> (Fx, PathBuf) {
    let fx = Fx::new();
    let wt = fx.branch_wt("feat", "wt-ii");
    fx.write_commit(&wt, &[("a.txt", "a\n"), ("b.txt", "b\n")], "feat #2");
    fx.write_commit(fx.p(), &[("unrelated", "u\n")], "main moves #3");
    (fx, wt)
}

/// (iii) a mixed working tree.
fn fixture_iii() -> (Fx, PathBuf) {
    let fx = Fx::new();
    fx.write_commit(
        fx.p(),
        &[(".gitignore", "*.log\n"), ("f", "base\n"), ("d.txt", "d\n")],
        "base #1",
    );
    let wt = fx.branch_wt("feat", "wt-iii");
    fx.write_commit(
        fx.p(),
        &[
            ("f", "staged\n"),
            ("ident.md", "same\n"),
            ("notes/a.md", "a\n"),
        ],
        "main moves #2",
    );
    std::fs::create_dir_all(fx.p().join(".git/info")).unwrap();
    std::fs::write(fx.p().join(".git/info/exclude"), "scratch.tmp\nnotes/\n").unwrap();
    std::fs::write(wt.join("ident.md"), "same\n").unwrap();
    std::fs::write(wt.join("absent.md"), "only here\n").unwrap();
    std::fs::write(wt.join("f"), "staged\n").unwrap();
    git(&wt, &["add", "f"]);
    std::fs::write(wt.join("f"), "worktree edit\n").unwrap();
    std::fs::remove_file(wt.join("d.txt")).unwrap();
    std::os::unix::fs::symlink("ident.md", wt.join("link")).unwrap();
    std::fs::write(wt.join("scratch.tmp"), "hidden by info/exclude\n").unwrap();
    std::fs::write(wt.join("build.log"), "hidden by the committed gitignore\n").unwrap();
    std::fs::create_dir_all(wt.join("notes/deep")).unwrap();
    std::fs::write(wt.join("notes/a.md"), "a\n").unwrap();
    std::fs::write(wt.join("notes/deep/b.md"), "b\n").unwrap();
    (fx, wt)
}

/// (iv) two merge bases (a criss-cross).
fn fixture_iv() -> (Fx, PathBuf) {
    let fx = Fx::new();
    fx.write_commit(fx.p(), &[("q", "q0\n"), ("r", "r0\n")], "base #1");
    let wt = fx.branch_wt("feat", "wt-iv");
    fx.write_commit(&wt, &[("q", "qx\n")], "x1 #2");
    let x1 = fx.rg(&wt, &["rev-parse", "HEAD"]).trim().to_string();
    fx.write_commit(fx.p(), &[("r", "rm\n")], "m1 #3");
    let m1 = fx.rg(fx.p(), &["rev-parse", "HEAD"]).trim().to_string();
    git(fx.p(), &["merge", "-q", "--no-ff", "-m", "m2 #4", &x1]);
    git(&wt, &["merge", "-q", "--no-ff", "--no-commit", &m1]);
    std::fs::write(wt.join("q"), "q0\n").unwrap();
    std::fs::write(wt.join("r"), "r0\n").unwrap();
    git(&wt, &["add", "q", "r"]);
    git(&wt, &["commit", "-q", "-m", "x2 #5"]);
    let bases = fx.rg(fx.p(), &["merge-base", "--all", "feat", "main"]);
    assert_eq!(
        bases.lines().count(),
        2,
        "inconclusive: the fixture must have two merge bases"
    );
    (fx, wt)
}

/// (v) R40 (p)'s attribution shapes the other fixtures lack: a file a DEEPER
/// committed `.gitignore` negates (`!keep.log`), a sibling the root rule still
/// hides, and a `.gitignore` that is NOT tracked at the tip (a source of its
/// own, and itself a file in the population).
fn fixture_v() -> (Fx, PathBuf) {
    let fx = Fx::new();
    fx.write_commit(
        fx.p(),
        &[(".gitignore", "*.log\n"), ("sub/.gitignore", "!keep.log\n")],
        "ignore logs, re-include one #1",
    );
    let wt = fx.branch_wt("feat", "wt-v");
    std::fs::write(wt.join("sub/keep.log"), "negated\n").unwrap();
    std::fs::write(wt.join("sub/other.log"), "root rule\n").unwrap();
    std::fs::create_dir_all(wt.join("loose")).unwrap();
    std::fs::write(wt.join("loose/.gitignore"), "*.tmp\n").unwrap();
    std::fs::write(wt.join("loose/a.tmp"), "untracked source\n").unwrap();
    (fx, wt)
}

// ─── R49: one test per fixture ───

#[test]
fn r49_fixture_v_negation_and_an_untracked_gitignore_match_git() {
    let (fx, wt) = fixture_v();
    assert_eq!(differential(&fx, &Real, "feat", &wt, |_| {}), Ok(()));
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    let untracked: Vec<&str> = tool.working_tree.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        untracked,
        vec!["loose/.gitignore", "loose/a.tmp", "sub/keep.log"],
        "the negated file, the untracked ignore file and what it hides are all classified"
    );
    assert_eq!(tool.outside, vec!["sub/other.log".to_string()]);
}

#[test]
fn r49_fixture_i_squash_then_edit_matches_git_and_has_both_classes() {
    let (fx, wt) = fixture_i();
    assert_eq!(differential(&fx, &Real, "feat", &wt, |_| {}), Ok(()));
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    let classes: Vec<(&str, &str)> = tool
        .committed
        .iter()
        .map(|e| (e.path.as_str(), e.class.label()))
        .collect();
    assert_eq!(classes, vec![("f", "superseded"), ("g", "identical")]);
}

#[test]
fn r49_fixture_ii_wholly_unlanded_every_entry_is_absent() {
    let (fx, wt) = fixture_ii();
    assert_eq!(differential(&fx, &Real, "feat", &wt, |_| {}), Ok(()));
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    assert!(
        tool.committed.iter().all(|e| e.class == Class::Absent) && !tool.committed.is_empty(),
        "the positive control must contain absent entries: {tool:?}"
    );
}

#[test]
fn r49_fixture_iii_mixed_working_tree_matches_git() {
    let (fx, wt) = fixture_iii();
    assert_eq!(differential(&fx, &Real, "feat", &wt, |_| {}), Ok(()));
}

#[test]
fn r49_fixture_iv_two_merge_bases_match_git_and_hold_the_union() {
    let (fx, wt) = fixture_iv();
    assert_eq!(differential(&fx, &Real, "feat", &wt, |_| {}), Ok(()));
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    let paths: Vec<&str> = tool.committed.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["q", "r"],
        "a path changed against only one base is in it"
    );
}

// ─── R49: the six seeded reds ───

/// Seed 1 — fixture (ii) under a classifier returning *identical* for every
/// entry: stage 2 names the entry.
#[test]
fn r49_seed_1_all_identical_classifier_is_red_on_fixture_ii() {
    let (fx, wt) = fixture_ii();
    let red = differential(&fx, &Real, "feat", &wt, |c| {
        for e in c.committed.iter_mut().chain(&mut c.working_tree) {
            e.class = Class::Identical;
        }
    });
    let msg = red.expect_err("an all-identical classifier must fail the differential");
    assert!(msg.starts_with("stage 2: entry Ref"), "{msg}");
}

/// Seed 2 — a classifier that drops the staged member of (iii)'s
/// staged-and-worktree pair: stage 1 names the entry.
#[test]
fn r49_seed_2_dropping_the_staged_member_is_red_at_stage_1() {
    let (fx, wt) = fixture_iii();
    let red = differential(&fx, &Real, "feat", &wt, |c| {
        c.working_tree
            .retain(|e| !(e.state == State::Staged && e.path == "f"));
    });
    let msg = red.expect_err("a dropped entry must fail stage 1");
    assert!(
        msg.starts_with("stage 1: entry Ref { state: \"staged\", path: \"f\""),
        "{msg}"
    );
}

/// Seed 3 — a classifier that drops a file inside the `info/exclude`-hidden
/// directory: stage 1 names the entry.
#[test]
fn r49_seed_3_dropping_a_file_in_a_hidden_directory_is_red_at_stage_1() {
    let (fx, wt) = fixture_iii();
    let red = differential(&fx, &Real, "feat", &wt, |c| {
        c.working_tree.retain(|e| e.path != "notes/deep/b.md");
    });
    let msg = red.expect_err("a dropped entry must fail stage 1");
    assert!(msg.contains("path: \"notes/deep/b.md\""), "{msg}");
    assert!(msg.starts_with("stage 1:"), "{msg}");
}

/// Seed 4 — the attribution seeded to name a tracked `.gitignore` for every
/// path: the `info/exclude` file is outside for the tool and untracked for
/// the reference, so stage 1 fails on that file.
#[test]
fn r49_seed_4_attribution_naming_a_tracked_gitignore_everywhere_is_red_at_stage_1() {
    let (fx, wt) = fixture_iii();
    let red = differential(&fx, &AttributeAllCommitted, "feat", &wt, |_| {});
    let msg = red.expect_err("an over-eager attribution must fail stage 1");
    assert!(msg.starts_with("stage 1:"), "{msg}");
    assert!(
        msg.contains("scratch.tmp") || msg.contains("notes"),
        "{msg}"
    );
}

/// R45 pre-base-revert criterion: the branch sets `f` to the version it had
/// two commits before the base — in `main`'s history, in no commit of
/// `<T>..main`: *absent*.
fn pre_base_revert<I: Instruments>(inst: &I) -> Result<(), String> {
    let fx = Fx::new();
    fx.write_commit(fx.p(), &[("f", "v0\n")], "f v0 #1");
    fx.write_commit(fx.p(), &[("f", "v1\n")], "f v1 #2");
    fx.write_commit(fx.p(), &[("f", "v2\n")], "f v2 #3");
    let wt = fx.branch_wt("feat", "wt-revert");
    fx.write_commit(&wt, &[("f", "v0\n")], "feat reverts f #4");
    fx.write_commit(fx.p(), &[("unrelated", "u\n")], "main moves #5");
    let tool = fx
        .tool(inst, "feat", Some(&wt))
        .map_err(|e| e.to_string())?;
    let got: Vec<(&str, &str)> = tool
        .committed
        .iter()
        .map(|e| (e.path.as_str(), e.class.label()))
        .collect();
    if got == vec![("f", "absent")] {
        Ok(())
    } else {
        Err(format!("pre-base revert: expected f absent, got {got:?}"))
    }
}

#[test]
fn r45_a_branch_reverting_a_file_to_a_pre_base_version_is_absent() {
    assert_eq!(pre_base_revert(&Real), Ok(()));
}

/// Seed 5 — the range bound removed (all of `main` searched): the class
/// becomes *superseded* and the criterion above goes red.
#[test]
fn r49_seed_5_widening_the_range_to_all_of_main_is_red_on_the_pre_base_revert() {
    let msg = pre_base_revert(&WidenedRange).expect_err("a widened range must fail");
    assert!(msg.contains("expected f absent"), "{msg}");
    assert!(msg.contains("superseded"), "{msg}");
}

/// R45 `chmod` criterion: an untracked `n.md` byte-identical to `main`'s is
/// *identical*; after `chmod +x` it is *absent*.
fn chmod_criterion<I: Instruments>(inst: &I) -> Result<(), String> {
    let fx = Fx::new();
    let wt = fx.branch_wt("feat", "wt-mode");
    fx.write_commit(fx.p(), &[("n.md", "note\n")], "main gains n.md #2");
    std::fs::write(wt.join("n.md"), "note\n").unwrap();
    let filemode = fx.rg(&wt, &["config", "--get", "core.filemode"]);
    assert_eq!(filemode.trim(), "true", "inconclusive: core.filemode");
    let same = fx
        .tool(inst, "feat", Some(&wt))
        .map_err(|e| e.to_string())?;
    if same
        .working_tree
        .iter()
        .map(|e| e.class)
        .collect::<Vec<_>>()
        != vec![Class::Identical]
    {
        return Err(format!("identical bytes and mode: {same:?}"));
    }
    std::fs::set_permissions(wt.join("n.md"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let chmoded = fx
        .tool(inst, "feat", Some(&wt))
        .map_err(|e| e.to_string())?;
    if chmoded
        .working_tree
        .iter()
        .map(|e| e.class)
        .collect::<Vec<_>>()
        == vec![Class::Absent]
    {
        Ok(())
    } else {
        Err(format!(
            "chmod criterion: expected absent after chmod +x, got {:?}",
            chmoded.working_tree
        ))
    }
}

#[test]
fn r45_a_different_mode_is_absent() {
    assert_eq!(chmod_criterion(&Real), Ok(()));
}

/// Seed 6 — mode comparison removed: the `chmod` criterion goes red.
#[test]
fn r49_seed_6_removing_the_mode_comparison_is_red_on_the_chmod_criterion() {
    let msg = chmod_criterion(&IgnoreMode).expect_err("mode comparison removed must fail");
    assert!(msg.contains("chmod criterion"), "{msg}");
}

// ─── R45 library-boundary: the attribution seeds ───

/// `.claude/settings.local.json` ignored only by `info/exclude` is
/// *untracked* (classified), not outside.
fn info_exclude_is_untracked<I: Instruments>(inst: &I) -> Result<(), String> {
    let fx = Fx::new();
    let wt = fx.branch_wt("feat", "wt-attr");
    std::fs::create_dir_all(fx.p().join(".git/info")).unwrap();
    std::fs::write(fx.p().join(".git/info/exclude"), "settings.local.json\n").unwrap();
    std::fs::create_dir_all(wt.join(".claude")).unwrap();
    std::fs::write(wt.join(".claude/settings.local.json"), "{}\n").unwrap();
    let tool = fx
        .tool(inst, "feat", Some(&wt))
        .map_err(|e| e.to_string())?;
    let got: Vec<(&str, &str, &str)> = tool
        .working_tree
        .iter()
        .map(|e| (e.state.label(), e.class.label(), e.path.as_str()))
        .collect();
    if got == vec![("untracked", "absent", ".claude/settings.local.json")]
        && tool.outside.is_empty()
    {
        Ok(())
    } else {
        Err(format!(
            "info/exclude criterion: got {got:?} outside {:?}",
            tool.outside
        ))
    }
}

/// `target/x.o` under a committed `.gitignore` is outside the population.
fn committed_gitignore_is_outside<I: Instruments>(inst: &I) -> Result<(), String> {
    let fx = Fx::new();
    fx.write_commit(fx.p(), &[(".gitignore", "target/\n")], "ignore target #1");
    let wt = fx.branch_wt("feat", "wt-out");
    std::fs::create_dir_all(wt.join("target")).unwrap();
    std::fs::write(wt.join("target/x.o"), "obj").unwrap();
    let tool = fx
        .tool(inst, "feat", Some(&wt))
        .map_err(|e| e.to_string())?;
    if tool.working_tree.is_empty() && tool.outside == vec!["target/".to_string()] {
        Ok(())
    } else {
        Err(format!(
            "committed-gitignore criterion: got {:?} outside {:?}",
            tool.working_tree, tool.outside
        ))
    }
}

#[test]
fn r45_attribution_classifies_info_exclude_and_releases_a_committed_gitignore() {
    assert_eq!(info_exclude_is_untracked(&Real), Ok(()));
    assert_eq!(committed_gitignore_is_outside(&Real), Ok(()));
}

/// Seeded control, library boundary: an attribution naming a tracked
/// `.gitignore` for every path makes the `info/exclude` criterion fail.
#[test]
fn r45_seeded_attribution_naming_a_tracked_gitignore_everywhere_fails_info_exclude() {
    let msg = info_exclude_is_untracked(&AttributeAllCommitted).expect_err("must fail");
    assert!(msg.contains("info/exclude criterion"), "{msg}");
}

/// Seeded control, library boundary: an attribution that always answers
/// "cannot decide" makes every `!` row untracked, so the committed-`.gitignore`
/// criterion fails.
#[test]
fn r45_seeded_attribution_that_cannot_decide_fails_the_committed_gitignore_criterion() {
    let msg = committed_gitignore_is_outside(&AttributeNone).expect_err("must fail");
    assert!(msg.contains("committed-gitignore criterion"), "{msg}");
}

// ─── R45 library-boundary: shapes the CLI also covers ───

#[test]
fn r45_a_staged_then_edited_path_is_two_entries_classified_separately() {
    let fx = Fx::new();
    fx.write_commit(fx.p(), &[("f", "base\n")], "base #1");
    let wt = fx.branch_wt("feat", "wt-pair");
    fx.write_commit(fx.p(), &[("f", "staged\n")], "main takes f #2");
    std::fs::write(wt.join("f"), "staged\n").unwrap();
    git(&wt, &["add", "f"]);
    std::fs::write(wt.join("f"), "worktree only\n").unwrap();
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    let got: Vec<(&str, &str)> = tool
        .working_tree
        .iter()
        .map(|e| (e.state.label(), e.class.label()))
        .collect();
    assert_eq!(got, vec![("staged", "identical"), ("worktree", "absent")]);
}

#[test]
fn r45_an_unrelated_history_classifies_every_entry_of_the_tips_tree() {
    let fx = Fx::new();
    let wt = fx.branch_wt("feat", "wt-orphan");
    git(&wt, &["checkout", "-q", "--orphan", "feat-tmp"]);
    fx.write_commit(&wt, &[("o.txt", "orphan\n")], "orphan root #2");
    git(fx.p(), &["branch", "-f", "feat", "feat-tmp"]);
    git(&wt, &["checkout", "-q", "feat"]);
    git(fx.p(), &["branch", "-D", "feat-tmp"]);
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    let got: Vec<(&str, &str)> = tool
        .committed
        .iter()
        .map(|e| (e.path.as_str(), e.class.label()))
        .collect();
    assert_eq!(got, vec![("o.txt", "absent")]);
}

#[test]
fn r45_a_directory_the_walk_cannot_open_is_exit_3_naming_it() {
    let fx = Fx::new();
    let wt = fx.branch_wt("feat", "wt-unopenable");
    std::fs::create_dir_all(wt.join("notes")).unwrap();
    std::fs::write(wt.join("notes/lesson.md"), "lesson\n").unwrap();
    std::fs::set_permissions(wt.join("notes"), std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(wt.join("notes")).is_ok() {
        std::fs::set_permissions(wt.join("notes"), std::fs::Permissions::from_mode(0o755)).unwrap();
        panic!("inconclusive: chmod 000 does not make a directory unopenable (running as root?)");
    }
    // The library alone reports nothing for this directory (it is skipped as
    // if absent) — the tool's own walk is what refuses.
    let result = fx.tool(&Real, "feat", Some(&wt));
    std::fs::set_permissions(wt.join("notes"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let err = result.expect_err("an unopenable directory must refuse");
    assert_eq!(err.exit_code(), 3);
    assert!(err.to_string().contains("notes"), "{err}");
}

/// R40 (o): the clean filter never runs, and the hash is the raw bytes'.
#[test]
fn r45_the_clean_filter_never_runs_and_the_hash_is_of_the_raw_bytes() {
    let fx = Fx::new();
    fx.write_commit(
        fx.p(),
        &[(".gitattributes", "*.txt filter=strip\n")],
        "attrs #1",
    );
    let wt = fx.branch_wt("feat", "wt-filter");
    fx.write_commit(fx.p(), &[("t.txt", "keep\n")], "main gains t.txt #2");
    let marker = fx.holder.path().join("filter-ran");
    let cmd = format!("touch '{}' && sed '/^STRIP$/d'", marker.display());
    git(fx.p(), &["config", "filter.strip.clean", &cmd]);
    std::fs::write(wt.join("t.txt"), "keep\nSTRIP\n").unwrap();

    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();
    assert!(!marker.exists(), "the clean driver ran");
    assert_eq!(tool.working_tree.len(), 1);
    assert_eq!(tool.working_tree[0].class, Class::Absent);
    // Positive control: `git add` DOES run the driver, so its absence above
    // proves the tool never ran it.
    git(&wt, &["add", "t.txt"]);
    assert!(marker.exists(), "positive control: the driver works");
}

/// R40 (o), pinned: `Oid::hash_file` is the UNFILTERED hash. With
/// `core.autocrlf` on and CRLF bytes on disk, `git hash-object <file>` (which
/// applies the filter) differs from `--no-filters`, and the library's matches
/// the latter.
#[test]
fn r40_o_hash_file_equals_hash_object_no_filters_and_not_the_filtered_hash() {
    let fx = Fx::new();
    git(fx.p(), &["config", "core.autocrlf", "true"]);
    let file = fx.p().join("crlf.txt");
    std::fs::write(&file, "one\r\ntwo\r\n").unwrap();
    let library = git2::Oid::hash_file(git2::ObjectType::Blob, &file)
        .unwrap()
        .to_string();
    let unfiltered = fx
        .rg(fx.p(), &["hash-object", "--no-filters", "crlf.txt"])
        .trim()
        .to_string();
    let filtered = fx
        .rg(fx.p(), &["hash-object", "crlf.txt"])
        .trim()
        .to_string();
    assert_ne!(
        unfiltered, filtered,
        "inconclusive: autocrlf did not change the hash, so this fixture proves nothing"
    );
    assert_eq!(library, unfiltered);
    // And the tool's shape for the same file is the unfiltered one.
    let shape = hash_on_disk(&file, "crlf.txt", true, None).unwrap();
    assert_eq!(shape.oid.to_string(), unfiltered);
}

/// R46's `<path>` is rendered as `git status --porcelain` renders it, and
/// `ignored-removed:` rows as `git status --porcelain=v2` prints them — for
/// names git quotes (a space, a non-ASCII byte, a quote, a tab).
#[test]
fn paths_render_as_git_status_renders_them() {
    let fx = Fx::new();
    fx.write_commit(fx.p(), &[(".gitignore", "*.log\n")], "ignore logs #1");
    let wt = fx.branch_wt("feat", "wt-render");
    let names = [
        "u space.md",
        "\u{e9}.md",
        "q\"uote.md",
        "t\tab.md",
        "plain.md",
    ];
    let hidden = ["sp ace.log", "\u{e9}.log", "plain.log"];
    for n in names.iter().chain(&hidden) {
        std::fs::write(wt.join(n), "x\n").unwrap();
    }
    let tool = fx.tool(&Real, "feat", Some(&wt)).unwrap();

    let v1 = fx.rg(&wt, &["status", "--porcelain", "--untracked-files=all"]);
    let git_v1: BTreeSet<String> = v1
        .lines()
        .filter_map(|l| l.strip_prefix("?? "))
        .map(str::to_string)
        .collect();
    let tool_v1: BTreeSet<String> = tool.working_tree.iter().map(|e| e.shown.clone()).collect();
    assert_eq!(tool_v1, git_v1, "R46 <path> vs `status --porcelain`");

    let v2 = fx.rg(
        &wt,
        &[
            "status",
            "--porcelain=v2",
            "--untracked-files=all",
            "--ignored=matching",
        ],
    );
    let git_v2: BTreeSet<String> = v2
        .lines()
        .filter_map(|l| l.strip_prefix("! "))
        .map(str::to_string)
        .collect();
    let tool_v2: BTreeSet<String> = tool.outside.iter().cloned().collect();
    assert_eq!(
        tool_v2, git_v2,
        "ignored-removed rows vs `status --porcelain=v2`"
    );
}

// ─── R46's path rendering ───

#[test]
fn quote_path_follows_git_status() {
    assert_eq!(quote_path("plain.md", true, true), "plain.md");
    assert_eq!(quote_path("a b.md", true, true), "\"a b.md\"");
    assert_eq!(quote_path("a b.md", false, true), "a b.md");
    assert_eq!(
        quote_path("a b \u{e9}.md", true, true),
        "\"a b \\303\\251.md\""
    );
    assert_eq!(quote_path("\u{e9}", true, false), "\u{e9}");
    assert_eq!(quote_path("t\tab\"q\\", true, true), "\"t\\tab\\\"q\\\\\"");
}
