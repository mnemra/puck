// Same carve-out as `skill_check_markers.rs`: clippy.toml's
// allow-unwrap-in-tests covers #[test] fns, not these fixture helpers.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for puck plugin check-* (#3946)"
)]

//! End-to-end proof against the BUILT `puck` binary that each `plugin
//! check-*` rule fires on a seeded violation (asserting the rule id, not just
//! a non-zero exit), that a clean tree passes, that reviewed exclusions
//! reconcile both ways, and that every inoperable state is exit 2 and never a
//! pass.

mod support;

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;

const FULL_BLOCKS: &str = "<role>\nr\n</role>\n<persona>\np\n</persona>\n<stance>\ns\n</stance>\n<output>\no\n</output>\n<command-scope>\nc\n</command-scope>\n<memory>\nm\n</memory>\n<push-back-when>\nb\n</push-back-when>\n";

fn agent(name: &str, extra_fm: &str, body: &str) -> String {
    format!("---\nname: {name}\ndescription: d\n{extra_fm}---\n{body}")
}

/// Would fail the skeleton twice over (an extra before the first standard
/// block, and `memory:` declared with no `<memory>`) if Puck were judged.
const PUCK_BODY: &str = "<orchestration>\no\n</orchestration>\n<role>\nr\n</role>\n";

const FORGE_FM: &str = "memory: project\nskills: [helper]\ntools: Read, Bash\n";

struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    /// Clean: the launched actor `Puck` with a skeleton of its own, one
    /// dispatched agent `Forge` with the full skeleton, a skill that refuses
    /// preload, a plain skill, a command, the roster index and empty
    /// exclusions.
    fn clean() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let t = Self { _dir: dir, root };
        t.file(
            "plugin-public/agents/Puck.md",
            &agent("Puck", "memory: user\n", PUCK_BODY),
        );
        t.file(
            "plugin-public/agents/Forge.md",
            &agent("Forge", FORGE_FM, FULL_BLOCKS),
        );
        t.file(
            "plugin-private/agents/Ink.md",
            &agent("Ink", "tools: Read\n", "<role>\nr\n</role>\n"),
        );
        t.file(
            "plugin-public/skills/helper/SKILL.md",
            "---\nname: helper\ndescription: d\n---\nuse puck:Forge\n",
        );
        t.file(
            "plugin-public/skills/canon-review/SKILL.md",
            "---\nname: canon-review\ndescription: d\nagent-preload: never\n---\nbody\n",
        );
        t.file(
            "plugin-private/skills/voice/SKILL.md",
            "---\nname: voice\ndescription: d\n---\nb\n",
        );
        t.file(
            "plugin-public/commands/msg.md",
            "---\nname: msg\ndescription: d\n---\nbody\n",
        );
        t.file(
            "team/ROSTER.md",
            "# Roster\n\n| Avatar | Name | Role |\n|---|---|---|\n| x | **Puck** | lead |\n| x | **Forge** | impl — `subagent_type: Forge` |\n| x | **Ink** | writer |\n",
        );
        t.file("plugin-checks.toml", "");
        t
    }

    fn file(&self, rel: &str, body: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn remove(&self, rel: &str) {
        fs::remove_file(self.root.join(rel)).unwrap();
    }

    fn run(&self, verb: &str) -> assert_cmd::assert::Assert {
        self.run_args(verb, &[])
    }

    fn run_args(&self, verb: &str, extra: &[&str]) -> assert_cmd::assert::Assert {
        let puck_home = tempfile::tempdir().unwrap();
        Command::from_std(support::puck(Some(puck_home.path()), true))
            .args([
                "plugin",
                verb,
                "--min-agents",
                "1",
                "--min-skills",
                "1",
                "--min-commands",
                "1",
                "--repo-root",
            ])
            .arg(&self.root)
            .args(extra)
            .assert()
    }

    fn preload(&self) -> assert_cmd::assert::Assert {
        self.run_args("check-preload", &["--expect-refusing", "canon-review"])
    }
}

fn exclusion(rule: &str, file: &str, reason: &str) -> String {
    format!("[[exclude]]\nrule = \"{rule}\"\nfile = \"{file}\"\nreason = \"{reason}\"\n")
}

// ───────────────────────────── clean tree ──────────────────────────────────

#[test]
fn clean_tree_passes_every_verb() {
    let t = Tree::clean();
    t.run("check-frontmatter")
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-frontmatter: ok (7 file(s))",
        ));
    t.run("check-skeleton")
        .code(0)
        .stdout(predicate::str::contains("plugin check-skeleton: ok"));
    t.run("check-roster")
        .code(0)
        .stdout(predicate::str::contains("plugin check-roster: ok"));
    t.preload()
        .code(0)
        .stdout(predicate::str::contains("plugin check-preload: ok"));
}

// ───────────────────────────── check-frontmatter ───────────────────────────

#[test]
fn frontmatter_no_open_fence_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "name: helper\ndescription: d\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/skills/helper/SKILL.md:1: frontmatter-no-open-fence:",
        ));
}

#[test]
fn frontmatter_unclosed_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-public/commands/msg.md",
        "---\nname: msg\ndescription: d\nbody\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/commands/msg.md:1: frontmatter-unclosed:",
        ));
}

#[test]
fn frontmatter_bad_line_fires_with_its_line_number() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\nname: voice\nthis line has no colon\ndescription: d\n---\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-private/skills/voice/SKILL.md:3: frontmatter-bad-line:",
        ));
}

#[test]
fn frontmatter_key_without_a_space_after_the_colon_is_a_bad_line() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\nname:voice\ndescription: d\n---\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains("frontmatter-bad-line:"));
}

#[test]
fn frontmatter_duplicate_key_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\nname: voice\nname: other\ndescription: d\n---\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-private/skills/voice/SKILL.md:3: frontmatter-duplicate-key:",
        ));
}

#[test]
fn frontmatter_missing_name_fires_and_an_empty_description_counts_as_missing() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\ndescription: d\n---\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "SKILL.md:1: frontmatter-missing-key: required key `name`",
        ));
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\nname: voice\ndescription:\n---\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "frontmatter-missing-key: required key `description`",
        ));
}

#[test]
fn frontmatter_bad_value_fires_on_an_unterminated_agent_list() {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent("Forge", "skills: [a, b\n", FULL_BLOCKS),
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/agents/Forge.md:4: frontmatter-bad-value:",
        ));
}

#[test]
fn frontmatter_lists_every_problem_not_just_the_first() {
    let t = Tree::clean();
    t.file("plugin-public/commands/msg.md", "no fence\n");
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\ndescription: d\n---\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/commands/msg.md:1: frontmatter-no-open-fence",
        ))
        .stdout(predicate::str::contains(
            "plugin-private/skills/voice/SKILL.md:1: frontmatter-missing-key",
        ))
        .stdout(predicate::str::contains("2 violation(s)"));
}

// ───────────────────────────── fail closed (exit 2) ────────────────────────

#[test]
fn zero_agents_in_range_is_exit_2_not_a_pass() {
    let t = Tree::clean();
    for a in [
        "plugin-public/agents/Puck.md",
        "plugin-public/agents/Forge.md",
        "plugin-private/agents/Ink.md",
    ] {
        t.remove(a);
    }
    t.run("check-frontmatter")
        .code(2)
        .stderr(predicate::str::contains("cannot run"));
}

#[test]
fn an_absent_private_agents_dir_passes_and_its_floor_is_waived() {
    // #4769: Sift was the last private agent and git cannot track an empty
    // directory, so an absent `plugin-private/agents/` is the legitimate state.
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-private/agents")).unwrap();
    // Six files: the private skills were still read (Puck, Forge, helper,
    // canon-review, voice, msg), only the absent agents directory was waived.
    t.run("check-frontmatter")
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-frontmatter: ok (6 file(s))",
        ));
    t.run("check-skeleton").code(0);
    t.run("check-collisions").code(0);
}

