//! Phase 127: the Access parity leftovers through the real shell.
//!
//! F11 toggles the navigation pane; Ctrl+N and Ctrl+O land on the
//! backstage New and Open pages; First/Last jump the record cursor; the
//! header rename and Click to Add open the field dialog; the Expression
//! Builder embeds into a report control source and a QBE criteria cell.
//! Assertions stay on the app state (`UiStateSnapshot`), never on pixels.

use datacraft_core::command::Command;
use datacraft_core::form::{ControlDef, ControlKind};
use datacraft_core::ids::TabId;
use datacraft_core::port::MockPort;
use datacraft_core::qbe::{QbeRow, QbeValue};
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind, TableDef};
use datacraft_core::state::TabMode;
use datacraft_ui::app::App;
use datacraft_ui::backstage::BackstagePage;
use datacraft_ui::expression_window::ExpressionTarget;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn app() -> App {
    App::new(Box::new(MockPort::with_tables(Vec::new())))
}

fn table_app(rows: usize) -> (App, TabId) {
    let data: Vec<Vec<datacraft_core::schema::FieldValue>> = (0..rows)
        .map(|index| {
            vec![
                datacraft_core::schema::FieldValue::Integer(index as i64),
                datacraft_core::schema::FieldValue::Text(format!("alpha{index}")),
            ]
        })
        .collect();
    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 50 }),
        ],
    )]);
    port.with_row_data("Customers", data);
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::OpenObject(datacraft_core::ObjectId::new(
        datacraft_core::ObjectKind::Table,
        "Customers",
    )));
    let tab = app.snapshot().tabs[0].id;
    (app, tab)
}

fn harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        // The default 0.25 s step makes two kittest clicks miss egui's
        // double-click window; 1/60 s is a realistic frame delta.
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, app: &mut App| {
                datacraft_ui::theme::fonts::install(ui.ctx());
                datacraft_ui::theme::apply(ui.ctx());
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(app, ui, &mut frame);
            },
            app,
        )
}

#[test]
fn f11_toggles_the_navigation_pane() {
    let mut harness = harness(app());
    assert!(harness.state().snapshot().nav_pane_visible);

    harness.key_down(egui::Key::F11);
    harness.run();
    assert!(!harness.state().snapshot().nav_pane_visible);

    harness.key_down(egui::Key::F11);
    harness.run();
    assert!(harness.state().snapshot().nav_pane_visible);
}

#[test]
fn ctrl_n_opens_the_new_backstage_page() {
    let mut harness = harness(app());
    harness.key_down_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();

    assert_eq!(harness.state().shell.active_ribbon_tab, "file");
    assert_eq!(harness.state().shell.backstage_page, BackstagePage::New);
}

#[test]
fn ctrl_o_opens_the_open_backstage_page() {
    let mut harness = harness(app());
    harness.key_down_modifiers(egui::Modifiers::COMMAND, egui::Key::O);
    harness.run();

    assert_eq!(harness.state().shell.active_ribbon_tab, "file");
    assert_eq!(harness.state().shell.backstage_page, BackstagePage::Open);
}

/// Phase 127 (127.3): the status bar's record navigator carries First and
/// Last beside the previous/next arrows; each click jumps the cursor.
#[test]
fn first_and_last_jump_the_record_cursor() {
    let (app, tab) = table_app(4);
    let mut harness = harness(app);
    harness.run();
    assert_eq!(harness.state().record_cursor(tab), 0);

    harness.get_by_label("\u{25b6}\u{25b6}").click();
    harness.run();
    assert_eq!(harness.state().record_cursor(tab), 3);

    harness.get_by_label("\u{25c0}\u{25c0}").click();
    harness.run();
    assert_eq!(harness.state().record_cursor(tab), 0);
}

/// Phase 127 (127.3): a header double click opens the field rename draft.
#[test]
fn double_clicking_a_header_opens_the_field_rename_dialog() {
    let (app, _tab) = table_app(2);
    let mut harness = harness(app);
    harness.run();

    harness.get_by_label("name").click();
    harness.step();
    harness.get_by_label("name").click();
    harness.step();
    harness.run();

    let draft = harness
        .state()
        .field_draft()
        .expect("the rename dialog opens");
    assert_eq!(draft.field(), Some("name"));
}

