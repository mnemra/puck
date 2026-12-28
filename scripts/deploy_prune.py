#!/usr/bin/env python3
"""deploy_prune — pointer-writing for `just deploy` and retention/reclaim
logic for `just deploy-prune`, the versioned payload directories under
~/work/deploy (#3322, split #3538).

Two responsibilities, kept in one module because they share the "resolve
what the manifest currently points at, fail closed on an ambiguous state"
logic:

  1. write_pointer() — patches and writes the root manifest so its `puck`
     entry names a freshly-unpacked directory. Called by `just deploy`.
     UNCONDITIONAL: it always writes, replacing whatever was there before,
     and never reads or validates the OLD manifest — see the #3538 note
     below for why that is now correct rather than a lost safety check.

  2. compute_prune_plan() / apply_prune_plan() — the RECLAIM half, called
     ONLY by the separate `just deploy-prune` recipe, never by `deploy`
     itself. `just deploy` used to prune to exactly {new, previous}
     synchronously with every deploy; #3538 (measured 2026-09-09) found
     that this deletes the binaries out from under any OTHER live Claude
     session whose PATH is still pinned to an older versioned directory —
     silently, because PATH resolution at session start has no way to
     notice a directory disappearing later. Peter's ruling: `deploy` stops
     pruning entirely; a separate, DELIBERATE recipe reclaims disk on a
     retention COUNT (`keep`) instead of a fixed two — an operator runs it
     only when they judge it safe, since nothing here can detect a live
     session (rejected as a fix: a detector that silently returns empty
     would prune everything, failing open).

⛔ #3538 ALSO REMOVES `deploy`'s OLD fail-closed refusal on an
absent/sourceless manifest with existing payload directories on disk. That
refusal existed ONLY to stop the (now-deleted) prune step from guessing
which directory was safe to delete when "first deploy" couldn't be told
apart from "a prior deploy died before writing the manifest". `write_pointer`
never deletes anything — it is purely additive (a new versioned directory,
an overwritten pointer file) — so there is nothing left for that ambiguity
to endanger on the write side. The SAME refusal, for the SAME reason, now
lives entirely in current_dir_name() below, because deletion is the one
thing that still needs it, and deletion now happens only in
compute_prune_plan()/apply_prune_plan().

⛔ `plan["skip_prune"]` (#3322 review: redeploying the version the pointer
already names must not shrink retention) is MOOT under #3538, not silently
dropped — recorded here per puck-preserve-decision-space. `deploy` no
longer prunes at all, so there is no prune step for a redeploy to skip.
Its replacement is the invariant compute_prune_plan() carries instead:
`current` — whatever the manifest names when `deploy-prune` runs — is
ALWAYS in the keep set regardless of retention count or version order,
which subsumes the old skip_prune case (redeploying the current version
is just one more state where "current" is exactly what must never be
pruned) without needing a separate flag for it.

FAIL-CLOSED CASES CARRIED FORWARD FROM THE ORIGINAL #3322 MECHANISM
(scripts/test-deploy-prune.py pins each one, now against
current_dir_name()/compute_prune_plan()): a missing or sourceless manifest
with existing payload directories on disk refuses rather than guessing a
first-deploy state; a malformed manifest or plugin.json refuses with this
module's own message rather than a bare traceback; a source field outside
this mechanism's own './puck-<version>/plugin' shape, or one that resolves
(after symlink following) outside deploy_root, refuses via
marketplace_source.resolve_source; and the CURRENT pointer target is a
retention floor no keep count can prune.

This module is deliberately `claude`-CLI-free and touches nothing outside
the deploy root it is given, so `scripts/test-deploy-prune.py` can exercise
it hermetically against a throwaway directory.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
from pathlib import Path

from marketplace_source import InvalidSource, resolve_source

MANIFEST_REL = Path(".claude-plugin/marketplace.json")
PLUGIN_JSON_REL = Path("plugin/.claude-plugin/plugin.json")
PLUGIN_NAME = "puck"
# "./puck-<version>/plugin" — the only shape this script itself ever writes.
# A manifest carrying anything else was not produced by this mechanism, and
# that is a reason to stop, not to guess. Layered ON TOP of
# marketplace_source.resolve_source's general containment check: that check
# is shared with activate_verify (which must accept any well-formed relative
# source, not just this narrow shape); this regex is deploy_prune's OWN,
# additional requirement for identifying a directory as the current pointer
# target.
SOURCE_RE = re.compile(r"^\./(puck-[^/]+)/plugin$")
# The bare directory-name half of SOURCE_RE's captured group — what a
# "managed" puck-<version> directory is allowed to be called. write_pointer()
# is the ONE place that writes this field, and refuses a new_dir outside
# this shape, so SOURCE_RE can always parse the field back out later.
# apply_prune_plan() deliberately does NOT need this: it never constructs a
# path from anything --plan-json supplies, so an arbitrary string arriving
# via argv has nowhere to reach outside deploy_root in the first place — see
# that function's own docstring.
DIR_NAME_RE = re.compile(r"^puck-[^/]+$")


class PruneRefused(Exception):
    """The keep-set (or the pointer target) cannot be established safely —
    refuse rather than guess."""


def _read_json(path: Path) -> dict:
    try:
        return json.loads(path.read_text())
    except json.JSONDecodeError as e:
        raise PruneRefused(f"{path} is not valid JSON: {e}") from None
    except OSError as e:
        # MEASURED, not hypothetical: a zip missing its root
        # .claude-plugin/marketplace.json makes --manifest-template name a
        # file that was never extracted. Surfaced here in the script's own
        # REFUSING voice rather than a bare traceback.
        raise PruneRefused(f"{path} could not be read: {e}") from None


def _existing_version_dirs(deploy_root: Path) -> list[str]:
    """Directories this mechanism could plausibly have produced: name
    matches `puck-*` AND holds a valid plugin.json. Deliberately narrower
    than a bare glob so a human-parked `puck-notes` directory (no payload
    inside) neither blocks a legitimate first-deploy nor is ever a candidate
    for deletion — see is_valid_version_dir, used by both this function and
    the prune loop in apply_prune_plan."""
    return sorted(p.name for p in deploy_root.glob(f"{PLUGIN_NAME}-*") if is_valid_version_dir(deploy_root, p.name))


def is_valid_version_dir(deploy_root: Path, name: str) -> bool:
    """True if `deploy_root/name` is a puck-<version> directory holding a
    valid plugin.json — the shape this mechanism itself produces."""
    return (deploy_root / name / PLUGIN_JSON_REL).is_file()


def validate_version_dir(deploy_root: Path, name: str) -> None:
    if not is_valid_version_dir(deploy_root, name):
        raise PruneRefused(
            f"pointed-at directory {name!r} is missing {PLUGIN_JSON_REL} "
            f"({deploy_root / name} does not resolve to a valid payload)"
        )


def pointer_dir_name(deploy_root: Path, source: str) -> str:
    """Parse './puck-<version>/plugin' -> 'puck-<version>'. Validates
    containment under deploy_root via the SHARED resolver first (§5 — the
    same check activate_verify applies to the identical field), then this
    module's own narrower "did this mechanism produce it" shape check."""
    try:
        resolve_source(deploy_root, source)
    except InvalidSource as e:
        raise PruneRefused(str(e)) from None
    m = SOURCE_RE.match(source)
    if not m:
        raise PruneRefused(f"unrecognized source shape: {source!r}")
    return m.group(1)


