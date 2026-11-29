# BACKLOG_ARCHIVE.p109.md — Shard (Phase 109, append-only)

> Created 2026-11-29T22:23 — home for item blocks archived in the context of Phase 109 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 109. Header is write-once — never edited.

---

### [x] F20 — Inline fix: the header-state pin raced the process-wide language — 🟢
- **Location:** `crates/datacraft-ui/src/datasheet/header.rs` (`the_header_names_its_filter_and_sort_state`).
- **Problem:** the pin asserts the resolved English strings of `header_state`, which resolves through the process-wide current language; a parallel language test flipped the global mid-run and the phase-109 gate run (CI 46310021641, ubuntu and macos) saw `Aufsteigend sortiert` instead of `Sorted ascending`.
- **Fix:** the test holds `lang_lock` and pins English around its assertions — the established `labels.rs`/`appearance.rs` pattern (commit `74c33c8`). The other t()-adjacent lib pins (backstage page labels, sql window plan prefix, failure text) were inspected and are language-independent.
- **Found:** phase 109 gate, CI run 46310021641 (2026-11-29).
- **Done:** 74c33c8

## ✅ Done Index

> One-liner per completed item (details above).

- F20 — Inline fix: the header-state pin raced the process-wide language — done (74c33c8)
