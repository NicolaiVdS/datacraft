//! Relationship mapper pane (step 7.1, item H25).
//!
//! A tool window listing the snapshot's relationships and painting the
//! table boxes with connection lines. Pure paint: the data comes from
//! the snapshot, and every intent dispatches exactly one command — a
//! per-row delete and the create form's single `CreateRelationship`
//! (step 41.1, item M45). Both write affordances render disabled with
//! the localized reason when the driver reports less than `Support::Yes`,
//! mirroring the dispatch gate. Since the dock rollout (step 93.1, item
//! M125) the surface docks through the pane host right/bottom and keeps
//! the floating window while it floats.

use eframe::egui;

use datacraft_core::availability::{DisabledReason, ids};
use datacraft_core::command::Command;
use datacraft_core::port::Relationship;
use datacraft_core::snapshot::{DatabaseSnapshot, FieldSnapshot, TableEntrySnapshot};

use crate::app::App;
use crate::availability::restricted;
use crate::i18n::{plural, t};
use crate::panes::{DockMode, dock_menu};

mod canvas;

/// Picker labels (i18n keys). They flow through variables, so the i18n
/// parity test picks them up from these constants.
pub(crate) const LABEL_REFERENCING_TABLE: &str = "Referencing table";
pub(crate) const LABEL_REFERENCING_FIELD: &str = "Referencing field";
pub(crate) const LABEL_REFERENCED_TABLE: &str = "Referenced table";
pub(crate) const LABEL_REFERENCED_FIELD: &str = "Referenced field";

/// Draft selections of the relationship-create form (presentation state;
/// the command itself is built on dispatch, step 41.1). The cascade
/// options ride the draft since §13(b) (step 107.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelationshipDraft {
    /// Referencing (child) table.
    pub table: String,
    /// Referencing (child) column.
    pub column: String,
    /// Referenced (parent) table.
    pub related_table: String,
    /// Referenced (parent) column.
    pub related_column: String,
    /// Cascade delete declaration.
    pub cascade_delete: bool,
    /// Cascade update declaration.
    pub cascade_update: bool,
}

/// Renders the floating relationship mapper (when open and not docked).
pub fn mapper_window(app: &mut App, ui: &mut egui::Ui) {
    if !app.snapshot().relationship_mapper_open {
        return;
    }
    if app.pane_geometry("relationships").mode != DockMode::Float {
        return; // the dock host's panel renders the content (M125)
    }
    let snapshot = app.snapshot().clone();
    let Some(db) = snapshot.database.clone() else {
        return;
    };
    let create_reason = restricted(&snapshot, ids::RELATIONSHIPS_CREATE).copied();
    let delete_reason = restricted(&snapshot, ids::RELATIONSHIPS_DELETE).copied();
    let mut close = false;
    let mut delete: Option<Relationship> = None;
    let mut create: Option<Relationship> = None;
    let response = egui::Window::new(t("Relationships"))
        .id(egui::Id::unique("datacraft.relationships"))
        .default_width(640.0)
        .default_pos(crate::tool_window::centered_pos(
            ui.ctx(),
            egui::vec2(640.0, 420.0),
        ))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                mapper_summary(&mut *app, &db, ui, create_reason);
                dock_menu(&mut *app, ui, "relationships");
                if ui.small_button(t("Close")).clicked() {
                    close = true;
                }
            });
            ui.separator();
            mapper_body(
                &mut *app,
                &db,
                ui,
                MapperGates {
                    create: create_reason,
                    delete: delete_reason,
                },
                Some(380.0),
                &mut delete,
                &mut create,
            );
        });
    // The floating window's outer rect rides the layout probe (the seam
    // the dock/float pins assert on).
    if let Some(response) = &response {
        crate::layout_probe::record("relationships.window", response.response.rect);
    }
    if close {
        close_mapper(app);
    }
    apply_intents(app, delete, create);
}

