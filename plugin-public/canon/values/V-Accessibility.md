---
name: "V-Accessibility"
tier: "supporting"
title: "Accessibility"
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  User-facing surfaces meet an accessibility floor as a hard requirement, not a
  polish pass.
  The floor binds any surface a human other than its author uses. It is in
  force wherever that holds, not an aspiration to reach later.
  Where paths diverge, take the accessible one by default.
  A change touching a user-facing surface draws the accessibility-and-design
  reviewer lens, selected per P-HeterogeneousReviewers.
---

User-facing surfaces meet an accessibility floor as a hard requirement, not a polish pass. Where two paths are open and one of them is more accessible, that one is the default rather than the upgrade.

The scope is any surface a human other than its author uses. That predicate is what makes the floor applicable from inside a single change: the reader does not have to know which surfaces exist across a workspace, only whether the one in front of them has a second person on the other side of it.

⛔ **REJECTED: naming which surfaces already meet the condition.** An earlier body asserted the condition was "already met" and listed the projects that met it. A canon item installs into arbitrary repositories, so a named project asserts point-in-time state that is false in most of them and stale in the rest, with no error either way. The predicate replaces the list: an agent applies it to the surface in front of it rather than checking membership in a roster it cannot see. Recorded because the list was doing real work — it was there to say the floor is in force now rather than deferred — and the replacement has to carry that load, which it does by binding on a condition the reader can check rather than on a state someone else observed.

⛔ **REJECTED: citing the reviewer lens by file and line number.** The body cited it as `architecture-principles.md:313,:317`. Those lines now land on P-TDDPairs; the accessibility material moved when the file grew. A line citation resolves to a real file at a real offset saying something else, so it never errors and the reader gets no signal that the lookup failed. P-AgentPrimarySource's rule AP1 requires identity to be content-anchored, never line-anchored, for exactly this reason. The lens is P-HeterogeneousReviewers, whose rule H1 draws a reviewer by the surface touched. Recorded because the failure is silent by construction and the obvious repair — updating the numbers — reintroduces it on the next edit.

The floor is enforced per change rather than by a sweep. The value states it as a hard requirement, binding whoever chooses the path; the reviewer lens checks the change against it afterwards. The two are not substitutes for each other — the requirement is what makes the accessible path the default, and the reviewer is what catches the case where it was not taken.

Open: the floor names no standard. "Meets the floor" is therefore not falsifiable from the words alone, and two readers can disagree about whether a surface clears it without either being wrong. Which standard, and at which conformance level, is not settled here.
