#!/usr/bin/env python3
"""test-check-brain-cli-skill — pins the hang tripwire of
scripts/check-brain-cli-skill.py and the shared harness bound (#3811).

The check's `--help` bound was a fixed 15 s that machine load crossed (red on a
binary that answers in 8 ms). It is now the generous shared bound in
scripts/harness_bounds.py. Widening a bound must not leave the check unable to
fail on a genuinely hung binary, so this seeds exactly that: a stand-in that
never answers, asserts the check goes RED with a hang message, and asserts the
hang is not retried.

It also guards the class across scripts/*.py, OPT-OUT: every script is scanned
unless named in EXCLUDED_SCRIPTS with a reason, so a new script that spawns a
child without the shared bound fails here. Two instruments: an `ast` pass
(every subprocess spawn carries a `timeout` keyword that is the shared
constant) and a text pass (no numeric-literal timeout or `.wait(<n>)`). Each is
proven against seeded violations below.
"""

from __future__ import annotations

import ast
import importlib.util
import io
import os
import re
import stat
import sys
import tempfile
import time
import subprocess
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))

import harness_bounds  # noqa: E402


def _load(filename: str, modname: str):
    spec = importlib.util.spec_from_file_location(modname, SCRIPTS / filename)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


check = _load("check-brain-cli-skill.py", "check_brain_cli_skill")

# The seeded-hang tests use this tiny bound; it is the PARAMETER under test,
# not the production default.
SEEDED_BOUND_SECONDS = 1.0

# Opt-out polarity: everything under scripts/*.py is scanned except these.
EXCLUDED_SCRIPTS = {
    "check-hooks.py": (
        "spawns each hook under the hook's own DECLARED timeout — that "
        "production budget is the behaviour, not a harness bound"
    ),
    "test-check-hooks.py": (
        "its `timeout: 1` fixture is the behaviour under test (a gate must "
        "honour a declared timeout) and its gate bound is already 180 s"
    ),
}

SPAWN_FUNCS = {"run", "Popen", "check_output", "check_call", "call"}
ALLOWED_TIMEOUT_NAME = "HARNESS_WALL_CLOCK_SECONDS"

# Digit, open paren, or an int()/float() wrapper after `timeout =`; or a
# numeric `.wait(`/`.communicate(` argument. Seeds below are built by
# concatenation so this file does not match itself.
LITERAL_RE = re.compile(
    r"\btimeout\s*=\s*(?:\d|\(|float\(|int\()|\.(?:wait|communicate)\(\s*[\d(]"
)


def literal_hits(name: str, text: str) -> list[str]:
    return [
        f"{name}:{n}: {line.strip()}"
        for n, line in enumerate(text.splitlines(), 1)
        if LITERAL_RE.search(line)
    ]


def _is_spawn(call: ast.Call, bare: set[str]) -> bool:
    f = call.func
    if isinstance(f, ast.Attribute):
        return (
            isinstance(f.value, ast.Name)
            and f.value.id == "subprocess"
            and f.attr in SPAWN_FUNCS
        )
    return isinstance(f, ast.Name) and f.id in bare


def spawn_violations(name: str, text: str) -> list[str]:
    """Every subprocess spawn must carry `timeout=<HARNESS constant>` (or a
    `timeout=timeout` forward from a parameter of that name)."""
    tree = ast.parse(text)
    bare: set[str] = set()
    for n in ast.walk(tree):
        if isinstance(n, ast.ImportFrom) and n.module == "subprocess":
            bare |= {a.asname or a.name for a in n.names} & SPAWN_FUNCS
    out: list[str] = []

    def visit(node: ast.AST, params: set[str]) -> None:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
            a = node.args
            params = params | {
                x.arg for x in a.posonlyargs + a.args + a.kwonlyargs
            }
        if isinstance(node, ast.Call) and _is_spawn(node, bare):
            kws = {k.arg: k.value for k in node.keywords}
            v = kws.get("timeout")
            ok = isinstance(v, ast.Name) and (
                v.id == ALLOWED_TIMEOUT_NAME
                or (v.id == "timeout" and "timeout" in params)
            )
            if not ok:
                out.append(
                    f"{name}:{node.lineno}: subprocess spawn without "
                    f"timeout={ALLOWED_TIMEOUT_NAME}"
                )
        for child in ast.iter_child_nodes(node):
            visit(child, params)

    visit(tree, set())
    return out


