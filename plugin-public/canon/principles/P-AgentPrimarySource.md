---
name: "P-AgentPrimarySource"
anchors: ["V-Decomposition", "V-DualAudience"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Author source-of-truth artifacts for the agents that read them: named
  blocks, stable identifiers, labelled sections, cross-references by name.
  Make the source parseable unconditionally; connective prose between blocks
  is not load-bearing, so never leave a ruling carried only by prose.
  An identifier carries a stable ID and a human-readable name; check a new
  identifier scheme for collision before its first use, and make it
  namespace-disjoint or give the reference an unambiguous resolver.
  Parse, validate, merge and archive are mechanical code, never model-driven.
  Human views are generated; never keep a parallel human-primary copy.
  Rewrite a narrative-shaped artifact when it is touched, not in a sweep.
---

Source-of-truth artifacts are agent-primary; human views are derivative. (Anchors V-Decomposition, V-DualAudience.)

**Why.** Source-of-truth artifacts — requirements, specs, architecture, ADRs — are read primarily by agents performing dispatched work, not by humans reading top-to-bottom. The integrated-narrative aesthetic of these documents is a legacy of the human-authoring tradition; it adds little for agent consumers and taxes every author with composition work on every change. The actual read ratio is heavily agent-skewed, so optimizing the source for the rarer consumer is wrong. Investigation of agent-targeted spec formats confirmed that a successful agent format is structurally different: named identifiers as primary keys, labeled sections, block-level addressability, deterministic merge by name. The integrated-narrative property is incidental to humans; agents prefer the catalog.

Properties 1, 2, and 4 — machine-addressability, dual stable-ID + human-name, and operations as mechanical code rather than LLM-driven — are the model-independent floor: they make the source deterministically parseable, mergeable, and byte-checkable, and do not weaken as models improve. Property 3 — no integrated-narrative requirement — is a separate, model-tier-contingent layer resting on agents currently preferring the catalog to prose, a reading-preference that stronger narrative-reading could erode. The principle commits to the floor unconditionally and holds the reading-preference layer as the AI-era hypothesis it is.

**How it shows up.** Source-of-truth artifacts are authored, stored, and maintained in agent-primary form, on the properties below:

1. **Structured and machine-addressable.** Named blocks with stable identifiers, labeled sections, RFC 2119 keywords where applicable, explicit cross-references by name.
2. **Identifiers carry both a stable unique ID and a human-readable name.** Names alone collide; bare numbers are opaque to humans. Pairing gives durable identity (for merge, supersede, cross-reference) and grokable references (for review, discussion, recall). Exact syntax is per-format.
3. **No integrated-narrative requirement.** Connective prose between blocks is not load-bearing; mechanical operations may discard it.
4. **Operations on these artifacts are mechanical code, not LLM-driven.** Parse, validate, merge, archive — all deterministic. The format is *consumed by* agents; the operations on it are not *performed by* them. Any language model in the artifact lifecycle sits at a clear boundary (authoring assist upstream, view generation downstream), never inside the core operation.

Human-readable views, when needed, are *derivative*: generated from the agent-primary source on demand, never the source of truth. A change to a generated view that does not also change the source is a bug. Migration is opportunistic — narrative-shaped artifacts are rewritten when touched, not on a blanket sweep. Per-format syntax decisions (the exact name+ID pair, section layout) are captured in per-project P-* ADRs, not relitigated at this general level.

⚠ **The composing principle named here is PARKED and no longer in the corpus.** `P-WriteTimeAudience` governed the *vocabulary* a source carries by durability profile — generic role labels for repo-persisted artifacts, identity-preserving content for workspace-private ones — where this principle governs the source's *form*. It was moved out of `canon/principles/` on 2026-08-31 because its premise was collapsed: the maintainer, 2026-08-12, *"collapse the boundary. we do a sweep when we publish eventually. since it will be too difficult to do without a structure"* — the principle demanded write-time genericization precisely because no reliable pre-publish sweep existed, so once a sweep became the plan it charged write-time friction for a benefit the sweep delivers anyway. It is parked, and its revival trigger is that publish sweep. ⇒ **The compose claim above is not in force**: an agent-primary artifact is structured-for-agents, and nothing at this tier currently constrains its vocabulary.

The mechanism rule below operationalizes the identifier-form property (property 2) against cross-scheme collision (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| AP1 | **A new identifier scheme is checked for collision against existing schemes before first use; schemes are namespace-disjoint or carry an unambiguous resolver.** Finding IDs, placeholder tokens, and rule prefixes each occupy a namespace; before a new scheme's first use, confirm it does not bind to an existing one, and if two schemes share a surface make them syntactically disjoint or give the reference an unambiguous resolver. | `{{P-XXX}}` Frame-slot placeholders are syntactically confusable with `P-` principle names — a reference could bind to the wrong class (axis-1 F10). A bare `M`-prefixed rule number collided with G-0004's internal M-numbering and had to be worked around as `MB` after the fact (`architecture-principles.md:79`) — a collision cost paid at authoring time that a pre-use check would have caught. |

(This rule's own prefix demonstrates it: `AP` for P-AgentPrimarySource is namespace-disjoint from the `P-` principle prefix and from brief-internal `AC-AP` finding IDs — a scheme checked for collision before first use, per AP1.)

⭐ **OPEN — AP1 fires on canon's own identifiers, and it is not resolved here.** The project-ADR tier is written `P-0001`, `P-ADR`, `P-*` — the same `P-` surface the principle names occupy. The two are distinguishable in principle (a principle is named, an ADR is numbered) but that is a resolver nobody stated, and the collision was reported firing at the 2026-09-04 review walk, where a reader took `P-ADR` for a principle name and searched for a principle that does not exist. AP1's remedy is namespace-disjointness *or* an unambiguous resolver; **which** to take, and whether the resolver belongs in this principle or in an item of its own, is a maintainer ruling. ⚠ Until it is taken, read a bare `P-` reference for its shape: named is a principle, numbered is an ADR. This item's own *"per-project P-\* ADRs"* above is deliberately left in the un-resolved form, because rewriting it would be taking the decision.

**Anti-example.** Designing a source document for human top-to-bottom reading and structuring it "well enough" that agents can parse it — optimizing for the rarer consumer. Using an LLM to rewrite the source into integrated narrative on each change (non-determinism in a load-bearing path; byte-identical acceptance criteria become impossible). Keeping a dual agent-primary + human-primary copy (dual sources drift). A generated human view edited directly so it no longer matches its source.

