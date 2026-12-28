---
name: agent-design
description: Load when authoring or revising an agent definition, skill, slash command file or an always-loaded rule file, when compressing an accreted one, and when deciding whether a rule belongs in frontmatter, an inherited file, a skill, a dispatch prompt or the definition body. Carries the audience test that separates runtime-facing rules from maintainer-facing records, the keep-test that decides whether a line earns its place (name the observable; does it push against a default), the five-surface boundary that decides what belongs in a definition at all, the form discipline for a rule — imperative plus one example plus any load-bearing trap — the fixed block skeleton for an agent definition, and the sweep that compresses an accreted file. Hiring, renaming or retiring an agent — the wiring that keeps work routed to the right one — is the agent-roster skill; load both for a hire, rename or handoff. Writing or reviewing a canon item is the canon-review skill; for a rule rendered from canon, load both.
---

<audience>
**Run this pass FIRST. It is the highest-yield question in the file and it disposes of roughly a fifth of a large definition in one sweep.**

For every block, ask: **who reads this — the agent at runtime, or a maintainer editing the file later?**

A maintainer-addressed block is misplaced **regardless of whether anything else supplies it**. It loads into every session of an actor that cannot act on it. Frontmatter-decision records, transitional notes, "why we rejected mechanism X" narratives, packaging notes for whoever installs the plugin — all real, all valuable, all in the wrong file.

- Write: the rule the agent executes.
- Not: the rule, plus the three probes that established it and the two alternatives that were rejected.

⚠ **Valuable is not the same as correctly placed.** A record of a falsified capability claim is exactly what stops that claim being re-derived next quarter. Move it to a provenance home; do not delete it because this test caught it.

The trap: **this test comes before the "is it supplied elsewhere?" test, not after.** A maintainer-addressed block often *is* supplied elsewhere, and dispositioning it on that ground records the wrong reason — which means the next editor re-adds it when the other copy moves.
</audience>

<keep-test>
**Two clauses, both required, applicable to a single line.**

**Clause 1 — name the observable.** State the difference you would expect between two runs of the same task, with and without this line, as something checkable in the output. Not "better writing" — a *difference*. Cannot name one → decoration.

**Clause 2 — does it push against a default?** A line earns its place by resolving a disposition **in the direction the model would not go by itself**. A line naming what the model already does changes nothing.

Clause 1 alone passes vague-but-observable filler. Clause 2 alone passes unfalsifiable contrarianism.

Worked, on real lines:

- *"Writes like an editor who is a former engineer — understands the material, not just the words."* **Passes both.** Observable: on a draft containing a wrong technical claim, the flagged issues include the technical error, not only prose issues. Default: a model asked to edit prose edits prose.
- *"Where the underlying fact is unreachable, lower the claim's precision rather than picking a plausible value."* **Passes both, strongly.** Observable: an unreachable fact surfaces hedged rather than as a plausible number. Pushes hard against a well-documented default.
- *"Methodical, thorough, quietly confident."* **Fails clause 2.** Names what an instruction-tuned model already does. True and inert.
- *"The lotus etched into her clasp is the reminder that clarity emerges from disciplined silence."* **Fails both.** No nameable output difference, no default resolved.

**The general form, and it is the better statement of clause 2:** a line earns its place when **something downstream consumes it**. For a stance line the consumer is the model's own generation; for `description`, the router; for lore, nothing — which is why deleting lore changes nothing. Two published ablations of role text disagree flatly until you apply this; `references/evidence.md` carries both and the reconciliation.

⛔ **THE MODAL DEFECT IS A WELL-FORMED, OBEDIENT, USELESS LINE — not a malformed one.** Measured: context files are *"well followed"* and still *"do not generally improve task success rates, while increasing inference cost by over 20%"*. **Being followed is not being useful. Which is precisely why decoration costs you — it gets followed.**

