#!/usr/bin/env python3
"""check-project-hooks — pin where the plugin-owned hooks are registered.

WHY (#3994, #3992, #4545, #4142, #4129; inverts the #3967 pin). The hooks in `REQUIRED` are
registered by the PLUGIN, in `plugin-public/hooks/hooks.json`, as exec-form entries on
`${CLAUDE_PLUGIN_ROOT}/bin/puck` (a project hook does not see the plugin's
`bin/` on PATH — measured: it reported "puck is not on PATH" while the Bash
tool resolved it):

  * SessionStart `puck upstream drift` — decides by repository identity
    whether it is in puck-plugin, so it ships to every repo and stays silent
    outside this one;
  * SubagentStop `puck hook reclaim-agent-target` — reclaims a finished agent
    worktree's ignored `target/`, in every repo;
  * SessionStart `puck hook retro-opening` — prints the unread-retro line when a
    registered repo's latest `puck retro` run has no verdict (#4545); silent
    for any repo `brain` does not list;
  * PreToolUse (matcher `SendMessage`) `puck hook resume-guard` — denies a resume of
    a subagent whose worktree was removed (#4142), `onFailure: "block"` ruled by
    Peter (activity 10284);
  * SessionStart `puck hook guard-off-notice` — names the guard's off switch while it is
    set (#4142, R3; the notice no longer reads PUCK_RESUME_GUARD_DISABLE, #4814), the
    tripwire on that switch;
  * SessionStart `puck hook retired-variable-notice` — names each retired environment
    variable present and its replacing setting (#4814, R-8); a notice, so no `onFailure`;
  * UserPromptExpansion (no matcher) and PreToolUse (matcher `Skill`) `puck hook close-mark`
    — one verb registered TWICE, which marks `/end-session` as invoked (#4129, R5);
  * PreToolUse (matcher `Agent`) `puck hook review-model-guard` — denies a reviewer dispatch
    with no `model` and an unacknowledged Fable (#4589), `onFailure: "block"`;
  * PreToolUse (matcher `Edit|Write`) `puck hook history-guard` — refuses an edit that adds
    history to a file Claude loads at runtime (#5094), no `onFailure`;
  * Stop `puck hook close-verdict` — prints what the harness lists as running while a
    close is marked (#4129, R6). Neither carries `onFailure`: they mark and notify, they
    guard nothing;
  * SessionEnd `python3 .../hooks/stash-trigger` — removes the session's stash state file
    (#4814, R-6). Shell form, so keyed on its command, not on `args`: no matcher, no
    `onFailure`, timeout exactly 1 (`check_session_end`); `hooks/stash-trigger` appears in
    exactly two hooks (this and the Stop one) and in no project setting.

`check-hooks.py` validates the staged hooks.json's shape and smoke-runs every
lifecycle and PreToolUse hook, but nothing in it knows these MUST be present:
dropping any would leave every gate green and the hook gone, silently. This is
that pin. It also keeps the old project registration from coming back, which would
fire each hook twice.

Checks (`scripts/test-check-project-hooks.py` seeds a violation for each):
  1. hooks.json registers EXACTLY ONE hook per required entry below — exec form
     (`command` exactly `${CLAUDE_PLUGIN_ROOT}/bin/puck`, `args` equal), type
     `command`, and what `EXPECTED` says of it: its matcher (absent for every
     entry but the guard's and close-mark's `PreToolUse` one, which must fire every
     time; exactly `SendMessage` for the guard, exactly `Skill` for close-mark), its
     `timeout` (reclaim: a number >= 90, probe budget 60 + delete room; every entry
     since #4142: exactly 10) and its `onFailure` (exactly
     `"block"` for the guard, absent for every other entry). Then EVERY hook in
     the file is walked, opt-out polarity: `onFailure` on any hook no `EXPECTED`
     row names is refused, so a stray `block` cannot sit on a hook nobody ruled
     on. Then every hook is substring-scanned: each owned verb appears in exactly
     its expected number of hooks (1, and 2 for `close-mark`).
  2. `.claude/settings.json`, when present, registers none of them: no hook under
     any event whose command or args mention a `PLUGIN_OWNED_MARKERS` entry
     (`upstream drift`, `reclaim-agent-target`, `retro-opening`, `resume-guard`,
     `guard-off-notice`, `close-mark`, `close-verdict`, `review-model-guard`, `retired-variable-notice`, `history-guard`). Unreadable or unparseable settings fail the check
     (an unreadable file is not evidence of absence). A missing file, or one with
     no `hooks`, passes.

NOT covered, named: indirection that never spells the verb in the registration.
"""

