# PROGRESS_ARCHIVE.p155.md — Shard (Phase 155, append-only)

> Created 2026-12-09T20:52 — home for the detail block of Phase 155 on completion.
> Contains: Phase 155 — Usability rulebook and two-axis review protocol. Header is write-once — never edited.

---

### Phase 155 — Usability rulebook and two-axis review protocol

**Scope (Steps):**

- **155.1 M180: guidelines guard test first — rule ids, provenance tags, check/source lines, review cross-reference and the 40-rule cap (RED)**
- **155.2 M180: docs/UI-GUIDELINES.md — 36 rules in seven clusters, provenance tags, source list with read dates, traceability matrix skeleton (GREEN)**
- **155.3 M180: two-axis review protocol in UI-DESIGN-REVIEW.md — rule column, blocking severity, labelled aesthetic findings**
- **155.4 M180: desk pass over the seven surface groups; matrix filled with evidence or gap; every gap filed as its own item (no UI code)**
- **155.5 Documentation wiring (ARCHITECTURE §12, AGENTS §9, CHANGELOG), canonical verification set and phase gate**
**Verification:** cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, RUSTDOCFLAGS=-D warnings cargo doc --workspace --all-features --no-deps, cargo test --workspace and scripts/coverage-local.ps1 (96.46 % line coverage) green; the file-size gate holds (largest new file 302 lines); docs_validate clean (checkpoint: 6834c08)
