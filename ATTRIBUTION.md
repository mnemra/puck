# Attribution

Upstream material adapted into this repository is credited here. Where a skill ships a
`references/NOTICE.md`, that file holds the detail. If you find an attribution gap, open an issue and it will
be added.

## What was checked

On 2026-12-24 the shipped agents, skills, commands, rules and canon values were read for text adapted from
elsewhere, and passages that looked adapted were compared with their likely sources where those could be
found. The remaining canon text, the hooks, the scripts, the container files, the Rust source, the
documentation, the tests and the top-level files were only searched for signs of outside origin, such as
URLs, copyright lines and phrases like "ported from", so unmarked copying there would not have been found.

## `security`: security review checklist

Detail: [`plugin-public/skills/security/references/NOTICE.md`](plugin-public/skills/security/references/NOTICE.md).
Both sources are adapted and modified, not reproduced.

- **CoSAI CodeGuard** (an OASIS open project). Source: https://github.com/cosai-oasis/project-codeguard .
  Licence: CC-BY-4.0, https://creativecommons.org/licenses/by/4.0/
- **OWASP Top 10:2025**, by the OWASP Top 10 Team. Source: https://top10.owasp.org/ and
  https://github.com/OWASP/Top10 . Licence: CC-BY-SA-4.0, https://creativecommons.org/licenses/by-sa/4.0/ ;
  the licence notice for the directory is `plugin-public/skills/security/LICENSE-CC-BY-SA-4.0.txt`.

The secure-design checklist is built on the principles in Saltzer & Schroeder, *The Protection of
Information in Computer Systems* (1975).

## `security-ai-llm`: AI, LLM and MCP security review lens

Detail: [`plugin-public/skills/security-ai-llm/references/NOTICE.md`](plugin-public/skills/security-ai-llm/references/NOTICE.md).
All sources are adapted and modified, not reproduced.

- **OWASP Top 10 for LLM Applications 2026** (OWASP GenAI Security Project), CC-BY-SA-4.0.
  https://genai.owasp.org/resource/owasp-genai-llm-top-10-2026/
- **OWASP Top 10 for Agentic Applications 2026** (OWASP GenAI Security Project), CC-BY-SA-4.0.
  https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/
- **OWASP Agentic Skills Top 10**, CC-BY-SA-4.0.
  https://github.com/OWASP/www-project-agentic-skills-top-10
- **Model Context Protocol specification and documentation**, Copyright (c) 2024-2025 Model Context
  Protocol a Series of LF Projects, LLC. The specification is Apache-2.0, the Security Best Practices page
  is CC-BY-4.0, and earlier contributions to either that have not been relicensed remain MIT.
  https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/LICENSE
