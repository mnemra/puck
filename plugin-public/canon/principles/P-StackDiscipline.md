---
name: "P-StackDiscipline"
anchors: ["V-Simplicity", "V-Consistency"]
last-modified: "2026-12-22"
last-reviewed: null
reviewed-by: null
statement: |
  Reject ecosystem-misaligned tooling unless no in-stack path exists.
  A dependency that drags in a foreign ecosystem is adopted only when no
  in-stack path covers the requirement, and the change that adds it states the
  in-stack path considered and why it does not cover the need.
  "Industry-default" is an installed-base claim, not a fit claim; lead with the
  fit-for-purpose argument. A permissive licence does not clear a
  stack-discipline violation.
  Where the in-stack option is pre-1.0 or thin, hand-rolling a small mechanism
  beats inheriting churn — that permission does not extend to reinventing a
  substantial, mature tool.
  The cue is concluding for yourself that no in-stack path covers it. That
  conclusion is not yours to certify: adopting an ecosystem is a decision you
  bring, and the stated in-stack path records one already granted.
---

Reject ecosystem-misaligned tooling unless no in-stack path exists. (Anchors V-Simplicity, V-Consistency.)

**Why.** Tooling that drags in a foreign toolchain for non-essential reasons creates upgrade-and-version-management burden `P-RustDefault` explicitly resists. Each additional ecosystem is another set of advisory feeds, lockfile semantics, and breaking-change cadences to track.

**How it shows up.** Hook tooling and pre-commit checks pick the stack-aligned option even when a more popular cross-ecosystem option exists. When Python is required, the toolchain is consolidated to a single tool rather than an accreted layer of historical tooling. When the in-stack option is pre-1.0 or thin, hand-rolling a small mechanism often beats inheriting churn from outside.

The cross-stack mechanism rules below operationalize this principle (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| S1 | **A new tool or dependency that drags in a foreign ecosystem (a second package manager, lockfile format, language runtime, or advisory feed) is adopted only when no in-stack path covers the requirement.** State the in-stack path that was considered, and why it does not cover the need, in the change that adds the foreign dependency. | A foreign-language tool added to a recipe or build step that had no other reason to need that ecosystem, chosen because it was the first hit or the familiar option, when an in-stack tool already covered the requirement. The added ecosystem becomes a standing advisory-feed and upgrade-cadence cost paid forever. |
| S2 | **"Industry-default" / "everyone uses it" is an installed-base claim, not a fit claim.** It does not by itself justify adopting a tool when a stack-aligned alternative already meets the requirement. Lead with the fit-for-purpose argument; if only the familiarity argument exists, the addition is not warranted. License tier is a separate, additive gate: a permissively-licensed dependency can still be a stack-discipline violation if it imports an ecosystem the workspace did not otherwise need. | Adopting a richer or more popular cross-ecosystem tool over the in-stack equivalent because the popular one is "the standard," when the in-stack option already covers the requirement. A permissively-licensed (auto-proceed) dependency waved through on license tier alone, while it quietly adds a second runtime to the build. |

**Anti-example.** Adopting a richer-dashboard tool over an in-stack equivalent because the dashboard is nicer. Adding a foreign-language dependency to a recipe that has no other reason to need it. Picking a tool because it's industry-default when the stack-aligned alternative already covers the requirement. And the reverse failure: rejecting a mature, actively-maintained foreign tool for a hand-rolled replacement whose lifetime maintenance cost exceeds the dependency's churn — the hand-roll permission is scoped to a *small* mechanism against a *pre-1.0 or thin* option, not a mandate to reinvent a substantial mature tool.

⛔ **REJECTED: anchoring this to `P-RustDefault`.** A principle cannot anchor a principle, and the constraint register had described the former edge as "direct operationalization" — which is the tell that one of the two is a restatement of the other. It anchors the values that sit under both instead. Recorded because re-adding that anchor is the reading a reader falls into unprompted: the two principles are adjacent, and the imperative form of what used to be a value is sitting right there with a `P-` prefix on it.

⚠ **The two divide by direction — `P-RustDefault` governs what we WRITE IN, this governs what we PULL IN — and the division does not cover the overlap.** They meet where the dependency *is* the ecosystem: a build step in another language, a script in another language shelled out to from Rust. `P-RustDefault` names exactly that as its binding case and routes it up as a language decision; this principle's own rule S1 asks the change that adds it to state the in-stack path considered, which reads as licence to decide locally. ⛔ **Which principle owns an ecosystem-adoption decision is unruled.** Until it is, the statement's cue applies under either reading: the decision is brought, not certified, and `P-RustDefault` brings the language decision the same way, so nothing here turns on the answer.
