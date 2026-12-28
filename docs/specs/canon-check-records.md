---
status: draft
drafted_at: 2026-09-27
revision: 6
revised_date: 2026-09-29
feature: canon-check-records
stakes: medium
---

# Feature: `puck canon check-records` — resolve every path and anchor an implementation record names, under `just ci`

> **Spec for:** task `#3716` deliverable 3; the gate CANON-PROGRAMME ruling 5 requires ("a gate
> must resolve every named path").
> **Author:** DaVinci, 2026-09-27. Revision 2 after Charon's round-1 review
> (the `review-charon-r1` review record (not in this repository)): per-edge anchors
> with whitespace normalization (P3), `covers`/`reaches` split (P1), three DF1-shaped statuses
> with `wire` failing on the trunk (P2), actors by derivation (U1), retired ids (P6). Revision 3
> after Peter's rulings of 2026-09-28
> (the `response-peter-2026-09-28` review record (not in this repository)): a
> session-level actor is never preloaded, only a named step counts (R11);
> `tool:<Name>` includes definitions with no `tools:` line (R11, Warden M5); clause `c4` retired
> and `c5` issued when canon adopted the attempt wording (R7, R12, §2). Revision 4 after the
> re-review of revision 3 (Warden, code and security; Charon, canon) and Peter's ruling of
> 2026-09-29 (brain activity 5790 on `#3716`): only the session-level line prints when the actor
> set holds the session-level actor (R11, R13); an unparsed `tools:`, `skills:` or
> `disallowedTools:` value refuses instead of failing open (R11, Warden M1); a skill `path` that
> names no skill is `malformed-record` (R5, R11, Warden P1); the polarity clause re-anchored to
> P-TrustworthySignal (R11, §6, Charon L2); the session-level headline reworded from a
> measurement to the ruled rule (Charon L3); the filename proxy's residual stated (§6); the owed
> re-test tied to `#3732` case 1. Revision 5 after Warden's review of Forge's revision-4 build at
> `2dccf08`: the accepted-shape clause was a deny-list in disguise, and Warden found three inputs
> it accepts that Claude Code 2.1.284 reads differently (unverified) (H1 `*`, H2 an indented continuation line, H3 `---` inside a
> value). Replaced by a closed grammar over the whole frontmatter block (R11), with a second
> refusal text for block-wide failures; the derivation branches in the preload evaluation that
> returned without a finding are locked as refusals (R11, Warden N3); two residuals are named —
> Claude Code's tool-name alias map (`Task` → `Agent`, Warden N2) and a free-text value that breaks
> Claude Code's YAML parse (`#3740`); Warden's Q4 test gaps close in R11 and R17. Revision 6
> after Warden's final review of the revision-5 build at `190c620` met the stop condition —
> the closed line grammar accepts three inputs Claude Code 2.1.284 reads differently (typed
> scalars, a lone CR, a multi-line quoted non-roster value; §1.9) — and Peter's rulings of
> 2026-09-29 (brain activities 5802 and 5816 on `#3716`): the block is parsed with a real YAML
> library, `yaml-rust2` pinned `=0.13.0`, and every value must be a string or a sequence of
> strings, with the line grammar staying on top (R11, R21); a session-start check closes the
> filename proxy's fail-open by mechanism (R19, R20); `#3740` and Warden N2 are relabelled
> parked, N2 with a mechanical tripwire (R11, §6); the correspondence argument is restated on
> what it now rests on, with every Claude Code and Bun fact labelled unverified (R11,
> Charon P1, V1); the live positive control's guard is keyed on a parsed record and a seeded
> control proves the reader ran (R11, R17, Warden Q4). Superseded readings are kept in §1.5,
> §1.6, §1.7, §1.8 and §1.9 with the reason each lost. Authored in applied (decide-and-lock)
> mode.
> **Amended 2026-09-29, revision 4 unchanged.** Six points the revision-4 text left
> underdetermined, found by Forge implementing it at `2dccf08`, are closed in R11, R12 and R17 and
> listed at the end of §1.7: a `[` or `]` outside the one enclosing pair refuses; an empty roster
> refuses for all three keys; the first offending file is first in byte order of its repo-relative
> path and the first key in the order `tools`, `skills`, `disallowedTools`; the live positive
> control pins no count; a `no-live-cover` line that follows a dropped entry is expected; agent
> definitions are read only when some record carries a `kind = "skill"` entry. Each confirms the
> behaviour the implementation chose; none reverses one.
> **Amended 2026-09-29, revision 5 unchanged.** Four points the revision-5 text left
> contradictory or silent, found by Forge implementing it at `190c620`, are closed in R11 and
> R17 and listed at the end of §1.8: a CRLF file refuses as `line 1`, not `no closing fence` —
> predicate 1 as written, with no tolerance for a CR on the opening fence (this one REVERSES the
> build, which tolerated `---` followed by CR on line 1 to match the criterion; one arm and two
> tests change); the fences are checked before any line, so a block with no closing fence
> refuses as `no closing fence` even when an earlier line would also fail; the derivation
> branches are checked in the order no `path` (returns), no `actors` (refuses), no skill name
> (refuses); and §1.8's "every rev-4 refusal text is unchanged" is scoped to the spec's own
> rev-4 criteria, naming the one shape outside them that changed.
> **Amended 2026-09-29, revision 6 unchanged.** Seven points the revision-6 text got wrong or
> left silent, found by Forge implementing it at `c209d75`, are closed in R11, R19, R20 and R21
> and listed at the end of §1.9: the column-0 multi-line quoted block is a `ScanError` to
> `yaml-rust2` `0.13.0`, not a folded string, so layer-2 rule 5 is reachable only through the
> seam with an indented continuation (this one REVERSES the rev-6 seam criterion's input; the
> outcome on every fixture is unchanged); a parsed key beyond the line keys locates at the line
> after the last block line; R19's remedy sentence carried an apostrophe outside its own
> charset; R19's stdin reader is bounded by a helper thread and a 1 MiB cap; R20's `-v`
> evidence clause is dropped for the seeded red in `scripts/test-check-hooks.py`; the
> reserved-token rule's placement after rule 1 is stated in one place; R21's expected
> `cargo deny` warnings name `hashlink 0.12.2` and a second `foldhash`. Each confirms the
> behaviour the implementation chose; the rule-5 seam input is the only criterion whose
> expected input changes, and it changes to what the build already tests.
> **Amended 2026-09-29, revision 6 unchanged — after the final reviews.** Warden approved the
> build at `c209d75` with conditions and Charon found the spec at `1823080` conforming with
> concerns (both condensed in
> the `review-rounds-2026-09-29` review record (not in this repository); Warden's
> final findings are its round E, persisted at `92498a3`).
> Closed in R11, R17, R19, R21, §2, §3 and §6, and listed at the end of §1.9: layer-1
> predicate 7 becomes a positive rule — a non-roster value's first byte is a letter — and
> predicate 6 widens from CR to every C0 control byte but TAB, plus `0x7F` (Warden F1: Bun
> resolves `+0x1F` and `0x8000000000000000` to numbers where the crate leaves strings, and a
> NUL is end of input to the crate and a parse error to Bun); a new predicate 8 refuses a key
> whose normalised form is a roster key (Warden, Claude Code's key normalising); a new layer-2
> rule 6 refuses a `name` that is not the filename stem (Warden F3); `tool:Read`, `tool:Write`
> and `tool:Edit` actor specs fail `malformed-record` as auto-granted names (Warden F2: a
> `memory:` line grants those three), which REVERSES the rev-6 `tool:Read` criterion and moves
> the S-REC-14 fixture family from `Read`/`Write` to `Bash`/`Glob`; a black-box test for the
> panic hook through a closed stdout, and S-AGT-6 holds stdin open (Warden F5, F6); §1.6's
> "Replaced by:" line restored to revision 3's own text — the previous amendment claimed both
> places and restored one (Charon F1); R21 carries the maintenance assessment and cites the
> persisted evaluation (Charon F3); the rest of the alias map is parked on `#3732` case 7, run
> on a CLI version change (Charon F4); the two Claude Code facts in `RECORD-FORMAT.md` outside
> the read-not-run sentence carry the label (Charon F5); the Pixel/Wyrd prerequisite is past
> tense (Charon F6); the tripwire-timing citation is P-Defer's timing axis, not DF1 (Charon
> F7); `#3740`'s cadence successor is recorded open in §3, not ruled. Every Claude Code and
> Bun fact Warden's final review added is unverified (Claude Code 2.1.284; Bun 1.4.2), not
> run.
> **Amended 2026-09-29, revision 6 unchanged — one point after Forge's build of the final
> amendments at `9e0f3c2`.** The previous amendment placed rule 6 in layer 2 and left the
> reconciliation seam's criterion (c) expecting `Ok` from "the layer-2 function" on a block
> with no `name` key; both cannot hold if that function applies rule 6. Ruled in R11 and
> listed at the end of §1.9: rule 6 stays layer-2 rule 6, but the function the seam tests
> call runs rules 1–5 over the block and returns the `name` text; the per-file reader, which
> holds the filename stem, applies rule 6 over that text. This confirms the split Forge
> built; no criterion's input or outcome changes, and one criterion is added under the
> rule-6 block to pin the seam's inputs.
> **Amended 2026-09-29, revision 6 unchanged — final text fixes before landing.** Peter ruled
> the cadence successor (brain activity 5882): every park on the routing-batch-close cadence
> — `#3740`, §3's opt-out-polarity park, the record's `agent-verify-skill` entry — switches to
> each canon-item approval commit once the twelve loaded rules are routed, and §3's open
> question is closed as ruled; `agent-verify-skill` is tracked by `#3524`, not `#3716`. The
> CLI-version re-run is noticed by `puck upstream drift` (`#3336`), not by `#3550`, which is
> unbuilt (Charon N1); the auto-grant refusal quotes P-SecurityLayered's statement (Charon N3);
> Warden's final findings are persisted as round E (Charon N4); S-AGT-8's "late" is
> "after the notice is printed, or never" (Warden, Low). Details at the end of §1.9.
> **Reader:** Forge or Bolt, arriving cold. The record format is normative at
> `plugin-public/canon/RECORD-FORMAT.md`; the first record is in
> `plugin-public/canon/principles/P-VerifyInheritedState.md`.
> **Landed with:** the record and the deletion of the standalone rule, in one change
> (P-TrustworthySignal: the reconciliation check ships in the same change as the enumeration it
> gates). This file lives at `docs/specs/canon-check-records.md` — it was drafted as working
> material during task `#3716` and moved to its durable home at landing, per that task's N2.
> **Frame:** none authored — the format definition, ruling 5 and the dispatch's constraints
> (opt-in per item, under `just ci`, fails closed, names the unresolved path, seeded-violation
> test, positive control) bound the option space.

## 0. Purpose

An implementation record is a second source of truth about where a canon clause is enforced or
carried. Unchecked, it overstates coverage the moment a file moves, a hook's sentence is edited, a
skill is un-preloaded, or a clause's sentence is cut from the always-loaded rule while the heading
above it stays. This check makes every path, anchor, status and coverage claim in every record
true against the tree, or fails `just ci` naming what is not.

**Language: Rust, as a `puck` subcommand.** The canon statement reader (`libs/canon-decisions-core`)
and the sibling gates (`cmd/check-scratch-clean`, `cmd/check-payload-links`) are Rust and carry the
fail-closed discovery idiom, and the record's parser (`toml 0.8`) is a workspace dependency, so a
Python check would need a second statement parser and a second copy of the discovery posture.
*Anchors: P-RustDefault — "Use Rust for anything the workspace builds and runs"; CLAUDE.md D16 —
one binary, each CLI a subcommand.*

## 1. Requirements

- **R1.** The tool SHALL be invoked as `puck canon check-records --canon-root <dir> --repo-root
  <dir> --min-records <n>`, all three required, none derived from the working directory. *Anchors:
  `check-payload-links` precedent — a caller states which tree it validates; P-CheckCoversTheClaim
  — the range is stated before the conclusion.*
  - [ ] `puck canon check-records` with any of the three flags absent exits 2 and prints a usage
    error naming the missing flag.
  - [ ] `puck canon --help` lists `check-records` alongside `render`.

- **R2.** Discovery SHALL range over every `*.md` file under `--canon-root`, recursively, skipping
  any directory whose name begins with `.`, and SHALL refuse (exit 2, `refused: no canon files
  under <canon-root>`) when that population is empty. *Anchors: P-TrustworthySignal — a gate that
  ranges over nothing cannot fail; `canon-decisions-core`'s dot-directory rule, reused.*
  - [ ] Against a `--canon-root` containing only `.hidden/P-X.md`, the tool exits 2 with the
    `refused:` line.
  - [ ] Against `plugin-public/canon` on this branch, the population in the final `ok:` line is at
    least what `find plugin-public/canon -name '*.md' -not -path '*/.*' | wc -l` returns.

- **R3.** A canon file is IN SCOPE if and only if it contains at least one fenced code block whose
  info string begins with `toml`. A file with none is skipped silently and counts only toward the
  population. *Anchors: dispatch constraint "opt-in per item"; `#3463` — a day-one red over 46
  record-less files is the failure this avoids.*
  - [ ] A `--canon-root` holding one file with a valid record and forty with none exits 0 and
    prints `ok: 1 record(s) over 41 canon file(s)`.
  - [ ] A file whose only fenced block is ```` ```yaml ```` is not in scope: exit 0, 0 records over
    1 file.

- **R4.** An in-scope file SHALL carry exactly one `toml` block with info string exactly
  `toml implementation`; otherwise the file FAILS with reason `malformed-block`. *Anchors:
  P-GuaranteeByMechanism — a control fails closed; RECORD-FORMAT.md.*
  - [ ] Two ```` ```toml implementation ```` blocks in one file → `FAIL <file> - malformed-block: 2
    toml block(s)`, exit 1.
  - [ ] One block with info string ```` ```toml ```` → `FAIL <file> - malformed-block`, exit 1, so a
    mangled info string cannot silently opt the file out.

- **R5.** The block SHALL parse as TOML with the schema in `RECORD-FORMAT.md`; any parse error,
  unknown key (at any level, including inside `covers`, `reaches` and `step`), missing required
  key, enum value outside its set, or entry with no `covers` and no `reaches` edge SHALL FAIL the
  file with reason `malformed-record` naming the key or line. `schema` SHALL equal `1`. For
  `kind = "skill"`, the skill name is the last component of the parent directory of `path`, and a
  `path` whose parent has no such component — no directory at all, or a component that is `.` or
  `..` — SHALL FAIL with reason `malformed-record` naming the path; the entry is malformed under
  every declared status, and R11 is never evaluated for it. *Anchors: P-SecurityLayered — a
  control is software and fails closed; V-Simplicity — one schema version, no migration
  machinery until a second exists. The nameless-skill case is `malformed-record` rather than
  `skill-preload` because `skill-preload` names a contradiction between a declared and a
  computed status, and a skill with no name has no computation to contradict — under that reason
  a `parked` declaration would pass with nothing checked (Warden P1, re-review of revision 3).*
  - [ ] An entry carrying `covered = true` → `FAIL <file> <impl-id> malformed-record: unknown key
    covered`, exit 1.
  - [ ] An entry carrying the round-1 `covers = ["c1"]` array-of-strings form → `malformed-record`,
    exit 1 (the edge form is an array of tables).
  - [ ] `schema = 2` → `FAIL <file> - malformed-record: schema 2`, exit 1.
  - [ ] `status = "build"` → `FAIL <file> <impl-id> malformed-record: status`, exit 1.
  - [ ] An entry with neither `[[implementation.covers]]` nor `[[implementation.reaches]]` →
    `malformed-record: no edges`, exit 1.
  - [ ] A `kind = "skill"` entry with `path = "SKILL.md"` (the fixture places a real `SKILL.md` at
    `--repo-root`), declared `parked` with `tracked-by` and `cadence` present → `FAIL <file>
    <impl-id> malformed-record: path SKILL.md names no skill`, exit 1. The same entry declared
    `live` → the same line, exit 1, and no `skill-preload` line.
  - [ ] The same with `path = "./SKILL.md"` → the same `malformed-record` line, exit 1.
  - [ ] The same with `path = "plugin-public/skills/a-skill/SKILL.md"` (the fixture creates it)
    → no `malformed-record` line; the skill name computed is `a-skill`.

- **R6.** Clause ids SHALL match `^c[0-9]+$` and implementation ids `^[a-z0-9][a-z0-9-]*$`; a
  duplicate of either, or an edge whose `clause` names no clause, SHALL FAIL with reason `bad-id`.
  *Anchors: P-AgentPrimarySource — stable identifiers; RECORD-FORMAT.md "Clause ids".*
  - [ ] Two clauses with `id = "c1"` → `FAIL <file> c1 bad-id: duplicate`, exit 1.
  - [ ] An edge with `clause = "c9"` and no clause `c9` → `FAIL <file> <impl-id> bad-id: c9`, exit 1
    — this is the failure a retired id produces until its edges are re-pointed.

- **R7.** Each clause's `text`, after collapsing every run of ASCII whitespace to one space and
  trimming, SHALL be a substring of the file's own `statement` normalized the same way; otherwise
  the clause FAILS with reason `clause-not-in-statement`. The statement SHALL be read with
  `canon-decisions-core`'s block-scalar reader, exposed for this purpose WITHOUT the
  `last-reviewed` gate. *Anchors: P-PreserveDecisionSpace — verify that a stated rule and the tool
  named as its mechanism agree; P-CheckCoversTheClaim — key the check on the shipping statement,
  not the body.*
  - [ ] Changing one word of the statement sentence `c5` quotes → `FAIL <file> c5
    clause-not-in-statement`, exit 1.
  - [ ] A record on an item with `last-reviewed: null` and correct clause texts exits 0.
  - [ ] `libs/canon-decisions-core` exposes a public function returning one file's statement
    without checking review status; `collect()`'s fail-closed-on-unreviewed behaviour is unchanged
    (its existing tests still pass).

- **R8.** Each `path` (entry `path` and `step.path`) SHALL be relative, contain no `..`
  component, resolve to a regular file whose canonical path is under the canonical `--repo-root`,
  and otherwise FAIL with reason `path-unresolved` **naming the path**. *Anchors: dispatch
  constraint "names the unresolved path"; `filepath-anchors` — a path that no longer resolves must
  break visibly.*
  - [ ] `path = "plugin-public/hooks/task-loadd"` → `FAIL <file> task-load-task-row-cue
    path-unresolved: plugin-public/hooks/task-loadd`, exit 1.
  - [ ] `path = "../<sibling-file-that-exists>"` → `FAIL … path-unresolved: ../<sibling>`, exit 1 —
    the fixture places a real file one level above `--repo-root` so the failure is the `..` rule,
    not a missing file.
  - [ ] A symlink inside the repo pointing outside it → `path-unresolved`, exit 1.

- **R9.** Each edge's `anchor` SHALL be a non-empty string, and SHALL be found in the file at the
  entry's `path` after both sides have every run of ASCII whitespace bytes (space, tab, CR, LF)
  collapsed to one space; bytes are otherwise compared exactly, with no decoding. A miss FAILS
  with reason `anchor-not-found` naming the implementation id, the clause and the path. *Anchors:
  P-CheckCoversTheClaim — identity on a hit: a path that resolves proves the file exists, an anchor
  keyed on the clause proves the clause's sentence is still in it; RECORD-FORMAT.md "Anchors".*
  - [ ] Appending one character to the `activate-cache-postcheck` anchor → `FAIL <file>
    activate-cache-postcheck c1 anchor-not-found: scripts/activate_verify.py`, exit 1.
  - [ ] Deleting the sentence "Check state against the live system; check a rule or a decision
    against the source that holds it." from `puck-resident.md` while leaving the `**3.` heading →
    `FAIL … resident-rule-3 c3 anchor-not-found: plugin-public/rules/puck-resident.md`, exit 1.
  - [ ] Re-wrapping that sentence across different line breaks → exit 0.
  - [ ] An `anchor = ""` → `malformed-record` (R5), not `anchor-not-found`.

- **R10.** Status SHALL carry its required fields: `live` and `wire` require `path`; `parked`
  requires `tracked-by` matching `^#[0-9]+$` and a non-empty `cadence`. Violations FAIL with
  reason `status-fields`. *Anchors: P-Defer — a deferral names what fires it, and a parked item
  names its cadence; RECORD-FORMAT.md "Two axes, one status".*
  - [ ] `status = "parked"` without `cadence` → `FAIL … status-fields: parked needs cadence`,
    exit 1.
  - [ ] `status = "live"` without `path` → `FAIL … status-fields: live needs path`, exit 1.

- **R11.** For `kind = "skill"`, `actors` SHALL be one of `all`, `can-dispatch`, `tool:<Name>`,
  and the tool SHALL compute the actor set over every `*.md` directly under
  `plugin-public/agents/` and `plugin-private/agents/` beneath `--repo-root`, refusing (exit 2) if
  that population is empty: `all` = every file; `can-dispatch` = every file whose frontmatter
  `disallowedTools:` line does not contain `Agent`; `tool:<Name>` = every file whose `tools:` line
  lists `<Name>` OR that has no `tools:` line, minus every file whose `disallowedTools:` line
  names `<Name>`. The skill name is the last component of the parent directory of `path` (R5
  rejects a path that has none).

  **Two layers over the frontmatter; the block is the unit.** The tool SHALL read a
  definition's `tools:`, `skills:` and `disallowedTools:` values ONLY from a frontmatter block
  that BOTH layers below accept in full, and SHALL otherwise refuse with exit 2. The unit
  accepted or refused is the whole block, never one line of it. Layer 1 is the line grammar,
  over bytes. Layer 2 is a YAML parse of the block with `yaml-rust2` `0.13.0` (R21) followed by
  type rules over the parsed document. **Composition:** layer 1 runs first; when it refuses,
  layer 2 never runs, so layer 1's refusal wins whenever both would refuse; layer 2 runs only
  over a block layer 1 accepted. The element lists the actor derivation uses are read from the
  parsed document (layer 2, rule 3), never from the lines.

  **Layer 1 — the line grammar.** Lines are the file's bytes split on LF; "ASCII whitespace"
  is space, tab and CR, as in R9. **A block is accepted only if** every predicate holds:

  1. **Fences.** The file's first line is exactly `---`, and a later line exactly `---` exists;
     the first such line is the closing fence. The block is the lines strictly between them.
     Both fences are held to the same exact match: a CRLF file's first line is `---` followed
     by CR, which is not exactly `---`, so it fails this predicate at line 1 — there is no
     tolerance for a CR on the opening fence. Predicate 1 is evaluated over the file before
     predicates 2–8 are evaluated over any line, because those seven range over the block and
     the block exists only once both fences are found.
  2. **Every line is `key: value` at column 0.** Each line of the block matches
     `^[A-Za-z][A-Za-z0-9_-]*: ` followed by at least one character that is not ASCII
     whitespace. A line that begins with ASCII whitespace, a blank line, a `#` comment line, a
     `- ` item line, a `key:` with nothing after the colon, or a `key:value` with no space after
     the colon, is not `key: value` and refuses the block.
  3. **No in-block `---`.** No line of the block contains the three-byte sequence `---`.
  4. **No duplicate key.** No key — any key, not only the three roster keys — appears on more
     than one line of the block.
  5. **Roster values.** For a line whose key is `tools`, `skills` or `disallowedTools`, the value
     (everything after the single space) matches the roster grammar exactly, to the end of the
     line, with no leading or trailing whitespace: `roster := '[' list ']' | list`;
     `list := element (',' ' '? element)*`; `element := [A-Za-z][A-Za-z0-9_-]*`. So: one or more
     elements, each a name matching `^[A-Za-z][A-Za-z0-9_-]*$`, separated by a comma and an
     optional single space, wrapped in at most one enclosing `[ ]` pair. Zero elements (`[]`, or
     nothing after the colon, which predicate 2 already refuses) is outside the grammar: "none"
     is expressed by omitting the line. A definition with no line for a key is read as having no
     value for that key, as before.
  6. **No control byte.** No line of the block contains a byte in `0x00`–`0x1F` other than
     TAB (`0x09`), and none contains `0x7F`. The rule ranges over the block's lines: LF is the
     separator the lines were split on and is never inside one, and a control byte in the body
     after the closing fence is outside what the check reads. Two instances have a known
     reading on both sides. **CR (`0x0D`)**, the instance the rule was first written for: a CR
     is a line break to YAML 1.2 and to `yaml-rust2` (`src/char_traits.rs`, `is_break`:
     `'\n' || '\r'`), and lines here are split on LF only, so a line holding a CR is two YAML
     lines the grammar read as one. A CR on the opening fence already fails predicate 1 as
     `line 1`; a CR on a would-be closing fence makes that line not a fence, so it is a block
     line, and it fails predicate 3. **NUL (`0x00`)**: `yaml-rust2` `0.13.0` reads it as end
     of input (`src/char_traits.rs` lines 3–6, `is_z`: `c == '\0'`; `src/scanner.rs` line
     660, the stream-end arm of the token fetch — read by DaVinci on 2026-09-29 from the crate
     file R21 pins), so a NUL in the last block line's value truncates that value and the
     parse still succeeds with every line key present, which rule 5 cannot catch; Bun's
     parser errors on it and Claude Code 2.1.284 then loads no agent (Warden F1, unverified;
     Bun 1.4.2 source read, not run). Every other C0 byte and `0x7F` is refused
     under the same rule because no definition carries one and the two parsers' readings of
     them were not compared; an over-refusal on a shape the tree does not hold costs nothing.
  7. **A non-roster value begins with a letter.** For a line whose key is not `tools`,
     `skills` or `disallowedTools`, the first byte of the value is in `[A-Za-z]`. This is the
     positive form of what revision 6 stated as a list of nineteen refused indicator bytes,
     and it refuses strictly more: a quoted scalar (`"…"`, `'…'`), a block scalar (`|`, `>`),
     a flow collection (`[…]`, `{…}`), a tag (`!…`), an anchor or alias (`&…`, `*…`), a
     directive-looking value, a comment-only value — and every YAML 1.2 core-schema numeric
     form, which begins with a sign, a digit or a dot: `+0x1F`, `+0o17`,
     `0x8000000000000000`, `0o1000000000000000000000`, `1.0`, `3`, `-1`, `.inf`, `.nan`, and a
     prose value that happens to begin with a digit (`7 days`). A non-roster value is a
     single-line YAML plain scalar that begins with a letter and nothing else. A roster value
     is governed by predicate 5, whose one permitted bracket pair is the flow-sequence form.
     The numeric forms matter because the two parsers diverge on some of them: Bun resolves a
     signed radix integer (`+0x1F`, `+0o17`) and an integer past `i64` (`0x8000000000000000`,
     `0o1000000000000000000000`) to numbers, and Claude Code's typing then drops the value,
     while `yaml-rust2` `0.13.0` leaves each as `Yaml::String` (Warden F1, read, not run); a
     first-byte rule closes the class rather than the four named members.
  8. **No near-roster key.** No key of the block, after every `-` and `_` is removed and the
     result lowercased, equals `tools`, `skills` or `disallowedtools` unless the key is
     spelled exactly `tools`, `skills` or `disallowedTools`. So `Tools`, `tool_s`,
     `disallowed_tools`, `disallowed-tools`, `DisallowedTools` and `SKILLS` refuse. The
     Claude Code 2.1.284 has key normalising of that shape (strip `-` and `_`,
     lowercase) that does not apply to agent definitions in that version (Warden,
     unverified); today such a key is one Claude Code ignores and the check reads as absent, and
     both agree; the refusal is placed now so that the version which wires it cannot make the
     two readers disagree on a key the check has already accepted.

  The grammar is closed: everything not enumerated above refuses. In particular a `*` element,
  an `Agent(Forge, Rune)` specifier, a quoted element, a `#` comment, a `>` or `|` scalar, a
  block list, a stray or unclosed bracket, two spaces after a comma, a space before a comma or
  inside the brackets, trailing whitespace on a roster line, a `----`, a CRLF file (its first
  line is `---` followed by CR, which is not exactly `---`, so it refuses as `line 1`), a line
  holding a lone CR, a NUL or any other control byte but TAB, a `0x7F`, a non-roster value
  that begins with anything but a letter — quoted, tagged, anchored, aliased, block-scalar,
  flow-collection, signed, numeric or dotted — and a key that normalises to a roster key are
  all refused.

  **Layer 2 — the parse layer.** The block — the bytes of the lines strictly between the
  fences, each followed by LF — is parsed with `yaml_rust2::YamlLoader::load_from_str`. The
  tool SHALL refuse unless every rule holds, evaluated in this order, the first failure naming
  the refusal:

  1. **One mapping.** The call returns `Ok` with exactly one document, and that document is
     `Yaml::Hash`. An `Err(ScanError)` — a duplicate key included (`src/yaml.rs`,
     `insert_new_node`: "duplicated key in mapping") — zero documents (an empty block: zero
     lines between the fences passes layer 1 vacuously), more than one document, or a document
     of any other variant refuses.
  2. **String keys.** Every key of the mapping is `Yaml::String`, and its text is not a
     reserved token.
  3. **Roster values.** The value under each of `tools`, `skills` and `disallowedTools`, where
     the key is present, is either `Yaml::String` — the bare comma-list form; its elements are
     the text split on `,` with the one optional following space removed, which is how Claude
     Code's tool-string splitter reads a string roster — or `Yaml::Array` — the flow-sequence
     form — whose every member is `Yaml::String`. Every element, from either form, matches the
     element grammar `^[A-Za-z][A-Za-z0-9_-]*$` and is not a reserved token. Any other variant
     of the value, or of any member, refuses. The actor derivation reads its element lists from
     here.
  4. **Every other value is a string.** The value under every other key is `Yaml::String` whose
     text is not a reserved token. `Yaml::Null`, `Yaml::Boolean`, `Yaml::Integer`,
     `Yaml::Real`, `Yaml::Hash`, `Yaml::Array`, `Yaml::Alias` and `Yaml::BadValue` all refuse.
     With predicate 7 in its letter-first form, the `Yaml::Integer` and `Yaml::Real` arms are
     reachable only through the seam (R17): every core-schema number begins with a sign, a
     digit or a dot, which layer 1 refuses first. The arms stay, as rule 5 does, so that a
     regression in predicate 7 lands here rather than nowhere.
  5. **Reconciliation.** The mapping's keys, in insertion order, equal the block's line keys,
     top-down: the parser saw every line the grammar saw, and no more. Unreachable while
     predicates 2 and 7 hold — a one-line plain scalar per line is one mapping entry per line —
     and locked so that a regression in either surfaces here instead of nowhere: a value that
     swallows the lines below it parses cleanly and drops those keys from the mapping, which
     is the fail-open shape. The swallowing shape is a quoted scalar whose continuation lines
     are INDENTED (`description: "foo` / `  skills: a-skill` / `  color: bar"`), which
     predicate 2 refuses; the same three lines at column 0 do not fold under `yaml-rust2`
     `0.13.0` — its scanner raises `ScanError` "invalid indentation in quoted scalar"
     (`src/scanner.rs` line 1919: a continuation column below the value's indent, which
     `fetch_value` sets to one more than the key's column through `roll_one_col_indent`,
     lines 2364 and 2461; read by DaVinci on 2026-09-29, not run — Forge ran it), so that form
     refuses at rule 1 with the marker on the scalar's opening line.
     Rule 5 is therefore reachable only through the seam (R17), never through the binary, and
     the column-0 form is pinned at the seam as a rule-1 refusal so a crate bump that starts
     folding it announces itself (R21).
  6. **Name.** The mapping holds the key `name`, and its value's text equals the definition's
     filename stem — the filename with its `.md` suffix removed — byte for byte. A block with
     no `name` key, or whose `name` differs from the stem in any byte (case included, and the
     plugin-qualified form `puck:Puck` included), refuses. The value is already a
     `Yaml::String` under rule 4 when this rule runs. **Where it runs.** Rule 6 is the one
     layer-2 rule whose input is not the block: it needs the filename stem, which the block
     does not carry. The layer-2 function the seam tests call (R17) runs rules 1–5 over the
     block text, the line-key list and the first file line, and returns the parsed roster
     lists together with the text of the `name` value when the mapping holds one; the
     per-file reader, which holds the stem, applies rule 6 over that returned text, and is
     the only caller that does. So the seam function takes no stem, and a seam test's `Ok`
     says the block parsed, typed and reconciled — nothing about its `name`. The rule exists
     because the check has two readers of "which definition is this": R11 keys
     session-levelness on the filename `Puck.md`, and R19 keys it on the harness payload's
     `agent_type`, which Claude Code
     derives from the frontmatter `name` (plugin form `puck:<name>`; Warden F3,
     unverified). Nothing else in the tree holds the two equal — `scripts/check-frontmatter.py`
     requires that `name` exist and does not compare it to the filename — so a `Puck.md`
     whose `name` were `Lead` would be session-level to this check and `not-session-agent`
     to R19, and a `Lead.md` named `Puck` the reverse. Rule 6 makes the filename stem and the
     `name` one fact, and R19's constant `Puck` is therefore the `name` as well as the stem.

  **Reserved tokens** are the YAML 1.2 core-schema null and boolean forms: `null`, `Null`,
  `NULL`, `~`, `true`, `True`, `TRUE`, `false`, `False`, `FALSE`. They are refused by text
  wherever a scalar appears — key, value, flow-sequence member or comma-list element —
  independently of the variant the crate resolves them to. **Placement:** the reserved-token
  check is part of rules 2, 3 and 4 — it runs over the parsed document, after rule 1, and
  nowhere else; so a block the parser rejects is a `ScanError` at rule 1 and the reserved-token
  text is never consulted (`true: a` with `True: b` is one YAML key and refuses as a duplicate,
  criterion below), while a block the parser accepts has its keys checked at rule 2, its roster
  members at rule 3 and its other values at rule 4, each naming the key's line. Layer 1 holds
  no reserved-token rule: `true: a` alone passes every layer-1 predicate and refuses at rule 2.
  This is not redundant with rule 4:
  `yaml-rust2` `0.13.0` resolves only `""`, `~` and lowercase `null` to `Yaml::Null`
  (`src/yaml.rs` lines 704–707, `Yaml::from_str`; the `!!null` tag arm at lines 176–179 does
  the same), so `Null` and `NULL` arrive as `Yaml::String`, while the core schema — and Bun's
  parser, as read — resolve them to null. A comma-list element that is a reserved token is a
  string to Claude Code (its split runs after typing) and is refused all the same, because one
  rule for every position is smaller than a per-position exception for a shape no definition
  carries.

  **Aliased and auto-granted tool names in an actor spec.** `actors = "tool:Agent"` and
  `actors = "tool:Task"` FAIL the entry with reason `malformed-record: actors tool:<Name> is
  an aliased tool name`, and `actors = "tool:Read"`, `actors = "tool:Write"` and `actors =
  "tool:Edit"` FAIL it with reason `malformed-record: actors tool:<Name> is an auto-granted
  tool name` (R13's closed set is unchanged; the two details share one shape and differ in
  the word that names why). The alias case: the record cannot be evaluated until Claude Code's
  alias map is applied (§6, Warden N2), so the first record that reaches the alias residual
  fires in `just ci` instead of computing a set that omits a `tools: Task` definition. The
  auto-grant case: when a definition carries a `memory:` line and an explicit `tools:` line,
  Claude Code appends `Read`, `Write` and `Edit` to the granted tools (2.1.284, behind a
  setting; the cached harness reference
  `~/.claude/puck/upstream/docs/claude-code/sub-agents.md` line 623, "Read, Write, and Edit
  tools are automatically enabled so the subagent can manage its memory files" — Warden F2,
  not measured by a run; the reference line read by DaVinci on 2026-09-29). So the
  `tool:Edit` set Claude Code holds includes `Sage.md` and `Margin.md`, whose `tools:` lines
  omit `Edit` and whose `memory:` lines are set, while the literal derivation leaves them out
  — an omission on the side the derivation errs away from. The grant is gated on a flag the
  tree cannot see (`autoMemoryEnabled`, a user setting), so the check does not model it: it
  refuses the three specs, and the first record that names one fires in `just ci`. Every other
  `tool:<Name>` spec is evaluated literally.

  **Refusal text.** Two forms, both apparatus conditions (R15), never findings. A failure that
  is a property of a roster line — any layer-1 predicate failing on a line whose key is
  `tools`, `skills` or `disallowedTools` (its text begins with the key followed by a colon at
  column 0), or layer-2 rule 3 failing for that key — refuses with the line `refused: unparsed
  <key> in <agent-path>`, where `<key>` is `tools`, `skills` or `disallowedTools` and
  `<agent-path>` is the definition's path relative to `--repo-root`; this covers a roster line
  that is not `key: value`, that contains `---` or a control byte (a CR or a NUL included),
  that repeats a roster key, whose value is outside the roster grammar, or whose parsed value
  or member is not a string or is a reserved token. A near-roster key (`Tools:`) is not a
  roster line — its key is not spelled `tools`, `skills` or `disallowedTools` — so predicate 8
  refuses it in the frontmatter form below. Every other failure refuses with `refused:
  unparsed frontmatter in <agent-path>: <locator>`, where `<locator>` is exactly one of:
  `line <n>`, the 1-based line number in the file of the offending line — for layer 1, the
  first line of the file when it is not exactly `---`, a CRLF file included; an indented,
  blank, comment or `key:value` line; a non-roster line containing `---` or a control byte; a
  non-roster line whose value does not begin with a letter; a line whose key normalises to a
  roster key; the second occurrence of a duplicated non-roster key — for layer-2 rules 2 and
  4, the line of the offending key (a key is unique in a layer-1-accepted block, so it names
  one line); for rule 5, the first block line whose key the parser did not report,
  or — when the parser reported every line key and then more — the line after the last block
  line, which is the closing fence's line, as for a `ScanError` reported at end of input (the
  "more keys than lines" branch is unreachable while layer 1 holds, since every block line is
  one `key: value` line, and is defined so a regression lands on a stated line rather than an
  unstated one); and for an `Err(ScanError)`, the error's `Marker::line()` (1-based within the parsed block,
  `src/scanner.rs`) plus one, since block line 1 is file line 2 — which may name the closing
  fence's line when the parser reports the error at end of input; `no closing fence`; `no
  mapping` (rule 1: zero documents, more than one, or a document that is not a mapping); or
  `name is not <stem>` (rule 6: no `name` key, or a `name` whose text differs from the
  filename stem, `<stem>` being the stem — the value itself is not echoed, as the roster form
  echoes no value either, and the reader opens the file it names). The parser's own message
  (`ScanError::info`) is not part of the line: its wording is the crate's, and a criterion
  quoting it would drift with the crate. A `*.md` file directly under either agents directory
  that carries no block at all refuses as `line 1`.

  **Order.** The refusal names the first offending file and stops: files are taken in byte order
  of their path relative to `--repo-root`, so every `plugin-private/agents/` file precedes every
  `plugin-public/agents/` file and within a directory `B.md` precedes `a.md`. Within a file the
  fences are checked before any line: a file whose first line is not exactly `---` refuses as
  `line 1` whatever follows it, and a file with an opening fence and no closing fence refuses
  as `no closing fence` even when a line after the opening fence would fail predicates 2–8 —
  "first failing line" has meaning only once the block is delimited. Once both fences are
  found, the block's lines are taken top-down and the first line that fails any predicate
  names the refusal — for a duplicated key that is the second occurrence's line; which of
  predicates 2–8 fails on a given line does not change the text, since the locator is the
  line (or the key, for a roster line). Only a block every layer-1 predicate accepts reaches
  layer 2, whose rules run in their numbered order, the first failure naming the refusal;
  rule 6 runs last — applied by the per-file reader over the `name` text the layer-2
  function returned, since only the reader holds the stem — so `name is not <stem>` is
  reported only for a block that parsed, typed and reconciled. The
  byte-order choice SHALL be made over an in-memory list of the collected paths, separable
  from the directory read, so the order is testable without depending on `read_dir` order
  (criteria below).
  Agent definitions are read — and every R11 refusal, empty population and unparsed block, is
  evaluated — only when at least one in-scope record holds an entry with `kind = "skill"` that
  survived R5 and R6; a tree whose records hold no such entry never reads the agents
  directories, as R18 reads the branch only when a `wire` entry exists.

  **What agreement with Claude Code's reading rests on, and what remains.** Every Claude Code
  and Bun fact in this spec, and in `RECORD-FORMAT.md`, is UNVERIFIED: none was measured by running
  Claude Code, and Sage read Bun's YAML parser source at the nearest public tag without executing it
  (Charon V1). The behaviour of Claude Code 2.1.284 this spec assumes (unverified): the block is
  delimited by `---` lines and parsed as YAML by Bun, with one retry after quoting special-character
  values, and on a second failure the whole frontmatter is dropped; only the string members of each
  roster array are kept, a null value counts as empty, and a string roster splits on commas and
  spaces outside parentheses. Claude Code ships Bun 1.4.3, which is not a public tag; Sage read
  1.4.2, whose parser follows the YAML 1.2 core schema, so the parser's identity is inferred.

  Agreement between the check and Claude Code therefore rests on both sides parsing the same
  block as YAML, resolving plain scalars under the YAML 1.2 core schema, and checking types
  after resolution — not on a claim about the element grammar alone, which revision 5 made
  ("holds by construction") and which the typed-scalar inputs broke (§1.9). The check accepts a
  set S of blocks small enough to write down (layer 1's eight predicates and layer 2's six
  rules) and refuses every block outside S; Claude Code's behaviour on the complement of S is
  irrelevant to the check, because a shape Claude Code accepts and the check refuses is an
  over-refusal that announces itself in the run that adds it and can never make an entry
  compute live. Layer 1 shrinks the surface on which the two parsers must agree to: one-line
  plain scalars, flow sequences of one-token plain scalars, and comment stripping. On that
  surface, `yaml-rust2` `0.13.0`'s resolution (`Yaml::from_str` and `parse_f64`, `src/yaml.rs`
  lines 63–73 and 690–718, read by DaVinci on 2026-09-29 from the crate file whose SHA-256 R21
  pins) and the core schema's differ on exactly `Null` and `NULL`, which the reserved-token rule
  closes by text; on every other typed form — `~`, lowercase `null`, the six boolean spellings,
  decimal, `0o` and `0x` integers, decimal and exponent floats, and the dotted infinities and
  NaN — the two agree by comparison of the crate's arms to the core-schema patterns, a reading,
  not an execution. What remains, stated: (a) Bun 1.4.3's parser is inferred from 1.4.2;
  (b) `<<` merge keys — Bun supports them, `yaml-rust2` does not — never reach layer 2, because
  `<<` is not a key under predicate 2; (c) tags, anchors and aliases — `yaml-rust2` drops a
  custom tag and resolves an alias, and Bun's handling was not read — never reach layer 2,
  because predicate 7 refuses them on a non-roster value and predicate 5 on a roster value;
  (d) Claude Code's quoting retry accepts some blocks a strict parse refuses — a `: ` inside a
  plain-scalar description was the case in the tree until `c209d75` (criterion below) — and
  the check refuses those, an over-refusal in the safe direction; (e) Bun's
  lenient-versus-strict behaviour on edge cases the read did not cover; (f) the byte-level
  class Warden's final review named — a signed or over-`i64` radix integer, and a NUL in the
  last block line — is closed by predicates 6 and 7 rather than compared, and its effect
  before closure was over-inclusion only: a definition Claude Code loads with no agent, or
  with a nulled value, counted as an actor here, which can add a phantom actor to a set and
  never remove a loaded one; (g) Claude Code's key normalising does not apply to agent definitions
  in 2.1.284 (unverified), and predicate 8 refuses ahead of the version that wires it. What remains inside
  S is the meaning of a name, not its shape: the alias map (`Task` → `Agent`) is closed for
  the pair by the aliased actor-spec refusal above and parked for the rest of the map on
  `#3732` case 7 (§6); the `memory:` auto-grant of `Read`, `Write` and `Edit` is closed for
  the three specs by the auto-granted actor-spec refusal above, and every other name is
  evaluated literally; a free-text value that breaks Claude Code's parse now refuses here for
  the agent definitions the check reads (`#3740`, parked for the rest of its scope, §3).

  **Derivation branches refuse.** The preload evaluation for a `kind = "skill"` entry SHALL
  refuse (exit 2) — never return without a finding — when it is reached with an entry from whose
  `path` no skill name derives, with the line `refused: <impl-id> in <canon-path>: no skill name
  from <path>`, or with an entry carrying no `actors`, with the line `refused: <impl-id> in
  <canon-path>: no actors`. Both are unreachable while R5 holds, which is the point: each was a
  bare `Ok(())` in the build at `2dccf08` (`libs/canon-record-check-core/canon_record_check_core.rs`,
  the `validate_skill_preload` early returns), so a regression in R5 would have let the entry
  pass with nothing computed (Warden N3). An entry with no `path` is not in this set: for
  `parked` a missing path is legitimate (R10), and for `live`/`wire` R10 has already printed
  `status-fields`. The three conditions are checked in this order and the first that holds
  decides: no `path` — the evaluation returns without a refusal and without a finding; then no
  `actors` — refuses `no actors`; then no skill name from `path` — refuses `no skill name from
  <path>`. So an entry with no `actors` and a `path` that names no skill refuses `no actors`,
  and an entry with no `path` and no `actors` returns, because R10 has already ruled on the
  path. The order is presence before derivation: `actors` is a field the entry carries or does
  not, while the skill name is computed from a field, and a check that cannot see its inputs
  reports the missing input before it reports a derivation that could not run on it.

  The **session-level actor** is the file named `Puck.md` directly under either agents directory;
  for it a `skills:` line is never counted as evidence of loading. The entry's computed status is
  `live` when the actor set is non-empty, contains no session-level actor, and every actor's
  `skills:` line lists the skill; or when `step` is present, its path resolves (R8), its anchor is
  found (R9) and the anchor contains the skill name; otherwise not live. A declared `live` that
  computes not-live, or a declared `wire`/`parked` that computes live, FAILS with reason
  `skill-preload`. **The detail is chosen by one rule:** when the actor set contains a
  session-level actor and no step computes live, the tool prints exactly one `FAIL` line per
  session-level actor in the set, with detail `<agent-path> is session-level, only a step
  counts`, and prints NO line for any other actor in that set whether or not it lists the skill;
  when the set contains no session-level actor, it prints one `FAIL` line per actor whose
  `skills:` line does not list the skill, with detail `<agent-path> does not list <skill>`; when a
  step computes live against a declared `wire`/`parked`, the detail is `computes live via step`.
  *Anchors: brain activity 5143 on `#3524` — a skill carries a clause only if every agent
  performing the act preloads it, or a named step loads it; P-TrustworthySignal — opt-out
  polarity over the agent population, and its body's rejected-reading note, "choose the polarity
  by what an omission costs": here an omitted actor lets an entry compute live while that actor
  never loads the skill. The frontmatter grammar anchors to P-SecurityLayered — "a control is
  itself software, so it fails closed — a control that errors denies rather than passes through"
  — and to the control-integrity skill it names, rule CI2, "enumerate the permitted, deny the
  rest … a shape the author did not enumerate is denied by default, not allowed by omission",
  whose anti-example is the rev-4 clause exactly: "a guard that lists the forbidden shapes; each
  review round closes one more forbidden shape while a new unlisted shape keeps slipping
  through". The block, not the line, is the unit because the three inputs Warden found (H1–H3,
  §1.8) each change how Claude Code reads a roster line without touching that line's own
  characters. The refusal (rather than a narrowed list) is Warden M1 from the re-review of
  revision 3: a `tools:` value the reader could not parse used to yield a list that omitted the
  tool, dropping the agent out of every `tool:<Name>` set with no signal; the stray-bracket
  refusal is the same clause — `[Read` read as a bare list is one element named `[Read`, which
  lists no tool. The empty-roster refusal for all three keys anchors to V-Consistency — "if they
  differ, can I state why in one sentence?" — a per-key exception would be a mechanism for a
  shape no definition carries (grep for an empty `tools:`, `skills:` or `disallowedTools:` value
  over both agents directories, 2026-09-29: zero of thirteen, with twelve hits for the bracket
  control), and for `tools:` what the harness does with an empty list is not established from
  the tree, so the check does not guess it (P-SecurityLayered, fails closed). The two refusal
  texts anchor to V-Consistency — the same `refused: unparsed <unit> in <agent-path>` shape,
  each naming the smallest locator that identifies the offending line: a roster key is unique
  in an accepted block, so the key locates it; a non-roster failure has no unique key, so the
  line number does. The file and line order anchors to P-TrustworthySignal — "a nondeterministic
  verification signal … is root-caused and eliminated" — because directory-read order is
  unspecified and a refusal that named a different file on rerun would flip between runs; the
  in-memory list the order is chosen over anchors to P-TestableByDesign — "a specification
  answers how the behaviour is verified without booting the world, naming the observable
  behaviour and the injection seams" — because a test that creates files and reads a directory
  cannot fail deterministically when the sort is removed. The derivation-branch refusals anchor
  to P-SecurityLayered's fail-closed clause above and to control-integrity CI1 — "every error
  path reaches a deny, not just the happy path; an inability to evaluate is a deny". The
  lazy read anchors to P-CheckCoversTheClaim — "draw no conclusion wider than that range": the
  `ok:` line is a conclusion about records, and reading the agents directories when no record
  names an actor would make this gate a frontmatter linter for three keys, a claim it does not
  print — and to P-Defer DF1: the need is self-announcing, since the first `kind = "skill"`
  entry to land runs the reader in the same `just ci` that lands it. The
  session-level-only line is Peter's ruling of 2026-09-29 (brain activity 5790 on `#3716`): once
  a session-level actor is in the set, only a step can make the entry live, so a "does not list"
  line for another actor points at a fix that cannot flip the result. The session-level clause
  rests on a TEST Puck ran and Peter relayed on 2026-08-18 ("the preload won't work since puck is
  a session agent") — a measurement, not a ruling of Peter's; the record is not located, and the
  re-test by observation is owed to `#3732` (the CLI-version re-run suite), case 1, which runs
  when `puck upstream drift` (`#3336`, registered in `plugin-public/hooks/hooks.json`) notices
  a CLI version change — a notice of the version, not a detector of the behaviour, which
  nothing in the tree detects (`#3550` is open and unbuilt). Peter ruled "only a named step counts" on
  2026-09-28 on that basis. `Puck.md` is identified by filename because the wiring that makes it
  session-level (`"agent"` in a user-level settings file) is outside the repository, and the
  check must compute the same answer from the tree alone on every machine; the session where
  that wiring names another agent is caught by R19 at session start, not here. The parse layer
  is Peter's ruling of 2026-09-29 (brain activity 5816 on `#3716`): parse with a real YAML
  library now, every value a string or a sequence of strings, the line grammar on top; it
  anchors to P-SecurityLayered's fail-closed clause above and to control-integrity CI4 —
  "validate structured input against a field/value allow-list, not mere well-formedness … a
  well-formedness check (it parses) that lets a typo'd field silently fork the value it was
  meant to feed" — which is the typed-scalar failure exactly: a block that parses, with a
  member Claude Code drops as a non-string. The duplicate-key refusal is a deliberate
  divergence from Claude Code, which keeps the last value: P-TrustworthySignal — "a signal
  means what it reports" — a key with two values reports either, and P-SecurityLayered's
  fail-closed clause resolves the ambiguity by refusing rather than by choosing a winner the
  author may not have intended. The CR predicate anchors to V-Consistency — the one-sentence
  reason: a line break the grammar does not split on is a line the grammar did not see, which
  is why a CRLF fence already refuses; refusing every CR in the block is the same rule at every
  line. The plain-scalar predicate anchors to P-CheckCoversTheClaim — "draw no conclusion wider
  than that range": the correspondence claim is made only over one-line plain scalars and
  flow sequences of them, so the grammar admits only those — and to V-Simplicity: the
  alternative, accepting quoted, tagged, anchored and block-scalar values and arguing that two
  parsers, one unrun, agree on escapes, folding, tags and aliases, is the larger mechanism.
  The reserved-token rule anchors to V-Simplicity — one rule for every position over a
  per-position exception for a shape no definition carries (zero of thirteen, 2026-09-29). The
  reconciliation rule anchors to P-TrustworthySignal — "an enumeration that gates what runs
  ships its reconciliation check … computed reality against the declared list". The
  composition order — layer 1 before layer 2 — anchors to P-SecurityLayered's "layers compose"
  and to V-Consistency: the cheaper layer delimits the block and carries the locators the
  reader triages by, so the dependency sees only bytes the grammar already accepted, and every
  refusal keeps the two texts revision 4 and 5 fixed. The `no mapping` locator anchors to
  V-Consistency — the smallest locator that identifies the failure, as `no closing fence`
  does. The letter-first form of predicate 7 anchors to control-integrity CI2 above —
  "enumerate the permitted, deny the rest" — where revision 6's nineteen-byte indicator list
  was the deny-list shape once more (Warden F1 found the four numeric members it missed), and
  to P-CheckCoversTheClaim — the correspondence claim ranges over plain scalars that begin with
  a letter, which is where the two parsers' readings were compared, and the grammar admits no
  wider. The widening of predicate 6 from CR to every control byte anchors to V-Consistency —
  one rule for the byte class, with CR and NUL as its two instances with a read on both sides,
  rather than two predicates for two bytes — and to P-CheckCoversTheClaim: the other C0 bytes
  were not compared, so the check refuses them instead of claiming agreement it did not
  establish. Predicate 8 anchors to P-Defer's timing axis — "fire the trip-wire at the last
  point the option is still cheap to exercise, not at the point the absence finally hurts":
  the normalising exists and does not yet apply to agent definitions, and one string compare now is cheaper than
  discovering, after the version that wires it, which accepted key Claude Code began to read
  — and to V-Simplicity, since a refusal is smaller than a second normalising reader. Rule 6
  anchors to P-CheckCoversTheClaim — "a lookup that resolves proves something exists under
  that key, never that it is the thing the key was meant to name; check identity on a hit":
  the filename `Puck.md` resolving proves a file, and rule 6 is the identity check that it is
  the definition whose `name` the harness reports — and to P-TrustworthySignal, since two
  readers keyed on two fields that nothing holds equal are a signal that could mean either.
  The aliased and auto-granted actor-spec refusals anchor to P-Defer's timing axis — "fire the
  trip-wire at the last point the option is still cheap to exercise": a record naming
  `tool:Agent`, `tool:Task`, `tool:Read`, `tool:Write` or `tool:Edit` is the first moment the
  alias map or the memory grant can change a result, and one string compare fires there — and
  the auto-grant refusal also to P-TrustworthySignal's rejected-reading note above: modelling
  the grant would key the set on a user setting the tree cannot see, and omitting it leaves
  `Sage.md` and `Margin.md` out of `tool:Edit` while Claude Code holds them in, which is the
  omission the derivation errs away from. The labelling of every Claude Code and Bun fact as unverified
  anchors to P-VerifyInheritedState — "label a claim unverified only after a named attempt to
  verify it failed, and say what you tried": Sage's attempt to run the behaviour directly
  failed, and that is the attempt.*
  - [ ] On this branch, `agent-verify-skill` with `actors = "can-dispatch"` computes the actor set
    `{plugin-public/agents/Puck.md}` (the only definition with no `disallowedTools: [Agent]`) and,
    declared `parked`, passes.
  - [ ] The same entry declared `live` → `FAIL <file> agent-verify-skill skill-preload:
    plugin-public/agents/Puck.md is session-level, only a step counts`, exit 1.
  - [ ] Adding `agent-verify` to `Puck.md`'s `skills:` line (creating one) changes nothing for
    this entry: declared `parked` still passes; declared `live` still fails with the
    session-level detail above.
  - [ ] Adding `agent-verify` to Forge, Rune, Bolt and Glitch's `skills:` lines changes nothing
    for this entry (they are not in the computed set): still passes as `parked`.
  - [ ] With `step = { path = "plugin-public/agents/Puck.md", anchor = "<sentence naming
    agent-verify>" }` present and found, the entry declared `parked` → `FAIL … skill-preload:
    computes live via step`, exit 1; declared `live` → passes.
  - [ ] A fixture whose actor set is `{Puck.md, Forge.md}` (`actors = "all"` over those two), both
    listing the skill in `skills:`, no step, declared `live` → `FAIL … skill-preload:
    plugin-public/agents/Puck.md is session-level, only a step counts`, exit 1; `Forge.md` is not
    named.
  - [ ] A fixture whose actor set is `{Puck.md, Forge.md}` (`actors = "all"` over those two),
    where `Forge.md` does NOT list the skill in `skills:`, no step, declared `live` → stdout
    carries exactly one `FAIL` line, `FAIL <file> <impl-id> skill-preload:
    plugin-public/agents/Puck.md is session-level, only a step counts`, exit 1; no line contains
    `Forge.md` (the test asserts the count of `FAIL` lines is 1).
  - [ ] A fixture with `A.md` (`tools: Bash`, `skills: [a-skill]`) and `B.md` (no `tools:` line,
    no `skills:` line), entry `actors = "tool:Bash"` declared `live` → `FAIL … skill-preload:
    plugin-public/agents/B.md does not list a-skill`, exit 1. (Revision 6 wrote this family
    on `tool:Read`; `tool:Read` is now an auto-granted name and fails `malformed-record`
    before any definition is read, so the fixture family uses `Bash` and `Glob`, two names
    neither the alias map nor the memory grant touches. Every seeded roster line below keeps
    its `Read`/`Write` text where it is refused for shape, since the element names are not
    what those criteria test.)
  - [ ] The same fixture with `disallowedTools: [Bash]` added to `B.md` → exit 0 (B leaves the
    set).
  - [ ] The same fixture with `tools: Glob` on `B.md` (a `tools:` line that omits `Bash`) →
    exit 0 (B is not in the set).
  - [ ] The same fixture with `tools: [Bash, Glob]` on `B.md` and `tools: Bash, Glob` on `A.md`
    → both are in the `tool:Bash` set and both in the `tool:Glob` set (a bracketed and a bare
    list parse to the same elements): the entry declared `live` → one `FAIL … B.md does not list
    a-skill` line, exit 1.
  - [ ] Each of the following on `B.md`, with the entry declared `live`, → exit 2 and the single
    line `refused: unparsed tools in plugin-public/agents/B.md`, with no `FAIL` line and no `ok:`
    line on stdout:
    - `tools:` followed on the next line by `  - Read` (a block list);
    - `tools:` with nothing after the colon (a bare key);
    - `tools: Read, Write # and Edit` (a trailing comment);
    - `tools: >` (a folded scalar) and, separately, `tools: |` (a literal scalar), each followed
      by an indented `Read` line;
    - `tools: Read, Agent(Forge, Rune)` (a specifier containing a comma);
    - `tools: []` (zero elements);
    - `tools: "Read", Write` (a quoted element);
    - `tools: Read, Write` appearing twice in the same frontmatter block;
    - `tools: [Read, Write` (no closing bracket), `tools: Read]`, `tools: Read, [Write]` and
      `tools: [Read], Write` (a bracket that is not the enclosing pair, or a closing bracket
      that is not last).
  - [ ] `skills:` and `disallowedTools:` are refused by the same rule: `skills:` followed by
    `  - a-skill` → `refused: unparsed skills in plugin-public/agents/A.md`, exit 2;
    `disallowedTools: Agent # keep` → `refused: unparsed disallowedTools in
    plugin-public/agents/B.md`, exit 2.
  - [ ] An empty roster refuses on every key: `skills: []` → `refused: unparsed skills in …`,
    exit 2; `disallowedTools: []` and `disallowedTools:` with nothing after the colon →
    `refused: unparsed disallowedTools in …`, exit 2. The same definitions with the line
    deleted → the key reads as absent and the run proceeds.
  - [ ] A fixture with an unparseable `tools:` in both `plugin-public/agents/A.md` and
    `plugin-private/agents/Z.md`, the fixture creating `A.md` before `Z.md` → the single refusal
    names `plugin-private/agents/Z.md`. A fixture whose `B.md` carries, in this line order, a
    parseable `tools:`, then `skills: [a-skill, *]`, then `disallowedTools: Agent # keep` → the
    refusal names `skills`; the same three lines with `disallowedTools` moved above `skills` →
    the refusal names `disallowedTools` (line order, not key order).
  - [ ] `libs/canon-record-check-core` has a unit test that passes the collected definition
    paths as an in-memory list in non-byte order — `plugin-public/agents/A.md`,
    `plugin-private/agents/Z.md`, `plugin-public/agents/b.md`, `plugin-public/agents/B.md` — to
    the function that chooses the first offending definition, and asserts
    `plugin-private/agents/Z.md`; with the sort removed the test fails on every run, because
    the list, not a directory, is the input.
  - [ ] **H1, seeded on each key.** On `B.md` with the entry declared `live`: `tools: Read, *`
    → exit 2, `refused: unparsed tools in plugin-public/agents/B.md`; `disallowedTools: Agent,
    *` → `refused: unparsed disallowedTools in …`; `skills: [a-skill, *]` → `refused: unparsed
    skills in …`. In each case no `FAIL` line and no `ok:` line on stdout. (Claude Code reads
    `*` as "all", or for `disallowedTools` as "none": `disallowedTools: Agent, *` drops every
    deny so the agent can dispatch, while a reader that took `Agent` literally would remove it
    from `can-dispatch`, the actor spec the parked `agent-verify-skill` entry uses.)
  - [ ] **H2, seeded.** `B.md` with `tools: Read, Write, Edit, Glob, Grep` followed by the line
    `  Bash, Skill` (two leading spaces, no `- `) → exit 2, `refused: unparsed frontmatter in
    plugin-public/agents/B.md: line 4` (the block being `name: B` on line 2, `tools:` on line 3,
    the continuation on line 4). (YAML
    folds the two lines into one string and Claude Code grants all seven tools; a reader that
    took the first line alone would read five and drop the agent from `tool:Bash` and
    `tool:Skill`.)
  - [ ] **H3, seeded.** `B.md` with `description: A --- B` on line 3 and `skills: [a-skill]` on
    line 4 → exit 2, `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3`. The
    same with `tools: Read --- Write` → `refused: unparsed tools in …` (the `---` is on a roster
    line, so the key form names it). (Claude Code's fence regex ends the block at the mid-line
    `---`, so keys after it never reach Claude Code — all tools, no skills, no denies — while a
    reader that closed only on an exact `---` line would still count the `skills:` line.)
  - [ ] Each of the following on `B.md` → exit 2 and `refused: unparsed frontmatter in
    plugin-public/agents/B.md: <locator>` with the locator stated: a file whose first line is
    `name: B` (no opening fence) → `line 1`; a block with no second `---` line → `no closing
    fence`; a blank line as line 3 of the file → `line 3`; `# comment` as line 3 → `line 3`;
    `color:red` (no space) as line 3 → `line 3`; `name: B` on line 2 and again on line 4 →
    `line 4`; a CRLF file (every line ending in CR then LF, its first line `---` followed by
    CR) → `line 1`.
  - [ ] **Fences before lines.** `B.md` whose lines are `---`, `name: B`, `  indented` (two
    leading spaces) and then end of file, with no second `---` → `refused: unparsed frontmatter
    in plugin-public/agents/B.md: no closing fence`, exit 2, not `line 3`.
  - [ ] **A roster line inside the grammar followed by an indented item.** `B.md` with
    `tools: Read` as line 4 followed by `  - Write` as line 5 → `refused: unparsed frontmatter
    in plugin-public/agents/B.md: line 5`, exit 2: the roster line passes every predicate on
    its own, so the indented line is the first that fails, and it is not a roster line.
    (Under revision 4 this shape refused as `unparsed tools`; see §1.8.)
  - [ ] `tools: Read` appearing twice → `refused: unparsed tools in …` (a roster key repeated
    keeps the key form, as in revision 4).
  - [ ] **Two session-level actors.** A fixture with `plugin-public/agents/Puck.md` and
    `plugin-private/agents/Puck.md`, both with `skills: [a-skill]`, entry `actors = "all"`
    declared `live`, no step → exit 1 and exactly two `FAIL` lines, in this order: `FAIL <file>
    <impl-id> skill-preload: plugin-private/agents/Puck.md is session-level, only a step counts`
    then the same for `plugin-public/agents/Puck.md`; the test asserts the `FAIL`-line count is
    2.
  - [ ] **Derivation branches (N3).** `libs/canon-record-check-core` has a unit test that
    constructs a validated `kind = "skill"` implementation directly — bypassing R5 — with
    `path = "SKILL.md"` and calls the preload validator; the call returns `Err` whose text is
    `<impl-id> in <canon-path>: no skill name from SKILL.md`. A second test with `actors` absent
    returns `Err` with text `<impl-id> in <canon-path>: no actors`. Neither returns `Ok(())`.
    A third test with `actors` absent AND `path = "SKILL.md"` returns `Err` with text
    `<impl-id> in <canon-path>: no actors` — presence before derivation. A fourth with `path`
    absent and `actors` absent returns `Ok(())` and records no finding (R10 has ruled on the
    path).
  - [ ] **Live positive control.** Against this branch's `plugin-public/agents/` and
    `plugin-private/agents/`, the tool prints no `refused: unparsed` line. **This was false
    on the branch at `c582d29` and was a prerequisite the landing change carried — the two
    descriptions named below lost their `: ` at `c209d75`, where the control holds:** measured
    2026-09-29 over the thirteen definitions (99 frontmatter lines) with a YAML 1.2 parser
    (`ruamel.yaml`, core schema, under `uv`) plus a transcription of `yaml-rust2` `0.13.0`'s
    `Yaml::from_str` and `parse_f64` applied to every scalar — the crate itself was not
    compiled — eleven definitions pass both layers, and `plugin-public/agents/Pixel.md` and
    `plugin-public/agents/Wyrd.md` refused at layer 2 rule 1 ("mapping values are not allowed
    here"; `yaml-rust2` raises the same class at `src/scanner.rs` line 2378), because each
    `description:` contained a `: ` sequence (`builds from: layout` and `the spec: that is`),
    which YAML 1.2 reads as a nested mapping inside a plain scalar and Claude Code accepts
    only through its quoting retry. The same instrument fired on twenty seeded inputs (every
    layer-1 predicate, every layer-2 rule, the reserved tokens, a lone CR, a CRLF file, H1) and
    accepted three controls (`color: yes`, `tools: inf`, a clean block). Those two
    descriptions lost their `: ` at `c209d75`, in the same change as the revision-6 build, as
    R16 required. The four rules this amendment adds were measured over the same thirteen
    definitions on 2026-09-29 by DaVinci (a script over the 66 non-roster lines and 13 `name`
    values: every non-roster value begins with a letter, no block line holds a C0 byte other
    than TAB or a `0x7F`, every `name` equals its filename stem, and no key normalises to a
    roster key; the same script fired on fifteen seeded inputs — one per shape in the
    criteria above — and accepted two controls, a TAB and a clean block). The test asserts no
    `refused: unparsed` line, a non-empty definition population, and — through a public
    function of `libs/canon-record-check-core` that returns the parsed implementation entries
    of the in-scope records under a canon root, exposed for this purpose — that at least one
    entry with `kind = "skill"` survived R5 and R6 under the canon root it runs against (today
    `agent-verify-skill`), so the control cannot pass without the reader running. The guard is
    keyed on a parsed record, never on a substring of any file: `RECORD-FORMAT.md` line 88
    contains the text `kind = "skill"` in prose and is not in scope (its fence is `text`), so
    a substring guard reads as non-vacuous while the reader never ran (Warden Q4). The test
    pins neither the count nor the shape distribution, so adding a definition inside the
    grammar does not turn it red.
  - [ ] **Seeded positive control for the reader.** A fixture whose canon root holds one real
    record with a `kind = "skill"` entry declared `parked`, and whose repo root holds a copy of
    this branch's definitions with one line `true: x` appended inside
    `plugin-public/agents/Warden.md`'s block → exit 2, `refused: unparsed frontmatter in
    plugin-public/agents/Warden.md: line <n>` where `<n>` is the appended line's number; the
    same fixture without the appended line → no `refused: unparsed` line. The pair proves the
    reader ran over that population: a reader that never opened the definitions cannot tell
    the two fixtures apart.
  - [ ] A `--repo-root` whose `plugin-public/agents/` and `plugin-private/agents/` hold no `*.md`,
    with a record carrying a `kind = "skill"` entry → exit 2, `refused: no agent definitions`.
    The same root with no `kind = "skill"` entry in any record → exit 0 and the `ok:` line.
  - [ ] A fixture with an unparseable `tools:` in `plugin-public/agents/B.md` and one record
    with no `kind = "skill"` entry → exit 0 and the `ok:` line; the same with a `kind = "skill"`
    entry added to the record → exit 2, `refused: unparsed tools in plugin-public/agents/B.md`.
  - [ ] **Crate-drift pins (layer 2), each on `B.md` with the entry declared `live`, the
    block being `name: B` on line 2 and the seeded line on line 3 unless stated.** `color:`
    with nothing after the colon → `refused: unparsed frontmatter in
    plugin-public/agents/B.md: line 3` (predicate 2; were the grammar to admit it, the crate
    resolves `""` to `Yaml::Null`). `color: True` → `… line 3` (rule 4, `Yaml::Boolean`).
    `color: Null` → `… line 3` (reserved token; the crate resolves it to `Yaml::String`, and a
    build that relied on the crate alone accepts it). `model: 1.0` → `… line 3` and
    `effort: 3` → `… line 3` (under revision 6 these were rule-4 pins, `Yaml::Real` and
    `Yaml::Integer`; predicate 7's letter-first form now refuses both at layer 1 with the
    same locator, and the rule-4 numeric arm is pinned at the seam instead — criterion
    below). `color: yes` → no
    refusal, exit 0 on an otherwise clean fixture (`yes` is a string under the core schema and
    under the crate; a YAML 1.1 parser would type it, and this is the pin that catches a crate
    swap). `true: a` as the only seeded line → `… line 3` (rule 2, `Yaml::Boolean` key).
    `true: a` on line 3 and `True: b` on line 4 → `refused: unparsed frontmatter in
    plugin-public/agents/B.md: line <n>` where the test computes `<n>` as one plus
    `ScanError::marker().line()` from its own `load_from_str` of the same block (rule 1 fires
    before rule 2: the two spellings are one YAML key, and the crate reports the duplicate as
    a `ScanError`); the test asserts the form and the `+1` mapping, not a hand-derived line.
  - [ ] **Typed roster members.** `skills: [a-skill, true]` → exit 2, `refused: unparsed
    skills in plugin-public/agents/B.md` (rule 3, `Yaml::Boolean` member; Claude Code keeps
    `["a-skill"]`). `skills: null` → `refused: unparsed skills in …` (`Yaml::Null`; Claude
    Code reads `[]`). `tools: Read, null` → `refused: unparsed tools in …` (a reserved token in
    a comma list). `disallowedTools: [Agent, FALSE]` → `refused: unparsed disallowedTools in
    …`.
  - [ ] **Lone CR.** `description: d` followed by a CR byte and `"x` as line 3 (one LF-line
    holding a CR) → `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3`
    (predicate 6). `tools: Read` followed by a CR byte and `, Write` on one LF-line → `refused:
    unparsed tools in …`. A CR byte in the body after the closing fence, block clean → no
    refusal.
  - [ ] **Non-plain non-roster values (predicate 7), each as line 3 → `refused: unparsed
    frontmatter in plugin-public/agents/B.md: line 3`.** `description: "foo` followed by
    `skills: a-skill` on line 4 and `color: bar"` on line 5 (a quoted value opened on line 3
    and not closed there; predicate 7 refuses at the `"`. To `yaml-rust2` `0.13.0` this
    column-0 form is a `ScanError`, not a folded string — rule 5's text above — so with
    predicate 7 removed it would still refuse, at rule 1, as `line 3`; the fold that drops
    the `skills` key needs indented continuation lines, which predicate 2 refuses);
    `description: "quoted"`; `description: 'quoted'`; `description: |` and `description: >`,
    each followed by nothing but the closing fence; `description: [a]`; `description: {a: b}`;
    `description: !!str foo`; `description: &a foo`; `description: *a`; `description: # c`;
    and — **the byte-level class, Warden F1** — `description: +0x1F`, `description: +0o17`,
    `description: 0x8000000000000000`, `description: 0o1000000000000000000000` (each a
    `Yaml::String` to the crate and a number to Bun, as read), `description: 7 days` (a plain
    scalar beginning with a digit, refused by the same rule), and `description: -x`. Control:
    `description: Plain text with 7 digits and a dash - inside` → no refusal on an otherwise
    clean fixture (a letter first; the rest of the value is not the predicate's business,
    and no `: ` sequence is present).
  - [ ] **Control bytes (predicate 6), on `B.md` with the entry declared `live`.** A NUL byte
    (`0x00`) as the last byte of the last block line's value — `color: red` followed by NUL,
    then the closing fence — → `refused: unparsed frontmatter in plugin-public/agents/B.md:
    line <n>` naming that line, exit 2 (to `yaml-rust2` `0.13.0` the NUL is end of input:
    the parse succeeds with every line key present and the value truncated, so rule 5 would
    accept it; the predicate is what refuses). The same NUL inside a `description:` on line 3
    → `… line 3`. `tools: Read` followed by NUL on the roster line → `refused: unparsed tools
    in plugin-public/agents/B.md`. A `0x7F` byte inside a `description:` on line 3 → `… line
    3`; an ESC (`0x1B`) likewise → `… line 3`. Control: a TAB (`0x09`) inside a
    `description:` on line 3 → no refusal on an otherwise clean fixture.
  - [ ] **Near-roster keys (predicate 8), each on `B.md` as line 4 with the entry declared
    `live` → `refused: unparsed frontmatter in plugin-public/agents/B.md: line 4`, exit 2.**
    `Tools: Read`; `tool_s: Read`; `disallowed_tools: Agent`; `disallowed-tools: Agent`;
    `DisallowedTools: Agent`; `SKILLS: a-skill`. Control: `tools: Read` as line 4 → no
    refusal; `toolset: x` as line 4 → no refusal (`toolset` does not normalise to a roster
    key).
  - [ ] **Name (rule 6), on `B.md` with the entry declared `live`.** `name: C` on line 2 →
    `refused: unparsed frontmatter in plugin-public/agents/B.md: name is not B`, exit 2;
    `name: b` → the same (case is a byte); `name: puck:B` → the same (the plugin-qualified
    form is not the stem); a block with no `name` line → the same line. Control: `name: B` →
    no refusal. **Layer order for rule 6:** `name: C` on line 2 and `color: True` on line 3 →
    `… line 3` (rule 4 before rule 6); `name: C` on line 2 and `  indented` on line 3 → `…
    line 3` (layer 1 first). **Rule 6 is outside the seam.** The layer-2 function the seam
    tests call takes the block text, the line-key list and the first file line, and no
    stem; given the block `name: C` with the line-key list `[name]` it returns `Ok`, and
    the returned value carries the `name` text `C`. The four rule-6 shapes above refuse
    only through the per-file reader given the stem `B` (or through the binary), never
    through the layer-2 function.
  - [ ] **Rule 4's numeric arm, reached by seam.** `libs/canon-record-check-core` has a unit
    test that calls the layer-2 function directly with the block `name: B` / `effort: 3` and
    the line-key list `[name, effort]`, first file line 3 → `Err` whose text is the `line 4`
    locator (rule 4, `Yaml::Integer`, the key's line); the same with `model: 1.0` → `line 4`
    (`Yaml::Real`). Reachable only here, since predicate 7 refuses a digit-first value
    before layer 2 runs.
  - [ ] **Reconciliation (rule 5), reached by seam.** `libs/canon-record-check-core` has
    four unit tests that call the layer-2 function directly, each passing the block's first
    file line as 3. (a) The three-line block `description: "foo` / `  skills: a-skill` /
    `  color: bar"` — two-space indented continuations, bypassing predicates 2 and 7 — with
    the line-key list `[description, skills, color]` → `Err` whose text is the `line 4`
    locator (the first block line whose key the parser did not report); the test also
    asserts, from its own `load_from_str` of the same block, that the parser reported
    exactly one key, so the fold is measured rather than assumed. (b) The same three lines
    at column 0 with the same line-key list → `Err` whose text is the `line 3` locator
    (rule 1: the `ScanError`'s marker is the quoted scalar's `start_mark`, block line 1),
    and the test asserts the text, not merely that the result is an `Err` — `line 4` here
    would mean the crate folded it, which is the drift R21's pin exists to announce. (c) A
    clean block `description: foo` / `skills: a-skill` / `color: bar` with the same line-key
    list → `Ok` — the block has no `name` key, and `Ok` holds because the layer-2 function
    does not apply rule 6 (the per-file reader does, with the stem; rule 6 above). (d) The
    clean block of (c) with the line-key list `[description]` — the parser reports two keys
    the list does not hold, the "more keys than lines" branch — →
    `Err` whose text is the `line 4` locator (the line after the last line key, per the
    refusal-text paragraph).
  - [ ] **The shape in the tree until `c209d75`.** `description: a: b` as line 3 → `refused:
    unparsed frontmatter in plugin-public/agents/B.md: line 3` (rule 1, `ScanError`, marker
    on block line 2). `description: foo # bar` as line 3 → no refusal (a comment on a plain
    scalar; both parsers strip it; the value is `foo`).
  - [ ] **Document shape (rule 1).** A file whose lines are `---` and `---` and nothing
    between → `refused: unparsed frontmatter in plugin-public/agents/B.md: no mapping`.
  - [ ] **Aliased and auto-granted actor specs.** A record entry with `actors = "tool:Agent"`
    declared `parked`, `tracked-by` and `cadence` present → `FAIL <file> <impl-id>
    malformed-record: actors tool:Agent is an aliased tool name`, exit 1, and no
    `skill-preload` line; the same with `actors = "tool:Task"` → the same line naming
    `tool:Task`; the same with `actors = "tool:Read"` → `FAIL <file> <impl-id>
    malformed-record: actors tool:Read is an auto-granted tool name`, exit 1, and no
    `skill-preload` line; `tool:Write` and `tool:Edit` → the same line naming each; the same
    with `actors = "tool:Bash"` → no `malformed-record` line. (Revision 6's criterion had
    `tool:Read` passing; reversed by Warden F2.) The five refusals fire before any agent
    definition is read: a fixture with `actors = "tool:Edit"` and a `B.md` carrying an
    unparseable `tools:` line → exit 1 with the `malformed-record` line and no `refused:`
    line, because the entry did not survive R5 and no surviving skill entry remains.
  - [ ] **Layer order.** `B.md` whose line 3 is `color: True` (a layer-2 failure) and whose
    line 4 is `  indented` (a layer-1 failure) → `refused: unparsed frontmatter in
    plugin-public/agents/B.md: line 4`: layer 1 refuses first, so the typed value on line 3 is
    never reached.

- **R12.** A clause with no `live` entry holding a `covers` edge for it SHALL FAIL with reason
  `no-live-cover` naming the clause id; `reaches` edges SHALL never count. An entry that R5 or
  R6 rejected contributes no edge: when it held a clause's only live `covers` edge, the
  `no-live-cover` line that follows is expected, prints beside the R5 or R6 line under R13, and
  is not a second defect — fixing the entry clears both. *Anchors: CANON-PROGRAMME
  ruling 5 — "reports better coverage than exists" is the failure; P-CheckCoversTheClaim — key
  parity between "covered" and a whole-clause edge, and identity on a hit: an entry that did not
  parse proves nothing about what it would have covered; P-SecurityLayered — suppressing the
  cascade would mean reading coverage off an entry the check just rejected, a control passing
  through on the error it found; RECORD-FORMAT.md "Edges".*
  - [ ] A record whose only live `covers` edge for `c1` sits on a `kind = "skill"` entry with
    `path = "SKILL.md"` → two lines, `FAIL <file> <impl-id> malformed-record: path SKILL.md
    names no skill` and `FAIL <file> c1 no-live-cover`, exit 1.
  - [ ] Deleting the `resident-rule-3` entry from this branch's record → four lines `FAIL <file> c1
    no-live-cover`, `c2 no-live-cover`, `c3 no-live-cover`, `c5 no-live-cover`, exit 1 — the four
    remaining live entries hold only `reaches` edges, and the parked entry's `covers` edges do
    not count.
  - [ ] Changing one `reaches` edge on `stash-load-relayed-claim-cue` to `covers` and deleting
    `resident-rule-3` → three `no-live-cover` lines, not four.
  - [ ] A clause whose only `covers` edge is on a `wire` or `parked` entry → `no-live-cover`,
    exit 1.

- **R13.** The tool SHALL evaluate every file and every rule before exiting, print one `FAIL` line
  per finding as `FAIL <canon-path-relative-to-canon-root> <id-or-dash> [<clause>]
  <reason-id>: <detail>`, and exit 1 if any was printed. Reason ids are exactly the closed set:
  `malformed-block`, `malformed-record`, `bad-id`, `clause-not-in-statement`, `path-unresolved`,
  `anchor-not-found`, `status-fields`, `skill-preload`, `no-live-cover`, `wire-on-trunk`. A
  `skill-preload` finding on an entry whose actor set holds a session-level actor is one finding
  per session-level actor, never one per non-listing actor (R11, ruled 2026-09-29). *Anchors:
  `canon-decisions-core`'s batch-error precedent — one run surfaces every failure;
  P-AgentPrimarySource — an identifier carries a stable id.*
  - [ ] A fixture with two independent violations in two files prints two `FAIL` lines and exits 1.
  - [ ] Every reason id printed by the test suite is one of the ten above (the test asserts
    membership).

- **R14.** On success the tool SHALL print exactly one line `ok: <K> record(s) over <N> canon
  file(s); <C> clause(s), <I> implementation(s), <E> edge(s)` and exit 0, and SHALL refuse (exit
  2, `refused: <K> record(s) found, --min-records <n>`) when `K < n`. *Anchors:
  P-CheckCoversTheClaim — give a zero a positive control; a deleted record is otherwise silent
  under opt-in discovery.*
  - [ ] `--min-records 1` against a root with no records exits 2 with the `refused:` line.
  - [ ] `--min-records 1` against `plugin-public/canon` on this branch exits 0 and the `ok:` line
    reports `1 record(s)`.

- **R15.** Any I/O error — unreadable file, `--repo-root` not a directory, `git` failing when R18
  reads the branch — SHALL refuse with exit 2 and a `refused:` line naming the path; the tool
  never exits 0 on a population it could not fully read. *Anchors: P-SecurityLayered — a control
  that errors must deny rather than pass through; P-TrustworthySignal — a refusal (2) is
  distinguishable from a finding (1), so a red can be triaged.*
  - [ ] A canon file with mode `000` → exit 2, `refused: cannot read <path>`.
  - [ ] `--repo-root /nonexistent` → exit 2.

- **R16.** The check SHALL run under `just ci` from the `ci-repo` recipe as `cargo build --release
  -p puck` followed by `./target/release/puck canon check-records --canon-root plugin-public/canon
  --repo-root . --min-records 1`, and the recipe SHALL not pipe the command's output. *Anchors:
  CLAUDE.md "`just ci` is the only gate … must never enforce less than any recipe it depends on";
  CLAUDE.md "read what `ci` reported, never just its exit status".*
  - [ ] `grep -n "check-records" justfile` returns a line inside the `ci-repo` recipe with no `|`
    on it.
  - [ ] `just ci-repo` on this branch after the record lands exits 0 and prints the `ok:` line.

- **R17.** The change SHALL ship an integration test crate under `cmd/puck/tests/` that runs the
  BUILT binary against a temporary canon root, repo root and git checkout (the
  `check-scratch-clean` `tests/gate_test.rs` shape) covering: the clean case (exit 0), every
  reason id in R13 with a seeded violation (exit 1 and the reason id on stdout), every refusal in
  R2, R11 (empty agent population; both refusal texts — each unparsed roster shape, the
  stray-bracket and empty-roster shapes included, and each block-wide locator; H1 on each of
  the three keys, H2 and H3 seeded) and R14 (exit 2), the R11 first-offending order across
  files and, within one file, across two offending keys in line order, the R11 lazy read (a
  tree with an unparseable definition and no skill entry exits 0), the R11 two-session-level-
  actor case (two `Puck.md` files, two lines), the R12 cascade from a dropped entry, the
  layer-2 refusals of R11 (every crate-drift pin, every typed roster member, the control-byte
  and predicate-7 shapes — the byte-level class included — the near-roster keys, the rule-6
  name shapes with their two layer-order cases, `no mapping`, the layer-order case, the shape
  in the tree until `c209d75`) and the aliased and auto-granted actor-spec findings, the
  seeded positive control for the reader, the R19 subcommand's inputs (the closed-stdout
  panic case included), and the live-tree positive controls of R11 and R14. Four groups of
  tests live in `libs/canon-record-check-core`, because their inputs cannot be reached
  through the binary: the byte-order choice over an in-memory path list, the
  derivation-branch refusals of R11 (N3), the four reconciliation-seam tests of layer 2
  (rule 5, including the column-0 pin and the beyond-line-keys locator), and the two rule-4
  numeric-arm tests.
  *Anchors: P-TrustworthySignal — an enumeration that gates what runs ships its
  reconciliation check in the same change, demonstrably failing on a seeded violation;
  P-TestableByDesign — the spec names the seam where a behaviour is verified without booting
  the world.*
  - [ ] `cargo test -p puck check_records` lists at least twelve tests whose names contain the
    reason id or refusal they seed.
  - [ ] The clean-case fixture's record carries at least one anchor containing a non-ASCII
    character (an em dash or the hook cue's `⛔`) and the run exits 0, so a future change that
    lossy-decodes bytes before the R9 search turns that test red.

- **R18.** When the checkout at `--repo-root` is on branch `main` (read with `git branch
  --show-current`, as `check-scratch-clean` does), any entry with `status = "wire"` SHALL FAIL with
  reason `wire-on-trunk`; on any other branch, or a detached HEAD, `wire` passes. *Anchors: ruled
  Question A's consequence (activity 5143) — "every wire item joins its rule's change"; P-Defer —
  a status that could stand forever on the trunk with nothing firing it is a hedge, and this rule
  is what fires it; `check-scratch-clean` — the branch-scoped predicate precedent.*
  - [ ] A fixture repo on `main` with one `wire` entry → `FAIL <file> <impl-id> wire-on-trunk`,
    exit 1.
  - [ ] The same fixture on branch `work` → exit 0.
  - [ ] The same fixture with `git` absent from `PATH` → exit 2 (R15).

- **R19.** The change SHALL add the subcommand `puck canon session-agent`, a SessionStart
  notice hook reporting whether the running session's agent is the session-level actor R11
  names. It SHALL read one hook payload (a JSON object) from stdin and SHALL emit nothing and
  exit 0 unless the payload parses as a JSON object whose `hook_event_name` is
  `"SessionStart"`; every other input — not JSON, `{}`, another event, a read error — produces
  no stdout and exit 0, and a panic hook converts any panic to exit 0 with one line on stderr
  prefixed `puck canon session-agent:`. On a SessionStart payload it SHALL read the payload's
  `agent_type` field, derive `<stem>` as the text after the last `:` in that value (`puck:Puck`
  → `Puck`; a value with no `:` is its own stem), and choose exactly one reason:
  `inconclusive` when the payload's `source` is the string `"resume"`, whatever `agent_type` holds
  (`docs/specs/2026-10-16-puck-home.md` R20); otherwise `ok` when
  `agent_type` is a string whose stem equals `Puck` — the stem of the session-level actor's
  filename in R11, which R11's layer-2 rule 6 holds equal to that definition's `name`, a
  constant in the binary, read from no file; `not-session-agent` when
  `agent_type` is present and is not a string, or is a string whose stem differs; `no-agent`
  when the field is absent. It SHALL print to stdout one JSON object
  `{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":<line>},"systemMessage":<line>}`
  where both fields carry the same single line; the line begins with the fixed prefix `SESSION
  AGENT: reason=<reason>`, is at most 512 bytes, and consists only of bytes in
  `[A-Za-z0-9 .:,;=()<>/_~-]`, every other byte of an echoed `agent_type` replaced by `?`
  before the length bound is applied; for reasons `ok` and `inconclusive` the `systemMessage`
  key is omitted. The `not-session-agent` line names the stem read and the expected `Puck`, and continues `puck
  canon check-records assumes Puck.md is the session agent; a skills: line on this
  agent definition would count as preload; set agent to puck:Puck` — no apostrophe: the fixed text is held to the same
  charset as the echoed value, and "agent's" is outside it. The `no-agent` line reads
  `SESSION AGENT: reason=no-agent no agent_type in the SessionStart payload; this session is
  not running as Puck`. The `inconclusive` line reads `SESSION AGENT: reason=inconclusive
  source=resume; agent_type on a resumed session is not evidence of the agent; Puck not
  confirmed`. It SHALL exit 0 on every path, read no file, open no socket, and
  finish within 5 s. **The stdin read is bounded twice:** it runs on a helper thread the
  main thread waits on for at most the 5 s bound, so a stdin that is never closed cannot
  hold the session past the bound, and it reads at most 1 MiB (1 048 576 bytes); a timed-out
  read, a read error and a payload cut at the cap all fall to "emit nothing, exit 0" — a
  cut payload is not a complete JSON object, so the parse rule above already refuses it. A
  SessionStart payload is a few hundred bytes (the cached harness reference's example,
  `~/.claude/puck/upstream/docs/claude-code/hooks.md` lines 1170–1184, ten members), so the
  cap is three orders of magnitude above the largest documented input and bounds memory
  rather than shaping behaviour.
  "Loudly", for a SessionStart hook, is the `systemMessage` line the user sees at every start
  of an offending session; exit 2 is rejected because on SessionStart it "shows stderr to user
  only" and blocks nothing (the cached `hooks.md`, line 899) while breaking the gate's
  lifecycle invariant (R20). *Anchors: Peter's ruling of 2026-09-29 (brain activity 5802 on
  `#3716`) — build a session-start check that fails loudly if the configured session agent is
  not `Puck.md`, closing the filename proxy's fail-open by mechanism; P-Defer DF1's first
  outcome — "do the work now or build the detector"; the `puck upstream drift` precedent
  (`docs/specs/2026-09-17-upstream-drift.md`, R1 and R3) — a lifecycle notice hook exits 0 on
  every path and speaks through `systemMessage`, and the same line shape, byte cap and
  character set keep the two hooks alike (V-Consistency); V-Observability — "detect an
  expected signal that goes missing", which is why `no-agent` is user-visible rather than
  model-only: a harness that stopped sending `agent_type` would otherwise read as green in the
  exact session the check exists for, with one exception, `inconclusive` on `source:"resume"`,
  which is model-only because that payload is measured stale or absent and V-Observability says
  "Report a result that cannot be produced as inconclusive" (`docs/specs/2026-10-16-puck-home.md`
  R20); P-LeastAuthority — the payload is the harness's own
  statement of the effective agent, and reading the operator's settings files (user, project
  and local scopes, plus a `--agent` flag the hook cannot see) is authority the check does not
  need. The `agent_type` field is documented in the cached harness reference
  (`~/.claude/puck/upstream/docs/claude-code/hooks.md` lines 768 and 1158: present "when you
  start Claude Code with `claude --agent <name>`") and `--agent` "overrides the `agent`
  setting" (`cli-reference.md` line 62); that a setting-configured session also carries the
  field is INFERRED from those two lines, not measured, and the last criterion below is the
  measurement. The bounded read anchors to P-GuaranteeByMechanism — the 5 s bound is a
  guarantee, and a blocking `read_to_string` honours it only by the convention that the
  harness closes stdin, so the timed wait is the mechanism; P-SecurityLayered — a control
  that errors, or is starved, denies (emits nothing) rather than hangs the session it runs
  in; V-Security — a hook that runs in every session bounds what it will read. This DIVERGES
  from `upstream drift`'s reader (`cmd/puck/upstream.rs` line 328, an uncapped blocking
  `read_to_string`), and the one-sentence reason (V-Consistency): R19 states a time bound
  and `upstream drift`'s spec states none, so only this hook has a bound to honour by
  mechanism; whether `upstream drift` should adopt the same reader is that spec's question,
  not this one's, and R19 does not touch it.*
  - [ ] `printf 'not json at all\n' | puck canon session-agent` → exit 0, empty stdout;
    `printf '{}\n' |` → the same; `{"hook_event_name":"Stop","agent_type":"puck:Forge"}` →
    the same.
  - [ ] `{"hook_event_name":"SessionStart","agent_type":"puck:Puck"}` → exit 0; stdout is one
    JSON object; `jq -r .hookSpecificOutput.additionalContext` begins `SESSION AGENT:
    reason=ok`; `jq 'has("systemMessage")'` → `false`. `agent_type` of `"Puck"` → the same.
  - [ ] `{"hook_event_name":"SessionStart","agent_type":"puck:Forge"}` → exit 0; the line
    begins `SESSION AGENT: reason=not-session-agent`, contains `Forge` and `Puck`, and `jq -r
    .systemMessage` equals `jq -r .hookSpecificOutput.additionalContext`. `agent_type` of `7`
    → `reason=not-session-agent`.
  - [ ] The gate's event-shaped input,
    `{"hook_event_name":"SessionStart","cwd":"/nonexistent/nope","session_id":"check-hooks"}`,
    with the R23 allowlisted environment → exit 0, the line begins `SESSION AGENT:
    reason=no-agent`, `systemMessage` present.
  - [ ] `agent_type` of `"puck:Pu\"ck\n"` → the line matches
    `^SESSION AGENT: reason=[a-z-]+ [A-Za-z0-9 .:,;=()<>/_~?-]*$` and contains `Pu?ck?`;
    `agent_type` of two thousand `A` characters → `wc -c` of the line ≤ 512, exit 0.
  - [ ] A test that injects a panic inside the line builder observes exit 0 and stderr
    beginning `puck canon session-agent:`.
  - [ ] **Panic hook through the binary (Warden F5).** A black-box test in
    `cmd/puck/tests/canon_session_agent.rs` spawns the built binary with stdout piped, drops
    the pipe's read end, then writes
    `{"hook_event_name":"SessionStart","agent_type":"puck:Forge"}` to stdin and closes it
    → exit 0, and stderr's first line begins `puck canon session-agent:`. The `println!` of
    the notice fails with a broken pipe and panics; the exit-zero hook is what turns that
    into exit 0, so this case is red for a build that installs the hook after the read, or
    not in `run()` at all. It pins the install site the unit test above cannot.
  - [ ] **Cap (Warden F6: stdin held open).** A test spawns the binary with a stdin pipe,
    writes a SessionStart payload with `agent_type` `"puck:Puck"` and one further member
    `pad` whose string value is 1 048 576 `A` characters, the closing `}` after it, and then
    HOLDS the write end open — neither closing nor writing further — and waits on the child
    with a 3 s deadline → the child has exited 0 with empty stdout before the deadline (the
    read returns at the 1 MiB cap without waiting for end of input; the text is not a
    complete JSON object; nothing is emitted). The deadline is below the 5 s bound on
    purpose: a build without the cap reads on until the bound, misses the deadline, and is
    red, while a build without the timed wait still passes here and is caught by the bound
    case. The control — the same payload with `pad` of 1 024 characters, stdin CLOSED after
    the write — → exit 0 and the `reason=ok` line, so the cap is what the first case
    measured, not the extra member (with stdin held open the control would wait out the
    bound and emit nothing, which is the bound case, not this one).
  - [ ] **Bound.** A test spawns the binary with a stdin pipe it holds open and never writes
    to or closes, and waits on the child with a 10 s deadline → the child has exited 0 with
    empty stdout before the deadline; a build without the timed wait never exits and is
    red. The test costs about 5 s of wall time in `cargo test -p puck`; that is the price
    of the bound being tested rather than asserted.
  - [ ] **First live session, measured, reported by Puck in the task record:** the first
    session opened after this change is deployed, with the user setting `agent: puck:Puck` and
    no `--agent` flag, carries `SESSION AGENT: reason=ok` in its injected context. If it
    carries `reason=no-agent`, the inference above is false; the notice is loud in that very
    session, and R19 is revised to read the settings chain. Self-announcing (DF1): the
    detector is the line itself.

- **R20.** `plugin-public/hooks/hooks.json` SHALL register the subcommand under
  `SessionStart` in exec form —
  `{"type":"command","command":"${CLAUDE_PLUGIN_ROOT}/bin/puck","args":["canon","session-agent"],"timeout":10}`
  — beside the existing `upstream drift` entry, and `scripts/check-hooks.py` SHALL pass with
  it registered. No change to the gate is required: since `#3336` R23 it spawns a hook that
  carries `args` as `[command, *args]` under the six-name allowlisted environment and asserts
  exit 0 on every input and empty stdout on the two unparseable ones, which R19 satisfies by
  design. *Anchors: V-Consistency — the same registration shape as `upstream drift`, ruled
  there; `scripts/check-hooks.py`'s lifecycle invariant, which R19's exit-0 rule is written
  against rather than around; P-TrustworthySignal — a gate's green is evidenced by its red
  on a seeded violation; P-CheckCoversTheClaim CC1(a), key parity — a verbose line keyed on
  the script's name cannot establish a claim about the verb. Rejected: requiring `-v` to
  print `args` — a change to the gate, bought for evidence weaker than the seeded red.*
  - [ ] A `json.load` of `plugin-public/hooks/hooks.json` finds, under
    `hooks.SessionStart[*].hooks[*]`, exactly one entry whose `command` is
    `${CLAUDE_PLUGIN_ROOT}/bin/puck` and whose `args` is `["canon", "session-agent"]`, with
    `timeout` `10`.
  - [ ] `just ci-plugin` on the branch exits 0 with the entry registered.
  - [ ] `scripts/test-check-hooks.py` carries a case named `misspelled-verb` that takes the
    staged `plugin/hooks/hooks.json`, changes the one entry whose `args` is `["canon",
    "session-agent"]` to `["canon", "no-such-verb"]`, changes nothing else, and asserts
    `python3 scripts/check-hooks.py` exits 1; the case fails its own setup if the tree holds
    zero or more than one such entry. `python3 scripts/test-check-hooks.py` exits 0 on the
    branch. This — the gate going red on the seeded misspelling — is the evidence that the
    gate ran this hook; a `-v` line naming `puck` is not, since `check-hooks.py` logs the
    script's name and never its `args` (`log_verbose`, lines 465 and 502), and two
    `SessionStart` entries share the name `puck`.

- **R21.** `yaml-rust2` SHALL be declared once, in the root `Cargo.toml`
  `[workspace.dependencies]`, as `yaml-rust2 = { version = "=0.13.0", default-features =
  false }`, and referenced from `libs/canon-record-check-core/Cargo.toml` as `yaml-rust2 = {
  workspace = true }`; no other crate in the workspace SHALL depend on it. `Cargo.lock` SHALL
  carry exactly one `yaml-rust2` package, version `0.13.0`, with checksum
  `57e5b818a27a4cd30884ea380857a5e56f7ec3ba24a3990a3cc0b95af3238e18` — the SHA-256 of
  `yaml-rust2-0.13.0.crate` as served by `static.crates.io` on 2026-09-29 (`shasum -a 256`),
  the file every `src/` line this spec cites was read from; Cargo's lockfile checksum is the
  SHA-256 of the crate file, so a mismatch is a different artifact, not a formatting
  difference. `cargo deny check` SHALL pass: the crate is `MIT OR Apache-2.0` (its
  `Cargo.toml` line 35), both on `deny.toml`'s allow list; its `hashlink` requirement
  (`Cargo.toml` line 100, `version = "0.12.1"`, a caret range) resolves to `hashlink 0.12.2`
  in `Cargo.lock`, a second `hashlink` beside the lockfile's `0.10.0`, and `hashlink 0.12.2`
  brings `hashbrown 0.17.1`, whose `foldhash 0.2.0` sits beside the lockfile's `foldhash
  0.1.5` (`hashbrown 0.17.1` itself was already in `main`'s lockfile beside `0.15.5`; this
  crate is what first enables its `foldhash 0.2.0` edge); `cargo deny check` reports both
  new pairs under `deny.toml`'s `multiple-versions = "warn"` as warnings and no error,
  (measured by Forge at `c209d75`; the lockfile lines on `main` and on the branch read by
  DaVinci on 2026-09-29); the `hashbrown` pair `main` already carried falls under the same
  setting (inferred from `deny.toml`, not in Forge's report). Those are the expected
  warnings on this branch; an error is not. `default-features = false` drops
  `encoding_rs`, leaving `hashlink` and `arraydeque` as the crate's only direct runtime
  dependencies.
  *Anchors: Peter's ruling of 2026-09-29 (brain activity 5816), which accepted the dependency
  with its supply-chain vetting as the cost; P-SecurityLayered — "Supply chain: … dependencies
  pass tier review (license, maintenance, source)": Sage's evaluation
  (the `sage-yaml-crate-evaluation` review record (not in this repository),
  condensed from Sage's report; every label there is Sage's) — pure Rust, MSRV `1.85.0`
  under the workspace's pinned `1.94.1`, YAML 1.2 core schema, typed variants visible, a
  duplicate key a `ScanError`, a lone CR a line break. **Maintenance, from that evaluation:**
  releases on 2026-08-18 and 2026-09-11 (crates.io and GitHub, read); the README says the
  crate "will receive only basic maintenance and keep a stable API", with new work going to
  `saphyr`, published by the same maintainer; no RustSec entry, the lookup checked against a
  known hit (`serde_yaml`'s RUSTSEC-2018-0005); `arraydeque` `0.5.1`, a transitive
  dependency, last released 2023-02-05 and dormant since. Warden verified the checksums of
  all five crates this change adds or first enables — `yaml-rust2 0.13.0`, `arraydeque
  0.5.1`, `hashlink 0.12.2`, `hashbrown 0.17.1`, `foldhash 0.2.0` — against the crates.io
  index (relayed by Puck in the dispatch of 2026-09-29; not re-run from this root, which
  holds no web tool; the five `checksum =` lines in `Cargo.lock` read by DaVinci the same
  day). The assessment is "basic maintenance" on a crate whose behaviour this spec pins by
  exact version and by cited source lines, so a bump is a re-read, not a routine update, and
  the maintainer's own successor crate was evaluated and rejected below on behaviour, not on
  upkeep; V-Consistency — the
  workspace's `{ workspace = true }` convention; the exact pin anchors to
  P-VerifyInheritedState — every behaviour locked here was read in `0.13.0`'s source, so a
  bump is a re-read of R11's cited lines, not a routine update (CLAUDE.md: dependency updates
  are manual). Rejected, from Sage's evaluation, each read in source and none compiled:
  `saphyr 0.1.0` — its loader resolves an empty value to `""` rather than null
  (`saphyr/src/scalar.rs`, `parse_from_cow("")`, after saphyr-rs/saphyr#129) and silently
  keeps the last duplicate key, so two of the divergences this revision closes would survive
  it; `saphyr-parser`'s event stream with the check's own type resolution — re-hand-rolls the
  resolution Peter ruled out; `serde_yaml` — deprecated upstream 2024-03-25, and `cargo deny`
  would not flag it (no unmaintained advisory exists), so the deprecation would be invisible
  to the gate; `serde_yml` — RUSTSEC-2025-0068; `serde_norway` and `serde_yaml_ng` — dormant,
  with libyaml-translated `unsafe`.*
  - [ ] `grep -n 'yaml-rust2' Cargo.toml libs/canon-record-check-core/Cargo.toml` → exactly
    two lines: the workspace declaration containing `version = "=0.13.0"` and
    `default-features = false`, and the member's `{ workspace = true }`;
    `grep -rln 'yaml-rust2' --include=Cargo.toml cmd libs | wc -l` → `1`.
  - [ ] `grep -A3 'name = "yaml-rust2"' Cargo.lock` shows `version = "0.13.0"` and the
    checksum above, and `grep -c 'name = "yaml-rust2"' Cargo.lock` → `1`.
  - [ ] `cargo deny check` exits 0 on the branch.
  - [ ] `cargo tree -p canon-record-check-core` shows no `encoding_rs`.

### 1.5 Superseded readings (revision 1 → 2), kept with the reason each lost

- *R9 rev 1: "found verbatim as a byte sequence" with one `anchor` per entry.* Lost: the
  `resident-rule-3` anchor was the heading line, so cutting c2–c4's sentences beneath it passed
  (Charon P3, identity on a hit). Replaced by per-edge anchors with whitespace normalization.
- *R10 rev 1: statuses `live | wire | build | park`, `build` carrying only `tracked-by`.* Lost: a
  task id names the event, not the mechanism (Charon P2, P-Defer). `build` dropped; `wire` gains
  R18.
- *R11 rev 1: `loaded-by`, an author-chosen agent list.* Lost: it let the record name four agents
  that do not perform the act and would have forced `live` once they preloaded (Charon U1).
- *R12 rev 1: coverage counted every `covers` element of every live entry.* Lost: an entry
  reaching one instance counted as covering the clause; removing `resident-rule-3` stayed green
  (Charon P1). `reaches` introduced and never counted.

### 1.6 Superseded readings (revision 2 → 3), kept with the reason each lost

- *R11 rev 2: a `skills:` line on any computed actor was evidence of loading.* Lost: the
  `can-dispatch` set is `{Puck.md}`, which runs as the session agent, and a test Puck ran
  (relayed by Peter 2026-08-18, record not located) found preload does not reach a session agent
  — so adding `agent-verify` to a `skills:` line on `Puck.md` would have flipped the entry to
  `live` while nothing loaded the skill (Charon round 2, below threshold; raised by Puck as a
  fail-open for the lead). Replaced by: a session-level actor is never preloaded, only a step
  counts. Alternatives to the filename definition, rejected: reading `"agent"` from the user's
  settings file (outside the repository; a gate whose answer differs per machine does not mean
  what it reports); using `can-dispatch` as a proxy for session-level (a different property that
  coincides today only).
- *R11 rev 2: `tool:<Name>` = files whose `tools:` line lists `<Name>`.* Lost: a definition with
  no `tools:` line inherits every tool, so `Puck.md` (no `tools:` line) was left out of every
  `tool:` set and an entry could compute live while the lead never preloaded (Warden M5). Replaced
  by: lists it OR has no `tools:` line, minus `disallowedTools`.
- *R7, R12 and §2 rev 2: clause `c4`, "cannot be re-verified".* Lost: canon adopted the
  attempt-proxy wording on 2026-09-28; the predicate changed, so `c4` retired and `c5` was issued
  per `RECORD-FORMAT.md` "Clause ids". Not a spec rule change — the same rules now name the live
  id.

### 1.7 Superseded readings (revision 3 → 4), kept with the reason each lost

- *R11 and R13 rev 3: when the actor set held the session-level actor and another actor that did
  not list the skill, both lines printed — the session-level line and a `does not list` line —
  under R13's one-line-per-finding rule; the author's handoff of 2026-09-28 said so explicitly.*
  Lost: Peter ruled on 2026-09-29 (brain activity 5790 on `#3716`, option "Lead line only") that
  only the session-level line prints. Once a session-level actor is in the set, only a step can
  make the entry live, so the `does not list` line names a fix that cannot flip the result — a
  line that points at a non-fix is a signal that does not mean what it reports. Warden (L5) had
  read the rev-3 wording as singular and Charon (L4) as plural; the ruling resolved the split
  rather than picking a reading.
- *R11 rev 3: a `tools:`, `skills:` or `disallowedTools:` line was read as a flat single-line
  list, whatever shape it had.* Lost: a value the reader could not parse — a block list, a bare
  key, a trailing `# comment`, a `>` or `|` scalar, a specifier with a comma inside it such as
  `Agent(Forge, Rune)` — parsed to a list that omitted the tool, so the agent dropped out of
  every `tool:<Name>` set with no signal and an entry could compute live while that agent never
  preloaded (Warden M1, blocking). Replaced by an accepted-shape allowlist and a refusal, exit 2,
  naming the file and key. Rejected: warning and continuing — a warning on a gate under `just ci`
  is read by nobody and the set is still wrong; parsing YAML in full — it moves the fail-open
  into whichever shapes the parser accepts that the derivation does not understand, and the
  three keys have exactly one shape in the tree.
- *R11 rev 3: a `kind = "skill"` entry whose `path` had no parent directory name (`SKILL.md`,
  `./SKILL.md`) returned early and passed.* Lost: a skill with no derivable name has nothing to
  check, and passing it is a control passing through on an error it could not handle (Warden
  P1). Replaced by `malformed-record` under R5. Rejected: reason `skill-preload` — that reason
  names a declared/computed contradiction, and a nameless entry declared `parked` would have no
  computation to contradict and would pass, so the fail-open would survive for one status.
- *R11 and §6 rev 3: the polarity clause cited as "P-SecurityLayered — polarity follows what an
  omission costs".* Lost: `plugin-public/canon/principles/P-SecurityLayered.md` carries no such
  clause; the sentence "choose the polarity by what an omission costs" is in
  `P-TrustworthySignal.md`'s body, beside TS2, as the rejected general reading of opt-out
  polarity (Charon L2). Re-anchored there. The rendered rule `puck-security-layered.md` does
  carry a polarity sentence, which is where the confusion came from; the render-versus-item
  divergence is filed separately for Peter and is not touched here.
- *Header and `RECORD-FORMAT.md` rev 3: "a session-level actor is never preloaded; only a named
  step counts".* Lost: the first half states an unlocated measurement as a fact, in a headline
  that a reader takes as the rule (Charon L3). The ruled rule is "only a named step counts"; the
  headline now reads "never counted as preloaded", which is what the check does, and the body
  keeps the qualification and the owed re-test.

**Amendment of 2026-09-29, revision 4 unchanged** — readings of the revision-4 text as landed,
closed after Forge's implementation at `2dccf08` reported them underdetermined. Each entry names
the reading the text permitted and the one now locked; the implementation already did the locked
one in every case.

- *R11 as landed: the accepted-shape set named the enclosing pair and said nothing about a `[`
  or `]` elsewhere, so `tools: [Read, Write` could pass as a bare list.* Lost: read that way the
  value is one element named `[Read` and one named `Write`, which lists no `Read` — the silent
  omission the allowlist exists to close. Now: any bracket other than the one enclosing pair
  refuses.
- *R11 as landed: `tools: []` was refused by example, and `skills: []` and `disallowedTools: []`
  only by "the same rule", leaving open whether an empty list was meant as valid "none" for
  those two.* Lost: a per-key exception is a mechanism for a shape no definition carries, and a
  reader learning the surface would have to hold it as an exception. Now: an empty roster
  refuses on every key; "none" is the line's absence. Rejected: accepting `[]` on `skills:` and
  `disallowedTools:` as equivalent to absence — no tripwire is needed to revisit it, because a
  definition that ever carries `[]` is refused loudly in the run that adds it.
- *R11 as landed: "the first offending file and key encountered" with no order stated.* Lost:
  directory-read order is unspecified, so the refusal could name a different file on rerun. Now:
  byte order of the repo-relative path, then `tools`, `skills`, `disallowedTools`.
- *R11 as landed: the live positive control described the tree's thirteen definitions, which
  could be read as a count the test pins.* Lost: a pinned count turns red when a definition is
  added in an accepted shape — a failure that did not occur, P-TrustworthySignal's deterministic
  false-red. Now: the test asserts no refusal, a non-empty population and a skill entry in its
  canon root; the count and shape distribution stay as a dated measurement.
- *R12 as landed: silent on whether a clause whose only live cover sat on an entry R5 or R6
  dropped also fails `no-live-cover`.* Lost: suppressing the second line would need the check to
  read coverage off an entry it rejected. Now: the cascade is expected; both lines print.
- *R11 as landed: the empty-population refusal and the unparsed-value refusal read as
  unconditional, so a tree with no `kind = "skill"` entry in any record could be read as still
  reading every agent definition.* Lost: the `ok:` line claims nothing about agent definitions,
  so reading them when no record names an actor widens the gate past the claim it prints, and
  the tool already reads the branch (R18) only when a `wire` entry exists. Now: the agents
  directories are read only when a surviving `kind = "skill"` entry exists. Rejected: always
  reading them — it makes this gate a frontmatter linter for three keys on every canon change,
  including the many whose files carry no record at all (R3), and the need it would serve is
  self-announcing under the lazy rule: the first skill entry to land runs the reader in the
  same `just ci`.

### 1.8 Superseded readings (revision 4 → 5), kept with the reason each lost

- *R11 rev 4: the accepted-shape set for a `tools:`, `skills:` or `disallowedTools:` line —
  "the remainder of the line after the colon, trimmed, is either a bracketed list `[` … `]` with
  the closing bracket the last non-blank character of the line, or a bare comma list; it
  contains none of the characters `#`, `(`, `>`, `|`, `"` or `'`, and no `[` or `]` other than
  that one enclosing pair; split on `,` it yields at least one element and every element,
  trimmed, is non-empty and contains no whitespace; and the following line does not begin with
  one or more spaces or tabs followed by `- `".* Lost: it is a deny-list in disguise — six
  banned characters inside an otherwise open token, and one banned shape for the following
  line — so each round closed only the shapes someone had named (control-integrity CI2's
  anti-example). Warden found three inputs
  revision 4 accepts that Claude Code 2.1.284 reads differently (unverified: Claude Code was not
  run), word for word:
  - **H1** (88). A `*` element is accepted, and CC reads it as "all", or for `disallowedTools`
    as "none". `disallowedTools: Agent, *`: CC drops every deny, so the agent can dispatch,
    while the check reads a deny on `Agent` and removes the agent from `can-dispatch`, the
    actor spec the parked `agent-verify-skill` entry uses. `tools: Read, *`: CC grants all tools,
    while the check reads `[Read, *]` and drops the agent from every other `tool:<Name>` set.
    `skills: a-skill, *`: the check counts `a-skill` as listed, while CC collapses the list to
    `["*"]`. CC's tool-string splitter splits on commas AND spaces outside parentheses. An
    alias map includes `Task` → `Agent`.
  - **H2** (85). An indented continuation line without `- ` is not refused. `tools: Read,
    Write, Edit, Glob, Grep` followed by an indented `Bash, Skill` line: YAML folds it into one
    string and CC grants all seven tools, while the check reads five and drops the agent from
    `tool:Bash` and `tool:Skill`.
  - **H3** (82). A `---` inside a frontmatter value. CC's fence regex
    `/^---\s*\n([\s\S]*?)---\s*\n?/` does not anchor the closing `---` to the start of a line, so
    `description: A --- B` ends CC's frontmatter mid-line. Keys after it never reach CC (all
    tools, no skills, no denies), while the check closes only on an exact `---` line and still
    counts the `skills:` line.
  Replaced by a closed grammar over the whole block, stated as "a block is accepted only if":
  every line `key: value` at column 0, no in-block `---`, no duplicate key, roster values in a
  closed element grammar. Rejected: extending the character ban to `*` and adding a ban on
  indented continuations — a seventh and eighth item on the same deny-list, with H3's class
  (a non-roster line altering how a roster line is read) still open; parsing YAML in full —
  rejected in §1.7 and still rejected, since the fail-open moves into whichever shapes the
  parser accepts that the derivation does not understand, and Claude Code's own reader is not a
  conforming YAML parser at the fence.