def scan_dir(directory: Path) -> list[str]:
    hits: list[str] = []
    for path in sorted(directory.glob("*.py")):
        if path.name in EXCLUDED_SCRIPTS:
            continue
        text = path.read_text("utf-8")
        hits += literal_hits(path.name, text)
        hits += spawn_violations(path.name, text)
    return hits


def _stand_in(directory: Path, body: str) -> Path:
    path = directory / "brain"
    path.write_text("#!/bin/sh\n" + body + "\n", encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


class TestHangTripwire(unittest.TestCase):
    """Spawns are counted in THIS process, around `subprocess.run`, never by the
    child writing a marker (#4436). A fresh executable's first exec costs ~200 ms
    on macOS and 1-2 s under load (measured), so a child killed at the 1 s seeded
    bound may never run its first line: a child-side counter then does not exist,
    and the assertion fails on start latency rather than on a retry.

    Blind spot, named: only `subprocess.Popen` (hence every subprocess.* spawn)
    is counted. A retry through `os.system`, `os.spawn*`, `os.posix_spawn` or
    `os.exec*` would not be, and the AST scan below checks that each spawn
    carries the shared timeout, not how many there are."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.dir = Path(self._tmp.name)
        real_popen = subprocess.Popen
        self.spawns = 0

        def counting_popen(*args, **kwargs):
            self.spawns += 1
            return real_popen(*args, **kwargs)

        # Popen, not run: run, call, check_call and check_output all resolve
        # the module-global Popen at call time, so this counts strictly more.
        patcher = mock.patch.object(check.subprocess, "Popen", counting_popen)
        patcher.start()
        self.addCleanup(patcher.stop)

    def _hung(self, preamble: str = "") -> Path:
        # Never answers. `preamble` lets a test seed a slow start before it.
        return _stand_in(self.dir, f"{preamble}exec sleep 60")

    def test_hung_binary_raises_helphung_once(self) -> None:
        hung = self._hung()
        with self.assertRaises(check.HelpHung) as ctx:
            check.run_help([], binary=hung, timeout=SEEDED_BOUND_SECONDS)
        # Never retried: exactly one spawn, however long it took.
        self.assertEqual(self.spawns, 1)
        self.assertIn("treated as a hang", str(ctx.exception))
        self.assertNotIn("load flake", str(ctx.exception))

    def test_slow_starting_hung_binary_is_still_one_spawn(self) -> None:
        # Seeded slow start: the child is killed while still in its `sleep 3`,
        # before reaching the `exec sleep 60` line, so anything it wrote itself
        # would be absent. The parent count does not depend on the child.
        slow = self._hung("sleep 3\n")
        with self.assertRaises(check.HelpHung):
            check.run_help([], binary=slow, timeout=SEEDED_BOUND_SECONDS)
        self.assertEqual(self.spawns, 1)

    def test_main_is_red_on_hung_binary_without_retry(self) -> None:
        hung = self._hung()
        # A fixture skill: main() reads the skill before it asks the binary.
        skill = self.dir / "brain-cli"
        skill.mkdir()
        (skill / "SKILL.md").write_text("```bash\nbrain task get --id N\n```\n")
        orig_skill, orig_binary, orig_run_help = check.SKILL_DIR, check.BINARY, check.run_help

        def seeded(path_words, binary=None, timeout=SEEDED_BOUND_SECONDS):
            return orig_run_help(path_words, binary=hung, timeout=SEEDED_BOUND_SECONDS)

        check.SKILL_DIR = skill
        check.BINARY = hung
        check.run_help = seeded
        try:
            out = io.StringIO()
            with redirect_stdout(out):
                rc = check.main()
        finally:
            check.SKILL_DIR, check.BINARY, check.run_help = orig_skill, orig_binary, orig_run_help
        self.assertEqual(rc, 1, out.getvalue())
        self.assertIn("treated as a hang", out.getvalue())
        self.assertEqual(self.spawns, 1)

    def test_prompt_binary_does_not_trip(self) -> None:
        prompt = _stand_in(self.dir, "echo hello-help")
        # The shared bound, not the 1 s seeded one: this asserts a responsive
        # binary is not read as hung, and a fresh stand-in's first exec alone
        # crosses 1 s under load (#4436). The bound was the defect here.
        text = check.run_help(
            [], binary=prompt, timeout=harness_bounds.HARNESS_WALL_CLOCK_SECONDS
        )
        self.assertIn("hello-help", text)

    def test_default_bound_is_the_generous_shared_one(self) -> None:
        self.assertGreaterEqual(harness_bounds.HARNESS_WALL_CLOCK_SECONDS, 60)
        self.assertEqual(
            check.run_help.__defaults__[-1], harness_bounds.HARNESS_WALL_CLOCK_SECONDS
        )


# A stand-in `brain` whose clap-shaped --help covers two top-level nouns, so a
# fixture skill can document one in SKILL.md and the other only in a
# reference. Any path it does not know prints nothing (no Commands/Options).
_FAKE_BRAIN = """case "$*" in
  "--help") printf 'Commands:\\n  task  t\\n  carrier  c\\n  help  h\\n\\nOptions:\\n  --json  j\\n' ;;
  "task --help") printf 'Commands:\\n  get  g\\n\\nOptions:\\n  --json  j\\n' ;;
  "task get --help") printf 'Options:\\n  --id <ID>  i\\n  --json  j\\n' ;;
  "carrier --help") printf 'Commands:\\n  get  g\\n\\nOptions:\\n  --json  j\\n' ;;
  "carrier get --help") printf 'Options:\\n  --repo <R>  r\\n  --name <N>  n\\n' ;;
