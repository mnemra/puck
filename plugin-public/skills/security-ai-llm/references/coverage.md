# Coverage of the upstream lists

Read before reporting what the review did not cover. The table says which block of `SKILL.md`, or which
reference file, carries each upstream entry; an entry none carries is named uncovered in the report. Entry
names are adapted from the OWASP lists (CC BY-SA 4.0); see `NOTICE.md` in this directory.

| Upstream entry (ASI names shortened) | Block |
|---|---|
| `LLM01:2026` Prompt Injection | prompt-assembly, tool-authority (Rule of Two) |
| `LLM02:2026` Sensitive Information Disclosure | prompt-assembly, mcp |
| `LLM03:2026` Excessive Agency | tool-authority, agent-config |
| `LLM04:2026` Supply Chain | `memory-rag.md` (models), output-sinks (generated dependencies) |
| `LLM05:2026` Data and Model Poisoning | `memory-rag.md` |
| `LLM06:2026` Unbounded Consumption | tool-authority |
| `LLM07:2026` Misinformation | output-sinks |
| `LLM08:2026` Hidden Context Exposure | prompt-assembly |
| `LLM09:2026` Vector and Embedding Weaknesses | `memory-rag.md` |
| `LLM10:2026` Improper Output Handling | output-sinks, with `security` `<backend>` |
| `ASI01` Agent Goal Hijack | prompt-assembly |
| `ASI02` Tool Misuse, `ASI03` Identity and Privilege Abuse | tool-authority |
| `ASI04` Agentic Supply Chain | agent-config, mcp |
| `ASI05` Unexpected Code Execution | output-sinks |
| `ASI06` Memory and Context Poisoning | memory-rag |
| `ASI07` Insecure Inter-Agent Communication, `ASI08` Cascading Failures | tool-authority |
| `ASI09` Human-Agent Trust Exploitation | output-sinks |
| `ASI10` Rogue Agents | tool-authority (diff-visible part only) |
| AST01–AST07 | agent-config |
| AST08 Poor Scanning, AST09 No Governance, AST10 Cross-Platform Reuse | uncovered: programme-level, not visible in a diff |
| MCP: Security Best Practices | `mcp-authorization.md`; mcp (local server compromise, stdio proxy) |
| MCP: Authorization and its Security Considerations | `mcp-authorization.md` |
| MCP: Streamable HTTP, Tools, Elicitation (security sections), Deprecated | mcp |
| MCP: Resources, Prompts, Caching (`cacheScope`), Completion, stdio transport | uncovered |

ASI IDs are the 2026 edition (the only one); AST is v1.0. MCP pages not listed are uncovered. The OWASP
MCP Top 10 is not a source (`ASI04` and the specification rows carry its classes). ATLAS IDs are tags.