- *R11 rev 4: "within a file the keys are taken in the order `tools`, `skills`,
  `disallowedTools`".* Lost: with a grammar over every line of the block, the line is the unit
  that is accepted or refused, and a key-order rule would need a second pass over an already
  refused block and could name a later line before an earlier one. Now: lines top-down, first
  failing line names the refusal. Every refusal text in the spec's own rev-4 criteria is
  unchanged by this, because in each of those fixtures the roster line is the first line that
  fails. The claim is scoped to those criteria and no wider: one rev-4 shape outside them
  changes — a roster line inside the grammar followed by an indented `- ` item (`tools: Read`,
  then `  - Write`) refused as `unparsed tools` under rev 4's following-line clause and refuses
  as `unparsed frontmatter … line <n>` naming the indented line under rev 5, since the roster
  line itself passes and the indented line is the first that fails. The rev-4 attribution is
  superseded with it: the following-line clause was the deny-list's eighth item, and the line
  outside the grammar is the one named (criterion in R11; found by Forge's rev-4 test at
  `190c620`, amendment below).
- *R11 rev 4: a line-level reading — each of the three keys read from its own line, the rest
  of the block unexamined.* Lost: H2 and H3 are lines that carry none of the three keys and
  change what Claude Code reads for them. Now: the block is the unit.
