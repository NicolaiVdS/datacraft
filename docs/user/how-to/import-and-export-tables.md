# Import and export a table

This page moves a whole table in or out of an open database. It uses the
Bike Shop sample: export the **Bikes** table as CSV, then import that file
into a copy as a new table.

## Before you start

Import creates a new table, so the target database must declare both
table creation and row writes: Jet/ACE, SQLite and CSV directories do.
An Excel workbook does not, because every workbook session is read-only.

Export works on any open table, including read-only sources. It always
carries the whole table in storage order — filters, sorts and pending
edits do not change what is written.

## Import a file

1. First export the sample: open **Bikes**, choose **Export CSV…** in the
   trailing row and save `bikes.csv`.
2. Choose the **External Data** tab, then **New Data Source**.
3. Enter or browse to `bikes.csv` under **Source file**. The picker
   accepts `.csv`, `.txt`, `.tsv`, `.xlsx`, `.xlsm`, `.xls` and `.xlsb`.
4. Choose **Load Preview**.
5. Check the preview: field names with their inferred kinds, the leading
   rows, the detected encoding and delimiter, and the total row count.
6. Set the **Target table** name — it defaults to the file's stem — and
   choose **Import**.

The import creates the table and inserts the rows through the ordinary
write path, so field kinds, defaults, validation rules and required
fields apply per row. The source file is not modified.

An Excel workbook contributes one sheet: the first data sheet imports as
text in the coercion's canonical spellings. A multi-sheet workbook does
not import every sheet into one table.

## Export a table

1. Open the table in the datasheet.
2. In the datasheet's trailing row choose one format:
   **Export CSV…**, **Export JSON…**, **Export XLSX…** or
   **Export ODS…**.
3. Pick the target file in the save dialog.

The completion lands in the status bar's notice history. The target must
be a new file; an existing file is refused and left untouched.

| Format | What it carries |
| --- | --- |
| **CSV** | A header row with the field names, then one record per row, using the datasheet's text form (`Null` empty, `Yes`/`No`, the declared decimal scale) |
| **JSON** | One document with the table name, the field-kind schema and typed rows; binary values as hex, multi-value cells as arrays |
| **XLSX** | A worksheet with native number and boolean cells for the numeric and yes/no families; other kinds as the datasheet text |
| **ODS** | The same sheet contract as XLSX in OpenDocument form |

The spreadsheet sheet name is clamped to the format's rules. Dates stay
text on purpose: the OLE and spreadsheet date calendars disagree for
early dates, so text is the only exact common form.

## Tips

- The target table must not exist; choose a new name.
- Import reads the whole file; filters and views are not part of the transfer.
- CSV text keeps its exact bytes; XLSX and ODS use native cell types where they exist.
- Export never touches the open table.

## Limits

- Import creates a table; it never appends to an existing one. A target
  name that already exists is refused.
- Import expects a header row and one table per source. A CSV directory
  is opened as a database, not imported as one file.
- Encoding detection covers UTF-8 (with or without BOM), UTF-16LE/BE
  with BOM and Windows-1252. Undecodable bytes refuse instead of
  decoding lossily.
- ODF workbooks and password-protected workbooks refuse.
- Export has no filtered or partial mode, no styling and no overwrite.
- A table beyond the spreadsheet row ceiling refuses on **XLSX**; ODF
  defines no such ceiling.
- A value no target can represent answers precisely with the row and
  field before anything is written.

## Same headless

The windows dispatch two commands:

```text
datacraft-cli exec '{"ImportFile":{"source":"bikes.csv","table":"BikesCopy"}}' --db shop.mdb
datacraft-cli exec '{"ExportTable":{"table":"Bikes","format":"csv","path":"bikes.csv"}}' --db shop.mdb
```

`format` is `csv`, `json`, `xlsx` or `ods`. The same objects go through
MCP `dispatch`; an agent needs no separate export vocabulary.

## Next

- [Edit rows](edit-rows.md) — check what the import wrote.
- [Compact and salvage](compact-and-salvage.md) — tidy the file after a
  large import.
