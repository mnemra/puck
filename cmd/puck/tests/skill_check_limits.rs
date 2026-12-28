// Same carve-out as `canon_check_records.rs`: clippy.toml's
// allow-unwrap-in-tests covers #[test] fns, not these fixture helpers.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for puck skill check-limits (#3777)"
)]

//! End-to-end proof against the BUILT `puck` binary that `skill check-limits`
//! fails on a seeded violation, passes on a clean tree, and refuses an empty
//! range (`P-TrustworthySignal`: the gate demonstrably fails when it should).

mod support;

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;

struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    /// A clean tree: one small skill under each root, empty exclusions.
    fn clean() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let t = Self { _dir: dir, root };
        t.file("plugin-public/skills/a/SKILL.md", "# a\nbody\n");
        t.file("plugin-private/skills/b/SKILL.md", "# b\nbody\n");
        t.file("skill-limits.toml", "");
        t
    }

    fn file(&self, rel: &str, body: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn run(&self) -> assert_cmd::assert::Assert {
        self.run_with_min("1")
    }

    fn run_with_min(&self, min: &str) -> assert_cmd::assert::Assert {
        let puck_home = tempfile::tempdir().unwrap();
        Command::from_std(support::puck(Some(puck_home.path()), true))
            .args([
                "skill",
                "check-limits",
                "--min-skills-per-root",
                min,
                "--repo-root",
            ])
            .arg(&self.root)
            .assert()
    }
}

#[test]
fn clean_tree_passes() {
    Tree::clean()
        .run()
        .code(0)
        .stdout(predicate::str::contains("skill check-limits: ok"));
}

#[test]
fn seeded_token_overrun_fails_with_a_labelled_estimate() {
    let t = Tree::clean();
    t.file("plugin-private/skills/b/SKILL.md", &"x".repeat(16_501));
    t.run().code(1).stdout(predicate::str::contains(
        "plugin-private/skills/b/SKILL.md: tokens: est-tokens(bytes/3.3) 5001 > limit 5000",
    ));
}

#[test]
fn seeded_line_overrun_fails() {
    let t = Tree::clean();
    t.file("plugin-public/skills/a/SKILL.md", &"x\n".repeat(501));
    t.run().code(1).stdout(predicate::str::contains(
        "plugin-public/skills/a/SKILL.md: lines: 501 lines > limit 500",
    ));
}

#[test]
fn seeded_reference_without_toc_fails_and_with_toc_passes() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/a/references/deep/r.md",
        &"x\n".repeat(101),
    );
    t.run().code(1).stdout(predicate::str::contains(
        "plugin-public/skills/a/references/deep/r.md: toc:",
    ));
    t.file(
        "plugin-public/skills/a/references/deep/r.md",
        &format!("## Contents\n{}", "x\n".repeat(120)),
    );
    t.run().code(0);
}

#[test]
fn exclusion_with_reason_excuses_and_stale_or_missing_entries_fail() {
    let t = Tree::clean();
    t.file("plugin-public/skills/a/SKILL.md", &"x".repeat(17_000));
    let entry = |skill: &str, reason: &str| {
        format!("[[exclude]]\nskill = \"{skill}\"\nlimits = [\"tokens\"]\nreason = \"{reason}\"\n")
    };
    t.file(
        "skill-limits.toml",
        &entry("plugin-public/skills/a", "reviewed"),
    );
    t.run().code(0);

    t.file("skill-limits.toml", &entry("plugin-public/skills/a", " "));
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-no-reason"));

    t.file(
        "skill-limits.toml",
        &entry("plugin-public/skills/gone", "r"),
    );
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-missing-path"));

    t.file("plugin-public/skills/a/SKILL.md", "small\n");
    t.file("skill-limits.toml", &entry("plugin-public/skills/a", "r"));
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-stale"));
}

#[test]
fn zero_skill_md_refuses_with_exit_2() {
    let t = Tree::clean();
    fs::remove_file(t.root.join("plugin-public/skills/a/SKILL.md")).unwrap();
    fs::remove_file(t.root.join("plugin-private/skills/b/SKILL.md")).unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("zero SKILL.md"));
}

