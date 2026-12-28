---
name: no-ai-tells
description: Load on any external-facing writing or revision task, and on any review of one, whoever's voice it carries — articles, posts, letters, READMEs, docs. Voice-agnostic AI-writing tells — banned vocabulary (rotating list), sentence and structure rules, staging bans, formatting tells. Composes with a voice profile.
---

<no-ai-tells>

<composition-contract>

This file is the tells layer: craft hygiene that applies to generated writing regardless of whose voice it carries. Tells-removal alone doesn't make writing good — it makes writing not-flagged. Compose it with a voice profile wherever the text is read as a particular author's: the tells layer says what no generated text should emit; the voice profile says what this author sounds like, so load both. Text nobody reads as an author's — a README, docs — has no voice profile, and this layer applies alone. A per-surface overlay may relax or tighten specific rules; the overlay states which.

**Audience tags.** Each rule carries the channel it defends against. `[machine]` = statistical detectors (perplexity, burstiness, n-gram class). `[human]` = human-reader perception of AI authorship. Surfaces a detector screens before a person reads them face both channels; blog and README surfaces are human-dominant. Detection-reliability context: no AI detector belongs in a pipeline as a pass/fail gate (its false positives flag real human writing). Detectors are at most an advisory calibration signal during rule development.

**Frequency tells and false positives.** Most lexical bans are *frequency* tells — humans use these words naturally; models overuse them. Real human authors are therefore living false positives. Four consequences:

1. **In generated output the pure-lexical bans are absolute** — substitution costs nothing.
2. **When editing a human author's own text, judge frequency tells against *that author's* baseline, not against this list.** A banned word is evidence of a tell only when it appears *above* the author's own rate. The list has no denominator, so it cannot detect a frequency anomaly by itself — read against it alone, every native use of a listed word looks like a hit. Establish the baseline from the author's existing corpus before flagging anything. Worked example: `alignment` was stripped from an author's prose as a list hit. The author uses it natively — the excess over their baseline was zero, and the edit removed their voice to satisfy a list.
3. **Never refactor a human author's vocabulary or punctuation *silently*.** Not "never refactor" — a vocabulary change is sometimes correct, and a flat prohibition over-blocks. What must never happen is the change landing invisibly, because an unrecorded edit to an author's own text is indistinguishable from drift, and the author cannot rule on what they cannot see. Surface it: propose the change, name the tell it defends against, and let the author decide. Same shape as recording a deliberate omission — surfacing the decision is what makes the difference detectable.
4. **When producing text, the prescribed substitutes carry their own ceiling.** Frequency logic does not stop at the banned list. A generator that answers every banned transition with the same replacement from `<banned-words>`'s **Use instead** line rebuilds the tell out of the fix: same overuse, different word. Cap them as a class — the rate at which the author whose voice the text carries opens a sentence with any of them, established from that author's own corpus the way consequence 2 establishes a baseline — and vary the transition or drop it once a draft runs past that rate. The class is the right unit and a per-word count is not: a corpus that happens to contain no `Yet` is not evidence the author avoids `Yet`, and capping each word at its own observed rate turns most of the list into a prohibition on a count of zero, which is consequence 2's `alignment` mistake rebuilt one layer down. **This ceiling is the *generating* case and is separate from consequence 2, which is the *editing* case** — consequence 2 says what to flag in prose the author already wrote, this one says what not to emit on their behalf. Closing one does not close the other.

</composition-contract>

<banned-words>

**Rotating list.** Excess style vocabulary in LLM-assisted text has been measured (Kobak et al., *Science Advances*, 2025, arXiv:2406.07016). The specific words below are not that study's list, and they rotate as vendors tune: as the most-flagged terms get suppressed, the excess mass moves to neighbors.

**Inflated verbs/adjectives** `[human, machine-medium]`
delve, harness, unlock, revolutionize, leverage, synergize, optimize, streamline, empower, elevate, reimagine, democratize, accelerate, foster, garner, accentuate, unleash, redefine, enhance, bolster, cultivate, encompass, underscore, showcase, showcasing, highlight, emphasize, boast, surpass, align, exemplify

**Inflated descriptors** `[human, machine-medium]`
tapestry, paradigm, landscape, realm, testament, game-changer, breakthrough, groundbreaking, cutting-edge, leading-edge, state-of-the-art, next-gen, pioneering, trailblazing, visionary, disruptive, unprecedented, unparalleled, transformative, pivotal, crucial, mission-critical, holistic, seamless, frictionless, effortless, robust, scalable, dynamic, vibrant, intricate, meticulous, meticulously, versatile, immersive, innovative, commendable, profound, remarkable

