# brain project and repo

Read this before the first `brain project` or `brain repo` command.

<project-and-repo>

```bash
# Projects. --status is closed and is NOT task status: active | paused | completed | archived
brain project create --name "NAME" [--description "DESC"] [--path "PATH"]
brain project list [--status active|paused|completed|archived]
brain project update ID [--name "NAME"] [--description "DESC"] \
  [--status active|paused|completed|archived] [--path "PATH"]
brain project resolve [--cwd PATH]   # cwd -> enclosing project; --cwd defaults to the process cwd

# Repos — the name/id vocabulary `task --repo` resolves against
brain repo list [--project N] [--visibility public|private]
brain repo show NAME_OR_ID
brain repo add --name "NAME" --path "ABS_PATH" [--project N] [--remote URL] \
  [--visibility public|private] [--default-branch BRANCH]
brain repo update NAME_OR_ID [--path "ABS_PATH"] [--remote URL] \
  [--visibility V] [--default-branch BRANCH] [--project N|none]
brain repo remove NAME_OR_ID [--force]
```

</project-and-repo>
