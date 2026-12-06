//! Ribbon contract tests (phase 135 split for the file-size gate).

use super::*;
use datacraft_core::port::MockPort;
use datacraft_core::ribbon::{ActionState, ribbon_spec};

/// Seam contract (LESSONS #2): every enabled spec action except the
/// input-bound `open_database`, the state-bound `view_mode` and the
/// two-command table flows (`table`, `table_design`) maps to a
/// command; nothing else does.
#[test]
fn every_enabled_action_maps_to_a_command() {
    let app = App::new(Box::new(MockPort::new()));
    for tab in rendered_tabs(Some("table")) {
        for group in &tab.groups {
            for action in &group.actions {
                let mapped = command_for(action.id, &app);
                match &action.state {
                    ActionState::Enabled
                        if !matches!(
                            action.id,
                            "open_database"
                                | "view_mode"
                                | "table"
                                | "table_design"
                                | "filter_column"
                                | "delete_record"
                                | "find_replace"
                                | "copy"
                                | "paste"
                                | "sort_ascending"
                                | "sort_descending"
                                | "export_csv"
                                | "export_json"
                                | "export_xlsx"
                                | "export_ods"
                                | "export_pdf"
                        ) =>
                    {
                        assert!(
                            mapped.is_some(),
                            "enabled action {} has no mapping",
                            action.id
                        );
                    }
                    _ => assert!(
                        mapped.is_none(),
                        "{} must not map a static command",
                        action.id
                    ),
                }
            }
        }
    }
}

/// The context-bound Home actions build their payload from the focused
/// cell (phase 135, step 135.2; item M155): without a table datasheet
/// they answer nothing, and with one they address that column.
#[test]
fn home_sort_actions_follow_the_focused_column() {
    use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, TableDef};
    use datacraft_core::{ObjectId, ObjectKind};

    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![FieldDef::new("Name", FieldKind::Text { max_len: 255 })],
    )]);
    port.with_row_data("Customers", vec![vec![FieldValue::Text("Ada".into())]]);
    let mut app = App::new(Box::new(port));
    assert!(
        command_for("sort_ascending", &app).is_none(),
        "no datasheet, no sort command"
    );
    app.dispatch(Command::OpenDatabase {
        path: "customers.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::OpenObject(ObjectId::new(
        ObjectKind::Table,
        "Customers",
    )));
    let Some(Command::SetTableSort {
        table,
        field,
        order,
    }) = command_for("sort_descending", &app)
    else {
        panic!("a focused datasheet cell maps a sort command");
    };
    assert_eq!(table, "Customers");
    assert_eq!(field, "Name");
    assert_eq!(order, SortOrder::Descending);
}

/// The QAT reuses the ribbon action ids, so both surfaces resolve
/// through the same mapping; disabled entries map nothing (step 21.2).
#[test]
fn quick_access_entries_use_the_shared_command_mapping() {
    let app = App::new(Box::new(MockPort::new()));
    for entry in &ribbon_spec().quick_access {
        let mapped = command_for(entry.id, &app);
        match &entry.state {
            ActionState::Enabled => {
                assert!(mapped.is_some(), "QAT {} has no mapping", entry.id);
            }
            ActionState::DisabledIn { .. } | ActionState::Planned => {
                assert!(mapped.is_none(), "QAT {} must stay disabled", entry.id);
            }
        }
    }
    assert!(matches!(
        command_for("save_design", &app),
        Some(Command::SaveDesignDocument { .. })
    ));
}
