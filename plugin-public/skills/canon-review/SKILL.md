---
name: canon-review
description: Load when writing a new canon item (a value, principle or canon decision record; not a project ADR), reviewing one for approval, trimming one that has grown, or deciding whether a rule belongs in the statement or the body. Carries the statement/body split and the four compile targets, the delete-test that sets a statement's length, the checkable-predicate rule that keeps a clause from being decorative, the posture-once/cue-per-rule split, the value-versus-principle taxonomy test, the accretion check, and the one-commit-per-approval gate. NOT for checking whether work conforms to canon — that is the Charon agent's review, pointed the other way. Invoked on demand; never declared in an agent's `skills:` list.
agent-preload: never
---

<canon-review>

## What ships, and what does not

A canon item is one file: YAML frontmatter carrying `statement:`, then a body.

**Canon compiles into four targets — prose, mechanical (a hook, script, a CI gate or CLI verb), skill, agent — or none, and one item's clauses can split across several.** The `statement` is the light, agent-facing form; the prose target is the generated always-loaded rules file that `puck canon render` writes. **The body is not always-loaded**: an agent reaches it only by opening the item. **Review an item knowing its destination** — a statement bound for a hook and one bound for prose want different things from the same sentence.

⛔ **The generator fails closed on `last-reviewed: null`.** An unapproved item is a parse failure, not a skip. So approval is not bookkeeping — it is the act that ships the item, and until every item is approved nothing renders at all.

⛔ **Never edit the generated rules file.** It is overwritten on the next run and the item is the record.

The wording of a hand-authored rule follows the agent-design skill's tests; this skill decides a rule's placement and compile target.

## The bar: the minimum that makes an agent FOLLOW the rule

Not understand it, not agree with it, not be able to reconstruct it. **Follow it — and raise it when it cannot be followed or is wrong for the case.**

⇒ **A statement never has to persuade, so rationale is not surplus in it, it is the wrong content.** That is the principled reason to cut, and it is stronger than "it reads long."

**The delete-test, per clause:** remove it, and ask whether an agent still behaves correctly. If yes, it goes to the body.

⛔ **SURVIVAL MEANS SURVIVAL IN A SHIPPING CARRIER — another item's `statement`, or an implementation
the item's record names. A BODY HIT IS NOT SURVIVAL.** The body is not always-loaded, so a ruling moved
to a body has left every agent's runtime context unless a carrier still holds it.

⇒ **Check a cut by grepping the carriers, not the corpus** — the statement blocks across the whole
corpus, plus any implementation a record names — with a positive control on the same instrument.
`P-CheckCoversTheClaim` names the failure exactly: the check's key (whole file) did not match the
claim's key (the shipping field).

⚠ **The same key error makes a `⛔ REJECTED` paragraph look like a fix when it is not.** A rejection
recorded in a body does not bind runtime. If the rejected form still ships from a sibling item's
carrier, the rejection is invisible at the moment it is needed and the sibling supplies the wrong
answer unmarked. **Rejecting a form obliges you to check no carrier anywhere still ships it.**

⚠ **The boundary: a statement may carry a reason where the reason changes what an agent DOES** — most often when two rules conflict and the reason decides which wins. That is a decision procedure, not rationale.

## Every clause must be checkable by a reader who has only the words

A clause turning on something the reader cannot observe — *did anyone notice*, *is this likely to be wrong*, *did they intend it* — cannot be applied. It reads as a rule and quietly becomes decorative.

**Find the inspectable proxy.** Worked example: *"a divergence nobody noticed is never legitimate"* turns on a mental state. *"A divergence with no written reason is the defect"* turns on whether a reason exists — and is strictly broader, because it also catches the divergence someone noticed and chose not to record.

⚠ The proxy is deliberate and worth saying so in the body: often the *true* criterion is real but unmeasurable from inside, and the proxy is what drives it.

## Prefer a property with examples over an enumeration

A list invites the reader to conclude that an unlisted case falls outside the rule. Name the property, then give the standing cases as examples of it, explicitly not as its limit.

