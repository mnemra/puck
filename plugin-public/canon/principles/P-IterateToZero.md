---
name: "P-IterateToZero"
anchors: ["V-Quality", "V-Reversibility"]
last-modified: "2026-12-22"
last-reviewed: "2026-11-11"
reviewed-by: "Peter Manahan"
statement: |
  Iterate a review loop to zero new blocker or High findings. A round is the
  full mandated lens set on the text; zero means zero from every required lens,
  on text those lenses have seen.
  New text, including every fix whatever the severity of the finding it
  answers and text an implementation gap adds, gets its own review, of the
  changed part and what depends on it, and that review counts toward the 3.
  A finding names its defect class and where else it applies; the fix covers
  the class.
  A fix adds no new mechanism (a pin test, a script, a check or a gate, for
  example). A needed one is the lead's build-or-defer decision, taken to the
  maintainer only when not building leaves a gap that needs the maintainer's
  signature (a known-gaps list or a risk-register entry); the finding stays
  open until it is decided.
  At 3 rounds on one text under unchanged scope (the signed Frame scope has not
  changed), the lead picks one and logs why: continue; cut the scope or
  mechanism that keeps producing findings; or, with no blocker or High open,
  close the rest as accepted lows. Continuing unchanged needs a reason, and
  names the round of the next pick. The log line carries Highs per round,
  fix-induced share, ruling-induced share, cost so far and open findings.
  A pick that meets a test in P-RaiseDontImprovise is raised first: closing a
  security-tagged finding unfixed, cutting a protection (a planned one
  included), or dropping something the maintainer asked for.
  Nothing closes by reaching the number.
  Whoever fixes does not grade (P-HeterogeneousReviewers).
  A finding in text a fix wrote, or in text the fix made wrong, is
  fix-induced: it counts as a new finding, is recorded as fix-induced, and is
  also tagged a variant when it is a related defect the fix moved to a new
  anchor. A finding in text a maintainer ruling added, or a lead edit that
  answered no finding, is ruling-induced, counted apart. When the fix-induced
  share stays high as the round count nears the number, the lead and the author
  hold a design conversation rather than run another round.
---

Iterate-to-zero with stable finding identity, and a choice the lead makes at a round count rather than a stop. (Anchors V-Quality, V-Reversibility.)

**Why.** Iterate-to-zero only converges if "same finding" can be detected across rounds; otherwise the count drifts and rounds are spent on cosmetic restatements of fixed defects. Finding identity must be content-anchored, not line-anchored — formatting passes shift line numbers without changing the underlying defect. The choice exists because fix loops that run long usually indicate a deeper design problem the loop won't resolve — redesign or cut, don't grind. The number is where the lead has to choose and say why, never where review stops, so a number set too low costs one logged line and one set too high costs rounds.

**What a round and a zero are.** The loop's definition names the mandated lenses. A zero from one lens beside another lens's open Highs on the same text is not a zero, and a zero on text a lens has not seen says nothing about that text. A finding closed under a signed Frame's closure rule (the `brief` skill's Spec stage) does not count toward zero. Reaching the number closes nothing: every open finding stays open until it is fixed or closed on its own terms.

