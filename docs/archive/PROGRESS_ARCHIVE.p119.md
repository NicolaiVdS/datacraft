# PROGRESS_ARCHIVE.p119.md — Shard (Phase 119, append-only)

> Created 2026-12-03T01:58 — home for the detail block of Phase 119 on completion.
> Contains: Phase 119 — Release automation (0.2.3). Header is write-once — never edited.

---

### Phase 119 — Release automation (0.2.3)

**Scope (Steps):**

- **119.1 scripts/publish-release.ps1: guards (version, changelog, tag, clean tree, green CI for HEAD), resumable ordered publish with index polling and rate-limit retry, MCP install/version verify, annotated tag and draft trigger, plus a -Plan mode**
- **119.2 PUBLISHING checklist points at the script, the -Plan acceptance run is recorded, docs_validate, commit and gate**
**Verification:** the publish run executed the whole chain: guards on CI run 47003722670 (c580844), eleven crates published, cargo install datacraft-mcp 0.2.3 verified, annotated v0.2.3 tagged, release run 47006526856 green, draft created (checkpoint: c580844)
