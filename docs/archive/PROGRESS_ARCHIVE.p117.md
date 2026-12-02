# PROGRESS_ARCHIVE.p117.md — Shard (Phase 117, append-only)

> Created 2026-12-02T23:55 — home for the detail block of Phase 117 on completion.
> Contains: Phase 117 — Index book correction (H64). Header is write-once — never edited.

---

### Phase 117 — Index book correction (H64)

**Scope (Steps):**

- **117.1 Test-first: pin the 1500-row three-level delete of an interior's last leaf (rows = entries, child count stable) as RED evidence**
- **117.2 Writer: remove_child_up patches separators above the first level instead of unlinking a surviving interior; the sibling and middle-leaf contracts stay green**
- **117.3 Oracle cross-check on the deep tree, 100k compact re-measure, FORMAT-JET record, documentation and phase gate**
**Verification:** cargo fmt/clippy/rustdoc/test --workspace green; DAO open-test OK (5 TableDefs), COUNT 1486; 100k compact 18 052.84 ms, engine COUNT 100 000; CI run 46986317901 all jobs green (checkpoint: db734d4)
