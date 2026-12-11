# PROGRESS_ARCHIVE.p156.md — Shard (Phase 156, append-only)

> Created 2026-12-11T15:24 — home for the detail block of Phase 156 on completion.
> Contains: Phase 156 — Access lock-file detection by format, not extension (H73). Header is write-once — never edited.

---

### Phase 156 — Access lock-file detection by format, not extension (H73)

**Scope (Steps):**

- **156.1 H73: check both lock names (.ldb and .laccdb) beside every Jet/ACE database - RED pin, then the fix**
- **156.2 H73: record the 2026-12-11 lock-name observation in FORMAT-JET and the co-existence rows, canonical verification set and phase gate**
**Verification:** canonical set green locally (2719 passed, 0 failed, 7 ignored; clippy, rustdoc, fmt, < 500 lines); PR #1 CI run 48791480339 green on ubuntu, windows, coverage (95.547 %), the ubuntu mdb-tools oracle and every gate job. Documented exception: both macOS jobs were cancelled in all three attempts without running a step ("not acquired by Runner of type hosted", macOS arm64 capacity) - the H73 change is an existence check on two sibling names and has no platform-specific path, so the phase closes on the green legs (human decision 2026-12-11). (checkpoint: f801d46)
