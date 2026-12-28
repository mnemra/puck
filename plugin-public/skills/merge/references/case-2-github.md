# CASE 2 — landing in a GitHub-backed repo, by hand

Read this in full when `puck merge land` or `puck merge delete-branch` refuses `remote-case-unbuilt`.
The tool does none of what follows. Every step is by hand, and nothing enforces it.

## Contents

- Before step 1 — `<remote>`, `<owner/repo>`, `<base>`, and proving the remote answers
- 1. Preflight
- 2. The message
- 3. Squash
- 4. Push and PR
- 5. Land, then make the mirror true
- 6. Teardown
- STOP and hand back; report on success

<case-2-procedure>

**CASE 2 — GitHub. The tool refused `remote-case-unbuilt`; everything below is by hand, and it is the
procedure the refusal named as unbuilt.** The forge produces the merge; the local trunk copies the
answer. ⛔ The local trunk is never the target of anything that **creates a commit** — no `merge`,
`commit`, `cherry-pick` or `rebase` onto it. It moves only by fast-forward to a commit the remote already
holds.

Take `<remote>` and `<owner/repo>` from the refusal message and pass `-R <owner/repo>` to **every** `gh`
call — a bare `gh repo view` resolves from the caller's cwd and answers about the repo you are sitting
in. Prove the remote answers before relying on it:

```bash
GIT_SSH_COMMAND='ssh -o ConnectTimeout=5 -o BatchMode=yes' git -C <repo> ls-remote --exit-code <remote> HEAD
```

`timeout` is not on macOS PATH — bound with `ConnectTimeout`.

**`<base>`** is the forge's default branch:
`git -C <repo> symbolic-ref --quiet --short refs/remotes/<remote>/HEAD`, or
`gh repo view <owner/repo> --json defaultBranchRef --jq .defaultBranchRef.name`.

**1. Preflight, in order; any failure is a STOP.**

- Find the worktree from `git -C <repo> worktree list --porcelain`, never from a path convention — a
  wrong path matches nothing without error.
- `git -C <repo> log <base>..<branch> --oneline` is non-empty; `git -C <worktree> status --porcelain` is
  empty.
- No `scratch/` file on the branch: `git -C <worktree> ls-files scratch` is empty. Non-empty is a STOP —
  sweep per `/end-session` step 4 (promote or remove each file), commit, then continue. ⚠ A branch landing
  as-is skips step 3 and pushes every commit, so `git -C <repo> log <base>..<branch> --oneline -- scratch`
  must also be empty; a sweep commit cannot clear history, so non-empty is STOP and hand back.
- The repo's gate is green **from the worktree** (`cd <worktree> && <gate>` in one Bash call) —
  the branch is about to be public and the forge will gate it anyway.
- `git -C <repo> fetch <remote> --prune`, **then** `git -C <repo> status -sb`: `<base>` neither ahead of
  nor behind `<remote>/<base>`. The order is the check — `status -sb` reads the tracking ref, which is
  only as fresh as the last fetch.
- The effective merge method, **before** the push — two surfaces, intersected:
  ```bash
  gh repo view <owner/repo> --json squashMergeAllowed,rebaseMergeAllowed,mergeCommitAllowed
  gh api repos/<owner/repo>/rulesets          # then each active ruleset's allowed_merge_methods
  ```
  ⛔ Rebase-merge not in the intersection → STOP; never fall back to a remote squash, which discards the
  commit you built and synthesises another. ⛔ A 403 on rulesets is a STOP, not an absence — a free-plan
  private repo and a token without admin scope on a repo that *does* carry a ruleset are
  indistinguishable from the response. ⚠ `branches/<base>/protection` returns 404 on a
  ruleset-protected repo; only an empty ruleset list means unprotected.
- Visibility, once: `gh repo view <owner/repo> --json visibility --jq .visibility`, branching on
  `PUBLIC` exactly (`INTERNAL` is not public). It governs the commit trailer and the PR body below.

**2. The message.** Conventional subject; the body says why; the task number in it. Write it to a file
and `git -C <worktree> commit -F <file>` — heredocs and command substitution in the commit path break unattended
approval shapes. End with the co-author trailer; nothing adds it. ⛔ **PUBLIC repo — the trailer and
nothing else. Check it:**

```bash
[ "$(grep -c 'Claude-Session' <message-file>)" = "0" ] || { echo "SESSION URL IN THE COMMIT MESSAGE"; exit 1; }
```

A pushed commit message is world-readable and cannot be edited away afterwards.

**3. Squash — pre-push WIP collapse, one delivery = one commit.** A branch already at one commit skips
this. The sequence collapses the **whole** branch, so run it only on a single-delivery branch; two or
more genuine deliveries land as-is when each is clean, otherwise STOP — `rebase -i` is unavailable here.
In the worktree, because the branch is locked there:

