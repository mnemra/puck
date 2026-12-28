// Same carve-out as `skill_check_limits.rs`: clippy.toml's
// allow-unwrap-in-tests covers #[test] fns, not these fixture helpers.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for puck skill check-markers (#3784)"
)]

//! End-to-end proof against the BUILT `puck` binary that `skill check-markers`
//! fails on a seeded marker, passes on a clean tree, fails a stale exclusion,
//! and refuses an empty range, an unreadable exclusions file, an unreadable
//! skill file and a symlink (it is a control: every inoperable state is
//! non-zero, never a pass).

mod support;

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;

struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
    /// Written but left out of the index the next run sees.
    untracked: Vec<String>,
}

impl Tree {
    /// A clean tree: one small markdown file under each root, empty exclusions.
    fn clean() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let t = Self {
            _dir: dir,
            root,
            untracked: Vec::new(),
        };
        t.file("plugin-public/skills/a/SKILL.md", "# a\nbody\n");
        t.file("plugin-private/skills/b/SKILL.md", "# b\nbody\n");
        t.file("CLAUDE.md", "# project\nbody\n");
        t.file(".claude/skills/d/SKILL.md", "# d\nbody\n");
        t.file("plugin-public/rules/core/r.md", "body\n");
        t.file("plugin-private/rules/p.md", "body\n");
        t.file("plugin-public/agents/A.md", "body\n");
        t.file("plugin-public/commands/c.md", "body\n");
        t.file("skill-markers.toml", "");
        t
    }

    fn untracked(&mut self, rel: &str, body: &str) {
        self.file(rel, body);
        self.untracked.push(rel.to_owned());
    }

    /// Makes the tree a git repository whose index holds every file but the
    /// `untracked` ones. FORCE: the runner's own global ignore must not decide
    /// what the fixture tracks.
    fn stage(&self) {
        let repo = git2::Repository::init(&self.root).unwrap();
        let mut index = repo.index().unwrap();
        index.clear().unwrap();
        let mut skip = |path: &std::path::Path, _: &[u8]| {
            i32::from(self.untracked.iter().any(|u| path.to_str() == Some(u)))
        };
        index
            .add_all(["*"], git2::IndexAddOption::FORCE, Some(&mut skip))
            .unwrap();
        index.write().unwrap();
    }

    fn remove(&self, rel: &str) {
        let p = self.root.join(rel);
        if p.is_dir() {
            fs::remove_dir_all(p).unwrap();
        } else {
            fs::remove_file(p).unwrap();
        }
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
        self.stage();
        self.run_unstaged(min)
    }

    fn run_unstaged(&self, min: &str) -> assert_cmd::assert::Assert {
        let puck_home = tempfile::tempdir().unwrap();
        Command::from_std(support::puck(Some(puck_home.path()), true))
            .args([
                "skill",
                "check-markers",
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
        .stdout(predicate::str::contains("skill check-markers: ok"));
}

#[test]
fn seeded_marker_in_a_skill_fails_with_path_and_line() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/b/SKILL.md",
        "# b\nruled 2026-10-06\n",
    );
    t.run().code(1).stdout(predicate::str::contains(
        "plugin-private/skills/b/SKILL.md:2: marker-iso-date:",
    ));
}

#[test]
fn seeded_marker_in_a_reference_fails_and_a_plain_note_is_out_of_range() {
    let t = Tree::clean();
    t.file("plugin-public/skills/a/notes.md", "open as #3518\n");
    t.run().code(0);
    t.file(
        "plugin-public/skills/a/references/deep/x.md",
        "open as #3518\n",
    );
    t.run().code(1).stdout(predicate::str::contains(
        "plugin-public/skills/a/references/deep/x.md:1: marker-task-ref:",
    ));
}

#[test]
fn an_exclusion_excuses_its_listed_shape_and_a_stale_shape_fails() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/a/references/n.md",
        "checked 2026-10-07\n",
    );
    let entry = "[[exclude]]\nfile = \"plugin-public/skills/a/references/n.md\"\n\
                 shapes = [\"marker-iso-date\"]\nreason = \"licence\"\n";
    t.file("skill-markers.toml", entry);
    t.run().code(0);
    t.file("plugin-public/skills/a/references/n.md", "no marker now\n");
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-stale"));
}

