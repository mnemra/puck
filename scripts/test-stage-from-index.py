#!/usr/bin/env python3
"""test-stage-from-index — hermetic tests for scripts/stage_from_index.py, the
module `just stage-plugin` uses to build `plugin/` from the git index (#3366).

⛔ A PASSING RUN ON A CLEAN TREE PROVES NOTHING HERE. The claim this module
makes is "untracked content cannot reach the artifact", and an absence is only
evidence once the same instrument has been shown returning the other answer
(`puck-check-covers-the-claim`, positive control on a zero). So every test below
seeds the violation it is asserting against, in a throwaway git repo:

- `test_untracked_pycache_is_not_staged` and
  `test_untracked_agent_memory_is_not_staged` seed exactly the two file classes
  MEASURED in the shipped 0.6.0 zip on 2026-08-18, and assert they are absent.
  MEASURED 2026-08-18 against the OLD behaviour: replacing `stage_tree`'s body
  with `shutil.copytree(repo_root / tree, dest, dirs_exist_ok=True,
  symlinks=True)` — the `cp -R` this module replaced — turns 7 of these 8 tests
  red, both untracked-content assertions among them ("an untracked .pyc reached
  the staged tree", "an untracked agent-memory file reached the staged tree").
  Only `test_tracked_content_comes_from_the_working_tree` survives the
  mutation, which is correct: `cp -R` also copies working-tree content.
- `test_tracked_files_are_staged` is the other polarity: an "everything is
  absent" bug (a typo'd prefix, an empty glob) passes an absence-only test.
- `test_executable_bit_comes_from_the_index` CHMODS THE DISK COPY TO 644 AFTER
  adding it at 755, so it can only pass if the mode is read from the index.
  `activate`'s postcheck compares file MODE as well as bytes, so a lost exec
  bit is a hard failure at deploy time, not a cosmetic one.

Safe to run inside `just ci-plugin` — a temp directory and a throwaway `git
init`, no network, no real config, nothing touched outside `tempfile`.
"""

from __future__ import annotations

import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stage_from_index  # noqa: E402


def write(path: Path, text: str, mode: int = 0o644) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(mode)
    return path


