---
name: "P-PerRepoFirst"
anchors: ["V-Simplicity", "V-MigrationCost"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Build per-repo first; extract a shared artifact on the rule of three.
  When two repos solve the same problem, keep each repo's implementation
  local.
  Create the shared crate only when a third repo adopts the same shape, or
  when divergence between two becomes a recurring friction source.
  Carve-out: where the shared abstraction is itself the published deliverable
  — a library or plugin whose contract is the product — shared from day one is
  correct.
  The cue is a second repo needing the same shape with no obvious home for
  the contract. That is two, not three: copy it, and raise where the contract
  should be recorded rather than creating the shared artifact to have
  somewhere to put it.
---

Per-repo first; extract on rule-of-three. (Anchors V-Simplicity, V-MigrationCost.)

**Why.** Premature extraction creates a standing shared artifact every reader and every tool has to reason about before the shared code earns its keep — and one that now sits *between* repos, where no single repo's instructions describe it. Extraction shapes that grow from observed reuse beat shapes built from speculation about what the reuse will look like.

**How it shows up.** Duplication across two repos is the expected resting state, not a defect awaiting cleanup. Shared crates emerge when three repos diverge in non-trivial ways on the same problem — not before. Carve-out: when the shared abstraction is itself the published deliverable — a library or plugin whose contract is the product other parties consume — shared-from-day-one is correct, because the contract is the thing being shipped, not an unearned internal artifact.

⛔ **OPEN — where a cross-repo shared contract gets recorded.** This principle previously directed the contract (a trait, an interface, a single decision record) into **workspace canon**, with implementations staying per-repo. That home no longer exists: `D-AdrTwoTierSystem` was superseded by `D-ProjectIsARepo`, so there is no tier above the repo for a decision to live in, and the shared task tracker is a coordination channel rather than a decision home. The instruction was removed rather than repointed, because repointing it would be inventing the answer. ⚠ **The unresolved half is real and will recur at the two-repo moment**: the contract still needs a home, and the only two candidates left are a copy in each repo (which then drifts with nothing to catch it) and a record in whichever repo owns the contract (which the other repo cannot read as instructions). Raise it; do not settle it by creating the shared artifact, which is the failure this principle exists to prevent.

The mechanism rule below operationalizes this principle at the cross-repo scope (anti-example-anchored, same form as the P-MinBlastRadius rules; it governs shared-crate birth, distinct from the within-codebase extract-on-third rule P-MinBlastRadius owns):

| # | Rule | Anti-example |
|---|------|--------------|
| PR1 | **Implementations stay per-repo until three repos diverge on the same problem.** When two repos solve the same problem, keep each repo's implementation local. Create the shared crate only when a third repo adopts the same shape, or when divergence between two repos becomes a recurring friction source. (Cross-repo scope. The within-codebase "extract on the third occurrence" rule is owned by P-MinBlastRadius and lives in the stack review skills' `<code-maintainability>` blocks. PR1 governs *shared-crate* birth, not *function* extraction.) | Building a shared crate for a problem only one repo has, on the assumption others will eventually need it. This creates a standing artifact every reader and every tool must reason about before the shared code has earned its keep, and locks in a reuse shape guessed from a single use site before observed reuse could reveal the right one. |

**Anti-example.** Building a shared library for a problem only one repo has, on the assumption others will eventually need it. Building shared image pipelines or scaffolding before any repo has demonstrated the need.

