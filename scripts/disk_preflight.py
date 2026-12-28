#!/usr/bin/env python3
"""disk_preflight — fail `just ci` loudly, and first, when the volume that holds
the cargo target dir is too full to build on (#3976).

WHY. 2026-10-14: nine worktree `target/` dirs held ~28 GB, four or five agents
were building at once, the data volume hit 100%, and main's `just ci` went red
with ENOSPC surfacing as an unrelated failure — a red that said nothing about
the work. This check runs before any build step and says what the problem is:
"N GB free, need M GB".

THE THRESHOLD, AND ITS BASIS (`MIN_FREE_GB` in the justfile). Measured
2026-10-14 on this machine: agent worktree `target/` dirs 1.8-4.3 GB each
(task #3976), 2.3-2.7 GB for the four present when this was written; the
primary checkout's `target/` 7.5 GB. The primary's figure is a warm tree
accumulated over weeks, not what a cold build needs, so it does not set the
floor. A cold worktree's full `ci` (dev + test + clippy + release profiles)
therefore needs room for ~4.3 GB; 6 GB is that plus ~40% headroom for
`plugin/` staging and the SBOM step. Inferred, not measured
end to end: that 6 GB covers a cold `just ci`. If a cold build is ever seen to
exceed it, raise the justfile constant; the figure is not derived from
anything that updates itself.

WHAT 6 GB DOES NOT COVER. It is per-build and point-in-time: the figure is read
once, at the start. Several builds starting together can each see enough room
and together fill the disk — the 2026-10-14 incident was exactly that
concurrency. This check turns a lone disk-full red into a labelled one and
refuses a build that starts on an already-full volume; it does not serialise
builds. Queuing heavy builds across sessions is the coordinating session's job,
and `puck hook reclaim-agent-target` (freeing finished agents' `target/`) is
the other half. The coordinating session ruled (#3976 review) to keep 6 GB and say this plainly.

FAILS CLOSED (control-integrity CI1). A measurement that errors, returns a
non-finite or negative number, or a threshold that does not parse, exits 2 —
never 0. Exit 1 is "measured, too low". There is no env var or flag that
skips the check.

TESTABILITY. `measure_free_bytes` takes the disk-usage function as a parameter
and `main` takes both it and the environment, so
`scripts/test-disk-preflight.py` seeds a low reading without filling a disk.
"""

from __future__ import annotations

import argparse
import math
import os
import shutil
import sys
from pathlib import Path
from typing import Callable, Mapping

GB = 1024**3


def volume_probe_path(target_dir: Path) -> Path:
    """The nearest existing ancestor of `target_dir` — a cold worktree has no
    `target/` yet, and statvfs on the volume needs a path that exists. The
    target dir is created inside the repo, so its nearest existing ancestor is
    on the same volume unless `target/` is itself a mount or symlink, in which
    case it exists and is probed directly."""
    p = target_dir
    while not p.exists():
        if p.parent == p:
            raise OSError(f"no existing ancestor of {target_dir}")
        p = p.parent
    return p


def measure_free_bytes(
    path: Path, disk_usage: Callable[[str], object] = shutil.disk_usage
) -> int:
    free = disk_usage(str(path)).free  # type: ignore[attr-defined]
    if isinstance(free, bool) or not isinstance(free, (int, float)):
        raise ValueError(f"free-space reading is not a number: {free!r}")
    if not math.isfinite(free) or free < 0:
        raise ValueError(f"free-space reading is not a usable size: {free!r}")
    return int(free)


def target_dir_for(repo_root: Path, env: Mapping[str, str]) -> Path:
    """`CARGO_TARGET_DIR` when set (cargo builds there), else `<repo>/target`."""
    override = env.get("CARGO_TARGET_DIR")
    if override:
        p = Path(override)
        return p if p.is_absolute() else repo_root / p
    return repo_root / "target"


def main(
    argv: list[str],
    disk_usage: Callable[[str], object] = shutil.disk_usage,
    env: Mapping[str, str] | None = None,
) -> int:
    env = os.environ if env is None else env
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--repo-root", required=True, type=Path)
    parser.add_argument("--min-free-gb", required=True)
    try:
        args = parser.parse_args(argv)
    except SystemExit:
        return 2  # argparse already printed usage; a bad invocation never passes
    try:
        need_gb = float(args.min_free_gb)
        if not math.isfinite(need_gb) or need_gb <= 0:
            raise ValueError("must be a positive finite number")
    except ValueError as exc:
        print(f"disk-preflight: FAIL (cannot run) — bad --min-free-gb {args.min_free_gb!r}: {exc}", file=sys.stderr)
        return 2
    try:
        target = target_dir_for(args.repo_root, env)
        free = measure_free_bytes(volume_probe_path(target), disk_usage)
    except Exception as exc:  # noqa: BLE001 — every measurement error must deny
        print(
            f"disk-preflight: FAIL (cannot measure free space for the volume holding {args.repo_root}/target) — "
            f"{type(exc).__name__}: {exc}. Refusing to build blind.",
            file=sys.stderr,
        )
        return 2
    free_gb = free / GB
    # Floor, never round: 5.96 GB free must read "5.9", or the message says
    # "6.0 free, need 6" and fails with a figure that looks sufficient.
    shown_gb = math.floor(free_gb * 10) / 10
    need_fmt = f"{need_gb:g}"
    if free_gb < need_gb:
        print(
            f"disk-preflight: FAIL — {shown_gb:.1f} GB free, need {need_fmt} GB on the volume holding {target.resolve()}. "
            "Not building: a full disk surfaces later as an unrelated test failure. "
            "Free space (finished agent worktrees' target/ dirs are rebuildable) and re-run.",
            file=sys.stderr,
        )
        return 1
    print(f"disk-preflight: ok — {shown_gb:.1f} GB free, need {need_fmt} GB ({target.resolve()})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
