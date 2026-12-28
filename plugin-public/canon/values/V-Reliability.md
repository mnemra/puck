---
name: "V-Reliability"
tier: "supporting"
title: "Reliability"
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Availability and correctness under failure are designed and measured, never
  assumed.
  Weigh how a surface behaves when a dependency fails or slows, a process
  crashes, or load spikes. Timeouts, retries with backoff, circuit breakers and
  graceful degradation are the standing patterns, named as examples of that
  property rather than its limit.
  Reliability spans design as well as measurement. V-Observability owns the
  measurement half only, so measurement alone is not evidence this value was
  weighed.
  Weigh it on any surface that runs, whether or not that surface states a
  reliability target. Where one is stated, the surface is measured against it.
---

Availability and correctness under failure are designed and measured, not assumed. How a surface behaves when a dependency is slow, a process crashes, or load spikes is a property to design for and to measure, not one hoped for and discovered in an incident.

Reliability spans design as well as measurement, which is why it is named as its own value rather than folded into V-Observability. Observability is the evidence layer and owns whether the behaviour can be seen; it does not own whether the behaviour was designed for. A surface can be fully instrumented — every timeout, retry and error surfaced — with no resilience design behind it at all, and the instrumentation will faithfully report it failing. Measurement is therefore not evidence this value was weighed, which is the substitution the disambiguation clause exists to block. It runs the other way too: this value does not certify V-Observability, whose own bar is an instrument that verifies rather than one that merely reports.

The resilience patterns the statement names are the standing cases, not the boundary. The property is how a surface behaves when something it depends on stops behaving, and a pattern nobody has listed still falls inside it. The named four stay named anyway: they are the backstop for the case where the property is read but does not fire.

⛔ **REJECTED: a trigger that switched the value on.** An earlier statement said the value was "named now" with its mechanism firing when the first running surface adopted a stated reliability target, and named specific projects as carrying no target yet. Three faults in one clause — the same three struck from V-DataMinimization in the same review pass. A value is weighed in every decision, so it has no trigger to fire. What the trigger actually gated was an obligation to *produce an artifact* — a target, an SLI/SLO, an error budget — which is a standing directive and therefore principle-shaped, not a quality to weigh. And naming projects made a globally-applicable item assert point-in-time project state that goes stale with no error. Recorded because the clause read as a considered deferral rather than a misfiled obligation, and an agent reading it concluded the value was dormant on every surface it met.

A stated reliability target refines this value where one exists; it does not gate it. Where a target is stated, the surface is measured against it. Where none is stated, the design half is weighed anyway — the absence of a target removes the yardstick, not the question.

Open: the obligation the struck clause carried — setting a target, its SLI/SLO and error budget, and the resilience patterns that defend it, and recording them where the project keeps its decisions — has been removed from this value. Where that obligation lives, and what fires it, is not settled here.
