# Dialogs and windows

This page lists the windows DataCraft opens, what each one asks for and
how to leave it without changing anything. It is a reference page.

Status: checked against the build of 2026-12-04.

## Rule of the window

A window shows a draft; nothing is written until its action runs. Closing
the window, pressing `Esc` or choosing **Cancel** keeps the draft out of
the data. A refused action keeps the window open with the precise reason.

## File and start

| Window | Purpose | Fields and actions | Cancel path |
| --- | --- | --- | --- |
| **Open file** (native) | Pick a database or import source | File name, folder, the filtered extensions; **Open** | Cancel closes the picker |
| **Open folder** (native) | Pick a CSV directory | Folder; **Open** | Cancel |
| **Save file** (native) | Pick an export, copy or converted target | File name, folder; **Save** | Cancel |
| **Overwrite File** | Confirm replacing an existing target | The file name and the question; confirm or cancel | Cancel leaves the target untouched |
| **Database password** | Open a protected database | The **password** field; **Open** | **Cancel** leaves nothing open; a wrong password answers and the prompt returns |

## Data and view

| Window | Purpose | Fields and actions | Cancel path |
| --- | --- | --- | --- |
| **Pending Changes** | Preview the staged row batch | The **Insert**/**Update**/**Delete** diff; **Apply Changes**, **Discard** | **Discard** or the close box keeps the staged edits and unlocks the grid; `Esc` in the grid discards the active record |
| **Filter — {field}** | Filter one column | **Filter criteria**, **Apply Filter**, **Clear Filter** | Close keeps the live filter; nothing is applied until the button |
| **Filter by Value: {column}** | Pick one rendered value | The value list, `(Blanks)`, **Clear filter** | **Close** |
| **Filter Builder — {table}** | Build a per-tab filter | **Builder**/**Text**, conditions, **Apply**, **Clear Filter**, **Cancel** | **Cancel** drops the draft; a refused draft keeps the window open |
| **Find and Replace** | Search the visible rows and stage replacements | **Find**, **Replace with**, **Match case**, **Whole field**, **Column**, **Replace All** | **Close**; a staged replacement still needs `Ctrl+S` on an atomic source |
| **Value viewer** | Read one long, JSON or binary cell | The value, a hex or multiline view; editable long text writes through the normal path | `Esc`, a click outside, or the close box |
| **Rename {name}** | Rename a table, query, form or report | **New name**, **Rename** | **Cancel**; a refused name keeps the dialog with the reason |

## Design and tools

| Window | Purpose | Fields and actions | Cancel path |
| --- | --- | --- | --- |
| **Import File** | Preview and import a CSV or workbook | **Source file**, **Browse…**, **Load Preview**, the preview, **Target table**, **Import** | The close box; the source file is never modified |
| **SQL** | Run one read-only statement | The statement editor, run, the plan toggle on SQLite, the result grid | Close; nothing is written |
| **Expression** | Evaluate or embed one expression | The expression, an optional row context, run, the result or failure; opened from a report control's **Expression…** or a criterion cell's context menu it seeds the current value and **Apply** writes it back | Close; the result is not stored, and a closed embedded builder drops its target |
| **Relationships** | List and edit relationships | The relationship rows, **New Relationship**, four pickers, **Cascade delete**/**update**, **Create Relationship**, **Delete**, **Dock**; the canvas names fields with PK/FK markers, crow's-foot cardinality, zoom, draggable boxes and an edge delete | **Close**; each create/delete is its own command |
| **Migration readiness** | Read the migration estimate | **Effort summary**, **Unsupported features**, **VBA estimate**, **Linked tables**, **Objects**, **Refresh** | **Close**; the report is read-only |
| **Salvage database** | Rescue a damaged Jet/ACE file | Source picker, rescued-copy picker, the damage report, report-only mode | **Close**; the source is never modified |
| **Keyboard Shortcuts** | The shortcut list | The action/chord table | **F1** toggles it; **Close** |
| **New Group** | Create a navigation-pane group from a selection | **Group name**, **Create** | **Cancel** |

## Panes and docks

The **SQL**, **Expression** and **Relationships** windows can dock or
float. Their **Dock** menu offers **Dock Right**, **Dock Bottom** and
**Float**; a docked pane keeps its edge and size in `ui.json`.

## Limits

- A window's geometry, dock mode and last page are interface state; they
  are not saved in the database or the sidecar.
- A dialog that asks for a path never overwrites a target: the refusal
  is shown and the window stays open.
- A refused action does not close silently; the reason is in the window
  or the status bar.
- Native Access dialogs are not recreated; only the DataCraft windows
  above exist.

## Next

- [Errors](errors.md) — the refusal text behind a window.
- [Customize the surface](../how-to/customize.md) — docks and recent
  files.
