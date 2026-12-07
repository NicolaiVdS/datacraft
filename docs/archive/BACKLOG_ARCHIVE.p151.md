# BACKLOG_ARCHIVE.p151.md — Shard (Phase 151, append-only)

> Created 2026-12-08T00:40 — home for item blocks archived in the context of Phase 151 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 151. Header is write-once — never edited.

---

### [x] M169 — Public lookup_range / read_range_rows panic on (None, None) bounds in range.rs — 🟡
- **Location:** `crates/datacraft-jet/src/jet/index_lookup/range.rs` (`range` lines 63–67, `range_rows` lines 149–153).
- **Problem:** Both `pub fn range` and `pub fn range_rows` (reachable via `RowReadPort::lookup_range` and `read_range_rows`) call `.expect("a range needs at least one bound")`. Passing `(None, None)` panics instead of returning `Ok(None)`, violating the `AGENTS.md` §6 no-panic rule on public paths.
- **Approach:** Return `Ok(None)` cleanly when both `low` and `high` are `None` (so callers fall back to full scan), removing both `.expect(...)` calls; add a RED->GREEN test covering `(None, None)`.
- **Acceptance:** Calling `lookup_range(table, col, None, None)` and `read_range_rows(table, col, None, None)` returns `Ok(None)` without panicking; zero `.expect(...)` left in `index_lookup/range.rs`; canonical verification set green.
- **Found:** Code audit 2026-12-06.
- **Packaged:** phase 151 (2026-12-07).
- **Done:** done in 9162e4f (phase 151.1)

---

### [x] M168 — UTF-8 byte-offset slicing panic and whitespace gaps in index_narrow::where_equality() — 🟡
- **Location:** `crates/datacraft-core/src/core/index_narrow.rs` (`where_equality`, lines 103–117).
- **Problem:** `let lower = sql.to_lowercase(); let at = lower.find(" where ")?; let tail = sql[at + " where ".len()..]` slices `sql` using a byte offset computed on `sql.to_lowercase()`. Unicode characters whose lowercase form changes UTF-8 byte length (e.g., `İ` `\u{0130}`, 2 bytes -> 3 bytes) shift `at`, causing a panic on a non-char boundary or corrupt slicing. Separately, `lower.contains(" join ")`, `" union "`, and `" or "` only match ASCII spaces and miss `\n`/`\t` whitespace in multiline SQL.
- **Approach:** Use ASCII-only case-insensitive matching (`to_ascii_lowercase()`, which preserves UTF-8 byte offsets 1:1) and tokenize/check whitespace boundaries (`is_ascii_whitespace`) for `WHERE`, `JOIN`, `UNION`, `OR`, and `SELECT`. Add RED->GREEN tests with non-ASCII prefix characters (including `İ`) and multiline SQL (`\nJOIN`, `\nOR`, `\nUNION`).
- **Acceptance:** `where_equality` never panics on any valid UTF-8 SQL string and rejects multiline `JOIN`/`UNION`/`OR`/`SELECT` clauses cleanly; canonical verification set green.
- **Found:** Code audit 2026-12-06.
- **Packaged:** phase 151 (2026-12-07).
- **Done:** done in 2a18f52 (phase 151.2)

---

### [x] M170 — Index lookup errors are silently swallowed into full-scan fallbacks in index_narrow and sql.rs — 🟡
- **Location:** `crates/datacraft-core/src/core/index_narrow.rs` (`narrowed_source_rows`, lines 131–142) and `crates/datacraft-core/src/core/sql.rs` (`run_sql_shadow`, lines 45–50).
- **Problem:** Both call sites collapse `Result<Option<Vec<...>>, PortError>` with `if let Ok(Some(rows)) = ...` or `.ok().flatten()`, silently discarding `PortError::Corrupt` (or I/O failures) from the index reader and falling back to a full scan. Only `Ok(None)` means "no applicable index"; an `Err` signals real corruption (`LESSONS #9`, `AGENTS.md` §6).
- **Approach:** Propagate `Err` via `?` from `read_matching_rows` and `read_range_rows`, falling back to `read_rows` only on `Ok(None)`; add tests pinning error propagation on a corrupt index response.
- **Acceptance:** `Ok(None)` falls back to full scan while `Err(PortError)` propagates to the caller in both `narrowed_source_rows` and `run_sql_shadow`; canonical verification set green.
- **Found:** Code audit 2026-12-06.
- **Packaged:** phase 151 (2026-12-07).
- **Done:** done in 8a23df4 (phase 151.3)

---

### [x] L86 — Binary-search descend() in index_lookup and avoid unreferenced-table materialization in run_sql_shadow() — 🟢
- **Location:** `crates/datacraft-jet/src/jet/index_lookup.rs` (`descend`, lines 193–202), `crates/datacraft-core/src/core/sql.rs` (`run_sql_shadow`, lines 38–65), and `crates/datacraft-jet/src/jet/usage_map.rs` (`shift_to_fit` interaction with `clear()` on pages `< start_page`).
- **Problem:** (1) `descend()` linearly reads and decodes child pages from index 0 (`for entry in &interior.entries`) until `first > target`, which is O(fanout) (~250 child-page decodes per level for high-end keys such as `id = 999_500`, hidden by low benchmark targets `idx = 42` / `id <= 100`). (2) `run_sql_shadow()` materializes every table in `db.tables` even when unreferenced by the SQL statement, and applies `where_equality` to any table sharing the column name. (3) Follow-up check: verify `drop_table` does not fail with `Corrupt` if a table's usage map has shifted `start_page > 0` via `shift_to_fit`.
- **Approach:** Replace the linear scan in `descend()` with binary search (`partition_point` over `0..interior.entries.len()` using `first_key_of` or decoded interior separators) for O(log fanout) page reads; scope `run_sql_shadow` narrowing/materialization to referenced tables where safe; pin `drop_table` behavior on shifted usage maps with a unit test.
- **Acceptance:** `descend()` performs O(log fanout) child reads per level (verified with a high-key lookup benchmark/counter); `drop_table` on a shifted usage map is tested and safe; canonical verification set green.
- **Found:** Code audit 2026-12-06.
- **Packaged:** phase 151 (2026-12-07).
- **Done:** done in 5bda669 (phase 151.4)

## ✅ Done Index

> One-liner per completed item (details above).

- M169 — Public lookup_range / read_range_rows panic on (None, None) bounds in range.rs — done (done in 9162e4f (phase 151.1))
- M168 — UTF-8 byte-offset slicing panic and whitespace gaps in index_narrow::where_equality() — done (done in 2a18f52 (phase 151.2))
- M170 — Index lookup errors are silently swallowed into full-scan fallbacks in index_narrow and sql.rs — done (done in 8a23df4 (phase 151.3))
- L86 — Binary-search descend() in index_lookup and avoid unreferenced-table materialization in run_sql_shadow() — done (done in 5bda669 (phase 151.4))