esac"""

_CORE = (
    "<brain-cli>\n\n```bash\nbrain task get --id N\n```\n\n"
    "Before any `brain carrier` command, read `references/carrier.md`.\n\n"
    "<not-yet-covered>\n</not-yet-covered>\n\n</brain-cli>\n"
)
_CARRIER_REF = "```bash\nbrain carrier get --repo R --name N\n```\n"


class TestReadsEveryFile(unittest.TestCase):
    """The split skill (#3784, #3546 D6): the gate must range over SKILL.md AND
    every reference, and fail closed on anything it cannot read or check."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        root = Path(self._tmp.name)
        self.brain = _stand_in(root, _FAKE_BRAIN)
        self.skill = root / "brain-cli"
        (self.skill / "references").mkdir(parents=True)
        (self.skill / "SKILL.md").write_text(_CORE, encoding="utf-8")
        self.ref = self.skill / "references" / "carrier.md"
        self.ref.write_text(_CARRIER_REF, encoding="utf-8")

    def _run(self) -> tuple[int, str]:
        out = io.StringIO()
        with redirect_stdout(out):
            rc = check.run(self.skill, self.brain)
        return rc, out.getvalue()

    def test_clean_split_skill_is_green_and_counts_the_reference(self) -> None:
        # Positive control. `carrier` is documented ONLY in the reference, so a
        # gate that read SKILL.md alone would go red on reconciliation here.
        rc, out = self._run()
        self.assertEqual(rc, 0, out)
        self.assertIn("2 invocation(s) OK across 2 file(s)", out)
        self.assertIn("(2 documented + 0 stated-omitted)", out)

    def test_bad_flag_seeded_in_a_reference_is_red(self) -> None:
        self.ref.write_text(
            "```bash\nbrain carrier get --repo R --bogus-flag\n```\n", encoding="utf-8"
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: flag '--bogus-flag' not found", out)

    def test_named_reference_that_is_missing_is_red(self) -> None:
        self.ref.unlink()
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("names `references/carrier.md` but no such file exists", out)

    def test_reference_never_named_in_skill_md_is_red(self) -> None:
        (self.skill / "references" / "orphan.md").write_text("x\n", encoding="utf-8")
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/orphan.md is never named", out)

    def test_non_utf8_reference_is_red_not_skipped(self) -> None:
        self.ref.write_bytes(b"```bash\nbrain carrier get \xff\xfe\n```\n")
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: not valid UTF-8", out)

    def test_non_markdown_file_in_the_skill_is_red(self) -> None:
        (self.skill / "references" / "notes.txt").write_text("x\n", encoding="utf-8")
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/notes.txt: not a .md file", out)

    def test_brain_line_in_a_non_bash_fence_is_red(self) -> None:
        self.ref.write_text(
            "```sh\nbrain carrier get --repo R --bogus-flag\n```\n", encoding="utf-8"
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: a ```sh fence holds", out)

    def test_main_runs_on_skill_dir_and_binary(self) -> None:
        # main() must hand its module-level targets to run(): point them at the
        # fixture and see both the green and a seeded red through main() itself.
        orig = check.SKILL_DIR, check.BINARY
        check.SKILL_DIR, check.BINARY = self.skill, self.brain
        try:
            out = io.StringIO()
            with redirect_stdout(out):
                rc = check.main()
            self.assertEqual(rc, 0, out.getvalue())
            self.assertIn("across 2 file(s)", out.getvalue())
            self.ref.write_text(
                "```bash\nbrain carrier get --bogus-flag\n```\n", encoding="utf-8"
            )
            out = io.StringIO()
            with redirect_stdout(out):
                rc = check.main()
            self.assertEqual(rc, 1, out.getvalue())
            self.assertIn("--bogus-flag", out.getvalue())
        finally:
            check.SKILL_DIR, check.BINARY = orig

    def test_symlink_in_the_skill_is_red(self) -> None:
        (self.skill / "references" / "link.md").symlink_to(self.ref)
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/link.md: a symlink", out)

    @unittest.skipIf(os.geteuid() == 0, "root reads a mode-000 file anyway")
    def test_unreadable_reference_is_red(self) -> None:
        self.ref.chmod(0)
        self.addCleanup(self.ref.chmod, 0o644)
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: unreadable", out)

    @unittest.skipIf(os.geteuid() == 0, "root lists a mode-000 directory anyway")
    def test_unreadable_subdirectory_is_red_not_skipped(self) -> None:
        refs = self.skill / "references"
        refs.chmod(0)
        self.addCleanup(refs.chmod, 0o755)
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("cannot read directory", out)

    def test_missing_skill_md_is_red(self) -> None:
        (self.skill / "SKILL.md").unlink()
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("no SKILL.md at", out)

    def test_zero_bash_fences_is_red(self) -> None:
        (self.skill / "SKILL.md").write_text(
            "No fences. Read `references/carrier.md`.\n", encoding="utf-8"
        )
        self.ref.write_text("No fences here either.\n", encoding="utf-8")
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("no ```bash fenced blocks found", out)

    def test_inline_backticks_in_prose_do_not_desync_fences(self) -> None:
        # An unanchored fence regex pairs the inline ``` with the real opener,
        # and the bogus flag below then passed at rc 0. `carrier` is documented
        # in SKILL.md too, so the ONLY thing that can turn this red is the flag.
        (self.skill / "SKILL.md").write_text(
            _CORE.replace(
                "brain task get --id N\n", "brain task get --id N\nbrain carrier get --repo R\n"
            ),
            encoding="utf-8",
        )
        self.ref.write_text(
            "Write examples in a ```bash fence, like this:\n\n"
            "```bash\nbrain carrier get --repo R --bogus-flag\n```\n",
            encoding="utf-8",
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: flag '--bogus-flag' not found", out)

    def test_fence_indented_in_a_list_item_is_checked(self) -> None:
        # A 0-3-space indent limit stopped seeing this as a fence (rc 0). The
        # reference still documents `carrier` cleanly, so only the flag can fire.
        self.ref.write_text(
            "```bash\nbrain carrier get --repo R --name N\n```\n\n"
            "1. Do this:\n\n    ```bash\n    brain task get --bogus-indent\n    ```\n",
            encoding="utf-8",
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: flag '--bogus-indent' not found", out)

    def test_unclosed_fence_is_red(self) -> None:
        self.ref.write_text(
            "```bash\nbrain carrier get --repo R --name N\n", encoding="utf-8"
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: line 1: a ```bash fence never closes", out)

    def test_tilde_bash_fence_is_checked(self) -> None:
        self.ref.write_text(
            "~~~bash\nbrain carrier get --repo R --bogus-flag\n~~~\n", encoding="utf-8"
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: flag '--bogus-flag' not found", out)

    def test_brain_anywhere_in_a_console_fence_is_red(self) -> None:
        self.ref.write_text(
            "```bash\nbrain carrier get --repo R --name N\n```\n\n"
            "```console\n$ brain carrier get --bogus-flag\n```\n",
            encoding="utf-8",
        )
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("references/carrier.md: a ```console fence holds", out)

    def test_non_executable_binary_is_red_and_diagnosed(self) -> None:
        self.brain.chmod(0o644)
        rc, out = self._run()
        self.assertEqual(rc, 1, out)
        self.assertIn("cannot run", out)


class TestScanInstrumentsFire(unittest.TestCase):
    """Positive controls: each instrument must go red on its own defect shape,
    and stay green on the correct form, or a zero hit below means nothing."""

    # Concatenated so this file's own text never matches LITERAL_RE.
    T = "time" + "out"

    def test_literal_regex_catches_each_shape(self) -> None:
        for seed in (
            f"x({self.T}=15)",
            f"x({self.T} = 15)",
            f"x({self.T}=(15))",
            f"x({self.T}=" + "float(15))",
            f"x({self.T}=" + "int(15))",
            "p." + "wait(15)",
            "p." + "communicate(30)",
        ):
            self.assertTrue(literal_hits("seed", seed), seed)
        self.assertEqual(literal_hits("ok", f"x({self.T}=HARNESS_WALL_CLOCK_SECONDS)"), [])

    def test_ast_flags_missing_alias_and_literal_bounds(self) -> None:
        sp = "import subprocess\n"
        for seed in (
            sp + "subprocess.run(['x'])\n",
            sp + "subprocess.Popen(['x'])\n",
            sp + "subprocess.check_output(['x'])\n",
            sp + "subprocess.check_call(['x'])\n",
            sp + f"BOUND = 15\nsubprocess.run(['x'], {self.T}=BOUND)\n",
            sp + f"subprocess.run(['x'], {self.T}=" + "float(15))\n",
            sp + f"subprocess.run(['x'], {self.T}=" + "(15))\n",
            # a bare `timeout` Name that is NOT a parameter is a variable
            sp + f"{self.T} = 15\nsubprocess.run(['x'], {self.T}={self.T})\n",
            "from subprocess import run\nrun(['x'])\n",
        ):
            self.assertTrue(spawn_violations("seed", seed), seed)

    def test_ast_accepts_the_shared_bound_and_a_forwarded_parameter(self) -> None:
        sp = "import subprocess\n"
        for seed in (
            sp + f"subprocess.run(['x'], {self.T}=HARNESS_WALL_CLOCK_SECONDS)\n",
            sp + f"def f({self.T}):\n    subprocess.run(['x'], {self.T}={self.T})\n",
        ):
            self.assertEqual(spawn_violations("seed", seed), [], seed)

    def test_scan_is_opt_out_new_script_is_caught_excluded_is_not(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            bad = "import subprocess\nsubprocess.run(['x'])\n"
            (root / "brand-new-script.py").write_text(bad)
            self.assertTrue(scan_dir(root), "an unlisted new script must be scanned")
            (root / "brand-new-script.py").unlink()
            (root / "test-check-hooks.py").write_text(bad)
            self.assertEqual(scan_dir(root), [], "a named exclusion is skipped")

    def test_exclusions_name_real_scripts_with_reasons(self) -> None:
        for name, reason in EXCLUDED_SCRIPTS.items():
            self.assertTrue((SCRIPTS / name).is_file(), f"{name} no longer exists")
            self.assertTrue(reason.strip())


class TestNoUnboundedHarnessSpawn(unittest.TestCase):
    def test_every_script_is_bounded_by_the_shared_constant(self) -> None:
        scanned = [
            p for p in SCRIPTS.glob("*.py") if p.name not in EXCLUDED_SCRIPTS
        ]
        # Range guard: a broken glob must not read as a clean scan.
        self.assertGreater(len(scanned), 10)
        self.assertEqual(scan_dir(SCRIPTS), [])


class TestStashFailFast(unittest.TestCase):
    """After the first TimeoutExpired, later sandbox spawns fail at once
    instead of waiting out another bound each (~31 sandboxes x 120 s)."""

    def test_latch_trips_then_fails_fast(self) -> None:
        stash = _load("test-stash.py", "test_stash_for_latch")
        self.assertFalse(stash._HANG_SEEN)
        stash.HARNESS_WALL_CLOCK_SECONDS = SEEDED_BOUND_SECONDS
        try:
            with self.assertRaises(stash.subprocess.TimeoutExpired):
                stash._run_bounded(["sleep", "30"])
            self.assertTrue(stash._HANG_SEEN)
            started = time.monotonic()
            with self.assertRaises(AssertionError):
                stash._run_bounded(["sleep", "30"])
            self.assertLess(time.monotonic() - started, SEEDED_BOUND_SECONDS)
        finally:
            stash._HANG_SEEN = False


if __name__ == "__main__":
    unittest.main()
