#!/usr/bin/env python3
"""check-hooks — validate the plugin's hook wiring, and prove the hooks cannot
take a session down with them.

⛔ WHY THIS EXISTS, AND IT IS A REPEAT. On 2026-08-11 this repo shipped its first
slash command and discovered `check-frontmatter.py` had been structurally blind to
it: the glob named skills and agents, stayed correct for what it named, and went
silently blind to a new KIND of component. It reported "14 file(s) OK" with the new
file entirely unread. The lesson written down that day was: "Adding a component type
under `plugin/` means adding a line to that script; nothing else will notice."

`plugin/hooks/` is a new component type, added the same week. Nothing checked it —
verified by grep before this file existed. So the class arrived a second time,
exactly as predicted, one category later. ⇒ A NON-EMPTY TARGET SET IS NOT EVIDENCE
OF COVERAGE.

⭐ THE SMOKE TEST IS THE POINT. Both hooks carry a rule in their docstrings: a hook
must never fail a session, because its blast radius is every session in every project
where the plugin is enabled. That rule was prose, and prose enforcement is measured
in this repo at 8-of-30 (commit task numbers) and 2-of-51 (the retired handoff
format). So this feeds each hook deliberate garbage on stdin and FAILS THE GATE if
any of them exits non-zero. The invariant is now checked rather than asserted.

⛔ #3311's task-load behavioural check used to live HERE — it moved out to its own
`scripts/test-task-load.py` under #3332, once the `justfile` fence that originally
parked it in this file (a concurrent delivery, #3327, was editing `justfile` at
dispatch time) lifted. This file's declared genre is hostile-stdin robustness across
every hook script; that check was a different genre entirely (one hook, a real
database, a behavioural content assertion) and is wired into `ci-plugin` as its own
recipe line now. See `test-task-load.py`'s module docstring for the full history.

⛔ REWRITTEN 2026-09-17 (#3336, R23) — the gate used to spawn every registered hook
as `[sys.executable, str(script)]` regardless of how it was registered. That was
wrong twice: it could never run a hook registered as a binary (`python3` cannot
parse a Mach-O executable), and it did not run ANY hook the way the harness
documents running it — so the gate's own claim, "the invariant is checked", was
checking code the harness never executes. Two spawn forms now, matching the
harness's own documented behaviour: a hook carrying `args` is spawned as
`[command, *args]` directly (exec form, no shell); a hook without `args` is spawned
as `["/bin/sh", "-c", command]` (shell form). The child environment is built from a
fixed allowlist in BOTH forms — nothing of this process's own environment is
inherited — so a hook cannot reach the operator's real `~/.claude`, a real `claude`
binary, or an ambient variable such as `PUCK_STASH_DISABLE` (Warden L-C measured it
set in agent sessions; see `EVENT_SHAPED_INPUTS` below for why that matters more
than it looks like it should). `scripts/test-check-hooks.py` is the seeded-violation
suite that makes every one of these checks demonstrably able to fail; read its
module docstring before touching either file.

⚠ THE `#3614` CONFLICT IS NOT RESOLVED HERE AND IS NOT THIS FILE'S TO RESOLVE. Once
a binary hook is registered (`#3336` T7) this gate runs it as registered, in the
right form, with the right environment — which makes a DIFFERENT, pre-existing
disagreement about that binary's contract (`#3614`, whether it may exit 1 on `{}`
under a lifecycle event) newly visible instead of masked by a spawn bug. That
disagreement is Peter's to rule; nothing in this file takes a side in it.

⛔ FINDING 8, AND THE FIRST FIX FOR THAT WAS DELETED RATHER THAN REPAIRED — the full
history is a code comment further down, immediately above `COMMAND_PATH_RE`, kept at
that one location rather than duplicated here.

⛔ THE ALLOWLIST IS SEVEN NAMES AND STAYS SEVEN, EVEN UNDER SHELL FORM. It was six until
R-20 (#4814) added `TMPDIR`: a directory the gate makes and removes, so a hook that
writes a file under `std::env::temp_dir()` or `tempfile.gettempdir()` leaves it in a
directory the run deletes, never in the operator's own temp directory. `/bin/sh -c`
itself sets `PWD`, `SHLVL` and `_` in the child it starts — measured on Darwin
25.6.0, `["/bin/sh", "-c", "/usr/bin/env"]` against an otherwise-identical
six-name environment printed nine; with the seventh name it prints ten. That is `sh`'s
own doing, not a gap in what this gate passes down, and `scripts/test-check-hooks.py`'s
S-GATE-6 fixtures assert the two forms separately rather than folding the three shell
additions into the allowlist — widening the allowlist to make a shell-form fixture read
"seven" would be the gate's own test loosened to fit the control, which is the one move
forbidden here.

⭐ TWO STATES (R-20, #4814). Every registered hook runs twice: with no DS-2 under its
`HOME`, and with the fixture DS-2 (`$HOME/.config/puck/brain.toml` whose
`[database].path` names an empty regular file there). Every assertion holds in both. The
gate's result must not depend on whether the runner's brain is set up.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
PLUGIN_ROOT = REPO_ROOT / "plugin"
HOOKS_JSON = PLUGIN_ROOT / "hooks" / "hooks.json"

# Events whose hooks run at a point where a non-zero exit or a crash degrades the
# session rather than a single tool call. These get the garbage-stdin and
# event-shaped smoke tests.
#
# `UserPromptExpansion` joined 2026-11-03 (#4129, R5): `puck hook close-mark` is registered on
# it, and an exit 2 there blocks every slash command in every repo. ⛔ NO INPUT BELOW MAY NAME
# THE CLOSE'S COMMAND NAME: a matching input would write a marker. The allowlisted environment
# carries a `TMPDIR` the gate made and removes (R-20, #4814), so the marker would land there,
# not in `/tmp`, but a gate that writes a close marker on every run is still not one to keep.
# `scripts/test-check-hooks.py` pins that this file never spells it.
LIFECYCLE_EVENTS = {
    "SessionStart",
    "SessionEnd",
    "Stop",
    "SubagentStop",
    "PreCompact",
    "UserPromptExpansion",
}

# NEW 2026-11-03 (#4142, R2). `PreToolUse` carries a CONTROL (`puck hook resume-guard`
# denies a resume), and a deny is the hook's job: the lifecycle silence rule (no output on
# unparseable stdin) would be wrong for it, so it stays OUT of `LIFECYCLE_EVENTS`. It is
# still run as registered, on the same hostile and event-shaped inputs, and held to the two
# things that are true of every PreToolUse hook here: exit 0 (an exit 2 blocks the tool
# call, and a misspelt verb makes clap exit 2 on EVERY SendMessage and Agent call) and stdout that is empty
# or exactly one JSON object.
GUARD_EVENTS = {"PreToolUse"}

# A PreToolUse-shaped payload that reaches the guard's own rows: a SendMessage to an
# agent-addressed recipient whose transcript does not exist. Output is allowed (a deny).
GUARD_SHAPED_INPUTS = (
    '{"hook_event_name":"PreToolUse","tool_name":"SendMessage",'
    '"tool_input":{"to":"a02818fe6ab643c60","recipient_kind":"agent"},'
    '"session_id":"check-hooks","transcript_path":"/nonexistent/nope/check-hooks.jsonl",'
    '"cwd":"/nonexistent/nope"}\n',
)

# Deliberately hostile stdin: not JSON at all, and valid JSON missing every field a
# hook reads. A hook that indexes a payload key without a default dies on the second.
# ⛔ SILENCE IS REQUIRED ONLY HERE — a hook that cannot read its payload cannot know a
# session started, so anything it prints is invented.
UNPARSEABLE_INPUTS = ("not json at all\n", "{}\n")

# ⚠ NARROWED 2026-08-13 (#3250), AND THE NARROWING IS THE POINT — read this before
# widening it back. This payload was originally lumped in with the two above under one
# "emit nothing" assertion. It is not the same thing: it is a WELL-FORMED payload
# naming a directory the hook understands perfectly and simply does not cover. The
# blanket rule encoded stash-load's correct behaviour (no carrier => say nothing) as a
# universal law, and it is not one. Peter ruled the opposite for task-load, 2026-08-13:
# "if it is then it should just say this isn't a registered project and move on" —
# ruled AFTER measuring that `puck@mnemra` is enabled in the global settings with no
# per-project override, so these hooks fire in every session in every directory,
# including ones outside the workspace entirely.
# ⛔ EXIT 0 IS STILL ASSERTED ON THIS PAYLOAD. That is the invariant protecting the
# session; the output ban was a separate and stricter claim, and only that claim moved.
UNRESOLVABLE_INPUTS = ('{"cwd":"/nonexistent/nope"}\n',)

GARBAGE_INPUTS = UNPARSEABLE_INPUTS + UNRESOLVABLE_INPUTS

# ⛔ NEW 2026-09-17 (#3336, R23). The three constants above are a hostile-but-generic
# payload; this one is well-formed AND shaped exactly like a real lifecycle firing —
# the class the pre-rewrite gate never exercised, because it never ran the hook the
# way the harness actually invokes it. Rendered once per registered lifecycle event
# below (`render_event_shaped`); the only assertion is exit 0 within the bound. Output
# is ALLOWED here — unlike `UNPARSEABLE_INPUTS`, this is a payload a hook is entitled
# to act on.
EVENT_SHAPED_INPUTS = (
    '{"hook_event_name":"<event>","cwd":"/nonexistent/nope","session_id":"check-hooks"}\n',
)

# The gate's own subprocess bound, in both directions: a hook that would hang a real
# session is caught here rather than discovered in one.
HOOK_TIMEOUT_SECONDS = 15

# The allowlisted child-process keys, R23's own list. Kept as a named constant so a
# widening (e.g. to paper over F-2/S-GATE-6) is a one-line diff a reviewer can see,
# not a change buried in `build_allowlisted_env`.
ALLOWLISTED_ENV_KEYS = (
    "HOME",
    "PATH",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CLAUDE_PLUGIN_DATA",
    "LANG",
    "TMPDIR",
)

# R-20 (#4814): every registered hook runs twice, once per state of the runner's brain,
# and each assertion below holds in both. A hook whose result depends on whether DS-2
# exists under its HOME is red in the state it did not expect.
STATE_NO_DS2 = "no-ds2"
STATE_DS2 = "ds2"
HOOK_STATES = (STATE_NO_DS2, STATE_DS2)

# `onFailure` is the harness's own hook key (#4142): its VALUE is pinned per entry in
# `scripts/check-project-hooks.py`, where the entry that needs it is named.
ALLOWED_HOOK_KEYS = {"type", "command", "args", "timeout", "onFailure"}
ALLOWED_MATCHER_KEYS = {"matcher", "hooks"}

# ⛔ FINDING 8 (Warden, 2026-08-11): this gate originally asserted ONLY that a hook
# exits 0, and none of its payloads carried the fields a Stop hook needs — so the
# block path was NEVER EXECUTED and every Critical and High finding in that review
# lived in code this gate could not reach, while its docstring claimed "the invariant
# is now checked rather than asserted."
#
# ⛔ THE FIRST FIX FOR THAT WAS ITSELF A CHECK THAT COULD NOT FAIL, and it is recorded
# here because it took a deliberate negative test to notice. A guard assertion was
# added right here, over a generator expression that iterated ZERO times; with the
# re-entry guard deleted outright from stash-trigger and the threshold forced to 1,
# this script still printed OK and exited 0. Two of these in one file, one written
# while fixing the other.
#
# ⭐ WHY IT IS DELETED RATHER THAN REPAIRED: a Stop hook's behaviour cannot honestly
# be tested from here. It needs a temp project, a git marker and repeated invocations
# to reach the cadence at all — the first call in any session always resets state and
# allows, so any single-shot payload passes no matter what the code does.
# `scripts/test-stash.py` does it properly and is verified to FAIL when the guard is
# removed. This file checks WIRING (paths resolve, scripts exist and are executable)
# and the never-fail-a-session invariant. Behaviour lives in the tests.
# ⚠ Do not re-add a behavioural assertion here without a negative test proving it
# can go red. A check that cannot fail reads as coverage and is worse than absent.

COMMAND_PATH_RE = re.compile(r"\$\{CLAUDE_PLUGIN_ROOT\}/(?P<rel>[^\"'\s]+)")


def fail(message: str) -> None:
    print(f"check-hooks: {message}", file=sys.stderr)


def log_verbose(verbose: bool, message: str) -> None:
    if verbose:
        print(f"check-hooks: [v] {message}", file=sys.stderr)


def render_event_shaped(event: str) -> list[str]:
    rendered = [template.replace("<event>", event) for template in EVENT_SHAPED_INPUTS]
    if event in GUARD_EVENTS:
        rendered.extend(GUARD_SHAPED_INPUTS)
    return rendered


def stdout_problem(stdout: str) -> str | None:
    """A PreToolUse hook's stdout is empty or ONE JSON object; anything else is the
    harness's to misread. `json.loads` rejects a second object ("Extra data")."""
    text = stdout.strip()
    if not text:
        return None
    try:
        value = json.loads(text)
    except json.JSONDecodeError as exc:
        return f"stdout is not one JSON object ({exc})"
    if not isinstance(value, dict):
        return f"stdout is JSON but not an object ({type(value).__name__})"
    return None


