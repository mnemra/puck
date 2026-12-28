---
name: "D-ProjectIsARepo"
statement: |
  A project is a repo. Every project has a repository, and the directory
  holding the `.git` is the project.
  There is no repo-less project and no pre-repo phase.
  The project a session belongs to is derivable from `cwd`, not declared.
last-modified: "2026-08-27"
last-reviewed: "2026-08-27"
reviewed-by: "Peter Manahan"
seq: 1
former-id: null
status: "accepted"
date: "2026-08-10"
decision-makers: ["Peter Manahan"]
consulted: ["Puck"]
informed: []
supersedes: ["D-AdrTwoTierSystem"]
superseded_by: null
---

# D-ProjectIsARepo: A project is a repo

## Context

Two problems, both about where a session stands. A project could exist with no repo — and
since a session is rooted in a directory, everything that tells an agent how a codebase works
had nowhere to live. And which project a session belonged to had to be declared rather than
derived, so it could be declared wrongly with nothing to catch it.

The prior position (`D-AdrTwoTierSystem`, formerly `G-0001`) allowed the repo-less project.
Rejected, not merely superseded — see Alternatives Considered.

## Decision

**A project is a repo.**

1. **Every project has a repository**, and the directory holding the `.git` is the project.
   There is no repo-less project and no pre-repo phase.
2. **The project a session belongs to is derivable from `cwd`**, not declared. A session is
   rooted in the project it is working on, and that rooting is the whole of the answer.

Peter, 2026-08-19, on why no exception is needed: *"I can't think of a project that doesn't
have artifacts even a simple claude.md to describe the details of it."* A unit of work with
nothing written down is not a project that lacks a repo; it is a project that has not started.

## Alternatives Considered

- **Project as a unit of work, with the repo optional** — the prior position. Rejected: it
  requires a second knowledge home for the repo-less case, and that home then competes with
  the repo for authority the moment one is created. It also leaves the session-rooting
  problem unsolved, since a root is exactly what the repo-less project lacks.

- **Keep the organizing axes separate** — a project spanning several repos, tracked
  independently of them. Rejected: nothing kept the axes in agreement, so the additional
  expressiveness bought drift rather than precision.

- **Declare the project per session** — name it at launch rather than deriving it. Rejected in
  favour of `cwd`: a declared project can be declared wrongly and nothing detects it, while a
  derived one cannot disagree with where the work is actually happening.

- **Rule the knowledge home explicitly** — a third decision point stating that *"a project's
  knowledge lives in its repo ... no separate knowledge home that a repo later inherits from"*.
  Written into `## Decision` and **deleted 2026-08-20**. Peter: *"are we over specifying"* — and
  it is entailed by point 1, since once a project IS a repo there is no repo-less project left to
  have a separate home. ⛔ **It was also false as stated**: the shared reference store
  can hold per-project directories, and the 2026-08-20 ruling that project ADRs are stored there until
  pulled into a project depends on
  exactly the arrangement that line forbade. A rule entailed by another rule adds no constraint
  and takes on its own failure surface; this one was read as a prohibition on brain.

> ⚠ **The first three of these are reconstructed from the artifacts the decision left behind**, not from a
> record of the discussion — the project record's description names the choice and implies the third,
> and `D-AdrTwoTierSystem` documents the first. The maintainer recalls there were alternatives on the
> table. Anything the maintainer adds here supersedes this note.

## Consequences

- **`D-AdrTwoTierSystem` is superseded**, in two of its four parts directly: the definition
  of a project, and the home rule that gave a repo-less project somewhere to keep its
  decisions. The home rule does not need separate refutation — its premise no longer occurs.
- **A project without a repo is a data error, not a category.** A project record with a null path
  is either a repo that has not been created or a classification that should not exist; both are
  cleanups, neither is a question.
- **One session per project, rooted in that project.** Dispatched agents inherit the parent
  session's working directory and its instructions, so the session moves to the project — the
  facts do not move to the session.
- **A monorepo is foreclosed for these projects** on this axis, independently of the separate
  2026-08-15 rejection on context-budget grounds.
- **Cross-project work becomes a filed task**, since the instruction channel no longer
  crosses roots. The shared tracker is the one channel that does.
- **`last-reviewed` records a HUMAN ACT and is never derived**; `last-modified` is the git fact and
  may be. Peter ruled the enforcement — *"i would argue that puck canon should fail loudly if last
  reviewed is empty."* Implemented at `20b7368`/`68d373a`: `puck canon render` refuses an item whose
  `last-reviewed` is null, empty or absent. ⚠ This record is the corpus's only stamped item.