def current_dir_name(deploy_root: Path) -> str | None:
    """Resolve the directory the root manifest's `puck` entry currently
    names. Returns None only for a genuine first-ever state: no manifest
    AND no managed directories exist at all — there is nothing to protect
    and nothing to reclaim.

    Refuses (PruneRefused) rather than guessing when the manifest is absent
    or sourceless WHILE managed directories already exist on disk — carried
    forward from the original #3322 compute_plan, same reasoning: that
    state usually means a deploy died before writing the manifest, or the
    manifest was deleted by hand, and guessing which directory is "current"
    risks calling the wrong one safe to keep."""
    manifest_path = deploy_root / MANIFEST_REL

    if not manifest_path.is_file():
        existing = _existing_version_dirs(deploy_root)
        if existing:
            raise PruneRefused(
                f"{manifest_path} is absent, but {len(existing)} existing managed "
                f"directory(ies) are on disk ({existing}) — refusing to guess which one "
                "is current. A missing manifest with payload directories present usually "
                "means a deploy died between unpacking a payload and writing the "
                "manifest, or the manifest was removed by hand. RECOVER by checking each "
                f"directory's {PLUGIN_JSON_REL} for the intended version, then either "
                f'hand-write {manifest_path} with the puck entry\'s "source" naming it '
                f'(e.g. "./{existing[-1]}/plugin"), or remove the orphaned directory(ies) '
                "and run `just deploy` again."
            )
        return None

    data = _read_json(manifest_path)
    entry = next((e for e in data.get("plugins", []) if e.get("name") == PLUGIN_NAME), None)
    if entry is None:
        raise PruneRefused(f"{manifest_path} has no {PLUGIN_NAME!r} plugin entry")

    source = entry.get("source")
    if source is None:
        existing = _existing_version_dirs(deploy_root)
        if existing:
            raise PruneRefused(
                f"{manifest_path}'s {PLUGIN_NAME!r} entry has no 'source' field, and "
                f"{len(existing)} existing managed directory(ies) are on disk "
                f"({existing}) — refusing to guess which one is current. RECOVER by "
                f'checking each directory\'s {PLUGIN_JSON_REL} for the intended version, '
                f'then add "source": "./{existing[-1]}/plugin" (naming the correct one) '
                f"to the puck entry in {manifest_path}, or remove the orphaned "
                "directory(ies) and run `just deploy` again."
            )
        return None

    current = pointer_dir_name(deploy_root, source)
    validate_version_dir(deploy_root, current)
    return current


