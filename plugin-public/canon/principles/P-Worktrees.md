---
name: "P-Worktrees"
anchors: ["V-Reversibility", "V-Decomposition"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  All code work happens in a worktree, and there is no size threshold below
  which this stops applying.
  Open it through the harness's own worktree mechanism, never a hand-rolled
  `git worktree add` at a path you chose.
  A worktree lives as long as the work, not as long as the change: landing
  advances the trunk, it does not close the work. Work spanning several
  landings keeps one worktree throughout.
  Commit working files in the worktree while the work is open — teardown
  deletes an ignored file silently, so tracking is the only thing that
  survives it.
  The fence is scoped to the worktree's own repository. It is not a cross-repo
  guard and must not be cited as one.
  The cue is a reason to skip that sounds defensible — most often that a
  check will not run inside the worktree. Work isolated anyway and raise the
  check problem; needing to verify is never a reason to work on the trunk.
---

All code work happens in worktrees. (Anchors V-Reversibility, V-Decomposition.)

**Why.** Worktrees keep main stable while agents work in isolation. They make verification on dirty trees safe. They make parallel dispatch possible. The "no exceptions" rule exists because skipping the worktree on standalone repos rationalizes past the discipline — consistency is what builds the habit, and the habit is what the dispatch model depends on.

**How it shows up.** Every code-modifying dispatch opens a worktree at the start of the workflow, created through the harness's own worktree mechanism — either `isolation: worktree` on the dispatch, or the orchestrator invoking the harness worktree API (`claude --worktree` at launch, `EnterWorktree`/`ExitWorktree`, the `worktree` settings block). Both are harness-managed and both carry the same fence, so choosing between them is a scope decision rather than a posture one. Cleanup follows a known sequence to handle squash-merge gotchas.

**Lifetime is the work's, not the change's.** A worktree is cut when a piece of work opens and removed when that work closes — **not when a branch lands.** Work spanning several landings keeps one worktree across all of them; the branch lands, the trunk advances, the worktree stays and takes more commits. ⛔ Landing advances the trunk; it does not close the work, and teardown is a separate act with its own predicate. ⚠ The failure is cutting a fresh worktree per commit: it fragments in-flight material across trees that are each destroyed at their first landing, and anything not yet committed goes with them silently. Measured 2026-08-25 — four worktrees cut and destroyed for one task, because the procedure that lands a branch also tore it down, so following that procedure correctly produced the fragmentation. ⇒ **Working files are committed in the worktree while the work is open.** That is what makes a persisting worktree safe: `git worktree remove` deletes an *ignored* file with `rc=0` and no refusal, where an *untracked* one makes it refuse, so tracking is the only thing that survives teardown.

The fence is scoped to the worktree's **own repository**: it refuses git operations and writes aimed at that repository's shared checkout, so an agent cannot reach around its worktree into the tree it was isolated from. Measured 2026-08-18 (Claude Code 2.1.234): `git -C <the shared checkout>` and a `Write` to a shared-checkout path are both refused, the seeded file appearing in neither tree — while reads, the shared task tracker's CLI, and the same operations aimed at a *different* repository all pass. Isolation therefore bounds an agent within its own repository without cutting it off from the substrate every dispatch records into.

⚠ **It is not a cross-repo guard, and must not be cited as one.** A worktree-isolated agent can still read, write and run git against a sibling repository; keeping it out of one remains prose, not mechanism. ⚠ A second refusal shape is easy to misread as a boundary and is not one: a command whose paths cannot be *statically verified* before it runs — a shell expansion such as `~`, a variable-indirected path, some compound forms — is refused wherever it points, including at targets that are allowed when written literally.

**Anti-example.** Direct commits to main on any repo. Stashing a working tree, checking out a branch to verify its tests, and stash-popping back — silently lost working-tree deltas have happened this way. Hand-rolling a worktree with `git worktree add <path you chose>` instead of going through the harness mechanism — nothing manages its lifecycle, and entering a hardcoded path triggers a permissions check the harness-native path does not.

