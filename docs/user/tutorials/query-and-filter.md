# Query and filter

This tutorial saves a question about a table: show the bikes whose model
contains an `e`, sorted by name. It uses the **Bikes** table of the Bike
Shop sample.

**You will get:** a saved query that returns rows, a sorted result you can
read in the datasheet, and the query in the navigation pane.

## Before you start

Open **Samples > Bike Shop**. The sample has a table `Bikes` with six
rows. A query is a design object, so it lives in the sidecar.

## Create the query

1. Choose the **Create** tab, then **Query Design**.
2. DataCraft creates a query named `Query` (or `Query1`) and opens the QBE
   grid.
3. In the **Table:** row, type `Bikes` and press `Enter`.
4. In the **Field:** row, type `Model`, `Price` and `InStock`, one per
   column. Commit each with `Enter`.

The field cells are checked against the table; a typo answers precisely.

## Filter and sort

1. In the **Criteria:** row under `Model`, type `Like "*e*"` and press
   `Enter`.
2. In the **Sort:** row under `Model`, choose `ascending`.
3. Leave every **Show:** box ticked.

The criterion is one `Like` pattern with `*` wildcards. A criterion on a
number column could be `> 2000`; criteria on different columns are ANDed.

## Run it

1. Choose **Run**. The grid reports the row count.
2. Choose **View** to switch to the datasheet result. The matching bikes
   appear, sorted by model.
3. Choose **View** again to return to the design grid.

The result is read-only. The table is untouched; the query only reads it.

## Save and reopen

1. Choose **File > Save**, then **Save Design** under **Design Sidecar**.
2. Close the query tab and find `Query` under **Queries** in the
   navigation pane.
3. Double-click it: the design grid returns. **View** shows the same
   result.

## Check the result

- The result contains only models with an `e` in the name.
- The `Model` column is ascending.
- The row count matches the visible rows.
- Reopening the database still lists the query under **Queries**.

## Try a second criterion

Change the criterion to `Like "A*"` and run again: only models starting
with `A` remain. **Clear criteria** resets the cell without deleting the
field columns.

## Same headless

`CreateQuery` creates the object; `SetQbeCell` writes the table, field,
sort or criterion cell; `RunQuery` executes it. The saved design lives in
the sidecar, exactly like the form from the next tutorial.

## Next

- [Form and report](form-and-report.md) — put the query's table on a form
  and a report.
- [Build a query](../how-to/build-a-query.md) — the full QBE and SQL
  surface.
