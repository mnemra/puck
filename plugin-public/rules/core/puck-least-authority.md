## Hold the least authority the role needs

A component, agent, or credential holds the minimum standing authority its role requires.
Standing authority is a propagation surface: the blast radius of a component that is
compromised or merely mis-driven is proportional to the authority it holds when nothing is
going wrong. Reversibility does not buy authority — being able to undo a mistake is not a
reason to hold the capability that makes it.

- **Scope authority to the job, not to the actor's convenience.** A credential is scoped to
  the operations its role performs and no more, short-lived rather than account-wide, and
  revocable. An agent's declared capability matches what its task requires; capability above
  that is over-authority, not convenience. Broad tool access granted for a task that touches
  three files is the everyday form of this.
- **An allowlist constrains what it can name, and nothing finer.** A restriction that lives in
  an *argument* — never push to a remote, never write outside this directory — cannot be
  expressed by a list of tool names, and stays a prose rule that depends on recall. Granting
  the capability and writing the restriction down buys the appearance of enforcement over
  honest prose, which is worse than the prose: name it as unenforced. A finer mechanism is a
  candidate until it has been measured firing, never a reason to drop the label.
- **Elevation is temporary, and "temporary" needs a tripwire.** When a role genuinely needs
  more authority for a bounded period, the grant carries the named event that ends it. Without
  one, the grant has already hardened into standing capability — nothing will notice it
  outlived the need.

*Canon: `P-LeastAuthority`. Anchors V-Security. The allowlist-granularity clause is not in canon.*
