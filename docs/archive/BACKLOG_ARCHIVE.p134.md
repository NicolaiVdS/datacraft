# BACKLOG_ARCHIVE.p134.md — Shard (Phase 134, append-only)

> Created 2026-12-05T19:55 — home for item blocks archived in the context of Phase 134 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 134. Header is write-once — never edited.

---

### [x] L73 — Designer grids expose unlabelled inputs to AccessKit — 🟢
- **Location:** the QBE/form-designer grid inputs (`crates/datacraft-ui/src/qbe.rs`, `form_design.rs`, `design.rs`).
- **Problem:** the handbook capture (step 131.2) hit kittest's accessibility check: the query designer exposes eleven `TextInput`/`ComboBox`/`CheckBox` widgets without an accessible name, so a screen reader announces them unnamed. The capture works around it with `with_accessibility_check(false)`; the underlying UI gap stays.
- **Approach:** give every grid input an `AccessKit` label derived from its row/column (e.g. "Field, column 1"), then re-enable the accessibility check for the capture and let a kittest assertion cover the named widgets.
- **Acceptance:** the capture runs without `with_accessibility_check(false)`; a kittest test asserts the designer inputs carry their row/column names; no unlabelled input appears in the semantic tree of the QBE or designer surfaces.
- **Done:** phase 134.1 (commit 4e28c78) — QBE cells carry localized row + one-based column names; capture and parity harness run with the accessibility check enabled; a parity test pins the six roles

---

### [x] L74 — Handbook footer prints the page number without the total — 🟢
- **Location:** `docs/handbook/format.template.json` (footer commands), `scripts/build-user-handbook.ps1` (footer assertion).
- **Problem:** the plan promised a "page X of Y" footer. `insert.pageNumber {"format":"x of y"}` had no effect in wordcraft 0.20.1 (the footer keeps a plain PAGE field; the rendered handbook shows only the number). The footer command was removed rather than kept as dead configuration; the output is a plain page number.
- **Approach:** compose the footer explicitly - `insert.pageField`, a literal " of " and a `NUMPAGES` field via `fields.setCode` (or the WordCraft equivalent), then assert it through `inspect`; alternatively record the plain-number footer as the accepted form in USER-DOCS §10.
- **Acceptance:** the rendered PDF footer reads "X of Y" (or the limitation is recorded with the reason), and the build asserts the footer content.
- **Done:** phase 134.2 (commit 4e28c78) — PAGE + ' of ' + NUMPAGES footer, build asserts both fields and the separator; rendered PDF reads 'N of 109' (cover excluded)

## ✅ Done Index

> One-liner per completed item (details above).

- L73 — Designer grids expose unlabelled inputs to AccessKit — done (phase 134.1 (commit 4e28c78) — QBE cells carry localized row + one-based column names; capture and parity harness run with the accessibility check enabled; a parity test pins the six roles)
- L74 — Handbook footer prints the page number without the total — done (phase 134.2 (commit 4e28c78) — PAGE + ' of ' + NUMPAGES footer, build asserts both fields and the separator; rendered PDF reads 'N of 109' (cover excluded))
