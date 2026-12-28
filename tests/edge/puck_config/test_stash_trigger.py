# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for the real `stash-trigger` hook over the built `puck` (#4814, plan T13,
delivery `stash-trigger-config`).

Area "a bad config file during a session" and R-6 / R-19 of
the puck config test plan (not in this repository), derived from docs/specs/2026-11-19-puck-config.md
(R-6, R-19, "Scenario: a bad config file during a session").

Black-box: the hook is spawned as a process, fed its Stop / SessionEnd payload on stdin, and
only stdout, exit code, the `brain` stand-in's log and the state file's presence are read.
Nothing is imported from the hook or from puck.

Source read, and why: plugin-public/hooks/stash-trigger and plugin-public/scripts/hook_gate.py
were read ONLY for the layout the hook's locator needs (it finds `puck` and `brain` at
<plugin>/bin/ from `Path(__file__).resolve()`); the justfile `stage-plugin` recipe names the
same layout (hooks/, scripts/, bin/). The `brain` stand-in answers `carrier get` with a JSON
object, learned from that read; the spec does not spell the stand-in's wire shape (spec gap,
reported). No expectation below comes from the hook's code: each is a spec sentence.

Run:
  cargo build -p puck
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_stash_trigger.py
The plugin tree is copied from this repository's plugin-public/ (override: PUCK_EDGE_PLUGIN_SRC).
"""

import hashlib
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
    hook = os.path.join(SRC, "hooks", "stash-trigger")
    if not os.path.isfile(hook):
        raise RuntimeError(f"{SRC_VAR}: no hooks/stash-trigger under {SRC!r}: the hook is missing")


STANDIN = """#!/bin/sh
# `brain` stand-in: logs every call's argv, one line per call, and answers just enough.
printf '%s\\n' "$*" >> '{log}'
case "$*" in
  *"carrier root show"*) printf '{{"path": "%s"}}\\n' "$PWD" ;;
  *"carrier get"*) printf '{{"path": "carrier/standin.md"}}\\n' ;;
  *) printf '{{}}\\n' ;;
