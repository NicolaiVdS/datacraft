# BACKLOG_ARCHIVE.p148.md — Shard (Phase 148, append-only)

> Created 2026-12-06T19:14 — home for item blocks archived in the context of Phase 148 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 148. Header is write-once — never edited.

---

### [x] F32 — Inline fix: `-Roots` widened the cleanup scan to D:\Development and emptied foreign node_modules/venv trees — 🔵
- **Location:** `scripts/clean-targets.ps1` (scan-root setup, `-Roots` parameter) and the machine task `DataCraft Clean Cargo Targets`.
- **Problem:** While verifying the new soft-clean branch I ran the script with `-Apply -Roots <temp fixture> -MaxSizeGB 0.001`. `-Roots` did not replace the default scan root — the code was `$scanRoots = @('D:\Development')` followed by `$scanRoots += @($Roots …)` — so the run also walked `D:\Development` with a 1 MB threshold and **emptied** `datacraft\target` (~50 GB), `finnland-reiseapp\node_modules`, `OCEdit\venv` and `stepwell-tool\node_modules` (`StarSearch\web\node_modules` stayed at 0 GB). No source file was touched; only regenerable artifacts.
- **Fix:** `-Roots` now **replaces** the default root (`if ($Roots) { @($Roots) } else { @('D:\Development') }`), documented in the script header and in the comment; the repair restored both `node_modules` trees with `npm ci` (5,416 / 5,453 files) and the venv with `python -m venv` + `pip install -r requirements.txt` (Python 3.15.1, 21 packages). The soft-clean and hard-empty fallback were then verified against an isolated copy whose default root is inert, so a repeat failure could only reach the temp fixture.
- **Found:** Phase 148.2 verification, 2026-12-06.
- **Lesson:** a destructive script's override parameter must narrow the blast radius, never widen it; and a destructive path is verified against an isolated copy, not against the live tree with a lowered threshold.
- **Done:** fixed in `6acaa29` - -Roots replaces the default scan root; repair verified (npm ci 5,416/5,453 files, venv Python 3.15.1 with 21 packages); soft-clean and fallback verified on an isolated copy

---

### [x] M166 — Windows test builds emit ~45 GB of debug-info PDBs per generation (profile.test debug level) — 🟡
- **Location:** `Cargo.toml` (the `[profile]` table — only `[profile.release]` exists today), `docs/TESTING.md` (local-run notes) and `CONTRIBUTING.md` (verification set).
- **Problem:** A Windows/MSVC `cargo test` build produces one full-debug-info PDB per link target. Measured 2026-12-05/06 on this repository: 368 distinct test/binary targets, **44.8 GB of PDBs per generation** (`datacraft` 358 MB, each of the 100 `ui_kittest*` targets ~310 MB, `excel_source` 324 MB). Cargo never deletes an orphaned PDB when a unit's metadata hash changes, so a second generation after a widely-depended-on change (StoragePort refactor, `report*` → `reporting/`) took the tree to **84.1 GB of PDBs in 839 files in under 12 hours**; `target` reached 376.7 GB on 2026-12-05 (D: is a 477 GB disk, 3.5 GB free) and 151 GB again on 2026-12-06. Nothing in the gates requires PDBs for test binaries.
- **Approach:** Set `[profile.test] debug = "line-tables-only"` (panic backtraces keep file:line) and `[profile.test.package."*"] debug = false` (third-party crates — egui, rusqlite, calamine — contribute the bulk of the DWARF and never need it in tests). Cargo's documented profile selection applies the `test` profile to every unit of a `cargo test` build, so `cargo build`/`cargo run` (dev profile, full debug info for app debugging) stay untouched. `line-tables-only` needs Cargo/rustc ≥ 1.71; the workspace pins 1.98. Measure one representative `ui_kittest*` target before/after and record the delta in `docs/TESTING.md`.
- **Acceptance:** A full `cargo test --workspace` build emits a PDB mass at least 70 % below the 44.8 GB baseline while panic backtraces still name `file:line`; `cargo build` keeps full debug info; the setting and its rationale are documented in `docs/TESTING.md`; the canonical verification set is green.
- **Found:** Artifact audit 2026-12-06 (376.7 GB → 48 GB after cleanup, then 151 GB within one day).
- **Packaged:** phase 148 (2026-12-06).
- **Done:** done in `0d4e309` (phase 148.1) - profile.test debug = line-tables-only plus dependency debug info off; fresh workspace build 7.4 GB of PDBs (44.8 GB before), ui_kittest 310 MB -> 44.4 MB, whole target 19.1 GB; canonical set green, coverage 96.727 %

---

