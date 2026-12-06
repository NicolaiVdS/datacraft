# PROGRESS_ARCHIVE.p143.md — Shard (Phase 143, append-only)

> Created 2026-12-06T19:59 — home for the detail block of Phase 143 on completion.
> Contains: Phase 143 — App state without the Deref chain (M163). Header is write-once — never edited.

---

### Phase 143 — App state without the Deref chain (M163)

**Scope (Steps):**

- **143.1 Replace the App Deref/DerefMut chain with five direct sub-state fields and migrate the call sites (M163)**
- **143.2 Delete the transition shims, prove the split borrows, run the kittest/layout suites and the canonical set (M163)**
**Verification:** App owns the five sub-states as direct sibling fields (shell, datasheet, designer, tools, dialogs); all 805 field accesses migrated by a compiler-span-driven codemod (no name collisions across the five structs), both Deref/DerefMut chains deleted, split borrows proven by a compile-time test, the architecture guard and a new source-hygiene test pin the contract; full UI suite (kittest incl. the ribbon/clipboard snapshots, layout, architecture, user reference) and clippy -D warnings green.
