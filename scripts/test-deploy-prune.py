#!/usr/bin/env python3
"""test-deploy-prune — hermetic tests for scripts/deploy_prune.py (#3322,
split #3538). No `claude` CLI, no ~/.claude config — a throwaway directory
under tempfile stands in for ~/work/deploy, which is what makes this safe to
run inside `just ci-plugin` alongside every other hermetic check here.

Two groups, matching the module's two responsibilities:

  - WritePointerTests — `write_pointer`, called by `just deploy`. Purely
    additive (never reads or refuses on prior manifest state); pins that it
    still refuses a malformed new_dir, since it is the one remaining writer
    of the field everything downstream parses.

  - DeployPruneTests — `compute_prune_plan`/`apply_prune_plan`, called ONLY
    by the separate `just deploy-prune` recipe (#3538). Pins Peter's own
    scenario as the load-bearing case: a bare version-sort would keep
    {newest, second-newest} and prune the just-proven rollback target: this
    suite is what stops that regression from shipping quietly, now expressed
    as "current survives any keep count" rather than the old fixed-at-two
    scheme. Also pins the independent-review findings that trace to the SAME
    module under the original #3322 (Warden, 2026-08-16): an
    absent-or-sourceless manifest wiping every existing directory. And (this
    file's own review, 2026-09-09) pins that `apply_prune_plan` is
    STRUCTURALLY immune to a stale/hand-edited --plan-json steering
    shutil.rmtree — it never reads a `delete` field at all, only
    re-enumerates real directories from a live glob and tests `keep`
    membership against them, so an out-of-shape string in the plan has
    nowhere to reach. The sandbox end-to-end test for `activate`
    (scripts/test-activate-sandbox.py) is deliberately NOT wired into ci —
    it registers a real (disposable) marketplace with the live `claude` CLI
    and is unsafe to run unattended alongside a concurrent `just ci` in
    another worktree.
"""

from __future__ import annotations

import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import deploy_prune  # noqa: E402


def make_manifest(source: str) -> dict:
    return {
        "name": "mnemra",
        "description": "test",
        "owner": {"name": "test"},
        "plugins": [{"name": "puck", "source": source, "description": "test"}],
    }


def write_payload(deploy_root: Path, dir_name: str, version: str) -> None:
    plugin_json = deploy_root / dir_name / "plugin" / ".claude-plugin" / "plugin.json"
    plugin_json.parent.mkdir(parents=True, exist_ok=True)
    plugin_json.write_text(json.dumps({"name": "puck", "version": version}))


def write_root_manifest(deploy_root: Path, source: str) -> None:
    path = deploy_root / ".claude-plugin" / "marketplace.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(make_manifest(source)))


def write_sourceless_manifest(deploy_root: Path) -> None:
    """A manifest whose puck entry has no 'source' key at all — the §2
    trigger, distinct from an entirely absent manifest (§1)."""
    manifest = {
        "name": "mnemra",
        "description": "test",
        "owner": {"name": "test"},
        "plugins": [{"name": "puck", "description": "test"}],
    }
    path = deploy_root / ".claude-plugin" / "marketplace.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(manifest))


class WritePointerTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="deploy-prune-test-"))
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)

    def test_writes_fresh_manifest_when_none_exists(self):
        template = make_manifest("./plugin")
        deploy_prune.write_pointer(self.root, "puck-0.6.13", template)
        manifest = json.loads((self.root / ".claude-plugin" / "marketplace.json").read_text())
        self.assertEqual(manifest["plugins"][0]["source"], "./puck-0.6.13/plugin")

    def test_unconditionally_overwrites_a_malformed_existing_manifest(self):
        # #3538: write_pointer never reads the OLD manifest at all — the
        # refusal that used to guard this state existed only to protect a
        # prune decision, and write_pointer never deletes anything. A
        # garbage prior manifest must not block a deploy from landing.
        path = self.root / ".claude-plugin" / "marketplace.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("{not valid json")
        template = make_manifest("./plugin")
        deploy_prune.write_pointer(self.root, "puck-0.6.13", template)
        manifest = json.loads(path.read_text())
        self.assertEqual(manifest["plugins"][0]["source"], "./puck-0.6.13/plugin")

    def test_refuses_new_dir_outside_managed_shape(self):
        # The one remaining writer of the `source` field keeps its shape
        # honest, so a redeploy or reclaim run later never inherits a
        # directory name SOURCE_RE/DIR_NAME_RE can't parse.
        template = make_manifest("./plugin")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.write_pointer(self.root, "puck-0.6.13/../escape", template)

    def test_refuses_template_with_no_puck_entry(self):
        template = {"name": "mnemra", "plugins": [{"name": "other"}]}
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.write_pointer(self.root, "puck-0.6.13", template)


class DeployPruneTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="deploy-prune-test-"))
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)

    def test_current_is_retained_regardless_of_version_rank(self):
        # ⛔ RENAMED (#3538 review, F5): the old name/comment claimed this
        # fixture proves a rollback survives a LATER deploy — it does not,
        # and never did. `write_pointer` moves the pointer unconditionally
        # on every `deploy`, so a genuinely later "deploy 0.5.43" would move
        # `current` to 0.5.43 and this fixture's manifest would no longer
        # point at 0.5.41 at all. What this fixture actually builds is a
        # SINGLE moment where the manifest points at 0.5.41 (however it got
        # there — a real `deploy 0.5.41` counts equally) while a
        # higher-versioned 0.5.43 directory ALSO happens to exist on disk
        # (e.g. left over, or a payload that landed but whose pointer write
        # hasn't happened yet). It pins the real, narrower property: at
        # keep=1 — the tightest retention that could possibly exercise it —
        # `current` survives no matter how far outside the `keep` newest it
        # ranks. A bare version-sort with no `current` union would keep only
        # {0.5.43} and prune 0.5.41, the exact #3322 bug this union exists
        # to prevent. See compute_prune_plan's own docstring (F5) for what
        # this union does NOT do: protect a rolled-back-to version across a
        # SUBSEQUENT deploy that moves the pointer past it — count is the
        # only lever for that case.
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.43", "0.5.43")
        write_root_manifest(self.root, "./puck-0.5.41/plugin")  # rolled back

        plan = deploy_prune.compute_prune_plan(self.root, keep=1)
        self.assertEqual(plan["current"], "puck-0.5.41")
        self.assertEqual(set(plan["keep"]), {"puck-0.5.43", "puck-0.5.41"})
        self.assertEqual(plan["delete"], ["puck-0.5.42"])

        deleted = deploy_prune.apply_prune_plan(self.root, plan)

        self.assertEqual(deleted, ["puck-0.5.42"])
        self.assertTrue((self.root / "puck-0.5.41").is_dir())
        self.assertTrue((self.root / "puck-0.5.43").is_dir())
        self.assertFalse((self.root / "puck-0.5.42").is_dir())

    def test_pointed_at_directory_missing_refuses(self):
        write_root_manifest(self.root, "./puck-0.5.41/plugin")  # dir never created
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.compute_prune_plan(self.root, keep=2)

    def test_pointed_at_directory_missing_plugin_json_refuses(self):
        (self.root / "puck-0.5.41" / "plugin").mkdir(parents=True)  # no plugin.json inside
        write_root_manifest(self.root, "./puck-0.5.41/plugin")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.compute_prune_plan(self.root, keep=2)

    def test_unrecognized_source_shape_refuses(self):
        write_root_manifest(self.root, "../escape/plugin")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.compute_prune_plan(self.root, keep=2)

    def test_dotdot_string_source_refuses(self):
        # A source containing '..' is caught by resolve_source's OWN
        # string-check limb before SOURCE_RE is ever consulted — this pins
        # THAT limb specifically. It does NOT, by itself, pin the
        # CONTAINMENT limb: "../escape/plugin" also fails to match
        # SOURCE_RE's `^\./(puck-[^/]+)/plugin$`, so even a FULLY gutted
        # resolve_source would still be caught downstream by SOURCE_RE — see
        # test_symlink_escape_refuses below for the isolated containment
        # case, and scripts/test-marketplace-source.py for both limbs
        # pinned independently at the source.
        write_root_manifest(self.root, "../escape/plugin")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.compute_prune_plan(self.root, keep=2)

    def test_symlink_escape_refuses(self):
        # §5 -> F1 (independent review, 2026-08-16): MEASURED that gutting
        # resolve_source's containment limb left the suite fully green,
        # because every containment-shaped fixture used here ALSO tripped
        # SOURCE_RE independently (any source string containing '..' fails
        # SOURCE_RE's own pattern too, masking which check actually fired).
        # This fixture contains NO '..' anywhere and syntactically MATCHES
        # SOURCE_RE ("puck-evil" matches `puck-[^/]+`) — the directory name
        # is a SYMLINK pointing outside deploy_root, so only the
        # CONTAINMENT limb inside resolve_source can catch it. A REAL
        # plugin.json sits at the escape target so a downstream
        # existence-only check could not accidentally mask a gutted
        # containment limb either — if resolve_source's containment check
        # is gutted, pointer_dir_name succeeds, SOURCE_RE matches, and
        # validate_version_dir finds a real (if escaped) payload through the
        # symlink and does not refuse — the plan would then WRONGLY succeed.
        escape_target = self.root.parent / f"deploy-prune-escape-{self.root.name}"
        (escape_target / "plugin" / ".claude-plugin").mkdir(parents=True)
        (escape_target / "plugin" / ".claude-plugin" / "plugin.json").write_text(
            json.dumps({"name": "puck", "version": "9.9.9"})
        )
        self.addCleanup(shutil.rmtree, escape_target, ignore_errors=True)
        (self.root / "puck-evil").symlink_to(escape_target)
        write_root_manifest(self.root, "./puck-evil/plugin")

        with self.assertRaises(deploy_prune.PruneRefused) as ctx:
            deploy_prune.compute_prune_plan(self.root, keep=2)
        self.assertIn("escapes deploy root", str(ctx.exception))

    # ── §1: an ABSENT root manifest must not be read as "nothing to
    #    protect" when payload directories already exist on disk —
    #    MEASURED (Warden, 2026-08-16) to prune every one of them under the
    #    pre-#3322-fix code. ──

    def test_absent_manifest_with_no_existing_dirs_is_first_deploy(self):
        # The true first-deploy / already-fully-reclaimed case: nothing to
        # protect, nothing to delete.
        plan = deploy_prune.compute_prune_plan(self.root, keep=2)
        self.assertEqual(plan, {"current": None, "keep": [], "delete": []})

    def test_absent_manifest_with_existing_dirs_refuses(self):
        # No manifest, but 0.5.41 and 0.5.42 are already on disk — this is
        # NOT a safe-to-reclaim state, it is a broken one (e.g. a prior
        # `deploy` that unpacked a payload and died before writing the
        # manifest). Refusing here is now the ONLY place this protection
        # lives, since `deploy` itself no longer computes a keep-set at all.
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        with self.assertRaises(deploy_prune.PruneRefused) as ctx:
            deploy_prune.compute_prune_plan(self.root, keep=2)
        # And refusing must not itself have deleted anything.
        self.assertTrue((self.root / "puck-0.5.41").is_dir())
        self.assertTrue((self.root / "puck-0.5.42").is_dir())
        self.assertIn("RECOVER", str(ctx.exception))

    # ── §2: a manifest whose puck entry has NO 'source' key is the SAME
    #    hazard as §1 under a different cause — entry.get("source") is None
    #    either way, so it must get the SAME "refuse if directories exist"
    #    treatment, not silently fall through to "nothing to protect". ──

    def test_sourceless_entry_with_no_existing_dirs_is_first_deploy(self):
        write_sourceless_manifest(self.root)
        plan = deploy_prune.compute_prune_plan(self.root, keep=2)
        self.assertEqual(plan, {"current": None, "keep": [], "delete": []})

    def test_sourceless_entry_with_existing_dirs_refuses(self):
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_sourceless_manifest(self.root)
        with self.assertRaises(deploy_prune.PruneRefused) as ctx:
            deploy_prune.compute_prune_plan(self.root, keep=2)
        self.assertIn("RECOVER", str(ctx.exception))
        self.assertTrue((self.root / "puck-0.5.41").is_dir())
        self.assertTrue((self.root / "puck-0.5.42").is_dir())

    def test_keep_must_be_positive(self):
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.compute_prune_plan(self.root, keep=0)

    def test_keep_larger_than_existing_deletes_nothing(self):
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_root_manifest(self.root, "./puck-0.5.42/plugin")
        plan = deploy_prune.compute_prune_plan(self.root, keep=10)
        self.assertEqual(plan["delete"], [])
        self.assertEqual(set(plan["keep"]), {"puck-0.5.41", "puck-0.5.42"})

    def test_unparseable_version_sorts_newest_and_is_retained(self):
        # F3 (Warden review, 2026-09-09) — MEASURED against the pre-fix
        # code: _version_key('puck-0.8.0-rc1') -> (-1,), sorting BELOW
        # puck-0.7.1 and making the rc the FIRST thing a tight `keep`
        # deletes, even though it is the most recently deployed
        # non-current directory on disk and therefore the most likely to
        # have a live session pinned to it. keep=1 here retains only the
        # single newest-ranked directory plus current; if the rc sorted
        # oldest it would be pruned in favor of 0.7.1 despite being newer.
        write_payload(self.root, "puck-0.7.1", "0.7.1")
        write_payload(self.root, "puck-0.8.0-rc1", "0.8.0-rc1")
        write_root_manifest(self.root, "./puck-0.7.1/plugin")  # current, unrelated to the rc
        plan = deploy_prune.compute_prune_plan(self.root, keep=1)
        self.assertIn("puck-0.8.0-rc1", plan["keep"])
        self.assertEqual(plan["delete"], [])

    def test_apply_refuses_a_plan_whose_keep_excludes_current(self):
        # A stale/foreign plan (e.g. hand-edited --plan-json) must not be
        # trusted blindly — this is the #3538 replacement for the original
        # mechanism's "new_dir not in keep" guard, adapted to a world with
        # no "new_dir" concept: the invariant that actually matters is
        # "current is always in keep". A manifest is written here so the
        # LIVE current the fixed guard re-derives really is "puck-0.5.41" —
        # apply_prune_plan no longer reads plan['current'] at all (F1/F2
        # below), so without a real manifest this would refuse for the
        # unrelated "absent manifest with existing dirs" reason instead of
        # the one this test names.
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_root_manifest(self.root, "./puck-0.5.41/plugin")
        plan = {"current": "puck-0.5.41", "keep": [], "delete": ["puck-0.5.41"]}
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.apply_prune_plan(self.root, plan)
        self.assertTrue((self.root / "puck-0.5.41").is_dir())

    def test_apply_ignores_a_delete_field_and_re_enumerates_from_disk(self):
        # apply_prune_plan structurally cannot be steered by a hostile/stale
        # `delete` field — it never reads that field at all, only `keep` (a
        # membership test against names it enumerates itself via a live
        # glob, never used to construct a path). This is the positive-
        # control proof: a `delete` field naming something wildly out of
        # shape ("../../etc") changes nothing about what actually happens
        # on disk. A manifest is written so the fixed guard's live-current
        # re-derivation resolves to "puck-0.5.41", matching `keep`.
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_root_manifest(self.root, "./puck-0.5.41/plugin")
        plan = {"current": "puck-0.5.41", "keep": ["puck-0.5.41"], "delete": ["../../etc", "not-a-puck-dir"]}
        deleted = deploy_prune.apply_prune_plan(self.root, plan)
        self.assertEqual(deleted, ["puck-0.5.42"])
        self.assertTrue((self.root / "puck-0.5.41").is_dir())

    def test_apply_first_deploy_empty_glob_no_crash(self):
        # No manifest, no prior puck-* directories at all — apply must not
        # error on the empty case (puck-security-layered: "a guard panicked
        # on an empty list" is the shape to avoid). Distinct from the F1
        # tests below: THIS root is genuinely empty, so current_dir_name
        # legitimately returns None and an empty `keep` endangers nothing —
        # a first-run/fully-reclaimed deploy-prune must stay a harmless
        # no-op, not a spurious refusal.
        plan = {"current": None, "keep": [], "delete": []}
        deleted = deploy_prune.apply_prune_plan(self.root, plan)
        self.assertEqual(deleted, [])

    def test_apply_is_idempotent_on_a_second_run_of_the_same_plan(self):
        # Re-running deploy-prune against the same plan a second time (e.g.
        # after a concurrent run already reclaimed the same directory) must
        # not crash: apply re-enumerates from disk each time, so a target
        # already gone is simply absent from that enumeration.
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_root_manifest(self.root, "./puck-0.5.41/plugin")
        plan = {"current": "puck-0.5.41", "keep": ["puck-0.5.41"], "delete": ["puck-0.5.42"]}
        first = deploy_prune.apply_prune_plan(self.root, plan)
        self.assertEqual(first, ["puck-0.5.42"])
        second = deploy_prune.apply_prune_plan(self.root, plan)
        self.assertEqual(second, [])

    # ── F1/F2 (Warden review, 2026-09-09): apply_prune_plan must not trust
    #    plan['current'] or an absent/empty plan['keep']. MEASURED against
    #    the pre-fix code, `prune-apply --plan-json '{}'` against a root
    #    holding puck-0.5.41/42/43 with the pointer naming 0.5.43 returned
    #    `{"deleted": ["puck-0.5.41", "puck-0.5.42", "puck-0.5.43"]}`,
    #    exit 0 — every managed directory gone, including the live pointer
    #    target, with no refusal. F6 names this EXACT gap in the existing
    #    suite: test_apply_first_deploy_empty_glob_no_crash used this same
    #    plan shape but only ever ran it against an EMPTY root, so it could
    #    never catch this — the tests below are its populated-root sibling.

    def test_apply_refuses_an_empty_object_plan_against_a_populated_root(self):
        # F1's first reproduction, verbatim.
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_payload(self.root, "puck-0.5.43", "0.5.43")
        write_root_manifest(self.root, "./puck-0.5.43/plugin")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.apply_prune_plan(self.root, {})
        self.assertTrue((self.root / "puck-0.5.41").is_dir())
        self.assertTrue((self.root / "puck-0.5.42").is_dir())
        self.assertTrue((self.root / "puck-0.5.43").is_dir())

    def test_apply_refuses_current_null_empty_keep_against_a_populated_root(self):
        # F1's second reproduction: a self-consistent-LOOKING but empty
        # plan — {"current": null, "keep": []} agrees with itself (null is
        # "not in" an empty list is moot once current is null), which is
        # exactly why the old guard's "current is not None" short-circuit
        # let it through.
        write_payload(self.root, "puck-0.5.41", "0.5.41")
        write_payload(self.root, "puck-0.5.42", "0.5.42")
        write_payload(self.root, "puck-0.5.43", "0.5.43")
        write_root_manifest(self.root, "./puck-0.5.43/plugin")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.apply_prune_plan(self.root, {"current": None, "keep": []})
        self.assertTrue((self.root / "puck-0.5.41").is_dir())
        self.assertTrue((self.root / "puck-0.5.42").is_dir())
        self.assertTrue((self.root / "puck-0.5.43").is_dir())

    def test_apply_refuses_plan_json_that_is_a_bare_array(self):
        # Warden: '[]' died on a bare AttributeError under the pre-fix
        # code (plan.get(...) on a list) instead of refusing in the
        # module's own voice. `main()`'s json.loads already produces this
        # shape for a caller passing --plan-json '[]'; exercised directly
        # here against the function so the assertion isn't laundered
        # through subprocess exit-code plumbing.
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.apply_prune_plan(self.root, [])

    def test_apply_refuses_a_stale_plan_after_a_concurrent_pointer_move(self):
        # F2: the plan is internally self-consistent (its own `current` is
        # in its own `keep`) but was computed BEFORE a concurrent `deploy`
        # moved the pointer — the four-process gap between `prune-plan` and
        # `prune-apply` in the justfile recipe has no mutual exclusion
        # against that. apply must re-read the pointer live rather than
        # trust the plan's snapshot of it, or the newly-current directory
        # (absent from the stale plan's `keep` because it didn't exist yet
        # when the plan was computed) gets deleted as collateral.
        write_payload(self.root, "puck-0.6.11", "0.6.11")
        write_payload(self.root, "puck-0.6.12", "0.6.12")
        write_root_manifest(self.root, "./puck-0.6.12/plugin")
        plan = deploy_prune.compute_prune_plan(self.root, keep=2)
        self.assertEqual(plan["current"], "puck-0.6.12")

        # Concurrent deploy lands and moves the pointer, same as `deploy`'s
        # own write_pointer call.
        write_payload(self.root, "puck-0.6.13", "0.6.13")
        write_root_manifest(self.root, "./puck-0.6.13/plugin")

        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.apply_prune_plan(self.root, plan)
        self.assertTrue((self.root / "puck-0.6.13").is_dir())

    def test_apply_wraps_an_rmtree_failure_in_the_module_voice(self):
        # F8 (Warden review, 2026-09-09): shutil.rmtree refuses to operate
        # on a path that is ITSELF a symlink — a puck-* symlink pointing at
        # a directory with a real plugin.json is reachable (is_valid_
        # version_dir follows it to find that file, same shape the
        # symlink-escape test above exercises on the read side). Left
        # unguarded this raises a bare OSError mid-loop; under the justfile
        # recipe's `set -euo pipefail` that kills the run with no record of
        # what was already deleted in earlier loop iterations. Confirms
        # both halves: the failure surfaces as PruneRefused (not OSError),
        # and the directory deleted BEFORE the symlink is named in the
        # message rather than lost.
        escape_target = self.root.parent / f"deploy-prune-rmtree-target-{self.root.name}"
        (escape_target / "plugin" / ".claude-plugin").mkdir(parents=True)
        (escape_target / "plugin" / ".claude-plugin" / "plugin.json").write_text(
            json.dumps({"name": "puck", "version": "9.9.9"})
        )
        self.addCleanup(shutil.rmtree, escape_target, ignore_errors=True)
        write_payload(self.root, "puck-0.5.40", "0.5.40")  # real dir, sorts + deletes before the symlink
        write_payload(self.root, "puck-0.5.41", "0.5.41")  # current, kept — never a delete candidate
        (self.root / "puck-notlink").symlink_to(escape_target)  # deletion candidate, itself a symlink
        write_root_manifest(self.root, "./puck-0.5.41/plugin")

        plan = {"current": "puck-0.5.41", "keep": ["puck-0.5.41"], "delete": []}
        with self.assertRaises(deploy_prune.PruneRefused) as ctx:
            deploy_prune.apply_prune_plan(self.root, plan)
        self.assertIn("puck-notlink", str(ctx.exception))
        self.assertIn("puck-0.5.40", str(ctx.exception))  # named as already-deleted, not lost
        self.assertFalse((self.root / "puck-0.5.40").exists())  # really was deleted before the failure
        self.assertTrue((self.root / "puck-0.5.41").is_dir())  # kept, never a candidate
        self.assertTrue((self.root / "puck-notlink").exists())  # rmtree refused; symlink survives

    # ── §4: the prune's deletion set is narrower than a bare `puck-*` glob —
    #    a human-parked directory sharing the prefix but holding no valid
    #    payload (no plugin/.claude-plugin/plugin.json inside) must survive.
    #    MEASURED (Warden, #3322): a parked `puck-notes` directory was
    #    deleted before this narrowing. ──

    def test_unmanaged_puck_prefixed_directory_survives_prune(self):
        write_payload(self.root, "puck-0.5.41", "0.5.41")  # current (rolled back)
        write_payload(self.root, "puck-0.5.42", "0.5.42")  # newest-but-one, to be deleted
        write_payload(self.root, "puck-0.5.43", "0.5.43")  # newest, kept by keep=1
        (self.root / "puck-notes").mkdir()  # no plugin.json inside — not this mechanism's
        (self.root / "puck-notes" / "todo.md").write_text("scratch notes, not a payload")
        write_root_manifest(self.root, "./puck-0.5.41/plugin")

        plan = deploy_prune.compute_prune_plan(self.root, keep=1)
        deleted = deploy_prune.apply_prune_plan(self.root, plan)

        self.assertEqual(deleted, ["puck-0.5.42"])
        self.assertTrue((self.root / "puck-notes").is_dir())
        self.assertTrue((self.root / "puck-notes" / "todo.md").is_file())

    # ── §8: a malformed manifest surfaces in this module's own REFUSING
    #    voice, not a bare json.JSONDecodeError traceback. ──

    def test_malformed_manifest_json_refuses_cleanly(self):
        path = self.root / ".claude-plugin" / "marketplace.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("{not valid json")
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune.compute_prune_plan(self.root, keep=2)

    def test_unreadable_manifest_template_refuses_cleanly(self):
        # §8's OSError sibling — MEASURED reachable: a zip missing its root
        # .claude-plugin/marketplace.json makes `write-pointer`'s
        # --manifest-template name a file that was never extracted.
        # Exercises deploy_prune's own _read_json helper directly (main()'s
        # CLI path is what calls it against args.manifest_template).
        with self.assertRaises(deploy_prune.PruneRefused):
            deploy_prune._read_json(self.root / "never-extracted" / "marketplace.json")


if __name__ == "__main__":
    unittest.main()
