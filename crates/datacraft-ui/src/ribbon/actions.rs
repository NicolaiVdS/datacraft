//! Ribbon action rendering (step 68.2, item M74; split from `ribbon.rs`
//! to keep the file below the size gate — L30).
//!
//! One action button: the spec state decides enabled/disabled rendering,
//! the tooltip registry supplies the hover sentence, and the paint code
//! collects at most one command per click.

use eframe::egui;

use datacraft_core::command::Command;
use datacraft_core::ribbon::{ActionState, RibbonAction};

use crate::app::App;
use crate::availability;
use crate::i18n::{t, tr};
use crate::tooltips;

use super::{command_for, ribbon_button, ribbon_button_disabled, views};

/// Renders one action and returns the command its click collected.
pub(super) fn action_button(
    app: &mut App,
    ui: &mut egui::Ui,
    tab_id: &str,
    group_id: &str,
    action: &RibbonAction,
    tip: Option<&str>,
) -> Option<Command> {
    let hover_key = tooltips::ribbon_tooltip(tab_id, group_id, action.id).unwrap_or(action.label);
    let active = toggle_active(app.snapshot(), action.id);
    let mut intent = None;
    match &action.state {
        ActionState::Enabled if availability::restricted(app.snapshot(), action.id).is_some() => {
            // Capability-disabled for the open source (ADR-7): same muted
            // rendering as the planned actions, reason instead of phase.
            let reason =
                availability::restricted(app.snapshot(), action.id).expect("checked above");
            let hover = format!("{}\n{}", t(hover_key), availability::reason_text(reason));
            ribbon_button_disabled(ui, t(action.label), action.id, tip, &hover, active);
        }
        ActionState::Enabled => {
            if action.id == "table" {
                if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                    app.create_table_flow();
                }
            } else if action.id == "table_design" {
                if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                    app.create_table_design_flow();
                }
            } else if action.id == "open_database" {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.shell.open_path)
                            .desired_width(180.0)
                            .hint_text(t("path to .mdb")),
                    );
                    if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                        intent = Some(Command::OpenDatabase {
                            path: app.shell.open_path.clone().into(),
                            password: None,
                            source: None,
                        });
                    }
                });
            } else if action.id == "view_mode" {
                intent = views::view_mode_button(ui, app, tip, t(hover_key));
            } else if action.id == "form_design" {
                if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                    app.create_form_flow();
                }
            } else if action.id == "report_design" {
                if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                    app.create_report_flow();
                }
            } else if action.id == "query_design" {
                if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                    app.create_query_flow();
                }
            } else if action.id == "find_replace" {
                if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active) {
                    app.open_find_replace();
                }
            } else if matches!(
                action.id,
                "export_csv" | "export_json" | "export_xlsx" | "export_ods" | "export_pdf"
            ) {
                // Export group (phase 135, step 135.4; item M157): the
                // active tab supplies the object, the same dialog intents
                // the host views use do the rest.
                let active = app
                    .snapshot()
                    .active_tab
                    .and_then(|id| app.snapshot().tabs.iter().find(|tab| tab.id == id))
                    .cloned();
                let reason = match action.id {
                    "export_pdf" => match &active {
                        Some(tab) if tab.object_kind == "report" && app.snapshot().pdf_export => {
                            None
                        }
                        Some(tab) if tab.object_kind == "report" => {
                            Some(t("This build does not include the PDF writer."))
                        }
                        _ => Some(t("Open a report in Print Preview first.")),
                    },
                    _ if app.datasheet_context().is_some() => None,
                    _ => Some(t("Open a table in Datasheet view first.")),
                };
                if let Some(reason) = reason {
                    let hover = format!("{}\n{}", t(hover_key), reason);
                    ribbon_button_disabled(ui, t(action.label), action.id, tip, &hover, false);
                } else if ribbon_button(
                    ui,
                    t(action.label),
                    action.id,
                    tip,
                    t(hover_key),
                    active.is_some(),
                ) {
                    match (action.id, active) {
                        ("export_pdf", Some(tab)) => {
                            app.request_dialog(
                                crate::dialogs::DialogRequest::SaveFile {
                                    suggested: format!("{}.pdf", tab.object_name),
                                },
                                crate::app::dialog_flow::DialogIntent::ExportReportPdf {
                                    report: tab.object_name.clone(),
                                },
                            );
                        }
                        (id, Some(tab)) => {
                            let format = match id {
                                "export_json" => datacraft_core::export::ExportFormat::Json,
                                "export_xlsx" => datacraft_core::export::ExportFormat::Xlsx,
                                "export_ods" => datacraft_core::export::ExportFormat::Ods,
                                _ => datacraft_core::export::ExportFormat::Csv,
                            };
                            crate::datasheet::request_table_export(app, &tab, format);
                        }
                        _ => {}
                    }
                }
            } else if let Some(kind_entry) = action.id.strip_prefix("toolbox_") {
                // The Controls group (phase 135, step 135.3; item M156):
                // the toolbox moved from the side column into the
                // contextual Design tab, one command per control.
                let design_tab = app
                    .snapshot()
                    .active_tab
                    .and_then(|id| app.snapshot().tabs.iter().find(|tab| tab.id == id))
                    .filter(|tab| {
                        matches!(tab.object_kind.as_str(), "form" | "report")
                            && tab.mode == datacraft_core::state::TabMode::Design
                    })
                    .cloned();
                match design_tab {
                    Some(tab) => {
                        if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active)
                        {
                            let kind = if tab.object_kind == "form" {
                                datacraft_core::ObjectKind::Form
                            } else {
                                datacraft_core::ObjectKind::Report
                            };
                            app.add_toolbox_control(kind, &tab.object_name, kind_entry);
                        }
                    }
                    None => {
                        let hover = format!(
                            "{}\n{}",
                            t(hover_key),
                            t("Open a form or report in Design view first.")
                        );
                        ribbon_button_disabled(ui, t(action.label), action.id, tip, &hover, false);
                    }
                }
            } else if matches!(
                action.id,
                "copy" | "paste" | "filter_column" | "delete_record"
            ) {
                // Context-bound (phase 135, step 135.2; M155): these act on
                // the focused datasheet, so they stay disabled and say why
                // when the active tab is not a table datasheet. Copy and
                // Paste entered here in phase 141 (step 141.2) over the
                // shared display body.
                match app.datasheet_context() {
                    Some(context) => {
                        if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active)
                        {
                            if action.id == "filter_column" {
                                app.open_filter_dialog(context.tab_id, context.display_col);
                            } else if matches!(action.id, "copy" | "paste") {
                                let outcome = if action.id == "copy" {
                                    app.copy_display_body(context.tab_id, &context.table)
                                } else {
                                    app.paste_display_body(context.tab_id, &context.table)
                                };
                                if let Err(reason) = outcome {
                                    app.record_error(reason);
                                }
                            } else if let Some(tab) = app
                                .snapshot()
                                .tabs
                                .iter()
                                .find(|tab| tab.id == context.tab_id)
                                .cloned()
                            {
                                app.request_row_delete(&tab, context.slot);
                            }
                        }
                    }
                    None => {
                        let windowed = app
                            .snapshot()
                            .active_tab
                            .and_then(|id| {
                                app.snapshot().tabs.iter().find(|tab| tab.id == id).cloned()
                            })
                            .is_some_and(|tab| {
                                tab.object_kind == "table"
                                    && tab.mode == datacraft_core::state::TabMode::Datasheet
                                    && app.row_window(tab.id).is_some()
                            });
                        let reason = if windowed && matches!(action.id, "copy" | "paste") {
                            t("Load all rows before using the clipboard on this table.")
                        } else {
                            t("Open a table in Datasheet view first.")
                        };
                        let hover = format!("{}\n{}", t(hover_key), reason);
                        ribbon_button_disabled(ui, t(action.label), action.id, tip, &hover, false);
                    }
                }
            } else if ribbon_button(ui, t(action.label), action.id, tip, t(hover_key), active)
                && let Some(command) = command_for(action.id, app)
            {
                intent = Some(command);
            }
        }
        ActionState::DisabledIn { phase } => {
            let hover = format!(
                "{}\n{}",
                t(hover_key),
                tr("arrives in {phase}", &[("phase", phase)])
            );
            ribbon_button_disabled(ui, t(action.label), action.id, tip, &hover, active);
        }
        ActionState::Planned => {
            let hover = format!("{}\n{}", t(hover_key), t("planned — not available yet"));
            ribbon_button_disabled(ui, t(action.label), action.id, tip, &hover, active);
        }
    }
    intent
}