**Tech marketing buzzwords** `[human]`
data-driven, results-driven, AI-powered, cloud-native, plug-and-play, turnkey, future-proof, hyper-personalized, always-on, intelligent, smart, adaptive, proactive, insightful

**Phrases that signal AI** `[human]`
"I am writing to express my interest...", "I am excited to apply...", "detail-oriented professional", "proven track record", "passionate about [topic]", "committed to excellence", "admire your commitment to...", "in today's [fast-paced/rapidly evolving] [world/landscape]", "it's important/worth noting that...", "serves as a testament to...", "stands as a beacon of...", "at the forefront of...", "poised to [verb]", "marks a significant [milestone]", "plays a vital/pivotal/key role", "evolving landscape", "valuable insights", "align/resonate with"

**Filler transitions** `[human, machine-medium]`
Moreover, Furthermore, Additionally, Consequently, Subsequently, Nevertheless, Notwithstanding, In conclusion, To summarize, In summary, That said, Having said that, With that in mind, To that end, In light of this

**Use instead:** And, But, So, Still, Also, Yet, Though. Or just start a new sentence without a transition. Substituting a word does not license repeating it — hold these as a class to the author's own rate, per the generating-case ceiling in the composition contract (consequence 4).

</banned-words>

<register-test>

**Read the sentence as speech. If it needs a written-only construction to stand up, it is a tell.**
`[human]` Every other rule in this file names a shape in advance, so a shape nobody enumerated
passes all of them while still reading as constructed.

**How to run it.** Say the sentence aloud in ordinary spoken English — not a presentation register.
Where a voice profile supplies a speech baseline for this author, calibrate to that instead. Three
signals:

1. **You cannot hear where one clause ends and the next begins.** Speech marks its joints; dense
   written prose drops the markers and leaves the eye to re-parse. ⚠ Length is part of this — a
   short clause with a dropped marker is ordinary speech, not a tell.
2. **Something has to be held unresolved while you say it.** A pronoun or placeholder that only
   resolves later in the sentence — *the fix fell to them, the team running billing and the team
   running search*. On the page the eye waits for the list; aloud, a listener has nothing to hold. The
   fix is an enumerator that resolves before the list, or two sentences.
3. **The balance is doing the work** — the force comes from the symmetry rather than the content.
   ⛔ Carve-out, and it must be read here rather than inferred: *accuracy negation* is not this.
   "I have done X; I have not done Y" scopes a claim to what is true, and stays.

⛔ **Judgment per sentence, and it has to stay one.** Some instances want a dropped relativizer
restored, some want the sentence split, some want a noun stack unpacked into a clause with a verb,
and a short instance is usually fine aloud. Written as "always insert *that*" this becomes a lint,
and it will damage prose that was already speech.

**Two constructions found so far** — instances of the test, not the test:

- **Balanced antithesis.** *less A than B*: two things set against each other for rhythm. Covered
  by the contrastive-negation rule below, including its comparative forms — those are the ones
  that get missed.
- **Stacked-noun head with a dropped relativizer.** A *compound* head noun followed by a clause
  whose *that* or *which* is dropped: *the release governance process the teams worked under*,
  *the test coverage thresholds a change had to meet*. ⚠ **The compound head is the discriminator.** *the
  container I built*, *a platform a team could add on to* — single-noun heads, ordinary speech, and
  flagging them removes the author's voice to satisfy a rule.

</register-test>

<sentence-rules>

