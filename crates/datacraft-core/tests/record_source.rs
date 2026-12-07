//! Query record sources for forms and reports (phase 150, step 150.3;
//! item M177).
//!
//! A sidecar QBE query resolves as a record source: the binding whitelist
//! and the designer's field list derive from its projected columns, the
//! runtime reads its rows through the query engine, and every write to the
//! query source refuses with a precise read-only reason.

use std::path::PathBuf;

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::MockPort;
use datacraft_core::qbe::{QbeRow, QbeValue};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

fn core() -> Core {
    let table = TableDef::new(
        "Orders",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("item", FieldKind::Text { max_len: 40 }),
        ],
    );
    let mut core = Core::new(Box::new(MockPort::with_tables(vec![table])));
    core.dispatch(Command::OpenDatabase {
        path: PathBuf::from("shop.mdb"),
        password: None,
        source: None,
    });
    for (id, item) in [(1, "frame"), (2, "wheel"), (3, "chain")] {
        let events = core.dispatch(Command::InsertRow {
            table: "Orders".into(),
            values: vec![
                FieldValue::Integer(id),
                FieldValue::Text(item.to_owned()),
            ],
        });
        assert!(!has_failure(&events), "{events:?}");
    }
    // A QBE query projecting id + item over Orders.
    core.dispatch(Command::CreateQuery {
        name: "BigOrders".into(),
    });
    for (row, value) in [(QbeRow::Table, "Orders"), (QbeRow::Field, "id")] {
        let events = core.dispatch(Command::SetQbeCell {
            query: "BigOrders".into(),
            row,
            col: 0,
            value: QbeValue::Text(value.to_owned()),
        });
        assert!(!has_failure(&events), "{events:?}");
    }
    core
}

fn has_failure(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::Failed { .. }))
}

fn failure_reason(events: &[Event]) -> String {
    match events {
        [Event::Failed { reason, .. }] => reason.clone(),
        other => panic!("expected a single failure, got {other:?}"),
    }
}

fn seeded() -> Core {
    let mut core = core();
    // The loop above only appended one field (col 0 is replaced by the
    // second SetQbeCell); set the second projection explicitly.
    let events = core.dispatch(Command::SetQbeCell {
        query: "BigOrders".into(),
        row: QbeRow::Field,
        col: 1,
        value: QbeValue::Text("item".into()),
    });
    assert!(!has_failure(&events), "{events:?}");
    core
}

#[test]
fn a_qbe_query_resolves_as_record_source_and_its_rows_are_readable() {
    let mut core = seeded();
    let definition = core
        .record_source_definition("BigOrders")
        .expect("a query resolves as a record source");
    assert_eq!(
        definition
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "item"]
    );
    assert!(core.record_source_read_only("BigOrders"));
    assert!(!core.record_source_read_only("Orders"));
    let rows = core
        .record_source_rows("BigOrders")
        .expect("query rows execute through the query engine");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][1], FieldValue::Text("frame".into()));

    let events = core.dispatch(Command::CreateForm {
        name: "OrdersForm".into(),
    });
    assert!(!has_failure(&events), "{events:?}");
    let events = core.dispatch(Command::SetFormSource {
        form: "OrdersForm".into(),
        table: "bigorders".into(),
    });
    assert!(!has_failure(&events), "{events:?}");
    let events = core.dispatch(Command::AddFormField {
        form: "OrdersForm".into(),
        field: "item".into(),
    });
    assert!(!has_failure(&events), "{events:?}");

    // An unknown field answers precisely against the query's columns.
    let reason = failure_reason(&core.dispatch(Command::AddFormField {
        form: "OrdersForm".into(),
        field: "missing".into(),
    }));
    assert!(reason.contains("missing"), "{reason}");
}

#[test]
fn a_query_sourced_form_refuses_writes_with_a_precise_reason() {
    let mut core = seeded();
    core.dispatch(Command::CreateForm {
        name: "OrdersForm".into(),
    });
    core.dispatch(Command::SetFormSource {
        form: "OrdersForm".into(),
        table: "BigOrders".into(),
    });
    let reason = failure_reason(&core.dispatch(Command::UpdateRow {
        table: "BigOrders".into(),
        row: 0,
        values: vec![
            FieldValue::Integer(1),
            FieldValue::Text("edited".into()),
        ],
    }));
    assert!(
        reason.contains("query") && reason.to_lowercase().contains("read-only"),
        "{reason}"
    );
    let reason = failure_reason(&core.dispatch(Command::InsertRow {
        table: "BigOrders".into(),
        values: vec![FieldValue::Integer(9), FieldValue::Text("new".into())],
    }));
    assert!(reason.to_lowercase().contains("read-only"), "{reason}");
    let reason = failure_reason(&core.dispatch(Command::DeleteRow {
        table: "BigOrders".into(),
        row: 0,
    }));
    assert!(reason.to_lowercase().contains("read-only"), "{reason}");
}

#[test]
fn a_report_over_a_query_binds_grouping_and_previews_the_query_rows() {
    let mut core = seeded();
    let events = core.dispatch(Command::CreateReport {
        name: "OrderList".into(),
    });
    assert!(!has_failure(&events), "{events:?}");
    let events = core.dispatch(Command::SetReportSource {
        report: "OrderList".into(),
        table: "BigOrders".into(),
    });
    assert!(!has_failure(&events), "{events:?}");
    let events = core.dispatch(Command::AddReportField {
        report: "OrderList".into(),
        field: "item".into(),
    });
    assert!(!has_failure(&events), "{events:?}");
    let events = core.dispatch(Command::SetReportGrouping {
        report: "OrderList".into(),
        group_by: Some("id".into()),
    });
    assert!(!has_failure(&events), "{events:?}");
    let pages = core.report_preview("OrderList").expect("query preview");
    assert!(!pages.is_empty(), "the query rows paginate");
}
