//! The datasheet header's plain click cycles the sort (M150, phase 129).
//!
//! The header is painted; its AccessKit `ColumnHeader` node gives the
//! click target. One click is exactly one `SetTableSort`; the cycle is
//! Ascending -> Descending -> clear.

use datacraft_core::command::Command;
use datacraft_core::port::MockPort;
use datacraft_core::qbe::SortOrder;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_ui::app::App;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("Id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Name", FieldKind::Text { max_len: 50 }),
        ],
    )
}

fn app_with_rows() -> App {
    let mut port = MockPort::with_tables(vec![customers()]);
    port.with_row_data(
        "Customers",
        vec![
            vec![FieldValue::Integer(1), FieldValue::Text("Lena".into())],
            vec![FieldValue::Integer(2), FieldValue::Text("Mara".into())],
            vec![FieldValue::Integer(3), FieldValue::Text("Tom".into())],
        ],
    );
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
    app
}

fn datasheet_harness(app: App) -> Harness<'static, App> {
    Harness::new_ui_state(
        move |ui, app| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            let Some(tab) = app.snapshot().tabs.first().cloned() else {
                return;
            };
            datacraft_ui::datasheet::datasheet_ui(app, &tab, ui);
        },
        app,
    )
}

fn click_at(harness: &mut Harness<'static, App>, pos: egui::Pos2) {
    harness.hover_at(pos);
    let event = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    harness.event(event(true));
    harness.run();
    harness.event(event(false));
    harness.run();
}

fn header_center(harness: &mut Harness<'static, App>) -> egui::Pos2 {
    let header = harness
        .get_all_by_label("Id")
        .find(|node| format!("{:?}", node.accesskit_node().role()) == "ColumnHeader")
        .expect("the Id column header");
    header.rect().center()
}

fn sort_state(harness: &Harness<'static, App>) -> (Option<String>, Option<SortOrder>) {
    let tab = &harness.state().snapshot().tabs[0];
    (tab.sort_field.clone(), tab.sort_order)
}

#[test]
fn a_plain_header_click_cycles_ascending_descending_and_clear() {
    let mut harness = datasheet_harness(app_with_rows());
    harness.run();
    let target = header_center(&mut harness);

    click_at(&mut harness, target);
    assert_eq!(
        sort_state(&harness),
        (Some("Id".to_owned()), Some(SortOrder::Ascending)),
        "the first click sorts ascending"
    );

    click_at(&mut harness, target);
    assert_eq!(
        sort_state(&harness),
        (Some("Id".to_owned()), Some(SortOrder::Descending)),
        "the second click sorts descending"
    );

    click_at(&mut harness, target);
    assert_eq!(
        sort_state(&harness),
        (None, None),
        "the third click clears the sort"
    );
}
