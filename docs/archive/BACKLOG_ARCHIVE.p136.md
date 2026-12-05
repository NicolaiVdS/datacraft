# BACKLOG_ARCHIVE.p136.md — Shard (Phase 136, append-only)

> Created 2026-12-05T23:38 — home for item blocks archived in the context of Phase 136 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 136. Header is write-once — never edited.

---

### [x] L81 — Replace raw 0x00 NUL bytes in family.rs and jet_header.rs with \0 escapes — 🟢
- **Location:** `crates/datacraft-core/src/port/family.rs` (offsets 716 and 1361) and `crates/datacraft-jet/tests/jet_header.rs` (lines 153 and 166).
- **Problem:** Two tracked `.rs` files contain literal `0x00` bytes instead of Rust `\0` escape sequences, causing editors, diff tools, and file readers to classify them as binary files.
- **Approach:** Replace literal `0x00` bytes with `\0` escapes (and readable text in the doc comment) without changing compiled byte values; optionally add a CI hygiene check rejecting NUL bytes in `.rs` files (High gate if touching `.github/workflows/ci.yml`).
- **Acceptance:** Zero `.rs` files in the workspace contain raw `0x00` bytes; `sniff_database_family` and `jet_header` tests remain green.
- **Found:** Repository review 2026-12-05.
- **Done:** c1b69a5

---

### [x] M158 — A blocked PROGRESS step is never revisited: 68.6 still points at an archived item — 🟡
- **Location:** `PROGRESS.md` step 68.6 (⛔ "Window-chrome polish pass from the human's live review (M78)"), item M78 (archived), and the status discipline in `docs/PLAYBOOK.md` §5/§8; the check itself belongs to the stepwell `docs_validate` findings list (external tool).
- **Problem:** 68.6 has carried ⛔ since phase 68. Its blocker - the window-chrome polish - was delivered across 70.3, 91.10 and 92.2, and M78 is archived, so the step is stale rather than blocked. Nothing catches it: `docs_validate` reports planned-but-unstarted phases but not a ⛔ whose blocker is closed, and every "next step" lookup stops at the first open step, so a ⛔ inside a long-completed phase is invisible. The same class covers 80.3, whose blocker (the macOS dialog reproduction) has never been revisited either.
- **Approach:** Resolve both through the stepwell tools - 68.6 closes with the reason (overtaken by the delivered polish passes), 80.3 either gets an open blocker item or is re-scoped. Then add the mechanical check where status lives: a ⛔ step must name an open backlog item, and `docs_validate` reports a stale ⛔ as a finding. That check is an upstream (stepwell) change - file it there and keep this item as the repo-side record, the way L67 records the Dependabot alerts.
- **Acceptance:** No step stays ⛔ without an open backlog item as its blocker; `docs_validate` names a stale ⛔ instead of passing it; 68.6 and 80.3 carry a recorded outcome.
- **Found:** UI clarity review 2026-12-05 - the stale blocker surfaced only because the human's live-review complaint matched 68.6 word for word.
- **Done:** 68.6/80.3 resolved; the source_hygiene guard now rejects a stale blocked step (0aa74d7)

---

### [x] L77 — The PLAYBOOK §8 method checkpoints for phases 123 and 128 were never recorded, and the log runs out of order — 🟢
- **Location:** `AGENTS.md` §11 (method retrospective log), `docs/PLAYBOOK.md` §8 (five-phase cadence), the phases 119-134 window.
- **Problem:** Every §11 entry names the next checkpoint: 108 -> 113, 113 -> 118, 118 -> 123. Phases 123 and 128 were both delivered, but there is no entry for either, and the list runs 98, 103, 108, 118, 113 - the 118 entry sits before the 113 one, so the chronological chain is broken as well. The log therefore no longer matches the policy it enforces, and the stale "next checkpoint: phase 118" line makes the gap read as current.
- **Approach:** Write the 123 and 128 entries from the commits and docs of phases 119-128 (outcome plus any rule change), restore chronological order, and set the next checkpoint to 133 - the first one still ahead.
- **Acceptance:** §11 carries one entry per five-phase checkpoint through 128 in chronological order; the last entry names a checkpoint that has not yet passed; the findings of phases 119-128 that changed a rule (H63, the F21 inline-fix lane) appear where they belong.
- **Found:** UI clarity review 2026-12-05, spotted while anchoring phase 135.
- **Done:** checkpoints 123/128/133 recorded in order in AGENTS §11, next 138 (0aa74d7)

