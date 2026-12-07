//! Table design view (step 6.3, item H24; editing in step 24.3, item M9).
//!
//! Renders the design grid (Field Name / Data Type / Caption), the selected
//! field's property sheet and the design-time edit controls: add a field,
//! rename/drop the selected field and toggle its required property. Every
//! edit is exactly one command through the bus.

use eframe::egui;

use datacraft_core::command::Command;
use datacraft_core::schema::{FieldDef, FieldKind, FieldProperties, IndexMode, NumericKind};
use datacraft_core::snapshot::{FieldSnapshot, TabSnapshot};

use crate::app::App;
use crate::i18n::{t, tr};
use crate::labels::field_kind_label;

/// Renders the read-only design grid of one table tab.
pub fn design_ui(app: &mut App, tab: &TabSnapshot, ui: &mut egui::Ui) {
    // The grid, the property sheet and the edit rows can exceed the
    // window; one outer scroll keeps every control reachable.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| design_body(app, tab, ui));
}

fn design_body(app: &mut App, tab: &TabSnapshot, ui: &mut egui::Ui) {
    let Some(table_entry) = app
        .snapshot()
        .database
        .as_ref()
        .and_then(|db| {
            db.tables
                .iter()
                .find(|table| table.name.eq_ignore_ascii_case(&tab.object_name))
        })
        .cloned()
    else {
        ui.label(t("Table no longer exists"));
        return;
    };
    let fields = table_entry.fields;
    let primary_key = table_entry.primary_key;

    let selected = app.design_selection(tab.id);
    let mut clicked: Option<usize> = None;

    // Header.
    ui.horizontal(|ui| {
        ui.add_sized(
            [220.0, 24.0],
            egui::Label::new(egui::RichText::new(t("Field Name")).strong()),
        );
        ui.add_sized(
            [200.0, 24.0],
            egui::Label::new(egui::RichText::new(t("Data Type")).strong()),
        );
        ui.add_sized(
            [160.0, 24.0],
            egui::Label::new(egui::RichText::new(t("Caption")).strong()),
        );
        ui.add_sized(
            [100.0, 24.0],
            egui::Label::new(egui::RichText::new(t("Primary Key")).strong()),
        );
    });
    ui.separator();

    for (i, field) in fields.iter().enumerate() {
        ui.push_id(
            format!(
                "design.{}.field.{}",
                tab.object_name.to_lowercase(),
                field.name
            ),
            |ui| {
                let is_selected = i == selected;
                let is_key = primary_key
                    .iter()
                    .any(|column| column.eq_ignore_ascii_case(&field.name));
                let row = ui.horizontal(|ui| {
                    ui.add_sized([220.0, 22.0], egui::Label::new(&field.name));
                    ui.add_sized(
                        [200.0, 22.0],
                        egui::Label::new(field_kind_label(&field.kind)),
                    );
                    ui.add_sized(
                        [160.0, 22.0],
                        egui::Label::new(field.properties.caption.clone().unwrap_or_default()),
                    );
                    ui.add_sized(
                        [100.0, 22.0],
                        egui::Label::new(if is_key { t("Yes") } else { "" }),
                    );
                });
                // A unique id: the horizontal layout's own response id is
                // shared across rows, so a plain `interact` on it never
                // selected the current field.
                let row_response = ui.interact(
                    row.response.rect,
                    ui.scope_id().with(("design.field.row", i)),
                    egui::Sense::click(),
                );
                if row_response.clicked() {
                    clicked = Some(i);
                }
                if is_selected {
                    ui.painter().rect_stroke(
                        row.response.rect,
                        2.0,
                        egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
                        egui::StrokeKind::Inside,
                    );
                }
            },
        );
    }

    if let Some(i) = clicked {
        app.set_design_selection(tab.id, i);
    }
    ui.separator();

    // Design-time edits (step 24.3, M9): one command per action. The
    // sheet and the edit row gate on the alter_table capability (step
    // 42.2, L18) — a restricted source shows the reason instead of
    // dispatching into a Failed toast; the dispatcher gate stays the
    // second line.
    let schema_restriction = crate::availability::restricted(
        app.snapshot(),
        datacraft_core::availability::ids::DESIGN_ADD_FIELD,
    )
    .copied();
    if let Some(reason) = schema_restriction {
        ui.weak(crate::availability::reason_text(&reason));
    }
    let mut intent: Option<Command> = None;

    // Property sheet of the selected field (editable, M151).
    if let Some(field) = fields.get(selected) {
        ui.heading(egui::RichText::new(tr(
            "Field Properties — {field}",
            &[("field", &field.name)],
        )));
        ui.add_enabled_ui(schema_restriction.is_none(), |ui| {
            editable_property_sheet(app, tab.id, &tab.object_name, field, ui);
        });
    }
    ui.separator();

    // Table-level primary key picker (H71, step 150.2): one command per
    // toggle, columns in field order.
    ui.add_enabled_ui(schema_restriction.is_none(), |ui| {
        ui.heading(egui::RichText::new(t("Primary Key")));
        if primary_key.is_empty() {
            ui.weak(t("No primary key"));
        } else {
            ui.label(primary_key.join(", "));
        }
        for field in &fields {
            let is_key = primary_key
                .iter()
                .any(|column| column.eq_ignore_ascii_case(&field.name));
            let mut checked = is_key;
            if ui
                .checkbox(&mut checked, format!("{} {}", t("Primary Key"), field.name))
                .changed()
            {
                let mut next = primary_key.clone();
                if checked {
                    next.push(field.name.clone());
                } else {
                    next.retain(|column| !column.eq_ignore_ascii_case(&field.name));
                }
                next.sort_by_key(|name| {
                    fields
                        .iter()
                        .position(|field| field.name.eq_ignore_ascii_case(name))
                        .unwrap_or(usize::MAX)
                });
                intent = Some(Command::SetPrimaryKey {
                    table: tab.object_name.clone(),
                    columns: next,
                });
            }
        }
    });
    ui.separator();

    ui.add_enabled_ui(schema_restriction.is_none(), |ui| {
        ui.horizontal(|ui| {
            let label = ui.label(t("New field"));
            let mut new_name = app.design_new_field(tab.id);
            if ui
                .text_edit_singleline(&mut new_name)
                .labelled_by(label.id)
                .changed()
            {
                app.set_design_new_field(tab.id, new_name.clone());
            }
            let mut kind = app.design_new_kind(tab.id);
            egui::ComboBox::from_label(t("Data Type"))
                .selected_text(field_kind_label(&kind))
                .show_ui(ui, |ui| {
                    for (label, candidate) in kind_choices() {
                        if ui.selectable_label(kind == candidate, label).clicked() {
                            kind = candidate;
                        }
                    }
                });
            if kind != app.design_new_kind(tab.id) {
                app.set_design_new_kind(tab.id, kind);
            }
            if ui.button(t("Add Field")).clicked() && !new_name.trim().is_empty() {
                intent = Some(Command::AddField {
                    table: tab.object_name.clone(),
                    field: FieldDef::new(new_name.trim(), kind),
                });
                app.set_design_new_field(tab.id, String::new());
            }
        });
        if let Some(field) = fields.get(selected) {
            ui.horizontal(|ui| {
                let label = ui.label(t("Rename field"));
                let mut rename = app.design_rename(tab.id);
                if ui
                    .text_edit_singleline(&mut rename)
                    .labelled_by(label.id)
                    .changed()
                {
                    app.set_design_rename(tab.id, rename.clone());
                }
                if ui.button(t("Rename")).clicked() && !rename.trim().is_empty() {
                    intent = Some(Command::RenameField {
                        table: tab.object_name.clone(),
                        field: field.name.clone(),
                        new_name: rename.trim().to_owned(),
                    });
                    app.set_design_rename(tab.id, String::new());
                }
                if ui.button(t("Delete")).clicked() {
                    intent = Some(Command::DropField {
                        table: tab.object_name.clone(),
                        field: field.name.clone(),
                    });
                }
            });
        }
    });
    if let Some(command) = intent {
        app.dispatch(command);
    }
    file_objects_ui(app, tab, ui);
}

