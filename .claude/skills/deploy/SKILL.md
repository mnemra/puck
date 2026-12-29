---
name: deploy
description: Load before `just package`, `just deploy`, `just deploy-prune` or `just activate`, before ending a session in this repository (ending includes deploying), and when asked why a change is not live, which binary a session runs, or how to roll back. The deploy chain, its measured traps and the blockers that stop it. Lead-only; project skill for puck.
---

<deploy>

**Crates: none.** `workspace.package.publish = false`; no release or tag automation.

**The plugin: constantly — and it is a chain, not one recipe.** The chain, and deploying at the end
of a session, are the maintainer's.

`just package` → `just deploy` → `just activate` → **restart**.

</deploy>

<blockers>

⚠ **"If you can" has real blockers — name the one that stopped you rather
than skipping quietly:**
- `package` refuses off `main` or on a dirty tree, and refuses when
  `~/work/releases/puck-<version>.zip` already exists.
- `package` refuses unless brain's `dist/` is built from brain's `main` tip
  (`scripts/brain-source-check`; it also wants the brain checkout's `HEAD` at that tip and its tree
  clean). The fix is a green `just ci` on `main` in the brain checkout.
- ⚠ **Brain's `main` changes only by a merged pull request, so pull before that `just ci`:**
  `git -C ~/work/projects/brain pull --ff-only`, then `just ci` there. `brain-source-check` reads
  the local `main` only, so **a clone that was never pulled passes and ships the older brain**,
  silently.
- **Everything must be landed FIRST:** merged by pull request and pulled into local `main`, which
  is what `package` builds. `package` bumps the manifest *after* cutting, which leaves the primary
  dirty on `main`. So the order is: land everything → deploy → land the bump. Deploying with work
  still on a branch strands it outside the artifact.
- A red `just ci` is a stop. Deploying an unverified tree is worse than not deploying.
- A plugin that drops an agent or skill now held in the user-level repository
  deploys only after `just install` has run and `just check` is clean in the user-level
  repository that holds it: deployed first, it is installed nowhere.

⛔ **The bump that `package` leaves behind is itself work to land**, and it cannot
be committed on `main`. Make the identical edit on a branch, discard the primary's copy,
and land it by pull request. The tracker holds the open work to have the recipe do this.

</blockers>

<recipes>

```
just package [bump]        # main, clean tree — build ~/work/releases/puck-<version>.zip (+.sha256)
just deploy [version]      # unzip a chosen artifact (latest by default) into its own
                            #   versioned directory under ~/work/deploy, and repoint that
                            #   root's marketplace.json at it — does NOT prune
just deploy-prune [keep]   # DELIBERATE, separate reclaim step — retains the `keep` most
                            #   recent versioned directories (default 5, set by Peter,
                            #   not a guess — count-only retention, no separate
                            #   rollback lever) plus whichever one the pointer currently
                            #   names; run only when an operator has judged it
                            #   safe (see <path> below)
just activate               # uninstall+reinstall puck@mnemra FROM ~/work/deploy — refuses
                            #   unless mnemra already resolves there (see <zip-flow> below)
```

- **`just package`** refuses off `main` or on a dirty tree: an artifact built
  off a branch or from an uncommitted change is not reproducible from a
  commit. It stages and zips **both** `.claude-plugin/` and `plugin/` into the
  archive — the marketplace manifest has to sit at the zip root or the archive
  has no plugin to resolve `./plugin` against. Old zips are never deleted;
  **keeping them is the rollback mechanism**.
  - ⭐ **The manifest names the version being cut right now, not the last one.**
    `package` cuts the declared version and bumps
    `plugin-public/.claude-plugin/plugin.json` **afterwards**, so every commit landed
    while the manifest reads X is X's work. ⛔ Matching version numbers do not mean
    source and the deployed plugin match.
  - **A non-patch version is set by EDITING the manifest during development**,
    not by the `bump` argument. The argument advances the manifest *after* the
    cut, so it is a blind guess about work that has not happened yet; `patch` is
    the default for that reason. The edit you make with the change in hand is
    the real lever.
  - ⛔ **`package` REFUSES when `~/work/releases/puck-<version>.zip` already
    exists.** A run whose bump did not land leaves the manifest on a cut version, and
    overwriting that zip would destroy the rollback path.
  - ⚠ **The bump must stay AFTER `just stage-plugin`.** `plugin/` copies the
    manifest, and `deploy` treats the payload's own `plugin.json` as the version
    authority — so bumping first would seal the *next* version inside *this*
    artifact, and that mismatch is consumed as truth rather than caught.