#[test]
fn an_existing_but_empty_private_agents_dir_is_still_exit_2() {
    // The waiver is for absence only; an emptied directory is an emptied range.
    let t = Tree::clean();
    t.remove("plugin-private/agents/Ink.md");
    t.run("check-frontmatter")
        .code(2)
        .stderr(predicate::str::contains("under plugin-private"));
    t.run("check-skeleton").code(2);
}

#[test]
fn a_private_agent_that_is_present_still_gets_every_per_file_check() {
    // The waiver covers the floor, not the files that exist.
    let t = Tree::clean();
    t.file(
        "plugin-private/agents/Ink.md",
        "---\nname: Ink\ntools: Read\n---\n<role>\nr\n</role>\n",
    );
    t.run("check-frontmatter")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-private/agents/Ink.md:1: frontmatter-missing-key",
        ));
    let t = Tree::clean();
    t.file(
        "plugin-private/agents/Ink.md",
        &agent("Ink", "memory: user\n", "<role>\nr\n</role>\n"),
    );
    t.run("check-skeleton").code(1);
}

#[test]
fn an_emptied_private_skill_root_is_exit_2() {
    let t = Tree::clean();
    t.remove("plugin-private/skills/voice/SKILL.md");
    t.run("check-frontmatter").code(2);
}

#[test]
fn zero_commands_in_range_is_exit_2() {
    let t = Tree::clean();
    t.remove("plugin-public/commands/msg.md");
    t.run("check-frontmatter").code(2);
}

#[test]
fn a_floor_above_the_population_is_exit_2() {
    let t = Tree::clean();
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args([
            "plugin",
            "check-frontmatter",
            "--min-agents",
            "4",
            "--min-skills",
            "1",
            "--min-commands",
            "1",
            "--repo-root",
        ])
        .arg(&t.root)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("below the required 4"));
}

#[test]
fn a_missing_public_source_root_is_exit_2() {
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-public")).unwrap();
    t.run("check-frontmatter").code(2);
}

/// The public copy of the repository: no `plugin-private/`, no `team/`.
fn public_copy() -> Tree {
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-private")).unwrap();
    fs::remove_dir_all(t.root.join("team")).unwrap();
    t
}

#[test]
fn a_public_copy_passes_every_verb() {
    let t = public_copy();
    // Puck, Forge, helper, canon-review, msg.
    t.run("check-frontmatter")
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-frontmatter: ok (5 file(s))",
        ));
    t.run("check-skeleton").code(0);
    t.run("check-collisions").code(0);
    t.preload().code(0);
    t.run("check-roster")
        .code(0)
        .stdout(predicate::str::contains("roster index absent"));
}

#[test]
fn a_public_copy_still_judges_its_public_files() {
    let t = public_copy();
    t.file(
        "plugin-public/agents/Forge.md",
        "---\nname: Forge\n---\n<role>\nr\n</role>\n",
    );
    t.run("check-frontmatter").code(1);
    let t = public_copy();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\nuse puck:Nobody\n",
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/skills/helper/SKILL.md:5: roster-dangling-dispatch:",
        ));
    let t = public_copy();
    fs::remove_dir_all(t.root.join("plugin-public/skills")).unwrap();
    t.run("check-frontmatter").code(2);
}

#[test]
fn a_missing_roster_index_is_exit_2_unless_the_copy_is_public() {
    // The private tree is present, so a lost index is a lost control.
    let t = Tree::clean();
    t.remove("team/ROSTER.md");
    t.run("check-roster")
        .code(2)
        .stderr(predicate::str::contains("reading roster index"));
    // An index the caller named must be read, public copy or not.
    public_copy()
        .run_args("check-roster", &["--roster", "no-such-roster.md"])
        .code(2);
    // Present in a public copy: its rows are still checked.
    let t = public_copy();
    t.file(
        "team/ROSTER.md",
        "| Avatar | Name | Role |\n|---|---|---|\n| x | **Puck** | lead |\n",
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("roster-no-entry: agent `Forge`"));
}

#[test]
fn a_missing_public_agents_dir_is_exit_2_the_waiver_is_private_only() {
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-public/agents")).unwrap();
    t.run("check-frontmatter").code(2);
    t.run("check-skeleton").code(2);
}

#[test]
fn a_missing_private_skills_dir_is_exit_2_even_with_agents_absent() {
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-private/agents")).unwrap();
    fs::remove_dir_all(t.root.join("plugin-private/skills")).unwrap();
    t.run("check-frontmatter")
        .code(2)
        .stderr(predicate::str::contains("plugin-private/skills"));
}

#[test]
fn an_absent_private_agents_dir_does_not_waive_the_private_skills_floor() {
    // `skills/` exists but its last SKILL.md is gone: the skills floor is
    // per root and is not part of the agents waiver.
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-private/agents")).unwrap();
    t.remove("plugin-private/skills/voice/SKILL.md");
    for verb in ["check-frontmatter", "check-readonly-agents"] {
        t.run(verb).code(2).stderr(predicate::str::contains(
            "SKILL.md file(s) under plugin-private",
        ));
    }
}

#[test]
fn an_absent_private_agents_dir_does_not_waive_the_public_agents_floor() {
    let t = Tree::clean();
    fs::remove_dir_all(t.root.join("plugin-private/agents")).unwrap();
    t.remove("plugin-public/agents/Puck.md");
    t.remove("plugin-public/agents/Forge.md");
    for verb in ["check-frontmatter", "check-readonly-agents"] {
        t.run(verb).code(2).stderr(predicate::str::contains(
            "agent definition file(s) under plugin-public",
        ));
    }
}

/// "Not absent" states for a path the loader may waive only when it is
/// NotFound: a regular file, and a symlink whose target does not exist.
fn put_not_absent(t: &Tree, rel: &str, dangling_symlink: bool) {
    let path = t.root.join(rel);
    if path.is_dir() {
        fs::remove_dir_all(&path).unwrap();
    }
    if dangling_symlink {
        std::os::unix::fs::symlink("no-such-target", &path).unwrap();
    } else {
        fs::write(&path, "not a directory\n").unwrap();
    }
}

#[test]
fn a_private_agents_path_that_is_not_absent_is_exit_2_whatever_it_is() {
    for dangling in [false, true] {
        for verb in ["check-frontmatter", "check-readonly-agents"] {
            let t = with_sift();
            put_not_absent(&t, "plugin-private/agents", dangling);
            t.run(verb)
                .code(2)
                .stderr(predicate::str::contains("plugin-private/agents"))
                .stderr(predicate::str::contains("is not a directory"));
        }
    }
}

#[test]
fn a_dangling_or_non_directory_private_root_is_exit_2_for_every_verb() {
    // Not NotFound, so not absent: the optional root does not cover it.
    for dangling in [false, true] {
        for verb in [
            "check-readonly-agents",
            "check-frontmatter",
            "check-skeleton",
            "check-collisions",
        ] {
            let t = with_sift();
            put_not_absent(&t, "plugin-private", dangling);
            t.run(verb)
                .code(2)
                .stderr(predicate::str::contains("plugin-private"))
                .stderr(predicate::str::contains("private source root is required"));
        }
    }
}

#[test]
fn every_verb_refuses_a_symlinked_agent() {
    let t = Tree::clean();
    t.remove("plugin-private/agents/Ink.md");
    std::os::unix::fs::symlink(
        t.root.join("plugin-public/agents/Forge.md"),
        t.root.join("plugin-private/agents/Ink.md"),
    )
    .unwrap();
    t.run("check-frontmatter")
        .code(2)
        .stderr(predicate::str::contains("symlink"));
    t.run("check-skeleton").code(2);
    t.run("check-roster").code(2);
    t.preload().code(2);
}

