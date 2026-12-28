# Notice — security review lens

The security skill's checklist is an in-house distillation. It is derived from two upstream sources
and cites a third. **The material from both upstream sources has been adapted and modified:** it is
condensed, reorganised into this skill's own sections, reworded, and extended or tightened in the places
listed under "Where the lens diverges from upstream" below. No upstream file is reproduced unmodified.

## CoSAI CodeGuard

**Source:** https://github.com/cosai-oasis/project-codeguard
**Project:** an OASIS open project
**Licence:** Creative Commons Attribution 4.0 International (CC-BY-4.0), per the repository's
`LICENSE.md` (checked 2026-10-07): https://creativecommons.org/licenses/by/4.0/

CodeGuard is the structural source for the always-apply sections — hardcoded credentials, banned
cryptography, TLS — and for the backend hardening patterns. Changes were made, as described above.

## OWASP Top 10:2025 (web)

**Credit:** OWASP Top 10 Team
**Source:** https://top10.owasp.org/
**Source (repo):** https://github.com/OWASP/Top10
**Licence:** Creative Commons Attribution-ShareAlike 4.0 International (CC-BY-SA-4.0), per the
repository's `LICENSE` (checked 2026-10-07): https://creativecommons.org/licenses/by-sa/4.0/

The two upstream statements differ: the repository's `LICENSE` says CC-BY-SA-4.0, while the footer of
https://top10.owasp.org/2025/ ("© Copyright 2021-2025 - OWASP Top 10 Team") says Creative Commons
Attribution 3.0 Unported. This skill follows the repository's licence, the stricter of the two.

The OWASP Top 10:2025 provides the framing for the category-aligned review passes. Individual checks
cite their category inline (`A02:2025`, `A03:2025`, `A08:2025`, `A09:2025`, `A10:2025`). Changes were
made, as described above.

## Saltzer & Schroeder (1975)

The secure-design checklist is built on the eight design principles of Saltzer & Schroeder, *The
Protection of Information in Computer Systems* (1975). This is an academic citation rather than adapted
text; the paper is named in the checklist itself.

## Where the lens diverges from upstream

- Cryptography is stricter in places: AES-ECB is banned outright, and AES-CBC is banned unless it is
  authenticated with a MAC.
- Rust `.unwrap()` / `.expect()` and equivalent panicking accessors in handler and middleware code are a
  local addition. CodeGuard is language-agnostic.
- Post-quantum cryptography is deliberately outside this per-change checklist; it belongs to
  architecture review.
- AI/LLM/MCP surfaces are not covered here; the `security-ai-llm` skill covers them and carries its own
  attribution.
