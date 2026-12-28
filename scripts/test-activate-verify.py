#!/usr/bin/env python3
"""test-activate-verify — hermetic tests for scripts/activate_verify.py
(#3322). No `claude` CLI, no real ~/.claude config — every function under
test takes an injectable path parameter (default to the real location),
which is what makes this hermetic. Independent review (Warden, 2026-08-16)
found ZERO coverage here despite three of five checks already supporting
injection; this suite closes that gap and makes the fourth (cache_root) and
fifth (deploy_root, already supported) injectable where they weren't
exercised. Safe to run inside `just ci-plugin` — no network, no global state,
no live marketplace. The sandbox end-to-end test for `activate`
(scripts/test-activate-sandbox.py) covers what this suite cannot: the real
`claude` CLI's actual behaviour.
"""

from __future__ import annotations

import json
import shutil
import tempfile
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import activate_verify  # noqa: E402


class TempDirTestCase(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="activate-verify-test-"))
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)


class GuardTests(TempDirTestCase):
    def _known_marketplaces(self, data: dict) -> Path:
        path = self.root / "known_marketplaces.json"
        path.write_text(json.dumps(data))
        return path

    def test_missing_file_refuses(self):
        path = self.root / "does-not-exist.json"
        with self.assertRaises(activate_verify.GuardRefused):
            activate_verify.resolve_marketplace_root("mnemra", path)

    def test_marketplace_not_registered_refuses(self):
        path = self._known_marketplaces({"other": {"installLocation": str(self.root)}})
        with self.assertRaises(activate_verify.GuardRefused):
            activate_verify.resolve_marketplace_root("mnemra", path)

    def test_missing_install_location_refuses(self):
        path = self._known_marketplaces({"mnemra": {"source": {"path": str(self.root)}}})
        with self.assertRaises(activate_verify.GuardRefused):
            activate_verify.resolve_marketplace_root("mnemra", path)

    def test_resolves_install_location_not_source_path(self):
        # The load-bearing field, MEASURED 2026-08-16: installLocation wins,
        # source.path is NOT consulted, even when they disagree.
        wrong = self.root / "wrong-root"
        wrong.mkdir()
        right = self.root / "right-root"
        right.mkdir()
        path = self._known_marketplaces(
            {"mnemra": {"source": {"source": "directory", "path": str(wrong)}, "installLocation": str(right)}}
        )
        resolved = activate_verify.resolve_marketplace_root("mnemra", path)
        self.assertEqual(resolved, right.resolve())

    def test_guard_passes_on_matching_root(self):
        deploy_root = self.root / "deploy"
        deploy_root.mkdir()
        path = self._known_marketplaces({"mnemra": {"installLocation": str(deploy_root)}})
        resolved = activate_verify.guard_marketplace_root("mnemra", deploy_root, path)
        self.assertEqual(resolved, deploy_root.resolve())

    def test_guard_refuses_on_mismatched_root(self):
        deploy_root = self.root / "deploy"
        deploy_root.mkdir()
        other_root = self.root / "other"
        other_root.mkdir()
        path = self._known_marketplaces({"mnemra": {"installLocation": str(other_root)}})
        with self.assertRaises(activate_verify.GuardRefused):
            activate_verify.guard_marketplace_root("mnemra", deploy_root, path)

    def test_malformed_json_refuses_cleanly(self):
        path = self.root / "known_marketplaces.json"
        path.write_text("{not valid json")
        with self.assertRaises(activate_verify.GuardRefused):
            activate_verify.resolve_marketplace_root("mnemra", path)


