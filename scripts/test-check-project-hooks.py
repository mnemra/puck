#!/usr/bin/env python3
"""test-check-project-hooks — seeded-violation suite for scripts/check-project-hooks.py (#3994, #3992).

A check that cannot fail is not a check: every case below builds a fixture root,
points the gate at it via CHECK_PROJECT_HOOKS_ROOT, and asserts the gate's exit
and the reason it names. Case 0 is the positive control — the real repo is green.
"""

from __future__ import annotations

import copy
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent
GATE = REPO_ROOT / "scripts" / "check-project-hooks.py"
REAL_PLUGIN = json.loads((REPO_ROOT / "plugin-public" / "hooks" / "hooks.json").read_text(encoding="utf-8"))


def without(event: str, args: list[str]) -> dict:
    """The real plugin hooks.json with the hook running `args` under `event` removed."""
    doc = copy.deepcopy(REAL_PLUGIN)
    for matcher in doc["hooks"][event]:
        matcher["hooks"] = [h for h in matcher["hooks"] if h.get("args") != args]
    return doc


def with_extra(event: str, hook: dict) -> dict:
    doc = copy.deepcopy(REAL_PLUGIN)
    doc["hooks"][event].append({"hooks": [hook]})
    return doc


def edited(event: str, match_args: list[str], **changes: object) -> dict:
    doc = copy.deepcopy(REAL_PLUGIN)
    for matcher in doc["hooks"][event]:
        for hook in matcher["hooks"]:
            if hook.get("args") == match_args:
                hook.update(changes)
    return doc


def run_gate(settings: dict | str | None, plugin: dict | str | None) -> subprocess.CompletedProcess[str]:
    with tempfile.TemporaryDirectory(prefix="test-check-project-hooks-") as tmp:
        root = Path(tmp)
        if settings is not None:
            (root / ".claude").mkdir()
            (root / ".claude" / "settings.json").write_text(settings if isinstance(settings, str) else json.dumps(settings), encoding="utf-8")
        if plugin is not None:
            (root / "plugin-public" / "hooks").mkdir(parents=True)
            (root / "plugin-public" / "hooks" / "hooks.json").write_text(plugin if isinstance(plugin, str) else json.dumps(plugin), encoding="utf-8")
        env = dict(os.environ, CHECK_PROJECT_HOOKS_ROOT=str(root))
        return subprocess.run([sys.executable, str(GATE)], capture_output=True, text=True, env=env, timeout=HARNESS_WALL_CLOCK_SECONDS)


def expect(name: str, res: subprocess.CompletedProcess[str], code: int, needle: str) -> int:
    ok = res.returncode == code and needle in (res.stdout + res.stderr)
    print(f"{'ok  ' if ok else 'FAIL'} {name} (exit {res.returncode}, wanted {code}, needle {needle!r})")
    if not ok:
        print(f"     stdout={res.stdout!r} stderr={res.stderr!r}")
    return 0 if ok else 1


DRIFT = ["upstream", "drift"]
RECLAIM = ["hook", "reclaim-agent-target"]
RETRO = ["hook", "retro-opening"]
RESUME = ["hook", "resume-guard"]
GUARD_OFF = ["hook", "guard-off-notice"]
CLOSE_MARK = ["hook", "close-mark"]
CLOSE_VERDICT = ["hook", "close-verdict"]
REVIEW = ["hook", "review-model-guard"]
RETIRED = ["hook", "retired-variable-notice"]
HISTORY = ["hook", "history-guard"]
PUCK = "${CLAUDE_PLUGIN_ROOT}/bin/puck"
# #4142 R2/R3: `puck hook resume-guard` and `puck hook guard-off-notice` join the three (5).
# #4129 R5/R6 add `close-mark` under TWO events and `close-verdict` under Stop (R7 is retired,
# spec D-6), so len(REQUIRED) was 8; #4589 adds `review-model-guard` (PreToolUse, matcher Agent), so it is 9: the count the gate prints. "The needle changes per
# delivery" (spec R2). The needle stops at "plugin hooks": the tail of the gate's sentence is
# the implementer's wording ("once each" is false of a verb registered twice).
# #4814 R-6 (T12): `stash-trigger` on `SessionEnd`, a python shell-form entry, makes it 10.
# #4814 R-8 (T20): `retired-variable-notice` on SessionStart makes it 11.
# #5094: `history-guard` on PreToolUse (matcher Edit|Write) makes it 12.
OK = "12 plugin hooks"
STASH_COMMAND = 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/stash-trigger"'
STASH_SESSION_END = {"type": "command", "command": STASH_COMMAND, "timeout": 1}
RECLAIM_FLOOR = 90  # mirrors RECLAIM_MIN_TIMEOUT in check-project-hooks.py; a test fixture value, not a spawn bound


