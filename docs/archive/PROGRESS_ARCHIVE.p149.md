# PROGRESS_ARCHIVE.p149.md — Shard (Phase 149, append-only)

> Created 2026-12-07T21:43 — home for the detail block of Phase 149 on completion.
> Contains: Phase 149 — Jet index correctness (H67–H70). Header is write-once — never edited.

---

### Phase 149 — Jet index correctness (H67–H70)

**Scope (Steps):**

- **149.1 H67: duplicate keys spanning leaf boundaries — RED equality/range contracts and strict descent**
- **149.2 H68: composite index leading-column lookup — RED contract and prefix-safe matching**
- **149.3 H69: NULL-leading pages and zero-byte duplicate suffixes — RED contracts and expansion fix**
- **149.4 H70: multi-index row updates — RED contract and old/new key replacement**
- **149.5 Phase 149 quality gate review (canonical verification set, docs, archive)**
**Verification:** Canonical verification set green (fmt, clippy -D warnings, rustdoc -D warnings, cargo test --workspace); local coverage 96.610 % (>= 95 %); file-size gate clean (max touched file 477 lines); docs_validate clean; H67-H70 archived into the p149 shard. (checkpoint: b8efa8f)
