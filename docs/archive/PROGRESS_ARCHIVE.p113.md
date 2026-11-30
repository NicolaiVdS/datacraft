# PROGRESS_ARCHIVE.p113.md — Shard (Phase 113, append-only)

> Created 2026-12-01T00:54 — home for the detail block of Phase 113 on completion.
> Contains: Phase 113 — Index interior split. Header is write-once — never edited.

---

### Phase 113 — Index interior split

**Scope (Steps):**

- **113.1 Writer: the interior split generalizes — separators propagate upward, a new root level forms on demand; the overfull refusals are replaced; the two-level byte shapes stay pinned**
- **113.2 Deep-shape contracts: inserts crossing the interior capacity, compact of the ≈100k bench fixture, undo/restore and drops free every level, oracle cross-check on the deep shapes**
- **113.3 Bench re-measurement past the old ceiling, FORMAT-JET record of the multi-level interior rules, documentation and phase gate**
**Verification:** deep contracts (inserts at the interior capacity, compact, drop, undo) green in index_deep.rs; 100k compact measured at 15,495.74 ms (release, DAO 16.0 / Ryzen 5 3600X) with engine open-test OK and SELECT COUNT(*) = 100000 through a three-level tree (docs/BENCHMARKS.md 113.3); FORMAT-JET records the multi-level rules; fmt, clippy -D warnings, rustdoc -D warnings, cargo test --workspace -j 2 green; local Windows coverage 94.628% (CI ubuntu is the binding gate); file-size gate 0. (checkpoint: 37c226e)
