# BACKLOG_ARCHIVE.p122.md — Shard (Phase 122, append-only)

> Created 2026-12-03T20:51 — home for item blocks archived in the context of Phase 122 (rotation: last active phase, H14/34.2).
> Contains: items archived during Phase 122. Header is write-once — never edited.

---

### [x] M149 — publish-release.ps1 misreads the release run list (one array element carrying five ids) — 🟡
- **Location:** `scripts/publish-release.ps1` (the tag step: `gh run list --workflow release.yml ... | ConvertFrom-Json | Where-Object { $_.headBranch -eq $tag }`).
- **Problem:** `ConvertFrom-Json` turns the five runs into one array; `Where-Object` then filters that array as a single object (the member enumeration makes the comparison truthy), so the pipeline yields one element that is the whole array. `$releaseRun[0].databaseId` printed all five ids (`release run 47006526856 45231742970 43607675085 43310995863 43262808856` on the 0.2.3 run) and the follow-up `gh run watch` received five positional arguments. The 0.2.3 release itself was verified green independently (run 47006526856), but the script's own gate reported it wrongly and would have accepted a red release run.
- **Approach:** iterate the parsed runs element by element (`foreach ($r in $runs) { if ($r.headBranch -eq $tag) { ... } }`) or cast the parsed output to `[array]` before the filter; assert exactly one run for the tag, then call `gh run watch` with the scalar id and keep the exit-code check.
- **Acceptance:** the next release's script log shows `release run <single id> (<status>)`, the watch result, and a failing release workflow stops the script with `release workflow failed`.
- **Found:** 0.2.3 release run, 2026-12-03 (the draft was created correctly, but the script's tag gate misreported the run).
- **Done:** fixed in 631e7fc (run list flattened after ConvertFrom-Json; verified under powershell 5.1 and pwsh 7)

---

### [x] M144 — Sidecar load leaves stale form filters (a re-created form inherits them) — 🟡
- **Location:** `crates/datacraft-core/src/forms.rs` (`LoadDesignDocument` / sidecar replace) and `state.form_filters`.
- **Problem:** Loading a design document replaces `db.forms` without pruning `state.form_filters`. After a sidecar load that removes a filtered form, `form_filter("Card")` still returns criteria for a form that no longer exists, and a later form named `Card` silently inherits the stale filter. Found by the 116 coverage tests (agent report, the only reachable route to `core.rs:206`).
- **Approach:** Prune every filter whose form is absent when the document is replaced (and on close), one rule in core; pin it with a bus test (load a sidecar that removes the filtered form, then query the filter state and open a same-named form).
- **Acceptance:** After a sidecar load, filters exist only for forms present in the loaded document; a re-created same-named form starts unfiltered; the test is committed green.
- **Found:** 116.4 coverage tests, 2026-12-01.
- **Done:** fixed in 483ccd0 (test 38d53b8)

## ✅ Done Index

> One-liner per completed item (details above).

- M149 — publish-release.ps1 misreads the release run list (one array element carrying five ids) — done (fixed in 631e7fc (run list flattened after ConvertFrom-Json; verified under powershell 5.1 and pwsh 7))
- M144 — Sidecar load leaves stale form filters (a re-created form inherits them) — done (fixed in 483ccd0 (test 38d53b8))