class StageFromIndexTests(unittest.TestCase):
    def setUp(self):
        self.repo = Path(tempfile.mkdtemp(prefix="stage-from-index-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.repo, ignore_errors=True)
        self.dest = self.repo / "plugin"
        self.git("init", "-q")
        # Pinned rather than inherited: with `core.fileMode false` git records
        # every blob at 100644 regardless of the disk, which would make the
        # exec-bit test pass vacuously against a fixture that never had a 755
        # entry to begin with.
        self.git("config", "core.fileMode", "true")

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

    def add(self, *paths: Path) -> None:
        # `-f` so a global excludesFile (this machine's ignores
        # `**/.claude/agent-memory/`) cannot decide what the fixture tracks.
        self.git("add", "-f", *[str(p.relative_to(self.repo)) for p in paths])

    def seed(self) -> None:
        """Two tracked files per tree, plus the two untracked classes measured
        in the shipped 0.6.0 zip."""
        self.tracked_doc = write(self.repo / "plugin-public/skills/demo/SKILL.md", "tracked skill\n")
        self.tracked_hook = write(self.repo / "plugin-public/hooks/stash-load", "#!/bin/sh\n", mode=0o755)
        self.tracked_private = write(self.repo / "plugin-private/agents/Demo.md", "tracked agent\n")
        self.add(self.tracked_doc, self.tracked_hook, self.tracked_private)

        # NOT added: this is the population the module exists to exclude.
        self.untracked_pyc = write(
            self.repo / "plugin-public/scripts/__pycache__/stash_format.cpython-314.pyc", "bytecode\n"
        )
        self.untracked_memory = write(
            self.repo / "plugin-public/canon/.claude/agent-memory/puck-Puck/MEMORY.md", "secret note\n"
        )

    def stage_both(self) -> tuple[int, int]:
        pub = stage_from_index.stage_tree(self.repo, "plugin-public", self.dest)
        priv = stage_from_index.stage_tree(self.repo, "plugin-private", self.dest)
        return pub, priv

    def test_untracked_pycache_is_not_staged(self):
        self.seed()
        self.stage_both()
        self.assertFalse(
            (self.dest / "scripts/__pycache__/stash_format.cpython-314.pyc").exists(),
            "an untracked .pyc reached the staged tree — the exact bytes measured in puck-0.6.0.zip",
        )
        self.assertFalse((self.dest / "scripts/__pycache__").exists())

    def test_untracked_agent_memory_is_not_staged(self):
        self.seed()
        self.stage_both()
        self.assertFalse(
            (self.dest / "canon/.claude/agent-memory/puck-Puck/MEMORY.md").exists(),
            "an untracked agent-memory file reached the staged tree — the loaded-gun case on #3366",
        )
        # The directory too: all ten entries shipped in every zip from 0.5.41
        # to 0.6.0 were DIRECTORY entries, so an empty-but-present `.claude/`
        # is the state that was actually observed shipping.
        self.assertFalse((self.dest / "canon/.claude").exists())

    def test_tracked_files_are_staged(self):
        self.seed()
        pub, priv = self.stage_both()
        self.assertEqual(pub, 2)
        self.assertEqual(priv, 1)
        self.assertEqual((self.dest / "skills/demo/SKILL.md").read_text(), "tracked skill\n")
        self.assertEqual((self.dest / "hooks/stash-load").read_text(), "#!/bin/sh\n")
        self.assertEqual((self.dest / "agents/Demo.md").read_text(), "tracked agent\n")

    def test_executable_bit_comes_from_the_index(self):
        self.seed()
        # The disk now disagrees with the index: 644 here, 100755 there.
        # `shutil.copy2` would propagate this 644 and the assertion below would
        # fail — which is the point of chmod-ing after the `git add`.
        self.tracked_hook.chmod(0o644)
        self.assertEqual(
            self.git("ls-files", "--stage", "plugin-public/hooks/stash-load").split()[0],
            "100755",
            "fixture is broken: the index does not hold a 755 entry to read the mode from",
        )
        self.stage_both()

        staged_mode = stat.S_IMODE((self.dest / "hooks/stash-load").stat().st_mode)
        self.assertEqual(staged_mode, 0o755)
        # And the other direction, so "chmod +x everything" is not a passing
        # implementation: a 644 index entry stays non-executable.
        self.assertEqual(stat.S_IMODE((self.dest / "skills/demo/SKILL.md").stat().st_mode), 0o644)

    def test_tracked_content_comes_from_the_working_tree(self):
        # Deliberate, and the reason this is not `git archive`: the dev loop
        # edits a source file and re-stages before committing. Content from
        # HEAD would silently stage the pre-edit version.
        self.seed()
        self.tracked_doc.write_text("edited but not committed\n")
        self.stage_both()
        self.assertEqual((self.dest / "skills/demo/SKILL.md").read_text(), "edited but not committed\n")

    def test_empty_source_tree_refuses(self):
        self.seed()
        with self.assertRaises(stage_from_index.StagingError) as ctx:
            stage_from_index.stage_tree(self.repo, "plugin-nonexistent", self.dest)
        self.assertIn("no tracked files", str(ctx.exception))

    def test_symlink_index_entry_refuses(self):
        # 120000 is a symlink. Copying it would either duplicate the link
        # target's bytes into the artifact or follow it out of the tree; both
        # are decisions this module declines to make silently.
        self.seed()
        link = self.repo / "plugin-public/skills/demo/LINK.md"
        link.symlink_to("/etc/hosts")
        self.add(link)
        self.assertEqual(
            self.git("ls-files", "--stage", "plugin-public/skills/demo/LINK.md").split()[0],
            "120000",
            "fixture is broken: the index does not hold a symlink entry",
        )
        with self.assertRaises(stage_from_index.StagingError) as ctx:
            stage_from_index.stage_tree(self.repo, "plugin-public", self.dest)
        self.assertIn("120000", str(ctx.exception))

    def test_tracked_but_deleted_from_disk_refuses(self):
        # A path in the index with nothing on disk. Skipping it silently would
        # ship a component-shaped hole; the tree is dirty and staging says so.
        self.seed()
        os.remove(self.tracked_doc)
        with self.assertRaises(stage_from_index.StagingError) as ctx:
            stage_from_index.stage_tree(self.repo, "plugin-public", self.dest)
        self.assertIn("not a regular file on disk", str(ctx.exception))


if __name__ == "__main__":
    unittest.main()