/// The docked pane content — the host header carries title, dock menu
/// and close (step 93.1, item M125); the body fills the panel.
pub fn mapper_pane_content(app: &mut App, ui: &mut egui::Ui) {
    let snapshot = app.snapshot().clone();
    let Some(db) = snapshot.database.clone() else {
        return;
    };
    let create_reason = restricted(&snapshot, ids::RELATIONSHIPS_CREATE).copied();
    let delete_reason = restricted(&snapshot, ids::RELATIONSHIPS_DELETE).copied();
    let mut delete: Option<Relationship> = None;
    let mut create: Option<Relationship> = None;
    ui.horizontal(|ui| mapper_summary(app, &db, ui, create_reason));
    ui.separator();
    mapper_body(
        app,
        &db,
        ui,
        MapperGates {
            create: create_reason,
            delete: delete_reason,
        },
        None,
        &mut delete,
        &mut create,
    );
    apply_intents(app, delete, create);
}

/// The mapper's close path, shared by the floating window's close button
/// and the docked pane's header: the draft dies with the window.
pub fn close_mapper(app: &mut App) {
    app.designer.relationship_draft = None;
    app.dispatch(Command::ToggleRelationshipMapper);
}

/// The summary row's left part: the relationship count and the create
/// affordance (step 41.1). The floating window adds dock menu and close
/// around it; the docked pane's host header owns those (M125).
fn mapper_summary(
    app: &mut App,
    db: &DatabaseSnapshot,
    ui: &mut egui::Ui,
    create_reason: Option<DisabledReason>,
) {
    ui.strong(plural(
        db.relationships.len(),
        "{count} relationship",
        "{count} relationships",
    ));
    // Create affordance (step 41.1): one command per flow,
    // capability-disabled for the open source.
    let new_response = match create_reason {
        Some(reason) => ui
            .add_enabled(false, egui::Button::new(t("New Relationship")))
            .on_hover_text(crate::availability::reason_text(&reason)),
        None => ui.button(t("New Relationship")),
    };
    if new_response.clicked() {
        let selected = app.relationship_selected().map(str::to_owned);
        app.designer.relationship_draft =
            Some(draft_from_selected(&db.tables, selected.as_deref()));
    }
    let zoom = app.relationship_zoom();
    egui::ComboBox::from_label(t("Zoom"))
        .selected_text(format!("{:.0}%", zoom * 100.0))
        .show_ui(ui, |ui| {
            for candidate in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
                if ui
                    .selectable_label(
                        (zoom - candidate).abs() < 0.001,
                        format!("{:.0}%", candidate * 100.0),
                    )
                    .clicked()
                {
                    app.set_relationship_zoom(candidate);
                }
            }
        });
}

/// The scrollable body: the relationship list with one delete affordance
/// per row, the create form and the canvas. `max_height` bounds the
/// floating window's body (step 91.9, item M117); the docked pane fills
/// its panel instead. Both axes scroll — the fixed-width canvas stays
/// reachable inside a narrow docked panel.
/// The two capability gates of the mapper, passed as one value to keep
/// the body's argument list within the lint's limit.
#[derive(Clone, Copy)]
struct MapperGates {
    create: Option<DisabledReason>,
    delete: Option<DisabledReason>,
}

