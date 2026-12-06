//! Field rename / add dialog (phase 127, item L69).
//!
//! The datasheet header's double click (or its context item) opens a rename
//! draft seeded with the column name; the trailing "Click to Add" cell opens
//! an add draft with the design view's type choices. Submit dispatches
//! exactly one `RenameField`/`AddField`; a refusal keeps the dialog open with
//! the precise reason, like the object rename dialog.

use eframe::egui;

use datacraft_core::command::Command;
use datacraft_core::event::Event;
use datacraft_core::schema::{FieldDef, FieldKind};

use crate::app::App;
use crate::i18n::t;
use crate::theme::tokens;

/// Which field operation the dialog carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldDialogKind {
    /// Rename an existing field of `table`.
    Rename {
        /// Target table.
        table: String,
        /// Current field name.
        field: String,
    },
    /// Append a new field to `table`.
    Add {
        /// Target table.
        table: String,
    },
}

/// The open dialog's draft.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldDraft {
    /// Rename or add.
    pub kind: FieldDialogKind,
    /// The edited name.
    pub name: String,
    /// The chosen kind (add only).
    pub field_kind: FieldKind,
    /// The last refusal, rendered verbatim while the dialog stays open.
    pub error: Option<String>,
    /// Whether the text field still needs the initial focus.
    pub focus_pending: bool,
}

impl FieldDraft {
    /// The target table.
    pub fn table(&self) -> &str {
        match &self.kind {
            FieldDialogKind::Rename { table, .. } | FieldDialogKind::Add { table } => table,
        }
    }

    /// The current field name (rename only).
    pub fn field(&self) -> Option<&str> {
        match &self.kind {
            FieldDialogKind::Rename { field, .. } => Some(field),
            FieldDialogKind::Add { .. } => None,
        }
    }
}

impl App {
    /// Opens the rename dialog on one field, seeded with its name.
    pub fn open_field_rename(&mut self, table: &str, field: &str) {
        self.dialogs.field_draft = Some(FieldDraft {
            kind: FieldDialogKind::Rename {
                table: table.to_owned(),
                field: field.to_owned(),
            },
            name: field.to_owned(),
            field_kind: FieldKind::Text { max_len: 50 },
            error: None,
            focus_pending: true,
        });
    }

    /// Opens the add-field dialog with an empty name and Short Text.
    pub fn open_field_add(&mut self, table: &str) {
        self.dialogs.field_draft = Some(FieldDraft {
            kind: FieldDialogKind::Add {
                table: table.to_owned(),
            },
            name: String::new(),
            field_kind: FieldKind::Text { max_len: 50 },
            error: None,
            focus_pending: true,
        });
    }

    /// The open dialog draft.
    pub fn field_draft(&self) -> Option<&FieldDraft> {
        self.dialogs.field_draft.as_ref()
    }

    /// Replaces the draft name.
    pub fn set_field_draft_name(&mut self, name: &str) {
        if let Some(draft) = &mut self.dialogs.field_draft {
            draft.name = name.to_owned();
        }
    }

    /// Replaces the chosen field kind (add only).
    pub fn set_field_draft_kind(&mut self, kind: FieldKind) {
        if let Some(draft) = &mut self.dialogs.field_draft {
            draft.field_kind = kind;
        }
    }

    /// Consumes the initial-focus request (one frame only).
    pub fn take_field_focus(&mut self) -> bool {
        match &mut self.dialogs.field_draft {
            Some(draft) => std::mem::take(&mut draft.focus_pending),
            None => false,
        }
    }

    /// Closes the dialog without a change.
    pub fn close_field_dialog(&mut self) {
        self.dialogs.field_draft = None;
    }

    /// Dispatches the draft; a refusal keeps the dialog and buffer alive.
    pub fn submit_field_draft(&mut self) {
        let Some(draft) = self.dialogs.field_draft.clone() else {
            return;
        };
        let command = match &draft.kind {
            FieldDialogKind::Rename { table, field } => Command::RenameField {
                table: table.clone(),
                field: field.clone(),
                new_name: draft.name.clone(),
            },
            FieldDialogKind::Add { table } => Command::AddField {
                table: table.clone(),
                field: FieldDef::new(draft.name.clone(), draft.field_kind),
            },
        };
        let events = self.dispatch(command);
        let failure = events.iter().find_map(|event| match event {
            Event::Failed { code, reason } => Some((*code, reason.clone())),
            _ => None,
        });
        match failure {
            Some((code, reason)) => {
                if let Some(current) = &mut self.dialogs.field_draft {
                    current.error = Some(crate::failure_text::failure_text(code, &reason));
                }
            }
            None => self.dialogs.field_draft = None,
        }
    }
}

/// The field dialog (rendered by the shell next to the other dialogs).
pub fn field_dialog(app: &mut App, ui: &mut egui::Ui) {
    let Some(draft) = app.field_draft().cloned() else {
        return;
    };
    let rename = matches!(draft.kind, FieldDialogKind::Rename { .. });
    let mut name = draft.name.clone();
    let mut open = true;
    let mut submit = false;
    let mut cancel = false;
    let title = if rename {
        t("Rename field")
    } else {
        t("Add field")
    };
    egui::Window::new(title)
        .id(egui::Id::unique("datacraft.field".to_owned()))
        .open(&mut open)
        .resizable(false)
        .default_width(380.0)
        .default_pos(crate::tool_window::centered_pos(
            ui.ctx(),
            egui::vec2(380.0, 210.0),
        ))
        .show(ui, |ui| {
            ui.label(format!("{}: {}", t("Table"), draft.table()));
            if let Some(field) = draft.field() {
                ui.label(field);
            }
            let label = ui.label(t("Field name"));
            let field = ui.text_edit_singleline(&mut name).labelled_by(label.id);
            if app.take_field_focus() {
                field.request_focus();
            }
            if field.changed() {
                app.set_field_draft_name(&name);
            }
            if !rename {
                let selected = kind_label(&draft.field_kind);
                egui::ComboBox::from_label(t("Data Type"))
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (label, kind) in crate::design::kind_choices() {
                            if ui
                                .selectable_label(draft.field_kind == kind, label)
                                .clicked()
                            {
                                app.set_field_draft_kind(kind);
                            }
                        }
                    });
            }
            if let Some(error) = &draft.error {
                ui.colored_label(tokens(ui.visuals()).danger, error);
            }
            ui.horizontal(|ui| {
                let action = if rename { t("Rename") } else { t("Add") };
                if ui.button(action).clicked() {
                    submit = true;
                }
                if ui.button(t("Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
    if submit {
        app.submit_field_draft();
    } else if cancel || !open {
        app.close_field_dialog();
    }
}

/// The display label of a kind the add dialog offers; unknown kinds fall
/// back to the first choice.
fn kind_label(kind: &FieldKind) -> &'static str {
    for (label, choice) in crate::design::kind_choices() {
        if &choice == kind {
            return label;
        }
    }
    t("Short Text")
}
