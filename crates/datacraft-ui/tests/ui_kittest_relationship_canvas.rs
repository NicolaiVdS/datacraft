//! The editable relationship canvas (phase 128, L65): the boxes name
//! fields with PK/FK markers and a drag persists the table position.

use datacraft_core::command::Command;
use datacraft_core::port::{MockPort, Relationship};
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind, TableDef};
use datacraft_ui::app::App;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 50 }),
        ],
    )
}

fn orders() -> TableDef {
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("customer_id", FieldKind::Number(NumericKind::LongInteger)),
        ],
    )
}

fn relationship() -> Relationship {
    Relationship {
        table: "Customers".into(),
        column: "id".into(),
        related_table: "Orders".into(),
        related_column: "customer_id".into(),
        cascade_delete: false,
        cascade_update: false,
    }
}

fn app() -> App {
    let mut port = MockPort::with_tables(vec![customers(), orders()]);
    port.with_relationships(vec![relationship()]);
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::ToggleRelationshipMapper);
    app
}

fn harness(app: App) -> Harness<'static, App> {
    let mut harness = Harness::new_ui_state(
        move |ui, app| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            datacraft_ui::relationships::mapper_window(app, ui);
        },
        app,
    );
    harness.set_size(eframe::egui::vec2(900.0, 700.0));
    harness
}

fn labels(harness: &Harness<'static, App>) -> String {
    let mut out = String::new();
    for node in harness.root().children_recursive() {
        if let Some(label) = node.accesskit_node().label() {
            out.push_str(&label);
            out.push('|');
        }
    }
    out
}

fn customers_box(harness: &mut Harness<'static, App>) -> egui::Rect {
    let node = harness
        .root()
        .children_recursive()
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with("Customers:"))
        })
        .expect("the Customers box");
    node.rect()
}

#[test]
fn the_boxes_name_fields_and_key_markers() {
    let mut harness = harness(app());
    harness.run();
    let dump = labels(&harness);
    assert!(dump.contains("Customers:"), "{dump}");
    assert!(
        dump.contains("FK id"),
        "the child key marker renders: {dump}"
    );
    assert!(
        dump.contains("PK customer_id"),
        "the parent key marker renders: {dump}"
    );
}

#[test]
fn dragging_a_box_persists_its_position() {
    let mut harness = harness(app());
    harness.run();
    let rect = customers_box(&mut harness);
    let center = rect.center();
    let end = center + egui::vec2(60.0, 40.0);
    harness.hover_at(center);
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    harness.event(press(center, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(end));
    harness.run();
    harness.event(press(end, false));
    harness.run();

    let positions = harness.state().relationship_positions("shop.mdb");
    let (x, y) = positions
        .get("Customers")
        .copied()
        .expect("the drag persisted the Customers position");
    assert!(x > 0.0, "the box moved right: {x}");
    assert!(y > 0.0, "the box moved down: {y}");
}

#[test]
fn selecting_a_box_prefills_the_create_form() {
    let mut harness = harness(app());
    harness.run();
    let center = customers_box(&mut harness).center();
    harness.hover_at(center);
    let press = |pressed| egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    harness.event(press(true));
    harness.run();
    harness.event(press(false));
    harness.run();
    harness.get_by_label("New Relationship").click();
    harness.run();
    let referencing =
        harness.get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Referencing table");
    assert_eq!(
        referencing.accesskit_node().value().as_deref(),
        Some("Customers"),
        "the selected box is the child side"
    );
}

#[test]
fn an_edge_context_menu_deletes_the_relationship() {
    let mut harness = harness(app());
    harness.run();
    let edge = harness
        .get_all_by_label("Delete relationship")
        .next()
        .expect("the edge hit area");
    let pos = edge.rect().center();
    harness.hover_at(pos);
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    harness.event(press(true));
    harness.run();
    harness.event(press(false));
    harness.run();
    let item = harness
        .get_all_by_label("Delete relationship")
        .find(|node| node.rect().center() != pos)
        .expect("the delete menu entry");
    item.click();
    harness.run();

    let snapshot = harness.state().snapshot();
    assert!(
        snapshot
            .database
            .as_ref()
            .expect("database")
            .relationships
            .is_empty(),
        "the edge's delete dispatched the existing command"
    );
}

/// The canvas tree is the committed semantic snapshot (phase 138, T13).
#[test]
fn the_canvas_tree_matches_the_layout_snapshot() {
    let mut harness = harness(app());
    harness.run();
    insta::assert_snapshot!("relationship_canvas", labels(&harness));
}
