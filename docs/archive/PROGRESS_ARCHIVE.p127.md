# PROGRESS_ARCHIVE.p127.md — Shard (Phase 127, append-only)

> Created 2026-12-05T13:43 — home for the detail block of Phase 127 on completion.
> Contains: Phase 127 — UI parity leftovers (L69). Header is write-once — never edited.

---

### Phase 127 — UI parity leftovers (L69)

**Scope (Steps):**

- **127.1 Scope decision on the five audit candidates; the audit banner records packaged, filed or deliberate divergence (L69)**
- **127.2 Shortcut and chrome parity: F11 navigation-pane toggle, Ctrl+N/Ctrl+O, Import & Link group naming (L69)**
- **127.3 Datasheet parity: header double-click rename, Click-to-Add column, First/Last record buttons (L69)**
- **127.4 Expression window embedding into control sources and criteria (only when 127.1 accepts it) (L69)**
- **127.5 Documentation and phase gate (FEATURES, COMPATIBILITY, audit banner) (L69)**
**Verification:** Verified: cargo test --workspace, fmt --check, clippy -D warnings, rustdoc -D warnings, docs links (77 pages) and the generated-reference parity test are green; the local coverage runner reports 68 906/71 605 = 96.231 % after its profile-merge fix (F30); the ten handbook screenshots were re-rendered (seven changed, three byte-identical); FEATURES, CHANGELOG and the audit banner record the shipped surface. COMPATIBILITY needs no new row - no format or wire claim changed.
