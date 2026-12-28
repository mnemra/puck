---
name: "P-RecordDataHandling"
anchors: ["V-DataMinimization"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  A surface that holds or transmits another party's data carries a written
  record of it: one entry per data category, at field granularity rather than
  per system or per feature.
  Each entry names the purpose the surface needs that category for, the
  retention as a duration or as the event that triggers deletion, and every
  party the data reaches beyond this surface. Where a surface handles data for
  more than one class of person, the entry also names whose.
  Logs, traces, telemetry and crash reports are collection and get entries.
  An entry lands in the same change that adds the collection.
  Minimization is measured against the recorded purpose, not against an
  unstated sense of what the surface needs.
  A category with no purpose recorded is the finding: it is data nobody has
  claimed a need for, so it comes out or the need gets stated.
  The cue is adding a field, a log line or an outbound call without knowing
  which entry covers it. Write the entry, or raise that you cannot.
---

A surface that holds or transmits another party's data carries a written record of it. (Anchors V-DataMinimization — its clause *"collect and retain the minimum data the surface's job requires"*.)

**Why.** The value's necessity test cannot be evaluated without this record, which is what makes the record the value's missing half rather than bookkeeping attached to it. Every instrument that names data minimisation measures necessity against a *declared* purpose: GDPR Art. 5(1)(c) says data must be "adequate, relevant and limited to what is necessary **in relation to the purposes for which they are processed**", and Art. 5(1)(b) requires those purposes be "specified, explicit and legitimate". The value as written measures against "the surface's job" — an undeclared standard, which two readers can hold differently with nothing on the page to separate them. Recording the purpose converts an argument into a comparison.

The obligation already has a name in several registers, and the item takes something different from each. Compliance: **Records of Processing Activities**, GDPR Art. 30(1) — the field vocabulary, as a named subset. Engineering: **data inventory**, NIST Privacy Framework v1.0 category ID.IM-P, whose subcategories are written as outcomes (ID.IM-P5 "the purposes for the data actions are inventoried", ID.IM-P6 "data elements within the data actions are inventoried", ID.IM-P7 the processing environment). Verification: **OWASP ASVS 5.0 V14.1 Data Protection Documentation** — 14.1.1 identify and classify, 14.1.2 document the per-level requirements "related to … retention, how the data is to be logged, access controls around sensitive data in logs" — which is the shape an engineer applies while building, and therefore the shape this item takes. Citing the standards is not what makes this a principle; a principle is a standing directive producing a checkable artifact, and this is one either way. In-corpus precedent for the move: `P-LeastAuthority` cites Saltzer & Schroeder and NIST SP 800-53 and is a principle, not a decision record.

**How it shows up.** The entry is keyed on a data category at field granularity, because a record keyed on a system ("the user store") cannot be checked against anything. Against that key:

- **Purpose** — the one thing the surface does that requires this category. Art. 5(1)(b), Art. 30(1)(b), ID.IM-P5. OECD Privacy Guidelines ¶9 adds the timing test this item's same-change clause carries: purposes "should be specified not later than at the time of data collection."
- **Retention** — a duration, or the event that triggers deletion. Art. 5(1)(e) storage limitation, Art. 30(1)(f) "envisaged time limits for erasure", ASVS 14.2.7. This is the field most likely to be dropped: it is absent from the OECD principles entirely, and Apple's privacy-manifest format kept category, purpose and linkage while dropping retention when the record was compressed into a build artifact.
- **Recipients** — every party the data reaches beyond this surface. Art. 30(1)(d) and (e), OECD ¶10 use limitation, ID.IM-P2 and ID.IM-P7, ASVS 14.2.3 (sensitive data "not sent to untrusted parties"). ⭐ **For agentic tooling, the model provider is a recipient**, and so is any analytics or crash-reporting endpoint. This is the field that gets walked past, because "recipient" reads as an organisation the data was deliberately shared with rather than as any destination a request reaches.
- **Subjects, where they differ** — whose data. Art. 30(1)(c) second limb, ID.IM-P3. On a surface holding one class of person the field is constant and therefore noise; where a surface holds data for several (an operator, an end user, a third party who never touched it), it is the field that makes the others answerable, because retention and recipients often differ per class.

**Logs and telemetry are collection.** Three independent instruments say so — CNIL's GDPR Developer Guide sheet 7 ("minimize the amount of data collected also in the log data"), NIST CT.DM-P8 ("audit/log records are determined, documented, implemented, and reviewed … incorporating the principle of data minimization"), and ASVS 14.1.2 and 14.2.4, both of which name "how the data is to be logged". It is in the statement rather than the body because it is a scope ruling, not an example: it is where over-collection actually happens in software of this shape, and an agent that reads "data the surface holds" as meaning the database will not fire on it.

**Dropped from Art. 30(1), deliberately.** Controller and DPO identity — legal-entity bookkeeping with no engineering consequence inside a repo. Security measures — already V-Security's and ASVS's subject, and a second text stating them is two texts with no way to tell a copy from a divergence.

**The cue is adding a field, a log line or an outbound call without knowing which entry covers it.** That is the moment the record is cheapest to write and the moment it is cheapest to skip, because the collection works either way and nothing reports the missing entry. Write the entry, or raise that you cannot state a purpose for it (`P-RaiseDontImprovise`) — being unable to name the purpose is the answer, not a blocker on the way to one.

⛔ **REJECTED: reading the named fields as the whole record.** They are a floor, not a boundary. A surface with a legal basis to state, a cross-border transfer to document, or a classification level under ASVS 14.1.1 records those too; nothing here forbids a richer entry. Recorded because a field list is read as exhaustive by default, and the resulting record is then defended as complete on the grounds that it has everything the rule asked for.

⛔ **REJECTED: naming the standing recipients in the statement.** An earlier draft closed the recipients clause with "— model providers and analytics included". The examples are right and they are in the body above, but a point-in-time list of the destinations that matter today, written into an item that installs into arbitrary repositories, asserts state that goes stale with no error — the same fault as naming projects. The property in the statement ("every party the data reaches beyond this surface") already covers a destination nobody has thought of, which a list cannot.

⛔ **REJECTED: a privacy policy or a user-facing notice as the record.** Different artifact, different audience, different obligation — a notice discharges transparency (GDPR Art. 13/14) and is written for the data subject. This record is written for whoever is deciding whether a category is necessary, and its granularity is the stored field. A notice satisfies neither the granularity nor the retention test. Recorded because a project that has a privacy page reads this obligation as already met.

⛔ **This item is unenforced prose and says so on its face.** No mechanism detects a surface that gains a data field with no entry, so `P-GuaranteeByMechanism` is not satisfied here and no trip-wire is named — per `P-Defer` DF1, naming an event nothing watches for would read as handled and silently no-op. The honest options are a check that fails when a schema gains a field with no matching entry (which needs a per-stack parser) or the label this paragraph carries. Not a deferral; a stated gap.

⚠ **OPEN — where the record lives is not settled, and this item does not turn on it.** Canon currently carries two homes for a project's decision records: the project's own repository, which `D-ProjectIsARepo` entails once a project *is* a repo, and an external substrate that holds a record until it is pulled into a project, which that record's own Alternatives Considered names as a live arrangement. `P-PerRepoFirst` records the same question open from the other end. The obligation above is therefore stated as a **timing** test — the entry lands in the same change as the collection — rather than a location one, which is checkable in a diff under either home. Where the record goes once the home question is ruled is a repointing, not a re-authoring.

⚠ **OPEN — a second anchor to V-Honesty was considered and not taken.** A record whose purpose field is never checked against what the code actually collects fails as a claim rather than as minimisation, which is Honesty's territory. The anchor is not taken because this item carries no drift-verification clause, and an anchor with no clause behind it is an edge asserting a relationship the text does not make. Adding the clause and the anchor together is a maintainer call.

**Anti-example.** A telemetry payload extended with a new identifier because it was useful for debugging, with the purpose never written down — six months later nobody can say whether it is still needed, and the honest answer to "is this minimal?" is that the question cannot be asked. A record listing "user data" as one entry, which no diff can be checked against. Prompts and file contents forwarded to a third-party model API with no recipients entry, because the model API was experienced as part of the tool rather than as somewhere the data goes.