esac
exit 0
"""


class Sandbox:
    """Fresh HOME, TMPDIR, project cwd, `brain` stand-in and a copied plugin tree under one
    realpath'd temp root. The tree matches what `just stage-plugin` produces: hooks/,
    scripts/, bin/puck, bin/brain."""

    def __init__(self, test):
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
        shutil.copy(BIN, os.path.join(self.plugin, "bin", "puck"))
        brain = os.path.join(self.plugin, "bin", "brain")
        with open(brain, "w", encoding="utf-8") as f:
            f.write(STANDIN.format(log=self.brain_log))
        os.chmod(brain, os.stat(brain).st_mode | stat.S_IXUSR)
        open(self.brain_log, "w").close()
        self.ds1 = os.path.join(self.home, ".config", "puck", "home.toml")
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")
        self.session = "edge-session-" + os.path.basename(self.root)

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def set_up_brain(self):
        """DS-2 naming an existing database file."""
        db = os.path.join(self.root, "brain.db")
        open(db, "w").close()
        self.write(self.ds2, f'[database]\npath = "{db}"\n')

    def hook(self, event, extra_env=None):
        payload = {"hook_event_name": event, "session_id": self.session, "cwd": self.cwd}
        if event == "Stop":
            payload["stop_hook_active"] = False
        env = {"HOME": self.home, "TMPDIR": self.tmp, "PATH": "/usr/bin:/bin"}
        env.update(extra_env or {})
        return subprocess.run(
            [sys.executable, os.path.join(self.plugin, "hooks", "stash-trigger")],
            input=json.dumps(payload), env=env, cwd=self.cwd,
            capture_output=True, text=True, timeout=BOUND,
        )

    def state_file(self):
        digest = hashlib.sha256(self.session.encode("utf-8")).hexdigest()[:16]
        return os.path.join(self.tmp, f"puck-stash-{digest}.json")

    def brain_calls(self):
        with open(self.brain_log, encoding="utf-8") as f:
            return f.read()


def is_block(result):
    return result.stdout.strip() != "" and json.loads(result.stdout).get("decision") == "block"


class StashTriggerTests(unittest.TestCase):
    def test_r6_stop_four_blocks_at_a_ds1_threshold_of_three_and_ignores_the_retired_variables(self):
        # R-6: "Stop N+1 blocks"; "SHALL NOT read PUCK_STASH_STOPS or PUCK_STASH_DISABLE" (c11)
        # Given DS-2 naming an existing database, DS-1 `stash_stops = 3`, and the retired
        # variables exported to values that would turn the auto-stash off if they were read
        sb = Sandbox(self)
        sb.set_up_brain()
        sb.write(sb.ds1, "stash_stops = 3\n")
        retired = {"PUCK_STASH_DISABLE": "1", "PUCK_STASH_STOPS": "0"}
        # When four Stops arrive for one session
        results = [sb.hook("Stop", retired) for _ in range(4)]
        # Then every run exits 0, Stops 1 to 3 allow with no output, and Stop 4 blocks
        for r in results:
            self.assertEqual(r.returncode, 0, r.stderr)
        for r in results[:3]:
            self.assertEqual(r.stdout, "")
        self.assertTrue(is_block(results[3]), results[3].stdout)
        self.assertIn("carrier get", sb.brain_calls())

    def test_r6_a_ds1_stash_stops_that_is_not_a_number_allows_and_reports_once(self):
        # R-6, Scenario: a bad config file during a session
        # Given DS-2 naming an existing database and DS-1 `stash_stops = "x"`
        sb = Sandbox(self)
        sb.set_up_brain()
        sb.write(sb.ds1, 'stash_stops = "x"\n')
        # When the session stops twice (PUCK_STASH_DISABLE=1 is also set, and must not matter)
        first = sb.hook("Stop", {"PUCK_STASH_DISABLE": "1"})
        second = sb.hook("Stop", {"PUCK_STASH_DISABLE": "1"})
        # Then the first allows with exactly one systemMessage naming stash_stops, and the
        # second allows silently
        self.assertEqual(first.returncode, 0, first.stderr)
        out = json.loads(first.stdout)
        self.assertEqual(list(out), ["systemMessage"], first.stdout)
        self.assertIn("stash_stops", out["systemMessage"])
        self.assertEqual(first.stdout.strip().count("\n"), 0)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(second.stdout, "")
        self.assertEqual(sb.brain_calls(), "")

    def test_r6_r19_with_no_ds2_no_stop_blocks_or_prints_and_brain_is_never_run(self):
        # R-6 "Brain not set up: ... allowing the stop, printing nothing, running no brain
        # command"; R-19
        # Given no DS-2 (and DS-1 `stash_stops = 3`, which would block by Stop 4 if set up)
        sb = Sandbox(self)
        sb.write(sb.ds1, "stash_stops = 3\n")
        # When five Stops arrive
        results = [sb.hook("Stop") for _ in range(5)]
        # Then each exits 0 with empty stdout, the `brain` stand-in's log is empty, and no
        # state file was written (the stop is not counted)
        for r in results:
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(r.stdout, "")
        self.assertEqual(sb.brain_calls(), "")
        self.assertFalse(os.path.exists(sb.state_file()))

    def test_r6_session_end_removes_that_sessions_state_file(self):
        # R-6: "A SessionEnd entry runs stash-trigger, which removes that payload's state file"
        # Given a threshold session whose first Stop wrote its state file, and a neighbour
        # file in TMPDIR that is not this session's
        sb = Sandbox(self)
        sb.set_up_brain()
        sb.write(sb.ds1, "stash_stops = 3\n")
        neighbour = os.path.join(sb.tmp, "neighbour.txt")
        sb.write(neighbour, "keep")
        sb.hook("Stop")
        self.assertTrue(os.path.isfile(sb.state_file()), "precondition: Stop wrote the state file")
        calls_before = sb.brain_calls()
        # When SessionEnd arrives for that session
        r = sb.hook("SessionEnd")
        # Then it exits 0 printing nothing, that session's state file is gone, the neighbour
        # remains, and no further brain call was made
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertFalse(os.path.exists(sb.state_file()))
        self.assertTrue(os.path.exists(neighbour))
        self.assertEqual(sb.brain_calls(), calls_before)


if __name__ == "__main__":
    unittest.main()
