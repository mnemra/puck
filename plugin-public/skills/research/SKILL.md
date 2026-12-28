---
name: research
description: Load when commissioning research — "research this", "look into X", "evaluate these options", "what would this buy us", "survey the landscape", or when the user shares a video, link or pasted summary to mine for ideas. The lead's procedure, not the researcher's craft. Searches for prior research first, frames the question neutrally, names the lenses for this question from the architecture values, sets the canon in scope and the constraints (solo use and cost as considerations, never filters), dispatches the Researcher with a written brief — one Researcher by default, or one per subtopic plus one synthesis when a wide question splits into subtopics that fetch different sources — requires an uncited claim to land in Gaps, routes a lens to a distinct reviewer only when the call is load-bearing, files the result and hands the user something to decide from. Lead-only — the Researcher cannot dispatch.
argument-hint: "<subject | URL | path | task id> [--project=<name>] [--for=<release>] [--stakes=light|load-bearing]"
---

<research>

Turn a subject into a dispatched, filed research deliverable that the user can decide from. The lead
commissions; the Researcher (Sage) investigates and owns the craft — claim labels, citations, data
before lenses, how each lens is applied. This skill owns what the Researcher cannot see: the frame,
the lenses, the constraints and the brief they arrive in. A brief sets the frame before the agent can
disagree with it, so most research failures are written here, not in the research.

**The contract.** Research asks whether the subject is useful for making the project best-in-class,
ever. Release, audience, solo use and cost are conditions on a verdict, never filters on the question.
Every verdict takes one of three shapes: **useful**; **useful if/when** a named capability or audience
condition holds (never a release number); **not useful for an intrinsic reason** — architecture,
licence, mathematics. "No current consumer" and "not in this release" are not reasons.

<arguments>

Arguments as typed: $ARGUMENTS

- The arguments — the subject: a question, topic, comparison, URL, paper, video, or pasted text.
- `--project=<name>` — the project the research serves. Default: the repository the session is rooted in.
- `--for=<release>` — opt-in release lens: adds a separately labelled section mapping the subject to that
  release. The timeline-free verdict stays primary. Absent means no release lens, not "assume the current one".
- `--stakes=<light|load-bearing>` — default decided by the test in `<review>`.

</arguments>

<prior-art>

**Search before framing; a question already answered gets pointed at, not re-researched.**

1. Search by content, not filename, with two or three term variants (the subject, the vendor or
   library names, the problem it solves), over where this project keeps research records, over the
   research records of other projects this session can read, and over the project's task tracker —
   open tasks included, because another lane may be researching the same subject now.
2. Every hit goes into the brief as required reading: *"prior research — reuse its facts, research
   only the delta, and say which claims you extended or superseded."*
3. A live task on the same subject is a coordination question, not a second dispatch. Raise it.

⚠ The relevant treatment often sits mid-file in a record named for something else; a filename scan
misses it and reads as "none found".

</prior-art>

<frame>

**Write the question neutrally: what each option would buy, where it fits, what it costs, how the
options combine.** An option wrong for one use case still fits another; the answer is usually a blend.

- Write: *"What would X and Y each buy for <use case>, which parts of it does each fit, and how could
  they combine?"*
- Not: *"whether X kills the Y approach"*, or *"X vs Y, and where X does not work"*.

The trap: verdict-carrying words in the question — *vs*, *kills*, *replace*, *where it does not* —
come back as the report's opening line.

**Label each premise you put in the brief as known or inferred, and invite the Researcher to test
it.** An inference stated as fact in a brief gets answered as posed, because the brief is the
highest-authority input the agent has.

**A shared idea is a seed.** When the user brings a video, a link or a pasted summary, the deliverable is
the idea that can be leveraged and where it would apply — separate the idea or method from its
implementation, since a method can be worth reimplementing when the code is not. Check the source's
facts only where the research leans on them; do not write a review of the source.

**Name the lenses for this question, three to five, from the architecture values** — the resident
`puck-architecture-values` rule. Name the value each serves where one fits. Typical: what each option
buys and how · which use case each fits · cost on estimated spend · security and data exposure
(Security, Data minimization) · operational load (Reliability, Observability) · fit with the existing
stack (Consistency, Rust-ecosystem alignment) · reversibility. The Researcher's own recommendation is
one lens among them.

