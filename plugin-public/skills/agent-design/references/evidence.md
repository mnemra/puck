# Evidence behind the rules in SKILL.md

Read this when a rule in `SKILL.md` is being **changed, relaxed, or argued against** — not to apply the
rules, which are self-contained. Every claim here is checkable one level down.

⚠ **Effect sizes that are themselves load-bearing stay inline in `SKILL.md`.** This file carries the study
designs, the conflicting results, and their reconciliation.

---

## Contents

- Persona: two effects that must never be collapsed
- Role text: two ablations, opposite results, one reconciliation
- Obedience without usefulness — the modal-defect claim
- Adherence decay — why a launched actor's definition is held least reliably
- What is NOT measured — do not read these absences as licence
- Framework survey — what prescribes a persona schema

## Persona: two effects that must never be collapsed

**Does not improve accuracy — a well-powered null.** Zheng et al., arXiv:2311.10054 (Findings of EMNLP
2024). 162 personas, 6 models across 4 families, 2,410 factual questions, mixed-effects regression against
a no-persona control: *"none of the personas lead to statistically better model performance."*
Domain-matched expert personas score a coefficient of **0.004**, and *"most role-searching strategies
perform similarly to randomly selecting a role."*

**Does change behaviour — large, system-prompt-scoped.** Deshpande et al., arXiv:2304.05335, >500,000
generations: assigning a persona to the system parameter can increase toxicity **up to 6×**. Replicated
mechanism (persona-as-linear-direction): arXiv:2507.21509, arXiv:2605.13329.

⚠ **The apparent counter-result dissolves on inspection.** Kong et al., arXiv:2308.07702 (NAACL 2024)
reports AQuA 53.5 → 63.8 from role prompting. It is a two-stage, two-round dialogue whose role-feedback
reply is sampled repeatedly with the best selected — chain-of-thought elicitation plus best-of-N, not a
system-prompt line. It does not contradict Zheng.

---

## Role text: two ablations, opposite results, one reconciliation

**ChatDev** (arXiv:2307.07924v5 §4.2) removed *"the roles assigned to all agents in their system
prompts"*; Executability fell **0.88 → 0.58**.

**IMACS** (arXiv:2607.25446v1) held the protocol fixed and varied only the role tag: near-null, variant
means within 0.04, inside single-run noise of 0.17 ± 0.05.

**The reconciliation, and it is the source of the keep-test's general form.** IMACS states it: *"Accountability
placement changes outcomes exactly when the protocol routes the deliverable through the accountable
agent."* Generalised — **a line earns its place when something downstream consumes it.**

⚠ **Bounds on what ChatDev supports:** single run, GPT-3.5, no variance reported, and what was removed were
**functional directives in role costume** — the paper's own examples are *"prefer GUI design"* and *"careful
reviewer for bug detection"*, not biography. **It does not validate backstory.**

---

## Obedience without usefulness — the modal-defect claim

Two independent methods converge:

- **Gloaguen et al., arXiv:2602.11988** on `AGENTS.md`-style context files: they *"do not generally improve
  task success rates, while increasing inference cost by over 20% on average"* — and yet *"instructions in
  the context files are well followed."*
- **MAST** puts "disobey role specification" at **1.5%** of multi-agent failures.

Definition text is operative. **Which is precisely why decoration costs you — it gets followed.**

---

## Adherence decay — why a launched actor's definition is held least reliably

- **SysBench**, arXiv:2408.10943: best-in-class system-message constraint satisfaction is **87.1%**
  (GPT-4o); session stability falls from **84.8% at round 1 to 33.7% by round 5**.
- **IFScale**, arXiv:2507.11538, 20 models: *"even the best frontier models only achieve 68% accuracy at
  the max density of 500 instructions."*

Both bite hardest on a long-running launched session — the actor whose definition must be largest because
nothing arrives per invocation to refresh it.

---

## What is NOT measured — do not read these absences as licence

No ablation was found of persona-prose **length** or **specificity**; no measurement that naming an agent
improves anything; no measurement that an occupational-metaphor persona beats a flat role label. No
ablation of CrewAI's role/goal/backstory triple, whose quality claim is uncited assertion (mechanism
verified in source as plain string interpolation; `goal` and `backstory` have no consumer but the prompt
template).

**Unmeasured means unmeasured in both directions.** It is not evidence the practices are useless, only
that nobody has checked.

⚠ **Search trap:** Argyle et al., arXiv:2209.06899 contains a real "backstory ablation" and will surface.
It is silicon-sampling of survey respondents, not agent performance.

**The cheapest high-value ablation still open:** `description` verifiably drives routing in four frameworks
including Claude Code, and nobody has measured whether a better-written one routes better. Two variants,
one agent, same dispatch population, measure mis-routes.

---

## Framework survey — what prescribes a persona schema

Only CrewAI makes a persona-*quality* claim, and it is uncited. Every other framework makes **functional**
claims and prescribes no persona schema: AutoGen's `description` feeds the speaker selector, OpenAI's
`handoff_description` becomes a routing tool description, LangGraph exposes a single free-form `prompt`
string, and Claude Code's `description` is the documented delegation trigger.

Anthropic documents **no** guidance on body length, structure, section layout, or persona — not guidance to
disagree with, none at all. Its agent-writing guidance is about *tools*: *"prompt-engineering tool
descriptions represents one of the most effective methods for improving tools"* and *"more tools don't
always lead to better outcomes."*

Licenses for tools named, none proposed for adoption: CrewAI MIT · AutoGen MIT/CC-BY-4.0 · LangGraph MIT ·
OpenAI Agents SDK MIT.
