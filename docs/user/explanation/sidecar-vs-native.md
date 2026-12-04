# Sidecar versus native

Access keeps its forms, reports and queries inside the database file.
DataCraft keeps the designs it owns in a separate **sidecar** file next to
the database. This page explains why, and what follows from it.

## Two places for design

| Design | Lives in | DataCraft can |
| --- | --- | --- |
| Tables, fields, rows, indexes, relationships | the database file | read and write, within the verified paths |
| DataCraft forms, reports, queries, views | `<database>.datacraft` | create, edit, delete, save |
| Field properties DataCraft owns | `<database>.datacraft` | edit, overlaid on the physical catalog |
| Native Access queries | the database file | list and execute the qualified dialect; never rewrite |
| Native Access forms and reports | the database file | list read-only; definitions are not decoded |
| Macros and VBA | the database file | extract, display and analyse; never run or write |

The sidecar is versioned JSON, named after the database, and checked
against the database name when it loads. It is not part of the database
and never hidden inside it.

## Why a sidecar

- **Access's design formats are not public in full.** Rewriting a native
  form or report would be guesswork with a real chance of corrupting an
  object Access still needs. DataCraft does not do it.
- **Your data and your designs move independently.** Copying rows to a
  new database does not have to drag a form layout along, and a design
  change is a small, diffable file.
- **Interoperability stays honest.** Access can still open and change the
  data; DataCraft's designs are additional, not a replacement of Access's
  objects.
- **A broken design cannot break the data.** A missing or invalid sidecar
  leaves the rows readable; it only costs the designs.

## The consequences

- Moving the database without the sidecar keeps the rows and loses the
  DataCraft designs.
- Moving both, with the same database name, keeps both.
- **Save a Copy** writes the database only; it does not duplicate the
  sidecar.
- **Convert Database** writes the new database and a fresh sidecar whose
  database name follows the new file.
- Deleting the sidecar is safe for the data and destructive for the
  designs; back it up like any other project file.
- Native Access forms and reports stay Access's. Use them in Access; use
  DataCraft's designer for DataCraft forms.

The exact file names, the lock file and the staging file are described in
[Files and the sidecar](../reference/files-and-sidecar.md).

## Next

- [Clean room and Access](clean-room-and-access.md) — why the formats are
  reimplemented.
- [One command, one action](one-command-one-action.md) — why the GUI and
  an agent agree.