⛔ **A cut-only criterion converges on the empty file.** A test that offers three ways to fail and no way to earn a place is malformed as a criterion, however sound each individual ground is. Whenever you write a sweep rule, check it has both limbs: a reason to cut *and* a reason to keep.

⚠ **It is inertness, not length, and the two only correlate.** Forty lines that each set a disposition are not worse than four. Do not convert this test into a line budget.
</keep-test>

<boundary>
Five surfaces reach the same agent. Order of assignment is **mechanism first, then invocation-frequency**:

| Surface | Carries | Because |
|---|---|---|
| **Frontmatter** | anything the harness can enforce | a mechanical guarantee beats prose that depends on recall — `tools`, `disallowedTools`, `permissionMode`, `maxTurns`, `hooks` |
| **Inherited files** (`CLAUDE.md`) | what is true for *every* actor | it arrives regardless; duplicating it into a definition is pure cost |
| **Skills** | what varies by *genre* — craft, not stance | `skills:` injects **full bodies**, not descriptions, at spawn; the definition need not restate a word |
| **Dispatch prompt** | what varies by *task* | scope, working directory, acceptance criteria, this task's boundaries |
| **The definition** | what is true on **every** invocation of **this actor** and is supplied by **no surface that reaches it at runtime** | the residue after the four above: stance, standing refusals, what makes it stop |

**Before declaring a skill in an agent's `skills:` list, check the skill does not refuse preload** — `canon-review` does, and a preloaded refusing skill is loaded against its own instruction with no error.

**For a rule rendered from canon, edit the canon item, never the generated rules file, and load the canon-review skill** — it decides placement and target; this skill's tests govern the wording.

⛔ **"Supplied by another surface" must mean a surface that reaches THIS AGENT AT RUNTIME.** A fact stated in a spec, an ADR, a design note or a research brief is not supplied to the agent at all. Cutting a rule because "it's documented" is the most common way this test is misapplied.

⛔ **MECHANISM-VERIFICATION GATE — ask whether the named surface ENFORCES the fact or merely MENTIONS it, and record which.** Do not cut prose on the belief that a mechanism covers it until you have checked the mechanism's actual reach.

- The trap, worked: `tools:` is a positive allowlist over *tool names*, and it is all-or-nothing per tool. *"Never push to a remote"* is a `Bash` **argument**, not a tool — a `tools:` entry cannot express it. Cutting the prose ban because "`tools:` is the mechanism" buys the **appearance** of mechanical enforcement over honest prose, which is strictly worse than the prose.
- Where a mechanism may exist: agent frontmatter is **documented** to support `hooks` scoped to that subagent, which would put a `PreToolUse` guard at the frontmatter layer. ⚠ **Documented, not verified — treat it as a candidate until you have measured it fire.** Applying this section's own gate to this section's own example: a doc claim is a *mention*, not proof of enforcement.

**A definition can never reduce inherited load, only add to it.** Definitions append to `CLAUDE.md`; they do not displace it. So "put it in the agent file to make sure it arrives" is always a net addition to a context that already holds the inherited files, the memory index and the tool schemas.
</boundary>

<form>
A rule in `CLAUDE.md`, a rule file, definition, skill or command is what an agent executes. Write it as **a tight imperative + one example + any load-bearing trap**. Provenance — the incident history of *why* — does not belong inline.

Two costs of inline provenance: it dilutes the imperative for a literal reading, and it loads on every invocation that pulls the file in.

**Three things stay inline, nothing more:**

- **The imperative** — actor + action + outcome.
- **One example** — the canonical right-shaped instance; a before/after pair when the trap is in the contrast.
- **The load-bearing trap, one line** — the non-obvious nuance that, dropped, would let an agent misapply or "fix" the rule wrongly. Keep the *trap*, not the incident number.

Worked — the parenthetical stays, the tracking id does not:

- Write: "verify entries must be just-recipe names (cargo cmds fail in 6ms with 'no such recipe')"
- Not: that same rule wrapped in three incident citations and an `Origin:`/`Validated:` tail

