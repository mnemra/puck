# puck — project instructions

Home of Puck's harness tooling: a Claude Code plugin and the `puck` binary it runs. A CLI folds in
as a `puck` subcommand (D16) rather than shipping as a standalone binary. Run `puck --help` for what
has landed. The repository is published at `github.com/prmanahan/puck`.

Sections marked **maintainer's machine** depend on tools and paths only the maintainer has. A
contributor, or an agent working for one, does not follow them.

⛔ **History starts at an import commit: `git blame`, `git log` and `git log -S` give no
provenance older than it.** They answer confidently rather than erroring, so do not conclude from
them when a line or a rule originated.

**Nothing adds a `Co-Authored-By` trailer for you.** An agent includes it in the commit it writes,
and no session URL.

## Read this before treating anything here as settled

The working method itself is under construction, and false starts are expected.

- **A half-built or self-contradictory state is expected, not a defect.** Don't "fix" an
  inconsistency outside your task. Report it (a lead files a task). Ask the maintainer only
  when fixing it or leaving it would meet one of the three tests in `puck-resident` rule 2. An
  interim scaffold that declares itself interim is doing its job.
- **Abandoning an approach is a normal outcome.** Say plainly when something didn't work.

## What this is for, and where it is going

**The goal is production-grade output, and canon defines what that means.** Canon ships as plugin
data. Its content is not the problem; adherence is, and canon as always-loaded prose does not
produce it.

**The architecture: canon is the source and COMPILES into four targets** — **prose** (an
always-loaded rule), **mechanical** (a hook, a script, a `just ci` gate, or a `puck` subcommand),
**skill**, **agent**. Those four are the plugin's own component types, so a routing decision is
checkable against the tree. A fifth outcome, **none**, is nameable on purpose: some items have no
agent-facing form. The compile is the live delivery plan.

`/brief`, `/build` and `/verify-work` ship as interim skills (`plugin-public/skills/brief/`,
`plugin-public/skills/build/`, `plugin-public/skills/verify-work/`); each is regenerated after the
compile.

The current position is in the `brain` session carrier's `POSITION` section (maintainer's machine).
Nothing here needs `brain` to change the code.

## Agent definitions carry no project facts

A dispatched subagent starts in the parent session's working directory and inherits that
directory's project instructions, so run a session from the root of the repository it works on.
Project facts belong in that repository's `CLAUDE.md` or its project skills, not in an agent
definition. Move a fact out of a definition only once a `CLAUDE.md` carries it. The five places a
rule can live, by who each reaches: agent definition (craft only) · skill (agents that preload it) ·
`~/.claude/rules/` (the main session too) · the project's `CLAUDE.md` (that repository) · nowhere.

## Canon — the rules live in the plugin, not in this file

Cross-project disciplines ship as `plugin-public/rules/**` and install into `~/.claude/rules/`,
where the harness loads them as global instructions reaching every project. **This file does not
restate them.** The set:

| File | Rule |
|---|---|
| `puck-guarantee-by-mechanism` | enforce a guarantee with something that fails loudly, never a convention |
| `puck-check-covers-the-claim` | draw no conclusion wider than what the check ranged over |
| `puck-preserve-decision-space` | keep an open decision open; keep rejected alternatives |
| `puck-trustworthy-signal` | a signal means what it reports, or it is a defect to fix |
| `puck-security-layered` | security composes by layer; a control is software and fails closed |
| `puck-least-authority` | hold the minimum standing authority the role requires |
| `puck-agent-primary-source` | source artifacts are written for the agents that read them |
| `puck-repo-is-the-boundary` | the repo bounds the context and the writes; cross-repo need is a filed task |
| `puck-worktrees` | all code work happens in a worktree, cut through the harness's own mechanism; the lifetime and verify-order bullets live in Puck's `<orchestration>` |
| `puck-architecture-values` | the seventeen standing values, weighed as a set |
| `puck-resident` | four always-resident rules: label what you know, raise what is not yours, re-verify, state the check's range |
| `puck-brain-cli` | brain is the record; load `brain-cli` before any flag |

They load only where the plugin is installed and activated; without that they are absent and
**nothing reports it**.

**Lead-only text stays out of these rules**, which load for every dispatched agent.
`plugin-public/agents/Puck.md` holds it.

**A rule that is not in force stays outside `plugin-public/rules/`**: `just activate` finds
`puck-*.md` recursively, so a subdirectory there would still install it.