fn mapper_body(
    app: &mut App,
    db: &DatabaseSnapshot,
    ui: &mut egui::Ui,
    gates: MapperGates,
    max_height: Option<f32>,
    delete: &mut Option<Relationship>,
    create: &mut Option<Relationship>,
) {
    let mut area = egui::ScrollArea::both().id_salt("relationships.body");
    if let Some(max_height) = max_height {
        area = area.max_height(max_height);
    } else {
        area = area.auto_shrink(false);
    }
    let body = area.show(ui, |ui| {
        // Textual list with one delete affordance per row (step 41.1).
        // Declared cascades name themselves (step 107.2).
        for rel in &db.relationships {
            ui.horizontal(|ui| {
                let mut row_text = format!(
                    "{}.{}  →  {}.{}",
                    rel.table, rel.column, rel.related_table, rel.related_column
                );
                if rel.cascade_delete {
                    row_text.push_str(&format!("  · {}", t("Cascade delete")));
                }
                if rel.cascade_update {
                    row_text.push_str(&format!("  · {}", t("Cascade update")));
                }
                let row = ui.label(row_text);
                crate::layout_probe::record("relationships.row", row.rect);
                let delete_response = match gates.delete {
                    Some(reason) => ui
                        .add_enabled(false, egui::Button::new(t("Delete")).small())
                        .on_hover_text(crate::availability::reason_text(&reason)),
                    None => ui.small_button(t("Delete")),
                };
                if delete_response.clicked() {
                    *delete = Some(rel.clone());
                }
            });
        }
        if db.relationships.is_empty() {
            ui.weak(t("This database has no relationships."));
        }
        ui.separator();

        if app.designer.relationship_draft.is_some() {
            create_form(app, &db.tables, ui, create);
            ui.separator();
        }

        // Canvas: fields, keys, cardinality, zoom/pan and drag/delete.
        canvas::canvas_ui(app, db, ui, gates.create, gates.delete, delete);
    });
    // The viewport rect rides the layout probe (step 91.9, item M117):
    // the body stays within the height budget.
    crate::layout_probe::record("relationships.viewport", body.inner_rect);
}

/// Applies the body's collected intents: the delete dispatches directly,
/// the create keeps its draft on failure so the user can correct it —
/// the precise reason surfaces through the status bar.
fn apply_intents(app: &mut App, delete: Option<Relationship>, create: Option<Relationship>) {
    if let Some(relationship) = delete {
        app.dispatch(Command::DeleteRelationship { relationship });
    }
    if let Some(relationship) = create {
        let events = app.dispatch(Command::CreateRelationship { relationship });
        // A failed create keeps the draft so the user can correct it; the
        // precise reason surfaces through the status bar.
        if !events
            .iter()
            .any(|event| matches!(event, datacraft_core::event::Event::Failed { .. }))
        {
            app.designer.relationship_draft = None;
        }
    }
}

/// Renders the create form: four pickers over the snapshot's schema and
/// the single dispatch button (step 41.1).
fn create_form(
    app: &mut App,
    tables: &[TableEntrySnapshot],
    ui: &mut egui::Ui,
    create: &mut Option<Relationship>,
) {
    let Some(draft) = app.designer.relationship_draft.as_mut() else {
        return;
    };
    pick_table(ui, LABEL_REFERENCING_TABLE, &mut draft.table, tables);
    reset_column(tables, &draft.table, &mut draft.column);
    pick_field(
        ui,
        LABEL_REFERENCING_FIELD,
        &mut draft.column,
        tables,
        &draft.table,
    );
    pick_table(ui, LABEL_REFERENCED_TABLE, &mut draft.related_table, tables);
    reset_column(tables, &draft.related_table, &mut draft.related_column);
    pick_field(
        ui,
        LABEL_REFERENCED_FIELD,
        &mut draft.related_column,
        tables,
        &draft.related_table,
    );
    // The §13(b) cascade declarations (step 107.2): each rides the
    // relationship payload of the single create command.
    ui.checkbox(&mut draft.cascade_delete, t("Cascade delete"));
    ui.checkbox(&mut draft.cascade_update, t("Cascade update"));

    let ready = !draft.table.is_empty()
        && !draft.column.is_empty()
        && !draft.related_table.is_empty()
        && !draft.related_column.is_empty();
    if ready && ui.button(t("Create Relationship")).clicked() {
        *create = Some(Relationship {
            table: draft.table.clone(),
            column: draft.column.clone(),
            related_table: draft.related_table.clone(),
            related_column: draft.related_column.clone(),
            cascade_delete: draft.cascade_delete,
            cascade_update: draft.cascade_update,
        });
    }
}