⚠ **Keep the examples even when the property subsumes them.** They are the backstop for when the property fails to fire — which happens exactly when the agent cannot tell that it applies.

## The balance test is not "is it complete"

The reader can open the item for more; the rendered file names the path. So the question is **does the statement leave the agent knowing it should go look.**

⛔ **A statement that reads CLOSED is the dangerous kind of short** — nothing prompts the load. One that leaves its open question visible (*"if you have a good reason to leave Rust"* — what counts?) points at the body by construction.

⚠ The pointer is prose, not a mechanism. Nothing makes an agent follow it.

## Is the statement minimal AND sufficient?

**The test is not size. It is: does the statement carry the minimum an agent needs to implement the
rule — minimal enough, but not too minimal.**

Two instruments already in this file answer it, and they answer opposite failures:

- **Too much** → the delete-test, per clause. Remove it; does an agent still behave correctly?
- **Too little** → the balance test. Does it leave the agent knowing to go look? A statement that
  reads CLOSED is the dangerous kind of short.

⛔ **Do not gate on a byte count against a tier median.** It is not reproducible — the unit (raw YAML
block vs dedented) and the population (does the un-reviewed baseline count?) are both undefined, and
careful readers measuring the same corpus get different medians. A check whose whole value is
mechanical comparability, that careful readers cannot reproduce, is not a check.

⚠ **Size is still a useful SMELL, and that is all it is.** An item far above its neighbours is worth
a second read; it is not a finding on its own. **Correction-driven accretion** is the mechanism that
produces it: each time the maintainer corrects a point, emphasis lands at the correction, every
addition is load-bearing in its moment, and nothing comes back out once a neighbouring clause grows
to cover the same ground. It is invisible from inside any single round — so re-run the delete-test on
the WHOLE statement at the end of a session, not only on the clauses that were touched.

## Who decides what

| | |
|---|---|
| **Maintainer** | Is this the ruling? Is anything ruled missing? Is anything in here not a decision? |
| **This skill's reader** | Will an agent apply it correctly? Length, clarity, checkability, accretion. |

⛔ **Do not ask the maintainer whether a statement "reads right."** The maintainer holds the intent, and so cannot read the words the way an agent that has only the words will. Ask about content and scope; decide usability yourself and report the call.

⚠ **The usability pass runs on EVERY item, unprompted.** Nothing asks for it and nothing reports its absence.

## The item's form, and where history goes

```
---
frontmatter — name · anchors (P-) or tier (V-) · last-modified ·
              last-reviewed · reviewed-by · statement: |
---
<the one-line rule>  (Anchors …)

**Why.**              the reasons
**How it shows up.**  scope, application, the binding case
**Anti-example.**     what going wrong looks like
```

⚠ **Report a form deviation only on an item whose body already carries at least one of the three
labels** — an item with none is unmigrated, not defective. Report the unmigrated set as one count, not
per item. ⚠ Values additionally carry `title:`; principles do not.

⛔ **There is no changelog section.** Narration of edits — sizes, restructures, trims, "I moved this
here" — goes in the commit that made the change, never in the item. Git carries it with the diff
attached, which a prose record can never do.

⭐ **But a REJECTED ALTERNATIVE is not narration, and it stays.** `P-PreserveDecisionSpace` forbids
the first and requires the second; they are different things and the item must carry the second.

**THE TEST — does knowing this change how an agent applies the rule NOW?**

- **Yes → into the body**, as a `⛔ **REJECTED: <the form that lost>**` paragraph, placed beside the
  clause it is an alternative to. Not in a trailing section: an alternative read after the rule is
  decoration, read beside it, it is a guardrail.
- **No → git.**

⚠ **Where the alternative goes is scoped by the artifact's shape.** A value or principle is built of
clauses, so each rejected alternative sits beside its clause, as above. A decision record, including a
`D-*` canon item, carries its rejected options in its Alternatives Considered section.

**Worked, both directions.** A viability *test* that an earlier draft let the agent apply itself
STAYS — an agent seeing only "push the decision up" will reinvent the test in order to know when to
push, so recording that it was rejected is what stops it. *"Trimmed 1067 → 753 B"* GOES — it changes
nothing about how the rule is applied.