def _version_key(dir_name: str) -> tuple[float, ...]:
    """Sort key for `puck-<version>` directory names — ascending, so the
    largest key is newest under a plain sort. Best-effort: a non-numeric
    component sorts NEWER than every well-formed version (`float("inf")`,
    never raises) rather than older, so one odd directory can't crash a
    reclaim run AND isn't preferentially deleted by ranking as "oldest".

    ⛔ F3 (Warden review, 2026-09-09) — the previous version sorted an
    unparseable component OLDEST via a `(-1,)` sentinel, on the claim that
    this mechanism never produces one. Both limbs of that claim were false:
    semver permits a pre-release suffix this int-only parser cannot handle
    (`puck-0.8.0-rc1` -> ValueError), and `DIR_NAME_RE` constrains only the
    absence of `/`, nothing numeric — PROBED to accept `puck-*`, `puck-..`,
    and a name carrying a trailing newline. A directory freshly deployed
    with an odd version string is exactly the one most likely to have a
    live session pinned to it (it's the newest non-current thing on disk),
    so ranking it "oldest" made it the FIRST thing a tight `keep` count
    deletes — the opposite of what a fail-closed deletion decision should
    do with something it can't fully parse. `current` still overrides this
    entirely when the odd-versioned directory happens to be current, same
    as any other directory — this sort key only decides ranking among
    directories that are NOT current."""
    version = dir_name[len(f"{PLUGIN_NAME}-") :]
    parts: list[int] = []
    for p in version.split("."):
        try:
            parts.append(int(p))
        except ValueError:
            return (float("inf"),)
    return tuple(parts)


def compute_prune_plan(deploy_root: Path, keep: int) -> dict:
    """Read-only — mutates nothing. Returns {"current": str|None, "keep":
    [str, ...], "delete": [str, ...]}. Raises PruneRefused rather than
    returning a guessed answer.

    ⚠ `delete` is INFORMATIONAL ONLY — a preview of what this plan implies,
    for a caller that wants to show or log it (a future --dry-run, or this
    module's own tests). `apply_prune_plan` deliberately does NOT read it:
    it re-derives the same set itself from a live directory listing rather
    than trusting a field that crossed the `--plan-json` (argv) boundary —
    see that function's docstring for why. The two computations agree by
    construction (both are "existing minus keep"), but nothing enforces
    that agreement mechanically; if this function's `keep` logic ever
    changes without a matching change to `apply_prune_plan`'s re-derivation,
    `delete` would silently stop describing what actually happens on apply.

    `keep` is a retention COUNT: the `keep` most-recently-versioned managed
    directories are retained, ranked by `_version_key` — this is new under
    #3538, replacing the old fixed-at-two {new, previous} scheme now that
    "deploy places and points; a separate recipe reclaims" means there is no
    single "new" directory in flight to anchor a keep-set on.

    `current` — whatever the manifest pointer names RIGHT NOW — is UNIONED
    into the keep set unconditionally, regardless of where it falls in
    version order. This is a RETENTION FLOOR, not a persistent guarantee:
    it protects whatever `deploy-prune` finds current AT THE MOMENT IT
    RUNS, for exactly as long as nothing moves the pointer again.

    ⛔ F5 (Warden review, 2026-09-09; Peter's ruling on the underlying
    question, same date, confirms retention here is COUNT-ONLY) — an
    earlier version of this docstring claimed the union "survives a
    roll-back-then-newer-deploy sequence without deleting the just-proven
    rollback target". That claim is FALSE and has been corrected: `deploy`
    moves the pointer UNCONDITIONALLY on every call (`write_pointer` has no
    memory of a prior rollback), so once a genuinely NEWER version is
    deployed after a rollback, the rolled-back-to version stops being
    `current` and is retained ONLY if `keep` is large enough to still cover
    it by version rank — MEASURED: with the rolled-back-to version no
    longer current, `keep=1` and `keep=2` both delete it on that exact
    sequence. The union protects the live pointer target; it does not
    reach back through a subsequent deploy to protect a version that used
    to be current. `count` (the `keep` argument) is the only lever for
    that — the released zips under `~/work/releases/` (`just package`'s
    output, never pruned) remain the actual rollback mechanism regardless
    of what `deploy-prune`'s retention count happens to be at the time.

    Retention can therefore exceed `keep` by one, when `current` itself
    falls outside the `keep` newest; that is intentional, the same
    "floor, not ceiling" precedent the original
    mechanism's "keeps two" note carried.
    """
    if keep < 1:
        raise PruneRefused(f"keep must be >= 1, got {keep}")

    current = current_dir_name(deploy_root)
    existing = _existing_version_dirs(deploy_root)
    if current is None:
        # No manifest, no managed directories: nothing has ever been
        # deployed here (or everything was already reclaimed). Nothing to
        # do — existing is empty by construction in this branch.
        return {"current": None, "keep": sorted(existing), "delete": []}

    newest_first = sorted(existing, key=_version_key, reverse=True)
    retained = set(newest_first[:keep]) | {current}
    to_delete = sorted(d for d in existing if d not in retained)
    return {"current": current, "keep": sorted(retained), "delete": to_delete}


