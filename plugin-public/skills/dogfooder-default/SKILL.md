---
name: dogfooder-default
description: Load before taking a choice the spec AND the plan left unpinned, met while implementing or authoring tests, on a REVISITABLE surface — a wire shape, record-to-transport mapping, API ergonomic, default value or observation surface. Decide rather than escalate — production quality rules options out, and known usage only breaks the tie among the options that meet it; pick the simple idiomatic shape, record a revisit trigger with what fires it, and write the rationale into the completion report. Scope-guarded OFF lock-in surfaces (schema, migrations, security controls, the public API contract, anything expensive to undo) and OFF product-behaviour choices with no in-task acceptance oracle — both are an escalation or a question put to whoever dispatched you, never a guess. A deliverable whose output is decisions is the decide-and-lock skill, not this one.
---

<when-this-fires>
A choice the spec AND the plan did **not** pin — a wire shape, a record→transport mapping, an API ergonomic, a default value, an observation surface — on a **revisitable** surface: cheap to change before a real external consumer exists. A pinned choice follows the spec or plan; this rule governs only the unpinned residual.

This is a choice met while implementing or authoring tests. A deliverable whose output *is* decisions — an architecture amendment, gap-closing on a locked spec — is the `decide-and-lock` skill's ground.
</when-this-fires>

<the-rule>
On the unpinned residual, make the call; do not escalate it as a blocker.

- **The bar is production quality.** Rule out every option that would not meet it. Knowing who uses the software today never lowers that bar.
- **Among the options that meet it, known usage breaks the tie** — how the software is actually used now, not every hypothetical future consumer.
- **Pick the simple, idiomatic shape** — platform-native, language-native, least surprising. No gold-plating for consumers who do not exist yet.
- **Record a revisit trigger with what fires it** — a check, a test that goes red when the assumption breaks, or a task wired as a blocking dependency of the work that would break it. ⛔ A free-standing task, or "revisit when a real external consumer appears", is detected by nothing: label that item **parked** and name the human cadence that resurfaces it.
- **Write the rationale into the completion report:** *spec-silent; chose X — meets the bar, and known usage Y broke the tie; revisit when Z, fired by W.*

Example: the spec pins a paged record and its keyset semantics, but not how the record maps onto the transport's result. Map it to the transport-native structured result — the one shape a black-box page-walk test can observe — and record why, with the revisit trigger as a task wired as a blocking dependency of the public-API work. The usual miss is the unrecorded rationale, not the choice.
</the-rule>

<scope-guard>
**Never on a lock-in surface** — schema and migrations; security controls (auth, crypto, secrets, tenancy, input validation); the public or stable API contract; anything a consumer, written data or an external contract already depends on. There the bar is correctness for the long run, and this rule does not apply. Unsure whether a surface is lock-in → if the choice can be undone without touching a consumer, written data or a protection, it is not: decide.

**Never on a product-behaviour choice** — which items are kept, rejected or surfaced; what the system decides *for* the user — even in revisitable code. Sort every unpinned choice on two axes first:

1. **Ergonomic** (wire shape, default value, observation surface) or **product behaviour**?
2. Is there an acceptance oracle **in this task** that would catch a wrong guess — a golden set graded here, a black-box test asserting the outcome?

Product behaviour with no in-task oracle → **stop and put the question to whoever dispatched you** before writing the red test; never guess. ⚠ The implementer writes both the red tests and the code, so a wrong guess goes into both and they agree; the assertion review checks the tests against the spec, not the product intent the spec left open, so the guess surfaces only when someone reads real output.

**Infeasible as written** — the choice needs data the data model does not carry → park it: label it parked and name the cadence that resurfaces it, since a tracked task alone fires nothing; neither a guess nor a question. Feasibility is the earlier gate.
</scope-guard>
