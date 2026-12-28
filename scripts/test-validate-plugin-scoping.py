#!/usr/bin/env python3
"""test-validate-plugin-scoping — regression pin for #3291 face 2: each
invoking tree's `scripts/validate-plugin.sh` must resolve `$PLUGIN_ROOT` to
ITS OWN `plugin/`, never a sibling's — even when a sibling worktree carrying
its own copy of the same script physically sits inside `.claude/worktrees/`.

⚠ EXTENDED FOR #3701 (2026-09-27): `validate-plugin.sh` now calls `claude
plugin validate` TWICE per run — once against `$REPO_ROOT` (the marketplace
manifest) and once against `$PLUGIN_ROOT` (the plugin manifest), in that
order. The stub `claude` below logs one line per call, so every assertion
here now expects TWO log lines per invocation of the script, not one — the
first naming the invoking tree's own repo root, the second its own
`plugin/`. The scoping property under test is unchanged: BOTH lines must
belong to the SAME tree that invoked the script.

⛔ MEDIUM, Warden review 2026-09-28: nothing above exercises
validate-plugin.sh's own exit-code AGGREGATION (`overall=0`; each call ORs
its failure into it; `exit "$overall"`). Warden showed the mutants
`exit "$plugin_code"` and `exit "$marketplace_code"` — each silently
discarding the OTHER call's exit code — both pass all four tests above,
because the stub always exits 0 there; nothing ever gives it a reason to
fail. `test_marketplace_failure_is_not_masked_by_plugin_success` and
`test_plugin_failure_is_not_masked_by_marketplace_success` below fail
exactly ONE call each via `$CLAUDE_STUB_FAIL`, using their own
`subprocess.run` rather than `run_validate` (which asserts `returncode ==
0` and would fail on the very case being constructed). Confirmed
2026-09-28: both new cases FAIL against a scratch copy of
validate-plugin.sh mutated to `exit "$plugin_code"` and to
`exit "$marketplace_code"` respectively, and PASS against the real,
committed script.

⛔ WHY A REGRESSION PIN, NOT A FIX FOR A LIVE DEFECT. `scripts/validate-plugin.sh`
has had exactly ONE commit since it entered this repo (`git log --all` on the
file: `37dcefd`, the 2026-08-11 absorb) and has ALWAYS resolved its own
root via `${BASH_SOURCE[0]}` — never a glob over `.claude/worktrees/*/plugin`.
#3291's task record measured a run on 2026-08-17 where `just ci` in the MAIN
checkout reported a failure naming a WORKTREE's `plugin/` path; re-tested
2026-09-27 for this fix (an untracked `.claude/worktrees/faketest/plugin/`
seeded with an invalid manifest and a frontmatter-less SKILL.md, `just
ci-plugin` run from an unrelated worktree's own root): not reproduced
2026-09-27; mechanism unidentified; traced: validate-plugin.sh,
source_path_check.py, stage_from_index.py, check-payload-links. This test
PINS the mechanism responsible for the isolation these four DO have
(`validate-plugin.sh` self-locates via BASH_SOURCE; `source_path_check.py`
and `stage_from_index.py` both enumerate via `git ls-files`, which never
lists anything under the gitignored `.claude/worktrees/`;
`check-payload-links`'s `repo_root_top_level_dirs` is a non-recursive
top-level `read_dir`) so a future rewrite of `validate-plugin.sh` cannot
silently reopen face 2 — it is not evidence that today's code needed
fixing, and it is not a claim that the 2026-08-17 mechanism is fully
identified or ruled out beyond this repo's own scripts.

⚠ POSITIVE CONTROL, RUN MANUALLY (#3291) AND NOT SHIPPED HERE. A copy of `validate-plugin.sh` mutated to glob
`.claude/worktrees/*/plugin` (the exact mechanism the task record describes)
was run against this same test file and failed two of the three cases —
confirming the harness here can actually detect the bug it exists to guard
against, not just pass vacuously on already-correct code
(`puck-check-covers-the-claim`'s positive-control-on-a-hit discipline). Not
wired in permanently: shipping a deliberately-broken sibling script as
"test fixture code" is worse than a one-time manual measurement recorded in
prose, matching how `test-stage-from-index.py`'s docstring records its own
mutation-testing history rather than shipping the mutant.

Runs the REAL `scripts/validate-plugin.sh`, copied verbatim into a fixture
"main checkout" and into a nested `.claude/worktrees/fake/` inside it —
mirroring how this harness actually nests worktrees under the checkout it
isolates from (see the `sandbox-git-command-form` project memory and
`puck-worktrees`). A stub `claude` on `PATH` records the argument it was
invoked with instead of running the real CLI, so this test needs no `claude`
installation and is not sensitive to `claude plugin validate`'s own
behaviour — only to WHICH PATH `validate-plugin.sh` hands it.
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

REPO_ROOT = Path(__file__).resolve().parent.parent
REAL_SCRIPT = REPO_ROOT / "scripts" / "validate-plugin.sh"

STUB_CLAUDE = """#!/usr/bin/env bash
# Records the path it was asked to validate (log file, read by the scoping
# tests) and ALSO prints an identifiable line to its OWN stdout for every
# call — validate-plugin.sh captures and re-echoes that line via
# `$(claude ... 2>&1)`, so a driving test can confirm from
# validate-plugin.sh's combined stdout that BOTH calls actually ran, not
# just that the log file recorded them. Exits 1 (instead of the default 0)
# when $3 matches $CLAUDE_STUB_FAIL, so a test can fail exactly ONE of the
# two calls without needing a real `claude` that can actually fail
# validation (#3701 MEDIUM, Warden review 2026-09-28).
echo "$3" >> "$CLAUDE_STUB_LOG"
if [ -n "${CLAUDE_STUB_FAIL:-}" ] && [ "$3" = "$CLAUDE_STUB_FAIL" ]; then
    echo "stub claude: FAIL for $3"
    exit 1