/// Read-only index/trigger inventory of the open file (phase 73, step
/// 73.2; item M90): paint-only, no command and no affordance.
fn file_objects_ui(app: &App, tab: &TabSnapshot, ui: &mut egui::Ui) {
    let Some(db) = app.snapshot().database.as_ref() else {
        return;
    };
    let indexes: Vec<&datacraft_core::port::SourceIndex> = db
        .indexes
        .iter()
        .filter(|index| index.table.eq_ignore_ascii_case(&tab.object_name))
        .collect();
    let triggers: Vec<&datacraft_core::port::SourceTrigger> = db
        .triggers
        .iter()
        .filter(|trigger| trigger.table.eq_ignore_ascii_case(&tab.object_name))
        .collect();
    if indexes.is_empty() && triggers.is_empty() {
        return;
    }
    ui.separator();
    let heading = ui.heading(t("File objects (read-only)"));
    // Static text is culled from the semantic tree; the rect probe pins
    // the section's presence (step 44.1 seam, M90).
    crate::layout_probe::record("design.file_objects", heading.rect);
    for index in indexes {
        let mut text = format!("{} {}", t("Index"), index.name);
        if !index.columns.is_empty() {
            text.push_str(&format!(" ({})", index.columns.join(", ")));
        }
        if index.unique {
            text.push_str(&format!(" — {}", t("unique")));
        }
        if index.automatic {
            text.push_str(&format!(" — {}", t("automatic")));
        }
        ui.weak(text);
    }
    for trigger in triggers {
        ui.weak(format!(
            "{} {}: {}",
            t("Trigger"),
            trigger.name,
            sql_excerpt(&trigger.sql)
        ));
    }
}

