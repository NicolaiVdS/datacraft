//! Query-sourced form runtime (phase 150, step 150.3; item M177).
//!
//! A form whose record source is a QBE query renders the query's rows,
//! names its read-only nature and never offers a write path.

use datacraft_core::command::Command;
use datacraft_core::form::{ControlDef, ControlKind};
use datacraft_core::port::MockPort;
use datacraft_core::qbe::{QbeRow, QbeValue};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_ui::app::App;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;

fn query_form_app() -> App {
    let table = TableDef::new(
        "Orders",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("item", FieldKind::Text { max_len: 40 }),
        ],
    );
    let mut port = MockPort::with_tables(vec![table]);
    port.with_row_data(
        "Orders",
        vec![
            vec![FieldValue::Integer(1), FieldValue::Text("frame".into())],
            vec![FieldValue::Integer(2), FieldValue::Text("wheel".into())],
        ],
    );
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::CreateQuery {
        name: "BigOrders".into(),
    });
    for (row, value) in [
        (QbeRow::Table, "Orders"),
        (QbeRow::Field, "id"),
    ] {
        app.dispatch(Command::SetQbeCell {
            query: "BigOrders".into(),
            row,
            col: 0,
            value: QbeValue::Text(value.into()),
        });
    }
    app.dispatch(Command::SetQbeCell {
        query: "BigOrders".into(),
        row: QbeRow::Field,
        col: 1,
        value: QbeValue::Text("item".into()),
    });
    app.dispatch(Command::CreateForm {
        name: "Form1".into(),
    });
    app.dispatch(Command::SetFormSource {
        form: "Form1".into(),
        table: "BigOrders".into(),
    });
    app.dispatch(Command::AddFormControl {
        form: "Form1".into(),
        control: ControlDef {
            name: "ItemBox".into(),
            kind: ControlKind::TextBox {
                bound_field: Some("item".into()),
            },
            rect: datacraft_core::canvas::Rect {
                x: 64.0,
                y: 64.0,
                width: 160.0,
                height: 24.0,
            },
            properties: datacraft_core::form::ControlProperties::default(),
        },
    });
    app.dispatch(Command::OpenObject(datacraft_core::ObjectId::new(
        datacraft_core::ObjectKind::Form,
        "Form1",
    )));
    app
}

fn tree_text(harness: &Harness<'static, App>) -> String {
    let mut lines = Vec::new();
    for node in harness.root().children_recursive() {
        let node = node.accesskit_node();
        if let Some(text) = node
            .label()
            .as_deref()
            .or(node.value().as_deref())
            .map(str::to_owned)
            && !text.is_empty()
        {
            lines.push(text);
        }
    }
    lines.join("\n")
}

#[test]
fn the_form_shows_the_query_rows_and_names_the_read_only_source() {
    let mut harness = Harness::new_ui_state(
        move |ui, app: &mut App| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            let Some(tab) = app.snapshot().tabs.first().cloned() else {
                return;
            };
            datacraft_ui::form_runtime::form_runtime_ui(app, &tab, ui);
        },
        query_form_app(),
    );
    harness.run();
    let text = tree_text(&harness);
    assert!(
        text.contains("Query-sourced forms are read-only."),
        "the runtime names the read-only source: {text}"
    );
    assert!(
        text.contains("frame"),
        "the query's first row renders through the bound control: {text}"
    );
}