```bash
git -C <worktree> rebase <base>                       # replay onto the trunk's tip FIRST
tree=$(git -C <worktree> rev-parse 'HEAD^{tree}')
base_sha=$(git -C <worktree> merge-base <base> HEAD)  # PIN the base the rebase landed on
git -C <worktree> reset --soft "$base_sha"            # the pinned SHA — NEVER the <base> ref
git -C <worktree> commit -F <message-file>
[ "$(git -C <worktree> rev-parse 'HEAD^{tree}')" = "$tree" ] || { echo "TREE MISMATCH — do NOT push"; exit 1; }
```

⛔ `reset --soft` commits the branch's tree onto whatever it resets to, so resetting to the moving
`<base>` ref silently reverts whatever the trunk gained between the rebase and the reset; the pin is what
closes that. The tree check catches index tampering only (a hook staging files mid-commit) — it cannot
see a base move. ⛔ A rebase conflict is `git -C <worktree> rebase --abort` and a hand-back with the
paths; left un-aborted, the worktree sits detached mid-rebase. ⛔ Never re-squash once the PR exists — a
later commit is a follow-up, not WIP; the force-push is separately gated and server-rejected under
`non_fast_forward`.

**4. Push and PR.**

```bash
git -C <repo> push -u <remote> <branch>               # plain; a non-ff rejection is STOP-and-look, never --force
gh pr view <branch> -R <owner/repo> --json url,state  # reuse an existing PR
gh pr create -R <owner/repo> --base <base> --head <branch> --title "<subject>" --body-file <file>
```

PUBLIC repo → the body is the change description only: no promo line, no session URL.

**5. Land, then make the mirror true.**

```bash
gh pr merge <PR#> -R <owner/repo> --rebase --match-head-commit <sha>    # refuses if the head moved; --auto where checks gate it
git -C <repo> fetch <remote> --prune
git -C <repo> checkout <base>
git -C <repo> merge --ff-only <remote>/<base>
[ "$(git -C <repo> rev-parse <base>)" = "$(git -C <repo> rev-parse <remote>/<base>)" ] || { echo "MIRROR DIVERGED"; exit 1; }
```

⛔ No `--delete-branch` on the merge — the worktree still holds the branch, and it would delete without
step 6's predicate. Never merge on pending or red; where protection requires the user to click, the decision
stands and only the click waits. ⛔ **The identity assertion is the check, not the `merge --ff-only`:**
with the local trunk *ahead* of the remote it prints `Already up to date.` and exits 0. A mismatch is an
**incident** — the local trunk was advanced in a repo where it is a mirror; stop and report before
reconciling. `reset --hard <remote>/<base>` is the recovery once that is understood, never the routine,
and `pull --rebase` converts the divergence into a permanent one. Rebase-and-merge lands new SHAs with
identical trees — expected, and the reason the trunk is assigned rather than advanced. CI red on the open
PR: fix in a **new commit on top** and push plain; do not fold it back.

**6. Teardown — only when the work is closed, and by hand.** `delete-branch` refuses CASE 2. Ancestry
is the wrong test after a forge rebase, so the predicate is patch-equivalence:

```bash
git -C <repo> for-each-ref --format='%(refname:short)|%(worktreepath)|%(upstream:track)' refs/heads/
cherry=$(git -C <repo> cherry <base> <branch>); rc=$?
```

Delete iff **all three** hold: `worktreepath` empty or the primary, **and** `rc == 0`, **and** no line
starts with `+`. Otherwise REFUSE and say which failed. ⛔ `rc != 0` is REFUSE, never *landed*:
`git cherry` writes its error to stderr and leaves stdout **empty**, so a failed run reads exactly like a
clean one. Empty with rc 0 → landed; `-` → landed under a different SHA, the normal CASE 2 result;
`+` → STOP with the count. Then `git -C <repo> worktree remove <path>`
**plain** — a refusal is information about something the cleanliness check did not see, and `--force`
deletes it silently — then `git -C <repo> branch -D <branch>`, `-D` because the predicate already
answered what `-d` asks. ⚠ Run each `git worktree` command as the sole content of its Bash call
(unverified sandbox-matching report; the habit costs nothing).

**STOP and hand back** on: the gate red; a `scratch/` path in the history of a branch landing as-is;
rebase-merge not in the effective set, or a 403 reading rulesets; the mirror identity check failing; the
delete predicate refusing (a `+` count, or `git cherry` non-zero); `worktree remove` refusing; a push
rejected non-fast-forward, or any `Bypassed rule violations` / `protected branch hook declined` /
`rule violation` line — hard stop, never bypass; SSH `communication with agent failed` — surface it, do
not switch transports.

**Report on success:** the delivery commit's short hash and subject, the PR URL, the trunk's new HEAD,
and whether the worktree was torn down or left open.

</case-2-procedure>
