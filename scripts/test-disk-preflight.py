#!/usr/bin/env python3
"""test-disk-preflight — seeded-violation pins for scripts/disk_preflight.py (#3976).

The free-space reading is INJECTED (no disk is filled). Each case is a
property of the spec "fail loudly with 'N GB free, need M GB' below the
threshold; fail closed on a measurement error":

  low reading            -> exit 1, stderr says "3.0 GB free, need 6 GB"
  reading == threshold   -> exit 0 (boundary: below fails, equal passes)
  reading raises         -> exit 2 (closed), message names the cause
  garbage readings       -> exit 2 (None, str, NaN, negative)
  bad threshold          -> exit 2 (non-numeric, zero, negative, inf)
  cold target dir        -> probes the nearest existing ancestor, not a crash
  CARGO_TARGET_DIR       -> the volume of THAT dir is the one measured
  real statvfs, absurd M -> exit 1 through the production path, no injection
  justfile wiring        -> ci and each build chain depend on ci-preflight as a
                            PRIOR dependency, first in the list
"""

from __future__ import annotations

import contextlib
import io
import json
import re
import subprocess
import sys
import tempfile
from collections import namedtuple
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import disk_preflight as dp  # noqa: E402
from harness_bounds import HARNESS_WALL_CLOCK_SECONDS  # noqa: E402

REPO = Path(__file__).resolve().parent.parent
Usage = namedtuple("Usage", "total used free")
FAILURES: list[str] = []


CARGO_OR_DOCKER = re.compile(r"\b(cargo|docker)\b")
# Recipes that mention cargo/docker and are deliberately NOT preflighted.
EXEMPT = {
    "fmt": "`cargo fmt` rewrites source files in place; it builds nothing and needs no target/ room",
    "package": "calls `just stage-plugin` (which carries the preflight) after its own guards",
}


def priors_of(dump, name):
    r = dump["recipes"][name]
    return [d["recipe"] for d in r["dependencies"][: r["priors"]]]


def recipe_lines(dump, name):
    out = []
    for line in dump["recipes"][name]["body"]:
        out.append("".join(p if isinstance(p, str) else "<expr>" for p in line))
    return out


def body_text(dump, name):
    """Executable lines only: a `#` comment that mentions cargo is prose, not a
    build (the `package` recipe has one)."""
    return "\n".join(l for l in recipe_lines(dump, name) if not l.lstrip().startswith("#"))


def transitive_priors(dump, name, seen=None):
    seen = set() if seen is None else seen
    for p in priors_of(dump, name):
        if p not in seen:
            seen.add(p)
            transitive_priors(dump, p, seen)
    return seen


def reconcile(dump, exempt):
    """Problems, as strings. Keyed on the attribute the claim is about: a recipe
    BODY that runs cargo or docker, reconciled against the computed dependency
    graph — not a hand-kept list of recipes."""
    problems = []
    for name, r in dump["recipes"].items():
        if name == "ci-preflight":
            continue
        runs = bool(CARGO_OR_DOCKER.search(body_text(dump, name)))
        protected = "ci-preflight" in transitive_priors(dump, name)
        if runs and not protected and name not in exempt:
            problems.append(f"{name}: runs cargo/docker with no ci-preflight prior and no exemption")
    for name in exempt:
        if name not in dump["recipes"]:
            problems.append(f"{name}: exemption names a recipe that no longer exists")
        elif not CARGO_OR_DOCKER.search(body_text(dump, name)):
            problems.append(f"{name}: exempt but no longer runs cargo/docker")
        elif "ci-preflight" in transitive_priors(dump, name):
            problems.append(f"{name}: exempt but already preflighted")
    return problems


def run(argv, usage, env=None):
    err, out = io.StringIO(), io.StringIO()
    with contextlib.redirect_stderr(err), contextlib.redirect_stdout(out):
        rc = dp.main(argv, disk_usage=usage, env={} if env is None else env)
    return rc, out.getvalue(), err.getvalue()


def check(name, cond, detail=""):
    if not cond:
        FAILURES.append(f"{name}: {detail}")


def fixed(free):
    return lambda _p: Usage(0, 0, free)


