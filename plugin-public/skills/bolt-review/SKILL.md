---
name: bolt-review
description: Load when reviewing a change whose blast radius is load-bearing — production surfaces, schema or config changes, dependency additions, runtime-behaviour changes. Operational-maintainability lens: what an operator can still do after this change ships. Reversibility and the rollback procedure, observability and trace spans preserved across a refactor, fault localization from logs and metrics alone, new runtime surface (config knobs, migrations, deploy targets, external calls, execution-gating enumerations), and blast-radius escape valves such as kill switches and dry-run paths. Composes with a stack-specific code review rather than duplicating it.
---

<bolt-review>

**On a Frame or spec, one pass.** Any surface that runs gets this lens once, at the Frame or the first spec round, not every round; a surface that does not run gets none. **Before first real use, walk the runbook** step by step, as the operator will, and report any step that does not hold.

<reversibility>

- Can this change be reverted with `git revert` alone, or does revert require a state migration (schema rollback, config rollback, secret rotation)? If the latter, the rollback procedure is documented in the spec's Operational Requirements.
- Is the change forward-compatible with the previous version's runtime? (Old binary reading new data, new binary reading old data.) If not, the migration order is documented.
- Are downstream consumers (other services, CLI tools, dashboards) affected? If yes, the change's compatibility window is named.

</reversibility>

<observability-preserved>

- Are log statements and structured fields preserved for the changed code paths? A refactor that loses observability is an operational regression even if functionally correct.
- Do new code paths emit metrics on the same dimensions as the code they replace? (Latency, error rate, throughput.)
- Are trace spans preserved across the change? A refactor that breaks distributed tracing is a debugging-future-incidents cost.
- If error types changed, do downstream alerts and dashboards still match the new error shapes?

</observability-preserved>

<fault-localization>

- If this fails in production, can the operator localize the fault to one module from logs and metrics alone? (No requirement to read code to identify the failing component.)
- Are health-check semantics preserved? A change that broadens what "healthy" means weakens the operational signal.
- Does the change introduce a new runtime dependency (DB, cache, external service) whose failure mode is not yet in the operator's runbook?

</fault-localization>

<runtime-surface>

- Does the change add a new env var, secret, or config knob? If yes, default value and validation are explicit; missing-config behavior is graceful (refuse to start with a clear error, not silently default). A toggle alone differs: absent reads off, and a value not an accepted spelling is the error.
- Does the change require a database migration? If yes, the migration is forward-only and works against both empty and populated databases.
- Does the change add a new binary, container image, or deploy target? If yes, the change's deploy procedure is documented.
- Does the change add a new external network call? If yes, retry/timeout/circuit-breaker behavior is explicit.
- Does the change introduce or extend a hand-maintained enumeration that gates execution (test-flag list, CI job matrix, suite registry)? If yes, the same change ships a reconciliation check (computed reality == declared list) that demonstrably fails on a seeded violation — an unlisted member is a silent false-green.

</runtime-surface>

<blast-radius-escape-valves>

- For a risky change to an always-on path: where the plan states a flip reaches users faster than a rollback, is a toggle present that lets the operator disable the new behavior without redeploy? A plan that never states the comparison gets no toggle; report the missing comparison. Any other standing kill switch is a product setting, whose spec names who sets it.
- For state-changing migrations: is there a dry-run path that surfaces the migration's impact before commit?
- For breaking changes: is the rollback procedure tested in a non-production environment before the change ships, not deferred to "we'll figure it out if it breaks"?

</blast-radius-escape-valves>

<escalation>

Routine findings — missing log fields, observability regressions, a flip-against-rollback comparison the plan never states — go in the report as routine; the implementer resolves them without per-finding escalation. You report them; you do not fix them.

Raise to your dispatcher as a blocker: blast radius beyond a single deploy unit, a missing rollback procedure, a broadened definition of "healthy", a new external dependency or secret.

</escalation>

</bolt-review>