/// Whether the action toggles a window that is currently open
/// (step 69.2, item M79).
fn toggle_active(snapshot: &datacraft_core::snapshot::UiStateSnapshot, action_id: &str) -> bool {
    match action_id {
        "relationships" => snapshot.relationship_mapper_open,
        "query_sql" => snapshot.sql_window_open,
        "query_expression" => snapshot.expression_window_open,
        "readiness" => snapshot.readiness_window_open,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use datacraft_core::port::MockPort;

    #[test]
    fn toggle_actions_read_the_snapshot_flags() {
        let mut app = App::new(Box::new(MockPort::new()));
        assert!(!toggle_active(app.snapshot(), "relationships"));
        app.dispatch(Command::ToggleRelationshipMapper);
        assert!(toggle_active(app.snapshot(), "relationships"));
        app.dispatch(Command::ToggleRelationshipMapper);
        assert!(!toggle_active(app.snapshot(), "relationships"));

        app.dispatch(Command::ToggleSqlWindow);
        assert!(toggle_active(app.snapshot(), "query_sql"));
        app.dispatch(Command::ToggleExpressionWindow);
        assert!(toggle_active(app.snapshot(), "query_expression"));

        assert!(
            !toggle_active(app.snapshot(), "table"),
            "a non-toggle action is never active"
        );
    }
}
