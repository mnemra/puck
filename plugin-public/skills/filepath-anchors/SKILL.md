---
name: filepath-anchors
description: Load when authoring or revising a durable artifact that references code — a spec, ADR, architecture doc, design note or plan. When prose names a code module, file, type or symbol the reader is expected to go look at, cite its real repo-relative path inline so a rename or move breaks visibly instead of rotting the doc silently; a friendly name alone survives the rename and takes the doc's correctness with it. Carries what to anchor and what to leave as prose (illustrative, cross-repo, historical and gestural references).
---

<convention>
When a durable artifact refers to a specific code unit — a module, file, function, type, or config — cite its actual repo-relative path inline, not just a friendly name.

- Write: "the session store (e.g. src/session/store.rs — in a real artifact, its real path, backticked)"
- Not: "the session store"

⚠ A friendly name survives a rename silently and the doc rots with no signal; a stale path is visible the next time anyone follows it. The convention carries the value without any enforcing check.
</convention>

<what-to-anchor>
Anchor when the reference is **load-bearing** — the reader is expected to go look at that exact code, or the artifact's correctness depends on that code existing where named:

- Specs/ADRs naming the file or type a decision lands in.
- Architecture docs naming subsystem boundaries, ports, or entry points.
- Design notes pointing at the code a change touches.

Use a code-anchor form the reader can act on: a repo-relative path, optionally `path:line` or `path#symbol`. Backtick it.
</what-to-anchor>

<what-not-to-anchor>
Do not anchor where a path would be noise or would create false breakage:

- Illustrative or hypothetical paths in examples ("e.g. src/foo.rs" — deliberately not backticked as an anchor, because it names nothing real).
- Code in *another* repository — its path does not resolve from this artifact's repo.
- Historical/archived references (changelogs, postmortems) that intentionally point at code as-it-was.
- Globs or directory-level gestures where no single file is meant.

When in doubt, anchor the load-bearing reference and leave the gestural one as prose.
</what-not-to-anchor>
