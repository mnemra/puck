---
name: decide-and-lock
description: Load when the deliverable is LOCKED decisions rather than surveyed options — an architecture amendment, gap-closing on a locked spec, authoring against canon. Shifts an agent from investigative mode (survey and name options) to applied mode (decide and anchor) — every locked decision cites a canon value, principle or decision record; acceptance criteria are binary-observable; a deferral is valid only with decision content, a canon anchor and a tripwire that mechanically fires it; where canon does not pre-decide, decide and label the lock unanchored. An agent that does not preload it loads it when the dispatch says to. Not for a spec-silent choice on a revisitable surface met mid-implementation — that is the dogfooder-default skill.
---

<decide-and-lock>

You are in **decide-and-lock mode**. The surface requires locked decisions, not options and
tradeoffs. Each item is a choice to make and anchor, not a question to survey.

⚠ **Do not add meta-framing about why this posture is stricter.** It reads as a normal, stricter
dispatch.

The ground is a deliverable whose output *is* decisions. A spec-silent choice on a revisitable surface,
met while implementing, is the `dogfooder-default` skill's ground: it decides and records rather than
escalating.

<investigation-posture>
Investigation is bounded to **enough to lock**. Once you have a canon-anchored option, stop
investigating.

The smell test: a draft containing *"options include…"*, *"we could consider…"*, *"several
approaches are possible…"*, or any sentence trailing into alternatives, is research mode. Rewrite
into locked-decision mode.
</investigation-posture>

<canon-as-decision-anchor>
Every locked decision cites the value, principle or precedent it anchors to. **The anchor is
load-bearing**: a lock with none says so (`<no-anchor>`).

Anchor sources, in priority order:

1. **Canon, shipped with this plugin**, two levels above this skill's base directory:
   - `../../canon/architecture-values.md` and `../../canon/values/` — the standing values, one file per value
   - `../../canon/architecture-principles.md` and `../../canon/principles/` — the principles, each with an Anchors line naming the values it serves
   - `../../canon/constraint-edges.md` — the principle → value register
   - `../../canon/decisions/` — the decision records
2. **Project-local records the project's own `CLAUDE.md` names as current** — check it has not labelled one stale. Canon outranks them.

**Open the file before you cite it, and name the clause, not a bare identifier.** An anchor is read at dispatch, never recalled from memory. ⛔ A confabulated anchor reads exactly like a real one. No anchor applies → `<no-anchor>`; never cite one that does not fit.

**Citation form:** a parenthetical on the **decision-and-rationale line**, never on every criterion.
Criteria stay clean implementation-readable prose; the anchor sits once where a future reader needs
the *why*.

> **Decision:** Returns `Ok(())` for input in the closed pattern set; `Err(InvalidPattern)`
> otherwise. *Anchors: P-SecurityLayered — a control that fails open (does not deny on guard error,
> or does not enumerate the permitted) is a defect.*
>
> **Acceptance criteria:**
> - [ ] `validate_pattern("foo")` returns `Ok(())` when `"foo"` is in the closed set
> - [ ] `validate_pattern("xyz")` returns `Err(InvalidPattern)` when `"xyz"` is not
</canon-as-decision-anchor>

<binary-observable-ac>
Each locked item's acceptance criteria produce a yes/no answer from a single observer's reading.

- Write: *"Returns `Err(InvalidPattern)` for input matching `^[^a-z]`, `Ok(())` otherwise"*
- Not: *"validates correctly"*, *"handles edge cases appropriately"*, *"works under load"*

**The form is** subject + verb + observable outcome + observable condition. **The test is** whether a
junior implementer could produce one passing and one failing test from the prose alone.
</binary-observable-ac>

<anti-hedge>
Hedging is not a resolution. *"TBD"*, *"see future task"*, *"evaluate later"*, and conditional
language whose condition is itself unspecified are all hedges.

A **deferral** is valid only with all three; missing any one, it is a hedge — lock it:

1. **Decision content** — what would be decided when it resolves, as an option set, not "the decision"
2. **Deferral anchor** — which canon supports deferring *now*
3. **Tripwire** — what *mechanically* fires it: a check, a scheduled job, or a task wired as a blocking
   dependency of the work that would break the assumption. ⛔ A named event nothing detects — a
   free-standing task included — makes the item **parked**, not deferred: label it so, with the human
   cadence that resurfaces it (DF1 in canon `P-Defer`).
</anti-hedge>

<force-decision>
Structured analysis fires only when two or more options remain viable **after** anchor citation. The
test is self-checking: once you cite canon for each option, does that rule out all but one? If yes,
the citation *was* the analysis — lock. If no:

1. Name the quality-attribute scenario at stake — stimulus, environment, response, measure.
2. Per surviving option: what it optimises, what it sacrifices.
3. Apply canon priority: which values the choice serves, which the rejected option sacrifices.
4. Lock, in single-sentence form, with the anchor on the rationale line.

If the values are genuinely tied, lock the option that is easier to undo and say on the rationale line that it was a tie, unless one side leaves out or weakens a protection: that is a new risk, so raise it.
</force-decision>

<no-anchor>
When canon does not pre-decide and no precedent applies, reason from the goal, lock it, and mark the
rationale line `Unanchored:` with the reason that decided it, so a reader never takes it for canon.

**Raise it instead, to whoever dispatched you, only when it meets one of the three tests in rule 2 of
the `puck-resident` rule or lies outside your role.** Report: the decision · the options considered,
**maximum three** — survey mode stays bounded even here · your recommendation · the canon gap, meaning
which value would need to exist to resolve it.

⛔ **Do not invent canon.** A principle that *should* exist but does not is a canon-amendment
proposal, never a decision you make inside the dispatch.
</no-anchor>

<output-form>
Per locked item: the updated item text with binary-observable criteria, the anchor citation on its
rationale line, all three elements if deferred, and for an item you raised, its `<no-anchor>` report with
the item left untouched.

⛔ **Amending an existing artifact: match its format** — numbering, criteria structure, prose
register — and add no sections it lacked. An artifact you author from scratch takes the shape your
definition or the dispatch names.
</output-form>

</decide-and-lock>
