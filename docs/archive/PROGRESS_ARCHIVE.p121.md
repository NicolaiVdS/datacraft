# PROGRESS_ARCHIVE.p121.md — Shard (Phase 121, append-only)

> Created 2026-12-03T01:58 — home for the detail block of Phase 121 on completion.
> Contains: Phase 121 — Push discipline (one push per phase). Header is write-once — never edited.

---

### Phase 121 — Push discipline (one push per phase)

**Scope (Steps):**

- **121.1 scripts/git-hooks/pre-push: refuse a push while the previous push's CI run of the same branch is still in flight (fix-forward allowed after a finished run, tags never blocked, DATACRAFT_PUSH_FORCE=1 bypass); CONTRIBUTING install note and the AGENTS §7 rule**
- **121.2 Acceptance: two consecutive pushes prove the refusal and the one-shot bypass; docs_validate, commit and gate**
**Verification:** the hook was verified by direct invocation in four cases (new commit during a queued run refused, tag pass, bypass pass, covered re-push pass) and by the real push of this closing commit: refused while c8fcbe1's run was in flight, then re-sent with DATACRAFT_PUSH_FORCE=1 (checkpoint: 57457f8)
