# BACKLOG_ARCHIVE.p133.md — Shard (Phase 133, append-only)

> Created 2026-12-05T11:30 — home for item blocks archived in the context of Phase 133 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 133. Header is write-once — never edited.

---

### [x] M152 — Change-class CI scoping: docs-only pushes run a docs gate, not the full matrix — 🟡
- **Location:** `.github/workflows/ci.yml` (preflight outputs, job gates, new `docs-check`), `scripts/ci_scope.py` + `scripts/tests/test_ci_scope.py`, `scripts/docs_links.py` + `scripts/tests/test_docs_links.py`, `docs/PUBLISHING.md` (required-check list), `CONTRIBUTING.md`.
- **Problem:** every push runs the full three-OS matrix, coverage, oracle and AppImage. A docs-only push (archive moves, handbook pages, README) pays ~20-30 runner minutes while no Rust changed - and the docs themselves are checked by nothing: `docs/USER-DOCS.md` §8.9 claims "links resolve (CI-checked)", but no link check exists, and a hand-edited generated reference page is only caught inside `cargo test`.
- **Approach:** classify the changed files of the whole push range (`before..after`; PR: `base...HEAD`) into docs-only vs code with a self-tested script; gate the heavy jobs with `if: needs.preflight.outputs.docs_only != 'true'` (skipped jobs still report and count as success for required checks - never use workflow-level `paths-ignore`, it leaves required checks pending); add a `docs-check` job that always runs the markdown link/anchor/image check and, on docs-only pushes, the generated reference parity (`cargo test -p datacraft-ui -p datacraft-cli -p datacraft-mcp --test user_reference`); add it to the required-check list. Fail-safe: empty or unknown range = full run; any path outside `docs/**`, root `*.md`, `LICENSE*`, `NOTICE`, `assets/**/README.md` = code.
- **Acceptance:** a docs-only push runs only `preflight` + `docs-check`; a code+docs push stays full; a broken link and a hand-edited generated page each fail `docs-check`; `docs/PUBLISHING.md` names the new required check; `docs_validate` clean.
- **Done:** phase 132 (commits f12642c..d303fb1, closure 77cc144); CI 47496579244 green, docs-only run 47500567821 verified the short path

---

### [x] M153 — Handbook screenshots: automated capture from the real shell and a drift gate — 🟡
- **Location:** `crates/datacraft-ui/Cargo.toml` (dev-dependency features `wgpu`/`snapshot`, `[[example]]`), `crates/datacraft-ui/examples/doc_screenshots.rs`, `crates/datacraft-ui/doc-screenshots.json`, `scripts/doc-screenshots.py` + tests, `docs/user/images/**`, `.github/workflows/screenshots.yml`, `kittest.toml`, `scripts/build-user-handbook.ps1`.
- **Problem:** the user handbook carries no GUI evidence. The one README screenshot was captured by hand (phase 79) and the Markdown-to-DOCX importer drops images entirely, so neither GitHub nor Word/PDF shows what the interface looks like; renamed labels or moved panels go unnoticed by prose review.
- **Approach:** render the real `App` through `egui_kittest` (existing harness, headless wgpu with software rasterizers) at a fixed size/theme/English locale on the shipped Bike Shop sample; one feature-gated `doc_screenshots` example with `check`/`update` modes; scene-to-area mapping in `doc-screenshots.json` so a PR only checks the affected areas (unmapped UI file or shared chrome = all), with a full run on `main`, on dispatch and in the handbook build; deploy the images from `docs/user/images/` and embed them in the handbook.
- **Acceptance:** a shift in a designer surface fails only the affected scenes in the `screenshots` workflow, an unmapped UI file widens to a full run; `main` and dispatch run full; the committed images are the generator's output within the pinned tolerance; the handbook build fails on a missing or stale image; no local `cargo test --workspace` needs a GPU.
- **Done:** phase 131 (commits 8443cb6..e1147a9, closure 2abe3f0); ten scenes rendered, screenshots run 47498843624 and CI 47498843557 green

---

