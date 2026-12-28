#!/usr/bin/env python3
"""test-check-hooks — the seeded-violation suite for scripts/check-hooks.py
(#3336, R24).

⛔ WHY THIS EXISTS. `check-hooks.py`'s own docstring records two prior rounds where
a check that could not fail read as coverage. R23 rewrote the gate to run every
hook AS REGISTERED — exec form spawned directly, shell form through `/bin/sh -c`,
an allowlisted child environment, and a new event-shaped input class — and a
rewrite that size needs its own reconciliation check landing in the SAME change
(`P-TrustworthySignal`), or the gate is least trustworthy in exactly the window it
just changed. Sixteen cases below, (a)-(o), each seeds ONE deliberate violation and
asserts the gate goes RED for it, with the matching message; (p) asserts the gate
stays GREEN against the real, unmodified, currently-staged `hooks.json`. A rewrite
that silently drops a check turns one of (a)-(o) green and this script red.

⛔ THREE CASES ARE RED *ONLY* UNDER A CORRECT GATE, BY CONSTRUCTION — (m), (n) and
(o). Each is written so that the OLD spawn (`[sys.executable, str(script)]`, no
`args`, no allowlisted env) would make it WRONGLY PASS: (m)'s exec-form hook needs
its `args` actually passed to fail; (n)'s shell-form hook needs `CLAUDE_PLUGIN_ROOT`
actually exported to fail; (o)'s hook needs the ambient environment actually
EXCLUDED to fail (it fails when an ambient var it must not see is absent — an
inherited environment would let it through). If a future edit makes any of these
three green, the gate that edit produced is the pre-R23 gate again, not a passing
one.

⛔ THE FIXTURE TREE IS A COPY, NEVER THE REPO'S OWN `plugin/` (the pattern of
`scripts/test-stage-from-index.py`: a throwaway tree per case, torn down after).
Every case calls `make_fixture_tree()`, which copies `scripts/check-hooks.py` and
the currently-staged `plugin/` into a fresh temporary directory, preserving their
relative layout — the copy's own `check-hooks.py` resolves `REPO_ROOT`/
`PLUGIN_ROOT` from `__file__`, so it naturally reads the copy rather than the real
repo. Cases (a)-(o) then overwrite the copy's `plugin/hooks/hooks.json` and add a
seeded script; case (p) leaves the copy untouched, which is what makes it a
meaningful green — it is the real, currently-shipped wiring, run through the
rewritten gate.

⛔ ONE CASE MUTATES `check-hooks.py` ITSELF RATHER THAN ONLY `hooks.json` —
S-CTRL-3, R27(c)'s spawn-form control, and it mutates THE FIXTURE'S COPY inside
the tempdir it tears down, never the repo's own gate. That distinction is the
whole reason the control is expressible here at all: reverting the live file to
the pre-R23 spawn deletes the allowlisted-environment sandbox along with the
spawn form, which is a change no gate should carry even briefly. Read
`verify_s_ctrl_3`'s docstring before touching it — including why the environment
half is deliberately NOT reverted.

⭐ R-20 (#4814) ADDED FOUR CASES, `r20-1` to `r20-4`. The gate runs every registered hook twice,
once with no DS-2 under its `HOME` and once with the fixture, so a hook whose result depends on
whether the runner's brain is set up is red in the state it did not expect: `r20-1` exits 1
only with DS-2, `r20-2` only without. `r20-4` seeds a fixture DS-2 naming a missing `brain.db` and expects red. `r20-3` writes a probe under `tempfile.gettempdir()` and
asserts it landed in a directory the gate made, that the gate removed that directory, and (the
control) that the same predicate fails a copy of the gate with `TMPDIR` dropped from the hook's
environment. Each was red against the gate as it stood before R-20.

Needs `plugin/` staged first — `just stage-plugin` in this worktree. Safe to run
inside `just ci-plugin`: everything happens under `tempfile`, no network, and
S-GATE-7's positive control (the gate's garbage-input exit assertion removed)
still has no mechanized form here — it remains a manual, recorded verification.

⚠ Case (e) sleeps past the gate's own 15 s per-payload bound on every one of its
four payloads (three garbage, one event-shaped) before the gate gives up on it —
that is the one genuinely slow case here, at roughly a minute, and it is priced in:
proving the gate actually bounds a hanging hook needs an actual hang.
"""

from __future__ import annotations

import ast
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
CHECK_HOOKS_SRC = REPO_ROOT / "scripts" / "check-hooks.py"

GATE_TIMEOUT_SECONDS = 180

# R27(c)/S-CTRL-3's seeded revert, as two exact lines of `check-hooks.py`. Kept
# as named constants so the anchor a future edit would break is visible in one
# place rather than buried in a string literal mid-function.
SPAWN_ANCHOR = "            argv = build_argv(hook, command, PLUGIN_ROOT)\n"
SPAWN_REVERTED = "            argv = [sys.executable, str(script)]\n"

# The `${CLAUDE_PLUGIN_ROOT}/<rel>` shape a registration uses, restated here
# rather than imported from `check-hooks.py`. This suite must know INDEPENDENTLY
# what a registration names; importing the thing under test to find out is how a
# seeded-violation suite stops being able to fail.
REGISTERED_PATH_RE = re.compile(r"\$\{CLAUDE_PLUGIN_ROOT\}/(?P<rel>[^\"\'\s]+)")

FAILURES = 0
# Counted, not hardcoded — Warden (#3336 T1 review): a suite's own summary
# line is often a literal ("all 19 cases") with no counter behind it, so
# deleting a `run_case` call leaves the line green and still claiming the old
# total. This increments once per case (including `verify_s_gate_6`), and the
# closing print reads it rather than restating a number by hand.
CASES_RUN = 0


def make_fixture_tree() -> Path:
    """Copy `scripts/check-hooks.py` and the staged `plugin/` tree into a fresh
    temporary directory, preserving their relative layout. The repo's own
    `plugin/` is read, never written."""
    if not PLUGIN_ROOT.is_dir():
        raise SystemExit(
            "test-check-hooks: plugin/ is not staged — run `just stage-plugin` "
            "in this worktree first."
        )
    tmp = Path(tempfile.mkdtemp(prefix="test-check-hooks-"))
    (tmp / "scripts").mkdir()
    shutil.copy2(CHECK_HOOKS_SRC, tmp / "scripts" / "check-hooks.py")
    shutil.copytree(PLUGIN_ROOT, tmp / "plugin", symlinks=True)
    return tmp


def hooks_doc(event: str, hook: dict) -> dict:
    return {"hooks": {event: [{"hooks": [hook]}]}}


def write_hooks_json(tmp: Path, doc: dict) -> None:
    (tmp / "plugin" / "hooks" / "hooks.json").write_text(json.dumps(doc), encoding="utf-8")


def write_script(tmp: Path, name: str, content: str, mode: int = 0o755) -> Path:
    path = tmp / "plugin" / "hooks" / name
    path.write_text(content, encoding="utf-8")
    path.chmod(mode)
    return path


def count_hooks(hooks_json_path: Path) -> int:
    """The same computation R23's own verification one-liner uses
    (`sum(len(m["hooks"]) ...)`), but defensive: `.get("hooks", [])` rather
    than `m["hooks"]`, so a malformed matcher yields a smaller count instead of
    KeyError-ing this helper — Warden's finding that the spec's own count
    criterion cannot even RUN against the shape it's supposed to be measuring."""
    config = json.loads(hooks_json_path.read_text(encoding="utf-8"))
    events = config.get("hooks", {})
    if not isinstance(events, dict):
        return 0
    total = 0
    for matchers in events.values():
        if not isinstance(matchers, list):
            continue
        for matcher in matchers:
            if not isinstance(matcher, dict):
                continue
            hooks_list = matcher.get("hooks", [])
            if isinstance(hooks_list, list):
                total += len(hooks_list)
    return total


def hook_entries(hooks_json_path: Path) -> list[dict]:
    """Every hook entry in a `hooks.json`, flattened across events and matchers.
    Defensive in the same shape `count_hooks` is, and for the same reason: a
    malformed shape must yield fewer entries, never raise out of a helper."""
    config = json.loads(hooks_json_path.read_text(encoding="utf-8"))
    events = config.get("hooks", {})
    entries: list[dict] = []
    if not isinstance(events, dict):
        return entries
    for matchers in events.values():
        if not isinstance(matchers, list):
            continue
        for matcher in matchers:
            if not isinstance(matcher, dict):
                continue
            hooks_list = matcher.get("hooks", [])
            if not isinstance(hooks_list, list):
                continue
            entries.extend(hook for hook in hooks_list if isinstance(hook, dict))
    return entries