/// Table picker. `from_label` names the combo for screen readers (and
/// the kittest's accessibility check); the selection rides the value.
fn pick_table(
    ui: &mut egui::Ui,
    label: &'static str,
    selected: &mut String,
    tables: &[TableEntrySnapshot],
) {
    let mut chosen = selected.clone();
    egui::ComboBox::from_label(t(label))
        .selected_text(selected_text(selected))
        .show_ui(ui, |ui| {
            for table in tables {
                if ui
                    .selectable_label(chosen.eq_ignore_ascii_case(&table.name), &table.name)
                    .clicked()
                {
                    chosen = table.name.clone();
                }
            }
        });
    if !chosen.eq_ignore_ascii_case(selected) {
        *selected = chosen;
    }
}

/// Field picker over the chosen table's fields.
fn pick_field(
    ui: &mut egui::Ui,
    label: &'static str,
    selected: &mut String,
    tables: &[TableEntrySnapshot],
    table: &str,
) {
    let fields: &[FieldSnapshot] = tables
        .iter()
        .find(|candidate| candidate.name.eq_ignore_ascii_case(table))
        .map_or(&[], |candidate| &candidate.fields);
    let mut chosen = selected.clone();
    egui::ComboBox::from_label(t(label))
        .selected_text(selected_text(selected))
        .show_ui(ui, |ui| {
            for field in fields {
                if ui
                    .selectable_label(chosen.eq_ignore_ascii_case(&field.name), &field.name)
                    .clicked()
                {
                    chosen = field.name.clone();
                }
            }
        });
    if !chosen.eq_ignore_ascii_case(selected) {
        *selected = chosen;
    }
}

/// Displayed picker selection; `<none>` until a choice is made.
fn selected_text(selected: &str) -> String {
    if selected.is_empty() {
        t("<none>").to_owned()
    } else {
        selected.to_owned()
    }
}

/// Re-seats the column when its table changed (a picked column must
/// belong to the picked table).
fn reset_column(tables: &[TableEntrySnapshot], table: &str, column: &mut String) {
    let fields: &[FieldSnapshot] = tables
        .iter()
        .find(|candidate| candidate.name.eq_ignore_ascii_case(table))
        .map_or(&[], |candidate| &candidate.fields);
    if !fields
        .iter()
        .any(|field| field.name.eq_ignore_ascii_case(column))
    {
        *column = fields
            .first()
            .map_or_else(String::new, |field| field.name.clone());
    }
}

/// Prefills the draft from a selected canvas table (or the schema's first
/// tables when nothing is selected). Access opens its dialog pre-selected
/// as well.
fn draft_from_selected(tables: &[TableEntrySnapshot], selected: Option<&str>) -> RelationshipDraft {
    let child = selected
        .and_then(|name| {
            tables
                .iter()
                .find(|table| table.name.eq_ignore_ascii_case(name))
        })
        .or_else(|| tables.first());
    let parent = tables
        .iter()
        .find(|table| child.is_none_or(|child| !table.name.eq_ignore_ascii_case(&child.name)))
        .or(child);
    let name =
        |table: Option<&TableEntrySnapshot>| table.map_or_else(String::new, |t| t.name.clone());
    let field = |table: Option<&TableEntrySnapshot>| {
        table
            .and_then(|t| t.fields.first())
            .map_or_else(String::new, |f| f.name.clone())
    };
    RelationshipDraft {
        table: name(child),
        column: field(child),
        related_table: name(parent),
        related_column: field(parent),
        cascade_delete: false,
        cascade_update: false,
    }
}

/// Starts the create form with the clicked canvas table as the child side.
pub(super) fn draft_from_table(tables: &[TableEntrySnapshot], table: &str) -> RelationshipDraft {
    draft_from_selected(tables, Some(table))
}
