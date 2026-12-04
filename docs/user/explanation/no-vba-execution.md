# No VBA execution

DataCraft extracts VBA source and lists macros. It never runs either.
This page explains why, and what you get instead.

## The boundary

- **VBA modules** are extracted from the database, shown in a read-only
  viewer with full-text search, and analysed statically.
- **Macros** are listed with their name and the readable arguments; no
  action tree is executed.
- **Button actions in DataCraft forms** dispatch a data command (open a
  form, open a report, run a query, apply a filter). They are not VBA.
- Access's own buttons and event procedures are **not** wired to
  DataCraft; they belong to Access.

## Why not run it

VBA is a general-purpose program inside a data file. A macro or event
procedure can read and write files, open network connections, start other
programs, call system APIs and change the database in ways no static list
can predict. Running it would turn a data tool into an untrusted runtime
with the user's permissions.

That conflicts with the rest of the product:

- the application works offline and contacts no server,
- opening a database never changes it,
- every data change is a command the user issued,
- a refusal is precise, not a side effect of hidden code.

## What static analysis gives you

The VBA analysis is deliberately conservative and documented as coarse:

- a call graph of qualified procedure calls,
- embedded SQL string literals,
- table and query references by name,
- unused standard and class modules,
- blocker markers such as `Declare`, `On Error`, `CreateObject`,
  `GetObject`, `SendKeys`, `WithEvents` and `RaiseEvent`.

The migration readiness report adds a line-based estimate per module. It
is an effort estimate, not a promise that a procedure can be translated.

## What to do with a VBA-heavy database

1. Open the database and read the modules in the viewer.
2. Use the static analysis to find the code that matters and the SQL it
   embeds.
3. Rebuild the workflow with DataCraft's own surfaces where they exist:
   queries, forms, reports, button actions or a headless command.
4. Keep Access for the parts only Access can run; DataCraft stays honest
   about the boundary.

No macro or VBA body ever executes, whether the file came from Access,
from a download or from a colleague.

## Next

- [Clean room and Access](clean-room-and-access.md) — where the format
  knowledge comes from.
- [One command, one action](one-command-one-action.md) — what replaces a
  hidden program.
