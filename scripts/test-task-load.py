#!/usr/bin/env python3
"""test-task-load — behavioural regression test for the `task-load` hook's
session-start task surfacing (#3311).

⛔ WHY THIS EXISTS AS ITS OWN SCRIPT, AND WHY IT MOVED HERE (#3332). `task-load`
shells out to `brain` and parses its stdout as JSON. brain's DEFAULT output
format flipped from JSON to compact text — first for reads (#3311), then for
writes too (#3331) — and a hook call site missing `--json` doesn't error, it
goes quiet: `json.loads` throws, the hook's own `except Exception: return None`
swallows it, and a session-start task block silently stops appearing. That is a
fail-quiet consumer meeting a format change, the same false-green class
`check-hooks.py`'s module docstring documents for its own smoke test.

This check originally lived INSIDE `scripts/check-hooks.py` (landed with
#3311). Forge put it there because `just ci-plugin`'s recipe list lives in
`justfile`, which a concurrent delivery (#3327) was editing at dispatch time —
the brief's scope fence named `justfile` off-limits, and `check-hooks.py` was
the only mechanism-backed home available without that edit. #3327 landed
and the fence lifted, so this is the promised split: same fixture,
same assertion, its own file — `check-hooks.py`'s declared genre is hostile-
stdin robustness across every hook script, and this is a different genre
entirely (one hook, a real database, a behavioural content assertion), so
leaving it there meant the next hostile-stdin case had to read past an
unrelated ~170-line fixture to find its place.

⭐ THE ASSERTION IS THE POINT, NOT THE EXIT CODE. Exit 0 alone is not evidence:
the hook's own QUERY-FAILED / UNAVAILABLE fallback paths also exit 0 and print
a "nothing loaded" message — exactly the false-green this check rules out by
asserting the seeded task's title is actually present in `additionalContext`.
"""

from __future__ import annotations

import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_bounds import HARNESS_WALL_CLOCK_SECONDS  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parent.parent
PLUGIN_ROOT = REPO_ROOT / "plugin"
TASK_LOAD_HOOK = PLUGIN_ROOT / "hooks" / "task-load"
BRAIN_BIN = PLUGIN_ROOT / "bin" / "brain"

MARKER_TITLE = "CHECK-TASK-LOAD-MARKER-3311"


def run_brain(args: list[str], cwd: Path, home: Path) -> subprocess.CompletedProcess[str]:
    """Run the STAGED `brain` binary with `HOME` redirected to a throwaway
    sandbox and `BRAIN_DB_PATH` unset, so resolution goes through
    `~/.config/puck/brain.toml` exactly the way `task-load`'s own `brain()`
    helper does — a fixture that used `--db`/`BRAIN_DB_PATH` instead would
    validate a resolution path the hook itself never takes.
    """
    env = dict(os.environ)
    env["HOME"] = str(home)
    env.pop("BRAIN_DB_PATH", None)
    return subprocess.run(
        [str(BRAIN_BIN), *args],
        cwd=str(cwd),
        env=env,
        capture_output=True,
        text=True,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )


