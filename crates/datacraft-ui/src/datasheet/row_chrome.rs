//! One datasheet row's chrome: the pending-change marker and the record
//! selector (phase 138, step 138.2; item M159; split from `grid.rs` to keep
//! the file below the size gate).

use eframe::egui;

use datacraft_core::availability::DisabledReason;

use super::grid_model::PendingRow;
use super::selector::{self, SelectorPaint};
use crate::theme::Tokens;

/// The paint inputs of one row slot.
pub(super) struct RowChrome<'a> {
    pub row_rect: egui::Rect,
    pub row_idx: usize,
    pub is_cursor: bool,
    pub pending_row: Option<&'a PendingRow>,
    pub delete_reason: Option<&'a DisabledReason>,
    pub locked: bool,
    pub tokens: &'a Tokens,
    pub font: &'a egui::FontId,
    pub scroll_x: f32,
    pub row_h: f32,
}

/// Paints the pending marker and the pinned record selector of one row.
pub(super) fn paint_row_chrome(
    ui: &mut egui::Ui,
    chrome: RowChrome<'_>,
    clicked_row: &mut Option<usize>,
    delete_row: &mut Option<usize>,
) {
    let RowChrome {
        row_rect,
        row_idx,
        is_cursor,
        pending_row,
        delete_reason,
        locked,
        tokens,
        font,
        scroll_x,
        row_h,
    } = chrome;
    // Pending-change markers (85.2, H61): staged updates and inserts carry
    // the amber bar, staged deletes wash the record.
    if let Some(pending_row) = pending_row {
        match pending_row.state {
            datacraft_core::edit_buffer::RowState::Deleted => {
                ui.painter()
                    .rect_filled(row_rect, 0.0, tokens.danger.gamma_multiply(0.12));
            }
            datacraft_core::edit_buffer::RowState::Updated
            | datacraft_core::edit_buffer::RowState::Inserted => {
                let marker = egui::Rect::from_min_size(
                    row_rect.left_top(),
                    egui::vec2(3.0, row_rect.height()),
                );
                ui.painter().rect_filled(marker, 0.0, tokens.pending);
            }
            _ => {}
        }
    }
    // The selector stays pinned at the viewport's left edge.
    selector::record_selector(
        ui,
        SelectorPaint {
            rect: selector::selector_rect(row_rect.left_top(), scroll_x, row_h),
            row: row_idx,
            is_cursor,
            delete_reason,
            locked,
            tokens,
            font,
        },
        clicked_row,
        delete_row,
    );
}
