#!/usr/bin/env python3
"""test-activate-sandbox — end-to-end test for scripts/activate_verify.py and
the `just activate` command sequence, driven against a DISPOSABLE sandbox
marketplace registered with the real `claude` CLI (#3322).

⛔ NOT wired into `just ci` / `ci-plugin`. Every other member of that recipe
is hermetic; this one registers a real marketplace and installs a real
plugin via `claude plugin marketplace add` / `install` / `uninstall`, which is
unsafe to run unattended alongside a concurrent `just ci` in another worktree.
Run it by hand: `python3 scripts/test-activate-sandbox.py` (or `just
test-activate-sandbox`).

⛔ TWO ABSOLUTE CONSTRAINTS, same as the recipe this tests:
  - NEVER touches the live `mnemra` marketplace or `puck@mnemra`. Two
    complementary checks, not one — `run()` refuses any argument that
    LITERALLY equals a name in FORBIDDEN (checked against every `claude`
    subprocess call this file makes, not a unittest assertion on the
    locally-constructed name that independent review correctly flagged as
    unable to fail by construction), and `marketplace_add()` separately
    requires its path argument to resolve under the system temp directory —
    because a PATH carries no forbidden token in argv even when the
    manifest it points at declares `"name": "mnemra"` (MEASURED,
    independent review: `marketplace add <path-to-this-repo>` would pass
    `run()`'s check and silently re-register the live marketplace). Neither
    check alone is complete; both are required.
  - NEVER bypasses activate_verify.guard_marketplace_root to reach a happy
    path. The guard's REAL happy path — the `mnemra` marketplace resolving to
    ~/work/deploy — cannot be exercised before the #3199 cutover, and this
    test does not pretend otherwise: it exercises the guard's REFUSAL against
    a mismatched root and its PASS against the sandbox's own root, which is
    the same function and the same code path `just activate` runs, just
    pointed at a disposable location instead of ~/work/deploy.

Exercises, for real, against the real `claude` CLI and the real
~/.claude/plugins/*.json + ~/.claude/settings.json:
  - guard: refuses on a mismatched root, passes on a matching one.
  - preflight: reads the sandbox deploy root's manifest + payload.
  - claude plugin marketplace add / install / uninstall / install — the exact
    uninstall-then-install sequence `activate` uses, never `update`.
  - postcheck: cache identity, enabledPlugins, installed-identity — all
    against what that real install/uninstall sequence actually produced, plus
    a positive control (a version that was never installed must FAIL the
    cache check, not silently pass).
  - the suspected dead-end named by independent review: does `claude plugin
    uninstall` exit non-zero against a plugin that was never installed? If it
    does, `just activate`'s "uninstall failed -> exit 1" step would treat the
    operator's natural recovery move (re-running activate after a failed
    install, which leaves nothing installed) as fatal. Settled here, in the
    sandbox, never against the live harness.
  - teardown, verified in EVERY test (not just one) by diffing
    known_marketplaces.json, settings.json and installed_plugins.json against
    baselines captured immediately before that test began.

Does NOT exercise: the `deploy` recipe's unzip path (needs `just package`,
out of scope for this dispatch), or the real `activate` recipe's guard
PASSING against the real `mnemra` marketplace (only possible after the #3199
cutover — see CLAUDE.md's Deploy/release section).
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import activate_verify  # noqa: E402
from harness_bounds import HARNESS_WALL_CLOCK_SECONDS  # noqa: E402

CLAUDE_DIR = Path.home() / ".claude"
KNOWN_MARKETPLACES = CLAUDE_DIR / "plugins" / "known_marketplaces.json"
SETTINGS = CLAUDE_DIR / "settings.json"
INSTALLED_PLUGINS = CLAUDE_DIR / "plugins" / "installed_plugins.json"
CONFIG_FILES = [KNOWN_MARKETPLACES, SETTINGS, INSTALLED_PLUGINS]

FORBIDDEN = {"mnemra", "puck", "puck@mnemra"}


def _hash(path: Path) -> str | None:
    if not path.is_file():
        return None
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _snapshot(paths: list[Path]) -> dict[str, str | None]:
    return {str(p): _hash(p) for p in paths}


def run(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    # Real protection against a NAME reaching the live CLI, not the
    # assertion in setUp that independent review correctly flagged as
    # unable to fail: every `claude` subprocess call this file makes goes
    # through here, so this is checked against whatever actually reaches the
    # CLI — not just the locally constructed name, which a future test
    # author could bypass by passing a different value into a new call
    # site. ⚠ INCOMPLETE ON ITS OWN: this only catches a token that appears
    # LITERALLY in argv. `claude plugin marketplace add <path>` carries no
    # such token even when the manifest AT that path declares `"name":
    # "mnemra"` — see marketplace_add() below for the complementary check.
    for a in args:
        if a in FORBIDDEN:
            raise RuntimeError(
                f"REFUSING: command argument {a!r} is in FORBIDDEN ({args}) — "
                "this test must never touch the live mnemra marketplace or puck plugin."
            )
    proc = subprocess.run(args, capture_output=True, text=True, timeout=HARNESS_WALL_CLOCK_SECONDS)
    if check and proc.returncode != 0:
        raise RuntimeError(f"command failed: {' '.join(args)}\nstdout: {proc.stdout}\nstderr: {proc.stderr}")
    return proc


def marketplace_add(path: Path) -> subprocess.CompletedProcess:
    """The ONLY call site in this file that runs `claude plugin marketplace
    add`. Requires `path` to resolve under the system temp directory — every
    sandbox root this file creates does (via tempfile.mkdtemp with no `dir=`
    override); a real repository checkout never does. MEASURED (independent
    review, F4, 2026-08-16): `marketplace add <path-to-the-real-repo>` would
    pass run()'s FORBIDDEN check cleanly (no forbidden token in argv) and
    silently re-register the LIVE `mnemra` marketplace, since that path's own
    manifest declares `"name": "mnemra"`. This is the complementary check
    run()'s docstring points to — neither check alone is complete."""
    resolved = path.resolve()
    tmp_root = Path(tempfile.gettempdir()).resolve()
    if resolved != tmp_root and tmp_root not in resolved.parents:
        raise RuntimeError(
            f"REFUSING: marketplace add target {resolved} does not resolve under the "
            f"system temp directory ({tmp_root}) — refusing to register a marketplace "
            "from outside a disposable sandbox location."
        )
    return run("claude", "plugin", "marketplace", "add", str(path))


