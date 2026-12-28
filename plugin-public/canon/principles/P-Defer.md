---
name: "P-Defer"
anchors: ["V-Simplicity", "V-Reversibility"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Defer a mechanism until evidence forces the choice.
  A deferral names what mechanically fires it. Every deferral lands in one of
  these and nothing else is available: nothing fires it, which is invalid — do
  the work now or build the detector; it is self-announcing, so no detector is
  needed, because the need cannot arise unasked; or a person notices it on an
  existing cadence, which is valid only when the item is relabelled parked and
  that cadence is named.
  The failure to look for is a trip-wire that is named but unfireable: naming
  the event is not naming the mechanism, and nothing is detecting the event.
  Fire the trip-wire at the last point the option is still cheap to exercise,
  not at the point the absence finally hurts.
---

Defer mechanism until evidence forces the choice. (Anchors V-Simplicity, V-Reversibility.)

**Why.** Trip-wire-driven adoption beats anticipated-need adoption. When the trip-wire fires, the shape of the evidence informs the shape of the mechanism. Speculative mechanisms get sized for the imagined problem, not the real one — and they accumulate maintenance cost from the day they ship.

**How it shows up.** Open/Deferred sections in architecture documents name the mechanisms that are *not* being adopted now, each with a stated trip-wire to revisit. A workflow stage is built when the absence of it has hurt more than once; not when someone imagines it might. A stated trip-wire is not enough on its own: the deferral must name what *mechanically* fires it. If the honest answer is "someone will remember," the item is not deferred — it is **parked**, and is labelled as such, naming the human cadence (a periodic review pass) that will resurface it. The outcomes DF1 sets are exhaustive by construction rather than by enumeration: either something fires the item, or nothing does, or a person does on a schedule. Nothing else is available, which is what makes *"my case is not on the list"* the wrong reading — the usual escape from a list does not exist here.

Defer to the *last responsible moment*, not past it: a trip-wire that fires only when the choice is *forced* has usually waited too long — the option it was preserving may already be expensive or gone. The trip-wire fires at the last point the option is still cheap to exercise, not at the point the absence finally hurts. (This is the timing axis; DF1 is the firing-mechanism axis — a deferral needs both a fireable trip-wire *and* one set early enough to matter.)

⛔ **REJECTED: a named condition, on its own, as a valid trip-wire.** An earlier reading treated "revisit when X happens" as satisfying the deferral, because a specific event had been named. It does not: the deferral is valid only when something *detects* X. Recorded because this is the reading an agent falls into unprompted — naming an event feels like the work, and the resulting item reads as handled while nothing is watching. It is also the failure DF1 exists to catch, so an agent that makes this substitution passes its own check.

The mechanism rule below operationalizes this principle (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| DF1 | **A deferral names what mechanically fires it; a named-but-unfireable trip-wire is parked, not deferred.** Every deferral resolves to one of three outcomes: no mechanism (invalid — do the work now or build the detector), self-announcing (no detector needed because the need cannot arise unasked), or human-noticed via a named cadence (valid only when relabelled parked, with the cadence stated). The label distinguishes "will fire on its own" from "needs a human to remember on a schedule." (DF1 specializes **P-GuaranteeByMechanism** — guarantee-by-mechanism on the deferral surface.) | A brief defers a security rule "until the first `unsafe`/FFI block appears," but nothing scans diffs for `unsafe`. The trip-wire is named but unfireable: the rule is absent at the exact moment it was meant to arrive. The deferral reads as handled and silently no-ops. |

⚠ **DF1 is a citation target from outside this principle, so it stays self-contained.** `P-GuaranteeByMechanism` names it as the deferral-surface specialization of guarantee-by-mechanism, and the rendered `puck-guarantee-by-mechanism` rule carries the three outcomes under an explicit *"rule DF1 from `P-Defer`"* footer. An edit that makes DF1 depend on the prose around it silently breaks the citing site — the reader arriving through the citation has the row and nothing else.

**Anti-example.** "We should add this now because we'll probably need it later" — without naming the trip-wire that would make it necessary, or what the evidence would look like. Or worse: claiming a tool enforces a constraint the tool doesn't actually support, and only catching the gap during review.

