# Fan-out — the subtopic list, the per-subtopic brief, the synthesis brief

Read when the `<fan-out>` test in the skill has selected a fan-out. Everything in the skill's
`<brief-contents>` still holds; this file says which items each brief carries and what it adds.

## The subtopic list

One line per subtopic, written before any dispatch and kept for the synthesis brief:

```
<subtopic> — fetches: <the sources, corpora or term families this one searches>
            — not: <the sibling subtopics it stays out of>
            — known: <prior-research paths, and the shared local result's path, that already cover part of it>
```

The test for the list: no two lines share a *fetches* entry, and the lines together cover the framed
question. A line whose *fetches* repeats a sibling's merges into it. A line fully covered by *known*
is dropped; its record goes to the synthesis instead.

## The per-subtopic brief

In this order:

1. **The subtopic**, as one neutral question, and its key questions — two to four. Propagate the
   framed question's constraints (period, project, platform) in full; a subtopic Researcher cannot see
   the whole question.
2. **The siblings** — the other subtopics by name, with: *"other Researchers cover these in parallel;
   stay inside yours, and note a finding that belongs to a sibling under Out of scope rather than
   researching it."*
3. **Known already** — prior research and the shared local result, by path, with the reuse instruction
   from the skill's `<prior-art>`: reuse its facts, research only the delta, say which claims you
   extended or superseded.
4. **Canon in scope, by path**, and **the constraints as considerations** — the `<brief-contents>`
   items of those names, unchanged.
5. **The lenses**, every one named, the routed ones included, as data to gather: *"Gather what each
   named lens needs, with every claim labelled measured, inherited or inferred and cited. Apply no lens
   and give no verdict — a synthesis dispatch applies the lenses over all the notes together."*
6. **The citation rule** — the `<brief-contents>` item of that name, unchanged.
7. **The note's shape** (below), **where it may write**, the note's path, and that the returned message
   is the deliverable.

No format block: a note is parsed by the synthesis, not read by the user.

## The note's shape

```markdown
# <subtopic>

## Summary
<Two or three sentences of what the data shows. No verdict, no recommendation.>

## Findings
- <claim> [measured|inherited] — [Source](url)
- <claim> [inherited] — [Source A](url); [Source B](url) reports otherwise
- <claim> [inferred] — from: <the findings above it reasons from>

## Gaps
- <claim that could not be sourced> — no source found in: <where, with what terms>

## Out of scope
- <finding that belongs to a sibling subtopic, one line, for the synthesis to route>
```

## The synthesis brief

In this order:

1. **The framed question** in full, with the subtopic list.
2. **The notes, by path**, the shared local result and the prior research, with: *"The notes are your
   data. A measured or inherited claim in the deliverable traces to a note or to prior research; one
   that traces to neither is a Gap, not a finding. Your lens readings and recommendation are inferred
   and name the findings they read. Where notes conflict, cite both on the finding. Roll the notes'
   Gaps up into the deliverable's open questions. Route each note's Out of scope line to the subtopic
   it belongs to."*
3. **Canon in scope**, **the lenses** — all of them, less any routed to a reviewer — **the constraints
   as considerations**, **the citation rule**, **the three verdict shapes** and `--for`'s section if
   set: the `<brief-contents>` items of those names, unchanged. Add the `decide-and-lock` instruction
   from `<frame>` when the deliverable is locked decisions.
4. **The deliverable's shape:** the Researcher's own survey or evaluation shape — summary, one line per
   lens; the data, no verdicts, each claim labelled; each lens over that data. Nothing in the fan-out
   changes what the user receives.
5. **The gap stop:** *"Where a Gap would change a verdict, name it as such in Gaps and finish the
   deliverable with the verdict conditional on it. The lead decides on one gap round; do not search for
   it yourself."*
6. **Where it may write**, the deliverable's path, and **the format block** when the user reads the result.

## The gap round

Read the synthesis's Gaps. Dispatch a round only for a gap marked as changing a verdict: one
Researcher per such gap, in parallel, each brief scoped to that gap in the per-subtopic form above.
Then re-dispatch the synthesis with the added notes and the same brief. One round, whatever it returns;
a gap still open after it goes to the user in the hand-off as an open question with a recommendation.