def write_plugin_json(plugin_dir: Path, name: str, version: str) -> None:
    manifest = plugin_dir / ".claude-plugin" / "plugin.json"
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text(
        json.dumps(
            {
                "name": name,
                "version": version,
                "description": "disposable sandbox plugin for #3322's activate test",
            }
        )
    )


def write_marketplace_manifest(root: Path, marketplace: str, plugin: str, source: str) -> None:
    manifest = root / ".claude-plugin" / "marketplace.json"
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text(
        json.dumps(
            {
                "name": marketplace,
                "description": "disposable sandbox marketplace for #3322's activate test",
                "owner": {"name": "test"},
                "plugins": [{"name": plugin, "source": source, "description": "test"}],
            }
        )
    )


class ActivateSandboxTest(unittest.TestCase):
    def setUp(self):
        # Unique per run — cannot collide with the real installed plugin, and re-running
        # this test twice in a row (or concurrently in two worktrees) cannot
        # collide with EACH OTHER either.
        tag = f"{os.getpid()}{int(time.time() * 1000) % 1_000_000}"
        self.marketplace = f"actsbx{tag}"
        self.plugin = f"actplug{tag}"

        self.sandbox_root = Path(tempfile.mkdtemp(prefix="puck-activate-sandbox-"))

        # Baseline captured as close to the first mutation as possible — the
        # window between this line and the first `claude plugin` call below
        # is the only place a concurrent process could contaminate the diff.
        self.baseline = _snapshot(CONFIG_FILES)

        # addCleanup stacks LIFO — registered here in the order they must
        # run in REVERSE: rmtree (registered 1st, runs LAST), then the
        # config-identity assertion (registered 2nd, runs 2nd), then
        # marketplace teardown (registered 3rd, runs FIRST). Every test in
        # this class gets the config-identity check now, not just one — an
        # earlier version of this suite asserted it in only one test method,
        # so the other two could leak silently (their cleanup used
        # check=False with nothing verifying the result).
        self.addCleanup(shutil.rmtree, self.sandbox_root, ignore_errors=True)
        self.addCleanup(self._assert_config_unchanged)
        self.addCleanup(self._teardown_marketplace)

    def _teardown_marketplace(self):
        # Best-effort and idempotent: either call may have nothing to do
        # (e.g. install never ran), which is fine — check=False throughout.
        run("claude", "plugin", "uninstall", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y", check=False)
        run("claude", "plugin", "marketplace", "remove", self.marketplace, "--scope", "user", check=False)

    def _assert_config_unchanged(self):
        after = _snapshot(CONFIG_FILES)
        if after != self.baseline:
            changed = {k: (self.baseline[k], after[k]) for k in self.baseline if self.baseline[k] != after.get(k)}
            self.fail(
                "config files changed across teardown — TRIAGE before concluding this test "
                "leaked: a concurrent claude session or another probe can write these same "
                f"files during the test window. Changed keys: {changed}"
            )

    def test_guard_refuses_and_passes(self):
        write_marketplace_manifest(self.sandbox_root, self.marketplace, self.plugin, "./plugin-v1/plugin")
        write_plugin_json(self.sandbox_root / "plugin-v1" / "plugin", self.plugin, "1.0.0")

        marketplace_add(self.sandbox_root)

        # NEGATIVE: guard refuses when the caller expects a DIFFERENT root —
        # the exact case that matters pre-cutover, where mnemra still
        # resolves to the working repo, not ~/work/deploy.
        wrong_root = Path(tempfile.mkdtemp(prefix="puck-activate-sandbox-wrong-"))
        self.addCleanup(shutil.rmtree, wrong_root, ignore_errors=True)
        with self.assertRaises(activate_verify.GuardRefused):
            activate_verify.guard_marketplace_root(self.marketplace, wrong_root)

        # POSITIVE: guard passes against the root that was actually
        # registered — same function, same code path `just activate` runs.
        resolved = activate_verify.guard_marketplace_root(self.marketplace, self.sandbox_root)
        self.assertEqual(resolved, self.sandbox_root.resolve())

    def test_preflight_uninstall_install_postcheck(self):
        write_marketplace_manifest(self.sandbox_root, self.marketplace, self.plugin, "./plugin-v1/plugin")
        plugin_dir_v1 = self.sandbox_root / "plugin-v1" / "plugin"
        write_plugin_json(plugin_dir_v1, self.plugin, "1.0.0")

        marketplace_add(self.sandbox_root)

        # preflight — read-only, no install yet.
        resolved_plugin_dir = activate_verify.verify_manifest_and_payload(self.sandbox_root, self.plugin)
        self.assertEqual(resolved_plugin_dir, plugin_dir_v1.resolve())
        version = activate_verify.payload_version(resolved_plugin_dir)
        self.assertEqual(version, "1.0.0")

        # First-ever install (activate's precondition is "already installed",
        # but install-from-nothing must also work — this is what the very
        # first activate on a machine looks like).
        run("claude", "plugin", "install", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y")

        # The exact sequence `activate` runs: uninstall THEN install, never
        # `update` — MEASURED content-blind / no-op-on-already-installed,
        # per activate_verify.py's own header.
        run("claude", "plugin", "uninstall", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y")
        run("claude", "plugin", "install", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y")

        # postcheck — the same falsifiable checks `activate` runs.
        activate_verify.verify_cache_matches_payload(self.marketplace, self.plugin, version, resolved_plugin_dir)
        activate_verify.verify_enabled(f"{self.plugin}@{self.marketplace}")
        install_path = activate_verify.verify_installed_identity(f"{self.plugin}@{self.marketplace}", version)
        self.assertTrue(install_path.endswith(f"/{version}"))

        # POSITIVE CONTROL on the cache check: a version that was NEVER
        # installed must FAIL, not silently pass — an absence only licenses
        # a conclusion once the same instrument returns a known non-zero.
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_cache_matches_payload(self.marketplace, self.plugin, "9.9.9", resolved_plugin_dir)

        # F3 (independent review): `activate` consumes the cache directory
        # from POSTCHECK'S OWN CLI OUTPUT rather than recomputing it in bash
        # — exercises the actual `postcheck` SUBCOMMAND (not just the
        # underlying Python functions called directly above), the same
        # invocation `just activate` makes.
        cli = subprocess.run(
            [
                sys.executable,
                "scripts/activate_verify.py",
                "postcheck",
                "--marketplace",
                self.marketplace,
                "--plugin",
                self.plugin,
                "--version",
                version,
                "--plugin-dir",
                str(resolved_plugin_dir),
                "--scope",
                "user",
            ],
            capture_output=True,
            text=True,
            timeout=HARNESS_WALL_CLOCK_SECONDS,
        )
        self.assertEqual(cli.returncode, 0, cli.stderr)
        expected_cache_dir = activate_verify.cache_dir_for(self.marketplace, self.plugin, version)
        self.assertIn(f"cache_dir={expected_cache_dir}", cli.stdout)

    def test_explicit_teardown_sequence_succeeds(self):
        # Drives the EXACT uninstall + marketplace-remove sequence
        # `_teardown_marketplace` runs, but with check=True (rather than
        # check=False) so a failure in either call is caught HERE, at the
        # point that exercises it deliberately, rather than only ever
        # surfacing through the best-effort cleanup path. Config-identity is
        # asserted for every test via _assert_config_unchanged now, not just
        # here — see setUp's comment.
        write_marketplace_manifest(self.sandbox_root, self.marketplace, self.plugin, "./plugin-v1/plugin")
        write_plugin_json(self.sandbox_root / "plugin-v1" / "plugin", self.plugin, "1.0.0")
        marketplace_add(self.sandbox_root)
        run("claude", "plugin", "install", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y")

        run("claude", "plugin", "uninstall", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y")
        run("claude", "plugin", "marketplace", "remove", self.marketplace, "--scope", "user")

    def test_uninstall_when_never_installed(self):
        # SETTLES the suspected dead-end independent review named but
        # declined to test against the live harness (correctly — the only
        # test mutates real state). `just activate`'s uninstall step treats
        # a non-zero exit as FATAL; if uninstall-when-not-installed is
        # non-zero, re-running `just activate` after a failed install (the
        # operator's natural recovery move, since a failed install leaves
        # nothing installed) would dead-end at the first step. MEASURED here
        # against a plugin this test never installs at all.
        write_marketplace_manifest(self.sandbox_root, self.marketplace, self.plugin, "./plugin-v1/plugin")
        write_plugin_json(self.sandbox_root / "plugin-v1" / "plugin", self.plugin, "1.0.0")
        marketplace_add(self.sandbox_root)

        result = run(
            "claude", "plugin", "uninstall", f"{self.plugin}@{self.marketplace}", "-s", "user", "-y", check=False
        )
        print(
            f"MEASURED: uninstall-when-never-installed exit={result.returncode} "
            f"stdout={result.stdout.strip()!r} stderr={result.stderr.strip()!r}",
            file=sys.stderr,
        )
        # Pinned to the measured value so a future CLI change that flips
        # this is caught here rather than silently reopening the dead-end
        # question. If this assertion ever fails, READ THE PRINTED MEASURED
        # LINE ABOVE before "fixing" it — the failure IS the finding.
        self.assertEqual(result.returncode, 1)


if __name__ == "__main__":
    unittest.main()