#[test]
fn a_symlinked_skill_file_is_exit_2() {
    let t = Tree::clean();
    t.remove("plugin-private/skills/voice/SKILL.md");
    std::os::unix::fs::symlink(
        t.root.join("plugin-public/skills/helper/SKILL.md"),
        t.root.join("plugin-private/skills/voice/SKILL.md"),
    )
    .unwrap();
    t.run("check-frontmatter").code(2);
}

#[test]
fn non_utf8_input_is_exit_2() {
    let t = Tree::clean();
    fs::write(
        t.root.join("plugin-public/commands/msg.md"),
        b"---\nname: \xff\n---\n",
    )
    .unwrap();
    t.run("check-frontmatter")
        .code(2)
        .stderr(predicate::str::contains("not valid UTF-8"));
}

#[test]
fn skeleton_roster_and_preload_cannot_judge_unreadable_frontmatter() {
    let t = Tree::clean();
    t.file("plugin-public/agents/Forge.md", "no fence at all\n");
    t.run("check-skeleton")
        .code(2)
        .stderr(predicate::str::contains(
            "run `puck plugin check-frontmatter`",
        ));
    t.run("check-roster").code(2);
    t.preload().code(2);
}

#[test]
fn a_missing_or_malformed_exclusions_file_is_exit_2() {
    let t = Tree::clean();
    t.remove("plugin-checks.toml");
    t.run("check-roster")
        .code(2)
        .stderr(predicate::str::contains("exclusions file"));
    t.file("plugin-checks.toml", "this is = not [ toml");
    t.run("check-roster").code(2);
    t.file("plugin-checks.toml", "stray = 1\n");
    t.run("check-roster").code(2);
}

#[test]
fn check_preload_reads_no_exclusions_file_and_accepts_no_exclusions_flag() {
    let t = Tree::clean();
    t.remove("plugin-checks.toml");
    t.preload().code(0);
    t.run_args(
        "check-preload",
        &[
            "--expect-refusing",
            "canon-review",
            "--exclusions",
            "x.toml",
        ],
    )
    .code(2);
}

// ───────────────────────────── check-skeleton ──────────────────────────────

fn forge_with(body: &str) -> Tree {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent("Forge", FORGE_FM, body),
    );
    t
}

#[test]
fn skeleton_missing_command_scope_fires_where_tools_holds_bash() {
    let body = FULL_BLOCKS.replace("<command-scope>\nc\n</command-scope>\n", "");
    forge_with(&body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/agents/Forge.md: skeleton-missing-command-scope: holds `Bash`",
        ));
}

#[test]
fn skeleton_does_not_demand_command_scope_without_bash() {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\ntools: Read, Grep\n",
            &FULL_BLOCKS.replace("<command-scope>\nc\n</command-scope>\n", ""),
        ),
    );
    t.run("check-skeleton").code(0);
}

#[test]
fn skeleton_absent_tools_means_every_tool_so_command_scope_is_required() {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\n",
            &FULL_BLOCKS.replace("<command-scope>\nc\n</command-scope>\n", ""),
        ),
    );
    t.run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-missing-command-scope"));
}

#[test]
fn skeleton_a_disallowed_bash_pattern_does_not_remove_bash() {
    let t = Tree::clean();
    let body = FULL_BLOCKS.replace("<command-scope>\nc\n</command-scope>\n", "");
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\ntools: Read, Bash\ndisallowedTools: [Bash(rm:*)]\n",
            &body,
        ),
    );
    t.run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-missing-command-scope:"));
    // An exact `Bash` there does remove it.
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\ntools: Read, Bash\ndisallowedTools: [Bash]\n",
            &body,
        ),
    );
    t.run("check-skeleton").code(0);
}

#[test]
fn skeleton_missing_memory_fires_where_memory_is_declared() {
    let body = FULL_BLOCKS.replace("<memory>\nm\n</memory>\n", "");
    forge_with(&body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "skeleton-missing-memory: declares `memory:`",
        ));
}

#[test]
fn skeleton_memory_block_is_not_demanded_without_the_key() {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "tools: Read, Bash\n",
            &FULL_BLOCKS.replace("<memory>\nm\n</memory>\n", ""),
        ),
    );
    t.run("check-skeleton").code(0);
}

#[test]
fn skeleton_order_fires_when_output_precedes_stance() {
    let body = "<role>\nr\n</role>\n<persona>\np\n</persona>\n<output>\no\n</output>\n<stance>\ns\n</stance>\n<command-scope>\nc\n</command-scope>\n<memory>\nm\n</memory>\n<push-back-when>\nb\n</push-back-when>\n";
    forge_with(body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/agents/Forge.md:17: skeleton-order: `<stance>` follows `<output>`",
        ));
}

#[test]
fn skeleton_push_back_when_not_last_fires_as_an_order_violation() {
    let body = "<role>\nr\n</role>\n<push-back-when>\nb\n</push-back-when>\n<command-scope>\nc\n</command-scope>\n<memory>\nm\n</memory>\n";
    forge_with(body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-order:"));
}

#[test]
fn skeleton_duplicate_block_fires() {
    let body = format!("{FULL_BLOCKS}<stance>\nagain\n</stance>\n");
    forge_with(&body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "skeleton-duplicate: `<stance>` appears more than once",
        ));
}

#[test]
fn skeleton_extra_block_between_standard_blocks_is_allowed() {
    let body = FULL_BLOCKS.replace("<output>", "<applied-mode>\nx\n</applied-mode>\n<output>");
    forge_with(&body).run("check-skeleton").code(0);
}

#[test]
fn skeleton_extra_block_before_the_first_standard_block_fires() {
    let body = format!("<canon-access>\nx\n</canon-access>\n{FULL_BLOCKS}");
    forge_with(&body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "skeleton-misplaced-extra: extra block `<canon-access>` precedes",
        ));
}

#[test]
fn skeleton_extra_block_after_push_back_when_fires() {
    let body = format!("{FULL_BLOCKS}<canon-access>\nx\n</canon-access>\n");
    forge_with(&body)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "skeleton-misplaced-extra: extra block `<canon-access>` follows `<push-back-when>`",
        ));
}

#[test]
fn skeleton_no_standard_block_fires() {
    forge_with("<custom>\nx\n</custom>\n")
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-no-blocks:"));
}

#[test]
fn skeleton_unclosed_and_mismatched_tags_fire() {
    let unclosed = FULL_BLOCKS.replace("</stance>\n", "");
    forge_with(&unclosed)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-unbalanced:"));
    let mismatched = FULL_BLOCKS.replace("</stance>", "</output>");
    forge_with(&mismatched)
        .run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-unbalanced:"));
}

#[test]
fn skeleton_block_tags_inside_a_code_fence_do_not_count() {
    let body = FULL_BLOCKS.replace("s\n</stance>", "s\n```\n<memory>\n```\n</stance>");
    forge_with(&body).run("check-skeleton").code(0);
}

#[test]
fn skeleton_launched_actor_is_exempt_by_identity_and_a_dispatched_agent_is_not() {
    // Puck's body would be flagged under any other name; the clean tree passes.
    let t = Tree::clean();
    t.run("check-skeleton").code(0);
    // The same body under another name is judged.
    t.file(
        "plugin-private/agents/Ink.md",
        &agent("Ink", "tools: Read\n", PUCK_BODY),
    );
    t.run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-private/agents/Ink.md:6: skeleton-misplaced-extra:",
        ));
}

