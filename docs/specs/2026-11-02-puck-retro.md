---
status: draft
drafted_at: 2026-11-02
feature: puck-retro
stakes: medium
---

# Feature: `puck retro` draws an autonomous run's retro: a short READ FIRST, one line per task, a scripted sample, recorded verdicts

> **Spec for:** `#4545` (parent `#4531`). **Weight:** short spec, Peter's ruling, activity 10087.
> **No Frame document.** The closed world is: activities 10086 and 10144 (Peter, verbatim); PR-8 of
> a process review (not in this repository); canon
> `plugin-public/canon/principles/P-TrustThenRetro.md`. Repo facts at `a39e87b`. The replay in FACT-5
> is pinned to `3b0000c..b095d71` and activity id 10180. The lead's calls are in the last section.

## Measured facts

- **FACT-1, rows.** `brain activity list --limit 1000000 --json`: no time or action filter; `--limit`
  defaults to 20; id DESC (`libs/brain-core/activity.rs:66`). `target_id` is i64
  (`cmd/brain/main.rs:933`). `created_at` is UTC with no offset. Rows 10168 and 10172 postdate the
  tip commit. Of 10172 rows, 68 have a null `summary` and 100 a null `task_id`.
- **FACT-2, actions are free text.** 677 distinct, 384 used once. `parked` on 19 rows; the word in
  299 summaries. `brain activity log --action` accepts anything.
- **FACT-3, commits to tasks.** Newest 136 commits: all name a task in the subject, 21 name several,
  35 touch only `.claude/agent-memory/`.
- **FACT-4, duration.** Commit gaps, newest 100: 15 of 99 are zero. Row span: `#4529` 7.6 h, `#3614`
  1034 h. `started` rows on 8 of 71 tasks, `landed` on 19. Puck-plugin transcripts since 10-20: 215 of
  237 name a task in the first user message, 117 exactly one. The maintainer's session-backup script, not shipped here, documents a
  30-day cull of `~/.claude/projects`. A worktree-rooted session's transcripts sit in
  `<E>--claude-worktrees-<name>`, where `<E>` is the checkout path with `/` and `.` as `-`.
- **FACT-5, replay on one 14-commit run** (`3b0000c..b095d71`), lines and characters at the cap:

  | Pass | READ FIRST | DRAWN | THEN |
  |---|---|---|---|
  | First, no trailers: 3 PARKED, 1 INCIDENT, 4 OPEN, 11 CONTROL | 19, 1,893 | 1, 100 | 7, 655 |
  | Later, 2 commits `Retro: security`, the rest `routine` (tags assumed) | 10, 1,000 | 10, 991 | 16, 1,539 |
  | Later, every commit `routine` | 8, 800 | 10, 991 | 18, 1,739 |

  Memory-only 2 in each. The prior net on the same run: 44 must-reads averaging 524 characters, 2 in
  the rest. Newest 136 commits: 5 fire DEPENDENCY, 56 hold a CONTROL path.
- **FACT-6, repo gaps.** `brain task list --json`: 3368 of 4544 tasks have no repo; the parent chain
  resolves 31, and `#2305`'s tree is among those it does not. `brain repo list --json` carries `path`.
- **FACT-7, distribution.** The tracker is brain's database, resolved by `brain`. `stage-plugin`
  copies both binaries to `plugin/bin` (`justfile:424-425`). `plugin-private/` holds no binaries or
  hooks. `plugin-public/hooks/stash-load:107` calls the sibling `bin/brain`. `puck`'s `Cargo.lock`
  entry lists `chrono, git2, serde_json, sha2`.

## Requirements

A refusal exits non-zero with `<reason-id>: <message>` first on stderr, prints no section and writes
no row. TRIG and row shapes are in **Data Model**.

- **R1.** A run is the range from the prior run's tip to `main`: `puck retro draw [--base <rev>]`.
  *Anchors: P-CheckCoversTheClaim; PR-8.*
  - [ ] `--base` is required on a repo's first run and refused after it; no flag moves the tip.
  - [ ] `main` equal to the prior tip prints that run, writes no row, and adds `PENDING <n>`: rows
    above its `max_activity_id` that would fire READ FIRST.
  - [ ] A prior tip that is no ancestor of `main` (a rollback) takes their merge base as base, and
    the header prints `CHAIN BROKEN <tip7>`.
  - [ ] The repo is the `brain repo list` entry whose `path` is the main checkout; no match refuses.
