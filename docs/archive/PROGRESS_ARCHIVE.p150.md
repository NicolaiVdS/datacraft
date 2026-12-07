# PROGRESS_ARCHIVE.p150.md — Shard (Phase 150, append-only)

> Created 2026-12-08T00:15 — home for the detail block of Phase 150 on completion.
> Contains: Phase 150 — Relational-database brief gaps (H71, M177–M179, L88). Header is write-once — never edited.

---

### Phase 150 — Relational-database brief gaps (H71, M177–M179, L88)

**Scope (Steps):**

- **150.1 H71: table-level primary-key model — core types, sidecar persistence, Jet logical-index flag, SQLite PRAGMA/CREATE TABLE, conversion and compact (RED contracts)**
- **150.2 H71: designer property/index picker and relationships canvas surface plus the DAO re-read acceptance**
- **150.3 M177: query record sources for forms and reports — resolve, bind and read-only runtime**
- **150.4 M179: QBE-to-SQL renderer and the read-only SQL view in the query window**
- **150.5 M178: print seam decision record — platform port versus crate, no code**
- **150.6 M178: report print path over the paginated page model with UI, wire parity and docs rows**
- **150.7 L88: expenses starter template with the categories lookup and referential integrity**
- **150.8 Documentation, canonical verification set and phase gate**
**Verification:** cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, RUSTDOCFLAGS=-D warnings cargo doc --workspace --all-features --no-deps, cargo test --workspace and scripts/coverage-local.ps1 (96.48 % line coverage) green; the file-size gate holds; the DAO oracle reports TABLE: People PK: id on a DataCraft-written Jet4 file (checkpoint: 13e30cc)
