#!/usr/bin/env python3
"""test-source-path-check — hermetic tests for scripts/source_path_check.py,
the gate that fails when a tracked document names a SOURCE path as a
build-output path (#3365).

⛔ THE ALLOW-HALF CANNOT BE TESTED ALONE. A gate that scans nothing passes
"`plugin/bin` is permitted" trivially, and passes every other document too. So
each direction is pinned against the same fixture repo:

- `test_violation_in_a_scanned_file_is_found` — it scans (the zero is not a
  broken instrument).
- `test_permitted_bin_reference_is_not_a_violation` and
  `test_deployed_path_is_not_a_violation` — the allow-half, against a file the
  test above proved is scanned.
- `test_every_declared_exclusion_is_wired` — each excluded prefix and file
  DECLARED in the module is seeded with a real violation and asserted silent.
  A declared-but-unwired exclusion is the failure this catches: the list reads
  as covering `docs/plans/` while the scan rewrites history anyway.
- `test_permitted_segment_is_matched_exactly` — `plugin/binaries/` must NOT
  ride in on `plugin/bin` being permitted. A prefix test would pass it.

Safe to run inside `just ci-plugin` — a temp directory and a throwaway `git
init`, no network, nothing touched outside `tempfile`.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

sys.path.insert(0, str(Path(__file__).resolve().parent))
import source_path_check  # noqa: E402


class SourcePathCheckTests(unittest.TestCase):
    def setUp(self):
        self.repo = Path(tempfile.mkdtemp(prefix="source-path-check-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.repo, ignore_errors=True)
        self.git("init", "-q")

    def git(self, *args: str) -> str:
        proc = subprocess.run(["git", *args], cwd=self.repo, capture_output=True, text=True, check=True, timeout=HARNESS_WALL_CLOCK_SECONDS)
        return proc.stdout

    def track(self, rel_path: str, text: str) -> None:
        path = self.repo / rel_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        # `-f` so this machine's global excludesFile cannot decide what the
        # fixture tracks — `.claude/agent-memory/` is ignored globally, and it
        # is one of the paths under test.
        self.git("add", "-f", rel_path)

    def scan(self):
        return source_path_check.scan_repo(self.repo)

    def test_violation_in_a_scanned_file_is_found(self):
        self.track("ATTRIBUTION.md", "## `plugin/skills/security/SKILL.md` — checklist\n")
        violations, scanned = self.scan()
        self.assertEqual(scanned, 1)
        self.assertEqual(len(violations), 1)
        rel_path, lineno, segment, _line = violations[0]
        self.assertEqual(rel_path, "ATTRIBUTION.md")
        self.assertEqual(lineno, 1)
        self.assertEqual(segment, "skills")

    def test_permitted_bin_reference_is_not_a_violation(self):
        # The marketplace contributes `plugin/bin` to PATH, so a document
        # describing runtime is correct as written. Roughly half this repo's
        # `plugin/` references are this case.
        self.track("README.md", "Only `plugin/bin` is on PATH; nothing under `scripts/` is.\n")
        violations, scanned = self.scan()
        self.assertEqual(scanned, 1)
        self.assertEqual(violations, [])

    def test_deployed_path_is_not_a_violation(self):
        # A rooted path names a specific deployed tree, not this repo's build
        # output — the preceding `/` is what distinguishes them.
        self.track("README.md", "Live components load from ~/work/deploy/puck-0.6.0/plugin/skills/.\n")
        violations, _scanned = self.scan()
        self.assertEqual(violations, [])

    def test_corrected_source_paths_are_not_violations(self):
        # The shape every fix in #3365 produces. If this trips, the gate makes
        # the correct form unwritable and the fix has nowhere to land.
        self.track(
            "ATTRIBUTION.md",
            "See `plugin-public/skills/security/SKILL.md` and `plugin-private/agents/Ink.md`.\n",
        )
        violations, scanned = self.scan()
        self.assertEqual(scanned, 1)
        self.assertEqual(violations, [])

    def test_permitted_segment_is_matched_exactly(self):
        # `bin` is permitted; `binaries` is a different directory that nobody
        # vetted. A `startswith("plugin/bin")` implementation passes this.
        self.track("README.md", "Ship it from `plugin/binaries/puck`.\n")
        violations, _scanned = self.scan()
        self.assertEqual(len(violations), 1)
        self.assertEqual(violations[0][2], "binaries")

    def test_every_declared_exclusion_is_wired(self):
        violation = "see `plugin/agents/Warden.md`\n"
        excluded = [f"{prefix}note.md" for prefix in source_path_check.FROZEN_PREFIXES]
        excluded += [f"{prefix}note.md" for prefix in source_path_check.SUBJECT_MATTER_PREFIXES]
        excluded += list(source_path_check.SUBJECT_MATTER_FILES)
        self.assertGreater(len(excluded), 1, "the module declares no exclusions — this test would be vacuous")

        for rel_path in excluded:
            with self.subTest(excluded=rel_path):
                self.setUp()  # a fresh fixture repo per case, so one leak cannot hide another
                self.track(rel_path, violation)
                # A scanned file alongside it, so a zero here can never be an
                # empty population masquerading as a working exclusion.
                self.track("README.md", "nothing interesting\n")
                violations, scanned = self.scan()
                self.assertEqual(scanned, 1, f"{rel_path} was scanned; it is declared excluded")
                self.assertEqual(violations, [])

    def test_binary_file_is_skipped_not_fatal(self):
        path = self.repo / "team/avatar.png"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"\x89PNG\r\n\x1a\n\xff\xfe\x00binary plugin/agents/x")
        self.git("add", "-f", "team/avatar.png")
        self.track("README.md", "text\n")
        violations, scanned = self.scan()
        self.assertEqual(scanned, 1)
        self.assertEqual(violations, [])

    def test_empty_population_refuses(self):
        # Every tracked file excluded. A gate that ranges over nothing must not
        # report a pass — `check-frontmatter.py` carries the same rule after
        # globbing zero files and returning 0.
        self.track("docs/plans/note.md", "see `plugin/agents/Warden.md`\n")
        with self.assertRaises(source_path_check.ScanRefused) as ctx:
            self.scan()
        self.assertIn("vacuous", str(ctx.exception))


if __name__ == "__main__":
    unittest.main()
