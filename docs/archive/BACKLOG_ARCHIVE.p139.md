# BACKLOG_ARCHIVE.p139.md — Shard (Phase 139, append-only)

> Created 2026-12-06T05:23 — home for item blocks archived in the context of Phase 139 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 139. Header is write-once — never edited.

---

### [x] M161 — Use physical Jet/ACE index B-trees on filter and join query paths — 🟡
- **Location:** `crates/datacraft-jet/src/jet/indexes.rs`, `crates/datacraft-jet/src/port_adapter/`, `crates/datacraft-core/src/port.rs`, `crates/datacraft-query/src/native_exec/`, `docs/BENCHMARKS.md`.
- **Problem:** Phases 106 and 113 delivered multi-level physical Jet/ACE index B-trees, yet query evaluation (`native_exec` and shadow SQL) still materializes entire tables before filtering or joining. Measured in `docs/BENCHMARKS.md`: 1M-row indexed filter is 2,377 ms vs. 173 ms in DAO (~14x slower), and 1M-row join is 1,419 ms vs. 2.2 ms in DAO (~650x slower).
- **Approach:** Add an index-assisted lookup seam (equality/range lookup returning matching rows on indexed Jet/ACE columns) with fallback to full scan when no index matches; wire it into `native_exec` equality filters/joins and datasheet single-column equality filters; re-measure via `tools/dao-oracle/bench.ps1`.
- **Acceptance:** Indexed equality filter and join queries on Jet4/ACE read only matching index/data pages instead of full-scanning; oracle and equivalence tests match full-scan results (including NULLs, duplicates, and case-insensitive collations); `docs/BENCHMARKS.md` records the updated 10k/100k/1M filter and join timings.
- **Found:** Repository review 2026-12-05 (from `docs/BENCHMARKS.md`).
- **Done:** index seam plus equality/range reader, datasheet, native-query and shadow-SQL wiring with scan-equivalence tests (8bfda19, 35882da)

---

### [x] L66 — Compact rebuild gains a sort-based bulk index build once the multilevel encoder exists (decision point: 113.3 bench) — 🟢
- **Location:** the compact rebuild path (`crates/datacraft-jet/src/port_adapter/compact.rs` — per-row `restore_row` through the B-tree), the index writer (`crates/datacraft-jet/src/jet/writer_indexes/`), the bench harness (`tools/dao-oracle/bench.ps1`, `docs/BENCHMARKS.md`).
- **Idea:** compact rebuilds indexes row by row (~0.4–2k rows/s measured, bench 106.6). Once phase 113 delivers the multilevel interior encoder, a sort-based bulk build inside compact becomes cheap: compact already holds every row in memory — sort the `(key, row reference)` pairs per indexed column once and emit the leaves bottom-up at ~100 % fill, interiors in one pass. Smaller trees also speed the verification read-back. A related smaller lever on the incremental path: a sequential-append fast path for monotonic keys (the AutoNumber case) appends to the rightmost leaf without the root-to-leaf descent.
- **Decision point:** the 113.3 bench re-measurement — it measures compact past the old ≈97k ceiling with the generalized split. If compact remains the measured bottleneck there, package the bulk build as its own step (the human's 2026-11-29 M140 decision chose the interior split and explicitly deferred this optimization to exactly this point).
- **113.3 measurement (2026-12-01):** the 100k compact now succeeds (15 495.74 ms, release, one run; engine `open-test` OK, `SELECT COUNT(*)` = 100 000 through a three-level tree) — the ceiling is gone, so the deferred decision is no longer forced by a refusal. Compact stays ~100× slower than DAO at this size (151 ms), but the cost is the whole verified row re-encode, not a measured index-rebuild share; the bulk build stays a possible optimization (not activated without a profile).
- **139.3 delivered (2026-12-06):** the first sorted rebuild (defer per-row maintenance, then re-insert all entries in key order) measured 31 673.74 ms at 100k against the 15 495.74 ms incremental path — a regression, reverted in `eb379a0`. The bottom-up build emits leaves and interiors directly from the collected rows and measures **2 406.89 ms** at 100k (6.4× faster, engine-accepted); the 1M compact is refused by the usage-map window (H65), so `BULK_INDEX_ROWS_MAX = 200 000` keeps larger tables on the incremental path. See `docs/BENCHMARKS.md` 139.4.
- **Acceptance:** not frozen until the 113.3 numbers exist. Minimum bar once activated: compact's index rebuild runs through the sorted bulk path, the fresh file still verifies fully (the 95.2 contract untouched), deterministic writes, the oracle accepts the built trees.
- **Found:** the M140 option discussion, 2026-11-29 (post-packaging of phase 113).
- **Done:** bottom-up bulk index build delivered, 100k compact 2 406.89 ms; 1M capped by the usage-map window (H65)

## ✅ Done Index

> One-liner per completed item (details above).

- M161 — Use physical Jet/ACE index B-trees on filter and join query paths — done (index seam plus equality/range reader, datasheet, native-query and shadow-SQL wiring with scan-equivalence tests (8bfda19, 35882da))
- L66 — Compact rebuild gains a sort-based bulk index build once the multilevel encoder exists (decision point: 113.3 bench) — done (bottom-up bulk index build delivered, 100k compact 2 406.89 ms; 1M capped by the usage-map window (H65))
