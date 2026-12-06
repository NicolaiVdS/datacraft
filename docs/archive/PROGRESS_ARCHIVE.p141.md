# PROGRESS_ARCHIVE.p141.md — Shard (Phase 141, append-only)

> Created 2026-12-06T15:53 — home for the detail block of Phase 141 on completion.
> Contains: Phase 141 — Home tab Clipboard group. Header is write-once — never edited.

---

### Phase 141 — Home tab Clipboard group

**Scope (Steps):**

- **141.1 Extract the display-body TSV build into an app-owned call shared by the datasheet paint and the ribbon (M155)**
- **141.2 Home Clipboard group: Copy and Paste over the shared call, availability gating with disabled reasons and a kittest pin (M155)**
- **141.3 Documentation, docs_validate and phase gate (M155)**
**Verification:** The datasheet display body (view order, staged images, display rows and slots) is one app-owned call (`datasheet::body::tab_body`) used by the paint and the ribbon (141.1); Home carries the Clipboard group - Copy/Paste over that body, disabled with the precise reason without a loaded table datasheet, with tooltips, German catalog, vector icons, kittest pins (copy through the shared body, disabled state, 1280 px visibility), refreshed ribbon snapshot and generated ui-map (141.2); docs/FEATURES and CHANGELOG updated, docs_validate clean (141.3); canonical set green incl. 96.727 % line coverage. Commits e218f1a, 3b2275a, 67976f2, d17834a.