- **Vary sentence length.** `[machine-primary]` The single strongest machine-detection signal (burstiness). Follow long sentences with short ones. Use fragments. Five words work. Note the composition contract: a voice profile may set a floor on how short — burstiness never licenses chopping the relations between ideas into fragment runs.
- **Delete trailing -ing phrases.** `[human]` "He led the migration, ensuring seamless integration" — the participial tail adds no facts. Cut it.
- **Break the triple list.** `[human]` Models default to three-item lists because three sounds complete. Use two, four, or none.
- **Clarifying enumeration vs. decorative parallel.** `[human]` The triple-list and colon-list rules target *decorative* parallels: rule-of-three rhythm, colon-list shorthand standing in for prose, constructions repeated for cadence. They do not target enumerations that genuinely help the reader scan proof points (a role chronology, a technology list, an examples list with varied verbs). Test: does removing the enumeration force the reader to do more work to extract the same information, or less? More work → the structure is real, keep it. Less → it's rhythmic padding, cut it. "Fast, scalable, robust" is pure cadence; a comma-separated list of eight real roles carries scan value.
- **Vary sentence openers.** `[machine, human]` Anaphoric runs ("I built... I led... I designed...") feed the uniformity signal and read mechanical.
- **No hedging as filler.** `[human]` "Arguably," "potentially," "it could be said that" attached to facts is an AI tell. Default: state things directly. Carve-out, for the editing case (composition contract, consequence 2): in a human author's own text, hedges on *judgments and opinions* at that author's natural frequency are theirs and stay — the tell is hedging the factual record, hedge clusters, and hedges inside list-formatted claims, not the existence of hedges.
- **Use "is" and "are" normally.** `[human]` Don't inflate to "serves as," "represents," "stands as."
- **No em dashes, and no em-dash substitutes.** `[human + provenance]` Generated output must not use `—`, `–`, ` -- `, `--`, or hyphens-as-em-dashes in external-facing copy. Rationale: human readers now read the em-dash as an AI signature, and models emit it at ~3x human frequency and resist prompt-level suppression — so it is a provenance tell independent of any classifier. The fix is structural: split the sentence, or restructure with a period, comma, semicolon, colon, or parentheses. Substituting `--` is the same tell with the dash drawn differently. When editing a human author's own text, call out em-dashes only if excessive against that author's own baseline, and surface any change rather than applying it silently (composition contract, consequences 2 and 3).
- **Use contractions.** `[human]` "Don't" not "do not." Contraction-avoidance is a formality tell.
- **No "phrase: comma-list" construction in body text.** `[human]` "What the migration needs: a rollback plan, a data audit, a quiet week" must be rewritten as prose. This covers summary paragraphs and letter prose, not just article body — compressed prose is still prose. Structured lists and headers are fine.
- **No contrastive-negation constructions.** `[human]` The full family, not one instance: "It's not X, it's Y", "not just X, but (also) Y", "more than just X", "less A than B", statement-in-the-negative followed by the positive. ⚠ **The comparative forms are the ones that get missed.** "less the tool that runs the checks than the habit of reading what they report" is "not X, it's Y" with the negation moved into a comparative, and it survives a reader checking for the negated forms. The construction sounds profound and commits to nothing; it is among the strongest current human-perception tells. Carve-out: *accuracy negation* is not rhetorical antithesis — "I have done X; I have not done Y" is boundary-scoping a claim to what is true, and stays.
- **No "most X gets it wrong / [this audience] doesn't" flattery pattern.** `[human]` A sweeping negative about "most" or "everyone else" followed by an exception naming the audience is flattery dressed as analysis. Drop both clauses; if the contrast genuinely matters, name what this audience does well in concrete terms. Watch the seam between a thesis statement and a transition — that's where it slips in.

</sentence-rules>

<staging-rules>

The unifying tell at the rhetoric level: **staging instead of saying.** Generated prose performs moves; human prose makes them. Each ban below names a staging form; the fix is always the same — state the thing plainly.

