# BACKLOG_ARCHIVE.p125.md — Shard (Phase 125, append-only)

> Created 2026-12-04T20:47 — home for item blocks archived in the context of Phase 125 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 125. Header is write-once — never edited.

---

### [x] F25 — Inline fix: first-steps claimed header-click sort and that Discard throws staged edits away — 🟢
- **Location:** `docs/user/getting-started/first-steps.md` ("Sorting and filtering live on the column header" and the Pending Changes paragraph).
- **Problem:** Two sentences contradicted the shipped UI: a plain header click does not sort (only the header menu does; the UI gap is M150), and **Discard** in the Pending Changes window closes the window but keeps the staged edits (`Discard keeps every staged edit; you can submit again.`). Both were found while writing the M2 how-tos; the handbook now states the menu path and the keep-on-discard behaviour, and `Esc` as the active-record discard.
- **Fix:** Two sentence corrections in `docs/user/getting-started/first-steps.md`, delivered with the 125.1 step commit.
- **Acceptance:** The corrected sentences match `submit.rs`/`edit_batch.rs` and the header behaviour; the sort claim stays out until M150 decides it.
- **Found:** writing the M2 how-tos, 2026-12-04.
- **Done:** done in `7aaeaaa` (step 125.1: first-steps now names the header menu for sorting and says Discard keeps the staged edits; Esc discards the active record)

---

### [x] F26 — Inline fix: the handbook concept counted 35 pages while its own tree has 37 — 🟢
- **Location:** `docs/USER-DOCS.md` §5 and §9, `BACKLOG.md` M143.
- **Problem:** §5 said "35 pages including the entry page" and then listed four getting-started, five tutorials, twelve how-tos, ten reference and five explanation pages — 37 with the entry page. The milestone table repeated the mismatch (M4 15 instead of 16, M5 6 instead of 7). The M143 acceptance ("all 35 pages pass") was therefore not decidable against the fixed tree.
- **Fix:** §5 and §9 now say 37 / 16 / 7; the M143 title, Problem and Done-when use 37. The tree itself is unchanged — the counts were the only drift.
- **Acceptance:** The counts in §5, §9 and M143 agree with the index map and the milestone sum (5 + 6 + 3 + 16 + 7 = 37).
- **Found:** writing the explanation pages, 2026-12-04.
- **Done:** done in `196579b` (step 125.3: §5/§9 and M143 now count 37 pages / 16 M4 / 7 M5, matching the fixed tree)

## ✅ Done Index

> One-liner per completed item (details above).

- F25 — Inline fix: first-steps claimed header-click sort and that Discard throws staged edits away — done (done in `7aaeaaa` (step 125.1: first-steps now names the header menu for sorting and says Discard keeps the staged edits; Esc discards the active record))
- F26 — Inline fix: the handbook concept counted 35 pages while its own tree has 37 — done (done in `196579b` (step 125.3: §5/§9 and M143 now count 37 pages / 16 M4 / 7 M5, matching the fixed tree))