---

### [x] L80 — Scope docs/LESSONS.md session entry for DataCraft and trim process overhead — 🟢
- **Location:** `docs/LESSONS.md` (sections A & C: multi-tenant web API, React, Service Workers, Nginx), `AGENTS.md` §2 & §11, `docs/PLAYBOOK.md`.
- **Problem:** `AGENTS.md` §2 requires reading `docs/LESSONS.md` at every session start, yet ~40% of its rules are web/multi-tenant/React/Nginx lessons from another project class, spending context without helping a pure-Rust desktop/DB engine. Meanwhile 41.2% of commits (559/1,358) are `docs:` commits and the top 4 churned files are tracking docs, while `L77` and `M158` still drifted.
- **Approach:** Respect the shared STEPWELL sync rule for `docs/LESSONS.md` while updating `AGENTS.md` §2 to scope session reading to applicable sections (B & D) plus a concise DataCraft-local lessons summary; pair with closing `L77` (chronological checkpoints 123/128/133) and `M158` (stale blocked steps `68.6`/`80.3`).
- **Acceptance:** `AGENTS.md` §2 no longer pulls web/React/Nginx boilerplate into DataCraft sessions; `L77` and `M158` resolved and archived; `docs_validate` clean.
- **Found:** Repository review 2026-12-05.
- **Done:** AGENTS §2 now scopes session reading to LESSONS B/D; L77/M158 resolved (88572e4)

---

### [x] L79 — Re-evaluate the <500-line raw-line file-size gate and introduce a scheduled refactoring cadence — 🟢
- **Location:** `.github/workflows/ci.yml` (`file-size` job, `wc -l >= 500`), `AGENTS.md` §4 & §11, `CONTRIBUTING.md`, `docs/TESTING.md`, `BACKLOG.md` (`L30` — 45 files in the 450–499 band).
- **Problem:** Counting raw lines including rustdoc comments and inline `#[cfg(test)]` modules squeezes 45 files into the 450–499 band and incentivizes cosmetic "doc trims back to 499" and import inlining (`L30`) while missing real structural complexity (100+ fields in `App`, 9x `too_many_arguments`). Fewer than 1% of commits (13 of 1,358) are refactors.
- **Approach:** Decide in a recorded method review whether the CI gate should measure non-comment production lines (excluding `#[cfg(test)]`) or enforce splitting inline tests into sibling files while keeping a clean production limit, and pair it with a lightweight refactoring review in the PLAYBOOK §8 cadence. Any change to `.github/workflows/ci.yml` requires an explicit High human gate.
- **Acceptance:** Policy decision recorded in `AGENTS.md` / `CONTRIBUTING.md` (and `ci.yml` if changed, behind High gate); `L30` updated or retired accordingly; no doc-trimming workarounds needed to stay green.
- **Found:** Repository review 2026-12-05.
- **Done:** raw-line gate kept, refactoring cadence recorded in AGENTS §4/§11 and CONTRIBUTING

## ✅ Done Index

> One-liner per completed item (details above).

- L81 — Replace raw 0x00 NUL bytes in family.rs and jet_header.rs with \0 escapes — done (c1b69a5)
- M158 — A blocked PROGRESS step is never revisited: 68.6 still points at an archived item — done (68.6/80.3 resolved; the source_hygiene guard now rejects a stale blocked step (0aa74d7))
- L77 — The PLAYBOOK §8 method checkpoints for phases 123 and 128 were never recorded, and the log runs out of order — done (checkpoints 123/128/133 recorded in order in AGENTS §11, next 138 (0aa74d7))
- L80 — Scope docs/LESSONS.md session entry for DataCraft and trim process overhead — done (AGENTS §2 now scopes session reading to LESSONS B/D; L77/M158 resolved (88572e4))
- L79 — Re-evaluate the <500-line raw-line file-size gate and introduce a scheduled refactoring cadence — done (raw-line gate kept, refactoring cadence recorded in AGENTS §4/§11 and CONTRIBUTING)
