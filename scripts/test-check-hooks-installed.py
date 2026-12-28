#!/usr/bin/env python3
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Tests for scripts/check-hooks-installed.sh, the check `just ci` uses for installed secret hooks.

Each case builds a scratch repository under its own temporary directory, sets (or leaves unset)
`core.hooksPath` there, and runs the script from it. The case states the verdict (exit 0 or not)
and a text the output must hold. The accepted values are the positive controls and every refusal
is a seeded violation. No case reads or writes this repository's own git config, and no `GIT_*`
variable of the caller reaches git.

Exit 0: every case matched. Exit 1: a case did not, or could not be set up.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS  # noqa: E402

SCRIPT = Path(__file__).resolve().parent / "check-hooks-installed.sh"
CASE_COUNT = 16

# A `git` that prints a plausible value and exits 3 for the core.hooksPath read and defers to the real
# one otherwise: a check that judged the printed bytes alone would pass it.
STUB_GIT = """#!/bin/sh
case "$*" in
    *"config --get core.hooksPath"*) echo .githooks; exit 3 ;;
esac
exec "$REAL_GIT" "$@"
"""

UNPARSEABLE = "<unparseable config>"


@dataclass(frozen=True)
class Case:
    """One scratch-repository case.

    `value(repo, worktree)` is the core.hooksPath to write: None leaves it unset, UNPARSEABLE breaks
    `.git/config`. `hooks` is "both", "no-commit-msg", "not-executable" or "none". `cwd` is "repo",
    "worktree" (a linked worktree of the scratch repository) or "nonrepo". `stub` puts STUB_GIT first
    on PATH. `text` may use {repo} and {wt}.
    """

    label: str
    value: Callable[[str, str], str | None]
    ok: bool
    text: str = "hooks-installed:"
    hooks: str = "both"
    cwd: str = "repo"
    stub: bool = False


CASES = (
    Case("relative .githooks is accepted (positive control)", lambda r, w: ".githooks", True,
         "core.hooksPath = .githooks, pre-commit and commit-msg executable in {repo}/.githooks"),
    Case("the primary checkout's absolute .githooks is accepted", lambda r, w: f"{r}/.githooks", True,
         "core.hooksPath = {repo}/.githooks, pre-commit and commit-msg executable in {repo}/.githooks"),
    Case("unset core.hooksPath fails, naming git's status", lambda r, w: None, False, "exited 1"),
    Case("an unparseable .git/config fails", lambda r, w: UNPARSEABLE, False),
    Case("another clone's absolute path fails", lambda r, w: "/elsewhere/.githooks", False),
    Case("a trailing slash fails", lambda r, w: ".githooks/", False),
    Case(".githooks plus a newline fails", lambda r, w: ".githooks\n", False),
    Case("an empty value fails", lambda r, w: "", False),
    Case("a value holding a backslash escape is shown verbatim", lambda r, w: "a\\nb", False, "reads 'a\\nb'"),
    Case("git prints .githooks and exits 3", lambda r, w: ".githooks", False, "exited 3", stub=True),
    Case("a missing commit-msg hook fails", lambda r, w: ".githooks", False,
         "commit-msg is missing or not an executable file", hooks="no-commit-msg"),
    Case("missing pre-commit and commit-msg fail", lambda r, w: ".githooks", False,
         "is missing or not an executable file", hooks="none"),
    Case("a non-executable pre-commit fails", lambda r, w: ".githooks", False,
         "pre-commit is missing or not an executable file", hooks="not-executable"),
    Case("a non-git directory fails, naming the missing primary checkout", lambda r, w: ".githooks", False,
         "primary checkout not found", cwd="nonrepo"),
    Case("in a linked worktree the primary's absolute .githooks is accepted", lambda r, w: f"{r}/.githooks", True,
         "core.hooksPath = {repo}/.githooks", cwd="worktree"),
    Case("in a linked worktree the worktree's own absolute .githooks fails", lambda r, w: f"{w}/.githooks", False,
         "expected .githooks or <primary checkout>/.githooks", cwd="worktree"),
)


class Apparatus(Exception):
    """A case could not be set up as described."""


