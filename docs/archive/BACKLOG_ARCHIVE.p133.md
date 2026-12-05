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

## ✅ Done Index

> One-liner per completed item (details above).

- M152 — Change-class CI scoping: docs-only pushes run a docs gate, not the full matrix — done (phase 132 (commits f12642c..d303fb1, closure 77cc144); CI 47496579244 green, docs-only run 47500567821 verified the short path)
- M153 — Handbook screenshots: automated capture from the real shell and a drift gate — done (phase 131 (commits 8443cb6..e1147a9, closure 2abe3f0); ten scenes rendered, screenshots run 47498843624 and CI 47498843557 green)
