# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for `refuse-until-set-up` over the built `puck` (#4814, plan T24).

Areas EA-07B, EA-13, EA-14, EA-15 and EA-16 of the puck config test plan (not in this repository),
derived from docs/specs/2026-11-19-puck-config.md (R-10, R-11 criterion 5 (model text),
R-19, R-9 criterion 6 (SessionStart half), R-15 criterion 1 (R-10 half); Scenarios "a config
exists without its database", "a bad config file during a session" and "an existing install after
the change"), with R-6, R-7 and R-16 for the unchanged behaviour the two composed runs name.

Black-box: the built `puck` and the shipped Python hooks (copied from the staged plugin tree)
are spawned as processes; only argv, environment, stdin, exit code, stdout, stderr and files are
observed. Nothing is imported. `brain` is a stand-in script that logs its argv.

Source read: none of the product source. Read, and why:
  * plugin hooks/hooks.json (the staged copy): the registered `puck hook` verbs on SessionStart,
    because test-plan G-B2 says the notice verb is not hard-coded: every registered verb is run
    on the same payload and R-10 is asserted on whichever verb's output carries `brain-not-set-up`;
  * the layout of the staged plugin tree (hooks/, scripts/, bin/puck, bin/brain), as the sibling
    test_stash_trigger.py already did;
  * sibling edge files for the `brain` stand-in wire shape (test_stash_trigger.py), the S-G6 meta
    fixture (test_resume_guard.py) and the `claude` stand-in contract (test_home_main.py).
Spec gaps this file works around (reported): the spec does not spell the `brain` stand-in's wire
shape; R-19 does not name the arguments a refused command accepts (test-plan G-B4: `merge land`
and `retro draw --base <rev>` stand for the class); the S-G1 fixture is the sibling spec's row.

Secrets: none carried. Paths are generated per run.

Run:
  just stage-plugin
  uv python install --no-config --no-bin 3.12
  PUCK_EDGE_BIN=<plugin>/bin/puck PUCK_EDGE_PLUGIN_DIR=<plugin> \
  PUCK_EDGE_FAKE_CLAUDE=<target>/release/fake-claude uv run --no-config --no-project \
    --python "$(uv python find --no-config --system --managed-python '>=3.12')" \
    tests/edge/puck_config/test_refuse_until_set_up.py
PUCK_EDGE_PLUGIN_DIR defaults to PUCK_EDGE_PLUGIN_SRC, then to this repository's plugin-public/.
PUCK_EDGE_FAKE_CLAUDE defaults to `fake-claude` beside PUCK_EDGE_BIN.
"""

import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

BIN_VAR = "PUCK_EDGE_BIN"
PLUGIN_VAR = "PUCK_EDGE_PLUGIN_DIR"
PLUGIN_SRC_VAR = "PUCK_EDGE_PLUGIN_SRC"
FAKE_VAR = "PUCK_EDGE_FAKE_CLAUDE"
BOUND = 10  # seconds, per spawn
GENERATED_EXPECTATION_VARS = ("TRYCMD", "INSTA_UPDATE", "UPDATE_EXPECT", "UPDATE_SNAPSHOTS")
BIN = ""
PLUGIN = ""
FAKE = ""
SESSION_START_VERBS = []  # argv tails (after puck) of registered SessionStart `puck hook` entries
AGENT = "a1b2c3d4e5f6a7b8c"
FIXED_SENTENCE = "Run no brain command until then, and do not try to set brain up yourself: tell the person."

# R-11 criterion 5's seven patterns, each with the canned string the spec says it matches, in order.
R11_PATTERNS = [
    (r"(^|[\s\"'(=:])/[^\s/]", "/tmp/x"),
    (r"brain\.toml", "brain.toml"),
    (r"home\.toml", "home.toml"),
    (r"\.config", "~/.config"),
    (r"config setup", "config setup"),
    (r"puck config", "puck config"),
    (r"\$?\b[A-Z][A-Z0-9_]{2,}\b", "BRAIN_DB_PATH"),
]

STANDIN = """#!/bin/sh
printf '%s\\n' "$*" >> '{log}'
case "$*" in
  *"carrier root show"*) printf '{{"path": "%s"}}\\n' "$PWD" ;;
  *"carrier get"*) printf '{{"path": "carrier/standin.md"}}\\n' ;;
  *) printf '{{}}\\n' ;;
