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

---

### [x] L87 — Refresh stale Honest gaps entries in docs/BENCHMARKS.md after phases 140 and 144 — 🟢
- **Location:** `docs/BENCHMARKS.md` ("Honest gaps", items 3 and 5, lines 369–381).
- **Problem:** Items 3 and 5 in the "Honest gaps" section still reflect pre-phase-140/144 state — citing compact at `~6.7x` with `L66` "not yet activated" and describing filter/join cells as un-indexed stage-1 shadow materialization — contradicting the 140.5 (2.6x compact) and 144.3 (28.3 ms 1M filter, 9.27 ms 1M join) benchmark records above.
- **Approach:** Update items 3 and 5 in `docs/BENCHMARKS.md` to match the 140.5 and 144.3 results and accurately name the remaining gaps (general probe joins without WHERE narrowing, write throughput, cold open/RAM).
- **Acceptance:** No contradiction remains between the top benchmark tables and the "Honest gaps" section of `docs/BENCHMARKS.md`.
- **Found:** Post-phase-144 review, 2026-12-06.
- **Packaged:** phase 152 (2026-12-07, step 152.4).
- **Done:** delivered in 152.4 (25ef5c8): honest-gap items 3, 5 and 6 rewritten to the 144.3/140.5/152.4 measurements

---

### [x] M184 — Inline fix: catalog() scanned every page for TDEFs after the store went on-demand (1M open 521 ms) — 🟡
- **Location:** `crates/datacraft-jet/src/jet/catalog.rs` (`catalog`, `scan_tdef_pages`).
- **Problem:** `catalog()` validated table entries by scanning every file page for the TDEF type. With the whole-file buffer that was cheap; with the phase-152 page store it re-read the file at open - the first 1M measurement was 521 ms end-to-end.
- **Fix:** A catalog table row's `Id` is its TDEF page, so each candidate is now validated on that one page (`is_tdef_page`). `scan_tdef_pages` stays for the salvage walk. 1M open fell to 89 ms before the health cap and to 59 ms after it.
- **Found:** 152.4 benchmark, inline-fix lane (released step, same code scope, ~10 lines, Low).
- **Verification:** `cargo test --workspace` green; benchmark 152.4 in `docs/BENCHMARKS.md`.
- **Done:** inline fix delivered in 152.4 (25ef5c8); see the step note

---

### [x] M173 — On-demand Jet PageStore with bounded buffer pool and deferred health scan — 🟡
- **Location:** `crates/datacraft-jet/src/jet/reader.rs` (`Jet4TableReader`), `crates/datacraft-jet/src/port_adapter.rs` (`open`), `crates/datacraft-jet/src/port_health.rs` (`inspect`), and `crates/datacraft-jet/src/jet/crypto.rs`.
- **Problem:** `Jet4Port::open` reads the entire `.mdb`/`.accdb` into a single `Vec<u8>` via `std::fs::read`, decrypts every page up front, and runs a full linear page-type scan in `port_health::inspect`. At 1M rows this causes ~66 ms pure open latency (vs. 2.6 ms in DAO) and ~205 MB working-set RAM.
- **Approach:** Introduce an on-demand random-access `PageStore` backed by a file handle and a bounded page buffer pool (e.g., LRU/Clock cache) with per-page RC4 decryption on cache miss (`db_key ^ page_no`). Keep header/catalog validation synchronous at open while making the full page-type health scan bounded/lazy or off-path (preserving snapshot honesty).
- **Acceptance:** 1M cold open latency approaches DAO parity (~2–5 ms excluding CLI startup) and idle open working-set RAM drops to a few megabytes; encrypted Jet3/Jet4/ACE reads, evil-input bounds, and health-fact contracts remain green.
- **Found:** Jet vs. DAO performance review, 2026-12-06.
- **Packaged:** phase 152 (2026-12-07).
- **Done:** delivered in phase 152 (close 964ba91): page store ce5278e, benchmark 25ef5c8; idle open 5.3/7.1/7.2 MB, 1M open 73.4 -> 64.1 ms; residual MSysQueries scan stays open as M183

---

### [x] M174 — Usage-map-guided Jet table reads, true row windowing, and cached per-page live-row prefix sums — 🟡
- **Location:** `crates/datacraft-jet/src/port_adapter/rows.rs` (`read_rows`), `crates/datacraft-jet/src/jet/reader.rs` (`read_table`), `crates/datacraft-jet/src/jet/index_lookup.rs` (`live_rows`), and `crates/datacraft-jet/src/jet/writer_rows.rs` (`row_location`).
- **Problem:** `read_rows(table, range)` decodes the entire table across all file pages `1..page_count` before slicing `data.rows[start..end]`, so datasheet windows pay O(N) decode cost. Similarly, `row_location` and `live_rows` scan all file pages linearly instead of following the table's used map or cached per-page live counts.
- **Approach:** Walk only pages owned by the table (via its used-page map with safe fallback when shifted/incomplete), count only live slot flags (`raw & 0x8000 == 0`) to skip pages before `range.start`, decode only slots inside `range`, and maintain a cached per-table `(page_no, cumulative_live_rows)` index invalidated on write for O(log P) `row_location` and `live_rows` resolution.
- **Acceptance:** Windowed `read_rows` decodes only the requested window (verified by tests and benchmarks); `row_location`, `live_rows`, complex columns, deleted slots, and shifted usage-map windows (`M165`) stay exact.
- **Found:** Jet vs. DAO performance review, 2026-12-06.
- **Packaged:** phase 152 (2026-12-07).
- **Done:** delivered in phase 152 (close 964ba91): usage-map page walk ce5278e, windowed reads 7ec7a16, benchmark 25ef5c8

## ✅ Done Index

> One-liner per completed item (details above).

- M180 — No checkable usability rulebook: the design review is aesthetic-only, so usability gaps are found by accident and cannot be scheduled — done (delivered in phase 155 (close 48c5762): guard test 111654e, 36-rule rulebook 213574c, two-axis protocol 8a18c19, desk pass e783783; gaps filed as M181, M182, L91 and L92, R30 stays with M174)
- L87 — Refresh stale Honest gaps entries in docs/BENCHMARKS.md after phases 140 and 144 — done (delivered in 152.4 (25ef5c8): honest-gap items 3, 5 and 6 rewritten to the 144.3/140.5/152.4 measurements)
- M184 — Inline fix: catalog() scanned every page for TDEFs after the store went on-demand (1M open 521 ms) — done (inline fix delivered in 152.4 (25ef5c8); see the step note)
- M173 — On-demand Jet PageStore with bounded buffer pool and deferred health scan — done (delivered in phase 152 (close 964ba91): page store ce5278e, benchmark 25ef5c8; idle open 5.3/7.1/7.2 MB, 1M open 73.4 -> 64.1 ms; residual MSysQueries scan stays open as M183)
- M174 — Usage-map-guided Jet table reads, true row windowing, and cached per-page live-row prefix sums — done (delivered in phase 152 (close 964ba91): usage-map page walk ce5278e, windowed reads 7ec7a16, benchmark 25ef5c8)