from __future__ import annotations

import json
import os
import sys
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(os.environ.get("CHECK_PROJECT_HOOKS_ROOT") or Path(__file__).resolve().parent.parent)
SETTINGS = REPO_ROOT / ".claude" / "settings.json"
PLUGIN_HOOKS = REPO_ROOT / "plugin-public" / "hooks" / "hooks.json"

# (event, args) the plugin hooks.json must register exactly once. ⚠ `RECLAIM_ENTRY` is
# `REQUIRED[1]`: a new entry goes at the END.
REQUIRED = (
    ("SessionStart", ["upstream", "drift"]),
    ("SubagentStop", ["hook", "reclaim-agent-target"]),
    ("SessionStart", ["hook", "retro-opening"]),
    ("PreToolUse", ["hook", "resume-guard"]),
    ("SessionStart", ["hook", "guard-off-notice"]),
    ("UserPromptExpansion", ["hook", "close-mark"]),
    ("PreToolUse", ["hook", "close-mark"]),
    ("Stop", ["hook", "close-verdict"]),
    ("PreToolUse", ["hook", "review-model-guard"]),
    ("SessionStart", ["hook", "retired-variable-notice"]),
    ("PreToolUse", ["hook", "history-guard"]),
)
RECLAIM_ENTRY = REQUIRED[1]
PLUGIN_COMMAND = "${CLAUDE_PLUGIN_ROOT}/bin/puck"
# `puck hook reclaim-agent-target` shares one probe budget (default 60 s,
# cmd/puck/hook_reclaim.rs) and then deletes; the registered timeout must cover both.
RECLAIM_PROBE_BUDGET = 60
RECLAIM_DELETE_ROOM = 30
RECLAIM_MIN_TIMEOUT = RECLAIM_PROBE_BUDGET + RECLAIM_DELETE_ROOM
# Substring -> how many plugin hooks must mention it (and none in project settings). One
# verb registered twice (close-mark, #4129 R5) takes 2; every other verb 1.
PLUGIN_OWNED_MARKERS = {
    "upstream drift": 1,
    "reclaim-agent-target": 1,
    "retro-opening": 1,
    "resume-guard": 1,
    "guard-off-notice": 1,
    "close-mark": 2,
    "close-verdict": 1,
    "review-model-guard": 1,
    "history-guard": 1,  # #5094
    "hooks/stash-trigger": 2,  # Stop (unchanged) and SessionEnd (#4814)
    "retired-variable-notice": 1,  # #4814 R-8
}
GUARD_TIMEOUT = 10
# #4814 R-6: `stash-trigger` also runs on `SessionEnd`, to remove its session's state file.
# It is a python script run through the shell form, so it has no `args` and is keyed on its
# command instead of REQUIRED's (event, args). Timeout exactly 1: it makes no call and does
# one `lstat` and one `unlink`.
SESSION_END_STASH_COMMAND = 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/stash-trigger"'
SESSION_END_STASH_TIMEOUT = 1
REGISTERED_COUNT = len(REQUIRED) + 1


@dataclass(frozen=True)
class Expect:
    """What one required entry's registration must say. `matcher` None means the matcher
    group carries no `matcher` key at all (it fires every time); `timeout` is
    ("min", n), ("exact", n) or None (unpinned); `on_failure` None means the key is
    absent, a string means exactly that string."""

    matcher: str | None
    timeout: tuple[str, int] | None
    on_failure: str | None