### [x] L84 — Cleanup task runs weekly and empties the whole target instead of reclaiming PDB/incremental debris — 🟢
- **Location:** `scripts/clean-targets.ps1` (the `oversized` branch), `CONTRIBUTING.md` §"Bounded artifacts on this machine (Windows)" (lines 123–139), the machine task `DataCraft Clean Cargo Targets`.
- **Problem:** The keep-only-the-last-build policy fires **weekly** (Sundays 03:00) and, above `-MaxSizeGB 20`, **empties the whole `target`**. Between two runs the directory grew to 376.7 GB on 2026-12-05 (D: 477 GB → 3.5 GB free) and to 151 GB within one day after the audit; the single available action is a full rebuild, so the policy trades a full disk for a ~40-minute rebuild instead of reclaiming the debris. The log confirms it: `target [cargo]: 370,5 GB, last use 0 d ago -> clean (oversized)` → `emptied`.
- **Approach:** Order the oversized branch as a **soft clean** first — delete `<target>/*/deps/*.pdb`, `<target>/*/incremental` and `<target>/llvm-cov-target`, keep `.exe`/`.rlib`/`.rmeta` so no relink is needed — then re-measure and fall back to the existing hard empty only if still above the threshold. Run the task **daily** instead of weekly, keep the age rule for stale directories, and update the CONTRIBUTING paragraph plus the script header comment. Verified locally 2026-12-06: removing 72.9 GB of PDBs and 17.2 GB of incremental took `target` from ~139 GB to 48.1 GB with all 820 test executables and 425 rlibs intact.
- **Acceptance:** On a fresh oversized target the script reclaims the PDB/incremental/coverage debris and leaves the build artifacts intact (a following `cargo test` relinks nothing); the hard empty only fires as the documented fallback; the registered task runs daily; `CONTRIBUTING.md` and the script header describe the real behaviour; the action is in the log.
- **Found:** Artifact audit 2026-12-06 (the weekly/empty-whole-tree policy was the described behaviour of the previous cleanup run).
- **Packaged:** phase 148 (2026-12-06).
- **Done:** done in `6acaa29` (phase 148.2) - soft clean reclaims pdb/incremental/llvm-cov-target and keeps .exe/.rlib, hard empty only as the fallback; task now daily 03:00 with StartWhenAvailable; -Roots narrowed (F32)

---

### [x] L82 — Record the overdue PLAYBOOK §8 method retrospective checkpoint for phase 138 — 🟢
- **Location:** `AGENTS.md` §11 (method retrospective log) and `PROGRESS.md` header lines 6–7 (still states `checkpointed at phase 133, next at phase 138`), covering phases 134–138.
- **Problem:** Phases 138 and 139 are already closed, so the 5-phase PLAYBOOK §8 checkpoint at phase 138 is overdue and the `PROGRESS.md` header points at a completed phase again.
- **Approach:** Review phases 134–138 against the PLAYBOOK §8 questions (including the `L30` 450–499 band at 44 files, the `L79` file-size gate decision, and the phase-138 UI refactor findings), append the phase-138 entry to `AGENTS.md` §11, and update the `PROGRESS.md` header to `next at phase 143`.
- **Acceptance:** `AGENTS.md` §11 carries a chronological phase-138 retrospective entry naming `next checkpoint: phase 143`; `PROGRESS.md` header matches; `docs_validate` stays green.
- **Found:** Post-phase-139 repository review 2026-12-06.
- **Packaged:** phase 146 (2026-12-06).
- **Done:** phase 146 (2026-12-06): AGENTS §11 carries the phase-138 entry, the PROGRESS header names phase 143 next, L30 re-counted at 45 files, L85 filed.

---

### [x] M163 — Remove the 5-level Deref/DerefMut chain on App in datacraft-ui/src/app/state.rs (LESSONS #25 termination item) — 🟡
- **Location:** `crates/datacraft-ui/src/app/state.rs` (lines 303–361, five chained `Deref`/`DerefMut` impls across `App -> ShellUiState -> DatasheetUiState -> DesignerUiState -> ToolWindowsUiState -> DialogUiState`), `crates/datacraft-ui/src/app.rs` (494 lines), and `crates/datacraft-ui/src/**` call sites.
- **Problem:** Phase 138 (`M159`) grouped `App`'s ~100 fields into five structs linked by `pub(super) next` and five `Deref`/`DerefMut` shims so legacy `self.field` spellings keep compiling. This Deref-polymorphism anti-pattern preserves a flat namespace over ~100 fields, prevents independent split mutable borrows across sub-states, and left a documented "transition aid" without a termination item (`LESSONS #25`).
- **Approach:** Replace the `Deref`/`DerefMut` chain with five direct fields on `App` (`shell`, `datasheet`, `designer`, `tools`, `dialogs`), migrate call sites to explicit sub-state access, and remove all five `Deref`/`DerefMut` impls. Pure refactor, no behavior change.
- **Acceptance:** Zero `Deref`/`DerefMut` impls remain on `App` or its sub-states in `app/state.rs`; `App` owns the five sub-states as direct sibling fields allowing split borrows; canonical verification set and all `ui_kittest` / `ui_layout` suites stay green.
- **Found:** Post-phase-139 repository review 2026-12-06.
- **Packaged:** phase 143 (2026-12-06).
- **Done:** phase 143 (2026-12-06): five direct App sibling fields, both Deref chains gone, split borrows and no-shim contracts pinned by tests; UI suite + clippy green.

