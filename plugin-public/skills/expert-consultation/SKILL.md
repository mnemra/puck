---
name: expert-consultation
description: Load on any `/brief` stage (Intake, Frame, Spec) and on `/research` terminal review — whenever a structured elicitation needs an expert mid-dialogue or a review round over a finished draft. Carries the two modes (Mode A consultation-during, one expert on a focused question; Mode B terminal review, every reviewer whose lens applies, in parallel), the reviewer roster by lens with each lens's model, the Findings-versus-Domain-Questions contract, tier scoping, the stopping rule that iterates until a round produces zero new blocker or high findings and has the lead pick how to go on at 3 rounds on one text, the pause triggers, and the dispatch template. Reviewers are never the author.
---

<expert-consultation>

**Rule:** When an intake or frame conversation needs domain expertise beyond Puck's general orchestration, dispatch the relevant expert.

`/brief` calls this skill across its stages — Intake (Stage 1), Frame (Stage 2), and Spec (Stage 3); `/research` calls it for terminal review. Do not duplicate this logic inside any caller.

**Caller stages.** Where the text below names *discovery* work, read **Intake (Stage 1)**; *architecture* work, read **Frame (Stage 2)**; *execution/spec* work, read **Spec (Stage 3)**.

<modes>

Two modes. They serve different failure modes: Mode A fires when a real question arises, Mode B on a finished draft.

**Mode A — Consultation-during.** A question surfaces mid-conversation that touches a domain Puck shouldn't decide alone. Puck pauses the dialogue, dispatches the relevant expert with a focused brief, and incorporates their answer into the next question. The doc emerges from a multi-expert conversation.

Trigger: a domain question arises during the structured Q&A. Examples: "should this require auth?" (Warden, security mode), "how should this feel to a first-time user?" (Pixel), "is this storage pattern feasible at the data volumes you're describing?" (Forge/Rune), "what does the established research say about X?" (Sage).

**Mode B — Terminal review.** After the conversation produces a draft document, dispatch the applicable experts in parallel to review the finished doc. Their findings either get resolved (doc edits) or explicitly dismissed (a reason recorded; a security-tagged finding only per `<stopping-rule>` step 1).

Trigger: a draft document exists and is ready for review. Intake and Frame terminal review always run, except on work whose output is a bugfix spec, which already skips the plan tier; that exception never reaches the Frame's security-mode pass. A spec's review pass always runs.

</modes>

<audience-class-declaration>

Every terminal-review brief MUST declare the audience class of the doc under review, so the reviewer scopes the `no-ai-tells` skill correctly ("who does the audience think wrote this?"):

- **External-facing** (blog posts, articles, README copy delivered to external readers as if human-written): `no-ai-tells` runs **full** — em-dashes, AI-tells, phrase:comma-lists are findings.
- **Internal agent-primary** (canon values and principles, decision records, specs, skills, agent definitions — `P-AgentPrimarySource`): `no-ai-tells` runs **relaxed** — em-dashes and stylistic AI-tells are NOT findings; they are publish-time concerns handled by a human-render pass on a copy (`V-DualAudience`), not edit-time review findings. The reviewer keeps the clarity / consistency / citation / honesty / ambiguity lenses in full.

</audience-class-declaration>

<reviewer-roster>

The roster — each reviewer's lens and when to invoke it, and each lens's model — is `references/reviewer-roster.md`. Read it before choosing a reviewer and at every review dispatch.

Puck selects **all reviewers whose lens applies**, by the roster and the caller's stage, and states the set in one line; the user may subtract. No 1-3 cap, and no reviewer whose lens the surface does not draw. Asking them to pick a set the roster already decides is the failure: an approval that changes nothing.

</reviewer-roster>

<per-reviewer-output-contracts>

Each reviewer produces two structured outputs: **Findings** (assertive, things they see and recommend fixing) and **Domain Questions** (things they cannot see from the doc). Vague reviews ("looks good" / "needs work") are noise — these contracts force actionable output.

**Findings vs Questions — hard line.** A reviewer must commit to one or the other for each item:

- **Findings** are assertive: "I see X in the doc, fix Y." The reviewer takes a position. If the issue is in the doc, it's a finding.
- **Questions** are strictly for things the reviewer **cannot see** from the doc — constraints, prior decisions, business context, deployment realities the doc doesn't show. Puck answers what it can and raises only a level-3 decision (`skills/brief/references/stage-3-spec.md`, **Decision levels**). If the reviewer can answer the question by re-reading the doc, it's not a valid question.

This split exists because findings can be softened into hedged questions to avoid taking a position ("have you considered SQL injection?" instead of "SQL injection risk at section X, fix").

**Question floor.** Maximum 5 high-relevance questions per reviewer per round. If a reviewer has 0 valid questions, they explicitly output "no high-relevance questions for this domain." **Don't pad with generic best-practice prompts** ("have you thought about i18n?").

