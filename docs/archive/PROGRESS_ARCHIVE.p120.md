# PROGRESS_ARCHIVE.p120.md — Shard (Phase 120, append-only)

> Created 2026-12-03T01:58 — home for the detail block of Phase 120 on completion.
> Contains: Phase 120 — CI concurrency (High gate: workflow change, released 2026-12-03). Header is write-once — never edited.

---

### Phase 120 — CI concurrency (High gate: workflow change, released 2026-12-03)

**Scope (Steps):**

- **120.1 Workflow-level concurrency group on ci.yml: one live run per ref, cancel-in-progress replaces the queued superseded runs**
- **120.2 Verify the cancellation across two consecutive pushes with the recorded run ids, CONTRIBUTING note, docs_validate and gate**
**Verification:** concurrency group live: 5e9eda0 was cancelled by the cdd880a push; the group held through the release (a superseded run was replaced, never queued) (checkpoint: cdd880a)