def registered_script_names(hooks_json_path: Path, *, exec_form: bool) -> list[str]:
    """The basenames the gate reports for every registration of ONE form. Exec
    form is the entry carrying an `args` key (R23: the key's PRESENCE is the
    signal, not its truthiness); shell form is everything else."""
    names: list[str] = []
    for hook in hook_entries(hooks_json_path):
        if ("args" in hook) != exec_form:
            continue
        match = REGISTERED_PATH_RE.search(str(hook.get("command", "")))
        if match:
            names.append(Path(match.group("rel")).name)
    return names


def run_gate(tmp: Path, extra_env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
    env = dict(os.environ)
    if extra_env:
        env.update(extra_env)
    return subprocess.run(
        [sys.executable, str(tmp / "scripts" / "check-hooks.py")],
        capture_output=True,
        text=True,
        timeout=GATE_TIMEOUT_SECONDS,
        env=env,
    )


def report(case_id: str, description: str, result: subprocess.CompletedProcess[str], expect_exit: int, expect_substr: str | None) -> None:
    global FAILURES, CASES_RUN
    CASES_RUN += 1
    exit_ok = result.returncode == expect_exit
    matched_line = ""
    message_ok = expect_substr is None
    if expect_substr is not None:
        # Cases (a)-(o) assert against a `fail()` line on stderr; case (p)'s
        # green summary line is stdout, and both streams are worth searching
        # here rather than special-casing the one green case by hand.
        for line in (*result.stderr.splitlines(), *result.stdout.splitlines()):
            if expect_substr in line:
                matched_line = line
                message_ok = True
                break
    passed = exit_ok and message_ok
    status = "PASS" if passed else "FAIL"
    print(f"({case_id}) {status} — {description}")
    print(f"    exit={result.returncode} (expected {expect_exit})")
    if expect_substr is not None:
        shown = matched_line if matched_line else f"<no line contained {expect_substr!r}>"
        print(f"    matched: {shown}")
    if not passed:
        FAILURES += 1
        print(f"    stderr: {result.stderr.strip()[:500]}")
        print(f"    stdout: {result.stdout.strip()[:500]}")


def run_case(
    case_id: str,
    description: str,
    seed,
    expect_exit: int,
    expect_substr: str | None = None,
    extra_env: dict[str, str] | None = None,
    expect_substr_fn=None,
) -> None:
    """`expect_substr_fn(tmp) -> str`, when given, is called AFTER seeding (or
    after `make_fixture_tree()` alone, if `seed` is None) and its result is
    used instead of `expect_substr` — for an assertion that depends on the
    fixture's own state, such as case (p)'s exact hook count."""
    tmp = make_fixture_tree()
    try:
        if seed is not None:
            seed(tmp)
        substr = expect_substr_fn(tmp) if expect_substr_fn is not None else expect_substr
        result = run_gate(tmp, extra_env=extra_env)
        report(case_id, description, result, expect_exit, substr)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ─── (a)-(d): exits 1 on exactly one of the three GARBAGE_INPUTS, or on the
# event-shaped input, and nothing else. Shell form throughout — exercising the
# exec-form spawn is (m)'s job. ────────────────────────────────────────────────


def seed_a(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import sys\n"
        "sys.exit(1 if sys.stdin.read() == 'not json at all\\n' else 0)\n"
    )
    write_script(tmp, "case-a", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-a"'},
        ),
    )


def seed_b(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import sys\n"
        "sys.exit(1 if sys.stdin.read() == '{}\\n' else 0)\n"
    )
    write_script(tmp, "case-b", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-b"'},
        ),
    )


def seed_c(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import sys\n"
        "sys.exit(1 if sys.stdin.read() == '{\"cwd\":\"/nonexistent/nope\"}\\n' else 0)\n"
    )
    write_script(tmp, "case-c", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-c"'},
        ),
    )


def seed_d(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import sys\n"
        "data = sys.stdin.read()\n"
        "sys.exit(1 if '\"session_id\":\"check-hooks\"' in data else 0)\n"
    )
    write_script(tmp, "case-d", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-d"'},
        ),
    )


def seed_e(tmp: Path) -> None:
    # Sleeps past the bound on its FIRST invocation only — a marker file next
    # to the script (inside this case's own fresh fixture tree, so nothing
    # carries over between cases) records that the hang already happened.
    # Same red, same reason (the gate's TimeoutExpired path), at the cost of
    # one ~15s wait instead of one per payload (~60s: three garbage inputs
    # plus the event-shaped one, all hitting the same fixed hook).
    content = (
        "#!/usr/bin/env python3\n"
        "import pathlib, sys, time\n"
        "sys.stdin.read()\n"
        "marker = pathlib.Path(__file__).with_name('.case-e-fired')\n"
        "if not marker.exists():\n"
        "    marker.write_text('1')\n"
        "    time.sleep(20)\n"
        "sys.exit(0)\n"
    )
    write_script(tmp, "case-e", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-e"'},
        ),
    )


def seed_f(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import sys\n"
        "data = sys.stdin.read()\n"
        "if data == 'not json at all\\n':\n"
        "    print('leak')\n"
        "sys.exit(0)\n"
    )
    write_script(tmp, "case-f", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-f"'},
        ),
    )


def seed_g(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import sys\n"
        "data = sys.stdin.read()\n"
        "if data == '{}\\n':\n"
        "    print('leak')\n"
        "sys.exit(0)\n"
    )
    write_script(tmp, "case-g", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-g"'},
        ),
    )


def seed_h(tmp: Path) -> None:
    content = "#!/usr/bin/env python3\nimport sys\nsys.exit(0)\n"
    write_script(tmp, "case-h", content, mode=0o644)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-h"'},
        ),
    )


def seed_i(tmp: Path) -> None:
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/does-not-exist"',
            },
        ),
    )


def seed_j(tmp: Path) -> None:
    write_hooks_json(
        tmp,
        hooks_doc("SessionStart", {"type": "command", "command": "/bin/true"}),
    )


def seed_k(tmp: Path) -> None:
    write_hooks_json(tmp, {"hooks": {}})


def seed_l(tmp: Path) -> None:
    write_hooks_json(tmp, {"hooks": {"SessionStart": []}})


def seed_m(tmp: Path) -> None:
    # Two properties in one case, both from R23's exec-form clause: `args` is
    # actually passed through (a gate that drops `args` entirely would never
    # see 'marker'), AND `${CLAUDE_PLUGIN_ROOT}` is substituted in EVERY args
    # element, not just `command` (a gate that substitutes only `command` would
    # hand this hook the literal, unexpanded placeholder string, which is not
    # an absolute path).
    content = (
        "#!/usr/bin/env python3\n"
        "import os, sys\n"
        "sys.exit(\n"
        "    1\n"
        "    if len(sys.argv) > 2 and sys.argv[1] == 'marker' and os.path.isabs(sys.argv[2])\n"
        "    else 0\n"
        ")\n"
    )
    write_script(tmp, "case-m", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-m",
                "args": ["marker", "${CLAUDE_PLUGIN_ROOT}/hooks/case-m"],
            },
        ),
    )


def seed_n(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import os, sys\n"
        "sys.exit(1 if os.environ.get('CLAUDE_PLUGIN_ROOT') else 0)\n"
    )
    write_script(tmp, "case-n", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-n"'},
        ),
    )


def seed_o(tmp: Path) -> None:
    content = (
        "#!/usr/bin/env python3\n"
        "import os, sys\n"
        "sys.exit(1 if 'PUCK_STASH_DISABLE' not in os.environ else 0)\n"
    )
    write_script(tmp, "case-o", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-o"'},
        ),
    )


def seed_q(tmp: Path) -> None:
    # R23's structural checks (`type`, `shell`, extra keys) are new in this
    # rewrite and R24's (a)-(p) list, being locked before the rewrite landed,
    # does not enumerate them. (q)-(s) are additive, not part of that locked
    # list, seeding one violation per new structural check so a future edit
    # that drops one of them still has a reconciliation check to catch it.
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "prompt", "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-q"},
        ),
    )


def seed_r(tmp: Path) -> None:
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-r",
                "shell": "bash",
            },
        ),
    )


def seed_s(tmp: Path) -> None:
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-s",
                "env": {},
            },
        ),
    )


