# BACKLOG_ARCHIVE.p129.md — Shard (Phase 129, append-only)

> Created 2026-12-05T00:02 — home for item blocks archived in the context of Phase 129 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 129. Header is write-once — never edited.

---

### [x] M150 — Datasheet header plain click does not sort (UI comment and FEATURES claim it does) — 🟡
- **Location:** `crates/datacraft-ui/src/datasheet/header.rs` (the `Sense::click()` block and its "the click also toggles the sort" comment; the shift-only branch at the bottom), `docs/FEATURES.md` datasheet row, `docs/user/getting-started/first-steps.md`.
- **Problem:** The header cell is click-sensed and the comment plus FEATURES say a plain header click sorts ascending/descending/clear, but no code path dispatches a sort on a plain click — only the header context menu's `Sort Ascending` / `Sort Descending` / `Clear Sort` entries call `SetTableSort`. The first-steps sentence claiming click-to-sort was wrong; it was corrected while writing the M2 how-tos (2026-12-04), so the handbook now teaches the menu path.
- **Approach:** Decide the intended behaviour. Parity proposal: implement the three-state cycle (Ascending → Descending → None) as exactly one `SetTableSort` dispatch per click, pin it with a kittest over the header, and restore the one-line handbook claim. The alternative is to drop the claim from FEATURES and the code comment and keep sorting menu-only.
- **Acceptance:** A plain header click cycles the sort (or the claim is removed from FEATURES and the code comment); a kittest proves the chosen behaviour; the handbook and FEATURES agree.
- **Found:** writing the sort/filter how-to, 2026-12-04.
- **Packaged:** phase 129.1 (header click-cycle sort, kittest) and 129.3 (docs/gate) (2026-12-04).
- **Done:** done in `c380ba9` (129.1: plain header click cycles Ascending→Descending→None, one SetTableSort per click, kittest ui_kittest_header_sort; handbook and FEATURES agree)

---

### [x] L72 — Open file picker hides Excel workbooks although they are a supported read source — 🟢
- **Location:** `crates/datacraft-ui/src/backstage/pages.rs` (`DATABASE_EXTENSIONS`), `docs/user/how-to/open-a-database.md`.
- **Problem:** The Open page's **Browse…** filter lists `mdb`, `accdb`, `sqlite`, `sqlite3` and `db`. Excel workbooks (`.xlsx`, `.xlsm`, `.xls`, `.xlsb`) are a supported read source and open through `OpenDatabase`, but the picker hides them, so a user must type or paste the path. The new how-to documents that workaround.
- **Approach:** Add the four workbook suffixes to the picker's filter (the picker is only a filter — detection stays magic/format based). Pin the extension list or the picker request in a UI test so a future source family cannot be forgotten silently; drop the workaround sentence from the how-to when it lands.
- **Acceptance:** **Browse…** lists Excel workbooks and they open with one click; the handbook no longer needs the type-the-path note.
- **Found:** writing the open-a-database how-to, 2026-12-04.
- **Packaged:** phase 129.2 (Excel suffixes in the open picker) and 129.3 (docs/gate) (2026-12-04).
- **Done:** done in `c380ba9` (129.2: DATABASE_EXTENSIONS lists xlsx/xlsm/xls/xlsb, unit test pins every supported suffix; the handbook workaround sentence is gone)

## ✅ Done Index

> One-liner per completed item (details above).

- M150 — Datasheet header plain click does not sort (UI comment and FEATURES claim it does) — done (done in `c380ba9` (129.1: plain header click cycles Ascending→Descending→None, one SetTableSort per click, kittest ui_kittest_header_sort; handbook and FEATURES agree))
- L72 — Open file picker hides Excel workbooks although they are a supported read source — done (done in `c380ba9` (129.2: DATABASE_EXTENSIONS lists xlsx/xlsm/xls/xlsb, unit test pins every supported suffix; the handbook workaround sentence is gone))