def _good() -> dict:
    """The plugin hooks.json AS THE SPEC REGISTERS IT after #4142 (R2, R3): the real file plus
    `PreToolUse`/`SendMessage` `puck hook resume-guard` (exec form, timeout 10, onFailure
    "block") and `SessionStart` `puck hook guard-off-notice` (no matcher, timeout 10), each
    added only if the real file does not carry it yet. Built here, not read from the
    implementer's edit, so the seeds below can fail for the reason they name before that edit
    lands, and the spec's registration is pinned independently of it."""
    doc = copy.deepcopy(REAL_PLUGIN)
    present = {tuple(h.get("args") or ()) for ms in doc["hooks"].values() for m in ms for h in m["hooks"]}
    if tuple(RESUME) not in present:
        doc["hooks"].setdefault("PreToolUse", []).append(
            {"matcher": "SendMessage", "hooks": [{"type": "command", "command": PUCK, "args": RESUME, "timeout": 10, "onFailure": "block"}]}
        )
    if tuple(GUARD_OFF) not in present:
        doc["hooks"]["SessionStart"].append({"hooks": [{"type": "command", "command": PUCK, "args": GUARD_OFF, "timeout": 10}]})
    # #4129 R5/R6 (spec "Requirements"): `close-mark` on UserPromptExpansion with no matcher and on
    # PreToolUse with matcher "Skill", each timeout 10; `close-verdict` on Stop, no matcher, timeout
    # 10; none carries `onFailure` ("this marks, it guards nothing"). `close-mark` is checked per
    # (event, args), since one verb sits under two events.
    pairs = {(event, tuple(h.get("args") or ())) for event, ms in doc["hooks"].items() for m in ms for h in m["hooks"]}
    if ("UserPromptExpansion", tuple(CLOSE_MARK)) not in pairs:
        doc["hooks"].setdefault("UserPromptExpansion", []).append(
            {"hooks": [{"type": "command", "command": PUCK, "args": CLOSE_MARK, "timeout": 10}]}
        )
    if ("PreToolUse", tuple(CLOSE_MARK)) not in pairs:
        doc["hooks"].setdefault("PreToolUse", []).append(
            {"matcher": "Skill", "hooks": [{"type": "command", "command": PUCK, "args": CLOSE_MARK, "timeout": 10}]}
        )
    if ("Stop", tuple(CLOSE_VERDICT)) not in pairs:
        doc["hooks"].setdefault("Stop", []).append({"hooks": [{"type": "command", "command": PUCK, "args": CLOSE_VERDICT, "timeout": 10}]})
    # #4589: `review-model-guard` on PreToolUse, matcher "Agent", timeout 10, onFailure "block".
    if ("PreToolUse", tuple(REVIEW)) not in pairs:
        doc["hooks"].setdefault("PreToolUse", []).append(
            {"matcher": "Agent", "hooks": [{"type": "command", "command": PUCK, "args": REVIEW, "timeout": 10, "onFailure": "block"}]}
        )
    # #4814 R-8: `retired-variable-notice` on SessionStart, no matcher, timeout 10, no onFailure.
    if ("SessionStart", tuple(RETIRED)) not in pairs:
        doc["hooks"]["SessionStart"].append({"hooks": [{"type": "command", "command": PUCK, "args": RETIRED, "timeout": 10}]})
    # #5094: `history-guard` on PreToolUse, matcher "Edit|Write", timeout 10, no onFailure.
    if ("PreToolUse", tuple(HISTORY)) not in pairs:
        doc["hooks"].setdefault("PreToolUse", []).append(
            {"matcher": "Edit|Write", "hooks": [{"type": "command", "command": PUCK, "args": HISTORY, "timeout": 10}]}
        )
    # #4814 R-6: `stash-trigger` on `SessionEnd`, no matcher, timeout 1, no onFailure, no args.
    if not doc["hooks"].get("SessionEnd"):
        doc["hooks"]["SessionEnd"] = [{"hooks": [dict(STASH_SESSION_END)]}]
    return doc


GOOD = _good()


def g_session_end(**changes: object) -> dict:
    """GOOD with the `SessionEnd` stash-trigger hook changed; a value of None deletes the key."""
    doc = copy.deepcopy(GOOD)
    for matcher in doc["hooks"]["SessionEnd"]:
        for hook in matcher["hooks"]:
            for key, value in changes.items():
                if value is None:
                    hook.pop(key, None)
                else:
                    hook[key] = value
    return doc