- **MITRE ATLAS** (https://atlas.mitre.org/): technique IDs as tags only; no text used.

The licence notices and the Apache-2.0 and MIT texts are in `plugin-public/skills/security-ai-llm/`.
CC-BY-SA-4.0 and CC-BY-4.0 are linked from there, not copied.

## `review-core` and `rust-review`: silent-failure, comment-accuracy and type-design checks

Adapted from the `silent-failure-hunter`, `comment-analyzer` and `type-design-analyzer` agents in
Anthropic's `pr-review-toolkit` plugin, and modified.

- Source: https://github.com/anthropics/claude-plugins-official (`plugins/pr-review-toolkit/agents/`)
- Licence: Apache-2.0; the text is [`plugin-public/LICENSE-Apache-2.0.txt`](plugin-public/LICENSE-Apache-2.0.txt).
- Lands in: the `review-core` and `rust-review` skills, each with its own `references/NOTICE.md`.

## `Cerberus`, `Warden` and `Charon`: confidence scoring

Adapted from the "Issue Confidence Scoring" section of the `code-reviewer` agent in the same
`pr-review-toolkit` plugin.

- Source: https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/agents/code-reviewer.md
- Licence: Apache-2.0; the text is [`plugin-public/LICENSE-Apache-2.0.txt`](plugin-public/LICENSE-Apache-2.0.txt).
- `plugin-public/agents/Cerberus.md` and `plugin-public/agents/Warden.md` adapt the confidence bands and the
  report threshold of 80, and are modified.
- `plugin-public/agents/Charon.md` uses the same 0-100 scale and threshold of 80 with its own bands.

## `agent-verify`: verification before completion

`plugin-public/skills/agent-verify/SKILL.md` adapts the `verification-before-completion` skill from
claude-devkit, which states that its file is adapted from the superpowers plugin. Both copyright and
permission notices are in
[`plugin-public/skills/agent-verify/references/NOTICE.md`](plugin-public/skills/agent-verify/references/NOTICE.md).

- **claude-devkit**, MIT, Copyright (c) 2026 Ian Murphy.
  https://github.com/backspace-shmackspace/claude-devkit
- **superpowers**, MIT, Copyright (c) 2025 Jesse Vincent. https://github.com/obra/superpowers

## `dev-loop`, `Forge` and `Rune`: editing discipline

The `<editing-discipline>` block of `plugin-public/skills/dev-loop/SKILL.md`, and the line about tracing the
diff in `plugin-public/agents/Forge.md` and `plugin-public/agents/Rune.md`, are adapted from the
`CLAUDE.md` of multica-ai/andrej-karpathy-skills, which its author says is derived from Andrej Karpathy's
observations.

- Source: https://github.com/multica-ai/andrej-karpathy-skills
- Licence: MIT, as stated in its README. The repository has no LICENSE file and states no copyright line.

## `design-quality`: design reference corpus

`plugin-public/skills/design-quality/` adapts material from two upstreams, both Apache-2.0, modified for
puck. Detail:
[`plugin-public/skills/design-quality/references/NOTICE.md`](plugin-public/skills/design-quality/references/NOTICE.md);
the licence text is `plugin-public/skills/design-quality/LICENSE-Apache-2.0.txt`.

- **Impeccable**, Copyright 2025 Paul Bakaus. https://github.com/pbakaus/impeccable
- **Anthropic's `frontend-design` skill**, which Impeccable builds on.
  https://github.com/anthropics/skills/tree/main/skills/frontend-design . The copyright line
  "2025 Anthropic, PBC" is as Impeccable's NOTICE gave it; the upstream skill states none.

## Clippy lint set

- The Clippy lint set in [`Cargo.toml`](Cargo.toml) follows Evan Schwartz's "Your Clippy Config Should Be Stricter": https://emschwartz.me/your-clippy-config-should-be-stricter/

## Other credits

These are courtesy credits rather than adapted material.

- The `research` skill's fan-out: structure informed by Anthropic's `deep-research` skill.
- "Duplication is cheaper than the wrong abstraction", in the architecture values: Sandi Metz.
- The `no-ai-tells` skill points to Wikipedia's "Signs of AI writing" and cites Kobak et al. on excess
  vocabulary.
- The lettering in the icon (`plugin-public/assets/`) and in the social preview image (`docs/assets/`)
  is drawn from Cinzel (SIL Open Font License 1.1, Copyright 2020 The Cinzel Project Authors,
  https://github.com/NDISCOVER/Cinzel); the font itself is not included.

## Dependencies

Dependencies are resolved in [`Cargo.lock`](Cargo.lock) and keep their own licences.
[`deny.toml`](deny.toml) lists the licences allowed, checked by `cargo deny check`.

## Licence summary

This repository is MIT licensed, Copyright (c) 2026 Peter Manahan (see [LICENSE](LICENSE)), except the
adapted material below, which keeps its own licence.

| Part | Licence of the adapted material |
|---|---|
| `plugin-public/skills/security/` | CC-BY-SA-4.0 (OWASP), CC-BY-4.0 (CodeGuard) |
| `plugin-public/skills/security-ai-llm/` | CC-BY-SA-4.0, Apache-2.0, CC-BY-4.0, and MIT from its upstream |
| `plugin-public/skills/design-quality/` | Apache-2.0 |
| Named blocks of the `review-core` and `rust-review` skills | Apache-2.0 |
| Confidence scoring in `plugin-public/agents/Cerberus.md` and `plugin-public/agents/Warden.md` | Apache-2.0 |

The MIT material adapted from others, in `agent-verify`, `dev-loop`, `Forge` and `Rune`, is credited in its
own section above.

The post the Clippy lint set follows states no licence.
