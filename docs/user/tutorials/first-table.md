# Your first table

This tutorial builds a small table from nothing: three fields, five rows,
one commit. It ends with a table you can query and report on in the next
tutorials.

**You will get:** a database of your own, a table with an ID and three
text fields, and five saved rows.

## Before you start

You do not need a sample for this one. Create an empty database so the
result is yours.

1. Choose **File > New**.
2. Choose **Blank database**.
3. Keep **Jet4 (`.mdb`)** as the format (SQLite works too).
4. Enter a path, for example `C:\datacraft\practice.mdb`.
5. Choose **Create Database**.

The new database opens on **Home**; it has no tables yet.

## Design the table

1. Choose the **Create** tab, then **Table Design**.
2. DataCraft creates `Table` with two fields: `ID` (Long Integer) and
   `Field1` (Short Text, 255 characters).
3. Select `Field1`, type `Name` under **Rename field** and choose
   **Rename**.
4. Under **New field**, add `Category` and choose **Add Field**.
5. Add `Notes` the same way.

The design grid now shows `ID`, `Name`, `Category` and `Notes`. A new
field is Short Text (50 characters) in this release; a text-only table is
the path the design window offers. The table definition writes
immediately — there is no save step for the schema.

## Type five rows

1. Choose **View** to switch to the datasheet.
2. Click the highlighted empty row at the bottom.
3. Type a name, a category and a note; `Enter` moves through the cells.
   The default table's `ID` is a plain Long Integer, not an AutoNumber:
   type `1`, then `2`, and so on.
4. Add four more rows.
5. Press `Ctrl+S` (`⌘S`) and choose **Apply Changes** in the
   **Pending Changes** window.

The five rows are one atomic batch. If the apply fails, every edit stays
pending and the database stays untouched.

## Check the result

- The status line names five records.
- A blank note shows `(NULL)`, not an empty string.
- Close the table tab and reopen it from the navigation pane: the rows
  are still there.
- Close the database from **File > Close Database** and reopen the file:
  the table and rows are on disk.

If a value refuses, the field name and the rule appear in the editor; `Esc`
abandons the cell.

## Same headless

The table and its rows are ordinary commands: `CreateTable` carries the
full definition, `InsertRow` adds one row, and the pending batch is
`PreviewWrite` → `ApplyWrite`. A schema edit such as `AddField` is one
command too.

## Next

- [Query and filter](query-and-filter.md) — turn the table into a saved
  question.
- [Edit rows](../how-to/edit-rows.md) — the full editing story.
