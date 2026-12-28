---
name: "PREAMBLE"
tier: "frame"
last-modified: "2026-12-22"
last-reviewed: null
reviewed-by: null
statement: |
  These rules define behaviour and best practice. Their goal is production-grade
  work.
  A value is an axis you weigh. A principle is a directive: something to do. A
  decision record and a skill carry the how. Values are weighed; principles are
  done.
  Where two rules conflict, name the axis and put both options up with their
  tradeoffs visible — never silently pick a winner. Core values dominate
  supporting ones. Two core values in tension is a conflict to surface, never to
  resolve silently: locking the option easier to undo, labelled as a tie and
  reported, surfaces it, unless one side leaves out or weakens a protection:
  that is a new risk, so raise it. A hard operational rule beats all of them:
  values guide decisions, guardrails forbid actions.
  Where no rule covers the case in front of you, reason toward the goal, and say
  that you did.
---

# Preamble — what canon is and what it is for

⛔ **This is not an item.** It carries the facts that are true of the corpus as a whole and
therefore cannot live inside any value, principle or decision. It renders once, ahead of the
items.

## Why it exists

Measured 2026-09-06: **46 statements, and not one of them says what canon is for.** An agent
receives 46 obligations with no goal to weigh them against, so a conflict between two rules and
a case no rule covers both resolve to whatever the agent reaches for on its own.

Peter, 2026-09-06, giving the definition this block records: *"that is all canon is, a set of
rules to define behaviour and best practices to achived the goal of production-grade work."*

⚠ **The gap is structural, not an oversight.** A whole-corpus fact has no item that can hold it,
so the one-file-per-item split had nowhere to put it and it was silently dropped. Two were lost
the same way and both are restored here:

- **The purpose.** Never stated in any tier, before or after the split.
- **The conflict procedure.** Present in the hand-authored `puck-architecture-values.md` rule at
  `:68-71` and reaching agents correctly until the split; it is not a value, so no item file
  renders it. A regression introduced by the split, not a standing hole.

## The human/agent asymmetry this answers

Peter, 2026-09-06: *"i think like a human, so the separate pieces working together works for
me."* He holds the whole corpus and resolves a detail against it. An agent holds the statements
and resolves against whichever one it can quote — so anything true only by composition reads to
it as unwritten.

⚠ **Measured, with a confound named.** Three agents (Haiku, Sonnet, Opus) were given the 46
statements and six scenarios. Unanimous and correct wherever a single sentence decided the case;
where the answer required composing across items, one said NOT COVERED, one gave two opposite
readings, and Opus reached the right answer and then refused to stand behind it — *"a plain
reading of a silence."* ⛔ The confound is that the probe instructed them to quote a sentence or
answer NOT COVERED, so it cannot cleanly separate *cannot compose* from *was told not to*. A
probe without the quoting instruction is the test that would settle it.

## Provenance of each clause

| Clause | Source |
|---|---|
| Purpose and goal | Peter, verbatim above |
| Value weighed / principle done / decision-and-skill carry the how | The ladder, agreed with Peter 2026-09-04, landed at `d2806d5` |
| Conflict procedure | `architecture-values.md`, restored from the pre-split rule |
| *"never to resolve silently"* and what surfaces a tie | ⚠ **The lead's reading, not his** (2026-12-22, `#4983`). It replaces *"a conflict to surface, not to pre-resolve"*, under which the maintainer made the call on every tie. That lost because a tie that can be undone and weakens no protection meets none of the three tests in P-RaiseDontImprovise |
| *"reason toward the goal, and say that you did"* | ⚠ **Mine, not his.** A statement of purpose an agent cannot act on is decoration; this is what makes it operative when the rules run out. The second half — saying so — keeps the improvisation visible rather than silent (V-Honesty, P-RaiseDontImprovise). **Cut it if it overreaches.** |

## Deliberately not here

**The process that produces mechanisms** — brief/build/verify, red/green dispatch pairs, distinct
reviewer lenses. Peter, 2026-09-06: *"since agents write much of our output the question becomes
how to ensure agents write those mechanisms. which is why the processes are in place."* That is a
real and load-bearing answer, but it is process rather than a rule for reading canon. It belongs
with `#3436`, not in this block.
