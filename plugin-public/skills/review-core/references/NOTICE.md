# Notice — review-core

Two blocks of this skill, `<silent-failure>` and `<comment-accuracy>`, are adapted from agents in
Anthropic's `pr-review-toolkit` plugin. **The material has been adapted and modified:** it is condensed,
reworded and reorganised into this skill's own blocks, with the changes listed below. No upstream file is
reproduced unmodified. The rest of the skill is original.

## pr-review-toolkit

**Source:** https://github.com/anthropics/claude-plugins-official
**Upstream files:** https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/agents/silent-failure-hunter.md and
https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/agents/comment-analyzer.md
**Licence:** Apache License, Version 2.0, per https://github.com/anthropics/claude-plugins-official/blob/main/plugins/pr-review-toolkit/LICENSE (checked 2026-11-11):
https://www.apache.org/licenses/LICENSE-2.0
**Licence text:** `../../../LICENSE-Apache-2.0.txt`
**Upstream NOTICE file:** none in that directory.

## Changes from upstream

- Fixed severities and fixed confidence bands per pattern are removed; the reviewer's own severity and
  confidence table governs each finding.
- The absolute ban on an empty catch became an allowance for a handler whose site comment says why
  discarding the error is correct.
- The user-feedback, error-leak and logging-quality questions are not carried.
- The comment lens's five analysis axes and three output buckets are reduced to four accuracy checks.