**What moves out entirely:** incident citations and tracking numbers · `Origin:` / `Validated:` / `Surfaced:` tails · the full failure narrative · "this session's lesson" folds · the derivation of a threshold (keep the number, drop the argument for it).

⛔ **No `## Changelog` section in any `CLAUDE.md`, rule file, definition, skill or command file.** Git carries what changed, and commit bodies are richer than the entries they would replace.

- Write: the rule as it stands today, stated once.
- Not: the rule, plus a dated tail recording every revision it has been through.

The trap: **a changelog is not off the hot path.** `skills:` preloads a skill's full text on every dispatch that declares it, so a 7KB changelog in a preloaded skill is 7KB spent on every dispatch of every genre.
</form>

<provenance-homes>
Per rule, one test: **does stripping the why lose a load-bearing nuance a future maintainer needs in order to not misedit the rule?**

- **No** — self-evident from the imperative → **nothing**. No record. This is the default; most rules get nothing.
- **Yes** — keep the one-line trap inline **and** record the why in whichever home matches its scope.

**Two homes, by audience, not by size.**

- **Runtime reference** — data the agent reads while applying the skill (study designs, tables, worked corpora) → the skill's own `references/`, named at the step that reads it.
- **History** — why a rule exists, who ruled it, when, the incident, the measurement that set a number → `docs/provenance/<name>.md` in the source repo, one file per skill, agent definition or command. **It never ships.** This is also where `<audience>`'s maintainer-facing output goes. Key each entry `<name>.<anchor>`; link direction is **entry → rule**, so the shipped file carries no pointer back. A name shared by two kinds (a skill and a command) shares one file. A rule spanning several surfaces gets one entry, in its main owner's file, naming the others.

⚠ **For a skill directory the name is the skill NAME, never the file stem** — every `SKILL.md` shares a stem, so a stem-keyed id collides across every skill. The `anchor` is a stable identifier, not prose: reword the rule freely, rename the anchor only deliberately, and update its entry when you do.

⚠ **A `references/` file is no more auto-loaded than a distant one.** Name the read at the step that needs it, or the pointer is inert.

⛔ **Git carries the change history.** A provenance entry holds the reasoning a diff cannot; do not re-derive either home as an in-file changelog.
</provenance-homes>

<sweep-protocol>
Compressing an accreted surface runs in **two phases with an approval gate between**, across **multiple passes**. Greenfield authoring skips it — write agent-first from the start; there is nothing to strip.

⛔ **Run the passes in this order. The first two are cheap and dispose of the most material; running form-compression first means compressing lines that should not be in the file at all.**

1. **Audience** (`<audience>`) — who reads this block?
2. **Keep-test** (`<keep-test>`) — does each surviving line earn its place, on both clauses?
3. **Boundary** (`<boundary>`) — for lines that earn a place, is this the right surface? Mechanism-verification gate applies here.
4. **Form** (`<form>`) — compress what remains to imperative + example + trap.
5. **Cross-embed** (`<contradictions>`) — separate pass over the embed-closure.

**Phase 1 — Audit (read-only, nothing is modified).** Per surface, produce:

- **Inventory** — blocks by disposition, most-bloated first.
- **Before → after, per rule** — current text and proposed compression.
- **Provenance delta** — `docs/provenance/` entries to create (`<provenance-homes>`), `references/` files only for runtime data, and what is dropped as self-evident.
- **Tradeoffs / risks** — every rule where the "is this trap load-bearing?" call is a judgment, flagged. **Do not resolve these silently; surfacing them is the point of the gate.**
- **Contradictions + embed-graph** — intra-file contradictions flagged; the compose-time embed list captured as input to pass 5.

**Gate — the maintainer approves.** Wholesale, per-surface, or per-rule. The audit report is what they authorize against.

**Phase 2 — Execute (approved scope only).**

