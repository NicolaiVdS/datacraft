# BACKLOG_ARCHIVE.p114.md — Shard (Phase 114, append-only)

> Created 2026-12-01T16:04 — home for item blocks archived in the context of Phase 114 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 114. Header is write-once — never edited.

---

### [x] M141 — Documentation contradicts shipped phases 96-113 (format, benchmark, architecture and roadmap claims) — 🟡
- **Location:** `docs/FORMAT-JET.md` (index policy/capacity, Jet3, build/LANGID, alter/drop, collation, offsets), `docs/BENCHMARKS.md` (106.6 leftover, gap 2, 10k contradiction), `docs/ARCHITECTURE.md` (§3 diagram, §4 crate graph, §5 GUI batch, §6 write inventory, §13 phase mapping), `docs/ROADMAP.md` (§6/§7/§8/§11/§16/§18/§21-§23, §17 numbers).
- **Problem:** The audit of 2026-12-01 found the core reference documents contradicting shipped behaviour: index B-tree pages are described as unwritten (`first_dp` = 0) although 106/113 write, split and free them; FORMAT-JET's leaf capacity (~602 x 13 B over a 3616 B area) is arithmetically impossible (real ~401 x 9 B) and 100k rows is called two-level (now three); BENCHMARKS keeps the 106.6 refusal and gap 2 ('the B-tree is two-level, M140 owns the fix') as present state directly under the 113.3 success record; ARCHITECTURE §13 stops at phase 78 and its §4 graph omits `datacraft-xlsx`; ROADMAP still calls xlsx/.ods writes 'later phase', datasheet/designer stages open and the index leaves the largest writer risk.
- **Approach:** Rewrite the statements against the code, do not append corrections - one truth per claim. Keep the historical measurement records but label them explicitly (106.6 refusal = historical, 113.3 = current). Every changed claim names its evidence file/test so the next audit can verify it mechanically. No code changes in this item.
- **Steps:** 114.1 FORMAT-JET (index policy, capacities, Jet3, build/LANGID, alter/drop, collation, offsets); 114.2 BENCHMARKS (history marks, gap 2 close, 10k contradiction, title/status); 114.3 ARCHITECTURE + ROADMAP (xlsx graph, §5 batch path, §6 inventory, §13 79-113, ROADMAP stages 6/7/8/11/16/18/21-23, §17 counts).
- **Acceptance:** No audited claim in these five documents contradicts the shipped code (spot-check per claim against the named test/module); the 113.3 numbers stand as the current record and the 106.6 refusal is marked historical; ARCHITECTURE §13 maps every completed phase 1-113; ROADMAP stage rows name delivered phases where the code shipped them.
- **Found:** documentation audit against the code, 2026-12-01 (phases 96-113 drift).
- **Done:** steps 114.1-114.3 - 85c7a3e (FORMAT-JET), 0cecbc0 (BENCHMARKS), 76b16db (ARCHITECTURE/ROADMAP)

---

### [x] M142 — User-facing docs, gates and crate pages drift from CI and the published family — 🟡
- **Location:** `README.md` (5 dead matrix anchors, SQLite 'schema alteration unsupported', CSV write intro, ACE-oracle limit, Convert scope, SQL-window source list), `docs/COMPATIBILITY.md` (2026-11-30 stamp/run id, missing rows for 103/104/107, template twins), `docs/FIXTURE-SOURCES.md` (mislabelled `testV2000.mdb` row, six phantom 'pins', duplicate password row), `docs/TESTING.md` + `docs/CONTRIBUTING.md` (rustdoc gate, 3 vs 6 required-features, nonexistent port_contract/infer paths), `docs/PUBLISHING.md` (PLAYBOOK §9, Next-version note, cli publish status, core feature list), `THIRD-PARTY-NOTICES.md` (arboard/rfd/rust_xlsxwriter/spreadsheet-ods, link/damage fixtures), `AGENTS.md` §4 + `docs/CONTRIBUTING.md` (both point at a PLAYBOOK §5 token list the generic method file does not contain), all `crates/*/README.md` (0.2.0 versions; storage sniffing; expr formatter; sqlite WAL/STRICT/view writes; mcp xlsx; jet scope; xlsx status block), `crates/datacraft-core/src/lib.rs:3` ('future MCP').
- **Problem:** The audit of 2026-12-01 found the user-facing entry points and the gate/publishing docs stale: README links to a matrix anchor that no longer exists and claims SQLite cannot alter schema after create (108 ships ALTER TABLE); README/COMPATIBILITY deny an ACE oracle that CI runs and the same file's evidence column names; COMPATIBILITY has no row for the shipped AnalyzeApp, referential enforcement or cascades and its verification run predates 112/113; FIXTURE-SOURCES labels the Access-touched file with the pristine file's row; TESTING/CONTRIBUTING omit the rustdoc gate AGENTS makes binding and cite files that do not exist; PUBLISHING points at a PLAYBOOK section that does not exist, the changelog lacks the required Next-version note and cli's publish status is undocumented; THIRD-PARTY-NOTICES omits four linked runtime crates; ten crate READMEs (the crates.io pages) say 0.2.0 and several describe a shipped capability wrongly.
- **Approach:** Correct every statement against the code/CI and name the evidence in place; add the missing COMPATIBILITY rows with their suites; re-date the matrix to the phase-113 gate and name a CI run that actually covers 112/113 (or state the local-only verification honestly); update the crate READMEs to 0.2.2 and the real public surface; list arboard/rfd/rust_xlsxwriter/spreadsheet-ods and the link/damage fixtures in NOTICES; restore the `*Next version: 0.2.3*` note. The banned-token pointer is fixed at the citing documents (name the four tokens and `ci.yml` as the enforcement) - the PLAYBOOK stays the project-independent method file and is not forked with a project-specific list. No behaviour change.
- **Steps:** 114.4 README, COMPATIBILITY, FIXTURE-SOURCES; 114.5 TESTING, CONTRIBUTING, PUBLISHING, the AGENTS/CONTRIBUTING token pointer, THIRD-PARTY-NOTICES, all crate READMEs.
- **Acceptance:** Every README anchor resolves; no README/COMPATIBILITY claim contradicts a shipped command or capability (spot-check against the named suite); COMPATIBILITY carries evidence rows for 103/104/107 and a date/run matching its content; every published crate README names 0.2.2 and its real public surface; NOTICES names every runtime dependency linked by the shipped binaries; the Unreleased section carries its Next-version note; the token rule is stated where it is enforced.
- **Found:** documentation audit against the code, 2026-12-01.
- **Done:** steps 114.4-114.5 - 3dc88db (README/COMPATIBILITY/FIXTURE-SOURCES), cdb9ea3 (gates, publishing, crate pages)

