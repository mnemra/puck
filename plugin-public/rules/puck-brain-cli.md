## brain is the record, and its CLI is not guessable

`brain` is the task tracker shared by every session and every dispatch. Work not recorded there
leaves no durable trace: the commit says what changed, the task says why it was worth changing.

- **The binary ships with this plugin and is on `PATH`.** Invoke it as `brain`, no path prefix.
  It reads `~/.config/puck/brain.toml`. Where a command reports `CONFIG_ERROR` or
  `DATABASE_NOT_FOUND`, brain is not set up: say so and carry on. Setting it up is the user's
  decision.
  **Every command returns COMPACT TEXT, not JSON** — reads and writes both.
  `brain task get 12` prints `id: 12`, and piping that to `jq` is a parse error, not
  a value. **Pass `--json` on anything you intend to parse.** Never pipe a long-running command
  through `head`: it SIGPIPEs the process mid-run and leaves the work half-done while looking like
  a clean read — `migrate` is the real case, and it writes progress to stderr.
- **The tracker is shared across every repository.** A task filed from one project is visible from
  all of them. It is the one channel that crosses a repo boundary, which is what lets a
  cross-repo need become a filed task instead of a reach into someone else's root.
- **Load the `brain-cli` skill before using any flag beyond `brain task list`.** The surface is
  not guessable and several conventions are counter-intuitive — `--task-id` is singular, ID style
  differs per subcommand, and the status enum is closed. Guessing produces a
  command that errors, or worse, one that succeeds and records the wrong thing.
- **Abandoned work is `--status cancelled`, never `done`.** This is the one that fails silently:
  `done` marks it a completion, corrupting throughput rollups, and nothing reports the mistake.
- **Writing a FILE into brain's file root (`[file].root` in that config) goes through
  `brain file`, never the filesystem.**
  `brain file begin` opens a session-scoped transaction, `add`/`update`/`delete` accumulate in it,
  `end` commits and merges. **A file that already exists goes in with `--file <path>`, which
  reproduces it byte for byte.** `--content` is for a body composed inline, and it is a trap for
  anything else: crossing the shell as `--content "$(cat f)"` **silently strips every trailing
  newline** — command substitution does it, so `$(< f)` is identical, and no shell form avoids it.
  The write still reports success. No worktree to cut, no branch, no cleanup — the same reason nobody
  hesitates over `brain task create`. Load the `brain-cli` skill for the surface. Reaching
  for `Write` or `Edit` there **succeeds** — leaving the repository dirty for the next session with
  no error and no signal.