- ⛔ **Read `docs/harness/deploy-mechanism.md` before editing `scripts/deploy_prune.py`,
  `scripts/activate_verify.py`, `scripts/marketplace_source.py`, or the `deploy`,
  `deploy-prune` and `activate` recipes.** Its findings were measured against live behaviour
  and are not recoverable from the code.

</recipes>

<postcheck-limits>

⚠ **`activate`'s own postcheck proves only that the cache matches the deployed
payload under `~/work/deploy`.** No session loads its agents, skills, hooks or binaries from
the cache; `activate` copies the rules out of it. The postcheck cannot tell you a file went missing
upstream — from `plugin-public/` before staging, or from
`plugin/` before `package` zipped it — because a shortened build packages,
deploys, and activates cleanly at every step, each stage agreeing with the one
before it. After any change to the split, diff the built file list against
`git ls-tree -r HEAD --name-only` for the source trees.

⛔ **`claude plugin details` cannot tell you what is installed.** It reads the source
tree and presents it as an inventory under a version heading, so it reports what *would*
install while looking exactly like a report of what did. To see what a new session
loads, run `claude plugin list` and take the directory after `Read from:`. **Diff that directory
against `plugin/` — that is the check that can fail.**

</postcheck-limits>

<path>

⚠ **The PATH entry this plugin contributes is `~/work/deploy/puck-<version>/plugin/bin`**, the
marketplace's directory source, not the versioned cache. It is immutable per deployed version, so
`just stage-plugin` in this working tree does not change the live binary.

⛔ **Never depend on PATH to pick the right binary.** Position decides and position is
invisible. Recipes and scheduled jobs must invoke by absolute path. Use `which -a`, never
`which`.

⛔ **A running session's PATH names one specific versioned directory, and nothing refreshes it
mid-session.** It is pinned at session start to `~/work/deploy/puck-<version>/plugin/bin`.
Removing that directory makes every invocation in that session fail with `127`, so `deploy` does
not prune. Disk is reclaimed only by the separate, deliberate `just deploy-prune [keep]`, run only
when an operator has judged it safe: nothing can detect which directory a live session is pinned to.

</path>

<zip-flow>

⛔ **Editing this repo changes nothing that is running** — not agents, skills, rules or the binary.
The path is `just package` → `just deploy` → `just activate` → **restart**. `package` changes
nothing live.

⛔ **`deploy` alone is live for new sessions.** It repoints the marketplace, and a session started
after it loads that version's agents, skills, hooks and binaries from
`~/work/deploy/puck-<version>/plugin`, activated or not. The rules in `~/.claude/rules` stay on the
old version until `activate`. So "deployed, not activated" is a mixed state, not a safe hold, and
`activate` stays a required step. (Checked on earlier Claude Code versions; may have changed.)
A session already running keeps the version it started with, except the rules in `~/.claude/rules`,
which it can pick up while running. Expect either:

- at once: running sessions may pick up a change there immediately (reported by another session,
  not tested here);
- at compaction: the session reloads them then (from the Claude Code docs, not tested here).

Either way a running session can hold new rules with its old agent definition. So run `activate`
straight after `deploy`.

`activate` **refuses** unless `installLocation` for `mnemra` in
`~/.claude/plugins/known_marketplaces.json` resolves to `~/work/deploy`. That one field decides
where the plugin installs and loads from; `source.path`
there and `settings.json` both lose to it, and nothing reconciles a divergence.

**Rollback** is `just deploy <older-version>` then `just activate`; every zip in
`~/work/releases/` is kept for that. If `activate` itself is broken, use the CLI directly:
`claude plugin install puck@mnemra -s user`.

⚠ `activate`'s checks prove the cache matches the payload and the plugin is enabled. They observe
no session: which version a session runs is visible only in that session, after a restart.

A zip cannot be a local `archive` plugin source: that type is HTTPS-only with loopback blocked.
The install source is the `mnemra` directory source at `~/work/deploy`; the zip is the rollback
artifact.

</zip-flow>
