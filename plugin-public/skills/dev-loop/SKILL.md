---
name: dev-loop
description: Load when editing an existing code, config or script file, slicing implementation work into tasks, writing or grading tests against a spec (red phase, assertion strength, mutation reach), designing a component for testability, running a review-and-fix loop, or implementing a spec's validation limits. Covers vertical slicing, test pairing, dependency injection for testability, review convergence, what a gate finding does and does not stop, spec-limit completeness, adding a dependency, and editing within scope — remove only what your own edit orphaned, and match the file's existing style.
---

<slicing>
**Every commit on main builds and, from the walking skeleton on, runs through the shipped entry point** — the built executable, or for a library a downstream example. Each commit of a multi-commit landing counts; commits on an unlanded branch are free. ⚠ Green is not runnable: a test driving a library is not the product running.

**On a from-scratch build the walking skeleton is the plan's first task: a first minimal run.** A server answers a health check; a CLI prints its help text. Until it lands a commit may not run yet and layering is legitimate.

**At the walking skeleton, add a `verify-smoke` recipe to the repository's gate and put `puck floor check` in the gate recipe's body; the check reds a repo whose gate never reaches a non-stub `verify-smoke`, and a seeded stub exiting 1 must turn the gate red before the repo counts as adopted.** A repo with no entry point declares it: `puck floor check --no-runnable "<reason>"`.

**Past the walking skeleton, work lands as vertical slices — thin end-to-end increments, each independently shippable and each carrying a stated binary-observable check.**

- **A feature is wired through the shipped entry point from its first task.** Unwired code is the rare exception: one task of grace, with the wiring task immediately next, listed at plan exit. Longer means a toggle with a test through the shipped entry point from the start, or a recorded layer.
- **Each feature lands with a test that drives it through the shipped entry point on real or realistic input, with a fake credential on a credential boundary.** A library test does not meet this, and neither does a help-text check. ⛔ A test pinning a stub's failure is not coverage of the feature.
- **First real use goes at the earliest task that can bear it, naming what is off** — attended on a credential or data boundary, and on a dry-run or sandboxed target first if it could cause an irreversible external effect.
- A task that leaves nothing newly runnable through the shipped entry point is a **layer**, not a slice, unless it is that one task of grace. A slice with no stated check is unverifiable.
- **A layer is argued in the plan, never defaulted into** — which slice, why it cannot be end-to-end, what the layer buys, its ceiling in tasks. It reaches the maintainer as one line at plan exit, and at its ceiling it is a new exception with a new line. A layer with no plan record is a defect even when the layer was right. It is excused from leaving something newly runnable, never from building and running.
- **No toggle unless a task before the feature's last would expose unfinished behaviour.** Code that runs either way, a finished change, and a refactor whose two states would behave alike get none. A risky change to an always-on path gets one only if the plan states a flip reaches users faster than a rollback.
- **One toggle per thing that goes live together, read at the entry point; on a credential or data boundary, at the guarded code.** Read inside internals only if the change adds no new entry point, replaces what a live path runs, and needs more than one landing.
- **A toggle is a product setting if the spec names who sets it after delivery, otherwise a delivery toggle.** A delivery toggle is removed at the first release with it on, plus one; a product setting, a spec-named kill switch included, carries no removal event. A kill switch no spec names is a delivery toggle, and it goes. A dry-run mode no spec names is a spec gap: raise it, neither add it nor remove it.
- **Where a toggle guards a credential or data boundary, a test through each shipped entry point that reaches the guarded code proves off is off:** at the default the guarded path does not run, and the same test, with a fake credential or fixture data, reaches it with the toggle on. An absent setting reads off; any value not an accepted spelling is an error, the guarded path does not run, and a test proves both.
- **A path that must not ship is compiled out; its proof is its absence from the release artifact.**
- The toggle registry and README check come from the project template; the version-based removal check comes with a project's first real toggle.
- **Refactoring rides inside the slice that motivates it.** A diff touching modules the slice's scope does not motivate is the signal.

⚠ A slice that ships its feature plus an unscoped sweep of adjacent modules looks like diligence and destroys the revert-as-a-unit property the slice exists for.
</slicing>

<tests>
**The implementer writes the unit tests, red then green, and a separate reviewer checks their assertions against the spec.** On a non-trivial surface each test is written from the spec and run red before the code that passes it; on mechanical work — scaffolds, config, simple CRUD, format conversions — the test may follow the code. An unlisted surface is non-trivial.

