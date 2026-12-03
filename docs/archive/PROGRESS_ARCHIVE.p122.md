# PROGRESS_ARCHIVE.p122.md — Shard (Phase 122, append-only)

> Created 2026-12-03T20:51 — home for the detail block of Phase 122 on completion.
> Contains: Phase 122 — Release gate and stale filter fixes. Header is write-once — never edited.

---

### Phase 122 — Release gate and stale filter fixes

**Scope (Steps):**

- **122.1 Release run list read element-wise (M149)**
- **122.2 Sidecar load prunes filters of removed forms (M144)**
**Verification:** cargo test -p datacraft-core --test form_filter — 5 passed; RED evidence in 38d53b8.
