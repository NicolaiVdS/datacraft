# Build a query

This page creates a saved query in the QBE grid, runs it and finds the
rows again. It uses the **Bikes** table of the Bike Shop sample.

## Before you start

A DataCraft query is a **design object**, not rows. It lives in the
`.datacraft` sidecar and is written when you save the design sidecar. A
native Access query is different: it is listed read-only and runs when it
stays inside the qualified dialect.

The QBE grid reads **one source table** at a time. Multi-table joins
belong to the SQL window or to a native Access query.

## Create the query

1. Choose the **Create** tab, then **Query Design**.
2. DataCraft creates a query named `Query` (or the next free name) and
   opens it in the design view.
3. In the **Table:** row, type the source table, for example `Bikes`.
4. In the **Field:** row, type the field names left to right, for
   example `Model`, `FrameSize`, `Price`. Each committed cell is a column.

Cells commit on `Enter` or when focus leaves them. The identifiers are
checked against the schema, so a misspelled field answers precisely
instead of producing an empty result.

![The QBE design view of a saved query over Bikes, with fields, a sort and a criterion](../images/query-design.png)

## Shape the result

- **Sort:** in the **Sort:** row choose `ascending`, `descending` or
  `(not sorted)` per column. The leftmost sorted column wins first; the
  next breaks ties.
- **Show:** clear a **Show:** box to use a column in a criterion without
  displaying it.
- **Criteria:** type an expression in the **Criteria:** row, for example
  `> 100` or `Like "A*"`. Criteria on different columns are ANDed.
  Right-clicking a criteria cell offers **Expression…**, which opens the
  cell's text in the **Expression** window; **Apply** writes it back.
- **or:** a second **or:** row adds an alternative to the same column;
  rows are ORed, columns inside one row are ANDed.
- **Clear criteria** empties every criterion cell without touching the
  fields or the sort.

The supported forms are the comparisons `=`, `<>`, `<`, `<=`, `>`, `>=`
and `Like` with `*`, `?` and `#` wildcards. A form the engine cannot
execute answers a precise refusal instead of matching silently.

## Run and read

1. Choose **Run**. The grid reports how many rows the query returned.
2. Choose **View** on the contextual tab to switch between the design
   grid and the datasheet result. **View** toggles back the same way.
3. A failed run shows its reason in place of the result.

The result is read-only: a query does not edit its source. Use the
datasheet of the table for edits.

## Save the design

Choose **File > Save**, then **Save Design** under **Design Sidecar**
(`Ctrl+S` does the same when no row batch is pending). The query then
appears under **Queries** in the navigation pane and can be opened,
designed, executed by a form button or reached by an agent.

## SQL instead of QBE

1. Choose **Database Tools**, then **SQL**.
2. Type one `SELECT` or `WITH` statement and run it.

The window is read-only on every source. On SQLite the statement runs on
the file itself with the full dialect; on Jet/ACE, CSV and Excel it runs
over materialized rows in a throwaway SQLite database, so the dialect is
SQLite's. A write statement answers `writes stay on the command bus`.

## Tips

- One source table per QBE query; joins belong to the SQL window.
- Criteria on one row are ANDed; the `or:` row is ORed.
- An unchecked `Show:` box keeps a column for a criterion without displaying it.
- Identifiers are schema-checked, so a typo refuses instead of returning nothing.

## Limits

- One source table per sidecar query; no joins, grouping or aggregates in
  the QBE grid.
- The raw criteria language is a documented subset; unsupported forms
  refuse rather than degrade.
- A native Access query executes only inside the qualified dialect and is
  never rewritten.
- Query results are read-only and are not stored; only the design is
  saved.

## Same headless

`CreateQuery` creates the object; `SetQbeCell` writes one grid cell
(table, field, sort, show or criterion); `RunQuery` executes;
`ClearQbeCriteria` resets the criteria; `RunSql` is the SQL window.

```text
datacraft-cli exec '{"CreateQuery":{"name":"Fast bikes"}}' --db bike_shop.mdb
datacraft-cli exec '{"SetQbeCell":{"query":"Fast bikes","row":"table","col":0,"value":{"kind":"text","value":"Bikes"}}}' --db bike_shop.mdb
datacraft-cli exec '{"RunQuery":{"query":"Fast bikes"}}' --db bike_shop.mdb
```

## Next

- [Sort, filter and find](sort-filter-find.md) — the session-only view.
- [Design a form](design-a-form.md) — run the query from a button.
