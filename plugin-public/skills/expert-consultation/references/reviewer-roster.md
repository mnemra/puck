# expert-consultation — reviewer roster, with model by lens

Read when choosing a reviewer (consultation-during step 1, terminal-review step 1) and again at every review dispatch (terminal-review step 2, stopping-rule step 2), for that lens's model.

## Reviewers by lens

| Reviewer | Lens | When to invoke |
|----------|------|----------------|
| **Cerberus** | Ambiguity in logic, scope gaps, missing requirements, contradiction between sections | Always, at every stage. Default reviewer. |
| **Glitch** | Testability of acceptance criteria, observability of behaviors, test scenario coverage | Always at Spec. Earlier by Mode A, when a criterion or decision turns on testability. |
| **Prose editor** (user-level, where installed) | Clarity of language, unambiguous phrasing, terms defined, handoff readability | When a doc goes to readers outside the team. Not on a routine agent-read artifact. |
| **Sage** | Domain research, established patterns, prior art, framework precedents | Consultation-during when an unknown surfaces. Terminal review when the doc makes a domain claim that needs sourcing. |
| **Pixel** | UX implications, user-facing behavior, interaction model, accessibility | When the feature has a frontend or any user-facing surface. |
| **Forge / Rune** | Feasibility, integration constraints, architectural sniff test, implementation cost | When Intake or Frame surfaces a "can we even do this?" question. Forge for backend-shaped, Rune for frontend-shaped. |
| **Bolt** | Deployment, build pipeline, infrastructure, operational concerns | Once on any surface that runs: a whole-Frame review, otherwise the whole spec at its first round, never every round. Focused consults do not count. Before first real use, walks the runbook. |
| **Warden (security mode)** | Threat surface, auth/authz, PII, network exposure, multi-tenancy | When an Intake or Frame doc touches the trigger surfaces (auth / PII / network / multi-tenancy). **Stage-aware lens, loaded with the Skill tool at dispatch:** the `security-implications-checklist` skill for a discovery-stage (Intake) read, the `threat-modeling` skill for an architecture-stage (Frame) read, the `security` skill for code-stage review. Warden is the security home. |

## Model by lens

Every review dispatch passes the Agent tool's `model` parameter from this table — on the call, not in the prompt text. `model` takes the alias only (`opus`, `sonnet`). This table sets no effort: a reviewer runs at the `effort:` in its definition, or at the harness's default where it has none.

| Lens | Reviewer | Author's model | Model |
|------|----------|----------------|-------|
| Security, code stage | Warden, `security` skill | Sonnet (Forge) | Opus |
| Security, code stage | Warden, `security` skill | Opus | Sonnet |
| Security, spec stage | Warden, `security-implications-checklist` or `threat-modeling` skill | Opus (DaVinci) | Sonnet |
| Security, spec stage | Warden, `security-implications-checklist` or `threat-modeling` skill | Sonnet | Opus |
| Code quality, diff | Cerberus | Sonnet (Forge) | Opus |
| Code quality, spec or doc | Cerberus | Opus (DaVinci) | Sonnet |
| Code quality, spec or doc | Cerberus | not Opus | Opus |
| Testability of a spec | Glitch (the implementer's unit tests are reviewed by Cerberus, under code quality, diff) | Opus (DaVinci) | Sonnet |
| Testability of a spec | Glitch (the implementer's unit tests are reviewed by Cerberus, under code quality, diff) | not Opus | Opus |
| Operational | Bolt | Sonnet (Forge) | Opus |
| Canon conformance | Charon (the `brief` skill's canon-conformance check) | not Opus | Opus |
| Canon conformance | Charon (the `brief` skill's canon-conformance check) | Opus | Sonnet |
| Prose | Prose editor (user-level, where installed) | Opus | Sonnet |
| Prose | Prose editor (user-level, where installed) | not Opus | Opus |

- **The `puck hook review-model-guard` hook denies a reviewer dispatch with no `model` and an unacknowledged Fable; it proves a model was passed, never that it is the right one.**
- **The model may not be the author's.** Check the artifact's actual author, not the column, and pick the row whose model is not the author's.
- **Fable is not used for any routine round.** Its one exception: a single final confirming security review of a completed (final-draft) spec that touches a security trigger surface (auth, PII, network, multi-tenancy, a trust boundary or a control such as a gate, hook or allowlist). Cheaper non-author models iterate until a round is clean; Fable then runs once; a cheaper round checks its fixes. No second Fable round without the user's OK. Puck names the Fable round to the user when dispatching it. Code-stage security review follows the same rule: off Fable by default.
- **Alternate the model each re-review round only where two non-author, non-Fable models exist.** Otherwise the rounds stay on one model (Opus-authored docs: Sonnet only; Sonnet-authored code: Opus only).
- **Haiku is not used for review.**

A reviewer on its author's model shares the author's blind spots, so same-model rounds find one defect class a variant at a time. The table is a judgement, not a measurement. Roster rows it does not name (Sage, Pixel, Forge / Rune) carry no model override.