esac
exit 0
"""


def setUpModule():
    global BIN, PLUGIN, FAKE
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
    default = os.path.join(here, "..", "..", "..", "plugin-public")
    PLUGIN = os.path.realpath(os.environ.get(PLUGIN_VAR) or os.environ.get(PLUGIN_SRC_VAR) or default)
    for rel in ("hooks/hooks.json", "hooks/stash-trigger", "hooks/stash-load", "hooks/task-load"):
        if not os.path.isfile(os.path.join(PLUGIN, rel)):
            raise RuntimeError(f"{PLUGIN_VAR}: {rel} is missing under {PLUGIN!r}: the plugin tree is missing")
    fake = os.environ.get(FAKE_VAR) or os.path.join(os.path.dirname(BIN), "fake-claude")
    if not os.path.isfile(fake) or not os.access(fake, os.X_OK):
        raise RuntimeError(f"{FAKE_VAR}={fake!r} is not an executable file: the claude stand-in is missing")
    FAKE = fake
    with open(os.path.join(PLUGIN, "hooks", "hooks.json"), encoding="utf-8") as f:
        hooks = json.load(f)
    for group in hooks["hooks"]["SessionStart"]:
        for h in group["hooks"]:
            args = h.get("args") or []
            if h.get("command", "").endswith("/bin/puck") and args[:1] == ["hook"]:
                SESSION_START_VERBS.append(args)
    if not SESSION_START_VERBS:
        raise RuntimeError("hooks.json registers no `puck hook` entry on SessionStart")


def snapshot(*dirs):
    """The set of every path under each directory, relative to it, files and directories alike."""
    seen = set()
    for d in dirs:
        for dirpath, dirnames, filenames in os.walk(d):
            for name in dirnames + filenames:
                seen.add((d, os.path.relpath(os.path.join(dirpath, name), d)))
    return seen


class Sandbox:
    """Fresh HOME, TMPDIR and a git repository cwd, plus a copied plugin tree whose `bin/brain`
    is a logging stand-in. All under one realpath'd temp root."""

    def __init__(self, test):
        self.test = test
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="puck-edge-"))
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.home = os.path.join(self.root, "home")
        self.tmp = os.path.join(self.root, "tmp")
        self.cwd = os.path.join(self.root, "project")
        self.plugin = os.path.join(self.root, "plugin")
        self.brain_log = os.path.join(self.root, "brain.log")
        self.fakes = os.path.join(self.root, "fakes")
        self.claude_log = os.path.join(self.root, "claude.log")
        for d in (self.home, self.tmp, self.cwd, self.plugin, self.fakes, os.path.join(self.plugin, "bin")):
            os.mkdir(d)
        for sub in ("hooks", "scripts"):
            shutil.copytree(os.path.join(PLUGIN, sub), os.path.join(self.plugin, sub),
                            ignore=shutil.ignore_patterns("__pycache__"))
        self.puck = os.path.join(self.plugin, "bin", "puck")
        shutil.copy(BIN, self.puck)
        brain = os.path.join(self.plugin, "bin", "brain")
        with open(brain, "w", encoding="utf-8") as f:
            f.write(STANDIN.format(log=self.brain_log))
        os.chmod(brain, os.stat(brain).st_mode | stat.S_IXUSR)
        open(self.brain_log, "w").close()
        shutil.copy(FAKE, os.path.join(self.fakes, "claude"))
        self.ds1 = os.path.join(self.home, ".config", "puck", "home.toml")
        self.ds2 = os.path.join(self.home, ".config", "puck", "brain.toml")
        self.db = os.path.join(self.root, "brain.db")
        self.session = "edge-session-" + os.path.basename(self.root).replace("_", "-")
        self.git(self.cwd, "init", "-q", "-b", "main")
        self.git(self.cwd, "commit", "-q", "--allow-empty", "-m", "init")
        # S-G6 meta file for a removed-worktree subagent (sub-agent spec R1 and row S-G6)
        meta_dir = os.path.join(self.root, "transcripts", self.session, "subagents")
        os.makedirs(meta_dir)
        with open(os.path.join(meta_dir, f"agent-{AGENT}.meta.json"), "w", encoding="utf-8") as f:
            json.dump({"worktreeCleanlyRemoved": True}, f)
        self.transcript = os.path.join(self.root, "transcripts", f"{self.session}.jsonl")

    # --- fixtures -------------------------------------------------------------------------

    def git(self, cwd, *args):
        env = {"HOME": self.home, "PATH": "/usr/bin:/bin"}
        r = subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args],
            cwd=cwd, env=env, capture_output=True, text=True, timeout=BOUND)
        if r.returncode != 0:
            raise RuntimeError(f"git {args}: {r.stderr}")
        return r.stdout.strip()

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def set_up(self):
        """DS-2 naming an existing regular file as the database."""
        open(self.db, "w").close()
        self.write(self.ds2, f'[database]\npath = "{self.db}"\n')

    def missing_db(self):
        """DS-2 naming a path where nothing exists; returns that path."""
        path = os.path.join(self.root, "nowhere", "brain.db")
        self.write(self.ds2, f'[database]\npath = "{path}"\n')
        return path

    def brain_calls(self):
        with open(self.brain_log, encoding="utf-8") as f:
            return f.read()

    def landing_repo(self):
        """A repository whose branch `feat` is one commit ahead of `main`; returns (path, main sha)."""
        repo = os.path.join(self.root, "landrepo")
        os.mkdir(repo)
        self.git(repo, "init", "-q", "-b", "main")
        self.git(repo, "commit", "-q", "--allow-empty", "-m", "base")
        self.git(repo, "checkout", "-q", "-b", "feat")
        self.git(repo, "commit", "-q", "--allow-empty", "-m", "feature work")
        self.git(repo, "checkout", "-q", "main")
        return repo, self.git(repo, "rev-parse", "main")

    # --- spawns ---------------------------------------------------------------------------

    def env(self, extra=None):
        env = {"HOME": self.home, "TMPDIR": self.tmp, "PATH": "/usr/bin:/bin"}
        env.update(extra or {})
        return env

    def run(self, args, stdin=None, extra=None, cwd=None, exe=None):
        return subprocess.run(
            [exe or self.puck, *args], env=self.env(extra), cwd=cwd or self.cwd,
            input=stdin, stdin=subprocess.DEVNULL if stdin is None else None,
            capture_output=True, text=True, timeout=BOUND)

    def session_payload(self, source="startup", **extra):
        payload = {"hook_event_name": "SessionStart", "session_id": self.session, "cwd": self.cwd}
        if source is not None:
            payload["source"] = source
        payload.update(extra)
        return json.dumps(payload)

    def verb(self, args, stdin, extra=None, exe=None):
        return self.run(args, stdin=stdin, extra=extra, exe=exe)

    def python_hook(self, name, payload, extra=None):
        return subprocess.run(
            [sys.executable, os.path.join(self.plugin, "hooks", name)], input=payload,
            env=self.env(extra), cwd=self.cwd, capture_output=True, text=True, timeout=BOUND)

    def session_start_all(self, payload, extra=None):
        """Every registered SessionStart `puck hook` verb and both Python load hooks on one payload.
        Returns [(label, result)]."""
        runs = [(" ".join(a), self.verb(a, payload, extra)) for a in SESSION_START_VERBS]
        for name in ("stash-load", "task-load"):
            runs.append((name, self.python_hook(name, payload, extra)))
        return runs

    def s_g6_send(self):
        return self.verb(["hook", "resume-guard"], json.dumps({
            "hook_event_name": "PreToolUse", "session_id": self.session,
            "transcript_path": self.transcript, "tool_name": "SendMessage",
            "tool_input": {"to": AGENT, "message": "continue"}}))

    def stop(self, extra=None):
        return self.python_hook("stash-trigger", json.dumps({
            "hook_event_name": "Stop", "session_id": self.session, "cwd": self.cwd,
            "stop_hook_active": False}), extra)

    def home_main(self, extra=None):
        env = self.env({"PATH": f"{self.fakes}:/usr/bin:/bin", "FAKE_CLAUDE_LOG": self.claude_log})
        env.update(extra or {})
        return subprocess.run([self.puck, "home", "main"], env=env, cwd=self.cwd,
                              capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=BOUND)