#[test]
fn skeleton_a_second_file_named_puck_under_another_stem_is_judged_and_blocks_nothing() {
    let t = Tree::clean();
    t.file(
        "plugin-private/agents/Impostor.md",
        &agent("Puck", "tools: Read\n", PUCK_BODY),
    );
    // The real Puck.md stays exempt (one match on stem AND name); the
    // impostor is judged on its body.
    t.run("check-skeleton").code(1).stdout(
        predicate::str::contains("plugin-private/agents/Impostor.md:6: skeleton-misplaced-extra:")
            .and(predicate::str::contains("plugin-public/agents/Puck.md").not()),
    );
}

#[test]
fn skeleton_two_files_with_the_puck_stem_and_name_leave_nobody_exempt() {
    let t = Tree::clean();
    t.file(
        "plugin-private/agents/Puck.md",
        &agent("Puck", "tools: Read\n", PUCK_BODY),
    );
    t.run("check-skeleton").code(1).stdout(
        predicate::str::contains("skeleton-exemption-stale:")
            .and(predicate::str::contains("found 2")),
    );
}

#[test]
fn skeleton_exemption_for_an_absent_launched_actor_is_stale() {
    let t = Tree::clean();
    t.remove("plugin-public/agents/Puck.md");
    t.run("check-skeleton")
        .code(1)
        .stdout(predicate::str::contains("skeleton-exemption-stale:"));
}

// ───────────────────────────── check-roster ────────────────────────────────

#[test]
fn roster_agent_without_an_index_row_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-private/agents/Margin.md",
        &agent("Margin", "tools: Read\n", "<role>\nr\n</role>\n"),
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-private/agents/Margin.md: roster-no-entry: agent `Margin`",
        ));
}

#[test]
fn roster_dangling_puck_prefixed_string_fires_with_path_and_line() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\nline\nuse puck:Forg here\n",
    );
    t.run("check-roster").code(1).stdout(predicate::str::contains(
        "plugin-public/skills/helper/SKILL.md:6: roster-dangling-dispatch: dispatch string names `Forg`",
    ));
}

#[test]
fn roster_puck_prefix_may_name_a_skill_or_command_but_subagent_type_may_not() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\nload puck:voice and /puck:msg\n",
    );
    t.run("check-roster").code(0);
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\nsubagent_type: voice\n",
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("names `voice`"));
}

#[test]
fn roster_dangling_subagent_type_in_the_index_itself_fires() {
    let t = Tree::clean();
    t.file(
        "team/ROSTER.md",
        "| Name | Role |\n|---|---|\n| **Puck** | a |\n| **Forge** | `subagent_type: Forgee` |\n| **Ink** | w |\n",
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains(
            "team/ROSTER.md:4: roster-dangling-dispatch: dispatch string names `Forgee`",
        ));
}

#[test]
fn roster_subagent_type_json_form_and_plugin_prefix_resolve() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\n{\"subagent_type\": \"puck:Forge\"}\n",
    );
    t.run("check-roster").code(0);
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\n{\"subagent_type\": \"puck:Nobody\"}\n",
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("names `Nobody`"));
}

#[test]
fn roster_placeholders_are_not_dispatch_strings() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\n`puck:<Name>`, `subagent_type: <Name>` and the subagent_type field\n",
    );
    t.run("check-roster").code(0);
}

#[test]
fn roster_dispatch_string_in_a_non_markdown_file_is_seen() {
    let t = Tree::clean();
    t.file("plugin-public/hooks/run.sh", "echo subagent_type=Ghost\n");
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/hooks/run.sh:1: roster-dangling-dispatch:",
        ));
}

#[test]
fn roster_duplicate_agent_name_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-private/agents/Ink.md",
        &agent("Forge", "tools: Read\n", "<role>\nr\n</role>\n"),
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("roster-duplicate-name:"));
}

#[test]
fn roster_index_without_a_name_table_is_exit_2() {
    let t = Tree::clean();
    t.file("team/ROSTER.md", "# Roster\nno table\n");
    t.run("check-roster")
        .code(2)
        .stderr(predicate::str::contains("Name"));
}

#[test]
fn roster_index_with_a_header_and_no_rows_is_exit_2() {
    let t = Tree::clean();
    t.file("team/ROSTER.md", "| Name | Role |\n|---|---|\n");
    t.run("check-roster").code(2);
}

#[test]
fn roster_missing_index_file_is_exit_2() {
    let t = Tree::clean();
    t.remove("team/ROSTER.md");
    t.run("check-roster")
        .code(2)
        .stderr(predicate::str::contains("roster index"));
}

#[test]
fn roster_accepts_an_explicit_index_path() {
    let t = Tree::clean();
    t.remove("team/ROSTER.md");
    t.file(
        "elsewhere/idx.md",
        "| Name |\n|---|\n| Puck |\n| Forge |\n| Ink |\n",
    );
    let idx = t.root.join("elsewhere/idx.md");
    t.run_args("check-roster", &["--roster", idx.to_str().unwrap()])
        .code(0);
}

// ───────────────────────────── check-preload ───────────────────────────────

#[test]
fn preload_refused_skill_in_an_agent_skills_list_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\nskills: [helper, canon-review]\ntools: Read, Bash\n",
            FULL_BLOCKS,
        ),
    );
    t.preload().code(1).stdout(predicate::str::contains(
        "plugin-public/agents/Forge.md: preload-refused: `skills:` lists `canon-review`",
    ));
}

#[test]
fn preload_plugin_qualified_and_block_list_forms_are_caught() {
    let t = Tree::clean();
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\nskills: [\"puck:canon-review\"]\ntools: Read, Bash\n",
            FULL_BLOCKS,
        ),
    );
    t.preload()
        .code(1)
        .stdout(predicate::str::contains("preload-refused:"));
    t.file(
        "plugin-public/agents/Forge.md",
        &agent(
            "Forge",
            "memory: project\nskills:\n  - helper\n  - canon-review\ntools: Read, Bash\n",
            FULL_BLOCKS,
        ),
    );
    t.preload()
        .code(1)
        .stdout(predicate::str::contains("preload-refused:"));
}

#[test]
fn preload_is_generic_over_any_skill_that_declares_the_key() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\nname: voice\ndescription: d\nagent-preload: never\n---\nb\n",
    );
    t.file(
        "plugin-private/agents/Ink.md",
        &agent(
            "Ink",
            "tools: Read\nskills: [voice]\n",
            "<role>\nr\n</role>\n",
        ),
    );
    t.run_args(
        "check-preload",
        &[
            "--expect-refusing",
            "canon-review",
            "--expect-refusing",
            "voice",
        ],
    )
    .code(1)
    .stdout(predicate::str::contains(
        "plugin-private/agents/Ink.md: preload-refused: `skills:` lists `voice`",
    ));
}

#[test]
fn preload_a_skill_gaining_the_key_without_being_expected_fails() {
    let t = Tree::clean();
    t.file(
        "plugin-private/skills/voice/SKILL.md",
        "---\nname: voice\ndescription: d\nagent-preload: never\n---\nb\n",
    );
    t.preload().code(1).stdout(predicate::str::contains(
        "plugin-private/skills/voice/SKILL.md: preload-key-unexpected: skill `voice`",
    ));
}

#[test]
fn preload_unrecognised_key_value_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/canon-review/SKILL.md",
        "---\nname: canon-review\ndescription: d\nagent-preload: nver\n---\nb\n",
    );
    t.preload()
        .code(1)
        .stdout(predicate::str::contains("preload-bad-value:"))
        .stdout(predicate::str::contains("preload-key-missing:"));
}

#[test]
fn preload_expected_skill_that_lost_its_key_fires() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/canon-review/SKILL.md",
        "---\nname: canon-review\ndescription: d\n---\nb\n",
    );
    t.preload().code(1).stdout(predicate::str::contains(
        "plugin-public/skills/canon-review/SKILL.md: preload-key-missing: expected skill `canon-review`",
    ));
}

