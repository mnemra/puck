---
name: "P-IncrementalSlicing"
anchors: ["V-Decomposition", "V-Maintainability", "V-Quality"]
last-modified: "2026-11-02"
last-reviewed: "2026-11-02"
reviewed-by: "Peter Manahan"
statement: |
  Every commit on main builds. From the first minimal run on, every commit on
  main also runs, each commit of a multi-commit landing included. Commits on an
  unlanded branch are free.
  Running means through the shipped entry point: the built executable, or for a
  library a downstream example. A green suite or a test driving a library is
  not the product running.
  A from-scratch build opens with a standup window in which a commit may not
  run yet and layering is legitimate. Keep it very small: it ends at the walking
  skeleton, the first minimal run. A server starts and answers a health check; a
  CLI prints its help text; examples, not the limit.
  Past the skeleton, work lands as vertical slices: each independently
  shippable, working, and carrying a stated binary-observable check. Each
  feature lands with a test that drives it through the shipped entry point on
  real or realistic input, with a fake credential on a credential boundary.
  A feature is wired through the shipped entry point from its first task.
  Unwired code is the rare exception: one task of grace, with the wiring task
  immediately next. Longer means a toggle with a test through the shipped entry
  point from the start, or a recorded layer.
  No toggle unless a task before the feature's last would expose unfinished
  behaviour. One toggle per thing that goes live together, read at the entry
  point; on a credential or data boundary, at the guarded code. Read inside
  internals only if the change adds no new entry point,
  replaces what a live path runs, and needs more than one landing. It is a
  product setting if the spec names who sets it after delivery, otherwise a
  delivery toggle whose removal event is the first release with it on, plus one.
  A path that must not ship is compiled out; its proof is its absence from the
  release artifact.
  Where a toggle guards a credential or data boundary, a test through each shipped
  entry point that reaches the guarded code proves off is off: at the default the
  guarded path does not run, and the same test, with a fake credential or fixture data, reaches it with
  the toggle on.
  A layer is argued and recorded in the plan — which slice, why it cannot be
  end-to-end, what the layer buys, its ceiling in tasks — never defaulted into,
  and it reaches the maintainer as one line at plan exit.
  Refactoring rides inside the slice that motivates it; a diff touching
  modules the slice's stated scope does not motivate is out of bounds.
---

Every commit on main builds and, past a very small standup window, runs through the shipped entry point; work lands as vertical slices, each feature tested through the shipped entry point; a layer is argued in the plan, never defaulted into. (Anchors V-Decomposition, V-Maintainability, V-Quality.)

**Why.** The last of these is the one most often left implicit:

1. **A layer-up plan can be fully green and still not work.** Per-task tests pass at every layer while nothing runs end-to-end, so the first honest signal about the design arrives at the last layer — the point of maximum sunk cost and minimum remaining schedule. A slice is validatable when it lands: its code is *wired and exercised* on main from the landing commit, whereas a layer accumulates dormant, never-executed code whose composition first runs at the terminal wiring — per-task green throughout, integration risk concentrated at the end (2026-07-22 trunk-based plan-exit-checkability brief, Part 2). What slicing buys is that each landing is a complete runnable capability rather than a fragment.

⛔ **REJECTED: size as the lever.** The natural reading of "thin end-to-end increments" is that small diffs are the discipline, and it is wrong in a way that passes review — a plan of small layered tasks satisfies it while producing exactly the failure above. No defensible size threshold exists in the trunk-based / continuous-delivery corpus (same brief, negative result; DORA 2025 measures working-in-small-batches as a directional capability, not a cutoff). The lever is *runnable at landing*, which is binary and checkable; size is a consequence of it, not a substitute for it. Recorded beside the clause because the size reading is the one an agent arrives at unprompted.
2. **Slices bound blast radius by construction** (composes with P-MinBlastRadius). A thin end-to-end path touches less, integrates continuously, and reverts as a unit; the per-task change-isolation discipline composes *underneath* the per-increment slice discipline.
3. **Small releasable chunks make refactoring normal, and normal refactoring is what keeps a codebase maintainable.** If work lands only in large pieces, touching existing code becomes an event — planned, risky, deferred. If it lands in small pieces continuously, editing existing code is routine, so it happens while it is still cheap. The maintenance benefit is a *consequence of the decomposition*, not a separate discipline layered on top. (Maintainer, 2026-07-22: *"One reason for small chunks of work means you can release and then refactor. Refactoring and touching code becomes the norm helping enforce good maintenance practices."*)

