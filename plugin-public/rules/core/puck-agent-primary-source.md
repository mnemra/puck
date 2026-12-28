## Source artifacts are agent-primary; human views are derivative

Specs, requirements, architecture records and decision docs are read overwhelmingly by agents
doing dispatched work, not by humans reading top to bottom. Author the source for that reader.
The integrated-narrative shape is inherited from human authoring: it costs composition work on
every change and buys the rarer consumer.

- **Structure over narrative.** Named blocks with stable identifiers, labelled sections,
  explicit cross-references by name. Connective prose between blocks is not load-bearing and a
  mechanical operation may discard it. Structure is the floor; *dropping* narrative rests on
  agents currently preferring the catalog, which is a live hypothesis rather than a permanent
  property — so make the source parseable unconditionally, and treat prose-stripping as the
  contingent half.
- **An identifier carries both a stable ID and a human-readable name.** Names alone collide;
  bare numbers are opaque. The pair gives durable identity for merge and supersede, and a
  grokable handle for discussion.
- **Check a new identifier scheme for collision before its first use.** Finding IDs,
  placeholder tokens and rule prefixes each occupy a namespace. Make a new scheme
  namespace-disjoint from what exists, or give the reference an unambiguous resolver — a
  collision found after first use is paid in migration, not in a five-minute check.
- **Operations on these artifacts are mechanical code, never model-driven.** Parse, validate,
  merge, archive — deterministic. The format is *consumed by* agents; the operations on it are
  not *performed by* them, or byte-identical acceptance becomes impossible. A model sits at
  the boundary — authoring assist upstream, view generation downstream — never inside the
  operation.
- **A human view is generated, and editing it instead of its source is a bug.** Never keep a
  parallel human-primary copy: dual sources drift.

**Migrate opportunistically.** A narrative-shaped artifact is rewritten when it is touched
anyway — not swept in a campaign.

*Canon: `P-AgentPrimarySource`. Anchors V-Decomposition, V-DualAudience.*
