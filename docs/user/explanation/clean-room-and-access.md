# Clean room and Access

DataCraft is an independent reimplementation of the Access data model. It
is not affiliated with Microsoft, and it does not contain Microsoft code.
This page explains what that means for the files you open.

## The rule

The file formats are learned from two sources only:

- **public specifications** published by Microsoft, and
- **black-box observation** of files DataCraft itself creates and of
  files the maintainers are allowed to inspect.

Third-party source code is never copied into the engine. A test-time
command-line tool can cross-check a result, but it is not linked, not
shipped and not part of the product.

## Why this matters

A clean-room implementation has to prove what it claims. That is why the
compatibility matrix names the format paths and the evidence behind every
row, and why an unsupported path answers precisely instead of guessing.
"Access-compatible" is not a marketing sentence here; it is a set of
tested behaviours.

It also keeps the product small and dependable: no COM, no OLE DB, no
Windows-only runtime, no vendor library that decides when support ends.
The same engine runs on Windows, macOS and Linux.

## What "Access" does and does not mean

DataCraft reads and writes the **data** in Access files: tables, fields,
rows, indexes, relationships and the catalog. It can create Jet4/ACE
databases, alter their schema and write rows, and it can move a database
between Jet/ACE and SQLite.

It does **not** execute Access's programs. VBA and macros are extracted,
displayed and analysed statically, never run
([why](no-vba-execution.md)). Native Access forms and reports are listed
read-only; their definitions are not decoded or rewritten. DataCraft's own
forms, reports, queries and views live in a sidecar file
([why](sidecar-vs-native.md)).

## What you can expect

- Opening a database does not modify it.
- The verified set of read and write paths is published, with evidence.
- A path outside that set refuses with a reason, not a silent failure.
- A file that Access can open is not automatically in scope; the matrix
  says which ones are.

The technical record — architecture, format notes, compatibility
evidence — is linked from the
[handbook index](../index.md#where-the-truth-lives).

## Next

- [Sidecar versus native](sidecar-vs-native.md) — where designs live.
- [No VBA execution](no-vba-execution.md) — what is analysed instead.
- [Safety and privacy](safety-and-privacy.md) — what leaves the machine
  (nothing).
