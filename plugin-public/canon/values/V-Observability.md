---
name: "V-Observability"
tier: "core-system-property"
title: "Observability"
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Every production surface ships instrumented, in place at its first real run,
  never added after the first incident.
  There is no personal-project exception. What counts as production, and what
  it takes to be exempt, is the threshold P-InstrumentBefore sets.
  An instrument that reports success without verifying, reports a failure that
  did not occur, or stops reporting silently is worse than no instrument.
  Report a result that cannot be produced as inconclusive, never as pass or
  fail, and detect an expected signal that goes missing.
  Observability covers delivery outcomes, not only runtime health: an
  instrumented surface also measures change-failure rate, time to recover and
  rework.
---

Every production surface ships instrumented. Metrics, structured logs, and traces — sized to the surface — are in place at the first real run, not added after the first incident.

Anything not explicitly time-boxed is production. Learning-mode work is allowed and useful, but it carries a stated time-box and a stated transition criterion ("when X happens, this becomes production"). No personal-project exception — code that nominally runs "just for me" still ships instrumented if it's meant to keep running.

⛔ **REJECTED: production defined by intent.** The definition read "any system intended for use past an explicitly-scoped experiment phase." That criterion is the true one and it is unmeasurable from inside — a reader holding only the words cannot observe what anyone intended a surface for — so the clause read as a rule and could not be applied. Whether a time-box exists is a fact about the artifact, which makes it the inspectable proxy, and it is strictly broader: it also catches the surface someone genuinely meant as an experiment and never bounded. Recorded because intent is the reading an agent falls back to on its own when no time-box is written down.

Observability is the value that lets quality and reversibility be enforced empirically rather than by hope. Without it, "production-grade" is a claim without evidence.

An instrument is only as useful as it is faithful. A signal that reports success without verifying, reports a failure that did not occur, or stops reporting silently is worse than no signal, because it is trusted and acted upon. So the instrumentation layer is held to the same standard as the system it watches: it surfaces its own gaps and false readings. A result that cannot be produced is reported as inconclusive, not as pass or fail, and an expected signal that goes missing is itself detected.

Observability covers delivery outcomes, not only runtime health. An instrumented surface additionally measures how *change* to it behaves — change-failure rate, time to recover, rework — because the delivery pipeline that produces the surface is itself a production surface, and "how often a change breaks and how fast it recovers" is a runtime-evidence question about that pipeline. A surface can ship clean runtime metrics while the process that changes it degrades unmeasured; naming delivery outcomes as in-scope for Observability closes that blind spot.