## Layout

| Directory | What it is |
|---|---|
| `cmd/` | Rust binaries — `puck`, plus the gate's check tools. One directory per binary. |
| `libs/` | Rust library crates. |
| `plugin-public/` | **SOURCE.** Everything that ships in the plugin — agents, skills, commands, `rules/`, `canon/`, hooks, scripts. A private component does not belong here; it lives in a user-level repository outside the plugin. |
| `plugin/` | **BUILD OUTPUT, gitignored.** `plugin-public/` plus `bin/`, rebuilt by `just stage-plugin`. Never edit it; edits are destroyed silently. |
| `docs/` | `specs/`, `harness/` and the risk register (`src/adrs/`). |
| `scripts/` | Plugin validation and the gate's helper scripts. |
| `tests/edge/` | Black-box edge tests. `just ci` does not run them; each file's docstring says how. |
| `docker/` | Container definitions, including `testbed/`. |
| `.github/` | The CI and CodeQL workflows and Dependabot's configuration. |
| `.claude/skills/` | Project skills, not shipped: `deploy`. |
| `scratch/` | Working files (`D-ScratchFileHandling`), absent until a branch needs one. Committed on the work branch, never gitignored, and never on `main` (`cmd/check-scratch-clean` gates that). Before the branch is pushed, each file is promoted to where it is kept or removed. The harness's session scratchpad holds disposables only; a file there that a commit or durable document cites moves into `scratch/`. |

⛔ **A plugin-shipped agent or skill must be SELF-CONTAINED: its text may not depend on anyone's
`brain` data, neither files nor paths.** It may call the `brain` tool, which ships with the plugin.
Reference documents it depends on are vendored into the skill's own `references/`, moved rather
than copied where possible, and the step that needs one names the read: a `references/` file is not
auto-loaded.

**Canon lives in `plugin-public/canon/`** — `architecture-principles.md`, `architecture-values.md`,
`constraint-edges.md` (the principle→value register). It ships as plugin data, so an agent, skill
or command resolves it at `${CLAUDE_PLUGIN_ROOT}/canon/`. `plugin-public/rules/**` carries the
subset delivered as prose; a partial rule set is expected while the compile is in progress. A
`Canon: P-Xxx` footer on a shipped rule names an item in `architecture-principles.md`; nothing
checks that automatically.

### Roster wiring

The surfaces the `agent-roster` skill asks a hire, rename or retirement to update here:

| Surface | Update when |
|---|---|
| `plugin-public/agents/<Name>.md` | always. Everything there ships publicly. Edit source, never `plugin/`. |
| `REVIEWERS` in `cmd/puck/hook_review.rs` | when a role that only reviews is added or removed — the `review-model-guard` hook denies such a dispatch with no `model`. A reviewer defined outside this plugin (`Margin`, user-level) also goes in `OUT_OF_TREE_REVIEWERS` beside it. |
| any skill or command naming a role or agent; `SESSION_AGENT_STEM` in `cmd/puck/session_agent.rs` (`"Puck"`) | when the change moves the role, or the surface hard-codes the old name |

`puck plugin check-roster` checks that `puck:<name>` and `subagent_type` strings resolve to a
definition. A user-level skill such as `no-ai-writing`, or agent such as `Margin`, is outside the
plugin and not on this list; without it installed, skip the mention. Agent memory is
`.claude/agent-memory/puck-<Name>/` in the repository the agent ran in (gitignored here); Puck is
`memory: user`.

### No crate-level `src/`

There is no `src/` directory anywhere in `cmd/` or `libs/`:

```
cmd/<binary>/main.rs           # NOT cmd/<binary>/src/main.rs
libs/<crate>/<crate_name>.rs   # NOT libs/<crate>/src/lib.rs
```

Each crate's `Cargo.toml` declares the path. A path built on the standard Cargo layout matches
**zero files** and nothing errors. Workspace members are listed in the root `Cargo.toml`; adding a
crate means a directory with a `Cargo.toml` (`[lints] workspace = true`), an entrypoint file, and
an entry in that list.

## Remote and merge posture

- **`main` is the trunk and the only long-lived branch.** Work happens on short-lived branches in
  worktrees.
