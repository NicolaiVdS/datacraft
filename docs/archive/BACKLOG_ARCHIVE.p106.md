# BACKLOG_ARCHIVE.p106.md — Shard (Phase 106, append-only)

> Created 2026-11-29T00:47 — home for item blocks archived in the context of Phase 106 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 106. Header is write-once — never edited.

---

### [x] M139 — Physical Jet index B-tree pages are not written or read (roadmap §6, M15 remainder — phase 106) — 🟡
- **Location:** `crates/datacraft-jet/src/jet/` (a new index-page decoder + writer emission), `crates/datacraft-jet/src/port_adapter/` (index maintenance hooks), `docs/FORMAT-JET.md` (the research record), `tools/dao-oracle/` + `docs/BENCHMARKS.md` (re-measurement).
- **Problem:** Roadmap §6/M15's deferred remainder: the writer emits TDEF index descriptors and enforces uniqueness, but writes no physical index B-tree pages — Access may rebuild them on open (the documented manual gate), the §13(b) cascade ladder names this work its prerequisite, and the §18 benchmark shows the cost (indexed filter 173 ms vs. our 2,377 ms at 1M; indexed batch inserts refuse on multi-page roots).
- **Approach:** Phase 106 (released): research the page structure from the pinned real-Access fixtures (clean-room: public spec level + own observation only), then decode read-only (106.2), emit on creation (106.3), maintain on insert/update/delete (106.4), free/rebuild on drops with the oracle cross-check (106.5), and re-measure the §18 points (106.6).
- **Acceptance:** A database DataCraft creates or writes carries index B-tree pages real Access accepts without a rebuild prompt (the phase-49-style checklist); the reader decodes the pinned fixtures' pages; the §18 indexed points improve or the honest gap narrows with numbers; every step carries its tests.
- **Done:** commit ea31fbb: phases 106.1-106.5 delivered (decode, walk, root emission, incremental maintenance, drops); the dao-oracle differential resolved - the engine accepts DataCraft-written trees end to end, usage/leaf/data pages byte-identical at the 250-row shape.

## ✅ Done Index

> One-liner per completed item (details above).

- M139 — Physical Jet index B-tree pages are not written or read (roadmap §6, M15 remainder — phase 106) — done (commit ea31fbb: phases 106.1-106.5 delivered (decode, walk, root emission, incremental maintenance, drops); the dao-oracle differential resolved - the engine accepts DataCraft-written trees end to end, usage/leaf/data pages byte-identical at the 250-row shape.)