**Name the deliverable's shape.** Evaluation, survey, investigation or role brief take the
Researcher's own output shapes. When the deliverable is locked decisions rather than a survey, tell
the Researcher to load the `decide-and-lock` skill — your instruction is the only switch, and without
it a decision-shaped question comes back as data read through lenses.

</frame>

<fan-out>

<!-- Structure informed by Anthropic's deep-research skill. -->

**One Researcher by default. Fan out only when the question splits into subtopics that would fetch
different sources** — other search terms, other corpora, other vendors' documents — and the subtopics
together cover the question with none overlapping. One Researcher per subtopic, all dispatched in one
turn, then one synthesis dispatch. The count comes from the split, never from a wish for speed or
confidence: every Researcher is a dispatch the user pays for, and a subtopic whose brief would fetch what
a sibling fetches is not a subtopic — merge it.

- Write: *"the landscape of agent-memory approaches"* → one Researcher each for vector stores,
  structured and graph stores, file-based memory, hosted services; one synthesis.
- Not: three Researchers on *"what would adopting X buy"* because the call matters — that question
  fetches one body of material, and its weight is a review question (`<review>`), not a dispatch count.

**The test is what gets fetched, not how it is read.** A frame that reads the same material
differently — security against cost, say — is a lens, applied once at synthesis; it never earns a
second Researcher over the same sources.

⛔ **Fan-out is coverage, never cross-checking.** The Researchers are copies of one model and share its
blind spots, so five Researchers are five subtopics, not five independent checks, and a load-bearing
call still routes its lenses to distinct reviewers. Two Researchers who disagree have produced a
conflict to cite on the finding, not a vote.

**Gather locally once, before the fan-out, and hand it to every brief.** The `<prior-art>` hits prune
the split — a subtopic already answered is dropped and its record goes to the synthesis. Where a
subtopic would read this repository's tree or history, dispatch one Researcher for that first, keep its
result on your own branch (`<dispatch>`), and name that path in every parallel brief as required
reading; a parallel Researcher that re-gathers what a sibling gathered is the waste this step exists to
stop. A Researcher earns its own local search only when its frame would search for different things.

**A separate Researcher dispatch synthesises; the lead never does.** Each subtopic Researcher delivers
data — every claim labelled and cited, a Gaps section, every lens left unapplied. The synthesis
dispatch reads every note, applies the lenses and writes the deliverable in the Researcher's own
shape, so `<review>` and `<file-and-hand-off>` run unchanged. The trap: a lead who synthesised would be
checking its own deliverable in `<review>`.

**One gap round at most, then stop.** Dispatch it only for a gap that would change a verdict, scoped
to the named gaps, in parallel, and re-dispatch the synthesis with the added notes. A gap that survives
the round is an open question for the user, handed over with a recommendation, not a reason for another
round.

Read `references/fan-out.md` when writing the subtopic list and the per-subtopic and synthesis briefs.

</fan-out>

<brief-contents>

The dispatch brief carries, in this order:

1. **The question**, as framed above, and the subject (paths, URLs, the pasted text).
2. **Prior research** from `<prior-art>`, with the reuse instruction, and on a fan-out the shared local
   result by path (`<fan-out>`).
3. **Canon in scope, cited by path, not inlined** — the Researcher reads the current version:
   `${CLAUDE_PLUGIN_ROOT}/canon/principles/` and `${CLAUDE_PLUGIN_ROOT}/canon/decisions/` items that bear
   on the question, and the project's own decision records when `--project` is set. Never the
   project's release-scope document as a measuring stick; with `--for`, only for the labelled section.
4. **The lenses**, named, and any lens routed to another reviewer (`<review>`): *"deliver the data
   for <lens>; leave it unapplied."*
5. **Constraints, written as considerations:**
   - Write: *"Solo use is one consideration; weigh external users too. Weigh cost on estimated spend at
     the expected volume."*
   - Not: *"they work alone, so skip multi-user concerns"*, or *"the API is too expensive"*.
   - A dependency named as the recommendation states its licence.