#[test]
fn preload_expected_skill_that_does_not_exist_fires() {
    let t = Tree::clean();
    t.run_args("check-preload", &["--expect-refusing", "ghost"])
        .code(1)
        .stdout(predicate::str::contains(
            "(skill ghost): preload-key-missing:",
        ));
}

#[test]
fn preload_requires_the_expect_refusing_flag() {
    let t = Tree::clean();
    t.run("check-preload").code(2);
}

// ───────────────────────────── exclusions ──────────────────────────────────
//
// Only `check-roster` reads exclusions, and only `roster-no-entry` and
// `roster-dangling-dispatch` are excusable.

const MARGIN: &str = "plugin-private/agents/Margin.md";

/// An agent with no roster row, so `roster-no-entry` fires on `MARGIN`.
fn roster_violation_tree() -> Tree {
    let t = Tree::clean();
    t.file(
        MARGIN,
        &agent("Margin", "tools: Read\n", "<role>\nr\n</role>\n"),
    );
    t
}

#[test]
fn an_exclusion_excuses_exactly_its_rule_in_its_file() {
    let t = roster_violation_tree();
    t.run("check-roster").code(1);
    t.file(
        "plugin-checks.toml",
        &exclusion("roster-no-entry", MARGIN, "reviewed"),
    );
    t.run("check-roster").code(0);
    // A different rule in the same file is not excused.
    t.file(
        MARGIN,
        &agent(
            "Margin",
            "tools: Read\n",
            "<role>\nr\nsubagent_type: Ghost\n</role>\n",
        ),
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("roster-dangling-dispatch:"))
        .stdout(predicate::str::contains("roster-no-entry:").not());
}

#[test]
fn an_exclusion_with_no_reason_fires_even_though_it_excuses() {
    let t = roster_violation_tree();
    t.file(
        "plugin-checks.toml",
        &exclusion("roster-no-entry", MARGIN, "  "),
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("exclusion-no-reason:"));
}

#[test]
fn a_stale_exclusion_fails() {
    let t = Tree::clean();
    t.file(
        "plugin-checks.toml",
        &exclusion(
            "roster-no-entry",
            "plugin-public/agents/Forge.md",
            "was needed",
        ),
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/agents/Forge.md: exclusion-stale:",
        ));
}

#[test]
fn an_exclusion_naming_a_file_outside_the_range_fails() {
    let t = Tree::clean();
    t.file(
        "plugin-checks.toml",
        &exclusion(
            "roster-no-entry",
            "plugin-public/agents/Gone.md",
            "was needed",
        ),
    );
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("exclusion-missing-path:"));
}

#[test]
fn a_duplicate_exclusion_fails() {
    let t = roster_violation_tree();
    let one = exclusion("roster-no-entry", MARGIN, "reviewed");
    t.file("plugin-checks.toml", &format!("{one}{one}"));
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("exclusion-duplicate:"));
}

#[test]
fn an_unknown_rule_or_a_structural_rule_in_the_exclusions_file_is_exit_2() {
    let t = Tree::clean();
    t.file("plugin-checks.toml", &exclusion("skeleton-nope", "x", "r"));
    t.run("check-roster")
        .code(2)
        .stderr(predicate::str::contains("unknown rule"));
    t.file(
        "plugin-checks.toml",
        &exclusion("frontmatter-unclosed", "x", "r"),
    );
    t.run("check-roster")
        .code(2)
        .stderr(predicate::str::contains("can never be excluded"));
    t.file(
        "plugin-checks.toml",
        &exclusion("skeleton-unbalanced", "x", "r"),
    );
    t.run("check-roster").code(2);
    t.file(
        "plugin-checks.toml",
        &exclusion("skeleton-exemption-stale", "x", "r"),
    );
    t.run("check-roster").code(2);
}

#[test]
fn the_absolute_rules_cannot_be_excluded() {
    let t = Tree::clean();
    for rule in [
        "preload-refused",
        "skeleton-order",
        "skeleton-duplicate",
        "skeleton-missing-command-scope",
        "skeleton-missing-memory",
        "skeleton-no-blocks",
        "skeleton-misplaced-extra",
    ] {
        t.file(
            "plugin-checks.toml",
            &exclusion(rule, "plugin-public/agents/Forge.md", "r"),
        );
        t.run("check-roster")
            .code(2)
            .stderr(predicate::str::contains("can never be excluded"));
    }
}

#[test]
fn check_skeleton_reads_no_exclusions_file_and_accepts_no_exclusions_flag() {
    let t = Tree::clean();
    t.remove("plugin-checks.toml");
    t.run("check-skeleton").code(0);
    t.run_args("check-skeleton", &["--exclusions", "x.toml"])
        .code(2);
}

#[test]
fn an_exclusion_excuses_one_file_while_a_second_file_still_raises_the_rule() {
    let t = Tree::clean();
    for name in ["Margin", "Wyrd"] {
        t.file(
            &format!("plugin-private/agents/{name}.md"),
            &agent(name, "tools: Read\n", "<role>\nr\n</role>\n"),
        );
    }
    t.file(
        "plugin-checks.toml",
        &exclusion("roster-no-entry", MARGIN, "r"),
    );
    t.run("check-roster").code(1).stdout(
        predicate::str::contains("plugin-private/agents/Wyrd.md: roster-no-entry:")
            .and(predicate::str::contains("Margin.md").not()),
    );
}

#[test]
fn roster_ok_line_reports_the_resolved_dispatch_string_count() {
    let t = Tree::clean();
    // helper/SKILL.md holds `puck:Forge`; ROSTER.md holds `subagent_type: Forge`
    // (which the `puck:` and `subagent_type` scans each resolve once).
    t.run("check-roster")
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-roster: ok (3 agent(s), 2 dispatch string(s) resolved)",
        ));
}

#[test]
fn an_exclusion_is_judged_only_by_the_verb_that_owns_its_rule() {
    let t = Tree::clean();
    t.file(
        "plugin-checks.toml",
        &exclusion("roster-no-entry", "plugin-public/agents/Forge.md", "r"),
    );
    // check-skeleton reads no exclusions ...
    t.run("check-skeleton").code(0);
    // ... check-roster finds it stale, since Forge has a row.
    t.run("check-roster")
        .code(1)
        .stdout(predicate::str::contains("exclusion-stale:"));
}

#[test]
fn a_roster_exclusion_excuses_a_dangling_dispatch_in_its_file() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/helper/SKILL.md",
        "---\nname: helper\ndescription: d\n---\nsubagent_type: general-purpose\n",
    );
    t.run("check-roster").code(1);
    t.file(
        "plugin-checks.toml",
        &exclusion(
            "roster-dangling-dispatch",
            "plugin-public/skills/helper/SKILL.md",
            "built-in agent type",
        ),
    );
    t.run("check-roster").code(0);
}

// ───────────────────────────── check-collisions ────────────────────────────

const MSG_SKILL: &str = "---\nname: msg\ndescription: d\n---\nb\n";

#[test]
fn collisions_clean_tree_passes_and_prints_its_counts() {
    // clean(): 1 command (msg), 3 skills (helper, canon-review, voice).
    Tree::clean()
        .run("check-collisions")
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-collisions: ok (1 command(s), 3 skill(s), 0 collision(s))",
        ));
}

#[test]
fn collisions_command_and_skill_sharing_a_directory_name_fire() {
    let t = Tree::clean();
    t.file("plugin-public/skills/msg/SKILL.md", MSG_SKILL);
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/commands/msg.md: name-collision:",
        ))
        .stdout(predicate::str::contains(
            "plugin-public/skills/msg/SKILL.md",
        ))
        .stdout(predicate::str::contains(
            "1 violation(s) (1 command(s), 4 skill(s), 1 collision(s))",
        ));
}

