# BACKLOG_ARCHIVE.p116.md — Shard (Phase 116, append-only)

> Created 2026-12-01T20:10 — home for item blocks archived in the context of Phase 116 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 116. Header is write-once — never edited.

---

### [x] F23 — SQLite alter: index origin column misread and uniqueness change silently ignored — 🟢
- **Location:** `crates/datacraft-sqlite/src/alter.rs` (`current_index_mode`, `drop_column_indexes`, `create_column_index`).
- **Problem:** The phase-116 coverage tests exposed two real defects: (1) `PRAGMA index_list`'s `origin` column was read from index 4 (that is `partial`), so every read fell back to `"c"` and constraint indexes (`origin` `u`/`pk`) were treated as managed column indexes - clearing the property then tried `DROP INDEX sqlite_autoindex_*` and failed with a misleading WriteFailed; (2) `CREATE [UNIQUE] INDEX IF NOT EXISTS idx_<table>_<col>` reused the same name on a mode change, so `DuplicatesOk -> NoDuplicates` (and back) silently kept the old uniqueness while the cached definition claimed the new mode.
- **Approach:** Read `origin` at column 3; drop the stable-named index before recreating it. Two regression tests pin both (`a_constraint_index_is_never_counted_or_dropped`, `changing_the_uniqueness_replaces_the_index`).
- **Acceptance:** The SQLite suite is green; a constraint index is never dropped and a uniqueness change is enforced by the engine.
- **Found:** 116.1 coverage tests, 2026-12-01.
- **Done:** fixed inline in eeb9b7b during 116.1 (index origin column and uniqueness replacement, two regression tests)

---

### [x] F24 — Jet update_row failed on all-fixed tables (row layout parsed without a variable tail) — 🟢
- **Location:** `crates/datacraft-jet/src/jet/row.rs` (`has_external_long_value`).
- **Problem:** `update_row` on a table with no memo/OLE column failed with `Corrupt { context: "row", detail: "eod … lies beyond the row" }`: `has_external_long_value` parsed the row layout unconditionally, but `encode_row` omits the variable tail for all-fixed tables (documented since the 2026-11-28 differential), so `var_len`/`eod` were read out of fixed bytes. Reproduced through the port: LongInt-only table, insert 500, `update_row(0, &[7])`.
- **Approach:** Ask the definition first - a table without a memo/OLE column cannot carry an external long value - and answer `false`; regression test `a_moved_last_key_patches_the_separator_that_names_the_leaf` exercises the same writer path (plus the direct case in the 116.2 suites).
- **Acceptance:** Updating a fixed-only Jet4 table succeeds and persists; the suite is green.
- **Found:** 116.2 coverage tests, 2026-12-01.
- **Done:** fixed inline in cdc8aeb during 116.2 (definition-first guard in has_external_long_value, regression pinned by the new writer suites)

## ✅ Done Index

> One-liner per completed item (details above).

- F23 — SQLite alter: index origin column misread and uniqueness change silently ignored — done (fixed inline in eeb9b7b during 116.1 (index origin column and uniqueness replacement, two regression tests))
- F24 — Jet update_row failed on all-fixed tables (row layout parsed without a variable tail) — done (fixed inline in cdc8aeb during 116.2 (definition-first guard in has_external_long_value, regression pinned by the new writer suites))
