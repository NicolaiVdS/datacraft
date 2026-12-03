# BACKLOG_ARCHIVE.p124.md — Shard (Phase 124, append-only)

> Created 2026-12-03T22:35 — home for item blocks archived in the context of Phase 124 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 124. Header is write-once — never edited.

---

### [x] L70 — RunSql without sql-engine reports Parse instead of Unsupported — 🟢
- **Location:** `crates/datacraft-core/src/core/sql.rs` (`RunSql` shadow-path error mapping).
- **Problem:** With the `sql-engine` feature off, `RunSql` answers `FailureCode::Parse` for the missing engine, so a build configuration problem reads as malformed SQL; the native path maps its analogous case to `Unsupported`. Found while covering `core.rs` in phase 116.
- **Approach:** Map the feature-missing shadow path to `Unsupported` with a reason naming the build feature, matching the native path; the wire contract stays additive (a code change, existing tests assert reason text).
- **Acceptance:** A default-feature build answers `Unsupported` (not `Parse`) for `RunSql`; the CI `--all-features` lane keeps the normal path unchanged.
- **Found:** 116.4 coverage tests, 2026-12-01.
- **Done:** fixed in cb5d068 (test 9bd3706); default-feature test green, sql-engine lane unchanged

## ✅ Done Index

> One-liner per completed item (details above).

- L70 — RunSql without sql-engine reports Parse instead of Unsupported — done (fixed in cb5d068 (test 9bd3706); default-feature test green, sql-engine lane unchanged)
