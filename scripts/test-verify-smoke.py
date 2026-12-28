#!/usr/bin/env python3
"""test-verify-smoke - the standing proof that `verify-smoke` can go red (#4548, R8).

A smoke gate that has never been seen failing is a claim, not a gate. This puts a
stub in each seat of `just verify-smoke <puck> <brain>` with the real partner:

  - a stub exiting 1, and a silent stub exiting 0, in each seat. NOTE these two die at
    the recipe's first assertion (the lint fact for `puck`, the no-`--db` control for
    `brain`), so alone they do not prove the later output facts can go red;
  - stubs that get PAST that first assertion and then fail the later fact: a `puck`
    that prints the lint line and then exits 1 (or silently 0) on `merge land`, and a
    `brain` that passes the no-`--db` control (`--db` -> exit 0, otherwise exit 1) and
    prints nothing, so `task create` yields no id;
  - every run is non-zero and its failure names `verify-smoke`;
  - the real pair (`plugin/bin`, staged by `ci-plugin` before this script runs): 0;
  - a copy of the justfile whose `verify-smoke` skips writing DS-2, run with the real pair:
    non-zero, and its output holds `brain-not-set-up` (R-20 criterion 1's control, R-19).

It also pins the wiring structurally, from `just --dump` like
`scripts/test-ci-plugin-deps.py`: `ci` lists `verify-smoke` as a PRIOR dependency
after `ci-plugin` and holds `./plugin/bin/puck floor check`; `verify-smoke` has no
`stage-plugin` dependency, direct or transitive (a stub run would restage `plugin/`
mid-`ci`); `ci-plugin` runs this script.

Exit 0 all held, 1 a finding, 2 inoperable (no staged binaries, `just` unrunnable).
"""

from __future__ import annotations

import json
import re
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent
REAL_PUCK = REPO_ROOT / "plugin" / "bin" / "puck"
REAL_BRAIN = REPO_ROOT / "plugin" / "bin" / "brain"
FLOOR_LINE = "./plugin/bin/puck floor check"


def is_gate_line(line: str) -> bool:
    """`@` (quiet) is allowed; `-` is just's ignore-errors mark, under which `ci` would
    go green on every RED, so a `-` form is not the gate line."""
    return line.strip().lstrip("@").strip() == FLOOR_LINE