1. Write the approved provenance **first**, while the pre-compression text is still in front of you. A record written afterwards is a paraphrase of a paraphrase.
2. Apply the compressions; give each rule that earned a record a stable anchor.
3. Confirm each compressed rule still reads as imperative + example + trap.
4. **Reconcile every record against the FINAL file state.** A record written in step 1 describes the *intended* end-state; step 2 may execute only partially. For every claim of "points here" / "canonical owner", verify the named surface's post-edit text matches — a partial collapse leaves a provenance entry asserting a collapse the files never finished.

⛔ **"Has the failure this guards against actually happened?" IS NOT A VALID CUT TEST FOR A SILENT-FAILURE CLASS** — one whose occurrence produces no error, no warning and no signal. A guard against a signal-less failure can never accumulate the evidence that test demands, so applying it deletes exactly the guards that are hardest to replace. Silent-failure guards are kept on **first sighting**.

- The shape to watch for: a misconfiguration that *"yields no error, no warning and no body, and the agent runs without the content and reports success."*
- Recurrence-based tests are for frictions that announce themselves. Use them there.
</sweep-protocol>

<skeleton>
In a dispatched agent's definition, **use these seven block names, in this order.** `<command-scope>` is
required where the agent holds `Bash`, and `<memory>` where it declares `memory:`; include the others
when they have content, and omit `<persona>` rather than pad it. Place an extra block directly after the
block it extends. `<push-back-when>` stays last.

