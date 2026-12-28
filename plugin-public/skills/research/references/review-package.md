# Review package — load-bearing research only

One file the user reads once to rule on load-bearing research that produced several artifacts: the
deliverable, review rounds, revisions. The deliverable stays the record; the package is how the
decisions in it get made. Write it where this project keeps working files, not beside the research
record.

```markdown
---
subject: <subject>
date: <YYYY-MM-DD>
task: <tracker id, or none>
primary_artifact: <path of the filed deliverable>
review_companions:
  - <path of each review round's output>
---

# <Subject> — review package

## 1. Status

| Item | Value |
|---|---|
| Review rounds | <N>, by <reviewer per lens> |
| Findings | <N total>: <applied> applied, <dismissed> dismissed, <carried> carried |
| Lenses routed out | <lens → reviewer, or "none: Sage applied all"> |

## 2. Decisions for the user

Load-bearing first. One row per decision the research puts on the table.

| # | Decision | What each option buys | Recommendation (one lens of several) | The user's call |
|---|---|---|---|---|
| D1 | <one line> | <option → what it buys, where it fits> | <recommendation, one-line reason> | |

Open questions:

| Q | Question | Why it is open | Recommendation |
|---|---|---|---|
| Q1 | <question> | <the fact that could not be reached, or the call that is the user's> | <recommendation> |

## 3. Headline

<Three to five sentences: what the data shows and what each lens reads from it.>

## 4. Finding disposition

| Finding | Round | Lens | Severity | Disposition | Note |
|---|---|---|---|---|---|
| <short title> | <reviewer> r<N> | <lens> | <severity> | applied / dismissed / carried | <one line> |

## 5. Links

- Deliverable: <path>
- Prior research it extends or supersedes: <paths>
- Next step: <a `/brief` stage, a filed task, or standalone>
```

Walk section 2 with the user through AskUserQuestion, one decision or a related batch of up to four per
turn, with the concrete option text in each choice. A raw markdown table is the audit trail, not the
review surface.