def substitute_plugin_root(value: str, plugin_root: Path) -> str:
    return value.replace("${CLAUDE_PLUGIN_ROOT}", str(plugin_root))


def build_allowlisted_env(
    repo_root: Path, plugin_root: Path, with_ds2: bool
) -> tuple[dict[str, str], list[Path]]:
    """The R23 allowlist: a hook's child process inherits NOTHING from this
    process's own environment. Every value is either a fresh temporary
    directory or a fixed constant. Returns the env dict plus the list of
    temporary directories the caller must clean up.

    `TMPDIR` is a fresh directory too (R-20, #4814): whatever a hook writes under the
    temp directory lands in a directory this gate made and removes. `with_ds2` writes the
    fixture DS-2 into `HOME`; without it `HOME` is empty."""
    home_dir = Path(tempfile.mkdtemp(prefix="check-hooks-home-"))
    data_dir = Path(tempfile.mkdtemp(prefix="check-hooks-data-"))
    bin_dir = Path(tempfile.mkdtemp(prefix="check-hooks-bin-"))
    tmp_dir = Path(tempfile.mkdtemp(prefix="check-hooks-tmp-"))

    python3_target = shutil.which("python3") or sys.executable
    sh_target = shutil.which("sh") or "/bin/sh"
    (bin_dir / "python3").symlink_to(python3_target)
    (bin_dir / "sh").symlink_to(sh_target)

    if with_ds2:
        (home_dir / "brain.db").write_bytes(b"")
        config_dir = home_dir / ".config" / "puck"
        config_dir.mkdir(parents=True)
        (config_dir / "brain.toml").write_text(
            f"[database]\npath = {json.dumps(str(home_dir / 'brain.db'))}\n", encoding="utf-8"
        )

    env = {
        "HOME": str(home_dir),
        "PATH": str(bin_dir),
        "CLAUDE_PROJECT_DIR": str(repo_root),
        "CLAUDE_PLUGIN_ROOT": str(plugin_root),
        "CLAUDE_PLUGIN_DATA": str(data_dir),
        "LANG": "C.UTF-8",
        "TMPDIR": str(tmp_dir),
    }
    assert set(env) == set(ALLOWLISTED_ENV_KEYS), "env keys drifted from ALLOWLISTED_ENV_KEYS"
    return env, [home_dir, data_dir, bin_dir, tmp_dir]