/// One-line excerpt of a trigger statement.
fn sql_excerpt(sql: &str) -> String {
    let flat = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > 100 {
        format!("{}…", flat.chars().take(100).collect::<String>())
    } else {
        flat
    }
}

/// Editable property-sheet draft of one table field (M151).
#[derive(Debug, Clone, PartialEq)]
pub struct FieldPropertyDraft {
    /// The field the draft belongs to; a selection change re-seeds it.
    pub field: String,
    pub caption: String,
    pub default_value: String,
    pub validation_rule: String,
    pub validation_text: String,
    pub input_mask: String,
    pub format: String,
    pub required: bool,
    pub allow_zero_length: bool,
    pub indexed: IndexMode,
}

impl FieldPropertyDraft {
    /// Seeds the draft from the field's current properties.
    pub fn from_field(field: &FieldSnapshot) -> Self {
        let props = &field.properties;
        Self {
            field: field.name.clone(),
            caption: props.caption.clone().unwrap_or_default(),
            default_value: props.default_value.clone().unwrap_or_default(),
            validation_rule: props.validation_rule.clone().unwrap_or_default(),
            validation_text: props.validation_text.clone().unwrap_or_default(),
            input_mask: props.input_mask.clone().unwrap_or_default(),
            format: props.format.clone().unwrap_or_default(),
            required: props.required,
            allow_zero_length: props.allow_zero_length,
            indexed: props.indexed,
        }
    }

    /// Builds the property set one `SetFieldProperties` carries.
    fn properties(&self, calculated: Option<String>) -> FieldProperties {
        let optional = |value: &str| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| value.to_owned())
        };
        FieldProperties {
            caption: optional(&self.caption),
            input_mask: optional(&self.input_mask),
            format: optional(&self.format),
            default_value: optional(&self.default_value),
            validation_rule: optional(&self.validation_rule),
            validation_text: optional(&self.validation_text),
            calculated,
            required: self.required,
            allow_zero_length: self.allow_zero_length,
            indexed: self.indexed,
        }
    }
}

