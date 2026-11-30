# BACKLOG_ARCHIVE.p112.md — Shard (Phase 112, append-only)

> Created 2026-11-30T23:08 — home for item blocks archived in the context of Phase 112 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 112. Header is write-once — never edited.

---

### [x] H62 — LVAL chain can loop forever on a zero-data self-reference — 🟠
- **Location:** `crates/datacraft-jet/src/jet/lval.rs` (chain resolver, `next` forwarded without a bound)
- **Problem:** a type-2 chain record that is exactly a 4-byte next pointer to itself (no data) extends `out` by zero bytes per iteration; `out.len()` never reaches `total_len` and `next != 0`, so the resolver loops forever. A damaged or hostile file hangs the reader instead of answering a precise error — found while designing the damage model (D7, broken LVAL chain).
- **Needed:** bound the walk (visited set over `(page, row)` or a cap tied to the file's page count); a repeat or an overrun answers `Corrupt` naming the page and row.
- **Acceptance:** a synthetic self-referencing chain answers precisely without hanging; the existing LVAL/hostile suites stay green; 112.2 reports it as per-row damage instead of failing the table.
- **Found:** 112.1 damage-model design, 2026-11-30.
- **Done:** fixed in `cb34f6c` (bounded LVAL walk names the repeated record; synthetic self-reference test)

## ✅ Done Index

> One-liner per completed item (details above).

- H62 — LVAL chain can loop forever on a zero-data self-reference — done (fixed in `cb34f6c` (bounded LVAL walk names the repeated record; synthetic self-reference test))