#[test]
fn collisions_cross_the_two_roots() {
    // Command in plugin-public, skill in plugin-private: both trees merge
    // into one shipped plugin, so this is one namespace.
    let t = Tree::clean();
    t.file("plugin-private/skills/msg/SKILL.md", MSG_SKILL);
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains("name-collision"))
        .stdout(predicate::str::contains(
            "plugin-private/skills/msg/SKILL.md",
        ));
}

#[test]
fn collisions_match_on_the_name_key_when_the_file_names_differ() {
    // Skill directory `msg-procedure` but `name: msg`.
    let t = Tree::clean();
    t.file("plugin-public/skills/msg-procedure/SKILL.md", MSG_SKILL);
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains("name-collision"));

    // Command stem `other` but `name: helper`, which a skill holds.
    let t = Tree::clean();
    t.file(
        "plugin-public/commands/other.md",
        "---\nname: helper\ndescription: d\n---\nb\n",
    );
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/commands/other.md: name-collision:",
        ));
}

#[test]
fn collisions_distinct_names_with_a_shared_prefix_pass() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/msg-procedure/SKILL.md",
        "---\nname: msg-procedure\ndescription: d\n---\nb\n",
    );
    t.run("check-collisions")
        .code(0)
        .stdout(predicate::str::contains(
            "1 command(s), 4 skill(s), 0 collision(s)",
        ));
}

#[test]
fn collisions_regression_pin_an_exclusions_file_is_not_read() {
    let t = Tree::clean();
    t.file("plugin-public/skills/msg/SKILL.md", MSG_SKILL);
    t.file(
        "plugin-checks.toml",
        &exclusion("name-collision", "plugin-public/commands/msg.md", "r"),
    );
    t.run("check-collisions").code(1);
}

#[test]
fn collisions_with_no_commands_in_range_is_exit_2() {
    let t = Tree::clean();
    t.remove("plugin-public/commands/msg.md");
    t.run("check-collisions").code(2);
}

#[test]
fn collisions_directory_limb_alone_fires() {
    // Skill dir `msg/` with `name: zzz` against the clean `msg` command: the
    // `name:` values differ, so only the directory name matches.
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/msg/SKILL.md",
        "---\nname: zzz\ndescription: d\n---\nb\n",
    );
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/commands/msg.md: name-collision: command shares the invoked name `msg` with skill plugin-public/skills/msg/SKILL.md",
        ));
}

#[test]
fn collisions_stem_limb_alone_fires() {
    // Command stem `msg` with `name: zzz-cmd` against skill dir `msg-x/` with
    // `name: msg`: the skill's `name:` matches only the command's stem.
    let t = Tree::clean();
    t.file(
        "plugin-public/commands/msg.md",
        "---\nname: zzz-cmd\ndescription: d\n---\nbody\n",
    );
    t.file(
        "plugin-public/skills/msg-x/SKILL.md",
        "---\nname: msg\ndescription: d\n---\nb\n",
    );
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/commands/msg.md: name-collision: command shares the invoked name `msg` with skill plugin-public/skills/msg-x/SKILL.md",
        ));
}

#[test]
fn collisions_compare_case_insensitively() {
    let t = Tree::clean();
    t.file(
        "plugin-public/skills/Msg/SKILL.md",
        "---\nname: Msg\ndescription: d\n---\nb\n",
    );
    t.run("check-collisions")
        .code(1)
        .stdout(predicate::str::contains("name-collision"));
}

#[test]
fn collisions_unparseable_frontmatter_is_exit_2() {
    let t = Tree::clean();
    t.file(
        "plugin-public/commands/bad.md",
        "no frontmatter fence here\n",
    );
    t.run("check-collisions")
        .code(2)
        .stderr(predicate::str::contains("frontmatter cannot be read"));
}

#[test]
fn collisions_nested_command_directory_is_exit_2() {
    // The harness invokes commands/utils/helper.md as /helper, so a nested
    // directory is refused rather than skipped.
    let t = Tree::clean();
    t.file(
        "plugin-public/commands/utils/helper.md",
        "---\nname: helper\ndescription: d\n---\nb\n",
    );
    t.run("check-collisions")
        .code(2)
        .stderr(predicate::str::contains("is a directory under `commands/`"));
}

// ───────────────────────────── check-readonly-agents ───────────────────────

const SIFT: &str = "plugin-public/agents/Sift.md";
/// Where Sift lived before #4769; a copy left here must not be honoured.
const OLD_SIFT: &str = "plugin-private/agents/Sift.md";
const INK: &str = "plugin-private/agents/Ink.md";
const GMAIL_FOUR: &str = "mcp__claude_ai_Gmail__get_message, mcp__claude_ai_Gmail__get_thread, mcp__claude_ai_Gmail__search_threads, mcp__claude_ai_Gmail__list_labels";

fn sift(extra_fm: &str) -> String {
    agent("Sift", extra_fm, "<role>\nr\n</role>\n")
}

/// The clean tree plus a conforming Sift.
fn with_sift() -> Tree {
    let t = Tree::clean();
    t.file(SIFT, &sift(&format!("tools: {GMAIL_FOUR}\n")));
    t
}

fn readonly(t: &Tree) -> assert_cmd::assert::Assert {
    t.run("check-readonly-agents")
}

#[test]
fn readonly_conforming_tree_passes_and_prints_its_population() {
    // Puck (launched, no tools), Forge, Ink, Sift.
    readonly(&with_sift())
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-readonly-agents: ok (4 agent(s), 1 agent(s) holding a Gmail tool)",
        ));
}

#[test]
fn readonly_a_missing_sift_fires() {
    readonly(&Tree::clean())
        .code(1)
        .stdout(predicate::str::contains(
            "plugin-public/agents/Sift.md: readonly-sift-missing:",
        ));
}

#[test]
fn readonly_sift_with_another_name_fires() {
    let t = Tree::clean();
    t.file(
        SIFT,
        &agent(
            "Other",
            &format!("tools: {GMAIL_FOUR}\n"),
            "<role>\nr\n</role>\n",
        ),
    );
    readonly(&t).code(1).stdout(predicate::str::contains(
        "readonly-sift-missing: `name:` is `Other`",
    ));
}

#[test]
fn readonly_sift_without_tools_fires() {
    let t = Tree::clean();
    t.file(SIFT, &sift(""));
    readonly(&t).code(1).stdout(predicate::str::contains(
        "readonly-sift-tools: `tools:` is absent",
    ));
}

#[test]
fn readonly_sift_with_a_fifth_tool_fires() {
    let t = Tree::clean();
    t.file(SIFT, &sift(&format!("tools: {GMAIL_FOUR}, Read\n")));
    readonly(&t).code(1).stdout(predicate::str::contains(
        "readonly-sift-tools: `tools:` must be exactly",
    ));
}

#[test]
fn readonly_sift_missing_one_of_the_four_fires() {
    let t = Tree::clean();
    t.file(
        SIFT,
        &sift("tools: mcp__claude_ai_Gmail__get_message, mcp__claude_ai_Gmail__get_thread, mcp__claude_ai_Gmail__search_threads\n"),
    );
    readonly(&t)
        .code(1)
        .stdout(predicate::str::contains("readonly-sift-tools:"));
}

#[test]
fn readonly_sift_with_a_duplicate_in_place_of_a_name_fires() {
    let t = Tree::clean();
    // All four names present, plus a repeat of one: a set comparison that
    // forgot duplicates would pass this.
    t.file(
        SIFT,
        &sift(&format!(
            "tools: {GMAIL_FOUR}, mcp__claude_ai_Gmail__get_message\n"
        )),
    );
    readonly(&t)
        .code(1)
        .stdout(predicate::str::contains("readonly-sift-tools:"));
}

