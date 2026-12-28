---
name: "P-GuaranteeByMechanism"
anchors: ["V-Quality", "V-Observability"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Enforce a guarantee with a mechanism that fails loudly when violated — a
  test, schema constraint, type, lint or hook — never with a convention a
  future reader must recall.
  Structuralize a recurring, mechanically-detectable friction rather than
  restating it as prose. A class that produces no signal when it fires
  structuralizes on first sighting, because "has this happened often enough
  to be worth fixing" is unanswerable for that class by construction.
  Mechanism over convention, not over judgment: where a violation can be
  computed, enforce it; a taste or intent call stays a reviewed judgment.
  The cue is reaching for prose because no mechanism is at hand — a rule
  file, a comment, a line in the instructions. Where the violation can be
  computed, build the detector or raise that it cannot be built; writing the
  convention down is not the smaller version of doing so.
---

An author enforces a guarantee with a mechanism that fails loudly when violated, not a convention a future reader must honor. (Anchors V-Quality, V-Observability.)

**Why.** A correctness or safety guarantee carried by convention — "remember to fail closed," "don't force-push unnecessarily," "keep the two lists in sync" — holds only as long as every future reader recalls it at the right moment. Under agent authorship that assumption breaks silently: the convention is not in the dispatched agent's context, so the guarantee does not fire and nothing reports its absence. A mechanism that fails loudly when violated — a failing test, a schema constraint, a type-level token, a content hash, a lint, a hook — moves the guarantee out of memory and into the artifact, where a violation is a visible failure (the Observability tie: the guarantee's breach is *observable*) rather than a silent no-op (the Quality tie: the guarantee actually holds). The same reasoning extends to friction: a recurring, mechanically-detectable friction (a wrong subcommand, a renamed flag, a disallowed command shape, an omitted required field) is *structuralized* — retired by an alias, hook, default, or lint that makes the error impossible or self-correcting — not restated as prose, because prose depends on recall and a structural fix does not.

**How it shows up.** This is the general form of a discipline the canon first carried as separate domain-scoped instances, now named as their parent so it fires for a guarantee surface in *any* domain rather than only the surfaces someone already wrote a rule for. ⚠ **The instances below are examples of the property, not its limit** — a surface none of them names is inside this principle, and that is the whole reason the parent was named. **DF1** (a deferral names what *mechanically* fires it) is guarantee-by-mechanism on the deferral surface; **TS2** (an execution-gating enumeration ships its reconciliation check in the same change) on the coverage-scope surface; **MB1**'s consolidation clause (the third-occurrence extraction fires on a review-time scan, not on recall) on the deduplication surface; **R4**'s language-agnostic control-integrity clause on `P-SecurityLayered` on the security surface. Each is back-linked to this principle at its site, and each stays self-contained at its own site so the reader arriving through a citation gets the whole rule.

⚠ **The first-sighting rule for silent-failure classes lives in the statement, not in an operational rule below it.** It reached agents through a project-instruction rule named `structuralize-recurring-friction`, which no longer exists in any live instruction file — verified 2026-09-04, the name now resolves only inside canon's own text and archived session carriers. A guarantee whose only home is a file nobody can open is this principle's own failure mode, so the clause was moved up rather than repointed.

**The boundary.** The principle governs guarantees that are *mechanically detectable* — where a violation can be computed, it is enforced by a mechanism, not entrusted to a convention. A judgment-laden discipline (a taste call, an intent check) has no loud-failing mechanism to carry it; forcing one produces a check that fires on the wrong thing. Where a guarantee cannot be mechanized it stays a reviewed judgment (P-ShiftLeft, P-HeterogeneousReviewers), not a false mechanism. This is *mechanism over convention*, not *mechanism over judgment*.

**Anti-example.** A fail-closed rule landed scoped to one language, inside that language's review skill. One day later a control surface written in a different language shipped two paths that failed *open* (`#790`). The rule existed and the guarantee did not fire: it lived as a convention scoped to one skill rather than as a mechanism that fires on any control surface. This scar is the reason the parent exists — parallel domain-scoped re-derivations do not make a guarantee fire for a surface none of them named; a parent that states the general discipline does. The live home for those rules, in language-neutral form, is the **control-integrity** skill. Maintainability cross-link: structuralizing a recurring friction is the same move `P-MinBlastRadius` makes at the code layer (MB1), generalized here to any mechanically-detectable guarantee.