- *Build at `2dccf08`: the `validate_skill_preload` early returns for a missing `actors` and
  for a `path` from which no skill name derives returned `Ok(())`.* Lost: unreachable behind
  R5, but a control that returns without a finding when it cannot evaluate is the fail-open
  shape CI1 names, and a regression in R5 would have surfaced nowhere (Warden N3). Now: both
  refuse, exit 2.

**Amendment of 2026-09-29, revision 5 unchanged** — readings of the revision-5 text as landed,
closed after Forge's implementation at `190c620` reported them contradictory or silent. Each
entry names the reading the text permitted and the one now locked. Three confirm the landed
behaviour; the first reverses it.

- *R11 rev 5 as landed: predicate 1 said the first line is exactly `---` (a CRLF file →
  `line 1`), while the grammar's prose and the block-wide criterion said a CRLF file → `no
  closing fence`; the build at `190c620` implemented the criterion by tolerating `---` followed
  by CR on the opening fence only.* Lost: the tolerance is a one-line exception to a grammar
  whose point is having none — the opening fence would be held to a looser match than the
  closing one with no one-sentence reason for the difference (V-Consistency), and it is a
  mechanism for a shape no definition carries (V-Simplicity). Now: predicate 1 as written; a
  CRLF file refuses as `line 1`. Rejected: keeping `no closing fence` for the CRLF case — the
  locator is no more informative (neither names CRLF, and a reader who looks sees a `---` line
  at both ends either way), so it bought an exception for nothing. The other reading refused
  with the same exit; only the locator differed, which is why it was contradictory rather than
  wrong. Code change: one arm (the opening-fence match) and the two tests that assert `no
  closing fence` on a CRLF input, one in `libs/canon-record-check-core`, one in
  `cmd/puck/tests/`.
- *R11 rev 5 as landed: silent on whether a block with no closing fence and an earlier line
  outside predicates 2–5 refuses as `no closing fence` or as that line.* Lost: "first failing
  line" is a statement about the block's lines, and the block is the lines between the
  fences — without a closing fence there is no block for the predicate to range over
  (P-CheckCoversTheClaim CC1(a), key parity: the line predicates are keyed on the block). Now:
  fences before lines; `no closing fence` wins. Confirms the build.
- *R11 rev 5 as landed: the two derivation-branch refusals stated with no order, so an entry
  with no `actors` and a nameless `path` could refuse with either text.* Lost: two candidate
  texts for one input is a refusal that could differ between builds of the same spec, and the
  N3 tests can pin only one (P-TrustworthySignal — a signal that could report either of two
  things means neither). Now: no `path` returns (R10), then no `actors` refuses, then no skill
  name refuses — presence before derivation. Confirms the build; adds two unit tests (R11, R17).
- *§1.8 rev 5 as landed: "every rev-4 refusal text is unchanged by this".* Lost: the claim was
  derived over the spec's own rev-4 criteria and stated over every rev-4 refusal — a
  conclusion wider than the check's range (P-CheckCoversTheClaim CC1(c), re-reading is not
  completeness). Forge's rev-4 test for a valid `tools: Read` followed by an indented `- Write`
  refused as `unparsed tools` under rev 4 and as `unparsed frontmatter … line 5` under rev 5.
  Now: the claim is scoped to the spec's own criteria and the changed shape is named, with the
  rev-5 attribution locked as a criterion. Confirms the build.

### 1.9 Superseded readings (revision 5 → 6), kept with the reason each lost

- *R11 rev 5: the closed line grammar alone, with the claim that correspondence with Claude
  Code's reading "holds by construction of the element grammar".* Lost: Warden's final review
  of the build at `190c620` (relayed in the revision-6 dispatch; Claude Code was not run) found
  three inputs the grammar accepts that Claude Code 2.1.284 reads differently (unverified). **Typed scalars:** a roster element the YAML 1.2 core schema
  resolves to a non-string — `skills: [a-skill, true]` is `["a-skill","true"]` to the check and
  `["a-skill"]` to Claude Code, which parses the block as YAML and keeps only string
  members; `skills: null` is `["null"]` to the check and `[]` to Claude Code, which
  treats null as empty; and the same premise breaks keys — `true: a` and `True: b` are two keys
  to predicate 4 and one duplicate to YAML. **Lone CR:** YAML 1.2 treats a lone CR as a line
  break and the check split on LF only, so `description: d<CR>"x` passed the check and is a
  parse error in Claude Code, which then drops the whole frontmatter. **Multi-line quoted
  non-roster value:** `description: "foo` / `skills: a-skill` / `color: bar"` — three
  column-0 `key: value` lines to the check, one folded string to YAML, so Claude Code sees no
  `skills` key. Peter ruled on 2026-09-29 (brain activity 5816): parse with a real YAML
  library now. Replaced by two layers — the line grammar, extended with a no-CR predicate and
  a plain-scalars-only predicate for non-roster values, then a `yaml-rust2` `0.13.0` parse
  with string-only type rules, reserved tokens refused by text, and a reconciliation of the
  parsed keys against the line keys. Rejected: one more grammar round (Peter's option 3) —
  each round had closed the shapes someone had named, and the typed-scalar class is a property
  of resolution, not of the line's bytes; landing revision 5 and moving the three divergences
  onto `#3740` (the recommended option 1) — the divergences change what the check reads for
  the three roster keys, so they are this check's, not the agent-definition layer's; parsing
  YAML in full with no line grammar on top (the option §1.7 and §1.8 rejected) — the parser's
  accepted set is larger than S and its locators are the parser's, so the grammar stays on
  top and the parser sees only what it accepted.
- *R11 rev 5: the refusal locator set `line <n>` and `no closing fence`.* Lost: layer 2 can
  fail on a block with no offending line (zero documents, more than one, or a non-mapping
  document). Now: `no mapping` joins the set; a `ScanError` maps to `line <n>` through the
  crate's 1-based marker plus one; a typed key or value names its key's line; a swallowed
  line names itself. Rejected: carrying the parser's message in the line — its wording is the
  crate's and would drift with it.
- *R11 rev 5: duplicate keys refused only by predicate 4's exact-text rule.* Lost: `true:` and
  `True:` are one YAML key. Now: a parse-level duplicate is a `ScanError` and refuses; the
  divergence from Claude Code, which keeps the last value, is deliberate and recorded in §6.
- *R11 rev 5: the live positive control asserted "the canon root holds a skill entry" by
  substring.* Lost: `RECORD-FORMAT.md` line 88 carries `kind = "skill"` in prose and satisfied
  the guard while the reader never ran (Warden Q4, hollow guard). Now: keyed on a parsed
  record through the library's own reader, plus a seeded control that proves the reader ran
  over a real copy of the tree.
- *§6 rev 5: the filename proxy's fail-open — a session agent configured under a filename
  other than `Puck.md` — stated as a "named residual, not a deferral", with "no mechanism
  fires it".* Lost: Charon A1 — the label is outside P-Defer DF1, whose outcomes are
  exhaustive and hold no slot for a residual that nothing fires and no cadence resurfaces.
  Peter ruled (activity 5802, option 1): build a session-start check. Now: closed by
  mechanism — R19 and R20. Rejected: parking it on the routing-batch-close cadence (option
  "park both") — a human cadence cannot see a per-machine settings file; amending P-Defer to
  admit a residual outcome — it would license the shape DF1 exists to forbid.
- *§6 rev 5: Warden N2 (the `Task` → `Agent` alias map) parked with a cadence naming
  `#3732`.* Lost: Charon P2 — `#3732`'s case list does not include it, so the cadence named
  nothing that would resurface it. Now: the `Task`/`Agent` pair is closed by a mechanical
  tripwire — an actor spec naming `tool:Agent` or `tool:Task` fails `malformed-record` in
  `just ci` the first time a record reaches the residual (Charon's mechanical option,
  adopted: one string compare, closed); the rest of the map, whose size is unknown, is parked
  on `#3732` case 7, run on a CLI version change (amended below; revision 6 as landed parked
  it on the routing-batch-close cadence).
- *§6 rev 5: `#3740` a "named residual" of this spec.* Lost: the same A1 finding. Peter ruled
  (activity 5802, option 2): park it, reviewed at each routing-batch close. Now: parked in
  §3, with the scope split stated — what this check's parse layer now covers and what stays at
  the agent-definition layer.
- *Header and §1.6 rev 5: the revision-3 sentence and §1.6's "Replaced by:" line carried the
  revision-4 wording ("never counted as preloaded") written in place.* Lost: Charon
  (suppressed, cheap) — a superseded reading rewritten in place is the erasure
  P-PreserveDecisionSpace forbids, and §1.7 already records the rev-4 rewording as its own
  entry. Now: revision 3's own text restored in both places; the rev-4 wording lives in §1.7.
- *R11 and §1.8 rev 5: "the live `agent-verify-skill` entry".* Lost: the entry is declared
  `parked` in the record (`plugin-public/canon/principles/P-VerifyInheritedState.md`, `status
  = "parked"`); "live" was a misstatement. Now: "the parked `agent-verify-skill` entry".
- *R11 rev 5's live positive control, "the tool prints no `refused: unparsed` line", read as
  true of the branch.* Lost: under the parse layer it is false — two of the thirteen
  definitions carry a `: ` inside their `description:` and refuse at layer 2 (measured
  2026-09-29; criterion in R11). Now: stated as a prerequisite the landing change carries,
  with the two files named. Rejected: modelling Claude Code's quoting retry so the check
  accepts what Claude Code accepts — it re-hand-rolls behaviour never measured by a
  run, on the side (acceptance) where an error is silent; a layer-1 predicate refusing `: ` in
  a non-roster value — the parser already refuses it with a locator, and a second rule for
  the same input is the V-Simplicity cost for no reach.

**Amended 2026-09-29, revision 6 unchanged.** Seven points found by Forge implementing revision
6 at `c209d75`, each closed above; the rulings are in §6 and the criteria in R11, R19, R20 and
R21.

- *R11 rev 6: "YAML folds all three lines" for the column-0 block `description: "foo` /
  `skills: a-skill` / `color: bar"`, and the rule-5 seam criterion built on that input.* Lost:
  Forge ran `yaml-rust2` `0.13.0` on it and got `ScanError` "invalid indentation in quoted
  scalar" — the scanner refuses a quoted continuation whose column is below the value's indent,
  which `fetch_value` sets one past the key's column (`src/scanner.rs` lines 1919, 2364, 2461;
  re-read by DaVinci). So the block refuses at rule 1, and in production predicate 7 refuses it
  first; every fixture outcome is unchanged. Now: rule 5 is reachable only at the seam, with
  the continuation lines indented; the seam has four tests, the column-0 form pinned as `line
  3` at rule 1 so a crate bump that starts folding announces itself; S-REC-34's explanation
  corrected. This is the one criterion whose expected input changes, and it changes to what
  the build at `c209d75` already tests.
