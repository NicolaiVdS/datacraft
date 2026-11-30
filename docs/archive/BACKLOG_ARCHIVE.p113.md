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

## ✅ Done Index

> One-liner per completed item (details above).

- F21 — Inline fix: the writer handoff dropped the page-0 facts and broke compact after writes — done (fixed in `bf33608` (from_decrypted_keeping carries the page-0 facts through the writer handoff))