**Every commit on main counts.** (Maintainer, 2026-11-02: *"well when i say every commit, i mean every commit to main"*; *"agree it has to build, I would also prefer each commit run, each commit on main should run as well. so a worktree with multiple commits merging in each should run."*) Commits on a branch that has not landed are free.

⛔ **REJECTED (IS4): only the final commit of a landing has to run.** The maintainer said this once on 2026-11-02 and replaced it the same day with the words above. It is the natural reading, because the tip is what a release would ship. Reasoned, not his words: every commit on main is one a bisect, a rollback or a release can stop on.

**One commit per worktree is left to separate work** (maintainer, 2026-11-02, `#4527` activity 10119). The maintainer hedged it in the same message: *"we may want to have a worktree only contain one commit, unless there is a reason why not."* `#4526` decides it. This principle binds each commit on main either way.

**The phase structure — slicing is the steady state, not the starting state.** A from-scratch build opens with a **standup window** in which the minimum required to have something built and running is assembled. Inside that window a commit may not run yet, and building along a layer is legitimate. The window has a binary exit, the **walking skeleton**: the first commit from which the product runs through its shipped entry point. It is meant to be very small. (Maintainer, 2026-11-02: *"once a product is "v0" released i would expect it to keep running, there is consderition early on that getting to first minimal run, may not run, but that window should be very small. ie a server would start and have a health check, a cli could print out its help text etc."*) From that commit on, vertical slices are the default, later work **extends** the skeleton rather than re-passing over it, and the product keeps running. (Maintainer, 2026-07-22: *"after a certain point (ie you have to have something built and running)… there is a standup period to get the minimum required but after that vertical slices are normally better."*)

⛔ **REJECTED: a minimal end-to-end path as the standup exit.** The window used to end there. Reasoned, not his words: that lets the window grow as large as the path, and a test driving a library satisfies "runs and passes a stated check" while the shipped entry point does nothing. The end-to-end demand has moved to each feature: IS5.

**"v0" is the first minimal run** (maintainer, 2026-11-02, `#4527` activity 10119), so help text can end the window.

**"Very small" is checked by the walking skeleton being the plan's first task** (maintainer, 2026-11-02, `#4527` activity 10119). The adjective is his and nothing can be checked against it, so this is the check.

**First real use belongs in the `dev-loop` skill and the Wyrd agent definition, not in this statement** (maintainer, 2026-11-02, `#4527` activity 10119). Those carriers hold what the process review's runnable-core row, accepted on 2026-11-02, set: first real use at the earliest task that can bear it, naming what is off; on a credential or data boundary under attended use; and on a dry-run or sandboxed target first if it could cause an irreversible external effect.

**What running proves, and what it does not.** The skeleton's bar is deliberately low, so on its own it proves little: a product with many features and a main command that does nothing still prints its help text. Each later feature therefore proves itself through the shipped entry point. (Maintainer, 2026-11-02: *"as we add features we should have tests that test the feature in context of the executable."*) A library test still earns its place; it is not this proof. A per-repository gate that spawns the built executable is what makes this fail loudly (P-GuaranteeByMechanism); a project without one is holding it by convention.

⛔ **REJECTED: green as runnable.** A task can land with every gate passing and nothing newly runnable. "Runs on main and passes a stated check" read as satisfied by a test, and that is the loophole this section closes.

**Wired from the first task** (maintainer, 2026-11-02, `#4538` activity 10136). A toggle is not the default way to land unfinished work; wiring is. On unwired code across several commits the maintainer said, 2026-11-02: *"this should be very rare"*. One task of grace with the wiring task immediately next is one slice, so it needs no layer record; plan exit lists it. Anything longer has to pay for itself: a toggle with its test from the first task, or a layer with a ceiling and a line to the maintainer.

⛔ **REJECTED (IS1): a slice that lands toggled off is not a layer when its test drives it through the shipped entry point with the toggle on.** The maintainer approved this line and replaced it on 2026-11-02 (maintainer, 2026-11-02, `#4538` activity 10136). It priced a toggle below every alternative, since a toggled slice escaped the record an adjacent unwired task still owed, and it treated as a layer what the build command's wiring-adjacency check treats as one slice.

**When a toggle exists at all** (maintainer, 2026-11-02, `#4538` activity 10136). Only if a task before the feature's last would expose unfinished behaviour. Code that runs either way, a finished change, and a refactor whose two states would behave alike get none. The maintainer's words, 2026-11-02: *"items which are in the main path regardless should not have toggles."*

**One toggle per thing that goes live together** (maintainer, 2026-11-02, `#4538` activity 10136). Two slices that go live at different times are two features, each with its own toggle.

