# One command, one action

Every data-affecting action in DataCraft is exactly one command on one
command bus. A ribbon click, a CLI call and an agent request produce the
same state transition. This page explains the rule and why it holds.

## The rule

- The desktop window is a **client** of the core, not a privileged layer.
- The CLI's `exec` and the MCP endpoint's `dispatch` send the same
  command objects.
- The core validates, applies and answers with events and a snapshot; the
  window paints that answer.
- A refusal is the same refusal in all three clients. The GUI does not
  hide a rule that the CLI enforces.

Some things are not data commands: window size, theme, language, docked
pane geometry and the recent-file list belong to the interface and live
in `ui.json`. They never enter the database and are not part of the wire
vocabulary.

## Why this is worth the discipline

- **Automation is not a second product.** A how-to can end with a "Same
  headless:" line because the button and the command are the same action.
- **Tests can pin behaviour once.** A headless test exercises the real
  bus; the window adds paint, not rules.
- **No drift between surfaces.** A feature that works in the ribbon but
  not over the wire is a bug by definition.
- **Honest errors.** If a capability is missing, the same precise reason
  reaches the tooltip, the CLI's stderr and the agent's failed event.

## What it feels like in use

- The status bar's disabled commands name the reason; the headless call
  answers the same reason as text.
- A datasheet edit, a schema change and an export are commands too, so an
  agent can replay a workflow that a user performed by hand.
- A preview/apply pair (a pending batch) exists because the action needs
  two steps: preview the difference, then apply the token. Both steps are
  still commands.

## The limit of the rule

The rule covers **state that matters**: data, schema, designs, files and
their refusals. It does not promise that every pixel is reproducible from
a command. Selection, scroll position, an open dialog and a hover tooltip
are presentation state; they may differ between clients and are not
written anywhere.

That distinction is deliberate: the data path stays identical, the
interface stays free to be an interface.

## Next

- [Sidecar versus native](sidecar-vs-native.md) — where designs live.
- [Safety and privacy](safety-and-privacy.md) — what the offline rule
  means.
