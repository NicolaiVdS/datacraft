//! The QBE query window shows its statement (phase 150, step 150.4;
//! item M179).

use datacraft_core::command::Command;
use datacraft_core::port::MockPort;
use datacraft_core::qbe::{QbeRow, QbeValue};
use datacraft_core::schema::{FieldDef, FieldKind, TableDef};
use datacraft_ui::app::App;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;

fn query_app() -> App {
    let table = TableDef::new(
        "Orders",
        vec![
            FieldDef::new(
                "id",
                FieldKind::Number(datacraft_core::schema::NumericKind::LongInteger),
            ),
            FieldDef::new("item", FieldKind::Text { max_len: 30 }),
        ],
    );
    let mut app = App::new(Box::new(MockPort::with_tables(vec![table])));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::CreateQuery {
        name: "Big".into(),
    });
    for (row, col, value) in [
        (QbeRow::Table, 0, QbeValue::Text("Orders".into())),
        (QbeRow::Field, 0, QbeValue::Text("id".into())),
        (QbeRow::Field, 1, QbeValue::Text("item".into())),
        (QbeRow::Criteria(0), 0, QbeValue::Text("= 2".into())),
    ] {
        app.dispatch(Command::SetQbeCell {
            query: "Big".into(),
            row,
            col,
            value,
        });
    }
    app.dispatch(Command::OpenObjectInMode {
        object: datacraft_core::ObjectId::new(datacraft_core::ObjectKind::Query, "Big"),
        mode: datacraft_core::state::TabMode::Design,
    });
    app
}

fn tree_text(harness: &Harness<'static, App>) -> String {
    let mut text = Vec::new();
    for node in harness.root().children_recursive() {
        let node = node.accesskit_node();
        if let Some(label) = node
            .label()
            .as_deref()
            .or(node.value().as_deref())
            .map(str::to_owned)
            && !label.is_empty()
        {
            text.push(label);
        }
    }
    text.join("\n")
}

#[test]
fn the_query_window_renders_the_read_only_statement() {
    let mut harness = Harness::new_ui_state(
        move |ui, app: &mut App| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            let Some(tab) = app.snapshot().tabs.first().cloned() else {
                return;
            };
            datacraft_ui::qbe::qbe_ui(app, &tab, ui);
        },
        query_app(),
    );
    harness.run();
    let text = tree_text(&harness);
    assert!(
        text.contains("SELECT \"id\", \"item\" FROM \"Orders\""),
        "the statement renders: {text}"
    );
    assert!(text.contains("shadow SQL"), "the dialect is named: {text}");
}
