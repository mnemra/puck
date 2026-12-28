# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for `puck config setup` before #4811 (#4814, plan T19).

Area EA-03 (rows EA-03.1 to EA-03.10) of the puck config test plan (not in this repository),
derived from docs/specs/2026-11-19-puck-config.md (R-9, R-11, R-12, R-15; R-14 is held).

Black-box: the built `puck` is copied beside a `brain` stand-in and spawned as a process;
nothing is imported from it. Source read: none. Every expected value is typed from the spec.
Stdout of the set-up branch is asserted as a substring (test-plan G-B1: the spec pins no format).

Under no test may setup prompt or write DS-2 (brain.toml); each test asserts it.

Run:
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_setup_pending.py
"""

import fcntl
import os
import re
import shutil
import stat
import subprocess
import tempfile
import termios
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
BOUND = 10  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""

# R-11's seven patterns, with the canned strings the spec says the control matches, in its order.
R11_PATTERNS = [
    (r"(^|[\s\"'(=:])/[^\s/]", "/tmp/x"),
    (r"brain\.toml", "brain.toml"),
    (r"home\.toml", "home.toml"),
    (r"\.config", "~/.config"),
    (r"config setup", "config setup"),
    (r"puck config", "puck config"),
    (r"\$?\b[A-Z][A-Z0-9_]{2,}\b", "BRAIN_DB_PATH"),
]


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
    """A fresh HOME and install dir. `puck` is a private copy, so what sits beside it is ours."""

    def __init__(self, test):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.bindir = os.path.join(self.root, "inst", "bin")
        self.cwd = os.path.join(self.root, "cwd")
        for d in (self.home, self.bindir, self.cwd):
            os.makedirs(d)
        self.puck = os.path.join(self.bindir, "puck")
        shutil.copy2(BIN, self.puck)
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")
        self.brain_log = os.path.join(self.root, "brain.log")

    def add_brain(self):
        """A `brain` stand-in beside puck that appends its argv to a log, so any call shows."""
        path = os.path.join(self.bindir, "brain")
        with open(path, "w") as f:
            f.write(f'#!/bin/sh\necho "$@" >> "{self.brain_log}"\nexit 0\n')
        os.chmod(path, 0o755)

    def brain_called(self):
        return os.path.exists(self.brain_log) and os.path.getsize(self.brain_log) > 0

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def ds2_bytes(self):
        try:
            with open(self.ds2, "rb") as f:
                return f.read()
        except FileNotFoundError:
            return None

    def env(self, home=True):
        env = {"PATH": "/usr/bin:/bin"}
        if home:
            env["HOME"] = self.home
        return env

    def run(self, exe=None, home=True):
        """`setup` with stdin /dev/null and no controlling terminal."""
        return subprocess.run(
            [exe or self.puck, "config", "setup"], env=self.env(home), cwd=self.cwd,
            capture_output=True, text=True, stdin=subprocess.DEVNULL,
            start_new_session=True, timeout=BOUND,
        )

    def run_pty(self):
        """`setup` with a pty as its controlling terminal. Returns (result, bytes written to the pty)."""
        master, slave = os.openpty()
        try:
            proc = subprocess.Popen(
                [self.puck, "config", "setup"], env=self.env(), cwd=self.cwd,
                stdin=slave, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                start_new_session=True,
                preexec_fn=lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0),
            )
            out, err = proc.communicate(timeout=BOUND)
            fcntl.fcntl(master, fcntl.F_SETFL, fcntl.fcntl(master, fcntl.F_GETFL) | os.O_NONBLOCK)
            seen = b""
            while True:
                try:
                    chunk = os.read(master, 4096)
                except (BlockingIOError, OSError):
                    break
                if not chunk:
                    break
                seen += chunk
            return subprocess.CompletedProcess(proc.args, proc.returncode, out, err), seen
        finally:
            os.close(master)
            os.close(slave)


class SetupPendingTests(unittest.TestCase):
    def assert_no_ds2_change(self, sb, before=None):
        self.assertEqual(sb.ds2_bytes(), before, "setup wrote or changed DS-2")

    def assert_one_line_model_safe(self, stderr, reason):
        # R-11 control first: each pattern matches its canned string, so a silent pattern is the test's fault.
        for pattern, canned in R11_PATTERNS:
            self.assertRegex(canned, pattern)
        lines = stderr.splitlines()
        self.assertEqual(len(lines), 1, stderr)
        self.assertTrue(lines[0].startswith(f"{reason}: "), stderr)
        for pattern, _ in R11_PATTERNS:
            self.assertIsNone(re.search(pattern, lines[0]), f"{pattern!r} matches {lines[0]!r}")

    def test_ea03_1_set_up_prints_the_database_path_and_changes_nothing(self):
        # R-12 (set up), c3 first half
        # Given DS-2 naming an existing regular file, and no brain beside puck
        sb = Sandbox(self)
        db = os.path.join(sb.root, "brain.db")
        open(db, "wb").close()
        sb.write(sb.ds2, f'[database]\npath = "{db}"\n')
        before = sb.ds2_bytes()
        # When setup runs
        r = sb.run()
        # Then exit 0, stdout holds the database path (G-B1: substring), DS-2 byte-identical
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn(db, r.stdout)
        self.assert_no_ds2_change(sb, before)

    def test_ea03_2_no_ds2_with_brain_and_no_terminal_is_pending_in_one_safe_line(self):
        # R-12 c1, R-11
        # Given no DS-2, a brain stand-in beside puck, stdin /dev/null, no controlling terminal
        sb = Sandbox(self)
        sb.add_brain()
        # When setup runs
        r = sb.run()
        # Then exit 1; stderr is one line `brain-setup-pending: ...` matching none of R-11's patterns;
        # the stand-in was not called; no DS-2 appears
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assert_one_line_model_safe(r.stderr, "brain-setup-pending")
        self.assertFalse(sb.brain_called())
        self.assert_no_ds2_change(sb)

    def test_ea03_3_no_ds2_and_no_brain_is_setup_missing_exit_3(self):
        # R-12 c3 second half
        # Given no DS-2 and no brain beside puck, no controlling terminal
        sb = Sandbox(self)
        # When setup runs
        r = sb.run()
        # Then exit 3 and stderr's first line begins brain-setup-missing; no DS-2
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("brain-setup-missing"), r.stderr)
        self.assert_no_ds2_change(sb)

    def test_ea03_4_unparseable_ds2_is_config_invalid_exit_2_untouched(self):
        # R-12 c8
        # Given DS-2 holding `[database` and a brain stand-in beside puck
        sb = Sandbox(self)
        sb.add_brain()
        sb.write(sb.ds2, "[database")
        before = sb.ds2_bytes()
        # When setup runs
        r = sb.run()
        # Then exit 2, first stderr line begins brain-config-invalid, DS-2 unchanged, stand-in not called
        self.assertEqual(r.returncode, 2, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("brain-config-invalid"), r.stderr)
        self.assert_no_ds2_change(sb, before)
        self.assertFalse(sb.brain_called())

    def test_ea03_5_under_a_pty_pending_writes_no_prompt(self):
        # R-12 c1 (pty half)
        # Given no DS-2, a brain stand-in beside puck, a pty as the controlling terminal
        sb = Sandbox(self)
        sb.add_brain()
        # When setup runs
        r, seen = sb.run_pty()
        # Then exit 1 brain-setup-pending, nothing written to the pty, the stand-in not called, no DS-2
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("brain-setup-pending: "), r.stderr)
        self.assertEqual(seen, b"", "setup wrote a prompt to the terminal")
        self.assertFalse(sb.brain_called())
        self.assert_no_ds2_change(sb)

    def test_ea03_6_under_a_pty_missing_brain_is_exit_3_before_any_prompt(self):
        # R-12 c3
        # Given no DS-2 and no brain beside puck, a pty as the controlling terminal
        sb = Sandbox(self)
        # When setup runs
        r, seen = sb.run_pty()
        # Then exit 3 brain-setup-missing, nothing written to the pty, no DS-2
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("brain-setup-missing"), r.stderr)
        self.assertEqual(seen, b"", "setup wrote a prompt to the terminal")
        self.assert_no_ds2_change(sb)

    def test_ea03_7_a_directory_at_the_database_path_is_database_invalid_exit_1(self):
        # R-12 c8
        # Given DS-2 whose path is an absolute directory
        sb = Sandbox(self)
        d = os.path.join(sb.root, "adir")
        os.mkdir(d)
        sb.write(sb.ds2, f'[database]\npath = "{d}"\n')
        before = sb.ds2_bytes()
        # When setup runs
        r = sb.run()
        # Then exit 1 brain-database-invalid naming the path; the directory and DS-2 untouched
        self.assertEqual(r.returncode, 1, r.stderr)
        first = r.stderr.splitlines()[0]
        self.assertTrue(first.startswith("brain-database-invalid"), first)
        self.assertIn(d, first)
        self.assertEqual(os.listdir(d), [])
        self.assertTrue(stat.S_ISDIR(os.stat(d).st_mode))
        self.assert_no_ds2_change(sb, before)

    def test_ea03_8_unset_home_is_no_usable_home_exit_1(self):
        # R-12 c8
        # Given HOME unset
        sb = Sandbox(self)
        # When setup runs
        r = sb.run(home=False)
        # Then exit 1 and stderr's first line begins no-usable-home
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("no-usable-home"), r.stderr)

    def test_ea03_9_a_fifo_ds2_is_operational_failure_exit_3_within_the_bound(self):
        # R-12 c8
        # Given DS-2 is a FIFO with no writer
        sb = Sandbox(self)
        os.makedirs(os.path.dirname(sb.ds2))
        os.mkfifo(sb.ds2)
        # When setup runs (a hang is a TimeoutExpired from run(), which fails the test)
        r = sb.run()
        # Then exit 3 operational-failure, and DS-2 is still a FIFO
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("operational-failure"), r.stderr)
        self.assertTrue(stat.S_ISFIFO(os.stat(sb.ds2).st_mode))

    def test_ea03_10_puck_run_through_a_symlink_finds_the_brain_beside_its_target(self):
        # R-15 c1 setup half
        # Given brain only beside the real puck, and puck run through a symlink in another directory
        sb = Sandbox(self)
        sb.add_brain()
        linkdir = os.path.join(sb.root, "links")
        os.mkdir(linkdir)
        link = os.path.join(linkdir, "puck")
        os.symlink(sb.puck, link)
        # When setup runs through the symlink with no DS-2
        r = sb.run(exe=link)
        # Then exit 1 brain-setup-pending (brain found), not brain-setup-missing
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("brain-setup-pending: "), r.stderr)
        self.assertFalse(sb.brain_called())
        self.assert_no_ds2_change(sb)


if __name__ == "__main__":
    unittest.main()
