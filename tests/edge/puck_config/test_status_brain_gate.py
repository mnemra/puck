# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for `puck status` set up and not set up (#4814, plan T17, delivery rust-brain-gate).

Area EA-12 of the puck config test plan (not in this repository) (EA-12.1, EA-12.2), derived from
docs/specs/2026-11-19-puck-config.md (R-9, R-11 and Scenario "a config exists without its database").

Black-box: the built `puck` is copied beside a logging `brain` stand-in and spawned as a process;
the real brain and the real ~/.config/puck are never touched (HOME is a temp dir).
Source read: none. Every expected string is typed from the spec.

Run:
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_status_brain_gate.py
"""

import os
import shutil
import stat
import subprocess
import tempfile
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
BOUND = 30  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""
MARKER = "brain-not-set-up"


def setUpModule():
    global BIN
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


class Sandbox:
    """Temp HOME, a repository cwd, and a bin dir holding a copy of puck beside a logging brain stand-in."""

    def __init__(self, test):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.cwd = os.path.join(self.root, "cwd")
        self.bin = os.path.join(self.root, "bin")
        for d in (self.home, self.cwd, self.bin):
            os.mkdir(d)
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")
        self.log = os.path.join(self.root, "brain-calls.log")
        self.puck = os.path.join(self.bin, "puck")
        shutil.copy2(BIN, self.puck)
        brain = os.path.join(self.bin, "brain")
        with open(brain, "w", encoding="utf-8") as f:
            f.write(f'#!/bin/sh\necho "$@" >> "{self.log}"\nexit 1\n')
        os.chmod(brain, os.stat(brain).st_mode | stat.S_IXUSR)
        subprocess.run(["git", "init", "-q", self.cwd], check=True, capture_output=True, timeout=BOUND)

    def write_ds2(self, db_path):
        os.makedirs(os.path.dirname(self.ds2), exist_ok=True)
        with open(self.ds2, "w", encoding="utf-8") as f:
            f.write(f'[database]\npath = "{db_path}"\n')

    def status(self):
        env = {"HOME": self.home, "TMPDIR": self.root, "PATH": "/usr/bin:/bin"}
        return subprocess.run(
            [self.puck, "status"], env=env, cwd=self.cwd, capture_output=True, text=True,
            stdin=subprocess.DEVNULL, timeout=BOUND,
        )

    def brain_calls(self):
        if not os.path.exists(self.log):
            return []
        with open(self.log, encoding="utf-8") as f:
            return f.read().splitlines()


class StatusBrainGate(unittest.TestCase):
    def test_status_with_config_naming_missing_database_reports_unmeasured_and_creates_nothing(self):
        # R-11 c1, c5 status half; Scenario "a config exists without its database" (EA-12.1)
        # Given DS-2 naming a path where nothing exists, and a brain stand-in beside puck
        sb = Sandbox(self)
        missing = os.path.join(sb.root, "data", "missing.db")
        sb.write_ds2(missing)
        # When puck status runs
        r = sb.status()
        # Then the brain facts print as UNMEASURED lines ending exactly `brain-not-set-up: database-not-found`
        gated = [l for l in r.stdout.splitlines() if MARKER in l]
        self.assertTrue(gated, f"no line holds {MARKER}; stdout={r.stdout!r}")
        for line in gated:
            self.assertTrue(line.startswith("UNMEASURED "), line)
            self.assertTrue(line.endswith("brain-not-set-up: database-not-found"), line)
        # And exit 3, READ FIRST fires (R-11: UNMEASURED exits 3 and fires READ FIRST)
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertIn("READ FIRST", r.stdout.splitlines())
        # And no brain command ran, and no file or directory appeared at the path
        self.assertEqual(sb.brain_calls(), [])
        self.assertFalse(os.path.lexists(missing))
        self.assertFalse(os.path.lexists(os.path.dirname(missing)))

    def test_status_with_config_naming_existing_database_prints_no_not_set_up_line(self):
        # R-11 c2 (EA-12.2)
        # Given DS-2 naming an existing regular file, and a brain stand-in beside puck
        sb = Sandbox(self)
        db = os.path.join(sb.root, "brain.db")
        with open(db, "wb"):
            pass
        sb.write_ds2(db)
        # When puck status runs
        r = sb.status()
        # Then no output line holds brain-not-set-up
        self.assertNotIn(MARKER, r.stdout)
        self.assertNotIn(MARKER, r.stderr)
        # And control: the stand-in was reached, so the gate was open rather than status skipping brain
        self.assertTrue(sb.brain_calls(), "the brain stand-in was never called")


if __name__ == "__main__":
    unittest.main()
