# Files and the sidecar

This page explains what appears next to a database, who writes it and
when. It uses the Bike Shop sample, whose `.datacraft` sidecar ships with
its forms and query.

Status: checked against the build of 2026-12-04.

## The short version

Next to a database you may see at most three kinds of file:

| File | Owner | What it is |
| --- | --- | --- |
| `<database>.datacraft` | DataCraft | The design sidecar: field properties, queries, forms, reports and views |
| `<database>.ldb` / `.laccdb` | Access | An Access lock file; its presence makes the session read-only |
| `<database>.<pid>-<n>.tmp` | DataCraft | A momentary staging file for an atomic write; a crash can leave one behind |

`ui.json` is not next to the database; it is the application's own
settings file in the platform configuration directory.

## The design sidecar

**What it holds.** The sidecar is a versioned JSON document named after
the database (`bike_shop.mdb` → `bike_shop.datacraft`). It carries the
design layer DataCraft owns:

- field properties overlaid onto the physical table definitions,
- saved queries,
- forms and their controls,
- reports and their layouts,
- views (named `SELECT` statements).

It does **not** carry rows. The data stays in the database file.

**When it loads.** Opening a database looks for the sibling sidecar and
loads it automatically. Bike Shop ships with one, so its **Bike Finder**
form and **Expensive bikes** query are present on first open.

**When it is written.** Only when you ask: **File > Save**, then
**Save Design** under **Design Sidecar**. Every design edit changes the
in-memory document; the file follows on save. Opening or browsing never
writes the sidecar.

**What can go wrong.** A missing sidecar is normal — the database simply
has no DataCraft designs. A broken or foreign sidecar surfaces as a
sidecar error without blocking the open: its designs are not loaded, the
rows still open. The document also checks that its `database_name`
matches the database, so a sidecar copied beside a differently named
database is refused with the two names.

**Moving files.** The sidecar belongs to the database by name, not by
folder. Copying a database and its sidecar together keeps the designs as
long as the name stays the same. Moving only the database leaves the
designs behind; deleting the sidecar loses the designs but never the
rows. **Save a Copy** writes the database only — it does not duplicate
the sidecar. **Convert Database** is the path that carries the design
layer to a new name: it writes the converted database and a fresh
sidecar with the new name.

**Editing by hand.** The sidecar is readable JSON, but it is versioned
and validated. A hand edit that breaks the version, the database name or
an object shape is refused on the next open. Use the windows and
commands instead.

## Access lock files

Access creates `.ldb` (Jet3/Jet4 `.mdb`) or `.laccdb` (ACE `.accdb`)
beside a database it has open. DataCraft only detects the file:

- the session opens **read-only**,
- **File > Info** names the lock file,
- every write affordance is disabled with the reason.

DataCraft never creates or deletes a lock file. Close Access; the lock
file then disappears and the next open is writable. If Access crashed
and the file remains, remove it only after confirming no Access process
still holds the database.

## Staging files

A write that replaces a whole file — a database save, a sidecar save, a
compact — first writes a sibling staging file and then renames it over
the target. That is why an interrupted save cannot truncate the live
file.

A staging name looks like `shop.mdb.4321-7.tmp`. It normally lives for a
moment. After a crash, one can remain; later saves ignore it, and it is
safe to delete once no DataCraft instance is running. It is **not** a
backup: never rename it over the database by hand. Compact has no backup
either — make a copy before compacting if you need the old bytes.

## ui.json

The application settings live outside the database folder:

| Platform | Path |
| --- | --- |
| Windows | `%APPDATA%\datacraft\ui.json` |
| macOS | `~/Library/Application Support/datacraft/ui.json` |
| Linux | `$XDG_CONFIG_HOME/datacraft/ui.json` (or `~/.config/datacraft/ui.json`) |

It holds UI preferences only: language, appearance, window geometry, the
recent-database list, docked-pane sizes, navigation-pane preferences,
the low-power choice and the report-preview zoom. It never holds rows or
design data. Unknown or corrupt values fall back to defaults instead of
failing; deleting the file resets the interface without touching a
database.

## What never appears

- No journal, log or backup file is written next to a database.
- No lock file is created by DataCraft.
- No hidden copy of the database is kept; **Save a Copy** and **Convert
  Database** write exactly the file you name.
- Exports write exactly the target you choose.
- A successful write leaves no staging file behind.

Opening a database writes nothing into it and nothing next to it; the
application may only update the recent list in `ui.json`.

## Next

- [Concepts](../getting-started/concepts.md) — why designs live in a
  sidecar.
- [Compact and salvage](../how-to/compact-and-salvage.md) — the two
  whole-file operations.
- [Errors](errors.md) — the refusal text for a broken sidecar or a lock.
