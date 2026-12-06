# PROGRESS_ARCHIVE.p140.md — Shard (Phase 140, append-only)

> Created 2026-12-06T15:53 — home for the detail block of Phase 140 on completion.
> Contains: Phase 140 — Compact performance and 1M support. Header is write-once — never edited.

---

### Phase 140 — Compact performance and 1M support

**Scope (Steps):**

- **140.1 Usage-map windowing for large tables: bounded map rows / start_page shift, unit tests, lift BULK_INDEX_ROWS_MAX (H65)**
- **140.2 1M compact completion: engine acceptance, post-compact SELECT equivalence and the 1M benchmark cell (H65)**
- **140.3 Scope decision and ADR addendum: page-image compact mode, streaming and the verification rule (M162)**
- **140.4 Record-image compact path: unchanged live images, bulk page output, indexes from indexed column images only (M162)**
- **140.5 10k/100k/1M re-measurement, docs/BENCHMARKS.md, canonical verification set and phase gate (H65, M162)**
**Verification:** Usage-map rows relocate onto their own page and the bulk cap is gone (140.1, H65); the 1M compact completes at 3 855.85 ms vs DAO 1 504.42 ms (2.6x; 10k 64.01 ms = 3.1x, 100k 375.90 ms = 2.7x) and the DAO oracle accepts the 100k/1M outputs (COUNT(*) 100 000/1 000 000, WHERE idx = 42 1 000/10 000) and re-compacts both (140.2); ADR-10 records the value-image/page-bulk scope, the usage-map ceiling (M165) and the full-compare verification rule (140.3); compact writes rows page-bulk and packs index pages in one pass (140.4); docs/BENCHMARKS, COMPATIBILITY, FEATURES and FORMAT-JET updated; canonical set green incl. 96.727 % line coverage. Commits 664ac41, 7d1d40e, cd16fc7, d17834a.
