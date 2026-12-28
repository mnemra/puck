# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for `puck config show` and `puck config hook-state` (#4814, plan T4).

Areas EA-01 and EA-02 of the puck config test plan (not in this repository), derived from
docs/specs/2026-11-19-puck-config.md (R-1, R-2, R-4, R-5, R-9, API Contract).

Black-box: the built `puck` is spawned as a process; nothing is imported from it.
Source read: none. Every expected value is typed from the spec.

Run:
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_config_verbs.py
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
BOUND = 10  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""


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
    """A fresh HOME, TMPDIR and cwd under a realpath'd temp root."""

    def __init__(self, test):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.tmp = os.path.join(self.root, "tmp")
        self.cwd = os.path.join(self.root, "cwd")
        for d in (self.home, self.tmp, self.cwd):
            os.mkdir(d)
        self.ds1 = os.path.join(self.home, ".config", "puck", "home.toml")
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def run(self, *args, extra_env=None):
        env = {"HOME": self.home, "TMPDIR": self.tmp, "PATH": "/usr/bin:/bin"}
        env.update(extra_env or {})
        return subprocess.run(
            [BIN, *args], env=env, cwd=self.cwd, capture_output=True, text=True,
            stdin=subprocess.DEVNULL, timeout=BOUND,
        )


def rows(stdout):
    """show's stdout as {key: (value, source)}; each line must be exactly three tab fields."""
    out = {}
    for line in stdout.splitlines():
        fields = line.split("\t")
        assert len(fields) == 3, f"line is not three tab-separated fields: {line!r}"
        out[fields[0]] = (fields[1], fields[2])
    return out


class ShowTests(unittest.TestCase):
    def test_ea01_1_show_without_ds1_prints_the_four_rows(self):
        # R-4 c1, R-1 c1
        # Given no DS-1
        sb = Sandbox(self)
        # When `puck config show` runs
        r = sb.run("config", "show")
        # Then it exits 0 and prints exactly the four rows with their defaults
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(len(r.stdout.splitlines()), 4, r.stdout)
        self.assertEqual(
            rows(r.stdout),
            {
                "maintain_project_working_dir": ("not set", "not set"),
                "stash_stops": ("12", "built-in default"),
                "stash_disable": ("false", "built-in default"),
                "resume_guard_disable": ("false", "built-in default"),
            },
        )

    def test_ea01_2_show_names_ds1_as_the_source_of_a_set_key(self):
        # R-4 c2
        # Given a DS-1 setting maintain_project_working_dir = true
        sb = Sandbox(self)
        sb.write(sb.ds1, "maintain_project_working_dir = true\n")
        # When `puck config show` runs
        r = sb.run("config", "show")
        # Then that row reads `true` from DS-1's path, and the others stay at their defaults
        self.assertEqual(r.returncode, 0, r.stderr)
        got = rows(r.stdout)
        self.assertEqual(got["maintain_project_working_dir"], ("true", sb.ds1))
        self.assertEqual(got["stash_stops"], ("12", "built-in default"))

    def test_ea01_3_show_content_error_exits_2_with_empty_stdout(self):
        # R-2, R-4, R-1 c2
        # Given a DS-1 whose line 3 sets stash_stops to a TOML string
        sb = Sandbox(self)
        sb.write(sb.ds1, '# a\n# b\nstash_stops = "1"\n')
        # When `puck config show` runs
        r = sb.run("config", "show")
        # Then it exits 2, prints nothing on stdout, and stderr's first line is the
        # puck-config-invalid reason naming DS-1's path, line 3 and the key
        self.assertEqual(r.returncode, 2, r.stderr)
        self.assertEqual(r.stdout, "")
        first = r.stderr.splitlines()[0]
        self.assertTrue(first.startswith("puck-config-invalid: "), first)
        self.assertIn(f"{sb.ds1}:3", first)
        self.assertIn("stash_stops", first)

    def test_ea01_4_show_read_error_exits_3_with_empty_stdout(self):
        # R-2 c1 (read-error half), R-4
        # Given DS-1 is a FIFO with no writer
        sb = Sandbox(self)
        os.makedirs(os.path.dirname(sb.ds1))
        os.mkfifo(sb.ds1)
        # When `puck config show` runs (bounded; a hang is a timeout error from run())
        r = sb.run("config", "show")
        # Then it exits 3 with operational-failure first on stderr and nothing on stdout
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertTrue(r.stderr.splitlines()[0].startswith("operational-failure"), r.stderr)

    def test_ea01_5_show_ignores_xdg_config_home(self):
        # R-1 c4 (plan-added: an environment input that must be ignored)
        # Given XDG_CONFIG_HOME holds puck/home.toml with stash_disable = true, and no DS-1 under HOME
        sb = Sandbox(self)
        xdg = os.path.join(sb.root, "xdg")
        sb.write(os.path.join(xdg, "puck", "home.toml"), "stash_disable = true\n")
        # When `puck config show` runs
        r = sb.run("config", "show", extra_env={"XDG_CONFIG_HOME": xdg})
        # Then stash_disable reads false from the built-in default
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(rows(r.stdout)["stash_disable"], ("false", "built-in default"))