⛔ **REJECTED: a hard round cap as an automatic stop, its number stated where the loop is defined** (maintainer, 2026-11-02, accepting the process review's redesign). No skill or agent definition in this tree states one (measured 2026-11-02). A process review of one long review series found that a cap of 3 would have stopped before real defects under every way of counting the early rounds, that whether a cap of 5 would have turned on the count, and that a stop in the wrong place fails silently. The number is a point where someone chooses, not a stop.

⛔ **REJECTED: stopping at the first zero.** The same review judged that defects no other stage would have caught sat after a first zero, reached on one model tier across lenses before more text was added. New text getting its own review is what keeps them in reach.

⛔ **REJECTED: asking at 5 rounds** (maintainer, 2026-11-11, `#4692` activity 11188, choosing 3). The ask stood at 5 from 2026-11-02. It lost because rounds kept producing findings caused by the previous round's fixes. Peter, 2026-11-09 (`#4692`): *"another review set when to 5 rounds , i want to make it 3 rounds and I want to understand why we get into the position of fixes one review causing new problems in the next."* A code review recorded there had zero Highs in every round, and its second and third rounds found only fix-induced findings (`#4692` activity 10992). Reaching 3 closes no finding and ends no review on its own.

**The lead picks at 3 rounds** (maintainer, 2026-12-22, `#4983` activity 15277). He was asked whether to replace the standing stops with the three tests P-RaiseDontImprovise now carries, *"including letting agents decide on new dependencies and on continuing past three review rounds?"*, and answered *"yes, replace them for the three"*. Continuing a review, cutting a mechanism that protects nothing and accepting what is left below High can all be undone, so none meets a test; the three picks the statement names do. The three choices, the reason owed for continuing unchanged and the log are from the direction that applied the ruling. ⚠ Three limits are authored, not his words: *with no blocker or High open* on the third choice, because the loop runs to zero blockers and Highs and closing one as a low would contradict it; *names the round of the next pick*, which carries over his earlier ruling that a continue says when the question comes back; and *cutting a protection (a planned one included)*, because a protection dropped before it is built is missing all the same.

⛔ **REJECTED: the lead stops and asks the maintainer at the number** (in force from 2026-11-02, at 5 and then at 3; replaced 2026-12-22, `#4983` activity 15277). It put a call the lead can make, and undo, through the maintainer's attention on every long loop. Peter, 2026-12-22 (`#4983` activity 15270): *"also want to fix the ambiguity i may have caused which causes the agents to always come to me for decisions that it could have made but was cautious about. I am all about trust then retro generally."* What he loses is the prompt itself: a loop that runs long now reaches him through the landing report, not as a question.

**Zero means zero new blockers or Highs** (maintainer, 2026-11-02, `#4527` activity 10122). I2's gate reads the current round's severity, and the `expert-consultation` skill stops at the same place. ⛔ **REJECTED: the loop runs until no finding of any severity remains.** It was the other reading of "zero findings", left open until this ruling.

**A review of only the changed part counts toward the 3** (maintainer, 2026-11-02, `#4527` activity 10122). If it did not, the pick would never fire on text that keeps growing.

**Every fix gets that review, whatever the severity of the finding it answers** (maintainer, 2026-11-11, `#4692` activity 11582).

⛔ **REJECTED: re-reviewing only the fixes of Highs, the lead reading the diff of Medium and Low fixes** (maintainer, 2026-11-11, `#4692` activity 11582). The severity of the finding a fix answers does not bound the severity of what the fix writes. Research `#4715` found 4 Highs that this rule, applied per fix, would have let through: one shown by probe, one measured but with its inducing severity disputed, and two on the reviewer's own account, one of those a defect that predates the fix, whose let-through turns on review scope rather than on this rule.

⛔ **REJECTED: the narrowed form, skipping re-review only for fixes of Lows that add no mechanism** (maintainer, 2026-11-11, `#4692` activity 11582). The research did not show it losing: it let through no clean High in that corpus, and its let-through counts are upper bounds, since the lead's diff read would catch some of them at a rate nobody measured. It was dropped on the maintainer's ruling that every fix is re-reviewed. He picked the option "Drop it", whose stated reason, in the lead's option text, was *"Simplest: no severity branch in the loop."*

**The review reads what depends on the change, not the changed text alone** (maintainer, 2026-11-11, `#4692` activity 11616, approving the statement that carries it). A read of the changed text alone cannot see a defect the fix caused in text it left alone, and it pushes the fix-induced share towards the whole round by construction, so the share would measure review scope rather than what fixes wrote. The review states how it found the dependents — a search over the changed identifiers, paths and ids, for example — and the range it ran over, in a form that can be re-run; a dependents list with no derivation covers only what the reviewer recalled.

**A finding names its defect class and where else it applies, and the fix covers the class** (maintainer, 2026-11-11, `#4692` activity 11616, approving the statement that carries it). A class fixed one site per round comes back at the next anchor: in research `#4715`, three Highs in one code series were one path-resolution class at successive sites. The sites come with the search that found them and its range, stated so it can be re-run, so that "none found" can be checked.

**A fix adds no new mechanism** (maintainer, 2026-11-11, `#4692` activity 11582). Research `#4715` found that a mechanism added by a fix — a pin, a script, a replacement criterion — was the largest single cause of findings in fix text, and, on its reviewers' account, a series that kept replacing one acceptance criterion with another ran blocker to blocker for three rounds. A needed mechanism is a build-or-defer decision instead, and the lead takes it; a deferral carries P-Defer's tripwire or is parked. It goes to the maintainer only when not building leaves a gap that needs his signature: a line on the known-gaps list, which he signs as a list at Frame exit, or a risk-register entry, which he signs one by one. Not building closes nothing by itself: the finding stays open until it is decided, and a security-tagged one still closes only by its own route.

⛔ **REJECTED: every needed mechanism goes to the maintainer as a build-or-sign-the-gap question** (research `#4715`'s recommended form; maintainer, 2026-11-11, `#4692` activity 11582). The call is the lead's; asking on every one would put each fix pass's design choices through the maintainer's attention.

**Ruling-induced findings are counted apart from fix-induced ones** (maintainer, 2026-11-11, `#4692` activity 11582). Text a maintainer ruling adds answers no finding, so its findings in the fix-induced share report a fix quality the fixes did not produce. Reviewers had been tagging them fix-induced. Two edges were decided by the lead the same day under `#4692` and approved by the maintainer with the statement (activity 11616): a defect in unchanged text that a fix made wrong is fix-induced, and a finding in a lead status or design edit that answered no finding is ruling-induced.

**"Unchanged scope" means the signed Frame scope has not changed** (maintainer, 2026-11-02, `#4527` activity 10122). If any ruling that adds text counted as a scope change, the count would keep restarting on the pattern this rule was written for.

⛔ **REJECTED: after he says continue, the maintainer names when to ask again** (ruled 2026-11-02, `#4527` activity 10122; replaced 2026-12-22 with the ask it belonged to). The lead names the round of the next pick when it continues.

**A Frame cannot set a different number** (maintainer, 2026-11-02, `#4527` activity 10122). The process review said a multi-tenant or exploitable boundary might. No Frame template holds such a field, so a number set there would be read by nothing, and the lead picks at 3 either way.

This is the AI-era operationalization of formal inspection's iterate-to-converge discipline (Fagan, 1976 — 60–90% defect detection through structured rounds with per-round diminishing returns). The loop converges *only because the grading signal is external*. Intrinsic self-correction — the same agent grading and fixing its own output with no outside feedback — is empirically shown to sometimes *degrade* output across self-correction rounds rather than improve it (Huang et al., ICLR 2024). The reviewer is that external signal; this is why iterate-to-zero depends-on heterogeneous reviewers (P-HeterogeneousReviewers) rather than treating review as optional polish — the dependency is what keeps the loop on the convergent side of the self-correction result.

⚠ **The statement's clause *whoever fixes does not grade* was promoted out of this paragraph on 2026-09-04 and is not a separate ruling.** The dependency was stated only in the body, so an agent holding the statement alone could run a self-graded loop to zero and believe it had complied — the one condition without which nothing else in the statement converges. Promoted rather than authored: the ruling is the sentence above it. Whether it belongs in the statement or stays a body-only condition is the maintainer's call.

**How it shows up.** Finding identity is a tuple of file plus content-anchor (a normalized window around the cited finding) plus severity. Dedup keys ignore severity so a downgraded finding still matches; gating uses current-round severity. After each implementation cycle, the orchestrator runs a deterministic format pass before review so reviewer findings don't drift on whitespace.

A finding in text a fix wrote, or in text the fix made wrong, is fix-induced, whatever its relation to the finding the fix answered. It counts as a new finding for convergence accounting, but the round records it *as* fix-induced rather than as an unrelated discovery. A fix can also move a defect's content-anchor and surface a *related* defect in its place — the variant, a tagged subset of fix-induced (a worked instance: a label-authorization fix closed the original path but left a sibling path open at a new anchor); the round tags it and cites the prior finding's anchor. A finding in text a maintainer ruling added, or a lead edit that answered no finding, is ruling-induced and counted apart. The fix-induced share of a round's new findings is the discriminator between a loop that is converging (the share trending to zero) and a loop that is grinding on a deeper design problem (the share persisting or rising) — when it stays high as the round count nears the number, the escalation discipline applies (a design conversation between the lead and the author; see P-TrustThenRetro's *cap-escalation-versus-iteration* discipline). The content-anchor's stability is bounded: it survives line-shift and formatter churn (a normalized window absorbs whitespace and line-number drift), but agent regeneration between rounds can rewrite the surrounding code semantically — renaming, extracting, reordering — and rotate the anchor without resolving the defect. The remap pass handles the mechanical cases.

⛔ **REJECTED: fix-induced meaning only a variant of the finding the fix answered** (maintainer, 2026-11-11, `#4692` activity 11582). This item used that narrow sense while reviewers used it and the broad one interchangeably, so a finding in text a fix had just added could be tagged "not fix-induced", and one share under one name measured two things.

⛔ **Semantic-drift handling beyond remap is PARKED, not deferred — relabelled 2026-09-04 under P-Defer's DF1.** The trip-wire it was filed with, verbatim: *remapped-FIXED entries that re-occur at a different anchor above a threshold*. Nothing scans for it — no loop implementation maintains remapped-FIXED entries — so it is named and unfireable, which is the shape DF1 names as reading handled while silently no-opping. ⚠ **The cadence that would resurface it is not named, and naming it is the maintainer's call.** A parked item with no cadence is still not valid under DF1; it is left open here rather than closed with a cadence nobody ruled.

⛔ **REJECTED: the statement carrying finding-identity and dedup keying.** It read "a finding's identity is content-anchored — file, a normalized window, severity — never line-anchored" and "dedup ignores severity so a downgraded finding still matches; the ship gate reads the current round's severity." Both are procedure — how a loop runner computes identity and keys a dedup — and they only matter while a review loop is being run, which is exactly the content an always-loaded statement should not spend context on. They duplicated I1 and I2 below, so the rulings did not move; only the always-loaded copies came out. The statement keeps what to do: iterate to zero, do not grade your own fixes, and escalate on a rising fix-induced share. Recorded because I1 and I2 are cited by ID from elsewhere in canon and read as load-bearing enough to belong in the statement. ⚠ **The dev-loop skill carries the fix-induced rules but not these two**, so they are parked in this body rather than routed.

The mechanism rules below carry the content merged in from the review-finding-identity ADR (G-0004, was G-0014 pre-reset), including its internal M-numbering, and I2 is cited by ID from P-MinBlastRadius. The identifiers and the G-0004 references are load-bearing; neither is renumbered or dropped. ⚠ Inbound citations derived 2026-09-04 and named here so the next reviewer does not re-derive them; the citing items are reviewed separately, so re-grep rather than trusting this line.

| # | Rule | Anti-example |
|---|------|--------------|
| I1 | **Identity is content-anchored, never line-anchored.** A finding's identity across rounds is `(file, content-anchor, severity)` where the anchor is a normalized window of code, not a line range. Line-anchored identity breaks every round under AI-era between-round churn. | A finding tuple keyed on `path:42-58`: an agent inserts ten lines higher in the file between rounds, the same untouched defect now reads `path:52-68`, the round counts it as new, and the loop never reaches zero on one underlying issue. (The line-shift incident that drove G-0004's content-anchor decision (was G-0014 pre-reset); corroborated industry-wide by GitClear's two-week churn rising 3.1%→5.7%.) |
| I2 | **Dedup ignores severity; the gate reads current-round severity.** "Same finding across rounds" is keyed on `(file, content-anchor)` with severity excluded, so a downgraded finding still matches; the merge/ship gate then reads the current round's severity to decide whether it still blocks. | A reviewer downgrades a `blocker` to `nit` after a partial fix; a severity-in-the-key identity counts it as a new finding (a loop that cannot reach zero) *and* a downgrade-to-`nit` produces a false-pass exit while the defect is still present. (G-0004's M9 closure; was G-0014 pre-reset.) |
| I3 | **A finding in text a fix wrote or made wrong counts as new but is recorded as fix-induced, with variants tagged within it; a fix-induced share that stays high as the round count nears the number triggers escalation, not another round.** When a round's new finding is a variant of a prior finding the fix shifted (different anchor, related defect), the round also tags it a variant. A finding in text a maintainer ruling added, or a lead edit that answered no finding, is ruling-induced and counted apart. If the fix-induced share stays high as the round count nears the number, the loop is grinding — escalate to a design conversation, per P-TrustThenRetro's *cap-escalation-versus-iteration* discipline. | A label-authorization fix closes the original path but leaves a detective-only sibling path open at a new anchor; three rounds later the same defect class keeps reappearing at fresh anchors and the loop grinds on a problem a one-line structural decision would have closed. (Worked instance from the review corpus; the implementation-side analogue is a fix loop re-attempting verification three times against the same surface without converging.) |

**Anti-example.** Closing an open finding because the loop reached its round count. Running a fourth round with nothing changed and no logged reason. Stopping the work to ask the maintainer whether to run it. Accepting one lens's zero while another required lens has not seen the text. Reviewer-assigned finding IDs that depend on the reviewer remembering state across rounds. A line-anchored identity tuple that breaks every time a formatter runs. Grinding on a defect that keeps reappearing in different shapes — the right move there is a design conversation, not another fix attempt. A fix pass that adds a pin test, which the next round then reviews instead of the defect.

