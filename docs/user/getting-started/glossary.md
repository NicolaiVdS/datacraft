# Glossary

The handbook uses one word per idea. This page maps the words an Access user
already knows onto DataCraft's terms, and explains the handful of words that
sound alike but are not.

## Everyday words

| Access says | DataCraft says | What it means here |
| --- | --- | --- |
| Database (`.mdb`, `.accdb`) | **Database** | The file you open. SQLite files, CSV directories and Excel workbooks open the same way. |
| Table | **Table** | One kind of thing, stored as rows and columns. |
| Field, column | **Field** | One property of that thing: a name and a kind. |
| Record, row | **Record** | One instance: one customer, one order. |
| Datasheet View | **Datasheet** | The grid where you read and edit rows. |
| Design View | **Design** | The surface where you change the schema or the layout. |
| Primary key | **Primary key** | The field(s) whose value identifies a record. |
| Foreign key | **Foreign key** | A field that points at another table's key. |
| Index | **Index** | A lookup structure the database maintains for you. |
| AutoNumber | **AutoNumber** | A number the database assigns; you do not type it. |
| Null | **`(NULL)`** | "No value" — different from an empty string. |
| Query (saved) | **Query** | A saved design that selects, joins or summarises rows. |
| Query Design | **QBE grid** | The visual query builder. |
| SQL View | **SQL window** | A read-only SQL surface over the open source. |
| Form (design) | **Form design** | The canvas where controls are placed. |
| Form View | **Form view**, **runtime** | The form as the person using it sees it. |
| Report (design) | **Report design** | Bands, grouping and layout. |
| Print Preview | **Report preview** | The rendered page sequence before export. |
| Macro | **Macro** | Access macro definitions; listed and read, never run. |
| Module, VBA | **Module**, **VBA** | Code stored in the file; extracted, displayed, analysed statically, never executed. |
| Linked Table | **Linked table** | A read-only inventory record that points at another database. Nothing is connected. |
| Relationship | **Relationship** | A declared link between two tables, with its cascade rules. |
| Compact & Repair | **Compact**, **Salvage** | Compaction rewrites a healthy file; salvage rescues a damaged one. |
| Navigation Pane | **Navigation pane** | The object list on the left. |
| Backstage | **File backstage** | The full-page File area: open, new, save, info, options. |
| Ribbon | **Ribbon** | The tabbed command bar at the top. |
| Pending changes | **Pending Changes** | The batch of edits waiting for `Ctrl+S`. |

## Headless words

| Word | Meaning |
| --- | --- |
| **Command** | One action on the shared bus. Every ribbon click, CLI call and MCP request is exactly one command. |
| **CLI** | `datacraft-cli`, the terminal client: `open`, `exec`, `repl`. |
| **MCP** | `datacraft-mcp`, the JSON-RPC endpoint an agent talks to. |
| **Snapshot** | The serialisable state a client reads: open database, objects, tabs, capabilities. |

A how-to page ends with a "Same headless:" line naming the command, so the
button and the agent call are traceable to one another.

## Words that are not synonyms

- **Database and table.** A database holds tables; a table is not a database.
- **View and datasheet.** A datasheet is a way to show a table. A view is a
  stored SQL definition that belongs to the file.
- **Query and filter.** A filter narrows the rows in front of you and lives
  only for the session. A query is a saved design that can be reopened.
- **Report and export.** A report has a layout and pages. An export writes a
  table's rows to a file.
- **Design and data.** Design changes structure or layout; data changes rows.
  The two are stored differently — designs can live in the sidecar.
- **Sidecar and backup.** The sidecar holds DataCraft's designs for one
  database. It is not a copy of the database, and it is not a backup.
- **Read-only and broken.** A read-only source opens fully; only commands
  that would write are refused, with the reason.

## Where the words come from

DataCraft is an independent clean-room project. It borrows no Access code,
no Access assets and no vendor wording beyond the everyday terms above.
Where a term is Access-specific and would mislead (for example "Repair"),
the handbook uses DataCraft's own word instead.
