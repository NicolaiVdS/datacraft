# PROGRESS_ARCHIVE.p128.md — Shard (Phase 128, append-only)

> Created 2026-12-05T01:41 — home for the detail block of Phase 128 on completion.
> Contains: Phase 128 — Relationship canvas (L65, GitHub #1). Header is write-once — never edited.

---

### Phase 128 — Relationship canvas (L65, GitHub #1)

**Scope (Steps):**

- **128.1 Scope decision: read-only schema diagram versus editable canvas; recorded in roadmap and backlog, no code (L65)**
- **128.2 Minimum diagram: fields, key markers, crow's-foot cardinality, zoom/pan; layout math in core, paint stays glue (L65)**
- **128.3 Canvas editing: drag and persisted layout per database, create/delete through the existing relationship commands (only when 128.1 accepts editing) (L65)**
- **128.4 Documentation and phase gate (L65)**
**Verification:** editable ER canvas: field boxes with PK/FK and crow's-foot cardinality (one-to-one on a unique child index), 50-200% zoom, both-axis scroll, drag positions persisted per database in ui.json, box selection pre-fills the create form, edge context delete; core layout/hit-test tests plus 4 canvas kittest pins; fmt/clippy/rustdoc and the full workspace suite green (checkpoint: 825ec8e)
