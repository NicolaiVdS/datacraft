# Form and report

This tutorial builds a form that edits a bike and a report that prints the
bikes as PDF. It uses the **Bikes** table of the Bike Shop sample.

**You will get:** a form with three bound controls, one edited record, a
grouped report and a PDF with selectable text.

## Before you start

Open **Samples > Bike Shop**. Both designs live in the sidecar, so they
are saved with **Save Design**, not by writing the database.

## Build the form

1. Choose the **Create** tab, then **Form Design**.
2. DataCraft creates `Form1` and opens the canvas.
3. In **Record Source**, choose `Bikes`.
4. Under **Add Existing Fields**, click `Model`, `Price` and `InStock`.
   Three bound controls appear; drag them into a column if you like.
5. Add a **Label** from the **Toolbox**, select it, and set its text to
   `Bike` in the content panel.
6. Choose **View** to open the runtime.

## Use the form

1. The record row says **Record 1 of 6**. Use **Next >** and **< Prev**.
2. Change the `Model` text, then click another control or press `Enter`.
   Leaving the record writes one row update.
3. Press `Esc` once to revert the field, twice to revert the record if you
   make a mistake.
4. Choose **View** to return to the design and **File > Save > Save
   Design** to keep the form.

## Build the report

1. Choose **Create > Report Design**.
2. DataCraft creates `Report1` and opens the page canvas.
3. In **Record Source**, choose `Bikes`.
4. Add `Model`, `Price` and `InStock` from **Add Existing Fields**, and a
   **Label** for the title `Bikes by frame size`.
5. In **Grouping**, choose `FrameSize`. The preview gains a group header
   and footer around the detail rows.

## Preview and export

1. Choose **View** to open the print preview.
2. Step through the pages: the caption says **Page N of M** and names the
   band (`group header`, `detail`, `group footer`).
3. Choose **Export PDF…** and save, for example, `bikes.pdf`.
4. Open the PDF in a viewer: the text is selectable and the page count
   matches the preview.

## Check the result

- The form opens on a record and **Next >** walks to the last one.
- The edited model name is still there after leaving the record and
  reopening the form.
- The report groups by frame size and the preview shows the bands.
- The PDF opens with the preview's page sequence and selectable text.

## Limits

- The form's buttons run one of four data actions; no VBA or macros.
- A subform is a placeholder in this release.
- The report groups by one field; images and charts are out of scope.
- There is no printer dialog: the preview and the PDF are the output.
- An existing PDF target is refused.

## Same headless

`CreateForm`, `SetFormSource`, `AddFormField` and `SaveDesignDocument`
build the form; `UpdateRow` writes the edited record. `CreateReport`,
`SetReportSource`, `AddReportField`, `SetReportGrouping` and
`ExportReportPdf` build and export the report.

## Next

- [Import and export](import-and-export.md) — move the data out and back.
- [Design a form](../how-to/design-a-form.md) — every control and
  property.