- **A change reaches `main` by pull request and a rebase merge**, with five required checks green:
  `rust (just ci-rust)`, `repo (just ci-repo)`, `case-insensitive (macos)`, `audit`, `deny`. No
  direct landing on `main` and no force-push. A CodeQL workflow also runs on pull requests.
- **One delivery, one commit.** Squash work-in-progress commits on the branch before opening the
  pull request; separate deliveries stay separate commits.
- **The procedure** is the `merge` skill's GitHub case,
  `plugin-public/skills/merge/references/case-2-github.md`. `puck merge land` and
  `puck merge delete-branch` refuse a repository with a GitHub remote, so every step is by hand.
- **The commit message carries the task number**, as `#` followed by the number, and says why.
  Without a `brain` tracker, use the GitHub issue number the change answers; with no issue, open
  one. **Nothing enforces this on GitHub**: the number check lives in `puck merge land`, which
  does not run here.
- **A landed change is undone by a revert pull request.** Never reset or rewrite `main`.
- **Dependencies:** Dependabot proposes weekly updates for cargo and GitHub Actions; a manual one
  is `cargo update -p <crate>`.

## Secret hooks

`.githooks/` holds a regex secret check: `pre-commit` over the added lines of the staged diff,
`commit-msg` over the message, one pattern table (`secret-patterns.sh`). A refusal names the
pattern and never prints the match.

- **Off until `just install-hooks`**, once per clone. `core.hooksPath` is shared by every worktree
  of a clone. A `just ci` run that is not
  `SKIPPED` fails without it.
- **A best-effort local layer.** The table is a closed list of key families
  (`SECURITY.md`, "Secret detection") with no entropy scan. `--no-verify` skips the hooks and
  `puck merge land` does not run them. On GitHub, push protection is the server-side layer.
- **The only exemption is AWS's documentation example key.** ⛔ Do not add another, whatever trips:
  stop and report it.
- They are POSIX shell, shared in shape with the `brain` repository and copied, not linked.

## What checks a change

```
just ci
```

`just ci` is the full gate. **GitHub runs less than it does:**

| Check | `just ci` | GitHub |
|---|---|---|
| format, clippy, Rust tests | all of them (`ci-rust`) | `ci-rust-hosted`: without the tests that need a real `brain`, which it lists as ignored and counts. It runs on Linux, which also ignores the case-insensitive-filesystem tests; the `case-insensitive (macos)` job runs those |
| `cargo deny check` | yes | the `deny` job |
| repository and plugin-source checks, secret-hook tests (`ci-repo`) | yes | yes |
| `cargo audit` | no | the `audit` job |
| CodeQL | no | the CodeQL workflow |
| `ci-plugin` (manifest validation, plugin hook and script tests), `verify-smoke`, `puck floor check`, the hook install check | yes | **no** |

So a green pull request is not a green `just ci`.

**`just ci` needs a `brain` checkout.** `brain` is built in its own repository, and the binary this
repository tests and ships is copied from that checkout's `dist/` (default
`~/work/projects/brain`; `PUCK_BRAIN_DIR` names another, as an absolute path to an existing
directory, and an invalid value is refused). `scripts/brain_dir.py` is its one reader and
`scripts/brain-dist-check` verifies the pair. **Without one, run `just ci-rust-hosted`,
`just ci-repo` and `cargo deny check`, and say in the pull request that `just ci` did not run.**

The full gate also needs `just`, `uv`, `python3`, the `claude` CLI, `cargo-deny` and
`cargo-cyclonedx`.

`just ci` first runs `scripts/ci_skip.py`: when every changed path is on `.ci-skip-paths` (read from
`main`; a change to that file always runs the gate) it prints `SKIPPED` with the paths and stops.
Otherwise it prints `RUN <reason>` and runs `ci-full` (`ci-rust`, `ci-repo`, `ci-plugin`,
`verify-smoke`), then `puck floor check`, which exits 1 on a RED and 2 on UNDECIDED, then
`scripts/check-hooks-installed.sh`. `SKIPPED` is
not a pass. Any doubt is `RUN`. Nothing checks that a listed path is still unread by the gate.
`secret-scan` is decided but not built: it prints `FLOOR secret-scan HELD` and checks nothing.
No narrower recipe substitutes for `just ci`, and `ci-full` must never enforce less than a recipe
it depends on. Run it in the worktree before pushing.

⛔ **Read what `ci` reported, not only its exit status.** `just ci | tail -4` exits with `tail`'s
status, so a failing gate reads as success:

