# BACKLOG_ARCHIVE.p155.md — Shard (Phase 155, append-only)

> Created 2026-12-09T20:53 — home for item blocks archived in the context of Phase 155 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 155. Header is write-once — never edited.

---

### [x] M180 — No checkable usability rulebook: the design review is aesthetic-only, so usability gaps are found by accident and cannot be scheduled — 🟡
- **Location:** `docs/UI-GUIDELINES.md` (new), `docs/UI-DESIGN-REVIEW.md`, `crates/datacraft-ui/tests/guidelines.rs` (new structural guard), `docs/ARCHITECTURE.md` §12 and `AGENTS.md` §9 (one-line wiring each).
- **Problem:** The UI review protocol measures aesthetics only (density, typography, spacing) and the reference discipline names Microsoft's Access support documentation as the single idea source. Usability — keyboard paths, focus after an action, edit safety, error honesty, empty states, degraded results — has no rule set, so gaps are found by accident during a live pass, cannot be cited in a finding and cannot be scheduled. Microsoft publishes no Office design guideline for the core of a database application; the publicly usable sources are the Office Add-ins design guidance, the Windows/Win32 UX guidelines, the Microsoft Writing Style Guide and Fluent 2, which must be distilled into our own checkable rules instead of being quoted.
- **Approach:** Write `docs/UI-GUIDELINES.md` as a 36-rule distillate in seven clusters (task and navigation, commanding, keyboard and focus, data entry and edit safety, feedback and errors, density and empty states, accessibility) with a fixed provenance tag per rule (`[MS-OFFICE]`, `[MS-WINDOWS]`, `[ACCESS-DOC]`, `[OBSERVED]`, `[HOUSE]`), a mandatory `Check:` line and a source list with the date each page was read. Extend `UI-DESIGN-REVIEW.md` to two axes: aesthetic findings keep the three questions and are labelled aesthetic, usability findings cite a rule id, and the severity scale gains `blocking`. Guard the structure mechanically in `crates/datacraft-ui/tests/guidelines.rs` (unique and stable ids, tag from the fixed set, `Check:` plus `Source:`/`Observed:` present, every id cited in the review exists, every matrix surface maps to a UI module, at most 40 rules). A desk pass over the seven surface groups fills the matrix — `met` only with evidence (test name or code path), `gap` with `file:line` and a one-line reproduction — and files every gap as its own item. No pixel parity, no Microsoft assets, no token change, no new dependency.
- **Acceptance:** The guideline file carries 36 numbered rules, each with a provenance tag and a check; the guard test is RED before the file exists and green after it lands; `UI-DESIGN-REVIEW.md` carries no usability finding without a rule id; the traceability matrix covers all seven surface groups with evidence or a filed item; every gap the desk pass finds exists as an open backlog item; canonical verification set green; the phase changes no UI code.
- **Found:** Usability discussion with the maintainer, 2026-12-07 (no public Office core-UI guideline exists; the usable sources are add-in, Windows, writing and Fluent 2 guidance).
- **Packaged:** phase 155 (2026-12-07).
- **Order (2026-12-07):** phase 155 is worked directly after phase 150 and before phases 151–154 — documentation plus one test, no code collision with the storage stretch, and the usability matrix exists earlier. Phase and step numbers stay unchanged; only the working order moves.
- **Done:** delivered in phase 155 (close 48c5762): guard test 111654e, 36-rule rulebook 213574c, two-axis protocol 8a18c19, desk pass e783783; gaps filed as M181, M182, L91 and L92, R30 stays with M174

## ✅ Done Index

> One-liner per completed item (details above).

- M180 — No checkable usability rulebook: the design review is aesthetic-only, so usability gaps are found by accident and cannot be scheduled — done (delivered in phase 155 (close 48c5762): guard test 111654e, 36-rule rulebook 213574c, two-axis protocol 8a18c19, desk pass e783783; gaps filed as M181, M182, L91 and L92, R30 stays with M174)