def build_argv(hook: dict, command: str, plugin_root: Path) -> list[str]:
    """R23's two spawn forms. A hook carrying `args` (even an empty list — the
    key's PRESENCE is the signal, not its truthiness) is exec form: the command
    and every args element get the literal substitution, then spawn directly,
    no shell. A hook with no `args` key is shell form: `command` is handed to
    `/bin/sh -c` UNSUBSTITUTED, because the shell itself expands
    `${CLAUDE_PLUGIN_ROOT}` from the environment we just built — substituting it
    here too would just be redundant, not wrong, but the two forms diverging in
    who does the substitution is exactly what the harness documents."""
    if "args" in hook:
        substituted_command = substitute_plugin_root(command, plugin_root)
        substituted_args = [
            substitute_plugin_root(str(arg), plugin_root) for arg in (hook.get("args") or [])
        ]
        return [substituted_command, *substituted_args]
    return ["/bin/sh", "-c", command]


def hook_timeout(hook: dict) -> tuple[int | float, str]:
    """A hook's declared `timeout` is in `ALLOWED_HOOK_KEYS`, which claims the
    gate models it — so it must actually bound the spawn, not just be permitted
    to exist. Bounded at `HOOK_TIMEOUT_SECONDS` regardless: a hook declaring an
    hour must not be allowed to hang this gate for an hour. A missing or
    non-numeric declaration falls back to the gate's own default bound rather
    than crashing on `min(str, int)`."""
    declared = hook.get("timeout")
    if isinstance(declared, (int, float)) and not isinstance(declared, bool) and declared > 0:
        bound = min(declared, HOOK_TIMEOUT_SECONDS)
        return bound, f"declared timeout {declared}s, bounded at {bound}s"
    return HOOK_TIMEOUT_SECONDS, f"no usable declared timeout, default {HOOK_TIMEOUT_SECONDS}s"


