//! Ribbon clipboard actions over the shared display body (phase 141,
//! step 141.2; item M155).
//!
//! Copy and paste in the Home tab must produce exactly what Ctrl+C/Ctrl+V
//! do. Both actions therefore rebuild the displayed body through
//! [`crate::datasheet::body::tab_body`] — the same call the datasheet paint
//! uses — instead of formatting cells on their own.

use datacraft_core::ids::TabId;
use datacraft_core::schema::FieldKind;

use crate::app::App;
use crate::datasheet::body;
use crate::i18n::t;

/// The parts a clipboard action needs from the shared view.
struct ClipboardView {
    body: Vec<Vec<String>>,
    slots: Vec<usize>,
    columns: usize,
}

impl App {
    /// Copies the active datasheet selection as TSV through the clipboard
    /// port (the ribbon's Copy action; Ctrl+C calls the same body build).
    pub fn copy_display_body(&mut self, tab_id: TabId, table: &str) -> Result<(), String> {
        let view = self.clipboard_view(tab_id, table)?;
        let selection = self.selection(tab_id, view.body.len(), view.columns);
        match datacraft_core::clipboard::copy_tsv(
            &view.body,
            &selection,
            view.body.len(),
            view.columns,
        ) {
            Ok(text) => {
                self.set_clipboard_text(text);
                Ok(())
            }
            Err(reason) => Err(reason.to_string()),
        }
    }

    /// Pastes the clipboard matrix into the active datasheet through the
    /// ordinary edit path (the ribbon's Paste action).
    pub fn paste_display_body(&mut self, tab_id: TabId, table: &str) -> Result<(), String> {
        let view = self.clipboard_view(tab_id, table)?;
        self.paste_clipboard(tab_id, table, &view.slots);
        Ok(())
    }

    /// Rebuilds the shared view for one table tab, with the ribbon's
    /// precise refusals (a windowed tab has no full display body; an
    /// unloaded cache has none yet).
    fn clipboard_view(&self, tab_id: TabId, table: &str) -> Result<ClipboardView, String> {
        if self.row_window(tab_id).is_some() {
            return Err(t("Load all rows before using the clipboard on this table.").to_owned());
        }
        let tab = self
            .snapshot()
            .tabs
            .iter()
            .find(|tab| tab.id == tab_id)
            .cloned()
            .ok_or_else(|| t("Open a table in Datasheet view first.").to_owned())?;
        let (columns, kinds) = self
            .snapshot()
            .database
            .as_ref()
            .and_then(|db| {
                db.tables
                    .iter()
                    .find(|entry| entry.name.eq_ignore_ascii_case(table))
            })
            .map(|entry| {
                (
                    entry
                        .fields
                        .iter()
                        .map(|field| field.name.clone())
                        .collect::<Vec<_>>(),
                    entry
                        .fields
                        .iter()
                        .map(|field| field.kind)
                        .collect::<Vec<FieldKind>>(),
                )
            })
            .ok_or_else(|| t("Table no longer exists").to_owned())?;
        let view = body::tab_body(self, &tab, &columns, &kinds)
            .ok_or_else(|| t("The datasheet is not loaded yet.").to_owned())?;
        Ok(ClipboardView {
            body: view.body,
            slots: view.slots,
            columns: view.order.len(),
        })
    }
}
