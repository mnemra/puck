---
name: brain-cli
description: Load before any `brain` command beyond a bare `brain task list`: tasks (create, update, cancel, list and filter, search), session carriers, projects and repos, activity logging, and every file write under brain's file root (the `brain file` transaction; never Write/Edit there). Syntax reference; the surface is not guessable.
---

<brain-cli>

Invoke as `brain` (on PATH). Every command prints compact text by default; add the global `--json` to anything you parse — see `<output-format>`.

⚠ `--help` omits or misstates some closed enum value sets. Where this skill lists values, trust it over `--help`.

Two surfaces are documented in reference files. Before the first command on one of them, read its file:

- `brain carrier` — `references/carrier.md`
- `brain project`, `brain repo` — `references/projects-repos.md`

<setup>

brain reads `~/.config/puck/brain.toml`:

- `[database].path` — the SQLite database. `--db PATH` overrides it, and so does `BRAIN_DB_PATH`. `brain init` creates the database at a missing path.
- `[file].root` — the **file root**: a git repository with at least one commit, which `brain file` and `brain carrier get`/`write`/`list` use. No flag, environment variable or default replaces this entry.
- `[search].docs_root` — optional; the directory `brain search` reads documents from.

A missing or unreadable setting is `CONFIG_ERROR`, naming the config path; a missing database is `DATABASE_NOT_FOUND` (exit 3). Setting brain up is the user's decision: report the error, and do not write the config or create the database unasked.

</setup>

<common-mistakes>

The traps, one line each:

- Parsing output: add `--json`. Compact text is not JSON (`brain task get ID | jq .` exits 5).
- `carrier get` without `--json` omits the body and looks complete.
- Never `Write`/`Edit` under the file root — it succeeds and leaves the repo dirty. Use `brain file`, and `--file` (never `--content "$(cat f)"`) for anything that exists as a file.
- `brain file add` checks the transaction's worktree, not `main`: after a checkpoint the same path needs `update`. Unsure which applies — try one; both fail cleanly.
- A dispatched subagent shares its parent's `brain file` transaction.
- Abandoned work is `--status cancelled`, never `done`.
- `activity log --action` is free text: a typo is accepted.
- Carrier `write`/`get` resolve session-first, and a session's bind is first-wins and permanent.

</common-mistakes>

<file-commands>

**The only supported way to write a file under the file root** (`<setup>`) — never `Write`/`Edit` or a hand-cut worktree there.

```bash
brain file begin --message "MSG"                       # open the transaction. --message is REQUIRED
brain file add    docs/notes/x.md --file local/x.md     # errors if the path EXISTS
brain file update docs/notes/x.md --file local/x.md     # errors if it does NOT exist
brain file add    docs/notes/x.md --content "..."       # short inline body, composed in place
brain file delete docs/notes/x.md                       # errors if it does NOT exist
brain file end                                          # commit + merge into the file root
brain file abort                                        # last-resort recovery, see below
```

`add`/`update` take exactly one of `--file PATH` (reproduces a local file byte for byte) or `--content STRING` (a short body composed inline).

⛔ **Never `--content "$(cat f)"` (or `$(< f)`)** — command substitution strips every trailing newline and the write still reports success. A file that exists goes in with `--file`.

`--file` content must be valid UTF-8, or the call is refused.

`begin --message` is required and becomes the message of every commit the transaction produces (explicit `end`, implicit checkpoint, conflict retry). Nothing checks its content — put the task number in yourself.

The transaction is keyed on `CLAUDE_CODE_SESSION_ID` — no flag or argument names it; one open per session.

`begin` with one already open commits and merges it first (a checkpoint; its report nests that under `implicit_close`). Call `end` only when you are done.

A write with no open transaction is an error, never an implicit `begin`.

Writes are invisible in the file root's checked-out branch until `end`, which reports `committed` (false = nothing written), `merge_commit_sha`, `retried` and `files_changed`.

Paths are relative to the file root. Refused: `..`, absolute paths, any `.git` component, symlink escapes (dangling included) and gitignored paths.

⚠ A conflicting merge is replayed mechanically, last writer wins: a concurrent `update` of the same path can overwrite another session's change with **no error** (the overwritten version stays in that branch's history).

`abort` discards the open transaction — the recovery when `end` fails with `WORKTREE_UNAVAILABLE`.

⚠ **A dispatched subagent shares its parent's transaction** (same session id) — intended, not a bug. Its `begin` checkpoints the parent's work and its `end` closes it, so a parent's `end` returning `NO_OPEN_TRANSACTION` may mean the work already landed: check the file root's recent history before re-running `begin`.

</file-commands>

<carrier-commands>

Syntax and the remaining carrier rules: `references/carrier.md`. These four fail silently, so they live here:

⛔ **`carrier get` omits the body from compact output**, and the default looks complete. Pass `--json` to read the carrier itself.

⛔ **With no `--repo`/`--name`, `carrier write` and `carrier get` resolve SESSION-FIRST:** a binding recorded for `CLAUDE_CODE_SESSION_ID` beats cwd, so a session that later `cd`s or enters a worktree still files under the root it launched in. `stash-load` records the binding at SessionStart; `root register --session-id ID` records one by hand. A bind is first-wins with no unbind — bind only the root this session was launched in.