#[test]
fn an_exclusion_does_not_excuse_a_shape_it_does_not_list() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/a/references/n.md",
        "checked 2026-10-07, open as #3518\n",
    );
    let entry = "[[exclude]]\nfile = \"plugin-public/skills/a/references/n.md\"\n\
                 shapes = [\"marker-iso-date\"]\nreason = \"licence\"\n";
    t.file("skill-markers.toml", entry);
    t.run()
        .code(1)
        .stdout(predicate::str::contains("n.md:1: marker-task-ref:"))
        .stdout(predicate::str::contains("marker-iso-date").not());
}

#[test]
fn an_emptied_skill_root_is_refused_by_the_per_root_floor() {
    let t = Tree::clean();
    fs::remove_file(t.root.join("plugin-private/skills/b/SKILL.md")).unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("below --min-skills-per-root"));
}

#[test]
fn zero_files_in_range_is_refused_even_with_the_floor_off() {
    let t = Tree::clean();
    fs::remove_file(t.root.join("plugin-public/skills/a/SKILL.md")).unwrap();
    fs::remove_file(t.root.join("plugin-private/skills/b/SKILL.md")).unwrap();
    t.run_with_min("0")
        .code(2)
        .stderr(predicate::str::contains("zero files in range"));
}

#[test]
fn missing_exclusions_file_is_inoperable() {
    let t = Tree::clean();
    fs::remove_file(t.root.join("skill-markers.toml")).unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("reading exclusions file"));
}

#[test]
fn malformed_exclusions_file_is_inoperable_and_says_why() {
    let t = Tree::clean();
    t.file("skill-markers.toml", "not toml [");
    t.run()
        .code(2)
        .stderr(predicate::str::contains("parsing exclusions TOML"));
}

#[test]
fn non_utf8_file_in_range_is_inoperable_and_says_why() {
    let t = Tree::clean();
    fs::write(
        t.root.join("plugin-public/skills/a/SKILL.md"),
        [0xff, 0xfe, 0x41],
    )
    .unwrap();
    t.run()
        .code(2)
        .stderr(predicate::str::contains("plugin-public/skills/a/SKILL.md"))
        .stderr(predicate::str::contains("valid UTF-8"));
}

#[cfg(unix)]
#[test]
fn a_symlink_under_a_skill_root_is_refused_not_skipped() {
    let t = Tree::clean();
    std::os::unix::fs::symlink(
        t.root.join("plugin-public/skills/a/SKILL.md"),
        t.root.join("plugin-public/skills/a/link.md"),
    )
    .unwrap();
    t.run().code(2).stderr(predicate::str::contains(
        "neither a directory nor a regular file",
    ));
}

// ───────────────────── The widened range (#4219) ───────────────────────────

#[test]
fn a_seeded_marker_in_each_added_root_fails() {
    for rel in [
        "CLAUDE.md",
        ".claude/skills/d/SKILL.md",
        ".claude/skills/d/references/x.md",
        "plugin-public/rules/core/r.md",
        "plugin-public/rules/top.md",
        "plugin-private/rules/p.md",
        "plugin-public/agents/A.md",
        "plugin-public/commands/c.md",
        "plugin-private/agents/P.md",
        "plugin-private/commands/q.md",
    ] {
        let t = Tree::clean();
        t.file(rel, "open as #3518\n");
        t.run().code(1).stdout(predicate::str::contains(format!(
            "{rel}:1: marker-task-ref:"
        )));
    }
}

#[test]
fn a_missing_required_root_is_refused() {
    for root in [
        "CLAUDE.md",
        ".claude/skills",
        "plugin-public/skills",
        "plugin-public/rules",
        "plugin-public/agents",
        "plugin-public/commands",
        "plugin-private/skills",
        "plugin-private/rules",
    ] {
        let t = Tree::clean();
        t.remove(root);
        t.run_with_min("0")
            .code(2)
            .stderr(predicate::str::contains(format!("{root} does not exist")));
    }
}

#[test]
fn a_required_root_with_zero_files_in_range_is_refused() {
    for (file, root) in [
        (".claude/skills/d/SKILL.md", ".claude/skills"),
        ("plugin-public/skills/a/SKILL.md", "plugin-public/skills"),
        ("plugin-public/rules/core/r.md", "plugin-public/rules"),
        ("plugin-public/agents/A.md", "plugin-public/agents"),
        ("plugin-public/commands/c.md", "plugin-public/commands"),
        ("plugin-private/skills/b/SKILL.md", "plugin-private/skills"),
        ("plugin-private/rules/p.md", "plugin-private/rules"),
    ] {
        let t = Tree::clean();
        t.remove(file);
        t.run_with_min("0")
            .code(2)
            .stderr(predicate::str::contains(format!(
                "zero files in range under {root}"
            )));
    }
}

