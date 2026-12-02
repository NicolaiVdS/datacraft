# PROGRESS_ARCHIVE.p118.md — Shard (Phase 118, append-only)

> Created 2026-12-03T00:34 — home for the detail block of Phase 118 on completion.
> Contains: Phase 118 — Release 0.2.3 preparation. Header is write-once — never edited.

---

### Phase 118 — Release 0.2.3 preparation

**Scope (Steps):**

- **118.1 Publish preflight: cargo package --list for the eleven released crates (own README, licences, no stray files) and cargo publish --dry-run for the dependency-free head; the ordered chain is documented against the registry rule**
- **118.2 Release docs: changelog heading dated to the release, phase-115 handbook entry, README matrix and COMPATIBILITY re-verified and re-dated with every anchor follow-through**
- **118.3 Canonical verification set, docs_validate, CI green on main and the hand-off note for token, tag and draft; the phase-118 method retrospective checkpoint rides the gate**
**Verification:** fmt/clippy/rustdoc/test --workspace green; docs_validate clean; CI run 46992734749 (40c0412) all 13 jobs green; hand-off: cargo login, publish in the eleven-crate order, cargo install datacraft-mcp --version 0.2.3, annotated v0.2.3 tag, draft review (checkpoint: 40c0412)
