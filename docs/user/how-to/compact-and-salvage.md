# Compact and salvage a database

This page tidies a Jet/ACE file and recovers what is readable from a
damaged one. It uses the Bike Shop sample; compact a copy so the shipped
file stays as it is.

## Before you start

Compacting is a maintenance write: it replaces the file at its own path.
Work on a copy when you are experimenting (**File > Save**, **Save a
Copy**), and close the database in any other application first.

Salvage never touches its source. It reads the file page by page,
reports what is damaged and, when you ask for it, writes the readable
rows into a new file.

## Read the health facts

1. Choose **File**, then **Info**.
2. Read the facts about the open database: name, path, format, table and
   relationship counts, the driver's own facts, and **Integrity check**.

**Integrity check** says `ok` or names the finding. A finding does not
block the open: you can still read what is readable. For a Jet/ACE file
the check scans the page types; for SQLite it runs a bounded
`quick_check`.

If an Access lock file sits beside the database, **Info** names it and
the session is read-only until the lock is gone.

## Compact a Jet/ACE database

1. Open the database you want to tidy and choose **File > Info**.
2. Choose **Compact Database**.

DataCraft reads every table and row, writes a fresh file of the same
family from its own engine-written template, restores AutoNumber
identities and user relationships, verifies names, values and
relationships against the source, then swaps the staged file into place
at the original path. The session refreshes against the new file; the
`.datacraft` sidecar follows the unchanged path.

The button is capability-gated. When compact is not available, the page
names the reason instead of offering a dead control:

- **Jet3** is read-only for DataCraft.
- A **password-protected** file refuses, so the password never has to be
  replayed into a rewrite.
- A database **locked by Access** refuses without touching the file.
- **SQLite** and **CSV** sources do not compact; their drivers declare
  the capability absent.

Compacting does not change the format family. To move a database between
Jet/ACE and SQLite, use **File > Save > Convert Database**.

## Salvage a damaged file

1. Choose **File > Info**, then **Salvage Database…**.
2. Pick the damaged source. It may be a file that no longer opens.
3. Pick the rescued copy's path, or leave the target empty for a report
   only.
4. Read the report.

The report scans every page locally and names each damaged page with its
precise reason. Catalog names are attached where they are readable; a
page whose directory is broken still gets a stable label. Every readable
row is recovered: a broken directory costs only that page, a broken row
only its slot, and overflow rows resolve back into their values.

With a target, DataCraft writes the recovered content into a new verified
Jet/ACE file. A failed verification creates no file at the target, so
success means a rescued copy exists and failure means nothing does. The
source stays byte-identical either way.

## Tips

- Compact writes a fresh verified file and swaps it atomically at the same path.
- Salvage always writes a new file; without a target it is report-only.
- Jet3, password-protected and locked sessions refuse before touching anything.
- Compact after large deletes to reclaim pages.

## Limits

- Compact replaces the open file in place; it is not a backup. Make a
  copy first if you need the old bytes.
- Compact works on Jet4/ACE only, and refuses Jet3, password-protected
  files and Access-locked sessions.
- Salvage is path-based and does not need an open session. It does not
  repair the original file.
- Jet3 salvage is report-only: the readable pages and rows are reported,
  but no rescued copy is written.
- Password-protected, Office-encrypted and Access-locked files refuse
  salvage without being modified.
- SQLite and CSV have no salvage path and answer a precise refusal.
- A successful compact or salvage is verified by reading it back; there
  is no partial success.

## Same headless

The Info buttons dispatch one command each:

```text
datacraft-cli exec '{"CompactDatabase":null}' --db bike_shop.mdb
datacraft-cli exec '{"SalvageDatabase":{"path":"damaged.mdb","target":null}}' --json
datacraft-cli exec '{"SalvageDatabase":{"path":"damaged.mdb","target":"rescued.mdb"}}' --json
```

`target: null` is the report-only mode. The same objects go through MCP
`dispatch`.

## Next

- [Open a database](open-a-database.md) — the health facts at open.
- [Import and export a table](import-and-export-tables.md) — take the
  data out before a risky repair.