#[test]
fn missing_exclusions_file_or_skill_root_refuses_with_exit_2() {
    let t = Tree::clean();
    fs::remove_file(t.root.join("skill-limits.toml")).unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("reading exclusions file"));
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-private/skills")).unwrap();
    t.run().code(2).stderr(predicate::str::contains(
        "plugin-private/skills does not exist",
    ));
}

/// The public copy of the repository has no `plugin-private/` at all. Only
/// that absence is waived; the public root keeps its floor and its limits.
#[test]
fn a_public_copy_without_plugin_private_is_checked_over_the_public_root() {
    let public_copy = || {
        let t = Tree::clean();
        fs::remove_dir_all(t.root.join("plugin-private")).unwrap();
        t
    };
    public_copy()
        .run()
        .code(0)
        .stdout(predicate::str::contains("skill check-limits: ok"));
    let t = public_copy();
    t.file("plugin-public/skills/a/SKILL.md", &"x".repeat(16_501));
    t.run().code(1).stdout(predicate::str::contains(
        "plugin-public/skills/a/SKILL.md: tokens:",
    ));
    public_copy()
        .run_with_min("2")
        .code(2)
        .stderr(predicate::str::contains("under plugin-public/skills"));
    // The empty-range refusal names only the roots it searched.
    let t = public_copy();
    fs::remove_file(t.root.join("plugin-public/skills/a/SKILL.md")).unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("zero SKILL.md"))
        .stderr(predicate::str::contains("plugin-public/skills"))
        .stderr(predicate::str::contains("plugin-private").not());
    // A file where the private root should be is not an absence.
    let t = public_copy();
    t.file("plugin-private", "not a directory\n");
    t.run().code(2);
}

#[cfg(unix)]
#[test]
fn symlinked_skill_dir_or_file_refuses_with_exit_2_naming_the_path() {
    use std::os::unix::fs::symlink;
    let t = Tree::clean();
    t.file("elsewhere/SKILL.md", &"x".repeat(40_000));
    symlink(
        t.root.join("elsewhere"),
        t.root.join("plugin-public/skills/linked"),
    )
    .unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("plugin-public/skills/linked"))
        .stdout(predicate::str::contains("skill check-limits: ok").not());

    let t = Tree::clean();
    t.file("elsewhere.md", "body\n");
    symlink(
        t.root.join("elsewhere.md"),
        t.root.join("plugin-public/skills/a/ref.md"),
    )
    .unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("plugin-public/skills/a/ref.md"));
}

#[test]
fn min_skills_per_root_refuses_below_and_passes_at_the_threshold() {
    let t = Tree::clean();
    t.run_with_min("1").code(0);
    t.run_with_min("2")
        .code(2)
        .stderr(predicate::str::contains("below --min-skills-per-root 2"));
    fs::remove_file(t.root.join("plugin-private/skills/b/SKILL.md")).unwrap();
    t.run_with_min("1")
        .code(2)
        .stderr(predicate::str::contains("under plugin-private/skills"));
}

#[test]
fn file_keyed_toc_exclusion_excuses_one_file_and_reconciles() {
    let t = Tree::clean();
    let r = "plugin-private/skills/b/SKILL.redline.md";
    t.file(r, &"x\n".repeat(150));
    t.run().code(1);
    let entry = |file: &str, reason: &str| {
        format!("[[exclude]]\nfile = \"{file}\"\nlimits = [\"toc\"]\nreason = \"{reason}\"\n")
    };
    t.file("skill-limits.toml", &entry(r, "review copy"));
    t.run().code(0);
    t.file("skill-limits.toml", &entry(r, " "));
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-no-reason"));
    t.file(
        "skill-limits.toml",
        &entry("plugin-private/skills/b/nope.md", "r"),
    );
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-missing-path"));
    t.file(r, &format!("# Contents\n{}", "x\n".repeat(150)));
    t.file("skill-limits.toml", &entry(r, "r"));
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-stale"));
    t.file(
        "skill-limits.toml",
        "[[exclude]]\nfile = \"x.md\"\nlimits = [\"tokens\"]\nreason = \"r\"\n",
    );
    t.run()
        .code(2)
        .stderr(predicate::str::contains("not valid on this entry kind"));
}
