---
name: "P-HeterogeneousReviewers"
anchors: ["V-Honesty", "V-Quality"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Confidence comes from more distinct lenses, never from more reviewers.
  A touched surface draws the reviewer whose lens covers it; a surface no lens
  covers draws no reviewer, not a default one.
  The same model fanned out is not heterogeneity: count distinct lenses, not
  dispatches, so two same-model passes over one artifact are one cross-check
  rather than two. Vary the model tier as well as the lens where review
  judgment is load-bearing.
  Author and reviewer are separate participants, at document granularity and
  within a single draft.
  Scope a reviewer brief to one review tier and one surface; load a
  lens-specific skill only when the diff touches that surface.
---

Reviewers are heterogeneous specialists, layered by surface. (Anchors V-Honesty, V-Quality.)

**Why.** Multiple copies of the same model converge on the same blind spots — the homogeneous LLM-on-LLM echo failure mode. Heterogeneous specialists each apply a distinct domain lens (security, operations, accessibility, voice, test design, research, perspective) and surface different findings. Layering is by surface touched, not by routine fan-out.

This is the algorithmic-monoculture failure formalized outside the workspace. A collection of decision-makers running the same construction is susceptible to correlated failure even when each is individually more capable (Kleinberg & Raghavan 2021). Shared components (same base model, same training data) homogenize outcomes by construction, not merely by coincidence of heuristic (Bommasani et al. 2022). Same-model evaluation also carries a measurable self-preference bias (Panickssery et al. 2024): a copy reviewing a sibling's output is biased toward the patterns it shares with that sibling, compounding rather than correcting the shared error. The literature's prescribed fix is evaluator diversity by construction (Verga et al. 2024), which is what "heterogeneous specialists, layered by surface" operationalizes, with model-tier diversity added where review judgment is load-bearing (the perspective-versus-judgment split: the assigned lens selects which reviewer, the model tier selects the judgment depth, and the two choices are independent).

**How it shows up.** A code-and-security reviewer is on every change. Other specialists join when their domain is touched: UI changes draw an accessibility-and-design reviewer; deploy or CI changes draw an operations reviewer; external-facing prose draws a voice-and-clarity reviewer; backend logic implemented by one perspective draws a different perspective lens. Briefs are scoped to a single tier — discovery review surfaces requirement gaps, architecture review surfaces mechanism choices, execution review surfaces migration concerns. Mixing tiers produces noise.

The heterogeneity also catches factual errors the originating author would not have surfaced alone. A worked instance: a decision record claimed a release tool enforced a path-coverage check; the operations reviewer's distinct lens verified the tool's actual mechanism (commit-message matching, no path coverage) and surfaced the unverified claim before it shipped. Without the heterogeneous-reviewer pass the false mechanism would have landed, and subsequent specs would have built on it. Heterogeneity is a Honesty mechanism, not only a quality mechanism.

Heterogeneity also compounds over time through the review-mining loop. Because distinct lenses produce distinct findings (a homogeneous set produces correlated findings that collapse to one), the review corpus accumulates a diverse finding stream worth mining. Recurring findings get extracted and embedded into the relevant skill or agent profile, so the next review no longer has to re-find them. The Maintainability review (findings landing in the stack skills) and this principles series (review findings landing as canon amendments) are worked examples: heterogeneous review produces distinct findings, distinct findings become an embedded rule, and the finding stops recurring. A homogeneous reviewer set short-circuits the loop at the first step, because correlated reviewers produce the same findings, collapsing the diverse input stream the loop depends on.

The mechanism rules below operationalize this principle (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| H1 | **Select reviewers by lens, not by name or count.** A touched surface draws the reviewer whose lens covers it; a surface with no matching lens draws no reviewer, not a default one. Confidence does not come from more reviewers. It comes from more *distinct* lenses. | Adding a second reviewer "to be safe" when the second carries no lens the first lacks: correlated draws add confidence, not coverage. |
| H2 | **Same model fanned out is not heterogeneity.** Re-running one agent on one artifact, even across separate dispatches, produces correlated errors by construction (shared base model). Heterogeneity requires a distinct *lens*; where review judgment is load-bearing, a distinct *model tier* strengthens it. | Dispatching the same reviewer three times for confidence, or treating two same-model passes as an independent cross-check. |
| H3 | **Author and reviewer are separate participants at dispatch time.** The participant who produced an artifact does not gate it; a distinct lens does. This holds at document granularity (implementer is not reviewer) and at sub-document granularity (a second-lens cross-check on one's own draft before it hardens). | A single agent writing tests, implementation, and self-review in one pass: assertions relax to make its own output pass. |
| H4 | **One tier and one surface per reviewer brief; load lenses conditionally.** A reviewer brief is scoped to a single review tier (discovery, architecture, or execution) and the lens-specific skill loads only when the diff touches its surface. Tier-mixing produces false positives at every tier; always-loading every lens burns context and dilutes signal. | A brief asking one reviewer to flag requirement gaps, mechanism choices, and migration concerns at once; or every security sub-lens loaded on a diff with no matching surface. |

⛔ **REJECTED, beside H2: reading "the same model fanned out is not heterogeneity" as a bar on two same-model reviewers.** It is not. The lens is what selects the reviewer and the model tier is an independent lever on judgment depth, so two *distinct lenses* on one base model are two lenses — heterogeneous, and weaker than they would be across tiers. What H2 forbids is the *count*: re-running one lens and reporting it as more coverage. Recorded because the strict reading is the one an agent reaches on its own, and it is expensive in the wrong direction — it makes the principle unsatisfiable in any single-vendor setup and invites skipping review entirely.

**Anti-example.** Running the same reviewer three times for confidence. Adding a generic-purpose reviewer that duplicates an existing lens. Putting tier-mixed findings in one reviewer brief — the result is false-positive findings at every tier.

