#!/usr/bin/env python3
"""Black-box acceptance tests for scripts/ci_skip.py (task #4574, red phase).

Spec: task #4574 plus the dispatch contract. Run from a repository root,
`python3 scripts/ci_skip.py` exits 0 and prints a line starting `SKIPPED`
listing the changed paths when `just ci` may be skipped, and exits 1 printing
`RUN <reason>` when the gate must run. Exit 1 is the fail-safe for every error.
No other exit code.

Sanctioned reads, declared: I read no implementation (ci_skip.py does not
exist yet). I read `justfile` only to learn that the recipe is named `ci`.

Every scenario drives the script as a subprocess inside a throwaway git
repository built with real git in a temp directory. Standard library only.

Run: python3 scripts/test-ci-skip.py
"""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "ci_skip.py"

# Mix of directory prefixes (with and without trailing slash) and an exact file.
LIST_BODY = "# skip list\n\ndocs/specs/\ndocs/plans\n.claude/agent-memory/\nNOTES.md\n# src/\n\n"


class CiSkipCase(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name) / "home"
        self.home.mkdir()
        self.repo = Path(tmp.name) / "repo"
        self.repo.mkdir()
        self.env = {
            **os.environ,
            "HOME": str(self.home),
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_TERMINAL_PROMPT": "0",
        }

    # ---- helpers -------------------------------------------------------
    def git(self, *args, check=True):
        return subprocess.run(
            ["git", *args], cwd=self.repo, env=self.env, check=check,
            capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )

    def write(self, rel, content="x\n"):
        p = self.repo / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content)

    def commit(self, msg, *paths):
        self.git("add", "--", *paths)
        self.git("commit", "-q", "-m", msg)

    def init_main(self, list_body=LIST_BODY, branch="main"):
        self.git("init", "-q", "-b", branch)
        self.git("config", "user.name", "T")
        self.git("config", "user.email", "t@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        self.write("src/app.py")
        self.write("NOTES.md")
        self.write("docs/specs/a.md")
        self.write("docs/specs-old/x.md")
        files = ["src/app.py", "NOTES.md", "docs/specs/a.md", "docs/specs-old/x.md"]
        if list_body is not None:
            self.write(".ci-skip-paths", list_body)
            files.append(".ci-skip-paths")
        self.commit("base", *files)

    def feature(self, name="feat"):
        self.git("checkout", "-q", "-b", name)

    def land(self, branch, msg="puck merge land: test"):
        """Move main to `branch` the way a landing does: a ref move whose
        reflog message starts `puck merge land:`; main's tree is then checked out."""
        self.git("checkout", "-q", branch)
        self.git("update-ref", "-m", msg, "refs/heads/main", branch)
        self.git("checkout", "-q", "main")

    def run_check(self):
        r = subprocess.run(
            [sys.executable, str(SCRIPT)], cwd=self.repo, env=self.env,
            capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertIn(
            r.returncode, (0, 1),
            f"ci_skip.py must exit 0 or 1, got {r.returncode}; stderr={r.stderr!r}",
        )
        return r

    def assert_skipped(self, r, paths=()):
        out = r.stdout + r.stderr
        self.assertEqual(r.returncode, 0, f"expected SKIPPED exit 0, got {r.returncode}: {out!r}")
        self.assertTrue(
            any(l.startswith("SKIPPED") for l in r.stdout.splitlines()),
            f"no line starting SKIPPED in {r.stdout!r}",
        )
        self.assertFalse(any(l.startswith("RUN") for l in r.stdout.splitlines()), out)
        for p in paths:
            self.assertIn(p, r.stdout, f"SKIPPED output must name {p!r}: {r.stdout!r}")

    def assert_run(self, r, names=()):
        out = r.stdout + r.stderr
        self.assertEqual(r.returncode, 1, f"expected RUN exit 1, got {r.returncode}: {out!r}")
        self.assertTrue(
            any(l.startswith("RUN") for l in r.stdout.splitlines()),
            f"no line starting RUN in stdout {r.stdout!r}",
        )
        self.assertFalse(any(l.startswith("SKIPPED") for l in r.stdout.splitlines()), out)
        for n in names:
            self.assertIn(n, out, f"RUN output must name {n!r}: {out!r}")


class ListSemantics(CiSkipCase):
    def test_list_is_read_from_main_not_from_the_branch_being_checked(self):
        # Given a branch that commits a list adding extra/ and a change under extra/
        self.init_main()
        self.feature()
        self.write(".ci-skip-paths", LIST_BODY + "extra/\n")
        self.write("extra/x.md")
        self.commit("exempt myself", ".ci-skip-paths", "extra/x.md")
        # Then the gate runs
        self.assert_run(self.run_check())

    def test_working_tree_copy_of_the_list_is_ignored(self):
        # Given main's committed list lacks extra/, the working-tree copy has it
        # (hidden from status via skip-worktree), and an untracked extra/x.md exists
        self.init_main()
        self.feature()
        self.write(".ci-skip-paths", LIST_BODY + "extra/\n")
        self.git("update-index", "--skip-worktree", ".ci-skip-paths")
        self.write("extra/x.md")
        # Then the gate runs, naming the path main's list does not cover
        self.assert_run(self.run_check(), ["extra/x.md"])

    def test_comment_and_blank_lines_are_not_prefixes(self):
        # Given the list carries the comment `# src/` and blank lines
        self.init_main()
        self.feature()
        self.write("src/app.py", "changed\n")
        self.commit("src change", "src/app.py")
        # Then src/ is not exempt
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_change_to_the_list_itself_runs_the_gate(self):
        self.init_main()
        self.feature()
        self.write(".ci-skip-paths", LIST_BODY + "# harmless\n")
        self.commit("touch list", ".ci-skip-paths")
        self.assert_run(self.run_check(), [".ci-skip-paths"])

    def test_prefix_matches_by_path_segment_dir_with_slash(self):
        self.init_main()
        self.feature()
        self.write("docs/specs-old/x.md", "changed\n")
        self.commit("sibling dir", "docs/specs-old/x.md")
        self.assert_run(self.run_check(), ["docs/specs-old/x.md"])

    def test_prefix_matches_by_path_segment_dir_without_slash(self):
        self.init_main()
        self.feature()
        self.write("docs/plans-old/x.md")
        self.commit("sibling dir", "docs/plans-old/x.md")
        self.assert_run(self.run_check(), ["docs/plans-old/x.md"])

    def test_exact_file_entry_does_not_match_longer_filename(self):
        self.init_main()
        self.feature()
        self.write("NOTES.md.bak")
        self.commit("longer name", "NOTES.md.bak")
        self.assert_run(self.run_check(), ["NOTES.md.bak"])


class FeatureBranch(CiSkipCase):
    def test_all_changes_listed_skips_naming_every_path(self):
        # Given committed, staged, unstaged and untracked changes, all listed
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("committed", "docs/specs/new.md")
        self.write("docs/plans/staged.md")
        self.git("add", "docs/plans/staged.md")
        self.write("docs/specs/a.md", "edited\n")
        self.write(".claude/agent-memory/m.md")
        self.write("NOTES.md", "edited\n")
        r = self.run_check()
        self.assert_skipped(
            r,
            ["docs/specs/new.md", "docs/plans/staged.md", "docs/specs/a.md",
             ".claude/agent-memory/m.md", "NOTES.md"],
        )

    def test_one_unlisted_committed_path_among_listed_runs_naming_it(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.write("src/app.py", "edited\n")
        self.commit("mixed", "docs/specs/new.md", "src/app.py")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_dirty_untracked_unlisted_file_with_clean_listed_branch_runs(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("listed", "docs/specs/new.md")
        self.write("src/new.py")
        self.assert_run(self.run_check(), ["src/new.py"])

    def test_dirty_unstaged_unlisted_edit_with_clean_listed_branch_runs(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("listed", "docs/specs/new.md")
        self.write("src/app.py", "edited\n")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_dirty_staged_unlisted_edit_with_clean_listed_branch_runs(self):
        self.init_main()
        self.feature()
        self.write("src/app.py", "edited\n")
        self.git("add", "src/app.py")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_clean_branch_at_main_with_nothing_changed_runs(self):
        # An empty changed set never skips
        self.init_main()
        self.feature()
        self.assert_run(self.run_check())

    def test_committed_rename_from_unlisted_into_listed_runs_naming_old_path(self):
        self.init_main()
        self.feature()
        (self.repo / "docs/specs").mkdir(parents=True, exist_ok=True)
        self.git("mv", "src/app.py", "docs/specs/app.md")
        self.git("commit", "-q", "-m", "rename")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_staged_rename_from_unlisted_into_listed_runs_naming_old_path(self):
        self.init_main()
        self.feature()
        (self.repo / "docs/specs").mkdir(parents=True, exist_ok=True)
        self.git("mv", "src/app.py", "docs/specs/app.md")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_listed_path_with_space_is_matched_and_named(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/my file.md")
        self.commit("space", "docs/specs/my file.md")
        self.assert_skipped(self.run_check(), ["docs/specs/my file.md"])

    def test_listed_path_with_non_ascii_name_is_matched(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/café.md")
        self.commit("unicode", "docs/specs/café.md")
        # the SKIPPED line escapes non-ASCII (JSON), so the path is named as caf\u00e9
        self.assert_skipped(self.run_check(), ["docs/specs/caf\\u00e9.md"])

    def test_listed_path_with_newline_in_name_is_matched(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/a\nb.md")
        self.commit("newline", "docs/specs/a\nb.md")
        self.assert_skipped(self.run_check())

    def test_unlisted_path_with_newline_in_name_runs(self):
        self.init_main()
        self.feature()
        self.write("src/a\nb.py")
        self.commit("newline", "src/a\nb.py")
        self.assert_run(self.run_check())

    def test_skip_worktree_hidden_unlisted_edit_with_listed_change_runs(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("listed", "docs/specs/new.md")
        self.write("src/app.py", "edited\n")
        self.git("update-index", "--skip-worktree", "src/app.py")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_assume_unchanged_hidden_unlisted_edit_with_listed_change_runs(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("listed", "docs/specs/new.md")
        self.write("src/app.py", "edited\n")
        self.git("update-index", "--assume-unchanged", "src/app.py")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_detached_head_runs(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("listed", "docs/specs/new.md")
        self.git("checkout", "-q", "--detach")
        self.assert_run(self.run_check())

    def test_no_main_branch_runs(self):
        self.init_main(branch="trunk")
        self.feature()
        self.write("docs/specs/new.md")
        self.commit("listed", "docs/specs/new.md")
        self.assert_run(self.run_check())

    def test_no_list_file_on_main_runs_even_if_branch_adds_one(self):
        self.init_main(list_body=None)
        self.feature()
        self.write(".ci-skip-paths", LIST_BODY)
        self.write("docs/specs/new.md")
        self.commit("add list and listed change", ".ci-skip-paths", "docs/specs/new.md")
        self.assert_run(self.run_check())


class MainAfterLanding(CiSkipCase):
    def test_listed_only_landing_skips_naming_the_landed_paths(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/n.md")
        self.commit("listed", "docs/specs/n.md")
        self.land("feat")
        self.git("checkout", "-q", "main")
        self.assert_skipped(self.run_check(), ["docs/specs/n.md"])

    def test_landing_with_a_seeded_unlisted_path_runs_naming_it(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/n.md")
        self.write("src/app.py", "edited\n")
        self.commit("mixed", "docs/specs/n.md", "src/app.py")
        self.land("feat")
        self.assert_run(self.run_check(), ["src/app.py"])

    def test_only_the_last_landing_is_the_changed_set(self):
        # Given an earlier landing of unlisted work, then a listed-only landing
        self.init_main()
        self.feature("one")
        self.write("src/app.py", "edited\n")
        self.commit("unlisted", "src/app.py")
        self.land("one")
        self.feature("two")
        self.write("docs/plans/p.md")
        self.commit("listed", "docs/plans/p.md")
        self.land("two")
        self.assert_skipped(self.run_check(), ["docs/plans/p.md"])

    def test_direct_commit_on_main_without_landing_entry_runs(self):
        self.init_main()
        self.write("docs/specs/n.md")
        self.commit("direct", "docs/specs/n.md")
        self.assert_run(self.run_check())

    def test_fast_forward_merge_is_not_a_landing_entry_and_runs(self):
        self.init_main()
        self.feature()
        self.write("docs/specs/n.md")
        self.commit("listed", "docs/specs/n.md")
        self.git("checkout", "-q", "main")
        self.git("merge", "-q", "--ff-only", "feat")
        self.assert_run(self.run_check())

    def test_newest_reflog_entry_must_be_the_landing(self):
        # Given a listed-only landing followed by a listed-only direct commit
        self.init_main()
        self.feature()
        self.write("docs/specs/n.md")
        self.commit("listed", "docs/specs/n.md")
        self.land("feat")
        self.write("docs/specs/later.md")
        self.commit("direct", "docs/specs/later.md")
        self.assert_run(self.run_check())

    def test_clean_main_with_nothing_changed_runs(self):
        self.init_main()
        self.assert_run(self.run_check())


class JustfileWiring(unittest.TestCase):
    def test_just_ci_calls_ci_skip(self):
        r = subprocess.run(
            ["just", "--dry-run", "ci"], cwd=REPO_ROOT, capture_output=True,
            text=True, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertEqual(r.returncode, 0, f"just --dry-run ci failed: {r.stderr!r}")
        self.assertIn("ci_skip.py", r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main()
