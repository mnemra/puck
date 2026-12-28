---
name: agent-roster
description: Load when creating, adding or hiring an agent, or renaming, retiring, removing, replacing or swapping one, or handing an agent's role to another agent — a change to which agent definitions exist or what they are called, not the reassignment of a task. Carries the hiring steps, the extra steps a rename, retirement or handoff needs (the dispatch string, name-keyed memory, both agents' descriptions), and the wiring discipline — finding the surfaces that enumerate agents, telling them from surfaces that resolve the cast at runtime, and proving the change with a grep for the old name. Writing or revising the definition itself is the agent-design skill; load both for a hire, rename or handoff.
---

<roster>
A roster change is any change to **which agents exist or what they are called**: a hire, a rename, a
retirement, or a role moving from one agent to another. Every one has a wiring half, and all but a
retirement have a writing half too. The writing half — what goes in a definition and how it is phrased —
is the `agent-design` skill; load it before authoring a line. This skill is the part that is not writing.

⛔ **A definition alone does not route work. Every surface that ENUMERATES agents must learn the new
name, or forget the old one, or work silently goes to the wrong agent** — no error, correct-looking
output, wrong actor. The failure is invisible from the definition, which is complete and correct the
whole time it is not being reached.
</roster>

<hire>
1. **Read the role brief**, then **read the existing agents — every agent tree the repo has** (the
   project's instructions name them; if not, find them as `<wiring>` does), plus agents from installed
   plugins, which appear in the agent listing but not in the tree. Reject role overlap before writing a
   line: two agents whose descriptions both match a dispatch is a router coin-flip, not redundancy.
2. **Name it.** Distinct, easy to say, fits the role's energy. Names are cheap to get wrong and
   expensive to change — they appear in every dispatch, every enumeration surface, and every
   conversation about the agent.
3. **Author it** against `agent-design`'s `<boundary>`, `<keep-test>` and `<form>`. Greenfield, so its
   `<sweep-protocol>` does not apply — write agent-first rather than writing long and compressing.
4. **Wire it** (`<wiring>`), then **verify the wiring** by grep, not by memory.
</hire>

<rename-retire-handoff>
⛔ **Run the closing grep (below) before you change anything.** A hit then is the positive control that
proves the search works; without it, zero hits afterwards proves nothing.

**The name is a key, not a label.** The frontmatter `name:` becomes the dispatch string —
`<plugin>:<name>` for a plugin-shipped agent (e.g. `puck:Forge`), the agent's `name:` for a project
agent — and other things are keyed on it:

- the memory directory the harness keys on the agent's name — a rename orphans it silently. For
  `memory: project` a copy exists in every repo the agent has run in: move this repo's in the same
  change, and say in the report that copies in other repos are orphaned; this root cannot list them.
  For `memory: user` the copy is under `~`, outside the repo; say so rather than moving it.
- a settings `agent` key that makes it a session agent — check user and project settings; one outside
  the repo is named in the report, not edited
- anything else the project's instructions list as keyed on the name

Per change:

- **Rename** — the file name and `name:` change together, everything keyed on the name above follows,
  and every surface in `<wiring>` swaps the old name for the new one.
- **Retire** — the definition leaves its tree and every surface in `<wiring>` drops the name. Any role
  it held is handed off or named as unowned, and a skill only it preloaded in `skills:` is either
  given to the role's new holder or named as unloaded. Its memory directory goes the same way: merged
  into the new holder's, or named as dropped.
- **Handoff** — revise **both** descriptions with `agent-design`: the new holder claims the role and
  the old one stops claiming it. Leaving the old description alone reopens the coin-flip `<hire>` step 1
  forbids.

**Finish with the grep, ranged over the whole tracked tree** — `git grep -nw <Old>` for contents (it
matches `<plugin>:<Old>` too) and `git ls-files | grep -i <Old>` for paths. Classify each hit as an
enumeration, a surface that resolves at runtime, or history; no enumeration hit is the result. History
(review records, provenance notes, handoff notes) legitimately keeps the old name. A repo outside this
root that names the agent is a filed task against that repo, not an edit.
</rename-retire-handoff>

<wiring>
**Enumeration surfaces are per repo: the project's own instructions list them.** If they do not, find
them — grep the tracked tree for an existing agent's name and its dispatch string, and classify each hit
by the test below. The usual set: the definition itself (YAML frontmatter; the body follows
`agent-design`'s `<skeleton>`), a roster index if the repo keeps one, and any skill, command or code that
hard-codes a role holder — updated when the change moves the role or the surface names the old agent.

⛔ **A surface that resolves the cast at runtime does NOT belong on that list, and editing it is a
regression.** A rule that takes its live set from *"the agents the dispatch brief names, rather than a
list hardcoded here"* reads as an obvious candidate, but adding a name re-creates the hardcoded
enumeration it was deliberately amended away from.
⚠ **So the test before adding any row: does this surface enumerate by construction, or resolve at
dispatch time?** Only the first kind can go stale, and only the first kind is worth the wiring step.

⚠ **Grep the prior role-holder, not just the new name.** Confirming the new name is present proves
the addition; only the prior name's absence proves the handoff. A hard-coded predecessor is the drift
vector, and it reads as correct.
</wiring>
