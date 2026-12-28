#!/usr/bin/env python3
"""source_path_check — fail the gate when a tracked document names a SOURCE
path as a BUILD-OUTPUT path (#3365).

⛔ WHY THIS EXISTS. `plugin/` is gitignored build output, `rm -rf`'d and rebuilt
by `just stage-plugin`. A document that says "read the existing agents in
`plugin/agents/`" is pointing a reader — human or agent — at a tree the next
build destroys. Following it to READ finds a file that may be stale; following
it to EDIT loses the edit with no error, no warning and no signal. That is the
silent-failure class `puck-guarantee-by-mechanism` says to structuralize on
first sighting, and the correction is one character of context the writer had
and the reader does not: the file lives in `plugin-public/` or
`plugin-private/`, and WHICH ONE is the plugin's entire public/private
classification mechanism.

⛔ `plugin/bin` IS PERMITTED, and a naive gate gets this wrong. The marketplace
contributes `<deploy-root>/plugin/bin` to PATH, so a document describing RUNTIME
correctly names it — README.md, the Dockerfiles, `hooks/stash-load`
and `hooks/task-load` all do, correctly. Roughly half the
`plugin/` references in this repo are that case.

⚠ POLARITY: THE PERMITTED SET IS ENUMERATED, NOT THE FORBIDDEN ONE.
`puck-security-layered` — where an omission means something gets through,
enumerate the permitted. A deny-list of today's component directories
(`agents`, `skills`, `commands`, `hooks`, `rules`, `canon`, `scripts`) goes
silently blind the day an eighth component type is added, which is exactly how
`check-frontmatter.py` reported "14 file(s) OK" with a whole new component
unread (2026-08-11). So: the segment after `plugin/` must be `bin`, or it is a
finding. Adding a legitimately-new runtime path means adding it to
`PERMITTED_SEGMENTS` and saying why — a loud, reviewed step.

⚠ SIBLING NOTE: the snake_case-module-plus-`test-*.py` shape follows
`activate_verify.py` and `marketplace_source.py`. It diverges from them in one
way — this module is invoked as a `ci-plugin` gate line in its own right, where
those are libraries called from `deploy`/`activate`. It is snake_case rather
than `check-*.py` because it has hermetic tests, and a hyphenated name is not
importable.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent

# Anchored so `plugin-public/`, `plugin-private/` and any nested or deployed
# path (`~/work/deploy/puck-0.6.0/plugin/hooks`) do not match: a preceding `/`
# means the reference is rooted somewhere explicit, which is the runtime case.
# The capture is ONE path segment, so the permit test below can compare it
# exactly — a `startswith("plugin/bin")` prefix test would also permit a
# `plugin/binaries/` that nobody vetted.
SEGMENT = re.compile(r"(?:^|[^-A-Za-z0-9_./])plugin/([A-Za-z0-9_.-]+)")

# ⛔ The permitted set, not the forbidden one. See the polarity note above.
PERMITTED_SEGMENTS = {"bin"}

# Frozen records: a stash, plan, spec or memory states what was true when it was
# written, and rewriting one to satisfy a gate is falsifying history rather than
# fixing a document. `scratch/` holds nothing durable by CLAUDE.md's own layout
# table.
FROZEN_PREFIXES = (
    ".claude/stash/",
    ".claude/agent-memory/",
    "docs/plans/",
    "docs/specs/",
    "scratch/",
)

# Files where `plugin/` paths ARE the subject matter and are correct as written:
# the recipe that builds the tree, the scripts that read it, the instructions
# that describe it as build output, the ignore rule that ignores it, and the
# container definitions that copy out of it.
# `cmd/check-payload-links/` (#3451) is the same "scripts that read it" case as
# `scripts/` itself, just in Rust: its whole job is describing and validating
# `plugin/`'s staged structure, so its own doc comments correctly name
# `plugin/skills/`, `plugin/agents/`, etc. as the runtime tree they check — not
# as a source location to edit. `Cargo.toml` joins `justfile`/`CLAUDE.md` for
# the same reason those two are whole-file exemptions rather than prefix-keyed:
# its SBOM-staging comment (root workspace section, #3451) describes
# `plugin/sbom/` as build output alongside plenty of unrelated manifest content.
SUBJECT_MATTER_PREFIXES = ("scripts/", "docker/", "cmd/check-payload-links/")
SUBJECT_MATTER_FILES = ("justfile", "CLAUDE.md", ".gitignore", "Cargo.toml")


class ScanRefused(Exception):
    """The scan could not run over a population it can draw a conclusion from."""


def is_scanned(rel_path: str) -> bool:
    if rel_path in SUBJECT_MATTER_FILES:
        return False
    return not rel_path.startswith(FROZEN_PREFIXES + SUBJECT_MATTER_PREFIXES)


def violations_in_text(text: str) -> list[tuple[int, str, str]]:
    """`[(line number, offending segment, line)]` for every `plugin/<segment>`
    reference whose segment is not permitted."""
    found: list[tuple[int, str, str]] = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        for match in SEGMENT.finditer(line):
            segment = match.group(1)
            if segment not in PERMITTED_SEGMENTS:
                found.append((lineno, segment, line.strip()))
    return found


def tracked_files(repo_root: Path) -> list[str]:
    proc = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=repo_root,
        capture_output=True,
        text=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    if proc.returncode != 0:
        raise ScanRefused(f"git ls-files failed: {proc.stderr.strip()}")
    return [path for path in proc.stdout.split("\0") if path]


def scan_repo(repo_root: Path) -> tuple[list[tuple[str, int, str, str]], int]:
    """Returns `([(path, line, segment, line text)], files scanned)`.

    Refuses on an empty scanned set: a gate that ranges over nothing cannot
    fail, and `check-frontmatter.py` carries the same rule for the same reason
    — it once globbed zero files and returned 0."""
    scanned = 0
    violations: list[tuple[str, int, str, str]] = []
    for rel_path in tracked_files(repo_root):
        if not is_scanned(rel_path):
            continue
        path = repo_root / rel_path
        if not path.is_file():
            continue  # in the index, deleted from the working tree
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue  # not a document
        scanned += 1
        for lineno, segment, line in violations_in_text(text):
            violations.append((rel_path, lineno, segment, line))

    if scanned == 0:
        raise ScanRefused(f"no tracked text files found under {repo_root} — refusing to report a vacuous pass")
    return violations, scanned


def main() -> int:
    try:
        violations, scanned = scan_repo(REPO_ROOT)
    except ScanRefused as exc:
        print(f"source-path-check: REFUSING — {exc}", file=sys.stderr)
        return 1

    if violations:
        print(
            f"source-path-check: {len(violations)} source path(s) written as a build-output path:",
            file=sys.stderr,
        )
        for rel_path, lineno, segment, line in violations:
            print(f"  {rel_path}:{lineno}: plugin/{segment}/ — {line}", file=sys.stderr)
        print(
            "\n`plugin/` is gitignored build output, rebuilt from scratch by `just stage-plugin`.\n"
            "An edit made there is destroyed by the next build with no error. Name the SOURCE\n"
            "tree the file actually lives in — `plugin-public/` or `plugin-private/`, and which\n"
            "one is the plugin's public/private classification, so it is worth being exact about.\n"
            f"Permitted as a runtime path: {', '.join(f'plugin/{s}' for s in sorted(PERMITTED_SEGMENTS))}.",
            file=sys.stderr,
        )
        return 1

    print(f"source-path-check: {scanned} tracked file(s) scanned, no source path written as a build-output path")
    return 0


if __name__ == "__main__":
    sys.exit(main())