# Keyed on (event, args) because one verb can be registered twice with different matchers
# (spec R5's close-mark). Replaces the blanket "sits under a matcher" refusal.
EXPECTED: dict[tuple[str, tuple[str, ...]], Expect] = {
    ("SessionStart", ("upstream", "drift")): Expect(None, None, None),
    (RECLAIM_ENTRY[0], tuple(RECLAIM_ENTRY[1])): Expect(None, ("min", RECLAIM_MIN_TIMEOUT), None),
    ("SessionStart", ("hook", "retro-opening")): Expect(None, None, None),
    ("PreToolUse", ("hook", "resume-guard")): Expect("SendMessage", ("exact", GUARD_TIMEOUT), "block"),
    ("SessionStart", ("hook", "guard-off-notice")): Expect(None, ("exact", GUARD_TIMEOUT), None),
    ("UserPromptExpansion", ("hook", "close-mark")): Expect(None, ("exact", GUARD_TIMEOUT), None),
    ("PreToolUse", ("hook", "close-mark")): Expect("Skill", ("exact", GUARD_TIMEOUT), None),
    ("Stop", ("hook", "close-verdict")): Expect(None, ("exact", GUARD_TIMEOUT), None),
    ("PreToolUse", ("hook", "review-model-guard")): Expect("Agent", ("exact", GUARD_TIMEOUT), "block"),
    # #4814 R-8: a notice must never block a session, so timeout 10 and no `onFailure`.
    ("SessionStart", ("hook", "retired-variable-notice")): Expect(None, ("exact", GUARD_TIMEOUT), None),
    # #5094: a hygiene check, so no `onFailure`: a broken one must not stop every edit.
    ("PreToolUse", ("hook", "history-guard")): Expect("Edit|Write", ("exact", GUARD_TIMEOUT), None),
}


def hook_text(hook: dict) -> str:
    return " ".join([str(hook.get("command", ""))] + [str(a) for a in (hook.get("args") or [])])


def fail(msg: str) -> int:
    print(f"check-project-hooks: {msg}", file=sys.stderr)
    return 1


def entries(doc: object, event: str) -> list[tuple[dict, dict]]:
    """(matcher, hook) pairs under `event`; malformed shapes yield fewer pairs."""
    if not isinstance(doc, dict) or not isinstance(doc.get("hooks"), dict):
        return []
    matchers = doc["hooks"].get(event, [])
    pairs: list[tuple[dict, dict]] = []
    for matcher in matchers if isinstance(matchers, list) else []:
        if not isinstance(matcher, dict):
            continue
        for hook in matcher.get("hooks", []) if isinstance(matcher.get("hooks"), list) else []:
            if isinstance(hook, dict):
                pairs.append((matcher, hook))
    return pairs


def check_session_end(doc: object) -> str | None:
    """The `SessionEnd` `stash-trigger` entry: exactly one, shell form on exactly the
    python hook, no matcher, no `args`, no `onFailure`, timeout exactly 1."""
    label = "SessionEnd `stash-trigger`"
    found = [
        (matcher, hook)
        for matcher, hook in entries(doc, "SessionEnd")
        if "hooks/stash-trigger" in hook_text(hook)
    ]
    if len(found) != 1:
        return f"expected exactly one {label} in {PLUGIN_HOOKS}, found {len(found)}"
    matcher, hook = found[0]
    if "matcher" in matcher:
        return f"{label} sits under a matcher ({matcher['matcher']!r}); it must fire every time"
    if hook.get("type") != "command":
        return f"{label} has type {hook.get('type')!r}, expected 'command'"
    if hook.get("command") != SESSION_END_STASH_COMMAND:
        return f"{label} command is {hook.get('command')!r}; expected exactly {SESSION_END_STASH_COMMAND}"
    if "args" in hook:
        return f"{label} carries args {hook['args']!r}; it is registered in shell form with none"
    timeout = hook.get("timeout")
    if isinstance(timeout, bool) or not isinstance(timeout, (int, float)) or timeout != SESSION_END_STASH_TIMEOUT:
        return f"{label} timeout is {timeout!r}; it must be exactly {SESSION_END_STASH_TIMEOUT}"
    if "onFailure" in hook:
        return f"{label} carries onFailure {hook['onFailure']!r}; its entry names none"
    return None


