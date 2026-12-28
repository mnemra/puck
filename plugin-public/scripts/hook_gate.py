"""hook_gate — the one gate the Python hooks read puck's verdict through.

Spec: docs/specs/2026-11-19-puck-config.md R-5, R-6, R-11, R-15, R-17, R-18.
`stash-trigger` uses it today; `stash-load` and `task-load` take their verdict and
their `brain` path through the same `read_hook_state` (T14), so the shape check,
the locator and the deadline exist once.

⛔ THE GATE FAILS CLOSED. `read_hook_state` makes the hook's ONE `puck config
hook-state` call and returns either a `HookState` or an `Unread`. A `HookState`
exists only when the whole object is in the API Contract's shape; every other
outcome — `puck` absent, a timeout, a non-zero exit, unparseable output, a
missing, mistyped, extra or unknown member — is an `Unread` whose `kind` is one
of R-11's closed ids. The `brain` path is handed out only when `brain.set_up` is
the JSON `true`, so a caller that never sees a path cannot run `brain`.

⛔ LOCATED FROM THIS FILE, NEVER FROM A VARIABLE (R-15). `puck` and `brain`
sit in the `bin` directory inside this file's grandparent. The module reads no
variable at all; the one subprocess it starts inherits its caller's.
`brain`'s path is built on exactly one line, which R-18's grep counts.

⚠ T12 extends the hook, not this module: the state file's directory, mode and
cleanup are `stash-trigger`'s.
"""

from __future__ import annotations

import json
import subprocess
import time
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

_PLUGIN_ROOT = Path(__file__).resolve().parent.parent
_PUCK = _PLUGIN_ROOT / "bin" / "puck"
_BRAIN = _PLUGIN_ROOT / "bin" / "brain"

# R-17: every hook holds one deadline, 8.5 s after it starts, inside hooks.json's
# 10 s timeout; `puck`'s own call ceiling is 2 s.
DEADLINE_SECONDS = 8.5
PUCK_CEILING = 2.0

# R-9's closed list of reasons a verdict can be "not set up". An id outside it is
# an unknown value, which R-18 makes a failed read.
BRAIN_REASONS = frozenset(
    {
        "no-usable-home",
        "brain-config-absent",
        "brain-config-unreadable",
        "brain-config-unparseable",
        "database-path-missing",
        "database-path-relative",
        "database-not-found",
        "database-path-unreadable",
        "database-not-a-file",
    }
)

# R-11's closed kinds of a failed read.
PUCK_ABSENT = "puck-absent"
PUCK_EXIT = "puck-exit"
PUCK_TIMEOUT = "puck-timeout"
PUCK_OUTPUT_INVALID = "puck-output-invalid"

_MAX_OUTPUT_BYTES = 64 * 1024
_MAX_CAUSE_CHARS = 300


@dataclass(frozen=True)
class Off:
    """`{"state": "off"}`"""


@dataclass(frozen=True)
class Threshold:
    """`{"state": "threshold", "stops": N}`, N an integer of 3 or more."""

    stops: int


@dataclass(frozen=True)
class StashError:
    """`{"state": "error", "message": S}`, S being R-2's text naming the setting."""

    message: str


@dataclass(frozen=True)
class HookState:
    """`puck config hook-state`, validated. `brain_path` is None unless the
    verdict is set up; `brain_reason` is None when it is."""

    stash: Off | Threshold | StashError
    brain_path: Path | None
    brain_reason: str | None


@dataclass(frozen=True)
class Unread:
    """A failed read. `kind` is one of R-11's closed ids; `cause` is for the
    person's `systemMessage` only and never reaches model text."""

    kind: str
    cause: str


class Deadline:
    """One wall-clock budget per hook run (R-17). The clock is injected so the
    arithmetic is testable without waiting."""

    def __init__(
        self,
        seconds: float = DEADLINE_SECONDS,
        clock: Callable[[], float] = time.monotonic,
    ) -> None:
        self._seconds = seconds
        self._clock = clock
        self._start = clock()

    def remaining(self) -> float:
        return self._seconds - (self._clock() - self._start)

    def timeout(self, ceiling: float) -> float | None:
        """The smaller of `ceiling` and the time left; None when none is left,
        and the caller then makes no call and takes its failure path."""
        left = self.remaining()
        if left <= 0:
            return None
        return min(ceiling, left)


