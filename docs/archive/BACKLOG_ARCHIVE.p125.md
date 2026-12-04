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

---

### [x] M143 — User handbook: write the 37 pages of the concept (M1–M5) — 🟡
- **Location:** `docs/user/` (sources), `docs/USER-DOCS.md` (concept); the German edition and package live in `.zcode/docs-concept/` as local artifacts
- **Problem:** the roadmap's third ring ("Discoverability & onboarding") is open — All 37 planned pages exist in English (entry page, four getting-started, six core-task how-tos, three limit/reference pages, five tutorials, six further how-tos, five explanation pages and seven M5 reference pages). The German edition is deliberately not started; the release package rebuild is the last acceptance item.
- **Scope:** M1–M5 of `docs/USER-DOCS.md` §9, English sources, the four generated reference pages behind a CI drift check, definition of done in §8; a German edition follows only after the English tree is complete
- **Done when:** all 37 pages pass §8, the generated pages are checked by CI, and the release package rebuilds from the sources alone
- **Progress:** M1 is complete (phase 124: install, concepts, glossary; index map and first-steps refreshed). M2 is complete (phase 125.1: the six core-task how-tos; two first-steps sentences corrected as F25). M3 is complete (phase 125.2: errors, limitations, files-and-sidecar). M4 is complete (phase 125.3: five tutorials, six further how-tos, five explanation pages; the concept page count corrected as F26). M5 is complete (phase 125.4: seven reference pages, four of them generated behind `cargo test` drift pins in the UI, CLI and MCP crates). Next is 125.5 — package rebuild, German-edition decision, phase gate.
- **Packaged:** phase 125 (steps 125.1–125.5: M2–M5, package rebuild, German-edition decision) (2026-12-04).
- **Done:** done in phase 125 (commits 7aaeaaa, eed90f6, 196579b, a4cd57a, e9b25c6; phase close c9f01bb): all 37 English pages exist, the four generated pages are pinned by cargo test drift checks, and the 0.2.3 package rebuilt with 37 Markdown sources, 72 DOCX pages / 21 108 words, checksum manifest verified; the German edition is a recorded deferred decision (USER-DOCS §11)

---

### [x] F27 — Inline fix: the handbook M5 list named a tool instead of the keyboard page — 🟢
- **Location:** `docs/USER-DOCS.md` §9 (M5 row).
- **Problem:** The M5 page list read "generators, ui-map, dialogs, data-types, expressions, cli, mcp" — seven entries, but `generators` is tooling, while the fixed tree's seventh page is `keyboard-shortcuts`. The count had been corrected to 7 in F26; the list still named the wrong item.
- **Fix:** M5 now names `keyboard-shortcuts` instead of `generators`; the generated page itself is pinned by the UI drift test.
- **Acceptance:** The M5 list matches §5 and the seven committed reference pages.
- **Found:** the phase-125 package review, 2026-12-04.
- **Done:** done in `bda6546` (M5 now lists keyboard-shortcuts instead of generators; seven pages match §5 and the committed tree)

## ✅ Done Index

> One-liner per completed item (details above).

- F25 — Inline fix: first-steps claimed header-click sort and that Discard throws staged edits away — done (done in `7aaeaaa` (step 125.1: first-steps now names the header menu for sorting and says Discard keeps the staged edits; Esc discards the active record))
- F26 — Inline fix: the handbook concept counted 35 pages while its own tree has 37 — done (done in `196579b` (step 125.3: §5/§9 and M143 now count 37 pages / 16 M4 / 7 M5, matching the fixed tree))
- M143 — User handbook: write the 37 pages of the concept (M1–M5) — done (done in phase 125 (commits 7aaeaaa, eed90f6, 196579b, a4cd57a, e9b25c6; phase close c9f01bb): all 37 English pages exist, the four generated pages are pinned by cargo test drift checks, and the 0.2.3 package rebuilt with 37 Markdown sources, 72 DOCX pages / 21 108 words, checksum manifest verified; the German edition is a recorded deferred decision (USER-DOCS §11))
- F27 — Inline fix: the handbook M5 list named a tool instead of the keyboard page — done (done in `bda6546` (M5 now lists keyboard-shortcuts instead of generators; seven pages match §5 and the committed tree))
