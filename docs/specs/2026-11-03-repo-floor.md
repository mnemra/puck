---
status: draft
drafted_at: 2026-11-03
feature: repo-floor
stakes: medium
---

# Feature: `puck floor check` turns a repository's gate red on a missing `CLAUDE.md`, a silently skipped hook or no smoke gate, and each repository owns a smoke gate that spawns what it ships

> **Spec for:** `#4531` (parent `#4522`), rows PR-16 and PR-1's gate half. **Weight:** short spec.
> **No Frame document.** The closed world is: PR-1, PR-16 and §1B of
> a process review (not in this repository); `brain task get 4525`, whose
> description holds Peter's words on what running means; canon
> `plugin-public/canon/principles/P-IncrementalSlicing.md`, `P-GuaranteeByMechanism.md`,
> `P-SecurityLayered.md`, `P-TrustworthySignal.md`, `P-CheckCoversTheClaim.md`, `P-Defer.md`.
> `G-0002` and `G-0006` are the maintainer's decision records, not in this repository.
> **Built:** the `CLAUDE.md` check, the hooks check, the smoke gate. **Not built:** the secret-scan check;
> the verb prints it HELD. The split is the lead's call, recorded below.

## Requirements

A check line is `FLOOR <check> <PASS|RED|UNDECIDED|DECLARED|HELD> <reason-id|-> <detail>`. Hook names are a
closed constant of the `githooks(5)` list. The number R4 is not used; the others stay, as reviews cite them.

- **R1.** `puck floor check [--no-runnable <reason>]` reports each check and changes nothing. *Anchors:
  P-GuaranteeByMechanism, "a mechanism that fails loudly"; P-SecurityLayered, "a control that errors denies".*
  - [ ] Lines print in the order `claude-md`, `hooks`, `secret-scan`, `smoke`. `secret-scan` always prints
    HELD, `not checked`, and counts nowhere. Last comes `GATE floor-partial <PASS|FAIL> red=<n> undecided=<n>
    declared=<n> held=secret-scan`: FAIL on any RED or UNDECIDED, else PASS.
  - [ ] Exit 0 on PASS, 1 on any RED, 2 on UNDECIDED with no RED. A check's own failure is its UNDECIDED.
    Outside a work tree, or with `git` unrunnable, each of the three reads UNDECIDED `not-a-repo`.
  - [ ] It spawns only `git`, running no hook and no recipe: a fixture's `git status --porcelain`, config and
    object count are unchanged. Printed fields escape control characters and tracked paths come from
    `ls-files -z`: a tracked name holding a newline prints on one line.
- **R2.** `claude-md` passes on a tracked, non-empty `CLAUDE.md` at the git toplevel. *Anchors:
  V-DualAudience, "Durable artifacts are written to be read cold"; PR-16.*
  - [ ] Absent, untracked, empty or only in a subdirectory: RED `no-claude-md`.
- **R3.** `hooks` goes red when git would silently skip a hook, keyed on hook names. *Anchors:
  P-CheckCoversTheClaim, "Key the check on the attribute"; P-GuaranteeByMechanism.*
  - [ ] The effective dir is `git rev-parse --git-path hooks` from the toplevel, absolute. A configured
    `core.hooksPath` naming no directory: RED `hooks-dir-missing`, printing it.
  - [ ] A hook-named entry there this user cannot execute, or a tracked hook-named file there or in the
    toplevel `.githooks/` with index mode other than 100755: RED `hook-not-executable`, printing the path.
  - [ ] A fixture of three hook-named entries reds on `commit-msg` at 100644 alone; the same fixture with `commit-msg` at 100755 passes. A non-hook
    name at 100644 never fires. PASS detail holds `checked=<n>`, the hook-named entries read, 0 included.
  - [ ] A tracked executable hook-named file under the toplevel `.githooks/` with no executable same-named
    entry in the effective dir: RED `hook-not-wired`, printing the path. That is a fresh clone, whose
    `core.hooksPath` is local state. A file already RED `hook-not-executable` is not also reported. (Lead
    decision, `#4548` fix round.)
