//! The datasheet's rendered row body (phase 101, steps 101.4/101.5; item
//! M132) — split from `datasheet.rs` for the file-size gate.
//!
//! Every cell is a string in display-column order: the column permutation
//! applies here once, and a `Null` cell carries the localized marker so an
//! empty value is distinguishable from an empty string.
//!
//! Since phase 141 (step 141.1; item M155) the whole body — view order,
//! staged images, display rows and slots — is built by
//! [`tab_body`], one app-owned call the datasheet paint and the ribbon's
//! clipboard actions share, so a ribbon Copy can never diverge from Ctrl+C.

use datacraft_core::edit_buffer::{EditBuffer, RowState};
use datacraft_core::qbe::SortOrder;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, TableDef};
use datacraft_core::snapshot::TabSnapshot;

use crate::app::App;
use crate::i18n::t;
use crate::labels::value_label_for;

/// One table tab's rendered view: columns in display order, the display
/// row → buffer slot map, the cell strings and the sort-staleness flag.
pub(crate) struct DisplayBody<'a> {
    pub(crate) order: Vec<usize>,
    pub(crate) slots: Vec<usize>,
    pub(crate) body: Vec<Vec<String>>,
    pub(crate) sort_stale: bool,
    pub(crate) staged: Option<&'a EditBuffer>,
}

/// One row's cells in display order. The column kinds (storage order)
/// feed the rendering: a decimal keeps its declared scale (M135).
fn cells(order: &[usize], values: &[FieldValue], kinds: &[FieldKind]) -> Vec<String> {
    order
        .iter()
        .map(|&storage| match values.get(storage) {
            Some(FieldValue::Null) | None => t("(NULL)").to_owned(),
            Some(value) => value_label_for(value, kinds.get(storage)),
        })
        .collect()
}

/// Builds the rendered body of one table tab from app state (`None` while
/// the row cache is still loading). `columns`/`kinds` are the storage-order
/// schema the calls in the paint already extracted.
pub(crate) fn tab_body<'a>(
    app: &'a App,
    tab: &TabSnapshot,
    columns: &[String],
    kinds: &[FieldKind],
) -> Option<DisplayBody<'a>> {
    let rows = app.rows_for(tab.id)?;
    let table = TableDef::new(
        tab.object_name.clone(),
        columns
            .iter()
            .zip(kinds)
            .map(|(name, kind)| FieldDef::new(name.clone(), *kind))
            .collect(),
    );
    let sort = tab
        .sort_field
        .as_deref()
        .map(|field| (field, tab.sort_order.unwrap_or(SortOrder::Ascending)));
    let (display_order, sort_stale) =
        match app
            .core
            .datasheet_order(&table, rows, sort, &tab.filters, &tab.value_filters)
        {
            Ok(order) => (Some(order), false),
            Err(_) => (None, true),
        };
    let display = display_order.unwrap_or_else(|| (0..rows.len()).collect());
    let staged = app.staged_rows(tab.id);
    let mut slots: Vec<usize> = display.clone();
    if let Some(buffer) = staged {
        slots.extend(
            (rows.len()..buffer.row_count())
                .filter(|slot| buffer.row_state(*slot) == RowState::Inserted),
        );
    }
    let order = app.column_order(tab.id, columns.len());
    let body = build_body(&order, rows, &display, &slots, staged, kinds);
    Some(DisplayBody {
        order,
        slots,
        body,
        sort_stale,
        staged,
    })
}

/// The rendered body: staged rows render their pending image, inserts
/// append after them, and a windowed tab simply passes its rows.
fn build_body(
    order: &[usize],
    rows: &[Vec<FieldValue>],
    display: &[usize],
    slots: &[usize],
    staged: Option<&EditBuffer>,
    kinds: &[FieldKind],
) -> Vec<Vec<String>> {
    match staged {
        Some(buffer) => slots
            .iter()
            .map(|&slot| {
                let values = buffer
                    .row_image(slot)
                    .unwrap_or_else(|| rows.get(slot).map(Vec::as_slice).unwrap_or(&[]));
                cells(order, values, kinds)
            })
            .collect(),
        None => display
            .iter()
            .map(|&cache_row| cells(order, &rows[cache_row], kinds))
            .collect(),
    }
}
