---
name: "V-MigrationCost"
tier: "supporting"
title: "Migration cost as a first-class constraint"
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Evaluate a new mechanism against the cost of retrofitting what already
  exists. Where that retrofit cost is unknown, count the existing sites — an
  unknown retrofit cost is not a zero one.
  A change requiring every existing site to converge at once is structurally
  more expensive than one that lets each site converge as it adopts; a
  workspace-wide adoption against a per-repo opt-in is the standing instance.
  Where a shared abstraction competes with a per-repo copy behind a stable
  trait, take the per-repo copy unless reuse is already observed.
---

A new mechanism is evaluated against the cost of retrofitting what already exists, not against a clean slate. The retrofit is the part that is not in view while the new mechanism is being designed, so it is the part that goes uncounted — and an unknown retrofit cost is not a zero one. Where the number cannot be estimated, the count of existing sites is the floor, and it is always available.

⛔ **REJECTED: evaluating a new mechanism on its own merits alone.** The comparison reached for unprompted is new-mechanism against status-quo-as-it-stands, because the new mechanism is the part being designed and the part whose cost is being estimated. It omits the retrofit, which is paid by every existing site, and it omits the interval during which both shapes are live and every reader has to hold both. The comparison that survives is new-mechanism-plus-retrofit against the status quo.

**The expensive shape is convergence-at-once.** A change requiring every existing site to move together is structurally more expensive than one that lets each site converge as it adopts, because the first serializes the whole cost into one coordinated event while the second spreads it and lets sites that never adopt pay nothing. A workspace-wide adoption against a per-repo opt-in is the standing instance of that difference, not the extent of it — the same shape appears wherever a change has more than one adoption site.

When a "shared abstraction" competes with a "per-repo copy behind a stable trait," migration cost picks per-repo unless reuse is already observed. Premature extraction creates a standing artifact every reader has to reason about before the shared code has earned its keep, and it locks in a reuse shape guessed from a single use site before observed reuse could reveal the right one.
