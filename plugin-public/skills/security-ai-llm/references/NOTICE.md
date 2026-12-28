# Notice — AI/LLM/MCP security review lens

This skill's checks are an in-house distillation from four upstreams, with a fifth cited for identifiers
only. It lands in `SKILL.md` and, in this directory, `mcp-authorization.md`, `memory-rag.md` and `coverage.md`.
**Material from the sources below has been adapted and modified:** it is condensed, reworded and reorganised into this skill's own surface-keyed blocks, and
extended with checks no upstream carries (listed under "Where the lens diverges from upstream"). No
upstream text is reproduced unmodified. Upstream identifiers are cited inline, with their edition, at the
check they support.

## OWASP Top 10 for LLM Applications 2026

**Publisher:** OWASP GenAI Security Project
**Source:** https://genai.owasp.org/resource/owasp-genai-llm-top-10-2026/
**Source (repo):** https://github.com/GenAI-Security-Project/GenAI-LLM-Top10
**Licence:** Creative Commons Attribution-ShareAlike 4.0 International (CC-BY-SA-4.0):
https://creativecommons.org/licenses/by-sa/4.0/

Cited as `LLM01:2026` to `LLM10:2026`.

## OWASP Top 10 for Agentic Applications 2026

**Publisher:** OWASP GenAI Security Project
**Source:** https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/
**Licence:** Creative Commons Attribution-ShareAlike 4.0 International (CC-BY-SA-4.0):
https://creativecommons.org/licenses/by-sa/4.0/

Cited as `ASI01` to `ASI10`.

## OWASP Agentic Skills Top 10

**Publisher:** OWASP (incubator project)
**Source:** https://github.com/OWASP/www-project-agentic-skills-top-10
**Licence:** Creative Commons Attribution-ShareAlike 4.0 International (CC-BY-SA-4.0):
https://creativecommons.org/licenses/by-sa/4.0/

Cited as AST01 to AST07; AST08 to AST10 are named in `coverage.md` as not covered.

## Model Context Protocol specification and documentation

**Publisher:** the Model Context Protocol project
**Copyright (c) 2024-2025 Model Context Protocol a Series of LF Projects, LLC.**
**Upstream licence file:** https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/LICENSE

Two sources, under different licences:

- **The specification**, revision `2026-07-28`: https://modelcontextprotocol.io/specification/2026-07-28/
  — the Authorization, Authorization Security Considerations, Streamable HTTP, Tools, Elicitation and
  Deprecated material. Licence: Apache License, Version 2.0
  (https://www.apache.org/licenses/LICENSE-2.0).
- **The Security Best Practices page**, documentation outside the specification:
  https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices
  — including the local server compromise and stdio proxy material. Licence: Creative Commons
  Attribution 4.0 International (CC-BY-4.0):
  https://creativecommons.org/licenses/by/4.0/

Contributions to either source made before the project's relicensing, by authors who have not consented
to it, remain under the MIT License. Upstream does not mark which, so the MIT notice is carried too.

Cited by revision and section, for example `MCP 2026-07-28 §State Handle Hijacking`. Requirements and
recommendations are restated as review checks, not quoted.

## Cited, not adapted

- **MITRE ATLAS** (https://atlas.mitre.org/): technique IDs such as `AML.T0051` and `AML.T0110` appear as
  tags only. No ATLAS text is used.
- **Agents Rule of Two** (Meta AI, 2025): the three-property test in `<tool-authority>` is named after it;
  the OWASP LLM 2026 list endorses it as a floor.
- **Unicode Character Database** (https://www.unicode.org/Public/UCD/latest/ucd/): the
  `Default_Ignorable_Code_Point` property is named as the key for invisible-character stripping.
- **Claude Code documentation** (https://code.claude.com/docs/): settings, permission modes and plugin
  subagent behaviour are named as facts to check, not adapted text.

## Licence of this skill

- The content adapted from the three OWASP lists is CC-BY-SA-4.0: `../LICENSE-CC-BY-SA-4.0.txt`.
- The content adapted from the MCP specification is used under Apache-2.0: `../LICENSE-Apache-2.0.txt`.
- The content adapted from the Security Best Practices page is used under CC-BY-4.0 (link above).
- Earlier MCP contributions to either that have not been relicensed remain MIT: `../LICENSE-MIT.txt`.
- The rest is MIT, under the licence at the repository root.

## Where the lens diverges from upstream

- Checks are keyed to the surface a diff touches, not to any upstream list's order.
- Added beyond the upstream lists: repository agent configuration as an AI surface, read-surface polarity
  for agents that read untrusted content, invisible-Unicode tells for control-character-only filters,
  hook polarity for controls that gate what an agent reads, interpolation of agent reports into other
  agents' prompts, and model self-report as a detector.
- The OWASP MCP Top 10 is not used as a source.
