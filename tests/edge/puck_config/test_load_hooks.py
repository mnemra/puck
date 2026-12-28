# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for the real `stash-load` and `task-load` SessionStart hooks over the built
`puck` (#4814, plan T15, delivery `load-hooks-gate`).

Areas EA-10 and EA-11 of the puck config test plan (not in this repository) (rows EA-10.1 to
EA-10.3 and EA-11.1 to EA-11.3), derived from docs/specs/2026-11-19-puck-config.md (R-11,
R-19). Each way in once: each hook set up, not set up, and with `puck` absent. The other
verdict-unread kinds (puck-exit, puck-timeout, puck-output-invalid, EA-10.4) and the
PATH/CLAUDE_PLUGIN_ROOT stand-in check (EA-10.5) are not T15's acceptance and are not here.

Black-box: each hook is spawned as a process, fed a SessionStart payload on stdin; only
stdout, exit code, the `brain` stand-in's log and files under HOME/TMPDIR/cwd are read.
Nothing is imported from the hooks or from puck.

Source read, and why: plugin-public/hooks/stash-load and task-load were read ONLY for
(a) the plugin-tree layout the hook's locator needs (hooks/, scripts/, bin/puck, bin/brain,
the same layout as test_stash_trigger.py) and (b) which payload fields they require
(`cwd` non-empty string; `session_id`, `source`). The `brain` stand-in answers every call
with `{}` and logs argv; the spec does not spell the stand-in's wire shape (spec gap G-B3,
reported). No expectation below comes from the hooks' code: each is a spec sentence.

Run:
  cargo build -p puck
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_load_hooks.py
The plugin tree is copied from this repository's plugin-public/ (override: PUCK_EDGE_PLUGIN_SRC).
"""

import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
SRC_VAR = "PUCK_EDGE_PLUGIN_SRC"
BOUND = 20  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""
SRC = ""


def setUpModule():
    global BIN, SRC
    for var in GENERATED_EXPECTATION_VARS:
        if os.environ.get(var):
            raise RuntimeError(f"{var} is set: generated expectations are refused")
    path = os.environ.get(BIN_VAR, "")
    if not path:
        raise RuntimeError(f"{BIN_VAR} is unset: point it at the built puck binary")
    if not os.path.isfile(path) or not os.access(path, os.X_OK):
        raise RuntimeError(f"{BIN_VAR}={path!r} is not an executable file: the puck binary is missing")
    BIN = os.path.realpath(path)
    probe = subprocess.run([BIN, "--help"], capture_output=True, timeout=BOUND)
    if probe.returncode != 0:
        raise RuntimeError(f"{BIN_VAR}={BIN!r}: `puck --help` exited {probe.returncode}")
    here = os.path.dirname(os.path.abspath(__file__))
    SRC = os.path.realpath(os.environ.get(SRC_VAR) or os.path.join(here, "..", "..", "..", "plugin-public"))
    for hook in ("stash-load", "task-load"):
        if not os.path.isfile(os.path.join(SRC, "hooks", hook)):
            raise RuntimeError(f"{SRC_VAR}: no hooks/{hook} under {SRC!r}: the hook is missing")


STANDIN = """#!/bin/sh
# `brain` stand-in: logs every call's argv, one line per call, answers an empty object.
printf '%s\\n' "$*" >> '{log}'
printf '{{}}\\n'
exit 0
"""


class Sandbox:
    """Fresh HOME, TMPDIR, git project cwd, `brain` stand-in and a copied plugin tree under
    one realpath'd temp root (hooks/, scripts/, bin/puck, bin/brain, as `stage-plugin` makes)."""

    def __init__(self, test, with_puck=True):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.tmp = os.path.join(self.root, "tmp")
        self.cwd = os.path.join(self.root, "project")
        self.plugin = os.path.join(self.root, "plugin")
        self.brain_log = os.path.join(self.root, "brain.log")
        for d in (self.home, self.tmp, self.cwd, self.plugin):
            os.mkdir(d)
        os.makedirs(os.path.join(self.plugin, "bin"))
        for sub in ("hooks", "scripts"):
            shutil.copytree(
                os.path.join(SRC, sub), os.path.join(self.plugin, sub),
                ignore=shutil.ignore_patterns("__pycache__"),
            )
        if with_puck:
            shutil.copy(BIN, os.path.join(self.plugin, "bin", "puck"))
        brain = os.path.join(self.plugin, "bin", "brain")
        with open(brain, "w", encoding="utf-8") as f:
            f.write(STANDIN.format(log=self.brain_log))
        os.chmod(brain, os.stat(brain).st_mode | stat.S_IXUSR)
        open(self.brain_log, "w").close()
        subprocess.run(["git", "init", "-q", self.cwd], check=True, capture_output=True,
                       env={"HOME": self.home, "PATH": "/usr/bin:/bin"})
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")
        self.session = "edge-session-" + os.path.basename(self.root)

    def set_up_brain(self):
        """DS-2 naming an existing database file."""
        db = os.path.join(self.root, "brain.db")
        open(db, "w").close()
        os.makedirs(os.path.dirname(self.ds2), exist_ok=True)
        with open(self.ds2, "w", encoding="utf-8") as f:
            f.write(f'[database]\npath = "{db}"\n')

    def hook(self, name):
        payload = {"hook_event_name": "SessionStart", "source": "startup",
                   "session_id": self.session, "cwd": self.cwd}
        env = {"HOME": self.home, "TMPDIR": self.tmp, "PATH": "/usr/bin:/bin"}
        return subprocess.run(
            [sys.executable, os.path.join(self.plugin, "hooks", name)],
            input=json.dumps(payload), env=env, cwd=self.cwd,
            capture_output=True, text=True, timeout=BOUND,
        )

    def brain_calls(self):
        with open(self.brain_log, encoding="utf-8") as f:
            return f.read()

    def files_under_home_tmp_cwd(self):
        """Every file under HOME, TMPDIR and the project cwd, except .git contents."""
        found = []
        for base in (self.home, self.tmp, self.cwd):
            for dirpath, dirnames, filenames in os.walk(base):
                dirnames[:] = [d for d in dirnames if d != ".git"]
                for n in filenames:
                    found.append(os.path.join(dirpath, n))
        return sorted(found)


