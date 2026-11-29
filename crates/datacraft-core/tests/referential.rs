//! Referential write parity (phase 104, step 104.2, item M137, roadmap
//! §13(a); phase 107, step 107.1, roadmap §13(b)): orphan inserts and
//! updates against declared relationships refuse on Jet exactly where
//! SQLite's engine refuses them, and a journal batch containing an
//! orphan — or a delete/key-change that would orphan child rows without
//! a cascade flag — is refused in preview. The rule lives in one place
//! (core) so the port and the preview share it.

use std::collections::BTreeMap;

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::{MockPort, Relationship};
use datacraft_core::referential::{
    ParentWriteOutcome, delete_outcome, orphan_reason, parent_rows_needed, update_outcome,
};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

fn customers_table() -> TableDef {
    TableDef::new(
        "Customers",
        vec![FieldDef::new(
            "Id",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    )
}

fn orders_table() -> TableDef {
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("CustomerId", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Note", FieldKind::Text { max_len: 50 }),
        ],
    )
}

fn relationship() -> Relationship {
    relationship_with(false, false)
}

fn relationship_with(cascade_delete: bool, cascade_update: bool) -> Relationship {
    Relationship {
        table: "Orders".to_owned(),
        column: "CustomerId".to_owned(),
        related_table: "Customers".to_owned(),
        related_column: "Id".to_owned(),
        cascade_delete,
        cascade_update,
    }
}

fn parents() -> BTreeMap<String, Vec<Vec<FieldValue>>> {
    BTreeMap::from([("customers".to_owned(), vec![vec![FieldValue::Integer(1)]])])
}

#[test]
fn parent_rows_needed_names_the_referenced_tables_once() {
    let needed = parent_rows_needed(&[relationship()], "Orders");
    assert_eq!(needed, ["Customers"]);
    // A relationship of another child table does not concern this check.
    let needed = parent_rows_needed(&[relationship()], "Customers");
    assert!(needed.is_empty());
}

#[test]
fn an_orphan_child_value_names_the_parent_and_the_value() {
    let reason = orphan_reason(
        &[relationship()],
        &orders_table(),
        &[FieldValue::Integer(99), FieldValue::Text("x".into())],
        &parents(),
    )
    .expect("the orphan is refused");
    assert!(reason.contains("Customers"), "{reason}");
    assert!(reason.contains("99"), "{reason}");
    assert!(reason.contains("CustomerId"), "{reason}");
}

#[test]
fn a_valid_child_value_and_a_null_pass() {
    assert!(
        orphan_reason(
            &[relationship()],
            &orders_table(),
            &[FieldValue::Integer(1), FieldValue::Text("x".into())],
            &parents(),
        )
        .is_none(),
        "a referenced value passes"
    );
    assert!(
        orphan_reason(
            &[relationship()],
            &orders_table(),
            &[FieldValue::Null, FieldValue::Text("x".into())],
            &parents(),
        )
        .is_none(),
        "a NULL child value passes (SQL FK semantics)"
    );
}

#[test]
fn the_preview_refuses_a_batch_with_an_orphan() {
    let mut port = MockPort::with_tables(vec![customers_table(), orders_table()]);
    port.with_relationships(vec![relationship()]);
    port.with_row_data("Customers", vec![vec![FieldValue::Integer(1)]]);
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "orders.mock".into(),
        password: None,
        source: None,
    });

    let events = core.dispatch(Command::PreviewWrite {
        table: "Orders".into(),
        ops: vec![datacraft_core::journal::WriteOp::Insert {
            values: vec![FieldValue::Integer(99), FieldValue::Text("x".into())],
        }],
    });
    assert!(
        matches!(&events[0], Event::Failed { reason, .. }
            if reason.contains("Customers") && reason.contains("99")),
        "{events:?}"
    );
    // Nothing is pending — the batch never reached the journal.
    let events = core.dispatch(Command::ApplyWrite { token: 1 });
    assert!(
        matches!(&events[0], Event::Failed { reason, .. }
            if reason.contains("no pending")),
        "{events:?}"
    );
}

// --- §13(b): parent-side delete and key-change outcomes -----------------

fn projected_children(values: &[i64]) -> BTreeMap<String, Vec<Vec<FieldValue>>> {
    BTreeMap::from([(
        "orders".to_owned(),
        values
            .iter()
            .map(|value| vec![FieldValue::Integer(*value)])
            .collect(),
    )])
}

#[test]
fn a_delete_referenced_by_children_without_the_flag_refuses() {
    let outcome = delete_outcome(
        &[relationship_with(false, false)],
        &customers_table(),
        &[FieldValue::Integer(1)],
        &projected_children(&[1]),
    );
    let ParentWriteOutcome::Refused(reason) = outcome else {
        panic!("the delete must refuse: {outcome:?}");
    };
    assert!(reason.contains("Orders"), "{reason}");
    assert!(reason.contains("CustomerId"), "{reason}");
    assert!(reason.contains("1"), "{reason}");
}

#[test]
fn a_delete_with_the_cascade_flag_and_children_cascades() {
    let outcome = delete_outcome(
        &[relationship_with(true, false)],
        &customers_table(),
        &[FieldValue::Integer(1)],
        &projected_children(&[1]),
    );
    assert!(
        matches!(outcome, ParentWriteOutcome::Cascade),
        "{outcome:?}"
    );
}

#[test]
fn a_delete_without_referencing_children_is_plain() {
    let outcome = delete_outcome(
        &[relationship_with(true, false)],
        &customers_table(),
        &[FieldValue::Integer(1)],
        &projected_children(&[9]),
    );
    assert!(matches!(outcome, ParentWriteOutcome::Plain), "{outcome:?}");
}

