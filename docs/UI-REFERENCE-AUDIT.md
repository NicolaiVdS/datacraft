# UI reference audit — implemented workflows vs. the Microsoft Access documentation

> Date: 2026-11-08. First application of the UI reference discipline
> (`AGENTS.md` §6, `docs/ARCHITECTURE.md` §12, `docs/ROADMAP.md` §16).
> Scope: the workflows DataCraft **implements today** are compared against
> the structure Microsoft documents for the Access desktop UI. Deliberately
> open workflows are **listed only** (§5) — no feature proposals, no backlog
> items filed (human decision 2026-11-08).
> Discipline: structure facts are restated in our own words; nothing is
> copied — no Microsoft graphics, icons, screenshots or long text passages
> (ARCHITECTURE §12). Only functional names and structural facts are used.
>
> **Status (2026-12-01): point-in-time record.** The §5 "open workflows" list
> has since been overtaken by delivered phases (export 97/99/110, maintenance
> 95/112, datasheet completeness 101, designer parity 102, linked tables 100);
> the candidates that are still absent are consolidated in BACKLOG L69. The
> binding reference discipline lives in AGENTS §6 and ARCHITECTURE §12 — this
> file is the 2026-11-08 evidence, not a live work list.
>
> **Decision (2026-12-05, human):** the L69 candidates are packaged as full
> parity work in phase 127 — F11, Ctrl+N/Ctrl+O and the Import & Link naming
> (127.2), the datasheet header rename, Click to Add and First/Last (127.3),
> the Expression Builder embedding (127.4), gate (127.5). The one §4 item
> not packaged is §4.5 (pane-top sorting anchor): the group-header context
> menu stays as a deliberate divergence - same vocabulary, and the action
> sits on the group it sorts.
>
> **Delivered (2026-12-05, phase 127):** all five packaged candidates
> shipped - F11 and Ctrl+N/Ctrl+O (127.2), the Import & Link naming (127.2),
> the datasheet header rename, Click to Add and First/Last (127.3), the
> Expression Builder embedding (127.4), verified through the parity suite in
> the real shell. §4.5 remains the file's only deliberate divergence.
>
> **v2 (2026-12-05, phase 135.1):** §8 adds the command-to-surface matrix —
> every user-facing command against the tab and group a user looks for it in.
> It found the working tab (Home) empty of data work, the contextual tabs
> reduced to the Views group, export without a ribbon entry and three naming
> defects; the findings are BACKLOG M155-M157 and L76, packaged as phase 135.

## 1. Method and sources

Reference side (fetched 2026-11-08):

