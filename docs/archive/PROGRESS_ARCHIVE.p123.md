# PROGRESS_ARCHIVE.p123.md — Shard (Phase 123, append-only)

> Created 2026-12-03T21:48 — home for the detail block of Phase 123 on completion.
> Contains: Phase 123 — Packaging artifacts (AppImage, Windows installer). Header is write-once — never edited.

---

### Phase 123 — Packaging artifacts (AppImage, Windows installer)

**Scope (Steps):**

- **123.1 Linux AppImage: desktop entry, build/smoke scripts, release leg, CI lane, docs (M145)**
- **123.2 Windows per-user installer: Inno Setup script, release leg, install/uninstall smoke, docs (M146)**
**Verification:** CI run 47194197330: the Linux AppImage lane builds the image on ubuntu-22.04 and opens the Jet fixture, the samples and a CSV directory through the extracted CLI. Release dispatch 47198214059: all three package legs and the checksums job green; Inno Setup compiles the installer (11.9 s), silent install, installed CLI opens fixture/samples/CSV, the PATH task adds the entry, Apps & Features carries the stable name, uninstall removes the program files and PATH entry and the planted user database survives. Artifacts: release-windows-setup 14.8 MB, release-linux-appimage 21.5 MB, plus the three archives and release-bundle. Local: YAML parse, bash -n, AppImage layout check in WSL; docs_validate clean.
