#!/usr/bin/env python3
"""marketplace_source — shared parse-and-validate for a marketplace
manifest's plugin `source` field (#3322 review finding #5).

Both `deploy_prune.py` and `activate_verify.py` resolve this field against a
deploy root. Before this module existed they used two DIFFERENT validators
that disagreed: MEASURED 2026-08-16 (Warden's review) —
source="../projects/puck-plugin/plugin" was REFUSED by deploy_prune's regex
but ACCEPTED, and resolved OUTSIDE the deploy root, by activate_verify's bare
`.resolve()`. A manifest that fails one validator and passes the other
reaches the "activate FROM THE REPO and report success" false-green the
`activate` guard exists to prevent — through the MANIFEST instead of the
REGISTRATION. One function, both callers import it, so there is nothing left
to drift apart a second time.
"""

from __future__ import annotations

from pathlib import Path


class InvalidSource(Exception):
    """The `source` field is not a safe relative path under the deploy root."""


def resolve_source(deploy_root: Path, source: str) -> Path:
    """Validate `source` is a relative path with no upward traversal — the
    official marketplace docs prohibit `..` (verified on #3199) — and
    resolve it against `deploy_root`, refusing if the result escapes
    `deploy_root` even after symlink resolution. Returns the resolved
    absolute path. Raises InvalidSource, never returns a path outside the
    root."""
    if not source:
        raise InvalidSource("source is empty")
    if source.startswith("/"):
        raise InvalidSource(f"source {source!r} is an absolute path, not relative")
    if any(part == ".." for part in Path(source).parts):
        raise InvalidSource(f"source {source!r} contains '..' — upward traversal is not permitted")

    root = deploy_root.resolve()
    resolved = (deploy_root / source).resolve()
    try:
        resolved.relative_to(root)
    except ValueError:
        raise InvalidSource(f"source {source!r} resolves to {resolved}, which escapes deploy root {root}") from None
    return resolved
