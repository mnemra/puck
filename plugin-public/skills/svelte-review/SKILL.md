---
name: svelte-review
description: Load on any Svelte or SvelteKit implementation self-review or independent code review, always together with the review-core and typescript-review skills — this file carries only the Svelte deltas. Rune correctness and effect cleanup, bindings, callback-prop events, raw-HTML injection, external URL validation, re-render and bundle cost, component test presence and Svelte-specific gaming tells including snapshot laundering, pre-merge gates.
---

<svelte-review>

Load the `review-core` skill with this lens; it carries the shared assertion-strength, anti-gaming and
composition checks. Load the `typescript-review` skill with it too; it carries the language-level checks
for the TypeScript inside a component or route.

<correctness>

- `$derived` values update correctly — no stale derived values; `$effect` computing a value where `$derived` is the right tool is a convention violation, not just a style nit
- `$:` reactive statements or legacy stores where `$state`/`$derived` would suffice are convention violations, not idioms to validate — flag, don't wave through
- Component props have correct types and sensible defaults
- `$effect` cleanup (returned teardown function) present for event listeners, timers, streams, or subscriptions started inside the effect
- Two-way bindings (`bind:`) are intentional, not accidental
- Component events are callback props; `on:` directives and `createEventDispatcher` are legacy (flag, like `$:`)
- An async `$effect` body is not awaited by Svelte; its cleanup must not depend on the promise

</correctness>

<security>

- `{@html ...}` used only when absolutely necessary, and only with sanitized content
- Sensitive data (tokens, PII) not stored in component state longer than needed
- External URLs in `href`/`src` validated — no open redirects or arbitrary resource loads
- CORS expectations on the frontend match what the backend actually allows

</security>

<performance>

- Component re-renders not unnecessarily triggered by store changes or prop mutations
- Large lists use virtualization or pagination — not rendered all at once
- Images and assets have appropriate sizes and loading strategies
- Bundle size impact of new dependencies considered before adding

</performance>

<testing>

**Presence / coverage** (baseline — necessary, not sufficient):

- Component behavior tested via Vitest + Testing Library (not just snapshot tests)
- User interactions (clicks, form submits) tested, not just initial render
- Async data loading states (loading, error, empty, populated) covered

Stack tells for review-core `<anti-gaming>`:

- **Assertion relaxation:** `toEqual` → `toBeTruthy`, `toHaveText(x)` → `toBeInTheDocument()`, exact → `toContain`, a removed `await`/`waitFor` that made a flake "pass". A snapshot that re-baselines on any change, or an assertion that only checks "rendered without throwing", does not fail on regression.
- **Snapshot laundering:** a snapshot updated (`-u`) in the same commit as the behaviour change, with no explicit assertion backing it.

</testing>

<code-maintainability>

- Components reasonably scoped — not monolithic files doing too much
- Shared logic extracted into stores or utility modules, not duplicated
- CSS scoped correctly; global styles intentional and documented
- Props interface minimal — components don't take more than they need

</code-maintainability>

<pre-merge>

- `npm run check` (svelte-check) clean
- No `console.log` debug output left in
- `npm audit` clean or advisories acknowledged
- Name which browser suite ran and against what backend (mocked or live). A mocked run does not cover live-backend behaviour; a suite you could not run is named as a gap, never skipped silently.

</pre-merge>

</svelte-review>
