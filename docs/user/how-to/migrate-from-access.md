# Migrate from Access

This page estimates the migration effort of an Access database and moves
its supported form and report designs into a DataCraft sidecar. It uses
an Access file you own; the Bike Shop sample is already native DataCraft.

## Two questions first

1. **How much work is this database?** The migration readiness report
   lists every object with its compatibility ring, the VBA effort and the
   unsupported features. It is read-only.
2. **Which designs can move?** The `datacraft-import` tool maps the
   supported subset of Access forms and reports into the `.datacraft`
   sidecar and reports everything it skipped.

Neither step runs VBA, resolves a linked table or rewrites a native
design in place.

## Read the readiness report

1. Open the Access database.
2. Choose the **Database Tools** tab, then **Analyze > Migration
   readiness**.
3. Read the sections: **Effort summary**, **Unsupported features**,
   **VBA estimate**, **Linked tables** and **Objects**. **Refresh**
   recomputes after a change; **Close** dismisses the window.

Every object names its ring and, where it is not covered, the reason.
The VBA estimate is a non-blank/non-comment line count plus blocker
markers; it is an effort estimate, not a promise that a procedure can be
translated.

## Import form and report designs

The import tool is a separate binary, installed once:

```text
cargo install datacraft-import
datacraft-import MyDatabase.accdb
datacraft-import MyDatabase.accdb --sidecar MyDatabase.datacraft
datacraft-import MyDatabase.accdb --strict --json
```

- Without `--sidecar`, the sidecar is written beside the database with
  the matching name.
- `--strict` exits non-zero when anything was skipped, so a CI or a
  script can treat an incomplete migration as a failure.
- `--json` answers one machine-readable report instead of prose.

The tool reads Jet4/ACE through a pinned, pure-Rust adapter. The adapter
is the only place a third-party Access library is used; the engine and
the shipped backends stay independent of it.

## Check the result

1. Open the database in DataCraft. The new sidecar loads automatically.
2. The imported forms and reports appear in the navigation pane.
3. Open each one in design view and check the controls the report marked
   as skipped. A native Access design that was not migrated stays in the
   database, read-only in DataCraft.

A skipped control is not a failure of the data; it is outside the
supported mapping. The import report names it and the reason.

## Tips

- The migration tool writes sidecars, never the database.
- Only the supported control subset converts; the report names every omission.
- Geometry that Freeform or ActiveX carries is not reproduced.
- Merging into an existing sidecar is explicit; the database bytes stay identical.

## Limits

- Only the supported form and report control subset migrates. Native
  Access macros, VBA, event procedures and module code are never
  migrated or executed.
- Native queries, linked tables and Access's own reports remain read-only
  inventory; they are not rewritten.
- The adapter reads Jet4/ACE. Jet3 and other families are outside its
  scope.
- The tool writes a sidecar only; the database file is not modified.
- Migration is a one-way snapshot. Later changes in Access do not flow
  back, and DataCraft design changes are not written into Access.

## Same headless

The readiness report is the `AnalyzeApp` command:

```text
datacraft-cli exec '"AnalyzeApp"' --db MyDatabase.accdb --json
```

The import itself is the `datacraft-import` binary above; it is not a
command on the open session, because it must run before the sidecar
exists.

## Next

- [Files and the sidecar](../reference/files-and-sidecar.md) — where the
  imported sidecar lives.
- [Limitations](../reference/limitations.md) — the programmability
  boundary.