def run_hook(
    argv: list[str], payload: str, env: dict[str, str], timeout: int | float
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        argv,
        input=payload,
        capture_output=True,
        text=True,
        timeout=timeout,
        env=env,
    )


def fail_in(state: str, message: str) -> None:
    fail(f"[{state}] {message}")


def brain_verdict_problem(env: dict[str, str], state: str) -> str | None:
    """`puck config hook-state` under `env` must report `brain.set_up` true in the `ds2`
    state and false in `no-ds2`. Returns what is wrong, or None."""
    puck = PLUGIN_ROOT / "bin" / "puck"
    if not puck.is_file():
        return f"{puck} is missing, so the state's brain verdict cannot be read"
    try:
        result = run_hook([str(puck), "config", "hook-state"], "", env, HOOK_TIMEOUT_SECONDS)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return f"`puck config hook-state` could not be run: {exc}"
    if result.returncode != 0:
        return f"`puck config hook-state` exited {result.returncode}: {result.stderr.strip()[:200]}"
    try:
        set_up = json.loads(result.stdout)["brain"]["set_up"]
    except (ValueError, KeyError, TypeError):
        return f"`puck config hook-state` printed no brain.set_up: {result.stdout.strip()[:200]!r}"
    want = state == STATE_DS2
    if set_up is not want:
        return f"brain.set_up is {set_up!r}, want {want!r}: the state does not hold what it is named for"
    return None