/// Phase 127 (127.3): the rename dialog dispatches `RenameField`; the
/// schema carries the new name afterwards.
#[test]
fn the_field_rename_dialog_renames_the_column() {
    let (app, _tab) = table_app(2);
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().open_field_rename("Customers", "name");
    harness.run();
    harness.state_mut().set_field_draft_name("label");
    harness.run();

    harness.get_by_label("Rename").click();
    harness.run();

    let snapshot = harness.state().snapshot();
    let table = snapshot
        .database
        .as_ref()
        .expect("database")
        .tables
        .iter()
        .find(|table| table.name == "Customers")
        .expect("table");
    assert!(
        table.fields.iter().any(|field| field.name == "label"),
        "the renamed field is in the schema: {:?}",
        table.fields.iter().map(|f| &f.name).collect::<Vec<_>>()
    );
    assert!(harness.state().field_draft().is_none(), "the dialog closes");
}

/// Phase 127 (127.3): the trailing Click to Add cell opens the add dialog
/// and the submitted field lands in the schema.
#[test]
fn the_click_to_add_cell_adds_a_field() {
    let (app, _tab) = table_app(1);
    let mut harness = harness(app);
    harness.run();

    harness.get_by_label("Click to Add").click();
    harness.run();
    assert!(harness.state().field_draft().is_some());

    harness.state_mut().set_field_draft_name("extra");
    harness.run();
    harness.get_by_label("Add").click();
    harness.run();

    let snapshot = harness.state().snapshot();
    let table = snapshot
        .database
        .as_ref()
        .expect("database")
        .tables
        .iter()
        .find(|table| table.name == "Customers")
        .expect("table");
    assert!(
        table.fields.iter().any(|field| field.name == "extra"),
        "the added field is in the schema: {:?}",
        table.fields.iter().map(|f| &f.name).collect::<Vec<_>>()
    );
}

/// Phase 127 (127.4): a report's bound TextBox offers the Expression
/// Builder; Apply writes the `=expression` back into the control source.
#[test]
fn the_report_expression_button_applies_to_the_control_source() {
    let text_box = ControlDef {
        name: "Total".into(),
        kind: ControlKind::TextBox {
            bound_field: Some("name".into()),
        },
        rect: datacraft_core::canvas::Rect {
            x: 8.0,
            y: 8.0,
            width: 120.0,
            height: 24.0,
        },
        properties: datacraft_core::form::ControlProperties::default(),
    };
    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![FieldDef::new("name", FieldKind::Text { max_len: 50 })],
    )]);
    port.with_row_data(
        "Customers",
        vec![vec![datacraft_core::schema::FieldValue::Text(
            "alpha".to_owned(),
        )]],
    );
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::CreateReport {
        name: "Sheet".into(),
    });
    app.dispatch(Command::SetReportSource {
        report: "Sheet".into(),
        table: "Customers".into(),
    });
    app.dispatch(Command::AddReportControl {
        report: "Sheet".into(),
        control: text_box,
    });
    app.dispatch(Command::OpenObjectInMode {
        object: datacraft_core::ObjectId::new(datacraft_core::ObjectKind::Report, "Sheet"),
        mode: TabMode::Design,
    });
    let tab = app.snapshot().tabs[0].id;
    app.set_report_selection(tab, "Total".into());

    // The designer and the tool window in one harness: the button drives
    // the real report panel, the window renders its Apply.
    let mut harness = Harness::builder().with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, app: &mut App| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            if let Some(tab) = app.snapshot().tabs.first().cloned() {
                datacraft_ui::report_design::report_design_ui(app, &tab, ui);
            }
            datacraft_ui::expression_window::expression_window(app, ui);
        },
        app,
    );
    harness.run();
    harness.get_by_label("Expression…").click();
    harness.run();

    assert!(
        harness.state().snapshot().expression_window_open,
        "the builder opens"
    );
    assert_eq!(
        harness.state().expression_target(),
        Some(&ExpressionTarget::ReportControl {
            report: "Sheet".into(),
            control: "Total".into(),
        }),
        "the builder remembers the control it serves"
    );

    harness
        .get_by_role_and_label(eframe::egui::accesskit::Role::TextInput, "Expression")
        .set_text_value_accesskit("=Upper([name])");
    harness.run();
    // The panel's Apply and the window's Apply share one label; the
    // window renders last, so the last node is the window's button.
    harness
        .get_all_by_label("Apply")
        .last()
        .expect("the builder's Apply")
        .click();
    harness.run();

    let db = harness.state().snapshot().database.clone().expect("open");
    let report = db
        .reports
        .iter()
        .find(|r| r.name == "Sheet")
        .expect("report");
    let source = match &report
        .controls
        .iter()
        .find(|c| c.name == "Total")
        .expect("control")
        .kind
    {
        ControlKind::TextBox { bound_field } => bound_field.clone(),
        other => panic!("expected a text box, got {other:?}"),
    };
    assert_eq!(source.as_deref(), Some("=Upper([name])"));
    assert!(
        harness.state().expression_target().is_none(),
        "Apply forgets the target"
    );
}