def main() -> int:
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        a = ["--repo-root", str(root), "--min-free-gb"]

        rc, _, err = run(a + ["6"], fixed(int(3 * dp.GB)))
        check("low reading exits 1", rc == 1, f"rc={rc}")
        check("low reading message", "3.0 GB free, need 6 GB" in err, err)

        rc, out, _ = run(a + ["6"], fixed(6 * dp.GB))
        check("equal to threshold passes", rc == 0, f"rc={rc}")
        check("pass reports the numbers", "6.0 GB free" in out, out)

        rc, _, err = run(a + ["6"], fixed(6 * dp.GB - 1))
        check("one byte under fails", rc == 1, f"rc={rc}")
        check("figure is floored, never '6.0 free, need 6'", "5.9 GB free, need 6 GB" in err, err)

        def boom(_p):
            raise OSError("statvfs: I/O error")

        rc, _, err = run(a + ["6"], boom)
        check("measurement error exits 2", rc == 2, f"rc={rc}")
        check("measurement error names cause", "OSError" in err and "cannot measure" in err, err)

        for label, bad in [("None", None), ("str", "lots"), ("nan", float("nan")), ("neg", -1), ("inf-neg", float("-inf"))]:
            rc, _, err = run(a + ["6"], fixed(bad))
            check(f"garbage reading {label} exits 2", rc == 2, f"rc={rc} {err}")

        for bad in ["abc", "0", "-3", "inf", "nan", ""]:
            rc, _, _ = run(a + [bad], fixed(100 * dp.GB))
            check(f"bad threshold {bad!r} exits 2", rc == 2, f"rc={rc}")
        rc, _, _ = run(["--repo-root", str(root)], fixed(100 * dp.GB))
        check("missing threshold exits 2", rc == 2, f"rc={rc}")

        seen = []

        def spy(p):
            seen.append(p)
            return Usage(0, 0, 100 * dp.GB)

        rc, _, _ = run(a + ["6"], spy)
        check("cold target probes an existing ancestor", rc == 0 and Path(seen[0]).exists(), f"rc={rc} seen={seen}")

        other = root / "elsewhere"
        other.mkdir()
        seen.clear()
        rc, _, _ = run(a + ["6"], spy, env={"CARGO_TARGET_DIR": str(other)})
        check("CARGO_TARGET_DIR is the measured volume", seen == [str(other)], f"seen={seen}")

    res = subprocess.run(
        [sys.executable, str(REPO / "scripts" / "disk_preflight.py"), "--repo-root", str(REPO), "--min-free-gb", "1e12"],
        capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    check("real statvfs, absurd threshold exits 1", res.returncode == 1 and "GB free, need" in res.stderr, f"{res.returncode} {res.stderr}")

    dump = json.loads(subprocess.run(
        ["just", "--dump", "--dump-format", "json"], cwd=REPO, capture_output=True, text=True,
        timeout=HARNESS_WALL_CLOCK_SECONDS, check=True,
    ).stdout)
    for recipe in ("ci-full", "ci-rust", "ci-repo", "ci-plugin"):
        check(f"{recipe} depends on ci-preflight first", priors_of(dump, recipe)[:1] == ["ci-preflight"], f"priors={priors_of(dump, recipe)}")

    # M4: the threshold is a literal on the recipe line, not an overridable variable.
    check("no min_free_gb variable exists to override", "min_free_gb" not in dump.get("assignments", {}), str(dump.get("assignments")))
    lines = recipe_lines(dump, "ci-preflight")
    check("ci-preflight runs the script with a literal threshold",
          lines == ["python3 scripts/disk_preflight.py --repo-root . --min-free-gb 6"], str(lines))
    override = subprocess.run(["just", "min_free_gb=1e-9", "ci-preflight"], cwd=REPO, capture_output=True, text=True,
                              timeout=HARNESS_WALL_CLOCK_SECONDS)
    check("a command-line override of the threshold is refused", override.returncode != 0 and "ok —" not in override.stdout,
          f"rc={override.returncode} {override.stdout!r}")

    # Reconciliation, opt-out polarity: every recipe that runs cargo/docker is
    # protected unless listed (with a reason) in EXEMPT. An unlisted new recipe fails.
    problems = reconcile(dump, EXEMPT)
    check("every cargo/docker recipe is preflighted or exempt", not problems, "; ".join(problems))
    seeded = json.loads(json.dumps(dump))
    seeded["recipes"]["seeded-new-recipe"] = {"name": "seeded-new-recipe", "body": [["cargo build --release"]],
                                              "dependencies": [], "priors": 0}
    check("seeded cargo recipe without preflight is caught", any("seeded-new-recipe" in p for p in reconcile(seeded, EXEMPT)))
    commented = json.loads(json.dumps(dump))
    commented["recipes"]["seeded-comment-only"] = {"name": "seeded-comment-only", "body": [["# runs cargo build somewhere"], ["echo hi"]],
                                                   "dependencies": [], "priors": 0}
    check("a comment mentioning cargo is not a cargo recipe", not any("seeded-comment-only" in p for p in reconcile(commented, EXEMPT)))
    seeded2 = json.loads(json.dumps(dump))
    seeded2["recipes"]["test"]["dependencies"] = []
    seeded2["recipes"]["test"]["priors"] = 0
    check("dropping preflight from `test` is caught", any(p.startswith("test:") for p in reconcile(seeded2, EXEMPT)))
    check("stale exemption (recipe gone) is caught", any("ghost" in p for p in reconcile(dump, {**EXEMPT, "ghost": "x"})))
    check("needless exemption (already protected) is caught", any("test" in p for p in reconcile(dump, {**EXEMPT, "test": "x"})))

    if FAILURES:
        for f in FAILURES:
            print(f"test-disk-preflight: FAIL {f}", file=sys.stderr)
        return 1
    print("test-disk-preflight: all cases passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