- **R2.** The tracker is read through `brain`, and a bad read stops. *Anchors: P-SecurityLayered;
  `CLAUDE.md` on PATH.*
  - [ ] `brain` is the file beside `current_exe`. Reads pass `--json`, and activity reads `--limit
    1000000`. No `brain`, rows returned equal to that limit, a non-zero exit, bad JSON or an absent
    key refuses. A null `summary` prints `(no summary)`; a null `task_id` counts as no-repo (R3).
  - [ ] `cmd/puck/retro*.rs` and `libs/retro*/` hold `brain` and none of `puck.db`, `work/brain`,
    `rusqlite`. `git diff main...HEAD -- Cargo.lock` is empty.
- **R3.** The row window is exact and ends at the draw. *Anchors: P-TrustThenRetro; FACT-1.*
  - [ ] Scanned ids run above the prior run's `max_activity_id` through the highest id read; on a
    first run, `created_at` at or after the base commit's committer time, in UTC. A row logged after
    the tip commit is scanned.
  - [ ] Scanned rows sit on this repo's tasks or tasks a commit in range names, less the tool's own
    target types. Other firing rows on a task with no repo or no task are one header count,
    `no-repo <n> rows on <t> tasks`, not items.
- **R4.** READ FIRST holds what someone meant and what touches scope or security; THEN holds the
  rest. *Anchors: P-TrustThenRetro; P-TrustworthySignal; LD-3.*
  - [ ] Rows and commits classify by TRIG; one fixture per entry yields its tier. A row fires only on
    a whole action in TRIG, so `ruling`, `ruled` and `scope` never fire.
  - [ ] A commit with a CONTROL path and no valid `Retro:` line is a CONTROL must-read; `Retro:
    routine` moves it to THEN, marked `^`, and never clears a DEPENDENCY fire. Any other commit that
    fires nothing goes to THEN.
  - [ ] A commit is untagged with no valid `Retro:` line, unless every path is under
    `.claude/agent-memory/`. The header prints `untagged <n>` and `memory-only <n>` over THEN's
    commits, and `near <n>` for scanned rows outside TRIG whose action holds `park`, `incident`,
    `deviat`, `secur`, `premise`, `hard-stop` or `retro`, or starts `open-`.
- **R5.** The form is capped one-liners, READ FIRST first. *Anchors: activity 10086;
  P-AgentPrimarySource.*
  - [ ] Sections in order: header (range, commits, rows scanned, rows surfaced and R3's and R4's
    counts), READ FIRST in TRIG order, DRAWN, THEN, SIGNALS.
  - [ ] A READ FIRST line is `<TIER> <item> #<task> <text>`; a DRAWN line is `DRAWN <item> #<task>
    <subject>`. Item is `a:<activity id>` or `c:<sha9>`. Text is the summary's first line or the
    subject; a summary with `verbatim:` in its first 60 characters starts there.
  - [ ] THEN has a line per first-named task in range, `#<task> <duration> <task title>`, `#?` with no
    number. Under it is one line per THEN commit that is not memory-only, `<item> <marks> <subject>`,
    marked `!` untagged, `^` CONTROL, `*` drawn. Memory-only commits are only counted. A line opening
    THEN gives that key and holds `estimate` and `excludes the lead`.
  - [ ] Every printed line but `next`'s and the unread line's (R9) is at most 100 characters; a longer one ends in `…`.
  - [ ] A commit's task numbers, `#<3-5 digits>`, come from its subject, not its body.
- **R6.** Duration is a per-run, per-task estimate, read from this repo's transcripts only. *Anchors:
  V-Honesty; V-DataMinimization.*
  - [ ] Sources are `~/.claude/projects/<E>/*/subagents/agent-*.jsonl` and the same under
    `<E>--claude-worktrees-*` (FACT-4), `<E>` from the main checkout; a fixture's sibling directory
    is not opened. A transcript belongs to the first `#<3-5 digits>` in its first user message.
  - [ ] Duration sums gaps of at most 300 s over the merged timestamps of a task's transcripts inside
    `(prior drawn_at, drawn_at]`, or from the base commit's time on a first run; two overlapping
    transcripts yield their hand-computed minutes. Fewer than two timestamps prints `~?`.
  - [ ] A marker in a fixture's tool input, tool result and first user message is absent from
    stdout, stderr and every `brain` argument.
- **R7.** The draw is keyed, recorded and disjoint. *Anchors: PR-8; LD-5.*
  - [ ] The pool is THEN's non-memory commits. Seed is `<base40>..<tip40>`. Items rank by ascending
    hex of sha256 of `<seed>|<item>`; the first 10 are drawn. DRAWN's heading prints `drawn <k> of
    <n>`, and under ten adds `power below PR-8's 89%`.
  - [ ] A standing test recomputes `drawn[]` from a `retro-run` row's `seed` and `pool[]` alone. A
    failed write of that row refuses.
