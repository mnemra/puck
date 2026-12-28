---
name: "P-RustDefault"
anchors: ["V-Simplicity", "V-Consistency", "V-Quality"]
last-modified: "2026-09-04"
last-reviewed: "2026-09-04"
reviewed-by: "Peter Manahan"
statement: |
  Use Rust for anything the workspace builds and runs.
  If you have a good reason to leave Rust, stop and push the decision up. The
  departure is never taken mid-implementation, and calling another language from
  Rust is not using Rust.
  Hand-rolling a small mechanism is still Rust, and is not a reason.
---

Use Rust for anything the workspace builds and runs. (Anchors V-Simplicity, V-Consistency, V-Quality.)

**Why.** Two independent reasons carry it, and it is not language tribalism. The compiler catches classes of defect before they ship — that is the reason answering *which* one language, where the second only answers why to hold to one. And every additional ecosystem (Node, Python, Java) is another set of upgrade cycles, lockfile semantics, and security advisories to keep current. Under sandboxed-agent dispatch the second compounds: each extra ecosystem is also a provisioning surface — a toolchain that may simply be absent in the agent's environment at dispatch time, turning an ecosystem choice into a setup cost paid on every run. Where the Rust path requires hand-rolling a small mechanism against inheriting upstream churn from a pre-1.0 ecosystem outsider, the hand-rolled path often wins.

**How it shows up.** The scope is deliberately not an enumeration of surface types — every use case cannot be listed, and a list invites the reader to conclude that an unlisted surface falls outside the default. It does not. Leaving Rust is a decision taken at design time, in discussion, and it is not an implementation choice an agent makes on its own — choosing a language is non-trivial. An agent that meets a reason to leave Rust surfaces the reason and stops there.

**Once a departure is granted, it is recorded where the deviation lives** — in that project's own instructions, stating why the non-Rust path was taken and citing this principle. The record belongs beside the code that deviates, not here: an agent meeting the deviation reads that project's instructions, and a list of exceptions maintained centrally is one nobody consults at the moment it matters.

⛔ **REJECTED: a viability TEST the agent applies itself.** An earlier form defined when a Rust path was *viable* and let the agent decide from it. It licenses self-certification — no crate exists, therefore not viable, therefore Python — which is the failure this principle exists to stop. Recorded because an agent seeing only "push the decision up" will otherwise reinvent the test to know when to push. There is no threshold to compute: a reason is brought, not evaluated.

**Anti-example.** Reaching for Python or TypeScript. They fail differently, and the pair is worth
more than either alone.

**Python** is dynamically typed and interpreted, so there is no point at which the whole program is
checked. A type error is not caught late — it is caught *when that line runs*, which for an error
path is production, on the branch nobody exercised. Dependency resolution happens at runtime against
whatever is installed, so what executes is decided outside the artifact and can differ per machine.

It is also one to two orders of magnitude slower on equivalent work and holds more memory to do it.
⭐ **And the rebuttal to that is the finding, not the defence: anything fast in Python is C
underneath.** numpy, the parsers, the crypto — the hot path is compiled code wearing a Python
interface. So "Python is fast enough, look at numpy" is an argument for the C, and it quietly adds a
native build and a binding layer to the surface being defended. ⛔ *"It doesn't matter at this
scale"* is where measurement stops rather than where the cost ends: it is offered before anything
was measured, it is never revisited when the scale changes, and it is silent about resources.

**TypeScript** is the harder case, and it still loses. Its static typing is real and its transpile
checks catch more than nothing — genuinely better than Python, genuinely weaker than Rust. The types
are erased before anything runs, so the guarantee stops exactly at the boundary where external data
arrives; structural typing lets unrelated shapes satisfy a contract by coincidence; and `any` plus a
type assertion defeat the checker without failing. It checks shapes, never ownership or concurrency.

⭐ **The gradient is the point.** This is not typed-versus-untyped. TypeScript is the strongest
argument the other side has and it is still short, so "but it has types" does not clear the bar.

⭐ **And the isolation cost is the one that does not announce itself.** A Rust binary carries its own
separation — it *is* the unit, with its versions resolved at build time and sealed into the artifact.
A package-carrying runtime gets that property only if someone builds a separate environment per
application, and applications collide when nobody does. Nothing fails loudly at the moment that
separation is skipped; it fails later, in a different application, for reasons that do not point back.

⛔ **"Ours has no dependencies yet" is not a defence, and it is the one that will be offered.** The
cost is a property of the runtime, not of what a given program currently imports. The first time
anyone needs YAML or an HTTP client the dependency arrives — added by someone else, later, when this
constraint is not in view. The decision this principle governs is whether to adopt the runtime at
all; a snapshot of current imports answers a different question and expires without notice.

⛔ **The binding case is mid-implementation, and it does not look like a language decision at the time.** Nobody writes "I choose Python." An agent deep in building something reaches for a Python script and shells out to it, or adds a Node build step, or calls another language's binary from Rust — each one a local, defensible, small move. A second ecosystem introduced as an implementation detail is still a language decision; it is simply the one that reaches nobody for review, because it never presented itself as one. Peter, 2026-09-04: *"an agent deep in coding up something, shouldn't choose python and then calling it from rust or something weird. something that drastic is brought up."* ⚠ The provisioning cost above is what makes this bite in practice rather than in principle — a smuggled interpreter is a toolchain that may be absent when the next dispatched agent runs, so the failure surfaces far from the commit that caused it.
