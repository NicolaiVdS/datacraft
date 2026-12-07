# PROGRESS_ARCHIVE.p151.md — Shard (Phase 151, append-only)

> Created 2026-12-08T00:40 — home for the detail block of Phase 151 on completion.
> Contains: Phase 151 — Jet lookup robustness (M168–M170, L86). Header is write-once — never edited.

---

### Phase 151 — Jet lookup robustness (M168–M170, L86)

**Scope (Steps):**

- **151.1 M169: public range lookups answer Ok(None) for (None, None) instead of panicking — RED contract first**
- **151.2 M168: ASCII-safe slicing and whitespace tokenizing in where_equality() — RED with İ and multiline SQL**
- **151.3 M170: index lookup errors propagate instead of collapsing into full-scan fallbacks — RED corruption pin**
- **151.4 L86: binary-search descend(), referenced-table scoping in run_sql_shadow, drop_table on a shifted usage map**
- **151.5 Documentation, canonical verification set and phase gate**
**Verification:** cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, RUSTDOCFLAGS=-D warnings cargo doc --workspace --all-features --no-deps, cargo test --workspace and scripts/coverage-local.ps1 (96.46 % line coverage) green; the file-size gate holds; docs_validate clean (checkpoint: 26e5c17)