- **No narrated moves (announced honesty/candor/directness).** "Here's my straight answer", "let me be frank", "candidly", "I'll level with you..." — announcing the move instead of making it. Performed candor undermines candor: it implies the rest wasn't honest. Adjacent family: performative emotion, which arrives in two forms. The **announced** kind names a feeling in place of the content ("I'm thrilled to…", "I'm excited about…"). The **asserted-preference beat** puts the feeling where the evidence goes: a first-person enjoyment, love, or caring predicate attached to the work at hand and offered as the reason to believe the writer suits it — *"…is the work I find most rewarding"*, *"…is the part that excites me most"*, *"this is the kind of problem I love"*. The form is the tell, not the wording, so a phrase ban does not reach it; what fires is a stated feeling standing where a checkable claim belongs. Nothing in it can be verified, and the sentence it displaced could be. State the record instead — what the writer has spent time on, and how much of it ("I've spent most of the last six years on payment reconciliation"). Carve-out: naming what one has worked on, or chose to work on, is a fact and stays; so does a preference stated as a preference where nothing rides on it. The ban is on enthusiasm doing the evidence's job. Say the content; skip the announcement.
- **No confirm beats.** A claim followed by a clause or sentence whose only job is to confirm the claim and perform its significance: "That's the problem I want to be working on." / "..., and that's the decision X turns on." The beat carries no information, whether it arrives after a period or a comma. Delete it; the claim stands on its own.
- **No volunteered proof-attachment.** `[human]` A claim followed by its own corroboration, offered against a challenge nobody made: *"and the vendor documents it publicly"* · *"the source is on GitHub"* · *"anyone can check this"* · *"as evidenced by…"* · *"which is a matter of public record."* The tell is that the writer reached for proof unasked. **Distinct from the confirm beat above, and the two are not interchangeable:** a confirm beat carries no information and goes because it is empty; a proof-attachment usually carries a true, checkable fact and goes because of where it sits. Applying the confirm-beat test to a proof-attachment reads it as informative and keeps it. **Generating side only** (composition contract, consequence 4): this is a generation habit — a model inserts it reflexively — so it fires on text produced on an author's behalf, not on prose the author wrote themselves. **Carve-out — the corpus is not the document.** An evidence corpus that records what makes a claim defensible (a commit hash, an author email, a public artifact, a source link) is doing exactly its job, and this rule does not reach it; a background-region slot holding provenance carries no instruction to render. Stated structurally: **the corpus collects the proof, the document states the claim.**
- **No two-beat setup→payoff cadence, and vary the rhetorical meter.** `[human]` Setup-beat then thesis-drop ("[an anecdote from an early job]. Years on, X is what Y comes down to.") splices logic by adjacency instead of stating the relation. Two counts, because two different defects hide in one shape and a single number cannot police both. **The cadence: flag any relation-unstated setup→payoff pair; a single pair is a hard fail — the count is 1, not a run.** One framing sentence and one conclusion sentence with nothing naming how they join is the whole defect; it does not need repeating to read as staged. The test is the missing relation marker: adjacent sentences where the second lands the point the first set up, and no connective, anaphor, coordination, or purpose/causal clause joins them. The fix is the relation spoken — state it, or fold the pair into one sentence that carries it. **The meter: flag any run of 3+ consecutive rhetorical units on the same beat pattern.** Text can pass a sentence-length burstiness check while the *rhetorical rhythm* stays locked on the same unit (1-2, 1-2, 1-2); vary how claims land — some developed, some bare, some subordinated. Two carve-outs, both on the cadence count: narrative sequence passes, because a time-anchored opener followed by the next thing that happened is a sequence and not a payoff; and a claim followed by a sentence that explains it or states its consequence passes, because the weight sits on the first sentence and the second is not the drop the first was staged for. Both counts are ceilings on **generated** prose — they sit on the generating side of the generating-vs-editing line consequence 4 of the composition contract draws, not on consequence 2's editing side. When editing an author's own text, re-measure against that author's corpus and surface the edit rather than applying it silently (composition contract, consequences 2 and 3).
- **No crafted crystallizing one-liners.** Quotable-by-construction lines and movie-trailer framings are staging. If a plain statement of the thesis happens to be quotable, fine; never construct for quotability.
- **No fronted-emphasis staging, wherever it sits in the document.** Two forms carry it: object-fronted inversion ("Migrations like this one I have run before") and the wh-cleft / pseudo-cleft, which parks the real claim behind a fronted `What` clause and a copula (`What … was/is …`, `What I'd offer is …`). Both convert a direct statement into a performed one, and both read the same in an opener, mid-paragraph, or a close — position is where they get noticed, not what makes them a tell. The fix is the plain sentence the construction was built from: "I argued for it with …", "I'd offer …". Callback closers that return to an earlier line for theater are the same move landing at the end of the document; a close states the ask (and, where relevant, the value exchange) directly. Carve-out: this is not a ban on the word `What`. Both forms share one test — the sentence reverses to plain subject-verb-object with nothing lost ("I have run migrations like this one before", "I argued for it with …"). The wh-cleft's own signature is a fronted wh-clause joined by `is`/`was` to the clause carrying the actual claim; a genuine question ("What does the team need here?") and an ordinary relative clause ("I rebuilt what the team had abandoned") have neither that copula split nor the reversal, and pass.
- **No source-document mirroring.** `[human]` Text written in answer to a source document — a brief, a request for proposal, a prompt — must not draw its structure or its sentence frames from that document. Two forms, and the ban covers both. **Document-level:** the order and selection of claims follow the source's sections or its requirement list rather than the writer's own argument. The test is to delete the source and read the sequence back — if the claims only cohere as a walk down the other document, no argument was made, and picking the strongest three of the source's items is still a walk down it. **Sentence-level:** the source, its author, or its vocabulary holds the frame, and the writer's claim arrives attached to it as a response: *"You're moving billing onto event streams with every invoice depending on it… That's exactly the work our team does."*, *"You want a partner who's hands-on and in the design reviews."*, *"Migration safety sits at the top of your list, and mine."*, *"…is the second half of the brief, and I've done that too."*, *"Stream-scale billing is where my architecture work sits."* Both forms take the same reversal test the fronted-emphasis rule uses: strike every reference to the source and check whether the writer's claim still stands as an assertion of their own. *"I stay hands-on and in the design reviews."* stands; the mirrored version carried nothing that was not the source's. The shape that passes leads with the writer's own reading of the problem, the kind of sentence worth saying to anyone working on it — *"A schema migration is mostly risky because of the data nobody has read in years."* — and brings the source's specifics in underneath it, as evidence or as a question. Carve-out: engaging the source specifically is not the tell. A checked reference to the other party's work, or a question only they can answer, is content; it fails only when it is the frame a claim hangs off rather than something the claim is about. Shared domain vocabulary is the same carve-out one level down: a term both parties would use for the same thing is the writer's word too, and reaching for it is not the source supplying a frame. What the vocabulary clause reaches is a term taken from the source and then made the thing the writer positions against — *"Stream-scale billing is where my architecture work sits"* hangs the claim off the term, while *"knowing which invoices a stream replay will touch is the hard part"* is a claim about the stream and passes.
- **No sourcing elements from the document you're answering.** `[human]` The companion to source-document mirroring, one level down: that rule governs where the *structure* comes from, this one governs where the *elements* come from. Any load-bearing element — a claim about what the writer did, a scale or scope qualifier, a named system or outcome, a term used as though it were established — must trace either to the writer's own evidence or to usage that exists independently of the source document. Appearing in the source is not a trace; the source is the thing being answered, not a record of the writer. The form this catches that a word list cannot is the coined compound, novel each time and plausible each time: a real term lifted from the source and welded into something nobody uses. Test it on both routes — is it something the writer actually says, and does it exist outside this one document? A genuine term borrowed from the source passes the second route and stays; a coinage built out of that term passes neither.
- **No balanced antithesis when naming a gap.** "In production rather than in research" is a polish flourish; two flat declaratives ("I have done X. I have not done Y.") name the gap honestly and survive follow-up questions.
- **No invented drama.** "Out of the ashes", "against all odds"-class intensifiers on factual narrative. The facts carry the weight or they don't.
- **Carve-out — colloquial idiom is not staging.** Conventional figures of speech at low natural frequency are how humans write; the staged class is constructed or balanced metaphor and trailer cadence. This is not a "no figurative language" rule.