```
out=$(mktemp); just ci >"$out" 2>&1; echo "EXIT: $?"
```

**Disk.** Recipes that run cargo or docker start with `ci-preflight`
(`scripts/disk_preflight.py`): under 6 GB free on the target directory's volume it fails (exit 1;
a measurement error exits 2), with no override. It is read once per build, so builds started
together can still fill the disk. The plugin's `SubagentStop` hook
`puck hook reclaim-agent-target` deletes a finished agent worktree's cargo `target/`; its limits are
in the module doc of `cmd/puck/hook_reclaim.rs`.

**`ci-plugin` stages itself**: it depends on `stage-plugin`, so the plugin checks read a `plugin/`
rebuilt from the current source.

## Maintainer's machine

Skip this section unless you are the maintainer or an agent in the maintainer's session.

### After a merge

The maintainer runs `just ci` on `main`, because GitHub does not run the whole gate. It restages
`plugin/`, so two sessions on one checkout run it one at a time.

### Claude Code upstream review

Reviewing what a Claude Code release changed belongs to **this repository's main-checkout session
only**. The `puck upstream drift` SessionStart hook (`plugin-public/hooks/hooks.json`, pinned by
`scripts/check-project-hooks.py`) speaks only in a git work tree whose
`plugin-public/.claude-plugin/plugin.json` names `puck`, and a linked worktree gets a pointer line
instead. A contributor who sees the notice leaves it alone and does not run `ack`.

When a session starts with the drift notice:

1. `puck upstream delta`, then read the delta file it names **whole**, not the printed index.
2. Triage each entry against canon, this `CLAUDE.md`, the skills and the agent definitions; a
   `hooks.md` change to the exit-code or decision-control tables means re-checking `CANNOT_DENY` in
   `cmd/puck/gate.rs`.
3. File a task for anything affected, quoting the entry whole with its version heading. Also
   re-check `security-ai-llm`'s pinned editions (its `<freshness>` block) against the current OWASP
   LLM, Agentic and Agentic Skills lists, MCP specification revision and MITRE ATLAS data; a newer
   one is a task.
4. `puck upstream ack <version> --note "<what was done>"` (the note is capped at 200 bytes).

The stamp (`~/.claude/puck/upstream/reviewed.json`) is global. `ack` records the repository it ran
in and `drift` here prints an `ORIGIN` line for one not made here; clear it by re-reviewing and
running `ack` from this repository.

### Deploy and release

`just package` → `just deploy` → `just activate` → restart. **Load the `deploy` skill**
(`.claude/skills/deploy/SKILL.md`) before any step, and before ending a session: the blockers, the
version-bump order and the rollback path are there. **Ending a session here includes deploying
whenever you can**; name the blocker if you cannot. Everything must be landed first, because work
left on a branch deploys with no error.

- **Read `docs/harness/deploy-mechanism.md` before editing `scripts/deploy_prune.py`,
  `scripts/activate_verify.py` or `scripts/marketplace_source.py`.**
- **Bump the version in `plugin-public/.claude-plugin/plugin.json`, never in the built copy.**
  `claude plugin update` at an unchanged version exits successfully and installs nothing.
- **An edit to source changes nothing until the chain has run and sessions restart.** A session
  runs `~/work/deploy/puck-<version>/plugin/` plus the rules `activate` copied into
  `~/.claude/rules/`, not the working tree. `just deploy` alone already switches new sessions to
  the new agents, skills, hooks and binaries; the rules stay old until `just activate`.
- **Invoke binaries by absolute path** in recipes and scheduled jobs; use `which -a`, never
  `which`.

## Per-repo gotchas

- **Toolchain is pinned** in `rust-toolchain.toml` (`1.94.1`); `rust-version` in `Cargo.toml` says
  `1.94`.
- **Suppressions are `#[expect(..., reason = "...")]`, not `#[allow(...)]`**, which fails the
  clippy set the workspace runs under `-D warnings`.
- **`.cargo/config.toml` wires in `lld`** on `x86_64-unknown-linux-gnu` and `x86_64-apple-darwin`
  (and `clang` as the Linux linker); without them the link fails. Setting `RUSTFLAGS`, as CI does,
  replaces those flags.
- **`Cargo.lock` is committed**: the workspace ships binaries.
- Test code gets a looser lint bar through root `clippy.toml`, only under `--all-targets`.