def apply_prune_plan(deploy_root: Path, plan: dict) -> list[str]:
    """Mutating. Returns the sorted list of directory names actually
    deleted.

    ⛔ F1/F2 (Warden review, 2026-09-09) — MEASURED, not hypothetical:
    `prune-apply --plan-json '{}'` against a populated root deleted every
    managed directory including the live pointer target, exit 0, no
    refusal. The prior version trusted `plan['current']` and
    `plan['keep']`, both sourced from --plan-json — argv, not this
    process's own computation — and both fields fail open when absent: a
    missing `current` short-circuited the guard entirely, and a missing or
    empty `keep` was silently read as "nothing to protect" instead of
    "cannot establish what to protect". A plan can also simply go STALE —
    the justfile recipe spawns several processes between `prune-plan` and
    `prune-apply` with no mutual exclusion against a concurrent `deploy` —
    and a stale plan whose OWN `current` still (trivially) satisfies its
    OWN `keep` passed the old guard even after a concurrent deploy moved
    the pointer out from under it.

    The fix trusts NEITHER field from `plan` for the "what is live right
    now" question — it re-reads `current_dir_name(deploy_root)` fresh,
    every call, and refuses if what's ACTUALLY current is absent from
    `keep`. A plan whose `keep` is missing, non-list, or contains a
    non-string refuses outright (the `{}` and malformed-JSON-array cases).
    An EMPTY `keep` against a deploy root that currently has nothing
    deployed (`current_dir_name` returns None) is not penalized: there is
    nothing on disk for an empty `keep` to endanger, and the deletion loop
    below finds nothing to delete regardless of what `keep` claims — this
    is what keeps a genuinely first-ever/fully-reclaimed root a harmless
    no-op rather than a spurious refusal.

    Deliberately does NOT read plan['delete'] as a set of paths to act on
    either — same reasoning, a stale or hand-edited plan naming something
    like "../../etc" must never reach a filesystem-mutating call. Instead,
    same shape as the original #3322 apply_plan: RE-ENUMERATE managed
    directories from a live `deploy_root.glob(...)` (real, on-disk names
    only — a glob result can never contain a '..' component or leave
    deploy_root) and delete whichever of THOSE are not in `keep`. `keep` is
    consumed only as a membership test against these real names, never used
    to construct a path itself.

    ⚠ F8 (Warden review, 2026-09-09): `shutil.rmtree` itself refuses to
    operate on a path that is a symlink (a `puck-*` symlink is reachable —
    `is_valid_version_dir` follows it to find a real plugin.json at the
    target, same as the read side's containment check exists to catch).
    Left unguarded, that raises a bare OSError mid-loop, which under the
    justfile recipe's `set -euo pipefail` kills the whole run before
    `deleted` is ever returned or echoed — any directories already removed
    in earlier loop iterations vanish with no operator-visible record of
    which ones. Caught below and re-raised in this module's own REFUSING
    voice, naming exactly what was already deleted before the failure.
    """
    if not isinstance(plan, dict):
        raise PruneRefused(f"--plan-json must be a JSON object, got {type(plan).__name__}")
    keep = plan.get("keep")
    if not isinstance(keep, list) or not all(isinstance(k, str) for k in keep):
        raise PruneRefused(f"plan['keep'] must be a list of strings, got {keep!r}")
    keep = set(keep)

    # ALWAYS re-derived from disk, never plan['current'] — a plan computed
    # before a concurrent `deploy` moved the pointer would otherwise carry a
    # now-stale 'current' that still (trivially) satisfies its own 'keep'.
    live_current = current_dir_name(deploy_root)
    if live_current is not None and live_current not in keep:
        raise PruneRefused(
            f"refusing to apply a plan whose keep-set {sorted(keep)} excludes the CURRENT "
            f"pointer target ({live_current!r}) — plan is stale or foreign"
        )

    deleted = []
    for child in sorted(deploy_root.glob(f"{PLUGIN_NAME}-*")):
        if child.name in keep:
            continue
        if not child.is_dir() or not is_valid_version_dir(deploy_root, child.name):
            continue  # not a directory this mechanism manages — e.g. a human-parked puck-notes
        try:
            shutil.rmtree(child)
        except OSError as e:
            raise PruneRefused(
                f"failed to delete {child.name!r}: {e}. "
                f"{len(deleted)} director(ies) already deleted before this failure: {deleted or '(none)'}"
            ) from None
        deleted.append(child.name)
    return deleted