class TestTaskLoadSurfacesTask(unittest.TestCase):
    """Stands up a real project/repo/task through the STAGED `brain` binary,
    runs the STAGED `task-load` hook against it, and asserts the seeded
    task's title is present in `additionalContext`."""

    def setUp(self) -> None:
        if not BRAIN_BIN.is_file():
            self.skipTest(f"{BRAIN_BIN} is missing — run `just stage-plugin` first")
        if not TASK_LOAD_HOOK.is_file():
            # Not a failure on its own — a future plugin revision could retire
            # this hook entirely. `check-hooks.py`'s wiring loop already
            # catches a hooks.json that still names a missing script.
            self.skipTest(f"{TASK_LOAD_HOOK} does not exist — hook retired?")

        self._tmp = tempfile.TemporaryDirectory(prefix="test-task-load-")
        self.addCleanup(self._tmp.cleanup)
        # `.resolve()` — on macOS `$TMPDIR` sits under `/var`, itself a symlink to
        # `/private/var`. `git rev-parse --path-format=absolute` reports the
        # CANONICAL path, so an unresolved fixture path stored in `repos.path`
        # would never match what `brain project resolve` computes from git —
        # confirmed live against a real sandbox while building #3352 slice 3
        # (the same finding the cutover runbook records for the live registry).
        tmp_path = Path(self._tmp.name).resolve()
        self.home = tmp_path / "home"
        self.project_dir = tmp_path / "project"
        self.home.mkdir()
        self.project_dir.mkdir()

        # #3352 R2 — `task-load` now resolves cwd -> project via `brain project
        # resolve`, which shells out to `git rev-parse` (`cwd_resolve.rs`). The
        # OLD `brain repo list` + Python path-match resolution tolerated a bare
        # directory with no `.git`; this one does not, so the fixture must be a
        # real, committed repo or resolution fails with `NOT_IN_GIT_REPO` before
        # `task-load` ever gets to ask about tasks.
        for args in (
            ["init", "-q", "-b", "main"],
            ["config", "user.email", "test@example.com"],
            ["config", "user.name", "Test"],
            ["config", "commit.gpgsign", "false"],
        ):
            subprocess.run(["git", *args], cwd=self.project_dir, check=True, capture_output=True, timeout=HARNESS_WALL_CLOCK_SECONDS)
        (self.project_dir / "README.md").write_text("test-task-load fixture\n", encoding="utf-8")
        subprocess.run(
            ["git", "add", "-A"], cwd=self.project_dir, check=True, capture_output=True,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        subprocess.run(
            ["git", "commit", "-q", "-m", "seed"],
            cwd=self.project_dir,
            check=True,
            capture_output=True,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )

        # brain resolves its db via `~/.config/puck/brain.toml` — there is no
        # `--db`/`BRAIN_DB_PATH` path in `task-load`'s own `brain()` helper,
        # so the fixture must write the same config file a real session
        # would have, not shortcut around it.
        config_dir = self.home / ".config" / "puck"
        config_dir.mkdir(parents=True)
        db_path = self.home / "puck.db"
        (config_dir / "brain.toml").write_text(
            f'[database]\npath = "{db_path}"\n', encoding="utf-8"
        )

        # `--db` outranks `BRAIN_DB_PATH` and `brain.toml`; `run_brain` also drops the
        # variable and points HOME at the sandbox. `self.home`, the parent, exists.
        init = run_brain(["--db", str(db_path), "init"], cwd=self.project_dir, home=self.home)
        self.assertEqual(
            init.returncode, 0, f"fixture setup: brain init failed: {init.stdout}{init.stderr}"
        )

        proj = run_brain(
            ["--json", "project", "create", "--name", "task-load-check", "--path", str(self.project_dir)],
            cwd=self.project_dir,
            home=self.home,
        )
        self.assertEqual(
            proj.returncode, 0, f"fixture setup: project create failed: {proj.stdout}"
        )
        try:
            project_id = json.loads(proj.stdout)["project_id"]
        except (json.JSONDecodeError, KeyError, TypeError):
            self.fail(f"fixture setup: project create did not return project_id: {proj.stdout!r}")

        repo = run_brain(
            [
                "--json", "repo", "add",
                "--name", "task-load-check-repo",
                "--path", str(self.project_dir),
                "--project", str(project_id),
            ],
            cwd=self.project_dir,
            home=self.home,
        )
        self.assertEqual(repo.returncode, 0, f"fixture setup: repo add failed: {repo.stdout}")

        task = run_brain(
            [
                "--json", "task", "create",
                "--title", MARKER_TITLE,
                "--priority", "urgent",
                "--project-id", str(project_id),
                "--created-by", "test-task-load",
            ],
            cwd=self.project_dir,
            home=self.home,
        )
        self.assertEqual(task.returncode, 0, f"fixture setup: task create failed: {task.stdout}")

    def _run_task_load(self, cwd: Path, path_prefix: Path | None = None) -> str:
        return self._run_task_load_envelope(cwd, path_prefix)["hookSpecificOutput"][
            "additionalContext"
        ]

    def _run_task_load_envelope(
        self, cwd: Path, path_prefix: Path | None = None
    ) -> dict:
        """`path_prefix` is how a git failure is injected without a test-only seam in
        the hook: a directory holding a `git` shim, put first on PATH."""
        env = dict(os.environ)
        env["HOME"] = str(self.home)
        env.pop("BRAIN_DB_PATH", None)
        if path_prefix is not None:
            env["PATH"] = f"{path_prefix}{os.pathsep}{env.get('PATH', '')}"
        try:
            hook_result = subprocess.run(
                [sys.executable, str(TASK_LOAD_HOOK)],
                input=json.dumps({"cwd": str(cwd)}),
                cwd=str(cwd),
                env=env,
                capture_output=True,
                text=True,
                timeout=HARNESS_WALL_CLOCK_SECONDS,
            )
        except subprocess.TimeoutExpired:
            self.fail("task-load hung against the check fixture")

        self.assertEqual(
            hook_result.returncode,
            0,
            f"task-load exited {hook_result.returncode} against the check fixture",
        )

        try:
            payload = json.loads(hook_result.stdout)
            payload["hookSpecificOutput"]["additionalContext"]
            return payload
        except (json.JSONDecodeError, KeyError, TypeError):
            self.fail(f"task-load did not emit the expected envelope: {hook_result.stdout!r}")

    def test_task_load_surfaces_seeded_urgent_task(self) -> None:
        context = self._run_task_load(self.project_dir)
        self.assertIn(
            MARKER_TITLE,
            context,
            "task-load's additionalContext did NOT contain the seeded urgent task's "
            f"title ({MARKER_TITLE!r}) — the session-start task block is missing or "
            "empty. If a `brain()` call site in task-load is missing `--json`, this "
            "is exactly the failure that produces: json.loads throws, the hook's own "
            "`except Exception: return None` swallows it, and the block silently "
            f"stops appearing. additionalContext was: {context!r}",
        )

    def _add_lane_worktree(self, name: str) -> Path:
        worktree_dir = self.project_dir.parent / name
        subprocess.run(
            ["git", "worktree", "add", str(worktree_dir), "-b", f"branch-{name}"],
            cwd=self.project_dir,
            check=True,
            capture_output=True,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.addCleanup(
            lambda: subprocess.run(
                ["git", "worktree", "remove", "--force", str(worktree_dir)],
                cwd=self.project_dir,
                capture_output=True,
                timeout=HARNESS_WALL_CLOCK_SECONDS,
            )
        )
        return worktree_dir

    def test_lane_worktree_gets_pointer_and_no_task_rows(self) -> None:
        """#4132, Peter 2026-10-20 "do option 1 now regardless". Supersedes the
        #3352 R2 assertion that a linked worktree receives the SAME list as the
        primary checkout: that is the defect — a lane was handed every other lane's
        tasks as its own. #3352 R2's other half (a worktree still RESOLVES to the
        project) is kept: the pointer names the project and its id, which only a
        successful resolve can produce."""
        lane_dir = self._add_lane_worktree("router")

        envelope = self._run_task_load_envelope(lane_dir)
        context = envelope["hookSpecificOutput"]["additionalContext"]
        self.assertNotIn(MARKER_TITLE, context)
        self.assertNotIn("BEGIN TASK TITLES", context)
        self.assertNotIn("IN PROGRESS", context)
        self.assertIn("lane worktree `router`", context)
        self.assertIn("task-load-check", context)
        for text in (context, envelope["systemMessage"]):
            self.assertRegex(
                text, r"`brain task list --project-id \d+ --status in_progress`"
            )
            self.assertRegex(
                text,
                r"`brain task list --project-id \d+ --status open --priority urgent`",
            )
        self.assertIn("project's tasks", context)
        self.assertNotIn("repository's task", context)
        self.assertIn("router", envelope["systemMessage"])
        self.assertNotIn(MARKER_TITLE, envelope["systemMessage"])

    def test_main_checkout_still_gets_full_list_and_no_lane_text(self) -> None:
        self._add_lane_worktree("router")  # a lane existing must not change main

        context = self._run_task_load(self.project_dir)
        self.assertIn(MARKER_TITLE, context)
        self.assertNotIn("lane", context)

    def test_main_checkout_subdirectory_is_not_a_lane(self) -> None:
        sub = self.project_dir / "nested" / "dir"
        sub.mkdir(parents=True)

        context = self._run_task_load(sub)
        self.assertIn(MARKER_TITLE, context)
        self.assertNotIn("lane", context)

    def test_separate_git_dir_main_checkout_is_not_a_lane(self) -> None:
        """A `--separate-git-dir` main checkout keeps its git dir outside the work
        tree. Detection must still call it the main checkout (full list). Its lane
        is not covered: `brain project resolve` does not resolve a linked worktree
        of a separate-git-dir repo to the project (a brain limitation, recorded on
        task #4134, activity 7842), so the hook never reaches detection there."""
        tmp = Path(self._tmp.name).resolve()
        sep_main = tmp / "sep-main"
        sep_git = tmp / "sep-gitdir"
        sep_main.mkdir()
        for args in (
            ["init", "-q", "-b", "main", "--separate-git-dir", str(sep_git)],
            ["config", "user.email", "test@example.com"],
            ["config", "user.name", "Test"],
            ["config", "commit.gpgsign", "false"],
        ):
            subprocess.run(["git", *args], cwd=sep_main, check=True, capture_output=True, timeout=HARNESS_WALL_CLOCK_SECONDS)
        (sep_main / "README.md").write_text("sep\n", encoding="utf-8")
        for args in (["add", "-A"], ["commit", "-q", "-m", "seed"]):
            subprocess.run(["git", *args], cwd=sep_main, check=True, capture_output=True, timeout=HARNESS_WALL_CLOCK_SECONDS)

        pid = json.loads(
            run_brain(
                ["--json", "project", "create", "--name", "sep-proj", "--path", str(sep_main)],
                cwd=sep_main, home=self.home,
            ).stdout
        )["project_id"]
        added = run_brain(
            ["--json", "repo", "add", "--name", "sep-repo", "--path", str(sep_main), "--project", str(pid)],
            cwd=sep_main, home=self.home,
        )
        self.assertEqual(added.returncode, 0, added.stdout)
        created = run_brain(
            ["--json", "task", "create", "--title", "SEP-MARKER-4132", "--priority", "urgent",
             "--project-id", str(pid), "--created-by", "test-task-load"],
            cwd=sep_main, home=self.home,
        )
        self.assertEqual(created.returncode, 0, created.stdout)

        context = self._run_task_load(sep_main)
        self.assertIn("SEP-MARKER-4132", context)
        self.assertNotIn("lane", context)

    def test_lane_detection_failure_shows_full_list_and_says_so(self) -> None:
        """Fail-safe direction: detection errors degrade to the normal list PLUS a
        visible line, never to nothing and never to a silent full list. The failure
        is injected by a `git` shim that fails `git rev-parse ... --git-common-dir`
        — but ONLY when its parent process is not `brain`. `brain project resolve`
        issues the byte-identical rev-parse (`cwd_resolve.rs`), so the arguments
        cannot tell the two callers apart; the parent's name can. Resolution
        therefore still succeeds and only the hook's own detection call breaks."""
        lane_dir = self._add_lane_worktree("router")
        real_git = shutil.which("git")
        self.assertIsNotNone(real_git)
        shim_dir = Path(self._tmp.name) / "shim"
        shim_dir.mkdir()
        shim = shim_dir / "git"
        shim.write_text(
            "#!/bin/sh\n"
            'case "$(ps -o comm= -p $PPID)" in *brain) exec "' + str(real_git) + '" "$@";; esac\n'
            'for a in "$@"; do [ "$a" = --git-common-dir ] && exit 1; done\n'
            f'exec "{real_git}" "$@"\n',
            encoding="utf-8",
        )
        shim.chmod(0o755)

        for cwd in (lane_dir, self.project_dir):
            envelope = self._run_task_load_envelope(cwd, path_prefix=shim_dir)
            context = envelope["hookSpecificOutput"]["additionalContext"]
            self.assertIn(MARKER_TITLE, context)
            self.assertIn("lane detection FAILED", context)
            self.assertIn("lane detection FAILED", envelope["systemMessage"])


# ─── T14 (#4814): `task-load` through the shared gate ────────────────────────
#
# Spec: docs/specs/2026-11-19-puck-config.md R-11 (criteria 1 to 4), R-17
# (criterion 3), R-18 (criteria 1 and 2), R-19 (criterion 6). ⛔ NO TEST HERE
# TOUCHES THE REAL HOME, TMPDIR OR BRAIN: each builds a copied plugin tree with a
# fixture HOME and TMPDIR, and runs only stand-ins or the built `puck` under that
# HOME. The tree helper mirrors `scripts/test-stash.py`'s `PluginTree` rather than
# importing it. The dashed name is importable by path (importlib), but importing that
# module has import-time side effects (it puts the staged plugin's `scripts/` on
# `sys.path` and imports `hook_gate` and `stash_format` from it), so a copy is the
# cheaper of the two; a third user would be the day to extract it. ⚠ THE COPIES HAVE
# ALREADY DRIFTED, on purpose or not: `tree_files` here skips `.git` and the one in
# `test-stash.py` does not, and `STASHES` here has 3 members where `VALID_STASHES`
# there has 5.

R9_REASON_IDS = (
    "no-usable-home",
    "brain-config-absent",
    "brain-config-unreadable",
    "brain-config-unparseable",
    "database-path-missing",
    "database-path-relative",
    "database-not-found",
    "database-path-unreadable",
    "database-not-a-file",
)
FAILED_READ_KINDS = ("puck-absent", "puck-exit", "puck-timeout", "puck-output-invalid")
THRESHOLD_3 = {"state": "threshold", "stops": 3}
STASHES = (
    {"state": "off"},
    THRESHOLD_3,
    {"state": "error", "message": "stash_stops: expected an integer, found a string"},
)
OK_BRAIN = {"set_up": True}
PROJECT_RESOLVED = json.dumps({"project_id": 1, "project": "gate-fixture"})
TASK_TITLE = "T14-ceiling-fixture-task"
TASK_LIST = json.dumps([{"id": 41, "title": TASK_TITLE, "priority": "urgent", "status": "open"}])

# A Python stand-in, not a shell script: a shell stand-in that sleeps leaves a
# `sleep` grandchild holding the pipe open after the timeout kill.
_STANDIN = """#!{python}
import json, sys, time
from pathlib import Path

me = Path(__file__).resolve()
cfg = json.loads((me.parent / (me.name + ".cfg.json")).read_text())
line = " ".join(sys.argv[1:])
with open(me.parent / "calls.log", "a", encoding="utf-8") as log:
    log.write(me.name + " " + line + "\\n")
rule = cfg["default"]
for prefix, candidate in cfg.get("rules", {{}}).items():
    if line.startswith(prefix):
        rule = candidate
time.sleep(rule.get("sleep", 0))
sys.stdout.write(rule.get("stdout", ""))
sys.stderr.write(rule.get("stderr", ""))
sys.exit(rule.get("exit", 0))
"""


def timing(elapsed: float) -> str:
    """For every wall-clock assertion's message: a timing red is triaged from the gate
    log alone by the elapsed time and the load it ran under."""
    return f"elapsed {elapsed:.3f} s, load average {os.getloadavg()}"


class GateTree:
    """A copy of the staged plugin's `hooks/` and `scripts/` with its own `bin/`, so
    the shared module's locator (R-15: from its own `__file__`) resolves to stand-ins
    this test controls. The real `puck` is copied in on request."""

    def __init__(self, case: unittest.TestCase, *, puck: str = "standin"):
        tmp = tempfile.TemporaryDirectory(prefix="task-load-gate-")
        case.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.plugin = self.root / "plugin"
        self.home = self.root / "home"
        self.tmpdir = self.root / "tmp"
        self.cwd = self.root / "cwd"
        for d in (self.home, self.tmpdir, self.cwd):
            d.mkdir()
        subprocess.run(
            ["git", "init", "-q", str(self.cwd)], check=True, capture_output=True,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        shutil.copytree(PLUGIN_ROOT / "hooks", self.plugin / "hooks")
        shutil.copytree(
            PLUGIN_ROOT / "scripts", self.plugin / "scripts",
            ignore=shutil.ignore_patterns("__pycache__"),
        )
        self.bin = self.plugin / "bin"
        self.bin.mkdir()
        if puck == "standin":
            self.write_standin("puck", default={"stdout": ""})
        elif puck == "real":
            real = PLUGIN_ROOT / "bin" / "puck"
            if not real.is_file():
                case.fail(f"{real} is missing: stage the plugin first (`just stage-plugin`)")
            shutil.copy2(real, self.bin / "puck")
        elif puck != "absent":
            raise ValueError(puck)
        self.write_standin(
            "brain",
            default={"stdout": "[]"},
            rules={"--json project resolve": {"stdout": PROJECT_RESOLVED}},
        )

    def write_standin(self, name: str, *, default: dict, rules: dict | None = None) -> None:
        path = self.bin / name
        path.write_text(_STANDIN.format(python=sys.executable), encoding="utf-8")
        path.chmod(0o755)
        self.configure(name, default=default, rules=rules)

    def write_timed_standin(
        self, name: str, *, stdout: str = "", sleep: float = 0.0,
        rules: tuple[tuple[str, float, str], ...] = (),
    ) -> None:
        """A `/bin/sh` stand-in for a TIMED call: it logs, prints, then `exec`s `sleep`, so
        the delay is the only thing that takes time and no grandchild holds the pipe open
        after a timeout kill. `$$` is then the pid of the `sleep` itself, which `pids.log`
        records ("pid name argv") so a test can assert the process is gone once the hook
        exits. `rules` are (argv prefix, delay, stdout), checked before the default. Same
        shape as `PluginTree.write_timed_standin` in `test-stash.py`."""

        def arm(delay: float, text: str) -> str:
            return f"printf '%s' {shlex.quote(text)}; exec sleep {delay!r}"

        lines = [
            "#!/bin/sh",
            f'echo "{name} $*" >> "${{0%/*}}/calls.log"',
            f'echo "$$ {name} $*" >> "${{0%/*}}/pids.log"',
            'case "$*" in',
        ]
        lines += [f"  {shlex.quote(prefix)}*) {arm(delay, text)};;" for prefix, delay, text in rules]
        lines += [f"  *) {arm(sleep, stdout)};;", "esac", ""]
        path = self.bin / name
        path.write_text("\n".join(lines), encoding="utf-8")
        path.chmod(0o755)

    def write_hanging_git(self) -> Path:
        """A directory holding a `git` that logs its pid and `exec`s `sleep 30`, to put
        first on the hook's PATH. Returns the directory."""
        shim_dir = self.root / "shim"
        shim_dir.mkdir()
        shim = shim_dir / "git"
        shim.write_text(
            f'#!/bin/sh\necho "$$ git $*" >> {shlex.quote(str(self.bin / "pids.log"))}\nexec sleep 30\n',
            encoding="utf-8",
        )
        shim.chmod(0o755)
        return shim_dir

    def pids(self, name: str, argv_prefix: str = "") -> list[int]:
        """Pids of the timed stand-in's runs whose argv starts with `argv_prefix`."""
        log = self.bin / "pids.log"
        if not log.exists():
            return []
        found = []
        for line in log.read_text(encoding="utf-8").splitlines():
            pid, who, argv = (line.split(" ", 2) + ["", ""])[:3]
            if who == name and argv.startswith(argv_prefix):
                found.append(int(pid))
        return found

    def configure(self, name: str, *, default: dict, rules: dict | None = None) -> None:
        (self.bin / f"{name}.cfg.json").write_text(
            json.dumps({"default": default, "rules": rules or {}}), encoding="utf-8"
        )

    def puck_prints(self, stash: dict, brain: dict, **extra) -> None:
        self.configure(
            "puck", default={"stdout": json.dumps({"stash": stash, "brain": brain}), **extra}
        )

    def calls(self, name: str) -> list[str]:
        log = self.bin / "calls.log"
        if not log.exists():
            return []
        lines = log.read_text(encoding="utf-8").splitlines()
        return [ln for ln in lines if ln.split(" ", 1)[0] == name]

    def env(self) -> dict:
        # Not inherited: an ambient HOME, TMPDIR or BRAIN_DB_PATH would change what
        # the hook sees. PATH holds no `puck` or `brain` (R-15), only `git`.
        return {"HOME": str(self.home), "TMPDIR": str(self.tmpdir), "PATH": "/usr/bin:/bin"}

    def run_hook(self, path_prefix: Path | None = None):
        env = self.env()
        if path_prefix is not None:
            env["PATH"] = f"{path_prefix}{os.pathsep}{env['PATH']}"
        return subprocess.run(
            [sys.executable, str(self.plugin / "hooks" / "task-load")],
            input=json.dumps({"hook_event_name": "SessionStart", "cwd": str(self.cwd)}),
            capture_output=True,
            text=True,
            cwd=str(self.cwd),
            env=env,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )

    def write_ds1(self, text: str) -> None:
        config = self.home / ".config" / "puck"
        config.mkdir(parents=True, exist_ok=True)
        (config / "home.toml").write_text(text, encoding="utf-8")

    def write_ds2(self, *, database: Path | None, create: bool = True) -> Path:
        config = self.home / ".config" / "puck"
        config.mkdir(parents=True, exist_ok=True)
        database = database or self.home / "brain.db"
        if create:
            database.write_bytes(b"")
        (config / "brain.toml").write_text(f'[database]\npath = "{database}"\n', encoding="utf-8")
        return database


def tree_files(*roots: Path) -> dict[str, tuple[int, int]]:
    """Every file under `roots` with its size and mtime: a before/after for "no file
    was created or changed". Skips `.git`, which `git` itself rewrites when asked."""
    seen: dict[str, tuple[int, int]] = {}
    for root in roots:
        for path in root.rglob("*"):
            if path.is_file() and ".git" not in path.relative_to(root).parts:
                info = path.stat()
                seen[str(path)] = (info.st_size, info.st_mtime_ns)
    return seen


class TestTaskLoadThroughGate(unittest.TestCase):
    """R-11 criteria 1 to 4, R-17 criterion 3, R-18 criteria 1 and 2 and R-19
    criterion 6, for `task-load`."""

    def _tree(self, stash: dict = THRESHOLD_3, brain: dict = OK_BRAIN) -> GateTree:
        tree = GateTree(self)
        tree.puck_prints(stash, brain)
        return tree

    @staticmethod
    def _context(result) -> str:
        return json.loads(result.stdout)["hookSpecificOutput"]["additionalContext"]

    # R-11 criterion 3 ────────────────────────────────────────────────────────

    def test_each_failed_read_gives_exactly_its_kind_and_runs_no_brain(self):
        for kind in FAILED_READ_KINDS:
            with self.subTest(kind=kind):
                tree = GateTree(self, puck="absent" if kind == "puck-absent" else "standin")
                ds1 = tree.home / ".config" / "puck" / "home.toml"
                if kind == "puck-exit":
                    tree.configure(
                        "puck",
                        default={
                            "exit": 1,
                            "stderr": f"home-config-invalid: {ds1}:3 stash_stops expected an integer\n",
                        },
                    )
                elif kind == "puck-timeout":
                    tree.configure("puck", default={"sleep": 30})
                elif kind == "puck-output-invalid":
                    tree.configure("puck", default={"stdout": "{}"})
                result = tree.run_hook()
                self.assertEqual(result.returncode, 0)
                out = json.loads(result.stdout)
                self.assertEqual(out["hookSpecificOutput"]["hookEventName"], "SessionStart")
                self.assertEqual(out["hookSpecificOutput"]["additionalContext"], f"verdict-unread: {kind}")
                self.assertIsInstance(out.get("systemMessage"), str, "the cause goes to the person")
                self.assertTrue(out["systemMessage"].strip())
                self.assertEqual(set(out), {"hookSpecificOutput", "systemMessage"})
                self.assertEqual(tree.calls("brain"), [])
                if kind == "puck-exit":
                    self.assertIn(str(ds1), out["systemMessage"], "the control: the cause reaches the person")

    # R-18 criterion 1 ────────────────────────────────────────────────────────

    def test_a_brain_member_outside_the_contract_runs_no_brain(self):
        cases = {
            "empty object": None,
            "set_up a string": {"set_up": "yes"},
            "set_up an integer": {"set_up": 1},
        }
        for label, brain in cases.items():
            with self.subTest(label):
                tree = self._tree()
                if brain is None:
                    tree.configure("puck", default={"stdout": "{}"})
                else:
                    tree.puck_prints(THRESHOLD_3, brain)
                result = tree.run_hook()
                self.assertEqual(result.returncode, 0)
                self.assertEqual(self._context(result), "verdict-unread: puck-output-invalid")
                self.assertEqual(tree.calls("brain"), [])

    def test_set_up_true_reaches_brain(self):
        tree = self._tree()
        tree.run_hook()
        self.assertTrue(tree.calls("brain"), "the positive control for the two tests above")

    # R-19 criterion 6, R-11 criterion 1 ──────────────────────────────────────

    def test_not_set_up_refuses_silently_for_every_reason(self):
        for reason in R9_REASON_IDS:
            with self.subTest(reason=reason):
                tree = self._tree(brain={"set_up": False, "reason": reason})
                before = tree_files(tree.home, tree.tmpdir, tree.cwd)
                result = tree.run_hook()
                self.assertEqual((result.returncode, result.stdout, result.stderr), (0, "", ""))
                self.assertEqual(tree.calls("brain"), [])
                self.assertEqual(tree_files(tree.home, tree.tmpdir, tree.cwd), before)

    def test_the_stash_state_changes_nothing(self):
        # R-11: "The load hooks do not use the stash state."
        for stash in STASHES:
            with self.subTest(stash=stash):
                tree = self._tree(stash=stash)
                result = tree.run_hook()
                self.assertEqual(result.returncode, 0)
                self.assertTrue(tree.calls("brain"))
                self.assertNotIn("verdict-unread", result.stdout)

    # R-11 criteria 1, 2 and 4, against the built `puck` ──────────────────────

    def test_ds2_naming_a_missing_database_runs_no_brain_and_creates_no_file(self):
        tree = GateTree(self, puck="real")
        missing = tree.home / "absent.db"
        tree.write_ds2(database=missing, create=False)
        result = tree.run_hook()
        self.assertEqual((result.returncode, result.stdout), (0, ""))
        self.assertEqual(tree.calls("brain"), [])
        self.assertFalse(missing.exists())

    def test_ds2_naming_an_existing_database_reaches_brain_and_prints_no_refusal(self):
        tree = GateTree(self, puck="real")
        tree.write_ds2(database=None)
        result = tree.run_hook()
        self.assertEqual(result.returncode, 0)
        self.assertTrue(tree.calls("brain"), "the control for the test above")
        self.assertNotIn("brain-not-set-up", result.stdout)

    def test_ds1_off_switch_and_path_stay_out_of_model_text(self):
        tree = GateTree(self, puck="real")
        tree.write_ds2(database=None)
        tree.write_ds1('resume_guard_disable = "yes"\n')
        result = tree.run_hook()
        self.assertEqual(result.returncode, 0)
        self.assertTrue(result.stdout.strip(), "the control: the hook printed something to check")
        out = json.loads(result.stdout)
        out.pop("systemMessage", None)
        model_text = json.dumps(out)
        self.assertNotIn("resume_guard_disable", model_text)
        self.assertNotIn(str(tree.home), model_text)

    # R-17 criterion 3 ────────────────────────────────────────────────────────

    def test_longest_path_exits_zero_between_eight_point_four_and_nine_seconds_with_its_failure_note(self):
        # R-17 c3: `puck` 1.6 s, `brain project resolve` 4.6 s, `git` at once, the first
        # `fetch_urgent` query (`brain task list`) sleeps 30 s. Control: ceilings alone would
        # take 1.6 + 4.6 + 5 = 11.2 s, so only the deadline holds the hook under 9.0; it ends
        # the 30 s call no sooner than 8.5 s after the hook starts, which the lower bound proves.
        tree = self._tree()
        tree.write_timed_standin(
            "puck", sleep=1.6, stdout=json.dumps({"stash": THRESHOLD_3, "brain": OK_BRAIN})
        )
        tree.write_timed_standin(
            "brain",
            stdout="[]",
            rules=(
                ("--json project resolve", 4.6, PROJECT_RESOLVED),
                ("--json task list", 30.0, "[]"),
            ),
        )
        started = time.monotonic()
        result = tree.run_hook()
        elapsed = time.monotonic() - started
        self.assertEqual(result.returncode, 0)
        self.assertIn("QUERY FAILED", self._context(result))
        self.assertLess(elapsed, 9.0, f"{timing(elapsed)}; ceilings alone would take 11.2 s")
        self.assertGreaterEqual(elapsed, 8.4, f"{timing(elapsed)}: the 30 s call was cut early")
        self._assert_entered_and_gone(tree, "brain", "--json task list", 1)

    def test_a_hanging_git_is_bounded_by_the_time_left_too(self):
        # R-17 c3's longest path with the 30 s call moved to `git`: `puck` 1.6 s, `brain
        # project resolve` 4.6 s, then `git` hangs. `git`'s own ceiling is also 5 s, so
        # ceilings alone would end the run at 1.6 + 4.6 + 5 = 11.2 s; the time left (2.3 s)
        # ends it at 8.5 s, where no query is made and the failure note is printed.
        tree = self._tree()
        tree.write_timed_standin(
            "puck", sleep=1.6, stdout=json.dumps({"stash": THRESHOLD_3, "brain": OK_BRAIN})
        )
        tree.write_timed_standin(
            "brain", stdout="[]", rules=(("--json project resolve", 4.6, PROJECT_RESOLVED),)
        )
        shim_dir = tree.write_hanging_git()
        started = time.monotonic()
        result = tree.run_hook(path_prefix=shim_dir)
        elapsed = time.monotonic() - started
        self.assertEqual(result.returncode, 0)
        self.assertIn("QUERY FAILED", self._context(result))
        self.assertLess(elapsed, 9.0, f"{timing(elapsed)}; the git ceiling alone would take 11.2 s")
        self.assertGreaterEqual(elapsed, 8.4, f"{timing(elapsed)}: the 30 s call was cut early")
        self._assert_entered_and_gone(tree, "git", "", 1)

    # R-17's ceilings, hang-with-time-left ────────────────────────────────────
    #
    # Test-level coverage of the R-17 ceiling SHALL for the load hooks: the spec has no
    # criterion that a call is cut at its OWN ceiling when more time is left (task #4994
    # tracks that gap), and `DEADLINE.timeout(99)` survives every test above, because
    # `min(99, left)` is the time left. Each test hangs ONE call in an otherwise instant
    # run, so the time left (8.5 s) exceeds the ceiling (5 s).

    def _instant_tree(self, *, resolve: float = 0.0, task_list: float = 0.0) -> GateTree:
        tree = self._tree()
        tree.write_timed_standin(
            "puck", sleep=0.0, stdout=json.dumps({"stash": THRESHOLD_3, "brain": OK_BRAIN})
        )
        tree.write_timed_standin(
            "brain",
            stdout="[]",
            rules=(
                ("--json project resolve", resolve, PROJECT_RESOLVED),
                ("--json task list", task_list, TASK_LIST),
            ),
        )
        return tree

    def _assert_entered_and_gone(self, tree: GateTree, name: str, argv_prefix: str, count: int) -> None:
        """The hung call was entered `count` times, and none of its processes is left."""
        pids = tree.pids(name, argv_prefix)
        self.assertEqual(len(pids), count, f"{name} {argv_prefix!r} entered {count} times: {pids}")
        for pid in pids:
            with self.assertRaises(ProcessLookupError):
                os.kill(pid, 0)

    def test_a_brain_project_resolve_that_hangs_is_cut_at_five_seconds(self):
        tree = self._instant_tree(resolve=30.0)
        started = time.monotonic()
        result = tree.run_hook()
        elapsed = time.monotonic() - started
        self.assertEqual(result.returncode, 0)
        self.assertIn("REGISTRY UNREADABLE", self._context(result))
        self.assertGreaterEqual(elapsed, 5.0, timing(elapsed))
        self.assertLess(elapsed, 5.9, timing(elapsed))
        self._assert_entered_and_gone(tree, "brain", "--json project resolve", 1)

    def test_a_git_that_hangs_is_cut_at_five_seconds_and_the_tasks_still_load(self):
        # The order is `puck`, `project resolve`, `git`, then the two queries, so a hung
        # `git` costs its 5 s ceiling and leaves 3.5 s: the queries answer at once.
        tree = self._instant_tree()
        shim_dir = tree.write_hanging_git()
        started = time.monotonic()
        result = tree.run_hook(path_prefix=shim_dir)
        elapsed = time.monotonic() - started
        self.assertEqual(result.returncode, 0)
        context = self._context(result)
        self.assertIn("lane detection FAILED", context)
        self.assertIn(TASK_TITLE, context)
        self.assertGreaterEqual(elapsed, 5.0, timing(elapsed))
        self.assertLess(elapsed, 5.9, timing(elapsed))
        self._assert_entered_and_gone(tree, "git", "", 1)

    def test_a_brain_task_list_that_hangs_is_cut_at_five_seconds_then_retried(self):
        # Every `task list` hangs. The first is cut at its 5 s ceiling, the retry gets the
        # 3.5 s left, and the second query gets none (no call): two entries, 8.5 s. A first
        # call given the time left instead would run to 8.5 s and leave no retry: one entry.
        tree = self._instant_tree(task_list=30.0)
        started = time.monotonic()
        result = tree.run_hook()
        elapsed = time.monotonic() - started
        self.assertEqual(result.returncode, 0)
        self.assertIn("QUERY FAILED", self._context(result))
        self.assertGreaterEqual(elapsed, 8.4, timing(elapsed))
        self.assertLess(elapsed, 9.0, timing(elapsed))
        self._assert_entered_and_gone(tree, "brain", "--json task list", 2)

    # R-18 criterion 2, the Python half ───────────────────────────────────────

    def test_exactly_one_line_in_plugin_public_names_the_brain_locator(self):
        pattern = '"bin" / "brain"'
        control = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "grep", "-n", "-F", '"bin" / "puck"', "--", "plugin-public"],
            capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertEqual(control.returncode, 0, "control: git grep must find a known locator line")
        found = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "grep", "-n", "-F", pattern, "--", "plugin-public"],
            capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        lines = found.stdout.splitlines()
        self.assertEqual(len(lines), 1, found.stdout)
        self.assertTrue(lines[0].startswith("plugin-public/scripts/hook_gate.py:"), lines[0])


if __name__ == "__main__":
    unittest.main(verbosity=2)
