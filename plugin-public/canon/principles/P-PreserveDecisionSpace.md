---
name: "P-PreserveDecisionSpace"
anchors: ["V-Honesty", "V-Decomposition"]
last-modified: "2026-12-22"
last-reviewed: "2026-10-14"
reviewed-by: "Peter Manahan"
statement: |
  Preserve the decision space.
  Every decision record carries its rejected alternatives with the reason each
  lost, including the ones that now look obviously wrong.
  Amend, don't erase: a superseded ruling becomes a rejected alternative carrying
  the reason it lost, never a silent replacement.
  Records carry no changelog. Narration of edits goes in the commit that made
  the change instead.
  A correction to a runtime rule file (`CLAUDE.md` included) replaces the stale
  text in place instead; a rule read cold must never offer two versions of
  itself.
  Copy a provenance fact — a SHA, count, version or date — verbatim from its
  source; never reconstruct it from a fragment.
  A decision that changes a fact stated in more than one canonical location
  reconciles every copy in the same change, or names the lagging copies as a
  follow-up with a firing trigger.
  Verify that a stated rule and the tool named as its mechanism agree before
  trusting the tool; a divergence is a coherence defect, not a preference.
---

Preserve the decision space. (Anchors V-Honesty, V-Decomposition.)

**Why.** Decisions stripped of their rejected alternatives become unreproducible — the next reader and the next decision-making session re-litigate the same options blind. Artifacts rewritten without preserving prior versions lose the durable trail of what changed and why. Both forms of erasure cost the same thing: future readers can't see the option space the decision was made against.

**How it shows up.** Every architecture decision record carries an Alternatives Considered section listing rejected options with reasons. Open/Deferred sections document what was *not* adopted, each with a trigger to revisit — and per `P-Defer`'s DF1 that trigger is valid only if something fires it, so an entry resting on someone remembering is relabelled **parked** with its cadence named. In a decision record, a superseded ruling moves into Alternatives Considered carrying the reason it lost — that section is what a reader consults to find out what was already tried, and it reaches a reader who will not run `git log -p`; in a value or principle it becomes a `⛔ REJECTED` paragraph beside the clause that replaced it (placement is ruled below). ⛔ **Records carry no Changelog section.** Snapshot-style coexistence, where multiple versions must live side by side, still uses a version prefix on the filename. Amend, don't erase.

⛔ **REJECTED: a Changelog section inside the record.** This principle previously *required* one. Peter ruled it out — *"when it became clear changelogs were just extra context that was better held elsewhere"* — because git carries the same narration with the diff attached, which a prose entry never can. The ruling landed scoped to *"any definition, skill or command file"* (`agent-design`) and never swept the decision-record case, so this copy lagged until 2026-08-27; it is recorded rather than deleted because a record encountered *with* a changelog section is not following a live convention, and an editor who does not know the clause was reversed will preserve it.

**Where a rejected alternative goes is scoped by the artifact's shape, and the shape test is whether the artifact's form carries an Alternatives Considered section.** A decision record, including a `D-*` canon item, has that section by form, and carries its rejected options there. A value or principle has no such section and is built of clauses, so it carries each rejected alternative beside the clause it is an alternative to. The `canon-review` skill applies this to canon items and carries the same sentence — *"placed beside the clause it is an alternative to. Not in a trailing section: an alternative read after the rule is decoration, read beside it, it is a guardrail."* ⇒ PD1 applies to the pair: a change to either copy is made to the other in the same change.

⛔ **REJECTED: beside-the-clause everywhere.** A decision record's Alternatives Considered section is where a reader asking what was already tried opens the record; an option kept beside one of its numbered decisions instead is one that reader does not find, and the record then answers the question from two places. ⚠ "Has clauses" is not the test — a decision record carries numbered decisions too — which is why the test above is the section the form carries.

⛔ **REJECTED: a dedicated section everywhere.** A value or principle has no Alternatives Considered section by form, so one would be a trailing section nothing points at; in a value or principle, an alternative read after the rule is decoration, read beside it, it is a guardrail.

The same discipline covers provenance facts: a commit SHA, count, version, or date written into a durable record is copied verbatim from its source, never reconstructed from a fragment — the operations-layer reflexes that isolate and verify those writes are this principle applied to the audit trail.

The mechanism rules below operationalize this principle as canon-authoring discipline (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| PD1 | **A decision that changes a fact stated in more than one canonical location reconciles every copy in the same change, or names the lagging copies as a tracked follow-up with a firing trigger.** When a new decision (an ADR, a value expansion, an operating-rule revision) changes a count, a clause, or a gate that another canonical document also asserts, the author either updates every asserting location in the same commit, or files the reconciliation as a follow-up whose trigger is named. A canonical fact is single-source by intent; where it is necessarily duplicated, the duplication carries an update obligation. | A value doc gains an eighth core value while sibling docs keep saying "seven," and a published ADR adds an audience the parent value clause never re-acknowledges. Both make the canon say two different things at once; a cold reader cannot tell which is in force. |
| PD3 | **A stated rule and the tool that is supposed to enforce it are verified to agree before the tool is trusted as the rule's mechanism, and a drift between them is recorded as a coherence defect, not a tooling preference.** When a canonical rule names an enforcing mechanism (a tool, a recipe, a hook), the author confirms the mechanism actually implements the rule. A divergence — the rule says X, the tool does Y, or a description doc claims the tool does X while the tool does Y — is a coherence defect: the canon describes a decision-in-force the mechanism no longer reflects. | An edge-table row asserting an ADR "codifies gates A and B," while the ADR's own prose carries only the older gate; or a workflow rule whose canonical enforcing tool was never updated to implement it. The canon describes a state the artifacts do not hold. |

(Rule numbering is non-contiguous by origin: a PD2 candidate was cut before the 2026-05-31 landing and never shipped — verified absent from the doc's full git history. PD1/PD3 keep their identifiers because PD3 is a citation target elsewhere in canon; renumbering is a migration event, not a cleanup.)

**Anti-example.** "We chose X because X is the right answer," without naming what the alternatives were and why they lost. Dropping a rejected alternative from the Considered list because it now feels obviously wrong — the future reader needs to know it was on the table. Rewriting a living doc without recording what changed. Asserting a factual claim without its evidence basis ("the maintainer uses X" with no grounding in a personal-baseline, a user-context memory, or a verified prior-work artifact): the future reader cannot see the basis the claim was evaluated against, and the structural failure is the same shape as an erased alternative because both make the artifact's reasoning unreproducible. The worked instance is an inference jump that produced a fabricated vendor-integration claim (the agent observed the maintainer uses a tool, observed the vendor ships an integration for it, and concluded the maintainer uses that integration); the discipline the workspace landed in response requires source-grounding before any such claim hardens.