def carriers(runs):
    """The runs whose stdout holds `brain-not-set-up`: R-10's carrier(s)."""
    return [(label, r) for label, r in runs if "brain-not-set-up" in r.stdout]


def the_notice(test, runs):
    """Exactly one carrying run, exit 0, stdout one JSON object; return (label, parsed)."""
    found = carriers(runs)
    test.assertEqual(len(found), 1, f"{len(found)} SessionStart entries carried R-10 text (want 1): "
                                    f"{[label for label, _ in found]}")
    label, r = found[0]
    test.assertEqual(r.returncode, 0, r.stderr)
    test.assertEqual(r.stdout.strip().count("\n"), 0, r.stdout)
    return label, json.loads(r.stdout)


def carrier_args(sb):
    """The argv of the `puck hook` verb that carries R-10 (found by a no-DS-2 control run)."""
    runs = [(a, sb.verb(a, sb.session_payload())) for a in SESSION_START_VERBS]
    found = [a for a, r in runs if "brain-not-set-up" in r.stdout]
    if len(found) != 1:
        raise AssertionError(f"{len(found)} `puck hook` SessionStart verbs carry R-10 on no DS-2 (want 1): {found}")
    return found[0]


def setup_command_path(msg):
    m = re.search(r"'?(/[^'\s]+)'? config setup", msg)
    if not m:
        raise AssertionError(f"no `<absolute path> config setup` in {msg!r}")
    return m.group(1)