- [Basic tasks for an Access desktop database](https://support.microsoft.com/en-gb/access/basic-tasks-for-an-access-desktop-database)
  — the documented top-level workflow: create/open a database, add a table,
  edit it datasheet-first, import or link data, analyze, then queries/forms/
  reports as next steps.
- [Use the Navigation Pane](https://support.microsoft.com/en-us/access/use-the-navigation-pane)
  — categories, groups, context-menu commands, sorting, search, hidden
  objects.
- [Show or hide the Navigation Pane](https://support.microsoft.com/en-us/access/show-or-hide-the-navigation-pane-in-access)
  — the F11 toggle and the shutter-bar affordance.

Implementation side: the core-owned ribbon spec
(`crates/datacraft-core/src/ribbon.rs`), the backstage modules
(`crates/datacraft-ui/src/backstage.rs` and `backstage/`), the navigation
pane (`crates/datacraft-ui/src/nav_pane.rs`), key-tip derivation
(`crates/datacraft-core/src/keys.rs`), the datasheet and designer modules,
and the German catalog (`crates/datacraft-ui/src/i18n/de/`). Each verdict
names its evidence.

## 2. Conform — implemented workflows that match the documented Access structure

| # | Workflow | Our implementation | Evidence |
| --- | --- | --- | --- |
| 1 | Ribbon tab set and order: File, Home, Create, External Data, Database Tools | Identical tab set and order; File opens the backstage | `ribbon.rs:109-227` |
| 2 | Create tab group structure: Tables / Queries / Forms / Reports with the commands Table, Table Design, Query Design, Form Design, Report Design | Same groups, same command names, same order | `ribbon.rs:133-181` |
| 3 | Navigation pane as the object surface with per-kind groups and a context menu (Open, Design, Delete) plus group sorting by name/type | Same model; the category dropdown exists with the single "All Access Objects" entry (the Access "Object Type" equivalent) | `nav_pane.rs:35-180` |
| 4 | Views split-button owning the only mode switch, on Home and on every contextual tab | Same pattern; Table/Query/Form/Report Tools contextual tabs each carry the shared Views group | `ribbon.rs:83-105`, step 21.1 (U5) |
| 5 | Backstage (File) pages as the file lifecycle surface: Home/New/Open/Save/Info/Options | Same page set plus our own Samples page (deliberate, §3); Excel-style sidebar with the bottom-pinned Options entry | `backstage.rs:26-54`, step 38.2 (M41) |
| 6 | Query design grid rows (table, field, sort, show, criteria) | Same row model in the QBE grid, schema-whitelisted, sidecar-persisted | README QBE row, phase 7/15 |
| 7 | Keyboard conventions: save, close, escape; Alt key tips derived from the spec | Ctrl+S / Ctrl+W / Esc + Alt key tips with deterministic derivation | `keys.rs`, step 21.8 (U12) |
| 8 | Terminology in English and German | "Navigation Pane"/"Navigationsbereich", "Table Design"/"Tabellenentwurf" (the German Access name, step 44.4 precedent), "Formularentwurf", "Berichtsentwurf", "Abfrageentwurf", "Datenbanktools", "Externe Daten" | `i18n/de/ui_chrome.rs`, `views.rs` |

## 3. Deliberate divergences (documented decisions, not defects)

| # | Access structure | Our structure | Why |
| --- | --- | --- | --- |
| 1 | Microsoft's visual language, icons and artwork | Original token system and vector iconography | ADR-6 and ARCHITECTURE §12: nothing copied; the look is ours |
| 2 | Template gallery (online templates, commercial templates) | Own deterministic template registry on the Samples/New pages | Shipped, hash-pinned samples; no online dependency (phase 29, H44) |
| 3 | Save persists the whole application state (Access prompts to save) | Ctrl+S/Save persists the `.datacraft` design sidecar; database writes go through the port immediately (write-through) | ADR-1 write model: the file is never silently modified by editing affordances; writes are explicit commands |
| 4 | Fixed Access-key letters for key tips | Key tips derived from action ids (first character, collision-numbered) | Deterministic, spec-derived, test-shared (`keys.rs` doc comment) |
| 5 | Layout View as a third form/report view | Design view plus the runtime; no layout view | Runtime scope ring still open (ROADMAP §5 M4); not a UI defect |
| 6 | Security-warning bar ("Enable Content") for macros/VBA | No such bar; macros/VBA are read-only inventory and extraction | ADR-2: no execution, so no enable-content concept exists |
| 7 | View-shortcut icons in the status bar's right edge | View switching only through the Views split-button | Single mode-switch affordance by design (step 21.1) |

## 4. Unintended divergences (fix candidates — listed only, not filed)

Small structural gaps against the documented Access flows, found by the
audit. Per the human decision of 2026-11-08 these are **not** filed as
backlog items yet; this section is the candidate list.

> **Status (2026-12-05):** all candidates except §4.5 were delivered in
> phase 127 (127.2–127.4); §4.5 is a recorded deliberate divergence. The
> item tags below name the step that carried each candidate. The gap
> statements describe the 2026-11-08 state.

1. **External Data naming.** *(delivered: 127.2)* Access documents the group as "Import & Link"
   with the "New Data Source" command per format; our group was "Import" and
   the command "Import File" (`ribbon.rs:183-195`). The link half of the
   workflow does not exist yet (§5, item 3), which explains but does not
   justify the naming drift.
2. **F11 navigation-pane toggle.** *(delivered: 127.2)* Access toggles the navigation pane with
   F11 (plus its shutter-bar button); we offered only the Home ▸ View ▸
   Navigation Pane toggle, and no F11 binding existed (`keys.rs` derived key
   tips only; the shortcut set was Ctrl+S/Ctrl+W/Esc).
3. **Record navigation lacks First/Last buttons.** *(delivered: 127.3)* Access's navigator
   carries First/Previous/Next/Last; ours had previous/next buttons and the
   Home/End keyboard path (steps 40.1/45.2) but no First/Last buttons.
4. **Datasheet-first table editing.** *(delivered: 127.3)* Access's documented "add a table"
   flow renames a column by double-clicking the header and adds fields via
   a "Click to Add" trailing column; our datasheet offered neither - renaming
   ran through the design view only (steps 40.4/24.3).
5. **Pane-top sorting.** *(deliberate divergence)* Access carries "Sort By" at the pane's top-level
   context menu; ours puts Sort by Name/Type on the group-header context
   menu (`nav_pane.rs:159-177`). Same vocabulary, different anchor.
6. **Base shortcuts Ctrl+N / Ctrl+O.** *(delivered: 127.2)* Access binds new-database and
   open-database to Ctrl+N/Ctrl+O; we bound neither (open/new lived in the
   backstage only).
7. **Expression Builder embedding.** *(delivered: 127.4)* Access embeds the Expression Builder
   into the context it serves (control sources, criteria cells); our
   Expression window was standalone - the row-context picker landed in step
   60.1 (L27, archived) and the embedding itself was the remaining
   structural divergence.

## 5. Open workflows — listed only (no proposals)

> Superseded status (2026-12-01): export (97/99/110), maintenance (95/112),
> datasheet completeness (101), designer parity (102), linked tables (100) and
> roles/migration readiness (103) shipped after this audit. The list below is
> the 2026-11-08 record; the still-open candidates live in BACKLOG L69.

Access workflows Microsoft documents that DataCraft does not implement.
Where a roadmap decision record already owns the topic, it is named; the
rest are named without a home, to be triaged when relevant.

- **Export** (CSV/JSON/xlsx/ODS, PDF from report preview, print) —
  ROADMAP §11 export matrix.
- **Compact & Repair, salvage reader, pre-open health check** — ROADMAP §10.
- **Linked tables and server sources** (import-or-link per source, Linked
  Table Manager, SQL Server/ODBC) — ROADMAP §9 stage ladder; SQL Server is
  explicitly gated there.
- **Migration assessment** — ROADMAP §14.
- **Excel/ODS import formats** — ROADMAP §7/§8.
- **Datasheet completeness**: multi-select, cell copy/paste, find/replace,
  column drag-reorder, null markers — ROADMAP §16 stage 1.
- **Designer parity**: control property sheet, resize handles, z-order,
  preview zoom — ROADMAP §16 stage 2.
- **Navigation pane completeness**: search bar, hidden objects, further
  categories (related views, dates, custom), View By details/icon/list —
  ROADMAP §16 stage 3.
- **Command palette, QAT customization** — ROADMAP §16 stage 4.
- **No roadmap home yet, named for triage**: Table Analyzer (Database
  Tools ▸ Analyze Table), form/report wizards (the one-click bound-object
  flows Access documents next to the design entries), Object Dependencies.
- **In flight, not audited as complete**: the Import File flow itself —
  the write chain landed (M50, step 58.1 commits) and the UI is landing;
  it is audited here only as far as the ribbon surface exists
  (`ribbon.rs:188-195`).

## 6. Vocabulary check

| DataCraft label | Access documented name | Verdict |
| --- | --- | --- |
| Navigation Pane | Navigation Pane | match |
| Views | Views | match |
| Table / Table Design | Table / Table Design | match |
| Query Design | Query Design | match |
| Form Design | Form Design | match (the one-click Form wizard has no equivalent yet — §5) |
| Report Design | Report Design | match (wizard — §5) |
| Relationships | Relationships | match |
| Database Tools | Database Tools | match |
| External Data | External Data | match |
| New Data Source (group "Import & Link") | New Data Source (group "Import & Link") | match (the import window keeps the name Import File) |
| SQL | SQL View (inside query design) | divergent placement/naming |
| Expression | Expression Builder | divergent naming (§4.7) |
| Samples | (no Access equivalent) | our own surface (§3.2) |

German catalog convergence to German Access holds where the audit checked:
"Navigationsbereich", "Tabellenentwurf", "Abfrageentwurf",
"Formularentwurf", "Berichtsentwurf", "Löschen", "Entwurf" — the step-44.4
precedent ("Tabellenentwurf" from German Access's create action) generalizes.

## 7. Verdict

The implemented workflow set follows the documented Access structure closely
where it exists: tab order, create-group structure, navigation-pane model,
views switcher, backstage shape and the EN/DE vocabulary all conform. The
divergences found are either deliberate and documented (§3) or small naming/
affordance gaps (§4) that can be triaged item by item; no implemented
workflow contradicts the documented Access structure in its fundamental
shape. The audit repeats whenever a ROADMAP §16 stage lands — the same
method, against the same sources, updated with the new date.

---

## 8. v2 (2026-12-05) — command-to-surface matrix

> Second application (phase 135, step 135.1). The 2026-11-08 audit compared
> *workflows*; this one compares *commands to the place a user looks for
> them*, because the human's live verdict on the running build was "klumsy,
> unclear, and some functions sit in the wrong place". Method: every
> user-facing `Command` variant (`crates/datacraft-core/src/command/
> command_enum.rs`) mapped to its entry point in `datacraft-ui`, then set
> against the Access tab and group it belongs to. Same discipline as §1:
> structure facts only, nothing copied.
>
> **Delivered (phase 135, 2026-12-05):** 135.2 Home data-work groups (M155),
> 135.3 Controls group in the designer tabs (M156), 135.4 Export group on
> External Data (M157), 135.5 the naming pass (L76). One gap remains:
> **M155's Clipboard group** — copy/paste need the rendered display body,
> which the datasheet builds during paint; extracting that into an app-owned
> call is its own change and the item stays open for it.

### 8.1 Home — the working tab

Access puts the daily data work here. DataCraft's Home carries `View` (the
navigation-pane toggle) and the shared Views group, and nothing else
(`crates/datacraft-core/src/ribbon.rs:117-132`).

| Access group | Commands | Where they are reachable today | Verdict |
|---|---|---|---|
| Clipboard | Cut, Copy, Paste | `datasheet` selection model + keyboard and row/column menus (M101) | **invisible in the ribbon** (M155) |
| Sort & Filter | Ascending, Descending, Remove Sort, Filter, Toggle Filter, Filter By Value | `SetTableSort` / `SetTableFilter` / `ClearTableFilters` / `FilterByValue` from the column header (M54, 129.1) and the status chip | **delivered 135.2** as Ascending, Descending and Filter; Remove Sort stays the header's three-step cycle (129.1) and Clear Filters the status chip, so neither is duplicated in the row (M155) |
| Records | New record, Save, Delete row | new-record row and the row context menu / Del | **invisible in the ribbon** (M155) |
| Find | Find, Replace | the find/replace window from a column-header menu (101.3); no ribbon action and no find shortcut | **invisible in the ribbon** (M155) |
| Views | View switch | Views split-button (21.1) | conform |
| Window | — | the document tab strip (single-window model) | deliberate divergence (§3, tabbed workspace) |

### 8.2 Create

Structure and names conform (§2 row 2). No finding: the four groups exist
with the documented command names.

### 8.3 External Data

| Access group | Commands | Where they are reachable today | Verdict |
|---|---|---|---|
| Import & Link | New Data Source | the Import File window (58.1) | conform |
| Export | Export table (CSV/JSON/XLSX/ODS), report to PDF | `ExportTable` only from the datasheet's trailing affordance (`datasheet/trailing.rs:129`), `ExportReportPdf` only from the report print preview (`report_design/preview.rs:85`); no backstage page | **misplaced — no ribbon entry** (M157) |
| Linked Table Manager | — | read-only link inventory (phase 100), never executes | deliberate divergence (§3 row 6 family: no execution) |

### 8.4 Database Tools

| Access group | Commands | Where they are reachable today | Verdict |
|---|---|---|---|
| Relationships | Relationships | ribbon → the mapper pane | conform |
| Queries | SQL View / Expression Builder | carried as a **second group captioned "Queries"** next to the create-side one; Access keeps both inside query design and control sources | **misplaced + duplicate caption** (M156 placement, L76 naming) |
| Compact and Repair Databases | Compact | Backstage → Info (`backstage/info.rs:99`) | conform (Access carries it in both File ▸ Info and this tab; ours has the File side only) |
| Analyze — Migration readiness | our own surface | ribbon → readiness window | deliberate divergence (§3.1 family: our surface), naming see L76 |

### 8.5 Contextual tabs

Access's contextual Design tabs carry the design tools (control palette,
field list, tools) and open the property sheet. DataCraft's four contextual
tabs carry the Views group alone (`ribbon.rs:96-104`), while the palette,
control content and control properties render as a right-hand column beside
the canvas (`form_design.rs:40-57`, `report_design.rs:45,82`).

**Verdict: misplaced** — the tab built for the tools is empty and the tools
read as an undifferentiated column (M156).

### 8.6 Commands with no UI entry point at all

| Command family | Status |
|---|---|
| `PreviewWrite` / `ApplyWrite` / `RollbackWrite` / `DiscardWrite` | headless-only by decision (L26), not an affordance |
| everything else in the enum | reachable through a ribbon action, a context menu, a tool window or the backstage — the gaps above are placement, not existence |

### 8.7 Recorded decisions (step 135.1)

- **D1 — Home depth:** fill Home with the four data-work groups over the
  existing vocabulary (the scope of M155). No new commands, no new state.
- **D2 — Designer surfaces:** the contextual tab takes the tools; the
  property sheet docks through the existing pane host (92.2). The canvas
  column itself is restructured only as far as snapshot/kittest checks can
  verify it — the visual judgement stays with the human after the phase.
- **D3 — Review form:** matrix-first (the human was away for the review
  window); the per-finding live review repeats the §L47 pattern when the
  build is next reviewed.
- **D4 — Density/typography:** out of scope for phase 135. The §L47
  conventions still apply; a separate pass owns them.

### 8.8 Not covered here

- Server sources and linked-table execution (ROADMAP §9, gated).
- Layout view, wizards, Object Dependencies (§5 candidates, still open).
- The visual law itself (colour, type scale, spacing) — §L47 territory.