def g_without(event: str, args: list[str]) -> dict:
    doc = copy.deepcopy(GOOD)
    for matcher in doc["hooks"][event]:
        matcher["hooks"] = [h for h in matcher["hooks"] if h.get("args") != args]
    return doc


def g_edit(event: str, args: list[str], **changes: object) -> dict:
    """GOOD with the hook running `args` under `event` changed; a value of None deletes the key."""
    doc = copy.deepcopy(GOOD)
    for matcher in doc["hooks"][event]:
        for hook in matcher["hooks"]:
            if hook.get("args") == args:
                for key, value in changes.items():
                    if value is None:
                        hook.pop(key, None)
                    else:
                        hook[key] = value
    return doc


def g_edit_where(event: str, needle: str, **changes: object) -> dict:
    """GOOD with every hook under `event` whose command or args mention `needle` changed (for the
    hooks that carry no `args`, such as the python stash hooks); fails loudly if none matched."""
    doc = copy.deepcopy(GOOD)
    hit = 0
    for matcher in doc["hooks"][event]:
        for hook in matcher["hooks"]:
            if needle in " ".join([str(hook.get("command", ""))] + [str(a) for a in (hook.get("args") or [])]):
                hook.update(changes)
                hit += 1
    if hit != 1:
        raise SystemExit(f"test-check-project-hooks: seed for {needle!r} under {event} matched {hit} hooks, expected 1")
    return doc


def g_matcher(event: str, args: list[str], matcher_value: str | None) -> dict:
    """GOOD with the matcher group holding `args` under `event` given `matcher_value` (None removes it)."""
    doc = copy.deepcopy(GOOD)
    for group in doc["hooks"][event]:
        if any(h.get("args") == args for h in group["hooks"]):
            if matcher_value is None:
                group.pop("matcher", None)
            else:
                group["matcher"] = matcher_value
    return doc


def g_extra(event: str, hook: dict) -> dict:
    doc = copy.deepcopy(GOOD)
    doc["hooks"].setdefault(event, []).append({"hooks": [hook]})
    return doc


