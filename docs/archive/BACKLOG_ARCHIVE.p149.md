# BACKLOG_ARCHIVE.p149.md — Shard (Phase 149, append-only)

> Created 2026-12-07T21:43 — home for item blocks archived in the context of Phase 149 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 149. Header is write-once — never edited.

---

### [x] H67 — index_lookup::descend() silently drops duplicate-key rows across leaf boundaries (first <= target) — 🟠
- **Location:** `crates/datacraft-jet/src/jet/index_lookup.rs` (`descend`, lines 177–209, specifically line 197 `if first.as_slice() <= target`), affecting `equality`, `equality_rows`, `range`, and `range_rows`; `crates/datacraft-jet/tests/index_lookup.rs` (`the_bottom_up_build_survives_a_multi_level_tree`, lines 249–271, tests only unique `id`).
- **Problem:** When a duplicate key begins at the tail of leaf A and continues at the head of leaf B (and subsequent leaves), `first_key_of(B) == target` satisfies `first <= target`, advancing `chosen` to leaf B (or the last leaf starting with `target`). Because `matching_entries` and `range`/`range_rows` scan forward only along `next_leaf`, all matching rows at the tail of leaf A (and any skipped middle leaves) are silently lost.
- **Approach:** Change the descent predicate to strict `first.as_slice() < target` (a prior child can only be skipped when the next child starts strictly below `target`), and add RED->GREEN multi-level duplicate-key equivalence tests spanning multiple leaves for both equality and range lookups (including `opened_with(1_200)` on `name` after compact).
- **Acceptance:** `lookup_index`, `read_matching_rows`, `lookup_range`, and `read_range_rows` match full-scan results on multi-level trees whose duplicate keys cross leaf boundaries (both writer-built and compacted); canonical verification set green.
- **Found:** Code audit 2026-12-06.
- **Done:** `5fccac7` (RED `64e2559`)

---

### [x] H68 — index_lookup::matching_entries() silently returns 0 rows on composite indexes (key > target before starts_with) — 🟠
- **Location:** `crates/datacraft-jet/src/jet/index_lookup.rs` (`equality` line 69, `equality_rows` line 311, and `matching_entries` lines 263–269).
- **Problem:** `equality` and `equality_rows` select any physical index whose leading column matches (`index.columns.first() == Some(&column_id)`), including composite indexes `(colA, colB)`. Inside `matching_entries`, `let key = &entry[1..entry.len() - 4]; if key > target { return Ok(entries); }` runs before `if entry.starts_with(expected)`. For a composite index, every matching entry has trailing `colB` key bytes, making `key > target` immediately true on the first matching entry and returning `Ok(Some(vec![]))` (0 rows, no fallback).
- **Approach:** Check `if entry.starts_with(expected)` before the early-exit `else if key > target` (ensuring prefix-safe matching for composite/text keys), or explicitly reject multi-column indexes (`index.columns.len() != 1`) if composite leading-column lookup is out of scope; pin with a RED->GREEN composite-index equivalence test.
- **Acceptance:** Querying the leading column of a composite index via `lookup_index` / `read_matching_rows` matches full-scan results (or cleanly returns `Ok(None)` to fall back) and never silently drops rows; canonical verification set green.
- **Found:** Code audit 2026-12-06.
- **Done:** `50b5fa7` (RED `a4d292c`)

---

### [x] H69 — expanded_prefix_entries() rejects NULL-leading index pages and 0-byte duplicate suffixes — 🟠
- **Location:** `crates/datacraft-jet/src/jet/index_pages/compression.rs` (`expanded_prefix_entries`, lines 23–40), `crates/datacraft-jet/src/jet/index_lookup.rs` (`matching_entries`, lines 247–255), and `crates/datacraft-jet/src/jet/index_lookup/range.rs` (lines 77–82, 163–168).
- **Problem:** `expanded_prefix_entries` returns `None` whenever the first entry on a page does not start with `KEY_FLAG` (`0x7F`), even though `NULL` entries carry `NULL_FLAG` (`0x00`) and sort first in a B-tree. On any index page whose leading entry is `NULL` (including uncompressed DataCraft-written leaves), `leaf.expanded_entries()` returns `None` and `matching_entries` / `range` / `range_rows` fail with `StorageError::Corrupt`. Likewise, `entry.len() <= pointer_len` rejects a 0-byte suffix if an engine-compressed page encodes an identical consecutive key without suffix bytes.
- **Approach:** Handle uncompressed pages containing both `0x00` (`NULL_FLAG`) and `0x7F` (`KEY_FLAG`) entries without failing expansion, support `NULL` leading entries cleanly in prefix-compressed pages, and verify/handle zero-byte key suffixes against real engine-written duplicate-key leaves (returning a safe fallback rather than a false `Corrupt` where appropriate).
- **Acceptance:** Unit and integration tests cover index lookups (`equality`, `equality_rows`, `range`, `range_rows`) on both uncompressed and prefix-compressed leaves containing leading `NULL` entries and identical duplicate keys; no false `StorageError::Corrupt` occurs and results match full-table scans.
- **Found:** Post-phase-144 code review, 2026-12-06.
- **Done:** `e13b0c1` (RED `71a9031`)

---

### [x] H70 — Jet4Writer::replace_index_entries() deletes freshly written entries of earlier indexes on multi-index updates — 🟠
- **Location:** `crates/datacraft-jet/src/jet/writer_indexes.rs` (`replace_index_entries`, lines 103–132; `remove_index_entries`, lines 64–99) and `crates/datacraft-jet/src/jet/writer_rows.rs` (`update_row`, lines 104–120).
- **Problem:** Inside `replace_index_entries`, the loop over every physical index calls `self.remove_index_entries(tdef_page, def, page, row)` on every iteration. Because `remove_index_entries` removes `(page, row)` from *all* physical indexes of the table, updating a row in a table with two or more physical indexes deletes the newly inserted entry of index 0 during iteration 1 (leaving only the last index populated). In addition, because the row bytes on the data page are overwritten before `replace_index_entries` runs, `remove_index_entries` reads the new key image instead of the old key image and falls back to `remove_entry_everywhere` (full-leaf sweep).
- **Approach:** Decode and retain the pre-update row image in `update_row` before modifying the data page, pass both old and new values into `replace_index_entries`, skip indexes whose indexed key columns did not change, and for each changed index remove only that index's old entry by its old key before inserting the new entry.
- **Acceptance:** A RED→GREEN contract test updates a row in a table with >= 2 physical indexes (changing one or both indexed columns) and verifies that every physical index resolves the updated value and drops the old value (including DAO oracle acceptance where applicable); unchanged indexes are untouched and no full-leaf sweep occurs on normal updates.
- **Found:** Post-phase-144 code review, 2026-12-06.
- **Done:** `b015c64` (RED `8fb8518`)

## ✅ Done Index

> One-liner per completed item (details above).

- H67 — index_lookup::descend() silently drops duplicate-key rows across leaf boundaries (first <= target) — done (`5fccac7` (RED `64e2559`))
- H68 — index_lookup::matching_entries() silently returns 0 rows on composite indexes (key > target before starts_with) — done (`50b5fa7` (RED `a4d292c`))
- H69 — expanded_prefix_entries() rejects NULL-leading index pages and 0-byte duplicate suffixes — done (`e13b0c1` (RED `71a9031`))
- H70 — Jet4Writer::replace_index_entries() deletes freshly written entries of earlier indexes on multi-index updates — done (`b015c64` (RED `8fb8518`))