⚠ **The strongest candidates are the readings an agent falls into unprompted**: a list of examples
read as the boundary, an escalation clause read as "raise everything", a scope enumeration read as
exhaustive. Those are worth a rejected-alternative paragraph precisely because the wrong reading is
the natural one.

⛔ **An agent reading canon from the INSTALLED plugin has no git repo** — the cache is a copy. So
anything pushed to git is unreachable to every dispatched agent outside the authoring repo. That is
the cost of this split and the reason the test is "does it change application" rather than "is it
interesting".

## One commit per approved item

**The delivery is an approved item, not an edit.** Everything between opening an item and stamping
it is pre-delivery WIP and collapses into one commit carrying the approval.

⛔ **Do not commit each revision as you make it.** Under review an item is corrected many times in
one sitting; committing per correction produces a history where the interesting event — the
approval — is indistinguishable from the twelve edits around it, and the commit body ends up
narrating a size change rather than recording a ruling.

⭐ **The commit IS the review hash — that is its function, not just its shape.** Git digests the
tree, so an approval commit names the exact text approved, and any later edit is a diff against it.
⇒ The frontmatter needs no content-hash field, and `last-reviewed` never has to distinguish
approved-as-is from approved-then-edited: the date answers *when*, the SHA answers *what*.

⛔ **An approval that changes NO BYTES still commits — `--allow-empty`.** The pin is the whole
point, and a clean tree is exactly where skipping feels obviously correct. Without the empty commit,
nothing in the repo separates the text the maintainer approved from the text that happened to be
sitting there.

**What the approval commit carries:** what the item now rules, what changed and why, what the
maintainer ruled verbatim, and anything flagged-but-not-decided. Narration of sizes and
restructures belongs here rather than in the item — it is exactly the content this file's own "no
changelog section" rule above bars from the item.

⚠ Where your command scope bars commits, the approval commit is your dispatcher's: report what it
must carry, and never commit against your scope.

## Traps

⛔ **The provenance inversion.** A clause can exist only in the rendered rule and in a statement written from it, having never been in the source. A projection becomes the source and nothing reports it. **When a statement and its shipped rule disagree, establish which came first before deciding which is right.**

⚠ **Local history can give you the inverted answer.** Material imported from another repository has
no history here from before the import, so `git log -S` can show the rule predating the canon it was
rendered from. Check the project's instructions for such imports, and search the history of the
repository the canon was authored in before concluding a clause originated downstream. If no
instruction names where the canon was authored, treat a rule-predates-canon result as unresolved, not as
evidence the clause originated downstream.

⛔ **Never write a count into an item.** "Three rules operationalize this principle", "seventeen standing values" — counts go stale silently and the item then asserts something false with no error.

⛔ **And no project names** — a canon item is globally applicable, which is what makes it canon rather
than a project ADR. A repo name makes the item assert point-in-time project state that goes stale with
no error. Same family as the ban on writing a count into an item.

⛔ **A statement is copied verbatim, never summarized.** If it needs compressing, compress the ruling, not the text — a mechanical trim cannot tell a dropped ruling from trimmed prose.

## A VALUE HAS NO TRIGGER

⛔ **If it has a trigger, it is not a value.** A value is weighed in every decision, so there is no
condition under which it starts applying.

**The shape to recognise:** *"The value is named now; the mechanism fires the first time a surface
does X."* It reads as a considered deferral. It is a misfiled obligation.

⭐ **A TRIGGER IS A DIAGNOSTIC: it means the value is MISSING ITS PRINCIPLE.** So the finding is never
just "strike this clause" — it is **strike the clause AND author the principle the clause was standing
in for.** A value pitched at intent has nothing to trigger on; the moment a condition appears — *when X
happens, do Y* — the item has reached for actionability it is not the tier for. What the trigger gates
is almost always an obligation to produce an artifact (record the target, record what is collected),
and an obligation producing a checkable artifact is principle-shaped, because a principle is *done*
where a value is *weighed*. ⇒ **A trigger is not a wording defect to trim. It is a gap in the corpus.**

