# Implementation record — format, schema 1

An implementation record is the part of a canon item that says where each clause of its
`statement` is enforced or carried. It lives in the item's body as the last labelled section,
`**Implementation.**`, holding exactly one fenced code block whose info string is
`toml implementation`. `puck canon check-records` reads it under `just ci`; `puck canon render`
never reads the body, so a record cannot affect what ships.

This file is the normative schema. It sits at the canon root beside `PREAMBLE.md` because it is a
fact about the corpus, not about one item, and it moves with the corpus. Render's discovery walks
subdirectories only and requires a `<prefix>-<name>.md` filename inside them
(`libs/canon-decisions-core`, `find_item_paths`), so a root-level file is never rendered; if that
ever changes, render fails loudly on this file's missing `statement:` rather than shipping it.

## Two axes, one status

- **`class`** says what happens on violation. `mechanism`: a refusal, a non-zero exit or a failed
  test — something that happens without anyone reading. `carrier`: the clause's text is in the
  actor's context at the moment of the act; nothing fails if it is ignored. A hook that injects a
  sentence and refuses nothing is a carrier. Class is about violation, never about delivery.
- **`kind`** says what the artifact is: `prose` (an always-loaded rules file), `hook`, `gate` (a
  script or binary under `just ci` or a recipe), `cli` (a subcommand refusal), `skill`, `agent`.
- **`status`** is one of three, and each is a P-Defer DF1 outcome:
  - `live` — exists and reaches the act now. The only status that counts toward coverage.
  - `wire` — exists but does not yet reach the act. **Transient**: it may exist only on a branch
    and fails the check on the trunk (`wire-on-trunk`), because a wire item joins its rule's
    change and must be live when that change lands.
  - `parked` — DF1's third outcome: a person looks on a named cadence. Requires `tracked-by` (the
    task) and `cadence` (who looks, when). The artifact may or may not exist; `note` says which.

There is no `build` status. Something to be built is either done in this change (then it is
`live`) or parked with a cadence.

## Edges: `covers` and `reaches`

Coverage is computed from edges, never declared. An entry has one or more edges, each naming a
clause and an anchor:

- **`covers`** — the entry carries or enforces the *whole* clause for *every* claim the clause
  binds. Counts toward coverage when the entry is `live`.
- **`reaches`** — the entry carries or enforces *part* of the clause: one limb, one kind of claim,
  one instance. Recorded so the many-to-many picture is complete; **never counts**. `scope` is
  required and says what part.

A clause is **covered** when at least one `live` entry has a `covers` edge for it. Otherwise the
check fails `no-live-cover` naming the clause. An entry reaching "one instance" of a clause can
never make the clause read as covered; that is the over-count the split exists to prevent.

## Anchors

Every edge on an entry that has a `path` carries an `anchor`: the clause-bearing sentence in the
file at `path`, quoted verbatim. The check searches for it after collapsing every run of ASCII
whitespace to one space on both sides (so a reflowed line does not fail; a reworded sentence does).
The anchor is keyed on the clause, not on the file: an entry covering four clauses names four
sentences, so removing one clause's sentence from the file fails that edge even though the file and
its heading still exist. Choose the operative sentence, never a heading alone and never a line
number; where a rule's imperative *is* its heading, run the anchor on into the first sentence of
the body so that a heading left standing over a cut body still fails.

## Clause ids

`c1`, `c2`, … in statement order at first authoring; thereafter **append-only, never renumbered,
never reused**. An id names a *ruling* — the behaviour the clause demands of the claims it binds
— not a string. One test decides every case, including text moving between clauses:

- **Keep the id** when the clause still demands the same behaviour of the same claims. Rewording,
  a premise or a reason moving in, out or across, a roster growing or shrinking, all keep it,
  because none changes what an agent must do. Update `text` in place.
- **Retire the id and issue the next number** when the behaviour demanded changes: a new
  predicate replaces the old (a judgment becomes a proxy), or a ruling moves — two rulings join in
  one clause, or one clause's ruling is divided between two. Edges naming the retired id fail
  `bad-id` until re-pointed; that failure is the review moment, by design.

The tiebreak when the two readings compete: look at the edges. If every edge on the old clause is
still true of the new text, no ruling moved and the id stays; if an edge would now be false, a
ruling moved and the id retires. Worked case: folding "whoever produced it" from a premise
sentence into the imperative it justified moves a *reason*, not a ruling — the imperative already
bound every claim — so both clauses keep their ids; replacing "cannot be re-verified" with "a named
attempt failed" changes the predicate, so that id retires.

