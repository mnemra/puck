## Security composes in layers

Security defaults compose by layer — supply chain, design-time, change-time, runtime. Losing
one weakens the whole; they do not substitute for each other, so a posture resting on a single
gate has a bypass that owns all of it.

- **A check the actor it constrains can skip is never the boundary.** Runtime detection has
  three sub-layers ordered by remediation cost: a local pre-commit check is a best-effort
  velocity aid and is locally bypassable; the server-side control is the structural
  trust-boundary defense; the downstream verification is the deterministic backstop that runs
  regardless of local state. Earlier layers are cheaper to remediate, so a bypassable layer
  still earns its place — and where no structural layer exists, that is a gap to name, not a
  reason to drop the local one.
- **A control is software, so it is itself a security surface — and it fails closed.** A
  control that errors must deny rather than pass through. Polarity follows what an omission
  *costs*: where an omission means something gets through, enumerate the permitted; where it
  means something goes unchecked, enumerate the exclusions so the omission fails loud. The
  failure has a shape worth recognising: a guard panics on an empty list, the hook crashes,
  the tool call passes through unchecked, and a force-push onto protected main proceeds. This
  binds every control surface regardless of implementation language.
- **An architectural decision touching authentication, authorization, data egress, secret handling or
  an external dependency carries its threat model at design time**, as does any spec for a component
  or integration crossing a trust boundary.
- **Layers are not free, and this is the ceiling on count.** Each one costs alarm volume,
  latency, and its own failure surface. A layer whose marginal cost — including the attention
  it consumes and the false signals it emits — exceeds its marginal risk reduction is
  defense-in-*breadth*, not depth, and is not added.

*Canon: `P-SecurityLayered`. Anchors V-Security.*
