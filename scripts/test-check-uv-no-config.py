#!/usr/bin/env python3
"""test-check-uv-no-config — prove scripts/check-uv-no-config.py can fail, and that it passes on a clean tree.

Seeds a temporary tree with violations of each rule and conforming commands of each shape, and asserts the
check reports exactly the seeded violations. A check that only ever saw a clean tree would read the same
whether it worked or not.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from harness_bounds import HARNESS_WALL_CLOCK_SECONDS  # noqa: E402

SCRIPT = HERE / "check-uv-no-config.py"
spec = importlib.util.spec_from_file_location("check_uv_no_config", SCRIPT)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

# Line numbers are asserted below: keep this text and the expected list in step.
SEEDED = """\
Good: `uv run --no-config --no-project --python X tests/t.py`.
Good, wrapped: `uv python find
  --no-config --system --managed-python '>=3.12'`.
Good: `uv python install --no-config --no-bin 3.12`.
Bad, no flag: `uv python install 3.12`.
Bad, install lacks --no-bin: `uv python install --no-config 3.12`.
Bad: `uv lock --script`.
Bad, wrapped after uv: `uv
  run --no-project script.py`.
Bad find: `uv python find '>=3.12'`.
Two in one span: `uv lock --no-config --script && uv lock --script`.
Global flag first: `uv --quiet run --no-project script.py`.
Prose, from uv lock to the end of the line, names no flag.

```sh
uv run --with pkg python3 x.py
uv run --no-config --with pkg python3 x.py
```

~~~sh
uv tool install pkg
~~~
"""
# Each seed pins one piece of the splitting logic; line numbers are asserted below.
SPLIT = "\n".join([
    "Bad then good: `uv lock --script && uv run --no-config y`.",       # 1  needs the && split
    "",
    "```sh",
    "uv lock x; uv run --no-config y",                                  # 4  needs the ; split, fenced
    "```",
    "",
    "Subst after: `uv lock x $(uv run --no-config y)`.",                # 7  needs the $( split
    "",
    "Subst before: `$(uv lock x) --no-config`.",                        # 9  needs the ) split
    "",
    "Comment: `uv lock x # --no-config`.",                              # 11 needs the # cut
    "",
    "Bare uv lock in a paragraph that ends here.",                      # 13 needs the blank-line stop
    "",
    "The next paragraph carries --no-config here",
    "",
    "Long window: bare uv lock then " + "x" * 300 + " --no-config",      # 17 needs WINDOW_CAP
    "",
    "~~~sh",
    "uv lock x",                                                        # 20 needs ~~~ recognition
    "uv run --no-config y",
    "~~~",
    "",
])
SPLIT_BAD_LINES = [1, 4, 7, 9, 11, 13, 17, 20]


class UvNoConfigCheck(unittest.TestCase):
    def tree(self, body: str, name: str = "x.md") -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / "plugin-public").mkdir()
        (root / "plugin-private").mkdir()
        (root / "plugin-public" / name).write_text(body, encoding="utf-8")
        return root

    def run_cli(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, str(SCRIPT), *args], capture_output=True, text=True,
                              timeout=HARNESS_WALL_CLOCK_SECONDS)

    def test_reports_each_seeded_violation_and_only_those(self):
        # Given a tree with violations of every rule among conforming commands
        root = self.tree(SEEDED)
        # When it is scanned with no allowances
        problems, scanned, _ = check.scan(root, {})
        # Then exactly the seeded lines are reported, by file:line
        got = sorted(int(p.split(":")[1]) for p in problems)
        self.assertEqual(got, [5, 6, 7, 8, 10, 11, 12, 13, 16, 21])
        self.assertEqual(scanned, 1)
        by_line = {int(p.split(":")[1]): p for p in problems}
        # the --no-bin rule fires alone on line 6; line 5 lacks both
        self.assertTrue(by_line[6].endswith("lacks --no-bin"), by_line[6])
        self.assertTrue(by_line[5].endswith("lacks --no-config, lacks --no-bin"), by_line[5])
        # two commands in one span: only the unflagged one is reported
        self.assertEqual(by_line[11], "plugin-public/x.md:11: `uv lock --script` lacks --no-config")
        # `from uv lock` prose is flagged now: no word exempts a mention
        self.assertIn("uv lock", by_line[13])

    def test_splitting_logic_reports_exactly_the_unflagged_command_on_its_line(self):
        problems, _, _ = check.scan(self.tree(SPLIT), {})
        self.assertEqual(sorted(int(p.split(":")[1]) for p in problems), SPLIT_BAD_LINES, problems)
        # the good half of a two-command span is never reported
        self.assertFalse([p for p in problems if "uv run" in p], problems)

    def test_cli_exits_1_on_the_seeded_tree(self):
        r = self.run_cli(str(self.tree(SEEDED)))
        self.assertEqual(r.returncode, 1, r.stdout)

    def test_main_returns_0_on_a_clean_tree_with_no_allowances(self):
        root = self.tree("No command here, and `uv run --no-config x.py` is fenced.\n")
        with contextlib.redirect_stdout(io.StringIO()) as out:
            code = check.main(["check", str(root)], {})
        self.assertEqual(code, 0, out.getvalue())

    def test_an_allowance_is_exact_to_its_file(self):
        body = "Not to do: `uv lock --script`.\n"
        root = self.tree(body, name="x.md")
        allowed = {("plugin-public/x.md", "uv lock --script"): "test"}
        problems, _, used = check.scan(root, allowed)
        self.assertEqual(problems, [])
        self.assertEqual(used, set(allowed))
        # near miss: the same text in a different file is not allowed
        other = self.tree(body, name="y.md")
        problems, _, used = check.scan(other, allowed)
        self.assertEqual(len(problems), 1)
        self.assertIn("plugin-public/y.md:1:", problems[0])
        self.assertEqual(used, set())

    def test_a_stale_allowance_fails_the_run(self):
        root = self.tree("Nothing to flag here.\n")
        stale = {("plugin-public/x.md", "uv run"): "matches nothing"}
        with contextlib.redirect_stdout(io.StringIO()) as out:
            code = check.main(["check", str(root)], stale)
        self.assertEqual(code, 1)
        self.assertIn("stale allowance for `uv run`", out.getvalue())

    def test_empty_tree_exits_2_and_says_why(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        r = self.run_cli(tmp.name)
        self.assertEqual(r.returncode, 2, r.stdout)
        self.assertIn("scanned 0 files", r.stderr)

    def test_non_utf8_file_exits_2(self):
        root = self.tree("x")
        (root / "plugin-public" / "bad.md").write_bytes(b"\xff\xfe\x00 uv run")
        r = self.run_cli(str(root))
        self.assertEqual(r.returncode, 2, r.stdout)
        self.assertIn("cannot read tree", r.stderr)

    def test_the_repository_tree_is_clean(self):
        r = self.run_cli()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main()