class LoadHookTests:
    HOOK = ""

    def _set_up_reaches_brain(self):
        # Given DS-2 naming an existing database and a `brain` stand-in beside `puck`
        sb = Sandbox(self)
        sb.set_up_brain()
        # When the hook runs on SessionStart
        r = sb.hook(self.HOOK)
        # Then it exits 0, the stand-in logged at least one call, and no verdict-unread
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotEqual(sb.brain_calls(), "", f"{self.HOOK} never reached brain when set up")
        self.assertNotIn("verdict-unread", r.stdout)
        self.assertNotIn("brain-not-set-up", r.stdout)

    def _not_set_up_is_silent(self):
        # Given no DS-2 (control first: the same tree with DS-2 reaches brain)
        control = Sandbox(self)
        control.set_up_brain()
        control.hook(self.HOOK)
        self.assertNotEqual(control.brain_calls(), "", "control: set-up fixture did not reach brain")
        sb = Sandbox(self)
        before = sb.files_under_home_tmp_cwd()
        # When the hook runs
        r = sb.hook(self.HOOK)
        # Then exit 0, empty stdout, empty brain log, no file created under HOME/TMPDIR/cwd
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertEqual(sb.brain_calls(), "")
        self.assertEqual(sb.files_under_home_tmp_cwd(), before)
        self.assertFalse(os.path.exists(sb.ds2))

    def _puck_absent_is_unread(self):
        # Given `puck` absent from the copy's bin/ (and DS-2 set, so only puck's absence matters)
        sb = Sandbox(self, with_puck=False)
        sb.set_up_brain()
        self.assertFalse(os.path.exists(os.path.join(sb.plugin, "bin", "puck")))
        # When the hook runs
        r = sb.hook(self.HOOK)
        # Then exit 0, additionalContext equals exactly `verdict-unread: puck-absent`, no brain call
        self.assertEqual(r.returncode, 0, r.stderr)
        out = json.loads(r.stdout)
        self.assertEqual(out["hookSpecificOutput"]["additionalContext"], "verdict-unread: puck-absent")
        self.assertEqual(sb.brain_calls(), "")


class StashLoadTests(LoadHookTests, unittest.TestCase):
    HOOK = "stash-load"

    def test_r11_stash_load_set_up_reaches_its_brain_standin(self):
        # R-11 (control: set up runs brain), R-18 c1; EA-10.1
        self._set_up_reaches_brain()

    def test_r11_r19_stash_load_with_no_ds2_is_silent_and_runs_no_brain(self):
        # R-19, R-11 c1; EA-10.2
        self._not_set_up_is_silent()

    def test_r11_stash_load_with_puck_absent_says_verdict_unread_puck_absent(self):
        # R-11 c3; EA-10.3
        self._puck_absent_is_unread()


class TaskLoadTests(LoadHookTests, unittest.TestCase):
    HOOK = "task-load"

    def test_r11_task_load_set_up_reaches_its_brain_standin(self):
        # R-11 c2, R-18 c1; EA-11.1
        self._set_up_reaches_brain()

    def test_r11_r19_task_load_with_no_ds2_is_silent_and_runs_no_brain(self):
        # R-19, R-11 c1; EA-11.2
        self._not_set_up_is_silent()

    def test_r11_task_load_with_puck_absent_says_verdict_unread_puck_absent(self):
        # R-11 c3; EA-11.3
        self._puck_absent_is_unread()


if __name__ == "__main__":
    unittest.main()