def git(args: list[str], env: dict[str, str]) -> bytes:
    proc = subprocess.run(
        ["git", *args], capture_output=True, env=env, check=False, timeout=HARNESS_WALL_CLOCK_SECONDS
    )
    if proc.returncode != 0:
        raise Apparatus(f"git {' '.join(args)} exited {proc.returncode}: {proc.stderr.decode(errors='replace').strip()}")
    return proc.stdout


def make_hooks(directory: Path, mode: str) -> None:
    directory.mkdir(exist_ok=True)
    for name in ("pre-commit", "commit-msg"):
        if mode == "none" or (mode == "no-commit-msg" and name == "commit-msg"):
            continue
        path = directory / name
        path.write_text("#!/bin/sh\nexit 0\n")
        path.chmod(0o644 if mode == "not-executable" else 0o755)


def set_up(case: Case, repo: Path, worktree: Path, env: dict[str, str]) -> None:
    git(["init", "-q", str(repo)], env)
    if case.cwd == "worktree":
        git(["-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@example.invalid",
             "commit", "-q", "--allow-empty", "-m", "x"], env)
        git(["-C", str(repo), "worktree", "add", "-q", str(worktree)], env)
    for directory in (repo, worktree):
        if directory.is_dir():
            make_hooks(directory / ".githooks", case.hooks)
    value = case.value(str(repo), str(worktree))
    if value == UNPARSEABLE:
        with (repo / ".git" / "config").open("a") as config:
            config.write("[core\n\thooksPath = \n=== not a config ===\n")
        # git must report an error here, not "unset" (status 1), or the case passes for the wrong reason.
        probe = subprocess.run(
            ["git", "-C", str(repo), "config", "--get", "core.hooksPath"],
            capture_output=True, env=env, check=False, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        if probe.returncode in (0, 1):
            raise Apparatus(f"the seeded config is not a git error (status {probe.returncode})")
    elif value is not None:
        git(["-C", str(repo), "config", "core.hooksPath", value], env)
        # Read back byte for byte: the case tests this value and no other.
        got = git(["-C", str(repo), "config", "--get", "core.hooksPath"], env)
        if got != (value + "\n").encode():
            raise Apparatus(f"core.hooksPath read back as {got!r}, wrote {value!r}")


def run_case(case: Case, real_git: str) -> str | None:
    """Return None when the script gave the expected verdict, else what it did."""
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp).resolve()
        repo, worktree = base / "repo", base / "wt"
        env = {
            "PATH": os.environ.get("PATH", ""),
            "HOME": str(base),
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
        }
        try:
            set_up(case, repo, worktree, env)
        except Apparatus as err:
            return f"apparatus: {err}"
        run_env = dict(env)
        if case.stub:
            stub_dir = base / "stub"
            stub_dir.mkdir()
            (stub_dir / "git").write_text(STUB_GIT)
            (stub_dir / "git").chmod(0o755)
            run_env["PATH"] = f"{stub_dir}{os.pathsep}{env['PATH']}"
            run_env["REAL_GIT"] = real_git
        cwd = {"repo": repo, "worktree": worktree, "nonrepo": base}[case.cwd]
        proc = subprocess.run(
            ["sh", str(SCRIPT)], cwd=cwd, capture_output=True, text=True, env=run_env,
            check=False, timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        output = proc.stdout + proc.stderr
        want = case.text.format(repo=repo, wt=worktree)
        if (proc.returncode == 0) == case.ok and want in output:
            return None
        verdict = "0" if case.ok else "non-zero"
        return f"exit {proc.returncode}, wanted {verdict} and `{want}`; output: {output.strip()}"


def main() -> int:
    real_git = shutil.which("git")
    if real_git is None:
        print("test-check-hooks-installed: FAIL: git not found", file=sys.stderr)
        return 1
    if len(CASES) != CASE_COUNT:
        print(f"test-check-hooks-installed: FAIL: {len(CASES)} cases, expected {CASE_COUNT}", file=sys.stderr)
        return 1
    failed = 0
    for case in CASES:
        finding = run_case(case, real_git)
        if finding is not None:
            failed += 1
            print(f"test-check-hooks-installed: FAIL: `{case.label}`: {finding}", file=sys.stderr)
    if failed:
        print(f"test-check-hooks-installed: {failed} of {len(CASES)} cases failed", file=sys.stderr)
        return 1
    print(f"test-check-hooks-installed: ok: {len(CASES)} cases")
    return 0


if __name__ == "__main__":
    sys.exit(main())