def check_plugin() -> str | None:
    if not PLUGIN_HOOKS.is_file():
        return f"{PLUGIN_HOOKS} missing — the plugin registers no hooks"
    try:
        doc = json.loads(PLUGIN_HOOKS.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return f"{PLUGIN_HOOKS} unreadable: {exc}"
    for event, args in REQUIRED:
        found = [
            (matcher, hook)
            for matcher, hook in entries(doc, event)
            if hook.get("args") == args
        ]
        label = f"{event} `{' '.join(args)}`"
        if len(found) != 1:
            return f"expected exactly one {label} in {PLUGIN_HOOKS}, found {len(found)}"
        matcher, hook = found[0]
        expect = EXPECTED.get((event, tuple(args)))
        if expect is None:
            return f"{label} is in REQUIRED but has no EXPECTED row; add one"
        if expect.matcher is None:
            if "matcher" in matcher:
                return f"{label} sits under a matcher ({matcher['matcher']!r}); it must fire every time"
        elif matcher.get("matcher") != expect.matcher:
            return f"{label} matcher is {matcher.get('matcher')!r}; expected exactly {expect.matcher!r}"
        if hook.get("type") != "command":
            return f"{label} has type {hook.get('type')!r}, expected 'command'"
        command = str(hook.get("command", ""))
        if command != PLUGIN_COMMAND:
            return f"{label} command is {command!r}; expected exactly {PLUGIN_COMMAND} (exec form)"
        timeout = hook.get("timeout")
        if expect.timeout is not None:
            kind, bound = expect.timeout
            numeric = not isinstance(timeout, bool) and isinstance(timeout, (int, float))
            if kind == "min" and (not numeric or timeout < bound):
                return (
                    f"{label} timeout is {timeout!r}; it must be a number >= {bound} "
                    f"(probe budget {RECLAIM_PROBE_BUDGET}s + {RECLAIM_DELETE_ROOM}s for the delete), "
                    "or the harness kills the hook mid-delete"
                )
            if kind == "exact" and (not numeric or timeout != bound):
                return f"{label} timeout is {timeout!r}; it must be exactly {bound}"
        if expect.on_failure is None:
            if "onFailure" in hook:
                return f"{label} carries onFailure {hook['onFailure']!r}; its EXPECTED row names none"
        elif hook.get("onFailure") != expect.on_failure:
            return (
                f"{label} onFailure is {hook.get('onFailure')!r}; it must be exactly {expect.on_failure!r} "
                "(Peter, #4142 activity 10284), or a guard that cannot run lets every send through"
            )
    problem = check_session_end(doc)
    if problem:
        return problem
    # Opt-out polarity: every hook in the file, not only the required entries. `onFailure`
    # is allowed exactly where an EXPECTED row names it with that value.
    for event in (doc.get("hooks", {}) if isinstance(doc, dict) else {}):
        for _matcher, hook in entries(doc, event):
            if "onFailure" not in hook:
                continue
            expect = EXPECTED.get((event, tuple(hook.get("args") or ())))
            if expect is None or expect.on_failure != hook["onFailure"]:
                return (
                    f"{event} hook `{hook_text(hook)}` carries onFailure {hook['onFailure']!r}, "
                    "which no EXPECTED row names; onFailure is refused on every hook it was not "
                    "ruled for (only the resume guard, Peter #4142 activity 10284)"
                )
    # Substring scan over EVERY hook in the file, not just the structured match
    # above: a second registration spelled another way (a shell wrapper, another
    # event) still mentions the verb, and each owned verb must appear exactly its `PLUGIN_OWNED_MARKERS` count of times (1, and 2 for close-mark).
    for marker, want in PLUGIN_OWNED_MARKERS.items():
        hits = [
            event
            for event in (doc.get("hooks", {}) if isinstance(doc, dict) else {})
            for _matcher, hook in entries(doc, event)
            if marker in hook_text(hook)
        ]
        if len(hits) != want:
            count = "one hook" if want == 1 else f"{want} hooks"
            return f"expected exactly {count} mentioning `{marker}` in {PLUGIN_HOOKS}, found {len(hits)} ({hits})"
    return None


def check_settings() -> str | None:
    if not SETTINGS.exists():
        return None
    try:
        doc = json.loads(SETTINGS.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return f"{SETTINGS} unreadable: {exc}"
    if not isinstance(doc, dict):
        return f"{SETTINGS} is not a JSON object"
    hooks = doc.get("hooks")
    if hooks is None:
        return None
    if not isinstance(hooks, dict):
        return f"{SETTINGS} `hooks` is not an object"
    for event in hooks:
        for _matcher, hook in entries(doc, event):
            text = hook_text(hook)
            for marker in PLUGIN_OWNED_MARKERS:
                if marker in text:
                    return (
                        f"{SETTINGS} ({event}) registers `{marker}` — the plugin owns it "
                        "(#3994, #3992); a project copy fires it twice"
                    )
    return None


def main() -> int:
    for problem in (check_plugin(), check_settings()):
        if problem:
            return fail(problem)
    print(f"check-project-hooks: {REGISTERED_COUNT} plugin hooks registered at their pinned counts, none in project settings")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
