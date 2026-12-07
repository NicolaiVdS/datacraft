//! Table-design parity (M151, phase 130): the grid creates a field with a
//! chosen kind and the property sheet edits the field's properties in one
//! apply. Assertions stay on the table definition in the snapshot.

use datacraft_core::command::Command;
use datacraft_core::port::MockPort;
use datacraft_core::schema::{FieldDef, FieldKind, IndexMode, NumericKind, TableDef};
use datacraft_core::snapshot::{FieldSnapshot, TabSnapshot};
use datacraft_ui::app::App;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

/// Semantic tree dump: role + label + value of every labelled node.
fn tree_dump<State>(harness: &Harness<'_, State>) -> String {
    let mut lines = Vec::new();
    for node in harness.root().children_recursive() {
        let node = node.accesskit_node();
        let label = node.label().as_deref().map(str::to_owned);
        let value = node.value().as_deref().map(str::to_owned);
        let text = label.or(value).unwrap_or_default();
        if !text.is_empty() {
            lines.push(format!("{:?}|{text}", node.role()));
        }
    }
    lines.join("\n")
}

fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("Id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Name", FieldKind::Text { max_len: 50 }),
        ],
    )
}

fn design_app() -> (App, TabSnapshot) {
    let mut app = App::new(Box::new(MockPort::with_tables(vec![customers()])));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::OpenObjectInMode {
        object: datacraft_core::ObjectId::new(datacraft_core::ObjectKind::Table, "Customers"),
        mode: datacraft_core::state::TabMode::Design,
    });
    let tab = app.snapshot().tabs[0].clone();
    (app, tab)
}

fn design_harness(app: App, tab: TabSnapshot) -> Harness<'static, (App, TabSnapshot)> {
    let mut harness = Harness::new_ui_state(
        move |ui, (app, tab)| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            datacraft_ui::design::design_ui(app, tab, ui);
        },
        (app, tab),
    );
    harness.set_size(eframe::egui::vec2(900.0, 1600.0));
    harness
}

fn fields(harness: &Harness<'static, (App, TabSnapshot)>) -> Vec<FieldSnapshot> {
    harness
        .state()
        .0
        .snapshot()
        .database
        .as_ref()
        .expect("database")
        .tables[0]
        .fields
        .clone()
}

/// A table field by name from the snapshot.
fn field(harness: &Harness<'static, (App, TabSnapshot)>, name: &str) -> FieldSnapshot {
    fields(harness)
        .into_iter()
        .find(|field| field.name == name)
        .unwrap_or_else(|| panic!("field {name:?} exists"))
}

#[test]
fn a_new_field_can_be_created_as_a_number() {
    let (app, tab) = design_app();
    let mut harness = design_harness(app, tab);
    harness.run();

    let combo = harness.get_by_role_and_label(Role::ComboBox, "Data Type");
    combo.click();
    harness.run();
    harness.get_by_label("Number").click();
    harness.run();

    harness
        .get_by_role_and_label(Role::TextInput, "New field")
        .set_text_value_accesskit("Price");
    harness.run();
    harness.get_by_label("Add Field").click();
    harness.run();

    let price = field(&harness, "Price");
    assert_eq!(
        price.kind,
        FieldKind::Number(NumericKind::LongInteger),
        "the picker's kind reached AddField"
    );
}

#[test]
fn the_property_sheet_applies_caption_required_and_index() {
    let (app, tab) = design_app();
    let mut harness = design_harness(app, tab);
    harness.run();

    // Select the field whose properties we edit.
    harness.get_by_label("Name").click();
    harness.run();

    harness
        .get_by_role_and_label(Role::TextInput, "Caption")
        .set_text_value_accesskit("Customer name");
    harness.run();
    harness.get_by_label("Required").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Indexed")
        .click();
    harness.run();
    harness.get_by_label("Yes (No Duplicates)").click();
    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();

    let name = field(&harness, "Name");
    assert_eq!(name.properties.caption.as_deref(), Some("Customer name"));
    assert!(name.properties.required, "Required reached the definition");
    assert_eq!(
        name.properties.indexed,
        IndexMode::NoDuplicates,
        "the index state reached the definition"
    );
}

/// The primary key picker toggles columns through one command each and the
/// snapshot carries the result (H71, phase 150 step 150.2).
#[test]
fn the_primary_key_picker_toggles_the_table_key() {
    let (app, tab) = design_app();
    let mut harness = design_harness(app, tab);
    harness.run();

    harness.get_by_label("Primary Key Id").click();
    harness.run();
    let table = harness
        .state()
        .0
        .snapshot()
        .database
        .as_ref()
        .expect("database")
        .tables[0]
        .clone();
    assert_eq!(table.primary_key, ["Id"]);
    assert!(
        table.fields[0].properties.required,
        "the key column turns required"
    );

    harness.get_by_label("Primary Key Name").click();
    harness.run();
    let table = harness
        .state()
        .0
        .snapshot()
        .database
        .as_ref()
        .expect("database")
        .tables[0]
        .clone();
    assert_eq!(table.primary_key, ["Id", "Name"]);

    harness.get_by_label("Primary Key Name").click();
    harness.run();
    let table = harness
        .state()
        .0
        .snapshot()
        .database
        .as_ref()
        .expect("database")
        .tables[0]
        .clone();
    assert_eq!(table.primary_key, ["Id"]);
}

/// The design grid's semantic tree is the committed layout snapshot.
#[test]
fn the_table_design_tree_matches_the_layout_snapshot() {
    let (app, tab) = design_app();
    let mut harness = design_harness(app, tab);
    harness.run();
    insta::assert_snapshot!("table_design", tree_dump(&harness));
}
