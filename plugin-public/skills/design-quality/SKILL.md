---
name: design-quality
description: Load on a UI design spec, a design review of a running UI, or frontend work that makes visual choices — type, colour, layout, motion. UI anti-patterns that keep an interface from reading as AI-generated: the AI Slop Test, the sticky default style models fall back on and the moves that break it, and DO/DON'T rules from typography to UX writing. Ships a reference corpus (type, OKLCH colour, spacing, motion, states, responsive, UX writing, cognitive load, Nielsen scoring, personas), each named at the step that needs it.
---

# Design Quality — Anti-Patterns & Standards

> Adapted from [Impeccable](https://github.com/pbakaus/impeccable) by Paul Bakaus (Apache 2.0),
> which extends [Anthropic's frontend-design skill](https://github.com/anthropics/skills/tree/main/skills/frontend-design) (Apache 2.0).
> See `references/NOTICE.md` for full attribution.

This skill encodes the principles and anti-patterns that prevent generic, template-looking UI.

The deep reference for each topic ships under `references/`. **Nothing loads a reference file for you** — each section below names the file to read before the step that needs it, and the table at the end names the set for your task. A reference you did not open is one you did not use.

---

## The AI Slop Test

**The single most important check.** If you showed this interface to someone and said "AI made this," would they believe you immediately? If yes, that's the problem.

A distinctive interface should make someone ask "how was this made?" not "which AI made this?"

---

## The runtime model's house-style default

With no design direction, a model tends to reach for one look, and keeps reaching for it. Watch for these: an off-white or cream page (about `#F4F1EA`); Georgia, Fraunces or Playfair for display type; single italic words picked out in headlines; a terracotta or amber accent; sections numbered "01/02/03"; monospace labels; pill buttons. Slide decks get it as much as web pages do. It can be right for a magazine, a hotel or a portfolio. It is wrong for a dashboard, a developer tool, or finance, health and enterprise software.

Banning one element ("no cream") or asking for something vaguer ("cleaner", "less AI") tends, on some models and on Sonnet-class ones in particular, to get a second stock palette in place of the first. These moves work:

1. **Give it the design** — palette hexes, typeface, radius, spacing.
2. **Ask for choices before any build** — four directions, each naming a background colour, an accent colour, a typeface and why; the requester picks one, and only that one is built.
3. **Name several specific defaults to avoid, together** — from the list above and from whatever the first result actually used — and extend the list each iteration. Vendor prompting guidance reports this works on Opus-class models; it has not been tested here. On a Sonnet-class model, pair it with move 1 or 2 rather than using it alone.

If the brief is not editorial, portfolio or hospitality and names no concrete direction, do move 1 or 2, or move 3 alongside one of them, before designing.

---

## Typography

**Before choosing a scale, a pairing or a loading strategy, read `references/typography.md`** — it carries the modular scales, classic pairing rules and font-loading strategies this section assumes.

**DO**: Use a modular type scale with fluid sizing (clamp) for headings. Vary weights and sizes for clear hierarchy.

**DON'T**:
- Default to overused fonts — Inter, Roboto, Arial, Open Sans, system defaults — where the surface needs its own identity. For tools, docs and performance-first apps a system stack is acceptable; see `references/typography.md`
- Use monospace as lazy shorthand for "technical/developer" vibes
- Put large icons with rounded corners above every heading — templated look

## Color & Theme

**Before picking a palette or specifying a dark mode, read `references/color-and-contrast.md`** — OKLCH, palette construction and the contrast ratios a colour choice has to clear.

**DO**: Use modern CSS color functions (oklch, color-mix, light-dark). Tint neutrals toward your brand hue.

**DON'T**:
- Use gray text on colored backgrounds — washed out; use a shade of the background color
- Use pure black (#000) or pure white (#fff) — always tint
- Use the AI color palette: cyan-on-dark, purple-to-blue gradients, neon accents on dark
- Use gradient text for "impact" — decorative, not meaningful
- Default to dark mode with glowing accents — avoids actual design decisions

## Layout & Space

**Before laying out a grid or fixing a spacing scale, read `references/spatial-design.md`** — grids, rhythm and container queries.

**DO**: Create visual rhythm through varied spacing. Use fluid spacing with clamp(). Use asymmetry intentionally.

**DON'T**:
- Wrap everything in cards — not everything needs a container
- Nest cards inside cards — flatten the hierarchy
- Use identical card grids — same-sized cards with icon + heading + text, repeated endlessly
- Use the hero metric layout template — big number, small label, supporting stats, gradient accent
- Center everything — left-aligned text with asymmetric layouts feels more designed
- Use the same spacing everywhere — without rhythm, layouts feel monotonous

## Visual Details

**DON'T**:
- Use glassmorphism everywhere — blur effects, glass cards, glow borders used decoratively
- Use rounded elements with thick colored border on one side — lazy accent
- Use sparklines as decoration — tiny charts that convey nothing
- Use rounded rectangles with generic drop shadows — safe, forgettable
- Use modals unless there's truly no better alternative

## Motion

**Before specifying any animation, read `references/motion-design.md`** — timing, easing curves and reduced-motion handling.

**DO**: Focus on high-impact moments: one well-orchestrated page load with staggered reveals > scattered micro-interactions. Use exponential ease-out (quart/quint/expo) for entrances and micro-interactions.

**DON'T**:
- Animate layout properties (width, height, padding, margin) — use transform and opacity only
- Use bounce or elastic easing — dated and tacky; real objects decelerate smoothly

## Interaction

**Before enumerating component states, read `references/interaction-design.md`** — states, forms, focus handling and loading behaviour. A state you did not enumerate is a state that ships unstyled.

**DO**: Use progressive disclosure. Design empty states that teach. Make every interactive surface feel intentional.

**DON'T**:
- Repeat the same information — redundant headers, intros restating the heading
- Make every button primary — use ghost buttons, text links, secondary styles

## Responsive

**Before choosing breakpoints or a mobile strategy, read `references/responsive-design.md`** — mobile-first, fluid design and input-type detection.

**DO**: Use container queries (@container) for component-level responsiveness. Adapt the interface for different contexts.

**DON'T**: Hide critical functionality on mobile — adapt, don't amputate.

## UX Writing

**Before writing labels, error messages or empty-state copy, read `references/ux-writing.md`.**

**DO**: Make every word earn its place.

**DON'T**: Repeat information users can already see.

---

## When to load reference files

**Read the row matching the task you were dispatched on, before starting it.** The spec and implementation rows gather files the sections above also name; the review row is the only place its three files are named at all.

| Task | Read these references |
|------|-----------------------|
| Design spec (Pixel) | `references/typography.md`, `references/color-and-contrast.md`, `references/spatial-design.md`, `references/interaction-design.md`, `references/responsive-design.md`, `references/ux-writing.md` |
| Design review / audit | `references/heuristics-scoring.md` (Nielsen's 10 heuristics with a 0–4 severity scale — score against it rather than by impression), `references/cognitive-load.md` (working-memory limits and the 8-item checklist), `references/personas.md` (5 archetypes to walk the design against) |
| Frontend implementation (Rune) | `references/typography.md`, `references/color-and-contrast.md`, `references/spatial-design.md`, `references/motion-design.md`, `references/interaction-design.md`, `references/responsive-design.md` |
| Pre-ship polish | All of the above |