/// Phase 127 (127.4): a criteria cell's context menu opens the builder and
/// Apply writes the cell through `SetQbeCell`.
#[test]
fn the_criteria_expression_menu_applies_to_the_qbe_cell() {
    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 50 }),
        ],
    )]);
    port.with_row_data("Customers", Vec::new());
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::CreateQuery { name: "Q".into() });
    for (row, value) in [
        (QbeRow::Table, "Customers"),
        (QbeRow::Field, "name"),
        (QbeRow::Criteria(0), "1"),
    ] {
        app.dispatch(Command::SetQbeCell {
            query: "Q".into(),
            row,
            col: 0,
            value: QbeValue::Text(value.into()),
        });
    }
    app.dispatch(Command::OpenObject(datacraft_core::ObjectId::new(
        datacraft_core::ObjectKind::Query,
        "Q",
    )));

    // The QBE grid names every input (BACKLOG L73), so the default
    // accessibility check runs here too.
    let mut harness = Harness::builder().with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, app: &mut App| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            if let Some(tab) = app.snapshot().tabs.first().cloned() {
                datacraft_ui::qbe::qbe_ui(app, &tab, ui);
            }
            datacraft_ui::expression_window::expression_window(app, ui);
        },
        app,
    );
    harness.run();
    let cell = harness
        .get_all_by_value("1")
        .find(|node| node.accesskit_node().role() == eframe::egui::accesskit::Role::TextInput)
        .expect("the criteria cell");
    cell.click_secondary();
    harness.run();
    harness.get_by_label("Expression…").click();
    harness.run();

    assert!(
        harness.state().snapshot().expression_window_open,
        "the builder opens from the criteria cell"
    );
    assert_eq!(
        harness.state().expression_target(),
        Some(&ExpressionTarget::QbeCriteria {
            query: "Q".into(),
            row: 0,
            column: 0,
        })
    );

    harness
        .get_by_role_and_label(eframe::egui::accesskit::Role::TextInput, "Expression")
        .set_text_value_accesskit("> 5");
    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();

    let db = harness.state().snapshot().database.clone().expect("open");
    let query = db.queries.iter().find(|q| q.name == "Q").expect("query");
    assert_eq!(query.fields[0].criteria[0], "> 5");
    assert!(
        harness.state().expression_target().is_none(),
        "Apply forgets the target"
    );
}

/// Phase 134 (L73): every editable QBE grid input carries its row and
/// one-based column as the accessible name, and the default accessibility
/// check (no bypass) accepts the grid.
#[test]
fn the_qbe_grid_names_every_input() {
    use eframe::egui::accesskit::Role;

    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 50 }),
        ],
    )]);
    port.with_row_data("Customers", Vec::new());
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::CreateQuery { name: "Q".into() });
    for (row, value) in [
        (QbeRow::Table, "Customers"),
        (QbeRow::Field, "name"),
        (QbeRow::Criteria(0), "1"),
    ] {
        app.dispatch(Command::SetQbeCell {
            query: "Q".into(),
            row,
            col: 0,
            value: QbeValue::Text(value.into()),
        });
    }
    app.dispatch(Command::OpenObject(datacraft_core::ObjectId::new(
        datacraft_core::ObjectKind::Query,
        "Q",
    )));

    let mut harness = Harness::builder().with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, app: &mut App| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            if let Some(tab) = app.snapshot().tabs.first().cloned() {
                datacraft_ui::qbe::qbe_ui(app, &tab, ui);
            }
        },
        app,
    );
    harness.run();

    for (role, name) in [
        (Role::TextInput, "Table"),
        (Role::TextInput, "Field, column 1"),
        (Role::ComboBox, "Sort, column 1"),
        (Role::CheckBox, "Show, column 1"),
        (Role::TextInput, "Criteria, column 1"),
        (Role::TextInput, "or, column 1"),
    ] {
        assert!(
            harness.query_by_role_and_label(role, name).is_some(),
            "missing accessible name {name:?}"
        );
    }
}