class PreflightTests(TempDirTestCase):
    def _write_manifest(self, source: str | None, plugin: str = "puck") -> None:
        path = self.root / ".claude-plugin" / "marketplace.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        entry = {"name": plugin, "description": "test"}
        if source is not None:
            entry["source"] = source
        path.write_text(json.dumps({"name": "mnemra", "plugins": [entry]}))

    def _write_payload(self, rel: str, version: str = "1.0.0") -> None:
        plugin_json = self.root / rel / ".claude-plugin" / "plugin.json"
        plugin_json.parent.mkdir(parents=True, exist_ok=True)
        plugin_json.write_text(json.dumps({"name": "puck", "version": version}))

    def test_missing_manifest_refuses(self):
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_manifest_and_payload(self.root, "puck")

    def test_no_matching_plugin_entry_refuses(self):
        self._write_manifest("./plugin", plugin="other")
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_manifest_and_payload(self.root, "puck")

    def test_entry_with_no_source_refuses(self):
        self._write_manifest(None)
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_manifest_and_payload(self.root, "puck")

    def test_source_escaping_root_refuses(self):
        # §5 -> F1 (independent review, 2026-08-16): MEASURED that with
        # resolve_source gutted, this test still passed — the escaped
        # location ("../escape/plugin") never existed on disk, so the
        # DOWNSTREAM `plugin_json.is_file()` check raised the SAME
        # EXCEPTION TYPE (VerifyFailed) for "missing payload" instead, and
        # asserting only the type couldn't tell which check fired. Fixed by
        # putting a REAL plugin.json at the escaped location — so a gutted
        # resolve_source would find a valid (if escaped) payload and NOT
        # raise, making this test correctly fail if containment breaks —
        # and by asserting on the message content, the same pattern
        # test_mode_mismatch_fails already uses elsewhere in this file.
        escape_target = self.root.parent / f"activate-verify-escape-{self.root.name}"
        (escape_target / "plugin" / ".claude-plugin").mkdir(parents=True)
        (escape_target / "plugin" / ".claude-plugin" / "plugin.json").write_text(
            json.dumps({"name": "puck", "version": "9.9.9"})
        )
        self.addCleanup(shutil.rmtree, escape_target, ignore_errors=True)
        self._write_manifest("../" + escape_target.name + "/plugin")

        with self.assertRaises(activate_verify.VerifyFailed) as ctx:
            activate_verify.verify_manifest_and_payload(self.root, "puck")
        # This fixture's source string contains '..', so it is the
        # STRING-CHECK limb that fires here (same shape as
        # test-deploy-prune.py's test_dotdot_string_source_refuses) — the
        # real payload at the escape target is what proves it's THIS check
        # firing, not the downstream missing-payload check a gutted
        # resolve_source would otherwise fall through to.
        self.assertIn("'..'", str(ctx.exception))

    def test_symlink_escape_refuses(self):
        # Isolates the CONTAINMENT limb specifically, mirroring
        # scripts/test-deploy-prune.py's equivalent — a source string with
        # NO '..' anywhere (so the string-check limb never fires), where the
        # named directory is a SYMLINK escaping the deploy root. MEASURED:
        # the symlink-escape case had no test anywhere in this repo before
        # this file, despite marketplace_source.py's own docstring naming it
        # explicitly.
        escape_target = self.root.parent / f"activate-verify-symlink-escape-{self.root.name}"
        (escape_target / "plugin" / ".claude-plugin").mkdir(parents=True)
        (escape_target / "plugin" / ".claude-plugin" / "plugin.json").write_text(
            json.dumps({"name": "puck", "version": "9.9.9"})
        )
        self.addCleanup(shutil.rmtree, escape_target, ignore_errors=True)
        (self.root / "linked").symlink_to(escape_target)
        self._write_manifest("./linked/plugin")

        with self.assertRaises(activate_verify.VerifyFailed) as ctx:
            activate_verify.verify_manifest_and_payload(self.root, "puck")
        self.assertIn("escapes deploy root", str(ctx.exception))

    def test_source_names_directory_with_no_payload_refuses(self):
        self._write_manifest("./plugin")  # directory never created
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_manifest_and_payload(self.root, "puck")

    def test_valid_manifest_and_payload_resolves(self):
        self._write_payload("plugin", "1.0.0")
        self._write_manifest("./plugin")
        plugin_dir = activate_verify.verify_manifest_and_payload(self.root, "puck")
        self.assertEqual(plugin_dir, (self.root / "plugin").resolve())

    def test_malformed_manifest_json_refuses_cleanly(self):
        path = self.root / ".claude-plugin" / "marketplace.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("{not valid json")
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_manifest_and_payload(self.root, "puck")

    def test_payload_version_missing_refuses(self):
        plugin_json = self.root / ".claude-plugin" / "plugin.json"
        plugin_json.parent.mkdir(parents=True, exist_ok=True)
        plugin_json.write_text(json.dumps({"name": "puck"}))
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.payload_version(self.root)

    def test_payload_version_present_returns_it(self):
        plugin_json = self.root / ".claude-plugin" / "plugin.json"
        plugin_json.parent.mkdir(parents=True, exist_ok=True)
        plugin_json.write_text(json.dumps({"name": "puck", "version": "1.2.3"}))
        self.assertEqual(activate_verify.payload_version(self.root), "1.2.3")


class CacheMatchTests(TempDirTestCase):
    def setUp(self):
        super().setUp()
        self.cache_root = self.root / "cache"
        self.plugin_dir = self.root / "payload"
        (self.plugin_dir / "bin").mkdir(parents=True)
        (self.plugin_dir / "bin" / "puck").write_text("#!/bin/sh\n")
        (self.plugin_dir / "bin" / "puck").chmod(0o755)

    def _cache_dir(self, version="1.0.0"):
        d = self.cache_root / "mnemra" / "puck" / version
        d.mkdir(parents=True)
        return d

    def test_cache_dir_missing_fails(self):
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_cache_matches_payload(
                "mnemra", "puck", "1.0.0", self.plugin_dir, cache_root=self.cache_root
            )

    def test_file_set_mismatch_fails(self):
        cache_dir = self._cache_dir()
        (cache_dir / "bin").mkdir()
        # cache is missing bin/puck entirely.
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_cache_matches_payload(
                "mnemra", "puck", "1.0.0", self.plugin_dir, cache_root=self.cache_root
            )

    def test_content_mismatch_fails(self):
        cache_dir = self._cache_dir()
        (cache_dir / "bin").mkdir()
        (cache_dir / "bin" / "puck").write_text("#!/bin/sh\necho STALE\n")
        (cache_dir / "bin" / "puck").chmod(0o755)
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_cache_matches_payload(
                "mnemra", "puck", "1.0.0", self.plugin_dir, cache_root=self.cache_root
            )

    def test_mode_mismatch_fails(self):
        # §10 — bytes identical, executable bit lost. A bytes-only compare
        # would pass this; it must not.
        cache_dir = self._cache_dir()
        (cache_dir / "bin").mkdir()
        (cache_dir / "bin" / "puck").write_bytes((self.plugin_dir / "bin" / "puck").read_bytes())
        (cache_dir / "bin" / "puck").chmod(0o644)  # lost the executable bit
        with self.assertRaises(activate_verify.VerifyFailed) as ctx:
            activate_verify.verify_cache_matches_payload(
                "mnemra", "puck", "1.0.0", self.plugin_dir, cache_root=self.cache_root
            )
        self.assertIn("mode", str(ctx.exception))

    def test_matching_cache_passes(self):
        cache_dir = self._cache_dir()
        (cache_dir / "bin").mkdir()
        (cache_dir / "bin" / "puck").write_bytes((self.plugin_dir / "bin" / "puck").read_bytes())
        (cache_dir / "bin" / "puck").chmod(0o755)
        activate_verify.verify_cache_matches_payload(
            "mnemra", "puck", "1.0.0", self.plugin_dir, cache_root=self.cache_root
        )  # must not raise


class EnabledTests(TempDirTestCase):
    def _settings(self, data: dict) -> Path:
        path = self.root / "settings.json"
        path.write_text(json.dumps(data))
        return path

    def test_missing_file_refuses(self):
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_enabled("puck@mnemra", self.root / "nope.json")

    def test_key_absent_refuses(self):
        path = self._settings({"enabledPlugins": {}})
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_enabled("puck@mnemra", path)

    def test_key_false_refuses(self):
        path = self._settings({"enabledPlugins": {"puck@mnemra": False}})
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_enabled("puck@mnemra", path)

    def test_key_true_passes(self):
        path = self._settings({"enabledPlugins": {"puck@mnemra": True}})
        activate_verify.verify_enabled("puck@mnemra", path)  # must not raise

    def test_malformed_json_refuses_cleanly(self):
        path = self.root / "settings.json"
        path.write_text("{not valid json")
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_enabled("puck@mnemra", path)


class InstalledIdentityTests(TempDirTestCase):
    def _installed(self, data: dict) -> Path:
        path = self.root / "installed_plugins.json"
        path.write_text(json.dumps(data))
        return path

    def test_missing_file_refuses(self):
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", self.root / "nope.json")

    def test_key_absent_refuses(self):
        path = self._installed({"plugins": {}})
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", path)

    def test_scope_entry_absent_refuses(self):
        path = self._installed(
            {"plugins": {"puck@mnemra": [{"scope": "project", "version": "1.0.0", "installPath": "/x/1.0.0"}]}}
        )
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", path)

    def test_version_mismatch_refuses(self):
        path = self._installed(
            {"plugins": {"puck@mnemra": [{"scope": "user", "version": "0.9.0", "installPath": "/x/0.9.0"}]}}
        )
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", path)

    def test_install_path_not_naming_version_refuses(self):
        path = self._installed(
            {"plugins": {"puck@mnemra": [{"scope": "user", "version": "1.0.0", "installPath": "/x/unrelated"}]}}
        )
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", path)

    def test_matching_entry_returns_install_path(self):
        path = self._installed(
            {"plugins": {"puck@mnemra": [{"scope": "user", "version": "1.0.0", "installPath": "/x/1.0.0"}]}}
        )
        result = activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", path)
        self.assertEqual(result, "/x/1.0.0")

    def test_malformed_json_refuses_cleanly(self):
        path = self.root / "installed_plugins.json"
        path.write_text("{not valid json")
        with self.assertRaises(activate_verify.VerifyFailed):
            activate_verify.verify_installed_identity("puck@mnemra", "1.0.0", "user", path)


if __name__ == "__main__":
    unittest.main()