---

### [x] L68 — Living-doc status and dated UI records are unmarked (M140, 68.6, checkpoint line, UI audit) — 🟢
- **Location:** `PROGRESS.md` (header checkpoint line), `BACKLOG.md` (M140 open, M15 Done Index tail), `docs/UI-REFERENCE-AUDIT.md` and `docs/UI-DESIGN-REVIEW.md` (dated records without a status banner), `crates/datacraft-core/src/lib.rs` (comment; fixed with M142).
- **Problem:** The living documents and the two dated UI records did not state their own status: PROGRESS named a checkpoint that AGENTS §11 already passed twice, M140 sat open with all three steps done, 68.6 stayed blocked although its item M78 is archived done, and both UI documents read as live work lists although their findings live in archived items.
- **Approach:** The PROGRESS header is corrected (113 done, next 118); M140 is archived with its commit references; the two UI records carry dated status banners and their still-open candidates are consolidated in L69. Two entries are deliberately **not** rewritten: 68.6 cannot be updated because the tool refuses status changes on an archived phase (the archived M78 item is the closure), and the M15 Done Index line is the historical note written when that item closed (M139's line records the index-page closure). Both are append-only history, not live state.
- **Steps:** 114.6 living-doc status and historical-record banners.
- **Acceptance:** `docs_validate` is clean; PROGRESS names the checkpoint AGENTS §11 records; M140 is archived; both UI records carry an explicit historical status; the remaining UI candidates have one owner (L69); no archived block was edited and no tool-managed row was hand-written.
- **Found:** documentation audit against the code, 2026-12-01.
- **Done:** step 114.6 - de9106f (UI records dated, L69 opened; 68.6/M15 kept as append-only history)

---

### [x] F22 — FEATURES.md drift missed by the phase-114 packaging (fixed in the 114.7 sweep) — 🟢
- **Location:** `docs/FEATURES.md` (index row, Import File state, drop row, cascade editor, zoom range, ACE fixture count); `BACKLOG.md`/`PROGRESS.md` packaging.
- **Problem:** The documentation audit of 2026-12-01 found `docs/FEATURES.md` stale in six places (it carried the pre-106 `first_dp` = 0 index claim, called Import File a planned feature, omitted index-page drops and the cascade editor, quoted a zoom range that differs from the stored contract and undercounted the ACE fixtures). Phase 114 packaged M141/M142 without a FEATURES step although the audit listed the file, so the fix rides the 114.7 consistency sweep as an inline fix.
- **Approach:** Correct the six statements against the code (106.3/106.4/113.1, 58.1, 106.5, 107.2, `settings.rs`, `fixtures/manifest`); no behaviour change.
- **Acceptance:** No FEATURES claim contradicts a shipped phase; the packaging gap is recorded here and in the phase verification.
- **Found:** 114.7 gate consistency sweep, 2026-12-01.
- **Done:** fixed inline in 88f7e77 during the 114.7 sweep (six FEATURES statements corrected); packaging gap recorded

## ✅ Done Index

> One-liner per completed item (details above).

- M141 — Documentation contradicts shipped phases 96-113 (format, benchmark, architecture and roadmap claims) — done (steps 114.1-114.3 - 85c7a3e (FORMAT-JET), 0cecbc0 (BENCHMARKS), 76b16db (ARCHITECTURE/ROADMAP))
- M142 — User-facing docs, gates and crate pages drift from CI and the published family — done (steps 114.4-114.5 - 3dc88db (README/COMPATIBILITY/FIXTURE-SOURCES), cdb9ea3 (gates, publishing, crate pages))
- L68 — Living-doc status and dated UI records are unmarked (M140, 68.6, checkpoint line, UI audit) — done (step 114.6 - de9106f (UI records dated, L69 opened; 68.6/M15 kept as append-only history))
- F22 — FEATURES.md drift missed by the phase-114 packaging (fixed in the 114.7 sweep) — done (fixed inline in 88f7e77 during the 114.7 sweep (six FEATURES statements corrected); packaging gap recorded)
