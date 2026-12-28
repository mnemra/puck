#!/usr/bin/env python3
"""stage_from_index — copy the plugin's SOURCE trees into the staging tree by
reading the git INDEX, never a directory listing of the disk (#3366).

⛔ WHY THIS EXISTS. `just stage-plugin` used to run `cp -R plugin-public/.
plugin/`, which copies whatever is sitting on the disk. `just package` REFUSES
off `main` or on a dirty tree, and CLAUDE.md states the reason in its own words:
"an artifact built off a branch or from an uncommitted change is not
reproducible from a commit." The disk copy then put untracked, gitignored,
machine-local bytes into that same artifact — by construction NOT reproducible
from the commit. The guard was correct about what it checked; the mechanism
behind it handed back the property the guard exists to protect.

MEASURED 2026-08-18: three `__pycache__/*.pyc` files (~52KB)
shipped in `~/work/releases/puck-0.6.0.zip` and in the installed cache for
multiple versions, and ten `plugin/**/.claude/agent-memory/` DIRECTORY entries
shipped in all five zips from 0.5.41 through 0.6.0. Those directories were empty
(checked, with a positive control proving the instrument could return non-zero),
so nothing leaked — but `.claude/agent-memory/` is where agent memory is
WRITTEN, so the first memory file an agent writes with cwd under a source tree
would have gone into the next artifact with no error and no signal.

⛔ WHY THE INDEX AND NOT AN EXCLUSION LIST. `puck-security-layered`: "where an
omission means something gets through, enumerate the permitted." An exclusion
list has to be extended by whoever adds the next generated-file class, and the
omission is silent — the file simply ships. Reading the index enumerates the
permitted: an untracked file cannot reach the artifact at all, and forgetting to
`git add` a new component fails LOUD instead (the component is missing from the
staged tree, where `validate-plugin.sh` looks; the `puck plugin check-*` verbs
read the disk instead and would still see it, which is why
`check_untracked_plugin_sources.py` exists).

⚠ CONTENT COMES FROM THE WORKING TREE, MODE COMES FROM THE INDEX.
- Content from the working tree, deliberately: the dev loop edits a source file
  and re-stages without committing first, and `git archive`-style content from
  HEAD would silently stage the pre-edit version. `package`'s clean-tree guard
  is what makes working-tree content equal committed content at artifact time.
- Mode from the index, deliberately: `activate`'s postcheck compares FILE MODE
  as well as bytes, so a lost executable bit on `bin/*`, `hooks/*` or
  `scripts/stash-check` is a hard failure downstream. Taking the mode from the
  index makes the staged tree's permissions a pure function of the index rather
  than of whatever umask or `chmod` last touched this checkout.

`plugin/bin/` is the ONE exception to "everything staged is tracked": those two
binaries are COMPILED, so the build that just ran is the only correct source for
them. That copy stays in the `stage-plugin` recipe, visible as its own step,
rather than being blended in here. ⚠ `plugin-public/bin/{puck,brain}` were tracked
until #3261 — 5.8MB of build output committed into a source tree at 34037aa — so
this module used to stage those committed blobs and the recipe's binary copy had
to run afterward to overwrite them. They are untracked and gitignored now, so this
module contributes nothing under `bin/` for either source tree: the two steps
touch disjoint paths and their relative order in the recipe is no longer load-
bearing — `rm -rf plugin` before either one runs is what keeps the tree correct.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent

# The two blob modes git records for a regular file. Anything else is refused
# rather than interpreted: 120000 is a symlink (whose target would be copied as
# content, or followed out of the tree), 160000 is a gitlink to a submodule
# whose contents are not in this index at all. Neither exists in these trees
# today — measured, 43 entries at 100644 and 7 at 100755 — so
# refusing costs nothing now and fails loud if one ever appears.
FILE_MODES = {"100644": 0o644, "100755": 0o755}


class StagingError(Exception):
    """Staging refused. Raised rather than producing a staged tree that is not
    a pure function of the index."""


def index_entries(repo_root: Path, tree: str) -> list[tuple[str, str]]:
    """`[(mode, path)]` for every file git has in its index under `tree`, paths
    relative to `repo_root`. Untracked files are absent by construction — that
    is the whole point of this module."""
    proc = subprocess.run(
        ["git", "ls-files", "--stage", "-z", "--", tree],
        cwd=repo_root,
        capture_output=True,
        text=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    if proc.returncode != 0:
        raise StagingError(f"git ls-files failed for {tree!r}: {proc.stderr.strip()}")

    entries: list[tuple[str, str]] = []
    for record in proc.stdout.split("\0"):
        if not record:
            continue
        # Record shape: "<mode> <object> <stage>\t<path>"
        meta, tab, path = record.partition("\t")
        if not tab or not path:
            raise StagingError(f"unparseable `git ls-files --stage` record: {record!r}")
        fields = meta.split()
        if len(fields) != 3:
            raise StagingError(f"unparseable `git ls-files --stage` record: {record!r}")
        mode, _object, stage = fields
        # Stage 0 is a normally-merged entry. A non-zero stage means an
        # unresolved conflict, where one path appears two or three times with
        # different content — there is no single answer to stage, so refuse.
        if stage != "0":
            raise StagingError(f"{path} is at merge stage {stage} — resolve the conflict before staging")
        entries.append((mode, path))
    return entries


def stage_tree(repo_root: Path, tree: str, dest: Path) -> int:
    """Copy every index entry under `tree` into `dest`, mapping
    `<tree>/<rel>` -> `<dest>/<rel>`. Returns the number of files copied.

    Refuses on an empty tree: a source tree that contributes nothing is either a
    typo'd argument or a tree that lost its contents, and silently staging
    nothing is how a shortened build packages, deploys and activates cleanly at
    every step — the failure CLAUDE.md names for `activate`'s postcheck."""
    entries = index_entries(repo_root, tree)
    if not entries:
        raise StagingError(f"{tree!r} has no tracked files — refusing to stage an empty source tree")

    prefix = f"{tree}/"
    for mode, path in entries:
        if mode not in FILE_MODES:
            raise StagingError(
                f"{path} has index mode {mode}, which is not a regular file "
                f"(expected one of {', '.join(sorted(FILE_MODES))})"
            )
        if not path.startswith(prefix):
            raise StagingError(f"git ls-files returned {path!r}, which is not under {tree!r}")

        src = repo_root / path
        # `is_symlink` first: `is_file()` FOLLOWS the link, so a symlink whose
        # target is a regular file passes it. The index said this is a regular
        # file; if the disk disagrees, the disk is what would get copied.
        if src.is_symlink() or not src.is_file():
            raise StagingError(f"{path} is in the index but is not a regular file on disk")

        target = dest / path[len(prefix) :]
        target.parent.mkdir(parents=True, exist_ok=True)
        # copyfile + explicit chmod, NOT copy2: copy2 propagates the WORKING
        # TREE's mode, and the mode has to come from the index (see the module
        # docstring). An existing target is truncated rather than merged — that
        # cannot arise in the `stage-plugin` recipe, which `rm -rf`s first.
        shutil.copyfile(src, target)
        os.chmod(target, FILE_MODES[mode])

    return len(entries)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Stage tracked source trees into a destination directory, reading the git index.",
    )
    parser.add_argument("--dest", required=True, help="destination directory (created if absent)")
    parser.add_argument("trees", nargs="+", help="source trees, relative to the repo root")
    args = parser.parse_args(argv)

    dest = Path(args.dest)
    if not dest.is_absolute():
        dest = REPO_ROOT / dest
    dest.mkdir(parents=True, exist_ok=True)

    counts: list[str] = []
    try:
        for tree in args.trees:
            copied = stage_tree(REPO_ROOT, tree, dest)
            counts.append(f"{tree} ({copied} tracked files)")
    except StagingError as exc:
        print(f"stage_from_index: REFUSING — {exc}", file=sys.stderr)
        return 1

    print(f"staged: {dest.name}/ <- {' + '.join(counts)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
