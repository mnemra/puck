---
name: "V-Consistency"
tier: "core-system-property"
title: "Consistency"
last-modified: "2026-09-04"
last-reviewed: "2026-09-04"
reviewed-by: "Peter Manahan"
statement: |
  The same problem gets the same shape — within a surface, across surfaces,
  across projects, and against established external convention.
  Convergence is the default; divergence carries the burden of proof.
  V-Simplicity governs the count of mechanisms; this governs whether the
  mechanisms that exist behave alike across their instances.
  Bite at the first divergence, not at the tenth.
  Deviation is legitimate but rare, not never. A divergence with no written
  reason is the defect — not divergence itself.
  Reasons that have carried, among others: genuinely unlike problems, migration
  cost, a measured performance need, the local optimum, and where uniform form
  would hide divergent content.
  The test is not "are these the same?" but "if they differ, can I state why
  in one sentence?"
---

The same problem gets the same shape — within a surface, across surfaces, and across projects. Where two things play the same role they behave alike, and **consistency is the starting point rather than the outcome of a negotiation**: convergence is the default, and divergence carries the burden of proof.

The unit goal is a **learning surface that stays bounded**. Every divergence is something a reader must learn separately and hold, so the cost of a surface scales with its exceptions instead of staying flat — and this holds against established external convention as much as against internal, since a surface that silently departs from what its ecosystem does costs the same recognition it would cost departing from itself. Its other half is prediction, and that is a capability rather than the absence of a cost: having seen one command, a reader guesses the next correctly; having worked in one repo, they know where to look in its sibling. Inconsistency destroys this asymmetrically — one exception teaches a reader that guessing does not work *here*, which discounts every other case at the same time.

This is a distinct unit goal from Simplicity, and the two are easy to conflate. Simplicity governs the **count** of mechanisms; consistency governs whether the mechanisms that exist **behave the same way across their instances**. One output layer that emits structured text for read commands and raw JSON for writes has added nothing, so Simplicity has nothing to flag — the single mechanism is simply not uniform. Brooks separates the same two in *No Silver Bullet*: duplication is answered by making the similar parts a subroutine, whereas interfaces that differ only because they were designed by different people are arbitrary complexity — and of that complexity he writes that it "cannot be simplified out by any redesign of the software alone."

**The failure mode is cumulative, and every step of it looks reasonable.** Nobody decides to build a table of exceptions; they make one locally defensible call, then another, and the table is an emergent property of ten sound decisions. So the value bites at the *first* divergence, where the cost is one sentence of justification, rather than at the tenth, where no reader holds the rule any more and every one of them must look it up. A rule with exceptions is not one fact plus a footnote — it is as many facts as there are cases.

**Deviation is legitimate but should be rare, not never.** Consistency loses in the places named here, rather than in places discovered later. It loses when two genuinely unlike problems are forced into one shape to satisfy a symmetry. It loses to V-MigrationCost, where converging an existing divergence costs more than the confusion it removes. It loses to a **measured** performance requirement, where a hot path earns a shape the rest of the surface does not use — measured, because an unmeasured performance argument is the most common way this exception gets taken without being earned. It loses to the local optimum, where the reader working inside one module gains more than the reader traversing all of them — the position PEP 8 takes when it ranks consistency within a function above consistency with the guide. And uniform *form* over divergent *content* removes the signal that would have made the divergence visible, which is worse than the divergence. ⛔ **REJECTED: "a divergence nobody noticed is never legitimate."** The test turned on whether anyone *noticed* — unobservable to a reader holding only the words, so it could not be applied and was decorative. It also excused the worst case: the divergence someone spotted and chose not to write down, where the reasoning existed and evaporated. What is never legitimate is a divergence carrying no written reason; the test is not "are these the same?" but **"if they differ, can I state why in one sentence?"** Consistency composes with Simplicity (a uniform surface needs fewer mechanisms to describe it), with V-Maintainability (a change to a uniform surface lands once rather than per case), and with V-DualAudience — an agent reading a surface cold infers a rule from pattern and has no way to ask about an exception table. That last composition is an inference from how agents consult artifacts, not a measured result; no study comparing human and agent sensitivity to interface inconsistency was found as of 2026-08-16.
