# BACKLOG_ARCHIVE.p130.md — Shard (Phase 130, append-only)

> Created 2026-12-05T00:14 — home for item blocks archived in the context of Phase 130 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 130. Header is write-once — never edited.

---

### [x] M151 — Table design view cannot choose field kinds or edit properties/indexes — 🟡
- **Location:** `crates/datacraft-ui/src/design.rs` (grid and property sheet), `crates/datacraft-core/src/command.rs` (`AddField` / `SetFieldProperties`), `docs/FEATURES.md` design-grid row.
- **Problem:** The design grid shows `Data Type` and the property sheet shows caption, default, validation, input mask, format, required, zero-length and indexed, but the only design edits are add (always Short Text 50), rename, drop and the `Required` toggle. A GUI user cannot create a Number, Date/Time, Boolean, Currency or Memo field, cannot set a caption/default/validation rule, and cannot create or change an index; the full `TableDef`/`FieldDef` definitions exist only through the command vocabulary. The design-a-table how-to has to name this limit.
- **Approach:** A human scope decision first: (a) add a type picker to the grid and an editable property sheet (one `SetFieldProperties` per edit, capability-gated, kittest-pinned), or (b) record the headless-only schema surface as a deliberate divergence in FEATURES and the handbook. Option (a) keeps the GUI/MCP parity rule: every edit stays exactly one existing command.
- **Acceptance:** Either a user can create a table with at least Text, Number, Date/Time and Yes/No fields and set `Indexed` without the wire (every edit one command, kittest-pinned), or the divergence is recorded in FEATURES and the user handbook and this item closes.
- **Found:** writing the design-a-table how-to, 2026-12-04.
- **Packaged:** phase 130 (scope decision 130.1, field-kind picker 130.2, editable property sheet/index 130.3, gate 130.4) (2026-12-04).
- **Decision (2026-12-05, human):** GUI parity. The design grid gains a kind picker for new fields (Short Text, Number, Date/Time, Yes/No, Currency, Long Text) and the property sheet edits the field's properties and index state on Apply. Changing the kind of an existing field stays out of scope (no command; delete/recreate or a future item).
- **Done:** done in `a0d8266` (phase 130: kind picker for new fields, editable property sheet/index on Apply, kittest parity; existing-kind changes stay out of scope)

---

### [x] F28 — Inline fix: design view sheet was below the viewport and row clicks did not select the field — 🟢
- **Location:** `crates/datacraft-ui/src/design.rs`, pinned by `ui_kittest_design_parity.rs`.
- **Problem:** The field grid's own `ScrollArea` used `auto_shrink([false, false])`, so it filled the window height and pushed the property sheet and the edit rows below the viewport; at a normal window the sheet was unreachable. Separately, the row click reused the horizontal layout's response id, so clicking a field row never changed the selection — the sheet always showed the first field.
- **Fix:** One outer vertical scroll wraps the whole design body (grid, sheet, edit rows); the inner grid scroll is gone. Each row now gets a unique `scope_id` interaction id, so a click selects the field. The kittest changes the type, selects `Name`, edits the caption/required/index and applies.
- **Acceptance:** Every design control is reachable by scrolling at the minimum window; a row click selects that field; the parity kittest stays green.
- **Found:** writing the 130 property-sheet kittest, 2026-12-05.
- **Done:** done in `a0d8266` (design body scrolls as one surface and each field row carries a unique selection id; pinned by ui_kittest_design_parity)

---

### [x] F29 — Inline fix: the phase-130 gate found the missing Number translation and the old property-render pin — 🟢
- **Location:** `crates/datacraft-ui/src/i18n/de/views.rs`, `crates/datacraft-ui/tests/ui_kittest_properties.rs`.
- **Problem:** The full workspace suite after 130 caught two follow-ups the focused tests missed: `t("Number")` had no German catalog entry (`untranslated UI keys: ["Number"]`), and the old property-render test looked for the index mode as a label, while the editable sheet now exposes it as the `Indexed` combo's value.
- **Fix:** added `("Number", "Zahl")`; the test now checks the `Indexed` combo's value (and sets a taller harness so the sheet is in view).
- **Acceptance:** `cargo test --workspace` is green, including the i18n parity and the design-property render pin.
- **Found:** the phase-130 gate, 2026-12-05.
- **Done:** done in `818faee` (German "Number" entry + the Indexed combo value pin; full workspace suite green)

---