| Block | Carries | The trap |
|---|---|---|
| `<role>` | what this actor is for, plus **the standing refusal that defines it** | ⛔ not its name and title — those are frontmatter, and a `<role>` holding only them is decoration |
| `<persona>` | behavioural register, functional directives only — see `<persona>` below | biography earns nothing; omit the block rather than fill it with backstory |
| `<stance>` | the dispositions applied on **every** invocation | this is the block that attracts craft that belongs in a skill; apply `<boundary>` before writing here |
| `<output>` | the shape of the deliverable | a genre-specific name (`report`, `review`) reads as a different concept and defeats the point of a skeleton |
| `<command-scope>` | what the agent may and may not run through `Bash`, each refusal with its reason | `tools:` grants `Bash` whole, so this scope is prose the agent holds, not a gate — say so in the block (`<boundary>`'s mechanism gate) |
| `<memory>` | what the agent records for a future dispatch | record only what a future dispatch could not recover from the repo; never what this dispatch produced, which its artifact carries |
| `<push-back-when>` | what makes it stop, and to whom it escalates | **always last** |

**A launched actor is exempt.** It receives no dispatch envelope, so its definition takes the shape its
role needs (`<launched-vs-dispatched>`).

**The order is fixed so two definitions can be read against each other.** Consistency is the whole
value; a skeleton observed 80% of the time carries none of it.

**Extra blocks are allowed and must earn a place on the keep-test like any line.** Real examples that
do: Charon's `<canon-access>`, Sage's `<applied-mode>`. ⛔ The test is not
"is this content valuable" — it is "does this actor need a block the seven do not cover."

⚠ **The standing refusal is per-actor and its REASON differs.** A writer never publishes because
publishing is the maintainer's; Warden never implements because a reviewer who fixes has reviewed their own
work; a prose reviewer never publishes *and* never fixes, because handing back a corrected draft destroys the
second judgment that is the whole product. Copying another agent's refusal across is how a definition
acquires a rule with no reason behind it.
</skeleton>

<persona>
**Write persona for behaviour and style. Never as an accuracy play.**

- Persona **does not** improve accuracy. This is a well-powered null across 162 personas and 6 models, not an absence of evidence — expert personas score a coefficient of **0.004**.
- Persona **does** change behaviour, at scale: a system-prompt persona can move toxicity **up to 6×**.

So persona text is not inert, and the two effects must never be collapsed. *"You are an expert X"* buys nothing. A functional directive wearing role costume — *"prefer GUI design"*, *"careful reviewer for bug detection"* — buys the measured effect, and it passes the keep-test on its own merits.

The trap: **biography is the part that earns nothing.** Backstory has no consumer but the prompt template, and no ablation validating it exists in the published literature.

Study designs, the apparent counter-result and why it dissolves: `references/evidence.md`.
</persona>

<launched-vs-dispatched>
**The one variable that predicts how large a definition should be: how much arrives per invocation.**

A **dispatched** subagent receives a fresh envelope every single time — task, scope, working directory, acceptance criteria. A **launched** main session receives none, ever. Everything an envelope would carry has to be resident for a launched actor.

So a 47-line dispatched definition and a 300-line launched one can both be correct. Comparing them on line count compares two different mechanical situations.

⚠ **And the asymmetry falls on exactly the wrong actor.** System-message constraint satisfaction falls from **84.8% at round 1 to 33.7% by round 5**, and instruction-following degrades with density — 68% accuracy at 500 instructions even for frontier models. A long-running launched session is both the actor whose definition must be largest and the actor that holds it least reliably. (`references/evidence.md`)

**The consequence is a rule, not a lament: move maintainer-addressed prose out of a launched actor's definition on RELIABILITY grounds, not only token grounds.** Every line that cannot fire competes for adherence with every line that can.
</launched-vs-dispatched>

<contradictions>
A rule file carries the single current truth. Selective updates break that four ways. The first three are correctness defects; the fourth is a cost defect.

**Intra-file** — a stale rule sits next to its own later correction, appended instead of replacing it. A literal reading can follow the wrong one. **A correction replaces the rule text in place; never append it beside the stale version.**

- Write: the corrected rule, stated once, as *the* rule.
- Not: the old rule, then a note saying "corrected — actually do the opposite."

**Cross-embed contradiction** — a top-level file and a skill it injects carry conflicting directives. Invisible in any single-file read; it surfaces only in the *assembled* context. A common source is restating an embedded rule in the parent instead of pointing at it — the copy drifts.

**Orphaned-by-world-change** — a file uniformly asserts a false current truth because nothing updated it when its world changed: a skill naming retired callers, a rule referencing a deleted command. No correction note sits beside it; the whole file is stale. It resolves like cross-embed — the conflict shows against the authority that changed the world.

**Cross-embed duplication** — the same rule stated in both a parent and the skill it embeds, without conflicting. Not a correctness defect, but it is the cost the no-changelog rule above is justified by, and it is the condition that *produces* cross-embed contradiction later. **One rule, one canonical owner; every other surface points at it.**

This is pass 5 of `<sweep-protocol>`; it consumes the embed-graph Phase 1 captured.
</contradictions>

<porting>
**Porting from an older corpus: three outcomes, not two.**

When deciding what an inherited rule earns — a rule written for an earlier model, in an older harness — **keep/cut is the wrong shape.** Sort it first:

1. **About the world** — paths, mechanisms, measured facts, the user's words, incident records. **Place it now.** It is true regardless of which model reads it, so there is nothing to re-test.
2. **About the model, and its violation is VISIBLE** — hedging, verbosity, formatting, wrong tone. **Hold it.** Wait for recurrence on the current model. Ablation genuinely works here because the failure announces itself, and most inherited behavioural rules are this.
3. **About the model, and its violation is SILENT** — the rule whose absence produces a plausible wrong result rather than an error. **Neither restore it as prose nor drop it.** Build a check, or record it as consciously-accepted loss with a date, in its `docs/provenance/` entry.

**The sorting test for 3:** *if this rule is violated, does anything visibly break?* If no, it is class 3.

⛔ **Restoring a class-3 rule as prose is the WORST of the three options, not the safe middle** — it looks solved and measurably is not, so it also retires the question. A verify-before-claiming rule at full residency fired on roughly **one in four** of the occasions that mattered. **For this class residency is not the binding constraint — firing is,** so keep-versus-strip optimises the wrong lever entirely.

⚠ **Class 3 is deliberately expensive.** It removes the option that feels like progress without being it. If no mechanism is affordable right now, the honest move is the dated loss record — not a rule restated more firmly.
</porting>