⛔ **With no binding, `carrier write` refuses an unregistered cwd root** — `CARRIER_ROOT_NOT_REGISTERED`, listing the repo's registered roots with their paths. Recover in order: (1) re-run the write from inside the root this session launched in (usually registered already — nothing else to do); (2) only if this session's writes should resolve there permanently, run `brain carrier root register --cwd <launch root> --session-id "$CLAUDE_CODE_SESSION_ID"` from inside it. ⛔ Never register the rejected path: it is usually a worktree entered mid-session, and the bind is permanent. `carrier get` never refuses — its cwd fallback degrades silently so SessionStart cannot block.

⚠ `carrier write` reports `resolved_by: session | cwd` — read it before trusting an unexpected `repo`/`name`.

</carrier-commands>

<id-convention>

| Command | ID style | Example |
|---------|----------|---------|
| `task get`/`update` | **positional or `--id`** | `brain task update 42 --status done` |
| `activity log`/`list` | **`--task-id`** (singular) | `brain activity log --task-id 42 ...` |

</id-convention>

<task-commands>

```bash
# Create a task (compact default prints "task_id: N"; --json returns {"task_id": N})
brain task create --title "TITLE" [--description "DESC"] [--assigned-to AGENT] \
  [--priority low|medium|high|urgent] [--project-id N] [--parent-id N] \
  [--created-by NAME] [--repo NAME_OR_ID]

# Update a task — ID may be POSITIONAL or --id (both accepted)
brain task update ID [--status open|in_progress|blocked|done|cancelled|backlog] \
  [--assigned-to AGENT] [--priority PRIORITY] [--title "TITLE"] \
  [--project-id N] [--description "DESC"] \
  [--repo NAME_OR_ID] [--parent-id ID_OR_NONE]

# Get a single task (`show` is an alias for `get`)
brain task get ID
brain task show ID

# List tasks with filters
brain task list [--status STATUS] [--assigned-to AGENT] [--project-id N] \
  [--parent-id N] [--priority low|medium|high|urgent|unset] \
  [--repo NAME_OR_ID] [--group NAME_OR_ID] \
  [--tree] [--format json|table]
```

`--status` is closed: `open`, `in_progress`, `blocked`, `done`, `cancelled` (abandoned — never `done`), `backlog` (not now, not never).

`--priority` is closed: `low`, `medium`, `high`, `urgent` (not `critical`); `task list` also takes `unset` for rows with no priority.

`--repo` takes a name or id (id first; `brain repo list` for names). An unresolvable `--repo` or `--group` is a hard error on every command, `list` included — so an empty list really means none.

`--repo none` clears the association, on `update` only. `--parent-id none` clears parentage; a cycle is refused without writing.

Only `--tree` conflicts with `--repo`/`--group` on `task list`; those two compose freely.

`--project` is an alias for `--project-id`.

`task list` sorts by priority descending, then id ascending (no-priority rows last) — the first row is not the oldest.

</task-commands>

<output-format>

**Every command defaults to compact text.** The global `--json` restores the JSON shape byte for byte. Errors print `!ERROR: <message> key=value…` (with `--json`: the `{"error":…,"code":…}` object). A write ack renders like a single-record read — `task create` prints `task_id: 5`.

Still raw by default: `task list --format table`.

```bash
# Compact by default — one header line, then one tab-separated row per task.
brain task list --status open

# Same query, original JSON — for scripting or piping through jq.
brain task list --status open --json
```

**List reads** print one header line, then one tab-separated row per record — keep the header when you filter; a bare row is positional. **Single-record reads** print `key: value` lines, free-text fields last.

`brain search` prints `== tasks ==` / `== docs ==` / `== warnings ==` sections, each only when non-empty.

An absent value prints as the literal `nil`, never a blank cell.

`task get` shows `repo` (by name) and `groups`; `task list` shows `repo` but has no groups column — filter with `--group`.

⚠ **`--format json` is not `--json`.** `--format` only picks table versus no table, so `task list --format json` still prints compact. `--format table` pads every column to its widest value — never the lightweight choice.

</output-format>

<search-commands>

Stateless search over task titles and descriptions (all statuses) and the `*.md` files under the docs root. Run it before creating a task or starting research.

```bash
# Search both surfaces
brain search TERMS
brain search "multi word phrase"

# Restrict to one surface — the other key is omitted entirely
brain search TERMS --tasks-only
brain search TERMS --docs-only

# Override the docs root. Resolution order: this flag, then
# BRAIN_DOCS_ROOT, then [search].docs_root in ~/.config/puck/brain.toml,
# then the database's parent directory.
brain search TERMS --docs-root ABS_PATH
```

No index: every call re-walks, so results are fresh and cost grows with the corpus — narrow with `--tasks-only`/`--docs-only` when you know the surface.

</search-commands>

<activity-commands>

```bash
# Log activity
brain activity log --actor AGENT_NAME --action WHAT_HAPPENED \
  [--task-id N] [--target-type TYPE] [--target-id N] [--summary "WHAT"]

# List activity
brain activity list [--actor AGENT] [--task-id N] [--target-type TYPE] [--limit N]
```

`--action` is free text, not an enum — `started`/`completed`/`blocked` are convention, and a typo is accepted silently.

`--target-type`/`--target-id` (optional, free-form type) name what the activity is about when it is not the task.

</activity-commands>

<not-yet-covered>

Real top-level commands this skill does not cover — read each one's `--help`:

- `migrate` — schema migrations (operator-run)
- `init` — creates the database at a missing path; a command against a path with no database exits 3 `DATABASE_NOT_FOUND`

</not-yet-covered>

</brain-cli>