- **R5.** `smoke` passes on a non-stub `verify-smoke` the gate reaches, by **The smoke read** below, spawning
  nothing. *Anchors: P-IncrementalSlicing, "A per-repository gate".*
  - [ ] Without `--no-runnable`, first match wins. No justfile: RED `no-justfile`. No recipe: RED
    `no-smoke-recipe`. Stub: RED `smoke-stub`. Not reached: RED `smoke-not-in-gate`, printing the root. Else
    PASS, detail holding `recipe reached, not run`. A column-0 `import` or `mod` turns no-recipe and
    not-reached into UNDECIDED `smoke-undecided`; the word in a comment or body does not.
  - [ ] S-4's fixtures each give the stated outcome.
- **R6.** A repository with no entry point says so at the call site, on every run. *Anchors:
  P-TrustworthySignal; PR-1, "A pure library's runnable is a downstream example".*
  - [ ] `--no-runnable "<reason>"` prints `FLOOR smoke DECLARED no-runnable <reason>`, counted in `declared`.
    A blank reason is a usage error. With a build manifest (`Cargo.toml`, `package.json`, `go.mod` or `pyproject.toml`) tracked at any depth: RED `runnable-has-manifest`.
- **R7.** An adopting repo proves its gate by seeded reds. *Anchors: P-IncrementalSlicing, IS4, IS5; `#4525`,
  Peter: "as we add features we should have tests that test the feature in context of the executable".*
  - [ ] Its `verify-smoke` meets **Smoke gate** below. On an unlanded branch, seed the entry point. At the
    walking skeleton: a stub exiting 1. Past it: the main command's handler, help still working, once exiting
    1 and once exiting 0 silently.
  - [ ] Each seeded run of the gate exits non-zero, every earlier recipe green, the failure naming
    `verify-smoke`: `just`'s failure line, or under `[no-exit-message]` the recipe's own `GATE` FAIL line. The
    adopting task's row carries the SHA and that line.
- **R8.** This repo ships a smoke gate now; `ci` calls the verb. *Anchors: P-IncrementalSlicing; V-Dogfooding.*
  - [ ] `ci` lists `verify-smoke` after `ci-plugin`, so after `stage-plugin`, and holds
    `./plugin/bin/puck floor check`. The recipe takes the binaries as parameters, defaulting to `plugin/bin`,
    with no `stage-plugin` dependency (D-9).
  - [ ] `puck plugin check-frontmatter`, as `ci-repo` calls it, prints `plugin check-frontmatter: ok`. `puck`'s
    main command is `puck merge land`: in a temp repo with a branch carrying `#1`, under the same empty `HOME`,
    it moves `main` to the branch tip and prints `landed:`. Lint output alone would stay green over a `puck`
    whose real commands are dead.
    `brain --db <temp>`, with `BRAIN_DB_PATH` unset and `HOME` an empty temp dir, migrates, creates a task with
    a marker title, and `task get` prints the marker. Each asserts exit 0. `brain` cannot create its own
    database (`#4549`: `migrate` and `task create` fail "no such table: tasks" on an empty file), so the recipe
    first seeds the pre-migration base schema the way `cmd/brain/tests/integration/migrate_test.rs` does.
  - [ ] Standing `scripts/test-verify-smoke.py`, in `ci-plugin`: a stub exiting 1 and a silent stub exiting 0,
    each in each position with the real partner, four runs, all non-zero; plus stubs that get past the first
    assertion (a `puck` that lints then fails or silently succeeds on `merge land`; a `brain` that passes the
    no-`--db` control and prints nothing), since the first four die at the first assertion and do not show the later
    output facts can go red; the real pair, 0. The `ci` pins accept `@` before the gate line and not `-`, and
    require `ci` to call `verify-smoke` with no arguments. Like
    `scripts/test-ci-plugin-deps.py`, it reads `just --dump` and fails on `verify-smoke` before `ci-plugin`.
- **R9.** Runtime text names both, so a planner finds them. *Anchors: P-IncrementalSlicing, "plan-authoring
  mechanics in the `dev-loop` skill"; PR-1.*
  - [ ] One line of `plugin-public/skills/dev-loop/SKILL.md` holds `puck floor check`, `verify-smoke` and
    `walking skeleton`.

## Data Model

**Smoke gate.** It spawns the built executable, or for a library a downstream example, as a child process, on
real or realistic input, through the entry point a user runs, and asserts a success exit status and one output fact.
Asserting that the main command fails is not smoke. It runs unattended, with a fake credential on a
credential boundary, and against a dry-run or sandboxed target if it could cause an irreversible external effect.

