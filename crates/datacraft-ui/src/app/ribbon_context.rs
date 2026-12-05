//! The ribbon's active-datasheet context (phase 135, step 135.2; item M155).
//!
//! Context-bound ribbon actions (sort, filter, records) need to know which
//! table, column and record the user points at. The datasheet owns that
//! state; this module derives it through the same core view-order call the
//! datasheet itself uses, so a ribbon action can never address a different
//! row or column than the grid shows.

use datacraft_core::edit_buffer::RowState;
use datacraft_core::ids::TabId;
use datacraft_core::qbe::SortOrder;
use datacraft_core::schema::{FieldDef, TableDef};
use datacraft_core::snapshot::TabSnapshot;
use datacraft_core::state::TabMode;

use crate::app::App;

/// One datasheet's pointer: the table, the focused display column with its
/// field name, and the focused display row with its cache slot.
pub(crate) struct DatasheetContext {
    /// The tab the pointer belongs to.
    pub(crate) tab_id: TabId,
    /// The table name as the bus knows it.
    pub(crate) table: String,
    /// The focused column in display order (the filter dialog's index).
    pub(crate) display_col: usize,
    /// The focused column's field name (the sort/filter payload).
    pub(crate) field: String,
    /// The focused row's cache slot (the row the port addresses).
    pub(crate) slot: usize,
}

impl App {
    /// The active tab's datasheet pointer, or `None` when the active tab is
    /// not a loaded table datasheet.
    pub(crate) fn datasheet_context(&self) -> Option<DatasheetContext> {
        let snapshot = self.snapshot();
        let tab = snapshot
            .active_tab
            .and_then(|id| snapshot.tabs.iter().find(|tab| tab.id == id))?;
        if tab.object_kind != "table" || tab.mode != TabMode::Datasheet {
            return None;
        }
        let entry = snapshot
            .database
            .as_ref()?
            .tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(&tab.object_name))?;
        let table = TableDef::new(
            entry.name.clone(),
            entry
                .fields
                .iter()
                .map(|field| FieldDef::new(field.name.clone(), field.kind))
                .collect(),
        );
        let rows = self.rows_for(tab.id)?;
        let sort = tab
            .sort_field
            .as_deref()
            .map(|field| (field, tab.sort_order.unwrap_or(SortOrder::Ascending)));
        let display = datacraft_core::table_view::view_order(
            &table,
            rows,
            sort,
            &tab.filters,
            &tab.value_filters,
        )
        .unwrap_or_else(|_| (0..rows.len()).collect());
        // Display rows map onto buffer rows exactly as the datasheet maps
        // them (staged inserts extend the list; void slots never show).
        let mut slots = display.clone();
        if let Some(buffer) = self.staged_rows(tab.id) {
            slots.extend(
                (rows.len()..buffer.row_count())
                    .filter(|slot| buffer.row_state(*slot) == RowState::Inserted),
            );
        }
        let order = self.column_order(tab.id, entry.fields.len());
        let selection = self.selection(tab.id, display.len().max(1), entry.fields.len().max(1));
        let cell = selection.focus_cell();
        let display_col = cell.col.min(entry.fields.len().saturating_sub(1));
        let storage = order.get(display_col).copied().unwrap_or(display_col);
        let field = entry.fields.get(storage)?.name.clone();
        let display_row = cell.row.min(display.len().saturating_sub(1));
        let slot = slots.get(display_row).copied().unwrap_or(display_row);
        Some(DatasheetContext {
            tab_id: tab.id,
            table: entry.name.clone(),
            display_col,
            field,
            slot,
        })
    }

    /// Parks the delete confirmation for one cache slot — the ribbon's
    /// context-bound "Delete Record" (phase 135, step 135.2; item M155).
    /// The datasheet's row menu calls the same path, so both entry points
    /// stage or delete through the identical intent.
    pub(crate) fn request_row_delete(&mut self, tab: &TabSnapshot, slot: usize) {
        let (message, intent) = if self.batch_writes() {
            (
                "This stages the record for deletion — it is removed when the batch applies. Delete it?",
                crate::app::dialog_flow::DialogIntent::StageRowDelete {
                    tab_id: tab.id,
                    slot,
                },
            )
        } else {
            (
                "This permanently deletes the selected record from the database. Delete it?",
                crate::app::dialog_flow::DialogIntent::DeleteRow {
                    table: tab.object_name.clone(),
                    row: slot,
                },
            )
        };
        self.request_dialog(
            crate::dialogs::DialogRequest::Confirm {
                title: "Delete Record".to_owned(),
                message: message.to_owned(),
            },
            intent,
        );
    }
}
