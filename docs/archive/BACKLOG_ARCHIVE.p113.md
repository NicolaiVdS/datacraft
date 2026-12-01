# BACKLOG_ARCHIVE.p113.md — Shard (Phase 113, append-only)

> Created 2026-12-01T00:49 — home for item blocks archived in the context of Phase 113 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 113. Header is write-once — never edited.

---

### [x] F21 — Inline fix: the writer handoff dropped the page-0 facts and broke compact after writes — 🟢
- **Location:** `crates/datacraft-jet/src/port_adapter/writes.rs` (`with_writer`), `crates/datacraft-jet/src/jet/reader.rs` (`from_decrypted`)
- **Problem:** every writer handoff rebuilt the session reader through `from_decrypted`, which sets `header_info: None`; `CompactDatabase` on the same session after any committed row write then refused with "the source's protection state could not be read — compact refuses rather than guessing". The 113.2 deep compact contract found it because it compacts after 1,600 inserts without reopening.
- **Fix:** `from_decrypted_keeping` carries the source `HeaderInfo` through the handoff; `with_writer` captures it before the writer runs.
- **Found:** 113.2 deep-shape contract, 2026-12-01.
- **Done:** fixed in `bf33608` (from_decrypted_keeping carries the page-0 facts through the writer handoff)

---

### [x] M140 — The index B-tree grows a third level — compact of ≈97k-row indexed tables refuses precisely (bench 106.6) — 🟡
- **Location:** `crates/datacraft-jet/src/jet/writer_indexes/split.rs` (`split_leaf_under_interior` refuses), `crates/datacraft-jet/src/jet/index_pages/interior.rs` (encode refuses overfull), `crates/datacraft-jet/src/port_adapter/compact.rs` (the rebuild path hits it).
- **Problem:** the index B-tree is two-level by the 106 scope (root interior over leaves). At a 4096 page an interior holds ≈241 entries of 13 bytes, a leaf ≈401 entries of 9 bytes — so an indexed column refuses precisely at ≈97k rows ("the index interior needs N bytes but its entry area holds M — the caller splits, never truncates"). The family-A bench hit it first: `cli-compact` of the 100k narrow fixture fails while rebuilding the `id`/`idx` trees (dao-oracle bench 2026-11-29). The real engine chains interiors (2411→2410 observed on the research trees).
- **Decision (2026-11-29, human decision):** the interior split — the tree generalizes to N levels; separators propagate upward and a new root forms on demand. The bulk index build was evaluated and NOT chosen (it would leave the incremental insert path capped or need the split anyway); it stays a possible later compact-rebuild optimization, out of this scope. Three levels cover ≈23M rows (241² × 401), so one generalized level closes the ceiling practically for good; multi-level interiors are the observed engine format and the decode side already walks them (`index_pages::walk_leaves`).
- **Needed:** the generalized split with the oracle cross-check on the deep shapes and the acceptance gate re-run (indexed inserts past the capacity, compact of the ≈100k bench fixture, drops freeing every level).
- **Steps:** 113.1 generalized split (writer), 113.2 deep-shape contracts (inserts/compact/restore/drops + oracle), 113.3 bench re-measure, FORMAT-JET record, phase gate.
- **Found:** phase 106.6 benchmark re-measurement (2026-11-29).
- **Done:** phase 113 — 113.1 6072eda, 113.2 bf33608, 113.3 37c226e; the 100k indexed compact is engine-accepted (open-test, SELECT COUNT(*) = 100 000, three-level tree) and the bulk-build decision is recorded in L66

## ✅ Done Index

> One-liner per completed item (details above).

- F21 — Inline fix: the writer handoff dropped the page-0 facts and broke compact after writes — done (fixed in `bf33608` (from_decrypted_keeping carries the page-0 facts through the writer handoff))
- M140 — The index B-tree grows a third level — compact of ≈97k-row indexed tables refuses precisely (bench 106.6) — done (phase 113 — 113.1 6072eda, 113.2 bf33608, 113.3 37c226e; the 100k indexed compact is engine-accepted (open-test, SELECT COUNT(*) = 100 000, three-level tree) and the bulk-build decision is recorded in L66)
