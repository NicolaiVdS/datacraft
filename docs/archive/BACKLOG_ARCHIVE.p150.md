# BACKLOG_ARCHIVE.p150.md — Shard (Phase 150, append-only)

> Created 2026-12-08T00:15 — home for item blocks archived in the context of Phase 150 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 150. Header is write-once — never edited.

---

### [x] H71 — Primary key is not a first-class model: the designer cannot mark one and Access PKs degrade to unique indexes — 🟠
- **Location:** `crates/datacraft-types/src/properties.rs` (`IndexMode`, `FieldProperties`), `crates/datacraft-jet/src/jet/index.rs` (`JetIndex::primary`, `index_mode` line 67, `build_section` line 89, `encode_section` logical block[23]), the TDEF index emission in `crates/datacraft-jet/src/jet/`, `crates/datacraft-core/src/schema/` (`TableDef` and the sidecar document), `crates/datacraft-ui/src/design/mod.rs` (index picker), `crates/datacraft-sqlite/src/mapping.rs` / `ddl.rs` / `relationships.rs` / `alter.rs` (`PRAGMA table_info.pk`, `CREATE TABLE`), `crates/datacraft-storage/src/conversion/mod.rs`, `crates/datacraft-ui/src/relationships/canvas.rs` (cardinality from the index inventory).
- **Problem:** `IndexMode` has only `None`/`DuplicatesOk`/`NoDuplicates`; `build_section` hardcodes `primary: false`, and `JetIndex::index_mode()` maps a decoded primary-key index onto `NoDuplicates`, so an Access PK reads as a plain unique index and a rewrite can drop the primary flag. SQLite's `PRAGMA table_info.pk` ordinal is never surfaced. Neither the property sheet nor the sidecar can express "this is the primary key", although relationship creation already relies on a parent unique index for integrity.
- **Approach:** Model the primary key at table level (one field or an ordered column set) instead of overloading field-level `IndexMode`; persist it in the sidecar; emit the Jet logical-index `0x01` primary flag in `build_section`; map `PRAGMA table_info.pk` both ways and emit `PRIMARY KEY` in `CREATE TABLE`, preserving it across the relationship rebuild and `ALTER TABLE` paths; expose it in the designer's index/property picker and the relationships canvas; carry it through conversion, compact and rename. Field-level unique semantics stay unchanged.
- **Acceptance:** A table designed with a PK re-opens in the same session with the PK intact; a DataCraft-written Jet4/ACE file reports the PK to the DAO oracle and on re-read; an Access file's PK survives row write, rename and compact with the index flags unchanged; SQLite reports `pk=1` after create, rename, relationship rebuild and `ConvertDatabase`; duplicate PK values are refused; canonical verification set green.
- **Found:** ArtCraft relational-database brief review, 2026-12-07.
- **Packaged:** phase 150 (2026-12-07).
- **Done:** done in 49c7dc5/d5bc145 (phase 150.1/150.2); DAO oracle re-read confirmed TABLE: People PK: id

---

### [x] M177 — Form and report record sources accept only tables, never queries — 🟡
- **Location:** `crates/datacraft-core/src/forms/mod.rs` (`set_form_source`, `binding_error` against `db.tables`), `crates/datacraft-core/src/reporting/reports.rs` (`set_report_source`, report binding whitelist), `crates/datacraft-core/src/reporting/preview.rs`, `crates/datacraft-ui/src/design/designer_palette.rs` (record-source selector), `crates/datacraft-ui/src/flows.rs` (`SetFormSource`/`SetReportSource`).
- **Problem:** The brief asks for data-entry forms and reports "on top of tables or queries"; the binding whitelist resolves a source only through `db.tables`, so a QBE/sidecar query or a native saved query cannot be a record source. Combo boxes already accept a table *or* query row source (`forms/controls.rs`), so the precedent exists but does not reach the form/report source.
- **Approach:** Resolve the source name against tables first, then sidecar and native queries; execute through the existing query path (`datacraft-query` QBE/native execution) and derive the binding schema (field names and kinds) from the query's projected columns so binding, grouping and aggregates work unchanged; treat a query-sourced form as read-only (writes answer a precise refusal) and document that decision; keep table sources byte-for-byte unchanged.
- **Acceptance:** A form and a report over a QBE query render, navigate and filter the query's rows; field binding and report grouping validate against the query's columns with precise refusals for unknown fields; editing a query-sourced form refuses with a reason instead of writing; native saved queries outside the qualified dialect refuse as they already do when run; table-sourced designs keep their current contracts; canonical verification set green.
- **Found:** ArtCraft relational-database brief review, 2026-12-07.
- **Packaged:** phase 150 (2026-12-07).
- **Done:** done in ea0d60e (phase 150.3)

---