| Surface | The spawned thing |
|---|---|
| CLI | The built binary. Help text is enough only at the walking skeleton; past it, the main command (`puck`: `merge land`). |
| Server | A real process that starts, answers a real request, and stops. |
| Library | A downstream example using only the public API. |
| No build manifest | None: R6. |

Realness past R7's seeds is a review judgment (P-GuaranteeByMechanism: "not over judgment").

**Past the skeleton:** the first feature's landing re-runs R7's main-command seed. **Parked:** nothing computes a first
feature; cadence: code review of that landing, and Peter's retro (P-Defer). A repo already past its skeleton meets the
main-command seed at adoption, so a `--version` recipe passes R5 and fails R7. The gate does not
replace IS5's per-feature test through the entry point.

**The smoke read.** Text only.

- **Justfile:** the nearest **tracked** one from cwd up to the toplevel, so the gate exists in a clone. A file
  on disk only is `no-justfile`. A tracked one that is not a regular file, or cannot be read, is UNDECIDED.
- **Header:** a column-0 line with optional `@`, parameters, quoted defaults and dependencies, any `[attribute]` line
  above. A body is the indented lines after it.
- **Stub:** a non-empty body of only no-op lines, or an empty body with no dependency. After trimming and stripping `@`
  or `-`, a no-op is a comment, shebang, `set`, `echo`, `printf`, `true`, `:`, `exit <n>`, `if true; then`, `else`, `fi` or
  `if true; then echo <words>; fi`. Any other line with `|`, `;`, `&&`, `$(`, `<` or `>` is not one.
- **Walk:** the root is the recipe with a non-comment body line `puck floor check`, any path prefix ignored, else `ci`,
  else `check`. Edges: a dependency; a non-comment body line holding `just <name>`, or `just {{param}}` through the
  parameter's quoted default. Unreached, with a reached `just` line resolving to no name, or no root: `smoke-undecided`.

**Shared and per-repository.**

| Piece | Owner |
|---|---|
| The verb, its predicates, the line format | This repo: `cmd/puck/floor*.rs` |
| The gate line, `verify-smoke`'s body, the `--no-runnable` reason, any hook | Each repository |
| `core.hooksPath` or an installed hook | Each clone; git offers no auto-install |
| How a repo inherits the line; how `puck` reaches a machine without the plugin | **Unruled: `#4476`, `#4472`.** This spec writes nothing there. A new project's template is `#4536`, `#4537` |

**Adoption, when a repository is next touched:** the floor line sits in the body of the recipe its local gate runs, not a
helper, since the walk roots there; at the walking skeleton on a new project, with no line during the standup window. A
repo with no justfile gains one (`G-0002`). Add `verify-smoke`, then run R7's seeds. **Where a hosted runner calls that
recipe**, add `gate-local: <that recipe>` with the line in its body; developers run it, and the runner's recipe
stays free of `puck`. A public repo's line is undecided. Writing to another repository is a filed task.

## Scenarios

- **S-1.** Given a tracked `commit-msg` at 100644 under `core.hooksPath`, then `git commit` in that fixture exits 0 and the check reds `hook-not-executable`, exit 1, `GATE floor-partial FAIL`. (R3)
- **S-2.** Given `core.hooksPath` naming an absent directory, then RED `hooks-dir-missing`. Given a tree meeting all three checks and no hook at all, then PASS, with `FLOOR secret-scan HELD` and `held=secret-scan` printed. (R1, R3)
- **S-3.** Given `verify-smoke` running only `--help`, past the skeleton: R5 passes it, and R7's main-command seeds leave the gate green, so that adoption is not done. Asserting the handler's success: both seeds red. (R5, R7)
- **S-4.** Fixtures for **The smoke read**. Found: `[no-exit-message]` over `verify-smoke a='x:y' b="z": dep`. Stubs: `28c3e9c`'s text, `if true; then echo PASS; fi`, an empty body with no dependency. Not stubs: `echo ok | target/x`, `echo $(target/x --go)`, an empty body with a dependency. PASS: `just {{chain}}` through the parameter's quoted default, and `@just verify-smoke` under `[no-exit-message]`. RED `smoke-not-in-gate`: an uncalled recipe, and one named only in a comment. UNDECIDED `smoke-undecided`: `just {{chain}}` with no default; a column-0 `mod` and no recipe. RED `no-smoke-recipe`: `import` only in a comment or a python body. (R5)

## Out of scope

