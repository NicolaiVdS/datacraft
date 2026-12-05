# Customize the surface

This page changes the interface: language, appearance, low-power mode,
window and pane layout, the navigation pane and its local groups. None of
it changes the database or the sidecar.

## Before you start

Interface preferences are owned by the application and stored in
`ui.json` in the platform configuration directory, not next to the
database. They apply to this user and machine; another installation
starts with its own defaults.

## Language and appearance

Choose **File > Options**.

| Setting | Choices | Effect |
| --- | --- | --- |
| **Language** | Auto, German, English | Switches the interface immediately; Auto follows the environment and the system |
| **Appearance** | System, Light, Dark | Follows the operating system or pins one palette |
| **Low-power rendering** | Auto, On, Off | On pins zero animations, no blurred shadows and a lower interaction rate — useful over RDP or on older graphics |

The language is UI-owned. It changes labels and help text, never the data,
the sidecar or a wire reply. An English string is the catalog key, so an
unknown key falls back to English instead of showing a blank control.

## Window and recent databases

- DataCraft remembers the window size, position and maximized state.
- **Home** lists up to ten recently opened databases, newest first,
  de-duplicated. A path that no longer exists is dropped with a notice
  instead of failing.
- The recent list and the window geometry are UI state; deleting `ui.json`
  resets both.

## The navigation pane

- The header switches between **All Access Objects** (the category tree)
  and **Object Details** (one flat, searchable list).
- The search field filters every category case-insensitively; a
  no-match query shows one empty state.
- A section header's menu sorts every section by **Name** or **Type**.
- `Ctrl`+click toggles one object, `Shift`+click extends a range.
- The selection's context menu creates a **New Group** from the selected
  objects; the **New Group** dialog asks for a **Group name** and creates
  it with **Create**.
- **Custom Groups** list their objects with their own menu: **Colour**
  (eight palette entries), **Delete group**, and **Remove from group** per
  object. Groups are stored per database path.

## Docked panes

The SQL, Relationships and Expression windows can float or dock:

1. Open the window.
2. Choose its **Dock** menu, then **Dock Right**, **Dock Bottom** or
   **Float**.
3. Drag the inner edge to resize a docked pane; the geometry persists per
   surface.

A docked pane reserves its edge, so the workspace never overlaps it. The
**Relationships** and **Expression** windows are tool panes; the SQL
window is the same surface with its own content.

## Keyboard

- `F1` opens or closes the shortcut list.
- Hold `Alt` to show the ribbon's key tips.
- The platform chords are documented in
  [First steps](../getting-started/first-steps.md): `Ctrl+S`/`⌘S`,
  `Ctrl+W`/`⌘W`, `Ctrl+Z`/`⌘Z`, and `Ctrl+Y`/`⌘⇧Z`.

## Tips

- Settings live in `ui.json`, not in the database.
- Language follows the explicit choice first, then `DATACRAFT_LANGUAGE`, then the system.
- Low-power mode turns animations off and is remembered.
- The recent list prunes missing paths when it loads.

## Limits

- No custom themes beyond System, Light and Dark; no accent-colour editor.
- Interface preferences never enter the database, the sidecar or the
  MCP/CLI wire.
- Navigation-pane groups are keyed by the database path. Moving the file
  starts with default pane preferences in the new location.
- Deleting `ui.json` resets every interface preference; it does not touch
  a database.
- Low-power mode trades animation for speed; it does not change data or
  commands.

## Same headless

None of this page has a data command. Language, appearance, layout and
recent files are interface state; the command vocabulary starts where the
database does.

## Next

- [Files and the sidecar](../reference/files-and-sidecar.md) — where
  `ui.json` lives.
- [One command, one action](../explanation/one-command-one-action.md) —
  why interface state is not on the bus.