- *R11 rev 6: no locator for a parsed key beyond the line keys.* Lost: the branch is unreachable
  while layer 1 holds and was left undefined, so a regression would land on an unstated line.
  Now: the line after the last block line — the closing fence's line, as for a `ScanError` at
  end of input — with a seam test.
- *R19 rev 6: "a skills: line on this agent's definition".* Lost: the apostrophe is outside the
  charset R19 holds the line to and the criterion regex refuses. Now: "this agent definition",
  as Forge shipped.
- *R19 rev 6: "finish within 5 s" with no mechanism and no criterion.* Lost: a blocking read
  honours a bound only when stdin closes. Now: a helper thread under a 5 s timed wait and a
  1 MiB cap, both stated in R19 with a criterion each; the divergence from `upstream drift`'s
  reader stated with its reason.
- *R20 rev 6: "`check-hooks.py -v` names `bin/puck` with `canon session-agent`".* Lost: `-v`
  logs the script's name and never its `args`, so the clause cannot be met and would not key
  on the verb if it were. Now: the `misspelled-verb` case in `scripts/test-check-hooks.py`,
  which turns the gate red on the seeded misspelling. Rejected: `-v` printing `args` — a gate
  change for weaker evidence.
- *R11 rev 6: the reserved-token rule's placement stated by implication across rules 2–4.*
  Not lost — Forge's placement matches — but stated in one place now: part of rules 2, 3 and
  4, after rule 1, so a `true`/`True` duplicate is a `ScanError` and never reaches it.
