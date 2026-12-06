# PROGRESS_ARCHIVE.p147.md — Shard (Phase 147, append-only)

> Created 2026-12-06T21:27 — home for the detail block of Phase 147 on completion.
> Contains: Phase 147 — Core module consolidation and UI coverage guard (L83). Header is write-once — never edited.

---

### Phase 147 — Core module consolidation and UI coverage guard (L83)

**Scope (Steps):**

- **147.1 Group the remaining flat datacraft-core root modules into cohesive subdirectories with preserved re-exports (L83)**
- **147.2 Move non-rendering stateful UI helpers into covered core and re-audit the UI coverage exception (L83)**
- **147.3 Documentation, docs_validate, canonical verification set and phase gate (L83)**
**Verification:** The flat datacraft-core root dropped from 45 to 24 .rs files: twelve per-concern packages became mod.rs (command, core, database, export, forms, import, port, port_mock, referential, ribbon, snapshot, undo) and availability/keys/palette/present, field_expressions/filter_builder and fk_nav/row_edit/table_view moved under presentation/, text/ and data/ with crate-root re-exports; the five files pushed over 500 lines by phases 141-145 were split (index_lookup/range.rs, writer/map_rows.rs, detecting/rows.rs, app/construct.rs, app/form_edit/custom.rs); the UI coverage-exception re-audit found no new non-rendering logic; canonical set green (fmt, clippy, rustdoc, workspace tests, file-size gate, docs_validate) and coverage 70 888/73 369 = 96.618 %.