#[test]
fn an_optional_private_root_that_exists_but_is_empty_is_refused() {
    for root in ["plugin-private/agents", "plugin-private/commands"] {
        let t = Tree::clean();
        fs::create_dir_all(t.root.join(root)).unwrap();
        t.run().code(2).stderr(predicate::str::contains(format!(
            "zero files in range under {root}"
        )));
    }
}

#[test]
fn a_public_copy_without_the_private_surface_passes() {
    let t = Tree::clean();
    t.remove("plugin-private");
    t.remove(".claude");
    t.run()
        .code(0)
        .stdout(predicate::str::contains("skill check-markers: ok"));
}

#[cfg(unix)]
#[test]
fn a_root_that_is_a_symlink_is_refused() {
    for root in ["CLAUDE.md", "plugin-public/agents", "plugin-private"] {
        let t = Tree::clean();
        let real = t.root.join("moved");
        fs::rename(t.root.join(root), &real).unwrap();
        std::os::unix::fs::symlink(&real, t.root.join(root)).unwrap();
        t.run().code(2).stderr(predicate::str::contains("symlink"));
    }
}

#[test]
fn an_exclusion_in_an_added_root_reconciles_and_goes_stale() {
    let t = Tree::clean();
    t.file("plugin-public/agents/A.md", "checked 2026-10-07\n");
    t.file(
        "skill-markers.toml",
        "[[exclude]]\nfile = \"plugin-public/agents/A.md\"\n\
         shapes = [\"marker-iso-date\"]\nreason = \"licence\"\n",
    );
    t.run().code(0);
    t.file("plugin-public/agents/A.md", "body\n");
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-stale"));
}

// ───────────────────────── History phrases (#4219) ─────────────────────────

const HISTORY: [&str; 6] = [
    "This bullet used to carry an exception",
    "An earlier version of this section said so",
    "The previous version of this file said so",
    "The first version of this gate said so",
    "The order is inverted 2031 and so on",
    "The old path ran until 2031 here",
];

#[test]
fn each_history_phrase_fails_in_any_case_and_across_any_line_wrap() {
    for sentence in HISTORY {
        let words: Vec<&str> = sentence.split(' ').collect();
        let mut bodies = vec![sentence.to_owned(), sentence.to_uppercase()];
        for cut in 1..words.len() {
            let (a, b) = words.split_at(cut);
            bodies.push(format!("{}\n  {}", a.join(" "), b.join(" ")));
            bodies.push(format!("> {}\n> {}", a.join(" "), b.join(" ")));
        }
        // One word per line, and bold around a word.
        bodies.push(words.join("\n"));
        bodies.push(format!(
            "**{}** {}",
            words[..2].join(" "),
            words[2..].join(" ")
        ));
        for body in bodies {
            let t = Tree::clean();
            t.file("CLAUDE.md", &format!("{body}\n"));
            t.run()
                .code(1)
                .stdout(predicate::str::contains("marker-history-phrase").count(1));
        }
    }
}

#[test]
fn legitimate_prose_and_quoted_phrase_names_do_not_match() {
    for body in [
        "The key is used to sign the token.",
        "It was only used to carry state.",
        "It's used to sign the token.",
        "It\u{2019}s only used to sign the token.",
        "They're used to carry state.",
        "That's also used to carry state.",
        "Poll until 20000 tokens are spent.",
        "Buffer until 2048 bytes arrive.",
        "Poll until 20250 tokens are spent.",
        "Readers get used to carry-over.",
        "Compatible with the previous version's runtime.",
        "This no longer holds. An earlier step failed.",
        "Never write `used to` or `earlier version of this` here.",
        "The key is reused to carry state.",
        "A paragraph ending in used\n\nto be a new one.",
    ] {
        let t = Tree::clean();
        t.file("CLAUDE.md", &format!("{body}\n"));
        t.run().code(0);
    }
}

#[test]
fn a_history_exclusion_goes_stale() {
    let t = Tree::clean();
    t.file(
        "skill-markers.toml",
        "[[exclude]]\nfile = \"CLAUDE.md\"\n\
         shapes = [\"marker-history-phrase\"]\nreason = \"example\"\n",
    );
    t.run()
        .code(1)
        .stdout(predicate::str::contains("exclusion-stale"));
}

// ──────────────────────── Range reconciliation (#4219) ─────────────────────

