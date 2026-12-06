//! The conversion surfaces (phase 109, step 109.3): the Save page offers
//! converting the open database into the other family — one
//! `ConvertDatabase` command per click, the source family decides the
//! target, out-of-scope families render the localized reason — and the
//! new-database template flow picks the target family from data
//! (`TemplateSummary::formats`). RED state: the affordances do not exist
//! yet — the suite fails until they land.

use datacraft_core::command::Command;
use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, MockPort};
use datacraft_ui::app::App;
use datacraft_ui::backstage::BackstagePage;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn customers() -> datacraft_core::schema::TableDef {
    datacraft_core::schema::TableDef::new(
        "Customers",
        vec![datacraft_core::schema::FieldDef::new(
            "id",
            datacraft_core::schema::FieldKind::Number(
                datacraft_core::schema::NumericKind::LongInteger,
            ),
        )],
    )
}

fn jet_app() -> App {
    let mut port = MockPort::with_tables(vec![customers()]);
    port.with_row_data(
        "Customers",
        vec![vec![
            datacraft_core::schema::FieldValue::Integer(1),
            datacraft_core::schema::FieldValue::Text("alpha".to_owned()),
        ]],
    );
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app
}

fn save_harness(app: App) -> Harness<'static, App> {
    let mut app = app;
    app.shell.backstage_page = BackstagePage::Save;
    app.shell.active_ribbon_tab = "file";
    Harness::new_ui_state(
        move |ui, app| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            app.poll_dialogs();
            datacraft_ui::busy::busy_frame(app, ui);
            datacraft_ui::backstage::backstage_ui(app, ui);
        },
        app,
    )
}

fn backstage_flow_harness(app: App) -> Harness<'static, App> {
    Harness::new_ui_state(
        move |ui, app| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            app.poll_dialogs();
            datacraft_ui::busy::busy_frame(app, ui);
            datacraft_ui::backstage::backstage_ui(app, ui);
        },
        app,
    )
}

fn tree_dump(harness: &Harness<'static, App>) -> String {
    let mut lines = Vec::new();
    for node in harness.root().children_recursive() {
        let node = node.accesskit_node();
        let label = node.label().unwrap_or_default();
        let value = node.value().unwrap_or_default();
        if label.is_empty() && value.is_empty() {
            continue;
        }
        lines.push(format!("{:?}|{label}|{value}", node.role()));
    }
    lines.join("\n")
}

/// A Jet4 source offers exactly one target: SQLite. The section names
/// itself and the target (the same-format alternative is Save a Copy).
#[test]
fn the_save_page_offers_converting_to_the_other_family() {
    let mut app = jet_app();
    app.shell.backstage_page = BackstagePage::Save;
    app.shell.active_ribbon_tab = "file";
    let mut harness = save_harness(app);
    harness.run();
    let dump = tree_dump(&harness);
    assert!(
        dump.contains("Convert Database"),
        "the conversion section names itself:\n{dump}"
    );
    assert!(
        dump.contains("Convert to SQLite (.sqlite)"),
        "a Jet4 source targets SQLite:\n{dump}"
    );
}

/// A source family outside the conversion scope (roadmap §19 stage 3)
/// renders the localized reason instead of a dead button (LESSONS #29).
#[test]
fn an_out_of_scope_source_renders_the_conversion_reason() {
    let mut port = MockPort::with_tables(vec![customers()]);
    port.with_reported_format(DatabaseFormat::Csv);
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "sheets.csv".into(),
        password: None,
        source: None,
    });
    app.shell.backstage_page = BackstagePage::Save;
    app.shell.active_ribbon_tab = "file";
    let mut harness = save_harness(app);
    harness.run();
    let dump = tree_dump(&harness);
    assert!(
        dump.contains("Conversion covers Jet4/ACE and SQLite sources"),
        "the scope notice renders for a CSV source:\n{dump}"
    );
}

/// Clicking the affordance dispatches one ConvertDatabase against the
/// real composite: the source stays open and untouched, the target
/// exists and reopens as SQLite.
#[test]
fn converting_from_the_save_page_writes_a_real_sqlite_file() {
    let dir = std::env::temp_dir().join(format!("datacraft-ui-convert-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch dir creates");
    let source = dir.join("shop.mdb");
    let target = dir.join("shop.sqlite");

    let mut core = datacraft_core::core::Core::new(Box::new(
        datacraft_storage::detecting::DetectingPort::new(),
    ));
    core.dispatch(Command::CreateDatabase {
        path: source.clone(),
        format: DatabaseFormat::Jet4,
    });
    let mut app = App::new(Box::new(datacraft_storage::detecting::DetectingPort::new()));
    app.dispatch(Command::OpenDatabase {
        path: source.to_string_lossy().into_owned().into(),
        password: None,
        source: None,
    });
    app.shell.backstage_page = BackstagePage::Save;
    app.shell.active_ribbon_tab = "file";
    app.shell.convert_path = target.to_string_lossy().into_owned();
    let mut harness = save_harness(app);
    harness.get_by_label("Convert to SQLite (.sqlite)").click();
    harness.run_steps(6);

    let database = harness
        .state()
        .snapshot()
        .database
        .as_ref()
        .expect("the source stays open");
    assert_eq!(database.format.to_string(), "Jet4", "the source stays open");
    assert!(target.exists(), "the converted file exists");
    let mut reopened = datacraft_storage::detecting::DetectingPort::new();
    reopened
        .open(&target, None)
        .expect("the converted file reopens");
    assert_eq!(reopened.driver_id().as_str(), "sqlite");
    reopened.close();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The template flow picks the target family from the registry data:
/// Contacts + SQLite materializes a real SQLite contacts file.
#[test]
fn the_template_flow_materializes_the_chosen_family() {
    let path = std::env::temp_dir().join(format!(
        "datacraft-kittest-{}-contacts-template.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut app = App::new(Box::new(datacraft_storage::detecting::DetectingPort::new()));
    app.shell.new_database.path = path.to_string_lossy().into_owned();
    let mut harness = backstage_flow_harness(app);

    harness.get_by_label("New").click();
    harness.run();
    // The card's label is the full caption (title + table count).
    harness.get_by_label("Contacts — 1 tables").click();
    harness.run();
    let dump = tree_dump(&harness);
    assert!(
        dump.contains("SQLite (.sqlite)"),
        "the template location step offers the family choice:\n{dump}"
    );
    harness.get_by_label("SQLite (.sqlite)").click();
    harness.run();
    harness.get_by_label("Create Database").click();
    harness.run_steps(10);

    let database = harness
        .state()
        .snapshot()
        .database
        .as_ref()
        .expect("the materialized database opens");
    assert_eq!(
        database.format.to_string(),
        "SQLite",
        "the chosen family materialized"
    );
    assert!(
        database.tables.iter().any(|table| table.name == "Contacts"),
        "the template's tables moved"
    );
    let _ = std::fs::remove_file(&path);
}
