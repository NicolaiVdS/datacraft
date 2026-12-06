# BACKLOG_ARCHIVE.p141.md — Shard (Phase 141, append-only)

> Created 2026-12-06T15:54 — home for item blocks archived in the context of Phase 141 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 141. Header is write-once — never edited.

---

### [x] H65 — Compact refuses a 1M indexed Jet4 database: the index usage-map row set overflows its window — 🟠
- **Location:** `crates/datacraft-jet/src/jet/writer_indexes.rs` (`mark_index_page` / usage-map row growth), `crates/datacraft-jet/src/port_adapter/compact.rs`, `tools/dao-oracle/bench.ps1` (`cli-compact`).
- **Problem:** `CompactDatabase` on the generated 1M-row indexed Jet4 benchmark file fails precisely: `corrupt database at usage map: map page 20 is full: the row set needs bytes below the offset table` (and the sibling `map page 20 is not a data page` when the bulk path runs). The 100k class compacts (2.4 s with the bottom-up build), so the limit is the per-table usage-map window as the index page count (≈2,500 pages at 1M) crosses it. The DAO engine compacts the same file in ~1.5 s.
- **Approach:** grow the index usage row set across windows (allocate a second map row/page and continue the page bitmap there) instead of refusing when the current row set is full; then lift the compact bulk-path row threshold (`BULK_INDEX_ROWS_MAX = 200_000`) and re-run `cli-compact` at 1M.
- **Acceptance:** `CliCompact` on the 1M benchmark file succeeds, the engine accepts the result (`oracle.ps1 open-test`), a post-compact `SELECT ... WHERE idx = 42` returns the same rows as the source, and `docs/BENCHMARKS.md` carries the 1M compact cell.
- **Found:** phase 139 step 139.4 (2026-12-06), during the 1M re-measurement.
- **Done:** phase 140 (664ac41, cd16fc7): grown map rows relocate onto their own page; the 1M compact completes at 3 855.85 ms vs DAO 1 504.42 ms and the DAO oracle accepts and re-compacts the output. Ceiling above ~29k pages/map filed as M165.

---

### [x] M162 — Page-image compact for Jet4/ACE: copy record images instead of decode/re-encode — 🟡
- **Location:** `crates/datacraft-jet/src/port_adapter/compact.rs` (the `read_rows` → `to_storage_values_for_restore` → `insert_row` loop and the full `verify()` read-back), `crates/datacraft-core/src/port/rows.rs` (`RowReadPort` exposes domain values only), `crates/datacraft-jet/src/jet/data_page.rs`, `crates/datacraft-jet/src/jet/writer_indexes/bulk.rs`, `tools/dao-oracle/bench.ps1` (`cli-compact`), `docs/BENCHMARKS.md`.
- **Problem:** Compact is 17× slower than DAO after the bottom-up index build (`docs/BENCHMARKS.md` 139.4: 100k 2 406.89 ms vs 141.26 ms; incremental was ~110×) and the 1M class additionally refuses on the usage-map window (H65). The gap is architectural, not micro-optimization: compact decodes every row into `Vec<FieldValue>`, re-encodes it through `StorageValue`, allocates per row, updates the free/usage maps per row and then reads the whole fresh file back for an exact row compare; DAO copies/compacts record images and pages and trusts its writer. The domain-value port boundary is right for normal reads/writes but is the wrong mode for a physical rewrite that changes no value.
- **Approach:** Add a page-image compact mode for Jet4/ACE (ADR addendum, not a port-wide change): stream source data pages, copy live record images unchanged while dropping deleted slots and repacking offsets, write pages in bulk instead of `append_row_to_page` per row, and rebuild indexes from only the indexed column bytes of each image (reuse the 139.3 bottom-up tree emitter). Keep the existing domain-level compact as the correctness reference/fallback. Decide the verification rule explicitly: cheap invariants (page counts, per-table record counts, index root reachability) plus optional `--verify` for the full row compare, so the default path does not pay a second full decode. H65 (windowed usage maps) is a prerequisite for the 1M class and can be implemented first; the page-image mode must still honour the existing atomic staging/swap and deterministic-write rules.
- **Acceptance:** 100k and 1M compact succeed; `oracle.ps1 open-test` accepts both; a post-compact `SELECT ... WHERE idx = 42` and a full row comparison against the source match (as an explicit verification run); `docs/BENCHMARKS.md` records the new 10k/100k/1M compact cells with a stated target corridor of ≤ 3–5× DAO (not parity); the domain-level compact stays available as the reference implementation with its tests green.
- **Found:** phase 139 step 139.4 benchmark discussion (2026-12-06), after the 100k 17× and 1M refusal findings.
- **Done:** phase 140 (cd16fc7, d17834a): page-bulk value-image row write plus O(n) index packing; 10k/100k/1M compact 64.01/375.90/3 855.85 ms vs DAO 20.40/141.26/1 504.42 ms (2.6-3.1x), full read-back compare kept; ADR-10 records the scope.

