#!/usr/bin/env bash
# Wraps TWO `claude plugin validate --strict` calls, carrying NO exceptions:
# any warning or error from either one fails this script loud.
#
#   1. The MARKETPLACE manifest, `$REPO_ROOT/.claude-plugin/marketplace.json`
#      — validated by pointing `claude plugin validate` at $REPO_ROOT itself.
#   2. The PLUGIN manifest, `plugin/.claude-plugin/plugin.json` — validated
#      by pointing it at $PLUGIN_ROOT, as before.
#
# These are two different files with two different schemas (#3701, measured
# 2026-09-27, CC 2.1.283): a marketplace.json with a plugin entry missing
# `source` passes `claude plugin validate plugin --strict` clean, because
# that invocation never reads marketplace.json at all. ⚠ Nothing validated
# THIS FILE directly before this change: `just activate` validates a DERIVED
# copy (the deploy-root pointer under `~/work/deploy`, whose `source` field
# `deploy` always rewrites via `deploy_prune.py`'s `write_pointer` — verified
# 2026-09-28, Warden review — so a missing `source` in THIS file survives
# unnoticed through that rewrite) and WITHOUT `--strict` (justfile's
# `activate` recipe, `claude plugin validate "$target"` — no `--strict` flag).
# A bad `source` was therefore caught nowhere; other schema errors in this
# file were caught only at `activate`, and only if they rose to an ERROR
# (warnings were never surfaced, `--strict` was never in effect there).
# Extended IN PLACE rather than split into a sibling script: both checks need
# the identical self-location logic already below (REPO_ROOT was already
# computed here to derive PLUGIN_ROOT; a second script would duplicate that
# BASH_SOURCE resolution instead of reusing it).
#
# It used to carry exactly one carve-out. `--strict` warns "CLAUDE.md at the
# plugin root is not loaded as project context", and while this script lived
# in the repository it came from, that warning was expected rather than a defect:
# that repo's root WAS its plugin root (no plugin/ staging subdir), so its own
# dev-facing CLAUDE.md necessarily sat inside the plugin.
#
# Absorbed into braincli, none of that holds. The plugin is staged under
# `plugin/`, braincli's CLAUDE.md sits at the repo root OUTSIDE it, and
# `plugin/` carries no CLAUDE.md of its own. The warning can no longer fire for
# a benign reason — if it fires now, a CLAUDE.md has genuinely appeared at the
# plugin root and needs looking at. Keeping the carve-out would have masked
# exactly the defect class this script exists to catch, so it was dropped with
# the layout that justified it. A carve-out outlives its condition unless
# someone deletes it deliberately; this is that deletion.
set -uo pipefail

# Resolve both roots from this script's own location so the check is
# cwd-independent — same self-locating approach scripts/check-frontmatter.py
# uses to find its targets.
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PLUGIN_ROOT="$REPO_ROOT/plugin"

overall=0

# Marketplace manifest first — same ordering `just activate` already uses
# (`claude plugin validate "$target"` before `claude plugin validate
# "$plugin_dir"`), so the two places this repo runs both validations agree on
# which one is "first".
marketplace_out="$(claude plugin validate "$REPO_ROOT" --strict 2>&1)"
marketplace_code=$?
echo "$marketplace_out"
if [ "$marketplace_code" -ne 0 ]; then
    echo "validate-plugin: claude plugin validate reported a problem against $REPO_ROOT (marketplace manifest) — failing" >&2
    overall=1
fi

plugin_out="$(claude plugin validate "$PLUGIN_ROOT" --strict 2>&1)"
plugin_code=$?
echo "$plugin_out"
if [ "$plugin_code" -ne 0 ]; then
    echo "validate-plugin: claude plugin validate reported a problem against $PLUGIN_ROOT — failing" >&2
    overall=1
fi

exit "$overall"
