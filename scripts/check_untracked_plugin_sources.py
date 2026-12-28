#!/usr/bin/env python3
"""check_untracked_plugin_sources — fail the gate when `plugin-public/` or
`plugin-private/` carries a file git does not know about (#3291, face 4).

⛔ WHY THIS EXISTS. `scripts/stage_from_index.py` stages ONLY what
`git ls-files` reports for a tree (#3366) — deliberately, so the staged
artifact is a pure function of the index rather than of whatever happens to
be sitting on disk. That correctness property has a blind spot at `ci` time:
a brand-new `SKILL.md` or agent file that was written but never `git add`ed
is untracked, so staging silently skips it — and every check downstream
(`validate-plugin.sh`, `check-payload-links`, ...) never sees it either,
because none of them read anything but the staged tree. (The `puck plugin
check-*` verbs, #3946, read the source trees on disk instead and DO see an
untracked file, but what they pass is not what ships, so they do not close
this gap; this script and `package`'s clean-tree refusal do.) The gate reports green over a component nobody has verified. That is
the SAME false-green shape #3291's other faces name for stale staged output,
one layer earlier: at the git-status layer instead of the mtime layer.

`just package` already refuses on ANY dirty tree (`git status --porcelain`
over the whole repo) before it will cut a release artifact — an untracked
file anywhere blocks it, for exactly this reason ("an artifact built ... from
an uncommitted change is not reproducible from a commit"). `just ci` /
`just ci-plugin` carry no such refusal, so a worktree mid-edit can run the
gate green with a brand-new, wholly unchecked component sitting right next
to the ones that were checked. This is that refusal's `ci`-time counterpart,
scoped to the two source trees that actually reach the shipped plugin.

⚠ POLARITY. This asks git what IT already treats as ignored
(`--exclude-standard`, which reads `.gitignore` at every level plus any
configured global excludes) rather than re-deriving an exclusion list here —
a second, independently-maintained list would drift from the one
`.gitignore` already states, and `puck-security-layered` says enumerate the
permitted where an omission lets something through; git's own tracked/
ignored classification already IS that enumeration, so re-implementing it
would only add a second copy to keep in sync.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent

# The two trees that actually reach the shipped plugin (see stage_from_index.py).
# `scripts/`, `docs/`, etc. are out of scope for this check on purpose — an
# untracked file there does not silently ship unchecked the way one here does.
SCANNED_TREES = ("plugin-public", "plugin-private")


class ScanRefused(Exception):
    """The scan could not run — fail closed rather than silently pass."""


def untracked_files(repo_root: Path, trees: tuple[str, ...]) -> list[str]:
    """Untracked, non-ignored paths under any of `trees` — exactly what
    `git add` would pick up, relative to `repo_root`."""
    proc = subprocess.run(
        ["git", "ls-files", "--others", "--exclude-standard", "-z", "--", *trees],
        cwd=repo_root,
        capture_output=True,
        text=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    if proc.returncode != 0:
        raise ScanRefused(f"git ls-files --others failed: {proc.stderr.strip()}")
    return [p for p in proc.stdout.split("\0") if p]


def main() -> int:
    try:
        found = untracked_files(REPO_ROOT, SCANNED_TREES)
    except ScanRefused as exc:
        print(f"check-untracked-plugin-sources: REFUSING — {exc}", file=sys.stderr)
        return 1

    if found:
        trees = ", ".join(f"{t}/" for t in SCANNED_TREES)
        print(
            f"check-untracked-plugin-sources: {len(found)} untracked file(s) under {trees} — "
            "commit or remove these before ci can check them:",
            file=sys.stderr,
        )
        for path in sorted(found):
            print(f"  {path}", file=sys.stderr)
        print(
            "\nstage_from_index.py stages only what `git ls-files` reports (#3366), so an "
            "untracked file here is silently skipped by staging and never reaches any "
            "downstream check — a false green over a component nobody has verified.",
            file=sys.stderr,
        )
        return 1

    trees = ", ".join(f"{t}/" for t in SCANNED_TREES)
    print(f"check-untracked-plugin-sources: no untracked files under {trees}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
