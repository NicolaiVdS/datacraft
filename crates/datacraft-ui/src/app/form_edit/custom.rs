//! Combo-source and button-action drafts (phase 147 split; L30).

use datacraft_core::form::ButtonAction;
use datacraft_core::ids::TabId;

use super::ButtonActionDraft;

use super::super::App;

impl App {
    pub fn combo_source_draft(
        &self,
        tab_id: TabId,
        control: &str,
        row_source: &str,
        display_field: &str,
    ) -> (String, String) {
        self.designer
            .form_edit
            .combo_drafts
            .get(&(tab_id, control.to_owned()))
            .cloned()
            .unwrap_or_else(|| (row_source.to_owned(), display_field.to_owned()))
    }

    /// Stores the designer's combo row-source draft.
    pub fn set_combo_source_draft(
        &mut self,
        tab_id: TabId,
        control: &str,
        row_source: String,
        display_field: String,
    ) {
        self.designer
            .form_edit
            .combo_drafts
            .insert((tab_id, control.to_owned()), (row_source, display_field));
    }

    /// Drops the designer's combo row-source draft after an apply.
    pub fn clear_combo_source_draft(&mut self, tab_id: TabId, control: &str) {
        self.designer
            .form_edit
            .combo_drafts
            .remove(&(tab_id, control.to_owned()));
    }

    /// The designer's button-action draft, seeded from the stored action.
    pub(crate) fn button_action_draft(
        &self,
        tab_id: TabId,
        control: &str,
        action: Option<&ButtonAction>,
    ) -> ButtonActionDraft {
        if let Some(draft) = self
            .designer
            .form_edit
            .button_drafts
            .get(&(tab_id, control.to_owned()))
        {
            return draft.clone();
        }
        let mut draft = ButtonActionDraft::default();
        match action {
            Some(ButtonAction::OpenForm { form }) => {
                draft.kind = 1;
                draft.target = form.clone();
            }
            Some(ButtonAction::OpenReport { report }) => {
                draft.kind = 2;
                draft.target = report.clone();
            }
            Some(ButtonAction::RunQuery { query }) => {
                draft.kind = 3;
                draft.target = query.clone();
            }
            Some(ButtonAction::ApplyFilter { criteria }) => {
                draft.kind = 4;
                draft.criteria = criteria.clone();
            }
            None => {}
        }
        draft
    }

    /// Stores the designer's button-action draft.
    pub(crate) fn set_button_action_draft(
        &mut self,
        tab_id: TabId,
        control: &str,
        draft: ButtonActionDraft,
    ) {
        self.designer
            .form_edit
            .button_drafts
            .insert((tab_id, control.to_owned()), draft);
    }

    /// Drops the designer's button-action draft after an apply.
    pub fn clear_button_action_draft(&mut self, tab_id: TabId, control: &str) {
        self.designer
            .form_edit
            .button_drafts
            .remove(&(tab_id, control.to_owned()));
    }
}
