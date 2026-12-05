# Frequently asked questions

Short answers to the questions that come back most often. Each answer
names the page with the long version.

## Does opening a database change the file?

No. Opening is read-only: DataCraft reads the catalog, the rows you look
at and the sample designs, and writes nothing. It writes when you ask -
a staged row batch or a schema edit goes into the database, a form, query
or report design into the sidecar. Closing without saving leaves the
database exactly as it was.

## Where are forms, queries and reports stored?

In `<database>.datacraft`, the design sidecar next to the database file.
The database itself stays a plain Access or SQLite file that other tools
can open. Copy both files to move a database with its designs; delete the
sidecar and the designs are gone while the data stays. The long version is
[Files and the sidecar](../reference/files-and-sidecar.md).

## Why does my VBA code not run?

DataCraft never executes macros or VBA. It extracts, displays and analyses
the modules so you can see what a database contains, and it says so
wherever a module is shown. Running code is out of scope by design; the
reason is in [No VBA execution](no-vba-execution.md).

## Can I edit an Excel workbook?

No. Excel workbooks are a read source: sheets appear as tables and can be
queried and exported, but never written. Copy the data into a database
first. [Open a database](../how-to/open-a-database.md) names the exact
boundary.

## Why does the SQL window refuse my UPDATE?

The SQL window runs one `SELECT` or `WITH` statement. Data changes go
through the datasheet and the designers, so every write is staged, shown
and undoable; a write statement in the SQL window answers a precise
refusal. See [Build a query](../how-to/build-a-query.md).

## Why does a filter return no rows?

Three usual causes. A `Null` value is not an empty string - filter it with
the column's `(Blanks)` entry, not with `""`. `Like` wildcards are `*`,
`?` and `#`, and the dialect follows the source. And filters combine with
AND: the status-bar chip lists every active one. See
[Sort, filter and find](../how-to/sort-filter-find.md).

## Why can I not open a linked table?

A linked table is inventory: DataCraft reads the link record, shows the
local name and the target, and stops there. Resolving the target and
connecting to it is not implemented, so opening the link answers that
precisely instead of pretending. The target is never dialled.

## Can I open a password-protected database?

Jet and ACE files can carry a password; DataCraft asks for it once and
does not store it. A password-protected Excel workbook is refused because
the workbook path is read-only. See
[Open a database](../how-to/open-a-database.md).

## Where do my settings live?

In `ui.json` in the platform configuration folder, never inside a
database: language, appearance, window geometry, the recent list, pane
layout and print-preview zoom. Deleting the file resets the interface; it
does not touch data. [Customize](../how-to/customize.md) lists the folder
per system.

## Is anything sent over the network?

No. DataCraft opens local files only, never connects to a server, never
resolves a link target and has no telemetry or update check. The
[security and privacy page](safety-and-privacy.md) explains what that
means for an audit.

## Why is a date before 1900 a text cell in my spreadsheet?

Typed date cells are deliberately not written: OLE and Excel calendars
disagree below 1900-03-01, and dates before 1899-12-31 have no Excel
serial at all. The text form is the only representation exact for every
value, so export stays exact instead of silently shifting a date. See
[Data types](../reference/data-types.md) and the export notes in
[Import and export tables](../how-to/import-and-export-tables.md).