#[test]
fn readonly_sift_with_the_bare_server_name_instead_of_the_four_fires() {
    let t = Tree::clean();
    t.file(SIFT, &sift("tools: mcp__claude_ai_Gmail\n"));
    readonly(&t)
        .code(1)
        .stdout(predicate::str::contains("readonly-sift-tools:"));
}

#[test]
fn readonly_the_comma_and_bracket_forms_read_the_same_and_the_block_form_is_refused() {
    let bracket = format!("tools: [{GMAIL_FOUR}]\n");
    let t = Tree::clean();
    t.file(SIFT, &sift(&bracket));
    readonly(&t).code(0);
    // And a violating bracket form is caught just as the comma form is.
    let t = Tree::clean();
    t.file(SIFT, &sift(&format!("tools: [{GMAIL_FOUR}, Bash]\n")));
    readonly(&t)
        .code(1)
        .stdout(predicate::str::contains("readonly-sift-tools:"));
    // `check-records` refuses the block-list form (R11 layer 1); so does this
    // verb, on its own.
    let block = "tools:\n  - mcp__claude_ai_Gmail__list_labels\n  - mcp__claude_ai_Gmail__search_threads\n  - mcp__claude_ai_Gmail__get_thread\n  - mcp__claude_ai_Gmail__get_message\n";
    let t = Tree::clean();
    t.file(SIFT, &sift(block));
    readonly(&t)
        .code(2)
        .stderr(predicate::str::contains("unparsed tools"));
}

#[test]
fn readonly_sift_declaring_any_key_outside_the_allowlist_fires_per_key() {
    // The first three are the ones that widen an agent; `hooks` and
    // `background` stand for keys nobody listed.
    for key in [
        "memory: project",
        "skills: [helper]",
        "mcpServers: x",
        "hooks: x",
        "background: yes",
    ] {
        let t = Tree::clean();
        t.file(SIFT, &sift(&format!("tools: {GMAIL_FOUR}\n{key}\n")));
        let name = key.split(':').next().unwrap();
        readonly(&t)
            .code(1)
            .stdout(predicate::str::contains(format!(
                "readonly-sift-key: `{name}` is not in the permitted key set"
            )));
    }
    // Control: each permitted key together is clean (`sift()` carries
    // name, description and tools).
    let t = Tree::clean();
    t.file(
        SIFT,
        &sift(&format!("model: opus\ncolor: cyan\ntools: {GMAIL_FOUR}\n")),
    );
    readonly(&t).code(0);
}

/// A definition body made of exactly these frontmatter lines, no extras.
fn raw_agent(frontmatter: &str) -> String {
    format!("---\n{frontmatter}---\n<role>\nr\n</role>\n")
}

/// Forms the harness's YAML reader could read differently from this check
/// (Warden's table, #4529). Each is asserted on THIS verb alone, built binary:
/// exit 2 and the line grammar's refusal, never exit 0 and never a finding
/// that depends on how the tools list was interpreted.
#[test]
fn readonly_forms_the_harness_could_misread_are_refused_exit_2() {
    let g = "mcp__claude_ai_Gmail__";
    let tools = format!("tools: {GMAIL_FOUR}");
    // (file, whole frontmatter, refusal text expected on stderr)
    let cases: Vec<(&str, String, &str)> = vec![
        // `---` inside a line closes the block mid-line in the harness.
        (
            SIFT,
            format!("name: Sift\ndescription: a --- b\n{tools}\n"),
            "unparsed frontmatter",
        ),
        // A continuation line after a non-empty inline value.
        (
            SIFT,
            format!("name: Sift\ndescription: d\n{tools},\n  Bash\n"),
            "unparsed tools",
        ),
        (
            SIFT,
            format!("name: Sift\ndescription: d\n{tools}\n  Bash\n"),
            "unparsed frontmatter",
        ),
        // YAML errors: the harness yields `{}` frontmatter, so every tool.
        (
            SIFT,
            format!("name: Sift\ndescription: 'Sift's reader\n{tools}\n"),
            "unparsed frontmatter",
        ),
        (
            SIFT,
            format!("name: Sift\ndescription: \"Mail reader.\n{tools}\n"),
            "unparsed frontmatter",
        ),
        (
            SIFT,
            format!("name: Sift\ndescription: d\n  Returns: a report\n{tools}\n"),
            "unparsed frontmatter",
        ),
        // Layer 1 accepts these; layer 2 refuses them (a colon-space inside
        // a plain value is a YAML scan error; null/true/false is a reserved
        // token, which `roster_items`-style line reading would have taken
        // as a tool name).
        (
            SIFT,
            format!("name: Sift\ndescription: Reads mail. Returns: a report\n{tools}\n"),
            "unparsed frontmatter",
        ),
        (
            INK,
            "name: Ink\ndescription: d\ntools: null\n".to_owned(),
            "unparsed tools",
        ),
        (
            INK,
            "name: Ink\ndescription: d\ntools: true\n".to_owned(),
            "unparsed tools",
        ),
        (
            INK,
            "name: Ink\ndescription: d\ntools: false\n".to_owned(),
            "unparsed tools",
        ),
        // Another agent hiding a Gmail tool, or granting everything.
        (
            INK,
            format!("name: Ink\ndescription: d\ntools: Read,\n  {g}get_message\n"),
            "unparsed tools",
        ),
        (
            INK,
            format!("name: Ink\ndescription: d\ntools: >\n  Read, {g}get_message\n"),
            "unparsed tools",
        ),
        (
            INK,
            format!("name: Ink\ndescription: d\ntools: |\n  Read, {g}get_message\n"),
            "unparsed tools",
        ),
        (
            INK,
            format!("name: Ink\ndescription: d\ntools: Read {g}get_message\n"),
            "unparsed tools",
        ),
        (
            INK,
            "name: Ink\ndescription: d\ntools: \"*\"\n".to_owned(),
            "unparsed tools",
        ),
        (
            INK,
            "name: Ink\ndescription: d\ntools: Read, *\n".to_owned(),
            "unparsed tools",
        ),
        (
            INK,
            "name: Ink\ndescription: d\ntools: [\"*\"]\n".to_owned(),
            "unparsed tools",
        ),
    ];
    for (file, fm, refusal) in cases {
        let t = with_sift();
        t.file(file, &raw_agent(&fm));
        readonly(&t)
            .code(2)
            .stderr(predicate::str::contains(refusal));
    }
}

#[test]
fn readonly_another_agent_naming_a_gmail_tool_fires_in_either_tree() {
    for (path, fm) in [
        (
            "plugin-public/agents/Forge.md",
            "memory: project\nskills: [helper]\ntools: Read, mcp__claude_ai_Gmail__get_message\n",
        ),
        (
            "plugin-private/agents/Ink.md",
            "tools: [Read, mcp__claude_ai_Gmail__search_threads]\n",
        ),
        // Server-level grant, no trailing `__`.
        (
            "plugin-private/agents/Ink.md",
            "tools: Read, mcp__claude_ai_Gmail\n",
        ),
    ] {
        let t = with_sift();
        let name = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        t.file(path, &agent(name, fm, "<role>\nr\n</role>\n"));
        readonly(&t)
            .code(1)
            .stdout(predicate::str::contains(format!(
                "{path}: readonly-gmail-grant:"
            )));
    }
}

#[test]
fn readonly_an_agent_without_tools_fires_but_the_launched_actor_is_exempt() {
    let t = with_sift();
    // The clean tree already has Puck with no `tools:`, and passes.
    readonly(&t).code(0);
    t.file(
        "plugin-private/agents/Ink.md",
        &agent("Ink", "", "<role>\nr\n</role>\n"),
    );
    readonly(&t).code(1).stdout(
        predicate::str::contains("plugin-private/agents/Ink.md: readonly-tools-absent:")
            .and(predicate::str::contains("plugin-public/agents/Puck.md").not()),
    );
}

