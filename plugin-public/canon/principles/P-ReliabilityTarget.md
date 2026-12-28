---
name: "P-ReliabilityTarget"
anchors: ["V-Reliability"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  A reliability target that is stated is stated in full: the indicator, read
  from the consumer's side, that says whether the surface is working; the
  objective that indicator must hold and the window it holds over; and what a
  breach obliges. An error budget is the standing form of that last part,
  named as an example of it rather than as its limit.
  The target is stated before the surface is measured against it. A threshold
  set after reading the measurement describes what happened and commits to
  nothing.
  A target whose indicator cannot currently be read is the finding: either the
  instrument gets built, or the target is not stated (P-InstrumentBefore).
  A target may be one indicator and one threshold. Size it to the surface
  rather than to the vocabulary.
  Where a production surface runs with no target, that is a recorded decision
  rather than a blank. Production is the threshold P-InstrumentBefore sets.
  The cue is being asked whether a surface is reliable enough and having
  nothing to answer with. State the target, or record that none is set.
---

A reliability target that is stated is stated in full. (Anchors V-Reliability — its clause *"where one is stated, the surface is measured against it"*.)

**Why.** The value commits a surface to being measured against its target where one exists. A target that names a number and nothing else cannot discharge that commitment: with no indicator there is nothing to read, with no window the number is unfalsifiable (99.9% of what, over what period), and with no consequence a breach is an observation rather than a commitment that failed. So the value's measurement clause is only operable if the target carries the parts that make it measurable, and supplying them is what this item does.

⚠ **The evidence base here is named practice, not a standards survey.** The indicator / objective / error-budget vocabulary is well established in site-reliability practice, where the service level indicator is the measured signal, the objective is the target the indicator must hold, and the error budget is the permitted shortfall that a breach spends. This item adopts the vocabulary and the minimum content, not any particular framework's schema — and the sibling `P-RecordDataHandling` rests on a primary-source survey that this one does not have. Read the field set as the minimum that makes "measured against it" possible, and treat a proposal to extend it as open rather than as a deviation.

**How it shows up.**

- **The indicator is read from the consumer's side.** What the surface reports about itself answers whether its own code ran; whether the surface is working is a question about what the caller got. A process that is up while every request it serves times out satisfies an internally-keyed indicator and fails the one that matters (`P-CheckCoversTheClaim` — the check is keyed on the attribute the claim is about).
- **The objective carries its window.** A rate without a period is not checkable, and the period is what decides whether a single bad hour is a breach.
- **What a breach obliges** is the half most often left off, and it is what separates a target from a hope. An error budget is the standing form: the objective implies a permitted shortfall, a breach spends it, and exhausting it obliges something — work stops, the fix takes priority, the target is renegotiated. Other forms exist and the clause is written as a property so they are inside it; the error budget is named anyway, as the backstop for a reader who has the property and cannot tell that it applies.
- **Size it to the surface.** One indicator and one threshold is a target. The failure this clause blocks is not a small target but a declined one: an agent that reads the field set as requiring a framework concludes the surface is too small to have a target and states nothing, which is the outcome with the least information in it.
- **The timing test is the same shape as its data-side sibling's.** A purpose written after collection is a justification; a threshold set after reading the measurement is a description. Both are checkable in the record's own ordering, and neither depends on where the record lives.

**Where no target is stated.** The value rules explicitly that a target may be absent — it is weighed on any surface that runs, "whether or not that surface states a reliability target", and the absence "removes the yardstick, not the question". This item does not overturn that and does not require a target anywhere. What it requires is that the absence be a decision on the page rather than a blank, so that a later reader can tell *considered and declined* from *never asked* — which is `P-PreserveDecisionSpace` applied here, and the same inspectable-proxy move V-Consistency makes when it treats a divergence with no written reason as the defect. ⛔ Recording that no target is set is not a smaller version of setting one, and it does not discharge the value: the design half is still weighed.

⚠ **That clause is fenced to production surfaces, and the fence is borrowed rather than coined.** An unfenced "any surface that runs" would oblige a written decision for every one-off script, which is the scope that gets a clause waved off on the trivial case and then waved off on the case it was written for — a ruling enumerates what it governs. `P-InstrumentBefore` already defines the only production threshold this canon has ("anything not explicitly time-boxed is production", no exception for the author's own use), and reusing it is what keeps two items from carrying two thresholds under one word. ⛔ **Borrowing the threshold is not borrowing the universal-target scope the paragraph below rejects**: the fence decides which surfaces owe a *record of the absence*, not which surfaces owe a *target*. Nothing here makes a target owed anywhere.

**The boundary with V-Reliability.** The resilience patterns — timeouts, retries with backoff, circuit breakers, graceful degradation — stay in the value and are deliberately not restated here. The value governs the design half, which is weighed; this item governs the artifact, which is produced. An item that carried both would make the value's own disambiguation clause unreadable, since the two texts would then be answering the same question in two tiers.

**The boundary with V-Observability.** The readable-indicator clause depends on `P-InstrumentBefore` rather than claiming Observability as a second anchor. Observability owns whether the behaviour can be seen; this item owns whether a commitment was made about it. That is the same split the value already draws when it rules that measurement alone is not evidence the value was weighed.

**The cue is being asked whether a surface is reliable enough and having nothing to answer with.** Being unable to answer is the finding, not a gap to fill retroactively by reading the last month of data and calling the result the target.

⛔ **REJECTED: every production surface states a target before its first real run.** An earlier reading modelled this item on `P-InstrumentBefore`, borrowing its production threshold and making a target universally owed. Rejected because V-Reliability rules the opposite on its face, and a principle contradicting the value it anchors to is not an authoring choice. Recorded because it is the reading an agent falls into unprompted: the sibling principle takes the strong line, the analogy is clean, and "some surfaces need no target" reads like an exemption to be argued away rather than as the value's stated position. Whether the value should be tightened is a maintainer question, not one to settle by writing the tighter rule at the principle tier.

⛔ **REJECTED: a percentage as a target.** "Three nines" on its own passes as a target in conversation and fails every test above — no indicator, no window, no consequence. Recorded because it is the form a target most often actually takes, so an agent that checks only for the presence of a number will find one.

⛔ **This item is unenforced prose and says so on its face.** Nothing detects a running surface whose target is absent, unmeasurable or unrecorded, so `P-GuaranteeByMechanism` is not satisfied and no trip-wire is named — per `P-Defer` DF1, naming an event nothing watches for reads as handled and silently no-ops. A check is conceivable (a surface declaring a target whose indicator resolves to no live measurement) and has not been built.

⚠ **OPEN — whether a target is universally owed is the maintainer's ruling, and this item is written not to pre-empt it.** If the answer is yes, the change is to V-Reliability's absence clause first and this item follows; the statement's last two clauses are what would move. Recorded rather than resolved, because the tighter rule is available to write and writing it here would settle a value-tier question at the principle tier.

⚠ **OPEN — where the record lives is not settled, and this item does not turn on it.** Canon carries two homes for a project's decision records: the project's own repository, entailed once a project is a repo, and an external substrate that holds a record until it is pulled into a project. Both obligations above are stated as ordering tests rather than location ones and hold under either.

**Anti-example.** A dashboard with a green tile and no stated objective, cited as evidence the surface is reliable. A target of "99.9% uptime" with no window, no indicator definition and no consequence — which cannot be breached, so it is never wrong. An objective set by taking the last quarter's measured availability and rounding down, which commits to nothing that was not already happening. A surface running for months where nobody has asked what working means, and no record says the question was considered.
