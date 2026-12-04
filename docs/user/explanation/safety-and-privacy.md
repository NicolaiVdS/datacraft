# Safety and privacy

DataCraft works on local files and stays on the machine. This page lists
what that means in practice: what is read, what is written, and what never
leaves.

## No network

- DataCraft opens local files and `file://` URIs only. It does not contact
  a server, resolve a linked table or look up a path online.
- There is no telemetry, no usage reporting, no crash upload and no
  automatic update check.
- Linked-table records are an inventory. Their connect strings are shown
  with credentials redacted, and their targets are never dialled.
- Server sources are planned; until a driver ships, a server address
  answers a precise refusal.

## Passwords

- A database password is asked for when the file is opened. It is used for
  that session and not stored.
- The database file keeps its own encryption; DataCraft does not weaken it.
- A password-protected file refuses compact, salvage and password changes
  it cannot perform safely, rather than replaying the secret into a
  rewrite.
- The same rule applies to a headless session: the password is an argument
  for one command, not a file on disk.

## What is written and when

- **Opening never writes.** The catalog, a bounded row window and the
  sidecar are read; the file stays byte-identical.
- A data change is a command you issued, applied immediately or as one
  pending batch.
- A design change is written to the sidecar only when you save it.
- Compact and salvage write whole files; compact swaps in place, salvage
  writes a new verified copy and leaves the source untouched.
- Exports go exactly to the path you choose; an existing file is never
  overwritten.

## No hidden execution

- VBA and macros are extracted and analysed, never run
  ([why](no-vba-execution.md)).
- No formula or expression reaches a system call; the expression engine is
  DataCraft's own.
- A form button dispatches a data command, not arbitrary code.

## What stays on disk

- The database and its `*.ldb`/`*.laccdb` lock file (the lock is Access's).
- The `<database>.datacraft` design sidecar.
- The application's `ui.json` preferences in the platform configuration
  directory.
- Export files and converted copies you asked for.

Nothing else is created next to the database:
[Files and the sidecar](../reference/files-and-sidecar.md) lists the exact
names and when they appear.

## What you should still do

- Keep backups. Compact and salvage are maintenance, not a backup.
- Treat the sidecar like a project file: it can carry field names,
  captions, validation rules and form layouts.
- Verify downloads against the published checksums; the artifacts are
  unsigned, so the checksum and the source are the trust anchor.
- Run the application with the permissions it needs and no more. It does
  not ask for network access because it does not use it.

## Next

- [Clean room and Access](clean-room-and-access.md) — the independence
  claim.
- [Limitations](../reference/limitations.md) — the boundaries, including
  encrypted files and read-only sources.
