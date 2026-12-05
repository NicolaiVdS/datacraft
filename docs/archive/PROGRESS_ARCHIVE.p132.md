# PROGRESS_ARCHIVE.p132.md — Shard (Phase 132, append-only)

> Created 2026-12-05T09:19 — home for the detail block of Phase 132 on completion.
> Contains: Phase 132 — Change-class CI scoping. Header is write-once — never edited.

---

### Phase 132 — Change-class CI scoping

**Scope (Steps):**

- **132.1 Change-class selector with tests (docs-only vs code, fail-safe full) (M152)**
- **132.2 Markdown link/anchor/image checker with tests (M152)**
- **132.3 ci.yml job gating and the docs-check job (High: workflow) (M152)**
- **132.4 Required-check list, CONTRIBUTING/PUBLISHING policy notes (M152)**
- **132.5 Verification evidence (docs-only and code+docs push sets) and phase gate (M152)**
**Verification:** CI run 47496579244 green (all 12 jobs, incl. the new Documentation gate: guard self-tests and the 76-page link check); a docs-only range replays as docs_only=true and a mixed range as full. (checkpoint: d303fb1)
