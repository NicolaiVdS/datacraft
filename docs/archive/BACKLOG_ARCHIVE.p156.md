# BACKLOG_ARCHIVE.p156.md — Shard (Phase 156, append-only)

> Created 2026-12-11T14:15 — home for item blocks archived in the context of Phase 156 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 156. Header is write-once — never edited.

---

### [x] H73 — Lock detection misses the .ldb of a Jet4 file named .accdb - DataCraft opens writable while Access holds the file — 🟠
- **Location:** `crates/datacraft-jet/src/port_lock.rs` (`detect_lock_file` maps the extension to one lock name: `mdb`→`ldb`, `accdb`→`laccdb`, anything else → no check), `docs/FORMAT-JET.md` ("Access co-existence: lock files" states the extension rule), `crates/datacraft-jet/tests/jet_capabilities.rs` (the existing lock-file pins).
- **Problem:** Access names the lock file after the database **format**, not the extension: field observation 2026-12-11 on a Windows VM - opening the Jet4 file `field.accdb` in Access created `field.ldb`. DataCraft looks only for `field.laccdb`, finds nothing and opens the database writable while Access holds it - the M59 read-only protection never fires for this file. `.mde`, `.accde` and `.accdr` get no check at all. Field impact: Linux users editing the SMB-shared field database while Windows users have it open in Access.
- **Approach:** Existence-only detection stays (M59 boundary unchanged, no lock file is created or deleted): for every Jet/ACE database, check both sibling names `.ldb` and `.laccdb`, whatever the extension; name the found file in the notice as today. A false positive only means read-only, never a write. Record the observation in FORMAT-JET and correct the extension rule there.
- **Acceptance:** A Jet4 database named `.accdb` with a sibling `.ldb` opens read-only with the notice naming the `.ldb`; an ACE `.accdb` with `.laccdb` and a `.mdb` with `.ldb` keep working; `.mde`/`.accde`/`.accdr` with either sibling open read-only; no sibling - unchanged writable behaviour; RED test first in `jet_capabilities.rs` (or a sibling test file); FORMAT-JET records the 2026-12-11 observation.
- **Found:** Windows VM test of the field co-existence setup, 2026-12-11 (split out of H72 point 4).
- **Done:** fixed in `a4214fb` (RED `6d14a9d`; docs `7434733`) - phase 156: detect_lock_file checks .ldb and .laccdb beside every Jet/ACE file; a Jet4 .accdb and .mde/.accde/.accdr open read-only while Access holds them; FORMAT-JET records the 2026-12-11 Windows VM observation

## ✅ Done Index

> One-liner per completed item (details above).

- H73 — Lock detection misses the .ldb of a Jet4 file named .accdb - DataCraft opens writable while Access holds the file — done (fixed in `a4214fb` (RED `6d14a9d`; docs `7434733`) - phase 156: detect_lock_file checks .ldb and .laccdb beside every Jet/ACE file; a Jet4 .accdb and .mde/.accde/.accdr open read-only while Access holds them; FORMAT-JET records the 2026-12-11 Windows VM observation)
