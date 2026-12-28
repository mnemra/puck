#!/usr/bin/env python3
"""test-package-brain-pin — structural pin for the lines of `just package` that call the
brain provenance steps (#4642, R-11), in the shape of scripts/test-ci-plugin-deps.py: parse
the justfile's own recipe body (`just --dump --dump-format json`; no build, no cargo, no
recipe is run).

What this pins is EXACT LINES AND THEIR ORDER, nothing about what the steps decide. The
decisions are tested by running them: `scripts/brain-source-check` and
`scripts/brain-staged-check` have black-box cases in cmd/puck/tests/brain_dist.rs.

Pinned, in `package`'s code lines (comments and blanks dropped):
  1. `set -euo pipefail` comes before the HOME guard (only the order; a later
     `set +e` line is not caught).
  2. The first code line after the HOME guard is exactly
     `brain_tip=$(scripts/brain-source-check)`, and it is the only line naming that step.
  3. There is exactly one `just stage-plugin` line.
  4. After it, in this order, as exact lines: `scripts/brain-staged-check "$brain_tip"`,
     then the `plugin/sbom/brain-source-sha` write, then the `zip -rq` line.
  5. No other line starts `brain_tip=`, and none names `brain-staged-check`.

Not pinned (and so not claimed): whether a line between those is harmless, the content of
the zip, or anything the two steps do. Known gap (Warden R3-1, signed by Peter): edits around
the staged-check call pass the pin, e.g. `if false; then ... fi`, `set +e`, a later re-stage,
and `export brain_tip=` / `declare brain_tip=` (item 5 matches only a line that starts
`brain_tip=`).

A pin that cannot fail is not a pin: `main()` first checks the real body (must be clean),
then each seeded violation below (each must be caught), and exits 1 if any seed passes.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent
HOME_GUARD_PREFIX = 'home="${HOME:?'
SET_E = "set -euo pipefail"
SOURCE_CALL = "brain_tip=$(scripts/brain-source-check)"
STAGE = "just stage-plugin"
STAGED_CALL = 'scripts/brain-staged-check "$brain_tip"'
WRITE = "printf '%s\\n' \"$brain_tip\" > plugin/sbom/brain-source-sha"
ZIP_PREFIX = "zip -rq "


def code_lines(body: list[str]) -> list[str]:
    """Non-blank, non-comment lines, stripped."""
    out = []
    for raw in body:
        line = raw.strip()
        if line and not line.startswith("#"):
            out.append(line)
    return out


def check_package_body(body: list[str]) -> list[str]:
    failures: list[str] = []
    code = code_lines(body)

    guard = next((i for i, l in enumerate(code) if l.startswith(HOME_GUARD_PREFIX)), None)
    if guard is None:
        return ["no HOME guard line found; cannot place the brain-source-check call"]
    if SET_E not in code[:guard]:
        failures.append(f"`{SET_E}` does not precede the HOME guard")
    nxt = code[guard + 1] if guard + 1 < len(code) else "(end of body)"
    if nxt != SOURCE_CALL:
        failures.append(f"the first code line after the HOME guard is not exactly `{SOURCE_CALL}`; found {nxt!r}")
    named = [l for l in code if "brain-source-check" in l]
    if named != [SOURCE_CALL]:
        failures.append(f"only `{SOURCE_CALL}` may name brain-source-check; found {named}")

    stages = [i for i, l in enumerate(code) if l == STAGE]
    if len(stages) != 1:
        failures.append(f"expected exactly one `{STAGE}` line; found {len(stages)}")
    staged = [i for i, l in enumerate(code) if l == STAGED_CALL]
    writes = [i for i, l in enumerate(code) if l == WRITE]
    zips = [i for i, l in enumerate(code) if l.startswith(ZIP_PREFIX)]
    for label, found in (("staged-check call", staged), ("brain-source-sha write", writes), ("zip -rq line", zips)):
        if len(found) != 1:
            failures.append(f"expected exactly one {label}; found {len(found)}")
    if len(stages) == len(staged) == len(writes) == len(zips) == 1 and not (stages[0] < staged[0] < writes[0] < zips[0]):
        failures.append("order must be: just stage-plugin, staged-check call, brain-source-sha write, zip -rq")
    mentions = [l for l in code if "brain-staged-check" in l]
    if mentions != [STAGED_CALL]:
        failures.append(f"only `{STAGED_CALL}` may name brain-staged-check; found {mentions}")
    assigns = [l for l in code if l.startswith("brain_tip=")]
    if assigns != [SOURCE_CALL]:
        failures.append(f"brain_tip may be assigned only by `{SOURCE_CALL}`; found {assigns}")
    return failures


def seeds(body: list[str]) -> dict[str, list[str]]:
    """One seeded violation per pinned line or ordering, cut from the real body."""

    def find(exact: str) -> int:
        i = next((i for i, l in enumerate(body) if l.strip() == exact), None)
        assert i is not None, f"seed anchor {exact!r} not found: the pin and the justfile disagree"
        return i

    def drop(exact: str) -> list[str]:
        i = find(exact)
        return body[:i] + body[i + 1 :]

    def edit(exact: str, new: str) -> list[str]:
        i = find(exact)
        return body[:i] + [new] + body[i + 1 :]

    def insert_after(exact: str, extra: str) -> list[str]:
        i = find(exact)
        return body[: i + 1] + [extra] + body[i + 1 :]

    def move_after(moved: str, anchor_prefix: str) -> list[str]:
        rest = drop(moved)
        j = next(i for i, l in enumerate(rest) if l.strip().startswith(anchor_prefix))
        return rest[: j + 1] + [moved] + rest[j + 1 :]

    guard_line = next(l for l in body if l.strip().startswith(HOME_GUARD_PREFIX))
    return {
        "set -e dropped": edit(SET_E, "set -uo pipefail"),
        "source call removed": drop(SOURCE_CALL),
        "source call has || true": edit(SOURCE_CALL, SOURCE_CALL + " || true"),
        "command ahead of the source call": insert_after(guard_line.strip(), "echo before"),
        "second source-check line": insert_after(SOURCE_CALL, "scripts/brain-source-check >/dev/null"),
        "second stage-plugin": insert_after(WRITE, STAGE),
        "stage-plugin removed": drop(STAGE),
        "staged call removed": drop(STAGED_CALL),
        "staged call has || true": edit(STAGED_CALL, STAGED_CALL + " || true"),
        "staged call has an argument appended": edit(STAGED_CALL, STAGED_CALL + " extra"),
        "staged call before stage-plugin": move_after(STAGED_CALL, HOME_GUARD_PREFIX),
        "write before the staged call": move_after(WRITE, HOME_GUARD_PREFIX),
        "write after zip": move_after(WRITE, ZIP_PREFIX),
        "write removed": drop(WRITE),
        "brain_tip reassigned": insert_after(STAGED_CALL, "brain_tip=$staged_elsewhere"),
    }


def main() -> int:
    proc = subprocess.run(
        ["just", "--dump", "--dump-format", "json"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    if proc.returncode != 0:
        print(f"test-package-brain-pin: `just --dump` failed: {proc.stderr.strip()}", file=sys.stderr)
        return 1
    dump = json.loads(proc.stdout)
    if "package" not in dump["recipes"]:
        print("test-package-brain-pin: FAILED: no `package` recipe", file=sys.stderr)
        return 1
    # A non-text fragment (a `{{ ... }}` interpolation) is rendered `<expr>`, never dropped.
    body = ["".join(f if isinstance(f, str) else "<expr>" for f in line) for line in dump["recipes"]["package"]["body"]]

    problems = [f"package: {f}" for f in check_package_body(body)]
    count = 0
    if not problems:
        # Seeds are cut from a clean body; on a violating one the real findings above
        # are the report and the seeds' anchors may be gone.
        for name, seeded in seeds(body).items():
            count += 1
            if not check_package_body(seeded):
                problems.append(f"seed `{name}` was NOT caught: the pin cannot fail on it")

    if problems:
        print("test-package-brain-pin: FAILED", file=sys.stderr)
        for p in problems:
            print(f"  - {p}", file=sys.stderr)
        return 1
    print(f"test-package-brain-pin: package lines and order pinned; {count} seeded violations each caught")
    return 0


if __name__ == "__main__":
    sys.exit(main())
