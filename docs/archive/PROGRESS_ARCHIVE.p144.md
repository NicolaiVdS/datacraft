# PROGRESS_ARCHIVE.p144.md — Shard (Phase 144, append-only)

> Created 2026-12-06T20:29 — home for the detail block of Phase 144 on completion.
> Contains: Phase 144 — Index descent and probe joins (M164). Header is write-once — never edited.

---

### Phase 144 — Index descent and probe joins (M164)

**Scope (Steps):**

- **144.1 Decode the engine's short interior entry form and descend index trees for equality/range lookups (M164)**
- **144.2 Probe equality joins through the index in native_exec instead of materializing both sides (M164)**
- **144.3 Re-measure 10k/100k/1M filter and join, update docs/BENCHMARKS.md and phase gate (M164)**
**Verification:** The engine's prefix-compressed index entries expand to full keys before comparison (a 1M datasheet lookup had returned 29 of 10 000 rows), the lookup descends the tree via each child's first full key and scans the leaf chain only from there, live-row indices resolve in one data-page pass (the per-pointer rescan was O(entries x pages)), the DetectingPort composite forwards lookup_index/lookup_range/read_matching_rows/read_range_rows, and simple native criteria ranges narrow the driving table through the index; 10k/100k/1M filter 4.14/13.22/28.31 ms and join 3.72/3.24/9.27 ms (DAO 1.17/7.44/109.96 and 1.31/1.51/1.45); result counts verified (idx = 42 -> 10 000, QJoin -> 100); jet/core/storage suites green.