- Rollout. Existing projects adopt when touched. **Parked:** nothing detects a touch; the per-repo tasks `#4525` asks for carry it; cadence: the lead reads them at each retro pass and at `#4533` (P-Defer).
- IS4's middle commits. `just ci` runs at the tip and `--as-is` lands middle commits unchecked, so this gate does not prove every commit runs. `#4526`'s required single-commit check closes it. **Parked:** nothing fires it from here; cadence: the lead's `#4531` step review.
- A machine or runner with no `puck`. **Self-announcing:** the gate line exits 127, so no detector (P-Defer).
- PR-16's other cases: `#4100`, `#4458`, a crate fix crossing repos. PR-1's other measures read on the next new project.
- The carrier work in `#4528`; R9 is one line beside it.

## Acceptance on real data

1. `just ci`, with process-boundary tests over a copied `puck` against fixture repos, covering S-1 to S-4 and each reason id. At the change stage, `git diff main...HEAD -- Cargo.lock` is empty.
2. **Real runs, read-only on the source,** over the registered repositories, each RED and UNDECIDED read
   true or false. A false one is fixed before landing, never rerun (P-TrustworthySignal). The range is one
   machine's checkouts; a second contributor's clone and a hosted runner are outside it.
3. A security-lens read at the change stage (control-integrity skill). No threat model: no new network, credential or egress path, no hook executed, and it is not a boundary.

**Revert signal.** A false red is logged `--action incident`, summary opening `floor-false-red:`; `puck retro` puts that row in READ FIRST (`cmd/puck/retro_trig.rs:57`). **Countable:** those rows. Nothing counts runs, so PR-16's "rate" has no denominator here, and the review sets no threshold, so none is set. **Parked:** that a red is false is a judgment nothing computes; cadence: Peter's retro pass. UNDECIDED reads from the `GATE` line, since a usage error also exits 2.

## Decisions of note

- **D-4, smoke is reached, proved by seeded reds.** A text walk, so the verb stays read-only and handles `just {{chain}}`. **Rejected:** presence only, the form at `3d2e1c0`, under which a repo passes with nothing running (Cerberus); `just --dump`'s graph, which misses body calls; running the recipe, which nests a build and, in `mnemra-core`, embedded Postgres in every gate; a stub-binary parameter on every repo's recipe, which rewrites the model gate. **Costs, stated:** an `echo just x` counts as an edge, and a recipe that stops spawning stays green here. *Anchors: P-GuaranteeByMechanism, "not over judgment"; P-CheckCoversTheClaim.*
- **D-5, recipe name.** `verify-smoke`, from `G-0002`; the only smoke name in the sample. *Anchors: V-Consistency.*
- **D-6, a verb here, not a copy per repo.** **Rejected:** per-repo scripts, which `#4472` argues against; building it in a separate tooling project now, whose delivery form is not ruled. The contract is the verb's lines and exit codes, so that project can wrap or move it. *Anchors: PR-16, surface "`puck` subcommand"; `#4472`, Peter: "Each repo shouldn't have to figure out how to build".*
- **D-7, no-runnable at the call site.** **Rejected:** a config file, one more parser; a silent skip with no manifest, which hides the exemption; detecting kind, which guesses (a library and a CLI share a manifest). *Anchors: P-TrustworthySignal, "an omission would leave something unchecked".*
- **D-8, exit codes.** 1 and 2, as the sibling check verbs. **Rejected:** a unique code for UNDECIDED, which breaks that convention to count what the `GATE` line already prints. *Anchors: V-Consistency.*
- **D-9, R8's binaries.** `plugin/bin`, what ships, after `ci-plugin` has staged it. **Rejected:** `target/debug`, not what ships; a `stage-plugin` dependency, since stub runs would restage `plugin/` mid-`ci`. *Anchors: P-IncrementalSlicing, "the shipped entry point".*

## Decided by the lead, not ruled by Peter

- **LD-1, the split.** The lead, on Warden's and Cerberus's reviews: build the `CLAUDE.md` check, the hooks check and the smoke gate, which is what Peter values most; leave the secret-scan check unbuilt, printed HELD. **Rejected:** building all four. **Consequence:** PR-16's "worked if" waits on that check.
- **LD-2, the aggregate.** `GATE floor` becomes `GATE floor-partial`, with `held=secret-scan` printed (Warden M3): a repo with no scan must not read as passing a floor. It is renamed when the secret-scan check lands or is dropped.
