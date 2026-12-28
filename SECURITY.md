# Security policy

## Reporting a vulnerability

Report it privately through GitHub's private vulnerability reporting: open this
repository's **Security** tab, then choose **Report a vulnerability**. Please do
not open a public issue for a vulnerability.

Include what is affected, why you think it is a problem, and steps to
reproduce it if you have them.

## In scope

- The plugin: its agents, skills, commands and rules, which are executed as
  instructions by a coding agent with tool access. One that tells an agent to
  run something unexpected, disable a guardrail or exfiltrate workspace content
  is a security problem.
- The `puck` binary and the Rust crates under `cmd/` and `libs/`.
- The hooks and scripts the plugin installs or runs.
- **Credentials or secrets committed to the tree.** See [Secret detection](#secret-detection).

## Secret detection

A `pre-commit` and a `commit-msg` hook under `.githooks/` refuse an added line or a commit
message that matches their pattern table. **They are off until a clone runs
`just install-hooks`.** They are a best-effort local layer, narrow on purpose.

- **What the table covers, a closed list** (the family names in `.githooks/secret-patterns.sh`):
  `aws-access-key`, `github-token`, `github-fine-grained-pat`, `stripe-key-prefix`,
  `slack-token-prefix`, `jwt`, `private-key-header`, `google-client-secret`,
  `google-refresh-token`, `google-access-token` and `ops-service-account-token`. Each has a
  fixed prefix or header and a pattern for it; read the table for the exact forms.
- **Every other credential class is uncovered by the hooks.** That includes Anthropic and OpenAI
  keys, Google API keys, crates.io, npm and GitLab tokens, connection strings with embedded
  credentials and `password`, `secret` or `token` assignments. There is no entropy scan. The
  table's header comment names more of the gaps.
- **Where they do not run:** `git commit --no-verify` skips both, a conflict-free merge skips
  `pre-commit`, and a cherry-pick, a revert, a rebase and `puck merge land`
  run neither.
- **What they read:** added lines of the staged diff and the commit message. A secret already
  committed is not found, and file names are not scanned.

On the GitHub repository, push protection and secret scanning are the server-side layer. Push
protection blocks known provider formats; it does not promise to catch the classes above.
`puck floor check` still prints `FLOOR secret-scan HELD`: that probe is not built, and these
hooks do not change it.

## Maintenance

This project is maintained by one person on a best-effort basis. There is no
response-time commitment and no bug bounty. Only `main` is supported; there are
no backports.