#[test]
fn a_tracked_markdown_directory_on_neither_list_is_refused_by_name() {
    for dir in [
        ".claude/newthing",
        "plugin-public/hooks",
        "plugin-private/notes",
    ] {
        let t = Tree::clean();
        t.file(&format!("{dir}/deep/x.md"), "body\n");
        t.run().code(2).stderr(predicate::str::contains(format!(
            "{dir} holds markdown but is neither"
        )));
    }
}

#[test]
fn a_listed_out_of_range_directory_and_non_markdown_pass() {
    let t = Tree::clean();
    for rel in [
        ".claude/agent-memory/a/x.md",
        ".claude/stash/x.md",
        "plugin-public/canon/x.md",
    ] {
        t.file(rel, "open as #3518\n");
    }
    t.file("plugin-public/hooks/hooks.json", "{}\n");
    t.run().code(0);
}

#[test]
fn an_untracked_directory_or_nested_claude_file_is_not_reconciled() {
    let mut t = Tree::clean();
    t.untracked(".claude/worktrees/w/CLAUDE.md", "open as #3518\n");
    t.untracked("plugin-public/build/x.md", "open as #3518\n");
    t.run().code(0);
}

#[test]
fn a_tree_that_is_not_a_git_repository_is_refused() {
    let t = Tree::clean();
    t.run_unstaged("1")
        .code(2)
        .stderr(predicate::str::contains("git repository"));
}

// libgit2 reads a missing index file as an empty index, which would leave the
// reconciliation and the nested-file sweep ranging over nothing.
#[test]
fn an_index_that_does_not_list_the_root_claude_file_is_refused() {
    let missing = Tree::clean();
    missing.stage();
    fs::remove_file(missing.root.join(".git/index")).unwrap();

    let mut unlisted = Tree::clean();
    unlisted.untracked.push("CLAUDE.md".to_owned());
    unlisted.stage();

    for t in [missing, unlisted] {
        t.run_unstaged("1")
            .code(2)
            .stderr(predicate::str::contains("does not list CLAUDE.md"));
    }
}

#[test]
fn optional_claude_roots_and_claude_files_are_scanned() {
    for rel in [
        ".claude/rules/r.md",
        ".claude/agents/a.md",
        ".claude/commands/c.md",
        "docs/CLAUDE.md",
        "plugin-public/skills/a/CLAUDE.md",
        "docs/deep/CLAUDE.local.md",
    ] {
        let t = Tree::clean();
        t.file(rel, "open as #3518\n");
        t.run().code(1).stdout(predicate::str::contains(format!(
            "{rel}:1: marker-task-ref:"
        )));
    }
    // The root local file is read whether or not it is tracked.
    let mut t = Tree::clean();
    t.untracked("CLAUDE.local.md", "open as #3518\n");
    t.run().code(1).stdout(predicate::str::contains(
        "CLAUDE.local.md:1: marker-task-ref:",
    ));
}

#[test]
fn the_ok_line_counts_files_and_names_waived_roots() {
    let t = Tree::clean();
    t.run().code(0).stdout(predicate::str::contains(
        "skill check-markers: ok (8 files scanned; absent roots: CLAUDE.local.md, \
         .claude/rules, .claude/agents, .claude/commands, plugin-private/agents, \
         plugin-private/commands)",
    ));
    t.remove("plugin-private");
    t.remove(".claude");
    t.run()
        .code(0)
        .stdout(predicate::str::contains("ok (5 files scanned;"))
        .stdout(predicate::str::contains(".claude/skills, "))
        .stdout(predicate::str::contains("plugin-private/rules, "));
}

#[test]
fn an_exclusion_naming_a_private_path_is_refused() {
    for file in [
        "plugin-private/rules/p.md",
        ".claude/skills/d/SKILL.md",
        "./plugin-private/rules/p.md",
    ] {
        let t = Tree::clean();
        t.file(
            "skill-markers.toml",
            &format!(
                "[[exclude]]\nfile = \"{file}\"\nshapes = [\"marker-iso-date\"]\nreason = \"r\"\n"
            ),
        );
        t.run()
            .code(2)
            .stderr(predicate::str::contains("ships publicly"));
    }
}

#[test]
fn a_purpose_looking_used_to_is_flagged() {
    for body in ["A thing used to compute it.", "Prose used to avoid work."] {
        let t = Tree::clean();
        t.file("CLAUDE.md", &format!("{body}\n"));
        t.run()
            .code(1)
            .stdout(predicate::str::contains("marker-history-phrase"));
    }
}
