# PROGRESS_ARCHIVE.p152.md — Shard (Phase 152, append-only)

> Created 2026-12-09T22:47 — home for the detail block of Phase 152 on completion.
> Contains: Phase 152 — Jet read-path performance (M173, M174; M176 decision, L87). Header is write-once — never edited.

---

### Phase 152 — Jet read-path performance (M173, M174; M176 decision, L87)

**Scope (Steps):**

- **152.1 M176: ephemeral cache ADR decision record — artifact classes, fingerprint, read-mirror go/no-go, no code**
- **152.2 M173: on-demand PageStore with a bounded page buffer and a deferred health scan**
- **152.3 M174: usage-map-guided table reads, true row windowing, cached per-page live-row prefix sums**
- **152.4 Benchmark re-measurement (10k/100k/1M open, scroll, filter) and the BENCHMARKS honest-gaps refresh (L87)**
- **152.5 Documentation, canonical verification set and phase gate**
**Verification:** cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, RUSTDOCFLAGS=-D warnings cargo doc --workspace --all-features --no-deps, cargo test --workspace and scripts/coverage-local.ps1 (96.44 % line coverage) green; the file-size gate holds; docs_validate clean; 1M idle open 205 -> 7 MB and 73.4 -> 64.1 ms, filter/join/scan re-measured in docs/BENCHMARKS.md (checkpoint: f25aa58)