### [x] M154 — Handbook typography: parts, TOC, callouts, captions and FAQ in DOCX/PDF — 🟡
- **Location:** `scripts/build-user-handbook.ps1`, new `scripts/handbook_prep.py` + tests, new `docs/handbook/format.json`, `docs/USER-DOCS.md` (§5 tree, §10 typesetting), `docs/user/**` (callouts, tips, FAQ page), `CONTRIBUTING.md`.
- **Problem:** the handbook is 37 pages concatenated into one flat stream with headings demoted, links stripped and no cover, contents, page breaks, headers or styles. `compact`/`docs` input therefore reads poorly in Word and PDF, and the current build has no structural verification beyond page and word counts.
- **Approach:** preprocess the Markdown (five parts as H1, pages as H2, figure markers, links kept, internal links rewritten to chapter references), convert, then apply a committed WordCraft command script (`docs/handbook/format.json`): cover, TOC with page numbers, chapter breaks, headers/footers, callout style from blockquotes, deterministic figure numbering plus `Caption` style (WordCraft's `SEQ` result does not resolve - verified), table header repetition; verify with `validate`, `inspect` assertions, page previews and `convert --strict`; add the FAQ page (38th) and a Tips section per how-to.
- **Acceptance:** the DOCX carries a cover, a TOC with page numbers and five parts over 38 chapters, callouts render as boxes, figures carry numbered captions and the PDF build fails on a missing glyph or picture; `docs/USER-DOCS.md` and the package reading order match; the package checksums verify.
- **Done:** phase 133 (commits 51559c8..c7f7a3e, closure 2abe3f0); handbook 108 pages / 38 chapters / ten captioned figures, CI 47502283768 green

---

### [x] L75 — Phase-128 documentation drift: no Unreleased entry and a limitations sentence still calling the canvas read-only — 🟢
- **Location:** `CHANGELOG.md` (Unreleased → Added) and `docs/user/reference/limitations.md` (the stale bullet sat at the end of "Datasheet and design view"; the corrected bullet belongs under "Relationships").
- **Problem:** Phase 128 shipped the editable relationship canvas (`825ec8e`) and refreshed FEATURES, ROADMAP, the how-to and the dialog reference, but two surfaces kept the pre-128 state. The Unreleased section carried no phase-128 entry although the changelog policy asks for one per completed phase, and `limitations.md` still said "A relationship canvas is a diagram, not an editable ER designer" - the exact opposite of what the window now does. Found while closing GitHub #1.
- **Approach:** Added the Unreleased `Added` entry (field boxes, PK/FK markers, crow's-foot cardinality, 50-200 % zoom, draggable and persisted boxes, selection-prefilled create, edge delete, all through the existing commands) and replaced the stale bullet with the remaining boundary under "Relationships": the canvas arranges the diagram but does not edit the schema behind it, and an existing relationship changes by delete and recreate.
- **Acceptance:** The Unreleased section carries the phase-128 entry in the surrounding style; the limitations page no longer contradicts the canvas; the documentation gate stays green.
- **Found:** post-phase review 2026-12-05, while closing GitHub #1 (phase 128's own gate missed both surfaces).
- **Done:** done in `dbca343` — the Unreleased section now carries the phase-128 canvas entry, and `limitations.md` names the real boundary under Relationships (boxes and fields are not editable there; delete and recreate changes a relationship)

---

### [x] F30 — Inline fix: the local coverage runner exported a stale profdata — 🟢
- **Location:** `scripts/coverage-local.ps1`.
- **Problem:** the runner calls `cargo llvm-cov --no-report`, which leaves raw profiles but does not merge them, and then exports lcov against `target/llvm-cov-target/datacraft.profdata`. When that file came from an older tree (phase 127 gate, 2026-12-05), the export silently scored 79.657 % instead of the true 96.231 %; two runs produced the same wrong number because the stale profile never changed.
- **Fix:** the runner now deletes the previous run's `.profraw` files, merges this run's profiles with `llvm-profdata merge` (response file, same sysroot as `llvm-cov`) and only then exports; `-SkipTests` keeps reusing the merged profile. Verified by a clean full run: 96.231 % (phase 127 gate).
- **Found:** phase 127 gate, 2026-12-05 (the coverage number disagreed with phase 126's 96.591 % on an unchanged workspace core).
- **Done:** fixed in `094f170` — the runner merges this run's raw profiles before the export; clean run 68906/71605 = 96.231 %

---

### [x] L69 — UI reference audit leftovers: five unfiled candidates (F11, Ctrl+N/O, datasheet click-to-add, First/Last, Expression embedding) — 🟢
- **Location:** `docs/UI-REFERENCE-AUDIT.md` §4 (the 2026-11-08 candidate list), `crates/datacraft-ui/src/keys.rs` (shortcuts), `crates/datacraft-core/src/ribbon.rs` (External Data group), `crates/datacraft-ui/src/datasheet*.rs` (first/last navigation, click-to-add), the Expression window (embedding).
- **Problem:** The point-in-time audit's §4 candidates were deliberately not filed (human decision 2026-11-08) and its §5 list has since been overtaken by delivered phases (export, compact/salvage, datasheet completeness, designer parity). Five candidates are still absent and unowned: F11 toggles the navigation pane (only the Home ribbon toggle exists); Ctrl+N/Ctrl+O are unbound (new/open live in the backstage only); the datasheet has no header double-click rename and no Click-to-Add trailing column (renaming runs through the design view); the record navigator has no First/Last buttons (Home/End work, and the form runtime got first/last in 91.12); the Expression window is standalone and not embedded into control sources or criteria; the ribbon group is called Import / Import File where Access documents Import & Link / New Data Source.
- **Approach:** A scope decision first (this item reopens only the filing question for these five, not the audit): either accept them as small UI-parity work items and package them, or record them as deliberate divergences in the audit. Nothing here is a defect against a shipped claim; the audit's delivered flows are already documented in FEATURES/COMPATIBILITY.
- **Acceptance:** Each of the five candidates ends in exactly one state: a packaged step, a filed item, or a recorded deliberate divergence with its rationale; `docs/UI-REFERENCE-AUDIT.md` carries a dated status banner saying which.
- **Found:** documentation audit against the code, 2026-12-01 (the audit's stale §4/§5 lists).
- **Packaged:** phase 127 (scope decision 127.1, parity steps 127.2–127.4, gate 127.5) (2026-12-04).
- **Done:** phase 127 (127.1–127.5): all five candidates shipped — F11 and Ctrl+N/Ctrl+O, the Import & Link / New Data Source naming (127.2), the datasheet header rename, Click to Add and First/Last (127.3), the Expression Builder embedding (127.4), gate (127.5); commits 1601b45, b4d71b0, ef5f5ff, 2bef311, c14dda0, aa64051, 0f16173, 4313345, 81f9e02, e92d6c7

---

### [x] F31 — Inline fix: datasheet/grid.rs crossed the 500-line gate after the 127.3 callbacks — 🟢
- **Location:** `crates/datacraft-ui/src/datasheet/grid.rs`.
- **Problem:** the field-callback rewiring in 127.3 left `grid.rs` at 501 lines; the local PowerShell line count read 493, so the CI hygiene job (`Hygiene gates`) failed the phase push while every local gate was green.
- **Fix:** the header pass construction and band call moved to `datasheet/grid_header.rs` (`HeaderBand` + `header_band`, returning total and frozen widths), the anchor/key gate and focus anchor to `grid_keys.rs` (`gated_keys`, `focus_anchor`); `grid.rs` is back to 497 lines with no behaviour change (commit `f51ee87`, UI suite and clippy green).
- **Found:** post-push CI run 47521296348, 2026-12-05.
- **Done:** fixed in `f51ee87` — grid_header.rs (header band) and grid_keys.rs (gate, focus anchor) take the excess; grid.rs 497 lines

## ✅ Done Index

> One-liner per completed item (details above).

- M152 — Change-class CI scoping: docs-only pushes run a docs gate, not the full matrix — done (phase 132 (commits f12642c..d303fb1, closure 77cc144); CI 47496579244 green, docs-only run 47500567821 verified the short path)
- M153 — Handbook screenshots: automated capture from the real shell and a drift gate — done (phase 131 (commits 8443cb6..e1147a9, closure 2abe3f0); ten scenes rendered, screenshots run 47498843624 and CI 47498843557 green)
- M154 — Handbook typography: parts, TOC, callouts, captions and FAQ in DOCX/PDF — done (phase 133 (commits 51559c8..c7f7a3e, closure 2abe3f0); handbook 108 pages / 38 chapters / ten captioned figures, CI 47502283768 green)
- L75 — Phase-128 documentation drift: no Unreleased entry and a limitations sentence still calling the canvas read-only — done (done in `dbca343` — the Unreleased section now carries the phase-128 canvas entry, and `limitations.md` names the real boundary under Relationships (boxes and fields are not editable there; delete and recreate changes a relationship))
- F30 — Inline fix: the local coverage runner exported a stale profdata — done (fixed in `094f170` — the runner merges this run's raw profiles before the export; clean run 68906/71605 = 96.231 %)
- L69 — UI reference audit leftovers: five unfiled candidates (F11, Ctrl+N/O, datasheet click-to-add, First/Last, Expression embedding) — done (phase 127 (127.1–127.5): all five candidates shipped — F11 and Ctrl+N/Ctrl+O, the Import & Link / New Data Source naming (127.2), the datasheet header rename, Click to Add and First/Last (127.3), the Expression Builder embedding (127.4), gate (127.5); commits 1601b45, b4d71b0, ef5f5ff, 2bef311, c14dda0, aa64051, 0f16173, 4313345, 81f9e02, e92d6c7)
- F31 — Inline fix: datasheet/grid.rs crossed the 500-line gate after the 127.3 callbacks — done (fixed in `f51ee87` — grid_header.rs (header band) and grid_keys.rs (gate, focus anchor) take the excess; grid.rs 497 lines)
