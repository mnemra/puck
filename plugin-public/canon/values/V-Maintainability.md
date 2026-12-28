---
name: "V-Maintainability"
tier: "core-system-property"
title: "Maintainability"
last-modified: "2026-09-06"
last-reviewed: null
reviewed-by: null
statement: |
  Changes land minimally; a refactor leaves callers untouched.
  Modules hide design decisions rather than data, so the decision can change
  without rippling. Strong coupling stays inside one encapsulation boundary
  and only weak forms — named symbols, types — cross it.
  Do not abstract everything: duplication is far cheaper than the wrong
  abstraction.
---

Changes land minimally. A fix isolates to the smallest possible surface; a feature lands behind one seam; a refactor leaves callers untouched. The unit goal is **minimum-blast-radius fix**: when a change is needed, the architecture supports isolating it. When the minimal fix would require a sprawling rewrite, that is a signal of a deeper architectural problem — surface the restructure as a separate task rather than expanding the immediate fix.

The discipline operates at three layers. Modules hide design decisions rather than data, so that the decision can change without rippling — a deep module with a small interface absorbs change, a shallow module exports it. Coupling decays with distance: strong forms (shared meaning, shared algorithm, positional dependency) live within a single encapsulation boundary; only weak forms (named symbols, types) cross module boundaries. Changes land behind seams, abstractions, or toggles that bound where the change reaches; large changes land as sequences (introduce the seam first, then change behavior behind it) rather than in lock-step across modules.

⛔ **REJECTED: the statement carrying the isolation enumeration, the rule of three, and the debt clause.** Three directives, all of them P-MinBlastRadius's and all still shipping from its statement: "a fix isolates to one module, a feature lands behind one seam"; "extract an abstraction on the third occurrence, and only when it deepens"; and "where that is not possible the architecture is reporting structural debt — surface it as a separate restructure task rather than expanding the change." What the value keeps is what it trades on — changes land minimally, modules hide design decisions, and duplication is far cheaper than the wrong abstraction. The refactor-leaves-callers-untouched clause is kept rather than cut, because no principle statement carries it. Recorded because the three read as the substance of maintainability rather than as directives on loan, and because the natural repair when the value looks thin is to paste them back — which would put one ruling in two shipping statements.

Maintainability composes with Simplicity (fewer mechanisms are easier to maintain) and with Reversibility (a fix you can revert minimally is one whose blast radius is bounded). It trades off against premature generality — the discipline is *not* "abstract everything"; it is "abstract on the third occurrence, when the abstraction deepens rather than thinning." Duplication is far cheaper than the wrong abstraction (a practitioner heuristic — Metz — with no controlled study either way as of 2026-07); the rule-of-three is the extraction trigger and the depth test is the gate.

Where the codebase resists isolation — a fix that requires touching ten files in lock-step, a change to a constant that ripples to twenty callers, a new feature that needs three modules to know about each other — the architecture is reporting a debt. Name it. Decide whether to pay it now or later, but do not paper over it by expanding the fix.