def tidy(text: str) -> str:
    """One line, control characters out, bounded: a cause goes into a message."""
    flat = "".join(ch if ch.isprintable() else " " for ch in text).strip()
    return flat[:_MAX_CAUSE_CHARS]


def _no_duplicate_keys(pairs: list[tuple[str, object]]) -> dict[str, object]:
    keys = [key for key, _ in pairs]
    if len(set(keys)) != len(keys):
        raise ValueError("duplicate key")
    return dict(pairs)


def _refuse_constant(name: str) -> object:
    raise ValueError(f"{name} is not JSON")


def _is_integer(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _stash(raw: object) -> Off | Threshold | StashError | None:
    if not isinstance(raw, dict):
        return None
    state = raw.get("state")
    if state == "off" and raw.keys() == {"state"}:
        return Off()
    if state == "threshold" and raw.keys() == {"state", "stops"}:
        stops = raw["stops"]
        return Threshold(stops) if _is_integer(stops) and stops >= 3 else None
    if state == "error" and raw.keys() == {"state", "message"}:
        message = raw["message"]
        return StashError(message) if isinstance(message, str) else None
    return None


def _brain(raw: object) -> tuple[Path | None, str | None] | None:
    """(path, reason), or None for a shape outside the contract."""
    if not isinstance(raw, dict):
        return None
    set_up = raw.get("set_up")
    if set_up is True and raw.keys() == {"set_up"}:
        return _BRAIN, None
    if set_up is False and raw.keys() == {"set_up", "reason"}:
        reason = raw["reason"]
        if isinstance(reason, str) and reason in BRAIN_REASONS:
            return None, reason
    return None


def parse_hook_state(text: str) -> HookState | Unread:
    """Text in, a validated state or a failed read out. Pure: no process, no file."""
    invalid = Unread(PUCK_OUTPUT_INVALID, "not the object the API Contract names")
    try:
        parsed = json.loads(
            text,
            object_pairs_hook=_no_duplicate_keys,
            parse_constant=_refuse_constant,
        )
    except (ValueError, RecursionError):
        return Unread(PUCK_OUTPUT_INVALID, "not JSON")
    if not isinstance(parsed, dict) or parsed.keys() != {"stash", "brain"}:
        return invalid
    stash = _stash(parsed["stash"])
    brain = _brain(parsed["brain"])
    if stash is None or brain is None:
        return invalid
    return HookState(stash=stash, brain_path=brain[0], brain_reason=brain[1])


def read_hook_state(deadline: Deadline) -> HookState | Unread:
    """The hook's one `puck config hook-state` call, under `deadline` (R-17)."""
    timeout = deadline.timeout(PUCK_CEILING)
    if timeout is None:
        return Unread(PUCK_TIMEOUT, "no time was left before the deadline")
    if not _PUCK.is_file():
        return Unread(PUCK_ABSENT, f"no `puck` at {_PUCK}")
    try:
        done = subprocess.run(
            [str(_PUCK), "config", "hook-state"],
            capture_output=True,
            stdin=subprocess.DEVNULL,
            timeout=timeout,
            check=False,
        )
    except subprocess.TimeoutExpired:
        return Unread(PUCK_TIMEOUT, f"`puck config hook-state` took over {timeout:.1f} s")
    except OSError as err:
        return Unread(PUCK_ABSENT, tidy(f"`puck` could not be run: {err}"))
    if done.returncode != 0:
        stderr = done.stderr.decode("utf-8", errors="replace")
        first = stderr.strip().splitlines()[0] if stderr.strip() else "no message"
        return Unread(PUCK_EXIT, tidy(f"exit {done.returncode}: {first}"))
    if len(done.stdout) > _MAX_OUTPUT_BYTES:
        return Unread(PUCK_OUTPUT_INVALID, "output over 64 KiB")
    try:
        text = done.stdout.decode("utf-8")
    except UnicodeDecodeError:
        return Unread(PUCK_OUTPUT_INVALID, "output is not UTF-8")
    return parse_hook_state(text)