Cross-item reference form: `<item-name>#c<n>`. Collision check for the scheme run 2026-09-27:
`\bc[0-9]+\b` over the canon tree and `docs/specs` returned zero; the same instrument on the
upper-case form returned the `puck-merge` constraint ids, so the instrument fires.

## Skills and the actor that performs the act

A skill carries a clause only if every agent performing the act preloads it, or a named step loads
it (ruled 2026-09-14). The record therefore never lists agents by hand. A `kind = "skill"` entry
names **`actors`**, a derivation the check computes over every agent definition under
`plugin-public/agents/` and `plugin-private/agents/`:

- `all` — every agent definition.
- `can-dispatch` — every definition whose `disallowedTools` does not name `Agent` (today: the
  lead alone).
- `tool:<Name>` — every definition whose `tools:` line lists `<Name>` **or that has no `tools:`
  line at all** (a definition with no `tools:` line inherits every tool), minus every definition
  whose `disallowedTools:` line names `<Name>`. Ruled 2026-09-28. The omission that costs here is
  an actor that performs the act and is left out of the set — the entry would compute live while
  that actor never preloads the skill — so the derivation errs toward inclusion.

The check reads `tools:`, `skills:` and `disallowedTools:` only from a frontmatter block that
two layers accept in full; the unit is the block, not the line. **Layer 1, the line grammar,
over bytes:** the file's first line is exactly `---` and a later line exactly `---` closes it;
every line between is `key: value` at column 0 — a key matching `^[A-Za-z][A-Za-z0-9_-]*$`, a
colon, one space, a non-empty value — so an indented line, a blank line, a comment line or a
bare key refuses; no line between the fences contains `---`; no key appears twice; no line
holds a control byte other than TAB — a CR or a NUL included — or a `0x7F`; no key
normalises (every `-` and `_` removed, then lowercased) to `tools`, `skills` or
`disallowedtools` unless it is spelled exactly `tools`, `skills` or `disallowedTools`; each of
the three roster values is one or more elements matching `^[A-Za-z][A-Za-z0-9_-]*$`,
separated by a comma and an optional single space, wrapped in at most one enclosing `[ ]`
pair; and every other value begins with a letter, so it is a one-line plain scalar — not
quoted, tagged, anchored, a block scalar, a flow collection or a number. **Layer 2, the
parse:** a block layer 1 accepted is parsed as YAML with `yaml-rust2` pinned `=0.13.0`, and
must yield exactly one document that is a mapping, every key a string, each of the three
roster values a string (a comma list) or a sequence whose every member is a string matching
the element grammar, every other value a string, the parsed keys equal to the line keys, and
a `name` whose text equals the filename stem (`Puck` for `Puck.md`); a parse error (a
duplicate key included), a null, boolean, number, nested mapping or sequence anywhere, the ten
YAML null and boolean spellings (`null`, `Null`, `NULL`, `~`, `true`, `True`, `TRUE`, `false`,
`False`, `FALSE`) as any key, value or member, and a missing or differing `name` all refuse.
Everything else refuses (exit 2) rather than being read as a shorter list, because a shorter
list drops the agent out of the set with no signal: `refused: unparsed <key> in
<agent-path>` when the failure is a property of one of the three roster lines, `refused:
unparsed frontmatter in <agent-path>: line <n>` (or `: no closing fence`, `: no mapping`, or
`: name is not <stem>`) otherwise. A duplicate key refuses here where Claude Code keeps the
last value (Claude Code 2.1.284, unverified) — a deliberate, stricter divergence: two
values for one key report either, and the check does not choose. "None" for any of the
three keys is the line's absence, never an empty list. The two
layers exist because the reader that matters — Claude Code's — is not this check. In Claude
Code 2.1.284 (unverified: never measured by running it), the block is parsed as YAML by Bun
(Bun's parser source was read at 1.4.2, not run; Claude Code ships 1.4.3, not a public tag, so
its parser is inferred) under the YAML 1.2 core schema, only string
members of a roster are kept, null counts as empty, and the whole frontmatter is dropped when the parse
fails; a `*` element means "all" there, an indented continuation folds into the line above,
and a `---` inside a value ends its frontmatter mid-line. Refusing everything outside a small
stated set makes Claude Code's behaviour on the rest irrelevant; inside the set both sides
parse the same block under the same schema and type-check after resolution, and the one
spelling the crate leaves as a string where the schema nulls it (`Null`, `NULL`) is refused
by text. Names are read literally: Claude Code's alias map (`Task` → `Agent`; 2.1.284,
unverified) is not applied, so an actor spec naming `tool:Agent` or `tool:Task`
fails `malformed-record` until it is — the record cannot be evaluated — and the rest of the
map is parked on task `#3732` case 7, re-read on each CLI version change. Nor is Claude
Code's memory grant applied: a definition with a `memory:` line and an explicit `tools:` line
is granted `Read`, `Write` and `Edit` on top of its list (not measured by a run;
documented in the harness's own sub-agents reference), and that grant is behind a user
setting the tree cannot see, so an actor spec naming `tool:Read`, `tool:Write` or `tool:Edit`
fails `malformed-record` the same way. The refusal names the first offending definition in
byte order of its repo-relative path and, within it, the first offending line top-down;
layer 1's refusal wins when both layers would refuse, and the `name` rule runs last. A
record author who sees that refusal fixes the agent definition, not the record. The check
reads agent definitions only when some record carries a `kind = "skill"` entry; a corpus with
none never opens them, so the refusal first fires in the change that lands the first skill
entry.

The skill an entry names is the last component of the parent directory of its `path`. A `path`
with no such component (`SKILL.md` or `./SKILL.md` at the repository root) is `malformed-record`
under every status; there is nothing to compute for it.

The entry is `live` when every computed actor's `skills:` line lists the skill, **or** when
`step` names a file and anchor where a named step loads it and the anchor contains the skill's
name. Otherwise it is `wire` or `parked`, and a declared status that contradicts the computation
fails `skill-preload`.

**A session-level actor is never counted as preloaded; only a named step counts.** The
session-level actor is the definition whose filename is `Puck.md`, directly under either agents
directory — the lead runs as the session agent, not as a dispatched subagent. For it a `skills:`
line is never evidence of loading: when the computed actor set contains the session-level actor,
the population route cannot make the entry live, and only a `step` can; a declared `live`
resting on that actor's `skills:` line fails `skill-preload` naming the actor as session-level,
and that is the only line printed — no other actor in the set is named, because none of them
can flip the result (ruled 2026-09-29). Identified by filename because the wiring that makes an
agent session-level lives in a user-level settings file outside the repository, and the check
must compute the same answer from the tree alone on every machine; the session where that
wiring names another agent is caught where it can be seen — `puck canon session-agent`, a
SessionStart hook, reports at the start of every session whose agent is not `Puck` (ruled
2026-09-29, closing the proxy's edge by mechanism rather than by a note). Basis: a test Puck ran,
relayed by Peter on 2026-08-18 ("the preload won't work since puck is a session agent"); the
test record is not located, so its method and scope are unknown. It is a measurement, not a
ruling of Peter's — the rule that only a named step counts (ruled 2026-09-28) rests on it — and
the re-test by observation is owed to task `#3732` (the CLI-version re-run suite), case 1. If
the re-test shows a `skills:` line does reach the session agent, this paragraph is withdrawn and
the population route applies to that actor like any other.

## Schema

The example below is illustrative, not a live record — its fence is deliberately NOT
labelled `toml`. `puck canon check-records` (R3) puts any file with a fenced block whose
info string begins with `toml` in scope, and (R4) then requires exactly one such block
carrying `toml implementation` exactly; a second, unlabelled example fence here is what
keeps this schema DOC itself out of that population rather than failing it on day one.

```text
schema = 1                     # required; the only accepted value

[[clause]]
id = "c1"                      # ^c[0-9]+$ ; unique
text = "…"                     # verbatim sentence of the statement; whitespace-normalized
                               #   substring check against the statement

[[implementation]]
id = "resident-rule-3"         # ^[a-z0-9][a-z0-9-]*$ ; unique
kind = "prose"                 # prose | hook | gate | cli | skill | agent
class = "carrier"              # mechanism | carrier
status = "live"                # live | wire | parked
path = "plugin-public/rules/puck-resident.md"
                               # repo-relative, no `..`, no leading `/`; required for live and
                               #   wire, optional for parked
note = "…"                     # optional
tracked-by = "#3716"           # ^#[0-9]+$ ; required for parked
cadence = "…"                  # required for parked
actors = "can-dispatch"        # kind = skill: required; all | can-dispatch | tool:<Name>
step = { path = "…", anchor = "…" }
                               # kind = skill: optional; the named step that loads it

[[implementation.covers]]      # zero or more; whole-clause edges
clause = "c1"
anchor = "…"                   # required when the entry has a path

[[implementation.reaches]]     # zero or more; partial edges, never counted
clause = "c3"
anchor = "…"
scope = "…"                    # required
```

An entry with no edge at all is malformed. Any key outside this schema is malformed. The check
fails closed on every malformation, naming the file, the id and the reason.

## What the record does not say

It does not say the clause is *followed* — a live carrier proves text is in context, and models
restate a rule while violating it. It does not carry the reason an artifact was chosen; that is the
routing record and the approval commit. It carries no counts; the check derives them.
