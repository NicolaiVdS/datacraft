# PROGRESS_ARCHIVE.p129.md — Shard (Phase 129, append-only)

> Created 2026-12-05T00:02 — home for the detail block of Phase 129 on completion.
> Contains: Phase 129 — Surface fixes from the M2 pass (M150, L72). Header is write-once — never edited.

---

### Phase 129 — Surface fixes from the M2 pass (M150, L72)

**Scope (Steps):**

- **129.1 Datasheet header plain click cycles the sort (Ascending → Descending → None) as one SetTableSort per click, pinned by a kittest (M150)**
- **129.2 Open page's Browse… filter lists Excel workbooks (.xlsx/.xlsm/.xls/.xlsb) and a UI test pins the extension list (L72)**
- **129.3 Documentation (handbook and FEATURES) and phase gate (M150, L72)**
**Verification:** header click cycles Ascending→Descending→None with a kittest; the open picker lists xlsx/xlsm/xls/xlsb with a pinned suffix test; handbook and FEATURES agree; cargo fmt and both focused tests green (checkpoint: c380ba9)
