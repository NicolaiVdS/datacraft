# BACKLOG_ARCHIVE.p137.md — Shard (Phase 137, append-only)

> Created 2026-12-06T01:32 — home for item blocks archived in the context of Phase 137 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 137. Header is write-once — never edited.

---

### [x] M160 — Split StoragePort god-trait (42 methods) into cohesive capability sub-traits before datacraft-pg — 🟡
- **Location:** `crates/datacraft-core/src/port.rs` (`StoragePort`, 42 methods, 477 lines), `crates/datacraft-core/src/port_mock/`, `crates/datacraft-jet/src/port_adapter/`, `crates/datacraft-sqlite/src/`, `crates/datacraft-csv/src/`, `crates/datacraft-xlsx/src/`, `crates/datacraft-storage/src/detecting.rs`.
- **Problem:** `StoragePort` has accumulated 42 methods spanning catalog reads, row reads, row writes, DDL/schema alteration, indexes, relationships, native SQL, passwords, compaction, salvage, and health introspection. Every new driver (starting with Phase 111 `datacraft-pg`) inherits this monolithic trait surface.
- **Approach:** Record an ADR addendum in `docs/ARCHITECTURE.md` and split `StoragePort` into cohesive capability sub-traits or optional trait accessors (e.g., core catalog/read port plus write, schema, maintenance, and native-SQL surfaces), preserving `DriverCapabilities` honesty and zero behavioral regressions.
- **Acceptance:** ADR addendum recorded; `StoragePort` decomposed and every existing driver (`jet`, `sqlite`, `csv`, `xlsx`, `detecting`, `mock`) migrated; `port_contract`, `port_contract_parity`, and the canonical verification set stay green; ready as the base for Phase 111.
- **Found:** Repository review 2026-12-05.
- **Done:** seven capability sub-traits with every driver migrated and the read-only composition contract green (a7fe2d0, 902bf99)

---

### [x] L78 — Consolidate flat datacraft-core root modules (51 files) and evaluate nested Command/Event sub-enums — 🟢
- **Location:** `crates/datacraft-core/src/lib.rs` (51 flat root modules), `crates/datacraft-core/src/command/command_enum.rs` (85 variants), `crates/datacraft-core/src/event.rs` (73 variants), `crates/datacraft-core/src/core.rs` (499 lines).
- **Problem:** 51 modules sit flat in `datacraft-core/src/` (e.g., `report`, `report_aggregates`, `report_bands`, `report_preview`, `reports`; `vba`, `vba_analysis`, `vba_dispatch`), while `Command` (85 variants) and `Event` (73 variants) grew additively with fewer than 1% refactor commits across 135 phases.
- **Approach:** Group related internal modules into cohesive submodules with re-exports preserving public paths where needed; record a scope decision on whether wire-compatible sub-enums (following `DesignCommand`) should group `Command`/`Event` families or remain flat for JSON-RPC stability.
- **Acceptance:** Related report/vba/view/table modules grouped cleanly; `core.rs` comfortably below 450 lines; JSON-RPC wire compatibility pinned by CLI/MCP E2E suites; canonical verification set green.
- **Found:** Repository review 2026-12-05.
- **Done:** report/vba groups under reporting/ and vba/ with root re-exports; core.rs 499 -> 289 via core/dispatch.rs (3176b94, 902bf99)

## ✅ Done Index

> One-liner per completed item (details above).

- M160 — Split StoragePort god-trait (42 methods) into cohesive capability sub-traits before datacraft-pg — done (seven capability sub-traits with every driver migrated and the read-only composition contract green (a7fe2d0, 902bf99))
- L78 — Consolidate flat datacraft-core root modules (51 files) and evaluate nested Command/Event sub-enums — done (report/vba groups under reporting/ and vba/ with root re-exports; core.rs 499 -> 289 via core/dispatch.rs (3176b94, 902bf99))