class HookStateTests(unittest.TestCase):
    def setUp(self):
        self.sb = Sandbox(self)

    def state(self, extra_env=None):
        r = self.sb.run("config", "hook-state", extra_env=extra_env)
        self.assertEqual(r.returncode, 0, r.stderr)
        obj = json.loads(r.stdout)
        self.assertEqual(sorted(obj), ["brain", "stash"], r.stdout)
        return obj

    def test_ea02_1_threshold_and_set_up(self):
        # R-5 c1, R-9 c1, API Contract
        # Given DS-2 naming an existing regular file and DS-1 stash_stops = 40
        db = os.path.join(self.sb.root, "brain.db")
        open(db, "wb").close()
        self.sb.write(self.sb.ds2, f'[database]\npath = "{db}"\n\n[file]\nroot = "{self.sb.root}/files"\n')
        self.sb.write(self.sb.ds1, "stash_stops = 40\n")
        # When `puck config hook-state` runs
        obj = self.state()
        # Then stash is a threshold of 40 and brain is set up, with no other members
        self.assertEqual(obj["stash"], {"state": "threshold", "stops": 40})
        self.assertEqual(obj["brain"], {"set_up": True})

    def test_ea02_2_stash_disable_wins_over_a_threshold(self):
        # R-5 c1
        # Given DS-1 stash_disable = true and stash_stops = 40
        self.sb.write(self.sb.ds1, "stash_disable = true\nstash_stops = 40\n")
        # When `puck config hook-state` runs
        obj = self.state()
        # Then stash is off
        self.assertEqual(obj["stash"], {"state": "off"})

    def test_ea02_3_unreadable_setting_is_a_stash_error_with_exit_0(self):
        # R-5 c2
        # Given DS-1 with stash_stops = "x" on line 3
        self.sb.write(self.sb.ds1, '# a\n# b\nstash_stops = "x"\n')
        # When `puck config hook-state` runs
        obj = self.state()
        # Then exit is 0 (checked in state()) and stash is an error whose message names path, line, key
        stash = obj["stash"]
        self.assertEqual(sorted(stash), ["message", "state"])
        self.assertEqual(stash["state"], "error")
        self.assertIn(f"{self.sb.ds1}:3", stash["message"])
        self.assertIn("stash_stops", stash["message"])

    def test_ea02_4_no_ds2_is_not_set_up_with_its_reason(self):
        # R-9, API Contract
        # Given no DS-2
        # When `puck config hook-state` runs
        obj = self.state()
        # Then brain is not set up with reason brain-config-absent, exactly
        self.assertEqual(obj["brain"], {"set_up": False, "reason": "brain-config-absent"})

    def test_ea02_5_brain_db_path_is_not_applied(self):
        # R-9 c2 (plan-added: an environment input that must be ignored)
        # Given DS-2 naming a missing database, and BRAIN_DB_PATH naming an existing file
        existing = os.path.join(self.sb.root, "other.db")
        open(existing, "wb").close()
        missing = os.path.join(self.sb.root, "missing.db")
        self.sb.write(self.sb.ds2, f'[database]\npath = "{missing}"\n')
        # When `puck config hook-state` runs
        obj = self.state(extra_env={"BRAIN_DB_PATH": existing})
        # Then brain is not set up: database-not-found
        self.assertEqual(obj["brain"], {"set_up": False, "reason": "database-not-found"})

    def test_ea02_6_retired_variables_are_not_read(self):
        # R-5 c3 (plan-added: retired variables must be ignored)
        # Given no DS-1 and the retired variables exported
        # When `puck config hook-state` runs
        obj = self.state(extra_env={"PUCK_STASH_STOPS": "0", "PUCK_STASH_DISABLE": "1"})
        # Then stash is the default threshold 12
        self.assertEqual(obj["stash"], {"state": "threshold", "stops": 12})


if __name__ == "__main__":
    unittest.main()