def just_dump() -> dict:
    try:
        proc = subprocess.run(
            ["just", "--dump", "--dump-format", "json"],
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
            check=False,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
    except OSError as e:
        print(f"test-verify-smoke: `just` is not runnable: {e}", file=sys.stderr)
        sys.exit(2)
    if proc.returncode != 0:
        print(f"test-verify-smoke: `just --dump` failed: {proc.stderr.strip()}", file=sys.stderr)
        sys.exit(2)
    return json.loads(proc.stdout)


def priors(dump: dict, recipe: str) -> list[str]:
    r = dump["recipes"][recipe]
    return [d["recipe"] for d in r["dependencies"][: r["priors"]]]


def body_lines(dump: dict, recipe: str) -> list[str]:
    """Each body line as text; a non-text fragment (a `{{ ... }}` interpolation) is rendered as
    `<expr>`, never dropped (scripts/test-disk-preflight.py renders it the same way)."""
    return [
        "".join(frag if isinstance(frag, str) else "<expr>" for frag in line)
        for line in dump["recipes"][recipe]["body"]
    ]


# The fixture HOME `verify-smoke` runs under (R-20): made, exported, and filled through literal
# "$tmp/home" paths, so a dropped `export` cannot send the writes into the runner's real HOME.
# It is pinned as one contiguous run of code lines, ahead of the first spawn of anything.
SMOKE_FIXTURE = [
    'mkdir "$tmp/home"',
    'export HOME="$tmp/home"',
    'mkdir -p "$tmp/home/.config/puck"',
    ': > "$tmp/home/brain.db"',
    "printf '[database]\\npath = \"%s/brain.db\"\\n' \"$tmp/home\" > \"$tmp/home/.config/puck/brain.toml\"",
    "unset BRAIN_DB_PATH",
]
# The only other line that sets HOME: the control, under an empty HOME of its own.
SMOKE_EMPTY_HOME = 'if HOME="$tmp/empty-home" "$brain" task list >/dev/null 2>&1; then'


def smoke_fixture_findings(dump: dict) -> list[str]:
    r = dump["recipes"]["verify-smoke"]
    found: list[str] = []
    if r["attributes"]:
        found.append(f"verify-smoke: carries attributes {r['attributes']!r}, want none")
    code = [l.strip() for l in body_lines(dump, "verify-smoke") if not l.strip().startswith("#")]
    at = [i for i in range(len(code)) if code[i : i + len(SMOKE_FIXTURE)] == SMOKE_FIXTURE]
    if len(at) != 1:
        found.append(
            f"verify-smoke: the fixture-HOME run (mkdir, export HOME, literal $tmp/home writes, unset) "
            f"is not present exactly once as contiguous lines: {SMOKE_FIXTURE}"
        )
        return found
    first_spawn = next((i for i, l in enumerate(code) if '"$puck"' in l or '"$brain"' in l or l.startswith("git ")), None)
    if first_spawn is None or first_spawn < at[0]:
        found.append("verify-smoke: something is spawned before the fixture HOME is exported")
    for l in code:
        if "$HOME" in l or "${HOME" in l:
            found.append(f"verify-smoke: a line reads $HOME, which is the runner's if the export is lost: {l}")
    sets_home = [l for l in code if re.search(r"(?<![A-Za-z0-9_])HOME=", l)]
    if sets_home != [SMOKE_FIXTURE[1], SMOKE_EMPTY_HOME]:
        found.append(f"verify-smoke: the lines setting HOME are {sets_home}, want the export and the empty-HOME control")
    return found


def seeded_smoke_findings(dump: dict) -> list[str]:
    """Each seed edits a copy of the DUMP (nothing is run, and no justfile is executed) and
    must fail `smoke_fixture_findings` with its named text."""
    found: list[str] = []
    body = dump["recipes"]["verify-smoke"]["body"]
    index = {"".join(f for f in line if isinstance(f, str)).strip(): n for n, line in enumerate(body)}

    def seeded(label: str, expected: str, edit) -> None:
        copy = json.loads(json.dumps(dump))
        edit(copy["recipes"]["verify-smoke"])
        got = smoke_fixture_findings(copy)
        if not got:
            found.append(f"seeded verify-smoke `{label}` passed the pin; it must fail")
        elif not any(expected in g for g in got):
            found.append(f"seeded verify-smoke `{label}` failed, but no finding holds {expected!r}: {got}")

    export = index.get(SMOKE_FIXTURE[1])
    write = index.get(SMOKE_FIXTURE[3])
    if export is None or write is None:
        return ["seeded verify-smoke: the fixture lines the seeds anchor on are not in the dump"]
    seeded("export HOME deleted", "contiguous lines", lambda r: r["body"].pop(export))
    seeded("a write through $HOME", "contiguous lines", lambda r: r["body"].__setitem__(write, [': > "$HOME/brain.db"']))
    seeded("the export moved after the writes", "contiguous lines", lambda r: r["body"].insert(write + 2, r["body"].pop(export)))
    seeded("an interpolation on a fixture line", "contiguous lines", lambda r: r["body"][write].append(["x"]))
    seeded("an attribute on the recipe", "carries attributes", lambda r: r["attributes"].append("script"))
    return found


def structure_findings(dump: dict) -> list[str]:
    found: list[str] = []
    for needed in ("ci", "ci-full", "ci-plugin", "verify-smoke"):
        if needed not in dump["recipes"]:
            return [f"the justfile has no `{needed}` recipe"]
    # #4574: `ci` runs the skip check, then `just ci-full`; the dependency list is ci-full's.
    if not any(l.strip().lstrip("@").strip() == "just ci-full" for l in body_lines(dump, "ci")):
        found.append("`ci` body does not call `just ci-full` unconditionally after the skip check")
    ci = priors(dump, "ci-full")
    if "ci-plugin" not in ci or "verify-smoke" not in ci:
        found.append(f"`ci-full` must list ci-plugin and verify-smoke as prior dependencies; has {ci}")
    elif ci.index("verify-smoke") < ci.index("ci-plugin"):
        found.append(f"`verify-smoke` must come AFTER `ci-plugin` in `ci-full`; order is {ci}")
    for dep in dump["recipes"]["ci-full"]["dependencies"]:
        if dep["recipe"] == "verify-smoke" and dep["arguments"]:
            found.append(f"`ci-full` passes arguments to verify-smoke: {dep['arguments']}")
    if not any(is_gate_line(l) for l in body_lines(dump, "ci")):
        found.append(f"`ci` body does not hold `{FLOOR_LINE}` (a `-` prefix does not count)")
    seen: set[str] = set()
    todo = [d["recipe"] for d in dump["recipes"]["verify-smoke"]["dependencies"]]
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        todo.extend(d["recipe"] for d in dump["recipes"][name]["dependencies"])
    if "stage-plugin" in seen:
        found.append(f"`verify-smoke` reaches `stage-plugin` through {sorted(seen)}")
    if not any("scripts/test-verify-smoke.py" in l for l in body_lines(dump, "ci-plugin")):
        found.append("`ci-plugin` does not run scripts/test-verify-smoke.py")
    names = [p["name"] for p in dump["recipes"]["verify-smoke"]["parameters"]]
    if names != ["puck", "brain"]:
        found.append(f"`verify-smoke` parameters must be [puck, brain] in order; are {names}")
    return found


def run_gate(puck: Path, brain: Path) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            ["just", "verify-smoke", str(puck), str(brain)],
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
            stdin=subprocess.DEVNULL,
            check=False,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
    except OSError as e:
        print(f"test-verify-smoke: `just` is not runnable: {e}", file=sys.stderr)
        sys.exit(2)


def make_script(directory: Path, name: str, body: str) -> Path:
    path = directory / name
    path.write_text(f"#!/bin/sh\n{body}\n")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def make_stub(directory: Path, name: str, code: int) -> Path:
    return make_script(directory, name, f"exit {code}")


def merge_land_env_findings(directory: Path) -> list[str]:
    """`puck merge` refuses `git-env-unsupported` when `GIT_CONFIG_GLOBAL` or
    `GIT_CONFIG_SYSTEM` (or five more variables) is present in its environment, with
    any value (docs/specs/puck-merge.md R11 and section 7 item 15). The recipe exports
    both for its git fixtures, so its `merge land` call must run without them. A stub
    `puck` records whether either is present when it is called as `merge land`; the
    gate is red either way (the stub exits 1), the marker is what is read."""
    marker = directory / "merge-land-env"
    stub = make_script(
        directory,
        "pe",
        'case "$1 $2" in "plugin check-frontmatter") echo \'plugin check-frontmatter: ok (stub)\'; exit 0;; esac\n'
        'if [ "$1 $2" = "merge land" ]; then\n'
        '  if [ -n "${GIT_CONFIG_GLOBAL+x}" ] || [ -n "${GIT_CONFIG_SYSTEM+x}" ]; then s=present; else s=absent; fi\n'
        f'  printf "%s" "$s" > "{marker}"\n'
        "fi\n"
        "exit 1",
    )
    run_gate(stub, REAL_BRAIN)
    if not marker.is_file():
        return ["the recipe never reached `merge land` with the lint-passing stub: no env record"]
    seen = marker.read_text()
    if seen != "absent":
        return [
            "the recipe's `merge land` call runs with GIT_CONFIG_GLOBAL or GIT_CONFIG_SYSTEM "
            "present in the environment, which `puck merge` refuses (R11)"
        ]
    return []


def no_ds2_findings() -> list[str]:
    """R-20 criterion 1's control, with R-19: a `verify-smoke` that does not write DS-2 into
    its fixture HOME is refused by the shipped `puck`, so the gate goes red and its output
    holds `brain-not-set-up`. The seed is a COPY of the justfile with the DS-2 write line
    replaced by `true`; the repository's justfile is never edited. The copy runs the real
    pair from this repository's working directory."""
    write = SMOKE_FIXTURE[4]
    text = (REPO_ROOT / "justfile").read_text()
    if text.count(write) != 1:
        return [f"the justfile holds the verify-smoke DS-2 write {text.count(write)} times, want 1"]
    with tempfile.TemporaryDirectory() as tmp:
        seeded = Path(tmp) / "justfile"
        seeded.write_text(text.replace(write, "true"))
        try:
            proc = subprocess.run(
                [
                    "just",
                    "--justfile",
                    str(seeded),
                    "--working-directory",
                    str(REPO_ROOT),
                    "verify-smoke",
                ],
                cwd=REPO_ROOT,
                capture_output=True,
                text=True,
                stdin=subprocess.DEVNULL,
                check=False,
                timeout=HARNESS_WALL_CLOCK_SECONDS,
            )
        except OSError as e:
            print(f"test-verify-smoke: `just` is not runnable: {e}", file=sys.stderr)
            sys.exit(2)
    text = proc.stdout + proc.stderr
    if proc.returncode == 0:
        return ["a verify-smoke that skips writing DS-2 PASSED the gate"]
    if "brain-not-set-up" not in text:
        return [f"a verify-smoke that skips writing DS-2 failed without `brain-not-set-up`: {text.strip()}"]
    return []


def main() -> int:
    for real in (REAL_PUCK, REAL_BRAIN):
        if not real.is_file():
            print(f"test-verify-smoke: {real} is missing; run after `stage-plugin`", file=sys.stderr)
            return 2

    findings: list[str] = []
    # Seeded: the pin must reject the ignore-errors form of the gate line.
    if is_gate_line("-./plugin/bin/puck floor check") or is_gate_line("@-./plugin/bin/puck floor check"):
        findings.append("the gate-line pin accepts a `-` (ignore-errors) prefix")
    if not is_gate_line("@./plugin/bin/puck floor check"):
        findings.append("the gate-line pin rejects the plain `@` form")
    dump = just_dump()
    findings += structure_findings(dump)
    findings += smoke_fixture_findings(dump)
    findings += seeded_smoke_findings(dump)

    lint_ok = "case \"$1 $2\" in \"plugin check-frontmatter\") echo 'plugin check-frontmatter: ok (stub)'; "
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        runs: list[tuple[str, Path, Path]] = [
            ("puck stub exiting 1", make_stub(d, "p1", 1), REAL_BRAIN),
            ("silent puck stub exiting 0", make_stub(d, "p0", 0), REAL_BRAIN),
            (
                "puck stub that lints then exits 1 on merge land",
                make_script(d, "pl1", lint_ok + "exit 0;; esac\nexit 1"),
                REAL_BRAIN,
            ),
            (
                "puck stub that lints then silently exits 0 on merge land",
                make_script(d, "pl0", lint_ok + "exit 0;; esac\nexit 0"),
                REAL_BRAIN,
            ),
            ("brain stub exiting 1", REAL_PUCK, make_stub(d, "b1", 1)),
            ("silent brain stub exiting 0", REAL_PUCK, make_stub(d, "b0", 0)),
            (
                "brain stub that passes the no-db control and prints nothing",
                REAL_PUCK,
                make_script(d, "bc", "case \"$1\" in --db) exit 0;; *) exit 1;; esac"),
            ),
        ]
        for label, puck, brain in runs:
            proc = run_gate(puck, brain)
            text = proc.stdout + proc.stderr
            if proc.returncode == 0:
                findings.append(f"a {label} PASSED the gate")
            elif "verify-smoke" not in text:
                findings.append(f"a {label} failed without naming verify-smoke: {text.strip()}")
        findings += merge_land_env_findings(d)
    findings += no_ds2_findings()

    real = run_gate(REAL_PUCK, REAL_BRAIN)
    if real.returncode != 0:
        findings.append(f"the real pair failed the gate ({real.returncode}): {(real.stdout + real.stderr).strip()}")

    if findings:
        print("test-verify-smoke: FAILED", file=sys.stderr)
        for f in findings:
            print(f"  - {f}", file=sys.stderr)
        return 1
    print(f"test-verify-smoke: {len(runs)} stub runs failed the gate, the real pair passed, wiring held")
    return 0


if __name__ == "__main__":
    sys.exit(main())
