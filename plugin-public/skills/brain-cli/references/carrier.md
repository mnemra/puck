# brain carrier — syntax

Read this before the first `brain carrier` command. The four carrier traps that fail silently are in the
skill's core `<carrier-commands>`, not here: the body missing without `--json`, session-first resolution
with a permanent bind, the refusal's recovery order, and `resolved_by`.

<carrier-syntax>

```bash
# Carrier roots: the primary checkout (`main`) or a worktree a Puck session started in,
# resolved from cwd exactly as `project resolve` does.
brain carrier root show [--cwd PATH]      # -> project, repo, path, name (main|worktree basename), is_linked_worktree
brain carrier root register [--cwd PATH] [--session-id ID]  # idempotent upsert; call once per session, at session start
brain carrier root list                   # every registered root, all projects, no filter

# Carrier files: dated snapshots under <file root>/carriers/<repo>-<name>/.
brain carrier get [--repo NAME_OR_ID --name NAME]   # newest carrier; BOTH or NEITHER, never one alone
brain carrier write --file PATH                     # append; brain names the file, --file supplies a BODY ONLY
brain carrier list [--repo NAME_OR_ID] [--name NAME] # enumerate the series; each filter independent
```

A linked worktree named `main` is refused (`LINKED_WORKTREE_NAMED_MAIN`) — rename it.

`carrier write` never overwrites: brain stamps the date and next sequence, ignoring the file's name.

`get` takes `--repo`/`--name` together or neither (neither = this session's root; no carriers yet = `{}`);
`list`'s filters are independent.

</carrier-syntax>