def main() -> int:
    bad = 0
    # 0 positive control: the real repo is green (so the reds below are not a broken instrument).
    real = subprocess.run([sys.executable, str(GATE)], capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS)
    bad += expect("0 real repo green", real, 0, OK)
    bad += expect("1 green fixture, no settings.json", run_gate(None, REAL_PLUGIN), 0, OK)
    bad += expect("1a green fixture, settings without hooks", run_gate({"permissions": {}}, REAL_PLUGIN), 0, OK)
    bad += expect("1b green fixture, settings with an unrelated hook", run_gate({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "true"}]}]}}, REAL_PLUGIN), 0, OK)

    # the plugin must register both, exactly once
    bad += expect("2 drift hook removed from plugin", run_gate(None, without("SessionStart", DRIFT)), 1, "found 0")
    bad += expect("3 reclaim hook removed from plugin", run_gate(None, without("SubagentStop", RECLAIM)), 1, "found 0")
    dup_drift = with_extra("SessionStart", {"type": "command", "command": PUCK, "args": DRIFT, "timeout": 10})
    bad += expect("4 drift registered twice", run_gate(None, dup_drift), 1, "found 2")
    dup_reclaim = with_extra("SubagentStop", {"type": "command", "command": PUCK, "args": RECLAIM, "timeout": 120})
    bad += expect("5 reclaim registered twice", run_gate(None, dup_reclaim), 1, "found 2")
    moved = without("SessionStart", DRIFT)
    moved["hooks"]["Stop"].append({"hooks": [{"type": "command", "command": PUCK, "args": DRIFT}]})
    bad += expect("6 drift registered under the wrong event", run_gate(None, moved), 1, "found 0")
    bad += expect("7 drift args changed", run_gate(None, edited("SessionStart", DRIFT, args=["upstream", "delta"])), 1, "found 0")
    bad += expect("8 drift under a matcher", run_gate(None, _matcher_variant()), 1, "matcher")
    bad += expect("9 reclaim of type prompt", run_gate(None, edited("SubagentStop", RECLAIM, type="prompt")), 1, "type 'prompt'")
    bad += expect("10 reclaim registered as shell form", run_gate(None, edited("SubagentStop", RECLAIM, command="python3 x.py")), 1, "exec form")
    bad += expect("3a retro-opening hook removed from plugin", run_gate(None, without("SessionStart", RETRO)), 1, "found 0")
    dup_retro = with_extra("SessionStart", {"type": "command", "command": PUCK, "args": RETRO, "timeout": 10})
    bad += expect("5a retro-opening registered twice", run_gate(None, dup_retro), 1, "found 2")
    bad += expect("10a retro-opening registered as shell form", run_gate(None, edited("SessionStart", RETRO, command="python3 x.py")), 1, "exec form")
    wrapper_retro = with_extra("Stop", {"type": "command", "command": "sh -c 'puck hook retro-opening'"})
    bad += expect("11h retro-opening also spelled as a shell wrapper", run_gate(None, wrapper_retro), 1, "exactly one hook mentioning")
    bad += expect("11 plugin hooks.json absent", run_gate(None, None), 1, "missing")
    bad += expect("12 plugin hooks.json unparseable", run_gate(None, "{not json"), 1, "unreadable")

    # L1: exact command, reclaim timeout floor, whole-file substring scan
    bad += expect("11a command not exactly the plugin puck", run_gate(None, edited("SubagentStop", RECLAIM, command="/opt/other/bin/puck")), 1, "expected exactly")
    bad += expect("11b drift command not exactly the plugin puck", run_gate(None, edited("SessionStart", DRIFT, command="${CLAUDE_PLUGIN_ROOT}/bin/puck-old")), 1, "expected exactly")
    bad += expect("11c reclaim timeout below probe budget + delete room", run_gate(None, edited("SubagentStop", RECLAIM, **{"timeout": 30})), 1, "timeout")
    no_timeout = copy.deepcopy(REAL_PLUGIN)
    for matcher in no_timeout["hooks"]["SubagentStop"]:
        for hook in matcher["hooks"]:
            hook.pop("timeout", None)
    bad += expect("11d reclaim timeout missing", run_gate(None, no_timeout), 1, "timeout")
    bad += expect("11e reclaim timeout exactly at the floor passes", run_gate(None, edited("SubagentStop", RECLAIM, **{"timeout": RECLAIM_FLOOR})), 0, OK)
    wrapper = with_extra("Stop", {"type": "command", "command": "sh -c 'puck hook reclaim-agent-target'"})
    bad += expect("11f second registration spelled as a shell wrapper", run_gate(None, wrapper), 1, "exactly one hook mentioning")
    wrapper_drift = with_extra("Stop", {"type": "command", "command": "sh -c 'puck upstream drift'"})
    bad += expect("11g drift also spelled as a shell wrapper", run_gate(None, wrapper_drift), 1, "exactly one hook mentioning")

    # the project must register neither
    drift_cmd = {"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "puck upstream drift"}]}]}}
    bad += expect("13 project settings re-adds drift (shell)", run_gate(drift_cmd, REAL_PLUGIN), 1, "upstream drift")
    drift_args = {"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "puck", "args": DRIFT}]}]}}
    bad += expect("14 project settings re-adds drift (args)", run_gate(drift_args, REAL_PLUGIN), 1, "upstream drift")
    reclaim_cmd = {"hooks": {"SubagentStop": [{"hooks": [{"type": "command", "command": "python3 scripts/reclaim-agent-target.py"}]}]}}
    bad += expect("15 project settings re-adds reclaim", run_gate(reclaim_cmd, REAL_PLUGIN), 1, "reclaim-agent-target")
    retro_cmd = {"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "puck hook retro-opening"}]}]}}
    bad += expect("15a project settings re-adds retro-opening", run_gate(retro_cmd, REAL_PLUGIN), 1, "retro-opening")
    bad += expect("16 settings.json unparseable", run_gate("{not json", REAL_PLUGIN), 1, "unreadable")
    bad += expect("17 settings.json hooks not an object", run_gate({"hooks": []}, REAL_PLUGIN), 1, "not an object")
    # #4142 R2/R3: the resume guard and its off-notice. Every case runs against GOOD (the spec's
    # registration, built above), so a red here is the gate's verdict on the one thing seeded.
    bad += expect("20 spec registration of both new verbs is green", run_gate(None, GOOD), 0, OK)
    bad += expect("21 resume-guard removed", run_gate(None, g_without("PreToolUse", RESUME)), 1, "found 0")
    bad += expect("22 guard-off-notice removed", run_gate(None, g_without("SessionStart", GUARD_OFF)), 1, "found 0")
    bad += expect("23 resume-guard under another matcher", run_gate(None, g_matcher("PreToolUse", RESUME, "Bash")), 1, "matcher")
    bad += expect("23a resume-guard under a wider matcher", run_gate(None, g_matcher("PreToolUse", RESUME, "SendMessage|Agent")), 1, "matcher")
    bad += expect("24 resume-guard with no matcher at all", run_gate(None, g_matcher("PreToolUse", RESUME, None)), 1, "matcher")
    bad += expect("25 matcher on guard-off-notice", run_gate(None, g_matcher("SessionStart", GUARD_OFF, "startup")), 1, "matcher")
    bad += expect("26 matcher on retro-opening", run_gate(None, g_matcher("SessionStart", RETRO, "startup")), 1, "matcher")
    bad += expect("27 matcher on reclaim-agent-target", run_gate(None, g_matcher("SubagentStop", RECLAIM, "Task")), 1, "matcher")
    bad += expect("28 onFailure absent", run_gate(None, g_edit("PreToolUse", RESUME, onFailure=None)), 1, "onFailure")
    bad += expect('29 onFailure "Block"', run_gate(None, g_edit("PreToolUse", RESUME, onFailure="Block")), 1, "onFailure")
    bad += expect('29a onFailure "block " (trailing space)', run_gate(None, g_edit("PreToolUse", RESUME, onFailure="block ")), 1, "onFailure")
    bad += expect('29b onFailure "warn"', run_gate(None, g_edit("PreToolUse", RESUME, onFailure="warn")), 1, "onFailure")
    bad += expect("29c onFailure true (not a string)", run_gate(None, g_edit("PreToolUse", RESUME, onFailure=True)), 1, "onFailure")
    bad += expect("30 resume-guard timeout below 10", run_gate(None, g_edit("PreToolUse", RESUME, **{"timeout": 5})), 1, "timeout")
    bad += expect("30a resume-guard timeout above 10", run_gate(None, g_edit("PreToolUse", RESUME, **{"timeout": 30})), 1, "timeout")
    bad += expect("30b resume-guard timeout absent", run_gate(None, g_edit("PreToolUse", RESUME, timeout=None)), 1, "timeout")
    bad += expect("30c guard-off-notice timeout changed", run_gate(None, g_edit("SessionStart", GUARD_OFF, **{"timeout": 30})), 1, "timeout")
    bad += expect("31 resume-guard registered twice", run_gate(None, g_extra("PreToolUse", {"type": "command", "command": PUCK, "args": RESUME, "timeout": 10, "onFailure": "block"})), 1, "found 2")
    moved_resume = g_without("PreToolUse", RESUME)
    moved_resume["hooks"].setdefault("Stop", []).append({"matcher": "SendMessage", "hooks": [{"type": "command", "command": PUCK, "args": RESUME, "timeout": 10, "onFailure": "block"}]})
    bad += expect("32 resume-guard registered under the wrong event", run_gate(None, moved_resume), 1, "found 0")
    bad += expect("33 resume-guard also spelled as a shell wrapper", run_gate(None, g_extra("Stop", {"type": "command", "command": "sh -c 'puck hook resume-guard'"})), 1, "exactly one hook mentioning")
    bad += expect("33a guard-off-notice also spelled as a shell wrapper", run_gate(None, g_extra("Stop", {"type": "command", "command": "sh -c 'puck hook guard-off-notice'"})), 1, "exactly one hook mentioning")
    bad += expect("34 resume-guard command not exactly the plugin puck", run_gate(None, g_edit("PreToolUse", RESUME, command="/opt/other/bin/puck")), 1, "expected exactly")
    resume_cmd = {"hooks": {"PreToolUse": [{"matcher": "SendMessage", "hooks": [{"type": "command", "command": "puck hook resume-guard"}]}]}}
    bad += expect("35 project settings re-adds resume-guard", run_gate(resume_cmd, GOOD), 1, "resume-guard")
    off_cmd = {"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "puck", "args": GUARD_OFF}]}]}}
    bad += expect("35a project settings re-adds guard-off-notice", run_gate(off_cmd, GOOD), 1, "guard-off-notice")
    # Lead's ruling (Warden): no hook in the file carries `onFailure` unless the gate's EXPECTED
    # table names it. `onFailure:"block"` on any other hook would make its failure block a tool
    # call or prompt, which nobody ruled. Each seed puts it on one hook that must not carry it.
    for case, event, needle in (
        ("36 onFailure on reclaim-agent-target", "SubagentStop", "reclaim-agent-target"),
        ("36a onFailure on guard-off-notice", "SessionStart", "guard-off-notice"),
        ("36b onFailure on stash-trigger", "Stop", "stash-trigger"),
        ("36c onFailure on stash-load", "SessionStart", "stash-load"),
        ("36d onFailure on task-load", "SessionStart", "task-load"),
        ("36e onFailure on canon session-agent", "SessionStart", "session-agent"),
        ("36f onFailure on upstream drift", "SessionStart", "drift"),
        ("36g onFailure on retro-opening", "SessionStart", "retro-opening"),
    ):
        bad += expect(case, run_gate(None, g_edit_where(event, needle, **{"onFailure": "block"})), 1, "onFailure")

    # #4129 R5/R6: `close-mark` under UserPromptExpansion and PreToolUse/Skill, `close-verdict` under
    # Stop. Needles are words the gate ALREADY emits ("found 0", "found 2", "found 3", "matcher",
    # "timeout", "onFailure", "expected exactly", "mentioning"): the implementer cannot edit this file
    # to match a wording invented here.
    bad += expect("40 close-mark, UserPromptExpansion entry removed", run_gate(None, g_without("UserPromptExpansion", CLOSE_MARK)), 1, "found 0")
    bad += expect("40a close-mark, PreToolUse/Skill entry removed", run_gate(None, g_without("PreToolUse", CLOSE_MARK)), 1, "found 0")
    bad += expect("40b close-verdict removed", run_gate(None, g_without("Stop", CLOSE_VERDICT)), 1, "found 0")
    for case, value in (
        ("41 close-mark PreToolUse entry under matcher Bash", "Bash"),
        ("41a close-mark PreToolUse entry under a wider matcher", "Skill|Bash"),
        ("41b close-mark PreToolUse entry under lower-case skill", "skill"),
        ("41c close-mark PreToolUse entry under matcher SendMessage", "SendMessage"),
    ):
        bad += expect(case, run_gate(None, g_matcher("PreToolUse", CLOSE_MARK, value)), 1, "matcher")
    bad += expect("41d close-mark PreToolUse entry with no matcher at all", run_gate(None, g_matcher("PreToolUse", CLOSE_MARK, None)), 1, "matcher")
    bad += expect("42 a matcher on the UserPromptExpansion close-mark entry", run_gate(None, g_matcher("UserPromptExpansion", CLOSE_MARK, "end-session")), 1, "matcher")
    bad += expect("42a a matcher on close-verdict", run_gate(None, g_matcher("Stop", CLOSE_VERDICT, "Stop")), 1, "matcher")
    for label, event, args in (
        ("UserPromptExpansion close-mark", "UserPromptExpansion", CLOSE_MARK),
        ("PreToolUse close-mark", "PreToolUse", CLOSE_MARK),
        ("close-verdict", "Stop", CLOSE_VERDICT),
    ):
        bad += expect(f"43 {label} timeout 30", run_gate(None, g_edit(event, args, **{"timeout": 30})), 1, "timeout")
        bad += expect(f"43a {label} timeout 5", run_gate(None, g_edit(event, args, **{"timeout": 5})), 1, "timeout")
        bad += expect(f"43b {label} timeout absent", run_gate(None, g_edit(event, args, timeout=None)), 1, "timeout")
        bad += expect(f"44 {label} carries onFailure block", run_gate(None, g_edit(event, args, onFailure="block")), 1, "onFailure")
        bad += expect(f"44a {label} carries onFailure warn", run_gate(None, g_edit(event, args, onFailure="warn")), 1, "onFailure")
        bad += expect(f"45 {label} command not exactly the plugin puck", run_gate(None, g_edit(event, args, command="/opt/other/bin/puck")), 1, "expected exactly")
    # A third registration of the verb registered twice, a second of a verb registered once.
    third = {"type": "command", "command": PUCK, "args": CLOSE_MARK, "timeout": 10}
    bad += expect("46 close-mark registered a third time (under Stop)", run_gate(None, g_extra("Stop", third)), 1, "found 3")
    bad += expect("46a close-mark registered twice under PreToolUse", run_gate(None, g_extra("PreToolUse", third)), 1, "found 2")
    bad += expect("46b close-mark registered twice under UserPromptExpansion", run_gate(None, g_extra("UserPromptExpansion", third)), 1, "found 2")
    bad += expect("46c close-verdict registered twice", run_gate(None, g_extra("Stop", {"type": "command", "command": PUCK, "args": CLOSE_VERDICT, "timeout": 10})), 1, "found 2")
    bad += expect("47 close-mark also spelled as a shell wrapper", run_gate(None, g_extra("Stop", {"type": "command", "command": "sh -c 'puck hook close-mark'"})), 1, "mentioning")
    bad += expect("47a close-verdict also spelled as a shell wrapper", run_gate(None, g_extra("SessionStart", {"type": "command", "command": "sh -c 'puck hook close-verdict'"})), 1, "mentioning")
    moved_mark = g_without("UserPromptExpansion", CLOSE_MARK)
    moved_mark["hooks"].setdefault("UserPromptSubmit", []).append({"hooks": [{"type": "command", "command": PUCK, "args": CLOSE_MARK, "timeout": 10}]})
    bad += expect("48 close-mark under UserPromptSubmit instead of UserPromptExpansion", run_gate(None, moved_mark), 1, "found 0")
    moved_verdict = g_without("Stop", CLOSE_VERDICT)
    moved_verdict["hooks"].setdefault("SubagentStop", []).append({"hooks": [{"type": "command", "command": PUCK, "args": CLOSE_VERDICT, "timeout": 10}]})
    bad += expect("48a close-verdict under SubagentStop instead of Stop", run_gate(None, moved_verdict), 1, "found 0")
    mark_cmd = {"hooks": {"UserPromptExpansion": [{"hooks": [{"type": "command", "command": "puck hook close-mark"}]}]}}
    bad += expect("49 project settings re-adds close-mark", run_gate(mark_cmd, GOOD), 1, "close-mark")
    verdict_args = {"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "puck", "args": CLOSE_VERDICT}]}]}}
    bad += expect("49a project settings re-adds close-verdict", run_gate(verdict_args, GOOD), 1, "close-verdict")
    # CONTROL (green before and after): `stash-trigger`'s Stop entry is unchanged by #4129 (R6),
    # pinned as an exact equality on the shipped file's hook. Where `close-verdict` sits relative
    # to it (same group or its own) is not pinned.
    stash = {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/stash-trigger"', "timeout": 10}
    stash_hooks = [h for m in REAL_PLUGIN["hooks"]["Stop"] for h in m["hooks"] if "stash-trigger" in str(h.get("command", ""))]
    stash_ok = stash_hooks == [stash]
    print(f"{'ok  ' if stash_ok else 'FAIL'} 50 stash-trigger's Stop entry is unchanged (control)")
    bad += 0 if stash_ok else 1
    bad += expect("51 review-model-guard removed", run_gate(None, g_without("PreToolUse", REVIEW)), 1, "found 0")
    bad += expect("52 review-model-guard under another matcher", run_gate(None, g_matcher("PreToolUse", REVIEW, "Bash")), 1, "matcher")
    bad += expect("53 review-model-guard under a wider matcher", run_gate(None, g_matcher("PreToolUse", REVIEW, "Agent|Skill")), 1, "matcher")
    bad += expect("54 review-model-guard without onFailure block", run_gate(None, g_edit("PreToolUse", REVIEW, onFailure=None)), 1, "onFailure")
    bad += expect("55 review-model-guard timeout above 10", run_gate(None, g_edit("PreToolUse", REVIEW, **{"timeout": 30})), 1, "timeout")
    bad += expect("56 review-model-guard registered twice", run_gate(None, g_extra("PreToolUse", {"type": "command", "command": PUCK, "args": REVIEW, "timeout": 10, "onFailure": "block"})), 1, "found 2")
    # #4814 R-6 (T12): `stash-trigger` on SessionEnd, timeout exactly 1. Needles reuse the words
    # the gate already emits ("found N", "matcher", "timeout", "onFailure", "expected exactly",
    # "mentioning", "type").
    bad += expect("60 spec registration of the SessionEnd stash-trigger is green", run_gate(None, GOOD), 0, OK)
    bad += expect("60a the real hooks.json registers it", run_gate(None, REAL_PLUGIN), 0, OK)
    no_end = copy.deepcopy(GOOD)
    del no_end["hooks"]["SessionEnd"]
    bad += expect("61 SessionEnd stash-trigger removed", run_gate(None, no_end), 1, "found 0")
    for case, value in (("62 timeout 10", 10), ("62a timeout 2", 2), ("62b timeout 0", 0), ("62c timeout true", True), ("62d timeout '1'", "1")):
        bad += expect(f"{case}", run_gate(None, g_session_end(timeout=value)), 1, "timeout")
    bad += expect("62e timeout absent", run_gate(None, g_session_end(timeout=None)), 1, "timeout")
    wrong_matcher = copy.deepcopy(GOOD)
    wrong_matcher["hooks"]["SessionEnd"][0]["matcher"] = "other"
    bad += expect("63 a matcher on the SessionEnd entry", run_gate(None, wrong_matcher), 1, "matcher")
    bad += expect("64 onFailure block on the SessionEnd entry", run_gate(None, g_session_end(onFailure="block")), 1, "onFailure")
    bad += expect("64a onFailure warn on the SessionEnd entry", run_gate(None, g_session_end(onFailure="warn")), 1, "onFailure")
    bad += expect("65 SessionEnd stash-trigger registered twice", run_gate(None, g_extra("SessionEnd", dict(STASH_SESSION_END))), 1, "found 2")
    bad += expect("66 command not exactly the python hook", run_gate(None, g_session_end(command=STASH_COMMAND + " --extra")), 1, "expected exactly")
    bad += expect("66a command another script", run_gate(None, g_session_end(command='python3 "${CLAUDE_PLUGIN_ROOT}/hooks/stash-load"')), 1, "found 0")
    bad += expect("66b args on the entry", run_gate(None, g_session_end(args=["x"])), 1, "args")
    bad += expect("67 type prompt", run_gate(None, g_session_end(type="prompt")), 1, "type")
    moved_end = copy.deepcopy(GOOD)
    moved_end["hooks"]["SessionStart"].append({"hooks": [moved_end["hooks"].pop("SessionEnd")[0]["hooks"][0]]})
    bad += expect("68 stash-trigger under SessionStart instead of SessionEnd", run_gate(None, moved_end), 1, "found 0")
    bad += expect("69 stash-trigger also spelled as a shell wrapper", run_gate(None, g_extra("SessionStart", {"type": "command", "command": "sh -c 'python3 hooks/stash-trigger'"})), 1, "mentioning")
    bad += expect("69a a third stash-trigger spelling under Stop", run_gate(None, g_extra("Stop", {"type": "command", "command": STASH_COMMAND, "timeout": 10})), 1, "mentioning")
    stash_cmd = {"hooks": {"SessionEnd": [{"hooks": [{"type": "command", "command": "python3 hooks/stash-trigger"}]}]}}
    bad += expect("70 project settings re-adds stash-trigger", run_gate(stash_cmd, GOOD), 1, "stash-trigger")
    # #4814 R-8 (T20): `retired-variable-notice`, the seeded reds `guard-off-notice` has. Needles
    # reuse words the gate already emits.
    bad += expect("80 the real hooks.json registers retired-variable-notice", run_gate(None, REAL_PLUGIN), 0, OK)
    bad += expect("81 retired-variable-notice removed", run_gate(None, g_without("SessionStart", RETIRED)), 1, "found 0")
    bad += expect("82 matcher on retired-variable-notice", run_gate(None, g_matcher("SessionStart", RETIRED, "startup")), 1, "matcher")
    bad += expect("83 retired-variable-notice timeout changed", run_gate(None, g_edit("SessionStart", RETIRED, **{"timeout": 30})), 1, "timeout")
    bad += expect("83a retired-variable-notice timeout absent", run_gate(None, g_edit("SessionStart", RETIRED, timeout=None)), 1, "timeout")
    for case, value in (("84 onFailure block", "block"), ("84a onFailure warn", "warn")):
        bad += expect(f"{case} on retired-variable-notice", run_gate(None, g_edit("SessionStart", RETIRED, onFailure=value)), 1, "onFailure")
    bad += expect("85 retired-variable-notice registered twice", run_gate(None, g_extra("SessionStart", {"type": "command", "command": PUCK, "args": RETIRED, "timeout": 10})), 1, "found 2")
    bad += expect("86 retired-variable-notice command not the plugin puck", run_gate(None, g_edit("SessionStart", RETIRED, command="/opt/other/bin/puck")), 1, "expected exactly")
    bad += expect("87 retired-variable-notice also spelled as a shell wrapper", run_gate(None, g_extra("Stop", {"type": "command", "command": "sh -c 'puck hook retired-variable-notice'"})), 1, "mentioning")
    retired_cmd = {"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "puck", "args": RETIRED}]}]}}
    bad += expect("88 project settings re-adds retired-variable-notice", run_gate(retired_cmd, GOOD), 1, "retired-variable-notice")
    bad += expect("90 history-guard removed", run_gate(None, g_without("PreToolUse", HISTORY)), 1, "found 0")
    bad += expect("91 history-guard under a narrower matcher", run_gate(None, g_matcher("PreToolUse", HISTORY, "Edit")), 1, "matcher")
    bad += expect("92 history-guard with onFailure block", run_gate(None, g_edit("PreToolUse", HISTORY, onFailure="block")), 1, "onFailure")
    history_cmd = {"hooks": {"PreToolUse": [{"hooks": [{"type": "command", "command": "puck", "args": HISTORY}]}]}}
    bad += expect("93 project settings re-adds history-guard", run_gate(history_cmd, GOOD), 1, "history-guard")
    print("test-check-project-hooks: " + ("all cases as expected" if not bad else f"{bad} case(s) wrong"))
    return 1 if bad else 0


def _matcher_variant() -> dict:
    doc = copy.deepcopy(REAL_PLUGIN)
    for matcher in doc["hooks"]["SessionStart"]:
        if any(h.get("args") == DRIFT for h in matcher["hooks"]):
            matcher["matcher"] = "startup"
    return doc


if __name__ == "__main__":
    raise SystemExit(main())
