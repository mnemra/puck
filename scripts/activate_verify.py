#!/usr/bin/env python3
"""activate_verify — the guard and post-install checks for `just activate`
(#3322), factored out so the recipe and both a hermetic test and a sandbox
end-to-end test can call the identical logic. `guard_marketplace_root`,
`verify_manifest_and_payload`, `verify_enabled` and `verify_installed_identity`
all take injectable path parameters (default to the real `~/.claude/...`
locations) precisely so they can be pointed at a throwaway directory in a
test — see `scripts/test-activate-verify.py`. `verify_cache_matches_payload`
follows the same shape (`cache_root` is injectable) for the same reason.

MEASURED 2026-08-16 (probe on #3322, folded into this script):
- `installLocation` in known_marketplaces.json is what the CLI actually
  resolves a marketplace from. `source.path` in that same file, and
  `settings.json`, both lose the resolution race and nothing reconciles a
  divergence — guarding on either would pass while the CLI resolves
  somewhere else. Only installLocation is read here.
- `claude plugin update` is content-blind (re-points at an existing cache
  version dir without re-reading the payload) and `claude plugin install`
  over an already-installed plugin no-ops (prints "already installed", exits
  0, stale bytes). Only uninstall-then-install refreshes bytes; this module
  does not attempt to justify the CLI choice, only to verify its result.
- `enabledPlugins` survives an uninstall+install round trip in every case
  measured, including from a deliberately disabled starting state. The
  verify_enabled check runs regardless — fail-closed must not depend on a
  measurement staying true.

§5 (independent review, 2026-08-16): the manifest `source` field is resolved
through the SHARED `marketplace_source.resolve_source`, the same function
`deploy_prune.py` uses. Before this shared function existed, this module
resolved `source` with a bare `.resolve()` — no shape check, no containment
check — while deploy_prune's own regex correctly refused the identical
malformed string. MEASURED: source="../projects/puck-plugin/plugin" was
REFUSED by deploy_prune and ACCEPTED (resolving OUTSIDE the deploy root) by
this module, with `guard_marketplace_root` still reporting success — the
"activate FROM THE REPO" false-green the guard exists to prevent, reached
through the manifest instead of the registration.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from marketplace_source import InvalidSource, resolve_source

CLAUDE_DIR = Path.home() / ".claude"
KNOWN_MARKETPLACES = CLAUDE_DIR / "plugins" / "known_marketplaces.json"
SETTINGS = CLAUDE_DIR / "settings.json"
INSTALLED_PLUGINS = CLAUDE_DIR / "plugins" / "installed_plugins.json"
CACHE_ROOT = CLAUDE_DIR / "plugins" / "cache"

MANIFEST_REL = Path(".claude-plugin/marketplace.json")
PLUGIN_JSON_REL = Path(".claude-plugin/plugin.json")


class GuardRefused(Exception):
    """The marketplace does not resolve where the caller expects it to."""


class VerifyFailed(Exception):
    """A post-install check did not hold."""


def _read_json(path: Path, error_cls: type[Exception]):
    """Shared JSON read for every check below — surfaces a malformed file in
    this module's own REFUSING/FAILED voice instead of letting
    json.JSONDecodeError escape as a bare traceback (§8)."""
    try:
        return json.loads(path.read_text())
    except json.JSONDecodeError as e:
        raise error_cls(f"{path} is not valid JSON: {e}") from None


# ─── guard ────────────────────────────────────────────────────────────────


def resolve_marketplace_root(marketplace: str, known_marketplaces_path: Path = KNOWN_MARKETPLACES) -> Path:
    if not known_marketplaces_path.is_file():
        raise GuardRefused(f"{known_marketplaces_path} does not exist — no marketplaces registered")
    data = _read_json(known_marketplaces_path, GuardRefused)
    entry = data.get(marketplace)
    if entry is None:
        raise GuardRefused(f"marketplace {marketplace!r} is not registered in {known_marketplaces_path}")
    install_location = entry.get("installLocation")
    if not install_location:
        raise GuardRefused(f"marketplace {marketplace!r} has no installLocation in {known_marketplaces_path}")
    return Path(install_location).resolve()


def guard_marketplace_root(
    marketplace: str, expected_root: Path, known_marketplaces_path: Path = KNOWN_MARKETPLACES
) -> Path:
    """Refuse unless `marketplace` resolves to `expected_root`. Returns the
    resolved path on success."""
    resolved = resolve_marketplace_root(marketplace, known_marketplaces_path)
    expected = expected_root.resolve()
    if resolved != expected:
        raise GuardRefused(
            f"marketplace {marketplace!r} resolves to {resolved}, expected {expected}. "
            "Refusing — activating here would install from the wrong place."
        )
    return resolved


# ─── preflight (before anything is uninstalled) ─────────────────────────────


def verify_manifest_and_payload(deploy_root: Path, plugin: str) -> Path:
    """Validate the deploy root's manifest pointer names a real, intact
    payload. Called BEFORE any uninstall — components are read at session
    start, so a failed install after an uninstall leaves every new session
    without the plugin until a human notices, and this is what keeps that
    class of failure from originating in a broken deploy root. Returns the
    resolved plugin directory.

    The `source` field is resolved through the SHARED, containment-checking
    `resolve_source` (§5) — never a bare `.resolve()` — so this function
    cannot be tricked into naming a directory outside `deploy_root`."""
    manifest_path = deploy_root / MANIFEST_REL
    if not manifest_path.is_file():
        raise VerifyFailed(f"{manifest_path} missing")
    data = _read_json(manifest_path, VerifyFailed)
    source = None
    for entry in data.get("plugins", []):
        if entry.get("name") == plugin:
            source = entry.get("source")
    if not source:
        raise VerifyFailed(f"{manifest_path} has no {plugin!r} entry")
    try:
        plugin_dir = resolve_source(deploy_root, source)
    except InvalidSource as e:
        raise VerifyFailed(str(e)) from None
    plugin_json = plugin_dir / PLUGIN_JSON_REL
    if not plugin_json.is_file():
        raise VerifyFailed(f"{plugin_json} missing — pointer names a directory with no payload")
    return plugin_dir


def payload_version(plugin_dir: Path) -> str:
    plugin_json = plugin_dir / PLUGIN_JSON_REL
    data = _read_json(plugin_json, VerifyFailed)
    version = data.get("version")
    if not version:
        raise VerifyFailed(f"{plugin_json} has no 'version'")
    return version


# ─── postcheck (after uninstall+install) ────────────────────────────────────


def _walk_files(root: Path) -> set[str]:
    return {str(p.relative_to(root)) for p in root.rglob("*") if p.is_file()}


def cache_dir_for(marketplace: str, plugin: str, version: str, cache_root: Path = CACHE_ROOT) -> Path:
    """The ONE place this path is computed (F3, independent review,
    2026-08-16): `just activate`'s rules step used to build this same path a
    second time in bash, independently of this module — same shape as §5's
    two-validators-disagree defect, one layer up. `postcheck`'s CLI prints
    the result of THIS function so the shell can consume it instead of
    recomputing it."""
    return cache_root / marketplace / plugin / version


def verify_cache_matches_payload(
    marketplace: str, plugin: str, version: str, plugin_dir: Path, cache_root: Path = CACHE_ROOT
) -> None:
    """Falsifiable identity check: the cache tree the CLI says is installed
    must be byte-identical to the payload just activated, INCLUDING mode —
    a bytes-only comparison cannot see a lost executable bit on
    `bin/puck` / `bin/brain`, which is what actually makes the
    PATH-contributed binaries work (§10). Catches both `update`'s
    content-blindness and `install`'s no-op-over-already-installed — an
    activate that installed nothing, installed stale bytes, or installed
    with the wrong permissions cannot pass this."""
    cache_dir = cache_dir_for(marketplace, plugin, version, cache_root)
    if not cache_dir.is_dir():
        raise VerifyFailed(f"{cache_dir} does not exist — install did not land")
    cache_files = _walk_files(cache_dir)
    payload_files = _walk_files(plugin_dir)
    if cache_files != payload_files:
        missing = sorted(payload_files - cache_files)
        extra = sorted(cache_files - payload_files)
        detail = []
        if missing:
            detail.append(f"missing from cache: {missing}")
        if extra:
            detail.append(f"unexpected in cache: {extra}")
        raise VerifyFailed(f"{cache_dir} file set does not match {plugin_dir} — " + "; ".join(detail))
    for rel in payload_files:
        cache_path, payload_path = cache_dir / rel, plugin_dir / rel
        if cache_path.read_bytes() != payload_path.read_bytes():
            raise VerifyFailed(f"{cache_path} differs in content from {payload_path} — install did not refresh bytes")
        cache_mode = cache_path.stat().st_mode & 0o777
        payload_mode = payload_path.stat().st_mode & 0o777
        if cache_mode != payload_mode:
            raise VerifyFailed(
                f"{cache_path} has mode {oct(cache_mode)}, {payload_path} has mode {oct(payload_mode)} — "
                "install did not preserve permissions (e.g. a lost executable bit)"
            )


def verify_enabled(plugin_key: str, settings_path: Path = SETTINGS) -> None:
    if not settings_path.is_file():
        raise VerifyFailed(f"{settings_path} missing")
    data = _read_json(settings_path, VerifyFailed)
    enabled = data.get("enabledPlugins", {})
    value = enabled.get(plugin_key)
    if value is not True:
        raise VerifyFailed(
            f"enabledPlugins[{plugin_key!r}] is {value!r} in {settings_path}, not true — "
            "the round trip left it disabled or dropped the key entirely"
        )


def verify_installed_identity(
    plugin_key: str, version: str, scope: str = "user", installed_plugins_path: Path = INSTALLED_PLUGINS
) -> str:
    """Read the installPath the system itself recorded for `scope` and
    confirm it names the version just deployed — checks what the system
    thinks is installed, not a path this script computed on its own.
    Returns the installPath."""
    if not installed_plugins_path.is_file():
        raise VerifyFailed(f"{installed_plugins_path} missing")
    data = _read_json(installed_plugins_path, VerifyFailed)
    entries = data.get("plugins", {}).get(plugin_key, [])
    entry = next((e for e in entries if e.get("scope") == scope), None)
    if entry is None:
        raise VerifyFailed(f"{plugin_key!r} has no scope={scope!r} entry in {installed_plugins_path}")
    if entry.get("version") != version:
        raise VerifyFailed(f"recorded version {entry.get('version')!r} != deployed {version!r}")
    install_path = entry.get("installPath", "")
    if not install_path.endswith(f"/{version}"):
        raise VerifyFailed(f"installPath {install_path!r} does not name version {version!r}")
    return install_path


# ─── CLI ─────────────────────────────────────────────────────────────────


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)

    guard_p = sub.add_parser("guard", help="refuse unless marketplace resolves to expected-root")
    guard_p.add_argument("--marketplace", required=True)
    guard_p.add_argument("--expected-root", required=True, type=Path)

    pre_p = sub.add_parser("preflight", help="validate the manifest+payload before uninstalling anything")
    pre_p.add_argument("--deploy-root", required=True, type=Path)
    pre_p.add_argument("--plugin", required=True)
    pre_p.add_argument("--field", required=True, choices=["version", "plugin-dir"])

    post_p = sub.add_parser("postcheck", help="cache identity + enabled + installed-identity, all-or-nothing")
    post_p.add_argument("--marketplace", required=True)
    post_p.add_argument("--plugin", required=True)
    post_p.add_argument("--version", required=True)
    post_p.add_argument("--plugin-dir", required=True, type=Path)
    post_p.add_argument("--scope", default="user")

    args = parser.parse_args()
    try:
        if args.cmd == "guard":
            resolved = guard_marketplace_root(args.marketplace, args.expected_root)
            print(f"ok: {args.marketplace!r} resolves to {resolved}")
            return 0

        if args.cmd == "preflight":
            plugin_dir = verify_manifest_and_payload(args.deploy_root, args.plugin)
            version = payload_version(plugin_dir)
            print(version if args.field == "version" else str(plugin_dir))
            return 0

        # postcheck — run every check, report every failure, exit 1 on any.
        plugin_key = f"{args.plugin}@{args.marketplace}"
        failures: list[str] = []
        for label, fn in (
            (
                "cache matches payload",
                lambda: verify_cache_matches_payload(args.marketplace, args.plugin, args.version, args.plugin_dir),
            ),
            ("enabled", lambda: verify_enabled(plugin_key)),
            (
                "installed identity",
                lambda: verify_installed_identity(plugin_key, args.version, args.scope),
            ),
        ):
            try:
                fn()
                print(f"ok: {label}")
            except VerifyFailed as e:
                print(f"FAILED: {label}: {e}", file=sys.stderr)
                failures.append(label)
        if failures:
            return 1
        # Printed ONLY on success, and only here — the caller (the
        # `activate` recipe's rules step) consumes THIS line instead of
        # recomputing the cache directory itself (F3). Distinct prefix so
        # it's unambiguous to grep out of the surrounding "ok: ..." lines.
        print(f"cache_dir={cache_dir_for(args.marketplace, args.plugin, args.version)}")
        return 0

    except (GuardRefused, VerifyFailed) as e:
        print(f"REFUSING: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