- **Assertions are spec-derived, not implementation-derived.** A test shaped to what the code returns verifies the code, not the spec; the reviewer reads each assertion against the spec sentence. Prefer a property wherever the spec states an invariant, because a property is hard to game. On critical logic — parsers, validators, security boundaries — the assertion is a property, not a single worked example.
- **Verify red for the *right reason*.** A red phase passes only when the test fails on the behavioural assertion the spec names. A test that errors *before* its assertion runs — un-mocked dependency, setup fault — is a wrong-reason red and is itself a red-phase defect. On a non-trivial surface the implementer commits the failing tests on its worktree branch before the code, and reports *commit · failing assertion*; the reviewer grades that red commit and diffs it against green, never an artifact regenerated afterwards. ⛔ A commit a git hook refuses is reported — the command, the hook's output and "no red commit" — and is never retried by any route that skips, disables, redirects or alters a hook, such as `--no-verify`/`-n`, a `-c` or `GIT_CONFIG_*` override, a hook-skip variable (`HUSKY=0`, `SKIP=`, `LEFTHOOK=0`), or a change to the hook file.
- **Assertions are as strong as the spec mandates, and the test can fail.** Where the spec requires equality, assert equality; a substring, positional or `in` check is weaker than the spec and passes things the spec forbids.
- **Serialize tests that mutate process-global state** — environment variables, process-wide config, shared fixtures. They pass single-threaded and flake under a parallel runner.
- **No hardcoded secrets in tests**, including fixtures, including where not exploitable. Fix the smell; never filter the scanner.
- **Test code holds a lower bar than product code in language, strictness and style.** The three above — it can fail, it asserts at the spec's strength, it carries no secret — do not relax.

**Edge tests are a separate author's.** A test plan derived from the spec before the build names the areas at the edge; after the build, black-box tests drive only the built artifact and fail when it is missing. They cover each way in once — every command or endpoint, each error class at the surface, each route's access check, the output format at the boundary — and edge cases stay in the unit tests. An edge test never lands with snapshot- or overwrite-generated expectations unless that diff was reviewed or an independent spec-derived check covers the same output.

⛔ Asked, as the implementer, to write the edge tests too: route them to the edge-test author, who works from the test plan and has not read the code.
</tests>

<mutation>
**Mutation testing on the diff is the gate for a non-trivial surface once one timed run has priced it and a project has wired a gate; until then, never report a mutation gate as in force.** A coverage percentage is a diagnostic and never a reason a change passes or fails. A surviving mutant is an assertion that would not notice the code being wrong; a covered line cannot show that.

- **Starting reach:** product logic with a behavioural oracle; check logic with in-scope consequence, once per change to its decision logic, not once per review round; a sampled run on a check that only catches mistakes.
- **A surviving mutant is fixed with a test, or justified in the report as equivalent.** Never a hard fail and never warn-only. A large diff carries a cap.
- **One timed run on real code prices the gate and confirms this reach; until it reports, the reach is provisional.**
- **The implementer on a surface in the starting reach states in the report whether a mutation run happened:** "none run" is a statement, silence is not.
</mutation>

<testability>
**Testability is decided at design time: inject a collaborator the component would otherwise construct or boot** — a database engine, an HTTP client, a clock, an embedded server — so production and tests build it through the same path and the test drives the real code.

- ⚠ A test-only constructor bolted onto the production type, or a per-test infrastructure boot, is the symptom of a dependency that should have been injected — a design finding, not a test workaround.
- **Inject only what needs it.** A collaborator injected for no testability or swap value buys constructor bloat and pass-through indirection.
- **Drive the injected dependency real; substitute a controllable double only at a true system boundary** — a database, the network, the wall clock. Mocking everything yields interaction tests coupled to implementation structure.

A seam is the exception a design justifies and names, not the reflex.
</testability>

<convergence>
**A review loop converges only on an external grading signal** — output graded and fixed by its own author can degrade across rounds, so iterate-to-zero needs a distinct reviewer.

