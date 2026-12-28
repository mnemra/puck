# Notice — Design Reference Materials

This directory contains design reference materials adapted from two sources:

## Impeccable

**Source:** https://github.com/pbakaus/impeccable
**Copyright:** 2025 Paul Bakaus
**License:** Apache License 2.0

Impeccable is a skill/prompt system that enhances AI design generation by
combating the tendency of LLMs to produce generic, predictable UI/UX. We have
selectively adapted its reference materials and anti-pattern documentation for
use in our agent dispatch workflow. Not all content from Impeccable is included
here — only the reference files and core design principles that improve our
design spec and frontend implementation quality.

## Anthropic frontend-design Skill

Impeccable itself builds on Anthropic's original frontend-design skill.

**Source:** https://github.com/anthropics/skills/tree/main/skills/frontend-design
**Copyright:** 2025 Anthropic, PBC, as given in Impeccable's `NOTICE.md` at commit
`5613891aa64f92ba2982338c0436b76d67bcdb8e`; the upstream skill itself states no copyright line
**License:** Apache License 2.0

## What was adapted

- 7 domain-specific reference files (typography, color-and-contrast, spatial-design, motion-design, interaction-design, responsive-design, ux-writing)
- 3 critique reference files (cognitive-load, heuristics-scoring, personas)
- Anti-pattern documentation and the "AI Slop Test" concept (in `skills/design-quality/SKILL.md`)

## What was not included

- Build system, provider templates, CLI tooling
- ~10 command/skill files (teach-impeccable, onboard, extract, overdrive, delight, bolder, quieter, etc.)
- Context Gathering Protocol (replaced by our own agent workflow)
- Template variable system (`{{model}}`, `{{config_file}}`, etc.)

The reference files are modified for puck. Each includes an attribution header saying so.

## Licence text

The full text of the Apache License, Version 2.0, which governs the material above, is in
`LICENSE-Apache-2.0.txt` in the skill root (`../LICENSE-Apache-2.0.txt`).
