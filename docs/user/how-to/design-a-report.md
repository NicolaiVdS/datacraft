# Design a report

This page lays out a printable report, previews it and exports it as PDF.
It uses the **Bikes** table of the Bike Shop sample; a report is a
DataCraft design and lives in the sidecar.

## Before you start

A report shares the form designer's palette and canvas, but its page is
print-oriented: an A4 sheet with margin guides. **View** switches between
the design surface and the paginated print preview.

## Create the report

1. Choose the **Create** tab, then **Report Design**.
2. DataCraft creates a report named `Report1` (or the next free name) and
   opens its design view.
3. In **Record Source**, choose `Bikes`.
4. Under **Add Existing Fields**, click or drag the fields you want:
   `Model`, `FrameSize`, `Price`, `InStock`.

Place a **Label** from the **Toolbox** for the title, and use the
property sheet to set **Name**, **Visible**, **Enabled**, **Bold** and
**Alignment**. The **Order** buttons decide what paints on top and the
tab order; drags and resize handles snap to the grid.

![The report designer: the A4 page model, the placed controls, the record source and the toolbox](../images/report-design.png)

## Group the rows

1. In the **Grouping** picker, choose a field of the record source, for
   example `FrameSize`, or **no grouping**.
2. The preview re-renders into group header, detail and group footer
   bands. Each group starts a new header and ends with its footer.

A text box's content can be an expression instead of a plain field, for
example `=Sum(Price)` in a group footer. The preview computes it from the
group's rows. The content panel's **Expression…** button opens the same
builder for the selected source control, seeded with its current content;
**Apply** writes the expression back into the control.

## Preview and export

1. Choose **View** to open the print preview.
2. Move through the pages with the arrows; the caption names
   **Page N of M** and the current band (`detail`, `group header`,
   `group footer`).
3. The **Zoom** menu offers preset sizes; the choice is remembered for
   the next preview.
4. Choose **Export PDF…**, then pick a new target file.

![The print preview: the report's page with the detail band and the page controls](../images/report-preview.png)

The PDF carries exactly the preview's pages, with the report's own page
geometry and selectable text. Re-exporting the same report produces
byte-identical bytes. An existing target is refused, and a build without
the PDF writer says so instead of offering a dead button.

## Save the design

Choose **File > Save**, then **Save Design** under **Design Sidecar**.
The report appears under **Reports** in the navigation pane.

## Tips

- One record source and one grouping field per report.
- A text box accepts an expression such as `=Sum(Price)` in a group footer.
- The preview remembers its zoom per surface.
- Re-exporting the same report is byte-identical; an existing target is never overwritten.

## Limits

- No VBA, macros, images, charts or scripted PDFs.
- The preview is on screen and in PDF; there is no printer dialog.
- A PDF beyond the preview's page model is not produced: no PDF/A or
  PDF/UA conformance is claimed.
- Subforms and interactive controls belong to forms, not reports.
- Native Access reports are listed read-only and are not decoded or
  edited.
- A report reads one record source and groups by one field.
- An existing PDF target is never overwritten.

## Same headless

`CreateReport`, `SetReportSource`, `AddReportField`, `AddReportControl`,
`SetReportControlRect`, `SetReportControlContent`, `SetReportGrouping`
and `ExportReportPdf` are the commands; `SaveDesignDocument` writes the
sidecar.

```text
datacraft-cli exec '{"ExportReportPdf":{"report":"Report1","path":"report.pdf"}}' --db bike_shop.mdb
```

## Next

- [Design a form](design-a-form.md) — the interactive sibling.
- [Limitations](../reference/limitations.md) — the export boundaries.