---

### [x] M164 — Close the Jet/ACE 1M index-filter and index-join performance gap left after M161 archival — 🟡
- **Location:** `crates/datacraft-jet/src/jet/indexes.rs` (short interior entry fallback), `crates/datacraft-core/src/core/sql.rs`, `crates/datacraft-query/src/native_exec/`, `docs/BENCHMARKS.md` (§139.4).
- **Problem:** `M161` was archived in phase 139, yet the 139.4 benchmark still measures 1M indexed filter at 2,155 ms vs. 110 ms in DAO (~20x slower, because engine-written lower interior pages use the short entry form and fall back to a full leaf walk) and 1M join (`QJoin`) at 1,217 ms vs. 1.45 ms in DAO (~840x slower, still materialization-/client-bound). Without a follow-up item this verified gap is untracked.
- **Approach:** Decode the engine's short interior entry form in the Jet/ACE B-tree reader so 1M indexed lookups descend the tree instead of walking all leaves; add index-driven probe/join execution for equality joins in `native_exec` without full-table materialization; re-measure `tools/dao-oracle/bench.ps1` (10k/100k/1M filter and join).
- **Acceptance:** 1M indexed filter descends engine-written short interior pages without falling back to a full leaf walk and matches full-scan results (NULLs, duplicates, case-insensitive collations); `QJoin` uses index probes instead of full materialization; `docs/BENCHMARKS.md` records the updated 10k/100k/1M filter and join medians.
- **Found:** Post-phase-139 repository review 2026-12-06 (from `docs/BENCHMARKS.md` §139.4).
- **Packaged:** phase 144 (2026-12-06).
- **Done:** phase 144 (2026-12-06): compressed index entries decoded, tree descent, one-pass live rows, composite seam forwarding and native range pushdown; 1M filter 28.31 ms (DAO 109.96), 1M join 9.27 ms (DAO 1.45); docs/BENCHMARKS 144.3.

## ✅ Done Index

> One-liner per completed item (details above).

- F32 — Inline fix: `-Roots` widened the cleanup scan to D:\Development and emptied foreign node_modules/venv trees — done (fixed in `6acaa29` - -Roots replaces the default scan root; repair verified (npm ci 5,416/5,453 files, venv Python 3.15.1 with 21 packages); soft-clean and fallback verified on an isolated copy)
- M166 — Windows test builds emit ~45 GB of debug-info PDBs per generation (profile.test debug level) — done (done in `0d4e309` (phase 148.1) - profile.test debug = line-tables-only plus dependency debug info off; fresh workspace build 7.4 GB of PDBs (44.8 GB before), ui_kittest 310 MB -> 44.4 MB, whole target 19.1 GB; canonical set green, coverage 96.727 %)
- L84 — Cleanup task runs weekly and empties the whole target instead of reclaiming PDB/incremental debris — done (done in `6acaa29` (phase 148.2) - soft clean reclaims pdb/incremental/llvm-cov-target and keeps .exe/.rlib, hard empty only as the fallback; task now daily 03:00 with StartWhenAvailable; -Roots narrowed (F32))
- L82 — Record the overdue PLAYBOOK §8 method retrospective checkpoint for phase 138 — done (phase 146 (2026-12-06): AGENTS §11 carries the phase-138 entry, the PROGRESS header names phase 143 next, L30 re-counted at 45 files, L85 filed.)
- M163 — Remove the 5-level Deref/DerefMut chain on App in datacraft-ui/src/app/state.rs (LESSONS #25 termination item) — done (phase 143 (2026-12-06): five direct App sibling fields, both Deref chains gone, split borrows and no-shim contracts pinned by tests; UI suite + clippy green.)
- M164 — Close the Jet/ACE 1M index-filter and index-join performance gap left after M161 archival — done (phase 144 (2026-12-06): compressed index entries decoded, tree descent, one-pass live rows, composite seam forwarding and native range pushdown; 1M filter 28.31 ms (DAO 109.96), 1M join 9.27 ms (DAO 1.45); docs/BENCHMARKS 144.3.)