def smoke_state(smoked_hooks: list[tuple[str, dict, Path]], state: str, verbose: bool) -> int:
    """Run every smoked hook once in one state of the runner's brain (R-20) and return the
    number of problems. The environment, its `HOME` and its `TMPDIR` are made fresh here and
    removed on every exit."""
    problems = 0
    cleanup_dirs: list[Path] = []
    try:
        env, cleanup_dirs = build_allowlisted_env(REPO_ROOT, PLUGIN_ROOT, state == STATE_DS2)
        # The state must be the state it is named for: `puck config hook-state`, run under
        # the very environment the hooks get, must read brain as set up in `ds2` and as not
        # set up in `no-ds2`. A fixture DS-2 that does not read as set up would make the second
        # run a copy of the first while the gate reports two states.
        verdict_problem = brain_verdict_problem(env, state)
        if verdict_problem:
            fail_in(state, verdict_problem)
            problems += 1
        # The smoke test: exit 0 on hostile stdin (and no output on the two
        # unparseable ones), and exit 0 on a well-formed, event-shaped payload —
        # run the hook exactly as the harness would spawn it.
        for event, hook, script in smoked_hooks:
            command = str(hook.get("command", ""))
            argv = build_argv(hook, command, PLUGIN_ROOT)
            form = "exec" if "args" in hook else "shell"
            bound, bound_desc = hook_timeout(hook)

            for payload in GARBAGE_INPUTS:
                try:
                    result = run_hook(argv, payload, env, bound)
                except subprocess.TimeoutExpired:
                    fail_in(
                        state,
                        f"{script.name} hung on stdin {payload!r} past {bound}s "
                        f"({bound_desc}) — a hook must not block a session"
                    )
                    problems += 1
                    continue
                except OSError as exc:
                    # Warden (#3336 T1 review): an unmodelled `command` shape —
                    # e.g. an exec-form entry whose `command` still carries an
                    # interpreter prefix (`python3 "${CLAUDE_PLUGIN_ROOT}/…"`)
                    # with `args` present — is not a file the OS can exec, and
                    # an uncaught OSError here aborted the whole run with a raw
                    # traceback instead of a `fail()` line, silently skipping
                    # every hook the loop had not reached yet.
                    fail_in(
                        state,
                        f"{script.name} could not be spawned as {argv!r} "
                        f"({form}) for event '{event}': {exc}"
                    )
                    problems += 1
                    continue
                log_verbose(
                    verbose,
                    f"{event} {script.name} ({form}) garbage={payload!r} "
                    f"exit={result.returncode} stdout={result.stdout!r}",
                )
                if event in GUARD_EVENTS:
                    problem = stdout_problem(result.stdout)
                    if problem:
                        fail_in(state, f"{script.name} on stdin {payload!r}: {problem}")
                        problems += 1
                elif payload in UNPARSEABLE_INPUTS and result.stdout.strip():
                    fail_in(
                        state,
                        f"{script.name} emitted output on garbage stdin {payload!r} — "
                        "a hook must not act on a payload it could not understand."
                    )
                    problems += 1
                if result.returncode != 0:
                    fail_in(
                        state,
                        f"{script.name} exited {result.returncode} on stdin {payload!r}. "
                        "A hook must exit 0 on every input — its blast radius is "
                        "every session in every project where the plugin is enabled "
                        "(on PreToolUse, exit 2 blocks the tool call)."
                    )
                    problems += 1

            for payload in render_event_shaped(event):
                try:
                    result = run_hook(argv, payload, env, bound)
                except subprocess.TimeoutExpired:
                    fail_in(
                        state,
                        f"{script.name} hung on the event-shaped input for '{event}' "
                        f"{payload!r} past {bound}s ({bound_desc}) — a hook must not "
                        "block a session"
                    )
                    problems += 1
                    continue
                except OSError as exc:
                    fail_in(
                        state,
                        f"{script.name} could not be spawned as {argv!r} ({form}) "
                        f"for event '{event}' on the event-shaped input: {exc}"
                    )
                    problems += 1
                    continue
                log_verbose(
                    verbose,
                    f"{event} {script.name} ({form}) event-shaped={payload!r} "
                    f"exit={result.returncode} stdout={result.stdout!r}",
                )
                if event in GUARD_EVENTS:
                    problem = stdout_problem(result.stdout)
                    if problem:
                        fail_in(state, f"{script.name} on the event-shaped input for '{event}': {problem}")
                        problems += 1
                if result.returncode != 0:
                    fail_in(
                        state,
                        f"{script.name} exited {result.returncode} on the event-shaped "
                        f"input for '{event}' {payload!r}. A hook must exit 0 "
                        "on every input it is registered for (on PreToolUse, exit 2 blocks the tool call)."
                    )
                    problems += 1
    finally:
        for directory in cleanup_dirs:
            try:
                shutil.rmtree(directory)
            except OSError as exc:
                fail_in(state, f"could not remove {directory}: {exc}")
                problems += 1
    return problems