6. **The citation rule:** a measured or inherited claim with no source goes in a Gaps section, never
   among the findings, as *no source found in* what was searched; an inferred claim stays among the
   findings, labelled inferred, naming the findings it reasons from; where sources conflict, the
   finding cites both.
   - Write: *"— [A](url); [B](url) reports otherwise"*, or in Gaps: *"X's latency figure — no source
     found in the vendor docs or the two benchmark repositories"*.
   - Not: the figure stated bare, dropped without a trace, or a reasoned estimate written as sourced.
7. **The contract's three verdict shapes**, and `--for`'s section if set.
8. **Where it may write** (`<dispatch>`), and the deliverable's path.
9. **The format block**, when the deliverable is prose the user reads: paste the
   `<prose_first>` block verbatim from the `<orchestration>` block of
   `${CLAUDE_PLUGIN_ROOT}/agents/Puck.md` — that file is its one source; never retype it.

</brief-contents>

<dispatch>

**Dispatch every Researcher with `isolation: worktree`** — a fan-out's Researchers in one turn, each in
its own worktree. A non-isolated dispatch writes the agent's memory into the primary checkout, and a
dirty primary blocks the next landing.

- Name one deliverable path inside the Researcher's working tree, and say that memory writes stay in
  its own memory directory in that tree. Nothing else is writable.
- **Treat the returned message as the deliverable.** A harness may stop the file write; if a file was
  named, check it exists, then take the deliverable or note and any memory change out before the worktree is
  torn down — the Researcher holds no mutating git, so nothing it wrote survives teardown otherwise.
  Memory files, subtopic notes and the shared local result go on your branch in this repository —
  memory files to land like any change, notes and the shared result until the synthesis is filed; never
  copy any of them into the primary checkout's working tree, which recreates the dirty-primary block.

</dispatch>

<review>

**Light by default. Load-bearing when the result feeds a lock:** a locked artifact (a `/brief` Frame or
Spec, a canon item) or a lock-in surface (adopting a dependency, a schema, a security control, a
recurring spend). The user saying so also makes it load-bearing.

**On return, either path**, load the `agent-verify` skill, then check the deliverable against the
brief: each verdict in one of the three shapes; no option ruled out on solo use, cost-in-principle,
release or "no current consumer"; every named lens applied or explicitly left for its reviewer;
claims labelled; every measured or inherited claim sourced or in Gaps, a conflict cited on its
finding; a recommended
dependency's licence stated. A failed check is a focused revision round, not a wording fix.

**Light:** the Researcher applies every lens; your check above is the review.

**Load-bearing:** route each lens whose call carries the decision to a distinct reviewer — Warden for
security, Bolt for operations, Pixel for design, Charon for canon conformance — because a second copy
of the same model shares the author's blind spots. A fan-out's Researchers are that same model, so
they count as coverage here, never as checks (`<fan-out>`). Load the `expert-consultation` skill and
run its terminal review (Mode B); its stopping rule and escalation govern, unchanged.

</review>

<file-and-hand-off>

1. **File the deliverable where this project keeps research records**, named `<date>-<subject-slug>`,
   and link it from the task in the project's task tracker. A text conversion of a source document is
   durable and files beside it; a raw binary does not need to. A fan-out's subtopic notes and shared
   local result file beside the deliverable as its input; the deliverable stays the record.
2. **Give the user something to decide from:** the summary, one line per lens; the decisions the research
   puts on the table, each with what every option buys and a recommendation as one lens; the open
   questions, the surviving Gaps among them, each with a recommendation; and the next step — `/brief`
   Intake when scope work remains, Frame when the result is
   decision-clean, or standalone. For load-bearing research that produced several artifacts, read
   `references/review-package.md` now and write the package.
3. Walk the decisions with AskUserQuestion, load-bearing first. Do not decide what canon does not
   pre-decide.

</file-and-hand-off>

</research>

*Reinforces: `P-HeterogeneousReviewers`, `P-CheckCoversTheClaim`.*