- *R21 rev 6: "its `hashlink 0.12.1` requirement adds a second `hashlink`".* Lost: the
  requirement is a caret range and resolved to `0.12.2`, and it enables `foldhash 0.2.0`
  through `hashbrown 0.17.1` beside the lockfile's `0.1.5`. Now: both pairs named as the
  expected `cargo deny` warnings; `hashbrown`'s own pair predates this change on `main`.

**Amended 2026-09-29, revision 6 unchanged — after the final reviews.** Warden's review of
the build at `c209d75` (approved with conditions; its findings F1–F6 relayed in the dispatch
of 2026-09-29, every Claude Code 2.1.284 and Bun 1.4.2 claim in them unverified, not run) and Charon's review of the spec at `1823080` (conforms with concerns;
round D in the `review-rounds-2026-09-29` review record (not in this repository)).
Each entry names the reading revision 6 carried and the one now locked.

- *R11 rev 6, predicate 7: "the first byte of the value is not one of the nineteen YAML
  indicator characters".* Lost: Warden F1 — a deny-list of bytes once more (control-integrity
  CI2's anti-example, the third time in this spec's history): `+0x1F`, `+0o17`,
  `0x8000000000000000` and `0o1000000000000000000000` begin with no indicator, pass the
  grammar, are `Yaml::String` to `yaml-rust2` `0.13.0` and numbers to Bun, after which Claude
  Code's typing nulls the value. Now: a non-roster value's first byte is in `[A-Za-z]`; every
  numeric form refuses at layer 1, and rule 4's numeric arms are pinned at the seam. Rejected:
  adding `+`, `-`, `.` and the ten digits to the indicator list — the same list, fourteen
  bytes longer, with the next unlisted first byte still open.