#[test]
fn a_delete_of_a_null_key_does_not_bind_children() {
    let outcome = delete_outcome(
        &[relationship_with(false, false)],
        &customers_table(),
        &[FieldValue::Null],
        &projected_children(&[1]),
    );
    assert!(matches!(outcome, ParentWriteOutcome::Plain), "{outcome:?}");
}

#[test]
fn a_key_change_orphaning_children_without_the_flag_refuses() {
    let outcome = update_outcome(
        &[relationship_with(false, false)],
        &customers_table(),
        &[FieldValue::Integer(1)],
        &[FieldValue::Integer(9)],
        &projected_children(&[1]),
    );
    let ParentWriteOutcome::Refused(reason) = outcome else {
        panic!("the key change must refuse: {outcome:?}");
    };
    assert!(reason.contains("Orders"), "{reason}");
    assert!(reason.contains("Id"), "{reason}");
}

#[test]
fn a_key_change_with_the_cascade_flag_follows() {
    let outcome = update_outcome(
        &[relationship_with(false, true)],
        &customers_table(),
        &[FieldValue::Integer(1)],
        &[FieldValue::Integer(9)],
        &projected_children(&[1]),
    );
    assert!(
        matches!(outcome, ParentWriteOutcome::Cascade),
        "{outcome:?}"
    );
}

#[test]
fn an_update_without_a_key_change_is_plain_even_with_children() {
    let outcome = update_outcome(
        &[relationship_with(false, false)],
        &customers_table(),
        &[FieldValue::Integer(1)],
        &[FieldValue::Integer(1)],
        &projected_children(&[1]),
    );
    assert!(matches!(outcome, ParentWriteOutcome::Plain), "{outcome:?}");
}

// --- the preview and the undo history follow the same rule ---------------

/// A mock database: one parent row (`Id` 1), one child row referencing it
/// and the declared relationship.
fn mock_core(relationship: Relationship) -> Core {
    let mut port = MockPort::with_tables(vec![customers_table(), orders_table()]);
    port.with_relationships(vec![relationship]);
    port.with_row_data("Customers", vec![vec![FieldValue::Integer(1)]]);
    port.with_row_data("Orders", vec![vec![FieldValue::Integer(1)]]);
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "orders.mock".into(),
        password: None,
        source: None,
    });
    core
}

#[test]
fn the_preview_refuses_a_delete_that_would_orphan_children() {
    let mut core = mock_core(relationship_with(false, false));
    let events = core.dispatch(Command::PreviewWrite {
        table: "Customers".into(),
        ops: vec![datacraft_core::journal::WriteOp::Delete { row: 0 }],
    });
    assert!(
        matches!(&events[0], Event::Failed { reason, .. } if reason.contains("Orders")),
        "{events:?}"
    );
}

#[test]
fn the_preview_allows_a_delete_with_the_cascade_flag() {
    let mut core = mock_core(relationship_with(true, false));
    let events = core.dispatch(Command::PreviewWrite {
        table: "Customers".into(),
        ops: vec![datacraft_core::journal::WriteOp::Delete { row: 0 }],
    });
    assert!(
        matches!(&events[0], Event::WritePreviewed { .. }),
        "{events:?}"
    );
}

#[test]
fn the_preview_refuses_a_key_change_that_would_orphan_children() {
    let mut core = mock_core(relationship_with(false, false));
    let events = core.dispatch(Command::PreviewWrite {
        table: "Customers".into(),
        ops: vec![datacraft_core::journal::WriteOp::Update {
            row: 0,
            values: vec![FieldValue::Integer(9)],
        }],
    });
    assert!(
        matches!(&events[0], Event::Failed { reason, .. } if reason.contains("Orders")),
        "{events:?}"
    );
}

#[test]
fn a_cascading_delete_clears_the_undo_history() {
    // The cascade removes child rows the single-row history entry cannot
    // restore — the history honestly bows out instead of restoring a
    // partial state.
    let mut core = mock_core(relationship_with(true, false));
    let events = core.dispatch(Command::DeleteRow {
        table: "Customers".into(),
        row: 0,
    });
    assert!(matches!(&events[0], Event::RowDeleted { .. }), "{events:?}");
    let events = core.dispatch(Command::Undo);
    assert!(
        matches!(&events[0], Event::Failed { reason, .. } if reason.contains("nothing to undo")),
        "{events:?}"
    );
}

#[test]
fn a_plain_delete_stays_undoable() {
    let mut core = mock_core(relationship_with(false, false));
    // On a real driver this delete is refused; the mock carries no
    // foreign-key engine, so the core contract here is: no cascade
    // detected → the single-row history entry is recorded.
    let events = core.dispatch(Command::DeleteRow {
        table: "Customers".into(),
        row: 0,
    });
    assert!(matches!(&events[0], Event::RowDeleted { .. }), "{events:?}");
    let events = core.dispatch(Command::Undo);
    assert!(matches!(&events[0], Event::Undone { .. }), "{events:?}");
}

#[test]
fn a_cascading_key_update_clears_the_undo_history() {
    let mut core = mock_core(relationship_with(false, true));
    let events = core.dispatch(Command::UpdateRow {
        table: "Customers".into(),
        row: 0,
        values: vec![FieldValue::Integer(9)],
    });
    assert!(matches!(&events[0], Event::RowUpdated { .. }), "{events:?}");
    let events = core.dispatch(Command::Undo);
    assert!(
        matches!(&events[0], Event::Failed { reason, .. } if reason.contains("nothing to undo")),
        "{events:?}"
    );
}
