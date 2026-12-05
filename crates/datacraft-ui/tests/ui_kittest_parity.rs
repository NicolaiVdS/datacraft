//! Phase 127 (127.2): the Access parity shortcuts through the real shell.
//!
//! F11 toggles the navigation pane; Ctrl+N and Ctrl+O land on the
//! backstage New and Open pages. Assertions stay on the app state
//! (`UiStateSnapshot` / the backstage page), never on pixels.

use datacraft_core::command::Command;
use datacraft_core::ids::TabId;
use datacraft_core::port::MockPort;
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind, TableDef};
use datacraft_ui::app::App;
use datacraft_ui::backstage::BackstagePage;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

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
    Harness::new_ui_state(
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

    assert_eq!(harness.state().active_ribbon_tab, "file");
    assert_eq!(harness.state().backstage_page, BackstagePage::New);
}

#[test]
fn ctrl_o_opens_the_open_backstage_page() {
    let mut harness = harness(app());
    harness.key_down_modifiers(egui::Modifiers::COMMAND, egui::Key::O);
    harness.run();

    assert_eq!(harness.state().active_ribbon_tab, "file");
    assert_eq!(harness.state().backstage_page, BackstagePage::Open);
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