def model_text_clean(test, text):
    """R-11 criterion 5's model-text bar: the seven patterns, after the canned-string control."""
    for pat, canned in R11_PATTERNS:
        test.assertIsNotNone(re.search(pat, canned), f"control: {pat!r} must match {canned!r}")
    for pat, _ in R11_PATTERNS:
        test.assertIsNone(re.search(pat, text), f"{pat!r} matched model text {text!r}")


def read_bytes(path):
    with open(path, "rb") as f:
        return f.read()


def show_rows(stdout):
    rows = {}
    for line in stdout.splitlines():
        key, value, source = line.split("\t")
        rows[key] = (value, source)
    return rows


class SessionStartNoticeTests(unittest.TestCase):
    def test_ea07b_1_no_ds2_one_person_notice_and_one_model_line(self):
        # R-10 criteria 1 and 2, T24 criterion 1
        # Given no DS-2 and a startup SessionStart with a non-empty session_id
        sb = Sandbox(self)
        # When every registered SessionStart verb and load hook runs on it
        label, out = the_notice(self, sb.session_start_all(sb.session_payload("startup")))
        # Then one entry printed one systemMessage and one additionalContext holding brain-not-set-up
        self.assertEqual(sorted(out), ["hookSpecificOutput", "systemMessage"], label)
        msg = out["systemMessage"]
        ctx = out["hookSpecificOutput"]["additionalContext"]
        self.assertEqual(out["hookSpecificOutput"]["hookEventName"], "SessionStart")
        self.assertIn("brain-config-absent", msg)
        self.assertIn("brain-not-set-up", ctx)
        self.assertIn("brain-config-absent", ctx)
        self.assertIn(FIXED_SENTENCE, ctx)
        # And the message names R-19's exempt list and gives the setup command as the absolute
        # path of the puck binary under test followed by `config setup`
        for name in ("puck config show", "hook-state", "puck status", "puck home",
                     "puck floor check", "--help", "--version"):
            self.assertIn(name, msg)
        path = setup_command_path(msg)
        self.assertTrue(os.path.isabs(path), path)
        self.assertTrue(os.path.samefile(path, sb.puck), f"{path} is not the binary under test {sb.puck}")

    def test_ea07b_2_compact_prints_the_model_line_and_no_person_notice(self):
        # R-10 criterion 2 (compact)
        # Given no DS-2
        sb = Sandbox(self)
        args = carrier_args(sb)
        # When a SessionStart with source `compact` reaches the carrying verb
        r = sb.verb(args, sb.session_payload("compact"))
        # Then it prints the additionalContext and no systemMessage
        self.assertEqual(r.returncode, 0, r.stderr)
        out = json.loads(r.stdout)
        self.assertEqual(list(out), ["hookSpecificOutput"])
        self.assertIn("brain-not-set-up", out["hookSpecificOutput"]["additionalContext"])

    def test_ea07b_3_set_up_prints_nothing(self):
        # R-10 criterion 2 (set up)
        # Given no DS-2 first, to find the carrying verb, then DS-2 naming an existing database
        sb = Sandbox(self)
        args = carrier_args(sb)
        sb.set_up()
        # When a startup SessionStart reaches that verb
        r = sb.verb(args, sb.session_payload("startup"))
        # Then stdout is empty
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, "")

    def test_ea07b_5_a_payload_without_a_session_id_object_prints_no_notice(self):
        # R-10 criterion 3
        # Given no DS-2
        sb = Sandbox(self)
        args = carrier_args(sb)
        # When the carrying verb gets stdin that is not JSON
        r = sb.verb(args, "not json at all")
        # Then it prints no R-10 text
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn("brain-not-set-up", r.stdout)
        # And a well-formed payload prints it (the control)
        control = sb.verb(args, json.dumps({"session_id": "s", "source": "startup"}))
        self.assertIn("brain-not-set-up", control.stdout)

    def test_ea07b_6_a_bad_ds2_names_the_line_number_and_not_the_offending_text(self):
        # R-9 criterion 6 (SessionStart half)
        # Given DS-2 whose lines 1 to 1000 are comments and line 1001 is an unterminated string
        sb = Sandbox(self)
        sb.write(sb.ds2, "# comment\n" * 1000 + 'path = "zqxj-line-token\n')
        # When a startup SessionStart runs
        _, out = the_notice(self, sb.session_start_all(sb.session_payload("startup")))
        # Then the systemMessage holds 1001 and not the token
        self.assertIn("brain-config-unparseable", out["systemMessage"])
        self.assertIn("1001", out["systemMessage"])
        self.assertNotIn("zqxj-line-token", out["systemMessage"])
        self.assertNotIn("zqxj-line-token", out["hookSpecificOutput"]["additionalContext"])

    def test_ea07b_7_the_setup_command_names_the_symlink_target(self):
        # R-15 criterion 1 (R-10 half)
        # Given no DS-2 and puck run through a symlink in another directory
        sb = Sandbox(self)
        args = carrier_args(sb)
        other = os.path.join(sb.root, "elsewhere")
        os.mkdir(other)
        link = os.path.join(other, "puck")
        os.symlink(sb.puck, link)
        # When the carrying verb runs through the link
        r = sb.verb(args, sb.session_payload("startup"), exe=link)
        # Then the setup command names the target's path, not the link's
        path = setup_command_path(json.loads(r.stdout)["systemMessage"])
        self.assertEqual(os.path.realpath(path), sb.puck)
        self.assertNotEqual(path, link)

    def test_ea07b_8_the_notice_writes_nothing(self):
        # R-10 criterion 4
        # Given no DS-2 and a snapshot of HOME, TMPDIR and the cwd
        sb = Sandbox(self)
        before = snapshot(sb.home, sb.tmp, sb.cwd)
        # When the SessionStart runs
        the_notice(self, sb.session_start_all(sb.session_payload("startup")))
        # Then no DS-2 and no file anywhere in those trees exists that did not exist before
        self.assertFalse(os.path.exists(sb.ds2))
        self.assertEqual(snapshot(sb.home, sb.tmp, sb.cwd), before)


