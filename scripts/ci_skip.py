#!/usr/bin/env python3
"""ci_skip — decide whether `just ci` may be skipped (task #4574).

Exit 0 and one stdout line `SKIPPED ...` naming the changed paths: every changed
path is on the repository's skip list. Exit 1 and one stdout line `RUN <reason>`:
anything else. There is no other exit code — any exception, any unreadable git
state, any malformed list is RUN. A control that errors must deny (fail closed).

The list is `.ci-skip-paths` AS COMMITTED ON `main`, never the branch's or the
working tree's copy: otherwise a change could exempt itself. A change to the list
file always runs the gate, for the same reason.

The changed set, by where the check runs:
  - a branch:  commits since the merge-base with `main`, plus staged, unstaged and
               untracked files;
  - `main`:    only when the newest `main` reflog entry is a `puck merge land:`
               landing; the changed set is that landing (main@{1}..main), plus
               dirty files. A direct commit or fast-forward is not a landing: RUN.
An empty changed set, a detached HEAD, or no `main` branch is RUN.

List format: one path per line. A blank line or a line starting `#` is ignored. An
entry matches the path itself or anything beneath it, by whole path segment
(`docs/specs` matches `docs/specs/a.md`, not `docs/specs-old/a.md`); a trailing `/`
is optional. No globs. Keeping the list right is a human judgement: nothing checks
that a listed path is unread by the gate except this file's tests of the mechanism.
"""

from __future__ import annotations

import json
import subprocess
import sys

sys.dont_write_bytecode = True  # a stray __pycache__ must not become a "changed path"

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS  # noqa: E402

LIST_FILE = ".ci-skip-paths"
TRUNK = "main"
LAND_PREFIX = "puck merge land:"
NAME_CAP = 20


class Run(Exception):
    """The gate must run; the message is the reason."""


def git(*args: str) -> bytes:
    proc = subprocess.run(
        ["git", *args], capture_output=True, check=False, timeout=HARNESS_WALL_CLOCK_SECONDS
    )
    if proc.returncode != 0:
        raise Run(f"git {args[0]} failed: {proc.stderr.decode('utf-8', 'replace').strip()}")
    return proc.stdout


def nul_paths(out: bytes) -> set[str]:
    return {p.decode("utf-8", "surrogateescape") for p in out.split(b"\0") if p}


def parse_list(blob: bytes) -> list[str]:
    try:
        text = blob.decode("utf-8")
    except UnicodeDecodeError as e:
        raise Run(f"{LIST_FILE} on {TRUNK} is not valid UTF-8: {e}") from e
    entries: list[str] = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        entry = line.rstrip("/")
        segments = entry.split("/")
        if "\0" in entry or entry.startswith("/") or not entry or any(
            s in ("", ".", "..") for s in segments
        ):
            raise Run(f"{LIST_FILE} on {TRUNK} has a malformed entry: {line!r}")
        entries.append(entry)
    return entries


def listed(path: str, entries: list[str]) -> bool:
    return any(path == e or path.startswith(e + "/") for e in entries)


def current_branch() -> str:
    proc = subprocess.run(
        ["git", "symbolic-ref", "--short", "-q", "HEAD"],
        capture_output=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    if proc.returncode != 0:
        raise Run("HEAD is detached or unreadable")
    return proc.stdout.decode("utf-8", "replace").strip()


def committed_changes(branch: str) -> set[str]:
    if branch != TRUNK:
        return nul_paths(git("diff", "-z", "--name-only", "--no-renames", f"refs/heads/{TRUNK}...HEAD", "--"))
    subject = git("log", "-g", "-n1", "--format=%gs", f"refs/heads/{TRUNK}").decode(
        "utf-8", "replace"
    ).strip()
    if not subject.startswith(LAND_PREFIX):
        raise Run(f"newest {TRUNK} reflog entry is not a landing: {subject!r}")
    prev = git("rev-parse", "--verify", "-q", f"refs/heads/{TRUNK}@{{1}}").decode().strip()
    return nul_paths(git("diff", "-z", "--name-only", "--no-renames", prev, f"refs/heads/{TRUNK}", "--"))


def changed_paths(branch: str) -> set[str]:
    changed = committed_changes(branch)
    changed |= nul_paths(git("diff", "-z", "--name-only", "--no-renames", "HEAD", "--"))
    changed |= nul_paths(git("ls-files", "-z", "--others", "--exclude-standard", "--full-name"))
    return changed


def name_list(paths: list[str]) -> str:
    shown = ", ".join(json.dumps(p) for p in paths[:NAME_CAP])
    more = len(paths) - NAME_CAP
    return shown + (f" (+{more} more)" if more > 0 else "")


def decide() -> str:
    git("rev-parse", "--verify", "-q", f"refs/heads/{TRUNK}")
    try:
        blob = git("cat-file", "blob", f"refs/heads/{TRUNK}:{LIST_FILE}")
    except Run as e:
        raise Run(f"no {LIST_FILE} committed on {TRUNK}") from e
    entries = parse_list(blob)
    branch = current_branch()
    changed = sorted(changed_paths(branch))
    if not changed:
        raise Run("no changed paths")
    if LIST_FILE in changed:
        raise Run(f"{LIST_FILE} itself changed: {name_list([LIST_FILE])}")
    unlisted = [p for p in changed if not listed(p, entries)]
    if unlisted:
        raise Run(f"{len(unlisted)} changed path(s) not on {LIST_FILE}: {name_list(unlisted)}")
    # skip-worktree / assume-unchanged hide edits from `git diff`: the changed set is then untrustworthy.
    hidden = [
        r[2:].decode("utf-8", "surrogateescape")
        for r in git("ls-files", "-v", "-z").split(b"\0")
        if r[:1] and (r[:1] == b"S" or r[:1].islower())
    ]
    if hidden:
        raise Run(f"index hides changes (skip-worktree/assume-unchanged): {name_list(hidden)}")
    return f"SKIPPED {len(changed)} changed path(s), all on {LIST_FILE}: {name_list(changed)}"


def main() -> int:
    sys.stdout.reconfigure(errors="backslashreplace")  # type: ignore[attr-defined]
    try:
        line = decide()
        code = 0
    except Run as e:
        line = f"RUN {e}"
        code = 1
    except BaseException as e:  # noqa: BLE001 — a control that errors must deny
        line = f"RUN check failed ({type(e).__name__}): {e}"
        code = 1
    print(" ".join(line.splitlines()))
    return code


if __name__ == "__main__":
    sys.exit(main())
