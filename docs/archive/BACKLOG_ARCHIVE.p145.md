# BACKLOG_ARCHIVE.p145.md — Shard (Phase 145, append-only)

> Created 2026-12-06T20:50 — home for item blocks archived in the context of Phase 145 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 145. Header is write-once — never edited.

---

### [x] M165 — Usage maps beyond one page: start_page window shift for tables past the single-record bitmap ceiling — 🟡
- **Location:** `crates/datacraft-jet/src/jet/usage_map.rs`, the relocation helpers in `writer.rs` / `writer_tables.rs` / `writer_indexes.rs`, and `docs/FORMAT-JET.md` ("Grown map rows relocate").
- **Problem:** Step 140.1 (H65) keeps a grown usage-map row on its own page and retains the full `start_page = 0` history, which bounds one map at a 4 KB page record — about 3.6 KB of bitmap, roughly 29 000 pages (~118 MB) per table or index map. A table past that still fails with a full map page, while Access itself shifts `start_page` (fixture: 752) and drops the pages below the window.
- **Approach:** When a relocated row no longer fits, shift `start_page` to the first page above the dropped bits and rebuild the bitmap from the still-relevant range: for the used map the dropped pages stay implicitly allocated, for the free map they must be treated as not free (dropped ≠ reusable). Patch the same TDEF dwords, keep the bitmap page-sized, and extend the writer tests with a synthetic table above 29k pages.
- **Acceptance:** A table with more than 29 000 pages compacts and the DAO oracle accepts it (`open-test`, `COUNT(*)`, an indexed lookup); the drop/scan semantics against the shifted window are pinned by tests; `docs/FORMAT-JET.md` records the observed Access window rule and the writer's policy.
- **Found:** Phase 140 step 140.1 (H65 follow-up), 2026-12-06.
- **Packaged:** phase 145 (2026-12-06).
- **Done:** phase 145 (2026-12-06): sliding start_page window (used/free polarity, page-1 shared global map), index maps start at their first index page; 33k-page writer tests and the DAO 2.6M fixture (33,373 pages) compact + oracle COUNT 2 600 000.

---

### [x] H66 — Compact past ~32k pages zeroes a late table's usage page (2.6M-row benchmark) — 🟠
- **Location:** `crates/datacraft-jet/src/jet/writer_tables.rs` (`create_table_with`, `append_map_row`), `writer.rs` (`append_page`, the global-map shift), `writer_indexes.rs` (`mark_index_page`).
- **Problem:** With the phase-145 window shift, compacting the DAO-written 2.6M-row benchmark (33,373 pages) stops when a late table's usage page reads as type `0x00` in `table_used_map` during its first bulk insert (`map page 34913 is not a data page`, TDEF 34,912, index map row 2 points at 34,913). Without the shift the same run stops earlier at `map page 28404 is full`, so the shift lets the build proceed and exposes a separate late-allocation ordering bug at page numbers past 32,768. The 1M class (12.5k pages) and the 33,000-page writer-only test pass; the >29k-page engine acceptance is blocked by this.
- **Approach:** trace the create_table -> ensure_physical_index_roots -> append_map_row ordering once page numbers exceed `0x8000` (u16 boundary): pin `page_count` against the real file length at every append, add a writer-level test that forces a late usage page and an index map row on it, then run the 2.6M compact and the DAO oracle.
- **Acceptance:** the 2.6M-row benchmark compacts, `oracle.ps1 open-test` accepts it and `COUNT(*)` = 2 600 000; no usage page reads as type 0; the shift tests stay green.
- **Found:** Phase 145.2, 2026-12-06.
- **Done:** phase 145.3 (2026-12-06): a late table's index usage map grew to the table's whole page count (4,129-byte row on a shared usage page); the map now starts a 64-byte window at its first index page. Reproduced by the late indexed-table test; the 2.6M fixture passes.

---

### [x] L83 — Continue consolidating flat datacraft-core root modules (45 files) and guard datacraft-ui coverage drift — 🟢
- **Location:** `crates/datacraft-core/src/lib.rs` (45 flat root `.rs` files, 11,203 lines), `crates/datacraft-ui/src/` (29,491 lines, +484 lines since phase 135, excluded from `llvm-cov` per `docs/TESTING.md` §3 #1).
- **Problem:** Phase 137 grouped only the report and VBA modules out of the `datacraft-core` root (51 -> 45 flat files), while `crates/datacraft-ui/src/` grew net larger across phases 135–138 (29,007 -> 29,491 lines) and remains the largest workspace crate excluded from line coverage.
- **Approach:** Group remaining related `datacraft-core` root modules into cohesive subdirectories (preserving public re-exports where needed) and re-audit stateful UI helpers at the PLAYBOOK §8 checkpoints so non-rendering logic continues moving into covered `datacraft-core`.
- **Acceptance:** Flat root `.rs` file count in `crates/datacraft-core/src/` drops below 25 without breaking public paths; `docs/TESTING.md` §3 #1 stays accurate; canonical verification set green.
- **Found:** Post-phase-139 repository review 2026-12-06.
- **Packaged:** phase 147 (2026-12-06).
- **Done:** phase 147 (2026-12-06): core root 45 -> 24 flat files with preserved re-exports; the 500-line overruns split; UI exception re-audited; coverage 96.618 %.

## ✅ Done Index

> One-liner per completed item (details above).

- M165 — Usage maps beyond one page: start_page window shift for tables past the single-record bitmap ceiling — done (phase 145 (2026-12-06): sliding start_page window (used/free polarity, page-1 shared global map), index maps start at their first index page; 33k-page writer tests and the DAO 2.6M fixture (33,373 pages) compact + oracle COUNT 2 600 000.)
- H66 — Compact past ~32k pages zeroes a late table's usage page (2.6M-row benchmark) — done (phase 145.3 (2026-12-06): a late table's index usage map grew to the table's whole page count (4,129-byte row on a shared usage page); the map now starts a 64-byte window at its first index page. Reproduced by the late indexed-table test; the 2.6M fixture passes.)
- L83 — Continue consolidating flat datacraft-core root modules (45 files) and guard datacraft-ui coverage drift — done (phase 147 (2026-12-06): core root 45 -> 24 flat files with preserved re-exports; the 500-line overruns split; UI exception re-audited; coverage 96.618 %.)