### [x] L71 — Local coverage export hits the Windows command-line limit (response-file workaround) — 🟢
- **Location:** the canonical verification set in `AGENTS.md` §4 and `CONTRIBUTING.md`; no local runner in `scripts/`.
- **Problem:** `cargo llvm-cov --workspace --exclude datacraft-ui --lcov --output-path lcov.info` fails before the export on Windows once the workspace carries ~455 instrumented binaries: `llvm-cov export` receives one `-object` argument per binary and `CreateProcess` answers os error 206 (file name or extension too long). The instrumented suite itself runs green; only the lcov report is lost, so the local 95 % line gate cannot be read at all (CI ubuntu-latest remains the binding gate).
- **Workaround (verified 2026-12-03, phase 122):** write the same `-format=lcov`, `-instr-profile`, `-object`, `-ignore-filename-regex` arguments to a response file and call the rustup `llvm-cov.exe export @file` once — 455 objects, exit 0, 6.8 MB lcov, parsed with the `ci.yml` DA definition: 27 509 / 28 717 = 95.79 %.
- **Approach:** add `scripts/coverage-local.ps1` that builds the argument list from `target/llvm-cov-target`, runs the response-file export, parses `DA:` lines with the exact `ci.yml` definition and exits nonzero below 95 %; name it in AGENTS §4 and CONTRIBUTING so the next agent does not rediscover the OS limit.
- **Acceptance:** one documented command produces `lcov.info` and prints hit/found/percentage plus the gate verdict on Windows; CI keeps its own inline parser unchanged.
- **Found:** phase 122 verification, 2026-12-03.
- **Packaged:** phase 126.1 (coverage-local.ps1) (2026-12-04).
- **Done:** done in `64ff45c` (126.1: scripts/coverage-local.ps1 runs the instrumented suite, exports 452 objects through a response file, parses the ci.yml DA definition and prints 68 673/71 097 = 96.591 %; AGENTS §4 and CONTRIBUTING name it; -SkipTests reuses the profdata)

---

### [x] L65 — Relationship canvas: interactive ER design window (external request, GitHub #1) — 🟢
- **Location:** `crates/datacraft-ui/src/relationships.rs` (the computed box canvas), `crates/datacraft-core/src/core/relationships.rs` (relationship model), `ui.json` for a persisted layout if editing is in scope.
- **Problem:** The relationship mapper paints the involved tables as boxes with connecting lines, but the layout is computed (deterministic, three per row) and read-only — no dragging, no saved positions, no field lists in the boxes, no cardinality notation, no zoom/pan. GitHub issue #1 (2026-11-23, "are you planing to add an er design window?") asks for exactly that; the packaged phases 99-103 contain no such surface and roadmap §16's stage ladder does not name it, so the request has no owning step. Answered 2026-11-26 with the honest status (not planned, not rejected) plus a question on what the author needs first.
- **Approach:** Scope decision first, and it is a human roadmap call: a read-only schema diagram (boxes with fields, key markers, crow's-foot cardinalities) versus canvas editing (drag boxes, layout persisted per database in `ui.json`, zoom/pan, create/delete on the canvas). Geometry and hit-testing stay in core (layout math, T10); paint stays glue; every canvas create/delete is exactly one existing `CreateRelationship`/`DeleteRelationship` command, so GUI, CLI and MCP keep producing identical state.
- **Acceptance:** Not frozen until the scope decision. Minimum bar either way: the diagram shows every user relationship with key and cardinality notation, a reopened database keeps an edited layout when editing is in scope, and every intent dispatches one existing bus command with no privileged UI path.
- **Packaged:** phase 128 (scope decision 128.1, minimum diagram 128.2, canvas editing 128.3 only if 128.1 accepts it) (2026-12-04).
- **Decision (2026-12-05, human):** editable ER canvas. 128.2 delivers field boxes, PK/FK markers, crow's-foot cardinality and zoom/pan; 128.3 adds dragged positions persisted per database in `ui.json`, box selection pre-filling the existing create form and edge-context delete. Every intent dispatches the existing `CreateRelationship`/`DeleteRelationship`; the layout never enters the sidecar.
- **Done:** done in `825ec8e` (phase 128: editable ER canvas with fields, PK/FK, crow's-foot cardinality, 50-200% zoom, drag positions persisted per database in ui.json, selection-prefilled create and edge delete; all intents dispatch the existing relationship commands)

## ✅ Done Index

> One-liner per completed item (details above).

- M151 — Table design view cannot choose field kinds or edit properties/indexes — done (done in `a0d8266` (phase 130: kind picker for new fields, editable property sheet/index on Apply, kittest parity; existing-kind changes stay out of scope))
- F28 — Inline fix: design view sheet was below the viewport and row clicks did not select the field — done (done in `a0d8266` (design body scrolls as one surface and each field row carries a unique selection id; pinned by ui_kittest_design_parity))
- F29 — Inline fix: the phase-130 gate found the missing Number translation and the old property-render pin — done (done in `818faee` (German "Number" entry + the Indexed combo value pin; full workspace suite green))
- L71 — Local coverage export hits the Windows command-line limit (response-file workaround) — done (done in `64ff45c` (126.1: scripts/coverage-local.ps1 runs the instrumented suite, exports 452 objects through a response file, parses the ci.yml DA definition and prints 68 673/71 097 = 96.591 %; AGENTS §4 and CONTRIBUTING name it; -SkipTests reuses the profdata))
- L65 — Relationship canvas: interactive ER design window (external request, GitHub #1) — done (done in `825ec8e` (phase 128: editable ER canvas with fields, PK/FK, crow's-foot cardinality, 50-200% zoom, drag positions persisted per database in ui.json, selection-prefilled create and edge delete; all intents dispatch the existing relationship commands))
