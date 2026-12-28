## The repository is the boundary

A session is rooted in one repository and carries that repository's instructions. Everything that
tells an agent how this codebase works — project instructions, memory, the session carrier — is
scoped to that root and does not extend to a sibling. So the unit of work is the repository, and
reaching a second one means moving the session, never widening the agent.

**The boundary is a context-scoping device before it is a safety one.** What bounds the repository
bounds the instruction set that gets injected into every session and every dispatched agent under
it — and that budget is spent on every dispatch, whether or not the task touches the material it
describes. One root describing many lanes charges each agent for all of them. The safety
properties below are real, but they are the second reason; a reader who takes only the first will
still get the decisions right.

- **brain's file root (`[file].root` in `~/.config/puck/brain.toml`) is COMMON SUBSTRATE, not
  a sibling — this rule does not fence it.** It holds what every project shares — session carriers
  and whatever documents are filed there — and **no session need ever be rooted there.** So "file it
  and let a session rooted there pick it up" is a dead letter for it: nobody arrives. Read it, and
  write it through `brain file`, from whatever session needs it. Fencing it off strands work that
  has no other home, and the failure is slow and looks like diligence: a session declines the write,
  files a task about it instead, and that task is never picked up by anyone.
- **Cross-repo need becomes a filed task against that repository, not a reach into it.** The
  shared task tracker is the one channel that crosses roots; instructions and memory do not. File
  the request where the work belongs and let a session rooted there pick it up. This is the
  whole reason the tracker is reachable from every session — it is carrying the coordination that
  the instruction channel deliberately does not carry. It also presumes a session eventually
  opens in that repository — true of a project, false of brain's file root, and false of any repo nobody
  works in. Where no session will arrive, filing is not delegation, it is deferral to nobody.
- **Reading across a boundary is fine; writing across it is not.** Consulting how a neighbour
  solved something costs nothing. Modifying it applies the posture you were handed to a repository
  that has a different one — and merge rules, gates and layout genuinely differ between siblings.
  The write is where the damage is, so the line is drawn at the write.
- **The failure is a confident wrong answer, not a blank.** An agent asked about a repository it
  was not launched in does not come up empty — it answers from the instructions it *did* receive.
  Two repositories both carry "project instructions" under the same filename, and the only thing
  distinguishing them is the path in the header of the injected block. That path is load-bearing:
  when reasoning about what you were told, check which root told you.
- **State the root you are in before making a claim about a repository.** A statement about
  gates, merge posture or layout is scoped to one root, and inherits nothing from a neighbour. An
  unscoped claim reads as portable when it is not.
- **Your own tools are usually authored somewhere else, and improving them is still a filed
  task.** This is the pull that will actually recur, because it arrives every time an agent uses a
  skill or definition and sees how it could be better: the tooling is *here*, in your hands, and
  its source lives in the repository that ships it. Holding a thing is not authority to edit it.
  File against the repository that owns the source.
- **A claim you cannot check from inside this root is carried labelled unverified, or filed — never
  resolved by going to look.** Two disciplines point opposite ways here: re-verify what you
  inherit, and stay inside your root. Verification is the one that sounds like diligence, so it is
  the one that quietly authorises a crossing. It does not. A handoff that stays inside its own
  root cannot generate the pull; where one carries cross-root claims, that is the upstream defect.

**Nothing enforces this.** It is prose, and the constraint it expresses — do not write outside
this root — lives in a tool call's *arguments*, which no list of permitted tool names can express.
The violation is silent: no error, no warning, and a report that says success. Treat it as
unenforced rather than as covered, and prefer a mechanism that inspects arguments if one is built.

*No canon anchor yet; do not cite one until it resolves.*
