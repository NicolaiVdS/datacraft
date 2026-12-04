# Convert and compact

This tutorial tidies a Jet database and turns a copy of it into SQLite. It
uses the `practice.mdb` from [Your first table](first-table.md); Bike Shop
works the same way.

**You will get:** a compacted Jet file, a SQLite twin with the same table
and rows, and the knowledge of when each operation is safe.

## Before you start

Open `practice.mdb` (or a copy of Bike Shop). Both operations replace or
create a whole file, so a copy is the safe place to experiment.

- **Compact** rewrites the open file at its own path.
- **Convert** writes a new file of the other family and leaves the source
  open and untouched.

Neither is a backup.

## Compact the Jet file

1. Choose **File > Info**.
2. Read the facts and **Integrity check**; `ok` means no finding.
3. Choose **Compact Database**.
4. Wait for **Database compacted**. The session refreshes against the new
   file, and the sidecar path stays the same.

The compacted file carries the same tables, rows, AutoNumber identities
and relationships, verified by a read-back before the swap. A source that
cannot compact — Jet3, a password-protected file, an Access-locked
session — disables the button and names the reason.

## Convert to SQLite

1. Choose **File > Save**, then **Convert Database**.
2. Enter the target path, for example `practice.sqlite`.
3. Choose **Convert to SQLite (.sqlite)**.
4. Wait for the completion notice. The source stays open.

The converter moves the schema, rows, relationships and declared
single-column indexes, verifies the new file as a reader, and only then
reports success. A failure removes the partial target. The design sidecar
follows the converted name with its database name rewritten.

## Open and check the twin

1. Choose **File > Open**, enter `practice.sqlite`, and choose **Open
   Database**.
2. Open the table: the same fields and the same rows are there.
3. Choose **File > Info**: the format is SQLite, with the driver facts
   and a `quick_check` verdict.
4. Reopen `practice.mdb`: the compacted original is still a Jet file with
   the same rows.

## Check the result

- The compacted `.mdb` opens and shows the expected table and rows.
- The `.sqlite` twin has the same table name, fields and row count.
- A relationship in the source would appear in the twin's
  **Relationships** window; the practice table has none.
- The converted target has no password; set one afterwards with
  **Change Password** if needed.

## Limits

- Compact is Jet4/ACE only; Jet3, password-protected and Access-locked
  sessions refuse.
- Convert covers Jet4/ACE and SQLite. Jet3, CSV and Excel sources answer a
  precise `unsupported`.
- An existing target is refused; the source is never overwritten.
- Composite or engine-automatic indexes stay inventory-only; declared
  single-column indexes move.
- A tri-state boolean `Null` cannot enter a Jet target and refuses with the
  column named.

## Same headless

`CompactDatabase` and `ConvertDatabase` are the two commands:

```text
datacraft-cli exec '{"CompactDatabase":null}' --db practice.mdb
datacraft-cli exec '{"ConvertDatabase":{"path":"practice.sqlite","format":"sqlite"}}' --db practice.mdb
```

## Next

- [Compact and salvage](../how-to/compact-and-salvage.md) — the rescue
  path when a file is damaged.
- [Index](../index.md) — back to the map.