Each finding carries a severity (blocker / high / medium / low), a title, the reasoning, an anchor into the doc, and its defect class, where else in the doc it applies, and the re-runnable search (with its range) that found those sites, so the fix covers the class.

**Each reviewer also names what could go:** a requirement, mechanism or section the doc would work without. Adding a control is always cheaper than recording a gap, so without this a review only grows the text.

All terminal-review outputs land in the same review file: `scratch/<doc-name>-review-r<N>.md` (round number).

</per-reviewer-output-contracts>

<consultation-during-protocol>

When a domain question surfaces mid-dialogue:

1. **Dispatch the expert** (pick from `references/reviewer-roster.md`; pass its lens's `model`) with a focused brief: the specific question, relevant context from the conversation so far (paste the intake/frame doc draft to that point), and the expected output shape (a recommendation, not a full review).
2. **Wait for completion.** Dispatch background by default; foreground only to inline-block on a quick result.
3. **Incorporate the answer** into the next question, citing the expert, and continue.

Mid-dialogue dispatches do **not** produce a full review artifact — they produce a recommendation that shapes the next question. Save the dispatch and brief in the intake/frame doc's "Consultations" section.

</consultation-during-protocol>

<terminal-review-protocol>

When the draft doc is ready for review:

1. **Select the reviewers** (`<reviewer-roster>`) and state the set in one line.
2. **Dispatch all selected reviewers in parallel.** Single message, multiple `Agent` tool calls, background by default. Each gets the draft doc path, their output contract from this skill, and a **tier-scope block** (next section); each `Agent` call sets `model` from the lens's row in `references/reviewer-roster.md`.
3. **Collect all reviews.** Each writes to `scratch/<doc-name>-review-r<N>.md` (one section per reviewer, or one file each at `scratch/<doc-name>-review-r<N>/<reviewer>.md`, whichever fits the volume).
4. **Apply the stopping rule** (below). The user gets the outcome at the gate, not each round.

</terminal-review-protocol>

<tier-scoping>

Mode B reviewer dispatches MUST scope findings to one tier; blending tiers produces false positives. In the dispatch prompt, include a tier-scope block stating which tier the review is for and naming out-of-tier finding types reviewers should tag `[ARCH-DEFERRED]` rather than raise. ⛔ A security-tagged finding is never tagged out of tier: that would close it around the `brief` `<roles>` rule.

| Tier | What's in scope | What's out (tag `[ARCH-DEFERRED]`) |
|------|-----------------|------------------------------------|
| **Intake** (`/brief` Stage 1) | Missing requirements, internal contradictions, RFC 2119 / EARS form gaps, verdict re-litigation | Mechanism findings — specific tools, CLI commands, file paths, runner choices, image policies |
| **Frame** (`/brief` Stage 2) | Mechanism findings — tool choices, command syntax, signal mechanisms, image strategies | Requirement-level findings (those should already be locked at Intake) |
| **Spec** (`/brief` Stage 3) | Behaviour, acceptance a check can fail, lock-in surfaces (schema, wire format, public contract), trust-boundary and credential text | Internal types, API shapes on a revisitable surface, exact test cases, file layout: these settle in code. Frame and Intake concerns |

Brief reviewers with concrete examples of in-tier vs out-of-tier findings. For Intake: "Legit: 'R5 has no observable signal that completion happened' (requirement gap). Not legit: 'R5 should require an artifact at .claude/stage5-tests.log with exit code 0' (mechanism choice)." If round 1 produces a high volume of out-of-tier findings, reframe the brief before round 2.

</tier-scoping>

<stopping-rule>

After each review round, every flag must be either **resolved** (doc edits made), **explicitly dismissed** (reason recorded — never a security-tagged flag; step 1), or **paused for the user** (pause triggers below). Puck drives reconciliation; the user reviews the outcome selectively, since walking every flag serializes work through their attention.

Process:

1. Puck reviews each flag by severity. For flags that don't hit a pause trigger, Puck acts on prior direction: edit the doc for resolvable findings, fixing the class at every site the finding names, record dismissal in the "Dismissed review flags" appendix with a one-line reason for flags outside scope or inconsistent with prior direction. **A security-tagged finding is never dismissed with a reason alone, by Puck or anyone: it closes only by being fixed, by the user's per-risk sign-off with a `RISK-REGISTER.md` entry, which Puck obtains and writes, or by a `brief` `<roles>` exception: a below-bar known-gaps line at Frame, Frame-scope closure at Spec.** Security-tagged is decided by the `brief` `<roles>` definition (fail-closed: a doubtful classification counts), never by the finder's or Puck's choice. A pause trigger (below).
   **A fix adds no new mechanism** (a pin test, script, check or gate, for example): a needed one is Puck's build-or-defer call, put to the user only when not building leaves a gap needing their signature (a known-gaps list or a risk-register entry). Until decided the flag stays open; a security-tagged one closes only by the routes above.
2. After all flags are handled, re-dispatch the same reviewer set for round N+1, less Bolt, whose lens runs once. After the first full-lens zero, each lens reads what changed since it last read, every fix included, and what depends on it (naming the re-runnable search, with its range, that found the dependents), not the whole text: a whole-text pass repeats what it has already seen, at the highest cost per round. No lens re-reads the final whole text. Each lens alternates to the other model only where the roster gives two non-author, non-Fable models; otherwise it stays on one model (`references/reviewer-roster.md`).
3. Continue until a round produces zero new blocker or high flags: a round is the full mandated lens set on the text, and zero means zero from every required lens, on text those lenses have seen. A Frame-scope closure is no new flag. Medium and low flags can be carried forward as "known limitations" on Puck's decision, its reason recorded — except a security-tagged flag, which is carried only with user sign-off and a register entry.
4. Surface the final shape to the user at the gate: resolved count, dismissed count (reasons inline in the appendix), any pause-triggered items awaiting their call.

**Pause triggers — Puck MUST stop and surface to the user when:** (a merely unprecedented flag is not one: Puck decides and reports it)

- **Direction-shifting finding.** The flag, if resolved as the reviewer suggests, would change a direction the user already set (not execution detail). Direction shifts route through them; execution-level calls do not.
- **Guardrails-domain.** External publishing, destructive git, force-push to main, or anything requiring explicit approval under the project's own instructions or Puck's definition — a hard operational rule beats every value.
- **Security finding not being fixed.** Carrying or closing a security-tagged finding other than by a fix or a `<roles>` exception accepts a risk, needing the user's sign-off for that finding and a register entry. No reason-only dismissal.
- **Frame question at Spec.** A finding naming an actor, asset, trust boundary or deployment the locked Frame lacks, that would be left out of scope or its risk accepted.

No "appendix and move on" default — every flag gets handled (resolved, dismissed-with-reason, or paused; a security finding per step 1). No silent dismissals.

**The 3-round pick, for every review loop; others refer here.** New text, including every fix whatever the severity of the finding it answers and text an implementation gap adds, gets its own review, of the changed part and what depends on it, and that review counts toward the 3. At 3 rounds on one text under unchanged scope (the signed Frame scope has not changed), Puck picks one and logs why: continue; cut the scope or mechanism that keeps producing findings; or, with no blocker or high open, close the rest as accepted lows. Continuing unchanged needs a reason, and names the round of the next pick. The log line carries Highs per round, fix-induced share, ruling-induced share, cost so far and open findings. A pick that meets a test in `puck-resident` rule 2 goes to the user first: closing a security-tagged flag unfixed, cutting a protection (a planned one included), or dropping something they asked for. ⛔ Nothing closes by reaching the number: every open flag stays open until it is fixed or closed on its own terms. A Frame cannot set a different number. A flag in text a fix wrote or made wrong is a new flag, marked fix-induced, and also tagged a variant when the fix moved a related defect to a new anchor; a flag in text a user ruling or a Puck edit answering no flag added is ruling-induced, counted apart. When the fix-induced share stays high as the count nears 3, hold a design conversation with the author rather than run another round.

</stopping-rule>

<dispatch-template>

When dispatching a reviewer, include:

~~~
## Your role
[Reviewer name] — apply your [lens from `references/reviewer-roster.md`] lens to the attached draft.

## Document
Path: <absolute path to draft doc>

## Output contract
Findings (severity, title, reasoning, anchor, defect class with its other sites and the search that found them) and Domain Questions (max 5, or "no high-relevance questions for this domain") — the contract in this skill's `<per-reviewer-output-contracts>`.

## Output location
Write to: scratch/<doc-name>-review-r<N>/<reviewer>.md
(Or single-file mode: append your section to scratch/<doc-name>-review-r<N>.md)

## Actor set
<pasted verbatim: the signed actor set from the locked Frame's `## Threat-model scope`; before it is signed, the draft set from the intake's `## Security implications (draft scope)`, labelled draft; with neither, "no actor set exists">

## Round context
This is review round <N> of <calling stage: /brief Stage 1 (Intake), Stage 2 (Frame), or Stage 3 (Spec)>.
[If round 2+: reference prior round's flags and what changed, marking which changes are fixes and which text a user ruling or a Puck edit answering no flag added.]

## Constraint
Produce only flags whose lens you actually have. Do not pad. Empty review (no flags) is a valid output and a real signal.
~~~

Always include the working directory and the scope boundaries — what the reviewer may read and where it may write. Set `model` on the `Agent` call itself, from the lens's row in `references/reviewer-roster.md`.

</dispatch-template>

</expert-consultation>

*Reinforces: `P-HeterogeneousReviewers`, `P-IterateToZero`, `P-TrustThenRetro`.*