# ─── (t)-(z): Warden's #3336 T1 review round 2, none in R24's locked list ─────
#
# (q)-(s) proved the gate REJECTS a hook shape it does not model — the SAME
# class Warden's second pass then found had no case for the allowlist's own
# VALUES (only its key NAMES were ever asserted). Mutating `"HOME":
# str(home_dir)` / `"PATH": str(bin_dir)` to `os.environ.get(...)` left every
# case above green. (t) and (u) close that; (v) closes `timeout` being
# allowlisted but never honoured; (w)-(z) close the matcher-level and spawn
# gaps the third pass found.

HOME_SENTINEL = "/nonexistent/check-hooks-home-sentinel-3336"


def seed_t(tmp: Path) -> None:
    # Polarity matches (o): the hook exits 1 when it sees something OTHER than
    # the sentinel — i.e. when the gate correctly handed it a fresh tempdir
    # instead of leaking the ambient HOME this test sets on check-hooks.py's
    # OWN process. A gate that inherits HOME sees the sentinel, exits 0, and
    # the case's `expect_exit=1` then fails — exactly what Warden's mutation
    # (`os.environ.get("HOME", ...)`) produced: 19 of 19 green.
    content = (
        "#!/usr/bin/env python3\n"
        "import os, sys\n"
        f"sys.exit(1 if os.environ.get('HOME') != {HOME_SENTINEL!r} else 0)\n"
    )
    write_script(tmp, "case-t", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-t"'},
        ),
    )


PATH_SENTINEL = f"/nonexistent/check-hooks-path-sentinel-3336-a{os.pathsep}/nonexistent/check-hooks-path-sentinel-3336-b"


def seed_u(tmp: Path) -> None:
    # `os.pathsep in PATH` checks the shape, since probing for a named binary
    # depends on the machine. ⚠ POLARITY IS THE OPPOSITE OF (t): a
    # correct, isolated gate hands this hook exactly ONE directory (the
    # allowlist's own `python3`/`sh` symlink dir) — no separator, exits 0,
    # quiet pass, matching `run_case`'s `expect_exit=0` below. A gate that
    # inherits this test's own (deliberately two-entry, via `extra_env`) PATH
    # hands the hook a separator — exits 1 — and `expect_exit=0` then fails,
    # which is the detector. `PATH_SENTINEL` is set explicitly (like (t)'s
    # `HOME_SENTINEL`) rather than relied on ambiently, so this case is
    # deterministic regardless of how many entries the real caller's PATH has.
    content = (
        "#!/usr/bin/env python3\n"
        "import os, sys\n"
        "sys.exit(1 if os.pathsep in os.environ.get('PATH', '') else 0)\n"
    )
    write_script(tmp, "case-u", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-u"'},
        ),
    )


def seed_v(tmp: Path) -> None:
    # Declares `"timeout": 1` and sleeps 3s. A gate that honours the declared
    # bound (min(1, HOOK_TIMEOUT_SECONDS)) kills it at ~1s — TimeoutExpired,
    # red, fast. A gate that ignores `timeout` and always waits the fixed 15s
    # default lets the 3s sleep complete normally — exit 0, green, and this
    # case's `expect_exit=1` fails. All three real hooks declare `timeout: 10`,
    # so a hook that grows past its declared bound would be silently let
    # through in every real session under the unfixed gate.
    content = (
        "#!/usr/bin/env python3\n"
        "import sys, time\n"
        "sys.stdin.read()\n"
        "time.sleep(3)\n"
        "sys.exit(0)\n"
    )
    write_script(tmp, "case-v", content)
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-v"',
                "timeout": 1,
            },
        ),
    )


def seed_w(tmp: Path) -> None:
    # A misspelled matcher key ("hook" for "hooks") used to contribute ZERO
    # hooks via `.get("hooks", [])`, silently — the gate exited 0 with a short
    # count no one noticed shrank. No script needed: the gate must reject this
    # before ever trying to resolve one.
    write_hooks_json(
        tmp,
        {
            "hooks": {
                "SessionStart": [
                    {"hook": [{"type": "command", "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-w"}]}
                ]
            }
        },
    )


def seed_x(tmp: Path) -> None:
    # A matcher entry that is a bare string, not an object — one of the two
    # container shapes Warden named that produced a traceback rather than a
    # `fail()` line before the `isinstance(matcher, dict)` guard existed.
    write_hooks_json(tmp, {"hooks": {"SessionStart": ["not-a-matcher-object"]}})


def seed_y(tmp: Path) -> None:
    # A matcher whose `hooks` value is a dict, not a list — the second
    # container shape.
    write_hooks_json(
        tmp,
        {
            "hooks": {
                "SessionStart": [
                    {"hooks": {"type": "command", "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-y"}}
                ]
            }
        },
    )


def seed_z(tmp: Path) -> None:
    # Exec form (`args` present) whose `command` still carries an interpreter
    # prefix — the shape someone converting a shell-form hook to exec form by
    # hand would write. The REGEX-CAPTURED path (`hooks/case-z`) is a real,
    # executable file, so the earlier `is_file`/`X_OK` structural check passes
    # clean — the divergence is that `build_argv` spawns the WHOLE `command`
    # STRING as argv[0], quotes and `python3 ` prefix included, which is not a
    # file that exists under that literal (space- and quote-containing) name.
    # Spawned directly, that raised `FileNotFoundError` uncaught before the
    # OSError wrap existed, aborting the whole gate run with a raw traceback
    # instead of a `fail()` line and skipping every hook after it.
    write_script(tmp, "case-z", "#!/usr/bin/env python3\nimport sys\nsys.exit(0)\n")
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-z"',
                "args": [],
            },
        ),
    )


def seed_chain(tmp: Path) -> None:
    # A chained shell command referencing `${CLAUDE_PLUGIN_ROOT}` twice — only
    # the SECOND reference is broken (points at a file that does not exist).
    # `COMMAND_PATH_RE.search` (pre-fix) only ever inspected the first match,
    # so this chain wiring-checked clean under the old code.
    write_script(tmp, "case-chain-a", "#!/usr/bin/env python3\nimport sys\nsys.exit(0)\n")
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": (
                    'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-chain-a" && '
                    'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-chain-missing"'
                ),
            },
        ),
    )


def seed_escape(tmp: Path) -> None:
    # `rel` from hooks.json, unvalidated, resolving outside plugin/ entirely —
    # Warden's literal example. `sh` itself always exists at this absolute
    # path on any POSIX box the gate runs on, which is exactly the danger: a
    # traversal like this would wiring-check clean and then execute a real
    # system binary as a "plugin hook".
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {
                "type": "command",
                "command": '"${CLAUDE_PLUGIN_ROOT}/../../../../../../../../bin/sh"',
            },
        ),
    )


def seed_misspelled_verb(tmp: Path) -> None:
    # R20 (#3716): the REAL staged registration of `puck canon session-agent`,
    # with its verb misspelled. Nothing else in the tree changes, so the only
    # thing that can turn the gate red is the real binary refusing an unknown
    # verb (clap usage error, exit 2) — the gate can go red on this hook, so
    # its green means something. The registration is FOUND, never assumed: an
    # absent entry raises here instead of leaving a case that seeds nothing.
    hooks_json = tmp / "plugin" / "hooks" / "hooks.json"
    doc = json.loads(hooks_json.read_text(encoding="utf-8"))
    seeded = 0
    for matchers in doc["hooks"].values():
        for matcher in matchers:
            for hook in matcher["hooks"]:
                if hook.get("args") == ["canon", "session-agent"]:
                    hook["args"] = ["canon", "no-such-verb"]
                    seeded += 1
    if seeded != 1:
        raise SystemExit(
            f"test-check-hooks: expected exactly one `canon session-agent` "
            f"registration in the staged hooks.json, found {seeded}"
        )
    write_hooks_json(tmp, doc)


# ─── PreToolUse under the gate (#4142 R2, docs/specs/2026-11-03-subagent-state.md) ───
#
# `puck hook resume-guard` is registered on `PreToolUse` with `matcher:"SendMessage"` and
# `onFailure:"block"`. A PreToolUse hook is NOT a lifecycle hook (a deny is its job, so the
# lifecycle silence rule must not apply), but the gate must still run it as registered on
# the hostile and event-shaped inputs, requiring exit 0 and stdout that is empty or ONE JSON
# object. These seeds are the red phase: until the gate carries that, every one of them is red.

PT_DENY_JSON = '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"seeded"}}'