### [x] M178 — No print path: reports are previewed and exported to PDF, never sent to a printer — 🟡
- **Location:** `crates/datacraft-core/src/reporting/preview.rs` (paginated page model), `crates/datacraft-core/src/pdf.rs`, `crates/datacraft-ui/src/report_design/preview.rs` (the Export PDF… toolbar), `crates/datacraft-core/src/command/command_enum.rs` (`ExportReportPdf`), `README.md` and `docs/COMPATIBILITY.md` (the PDF row names "printing" as out of scope).
- **Problem:** The brief asks for printable reports; today the only output is a PDF file. There is no print command on the bus, no OS print dialog, no printer/page-setup surface, and the preview toolbar offers no Print action.
- **Approach:** Decide the seam first: the core stays platform-pure, so render the same paginated page sequence and hand it to a print port — either a UI-owned seam that sends a temporary PDF to the platform spooler (`StartDoc`/`lpr`/`lp`) behind the existing request/answer channel pattern, or a dedicated crate (Medium gate: dependency). One bus command (`PrintReport`) with the preview's page count, a cancel that writes nothing, and the precise no-printer/unwritable-spool refusals; no async runtime, no rendering code in paint sites.
- **Acceptance:** The report preview offers Print and dispatches exactly one command; the printed page count equals the preview's and the PDF export's for grouped reports; cancelling writes nothing and raises no failure; a build without the print port answers a precise `Unsupported`; `docs/FEATURES.md`, `docs/COMPATIBILITY.md`, the README matrix and the CHANGELOG record the new row; canonical verification set green.
- **Found:** ArtCraft relational-database brief review, 2026-12-07.
- **Packaged:** phase 150 (2026-12-07).
- **Done:** done in 4d33da6/b979376 (phase 150.5/150.6, ADR-11)

---

### [x] M179 — QBE query has no SQL view; the SQL window is standalone and cannot show the builder's statement — 🟡
- **Location:** `crates/datacraft-query/src/qbe.rs` and `query_criteria.rs` (the model), `crates/datacraft-core/src/qbe_dispatch.rs`, `crates/datacraft-ui/src/windows/sql_window.rs`, `crates/datacraft-core/src/core/sql.rs` (`where_equality`/`simple_equality` — the existing SQL-to-predicate direction).
- **Problem:** The brief asks for a visual query designer plus a SQL view. The QBE grid persists a model and executes it in memory, while the SQL window runs independent free-form `SELECT`/`WITH` text over the shadow or native dialect — a saved query cannot be inspected or copied as SQL, and an existing SQL-only user has no path from the builder to the statement.
- **Approach:** Add a pure renderer from the QBE model (source tables/joins, projected fields, criteria map, sorts, limit) to the source's dialect — native SQLite or the shadow dialect the snapshot already names — quoting identifiers through the schema whitelist and values through the criteria parser's encoding. Show it read-only in a SQL section of the query window; execution stays on the existing `RunSql` gate if offered at all. The model remains the single source of truth; no SQL-to-QBE import in this item.
- **Acceptance:** A QBE query with criteria and sort renders SQL whose execution result matches the QBE run row-for-row on a SQLite and a Jet source; hostile schema names stay correctly quoted; the rendered text names its dialect; a model the renderer cannot express answers precisely instead of emitting wrong SQL; canonical verification set green.
- **Found:** ArtCraft relational-database brief review, 2026-12-07.
- **Packaged:** phase 150 (2026-12-07).
- **Done:** done in c681e1b (phase 150.4)

---

### [x] L88 — Starter templates stop at blank/contacts/inventory/bike_shop: the requested expenses template is missing — 🟢
- **Location:** `crates/datacraft-core/src/templates.rs` (`templates()`, `blank()`, `contacts()`, `inventory()`, `bike_shop()`), `crates/datacraft-storage/src/samples.rs`, `samples/manifest`, `docs/FEATURES.md` (samples & templates row), the handbook template references, and the backstage template cards (`crates/datacraft-ui/src/backstage/new_database.rs`).
- **Problem:** The brief lists contacts, inventory and expenses; the registry ships blank, contacts, inventory and the bike-shop demo. A small-business user asking for expense tracking has no starter at all.
- **Approach:** Add an `expenses` template — an `Expenses` table (date, category, amount/currency, vendor, notes) plus a `Categories` lookup table and one relationship with referential integrity — with deterministic fixed values and dates, materializing to both Jet4 and SQLite through `CreateDatabaseFromTemplate`, a regenerated sample and manifest entry, and the title the backstage card renders.
- **Acceptance:** `CreateDatabaseFromTemplate { template: "expenses" }` opens with the expected tables, rows and relationship in both families; `make_samples --check` stays byte-identical on re-run; the backstage New page shows the card; `docs/FEATURES.md` lists it; canonical verification set green.
- **Found:** ArtCraft relational-database brief review, 2026-12-07.
- **Packaged:** phase 150 (2026-12-07).
- **Done:** done in 95dfa32 (phase 150.7)

## ✅ Done Index

> One-liner per completed item (details above).

- H71 — Primary key is not a first-class model: the designer cannot mark one and Access PKs degrade to unique indexes — done (done in 49c7dc5/d5bc145 (phase 150.1/150.2); DAO oracle re-read confirmed TABLE: People PK: id)
- M177 — Form and report record sources accept only tables, never queries — done (done in ea0d60e (phase 150.3))
- M178 — No print path: reports are previewed and exported to PDF, never sent to a printer — done (done in 4d33da6/b979376 (phase 150.5/150.6, ADR-11))
- M179 — QBE query has no SQL view; the SQL window is standalone and cannot show the builder's statement — done (done in c681e1b (phase 150.4))
- L88 — Starter templates stop at blank/contacts/inventory/bike_shop: the requested expenses template is missing — done (done in 95dfa32 (phase 150.7))