/// The editable property sheet of the selected field (M151): one draft per
/// field, one `SetFieldProperties` on **Apply**.
fn editable_property_sheet(
    app: &mut App,
    tab_id: datacraft_core::ids::TabId,
    table: &str,
    field: &FieldSnapshot,
    ui: &mut egui::Ui,
) {
    let mut draft = app.design_field_draft(tab_id, field);
    let mut changed = false;
    egui::Grid::new("datacraft.design.properties")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            changed |= text_prop(ui, t("Caption"), &mut draft.caption);
            changed |= text_prop(ui, t("Default Value"), &mut draft.default_value);
            changed |= text_prop(ui, t("Validation Rule"), &mut draft.validation_rule);
            changed |= text_prop(ui, t("Validation Text"), &mut draft.validation_text);
            changed |= text_prop(ui, t("Input Mask"), &mut draft.input_mask);
            changed |= text_prop(ui, t("Format"), &mut draft.format);
        });
    changed |= ui.checkbox(&mut draft.required, t("Required")).changed();
    changed |= ui
        .checkbox(&mut draft.allow_zero_length, t("Allow Zero Length"))
        .changed();
    let mut indexed = draft.indexed;
    egui::ComboBox::from_label(t("Indexed"))
        .selected_text(index_label(indexed))
        .show_ui(ui, |ui| {
            for mode in [
                IndexMode::None,
                IndexMode::DuplicatesOk,
                IndexMode::NoDuplicates,
            ] {
                if ui
                    .selectable_label(indexed == mode, index_label(mode))
                    .clicked()
                {
                    indexed = mode;
                }
            }
        });
    if indexed != draft.indexed {
        draft.indexed = indexed;
        changed = true;
    }

    let apply = ui.button(t("Apply")).clicked();
    if apply {
        let properties = draft.properties(field.properties.calculated.clone());
        let events = app.dispatch(Command::SetFieldProperties {
            table: table.to_owned(),
            field: field.name.clone(),
            properties,
        });
        let failed = events
            .iter()
            .any(|event| matches!(event, datacraft_core::event::Event::Failed { .. }));
        if failed {
            // Keep the draft so the precise reason can be corrected.
            app.set_design_field_draft(tab_id, draft);
        } else {
            app.clear_design_field_draft(tab_id);
        }
    } else if changed {
        app.set_design_field_draft(tab_id, draft);
    }
}

/// One labelled text row of the property grid; `true` when it changed.
fn text_prop(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let label = ui.label(label);
    let response = ui.add(egui::TextEdit::singleline(value).desired_width(220.0));
    let changed = response.labelled_by(label.id).changed();
    ui.end_row();
    changed
}

/// The kinds the design view can create (M151). The full `FieldKind`
/// vocabulary stays reachable through the commands.
pub(crate) fn kind_choices() -> Vec<(&'static str, FieldKind)> {
    vec![
        (t("Short Text"), FieldKind::Text { max_len: 50 }),
        (t("Number"), FieldKind::Number(NumericKind::LongInteger)),
        (t("Date/Time"), FieldKind::DateTime),
        (t("Yes/No"), FieldKind::Boolean { tri_state: false }),
        (t("Currency"), FieldKind::Currency),
        (t("Long Text"), FieldKind::Memo),
    ]
}

fn index_label(indexed: IndexMode) -> &'static str {
    match indexed {
        IndexMode::None => t("No"),
        IndexMode::DuplicatesOk => t("Yes (Duplicates OK)"),
        IndexMode::NoDuplicates => t("Yes (No Duplicates)"),
    }
}

pub mod design_handles;

pub mod designer_palette;

pub mod control_properties;

pub mod field_dialog;

pub mod form_design;