- **R8.** A verdict is one command, one at a time, and yields the revert signals. *Anchors: PR-8;
  P-PreserveDecisionSpace.*
  - [ ] `puck retro next` serves the latest run's first item with no verdict: READ FIRST in print
    order, then drawn in rank order, stopping after the last drawn; never another THEN item. It
    prints a row's whole summary, or a commit's subject, body, paths and `git show <sha>`, then its
    verdict command. None left prints `retro complete <run id>`; no run prints `retro no run`; exit 0.
  - [ ] `puck retro verdict <item> upheld|overturned --by <name> [--note <text> | --note-file <path>]` writes one row on
    the run that served the item. `overturned` with no note, or an item no run served, refuses. A
    later verdict appends; the highest row id governs.
  - [ ] SIGNALS prints `overturned <k> of <n> (rolling 30 drawn)` over the newest 30 drawn items with
    a verdict, newest being highest run id then rank order, unchanged by an overturned READ FIRST
    item; `unread passes <u>, followed by a later run <g>`, `<u>` being this repo's runs with zero
    parseable verdict rows, less any run with `m` of 0 (R9); and the id of any verdict row that does not parse, which counts as none.
- **R9.** The unread line comes from the script, at the next entry point. *Anchors: P-TrustThenRetro;
  PR-8.*
  - [ ] With zero parseable verdict rows on the repo's latest run, `puck retro opening` prints exactly
    `RETRO UNREAD: run <id> <base7>..<tip7> in <repo>, 0 of <m> verdicts recorded. Continue or narrow
    this grant.`, `<m>` being READ FIRST items plus drawn. No run, any verdict, or a run with `m` of 0 (nothing to read, so nothing a verdict could clear) prints nothing; such a run is not counted in `unread passes`.
    No `brain` or a tracker error prints a line saying so. Each of these, with brain set up (R-9 of
    `docs/specs/2026-11-19-puck-config.md`), exits 0; with brain not set up, `opening` refuses with exit 1
    as the next criterion says.
  - [ ] `puck hook retro-opening`, registered once under SessionStart in
    `plugin-public/hooks/hooks.json`, acts as `opening` for the payload's `cwd`, is silent for
    an unregistered repo, a `cwd` outside any git repository, a repo with no run or an already-judged run, and for a payload it cannot read (`scripts/check-hooks.py` requires that silence), and passes `scripts/check-hooks.py`. `scripts/check-project-hooks.py`
    `REQUIRED` gains it, and a seeded `hooks.json` without it fails that script.
    Where brain is not set up, it and `puck retro opening` refuse as R-19 of `docs/specs/2026-11-19-puck-config.md`
    says: the hook exits 0 and prints nothing, and `opening` exits 1 with empty stdout and, as its whole
    stderr, the one line `brain-not-set-up: <reason id>` and a newline, the reason id being one of that
    spec's R-9 reason ids, and exactly `brain-config-absent` with no DS-2. The control is the same
    fixture with brain set up, where the hook prints R9's line, as R-19's refused-hook criterion in that
    spec runs it.
- **R10.** Runtime text stops saying it is not built, and matches the bands. *Anchors:
  P-TrustThenRetro.*
  - [ ] `plugin-public/agents/Puck.md` and `plugin-public/skills/brief/references/elicitation-envelope.md`
    no longer hold `not built`. `Puck.md` opens a grant's reply with `puck retro opening`'s output and
    names TRIG's row actions; `plugin-public/skills/merge/SKILL.md` names the `Retro:` line's four values.

## Data Model

**TRIG.** Tiers print in this order. An action matches whole, case-folded. A `Retro:` value is a body
line exactly that. Paths exclude `.claude/agent-memory/`.

