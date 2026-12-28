# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for the `SessionStart` retired-variable notice (R-8) over the built `puck`
(#4814, plan T21, delivery `retired-variable-notice`).

Area EA-07 of the puck config test plan (not in this repository), derived from
docs/specs/2026-11-19-puck-config.md (R-8 criteria 1, 2, 4 (partial), 5, and Scenario
"a repository sets the retired variables"; R-6 and R-7 for the unchanged behaviour).

Black-box: spawns the built `puck` (and, for the Stop leg, the shipped `stash-trigger`
copied beside it as a staged plugin tree); only stdout, exit code and the `brain`
stand-in's log are read. Nothing is imported.

Verbs: per test-plan G-B2 the notice verbs are NOT hard-coded. Every `puck hook <verb>`
entry on `SessionStart` in plugin-public/hooks/hooks.json (the staged hooks.json is a
copy of it) is run against the same payload, and the R-8 content is asserted on whichever
verb's output names a retired variable, with "exactly one systemMessage" asserted per
carrying output. A control run with all three variables exported identifies the carrier.

Source read, and why: plugin-public/hooks/hooks.json (the registered verbs, as G-B2
says) and, for the Stop leg, the layout of plugin-public/hooks/stash-trigger as the
sibling test_stash_trigger.py already did (hooks/, scripts/, bin/puck, bin/brain). The
`brain` stand-in wire shape is that sibling's. The agent id and S-G6 meta file are
test_resume_guard.py's. Spec gap: the spec does not spell the stand-in's wire shape.

Secrets: the retired variables' values are a token generated per run; the tests assert its
absence and never print stdout on that failure.

Run:
  cargo build -p puck
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<path to built puck> uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_retired_variable_notice.py
"""

import json
import os
import secrets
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
SESSION_START_VERBS = []
# R-8's closed list and the settings that replaced them.
RETIRED = {
    "PUCK_STASH_STOPS": "stash_stops",
    "PUCK_STASH_DISABLE": "stash_disable",
    "PUCK_RESUME_GUARD_DISABLE": "resume_guard_disable",
}
AGENT = "a1b2c3d4e5f6a7b8c"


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
    with open(os.path.join(SRC, "hooks", "hooks.json"), encoding="utf-8") as f:
        hooks = json.load(f)
    for group in hooks["hooks"]["SessionStart"]:
        for h in group["hooks"]:
            args = h.get("args") or []
            if h.get("command", "").endswith("/bin/puck") and args[:1] == ["hook"]:
                SESSION_START_VERBS.append(args)
    if not SESSION_START_VERBS:
        raise RuntimeError("hooks.json registers no `puck hook` entry on SessionStart")


STANDIN = """#!/bin/sh
printf '%s\\n' "$*" >> '{log}'
case "$*" in
  *"carrier root show"*) printf '{{"path": "%s"}}\\n' "$PWD" ;;
  *"carrier get"*) printf '{{"path": "carrier/standin.md"}}\\n' ;;
  *) printf '{{}}\\n' ;;
