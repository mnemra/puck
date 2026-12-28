## All code work happens in a worktree

Every code-modifying change starts by opening a worktree. There is no size threshold below which
this stops applying.

- **The "no exceptions" rule exists because reasons are always available.** Skipping the worktree
  on a small, linear or single-writer change rationalizes past the discipline — consistency is what
  builds the habit, and the dispatch model depends on the habit. A defensible-sounding argument
  for skipping is the expected form of this failure, not a sign you found the real exception.
- **Working files are COMMITTED in the worktree while the work is open.** This is what makes a
  persisting worktree safe rather than a place things quietly die. `git worktree remove` deletes a
  **gitignored** file with `rc=0`, no refusal and no warning, while an **untracked** one makes it
  refuse. So the loud guard everyone assumes is there depends on the file not
  being ignored, and committing is the only thing that survives teardown either way.
- **An agent commits to its own worktree branch; landing on `main` and pushing stay with the lead.**
  An agent dispatched with `isolation: worktree` commits its work there, staged by path, never by any route
  that skips, disables, redirects or alters a hook, such as `--no-verify`/`-n`, a `-c` or `GIT_CONFIG_*`
  override, a hook-skip variable (`HUSKY=0`, `SKIP=`, `LEFTHOOK=0`), or a change to the hook file, rather
  than leaving uncommitted text that someone is already relying on.
  ⛔ **Test it before committing: `git rev-parse --abbrev-ref HEAD` must start `worktree-agent-`.** On
  any other branch, a lane's or `main`, you are not isolated: commit nothing and say so, and the lead
  commits. A brief saying "commit when done" does not lift that. **A dispatch carrying real mail text, by
  connector, paste or stored copy, says so in its brief and commits nothing, whatever its isolation**, by
  standing ruling; the lead commits after reading the diff. **Most of this is prose you hold.** The
  fence below refuses git aimed at the shared checkout; whether it stops a ref moved from inside your own
  worktree has not been measured, and `puck merge land` has no caller check, so the no-landing bar is
  prose there too. `tools:` cannot express a git argument, and the mail bar has no mechanism yet. A
  `PreToolUse` hook inspecting git arguments is the candidate: not built, and not a reason to drop this
  label.
- **The fence is scoped to your OWN repository, and is not a cross-repo guard.** It refuses git
  operations and writes aimed at your repository's shared checkout, so you cannot reach around the
  worktree into the tree you were isolated from. It does **not** stop you reading, writing or
  running git against a *different* repository (checked on an earlier Claude Code version; may have
  changed). Staying out of a sibling repo remains prose you have to follow, not a mechanism that will
  stop you.
- **A refusal is not always a boundary.** A command whose paths cannot be statically verified
  before it runs — a `~` expansion, a variable-indirected path, some compound forms — is refused
  wherever it points, including at targets that are permitted when written literally. Re-read the
  refusal text before concluding you have hit a fence; rewrite the path literally, or split the
  command.

*Canon: `P-Worktrees`. Anchors V-Reversibility, V-Decomposition.*
