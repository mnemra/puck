---
name: "V-DataMinimization"
tier: "supporting"
title: "Data minimization"
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Collect and retain the minimum data the surface's job requires.
  Holding another party's data is a design decision, never a default.
  Where a surface cannot do its job without holding another party's data, raise
  it before building.
  Distinct from V-Security: security asks whether data leaks, this asks whether
  the data should be held at all.
---

Collect and retain the minimum data the surface's job requires. Holding another party's data is a design decision, never a default.

Security and data minimization answer different questions, and satisfying one does not satisfy the other: security asks whether the data leaks, this asks whether it should be held at all. A fully secure system can still over-collect — encrypted, access-controlled, audited, and holding far more than its job needs. Naming the concern as its own constraint is what keeps it from being folded into the security lens and answered there by a review that was never looking at it.

The value applies to every surface, always, and is weighed like any other — against what the surface is for, against what instrumenting and debugging it need, and against the cost of collecting less. Retention is part of that weighing rather than a later question: data kept indefinitely was collected indefinitely.

Where a surface cannot do its job without holding another party's data, the minimization judgment has reached its floor and the remaining call is whether to hold the data at all. That call is durable and expensive to reverse — collected data is held data — so it goes up rather than being settled in passing (`P-RaiseDontImprovise`).

⛔ **REJECTED: folding this into V-Security.** The concern was considered as part of the security lens and landed as its own constraint instead. A maximally over-collecting system passes a security review cleanly, so the fold would have left nothing asking the question. Recorded because the fold is the natural move: the two share a vocabulary and an audience, and an agent that has satisfied V-Security experiences the data question as already answered. The security standards draw the same line themselves rather than leaving it to us: OWASP ASVS 5.0's data-protection chapter states that it "no longer tries to duplicate these types of data protection or privacy legislation, but rather focuses on key technical considerations", and GDPR keeps integrity and confidentiality as a principle separate from minimisation and storage limitation.

⛔ **REJECTED: a trigger that switched the value on.** An earlier statement said the value was "named now" with a mechanism firing the first time a surface held data beyond single-user-personal, and named specific projects as partially qualifying. Three faults in one clause. A value is weighed in every decision, so it has no trigger to fire; the threshold term was never defined, so nothing could establish whether it had been crossed; and naming projects made a globally-applicable item assert point-in-time project state that goes stale with no error. Recorded because the clause read as a considered deferral rather than a misfiled obligation, and an agent reading it concluded the value was dormant.

Open: the obligation to record what is collected, why, and how long it is retained was carried in this value's statement and has been removed from it. Where that obligation lives is not settled here.
