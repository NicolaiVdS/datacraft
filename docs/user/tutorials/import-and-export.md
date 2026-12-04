# Import and export

This tutorial moves a table out as CSV and back in as a new table. It uses
the **Bikes** table of the Bike Shop sample and a blank practice database.

**You will get:** a CSV of the bikes, an imported copy in another database
with the same rows, and a JSON export you can inspect.

## Before you start

Open **Samples > Bike Shop** and double-click **Bikes**. The table must
stay untouched; both operations write a new file or a new table.

## Export the table

1. In the datasheet's trailing row choose **Export CSV…**.
2. Save the file as `bikes.csv` in a folder you can find.
3. The status bar confirms the export.

The file has a header row with the field names and one record per row; a
`Null` cell is empty and a decimal keeps its declared scale.

## Create the target database

1. Choose **File > New**.
2. Choose **Blank database** and keep Jet4.
3. Enter `import-practice.mdb` and choose **Create Database**.

The new database opens on **Home** with no tables.

## Import the CSV

1. Choose the **External Data** tab, then **Import File**.
2. Under **Source file**, enter or browse to `bikes.csv`.
3. Choose **Load Preview**.
4. Check the field names and inferred kinds, the leading rows and the
   detected encoding and delimiter.
5. Keep `bikes` as the **Target table** name and choose **Import**.

The import creates the table and inserts every row through the normal
write path. The source CSV is not modified.

## Check the result

- The imported table has the same six rows as Bike Shop's `Bikes`.
- The field kinds were inferred: `Id` and `Price` are numeric, `InStock`
  is Yes/No, `Added` is a date, text stays text.
- Bike Shop still shows its six rows; the export did not touch it.
- The navigation pane lists the new `bikes` table.

## Export JSON as a second form

1. Open the imported table.
2. Choose **Export JSON…** and save `bikes.json`.
3. Open the file in a text editor: it carries the table name, a
   field-kind schema and typed rows; binary values would be hex.

## Limits

- Import creates a table; it never appends to an existing one.
- The target name must be free, and the source must have a header row.
- A ragged CSV row or undecodable bytes refuse with the row or the
  encoding named.
- Export always carries the whole table in storage order; there is no
  filtered export and no overwrite.

## Same headless

`ImportFile` and `ExportTable` are the same two commands the windows
dispatch:

```text
datacraft-cli exec '{"ExportTable":{"table":"Bikes","format":"csv","path":"bikes.csv"}}' --db bike_shop.mdb
datacraft-cli exec '{"ImportFile":{"source":"bikes.csv","table":"bikes"}}' --db import-practice.mdb
```

## Next

- [Convert and compact](convert-and-compact.md) — change the file family
  and tidy the result.
- [Import and export a table](../how-to/import-and-export-tables.md) — the
  full format matrix.
