# BACKLOG_ARCHIVE.p105.md — Shard (Phase 105, append-only)

> Created 2026-11-28T14:14 — home for item blocks archived in the context of Phase 105 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 105. Header is write-once — never edited.

---

### [x] M138 — Report preview, FK-follow labels and grouping values render decimals raw — the display rule stops one surface ring early — 🟡
- **Location:** `crates/datacraft-core/src/report_bands.rs` (grouping values and band texts), `crates/datacraft-core/src/report_preview.rs` (bound text boxes), `crates/datacraft-core/src/fk_nav.rs` (follow labels), `crates/datacraft-core/src/field_expressions.rs` (the expression window result).
- **Problem:** Phase 104's scale-aware decimal display (M135) covers the datasheet, windowed tabs, form runtime, value viewer, batch preview, CSV rewrite, exports and the filter-by-value pair — the surfaces where the column kind is in reach. The report paths (grouping values, bound preview texts), the FK-follow labels and the expression window still render a decimal as the raw scaled integer (`2550` instead of `25.50`) — the same lie class M135 fixed, one surface ring out.
- **Approach:** Thread the column kind (the report source table's fields, the FK navigation's resolved columns) into those `display_value` calls via `display_value_for`; the expression window's computed result stays raw deliberately (no declared scale exists for a computed value).
- **Acceptance:** A report preview over a scale-2 decimal shows `25.50` in the grouping value and bound text boxes; an FK-follow label renders the declared scale; the expression window's raw form is pinned as deliberate; each path carries a test.
- **Done:** completed in step 105.1 (RED `d23aa62`, feat `ee739ff`) — bound report texts, the grouped header key and the FK follow labels render the declared scale; the criteria parser accepts the declared-scale form alongside the raw integer (parse_scaled_decimal moved to datacraft-types, the row editor delegates); the expression result stays raw deliberately (pinned)

## ✅ Done Index

> One-liner per completed item (details above).

- M138 — Report preview, FK-follow labels and grouping values render decimals raw — the display rule stops one surface ring early — done (completed in step 105.1 (RED `d23aa62`, feat `ee739ff`) — bound report texts, the grouped header key and the FK follow labels render the declared scale; the criteria parser accepts the declared-scale form alongside the raw integer (parse_scaled_decimal moved to datacraft-types, the row editor delegates); the expression result stays raw deliberately (pinned))
