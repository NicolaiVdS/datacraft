# Design a table

This page creates a table and changes its fields: add, rename, delete and
mark a field required. It uses the Bike Shop sample, but works on a new
table so the sample's own tables stay untouched.

## Before you start

If you want to keep the sample pristine, save a copy first: **File >
Save**, enter a path under **Save a Copy**, and choose **Save Copy**.
Then open the copy.

A table has two surfaces: the datasheet changes rows, the design view
changes the definition. This page is the design view. Its edits are
schema edits and write immediately, unlike the datasheet's staged row
batch.

## Create a table

1. Choose the **Create** tab, then **Table Design**.
2. DataCraft creates an empty table named `Table` (or the next free
   name), opens it in the design view and gives it two fields: `ID`
   (Long Integer) and `Field1` (Short Text, 255 characters).

To open an existing table's definition, right-click it in the navigation
pane and choose **Design**.

![The Bikes table in design view: the field grid and the property sheet of the selected field](../images/table-design.png)

## Read the design grid

The grid has three columns: **Field Name**, **Data Type** and
**Caption**. Click a row to select the field. Below the grid, the
property sheet shows the selected field's properties:

| Property | Meaning |
| --- | --- |
| **Caption** | The label a form or report may show instead of the field name |
| **Default Value** | An expression evaluated when a new row leaves the cell empty |
| **Validation Rule** / **Validation Text** | The expression a row must satisfy, and the message shown when it does not |
| **Input Mask** | The typing pattern for text and date input |
| **Format** | The display format of the stored value |
| **Required** | Whether a `Null` value is refused |
| **Allow Zero Length** | Whether an empty string is allowed in a text or memo field |
| **Indexed** | `No`, `Yes (Duplicates OK)` or `Yes (No Duplicates)` |

## Change the fields

1. **Add a field.** Type a name under **New field**, choose its
   **Data Type** (Short Text, Number, Date/Time, Yes/No, Currency or Long
   Text), and choose **Add Field**. Existing rows get `Null` in it.
2. **Rename a field.** Select the field, type the new name under
   **Rename field** and choose **Rename**. Row data is preserved.
3. **Delete a field.** Select the field and choose **Delete**. The
   column and its values are removed; this cannot be undone.
4. **Edit the properties.** Select the field and change **Caption**,
   **Default Value**, **Validation Rule**/**Validation Text**, **Input
   Mask**, **Format**, **Required**, **Allow Zero Length** or
   **Indexed**, then choose **Apply**. One Apply is one properties write;
   a refused value keeps the draft with the precise reason.

Add, rename and drop write immediately; the property sheet submits on
**Apply**. `Ctrl+S` still saves the design sidecar (forms, reports, queries
and views), not the table definition.

The datasheet covers the two frequent edits without opening the design
view: double-click a field's header (or choose **Rename Column…** from its
context menu) to rename it, and choose the trailing **Click to Add** cell
after the last column to append a field with its type. Both dispatch the
same `RenameField`/`AddField` commands and stay unavailable on a read-only
source.

## Indexes and relationships

A field's **Indexed** state is part of its definition. `Yes (No
Duplicates)` enforces uniqueness: an insert or update that would repeat
a value is refused, and adding such an index over existing duplicates is
refused with the involved rows named. `Null` values stay free.

A relationship between two tables is schema too. The **Relationships**
window creates and deletes them over the same command bus. Declared
relationships are enforced on writes: a child value that references no
parent row is refused instead of silently becoming an orphan, and a
relationship's cascade flags decide what a parent delete or key change
does to the children.

## Rename or delete a table

- Press `F2` on the open table, or use the navigation pane's context
  menu, to rename it. Open tabs, saved state and sidecar references
  follow; a refused name keeps the dialog with the reason.
- The navigation pane's **Delete** drops the table after a confirmation
  and closes its dependent tabs.

## Tips

- Design edits write immediately; there is no Save step for the schema.
- Renaming a field keeps its rows; saved designs that bind the old name are not re-pointed (only a table rename follows its references).
- `Yes (No Duplicates)` is the index for a unique key.
- Delete a table only when no relationship protects it.

## Limits

- The design window chooses a kind for a **new** field. Changing the kind
  of an existing field is not supported; delete and recreate it, or use
  the command vocabulary with a full field definition.
- Adding a required field to a non-empty table is refused.
- CSV directories have no schema alteration. SQLite supports adding and
  renaming a column and index-only property changes natively; a drop or a
  rewrite beyond that refuses precisely.
- A read-only source disables the design controls and names the reason.
- A relationship with a composite key enforces its first declared pair;
  cascading deletes and key changes are covered by the later
  **Relationships** page.

## Same headless

Every design edit is one command:

- `CreateTable` with the full definition (name, field kinds and
  properties) — the path to a table the design view cannot type yet.
- `AddField`, `RenameField`, `DropField`, `SetFieldProperties` for the
  field-level edits, including a different kind or an index state.
- `RenameObject` and `DropTable` for the table itself.

```text
datacraft-cli exec '{"RenameField":{"table":"Table","field":"Field1","new_name":"Note"}}' --db copy.mdb
datacraft-cli exec '{"DropTable":{"table":"Table"}}' --db copy.mdb
```

## Next

- [Edit rows](edit-rows.md) — type data into the table you designed.
- [Import and export a table](import-and-export-tables.md) — bring a
  whole table in or out.
