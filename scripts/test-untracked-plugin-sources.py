#!/usr/bin/env python3
"""test-untracked-plugin-sources — hermetic tests for
scripts/check_untracked_plugin_sources.py (#3291, face 4).

⛔ A PASSING RUN ON A CLEAN TREE PROVES NOTHING HERE, same discipline as
test-stage-from-index.py: the claim is "an untracked file under
plugin-public/ or plugin-private/ fails the gate", and an absence is only
evidence once the same instrument has been shown returning the OTHER answer
(`puck-check-covers-the-claim`, positive control on a zero). So every
"should pass" assertion below is paired with a "should fail" one exercising
the same code path.

The machine's global git excludesFile is neutralized (`GIT_CONFIG_GLOBAL`
pointed at an empty file, for the whole test) so the outcome depends only on
the FIXTURE's own `.gitignore` — never on whatever this developer's machine
happens to ignore globally. `test-stage-from-index.py`'s `add -f` comment
names the same hazard from the other side (a global ignore silently deciding
what a fixture can even track).

Safe to run inside `just ci-plugin` — a temp directory and a throwaway
`git init`, no network, no real config, nothing touched outside `tempfile`.
"""

from __future__ import annotations

import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_untracked_plugin_sources as cups  # noqa: E402


def write(path: Path, text: str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path


class UntrackedPluginSourcesTests(unittest.TestCase):
    def setUp(self):
        self.repo = Path(tempfile.mkdtemp(prefix="untracked-plugin-sources-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.repo, ignore_errors=True)

        empty_global_config = self.repo.parent / f"{self.repo.name}-empty-gitconfig"
        empty_global_config.write_text("")
        self.addCleanup(empty_global_config.unlink)
        patcher = mock.patch.dict(os.environ, {"GIT_CONFIG_GLOBAL": str(empty_global_config)})
        patcher.start()
        self.addCleanup(patcher.stop)

        self.git("init", "-q")
        # Mirrors this repo's own .gitignore for the two patterns that matter
        # here (see stage_from_index's docstring for why they're the two
        # measured classes), so an ignored-but-untracked file behaves the
        # same as it does for real, without depending on machine state.
        write(
            self.repo / ".gitignore",
            "__pycache__/\n*.pyc\n"
            "plugin-public/**/.claude/agent-memory/\n"
            "plugin-private/**/.claude/agent-memory/\n",
        )
        self.git("add", "-f", ".gitignore")

    def git(self, *args: str) -> str:
        proc = subprocess.run(
            ["git", *args],
            cwd=self.repo,
            capture_output=True,
            text=True,
            check=True,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        return proc.stdout

    def add(self, path: Path) -> None:
        self.git("add", "-f", str(path.relative_to(self.repo)))

    def test_untracked_new_skill_is_flagged(self):
        # The exact seed measured against the real `ci-plugin`: a new
        # SKILL.md written but never `git add`ed.
        write(self.repo / "plugin-public/skills/zz-seed/SKILL.md", "no frontmatter\n")
        found = cups.untracked_files(self.repo, cups.SCANNED_TREES)
        self.assertEqual(found, ["plugin-public/skills/zz-seed/SKILL.md"])

    def test_untracked_private_file_is_flagged(self):
        write(self.repo / "plugin-private/agents/New.md", "untracked private agent\n")
        found = cups.untracked_files(self.repo, cups.SCANNED_TREES)
        self.assertEqual(found, ["plugin-private/agents/New.md"])

    def test_tracked_file_is_not_flagged(self):
        tracked = write(self.repo / "plugin-public/skills/demo/SKILL.md", "tracked\n")
        self.add(tracked)
        found = cups.untracked_files(self.repo, cups.SCANNED_TREES)
        self.assertEqual(found, [])

    def test_ignored_file_is_not_flagged(self):
        # The two classes measured shipping in puck-0.6.0.zip (#3366) — this
        # NEW check must not re-flag what staging already correctly excludes.
        write(self.repo / "plugin-public/scripts/__pycache__/mod.cpython-314.pyc", "bytecode\n")
        write(self.repo / "plugin-public/canon/.claude/agent-memory/puck-Puck/MEMORY.md", "note\n")
        found = cups.untracked_files(self.repo, cups.SCANNED_TREES)
        self.assertEqual(found, [])

    def test_untracked_file_outside_scanned_trees_is_not_flagged(self):
        # scripts/, docs/, etc. are out of scope for this check on purpose —
        # only the two trees that actually reach the shipped plugin.
        write(self.repo / "scripts/new-helper.py", "print('hi')\n")
        found = cups.untracked_files(self.repo, cups.SCANNED_TREES)
        self.assertEqual(found, [])

    def test_main_exits_nonzero_and_names_the_file(self):
        # `main()` reads the module-level REPO_ROOT (same pattern as every
        # other check-*.py in this repo — always invoked from within the real
        # repo via `just`), so this points it at the fixture rather than
        # spawning a subprocess that would silently scan the REAL repo
        # instead. Measured: a naive `subprocess.run([sys.executable,
        # cups.__file__], cwd=self.repo)` exits 0 regardless of the
        # fixture's content, because REPO_ROOT resolves from `__file__`, not
        # from cwd.
        write(self.repo / "plugin-public/skills/zz-seed/SKILL.md", "no frontmatter\n")
        stderr = io.StringIO()
        with mock.patch.object(cups, "REPO_ROOT", self.repo), contextlib.redirect_stderr(stderr):
            code = cups.main()
        self.assertEqual(code, 1)
        self.assertIn("plugin-public/skills/zz-seed/SKILL.md", stderr.getvalue())
        self.assertIn("commit or remove", stderr.getvalue())

    def test_main_exits_zero_on_a_clean_tree(self):
        self.add(write(self.repo / "plugin-public/skills/demo/SKILL.md", "tracked\n"))
        stdout = io.StringIO()
        with mock.patch.object(cups, "REPO_ROOT", self.repo), contextlib.redirect_stdout(stdout):
            code = cups.main()
        self.assertEqual(code, 0, stdout.getvalue())


if __name__ == "__main__":
    unittest.main()
