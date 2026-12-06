# PROGRESS_ARCHIVE.p138.md — Shard (Phase 138, append-only)

> Created 2026-12-06T02:49 — home for the detail block of Phase 138 on completion.
> Contains: Phase 138 — UI architecture and coverage hardening. Header is write-once — never edited.

---

### Phase 138 — UI architecture and coverage hardening

**Scope (Steps):**

- **138.1 Audit datacraft-ui for non-rendering logic and move pure state/decision helpers back to datacraft-core (T13)**
- **138.2 Decompose App into cohesive sub-state structs and remove all #[allow(clippy::too_many_arguments)] in UI (M159)**
- **138.3 Reorganize flat datacraft-ui/src root modules into cohesive domain subdirectories (M159)**
- **138.4 Expand egui_kittest semantic snapshots and layout_probe contracts across major views and update docs/TESTING.md §3 (T13)**
- **138.5 Canonical verification set, docs_validate and phase gate**
**Verification:** UI audit moved RowWindow and column-order arithmetic into core with unit tests; App root reduced to three fields over five cohesive sub-states with zero too_many_arguments suppressions; 70 -> 30 flat root modules in chrome/design/dialogs/layout/nav/windows; nine committed semantic snapshots; cargo fmt/clippy -D warnings/rustdoc -D warnings/test --workspace and the file-size gate green; coverage-local 69 329/71 564 = 96.877 %; docs_validate clean. (checkpoint: 40fea70)