def pt_hook(**changes: object) -> dict:
    hook: dict = {
        "type": "command",
        "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-pt",
        "timeout": 10,
        "onFailure": "block",
    }
    hook.update(changes)
    # `onFailure=None` omits the key: the violation seeds below do not carry it, so that today
    # (and in any build that has not learned to run PreToolUse) they fail because the hook was
    # not RUN, not because the key is unknown. The controls pt-1 to pt-3 and pt-11 carry it.
    return {k: v for k, v in hook.items() if v is not None}


def add_pt(tmp: Path, content: str, *, only: bool = False, **changes: object) -> None:
    """Register `hooks/case-pt` (body `content`) under PreToolUse/SendMessage, either added to
    the staged hooks.json or, with `only`, as the whole file (a PreToolUse-only group)."""
    write_script(tmp, "case-pt", content)
    entry = {"matcher": "SendMessage", "hooks": [pt_hook(**changes)]}
    if only:
        write_hooks_json(tmp, {"hooks": {"PreToolUse": [entry]}})
        return
    hooks_json = tmp / "plugin" / "hooks" / "hooks.json"
    doc = json.loads(hooks_json.read_text(encoding="utf-8"))
    doc["hooks"].setdefault("PreToolUse", []).append(entry)
    write_hooks_json(tmp, doc)


def pt_script(body: str) -> str:
    return "#!/usr/bin/env python3\nimport sys\ndata = sys.stdin.read()\n" + body


def seed_pt_deny_json_everywhere(tmp: Path) -> None:
    # Prints one deny object on every input, the garbage ones included, and exits 0: legal for
    # PreToolUse, and a violation of the silence rule that holds for lifecycle events.
    add_pt(tmp, pt_script(f"print({PT_DENY_JSON!r})\n"))


def seed_pt_only_group(tmp: Path) -> None:
    add_pt(tmp, pt_script(f"print({PT_DENY_JSON!r})\n"), only=True)


def seed_pt_empty_stdout(tmp: Path) -> None:
    add_pt(tmp, pt_script(""))


def seed_pt_only_group_exit_1(tmp: Path) -> None:
    # No `onFailure` here on purpose: today's gate does not run PreToolUse hooks at all, so
    # this fails for the one reason the spec names (not run), and a build that widens the
    # gate to PreToolUse but leaves `env` undefined in a PreToolUse-only group dies with a
    # NameError traceback instead of the `exited 1` line.
    write_script(tmp, "case-pt", pt_script("sys.exit(1)\n"))
    write_hooks_json(tmp, {"hooks": {"PreToolUse": [{"matcher": "SendMessage", "hooks": [{"type": "command", "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-pt", "timeout": 10}]}]}})


def seed_pt_exit_1_on_garbage(tmp: Path) -> None:
    add_pt(tmp, pt_script("sys.exit(1 if data == 'not json at all\\n' else 0)\n"), onFailure=None)


def seed_pt_exit_1_on_event_shaped(tmp: Path) -> None:
    add_pt(tmp, pt_script("sys.exit(1 if 'PreToolUse' in data else 0)\n"), onFailure=None)


def seed_pt_stdout_not_json(tmp: Path) -> None:
    add_pt(tmp, pt_script("print('hello, not json')\n"), onFailure=None)


def seed_pt_two_json_objects(tmp: Path) -> None:
    add_pt(tmp, pt_script("print('{}')\nprint('{}')\n"), onFailure=None)


def seed_pt_json_array(tmp: Path) -> None:
    add_pt(tmp, pt_script("print('[]')\n"), onFailure=None)


def seed_pt_exit_1_on_guard_shaped(tmp: Path) -> None:
    # Exits 1 ONLY on an input that carries `SendMessage`, i.e. a guard-shaped payload. A gate
    # that never feeds a PreToolUse hook such an input (or drops it) cannot see this.
    add_pt(tmp, pt_script("sys.exit(1 if 'SendMessage' in data else 0)\n"), onFailure=None)


def seed_pt_stdout_not_json_on_guard_shaped(tmp: Path) -> None:
    # Prints non-JSON and exits 0 ONLY on a payload that carries `SendMessage`: catches a gate
    # that checks stdout on the hostile inputs but not on the event/guard-shaped one.
    add_pt(tmp, pt_script("print('not json') if 'SendMessage' in data else None\n"), onFailure=None)


def _pt_puck_entry(tmp: Path, verb: str, on_failure: str | None) -> None:
    hooks_json = tmp / "plugin" / "hooks" / "hooks.json"
    doc = json.loads(hooks_json.read_text(encoding="utf-8"))
    entry = {
        "matcher": "SendMessage",
        "hooks": [
            {
                "type": "command",
                "command": "${CLAUDE_PLUGIN_ROOT}/bin/puck",
                "args": ["hook", verb],
                "timeout": 10,
            }
        ],
    }
    if on_failure is not None:
        entry["hooks"][0]["onFailure"] = on_failure
    doc["hooks"].setdefault("PreToolUse", []).append(entry)
    write_hooks_json(tmp, doc)


def seed_pt_puck_misspelled_verb(tmp: Path) -> None:
    # The registration shape of `puck hook resume-guard`, verb misspelled: clap exits 2, and on
    # PreToolUse with `onFailure:"block"` that would block every SendMessage in the session.
    _pt_puck_entry(tmp, "no-such-verb", None)


def seed_pt_puck_real_verb(tmp: Path) -> None:
    # Control: the same registration shape on a verb that exists and exits 0 on every input.
    _pt_puck_entry(tmp, "retro-opening", "block")


# ─── UserPromptExpansion under the gate (#4129 R5, docs/specs/2026-11-03-subagent-state.md) ───
#
# `puck hook close-mark` is registered on `UserPromptExpansion` (no matcher) and on `PreToolUse`
# (matcher `Skill`). Exit 2 on either blocks every slash command or `Skill` call in every repo, so
# the gate must RUN the `UserPromptExpansion` registration as the harness would: R5 says
# "`UserPromptExpansion` joins `LIFECYCLE_EVENTS`", which also brings the silence rule on
# unparseable stdin and `{}` ("Unparseable stdin and `{}` are silent"). An event the gate skips
# is an unrun registration, and a green gate over it reads as coverage. Each seed below is red
# until the event joins `LIFECYCLE_EVENTS`.


def add_ue(tmp: Path, content: str) -> None:
    """Register `hooks/case-ue` (body `content`) under UserPromptExpansion, no matcher."""
    write_script(tmp, "case-ue", content)
    hooks_json = tmp / "plugin" / "hooks" / "hooks.json"
    doc = json.loads(hooks_json.read_text(encoding="utf-8"))
    doc["hooks"].setdefault("UserPromptExpansion", []).append(
        {"hooks": [{"type": "command", "command": "${CLAUDE_PLUGIN_ROOT}/hooks/case-ue", "timeout": 10}]}
    )
    write_hooks_json(tmp, doc)


def seed_ue_output_on_garbage(tmp: Path) -> None:
    # Prints on every input and exits 0: a violation of the silence rule that holds for lifecycle events.
    add_ue(tmp, pt_script("print('hello')\n"))


def seed_ue_exit_1_on_garbage(tmp: Path) -> None:
    add_ue(tmp, pt_script("sys.exit(1 if data == 'not json at all\\n' else 0)\n"))


def seed_ue_exit_1_on_event_shaped(tmp: Path) -> None:
    # Exits 1 only on the event-shaped input, which names the event: a gate that never feeds a
    # UserPromptExpansion hook that input cannot see this.
    add_ue(tmp, pt_script("sys.exit(1 if 'UserPromptExpansion' in data else 0)\n"))


def seed_ue_silent_exit_0(tmp: Path) -> None:
    add_ue(tmp, pt_script(""))


def _ue_puck_entry(tmp: Path, verb: str) -> None:
    hooks_json = tmp / "plugin" / "hooks" / "hooks.json"
    doc = json.loads(hooks_json.read_text(encoding="utf-8"))
    doc["hooks"].setdefault("UserPromptExpansion", []).append(
        {
            "hooks": [
                {"type": "command", "command": "${CLAUDE_PLUGIN_ROOT}/bin/puck", "args": ["hook", verb], "timeout": 10}
            ]
        }
    )
    write_hooks_json(tmp, doc)


def seed_ue_puck_misspelled_verb(tmp: Path) -> None:
    # The registration shape of `puck hook close-mark`, verb misspelled: clap exits 2, and on
    # UserPromptExpansion that would block every slash command.
    _ue_puck_entry(tmp, "close-mak")


def seed_ue_puck_real_verb(tmp: Path) -> None:
    # Control: the same registration shape on a verb that exists, is silent on `{}` and exits 0.
    _ue_puck_entry(tmp, "retro-opening")