class MissingDatabaseTests(unittest.TestCase):
    def test_a_config_exists_without_its_database_across_every_surface(self):
        # Scenario: a config exists without its database; R-10, R-11 c5, R-19 (T24 criterion 4)
        # Given DS-2 naming a missing path, brain stand-in beside puck, and a landable branch
        sb = Sandbox(self)
        missing = sb.missing_db()
        repo, main_sha = sb.landing_repo()
        before = snapshot(sb.home, sb.tmp, sb.cwd, repo)
        # When a session starts
        _, out = the_notice(self, sb.session_start_all(sb.session_payload("startup")))
        msg, ctx = out["systemMessage"], out["hookSpecificOutput"]["additionalContext"]
        # Then the person's notice names database-not-found, the path and the setup command
        self.assertIn("database-not-found", msg)
        self.assertIn(missing, msg)
        cmd_path = setup_command_path(msg)
        self.assertTrue(os.path.samefile(cmd_path, sb.puck))
        # And the model's line holds database-not-found and neither the path nor the command,
        # and matches none of R-11's seven patterns
        self.assertIn("database-not-found", ctx)
        self.assertIn(FIXED_SENTENCE, ctx)
        self.assertNotIn(missing, ctx)
        self.assertNotIn(cmd_path, ctx)
        model_text_clean(self, ctx.replace(FIXED_SENTENCE, ""))
        # When the model runs `puck status`
        status = sb.run(["status"])
        # Then it prints UNMEASURED lines ending brain-not-set-up: database-not-found, and exits 3
        unmeasured = [ln for ln in status.stdout.splitlines() if ln.startswith("UNMEASURED ")]
        brain_lines = [ln for ln in unmeasured if "brain-not-set-up" in ln]
        self.assertTrue(brain_lines, status.stdout)
        for ln in brain_lines:
            self.assertTrue(ln.endswith("brain-not-set-up: database-not-found"), ln)
        self.assertEqual(status.returncode, 3, status.stderr)
        # When the model runs `puck merge land` with arguments it accepts
        land = sb.run(["merge", "land", "--repo", repo, "--branch", "feat", "--as-is"])
        # Then it exits 1 with nothing on stdout and exactly the one stderr line
        self.assertEqual(land.returncode, 1, land.stderr)
        self.assertEqual(land.stdout, "")
        self.assertEqual(land.stderr, "brain-not-set-up: database-not-found\n")
        # And no puck surface ran brain, the branch was not landed, and no file appeared
        self.assertEqual(sb.brain_calls(), "")
        self.assertEqual(sb.git(repo, "rev-parse", "main"), main_sha)
        self.assertFalse(os.path.exists(missing))
        self.assertFalse(os.path.exists(os.path.dirname(missing)))
        self.assertEqual(snapshot(sb.home, sb.tmp, sb.cwd, repo), before)


