# BACKLOG_ARCHIVE.p138.md — Shard (Phase 138, append-only)

> Created 2026-12-06T02:49 — home for item blocks archived in the context of Phase 138 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 138. Header is write-once — never edited.

---

### [x] M159 — Decompose App god-struct and flat root modules in datacraft-ui — 🟡
- **Location:** `crates/datacraft-ui/src/app.rs` (~100+ state fields, 98 commits — highest code churn in the repo), `crates/datacraft-ui/src/app/state.rs`, `crates/datacraft-ui/src/lib.rs` (70 flat root `.rs` files), and the 9 UI call sites carrying `#[allow(clippy::too_many_arguments)]`.
- **Problem:** `datacraft-ui/src` grew to 29,007 lines across 134 files (35.5% of all workspace `src/` lines), with `App` holding over 100 unrelated fields (drafts, dialogs, row caches, selections, edit buffers, tool windows) and 70 modules sitting flat in the crate root. Nearly every UI feature touches `app.rs`, and paint helpers accumulate parameter lists suppressed with `#[allow(clippy::too_many_arguments)]`.
- **Approach:** Group `App` fields into cohesive sub-structs (`DatasheetUiState`, `DesignerUiState`, `ToolWindowsState`, `DialogUiState`, `NavUiState`), move related root modules into domain subdirectories (`nav/`, `design/`, `dialogs/`, `windows/`), and replace `too_many_arguments` signatures with context structs. Pure refactoring, no behavior change.
- **Acceptance:** `App` top-level field count drops below 25 (grouped into cohesive sub-states); flat root module count in `datacraft-ui/src/` drops by at least half; zero `#[allow(clippy::too_many_arguments)]` remain in `datacraft-ui/src/`; canonical verification set and all `ui_kittest` / `ui_layout` suites stay green.
- **Found:** Repository review 2026-12-05.
- **Done:** App split into five sub-states (root 3 fields), zero too_many_arguments, 70 -> 30 flat root modules (138.2/138.3, 40fea70)

---

### [x] T13 — Audit datacraft-ui coverage blind spot and expand kittest/layout-probe coverage — 🔵
- **Location:** `crates/datacraft-ui/src/` (29,007 lines excluded via `--exclude datacraft-ui` per `docs/TESTING.md` §3 #1), `crates/datacraft-ui/tests/snapshots/` (5 `insta` snapshots), `crates/datacraft-ui/tests/ui_kittest*.rs`, `crates/datacraft-ui/tests/ui_layout.rs`.
- **Problem:** `datacraft-ui` is the largest crate in the workspace (35.5% of all `src/` lines) yet is excluded from the 95% line-coverage gate as "rendering glue only". Stateful UI coordination (caches, edit buffers, dialog flows, form editing) has drifted into the excluded crate while only 5 `insta` semantic snapshots back 134 source files.
- **Approach:** Audit `datacraft-ui/src/` for non-rendering logic and move pure state/decision logic back into `datacraft-core` (covered); expand `egui_kittest` semantic snapshots and `layout_probe` geometry contracts across all major views (form/report designers, relationship diagram, QBE, table design, backstage, tool windows); update `docs/TESTING.md` §3 #1 to reflect the audited boundary.
- **Acceptance:** Audited non-glue logic moved to `datacraft-core` with unit tests; every major UI view has committed `egui_kittest` semantic or `layout_probe` geometry coverage; `docs/TESTING.md` §3 #1 updated; canonical verification set green.
- **Found:** Repository review 2026-12-05.
- **Done:** audit moved row-window/column-order logic to core; nine semantic snapshots; TESTING §3 updated (138.1/138.4, 40fea70)

## ✅ Done Index

> One-liner per completed item (details above).

- M159 — Decompose App god-struct and flat root modules in datacraft-ui — done (App split into five sub-states (root 3 fields), zero too_many_arguments, 70 -> 30 flat root modules (138.2/138.3, 40fea70))
- T13 — Audit datacraft-ui coverage blind spot and expand kittest/layout-probe coverage — done (audit moved row-window/column-order logic to core; nine semantic snapshots; TESTING §3 updated (138.1/138.4, 40fea70))