# ─── R-20 (#4814): every hook runs in both states of the runner's brain, under a TMPDIR the
# gate makes and removes ─────────────────────────────────────────────────────────────────────

DS2_RELATIVE = ".config/puck/brain.toml"


def state_dependent_hook(exit_one_when_ds2_exists: bool) -> str:
    """A stand-in hook whose exit status depends on whether DS-2 exists under its `HOME`: it
    exits 1 only when the file exists (`exit_one_when_ds2_exists`) or only when it does not."""
    return (
        "#!/usr/bin/env python3\n"
        "import os, sys\n"
        f"exists = os.path.exists(os.path.join(os.environ['HOME'], {DS2_RELATIVE!r}))\n"
        f"sys.exit(1 if exists == {exit_one_when_ds2_exists!r} else 0)\n"
    )


def seed_r20_exits_1_with_ds2(tmp: Path) -> None:
    write_script(tmp, "case-r20-with", state_dependent_hook(True))
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-r20-with"'},
        ),
    )


def seed_r20_exits_1_without_ds2(tmp: Path) -> None:
    write_script(tmp, "case-r20-without", state_dependent_hook(False))
    write_hooks_json(
        tmp,
        hooks_doc(
            "SessionStart",
            {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-r20-without"'},
        ),
    )


# The seeded run that drops `TMPDIR` from the hook's environment: one exact line of the
# fixture's COPY of `check-hooks.py`, in `run_hook`. Named here so the anchor a future edit
# would break is visible in one place.
TMPDIR_ANCHOR = "        env=env,\n"
TMPDIR_DROPPED = '        env={k: v for k, v in env.items() if k != "TMPDIR"},\n'


def probe_findings(*, drop_tmpdir: bool) -> tuple[list[str], str, bool]:
    """Runs the gate (or its copy with `TMPDIR` dropped from the hook's environment) over a
    stand-in hook that writes a probe file under `tempfile.gettempdir()` and logs where. Returns
    (findings, description of what was observed, whether the seed applied). No findings means: every probe landed in a
    directory the gate made (`check-hooks-tmp-*`), the gate removed each, and nothing leaked
    into this process's own temp directory."""
    nonce = f"probe-{os.getpid()}-{os.urandom(4).hex()}"
    leak_dir = Path(tempfile.gettempdir())
    leaked = leak_dir / nonce
    tmp = make_fixture_tree()
    findings: list[str] = []
    seen = ""
    try:
        log = tmp / "probe.log"
        content = (
            "#!/usr/bin/env python3\n"
            "import os, sys, tempfile\n"
            "d = tempfile.gettempdir()\n"
            f"open(os.path.join(d, {nonce!r}), 'w').close()\n"
            f"present = {nonce!r} in os.listdir(d)\n"
            f"open({str(log)!r}, 'a').write(f'{{d}}\\t{{present}}\\n')\n"
            "sys.exit(0)\n"
        )
        write_script(tmp, "case-r20-probe", content)
        write_hooks_json(
            tmp,
            hooks_doc(
                "SessionStart",
                {"type": "command", "command": 'python3 "${CLAUDE_PLUGIN_ROOT}/hooks/case-r20-probe"'},
            ),
        )
        if drop_tmpdir:
            gate = tmp / "scripts" / "check-hooks.py"
            text = gate.read_text(encoding="utf-8")
            if text.count(TMPDIR_ANCHOR) != 1:
                return ([], f"the anchor {TMPDIR_ANCHOR!r} appears {text.count(TMPDIR_ANCHOR)} times", False)
            gate.write_text(text.replace(TMPDIR_ANCHOR, TMPDIR_DROPPED), encoding="utf-8")
        result = run_gate(tmp)
        if result.returncode != 0:
            findings.append(f"the gate exited {result.returncode}: {result.stderr.strip()[:300]}")
        rows = [line.split("\t") for line in log.read_text(encoding="utf-8").splitlines()] if log.exists() else []
        seen = f"{len(rows)} probe(s) logged: {sorted({r[0] for r in rows})}"
        if not rows:
            findings.append("the stand-in hook logged no probe (it never ran)")
        for directory, present in rows:
            if not Path(directory).name.startswith("check-hooks-tmp-"):
                findings.append(f"the probe landed in {directory}, not in a directory the gate made")
            if present != "True":
                findings.append(f"the probe was not listed in {directory} after the write")
            if Path(directory).exists():
                findings.append(f"{directory} still exists after the run; the gate did not remove it")
        if leaked.exists():
            findings.append(f"the probe leaked into this process's own temp directory: {leaked}")
    finally:
        # A seeded run may have written the probe into a REAL directory; remove exactly the
        # file this run named, and only that.
        for candidate in {leaked, Path("/tmp") / nonce}:
            if candidate.is_file():
                candidate.unlink()
        shutil.rmtree(tmp, ignore_errors=True)
    return sorted(set(findings)), seen, True


def verify_r20_tmpdir_probe() -> None:
    """R-20: a hook that writes under `tempfile.gettempdir()` leaves its file inside the
    directory `check-hooks.py` made, that directory is gone after the run, and a run with
    `TMPDIR` dropped from the hook's environment is caught by the same predicate (the control:
    a predicate that cannot fail proves nothing)."""
    global FAILURES, CASES_RUN
    CASES_RUN += 1
    green, green_seen, _ = probe_findings(drop_tmpdir=False)
    red, red_seen, seeded = probe_findings(drop_tmpdir=True)
    # A seed that never applied is a FAILURE (as S-CTRL-3's anchor miss is), and the red run
    # must name the location finding, not merely be non-empty.
    located = any("the probe landed in" in f and "not in a directory the gate made" in f for f in red)
    ok = not green and seeded and located
    print(f"(r20-3) {'PASS' if ok else 'FAIL'} — the probe stays inside the gate's own TMPDIR, and the dropped-TMPDIR run is caught")
    print(f"    real gate: {green_seen}; findings: {green or 'none'}")
    print(f"    TMPDIR dropped: {red_seen}; seed applied: {seeded}; location finding: {located}; findings: {red or 'NONE (the predicate cannot fail)'}")
    if not ok:
        FAILURES += 1


DB_ANCHOR = '        (home_dir / "brain.db").write_bytes(b"")\n'


def verify_r20_ds2_state_reads_as_set_up() -> None:
    """The `ds2` state must hold what it is named for. A copy of the gate whose fixture DS-2
    names a `brain.db` that was never created leaves brain not set up in `ds2`; the gate must go
    red on it, naming the state and the verdict. A seed whose anchor did not match is a FAILURE,
    and the unmodified gate is the green control."""
    global FAILURES, CASES_RUN
    CASES_RUN += 1
    tmp = make_fixture_tree()
    try:
        control = run_gate(tmp)
        gate = tmp / "scripts" / "check-hooks.py"
        text = gate.read_text(encoding="utf-8")
        seeded = text.count(DB_ANCHOR) == 1
        red = None
        if seeded:
            gate.write_text(text.replace(DB_ANCHOR, ""), encoding="utf-8")
            red = run_gate(tmp)
        line = next(
            (l for l in (red.stderr.splitlines() if red else []) if "[ds2] brain.set_up is False, want True" in l),
            "",
        )
        ok = control.returncode == 0 and seeded and red is not None and red.returncode == 1 and bool(line)
        print(f"(r20-4) {'PASS' if ok else 'FAIL'} — a fixture DS-2 naming a missing brain.db turns the gate red")
        print(f"    control exit={control.returncode}; seed applied: {seeded}; seeded exit={red.returncode if red else None}")
        print(f"    matched: {line or '<no [ds2] brain.set_up line>'}")
        if not ok:
            FAILURES += 1
            if red:
                print(f"    stderr: {red.stderr.strip()[:500]}")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def check_gate_inputs_never_name_the_close() -> None:
    """CONTROL, green before and after. `scripts/check-hooks.py` feeds the hooks it runs payloads
    with `session_id` "check-hooks" and an allowlisted environment whose `TMPDIR` is a directory
    the gate makes and removes (R-20, #4814; it carried none before, so `std::env::temp_dir()` was
    the REAL `/tmp`). If one of the gate's own inputs ever named `end-session`, `just ci` would
    write a close marker on every run. R5 does not say so; this is the inference from its marker
    location, pinned so the first change that adds such an input is red."""
    global FAILURES, CASES_RUN
    CASES_RUN += 1
    src = CHECK_HOOKS_SRC.read_text(encoding="utf-8")
    control_ok = "GUARD_SHAPED_INPUTS" in src and "EVENT_SHAPED_INPUTS" in src
    clean = "end-session" not in src
    ok = control_ok and clean
    print(f"(ue-7) {'PASS' if ok else 'FAIL'} — no input check-hooks.py feeds a hook names the close")
    if not ok:
        FAILURES += 1
        print(f"    control instrument found its constants: {control_ok}; source free of 'end-session': {clean}")


def verify_s_gate_6() -> None:
    """R23's own S-GATE-6, amended (revision 4): a seeded env-printing
    hook registered ONCE PER FORM. Exec form must see exactly the seven allowlisted
    names; shell form must see those seven plus exactly `PWD`, `SHLVL` and `_` — the
    three names `/bin/sh` itself sets (measured on Darwin 25.6.0: `["/bin/sh",
    "-c", "/usr/bin/env"]` against an otherwise-identical six-name environment
    printed nine; `TMPDIR` joined the allowlist under R-20, #4814, so it is ten
    now). The allowlist the gate BUILDS stays seven either way; this asserts
    what the CHILD actually observes, which is a different thing and the whole
    point of stating the row per form. Not one of R24's (a)-(p) — R23's own
    criterion — but mechanized here rather than left to a one-off manual run, so
    it re-fires on every `ci-plugin`.

    ⛔ THE SEEDED HOOK IS A SYMLINK TO `/usr/bin/env`, NOT A PYTHON SCRIPT.
    MEASURED (#3336): a Python-interpreted seeded hook adds a SEVENTH name of its
    own making — CPython on Darwin sets `__CF_USER_TEXT_ENCODING` on itself during
    interpreter start-up, regardless of what env dict it was launched with (proven
    by launching it with an explicit two-key env containing neither `__CF_…` nor
    anything CoreFoundation-related, and it still appears). That is the CHILD
    polluting its OWN environ after the fact, not the gate inheriting or leaking
    anything — `/usr/bin/env` launched the same way, same explicit env, adds
    nothing. So the fixture is `env` precisely to measure what the GATE passes,
    without a second, unrelated runtime's own start-up behaviour riding along.
    The real hooks in this repo ARE Python and so DO pick up `__CF_USER_TEXT_ENCODING`
    on this platform; that is a fact about CPython on Darwin, not a violation of
    R23's allowlist, and widening `ALLOWLISTED_ENV_KEYS` or `expected_exec`/
    `expected_shell` to absorb it is exactly the move this file's own docstring
    forbids — do not do it.

    ⚠ A BYTE COPY OF `/usr/bin/env` DOES NOT WORK HERE — Darwin's code-signing
    enforcement SIGKILLs (-9) a copy of a SIP-protected system binary the moment
    it is relocated (measured: `shutil.copy2` also fails earlier, at `chflags`,
    with `PermissionError`; `ditto` refuses to even read the source). A SYMLINK
    is the right shape: the gate's PLUGIN_ROOT-containment check (added #3336 T1
    review round 2, guarding `../../../../bin/sh`-style traversal in `rel`) is
    LEXICAL — `os.path.normpath`, no symlink resolution — so it validates what
    hooks.json DECLARES, not what a legitimate on-disk symlink points AT; the
    existing `is_file`/`X_OK` checks already follow the symlink correctly, as
    they did before that check existed."""
    global FAILURES, CASES_RUN
    CASES_RUN += 1
    expected_exec = {
        "HOME",
        "PATH",
        "CLAUDE_PROJECT_DIR",
        "CLAUDE_PLUGIN_ROOT",
        "CLAUDE_PLUGIN_DATA",
        "LANG",
        "TMPDIR",
    }
    expected_shell = expected_exec | {"PWD", "SHLVL", "_"}

    tmp = make_fixture_tree()
    try:
        env_exec_path = tmp / "plugin" / "hooks" / "env-exec"
        env_shell_path = tmp / "plugin" / "hooks" / "env-shell"
        env_exec_path.symlink_to("/usr/bin/env")
        env_shell_path.symlink_to("/usr/bin/env")
        write_hooks_json(
            tmp,
            {
                "hooks": {
                    "SessionStart": [
                        {
                            "hooks": [
                                {
                                    "type": "command",
                                    "command": "${CLAUDE_PLUGIN_ROOT}/hooks/env-exec",
                                    "args": [],
                                },
                                {
                                    "type": "command",
                                    "command": '"${CLAUDE_PLUGIN_ROOT}/hooks/env-shell"',
                                },
                            ]
                        }
                    ]
                }
            },
        )
        result = subprocess.run(
            [sys.executable, str(tmp / "scripts" / "check-hooks.py"), "-v"],
            capture_output=True,
            text=True,
            timeout=GATE_TIMEOUT_SECONDS,
        )

        def parse_names(line: str) -> set[str]:
            # The verbose log embeds `result.stdout!r` — a Python repr, so a real
            # trailing newline shows up as the two-character escape `\n` rather
            # than an actual line break. `ast.literal_eval` round-trips the repr
            # back into the real string. `env`'s own output is `NAME=value` per
            # line, not a comma-joined list.
            raw = line.rsplit("stdout=", 1)[1]
            value = ast.literal_eval(raw)
            return {entry.split("=", 1)[0] for entry in value.splitlines() if entry}

        exec_names: set[str] | None = None
        shell_names: set[str] | None = None
        for line in result.stderr.splitlines():
            if "env-exec" in line and "event-shaped=" in line and "stdout=" in line:
                exec_names = parse_names(line)
            if "env-shell" in line and "event-shaped=" in line and "stdout=" in line:
                shell_names = parse_names(line)

        exec_ok = exec_names == expected_exec
        shell_ok = shell_names == expected_shell
        passed = exec_ok and shell_ok
        print(f"(S-GATE-6) {'PASS' if passed else 'FAIL'} — env-printing hook, exec form and shell form")
        print(f"    exec form observed: {sorted(exec_names) if exec_names else exec_names}")
        print(f"    exec form expected: {sorted(expected_exec)}")
        print(f"    shell form observed: {sorted(shell_names) if shell_names else shell_names}")
        print(f"    shell form expected (seven + PWD, SHLVL, _): {sorted(expected_shell)}")
        if not passed:
            FAILURES += 1
            print(f"    stderr: {result.stderr.strip()[:800]}")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def verify_s_ctrl_3() -> None:
    """R27(c), S-CTRL-3: the spawn-form control, run as a PAIR against ONE
    fixture — green with the gate's own copy exactly as shipped, then red with
    that copy's spawn reverted to the pre-R23 form. One tree, one difference.

    THE REVERT IS `argv = [sys.executable, str(script)]` AT THE CALL SITE, which
    is byte-for-byte the argv this gate built before `#3336` T1 (`git show
    5f0a585^:scripts/check-hooks.py`, lines 176-182: `subprocess.run(
    [sys.executable, str(script)], input=payload, capture_output=True,
    text=True, timeout=15)`). R27(c) names that argv and only that argv.

    ⛔ THE ALLOWLISTED ENVIRONMENT IS NOT REVERTED, DELIBERATELY. That pre-T1
    call passed no `env=` at all, so the child inherited the operator's whole
    ambient environment — a real `HOME`, a real `PATH`, whatever
    `PUCK_STASH_DISABLE` happened to hold. Reverting that half too would run the
    REAL registered hooks (`stash-load`, `task-load`, and the `Stop` hook
    `stash-trigger`) against the operator's real `~/.claude`, which is exactly
    the exposure R23's sandbox exists to close and not something a `ci-plugin`
    case may switch off for a minute. R27(c)'s stated red does not need it:
    `python3` cannot run a Mach-O binary whatever environment it is handed. The
    environment half has its own standing cases — (n), (o), (t), (u) and
    S-GATE-6 — so nothing here is left uncovered by declining to revert it.

    ⛔ THE MUTATION TOUCHES THE FIXTURE'S COPY ONLY. `make_fixture_tree()` copies
    `scripts/check-hooks.py` into a fresh tempdir and the copy resolves
    `REPO_ROOT`/`PLUGIN_ROOT` from its own `__file__`; the repo's gate is read,
    never written, and the tree is torn down in `finally`.

    THE RED IS KEYED ON THE EXEC-FORM REGISTRATION, NEVER ON A BARE EXIT CODE.
    Two dozen cases in this file exit 1; what ONLY the reverted spawn produces is
    the gate reporting that the exec-form hook — `${CLAUDE_PLUGIN_ROOT}/bin/puck`
    with `args ["canon", "session-agent"]` today (`upstream drift` left the plugin
    for the project's own settings.json, #3967) — exited 1 on a payload case (p)
    proves it exits 0 on. Measured (`#3336`, Darwin 25.6.0): `python3
    plugin/bin/puck` dies with `SyntaxError: Non-UTF-8 code starting with
    '\xcf'` and exit 1, which is R27(c)'s "red for the wrong reason" exactly.
    The name is DERIVED from the fixture's own `hooks.json`, so a rename of the
    registration carries the assertion with it, and an exec-form registration
    disappearing altogether fails this case loudly instead of passing it
    vacuously — that registration is the control's whole premise.

    The shell-form registrations are asserted NOT to go red under the same
    revert. Under the reverted argv they are spawned as `[python3, <script>]`
    rather than through `/bin/sh -c`, and they survive it; a red from one of them
    would mean this case's red came from somewhere other than the exec form, and
    the assertion would no longer be about what R27(c) claims."""
    global FAILURES, CASES_RUN
    CASES_RUN += 1

    tmp = make_fixture_tree()
    try:
        hooks_json = tmp / "plugin" / "hooks" / "hooks.json"
        exec_names = registered_script_names(hooks_json, exec_form=True)
        shell_names = registered_script_names(hooks_json, exec_form=False)

        # GREEN HALF — the copy exactly as shipped, real staged `hooks.json`.
        green = run_gate(tmp)
        expected_green = f"check-hooks: {count_hooks(hooks_json)} hook script(s) OK"
        green_ok = green.returncode == 0 and expected_green in green.stdout

        gate_path = tmp / "scripts" / "check-hooks.py"
        source = gate_path.read_text(encoding="utf-8")
        if source.count(SPAWN_ANCHOR) != 1:
            FAILURES += 1
            print("(S-CTRL-3) FAIL — the pre-R23 spawn revert could not be seeded")
            print(
                f"    anchor {SPAWN_ANCHOR.strip()!r} matched "
                f"{source.count(SPAWN_ANCHOR)} time(s) in the fixture's copy of "
                "check-hooks.py, expected exactly 1 — the call site moved and this "
                "control is no longer seeding anything"
            )
            return
        gate_path.write_text(
            source.replace(SPAWN_ANCHOR, SPAWN_REVERTED), encoding="utf-8"
        )

        # RED HALF — same tree, same `hooks.json`, pre-R23 spawn form.
        red = run_gate(tmp)
        red_lines = red.stderr.splitlines()
        wanted = {name: f"{name} exited 1 on stdin" for name in exec_names}
        unmatched = [
            name
            for name, want in wanted.items()
            if not any(want in line for line in red_lines)
        ]
        collateral = [
            name
            for name in shell_names
            if any(f"{name} exited" in line for line in red_lines)
        ]
        red_ok = (
            red.returncode == 1
            and bool(exec_names)
            and not unmatched
            and not collateral
        )

        passed = green_ok and red_ok
        print(
            f"(S-CTRL-3) {'PASS' if passed else 'FAIL'} — R23's exec-form spawn "
            "reverted to the pre-T1 [sys.executable, path] in the fixture's copy, "
            "then the unmutated copy green on the same tree"
        )
        print(
            f"    green half: exit={green.returncode} (expected 0), matched: "
            f"{expected_green if green_ok else '<not found>'}"
        )
        print(f"    exec-form registrations (carry 'args'): {exec_names}")
        print(f"    shell-form registrations: {shell_names}")
        print(f"    red half: exit={red.returncode} (expected 1)")
        for name in exec_names:
            line = next(
                (entry for entry in red_lines if wanted[name] in entry),
                f"<no line contained {wanted[name]!r}>",
            )
            print(f"    matched: {line.strip()}")
        print(
            f"    shell-form registrations that also went red (expected none): "
            f"{collateral}"
        )
        if not passed:
            FAILURES += 1
            print(f"    green stdout: {green.stdout.strip()[:400]}")
            print(f"    green stderr: {green.stderr.strip()[:400]}")
            print(f"    red stderr: {red.stderr.strip()[:800]}")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main() -> int:
    run_case(
        "a",
        "hook exits 1 only on stdin 'not json at all'",
        seed_a,
        expect_exit=1,
        expect_substr="case-a exited 1 on stdin",
    )
    run_case(
        "b",
        "hook exits 1 only on stdin '{}'",
        seed_b,
        expect_exit=1,
        expect_substr="case-b exited 1 on stdin",
    )
    run_case(
        "c",
        "hook exits 1 only on the cwd input",
        seed_c,
        expect_exit=1,
        expect_substr="case-c exited 1 on stdin",
    )
    run_case(
        "d",
        "hook exits 1 only on the event-shaped input",
        seed_d,
        expect_exit=1,
        expect_substr="case-d exited 1 on the event-shaped input",
    )
    run_case(
        "e",
        "hook sleeps past the 15 s bound",
        seed_e,
        expect_exit=1,
        expect_substr="case-e hung on stdin",
    )
    run_case(
        "f",
        "hook prints on 'not json at all' and exits 0",
        seed_f,
        expect_exit=1,
        expect_substr="case-f emitted output on garbage stdin",
    )
    run_case(
        "g",
        "hook prints on '{}' and exits 0",
        seed_g,
        expect_exit=1,
        expect_substr="case-g emitted output on garbage stdin",
    )
    run_case(
        "h",
        "registered file is not executable",
        seed_h,
        expect_exit=1,
        expect_substr="case-h is not executable",
    )
    run_case(
        "i",
        "command names a file that does not exist",
        seed_i,
        expect_exit=1,
        expect_substr="points at a missing file",
    )
    run_case(
        "j",
        "command has no ${CLAUDE_PLUGIN_ROOT}",
        seed_j,
        expect_exit=1,
        expect_substr="does not reference ${CLAUDE_PLUGIN_ROOT}",
    )
    run_case(
        "k",
        "hooks.json's 'hooks' object is empty",
        seed_k,
        expect_exit=1,
        expect_substr="has no 'hooks' object, or it is empty",
    )
    run_case(
        "l",
        "an event's matcher list is empty",
        seed_l,
        expect_exit=1,
        expect_substr="has no matcher entries",
    )
    run_case(
        "m",
        "exec-form hook exits 1 when its first args element is present "
        "(red only under a gate that actually passes args)",
        seed_m,
        expect_exit=1,
        expect_substr="case-m exited 1 on stdin",
    )
    run_case(
        "n",
        "shell-form hook exits 1 when $CLAUDE_PLUGIN_ROOT is non-empty "
        "(red only under a gate that actually exports it)",
        seed_n,
        expect_exit=1,
        expect_substr="case-n exited 1 on stdin",
    )
    run_case(
        "o",
        "hook exits 1 when PUCK_STASH_DISABLE is absent, with that variable set "
        "in the test's own environment (red only under a gate that does not "
        "inherit the ambient environment)",
        seed_o,
        expect_exit=1,
        expect_substr="case-o exited 1 on stdin",
        extra_env={"PUCK_STASH_DISABLE": "1"},
    )
    run_case(
        "p",
        "the unmodified real hooks.json, against the staged tree",
        None,
        expect_exit=0,
        # Warden: an under-count previously stayed green because nothing
        # pinned the NUMBER, only that some "OK" line existed. Computed from
        # the fixture's own copy of hooks.json (via `count_hooks`, which
        # itself uses `.get("hooks", [])` defensively — Warden's finding that
        # R23's own count command KeyErrors on a malformed matcher rather than
        # reporting a mismatch), so this is the exact line, not a substring
        # that would also match a wrong count with the same suffix.
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    # (q)-(s): additive, beyond R24's locked (a)-(p) — see seed_q's comment.
    run_case(
        "q",
        "hook entry has type other than 'command'",
        seed_q,
        expect_exit=1,
        expect_substr="only 'command' is supported",
    )
    run_case(
        "r",
        "hook entry carries a 'shell' key",
        seed_r,
        expect_exit=1,
        expect_substr="carries a 'shell' key",
    )
    run_case(
        "s",
        "hook entry carries a key outside the allowed set",
        seed_s,
        expect_exit=1,
        expect_substr="carries key(s) outside",
    )

    # (t)-(z), chain, escape: additive, Warden's #3336 T1 review round 2.
    run_case(
        "t",
        "HOME allowlist VALUE is asserted, not just its key name "
        "(red only under a gate that hands the hook a fresh tempdir)",
        seed_t,
        expect_exit=1,
        expect_substr="case-t exited 1 on stdin",
        extra_env={"HOME": HOME_SENTINEL},
    )
    run_case(
        "u",
        "PATH allowlist VALUE is asserted — exactly one directory, no pathsep "
        "(green only under a gate that does NOT hand the hook this test's own "
        "two-entry PATH; an inheriting gate flips it red)",
        seed_u,
        expect_exit=0,
        extra_env={"PATH": PATH_SENTINEL},
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    run_case(
        "v",
        "a declared 'timeout' actually bounds the spawn, not just the allowlist "
        "(red, fast, only under a gate that honours it)",
        seed_v,
        expect_exit=1,
        expect_substr="case-v hung on stdin",
    )
    run_case(
        "w",
        "a matcher's 'hooks' key is misspelled",
        seed_w,
        expect_exit=1,
        # The misspelled key ("hook") is caught by the extra-key check before
        # the separate "no 'hooks' key" check is ever reached — both are
        # correct catches of the same underlying violation; this asserts the
        # one that actually fires.
        expect_substr="carries key(s) outside",
    )
    run_case(
        "x",
        "a matcher entry is a string, not an object",
        seed_x,
        expect_exit=1,
        expect_substr="matcher entry is not an object",
    )
    run_case(
        "y",
        "a matcher's 'hooks' value is a dict, not a list",
        seed_y,
        expect_exit=1,
        expect_substr="'hooks' is not a list",
    )
    run_case(
        "z",
        "exec-form command still carries an interpreter prefix — OSError wrapped, "
        "not a raw traceback",
        seed_z,
        expect_exit=1,
        expect_substr="could not be spawned",
    )
    run_case(
        "chain",
        "chained shell command — every ${CLAUDE_PLUGIN_ROOT} reference is "
        "wiring-checked, not only the first",
        seed_chain,
        expect_exit=1,
        expect_substr="command points at a missing file",
    )
    run_case(
        "escape",
        "a hooks.json path traverses outside plugin/ via '..'",
        seed_escape,
        expect_exit=1,
        expect_substr="command resolves outside plugin/",
    )

    run_case(
        "misspelled-verb",
        "the registered `puck canon session-agent` with its verb misspelled "
        "(R20: the gate can go red on this hook)",
        seed_misspelled_verb,
        expect_exit=1,
        expect_substr="puck exited 2 on stdin",
    )

    # PreToolUse (#4142 R2). Cases pt-1 to pt-3 are GREEN controls the gate must accept; the
    # rest are seeded violations. pt-4 to pt-6 reuse the gate's existing `exited 1` messages;
    # pt-7 to pt-9 assert the exit code only, since the file has no message for the
    # JSON-object rule yet and the spec fixes the rule, not the wording.
    run_case(
        "pt-1",
        "a PreToolUse hook with onFailure:block that prints one deny object on EVERY input, "
        "garbage included (the lifecycle silence rule must not apply to PreToolUse)",
        seed_pt_deny_json_everywhere,
        expect_exit=0,
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    run_case(
        "pt-2",
        "a hooks.json whose ONLY group is PreToolUse (no lifecycle hook: `env` must still be built)",
        seed_pt_only_group,
        expect_exit=0,
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    run_case(
        "pt-3",
        "a PreToolUse hook that prints nothing and exits 0 is accepted",
        seed_pt_empty_stdout,
        expect_exit=0,
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    run_case(
        "pt-4",
        "a PreToolUse-only group whose hook exits 1: run and reported (not a NameError, not skipped)",
        seed_pt_only_group_exit_1,
        expect_exit=1,
        expect_substr="case-pt exited 1 on stdin",
    )
    run_case(
        "pt-5",
        "a PreToolUse hook that exits 1 on garbage stdin",
        seed_pt_exit_1_on_garbage,
        expect_exit=1,
        expect_substr="case-pt exited 1 on stdin",
    )
    run_case(
        "pt-6",
        "a PreToolUse hook that exits 1 only on the event-shaped input",
        seed_pt_exit_1_on_event_shaped,
        expect_exit=1,
        expect_substr="case-pt exited 1 on the event-shaped input for 'PreToolUse'",
    )
    run_case(
        "pt-7",
        "a PreToolUse hook whose stdout is not JSON",
        seed_pt_stdout_not_json,
        expect_exit=1,
    )
    run_case(
        "pt-8",
        "a PreToolUse hook whose stdout is two JSON objects, not one",
        seed_pt_two_json_objects,
        expect_exit=1,
    )
    run_case(
        "pt-9",
        "a PreToolUse hook whose stdout is a JSON array, not an object",
        seed_pt_json_array,
        expect_exit=1,
    )
    run_case(
        "pt-12",
        "a PreToolUse hook that exits 1 only on a guard-shaped input (one carrying SendMessage)",
        seed_pt_exit_1_on_guard_shaped,
        expect_exit=1,
        expect_substr="case-pt exited 1 on",
    )
    run_case(
        "pt-13",
        "a PreToolUse hook that prints non-JSON only on a guard-shaped input (stdout rule on "
        "the shaped input, not just the hostile ones)",
        seed_pt_stdout_not_json_on_guard_shaped,
        expect_exit=1,
    )
    run_case(
        "pt-10",
        "the registered shape of `puck hook resume-guard` with its verb misspelled: clap's exit 2 "
        "would block every SendMessage (R2)",
        seed_pt_puck_misspelled_verb,
        expect_exit=1,
        expect_substr="puck exited 2 on stdin",
    )
    run_case(
        "pt-11",
        "the same registration shape on a verb that exists and exits 0 (control for pt-10)",
        seed_pt_puck_real_verb,
        expect_exit=0,
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )

    # UserPromptExpansion (#4129 R5): cases ue-1 to ue-4 are RED until the event joins
    # LIFECYCLE_EVENTS; ue-5 is the green control.
    run_case(
        "ue-1",
        "a UserPromptExpansion hook that prints on unparseable stdin (the lifecycle silence rule "
        "applies: R5 says unparseable stdin and `{}` are silent)",
        seed_ue_output_on_garbage,
        expect_exit=1,
        expect_substr="case-ue emitted output on garbage stdin",
    )
    run_case(
        "ue-2",
        "a UserPromptExpansion hook that exits 1 on unparseable stdin",
        seed_ue_exit_1_on_garbage,
        expect_exit=1,
        expect_substr="case-ue exited 1 on stdin",
    )
    run_case(
        "ue-3",
        "a UserPromptExpansion hook that exits 1 only on the event-shaped input",
        seed_ue_exit_1_on_event_shaped,
        expect_exit=1,
        expect_substr="case-ue exited 1 on the event-shaped input for 'UserPromptExpansion'",
    )
    run_case(
        "ue-4",
        "the registered shape of `puck hook close-mark` with its verb misspelled under UserPromptExpansion: "
        "clap's exit 2 would block every slash command",
        seed_ue_puck_misspelled_verb,
        expect_exit=1,
        expect_substr="puck exited 2 on stdin",
    )
    run_case(
        "ue-5",
        "a silent UserPromptExpansion hook that exits 0 is accepted (control for ue-1 to ue-3)",
        seed_ue_silent_exit_0,
        expect_exit=0,
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    run_case(
        "ue-6",
        "the same registration shape on a verb that exists and is silent on `{}` (control for ue-4)",
        seed_ue_puck_real_verb,
        expect_exit=0,
        expect_substr_fn=lambda tmp: f"check-hooks: {count_hooks(tmp / 'plugin' / 'hooks' / 'hooks.json')} hook script(s) OK",
    )
    run_case(
        "r20-1",
        "a hook that exits 1 only when DS-2 exists under its HOME (the seeded red for the "
        "fixture state: red only under a gate that runs the hook with the fixture too)",
        seed_r20_exits_1_with_ds2,
        expect_exit=1,
        expect_substr="[ds2] case-r20-with exited 1 on stdin",
    )
    run_case(
        "r20-2",
        "a hook that exits 1 only when DS-2 does not exist under its HOME (the seeded red for "
        "the no-DS-2 state)",
        seed_r20_exits_1_without_ds2,
        expect_exit=1,
        expect_substr="[no-ds2] case-r20-without exited 1 on stdin",
    )
    verify_r20_tmpdir_probe()
    verify_r20_ds2_state_reads_as_set_up()
    check_gate_inputs_never_name_the_close()

    verify_s_gate_6()
    verify_s_ctrl_3()

    if FAILURES:
        print(
            f"test-check-hooks: {FAILURES} of {CASES_RUN} case(s) did not match expectations",
            file=sys.stderr,
        )
        return 1
    print(f"test-check-hooks: all {CASES_RUN} case(s) matched expectations")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