- *R11 rev 6, predicate 6: "No CR".* Lost: Warden F1 — a NUL in the last block line's value
  passes every predicate, is end of input to the crate (the parse succeeds, every line key is
  present, rule 5 cannot see the truncation) and a parse error to Bun, so Claude Code loads no
  agent where the check counts one. Now: no C0 control byte but TAB, and no `0x7F`, anywhere
  in the block, with CR and NUL as the two instances whose readings were compared. Rejected: a
  separate no-NUL predicate — two predicates for one byte class with no one-sentence reason
  for the split (V-Consistency).
- *R11 rev 6: no rule on a key's spelling beyond predicate 2's charset and predicate 4's exact
  duplicate.* Lost: Warden, below threshold but closed and nearly free — Claude Code 2.1.284
  has key normalising (strip `-` and `_`, lowercase) that does not apply to agent definitions
  in that version (unverified); the version that wires it would read `Tools:` as `tools:` while the check
  reads it as an absent key. Now: predicate 8 refuses a key whose normalised form is a roster
  key unless spelled exactly. Rejected: normalising keys in the check to match — a second
  reader modelled on code that is not running (V-Simplicity), and a wrong guess about which
  version wires it.
- *R11 rev 6: session-levelness keyed on the filename `Puck.md` (R11) and on the payload's
  `agent_type` (R19), with nothing holding `name` equal to the filename stem.* Lost: Warden F3
  — `agent_type` is the frontmatter `name` in plugin form, so a `Puck.md` named otherwise, or
  another file named `Puck`, gives the two checks two answers. Now: layer-2 rule 6 refuses a
  definition whose `name` is absent or differs from its filename stem, locator `name is not
  <stem>`; all thirteen comply (measured 2026-09-29). Rejected: R19 comparing against a name
  read from the tree — R19 reads no file by design (P-LeastAuthority, its own anchors); R11
  keying session-levelness on `name` instead of the filename — the same gap from the other
  side, since nothing would then hold the filename to the name.
- *R11 rev 6: `tool:Read` "→ no `malformed-record` line", and the S-REC-14 fixture family
  on `tool:Read`.* Lost: Warden F2 — with `memory:` set and `tools:` explicit, Claude Code
  appends `Read`, `Write` and `Edit` (behind a setting; `sub-agents.md`
  line 623), so `Sage.md` and `Margin.md` are in Claude Code's `tool:Edit` and not in the
  check's — the omission side. Now: `tool:Read`, `tool:Write` and `tool:Edit` actor specs fail
  `malformed-record` as auto-granted names, the same mechanism as the aliased pair; the
  fixture family moves to `tool:Bash` with `Bash`/`Glob` rosters. This REVERSES one rev-6
  criterion and changes the input of the S-REC-14 family; every outcome in that family is
  unchanged. Rejected: modelling the grant (append the three names when `memory:` is present
  and `tools:` explicit) — the grant is behind a user setting the tree cannot see, so the
  check would compute a different set per machine, the failure the filename proxy's design
  already refused once.
- *R19 rev 6: the panic hook pinned by a unit test that injects a panic in the line builder.*
  Lost: Warden F5 — the unit test proves the hook handles a panic, not that `run()` installs
  it before anything can panic. Now: a black-box test drops the stdout read end so the
  notice's `println!` panics on a broken pipe, and expects exit 0 with the prefixed stderr
  line.
- *R19 rev 6: the cap criterion with stdin closed after the write.* Lost: Warden F6 — with
  stdin closed, a build without the `take` cap reads the whole payload, parses it and prints
  `reason=ok`, which the criterion did catch, but a build without the timed wait passed both
  stdin criteria as long as the harness closed stdin. Now: S-AGT-6 holds stdin open with a 3 s
  deadline, below the 5 s bound, so a build without the cap misses it; S-AGT-7 holds stdin
  open with a 10 s deadline, so a build without the timed wait never exits. The 1 024-pad
  control closes stdin, and says so.
- *§1.9 rev 6, previous amendment: "revision 3's own text restored in both places".* Lost:
  Charon F1 — the header was restored at `f8c8a82`'s wording and §1.6's "Replaced by:" line
  was not; it still read "never counted as preloaded". Now: §1.6 reads "a session-level actor
  is never preloaded, only a step counts", which is `f8c8a82`'s text; the claim is checked by
  `grep -n "never counted as preloaded"`, whose hits are §1.7's own entry, §1.9's earlier
  entry that quotes the rev-4 wording, and this entry — none in §1.6 (run 2026-09-29, four
  hits, all outside §1.6).
- *R21 rev 6: Sage's evaluation cited at a memory note, and no maintenance assessment
  recorded.* Lost: Charon F3 — a memory file is not a durable citation, and the tier review
  P-SecurityLayered names has a maintenance column the requirement left blank. Now: the
  persisted evaluation is cited, and R21 carries the release dates, the README's
  "basic maintenance" with the successor crate and shared maintainer, the RustSec zero with
  its control, `arraydeque`'s dormancy, and Warden's checksum verification, labelled relayed.