def write_pointer(deploy_root: Path, new_dir: str, manifest_template: dict) -> None:
    """Patch manifest_template's `puck` entry to point at new_dir and write
    it as the root manifest — UNCONDITIONALLY, replacing whatever was there
    before. Used by `just deploy`, which (#3538) no longer computes or
    needs a keep-set at all: deploy PLACES a new payload and POINTS the
    pointer at it; deciding what else is safe to delete belongs entirely to
    the separate `just deploy-prune` recipe.

    Refuses if new_dir doesn't match DIR_NAME_RE — this is the ONE place
    that writes the manifest's `source` field, so keeping its shape honest
    here is what keeps compute_prune_plan's SOURCE_RE parse (and
    apply_prune_plan's deletion guard) from ever being handed a directory
    name they can't make sense of later."""
    if not DIR_NAME_RE.match(new_dir):
        raise PruneRefused(f"refusing to point at {new_dir!r} — not a puck-<version> directory name")

    manifest = json.loads(json.dumps(manifest_template))  # deep copy
    patched = False
    for entry in manifest.get("plugins", []):
        if entry.get("name") == PLUGIN_NAME:
            entry["source"] = f"./{new_dir}/plugin"
            patched = True
    if not patched:
        raise PruneRefused(f"manifest template has no '{PLUGIN_NAME}' plugin entry to patch")

    manifest_path = deploy_root / MANIFEST_REL
    manifest_path.parent.mkdir(parents=True, exist_ok=True)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)

    wp = sub.add_parser("write-pointer", help="patch and write the root manifest to point at new-dir (mutating, unconditional)")
    wp.add_argument("--deploy-root", required=True, type=Path)
    wp.add_argument("--new-dir", required=True)
    wp.add_argument(
        "--manifest-template",
        required=True,
        type=Path,
        help="marketplace.json to use as the root manifest, with the puck entry's source patched to new-dir",
    )

    plan_p = sub.add_parser("prune-plan", help="compute the retention keep-set (read-only)")
    plan_p.add_argument("--deploy-root", required=True, type=Path)
    plan_p.add_argument("--keep", required=True, type=int)

    apply_p = sub.add_parser("prune-apply", help="delete everything named in a previously computed prune-plan (mutating)")
    apply_p.add_argument("--deploy-root", required=True, type=Path)
    apply_p.add_argument("--plan-json", required=True, help="the JSON printed by `prune-plan`")

    args = parser.parse_args()
    try:
        if args.cmd == "write-pointer":
            template = _read_json(args.manifest_template)
            write_pointer(args.deploy_root, args.new_dir, template)
            print(json.dumps({"wrote": str(args.deploy_root / MANIFEST_REL)}))
        elif args.cmd == "prune-plan":
            plan = compute_prune_plan(args.deploy_root, args.keep)
            print(json.dumps(plan))
        else:
            try:
                plan = json.loads(args.plan_json)
            except json.JSONDecodeError as e:
                raise PruneRefused(f"--plan-json is not valid JSON: {e}") from None
            deleted = apply_prune_plan(args.deploy_root, plan)
            print(json.dumps({"deleted": deleted}))
        return 0
    except PruneRefused as e:
        print(f"REFUSING: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