fi
echo "stub claude: ok for $3"
exit 0
"""


class ValidatePluginScopingTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="validate-plugin-scoping-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)

        # A fixture "main checkout" with its own scripts/ and plugin/, plus a
        # nested worktree carrying its OWN copy of the same script and its
        # OWN plugin/ — the exact physical shape `.gitignore`'s own
        # `.claude/worktrees/` rule and this harness's worktree convention
        # produce (this worktree's own root sits at
        # `<main-checkout>/.claude/worktrees/<name>`).
        self.main = self.tmp / "main-checkout"
        self.worktree = self.main / ".claude" / "worktrees" / "fake"
        for root in (self.main, self.worktree):
            (root / "scripts").mkdir(parents=True)
            (root / "plugin" / ".claude-plugin").mkdir(parents=True)
            shutil.copyfile(REAL_SCRIPT, root / "scripts" / "validate-plugin.sh")
            (root / "scripts" / "validate-plugin.sh").chmod(0o755)

        # Stub `claude` on its own PATH entry so neither invocation depends
        # on a real installation.
        bin_dir = self.tmp / "bin"
        bin_dir.mkdir()
        stub = bin_dir / "claude"
        stub.write_text(STUB_CLAUDE)
        stub.chmod(stub.stat().st_mode | stat.S_IEXEC)
        self.log = self.tmp / "claude-stub.log"
        self.env = dict(os.environ)
        self.env["PATH"] = f"{bin_dir}:{self.env['PATH']}"
        self.env["CLAUDE_STUB_LOG"] = str(self.log)

    def run_validate(self, cwd: Path) -> None:
        proc = subprocess.run(
            ["bash", "scripts/validate-plugin.sh"],
            cwd=cwd,
            capture_output=True,
            text=True,
            env=self.env,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertEqual(proc.returncode, 0, f"stub claude reported failure: {proc.stdout}\n{proc.stderr}")

    def test_main_checkout_resolves_its_own_plugin(self):
        self.run_validate(self.main)
        seen = self.log.read_text().splitlines()
        self.assertEqual(seen, [str(self.main), str(self.main / "plugin")])

    def test_worktree_resolves_its_own_plugin_not_the_mains(self):
        self.run_validate(self.worktree)
        seen = self.log.read_text().splitlines()
        self.assertEqual(seen, [str(self.worktree), str(self.worktree / "plugin")])
        self.assertNotIn(str(self.main), seen)
        self.assertNotIn(str(self.main / "plugin"), seen)

    def test_running_both_never_cross_contaminates(self):
        # The exact #3291 face-2 shape: the MAIN checkout's gate must never
        # be affected by a sibling worktree existing, staged or not.
        self.run_validate(self.worktree)
        self.run_validate(self.main)
        seen = self.log.read_text().splitlines()
        self.assertEqual(
            seen,
            [
                str(self.worktree),
                str(self.worktree / "plugin"),
                str(self.main),
                str(self.main / "plugin"),
            ],
        )

    def test_marketplace_failure_is_not_masked_by_plugin_success(self):
        # #3701 MEDIUM (Warden review, 2026-09-28). Fail ONLY the marketplace
        # call ($REPO_ROOT); the plugin call still succeeds. A correct
        # script aggregates both exit codes (`overall=0`, OR'd per call,
        # `exit "$overall"`), so this must still report failure overall. The
        # `exit "$plugin_code"` mutant discards the marketplace call's own
        # exit code entirely and would report success instead — this case
        # exists to catch exactly that mutant. NOT `run_validate`: that
        # helper asserts `returncode == 0`, which is the wrong assertion for
        # a deliberately-failing case.
        env = dict(self.env)
        env["CLAUDE_STUB_FAIL"] = str(self.main)
        proc = subprocess.run(
            ["bash", "scripts/validate-plugin.sh"],
            cwd=self.main,
            capture_output=True,
            text=True,
            env=env,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertNotEqual(proc.returncode, 0, f"stdout={proc.stdout}\nstderr={proc.stderr}")
        # Both calls' stub output lines appear in stdout — proves the script
        # still ran (and reported) the PLUGIN call after the MARKETPLACE
        # call failed, rather than short-circuiting.
        self.assertIn(f"stub claude: FAIL for {self.main}", proc.stdout)
        self.assertIn(f"stub claude: ok for {self.main / 'plugin'}", proc.stdout)
        # The script's own diagnostic names the root that actually failed.
        self.assertIn(str(self.main), proc.stderr)
        self.assertIn("marketplace manifest", proc.stderr)

    def test_plugin_failure_is_not_masked_by_marketplace_success(self):
        # Mirror of the case above, failing the PLUGIN call instead — this
        # is what catches the `exit "$marketplace_code"` mutant, which
        # discards the plugin call's own exit code entirely.
        env = dict(self.env)
        env["CLAUDE_STUB_FAIL"] = str(self.main / "plugin")
        proc = subprocess.run(
            ["bash", "scripts/validate-plugin.sh"],
            cwd=self.main,
            capture_output=True,
            text=True,
            env=env,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertNotEqual(proc.returncode, 0, f"stdout={proc.stdout}\nstderr={proc.stderr}")
        self.assertIn(f"stub claude: ok for {self.main}", proc.stdout)
        self.assertIn(f"stub claude: FAIL for {self.main / 'plugin'}", proc.stdout)
        self.assertIn(str(self.main / "plugin"), proc.stderr)

    def test_resolution_is_independent_of_caller_cwd(self):
        # ⛔ MEASURED (Warden review): a `PLUGIN_ROOT="$PWD/plugin"` mutant
        # passes all three tests above, because every call above happens to
        # set cwd TO the tree being resolved — cwd and "own tree" are
        # confounded there. Invoking the WORKTREE's script by ABSOLUTE path
        # while cwd is `self.tmp` (neither tree) breaks that confound: a
        # correct BASH_SOURCE-based resolution still finds the worktree's own
        # plugin/ (it never reads cwd at all); a $PWD-based one would resolve
        # to `self.tmp/plugin`, which does not even exist.
        proc = subprocess.run(
            ["bash", str(self.worktree / "scripts" / "validate-plugin.sh")],
            cwd=self.tmp,
            capture_output=True,
            text=True,
            env=self.env,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertEqual(proc.returncode, 0, f"stub claude reported failure: {proc.stdout}\n{proc.stderr}")
        seen = self.log.read_text().splitlines()
        self.assertEqual(seen, [str(self.worktree), str(self.worktree / "plugin")])


if __name__ == "__main__":
    unittest.main()
