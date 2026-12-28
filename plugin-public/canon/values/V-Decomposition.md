---
name: "V-Decomposition"
tier: "core-meta"
title: "Decomposition"
last-modified: "2026-09-06"
last-reviewed: null
reviewed-by: null
statement: |
  Figuring out what to build happens before execution. Specs are written
  before implementation; a plan is pure sequencing once scope is known.
  Work within the decomposition, not around it.
  Decomposition is bounded by what evidence has forced, not run to exhaustion:
  decompose to the last responsible moment, and let greenfield scope emerge as
  vertical slices rather than one exhaustive upfront layering.
---

Figuring out what to build happens before execution. Specs are written before implementation. Plans are pure sequencing once scope is known. Investigation that would happen at plan time was owed at design time.

The decomposer's eye is the structural integrity check the agentic team can't replicate. The team executes within direction; direction is set up-front. **The recognition moment is needing to go find something out in order to sequence the work** — that is what an incomplete spec feels like from inside a plan, and it arrives as a step rather than as an error. When a plan needs an "audit the API surface" step, the spec is incomplete: fix the spec, don't paper over it in the plan.

⛔ **REJECTED: the statement carrying the recognition moment and the "audit the API surface" step.** It read "finding yourself needing to go learn something before the work can be sequenced is the moment this fires: a plan step reading \"audit the API surface\" means the spec is incomplete — fix the spec." Two independent faults. It is a directive, and P-ShiftLeft's statement already carries it — "a plan step that reads \"audit X\" or \"check whether Y exists\" is the spec reporting a decomposition gap. Fix the spec." And "is the moment this fires" is trigger language on the value itself, which a value cannot carry: a value is weighed in every decision, so there is no condition under which it starts applying. The paragraph above keeps the recognition moment for a reader who opens the file. Recorded because the clause is the most useful thing in the value for an agent mid-plan, so restoring it to the statement is the natural move — and it would reintroduce both faults at once.

Decomposition before execution is not a stage the workflow chooses; it is the order the work runs in. What the decomposer cuts before dispatch is what the agentic team operates inside: agent-side work assumes the decomposition is already done and works within it, not around it.

A sharper thesis sits under this: the maintainer's primary-source hypothesis that decomposition is the durable human contribution as AI compresses code-writing toward zero while scope-cutting stays at the human grain. It is taken seriously as an operating posture, corroborated in parts by labor-market data on routine-coding compression and by agentic-workflow patterns that name decomposition as a load-bearing primitive, but it is not treated as established empirical fact.

This value is what makes the rest of the architecture stack work: small mechanisms, locked contracts, layered reviewers, and stable trip-wires all assume the scope is understood before the first dispatch. Without decomposition, every subsequent value gets applied to a moving target.

Decomposition runs up front and is the durable human contribution — and it is bounded by what the evidence has forced, not run to exhaustion. Designing what should instead be *learned* by building is big-design-up-front, and over-committing to an un-forced scope is paid back in rework. The bound is on *scope*, not on decomposition's primacy: decompose to the last responsible moment (see P-Defer) and let greenfield scope emerge as vertical slices rather than a single exhaustive upfront layering.

⛔ **REJECTED: "decomposition before execution" read as decompose everything before starting.** This is the reading a reader falls into unprompted, because the primacy clause is absolute and the bound that follows reads like a qualification on it rather than a limit. It loses on two counts: designing what should instead be learned by building is big-design-up-front, and over-committing to an un-forced scope is paid back in rework. What survives is the primacy — decomposition still runs before execution — with the bound falling on *scope*, never on the ordering. ⚠ The two halves fail in opposite directions and both failures are real: investigating at plan time means too little decomposition, and exhausting the scope up front means too much.
