# Risk register

Risks the maintainer has accepted and that are still live. An id is never reused, so the numbering has gaps. R-0001 is reserved for the tree-keyed gate record (#4487).

## R-0002: Private text or a credential that no check catches reaches the public repository

- **Status:** accepted
- **Date signed off:** 2026-12-24
- **Signed off by:** the maintainer
- **Replaces:** the earlier R-0002, an exception for having no secret check on commits. These regex hooks are an interim measure. The scanner chosen for every repository, betterleaks, is not built here, and no pull-request job scans for credentials. GitHub's non-provider patterns stay off, a decline made when that scanner was expected to cover them.
- **Rating:** medium likelihood, high impact
- **Actor:** a contributor's or the maintainer's own slip, and a mis-driven agent (write); passive readers and harvesters (read)
- **STRIDE category:** I
- **Rationale:** the commit hooks match a closed list of fixed shapes over added lines and the commit message, GitHub's push protection blocks known provider formats, and nothing checks for private text. Each of these can get through, and is public once pushed.
  - **Private text:** text that names other private projects or hosts, workspace layout, employment context, other people's names, or session and activity content. No check in this repository looks for it.
  - **Credentials with no fixed shape:** a secret without a fixed prefix (there is no entropy scan), a connection string with embedded credentials, or a `password`, `secret` or `token` assignment.
  - **Unlisted credential families:** a family the hooks' pattern table does not hold and push protection does not recognise. SECURITY.md lists the families the table covers.
  - **A listed family in a shape the table misses:** a Stripe or Slack token, or a Google refresh or access token, written straight after a letter, digit or underscore, as after a `\n` escape or `%3D`.
  - **Commits the hooks never see:** a clone where `just install-hooks` was not run, `git commit --no-verify`, a cherry-pick, a revert or a rebase. A conflict-free merge skips `pre-commit`.
  - **A secret in a UTF-16 file:** the hooks read bytes, so the pattern does not match.
  - **A bypassed block:** someone with write access can bypass a push-protection block.
- **Compensating controls:** the pre-commit and commit-msg hooks under `.githooks/`; GitHub push protection with secret scanning. `ci-repo` tests the hooks; it does not scan the tree.
- **Trigger:** the scanner landing here, when `puck floor check` stops printing `FLOOR secret-scan HELD`, ends the part of this entry it covers. Parked: nothing builds it by itself.
- **Response:** a leaked secret is revoked at its issuer; rewriting public history does not withdraw it.
- **Review:** every 3 months, the first one 3 months after the switch to the public repository. Parked, not deferred: nothing fires the review mechanically; it is raised with the maintainer through brain #5136, and each review files the next one.

## R-0003: Error text about puck's settings files escapes control characters only

- **Status:** accepted
- **Date signed off:** 2026-12-24
- **Signed off by:** the maintainer
- **Rating:** low likelihood, low impact
- **Actor:** any process running as the same user that can write `~/.config/puck/`, the session's own agent included
- **STRIDE category:** S
- **Rationale:** the escaping (`cmd/puck/escape.rs`) covers Unicode category Cc. Bidirectional overrides, zero-width characters, other format characters, the line and paragraph separators (U+2028, U+2029) and a literal backslash pass through, so a crafted key or path in a settings file can make an error line display misleadingly to the person or the session's agent.
- **Compensating controls:** newline, carriage return, tab and the other control characters are escaped. A reader that also splits lines on U+2028 or U+2029 can still see a split.
- **Response:** read the settings file the error names.
- **Review:** every 3 months, the first one 3 months after the switch to the public repository, and when settings can come from anywhere but the user's own home directory or the error text reaches another reader. Parked, not deferred: nothing fires the review mechanically; it is raised through brain #5136.

## R-0004: Settings files are opened before their type is checked, following symlinks

- **Status:** accepted
- **Date signed off:** 2026-12-24
- **Signed off by:** the maintainer
- **Rating:** low likelihood, low impact
- **Actor:** any process running as the same user that can write or redirect the settings paths
- **STRIDE category:** D
- **Rationale:** the reader (`cmd/puck/config_read.rs`) opens the file and then checks its type on the open handle, without `O_NOFOLLOW`. A symlink to a device node is therefore opened before it is refused, and a regular file on a stalled network mount can block the read. Following symlinks is kept so that symlinked dotfiles work, and checking the type before opening would check a different object from the one read.
- **Compensating controls:** a read stops at 64 KiB, and the open does not block on a FIFO. The resume guard reads a setting on each run; its hook entry has a 10-second timeout and `onFailure: "block"`, so on Claude Code 2.1.295 or later a hung read blocks the send. On an older version it goes through.
- **Response:** remove or repair the settings file or link.
- **Review:** every 3 months, the first one 3 months after the switch to the public repository, and when another actor gains a way to write or redirect those paths. Parked, not deferred: nothing fires the review mechanically; it is raised through brain #5136.