class RefusedCommandTests(unittest.TestCase):
    def test_ea13_1_retro_draw_with_a_missing_database_prints_only_the_refusal_line(self):
        # R-11 c1, c5 (retro half); R-19
        # Given DS-2 naming a missing path, a git cwd and a brain stand-in
        sb = Sandbox(self)
        missing = sb.missing_db()
        rev = sb.git(sb.cwd, "rev-parse", "HEAD")
        # When `puck retro draw --base <rev>` runs with valid arguments
        r = sb.run(["retro", "draw", "--base", rev])
        # Then exit 1, empty stdout, stderr exactly the one line, brain never run, no file at the path
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertEqual(r.stderr, "brain-not-set-up: database-not-found\n")
        self.assertEqual(sb.brain_calls(), "")
        self.assertFalse(os.path.exists(missing))

    def test_ea13_2_retro_draw_with_a_database_is_not_refused(self):
        # R-11 c2 (the control)
        # Given DS-2 naming an existing regular file
        sb = Sandbox(self)
        sb.set_up()
        rev = sb.git(sb.cwd, "rev-parse", "HEAD")
        # When the same command runs
        r = sb.run(["retro", "draw", "--base", rev])
        # Then stderr holds no brain-not-set-up
        self.assertNotIn("brain-not-set-up", r.stderr)

    def test_ea14_1_merge_land_with_no_ds2_exits_1_with_the_one_line(self):
        # R-19 criterion 3, T24 criterion 2
        # Given no DS-2, a fresh git cwd, stdin /dev/null and a branch that could be landed
        sb = Sandbox(self)
        repo, main_sha = sb.landing_repo()
        # When `puck merge land` runs with arguments it accepts
        r = sb.run(["merge", "land", "--repo", repo, "--branch", "feat", "--as-is"])
        # Then exit 1, empty stdout, stderr exactly the line and a newline, and nothing landed
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertEqual(r.stderr, "brain-not-set-up: brain-config-absent\n")
        self.assertEqual(sb.git(repo, "rev-parse", "main"), main_sha)
        self.assertFalse(os.path.exists(sb.ds2))

    def test_ea14_2_merge_land_with_a_database_is_not_refused(self):
        # R-19 criterion 3 (the control)
        # Given DS-2 naming an existing regular file
        sb = Sandbox(self)
        sb.set_up()
        repo, _ = sb.landing_repo()
        # When the same run happens
        r = sb.run(["merge", "land", "--repo", repo, "--branch", "feat", "--as-is"])
        # Then stderr does not hold brain-not-set-up
        self.assertNotIn("brain-not-set-up", r.stderr)

    def test_ea14_4_help_and_version_answer_with_no_ds2(self):
        # R-19 criterion 4
        # Given no DS-2
        sb = Sandbox(self)
        # When --help, --version and `merge --help` run
        for args in (["--help"], ["--version"], ["merge", "--help"]):
            r = sb.run(args)
            # Then each exits 0
            self.assertEqual(r.returncode, 0, f"{args}: {r.stderr}")
            self.assertNotIn("brain-not-set-up", r.stderr)

    def test_ea14_5_floor_check_is_exempt_and_merge_land_is_the_control(self):
        # R-19 criterion 5
        # Given no DS-2 and a git cwd
        sb = Sandbox(self)
        # When `puck floor check` runs
        r = sb.run(["floor", "check"])
        # Then it prints at least one FLOOR line and neither stream holds brain-not-set-up
        self.assertTrue([ln for ln in r.stdout.splitlines() if ln.startswith("FLOOR ")], r.stdout + r.stderr)
        self.assertNotIn("brain-not-set-up", r.stdout)
        self.assertNotIn("brain-not-set-up", r.stderr)
        # And merge land in the same environment prints it (the control)
        repo, _ = sb.landing_repo()
        c = sb.run(["merge", "land", "--repo", repo, "--branch", "feat", "--as-is"])
        self.assertIn("brain-not-set-up", c.stderr)


