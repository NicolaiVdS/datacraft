# BACKLOG_ARCHIVE.p136.md — Shard (Phase 136, append-only)

> Created 2026-12-05T23:38 — home for item blocks archived in the context of Phase 136 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 136. Header is write-once — never edited.

---

### [x] L81 — Replace raw 0x00 NUL bytes in family.rs and jet_header.rs with \0 escapes — 🟢
- **Location:** `crates/datacraft-core/src/port/family.rs` (offsets 716 and 1361) and `crates/datacraft-jet/tests/jet_header.rs` (lines 153 and 166).
- **Problem:** Two tracked `.rs` files contain literal `0x00` bytes instead of Rust `\0` escape sequences, causing editors, diff tools, and file readers to classify them as binary files.
- **Approach:** Replace literal `0x00` bytes with `\0` escapes (and readable text in the doc comment) without changing compiled byte values; optionally add a CI hygiene check rejecting NUL bytes in `.rs` files (High gate if touching `.github/workflows/ci.yml`).
- **Acceptance:** Zero `.rs` files in the workspace contain raw `0x00` bytes; `sniff_database_family` and `jet_header` tests remain green.
- **Found:** Repository review 2026-12-05.
- **Done:** c1b69a5

## ✅ Done Index

> One-liner per completed item (details above).

- L81 — Replace raw 0x00 NUL bytes in family.rs and jet_header.rs with \0 escapes — done (c1b69a5)
