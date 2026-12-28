# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for `puck home main` reading DS-1 (#4814, plan T6, delivery `home-resolver`).

Area EA-04 of the puck config test plan (not in this repository), derived from
docs/specs/2026-11-19-puck-config.md (R-16, R-1 criterion 5 home half, "Scenario: Peter's
machine after the change") and docs/specs/2026-10-16-puck-home.md (R16, R6).

Black-box: the built `puck` is spawned as a process; nothing is imported from it.
Source read: none. Two facts were learned by running the built artifact, not from source:
  * the stand-in is the compiled `fake-claude` that `cargo build -p puck` writes beside `puck`
    (home spec R6 names it); it is copied to <fakes>/claude and found through PATH;
  * its log also carries `env=` lines (the spec names only `maintain_env=<value>` and the
    pid/argv0/exe/cwd/args fields), so the no-leak scenario scans the whole log text.

Run:
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> [PUCK_EDGE_FAKE_CLAUDE=<path to built fake-claude>] \
    uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_home_main.py
PUCK_EDGE_FAKE_CLAUDE defaults to `fake-claude` beside PUCK_EDGE_BIN.
"""

import os
import shutil
import subprocess
import tempfile
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
FAKE_VAR = "PUCK_EDGE_FAKE_CLAUDE"
BOUND = 10  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""
FAKE = ""


def setUpModule():
    global BIN, FAKE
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
    fake = os.environ.get(FAKE_VAR) or os.path.join(os.path.dirname(BIN), "fake-claude")
    if not os.path.isfile(fake) or not os.access(fake, os.X_OK):
        raise RuntimeError(f"{FAKE_VAR}={fake!r} is not an executable file: the claude stand-in is missing")
    FAKE = fake


class Sandbox:
    """A fresh HOME, TMPDIR, git repository cwd and claude stand-in under a realpath'd temp root."""

    def __init__(self, test):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.tmp = os.path.join(self.root, "tmp")
        self.repo = os.path.join(self.root, "repo")
        self.fakes = os.path.join(self.root, "fakes")
        self.log = os.path.join(self.root, "claude.log")
        for d in (self.home, self.tmp, self.repo, self.fakes):
            os.mkdir(d)
        shutil.copy(FAKE, os.path.join(self.fakes, "claude"))
        git_env = {"HOME": self.home, "PATH": "/usr/bin:/bin"}
        for argv in (
            ["git", "init", "-q", "-b", "main"],
            ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
             "commit", "-q", "--allow-empty", "-m", "init"],
        ):
            subprocess.run(argv, cwd=self.repo, env=git_env, check=True, capture_output=True, timeout=BOUND)
        self.ds1 = os.path.join(self.home, ".config", "puck", "home.toml")

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def home_main(self):
        env = {
            "HOME": self.home, "TMPDIR": self.tmp,
            "PATH": f"{self.fakes}:/usr/bin:/bin", "FAKE_CLAUDE_LOG": self.log,
        }
        return subprocess.run(
            [BIN, "home", "main"], env=env, cwd=self.repo, capture_output=True, text=True,
            stdin=subprocess.DEVNULL, timeout=BOUND,
        )

    def logged(self):
        with open(self.log, encoding="utf-8") as f:
            return f.read()


class HomeMainTests(unittest.TestCase):
    def test_ea04_1_launch_carries_the_variable_from_a_ds1_with_registry_keys(self):
        # R-16 c1, Scenario: an existing install after the change (launch half)
        # Given DS-1 setting maintain_project_working_dir and stash_disable to true
        sb = Sandbox(self)
        sb.write(sb.ds1, "maintain_project_working_dir = true\nstash_disable = true\n")
        # When `puck home main` runs against the claude stand-in
        r = sb.home_main()
        # Then the stand-in launched (exit 0) and logged the variable as 1, and puck's stderr
        # line directly after `launching:` names the variable and DS-1's path
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("maintain_env=1", sb.logged().splitlines())
        lines = r.stderr.splitlines()
        i = next(n for n, line in enumerate(lines) if line.startswith("launching:"))
        self.assertEqual(
            lines[i + 1], f"launch-env: CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1 ({sb.ds1})"
        )

    def test_ea04_2_content_error_in_another_row_refuses_the_launch(self):
        # R-16 c2
        # Given DS-1 with a valid maintain_project_working_dir and, on line 3, stash_stops = "5"
        sb = Sandbox(self)
        sb.write(sb.ds1, 'maintain_project_working_dir = true\n# c\nstash_stops = "5"\n')
        # When `puck home main` runs
        r = sb.home_main()
        # Then exit 2, first stderr line home-config-invalid with path:3 and the key, no launch
        self.assertEqual(r.returncode, 2, r.stderr)
        first = r.stderr.splitlines()[0]
        self.assertTrue(first.startswith(f"home-config-invalid: {sb.ds1}:3 "), first)
        self.assertIn("stash_stops", first)
        self.assertFalse(os.path.exists(sb.log), "the stand-in ran: its log exists")

    def test_ea04_3_unreadable_ds1_exits_3_and_does_not_launch(self):
        # R-16 (read error)
        # Given DS-1 is a FIFO with no writer
        sb = Sandbox(self)
        os.makedirs(os.path.dirname(sb.ds1))
        os.mkfifo(sb.ds1)
        # When `puck home main` runs (bounded; a hang is a timeout error from the spawn)
        r = sb.home_main()
        # Then exit 3 with operational-failure first on stderr, and no launch
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertTrue(r.stderr.splitlines()[0].startswith("operational-failure"), r.stderr)
        self.assertFalse(os.path.exists(sb.log), "the stand-in ran: its log exists")

    def test_ea04_4_an_integer_registry_value_reaches_nothing_launched(self):
        # R-1 c5 (home half)
        # Given DS-1 holding all four keys with stash_stops = 987654
        sb = Sandbox(self)
        sb.write(
            sb.ds1,
            "stash_stops = 987654\nmaintain_project_working_dir = true\n"
            "stash_disable = true\nresume_guard_disable = true\n",
        )
        # When `puck home main` runs
        r = sb.home_main()
        # Then the launch happened (non-empty log) and no logged argv or environment value holds 987654
        self.assertEqual(r.returncode, 0, r.stderr)
        log = sb.logged()
        self.assertNotEqual(log.strip(), "")
        self.assertIn("maintain_env=1", log.splitlines())
        self.assertNotIn("987654", log)


if __name__ == "__main__":
    unittest.main()
