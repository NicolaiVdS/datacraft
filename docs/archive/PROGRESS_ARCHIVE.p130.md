# PROGRESS_ARCHIVE.p130.md — Shard (Phase 130, append-only)

> Created 2026-12-05T00:14 — home for the detail block of Phase 130 on completion.
> Contains: Phase 130 — Table design parity (M151). Header is write-once — never edited.

---

### Phase 130 — Table design parity (M151)

**Scope (Steps):**

- **130.1 Scope decision: GUI field-kind and property editing versus a documented headless-only divergence (M151)**
- **130.2 Field-kind picker in the design grid: add a field as Text, Number, Date/Time, Yes/No, Currency or Memo (M151)**
- **130.3 Editable property sheet and index state through one SetFieldProperties per edit, capability-gated and kittest-pinned (M151)**
- **130.4 Documentation (FEATURES, handbook) and phase gate (M151)**
**Verification:** decision: GUI parity; the grid creates Text/Number/Date/Time/Yes-No/Currency/Long-Text fields and the property sheet applies caption/default/validation/mask/format/required/zero-length/index in one SetFieldProperties; inline F28 fixed the unreachable sheet and the row selection; kittest parity/gates, fmt and clippy green; existing-kind changes stay out (checkpoint: a0d8266)
