# Deploy mechanism — `just deploy`, `just deploy-prune` and `just activate` internals

Maintainer's release machinery: the paths below exist on the maintainer's machine.

⚠ **This is the mechanism detail split out of `CLAUDE.md`'s Deploy / release section
(2026-08-18).** The four-step chain and the ⛔ prohibitions live in the project `deploy`
skill (`.claude/skills/deploy/SKILL.md`, split out of `CLAUDE.md` 2026-11-04, `#4592`);
what is here is the reasoning a reader needs only when EDITING the deploy machinery,
not when running it.

⛔ **Read this before changing `scripts/deploy_prune.py`, `scripts/activate_verify.py`,
`scripts/marketplace_source.py`, or the `deploy` / `deploy-prune` / `activate` recipes in
`justfile`.** Several of the findings below were measured against live behaviour and are
not recoverable by reading the code — notably `just`'s per-occurrence `{{param}}`
interpolation and `claude plugin update`'s content-blindness.

⛔ **`#3538` (measured 2026-09-09) SPLIT `deploy` INTO TWO RECIPES — `deploy` no longer
prunes at all; `deploy-prune` is a separate, deliberate reclaim step.** A Claude
session's PATH is pinned at session start to its then-current versioned directory
(`~/work/deploy/puck-<version>/plugin/bin`, holding both shipped binaries). `deploy`
used to prune synchronously with every call, which deletes that directory — and the
binaries a live session is still running against — out from under any OTHER session two
or more deploys behind, silently: PATH resolution at session start has no mechanism to
notice a directory disappearing later. Measured: deploying `0.6.13` pruned `0.6.11`
(harmless, nothing was pinned to it); deploying `0.6.14` pruned `0.6.12`, and a session
still on `0.6.12`'s PATH got `puck not found` (exit 127) on every invocation from that
point on — a second live session in another project broke the same way at the same
moment. Peter, given four options, chose "stop pruning in `deploy`; reclaim separately" —
explicitly over a stable PATH symlink (reintroduces the exact problem the `#3199`
cutover fixed: a running session's binary changing version underneath it), over
detecting and skipping referenced directories (needs reliable live-process detection; a
detector that silently found none would prune everything, failing open), and over
notifying live sessions (not chosen as the fix; may be added later as a complement).

⛔ **`just deploy` ALONE SWITCHES NEW SESSIONS — measured 2026-12-03 (`#5019`; `#4814` activity
14258).** `mnemra` is a directory source, and a session loads such a plugin in place from the
directory the pointer names. After `deploy` of 0.7.53 and before `activate`, a new session loaded
0.7.53 skills while `installed_plugins.json` still named the 0.7.52 cache. A probe on CC 2.1.335
(activities 14284, 14292) saw the same for hooks, skills and agents; the binaries were read off a
real session's PATH. **Only the rules wait for `activate`**, which copies them into
`~/.claude/rules`. A session already running keeps the version it started with (activity 14277),
except the rules, which Claude Code reloads from `~/.claude/rules` when a session compacts (from
its docs, not tested here); the hook root at fire time mid-session and `/reload-plugins` were not
measured. Run `activate` straight after `deploy`. So "deployed, not
activated" is new plugin content with old rules, not a safe hold, and `deploy <older>` alone
switches new sessions back, again without the rules.

- **`just deploy`** verifies the chosen artifact's `sha256`, then unpacks its `plugin/`
  subtree into its own `~/work/deploy/puck-<version>/plugin/` and rewrites
  `~/work/deploy/.claude-plugin/marketplace.json` to point at it — **RENAMED from
  `~/work/deployed` to `~/work/deploy` under `#3322`**, Peter's word; nothing existed on
  disk under either name before this landed, so there was no migration, only lockstep
  edits. **Does not prune, and does not read or validate the OLD manifest at all**
  (`#3538`) — the pointer-write is `scripts/deploy_prune.py`'s `write_pointer()`, which is
  purely additive (a new versioned directory, an overwritten pointer file) and never
  deletes anything, so there is nothing left for a stale prior manifest to endanger. The
  ONLY validation `write_pointer` performs is on `new_dir` itself — refusing a shape
  outside `puck-<version>` — because it is the sole remaining writer of the field
  `deploy-prune` later parses, and a bad shape there would wedge reclaim with no way to
  discover why from the deploy side. Verifies the unpacked tree against the zip's own
  file list before reporting success — the same falsifiable-check discipline `activate`'s
  own postcheck carries below: a check proves nothing until it is shown to fail against a
  stale or mismatched tree, not just pass against a fresh one. ⚠ **The `version` argument
  is captured into a bash variable at exactly ONE interpolation site — `v={{quote(version)}}`
  — never referenced as `{{version}}` again in the recipe body.** MEASURED (independent
  review, `just 1.58.0`): `just` substitutes `{{version}}` textually, once PER OCCURRENCE,
  before bash parses anything, so a guard that tested `{{version}}` directly at multiple
  sites was itself re-interpolated at each one — a command-substitution payload ran its
  side effect at every site BEFORE the guard's own comparison ever executed, and the
  guard then validated the substitution's OUTPUT, not the original string. `quote()`
  shell-escapes the raw argument into a single-quoted literal so this cannot happen;
  every other use in the recipe reads the resulting `$v`. **The `deploy-prune` recipe's
  `keep` parameter follows the identical discipline** (`k={{quote(keep)}}`, validated
  once, every other use reads `$k`) — any future `{{param}}` validated inside a recipe
  body has this shape; reach for `{{quote(...)}}` whenever a `just` parameter reaches a
  shell body, not just here.
- **`just deploy-prune keep="5"`** is the DELIBERATE reclaim step `#3538` moved the
  keep-set/prune logic to — run only when an operator has judged it safe (nothing here
  can tell a live session's PATH still names an older directory). **`keep="5"` is a
  RULED default, not an implementer guess** — flagged during review as unpinned, and
  Peter confirmed it explicitly (2026-09-09): count-only retention, no separate
  mechanism for a rolled-back-to version (see the `current`-as-floor correction below).
  Revisit is his call, on his own cadence — no tripwire is wired to it, and none should
  be invented that nothing fires. `keep` is a retention **count**, replacing the old
  fixed-at-two scheme: `scripts/deploy_prune.py`'s `compute_prune_plan()` retains the
  `keep` most-recently-versioned MANAGED `puck-*` directories (one this mechanism itself
  produced — a human-parked directory sharing the prefix, e.g. `puck-notes`, is never a
  deletion candidate), ranked by `_version_key` — a best-effort integer-tuple parse of
  each directory's own version, not a `sort -V` shellout. An unparseable version (a
  semver pre-release like `puck-0.8.0-rc1`, which this int-only parser cannot handle —
  `#3538` review, F3) sorts as **NEWEST**, not oldest: the freshest non-current directory
  on disk is the one most likely to have a live session still pinned to it, so a
  deletion decision that cannot fully parse a version fails toward KEEPING it, never
  toward deleting it first.

  **Whatever the manifest's pointer names as `current` right now is UNIONED into the
  keep set unconditionally**, regardless of where it falls in that ranking. ⛔ **This is
  a RETENTION FLOOR, not a persistent guarantee — corrected under `#3538` review (F5)
  after an earlier version of this doc overclaimed it.** It protects the live pointer
  target at the moment `deploy-prune` runs, for exactly as long as nothing moves the
  pointer again. `deploy` moves the pointer UNCONDITIONALLY on every call, with no memory
  of a prior rollback — so once a genuinely newer version is deployed after a rollback,
  the rolled-back-to version stops being `current` and survives ONLY if `keep` is large
  enough to still cover it by version rank. **Count is the only lever for that version
  once a newer deploy has moved the pointer past it** — the released zips under
  `~/work/releases/` (`just package`'s output, never pruned) remain the actual rollback
  mechanism regardless of `deploy-prune`'s retention count at the time. Fails closed if
  the pointed-at `current` directory does not resolve to a valid payload, OR if the
  pointer is absent/malformed while payload directories already exist on disk (both
  refuse the whole reclaim rather than guessing which directory is safe to keep — the
  latter is REACHABLE via a zip missing its root `.claude-plugin/marketplace.json`
  during a PRIOR `deploy`, not hypothetical, even though `deploy` itself no longer
  prunes).

  ⛔ **`apply_prune_plan()` trusts NEITHER `plan['current']` NOR an absent/empty
  `plan['keep']` — `#3538` review, F1/F2, both MEASURED against the live code before the
  fix.** F1: `prune-apply --plan-json '{}'` against a populated root deleted every
  managed directory including the live pointer target, exit 0 — the guard used
  `plan.get("current")`, which is `None` for an absent field, and the "current is not
  None" check short-circuited past the whole guard; a missing/empty `plan['keep']` was
  read as "nothing to protect" rather than "cannot establish what to protect". F2: the
  justfile recipe spawns several processes between `prune-plan` and `prune-apply` with no
  mutual exclusion against a concurrent `deploy`, so a plan can go stale — and a stale
  plan whose OWN `current` still (trivially) satisfied its OWN `keep` passed the old
  guard even after a concurrent deploy moved the pointer to a directory the stale plan
  never knew about, deleting it. The fix: `apply_prune_plan` re-reads
  `current_dir_name(deploy_root)` fresh on every call — never `plan['current']` — and
  refuses if what is ACTUALLY current is absent from `keep`; `plan['keep']` itself must
  be a list of strings or the call refuses immediately (closes `'{}'` and a non-object
  `--plan-json` like `'[]'`, which previously died on a bare `AttributeError` instead of
  refusing in the module's own voice). An empty `keep` against a deploy root that
  currently has NOTHING deployed is not penalized — `current_dir_name` returns `None` in
  that state by construction, so there is nothing on disk for an empty `keep` to
  endanger, and the reclaim step correctly no-ops rather than refusing a harmless
  first-run state.

  ⚠ **`apply_prune_plan()` still does NOT read the plan's `delete` list to decide what to
  delete** — `--plan-json` arrives via argv, not this process's own computation, so
  trusting a field from it to construct a filesystem path is exactly the shape a stale or
  hand-edited plan (e.g. naming `"../../etc"`) could steer. Instead it RE-ENUMERATES
  managed directories itself from a live `deploy_root.glob(...)` (real, on-disk names
  only — a glob result can never contain a `..` component or leave `deploy_root`) and
  deletes whichever of those are absent from the (now live-validated) `keep`, which is
  consumed only as a membership test against those real names, never used to build a
  path. Same shape the original `#3322` `apply_plan` already used — this is not new
  hardening bolted onto a design that needed it, it is the original's proven pattern
  carried forward rather than replaced with a plan-trusts-itself shape. ⚠ **"Keeps
  `keep`" is a floor, not a hard ceiling** — retention exceeds `keep` by one whenever
  `current` falls outside the `keep` newest, same "floor not ceiling" precedent the
  original `#3322` mechanism's "keeps two" note carried. See `scripts/deploy_prune.py`
  for the mechanism and `scripts/test-deploy-prune.py` for the hermetic tests pinning it
  (runs under `just ci-plugin`, along with `scripts/test-activate-verify.py`'s hermetic
  coverage of `activate`'s own guard and postcheck logic) — including, since the `#3538`
  review, a populated-root reproduction of F1/F2 that fails before the fix and passes
  after it.
- ⛔ **`plan["skip_prune"]` (`#3322` review: redeploying the version the pointer already
  names must not shrink retention) is MOOT under `#3538`, not silently dropped** — `deploy`
  no longer prunes at all, so there is no prune step for a redeploy to skip. Its
  replacement is the `current`-is-always-retained invariant above, which subsumes the old
  case without needing a separate flag: redeploying the current version is just one more
  state where `current` must never be pruned.
- **`scripts/marketplace_source.py`** is the ONE function both `deploy_prune.py` and
  `activate_verify.py` route the manifest `source` field's shape-and-containment check
  through. `scripts/test-marketplace-source.py` (hermetic, `just ci-plugin`)
  pins its two limbs — the `..` string check and the post-resolve containment check —
  INDEPENDENTLY: MEASURED that gutting both left every other suite in this repo fully
  green, because the fixtures used elsewhere let the limbs mask each other and let a
  caller's downstream existence-only check mask a fully gutted validator. Includes the
  symlink-escape case (a source with no `..` in it, where the named directory is a
  symlink pointing outside the deploy root) — the one case `..` string-matching cannot
  catch and the one this module's own docstring names explicitly.
- **`just activate`** installs the rules and brings the plugin cache and the installed-plugin
  record to the deployed version. It was split out from `deploy` on an earlier ruling by Peter
  (`#3322`): *"deploy places and points; activate makes it live."* ⚠ **That ruling's premise was
  later measured false** (`#5019`, above): `deploy`'s pointer rewrite is what switches agents,
  skills, hooks and binaries for new sessions. `activate` is still required, for the rules and
  because an uninstalled plugin does not load at all. A later ruling to have `activate` write the
  pointer last (activity 14282) is parked, not built (activity 14297). `activate`
  is the only one of these recipes that writes under `~/.claude`, and it GUARDS FIRST:
  refuses unless the `mnemra` marketplace already resolves to `~/work/deploy` (see
  cutover, below). PREFLIGHT then validates BOTH manifests before anything is
  uninstalled — `claude plugin validate` against the MARKETPLACE root (`~/work/deploy`)
  as well as the PLUGIN directory it points at, because the two are different files and
  a schema-invalid marketplace.json (well-formed JSON, not a valid manifest) passes the
  plugin-level check alone and only fails at install, inside the non-atomic
  uninstall/install window this preflight exists to keep failures out of. It then runs
  `claude plugin uninstall puck@mnemra -s user -y` followed by `claude plugin install
  puck@mnemra -s user -y` — **never `update`** — because `update` was MEASURED
  2026-08-16 to be content-blind (it re-points at an existing cache version directory
  without ever re-reading the payload the pointer names) and `install` alone no-ops
  over an already-installed plugin, even against a different version. ⚠ **Uninstall
  failure is NOT treated as fatal** — MEASURED that `claude plugin uninstall` exits 1
  against a plugin that is not currently installed, which is exactly the state a
  PREVIOUSLY FAILED install leaves; treating it as fatal would make the operator's
  natural recovery move (re-run `just activate`) dead-end permanently at the first
  step. The gate on the install is the postcheck below, not this exit code. ⚠ **The postcheck
  ranges over the cache and the installed record, which are not what a session loads its
  agents, skills, hooks or binaries from**; what it protects is the rules copy and the
  installed-and-enabled state. To see what a new session loads, read `Read from:` in
  `claude plugin list`. It then
  verifies falsifiably: the cache tree matches the deployed payload byte-for-byte
  INCLUDING FILE MODE (a bytes-only compare misses a lost executable bit on
  `bin/puck`/`bin/brain`), `enabledPlugins["puck@mnemra"]` is `true`, and the
  `installPath` recorded in `installed_plugins.json` names the version just activated —
  before copying rules from the CACHE TREE the postcheck above just proved
  byte-identical to the deployed payload (not by re-reading the deploy root a second
  time — `activate` has no mutual exclusion with `deploy` or `deploy-prune`. `deploy`
  itself no longer prunes (`#3538`), but a concurrent `deploy-prune` in another worktree
  could otherwise reclaim the deploy-root payload between preflight and this copy step).
  Counts the copied rule files and refuses outright on a ZERO
  count — no override, unlike an opt-in removal gate (`activate` carries no
  `ALLOW_REMOVALS`-style flag; #3322 names the omission), though this only
  catches the worst case: a rules directory emptying itself entirely. Guard
  and postcheck logic live in
  `scripts/activate_verify.py`, hermetically tested by `scripts/test-activate-verify.py`
  (runs under `just ci-plugin`); `just test-activate-sandbox` (NOT part of `just ci`)
  additionally exercises the identical logic against a real, disposable sandbox
  marketplace via the live `claude` CLI, since the guard's real happy path cannot be
  exercised before the cutover below.

## The cutover mechanism — measured 2026-08-16 (probe on `#3322`)

⛔ **THE CUTOVER MECHANISM, MEASURED 2026-08-16 (probe on `#3322`): it is ONE field in
ONE file.** Repointing `mnemra` at `~/work/deploy` means editing `installLocation` in
`~/.claude/plugins/known_marketplaces.json` — that field, and only that field, is what
the CLI actually resolves a marketplace from. `source.path` in that same file, and
`settings.json`, both lose the resolution race and **nothing reconciles a
divergence**: editing either of those persists looking correct while the CLI resolves
somewhere else entirely. No `claude plugin marketplace update` step is needed
afterward — a directory source reads its manifest live, structurally confirmed by no
`~/.claude/plugins/marketplaces/<name>` directory ever being created for one. The
cutover was performed by hand on 2026-08-16, setting **both** `installLocation` and
`source.path` (plus the inert third copy in `settings.json`) so no divergence is left
behind. No recipe takes it, and none needs to again.

`activate`'s first guard reads this field: it refuses unless `installLocation` for
`mnemra` in `~/.claude/plugins/known_marketplaces.json` resolves to `~/work/deploy`
(see `just activate` above).