---

### [x] M155 — Home tab carries no data-work affordance: sort, filter, find, records and clipboard have no ribbon entry — 🟡
- **Location:** `crates/datacraft-core/src/ribbon.rs:117-132` (Home carries `View` + `views_group()` only); the availability map in `crates/datacraft-core/src/availability.rs`; key-tip derivation in `crates/datacraft-core/src/keys.rs`; the UI group rendering in `crates/datacraft-ui/src/ribbon.rs` and the German catalog.
- **Problem:** The tab Access dedicates to daily work is a dead strip here: one group for the navigation-pane toggle plus the shared Views switch. Sort, filter, find, record creation/deletion and the clipboard all exist as commands and surfaces (column-header sort/filter, the find/replace window, the M101 selection model, the datasheet new-record row) but none of them has a ribbon entry, so a user who starts at the ribbon finds nothing and has to know the column-header menus.
- **Approach:** Fill Home with the conventional groups over the existing vocabulary - Sort & Filter, Find, Records, Clipboard - reusing the current commands and dialogs without new commands or state. Group/action ids feed `keys.rs`; capability-disabled states come from `availability.rs`, never from paint code.
- **Acceptance:** Every Home-group command the 135.1 matrix lists as supported is reachable from Home; the ribbon spec test pins the group and action ids; key tips resolve without collisions; a kittest/snapshot pin proves the groups render with their disabled reasons on a read-only source; no raw literal at a paint site.
- **Found:** UI clarity review 2026-12-05 (the ribbon grew in build order: Home holds only what phases 5 and 21 delivered).
- **Delivered so far (135.2, commit b1897c5):** the Sort & Filter (Ascending, Descending, Remove Sort, Filter, Clear Filters), Records (Delete Record) and Find groups are live over the focused datasheet cell, gated with a reason when no table datasheet is active; the spec test pins the groups and `home_groups_are_visible_at_the_default_window_size` pins that they render at 1280 px rather than collapsing into the overflow menu.
- **Remaining:** the Clipboard group. Copy and paste build their TSV from the *rendered* display body inside the datasheet paint pass (`datasheet.rs:359-367`), so a ribbon action would either duplicate that formatting or diverge from Ctrl+C. The fix is to extract the display-body build into an app-owned call the paint code and the ribbon share - its own step, not a ribbon edit.
- **Packaged:** phase 141 (2026-12-06).
- **Done:** phase 141 (e218f1a, 3b2275a): the display body is one app-owned call and Home carries the Clipboard group over it.

## ✅ Done Index

> One-liner per completed item (details above).

- H65 — Compact refuses a 1M indexed Jet4 database: the index usage-map row set overflows its window — done (phase 140 (664ac41, cd16fc7): grown map rows relocate onto their own page; the 1M compact completes at 3 855.85 ms vs DAO 1 504.42 ms and the DAO oracle accepts and re-compacts the output. Ceiling above ~29k pages/map filed as M165.)
- M162 — Page-image compact for Jet4/ACE: copy record images instead of decode/re-encode — done (phase 140 (cd16fc7, d17834a): page-bulk value-image row write plus O(n) index packing; 10k/100k/1M compact 64.01/375.90/3 855.85 ms vs DAO 20.40/141.26/1 504.42 ms (2.6-3.1x), full read-back compare kept; ADR-10 records the scope.)
- M155 — Home tab carries no data-work affordance: sort, filter, find, records and clipboard have no ribbon entry — done (phase 141 (e218f1a, 3b2275a): the display body is one app-owned call and Home carries the Clipboard group over it.)