⛔ **REJECTED: many small toggles.** The maintainer's concern, 2026-11-02: *"we'll create too many small ones vs a single toggle per feature."* Independent toggles multiply states, and practitioner guidance is to use the fewest toggle points that hide the feature. The contrary advice, many small flags, comes from a vendor and its reason is per-audience targeting, which a small project does not have. No study compares the two on any outcome (toggle-practice research, 2026-11-02).

**Where a toggle is read** (maintainer, 2026-11-02, `#4538` activity 10136). At the shipped entry point: a subcommand, a route, a job start. Inside internals only under the three-part test in the statement. If only the first two parts hold, use a seam with one switch commit and no toggle.

⛔ **REJECTED: internals toggled when the portion is quite large by size.** The maintainer's first form, 2026-11-02: *"the internals are only toggled if the portion is quite large."* No defensible size threshold exists, this item already rejects size as a lever, and the internal toggles in the sources are chosen by kind of change. A 3,000-line module only a new subcommand calls needs no internal toggle. The three-part test keeps what he meant.

**A toggle on a credential or data boundary is read at the guarded code; all others at the entry point** (maintainer, 2026-11-02, `#4522` activity 10142). The research found that an entry-point read leaves a sibling path able to reach the credential read.

**The off-proof runs through each shipped entry point that reaches the guarded code** (maintainer, 2026-11-02, `#4538` activity 10150). A test through one entry point cannot catch a sibling subcommand reaching a credential read with the toggle off.

**Product setting or delivery toggle** (maintainer, 2026-11-02, `#4538` activity 10136). The maintainer, 2026-11-02: *"feature toggles for development are not the same thing as product toggles for features and that needs to be clear."* A delivery toggle is removed when delivered, which means the first release with it on, plus one. A version-based removal check comes with a project's first real toggle, and a project template carries a small registry and README check from day one; those mechanics, the toggle's form and any nesting sit outside canon.

**Toggles.** A toggle lets unfinished behaviour land without breaking *every commit runs*. It defaults off, and on a credential or data boundary it is a control, so an absent setting reads as off and a present value that is not an accepted spelling is an error (P-SecurityLayered: a control that errors denies). The proof runs against the built executable because the guarded code ships in it: at the default the guarded path does not run, and the same test with the toggle on reaches it, so a broken check cannot pass as off (P-CheckCoversTheClaim). A test holds a fake credential because a value an agent session handles lands in its transcript and backups; real data stays allowed as a test's input, and a first real run is not a test. This principle names no toggle mechanism; a project may adopt a library toggle standard (G-0007, feature flags), and that standard's release-time flip composes with this rule, since a commit is releasable with the behaviour off. P-MinBlastRadius's toggle on a risky change is the same device limiting a risky change, and the same removal event binds it. MB2's *flag parameter* is a different thing, a parameter added to a wrong abstraction, and nothing here licenses one.

**A path that must not ship is compiled out, and its proof is its absence from the release artifact** (maintainer, 2026-11-02, `#4527` activity 10119). "The same test reaches it" assumes the path ships; a path that must never reach a release, such as a test-only credential route, could not meet it without shipping.

**How light a toggle may be on a small project** (maintainer, 2026-11-02, `#4538` activity 10136). One read through a closed registry, with no separate crate.

**A standing operational control such as a kill switch or a dry-run mode is a product setting when the spec names who sets it.** ⚠ Authored, not his words: this applies the product-or-delivery rule at `#4538` activity 10136, whose record names neither control, and replaces the form approved with the item at `#4527` activity 10119, configuration and not a toggle. It carries no removal event and is not how unfinished behaviour stays off. A kill switch no spec names is a delivery toggle, and it goes. ⚠ A dry-run mode no spec names is not ruled, and no removal event binds it until it is.

**Layering stays available — as a recorded exception, permanently, not just during standup.** A slice that genuinely cannot be made end-to-end is a real situation, and the answer is to argue the layer, not to fake a slice. The maintainer's form of the rule is a discussion (2026-07-22: *"there are times when a layer might need to occur but that is a discussion"*); its durable artifact is the plan: the plan records which slice could not be made end-to-end, why, what the layer buys, and its ceiling in tasks. The record is what makes the exception reviewable — and mechanically checkable as present or absent at plan-exit — where a conversation evaporates (P-GuaranteeByMechanism: a convention nothing can check is not a guarantee). A recorded layer is also a return-path event: it reaches the maintainer as one line at plan exit rather than resting unread in the plan (P-TrustThenRetro, *the return path*). A layer is excused from leaving something newly runnable, never from building and running. **A layer that reaches its ceiling is a new exception, with a new line to the maintainer** (maintainer, 2026-11-02, `#4527` activity 10119).

