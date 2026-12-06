//! Jet cascade writes (phase 107, step 107.1; roadmap §13(b)): the
//! `MSysRelationships` `grbit` flags decide whether a parent-row delete
//! or parent-key update follows into the referencing child rows or
//! refuses precisely. A parent delete without the flag and without
//! children stays a plain delete; a refusal never writes a byte.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, Relationship, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-jet-cascade-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn parent_table() -> TableDef {
    TableDef::new(
        "Customers",
        vec![FieldDef::new(
            "Id",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    )
}

fn child_table() -> TableDef {
    // `OrderId` is the referenced column of the deeper chain relationship
    // (Lines → Orders) in the transitive test.
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("CustomerId", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Note", FieldKind::Text { max_len: 50 }),
            FieldDef::new("OrderId", FieldKind::Number(NumericKind::LongInteger)),
        ],
    )
}

fn deep_table() -> TableDef {
    TableDef::new(
        "Lines",
        vec![FieldDef::new(
            "OrderId",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    )
}

fn relationship(cascade_delete: bool, cascade_update: bool) -> Relationship {
    Relationship {
        table: "Orders".to_owned(),
        column: "CustomerId".to_owned(),
        related_table: "Customers".to_owned(),
        related_column: "Id".to_owned(),
        cascade_delete,
        cascade_update,
    }
}

fn chain_relationships() -> Vec<Relationship> {
    vec![
        Relationship {
            table: "Orders".to_owned(),
            column: "CustomerId".to_owned(),
            related_table: "Customers".to_owned(),
            related_column: "Id".to_owned(),
            cascade_delete: true,
            cascade_update: true,
        },
        Relationship {
            table: "Lines".to_owned(),
            column: "OrderId".to_owned(),
            related_table: "Orders".to_owned(),
            related_column: "OrderId".to_owned(),
            cascade_delete: true,
            cascade_update: true,
        },
    ]
}

/// A fresh database with both tables, one parent row (`Id` 1) and the
/// declared relationship carrying the given cascade flags.
fn opened(cascade_delete: bool, cascade_update: bool) -> (Scratch, Jet4Port) {
    let file = Scratch(scratch_path("db"));
    let mut port = Jet4Port::new();
    port.create_database(&file.0, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(&file.0, None).expect("open the scratch database");
    port.create_table(&parent_table())
        .expect("create the parent table");
    port.create_table(&child_table())
        .expect("create the child table");
    port.insert_row("Customers", &[FieldValue::Integer(1)])
        .expect("seed the parent row");
    port.insert_row(
        "Orders",
        &[
            FieldValue::Integer(1),
            FieldValue::Text("x".into()),
            FieldValue::Integer(1),
        ],
    )
    .expect("seed the child row");
    port.create_relationship(&relationship(cascade_delete, cascade_update))
        .expect("declare the relationship");
    (file, port)
}

fn count(port: &Jet4Port, table: &str) -> usize {
    port.read_rows(
        table,
        RowRange {
            start: 0,
            len: 1000,
        },
    )
    .expect("read the table")
    .len()
}

#[test]
fn the_cascade_flags_round_trip_through_grbit() {
    let (file, port) = opened(true, true);
    let relationships = port.relationships().expect("read the relationships");
    assert_eq!(relationships.len(), 1, "{relationships:?}");
    assert!(
        relationships[0].cascade_delete,
        "the delete flag decodes from grbit"
    );
    assert!(
        relationships[0].cascade_update,
        "the update flag decodes from grbit"
    );
    // Persisted: a fresh session decodes the same flags.
    let path = file.0.clone();
    drop(port);
    let mut port = Jet4Port::new();
    port.open(&path, None).expect("reopen");
    let relationships = port.relationships().expect("read the relationships");
    assert!(
        relationships[0].cascade_delete && relationships[0].cascade_update,
        "{relationships:?}"
    );
    // The constraint group carries the same flags (step 107.2 reads them).
    let groups = port
        .relationship_groups()
        .expect("read the constraint groups");
    assert!(
        groups[0].cascade_delete && groups[0].cascade_update,
        "{groups:?}"
    );
}

#[test]
fn a_relationship_without_flags_decodes_as_false() {
    let (_file, port) = opened(false, false);
    let relationships = port.relationships().expect("read the relationships");
    assert!(
        !relationships[0].cascade_delete && !relationships[0].cascade_update,
        "{relationships:?}"
    );
}

#[test]
fn a_cascading_parent_delete_removes_the_child_rows_and_persists() {
    let (file, mut port) = opened(true, false);
    port.delete_row("Customers", 0)
        .expect("the cascading delete succeeds");
    assert_eq!(count(&port, "Customers"), 0, "the parent row is gone");
    assert_eq!(count(&port, "Orders"), 0, "the child rows followed");
    // Persisted across reopen.
    let path = file.0.clone();
    drop(port);
    let mut port = Jet4Port::new();
    port.open(&path, None).expect("reopen");
    assert_eq!(count(&port, "Orders"), 0, "the cascade persisted");
}

#[test]
fn a_parent_delete_with_children_and_no_flag_refuses_and_writes_nothing() {
    let (_file, mut port) = opened(false, false);
    let error = port
        .delete_row("Customers", 0)
        .expect_err("the delete must refuse");
    let detail = error.to_string();
    assert!(detail.contains("Orders"), "{detail}");
    assert!(detail.contains("CustomerId"), "{detail}");
    assert!(detail.contains("1"), "{detail}");
    // Nothing was written.
    assert_eq!(count(&port, "Customers"), 1, "the parent row survived");
    assert_eq!(count(&port, "Orders"), 1, "the child row survived");
}

#[test]
fn a_parent_delete_without_children_stays_a_plain_delete() {
    let (_file, mut port) = opened(false, false);
    port.insert_row("Customers", &[FieldValue::Integer(2)])
        .expect("seed a second parent row");
    port.delete_row("Customers", 1)
        .expect("a delete without referencing children succeeds");
    assert_eq!(count(&port, "Customers"), 1, "only the target row went");
    assert_eq!(count(&port, "Orders"), 1, "the child row is untouched");
}

#[test]
fn a_cascading_delete_is_transitive_through_a_chain() {
    let file = Scratch(scratch_path("chain"));
    let mut port = Jet4Port::new();
    port.create_database(&file.0, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(&file.0, None).expect("open");
    for table in [parent_table(), child_table(), deep_table()] {
        port.create_table(&table).expect("create the table");
    }
    port.insert_row("Customers", &[FieldValue::Integer(1)])
        .expect("seed the parent");
    port.insert_row(
        "Orders",
        &[
            FieldValue::Integer(1),
            FieldValue::Text("o".into()),
            FieldValue::Integer(1),
        ],
    )
    .expect("seed the middle row");
    port.insert_row("Lines", &[FieldValue::Integer(1)])
        .expect("seed the deep row");
    for relationship in chain_relationships() {
        port.create_relationship(&relationship)
            .expect("declare the chain relationship");
    }
    port.delete_row("Customers", 0)
        .expect("the chain delete cascades");
    assert_eq!(count(&port, "Orders"), 0, "the middle level followed");
    assert_eq!(count(&port, "Lines"), 0, "the deep level followed");
}

#[test]
fn a_cascading_key_update_follows_into_the_child_rows() {
    let (_file, mut port) = opened(false, true);
    port.update_row("Customers", 0, &[FieldValue::Integer(9)])
        .expect("the cascading update succeeds");
    let rows = port
        .read_rows("Orders", RowRange { start: 0, len: 100 })
        .expect("read the child rows");
    assert_eq!(
        rows[0][0],
        FieldValue::Integer(9),
        "the child key followed the parent"
    );
}

#[test]
fn a_parent_key_change_with_children_and_no_flag_refuses() {
    let (_file, mut port) = opened(false, false);
    let error = port
        .update_row("Customers", 0, &[FieldValue::Integer(9)])
        .expect_err("the key change must refuse");
    let detail = error.to_string();
    assert!(detail.contains("Orders"), "{detail}");
    assert!(detail.contains("CustomerId"), "{detail}");
    // Nothing was written.
    let parent = port
        .read_rows("Customers", RowRange { start: 0, len: 10 })
        .expect("read the parent");
    assert_eq!(parent[0][0], FieldValue::Integer(1), "the key stayed");
    let rows = port
        .read_rows("Orders", RowRange { start: 0, len: 10 })
        .expect("read the child");
    assert_eq!(rows[0][0], FieldValue::Integer(1), "the child key stayed");
}

#[test]
fn a_key_update_without_referencing_children_writes_plainly() {
    let (_file, mut port) = opened(false, false);
    port.delete_row("Orders", 0)
        .expect("remove the child row first");
    port.update_row("Customers", 0, &[FieldValue::Integer(9)])
        .expect("a key change without children succeeds");
    let parent = port
        .read_rows("Customers", RowRange { start: 0, len: 10 })
        .expect("read the parent");
    assert_eq!(parent[0][0], FieldValue::Integer(9));
}

#[test]
fn a_batch_delete_cascades_in_one_atomic_session() {
    let (_file, mut port) = opened(true, false);
    port.write_row_ops(
        "Customers",
        &[datacraft_core::port::RowWriteOp::Delete { row: 0 }],
    )
    .expect("the cascading batch delete succeeds");
    assert_eq!(count(&port, "Customers"), 0, "the parent row is gone");
    assert_eq!(count(&port, "Orders"), 0, "the child rows followed");
}

#[test]
fn a_batch_delete_without_the_flag_refuses_and_writes_nothing() {
    let (_file, mut port) = opened(false, false);
    port.insert_row("Customers", &[FieldValue::Integer(2)])
        .expect("seed a second parent row");
    // Sequential semantics: op 1 deletes the childless row 1, op 2 then
    // targets the remaining parent (index 0) — which carries children and
    // no cascade flag. The refusal must roll the whole batch back.
    let error = port
        .write_row_ops(
            "Customers",
            &[
                datacraft_core::port::RowWriteOp::Delete { row: 1 },
                datacraft_core::port::RowWriteOp::Delete { row: 0 },
            ],
        )
        .expect_err("the batch must refuse on the second op");
    let detail = error.to_string();
    assert!(detail.contains("Orders"), "{detail}");
    // Atomic: the first delete rolled back with the session.
    assert_eq!(count(&port, "Customers"), 2, "both rows survived");
    assert_eq!(count(&port, "Orders"), 1, "the child row survived");
}

#[test]
fn a_batch_key_update_cascades_in_one_atomic_session() {
    let (_file, mut port) = opened(false, true);
    port.write_row_ops(
        "Customers",
        &[datacraft_core::port::RowWriteOp::Update {
            row: 0,
            values: vec![FieldValue::Integer(9)],
        }],
    )
    .expect("the cascading batch update succeeds");
    let rows = port
        .read_rows("Orders", RowRange { start: 0, len: 100 })
        .expect("read the child rows");
    assert_eq!(
        rows[0][0],
        FieldValue::Integer(9),
        "the child key followed the parent through the batch"
    );
}

#[test]
fn a_batch_insert_refuses_live_when_a_preceding_op_deleted_the_parent() {
    // §13(a) over the live session state: the insert passes the
    // pre-session check (the parent still exists there) but the delete
    // in the same batch removed it — the live check refuses, and the
    // whole session rolls back.
    let (_file, mut port) = opened(true, false);
    let error = port
        .write_row_ops(
            "Customers",
            &[
                datacraft_core::port::RowWriteOp::Delete { row: 0 },
                datacraft_core::port::RowWriteOp::Update {
                    row: 0,
                    values: vec![FieldValue::Integer(7)],
                },
            ],
        )
        .expect_err("the second op plans against live state and finds the row gone");
    let detail = error.to_string();
    assert!(!detail.is_empty(), "{detail}");
    // Atomic: nothing was written.
    assert_eq!(count(&port, "Customers"), 1, "the parent row survived");
    assert_eq!(count(&port, "Orders"), 1, "the child row survived");
}

#[test]
fn a_batch_child_insert_passes_the_live_orphan_check() {
    let (_file, mut port) = opened(false, false);
    // The batch targets the child table; the parent exists live.
    port.write_row_ops(
        "Orders",
        &[datacraft_core::port::RowWriteOp::Insert(vec![
            FieldValue::Integer(1),
            FieldValue::Text("y".into()),
            FieldValue::Integer(2),
        ])],
    )
    .expect("a referenced value writes through the batch");
    assert_eq!(count(&port, "Orders"), 2);
}

#[test]
fn a_cascading_key_update_from_a_null_old_key_stays_plain() {
    // A NULL parent key binds nothing (SQL FK semantics): changing it
    // cascades nowhere even with the flag declared.
    let (_file, mut port) = opened(true, true);
    port.insert_row("Customers", &[FieldValue::Null])
        .expect("seed a second parent row with a NULL key");
    port.update_row("Customers", 1, &[FieldValue::Integer(5)])
        .expect("the plain key change succeeds");
    let rows = port
        .read_rows("Orders", RowRange { start: 0, len: 100 })
        .expect("read the child rows");
    assert_eq!(rows[0][0], FieldValue::Integer(1), "the child is untouched");
}

#[test]
fn a_batch_orphan_insert_refuses_live_after_a_preceding_delete() {
    // §13(a) over the live session state, on the only single-table route
    // that reaches it: a self-referencing relationship (the core refuses
    // creating one over the bus; the port carries files that hold one).
    // The batch deletes the parent row (cascade) and then inserts a row
    // referencing the deleted key — the pre-session check still sees the
    // parent, the live check must refuse, and the whole session rolls
    // back.
    let file = Scratch(scratch_path("selfref"));
    let mut port = Jet4Port::new();
    port.create_database(&file.0, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(&file.0, None).expect("open");
    port.create_table(&parent_table())
        .expect("create the table");
    port.insert_row("Customers", &[FieldValue::Integer(1)])
        .expect("seed the parent row");
    port.create_relationship(&Relationship {
        table: "Customers".to_owned(),
        column: "Id".to_owned(),
        related_table: "Customers".to_owned(),
        related_column: "Id".to_owned(),
        cascade_delete: true,
        cascade_update: false,
    })
    .expect("declare the self-referencing relationship");
    let error = port
        .write_row_ops(
            "Customers",
            &[
                datacraft_core::port::RowWriteOp::Delete { row: 0 },
                datacraft_core::port::RowWriteOp::Insert(vec![FieldValue::Integer(1)]),
            ],
        )
        .expect_err("the live orphan check refuses the second operation");
    let detail = error.to_string();
    assert!(
        detail.contains("Customers"),
        "the refusal locates the relationship: {detail}"
    );
    // Atomic: neither operation landed.
    let rows = port
        .read_rows("Customers", RowRange { start: 0, len: 10 })
        .expect("read the table");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0][0], FieldValue::Integer(1), "{rows:?}");
}