def main() -> int:
    verbose = "-v" in sys.argv[1:] or "--verbose" in sys.argv[1:]

    if not HOOKS_JSON.is_file():
        # Not an error — the plugin may legitimately ship no hooks. But say so, so a
        # green line is never mistaken for "the hooks were checked".
        print(f"check-hooks: no {HOOKS_JSON.relative_to(REPO_ROOT)} — plugin ships no hooks")
        return 0

    try:
        config = json.loads(HOOKS_JSON.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        fail(f"{HOOKS_JSON} is not readable JSON: {exc}")
        return 1

    events = config.get("hooks")
    if not isinstance(events, dict) or not events:
        fail(
            f"{HOOKS_JSON} has no 'hooks' object, or it is empty — refusing to pass. "
            "A hooks.json that declares nothing is indistinguishable from one whose "
            "contents were lost."
        )
        return 1

    problems = 0
    # (event, hook entry, resolved script path) — the hook entry is kept (not just
    # the script) because R23's spawn form depends on whether it carries `args`.
    checked_hooks: list[tuple[str, dict, Path]] = []

    for event, matchers in events.items():
        if not isinstance(matchers, list) or not matchers:
            fail(f"event '{event}' has no matcher entries")
            problems += 1
            continue
        for matcher in matchers:
            # Warden (#3336 T1 review, third pass): a matcher whose `hooks` key
            # is misspelled contributed ZERO hooks silently via `.get("hooks",
            # [])` — the gate exited 0 with a short, unremarked count, and the
            # count-from-hooks.json verification command in R23 itself KeyErrors
            # on the same shape rather than reporting a mismatch. Reject any
            # matcher shape this gate does not model, the same discipline
            # `ALLOWED_HOOK_KEYS` already applies one level down.
            if not isinstance(matcher, dict):
                fail(f"event '{event}': matcher entry is not an object — {matcher!r}")
                problems += 1
                continue

            extra_matcher_keys = sorted(set(matcher) - ALLOWED_MATCHER_KEYS)
            if extra_matcher_keys:
                fail(
                    f"event '{event}': matcher carries key(s) outside "
                    f"{sorted(ALLOWED_MATCHER_KEYS)} — {extra_matcher_keys}"
                )
                problems += 1
                continue

            if "hooks" not in matcher:
                fail(f"event '{event}': matcher has no 'hooks' key — {matcher!r}")
                problems += 1
                continue

            hooks_list = matcher["hooks"]
            if not isinstance(hooks_list, list):
                fail(f"event '{event}': matcher's 'hooks' is not a list — {hooks_list!r}")
                problems += 1
                continue

            for hook in hooks_list:
                if not isinstance(hook, dict):
                    fail(f"event '{event}': hook entry is not an object — {hook!r}")
                    problems += 1
                    continue

                hook_type = hook.get("type")
                if hook_type != "command":
                    fail(
                        f"event '{event}': hook has type {hook_type!r}, only 'command' "
                        "is supported — the gate does not model any other hook type."
                    )
                    problems += 1
                    continue

                if "shell" in hook:
                    fail(
                        f"event '{event}': hook carries a 'shell' key "
                        f"({hook['shell']!r}) — the gate runs /bin/sh only and does "
                        "not model another shell."
                    )
                    problems += 1
                    continue

                extra_keys = sorted(set(hook) - ALLOWED_HOOK_KEYS)
                if extra_keys:
                    fail(
                        f"event '{event}': hook carries key(s) outside "
                        f"{sorted(ALLOWED_HOOK_KEYS)} — {extra_keys}"
                    )
                    problems += 1
                    continue

                command = str(hook.get("command", ""))
                if not command:
                    fail(f"event '{event}' has a hook with no command")
                    problems += 1
                    continue

                # `finditer`, not `search` — Warden (#3336 T1 review): a chained
                # shell command can reference `${CLAUDE_PLUGIN_ROOT}` more than
                # once (`… && ${CLAUDE_PLUGIN_ROOT}/hooks/b`), and `search` only
                # ever wiring-checked the first. Every reference is validated;
                # the FIRST resolved path is what gets smoke-tested, unchanged.
                matches = list(COMMAND_PATH_RE.finditer(command))
                if not matches:
                    fail(
                        f"event '{event}': command does not reference "
                        f"${{CLAUDE_PLUGIN_ROOT}} — {command!r}. A hook that resolves "
                        "its script any other way breaks when the plugin is installed "
                        "from the versioned cache rather than the source tree."
                    )
                    problems += 1
                    continue

                resolved_scripts: list[Path] = []
                match_failed = False
                for match in matches:
                    # `rel` is untrusted input from hooks.json — `../../../../bin/sh`
                    # matches the same regex and, unvalidated, would pass the
                    # is_file/X_OK checks below on a path outside plugin/ entirely.
                    # LEXICAL containment only — `os.path.normpath` collapses `..`
                    # segments as a string operation, with NO symlink resolution.
                    # A hooks.json author writing `../..` to escape the tree is
                    # what this rejects; a hook script that is itself a symlink
                    # to something outside plugin/ (legitimate — this repo's own
                    # `is_file`/`X_OK` below follow it exactly as before) is not
                    # the same thing and stays allowed.
                    candidate = PLUGIN_ROOT / match.group("rel")
                    normalized = Path(os.path.normpath(str(candidate)))
                    if normalized != PLUGIN_ROOT and PLUGIN_ROOT not in normalized.parents:
                        fail(
                            f"event '{event}': command resolves outside plugin/ — "
                            f"{normalized} (from {match.group(0)!r})"
                        )
                        problems += 1
                        match_failed = True
                        break
                    if not candidate.is_file():
                        fail(f"event '{event}': command points at a missing file — {candidate}")
                        problems += 1
                        match_failed = True
                        break
                    if not os.access(candidate, os.X_OK):
                        fail(f"event '{event}': {candidate.name} is not executable")
                        problems += 1
                        match_failed = True
                        break
                    resolved_scripts.append(candidate)

                if match_failed:
                    continue

                checked_hooks.append((event, hook, resolved_scripts[0]))

    if not checked_hooks:
        fail(
            "hooks.json declares events but no runnable script was resolved — "
            "refusing to exit 0 on an empty target set."
        )
        return 1

    # Lifecycle and guard events both run; the environment is built per state inside
    # `smoke_state`, so a hooks.json whose only group is PreToolUse does not reach it undefined.
    smoked_hooks = [
        (event, hook, script)
        for event, hook, script in checked_hooks
        if event in LIFECYCLE_EVENTS or event in GUARD_EVENTS
    ]

    for state in HOOK_STATES if smoked_hooks else ():
        problems += smoke_state(smoked_hooks, state, verbose)

    if problems:
        fail(f"{problems} problem(s)")
        return 1

    print(f"check-hooks: {len(checked_hooks)} hook script(s) OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
