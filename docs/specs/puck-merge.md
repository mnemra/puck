---
status: draft
drafted_at: 2026-09-07
revision: 6
revised_date: 2026-10-22
feature: puck-merge
stakes: high
---

# Feature: `puck merge` — land a finished branch on the trunk, and delete it when the work is closed

> **Spec for:** task `#3514`, the reimplementation of `libs/merge-core/` and `cmd/puck/merge.rs`.
> **Author:** DaVinci, 2026-09-07. Authored in applied (decide-and-lock) mode: every item below is a
> locked decision with its anchor, not a survey.
> **Reader:** the implementer who rebuilds the crate, and the test author who derives the acceptance
> suite. Both arrive cold. Nothing here depends on the conversation that produced it.
> **Supersedes as authority:** `plugin-public/skills/merge/SKILL.md` (last changed at
> `3fdaff56a47fad02b31c95609474a7f3c0c9ea72`) for everything `puck merge` does. The skill remains
> the procedure a human follows; where it and this spec disagree, this spec governs the tool, and
> §11 lists the skill amendments owed.
> **Revision 2 (DaVinci, 2026-09-07):** amended against activities 5034–5036 — Forge's R40 probes,
> Warden's review, Glitch's re-derived suite — where two lenses independently found defects the
> spec, satisfied exactly as written, permits. A superseded criterion stays on its requirement as a
> rejected alternative carrying why it lost (`P-PreserveDecisionSpace`); the narrative of the
> amendment is in the commit, not here.
> **Revision 3 (DaVinci, 2026-09-27):** amended against task `#3704` — `delete-branch`'s landed
> predicate was exact ancestry, on the claim that patch-equivalence "cannot arise in CASE 1"; measured
> false in another repository, where a branch landed by a rebase outside the tool is an ordinary
> CASE 1 event. The predicate gains a patch-equivalence fallback (R36, R42, R43), stated as a change
> to a destructive guard that fails closed. Same discipline as revision 2: superseded text stays on
> its requirement with the reason it lost; the narrative is in the commit.
> **Revision 4 (DaVinci, 2026-10-05):** amended against tasks `#3520` and `#3518` — the first real
> use of `delete-branch` (2026-09-07) removed the worktree's registration and then failed to remove
> its directory, reporting exit 3 with the registration already gone; and a conditional-delete
> refusal on a branch with no worktree reported exit 4 with nothing modified. Both are outcomes the
> spec, satisfied exactly as written, permitted or was silent on. The amendment was first authored
> on 2026-09-08 as a revision 3 that never landed (commit `84fda613d939ac8bc73f2140aecca186cd1a1865`
> on branch `worktree-agent-a951581063fcfa32a`); revision 3 as landed was written without it, and
> Peter ruled on 2026-10-05 that it be folded in rather than ruled superseded. Every amendment from
> that draft is carried here, renumbered where revision 3 took the number (its R42 is R44, its
> probe (h) is (n), its S-DEL-7…10 are S-DEL-14…17), and restated where revision 3's
> patch-equivalence path changed a premise it rested on (R37's residual). Same discipline as
> revisions 2 and 3: superseded text stays on its requirement with the reason it lost; the
> narrative is in the commit.
> **Revision 5 (DaVinci, 2026-10-19):** amended against tasks `#3641` and `#4090` —
> `delete-branch`'s landed predicate accepts almost none of the finished agent worktrees another
> repository accumulates (relayed, 2026-10-19: 152 agent worktrees, 34 with a branch that is an
> ancestor of `main`, 4 both ancestor and clean), because content lands there collapsed, through
> red→green merges, or as uncommitted notes, and a worktree holding no branch cannot be addressed by
> the tool at all. The predicate gains a per-file **content** tier after patch-equivalence (R45),
> every refusal names the entries that are not on `main` (R46), a third subcommand
> `delete-worktree` addresses a detached worktree (R47), agent memory is placed (R48), and the tier
> ships with its differential test (R49). Same discipline as revisions 2–4: superseded text stays
> on its requirement with the reason it lost; the narrative is in the commit.
> **Revision 6 (DaVinci, 2026-10-22):** amended against task `#3614` and Peter's rulings of
> 2026-10-22 (activity 7914). Ignored agent memory is now **carried** by both delete verbs, after the
> landed predicate and before any destructive step, using the operation that revision 7 of
> `docs/specs/2026-09-17-agent-memory-carry.md` specifies (R29, R21). That replaces the guard placed
> before **landed** (R36, R48). It adds one identifier, `memory-harvest-failed` (R7), which is the
> one exit 4 R44's lines do not describe (R6, R44), and scenario rows S-DEL-40 and S-DEL-41;
> S-DEL-26 and S-DEL-38 are re-derived. It closes the `#3614` dependency this spec held open in §1.4.
> Same discipline as revisions 2–5: superseded text stays on its requirement with the reason it
> lost; the narrative is in the commit, and this revision's gate pass is recorded in the carry
> spec's §10.
> **Amended 2026-10-22, revision 6 unchanged** (`#3614`): R48 states where the `memory:` lines sit
> on exit 0, sanctions three more test edits found by the delivery-1 red phase, and places
> S-DEL-26's test in-crate (§7 item 12). The gate pass is in the carry spec's §10.
> **Amended 2026-10-25, revision 6 unchanged** (`#3614`): R48's `written:` lines are one per
> written path, a created directory included (Peter's ruling, the carry spec's F-WRITTEN), and R48
> gains two black-box criteria for where the `memory:` lines sit after an exit-4 refusal that came
> after the carry. The gate pass is in the carry spec's §10.
> **Amended 2026-10-25 again, revision 6 unchanged** (`#3614`, Puck's decisions in activities 8548
> and 8563, for Peter's retrospective review). R48 raises a refusal made after the carry wrote from
> exit 1 or 3 to exit 4, keeping its identifier and printing the `written:` lines, and it prints a
> skipped link even when the population is empty. R44's and R6's exceptions widen to match. The
> gate pass is in the carry spec's §10.
> **Amended 2026-10-25, revision 6 unchanged** (`#4311`, Puck's decisions in activities 8564 and
> 8575, for Peter's retrospective review). `delete-branch` no longer removes a worktree with
> libgit2's prune: both verbs remove the directory first, in tool code. So R44's fifth row, the
> prune's directory-stands state, is superseded, and the sentence it struck is reinstated. Before
> step (1), both verbs re-read the target's identity (R37). Step (1) removes `.git` after every
> other top-level entry (R38). §1.4's lock residual is restated. The gate pass is in the carry
> spec's §10.
> **Amended 2026-10-28, revision 6 unchanged** (`#4311`, Puck's decisions in activities 8610, 8630
> and 8633, accepted by Peter in activity 8770). R38's black-box `.git`-last criterion now locks only
> the names that list after `.git` in the fixture's own listing, and the test fails when none does.
> R38's order gains a second listing of `<wt>` before `.git` goes, with its criterion. The window
> that listing leaves open is a named residual. The gate pass is recorded in the commit that made
> this amendment.
> **Amended 2026-10-28 again, revision 6 unchanged** (`#3614`, Peter's rulings in activity 8872).
> R48's verbs pass the carry's proof to `cleanup::execute` and `cleanup::worktree_execute`, which
> cannot be called without it (the carry spec's R35, F-TOKEN). The carry's temporary files now live
> in `.claude/agent-memory/.puck-carry-tmp/`, a directory the carry creates when first needed (the
> carry spec's R31, F-TMPDIR), so R48's raised-refusal criterion lists one more `written:` line.
> R6 needed no edit: no identifier or exit code changes. The gate pass is recorded in the commit
> that made this amendment.
> **Amended 2026-10-28 a third time, revision 6 unchanged** (`#3614`, Peter's ruling in activity
> 8964 and Warden's spec-stage read in activity 8948). The carry's temporary directory moved beside
> the store, to `.claude/.puck-carry-tmp/` (the carry spec's R31, F-TMPLOC), so R48's raised-refusal
> criterion names that path. The proof R48's verbs pass now also binds the primary checkout and the
> ignore policy (the carry spec's R35); no identifier or exit code changes. The gate pass is
> recorded in the commit that made this amendment.
> **Amended 2026-10-28 a fourth time, revision 6 unchanged** (`#3598`, `#3410`, Peter's scope ruling of
> 2026-09-17 in `#3598` activity 5402, and his ruling of 2026-10-28 in activity 9056, which confirms
> the fork workflow and strikes the same-repository collapse). Topology stops counting remotes and
> classifies by the repository each remote names (F16). R11 is restated. R12 and R13 widen. Three requirements are
> new: R50, the URL grammar and normalisation; R51, the closed set of remote shapes; R52, the
> by-hand fork procedure the skill carries. R7's exit-1 row gains four identifiers and retires
> `multiple-remotes`. S-TOPO-4 and S-TOPO-9 are re-derived and S-TOPO-11 … S-TOPO-30 are new. The
> same amendment carries Peter's direction of 2026-10-28 in activity 9058 as F17: a repository may
> require the fork shape. R53 is new: the repository declares it in a committed `.puck-merge.toml`
> on `main`, and the tool then refuses every shape except CASE 2-fork. R51's CASE 1 and CASE 2 hold
> only where no declaration is found, R52 states that work branches never live on `origin` (under the names reversed on 2026-10-31, never on the canonical repository, `upstream` by default), R7
> gains `remote-fork-required` and `merge-declaration-invalid`, and S-TOPO-31 … S-TOPO-42 are new.
> The gate pass is recorded in the commit that made each part of this amendment.
> **Amended 2026-10-28 a fifth time, revision 6 unchanged** (`#3598`, `#3410`, Peter's ruling in
> `#3598` activity 9086 and Puck's dispositions of the spec-stage security read in activity 9083,
> for Peter's retrospective review). The declaration names its canonical repository (F18): R53's
> grammar is exactly two keys, `landing` and `canonical`, and a declaring repository whose
> `origin` names another repository refuses `remote-origin-not-canonical` (renamed `remote-not-canonical` on 2026-10-31, R7). R53 runs in every shape,
> and both CASE 2 refusals carry a fourth line, `declaration:` (R12). The tool refuses
> `git-env-unsupported` when its environment carries a variable that makes git read config or a
> repository libgit2 does not (R11), and R50 names the config sources it cannot see. The by-hand
> procedures check the URL git resolves before any remote is contacted (R52). R7 gains the two
> identifiers, R6's exit-1 row widens to the environment, and S-TOPO-43 … S-TOPO-55 are new. The
> gate pass is recorded in the commit that made this amendment.
> **Amended 2026-10-31, revision 6 unchanged** (`#3598`, Puck's dispositions in activity 9119 of
> Warden's round-2 spec-stage security read, for Peter's retrospective review). The fourth and
> fifth amendments of 2026-10-28 were first drafted on a worktree branch that never landed, cut
> before `#3614`'s second and third amendments of that day reached `main`. Those drafts are
> superseded by this re-application onto `#3614`'s text, which they leave unchanged, and nothing
> here depends on the draft commits surviving. The gate pass over both amendments as re-applied,
> and the round-3 reviews of 2026-10-31 (Cerberus and Warden, `#3598`), are recorded in the
> commit that lands this amendment on `main`.
> This amendment folds Warden's three round-2 Mediums (F20). R50 names the system config file git
> compiles into its build, which libgit2 does not read, and §7 item 15 no longer says a system
> rewrite always turns the suite red. R52's URL check gains a third command,
> `git config --show-origin --get-regexp 'insteadof|pushurl'`, whose STOP rule applies R50 (b)
> and (d) to what git reads. A `trunk-missing` refusal in a repository with a remote prints a
> `truth:` line (R53 (1), R12). The skill's route checks that remote's URLs before it fetches, and
> takes the remote's name from the line (R52). The fork block writes step (1)'s fetch out and
> orders the URL check before it (R52). S-TOPO-42 and S-TOPO-48 are re-derived. No identifier or
> exit code changes. The gate pass is recorded in the commit that makes this amendment.
> **Amended 2026-10-31 again, revision 6 unchanged** (`#3598`, Peter's rulings in activities
> 9599, 9601 and 9604). The fork shape's remote names are reversed to the GitHub standard and
> become configuration (F21). By default `origin` is the fork and `upstream` the canonical
> repository; a clone may override either in its own `.git/config`, as `puck-roles.fork` and
> `puck-roles.canonical`. R54 is new: it reads those two keys and refuses a bad override as
> `remote-roles-invalid`, a new exit-1 identifier (R7). R51 (c) classifies under R54's names. R53
> (7) compares `canonical` with the canonical-role remote, and its identifier is renamed
> `remote-not-canonical`. R52's fork block takes every remote name from the refusal's lines. R11,
> R12 and §6 state the new order and roles. S-TOPO-4, S-TOPO-23 … S-TOPO-27, S-TOPO-31, S-TOPO-32,
> S-TOPO-43, S-TOPO-44, S-TOPO-46 and S-TOPO-48 are re-derived, and S-TOPO-56 … S-TOPO-60 are new.
> The gate pass is recorded in the commit that makes this amendment.
> **Amended 2026-10-31 a third time, revision 6 unchanged** (`#3598`; Peter's fold ruling, `#4478`
> item (1); `#4429` activity 9274). R52 lets the fork block fold a fix into a delivery nobody has
> approved and push it with exactly one force form, `--force-with-lease=<branch>:<lease-sha>`, to
> `<fork-remote>` (written in full by the fourth amendment below, which supersedes this short
> form: `--force-with-lease=refs/heads/<branch>:<lease-sha>` with a full refspec). Nothing force-pushes the canonical remote, and nothing pushes `main`. Whether a
> delivery is approved is an input the procedure reports, not something it computes. R51 notes
> that `#4478` item (5) is its classification, not a tool landing. The gate pass is recorded in
> the commit that makes this amendment.
> **Amended 2026-10-31 a fourth time, revision 6 unchanged** (`#3598`, the round-4 Warden and
> Cerberus reads). F22 records the fold ruling. R52's fold re-runs the URL and identity checks in
> its own `<fold-a-fix>` region, reads the lease with `ls-remote` and requires it to be an
> ancestor of the branch's pre-fold tip, and every push and ref is written in full. R12's
> `remote-fork-unbuilt` first line marks each role `default` or `override`. R11's `origin` +
> `upstream` criterion and §9's F18 locks are re-derived for F21's names. R54 renders an unknown
> key and states why (e) refuses a one-remote clone. No identifier or exit code changes. The gate
> pass is recorded in the commit that makes this amendment.
> **Amended 2026-10-31 a fifth time, revision 6 unchanged** (`#3598`, the round-5 Warden and
> Cerberus reads). R52's fold region runs its re-checks before both of its pushes, the approved
> fix's included, and before anything changes the local branch: the fixup and autosquash move
> after the ancestor check. The region pins its URL check's STOP rule and `url` reads as a fourth
> place, STOPs on `main`/`<base>` before either push, takes the lease from the `ls-remote` line
> whose ref is byte-equal to `refs/heads/<branch>`, and names the way back into the region. R54
> gains a criterion for (e) in a one-remote clone, and S-TOPO-59 a clause. §9's F17 and F19 locks
> are re-derived for F21's names, and §3's residual (4) covers the region. No identifier or exit
> code changes. The gate pass is recorded in the commit that makes this amendment.
> **Amended 2026-10-31 a sixth time, revision 6 unchanged** (`#3598`, Peter's ruling on the
> round-5 Cerberus Domain Question 2, brain activity 9705). R52's fold region no longer obtains
> a `remote-fork-unbuilt` refusal by running `delete-branch`: where the session holds none it
> STOPs and hands back, and a new criterion fails any `puck merge` invocation in the region. The
> probe stays as a superseded reading with its reason. §9's open question is resolved and §11's
> row follows. No identifier, exit code or built behaviour changes. The gate pass is recorded in
> the commit that makes this amendment.
> **Amended 2026-10-31 a seventh time, revision 6 unchanged** (`#3598`, the round-6 Warden and
> Cerberus reads). R52's fold region changes the local branch only in `<wt>`, the worktree holding
> `<branch>`, and STOPs unless `<wt>`'s HEAD is that branch. Its way back aborts a rebase in
> progress, checks HEAD again, and only then resets `<branch>` to `<old-tip>`. Before each of its
> two pushes it reads the fork remote's resolution again, so the window between check and push no
> longer spans the rebase, and §3's residual (4) shrinks to match. The no-`puck merge` criterion is
> retitled for what it tests and gains a seed for each literal arm, and the region no longer
> carries its own prohibition. (b) says `hand back`, and `gh api repos/<truth>` is ordered before
> the region's first push. §9 and §11 follow. No identifier, exit code or built behaviour changes.
> The gate pass is recorded in the commit that makes this amendment.
> **Amended 2026-10-31 an eighth time, revision 6 unchanged** (`#3598`, the round-7 Cerberus and
> Warden reads, and Peter's two rulings on Warden's Domain Questions, brain activity 9795). R52's
> fork block reads the contacted remote's resolution again immediately before every command that
> contacts a remote, not only before the fold region's pushes, with the contact's own `-C`, and a
> criterion pins that re-read to the two lines above each contact. The command criteria become one
> allowlist over every line of the block, fenced or prose: each permitted head lists the whole
> commands it may run, marked for the fold region or outside it. The four-verb `-C <repo>`
> deny-list and the fenced-only push and `--force` rules are superseded. The fold region writes
> (e)'s integration as commands in `<wt>`, names the fixup target `<delivery-sha>` and rebases onto
> its parent, reads `<wt>`'s tracked state after the fixup and before the reset, runs the gate
> before each re-read, and makes a push rejected on its lease a STOP. §3's residual (4), §9 and
> §11 follow. No identifier, exit code or built behaviour changes. The gate pass is recorded in the
> commit that makes this amendment.
> **Amended 2026-11-03, revision 6 unchanged** (`#4346`, `#4369`, `#4405`, DaVinci; first pinned 2026-10-28 at
> `fe569fd`; code facts read at `35394b0d88607de94ab86de55012a31ee4ddae84`). Both verbs and `docs/specs/2026-10-16-puck-home.md` R9 read a worktree's
> lock through one tool-code function, `merge_core::worktree::read_lock_entry`, which opens `locked` once without
> following a link and judges it by the open handle (R37). §1.4's build finding 1 is superseded there. A link at
> `locked` that resolves to a regular file now refuses as `worktree-lock-unreadable`. A present lock has its own id
> (§1.4, R7), and its refusal no longer names one verb. Every value both verbs print follows
> `docs/specs/2026-09-17-agent-memory-carry.md` R36 (specified, not built), the fix for that spec's G14; R32, R34, R35 and R44 point to it.
> The gate pass is recorded in the commit that made this amendment.
> **Amended 2026-11-03 again, revision 6 unchanged** (`#3598`, Peter's ruling of 2026-11-02 in activity
> 10080, `#4526`, and the round-8 Cerberus and Warden reads). A pull request is one commit and a fix
> squashes into it, approved or not (F23). F22's approved-delivery half is superseded: R52's (c) is
> retired, so the fold region holds one push and the block seven contacts, and step (3) and (f) each
> read the branch's commit count. The re-read and its contact now sit in two fenced blocks with one
> fixed sentence between them (R52). The teardown's order is pinned, and the allowlist compares byte
> for byte, takes one contact per line and refuses a prefix. §7 item 15's population reaches the
> `verify-smoke` recipe. §3's residual (4), §8, §9 and §11 follow, and §11's line cites are re-read at
> `411d135`. No identifier or exit code changes. The gate pass is recorded in the commit that makes
> this amendment.

## 1. Frame — the closed world for this spec

There is no separate Frame artifact for `#3514`. The locked architectural directions were ruled by
Peter and relayed in brain activities and in the dispatch that produced this document; they are
recorded here, each with its source, so the Spec's boundary is checkable. Nothing outside this
section enters a requirement below.

**Sources read in full, in descending authority** — `brain activity list --task-id 3514`, entries
5024–5030 (all seven); `CLAUDE.md` at `3fdaff56a47fad02b31c95609474a7f3c0c9ea72`;
`plugin-public/skills/merge/SKILL.md` at the same SHA; Glitch's 38 derived scenarios (commit
`98b5006` on branch `worktree-agent-ab91a4becdc363bd9`, file
`scratch/2026-09-06-merge-acceptance-scenarios.md`); the bound suite `cmd/puck/tests/merge_acceptance.rs`
at `352b95b55eb39ced1e3c97d882362e045d1a656c`; and the existing implementation under
`libs/merge-core/` and `cmd/puck/merge.rs` at that same SHA, read as evidence of what the problem
contains and never as a specification. **For revision 2:** activities 5034 (Forge, the five R40
probes), 5035 (Warden, review of the `git2` rewrite) and 5036 (Glitch, the re-derived acceptance
suite), each read in full on 2026-09-07; and two measurements taken with plain `git` against this
repository on this volume, cited where they are used (R5, R23). **For revision 3:** task `#3704`'s
body (`brain task get 3704 --json`, read 2026-09-27) and the dispatch that relayed it; the shipped
implementation `libs/merge-core/cleanup.rs` and `libs/merge-core/refs.rs` at
`69d4bceec11a3b93f11d33c95d1e50e51facdc2a`, read as evidence of what the predicate computes today;
`git2 0.21.0`'s `src/diff.rs` (`Diff::patchid`, line 292) from the local cargo registry. ⚠ The
measurement revision 3 rests on — 26 branches in another repository not ancestors of that repository's `main`, 12 of
them with zero `+` lines and a non-zero `-` count from `git cherry main <branch>`, against a
known-unlanded control printing 11 `+` lines — is **relayed** from the task body and was not
re-measured from this root (`puck-repo-is-the-boundary`); every requirement below that depends on it
depends on it as a relayed finding. **For the revision-3 correction of 2026-09-28:** Forge's R40
(h)–(l) probe outcomes from `libs/merge-core/patch_equivalence.rs`'s `probes` module, relayed by
Puck and not re-run by the author — (i) contradicted the draft's assumption that libgit2's patch-id
distinguishes two binary edits, and R42 (e), R42's binary criterion, R40 (i) and R43 were amended
against it before revision 3 landed. **For the second correction, same day:** Warden's review of
`#3704` (relayed by Puck; H1, L1, M1, M2, L4), whose H1 is an inference from the vendored libgit2
source and not a measurement until R40 (m) runs — stage 3 of R42 (e) was rewritten from a
concatenation to a per-line origin sequence against it, with the fixtures Warden supplied made
criteria. **For the third, same day:** Warden's re-review (M-A, L-A) and Forge's measurement of
M-A (`m_a_same_insertion_into_a_repeated_stanza_is_a_named_residual`, relayed by Puck) — which
falsified the premise the backup-ref rejection rested on; that decision is re-opened for Peter
(§9) rather than re-locked, and the build proceeds without the ref until he rules. **For revision
4:** tasks `#3520` and `#3518` (`brain task get … --json`, read in full 2026-10-05, each with zero
activity rows, and treated as a prior session's claims); the unlanded draft at
`84fda613d939ac8bc73f2140aecca186cd1a1865` (`git show`, read in full) and the memory commit beside
it, `148cb6b6b3c7c7b4c3a3de2730edd87e4c845f4e`; `libs/merge-core/cleanup.rs`,
`libs/merge-core/worktree.rs`, `libs/merge-core/error.rs` and `cmd/puck/merge.rs` at
`49ce88f1683b6e2c7f006f2ea1e34b56bf090326` (`main` at the time of writing), read as evidence of
what the tool does today and never as a specification — `git log` over those four files shows no
commit since `ad2afa9`, so both incidents' code paths are as `#3514` and `#3704` landed them;
`plugin-public/skills/merge/SKILL.md` at `18f29b67edd2488fca7274fe300092dd80bf3f32` for §11; every
value and principle cited in the revision-4 text, each opened this pass; and the draft's three
measurements with plain `git` 2.50.1 (2026-09-08), **each re-measured on 2026-10-05 with git 2.54.0
(Apple Git-157)** in a throwaway repository on this volume and holding — cited where they are used
(R37, R38). The draft's own commit `d880cb4` (Forge's message-half fix for `#3518`) no longer
resolves in this repository — squashed into `5275324` — so it is cited through `#3518`'s body,
which names it, and not as an object to open. **For revision 5:** tasks `#3641`, `#4090`, `#3382`,
`#3614`, `#4038`, `#4037`, `#4087` and `#4035` (`brain task get … --json`, each read in full on
2026-10-19) and the activity rows of `#3641`, `#4090` and `#3614` (`brain activity list --task-id N
--json`); Peter's ruling on `#4090` (activity 7673, 2026-10-19) and his 2026-08-20 ruling on
`#3382`; `docs/specs/2026-09-17-agent-memory-carry.md` (R19–R21, §6.3, §8, §9.1) and
`docs/specs/2026-10-16-puck-home.md` (lines 105–112 and 704–710) as project-local records;
`libs/merge-core/cleanup.rs`, `libs/merge-core/error.rs`, `libs/merge-core/worktree.rs`,
`libs/merge-core/patch_equivalence.rs` and `cmd/puck/merge.rs` at
`25eb6a7287a220b9e70ca9439d935096ee6a74f6` (`main` at the time of writing, this worktree's HEAD),
read as evidence of what the predicate computes today and never as a specification;
`plugin-public/skills/merge/SKILL.md` at the same SHA for §11; and every canon item revision 5
cites, each opened this pass under `plugin-public/canon/` at that SHA. ⚠ The measurement revision 5
rests on — 152 agent worktrees in another repository; 34 whose branch is an ancestor of `main`, 115 not, 3
detached; 69 clean and 83 carrying uncommitted or non-build ignored files; 3 locked; 4 both
ancestor and clean (activity 7671, Puck, read-only over `git -C <sibling-repo> worktree list
--porcelain`, `agent-*` paths only) — and the September by-hand sweep (17 trees, every file on
`main` identically or in a later version except one uncommitted Charon lesson in a detached tree;
`#3641` body) are **relayed** and were not re-measured from this root
(`puck-repo-is-the-boundary`). Patch-equivalence was not measured on the pile at all, so "the
fallback accepts almost none of them" is an inference from the ancestry and cleanliness counts
together with `#3641`'s account of how content lands there, never a count.

### 1.1 Locked directions

| # | Direction | Source |
|---|---|---|
| F1 | The git library is **`git2`** (libgit2 bindings), not `gix`. The existing `gix` crate is rewritten. | Peter, 2026-09-07: *"switch to git2, i won't spend a huge amount of time trying to get gix to work."* ⚠ Relayed by the dispatch; **not found in activities 5024–5030** (checked 2026-09-07). Carried as a ruling on the dispatcher's word. |
| F2 | The four defects found under `gix` — ambiguous revspec resolution with no warning, a ref move that moves neither HEAD nor the checkout, no hooks run, an empty commit message accepted — are stated as **requirements on the tool** (R5, R9, R23, R29), so they hold whichever library sits underneath. Where library behaviour cannot be established from documentation, the requirement stands and is marked **probe required** (R40). | Dispatch; activity 5029 (Warden, *"the requested class"*, four instances). |
| F3 | **CASE 1** (local-only, no remote) is complete. **CASE 2** (GitHub remote) is detected and **refused** with a message naming what is unbuilt. The refusal is reachable from **every** subcommand. | Task `#3514` body; activity 5029 F5 (refusal unreachable from `delete-branch` as built). |
| F4 | **`BaseMoved` ships as a refusal.** A branch whose trunk advanced with independent commits since the branch point is refused, not merged; recovery is a manual rebase in the worktree. The three-way merge stays off the call path. | Activity 5028, ruling 2. |
| F5 | **`land` refuses unless the repository handle is the primary checkout with the trunk checked out.** It must not check out the trunk itself — considered and rejected. The error names the primary checkout's path. | Dispatch (locked); activity 5029 F3 (both failure modes measured). |
| F6 | **The trunk is `main`.** Nothing derives it and nothing may outvote it. `delete-branch` takes no caller-supplied base. | `CLAUDE.md` at `3fdaff56…`, *Remote and merge posture*, first bullet; activity 5029 F2 (`--base` is the deleted clause reinstated under another name). |
| F7 | **merge-core enforces the task-number rule itself, before the ref write**, because no hook can fire on a library-written commit. `#NNNN` anywhere in subject or body. | Activity 5028, ruling 3. |
| F8 | **`Co-Authored-By` is pass-through only**, explicitly not mechanised. | Activity 5030 (Puck's disposition, 2026-09-07); dispatch. |
| F9 | **Cleanup (`delete-branch`) is a separate subcommand**, never an automatic tail of landing. | Activity 5027; `P-Worktrees` statement, *"landing advances the trunk, it does not close the work"*. |
| F10 | **Two judgment residues stay outside the program:** the operator invoking the command **is** the "is this done" decision; the commit body is operator input, never generated. | Task `#3514` body, *THE SPLIT*. |
| F11 | **This branch squashes to one commit**, wip scaffold and typed commits together. The general predicate for a multi-typed-commit branch was **not** ruled — closed here as G2 (R20). | Activity 5028, ruling 1. |
| F12 | Placement: a `puck` subcommand with the merge logic in its own crate behind a thin wiring layer, so a later extraction is a move rather than a rewrite. | Activity 5024. |
| F13 | **An operator-supplied name is never a thing a guard can compare against.** Every guard, every conditional write and every report is keyed on a **resolved-branch identity** constructed only from a live reference, carrying the canonical full ref name and the object id (R5). The raw string is used once, as a key, and nowhere else. | Puck, dispatch 2026-09-07, after the class recurred three times with a fix closing one limb each time: tag shadowing (5029 F1), a caller-named trunk (5029 F2), case folding (5035 C1 / 5036 G-CASE). ⚠ A dispatcher's direction relayed as such, not a Peter ruling. |
| F14 | **`delete-branch` in CASE 1 accepts a branch that is not an ancestor of `main` when every commit in `main..<branch>` is patch-equivalent to a commit on `main`, and still refuses when any commit is not.** The route is *extend `delete-branch`*; the predicate's exact shape is this spec's to lock (R36, R42). The reason it is needed: a Puck session rooted in a linked worktree dispatches agents into sibling worktrees, the harness's worktree fence refuses raw `git` aimed at a sibling or at the primary, and `puck merge` is the one teardown path that runs from there. | Task `#3704` body, Peter's choice relayed by Puck, 2026-09-27: *"Peter chose this route over routing teardown through the primary-checkout session or splitting the repo."* ⚠ Relayed; the ruling's own words are not in the task body. The measurement it rests on is relayed too (§1, sources). |
| F15 | **Teardown establishes that a worktree's content is on `main` when neither ancestry nor patch-equivalence does — per entry, for a branch's committed content, for its uncommitted entries, and for a worktree that holds no branch — and reports per entry what is not.** The route is *extend `puck merge`*: a content tier in `delete-branch`'s predicate (R45) and a sibling `delete-worktree` for the detached case (R47), because routine teardown will run in a plugin hook with a session at the primary checkout as the fallback, and both paths call the same predicate and read the same report. The hook, its trigger and WHEN teardown fires are not this spec's (§1.4, §8). | Task `#3641` body (the four ways content lands under other commits; the by-hand sweep that found one real loss); task `#4090`, Peter's ruling of 2026-10-19 relayed by Puck in activity 7673: *"Plugin hook, primary session as fallback (Recommended)"* — rejected there: a primary-checkout session only, and holding until `#3641`. ⚠ Relayed; Peter's own words beyond the option label are not in the task body. |
| F16 | **Topology classifies by the repository each remote names, never by how many remotes there are. The fork workflow's classification and the merge skill's by-hand procedure for it ship in one change, and landings stay by hand.** Remotes naming different repositories are the fork shape. Several remotes naming one repository are not accepted: the collapse 5402 rules was struck on 2026-10-28 (§1.3). The tool's GitHub half was offered and not chosen, and so was a classifier-only change. | `#3598` activity 5402 (Puck's record of Peter's ruling, 2026-09-17; not Peter's own words), as recorded: *"scope RULED: SKILL + CLASSIFIER. (1) The merge skill gains the fork procedure exactly as measured in the two landings (push to fork, cross-repo PR with --head <owner>:<branch>, merge on origin, mirror against origin/main, teardown deleting the fork branch, plus the gh api identity check on the hardcoded names and the reopen-from-fork-over-force-push guidance). (2) The classifier stops counting remotes and classifies by what each remote points at, closing #3410 in the same change: several remotes resolving to the same owner/repo over different transports collapse to one; remotes pointing at different repos are the fork shape. Landings stay BY HAND - building the tool's GitHub half (push, PR create, merge-method and ruleset checks, merge, mirror assertion) was offered and NOT chosen; classifier-only was also offered and not chosen."* Kept in scope 2026-10-28 (`#3598` activity 9034; relayed, paraphrased: finish the merge and memory-carry work). The same activity 5402 records **Puck's proposed shape, not ruled**: keep `classify()` offline, take truth from the trunk's tracking remote and the push target from `remote.pushDefault`, and leave the `gh api` fork/parent identity check as a procedure step. R51 takes the offline half and the procedure-step half, and rejects the role-derivation half for the reason given on R51. The two landings the procedure is measured from are relayed from `#3598`'s body (PRs 105 and 106 on one clone, 2026-09-16/17) and were not re-run from this root. `#3598` activity 9056 (Puck's record of Peter's AskUserQuestion answer, 2026-10-28, relayed), paraphrased: yes, build it. The fork workflow stands even though no live clone has a fork remote (DaVinci measured on 2026-10-28). The option he picked also said to drop the same-repository collapse rule (R51), which only one old two-remote shape used. |
| F17 | **A repository may declare that the fork shape is the only shape it lands in. Where it does, the tool refuses every shape it would otherwise accept except CASE 2-fork.** Each repository chooses whether to declare, by its own commit, and the tool names no owner. The mechanism by which the tool knows is this spec's lock (R53), not a ruling. | `#3598` activity 9058 (Puck's transcription of Peter, 2026-10-28, spoken by voice; relayed), paraphrased: work goes through forks, with no direct PRs or branches on the main repository. The same activity records **Puck's reading, labelled as inference** there: *"for a repository owned by mnemra, the fork shape is the ONLY accepted CASE 2 shape. puck merge refuses a plain single-origin CASE 2 there, so no PR is opened from a branch on mnemra/<repo>, and work branches live only on the fork."* This spec takes Peter's statement as the direction. It does not take the reading's key, ownership by `mnemra`, because `puck merge` ships in `plugin-public/` and installs into every repository, so it may hold no project fact (`CLAUDE.md`, "A plugin-shipped agent or skill must be SELF-CONTAINED"). The server-side layer is not this spec's. |
| F18 | **A declaring repository names its canonical repository in the declaration, and the tool refuses a declaring repository whose `origin` names another repository.** The declaration carries `canonical = "<owner>/<repo>"` beside `landing = "fork"`. The tool compares it with `origin`'s normalised `owner/repo`, offline, before any push. This closes the swapped-roles residual (S-TOPO-27) for the repositories that declare. The grammar goes from exactly one key to exactly these two. The value's grammar, the comparison, the identifier and the order against `remote-fork-required` are this spec's locks (R53). | `#3598` activity 9086 (Puck's record of Peter's AskUserQuestion answer, 2026-10-28; relayed), verbatim: *"Peter 2026-10-28, AskUserQuestion: 'Add the canonical key (Recommended)'. The declaration carries canonical = "<owner>/<repo>", and the tool refuses CASE 2-fork (and any declaring shape) when origin's normalised owner/repo differs. That closes the swapped-roles residual (S-TOPO-27) offline. The grammar goes from exactly one key to exactly these keys."* The option not chosen was to leave the swap to R52's `gh api` check (`V-Simplicity` against `V-Security`; Warden's spec-stage read, *Needs Peter*). |
| F19 | **The spec-stage security read's three Medium findings and six Lows are folded, each as this spec states it.** M1: R50's claim that the URL classified is the URL git contacts is wider than its check, because git reads config sources libgit2 does not. The class is named, the procedures check git's own resolved URL, and the tool refuses an environment that carries such a source. M2: the declaration is read in every shape, and both CASE 2 refusals print what was found. M3: the skill routes `trunk-missing` in a repository with a remote. | `#3598` activity 9083 (Puck, 2026-10-28; relayed), verbatim: *"Puck calls, trust-then-retro: fold all three Mediums: M1 fix (1)+(2)+(3), the env refusal included; M2 option (a), read R53 in every shape with a 'declaration:' line; M3 a §11 row to mirror main from origin, never create it. Fold every Low."* ⚠ A dispatcher's direction relayed as such, not a Peter ruling (`P-TrustThenRetro`, "Routine gates resolve their own findings without per-finding approval"). The findings themselves are Warden's report on the first draft of this amendment (a commit that never landed), read whole from the lead session's transcript on 2026-10-28. Its libgit2 measurements were re-read from the vendored source, and its git-CLI claims were re-measured with git 2.54.0 (Apple Git-157) in a throwaway repository. Both are cited where they are used (R11, R50, R52, R53). |
| F20 | **The round-2 spec-stage security read's three Medium findings are folded, each as this spec states it.** A: git reads a system config file compiled into its build, and libgit2 does not read it, so R50's list of what it cannot see was one source short, and §7 item 15 claimed a system rewrite always turns the suite red. B: the skill's `trunk-missing` route fetched before any URL check, and the refusal carried no `truth:` line to check against; the refusal now prints one where a remote exists. C: no criterion ordered the fork block's URL check before step (1)'s fetch. | `#3598` activity 9119 (Puck, 2026-10-28; relayed), verbatim: *"A: the 'cannot see' list omits git's compiled-in system config (Apple Git /Library/Developer/CommandLineTools/usr/share/git-core/gitconfig, Homebrew /opt/homebrew/etc/gitconfig; libgit2 reads only /etc/gitconfig, sysdir.c:282); §7 item 15's 'never a false green' is false for those paths. Fix: name it, correct §7, and add 'git config --show-origin --get-regexp insteadof\|pushurl' to R52's check. B: the trunk-missing route's 'git fetch origin' contacts the remote before any URL check (no truth: line exists at that point). Fix: print truth: on trunk-missing when a remote exists and URL-check first, or make it a hand-back; add an ordering criterion. C: the fork block's URL check is not ordered against step (1)'s 'fetch origin --prune'. Fix: an ordering criterion. […] Puck call: fold A, B (option: print truth: and URL-check first) and C into the rebase pass on fe569fd's spec."* ⚠ A dispatcher's direction relayed as such, not a Peter ruling (`P-TrustThenRetro`, as F19). The option for B not chosen was a hand-back. Measured here, 2026-10-31: libgit2's system directory on every platform but Windows is `/etc` (`libgit2/src/libgit2/sysdir.c`, `git_sysdir_guess_system_dirs`, line 282, vendored 1.9.7); git 2.54.0 (Apple Git-157, `/usr/bin/git`) lists an entry from `/Library/Developer/CommandLineTools/usr/share/git-core/gitconfig` under `--show-origin`, with `--show-scope` reporting `unknown`. Homebrew's path is Warden's, inherited and not measured: no Homebrew git is installed on the machine this was read on. |
| F21 | **The fork shape's remote names are the GitHub standard by default, `origin` the fork (the push target) and `upstream` the canonical repository (pulled from, and the trunk mirrored from), and a user may override them personally, per clone.** The names are configuration, not code, so a naming change needs no rebuild. The committed `.puck-merge.toml` keeps `landing` and `canonical` only. From this ruling on, F18's "`origin`" — in "a declaring repository whose `origin` names another repository" and "`origin`'s normalised `owner/repo`" — reads as the canonical-role remote; F18's own words are kept as written, as its source quote is. Where the override lives, its grammar and refusals, and how a swapped override is kept off the canonical repository are this spec's locks (R54, R53 (7)). | `#3598` activity 9599 (Puck's record of Peter's AskUserQuestion answer, 2026-10-31; the option text was Puck's): *"fork-workflow remote names are origin = prmanahan/<repo> (Peter's fork, push) and upstream = mnemra/<repo> (canonical, pull) - GitHub's gh repo fork default. SUPERSEDES his 2026-09-15 choice (origin = mnemra, fork = prmanahan)"*. Activity 9601, Peter verbatim: *"its easier to have a standard if you want people to use it, the fact we need to rebuild is a problem, repo names should be config"*; Puck's reading there, labelled inference, is that "repo names" means the remote role names. Activity 9604, Peter verbatim: *"ie we standarize on githubs but if i want to change it for me in a repo to be different i can"*, recorded as *"a user may override them personally, per clone (local, not committed). Committed .puck-merge.toml keeps landing and canonical."* The 2026-09-15 choice is activity 5315, Puck's note of Peter's convention, not Peter's words. |
| F22 | **A fix to a delivery nobody has approved yet is folded into it, and the fork's work branch is force-pushed with `--force-with-lease`; a fix to an approved delivery stays its own task-numbered commit. `main` and the canonical repository are never force-pushed. Whether a delivery is approved is a judgement input, not computed.** The one permitted push form, the lease's source and bound, and the re-checks before it are this spec's locks (R52). **Superseded in part by F23 (2026-11-03): a fix to an approved delivery no longer stays its own commit, and approval no longer decides anything in the procedure.** | `#4478` description, item (1), Peter 2026-10-31 (relayed by Puck from the research lane, AskUserQuestion on `#4471`), verbatim: *"A fix to a delivery nobody has approved yet is folded into it before landing (fixup + autosquash + force-push to the PR/fork branch, --force-with-lease). A fix to an already-approved delivery stays its own task-numbered commit (2026-10-29 ruling, #4429 a.9274) … Which commits are approved is a judgement input to the tool, like the message file."* `#4429` activity 9274 (Puck's record, 2026-10-29), Peter verbatim: *"there is a HUGE difference between forcepushing a PR and forcepushing to main. I don't care if you force push to the PR."* |
| F23 | **A pull request is one commit. A fix that arrives while it is open, from review or from CI, approved or not, is squashed into that commit before landing. Rebase-merge stays.** F22's force-push form and its "`main` and the canonical repository are never force-pushed" stand. How the procedure shows the branch holds one commit is this spec's lock (R52). Squashing a commit already pushed needs a force-push unless GitHub squashes at merge. Rebase-only is the standing rule, so R52's fold is how a fix lands until that is ruled (§9, open). | `#3598` activity 10080, Peter, 2026-11-02, verbatim: *"so i am ok with rebase merge and then squash commits for fixes on top of that."* Earlier the same day: *"i changed my mind on this after thinking about it and finding out most people don't do this. It simplifies merging to not do the commit on commit."* `#4526` description, Puck's reading, labelled as his: *"a review fix is squashed into the commit before landing, approved or not, which replaces #4169 (2026-10-22) and the approved-delivery half of #4478"*. `#4526` activity 10081, Peter, verbatim: *"ie rebase, PR is one commit, fixes are additional commits which are then squashed. vs force push to the branch. We want it simple and clean and that agents don't get confused or have to make decisions if possible."* Activity 10082, open, Peter verbatim: *"on the fix commits, i don't know which method force push a rebased version or squash merge is better. Am open for sure on that front"*, recorded there as *"rebase-only remains the standing rule until he decides"*. |


### 1.2 The option space this spec closes

Five questions were open after the review round and are locked in the requirements named:
**G2** — what makes a multi-commit branch landable as-is (R20) · **exit-code taxonomy** (R6) ·
**success-report fields and shape** (R34, R35) · **`--message-file` and the untracked
`MERGE_MESSAGE` fallback** (R22) · **the two race scenarios no black-box test can reach** (R39).
Revision 2 closes one more: **which value a guard may compare against** (F13, R5), and carries
the answer through R14, R16, R19, R34–R37. Revision 3 closes **the shape of the patch-equivalence
predicate** F14 opens — order against the ancestry test, the instrument, the counterparty set, and
what a merge commit, a whitespace-only divergence, a binary or mode-only change and an empty commit
each do to it (R36, R42) — and **how the widened guard is shown to be right** (R43). Revision 4
closes two more: **what worktree removal removes, in what order, and what a failure part-way
reports** (R37, R38, R44), and **the precondition-less delete refusal** — a compare refusal where
no worktree was ever touched (R7, R37). Revision 5 closes **what "landed" means for content that
reached `main` under other commits** — the unit (a tree entry: mode and object id at a path), the
two passing classes (*identical* at `main`'s tip; *superseded*, the same entry at the same path in
a commit `main` holds and the tip does not), the populations (committed beyond the merge base,
staged, working tree, untracked) and what ignored content does (R45) — **how a refusal reports**
(R46), **how a worktree with no branch is addressed** (R47), **where agent memory sits** (R48), and
**how the tier is shown to be right** (R49). The 2026-10-28 amendment closes three that F16 opens:
**how the classifier reads which repository a remote names** — the URL grammar, what
normalises and what refuses (R50); **which sets of remotes are accepted, and what each returns
for the skill to branch on** (R51, R12); and **what the by-hand fork procedure must say** (R52).
The same amendment closes the one question F17 opens: **how the tool knows that a repository
requires the fork shape, and what an absent, unreadable or malformed declaration does** (R53).
The third 2026-10-28 amendment closes the questions F18 and F19 open: **how the canonical
repository is written, compared and refused on, and in which order against
`remote-fork-required`** (R53); **what the refusals print to show the declaration was read**
(R12); **which environment variables the tool refuses, and how** (R11); **what the procedures
check before contacting a remote** (R52); and **how a remote name is rendered, and how a reader
splits a keyed line** (R11, R12).

### 1.3 Rejected directions (Frame level)

- **Run the merge through spawned `git` subprocesses** so hooks fire and CLI semantics hold. Rejected
  by the library ruling (F1's predecessor ruling in activity 5027 chose a library; F1 keeps a library
  and changes which). Consequence carried by F7 and R9.
- **Land by three-way merge when the trunk moved.** Rejected in v1 (F4); recorded in activity 5028
  with its tripwire — see §9, *parked* item.
- **Have `land` check out `main` in the primary checkout when it is parked elsewhere.** Rejected (F5):
  the tool would be silently rewriting the operator's working state; refusing and naming the path is
  the whole of the fix.
- **Derive the trunk** from `init.defaultBranch`, the primary's HEAD, the repo's `CLAUDE.md`, or a
  flag. Rejected (F6); reasons in `SKILL.md` `<topology>` at `3fdaff56…` lines 119–184, kept there.
- **Route worktree teardown through a session rooted in the primary checkout** instead of widening
  `delete-branch`. Rejected by Peter (F14, relayed): the control's friction was driving the bypass
  (`V-Security`, *"a control whose friction reliably drives bypass has failed as security"*).
- **Split the repository** so the lane's agents are not siblings under one fence. Rejected by Peter
  (F14, relayed); the reason is not in the task body and is not reconstructed here.
- **Shell out to `git cherry`** for the patch-equivalence test. Rejected: it reintroduces the
  rc=128-with-empty-stdout outcome that reads as *safe* — the exact trap activity 5030 recorded the
  library as having removed — and contradicts R10. The library's own patch-id is the instrument
  (R42), and `git cherry` returns only as the test-side reference in R43.
- **A new spec under `docs/specs/` that this file references**, for the content predicate.
  Rejected (revision 5): the predicate is R36's landed conjunct and its refusal is an R7
  identifier, so a second document would leave R36 and R7 unreadable without it and give R7's
  closed set two homes (`P-PreserveDecisionSpace` PD1 — a fact in two canonical locations is
  reconciled on every change); revision 3 widened the same guard in place, and `V-Consistency`
  makes that the shape unless a one-sentence reason says otherwise. Cost accepted: this file grows.
- **One worktree-keyed verb** replacing `delete-branch` for every worktree, since a hook enumerates
  worktrees rather than branches. Rejected (revision 5): `delete-branch` is built, its predicate
  and identifiers have producers and a skill, and the hook's enumeration is out of scope — the two
  verbs compose (a worktree holding a branch is `delete-branch`'s; one holding none is
  `delete-worktree`'s), and replacing a built verb is a migration no evidence has forced
  (`V-Simplicity`; `V-MigrationCost`).
- **A read-only report verb or `--dry-run`** that prints the per-entry list without attempting
  the delete. Rejected (revision 5): the refusal's stderr *is* the report (R46) and a refused
  invocation modifies nothing (R6), so a second surface would print the same lines a second way
  (`V-Simplicity`); the case that would revive it — a caller that needs the report where a delete
  must not be attempted — is self-announcing, since every teardown path runs the same predicate
  and reads the same lines (`P-Defer` DF1).
- **Which ignore sources place a file outside the predicate.** Ruled by Peter on 2026-10-19
  (`#3641`, Warden's finding 8): **only the repository's committed `.gitignore` files** — a file
  hidden only by the global excludes file (measured hiding `**/.claude/settings.local.json` and
  `.claude/agent-memory/**` on this machine) or by `<common>/info/exclude` is treated as untracked,
  classified, and named if absent (R45 (b)). His reason: an ignore source outside repository
  policy would delete unchecked. Rejected there, with their costs: **every ignore source as
  ignored** — this revision's first draft, on `P-Worktrees`' tracking clause (*"teardown deletes
  an ignored file silently, so tracking is the only thing that survives it"*) and on R38's
  removal-in-full; it loses because the clause describes what plain `git worktree remove` does,
  not what a repository ruled should be deletable, and a machine-wide ignore is nobody's policy
  for this repository. **Every ignored file that is not build output** — the lead's framing of the
  83 "dirty or carrying other ignored files" trees; it loses because it needs a maintained
  build-output list, and an unlisted ignored artifact would then refuse every tree. What a
  committed `.gitignore` ignores is still removed in full (R38) and named on success (R46's
  `ignored-removed:`); agent memory ignored by any source stays `#3614` R21's (R48, with the
  author's reading of the ruling raised in §9).
- **"Superseded" as a diff-containment or line-level relation** (every `+` line of the branch's
  change present in `main`'s copy of the file). Rejected (revision 5): a heuristic a moved or
  duplicated line defeats, so a match proves nothing about identity (`P-CheckCoversTheClaim`
  CC1(e)); the only relation this spec claims is entry identity at the same path, at `main`'s tip
  or in a commit `main` holds beyond the tip (R45).

**Rejected for topology (2026-10-28, `#3598`, `#3410`):**

- **Count remotes**, refusing two or more as `multiple-remotes`. Replaced by F16. The reason the
  count existed survives in R51: `owner/repo` is passed as `-R` to every `gh` call, so which remote
  is truth is named deliberately, never by default (`#3410` body).
- **`#3410`'s suggested method** — keep the stop for remotes naming different repositories and
  allow only several transports to one repository. Rejected by F16: the fork shape is two
  repositories, and that method would keep refusing it (`#3598` body records the conflict). Its
  other half, several transports to one repository, is rejected by the next entry.
- **The same-repository collapse** — several remotes naming one `owner/repo` over different
  transports, one of them `origin`, accepted as CASE 2 with `origin` as truth and push and every
  other remote reported as an `alias:` line. Ruled in 5402 and struck by Peter on 2026-10-28
  (`#3598` activity 9056, F16). Its only consumer was one repository's two-remote shape, which has been
  gone since 2026-10-28 (`#3409`): every GitHub clone read that day has exactly one remote (§1.4). With no consumer, the collapse is a
  rule, an output line and three scenario rows that nothing exercises (`V-Simplicity`, "every
  mechanism added is a mechanism every future reader, every future tool, and every future
  migration has to account for"). Such a set now refuses
  `remote-shape-unrecognised` and the refusal names every remote, so the need cannot come back
  unannounced (`P-Defer` DF1, self-announcing). With it goes the choice of a truth remote among
  several (R51).
- **Build the tool's GitHub half** — push, PR creation, the merge-method and ruleset checks, the
  merge, the mirror assertion. Offered to Peter and not chosen (F16). CASE 2 in either shape stays
  refused by the tool and landed by hand (§8).
- **Change the classifier only**, leaving the skill without a fork procedure. Offered and not
  chosen (F16).

**Rejected for how the tool knows a repository requires the fork shape (2026-10-28, `#3598`,
F17).** The lock is R53: a declaration committed in the repository and read from `main`'s tip.

- **A git config key** (for example `puck.landing = fork`, at any level). A clone's config is not
  part of the repository. A fresh clone has no such key, so the requirement disappears on every
  new clone, and the absence reads exactly like "not required". That is a convention each clone's
  operator must recall, which `P-GuaranteeByMechanism` rules out: *"never with a convention a
  future reader must recall"*. Any local actor can unset the key, and no gate sees it happen. At the
  global level, one setting would govern every repository on the machine. That is the reach §9
  names as the cost of R50 reading a global `insteadOf`. The option would also widen R51, which
  reads no config key beyond R11's and R50's.
- **A rule keyed on the classified shape.** One `origin` remote in a repository that requires
  forks is the same shape as one `origin` remote in a repository that does not. Offline, the tool
  could tell the two apart only by the owner in the URL, and that means holding an owner name
  such as `mnemra`. A plugin-shipped component may not hold one (F17). The network variant asks
  GitHub about the owner. That would give classification network authority, plus a credential
  for a private repository, and R11 rules that out ("SHALL NOT contact the network"; `P-LeastAuthority`, the minimum authority
  the role requires). A shape rule with no owner key refuses every single-remote repository. That
  takes Peter's direction, given for particular repositories, and applies it to every repository the plugin installs into.
- **Fork shape required by default, with a declaration to opt out.** This changes every
  repository that does not declare, and widens F17 in the same way the shape rule does.
  `V-Security`'s "default-on, never opt-in" is about security hygiene. The fork workflow is a
  landing policy, and its security boundary is a server-side branch rule, not this tool
  (`P-SecurityLayered`).

**Rejected for the canonical key and the declaration read (2026-10-28, `#3598`, F18, F19).** The
locks are R53 and R12.

- **A declaration of exactly one key, `landing`** — this amendment's own earlier lock. Replaced by
  F18. With one key, the tool cannot tell a fork checkout whose `origin` and `fork` are swapped
  from a correct one, and R52's by-hand `gh api` check was the only layer that could.
- **Leave the swap to R52's identity check alone.** This was the option Peter did not choose
  (F18). It keeps the grammar smaller (`V-Simplicity`), at the cost of leaving the swap to a by-hand
  check.
- **Skip the declaration read in CASE 2-fork**, where it decided nothing before F18 — this
  amendment's own earlier lock (`V-Simplicity`). Rejected (F19, M2): a file committed under a
  near name (`puck-merge.toml`, `.PUCK-MERGE.TOML`, `.puck_merge.toml`) reads as no declaration.
  In the fork shape nothing would show that, and in the single-remote shape the refusal would
  route to the procedure that pushes to `origin`. That is a silent failure, which
  `P-GuaranteeByMechanism` says to structuralise on first sighting. Reading in every shape and
  printing `declaration: fork` or `declaration: none` makes the first fork landing in a
  declaring repository prove the read (`V-Observability`, "detect an expected signal that goes
  missing").
- **Refuse a root-tree entry whose ASCII-lowercased name equals `.puck-merge.toml` while its
  bytes differ** (Warden's option (b) for M2). It closes case variants only, not
  `puck-merge.toml` or `.puck_merge.toml`. A list of near misses is a deny-list
  (`control-integrity` CI2), and the next round would find the next spelling.

### 1.4 Open on the page

- Whether `puck merge` is puck-specific or belongs elsewhere is **undecided** (activity 5024). This
  spec does not narrow it; F12 is what keeps the move cheap.
- Whether a conventional-commit **type** should be validated mechanically is unruled. This spec cuts
  it (§8); it is a candidate ruling, not a deferral.
- Whether `delete-branch` should honour `git worktree lock` — refuse a locked worktree, as
  `git worktree remove` does — is unruled. It is a gate of the same class as R36's, evaluated before
  any destructive step, and it would need an R7 identifier. Raised in the revision-4 report with a
  recommendation; not narrowed here, and the tool today does not read the lock.
  **Build finding (`#4057`):** the tool does meet the lock, but only through libgit2, which refuses a
  readable lock and fails OPEN on an unreadable one (a negative `is_prunable` return is read as
  prunable). `merge_core::worktree::prune` now re-reads `<registration>/locked` immediately before the
  prune: absent passes; present refuses as `operational-failure` (exit 3, as before) with an unlock
  handle; unreadable refuses as the new exit-3 identifier `worktree-lock-unreadable`, with a
  `Recover with:` handle. Whether a present lock earns an identifier of its own stayed unruled until `#4346` (R37): it does, `worktree-locked`, exit 3.

  **Build findings (`#4057`, Warden's review) — three rules, each measured:**
  1. **The lock is classified by `lstat`, then `stat`, then `read`.** `lstat` NotFound is the only
     pass. A dangling symlink is not NotFound (a bare `read` said it was, and the tree was removed
     where git refuses); anything that is not a regular file after following links (a directory, a
     FIFO — `read` on which blocks forever) is `worktree-lock-unreadable`, without being read. The
     recovery text leads with restoring read permission (which shows the lock's reason) and keeps
     `rm -r` for a lock that is a directory or a symlink. Residual, named: the guard and the prune
     are two steps; a lock created between them is seen only by libgit2's own check.
  2. **Registrations are found under `repo.commondir()`, never `repo.path()`.** A repository opened
     from a linked worktree has `path()` inside `worktrees/<it>`, so the lock lookup found nothing
     and the guard passed.
  3. **Worktree enumeration is `<commondir>/worktrees/*`, cross-checked against libgit2's list, and
     stat is three-state.** libgit2's list silently drops a registration it cannot validate
     (measured: registration directory at mode 600); an entry on disk that libgit2 did not return
     is the new exit-3 identifier `worktree-registration-unlisted`, nothing changed.
     `Path::exists` read an EACCES as "removed by hand" (measured: the tree's parent at mode 600);
     a stat that is neither found nor `NotFound` is `operational-failure`. Both were silent
     fail-opens on the old binary too (exit 0, `worktree: none`, branch deleted under a locked,
     checked-out tree). `merge_core::worktree::registered_names` is the one enumeration; `puck home`
     uses it for its holder checks, its name-taken check and its stale report.

  **Build findings (`#4057`, Warden round 2):**
  4. **`worktree-registration-unlisted` carries a way out.** A crashed `git worktree add` leaves a
     registration holding only `locked` = `initializing`; git's own CLI lists it, libgit2 does not,
     and `git worktree prune` does nothing for a locked entry. The refusal stays (fail closed), and
     its text says "libgit2", names which of `commondir`, `gitdir`, `HEAD` is missing, gives
     `git worktree unlock <path>` then `git worktree prune` for a locked entry, and warns that prune
     treats a registration it cannot traverse as stale (seen trying to delete a live worktree's
     registration at mode 600).
  5. **`worktree-lock-unreadable` recovery follows the failure.** "Restore read permission" leads
     only for a `PermissionDenied`; a dangling symlink, FIFO or directory gets the `rm -r` clause,
     which names all three and carries "once you have confirmed the lock is stale".
  6. **A stat that cannot answer after the prune is exit 4, not 3.** The registration is already
     gone, so "cannot tell" is reported as the directory `not completed` (`worktree-remove-failed`
     with R44's lines), never as exit 3 "nothing modified". When the tree survived, a ref-delete
     failure's message does not claim a removal and prints no `worktree add` re-attach (it would
     fail on the standing directory).

  **Amended (`#4311`, activity 8575):** neither verb calls libgit2's prune any more. Steps (1)
  and (2) are tool code, run directory first (R37, R38). So the guard of item 1 is the only lock
  check, and item 1's residual is now this: a readable lock taken after the guard has read the lock
  is not refused at the last moment. Item 6's "after the prune" and its standing-directory case
  describe the prune's outcome, which no longer occurs (R44). Beside the guard, both verbs now
  re-read the target's identity (R37).

  **Amended (`#4346`):** item 1's classification by `lstat`, then `stat`, then `read` is
  superseded. `stat` and `read` each look the path up again by name, so an entry swapped in after
  the check is read unchecked. The lock is now read once, by handle, through
  `merge_core::worktree::read_lock_entry` (R37). The superseded text is kept in R37's Anchors.
- **When teardown fires is not this spec's, and it is not reconciled.** `#3382` (Peter,
  2026-08-20) pins a worktree's lifetime to its brain task — many landings, one teardown, when the
  task goes done or cancelled; open canon item `#4038` proposes that a task worktree's lifetime is
  one session, with `#4037` making a declared home worktree the exception. The predicate here
  answers only "may this tree go now without losing content"; every path that asks it decides WHEN
  under one of those rulings, and revision 5 does not pick between them.
- **Both delete verbs refuse a declared home worktree — RULED, pending its anchor.** Peter,
  2026-10-19 (`#3641`, the revision-5 report's E1): *"Yes, both delete commands refuse a home
  (Recommended)"* — `delete-branch` and `delete-worktree` refuse a worktree whose canonical path is
  a member of `.home-worktrees.toml` (`docs/specs/2026-10-16-puck-home.md` R1), under a new exit-1
  identifier `worktree-is-home`, evaluated with the worktree-state guards (R47, R36) before any
  destructive step. It lands as an amendment to this spec **once canon `#4037` is approved**,
  because the lock needs that anchor (a declared home as a named exception to `P-Worktrees`'
  lifetime clause); until then the identifier is not in R7 and the tool reads no home list. ⚠ The
  pending anchor is not harmless: until the refusal lands, nothing in either verb stops a home
  worktree being torn down, so **the teardown hook (`#4090`) must not ship before the home refusal
  lands, or must carry the keep-rule itself** — recorded on `#4090` by Puck (2026-10-19) as a
  constraint on that task, and pointed at here so this spec does not read as if the gap were
  closed.
  Rejected, with reasons: **leave it to the hook** — a primary-session operator running either verb
  by hand on a home gets no refusal, so the guard is prose at the one call site that bypasses the
  hook; **`delete-worktree` only** — asymmetric, since a home holding a branch would still fall to
  `delete-branch`. The other keep-rules `#4090` names for another repository — never a locked
  tree, never a live agent's — are the lock guard (both verbs, exit 3) and the hook's respectively.
- **`#3614` R21's predicate** (byte-identity against the primary store) was found by Warden to
  contradict that spec's own merged `MEMORY.md` (activity 5422, finding 5) and is unresolved there.
  R48 depends on R21 as specified; if R21's shape changes, R48's citation follows it and nothing
  here re-specifies the memory guard. **Closed in revision 6:** revision 7 of the carry spec makes
  R21 check a `MEMORY.md` by line containment and every other file byte for byte, after a carry
  this spec's verbs now run (R48), so no file under the ignored store goes unchecked.
- **Whether the same-repository collapse (R51 (b), several remotes) is still wanted — raised, not
  narrowed.** Its one known consumer was one repository's two-remote shape
  (`#3409`, ruled 2026-08-21). That shape was superseded on 2026-10-28 (`#3409` activity 8950).
  Measured 2026-10-28 with `git -C <clone> config --local --get-regexp
  '^(remote|url|branch\.main)\.'` over that repository and four clones: every clone has exactly one
  remote, `origin`, and none has a `pushurl` or a `url.*` rewrite. The positive control was the same pattern read with
  `git config --file` over a saved two-remote config, which returns both remotes. F16 names the
  collapse, so R51 keeps it, at a cost of one rule and three scenario rows. Recommendation: keep it,
  because dropping it would narrow a ruling by reading. Peter may strike it under `V-Simplicity`.
  **Closed 2026-10-28:** Peter struck it (`#3598` activity 9056, relayed, paraphrased: drop the
  same-repository collapse rule (R51), which only one old two-remote shape used). R51 (b) is
  now exactly one remote, R12 has no `alias:` line, S-TOPO-20 and S-TOPO-21 refuse, and the
  collapse is a rejected direction in §1.3.
- **Whether the fork workflow is live — raised, not narrowed.** The same measurement found no
  `fork` remote and no `remote.pushDefault` in any of the four clones. The pre-wiring backup
  of one clone's config, taken 2026-10-28 at 08:34, holds `origin` only. So the remotes that
  `#3598`'s body records as configured on 2026-09-17 had been removed before that. This spec locks
  the fork shape because F16 rules it. Recommendation: confirm with Peter that the workflow stands
  before the build is dispatched, since every fork fixture would otherwise test a shape no clone
  has.
  **Closed 2026-10-28:** Peter confirmed the fork workflow although no clone has a `fork` remote
  today (`#3598` activity 9056, relayed: *"'Yes, build it'. The fork workflow stands even though no
  live clone has a fork remote"*). The wiring that gives the clones one is filed as `#4394`
  (Puck, 2026-10-28): a `fork` remote naming `prmanahan/<repo>` beside each clone's
  `origin`. `#3598`'s activity does not name that task; it
  was found by a task search on 2026-10-28. So the fork fixtures (S-TOPO-23 … S-TOPO-27, S-TOPO-30,
  S-TOPO-34, S-TOPO-43 … S-TOPO-45, S-TOPO-48) test a shape that will exist once `#4394` lands, not one any clone has now. The R53
  declaration's filename is new in this amendment. A search of this repository on 2026-10-28 found
  no file of that name, and the four clones were not searched, so no repository is known to
  carry it. The declaring fixtures (S-TOPO-31 … S-TOPO-48) are in the same position.
  **Restated 2026-10-31 (F21):** the wiring `#4394` was filed to do predates Peter's reversal of
  the names. Under the default roles it gives each clone `origin` = `prmanahan/<repo>` and
  `upstream` = `mnemra/<repo>`, not a `fork` remote beside a canonical `origin`. `#4394`'s own text
  was not re-read here; that it needs the same correction is an inference, raised to the
  dispatcher rather than filed from this spec.

## 2. Purpose

`puck merge` mechanises `SKILL.md`'s CASE 1 procedure — the guards that fail silently when a human
runs them by hand — and refuses CASE 2. It exists because the skill's value is a list of silent
failures (`git cherry` rc=128 reading as safe, `tail` swallowing a gate's status, `reset --soft` to a
moving ref reverting a concurrent landing), and prose enforcement does not catch failures that look
correct. As a program those guards cannot be skipped.

The acceptance suite and the reimplementation both derive from this document. Every requirement is
binary-observable through a command, its exit code, and git state read afterwards with plain `git`.

## 3. Threat model

`P-SecurityLayered` requires a threat model on a spec crossing a trust boundary. This tool takes
operator-supplied names and paths and performs irreversible operations on refs, a working tree and a
directory tree; that is the boundary.

| Asset | Threat | Control |
|---|---|---|
| `refs/heads/main` | A supplied name resolves to the wrong object: a tag shadowing a branch (measured, activity 5029 F1); or, on a case-insensitive filesystem, `MAIN` resolving through the loose-ref file to `main`, so a guard comparing the operator's string passes while the write lands on the trunk (measured end-to-end, 5035 C1: `delete-branch --branch MAIN` exit 0, trunk ref and reflog gone). | R5: resolution selects from the repository's own reference enumeration by byte equality, and the identity every guard and report keys on carries the enumeration's name, never the operator's string (F13). R14, R16 and R36 compare that name. |
| `refs/heads/main` | The trunk moves backwards or sideways because the landing primitive trusts its caller. | R27: the landing write itself verifies ancestry; CAS on the recorded value. |
| `refs/heads/<branch>`, its reflog, its worktree | Deleted on a predicate satisfied by a caller-supplied base (measured, 5029 F2). Deleted at a value other than the one the predicate proved landed — a commit interposed between predicate and delete destroyed with no reflog on either limb, and the printed `recover:` naming the stale tip (measured, 5035 C2). | R3: no `--base`; R36: predicate keyed on `main` only, all conjuncts before any destructive step; R37: the delete is conditional on the ref still holding the identity R36 captured, and a mismatch is exit 4 naming both values with the branch untouched. |
| `refs/heads/<branch>` — content `main` does not hold | The patch-equivalence fallback (F14) greenlights deleting a commit whose content is not on `main`: a whitespace-only divergence, which `git patch-id` ignores by construction and which changes behaviour in Python, YAML and Make — this plugin's own hooks are Python; a merge commit in the range carrying content no single-parent patch-id sees; two different binary edits to one path, or a mode-only change, conflated by the instrument; an empty diff, whose patch-id equals every other empty diff's; a counterparty set widened past the merge base or a branch-side set truncated. | R36: exact ancestry first, the fallback only after it answered no. R42: full range, no cap; a merge in range refuses `branch-range-has-merge`; an empty diff never matches; a patch-id match is confirmed per pair on the changed lines byte for byte, file modes, and binary blob ids before it counts. R43: the classification is checked against `git cherry` on ordinary fixtures with a positive control, and every deliberate divergence is a test. **Two residuals, named.** What R42 proves is that a *matching* change — same changed bytes, same shape within its hunk — is among `main`'s patches; it never proves that `main`'s tip carries it, nor that the match sits at the same place in the file. (1) *Landed then reverted:* a branch commit whose patch was landed on `main` and later reverted there still matches; the content stays reachable in `main`'s history. (2) *Same insertion into a repeated stanza* — **measured 2026-09-28** (Forge, test `m_a_same_insertion_into_a_repeated_stanza_is_a_named_residual`, relayed): a file with two stanzas carrying identical ≥3-line context around an insertion point, more than six lines apart; the branch inserts X into stanza 1, `main` inserts X into stanza 2 — `git2` patch-ids equal, `git patch-id --stable` equal, `git cherry` marks `-`, the pair confirms, class `landed`. Stage 3 drops hunk line numbers on purpose so a rebase still matches, which means absolute location is never pinned, and a branch can be deleted whose change never existed on `main`; after `gc.pruneExpire` that change exists nowhere. Both are residuals `git cherry` itself carries, and `git cherry` is the instrument the measurement behind F14 used; whether (2) warrants the backup ref is **open for Peter** (R30, §9). |
| The linked worktree's working directory | Its registration removed before the directory itself, so a failure removing the directory leaves content git can no longer name: measured in the first real use (`#3520`, 2026-09-07 — `.git/worktrees/<name>` gone, the tree present, `git worktree remove` answering `is not a working tree`), and measured again with plain `git` on 2026-09-08 (2.50.1) and 2026-10-05 (2.54.0), which removes the registration on the same failure. A recursive removal that follows a symlink out of the directory. | R37: the directory is removed before the registration and each step is read back; R44: a failure names every destructive step's state, not only the step that failed; R38: no symlink below `<wt>` is followed. |
| Primary working tree and index | Rewritten to the trunk's tree while HEAD points elsewhere, handing the operator a fabricated staged changeset (measured, 5029 F3). A file the delivery deletes surviving on disk, invisible to a self-check that excluded untracked entries (measured, 5035 H1). | R15: refuse unless HEAD is `refs/heads/main` and the tree is clean; R29: post-sync self-check ranging over untracked entries, the same instrument R15 used. |
| The build (supply chain) | `vendored-libgit2` compiles libgit2 2.0.0 from C source inside `libgit2-sys 0.19.0+2.0.0` (`Cargo.lock`), so libgit2's CVE exposure is this repository's patch responsibility, and a C library of that size is a materially larger native attack surface than the pure-Rust `gix` it replaced (5035, supply chain). The vendoring choice itself is right — the reason is recorded beside the feature in the workspace `Cargo.toml`. | `cargo deny check` in `ci-rust` fires on a RUSTSEC advisory against `libgit2-sys`; the SBOM `just stage-plugin` generates lists the crate at its Cargo version, whose build metadata is the vendored libgit2 version (`0.19.0+2.0.0`) — an inference from how the crate is versioned, not a measurement: the staged SBOM in this tree predates the switch (lists `gix 0.87.1`, generated 2026-09-06), so check the first post-switch SBOM for that component. **Residual, parked:** a libgit2 advisory that reaches no RUSTSEC entry is unwatched — nothing in the tree detects it, and Dependabot's weekly version updates (`.github/dependabot.yml`) do not propose `libgit2-sys` on its own, since no manifest here names it, so under `P-Defer` DF1 it is *parked*, not deferred: nothing fires it, and it is looked at when someone runs `cargo update -p libgit2-sys` by hand and reads libgit2's releases page. |
| Any file under the working directory | A path derived from a tree diff escapes the working directory. | R41. |
| Operator's shell | `--verify-cmd` is arbitrary shell. | By design: it runs with the operator's own authority, in the repository, only after the operator asked for it. Not a vulnerability; named so nobody adds a sandbox for it. |
| Repository hooks | The tool executes repository-supplied code. | R9: no hooks are executed. The cost (the planned local hook is bypassed) is carried by F7/R24 and made visible by R9's warning. |
| `refs/heads/<branch>` or a detached tip — content `main` does not hold | The content tier (F15, R45) greenlights a delete on a per-entry match that is not this worktree's change: the same bytes at the same mode and path reached `main` from another source (provenance is never claimed); an entry `main` held at that path and later removed or replaced still matches (*superseded* — the landed-then-removed residual; for a *matched* entry the bytes stay reachable from `main`'s history, but a blob that exists only in an intermediate commit of the branch is never checked and goes with the pruned commit objects, so `recover:` holds only until `gc` on this path as on the patch-equivalence one); a file the branch reverted to a version `main` held before the base would match if the search ranged over all of `main`; a file the branch renamed; an entry whose mode alone differs; a staged entry differing from both HEAD and the working file; an unmerged entry. | R45: the unit is the tree entry — mode and object id — never content alone; *identical* is `main`'s tip, *superseded* ranges over `<T>..main` only, so a version `main` held before the base never matches; a rename is a deletion plus an addition with no detection; HEAD, index and working tree are each a population; an unmerged entry is an inability to evaluate, exit 3. R46 names every entry not on `main` by state, class and path. R49 checks the classification against plain `git` with a positive control and seeds the range bound out. |
| The linked worktree's uncommitted entries | A dirty tree may now be removed when every uncommitted entry is on `main` (R45), so an entry written after the hash and before R37 step (1) is destroyed. An entry that **drops out of the population** is never classified and is deleted: a shape the table does not name (intent-to-add, a gitlink, a nested repository), an entry the library cannot read, a directory it cannot open (skipped as if absent — measured), an index entry marked `assume-unchanged` or `skip-worktree` (reported unmodified — measured), a file hidden by an ignore source outside repository policy. A clean filter run at hashing time could make an entry read *identical* while its on-disk bytes differ. An entry ignored by a committed `.gitignore` is destroyed unchecked. | R37's named window, restated for the wider permit: the hash is taken once, before any destructive step; a write in the window is lost, named and accepted on R37's reasoning. R45 (b): the population table is closed and an unnamed shape is exit 3; unreadable entries are included and refuse; the tool's own walk of `<wt>` refuses an unopenable directory; the `h`/`S` index bits refuse; only a committed `.gitignore` places an entry outside the population (Peter's ruling, §1.3); entries are hashed from on-disk bytes with no filter and no driver run. R49 stage 1 derives the population from git independently and fails on a dropped entry. Committed-ignored content: `P-Worktrees` and R38 — removed in full, by design; R46's `ignored-removed:` names it on success; agent memory is R48 and `#3614` R21. |
| The worktree's own state and refs | R37 step (2) destroys per-worktree state: the worktree's HEAD reflog, `refs/worktree/*`, `refs/bisect/*`, and an in-progress rebase, merge, cherry-pick, revert or bisect — a commit reachable only from those is outside R45's range, which checks the tip's net tree; a mid-rebase worktree has a detached HEAD, so `delete-branch` would not find it and `delete-worktree` would take it; two registrations recording one path; another registration nested under this worktree inside an ignored directory, removed with it. | R47's worktree-state guards, evaluated by both verbs: an operation in progress or a per-worktree ref is exit 3, a rebase's `head-name` attributes the worktree to its branch (R19 extended, R36), duplicate registrations are exit 3, a nested registration is exit 1 `worktree-contains-worktree`. Residual, named: the HEAD reflog of the worktree itself is always lost, and a commit reachable only from it was never a branch's content; `recover:` names the tip only. |
| A worktree the operator named by path (`delete-worktree`) | The path resolves to a registration other than the one meant (a symlink, `..`, a prefix of another worktree's path); the primary checkout named as a worktree; a worktree whose HEAD is a branch removed without that branch's predicate; a detached tip reachable from no ref, pruned after the directory goes. | R47: the operator's path is canonicalised and matched byte for byte against the canonicalised recorded path of each registration from the one enumeration (`merge_core::worktree::registered_names`); the identity every guard keys on is the registration's and the string is used once; the primary has no registration and is `worktree-not-found`; a symbolic HEAD is `worktree-has-branch` with nothing modified; the tip is printed and `recover:` recreates the detached tree while the objects survive (R30's bound). |
| The truth repository and the local mirror (CASE 2, by hand) | **The wrong case succeeds.** A fork checkout classified as a single repository, so the by-hand procedure pushes to the canonical repository, or the mirror follows the fork. The canonical and fork roles carried under other names than the ones the tool assigns roles by: a clone laid out under one convention and classified under another, or a role override (R54) that swaps the roles. The override is local config, written by the same agents the tool constrains. A remote configuration that git reads differently from the classifier, so the classifier names one repository while git contacts another: a second `url` value, a `pushurl`, or a `url.<base>.insteadOf` / `pushInsteadOf` rewrite. libgit2's remote lookup applies both rewrites (`libgit2/src/libgit2/remote.c`, `git_remote_lookup`, lines 509–510 of the vendored 2.0.0). A config source git reads and libgit2 does not, so that the remote the classifier saw is not the one git pushes to (Warden, 9083 M1). | R50 inspects every `url` and `pushurl` value of every remote and every rewrite key, at every level libgit2 reads. It refuses a second `url`, any `pushurl`, and any rewrite that applies, so the URL classified is the URL git contacts **over the config sources libgit2 reads**. R11 refuses `git-env-unsupported` before any remote is read when the tool's environment carries one of the seven variables that make git read config, or a repository, that libgit2 at `NO_SEARCH` does not. R52 has both procedures check, with git itself, that `ls-remote --get-url` and `remote get-url --push --all` resolve each remote to the `owner/repo` the refusal named, before any command contacts a remote. R51 accepts a closed set and refuses everything else. Its fork shape needs the two role names exactly (R54: `origin` the fork and `upstream` the canonical repository by default, the `gh repo fork --remote` layout; a per-clone override otherwise), and any other pair refuses offline. R54 refuses an override at the wrong level, with an unknown key, several values, a name outside its class, one name for both roles, or a name no remote has, so no override is ever ignored into the defaults. R12 gives the fork its own identifier, so a reader keyed on the first line cannot take it for CASE 2. In a repository that declares (F18), R53 refuses a canonical-role remote that is not the declaration's canonical repository, offline: the swapped roles of S-TOPO-27 refuse there as S-TOPO-43, and a swapping override as S-TOPO-58. Because R51 (c) gives the fork-role remote a different owner, the push target can then never be the canonical repository, whatever the override says (R53, the swap argument). **Residuals, named.** (1) In a repository that does not declare, the classifier is offline (F16) and cannot see GitHub's fork/parent relation. If the two role remotes name each other's repositories, by their URLs or by a swapping override, the shape classifies as a fork with the roles swapped (S-TOPO-27, S-TOPO-58). The only layer that catches it is R52's `gh api` identity check, which is by-hand prose by Peter's ruling (F16: the tool's GitHub half was not chosen). R52's criteria check that the check is written down. Nothing checks that it is run. (2) A `hasconfig:` conditional include is skipped by libgit2 without an error (`config_file.c`, lines 715–719 and the loop from 744), so a rewrite or `pushurl` in the included file is never seen by the tool and has no tool-side check. R52's URL check, run with git, is the only layer that sees it, and it is prose. S-TOPO-55 pins the tool's blindness, so the test turns red if a libgit2 upgrade starts honouring the condition. The same holds for a rewrite or `pushurl` in the system config file git compiles into its build, such as Apple's `/Library/Developer/CommandLineTools/usr/share/git-core/gitconfig`: libgit2 reads `/etc/gitconfig` at the system level and never opens it (R50, F20). R52's URL check sees it, because git applies it, and the check's third command names the file. No test pins this half, because the path belongs to the machine's git build, not to a fixture. (3) **Out of scope:** redirection below git config. The tool also never reads the legacy remote files `.git/remotes` and `.git/branches`, nor the config forms `core.sshCommand`, `http.proxy` and `remote.<name>.proxy`; git applies each, and none changes a URL the tool classified. A `Host` entry in `~/.ssh/config` (`HostName`, `ProxyCommand`) or an `ssh` substituted through `GIT_SSH_COMMAND` or `GIT_SSH` sends both SSH forms to another machine without changing any URL. It belongs to the operator's machine, and nothing here reads it. (4) The classification is a snapshot: a config change after the refusal is not seen by the tool. In R52's fork block, the contacted remote's two resolutions are read again immediately before every command that contacts a remote, with the contact's own `-C`, in a fenced block that ends with them, one fixed sentence before the contact's block, so a change made during the squash, the pull request's review, the fix's commit, the rebase or their hooks is seen and STOPs. What remains is the interval between that re-read and the contact it precedes, in which a change is not seen, and the comparison itself: it is the operator's reading, so a run that sends both blocks as one call still contacts before it compares, and no text check sees how calls are batched. |
| A repository whose policy is the fork shape (F17) | **The wrong case succeeds.** A declaring repository with one remote is refused as `remote-case-unbuilt`, which sends the reader to `<case-2-procedure>`. That procedure pushes the work branch to the canonical repository and opens a pull request from it. A declaring repository with no remote lands locally, so its trunk takes a commit that never went through a fork. The declaration is switched off without a commit: an uncommitted delete in the primary checkout, or a branch that deletes the file and is then landed. A declaration that cannot be read, or does not parse, is read as absent. A declaration committed under a near name (`puck-merge.toml`) is read as absent, and nothing shows it. A fork checkout whose canonical-role remote is not the canonical repository is landed against the wrong repository. | R53 reads the declaration from the tree of `main`'s tip only, so the working tree, the index and the branch under the check do not change the answer. It reads it in every shape. In a declaring repository it refuses CASE 1 and CASE 2 as `remote-fork-required`, and any shape whose canonical-role remote (R54) is not the declaration's `canonical` repository as `remote-not-canonical`. R52 has the skill route both identifiers to a STOP, never to a procedure. A missing `main` is `trunk-missing`, an unreadable declaration is exit 3, and a malformed one, a stored mode other than `100644` or `100755` included, is `merge-declaration-invalid`. None of them is `remote-case-unbuilt`. Both CASE 2 refusals end with `declaration: fork` or `declaration: none` (R12), so a declaration the tool did not find is visible on the refusal the procedure starts from, and R52's report quotes the line. **Residual, named:** a near-named file still reads as no declaration. The `declaration: none` line shows it, and nothing refuses it. This tool is the local layer (`P-SecurityLayered`). The structural layer is the server-side branch-creation ruleset, which this spec does not specify. |
| A credential in a remote URL | A token in the URL's userinfo (`user:token@`, or a token as the username) or in its query, printed by a topology refusal into stderr and from there into session transcripts. Today's parser prints the raw URL on a parse failure and prints the userinfo as part of the "host" (`libs/merge-core/topology.rs`, `parse_remote_url` and `classify_single_remote`). | R50 (c): any `@` other than the `git@` of the two SSH forms is `remote-url-userinfo`. Only R50 (a) and (b), which read no URL bytes into a message, are checked before it. R50's output rule means no topology message prints a configured URL or any byte of one, apart from a host that matched R50 (e)'s character class and the normalised `owner/repo`. So a credential in the userinfo or the query cannot reach stderr. The residual is a token placed as the owner or repo path segment. That segment matches the grammar and is printed. |

## 4. Requirements

Form: each requirement is normative; its acceptance criteria are the nested checkboxes and each is a
yes/no observation. *Anchors* sit once, on the requirement, never on a criterion. `<repo>` is the
absolute path of the primary checkout's working directory; `<branch>` is a short branch name;
`<wt>` is the linked worktree holding `<branch>`, where one exists; `<name>` is that worktree's
registration name and `<reg>` its registration directory, `<repo>/.git/worktrees/<name>`.

### 4.1 Command surface and invariants

- **R1.** The tool SHALL expose exactly three subcommands under `puck merge`: `land`,
  `delete-branch` and `delete-worktree`. No other verb lands a branch, deletes one, or removes a
  worktree. *Anchors: F9; F15; `P-Worktrees` — landing and teardown are separate acts with separate
  predicates; `V-Simplicity` — the detached case is one more verb over the same predicate and the
  same destructive steps, never a second predicate.
  Superseded (revision 4): "exactly two subcommands … `land` and `delete-branch`" — a worktree holding no branch could be addressed by neither, so it stood until removed by hand (`#3641`, item 3).*
  - [ ] `puck merge --help` lists `land`, `delete-branch` and `delete-worktree` and no other
    subcommand.
  - [ ] A successful `puck merge land` leaves `git -C <repo> worktree list` and
    `git -C <repo> branch --list <branch>` unchanged in membership (the branch and its worktree still
    exist).

- **R2.** `puck merge land` SHALL accept exactly these options: `--repo <path>` (required),
  `--branch <name>` (required), `--message-file <path>` (optional), `--as-is` (optional, flag),
  `--verify-cmd <string>` (optional). `--message-file` and `--as-is` SHALL be mutually exclusive.
  *Anchors: activity 5030 B1 (explicit flags, no cwd discovery); R20 for the two shape flags.*
  - [ ] `puck merge land --help` lists these five options and no others.
  - [ ] Omitting `--repo` or `--branch` exits 2 (usage error) and modifies nothing.
  - [ ] Passing both `--message-file` and `--as-is` exits 2 and modifies nothing.

- **R3.** `puck merge delete-branch` SHALL accept exactly `--repo <path>` (required) and
  `--branch <name>` (required). It SHALL NOT accept a `--base` option or any other way to name the
  trunk. *Anchors: F6; `CLAUDE.md` at `3fdaff56…`, "nothing derives the trunk and nothing may outvote
  it"; activity 5029 F2.*
  - [ ] `puck merge delete-branch --help` lists `--repo` and `--branch` and no other option.
  - [ ] `puck merge delete-branch --repo <repo> --branch feat --base x` exits 2.

- **R4.** `--repo` SHALL be required (no default to the current directory) and SHALL resolve,
  without upward search, to the working-directory root of a git repository. For both subcommands the
  repository SHALL be the **primary checkout** — not a linked worktree — or the tool refuses naming
  the primary checkout's path. *Anchors: F5; `SKILL.md` `<topology>` "never inherit the topology …
  from the posture of the repo the caller is sitting in"; `P-CheckCoversTheClaim` CC1(e) — the target
  is named, not inherited from where the caller stands.*
  - [ ] `--repo <path>` where `<path>` is not a repository root exits 2 with stderr beginning
    `not-a-repository:`; nothing is modified.
  - [ ] `--repo <wt>` where `<wt>` is a linked worktree (`git -C <wt> rev-parse --git-common-dir` ≠
    `git -C <wt> rev-parse --git-dir`) exits 1 with stderr beginning `repo-not-primary:` and
    containing the primary checkout's absolute path; nothing is modified. Holds for both subcommands.
  - [ ] A repository with `core.repositoryformatversion = 1` that sets `extensions.objectformat`
    (`sha256`, or an explicit `sha1`, which libgit2 1.9 accepted) or `extensions.refstorage`
    (reftable) exits 2 with stderr beginning `not-a-repository:`; nothing is modified. `puck`
    disables both extensions in libgit2 at startup, because nothing in it handles SHA-256 object
    ids or a reftable ref backend.

- **R5.** Every operator-supplied branch name SHALL be resolved by **selecting from the
  repository's own enumeration of `refs/heads/`** — the reference iterator, the same population
  `git for-each-ref refs/heads/` reports — by byte equality of the full ref name
  `refs/heads/<name>`. The result is a **resolved-branch identity** carrying the canonical full name
  **as the enumeration reports it** and the object id; it is constructed only by this step, and the
  operator's string is used once, as the equality key, and nowhere else — no guard compares against
  it and no report prints it (F13). The tool SHALL NOT use revspec DWIM, SHALL NOT consult tags,
  remote-tracking refs, or object-id prefixes, SHALL NOT build a filesystem path from the operator's
  string, and SHALL perform the resolution **once** per invocation, using the same identity for
  every decision and every write that follows. A name absent from the enumeration is
  `branch-not-found`, whatever a point lookup of that name would have returned. *Anchors: F13;
  activity 5029 F1 (a tag shadowing a branch landed the wrong commit and then deleted the branch,
  every step exit 0); activities 5035 C1 and 5036 G-CASE (`--branch MAIN` deleted the trunk, exit
  0, trunk ref and reflog gone — reached independently by both lenses); measured 2026-09-07 with
  plain `git` on this volume (APFS): `git rev-parse refs/heads/MAIN` returns `main`'s SHA while
  `git for-each-ref refs/heads/MAIN` returns nothing — the point lookup folds, the enumeration does
  not; `P-CheckCoversTheClaim` CC1(e) identity on a hit — a lookup that resolves carries an
  independent identity check against an attribute the key did not select on, and the enumeration is
  that attribute: the loose-ref lookup selects by a path the filesystem may fold, the enumeration
  reports the name as stored; `P-GuaranteeByMechanism` — the identity is a type with no constructor
  from a string, so the wrong comparison does not compile rather than waiting for a reviewer.
  Superseded (revision 1): "resolve only through `refs/heads/<name>`", with the trunk guard a byte
  compare of the operator's string — satisfied exactly, it still deleted the trunk, because a point
  lookup of `refs/heads/MAIN` on a case-insensitive filesystem opens the file `main`, and neither the
  lookup nor the compare asks the reference what its own name is: the spec cited the right principle
  and specified a check that did not implement it. Rejected: pinning identity by comparing the
  returned reference's reported name to the requested path — whether the library reports the
  on-disk name or echoes the requested string is unprobed (R40 (g)), and a check that may be
  vacuous is not a check.*
  - [ ] With a lightweight tag `feat` pointing at commit X and branch `feat` at commit Y (X ≠ Y),
    `puck merge land --repo <repo> --branch feat` lands Y: afterwards `git -C <repo> rev-parse main`
    equals the pre-run `git rev-parse refs/heads/feat`-derived delivery, and X is not an ancestor of
    `main` unless it already was.
  - [ ] With the same shadowing tag, `puck merge delete-branch --repo <repo> --branch feat` after a
    landing deletes `refs/heads/feat` only; `git -C <repo> tag --list feat` still lists the tag.
  - [ ] `--branch <name>` where `refs/heads/<name>` does not exist, but a tag or a unique object-id
    prefix `<name>` does, exits 2 with stderr beginning `branch-not-found:` naming `<name>`.
  - [ ] On a case-insensitive filesystem, with branch `main` present and no branch `MAIN`:
    `puck merge delete-branch --repo <repo> --branch MAIN` and `puck merge land --repo <repo>
    --branch MAIN` both exit 2 `branch-not-found`; the message contains `MAIN`; afterwards
    `git -C <repo> for-each-ref refs/heads/main` still prints the pre-run SHA and
    `git -C <repo> reflog show main` is non-empty. The test SHALL first assert the filesystem
    precondition (create a file `a` in a fresh directory; `stat A` succeeds) and, where it does not
    hold, SHALL fail with a message beginning `inconclusive:` naming the precondition — it SHALL NOT
    pass, and SHALL NOT be skipped except as follows. Amended 2026-12-24 (`#4764`, Puck, activity
    15588): on Linux every test that asserts this precondition carries
    `ignore = "needs a case-insensitive filesystem"`; the CI job `case-insensitive (macos)` runs
    exactly that set, plus the macOS-only
    `r31_an_unremovable_temporary_file_is_written_and_exit_4`, and fails unless each one passes.
  - [ ] Same precondition, branch `feat` present with a linked worktree, `--branch FEAT` on both
    subcommands: exit 2 `branch-not-found`; `refs/heads/feat`, its reflog and its worktree
    registration are untouched.
  - [ ] A `compile_fail` doc-test in `libs/merge-core` shows the resolved-branch identity cannot be
    constructed from a string literal outside the resolution step, and every guard in R15–R19 and
    R36 that takes a branch takes that type (reviewer-checked against the public signatures; the
    doc-test is the mechanism).
  - [ ] **Probe required** (R40 (a), (g)): the enumeration call reports names as stored on disk,
    and a point-lookup call — if any remains — is not what supplies the identity's name.

- **R6.** Exit codes SHALL be differentiated as follows and nothing else SHALL be returned:

  | Code | Meaning | Repository modified? |
  |---|---|---|
  | 0 | Success. | Yes, as reported on stdout. |
  | 1 | Refused: a guard predicate on repository state, or on the environment the tool reads the repository in (R11), answered no. | **No** — no ref, index, working tree, or worktree changed. |
  | 2 | Invalid invocation: arguments could not be parsed, or could not be resolved to a repository, a branch ref, or a valid message. (Includes the argument parser's own usage errors.) | **No.** |
  | 3 | Operational failure with nothing modified: an I/O, object-store, or config error before the first destructive step, or at it where the tool has read back that the step took no effect; the tool cannot determine the answer. | **No** — and where a destructive step was attempted, the tool read back that nothing changed. |
  | 4 | A destructive step started and the run did not complete: the trunk ref (`land`) or the worktree (`delete-branch`) was modified and a later step failed, the verify gate was red, or a destructive step itself did not complete — so the tool cannot claim nothing changed. | **Yes, or not determinable** — the message names what changed, what did not, and the recovery command (R44 for `delete-branch`). |

  *Anchors: `V-Observability` statement — "report a result that cannot be produced as inconclusive,
  never as pass or fail" (separates 1 from 3); `V-Reversibility` — a mitigation path must be nameable,
  which requires knowing whether anything moved (separates 4 from 1 and 3); `V-Consistency` — this
  repo's precedent is a differentiated taxonomy (`cmd/puck/cover_gate.rs` 0/1/2/3,
  which splits determinable failure from cannot-determine), and 3 is the existing `OPERATIONAL_FAILURE_EXIT_CODE` in `cmd/puck/main.rs`.
  Rejected: a flat non-zero — it conflates a determinate refusal with an apparatus failure and hides
  the moved/not-moved bit a rollback depends on. Superseded (revision 1), last criterion: "a unit
  test pins the code for each reason identifier in R7" — satisfied by two hand-maintained lists, 30
  variants against 29 samples, one variant absent from both and green because it shares its
  identifier with a sibling (5035 M3); a test whose population is a second hand-maintained list
  re-verifies the list and never the population (`P-CheckCoversTheClaim` CC1(c)), and the
  reconciliation check ships with the enumeration it gates (`P-TrustworthySignal` TS2).
  Superseded (revision 3), rows 3 and 4: "operational failure before any modification" and
  "modified, then failed" — text that stood from revision 1 through revision 3. Read literally, a
  recursive removal that fails on its first entry has modified nothing and belongs at 3, one that
  fails on its thousandth belongs at 4, and the tool cannot tell the two apart without an inventory
  it does not hold; a code chosen by a fact the tool cannot establish is a signal that may not mean
  what it reports (`P-TrustworthySignal`), and `#3518` is the same defect on the other polarity — a
  step that touched nothing reported at 4. Revision 4 keys the split on what the tool can read back
  (`P-CheckCoversTheClaim` CC1 — state the range, then the conclusion): 3 where it read back that
  nothing changed, 4 where a destructive step started and it cannot; the polarity errs toward
  "look" over "nothing happened" (`P-SecurityLayered` — a control fails closed).
  Superseded (revision 6), row 1: "Refused: a guard predicate on repository state answered no" — R11's environment refusal (`git-env-unsupported`) answers a question about the process the tool runs in, not about the repository, and the answer is determinable, so it belongs at 1 rather than 3 (the R50 precedent); the row now says so rather than leaving one exit-1 identifier outside its own row's meaning (`P-TrustworthySignal`).*
  - [ ] Every exit-1 scenario in §5, after the run: `git -C <repo> rev-parse main`,
    `git -C <repo> rev-parse <branch>`, `git -C <repo> status --porcelain`, and (where a worktree
    exists) `git -C <wt> status --porcelain` and `git -C <wt> symbolic-ref HEAD` are byte-identical to
    their pre-run values.
  - [ ] Every exit-2 scenario in §5: the same four-way invariant holds.
  - [ ] Every exit-4 `land` scenario in §5: stderr contains `prev_base: <sha>` where `<sha>` is the
    pre-run `git -C <repo> rev-parse main`, and a line beginning `rollback:`. Every exit-4
    `delete-branch` scenario other than `memory-harvest-failed` and a refusal R48 raises to exit 4
    after the carry wrote (R44 names both exceptions):
    stderr carries R44's five lines — `directory:`, `registration:`,
    `tip: <sha>` where `<sha>` is the pre-run `git -C <repo> rev-parse <branch>`, `current:`, and a
    line beginning `recover:`.
  - [ ] Exit 3 is reachable and modifies nothing: with the loose object file for the branch tip's
    **tree** made unreadable (`chmod 000` on `.git/objects/xx/yyyy…` after preflight's inputs are
    otherwise valid), `land` exits 3 with stderr first line `operational-failure:`, and
    `git -C <repo> rev-parse main` is unchanged.
  - [ ] Exit 3 is reachable from `delete-branch` and modifies nothing: a landed branch with **no**
    linked worktree and `.git/refs/heads/` made read-only (restored in teardown) exits 3 with stderr
    first line `operational-failure:` and nothing on stdout; afterwards
    `git -C <repo> rev-parse <branch>` is its pre-run value, `git -C <repo> reflog show <branch>` is
    non-empty, and `git -C <repo> worktree list` is byte-identical to its pre-run output.
  - [ ] A unit test pins the exit code of **every** error variant to the table above, and its
    sample set is derived by an exhaustive `match` over the error enum (or an equivalent construct
    the compiler checks for exhaustiveness), so a variant added without a pin fails to compile. A
    hand-listed sample array is not this test. Met by a scan of the enum's own variant list in
    `libs/merge-core/error.rs` against the sample set, with a seeded missing sample as its control.
    Rejected: `strum` as a dev-dependency, as more than this needs.

- **R7.** Every non-zero exit SHALL write to stderr, as its **first line**, a stable reason
  identifier followed by a colon and a human message: `<reason-id>: <message>`. The identifiers form
  a closed set, one per distinct refusal, so two refusals are never confusable:

  | Exit | Reason identifiers |
  |---|---|
  | 1 | `git-env-unsupported` · `remote-case-unbuilt` · `remote-fork-unbuilt` · `remote-fork-required` · `remote-not-canonical` · `remote-roles-invalid` · `merge-declaration-invalid` · `unsupported-remote-host` · `remote-shape-unrecognised` · `remote-url-unreadable` · `remote-url-userinfo` · `remote-url-unsupported` · `remote-unenumerable` · `repo-not-primary` · `trunk-missing` · `primary-detached` · `primary-not-on-trunk` · `primary-dirty` · `branch-not-ahead` · `base-moved` · `worktree-dirty` · `shape-undeclared` · `commit-task-number-missing` · `commit-identity-missing` · `trunk-moved-during-run` · `branch-checked-out-in-primary` · `branch-not-landed` · `branch-moved-during-run` · `worktree-not-landed` · `worktree-has-branch` · `memory-uncarried` · `worktree-contains-worktree` |
  | 2 | `not-a-repository` · `branch-not-found` · `branch-is-trunk` · `message-unreadable` · `message-empty-subject` · `message-task-number-missing` · `worktree-not-found` (argument-parser usage errors carry the parser's own text and no identifier) |
  | 3 | `operational-failure` · `worktree-locked` · `worktree-lock-unreadable` · `worktree-registration-unlisted` · `memory-harvest-failed` (nothing written) |
  | 4 | `checkout-sync-failed` · `branch-ref-update-failed` · `verify-failed` · `branch-delete-failed` · `worktree-remove-failed` · `memory-harvest-failed` (something written) |

  *Anchors: `P-AgentPrimarySource` — an identifier carries both a stable ID and a human-readable name;
  Glitch T-REPORT-02 (distinguishable STOP messages); `P-TrustworthySignal` — read what was reported,
  not the status alone. Revision 4 adds two: `branch-moved-during-run` (exit 1 — `delete-branch`'s
  compare refusal where no worktree was touched, the sibling of `trunk-moved-during-run`; R37) and
  `worktree-remove-failed` (exit 4 — the worktree limb started and did not complete; R37, R44).
  Revision 5 adds four and retires one: `worktree-not-landed` (exit 1 — `delete-worktree`'s
  content refusal, the sibling of `branch-not-landed`; R46, R47), `worktree-has-branch` (exit 1 —
  `delete-worktree` given a worktree whose HEAD is a branch; R47), `worktree-not-found` (exit 2 —
  `--worktree` names no registration with a directory; R47), and `memory-uncarried` (exit 1 —
  specified in `docs/specs/2026-09-17-agent-memory-carry.md` R21 and listed here because this
  table is the closed set; R48); and, from the round-2 review, `worktree-contains-worktree` (exit
  1 — another registration's directory lies under the worktree to be removed; R47, R36). A sixth,
  `worktree-is-home`, is **ruled and pending its anchor** (§1.4) and enters this table with the
  amendment that lands it, not before. Revision 6 adds one, `memory-harvest-failed`, in two rows:
  the carry (`docs/specs/2026-09-17-agent-memory-carry.md` R29) failed at exit 3 when it wrote
  nothing and at exit 4 when it wrote into the primary store (R48). It is one identifier because it
  names the operation, and `puck home` already prints it at both codes (`V-Consistency`: a
  divergence carries a one-sentence reason, and this is it). Rejected (revision 6): two identifiers,
  one per exit code. The 2026-10-28 amendment (`#3598`, `#3410`) adds four exit-1 identifiers and
  retires one. `remote-fork-unbuilt` is CASE 2-fork's refusal, the sibling of
  `remote-case-unbuilt` (R12, R51). `remote-shape-unrecognised` is a set of remotes outside R51's
  closed set. `remote-url-userinfo` is a URL carrying userinfo, which may be a credential (R50
  (c)). `remote-url-unsupported` is a remote whose URL configuration is outside R50's grammar
  (R50 (b), (d), (e), (g)). Each names its own remedy, and none widens an existing identifier past
  its meaning (`P-TrustworthySignal`, the R11 precedent for `remote-unenumerable`). The same
  amendment adds two more for F17. `remote-fork-required` is a repository whose `main` declares
  the fork shape, classified as CASE 1 or CASE 2. `merge-declaration-invalid` is a declaration
  that is not a regular file, or whose content is outside R53's grammar (R53). The first routes
  to no procedure, which is why it is not `remote-case-unbuilt` with a note. The fifth amendment
  of 2026-10-28 adds two more. `remote-not-canonical` is a declaring repository whose
  canonical-role remote (R54; `upstream` unless overridden) names a repository other than the
  declaration's `canonical` (R53 (7); F18, F21).
  `git-env-unsupported` is a tool process whose environment carries a variable that makes git
  read config or a repository that libgit2 does not (R11; F19). Rejected: report the mismatch as
  `merge-declaration-invalid`. The file is valid, and the remedy is usually a remote's URL, not
  the file, so the identifier would not report what is wrong (`P-TrustworthySignal`). Rejected:
  report the environment as `remote-url-unsupported`, which Warden offered. `GIT_DIR` and
  `GIT_COMMON_DIR` have nothing to do with a URL, and the remedy is to the environment, not to a
  remote. The amendment of 2026-10-31 (F21) adds one, `remote-roles-invalid`: the clone's
  role-name override (R54) is outside its grammar, at the wrong level, or names one remote for
  both roles. It is not `merge-declaration-invalid`, because it is no part of the committed
  declaration and its remedy is `git config --local`, not a commit on `main`.
  Superseded (amended 2026-10-31): `remote-origin-not-canonical` in the exit-1 row — named for the
  remote that held the canonical role under Peter's 2026-09-15 naming. Under F21 the canonical
  role is `upstream` by default and may be renamed per clone (R54), so an identifier carrying a
  remote's name would misreport the refusal. It never reached `main`.
  Superseded (revision 6): `multiple-remotes` in the exit-1 row — two or more remotes refused as such; under F16 a second remote named `fork` is an ordinary shape, so a refusal named for the count would not report why it refused (`P-TrustworthySignal`), and `remote-shape-unrecognised` names the set instead.
  Superseded (revision 4): `branch-range-has-merge` in the exit-1 row — a merge in `main..<branch>` as a terminal refusal; under F15 a declined patch-equivalence falls to the content tier (R45), so the merge is a `commits:` note in R46's body and never the reason a delete is refused, and a red branch merged into a green worktree is the ordinary shape in another repository (`#3641`, item 1).
  Rejected (revision 5): one identifier for both verbs' content refusal — the identifier names the
  unit the verb was asked to delete, so a reader or script keyed on the first line knows which
  verb refused without parsing the message, while the body is one shape for both (R46;
  `V-Consistency`, the one-sentence reason). Rejected: reporting the no-worktree compare refusal as `branch-delete-failed` at exit 4 — exit 4
  asserts a modification (R6) and none occurred, which is the false claim `#3518` records; an
  implementer correctly refused to invent an identifier for it (`#3518`, Forge's `d880cb4`), because
  the set is this spec's. Rejected: one identifier with the exit code chosen by a field's value — §6
  fixes one variant per identifier and one code per variant, and R6's reconciliation test is built
  on that (`V-Consistency`).*
  - [ ] For each identifier above, a §5 scenario produces it as the first stderr line, and no two
    scenarios produce the same identifier for conditions this spec treats as distinct.
  - [ ] No stderr first line on a non-zero exit begins with anything outside the table (checked by a
    test that asserts the set of first-line identifiers observed across the suite is a subset of the
    table).

- **R8.** For both subcommands, **every** refusal predicate (exit 1) and input check (exit 2) SHALL be
  evaluated **before any modification**, in the order listed in R13–R26 for `land` and R36 for
  `delete-branch`, and the **first** failing predicate in that order SHALL be the one reported. A
  refused or invalid invocation therefore modifies nothing. *Anchors: `P-SecurityLayered` — a control
  fails closed; `V-Reversibility`; activity 5029 F9 (an irreversible step ran before the last gate).*
  - [ ] A fixture that is simultaneously CASE 2 and has a dirty worktree reports
    `remote-case-unbuilt`, not `worktree-dirty`.
  - [ ] A fixture whose primary is parked on a third branch **and** whose branch is not ahead reports
    `primary-not-on-trunk`, not `branch-not-ahead`.
  - [ ] Every exit-1 and exit-2 scenario satisfies R6's no-modification invariant.

- **R9.** The tool SHALL NOT execute any repository hook (`pre-commit`, `commit-msg`,
  `post-commit`, `reference-transaction`, `post-checkout`, or any other) and SHALL NOT sign commits.
  Because this makes `puck merge land` a second, hook-bypassing commit-creation path, the tool SHALL
  (a) carry the guarantees a hook would otherwise carry itself (R24), and (b) on **every `land`
  invocation that moves a ref or writes the working tree** — which is every successful `land`,
  collapse or `--as-is` — write a stderr **warning** line beginning `not-honoured:` for each of the
  following that is present: an executable `reference-transaction` or `post-merge` hook (would fire
  on any landing); an executable `pre-commit`, `commit-msg` or `post-commit` hook, or
  `commit.gpgsign=true` (would fire on a collapse, the only path that creates a commit). Where the
  hooks directory or the config cannot be read, the warning SHALL say so — a line
  `not-honoured: hooks unreadable: <path>` — rather than stay silent. The warning is non-fatal.
  *Anchors: F7 / activity 5028 ruling 3 (enforce in-core; the hook task must know this path bypasses
  it); `V-Observability` — "an expected signal that goes missing is itself detected"; activity 5029
  F6 (hook bypass measured with a positive control); activity 5034 (b) — `reference-transaction`
  measured not to fire under the library, with a positive control; 5035 M1 — it is the one hook
  class that can veto a ref update and the most likely shape the planned local task-number hook
  takes, and gating the warning on the collapse path left an `--as-is` land moving two refs with no
  warning; 5035 M5 — a warning that fails open on a read error is an observability control failing
  open (`P-SecurityLayered`, a control is software and fails closed). Rejected: shelling to
  `git commit` to get hooks — contradicts F1 and re-opens the subprocess semantics the library
  ruling closed. Superseded (revision 1): the set {`pre-commit`, `commit-msg`, `commit.gpgsign`} on
  "every `land` that creates a commit" — blind to the veto class, and silent on `--as-is`.*
  - [ ] With an executable `commit-msg` hook that writes a marker file and exits 1, a collapsing
    `puck merge land` exits 0, the marker file is absent afterwards, and stderr contains a line
    `not-honoured: hooks/commit-msg`.
  - [ ] Positive control for the previous criterion, in the same test: a plain `git -C <wt> commit`
    against the same hook exits non-zero and the marker file is present.
  - [ ] With `commit.gpgsign=true` in the repository config, a collapsing `land` exits 0,
    `git -C <repo> log -1 --format=%G? main` prints `N`, and stderr contains
    `not-honoured: commit.gpgsign`.
  - [ ] With an executable `reference-transaction` hook that writes a marker file and exits 1, an
    `--as-is` `land` exits 0, the marker file is absent afterwards, and stderr contains a line
    `not-honoured: hooks/reference-transaction`. Positive control in the same test:
    `git -C <repo> update-ref refs/heads/probe <sha>` against the same hook exits non-zero and the
    marker file is present.
  - [ ] With the hooks directory made unreadable (`chmod 000`, restored in teardown), a landable
    `land` exits 0 and stderr contains a `not-honoured:` line containing `unreadable`.
  - [ ] With no hooks and `commit.gpgsign` unset, stderr contains no `not-honoured:` line.
  - [ ] **Probe required** (R40 (b)): that the library's commit and reference APIs execute no hook
    under any configuration, including `reference-transaction`.

- **R10.** The implementation SHALL use `git2` for all repository operations, SHALL live in
  `libs/merge-core/` with `cmd/puck/merge.rs` as argument parsing and printing only, and SHALL NOT
  spawn a `git` subprocess for any operation this spec covers. *Anchors: F1; F12 / activity 5024.*
  - [ ] `libs/merge-core/Cargo.toml` depends on `git2` and not on `gix` or any `gix-*` crate.
  - [ ] `grep -rn "Command::new(\"git\")" libs/merge-core cmd/puck/merge.rs` returns no match
    outside `#[cfg(test)]` code.
  - [ ] `cargo deny check` is green with no new exception in `deny.toml`.

### 4.2 Topology

- **R11.** The tool SHALL classify the repository's topology from its configured remotes, at run
  time, on every invocation of every subcommand, before any other check. **The check's first
  step reads the tool's environment, not the repository:** the tool SHALL refuse
  `git-env-unsupported` when any of these seven variables is present in its own process
  environment, with any value, the empty string included: `GIT_CONFIG_GLOBAL`,
  `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG_COUNT`, `GIT_CONFIG_PARAMETERS`,
  `GIT_DIR`, `GIT_COMMON_DIR`. It SHALL also refuse when `XDG_CONFIG_HOME` is present and
  empty, because libgit2 reads a cwd-relative `git/config` and git treats it as unset; a
  non-empty value is read alike by both. The message names every one present, in that order,
  never a value. It contains the phrase `unset for the whole procedure`, saying that they must be absent
  from the environment in which this call and every git command after it run, not only from this
  call's. An invocation whose `--repo` cannot be
  opened is still exit 2 `not-a-repository`, whatever the environment, because the topology
  check runs on an opened repository. **CASE 1 SHALL be
  positively established, never inferred from an empty enumeration:** the tool SHALL enumerate
  remote names as bytes — every name is counted and printed in the rendering below, never
  dropped — and SHALL reconcile that enumeration against the repository-local config
  (`.git/config`), every `remote.<name>.*` key's `<name>` appearing in the enumeration byte for
  byte, refusing `remote-unenumerable` (naming the config key) on any name the config carries that
  the enumeration did not return, before any URL is read. Then, in this order: every remote, taken
  in ascending byte order of its name, is checked by R50, and the first remote that fails refuses
  with R50's identifier for that failure; then R54 resolves the two role names and refuses as it
  states; then the set of remotes is classified by R51, under those names, as exactly
  one of CASE 1, CASE 2 and CASE 2-fork, or refused `remote-shape-unrecognised`; then R53 reads
  the repository's declaration, whatever shape R51 returned, and refuses as it states. CASE 1
  proceeds; CASE 2 and CASE 2-fork refuse as R12 states, carrying what R53 found. The tool SHALL
  NOT contact the network to classify. **Rendering:** every remote name any topology message
  prints is rendered byte by byte. A byte in 0x20–0x7E other than `\` is printed as itself, `\`
  is printed as `\\`, and every other byte is printed as `\x` followed by two lowercase
  hexadecimal digits. Distinct names render distinctly, and a rendered name holds no byte outside
  0x20–0x7E. *Anchors: `SKILL.md` `<topology>` STEP ZERO; F3; F16; F17; F19; Glitch
  T-TOPO-01..05; 5035 H2 —
  three measured routes to a GitHub-remote repository classifying as local: a remote with a fetch
  refspec and no `url` key (the library's remote list returns nothing; `git remote -v` shows it),
  a non-UTF-8 remote name silently dropped on string conversion, and the same drop defeating the
  count; `control-integrity` CI2, complete mediation — CASE 1 is the permit and is established,
  not the residue of an empty deny-list — and CI3, every element of the enumeration is inspected;
  R8 — the first failing predicate in a stated order is the one reported, so the remotes are taken
  in name order and the reported remote does not depend on the library's enumeration order.
  Rejected: parsing the URL out of raw config as the classification — it re-implements the
  library's remote model for one case, where the reconciliation closes all three routes for one
  config read. Rejected: widening `remote-url-unreadable` to cover the orphan — an identifier that
  says *URL* for a remote whose defect is that it cannot be enumerated at all does not mean what
  it reports (`P-TrustworthySignal`).
  The environment refusal (F19, 9083 M1 fix (3)): the tool opens the repository with
  `NO_SEARCH` and not from the environment (`open_primary_repo` in `cmd/puck/merge.rs`). In the vendored
  libgit2 2.0.0, `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM` and `GIT_CONFIG_NOSYSTEM` are read only
  when the repository is opened from the environment (`libgit2/src/libgit2/repository.c`,
  `config_path_system` and `config_path_global`, lines 1420–1459, each gated on `use_env`), as are
  `GIT_DIR` (line 975, `find_repo`) and `GIT_COMMON_DIR` (line 212). `GIT_CONFIG_COUNT` and
  `GIT_CONFIG_PARAMETERS` occur nowhere in its source, while `GIT_CONFIG_GLOBAL` does (grep over
  `libgit2/src/libgit2/`, 2026-12-26). git honours all seven. Six are documented in git(1) or
  git-config(1), and `GIT_CONFIG_PARAMETERS` is not. Two were measured on 2026-10-28 with git
  2.54.0: `GIT_CONFIG_COUNT` with a
  key and value pair, and an exported `GIT_CONFIG_PARAMETERS`, each changed the URL that
  `ls-remote --get-url` or `remote get-url --push --all` printed. So with
  any of them set, the by-hand procedure's git reads config, or opens a repository, that the
  classification never saw. Refusing is fail-closed and needs no model of git's config
  (`P-SecurityLayered`, "a control that errors denies rather than passes through";
  `P-CheckCoversTheClaim`, key parity — the claim is about what git reads). Presence, not value,
  is the key: `GIT_DIR=` (empty) and `GIT_CONFIG_NOSYSTEM=0` refuse, because a value-parsing rule
  is a second model of git's parsing. The message prints no value, because
  `GIT_CONFIG_PARAMETERS` can carry a URL with a credential (R50's output rule). The list is the
  author's reading of the ENVIRONMENT sections of git(1) and git-config(1) (the local man pages
  for git 2.54.0, read 2026-10-28): the variables there that change which config git reads or
  which repository it opens, and that libgit2 at `NO_SEARCH` does not read the same way, plus
  `GIT_CONFIG_PARAMETERS`, which neither page lists and which `git -c` sets for its child
  processes. That is an inference, not a derivation over git's source. `GIT_CONFIG_KEY_<n>` is inert without `GIT_CONFIG_COUNT`
  (measured: no change to `ls-remote --get-url`). `GIT_CONFIG` acts on `git config` only (measured:
  no change to `ls-remote --get-url`). `HOME` and `XDG_CONFIG_HOME` are read by both.
  In 2.0.0 a `safe.directory` value ending in `/*` matches as a prefix, and the values are read only from system, XDG and global config, never from the repository's own (`repository.c`, `validate_ownership_cb` and `load_global_config`). A
  variable outside the seven that changes a URL is unrefused, and R52's URL check is the layer
  that sees it. Rejected: open the repository from the environment, so libgit2 honours three of
  the seven. That also honours `GIT_DIR`, so `--repo` would stop naming the repository opened
  (R4), and it still misses `GIT_CONFIG_COUNT`, `GIT_CONFIG_PARAMETERS` and `hasconfig:`.
  Rejected: refuse every `GIT_`-prefixed variable. `GIT_EDITOR` is set in this harness's own
  sessions (measured 2026-10-28, `env`), so every run would refuse. A rule that always refuses
  drives bypass (`V-Security`, "A control whose friction reliably drives bypass has failed as
  security").
  Rejected: refuse only when a variable's target holds a rewrite. That would mean reading git's
  config model, which is what this refusal exists to avoid. The rendering (F19, Warden's Low on
  R12): a reader takes values from R12's keyed lines, so two remotes must never print as one, and
  a name must not carry a control byte into a session transcript. Escaping every byte outside
  printable ASCII, and `\` itself, is injective by construction (`P-TrustworthySignal`).
  Rejected: escape only invalid UTF-8, as the build does with `String::from_utf8_lossy`
  (the `display_name` closure in `libs/merge-core/topology.rs` at `438c1fd6`). It maps every invalid sequence to U+FFFD, so the names
  `\xff` and `\xfe` print the same. Rejected: Rust's `{:?}` escaping. It is a property of the
  standard library's `Debug` output, not a rule this spec can state, and it passes valid
  non-ASCII through. That is a reading of the standard library, not a measurement.
  Superseded (revision 6): "a name that is not valid UTF-8 is counted and rendered escaped, never dropped" — the escaping was unnamed, the build's `from_utf8_lossy` (the `display_name` closure in `libs/merge-core/topology.rs` at `438c1fd6`) renders distinct names alike, and R12 now has a reader split keyed lines on the rendered name.
  Superseded (revision 1): "zero remotes is CASE 1", read over the library's remote list alone.
  Superseded (revision 6): "Then: zero remotes is **CASE 1**; exactly one remote whose fetch URL's host is exactly `github.com` (in `git@github.com:o/r.git`, `ssh://git@github.com/o/r.git`, or `https://github.com/o/r.git` form) is **CASE 2**; exactly one remote with any other host is refused `unsupported-remote-host`; two or more remotes are refused `multiple-remotes`; one remote with no readable fetch URL is refused `remote-url-unreadable`" — a count is not the attribute the `-R` derivation depends on, and F16 moves the classification onto the repository each remote names (R50, R51); the three forms survive as R50 (e) and the empty-URL refusal as R50 (a).
  Superseded (revision 6): "reconcile that enumeration against the effective config" — the build reads the repository-local level only, for the reason the 5039 LOW note on `local_config` in `libs/merge-core/topology.rs` records (a global `remote.*` key naming no local remote would refuse an ordinary repository), and the spec text was never brought into line with it; R50 reads every level, for the reason given there.*
  - [ ] Zero remotes: `land` on a landable branch exits 0.
  - [ ] One remote `https://github.com/acme/widget.git`: both subcommands exit 1,
    `remote-case-unbuilt`.
  - [ ] One remote `git@github.com:acme/widget.git`: same identifier.
  - [ ] One remote `https://gitlab.example.com/acme/widget.git`: exit 1, `unsupported-remote-host`,
    message contains `gitlab.example.com`.
  - [ ] Two remotes, `origin` = `git@github.com:acme/widget.git` and `upstream` =
    `git@github.com:other/widget.git`, no role override: exit 1 `remote-fork-unbuilt`; stderr
    line 2 is `truth: upstream other/widget` and line 3 is `push: origin acme/widget`; nothing is
    modified. With `upstream` renamed `mirror`: exit 1 `remote-shape-unrecognised`, the message
    containing `origin`, `mirror`, `acme/widget` and `other/widget`.
    Superseded (amended 2026-10-31): this fixture as `remote-shape-unrecognised` — under the
    2026-09-15 names `origin` + `upstream` was outside the closed set; under F21's defaults it is
    the fork shape (S-TOPO-4).
  - [ ] `git config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'` with no
    `remote.origin.url`: both subcommands exit 1 `remote-unenumerable`; the message contains
    `origin`; nothing is modified.
  - [ ] A `.git/config` section `[remote "\xff"]` (a non-UTF-8 name, written as bytes) carrying
    `url = https://github.com/acme/widget.git`, and no other remote: exit 1 `remote-case-unbuilt`
    — the remote is enumerated, not dropped — and the message renders the name escaped, never as
    an empty string.
  - [ ] Two remotes, `origin` = `https://github.com/acme/widget.git` and a non-UTF-8 name (written
    as bytes) carrying `https://github.com/acme/gadget.git`: exit 1 `remote-shape-unrecognised`;
    the message contains `origin`, `acme/gadget` and the escaped name. The second remote is
    inspected, not dropped: dropped, the run would classify CASE 2 on `origin` alone.
  - [ ] One remote whose `url` is the empty string (`git config remote.origin.url ''`): exit 1
    `remote-url-unreadable`; message contains `origin`; nothing is modified.
  - [ ] Two remotes, `a` = `https://gitlab.example.com/acme/widget.git` and `b` =
    `https://u:SECRETTOKEN@github.com/acme/widget.git`: exit 1 `unsupported-remote-host` naming
    `a`. With the URLs swapped between the two names: exit 1 `remote-url-userinfo` naming `a`.
    Neither run's stderr contains `SECRETTOKEN`.
  - [ ] `git config remote.ghost.fetch '+refs/heads/*:refs/remotes/ghost/*'` with no
    `remote.ghost.url`, beside `origin` = `https://u:SECRETTOKEN@github.com/acme/widget.git`:
    exit 1 `remote-unenumerable` naming `ghost`; stderr does not contain `SECRETTOKEN`.
  - [ ] With a `gh` shim on `PATH` that writes a marker and exits 1, the CASE 2 run and the CASE
    2-fork run each exit 1, the marker is absent, and `git -C <repo> remote get-url origin` is
    unchanged (positive control: invoking the shim directly creates the marker).
  - [ ] The topology module constructs no transport: `grep -nE "fetch|connect|ls_remote|Remote::"`
    over `libs/merge-core/topology.rs` matches only remote-name and URL reads, never a connect or
    fetch call (reviewer-checked; the grep is the range).
  - [ ] In a repository with zero remotes, a commit on `main` and a landable branch, each of the
    seven variables set in turn in the tool's process environment, alone, makes `land` exit 1
    `git-env-unsupported`. The message contains that variable's name and
    `unset for the whole procedure`, and `git -C <repo> rev-parse main` is its pre-run value. The values used are `/dev/null` for
    `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, `GIT_DIR` and `GIT_COMMON_DIR`, `1` for
    `GIT_CONFIG_NOSYSTEM` and `GIT_CONFIG_COUNT`, and `'core.x'='y'` for `GIT_CONFIG_PARAMETERS`.
    With `GIT_CONFIG_GLOBAL` set, `delete-branch` on a landed branch and `delete-worktree` on a
    detached worktree each exit 1 `git-env-unsupported`, and the branch and the worktree still
    exist.
  - [ ] `GIT_DIR` set to the empty string, and separately `GIT_CONFIG_NOSYSTEM` set to `0`: `land`
    exits 1 `git-env-unsupported`.
  - [ ] `GIT_CONFIG_SYSTEM` and `GIT_DIR` both set: the message contains `GIT_CONFIG_SYSTEM`
    before `GIT_DIR`.
  - [ ] `GIT_CONFIG_PARAMETERS` set to
    `'url.https://u:SECRETTOKEN@github.com/.insteadof'='https://github.com/'`: exit 1
    `git-env-unsupported`, and stderr contains neither `SECRETTOKEN` nor `://`.
  - [ ] Positive control for the list's closure, in the same repository: with only
    `GIT_CONFIG_KEY_0` = `core.x` and `GIT_CONFIG_VALUE_0` = `y` set, and separately with only
    `GIT_CONFIG` = `/dev/null` set, `land` exits 0.
  - [ ] With `GIT_CONFIG_GLOBAL` set and `origin` = `https://u:SECRETTOKEN@github.com/acme/widget.git`:
    exit 1 `git-env-unsupported`, not `remote-url-userinfo`.
  - [ ] With `GIT_DIR` set and `--repo` naming a directory that is not a repository: exit 2
    `not-a-repository`.
  - [ ] Two remotes whose names are the single bytes `\xff` and `\xfe` (written into
    `.git/config` as bytes), each `https://github.com/acme/widget.git`: exit 1
    `remote-shape-unrecognised`, and the message contains the four-character strings `\xff` and
    `\xfe`. With `origin` = `https://github.com/acme/widget.git`, a second remote whose name is
    `a\b` and whose URL is `https://github.com/acme/gadget.git` makes `land` exit 1
    `remote-shape-unrecognised`, and the name is printed as `a\\b`. A second remote with the same
    URL whose name holds a tab byte between `a` and `c` makes `land` exit 1
    `remote-shape-unrecognised`, the name is printed as `a\x09c`, and stderr holds no tab byte.

- **R12.** The CASE 2 refusal (`remote-case-unbuilt`) SHALL name, in its first line, the truth
  remote's name, its normalised `owner/repo` (R50), and each unbuilt piece: push, PR creation, the
  merge-method intersection (repo flags ∩ rulesets), the 403-is-not-absence check, and the
  post-merge mirror identity assertion. The CASE 2-fork refusal (`remote-fork-unbuilt`) SHALL
  name, in its first line, both remotes' names and normalised `owner/repo`s, each remote's role
  (`fork` or `canonical`) with the word `default` or `override` for where its role name came from
  (R54), the same five pieces,
  and the fork's own two: the cross-repository PR's `--head <owner>:<branch>`, and the `gh api`
  identity check. After the first line, both refusals SHALL write these three lines, in this
  order, and no others: `truth: <name> <owner/repo>`; `push: <name> <owner/repo>`;
  `declaration: <state>`, where `<state>` is `fork` when R53 found a declaration and `none` when
  it found no entry (R53 (3), (9)). On `remote-case-unbuilt` the state is always `none`, because
  a declaring CASE 2 refuses at R53 (7) or (8). Every name is rendered as R11 renders it. A
  reader takes `<owner/repo>` from a `truth:` or `push:` line as the bytes after the line's last
  space (0x20), and `<name>` as the bytes between the `truth: ` or `push: ` prefix and that
  space: a rendered name may hold a space, and an `owner/repo` cannot (R50 (g)). The `truth:` line
  that R53 (1) adds to `trunk-missing` has this form and is read the same way. In CASE 2-fork the
  `truth:` line names the canonical-role remote and the `push:` line the fork-role remote, under
  the names R54 resolves, so a reader takes each remote's name from its line and never assumes
  one. *Anchors: task `#3514`
  body ("a message naming what is unbuilt"); F3; F16; `references/case-2-github.md`, which already
  takes `<remote>` and `<owner/repo>` from the refusal, so the refusal is the skill's input;
  `P-AgentPrimarySource` — keyed lines a reader takes values from, rather than a sentence to
  parse; `V-Consistency` — the identifier names the procedure, so a reader keyed on the first line
  knows which procedure applies without parsing the message, the reason R7 records for
  `worktree-not-landed` beside `branch-not-landed`. Rejected: one identifier for both shapes with
  a `shape:` line — a reader keyed on the first line, as the skill tells its reader to be, would
  run CASE 2's procedure on a fork and push to the truth repository: the wrong case succeeding
  (§3). Rejected: printing either remote's URL — R50's output rule. Rejected: an `alias: <name>`
  line for each other remote naming CASE 2's repository — it reported the same-repository
  collapse, which Peter struck on 2026-10-28 (§1.3), so no shape produces it. The
  `declaration:` line (F19, 9083 M2 option (a)): R53 is read in every shape, and without a line
  the fork refusal would look the same whether or not the declaration was found, so a
  near-named file would fail open with no signal (`P-GuaranteeByMechanism`, the silent-failure
  class; `V-Observability`). It is a keyed line for the reason the other two are
  (`P-AgentPrimarySource`). Rejected: print the line only on the fork refusal, since on
  `remote-case-unbuilt` its value is fixed. One shape for both refusals means one parser
  (`V-Consistency`), and `declaration: none` on the single-remote refusal is the evidence, on the
  refusal the procedure starts from, that a repository meant to declare does not. The
  last-space split (F19, Warden's Low on R12): a quoted subsection may hold a space. libgit2's
  parser takes every byte between the quotes (`libgit2/src/libgit2/config_parse.c`,
  `parse_subsection_header`, lines 65–105), and git 2.54.0 accepted
  `git config 'remote.a b.url' …` and listed the remote (measured 2026-10-28). So a split on the
  first space reads the name `a b` wrongly. Rejected: refuse a remote name holding a space. That is a second
  grammar for names, which nothing else here needs, and the last-space rule settles the split
  without it (`V-Simplicity`).
  Superseded (revision 6): "The CASE 2 refusal message SHALL name the remote name, the parsed `owner/repo`, and each unbuilt piece" — written for one remote, it said nothing about which of several remotes is meant and had no fork form, and its one sentence was the whole of what the skill could read values from.*
  - [ ] stderr for a CASE 2 refusal contains `origin`, `acme/widget`, and each of the five phrases
    `push`, `PR`, `merge-method`, `403`, `mirror`.
  - [ ] One remote `origin` = `https://github.com/acme/widget.git`, and `main` holding no
    `.puck-merge.toml`: stderr is exactly four lines — the `remote-case-unbuilt:` line,
    `truth: origin acme/widget`, `push: origin acme/widget`, `declaration: none`.
  - [ ] `upstream` = `git@github.com:acme/widget.git` and `origin` =
    `git@github.com:peter/widget.git`, no role override (R54), and `main` holding no
    `.puck-merge.toml`: `land` and `delete-branch` each exit 1 with stderr exactly four lines.
    Line 1 begins `remote-fork-unbuilt:` and contains `upstream`, `acme/widget`, `origin`,
    `peter/widget`, `push`, `PR`, `merge-method`, `403`, `mirror`, `--head`, `gh api` and
    `default`, and does not contain `override`. Line 2
    is `truth: upstream acme/widget`; line 3 is `push: origin peter/widget`; line 4 is
    `declaration: none`.
  - [ ] `origin` = `git@github.com:acme/widget.git` and `fork` = `git@github.com:peter/widget.git`,
    with `git config --local puck-roles.fork fork` and `git config --local puck-roles.canonical
    origin`, and `main` holding no `.puck-merge.toml`: line 1 contains `override`, line 2 is
    `truth: origin acme/widget`, and line 3 is `push: fork peter/widget`. The same remotes with no
    override exit 1
    `remote-shape-unrecognised`.
    Superseded (amended 2026-10-31): the fork-shape criterion's fixture `origin` = `acme/widget`
    and `fork` = `peter/widget`, with line 2 `truth: origin acme/widget` and line 3
    `push: fork peter/widget` as the default — Peter's 2026-09-15 naming, reversed on 2026-10-31
    (F21). That naming is now the override criterion above.
  - [ ] The same two remotes, with `main` holding `.puck-merge.toml` = `landing = "fork"` and
    `canonical = "acme/widget"`: stderr is exactly four lines, and line 4 is `declaration: fork`.
  - [ ] One remote whose name is `a b` (written into `.git/config` as `[remote "a b"]`) =
    `https://github.com/acme/widget.git`: stderr line 2 is exactly `truth: a b acme/widget`, and
    line 3 is exactly `push: a b acme/widget`.

- **R13.** The topology check (R11) SHALL be the first predicate evaluated by `land` and by
  `delete-branch`. *Anchors: F3 (reachable from every subcommand); F16; F17; F19; activity 5029 F5.*
  - [ ] `delete-branch` on a CASE 2 repository with a landed branch exits 1 `remote-case-unbuilt`
    and the branch still exists.
  - [ ] `land` on a CASE 2 repository whose `--repo` is a linked worktree reports
    `remote-case-unbuilt`, not `repo-not-primary`.
  - [ ] `delete-branch` on a CASE 2-fork repository with a landed branch exits 1
    `remote-fork-unbuilt` and the branch still exists.
  - [ ] `land` on a CASE 2-fork repository whose `--repo` is a linked worktree reports
    `remote-fork-unbuilt`, not `repo-not-primary`.
  - [ ] `land` on a repository with one remote `origin` = `https://github.com/acme/widget.git`
    whose `main` declares the fork shape with `canonical = "acme/widget"` (R53), with `--repo` a
    linked worktree, reports `remote-fork-required`, not `repo-not-primary`.
  - [ ] `land` on a CASE 1 repository with `GIT_CONFIG_GLOBAL` set in the tool's environment and
    `--repo` a linked worktree reports `git-env-unsupported`, not `repo-not-primary`.

- **R50.** For every remote, the tool SHALL read every value of `remote.<name>.url` and of
  `remote.<name>.pushurl`, and every value of every `url.<base>.insteadOf` and
  `url.<base>.pushInsteadOf` key, at every config level libgit2 reads for the repository as the
  tool opens it (R11). It SHALL then refuse
  on the first of these that holds, checked in this order:
  (a) the remote has no `url` value, or its `url` value is the empty string →
  `remote-url-unreadable`;
  (b) the remote has more than one `url` value, any `pushurl` value, or any `remote.<name>.vcs`
  key, at every level → `remote-url-unsupported`;
  (c) the `url` value contains the byte `@` anywhere except in a leading `git@` or a leading
  `ssh://git@` → `remote-url-userinfo`;
  (d) an `insteadOf` or `pushInsteadOf` value is a byte prefix of the `url` value →
  `remote-url-unsupported`;
  (e) the `url` value is not, over its bytes, one of exactly three forms — `https://<host>/<path>`,
  `ssh://git@<host>/<path>`, `git@<host>:<path>` — with the scheme in lowercase and `<host>` one or
  more bytes of `[A-Za-z0-9.-]` → `remote-url-unsupported`. A port, any other scheme, a local path
  and any non-ASCII byte each fail this check;
  (f) `<host>`, ASCII-lowercased, is not exactly `github.com` → `unsupported-remote-host`, naming
  `<host>`;
  (g) `<path>` is not `<owner>/<repo>` once one trailing `/` is removed if present and then one
  trailing `.git` is removed if present — `<owner>` being one or more bytes of `[A-Za-z0-9_-]`, and
  `<repo>` one or more bytes of `[A-Za-z0-9._-]` that is neither `.` nor `..` →
  `remote-url-unsupported`.
  A remote that passes all seven names the GitHub repository `<owner>/<repo>`. Its **normalised
  `owner/repo`** is that pair, ASCII-lowercased. Two remotes name the same repository exactly when
  their normalised forms are byte-equal, whatever their forms or transports. **Output:** no
  topology message SHALL print a configured URL or any byte of one, apart from `<host>` in (f) and
  the normalised `owner/repo`. A `remote-url-unsupported` message names the remote and says in
  words, without quoting a URL or a URL form, which of (b), (d), (e) or (g) failed. A
  `remote-url-userinfo` message names the remote, says the URL carries userinfo that may be a
  credential, and says the remedy is the same URL without it. A message for (d) also names the key
  and its level, as `<key> at the <level> level`. `<key>` is `insteadOf` or `pushInsteadOf`,
  spelt with that case. `<level>` is the lowercased name of the `git2::ConfigLevel` the entry
  was read at: `system`, `xdg`, `global`, `local`, `worktree` or `app`. Where
  several entries match, the message names one: the entry whose level has the highest
  `git2::ConfigLevel` value, and at one level `insteadOf` before `pushInsteadOf`. The message
  gives the remedy `git config --show-origin --get-regexp insteadof`, which lists both keys with
  the file each sits in. **What R50 cannot see.** git reads config from sources libgit2 does not,
  and a rewrite or `pushurl` in one of them is never inspected here. `GIT_CONFIG_GLOBAL`,
  `GIT_CONFIG_SYSTEM` and `GIT_CONFIG_NOSYSTEM` are honoured by libgit2 only for a repository
  opened from the environment, which the tool does not do. `GIT_CONFIG_COUNT` with its
  `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>` pairs, and `GIT_CONFIG_PARAMETERS`, are not
  implemented by libgit2 at all. An `includeIf` whose condition is `hasconfig:` is skipped
  without an error, because libgit2 implements only `gitdir:`, `gitdir/i:` and `onbranch:`
  (`libgit2/src/libgit2/config_file.c`, lines 726–730, and the loop from line 755, which leaves
  an unmatched condition unincluded). Nor does libgit2 read the system config file git compiles
  into its own build. libgit2's system level is `/etc/gitconfig` on every platform but Windows
  (`libgit2/src/libgit2/sysdir.c`, `git_sysdir_guess_system_dirs`, line 267). Apple's git also
  reads `/Library/Developer/CommandLineTools/usr/share/git-core/gitconfig`, which
  `git config --show-scope` reports as scope `unknown`. That file sits beside `/etc/gitconfig`
  rather than in its place: `GIT_CONFIG_NOSYSTEM` hides it, `GIT_CONFIG_SYSTEM` does not redirect
  it, and `git config --system` still resolves `/etc/gitconfig` (Warden, round 3, 2026-10-31,
  git 2.54.0, Apple Git-157; inherited — this session's fence refused the environment-variable
  runs). A git built under another prefix reads that prefix's `etc/gitconfig` as its system
  scope, such as Homebrew's `/opt/homebrew/etc/gitconfig` (inherited, not measured). R11's
  environment refusal closes the environment half before any remote is read. The `hasconfig:`
  half and git's compiled-in system file have no tool-side check, and R52's URL check, run with
  git itself, is the layer that sees them (§3). *Anchors: F16 — one repository across
  transports is the attribute the classification is about; `P-CheckCoversTheClaim` CC1(a), key
  parity — the claim the skill acts on is "this remote reaches this repository", so the check is
  keyed on the URL git contacts, over the config sources libgit2 reads, and a second value or a
  rewrite that makes the configured string differ from it is refused rather than classified on
  the string; F19 — that range is narrower than git's, so the sources outside it are named here,
  refused where the tool can see them (R11), and checked by hand where it cannot (R52); `control-integrity` CI2 — the
  grammar is the permitted set and an unlisted form is denied, and the output rule applies the
  same to the message, which enumerates the fields it may print; CI3 — every value of a
  multi-valued key and every rewrite key is inspected, not the one value the library returns; CI1
  — a value the grammar cannot read is a deny, and because that answer is determinable it is exit
  1, never 3 (R6); `V-Security` statement, "Security is default-on, never opt-in" — a credential
  sitting in a URL is refused, not tolerated. `V-Consistency`, the one-sentence reason for reading
  every level here while R11 reconciles the local level only: R11 asks what this repository's
  `.git/config` declares, and R50 asks what git will contact, which a global `insteadOf` or a
  stray global `url` changes. This requirement reads raw config values, which R11's first
  rejection declined for the orphan. The difference: there, the library's model was sufficient
  once reconciled; here, the library's model is what hides the defect, because it returns one
  `url` and applies the rewrite (`libgit2/src/libgit2/remote.c`, `git_remote_lookup`, lines
  509–533 of the vendored 2.0.0, read at `libgit2-sys 0.19.0+2.0.0`).
  Rejected: classify the URL the library returns (`Remote::url()`, rewrites applied). It names the
  right repository for fetch, but a `pushInsteadOf` rewrite changes only the push URL
  (`apply_insteadof` with `GIT_DIRECTION_PUSH` sets `pushurl` only when a push rewrite matches,
  same file, line 510), so a push could reach a repository the classification never saw. Refusing
  every rewrite that applies keeps the configured value and the contacted URL as one value, under
  one rule. Rejected: accept userinfo and redact it from messages. The classification would be
  unaffected, but a credential the tool has read stays in config, and the by-hand procedure that
  follows runs `git push` and `git fetch` against that URL inside a session transcript. (What git
  echoes on a failed push is not measured here; this reason is an inference.) Refusing names the
  credential, and the remedy is one `git remote set-url`. Rejected: recognise tokens by their
  prefix (`ghp_`, `github_pat_`) — a deny-list, CI2's anti-example. A token used as the username
  has no other tell, and a username that is not a credential is refused with it, at the cost of
  one `set-url`. Rejected: allow a `pushurl` that names the same repository — no measured consumer
  (§1.4: none in the five clones read), `V-Simplicity`; the case is self-announcing, because the
  refusal names (b) (`P-Defer` DF1). Rejected: compare `owner/repo` case-sensitively. GitHub
  resolves owner and repository names case-insensitively (inherited, not measured from this
  root). A case-sensitive key reads `Acme/Widget` and `acme/widget` as two repositories, so an
  `upstream` and `origin` spelt that way would classify as CASE 2-fork for one repository: the wrong
  case succeeding. Rejected: keep today's trimming (`clean_owner_repo` in
  `libs/merge-core/topology.rs` at `438c1fd6`, since replaced by `normalise_path`: `trim_end_matches(".git")`, then `trim_matches('/')`). It strips
  repeated suffixes and runs before the slash trim, so `o/r.git/` keeps its `.git` and one
  repository normalises two ways. Rejected: keep `http://`, which today's parser accepts though R11
  never named it — R11's three forms were the permitted set, and no case here needs a plaintext
  transport. Named: the `<owner>` and `<repo>` byte classes are the author's reading of GitHub's
  naming rules (inherited, not measured). A legal GitHub name outside them refuses
  `remote-url-unsupported`, which is loud and never a misclassification. Neither class contains a
  byte that separates a path segment, so a wider real alphabet cannot change which repository a
  URL names. The (d) message (F19, Warden's Low on R50 (d)): an empty-string `insteadOf` is a
  prefix of every URL, so every remote on that machine refuses (d). Measured with git 2.54.0, git
  then rewrites `https://github.com/acme/widget.git` to the base followed by the whole URL. The
  output rule forbids printing the key's `<base>`, so without the level and the key a refusal the
  operator cannot locate drives bypass (`V-Security`, "A control whose friction reliably drives
  bypass has failed as security"). The level and the key are not URL bytes. Rejected: detect a
  `hasconfig:` include in the tool. libgit2 drops the section silently, so the tool would have to
  re-parse every config file and its includes, re-implementing git's config model (the reason
  R11's first rejection gives), and git's condition grammar would be a second model to keep
  current. R52's check runs git's own resolver instead. The compiled-in system file (F20). The
  Apple path and the `unknown` scope were measured on 2026-10-31 with git 2.54.0 (Apple Git-157),
  and the Homebrew path is Warden's (inherited, not measured). Rejected: read git's compiled-in
  file in the tool. Its path is a property of the git build, which the tool can learn only by
  running git, and a git subprocess is what R10 rules out. Hard-coding the known paths would be a
  list of builds that the next build is missing from (`control-integrity` CI2's anti-example).*
  - [ ] Each of these, as the sole remote `origin`, makes `land` and `delete-branch` exit 1
    `remote-case-unbuilt` with stderr line 2 `truth: origin acme/widget`:
    `https://github.com/acme/widget.git`, `https://github.com/acme/widget`,
    `https://github.com/acme/widget/`, `https://github.com/acme/widget.git/`,
    `ssh://git@github.com/acme/widget.git`, `git@github.com:acme/widget.git`,
    `git@GitHub.COM:Acme/Widget.git`.
  - [ ] `https://github.com/acme/widget.git.git` as the sole remote: stderr line 2 is
    `truth: origin acme/widget.git`.
  - [ ] Each of these, as the sole remote `origin`, exits 1 `remote-url-userinfo`, with stderr
    containing `origin` and not containing `SECRETTOKEN`:
    `https://u:SECRETTOKEN@github.com/acme/widget.git`,
    `https://SECRETTOKEN@github.com/acme/widget.git`,
    `ssh://git:SECRETTOKEN@github.com/acme/widget.git`,
    `ssh://SECRETTOKEN@github.com/acme/widget.git`, `SECRETTOKEN@github.com:acme/widget.git`,
    `https://github.com@SECRETTOKEN.example/acme/widget.git`.
  - [ ] `https://github.com.evil.example/acme/widget.git` as the sole remote: exit 1
    `unsupported-remote-host`; the message contains `github.com.evil.example`.
  - [ ] Each of these, as the sole remote `origin`, exits 1 `remote-url-unsupported`, with stderr
    containing `origin` and not containing `SECRETTOKEN`: `http://github.com/acme/widget.git`,
    `HTTPS://github.com/acme/widget.git`, `https://github.com:443/acme/widget.git`,
    `ssh://git@github.com:22/acme/widget.git`, `ssh://github.com/acme/widget.git`,
    `git@github.com:/acme/widget.git`, `https://github.com/acme/widget/extra`,
    `https://github.com//widget.git`, `https://github.com/acme/..`,
    `https://github.com/acme/widget.git?t=SECRETTOKEN`, `https://github.com/acme/wid%67et.git`,
    `/srv/git/widget.git`, `file:///srv/git/widget.git`.
  - [ ] A sole remote `origin` whose `url` value is written into `.git/config` as the bytes
    `https://github.com/acme/wid\xffget.git` exits **1** `remote-url-unsupported`, not 3.
  - [ ] `origin` = `https://github.com/acme/widget.git` with a second value added by
    `git config --add remote.origin.url https://github.com/other/widget.git`: exit 1
    `remote-url-unsupported`. Separately, `origin` with
    `git config remote.origin.pushurl git@github.com:acme/widget.git` (the same repository): exit
    1 `remote-url-unsupported`.
  - [ ] `origin` = `https://github.com/acme/widget.git` with
    `git config url.https://github.com/other/.insteadOf https://github.com/acme/`: exit 1
    `remote-url-unsupported`. The same holds with `pushInsteadOf` in place of `insteadOf`, and with
    the `insteadOf` key at the global level, in a `.gitconfig` under a temporary `HOME` passed to
    the tool's process. The global-level fixture is set in the tool's own environment, never
    checked from inside the test process: libgit2 reads `HOME` once per process, when it
    initialises (`libgit2/src/libgit2/sysdir.c`, `git_sysdir_global_init`), so an in-process read
    would see the test's `HOME` and not the tool's. A fixture libgit2 did not read makes the run
    exit `remote-case-unbuilt`, which is red, never a false green. Positive control, in the same
    test: with
    `url.https://gitlab.example.com/.insteadOf https://gitlab.example.org/` instead (a value that
    is not a prefix of `origin`'s URL), the run exits 1 `remote-case-unbuilt`.
  - [ ] In the three refusals of the previous criterion, stderr line 1 contains, in turn,
    `insteadOf at the local level`, `pushInsteadOf at the local level` and
    `insteadOf at the global level`. Each contains
    `git config --show-origin --get-regexp insteadof`, and none contains `://` or `@`.
  - [ ] `origin` = `https://github.com/acme/widget.git` with
    `git config url.https://github.com/other/.insteadOf ''` (an empty value): exit 1
    `remote-url-unsupported`, with stderr containing `insteadOf at the local level`.
  - [ ] `origin` = `https://github.com/acme/widget.git`, with an `insteadOf` matching it at the
    global level (under a temporary `HOME`) and a `pushInsteadOf` matching it at the local level:
    exit 1 `remote-url-unsupported`, and stderr contains `pushInsteadOf at the local level` and
    does not contain `at the global level`.
  - [ ] With a `.gitconfig` under a temporary `HOME` passed to the tool's process, holding
    `[includeIf "hasconfig:remote.*.url:https://github.com/acme/**"]` whose `path` names a file
    that sets `url.https://github.com/other/.pushInsteadOf https://github.com/acme/`, and one
    remote `origin` = `https://github.com/acme/widget.git`: the tool exits 1
    `remote-case-unbuilt` with stderr line 2 `truth: origin acme/widget`. This pins §3's named
    residual (2): the tool does not see the include. Positive control, in the same test: with
    the same `HOME` and `XDG_CONFIG_HOME` and no other git variable set,
    `git -C <repo> remote get-url --push --all origin` prints
    `https://github.com/other/widget.git`. If that control does not hold, the test reports
    `inconclusive:`.
  - [ ] A unit test in `libs/merge-core/topology.rs` maps every accepted URL in the first
    criterion above to the normalised value `acme/widget`, and every refused URL in the criteria
    above to its R50 step.
  - [ ] Across every topology scenario in §5 (S-TOPO-1 … S-TOPO-60), stderr contains neither `://`
    nor `@`.

- **R51.** After every remote passes R50, the tool SHALL classify the set of remotes as exactly
  one of these three shapes, and SHALL refuse `remote-shape-unrecognised` on a set that is none of
  them:
  (a) **CASE 1** — no remote;
  (b) **CASE 2** — exactly one remote, whatever its name. The truth remote and the push remote are
  that remote. In a repository whose `main` declares the fork shape (R53), (a) and (b) are not
  accepted: R53 refuses them, as `remote-not-canonical` where the one remote carries the
  canonical-role name (R54) and names another repository than the declaration's `canonical`, and
  otherwise as `remote-fork-required`, whatever the one remote's name;
  (c) **CASE 2-fork** — exactly two remotes, one named exactly the fork-role name and the other
  exactly the canonical-role name, as R54 resolves them (`origin` and `upstream` where the clone
  overrides neither), whose normalised `owner/repo`s have the same `<repo>` and different
  `<owner>`s. The truth remote is the canonical-role remote; the push remote is the fork-role
  remote. In a declaring repository, (c) stands only where the canonical-role remote names the
  declaration's `canonical` repository; otherwise R53 refuses `remote-not-canonical`.
  Names are compared as bytes. Classification SHALL read no config key other than those R11, R50
  and R54 name — in particular neither `branch.<name>.remote` nor `remote.pushDefault` — and SHALL
  NOT contact the network. R53's declaration is a tree entry, not a config key. In a repository
  that does not declare, GitHub's fork/parent relation is therefore not established by the tool,
  and R52's `gh api` identity check is the step that establishes it. In one that declares, R53
  fixes offline which repository is canonical, from the repository's own commit (F18). R52's
  check still establishes that the fork-role remote is GitHub's fork of it. A
  `remote-shape-unrecognised` message names every remote and its normalised `owner/repo`, in
  ascending byte order of name. It says that the one accepted shape with more than one remote is
  the fork-role remote plus the canonical-role remote, naming both role names and whether each is
  the default or the clone's override (R54), and that a repository reached over several
  transports keeps one remote. The library returns CASE 1; CASE 2 with the truth remote's name and
  its normalised `owner/repo`; or CASE 2-fork with both remotes' names, their roles and their
  normalised `owner/repo`s (§6). *Anchors: F16; F17, which narrows (a) and (b) to repositories
  that do not declare the fork shape, for the reasons on R53; F18, which narrows (c) in a
  declaring repository to a canonical-role remote that names the canonical repository; F21 —
  Peter's 2026-10-31 rulings: the GitHub standard names by default, and a per-clone override;
  `control-integrity` CI2 — a closed set, the rest denied; `P-SecurityLayered`, "A control is
  itself software, so it fails closed"; `#3410` body — which remote is truth is named
  deliberately, never by default — and here the remote's name fixes the role, under the names
  R54 resolves; `P-GuaranteeByMechanism` — the skill takes the names from the refusal's keyed
  lines (R12), which carry the names the tool classified on, so there is no second copy of the
  names for a check to reconcile; `V-Consistency`, the one-sentence reason (b) takes any name and
  (c) takes only the two role names: a single remote is the only candidate for both roles, so its
  name decides nothing, while in the fork the names are what assign the roles; `V-Simplicity`.
  Note (2026-10-31): `#4478` item (5), "classify the fork two-remote shape (origin=fork, upstream)
  instead of refusing it", is what (c) does under F21's names; it does not make the tool land on
  GitHub, and F16's by-hand landing stands.
  Rejected: Puck's role derivation (F16, a proposal) — truth from `branch.main.remote`, push from
  `remote.pushDefault`. It gives one role two sources: the remote's name, which the skill uses,
  and a config key that can disagree with it. Either the skill re-derives the roles or something
  has to check for drift. A tracking-based truth can name a remote other than the one intended (`#3409`).
  `remote.pushDefault` is an operator habit that can be set at the global level (the 5039 LOW
  note on `local_config` in `libs/merge-core/topology.rs` names it), and R11's reconciliation
  reads the local level only. And R52 fetches, pushes and mirrors with explicit remote names, so
  neither key decides anything the procedure does. Kept from the proposal: offline
  classification, and the `gh api` check as a procedure step. Rejected: accept any two names and
  take their roles from somewhere else, such as which owner differs from the declaration's
  `canonical`. Only a declaring repository has a `canonical` to compare, and the names are the
  one role source the skill can read from the refusal. Rejected (Peter, 2026-10-31, superseding
  his own choice of 2026-09-15): the fixed names `origin` for the canonical repository and `fork`
  for the holding place for work (`#3598` activity 5315, Puck's note of Peter's convention,
  2026-09-15). Peter reversed it to the GitHub standard, `origin` the fork and `upstream` the
  canonical repository, which `gh repo fork --remote` produces (activity 9599; the option text
  was Puck's), and ruled that the names are configuration: *"its easier to have a standard if you
  want people to use it, the fact we need to rebuild is a problem, repo names should be config"*
  (activity 9601) and *"ie we standarize on githubs but if i want to change it for me in a repo to
  be different i can"* (activity 9604). Under the 2026-09-15 names, the `gh repo fork --remote`
  layout refused offline as `remote-shape-unrecognised`. It is now the default shape, and the
  2026-09-15 names are an override (R54). Rejected (Peter, 2026-10-28, `#3598` activity 9056):
  the same-repository collapse, which accepted several remotes naming one repository as CASE 2
  when one was `origin`, the others being aliases. Its only consumer was one two-remote
  shape, gone since 2026-10-28 (`#3409`); the reasons are in §1.3. The choice of a truth remote
  among several went with it, and so did choosing one by sort order when none is `origin`, which
  was already rejected as a default that `#3410` rules out. Rejected: accept the fork shape with
  an extra transport (three remotes, such as `origin`, `upstream` and `ssh_upstream`) — no
  measured instance; `V-Simplicity`; the case is self-announcing, because the refusal names every
  remote (`P-Defer` DF1).
  Superseded (amended 2026-10-31): (c) as "exactly two remotes, named exactly `origin` and `fork`
  … The truth remote is `origin`; the push remote is `fork`" — Peter's 2026-09-15 naming, reversed
  on 2026-10-31 and made configuration per clone (F21).*
  - [ ] `origin` = `https://github.com/acme/widget.git` and `ssh_origin` =
    `git@github.com:acme/widget.git` (the two-transport shape of 2026-08-21): `land` and `delete-branch` each
    exit 1 `remote-shape-unrecognised`; the message contains `origin`, `ssh_origin` and
    `acme/widget`; no stderr line begins `truth:`; nothing is modified.
  - [ ] `origin` = `https://github.com/Acme/Widget` and `mirror` =
    `git@github.com:acme/widget.git/`: exit 1 `remote-shape-unrecognised`; the message contains
    `origin`, `mirror` and `acme/widget`, and does not contain `Acme/Widget`.
  - [ ] `left` and `right`, both `https://github.com/acme/widget.git`, and no `origin`: exit 1
    `remote-shape-unrecognised`; the message contains `left`, `right` and `acme/widget`.
  - [ ] `upstream` = `git@github.com:acme/widget.git` and `origin` =
    `https://github.com/acme/widget.git` (the role names, one repository): exit 1
    `remote-shape-unrecognised`, not `remote-fork-unbuilt`; the message contains `origin`,
    `upstream` and `acme/widget`.
  - [ ] One remote named `upstream` = `https://github.com/acme/widget.git`, in a repository whose
    `main` tree has no `.puck-merge.toml`: exit 1 `remote-case-unbuilt`, with stderr lines 2–3
    `truth: upstream acme/widget` and `push: upstream acme/widget`. The same remote with
    `main` declaring the fork shape with `canonical = "acme/widget"` (R53) exits 1
    `remote-fork-required`, and no stderr line begins `truth:`.
  - [ ] `upstream` = `git@github.com:acme/widget.git` and `origin` =
    `git@github.com:peter/widget.git`, no override: `land`, `delete-branch` and
    `delete-worktree` each exit 1 `remote-fork-unbuilt`, with stderr lines 2–3
    `truth: upstream acme/widget` and `push: origin peter/widget`.
  - [ ] `upstream` = `https://github.com/acme/widget.git` and `origin` =
    `git@github.com:Peter/Widget.git`: exit 1 `remote-fork-unbuilt`; stderr line 3 is
    `push: origin peter/widget`.
  - [ ] Each of these sets, with no override, exits 1 `remote-shape-unrecognised`, with every
    remote's name in the message and the message containing `origin` and `upstream` as the
    expected role names: `upstream` → `acme/widget` with `origin` → `peter/gadget`; `Upstream` →
    `acme/widget` with `origin` → `peter/widget`; `upstream` → `acme/widget` with `origins` →
    `peter/widget`; `upstream` → `acme/widget`, `origin` → `peter/widget` and `ssh_upstream` →
    `acme/widget`; `origin` → `acme/widget` with `fork` → `peter/widget` (the 2026-09-15 names).
  - [ ] `upstream` = `git@github.com:peter/widget.git` and `origin` =
    `git@github.com:acme/widget.git` (the roles swapped), in a repository whose `main` holds no
    `.puck-merge.toml`: exit 1 `remote-fork-unbuilt`, with `truth: upstream peter/widget` and
    `push: origin acme/widget`. Without a declaration the tool cannot see which repository is the
    parent. R52's identity check is the step that refuses this set (§3, residual (1)), and in a
    declaring repository R53 refuses it (S-TOPO-43). The same holds, with the same two lines'
    names exchanged, for `upstream` = `acme/widget` and `origin` = `peter/widget` under the
    override `puck-roles.fork = upstream` and `puck-roles.canonical = origin` (R54).
  - [ ] The fork fixture of the sixth criterion, with `git config branch.main.remote origin` and
    `git config remote.pushDefault upstream` added: stderr is byte-identical to the same fixture's
    stderr without them.

- **R52.** The merge skill SHALL carry the by-hand procedure for `remote-fork-unbuilt` as a block
  `<case-2-fork-procedure>` in `plugin-public/skills/merge/references/case-2-github.md`, placed
  after `</case-2-procedure>`, and `plugin-public/skills/merge/SKILL.md` SHALL route the
  identifier to it. The block SHALL be the sequence measured in the two fork landings (`#3598`
  body, *MEASURED PROCEDURE*, relayed). In it, `<truth>` and `<fork>` stand for the `owner/repo`
  on the refusal's `truth:` and `push:` lines, and `<fork-owner>` for `<fork>`'s owner.
  `<canonical-remote>` and `<fork-remote>` stand for the remote names on those two lines, read as
  R12 says to read them: the canonical-role and fork-role remotes R54 resolved (`upstream` and
  `origin` where the clone overrides neither). The block writes no remote name literally. Its
  steps, in this order:
  (1) the URL check below for both remotes, and then CASE 2's preflight (step 1 of
  `<case-2-procedure>`), with `<remote>` read as `<canonical-remote>` and `<owner/repo>` as
  `<truth>`. The check is stated in the block itself rather than inherited, because
  `<case-2-procedure>` carries its own check ahead of its step 1. It runs for `<canonical-remote>`
  against the `truth:` line, with `git -C <repo> ls-remote --get-url <canonical-remote>` and
  `git -C <repo> remote get-url --push --all <canonical-remote>`, and for `<fork-remote>` against
  the `push:` line, with `git -C <repo> ls-remote --get-url <fork-remote>` and
  `git -C <repo> remote get-url --push --all <fork-remote>`. The third command runs once, and its
  rule is applied to each of the two remotes, against
  `git -C <repo> config --get remote.<canonical-remote>.url` and
  `git -C <repo> config --get remote.<fork-remote>.url`. The block writes the STOP rule out beside
  the commands, for the reason it writes the commands out. `<base>` is bound after the check, as
  `<case-2-procedure>` binds it with `<remote>` read as `<canonical-remote>` and `<owner/repo>` as
  `<truth>`, and the block says so, because it does not inherit the region of that procedure that
  binds `<base>`, and one of that region's two reads (`gh repo view`) contacts the network. The
  block writes the preflight's fetch out, as `git -C <repo> fetch <canonical-remote> --prune`,
  after the check, so that the check's place before the first contact can be read from the block.
  The preflight's ahead-and-behind check names `refs/remotes/<canonical-remote>/<base>` explicitly
  — after the fetch, `git -C <repo> rev-parse refs/heads/<base>` equals
  `git -C <repo> rev-parse refs/remotes/<canonical-remote>/<base>` — rather than reading the
  tracking ref, because in this shape the trunk may track `<fork-remote>`. Every ref the block
  names is written in full (`refs/heads/…`, `refs/remotes/…`), because a remote whose name is also
  a ref namespace, such as `heads`, makes the short form `<remote>/<base>` resolve to a local
  branch (measured by Warden, round 4, 2026-10-31, git 2.54.0; inherited), and every check that
  compares the two would then compare a branch with itself;
  (2) **the identity check, before the squash and before any push**: `gh api repos/<fork>`
  reports `fork` true and a `parent.full_name` equal to `<truth>`, compared case-insensitively,
  and `gh api repos/<truth>` reports `fork` false. Any other answer, a non-zero exit included, is
  a STOP;
  (3) CASE 2's message and squash (steps 2 and 3), with two differences the block writes out: a
  branch holding more than one delivery is a STOP, never landed as-is, and once the pull request
  exists a fix goes through the fold region below, never as a later commit on top. Then STOP unless
  `git -C <repo> rev-list --count refs/heads/<base>..refs/heads/<branch>` prints `1`;
  (4) the push, `git -C <repo> push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>`;
  (5) the PR, `gh pr create -R <truth> --base <base> --head <fork-owner>:<branch> --title "<subject>" --body-file <file>`,
  addressed by its number from then on — never by `gh pr view <branch>`, which does not resolve a
  cross-repository head reliably;
  (6) the merge, `gh pr merge <PR#> -R <truth> --rebase --match-head-commit <sha>`, with no
  `--delete-branch`;
  (7) the mirror: CASE 2's step 5 against `<canonical-remote>` —
  `fetch <canonical-remote> --prune`, `merge --ff-only refs/remotes/<canonical-remote>/<base>`,
  and the identity assertion of `<base>` against `refs/remotes/<canonical-remote>/<base>` — run
  from a session rooted in the primary checkout, because a worktree-isolated session's fence
  refuses commands aimed at the primary checkout. That session compares the re-read below against the
  `truth:` line of the refusal the procedure started from, which the operator or dispatching lead
  hands it with the remote names; a session holding none must STOP and hand back;
  (8) the teardown, after the merge: CASE 2's step 6 predicate as
  `git -C <repo> cherry refs/remotes/<canonical-remote>/<base> refs/heads/<branch>`. A `+` line in
  its output, or a non-zero exit, is a STOP and nothing is removed, because a failed `cherry` prints
  nothing and reads as clean. Then `git -C <repo> worktree remove <wt>`, where `<wt>` is the worktree
  holding `<branch>`, then `git -C <repo> branch -D <branch>`, then
  `git -C <repo> push <fork-remote> --delete refs/heads/<branch>`. No branch is deleted on
  `<canonical-remote>`, because no step created one there.
  The block SHALL state, as a line of its own before step (1), `Work branches live on the fork and
  never on the canonical repository.` No step in it creates, pushes or deletes a branch on
  `<canonical-remote>`. The only write it makes to `<truth>` is step (6)'s merge. Both names are
  safe to pass to git as arguments: R51 (c) accepts only remotes whose names equal the role names,
  and a role name is a default or an override inside R54's name class, which begins with an
  alphanumeric, so neither can be read as an option. Every push names its destination with a full
  refspec, so that no `remote.<fork-remote>.push` entry can redirect or force it: with
  `refs/heads/<branch>:refs/heads/<branch>` written out, plain and `+` config entries both failed
  to redirect, and a non-fast-forward push was rejected (Warden, round 4, measurement M4; with the
  short form `<branch>`, the same entries retargeted the push and forced it, M1–M3; inherited).
  Before step (4), and again in the fold region below before its push, the procedure
  STOPs if `<branch>` is byte-equal to `main` or to `<base>`.
  **The re-read before each contact.** Immediately before every command in the block that
  contacts a remote, the block runs `git -C <P> ls-remote --get-url <R>` and then
  `git -C <P> remote get-url --push --all <R>` again, where `<R>` is the remote that command names
  and `<P>` the `-C` path it runs with. Those commands are step (1)'s fetch, step (4)'s push,
  step (7)'s fetch and step (8)'s delete, and in the fold region (d)'s lease read, (e)'s fetch and
  (g)'s force-push. Each of the two must print exactly one line, and that line's
  URL, normalised as R50 normalises it, must equal the `owner/repo` on the `truth:` line for
  `<canonical-remote>` and on the `push:` line for `<fork-remote>`. Anything else is a STOP. The
  block states that rule once, in a line naming the re-read. It writes the re-read out at every
  contact, as the last two lines of one fenced code block; then the one line
  `Both outputs must match the refusal; anything else is a STOP. Then run:`; then the contact, as the
  first line of the next fenced code block, with nothing else between them but blank lines. So the
  re-read and the contact are two calls, and the comparison falls between them. A line of the block
  holds at most one contact. Step (1)'s check writes its `<canonical-remote>` pair last and its STOP
  rule above its fence, so that the pair is also its fetch's re-read. The `gh` calls get no
  re-read: each names its repository itself, as `-R <truth>` or `repos/<…>`, so git's remote
  resolution never reaches them.
  **The commands the block may run.** The block writes only the commands the allowlist criterion
  below enumerates, each written out whole, and it writes no other command, not even to forbid
  it. Steps (1) and (3) also run CASE 2's commands by reference, and of those only `gh` reads reach
  the network, each naming its repository. A sentence that forbade a command by writing it would fail that criterion, so the block's
  prohibitions are this requirement's, as the fold region's ban on the merge tool is. A command in
  prose is a code span holding the whole command, and the block uses the words `git` and `gh`, in
  any case, only to begin a command. A command that contacts a remote appears only as a line of a
  fenced code block under its re-read; prose names it by its step, never by its text, because a
  line holding a contact must open the fenced block that follows its re-read. The steps above write
  their contacts inline only to state them here.
  **Folding a fix into the pull request's commit.** The block SHALL carry, after step (5), the
  guidance for a fix that arrives while the pull request is open, from review or from CI, delimited
  by a line `<fold-a-fix>` and a line `</fold-a-fix>`. Every fix, approved or not, is folded into
  the pull request's one commit (F23), and goes through the region's checks before anything is
  pushed. Whether that commit was approved is a judgement the operator or dispatching lead supplies,
  as it supplies the message file. The procedure does not compute it and does not branch on it, and
  its report names the answer it was given. In the region, `<wt>` is the linked worktree holding
  `<branch>` (§4), which is the directory `<case-2-procedure>` writes `<worktree>`, found from
  `git -C <repo> worktree list --porcelain` as that procedure's preflight finds it. The region
  states the equivalence in a line naming both `<wt>` and `<worktree>`, before its first
  `git -C <wt>` command, because the block writes §4's `<wt>` where the file's other procedure
  writes `<worktree>`. Every command in the region that changes the local branch runs with
  `-C <wt>`, never `-C <repo>`: `<repo>` is the primary checkout, whose HEAD is the trunk that
  step (7) fast-forwards. `<delivery-sha>` is the pull request's commit. The operator or dispatching
  lead supplies it with the approval answer, and the region's report names it. On a branch where
  nothing was integrated, it is `<old-tip>`.
  The region runs in this order and in one session:
  (a) STOP unless `git -C <wt> symbolic-ref HEAD` prints `refs/heads/<branch>`. Then record
  `<old-tip>`, the output of `git -C <repo> rev-parse refs/heads/<branch>`, before anything changes
  the branch;
  (b) take `<truth>`, `<fork>`, `<canonical-remote>` and `<fork-remote>` from a
  `remote-fork-unbuilt` refusal printed in this session. Where the session holds none, STOP and
  hand back: the operator or dispatching lead supplies the refusal, from the original call that
  produced it, and the region begins again from (a). The region runs no verb of the merge tool
  to obtain one, a read or a probe included. A refusal in the session that is any other
  identifier is no source for these values, and is a STOP. Then run step (1)'s URL
  check for both remotes and step (2)'s identity check, both
  again and both written out in this region: the URL check's three commands, the two
  `config --get remote.<…>.url` reads its third command's rule compares against, and its STOP
  rule, then both `gh api` reads. Then STOP if `<branch>` is byte-equal to `main` or to `<base>`;
  (c) is retired with F23, and the other letters stay, because §9, §11 and the criteria cite them;
  (d) the re-read, then read `<lease-sha>` from
  `git -C <repo> ls-remote --exit-code <fork-remote> refs/heads/<branch>`,
  as the first field of the one line whose second field is byte-equal to `refs/heads/<branch>`.
  A non-zero exit, or any number of such lines other than one, is a STOP. `ls-remote` matches its
  pattern against the tail of a ref name, so a fork ref such as `refs/heads/x/refs/heads/<branch>`
  prints a line too (Warden, round 5, M-D, 2026-10-31, git 2.54.0; inherited);
  (e) `git -C <repo> merge-base --is-ancestor <lease-sha> <old-tip>` must exit 0. Any other exit
  is a STOP and a hand-back: the fork's branch holds a commit the local branch never had, such as
  a reviewer's suggested change, and folding would remove it. Nothing has changed the local
  branch yet. The way back into the region integrates the fork's commit into `<branch>` in `<wt>`:
  the re-read with `-C <wt>`, then `git -C <wt> fetch <fork-remote> refs/heads/<branch>`, then
  `git -C <wt> merge --ff-only <lease-sha>`, and then a restart from (a). A non-zero exit of
  either is a STOP and a hand-back. Never push past it. Then
  `git -C <repo> merge-base --is-ancestor <delivery-sha> <old-tip>` must exit 0, and any other exit
  is a STOP: a `<delivery-sha>` the branch does not hold would carry the branch onto another base;
  (f) `git -C <wt> reset --soft <delivery-sha>` moves anything integrated after the delivery into
  `<wt>`'s index beside the fix, and changes nothing on a branch that holds only the delivery. Then
  `git -C <wt> commit --fixup <delivery-sha>` commits what is staged. Then
  STOP unless `git -C <wt> status --porcelain --untracked-files=no` prints nothing. Then
  `git -C <wt> rebase --autosquash <delivery-sha>^`, which keeps the delivery's parent: the
  rebase's upstream is never `<base>`. Then STOP unless
  `git -C <wt> rev-list --count <delivery-sha>^..HEAD` prints `1`. Then the repository's gate runs
  from `<wt>`, as CASE 2's preflight runs it from `<worktree>`, and a red gate is a STOP;
  (g) the re-read, then the one force-push the block permits,
  `git -C <repo> push --force-with-lease=refs/heads/<branch>:<lease-sha> <fork-remote> refs/heads/<branch>:refs/heads/<branch>`.
  A push rejected on its lease, `stale info` included, is a STOP: the region reads no lease again
  before the way back, and the restart from (a) reads it afresh at (d).
  **The way back.** If the region STOPs, or is abandoned, after (f) has begun, `<branch>` is
  returned to `<old-tip>` in `<wt>`. That includes a STOP at the status read, a rebase stopped on a
  conflict, a STOP at the count read, a red gate, a STOP at (g)'s re-read and a push rejected on its
  lease. The steps run in
  this order. `git -C <wt> rev-parse --git-path rebase-merge` prints a path; where a
  directory exists at that path, a rebase is in progress, and `git -C <wt> rebase --abort` runs
  first. Where
  none exists, no rebase is in progress and the abort is skipped; that absence is not a STOP.
  Then STOP unless `git -C <wt> symbolic-ref HEAD` prints `refs/heads/<branch>`. Then STOP and
  hand back unless `git -C <wt> status --porcelain --untracked-files=no` prints nothing; whether
  the edits are stashed or committed is the operator's call. Then
  `git -C <wt> reset --hard <old-tip>`. The reset removes the fix's commit from the branch, so the
  fix is made again before the region restarts from (a).
  Nothing in the block force-pushes `<canonical-remote>`, and nothing pushes `main` or `<base>` to
  any remote. The prohibition on the merge tool in the region is this requirement's and its
  criterion's, and the region does not state it: no line of the region names `puck merge`,
  `delete-branch` or `delete-worktree`, so a line that stated the ban in those words would fail
  the check that enforces it. The region carries the STOP and the hand-back instead.
  **The URL check.** `<case-2-procedure>` SHALL carry, before its first command that contacts a
  remote (`ls-remote --exit-code`), the check that git resolves `<remote>` to the repository the
  refusal named. It runs three commands: `git -C <repo> ls-remote --get-url <remote>`,
  `git -C <repo> remote get-url --push --all <remote>` and
  `git -C <repo> config --show-origin --get-regexp 'insteadof|pushurl'`. Each of the first two
  must print exactly one line, and that line's URL, normalised as R50 normalises it, must equal
  the `owner/repo` on the `truth:` line. The third must print no line whose key is
  `remote.<remote>.pushurl`, and no line whose key ends `.insteadof` or `.pushinsteadof` and
  whose value is a byte prefix of the remote's configured URL, which
  `git -C <repo> config --get remote.<remote>.url` prints. That read is part of the third
  command's rule, not a fourth check. An empty value is a prefix of every URL; git prints it as
  the key followed by a space and nothing else. git prints the keys in lowercase, which is the
  spelling this rule uses. The third command exiting 1 with no output is the pass: it means no
  such key exists, and it is the one non-zero exit in this procedure that is not a STOP.
  Anything else is a STOP: a URL outside R50's grammar, a second line, another `owner/repo`, or a
  line of the third command's output that the rule names. A STOP report names, for each such
  line, the file in its origin field and the key's last segment (`insteadof`, `pushinsteadof` or
  `pushurl`). It quotes no other byte of the line, because the key's `<base>` and the value are
  URL bytes (R50's output rule). The third command detects no wrong repository that the first two
  miss: git applies a rewrite from every file it reads, its compiled-in system file included, so
  the first two already resolve through it. It adds two things. One is the file that holds the
  entry, which R50 (d)'s message cannot name for a file libgit2 does not read. The other is a
  refusal: R50 (b) and (d) applied over git's range, so a `pushurl`, or a rewrite that leaves
  the same repository, stops here as the tool stops it wherever the tool can see it. Measured
  2026-10-31 with git 2.54.0: three `-c` entries, one for each key, were each listed with the
  origin field first, the key in lowercase, and the `<base>` inside the key; with no matching key
  the command exited 1 and printed nothing. The empty-value rendering is Warden's measurement
  (round 3, 2026-10-31; inherited). The first two commands are both needed.
  Measured 2026-10-28 with git 2.54.0: a `pushInsteadOf`
  rewrite and a `pushurl` each left `ls-remote --get-url` printing the configured URL, and only
  `remote get-url --push --all` printed where a push goes. Neither command contacts the remote:
  git-ls-remote(1) says `--get-url` exits "without talking to the remote", and git-remote(1)
  describes `get-url` as reading configuration (git 2.54.0 man pages, read 2026-10-28).
  `git config` contacts no remote: with `GIT_TRACE_PACKET=1`, the third command emitted no
  packet-trace line, against 38 from an `ls-remote --exit-code` to a `file://` remote as the
  positive control (Warden, round 3, 2026-10-31; inherited, not re-run here).
  The block's report on success SHALL quote three outputs verbatim: the output of
  `gh api repos/<fork> --jq '.parent.full_name'`, the refusal's `declaration:` line, and the
  refusal's first line, which says whether each role name is the default or the clone's
  override (R12, R54), so a swapping override is visible to the lead who reads the report.

  The block SHALL also carry the guidance that a pull request already open from a branch of
  `<truth>` moves to the fork by being closed with a pointer and replaced by a new PR from the
  fork, rather than by a force-push that keeps it. The branch that pull request was opened from
  stays on `<truth>`, and the procedure names it in its report for the operator rather than
  deleting it.
  `SKILL.md` SHALL route `remote-fork-required`, `remote-not-canonical` and
  `merge-declaration-invalid` (R53), `remote-roles-invalid` (R54), and `git-env-unsupported`
  (R11), to a STOP and a hand-back, never to `<case-2-procedure>` or `<case-2-fork-procedure>`.
  The remedy it names for `remote-fork-required` is the two-remote shape under the role names the
  refusal states: by default, `gh repo fork --remote`, or the clone's `origin` renamed to
  `upstream` and the fork added as `origin`. For `remote-not-canonical` it is the canonical-role
  remote set to the canonical repository's URL, a role override corrected (R54), or a corrected
  `canonical` landed on `main`. For `remote-roles-invalid` it is the override corrected or
  removed with `git config --local`. For `merge-declaration-invalid` it is a corrected
  `.puck-merge.toml` landed on `main`. For
  `git-env-unsupported` it is a session whose environment does not carry the variables named. It
  never names unsetting them for the one `puck merge` call, because the procedure's own git
  commands would still read them. `SKILL.md` SHALL also say, inside its `<topology>` block, that
  in a repository with a remote, `trunk-missing` means the local `main` that R53 reads the
  declaration from is absent, and that the refusal's second line is then
  `truth: <remote> <owner/repo>` (R53 (1)). The route it names takes `<remote>` and
  `<owner/repo>` from that line, as R12 says to read it, and runs in this order: the URL check as
  `<case-2-procedure>` carries it, for `<remote>` against the `truth:` line. Its three commands
  (`ls-remote --get-url <remote>`, `remote get-url --push --all <remote>` and
  `config --show-origin --get-regexp 'insteadof|pushurl'`), the URL read the third command's
  rule compares against (`config --get remote.<remote>.url`), each as `git -C <repo> …`, and
  the STOP rule itself are written out inside `<topology>`; then
  `git -C <repo> fetch <remote>`; then `git -C <repo> branch main refs/remotes/<remote>/main`, where
  `refs/remotes/<remote>/main` exists after the fetch. A STOP of the check, a refusal with no `truth:` line,
  or a missing `refs/remotes/<remote>/main` is a hand-back. It names no other way to create a `main`. *Anchors:
  F16 — Peter's scope ruling names each element; F17 — Peter's direction, no direct PRs or branches on the main repository;
  `#3598` body, the measured sequence and its findings (the fence on the mirror step, `gh pr view`
  on a cross-repository head, the reopen over force-push on PR 104), whose step 8 reads "There is
  no branch on origin to delete, which is the point of the workflow"; `V-Consistency`
  — `<case-2-procedure>` already takes `<remote>` and `<owner/repo>` from the refusal, so the fork
  block takes `<truth>` and `<fork>` the same way; `CLAUDE.md`, "A plugin-shipped agent or skill
  must be SELF-CONTAINED" — the skill ships in `plugin-public/` and installs into every
  repository; `P-GuaranteeByMechanism` — the procedure is prose by Peter's ruling, so what can be
  computed about it, that the text says what was measured, is a standing check (§7);
  `P-PreserveDecisionSpace` — the skill states topology facts this amendment changes, so its
  copies are reconciled with a firing trigger (§11). Rejected: a separate reference file for the
  fork. Steps 1–3 and the mirror and teardown predicates are CASE 2's, and a second copy of them
  would drift; the block states only what differs. Rejected: the owner names the measured landings
  hard-coded into their commands — one operator's account names in a plugin-shipped file, when the
  refusal already carries the values. The remote names come from the same lines, for the same
  reason (F21): a clone may override them (R54), so a literal name in the block would be wrong in
  that clone, and the refusal already carries the names the tool classified on. Rejected: write
  the default names `origin` and `upstream` literally — they hold only where the clone overrides
  neither. Superseded (amended 2026-10-31): "The remote names `origin` and `fork` are written
  literally, because R51 guarantees them" — R51 no longer fixes the names (F21). Rejected: delete
  the closed pull request's branch on `<truth>` as a step of the reopen guidance
  (`git push <canonical-remote> --delete`, or the API's ref delete). That is a
  destructive write to the canonical repository. No measured landing ran it: `#3598` records PR
  104 closed and replaced by PR 106, and says nothing about its branch. Its predicate would be
  that the content moved to the fork, and nothing measured establishes it. The procedure takes no
  authority over `<truth>`'s refs beyond the merge (`P-LeastAuthority`), and the leftover branch
  is named in every report that meets one, so it cannot be missed. Rejected: let
  `remote-fork-required` fall through to `<case-2-procedure>` with a warning. That procedure pushes
  to the one remote, the canonical repository, which is the act F17 forbids. A warning the reader can proceed past is the
  convention `P-GuaranteeByMechanism` rules out. F18 adds `remote-not-canonical` to the
  STOP routes, for the reason `remote-fork-required` has one. F19 adds the following. The URL check (9083 M1
  fix (2)) is the one layer that sees what R50 cannot (§3, residual (2)). It runs git's own
  resolver. It sits before the first command that contacts a remote, so that nothing is
  contacted until git's answer has been compared with the refusal's (`V-Security`, "Security is
  default-on, never opt-in"). In `<case-2-procedure>` that command is
  the `ls-remote --exit-code` before step 1, so the check sits there rather than in step 1 as
  Puck's disposition worded it. `remote get-url --push --all` is the author's addition beyond
  that disposition, on the measurement above: `ls-remote --get-url` alone leaves the push target
  unchecked, and step (4) pushes. The push allowlist (Warden's Low on R52) replaces a regular
  expression that `git push --repo=origin <branch>`, `push "origin"` and `push $REMOTE` all
  passed. That expression was a deny-list (`control-integrity` CI2), and the block needs exactly
  three push forms, all to `<fork-remote>` with a full refspec: step (4)'s, step (8)'s delete, and the fold's lease push (F21 moved them from a literal `fork`; F22 added the third; superseded: "exactly two push forms"). The three quoted outputs in the
  report (Warden's Low; the `declaration:` line is the author's addition; the first line is
  Warden's round-4 F4) make an identity check that was skipped, a declaration that was not found,
  and a swapping role override visible to the lead who reads the report (`V-Observability`). ⚠ Their criteria check
  that the instruction is written, never that a report carries it, and nothing reads a report.
  This is a named residual, as §3's for the identity check is. The `trunk-missing` route (9083
  M3) exists because a CASE 2 clone with no local `main` reached the procedure before R53, and
  now refuses first. The CASE 1 text says `trunk-missing` "is a repository fix", so an agent
  would create a `main`. Mirroring the truth remote's `main` keeps the local trunk a copy of truth, F6's
  `main` and nothing derived. Rejected: route `git-env-unsupported` to a re-run under `env -u`.
  The tool would then classify a configuration that the procedure's later git calls do not read
  (`P-CheckCoversTheClaim`, key parity). F20 adds the following. The third command of the URL
  check (Warden's A) names the file a rewrite or `pushurl` sits in, including the system file git
  compiles in, which the tool cannot read. Its STOP rule is R50 (b) and (d), not "any output",
  because a rewrite that matches no remote is harmless, and stopping on it on every machine that
  carries one would be friction that drives bypass (`V-Security`, "A control whose friction
  reliably drives bypass has failed as security"). Keying it on R50's own rule makes the by-hand
  check R50's predicate over git's range (`P-CheckCoversTheClaim`, key parity; `V-Consistency`).
  The report names the file and the key's last segment and nothing else, for the reason R50's
  output rule prints no URL byte. The `trunk-missing` route (Warden's B) fetched before anything
  had been compared, and the refusal carried no repository to compare with; R53 (1) now prints the
  `truth:` line, so the route runs the same check before its one contact (`V-Security`,
  "Security is default-on, never opt-in"). It takes `<remote>` from the line because R51 (b)
  lets CASE 2's one remote carry any name, so a literal `origin` would name a remote that may not
  exist (`V-Consistency`, as `<case-2-procedure>` takes `<remote>`). The route writes the check's
  commands out rather than pointing at `<case-2-procedure>`, the one exception to "the block
  states only what differs", because the route runs before either procedure is reached, and a
  pointer into a procedure the reader has not entered is the step most easily skipped. Rejected: make
  `trunk-missing` in a repository with a remote a hand-back with no route (Warden's other option
  for B). Puck's disposition chose the route (activity 9119). The fork block writes step (1)'s
  fetch out (Warden's C) because an ordering criterion keyed on a line the block does not contain
  is true whatever the order, and the only other fetch of the truth remote in the block is step (7)'s,
  after the identity check (`P-CheckCoversTheClaim`, positive control on a zero: an ordering
  check over a missing line reports a pass it never measured). The round-3 reviews of 2026-10-31
  (Cerberus M2, and Warden's Medium on the same point) found the rule pinned in
  `<case-2-procedure>` only. The fork block and the route could carry the commands without the
  rule and pass every criterion, so the by-hand control would run and decide nothing. The
  rule-presence criterion now covers all three copies, for the reason the commands are written
  out (`V-Consistency`, one shape across the three copies; `P-GuaranteeByMechanism`). The fold
  region added a fourth copy, and the same criterion covers it, keyed on the region's own lines
  so that step (1)'s copy cannot satisfy it (Warden's round-5 Low, Cerberus M1).
  The fold (Peter, 2026-10-31, `#4478` item (1), verbatim in its description: *"A fix to a
  delivery nobody has approved yet is folded into it before landing (fixup + autosquash +
  force-push to the PR/fork branch, --force-with-lease). A fix to an already-approved delivery
  stays its own task-numbered commit"*; and 2026-10-29, `#4429` activity 9274: *"there is a HUGE
  difference between forcepushing a PR and forcepushing to main. I don't care if you force push
  to the PR."*). It supersedes the blanket `--force` ban for one form, on one remote, for one
  branch (F22), and F23 supersedes the first quote's sentence on an approved delivery. **The trust argument.** Three bounds hold the one force-push, each against a
  measured way it went wrong (Warden, round 4, 2026-10-31, git 2.54.0; inherited). (i) *Where it
  goes.* The region runs step (1)'s URL check and step (2)'s identity check again, with the
  remote names from a refusal printed in that session, before the region's force-push. Without that, a `remote.<fork-remote>.url` or
  `insteadOf` change made after the first step (2) moved the fold's fetch and push together onto
  the canonical repository, and the lease, read from there, matched (M10); and step (4)'s push,
  sent for an approved fix with no re-check, created `refs/heads/<branch>` on the canonical
  repository (Warden, round 5, M-G). Immediately before each contact with a remote, in the region
  and in the block's own steps, the block reads that remote's two resolutions again, so a redirect
  made during the squash, the pull request's review, the fix's commit, the rebase or the hooks any
  of them runs is seen and STOPs. A config change made between that re-read and the contact it
  precedes is not seen; that interval is §3's residual (4).
  (ii) *Which ref.* Every push writes a full refspec, so a
  `remote.<fork-remote>.push` entry can neither redirect nor force it (M1–M4), and `<branch>` is
  never `main` or `<base>`. (iii) *What it may overwrite.* The lease is
  `refs/heads/<branch>:<lease-sha>`, git refuses the push unless the fork's branch still points
  at `<lease-sha>`, and `<lease-sha>` must be an ancestor of `<old-tip>`, the local branch as it
  stood before the fold. So the push overwrites only commits the local branch already held. A
  commit someone else pushed to the fork's branch, such as an accepted review suggestion, is not
  an ancestor of `<old-tip>`, and the fold STOPs instead of removing it (M7 measured fetch,
  rev-parse and lease removing exactly that commit). `<lease-sha>` is read with `ls-remote`,
  which asks the remote directly, because a narrowed fetch refspec leaves
  `refs/remotes/<fork-remote>/<branch>` unwritten (M8). Rejected: fetch, then `rev-parse` of the
  tracking ref, as the lease — the earlier draft of this amendment. It bounded only the gap
  between the read and the push, and its lease endorsed whatever the fetch had just brought in
  (M7). Rejected: the bare `--force-with-lease`, whose expected value is the remote-tracking ref,
  which any later fetch moves (git-push(1), inherited, not measured here). Rejected: `--force`,
  `-f` and a `+` refspec, which bound nothing; a `+<branch>` refspec overrode the lease (M6).
  Rejected: add `remote\..*\.push` to the third command's regexp as a further layer. The full
  refspec already neutralises the entry (M4), and a second layer whose marginal reduction is
  nil is breadth, not depth (`P-SecurityLayered`, the ceiling on count). The push targets
  `<fork-remote>` only: in a declaring repository that remote can never name the canonical
  repository (R53, the swap argument). Whether a delivery is approved is not computable by the
  tool (`#4478`: "a judgement input to the tool, like the message file"), so the procedure states
  the answer in its report (`V-Observability`) rather than checking it. **The region's order.**
  Every check and every STOP comes before the first step that changes the local branch, except
  five that can only follow it: the status read after the fixup, the count read and a red gate after
  the rebase, the re-read before (g)'s push, and a push rejected on its lease. Any other STOP leaves `<branch>` as
  it was, and the way back into the region is a restart, not a repair. A STOP that left the branch rewritten with no way back would hand the
  operator a branch the fork's copy has diverged from, and the shortest way out of that is a
  hand-typed `--force` that no check sees (`V-Security`, "A control whose friction reliably drives
  bypass has failed as security"; `control-integrity` CI5, widen the policy rather than step around
  the control). Each of the five reads a state the fixup or the rebase produced, so it can only
  run after them. A STOP at any of them leaves `<branch>` rewritten, and the region writes out the
  way back, which returns `<branch>` to `<old-tip>`. Rejected: the
  round-4 order, the fixup and autosquash before the re-checks. It kept the window shorter by the
  rebase, and left every STOP of the re-check, the lease read and the ancestor check with the
  local branch already rewritten (Warden, round 5: the pointer on the rebase before the checks,
  and the Low on the ancestor check's hand-back). **The re-read before each contact.** With the checks before
  the rebase only, the rebase and any conflict resolution, of unbounded length, sat between the
  check and the force-push, and the rebase runs the repository's `pre-rebase`, `post-checkout`,
  `post-commit` and `post-rewrite` hooks and any `core.hooksPath` code (Warden, round 6, R6-2).
  The lease does not cover a redirect made there: with `url.<canonical>.insteadOf = <fork>` set
  after (d), and the canonical repository holding `<branch>` at exactly `<lease-sha>`, as a reopen
  leftover would, the push was a forced update on the canonical repository (Warden, round 6,
  M-W1, 2026-10-31, git 2.54.0; inherited). After such a rewrite, both `ls-remote --get-url` and
  `remote get-url --push --all` printed the canonical path (M-B1, re-run in round 6; inherited),
  so the two commands discriminate it. The re-read runs those two only: the third command detects
  no wrong repository the first two miss (the URL check, above), and the identity check is a
  property of `<fork>`, which the re-read compares against. Peter ruled on 2026-10-31 (brain
  activity 9795, Puck's record, relayed) that the re-read applies to every remote contact in the
  block — step (4)'s push, step (7)'s mirror fetch, step (8)'s delete and the lease read — and not
  only to the region's pushes. Under a redirect set after step (1), step (4)'s exact push created
  `<branch>` on the canonical repository, step (8)'s exact delete removed the canonical
  repository's `<branch>`, and step (7)'s fetch followed the fork's `main` while the identity
  assertion passed, because both of its sides came from the redirected fetch (Warden, round 7,
  M3a–M3c, 2026-10-31, git 2.54.0; inherited). Step (1)'s fetch and (e)'s fetch are re-read too,
  because the rule is every contact, and a contact left out would be a difference with no
  one-sentence reason (`V-Consistency`: "if they differ, can I state why in one sentence?"). The
  re-read runs with the contact's own `-C`. With `extensions.worktreeConfig` set and a
  `remote.<r>.url` written to the linked worktree's own config,
  `git -C <wt> remote get-url --push --all <r>` printed two lines where `git -C <repo>` printed one
  (measured here, 2026-10-31, git 2.54.0, Apple Git-157, in a throwaway repository), so a re-read
  under another `-C` reads another configuration. The two re-read lines end one fenced block and the
  contact begins the next, with one fixed sentence between them, so no command runs between them. A
  gate run placed there, which CASE 2's preflight
  requires before a push, runs the repository's code with the window open (Warden, round 7, R7-3),
  so the region runs the gate before the re-read. Whether both outputs passed is the operator's
  reading; a run that sends both blocks as one call still contacts before it compares, and no text
  check can see how calls are batched (§3's residual (4)). Rejected: keep the re-read in the region only, and name steps (4), (7) and (8) as running
  on step (1)'s snapshot (Warden's other option for R7-2). Peter's ruling rejects it, and so does
  the reasoning the region already applies. Rejected: keep
  the checks before the rebase only, and name the residual in full, the window, its hooks and the
  redirect the lease does not cover, with the operator accepting it. The redirect is a violation
  that can be computed, so it is checked rather than recorded (`P-GuaranteeByMechanism`: "where a
  violation can be computed, enforce it"; "writing the convention down is not the smaller version
  of doing so"). **The command allowlist.** Peter ruled on 2026-10-31 (brain activity 9795,
  relayed) that the command criteria become one allowlist by command head over every line, fenced
  or prose. Rounds 5, 6 and 7 each found an unlisted shape that the forbidden-shape criteria
  passed: the approved fix's push with no re-check (round 5, R5-1), the way back's reset and fixup
  aimed at `<repo>` (round 6, R6-1), and in round 7 the (e) integration as
  `git -C <repo> merge FETCH_HEAD`, which moved local `main` onto the fork's branch, and a push or
  `--force` written inline in prose (R7-1, R7-5) (`control-integrity` CI2: "Each review round
  closes one more forbidden shape while a new unlisted shape keeps slipping through — the
  implicit-allow gap of a denylist"). Each permitted head lists the whole commands it may run,
  rather than permitting the head with any arguments, because a head with open arguments is a
  deny-list on its arguments: step (7) needs `merge --ff-only` on `<repo>`, and a `merge` head
  would pass `git -C <repo> merge FETCH_HEAD`; `gh api` takes its method from `-X`, and switches
  from `GET` to `POST` when `-f` adds a field (`gh api --help`, gh 2.103.3, read here 2026-10-31,
  not run against an API); and a read such as `rev-parse` followed by a redirection writes a
  file. A command's text ends at a
  backtick, or at `)`, `;`, `|` or `&` outside single quotes. So a command in a code span or inside
  `$(…)` is judged by itself, and a redirection or an extra argument on the same command is part
  of its text and fails the match. Backticks delimit rather than being deleted, because deleting
  them would join a command to the prose after its span. `git` and `gh` are matched in any case
  and after a `/` or `\`: on this machine's case-insensitive filesystem, `Git --version` and
  `GIT --version` each ran git (measured here, 2026-10-31). Each entry is marked for the fold
  region, outside it, or both, so a teardown command cannot sit in the region and the lease push
  cannot sit outside it. The cost, named: a prose use of the word git or gh, and a prohibition
  written as a command, each fail the check and are reworded. **Residual, named:** the check
  judges `git` and `gh` commands. A command run through another program, such as `eval` or `curl`
  to the GitHub API, is judged only where its text holds a `git` or `gh` occurrence, and otherwise
  only the block-wide `--force` ban reaches it. Rejected: the allowlist by head with open arguments
  that Warden's round-7 Domain Question 2 sketched, for the reason above. **The working tree.**
  `<repo>` is the primary checkout, so a command run with
  `-C <repo>` acts on that checkout's HEAD, the trunk, not on `<branch>`.
  `git -C <repo> reset --hard <old-tip>` moved local `main` to the feature tip, and
  `git -C <repo> commit --fixup HEAD`
  landed on `main` (Warden, round 6, M-R1 and M-R2, 2026-10-31, git 2.54.0; inherited). That is
  F17's outcome, a trunk that took a commit that never went through a fork, reached by the way
  back. So every command that changes the local branch runs in `<wt>`, and (a) STOPs unless
  `<wt>`'s HEAD is `refs/heads/<branch>`: a `<wt>` found from the worktree list proves a worktree
  exists, not that its HEAD is the branch being folded (`P-CheckCoversTheClaim`: "A lookup that
  resolves proves something exists under that key, never that it is the thing the key was meant
  to name; check identity on a hit"). The fence note on step (7) applies to every `git -C <repo>`
  line in the region as it does there. **The way back.** A reset run while a stopped rebase is in
  progress moved the detached HEAD to `<old-tip>` and left `refs/heads/<branch>` at the fixup
  commit with the rebase still in progress (Cerberus, round 6, M-A, measured; inherited), so the
  abort comes first. The HEAD check comes after the abort, because during the rebase HEAD is
  detached and `symbolic-ref HEAD` exits 128, so a check before the abort would STOP the case the
  way back exists for. The abort runs only where `rebase-merge` exists, because with no rebase in
  progress `rebase --abort` exits 128. Measured here, 2026-10-31, git 2.54.0 (Apple Git-157), in a
  throwaway repository with a linked worktree on `feat`: with a conflicted autosquash rebase
  stopped, `git -C <wt> rev-parse --git-path rebase-merge` printed an absolute path inside the
  worktree's registration directory, and the directory existed; `symbolic-ref HEAD` exited 128;
  `rebase --abort` exited 0 and left `refs/heads/feat` at the fixup tip, with `symbolic-ref HEAD`
  printing `refs/heads/feat`; `reset --hard <old-tip>` then moved `refs/heads/feat` to `<old-tip>`
  with `main` unchanged; `rebase --apply --autosquash` was refused ("--autosquash requires the
  merge backend"), so `rebase-apply` does not arise; and `rebase --abort` with no rebase in
  progress exited 128. A way back that does not return the branch is not a mitigation path
  (`V-Reversibility`: "Name a mitigation path before committing to a change"; "'We would figure
  it out' is not a named path"). **The re-entry
  after (e).** A commit on the fork's branch that the local branch never had is integrated, and
  the fold restarts from (a), because every fix is folded (F23; activity 9770). Rejected: abandon the fold and push the fix as its own
  commit — `#4478` item (1) gave that treatment to an approved delivery only, and F23 withdraws it. Rejected: force
  the push past the commit — it removes another party's work, which bound (iii) exists to stop.
  Rejected: give an approved fix its own region with its own copy of the checks — two copies of
  one check, which the four-copy rule-presence criterion would have to chase (`V-Consistency`).
  **The integration's commands.** The re-entry after (e) is written as commands in `<wt>`. A skill
  author left to supply them writes the fetch with the block's only other `-C`, `<repo>`, and
  `git -C <repo> merge FETCH_HEAD` moved local `main` to the fork's tip with exit 0 (Warden,
  round 7, R7-1, M1; inherited). `FETCH_HEAD` is per-worktree: the same merge with `-C <wt>` after
  a fetch in `<repo>` exited 128 (Warden, M1's control; inherited). The merge names `<lease-sha>`,
  never `FETCH_HEAD`, so it integrates the commit (d) read and (e) refused on, whichever fetch ran
  last (`P-CheckCoversTheClaim`: "A lookup that resolves proves something exists under that key,
  never that it is the thing the key was meant to name"). `--ff-only` makes a local branch that
  also diverged a STOP, rather than a merge commit inside the delivery. **`<delivery-sha>`.** (f)
  carried `<sha>` and "the same base" unbound since the third amendment, and the block already
  binds `<sha>` in step (6) to the pushed head, so the fixup target has its own name. A rebase
  onto `<base>` re-parented the delivery onto a moved trunk, and `rebase --autosquash` onto the
  delivery's parent kept it (Cerberus, round 7, M2, P2; inherited). Keeping the parent is §9's
  third-amendment lock: a rebase to catch the branch up with `main` is not a fold. The ancestor
  check keeps `<delivery-sha>^` on the branch. **The status reads.** `reset --hard` discarded an
  unstaged edit to a tracked file and kept an untracked file, and the rebase refused on the same
  unstaged edit (Warden, round 7, R7-4, M2; inherited). So the read after the fixup makes a dirty
  `<wt>` a STOP before the rebase can refuse on it, and the read in the way back hands the edits
  back rather than resetting over them. Both pass `--untracked-files=no`, where CASE 2's preflight
  reads untracked files too, because the reset keeps untracked files and the rebase does not
  refuse on them: the read covers what the reset can destroy (`P-CheckCoversTheClaim`, key
  parity). **A push rejected on its lease** is a STOP that runs the way back. Reading the lease
  again and pushing again removes the commit that moved the fork's branch, which bound (iii)
  exists to stop (Cerberus, round 7, M3); the restart reads the lease at (d) and meets (e).
  **One commit (F23).** A second commit on the branch would land as a second commit on `main`, since
  rebase-merge stays, so the two count reads make it a STOP before each push (`P-GuaranteeByMechanism`:
  "where a violation can be computed, enforce it"). Both are by-hand text; the layer that refuses is
  `#4526` item (2)'s required check (§8). `reset --soft <delivery-sha>` is what lets activity 9770
  and F23 both hold: a reviewer's integrated commit moves into the index and folds with the fix.
  Measured here, 2026-11-03, git 2.54.0 (Apple Git-157), throwaway repository, with
  `GIT_SEQUENCE_EDITOR=false`: on a branch of the delivery alone and on one of the delivery plus an
  integrated commit, every step exited 0, the count was `1`, the delivery's subject and parent were
  kept, and the tree held the fix and the integrated file. Cost, named: the reviewer's commit loses
  its own subject and authorship. Rejected: a count read alone, which turns 9770's restart into a
  dead end. Rejected: `reset --soft` and `commit -C` in place of the fixup and autosquash. It would
  drop the rebase and the way back's abort, and it departs from the form `#4478` item (1) names;
  this amendment reconciles and does not redesign. Rejected: a region that still branches on
  approval, against Peter's *"that agents don't get confused or have to make decisions if possible"*.
  The answer stays in the report (`V-Observability`) because `#4526` item (6) needs it.
  **The fixed sentence (Warden, round 8, M8-2; Cerberus, round 8, L-A).** A fenced block is the unit
  an agent copies into one call (Warden's inference), and the earlier criterion required the re-read
  and the contact in one block, so in that call the push had gone out before anything compared. The
  control has to precede what it guards (`P-TrustworthySignal`: "A verification signal means what it
  reports"). Rejected: keep one block and record the batching as an accepted residual, Warden's other
  option: the acceptance would be Peter's to sign, and the text can make the safe layout the only
  conforming one. **The teardown's order (Warden, round 8, M8-1)** is computable, so it is pinned, on
  commands as the allowlist reads them, so a prose mention cannot satisfy it
  (`P-GuaranteeByMechanism`). **The matcher (Warden, round 8, L8-1 to L8-3).** A `NAME=value` or
  `env` prefix re-aims a push the re-read does not see (`GIT_DIR`, `GIT_CONFIG_*`), so a command must
  stand at the start of its shell word. A dashed binary (`git-lfs`) is an occurrence, and fails. The
  compare is byte for byte, so a permitted text in capitals cannot pass the allowlist while
  escaping the contact rule.
  Superseded (amended 2026-10-31 a third time): the fenced-code ban on every line containing
  `--force`, and the push allowlist of two forms — they forbade the fold Peter ruled (F22;
  `control-integrity` CI2, the permitted set is widened by exactly one enumerated form, not
  opened).
  Superseded (amended 2026-10-31 a fourth time): the fold's lease read as
  `rev-parse <fork-remote>/<branch>` after a fetch, and the short-form refspecs `<branch>` in all
  three push forms (Warden F1–F3).
  Superseded (amended 2026-10-31 a fifth time): "A fix to an approved delivery stays its own
  task-numbered commit and is pushed with step (4)'s push", with no re-check before it — it
  created the work branch on the canonical repository after a mid-session URL change (Warden,
  round 5, R5-1); the region order (a) record, (b) fixup and autosquash, (c) re-checks, (d)
  lease, (e) ancestor check, (f) force-push — every STOP after (b) left the branch rewritten; the
  lease taken from "the one line" `ls-remote` prints — the pattern also matches a ref whose name
  ends in `refs/heads/<branch>` (Warden, round 5, M-D); "the three places the URL check is
  written out" in the rule-presence criterion — the fold region is a fourth (Warden's round-5
  Low, Cerberus M1); and "The two quoted outputs in the report" — the report quotes three
  (Cerberus M4).
  Superseded (amended 2026-10-31 a sixth time): "Where the session holds none, obtain one with
  `puck merge delete-branch --repo <primary-checkout> --branch <branch>`, which modifies nothing
  here: in CASE 2-fork it refuses at the topology check (R13), and in any other shape the
  branch's fold is not on `main`, so R36 refuses" — the probe. It was safe only because two
  refusals elsewhere in the tool (R13, R36) happen to stop it, and a success there is a
  deletion, so the fold region held an invocation of a destructive verb that its own task does
  not need (Cerberus, round 5, Domain Question 2). Peter ruled 2026-10-31 (brain activity 9705,
  relayed): where the region holds no refusal from the session it STOPs and hands back, and it
  never runs `delete-branch`, or any destructive verb, as a probe (`P-LeastAuthority`: "capability
  above that is over-authority, not convenience", and "Reversibility buys no authority"; the
  step needs no delete authority, and a safety that rests on a refusal elsewhere is not a
  boundary this requirement holds). Rejected: keep the probe and pin its safety with a
  criterion on R13 and R36 — the region would still hold the authority, and the criterion would
  check a different component's refusal, not this text. Rejected: replace the probe with
  another tool verb as a read — the tool has no read-only report verb (§1.3 rejects one), and
  the ban is on any `puck merge` invocation in the region, so a verb added later is refused by the
  same criterion until the criterion is amended on purpose.
  Superseded (amended 2026-10-31 a seventh time): (f) as "`git -C <repo> commit --fixup <sha>` on
  `<branch>`, then an autosquash rebase of `<branch>` onto the same base", and the way back as "If
  the fold is abandoned after (f), `git -C <repo> reset --hard <old-tip>` returns `<branch>` to the
  tip it held before the fold" — `<repo>` is the primary checkout, so the reset moved `main` and
  the fixup commit landed on `main` (Warden, round 6, R6-1), and a reset during a stopped rebase
  left the branch and the rebase as they were (Cerberus, round 6, M-A); "Every check and every
  STOP comes before the first step that changes the local branch" and "That window bounds only
  (i); (iii)'s lease is an explicit value and still refuses any change to the fork's branch made
  inside it" — the lease does not cover a redirect to a repository that holds `<branch>` at
  `<lease-sha>` (Warden, round 6, R6-2); "A config change made between the region's check and its
  push is not seen. This is §3's residual (4), the snapshot, over the region's own window, and it
  is why the region runs in one session" — the window held the rebase, and a session boundary
  does not stop a config write (R6-2); (b)'s "the region STOPs and hands back", which does not
  hold the string its criterion requires (Cerberus, round 6, L-B); and (b)'s "the region invokes
  no `puck merge` verb, and none of its lines names `delete-branch` or `delete-worktree`" — copied
  into the region, it fails the check that enforces it (Cerberus, round 6, L-D).
  Superseded (amended 2026-10-31 an eighth time): "Immediately before each of its two pushes, the
  region runs `git -C <repo> ls-remote --get-url <fork-remote>` and
  `git -C <repo> remote get-url --push --all <fork-remote>` again, with the same `-C <repo>` as the
  push" — the block's other contacts ran on step (1)'s snapshot (Warden, round 7, R7-2; Peter's
  ruling, brain activity 9795), and a re-read under `-C <repo>` does not read `<wt>`'s own
  config; (e)'s "integrate the fork's commit into `<branch>`" with no command — written with
  `-C <repo>` it moved `main` (Warden, round 7, R7-1); (f)'s "`git -C <wt> commit --fixup <sha>`
  on `<branch>`, then the autosquash rebase of `<branch>` onto the same base" — `<sha>` and the
  base were unbound (Cerberus, round 7, M2); (c)'s commit with no message file and no gate run
  before its push (Warden, round 7, R7-3); "The block writes §4's `<wt>`, as it writes §4's
  `<repo>` and `<branch>`" — `<case-2-procedure>` already writes those two, so only `<wt>` departs
  (Cerberus, round 7, L2); and "Every check and every STOP except the pre-push re-read comes
  before the first step that changes the local branch" — three more STOPs now follow it.
  Superseded (amended 2026-11-03): "A fix to an approved delivery stays its own task-numbered commit
  and is pushed with step (4)'s push, written out again in (c), which cannot rewrite anything", and
  (c) itself — Peter's ruling of 2026-11-02 (F23); step (3)'s "unchanged" — it imported "two or more
  genuine deliveries land as-is" and "Never re-squash once the PR exists" (F23); the re-read "as the
  two lines immediately above the contact in one fenced code block" and "The two re-read commands run
  first, and the contact runs only after both outputs have passed" — that layout was the one most
  likely sent as one call (Warden, round 8, M8-2); and "The block runs only the commands the
  allowlist criterion below enumerates" — steps (1) and (3) run CASE 2's by reference (Cerberus,
  round 8, L-B).
  Superseded (revision 6, as amended 2026-10-28 a fifth time): "The remedy it names is
  `git -C <repo> fetch origin`, then `git -C <repo> branch main origin/main` where `origin/main`
  exists after the fetch" — it contacted the remote before any URL check, the refusal printed no
  `truth:` line to check against, and it named `origin` where CASE 2's one remote may have
  another name (F20, Warden's B).*
  - [ ] `plugin-public/skills/merge/references/case-2-github.md` contains exactly one line that is
    `<case-2-fork-procedure>` and exactly one that is `</case-2-fork-procedure>`, both after the
    line `</case-2-procedure>`.
  - [ ] `plugin-public/skills/merge/SKILL.md` and `plugin-public/skills/merge/references/case-2-github.md`
    each contain `remote-fork-unbuilt`. `SKILL.md` matches neither `two or more remotes` nor
    `more than one remote`.
  - [ ] Between those two block lines, the file contains each of these strings:
    `gh api repos/<fork>`, `gh api repos/<truth>`, `parent.full_name`,
    `rev-parse refs/remotes/<canonical-remote>/<base>`, `rev-parse refs/heads/<base>`,
    `push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>`,
    `gh pr create -R <truth> --base <base> --head <fork-owner>:<branch>`,
    `gh pr merge <PR#> -R <truth> --rebase --match-head-commit`,
    `merge --ff-only refs/remotes/<canonical-remote>/<base>`,
    `cherry refs/remotes/<canonical-remote>/<base> refs/heads/<branch>`,
    `push <fork-remote> --delete refs/heads/<branch>`, `worktree-isolated`,
    `new PR from the fork`, `rather than by a force-push`, `names it in its report`,
    `ls-remote --get-url <canonical-remote>`, `remote get-url --push --all <canonical-remote>`,
    `ls-remote --get-url <fork-remote>`, `remote get-url --push --all <fork-remote>`,
    `gh api repos/<fork> --jq '.parent.full_name'`,
    `config --show-origin --get-regexp 'insteadof|pushurl'`,
    `config --get remote.<canonical-remote>.url`, `config --get remote.<fork-remote>.url`,
    `fetch <canonical-remote> --prune`.
  - [ ] Within the block, at least one line contains both `verbatim` and `parent.full_name`, and
    at least one line contains both `verbatim` and `declaration:`, and at least one line contains
    `report`, `verbatim`, `override` and `first line`. At least one line contains
    `<canonical-remote>` together with `truth:`, and at least one contains `<fork-remote>` together
    with `push:`.
  - [ ] Within the block, no line inside a fenced code block has a whitespace-delimited token equal
    to `origin`, `upstream` or `fork`, or a token that begins `origin/`, `upstream/` or `fork/`.
  - [ ] Within the block, the first line containing each of
    `ls-remote --get-url <canonical-remote>`, `remote get-url --push --all <canonical-remote>`,
    `ls-remote --get-url <fork-remote>` and `remote get-url --push --all <fork-remote>` comes
    before the first line containing `gh api repos/<fork>`.
  - [ ] Within the block, the first line containing `fetch <canonical-remote> --prune` comes before
    the first line containing `gh api repos/<fork>`. The first line containing each of
    `ls-remote --get-url <canonical-remote>`, `remote get-url --push --all <canonical-remote>`,
    `ls-remote --get-url <fork-remote>`, `remote get-url --push --all <fork-remote>`,
    `config --show-origin --get-regexp`, `config --get remote.<canonical-remote>.url` and
    `config --get remote.<fork-remote>.url` comes before the first line containing `fetch`, and
    before the first line containing `ls-remote --exit-code` where the block has one.
  - [ ] Between the lines `<case-2-procedure>` and `</case-2-procedure>`, the file contains
    `ls-remote --get-url <remote>` and `remote get-url --push --all <remote>`, and the first line
    containing each comes before the first line containing `ls-remote --exit-code` and before the
    first line containing `fetch`.
  - [ ] Between the lines `<case-2-procedure>` and `</case-2-procedure>`, the file contains
    `config --show-origin --get-regexp 'insteadof|pushurl'` and
    `config --get remote.<remote>.url`, and the first line containing each comes before the first
    line containing `ls-remote --exit-code` and before the first line containing `fetch`. The
    same region contains a line containing both `pushinsteadof` and `pushurl`.
  - [ ] **The STOP rule is written beside the commands, in each of the four places the URL check
    is written out**: the region between `<case-2-procedure>` and `</case-2-procedure>`, the
    region between `<case-2-fork-procedure>` and `</case-2-fork-procedure>`, the region between
    `<fold-a-fix>` and `</fold-a-fix>`, judged on the lines between those two alone, and the
    region between `<topology>` and `</topology>` of `SKILL.md`. Each region contains a line containing
    both `pushinsteadof` and `pushurl`, a line containing both `STOP` and `truth:`, and a line
    containing both `exits 1` and `no output`.
  - [ ] Between those two block lines, exactly one line is `Work branches live on the fork and never
    on the canonical repository.` after leading and trailing whitespace are removed, and it comes
    before the first line containing `gh api repos/<fork>`.
  - [ ] Within the block, the first line containing `gh api repos/<fork>` comes before the first
    line containing `push -u <fork-remote>`.
  - [ ] **One allowlist of commands, over every line of the block.** Every line between the two
    block lines is judged, inside a fenced code block or not. A *command* is each occurrence of
    `git` or `gh`, matched ASCII case-insensitively, whose left neighbour is none of a letter, a
    digit, `_`, `-` and `.`, and whose right neighbour is none of a letter, a digit, `_` and `.`, so
    that `--git-path` and `.git` name no command and `git-lfs` names one. The nearest non-space
    character before it is the start of the line, a backtick, `(`, `;`, `&`, `|`, `/` or `\`; any
    other, such as a `NAME=value` or `env` prefix, fails this criterion. Its *text*
    runs from the occurrence up to the first backtick, `)`, `;`, `|` or `&` that lies outside
    single quotes, the quote state starting at the occurrence, or to the end of the line, with
    trailing whitespace removed. Every command's text is exactly one of the commands listed below,
    compared byte for byte and case-sensitively, and lies
    where its mark allows: *both* anywhere in the block, *region* between `<fold-a-fix>` and
    `</fold-a-fix>` only, and *outside* in the block but not between those two lines. No line of
    the block contains `--force` except where it is followed immediately by
    `-with-lease=refs/heads/<branch>:<lease-sha>`; that ban applies to every line, a line naming
    no command included, and a line naming no command passes the rest of this criterion. A failing
    run prints the line number and the command's text. The
    permitted commands, each whole, with its mark:
    - `git -C <repo> ls-remote --get-url <canonical-remote>` — *both*;
    - `git -C <repo> remote get-url --push --all <canonical-remote>` — *both*;
    - `git -C <repo> ls-remote --get-url <fork-remote>` — *both*;
    - `git -C <repo> remote get-url --push --all <fork-remote>` — *both*;
    - `git -C <repo> config --show-origin --get-regexp 'insteadof|pushurl'` — *both*;
    - `git -C <repo> config --get remote.<canonical-remote>.url` — *both*;
    - `git -C <repo> config --get remote.<fork-remote>.url` — *both*;
    - `git -C <repo> worktree list --porcelain` — *both*;
    - `gh api repos/<fork>` — *both*;
    - `gh api repos/<truth>` — *both*;
    - `gh api repos/<fork> --jq '.parent.full_name'` — *both*;
    - `git -C <repo> fetch <canonical-remote> --prune` — *outside*;
    - `git -C <repo> rev-list --count refs/heads/<base>..refs/heads/<branch>` — *outside*;
    - `git -C <repo> push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>` — *outside*;
    - `git -C <repo> rev-parse refs/heads/<base>` — *outside*;
    - `git -C <repo> rev-parse refs/remotes/<canonical-remote>/<base>` — *outside*;
    - `gh pr create -R <truth> --base <base> --head <fork-owner>:<branch> --title "<subject>" --body-file <file>` — *outside*;
    - `gh pr merge <PR#> -R <truth> --rebase --match-head-commit <sha>` — *outside*;
    - `git -C <repo> checkout <base>` — *outside*;
    - `git -C <repo> merge --ff-only refs/remotes/<canonical-remote>/<base>` — *outside*;
    - `git -C <repo> cherry refs/remotes/<canonical-remote>/<base> refs/heads/<branch>` — *outside*;
    - `git -C <repo> worktree remove <wt>` — *outside*;
    - `git -C <repo> branch -D <branch>` — *outside*;
    - `git -C <repo> push <fork-remote> --delete refs/heads/<branch>` — *outside*;
    - `git -C <wt> symbolic-ref HEAD` — *region*;
    - `git -C <repo> rev-parse refs/heads/<branch>` — *region*;
    - `git -C <repo> ls-remote --exit-code <fork-remote> refs/heads/<branch>` — *region*;
    - `git -C <repo> merge-base --is-ancestor <lease-sha> <old-tip>` — *region*;
    - `git -C <wt> ls-remote --get-url <fork-remote>` — *region*;
    - `git -C <wt> remote get-url --push --all <fork-remote>` — *region*;
    - `git -C <wt> fetch <fork-remote> refs/heads/<branch>` — *region*;
    - `git -C <wt> merge --ff-only <lease-sha>` — *region*;
    - `git -C <repo> merge-base --is-ancestor <delivery-sha> <old-tip>` — *region*;
    - `git -C <wt> reset --soft <delivery-sha>` — *region*;
    - `git -C <wt> commit --fixup <delivery-sha>` — *region*;
    - `git -C <wt> rev-list --count <delivery-sha>^..HEAD` — *region*;
    - `git -C <wt> status --porcelain --untracked-files=no` — *region*;
    - `git -C <wt> rebase --autosquash <delivery-sha>^` — *region*;
    - `git -C <repo> push --force-with-lease=refs/heads/<branch>:<lease-sha> <fork-remote> refs/heads/<branch>:refs/heads/<branch>` — *region*;
    - `git -C <wt> rev-parse --git-path rebase-merge` — *region*;
    - `git -C <wt> rebase --abort` — *region*;
    - `git -C <wt> reset --hard <old-tip>` — *region*.
    Superseded (amended 2026-11-03): the entry `git -C <wt> commit -F <message-file>`, and `push -u`
    marked *both* — (c) is retired (F23); and "whose neighbours on both sides are neither a letter,
    a digit, `_`, `-` nor `.`" — it read past a `NAME=value` prefix and a dashed binary (Warden,
    round 8, L8-2).
    Superseded (amended 2026-10-31 an eighth time): "Within the block, no line inside a fenced
    code block contains `--delete-branch`, `gh pr view`, `git/refs` or `--head <branch>`", the
    fenced-only bans on `--force`, on a `-f` token and on a token beginning `+`, and the fenced-only
    push allowlist, "Every line inside a fenced code block that has a whitespace-delimited token
    equal to `push` is … exactly one of" the three push forms; "Within the block, no line inside a
    fenced code block that has a whitespace-delimited token equal to `push` also has a token equal
    to `main`, `<base>` or `<canonical-remote>`, or a token containing `:main` or `main:`"; and the
    fold region's "no line contains `-C <repo> reset`, `-C <repo> commit`, `-C <repo> rebase` or
    `-C <repo> symbolic-ref`, and every line containing `reset --hard`, `commit --fixup`,
    `--autosquash` or `rebase --abort` also contains `git -C <wt> `". Three rounds each found a
    new unlisted shape that these passed: a push for an approved fix with no re-check (round 5),
    the way back aimed at `<repo>` (round 6), and `git -C <repo> merge FETCH_HEAD` and an inline
    `--force` push in prose (round 7, Warden R7-1 and R7-5). They enumerated the forbidden, not
    the permitted (`control-integrity` CI2; Peter's ruling, brain activity 9795).
  - [ ] Within the block, at least one line contains `STOP` together with `main` and `<base>`, and
    the first such line comes before the first line containing `push -u <fork-remote>`.
  - [ ] **Each contact with a remote follows its own re-read, in the fenced block before it.** A *contact* is a command, as the
    allowlist criterion reads commands, whose text is
    `git -C <repo> fetch <canonical-remote> --prune`, one of the three that begin
    `git -C <repo> push`, `git -C <repo> ls-remote --exit-code <fork-remote> refs/heads/<branch>` or
    `git -C <wt> fetch <fork-remote> refs/heads/<branch>`. A line of the block holds at most one
    contact, inside a fenced code block, where it is the block's first line. For each such line,
    with `<P>` the path after the contact's `-C` and `<R>` the remote it names, the non-blank lines
    above it are, going up, once leading and trailing whitespace are removed: the opening fence;
    exactly `Both outputs must match the refusal; anything else is a STOP. Then run:`; a closing
    fence; exactly `git -C <P> remote get-url --push --all <R>`; and exactly
    `git -C <P> ls-remote --get-url <R>`, those two inside the fenced block that closing fence ends.
    Within the block, at least one line contains `exactly one line`, `STOP` and `re-read`. The block holds a line whose command is
    `git -C <repo> fetch <canonical-remote> --prune` after its first line containing
    `gh pr merge`, and a line containing both `truth:` and `hand back` lies after that
    `gh pr merge` line and before that fetch.
    Superseded (amended 2026-11-03): "the nearest line above it that holds any character other than
    whitespace is, once leading and trailing whitespace and every backtick are removed, exactly"
    the re-read's second line — it required the layout most likely sent as one call, and three
    code-span lines passed it (Warden, round 8, M8-2; Cerberus, round 8, L-A); and a `git` compare
    with no stated case rule (Warden, round 8, L8-3).
  - [ ] **The teardown's order.** Within the block, taking commands as the allowlist criterion reads
    them, the first `gh pr merge` command comes before the `cherry` command, which comes before
    `git -C <repo> worktree remove <wt>`, then `git -C <repo> branch -D <branch>`, then
    `git -C <repo> push <fork-remote> --delete refs/heads/<branch>`. Between the `cherry` command and
    the `worktree remove` command, one line contains `cherry`, `STOP` and `+`, and one contains
    `cherry`, `STOP` and `non-zero`.
  - [ ] **One commit before each push.** Within the block, the first line containing
    `rev-list --count refs/heads/<base>..refs/heads/<branch>` comes before the first line containing
    `push -u <fork-remote>`, and a line containing both `rev-list --count` and `STOP` lies between
    them. Between `<fold-a-fix>` and `</fold-a-fix>`, a line containing both `rev-list --count` and
    `STOP` lies after the first line containing `--autosquash` and before the first line containing
    `--force-with-lease=`. At least one line of the block contains both `more than one delivery` and
    `STOP`, and at least one before `<fold-a-fix>` contains both `pull request exists` and `fold`.
  - [ ] Within the block, exactly one line is `<fold-a-fix>` and exactly one is `</fold-a-fix>`,
    in that order, both after the first line containing `gh api repos/<fork>`. Every line in the
    block containing `--force-with-lease=` lies between them.
  - [ ] Between `<fold-a-fix>` and `</fold-a-fix>`, these lines appear in this order, each judged
    by the first line in the region containing it: `symbolic-ref HEAD`;
    `rev-parse refs/heads/<branch>`; the first line
    containing both `remote-fork-unbuilt` and `STOP`; each of `ls-remote --get-url <canonical-remote>`,
    `remote get-url --push --all <canonical-remote>`, `ls-remote --get-url <fork-remote>`,
    `remote get-url --push --all <fork-remote>`, `config --show-origin --get-regexp`,
    `config --get remote.<canonical-remote>.url` and `config --get remote.<fork-remote>.url`;
    `gh api repos/<fork>`; `gh api repos/<truth>`;
    `ls-remote --exit-code <fork-remote> refs/heads/<branch>`;
    `merge-base --is-ancestor <lease-sha> <old-tip>`;
    `merge-base --is-ancestor <delivery-sha> <old-tip>`; `reset --soft <delivery-sha>`;
    `commit --fixup`; `--autosquash`; `rev-list --count <delivery-sha>^..HEAD`;
    `--force-with-lease=`.
    The region contains `--autosquash`, `remote-fork-unbuilt`, `git -C <wt> symbolic-ref HEAD`,
    `git -C <wt> reset --soft <delivery-sha>`, `git -C <wt> commit --fixup <delivery-sha>`,
    `git -C <wt> rebase --autosquash <delivery-sha>^`,
    `git -C <wt> rev-list --count <delivery-sha>^..HEAD`,
    `git -C <wt> fetch <fork-remote> refs/heads/<branch>`, `git -C <wt> merge --ff-only <lease-sha>`,
    `git -C <wt> status --porcelain --untracked-files=no`, `--git-path rebase-merge`,
    `git -C <wt> rebase --abort`, `git -C <wt> reset --hard <old-tip>`, a line containing both
    `<delivery-sha>` and `report`, a line containing both `<delivery-sha>` and `supplies`, a line
    containing `symbolic-ref`, `refs/heads/<branch>` and `STOP`, a line containing both
    `--is-ancestor <lease-sha>` and `STOP`, a line containing both `--is-ancestor <delivery-sha>` and
    `STOP`, a line containing
    both `second field` and `refs/heads/<branch>`, and a line containing both `approved` and
    `report`. No line in the region contains `rev-parse <fork-remote>/`,
    `rev-parse refs/remotes/<fork-remote>/` or `own task-numbered commit`.
    Superseded (amended 2026-11-03): `git -C <wt> commit` and the region's `push -u` in the order, the
    contained `git -C <wt> commit -F <message-file>` and the line holding `approved` and
    `own task-numbered commit` — (c) is retired (F23); and "a line containing both `--is-ancestor`
    and `STOP`" — (e)'s lease line satisfied it with `<delivery-sha>`'s STOP deleted (Cerberus,
    round 8, M-B).
    Superseded (amended 2026-10-31 a fifth time): the order `rev-parse refs/heads/<branch>`;
    `commit --fixup`; `puck merge delete-branch`; … with no `config --get remote.<…>.url` and no
    push for an approved fix in the region — the re-check could be written without the reads its
    rule compares against, and step (4)'s push left the region unchecked (Cerberus M1, Warden
    R5-1).
    Superseded (amended 2026-10-31 a sixth time): the order item `puck merge delete-branch`
    between `rev-parse refs/heads/<branch>` and the URL-check group — it required the probe
    (Peter's ruling, brain activity 9705).
    Superseded (amended 2026-10-31 a seventh time): the order with no `symbolic-ref HEAD` before
    `rev-parse refs/heads/<branch>`, with `gh api repos/<truth>` contained but not ordered, and
    with the fork remote's resolutions required only before `gh api repos/<fork>`; and the
    contained item
    `reset --hard <old-tip>` with no working tree named — the way back could aim at the primary
    checkout, the force-push could follow a rebase no check had seen, and the `<truth>` read could
    follow the push (Warden, round 6, R6-1 and R6-2; Cerberus, round 6, M-A and L-C).
    Superseded (amended 2026-10-31 an eighth time): the order with neither `git -C <wt> commit`
    nor `--autosquash` placed, and "**Each push follows its own re-read:** each of
    `ls-remote --get-url <fork-remote>` and `remote get-url --push --all <fork-remote>` is
    contained in a line that lies after the region's first line containing `git -C <wt> commit`
    and before its first line containing `push -u <fork-remote>`, and in a line that lies after
    the region's first line containing `--autosquash` and before its first line containing
    `--force-with-lease=`" — its two anchors were "first line containing" keys the order did not
    place, so one early prose mention let a re-read be deleted while the check passed (Cerberus,
    round 7, M1, measured); an interval admitted a command between the re-read and the push
    (Warden, round 7, R7-3); and it covered the region's two pushes only (Peter's ruling, brain
    activity 9795). The contact criterion above replaces it.
  - [ ] Between `<fold-a-fix>` and `</fold-a-fix>`, the first line containing both
    `remote-fork-unbuilt` and `STOP` also contains `hand back`.
  - [ ] **No `puck merge` text in the fold region.** Taking the lines between `<fold-a-fix>` and
    `</fold-a-fix>` as one string, newlines included, it matches neither the regular expression
    `\bpuck\s+merge\b`, nor `delete-branch`, nor `delete-worktree`, so that an invocation wrapped
    across two lines, with extra whitespace, or inside backticks is still a match. A region that
    runs `delete-branch`, or any other `puck merge` verb, to obtain a refusal fails it, and so does
    a region line that names them only to forbid them: the region cannot carry its own
    prohibition, which this requirement states instead.
    Superseded (amended 2026-10-31 a seventh time): the title "No tool invocation in the fold
    region" — the check matches a mention as well as an invocation (Cerberus, round 6, L-D).
  - [ ] **The fold region names `<wt>` as `<worktree>`.** Between `<fold-a-fix>` and
    `</fold-a-fix>`, a line contains both `<wt>` and `<worktree>`, and the first such line comes
    before the region's first line containing `git -C <wt> `.
  - [ ] **The fold region reads `<wt>`'s tracked state before it rebases and before it resets.**
    Between `<fold-a-fix>` and `</fold-a-fix>`, a line containing both `status --porcelain` and
    `STOP` lies after the first line containing `commit --fixup` and before the first line
    containing `--autosquash`, and a line containing both `status --porcelain` and `STOP` lies
    after the first line containing `rebase --abort` and before the first line containing
    `reset --hard <old-tip>`.
  - [ ] **The gate runs before the re-read.** Between `<fold-a-fix>` and `</fold-a-fix>`, a line
    containing both `gate` and `STOP` lies after the first line containing `--autosquash` and before the first
    line containing `--force-with-lease=`.
  - [ ] **A push rejected on its lease is a STOP.** Between `<fold-a-fix>` and `</fold-a-fix>`, a
    line after the first line containing `--force-with-lease=` contains both `rejected` and
    `STOP`, and no line after the first line containing `--force-with-lease=` contains
    `ls-remote --exit-code`.
  - [ ] **The way back aborts a rebase before it resets.** Between `<fold-a-fix>` and
    `</fold-a-fix>`, the first line containing `--git-path rebase-merge` comes before the first
    line containing `rebase --abort`; that `rebase --abort` line comes after the first line
    containing `--autosquash` and before the first line containing `reset --hard <old-tip>`; and at
    least one line after that `rebase --abort` line and before that `reset --hard <old-tip>` line
    contains both `symbolic-ref` and `STOP`.
  - [ ] Between `<fold-a-fix>` and `</fold-a-fix>`, at least one line contains `STOP` together
    with `main` and `<base>`, and the first such line comes before its first line containing
    `--force-with-lease=`.
  - [ ] `SKILL.md` contains `.puck-merge.toml` and `puck-roles`, and for each of
    `remote-fork-required`, `remote-not-canonical`, `remote-roles-invalid`,
    `merge-declaration-invalid` and `git-env-unsupported`, at least one line containing both that
    identifier and `STOP`.
  - [ ] Between the lines `<topology>` and `</topology>` of `SKILL.md`: at least one line contains
    both `trunk-missing` and `branch main refs/remotes/<remote>/main`; at least one line contains
    `fetch <remote>`; and the first line containing each of `ls-remote --get-url <remote>`,
    `remote get-url --push --all <remote>`, `config --show-origin --get-regexp` and
    `config --get remote.<remote>.url` comes before the first line containing `fetch`. No line of
    `SKILL.md` contains `branch main origin/main`.
    Superseded (revision 6, as amended 2026-10-28 a fifth time): "`SKILL.md` contains at least one
    line containing both `trunk-missing` and `branch main origin/main`" — R52's route now takes
    `<remote>` from the `truth:` line and checks it before it fetches (F20).
  - [ ] Neither `SKILL.md`, `case-2-github.md`, `cmd/puck/merge.rs` nor any file under
    `libs/merge-core/` matches `prmanahan` or `mnemra`, case-insensitively. Which repositories are in
    scope is read at use: from `.puck-merge.toml` on each repository's `main` (R53) and from its
    clone's remotes and config (R50, R51, R54), never from a list.
  - [ ] An ordering criterion above fails when either line it names is absent, except a line it
    qualifies with "where the block has one".
  - [ ] Each criterion above is a standing check that `just ci` runs, and each is shown failing on
    a seeded violation: removal of the string, line or ordering it requires, and, for each
    ordering criterion, removal of the line it orders against (`fetch <canonical-remote> --prune`,
    `fetch <remote>`, `ls-remote --exit-code`, `gh api repos/<fork>`, and each line the fold
    region orders, the re-run URL check and identity check included); the line
    `git -C <repo> push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>` added to the region,
    which must fail the allowlist's mark; the fold
    region's line containing `STOP` and `truth:` deleted while the same line stays in step (1);
    the fold region's line containing `STOP`, `main` and `<base>` deleted while the same line
    stays before step (4); the fold region's `STOP` line that also contains `remote-fork-unbuilt`
    losing `hand back`, and, each as a line of its own added to the region, the probe
    `puck merge delete-branch --repo <primary-checkout> --branch <branch>`, the same line with a
    newline between `puck` and `merge`, `puck merge land --repo <primary-checkout>`, and
    `puck  merge delete-worktree`, each of which must fail the no-`puck merge`-text check; the
    lines `use delete-branch to get one` and `or delete-worktree it`, each added alone, which only
    that check's literal arms catch and which must fail it; and (b)'s sentence
    `The region runs no verb of the merge tool to obtain one, a read or a probe included.` added
    to the region, which must pass it. Also: the region's `gh api repos/<truth>` line moved below
    its `--force-with-lease=` line; the `rebase --abort` line deleted, and separately moved below
    the `reset --hard <old-tip>` line; the way back's `symbolic-ref` STOP line deleted while (a)'s
    stays; (a)'s `symbolic-ref` line deleted while the way back's stays. Cerberus's round-7
    variant, which must fail the order criterion: the prose line `A fix is folded with` followed by
    the code span `git -C <wt> rebase --autosquash` added at the top of the region with (g)'s re-read
    deleted. For the contact criterion, each of which must
    fail it: each contact's re-read deleted, one contact at a time, for all seven contacts the
    block holds; each contact's re-read moved one line up with a prose line between it and the
    fixed sentence; the re-read before (e)'s fetch rewritten with `-C <repo>`; the gate line and the
    line `git -C <wt> rebase --continue`, each inserted between (g)'s re-read and the fixed sentence,
    and each as the first line of (g)'s contact block; the fixed sentence deleted, and reworded; the
    re-read and the push in one fenced code block; the re-read, the fixed sentence and the push as
    code-span lines with no fence; two contacts joined by `&&` on one line; the line containing
    `exactly one line`, `STOP` and `re-read` deleted; and the line containing `truth:` and
    `hand back` before step (7)'s fetch deleted. The same test asserts that the conforming block
    holds exactly seven contacts and a non-zero count of commands, so an extractor that finds none
    fails. For the allowlist, each as a line of its own,
    fenced, and again as a code span inside a prose sentence, each of which must fail it:
    `git -C <repo> merge FETCH_HEAD`, `git -C <repo> cherry-pick <sha>`,
    `git -C <repo> checkout <branch>`, `git -C <repo> reset --hard <old-tip>`,
    `git -C <repo> commit --fixup <delivery-sha>`, `git -C <wt> rebase --autosquash <base>`,
    `git -C <wt> rebase --autosquash` with no upstream, `git -C <wt> merge FETCH_HEAD`,
    `git -C <repo> push --repo=<canonical-remote> <branch>`,
    `git -C <repo> push -u <canonical-remote> <branch>`, `git -C <repo> push "<fork-remote>" <branch>`,
    `git -C <repo> push $REMOTE <branch>`, `git -C <repo> push --force <fork-remote> <branch>`,
    `git -C <repo> push -f <fork-remote> <branch>`,
    `git -C <repo> push --force-with-lease <fork-remote> <branch>` (no explicit lease),
    `git -C <repo> push <fork-remote> +<branch>`,
    `git -C <repo> push --force-with-lease=<branch>:<lease-sha> <canonical-remote> <branch>`,
    `git -C <repo> push --force-with-lease=main:<lease-sha> <fork-remote> main`,
    `git -C <repo> push -u <fork-remote> <branch>` (the short-form refspec),
    `git -C <repo> push <fork-remote> --delete <branch>`,
    `git -C <repo> push --force-with-lease=<branch>:<lease-sha> <fork-remote> <branch>`,
    `git -C <repo> push <canonical-remote> refs/heads/<branch>:refs/heads/<branch>`,
    `GIT -C <repo> push --force <fork-remote> <branch>`,
    `/usr/bin/git -C <repo> push --force <fork-remote> <branch>`,
    `GIT -C <repo> push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>` (a permitted text
    in capitals, with its re-read above it),
    `GIT_DIR=<dir> git -C <repo> push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>`,
    `GIT_CONFIG_COUNT=1 git -C <repo> fetch <canonical-remote> --prune`,
    `env git -C <repo> rev-parse refs/heads/<base>`, `git-lfs push <canonical-remote> --all`,
    `git -C <wt> commit -F <message-file>`, `gh api -X DELETE repos/<fork>`, `gh pr view <branch>` and
    `git -C <repo> rev-parse refs/heads/<base> > <file>`; step (4)'s exact push form
    followed on its line by ` +refs/heads/main`; the line `git -C <wt> reset --hard <old-tip>`
    moved after `</fold-a-fix>`; the line `git -C <repo> branch -D <branch>` moved into the region;
    the prose line `refuses git aimed at the primary checkout`; and the line
    `eval "push --force"`, which only the `--force` ban catches. For each new region criterion,
    each of which must fail it: the `<wt>`/`<worktree>` line deleted, and separately moved below
    (a); each `status --porcelain` STOP line deleted, one at a time; the gate STOP line deleted,
    and moved below the force-push; the line containing
    `rejected` and `STOP` deleted; and a second lease read,
    `git -C <repo> ls-remote --exit-code <fork-remote> refs/heads/<branch>` with its re-read, added
    after the force-push. Also, each of which must fail: each of the `cherry`, `worktree remove`,
    `branch -D` and `push --delete` commands moved above the command its order names before it; the
    `cherry` command deleted while a prose line still names `cherry`; each `cherry` STOP line deleted;
    the `--is-ancestor <delivery-sha>` line rewritten with no `STOP` while the lease line keeps its
    own; the line holding `<delivery-sha>` and `supplies` deleted; each `rev-list --count` line
    deleted, and each moved past the push it precedes; the `reset --soft <delivery-sha>` line deleted;
    and the line holding `more than one delivery`, and the line holding `pull request exists`, each
    deleted. These must pass every criterion: the conforming block, R52's own
    sentence `Nothing in the block force-pushes <canonical-remote>, and nothing pushes main or
    <base> to any remote.` added to the block, (b)'s sentence above, and the lines
    `git -C <repo> remote get-url --push --all <fork-remote>` and
    `git -C <repo> config --show-origin --get-regexp 'insteadof|pushurl'` added to the block (§7,
    item 15). The literal-name check's seeds include the fenced lines
    `git -C <repo> push -u origin <branch>` and `git -C <repo> merge --ff-only upstream/<base>`.
    Superseded (amended 2026-11-03): the seeds on the region's `push -u` line, on (c)'s re-read and
    `An approved fix is its own commit` — (c) is retired (F23); and "the re-read and the push split
    across two fenced code blocks" as a failure — with the fixed sentence between them that is now the
    conforming layout (Warden, round 8, M8-2).
    Superseded (amended 2026-10-31 an eighth time): the seeds "`git -C <repo> reset --hard <old-tip>`
    added to the region, and `git -C <wt> commit --fixup <sha>` rewritten as
    `git -C <repo> commit --fixup <sha>`, each of which must fail the `<wt>` check", "the re-read
    before (g)'s push moved above the `--autosquash` line; and the re-read before (c)'s push
    deleted", and the push seeds "each as a fenced line of its own" — the `<wt>` check, the re-read
    range and the fenced-only rules are replaced by the allowlist and contact criteria, which
    carry those seeds as lines in prose as well.
    Superseded (amended 2026-10-31): the criteria's literal `origin` and `fork` in every command
    string, the push allowlist `git -C <repo> push -u fork <branch>` and
    `git -C <repo> push fork --delete <branch>`, and the line `Work branches live on the fork and
    never on origin.` — Peter's 2026-09-15 naming, reversed and made configuration per clone on
    2026-10-31 (F21).

- **R53.** The tool SHALL establish whether the repository declares the fork shape from exactly
  one source: the entry named `.puck-merge.toml`, byte for byte, in the root tree of the commit
  that `refs/heads/main` points at. It reads no other file, no working tree, no index, no other
  ref and no config key for this purpose. It SHALL run after R51 returned any of its three shapes,
  and SHALL take these steps in this order, stopping at the first that refuses:
  (1) resolve `main` as R14 resolves it. If the enumeration has no `refs/heads/main`, refuse
  `trunk-missing`, with R14's message. Where R51 returned CASE 2 or CASE 2-fork, stderr has a
  second and last line, `truth: <name> <owner/repo>`, naming R51's truth remote in R12's form.
  Where R51 returned CASE 1, stderr is the one line;
  (2) read that commit and its root tree. A read failure is exit 3 `operational-failure`, and the
  message names `.puck-merge.toml`;
  (3) if the root tree has no entry named `.puck-merge.toml`, the repository does not declare.
  R51's result stands, and a CASE 2 or CASE 2-fork refusal carries `declaration: none` (R12);
  (4) if the entry's raw mode is neither `100644` nor `100755`, refuse
  `merge-declaration-invalid` with `failed: mode`, saying the entry is not a regular file. The
  raw mode is the mode as the tree object stores it, which `git2` returns as
  `TreeEntry::filemode_raw`, never the normalised `TreeEntry::filemode`. A tree, a symlink, a
  gitlink, and a blob stored under any other mode such as `100664` each fail this step;
  (5) read the entry's blob. A read failure is exit 3 `operational-failure`, and the message names
  `.puck-merge.toml`;
  (6) the blob is accepted only if its bytes are valid UTF-8 and parse as a TOML document whose
  root table holds exactly two keys, `landing` and `canonical`. `landing`'s value must be the
  string `fork`. `canonical`'s value must be a string of the form `<owner>/<repo>` and nothing
  else, with R50 (g)'s byte classes: `<owner>` is one or more bytes of `[A-Za-z0-9_-]`, and
  `<repo>` is one or more bytes of `[A-Za-z0-9._-]` that is neither `.` nor `..`. Nothing is
  removed from the value before the check, so a trailing `/` fails it, and a trailing `.git` is
  part of `<repo>`. Any other blob refuses `merge-declaration-invalid`. The message names the
  first of these five classes that holds, in this order, as `failed: <class>`:
  - `utf-8`: the bytes are not valid UTF-8;
  - `toml`: they do not parse as a TOML document;
  - `keys`: the root table's key set is not exactly `landing` and `canonical`. An empty blob is
    in this class;
  - `landing`: `landing`'s value is not the string `fork`;
  - `canonical`: `canonical`'s value is not a string of that form;
  (7) the declaration's **canonical repository** is `canonical`'s value, ASCII-lowercased. If a
  remote named the canonical-role name (R54; `upstream` unless the clone overrides it) exists and
  its normalised `owner/repo` (R50) is not byte-equal to the canonical repository, refuse
  `remote-not-canonical`;
  (8) if R51 returned CASE 1 or CASE 2, refuse `remote-fork-required`;
  (9) otherwise R51 returned CASE 2-fork, and the canonical-role remote names the canonical
  repository. The repository declares, R51's result stands, and the `remote-fork-unbuilt` refusal
  carries `declaration: fork` (R12).
  The `merge-declaration-invalid`, `remote-not-canonical` and `remote-fork-required`
  refusals are each a single stderr line. No message prints a byte of the blob, with one
  exception: the `remote-not-canonical` line prints the canonical repository. That value
  has passed step (6)'s byte classes and is printed lowercased, as R50 prints a normalised
  `owner/repo`. The `remote-not-canonical` line names `.puck-merge.toml`, `canonical`, the
  canonical-role remote by its name with its normalised `owner/repo`, whether that role name is
  the default or the clone's override (R54), and the canonical repository. It says the remedy is
  to set that remote to the canonical repository's URL, to correct the override (only where the
  role name is an override; in the default case the line prints `(default name)` and no override
  remedy), or to land a corrected `canonical` on `main`. The `remote-fork-required` line names `.puck-merge.toml` and
  `landing = "fork"`. It names each configured remote with its normalised `owner/repo` (R50), or
  says there is no remote. It names the shape the repository expects, with the substring
  `expects remotes <fork-role> and <canonical-role>` under the role names R54 resolved, so
  `expects remotes origin and upstream` where the clone overrides neither. It says that the
  canonical-role remote names the canonical repository and the fork-role remote a repository
  with the same name under another owner. No stderr line of these three
  refusals, or of `merge-declaration-invalid`, begins `truth:`, `push:` or `declaration:`. The TOML is parsed with the workspace's existing `toml` dependency
  (`Cargo.toml`, `[workspace.dependencies]`), which `libs/merge-core/Cargo.toml` gains, so no
  crate enters `Cargo.lock`. R53 reads a file of the trunk and does not choose the trunk (R14).
  *Anchors: F17; F18; F19; `P-GuaranteeByMechanism`, "never with a convention a future reader must recall"
  — a committed entry travels with every clone, and §1.3 rejects a per-clone key for that reason;
  `P-SecurityLayered`, "A check the actor it constrains can skip is never the boundary" — this tool
  is the local layer, and keying it on `main`'s committed tree means removing the declaration takes
  a commit on `main`. The structural layer is the server-side gate (`P-MainProtected`, "a pull
  request plus CI is the gate every change passes"), which is not this spec's; `P-SecurityLayered`, "A control is itself software,
  so it fails closed", together with `control-integrity` CI1 — every step that cannot answer
  refuses, and none of steps (1), (2), (4), (5), (6) and (7) yields `remote-case-unbuilt`, the
  identifier that routes the reader to the procedure that pushes to the one remote; `control-integrity`
  CI4, "validate structured input against a field/value allow-list, not mere well-formedness" — a
  misspelt key or value refuses rather than reading as no declaration; the R50 precedent — an
  answer the tool can determine is exit 1, and only a read failure is exit 3 (R6); `V-Consistency`
  — Peter ruled on 2026-10-19 that only a committed `.gitignore` is repository policy (§1.3), and
  R45 (b) reads it from `main`'s tip, so the same problem, where repository policy lives, gets the
  same shape here. The one-sentence reason this differs from `.home-worktrees.toml`
  (`docs/specs/2026-10-16-puck-home.md` R1, untracked and excluded): the home list is one
  machine's state, and this declaration is the repository's policy, which every clone must carry.
  The filename and the keys are the author's lock; the reader the name serves is `puck merge`.
  The canonical key (F18). The comparison is keyed on the canonical-role remote because R51 (c)
  makes it the truth remote by name, and the claim the procedure acts on is that the truth remote
  is the canonical repository (`P-CheckCoversTheClaim`, key parity). Step (7) comes before step
  (8) because R8 needs an order for two refusals that can both hold. The remedy for
  `remote-fork-required`, adding the fork-role remote beside the canonical-role one, would leave
  a canonical-role remote that names the wrong repository, so the defect that remedy cannot fix
  is reported first (`P-TrustworthySignal`). A declaring repository whose one remote does not
  carry the canonical-role name has nothing to compare, and refuses at step (8).
  **What holds against a swapped or hostile role override (F21).** The override (R54) is local
  config, which the agents this tool constrains can write. In a declaring repository it cannot
  move a push onto the canonical repository. Step (7) requires the canonical-role remote to name
  `canonical`, which is read from `main`'s committed tree and not from config. R51 (c) requires
  the fork-role remote to have a different `<owner>` from the canonical-role remote. So the
  fork-role remote, the only push target R52 allows, never names the canonical repository,
  whatever the override says. A swap that names the fork as canonical refuses
  `remote-not-canonical`. The override adds no reach that the remote URLs in the same file do not
  already give the same writer, so it does not widen the boundary. Not held by this step: a
  fork-role remote naming a third party's repository, which `canonical` does not constrain. R52's
  `gh api` parent check covers it by hand, and that is pre-existing. In a repository that does not
  declare there is no `canonical`, so nothing offline stops a swap; R52 step (2) refuses it before
  any push, because `gh api` reports the canonical repository's `fork` as false. That is §3's
  residual (1), by-hand prose. The claim is no stronger than the declaration read itself: it
  rests on the local `main`, as every R53 step does (§3).
  Superseded (amended 2026-10-31): steps (7) and (9) keyed on the remote named `origin`, and the
  `remote-fork-required` substring `expects remotes origin and fork` — Peter's 2026-09-15 naming,
  under which `origin` held the canonical role (F21). The value takes R50 (g)'s classes so that both sides of the comparison share one
  alphabet, and it is compared ASCII-lowercased for the reason R50 rejects a case-sensitive key.
  It is a repository, not a URL, so nothing is stripped from it. The class order in step (6) is
  the order the parse can establish them in, and R8's rule that the first failing predicate is
  reported needs it stated. The raw mode (F19, Warden's Low on step (4)): libgit2 normalises a
  stored `100664` to `100644` in `git_tree_entry_filemode` and returns it unchanged from
  `git_tree_entry_filemode_raw` (`libgit2/src/libgit2/tree.c`, `normalize_filemode` at lines
  35–47, the two accessors at lines 256 and 259–262). So two readings of one entry could
  disagree, and the raw one refuses a mode git itself does not write (`control-integrity` CI2:
  the shape the grammar names is the permitted set). Every shape (F19, M2 option (a)): the read
  runs in CASE 2-fork too, for two reasons. Only then does F18's comparison apply to the fork, and
  only then can R12's `declaration:` line say what was found. Rejected: read the primary checkout's working tree or the index. An uncommitted delete would
  switch the refusal off, and an untracked copy on one machine would switch it on, and neither is
  repository policy. Rejected: read the branch being landed, or the worktree's HEAD. The branch
  under the check could delete the declaration and land unrefused. Rejected: read
  the truth remote's `refs/remotes/<name>/main`. It exists only after a fetch, under a remote name that is truth in
  one shape and absent in another, and it is a second source for one fact, while local `main`
  mirrors it by the procedure's own mirror step. Rejected: the file's presence alone declares.
  A file whose content says something else would still refuse, so the refusal would not report
  what the file says (`P-TrustworthySignal`). Rejected: read an unreadable or malformed
  declaration, or a missing `main`, as no declaration. That fails open: the `remote-case-unbuilt`
  that follows sends the reader to push on the one remote. Rejected: a second accepted value, such as
  `landing = "branch"` as an explicit non-declaration. No consumer exists (`V-Simplicity`), and
  the need announces itself, because such a file refuses `merge-declaration-invalid`
  (`P-Defer` DF1). Rejected: let a declaring CASE 1 proceed. The trunk of a repository whose
  policy is the fork shape would take a commit that never went through a fork: the wrong case
  succeeding (§3). The cost: a declaring clone whose remotes were removed cannot land locally.
  Rejected: skip the read in CASE 2-fork (§1.3). Rejected: `canonical` as a URL. It would put
  transport and possibly credential bytes into a committed file that R50's output rule would then
  have to guard, and the attribute compared is the repository, not how it is reached. Rejected:
  compare `canonical` with the fork's GitHub parent. That needs the network, which R11 rules out
  for classification. Rejected: compare `canonical` with the fork-role remote as well. R51 (c) already requires
  the fork-role remote to have the canonical-role remote's `<repo>` and another `<owner>`, the fork's owner is not
  repository policy, and R52 step (2) establishes the parent relation. Rejected: strip a trailing
  `.git` or `/` from `canonical`, as R50 (g) does for a URL path. That would give one repository
  two spellings in a file whose only reader is this check (`V-Simplicity`). The cost: a
  `canonical` written with `.git` refuses as a mismatch, which is loud. Named: `main` is resolved
  inside the topology check, in every shape, so a repository with no `main` reports
  `trunk-missing` before a predicate that used to come first, such as `repo-not-primary`. In CASE
  2 it reports `trunk-missing` where it reported `remote-case-unbuilt`, and in CASE 2-fork where
  it reported `remote-fork-unbuilt`. R52 gives the skill a route for it. Named: a repository whose
  forge default branch is not `main` now refuses `trunk-missing`, which is a hand-back. For a repository whose
  `main` exists and has no entry, step (3) leaves R51's result as it was, and the refusal's one
  change is its fourth line, `declaration: none`. The `truth:` line on step (1)'s refusal (F20,
  Warden's B): R52's `trunk-missing` route fetches from the truth remote, and without the line it
  had no repository to compare git's resolved URL with before that contact (`V-Security`,
  "Security is default-on, never opt-in"). It is R12's keyed line, in R12's form, so the skill
  reads it with the parser it already has (`V-Consistency`; `P-AgentPrimarySource`). Rejected:
  print the `push:` and `declaration:` lines as well. The declaration cannot be read without
  `main`, and the route contacts only the truth remote (`V-Simplicity`).
  Superseded (revision 6, as amended 2026-10-28 a fifth time): step (1)'s `trunk-missing` as
  R14's message alone, in every shape — the skill's route then had no `truth:` line to check
  git's resolved URL against before it fetched (F20).*
  - [ ] One remote `origin` = `https://github.com/acme/widget.git`, and `main`'s tip tree holding
    `.puck-merge.toml` with the content `landing = "fork"`, a newline, `canonical = "acme/widget"`
    and a newline (**the two-key declaration**): `land`, `delete-branch` and `delete-worktree`
    each exit 1 `remote-fork-required`. stderr is exactly one line, and it contains
    `.puck-merge.toml`, `landing = "fork"`, `origin`, `acme/widget` and
    `expects remotes origin and upstream`. No stderr line begins `truth:`, `push:` or
    `declaration:`, and R6's no-modification invariant holds.
  - [ ] One remote `upstream` = `https://github.com/acme/widget.git` with the two-key declaration
    (`canonical = "acme/widget"`): exit 1 `remote-fork-required`, and the line contains
    `upstream`, `acme/widget` and `expects remotes origin and upstream`. With `upstream` =
    `https://github.com/other/widget.git` instead: exit 1 `remote-not-canonical`, never
    `remote-fork-required`.
  - [ ] No remote, the two-key declaration (`canonical = "acme/widget"`) on `main`, and a branch
    `land` would otherwise land: `land` exits 1 `remote-fork-required`; the line contains
    `.puck-merge.toml` and `expects remotes origin and upstream`; `git -C <repo> rev-parse main`
    is its pre-run value.
  - [ ] `upstream` = `git@github.com:acme/widget.git` and `origin` =
    `git@github.com:peter/widget.git`, with the two-key declaration (`canonical = "acme/widget"`)
    on `main`: exit 1 `remote-fork-unbuilt`, and stderr is exactly four lines. Lines 1–3 are
    byte-identical to lines 1–3 of stderr for the same remotes in a repository whose `main` has no
    `.puck-merge.toml`. Line 4 is `declaration: fork`, and that other run's line 4 is
    `declaration: none`.
  - [ ] The same remotes, with `canonical = "Acme/Widget"` in place of `canonical = "acme/widget"`:
    exit 1 `remote-fork-unbuilt`, and stderr line 4 is `declaration: fork`.
  - [ ] `upstream` = `git@github.com:peter/widget.git` and `origin` =
    `git@github.com:acme/widget.git` (the roles swapped), with the two-key declaration
    (`canonical = "acme/widget"`) on `main`: `land` and `delete-branch` each exit 1
    `remote-not-canonical`. stderr is exactly one line, and it contains `.puck-merge.toml`,
    `canonical`, `upstream`, `peter/widget` and `acme/widget`. No stderr line begins `truth:`,
    `push:` or `declaration:`, and R6's no-modification invariant holds.
  - [ ] **A swapping override refuses.** `upstream` = `git@github.com:acme/widget.git` and
    `origin` = `git@github.com:peter/widget.git` (the default layout, correct), with the two-key
    declaration (`canonical = "acme/widget"`) on `main` and the local override
    `puck-roles.fork = upstream`, `puck-roles.canonical = origin` (R54): `land` and
    `delete-branch` each exit 1 `remote-not-canonical`; the line contains `origin`,
    `peter/widget`, `acme/widget` and `override`; no stderr line begins `push:`. The same
    override with no declaration exits 1 `remote-fork-unbuilt` with `truth: origin peter/widget`
    and `push: upstream acme/widget`, the residual R52 step (2) covers.
  - [ ] `upstream` = `git@github.com:other/widget.git` and `origin` =
    `git@github.com:peter/widget.git`, with the two-key declaration (`canonical = "acme/widget"`):
    exit 1 `remote-not-canonical`, and the line contains `other/widget` and `acme/widget`.
  - [ ] One remote `origin` = `https://github.com/other/widget.git`, with the two-key declaration
    (`canonical = "acme/widget"`): exit 1 `remote-fork-required`, not `remote-not-canonical`,
    because `origin` does not carry the canonical-role name.
    Superseded (amended 2026-10-31): the fixtures above with `origin` as the canonical repository
    and `fork` as the fork, the substring `expects remotes origin and fork`, the one-`upstream`
    case expecting `remote-fork-required` and the one-`origin` case expecting
    `remote-origin-not-canonical` — Peter's 2026-09-15 naming, reversed on 2026-10-31 (F21).
  - [ ] Each of these leaves a repository that does not declare: the two-key declaration
    (`canonical = "acme/widget"`) committed only on `<branch>`; the same content present only as
    an untracked file in the primary checkout. With one remote `origin` =
    `https://github.com/acme/widget.git`, `land` exits 1 `remote-case-unbuilt` in each, and
    stderr is byte-identical to the same fixture without the file. With no remote, `land` exits
    0 in the first.
  - [ ] Each of these leaves a repository that declares, with `main` holding the two-key
    declaration (`canonical = "acme/widget"`): the file deleted in the primary checkout's working
    tree, uncommitted; the deletion staged in the primary checkout's index (`git rm`),
    uncommitted; `<branch>` carrying a commit that deletes the file. With one remote `origin` =
    `https://github.com/acme/widget.git`, `land` exits 1 `remote-fork-required` in all three.
  - [ ] Each of these as the content of `.puck-merge.toml` on `main`, with one remote `origin` =
    `https://github.com/acme/widget.git`, exits 1 `merge-declaration-invalid`. stderr contains
    `.puck-merge.toml` and the `failed:` class named after each content. No stderr line begins
    `remote-case-unbuilt`, `remote-fork-required` or `remote-not-canonical`, and stderr
    does not contain `SECRETVALUE` or `secretvalue`. "With `canonical`" below means a second line
    `canonical = "acme/widget"`. The contents:
    empty → `failed: keys`;
    `landing = "fork"` alone, with no `canonical` key → `failed: keys`;
    `canonical = "acme/widget"` alone → `failed: keys`;
    `landing = "fork"` with `canonical` and a third line `mode = "x"` → `failed: keys`;
    `Landing = "fork"` with `canonical` → `failed: keys`;
    `landing = "fork"` with `Canonical = "acme/widget"` in place of the `canonical` line →
    `failed: keys`;
    `landing = "Fork"` with `canonical` → `failed: landing`;
    `landing = "forks"` with `canonical` → `failed: landing`;
    `landing = "SECRETVALUE"` with `canonical` → `failed: landing`;
    `landing = true` with `canonical` → `failed: landing`;
    `landing = ["fork"]` with `canonical` → `failed: landing`;
    the `canonical` line first, then `[landing]`, then `fork = true` → `failed: landing`;
    `landing: fork` → `failed: toml`;
    the single byte `\xff` → `failed: utf-8`;
    `landing = "fork"` with each of these in place of the `canonical` line, in turn →
    `failed: canonical`: `canonical = "acme"`, `canonical = "acme/widget/extra"`,
    `canonical = "https://github.com/acme/widget"`, `canonical = "acme/.."`,
    `canonical = "acme/wid get"`, `canonical = "acme/widget/"`, `canonical = ["acme/widget"]`,
    `canonical = "SECRETVALUE"`.
    With no remote, the first two contents refuse the same way.
  - [ ] Order of the classes: `landing = "forks"` and `canonical = "acme"` together, with one
    remote `origin`, exit 1 `merge-declaration-invalid` with `failed: landing`, and stderr does
    not contain `failed: canonical`.
  - [ ] `.puck-merge.toml` committed on `main` as a symlink whose target holds the two-key
    declaration (`canonical = "acme/widget"`), and separately as a directory holding a file:
    each exits 1 `merge-declaration-invalid` with `failed: mode`, and the message says the entry
    is not a regular file.
  - [ ] `main`'s root tree written with `git mktree` from the line
    `100664 blob <oid>\t.puck-merge.toml`, where `<oid>` is the two-key declaration's blob
    (`canonical = "acme/widget"`), and committed on `main`, with one remote `origin`: exit 1
    `merge-declaration-invalid` with `failed: mode`. Before the run, the test asserts that
    `git -C <repo> cat-file tree <tree>` begins with the bytes `100664 `, and it reports
    `inconclusive:` if they do not.
  - [ ] Each of these as the content, with one remote `origin` = `https://github.com/acme/widget.git`,
    exits 1 `remote-fork-required`. Each is a form of the two-key declaration with
    `canonical = "acme/widget"` unless it says otherwise:
    the two lines with no trailing newline; `landing="fork"` and `canonical="acme/widget"`;
    `landing = 'fork'` and `canonical = 'acme/widget'`; `"landing" = "fork"` and
    `"canonical" = "acme/widget"`; each line followed by ` # declared`; CRLF line endings; the
    `canonical` line before the `landing` line; `canonical = "Acme/Widget"`; the two-key
    declaration committed with mode `100755`.
  - [ ] With the two-key declaration's blob (`canonical = "acme/widget"`) stored as a loose object
    on `main` and that object's file made unreadable (`chmod 000`, restored in teardown), with
    one remote `origin`: exit 3 `operational-failure`, the message contains `.puck-merge.toml`,
    and `git -C <repo> rev-parse main` is its pre-run value. The test asserts the object is loose
    before the `chmod`, and reports `inconclusive:` if it is packed.
  - [ ] With `main` holding the two-key declaration (`canonical = "acme/widget"`): `origin` =
    `https://github.com/acme/widget.git` plus `ssh_origin` = `git@github.com:acme/widget.git`
    exits 1 `remote-shape-unrecognised`, and one remote
    `https://gitlab.example.com/acme/widget.git` exits 1 `unsupported-remote-host`. The
    declaration does not change either refusal.
  - [ ] A repository whose only branch is `trunk`, with one remote `origin` =
    `https://github.com/acme/widget.git`: `land` exits 1 `trunk-missing`, and no stderr line
    begins `remote-case-unbuilt`. With `upstream` = `git@github.com:acme/widget.git` and `origin` =
    `git@github.com:peter/widget.git` instead: `land` exits 1 `trunk-missing`, and no stderr line
    begins `remote-fork-unbuilt`.
  - [ ] In the two fixtures of the previous criterion, stderr is exactly two lines. In the first,
    line 2 is `truth: origin acme/widget`. In the second, line 2 is `truth: upstream acme/widget`,
    and no line begins `push:` or `declaration:`. With one remote `upstream` =
    `https://github.com/acme/widget.git` and only the branch `trunk`: `land` exits 1
    `trunk-missing`, and stderr line 2 is `truth: upstream acme/widget`. With no remote and only
    the branch `trunk`: stderr is exactly one line.
  - [ ] With one remote `origin` = `https://github.com/acme/widget.git`, no `.puck-merge.toml` on
    `main`, and `git config --local puck.landing fork` set: `land` exits 1 `remote-case-unbuilt`,
    and stderr is byte-identical to the same fixture without the config key.

- **R54.** The tool SHALL resolve two **role names**, the fork-role name (the remote work is
  pushed to) and the canonical-role name (the remote the trunk is mirrored from), from exactly one
  source: the variables `puck-roles.fork` and `puck-roles.canonical` in the repository's own
  config at libgit2's local level (`git2::ConfigLevel::Local`, the `.git/config` of the
  repository as the tool opens it, R11). A variable that is absent takes its default: `origin`
  for the fork role and `upstream` for the canonical role. The tool SHALL read every entry whose
  section is `puck-roles`, compared case-insensitively as git compares section names, at every
  level libgit2 reads for the repository (R50's range), and SHALL refuse `remote-roles-invalid`
  on the first of these that holds, checked in this order:
  (a) `level`: a `puck-roles` entry at any level other than local;
  (b) `keys`: a `puck-roles` entry that has a subsection, or whose variable is neither `fork` nor
  `canonical`;
  (c) `values`: more than one value for either variable;
  (d) `name`: a value that is not one or more bytes of `[A-Za-z0-9._-]` beginning with a byte of
  `[A-Za-z0-9]`, or a variable with no value (a bare `fork` line, which git reads as true);
  (e) `roles`: the two resolved names, defaults applied, are byte-equal;
  (f) `missing`: a variable that is set names no configured remote. A default is never checked
  this way, so a clone with one remote `origin` and no override is not refused.
  The refusal is exit 1 and a single stderr line. It names the class as `failed: <class>`, the
  key (`puck-roles.fork`, `puck-roles.canonical`, or the unknown key, its subsection and variable
  rendered byte by byte as R11 renders a remote name, since they are bytes the clone's writer
  chose), and the
  level as R50 (d) names levels. The messages for (b) to (f) name the level `local`. It prints a
  value only for (e) and (f), where the value has passed (d); for (e) it is the shared value. It
  gives the remedy `git config --local --unset-all <key>`, and
  `git config --show-origin --get-regexp '^puck-roles\.'` to find every entry. For (a) it gives
  the second only, because a local `--unset-all` cannot clear an entry at another level. R54 runs in every
  shape, after R11's environment check and R50, and before R51, which classifies under the names
  it resolves. R51's `remote-shape-unrecognised` message and R12's `remote-fork-unbuilt` first
  line say, for each role, whether its name is the default or the clone's override; R53's
  `remote-not-canonical` message says it for the canonical role, the one it compares.
  *Anchors: F21 — Peter, 2026-10-31: the GitHub standard names by default (activity 9599), names
  as configuration rather than code (9601), and the override personal and per clone (9604, *"if i
  want to change it for me in a repo to be different i can"*); `control-integrity` CI2 — the
  permitted keys, levels and name bytes are enumerated and everything else is denied; CI3 — every
  value of each variable and every entry of the section at every level is inspected, not the one
  value the library returns; CI4 — a misspelt variable refuses rather than reading as no
  override; CI1 — a value the grammar cannot read is a deny, at exit 1 because the answer is
  determinable (the R50 precedent, R6); `P-SecurityLayered`, "A check the actor it constrains can
  skip is never the boundary" — the override is written by the same agents the tool constrains,
  so it is never the boundary: in a declaring repository the boundary is `canonical` on `main`
  (R53 (7) and the swap argument there), and the server-side layer is not this spec's; `V-Consistency`
  — the override is read through the same library and the same levels as R11's and R50's config
  reads, and the one-sentence reason it lives in config while the declaration lives in `main`'s
  tree: the declaration is the repository's policy, which every clone must carry, and the role
  names are one operator's preference for one clone, by Peter's ruling; `V-Simplicity` — no new
  file and no new parser.
  Each class guards a fallback that would otherwise be silent. An ignored entry falls back to the
  defaults, and the defaults can assign the roles the other way round from what the operator set:
  the wrong case succeeding (§3). So an entry at another level, an unknown variable and a
  subsection all refuse rather than being skipped. git compares subsection names
  case-sensitively, so a subsection form such as `[puck-roles "x"]` is refused outright rather
  than matched. The name class begins with an alphanumeric because R52's procedures pass the role
  names to `git` as arguments, and a name beginning with `-` would be read as an option. (f)
  refuses an override that names nothing: the operator stated roles, and a clone where they
  cannot apply is misconfigured, not defaulted. (e) refuses in every shape, a one-remote clone
  included, although R51 (b) lets a single remote's name decide nothing: one name for both roles
  makes the push target the canonical remote, which is the configuration the fork shape exists
  to forbid, and the refusal is one `git config --local` away from fixed. Rejected: apply (e)
  only to the fork shape — the same override would then pass silently until a second remote is
  added (Cerberus, round 4, Domain Question 2).
  Rejected: the role names as keys in the committed `.puck-merge.toml` (Puck's suggestion of
  2026-10-31, before Peter's clarification). Peter ruled the override personal and per clone
  (9604), and a committed key applies to every clone. Rejected: an untracked file in the working
  tree. R15 counts an untracked file as dirt, so `land` would refuse `primary-dirty` in every
  clone that uses it, and hiding it needs a committed `.gitignore` entry, which is repository
  policy (§1.3), not a personal setting. It would also be a second format and parser. Rejected:
  read the override at the global, XDG or system level as well. Peter scoped it to one repository
  (*"for me in a repo"*), and a global key would apply it to every repository on the machine.
  Such an entry refuses (a) rather than being ignored, for the silent-fallback reason above.
  Rejected: a role attribute on each remote (`remote.<name>.<role-key>`). Two remotes could both
  claim one role, and that needs a conflict rule that the two-variable form cannot need.
  Rejected: let the fork-role remote be found by comparing owners with `canonical`. Only a
  declaring repository has a `canonical`, and a non-declaring one would then have no role source.*
  - [ ] No `puck-roles` entry, `upstream` = `git@github.com:acme/widget.git` and `origin` =
    `git@github.com:peter/widget.git`: exit 1 `remote-fork-unbuilt`, with line 2
    `truth: upstream acme/widget` and line 3 `push: origin peter/widget` (R12).
  - [ ] `origin` = `git@github.com:acme/widget.git` and `fork` = `git@github.com:peter/widget.git`,
    with `git config --local puck-roles.fork fork` and `git config --local puck-roles.canonical
    origin`: exit 1 `remote-fork-unbuilt`, with line 2 `truth: origin acme/widget` and line 3
    `push: fork peter/widget`.
  - [ ] Each of these, with the default-layout remotes of the first criterion, exits 1
    `remote-roles-invalid`, with stderr exactly one line containing the `failed:` class named
    after it, and nothing modified: `puck-roles.fork` set in a `.gitconfig` under a temporary
    `HOME` passed to the tool's process → `failed: level`, the line containing
    `puck-roles.fork` and `global`; `git config --local puck-roles.forks origin` →
    `failed: keys`; `git config --local puck-roles.x.fork origin` → `failed: keys`;
    `git config --local --add puck-roles.fork origin` run twice → `failed: values`;
    the line `fork = -x` under `[puck-roles]` in `.git/config` → `failed: name`;
    `git config --local puck-roles.fork 'a b'` → `failed: name`; a bare `fork` line under
    `[puck-roles]` in `.git/config` → `failed: name`; `git config --local puck-roles.fork
    upstream` alone → `failed: roles`; `git config --local puck-roles.canonical mirror` →
    `failed: missing`, the line containing `mirror`.
  - [ ] `git config --local PUCK-ROLES.fork origin` together with `git config --local
    puck-roles.canonical upstream`, over the default-layout remotes: exit 1
    `remote-fork-unbuilt` with line 3 `push: origin peter/widget` (the section name matched
    case-insensitively, the override equal to the defaults).
  - [ ] One remote `origin` = `https://github.com/acme/widget.git`, no override: exit 1
    `remote-case-unbuilt` (no default is checked by (f)). With `git config --local
    puck-roles.canonical upstream` added: exit 1 `remote-roles-invalid` with `failed: missing`.
  - [ ] One remote `origin` = `https://github.com/acme/widget.git`, with `git config --local
    puck-roles.canonical origin` and no other override: exit 1 `remote-roles-invalid`, stderr one
    line containing `failed: roles`, and nothing modified (the default fork-role name `origin`
    equals the override, and (e) applies in a one-remote clone).
  - [ ] Order against R51: `origin` and `ssh_origin` both naming `acme/widget`, with
    `git config --local puck-roles.forks origin`: exit 1 `remote-roles-invalid`, not
    `remote-shape-unrecognised`. Order against R50: the same with `origin` =
    `https://SECRETTOKEN@github.com/acme/widget.git`: exit 1 `remote-url-userinfo`.
  - [ ] No `remote-roles-invalid` stderr contains a value that failed (d): with the value `-x`
    the line does not contain `-x`.
  - [ ] A `[puck-roles "a<ESC>b"]` section holding `fork = origin`, written into `.git/config`
    with the byte 0x1b between `a` and `b`: exit 1 `remote-roles-invalid` with `failed: keys`;
    stderr contains `\x1b` and no byte 0x1b.

### 4.3 Trunk and primary checkout

- **R14.** The trunk SHALL be `refs/heads/main`, unconditionally. The tool SHALL NOT read
  `init.defaultBranch`, the primary checkout's HEAD, any file in the repository, or any option to
  choose it. The trunk SHALL be resolved by the same enumeration-keyed resolution as R5, so its
  identity carries the name as stored; if the enumeration has no `refs/heads/main` the tool refuses
  `trunk-missing`. *Anchors: F6; F13; `CLAUDE.md` at `3fdaff56…`; Glitch T-TOPO-06, T-TOPO-10;
  `V-Consistency` — one resolution discipline for both names, or the trunk is the one name still
  resolved by the path a filesystem may fold.*
  - [ ] A repository whose only branch is `trunk`: `land` exits 1 `trunk-missing`; nothing changes.
  - [ ] The same with `git config init.defaultBranch main` set: identical result.
  - [ ] A repository with `master` as its only branch and `init.defaultBranch=main`: identical result.
  - [ ] On a case-insensitive filesystem (precondition asserted as in R5), a repository whose only
    branch is `MAIN`: `land` exits 1 `trunk-missing`; nothing changes.

- **R15.** `land` SHALL refuse unless the primary checkout (a) has a symbolic HEAD, (b) that HEAD's
  symbolic target is `refs/heads/main` byte for byte, and (c) `git -C <repo> status --porcelain` is
  empty (untracked files count as dirt; ignored files do not). The tool SHALL NOT check out `main`
  itself. Each refusal names the primary checkout's absolute path; `primary-not-on-trunk`
  additionally names the branch HEAD is on.
  *Anchors: F5; activity 5029 F3 (both modes measured); `P-LeastAuthority` — the tool does not take
  the authority to move the operator's checkout in order to complete its task.*
  - [ ] Primary detached (`git -C <repo> checkout --detach`): exit 1 `primary-detached`; message
    contains `<repo>`.
  - [ ] Primary on branch `scratch-notes`: exit 1 `primary-not-on-trunk`; message contains `<repo>`
    and `scratch-notes`; afterwards `git -C <repo> symbolic-ref HEAD` is still
    `refs/heads/scratch-notes` and `git -C <repo> status --porcelain` is empty.
  - [ ] Primary on `main` with a modified tracked file: exit 1 `primary-dirty`.
  - [ ] Primary on `main` with an untracked file: exit 1 `primary-dirty`.
  - [ ] Primary on `main` with only an ignored file (listed in a **committed** `.gitignore`):
    proceeds (positive control for the ignored-file clause).
  - [ ] Primary on `main`, clean, branch landable: exit 0 with no prompt and no further input.

### 4.4 Branch preflight

- **R16.** `--branch` SHALL resolve per R5 to a resolved-branch identity, and that identity's
  canonical name SHALL NOT be `refs/heads/main` byte for byte — `branch-is-trunk`. The comparison
  is on the identity, never on the operator's string. *Anchors: R5; F13; `V-Simplicity` — landing
  the trunk onto itself is not a case. Superseded (revision 1): "SHALL NOT be `main`", satisfied by
  a byte compare of the operator's string — `MAIN` passed it and resolved to the trunk (5035 C1).
  Rejected: reporting `--branch MAIN` as `branch-is-trunk` (the expectation Glitch's four red tests
  carried, 5036) — that is the answer only a case-folding resolution can give, and the same
  invocation on a case-sensitive filesystem is `branch-not-found`; an identifier that depends on
  the filesystem is not a stable identifier (`P-AgentPrimarySource`).*
  - [ ] `--branch nope` (no such ref): exit 2 `branch-not-found`; message contains `nope`.
  - [ ] `--branch main`: exit 2 `branch-is-trunk`.
  - [ ] `--branch MAIN` on a case-insensitive filesystem (precondition asserted as in R5): exit 2
    `branch-not-found`, not `branch-is-trunk`; `main` untouched.

- **R17.** `land` SHALL refuse `branch-not-ahead` when the branch tip equals `main`'s tip or is an
  ancestor of it. *Anchors: `SKILL.md` `<preflight>` step 3; Glitch T-PRE-02, T-VER-03.*
  - [ ] A branch created from `main` with no commits: exit 1 `branch-not-ahead`.
  - [ ] A branch already landed by a previous `land` (tip == `main`): the second run exits 1
    `branch-not-ahead` and `git -C <repo> rev-parse main` is unchanged by it.

- **R18.** `land` SHALL refuse `base-moved` when `main`'s tip is not an ancestor of the branch tip
  (`git merge-base --is-ancestor main <branch>` exits non-zero). The tool SHALL NOT rebase, merge,
  or otherwise reconcile; the message SHALL state the number of commits on `main` not reachable
  from the branch (`git rev-list --count <branch>..main`) and the recovery command
  `git -C <wt> rebase main` (or, with no worktree, `git rebase main` on the branch). It SHALL NOT
  claim to know which paths conflict. *Anchors: F4 / activity 5028 ruling 2; `P-RaiseDontImprovise`;
  `V-Honesty` — a conflict set the tool never computed is not reported. Supersedes Glitch T-SQ-02's
  "reports the conflicting paths" and T-SQ-03's "lands successfully".*
  - [ ] Trunk gains one non-conflicting commit after the branch point: exit 1 `base-moved`; message
    contains `1` and `rebase main`; nothing changes.
  - [ ] Trunk gains one commit touching the same lines the branch touched: identical identifier and
    outcome; the worktree's `symbolic-ref HEAD` is still `refs/heads/<branch>`.
  - [ ] After the operator runs `git -C <wt> rebase main`, the same invocation exits 0.

- **R19.** A linked worktree is NOT required for `land`. When one has `refs/heads/<branch>` checked
  out, the tool SHALL discover it from the repository's worktree list (never from a path convention),
  matching each registered worktree's symbolic HEAD target against the identity's canonical name by
  byte equality, and SHALL refuse `worktree-dirty` unless `git -C <wt> status --porcelain` is
  empty. A registered worktree whose directory is absent is treated as no worktree (the
  removed-by-hand case, R36); one whose directory exists but cannot be opened, or whose status
  cannot be computed, is exit 3 `operational-failure` — never skipped. When none holds the branch,
  `land` proceeds and the report says `worktree: none`. *Anchors: `SKILL.md` `<preflight>` step 1
  (paths are not derivable from branch names — 0 of 3 matched when measured); closes Glitch G3;
  `V-Simplicity` — the tool needs nothing from the worktree except that it be clean; F13 and 5036
  (discovery compared the operator's string, so `FEAT` matched nothing and the registration was
  left orphaned at `0000000` after the delete); 5035 M2 (an unopenable worktree was skipped with
  `continue`, silently bypassing the cleanliness guard) — `control-integrity` CI1, an inability to
  evaluate is a deny.*
  - [ ] Branch checked out at a UUID-named worktree directory: `land` exits 0 and the report's
    `worktree:` line contains that directory's absolute path.
  - [ ] Worktree with a modified tracked file: exit 1 `worktree-dirty`; message contains `<wt>`.
  - [ ] Worktree with an untracked file named `MERGE_MESSAGE`: exit 1 `worktree-dirty` (see R22).
  - [ ] Branch with no worktree, one commit ahead: exit 0; report contains `worktree: none`.
  - [ ] Worktree directory made unreadable (`chmod 000`, restored in teardown): `land` exits 3
    `operational-failure`; `git -C <repo> rev-parse main` is unchanged.

### 4.5 Delivery shape and the commit

- **R20.** The tool SHALL NOT infer how many deliveries a branch holds from commit subjects. The
  landed shape is declared by the operator: with `--message-file`, the whole range `main..<branch>`
  collapses to **one** commit carrying that message (R21); with `--as-is`, every commit in the range
  lands unchanged (R22); with neither and exactly one commit in the range, that commit lands
  unchanged; with neither and two or more commits, the tool refuses `shape-undeclared`, naming the
  count and both options. *Anchors: F10 and F11 — activity 5028 ruling 1 established that a typed
  subject does not make a separate delivery, so delivery count is a judgment, and
  `P-GuaranteeByMechanism`'s boundary ("mechanism over convention, not over judgment") puts it with
  the operator; `P-CheckCoversTheClaim` CC1(a) — a subject-format heuristic is keyed on format, not
  on delivery identity. Rejected: the de-facto rule at `libs/merge-core/squash.rs` (`typed == total`
  lands as-is, `2 <= typed < total` refuses, otherwise collapse) — it refused the very branch Peter
  ruled collapses (four typed of five), and its silent success case lands N commits on the trunk when
  the operator meant one, which cannot be undone without rewriting `main`. **Cost, stated:** every
  multi-commit branch needs one flag; the tool never "just does the right thing" on a branch of N
  clean deliveries without `--as-is`.*
  - [ ] Three WIP commits, no flag: exit 1 `shape-undeclared`; message contains `3`,
    `--message-file`, and `--as-is`.
  - [ ] Three commits, `--message-file`: exit 0; `git -C <repo> rev-list --count <prev_base>..main`
    is `1`.
  - [ ] Three commits each carrying `#NNNN`, `--as-is`: exit 0; the count is `3`.
  - [ ] One commit carrying `#NNNN`, no flag: exit 0; the count is `1`;
    `git -C <repo> rev-parse main` equals the pre-run `git rev-parse refs/heads/<branch>`.
  - [ ] One commit, `--message-file`: exit 0; count `1`; `main`'s tip is a new commit whose tree
    equals the pre-run branch tip's tree and whose message is the file's (R23).

- **R21.** The collapsed delivery commit SHALL have exactly one parent, equal to the pre-run
  `main` tip; a tree byte-identical to the pre-run branch tip's tree; author and committer from the
  repository's effective `user.name`/`user.email`; and the message from R23. *Anchors: `SKILL.md`
  `<squash>` (the tree is what is being landed; the pinned base is what makes the parent right);
  Glitch T-SQ-01.*
  - [ ] `git -C <repo> cat-file -p main` shows exactly one `parent` line and it equals the pre-run
    `main`.
  - [ ] `git -C <repo> diff --quiet <pre-run-branch-tip> main` exits 0 (content, not filename
    presence).
  - [ ] A file deleted on the branch is absent from `git -C <repo> ls-tree -r --name-only main`.

- **R22.** `--message-file` SHALL be the **only** message input. There SHALL be no fallback to an
  untracked `MERGE_MESSAGE` (or any other file) in the worktree or repository; such a file is
  ordinary dirt under R19. *Anchors: activity 5030 D2 and 5029 (the fallback was unreachable by
  construction — the cleanliness check flags the file it would read); `V-Simplicity`;
  `P-TrustworthySignal` — a documented mechanism that cannot fire is a defect, not a feature.
  Rejected: exempting `MERGE_MESSAGE` from the cleanliness predicate — a carve-out in a guard, and a
  file discovered by name in a tree the operator controls is exactly the class R5 removes.
  Supersedes Glitch T-MSG-01 and `SKILL.md` `<commit-message>` line 269.*
  - [ ] Two WIP commits, an untracked `MERGE_MESSAGE` in the worktree, no `--message-file`: exit 1
    `worktree-dirty`; `git -C <repo> rev-parse main` unchanged.
  - [ ] The same with `--message-file` pointing outside the worktree and the `MERGE_MESSAGE` file
    removed: exit 0 and the commit message is the flag's file content.

- **R23.** The message file's content SHALL be written to the commit **verbatim**, with exactly
  these transformations and no others: leading blank lines and trailing whitespace are removed and a
  single trailing newline is appended. Lines beginning with `#` are **preserved** (they are not
  comments — this differs from `git commit -F`'s default cleanup and matters because `#NNNN` at
  column 0 is the common shape). The subject (first line after cleanup) SHALL be non-empty; a file
  that is empty or whitespace-only, or unreadable, is refused before any modification. The tool SHALL
  NOT compose, infer, or alter a subject or type. *Anchors: F10 (body is operator input); activity
  5029 F8 (an empty message was committed); F2. Supersedes Glitch T-MSG-02/T-MSG-02b (majority-type
  inference) — no inference exists.*
  - [ ] File `feat: x\n\n#3514\n`: `git -C <repo> cat-file -p main | sed '1,/^$/d'` (the raw
    commit body) equals `feat: x\n\n#3514\n` byte for byte. ⚠ `git log -1 --format=%B` appends its
    own trailing newline and returns one byte more — measured on this repository 2026-09-07, 772
    against 771 — so it is not the instrument for a byte-identity claim (5036; revision 1's
    illustrative command was that one, and the requirement was right while the command was not).
  - [ ] File `\n\nfeat: x\n#3514\n\n\n`: the stored message is `feat: x\n#3514\n`.
  - [ ] Empty file: exit 2 `message-empty-subject`; nothing modified.
  - [ ] Whitespace-only file: exit 2 `message-empty-subject`.
  - [ ] Nonexistent path: exit 2 `message-unreadable`; message contains the path.
  - [ ] `git -C <repo> fsck --strict` after a collapse reports no error on the new commit.

- **R24.** Every commit the tool lands SHALL carry a task number — the pattern `#` followed by one
  or more ASCII digits — anywhere in its subject or body. For a collapse, the check runs on the
  cleaned message (R23) and refuses `message-task-number-missing` (exit 2). For `--as-is` and the
  single-commit case, it runs on every commit in `main..<branch>` and refuses
  `commit-task-number-missing` (exit 1), naming each offending commit's full SHA. The check runs
  before any ref write. *Anchors: F7 / activity 5028 ruling 3; `CLAUDE.md` at `3fdaff56…` (the
  commit carries the task number; measured 8 of 30 under prose enforcement);
  `P-GuaranteeByMechanism`.*
  - [ ] Message `feat: x\n` (no number): exit 2 `message-task-number-missing`; nothing modified.
  - [ ] Message `feat: x (#3514)\n`: exit 0.
  - [ ] Message `feat: x\n\nrefs #3514\n`: exit 0.
  - [ ] `--as-is` with commits `a #1`, `b`, `c #3`: exit 1 `commit-task-number-missing`; message
    contains commit `b`'s full SHA and not `a`'s or `c`'s; nothing modified.
  - [ ] Single commit lacking a number, no flag: exit 1 `commit-task-number-missing`.
  - [ ] Single commit lacking a number, `--message-file` with a number: exit 0 (the re-message path
    is the recovery).

- **R25.** The tool SHALL NOT add, remove, deduplicate, or validate any trailer, including
  `Co-Authored-By`. *Anchors: F8.*
  - [ ] Message ending `Co-Authored-By: Claude <noreply@anthropic.com>\n`: the stored message
    contains that line exactly once.
  - [ ] Message without the trailer: the stored message does not contain `Co-Authored-By`.

- **R26.** A collapse SHALL refuse `commit-identity-missing` when no committer identity resolves
  from the repository's effective config; `--as-is` and the single-commit path need no identity.
  *Anchors: activity 5030 (variant reachable, zero coverage); `P-SecurityLayered` fail-closed.*
  - [ ] `user.name`/`user.email` unset at every config level, `--message-file`: exit 1
    `commit-identity-missing`; nothing modified.
  - [ ] Same repository, single commit, no flag: exit 0.

### 4.6 Landing

- **R27.** The fast-forward SHALL be a conditional reference update of `refs/heads/main` from the
  value recorded at preflight (`prev_base`) to the delivery tip, refusing if `main` no longer equals
  `prev_base` at write time. **The landing primitive itself** — the function that performs the
  write — SHALL verify that `prev_base` is an ancestor of the target before writing, regardless of
  what its caller checked. No merge commit is ever created; `merge.ff` and every other merge-related
  config value is not consulted. *Anchors: `SKILL.md` `<land-local>` (`--ff-only`, never a merge
  commit); activity 5029 F7 (the exported primitive could move the trunk backwards);
  `P-SecurityLayered` — a control fails closed on every surface, including the library boundary;
  Glitch T-LAND-01, T-TOPO-12.*
  - [ ] After a successful `land`, `git -C <repo> cat-file -p main` shows exactly one `parent`
    line (collapse) or the branch tip's own parents (`--as-is`); never two.
  - [ ] With `merge.ff=false` set repo-wide, a landable branch lands with no merge commit.
  - [ ] Library-boundary test: calling the landing primitive with a target that does not descend
    from `prev_base` returns an error and `refs/heads/main` is unchanged; a seeded removal of the
    ancestry check makes this test fail.
  - [ ] Library-boundary test: with `refs/heads/main` advanced by one commit between the preflight
    read and the landing write, the write returns an error mapped to `trunk-moved-during-run`,
    `refs/heads/main` is the advanced value, and the delivery object is not reachable from any ref.
  - [ ] **Probe required** (R40 (d)): the library exposes a conditional (compare-and-swap) reference
    update; if it does not, the implementation SHALL acquire the ref's lock, re-read, compare, and
    write under that lock, and the test above still holds.

- **R28.** Writes SHALL occur in this order and no other: (1) the delivery commit object, if
  collapsing; (2) `refs/heads/main` → delivery tip (R27); (3) the primary checkout's index and
  working tree (R29); (4) for a collapse, `refs/heads/<branch>` → delivery tip, conditional on the
  branch still equalling its preflight value; (5) the verify command, if given (R33). A failure at
  (1) or (2) is exit 1 or 3 with nothing modified. A failure at (3), (4), or (5) is exit 4 and names
  what moved. *Anchors: `V-Reversibility` — the trunk write is the atomic unit and everything after it
  is bookkeeping with a named recovery; closes Glitch G4 (a failed run leaves either nothing changed
  or a state the next run's R17/R18 predicates classify).*
  - [ ] After a collapse, `git -C <repo> rev-parse <branch>` equals `git -C <repo> rev-parse main`
    and `git -C <wt> status --porcelain` is empty.
  - [ ] After `--as-is`, `git -C <repo> rev-parse <branch>` is unchanged and equals `main`.
  - [ ] With a commit made in the worktree between preflight and step (4) (library-boundary test),
    exit 4 `branch-ref-update-failed`; `main` is at the delivery tip; `refs/heads/<branch>` is at the
    new worktree commit; stderr contains `prev_base:` and `rollback:`.

- **R29.** After the trunk ref moves, the tool SHALL bring the primary checkout's index and
  working tree to the delivery tip's tree — additions, modifications, **and deletions** — and SHALL
  then verify, by reading the repository back, that `HEAD` resolves to the delivery tip and the
  index and working tree match its tree; a mismatch is exit 4 `checkout-sync-failed`. The self-check
  SHALL range over **untracked entries** — its predicate is that `git -C <repo> status --porcelain`
  would be empty, untracked counted and ignored excluded, the same instrument R15 used — so a file
  the delivery deletes that survives on disk is a mismatch. The tool SHALL NOT change what `HEAD`
  symbolically points to (R15 guarantees it is already `refs/heads/main`). **Named window:** a
  change the operator makes to the primary's index or working tree between R15's clean check and
  this sync is discarded by the sync; the tool does not close that window and does not claim to.
  After the trunk ref moves and before the checkout, the tool SHALL rewrite the index so that it carries
  no extension libgit2 does not parse: libgit2 2.0.0 writes such an extension back unchanged, and
  one keyed by entry position (`FSMN`) then no longer matches the entries, on which git 2.54.0
  aborts. A rewrite that fails is `checkout-sync-failed`.
  *Anchors: F2; activity 5029 F3 and claim 5 (a post-sync tree check would have caught both modes);
  activity 5027 (the library's checkout never deletes — measured); `P-CheckCoversTheClaim` CC1(d) —
  the sync is verified by an independent read, not assumed — and CC1(a) key parity, the check is
  keyed on the working tree's content and not on the index's view of it; 5035 H1 — the self-check
  diffed without untracked entries, so a surviving deleted file was invisible and the fourth
  criterion below could not fire, a gate that gated nothing; with untracked entries in range the
  index-baseline invariant the sync relies on (5034 (e)) is checked on every run instead of
  documented (`P-GuaranteeByMechanism`); 5035 LOW, the `force()` window — named under `V-Honesty`
  rather than closed, because closing it means holding a lock across the operator's own tree.
  Superseded (revision 1): "the index and working tree match its tree" with the instrument
  unnamed — satisfied by a diff that excluded the one class the deletion pass produces.*
  - [ ] After a successful `land`: `git -C <repo> rev-parse HEAD` equals `main`;
    `git -C <repo> symbolic-ref HEAD` is `refs/heads/main`; `git -C <repo> status --porcelain` is
    empty; `git -C <repo> diff --quiet HEAD` exits 0.
  - [ ] A delivery that deletes a tracked file: the file is absent on disk in `<repo>` afterwards.
  - [ ] A primary index carrying an `FSMN` extension that marks an entry position the delivery
    removes, and a second unknown optional extension: after the sync `git -C <repo> ls-files`
    exits 0, `git -C <repo> status --porcelain` is empty and the index carries neither extension.
  - [ ] A delivery that adds a file in a new subdirectory: the file exists on disk with the
    committed content.
  - [ ] Library-boundary test with the deletion pass seeded out: the self-check fails, exit maps to 4,
    and stderr contains `rollback:`. The test asserts on the self-check the production code runs,
    not on a stronger instrument the test constructs (5035: the test asserted the support crate's
    own cleanliness check, stronger than the one sync computed, so the test was greener than the
    code it covered).
  - [ ] Black-box: a directory in `<repo>` made read-only (restored in teardown) such that the sync
    cannot write a file the delivery adds under it: exit 4 `checkout-sync-failed`; stderr contains
    `prev_base:` and `rollback:`; `git -C <repo> rev-parse main` is the delivery tip.
  - [ ] **Probe required** (R40 (e)): which library checkout call updates both index and working
    tree and whether it removes files absent from the target tree.

- **R30.** Every reference update `land` performs SHALL write a reflog entry whose message begins
  `puck merge land:`. The clause is scoped to `land`: `delete-branch`'s only reference operation is
  a delete, which removes the reflog a message would be written to, so the clause has no reachable
  instance there. Its recovery trail is elsewhere and is stated, and it differs by which R36
  conjunct proved the branch landed — the `landed-by:` line R36 prints is what tells a reader
  which applies. **Ancestry:** the deleted tip is an ancestor of `main`, under R37 the delete is
  conditional on the ref still holding that tip, and R35's `tip:` and `recover:` lines name it —
  the deleted commit stays reachable from the trunk and the report is the handle.
  **Patch-equivalence (R42):** the deleted tip is reachable from **no** ref once the branch ref and
  its reflog go; what `main` holds is, for each commit, a *matching* patch under another SHA —
  R42 proved a match is among `main`'s patches **up to location**, and §3's two residuals apply:
  a patch landed on `main` and later reverted there still matches (the content is in `main`'s
  history, not at its tip), and the same insertion into a repeated stanza matches (measured; the
  content may be at a different place, or in `main`'s history nowhere at all).
  The commit objects are therefore eligible for pruning on git's unreachable-object retention
  (`gc.pruneExpire`, whose documented default is two weeks — git's documentation, not measured
  here), and R35's `recover:` recreates the branch at `tip:` only while they survive; after that
  the handle is `main`'s own copies. What the delete discards on both paths is the branch's
  pre-landing reflog, the WIP a collapse squashed, which F11/R20 discard by design; on the
  patch-equivalence path it additionally discards the original commit objects, whose messages and
  authorship a rebase carried across onto `main`'s copies. *Anchors: `V-Observability`;
  `V-Reversibility` — "a path exists and was named": for `land` the path is the reflog, for
  `delete-branch` it is the trunk's own history plus the printed tip, and the conditional delete in
  R37 is what makes the printed tip true — and on the patch-equivalence path the named path is
  time-bounded and says so, under `V-Honesty`, rather than reading as permanent; 5035 (the clause
  had no reachable instance for `delete-branch`, and with the C2 gap that subcommand had no trail
  at all). **Open for Peter** (rejected revision 2; re-weighed revision 3; re-opened 2026-09-28, §9): writing the tip to a durable ref such
  as `refs/puck/deleted/<branch>` before the delete. Revision 2's reason — a new ref namespace that
  pins objects `main` already reaches and buys nothing once the delete is conditional — holds on
  the ancestry path and is false on the patch-equivalence path, where such a ref would be the only
  thing keeping the deleted objects alive past the prune window. It was then kept rejected on a
  different weighing: that what those objects hold beyond `main`'s copies is the original SHAs,
  because R42's confirmation makes "the content is in `main`'s history" a proven claim — with the
  landed-then-reverted residual leaving the content in history. **That weighing's premise was
  measured false on 2026-09-28** (§3, residual 2: the same insertion into a repeated stanza
  confirms, and the branch's change may exist on `main` nowhere), so the rejection is **not
  re-locked on a new argument**: the decision is **OPEN for Peter**, both options and the
  recommendation are in §9, and the build proceeds without the ref until he rules. The two
  earlier reasons stay on the record as the history of the rejection, not as its current basis.
  Rejected: a no-op update of `main` to write a reflog line — an entry on a ref that
  did not move is a signal that does not mean what it reports (`P-TrustworthySignal`).
  Superseded (revision 1): the clause stated for both subcommands, with `puck merge delete-branch:`
  as a message no write could carry. Superseded (revision 2): "under R36 the deleted tip is an ancestor
  of `main` … so the deleted commit stays reachable from the trunk" stated unconditionally — true
  of the only conjunct R36 then had, and false of the one F14 adds.*
  - [ ] `git -C <repo> reflog show main -1` after a landing contains `puck merge land:`.
  - [ ] `git -C <repo> reflog show <branch> -1` after a collapse contains `puck merge land:`.

- **R31.** Two concurrent `land` invocations against the same trunk SHALL result in exactly one
  success; the other exits 1 `trunk-moved-during-run` with nothing of its own modified.
  *Anchors: R27; `V-Reliability` — behaviour under contention is designed, not assumed.*
  - [ ] Two processes started against two landable branches in the same repository: exactly one
    exits 0; the other exits 1 with `trunk-moved-during-run`; `git -C <repo> rev-list --count
    <prev_base>..main` equals the winner's delivery count. (This is a stress check run by hand or in
    a non-gating job, not a CI-gating test — see R39.)

### 4.7 Verify

- **R32.** Whether or not `--verify-cmd` is given, the report (R34) SHALL carry `prev_base:` (the
  trunk's pre-run SHA, captured by the tool at preflight, never read from `ORIG_HEAD`) and
  `rollback:` with the exact command `git -C <repo> reset --hard <prev_base>`. In that line and in
  R35's `recover:`, `<repo>` SHALL be rendered so the line is a valid POSIX `sh` command for that
  path: single-quoted whenever it contains any character outside `[A-Za-z0-9_./-]`, bare
  otherwise. *(Amended 2026-11-03, `#4369`.)* That holds for a printable path. A path that is not
  printable, holding a control character or not valid UTF-8, is named in no command, and the line
  carries `none (a path cannot be printed: <path>)` instead
  (`docs/specs/2026-09-17-agent-memory-carry.md` R36). *Anchors: `SKILL.md` `<preflight>` step 5 and `<verify>` (prefer `prev_base` over
  `ORIG_HEAD`); Glitch T-VER-01, T-VER-02, T-VER-04; 5035 LOW — an unquoted path containing a
  space produces a command that does something other than what it reads as, which is a recovery
  instrument that does not mean what it reports (`P-TrustworthySignal`).*
  - [ ] `prev_base:` equals the pre-run `git -C <repo> rev-parse main` (40 hex).
  - [ ] After an unrelated `git -C <repo> reset --soft HEAD` following the landing, the value the
    tool printed still equals the pre-run `main` (the report is not re-derived from `ORIG_HEAD`).
  - [ ] Running the printed `rollback:` command returns `git -C <repo> rev-parse main` to
    `prev_base` and leaves `refs/heads/<branch>` untouched.
  - [ ] With `<repo>` containing a space: `sh -c "<the rollback: line's value>"` returns `main` to
    `prev_base`; the same for R35's `recover:` line after a delete.

- **R33.** When `--verify-cmd <cmd>` is given, the tool SHALL, after step (4) of R28, run
  `bash -c 'set -o pipefail; <cmd>'` with the working directory `<repo>`, forward the child's stdout
  and stderr to the tool's **stderr** as they are produced, and read the child's exit status
  directly. Exit 0 → report `verify: passed`. Non-zero → report `verify: failed exit <n>`, stderr
  first line `verify-failed:`, exit 4, and **no automatic rollback**. Spawn failure → exit 4
  `verify-failed` with the spawn error. *Anchors: `P-TrustworthySignal` — read what the check
  reported, and a pipeline's status is the last command's unless `pipefail`; `CLAUDE.md` at
  `3fdaff56…` (`just ci | tail -4` exits with `tail`'s status); activity 5030 B4 (hybrid: runs it,
  never auto-rolls back); `P-LeastAuthority` — a red gate is reported, not acted on.*
  - [ ] `--verify-cmd 'false | cat'`: exit 4; stderr first line begins `verify-failed:`; report
    line `verify: failed exit 1`; `git -C <repo> rev-parse main` is the delivery tip (not rolled
    back).
  - [ ] Positive control in the same test: `bash -c 'false | cat'` without `pipefail` exits 0.
  - [ ] `--verify-cmd 'echo hi >&1; echo err >&2; true'`: exit 0; the tool's stdout contains no
    `hi`; the tool's stderr contains `hi` and `err`; report contains `verify: passed`.
  - [ ] No `--verify-cmd`: report contains `verify: not run`; exit 0.
  - [ ] `--verify-cmd 'true'` with `PATH` emptied in the tool's environment: exit 4; stderr first
    line begins `verify-failed:` and contains the spawn error; the report's `verify:` line is
    `` failed spawn `true` ``; `git -C <repo> rev-parse main` is the delivery tip.

### 4.8 Reports

- **R34.** On stdout, `land` SHALL print **only** the following lines, in this order, one field per
  line as `<key>: <value>`, and nothing else on stdout under any outcome (diagnostics, warnings,
  and the verify child's output go to stderr):

  ```
  landed: <branch> -> main
  mode: local-ff
  commits: <N> -> <M>
  delivery: <sha40> <subject>
  prev_base: <sha40>
  head: <sha40>
  rollback: git -C <repo> reset --hard <sha40>
  worktree: left open at <abs-path>
  verify: not run
  ```

  where `<N>` is `git rev-list --count <prev_base>..<branch>` before the run, `<M>` is the number
  of commits landed (`1` for a collapse, `<N>` for `--as-is`), `delivery:` repeats once per landed
  commit oldest-first with the commit's first message line as `<subject>`, `head:` is the new
  `main`, `worktree:` is `left open at <abs-path>` or `none`, and `verify:` is `not run`,
  `` passed `<cmd>` ``, `` failed exit <n> `<cmd>` ``, or `` failed spawn `<cmd>` `` when the
  child could not be started (R33). `<branch>` in `landed:` is the resolved identity's canonical
  name with `refs/heads/` stripped — never the operator's string (F13). All SHAs are 40 hex. On
  exit 4 the report is still printed in full. *(Amended 2026-11-03, `#4369`.)* `<abs-path>` and
  every other value on stdout or stderr are rendered as `docs/specs/2026-09-17-agent-memory-carry.md`
  R36 states, and `rollback:` follows R32 for a path that is not printable. *Anchors: `SKILL.md` `<stop-and-ask>` "Report on
  success" (all five promised fields present — activity 5030 D4); `V-Consistency` — `brain` and
  `puck` print compact `key: value` text, and stdout is reserved for the machine-readable result;
  Glitch T-REPORT-01, T-VER-01. `mode:` is constant in v1 and kept because it is the field CASE 2 will
  vary; `worktree:` is always `left open` or `none` because of F9. 5035 LOW — the report echoed the
  operator's string, which is what made C1 invisible in a transcript and in the suite: a report
  that prints what was typed cannot show what was resolved (`P-TrustworthySignal`).
  Superseded (revision 1): `<branch>` unspecified as to source.*
  - [ ] Four WIP commits collapsed: stdout is exactly nine lines; line 3 is `commits: 4 -> 1`; line 4
    is `delivery: <sha40> feat: the real delivery` where `<sha40>` equals `git rev-parse main`.
  - [ ] Three commits `--as-is`: `commits: 3 -> 3` and three `delivery:` lines in the order of
    `git rev-list --reverse <prev_base>..main`.
  - [ ] Every line matches `^[a-z_]+: .+$` and no line is duplicated except `delivery:`.
  - [ ] With `--verify-cmd 'echo out'`: `out` does not appear on stdout.
  - [ ] The value after `landed: ` up to ` -> ` is byte-equal to the pre-run output of
    `git -C <repo> for-each-ref --format='%(refname:short)' refs/heads/<branch>`.

- **R35.** On stdout, `delete-branch` SHALL print only:

  ```
  deleted: <branch>
  tip: <sha40>
  recover: git -C <repo> branch <branch> <sha40>
  worktree: removed <abs-path>
  ```

  with `worktree:` being `removed <abs-path>` or `none`; `<branch>` in `deleted:` and `recover:`
  is the resolved identity's canonical name with `refs/heads/` stripped, never the operator's
  string (F13); `tip:` is the object id the identity captured, which R37's conditional delete
  guarantees is the value removed; `<repo>` in `recover:` is quoted per R32. The four lines are
  the same on both of R36's landed paths; which path fired is on stderr (`landed-by:`, R36), not
  here. *(Amended 2026-11-03, `#4369`.)* `<abs-path>` is rendered as
  `docs/specs/2026-09-17-agent-memory-carry.md` R36 states, and `recover:` follows R32 for a
  `<repo>` that is not printable; stdout is still four lines. *Anchors: `V-Reversibility` — the deleted tip's SHA is the recovery handle for the
  reflog-less state that follows a branch delete, and R37 is what makes it the true handle rather
  than a stale one (5035 C2: the printed `recover:` named a tip the delete had not removed); on the
  patch-equivalence path the handle is true while the objects survive pruning, and R30 states the
  bound — the line is not widened to carry it, because a fixed template whose fields vary by path
  is the shape revision 2 removed from R34 (`V-Consistency`); `V-Consistency` with R34; 5035 LOW
  (operator-string echo). Rejected (revision 3): a fifth stdout line or a suffix on `recover:`
  naming the prune window on the patch-equivalence path — it varies a machine-read contract by
  path for a fact R30 already states once and `landed-by:` already keys. Superseded (revision 1):
  `<branch>` and `tip:` unspecified as to source.*
  - [ ] After a delete, running the printed `recover:` command recreates `refs/heads/<branch>` at
    `tip:` — on the ancestry path, and on the patch-equivalence path when run immediately after the
    delete with no intervening `git gc` (S-DEL-7).
  - [ ] stdout is exactly four lines.
  - [ ] The value after `deleted: ` is byte-equal to the pre-run output of
    `git -C <repo> for-each-ref --format='%(refname:short)' refs/heads/<branch>`.

### 4.9 `delete-branch`

- **R36.** `delete-branch` SHALL evaluate, in this order, before any destructive step: R11/R13
  topology; R4 primary; R14 `main` exists; R16 the branch resolves to an identity whose canonical
  name is not `refs/heads/main`; that canonical name is not the primary checkout's symbolic HEAD
  target, byte for byte (`branch-checked-out-in-primary`); where a linked worktree holds the
  branch — R19's discovery, keyed on the canonical name, **extended for this verb to a
  registration whose `rebase-merge/head-name` or `rebase-apply/head-name` names the branch**,
  since git lists such a worktree as holding it while its HEAD is detached — R47's worktree-state
  guards (a rebase, merge, cherry-pick, revert or bisect in progress, or a per-worktree ref, is
  exit 3; another registration nested under `<wt>` is exit 1 `worktree-contains-worktree`); then
  **landed** (defined next). The memory carry and its check
  (`docs/specs/2026-09-17-agent-memory-carry.md` R29 and R21) run after **landed** and before any
  destructive step, as R48 places them. **Landed** —
  first, the identity's object id is an ancestor of `main` (`git merge-base --is-ancestor <branch>
  main`); when that answers no, every commit in `main..<branch>` is patch-equivalent to a commit
  on `main` under R42; and when R42 answers no, or declines because the range holds a merge
  commit, every entry of the branch's **committed population** (R45 (a)) is on `main` under R45;
  and, where the worktree exists, every entry of its **working-tree population** (R45 (b)) is on
  `main` under R45 — the two populations evaluated in one pass whenever either is non-empty, so
  one refusal, `branch-not-landed` with R46's report, names every entry that is not on `main`,
  committed or not, in one run. The ancestry test is unchanged from revision 2 and is never
  skipped; the fallbacks run only after it answered no, so a branch the tool itself landed (R28
  step 4) never reaches R42 or R45 (a). The predicate SHALL return the identity it proved landed —
  name and object id, the same type as before — together with which conjunct proved it, and R37
  consumes that identity and nothing re-resolved; R37 is unchanged by the fallbacks, since its
  conditional delete is keyed on the captured object id and not on how "landed" was established.
  On exit 0 the tool SHALL write to **stderr** exactly one `landed-by:` line — `landed-by:
  ancestry`, `landed-by: patch-equivalence <M>` (`<M>` the number of commits in `main..<branch>`,
  every one of which R42 classified `landed`) or `landed-by: content <F>` (`<F>` the size of R45
  (a)'s committed population, every entry of which is on `main`; `0` where the branch's commits
  net to no change in any entry) — and, only where the working-tree population was non-empty, one
  further line `working-tree: <K> uncommitted entries on main` (`<K>` ≥ 1, the population's size);
  R46's `ignored-removed:` line where it applies; stdout is R35's four lines and nothing else.
  *Anchors: F14; F15;
  F6; F13; `SKILL.md` `<cleanup>` (the three-conjunct predicate; `-D` only after the predicate
  answered); `P-SecurityLayered` — the widening is a change to a destructive guard, so the exact
  test stays first and the fallback is itself a closed enumeration of what may pass (R42, CI2);
  `V-Observability` — a new path on a production surface ships instrumented at first use, and
  `landed-by:` is the one signal that tells a transcript, a test and R30's recovery-trail reader
  which of two different recovery regimes applies; `V-Consistency` — the patch-equivalence
  predicate is the one `SKILL.md` `<case-2>` step 6 already names for the rebased-branch shape,
  now stated once for the tool; activity 5030 (`git cherry`'s rc trap is structurally absent under
  a library — a failure is an error, never empty data — which survives the widening because R42
  never spawns `git`); Glitch T-CLEAN-01, T-CLEAN-02; 5036 (`FEAT` fell through to
  `branch-not-landed`, a different guard, where `feat` refused `branch-checked-out-in-primary`
  correctly — the guard compared the operator's string). Revision 5: `V-Security` statement — "a
  control whose friction reliably drives bypass has failed as security, not merely as usability":
  the cleanliness refusal was skipped by hand on 17 trees in September and the pile reached 152
  (relayed, §1), and a usable control is the per-entry check, never a disabled one;
  `P-SecurityLayered` — the third tier is itself a closed enumeration of what may pass (R45 (c),
  CI2) and runs only after the two exact tiers answered no, so nothing a tighter tier proved is
  re-decided by a looser one; `V-Observability` — `landed-by: content` and `working-tree:` are the
  two new outcomes on this surface, instrumented at first use. Rejected (revision 5): keeping
  `worktree-dirty` as `delete-branch`'s refusal with a per-entry body — its condition on `land`
  (R19) is "any dirt" and would stay so, while here the condition became "dirt not on `main`"; one
  identifier for two conditions does not mean what it reports (`P-TrustworthySignal`), and
  `branch-not-landed` already names the condition the content pass decides. Rejected (revision 5):
  evaluating the working-tree population as a separate conjunct after the committed one — R8's
  first-failing rule would then name the committed entries and hide the uncommitted ones until a
  second run, and `#3641` asked for every entry not on `main` in one report.
  Superseded (revision 4): "`git -C <wt> status --porcelain` is empty — otherwise `worktree-dirty`" — satisfied exactly, it refused every tree whose uncommitted entries were already on `main` byte for byte, which is the class the September sweep found to be nearly all of them (relayed, `#3641`), and the refusal's cost was that the check was skipped by hand.
  Superseded (revision 4): "or `branch-range-has-merge` where R42 declines to evaluate because the range holds a merge commit" — a red branch merged into a green worktree before the green landed collapsed is an ordinary shape (`#3641`, item 1), and every such branch was refused on the merge alone when R45 can evaluate its tree. Rejected (revision 3): patch-equivalence
  as the only landed test, replacing ancestry — ancestry is exact, costs one graph walk, and
  carries none of R42's residuals, so removing it would trade a stronger proof for a weaker one on
  the branches the tool landed itself (`V-Simplicity` picks the smaller mechanism for the common
  case; `P-SecurityLayered`, a layer whose cost exceeds its risk reduction is not added — here the
  reverse, a layer already paid for is not removed). Rejected (revision 3): `landed-by:` on
  stdout — R35's four-line contract is machine-read and stays intact. Superseded (revision 1): "is
  not `main`" and "is not the primary checkout's HEAD" stated over the supplied name.
  Superseded (revision 2): "the identity's object id is an ancestor of `main` — otherwise
  `branch-not-landed`, naming `git rev-list --count main..<branch>`", with the rationale that the
  patch-equivalence outcome "cannot arise in CASE 1 because R28 step (4) makes the landed branch an
  ancestor" — satisfied exactly, it refused 12 of 26 non-ancestor branches in another repository whose every
  commit `git cherry` marked `-` (relayed, `#3704`); the rationale held only for branches the tool
  landed, and a rebase outside the tool is an ordinary CASE 1 event the spec had not considered.
  Superseded (revision 5): "then the memory guard `…` R21 (`memory-uncarried`; R48)" placed before **landed** — under revision 7 of the carry spec the guard checks a carry that writes into the primary store, and a carry run before **landed** would write for a branch the run then refuses at exit 1, which asserts nothing changed (R6).*
  - [ ] Branch with one unlanded commit: exit 1 `branch-not-landed`; message contains `1 of 1`;
    branch and worktree still exist.
  - [ ] Branch landed by `puck merge land` (collapse or `--as-is`), worktree clean: exit 0; stderr
    contains exactly one `landed-by:` line and it is `landed-by: ancestry`; stdout is R35's four
    lines.
  - [ ] Branch of three non-empty text commits; `main` gains one unrelated commit after the branch
    point and then `git -C <repo> cherry-pick` of each of the three — so
    `git -C <repo> merge-base --is-ancestor <branch> main` exits 1 and
    `git -C <repo> cherry main <branch>` prints three `-` lines and no `+` — worktree clean: exit
    0; `refs/heads/<branch>` is gone; the worktree is gone; stderr contains exactly one
    `landed-by:` line and it is `landed-by: patch-equivalence 3`.
  - [ ] Same fixture with a fourth commit on the branch that is on no `main` commit: exit 1
    `branch-not-landed`; message contains `1 of 4` and the fourth commit's full SHA, and not the
    other three SHAs; nothing modified; no `landed-by:` line.
  - [ ] Every exit-1 and exit-2 `delete-branch` scenario: stderr contains no `landed-by:` line.
  - [ ] Branch checked out in the primary: exit 1 `branch-checked-out-in-primary`.
  - [ ] Landed branch (ancestry) whose worktree holds an untracked file `notes.md` whose entry is
    at no path on `main`'s tip and in no commit of `<tip>..main`: exit 1 `branch-not-landed`;
    stderr is exactly two lines, `branch-not-landed: <branch>: 1 of 1 entries are not on main` and
    `  untracked absent notes.md`; no `commits:` or `landed-by:` line; the worktree directory still
    exists with the file; `refs/heads/<branch>` unchanged.
  - [ ] Landed branch (ancestry) whose worktree holds an untracked file `notes.md` byte-identical,
    mode included, to `notes.md` at `main`'s tip: exit 0; stderr carries `landed-by: ancestry` and
    `working-tree: 1 uncommitted entries on main`; `<wt>` and `refs/heads/<branch>` are gone.
  - [ ] Branch of three commits each changing a distinct file, squashed onto `main` by hand
    (`git -C <repo> merge --squash <branch>` then `commit`), so `git -C <repo> merge-base
    --is-ancestor <branch> main` exits 1 and `git -C <repo> cherry main <branch>` prints three `+`
    lines (precondition asserted, `inconclusive:` otherwise); worktree clean: exit 0; stderr
    contains exactly one `landed-by:` line and it is `landed-by: content 3`; branch and worktree
    gone; the printed `recover:` recreates the branch at `tip:` when run at once.
  - [ ] Branch `green` whose range holds a merge commit of branch `red`, with `main` holding one
    squash commit of `green`'s tree: exit 0; `landed-by: content <F>` with `<F>` equal to the line
    count of `git -C <repo> diff --name-only $(git -C <repo> merge-base green main) green`; the
    retired merge identifier (R7) appears nowhere on stderr.
  - [ ] Branch of two commits: the first changes `f` and is cherry-picked onto `main`, the second
    reverts `f` to the version it had two commits before the merge base (a version in `main`'s
    history and in no commit of `<tip>..main`): exit 1 `branch-not-landed`; stderr carries
    `  committed absent f` and a `commits:` block whose first line contains `1 of 2`; nothing
    modified.
  - [ ] Landed branch (ancestry), clean worktree, the primary checkout holding an uncommitted
    edit to `notes.md` (then restored): the run's outcome is identical to the clean-primary run —
    the comparison is against `main`'s tree objects, never the primary's working files.
  - [ ] Branch of two commits, the second reverting the first (`git revert`), so `git -C <repo>
    diff --quiet $(git merge-base <branch> main) <branch>` exits 0 and `git cherry main <branch>`
    prints two `+` lines (precondition asserted): exit 0; stderr contains exactly one `landed-by:`
    line and it is `landed-by: content 0`; branch and worktree gone.
  - [ ] Branch whose worktree is mid-rebase onto `main` (stopped on a conflict, HEAD detached,
    `git -C <repo> worktree list` naming the branch — precondition asserted): `delete-branch`
    finds the worktree and exits 3 `operational-failure` naming the rebase; the branch, the
    worktree and its `rebase-merge/` state are untouched. A seeded removal of the head-name
    discovery makes this test fail (the branch is then deleted with the worktree standing).
  - [ ] Landed branch (collapse path), worktree clean: exit 0; `git -C <repo> branch --list
    <branch>` is empty; `git -C <repo> worktree list` no longer lists `<wt>`; `<wt>` does not exist
    on disk.
  - [ ] Landed branch whose worktree was already removed by hand: exit 0; `worktree: none`.
  - [ ] Branch `feat` checked out in the primary, `--branch FEAT` on a case-insensitive filesystem
    (precondition asserted as in R5): exit 2 `branch-not-found`, not `branch-not-landed`; nothing
    modified.

- **R37.** The destructive steps SHALL run only after every R36 predicate passed, and for
  `delete-branch` there SHALL be exactly three, in this order (R47 states `delete-worktree`'s two,
  which are steps (1) and (2) below unchanged): **(1)** remove the linked worktree's **working directory** from
  disk (R38), where R36 found one whose directory exists; **(2)** remove its **registration**,
  `<reg>`; **(3)** the conditional delete of `refs/heads/<branch>`. Every gate is evaluated before
  step (1); nothing between the steps is a gate. Immediately before step (1), both verbs read
  the worktree's lock (§1.4). For `delete-branch` this is the first read of the lock, since R36
  does not read it, and for `delete-worktree` it is a re-read, since R47 already reads it. **Every
  read of a worktree's lock by `puck merge` or `puck home` SHALL be `merge_core::worktree::read_lock_entry`
  (`libs/merge-core/worktree.rs`), given the registration `<reg>`.** This holds for both verbs, and
  for `docs/specs/2026-10-16-puck-home.md` R9. (`libs/merge-core/worktree.rs#inspect_unlisted`'s
  `lstat` of `locked` only chooses the wording of a refusal made either way, and is not a lock
  read. `cmd/puck/status_facts.rs#read_lock` keeps its own read, pinned by `docs/specs/2026-11-03-puck-status.md` R4:
  a FIFO swapped in there hangs a read-only report and removes nothing.) It opens `<reg>/locked` once, read-only, with
  `O_NONBLOCK` and `O_NOFOLLOW`. It returns one of three outcomes:
  - **absent**, when that open fails with `NotFound`, and only then;
  - **present**, when the open handle's own type (`fstat`) is a regular file. The file is read from
    the same handle, at most 4096 bytes. The outcome carries the exact bytes, a trailing newline
    included, and decodes nothing. An empty file is present, with zero bytes: it is what
    `git worktree lock <wt>` writes with no reason, the commonest real lock;
  - **unreadable**, carrying its cause, in every other case: any other open error (a link at
    `locked`, dangling or not, fails with `ELOOP`), a handle that is not a regular file (a FIFO, a
    directory), a read error, or more than 4096 bytes.
  `merge_core::worktree::lock_git_cannot_read` SHALL answer, from that cause, whether git cannot read the entry: true
  for a FIFO, a directory, `EACCES` and a dangling link (a `stat` chooses the wording, and is not a lock read), false
  for anything else. A regular file over 4096 bytes and a link to a regular file are read by git as a lock, so `rm -r`
  would delete a lock git honours. A link to a FIFO, to a directory or in a loop is not: git follows it and hangs or
  fails. It is false all the same, because the allowlist is the four shapes and a link takes the `inspect` text
  (fail closed: `rm -r` is offered only for a shape named). `libs/merge-core/error.rs#lock_recovery` prints its
  `rm -r` clause only when true, and otherwise `Recover: <cause>; inspect <lock>`.
  The lock guard (`libs/merge-core/worktree.rs#guard_lock`) is built on it. Absent passes. Present
  refuses as `worktree-locked`, printing the reason with one trailing newline removed and the rest
  through `escape_path`, and naming no reason when the file is empty. Unreadable refuses as
  `worktree-lock-unreadable`. Both are exit 3, neither modifies anything, and neither names a verb: each says `then re-run the command` (`#4405`), since `puck home delete` and
  `delete-worktree` users read it too. Both verbs
  also re-read the removal target's identity, which their predicate already checked. The target
  must be a directory, not a link, whose `.git` file names `<reg>`. A
  missing or unreadable `<wt>/.git`, or one that names another registration, is refused as exit 3
  `operational-failure`, nothing modified. R48 raises the refusal to exit 4 when the carry wrote. Steps (1) and (2) SHALL each be verified by an
  independent read before the next step starts — `<wt>` no longer exists; `<reg>` no longer
  exists — and a step whose read-back fails is that step's failure. All three steps SHALL be keyed
  on the identity and the worktree R36 returned; nothing on this path re-resolves the name. Step (3)
  is a **conditional** delete of the ref at the captured object id — refusing if
  `refs/heads/<branch>` no longer holds it, exactly as R27 conditions the trunk write — and is the
  same on both of R36's landed paths, keyed on the captured object id and never on how "landed"
  was established. Outcomes, keyed on what has started: a failure in step (1) or (2) is exit 4
  `worktree-remove-failed`; a failure in step (3) after steps (1) and (2) completed is exit 4
  `branch-delete-failed`, the branch not deleted; **where R36 found no linked worktree**, step (3)
  is the only destructive step, its compare refusal is exit 1 `branch-moved-during-run` with
  nothing modified, and any other failure of it is classified by reading the ref back — still at
  the captured id, exit 3 `operational-failure`; not at it (moved, or gone), exit 1
  `branch-moved-during-run`. Every exit-4 outcome carries R44's state lines; the exit-1 outcome
  carries `tip:` and `current:` and no `recover:`. **Named window:** an uncommitted change made in
  the worktree between R36's cleanliness check and step (1) is discarded with it; a *commit* made
  in that window is what the conditional delete preserves. Revision 5 widens what passes R36 to a
  tree whose uncommitted entries are each on `main` (R45), so the window now also covers a write to
  such an entry after R45 hashed it: the hash is taken once, before any destructive step, and R46's
  `working-tree:` line is what tells a transcript the tree was dirty when it went. *Anchors: `P-SecurityLayered` fail
  closed; activity 5029 F9 — Warden's round-1 finding 9, "performs its irreversible step before its
  last gate, and the failure message does not name what was already destroyed", dispositioned
  MEDIUM/LOW across two review rounds and reproduced in production on day one (`#3520`); 5035 C2 —
  the predicate captured the tip and proved it landed, the delete re-resolved and removed whatever
  the ref then held; a commit interposed between them was destroyed with no reflog on either limb,
  and the printed `recover:` named the stale tip, a recovery instrument reporting a recovery it
  cannot perform (`P-TrustworthySignal`; `V-Reversibility` — the named path has to be a real one);
  `#3520`, measured 2026-09-07 — the library's prune removed the registration first and then
  failed on a built `target/`, so the directory stood on disk with `git worktree remove` answering
  `is not a working tree`, and the tool reported exit 3 with the registration already gone;
  measured 2026-09-08 with plain `git` 2.50.1 and **re-measured 2026-10-05 with git 2.54.0
  (Apple Git-157)**, each in a throwaway repository on this volume — `git worktree remove` on a
  clean worktree holding an undeletable ignored entry (`chmod 555` on its parent) exits 255, and
  afterwards `.git/worktrees/` is gone, the directory is present, `worktree list` omits it and the
  retry answers `is not a working tree`: the CLI produces the same orphan, so "match the CLI" is
  the shape being rejected, not the reference; and, both days, with the registration intact and
  the directory holding content the ignore rule no longer covers, `git worktree list` still names
  it, plain `remove` refuses (`contains modified or untracked files`), `remove --force` completes
  once the cause is cleared, and a directory-gone/registration-intact state is listed `prunable`
  and cleared by `worktree prune` — git's ordinary commands keep working at every failure point,
  which is the whole of what the order buys. `V-Reversibility` — "a path exists and was named": the
  registration is what lets every later command name the directory, so it is the last of the two
  to go; `V-Consistency` — a deliberate divergence from `git worktree remove`'s own order, its
  reason in one sentence: the CLI's order leaves a directory git cannot see on every failure of
  the larger step. `#3518` / 5038 H2 — exit 4 on a compare refusal that touched nothing is a false
  claim about what the tool did (`P-TrustworthySignal`; R6); `V-Consistency` —
  `trunk-moved-during-run` is already the exit-1 shape for a compare refusal that modified
  nothing, and the branch limb takes the same shape and name form. The no-worktree read-back rule's
  stated residual: a step-(3) failure that itself left the ref changed is reported as moved
  whichever hand moved it — accepted under `V-Honesty` by saying so here. What that residual costs
  differs by the R36 path: on the ancestry path the captured tip is an ancestor of `main`, so
  nothing is lost under either reading; on the patch-equivalence path (F14) the tip is reachable
  from no ref once `refs/heads/<branch>` is gone, so the exit-1 message's `tip:` line is the
  handle — `git -C <repo> branch <branch> <tip>` recreates it while the objects survive, under
  R30's prune bound — and the message still carries no `recover:`, because exit 1 asserts the tool
  modified nothing (R6) and a `current: gone` on this outcome is another hand's delete, or a
  failure the tool cannot tell from one; the hand that removed the ref printed its own recovery.
  Rejected: re-reading the ref immediately before step (1) and refusing exit 1 if it moved — it
  narrows a window it cannot close, the conditional delete already guarantees the ref survives,
  the residual cost is a re-attach the message names, and a second check for one property is a
  mechanism the first already carries (`V-Simplicity`). Rejected: the library's prune as the
  removal — it removes the registration first and cannot be told otherwise, and it is the call
  that failed (R40 (n)). Rejected: a removability pre-scan of the directory (every entry's parent
  writable, no immutable flag) so that a step-(1) failure becomes an exit-1 refusal — a walk of
  the tree before the walk that deletes it, which is not a guarantee (an entry can change between
  the two, and the one measured failure was not a permission), while the order already bounds
  what a step-(1) failure costs; the case that would revive it announces itself, because a
  step-(1) failure exits 4 `worktree-remove-failed` and the merge skill hands every exit 4 back
  (`V-Simplicity`; `P-Defer` DF1 — self-announcing, so neither deferred nor parked). Rejected: a
  `recover:` line on the exit-1 outcome — exit 1 is R6's "nothing changed" code, and a recovery
  command for a change the tool did not make is a signal that does not mean what it reports
  (`P-TrustworthySignal`); the `tip:` line carries the handle without the claim.
  The identity re-check is Puck's decision (`#4311` activity 8575, trust-then-retro), on Warden's
  finding M1 against the `#4311` port. With the library's prune retired, nothing read the target's
  identity again after the predicate. A directory swapped in at `<wt>` during that window would be
  removed by a recursive delete keyed on the registration's `gitdir` text. `P-SecurityLayered` —
  "a control that errors denies rather than passes through". The check is the identity half of
  the predicate's own guard (`libs/merge-core/worktree.rs#removal_target_guard`), run again beside
  the lock re-read. Rejected: completing the removal when `<wt>/.git` is missing, the reading Puck
  took in activity 8564 and reversed in activity 8575. It removes a directory whose identity
  nothing has re-read. Rejected: libgit2's prune outcome for the same state, where the directory
  stands, the registration is gone and the branch is deleted (R44).
  The one lock read is `#4346`, on Warden's finding in the `#4311` final-patch re-review (commit
  `dfddaca`). Its shape is the one `libs/merge-core/worktree.rs#guard_target_identity` uses for
  `.git` since `#4311`: one open with `O_NONBLOCK | O_NOFOLLOW`, the type judged on the handle, a
  capped read from that handle. `V-Consistency` — "The same problem gets the same shape".
  `P-SecurityLayered` — "a control that errors denies rather than passes through": every outcome
  but `NotFound` refuses. The 4096-byte cap is mine, equal to the `.git` read's `DOT_GIT_READ_CAP`
  (`V-Consistency`); a lock reason is one line. Leaving the bytes undecoded is mine: `guard_lock`
  needs the reason only to print it, and `puck home` compares the bytes and decodes them itself
  (`docs/specs/2026-10-16-puck-home.md` R9). The name is mine, chosen apart from
  `cmd/puck/home.rs`'s `DeleteRun::read_lock`, which is R9's step (2) and calls this function.
  Measured 2026-10-28 on this machine (Darwin 25.6.0,
  Python's `os.open` in a scratch directory): `O_NOFOLLOW` fails with `ELOOP` on a dangling link
  and on a link to a regular file, and under `O_NONBLOCK` a FIFO and a directory open at once and
  `fstat` names their type. A link to a regular file therefore refuses as
  `worktree-lock-unreadable`, where the guard followed it and refused as `operational-failure`;
  both are exit 3. Rejected: following a link to a regular file, which brings back a second
  by-name look at a path the check did not open. Rejected: keeping libgit2's
  `Worktree::is_locked` for `puck home`'s reads. It checks with `access(F_OK)`, so a dangling link
  reads as unlocked, and then opens by name without `O_NONBLOCK`, so a FIFO hangs it
  (`docs/specs/2026-10-16-puck-home.md` §1.4).
  `lock_git_cannot_read` is Warden's spec-stage finding: `rm -r` rests on "git cannot read this". Measured 2026-11-03
  (git 2.54.0, scratchpad): `git worktree remove` on a 4097-byte file and on a link to a regular file exits 128 *"cannot
  remove a locked working tree"*; on a dangling link, a directory or mode `000` *"failed to read"*; a FIFO hangs.
  `P-SecurityLayered` — a control "denies rather than passes through": the allowlist is the four shapes.
  The present-lock id is mine, on `#4346`'s open item. `V-Observability` — a signal that "reports a failure that
  did not occur" is "worse than no instrument". Rejected: keeping `operational-failure`, which says the tool failed
  when the tree is held. Exit 3 is the lead's ruling (2026-11-03). Rejected: exit 1, the row R6's text fits ("a guard
  predicate on repository state answered no"): the merge skill reads exit 1 as "fix and re-run", so a lead could
  unlock a live session's tree, where exit 3 hands back, today, as wanted (Warden's spec-stage M1). Checked for collision:
  `git grep worktree-locked -- cmd libs docs plugin-public` printed nothing before this entry (control:
  `worktree-lock-unreadable` over `cmd libs`, 14 lines). Dropping the verb is mine (`#4405`): `MergeError` does not know its caller.
  Sanctioned edits, the id only, every exit unchanged: `cmd/puck/tests/merge_content_tier.rs#r47_a_readable_lock_file_is_exit_3_operational_failure`,
  `cmd/puck/tests/memory_carry.rs` (the raised refusal and its control), `libs/merge-core/cleanup.rs`'s `a_readable_lock_refuses_and_removes_nothing` and
  `a_lock_taken_after_the_predicate_refuses_and_modifies_nothing`, `libs/merge-core/error.rs`'s `expected_exit_code`, `all_variant_samples` and
  `every_reason_id_is_in_r7s_closed_set`, and the id lists at `cmd/puck/tests/merge.rs#R7_TABLE` and in
  `cmd/puck/tests/merge_acceptance.rs#r7_reason_identifiers_observed_are_a_subset_of_the_closed_set`. A test named `exit_3` keeps that part of its name.
  Superseded (revision 6): §1.4's "present refuses as `operational-failure` (exit 3, as before)" — a held tree is a guard's no, not an apparatus failure (`#4346`).
  Superseded (revision 6): §1.4 build finding 1's "the lock is classified by `lstat`, then `stat`, then `read`. `lstat` NotFound is the only pass" — `stat` and `read` each look the path up again by name, so an entry swapped in after the `lstat` (a FIFO, after the type check) is read unchecked (`#4346`).
  Superseded (revision 1): ordering only, with no conditional write — the requirement was
  satisfied by a delete that honoured none of what the predicate established.
  Superseded (revision 3): "remove the linked worktree (its registration and its directory)" as
  one step, "a failure after the worktree was removed is exit 4 `branch-delete-failed`", and
  silence on the no-worktree shape — text that stood from revision 1 through revision 3 (revision
  3 changed only the predicate this requirement consumes); satisfied exactly, it let the
  registration go first and let a step that touched nothing report a modification.*
  - [ ] Library-boundary test with step (3) seeded to fail after steps (1) and (2) completed: exit
    maps to 4 `branch-delete-failed`; stderr carries `directory: <wt> removed`,
    `registration: <reg> removed`, `tip: <sha40>`, `current: <sha40>` equal to `tip:`, and
    `recover: git -C <repo> worktree add <wt> <branch>`; stdout contains nothing.
  - [ ] Library-boundary test with a commit made on `refs/heads/<branch>` between the predicate and
    the destructive steps, worktree present: exit maps to 4 `branch-delete-failed`;
    `refs/heads/<branch>` still exists and equals the interposed commit; stderr's `tip:` equals the
    captured pre-interposition tip and `current:` equals the interposed commit's SHA; a seeded
    removal of the condition makes this test fail; positive control in the same test: the same
    sequence without the interposed commit deletes the ref.
  - [ ] Library-boundary test, the same interposed commit with **no** linked worktree (the fixture's
    worktree removed with `git worktree remove` before the predicate runs): exit maps to 1
    `branch-moved-during-run`; `refs/heads/<branch>` equals the interposed commit; stderr's first
    line begins `branch-moved-during-run:`, `tip:` equals the captured tip, `current:` equals the
    interposed commit's SHA; stderr contains no `directory:`, `registration:` or `recover:` line;
    stdout contains nothing; `git -C <repo> worktree list` and `git -C <repo> status --porcelain`
    are byte-identical to their pre-run values; a seeded removal of the condition makes this test
    fail; positive control in the same test: the same sequence without the interposed commit
    deletes the ref and exits 0 with `worktree: none`.
  - [ ] Library-boundary test, no linked worktree, the ref deleted with `git update-ref -d` between
    the predicate and the destructive steps: exit maps to 1 `branch-moved-during-run`; stderr
    carries `current: gone`; `git -C <repo> worktree list` is unchanged.
  - [ ] Library-boundary test with step (1) seeded to fail — the removal returns an error, and
    separately the removal returns success with `<wt>` still present (the read-back case): exit
    maps to 4 `worktree-remove-failed` in both; `<reg>` still exists; `refs/heads/<branch>` is at
    the captured tip; stderr carries `directory: <wt> not completed` and
    `registration: <reg> intact`; a seeded reordering that removes the registration before the
    directory makes this test fail.
  - [ ] Library-boundary test with step (2) seeded to fail after step (1) completed: exit maps to 4
    `worktree-remove-failed`; `<wt>` does not exist; `<reg>` still exists; `refs/heads/<branch>`
    is at the captured tip; stderr carries `directory: <wt> removed`, `registration: <reg> intact`
    and `recover: git -C <repo> worktree prune`; running that command exits 0 and
    `git -C <repo> worktree list` no longer lists `<wt>`.
  - [ ] The step-(1)-seeded test and the no-worktree interposed-commit test above each also run on
    a fixture R36 proves by patch-equivalence (S-DEL-7's three cherry-picked commits onto an
    advanced `main`) and assert the identical exit code, identifier and stderr lines — the order
    and the read-backs do not depend on which conjunct proved the branch landed.
  - [ ] Black-box: with `.git/refs/heads/` made read-only (restored in teardown), `delete-branch`
    on a landed branch with a clean worktree exits 4 `branch-delete-failed`; `refs/heads/<branch>`
    still exists at its pre-run value; `git -C <repo> worktree list` no longer lists `<wt>`;
    `<wt>` and `<reg>` do not exist on disk; stderr carries `directory: <wt> removed`,
    `registration: <reg> removed`, `tip:`, `current:` equal to `tip:`, and
    `recover: git -C <repo> worktree add <wt> <branch>`.
  - [ ] Black-box: a landed branch, clean worktree, holding an ignored directory `target/locked/`
    with mode `555` and a regular file inside it (restored to `755` in teardown): exit 4
    `worktree-remove-failed`; stderr's first line names `target/locked`; stderr carries
    `directory: <wt> not completed`, `registration: <reg> intact`, `tip: <sha40>`,
    `current: <sha40>` equal to `tip:`, and `recover: git -C <repo> worktree remove --force <wt>`;
    `git -C <repo> worktree list` still lists `<wt>`; `<reg>` exists; `refs/heads/<branch>` is at
    its pre-run value. Then, in the same test, after `chmod 755`: the printed `recover:` command
    exits 0, `git -C <repo> worktree list` no longer lists `<wt>`, and a second `delete-branch`
    exits 0 with `worktree: none` — the ordinary command still worked, which is the property the
    order exists for.
  - [ ] Black-box, non-gating stress check as R31's: two `delete-branch` processes started together
    against the same landed branch with no worktree: exactly one exits 0; the other exits 1
    `branch-moved-during-run` with `current: gone` and no `recover:` line. (The deterministic form
    is the library-boundary criterion above; this row is what gives R7's producer check a black-box
    instance.)
  - [ ] **Probe required** (R40 (f)): whether the library's reference delete compares the on-disk
    value against the value the resolved reference carries; where it does not, the implementation
    SHALL acquire the ref's lock, re-read, compare and delete under that lock, and the tests above
    still hold. R40 (n) records why steps (1) and (2) are tool code.
  - [ ] Library-boundary test, `delete-branch`: on a landed branch with a clean worktree and no
    ignored memory, the predicate runs, then the test deletes `<wt>/.git`, then the destructive
    steps run. The result is exit 3 `operational-failure`. `<wt>` and `<reg>` exist, and
    `refs/heads/<branch>` is at the captured tip. The same holds when the test rewrites `<wt>/.git`
    to `gitdir: ` followed by another registration's path. Control, in the same test: with no
    interposition the steps complete. Each case also runs for `delete-worktree` on a clean detached
    worktree at `main`'s tip, with `<wt>` and `<reg>` as the assertions.
  - [ ] *(Added `#4346`.)* Library-boundary test of `merge_core::worktree::read_lock_entry` on a
    registration whose `locked` is, in turn:
    - absent: the outcome is absent;
    - written by `git -C <repo> worktree lock --reason 'claude session h (pid 1 start x)' <wt>`:
      the outcome is present, with bytes equal to `claude session h (pid 1 start x)\n`;
    - a regular file of exactly 4096 bytes: present;
    - an empty regular file, written by `git -C <repo> worktree lock <wt>`: present, with zero bytes;
    - a regular file of 4097 bytes, a directory, a dangling link, and a link to a regular file:
      each unreadable;
    - a FIFO made with `mkfifo`: unreadable. The call runs on its own thread, and the test fails if
      it has not returned within 10 s.
  - [ ] *(Added `#4346`.)* Library-boundary test of `guard_lock`: a link at `locked` to a regular
    file refuses `worktree-lock-unreadable`, exit 3; a regular `locked` file holding the bytes
    `pid \xff\n`, not UTF-8, refuses `worktree-locked`, exit 3, its text holding `pid \xff`; one holding `a\nb\n`
    prints `a\x0ab` on the one line; an empty one refuses `worktree-locked`, exit 3, naming no reason. Each message contains `then re-run the command` and not `delete-branch`. The existing
    `a_fifo_lock_refuses_within_a_bound_instead_of_hanging` and
    `a_dangling_symlink_lock_refuses_and_removes_nothing` pass unedited.
  - [ ] *(Added `#4346`.)* `lock_git_cannot_read` is true for a FIFO, a directory, mode `000` and a dangling link at
    `locked`, and false for a 4097-byte regular file and a link to a regular file. `lock_recovery`'s text holds `rm -r`
    on exactly the first four, and `inspect` on the last two.
  - [ ] *(Added `#4346`.)* A test in `libs/merge-core/worktree.rs` slices the bodies of `guard_lock` and
    `read_lock_entry` from the source, removes each `file.metadata()` and `handle_md.is_file()`, the handle
    forms `guard_target_identity` uses, and counts the lines left holding `fs::read`, `fs::metadata`,
    `fs::symlink_metadata`, `exists(`, `try_exists(`, `is_file(`, `metadata(`, `read_to_string`, `read_link`. It asserts
    `0`, and `1` on a seeded copy of the body holding `lock.exists()`, with the needles assembled from parts.
    `guard_lock`'s body calls `read_lock_entry`. A second test counts the lines of each body holding `open(`: `1`
    for `read_lock_entry`, `0` for `guard_lock`, and `2` on a seeded copy with a second open. It is a separate
    count because `read_lock_entry`'s one open is the thing "opens once" claims, so `open(` cannot sit in the
    zero-needle list above.

- **R38.** Worktree removal SHALL refuse on any uncommitted entry whose content is not on `main`
  (R36, R45) and SHALL then remove the working directory **in full** — every ignored file and directory included, whatever
  its depth or count, `target/` and `plugin/` the standing cases — as a guarantee of the tool,
  whichever library sits underneath (R40 (n)). It SHALL NOT follow a symlink at any depth below
  `<wt>`: a symlink is removed as a link and what it points to is untouched. After removal the tool
  SHALL read back that `<wt>` no longer exists (R37 step (1)). It SHALL NOT prompt, SHALL NOT take
  a flag that widens or narrows what it removes, and SHALL NOT change permissions or flags to get
  an entry removed — an entry it cannot remove is R37's step-(1) failure, reported as such. The
  removal SHALL run in this order: every top-level entry of `<wt>` except `.git`, then `<wt>/.git`,
  then `<wt>` itself. Before it removes `<wt>/.git`, the tool SHALL list `<wt>` a second time, and
  an entry other than `.git` in that listing is R37's step-(1) failure, naming the entry, with
  `<wt>/.git` left in place. So a failure on any other entry that the walk or the second listing
  finds leaves `<wt>/.git` in place, and R44's
  `recover: git -C <repo> worktree remove --force <wt>` stays valid.
  *Anchors: `P-Worktrees` statement — "Commit working files in the worktree while the work is open
  — teardown deletes an ignored file silently, so tracking is the only thing that survives it":
  canon places the guarantee on tracking and accepts that teardown removes ignored content, so a
  guard on ignored content would sit where canon says the guarantee is not; `P-Worktrees` statement
  — a worktree is "removed when that work closes", and every worktree in this repository that was
  built in holds a `target/`; `V-Reversibility` — "flag a change with no mitigation path either way
  as a load-bearing irreversible rather than blocking it": ignored content has no path back whether
  the tool removes it or the operator's `rm -rf` does, so this requirement names the removal as
  irreversible by design instead of refusing it; `#3520` — the library's prune could not remove a
  built `target/`, so the limb failed for every real Rust worktree, while the acceptance fixture
  held a single file `target/f` and passed, faithful in every respect but the one that mattered;
  measured 2026-09-08 with plain `git` 2.50.1 and re-measured 2026-10-05 with git 2.54.0 —
  `git worktree remove` on a worktree whose only content is a nested ignored
  `target/debug/deps/a.o` exits 0 and removes it, re-verifying the 2026-08-25 measurement
  `P-Worktrees` carries; `P-LeastAuthority` — the removal holds the authority its job needs (delete
  this directory) and no more: no `chmod`, no flag-clearing, no following a link out;
  `V-Observability` statement — "an instrument that reports success without verifying … is worse
  than no instrument": the removal call's return is a claim and the directory's absence is read
  back, the same discipline as R29's self-check. Rejected: refusing when the working directory
  holds content the prune cannot remove (`#3520`'s second candidate) — on a built worktree the
  predicate never passes, so the operator runs `rm -rf` by hand on the same content with none of
  R36's gates in front of it, which is the shape `#3518` records Forge naming (destruction moved
  out of the program and into the instruction the program prints), and it contradicts both
  `P-Worktrees` clauses above. Rejected: "match `git worktree remove`" stated as the mechanism —
  its `--force`-less semantics are R36 plus this requirement, so the phrase names the behaviour
  and not a mechanism, and its order is the one R37 rejects on measurement. Rejected (revision 1,
  kept): refusing on ignored files — every worktree in this repository carries `target/` and
  `plugin/`, so the predicate would never pass. The removal order is Puck's decision (`#4311`
  activity 8575, trust-then-retro), on Warden's finding H1 against the `#4311` port, measured on
  APFS. A recursive removal walks in `readdir` order and can unlink `.git` before it reaches the
  entry it cannot remove. R44 row 1's `recover:` then fails with exit 128, and
  `git worktree prune` leaves the `#3520` orphan. S-DEL-15 passed only because `target` came
  before `.git` in that order. `V-Reversibility` — the named recovery has to be a real one, and it
  depends on `.git`. Rejected: leaving the order to the walk, which makes the recovery depend on
  how the directory hashes.
  The second listing is Puck's decision (`#4311` activities 8630 and 8633, trust-then-retro), on
  Warden's round-2 Medium finding against the `#4311` fix. A single pass over the entries misses an
  entry created while the walk runs, such as `.DS_Store` or an editor's swap file. Removing `<wt>`
  then fails with `ENOTEMPTY` after `.git` has gone, which is H1's state reached a different way.
  `V-Reversibility`, as for the order. **Residual, named** by Warden in round 3 (activity 8651),
  and **accepted** in this amendment of 2026-10-28, on Puck's dispatch: an entry created after the second listing and before `<wt>` itself is removed
  still costs `.git`. The removal of `<wt>` fails with `<wt>/.git` already gone. The second listing
  narrows that window and does not close it, because a listing followed by a removal is two calls.
  `V-Honesty` statement — "a shaded report makes them unverifiable": without this sentence, the
  claim above that `.git` survives a failure would be wider than the mechanism behind it.
  The black-box `.git`-last criterion's fixture is Puck's decision (`#4311` activity 8610), on a
  gap Glitch found in the red phase (relayed). A recursive removal stops at its first error. So
  `.git` is lost only when the first undeletable entry in `readdir` order lists after `.git`. Where
  a locked name lists before `.git`, a walk in `readdir` order stops there and never reaches `.git`,
  and the criterion passes against the defect it exists to catch. `P-CheckCoversTheClaim` statement
  — "Give a zero a positive control": the test locks only names that list after `.git`, so a walk
  in `readdir` order does unlink `.git` before it fails. Where none of the three names lists after
  `.git`, further ignored names are created up to the stated bound, because listing order is the
  volume's own and three fixed names cannot promise one after `.git`. At the bound the fixture
  cannot show the defect, and the test fails instead of passing vacuously (amended 2026-12-24,
  `#4764`).
  Superseded (amended 2026-10-28, `#4311` activity 8610): the black-box criterion's fixture "holds
  ignored directories `.a/locked/`, `m/locked/` and `z/locked/`, each at mode `555`", all three
  locked whatever order they list in. On APFS that fixture passed against a removal in `readdir`
  order, for the reason above.
  Superseded (revision 4): "SHALL refuse on any untracked or modified file (R36)" — keyed on dirt rather than on loss, it refused trees whose every uncommitted byte was already on `main` (F15; relayed, 83 of 152 trees dirty or carrying other ignored files), and R46's `ignored-removed:` now names what this requirement removes unchecked.
  Superseded (revision 3): "SHALL delete ignored files without prompting", with no claim about
  depth, count, symlinks or read-back — text that stood from revision 1 through revision 3;
  satisfied by a single-file fixture and by a library call that removed a file and not a tree.*
  - [ ] Landed branch, worktree holding only a `target/` directory ignored by a committed
    `.gitignore`: exit 0; the directory is gone.
  - [ ] Landed branch whose worktree holds the `target/` that `cargo build` produced for a one-file
    binary crate committed on the branch (`Cargo.toml` and `src/main.rs`, no dependencies;
    `.gitignore` carrying `target/` committed on the branch; built in the worktree by the test
    before the run with `CARGO_TARGET_DIR` set to `<wt>/target`, so `target/` carries `cargo`'s own
    nested `debug/`, `.fingerprint/`, `deps/`, `incremental/` and `build/` trees): exit 0; `<wt>`
    does not exist; `git -C <repo> worktree list` no longer lists it;
    `git -C <repo> branch --list <branch>` is empty. This is the incident's shape; a synthetic tree
    is not a substitute for it.
  - [ ] Landed branch whose worktree holds an ignored symlink `link` → a directory outside `<wt>`
    that contains a regular file: exit 0; `<wt>` does not exist; the outside directory and its file
    still exist.
  - [ ] Library-boundary test: with the directory removal seeded to return success while leaving
    `<wt>` in place, the outcome is R37's step-(1) failure (`worktree-remove-failed`, `<reg>`
    intact), never exit 0 — the read-back, not the call's return, is what step (1) reports on.
  - [ ] Library-boundary test, in-crate in `libs/merge-core/worktree.rs`: `<wt>` holds `.git` and a
    regular file `plain.txt`. An entry `.DS_Store` is created in `<wt>` after the walk over the
    entries other than `.git` and before the second listing. The removal returns an error naming
    `.DS_Store`. Afterwards `<wt>/.git` and `<wt>/.DS_Store` exist, and `<wt>/plain.txt` does not.
  - [ ] Black-box, both verbs: a landed branch, and separately a clean detached worktree at
    `main`'s tip. The clean worktree holds ignored top-level directories `.a/`, `m/` and `z/`, and
    a committed `.gitignore` that ignores all three. After creating them, the test reads `<wt>`'s
    top-level listing in raw `readdir` order (`ls -f`, unsorted) and selects those of the three
    that list after `.git`. Where none of the three does, the test creates further directories
    `lk-<n>`, ignored by `lk-*/`, up to 8192, and selects those that list after `.git` (amended
    2026-12-24, `#4764`). At that bound the test fails with a message giving the listing's first
    entries and `.git`'s position; it is never skipped and never passes. In each selected
    directory only, the test creates
    `locked/` holding a regular file and sets `locked/` to mode `555`, restored to `755` in
    teardown. The verb exits 4 `worktree-remove-failed`.
    Afterwards `<wt>/.git` still exists, `<reg>` exists, and stderr carries
    `registration: <reg> intact` and `recover: git -C <repo> worktree remove --force <wt>`. After
    `chmod 755` on every locked `locked/`, the printed `recover:` command exits 0, and
    `git -C <repo> worktree list` no longer lists `<wt>`.

- **R42.** R36's patch-equivalence conjunct SHALL be computed in tool code over `git2`, with no
  `git` subprocess (R10), as follows. **(a) Range and counterparty set.** The branch-side set is
  every commit in `main..<branch>` — reachable from the identity's object id and not from `main`'s
  — enumerated in full. The counterparty set is every single-parent commit in `<branch>..main`,
  enumerated in full and bounded by the merge base and by nothing else: no count cap, no age cap,
  no truncation. Where the two tips have no merge base, the conjunct is not evaluated and R36
  falls to R45, as (b) does for a merge in range — R45 (a) then classifies every entry of `T`'s
  tree. **(b) Merge
  commits.** If any branch-side commit has more than one parent, the conjunct is not evaluated:
  the classification returns the **merge-in-range** outcome naming the full SHA of every such
  commit, R36 falls to R45, and R46's `commits:` block carries those SHAs where R45 refuses. A
  merge commit on the counterparty side is skipped and contributes no patch-id. **(c) Instrument.** A commit's patch-id
  is `git2::Diff::patchid` (libgit2 `git_diff_patchid`; `git2 0.22.0`, `src/diff.rs` line 250) over
  the tree diff from its sole parent's tree — the empty tree for a root commit — to its own tree,
  with default diff options. A branch-side commit is *candidate-matched* when its patch-id equals
  at least one counterparty commit's. **(d) Empty commits.** A branch-side commit whose diff has no
  file deltas is classified `unlanded` without consulting the counterparty set; its patch-id is
  never compared. **(e) Confirmation.** A candidate match is necessary and not sufficient. For each
  candidate pair the tool SHALL compare, in this order, stopping at the first stage that differs:
  **Stage 1** — the sequence of deltas by (status, old path, new path, old mode, new mode), in
  diff order, byte-equal. **Stage 2** — for every delta libgit2 flags binary, the old-side and the
  new-side blob id, both equal. **Stage 3** — for every other delta, the **per-line sequence** of
  the diff as libgit2 prints it, hunk by hunk: one entry per printed line, carrying the line's
  origin — `+`, `-`, context, each end-of-file marker origin (context-, add- and delete-side
  "no newline"), and one hunk-boundary entry per hunk header — and, for `+` and `-` lines only,
  the line's content. Context lines and hunk headers contribute their origin and no content, so a
  rebase's line-number shift and a whitespace change to nearby context do not enter, while the
  count of every line and its position **within its hunk** — a blank context line included — and
  every end-of-file marker do; a hunk's absolute position in the file is never pinned, by design,
  and §3's second residual is the measured cost of that. The sequence is compared as a sequence,
  entry by entry; two entries are never joined into
  one string. It is compared twice: **3a** with each `+`/`-` line's content stripped of every
  whitespace byte (the bytes patch-id also discards), and **3b** with full bytes. **The stage names
  the class:** a pair that differs at stage 1, stage 2 or stage 3a is an *unconfirmed* pair; a pair
  that passes 3a and differs at 3b is a *whitespace-only* pair — and provably so, because 3a
  established that the origin sequence and every non-whitespace byte of every changed line are
  equal, so what 3b sees is whitespace and nothing else. A branch-side commit with at least one
  confirmed pair is `landed`; one with no confirmed pair and at least one whitespace-only pair is
  `whitespace-differs`; one with no candidate pair, or with candidate pairs that are all
  unconfirmed, is `unlanded`. **(f) Outcome and message.** The
  conjunct holds iff every branch-side commit is `landed`. Otherwise R36 falls to R45, and where
  R45 refuses, R46's report carries the classification as its `commits:` block: `commits: <N> of
  <M> commits in main..<branch> are not on main`, `<N>` the count not classified `landed` and
  `<M>` the branch-side count, followed by one line per non-`landed` commit in `git rev-list
  --reverse` order: `  <class> <sha40>`, `<class>` being `unlanded` or `whitespace-differs`; the
  refusal's first line is R46's, never this block's. `<M>` is at least `1` on every path that reaches this
  conjunct — the ancestry test answered no, so the range is non-empty by construction — and the
  tool SHALL enforce that as a **runtime** check that fails closed: a branch-side count of `0`
  here is an invariant violation, refused exit 3 `operational-failure` before any classification
  is reported, never a debug-only assertion and never a `0 of 0` message. R7's table gains no
  identifier for a merge in range (revision 5 retired the one revision 3 gave it); R35's stdout is
  untouched. *Anchors:
  F14; R10 and §1.3 (no subprocess — the rc-128 trap stays structurally absent); `control-integrity`
  CI2 — the permit is a confirmed pair, enumerated, and every other shape (a merge, an empty diff,
  a candidate match that fails confirmation, an unrelated history) is denied by default; CI1 — a
  merge in range is an inability to evaluate, and an inability to evaluate is a deny; CI3 — every
  commit in both sets is inspected, never the tip alone; `P-CheckCoversTheClaim` — identity on a
  hit: a patch-id match proves a patch exists under that key modulo whitespace and line numbers,
  never that it is the same change, so the hit carries an independent identity check keyed on the
  attribute the claim is about (the changed bytes); key parity — an empty diff's patch-id is keyed
  on nothing, so a match on it is a match on nothing; `P-SecurityLayered` — a control fails closed,
  and the ceiling clause (a layer whose marginal cost exceeds its risk reduction is not added) is
  met by (e): one walk over a diff already computed, no state, no namespace, against the one class
  where the instrument says equal and the content differs; `P-AgentPrimarySource` and R11's
  precedent — a distinct condition with a distinct recovery carries a distinct identifier, so a
  merge in range is not reported as `branch-not-landed` with a count that would read as "N unlanded
  commits" — kept in revision 5 as the `commits: not classified — merge commit(s) in range:` form
  of the note, which carries no count.
  Superseded (revision 4): "refuse `branch-range-has-merge`, naming the full SHA of every such commit" — a terminal refusal on a merge left every red→green branch outside the tool, when the content tier can evaluate a tree whose range holds a merge (F15).
  Superseded (revision 4): "`branch-not-landed`'s first stderr line is `branch-not-landed: <branch>: <N> of <M> commits in main..<branch> are not on main`" — once R45 decides the refusal, a first line counting commits reports a basis the tool did not refuse on (`P-TrustworthySignal`); the lines survive as R46's `commits:` block.
  Superseded (revision 4): the `--allow-empty` criterion's "exit 1 `branch-not-landed`; `1 of 4`" and (d)'s "torn down by hand" cost — R45 evaluates such a branch by content, and the empty commit contributes no entry.
  Superseded (revision 4): "(a) … where the two tips have no merge base, the conjunct is not evaluated and the refusal is `branch-not-landed` with every branch-side commit classified `unlanded`" — it contradicted R45's unrelated-history criterion (Warden, round 2, finding 6); a missing merge base is an inability of *this* conjunct to evaluate, and R45 (a) evaluates the whole tip tree instead. Rejected: git parity on whitespace, with the residual named — the residual is exactly
  the destructive-guard case (a Python or YAML indentation change that never landed, deleted on a
  match), the confirmation costs one diff walk, and `V-Security`'s floor has no personal-project
  discount; parity survives as the *reference* the differential test measures against (R43).
  Rejected: comparing blob ids for text deltas — a rebase changes the old-side blob whenever `main`
  touched the file, so it would refuse most legitimately rebased commits; the changed-line content
  is what a rebase preserves. Rejected: a numeric cap on the counterparty set — a cap refuses in the
  safe direction, but a refusal the operator cannot fix by any action on the branch is a control
  whose friction drives bypass (`V-Security`); the merge base is the bound. Rejected: treating an
  empty commit as trivially landed — its patch-id equals every empty diff's, so the match would be
  keyed on nothing (`P-CheckCoversTheClaim` CC1(a)); the cost was that a rebased branch carrying an
  empty commit was torn down by hand — from revision 5 R45 evaluates such a branch by content and
  the empty commit changes no entry. Rejected (revision 3
  draft, built by Forge before this text landed): (e) with one class for every failed
  confirmation — "candidate pairs and no confirmed pair is `whitespace-differs`". Under R40 (i)
  as measured, two different binary edits to one path share a libgit2 patch-id, so the
  un-cherry-picked one was always a candidate, failed on the blob id, and was reported
  `whitespace-differs` — a label that does not mean what it reports (`P-TrustworthySignal`),
  since nothing about a binary blob is whitespace; the guard refused either way, so the defect
  was in the report, not the control. The stage-names-the-class rule replaces it. Rejected
  (revision 3 draft, second form, built by Forge in `#3704` round 2, before this text landed):
  stage 3 as "the ordered
  concatenation of the content of every line whose origin is `+` or `-`", with stage 2 on the
  new-side blob id only. Warden's review (H1, relayed by Puck 2026-09-28; **inferred** from the
  vendored libgit2 1.9.7 source, `src/diff.c:307-347` and `src/diff_print.c:755`, not yet run —
  R40 (m) is the run): patch-id strips every whitespace byte from every printed line, context
  lines and `\n` included, so a blank context line hashes to nothing, hunk positions never enter,
  and end-of-file "no newline" marker lines are skipped; a concatenation of changed-line content
  adds nothing that pins a changed line's position relative to a blank line. Fixture: base `f` =
  `a\n\nb\n`, branch `a\n\nx\nb\n`, `main` `a\nx\n\nb\n` — equal patch-ids, equal stage 1, equal
  concatenation (`x\n` on both sides), *confirmed*, `landed`, branch deleted while `main`'s file
  differs, and blank-line placement is meaningful in Markdown, YAML and Python literals. The
  weaker variant: a delete-side line at end of file with no newline runs into the next entry in
  a concatenation. And (L1) the sentence "a difference confined to line content can only be
  whitespace" was false — patch-id hashes origin plus stripped content, so `(+,"a-b") (+,"a")`
  against `(+,"a") (-,"b")` with a blank context line between gives equal ids and was labelled
  `whitespace-differs`; refused either way, label wrong. The per-line sequence with origin
  entries for every printed line, compared stripped and then full, closes both: H1's two origin
  sequences differ at 3a (`ctx ctx + ctx` against `ctx + ctx ctx`), and 3b's label is provable
  because 3a proved everything but whitespace equal. **Cost of stage 3's origin sequence, estimated
  not measured:** patch-id already hashes every non-blank context line's stripped content, so a
  candidate pair already agrees on non-blank context modulo whitespace; what the origin sequence
  adds is the count and position of blank context lines, hunk boundaries and end-of-file markers.
  The marginal refusal is therefore a blank line added or removed on `main` within the three-line
  context window of the branch's change, or a `main` change close enough to the branch's to merge
  or split a hunk — refused `unlanded`, the safe direction, and fixable by hand. That estimate is
  an inference from the diff algorithm's context rules; R43's ordinary fixtures are where it is
  checked. Rejected (Warden's (b)): comparing context lines' full bytes as well — it refuses when
  `main` re-indented context the branch commit never changed, content that is not the branch's
  and whose non-whitespace bytes patch-id already pinned; that friction is the `V-Security`
  bypass driver for no gain in what is proven. **The `--allow-empty`
  commits in R39's R37 race tests (`libs/merge-core/cleanup.rs`, read at
  `69d4bceec11a3b93f11d33c95d1e50e51facdc2a`) are unaffected:** they are interposed *after* the
  predicate returned, on a fixture the ancestry conjunct proved, and are checked by R37's
  conditional delete, which this requirement does not touch.*
  - [ ] Fixture as R36's third criterion (three cherry-picked commits): the library's
    classification, exposed per §6, returns `landed` for each of the three.
  - [ ] Same fixture plus a fourth commit on the branch whose content is on no `main` commit:
    classification returns `unlanded` for it and `landed` for the three; `delete-branch` exits 1
    `branch-not-landed`; stderr carries `  committed absent <path>` for the file the fourth commit
    changed (R46), then the line `commits: 1 of 4 commits in main..<branch> are not on main`
    followed by `  unlanded <sha40>` naming the fourth commit.
  - [ ] Branch with one commit that adds `x = 1\n` to `a.py`; `main` gains, by a separate commit,
    `    x = 1\n` at the same place in `a.py` — so `git -C <repo> cherry main <branch>` prints one
    `-` line (precondition, asserted by the test; where it prints `+` the test fails
    `inconclusive:` naming the precondition, so a green cannot be read as covering a divergence
    the instrument did not produce): `delete-branch` exits 1 `branch-not-landed`; stderr carries
    `  committed absent a.py`, a `commits:` line containing `1 of 1`, and a line
    `  whitespace-differs <sha40>`; nothing modified.
  - [ ] Branch whose range holds a merge commit (`git -C <wt> merge --no-ff` of a side branch), all
    other commits cherry-picked onto `main` and the side branch's files also at `main`'s tip: the
    classification returns the merge-in-range outcome naming the merge commit's full SHA, and
    `delete-branch` exits 0 with `landed-by: content <F>` — the retired merge identifier (R7)
    appears nowhere on stderr. Same fixture with one of the side branch's files absent from
    `main`: exit 1 `branch-not-landed`; stderr carries `  committed absent <path>` and the line
    `commits: not classified — merge commit(s) in range: <sha40>` naming the merge commit; nothing
    modified; `git -C <repo> branch --list <branch>` still lists it.
  - [ ] Three cherry-picked commits plus one `--allow-empty` commit on the branch: the
    classification returns `unlanded` for the empty commit and `landed` for the three;
    `delete-branch` exits 0 with `landed-by: content 3` (R45 (a)'s population is the three changed
    paths, each *identical* on `main`); nothing on stderr names the empty commit. Revision 4's
    expectation — exit 1 with `1 of 4` — is recorded on the requirement as superseded.
  - [ ] Branch rooted in an unrelated history (`git checkout --orphan`, one commit): exit 1
    `branch-not-landed`; message contains `1 of 1`; nothing modified.
  - [ ] Two commits on the branch that set `img.bin` to two different binary blobs, the first
    cherry-picked onto `main` and the second not: classification returns `landed` for the first
    and `unlanded` — not `whitespace-differs` — for the second. R40 (i) measured that the two
    share one `patchid` under libgit2, so the second is a candidate whose confirmation fails at
    (e)'s blob-id stage, and that stage classifies `unlanded`; the message line for it reads
    `  unlanded <sha40>`.
  - [ ] A commit on the branch that changes only `run.sh`'s mode to `100755`, with `main` holding a
    cherry-pick of it: `landed`; with `main` instead holding a commit that changes `run.sh`'s
    content and not its mode: `unlanded`.
  - [ ] **H1 fixture.** Base `f` = `a\n\nb\n`; the branch's one commit sets `f` to `a\n\nx\nb\n`;
    `main` gains a commit setting `f` to `a\nx\n\nb\n`. The test records what `git cherry main
    <branch>` prints (R40 (m)) and does not condition on it. `delete-branch` exits 1
    `branch-not-landed`; stderr carries `  committed absent f`, a `commits:` line containing
    `1 of 1`, and `  unlanded <sha40>`; nothing modified.
    Seeded control in the same test: with stage 3's context and hunk-boundary entries removed (a
    `+`/`-`-only sequence), the classification returns `landed` — the test then fails, and that
    run is recorded.
  - [ ] **End-of-file fixture.** `main`'s history: base `f` = `a\nb\n`; a first commit setting
    `f` to `a\nb` (no trailing newline) **and, in the same commit, adding an unrelated file
    `other.txt`**; then a second commit setting `f` to `a\nb\n` again. The branch, from the base,
    has one commit setting `f` to `a\nb` and touching nothing else. Classification of the branch
    commit: `unlanded` — whether or not it shares a libgit2 patch-id with `main`'s second commit
    (R40 (m)); the delete-side and add-side "no newline" marker entries differ in position at
    stage 3a (branch: hunk, context, `-b\n`, `+b`, delete-side marker; `main`'s second: hunk,
    context, `-b`, add-side marker, `+b\n` — Forge's measured line entries, relayed). At the
    library boundary the same fixture also shows the confirmation step directly: against `main`'s
    second commit the pair is *unconfirmed*; against `main`'s first commit, with `other.txt`
    removed from it, the pair is *confirmed*. **Why `main`'s first commit carries the extra file:**
    without it, the branch commit and `main`'s first commit are the same change from the same
    parent tree to the same target tree — every stage agrees — and the classification is
    `landed`, correctly: that is the §3 landed-then-reverted residual, the patch is among `main`'s
    even though `main`'s tip does not carry it (measured by Forge on the fixture as first written,
    `classify()` → `landed`; relayed). The extra file separates the first commit at stage 1, so
    the second commit is the only candidate that reaches stage 3a and the marker-position
    property is what decides the class. The fixture was amended, not the expected outcome.
  - [ ] **Binary add.** Branch adds `img.bin` with blob B1; with `main` holding a cherry-pick:
    `landed`; with `main` instead holding a commit adding `img.bin` with blob B2 (B2 ≠ B1):
    `unlanded`.
  - [ ] **Binary delete.** Branch deletes `img.bin` (blob B1 at the base); with `main` holding a
    cherry-pick: `landed`; with `main` instead first replacing `img.bin` by B2 and then deleting
    it: the branch commit is `unlanded` (stage 2, old-side blob id, where the patch-ids collide;
    no candidate otherwise — the class is `unlanded` either way, and the test asserts the class).
  - [ ] **Binary ↔ text.** Branch replaces text file `f` with content libgit2 flags binary; with
    `main` holding a cherry-pick: `landed`; with `main` instead replacing `f` with different binary
    content: `unlanded`. And the reverse: branch replaces binary `img.bin` with text `hello\n`;
    with `main` holding a cherry-pick: `landed`; with `main` instead replacing it with text
    `goodbye\n`: `unlanded`.
  - [ ] **Stage 1 as the refusing stage.** Under R40 (j) as measured, a mode difference changes
    the libgit2 patch-id, so no candidate pair reaching (e) from the CLI can differ only in mode
    and stage 1's mode comparison is unreachable from the process boundary under this library
    version. It is therefore tested at the library boundary: the confirmation step is callable on
    two commits directly, with no candidate filter (§6), and for two commits carrying the identical
    text change to `run.sh`, one with mode `100644 → 100755` and the other with the mode unchanged,
    it returns *unconfirmed* at stage 1. The same call with the mode change on both returns
    *confirmed*. This is the test that stage 1 refuses without the instrument's help — the property
    R40 (i) showed cannot be assumed from the instrument.
  - [ ] **`<M>` ≥ 1 fails closed.** Library-boundary test: the classification step called with a
    branch identity whose object id is an ancestor of `main` (empty range) returns an error the
    CLI maps to exit 3 `operational-failure`, and it does so under
    `cargo test -p merge-core --release` (debug assertions off); `grep -n 'debug_assert'
    libs/merge-core/patch_equivalence.rs` returns no line guarding the range count.
  - [ ] `grep -rn "Command::new(\"git\")" libs/merge-core` returns no match outside `#[cfg(test)]`
    code (R10's criterion, re-asserted over the new module).

- **R43.** `libs/merge-core` SHALL carry a **differential test** of R42's classification against
  `git cherry main <branch>`, the instrument the measurement behind F14 used, run in the test as a
  subprocess (permitted under R10 inside `#[cfg(test)]`). On each **ordinary fixture** — no merge
  commit in range, no empty commit, no whitespace-only divergence, no binary or mode-only change:
  (i) every branch commit cherry-picked onto an advanced `main`; (ii) the same plus one commit on no
  `main` commit; (iii) a branch wholly unlanded, `main` unmoved; (iv) a branch partly cherry-picked
  with `main` also carrying unrelated commits — the per-commit classification SHALL equal, commit
  for commit in `git rev-list --reverse main..<branch>` order, the `+`/`-` mark `git cherry`
  prints, `-` ⇔ `landed`, `+` ⇔ `unlanded`. Before comparing, the test SHALL assert `git cherry`
  exited 0 and printed exactly `<M>` lines; any other outcome fails the test with a first line
  `inconclusive:` — it SHALL NOT pass and SHALL NOT skip. Fixture (iii) is the **positive control**:
  every mark is `+` and every class is `unlanded`, and a test run in which (iii) is not red under a
  seeded removal of the whole classifier (every commit returned `landed`) does not count. Each
  **deliberate divergence** SHALL be its own test asserting both instruments' outputs: a merge in
  range (tool: the merge-in-range outcome; git: the outcome R40 (k) recorded); a whitespace-only
  divergence (tool: `whitespace-differs`; git: `-`, asserted as precondition per R42's criterion);
  an empty commit (tool: `unlanded`; git: `+` with no empty commit on `main`, `-` with one — R40
  (l)); a binary pair, the second edit not on `main` (tool: `unlanded`; git: `+` — R40 (i); the
  two instruments agree on the class while their patch-ids do not, and the agreement is
  manufactured by (e)'s blob-id stage); the H1 blank-line fixture (tool: `unlanded`; git: the
  mark R40 (m) recorded — `-` if Warden's reading of the source holds, in which case the two
  instruments disagree on the class and stage 3's origin sequence is what refuses). With R42
  (e)'s stage 3b seeded out, the whitespace test SHALL fail; with stage 2 seeded out, the binary
  test SHALL fail (the tool then says `landed` for a commit `git cherry` marks `+`); with stage
  3's context, hunk-boundary and end-of-file entries seeded out, the H1 test SHALL fail; with R42
  (b)'s merge check seeded out, the merge test SHALL fail; all four runs recorded. *Anchors: `P-CheckCoversTheClaim`
  — a zero (no `+` lines) licenses "landed" only after the same instrument returned a known non-zero
  on a control, which is the shape the `#3704` measurement itself took (a known-unlanded branch
  printed 11 `+`); key parity — the comparison is per commit, keyed on the classification, never on
  the two counts happening to agree; `P-TrustworthySignal` TS2 — the classifier is an enumeration
  that gates what may be destroyed, so it ships with the check that computed reality (git's own
  patch-ids) matches the declared classification; `P-VerifyInheritedState` — libgit2's "should
  generate the same IDs as upstream git" is a documented claim, measured under R40 to hold on text
  (h) and to **fail on binary** (i), which is why parity is asserted per commit by this test and
  never assumed from the library's documentation; `P-TestableByDesign` — the seam is §6's separately callable
  classification step, no test-only constructor. Rejected: a count-only comparison (`+` count equals
  `unlanded` count) — two errors that cancel pass it (`P-CheckCoversTheClaim`, key parity).
  Rejected: running `git cherry` inside the tool as a cross-check — R10, and the rc trap returns.*
  - [ ] `cargo test -p merge-core` runs one test per ordinary fixture (i)–(iv), each comparing
    per-commit, each asserting rc 0 and `<M>` lines from `git cherry` first, and one test per
    deliberate divergence, each asserting both instruments.
  - [ ] Fixture (iii)'s test is red under a seeded all-`landed` classifier; the whitespace test is
    red with (e)'s stage 3b seeded out; the binary test is red with stage 2 seeded out; the H1
    test is red with stage 3's origin-only entries seeded out; the merge test is red with (b)
    seeded out — five recorded runs in the completion report, each naming the seed and the
    failing assertion.
  - [ ] Every divergence test's git-side expectation cites the R40 probe letter whose recorded
    output it asserts.

### 4.10 Testability and probes

- **R39.** The in-process race windows — trunk advanced between preflight and the trunk write (R27);
  branch advanced between preflight and the branch write (R28 step 4); branch advanced between
  `delete-branch`'s predicate and its conditional delete (R37) — SHALL be verified at the
  **library boundary**: `merge-core` exposes the preflight read and each conditional write as
  separately callable steps, and a test drives the real code with a plain-`git` mutation interposed
  between them, asserting the refusal and the unchanged ref. Each such test SHALL carry a positive
  control (the same sequence without the interposed mutation succeeds) and SHALL be shown to fail
  when the guard it tests is seeded out. **No test-only seam** — no environment-variable pause, no
  `cfg(test)`-only constructor, no feature-gated hook — SHALL be added to the production crate. The
  black-box suite states these three properties as **not verified at the process boundary**, and
  that is acceptable because the property belongs to the write primitive, not to the CLI's sequence.
  *Anchors: `P-TestableByDesign` — the seam is the design's own boundary; "REJECTED: the test-only
  constructor as an acceptable seam"; `P-TrustworthySignal` TS1 — a scheduling-dependent black-box
  race test is a flake by construction; `P-CheckCoversTheClaim` — the suite states its range.
  Supersedes Glitch CW-1's proposed `PUCK_MERGE_TEST_PAUSE_AFTER_REBASE` seam.*
  - [ ] `libs/merge-core` has a test for each of the three windows meeting the three conditions
    above.
  - [ ] `grep -rn "PUCK_MERGE_TEST" libs/merge-core cmd/puck` returns nothing.
  - [ ] `cmd/puck/tests/merge_acceptance.rs` carries a module-level comment naming R39 and the
    three unverified-at-process-boundary properties.

- **R40.** The following library behaviours SHALL be established by a **probe** — a throwaway
  repository driven by the built library, result recorded in the completion report — before the
  corresponding requirement is reported as satisfied by the library rather than by tool code:
  (a) R5 exact-ref resolution with a shadowing tag present; (b) R9 no hook execution, including
  `reference-transaction`; (c) R23 empty-message rejection or acceptance by the commit API; (d) R27
  conditional reference update; (e) R29 checkout semantics for index, working tree, and deletions;
  (f) R37 conditional reference delete — whether the library's delete compares the on-disk value
  against the value the resolved reference carries; (g) R5 name reporting on a case-insensitive
  filesystem — whether a point lookup of `refs/heads/MAIN` reports `refs/heads/MAIN` or
  `refs/heads/main` as the reference's name, and whether the reference iterator reports the name
  as stored (the plain-`git` half is measured — `rev-parse` folds, `for-each-ref` does not — and
  the library half is the probe); **revision 3 adds five, each run before R42 is reported as
  satisfied:** (h) R42 (c) — `git2::Diff::patchid` on the parent-to-commit tree diff of a commit
  returns the same value as `git -C <repo> show <sha> | git patch-id --stable` prints (first
  field) for the same commit, on a text change; and for two commits differing only in leading
  whitespace on a changed line, the two `patchid` values are equal (so the whitespace-blindness
  R42 (e) exists to see past is measured under the library, not assumed from git's
  documentation);
  (i) R42 (e) — two commits that set the same path to two different binary blobs: whether their
  `patchid` values differ. **Measured 2026-09-28** (Forge, `libs/merge-core/patch_equivalence.rs`
  `probes` module; relayed by Puck, not re-run by the author): libgit2 gives the **same** id to
  both (`0b2df0d0…`), `git show <sha> | git patch-id --stable` gives distinct ids (`db191a57…`,
  `6d793edf…`), and `git cherry` marks them `-` and `+`. So libgit2's patch-id matches git's on
  text (h) and **diverges on binary** — the author's recollection that git hashes the blob ids
  of a binary pair held for git, and the assumption that libgit2 does likewise did not. Forge's
  explanation (a binary delta's patch text carries no blob id under default options) is an
  inference, not measured. Consequence: (e)'s blob-id stage is the only thing separating two
  binary edits, and R43's binary test seeds it out. (j) R42 (e) — a commit that changes only a
  path's mode (`100644` → `100755`, same blob): whether its `patchid` differs from a commit with no
  mode change, and whether `git cherry` marks such a commit `-` against a counterparty that changed
  the content but not the mode; (k) R42 (b) and R43 — what `git cherry main <branch>` prints for a
  merge commit in `main..<branch>`: a `+` line, a `-` line, or no line at all (the author's
  recollection is that `cmd_cherry` sets `max_parents = 1` and prints nothing for it — an
  inference, and the reason R42 refuses rather than trusting either instrument on a merge);
  (l) R42 (d) and R43 — what `git cherry` prints for an empty commit (`--allow-empty`) on the branch
  when `main` holds no empty commit, and when it holds one; (m) R42 (e) stage 3 and R43 — for
  the H1 pair (`a\n\nb\n` → `a\n\nx\nb\n` against `a\n\nb\n` → `a\nx\n\nb\n`) and the end-of-file
  pair (R42's criteria), whether `git2::Diff::patchid` gives equal ids, whether
  `git patch-id --stable` does, and what `git cherry` marks — Warden's reading of libgit2 1.9.7's
  `src/diff.c:307-347` and `src/diff_print.c:755` predicts equal ids and `-` for both pairs, and
  that reading is an inference until this probe runs; Forge runs it as a red test before the
  stage-3 fix, and R43's H1 divergence test asserts what it recorded. Each of (h)–(m) is a throwaway
  repository driven by plain `git` for the git half and by the built library for the library half,
  with both commands and their outputs recorded in the completion report. Where the library does
  not provide the behaviour, tool code SHALL, and the requirement holds either way. **Revision 4 adds one, recorded as measured
  rather than probed:** (n) R37/R38 worktree removal — whether the library's prune removes the
  registration before or after the working directory, and whether it removes a nested, populated
  ignored directory. (n) was measured in production (`#3520`, 2026-09-07, this repository): the
  library's prune removed the registration first and did not remove a built `target/`, so R37's
  steps (1) and (2) are tool code — the directory in full, read back, then the registration — and a
  library call left on that path runs only after the directory's read-back. **Revision 5 adds
  two:** (o) R45 (b) — whether `git2::Oid::hash_file` over an untracked file returns the same id
  as `git hash-object --no-filters <file>` on a file a committed `.gitattributes` filter would
  change, and whether the mode the library reports for an executable file follows
  `core.filemode`; `Repository::blob_path` is not a candidate — it writes the blob into the object
  store (`git2 0.22.0`, `src/repo.rs`, "write its content to the Object Database") and applies
  filters — and where the library's hash differs from `--no-filters`, tool code hashes the bytes
  itself. (p) R45 (b) — the library's status, with untracked, ignored and unreadable included and
  renames off, against `git status --porcelain=v2 -z --untracked-files=all --no-renames
  --ignored=matching`, on every shape R45 (b) names: an intent-to-add entry, a typechange, a
  gitlink and an untracked nested repository, an unreadable untracked file (library
  `WT_UNREADABLE`; git lists it `??`), an unreadable untracked directory (measured 2026-10-19 by
  the author in the scratchpad, git 2.54.0: `git status` warns `could not open directory`, exits
  0 and prints no line for it; libgit2 1.9.7 `src/libgit2/iterator.c`
  `filesystem_iterator_frame_push` treats the open failure as the directory not existing — so
  neither instrument reports it and R45 (b)'s tool-code walk is what refuses), an
  `assume-unchanged` and a `skip-worktree` entry (measured: `git status` prints nothing; libgit2
  `src/libgit2/diff_generate.c` `maybe_modified` returns `GIT_DELTA_UNMODIFIED` for both bits),
  and a path ignored by `info/exclude`, by the global excludes file, and by a committed
  `.gitignore`, including a hidden **directory** (git collapses it to one row — measured; the
  library's status returns the same collapsed entry or the files, which this probe records).
  **The attribution's instrument is tool code:** libgit2's ignore test (`git_ignore_path_is_ignored`,
  `Repository::is_path_ignored`) returns only whether a path is ignored, never which rule or
  source decided, so "a tracked `.gitignore` is decisive" is computed by the tool — reading the
  `.gitignore` blobs from `T`'s tree (or `main`'s, R47's no-commit case) and evaluating gitignore
  precedence over them — and its failure direction is fixed by R45 (b): the library's yes **and**
  the tool's attribution are both required for outside-the-population, and any uncertainty is
  untracked. The probe records, for each shape, that the tool's attribution agrees with `git
  check-ignore -v --no-index`'s source on files hidden by a tracked `.gitignore`, an untracked
  `.gitignore`, `info/exclude` and the global file, and on a file a deeper `.gitignore` negates
  (`!pattern`). Where the two instruments differ on a shape, the spec's table (R45 (b)) is what the
  tool implements and the divergence is recorded in the completion report. **Round 4 adds one,
  run against real registrations rather than fixtures:** (q) R47's registration allow-list — the
  built check run **read-only** over every registration under this repository's
  `.git/worktrees/*/` (the library's `registered_names`, the check's own enumeration), expecting
  **0** refusals on quiescent trees, the per-registration verdict and the entry names found
  recorded in the completion report; one refusal on a tree no operation is in progress in is a
  missing allow-list member and a spec revision, never a test edit. This is the check that would
  have caught the round-3 list (`CLAUDE_BASE` in every registration; `V-Security`), and it is the
  reason the list is now derived from a census and not from what plain `git` writes
  (`P-CheckCoversTheClaim` CC1(c) — a list verified against fixtures is complete only over the
  fixtures). **The
  library-versus-tool-code assignment is not black-box observable** — which call produced an outcome is a source-level fact the acceptance
  suite is fenced from reading — so it is established by the implementer's completion report and
  confirmed by the reviewer's pass, never claimed by the suite. (a)–(e) were run and recorded in
  activity 5034 on 2026-09-07: (a) tool code; (b) library — no hook of either class fires,
  `reference-transaction` included, each with a positive control; (c) tool code; (d) library — a
  real compare-and-swap that checks the old value only, never the incoming one's ancestry, which
  stays R27's tool-code check; (e) library, conditional on the index-baseline invariant R29's
  self-check now guards. *Anchors: F2; `P-VerifyInheritedState` — a library's documented behaviour
  is an inherited claim; activity 5029 (six library-vs-CLI semantic gaps across two reviewers);
  5036 (the suite verifies all five outcomes and cannot verify which call produced them);
  `P-CheckCoversTheClaim` — the suite states its range and the assignment sits outside it.
  Rejected: assuming `git2` fixes any of the four `gix` defects. Superseded (revision 1): the
  assignment left as an acceptance criterion the suite could not meet.*
  - [ ] The completion report names each of (a)–(g), (n), (o) and (p) with `library` or `tool
    code` and the probe (or, for (n), the measurement) that decided it; the reviewer's pass, not
    the acceptance suite, confirms the assignment.
  - [ ] The completion report records (q): the command run, the count of registrations
    enumerated (equal to `ls -d <repo>/.git/worktrees/*/ | wc -l` at the time), the set of entry
    names found, and 0 refusals on registrations with no in-progress marker; a non-zero count
    names the entry and the report says the build is not complete.
  - [ ] The completion report for `#3704` records (h)–(m), each as the commands run and their
    verbatim output, and R43's divergence tests assert the git-side outcome each probe measured —
    a divergence test whose git-side expectation was written from recollection rather than from
    the recorded probe is not this criterion.

### 4.11 Path safety

- **R41.** Every path the tool writes or deletes during checkout sync (R29) or worktree removal
  (R37) SHALL be constrained to lie within the target working directory after normalisation: no
  absolute component, no `..`, and no symlink traversal out of the directory. A path failing this is
  exit 4 `checkout-sync-failed` (sync); for removal — R37 step (1) — the property is carried by R38:
  no symlink below `<wt>` is followed, so no path outside `<wt>` is ever a candidate, and R38's
  ignored-symlink criterion is its black-box check. The sync half has **no black-box fixture and
  no §5 row**: ordinary git tooling
  refuses to build a tree entry containing `..`, so the acceptance suite cannot construct the input.
  It is covered at the library-test tier — a raw tree object written into the object database — and
  §7 item 2 is where it is checked. *Anchors: `P-SecurityLayered` fail closed; activity 5029 LOW
  (unvalidated path component, asymmetric with its sibling); 5036 (no black-box fixture,
  legitimately); 5034 bonus — the library refuses such an entry at checkout time even when the
  malformed tree parses, so the sync half holds at the library and the removal half stays tool
  code; `P-CheckCoversTheClaim` — the suite's stated range excludes this rather than claiming it.
  Superseded (revision 1): the criterion left readable as one the suite would meet.
  Superseded (revision 3): "skipped-and-refused before the destructive step (removal)" — a refusal
  with no identifier in R7 and no path list to refuse from, since the removal walks a directory
  rather than a tree diff; R38 now carries the property as a behaviour of the walk.*
  - [ ] Library-boundary test: a tree object hand-written into the object database with an entry
    path `../escape` causes the sync to error without creating or deleting anything outside
    `<repo>`.

### 4.12 `delete-branch` failure state

- **R44.** On every exit-4 outcome of `delete-branch` other than `memory-harvest-failed` (revision 6:
  that one runs before any destructive step and modifies only the primary store, so it carries R48's
  `written:` lines instead of these) and other than a refusal R48 raises to exit 4 because the carry
  had written (the same holds for it), stderr SHALL carry, after R7's first line
  and in this order, one line per destructive step stating what that step did, then the ref's
  captured and current values, then the recovery handle — each `<key>: <value>`, one per line,
  and nothing else on stderr among them:

  ```
  directory: <wt> removed        | directory: <wt> not completed
  registration: <reg> removed    | registration: <reg> intact
  tip: <sha40>
  current: <sha40>               | current: gone
  recover: <sh command>
  ```

  where `<wt>` and `<reg>` are absolute paths, `tip:` is the object id R36 captured, `current:` is
  `refs/heads/<branch>`'s value read back after the failure (`gone` where the ref no longer
  exists), and `recover:` is the one command below for the state the other lines describe, with
  `<repo>` and `<wt>` quoted per R32:

  | `directory:` | `registration:` | `current:` | `recover:` |
  |---|---|---|---|
  | not completed | intact | `<sha40>` or `gone` | `git -C <repo> worktree remove --force <wt>` — completes the interrupted step once the entry R7's first line names can be removed; the intact registration is what keeps this command valid, and a re-run of `delete-branch` then finds no worktree (R36) |
  | removed | intact | `<sha40>` or `gone` | `git -C <repo> worktree prune` — clears the registration git now lists `prunable`; a re-run of `delete-branch` then deletes the branch |
  | removed | removed | `<sha40>` | `git -C <repo> worktree add <wt> <branch>` — the branch survives, at `tip:` or moved; re-attach it, never recreate it |
  | removed | removed | `gone` | `git -C <repo> branch <branch> <tip>` — the branch is gone by another hand; recreate it at the captured tip |

  `current:` is reported in every row and decides the command only where both removals completed;
  in the first two rows a `gone` or moved value is another hand's work, reported and left alone.
  The one combination R37's order makes unreachable — `directory: … not completed` with
  `registration: … removed` — the tool SHALL NOT print. **Reinstated (`#4311`, activity 8575):**
  both verbs remove the directory and then the registration in tool code, each read back (R37), so
  a directory that stands always leaves the registration intact. A missing `<wt>/.git` is refused
  before step (1) by the identity re-check (R37). **`delete-worktree` (R47)** has no step (3) and
  no ref, so its exit-4 stderr carries **four** lines — `directory:`, `registration:`, `tip:` (the
  detached HEAD's object id) and `recover:` — and never a `current:` line. Its rows are the first
  two above, with the same `recover:` commands. Both `removed` / `removed` rows are unreachable for
  it, since no step follows step (2).
  `not completed` is the only word for an
  interrupted step — never "partially removed" and never "untouched": a recursive removal that
  stopped is one whose extent the tool did not inventory, and the line says exactly that. On the
  exit-1 outcome `branch-moved-during-run` stderr carries only R7's first line, `tip:` and
  `current:` — nothing destructive started, so there is no state to enumerate and no `recover:`.
  *(Amended 2026-11-03, `#4369`.)* `<wt>` and `<reg>` are rendered as
  `docs/specs/2026-09-17-agent-memory-carry.md` R36 states. Where the table's command would name a
  path that is not printable, `recover:` carries `none (a path cannot be printed: <path>)` in its
  place (R32, that spec's R36).
  *Anchors: `#3520` — the message said the rmdir failed and not that the registration was already
  gone, "which is the fact the operator needs, because it is what makes `git worktree remove` stop
  working"; activity 5029 F9 — Warden: have the failure carry both paths and which removal already
  succeeded; `V-Observability` statement — an instrument that "stops reporting silently is worse
  than no instrument", and a failure that names the failing step and not the completed ones
  reports on a narrower question than the operator is asking; `V-Reversibility` — a mitigation
  path is named, and the path differs by state, so the state is what the message must carry and
  the table is the naming; `V-Honesty` — "name uncertainty rather than asserting confidence not
  held", which is what `not completed` does; `V-Consistency` — `key: value` lines a script can key
  on, the shape R6's `prev_base:`/`rollback:` and R35 already use; `#3518`'s record of Forge's
  `d880cb4` — `recover:` already branches on `(path, current)`: re-attach when the branch survives,
  recreate when it is gone, nothing when nothing was touched (`libs/merge-core/cleanup.rs`
  `recover_command` at `49ce88f1683b6e2c7f006f2ea1e34b56bf090326` is that shape); the two new rows
  are the two states R37's order can now leave, and the exit-1 case keeps that commit's "nothing to
  recover". Rejected: the completed steps implied by the identifier alone (`branch-delete-failed` ⇒
  the worktree is gone) — true only while the worktree limb was one step, and an implication is
  not a line an operator or a script reads. Rejected: one prose message carrying the same facts —
  the facts were in prose once and were not read (`#3520`), and a bare path line with no key (the
  shape built today, `cmd/puck/merge.rs` printing `path.display()` alone) cannot be told from the
  message's own wrapping.
  Superseded (revision 5): "On every exit-4 outcome of `delete-branch`" with no exception — `memory-harvest-failed` (revision 6, R48) is an exit 4 that touched no worktree, registration or ref, and these lines would describe steps that never ran.
  Superseded (revision 6): the fifth table row, `not completed` / `removed` / `gone` with `recover: git -C <repo> branch <branch> <tip>`, the struck sentence's replacement "the combination is reachable" (build finding, `#4057`, activity 7310), and `delete-worktree`'s `not completed` / `removed` row with `recover: git -C <repo> worktree add --detach <wt> <tip>` — that state came only from libgit2's prune, which removed the registration and skipped a tree whose `<wt>/.git` was missing; `#4311` retired the prune, which R37 had already rejected ("it removes the registration first and cannot be told otherwise"), and with the removal in tool code, directory before registration, the state cannot arise (Puck's decisions, `#4311` activities 8564 and 8575). The code that produced it, `RemoveFailure::DirectoryLeftByPrune` and `BranchDeleteFailed`'s `tree_survived` field (`libs/merge-core/error.rs`), is constructed by nothing after `#4311` and is to be removed in the fix round.
  Superseded (revision 6): `memory-harvest-failed` as the one exception, and "only when the carry's population was non-empty" for the `memory:` lines — R48 now raises a refusal made after the carry wrote to exit 4 before any destructive step, which these lines would misdescribe in the same way (`#3614` activity 8563), and it prints a skipped link with an empty population (activity 8548, item 2).*
  - [ ] Every exit-4 `delete-branch` scenario in §5 other than `memory-harvest-failed` and R48's
    raised refusals, and every
    exit-4 library-boundary criterion in R37: the five lines above are present, in that order, immediately after the first line, each
    matching `^[a-z]+: .+$`, and the `recover:` value is the table's command for the state the
    other four lines describe; then the `memory:` lines R48 prints, and nothing else. (Amended
    2026-11-03, `#4369`: on a fixture whose `<repo>` or `<wt>` is not printable, the `recover:`
    value is `none (a path cannot be printed: <path>)` instead, as
    `docs/specs/2026-09-17-agent-memory-carry.md` R36's criteria state. Every scenario this
    criterion lists has printable paths.)
  - [ ] R37's chmod-`555` scenario: running the printed `recover:` command after the cause is
    cleared exits 0 (the command was valid because the registration was intact).
  - [ ] R37's step-(2)-seeded criterion: running the printed `recover:` command exits 0 and
    `git -C <repo> worktree list` no longer lists `<wt>`.
  - [ ] Every exit-1 `branch-moved-during-run` criterion in R37: stderr is exactly three lines —
    the R7 first line, `tip:`, `current:` — and stdout is empty.
  - [ ] Every exit-4 `delete-worktree` criterion in R47 and §5 other than `memory-harvest-failed`
    and R48's raised refusals: stderr carries exactly the four
    lines `directory:`, `registration:`, `tip:`, `recover:`, in that order, immediately after the
    first line, each matching `^[a-z]+: .+$`, and no `current:` line; then the `memory:` lines R48
    prints.
  - [ ] A unit test over the `(directory, registration, current)` state constructs each of the
    table's rows — the first two with `current:` as `<sha40>` and as `gone` — and asserts the
    table's `recover:` command byte for byte, with `<repo>` and `<wt>` containing a space (R32
    quoting), and asserts that the `not completed`/`removed` combination is unconstructible or
    rejected; for `delete-worktree` it constructs the two reachable rows and asserts that the
    `not completed`/`removed` combination and both `removed`/`removed` combinations are
    unconstructible or rejected.

### 4.13 Content-landed classification, its report, and `delete-worktree`

- **R45.** The tool SHALL classify, in tool code over `git2` with no `git` subprocess (R10), each
  **entry** of a worktree's content as on `main` or not, where an entry is a path with a tree-entry
  **mode** and **object id** — a blob, a symlink's target blob, or a gitlink's commit, whatever the
  mode names — or a **deletion** of a path. **(a) Committed population.** For a tip `T` (the branch
  identity's object id under `delete-branch`; the detached HEAD's object id under
  `delete-worktree`): every path whose entry differs between a merge base `B` of `T` and `main`
  and `T`'s tree, with no rename detection — a rename is a deletion and an addition; where `T` and
  `main` have more than one merge base, the union of those sets over every merge base; where they
  have none, every entry of `T`'s tree. The entry classified is `T`'s; a path present at `B` and
  absent at `T` is a deletion. **(b) Working-tree population.** Where the worktree directory
  exists, the population is computed in tool code over the library's status — untracked
  included and recursed, ignored included, **unreadable included**, submodules not excluded, no
  rename detection — and SHALL equal, entry for entry, what `git -C <wt> status --porcelain=v2 -z
  --untracked-files=all --no-renames --ignored=matching` reports, the two instruments pinned
  against each other by R40 (p); where the library cannot report a shape named below, tool code
  SHALL establish it. Each row is read by this **closed table, and a row or flag the table does
  not name is an inability to evaluate — exit 3 `operational-failure`, nothing classified** (CI2):
  an untracked file (`?`) is an **untracked** entry whose mode is what git would record under
  `core.filemode` and whose object id is the hash of the **on-disk bytes with no filter applied**
  — `git hash-object --no-filters`; a symlink's is its target with mode `120000` — and no
  attribute filter, `filter.*` driver or `ident` substitution is ever run (R40 (o)); an ordinary
  changed path (`1`) with first column `M`, `A` or `T` is a **staged** entry (the index's mode and
  object id), with `D` a staged deletion, with second column `M` or `T` a **worktree** entry (the
  on-disk bytes as above), with `D` a worktree deletion, and both columns set contribute both; an
  ignored path (`!`) is **outside** the population (R38; named per R46) **only when the decisive
  ignore rule — the one `git -C <wt> check-ignore -v --no-index -- <path>` names — comes from a
  `.gitignore` tracked in `T`'s tree** (`git ls-tree <T> -- <source>` prints an entry; where there
  is no tip — R47's no-commit case — `main`'s tip tree supplies the committed `.gitignore` files,
  the repository's policy being the trunk's); a path ignored by any other source — the global
  excludes file (`core.excludesFile`, by default `$XDG_CONFIG_HOME/git/ignore`),
  `<common>/info/exclude`, or a `.gitignore` not tracked at `T` — is an **untracked** entry and is
  classified. **A directory is never an entry:** git reports a directory hidden by a rule as one
  `!` row even with `--untracked-files=all` (measured 2026-10-19, git 2.54.0: `notes/` in
  `info/exclude` holding `a.md` and `deep/b.md` prints exactly `! notes/`, and `check-ignore -v`
  attributes each file to `info/exclude`), so a `!` directory row the committed rules do not decide
  SHALL be expanded by the tool's own walk into the files beneath it, each an **untracked** entry
  hashed as above, an entry it cannot open or `lstat` exit 3; a `!` directory row the committed
  rules do decide is outside the population as one entry. **Attribution fails toward checked:**
  the library's ignore test answers yes or no and never which rule decided (R40 (p)), so the
  attribution is tool code, and an entry is outside the population only when the library says
  ignored **and** the tool's attribution names a tracked `.gitignore` as decisive; a rule the
  attribution cannot parse, a `.gitignore` blob it cannot read, a path the committed rules do not
  reach, or any disagreement between the two evaluations makes the entry **untracked** —
  classified and named if absent — never outside. Exit 3, named in the message with the path and the
  shape: an intent-to-add entry (`git add -N`; first column `.`, second `A`); an unmerged path
  (`u`); a rename or copy row (`2`); a gitlink in any column, including an untracked nested
  repository (`? dir/`); an entry the library flags unreadable; a directory under `<wt>` the tool
  cannot open or an entry it cannot `lstat` — established by the tool's own walk of `<wt>`, since
  the library silently skips a directory it cannot open; and an index entry carrying the
  `assume-unchanged` or `skip-worktree` bit (`git ls-files -v` printing `h` or `S`), since the
  library reports such a path unmodified whatever is on disk. **(c) Classes.** An entry is *identical* when `main`'s tip tree holds
  the same mode and object id at the same path; *superseded* when `main`'s tip does not and some
  commit in `<T>..main` — reachable from `main` and not from `T`, enumerated in full, no cap —
  holds the same mode and object id at the same path; otherwise *absent*. A deletion is
  *identical* when `main`'s tip tree has no entry at the path; otherwise *deletion-not-on-main*.
  *identical* and *superseded* are **on `main`**; *absent* and *deletion-not-on-main* are not.
  **(d) The claim.** A class on `main` proves that these bytes, at this mode, at this path, are
  reachable from `main` — at its tip, or in a commit `main` gained beyond the tip's base; it never
  proves the entry reached `main` from this worktree, nor that `main`'s tip still carries it.
  Only `T`'s **net** tree is classified: a blob that exists only in an intermediate commit of the
  branch is never checked, by design — the branch's own later commit superseded it — and it goes
  with the commit objects when they are pruned (R30's bound). The classification performs no
  write — it stores no object and runs no repository-configured command — and is separately
  callable (§6). *Anchors: F15;
  `P-CheckCoversTheClaim` CC1(a) — the claim "this content is on `main`" is keyed on the content's
  identity, mode and path, never on a count of commits or a diff relation, and (d) states the
  range before the conclusion; CC1(e) — a match is a lookup that resolved, so what it proves is
  written on the requirement and nothing wider is claimed; `control-integrity` CI2 — the permit is
  two enumerated classes and every other shape (a differing mode, a renamed path, a pre-base
  version, an unmerged entry, a deletion `main` did not take) is not on `main` by default; CI1 —
  an unmerged entry is an inability to evaluate and is a deny; CI3 — HEAD, index and working tree
  are each inspected, never the first alone; `P-SecurityLayered` — the widening is a change to a
  destructive guard and fails closed, and the ceiling clause is met: one tree lookup per entry per
  commit, no state, no namespace; `P-Worktrees` statement — "tracking is the only thing that
  survives" teardown, so the ignored class stays outside the population and R38 removes it;
  `V-Security` — the cleanliness refusal's friction drove the by-hand sweep (relayed, §1); R42
  (a)'s precedent — the range is bounded by what `main` holds beyond the tip and by nothing else.
  **Round-2 review (Warden, 2026-10-19), each verified by the author against plain `git` 2.54.0
  in the scratchpad and the vendored libgit2 1.9.7 source:** the open-set reading of (b) let an
  entry drop out of the population unclassified — and a dropped entry is deleted, so the closed
  table is CI2 applied to the population itself, not only to the classes; `git add -N` prints a
  shape (first column `.`, second `A` in v2; ` A` in v1) the first draft did not name;
  `assume-unchanged` and `skip-worktree` make libgit2 report a path unmodified
  (`src/libgit2/diff_generate.c`, `maybe_modified`, the two `GIT_DELTA_UNMODIFIED` arms) and make
  `git status` omit it; a directory under `<wt>` at mode `000` is skipped by libgit2 as if absent
  (`src/libgit2/iterator.c`, `filesystem_iterator_frame_push`: "any error here is equivalent to
  the dir not existing") and by `git status` with a warning and exit 0, so its contents would be
  removed by R37 step (1) with nothing classified — exit 4 half-removed where exit 3
  nothing-touched is owed; an unreadable delta is dropped without `INCLUDE_UNREADABLE`
  (`diff_generate.c`, `diff_delta__from_one`). Peter ruled on 2026-10-19 (`#3641`, finding 8:
  *"Only the repo's committed .gitignore"*) that only the repository's committed `.gitignore`
  files place an entry outside the population — a file hidden by the global ignore file or by
  `info/exclude` is classified and named if absent — because an ignore source outside repository
  policy would delete unchecked; rejected there: every ignore source as ignored (the first draft,
  on `P-Worktrees`' tracking clause), and checking every ignored non-build file (needs a
  maintained build-output list). Rejected (round 2): keying an untracked or worktree entry on the
  bytes `git add` would store — the library call that does so (`Repository::blob_path`, `git2
  0.21.0` `src/repo.rs`) writes the blob into the object store, contradicting "performs no write";
  a `filter.*.clean` driver can discard on-disk content, so an entry would read *identical* while
  the bytes on disk differ and are then deleted; and running a repository-configured driver is
  command execution R9 does not cover, inside an unattended hook. The cost of keying on raw bytes:
  a repository with `core.autocrlf` or a clean filter has its filtered files refuse, the safe
  direction, and the message names the path. Rejected: ranging *superseded* over all of `main` — a branch that reverts a file to a pre-base
  version would pass on bytes the branch did not produce (§3), and `<T>..main` is exactly what
  `main` gained that the tip lacks; the cost is that a reverted-and-never-landed file refuses, the
  safe direction. Rejected: comparing object ids without modes — R42 (e) stage 1 treats a mode as
  part of the change and a mode-only mismatch is a change `git` records; the cost is a refusal on
  a `chmod`, fixable by hand. Rejected: rename detection — a similarity heuristic, so a "renamed"
  match proves nothing about identity (CC1(e)); addition plus deletion is exact. Rejected: `git
  status`'s default collapsed untracked directories — one line per directory hides the entries R46
  must name. Rejected: comparing worktree files against the primary checkout's working files —
  the primary's tree is the operator's and may be dirty; the comparison is against `main`'s tree
  objects.*
  - [ ] Library-boundary: `main` holds `f` = `v1`; the branch tip sets `f` = `v2` and adds `g` =
    `w`; `main` then gains a squash commit setting `f` = `v2` and `g` = `w`, then a commit setting
    `f` = `v3`: the committed population's classes are *superseded* for `f` and *identical* for
    `g`; `git -C <repo> cherry main <branch>` prints `+` for the branch commit (precondition
    asserted; `inconclusive:` otherwise).
  - [ ] Same fixture with `main`'s squash commit omitted: *absent* for `f` and for `g`.
  - [ ] Branch deletes `h` (present at the base); `main` also deleted it: *identical*; `main`
    still holds it: *deletion-not-on-main*.
  - [ ] Branch sets `f` to the version it had two commits before the base — in `main`'s history,
    in no commit of `<T>..main`: *absent*. Seeded control in the same test: with the range widened
    to all of `main`, the class is *superseded* and the test fails; the run is recorded.
  - [ ] Untracked `n.md` in `<wt>` byte-identical to `n.md` at `main`'s tip, mode `100644` on
    both: *identical*; after `chmod +x` on the worktree copy (`core.filemode` true, precondition
    asserted): *absent*.
  - [ ] `f` edited, `git add`ed, then edited again in `<wt>`: two entries for `f`, one staged, one
    worktree, each classified; with the staged content at `main`'s tip and the worktree content
    nowhere on `main`: staged *identical*, worktree *absent*.
  - [ ] Worktree left in a merge conflict (an unmerged entry in `git status --porcelain`):
    `delete-branch` exits 3 `operational-failure`; nothing modified.
  - [ ] Branch rooted in an unrelated history (`git checkout --orphan`, one commit adding
    `o.txt`): the population is every entry of the tip tree; with `main` lacking `o.txt`:
    *absent*, and `delete-branch` exits 1 `branch-not-landed`; with `main` holding a byte-identical
    `o.txt` at its tip: *identical*, and `delete-branch` exits 0 `landed-by: content 1`.
  - [ ] Branch whose tip and `main` have two merge bases (`git -C <repo> merge-base --all <branch>
    main` prints two lines, precondition asserted): the population is the union of both diffs — a
    path changed against only one of the bases is in it.
  - [ ] Ignored `target/x.o` in `<wt>` (committed `.gitignore`): the classification's returned
    population has no entry for it.
  - [ ] `<wt>/.claude/settings.local.json` present, ignored only by a global excludes file the test
    installs (`XDG_CONFIG_HOME` pointed at a directory holding `git/ignore` with that pattern;
    `git -C <wt> check-ignore -v --no-index` names that file as the source, precondition asserted):
    the entry is in the population as `untracked`, and with no copy on `main` `delete-branch`
    exits 1 naming `  untracked absent .claude/settings.local.json`. Same with the pattern in
    `<common>/info/exclude` instead: same outcome. Same with the pattern in a `.gitignore`
    committed at `T`: outside the population, and the line is absent.
  - [ ] A `.gitignore` present in `<wt>` but not tracked at `T`, ignoring `n.md`: `n.md` is in
    the population (untracked), and so is the `.gitignore` itself.
  - [ ] Directory `<wt>/notes/` hidden by `<common>/info/exclude` (`notes/`), holding `a.md`
    byte-identical to `main`'s `notes/a.md` and `deep/b.md` absent from `main`; `git -C <wt>
    status --porcelain=v2 --untracked-files=all --ignored=matching` prints exactly one row for it,
    `! notes/` (precondition asserted): `delete-branch` exits 1 `branch-not-landed` with
    `  untracked absent notes/deep/b.md` and no line for `notes/a.md` or `notes/`; nothing
    modified. Same directory hidden instead by a `.gitignore` committed at `T`: outside the
    population, exit 0, `ignored-removed: notes/`. Same directory with `deep/` at mode `000`:
    exit 3 naming `notes/deep`.
  - [ ] Seeded control, library boundary: with the attribution seeded to name a tracked
    `.gitignore` for every path, the `.claude/settings.local.json` criterion above returns
    outside-the-population and its test fails; with the attribution seeded to return
    "cannot decide", every `!` row is untracked and the committed-`.gitignore` `target/x.o`
    criterion fails — both runs recorded.
  - [ ] `git -C <wt> add -N ita.txt`: `delete-branch` exits 3 `operational-failure`; the message
    contains `ita.txt` and `intent-to-add`; nothing modified.
  - [ ] Untracked directory `<wt>/notes/` holding `lesson.md`, `chmod 000 notes` (restored in
    teardown; `git -C <wt> status --porcelain` exits 0 printing a `could not open directory`
    warning and no `notes/` line — precondition asserted): exit 3 `operational-failure`; the
    message contains `notes`; `<wt>` and `notes/lesson.md` exist afterwards, unchanged. A seeded
    removal of the tool's own walk makes this test fail (the library alone reports nothing).
  - [ ] Untracked file `<wt>/locked.txt` at mode `000` (restored in teardown): exit 3; message
    contains `locked.txt`; nothing modified.
  - [ ] Tracked `au` with `git -C <wt> update-index --assume-unchanged au` and its on-disk bytes
    changed (`git -C <wt> status --porcelain` prints no line for it — precondition asserted): exit
    3; message contains `au` and `assume-unchanged`; same with `--skip-worktree`, message
    `skip-worktree`; nothing modified.
  - [ ] An untracked nested repository `<wt>/inner/` (`git init` inside it, one file): exit 3;
    message contains `inner`. A committed submodule whose working tree is modified (gitlink row in
    status): exit 3.
  - [ ] Untracked symlink `<wt>/link` → `f`, with `main`'s tip holding `link` as a symlink to `f`:
    *identical*; with `main` holding `link` as a regular file containing `f`: *absent*.
  - [ ] A committed `.gitattributes` declaring `*.txt filter=strip` and a repository config
    `filter.strip.clean` set to a command that writes a marker file and strips a line: untracked
    `t.txt` whose on-disk bytes equal `main`'s `t.txt` blob is *identical*, one whose on-disk
    bytes differ from `main`'s blob only by the line the filter would strip is *absent*, and the
    marker file is absent after the run — the driver never ran. Positive control in the same test:
    `git -C <wt> add t.txt` creates the marker.
  - [ ] `grep -rn "Command::new(\"git\")" libs/merge-core` returns no match outside `#[cfg(test)]`
    code (R10's criterion, re-asserted over the new module); `grep -n 'blob_path' libs/merge-core`
    returns no match outside `#[cfg(test)]` code.

- **R46.** On a refusal because any entry is not on `main`, stderr SHALL be: the R7 first line
  `<id>: <target>: <K> of <F> entries are not on main` — `<id>` `branch-not-landed` under
  `delete-branch` and `worktree-not-landed` under `delete-worktree`; `<target>` the branch
  identity's canonical short name or the worktree identity's recorded absolute path; `<F>` the
  size of the union of R45's two populations and `<K>` the count not on `main`, `1 ≤ K ≤ F` —
  then one line per entry not on `main`, committed population first in tree order, then the
  working-tree population in `git status --porcelain` order, each `  <state> <class> <path>` with
  `<state>` one of `committed`, `staged`, `worktree`, `untracked`, `<class>` one of `absent`,
  `deletion-not-on-main`, and `<path>` rendered as `git status --porcelain` renders it (quoted where
  git would quote); then, only where R42 ran, a `commits:` block — `commits: <N> of <M> commits in
  main..<branch> are not on main` followed by R42 (f)'s `  <class> <sha40>` lines, or `commits: not
  classified — merge commit(s) in range: <sha40>[ <sha40>…]` where R42 declined — and nothing
  else. Entries on `main` are not listed. On exit 0 stderr carries R36's `landed-by:` line, the
  `working-tree:` line where the working-tree population was non-empty, and, where the removal
  took ignored content, one line `ignored-removed: <entry>[ <entry>…]` listing the path of each
  `!` row of `git -C <wt> status --porcelain=v2 --untracked-files=all --ignored=matching` — the
  same command and mode R45 (b) and R49 read, so the two never collapse a directory differently —
  as git prints it (a directory every file of which is ignored is one row) **that R45 (b) placed
  outside the population** — an entry ignored only by a source other than a committed `.gitignore`
  is in the population and never on this line — read before R37 step (1); stdout is R35's or R47's
  lines and nothing else. *Anchors: `#3641` body — "reports exactly which files are NOT on main instead of
  refusing wholesale"; `V-Observability` statement — a production surface ships instrumented at
  first use, and a dirty tree deleted and ignored content removed are two new outcomes here, so
  `working-tree:` and `ignored-removed:` are the signals that what `P-Worktrees` says teardown
  destroys was destroyed in this run; `P-AgentPrimarySource` — stable tokens a script keys on, the
  shape R42 (f) and R44 already use; `V-Consistency` — one body for both verbs, `key: value` lines
  as R6, R35 and R44; `P-TrustworthySignal` — the `commits:` block is demoted from the first line
  because it no longer decides the refusal, and a first line naming commits over a refusal decided
  by entries would not mean what it reports. Rejected: listing entries that are on `main` as well
  — the operator's question is what blocks, and R35/R44's precedent prints the handle, not the
  inventory (`V-Simplicity`). Rejected: `ignored-removed:` on a refusal — a refusal removes
  nothing (R6), and a line about removal on a run that removed nothing is `#3518`'s false claim.
  Rejected: a per-file `ignored-removed:` — a built `target/` is thousands of entries, and git's
  collapsed form is the enumeration `P-Worktrees` readers already read.*
  - [ ] Landed branch (ancestry), `<wt>` holding untracked `a.md` (absent) and `b.md`
    (identical to `main`'s): exit 1 `branch-not-landed`; stderr is exactly two lines,
    `branch-not-landed: <branch>: 1 of 2 entries are not on main` and `  untracked absent a.md`;
    nothing modified.
  - [ ] Branch of one commit changing `x.py` (not on `main`), `<wt>` also holding untracked
    `c.md` (absent): exit 1; first line ends `2 of 2 entries are not on main`; then
    `  committed absent x.py`, `  untracked absent c.md` in that order; then `commits: 1 of 1
    commits in main..<branch> are not on main` and `  unlanded <sha40>`; stdout is empty.
  - [ ] Landed branch (ancestry), `<wt>` holding only ignored `target/` and `plugin/` under a
    committed `.gitignore`: exit 0; stderr carries `landed-by: ancestry` and
    `ignored-removed: target/ plugin/`; no `working-tree:` line.
  - [ ] Landed branch, clean worktree, no ignored content: stderr is exactly `landed-by:
    ancestry`.
  - [ ] An untracked, absent file whose path contains a space and a non-ASCII byte: the per-entry
    line's `<path>` byte-equals the path field of the matching `git -C <wt> status --porcelain`
    line.
  - [ ] Every exit-1, exit-2 and exit-3 `delete-branch` and `delete-worktree` scenario in §5:
    stderr carries no `ignored-removed:`, `working-tree:` or `landed-by:` line.

- **R47.** `puck merge delete-worktree` SHALL accept exactly `--repo <path>` (required, R4) and
  `--worktree <path>` (required) and no other option. It SHALL resolve `--worktree` by
  canonicalising the operator's path (every symlink resolved, `.` and `..` removed) and selecting,
  by byte equality of canonical paths, from the registrations `merge_core::worktree::registered_names`
  enumerates (§1.4, build finding 3), each registration's recorded path (the parent of the path in
  `<reg>/gitdir`) canonicalised the same way; the result is a **resolved-worktree identity**
  carrying the registration name, the recorded path and the HEAD state, constructed only by this
  step; the operator's string is used once, as the key, and nowhere else (F13's discipline). A path
  matching no registration — the primary checkout included, which has none — or matching one whose
  directory does not exist is exit 2 `worktree-not-found`; for the latter the message names `git
  -C <repo> worktree prune`. It SHALL then evaluate, in this order, before any destructive step:
  R11/R13 topology; R4 primary; R14 `main` exists; **the worktree-state guards**, which
  `delete-branch` evaluates too (R36) — two or more registrations whose recorded paths
  canonicalise to the same path is exit 3 `operational-failure` naming both registrations; a
  registration holding `rebase-merge` or `rebase-apply` is a worktree git itself lists as holding
  the branch named in its `head-name`, so under `delete-worktree` it is exit 1
  `worktree-has-branch` naming that branch; otherwise the registration directory SHALL contain
  **only** entries from this allow-list — `HEAD`, `ORIG_HEAD`, `FETCH_HEAD`, `COMMIT_EDITMSG`,
  `index`, `commondir`, `gitdir`, `locked`, `config.worktree`, `logs/` with any content, `refs/`
  holding no ref, **`CLAUDE_BASE`** whose content is exactly 40 lowercase hex digits with at most
  one trailing newline (the Claude Code harness writes it into every worktree it creates —
  measured 2026-10-19, read-only census over `<repo>/.git/worktrees/*/`: 12 of 12 registrations in
  this repository and, relayed, 161 of 161 in another repository, each 40 bytes), **`MERGE_RR`** only when it
  is 0 bytes (10 of 12 here, every one empty — a non-empty `MERGE_RR` is a rerere record of an
  unresolved merge and stays exit 3), and **`AUTO_MERGE`** and **`REBASE_HEAD`** only when no
  in-progress marker — `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `BISECT_LOG`, `MERGE_MSG`,
  `sequencer/`, `rebase-merge/`, `rebase-apply/` — is present beside them (relayed: 9 and 1 of
  that repository's registrations hold one as a stale leftover with no marker beside it) — and any other
  entry (an in-progress marker, a ref under `refs/worktree/` or `refs/bisect/`, `index.lock`, a
  `CLAUDE_BASE` or `MERGE_RR` failing its content rule, or a name this list does not carry) is exit
  3 naming the entry and, where git has one, the command that ends the state, because R37 step
  (2) destroys those files and refs and a commit reachable only from them is outside R45's range;
  the list is an allow-list and not a deny-list so that a state this spec did not foresee —
  `sequencer/` between the picks of a multi-commit cherry-pick was the one the first draft missed
  (Warden, round 3) — refuses rather than passes (`control-integrity` CI2). ⚠ **The list is
  derived from real registrations, not from plain-git fixtures** (Warden, round 4): the round-3
  list was taken from what plain `git` writes, and against the census it would have refused 173
  of 173 harness-created worktrees on `CLAUDE_BASE` alone — fail-closed, visible, and exactly the
  friction that drives the by-hand bypass this spec exists to end (`V-Security`); R40 (q) is the
  check that would have caught it. **Residual, named:** a harness release that writes a new file
  into the registration makes every tree refuse exit 3 naming that file — a known failure mode,
  loud rather than silent; what notices it is the per-release `puck upstream delta` triage
  `CLAUDE.md` names, where the `#4090` hook's refusal count on quiescent trees is the datum, and
  the fix is one name added to this list by a spec revision; any other registration whose
  canonical recorded path lies under `<wt>` is exit 1 `worktree-contains-worktree` naming it,
  since R38's removal would take that worktree's directory with it — the identity's HEAD is
  **detached** — a symbolic HEAD whose target exists is exit 1 `worktree-has-branch`, the message
  naming the branch's short name and `puck merge delete-branch --branch <name>`, nothing modified;
  a symbolic HEAD whose target does **not** exist (an unborn branch, or one deleted by hand) is
  treated as holding no commit: the committed population is empty, `<T>..main` is empty so
  *superseded* cannot arise, every working-tree entry is *identical* or *absent* against `main`'s
  tip alone, the committed `.gitignore` files are read from `main`'s tip (R45 (b) — so a built
  `target/` under the trunk's own ignore rule stays outside the population rather than refusing
  such a tree forever), the `landed-by:` line is `landed-by: content 0`, and `tip:` reads `none` — the lock
  and registration guards of §1.4 (build findings 1–4), as `delete-branch` evaluates them; R48; and
  **landed** — R36's three tiers with the detached object id in the branch identity's place:
  ancestry, then R42 over `main..<tip>`, then R45 (a) — together with R45 (b) over the working
  tree, refusing `worktree-not-landed` with R46's report. The destructive steps are R37's (1) and
  (2) and no other — the directory, read back; the registration, read back — keyed on the
  identity; there is no step (3). On exit 0 stdout SHALL be exactly three lines: `worktree:
  removed <abs-path>`, `tip: <sha40>` (the detached HEAD's object id; `none` for the no-commit
  case), `recover: git -C <repo> worktree add --detach <wt> <sha40>` (quoted per R32; `recover:
  none` for the no-commit case, there being no commit to re-attach and every entry proven on
  `main`); stderr carries R36's `landed-by:` line and R46's lines. Exit 4 is
  `worktree-remove-failed` with R44's `delete-worktree` lines (`tip: none` in the no-commit case).
  The tip's objects are reachable from no ref once the worktree's HEAD goes, so R30's prune bound
  applies and `recover:` holds while they survive. *Anchors: F15; Warden's round-2 findings 8 and
  12 (2026-10-19), each verified: a mid-rebase worktree has a detached HEAD that `git worktree
  list` nonetheless attributes to the branch, two registrations can record one path, an unborn or
  hand-deleted branch dead-ends between the two verbs, and a registration nested under an ignored
  directory of another worktree (0 of 157 in another repository, latent) would be removed by R38 unchecked; `#3641` item 3 — "worktrees that have no branch … which
  `delete-branch` cannot address at all"; F13 — no guard compares the operator's string, and the
  registration enumeration is the only constructor; `P-CheckCoversTheClaim` CC1(e) — the
  canonical-path match is the identity check on a hit, keyed on an attribute a prefix or a
  symlink cannot fake; R1 and F9 — one act per verb: a worktree holding a branch is
  `delete-branch`'s because that branch's own predicate must run, and a verb that removed the tree
  and left the branch would make "keep unlanded branches" (`#4090`) silently true of a branch
  nobody can find; `V-Consistency` — the same tiers, the same report, the same destructive order
  and the same stdout key form as `delete-branch`, differing only where there is no ref;
  `V-Reversibility` — the recovery handle is named and its bound stated; `P-LeastAuthority` — the
  verb removes one worktree and writes no ref. Rejected: `--worktree` as an alternative key on
  `delete-branch` — R3's closed option set is a locked guard surface, and a verb named for
  branches acting on a tree with none does not mean what its name reports
  (`P-AgentPrimarySource`). Rejected: resolving `--worktree` by registration name — a
  harness-chosen token the operator never sees; the path is what every listing prints. Rejected:
  accepting a registration whose directory is gone — there is nothing to classify, and `git
  worktree prune` is the operator's command for it (§8).*
  - [ ] `puck merge delete-worktree --help` lists `--repo` and `--worktree` and no other option;
    omitting either exits 2 and modifies nothing.
  - [ ] Detached worktree at an ancestor of `main`, clean: exit 0; stdout is exactly the three
    lines; `git -C <repo> worktree list` no longer lists it; `<wt>` and `<reg>` do not exist;
    `git -C <repo> for-each-ref refs/heads/` is byte-identical to its pre-run output; stderr is
    exactly `landed-by: ancestry`.
  - [ ] Detached worktree at a commit not on `main` whose one changed file is byte-identical at
    `main`'s tip (a squash landed by hand): exit 0; stderr `landed-by: content 1`; running the
    printed `recover:` at once recreates a detached worktree whose `git rev-parse HEAD` equals
    `tip:`.
  - [ ] Detached worktree at a commit whose one changed file is absent from `main`: exit 1
    `worktree-not-landed`; first line `worktree-not-landed: <abs-path>: 1 of 1 entries are not on
    main`; `  committed absent <path>`; a `commits:` block; nothing modified; `git -C <repo>
    worktree list` unchanged.
  - [ ] Detached worktree whose tip is on `main`, holding untracked `lesson.md` absent from
    `main`: exit 1 `worktree-not-landed`; `  untracked absent lesson.md`; the file still exists.
  - [ ] Worktree with a branch checked out: exit 1 `worktree-has-branch`; message contains the
    branch's short name and `delete-branch`; `git -C <repo> worktree list` and `git -C <repo>
    branch --list` unchanged.
  - [ ] `--worktree <repo>` (the primary): exit 2 `worktree-not-found`. `--worktree <link>` where
    `<link>` is a symlink to `<wt>`: proceeds as `--worktree <wt>` does and stdout names
    `<wt>`'s recorded path. `--worktree <wt>/sub` (a directory inside the worktree): exit 2
    `worktree-not-found`.
  - [ ] Registration whose directory was removed by hand: exit 2 `worktree-not-found`; message
    contains `worktree prune`; the registration is untouched.
  - [ ] Detached worktree holding a readable `locked` file: exit 3 `worktree-locked` (`operational-failure` until `#4346`), as
    `delete-branch`'s path reports it; nothing modified.
  - [ ] Worktree mid-rebase (`git -C <wt> rebase main` stopped on a conflict; `git -C <wt>
    symbolic-ref HEAD` exits 1 and `git -C <repo> worktree list` names the branch — precondition
    asserted): exit 1 `worktree-has-branch` naming the branch from `rebase-merge/head-name`;
    nothing modified. Worktree mid-merge (`MERGE_HEAD` present), mid-bisect (`BISECT_LOG`
    present), or stopped between the picks of a two-commit `git cherry-pick` (`sequencer/`
    present, precondition asserted — measured 2026-10-19, git 2.54.0: the stop also leaves
    `AUTO_MERGE`, `CHERRY_PICK_HEAD` and `MERGE_MSG`, each outside the allow-list), detached: exit
    3; message names at least one entry outside the allow-list; nothing modified.
    A registration holding an unforeseen file `<reg>/PUCK_PROBE`: exit 3 naming `PUCK_PROBE`.
  - [ ] **Quiescent harness registration.** Detached worktree at an ancestor of `main`, clean,
    whose registration the test populates as the census found them — `CLAUDE_BASE` holding 40
    lowercase hex digits, `MERGE_RR` at 0 bytes, `AUTO_MERGE` holding a tree id (the merge-ort
    result tree; 40 hex characters) and `REBASE_HEAD` a commit id, no in-progress marker: exit 0; `<wt>` and `<reg>` gone; stderr `landed-by:
    ancestry`. Then, each in its own run on a fresh copy: `CLAUDE_BASE` holding `not-a-sha` →
    exit 3 naming `CLAUDE_BASE`; `MERGE_RR` holding one byte → exit 3 naming `MERGE_RR`;
    `AUTO_MERGE` beside a `CHERRY_PICK_HEAD` → exit 3 naming `CHERRY_PICK_HEAD`; nothing modified
    in any of the three. The same four-file registration under `delete-branch` (worktree holding a
    landed branch): exit 0.
  - [ ] No-commit case (HEAD a symbolic ref to a missing branch) whose worktree holds a built
    `target/` that `main`'s committed `.gitignore` ignores and nothing else: exit 0;
    `ignored-removed: target/`; `tip: none`.
  - [ ] Two registrations whose `gitdir` files name the same directory (the second written by
    hand): exit 3; message names both registration directories; nothing modified.
  - [ ] Worktree whose HEAD is a symbolic ref to a branch that does not exist (`git -C <repo>
    worktree add --orphan`, or the branch deleted with `update-ref -d`), holding untracked `n.md`
    byte-identical to `main`'s: exit 0; stdout `worktree: removed <abs-path>`, `tip: none`,
    `recover: none`; stderr `landed-by: content 0` and `working-tree: 1 uncommitted entries on
    main`. Same with `n.md` absent from `main`: exit 1 `worktree-not-landed`, `  untracked absent
    n.md`.
  - [ ] A second worktree registered at `<wt>/target/nested` (ignored by `<wt>`'s committed
    `.gitignore`): both verbs exit 1 `worktree-contains-worktree` naming the nested registration;
    nothing modified; a seeded removal of the guard makes this test fail by removing the nested
    worktree's directory.
  - [ ] Library-boundary test with step (1) seeded to fail: exit maps to 4 `worktree-remove-failed`;
    stderr carries `directory: <wt> not completed`, `registration: <reg> intact`, `tip: <sha40>`
    and `recover: git -C <repo> worktree remove --force <wt>`, and no `current:` line.
  - [ ] Every `delete-worktree` refusal (exit 1, 2, 3): `git -C <repo> worktree list`, `git -C
    <repo> status --porcelain`, `git -C <wt> status --porcelain` and `git -C <wt> rev-parse HEAD`
    are byte-identical to their pre-run values.

- **R48.** An entry under `.claude/agent-memory/` SHALL be classified by R45 like any other entry
  when it is in R45's populations — committed, staged, in the working tree, or untracked, the
  states in a repository whose `.gitignore` re-includes the store (this one and one other) — with no
  special case in either direction. Where the store is ignored — by **any** source git honours,
  `git -C <wt> check-ignore -q` exiting 0, the global excludes file included — it is outside R45
  and is **carried** — **ruled by Peter, 2026-10-19 (activity 7727): "`#3614`'s copy check covers
  memory"**, and on 2026-10-22 (`#3614` activity 7914) the copy check became a carry that runs in
  these verbs. `delete-branch` and `delete-worktree` SHALL run
  `docs/specs/2026-09-17-agent-memory-carry.md` R29's operation (`memory_carry::carry`) after R36's
  or R47's predicate has answered landed and before any destructive step. The key is the worktree
  directory's basename, and in `delete-worktree`'s no-commit case the trunk's committed policy tree
  is fed. The operation ends with that spec's R21 check, and returns that spec's R35 proof, which
  each verb passes to its removal step: `cleanup::execute` for `delete-branch`, with the proof for
  no worktree when the branch has none, and `cleanup::worktree_execute` for `delete-worktree`. The
  compiler refuses a call to either without a proof. A refusal of the predicate therefore runs
  before anything is written, and exit 1 keeps R6's meaning. Stderr carries the carry spec's
  `memory:` lines (its §6.2): a `memory: skipped symlink` line for each link the carry skipped,
  whether or not its population is empty, and the other `memory:` lines only when the population is
  non-empty. On exit 0 they come last,
  after R36's `landed-by:` line and R46's `working-tree:` and `ignored-removed:` lines where those
  are printed. On a refusal after the carry (an exit 4 such as `worktree-remove-failed` or
  `branch-delete-failed`), they follow R44's state lines, so R7's first line stays first. They are
  never printed before the reason line. Stdout stays R35's. A failed carry is a `MergeError::MemoryHarvestFailed` whose reason
  identifier is `memory-harvest-failed`. Its exit is 3 when nothing was written and 4 otherwise. At
  exit 4, stderr after the first line carries one `written: <path>` line per written path, a
  directory the carry created included (the carry spec's §6.2), then the
  `carry:` lines of any file R21's check failed, and none of R44's lines. R21's `memory-uncarried`
  (exit 1) stays the check's refusal when nothing was written.
  R7's exit codes are the codes of a refusal made when the carry wrote nothing. Once the carry has
  written, meaning its report's written paths are not empty, a later refusal by the verb at exit 1
  or 3 makes the verb exit 4. The refusal keeps its reason identifier. Examples are
  `delete-branch`'s lock read before step (1), R47's re-read of the worktree's HEAD and lock,
  and resolving the worktree's registration name. Its stderr is R7's first line, then one
  `written: <path>` line per written path in the carry spec's §6.2 order, then the `memory:` lines,
  and none of R44's lines, since no destructive step started. A refusal that is already exit 4 at
  its own code (`worktree-remove-failed`, `branch-delete-failed`) is unchanged. It prints R44's
  lines, then the `memory:` lines, and no `written:` line.
  *Anchors: `V-Consistency` statement — "the same problem gets the same shape": a memory file is a
  file, and the one divergence (ignored memory survives teardown) is Peter's ruling on `#3614`
  (2026-09-15, "Automate the copy-back"), stated in one sentence. `P-Worktrees` statement —
  tracking is the guarantee, so a tracked or untracked memory file is already inside the
  predicate's range. `P-PreserveDecisionSpace` — the carry and its check are specified once, in the
  carry spec, and this spec cites them. `P-TrustworthySignal` — "A verification signal means what it
  reports": exit 1 asserts nothing changed, so the carry, which writes, runs after every exit-1
  refusal. `#3641` body — the one real loss the September sweep found was an uncommitted Charon
  lesson in a detached tree, an untracked entry R45 classifies *absent* and R46 names. Rejected:
  treating memory as content the predicate must find on `main` even when ignored — every carried
  worktree in the other repositories where the store is never on `main` would refuse forever.
  Rejected: excluding memory from R45 and deferring every memory file to the carry — in a
  tracked-memory repository the carry writes nothing into the primary (`#3614` F-E1), so the
  uncommitted Charon lesson would be deleted with no refusal. **The any-source clause is the
  author's reading of Peter's finding-8 ruling, raised for him (§9).** Revision 6 changes no part of
  that reading. The exit-0 position of the `memory:` lines is the author's; `V-Maintainability` —
  "Changes land minimally": R46's lines stay the one block `libs/merge-core/cleanup.rs`'s
  `Evidence::stderr_lines` prints, in its order, and the memory lines follow that block. Rejected:
  the memory lines straight after `landed-by:`, which splits the block. One `written:` line per
  path, not per file, is Peter's ruling (the carry spec's F-WRITTEN, `#3614` activity 8434). The
  refusal-path fixture is the author's; `P-TDDPairs` T1 — "written from the specification by a
  separate context": S-DEL-15's `target/locked/` fixture reaches `worktree-remove-failed` through
  the binary, with no race and no seam, so the acceptance-test author writes the test. Rejected: an
  implementer-written step test, which would add a departure from T1 that the black-box fixture
  does not need. The exit after a write is Puck's decision (`#3614` activity 8563,
  trust-then-retro), on Warden's review of the delivery-1 build. It found refusals at exit 1 and 3
  after the carry had written, and judged them a non-conformance of the code, not a conflict in the
  specs. The carry spec's R34 already says *"a later failure in the same run is exit 4 and lists
  it, and exit 3 never stands over a created directory"*, and R6 gives 1 and 3 the meaning that
  nothing was modified. `V-Honesty` — "a shaded report makes them unverifiable": an exit 1 or 3
  over a written store tells the operator nothing needs undoing. The verb raises the exit, and the
  error variant keeps its own code. So R6's per-variant pin and R7's table stay true for every run
  in which the carry wrote nothing. Nor does it reopen R7's rejection of an exit code chosen by a
  field's value: the variant's code never changes. Rejected: a new identifier for each raised
  refusal, which would double R7's table with names that differ only in what the carry did. Keeping
  the exit-4 refusals' lines unchanged is mine. `V-Maintainability` — "Changes land minimally": the
  seven-line and six-line criteria below were pinned on 2026-10-25 and stand. The black-box fixture
  is the author's: in `delete-branch` the lock is first read in R37's execution, after the carry
  (§1.4), so a worktree locked before the run reaches the raised refusal with no race. `P-TDDPairs`
  T1 — "written from the specification by a separate context". `delete-worktree` reads the lock in
  its predicate, so only an interposition reaches its raised refusal. That test goes through the
  carry spec's `after_apply` hook and is the implementer's (carry spec §5). Rejected: a second
  seam in `cmd/puck/merge.rs`. Passing the proof is Peter's ruling (the carry spec's F-TOKEN,
  `#3614` activity 8872), specified once in the carry spec's R35 (`P-PreserveDecisionSpace`, as
  above).
  Superseded (revision 6, as amended 2026-10-28): the raised-refusal criterion's line "a line that begins `written: ` and ends `/.claude/agent-memory/.puck-carry-tmp`" — the carry spec's R31 moved the temporary directory beside the store, to `.claude/.puck-carry-tmp/` (F-TMPLOC, `#3614` activity 8964).
  Superseded (revision 6, as amended 2026-10-25): the raised-refusal criterion's "stderr is exactly four lines", with no `written:` line for the temporary directory — the carry spec's R31 now creates `.claude/agent-memory/.puck-carry-tmp/` when first needed and reports it as written (F-TMPDIR, F-WRITTEN).
  Superseded (revision 6): "When the carry's population is non-empty, stderr carries the carry spec's `memory:` lines" — a store holding only links then printed nothing, and a skipped link is the only signal of the loss the carry spec's G10 accepts (Puck's decision, `#3614` activity 8548, item 2; `V-Observability`).
  Superseded (revision 5): "R21 is what both `delete-branch` and `delete-worktree` SHALL evaluate before R45 and before any destructive step … this spec adds nothing to R21's predicate and changes nothing in it", with the caveat that R21's byte identity contradicted its merged `MEMORY.md` — under revision 7 of the carry spec R21 checks a carry that writes, so it runs after **landed** (R36), and its `MEMORY.md` rule is line containment, which closes the caveat (activity 5422, finding 5).
  Superseded (revision 5): the store-ignored criterion "both verbs exit 1 `memory-uncarried`" for an ignored note with no primary copy, and its role as the build-order pin on `#3614` R21 — the verbs now carry the note, so the dependency is held by the carry existing (the S-CARRY scenarios below) and by R6's pin on `MemoryHarvestFailed`.*
  - [ ] fixture (`.gitignore` re-including `.claude/agent-memory/`), landed branch
    (ancestry), `<wt>/.claude/agent-memory/puck-Charon/lesson.md` untracked and absent from
    `main`: `delete-branch` exits 1 `branch-not-landed` with `  untracked absent
    .claude/agent-memory/puck-Charon/lesson.md`; the file exists afterwards. Same with the file
    byte-identical at `main`'s tip: exit 0 with `working-tree: 1 uncommitted entries on main`.
  - [ ] Same fixture, the lesson committed on the branch and the branch squashed onto `main` by
    hand: exit 0 `landed-by: content 1`.
  - [ ] Store-ignored fixture (`.claude/` ignored), `<wt>/.claude/agent-memory/x/note.md` ignored
    with no primary copy (carry spec S-CARRY-6, S-CARRY-7). `delete-branch` exits 0;
    `delete-worktree` exits 0 on a clean detached tip on `main`. In both, the primary's
    `.claude/agent-memory/x/note.md` is byte-identical to the worktree's, stderr carries
    `memory: 1 copied, 0 merged, 0 conflicts`, and `ignored-removed:` lists `.claude/`.
  - [ ] The same fixture with the branch not landed: exit 1 `branch-not-landed`, and no file under
    the primary's `.claude/agent-memory/` was created or changed (S-CARRY-8).
  - [ ] The same fixture with the primary's `.claude/agent-memory` at mode `0500`: exit 3
    `memory-harvest-failed`; the worktree and the branch still exist (S-CARRY-9).
  - [ ] Fixture where `.claude/agent-memory/` is ignored only by a global excludes file the test
    installs (R49's isolation, then the pattern added), `<wt>/.claude/agent-memory/x/note.md` with
    no primary copy: the note is carried and the delete proceeds. The output never carries
    `untracked absent`.
  - [ ] `cargo test -p merge-core error_codes_pin_the_table` passes, with `MemoryHarvestFailed`
    sampled once with no written path (exit 3) and once with one (exit 4).
  - [ ] `grep -c 'fn r21_standin_runs_before_r45' cmd/puck/tests/merge_content_tier.rs` prints `0`;
    those two tests pinned the superseded order. These tests are rewritten so that their ignored
    note is now carried and the delete proceeds: `r48_store_ignored_note_with_no_primary_copy_*`
    (two), `r48_store_ignored_only_by_the_global_excludes_file_with_no_copy_is_memory_uncarried`,
    `r48_no_commit_worktree_with_an_ignored_note_and_no_primary_copy_is_memory_uncarried`,
    `r21_standin_a_primary_copy_that_differs_does_not_pass`,
    `r21_standin_a_carried_sidecar_that_differs_does_not_pass` and
    `r21_standin_one_uncarried_file_among_carried_ones_refuses_naming_it`.
    `r21_standin_recovery_output_is_the_manual_cp_line_only` moves from a CLI fixture to the
    library boundary, which is itself an edit. It takes S-DEL-26's shape: nothing is written, the
    test deletes the primary copy between the carry's apply and check steps, and the error is
    rendered through the verb's stderr function. It keeps its exit-1 `memory-uncarried` assertion
    and its `carry:` line assertion. It is never relaxed to exit 4. That library-boundary test is
    the carry spec's R21 third criterion, which the implementer writes in-crate (carry spec §5); the
    CLI form leaves `cmd/puck/tests/merge_content_tier.rs`.
  - [ ] Three more test edits are sanctioned, each because a correct build turns the unedited test
    red:
    - `r48_store_ignored_note_with_a_byte_identical_primary_copy_proceeds_naming_claude_dir`
      (`cmd/puck/tests/merge_content_tier.rs`) gains a third expected stderr line, so stderr is
      exactly `landed-by: ancestry`, `ignored-removed: .claude/`,
      `memory: 0 copied, 0 merged, 0 conflicts`. The byte-identical note is in the carry's
      population, so the population is non-empty and the counts line is printed.
    - `l2_the_printed_carry_command_does_not_overwrite_an_existing_different_sidecar` (same file) is
      renamed `l2_the_carry_never_overwrites_an_existing_different_sidecar` and rewritten. Given the
      store-ignored landed branch `feat` whose ignored `x/note.md` differs from the primary's, and the
      primary's `x/note.carried-<key>.md` holding other bytes (`<key>` the worktree directory's
      basename), when `delete-branch` runs, then it exits 0; the primary's `x/note.md` and
      `x/note.carried-<key>.md` are byte-unchanged; `x/note.carried-<key>-2.md` holds the worktree's
      bytes; and stderr carries `memory: 0 copied, 0 merged, 1 conflicts`. The two helpers only it
      calls, `carry_commands` and `store_listing`, may be removed with it.
    - `r7_reason_identifiers_observed_are_a_subset_of_the_closed_set`
      (`cmd/puck/tests/merge_acceptance.rs`) gains `memory-harvest-failed` in its `TABLE`.
  - [ ] Black-box, `delete-branch`. Take S-DEL-15's fixture: a landed branch with a clean worktree
    holding an ignored `target/locked/` at mode `555` with a regular file inside it, restored to
    `755` in teardown. Its committed `.gitignore` also ignores `.claude/`, and the worktree holds
    an ignored `.claude/agent-memory/x/n.md` with no primary copy. `delete-branch` exits 4, and
    stderr is exactly seven lines:
    - the first line, which begins `worktree-remove-failed:`;
    - R44's five lines, beginning `directory: `, `registration: `, `tip: `, `current: ` and
      `recover: `, in that order;
    - `memory: 1 copied, 0 merged, 0 conflicts`.

    The primary's `.claude/agent-memory/x/n.md` holds the bytes the note held before the run.
  - [ ] Black-box, `delete-worktree`. The same fixture on a clean detached worktree at `main`'s tip.
    `delete-worktree` exits 4, and stderr is exactly six lines:
    - the first line, which begins `worktree-remove-failed:`;
    - R44's four `delete-worktree` lines, beginning `directory: `, `registration: `, `tip: ` and
      `recover: `, in that order;
    - `memory: 1 copied, 0 merged, 0 conflicts`.

    The primary holds the note as above.
  - [ ] Black-box, `delete-branch`, a refusal raised to exit 4. A landed branch with a clean
    worktree locked before the run with `git -C <repo> worktree lock --reason other <wt>`. Its
    committed `.gitignore` ignores `.claude/`, and the worktree holds an ignored
    `.claude/agent-memory/x/n.md`. The primary's `.claude/agent-memory/` exists, is writable and
    holds no `x/`, and the primary's `.claude/` holds no `.puck-carry-tmp/`. `delete-branch` exits
    4, stdout is empty, and stderr is exactly five lines:
    - the first line, which begins `worktree-locked:` (`operational-failure:` until `#4346`);
    - a line that begins `written: ` and ends `/.claude/agent-memory/x`;
    - a line that begins `written: ` and ends `/.claude/.puck-carry-tmp`;
    - a line that begins `written: ` and ends `/.claude/agent-memory/x/n.md`;
    - `memory: 1 copied, 0 merged, 0 conflicts`.

    Afterwards the worktree, its registration's `locked` file and the branch still exist, and the
    primary's `x/n.md` holds the note's bytes. Control, in the same test: the same fixture without
    the note exits 3, and stderr is exactly one line, which begins `worktree-locked:` (`operational-failure:` until `#4346`).
  - [ ] In-crate test of `delete-worktree` in `cmd/puck/merge.rs`, a refusal raised to exit 4. A
    clean detached worktree at `main`'s tip holds an ignored `.claude/agent-memory/x/n.md` with no
    primary copy. The carry spec's `after_apply` hook makes an empty commit in the worktree.
    `delete-worktree` returns exit 4. Afterwards the worktree, its registration and the new commit
    still exist, and the primary's `x/n.md` holds the note's bytes.
  - [ ] Black-box, both verbs, a store holding only links: the carry spec's R30 criterion for a
    store whose only entry is a symlink passes. Stderr's last line is the skipped-symlink line, and
    no counts line is printed.

- **R49.** `libs/merge-core` SHALL carry a **differential test** of R45's classification against
  plain `git`, run in the test as a subprocess (permitted under R10 inside `#[cfg(test)]`), in two
  stages. **Stage 1 — the population, derived independently of the tool.** The reference
  population is computed from git alone: the committed population from `git -C <repo> diff --raw
  --no-renames <B> <T>` for every merge base `B` (`git merge-base --all`), its `:<old-mode>
  <new-mode> <old-oid> <new-oid> <status>\t<path>` records read as entries or deletions; the
  working-tree population from `git -C <wt> status --porcelain=v2 -z --untracked-files=all
  --no-renames --ignored=matching`, with `git -C <wt> ls-files -s` for each staged entry's mode
  and object id, `git -C <wt> ls-files -v` for the `h`/`S` bits, `git hash-object --no-filters`
  (never `--path`) over the on-disk bytes for each untracked and worktree entry, `readlink` for a
  symlink, and — because the status command collapses a hidden directory to one row (R45 (b),
  measured) — the ignored **files** enumerated one per line by `git -C <wt> ls-files -o -i
  --exclude-standard`, each split by `git -C <wt> check-ignore -v --no-index` plus `git ls-tree <T>
  -- <source>` into outside-the-population (a tracked `.gitignore` decisive) and untracked (any
  other source). The test SHALL assert **set equality on (state, path, mode, object id)** between
  the reference and the tool's populations before any class is compared; an entry present on one
  side only fails the test naming it. **Outside-the-population entries are not in that set** — the
  tool keeps one collapsed entry for a directory a committed rule hides (R45 (b)) while `ls-files`
  lists its files, so they are compared separately and at the collapsed granularity: the set of
  outside paths the tool reports SHALL equal the set of `!` rows of the status command that
  `check-ignore -v` attributes to a tracked `.gitignore`, and every `ls-files -o -i` file
  attributed to a tracked `.gitignore` SHALL lie under one of them. An implementer never compares
  a file to a directory.
  **Stage 2 — the classes.** For each entry the reference class is: `git -C <repo> ls-tree
  <main-tip> -- <path>` printing the same mode and object id → *identical*; else any commit of
  `git -C <repo> rev-list <T>..main` whose `git -C <repo> ls-tree <c> -- <path>` prints them →
  *superseded*; else *absent*; a deletion → *identical* iff `ls-tree <main-tip> -- <path>` prints
  nothing, else *deletion-not-on-main*. The tool's class SHALL equal the reference, entry for
  entry. Before either stage, the test SHALL assert every `git` call exited 0; otherwise it fails
  with a first line `inconclusive:` and SHALL NOT pass and SHALL NOT skip. **Isolation:** every
  fixture SHALL run with `HOME` and `XDG_CONFIG_HOME` set to fresh empty directories for the
  `git` subprocesses **and** for the library — and since a shared `cargo test` binary cannot set
  process environment per fixture safely and libgit2 resolves its global and XDG search paths
  once, the plan chooses one of two forms: a dedicated test binary for the R45/R48/R49 fixtures
  whose first act is to set both variables, or `git2::opts::set_search_path` for the global and
  XDG levels called exactly once at start-up from the fixture helper before the first repository
  is opened — and every fixture SHALL assert,
  before anything else, that a probe file `.claude/agent-memory/probe/MEMORY.md` reports `??`
  from `git status` and untracked from the library; a `!!` or ignored from either is
  `inconclusive:` — `GIT_CONFIG_GLOBAL=/dev/null` alone does not isolate `$XDG_CONFIG_HOME/git/
  ignore` (measured 2026-10-19, git 2.54.0, in the scratchpad: with global and system config
  nulled the file still reports `!!` and `check-ignore -v` names `~/.config/git/ignore:11`; with
  `XDG_CONFIG_HOME` pointed at an empty directory it reports `??`). Fixtures: (i) R45's
  squash-then-edit fixture (*superseded* and *identical* both present); (ii) a branch wholly
  unlanded (every entry *absent*) — the **positive control**, which SHALL be red under a seeded
  classifier returning *identical* for every entry; (iii) a mixed working tree (an untracked
  identical entry, an untracked absent entry, a staged and a worktree entry for one path, a
  worktree deletion, an untracked symlink, a file ignored only by `info/exclude`, a file ignored
  by a committed `.gitignore`); (iv) the two-merge-base fixture. Each **seeded control** SHALL be
  its own recorded red: a classifier that **drops one entry** — the staged member of (iii)'s pair,
  and separately a file inside an `info/exclude`-hidden directory — fails stage 1's set equality;
  the attribution seeded to name a tracked `.gitignore` for every path fails stage 1 on that file
  (reference: untracked; tool: outside); the range bound removed (all of `main` searched) fails
  R45's pre-base-revert criterion; mode comparison removed fails R45's `chmod` criterion.
  *Anchors: `P-TrustworthySignal` TS2 — the classification is an
  enumeration that gates what may be destroyed, so it ships with the check that computed reality
  (git's own tree objects and git's own population) matches the declared class, demonstrably
  failing on a seeded violation; `P-CheckCoversTheClaim` CC1(b) — a run of all-*identical*
  licenses nothing until the same instrument returned *absent* on a control; CC1(a) — compared per
  entry on the class, never on counts; CC1(c) — a reference computed over the tool's own
  populations re-verifies the listed entries and never that the list is complete, which is the
  defect Warden's round-2 blocker named: a classifier that drops an entry passed the first draft's
  test, and a dropped entry is deleted; `P-TestableByDesign` — the seam is §6's separately
  callable classification, no test-only constructor; R43's precedent. Rejected: a count-only
  comparison — two errors that cancel pass it. Rejected: `git log --find-object=<oid>` as the
  reference — it reports commits whose *diff* touches the object, not commits whose tree holds it
  at a path, so an entry carried unchanged across commits is invisible to it (CC1(a), key parity).
  Rejected: `GIT_CONFIG_GLOBAL=/dev/null` as the fixture's isolation (the convention
  `libs/merge-core/cleanup.rs`'s fixtures use) — measured not to reach the XDG ignore file, which
  libgit2 reads in-process, so R48's fixtures would pass or fail by the machine's dotfiles.*
  - [ ] `cargo test -p merge-core` runs one test per fixture (i)–(iv), each asserting rc 0 on every
    `git` call first, each asserting stage 1's set equality, each comparing stage 2 per entry.
  - [ ] Each fixture asserts the isolation probe (`??` from both instruments) before its body and
    reports `inconclusive:` otherwise.
  - [ ] Fixture (ii) is red under the seeded all-*identical* classifier; the five seeded controls
    are red — six recorded runs in the completion report, each naming the seed and the failing
    assertion; the two drop-an-entry seeds and the attribution seed fail at stage 1 naming the
    entry.


## 5. Scenarios

Given/When/Then, one per behaviour the spec locks; each traces to requirements and, where one
existed, to Glitch's scenario. "Re-derived" marks a Glitch scenario whose expected outcome this spec
changes; the reason is in the requirement cited.

| ID | Given | When | Then | R | From |
|---|---|---|---|---|---|
| S-SURF-1 | any repo | `puck merge --help`, `land --help`, `delete-branch --help` | exactly the R1–R3 subcommands and options | R1 R2 R3 | new |
| S-OPS-1 | branch tip's tree object unreadable | `land` | exit 3 `operational-failure`, nothing modified | R6 R7 | new |
| S-OPS-2 | a directory in `<repo>` read-only; delivery adds a file under it | `land` | exit 4 `checkout-sync-failed`, `main` at delivery, `prev_base:` and `rollback:` printed | R29 R6 | new (5036) |
| S-OPS-3 | `.git/refs/heads/` read-only; landed branch, clean worktree | `delete-branch` | exit 4 `branch-delete-failed`, branch survives, worktree and registration gone, R44's five lines with `directory: … removed` and `registration: … removed`, `recover:` a re-attach | R37 R44 R6 | new (5036) |
| S-OPS-4 | `.git/refs/heads/` read-only; landed branch, **no** worktree | `delete-branch` | exit 3 `operational-failure`; branch and reflog intact; `worktree list` unchanged; nothing on stdout | R37 R6 | new (`#3518`) |
| S-TOPO-1 | zero remotes, landable branch | `land` | exit 0 | R11 | T-TOPO-01 |
| S-TOPO-2 | one `https://github.com/…` remote | `land` / `delete-branch` | exit 1 `remote-case-unbuilt`, names five unbuilt pieces, no `gh`, nothing modified | R11 R12 R13 | T-TOPO-02, T-CASE2-01/02 |
| S-TOPO-3 | one `git@github.com:…` remote | `land` | as S-TOPO-2 | R11 | T-TOPO-03 |
| S-TOPO-4 | two remotes, `origin` → `acme/widget` and `upstream` → `other/widget` (the `gh repo fork --remote` layout), no override | `land` | exit 1 `remote-fork-unbuilt`; `truth: upstream other/widget`, `push: origin acme/widget`; nothing modified | R11 R51 R54 | T-TOPO-04 (re-derived 2026-10-28: was `multiple-remotes`; F16; re-derived 2026-10-31: was `remote-shape-unrecognised` under the 2026-09-15 names; F21) |
| S-TOPO-5 | one gitlab remote | `land` | exit 1 `unsupported-remote-host` naming host | R11 | T-TOPO-05 |
| S-TOPO-6 | CASE 2 and `--repo` is a worktree | `land` | `remote-case-unbuilt` first | R13 R8 | new |
| S-TOPO-7 | remote with a fetch refspec and no `url` key | either | exit 1 `remote-unenumerable` naming `origin`, nothing modified | R11 | new (5035 H2) |
| S-TOPO-8 | one remote with a non-UTF-8 name and a GitHub URL | `land` | exit 1 `remote-case-unbuilt`, name rendered escaped | R11 R12 | new (5035 H2) |
| S-TOPO-9 | `origin` → `acme/widget` and a non-UTF-8 name → `acme/gadget`, both GitHub | `land` | exit 1 `remote-shape-unrecognised` naming `origin`, `acme/gadget` and the escaped name | R11 R51 | new (5035 H2; re-derived 2026-10-28: was `multiple-remotes`, count `2`) |
| S-TOPO-10 | one remote with an empty `url` | `land` | exit 1 `remote-url-unreadable` naming `origin` | R11 | new (revision-2 gate: identifier had no producer) |
| S-TOPO-11 | one remote `origin`, in turn each accepted form: `https://…/acme/widget` with and without `.git` and a trailing `/`, `ssh://git@…`, `git@…:`, `git@GitHub.COM:Acme/Widget.git` | `land` / `delete-branch` | exit 1 `remote-case-unbuilt`; stderr line 2 `truth: origin acme/widget` | R50 R12 | new (2026-10-28) |
| S-TOPO-12 | one remote `https://github.com/acme/widget.git.git` | `land` | exit 1 `remote-case-unbuilt`; `truth: origin acme/widget.git` (one `.git` removed) | R50 | new (2026-10-28) |
| S-TOPO-13 | one remote carrying `SECRETTOKEN` as userinfo: `u:SECRETTOKEN@`, `SECRETTOKEN@` (HTTPS and `ssh://`), `ssh://git:SECRETTOKEN@`, scp-like `SECRETTOKEN@github.com:` | `land` | exit 1 `remote-url-userinfo` naming `origin`; stderr does not contain `SECRETTOKEN` | R50 R7 | new (2026-10-28) |
| S-TOPO-14 | one remote `https://github.com@SECRETTOKEN.example/acme/widget.git` | `land` | exit 1 `remote-url-userinfo`; stderr contains neither `SECRETTOKEN` nor `@` | R50 | new (2026-10-28) |
| S-TOPO-15 | one remote `https://github.com.evil.example/acme/widget.git` | `land` | exit 1 `unsupported-remote-host` naming `github.com.evil.example` | R50 | new (2026-10-28) |
| S-TOPO-16 | one remote, in turn each of R50's thirteen refused forms (`http://`, `HTTPS://`, a port on either scheme, `ssh://` with no user, `git@github.com:/…`, three path segments, an empty owner, repo `..`, a `?t=SECRETTOKEN` query, `%`, a local path, `file://`) | `land` | exit 1 `remote-url-unsupported` naming `origin`; stderr does not contain `SECRETTOKEN` | R50 R7 | new (2026-10-28) |
| S-TOPO-17 | one remote whose `url` holds a non-UTF-8 byte (written as bytes) | `land` | exit **1** `remote-url-unsupported`, not 3 | R50 R6 | new (2026-10-28) |
| S-TOPO-18 | `origin` with a second `url` value (`git config --add`); separately, `origin` with a `pushurl` naming the same repository | `land` | exit 1 `remote-url-unsupported` in both | R50 | new (2026-10-28) |
| S-TOPO-19 | `origin` → `acme/widget` with `url.https://github.com/other/.insteadOf https://github.com/acme/`; the same as `pushInsteadOf`; the same `insteadOf` at the global level, in a `.gitconfig` under a temporary `HOME` passed to the tool's process; a control `insteadOf` whose value is not a prefix | `land` | exit 1 `remote-url-unsupported` in the first three; the control exits 1 `remote-case-unbuilt` | R50 | new (2026-10-28) |
| S-TOPO-20 | `origin` = `https://github.com/acme/widget.git`, `ssh_origin` = `git@github.com:acme/widget.git` (the two-transport shape of 2026-08-21) | `land` / `delete-branch` | exit 1 `remote-shape-unrecognised` naming `origin`, `ssh_origin` and `acme/widget`; no `truth:` line; nothing modified | R51 | new (2026-10-28; `#3410`; re-aimed 2026-10-28: the collapse it accepted was struck, activity 9056) |
| S-TOPO-21 | `origin` = `https://github.com/Acme/Widget`, `mirror` = `git@github.com:acme/widget.git/` | `land` | exit 1 `remote-shape-unrecognised` naming `origin`, `mirror` and `acme/widget`, never `Acme/Widget` | R51 R50 | new (2026-10-28; re-aimed the same day, activity 9056) |
| S-TOPO-22 | `left` and `right`, both `https://github.com/acme/widget.git`; no `origin` | `land` | exit 1 `remote-shape-unrecognised` naming `left`, `right`, `acme/widget` | R51 | new (2026-10-28) |
| S-TOPO-23 | `upstream` = `git@github.com:acme/widget.git`, `origin` = `git@github.com:peter/widget.git`, no override; `main` holds no `.puck-merge.toml` | `land` / `delete-branch` | exit 1 `remote-fork-unbuilt`; stderr exactly four lines, line 2 `truth: upstream acme/widget`, line 3 `push: origin peter/widget`, line 4 `declaration: none`; line 1 names the seven pieces; no `gh` run | R51 R12 R13 R54 | new (2026-10-28; `#3598`); re-derived 2026-10-31: was `origin` = `acme`, `fork` = `peter`; F21 |
| S-TOPO-24 | `upstream` = `https://github.com/acme/widget.git`, `origin` = `git@github.com:Peter/Widget.git` | `land` | exit 1 `remote-fork-unbuilt`; `push: origin peter/widget` | R51 R50 | new (2026-10-28); re-derived 2026-10-31 (F21) |
| S-TOPO-25 | no override; in turn: `upstream`/`origin` with different repo names; `upstream`/`origin` naming one repository; `Upstream`/`origin`; `upstream`/`origins`; `upstream`/`origin`/`ssh_upstream`; `origin`/`fork` (the 2026-09-15 names) | `land` | exit 1 `remote-shape-unrecognised` naming every remote and the role names `origin` and `upstream` as defaults | R51 R54 | new (2026-10-28); re-derived 2026-10-31 (F21) |
| S-TOPO-26 | S-TOPO-23 plus `branch.main.remote origin` and `remote.pushDefault upstream` | `land` | stderr byte-identical to S-TOPO-23's | R51 | new (2026-10-28); re-derived 2026-10-31 (F21) |
| S-TOPO-27 | `upstream` = `git@github.com:peter/widget.git`, `origin` = `git@github.com:acme/widget.git` (roles swapped), no override; `main` holds no `.puck-merge.toml` | `land` | exit 1 `remote-fork-unbuilt`, `truth: upstream peter/widget`, `push: origin acme/widget` — the offline limit without a declaration; R52's identity check is what refuses it, and S-TOPO-43 is the declaring case | R51 R52 | new (2026-10-28; §3 residual); re-derived 2026-10-31 (F21) |
| S-TOPO-28 | `origin` → GitHub `acme/widget`, `backup` → `https://gitlab.example.com/acme/widget.git` | `land` | exit 1 `unsupported-remote-host` naming `backup` and `gitlab.example.com` | R50 R11 | new (2026-10-28) |
| S-TOPO-29 | `a` → GitLab and `b` → a userinfo URL, then the URLs swapped; separately a fetch-only orphan `ghost` beside a userinfo `origin` | `land` | `unsupported-remote-host` naming `a`, then `remote-url-userinfo` naming `a`; the orphan case `remote-unenumerable` naming `ghost`; no stderr contains `SECRETTOKEN` | R11 R50 R8 | new (2026-10-28) |
| S-TOPO-30 | S-TOPO-23's remotes, `--repo` a linked worktree | `land` | `remote-fork-unbuilt` first, not `repo-not-primary` | R13 R8 | new (2026-10-28) |
| S-TOPO-31 | one remote `origin` → `acme/widget`; `main` holds `.puck-merge.toml` = `landing = "fork"` + `canonical = "acme/widget"` | `land` / `delete-branch` / `delete-worktree` | exit 1 `remote-fork-required`; stderr one line naming `.puck-merge.toml`, `landing = "fork"`, `origin`, `acme/widget`, `expects remotes origin and upstream`; no `truth:`, `push:` or `declaration:` line; nothing modified; with `--repo` a linked worktree, `land` reports `remote-fork-required`, not `repo-not-primary` | R53 R51 R7 R13 | new (2026-10-28; F17, F18); re-derived 2026-10-31: substring (F21) |
| S-TOPO-32 | one remote `upstream` → `acme/widget`, then → `other/widget`; `main` declares with `canonical = "acme/widget"` | `land` | first: exit 1 `remote-fork-required` naming `upstream` and `expects remotes origin and upstream`; second: exit 1 `remote-not-canonical` naming `upstream`, `other/widget` and `acme/widget` | R53 R51 | new (2026-10-28; F17, F18); re-derived 2026-10-31: the second was `remote-fork-required` while `upstream` held no role (F21) |
| S-TOPO-33 | no remote; `main` declares with `canonical = "acme/widget"`; landable branch | `land` | exit 1 `remote-fork-required`; `main` unchanged | R53 R51 R6 | new (2026-10-28; F17) |
| S-TOPO-34 | S-TOPO-23's remotes; `main` declares with `canonical = "acme/widget"` | `land` | exit 1 `remote-fork-unbuilt`; stderr four lines, lines 1–3 byte-identical to S-TOPO-23's, line 4 `declaration: fork` where S-TOPO-23's is `declaration: none` | R53 R51 R12 | new (2026-10-28; F17, F19) |
| S-TOPO-35 | in turn: the two-key declaration (`canonical = "acme/widget"`) committed only on `<branch>`; the same content only untracked in the primary checkout; `puck.landing fork` set in local config with no file | `land` | one remote `origin`: exit 1 `remote-case-unbuilt`, stderr byte-identical to the same fixture without the file or key; no remote, the first: exit 0 | R53 | new (2026-10-28; F17) |
| S-TOPO-36 | `main` declares with `canonical = "acme/widget"`; in turn the file deleted uncommitted in the primary checkout, the deletion staged with `git rm` and uncommitted, and `<branch>` committing its deletion; one remote `origin` | `land` | exit 1 `remote-fork-required` in all three | R53 | new (2026-10-28; F17) |
| S-TOPO-37 | one remote `origin`; `main` holds each of R53's twenty-two malformed contents in turn, `landing = "fork"` with no `canonical` key among them; then `landing = "forks"` with `canonical = "acme"` | `land` | exit 1 `merge-declaration-invalid` naming `.puck-merge.toml` and the `failed:` class R53 gives each; the pair reports `failed: landing`; never `remote-case-unbuilt` or `remote-not-canonical`; stderr does not contain `SECRETVALUE` in either case | R53 R7 | new (2026-10-28; F17, F18) |
| S-TOPO-38 | `.puck-merge.toml` on `main` as a symlink to a valid two-key declaration (`canonical = "acme/widget"`); separately as a directory | `land` | exit 1 `merge-declaration-invalid`, `failed: mode`, not a regular file | R53 | new (2026-10-28; F17) |
| S-TOPO-39 | one remote `origin`; `main` holds each of R53's nine accepted forms of the two-key declaration (`canonical = "acme/widget"`) in turn | `land` | exit 1 `remote-fork-required` | R53 | new (2026-10-28; F17, F18) |
| S-TOPO-40 | one remote `origin`; `main` declares with `canonical = "acme/widget"`; the declaration's loose object made unreadable | `land` | exit 3 `operational-failure` naming `.puck-merge.toml`; `main` unchanged; `inconclusive:` if the object is packed | R53 R6 | new (2026-10-28; F17) |
| S-TOPO-41 | `main` declares with `canonical = "acme/widget"`; in turn S-TOPO-20's two remotes and one GitLab remote | `land` | exit 1 `remote-shape-unrecognised`, then `unsupported-remote-host`: the declaration changes neither | R53 R11 R8 | new (2026-10-28; F17) |
| S-TOPO-42 | only branch `trunk`; one remote `origin` → `acme/widget` | `land` | exit 1 `trunk-missing`, never `remote-case-unbuilt`; stderr exactly two lines, line 2 `truth: origin acme/widget` | R53 R14 R12 | new (2026-10-28; F17); re-derived 2026-10-31: was one line; F20 |
| S-TOPO-43 | `upstream` = `git@github.com:peter/widget.git`, `origin` = `git@github.com:acme/widget.git` (S-TOPO-27's swapped roles); `main` declares with `canonical = "acme/widget"` | `land` / `delete-branch` | exit 1 `remote-not-canonical`; stderr one line naming `.puck-merge.toml`, `canonical`, `upstream`, `peter/widget`, `acme/widget`; no `truth:` line; nothing modified | R53 R51 R7 | new (2026-10-28; F18); re-derived 2026-10-31 (F21) |
| S-TOPO-44 | `upstream` = `git@github.com:other/widget.git`, `origin` = `git@github.com:peter/widget.git`; `main` declares with `canonical = "acme/widget"` | `land` | exit 1 `remote-not-canonical` naming `other/widget` and `acme/widget` | R53 | new (2026-10-28; F18); re-derived 2026-10-31 (F21) |
| S-TOPO-45 | S-TOPO-23's remotes; `main` declares with `canonical = "Acme/Widget"` | `land` | exit 1 `remote-fork-unbuilt`; line 4 `declaration: fork` | R53 R12 | new (2026-10-28; F18) |
| S-TOPO-46 | one remote `origin` = `https://github.com/other/widget.git`; `main` declares with `canonical = "acme/widget"` | `land` | exit 1 `remote-fork-required`, not `remote-not-canonical`: `origin` holds no canonical role | R53 R8 | new (2026-10-28; F18); re-derived 2026-10-31: was `remote-origin-not-canonical` (F21) |
| S-TOPO-47 | `main`'s root tree holds `.puck-merge.toml` at raw mode `100664` (written with `git mktree`) holding the two-key declaration (`canonical = "acme/widget"`); one remote `origin` | `land` | exit 1 `merge-declaration-invalid`, `failed: mode`; `inconclusive:` if `git cat-file tree` does not begin `100664 ` | R53 | new (2026-10-28; F19) |
| S-TOPO-48 | only branch `trunk`; S-TOPO-23's remotes | `land` | exit 1 `trunk-missing`, never `remote-fork-unbuilt`; stderr exactly two lines, line 2 `truth: upstream acme/widget`, no `push:` or `declaration:` line | R53 R14 R12 | new (2026-10-28; F19); re-derived 2026-10-31: was one line; F20; line 2 re-derived the same day (F21) |
| S-TOPO-49 | zero remotes, a commit on `main`, landable branch; each of R11's seven variables set alone in turn in the tool's environment; with `GIT_CONFIG_GLOBAL`, also `delete-branch` on a landed branch and `delete-worktree` on a detached worktree | `land` / `delete-branch` / `delete-worktree` | exit 1 `git-env-unsupported` naming the variable; `main`, the branch and the worktree unchanged | R11 R6 R7 | new (2026-10-28; F19) |
| S-TOPO-50 | as S-TOPO-49, in turn: `GIT_DIR` empty; `GIT_CONFIG_NOSYSTEM=0`; `GIT_CONFIG_SYSTEM` and `GIT_DIR` together; `GIT_CONFIG_PARAMETERS` carrying `SECRETTOKEN` in a URL; `GIT_CONFIG_GLOBAL` set beside a userinfo `origin` | `land` | exit 1 `git-env-unsupported` in each; `GIT_CONFIG_SYSTEM` named before `GIT_DIR`; stderr contains neither `SECRETTOKEN` nor `://` | R11 R8 | new (2026-10-28; F19) |
| S-TOPO-51 | as S-TOPO-49, in turn: only `GIT_CONFIG_KEY_0` and `GIT_CONFIG_VALUE_0` set; only `GIT_CONFIG` set | `land` | exit 0: the list of seven is closed | R11 | new (2026-10-28; F19) |
| S-TOPO-52 | `GIT_CONFIG_GLOBAL` set and `--repo` a linked worktree; separately `GIT_DIR` set and `--repo` not a repository | `land` | `git-env-unsupported`, not `repo-not-primary`; then exit 2 `not-a-repository` | R13 R11 R8 | new (2026-10-28; F19) |
| S-TOPO-53 | two remotes named by the single bytes `\xff` and `\xfe`; separately a remote `a\b` and a remote holding a tab byte, each beside `origin`; separately one remote `a b` → `acme/widget` | `land` | exit 1 `remote-shape-unrecognised` with `\xff` and `\xfe` as distinct four-character escapes, `a\\b` and `a\x09c`, no tab byte in stderr; the `a b` remote: `truth: a b acme/widget` and `push: a b acme/widget` | R11 R12 | new (2026-10-28; F19) |
| S-TOPO-54 | S-TOPO-19's three rewrite fixtures; separately an empty-string `insteadOf` at the local level | `land` | exit 1 `remote-url-unsupported`, line 1 naming `insteadOf at the local level`, `pushInsteadOf at the local level` and `insteadOf at the global level` in turn, and the empty value `insteadOf at the local level`; each with `git config --show-origin --get-regexp insteadof`; no `://` or `@` | R50 | new (2026-10-28; F19) |
| S-TOPO-55 | a global `.gitconfig` under a temporary `HOME` with an `includeIf "hasconfig:remote.*.url:…"` include that sets a `pushInsteadOf` for `origin`'s URL; one remote `origin` → `acme/widget` | `land` | exit 1 `remote-case-unbuilt`, `truth: origin acme/widget`: the tool does not see the include (§3 residual (2)); positive control `git remote get-url --push --all origin` prints the rewritten URL, else `inconclusive:` | R50 | new (2026-10-28; F19) |
| S-TOPO-56 | `origin` = `git@github.com:acme/widget.git`, `fork` = `git@github.com:peter/widget.git`, with `puck-roles.fork = fork` and `puck-roles.canonical = origin` at the local level; `main` holds no `.puck-merge.toml` | `land` / `delete-branch` | exit 1 `remote-fork-unbuilt`; `truth: origin acme/widget`, `push: fork peter/widget` | R54 R51 R12 | new (2026-10-31; F21) |
| S-TOPO-57 | S-TOPO-23's remotes, in turn: `puck-roles.fork` in a global `.gitconfig` under a temporary `HOME`; `puck-roles.forks`; `puck-roles.x.fork`; two values of `puck-roles.fork`; the value `-x`; the value `a b`; a bare `fork` line; `puck-roles.fork = upstream` alone; `puck-roles.canonical = mirror` | `land` | exit 1 `remote-roles-invalid`, one stderr line, `failed: level`, `keys`, `keys`, `values`, `name`, `name`, `name`, `roles`, `missing` in turn; no stderr contains `-x`; nothing modified | R54 R7 | new (2026-10-31; F21) |
| S-TOPO-58 | S-TOPO-23's remotes with `main` declaring `canonical = "acme/widget"`, and the swapping override `puck-roles.fork = upstream`, `puck-roles.canonical = origin` | `land` / `delete-branch` | exit 1 `remote-not-canonical` naming `origin`, `peter/widget`, `acme/widget` and the override; no `push:` line; the same override without the declaration: exit 1 `remote-fork-unbuilt` with `truth: origin peter/widget` | R53 R54 R51 | new (2026-10-31; F21) |
| S-TOPO-59 | one remote `origin` → `acme/widget`, no override, then with `puck-roles.canonical = upstream`, then with `puck-roles.canonical = origin` in its place; separately S-TOPO-23's remotes with `PUCK-ROLES.fork = origin` and `puck-roles.canonical = upstream` | `land` | `remote-case-unbuilt`, then `remote-roles-invalid` `failed: missing`, then `remote-roles-invalid` `failed: roles`; the case-folded section: `remote-fork-unbuilt` as S-TOPO-23 | R54 | new (2026-10-31; F21); re-derived 2026-10-31: the one-remote `roles` case added (Cerberus, round 5, M3) |
| S-TOPO-60 | `origin` and `ssh_origin` both → `acme/widget`, with `puck-roles.forks = origin`; then the same with `origin` carrying `SECRETTOKEN` userinfo | `land` | `remote-roles-invalid`, not `remote-shape-unrecognised`; then `remote-url-userinfo`, R50 first; no stderr contains `SECRETTOKEN` | R54 R50 R51 R8 | new (2026-10-31; F21) |
| S-TRUNK-1 | no `main`; `init.defaultBranch=main` | `land` | exit 1 `trunk-missing` | R14 | T-TOPO-06/10 |
| S-TRUNK-2 | only branch is `MAIN`; case-insensitive filesystem, precondition asserted | `land` | exit 1 `trunk-missing` | R14 R5 | new (5035 C1) |
| S-PRIM-1 | primary on `scratch-notes` | `land` | exit 1 `primary-not-on-trunk`, names path and branch, HEAD unchanged | R15 | T-TOPO-07 (re-derived: refuse) |
| S-PRIM-2 | primary on `main`, clean | `land` | proceeds, no prompt | R15 | T-TOPO-08 |
| S-PRIM-3 | primary detached | `land` | exit 1 `primary-detached` | R15 | T-TOPO-09 |
| S-PRIM-4 | primary on `main`, dirty (tracked / untracked) | `land` | exit 1 `primary-dirty` | R15 | T-TOPO-11 |
| S-PRIM-5 | primary on `main`, only ignored files | `land` | proceeds | R15 | new |
| S-PRIM-6 | `--repo` is a linked worktree | either | exit 1 `repo-not-primary` naming primary path | R4 | new |
| S-IN-1 | `--repo` not a repo root | either | exit 2 `not-a-repository` | R4 | T-PRE-04 |
| S-IN-2 | `--branch` has no `refs/heads/` ref; a tag of that name exists | `land` | exit 2 `branch-not-found` | R5 R16 | T-PRE-05 |
| S-IN-3 | `--branch main` | either | exit 2 `branch-is-trunk` | R16 | new |
| S-IN-4 | `--message-file` and `--as-is` | `land` | exit 2 | R2 | new |
| S-IN-5 | `--repo` or `--branch` omitted | either | exit 2, nothing modified | R2 R3 | new (5036) |
| S-REF-1 | tag `feat` shadows branch `feat` | `land` then `delete-branch` | branch commit lands; only the branch is deleted; tag remains | R5 | new (5029 F1) |
| S-REF-2 | branch `main` only; case-insensitive filesystem, precondition asserted | `--branch MAIN`, either | exit 2 `branch-not-found` naming `MAIN`; `main` and its reflog intact | R5 R16 | new (5035 C1, 5036 G-CASE) |
| S-REF-3 | branch `feat` with a worktree, or checked out in the primary; same precondition | `--branch FEAT`, either | exit 2 `branch-not-found`; branch, reflog and worktree registration intact | R5 R19 R36 | new (5036) |
| S-PRE-1 | worktree at UUID path | `land` | exit 0, `worktree:` names it | R19 | T-PRE-01 |
| S-PRE-2 | branch not ahead / already landed | `land` | exit 1 `branch-not-ahead`, `main` unchanged | R17 | T-PRE-02, T-VER-03 |
| S-PRE-3 | worktree dirty (tracked mod) | `land` | exit 1 `worktree-dirty`, nothing touched | R19 | T-PRE-03 |
| S-PRE-4 | branch with no worktree | `land` | exit 0, `worktree: none` | R19 | new (G3) |
| S-PRE-5 | worktree directory unreadable (`chmod 000`) | `land` | exit 3 `operational-failure`, nothing modified | R19 R6 | new (5035 M2) |
| S-BASE-1 | trunk moved, non-conflicting | `land` | exit 1 `base-moved` with count and `rebase main`; nothing modified | R18 | T-SQ-03 (re-derived: refuse) |
| S-BASE-2 | trunk moved, conflicting | `land` | identical to S-BASE-1; worktree attached | R18 | T-SQ-02 (re-derived: no paths) |
| S-BASE-3 | after operator rebases | `land` | exit 0 | R18 | new |
| S-BASE-4 | S-BASE-1 twice | `land`, `land` | identical refusal both times | R18 R8 | T-SQ-05 |
| S-SHAPE-1 | 3 commits, no flag | `land` | exit 1 `shape-undeclared` naming 3 and both flags | R20 | new (G2) |
| S-SHAPE-2 | 3 WIP commits, `--message-file` | `land` | one commit, tree identical, parent = prev `main` | R20 R21 | T-SQ-01 |
| S-SHAPE-3 | 3 commits each `#N`, `--as-is` | `land` | `main` = branch tip, count 3 | R20 R22 | new |
| S-SHAPE-4 | 1 commit with `#N`, no flag | `land` | branch's own commit lands, message byte-identical | R20 | T-MSG-04 |
| S-SHAPE-5 | 1 commit, `--message-file` | `land` | new commit, same tree, new message | R20 R23 | new |
| S-MSG-1 | untracked `MERGE_MESSAGE`, no flag | `land` | exit 1 `worktree-dirty` | R22 R19 | T-MSG-01 (re-derived: no fallback) |
| S-MSG-2 | message with `#3514` at column 0 | `land` | stored verbatim | R23 | new |
| S-MSG-3 | empty / whitespace message | `land` | exit 2 `message-empty-subject` | R23 | new (5029 F8) |
| S-MSG-4 | message without `#N` | `land` | exit 2 `message-task-number-missing` | R24 | new (5028 r3) |
| S-MSG-5 | `--as-is`, one commit lacks `#N` | `land` | exit 1 `commit-task-number-missing` naming it | R24 | new |
| S-MSG-6 | trailer present once / absent | `land` | once / absent | R25 | T-MSG-03b |
| S-MSG-7 | no committer identity, collapse | `land` | exit 1 `commit-identity-missing` | R26 | new |
| S-LAND-1 | clean CASE 1 | `land` | `main` = delivery, one parent, branch = `main`, primary synced, reflog entry | R27 R28 R29 R30 | T-LAND-01 |
| S-LAND-2 | delivery deletes a file | `land` | file absent in primary | R29 | new (5027) |
| S-LAND-3 | `merge.ff=false` | `land` | no merge commit | R27 | T-TOPO-12 |
| S-LAND-4 | hook exits 1; `gpgsign=true` | `land` | exit 0, hook not run (with control), `not-honoured:` lines | R9 | new (5029 F6) |
| S-LAND-5 | two concurrent `land`s | both | exactly one exit 0; other `trunk-moved-during-run` | R31 | T-SQ-04 (non-gating) |
| S-LAND-6 | `reference-transaction` hook exits 1; `--as-is` | `land` | exit 0, hook not run (with control), `not-honoured: hooks/reference-transaction` | R9 | new (5035 M1, 5034 b) |
| S-LAND-7 | hooks directory unreadable | `land` | exit 0, a `not-honoured:` line containing `unreadable` | R9 | new (5035 M5) |
| S-VER-1 | no `--verify-cmd` | `land` | `prev_base:`, `rollback:`, `verify: not run` | R32 R34 | T-VER-01 |
| S-VER-2 | later unrelated git op | read report | value still pre-run `main` | R32 | T-VER-02 |
| S-VER-3 | run printed rollback | shell | `main` back at `prev_base`, branch untouched | R32 | T-VER-04 |
| S-VER-4 | `--verify-cmd 'false \| cat'` | `land` | exit 4 `verify-failed`, not rolled back, control passes | R33 | new |
| S-VER-5 | `--verify-cmd` writes to both streams | `land` | child output on stderr only | R33 R34 | new |
| S-VER-6 | `PATH` emptied; `--verify-cmd` given | `land` | exit 4 `verify-failed` with the spawn error; `verify: failed spawn`; `main` at delivery | R33 R34 | new (5036) |
| S-VER-7 | `<repo>` path contains a space | run the printed `rollback:` / `recover:` via `sh -c` | both commands work as printed | R32 R35 | new (5035 LOW) |
| S-REP-1 | 4 WIP commits collapsed | read stdout | nine lines, `commits: 4 -> 1`, subject present | R34 | T-REPORT-01 |
| S-REP-2 | every exit-1 condition | read stderr | distinct first-line identifiers | R7 | T-REPORT-02 |
| S-DEL-1 | unlanded commit | `delete-branch` | exit 1 `branch-not-landed` with count | R36 | T-CLEAN-02 |
| S-DEL-2 | landed, worktree untracked file absent from `main` | `delete-branch` | exit 1 `branch-not-landed`, `1 of 1 entries`, `  untracked absent <path>`, file intact | R36 R45 R46 | T-CLEAN-03 (re-derived revision 5: the id and body; the refusal stands) |
| S-DEL-3 | landed, worktree only ignored files | `delete-branch` | exit 0, worktree and branch gone, `recover:` works | R36 R38 R35 | new |
| S-DEL-4 | branch is primary's HEAD | `delete-branch` | exit 1 `branch-checked-out-in-primary` | R36 | new |
| S-DEL-5 | `--base` supplied | `delete-branch` | exit 2 | R3 | new (5029 F2) |
| S-DEL-6 | worktree removed by hand earlier | `delete-branch` | exit 0, `worktree: none` | R36 | new |
| S-DEL-7 | three commits cherry-picked onto an advanced `main`; branch not an ancestor; worktree clean | `delete-branch` | exit 0; branch and worktree gone; stderr `landed-by: patch-equivalence 3`; printed `recover:` recreates the branch at `tip:` when run at once | R36 R42 R35 | new (`#3704`) |
| S-DEL-8 | S-DEL-7 plus one commit on no `main` commit | `delete-branch` | exit 1 `branch-not-landed`, `1 of 4`, `  unlanded <sha>` naming it and no other SHA; no `landed-by:` | R36 R42 | new (`#3704`) |
| S-DEL-9 | branch range holds a merge commit, rest cherry-picked, side branch's files at `main`'s tip | `delete-branch` | exit 0; `landed-by: content <F>`; the retired merge identifier appears nowhere on stderr | R36 R42 R45 | new (`#3704`; re-derived revision 5: R42 declines and R45 decides) |
| S-DEL-10 | branch commit and `main`'s copy differ only in indentation of a changed line; `git cherry` prints `-` (precondition asserted) | `delete-branch` | exit 1 `branch-not-landed`, `1 of 1`, `  whitespace-differs <sha>`; nothing modified | R42 | new (`#3704`) |
| S-DEL-11 | S-DEL-7 plus one `--allow-empty` commit | `delete-branch` | exit 0; `landed-by: content 3`; the library classification still returns `unlanded` for the empty commit | R42 R45 | new (`#3704`; re-derived revision 5: the empty commit changes no entry) |
| S-DEL-12 | orphan branch, unrelated history | `delete-branch` | exit 1 `branch-not-landed`, `1 of 1` | R42 | new (`#3704`) |
| S-DEL-13 | branch landed by `puck merge land`, worktree clean | `delete-branch` | exit 0; stderr `landed-by: ancestry`; stdout four lines | R36 R35 | new (`#3704`) |
| S-DEL-14 | landed branch, no worktree; two `delete-branch` processes started together | both | exactly one exits 0; the other exits 1 `branch-moved-during-run` with `current: gone`, no `recover:`, nothing of its own modified (non-gating stress check as S-LAND-5; the deterministic form is R37's library-boundary criterion) | R37 R44 R7 | new (`#3518`, 5038 H2) |
| S-DEL-15 | landed branch, clean worktree, ignored `target/locked/` mode `555` holding a file | `delete-branch` | exit 4 `worktree-remove-failed`; first line names `target/locked`; `directory: … not completed`, `registration: … intact`, `current:` = `tip:`; `worktree list` still names `<wt>`; branch intact; after `chmod 755` the printed `recover:` exits 0 and a re-run exits 0 `worktree: none` | R37 R44 R6 | new (`#3520`) |
| S-DEL-16 | landed branch whose worktree holds the `target/` that `cargo build` produced for a one-file crate committed on the branch | `delete-branch` | exit 0; `<wt>` and `<reg>` gone; `worktree list` no longer lists it; branch gone; `recover:` works | R38 R37 R35 | new (`#3520` — the incident's shape; S-DEL-3's single file passed while this failed) |
| S-DEL-17 | landed branch, worktree holds an ignored symlink to a directory outside `<wt>` containing a file | `delete-branch` | exit 0; `<wt>` gone; the outside directory and its file intact | R38 R41 | new |
| S-DEL-18 | landed (ancestry), untracked file byte-identical to `main`'s, mode included | `delete-branch` | exit 0; `landed-by: ancestry`; `working-tree: 1 uncommitted entries on main`; `<wt>` and branch gone | R36 R45 R46 | new (`#3641`) |
| S-DEL-19 | three commits each changing a distinct file, squashed onto `main` by hand; `git cherry` prints three `+` (precondition asserted) | `delete-branch` | exit 0; `landed-by: content 3`; `recover:` recreates the branch at `tip:` when run at once | R36 R45 | new (`#3641`, item 1 — the collapse case) |
| S-DEL-20 | S-DEL-9 with one of the side branch's files absent from `main` | `delete-branch` | exit 1 `branch-not-landed`; `  committed absent <path>`; `commits: not classified — merge commit(s) in range: <sha>`; nothing modified | R42 R45 R46 | new (`#3641`) |
| S-DEL-21 | branch reverts `f` to a pre-base version that is in `main`'s history and in no commit of `<tip>..main` | `delete-branch` | exit 1 `branch-not-landed`; `  committed absent f`; nothing modified | R45 | new (§3 residual, refused on purpose) |
| S-DEL-22 | one commit changing `x.py` not on `main`, plus untracked `c.md` absent | `delete-branch` | exit 1; `2 of 2 entries`; `  committed absent x.py` then `  untracked absent c.md`; `commits:` block; stdout empty | R46 | new (`#3641` — every entry in one report) |
| S-DEL-23 | landed, worktree holds only ignored `target/` and `plugin/` | `delete-branch` | exit 0; `ignored-removed: target/ plugin/`; no `working-tree:` line | R46 R38 | new |
| S-DEL-24 | worktree left in a merge conflict (unmerged entry) | `delete-branch` | exit 3 `operational-failure`; nothing modified | R45 R6 | new |
| S-DEL-25 | re-including fixture, untracked `.claude/agent-memory/puck-Charon/lesson.md` absent from `main` | `delete-branch` | exit 1 `branch-not-landed` naming it as `untracked absent`; file intact | R48 | new (`#3641` — the one real loss the sweep found) |
| S-DEL-26 | store-ignored fixture, ignored memory note already byte-identical in the primary; library boundary: the test deletes the primary copy between the carry's apply and check steps (carry spec R31's seam), and the error is rendered through the verb's stderr function | `delete-branch` / `delete-worktree` | exit 1 `memory-uncarried`, nothing written by the carry, worktree intact | R48 | new (`#3614` R21's producer in this table; re-derived revision 6: the CLI fixture with no primary copy is now carried, S-DEL-38) |
| S-DEL-27 | landed branch, clean worktree, `<reg>/locked` present but unreadable (`chmod 000`, restored in teardown; separately a dangling symlink, a FIFO and a directory) | `delete-branch` | exit 3 `worktree-lock-unreadable`; message carries `Recover`; nothing modified; `worktree list` unchanged | R36 R6 R7 | new (`#4057` build findings 1 and 5, §1.4; row added revision 5 because R7's own criterion requires a producer and `main` had none) |
| S-DEL-28 | landed branch whose worktree registration exists on disk but libgit2's list omits it (registration directory at mode `600`, restored in teardown) | `delete-branch` | exit 3 `worktree-registration-unlisted`; message names which of `commondir`, `gitdir`, `HEAD` is unreadable and `worktree prune`; nothing modified | R36 R6 R7 | new (`#4057` build findings 3 and 4, §1.4; row added revision 5, same reason) |
| S-DWT-1 | detached worktree at an ancestor of `main`, clean | `delete-worktree` | exit 0; stdout exactly `worktree:`, `tip:`, `recover:`; `<wt>` and `<reg>` gone; refs unchanged; stderr `landed-by: ancestry` | R47 R1 | new (`#3641`, item 3) |
| S-DWT-2 | detached at a commit not on `main`, its one changed file byte-identical at `main`'s tip | `delete-worktree` | exit 0; `landed-by: content 1`; `recover:` recreates a detached worktree at `tip:` | R47 R45 | new |
| S-DWT-3 | detached, changed file absent from `main` | `delete-worktree` | exit 1 `worktree-not-landed`; `1 of 1 entries`; `  committed absent <path>`; `commits:` block; nothing modified | R47 R46 | new |
| S-DWT-4 | detached, tip on `main`, untracked `lesson.md` absent | `delete-worktree` | exit 1 `worktree-not-landed`; `  untracked absent lesson.md`; file intact | R47 R48 | new |
| S-DWT-5 | worktree with a branch checked out | `delete-worktree` | exit 1 `worktree-has-branch` naming the branch and `delete-branch`; nothing modified | R47 | new |
| S-DWT-6 | `--worktree` is the primary / a directory inside a worktree / a registration whose directory is gone | `delete-worktree` | exit 2 `worktree-not-found`; the third names `worktree prune`; nothing modified | R47 | new |
| S-DWT-7 | `--worktree` is a symlink to `<wt>` | `delete-worktree` | resolves to `<wt>`'s registration; proceeds as S-DWT-1; stdout names the recorded path | R47 | new |
| S-DWT-8 | detached worktree with a readable `locked` file | `delete-worktree` | exit 3 `worktree-locked` (`operational-failure` until `#4346`); nothing modified | R47 | new |
| S-DWT-9 | step (1) seeded to fail (library boundary) | `delete-worktree` | exit 4 `worktree-remove-failed`; `directory: … not completed`, `registration: … intact`, `tip:`, `recover: … worktree remove --force …`; no `current:` | R47 R44 | new |
| S-DEL-29 | branch of a commit and its revert (net no change); `git cherry` prints two `+` | `delete-branch` | exit 0; `landed-by: content 0`; branch and worktree gone | R36 R45 | new (round 2, finding 7) |
| S-DEL-30 | `git add -N ita.txt` in the worktree | `delete-branch` | exit 3 `operational-failure` naming `ita.txt` and `intent-to-add`; nothing modified | R45 R6 | new (round 2, finding 2 — measured ` A`) |
| S-DEL-31 | untracked directory at mode `000` holding a file; separately an untracked file at `000` | `delete-branch` | exit 3 naming the path; the directory and its file survive; seeded removal of the tool's walk makes the test fail | R45 R6 | new (round 2, finding 3 — measured: git warns and drops it, libgit2 skips it) |
| S-DEL-32 | tracked file with `assume-unchanged` (then `skip-worktree`), edited on disk | `delete-branch` | exit 3 naming the path and the bit; nothing modified | R45 | new (round 2, finding 4 — measured hidden from status) |
| S-DEL-33 | `.claude/settings.local.json` ignored only by a global excludes file the test installs; no copy on `main` | `delete-branch` | exit 1 `branch-not-landed`, `  untracked absent .claude/settings.local.json`; same via `info/exclude`; outside the population via a committed `.gitignore` | R45 R46 | new (Peter's finding-8 ruling) |
| S-DEL-34 | untracked nested repository `inner/`; separately a modified committed submodule | `delete-branch` | exit 3 naming it; nothing modified | R45 | new (round 2, finding 2) |
| S-DEL-35 | committed `.gitattributes` with a `filter.*.clean` driver that writes a marker | `delete-branch` | class keyed on on-disk bytes; marker absent after the run; positive control `git add` creates it | R45 R9 | new (round 2, finding 5) |
| S-DEL-36 | worktree mid-rebase onto `main`, HEAD detached, `worktree list` names the branch | `delete-branch` | finds the worktree by `rebase-merge/head-name`; exit 3 naming the rebase; branch, worktree and rebase state untouched | R36 R47 | new (round 2, finding 12) |
| S-DEL-37 | a second registration at `<wt>/target/nested` | `delete-branch` / `delete-worktree` | exit 1 `worktree-contains-worktree` naming it; nothing modified | R47 R36 R7 | new (round 2, finding 8) |
| S-DEL-38 | memory ignored by `.claude/` in `.gitignore`, and separately only by the global excludes file; no primary copy / byte-identical primary copy | either | exit 0 in all four: the note is in the primary byte-identical, stderr carries `memory: 1 copied, 0 merged, 0 conflicts` where it was copied; never an `untracked absent` line | R48 | new (round 2, the author's reading of the finding-8 ruling, raised in §9; re-derived revision 6: the no-copy case is carried, not refused) |
| S-DEL-40 | S-DEL-38's no-copy fixture with the primary's `.claude/agent-memory` at mode `0500` | either | exit 3 `memory-harvest-failed`; nothing written; worktree and branch intact | R48 R7 | new (revision 6: the identifier's exit-3 producer) |
| S-DEL-41 | two ignored notes with no primary copy, `x/a.md` and `y/b.md`; the primary's `.claude/agent-memory/x/` exists and is writable, and `.claude/agent-memory/` itself is mode `0500` so `y/` cannot be created (`puck home`'s R10 read-only-after-one-write shape) | either | exit 4 `memory-harvest-failed`; stderr carries `written:` naming `x/a.md`, and no R44 line; the worktree and branch still exist | R48 R44 R7 | new (revision 6: the identifier's exit-4 producer, end to end) |
| S-DWT-10 | worktree mid-rebase (detached, `worktree list` names the branch); separately mid-merge and mid-bisect | `delete-worktree` | exit 1 `worktree-has-branch` naming the branch / exit 3 naming the state; nothing modified | R47 | new (round 2, finding 12) |
| S-DWT-11 | two registrations whose `gitdir` files name one directory | `delete-worktree` | exit 3 naming both registrations; nothing modified | R47 | new (round 2, finding 12) |
| S-DWT-12 | HEAD a symbolic ref to a branch that does not exist; untracked `n.md` identical to `main`'s / absent | `delete-worktree` | exit 0, `tip: none`, `recover: none`, `landed-by: content 0`, `working-tree: 1 …` / exit 1 `worktree-not-landed` | R47 R46 | new (round 2, finding 12) |
| S-DEL-39 | directory `notes/` hidden by `info/exclude`, holding one file identical to `main`'s and one absent; status prints one `! notes/` row | `delete-branch` | exit 1 `branch-not-landed`, `  untracked absent notes/deep/b.md`, no line for the identical file or the directory; via a committed `.gitignore` instead: exit 0, `ignored-removed: notes/` | R45 R46 R49 | new (round 3, High — measured collapse) |
| S-DWT-13 | registration holding `sequencer/` (two-commit cherry-pick stopped), or an unforeseen file `PUCK_PROBE`, or `CLAUDE_BASE` not 40 hex, or a non-empty `MERGE_RR`, or `AUTO_MERGE` beside `CHERRY_PICK_HEAD` | `delete-worktree` | exit 3 naming the entry; nothing modified | R47 | new (round 3, Low 2 — allow-list; round 4 content rules) |
| S-DWT-15 | quiescent harness-shaped registration: `CLAUDE_BASE` (40 hex), `MERGE_RR` (0 bytes), `AUTO_MERGE`, `REBASE_HEAD`, no in-progress marker; detached at an ancestor of `main`, clean | `delete-worktree` (and `delete-branch` on a landed branch) | exit 0; `<wt>` and `<reg>` gone | R47 R36 | new (round 4, High — measured census: 12/12 here, 161/161 in another repository relayed, carry `CLAUDE_BASE`) |
| S-DWT-14 | no-commit case whose worktree holds only a `target/` that `main`'s committed `.gitignore` ignores | `delete-worktree` | exit 0; `ignored-removed: target/`; `tip: none` | R47 R45 | new (round 3, Low 3) |

Glitch scenarios with no row: T-MSG-02, T-MSG-02b (majority-type inference — no such behaviour,
R23); T-MSG-03 (mechanised trailer — F8, R25 is its replacement); T-LAND-02 (rebase-and-retry — F4;
its race half is R39); T-CLEAN-01 (`git cherry` rc — structurally absent, R36 rationale); CW-2,
CW-3 (not properties of the tool).

## 6. Data model and contract

**CLI contract** — R1–R3 (surface), R6–R7 (exit codes and reason identifiers), R34–R35 (stdout).

**Library contract** (`libs/merge-core/`) — the crate exposes, as separately callable steps: topology
classification (`libs/merge-core/topology.rs`, returning CASE 1, CASE 2 with the truth remote's name,
and its normalised `owner/repo`, or CASE 2-fork with both remotes' names, their roles and
normalised `owner/repo`s — R51; every R50 and R51 refusal is an error variant, never a fourth
outcome). Classification resolves the two role names internally (R54), because R54 (f) needs
the remote enumeration and R50 sits between the steps; the role-name read returns the two
names, each marked default or override, or the `remote-roles-invalid` error variant, and it is
not a separately callable step. That seam is not built, by the lead's call. The CLI composes
the environment check and classification, which runs R50, the role-name read and R51 in that
order; the **declaration read** (R53), separately callable after classification. Given the
repository and a classification result of any of the three shapes, it returns that result
unchanged together with the declaration state, which is *none* or *declared*, or it returns an
error variant. It adds no fourth shape, and the CLI prints the state as R12's `declaration:`
line. The CLI composes it directly after classification, inside R11's topology
check. Keeping it a separate step leaves classification a function of config alone, so
classification tests over a repository with no commit stay valid; the **environment check**
(R11), separately callable before both. Given a list of environment entries as (name, value)
pairs, it returns the error variant naming the present variables, or nothing. It reads no process
state itself: the CLI passes its own environment, and a test passes a list, so the check is
tested without mutating the test process's environment (`P-TestableByDesign`, "A component
receives its collaborators as constructor arguments"); preflight (returning the recorded `prev_base` and the resolved-branch identity);
delivery preparation (collapse or as-is); the conditional trunk write (which itself verifies
ancestry — R27); checkout sync with self-check (R29); the conditional branch write; verify; and the
delete predicate (returning the identity it proved landed, which conjunct proved it, and the
worktree it found) followed by the destructive steps, which consume that identity (R37) — the
three of them (directory removal, registration removal, conditional delete) each separately
callable, so R37's library-boundary tests can seed a failure at any one and assert the state the
others left (R44); and, separately callable from the
predicate, the **patch-equivalence classification** (R42) — given the repository, the trunk
identity and the branch identity, it returns for every commit in `main..<branch>` one of `landed`,
`unlanded`, `whitespace-differs`, or the merge-in-range outcome (a returned value R36 falls
through on, not an error — R42 (b)), performing no write, so R43's
differential test drives it directly; the `<M>` ≥ 1 runtime refusal of R42 (f) lives inside this
step, since it is the step the criterion calls directly; and, separately callable from the
classification, the **pair confirmation** (R42 (e)) — given the repository and two single-parent
commits, it runs stages 1–3 on that pair with no patch-id candidate filter and returns the pair's
outcome (*confirmed*, *unconfirmed*, or *whitespace-only*) as a public type, performing no write.
It exists on the public surface because R42's stage-1 criterion needs a pair the classification
can never form — under R40 (j) a mode difference changes the patch-id, so such a pair is never a
candidate — and `P-TestableByDesign` puts the seam at the design's own boundary rather than in a
test-only constructor. It has **no production caller**: the classification runs the same three
stages through an internal pair step, and the public pair confirmation is the test-facing entry to
that step, adding two guards of its own — it refuses a commit that is not single-parent, and it
returns *unconfirmed* for an empty fingerprint (a diff that prints no lines), the same fail-closed
answer R42 (d) gives an empty commit. The CLI composes them in R28's and R37's order. A test
composes them with a mutation interposed (R39). The crate's error type carries one variant per R7 identifier,
and the CLI maps variants to exit codes by R6's table with no other mapping.

**Resolved-branch identity** (F13, R5) — a type carrying the canonical full ref name as the
reference enumeration reports it and the object id. It is constructible only by the resolution
step and has no public constructor from a string; every guard in R15–R19 and R36, every conditional
write in R27, R28 step (4) and R37, and every report line naming a branch in R34–R35 takes that
type. A function on this crate's public surface that takes a branch as `&str` or `String` is a
defect against F13, and the `compile_fail` doc-test in R5 is the mechanism that holds the line.

**Resolved-worktree identity** (R47) — a type carrying a registration's name, its recorded
worktree path and its HEAD state (a symbolic target, or a detached object id), constructible only
by the `--worktree` resolution step over `merge_core::worktree::registered_names`'s enumeration;
no public constructor from a path string. **Tip** — the landed conjunct (R36's three tiers) and
the content classification take a tip through one closed type that is constructible only from a
resolved-branch identity or a resolved-worktree identity with a detached HEAD, never from a raw
object id or string; a function on the public surface that takes a tip as `git2::Oid` or `&str`
is a defect against F13. **Content classification** (R45) — separately callable: given the
repository, the trunk identity, a tip and, where one exists, the worktree path, it returns both
populations with each entry's state (`committed`, `staged`, `worktree`, `untracked`) and class
(*identical*, *superseded*, *absent*, *deletion-not-on-main*), performing no write; R49 drives it
directly, and the `delete-worktree` destructive sequence (R37 steps (1) and (2)) is the same two
separately callable steps `delete-branch` uses, so R47's library-boundary criterion seeds a
failure in them the same way.

## 7. Verify contract

A downstream check establishes this spec was met by re-validating, from a clean build:

1. `cargo test -p puck --test merge_acceptance` passes with **zero** expected-fail tests remaining;
   every R-ID in §4 appears in at least one test's doc comment; every S-ID in §5 is bound.
2. `cargo test -p merge-core` passes and includes the three R39 race tests (R27, R28 step 4, R37),
   the R27 ancestry test, the R29 deletion-pass test, the R37 order and conditional-delete tests,
   the R41 raw-tree test, the R5 `compile_fail` doc-test, and R43's differential tests — four
   ordinary fixtures and four deliberate divergences — each guard test with its positive control
   and a recorded run in which the guard was seeded out and the test failed.
3. A unit test pins every error variant to its R6 exit code, with the population derived by an
   exhaustive match (R6, last criterion).
4. `puck merge land --help` and `puck merge delete-branch --help` list exactly the R2/R3 options.
5. The completion report records R40's fourteen probes (a)–(n) with their outcomes — (a)–(g) from
   activity 5034 and the `#3514` report, (h)–(m) from the `#3704` build, (n) from `#3520`'s
   measurement and the build that implements R37/R38 — and the reviewer's pass confirms the
   library-versus-tool assignment; the acceptance suite does not claim it.
6. `just ci` is green from the main checkout after landing, per `CLAUDE.md`'s ordering.
7. Nothing in the suite asserts on filename presence where content is the claim (R21's `diff
   --quiet` form), and no assertion was ported from implementation code.
8. Every criterion conditioned on a case-insensitive filesystem asserts its precondition and
   reports `inconclusive:` where it fails (R5). On Linux those tests are ignored and run by the CI
   job `case-insensitive (macos)` (R5, amended 2026-12-24); the suite's green carries no claim
   about a regime it did not run in.
9. `cargo test -p merge-core` includes R37's step-(1)-seeded and step-(2)-seeded tests (the
   step-(1) test shown to fail under a seeded reordering that removes the registration first), the
   no-worktree `branch-moved-during-run` test with its positive control, the step-(1) and
   no-worktree tests re-run on a patch-equivalence fixture, and R38's read-back test (a removal
   that returns success with the directory still present is reported as a step-(1) failure).
10. `cmd/puck/tests/merge_acceptance.rs` binds S-OPS-4, S-DEL-15, S-DEL-16 (the `cargo build`-produced
    `target/`, not a synthetic tree) and S-DEL-17, and asserts R44's five lines, in order, on every
    exit-4 `delete-branch` scenario.
11. `cargo test -p merge-core` includes R49's four differential fixtures with their isolation
    probe and `inconclusive:` guard, stage 1's set equality before stage 2's classes, the five
    recorded seeded reds (two of them dropped-entry seeds failing at stage 1), and R45's
    library-boundary criteria (the pre-base revert with its seeded control, the `chmod` mode case,
    the staged-and-worktree pair, the two merge bases, the unrelated history, the unopenable
    directory with its seeded control, the filter driver with its positive control).
12. `cmd/puck/tests/merge_acceptance.rs` binds S-DEL-18 … S-DEL-25 and S-DWT-1 … S-DWT-9 (S-DEL-26
    is an in-crate test, R48), asserts
    R44's four `delete-worktree` lines on S-DWT-9, and `puck merge delete-worktree --help` lists
    exactly R47's two options; `puck merge --help` lists exactly R1's three subcommands.
13. `libs/merge-core/error.rs` carries `MemoryUncarried` in the build that ships R45 (R48), and
    R48's store-ignored criterion is green there; R7's producer check covers `worktree-not-landed`,
    `worktree-has-branch`, `worktree-not-found`, `memory-uncarried` and
    `worktree-contains-worktree`; and no scenario or criterion produces the retired merge
    identifier as a first line.
14. `cmd/puck/tests/merge_acceptance.rs` binds S-DEL-29 … S-DEL-38 and S-DWT-10 … S-DWT-12; the
    three exit-3 population refusals (intent-to-add, unreadable, the index bits) each assert the
    `git status` precondition the row names and report `inconclusive:` where it does not hold.
15. `cmd/puck/tests/merge_acceptance.rs` binds S-TOPO-1 … S-TOPO-60, re-derived S-TOPO-4 and
    S-TOPO-9 included; R50's unit test over the normalisation is in `libs/merge-core/topology.rs`;
    no scenario or criterion produces `multiple-remotes` or `remote-origin-not-canonical` as a first
    line, and the error enum carries no variant mapping to either; it carries one for
    `remote-roles-invalid`, pinned to exit 1 in R6's exhaustive test. R52's criteria each run as a standing check under `just ci` over
    `plugin-public/skills/merge/SKILL.md` and `plugin-public/skills/merge/references/case-2-github.md`,
    and each is recorded failing on a seeded removal of its string, line or ordering before it is
    trusted green. Every topology acceptance run gives the tool's process `HOME` and
    `XDG_CONFIG_HOME` pointing at an empty temporary directory, except where a row sets a global
    fixture there. R50 reads every config level, so a developer's own global rewrite (a common
    `url."git@github.com:".insteadOf https://github.com/`) would otherwise turn every HTTPS GitHub
    fixture into `remote-url-unsupported`. The system level cannot be isolated this way: libgit2
    honours `GIT_CONFIG_NOSYSTEM` only for a repository opened from the environment
    (`libgit2/src/libgit2/repository.c`, `config_path_system`), and the tool does not open one that
    way. A rewrite in `/etc/gitconfig`, the one system file libgit2 reads outside Windows, therefore
    turns those fixtures red, which is loud. A rewrite in a system file that only git reads, such
    as Apple's `/Library/Developer/CommandLineTools/usr/share/git-core/gitconfig` (R50), leaves
    them green, because the tool does not see it. That green says what the tool classified, and
    nothing about what git on that machine contacts; R52's URL check is the layer for that.
    Superseded (amended 2026-10-31): "A system-level rewrite on the test machine therefore turns
    those fixtures red, which is loud, never a false green" — false for a system file git compiles
    in and libgit2 does not read (F20). Every topology fixture that R51 classifies, in any of its three
    shapes, has a commit on `main`, except S-TOPO-42, S-TOPO-48 and any other row that says
    otherwise, because R53 resolves `main` in all three. Every `puck merge` invocation in any test
    target removes R11's seven variables from the tool's environment, rather than setting them,
    except where a row sets one on purpose. The population is every file under `cmd/puck/tests/`
    that builds the `puck` binary and passes `merge` as its first argument. Read 2026-10-31 on
    the implementation branch (`memory_carry.rs` unchanged from `83caa6c`), that is four files: `cmd/puck/tests/merge.rs`, `cmd/puck/tests/merge_acceptance.rs`,
    `cmd/puck/tests/merge_content_tier.rs` and `cmd/puck/tests/memory_carry.rs` (its `puck()`
    helper, line 345 at `411d135`, which drives the delete verbs for the carry spec's scenarios). Each `puck()`
    helper there set `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM` on the tool's process, and under
    R11 that refuses every run. The isolation those tests rely on is `HOME` and `XDG_CONFIG_HOME`,
    which the helpers also set and keep: libgit2 reads them, and `puck merge` spawns no `git` (R10;
    every `Command::new("git")` in `libs/merge-core/` sits under `#[cfg(test)]`), so the two
    variables isolated nothing in the tool. `memory_carry.rs`'s `home_delete` (line 428 at `411d135`) runs
    `puck home delete`, which does not run R11's check, and is unaffected. A spawn site this
    population misses is self-announcing: it exits 1 `git-env-unsupported`, red, never green, so
    no reconciliation check is added (`P-Defer` DF1). The population also holds every recipe and
    script that spawns the binary with `merge`. Read 2026-11-03 at `411d135`: the test files are still
    those four (`git grep -n '"merge"' -- cmd/puck/tests` also hits `home.rs` and `status.rs`, each on
    plain `git merge`), and the one recipe is the `justfile`'s `verify-smoke`, landed after `83caa6c`.
    It exports `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM` for its git fixtures and runs
    `"$puck" merge land` under them, so under R11 that call refuses and `just ci` is red. The
    sanctioned edit removes both variables from that one call and leaves them on the fixtures.
    Superseded (amended 2026-10-31): the list
    "in `cmd/puck/tests/merge.rs`, `cmd/puck/tests/merge_acceptance.rs` and
    `cmd/puck/tests/merge_content_tier.rs`" — it named files rather than the population, and missed
    `memory_carry.rs`, where 48 tests went red under R11 (Forge's implementation run, relayed). Removing the two variables changes nothing the tool reads,
    because libgit2 ignores both for a repository not opened from the environment (R11). The
    plain-`git` fixture helpers keep setting them, since git honours them. On Apple's git their
    `GIT_CONFIG_SYSTEM=/dev/null` does not reach the compiled-in file (R50), so a fixture's git
    still reads it. Per Warden's round-3 reading (inherited), that can perturb only R50's
    `hasconfig:` control today, and that control then reports `inconclusive:`, never a pass.

## 8. Out of scope

Permanent cuts (no tripwire, because they are not deferrals):

- **CASE 2 landing** (push, PR, merge-method intersection, mirror assertion), in both the
  single-repository and the fork shape. Detected and refused by design (F3); building the tool's
  GitHub half was offered for the fork and not chosen (F16), so both shapes land by hand (R52). It
  becomes work when Peter opens it; the refusal message names every piece (R12).
- **Committing `.puck-merge.toml` in any repository, and choosing which repositories declare**
  (F17, R53). Each repository makes that commit in its own root (`puck-repo-is-the-boundary`). It
  is not a deferral: the tool reads whatever is on `main`. A repository that commits the
  declaration before its clones have the two role remotes (R54: `origin` the fork and `upstream`
  the canonical repository, by default) refuses every landing until they do, so the commit
  belongs after the wiring (`#4394`).
- **The server-side layer**: the branch-creation ruleset on the canonical repositories, the
  repository-protection setup, the fork remotes and push permissions, and a required check that a
  pull request carries one commit. This spec's tool is the local layer (§3).
- **Three-way merge / rebase inside the tool** (F4). See §9 for the parked watch.
- **Conventional-commit type validation.** Not ruled; the ruled guarantee is the task number (R24).
  A candidate ruling, listed in §1.4.
- **Mechanised `Co-Authored-By`** (F8).
- **The security-review trigger** (task `#3514`: half-computable, nothing fires it). Not a property
  of this tool.
- **Automatic rollback on a red verify** (R33 rationale).
- **Worktree creation.** The harness cuts worktrees (`P-Worktrees`); this tool never does.
- ~~**Patch-equivalence "landed" detection** (`git cherry`'s `-` outcome) in `delete-branch`.
  Cannot arise in CASE 1 (R36 rationale); returns with CASE 2.~~ **Struck in revision 3.** The
  cut rested on "cannot arise in CASE 1", which `#3704` measured false; the detection is in scope
  from revision 3 (F14, R36, R42). Kept struck rather than deleted so a reader who meets the cut in
  an older copy, a carrier or the skill's `<retired>` block knows it moved and why. What stays out:
  patch-equivalence in **CASE 2**, because the whole of CASE 2 is refused (F3) and its by-hand
  teardown in `SKILL.md` `<case-2>` step 6 is unchanged by this revision.
- **Rebasing or combining agent branches before a land, from a worktree-rooted session.** The
  same fence that motivated F14 blocks it; Peter has not asked for it (`#3704` body, *out of
  scope*). Not a deferral — no tripwire — a permanent cut until asked.
- **A `--force`, or any flag that widens or narrows what `delete-branch` removes** (R38). The gate
  is R36 and the removal is in full; a third setting would be a second predicate for one act.
- **Pruning stale registrations of worktrees other than `<branch>`'s.** `git worktree prune` is the
  operator's command for that; the tool touches one worktree, the one R36 found — or, under
  `delete-worktree`, the one R47 resolved, whose directory must exist.
- **The hook that runs teardown, its trigger, and when teardown fires** (`#4090` — Peter's ruling,
  a plugin hook with the primary-checkout session as fallback; `#3382` and `#4038` on lifetime,
  §1.4). The hook calls `delete-branch` or `delete-worktree` and leaves what they refuse; nothing
  here names an event. Not a deferral: the hook is its own task, and this spec is its input.
- **The session-start count or age signal** that notices the pile (`#4035`).
- **Reviewer agents committing their own review output and memory** (`#4087`). R45 classifies an
  uncommitted review file *absent* and R46 names it; whether it should have been committed is that
  task's.
- **The memory carry itself** (`#3614`). R48 runs it and cites its R29 and R21; it designs none of
  it.
- **Another repository's keep-rules** for the hook — never the lane worktree, never a locked tree
  or a live agent's (`#4090`). The tool refuses a locked tree (exit 3, §1.4) and nothing else of
  that list; the home-worktree question is §1.4's.
- **A `--force`, or any flag that widens or narrows what `delete-worktree` removes** — as for
  `delete-branch` above.
- **Any relation between an entry and `main` other than identity of mode and object id at the
  same path** (R45 (d)). A permanent cut, with its reason in §1.3: the only other relations are
  heuristics, and a heuristic hit proves nothing about identity.

## 9. Decisions of note

Each locked decision with its anchor is on its requirement. This section carries the ones that are
mine rather than ruled, so Peter can strike them, and the ones that are parked.

- **`--repo` required, no cwd default** (R4). Mine. Reason on the requirement; the safety comes from
  R4's primary check either way — the required flag buys an explicit target in every transcript.
- **`--as-is` as the second shape flag** (R20). Mine, closing G2 as the dispatch asked. The
  alternative that survived longest was keeping the subject heuristic and adding the flag only as an
  override; rejected because the heuristic's silent success case (N typed commits landed as N when
  one delivery was meant) is the irreversible one.
- **`not-honoured:` warnings** (R9b). Mine. Cheap, and it is the only signal that will tell an
  operator the planned local hook was bypassed once that hook exists.
- **Verify child output on stderr** (R33). Mine; the reason is R34's reservation of stdout.
- **Exit 4 as a distinct class** (R6). Mine; anchored on `V-Reversibility`.
- **PARKED, not deferred — the `base-moved` rate.** Activity 5028 ruling 2 says *"watch the rate in
  real use; if it fires constantly the next slice is `merge_commits` plus a validated worktree
  refresh."* Nothing counts the refusals, so under `P-Defer` DF1 this is **parked**: the cadence is
  session end, where the operator records each `base-moved` hit in the task's activity log. If a
  counter is wanted, the R7 identifier is what a log grep would key on.

Revision 2, 2026-09-07:

- **Resolution by enumeration, identity from the enumeration** (R5, F13). The *shape* — a raw
  operator string is not a thing a guard can compare against — is Puck's direction. The
  *instrument* is mine: select from the reference iterator by byte equality rather than
  point-lookup-then-check-the-name, because the second form depends on what the library reports as
  a reference's name, which is unprobed (R40 (g)), while the enumeration cannot fold — measured with
  plain `git` on this volume. The name-check form is kept on R5 as a rejected alternative with that
  reason.
- **`--branch MAIN` is `branch-not-found`, not `branch-is-trunk`** (R16). Mine. Glitch's four red
  tests expected `branch-is-trunk`; those four change expectation, and the reason is on R16.
- **`remote-unenumerable` as a new R7 identifier** (R11). Mine; widening `remote-url-unreadable`
  rejected on the requirement.
- **`post-merge` in R9(b)'s set.** Puck's direction named `reference-transaction` and the widened
  trigger; `post-merge` is mine, same class, one more executable-bit check.
- **R30 scoped to `land`** (R30). Mine, from a choice Puck handed over; two alternatives rejected on
  the requirement.
- **`` failed spawn `<cmd>` `` as the third `verify:` value** (R34). Mine — R33 named the outcome and
  R34's closed set had no value for it, which the emptied-`PATH` scenario made visible.
- **Three findings outside the dispatch list folded in, one clause each:** R19's unopenable
  worktree (5035 M2), R9(b)'s read-error fail-open (5035 M5), R32/R35's unquoted `<repo>` (5035
  LOW). Each is a spec-permitted defect the same review found; strike any of the three and its
  scenario row goes with it.
- **PARKED, not deferred — libgit2 advisories that reach no RUSTSEC entry** (§3, supply-chain row).
  Nothing here detects one; the cadence is the manual dependency update. A detector — an
  advisory-feed watch keyed on the vendored version string — is the alternative, unbuilt, and
  building it is a maintainer call because it is a standing mechanism outside this tool.
- **Genuinely tied, surfaced not resolved:** none found in either revision. Every trade-off in §4
  resolved on a canon citation or a ruling once both options were cited.

Revision 3, 2026-09-27:

- **Ancestry first, patch-equivalence only as the fallback** (R36). Mine, in the direction the
  dispatch presumed; the alternative (patch-equivalence as the only test) is rejected on the
  requirement. R37 is confirmed unchanged: its conditional delete is keyed on the captured object
  id, which the fallback supplies the same way.
- **A merge commit in range refuses, under its own identifier `branch-range-has-merge`** (R42 (b),
  R7). The refusal was Puck's recommendation; the distinct identifier is mine, on R11's precedent
  — a merge-in-range reported as `branch-not-landed: N of M` would read as N unlanded commits.
  Strike the identifier and the condition folds into `branch-not-landed` with the merge SHA named
  in the body.
- **Whitespace: strict, not git parity** (R42 (e)). Mine, on the fail-closed clause and
  `V-Security`'s no-discount floor, with the ceiling clause applied and met. The cost, stated: a
  branch whose only divergence from `main`'s copy is indentation is torn down by hand, and the
  message says which commit and why (`whitespace-differs`). Parity survives as R43's reference.
- **The confirmation stage names the class** (R42 (e)): a failure on the delta sequence or a
  binary blob id is `unlanded`; only a failure confined to text line content is
  `whitespace-differs`. Forge's recommendation after probe (i), Puck concurring; locked by me on
  `P-TrustworthySignal` — the draft's single class reported a binary edit as whitespace. The
  guard was fail-closed under both forms; what changed is whether the report tells the truth.
- **Stage 3 is a per-line origin sequence compared twice, never a concatenation** (R42 (e)).
  Puck's suggestion after Warden's H1/L1, locked by me on `P-CheckCoversTheClaim` — key the check
  on the attribute the claim is about, and the claim is "the same change", which includes where a
  line sits relative to a blank one — and on `P-TrustworthySignal` for the now-provable
  `whitespace-differs` label. Warden's stricter (b) rejected on the requirement. The cost is
  estimated on the requirement, not measured: blank-line and hunk-boundary shifts within the
  context window, refused in the safe direction.
- **Stage 2 compares both blob ids** (R42 (e)). Mine, on git parity for binary pairs (git hashes
  both oids) and on Warden's L4 delete fixture: a delete's identity is what was removed.
- **`<M>` ≥ 1 is a runtime exit-3 refusal, not a debug assertion** (R42 (f)). Warden's M1;
  anchored on `control-integrity` CI1 — an invariant the tool cannot establish is an inability to
  evaluate, and that is a deny, in every build profile.
- **"Content is on `main`" is stated as "a matching change is among `main`'s patches, up to
  location" wherever the spec claims it** (R30, §3, §9). Warden's M2, then M-A: the residuals are
  two facts, stated once in §3 and cited where used.
- **Binary and mode-only changes: confirmed unconditionally, probed for the differential test**
  (R42 (e), R40 (i)/(j)). Mine. Probe (i) measured that libgit2 conflates two binary edits where
  git does not, so (e)'s blob-id stage is load-bearing rather than belt-and-braces, and R43 now
  seeds it out. The dispatch asked for a probe with a stated fallback; the
  confirmation step makes the fallback the standing behaviour, so the probe now decides only what
  R43's git-side expectation is.
- **Empty commits never match** (R42 (d)). Mine; the alternative rejected on the requirement.
  R39's `--allow-empty` race fixtures are unaffected and the requirement says why.
- **Counterparty set: single-parent commits in `<branch>..main`, full, uncapped** (R42 (a)).
  Mine; the cap rejected on the requirement.
- **`git2::Diff::patchid`, no subprocess** (R42 (c)). Puck's direction, anchored on R10 and §1.3.
- **`branch-not-landed` reports `N of M` plus one classed line per commit** (R42 (f)). Mine; R7
  stays closed and R35 untouched. Mirrors R24's per-SHA naming.
- **`landed-by:` on stderr** (R36). Mine, on `V-Observability`; the stdout alternative rejected on
  the requirement.
- **⚠ OPEN FOR PETER — the backup ref on the patch-equivalence path** (R30, R35, R37). This
  was first locked as "named residual, no new mechanism", on the argument that what
  `refs/puck/deleted/<branch>` would preserve past the prune window is only the original SHAs of
  commits whose content R42 had proven is in `main`'s history. **Measured false on 2026-09-28**
  for one class (§3, residual 2: the same insertion into a repeated stanza confirms, and after
  `gc.pruneExpire` the branch's change exists nowhere). Peter ruled, via an option
  label, *"stop at the spec"* — so this is not re-locked on a new argument; it is open on the
  page, and **the build proceeds without the ref until he rules.** The two options:
  - **(a) Write the backup ref before a patch-equivalence delete.** `delete-branch`, on the
    patch-equivalence path only, writes `refs/puck/deleted/<branch>` → the captured tip
    immediately before R37's conditional delete (a conditional write, refusing if the name already
    holds a different value), and never reads it. R35's `recover:` then stays true past the prune
    window. Cost: a new ref namespace every later reader and `gc` must account for; it grows by
    one ref per such delete and nothing here prunes it (a pruning rule would be a second
    mechanism); one write added to R37's ordering, with its own failure branch to name; R30's
    recovery-trail text and this record's rejection history change.
  - **(b) Accept the residual as named and bounded.** Recoverable via `recover:` until `gc`; the
    class needs identical ≥3-line context on both sides of two insertion points **and** an
    identical independent edit on `main` at the other one (Warden's rarity argument — an
    inference about how often that co-occurs, not a rate anyone has measured). Cost: when it
    fires, it fires silently — the commit reads `landed`, `git cherry` agrees, and after the
    prune window the loss is permanent and unreported.
  - **Recommendation: (a).** The class produces no signal when it fires, and
    `P-GuaranteeByMechanism` says a silent-failure class structuralizes on first sighting because
    "has this happened often enough" is unanswerable for it by construction; the rarity argument
    is exactly that question. `V-Reversibility` asks for a named mitigation path — (b)'s path
    expires unannounced, (a)'s does not. `V-Simplicity` is the cost, and it is real: one more
    namespace. Where Peter judges the class rare enough to carry, (b) is legitimate with this
    entry as the record; it should then also be relabelled *parked* on a cadence, since nothing
    will detect the class firing.
- **Differential test as the positive control** (R43). Puck's direction; the per-commit (not
  per-count) comparison, the `inconclusive:` rule on `git cherry`'s rc and line count, and the
  three seeded runs are mine.
- **The `#3704` measurement is relayed and labelled so** (§1). Every requirement resting on it
  rests on a relayed finding; re-measuring from this root would cross the repository boundary.
- **Genuinely tied, surfaced not resolved:** none in revision 3. The whitespace call came closest
  and resolved on `P-SecurityLayered`'s ceiling clause once both sides were cited.

Revision 4, 2026-10-05 (authored 2026-09-08 as a revision 3 that never landed; folded on Peter's
ruling of 2026-10-05 rather than ruled superseded):

- **Worktree removal removes everything below `<wt>`, ignored content included, after R36's gate
  and never before it** (R38). Mine, from a choice the 2026-09-08 dispatch handed over with three
  shapes named. Canon decided it rather than a tie: `P-Worktrees` puts the guarantee on tracking
  and accepts that teardown removes ignored content, and `V-Reversibility` says to name an
  irreversible rather than block it. Refuse-up-front is kept on R38 as rejected with its reason;
  so is "match `git worktree remove`", which on measurement names the failure rather than the fix.
- **Directory before registration, each read back** (R37). Mine. A deliberate divergence from
  `git worktree remove`'s own order, measured 2026-09-08 and again 2026-10-05 to orphan on failure
  exactly as the library did; the one-sentence reason is on R37, and the property it buys — git's
  ordinary commands still name the directory — was measured both days.
- **`branch-moved-during-run` and `worktree-remove-failed` as new R7 identifiers** (R7, R37, R44).
  Mine; the two rejected shapes — exit 4 for an untouched ref, and an exit code chosen by a field's
  value — are on R7. `branch-moved-during-run` takes `trunk-moved-during-run`'s shape and name form
  on purpose (`V-Consistency`).
- **Exit 3 versus exit 4 keyed on what the tool read back, not on "before/after modification"**
  (R6). Mine — the smallest change to the table that yields a code the tool can always establish.
  Stated residual, on R37: a no-worktree step-(3) failure that itself left the ref changed is
  reported as `branch-moved-during-run` whichever hand changed it. The 2026-09-08 draft said
  "nothing is lost under either reading" unconditionally; revision 3's F14 made that false on the
  patch-equivalence path, where the tip is reachable from no ref once the branch is gone, so R37
  now states the cost per path — ancestry: nothing lost; patch-equivalence: the `tip:` line is the
  handle under R30's prune bound — rather than carrying the draft's sentence.
- **No `recover:` on the exit-1 outcome, on either R36 path** (R37, R44). Mine. Exit 1 is R6's
  "nothing changed" code; a recovery command for a change the tool did not make would be a signal
  that does not mean what it reports. The `tip:` line carries the handle without the claim; the
  alternative is on R37 as rejected.
- **`not completed` as the only word for an interrupted removal** (R44). Mine; "partially removed"
  claims an inventory the tool does not hold and "untouched" claims the opposite.
- **A removability pre-scan, rejected — not deferred, not parked** (R37). The case that would
  revive it announces itself: a step-(1) failure exits 4 `worktree-remove-failed`, which the merge
  skill's `<stop-and-ask>` hands back, so under `P-Defer` DF1 nothing here rests on anyone
  remembering.
- **The fold itself.** Every amendment in the 2026-09-08 draft is carried: none was already in
  revision 3 as landed, and none was contradicted by a later ruling. Three took numbers revision 3
  had since used and are renumbered (R42 → R44, probe (h) → (n), S-DEL-7…10 → S-DEL-14…17); one
  premise (above) is restated. The draft's superseded-text markers named revision 2; here they name
  revision 3, because the marker names the revision in which the losing text last stood, and that
  text stood unchanged through revision 3.
- **Genuinely tied, surfaced not resolved:** none in revision 4. One item is raised for a ruling
  rather than locked: whether `delete-branch` honours `git worktree lock` (§1.4), with the
  recommendation in the revision-4 report.

Revision 5, 2026-10-19:

- **Revision 5 is a revision of this spec, not a new one.** Mine; the alternative and its reason
  are in §1.3. The predicate it widens is R36's and the identifiers it adds are R7's.
- **The content unit is the tree entry at a path — mode and object id; *superseded* is the same
  entry at the same path in `<T>..main`** (R45). Mine, locked on `P-CheckCoversTheClaim` CC1(a)
  and (e) and the fail-closed clause; ranging over all of `main`, diff containment and
  mode-blind comparison are rejected on R45 and §1.3. Cost stated: a file reverted to a pre-base
  version refuses, and so does a `chmod`.
- **A dirty tree may be deleted when every uncommitted entry is on `main`** (R36, R45). Mine, in
  the direction `#3641` asked for, carried by `V-Security`'s bypass clause and the relayed
  83-of-152 count. Cost: R37's window now covers a write to a checked entry; the `working-tree:`
  line records that the tree was dirty when it went. Strike this and `worktree-dirty` returns as
  `delete-branch`'s refusal with the per-entry body.
- **Ignored content stays outside the predicate; `ignored-removed:` names it** (R45, R46). Mine,
  on `P-Worktrees` and R38; the lead's framing is rejected on §1.3. Strike the line and the
  removal is silent again, as revision 4 had it.
- **`branch-range-has-merge` is retired; a merge in range is a `commits:` note** (R7, R42). Mine,
  forced by F15: a red→green branch is an ordinary shape and the content tier can evaluate
  it. S-DEL-9 and S-DEL-11 are re-derived and say so.
- **`branch-not-landed` keeps its name and gains the per-entry body; `worktree-not-landed` is its
  sibling** (R7, R46). Mine; one identifier for both verbs is rejected on R7 with the one-sentence
  reason, and `worktree-dirty` as `delete-branch`'s refusal is rejected on R36.
- **`delete-worktree` as a third verb, detached only** (R1, R47). Mine; `--worktree` on
  `delete-branch`, resolution by registration name, and a worktree-keyed replacement verb are
  rejected on R47 and §1.3.
- **Agent memory: no special case when tracked or untracked; `#3614` R21 when ignored; the build
  order is a compile-time fact** (R48). Mine, on `V-Consistency`; both alternatives rejected on
  R48. The dependency is wired by the plan as a blocking dependency, and R48's last criterion is
  what fails if it is not.
- **`landed-by: content <F>` may read `0`** (R36). Mine: the committed population is derived, so
  the zero is a derived zero over a stated population (CC1(b)) and the criterion names the fixture
  (a branch whose commits net to no entry change).
- **The `commits:` block survives below the per-entry lines** (R46). Mine: R42's per-commit
  classes carry diagnostic value (`whitespace-differs` says why a file is *absent*), so they are
  demoted rather than dropped; dropping them is the alternative, rejected because the operator
  would then re-derive which commit to cherry-pick.
- **The pile counts are relayed and labelled so** (§1). Every requirement resting on them rests on
  a relayed finding; re-measuring from this root would cross the repository boundary.
- **⚠ OPEN FOR PETER — the backup ref** (R30, §9 revision 3) is unchanged by revision 5. The
  content tier adds a path on which the branch's commit objects are unreachable after the delete
  (as on the patch-equivalence path) while the content itself is reachable from `main`'s history,
  so on that path the ref would preserve commit messages and authorship only.
- **Raised, not locked** (§1.4): whether `delete-worktree` refuses a declared home worktree; the
  recommendation is in the revision-5 report.
- **Genuinely tied, surfaced not resolved:** none in revision 5. The ignored-content question came
  closest and resolved on `P-Worktrees`' explicit clause once both readings were cited — and was
  then **ruled the other way by Peter** in the round-2 review (below), which is the record this
  bullet now points at.

Revision 5, round 2 (Warden's review, Peter's two rulings; 2026-10-19). Every Warden finding
below was re-measured by the author in the scratchpad with plain `git` 2.54.0 or read in the
vendored libgit2 1.9.7 source before being applied; none was rejected.

- **The population table is closed and an unnamed shape is exit 3** (R45 (b)). Warden's finding 2,
  applied: the first draft listed shapes it knew and let the rest fall through, and a shape that
  falls through is an entry that is deleted unclassified. Intent-to-add, gitlinks, nested
  repositories, rename rows, unreadable entries and the two index bits are each named and refuse.
- **Unreadable entries refuse, by the tool's own walk** (R45 (b)). Finding 3, applied: neither
  instrument reports an unopenable directory, so the library's status is not the whole population;
  the tool walks `<wt>` and an entry it cannot open or `lstat` is exit 3.
- **Entries are hashed from on-disk bytes, no filter, no driver** (R45 (b), R40 (o)). Finding 5,
  applied: `blob_path` writes and filters; a clean driver is repository-configured command
  execution inside an unattended hook. Cost named on R45.
- **Only a committed `.gitignore` places an entry outside the population** (R45 (b), §1.3).
  **Peter's ruling** on finding 8; this revision's first lock (every ignore source, on
  `P-Worktrees`' clause) is on §1.3 as the rejected alternative with his reason. Cost: a
  `.claude/settings.local.json` the harness wrote in a worktree now refuses until it is on `main`
  or removed — named, not hidden.
- **RULED — agent memory hidden only by the global ignore file is `#3614` R21's** (R48). Peter,
  2026-10-19, activity 7727: *"`#3614`'s copy check covers memory (Recommended)"* — option (a)
  below as written, (b) rejected with its stated cost. Carried with Warden's caveat (round 3): (a)
  is sound only if R21 compares every file under the store byte for byte, which R21's open
  `MEMORY.md` contradiction leaves unverified; the dependency is named on R48 and in §1.4. The
  escalation as it was put: *The decision:* under the finding-8 ruling, is a memory file under `.claude/agent-memory/` that only
  the global excludes file ignores classified by R45 (and therefore `absent`, since the store is
  on `main` in none of the other repositories where memory is ignored), or is it `#3614` R21's
  regardless of ignore source? *Options:* **(a) R21's regardless of source** (as written, R48) —
  R21's byte-identical-primary-copy check is the "classified and named if absent" for a file whose
  home is the primary store, not `main`; cost: memory is the one ignored class whose outside-ness
  does not follow the committed-`.gitignore` rule, a divergence stated in one sentence. **(b)
  classify it under R45** — the ruling read literally; cost: every carried-out worktree in those
  other repositories refuses forever, since the carry writes to the primary store and never to
  `main` (`#3614` E1, option A), so the hook's fallback becomes a by-hand `--force` on every one.
  *Canon gap:* none — the two rulings (`#3614` E1 and finding 8) meet on this one path and neither
  names it. *Recommendation: (a).* *One sentence:* is a memory file hidden only by the global
  ignore file R21's to check (recommended), or R45's to refuse?
- **A reference population derived from git alone, set-equal before classes** (R49). Warden's
  blocker, applied: the first draft's reference ranged over the tool's own populations, so it
  re-checked the lookup and never the list (CC1(c)); two drop-an-entry seeds now fail stage 1.
- **Fixtures pin `HOME` and `XDG_CONFIG_HOME` and assert the probe** (R49). Finding 9, applied
  and measured: `GIT_CONFIG_GLOBAL=/dev/null` leaves `~/.config/git/ignore` in force for both git
  and libgit2.
- **A missing merge base falls to R45** (R42 (a)). Finding 6, applied; marker on R42.
- **`landed-by: content 0` has its criterion and row** (R36, S-DEL-29); **§3 states that only the
  tip's net tree is checked** and that `recover:` on this path is bounded by `gc`. Finding 7.
- **Worktree-state guards, both verbs** (R47, R36, R7): duplicate registrations and in-progress
  operations or per-worktree refs are exit 3; a rebase's `head-name` attributes the worktree to
  its branch (so `delete-branch` finds a mid-rebase tree it would otherwise have orphaned, and
  `delete-worktree` refuses it `worktree-has-branch`); an unborn or hand-deleted branch is the
  no-commit case with `tip: none`; a nested registration is the new exit-1 identifier
  `worktree-contains-worktree`. Findings 8 (latent) and 12, applied. Mine: exit 3 rather than new
  identifiers for the in-progress states — each is a state git's own command ends (`rebase
  --abort`, `merge --abort`, `bisect reset`), the message names that command, and R6's exit 3 is
  "the tool cannot determine the answer" because the tree's content is mid-operation.
- **The store-ignored criterion holds the R21 dependency; the grep is the pre-check** (R48).
  Finding 10, applied.
- **Per-worktree refs and the HEAD reflog named in §3** (finding 11); refs under `refs/worktree/`
  and `refs/bisect/` refuse as in-progress state rather than being lost silently. Mine, on
  `P-SecurityLayered` fail-closed; the HEAD reflog is the named residual.
- **Both verbs refuse a declared home — ruled, pending its anchor** (§1.4, R7). Peter's E1 ruling;
  the identifier `worktree-is-home` enters R7 with the amendment that follows `#4037`.
- **Warden's suppressed items** (under 80): a hook racing a live agent inside R37's window is the
  hook's (`#4090` keep-rule, §8); dirty submodule internals are exit 3 under the gitlink rule;
  `main` rewound by a `land` rollback after a content-tier delete is the existing R32 rollback
  residual and is not widened here; *superseded* entries are not reported on success
  (`V-Simplicity`, R46's rejected inventory); an untracked-symlink criterion was added to R45.

Revision 5, round 3 (Warden's round-2 review on the lead's `8609708`; Peter's ruling, activity
7727; 2026-10-19). Every finding re-measured by the author (git 2.54.0, scratchpad) before being
applied; none rejected.

- **A hidden directory is expanded into its files** (R45 (b); R49 stage 1; S-DEL-39). The
  fix-induced High: `git status --porcelain=v2 --untracked-files=all --ignored=matching` prints one
  `! notes/` row for a directory `info/exclude` hides (measured), so the first draft's population
  — and R49's reference, built from the same command — would have carried a directory "entry" with
  no mode or object id, and set equality stayed green. A directory is never an entry; the tool's
  walk expands it; R49 reads the files from `git ls-files -o -i --exclude-standard` (measured: one
  line per file). Mine: the committed-rule case keeps the collapsed row, since R38 removes it whole
  and R46 names it whole.
- **Attribution is tool code and fails toward checked** (R45 (b); R40 (p)). Warden's Medium: the
  library answers ignored-or-not only, so deciding the source means re-implementing gitignore
  precedence, and a bug there fails open. Locked: outside the population needs the library's yes
  **and** the tool's attribution; any uncertainty is untracked; two seeded controls on the
  attribution, one in each direction.
- **The pending home anchor is not harmless** (§1.4). Puck's constraint on `#4090` — the hook
  must not ship before the home refusal lands, or must carry the keep-rule — is pointed at from
  the ruling's record.
- **Isolation in a shared test binary** (R49). Low 1: a dedicated test binary, or
  `git2::opts::set_search_path` once at start-up; the probe assertion is what holds it either way.
- **The registration directory is an allow-list** (R47; S-DWT-13). Low 2: the first draft's
  deny-list missed `sequencer/` — measured: a two-commit cherry-pick stopped between picks leaves
  `sequencer/`, `AUTO_MERGE`, `CHERRY_PICK_HEAD` and `MERGE_MSG` — so the list now names what a
  registration may contain and everything else is exit 3 (`control-integrity` CI2). Mine: the
  allow-list's members, taken from what a quiescent linked worktree's registration holds; an entry
  this list wrongly omits refuses, the safe direction, and the fix is a spec revision.
- **The no-commit case reads `main`'s `.gitignore`** (R45 (b); R47; S-DWT-14). Low 3: with no
  tip there is no tracked `.gitignore`, so a built `target/` would have refused such a worktree
  forever; the trunk's committed rules are the repository's policy and supply it.
- **`ignored-removed:` reads the same command and mode as R45 (b)** (R46). Low 4.
- **Agent memory hidden only globally is R21's — RULED** (R48; §1.4; §9 above). Peter chose (a);
  Warden's caveat — sound only if R21 compares every store file byte for byte, unverified while
  R21's `MEMORY.md` contradiction is open — is named on R48 as `#3614`'s to close before the R45
  build.
- **Genuinely tied, surfaced not resolved:** none in round 3. No new escalation.

Revision 5, round 4 (Warden's round-3 review on the lead's `ea9b0be`; 2026-10-19). One High,
fix-induced from round 3's allow-list, measured by Warden with a read-only census and re-run by
the author (12 registrations here; the other repository's 161 relayed from the same script's output).

- **The allow-list is derived from real registrations** (R47, 2229–2256; criterion; S-DWT-13,
  S-DWT-15). Applied: `CLAUDE_BASE` allowed at exactly 40 hex digits, `MERGE_RR` at 0 bytes,
  `AUTO_MERGE` and `REBASE_HEAD` only with no in-progress marker beside them; a content-rule
  failure is exit 3 naming the file. Round 3's list, taken from plain-git fixtures, would have
  refused every harness-created worktree (173 of 173) while every fixture stayed green — the
  CC1(c) defect at the level of the list itself, and the friction `V-Security` names. Mine: the
  content rules — a `CLAUDE_BASE` that is not a commit id, or a `MERGE_RR` with content, is a
  state the census did not see and refuses, the safe direction.
- **R40 (q): the allow-list check run read-only over every registration here, expecting 0** —
  the check that would have caught it; recorded in the completion report with the enumeration
  count and the entry names (Warden's fix direction 5).
- **Residual, named on R47**: a harness release that writes a new registration file makes every
  tree refuse exit 3 naming it — loud, not silent; noticed on the per-release `puck upstream
  delta` triage `CLAUDE.md` names, with the hook's quiescent refusal count as the datum; fixed by
  one list entry in a spec revision.
- **R49 stage 1 excludes outside-the-population entries from the file-level set** and compares
  them at collapsed granularity (Warden's Low). Applied.
- **Genuinely tied, surfaced not resolved:** none in round 4. No new escalation.

**Revision 6 (2026-10-22, `#3614`).** These locks are mine, each anchored on its requirement.
- **The carry runs after landed.** Exit 1 keeps meaning nothing changed (R36, R48).
- **One identifier, `memory-harvest-failed`, at exit 3 or 4.** The split is keyed on whether
  anything was written (R7, R48).
- **That exit 4 carries `written:` lines rather than R44's**, since no destructive step ran (R44).
- **`memory:` lines go on stderr**, so stdout stays R35's machine-read lines (R48).

Revision 6 escalates nothing; the carry's own escalations are in the carry spec's §9.1.

Amended 2026-10-28 (`#3598`, `#3410`). Ruled: F16 — the scope, the fork shape, and landings by
hand; and, on 2026-10-28 (`#3598` activity 9056), the fork workflow confirmed and the
same-repository collapse that 5402 ruled struck (§1.3). Mine, for Peter to strike; each reason is
on its requirement:

- **Names fix the roles** (R51 (c)). Puck's derivation of the roles from `branch.main.remote` and
  `remote.pushDefault` is rejected; its offline half and its procedure-step half are kept.
  Superseded (amended 2026-10-31): "`origin` is truth, and `fork` is the push target" — the role
  names are now R54's, `upstream` the truth and `origin` the push target by default (F21).
- **The fork shape is exactly the two role remotes**, with the same repository name under
  different owners. Three or more remotes, other names, and a fork with an extra transport all
  refuse. Superseded (amended 2026-10-31): "exactly `origin` + `fork`" (F21).
- **Four identifiers in, one out** (R7): `remote-fork-unbuilt`, `remote-shape-unrecognised`,
  `remote-url-userinfo` and `remote-url-unsupported` are added; `multiple-remotes` is retired. The
  fork has its own refusal rather than a `shape:` line under `remote-case-unbuilt`.
- **Keyed `truth:` and `push:` lines** after the first stderr line (R12) are the values the skill
  reads.
- **URL grammar** (R50): any userinfo other than SSH's `git@` is refused, not redacted; any
  `pushurl`, a second `url` value, and any `insteadOf` or `pushInsteadOf` rewrite that applies are
  refused; `http://` is dropped; a non-UTF-8 URL is exit 1, not 3; `owner/repo` is normalised by
  ASCII lowercasing; URL keys are read at every config level, while R11's reconciliation stays
  local; no topology message prints a URL.
- **The fork procedure sits in `case-2-github.md`** as its own block, stating only what differs
  from CASE 2, with `<truth>` and `<fork>` taken from the refusal and no owner name in the text.
  Its preflight compares `<base>` with `refs/remotes/<canonical-remote>/<base>` explicitly rather than through
  the tracking ref (R52; the literal `origin/<base>` superseded 2026-10-31, F21).
- **R52 is a standing text check under `just ci`** (§7, item 15). That is the firing trigger for
  §11's new rows.

Built behaviour this amendment changes, for the implementation dispatch:

- The two role remotes (one repository name, two owners) refuse `remote-fork-unbuilt` where they
  refused `multiple-remotes`; every other set of two or more remotes refuses
  `remote-shape-unrecognised`. (Restated 2026-10-31 for F21's role names; the 2026-10-28 text
  said `origin` + `fork`.)

- `http://` remotes stop classifying as CASE 2.
- A userinfo URL refuses `remote-url-userinfo` rather than `unsupported-remote-host`, and its
  userinfo is no longer printed.
- A malformed or local-path URL refuses `remote-url-unsupported` rather than
  `unsupported-remote-host` naming the raw URL.
- A non-UTF-8 URL moves from exit 3 to exit 1.
- The trimming in `clean_owner_repo` changes.
- These tests change expectation: `libs/merge-core/topology.rs` (`multiple_remotes_is_refused`,
  `non_utf8_remote_name_still_counts_toward_multiple_remotes`); `cmd/puck/tests/merge_acceptance.rs`
  (S-TOPO-4 and S-TOPO-9, at the tests documented near lines 1626 and 1842 at `3f0ee0b`);
  `cmd/puck/tests/merge.rs` (the `multiple-remotes` sample near line 661); and
  `libs/merge-core/error.rs` (the `MultipleRemotes` sample and identifier list near lines 709 and
  884). R6's exhaustive-match pin needs a row for each new variant and no change to R6's text.
- `cmd/puck/merge.rs` changes. `check_topology` maps three outcomes, not two. The doc comment on
  `report_refused` says one line is "the whole of what an exit 1/2/3 outcome ever prints", and
  that stops being true for the two CASE 2 refusals. R12's `truth:` and `push:` lines are
  separate lines after the first one, never part of the first line's message.
- Cost to name: a machine whose global config carries a rewrite matching a GitHub URL now gets
  `remote-url-unsupported` where it got CASE 2.

Both questions this amendment first raised in §1.4 are closed by Peter's ruling of 2026-10-28
(activity 9056): the collapse is struck, and the fork workflow stands although no live clone has
a `fork` remote today (`#4394` carries the wiring). Nothing in this amendment is escalated for want
of an anchor.

F17 (Peter's direction of 2026-10-28, `#3598` activity 9058, paraphrased on F17) adds the following. Mine,
recorded for Peter's retrospective review; each reason is on its requirement:

- **The mechanism: a declaration committed in the repository, read from `main`'s tip** (R53). The
  repository declares the fork shape by committing `.puck-merge.toml` holding `landing = "fork"`,
  and, from the fifth amendment, `canonical` beside it (F18). The tool reads that tree entry from the commit `refs/heads/main` points at, and from nowhere
  else. A git config key and a rule keyed on the classified shape are rejected in §1.3. Canon
  decided it: `P-GuaranteeByMechanism` rules out the per-clone key, and the self-containment rule
  in `CLAUDE.md` rules out the owner key. Peter's 2026-10-19 ruling that only the committed
  `.gitignore` is repository policy gives the source.
- **Absent, unreadable, malformed** (R53): no entry means the repository does not declare. A
  missing `main` is `trunk-missing`. A read failure is exit 3 `operational-failure`. An entry
  that is not a regular file, or content outside R53's TOML grammar (one key at this part, two
  from the fifth amendment), is exit 1 `merge-declaration-invalid`. None of these is
  `remote-case-unbuilt`.
- **A declaring repository refuses CASE 1 as well as CASE 2** (R51, R53): both refuse
  `remote-fork-required`. Puck's reading in 9058 names CASE 2 only. Refusing CASE 1 is my
  extension, because a local landing puts a commit on the trunk that never went through a fork.
  Peter may strike it. That would add one clause to R53 and change S-TOPO-33.
- **Two identifiers** (R7): `remote-fork-required` and `merge-declaration-invalid`. The skill
  routes both to a STOP (R52).
- **Work branches never live on the canonical repository** (`<canonical-remote>`, R52): the fork
  block states it, no step creates, pushes or deletes a branch there, and the fenced code check
  admits only R52's three push forms, each to `<fork-remote>` with a full refspec, and no literal
  remote name. The reopen guidance names the closed pull request's branch on `<truth>` in the
  report and does not delete it. Deleting it is rejected on R52 because no measured landing ran
  that step. Superseded (amended 2026-10-31, F21): "**Work branches never live on `origin`** …
  the fenced code check bans `push -u origin` and `push --set-upstream origin` as well as
  `push origin`" — under F21 `origin` is the fork by default, where work branches live, and the
  ban on named forms is now a push allowlist, of three forms since F22.
  Superseded (amended 2026-10-31 an eighth time): "the fenced code check admits only R52's three
  push forms" — the three forms are now entries of one allowlist judged over every line of the
  block, fenced or prose (R52; Peter's ruling, brain activity 9795; Warden, round 7, R7-5).

Built behaviour this part changes, for the implementation dispatch:

- Topology resolves `main` and reads one tree entry in CASE 1 and CASE 2 (in CASE 2-fork as
  well, after the fifth amendment below). A repository with no
  `main` reports `trunk-missing` from the topology check: in CASE 2 where it reported
  `remote-case-unbuilt`, and in CASE 1 ahead of predicates that used to come first, such as
  `repo-not-primary`. A repository that has a `main` and no `.puck-merge.toml` is unchanged by R53
  step (3).
- Existing tests, read 2026-10-28 on a draft branch that never landed, and re-read 2026-10-31 at `83caa6c` (the count and the five sites below). Every `git init` site in
  `cmd/puck/tests/merge.rs` and `cmd/puck/tests/merge_acceptance.rs` (twelve, found by grepping
  for `"init"`) commits on the branch it creates. The five that create no `main` (`-b trunk`,
  `-b master`, `-b MAIN`) already expect `trunk-missing`, so no CLI test's expectation is changed
  by R53. That is a reading of the fixture constructors; no test was run. It holds for R53 alone:
  the fifth amendment's environment refusal changes the `puck()` helpers, below. In
  `libs/merge-core/topology.rs`, `init_repo` (lines 279–283) creates no commit. Its CASE 1 and
  CASE 2 unit tests stay valid only because §6 keeps the declaration read a separate step from
  classification. A unit test of R53 there needs a commit on `main`.
- `libs/merge-core/Cargo.toml` gains the workspace `toml` dependency (`toml 0.8.23` in
  `Cargo.lock`, already there through `cmd/puck`). The error enum gains two variants, and R6's
  exhaustive pin gains two rows.

Nothing here is escalated. Peter's words decide the direction; canon and the `.gitignore`
precedent decide the mechanism.

The fifth amendment of 2026-10-28 carries F18 (Peter, `#3598` activity 9086) and F19 (Puck's
dispositions in activity 9083 of Warden's spec-stage security read). The pins are theirs. The
locks below are mine, recorded for Peter's retrospective review; each reason is on its
requirement:

- **`remote-not-canonical`, a new identifier** (R7, R53 (7)). `merge-declaration-invalid`
  would misreport a valid file.
- **`canonical`'s grammar**: R50 (g)'s byte classes, nothing stripped, compared ASCII-lowercased
  (R53 (6), (7)).
- **The comparison is against the canonical-role remote, wherever a remote of that name exists**
  (R53 (7); `upstream` unless overridden, R54). That covers CASE 2 with a remote of that name as
  well as CASE 2-fork. A declaring repository with no remote of that name refuses
  `remote-fork-required`. Superseded (amended 2026-10-31, F21): "against `origin`, wherever a
  remote of that name exists … A declaring repository with no `origin` refuses
  `remote-fork-required`."
- **Step (7) before step (8)**: a canonical-role remote naming the wrong repository is reported
  before `remote-fork-required` (R53). Superseded (amended 2026-10-31, F21): "an `origin` naming
  the wrong repository".
- **The class order and the `failed: <class>` token** in `merge-declaration-invalid`'s message,
  `mode` included (R53 (4), (6)).
- **The mismatch line prints the canonical repository**, the one exception to "no byte of the
  blob" (R53). It is printed under R50's normalised-`owner/repo` alphabet, so R50's named
  residual applies: a token written as an owner or repository name would be printed.
- **`git-env-unsupported`, a new identifier at exit 1** (R7, R11). R6's exit-1 row widens to
  name the environment.
- **Presence with any value refuses**, the empty string included. The message names the
  variables, in the listed order, and never a value (R11).
- **The environment check sits inside R11, after `--repo` is opened** (R11, R13). So
  `not-a-repository` still comes first.
- **The rendering** escapes every byte outside 0x20–0x7E, and `\` itself (R11).
- **The last-space split** for R12's keyed lines (R12).
- **`remote get-url --push --all`** beside each `ls-remote --get-url`. This goes beyond the
  disposition, on a measurement: `ls-remote --get-url` does not show a `pushInsteadOf` or a
  `pushurl` (R52).
- **The URL check sits before `<case-2-procedure>`'s first contact** (`ls-remote --exit-code`),
  which comes before its step 1, rather than in step 1 as the disposition worded it (R52).
- **The report quotes the `declaration:` line** as well as `parent.full_name` (R52).
- **The skill routes `git-env-unsupported` and `remote-not-canonical` to a STOP.** Re-running
  under `env -u` is rejected (R52).
- **The `trunk-missing` route** checks the URL of the remote named on the `truth:` line, fetches
  from it, and runs only when `refs/remotes/<remote>/main` exists after the fetch. It is otherwise a
  hand-back (R52, §11). Superseded (amended 2026-10-31, F20): "runs only when `origin/main`
  exists after the fetch, and is otherwise a hand-back" — the route fetched before any check, and
  named `origin` where CASE 2's one remote may have another name.
- **S-TOPO-55 pins the `hasconfig:` blindness as a test** (R50). A libgit2 upgrade that starts
  honouring it turns the test red, and that is when the residual text needs revisiting.
- **The (d) message's level words** are `git2::ConfigLevel`'s variant names, lowercased. Where
  several entries match, the highest level is named, and `insteadOf` before `pushInsteadOf` (R50).
- **The fork block states the URL check for both its remotes itself**, rather than inheriting it
  from `<case-2-procedure>`. That procedure's check sits before its step 1, which the fork
  block's step (1) reuses (R52). Superseded (amended 2026-10-31, F21): "The fork block states
  `origin`'s URL check itself" — under F21 the check runs for `<canonical-remote>` and
  `<fork-remote>`, and `origin` is the fork by default.
- **`git-env-unsupported`'s message carries `unset for the whole procedure`**, so the first thing
  an agent reads does not invite a re-run of the one call (R11, R52).

Built behaviour this part changes, for the implementation dispatch:

- `puck merge` refuses `git-env-unsupported` when any of the seven variables is in its
  environment. The `puck()` helpers in `cmd/puck/tests/merge.rs` (lines 134–141),
  `cmd/puck/tests/merge_acceptance.rs` (lines 334–341) and `cmd/puck/tests/merge_content_tier.rs`
  (lines 227–233) set `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM` on the tool's process (read
  2026-10-28; re-read 2026-10-31 at `83caa6c`), and so does `cmd/puck/tests/memory_carry.rs`'s
  `puck()` helper (line 346, read 2026-10-31, unchanged from `83caa6c`; added to this list that day, §7 item
  15). So every CLI test in those files refuses until each helper removes the
  seven instead (§7 item 15). That is a sanctioned test edit. It changes nothing the tool reads.
  The plain-`git` fixture helpers in the same files are unchanged.
- Remote names render with R11's escaping. A valid UTF-8 non-ASCII name, printed as itself
  today, is printed as `\x` escapes, and the `from_utf8_lossy` rendering at
  `libs/merge-core/topology.rs` line 77 is replaced.
- Against this amendment's first draft (never landed), not against a binary, because R50–R53 are not built yet: R53 runs
  after a CASE 2-fork classification too, so a fork-shaped clone with no `main` reports
  `trunk-missing` where that text had it report `remote-fork-unbuilt`. Both CASE 2 refusals
  print four lines, not three. The declaration needs both keys, so the one-key file that text
  accepted refuses `merge-declaration-invalid` with `failed: keys`. Step (4) reads
  `filemode_raw`.
- The (d) refusal's message gains the key, the level and the remedy.
- The error enum gains two variants, `GitEnvUnsupported` and `RemoteOriginNotCanonical` (names
  the implementer's), and R6's exhaustive pin gains two rows.
- No crate is added.

Nothing in this part is escalated. F18 decides the key and F19 the folds. Each lock above is
anchored on its requirement.

The amendment of 2026-10-31 carries F20 (Puck's dispositions in activity 9119 of Warden's round-2
read). The folds are Puck's direction. The locks below are mine, recorded for Peter's
retrospective review; each reason is on its requirement:

- **The third command's STOP rule is R50 (b) and (d)**, a `pushurl` on the remote or a rewrite
  whose value prefixes its `url`, never "any output" (R52).
- **A STOP report names only the file and the key's last segment** of each line it stops on
  (R52).
- **`trunk-missing` prints `truth:` alone**, and only where R51 found a remote (R53 (1)).
- **The route takes `<remote>` from the `truth:` line** rather than naming `origin` (R52).
- **The fork block writes step (1)'s fetch out**, so that the ordering criterion has a line to
  order against, and an ordering criterion fails when a line it names is absent (R52).
- **No test pins the compiled-in system file.** Its path belongs to the machine's git build, and
  §3 names it as a residual (R50, §7 item 15).

Built behaviour this part changes, for the implementation dispatch:

- `trunk-missing` raised from R53 (1) in CASE 2 or CASE 2-fork prints a second stderr line,
  `truth: <name> <owner/repo>`. Today's `MergeError::TrunkMissing { repo }`
  (`libs/merge-core/error.rs`, line 62) carries no remote, so the variant, or what the topology
  check returns with it, gains R51's truth remote where one exists (the shape is the
  implementer's). R14's own resolution, reached with no remote, keeps the one line.
- No CLI test's expectation changes. The five fixtures that create no `main`
  (`cmd/puck/tests/merge.rs` line 1351; `cmd/puck/tests/merge_acceptance.rs` lines 2003, 2022,
  2042, 2072, found by grepping the three merge test files for `"-b", "trunk"`, `"master"` and
  `"MAIN"`) add no remote and assert only the first line or its prefix (read 2026-10-31 at
  `83caa6c`; no test was run).
- The skill text changes are §11's rows; nothing in the tool reads them.

Nothing in this part is escalated.

The second amendment of 2026-10-31 carries F21 (Peter, `#3598` activities 9599, 9601 and 9604).
The direction and the per-clone scope are Peter's. The locks below are mine, recorded for Peter's
retrospective review; each reason is on its requirement:

- **The override lives in the clone's `.git/config`**, as `puck-roles.fork` and
  `puck-roles.canonical`, read at libgit2's local level only (R54). Rejected: committed keys in
  `.puck-merge.toml`, an untracked file, and the global level.
- **Every bad override refuses `remote-roles-invalid`**, a new identifier, with six classes in a
  fixed order: `level`, `keys`, `values`, `name`, `roles`, `missing` (R54, R7).
- **The name class begins with an alphanumeric**, so a role name is never read as a git option
  in R52's commands (R54).
- **R54 runs after R50 and before R51**, so URL refusals still come first and classification has
  the names (R11, R54).
- **`remote-origin-not-canonical` is renamed `remote-not-canonical`** and compares the
  canonical-role remote (R7, R53 (7)). It never reached `main`.
- **R51 (b) is unchanged**: a single remote is CASE 2 whatever its name, so "origin only" is CASE
  2 and "origin plus upstream" is CASE 2-fork, and an override is checked against a single remote
  only when it is set (R54 (f)).
- **The fork block writes no remote name literally** and takes both from the refusal's lines,
  with a criterion that no fenced line names `origin`, `upstream` or `fork` (R52).
- **The swap argument**: in a declaring repository, R53 (7) and R51 (c) together keep the push
  target off the canonical repository whatever the override says; without a declaration, R52's
  identity check is the layer (R53, §3).

Built behaviour this part changes, for the implementation dispatch (against the branch's
implementation of the 2026-10-28 text, which is not on `main`):

- The fork shape is classified under R54's names, `origin` the fork and `upstream` the canonical
  repository by default. A clone with `origin` canonical and `fork` the fork now refuses
  `remote-shape-unrecognised` unless it sets the override.
- The `remote-origin-not-canonical` variant becomes `remote-not-canonical`, keyed on the
  canonical-role remote; a declaring repository with one `origin` naming another repository now
  refuses `remote-fork-required`, and one with one `upstream` naming another repository refuses
  `remote-not-canonical` (S-TOPO-32, S-TOPO-46).
- A new step reads `puck-roles` and a new error variant, `remote-roles-invalid`, joins R6's
  exhaustive pin.
- The skill's fork block and §11's rows use `<canonical-remote>` and `<fork-remote>`.

Nothing in this part is escalated. One reading is carried as the dispatcher's inference, not a
ruling: that "repo names should be config" (9601) means the remote role names. The canonical
`owner/repo` was already configuration (`canonical`, F18), and 9604 speaks of changing the names
"for me in a repo", which fits the remote names and not a committed repository name.

The third amendment of 2026-10-31 carries F22 (Peter, `#4478` item (1) and `#4429` activity
9274), and the fourth folds the round-4 reviews (Warden F1–F5 and two Lows; Cerberus's two
Highs, four Mediums and two Lows). The locks below are mine, recorded for Peter's retrospective
review; each reason is on its requirement:

- **Exactly one force form**: `--force-with-lease=refs/heads/<branch>:<lease-sha>` to
  `<fork-remote>`, inside a `<fold-a-fix>` region (R52).
- **The fold re-runs step (1)'s URL check and step (2)'s identity check** in its own region,
  with remote names from a `remote-fork-unbuilt` refusal printed in that session (R52; Warden F1).
  Superseded (amended 2026-10-31 a sixth time): "obtained where needed by a `delete-branch` run
  that cannot delete here" — the region now STOPs and hands back where it holds none (R52; the
  sixth amendment below).
- **The lease is read with `ls-remote` and must be an ancestor of the branch's pre-fold tip**,
  so a commit someone else pushed stops the fold rather than being removed (R52; Warden F3).
- **Every push writes a full refspec, and every ref the block names is written in full**, so a
  `remote.<r>.push` entry or a remote named like a ref namespace changes nothing (R52; Warden F2,
  F5). No `remote\..*\.push` layer is added to the third command: the full refspec already
  neutralises it.
- **`remote-fork-unbuilt`'s first line marks each role `default` or `override`**, and R52's
  report quotes that line (R12, R52; Warden F4).
- **A rebase to catch the branch up with `main` is not a fold and gets no force-push.** `#4429`
  activity 9274 permits it, but step (6)'s `gh pr merge --rebase --match-head-commit` already
  rebases at merge time, and no measured landing needed a catch-up push. A pull request GitHub
  cannot rebase fails at step (6), which is a STOP, so the need announces itself (`P-Defer` DF1;
  Cerberus, round 4, Domain Question 1).
- **Approval is reported, never computed** (R52; `#4478`). Warden's round-4 Domain Question,
  checking it with `gh pr view --json reviewDecision`, is left as ruled.

The fifth amendment of 2026-10-31 folds the round-5 reads (Warden R5-1 and four Lows; Cerberus
M1–M5 and L1–L3). These locks are mine, recorded for Peter's retrospective review; each reason is
on its requirement:

- **Both pushes in the fold region come after its re-checks**: an approved fix is pushed inside
  the region, with step (4)'s form, after the URL check, the identity check and the
  `main`/`<base>` STOP (R52; Warden R5-1).
  Superseded (amended 2026-11-03): the approved fix's push — the region holds one push (F23).
- **The region checks before it changes anything**: the fixup and autosquash move after the
  ancestor check, so a STOP leaves the local branch as it was. The cost, a check-to-push window
  longer by the rebase, is named on R52 and in §3's residual (4) (R52; Warden's round-5 pointer
  and Low).
  Superseded (amended 2026-10-31 a seventh time): "The cost, a check-to-push window longer by the
  rebase, is named on R52 and in §3's residual (4)" — the window is closed by a re-read before
  each push instead, whose STOP is the one that comes after the branch changes (R52; Warden,
  round 6, R6-2).
  Superseded (amended 2026-10-31 an eighth time): "so a STOP leaves the local branch as it was"
  — four STOPs follow the first change to the branch: the re-read before (g)'s push (the seventh
  amendment), and the status read, a red gate and a push rejected on its lease (the eighth) (R52;
  Cerberus, round 7, L1).
- **After the ancestor check STOPs, the fork's commit is integrated and the fold restarts**,
  rather than the fix being pushed as its own commit (R52; Warden's round-5 Domain Question,
  answered from `#4478` item (1)). `reset --hard <old-tip>` is the way back from a fold abandoned
  after the rebase.
  Superseded (amended 2026-10-31 an eighth time): "`reset --hard <old-tip>` is the way back from a
  fold abandoned after the rebase" — the way back runs in `<wt>`, aborts a rebase in progress, and
  checks HEAD and `<wt>`'s tracked state before it resets (R52; the seventh and eighth amendments;
  Cerberus, round 7, L1).
- **The lease is taken from the one `ls-remote` line whose ref is byte-equal to
  `refs/heads/<branch>`** (R52; Warden's round-5 Low, M-D).
- **The fold region is a fourth place the URL check's STOP rule is pinned**, and its reads of
  each remote's `url` are pinned with it (R52; Warden's round-5 Low, Cerberus M1).
- **A one-remote clone's `roles` refusal has a criterion and a scenario clause** (R54 (e),
  S-TOPO-59; Cerberus M3).

Built behaviour this part changes, for the implementation dispatch: none in the tool beyond F21's
part above. `remote-fork-unbuilt`'s first line gains the role and `default`/`override` words
(R12). The skill text changes are §11's rows. The fifth amendment's R54 criterion pins what R54
(e) already states, so it adds a test and changes no built behaviour.

Nothing in this part is escalated. One question was open for Peter after the fifth amendment:
whether the fold region, holding no `remote-fork-unbuilt` refusal from its session, should STOP
and hand back rather than run `puck merge delete-branch` to obtain one. Its safety rested on
R13 and R36 refusing, and a success there is a deletion (Cerberus, round 5, Domain Question 2).

**Resolved by the sixth amendment of 2026-10-31.** Peter's ruling (brain activity 9705, relayed
by the dispatcher of this amendment, not read here from the activity): when the fold region
holds no merge-tool refusal from the session, the fold region STOPs and hands back, and it
never runs `puck merge delete-branch`, or any destructive verb, as a probe. Anchor:
`P-LeastAuthority`, since the step needs no delete authority and the probe was safe only because
R13 and R36 refuse. The lock, mine to record and his to review:

- **The region's no-refusal case is a STOP with a hand-back, never a probe** (R52). The criteria
  require the hand-back wording on the first line holding `remote-fork-unbuilt` and `STOP`, put
  that line ahead of the URL check, and fail any `puck merge` invocation, `delete-branch` or
  `delete-worktree` anywhere in the region (R52).
  Superseded (amended 2026-10-31 an eighth time): "fail any `puck merge` invocation" — the
  criterion matches a mention as well as an invocation and is titled for that (R52; the seventh
  amendment; Cerberus, round 6, L-D, and round 7, L1).
- **The probe is a rejected reading with its reason**, in R52's Anchors clause and on the order
  criterion (R52).
- **Not decided here:** §1.3's revival case for a read-only report verb ("a caller that needs the
  report where a delete must not be attempted") describes the fold region's need. The ruling
  answers that need with a hand-back instead, so the case is not treated as fired, and the
  rejection of the verb stands as locked. If the hand-back proves costly in use, that case is the
  place to reopen it.

Built behaviour this amendment changes: none. The skill text changes are §11's row.

The seventh amendment of 2026-10-31 folds the round-6 reads (Warden R6-1 and R6-2; Cerberus M-A
and L-A–L-D). These locks are mine, recorded for Peter's retrospective review; each reason is on
its requirement:

- **The fold region changes the local branch only in `<wt>`**, the worktree holding `<branch>`,
  never with `-C <repo>`, and (a) STOPs unless `<wt>`'s HEAD is `refs/heads/<branch>` (R52;
  Warden R6-1, Cerberus M-A). Warden R6-1 and Cerberus M-A are one root and get this one fix.
- **The way back aborts a rebase in progress, checks HEAD again, and only then resets**
  `<branch>` to `<old-tip>` (R52; Cerberus M-A).
- **The fork remote's two resolutions are read again immediately before each push** in the
  region, so the window between check and push no longer spans the rebase. Naming the window as
  a residual instead is a rejected alternative on R52 (R52, §3 residual (4); Warden R6-2).
- **The no-`puck merge` criterion is titled for what it tests, mentions**, and the region does
  not state its own prohibition; the pattern and the ban are unchanged (R52; Cerberus L-D).
- Cerberus L-A, L-B and L-C: a seed for each literal arm, (b) worded `hand back`, and
  `gh api repos/<truth>` ordered before the region's first push (R52).

Two locks recorded by the fifth and sixth amendments are not re-decided here and stay for
Peter's review as recorded: the ban on every `puck merge` verb in the region, wider than his
ruling's destructive verbs, and the re-entry after (e), integrating the fork's commit and then
restarting from (a).
Superseded (amended 2026-10-31 an eighth time): "stay for Peter's review as recorded" — Peter
accepted both on 2026-10-31 (brain activity 9770, below).

Built behaviour this amendment changes: none. The skill text changes are §11's row.

The eighth amendment of 2026-10-31 folds the round-7 reads (Cerberus M1–M3, L1 and L2; Warden
R7-1 to R7-5) and Peter's two rulings on Warden's two Domain Questions. Brain activity 9795,
Puck's record of the rulings, read here from the activity and not Peter's own words: *"Peter
2026-10-31 on round-7 (Fable final) Warden DQs: (1) the pre-push URL re-read applies to every
remote contact in the fork procedure (steps 4, 7, 8, the lease read), not only the fold region;
(2) the region's command criteria become one allowlist by command head over every line, fenced or
prose, replacing the deny-list and fenced-only push rules."* The record says "the region's"; the
dispatch of this amendment carries ruling (2) to every line of the block, because the fenced-only
rules it replaces cover the whole block. That reading is the dispatcher's and is recorded as such.
Brain activity 9770, Puck's record, read here: *"accepted both DaVinci author locks — no puck merge
verb in the fold region; integrate a reviewer's fork commit then restart from (a)."* That closes
the review the two locks above were left for.

The locks below are mine, recorded for Peter's retrospective review; each reason is on R52:

- **Every contact with a remote is re-read, step (1)'s fetch and (e)'s fetch included**, with the
  contact's own `-C`, as the two lines immediately above the contact in one fenced code block
  (R52; ruling (1); Warden R7-2, R7-3). The ruling lists steps (4), (7) and (8) and the lease read.
  The two fetches it does not list are read too, under its "every remote contact".
  Superseded (amended 2026-11-03): "as the two lines immediately above the contact in one fenced
  code block" — they now end the block before the contact's (Warden, round 8, M8-2).
- **The allowlist lists whole commands under each head**, not a head with open arguments, and
  marks each command for the fold region, outside it, or both (R52; ruling (2); Warden R7-1,
  R7-5). `git` and `gh` are matched in any case, so the block's prose does not use them as words.
  Whether this is what "by command head" meant is open for Peter (2026-11-03, below).
- **(e)'s integration is `git -C <wt> fetch <fork-remote> refs/heads/<branch>`, then
  `git -C <wt> merge --ff-only <lease-sha>`** (R52; Warden R7-1).
- **The fixup target is named `<delivery-sha>`, not `<sha>`**, because step (6) binds `<sha>` to
  the pushed head. The rebase is onto `<delivery-sha>^`, and `<delivery-sha>` must be an ancestor
  of `<old-tip>` (R52; Cerberus M2). Cerberus's separate pin, that no `--autosquash` line names
  `<base>`, is carried by the allowlist, which permits one autosquash command; a prose line may
  still name `<base>` beside `--autosquash` to say it is never the upstream.
- **The status reads pass `--untracked-files=no`** (R52; Warden R7-4).
- **The gate runs from `<wt>` after the fix's commit and after the rebase, before the re-read**
  (R52; Warden R7-3).
  Superseded (amended 2026-11-03): "after the fix's commit" — (c) is retired (F23).
- **A push rejected on its lease is a STOP that runs the way back** (R52; Cerberus M3).
- **Step (7)'s session takes the `truth:` line from the refusal the operator or lead hands it, and
  STOPs and hands back holding none** (R52), because the re-read before its fetch compares against
  that line.

Built behaviour this amendment changes: none. The skill text changes are §11's row.

The amendment of 2026-11-03 carries F23 and folds the round-8 reads (Cerberus M-A, M-B, L-A, L-B and
its usability condition; Warden M8-1, M8-2, L8-1 to L8-3 and its four notes for Cerberus). These
locks are mine, recorded for Peter's retrospective review; each reason is on R52:

- **Every fix is folded, on one path.** (c) is retired and its letter kept, so no citation moves.
- **Two count reads** make a second commit a STOP: before step (4), and after (f)'s rebase.
- **(f) opens with `reset --soft <delivery-sha>`**, so an integrated reviewer's commit (activity
  9770) folds too. It is a command the rulings did not name.
- **The re-read and the contact are two fenced blocks with one fixed sentence between them.** This
  changes the layout round 7 pinned. Warden put it as a Domain Question with two options, and Peter
  has not answered it. The other option, one block with the batching as a signed residual, stays his
  to choose.
- **The teardown's order is pinned**, and `cherry`'s `+` and non-zero exit are STOPs.
- **The approval answer stays in the report** and decides nothing (`#4526` item (6) needs it).

Built behaviour this part changes: none in `libs/merge-core/`. The `justfile`'s `verify-smoke` gains
one edit (§7 item 15), and the skill text changes are §11's rows.

**Open for Peter, not ruled here.** Parked, not deferred (`P-Defer` DF1): nothing fires these. The
cadence is this spec's implementation dispatch, which reads `#4526` first (`#3598` activities 10080
and 10268).

1. **"Whole command per entry."** Ruling 9795 reads "one allowlist by command head over every line".
   The criteria list each permitted command whole; §9's eighth-amendment lock chose that and Cerberus
   round 8 asked that he confirm it. Options: (A) whole commands, as written. The block can only run
   what was enumerated, and a rewording of a command needs a spec edit. (B) Any verb under an allowed
   head, arguments open (`git -C <wt> <verb>`, `git -C <repo> <verb>`, `gh <sub>`). (C) A verb list
   under each head, arguments open, Warden's round-7 sketch (`git -C <wt> <verb>`,
   `git -C <repo> {rev-parse, ls-remote, remote, config, push, merge-base, worktree}`, `gh {api, pr}`),
   which step (7) would widen by `merge` and `checkout`. Fewer entries under both, and `gh api -X DELETE`
   passes both, with only the `--force` ban left on arguments. Recommended: A, because a head with
   open arguments is a deny-list on its arguments (`control-integrity` CI2). Building does not wait on
   it: a block written as whole commands satisfies all three, and only the allowlist test in
   `cmd/puck/tests/merge_skill_text.rs` differs.
2. **How a pushed commit takes a fix** (`#4526`, activity 10082): force-push a rebased version, or
   squash at GitHub. Rebase-only stands until he decides, so R52 carries the force-push. If he picks
   squash-merge, step (6) takes `--squash` and (d), (e), (g) and the way back go. R50, R51, R53 and R54 do not change.
3. **A fresh review after a fold into an approved commit** (`#4526` item (6); Puck recommended one).
   R52 carries the approval answer in the report and nothing more.
4. **`--as-is`** (`#4526` item (5)). R2 and R20 still carry it, and `verify-smoke` passes it. A removal
   there is a separate amendment.

## 10. Exit-gate pass (author's, revision 5, 2026-10-19)

Revision 6 does not rerun this section. It adds rows S-DEL-40 and S-DEL-41, which makes 124
scenario rows. Its gate pass, run over this file as well, is in
`docs/specs/2026-09-17-agent-memory-carry.md` §10.

Three predicates over the finished artifact, run as a script over the file (scratchpad `gate.py`,
~150 lines, re-derived for this revision rather than carried forward), first against `main`'s
revision-4 copy as the control and then with five seeded violations against this revision.
**Control:** the script reproduced revision 4's own counts — 44 requirements, 85 rows, 13 + 2 + 4
markers — and reported two things revision 4's pass had not. R7's table on `main` carries **35**
identifiers, not the 33 revision 4 counted, because the `#4057` build findings added
`worktree-lock-unreadable` and `worktree-registration-unlisted` to R7 and §1.4 after revision 4
landed, with no producing row or criterion. And the control's `branch-range-has-merge` producers
and S-DEL-2's `worktree-dirty` on a delete verb are legitimately present there, which is the
positive control for the two retirement checks this revision adds. **Seeds**, each of which turned
the script red before the live run was trusted: the `Anchors` clause renamed on R45; a misspelled
entry added to R7's table; R47's criterion block stripped; R1's new marker wrapped across a line
break; every producer of `worktree-not-found` renamed with R7's table intact; and, after the
round-2 edits, every producer of `worktree-contains-worktree` renamed — all six re-run on the
round-2 file. ⚠ The first cut of
the fifth seed did not fire: a `sed` over `exit 2` followed by the identifier missed a producer
wrapped across two lines, so the gate stayed green on a seed that had not removed what it claimed
to; the seed was re-cut over every backticked occurrence outside R7's table and then fired.
Recorded because a seed that leaves its target in place is indistinguishable from a gate that
cannot see it. Range, derived: `^- \*\*R[0-9]+\.\*\*` → **49 requirements, ids contiguous 1–49 as
a set** (revision 5 adds R45–R49 in §4.13; the file's order is by section, as before); `^| S-` →
**122 scenario rows**, no duplicate id — 85 from revision 4 plus S-DEL-18 … S-DEL-39 and
S-DWT-1 … S-DWT-15 (S-DEL-29 … S-DEL-38 and S-DWT-10 … S-DWT-12 from the round-2 review;
S-DEL-39, S-DWT-13 and S-DWT-14 from round 3; S-DWT-15 from round 4 — after each round the gate
and all six seeds were re-run on the finished file); every
R cited by a row exists; every one of the **39** entries in R7's table (35 on `main`, plus
`worktree-not-landed`, `worktree-has-branch`, `worktree-not-found`, `memory-uncarried` and
`worktree-contains-worktree`, minus the retired merge identifier) is produced by at least one
`- [ ]` block or `| S-` row, producers counted on the whole indented block and never on prose —
the two the build findings had left unproduced now have S-DEL-27 and S-DEL-28; the retired merge
identifier appears in no criterion or row; no row produces `worktree-dirty` from a delete verb;
the identifier-shaped tokens in criteria and rows outside the table are `delete-branch`,
`delete-worktree`, `merge-method`, `scratch-notes`, `intent-to-add`, `assume-unchanged` and
`skip-worktree`, none an identifier (the last three are message words R45 (b) requires); every
probe-letter reference in R40 is within (a)–(q); the superseded-text markers are each on one
greppable line — thirteen naming revision 1, two naming revision 2, four naming revision 3 (all
unchanged) and **nine naming revision 4** (R1, R7, R36 twice, R38, R42 four times — the fourth,
R42 (a)'s no-merge-base refusal, from the round-2 review), the nine this revision adds, each
carrying why the earlier text lost; the four hedge phrases (`TBD`, `options include`,
`we could consider`, `evaluate later`) each match exactly once, in this sentence; zero `\bG-\d`
citations; all twenty `P-`/`V-` identifiers in the file resolve to a file under
`plugin-public/canon/principles/` or `values/` (`V-MigrationCost` is the one revision 5 adds).

- **Every requirement binary-observable.** 49 of 49 carry at least one criterion naming a
  command, an exit code, a stderr line, or a git-readable state (the script walks each `- **R`
  block for a `- [ ]` line: none missing). Each revision-5 criterion names its fixture, the exit
  code, the stderr lines and the git state read afterwards; every criterion conditioned on an
  instrument's behaviour — `git cherry` printing `+`, `core.filemode`, two merge bases — asserts
  the precondition and reports `inconclusive:` rather than passing or skipping, as R5 and R42 do.
  R45's library-boundary criteria are callable through §6's separately callable classification
  and need no test-only seam; R49 is the differential test with its population derived from git
  alone, its positive control and five seeded reds; R48's dependency on `#3614` R21 is held by the
  store-ignored behaviour criterion, with the grep as the pre-check. The two revision-5 items the
  suite cannot re-run — R40 (o) and (p) — are probes recorded in the completion report and
  confirmed by the reviewer's pass, as (a)–(n) are; the three (p) shapes the author measured
  (unreadable directory, `assume-unchanged`, the XDG ignore file) are recorded on R40 and R49 with
  the commands. R46's `ignored-removed:` and
  `working-tree:` lines each have a producing criterion and row (S-DEL-18, S-DEL-23).
- **Every lock anchored.** 49 of 49 carry exactly one *Anchors* occurrence (counted as
  occurrences, none on a criterion). Every canon item revision 5 cites was opened this pass by
  path under `plugin-public/canon/` at `25eb6a7287a220b9e70ca9439d935096ee6a74f6`: `P-Worktrees`,
  `P-SecurityLayered`, `P-CheckCoversTheClaim`, `P-TrustworthySignal`, `P-Defer`,
  `P-LeastAuthority`, `P-GuaranteeByMechanism`, `P-PreserveDecisionSpace`, `P-AgentPrimarySource`,
  `P-TestableByDesign`, `V-Security`, `V-Simplicity`, `V-Observability`, `V-Reversibility`,
  `V-Consistency`, `V-MigrationCost`. The clauses quoted from `P-Worktrees`, `V-Security`,
  `V-Consistency` and `V-Observability` are copied from their statement blocks, not recalled;
  `control-integrity` CI1–CI3 were checked against the skill's own table. The two measurements
  the revision rests on are relayed and labelled so where they are used (§1, F15, R36, R38, R45,
  R48). The code-state claims — `cleanup.rs`'s predicate shape, `error.rs`'s variant set,
  `worktree.rs`'s `registered_names`, the `Classification` enum — were read from the tree at that
  SHA.
- **Every deferral tripwired, or relabelled parked.** Revision 5 adds no deferral. The hook and
  its trigger, the count signal, reviewer commits, the memory carry and the other repository's keep-rules are
  out of scope with their owning tasks named (§8); the read-only verb's revival case is
  self-announcing (`P-Defer` DF1's second outcome, §1.3); R48's dependency on `#3614` R21 is a
  blocking dependency with a compile-time check, never a note to recall; the two unruled items
  (§1.4: when teardown fires; the memory-ignored-only-globally reading raised in §9) are open on
  the page and raised with a recommendation, not deferred; the home refusal is **ruled, pending
  its anchor** (§1.4), with the event that lands it named — the approval of canon `#4037` — and
  the identifier it will take. The two parked items (§9) and the backup-ref question open for
  Peter are unchanged.

⚠ Defects outside this amendment, reported not corrected: R29 still cites `P-CheckCoversTheClaim`
CC1(d) for "verified by independent read" (carried since revision 2; reported in revisions 3 and
4), and R40's revision-3 sentence still says it "adds five" probes while defining six (reported in
revision 4). One pre-existing defect **was** corrected here rather than reported: the two `#4057`
identifiers R7 carried with no producer now have rows S-DEL-27 and S-DEL-28, because R7's producer
criterion is this file's own and the gate this pass ran would otherwise hand the artifact back red;
strike the two rows and the defect returns to `main`'s state.

## 11. Skill reconciliation owed (not this spec's edit)

`P-PreserveDecisionSpace` PD1: a decision changing a fact stated elsewhere reconciles the copies in
the same change or names them with a trigger. `SKILL.md` at `3fdaff56…` states five things this
spec overrides for the tool. They are listed for the dispatcher; the trigger is the landing of the
reimplementation, which makes the acceptance suite disagree with the skill's text on each.

| SKILL.md location | Says | Spec says |
|---|---|---|
| `<commit-message>` line 269 | prefer an untracked `MERGE_MESSAGE` | no fallback; the file is dirt (R22) |
| `<commit-message>` lines 269–271 | compose the subject from majority type | no composition (R23) |
| `<squash>` lines 320, 341 and `<land-local>` 369 | rebase first; abort and report paths; rebase-and-retry | refuse `base-moved` with count (R18) |
| `<preflight>` step 1 / `<topology>` | primary is the first block of `worktree list --porcelain` | primary is `--repo`, checked (R4) |
| `<cleanup>` `git cherry` three outcomes | read rc and `+`/`-` | ancestry first, then in-library patch-equivalence with no rc to misread (R36, R42) — **row amended revision 3**; the revision-2 cell read "ancestry predicate (R36)" |
| `<stop-and-ask>` report | five fields | R34's nine lines (superset) |

Owed from revision 3 (`#3704`), against `SKILL.md` as it stands in this tree at
`69d4bceec11a3b93f11d33c95d1e50e51facdc2a`; the trigger is the landing of R42:

| SKILL.md location | Says | Spec says |
|---|---|---|
| `<delete-branch>` line 205 | "the branch not an ancestor of `main` (`branch-not-landed`, with the unlanded count)" | not an ancestor **and** not patch-equivalent under R42; the count is `N of M` with each non-landed SHA classed; a merge in range is `branch-range-has-merge` (R36, R42) |
| `<retired>` line 237 | `git cherry` "replaced by an ancestry check keyed on `main` — exact in CASE 1, because the tool's own landing makes the branch an ancestor" | exact only for branches the tool landed; a branch rebased outside the tool is patch-equivalent, and the tool evaluates that in-library with the rc trap still absent (R36, R42) |
| `<delete-branch>` stdout block (after line 209) | four stdout lines | unchanged; add that stderr carries `landed-by: ancestry` or `landed-by: patch-equivalence <M>` on success (R36) |

Owed from revision 4 (`#3520`, `#3518`), against `SKILL.md` as it stands in this tree at
`18f29b67edd2488fca7274fe300092dd80bf3f32`; the trigger is the landing of the change that
implements R37, R38 and R44:

| SKILL.md location | Says | Spec says |
|---|---|---|
| `<refusals>` exit table, lines 394–395 | 3 is "no completed modification"; 4 is "modified, then failed", with `branch-delete-failed` the only exit-4 id on `delete-branch` | 3 and 4 keyed on what the tool read back; `worktree-remove-failed` added at 4 and `branch-moved-during-run` at 1 (R6, R7) |
| `<refusals>` ⚠ `#3518` paragraph, lines 401–404 | the no-worktree compare refusal exits 4 and is to be read as a refusal by its message shape | exit 1 `branch-moved-during-run`, `tip:` and `current:` only (R37, R44); the paragraph is retired when that lands |
| `<delete-branch>` lines 331–333 | "removes the worktree — registration and directory, ignored files deleted without asking" — order unstated | directory first, in full and read back, then registration, read back (R37, R38) |
| `<delete-branch>` exit-4 paragraph, lines 371–375 | stderr is "the removed path, `tip:`, `current:` and `recover:`"; "the no-worktree exception is in `<refusals>`" | five keyed lines `directory:`, `registration:`, `tip:`, `current:`, `recover:` with `recover:` chosen by state (R44); the no-worktree shape is exit 1 and no longer an exception (R37) |

Owed from the 2026-11-03 amendment (`#4346`), against `plugin-public/skills/merge/SKILL.md` as it stands in this tree at
`c83c75db`; the build makes this edit, in the change that adds the id:

| SKILL.md location | Says | Spec says |
|---|---|---|
| `<refusals>` exit table, line 208 | exit 3 names `operational-failure` and `worktree-lock-unreadable` | add `worktree-locked`: the tree is held, nothing was removed; hand back, and do not unlock it |

Owed from revision 5 (`#3641`, `#4090`), against `SKILL.md` as it stands in this tree at
`25eb6a7287a220b9e70ca9439d935096ee6a74f6`; the trigger is the landing of the change that
implements R45–R48:

| SKILL.md location | Says | Spec says |
|---|---|---|
| summary table, line 37 (`Who tears down`) | `puck merge delete-branch` — `<delete-branch>` | also `puck merge delete-worktree` for a worktree holding no branch (R1, R47) |
| `<delete-branch>` lines 153–157 | refusals "`branch-not-landed` (neither an ancestor of `main` nor patch-equivalent to it), `worktree-dirty`" | `branch-not-landed` after three tiers — ancestry, patch-equivalence, per-entry content — with every entry not on `main` listed; no `worktree-dirty` on `delete-branch`; `memory-uncarried` before the content pass (R36, R45, R46, R48) |
| `<delete-branch>` lines 159–160 | stderr says `landed-by: ancestry` or `landed-by: patch-equivalence <M>` | also `landed-by: content <F>`, `working-tree: <K> uncommitted entries on main`, and `ignored-removed: …` (R36, R46) |
| `<delete-branch>` lines 170–173 | "`branch-not-landed` lists each commit not on `main` … A merge commit in range refuses `branch-range-has-merge`" | per-entry lines first, the `commits:` block second; a merge in range is a `commits:` note and never a refusal (R42, R46) |
| `<delete-branch>` lines 181–184 | "A `worktree-dirty` refusal here is information, not an obstacle … commit it on the branch and land again, or move it out" | the paragraph is retired: an uncommitted entry already on `main` no longer refuses, and one that is not is named by state, class and path in `branch-not-landed`'s body (R45, R46); the "never `git worktree remove --force`" sentence survives |
| `<delete-branch>` (no text) | nothing for a worktree with no branch | `puck merge delete-worktree --repo <primary-checkout> --worktree <path>`: detached only, same tiers and report, stdout `worktree:`, `tip:`, `recover: … worktree add --detach …` (R47) |

Owed from the 2026-10-28 amendment (`#3598`, `#3410`), against the skill as it stands in this tree
at `3f0ee0b`; line cites re-read at `411d135`. The trigger is mechanical: R52's criteria are a standing check under `just ci` (§7,
item 15), so the check goes red until these rows are carried, and it goes red again if any of them
is undone.

| Location | Says | Spec says |
|---|---|---|
| `SKILL.md` `<topology>`, line 31 | "Two cases … There is no third." | unchanged: CASE 2-fork is a shape of CASE 2, not a third case (R51) |
| `SKILL.md` `<topology>`, lines 41–46 | one `github.com` remote → `remote-case-unbuilt`; "Any other shape — another host, two or more remotes, an unreadable URL — is its own refusal and a STOP" | exactly one `github.com` remote is CASE 2, whatever its name; the two role remotes (R54: `origin` the fork and `upstream` the canonical repository, unless the clone overrides them with `puck-roles.fork` and `puck-roles.canonical` in `--local` config) are `remote-fork-unbuilt`, routed to `<case-2-fork-procedure>`; `remote-roles-invalid` is a STOP whose remedy is the override corrected with `git config --local`; every other set is `remote-shape-unrecognised` and a STOP; the URL refusals are `remote-url-unreadable`, `remote-url-userinfo`, `remote-url-unsupported` and `unsupported-remote-host` (R11, R50, R51, R52) |
| `SKILL.md` `<stop-and-ask>`, line 134 | "any shape the tool refused as a third case — another host, more than one remote, a remote it could not enumerate" | the four URL refusals, `remote-shape-unrecognised` and `remote-unenumerable`; R52's identity-check failure; "more than one remote" goes (R51, R52) |
| `SKILL.md` `<case-2>`, lines 148–149 | `remote-case-unbuilt` → `references/case-2-github.md` | also `remote-fork-unbuilt` → the same file's `<case-2-fork-procedure>` (R52) |
| `case-2-github.md` lines 3, 19 and 25 | read on `remote-case-unbuilt`; "Take `<remote>` and `<owner/repo>` from the refusal message" | read on either identifier; take them from the `truth:` line, and `<fork>` from the `push:` line (R12, R52) |
| `case-2-github.md` `## Contents` (line 6) | eight entries | a ninth for the fork block (R52) |
| `case-2-github.md` after line 158 | nothing | the `<case-2-fork-procedure>` block, as R52 specifies, including the line `Work branches live on the fork and never on the canonical repository.`, remote names taken as `<canonical-remote>` and `<fork-remote>` from the `truth:` and `push:` lines, and reopen guidance that names the closed pull request's branch on `<truth>` in the report (R52, F17) |
| `SKILL.md` `<topology>`, lines 41–46, and `<stop-and-ask>`, line 134 | nothing on a declaration | a repository whose `main` holds `.puck-merge.toml` with `landing = "fork"` and `canonical = "<owner>/<repo>"` accepts only the two role remotes, with the canonical-role remote naming the canonical repository. `remote-fork-required` is a STOP whose remedy is the two-remote shape (by default `gh repo fork --remote`, or `origin` renamed to `upstream` and the fork added as `origin`). `remote-not-canonical` is a STOP whose remedy is the canonical-role remote set to the canonical repository, the override corrected, or a corrected `canonical` landed on `main`. `merge-declaration-invalid` is a STOP whose remedy is a corrected file landed on `main`. None is routed to either procedure (R52, R53) |
| `SKILL.md` `<topology>`, lines 41–46 | nothing on the environment | `git-env-unsupported` is a STOP whose remedy is a session without the variables it names, never a re-run of the one call with them unset (R11, R52) |
| `SKILL.md` `<topology>`, line 48 | "`trunk-missing` is a repository fix, not a hunt for another candidate" (CASE 1 guidance; nothing for a repository with a remote) | in a repository with a remote, `trunk-missing` means the local `main` the declaration is read from is absent, and its second line is `truth: <remote> <owner/repo>`: first `<case-2-procedure>`'s URL check for `<remote>` against that line, then `git -C <repo> fetch <remote>`, then `git -C <repo> branch main refs/remotes/<remote>/main` where `refs/remotes/<remote>/main` exists; a STOP, no `truth:` line, or no `refs/remotes/<remote>/main` is a hand-back. Never create a `main` any other way (R52, R53 (1)) |
| `case-2-github.md` lines 25–33 (before `<case-2-procedure>` step 1) | proves the remote answers with `ls-remote --exit-code` | first, `git -C <repo> ls-remote --get-url <remote>` and `git -C <repo> remote get-url --push --all <remote>`, each one line normalising to the `truth:` `owner/repo`, and `git -C <repo> config --show-origin --get-regexp 'insteadof\|pushurl'` with no `remote.<remote>.pushurl` and no rewrite whose value prefixes `git -C <repo> config --get remote.<remote>.url`, else STOP, the report naming only each line's file and key segment — before the `ls-remote --exit-code` (R52) |
| `case-2-github.md` `<case-2-fork-procedure>` (the block the earlier row adds) | — | step (1) states the same URL check for `<canonical-remote>` against the `truth:` line and for `<fork-remote>` against the `push:` line, in the block itself, and then writes the preflight's `git -C <repo> fetch <canonical-remote> --prune` out after it, all before the identity check; no fenced line names a remote literally; every command on every line, fenced or prose, is one of R52's allowlisted commands written whole, in the part of the block its mark allows, and the block uses the words git and gh only to begin one; before every command that contacts a remote (step (1)'s and step (7)'s fetch, step (4)'s push, step (8)'s delete, and the region's (d) lease read, (e) fetch and (g) force-push) sit `git -C <P> ls-remote --get-url <R>` and `git -C <P> remote get-url --push --all <R>` with the contact's own `-C` and remote, as the last two lines of a fenced block, then the line `Both outputs must match the refusal; anything else is a STOP. Then run:`, then the contact as the first line of the next fenced block; step (3) STOPs on more than one delivery and unless the `rev-list --count` read prints `1`, and says a fix after the PR exists goes through the fold region; step (8) runs `cherry`, STOPs on a `+` line or a non-zero exit, then removes the worktree, then the local branch, then the fork's branch; step (7)'s session holds the refusal's `truth:` line or STOPs and hands back; the permitted pushes are `git -C <repo> push -u <fork-remote> refs/heads/<branch>:refs/heads/<branch>`, `git -C <repo> push <fork-remote> --delete refs/heads/<branch>` and, inside a `<fold-a-fix>` region only, `git -C <repo> push --force-with-lease=refs/heads/<branch>:<lease-sha> <fork-remote> refs/heads/<branch>:refs/heads/<branch>`. The region takes its remote names from a `remote-fork-unbuilt` refusal printed in the session (holding none, it STOPs and hands back, and no line of it contains `puck merge`, `delete-branch` or `delete-worktree`, its own prohibition included); states that `<wt>` is `<case-2-procedure>`'s `<worktree>`; first STOPs unless `git -C <wt> symbolic-ref HEAD` prints `refs/heads/<branch>`; re-runs the URL check (with its STOP rule and both `config --get remote.<…>.url` reads), the identity check and the `main`/`<base>` STOP before its push; folds every fix, approved or not: reads `<lease-sha>` from the `ls-remote` line whose ref is byte-equal to `refs/heads/<branch>`, requires it and `<delivery-sha>` to be ancestors of `<old-tip>`, integrates a fork commit the branch lacks with `git -C <wt> fetch <fork-remote> refs/heads/<branch>` and `git -C <wt> merge --ff-only <lease-sha>` and restarts from (a), then runs `git -C <wt> reset --soft <delivery-sha>`, `git -C <wt> commit --fixup <delivery-sha>`, a STOP unless `git -C <wt> status --porcelain --untracked-files=no` prints nothing, `git -C <wt> rebase --autosquash <delivery-sha>^`, a STOP unless `git -C <wt> rev-list --count <delivery-sha>^..HEAD` prints `1`, the gate and the force-push, a push rejected on its lease being a STOP; its way back runs `git -C <wt> rebase --abort` where `--git-path rebase-merge` names an existing directory, then the HEAD check, then the status read (a hand-back where it prints anything), then `git -C <wt> reset --hard <old-tip>`; every ref is written in full; the success report quotes `gh api repos/<fork> --jq '.parent.full_name'`, the `declaration:` line and the refusal's first line verbatim, and the region's report names the approval answer and `<delivery-sha>` (R52; amended 2026-11-03) |
| `case-2-github.md` line 25 | "Take `<remote>` and `<owner/repo>` from the refusal message" | take `<owner/repo>` as the bytes after the line's last space and `<remote>` as what lies between the prefix and that space; a fourth line, `declaration:`, follows `push:` (R12) |
| `case-2-github.md` line 80, lines 96–98 and line 128 | "two or more genuine deliveries land as-is"; "Never re-squash once the PR exists — a later commit is a follow-up, not WIP"; "fix in a **new commit on top** and push plain; do not fold it back" | the fork block says none of these applies to it (R52, F23). In `<case-2-procedure>` itself they stay until `#4526` item (3) rules, because a fold there force-pushes a branch on the one repository, and neither F22 nor F23 says so |
| `SKILL.md` `<stop-and-ask>`, line 138 | "Always separately gated … force-push" | unchanged, plus: the one lease push inside `<fold-a-fix>`, to the fork's work branch, is the permitted form (F22, R52) |

Carried with the tool half (`#3598`), against `SKILL.md` as it stands in this tree after that change. Each
row is a line the tool's new identifiers made false; no procedure body is touched.

| `SKILL.md` location | Says now | Spec basis |
|---|---|---|
| `<topology>`, lines 41–51 | zero remotes proceed only with no declaration; one `github.com` remote and no declaration is `remote-case-unbuilt`; every other refusal is a STOP and a hand-back, named by id, `remote-fork-unbuilt` among them | R11, R12, R51, R53, R54 |
| `<topology>`, lines 53–57 | `trunk-missing` with a remote is a hand-back; an agent never creates or renames a branch to `main` | R14, R53 (1) |
| `<stop-and-ask>`, lines 142–144 | any remote, declaration, role-override or environment refusal other than `remote-case-unbuilt` is a hand-back | R7, R53, R54 |
| `<refusals>`, exit table, line 215 | exit 1 is a guard on repository state, its git config, or the environment | R6 |
