---
name: "P-MinBlastRadius"
anchors: ["V-Maintainability", "V-Consistency", "V-Reversibility"]
last-modified: "2026-11-02"
last-reviewed: null
reviewed-by: null
statement: |
  A change reaches only as far as the architecture lets it: a fix isolates to
  one module, a feature lands behind one seam. Where that is not possible the
  architecture is reporting structural debt — surface it as a separate
  restructure task rather than expanding the change.
  Extract an abstraction on the third occurrence, and only when it deepens;
  the consolidation fires on a review-time scan, not on recall.
  Re-inline a wrong abstraction and re-extract it; never patch it with another
  flag parameter.
  One verb per operation and one noun per domain concept, across the codebase.
  Cross-module coupling is by name and type only.
  A change touching N modules in lock-step is a defect: the first commit
  introduces the seam, later commits change behaviour behind it.
  A risky change to an always-on path gets a toggle only if the plan states a
  flip reaches users faster than a rollback.
---

A change reaches as far as the architecture lets it. (Anchors V-Maintainability, V-Consistency, V-Reversibility.)

**Why.** Every dependency is a propagation surface. The cost of a change is proportional to the number of files, callers, and downstream systems it touches; the architecture's job is to keep that cost small. The unit goal is that a fix isolates to one module, a feature lands behind one seam, and the rest of the codebase does not know either happened. When that isn't possible, the architecture is reporting structural debt — surface it as a separate restructure task rather than expanding the immediate change.

**How it shows up.** Modules hide design decisions, not data (Parnas / Ousterhout). Strong-form coupling stays within an encapsulation boundary; cross-module coupling is by name or type only (connascence — Page-Jones). Behavior changes land behind seams (Feathers) or abstractions (branch-by-abstraction — Hammant); a risky change to an always-on path gets a toggle only if the plan states a flip reaches users faster than a rollback (maintainer, 2026-11-02, `#4538` activity 10136). New abstractions extract on the third occurrence (rule of three — Hunt/Thomas, Fowler) and only when the abstraction *deepens* — hides a decision behind a smaller interface than the duplication exposed. Wrong abstractions get re-inlined and re-extracted, not patched with another flag parameter (Metz).

⛔ **REJECTED: risky changes ship behind toggles when feasible.** Feasible is nearly always true, so it generated toggles with no test of what they buy. Where a rollback is as fast as a flip, as on a tool installed from a zip, a toggle buys little; where a deploy takes far longer than a flip, it buys what a large operator's outage report demanded. The comparison makes the same words give each call (toggle-practice research, 2026-11-02).

Cross-stack mechanism rules operationalize this principle (anti-example-anchored — this table is the exemplar form the other principles' rule tables cite; stack-specific extensions live in the stack review skills' `<code-maintainability>` sections):

| # | Rule | Anti-example |
|---|------|--------------|
| MB1 | **Extract on the third occurrence.** Two occurrences stay duplicated; the third reveals the actual shape of the abstraction — and the extraction proceeds only when the abstraction *deepens* (hides a decision behind a smaller interface than the duplication exposed). The consolidation half fires on a review-time signal (a scan for the third near-copy at review), not on recall: under agent authorship the duplication half fires cheaply while the consolidation half silently never fires otherwise (the DF1/TS2 firing-mechanism discipline applied here — all three specialize **P-GuaranteeByMechanism**; GitClear 2026 — refactoring 21%→3.8% while block duplication +81%). | A helper extracted at the second occurrence, shaped to fit both call sites; the third arrives, doesn't fit, and the helper grows a flag parameter instead of being re-derived. |
| MB2 | **Re-inline before re-abstracting.** A wrong abstraction gets inlined back into its callers, then a new abstraction is extracted from the new pattern. Do not patch the wrong abstraction with another flag parameter. | An abstraction extended with a third parameter to handle a new case — the abstraction is wrong; re-inline and re-extract (Metz — practitioner heuristic, no controlled study either way). |
| MB3 | **Vocabulary consistency across the codebase.** One verb per operation (`fetch` *or* `get`, not both); one noun per domain concept. Project-level vocabulary doc in `ai_docs/` when scale demands. | `fetch_user` and `get_account` coexisting for the same operation shape — every reader must now check whether the two verbs hide a semantic difference. |
| MB4 | **Cross-module coupling is by name and type only.** Shared meaning, shared algorithm, positional dependency stay within a single encapsulation boundary. | Code reviewed in isolation that compiles correctly but creates non-local coupling — the diff hides connascence across module boundaries. |
| MB5 | **A change touching N modules in lock-step is a defect.** First commit introduces the seam; subsequent commits change behavior behind it. | A spec that requires changes in N modules in lock-step: the seam is missing, and the first commit should have introduced it. |

(The MB prefix is deliberate — a bare M collides with G-0004's internal M-numbering, e.g. the M9 cited in P-IterateToZero's I2.)

**V-Consistency added to the anchors, 2026-09-04.** `constraint-edges.md` has carried a `P-MinBlastRadius → V-Consistency` row with its own argued rationale since V-Consistency was coined (2026-08-16): MB3's anti-example argues a *reader* cost — "every reader must now check whether the two verbs hide a semantic difference" — which is V-Consistency's unit goal rather than V-Maintainability's ripple goal, so MB3 buys both. This item's anchors named only Maintainability and Reversibility because the per-item split (2026-08-20) transcribed the body's older `(Anchors …)` line rather than the register. The register row is the argued ruling; the frontmatter now matches it.

**Anti-example.** A spec that requires changes in N modules in lock-step (the seam is missing; first commit should introduce it). An abstraction extended with a third parameter to handle a new case (the abstraction is wrong; re-inline and re-extract). A constant whose name adds no information (`MAGIC = 3`). A module whose public interface is 60% of its line count (shallow; should deepen or merge). Code reviewed in isolation that compiles correctly but creates non-local coupling (the diff hides connascence across module boundaries).
