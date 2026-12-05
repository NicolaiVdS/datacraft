# PROGRESS_ARCHIVE.p126.md — Shard (Phase 126, append-only)

> Created 2026-12-05T01:10 — home for the detail block of Phase 126 on completion.
> Contains: Phase 126 — Gate headroom and local verification (L30, L71). Header is write-once — never edited.

---

### Phase 126 — Gate headroom and local verification (L30, L71)

**Scope (Steps):**

- **126.1 scripts/coverage-local.ps1: response-file lcov export, the ci.yml DA parse, 95 % verdict and the AGENTS/CONTRIBUTING note (L71)**
- **126.2 Split the three 499-line files (settings/tests.rs, ace_writer.rs, command.rs) and refresh the 455-499 band list; gate green (L30)**
**Verification:** coverage-local.ps1 runs the instrumented suite, exports 452 objects via a response file, prints 68 673/71 097 = 96.591 % and passes; settings/tests.rs (385 + recent.rs 116), ace_writer.rs (262 + ace_writer/tables.rs 240) and command.rs (12 + command/command_enum.rs 493) split; the band list refreshed to 41 files with the two new 499s (core.rs, datasheet.rs) named; full workspace suite green (checkpoint: 64ff45c)