class RefusedHookTests(unittest.TestCase):
    def test_ea15_1_a_registered_hook_with_no_ds2_exits_0_silent_and_runs_nothing(self):
        # R-19 criterion 6, T24 criterion 3
        # Given no DS-2, a brain stand-in beside puck, a git cwd and a snapshot of HOME, TMPDIR, cwd
        sb = Sandbox(self)
        before = snapshot(sb.home, sb.tmp, sb.cwd)
        # When `puck hook retro-opening` gets a SessionStart payload
        r = sb.verb(["hook", "retro-opening"], sb.session_payload("startup"))
        # Then exit 0, empty stdout, no brain call and no file created
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertEqual(sb.brain_calls(), "")
        self.assertEqual(snapshot(sb.home, sb.tmp, sb.cwd), before)

    def test_ea15_2_the_same_hook_with_a_database_reaches_brain(self):
        # R-19 criterion 6 (the control)
        # Given DS-2 naming an existing database
        sb = Sandbox(self)
        sb.set_up()
        # When the same hook runs
        r = sb.verb(["hook", "retro-opening"], sb.session_payload("startup"))
        # Then a brain call is logged
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotEqual(sb.brain_calls().strip(), "", "the brain stand-in was never called")

    def _close_mark(self, sb):
        payload = json.dumps({"hook_event_name": "PreToolUse", "session_id": sb.session,
                              "tool_name": "Skill", "tool_input": {"skill": "puck:end-session"}})
        digest = hashlib.sha256(sb.session.encode("utf-8")).hexdigest()[:16]
        return sb.verb(["hook", "close-mark"], payload), os.path.join(sb.tmp, f"puck-close-{digest}")

    def test_ea15_3_close_mark_writes_no_marker_with_no_ds2(self):
        # R-19 criterion 6 (close-mark)
        # Given no DS-2
        sb = Sandbox(self)
        # When close-mark gets the end-session Skill payload
        r, marker = self._close_mark(sb)
        # Then exit 0, empty stdout, no marker under TMPDIR
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, "")
        self.assertFalse(os.path.exists(marker))

    def test_ea15_3_close_mark_writes_its_marker_when_set_up(self):
        # R-19 criterion 6 (the control)
        # Given DS-2 naming an existing database
        sb = Sandbox(self)
        sb.set_up()
        # When the same payload arrives
        r, marker = self._close_mark(sb)
        # Then the marker exists
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.path.exists(marker), f"no marker at {marker}: {os.listdir(sb.tmp)}")


class ExemptClassTests(unittest.TestCase):
    def test_ea16_1_puck_home_launches_with_no_ds2(self):
        # R-19 criterion 7, R-16
        # Given no DS-2 and DS-1 `maintain_project_working_dir = true`
        sb = Sandbox(self)
        sb.write(sb.ds1, "maintain_project_working_dir = true\n")
        # When `puck home main` runs against the claude stand-in
        r = sb.home_main()
        # Then it launched with the variable, exit 0
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn("brain-not-set-up", r.stderr)
        with open(sb.claude_log, encoding="utf-8") as f:
            self.assertIn("maintain_env=1", f.read().splitlines())

    def test_ea16_2_resume_guard_still_denies_with_a_missing_database(self):
        # R-19 criterion 7, R-7
        # Given DS-2 naming a missing path
        sb = Sandbox(self)
        sb.missing_db()
        # When resume-guard gets an S-G1 payload (no tool_name)
        r = sb.verb(["hook", "resume-guard"], json.dumps(
            {"hook_event_name": "PreToolUse", "session_id": sb.session, "tool_input": {}}))
        # Then it denies with payload-shape
        self.assertEqual(r.returncode, 0, r.stderr)
        hso = json.loads(r.stdout)["hookSpecificOutput"]
        self.assertEqual(hso["permissionDecision"], "deny")
        self.assertIn("payload-shape", hso["permissionDecisionReason"])


