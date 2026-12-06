# PROGRESS_ARCHIVE.p137.md — Shard (Phase 137, append-only)

> Created 2026-12-06T01:32 — home for the detail block of Phase 137 on completion.
> Contains: Phase 137 — Core and StoragePort consolidation. Header is write-once — never edited.

---

### Phase 137 — Core and StoragePort consolidation

**Scope (Steps):**

- **137.1 Scope and ADR decision: StoragePort capability sub-trait split and Command/Event grouping (M160, L78)**
- **137.2 Split StoragePort into cohesive sub-traits and migrate all drivers (jet, sqlite, csv, xlsx, storage, mock) (M160)**
- **137.3 Consolidate flat datacraft-core root modules and bring core.rs comfortably below the file-size gate (L78, L30)**
- **137.4 Cross-driver contract parity, canonical verification set, docs and phase gate**
**Verification:** StoragePort split into seven capability sub-traits with every driver migrated and a read-only composition contract; report/vba modules grouped with root re-exports; core.rs 499 -> 289 via core/dispatch.rs; cargo fmt/clippy -D warnings/rustdoc -D warnings/test --workspace and the file-size gate green; coverage-local 69 262/71 497 = 96.874 %; JSON-RPC shape pinned by the CLI/MCP suites; docs_validate clean. (checkpoint: 902bf99)
