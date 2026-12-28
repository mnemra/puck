---
name: "V-Composition"
tier: "core-meta"
title: "Composition"
last-modified: "2026-09-06"
last-reviewed: null
reviewed-by: null
statement: |
  Apply structure where drift is observed, and only there. A mechanism
  answering a drift nobody can point at is unearned.
  Blend the strengths of human and agent work and bound the failure each
  participant characteristically has: humans set intent and judge
  satisfaction but drift on detail over time; agents execute and synthesize
  at scale but drift on intent without grounding. Those are the standing
  cases, not the limit.
  Composition stress at runtime is the symptom of a missing or stale durable
  artifact: the same context re-explained session after session, or an agent
  executing without grounding. Fix the artifact, not the symptom.
---

Apply structure at the points where work drifts. Blend the strengths of human and agent work; bound the failure modes of each.

This is the value that shapes the workflow itself. Each participant carries characteristic strengths and a characteristic failure mode, and the second is what structure exists to bound — humans set intent and judge satisfaction but drift on detail over time; agents execute and synthesize at scale but drift on intent without grounding. Those two are the standing cases rather than the boundary: a participant added to the composition brings its own characteristic failure, and the value reaches it without being rewritten.

**Structure is earned by an observed drift, not by symmetry.** A workflow shaped for a human working alone reaches for multi-step elicitation, per-decision approval and narrative documents; a workflow shaped for humans and agents together reaches for structured intent, principle-anchored baselines, machine-verifiable specs, and mechanical signals with a human spot check at the gates that matter. Neither list is the point. The point is that each mechanism in it answers a drift someone can point at — a missed principle, a stale baseline, an ambiguous handoff — and where nothing is drifting, the workflow stays thin.

⛔ **REJECTED: "where the composition is clean, the workflow stays out of the way."** The clause turned on cleanliness, which a reader holding only the words cannot observe, so it read as a rule and was decorative. The observable form is whether the drift a mechanism answers can be pointed at. ⚠ It is deliberately *observed* drift and not *recorded* drift: requiring a written record would convert the clause into an obligation to produce an artifact, which is principle-shaped work rather than a quality being weighed.

The asymmetry between participants closes at the artifact layer, not at runtime — durable artifacts (specs, decision records, principles, skills, memory) encode the slow-changing low-resolution context the human carries into the fast-loading high-resolution context the agents need. Where the artifact is present and current, the composition is stable. Where it is missing or stale, the stress surfaces at runtime in one of two shapes: the human becomes the bottleneck, re-explaining the same context every session, or the agent runs without grounding. Both are symptoms of the same absent artifact, and both are fixed at the artifact.

⛔ **REJECTED: the statement carrying "close the asymmetry at the artifact layer, not at runtime."** It was near-verbatim with P-CompositionBridge's opening line, which reads "close the human-agent asymmetry at the artifact layer: encode slow-changing context into durable artifacts a session can load cold." Close-the-asymmetry-here is a directive — what to do — so it sits at the principle tier, and the value supplies the why through the anchors relation that already runs P-CompositionBridge to V-Composition. The paragraph above keeps the full reasoning for a reader who opens the file. Recorded because the clause is the most quotable line in the value and reads as its core rather than as a directive on loan, so restoring it to the statement is the move a reader makes unprompted — and doing so would put one ruling in two shipping statements, which is the dual-source condition P-AgentPrimarySource forbids.

What no artifact pre-encodes is the residual, and that closes at runtime through interaction and repair — a clarifying question, a spot check, a second opinion. It is the complement of the artifact layer and not a substitute for it: reaching for it once is the composition working, reaching for it every session on the same ground is the artifact that was never written.

Composition is what makes the rest of the architecture stack actually run. V-Decomposition governs *what gets built* and is cut before dispatch; this value governs whether *the team that builds it* stays coherent while it does. The two are adjacent and easy to conflate — the discriminator is that a decomposition failure produces the wrong scope, and a composition failure produces the right scope executed without grounding. Without this value, every other one applies to a workflow that was never designed for the team that runs it.
