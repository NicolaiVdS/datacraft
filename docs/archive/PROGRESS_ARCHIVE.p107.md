# PROGRESS_ARCHIVE.p107.md — Shard (Phase 107, append-only)

> Created 2026-11-29T15:36 — home for the detail block of Phase 107 on completion.
> Contains: Phase 107 — Cascade writes (roadmap §13b). Header is write-once — never edited.

---

### Phase 107 — Cascade writes (roadmap §13b)

**Scope (Steps):**

- **107.1 Jet honors the MSysRelationships cascade flags on delete/update; SQLite parity and precise refusals**
- **107.2 Relationships editor: cascade options (the §13 rider to (b))**
- **107.3 Documentation and phase gate (FORMAT-JET, §13 status)**
**Verification:** cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps — all green; cargo test --workspace -j 2 green (327 suites; transient LNK1104 documented at full parallelism); cargo llvm-cov exported lcov (local Windows number non-comparable, the 95 % gate rides the CI ubuntu run); file-size gate clean after the forced referential/batch.rs and cascades/planner.rs splits. RED→GREEN chain: 8fec7df (compile-fail evidence) → eaa0b58 (jet/core/sqlite) → 4f57130 (ui RED) → cc657d4 (ui GREEN). (checkpoint: cc657d4)