- **Every fix gets its own review, of what it changed and what depends on it, whatever the severity of the finding it answers.** The review states the search that found the dependents (the changed identifiers and paths, for example) and its range, so it can be re-run.
- **Fix the class a finding names, at every site it lists**, not only the cited anchor.
- **A fix adds no new mechanism** — a pin test, a script, a check or a gate, for example. Name the need and leave the finding open: building it or deferring it is the lead's call, not a fix.
- **A finding in text a fix wrote, or in text the fix made wrong, is fix-induced**: count it as a new finding, recorded *as* fix-induced, not as an unrelated discovery; when it is a related defect the fix moved to a new anchor, also tag it a variant with the prior finding's anchor. A finding in text a maintainer ruling added, or a lead edit that answered no finding, is ruling-induced, counted apart.
- **The fix-induced share of a round is the discriminator**: trending to zero is converging; persisting or rising means a design problem — a design conversation, not another round.
- **At 3 rounds on one text under unchanged scope, the lead makes the 3-round pick** in the `expert-consultation` skill's `<stopping-rule>`, whose limits on what may close apply.
- **A review round over a locked spec runs under `skills/brief/references/stage-3-spec.md`, its Review pass and Frame-scope closure** — amendment rounds and autonomous runs included. A reviewer states a security finding's actors and rating; only the lead closes it, and a grant names that file rather than restating it.
</convergence>

<dependencies>
**A new dependency or a major bump is the implementer's decision, reported with name, version, purpose and licence, after these checks and before any build, test or install: each of those executes the package's code.** A minor or patch bump runs steps 2 and 3 too.

1. **Confirm the name and source repository:** `cargo info <crate>`; `npm view <pkg> name repository.url license`. uv has no such command: ask the dispatcher to confirm a Python package. The repository shown is the package's own claim, so also confirm the name is the one the spec or the project's own docs use.
2. **Resolve the lockfile only:** `cargo add <crate>`; `npm install --package-lock-only --ignore-scripts --allow-git=none <pkg>`; `uv add --no-sync --no-build <pkg>`, or `uv lock --no-config --no-build --script <file>` for a script's header.
3. **Run the repository's supply-chain checks alone, unedited** (`cargo deny check`, for example), not the gate that builds.

**Licence:** MIT, Apache-2.0, BSD, ISC, Unlicense, CC0 proceed · LGPL, MPL or one not listed here, ask the dispatcher first · GPL, AGPL, SSPL blocked.

**Also ask the dispatcher first:** the repository has no such check, the source is git or a URL, passing needs an exception, it brings in another ecosystem, or nothing resolves it without running it (a container image, a CI action, a downloaded tool: name the exact version or digest you would pin). A refused one comes back out of the manifest and lockfile.
</dependencies>

<gates>
- **Routine gate findings resolve without per-finding approval.** Escalate a *pattern* that crosses a threshold, not each finding — the human is the bottleneck.
- **Architectural concerns about the how are flagged in the report, not blocked on at execution time.** A locked requirement that looks wrong is not this case: that one stops the work.
</gates>

<spec-completeness>
**Implementing a spec's validation or limit set means enforcing every field its table lists** — the constant, the rejection test, and the UI `maxlength` where one applies. A silently-omitted cap is a compliance gap that reads as done.

**Every write path goes through the same validator the request path uses** — seed fixtures, migrations, raw SQL included. A seed that writes past the validator produces state the live path would reject on round-trip. If a fixture must bypass validation to reproduce a bug, make the bypass loud: a warning at the call site, or a test asserting the expected validation error.
</spec-completeness>

<editing-discipline>

<!-- Adapted from the CLAUDE.md in https://github.com/multica-ai/andrej-karpathy-skills (MIT per its
     README), which its author says is derived from Andrej Karpathy's observations. -->

Editing-within-scope discipline for edits to existing code, config and script files.

## Orphan cleanup (scoped to your edit)

When your edit causes an import, variable, or function to become unused, remove it as part of the same edit. Leave dead code that pre-existed your edit untouched unless the task is cleanup.

**Why:** agents either skip orphan removal (compile warnings leak through) or sweep unrelated cruft (scope creep, review bloat). Scoping "cleanup" to causality picks the right level.

**How to apply:** fires on any edit to an existing code, config or script file. Before declaring done, scan the diff — every removal you made should trace to something this edit broke. Pre-existing dead code that your edit didn't touch stays.

## Style follows the file

Use the surrounding file's existing style — naming, formatting, structural patterns — even when a different style would be your preference. Surface disagreement in the completion report instead of acting on it.

**Why:** style breaks signal "agent wrote this" and burn reviewer attention on the seam rather than on the change. Stylistic disagreements that warrant action are spec-level, not edit-level.

**How to apply:** any time you edit an existing code, config or script file. Disagreements route to your completion report — under its Deviations heading where it has one — not to the diff.

</editing-discipline>