esac
exit 0
"""


class Sandbox:
    """Fresh HOME, TMPDIR, project cwd, `brain` stand-in, S-G6 meta file and a staged plugin
    tree (hooks/, scripts/, bin/puck, bin/brain) under one realpath'd temp root."""

    def __init__(self, test, set_up=True):
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.tmp = os.path.join(self.root, "tmp")
        self.cwd = os.path.join(self.root, "project")
        self.plugin = os.path.join(self.root, "plugin")
        self.brain_log = os.path.join(self.root, "brain.log")
        for d in (self.home, self.tmp, self.cwd, self.plugin, os.path.join(self.plugin, "bin")):
            os.mkdir(d)
        for sub in ("hooks", "scripts"):
            shutil.copytree(os.path.join(SRC, sub), os.path.join(self.plugin, sub),
                            ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copy(BIN, os.path.join(self.plugin, "bin", "puck"))
        brain = os.path.join(self.plugin, "bin", "brain")
        with open(brain, "w", encoding="utf-8") as f:
            f.write(STANDIN.format(log=self.brain_log))
        os.chmod(brain, os.stat(brain).st_mode | stat.S_IXUSR)
        open(self.brain_log, "w").close()
        self.ds1 = os.path.join(self.home, ".config", "puck", "home.toml")
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")
        # sub-agent spec R1: session_id must match [A-Za-z0-9-]{1,64}; a temp-dir basename can hold `_`
        self.session = "edge-session-" + secrets.token_hex(8)
        meta_dir = os.path.join(self.root, "transcripts", self.session, "subagents")
        os.makedirs(meta_dir)
        with open(os.path.join(meta_dir, f"agent-{AGENT}.meta.json"), "w", encoding="utf-8") as f:
            json.dump({"worktreeCleanlyRemoved": True}, f)  # S-G6
        self.transcript = os.path.join(self.root, "transcripts", f"{self.session}.jsonl")
        if set_up:
            db = os.path.join(self.root, "brain.db")
            open(db, "w").close()
            self.write(self.ds2, f'[database]\npath = "{db}"\n')

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def env(self, extra=None):
        env = {"HOME": self.home, "TMPDIR": self.tmp, "PATH": "/usr/bin:/bin"}
        env.update(extra or {})
        return env

    def session_start(self, retired, source="startup"):
        """Run every registered SessionStart `puck hook` verb; return [(args, result)]."""
        payload = {"hook_event_name": "SessionStart", "session_id": self.session, "cwd": self.cwd}
        if source is not None:
            payload["source"] = source
        return [
            (args, subprocess.run([BIN, *args], env=self.env(retired), input=json.dumps(payload),
                                  cwd=self.cwd, capture_output=True, text=True, timeout=BOUND))
            for args in SESSION_START_VERBS
        ]

    def s_g6_send(self, retired):
        payload = {
            "hook_event_name": "PreToolUse", "session_id": self.session,
            "transcript_path": self.transcript, "tool_name": "SendMessage",
            "tool_input": {"to": AGENT, "message": "continue"},
        }
        return subprocess.run([BIN, "hook", "resume-guard"], env=self.env(retired),
                              input=json.dumps(payload), capture_output=True, text=True, timeout=BOUND)

    def stop(self, retired):
        payload = {"hook_event_name": "Stop", "session_id": self.session, "cwd": self.cwd,
                   "stop_hook_active": False}
        return subprocess.run(
            [sys.executable, os.path.join(self.plugin, "hooks", "stash-trigger")],
            input=json.dumps(payload), env=self.env(retired), cwd=self.cwd,
            capture_output=True, text=True, timeout=BOUND)


def carriers(runs):
    """The verbs whose output names a retired variable: the R-8 notice's carriers."""
    return [(a, r) for a, r in runs if any(v in r.stdout for v in RETIRED)]


def the_notice(test, runs):
    """Exactly one carrying verb output, holding exactly one systemMessage; return its text."""
    found = carriers(runs)
    test.assertEqual(len(found), 1, f"{len(found)} verbs carried R-8 text (want 1): {[a for a, _ in found]}")
    args, r = found[0]
    test.assertEqual(r.returncode, 0, r.stderr)
    out = json.loads(r.stdout)
    test.assertEqual(list(out), ["systemMessage"], f"{args}: keys {list(out)}")
    test.assertEqual(r.stdout.strip().count("\n"), 0)
    return out["systemMessage"]


def token():
    return "tok" + secrets.token_hex(8)


class RetiredVariableNoticeTests(unittest.TestCase):
    def test_scenario_a_repository_sets_the_retired_variables(self):
        # R-8 c1, c5; Scenario: a repository sets the retired variables (T21's criterion)
        # Given DS-2 naming an existing database, DS-1 `stash_stops = 3`, and
        # PUCK_RESUME_GUARD_DISABLE=1 and PUCK_STASH_DISABLE=1 exported
        sb = Sandbox(self)
        sb.write(sb.ds1, "stash_stops = 3\n")
        retired = {"PUCK_RESUME_GUARD_DISABLE": "1", "PUCK_STASH_DISABLE": "1"}
        # When the session starts (source startup)
        msg = the_notice(self, sb.session_start(retired))
        # Then one notice names both variables and both settings, and says they have no effect
        for var in retired:
            self.assertIn(var, msg)
            self.assertIn(RETIRED[var], msg)
        self.assertIn("no effect", msg)
        self.assertNotIn("PUCK_STASH_STOPS", msg)
        # And an S-G6 send is still denied
        deny = json.loads(sb.s_g6_send(retired).stdout)
        self.assertEqual(deny["hookSpecificOutput"]["permissionDecision"], "deny")
        # And stash-trigger still counts stops: Stops 1 to 3 allow, Stop 4 blocks
        results = [sb.stop(retired) for _ in range(4)]
        for r in results:
            self.assertEqual(r.returncode, 0, r.stderr)
        for r in results[:3]:
            self.assertEqual(r.stdout, "")
        self.assertEqual(json.loads(results[3].stdout).get("decision"), "block")

    def test_ea07_2_all_three_named_and_no_value_is_ever_printed(self):
        # R-8 c1: all three exported with a value; names all, never the value
        # Given all three variables exported to a per-run token, DS-2 naming a database
        sb = Sandbox(self)
        secret = token()
        retired = {v: secret for v in RETIRED}
        # When the session starts
        runs = sb.session_start(retired)
        msg = the_notice(self, runs)
        # Then it names all three variables and all three settings, and no output holds the token
        for var, setting in RETIRED.items():
            self.assertIn(var, msg)
            self.assertIn(setting, msg)
        for args, r in runs:
            self.assertNotIn(secret, r.stdout + r.stderr, f"{args}: a retired variable's value was printed")

    def test_ea07_3_default_reports_false_built_in_default_and_ds1_true_reports_true_and_path(self):
        # R-8 c2 (and the "existing install" retired-variable half)
        # Given no DS-1 and PUCK_STASH_DISABLE=1 exported
        sb = Sandbox(self)
        # When the session starts
        msg = the_notice(self, sb.session_start({"PUCK_STASH_DISABLE": "1"}))
        # Then the message holds the variable, the setting, `false` and `built-in default`
        for needle in ("PUCK_STASH_DISABLE", "stash_disable", "false", "built-in default"):
            self.assertIn(needle, msg)
        # Given DS-1 `stash_disable = true`
        sb.write(sb.ds1, "stash_disable = true\n")
        # When the session starts again
        msg = the_notice(self, sb.session_start({"PUCK_STASH_DISABLE": "1"}))
        # Then it holds `true` and DS-1's path, and no longer says built-in default
        self.assertIn("true", msg)
        self.assertIn(sb.ds1, msg)
        self.assertNotIn("built-in default", msg)

    def test_ea07_4a_source_compact_prints_no_r8_message(self):
        # R-8 c4: `source` compact with all three exported: no systemMessage
        # Given all three exported and DS-2 naming a database; control: startup carries the notice
        sb = Sandbox(self)
        retired = {v: "1" for v in RETIRED}
        the_notice(self, sb.session_start(retired, source="startup"))
        # When the session starts with source `compact`
        runs = sb.session_start(retired, source="compact")
        # Then no verb prints R-8 text
        self.assertEqual(carriers(runs), [])

    def test_ea07_4b_none_exported_prints_nothing_from_the_notice_verb(self):
        # R-8 c4: none exported, DS-2 naming an existing database: stdout empty
        # Given a control run (all three exported) that identifies the carrying verb
        sb = Sandbox(self)
        carrier_args = [a for a, _ in carriers(sb.session_start({v: "1" for v in RETIRED}))]
        self.assertEqual(len(carrier_args), 1, carrier_args)
        # When the session starts with none exported
        runs = dict((tuple(a), r) for a, r in sb.session_start({}))
        # Then the carrying verb exits 0 with empty stdout
        r = runs[tuple(carrier_args[0])]
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, "")


if __name__ == "__main__":
    unittest.main()
