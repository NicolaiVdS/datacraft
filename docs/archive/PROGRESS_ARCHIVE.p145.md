# PROGRESS_ARCHIVE.p145.md — Shard (Phase 145, append-only)

> Created 2026-12-06T20:50 — home for the detail block of Phase 145 on completion.
> Contains: Phase 145 — Usage-map window beyond one page (M165). Header is write-once — never edited.

---

### Phase 145 — Usage-map window beyond one page (M165)

**Scope (Steps):**

- **145.1 Shift start_page when a relocated usage-map row exceeds one page and pin the polarity rules in tests (M165)**
- **145.2 Engine acceptance above 29k pages, docs/FORMAT-JET.md, canonical set and phase gate (M165)**
- **145.3 Fix the late usage-page allocation past 32k pages and finish the 2.6M-row engine acceptance (H66, M165)**
**Verification:** Usage-map rows keep a sliding start_page window past one page (whole low bytes drop; used-map pages below the window stay implicitly allocated, free-map drops never claim room), the page-1 global map reserves the usage table's own rows, and a new index usage map starts at its first index page instead of the table's whole page count (H66); the 33,000-page writer test and the late indexed-table test pin the shift, and the DAO 2.6M-row fixture (33,373 pages) compacts in 10.31 s with the oracle accepting it and COUNT(*) = 2 600 000.