| Tier | Row action | Commit |
|---|---|---|
| PARKED | `parked`, `parked-for-peter`, `retro-item`, `hard-stop` | |
| INCIDENT | `incident` | |
| DEVIATION | `deviation` | `Retro: deviation` |
| SECURITY | `security` | `Retro: security` |
| DEPENDENCY | | basename `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `go.mod`, `go.sum`, `pyproject.toml`, `uv.lock`, `deny.toml` |
| SCOPE | `scope-premise` | `Retro: scope` |
| OPEN | `open-decision`, `open-question` | |
| CONTROL | | a CONTROL path and no valid `Retro:` line |

**CONTROL paths:** a directory `hooks`, `agents`, `canon`, `specs`, `rules`, `.github`, `.cargo`;
basename `justfile`; `.claude/settings*`; or a name segment `auth`, `secret(s)`, `credential(s)`,
`token(s)`, `guard`, `sandbox`, `permission(s)`, `oauth`, `tls`, `crypto`, `hook`, `check`, `gate`. A name segment is a path
component split on non-alphanumerics and case-folded, compared whole.

**Rows**, written with `brain activity log --actor puck-retro` and read with that `--actor` and
`--target-type`:

- `retro-run` (action and target type), summary JSON `{repo, base, tip, seed, drawn_at,
  max_activity_id, chain_broken, must_read[{item, tier}] in print order, pool[], drawn[] in rank order}`.
- `retro-verdict` (action and target type), `--target-id <run row id>`, summary JSON
  `{item, verdict, by, note}`.

## Scenarios

- **S-1.** Given a commit changing `agents/Sift.md`, when drawn, then with no `Retro:` line it is a CONTROL line in READ FIRST and outside the pool; with `Retro: routine` it is in THEN marked `^` and in the pool. (R4, R7)
- **S-2.** Given `puck retro draw` twice with `main` unmoved, then READ FIRST and DRAWN are byte-identical and one `retro-run` row exists. (R1, R7)

## Out of scope

- A model-written summary of anything: the tool is mechanical.
- A new crate, schema, table or `brain` verb. A new dependency is a hard stop for Peter.
- PR-24's Gmail count: a separate short spec the lead files (LD-4).
- A check at `puck merge land` that a commit carries `Retro:`. **Self-announcing, so no detector:** a missing line shows in the `untagged` count (P-Defer).
- A per-repo override of TRIG or the CONTROL set. **Parked**, no mechanism fires it; cadence: Peter's verdict pass, where an overturned drawn item's note names a miss (P-Defer).
- Publishing: `CLAUDE.md` holds that open and blocks nothing.

## Acceptance on real data

1. `just ci`, with process-boundary tests over a copied `puck` beside a fake `brain` and a fixture `$HOME`, so production gains no test seam for choosing `brain`.
2. **A real run:** `puck retro draw --base 3b0000c` here prints READ FIRST lines for `a:10176`, `a:10168`, `a:10148` PARKED, `a:10164` INCIDENT, `a:10089` OPEN and `c:30f1fec` CONTROL, and no `scope` row. That row is the first real pass.
3. A security-lens read at the change stage: the tool reads transcript directories, which may hold private text (P-SecurityLayered). No threat model: no new network, credential or egress path.

⚠ **Not measured:** whether Peter sees SessionStart output or only the lead does; this dispatch could not run `claude`. **Prose, nothing enforces it:** the lead relaying that line, opening a mid-session grant with it, logging a must-read under a TRIG action, tagging a commit truthfully, and entering only verdicts Peter gave (LD-2).

## Decisions of note

- **D-1, input.** Chained git range to `main`, run named by its row id. **Rejected:** time window, since commit membership blurs at batched landings (FACT-4) and the lead picks its edges; a free-named run and a `--tip` flag, same reason, since each moves the seed; refusing a broken chain, since `puck merge land`'s printed rollback (`CLAUDE.md`) can rewind `main` and a refusal with no override would stop every later retro. The first pass's `--base` remains the lead's choice.
- **D-2, polarity. Rejected, previously locked:** every untagged commit a must-read, with word nets: 44 must-reads against 2 on the replay (FACT-5), the wall Peter complained of. **Rejected, a later round:** READ FIRST on tags alone, which left `30f1fec`, the Sift hire, in THEN and lost PR-8's "you read in full". **Rejected earlier:** default-to-rest with no count, which hides a lost tag. Current form: LD-3.
- **D-3, tag.** A commit trailer. **Rejected:** a `retro-routine` tracker row, since the SHA is unknown before landing, one task spans commits (FACT-3), and a free-text action cannot fail closed (FACT-2).
- **D-4, duration.** Transcripts. **Rejected:** commit gaps, tracker row span and `started`/`landed` rows, all FACT-4; `brain dispatch` metrics, under a standing note that they are untrusted (relayed by the dispatch, not re-checked). Per task and per run, since commits batch. Lead time is absent, and first-named can misattribute.
- **D-5, seed.** Derived from the range. **Rejected:** a `rand` crate, a new dependency; std `RandomState`, which needs its value stored to re-derive and a rule to stop a re-roll. Residual: a tip's hash is grindable in principle.
- **D-6, verdict store.** Activity rows through `brain`. **Rejected:** a table (a migration and a `brain` surface); one row per item (noise on a shared tracker); the artifact page store of activity 10067 (not the tracker). **Remote:** the maintainer answers `next`'s output in words and the lead runs one `verdict`, `--by` naming the maintainer, their words in `--note`.
- **D-7, location. See LD-1.** `puck retro`, reading through the sibling `brain`, with a public hook calling it at every session start in every repo. **Rejected:** `brain-core` linked into `puck`, an internal path and `rusqlite` in a second binary; `brain retro`, which PR-8 permits ("a small `brain` or `puck` query") but which needs `git2` and a transcript reader in the tracker CLI. **Not forced private:** `plugin-private/` carries no binaries or hooks, and `stage-plugin` already ships `bin/brain` (FACT-7), so a verb calling it adds no new exposure. **The sentence at issue:** `CLAUDE.md` says "A plugin-shipped agent or skill ... may not reach into `<brain-repo>` by path, by CLI, or by any other route"; `plugin-public/scripts/stash-check:29-31` reads a `brain carrier get` call as that; `stash-load:107` makes that call.
- **D-8, repo scope.** No-repo rows are one header count. **Rejected:** listing them, 89 foreign lines in one window under the prior net; dropping them, the silent failure; resolving by parent, 31 of 3368. Consequence: a retro run from another repository's lane counts `#2305`-tree rows no commit names until those tasks carry a repo.
- **D-9, unread.** Zero verdicts, as PR-8 words it. **Rejected:** all items unjudged, which never clears on a partial read. Mid-session grants have no detector; nothing records a grant.

