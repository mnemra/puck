#!/usr/bin/env python3
"""test-marketplace-source — hermetic tests for scripts/marketplace_source.py,
the shared `source`-field validator both `deploy_prune.py` and
`activate_verify.py` route through (#3322 review finding §5, then F1).

MEASURED (independent review, 2026-08-16): gutting BOTH limbs of
`resolve_source` (the `..` string check and the post-resolve containment
check) left the existing test suites 48/48 GREEN, because the two limbs mask
each other on the fixtures used there, and the callers' own downstream
existence checks raise the SAME EXCEPTION TYPE for an unresolved escape as
for a genuinely missing payload — so a test asserting only the type cannot
tell which check fired. Every test below is built to fail if either limb is
individually removed:

- `test_dotdot_that_resolves_back_inside_root_still_refuses` isolates the
  `..` STRING check: the path net-resolves INSIDE the deploy root (so the
  containment limb alone would pass it), and the string contains `..`
  literally (so the string-check limb alone catches it). Only the `..` limb
  can refuse this one.
- `test_symlink_escape_refuses` isolates the CONTAINMENT check: the source
  string contains no `..` anywhere (so the string-check limb never fires),
  but resolving it follows a symlink to a directory outside the deploy
  root — the case the module's own docstring names and MEASURED to have had
  no test anywhere. Only the containment limb can refuse this one.

Safe to run inside `just ci-plugin` — filesystem and symlinks only, no
`claude` CLI, no real config.
"""

from __future__ import annotations

import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import marketplace_source  # noqa: E402


class ResolveSourceTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="marketplace-source-test-"))
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)

    def test_empty_source_refuses(self):
        with self.assertRaises(marketplace_source.InvalidSource) as ctx:
            marketplace_source.resolve_source(self.root, "")
        self.assertIn("empty", str(ctx.exception))

    def test_absolute_path_refuses(self):
        with self.assertRaises(marketplace_source.InvalidSource) as ctx:
            marketplace_source.resolve_source(self.root, "/etc/passwd")
        self.assertIn("absolute", str(ctx.exception))

    def test_dotdot_that_resolves_back_inside_root_still_refuses(self):
        # Isolates the `..` STRING-CHECK limb. "sub/../plugin" resolves to
        # exactly `self.root/plugin` — INSIDE the root — so the CONTAINMENT
        # limb alone would happily accept it. The official marketplace docs
        # prohibit `..` outright, not just "any `..` that nets outside", so
        # this must still refuse, and only the string-check limb can do it.
        # If that limb is ever removed while containment stays intact, this
        # is the test that goes green-to-red.
        (self.root / "plugin").mkdir()
        with self.assertRaises(marketplace_source.InvalidSource) as ctx:
            marketplace_source.resolve_source(self.root, "sub/../plugin")
        self.assertIn("'..'", str(ctx.exception))

    def test_symlink_escape_refuses(self):
        # Isolates the CONTAINMENT limb. The source string "./plugin"
        # contains no `..` anywhere, so the string-check limb never fires —
        # but `plugin` is a SYMLINK pointing outside the deploy root, so
        # resolving it escapes. MEASURED: this exact case had no test
        # anywhere before this file, despite the module's own docstring
        # naming it explicitly ("refusing ... even after symlink
        # resolution"). A REAL directory sits at the escape target so an
        # existence check downstream (in a caller) could not mask this.
        escape_target = self.root.parent / f"marketplace-source-escape-{self.root.name}"
        escape_target.mkdir()
        self.addCleanup(shutil.rmtree, escape_target, ignore_errors=True)
        (self.root / "plugin").symlink_to(escape_target)

        with self.assertRaises(marketplace_source.InvalidSource) as ctx:
            marketplace_source.resolve_source(self.root, "./plugin")
        self.assertIn("escapes deploy root", str(ctx.exception))

    def test_valid_relative_path_resolves(self):
        payload = self.root / "puck-1.0.0" / "plugin"
        payload.mkdir(parents=True)
        resolved = marketplace_source.resolve_source(self.root, "./puck-1.0.0/plugin")
        self.assertEqual(resolved, payload.resolve())

    def test_multi_segment_valid_path_resolves(self):
        # The official docs' own documented example shape — a nested
        # relative path, not just a single segment.
        payload = self.root / "nested" / "dir" / "plugin"
        payload.mkdir(parents=True)
        resolved = marketplace_source.resolve_source(self.root, "./nested/dir/plugin")
        self.assertEqual(resolved, payload.resolve())


if __name__ == "__main__":
    unittest.main()