class ComposedScenarioTests(unittest.TestCase):
    def test_a_bad_config_file_during_a_session(self):
        # Scenario: a bad config file during a session (T24 criterion 5); R-6, R-7, R-16
        # Given DS-1 `resume_guard_disable = true` and `stash_stops = "x"`, and DS-2 set up
        sb = Sandbox(self)
        sb.set_up()
        sb.write(sb.ds1, 'resume_guard_disable = true\nstash_stops = "x"\n')
        # When the session stops twice
        first, second = sb.stop(), sb.stop()
        # Then the first is allowed with one systemMessage naming stash_stops, the second silent
        self.assertEqual(first.returncode, 0, first.stderr)
        out = json.loads(first.stdout)
        self.assertEqual(list(out), ["systemMessage"], first.stdout)
        self.assertIn("stash_stops", out["systemMessage"])
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(second.stdout, "")
        # When a SendMessage to a removed-worktree subagent is attempted
        send = sb.s_g6_send()
        # Then it is denied despite the true
        self.assertEqual(send.returncode, 0, send.stderr)
        self.assertEqual(json.loads(send.stdout)["hookSpecificOutput"]["permissionDecision"], "deny")
        # When `puck home main` runs
        home = sb.home_main()
        # Then it exits 2 home-config-invalid naming stash_stops, without launching
        self.assertEqual(home.returncode, 2, home.stderr)
        first_line = home.stderr.splitlines()[0]
        self.assertTrue(first_line.startswith("home-config-invalid:"), first_line)
        self.assertIn("stash_stops", first_line)
        self.assertFalse(os.path.exists(sb.claude_log))

    def test_existing_install_after_the_change(self):
        # Scenario: an existing install after the change (T24 criterion 6)
        # Given DS-1 with maintain_project_working_dir and stash_disable true; DS-2 naming an
        # existing database, with [file].root and comments; the retired variable still exported
        sb = Sandbox(self)
        sb.write(sb.ds1, "maintain_project_working_dir = true\nstash_disable = true\n")
        open(sb.db, "w").close()
        files = os.path.join(sb.root, "files")
        sb.write(sb.ds2, f'# brain config\n[database]\npath = "{sb.db}"\n\n# docs\n[file]\nroot = "{files}"\n')
        ds2_before = read_bytes(sb.ds2)
        retired = {"PUCK_STASH_DISABLE": "1"}
        # When a session starts
        runs = sb.session_start_all(sb.session_payload("startup"), retired)
        # Then no brain notice is printed anywhere
        for label, r in runs:
            self.assertNotIn("brain-not-set-up", r.stdout, label)
        # And one retired-variable notice names PUCK_STASH_DISABLE and `stash_disable` `true` from DS-1
        found = [(label, r) for label, r in runs if "PUCK_STASH_DISABLE" in r.stdout]
        self.assertEqual(len(found), 1, [label for label, _ in found])
        notice = json.loads(found[0][1].stdout)
        self.assertEqual(list(notice), ["systemMessage"])
        self.assertIn("stash_disable", notice["systemMessage"])
        self.assertIn("true", notice["systemMessage"])
        self.assertIn(sb.ds1, notice["systemMessage"])
        # When `puck config show` runs
        show = sb.run(["config", "show"], extra=retired)
        # Then it lists four rows, two from DS-1 and two from the built-in default
        self.assertEqual(show.returncode, 0, show.stderr)
        rows = show_rows(show.stdout)
        self.assertEqual(len(rows), 4, show.stdout)
        self.assertEqual(rows["maintain_project_working_dir"], ("true", sb.ds1))
        self.assertEqual(rows["stash_disable"], ("true", sb.ds1))
        others = [v for k, v in rows.items() if k not in ("maintain_project_working_dir", "stash_disable")]
        self.assertEqual([src for _, src in others], ["built-in default", "built-in default"])
        # When `puck home main` launches
        home = sb.home_main(retired)
        # Then the launch got CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1
        self.assertEqual(home.returncode, 0, home.stderr)
        self.assertIn(f"launch-env: CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1 ({sb.ds1})", home.stderr.splitlines())
        with open(sb.claude_log, encoding="utf-8") as f:
            self.assertIn("maintain_env=1", f.read().splitlines())
        # And the auto-stash stays off: five Stops allow silently and make no brain call
        # (the session-start load hooks logged their own calls above; count only the Stops)
        open(sb.brain_log, "w").close()
        for _ in range(5):
            stop = sb.stop(retired)
            self.assertEqual(stop.returncode, 0, stop.stderr)
            self.assertEqual(stop.stdout, "")
        self.assertEqual(sb.brain_calls(), "")
        # And DS-2 is unchanged
        self.assertEqual(read_bytes(sb.ds2), ds2_before)


if __name__ == "__main__":
    unittest.main()