- *§1.9 and §6 rev 6: the rest of the alias map "parked on the routing-batch-close cadence
  with the other parked entries".* Lost: Charon F4 — canon records that cadence as ending once
  the twelve loaded rules are routed (`P-VerifyInheritedState.md` line 174, the
  `render-generated-resident-rule-3` entry's own cadence names the successor), so the park
  would have outlived its cadence. Now: parked on `#3732` case 7 — "Claude Code's tool-name
  alias map (`Task` -> `Agent`, plus any others): has it changed?" — with `#3732`'s cadence, a run on a CLI version change, which
  `puck upstream drift` (`#3336`, registered in `plugin-public/hooks/hooks.json`) notices;
  the alias change itself is detected by nothing in the tree, and `#3550` is open and
  unbuilt (case 7 added by Puck on 2026-09-29; the task body read by DaVinci the same day).
- *`RECORD-FORMAT.md` rev 6: two Claude Code facts outside the unverified sentence — the
  duplicate-key last-wins and the alias map — unlabelled.* Lost: Charon F5 — the same V1
  finding at two more sites. Now: each carries the label in place.
- *R11 rev 6 and S-REC-35: "the shape in the tree today", "this is false on the branch as of
  `c582d29` and is a prerequisite the landing change must carry".* Lost: Charon F6 — done at
  `c209d75`. Now: past tense, naming the commit.
- *R11 and §6 rev 6: the aliased actor-spec refusal anchored to "P-Defer DF1 — fire the
  trip-wire at the last point the option is still cheap to exercise".* Lost: Charon F7 — that
  sentence is P-Defer's timing axis, which its body separates from DF1 ("this is the timing
  axis; DF1 is the firing-mechanism axis"). Now: anchored to P-Defer (timing) at both sites,
  and the two new refusals of this amendment anchored the same way.
- *§3 rev 6: `#3740` parked "at each routing-batch close" with no word on that cadence's
  end.* Not lost — the cadence is Peter's ruling (activity 5802) — but the successor question
  Charon raised is recorded in §3 as open, not ruled: whether the park inherits "each
  canon-item approval commit" is Peter's call, and the task body says so.
- *R11 rev 6, previous amendment: rule 6 placed in layer 2 with no word on which function
  applies it, while the reconciliation seam's criterion (c) expects `Ok` from "the layer-2
  function" on a block with no `name` key.* Lost: found by Forge building the final
  amendments at `9e0f3c2` — if the layer-2 function applies rule 6, it refuses (c)'s block
  as `name is not <stem>`, and the two texts cannot both hold. Now: rule 6 stays layer-2
  rule 6 in the numbered order and in every cross-reference (R19, §6), but the function the
  seam tests call runs rules 1–5 over the block and returns the `name` text; the per-file
  reader, which holds the filename stem, applies rule 6 over that text and is the only
  caller that does. The seam function's inputs stay the block text, the line-key list and
  the first file line. This confirms the split Forge built (`parse_layer` returning the
  parsed block and its `name`; `parse_frontmatter` comparing it to the stem); no criterion's
  input or outcome changes, and one criterion is added under the rule-6 block pinning that
  the seam function takes no stem and returns `Ok` on `name: C`. *Anchors: P-TestableByDesign
  — "inject only what needs it — a collaborator with no testability or swap value is not
  injected": the seam exists for the rules layer 1 makes unreachable (rule 4's numeric arms,
  rule 5), and rule 6 is reached through the binary, so a stem parameter on the seam buys no
  reach and costs every seam test a fourth input; P-CheckCoversTheClaim CC1(a), key parity —
  (c)'s `Ok` is a claim that the parser saw every line, keyed on the line-key list, and an
  `Ok` that also depended on a `name` would be keyed on an attribute the claim is not about;
  V-Simplicity — the smallest mechanism is the seam signature already built.* Rejected: rule
  6 inside the seam function with a `stem` parameter — every seam test gains a `name` line
  and a stem argument, and (c)'s `Ok` would then witness two properties at once, so a
  regression in either reads as the other; renumbering rule 6 out of layer 2 as a third
  layer or a separate identity check — the behaviour is unchanged and every "layer-2 rule 6"
  cross-reference in R11, R19, §1.9 and §6 would move for no observable difference
  (V-Maintainability — "changes land minimally; a fix isolates to the smallest possible
  surface").

**Amended 2026-09-29, revision 6 unchanged — final text fixes before landing.** Five points
from the confirming reviews at `5b891b5`/`7a52e2d` (Charon N1, N3, N4; Warden, Low) and
Peter's ruling on the cadence successor. Each names the reading revision 6 carried and the one
now locked.

- *§3 rev 6: `#3740`'s cadence successor "open, for Peter, not ruled"; the opt-out-polarity park
  and the record's `agent-verify-skill` entry on "each routing-batch close" with no successor.*
  Lost: Peter ruled 2026-09-29 (brain activity 5882, option "Add the successor") — every park on
  the routing-batch-close cadence keeps it while routing continues, then switches to each
  canon-item approval commit, the successor `render-generated-resident-rule-3` already names.
  Now: §3 states the ruling for both parks and the open question is closed as ruled; the
  record's `agent-verify-skill` entry carries the same cadence wording, and its `tracked-by`
  moves from `#3716`, which closes at this landing, to `#3524`, the pipeline task that routes
  the loaded rules.
- *§6 rev 6 (predicate 8), R11's session-level clause, §1.9 and §6's alias-map park: the
  CLI-version re-run "fired by `#3550`'s version-drift tripwire".* Lost: Charon N1 — `#3550` is
  open and unbuilt, so the text named a mechanism that does not exist. The version-change
  notice that exists is `puck upstream drift` (`#3336`, done, registered in
  `plugin-public/hooks/hooks.json`). Now: every site names `upstream drift` as the notice of a
  CLI version change and states that nothing in the tree detects the behaviour change itself;
  predicate 8's rejected alternative says the same — the notice sees the version, not that the
  version wired the normaliser.
- *§6 rev 6: the auto-grant refusal anchored to "P-SecurityLayered — the grant is behind a user
  setting the tree cannot see, and the check does not guess it".* Lost: Charon N3 —
  `P-SecurityLayered.md` carries no such clause. Now: the statement's own sentence is quoted —
  "a control is itself software, so it fails closed — a control that errors denies rather than
  passes through" — and the user-setting point follows it as the application, not the anchor.
- *Header rev 6: Warden's final findings "relayed in the dispatch of 2026-09-29 and are not
  persisted".* Lost: Charon N4 — false since `92498a3`, which persisted them as round E of
  the `review-rounds-2026-09-29` review record (not in this repository). Now: the
  header names round E and the commit.
- *§6 rev 6, S-AGT-8: red "for a build that installs the hook late or not in `run()`".* Lost:
  Warden (Low) — "late" is ambiguous; the panic is at `println!`, after the read. Now: red for a
  build that installs the hook after the notice is printed, or never.

## 2. Scenarios

| id | Given | When | Then |
|---|---|---|---|
| S-REC-1 | `plugin-public/canon` on this branch | `puck canon check-records --canon-root plugin-public/canon --repo-root . --min-records 1` | exit 0; `ok: 1 record(s) over N canon file(s); 4 clause(s), 7 implementation(s), 20 edge(s)` |
| S-REC-2 | the same, `plugin-public/hooks/task-load` renamed | the same command | exit 1; `FAIL principles/P-VerifyInheritedState.md task-load-task-row-cue path-unresolved: plugin-public/hooks/task-load` |
| S-REC-3 | the same, the sentence "A task row is a claim a previous session filed" edited in `task-load` | the same command | exit 1; `… task-load-task-row-cue c1 anchor-not-found: plugin-public/hooks/task-load` |
| S-REC-4 | the same, `puck-resident.md` rule 3 reduced to its heading | the same command | exit 1; four lines `… resident-rule-3 c1|c2|c3|c5 anchor-not-found: plugin-public/rules/puck-resident.md` (c1's anchor runs from the heading into the roster sentence, so it goes red too) |
| S-REC-5 | the same, `resident-rule-3` entry removed from the record | the same command | exit 1; four lines `… c1 no-live-cover`, `c2 no-live-cover`, `c3 no-live-cover`, `c5 no-live-cover` |
| S-REC-6 | the same, `agent-verify-skill` declared `live` | the same command | exit 1; `… agent-verify-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts` |
| S-REC-7 | the same, `agent-verify` added to all four implementers' `skills:` | the same command | exit 0 (they are not the computed actors) |
| S-REC-12 | the same, a `skills: [agent-verify]` line added to `Puck.md`, entry still `parked` | the same command | exit 0 (a session-level actor's `skills:` line is not evidence) |
| S-REC-13 | the same as S-REC-12, entry declared `live` | the same command | exit 1; the S-REC-6 line, unchanged |
| S-REC-14 | a fixture with `A.md` (`tools: Bash`, `skills: [a-skill]`) and `B.md` (no `tools:` line), entry `actors = "tool:Bash"` declared `live` | the same command | exit 1; `… skill-preload: plugin-public/agents/B.md does not list a-skill` |
| S-REC-15 | S-REC-14 with `disallowedTools: [Bash]` on `B.md` | the same command | exit 0 |
| S-REC-16 | a fixture with `Puck.md` (`skills: [a-skill]`) and `Forge.md` (no `skills:` line), entry `actors = "all"` declared `live`, no step | the same command | exit 1; exactly one `FAIL` line: `… skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts`; nothing names `Forge.md` |
| S-REC-17 | S-REC-14 with `B.md`'s `tools:` line replaced by `tools:` and an indented `- Read` on the next line | the same command | exit 2; `refused: unparsed tools in plugin-public/agents/B.md`; no `FAIL` line, no `ok:` line |
| S-REC-18 | a fixture whose `kind = "skill"` entry has `path = "SKILL.md"` (a real file at `--repo-root`), declared `parked` | the same command | exit 1; `… malformed-record: path SKILL.md names no skill` |
| S-REC-19 | S-REC-14 with `B.md`'s line replaced by `tools: [Read, Write` (no closing bracket) | the same command | exit 2; `refused: unparsed tools in plugin-public/agents/B.md`; no `FAIL` line, no `ok:` line |
| S-REC-20 | S-REC-18 where that entry holds the only `covers` edge for `c1` | the same command | exit 1; two lines: the S-REC-18 line and `… c1 no-live-cover` |
| S-REC-21 | S-REC-17's `B.md` (block-list `tools:`) with a record holding no `kind = "skill"` entry | the same command | exit 0; the `ok:` line — the agents directories are never read |
| S-REC-22 | S-REC-14 with `B.md`'s line replaced by `tools: Read, *` (H1) | the same command | exit 2; `refused: unparsed tools in plugin-public/agents/B.md`; no `FAIL` line, no `ok:` line |
| S-REC-23 | S-REC-14 with `B.md`'s `tools:` line followed by an indented `  Bash, Skill` line (H2) | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 4`; no `FAIL` line, no `ok:` line |
| S-REC-24 | S-REC-14 with `description: A --- B` as line 3 of `B.md` (H3) | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3`; no `FAIL` line, no `ok:` line |
| S-REC-25 | a fixture with `plugin-public/agents/Puck.md` and `plugin-private/agents/Puck.md`, both `skills: [a-skill]`, entry `actors = "all"` declared `live`, no step | the same command | exit 1; exactly two `FAIL` lines, `… plugin-private/agents/Puck.md is session-level, only a step counts` then `… plugin-public/agents/Puck.md is session-level, only a step counts` |
| S-REC-26 | S-REC-14 with `B.md`'s line replaced by `skills: [a-skill, true]` | the same command | exit 2; `refused: unparsed skills in plugin-public/agents/B.md`; no `FAIL` line, no `ok:` line |
| S-REC-27 | S-REC-14 with `skills: null` on `B.md` | the same command | exit 2; `refused: unparsed skills in plugin-public/agents/B.md` |
| S-REC-28 | S-REC-14 with `color: yes` as line 3 of `B.md` | the same command | no `refused:` line; the run proceeds (`yes` is a string under the core schema and the crate) |
| S-REC-29 | S-REC-14 with `color: True` as line 3 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` |
| S-REC-30 | S-REC-14 with `color: Null` as line 3 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` (reserved token; the crate alone would accept it) |
| S-REC-31 | S-REC-14 with `model: 1.0` as line 3 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` |
| S-REC-32 | S-REC-14 with `true: a` as line 3 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` |
| S-REC-33 | S-REC-14 with `description: d<CR>"x` as line 3 of `B.md` (one LF-line holding a CR) | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` |
| S-REC-34 | S-REC-14 with `description: "foo` / `skills: a-skill` / `color: bar"` as lines 3–5 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` (predicate 7 at the `"`; to `yaml-rust2` `0.13.0` the column-0 form is a `ScanError`, not a fold, so rule 1 would name the same line — rule 5 is reached only at the seam, R11) |
| S-REC-35 | S-REC-14 with `description: a: b` as line 3 of `B.md` (the shape `Pixel.md` and `Wyrd.md` carried until `c209d75`) | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` |
| S-REC-36 | a fixture whose `kind = "skill"` entry has `actors = "tool:Agent"`, declared `parked` | the same command | exit 1; `… malformed-record: actors tool:Agent is an aliased tool name` |
| S-REC-37 | a `B.md` whose lines are `---` and `---` with nothing between | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: no mapping` |
| S-REC-38 | S-REC-14 with `description: +0x1F` as line 3 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 3` (predicate 7: a `Yaml::String` to the crate, a number to Bun as read) |
| S-REC-39 | S-REC-14 with a NUL byte as the last byte of the last block line's value in `B.md` (`color: red` then `0x00`, then the closing fence) | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line <n>` naming that line (predicate 6: end of input to the crate, a parse error to Bun as read) |
| S-REC-40 | S-REC-14 with `Tools: Read` as line 4 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: line 4` (predicate 8) |
| S-REC-41 | S-REC-14 with `name: C` as line 2 of `B.md` | the same command | exit 2; `refused: unparsed frontmatter in plugin-public/agents/B.md: name is not B` (rule 6) |
| S-REC-42 | a fixture whose `kind = "skill"` entry has `actors = "tool:Read"`, declared `parked` | the same command | exit 1; `… malformed-record: actors tool:Read is an auto-granted tool name` |
| S-AGT-1 | any | `printf '{}\n' \| puck canon session-agent` | exit 0; empty stdout |
| S-AGT-2 | any | `printf '{"hook_event_name":"SessionStart","agent_type":"puck:Puck"}\n' \| puck canon session-agent` | exit 0; one JSON object; `additionalContext` begins `SESSION AGENT: reason=ok`; no `systemMessage` |
| S-AGT-3 | any | the same with `"agent_type":"puck:Forge"` | exit 0; `reason=not-session-agent`; the line names `Forge` and `Puck`; `systemMessage` equals `additionalContext` |
| S-AGT-4 | any | the same with no `agent_type` field | exit 0; `reason=no-agent`; `systemMessage` present |
| S-AGT-5 | the staged plugin with R20's registration | `python3 scripts/check-hooks.py` | exit 0; with the registration's verb misspelled (the `misspelled-verb` case of `scripts/test-check-hooks.py`), exit 1 |
| S-AGT-6 | any | a SessionStart payload with `agent_type` `"puck:Puck"` and a `pad` member of 1 048 576 `A` characters, written to `puck canon session-agent`'s stdin pipe, which is then HELD OPEN | exit 0 and empty stdout before a 3 s deadline (cut at the 1 MiB cap, no wait for end of input); the control, `pad` of 1 024 characters with stdin closed after the write → `reason=ok` |
| S-AGT-7 | any | `puck canon session-agent` with its stdin pipe held open, never written, never closed | exit 0 and empty stdout before a 10 s deadline |
| S-AGT-8 | any | `puck canon session-agent` spawned with stdout piped and the pipe's read end dropped, then `{"hook_event_name":"SessionStart","agent_type":"puck:Forge"}` written to stdin and stdin closed | exit 0; stderr's first line begins `puck canon session-agent:` (the notice's `println!` panics on the broken pipe; the hook installed in `run()` turns it into exit 0) |
| S-AGT-9 | any | the same as S-AGT-2 with `"source":"resume"`, and with `agent_type` absent | exit 0; `reason=inconclusive`; `systemMessage` absent; never `reason=ok` |
| S-REC-8 | the same, record block deleted | the same command | exit 2; `refused: 0 record(s) found, --min-records 1` |
| S-REC-9 | a fixture on `main` with one `wire` entry | the same command | exit 1; `… wire-on-trunk` |
| S-REC-10 | a canon root of forty files with no `toml` block | `--min-records 0` | exit 0; `ok: 0 record(s) over 40 canon file(s); 0 clause(s), 0 implementation(s), 0 edge(s)` |
| S-REC-11 | a statement rewritten so `c2`'s sentence no longer appears | the same command | exit 1; `… c2 clause-not-in-statement` |

## 3. Out of scope

- **Coverage by class.** The check does not require a `mechanism` per clause; whether a clause
  should have one is the routing decision. No tripwire needed: the record makes the absence
  readable and the review that lands a record reads it.
- **Meaning drift in resident rule 3 with its anchored sentences intact.** R9 catches a cut or a
  rewording of any anchored sentence; it cannot catch an edit that keeps the sentence and changes
  a neighbour's meaning. **Parked**, not deferred: decision content = generate resident rule 3
  from the statement so the text cannot drift (`#3525` — render filters on the record; `#3286`'s
  reconciliation check is the older name for the same gap); anchor = P-GuaranteeByMechanism;
  cadence = reviewed at each routing-batch close (activity 5172's cadence) while the twelve loaded
  rules are being routed, then at each canon-item approval commit once they are; the event that
  un-parks it is `#3525` landing, which replaces the hand-written paragraph with a generated one.
  Recorded IN the record as the `parked` entry `render-generated-resident-rule-3`
  (`tracked-by = "#3525"`), so the check reports it beside the live entries. This is the
  disposition the routing proposal's batch-1 "Gap" asked for; flagged for Peter in
  the `coverage` review record (not in this repository) §4.
- **Emission of a hook's text.** R9 proves the anchor is in the source file, not that the hook
  prints it; that belongs to `scripts/test-stash.py` / `scripts/test-task-load.py`, which today
  assert neither cue. A separate task for the implementer, named in
  the `coverage` review record (not in this repository).
- **Opt-out polarity (every file in `canon/` must carry a record).** Parked: content = flip R3 to
  opt-out with an explicit exclusion list that shrinks as items are routed; anchor =
  P-TrustworthySignal's opt-out clause; cadence = reviewed at each routing-batch close while
  the twelve loaded rules are being routed, then at each canon-item approval commit once they
  are (Peter, 2026-09-29, brain activity 5882 — the same successor
  `render-generated-resident-rule-3` names).
- **Scanning prose citations for mechanisms (`#3463`).** This check reads the record, not the
  body's prose. `#3463` stays open on its own terms.
- **Frontmatter that breaks Claude Code's parse, beyond what this check reads (`#3740`).
  Parked**, ruled by Peter 2026-09-29 (brain activity 5802, option 2): decision content =
  parse every shipped component's frontmatter — agents, skills, commands — as YAML the way
  Claude Code does, at the agent-definition layer (`scripts/check-frontmatter.py` or its
  successor), refusing `---` inside a block and a value that does not parse; anchor = P-Defer
  DF1's third outcome; cadence = reviewed at each routing-batch close while the twelve loaded
  rules are being routed, then at each canon-item approval commit once they are (the
  successor ruled by Peter 2026-09-29, brain activity 5882). **How much of it this check now
  covers:** for the thirteen agent definitions, and
  only when some record carries a `kind = "skill"` entry (R11's lazy read), and only under
  this repository's `just ci`, a block that fails a strict YAML 1.2 parse, a typed value, a
  duplicate key, a lone CR and a `---` inside the block all refuse here (R11 layer 1
  predicate 3 and layer 2 rule 1). **What stays at the agent-definition layer:** every
  `SKILL.md` and command frontmatter, which this check never opens; an agent definition on a
  tree whose records carry no skill entry; Claude Code's quoting retry, which accepts some
  blocks this check refuses (the over-refusal is safe here and is not a model of Claude Code);
  and any gate on a definition's frontmatter as a whole — required keys — which is not a
  coverage claim this check prints (`name` matching the filename is no longer on this list:
  R11's layer-2 rule 6 holds it, for the agent definitions and under the same lazy read).
  The event that un-parks it is a routing decision that sends a canon clause to
  `scripts/check-frontmatter.py`, at which point that gate carries its own record.
  **The cadence's successor — ruled.** Canon records the routing-batch cadence as ending
  once the twelve loaded rules are routed: `P-VerifyInheritedState.md` line 174, the
  `render-generated-resident-rule-3` entry, names "each canon-item approval commit" as the
  successor for its own park. Charon asked whether `#3740`'s park inherits it (round D,
  2026-09-29, recommending yes). Peter ruled 2026-09-29 (brain activity 5882, option "Add
  the successor") that it does, and that the two other parks on the same cadence — the
  opt-out-polarity park above and the record's parked `agent-verify-skill` entry — inherit
  it too, so no park on this cadence outlives it.
- **`puck canon render` reading the record (`#3525`).** Render's prose filter is that task's.
- **Path-resolution security review of R8.** Charon named the missing lens: Warden reviews the
  built check's symlink and `..` handling before it lands. Not a spec item; a dispatch the lead
  makes.

## 4. Data model

The record schema is `plugin-public/canon/RECORD-FORMAT.md`, schema 1, normative for this check.
The check owns no state and writes nothing.

## 5. Verify contract

A downstream check establishes this spec was met by: (1) `cargo test -p puck check_records` green
with test names covering every reason id in R13 and every refusal in R2, R11 and R14, and one
test asserting a `FAIL`-line count of exactly 1 on the S-REC-16 fixture; (2) `just ci-repo` on the merged
trunk printing the `ok:` line with `1 record(s)` or more and zero `wire` entries; (3) S-REC-2,
S-REC-4 and S-REC-5 reproduced by hand on the trunk — a rename, a heading-only resident, a removed
entry — each red with the named reason; (4) `git grep -n "pub fn"
libs/canon-decisions-core/canon_decisions_core.rs` showing the ungated statement reader R7
requires, and `cargo test -p canon-decisions-core` still green; (5) `cargo test -p
canon-record-check-core` green with one test naming the byte-order choice over an in-memory
list, four naming the derivation-branch outcomes (no skill name; no actors; both absent,
naming `no actors`; no path, returning), four naming the layer-2 reconciliation seam
(indented fold → `line 4`; column-0 → `line 3` at rule 1; clean → `Ok`; more parsed keys than
line keys → `line 4`), and two naming rule 4's numeric arm at the seam (`effort: 3` and
`model: 1.0` → `line 4`), and the S-REC-22, S-REC-23, S-REC-24, S-REC-26 to S-REC-42 and
S-AGT-1 to S-AGT-4 and S-AGT-6 to S-AGT-8 seeds each present as a named integration test,
S-AGT-6 with its stdin held open; (6) `grep -A3
'name = "yaml-rust2"' Cargo.lock` showing `0.13.0` and R21's checksum, and `cargo deny check`
green with warnings on `hashlink` and `foldhash` only among what this change adds; (7)
`python3 scripts/test-check-hooks.py` exiting 0 with a case named `misspelled-verb` in its
output, and `python3 scripts/check-hooks.py` exiting 0 on the staged plugin; (8) the first
post-deploy session's injected context carrying `SESSION AGENT: reason=ok`, reported by Puck in
`#3716`'s task record.

## 6. Decisions of note

- **Subcommand of `puck canon`, not a new binary.** *Anchors: CLAUDE.md D16; V-Consistency.*
  Rejected: a `cmd/check-canon-records` binary — its own copy of the statement reader or a
  dependency edge the `puck` crate already has.
- **Exit 2 for refusal, 1 for findings.** *Anchors: P-TrustworthySignal — inconclusive is not
  failed.* Rejected: a single non-zero code — an apparatus red would be indistinguishable from a
  violation in the `just ci` output.
- **Whitespace-normalized byte search for anchors.** *Anchors: P-CheckCoversTheClaim — key
  parity, and the same normalization R7 uses for clauses.* Rejected: verbatim byte match — a
  reflow of resident reds the gate for nothing; regex anchors — invite a pattern that matches
  something other than the clause-bearing place.
- **`--min-records` as the positive control, not a hard-coded file name.** *Anchors: canon-review —
  never write a count into an item; P-CheckCoversTheClaim.* Rejected: asserting
  `P-VerifyInheritedState` by name in the justfile — a moved item fails for the wrong reason.
- **Actors by closed derivation over the agent population.** *Anchors: activity 5143;
  P-TrustworthySignal opt-out polarity.* Rejected: a hand list (round 1, U1); deriving actors from
  clause text (no computable map exists).
- **The session-level actor is `Puck.md` by filename, and its `skills:` line never counts.**
  *Anchors: P-TrustworthySignal — a signal means what it reports, and a `skills:` line that loads
  nothing is a signal that does not; P-CheckCoversTheClaim — a resolving lookup proves something
  exists under that key, never that it is the thing the key was meant to name. Basis: Puck's
  test, relayed by Peter 2026-08-18, record not located; the re-test is owed to `#3732` (the
  CLI-version re-run suite), case 1, run when `puck upstream drift` (`#3336`) notices a CLI
  version change — nothing in the tree detects the behaviour change itself; ruled
  "only a named step counts" 2026-09-28.* Rejected: the agent named by `"agent"` in the user's
  settings file — out of tree, so the gate's answer would differ per machine; `can-dispatch` as
  the proxy — dispatch capability and session-levelness are different properties that coincide
  today only, and the proxy would silently mis-classify a future subagent granted `Agent`.
  **The filename proxy's edge, closed by mechanism (R19, R20).** A session agent configured
  under any filename other than `Puck.md` is not detected as session-level by this check —
  its `skills:` line counts as evidence, and a declared `live` resting on it passes — because
  the wiring is in the user's settings file, outside the tree. Revision 5 called that a "named
  residual"; Charon A1 found the label outside P-Defer DF1, and Peter ruled (2026-09-29,
  activity 5802) to build the detector: `puck canon session-agent` runs at every session
  start and says, in the user's face, when the session's agent is not `Puck`. The two
  mechanisms compose: `check-records` computes from the tree alone and is the same on every
  machine; the session-start check reads the one fact the tree cannot hold, on the machine
  where it holds. *Anchors: P-Defer DF1 — "no mechanism (invalid — do the work now or build
  the detector)"; P-GuaranteeByMechanism.* Rejected: parking it on a review cadence — a
  cadence cannot see a per-machine setting; amending P-Defer to admit a residual outcome.
- **`tool:<Name>` includes definitions with no `tools:` line.** *Anchors: P-TrustworthySignal —
  its body's rejected-reading note, "choose the polarity by what an omission costs"; here an
  omitted actor lets an entry compute live while that actor never loads the skill. Ruled
  2026-09-28 (Warden M5). Revision 3 cited this clause to P-SecurityLayered, which does not carry
  it (Charon L2); see §1.7.* Rejected: requiring every definition to carry a `tools:` line before
  it can enter a `tool:` set — it moves the fail-open into the agent definitions, where nothing
  checks it.
- **A frontmatter block outside the closed grammar refuses (exit 2), never narrows the set;
  the block is the unit.** *Anchors: P-SecurityLayered — "a control is itself software, so it
  fails closed — a control that errors denies rather than passes through"; control-integrity
  CI2 — "enumerate the permitted, deny the rest … a shape the author did not enumerate is
  denied by default, not allowed by omission". Ruled in revision 4 (Warden M1) as a per-line
  allowlist; re-locked in revision 5 as a grammar over the whole block after Warden's H1–H3
  (§1.8).* Two refusal texts, both the `refused: <detail>` form of R2, R14 and R15 so the `just
  ci` reader triages them as apparatus, not finding: `refused: unparsed <key> in <agent-path>`
  when the failing line's key is `tools`, `skills` or `disallowedTools`, and `refused: unparsed
  frontmatter in <agent-path>: line <n>` (or `: no closing fence`, `: no mapping`, `: name is
  not <stem>`) otherwise (V-Consistency — one shape, and each names the smallest locator that
  identifies the failure). Rejected: a
  `FAIL` line with a new reason id — the record is not wrong, the agent definition is
  unreadable, and R13's closed set stays at ten; a warning and best-effort parse — see §1.7; a
  single refusal text for every case — a roster key already locates its line and the rev-4
  tests assert it, while a non-roster failure would then name a file with no locator inside
  it; a line number on the key form too — the key is unique in an accepted block, so the number
  would add a second locator for the same line. Order: files in byte order of their
  repo-relative path; within a file the fences before any line, then lines top-down; chosen
  over an in-memory list so the sort is unit-testable (P-TrustworthySignal — a refusal that
  flips between runs is a nondeterministic signal; P-TestableByDesign — the seam is named in
  the spec). Both fences are held to the same exact match, so a CRLF file refuses as `line 1`
  (V-Consistency — the one-sentence reason for a looser opening fence does not exist;
  V-Simplicity — no tolerance branch). Rejected: tolerating `---` followed by CR on the opening
  fence so a CRLF file reports `no closing fence` — an exception to the grammar for a locator
  that names the defect no better (§1.8, amendment). Re-locked in revision 6 as the first of
  two layers: the grammar delimits and pre-filters, and a real YAML parse with string-only
  type rules follows (R11). Its guarantee is stated in R11 as what agreement now rests on —
  both sides parse the same block under the YAML 1.2 core schema and type-check after
  resolution — with the five remaining gaps named; revision 5's "holds by construction of the
  element grammar" is withdrawn (§1.9).
- **Parsed with `yaml-rust2`, pinned `=0.13.0`, default features off (R21).** *Anchors:
  Peter's ruling of 2026-09-29 (activity 5816); P-SecurityLayered's supply-chain tier review,
  by Sage's evaluation; P-VerifyInheritedState — the pin is exact because every locked
  behaviour was read in that version's source, and a bump is a re-read.* Rejected: `saphyr
  0.1.0` (empty value → `""`, last duplicate wins), `saphyr-parser` with hand-rolled
  resolution, `serde_yaml` (deprecated, invisibly to `cargo deny`), `serde_yml`
  (RUSTSEC-2025-0068), `serde_norway` and `serde_yaml_ng` (dormant, libyaml `unsafe`) — each
  with its reason in R21.
- **A duplicate key refuses; Claude Code keeps the last value. Deliberate divergence, stricter
  and fail-closed.** *Anchors: P-TrustworthySignal — "a signal means what it reports": a key
  with two values reports either; P-SecurityLayered — a control that cannot decide denies;
  control-integrity CI4 — a well-formedness check that lets a duplicated field silently fork
  the value it feeds.* Rejected: last-wins to match Claude Code — matching a reader's
  tie-break reproduces its silence, and the shape has no legitimate instance to preserve.
- **Any control byte but TAB, and `0x7F`, in the block refuses (R11 predicate 6); one in the
  body does not.** Ruled in revision 6 for CR; widened to the byte class after Warden F1 (a
  NUL in the last block line's value is end of input to the crate and a parse error to Bun,
  as read). *Anchors: V-Consistency — the CRLF fence already refuses because a line break the
  grammar does not split on is a line it did not see, and this is that rule at every line,
  with NUL the second instance and the rest of the class refused under the one rule rather
  than a predicate per byte; P-CheckCoversTheClaim — the body is outside what the check
  reads, so the rule stops at the closing fence, and the C0 bytes whose two readings were not
  compared are refused rather than claimed to agree.* Rejected: splitting the grammar on CR
  as well as LF — a second line discipline for a shape no definition carries, and Claude
  Code's fence regex (`\s*\n`) would still read a CRLF block as one the grammar reads as
  another; refusing any control byte anywhere in the file — wider than the claim; a no-NUL
  predicate beside the no-CR one — two rules for one class.
- **A non-roster value begins with a letter (R11 predicate 7).** Ruled in revision 6 as
  "not one of the nineteen indicator bytes"; re-locked as the positive form after Warden F1
  found four numeric first bytes the list missed. *Anchors: control-integrity CI2 —
  "enumerate the permitted, deny the rest": a first-byte allowlist of fifty-two bytes over a
  deny-list of nineteen; P-CheckCoversTheClaim — the correspondence is claimed only over
  plain scalars that begin with a letter and flow sequences of one-token names, so the
  grammar admits only those; V-Simplicity — smaller than arguing two parsers agree on
  quoting, folding, tags, aliases and integer width.* Rejected: extending the indicator list
  with `+`, `-`, `.` and the digits — the deny-list shape a third time; accepting a
  single-line quoted value and refusing only the multi-line case through reconciliation — it
  admits escapes and folding into the surface the two parsers must agree on, for a shape no
  definition carries (zero of thirteen, 2026-09-29, the instrument firing on every roster
  `[`). Consequence: rule 4's `Yaml::Integer` and `Yaml::Real` arms are reached only at the
  seam, and are pinned there (R17).
- **A key that normalises to a roster key refuses unless spelled exactly (R11 predicate 8).**
  Claude Code 2.1.284 has key normalising that strips `-` and `_` and lowercases; it does not
  apply to agent definitions in that version (Warden, unverified). *Anchors:
  P-Defer (timing) — "fire the trip-wire at the last point the option is still cheap to
  exercise": one string compare now, before the version that wires it can make an accepted
  key mean two things; V-Simplicity — a refusal over a second, normalising reader.* Rejected:
  normalising keys in the check to match — modelling code that is not running;
  waiting for the version that wires it — `puck upstream drift` (`#3336`) notices a CLI
  version change, and nothing in the tree notices that the change wired the normaliser.
- **A definition's `name` equals its filename stem (R11 layer-2 rule 6), locator `name is
  not <stem>`.** R11 keys session-levelness on the filename `Puck.md`; R19 keys it on
  `agent_type`, which Claude Code derives from `name` (Warden F3, unverified); nothing
  else held the two equal. *Anchors: P-CheckCoversTheClaim — identity on a hit: the filename
  resolving proves a file exists, and rule 6 proves it is the definition the harness will
  name; P-TrustworthySignal — two readers keyed on two fields nothing holds equal could
  report different answers about one definition; V-Consistency — the same
  `refused: unparsed frontmatter in <agent-path>: <locator>` shape, the locator naming the
  smallest thing that identifies the failure, as `no mapping` does.* Rejected: R19 reading
  `name` from the tree — R19 reads no file (P-LeastAuthority); R11 keying on `name` — the
  same gap from the other side; a third refusal text — a new shape for one rule; echoing the
  offending value in the locator — the roster form echoes none, and the file is one open
  away.
- **`tool:Read`, `tool:Write` and `tool:Edit` actor specs fail `malformed-record` as
  auto-granted names (R11), the same mechanism as the aliased pair.** With `memory:` set and
  `tools:` explicit, Claude Code appends the three (behind a setting;
  `sub-agents.md` line 623 — Warden F2, not run), so `Sage.md` and `Margin.md` are in
  Claude Code's `tool:Edit` and would be left out of the check's. *Anchors: P-Defer (timing)
  — the first record naming one of the three is the first moment the grant can change a
  result, and one string compare fires there; P-TrustworthySignal's rejected-reading note,
  "choose the polarity by what an omission costs" — the omitted actor is the cost here;
  P-SecurityLayered — "a control is itself software, so it fails closed — a control that
  errors denies rather than passes through": the grant sits behind a user setting the tree
  cannot see, so the check refuses the name rather than guessing the grant.* Rejected:
  modelling the grant — a per-machine answer, the failure the
  filename proxy already refused once; refusing `memory:` definitions from `tool:` sets —
  wider than the three names the grant touches. Consequence: the S-REC-14 fixture family
  moves from `Read`/`Write` to `Bash`/`Glob`; no outcome in it changes.
- **Reserved tokens refused by text at every position.** *Anchors: V-Simplicity — one rule;
  P-SecurityLayered — `yaml-rust2` `0.13.0` leaves `Null` and `NULL` as strings while the
  core schema nulls them, so a build resting on the crate alone accepts a value Claude Code
  drops.* Rejected: accepting a reserved token inside a comma list because Claude Code
  strings it — a per-position exception.
- **Layer 1 before layer 2; layer 1's refusal wins; the derivation reads the parsed
  document.** *Anchors: P-SecurityLayered — layers compose, and the dependency sees only
  bytes the cheaper layer accepted; V-Consistency — every revision-4 and revision-5 refusal
  text is unchanged, and layer 2's locators follow the same two forms; P-CheckCoversTheClaim
  — identity on a hit: the list the check acts on is the one the parser produced, which is
  the object the correspondence claim is about.* Rejected: layer 2 first — the parser has no
  block until the fences are found, and its locators cannot name a roster key.
- **A session-start check, `puck canon session-agent`, registered as a SessionStart hook
  (R19, R20).** Loud means the `systemMessage` line; exit 0 on every path; the payload's
  `agent_type`, not a settings file; `no-agent` user-visible. *Anchors: Peter's ruling
  (activity 5802); the `upstream drift` precedent; V-Observability — a missing signal is
  detected, not read as green; P-LeastAuthority — the payload is the effective value and the
  minimum the check needs.* Rejected: exit 2 — cannot block a SessionStart and breaks the
  gate's lifecycle invariant; reading `~/.claude/settings.json` — not the effective value
  (three overriding scopes and a flag), and more authority than the check needs; `no-agent`
  model-only — the state the check exists to catch would then be silent to the user if the
  harness renamed the field. Open on the page, not resolved: whether a setting-configured
  session populates `agent_type` — documented for `--agent`, inferred for the setting, and
  measured by R19's last criterion in the first session after deploy.
- **The `Task` → `Agent` alias map (Warden N2): the pair closed by a tripwire, the rest
  parked.** Claude Code 2.1.284 maps `Task` to `Agent` (Warden, unverified;
  the map is said to *include* that pair, and its full size is not known from the tree). The
  check reads names literally, so a definition with `tools: Task` holds `Agent` in Claude Code
  and would be left out of `tool:Agent` here — an omission on the side the derivation is meant
  to err away from. Not reachable today: no record entry uses `tool:Agent` (`can-dispatch` is
  the actor spec in use), and no roster line in either agents directory carries `Task`
  (2026-09-29). **Closed for the pair:** an actor spec naming `tool:Agent` or `tool:Task`
  fails `malformed-record` (R11), so the first record that could reach the residual fires in
  `just ci` — Charon's mechanical option, adopted because it is one string compare and it
  fires at the last cheap point (P-Defer, timing axis — "fire the trip-wire at the last
  point the option is still cheap to exercise"; revision 6 cited DF1 here, which is the
  firing-mechanism axis, Charon F7). **Parked for the rest of the map:** decision content =
  canonicalize roster names through a vendored copy of the alias map, or refuse every legacy
  name the map lists; anchor = P-Defer DF1's third outcome — nothing in the tree detects a
  new alias; tracked-by = `#3732` case 7, "Claude Code's tool-name alias map (`Task` ->
  `Agent`, plus any others): has it changed?"; cadence = `#3732`'s own — a run on a CLI version change, which `puck upstream drift`
  (`#3336`, done, registered in `plugin-public/hooks/hooks.json`) notices; a new alias is
  detected by nothing in the tree, and `#3550` is open and unbuilt (case 7 added by Puck on
  2026-09-29, Charon F4; the task body read by DaVinci the same day). Revision 5 named `#3732` when its case list did not include the
  map (Charon P2), and revision 6 parked it on the routing-batch-close cadence, which canon
  records as ending once the twelve loaded rules are routed (`P-VerifyInheritedState.md` line
  174) — a park that would have outlived its cadence. Rejected: refusing `Task` alone as an
  element — one entry of a map whose size is unknown, which reads as handled while every
  other alias stays open; leaving `tool:Agent` evaluable with the omission stated — a
  fail-open with a note; the routing-batch-close cadence — it ends.
- **`#3740` is parked (§3), not a residual of this spec.** Ruled by Peter 2026-09-29
  (activity 5802, option 2). The parse layer now refuses, for the agent definitions this
  check reads, the class `#3740` describes — a value that breaks Claude Code's YAML parse,
  or a `---` inside the block — and §3 states what stays at the agent-definition layer.
  *Anchors: P-Defer DF1's third outcome, with the cadence named.* Rejected: leaving it a
  "named residual" — Charon A1, outside DF1.
- **The derivation branches of the preload evaluation refuse.** *Anchors: control-integrity
  CI1 — "an inability to evaluate is a deny"; P-SecurityLayered fails closed. Warden N3.*
  Rejected: leaving them as `Ok(())` because R5 makes them unreachable — an unreachable
  fail-open is a fail-open waiting on one regression, and nothing would report it. Order: no
  `path` returns (R10's carve-out), then no `actors` refuses, then no skill name refuses —
  presence before derivation (P-TrustworthySignal — one input, one refusal text; §1.8,
  amendment).
- **An empty roster (`[]` or a bare key) refuses on all three keys; "none" is the line's
  absence.** *Anchors: V-Consistency — "if they differ, can I state why in one sentence?": no
  definition in the tree carries an empty roster (zero of thirteen, 2026-09-29, bracket control
  twelve), so a per-key exception would be held for nothing; P-SecurityLayered — for `tools:`
  the harness's reading of an empty list is not established from the tree, and the check does
  not guess it.* Rejected: accepting `[]` on `skills:` and `disallowedTools:` as equivalent to
  absence — see §1.7's amendment; a future definition carrying `[]` announces itself by refusal.
- **Agent definitions are read only when a surviving `kind = "skill"` entry exists.** *Anchors:
  P-CheckCoversTheClaim — the `ok:` line is a conclusion about records and the check ranges no
  wider; P-Defer DF1 — the need is self-announcing, because the first skill entry to land runs
  the reader in the same `just ci`; V-Consistency — the tool already reads the branch (R18) only
  when a `wire` entry exists.* Rejected: always reading them — a frontmatter lint for three keys
  on every canon change, a claim the output does not print. Consequence stated: the R11 live
  positive control is non-vacuous only while its canon root holds a skill entry, so the test
  asserts that (R11, R17).
- **A dropped entry's `no-live-cover` cascade is expected.** *Anchors: P-CheckCoversTheClaim —
  identity on a hit: a rejected entry proves nothing about the coverage it declared;
  P-SecurityLayered — suppressing the cascade reads coverage off an entry the check rejected.*
  Rejected: suppressing the second line as noise — it is the coverage fact, and the first line
  is the reason for it; one fix clears both.
- **A `kind = "skill"` path that names no skill is `malformed-record`.** *Anchors:
  P-SecurityLayered — fails closed; P-CheckCoversTheClaim — a check is keyed on the attribute
  the claim is about, and a skill claim with no skill name has no attribute to key on. Ruled in
  revision 4 (Warden P1).* Rejected: `skill-preload` — see §1.7.
- **Layer-2 rule 5 is reachable only at the seam; the column-0 quoted block is a rule-1
  refusal, pinned.** *Anchors: P-VerifyInheritedState — revision 6 asserted "YAML folds all
  three lines" from a reading of the YAML 1.2 spec, and Forge's run of `yaml-rust2` `0.13.0`
  refuted it for this parser (`src/scanner.rs` line 1919, re-read by DaVinci); the corrected
  criterion is checked by the predicate it corrects (P-CheckCoversTheClaim CC1(d)): the seam
  test asserts the locator text, not merely `Err`, because `line 4` from a fold and `line 3`
  from a `ScanError` are both `Err`; P-TestableByDesign — the spec names the seam where the
  unreachable rule is verified without booting the world. The beyond-line-keys locator is the
  closing fence's line: V-Consistency with the `ScanError`-at-end-of-input case, which already
  names that line; P-SecurityLayered — a branch unreachable while layer 1 holds still refuses
  on a stated line, so a regression lands somewhere named.* Rejected: deleting rule 5 because
  no binary input reaches it — an unreachable check is the one that catches the regression
  in predicates 2 and 7, and it costs one comparison; asserting only `Err` at the seam — an
  assertion that cannot tell the fold from the `ScanError` proves neither.
- **R19's stdin read is bounded by a helper thread under the 5 s bound and a 1 MiB cap.**
  *Anchors: P-GuaranteeByMechanism — the bound was a stated guarantee with no mechanism and
  no test in revision 6; V-Security and P-SecurityLayered — a control starved of input denies
  (emits nothing) instead of holding the session; V-Consistency — the divergence from
  `upstream drift`'s uncapped blocking read is stated in one sentence in R19, and that
  reader is that spec's question.* Rejected: an unbounded `read_to_string` as `upstream
  drift` does — the 5 s bound would then rest on the harness closing stdin, a convention;
  a cap smaller than 1 MiB — the documented payload is under 1 KiB, so any cap above a few
  KiB is memory hygiene rather than behaviour, and 1 MiB is the round figure Forge chose;
  no wall-clock test for the bound — the criterion costs about 5 s per `cargo test -p puck`
  and is the only thing that makes "within 5 s" a tested claim rather than an asserted one.
  **Both stdin criteria hold stdin open (Warden F6), and the panic hook is pinned through
  the binary (Warden F5).** *Anchors: P-TrustworthySignal — a gate's green is evidenced by
  its red on a seeded violation: S-AGT-6 with stdin open and a 3 s deadline is red without
  the cap, S-AGT-7 is red without the timed wait, and S-AGT-8 — a dropped stdout read end,
  so the notice's `println!` panics — is red for a build that installs the hook after the
  notice is printed, or never; P-CheckCoversTheClaim CC1(a), key parity — a unit test that injects a panic
  after the hook is installed is keyed on the hook's behaviour, not on where `run()`
  installs it.* Rejected: S-AGT-6 with stdin closed — a build with no timed wait passes it
  and the harness's closing of stdin is what the bound then rests on, the convention the
  mechanism replaced; a deadline of 10 s on S-AGT-6 — above the 5 s bound, so a build
  without the cap still passes.
- **R20's evidence is the seeded red in `scripts/test-check-hooks.py`, not a `-v` line.**
  *Anchors: P-TrustworthySignal — a gate's green is evidenced by its red on a seeded
  violation; P-CheckCoversTheClaim CC1(a), key parity — `check-hooks.py -v` logs the script's
  name and never its `args`, and two `SessionStart` entries share the name `puck`, so the
  clause revision 6 wrote could not be met and, met, would not have keyed on the verb.*
  Rejected: extending `-v` to print `args` — a gate change bought for weaker evidence.
- **Rule 6 is layer-2 rule 6, applied by the per-file reader over the `name` the seam
  function returns; the seam function takes no stem.** *Anchors: P-TestableByDesign —
  "inject only what needs it": the seam reaches the rules layer 1 makes unreachable, and
  rule 6 is reached through the binary; P-CheckCoversTheClaim CC1(a), key parity — the
  reconciliation seam's `Ok` is keyed on the line-key list, not on a `name`; V-Simplicity —
  the seam signature already built is the smallest mechanism. Ruled 2026-09-29, after
  Forge's build at `9e0f3c2` surfaced the contradiction.* Rejected: a `stem` parameter on
  the seam function, and renumbering rule 6 out of layer 2 — see §1.9.
- **Escalation, left open:** whether `canon-pending/` (repo root) is in the population. Scoped
  out because it is the "not looked at" tree; recommendation unchanged — a second invocation with
  `--min-records 0` if Peter wants it scanned.
