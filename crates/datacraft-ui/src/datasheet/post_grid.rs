//! Post-grid intents (phase 127, L69 split): the selection update and the
//! field operations the header reported during the grid pass. Kept out of
//! `datasheet.rs` for the file-size gate.

use datacraft_core::selection::Selection;
use datacraft_core::snapshot::TabSnapshot;

use crate::app::App;

/// A field operation the header reported (phase 127, L69).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldOp {
    /// Rename the field at the display column.
    Rename(usize),
    /// Append a new field (the trailing "Click to Add" cell).
    Add,
}

/// The header's field operation of this frame.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct FieldIntents(Option<FieldOp>);

impl FieldIntents {
    /// Records the frame's operation (the last one wins).
    pub(super) fn record(&mut self, op: FieldOp) {
        self.0 = Some(op);
    }
}

/// Whether the datasheet may alter this table's schema (phase 127, L69).
pub(super) fn can_alter(app: &App, tab: &TabSnapshot) -> bool {
    tab.object_kind == "table"
        && app
            .snapshot()
            .database
            .as_ref()
            .is_some_and(|db| db.capabilities.alter_table)
}

/// Applies the selection intents (step 86.1, item M101).
pub(super) fn apply_selection(
    app: &mut App,
    tab: &TabSnapshot,
    row_count: usize,
    columns: &[String],
    selection_intent: Option<Selection>,
    select_column_intent: Option<(usize, bool)>,
) {
    if let Some(new_selection) = selection_intent {
        app.set_selection(tab.id, new_selection);
    }
    if let Some((column, extend)) = select_column_intent {
        let current = app.selection(tab.id, row_count, columns.len());
        let new_selection = if extend {
            current.extend_columns(column)
        } else {
            Selection::select_column(column)
        };
        app.set_selection(tab.id, new_selection);
    }
}

/// Applies the tab's frozen-column intent (step 86.1 / step 40.2).
pub(super) fn apply_freeze(
    app: &mut App,
    tab_id: datacraft_core::ids::TabId,
    count: Option<usize>,
) {
    if let Some(count) = count {
        app.set_frozen_columns(tab_id, count);
    }
}

/// Applies the header's sort intent and clears a stale sort field
/// (steps 21.4 and 91.5, item M113).
pub(super) fn apply_sort(
    app: &mut App,
    tab: &TabSnapshot,
    columns: &[String],
    intent: Option<(usize, datacraft_core::qbe::SortOrder)>,
    stale: bool,
) {
    if let Some((column, order)) = intent
        && let Some(field) = columns.get(column)
    {
        app.dispatch(datacraft_core::command::Command::SetTableSort {
            table: tab.object_name.clone(),
            field: field.clone(),
            order,
        });
    }
    if stale {
        app.dispatch(datacraft_core::command::Command::SetTableSort {
            table: tab.object_name.clone(),
            field: String::new(),
            order: datacraft_core::qbe::SortOrder::None,
        });
    }
}

/// Opens the field dialog for the reported operation (phase 127, L69).
pub(super) fn apply_fields(app: &mut App, table: &str, columns: &[String], intents: FieldIntents) {
    match intents.0 {
        Some(FieldOp::Rename(column)) => {
            if let Some(field) = columns.get(column) {
                app.open_field_rename(table, field);
            }
        }
        Some(FieldOp::Add) => app.open_field_add(table),
        None => {}
    }
}