⭐ **The corroborating structural tell is an ORPHAN VALUE** — no principle carries an `anchors:` line
naming it, and it has no Principle→Value row in `constraint-edges.md`, in the canon directory alongside the items. **Check the anchor graph when
you find a trigger; the two findings are one finding.**

⛔ **THE RULE IS NARROW, AND THE NARROWNESS IS THE POINT: a value cannot have a trigger ON ITSELF.** It
forbids a condition deciding whether the value APPLIES. It does not forbid a clause that fires on
something else.

⚠ **The case that will keep coming back is a DEVIATION clause, and it is permitted.** V-Security's
*"where a change ships without one of the layers P-SecurityLayered sets out, name what is deferred and either the trip-wire that adds it back or a signed, named acceptance"*
gates nothing — the value binds always, and the clause says what you owe **having not applied it**.
Read the clause and ask what it gates: the value itself, or the reader's obligation after deviating.
Only the first is forbidden. ⛔ Over-applying this rule strips a live obligation out of a statement
and reports it as conformance.

⛔ **Striking a trigger does NOT demote the item.** Tier is a separate question, decided by the
taxonomy test below, and a removed trigger is not evidence for it.

## Taxonomy: is this actually a value?

⭐ **The definition to test against: values are high-level statements of intent; principles are
specific and directly actionable.** Read the item and ask which it is. An item that tells an agent
what to DO is a principle no matter which directory it sits in.

⭐ **The ladder.**

- **Value** — what we care about; the axis you trade on. It supplies the **why** for everything
  beneath it, and that relation is already mechanised: the `anchors:` line runs principle → value and
  means *"this is why this directive exists."*
- **Principle** — **what to do** about it. Directly actionable, but a directive rather than a
  procedure.
- **Skill or decision record** — **how**. The steps.

⛔ **"A principle is the how" is the wording to avoid, and the cost is concrete.** Principle
statements are always-loaded and ship into every session; a procedure written into one spends
permanent context on something that only matters while you are doing the thing. Test it: *all code
work happens in a worktree* is a principle — what to do. How you cut one lives in a skill.

**The operational form of the same split: a value is weighed, a principle is done.** A value is a quality you trade against other qualities; a principle is a standing directive, anchored upward to the values it serves.

**Tells that an item filed as a value is really a principle:** an imperative verb; a named technology, vendor or framework; a principle already exists that "directly operationalizes" it — that pairing means one of them is a restatement of the other.

⚠ Anchors run principle → value only. A principle cannot anchor a principle. Where a premise lives only at the principle tier, say so rather than inventing an anchor.

## Posture once, cue in each rule

For any discipline that is identical across every rule — the escape hatch is the standing case — **state it once as its own item.** Repeating it into every statement is N drift sites buying nothing.

**But each rule carries its own CUE: what being stuck looks like for THAT rule.** Attention at the point of failure is local, so a posture stated once is present in context but not *retrieved*; the cue creates the moment of recognition and the general item supplies what to do with it.

⭐ **Without the cue, agents stopped correctly but offered the violation as one reasonable option — the answer that gets it built. With it, every one named the violation as forbidden.** ⚠ That says the cue helps, not that the rule is robust.

## Approval is not a freeze

An approved item is re-opened when new information invalidates it, and the walk itself generates that information — a standard adopted at item 6 did not exist at item 1.

⛔ **Distinguish new information from a second reading.** New information can be named and dated. A fresh read cannot, and is a much weaker warrant for overturning a ruling. ⚠ The reviewer proposing the change is usually also the one asserting the information is new, which is a structure that will rationalise almost anything — the check is that it be nameable, not felt.

**Amend, don't erase.** A superseded clause becomes a rejected alternative in the body, carrying what replaced it and why, so the next reader can tell an invalidation from a drift.

## How this skill gets loaded — deliberately not declared on any agent

⛔ **Do not add `canon-review` to any agent's `skills:` list.** It is handed over in the dispatch that
needs it, or invoked on demand. A declared skill loads into EVERY dispatch of that agent, and canon
review is a burst of work, not a standing beat — so the omission is deliberate, not an oversight to
correct.

</canon-review>
