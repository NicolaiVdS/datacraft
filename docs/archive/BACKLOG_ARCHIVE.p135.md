# BACKLOG_ARCHIVE.p135.md — Shard (Phase 135, append-only)

> Created 2026-12-05T22:06 — home for item blocks archived in the context of Phase 135 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 135. Header is write-once — never edited.

---

### [x] M156 — Contextual Table/Query/Form/Report Tools tabs are stubs: one Views group and nothing else — 🟡
- **Location:** `crates/datacraft-core/src/ribbon.rs:96-104` (`contextual_tab()` emits `views_group()` alone); `crates/datacraft-ui/src/form_design.rs:40-57` and `crates/datacraft-ui/src/report_design.rs:45,82` (palette, control content and control properties rendered in a right-hand column); `designer_palette.rs`, `control_properties.rs`; the pane host from 92.2.
- **Problem:** All four contextual tabs carry exactly one group, the view switch. The design tools that do exist render beside the canvas as an undifferentiated column, so the tab built for them is empty while the tools read as a text list on the right. The mismatch is the strongest single contributor to the "clumsy" verdict.
- **Approach:** Decide once and record it: either the contextual tab takes the design tools (control palette, field catalog, and the property sheet as a docked pane through the existing host) or the tab is honestly reduced to Views and the right column is restructured on its own merits. No new commands.
- **Acceptance:** No contextual tab presents a stub without a recorded decision; if the tools move, the canvas area and the pinned minimum window size stay kittest-pinned and the docked sheet keeps its per-surface geometry persistence.
- **Found:** UI clarity review 2026-12-05.
- **Done:** delivered in phase 135.3 (commit 0a622d0): the form and report contextual tabs carry the Controls group over the shared toolbox; the side column keeps the field list and the property sheet

---

### [x] M157 — Export has no ribbon entry point: table export and report PDF are reachable only from their host views — 🟡
- **Location:** `crates/datacraft-core/src/ribbon.rs:182-196` (External Data holds the single Import & Link action); `crates/datacraft-core/src/core.rs:381-383` (`ExportTable`, `ExportReportPdf`); `crates/datacraft-ui/src/datasheet/trailing.rs:129`; `crates/datacraft-ui/src/report_design/preview.rs:85`; the dialog intents in `crates/datacraft-ui/src/app/dialog_flow.rs:41-127`.
- **Problem:** Exporting exists for tables (CSV, JSON, XLSX, ODS) and reports (PDF), yet the External Data tab has a single group and no export action, and the backstage has no export page. The feature is discoverable only by opening a datasheet or a print preview and finding the affordance there.
- **Approach:** Add an Export group to External Data over the existing commands and dialog intents (table to format plus path, report to PDF path), capability-gated through `availability.rs`; the host-view affordances stay as secondary entry points with identical dispatch.
- **Acceptance:** Both export paths are reachable from the ribbon and open the same dialogs as their host views; disabled reasons come from core; the spec test, both catalogs and the key tips cover the new actions.
- **Found:** UI clarity review 2026-12-05.
- **Done:** delivered in phase 135.4 (commit b1897c5): External Data carries the Export group, one action per format plus the report PDF, over the host views' own dialog intents

---

### [x] L76 — Ribbon naming: two Queries groups, a Save that writes the sidecar, and a sentence where a verb-object name belongs — 🟢
- **Location:** `crates/datacraft-core/src/ribbon.rs:153-161` (Create -> Queries), `:210-225` (Database Tools -> Queries), `:244-249` (quick access `save_design` labelled "Save"), `:229-233` ("Migration readiness"); the German catalog in `crates/datacraft-ui/src/i18n/de/`.
- **Problem:** Three naming defects in one area: two different groups are captioned "Queries" (create vs. SQL/Expression tools), the quick-access "Save" writes the `.datacraft` sidecar rather than the database (the ADR-1 divergence is documented, the label does not say it), and "Migration readiness" is a sentence among Verb-Object names such as "Table Design" and "New Data Source".
- **Approach:** Distinct group captions for the two Queries groups, a quick-access label that states what it writes (the divergence stays, the label stops implying a database write), and Verb-Object form for the Analyze entry. English source strings are the keys, so the German catalog follows.
- **Acceptance:** No duplicated visible group caption in the rendered tab set; the Save label and its tooltip agree with the command's actual write target; both catalogs and the tooltip/parity pins carry the change.
- **Found:** UI clarity review 2026-12-05.
- **Done:** delivered in phase 135.5 (commits 35a34d2/b1897c5): the database-tools group is 'Query Tools', the quick-access action is 'Save Design', the Analyze entry is 'Migration Readiness'

## ✅ Done Index

> One-liner per completed item (details above).

- M156 — Contextual Table/Query/Form/Report Tools tabs are stubs: one Views group and nothing else — done (delivered in phase 135.3 (commit 0a622d0): the form and report contextual tabs carry the Controls group over the shared toolbox; the side column keeps the field list and the property sheet)
- M157 — Export has no ribbon entry point: table export and report PDF are reachable only from their host views — done (delivered in phase 135.4 (commit b1897c5): External Data carries the Export group, one action per format plus the report PDF, over the host views' own dialog intents)
- L76 — Ribbon naming: two Queries groups, a Save that writes the sidecar, and a sentence where a verb-object name belongs — done (delivered in phase 135.5 (commits 35a34d2/b1897c5): the database-tools group is 'Query Tools', the quick-access action is 'Save Design', the Analyze entry is 'Migration Readiness')
