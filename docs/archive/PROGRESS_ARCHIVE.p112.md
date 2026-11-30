# PROGRESS_ARCHIVE.p112.md — Shard (Phase 112, append-only)

> Created 2026-11-30T23:56 — home for the detail block of Phase 112 on completion.
> Contains: Phase 112 — Salvage reader (roadmap §10). Header is write-once — never edited.

---

### Phase 112 — Salvage reader (roadmap §10)

**Scope (Steps):**

- **112.1 Damage-model fixture set from clean-room sources (Medium gate: fixtures)**
- **112.2 Salvage reader: recover readable rows, per-page damage report, never writes**
- **112.3 Command/UI/wire surface, documentation and phase gate**

**112.1 packaging (2026-11-30):** the damage model is a matrix of structural
defects, each derived deterministically from a pinned pristine fixture by a
documented byte-level mutation on a scratch copy — no Access, no third-party
code, no new binary fixtures, `fixtures/manifest` untouched. Classes: (D1)
header refusal (truncated header, flipped magic, unknown version) — report
only, no rows; (D2) body truncation / page_count beyond EOF; (D3) unknown
page type (health already reports it; salvage continues); (D4) unreadable
catalog page or broken entry chain; (D5) broken TDEF page (one table lost,
others readable); (D6) broken data-page record directory (that page's rows
lost, later pages readable); (D7) broken LVAL/memo chain (row readable, field
error precise); (D8) broken index tree (rows readable, index damaged); (D9)
inconsistent usage map (discovery must not trust it); (D10) self-referencing /
cyclic page pointers (bounded, precise). Each class gets a builder in a shared
jet test-support module, a pinned sha256 of the mutated bytes (determinism
evidence), a structural assertion that the intended defect is present, and a
characterization test of today's behaviour (Level 1 — the salvage policy is
112.2). `docs/FIXTURE-SOURCES.md` gains the corpus section (base fixture,
mutation recipe, provenance).
**Verification:** fmt, clippy -D warnings, rustdoc -D warnings, cargo test --workspace -j 2 green; damage corpus pinned and verified by the CI fixtures job; CLI/MCP/UI surfaces covered by cli_salvage.rs, mcp_salvage.rs, app_tests.rs; local Windows coverage 94.810% (CI ubuntu is the binding gate); file-size gate 0 files at or above 500 lines. (checkpoint: 4b85c2f)
