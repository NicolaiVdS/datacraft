# Design a form

This page builds a form that edits records, using the **Bikes** table of
the Bike Shop sample. A form is a DataCraft design and lives in the
sidecar.

## Before you start

Open Bike Shop. A form has two modes: **Design** is the canvas, **View**
is the runtime record editor. `View` on the contextual tab switches
between them.

The canvas is 640 × 400 points, snaps to a visible grid, and scrolls in
both axes when the window is narrower than the canvas.

## Create the form

1. Choose the **Create** tab, then **Form Design**.
2. DataCraft creates a form named `Form1` (or the next free name) and
   opens its design view.
3. In the palette's **Record Source** list, choose `Bikes`. Fields are
   available only after a source is set.

## Place controls

- **A bound field.** Under **Add Existing Fields**, click a field to place
  a bound control at the next free slot, or drag it onto the canvas to
  place it where you drop it. `Model` becomes a text box, `InStock` a
  check box, `Price` a text box.
- **A toolbox control.** Under **Toolbox**, choose **Label**,
  **Text Box**, **Check Box**, **Combo Box**, **Button** or **Subform**.
  A subform control marks the place for an embedded form; this release
  shows a placeholder instead of loading the child.
- **Move or resize.** Drag a control to move it; drag one of its eight
  handles to resize it. Every gesture snaps to the grid and dispatches
  one edit.
- **Select and edit.** Click a control, then use the property sheet:
  **Name**, **Visible**, **Enabled**, **Bold**, **Alignment**. **Order**
  carries **Send to Back**, **Bring to Front**, **Move Up** and
  **Move Down**; display order and tab order are separate.
- **Content.** The content panel sets a label's text, a text box's
  binding or a subform's form name. A combo box has a **Row source** and
  a **Display field**. A button has an **Action**:
  **Open form**, **Open report**, **Run query** or **Apply filter**, with
  a **Target** or **Criteria** and one **Apply**.

![The form designer: the canvas with its controls, the record source and the toolbox](../images/form-design.png)

## Use the form

1. Choose **View** to switch to the runtime.
2. Walk records with **First**, **< Prev**, **Next >**, **Last** and
   **New record**. The row says **Record N of M**.
3. Type into a bound text box. `Enter` or leaving the field stages the
   value; leaving the record writes it with exactly one row update.
   `Esc` reverts the field first, the record on the second press.
4. A check box toggles; a combo lists its row source's rows and accepts
   free text.
5. A button runs its assigned action. An empty action stays enabled and
   reports that nothing is configured.
6. A form-scoped filter names itself above the controls; **Clear filter**
   removes it. The datasheet's own filters stay untouched.

![The form in view: the bound fields of the current record and the record navigation](../images/form-runtime.png)

## Save the design

Choose **File > Save**, then **Save Design** under **Design Sidecar**.
The form appears under **Forms** in the navigation pane and reopens with
the database.

## Tips

- Drag a field onto the canvas to place it where you drop it; clicking places it at the next free slot.
- `View` switches between design and runtime without losing the design.
- The property sheet's tab order is separate from the display order.
- A subform control shows a placeholder in this release.

## Limits

- No VBA and no macros. A button runs one of the four data actions above,
  nothing else.
- A form reads one record source. A subform is a placeholder in this
  release.
- The runtime writes through the normal driver gate: a read-only source
  keeps the controls inert and names the reason.
- Native Access forms are listed read-only and are not decoded or edited.
- A required field refuses a blank value at commit time; the runtime
  shows the field and the reason.
- Design data lives in the sidecar. It is not written into the Jet/ACE
  file and does not travel with **Save a Copy**.

## Same headless

The designer dispatches one command per edit: `CreateForm`,
`SetFormSource`, `AddFormField`, `AddFormControl`,
`SetFormControlRect`, `SetFormControlContent`, `SetFormControlData` and
`Design` (name, visibility, enabled, weight, alignment, order).
`SetFormFilter` narrows the runtime, and `SaveDesignDocument` writes the
sidecar.

## Next

- [Design a report](design-a-report.md) — the printed surface.
- [Files and the sidecar](../reference/files-and-sidecar.md) — what
  **Save Design** writes.