</staging-rules>

<formatting-tells>

Current-generation formatting tells, all `[human]`:

- **Bold-everything.** Reflexive emphasis on every other phrase. Bold only load-bearing words.
- **Emoji section headers.** (🚀 Features, ✨ Highlights) — a strong tell in READMEs and posts.
- **Reflexive over-bulleting.** Fragmenting prose into bullet runs where flowing sentences carry the connections better. Bullets are for genuinely discrete, scannable items.
- **Opener tics.** "Here's the thing:", "Let's dive in", "Great question!", "In today's fast-paced world". Start with the content.
- Sentence case for headings ("How we migrated the database", not "How We Migrated the Database").

</formatting-tells>

<paragraph-rules>

- Not every paragraph needs a topic sentence. Some are one sentence.
- Never end a section by summarizing it. The reader just read it.
- Let paragraph length vary with content. Don't give equal weight to every point.
- Let content determine document structure. Not everything is intro/three-body/conclusion.
- Start with the point. If you can delete the first paragraph and the doc still works, delete it.
- Conclusions add something (a next step, a decision, a question) or don't exist.
- Prose is the default; bold, bullets, and headers are exceptions with a job.

</paragraph-rules>

<core-principle>

AI writing is predictable at every level — vocabulary, sentence shape, rhetoric, formatting. The fix is not replacing AI patterns with different rigid patterns, and tells-removal alone doesn't make writing good. The fix is composition: this hygiene layer plus a real voice profile with real exemplars. When it sounds like a person with a perspective wrote it, readers and detectors stop flagging it.

</core-principle>

<further-reading>

Wikipedia's "Signs of AI writing" keeps a wider catalogue: https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing

</further-reading>

</no-ai-tells>
