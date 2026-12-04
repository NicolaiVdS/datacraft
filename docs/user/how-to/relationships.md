# Relationships

This page creates and removes a relationship and explains what the
declaration does to writes. It uses the **Bikes**, **Customers** and
**ServiceOrders** tables of the Bike Shop sample.

## Before you start

A relationship is schema, not design data. It is written into the
database when you create or delete it — there is no sidecar save step.
On a read-only source the create and delete controls are disabled with
the reason.

The window lists the database's **user** relationships. Access's internal
`MSys*` rows are filtered at load and cannot be offered for deletion.

## Open the window

1. Choose the **Database Tools** tab, then **Relationships**.
2. The window lists every user relationship and paints the involved
   tables as boxes with connecting lines.
3. The window can float or dock: its **Dock** menu offers **Dock Right**,
   **Dock Bottom** and **Float**.

The canvas is a computed diagram, not a draggable ER editor: boxes are
laid out deterministically and the only actions are **New Relationship**
and the per-row **Delete**.

## Create a relationship

1. Choose **New Relationship**.
2. Pick the child side: **Referencing table** (for example
   `ServiceOrders`) and **Referencing field** (for example `BikeId`).
3. Pick the parent side: **Referenced table** (`Bikes`) and
   **Referenced field** (`Id`).
4. Tick **Cascade delete** or **Cascade update** if a parent change
   should follow into the child rows.
5. Choose **Create Relationship**.

A refused create keeps the form open with the precise reason in the
status bar, so the choice can be corrected. A duplicate is refused.

## Delete a relationship

Choose **Delete** on the relationship's row. The declaration is removed
from the database; rows are not touched. Deleting the parent index or the
table that carries the relationship removes it too.

## What the declaration enforces

- **Orphans are refused.** An insert, update, undo-restore or batch whose
  child value has no matching parent row answers with the child table,
  column, value and parent. A `Null` child value passes.
- **Cascades follow the flags.** With the flag, the parent delete or key
  change rewrites or deletes the referencing rows inside the same
  operation; without it, a bound child refuses the change.
- **SQLite uses its own foreign keys** and its engine enforces them;
  Jet/ACE enforcement lives in the writer. The visible result is the
  same.
- **Composite keys** enforce their first declared pair; the second pair is
  the documented boundary.

## Limits

- One relationship at a time; editing an existing one means delete and
  recreate.
- Access's system relationships are hidden and never writable.
- CSV and Excel declare no relationship support; their controls are
  disabled.
- The canvas is read-only and computed; drag-and-drop layout is not part
  of this release.
- A cascading write is an undo-history barrier: the history does not
  replay across it.

## Same headless

`CreateRelationship` and `DeleteRelationship` carry the same declaration:

```json
{"CreateRelationship":{"relationship":{"table":"ServiceOrders","column":"BikeId","related_table":"Bikes","related_column":"Id","cascade_delete":true,"cascade_update":false}}}
```

Send it through `datacraft-cli exec` or MCP `dispatch`; the schema write
happens immediately, exactly as the button does.

## Next

- [Design a table](design-a-table.md) — the fields the relationship uses.
- [Edit rows](edit-rows.md) — what an orphan refusal looks like while
  typing.