**The counterweight.** Continuous refactoring is the benefit and also the failure mode. Making code-touching routine has to stay bounded to the work in hand, or the codebase churns under refactors nobody scoped and the slice discipline turns into permanent renovation. This principle does not license refactoring beyond the slice; it makes refactoring *within* the slice normal. (Maintainer: *"have to watch it so things don't get out of control of course. Balance again."*)

**How it shows up.** A from-scratch plan opens with the walking skeleton through the shipped entry point and continues as an ordered sequence of slices, each shipping on its own with a stated binary-observable "this slice works" check and a test through the shipped entry point. Cross-cutting baselines (observability, security scaffolding) are established in the skeleton and extended by later slices, never re-passed. A plan proposing a layer carries its recorded justification and ceiling. Refactoring rides inside the slice that motivates it. The plan-tier author applies this at decomposition time (plan-authoring mechanics in the `dev-loop` skill); reviewers cite it when a diff sprawls past its slice or a plan sequences layers by default.

IS2 is cited by ID from P-TrustThenRetro's return-path anti-example, so the identifiers below are load-bearing and are not renumbered. ⚠ Inbound citations derived 2026-09-04 and named here so the next reviewer does not re-derive them; the citing items are reviewed separately, so re-grep rather than trusting this line.

| # | Rule | Anti-example |
|---|------|--------------|
| IS1 | **Past the walking skeleton, a plan is an ordered sequence of vertical slices — each independently shippable, working, and carrying a stated binary-observable "this slice works" check.** A feature is wired through the shipped entry point from its first task. A task that leaves nothing newly runnable through the shipped entry point is a layer, unless it is one task of grace with the wiring task immediately next; a slice without a stated check is unverifiable and reads as one. Past that one task the choice is a toggle with a test through the shipped entry point from the start, or a recorded layer, and a toggle must also meet IS6. | A greenfield plan sequenced data → API → handler → integration, fully green at every step, where the first end-to-end execution is the final task — and the design flaw it surfaces arrives with no schedule left to absorb it. |
| IS2 | **A layer is recorded and argued in the plan, never defaulted into.** When a slice cannot be made end-to-end, the plan states which slice, why it cannot, what the layer buys, and its ceiling in tasks, and the layer reaches the maintainer as one line at plan exit. The record is the exception's artifact: its presence is mechanically checkable at plan-exit; a layer with no record is a defect regardless of whether the layering was right. | A plan that layers because layering was the planner's default ordering, with no statement that an end-to-end slice was considered and rejected. |
| IS3 | **Refactoring rides inside the slice that motivates it.** Routine code-touching is bounded by the slice's requirements. The firing signal is review-time — a diff touching modules the slice's stated scope does not motivate — not planner recall. | A slice that ships its feature plus an unscoped sweep of adjacent modules, because touching code had become normal and nothing bounded it. |
| IS4 | **Every commit on main builds and, from the walking skeleton on, runs through the shipped entry point.** Each commit of a multi-commit landing counts. Commits on an unlanded branch are free. | A landing whose middle commit does not start, because only its final commit was run. |
| IS5 | **Each feature lands with a test that drives it through the shipped entry point on real or realistic input, with a fake credential on a credential boundary.** A library test does not meet this, and neither does a help-text check. | Features green under library tests with an injected source, while the binary's main command exits with "not wired" and a test pins that failure. |
| IS6 | **No toggle unless a task before the feature's last would expose unfinished behaviour; one per thing that goes live together, read at the entry point; on a credential or data boundary, at the guarded code; inside internals only under the three-part test; a product setting if the spec names who sets it after delivery, otherwise a delivery toggle removed at the first release with it on, plus one; a path that must not ship is compiled out, proven by its absence from the release artifact; off is proven off on a credential or data boundary.** The proof is a test through each shipped entry point that reaches the guarded code, with the toggle at its default and with it on, using a fake credential or fixture data. | A toggle guarding a credential read whose "off" is asserted by reading the setting rather than by running the executable. A toggle still in the code long after the behaviour it held went live, with nothing naming when it goes. A toggle around a refactor whose tests pass unchanged in both states. Separate toggles for one feature's parts, with no spec line wanting them apart. |

**Anti-example.** A greenfield plan that layers up by default — per-task green throughout, nothing runnable until the end, the first honest design signal arriving after the budget is spent. A recorded layer with no ceiling, renewed task after task, that no one is shown. And the reverse failures, both real: artificial slices manufactured during standup to satisfy the rule before any end-to-end path exists, and a codebase in permanent renovation because "refactoring is normal" was read as a license instead of a cadence bounded by the slice in hand.

