# Notice — rust-review

Three parts of this skill are adapted from agents in Anthropic's `pr-review-toolkit` plugin: the
silent-failure stack forms in `<correctness>`, the `<type-design>` block, and the doc-accuracy bullets in
`<code-maintainability>`. **The material has been adapted and modified:** it is condensed, reworded and
reorganised into this skill's own blocks, with the changes listed below. No upstream file is reproduced
unmodified. The rest of the skill is original.

## pr-review-toolkit

**Source:** https://github.com/anthropics/claude-plugins-official
**Upstream files:** https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/agents/silent-failure-hunter.md,
https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/agents/type-design-analyzer.md and
https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/agents/comment-analyzer.md
**Licence:** Apache License, Version 2.0, per https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/LICENSE (checked 2026-11-11):
https://www.apache.org/licenses/LICENSE-2.0
**Licence text:** `../../../LICENSE-Apache-2.0.txt`
**Upstream NOTICE file:** none in that directory.

## Changes from upstream

- The four-dimension 1-10 rating per type and every fixed confidence band are removed; the reviewer's own
  severity and confidence table governs each finding.
- The type anti-patterns are cut to those naming a checkable defect; "anemic domain model" and "too many
  responsibilities" are not carried.
- `#[non_exhaustive]` is limited to a public library API with callers outside the workspace.
- Rust silent-failure forms that clippy's `let_underscore_must_use`, `unused_result_ok` and
  `map_err_ignore` lints miss are added.
- The doc checks add that intra-doc links break only under `cargo doc`, and that a binary crate's
  doctests never run under `cargo test`.
