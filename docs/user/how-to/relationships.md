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
2. The window lists every user relationship and paints the tables as
   field boxes with PK/FK markers and crow's-foot cardinality.
3. The window can float or dock: its **Dock** menu offers **Dock Right**,
   **Dock Bottom** and **Float**.

## The canvas

- **Fields and keys.** A box names the table and its fields; `PK` marks
  the referenced side, `FK` the referencing side.
- **Cardinality.** A bar at the parent and a crow's foot at the child read
  one-to-many; a unique child index draws one-to-one (a bar at both ends).
- **Zoom.** The **Zoom** menu offers 50 % to 200 %; the body scrolls in
  both axes, so a large diagram stays reachable.
- **Move a box.** Drag it; the position is stored per database in
  `ui.json` and survives a restart.
- **Select and create.** Click a box to select it, then **New
  Relationship** starts the form with that table as the referencing side.
  The box's context menu offers the same start.
- **Delete.** Right-click an edge and choose **Delete relationship**, or
  use **Delete** on the relationship's row.

![The Relationships window with two declared relationships and their key markers](../images/relationships.png)

## Create a relationship

1. Choose **New Relationship** (optionally after selecting a canvas box).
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

Right-click the edge on the canvas and choose **Delete relationship**, or
choose **Delete** on the relationship's row. The declaration is removed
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

## Tips

- A relationship is schema: it writes when you create it, with no sidecar save.
- The duplicate guard compares the column pair; a second constraint on it is refused.
- Cascade delete is destructive at write time; tick it deliberately.
- Composite keys are outside the supported boundary.

## Limits

- One relationship at a time; editing an existing one means delete and
  recreate.
- Access's system relationships are hidden and never writable.
- CSV and Excel declare no relationship support; their controls are
  disabled.
- The canvas layout is a UI preference: positions live per database path
  in `ui.json`, never in the sidecar. Deleting `ui.json` restores the
  deterministic default grid.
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
