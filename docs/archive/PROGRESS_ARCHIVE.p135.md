# PROGRESS_ARCHIVE.p135.md — Shard (Phase 135, append-only)

> Created 2026-12-05T23:20 — home for the detail block of Phase 135 on completion.
> Contains: Phase 135 — UI clarity. Header is write-once — never edited.

---

### Phase 135 — UI clarity

**Scope (Steps):**

- **135.1 Scope decision and the command-to-surface matrix against the Access support documentation (M155-M157, L76); docs/UI-REFERENCE-AUDIT.md v2, the D1/D2 placement decisions recorded before any code**
- **135.2 Home tab: Sort & Filter, Find, Records and Clipboard groups over the existing command vocabulary (M155)**
- **135.3 Contextual tabs and designer surfaces: apply the recorded placement decision for palette, field catalog and property sheet (M156)**
- **135.4 External Data: the Export group over the existing ExportTable/ExportReportPdf commands and dialog intents (M157)**
- **135.5 Ribbon naming and catalog pass: the two Queries groups, the quick-access Save label, the Analyze name (L76)**
- **135.6 Documentation and phase gate**
**Verification:** canonical set green (fmt, clippy, rustdoc, workspace tests, file-size gate); docs_validate clean; M156/M157/L76 archived, M155 carries the Clipboard remainder; commits b1897c5, 0a622d0, 35a34d2, e2b58e7
