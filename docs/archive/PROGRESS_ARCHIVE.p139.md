# PROGRESS_ARCHIVE.p139.md — Shard (Phase 139, append-only)

> Created 2026-12-06T05:23 — home for the detail block of Phase 139 on completion.
> Contains: Phase 139 — Jet/ACE index-accelerated queries and bulk compact. Header is write-once — never edited.

---

### Phase 139 — Jet/ACE index-accelerated queries and bulk compact

**Scope (Steps):**

- **139.1 Design index-lookup seam on StoragePort and datacraft-jet B-tree equality/range reader with full-scan equivalence tests (M161)**
- **139.2 Wire index-assisted lookups into native_exec equality filters/joins and datasheet single-column filters (M161)**
- **139.3 Implement sort-based bulk index build inside Jet4/ACE compact (L66)**
- **139.4 Re-measure tools/dao-oracle/bench.ps1 (10k/100k/1M filter, join, compact), update docs/BENCHMARKS.md and phase gate (M161, L66)**
**Verification:** 10k/100k/1M filter and join measured (N=10); the bottom-up compact build reaches 2 406.89 ms at 100k (6.4x faster than incremental, engine-accepted, post-compact SELECT matches); the 1M compact is refused by the usage-map window (H65) and the bulk path is capped at 200k rows; index equality/range, datasheet, native-query and shadow-SQL wiring carry equivalence tests; canonical set green (fmt, clippy -D warnings, rustdoc -D warnings, workspace tests, file-size, docs_validate) and coverage 70 113/72 570 = 96.614 %. (checkpoint: 35882da)