## Decided by the lead, not ruled by Peter

Taken by the lead under Peter's autonomy grant (activities 10142, 10143), 2026-11-03, on DaVinci's recommendations and Cerberus's replay. None is a ruling of his. The lead lists them in the retro for his verdict.

- **LD-1, D-7's sentence.** It does not bar this tool; build as locked. Reason: the sentence names agents and skills. The hook's shipped text names only `puck hook retro-opening`, with no `brain` path or call, and the reach is the compiled verb's, the same shape as `stash-load:107`. `CLAUDE.md`'s "who is reaching" alone does not cover the hook, which fires with no lead invoking it. This is a reading of an open sentence, not a settlement. **If overturned:** R2 and R9 fall; the fallback is `brain retro` or a hold.
- **LD-2, verdicts.** `--by` is a self-declared label, carried as prose. The `--actor puck-retro` filter stops a stray row. Reason: no authenticated channel exists to build on (D-6).
- **LD-3, two bands. Restores PR-8 as Peter accepted it (activity 10085), "Everything touching scope or security you read in full", which the prior round had narrowed. Replaces the earlier "keep the must-read net", decided on the wrong denominator.** READ FIRST holds the closed row vocabulary, `Retro: security|scope|deviation`, any manifest or lockfile touch, and a commit with a CONTROL path and no `Retro:` line, which fails toward being read. A lead's `Retro: routine` moves that commit to THEN, and **the draw from THEN is the check on the lead's tagging.** So the first pass is noisy on pre-trailer commits and later passes are not (FACT-5: 19 lines, then 8 to 10). **Vocabulary:** action `scope` is the lead's add-to-a-task note, so it left, and `scope-premise` marks a scope-bearing premise; `open-decision` and `open-question` joined, since his open decisions must be seen; `ruling` and `ruled` left, since his rulings must not return to him as must-reads. **Rejected:** summary-word matching, whose 13 word-only hits on the replay were status uses of `held`, rows on the held `#4475` draft that `a:10176` covers, and his own rulings; and `for peter's retro`, kept for one round, since the lead logs parked items under `parked`. **Costs:** a row like `a:10152`, three for-retro items under action `landed`, is not surfaced; an untagged commit outside the CONTROL set that does touch security sits in THEN marked `!`; a false `Retro: routine` is reached only if drawn.
- **LD-4, PR-24's count.** Split into its own short spec, which the lead files. Reason: it reads every transcript across repos, private text included, and is not what Peter asked of the retro. The earlier "per-window count that should reach zero" goes with it.
- **LD-5, the pool.** THEN's non-memory commits; memory-only commits leave it. `next` serves READ FIRST, then drawn, so the overturned rate has real numbers. The first pass's pool is small, 1 on the replay, because pre-trailer commits sit in READ FIRST. Under ten, all are drawn and the count printed, since power is below PR-8's 89%.
- **LD-6, cut for weight.** The review calls this "a small `brain` or `puck` query". **Cut:** decision rows as rest items, so a lead decision with no commit and no fire is never drawn; a `show` verb, so a recorded run prints from `draw` only while `main` is unmoved; a `WARNING no tracker rows` line, since the rows-scanned count carries the zero; `verdict --run`, since chained ranges resolve an item to its run; the RETRO and MENTION tiers.