#[test]
fn readonly_an_agent_with_an_empty_tools_value_is_refused_exit_2() {
    let t = with_sift();
    t.file(INK, &agent("Ink", "tools:\n", "<role>\nr\n</role>\n"));
    readonly(&t)
        .code(2)
        .stderr(predicate::str::contains("unparsed tools"));
}

#[test]
fn readonly_two_puck_files_leave_nobody_exempt_from_the_tools_requirement() {
    let t = with_sift();
    t.file(
        "plugin-private/agents/Puck.md",
        &agent("Puck", "memory: user\n", PUCK_BODY),
    );
    readonly(&t).code(1).stdout(
        predicate::str::contains("plugin-public/agents/Puck.md: readonly-tools-absent:").and(
            predicate::str::contains("plugin-private/agents/Puck.md: readonly-tools-absent:"),
        ),
    );
}

#[test]
fn readonly_unparseable_frontmatter_is_exit_2_and_a_floor_breach_is_exit_2() {
    let t = with_sift();
    t.file("plugin-private/agents/Ink.md", "no fence here\n");
    readonly(&t)
        .code(2)
        .stderr(predicate::str::contains("unparsed frontmatter"));
    let t = with_sift();
    t.run_args("check-readonly-agents", &["--min-agents", "99"])
        .code(2);
}

#[test]
fn readonly_an_exclusions_file_does_not_excuse_a_finding() {
    // Regression pin, as `collisions_regression_pin_an_exclusions_file_is_not_read`.
    let t = with_sift();
    t.file(INK, &agent("Ink", "", "<role>\nr\n</role>\n"));
    t.file(
        "plugin-checks.toml",
        &exclusion("readonly-tools-absent", INK, "r"),
    );
    readonly(&t)
        .code(1)
        .stdout(predicate::str::contains(format!(
            "{INK}: readonly-tools-absent:"
        )));
}

#[test]
fn readonly_the_launched_exemption_needs_both_the_stem_and_the_name() {
    // Limb 1: the stem is Puck, the name is not.
    let t = with_sift();
    t.file(
        "plugin-public/agents/Puck.md",
        &agent("Other", "", PUCK_BODY),
    );
    readonly(&t).code(1).stdout(predicate::str::contains(
        "plugin-public/agents/Puck.md: readonly-tools-absent:",
    ));
    // Limb 2: the name is Puck, the stem is not. The real Puck.md is still
    // exempt; the impostor is not.
    let t = with_sift();
    t.file(
        "plugin-private/agents/Impostor.md",
        &agent("Puck", "", PUCK_BODY),
    );
    readonly(&t).code(1).stdout(
        predicate::str::contains("plugin-private/agents/Impostor.md: readonly-tools-absent:")
            .and(predicate::str::contains("plugin-public/agents/Puck.md").not()),
    );
}

#[test]
fn readonly_reads_no_exclusions_file_and_accepts_no_exclusions_flag() {
    let t = with_sift();
    t.remove("plugin-checks.toml");
    readonly(&t).code(0);
    t.run_args("check-readonly-agents", &["--exclusions", "x.toml"])
        .code(2);
}

#[test]
fn readonly_the_real_tree_passes() {
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    // The population is computed from disk, so a hire or retirement does not
    // break the assertion; Sift being counted is the "1 agent(s) holding a
    // Gmail tool" half (zero would mean Sift was never read).
    let agents: usize = ["plugin-public/agents", "plugin-private/agents"]
        .iter()
        .map(|d| {
            // The loader's rule: regular files named `*.md`.
            // `plugin-private/agents` is absent once its last agent left (#4769).
            let Ok(entries) = fs::read_dir(repo_root.join(d)) else {
                assert_eq!(*d, "plugin-private/agents", "{d} must exist");
                return 0;
            };
            entries
                .map(Result::unwrap)
                .filter(|e| {
                    e.file_type().unwrap().is_file()
                        && e.file_name().to_string_lossy().ends_with(".md")
                })
                .count()
        })
        .sum();
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args([
            "plugin",
            "check-readonly-agents",
            "--min-agents",
            "1",
            "--min-skills",
            "1",
            "--min-commands",
            "1",
            "--repo-root",
        ])
        .arg(&repo_root)
        .assert()
        .code(0)
        .stdout(predicate::str::contains(format!(
            "plugin check-readonly-agents: ok ({agents} agent(s), 1 agent(s) holding a Gmail tool)"
        )));
}

// ───────────── #4769: Sift is public; a public copy has no plugin-private ─────

/// A public copy: the clean tree with `plugin-private/` gone entirely.
fn public_copy_with_sift() -> Tree {
    let t = with_sift();
    fs::remove_dir_all(t.root.join("plugin-private")).unwrap();
    t
}

#[test]
fn readonly_public_copy_without_plugin_private_passes() {
    // Puck, Forge, Sift: the private root is absent, not emptied.
    readonly(&public_copy_with_sift())
        .code(0)
        .stdout(predicate::str::contains(
            "plugin check-readonly-agents: ok (3 agent(s), 1 agent(s) holding a Gmail tool)",
        ));
}

#[test]
fn readonly_public_copy_still_fires_on_a_missing_sift() {
    let t = public_copy_with_sift();
    t.remove(SIFT);
    readonly(&t).code(1).stdout(predicate::str::contains(
        "plugin-public/agents/Sift.md: readonly-sift-missing:",
    ));
}

#[test]
fn readonly_public_copy_still_fires_on_a_fifth_tool() {
    let t = public_copy_with_sift();
    t.file(SIFT, &sift(&format!("tools: {GMAIL_FOUR}, Bash\n")));
    readonly(&t).code(1).stdout(predicate::str::contains(
        "readonly-sift-tools: `tools:` must be exactly",
    ));
}

#[test]
fn readonly_an_existing_private_root_with_no_agents_dir_passes() {
    // Superseded by the floor waiver: an absent `plugin-private/agents` is the
    // legitimate state once Sift is public (#4769).
    let t = with_sift();
    fs::remove_dir_all(t.root.join("plugin-private/agents")).unwrap();
    readonly(&t).code(0).stdout(predicate::str::contains(
        "plugin check-readonly-agents: ok (3 agent(s), 1 agent(s) holding a Gmail tool)",
    ));
}

#[test]
fn readonly_an_emptied_private_agents_dir_is_still_exit_2() {
    let t = with_sift();
    t.remove(INK);
    readonly(&t)
        .code(2)
        .stderr(predicate::str::contains("under plugin-private"));
}

#[test]
fn readonly_a_stale_sift_copy_at_the_old_private_path_fires() {
    // Moved without removing the old copy: the old copy holds Gmail tools
    // and is not the pinned path, so it is a grant outside the allowed one.
    let t = with_sift();
    t.file(OLD_SIFT, &sift(&format!("tools: {GMAIL_FOUR}\n")));
    readonly(&t)
        .code(1)
        .stdout(predicate::str::contains(format!(
            "{OLD_SIFT}: readonly-gmail-grant:"
        )));
}

#[test]
fn readonly_sift_only_at_the_old_private_path_fires_as_missing() {
    // A tree that did not follow the move: Sift is still private.
    let t = Tree::clean();
    t.file(OLD_SIFT, &sift(&format!("tools: {GMAIL_FOUR}\n")));
    readonly(&t).code(1).stdout(
        predicate::str::contains("plugin-public/agents/Sift.md: readonly-sift-missing:").and(
            predicate::str::contains(format!("{OLD_SIFT}: readonly-gmail-grant:")),
        ),
    );
}
