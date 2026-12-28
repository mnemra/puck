# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for `puck hook resume-guard` and `puck hook guard-off-notice` reading
`resume_guard_disable` (#4814, plan T10, delivery `resume-guard-config`).

Areas EA-05 and EA-06 of the puck config test plan (not in this repository), derived from
docs/specs/2026-11-19-puck-config.md (R-7 criteria 1 to 3, Scenario "a bad config file
during a session") and docs/specs/2026-11-03-subagent-state.md (R1 payload and meta-file
path, row S-G6, R3).

Black-box: the built `puck` is spawned as a process; nothing is imported from it.
Source read: none. The S-G6 payload shape comes from the sub-agent spec's R1 and row S-G6;
the agent id `a1b2c3d4e5f6a7b8c` is a value learned by running the built artifact (the spec
names `is_agent_id` without spelling it).

Run:
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_resume_guard.py
"""

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
BOUND = 10  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""
AGENT = "a1b2c3d4e5f6a7b8c"
SESSION = "sess-t10"
# R-7 criterion 1's three patterns (R-11's first, `home.toml`, `.config`).
MODEL_TEXT_PATTERNS = (r"(^|[\s\"'(=:])/[^\s/]", r"home\.toml", r"\.config")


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
    """A fresh HOME (its own DS-1 location) and an S-G6 meta file, under a realpath'd temp root."""

    def __init__(self, test):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        os.mkdir(self.home)
        self.ds1 = os.path.join(self.home, ".config", "puck", "home.toml")
        transcripts = os.path.join(self.root, "transcripts")
        meta_dir = os.path.join(transcripts, SESSION, "subagents")
        os.makedirs(meta_dir)
        with open(os.path.join(meta_dir, f"agent-{AGENT}.meta.json"), "w", encoding="utf-8") as f:
            json.dump({"worktreeCleanlyRemoved": True}, f)  # S-G6
        self.transcript = os.path.join(transcripts, f"{SESSION}.jsonl")

    def write_ds1(self, text):
        os.makedirs(os.path.dirname(self.ds1), exist_ok=True)
        with open(self.ds1, "w", encoding="utf-8") as f:
            f.write(text)

    def run(self, verb, payload):
        env = {"HOME": self.home, "PATH": "/usr/bin:/bin"}
        return subprocess.run(
            [BIN, "hook", verb], env=env, input=json.dumps(payload), capture_output=True,
            text=True, timeout=BOUND,
        )

    def s_g6_send(self):
        return self.run("resume-guard", {
            "hook_event_name": "PreToolUse", "session_id": SESSION,
            "transcript_path": self.transcript, "tool_name": "SendMessage",
            "tool_input": {"to": AGENT, "message": "continue"},
        })

    def session_start(self):
        return self.run("guard-off-notice", {
            "hook_event_name": "SessionStart", "session_id": SESSION, "source": "startup",
        })


def one_json(test, r):
    test.assertEqual(r.returncode, 0, r.stderr)
    return json.loads(r.stdout)


class ResumeGuardConfigTests(unittest.TestCase):
    def test_ea05_1_s_g6_denies_with_no_ds1_and_reason_names_no_off_switch(self):
        # R-7 c1
        # Given no DS-1 at all
        sb = Sandbox(self)
        # When an S-G6-shaped SendMessage payload reaches resume-guard
        out = one_json(self, sb.s_g6_send())
        # Then it denies, and the reason (model text) holds no setting name, variable, path
        hso = out["hookSpecificOutput"]
        self.assertEqual(hso["permissionDecision"], "deny")
        reason = hso["permissionDecisionReason"]
        self.assertTrue(reason.startswith("puck resume-guard removed-worktree:"), reason)
        self.assertNotIn("resume_guard_disable", reason)
        self.assertNotIn("PUCK_", reason)
        for pat in MODEL_TEXT_PATTERNS:
            self.assertIsNone(re.search(pat, reason), f"{pat!r} matched {reason!r}")

    def test_ea05_2_and_ea06_1_true_turns_the_deny_off_and_the_notice_names_the_setting(self):
        # R-7 c2
        # Given DS-1 setting resume_guard_disable = true
        sb = Sandbox(self)
        sb.write_ds1("resume_guard_disable = true\n")
        # When the S-G6 payload is sent
        out = one_json(self, sb.s_g6_send())
        # Then there is no permissionDecision, systemMessage names the setting, and the
        # model-facing additionalContext holds no setting name and none of the patterns
        self.assertNotIn("permissionDecision", out["hookSpecificOutput"])
        self.assertIn("resume_guard_disable", out["systemMessage"])
        ctx = out["hookSpecificOutput"]["additionalContext"]
        self.assertNotIn("resume_guard_disable", ctx)
        for pat in MODEL_TEXT_PATTERNS:
            self.assertIsNone(re.search(pat, ctx), f"{pat!r} matched {ctx!r}")
        # And on SessionStart guard-off-notice prints exactly one systemMessage naming it
        notice = one_json(self, sb.session_start())
        self.assertEqual(list(notice), ["systemMessage"])
        self.assertIn("resume_guard_disable", notice["systemMessage"])

    def test_ea05_3_and_ea06_2_true_with_a_bad_line_leaves_the_guard_on(self):
        # R-7 c3, Scenario: a bad config file during a session
        # Given DS-1 holding resume_guard_disable = true and, on line 3, stash_stops = "x"
        sb = Sandbox(self)
        sb.write_ds1('resume_guard_disable = true\n\nstash_stops = "x"\n')
        # When the S-G6 payload is sent
        out = one_json(self, sb.s_g6_send())
        # Then it denies despite the true
        self.assertEqual(out["hookSpecificOutput"]["permissionDecision"], "deny")
        # And guard-off-notice prints one systemMessage naming stash_stops
        notice = one_json(self, sb.session_start())
        self.assertEqual(list(notice), ["systemMessage"])
        self.assertIn("stash_stops", notice["systemMessage"])


if __name__ == "__main__":
    unittest.main()
