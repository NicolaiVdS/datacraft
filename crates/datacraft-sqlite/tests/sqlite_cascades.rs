//! SQLite cascade parity (phase 107, step 107.1; roadmap §13(b)): the
//! relationship's cascade flags map onto the `ON DELETE CASCADE` /
//! `ON UPDATE CASCADE` clauses of the referencing table's DDL, and the
//! engine executes them. Flags decode back from `foreign_key_list`, so
//! external files with cascade clauses report the same vocabulary. A
//! parent delete without the flags is refused by the engine — the same
//! visible outcome the Jet driver refuses with its own precise message.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, Relationship, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-cascade-{}-{n}-{stem}.sqlite",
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
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("CustomerId", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Note", FieldKind::Text { max_len: 50 }),
        ],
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

/// A fresh database with both tables, one parent row (`Id` 1), one child
/// row and the declared relationship carrying the given flags.
fn opened(cascade_delete: bool, cascade_update: bool) -> (Scratch, SqlitePort) {
    let file = Scratch(scratch_path("db"));
    let mut port = SqlitePort::new();
    port.create_database(&file.0, DatabaseFormat::Sqlite)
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
        &[FieldValue::Integer(1), FieldValue::Text("x".into())],
    )
    .expect("seed the child row");
    port.create_relationship(&relationship(cascade_delete, cascade_update))
        .expect("declare the relationship");
    (file, port)
}

fn count(port: &SqlitePort, table: &str) -> usize {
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
fn the_cascade_flags_become_clauses_and_decode_back() {
    let (file, port) = opened(true, true);
    let relationships = port.relationships().expect("read the relationships");
    assert!(
        relationships[0].cascade_delete && relationships[0].cascade_update,
        "the flags decode from foreign_key_list: {relationships:?}"
    );
    // Persisted in the DDL: a fresh session decodes the same flags.
    let path = file.0.clone();
    drop(port);
    let mut port = SqlitePort::new();
    port.open(&path, None).expect("reopen");
    let relationships = port.relationships().expect("read the relationships");
    assert!(
        relationships[0].cascade_delete && relationships[0].cascade_update,
        "{relationships:?}"
    );
    let groups = port
        .relationship_groups()
        .expect("read the constraint groups");
    assert!(
        groups[0].cascade_delete && groups[0].cascade_update,
        "{groups:?}"
    );
}

#[test]
fn a_relationship_without_flags_reports_no_cascade() {
    let (_file, port) = opened(false, false);
    let relationships = port.relationships().expect("read the relationships");
    assert!(
        !relationships[0].cascade_delete && !relationships[0].cascade_update,
        "{relationships:?}"
    );
}

#[test]
fn a_cascading_parent_delete_removes_the_child_rows() {
    let (_file, mut port) = opened(true, false);
    port.delete_row("Customers", 0)
        .expect("the engine cascades the delete");
    assert_eq!(count(&port, "Customers"), 0, "the parent row is gone");
    assert_eq!(count(&port, "Orders"), 0, "the child rows followed");
}

#[test]
fn a_parent_delete_with_children_and_no_flag_is_refused() {
    let (_file, mut port) = opened(false, false);
    port.delete_row("Customers", 0)
        .expect_err("the engine refuses a delete that would orphan children");
    assert_eq!(count(&port, "Customers"), 1, "the parent row survived");
    assert_eq!(count(&port, "Orders"), 1, "the child row survived");
}

#[test]
fn a_cascading_key_update_follows_into_the_child_rows() {
    let (_file, mut port) = opened(false, true);
    port.update_row("Customers", 0, &[FieldValue::Integer(9)])
        .expect("the engine cascades the key change");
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
fn a_parent_key_change_with_children_and_no_flag_is_refused() {
    let (_file, mut port) = opened(false, false);
    port.update_row("Customers", 0, &[FieldValue::Integer(9)])
        .expect_err("the engine refuses a key change that would orphan children");
    let rows = port
        .read_rows("Orders", RowRange { start: 0, len: 10 })
        .expect("read the child");
    assert_eq!(rows[0][0], FieldValue::Integer(1), "the child key stayed");
}

#[test]
fn an_external_cascade_clause_is_reported_in_the_flags() {
    // A file written outside DataCraft with plain SQL clauses reports the
    // same vocabulary as a relationship created through the port.
    let file = Scratch(scratch_path("external"));
    let connection = rusqlite::Connection::open(&file.0).expect("create the raw file");
    connection
        .execute_batch(
            "CREATE TABLE Customers (Id INTEGER PRIMARY KEY);
             CREATE TABLE Orders (CustomerId INTEGER REFERENCES Customers(Id) ON DELETE CASCADE);
             INSERT INTO Customers VALUES (1);
             INSERT INTO Orders VALUES (1);",
        )
        .expect("shape the raw schema");
    drop(connection);
    let mut port = SqlitePort::new();
    port.open(&file.0, None).expect("open the raw file");
    let relationships = port.relationships().expect("read the relationships");
    assert_eq!(relationships.len(), 1, "{relationships:?}");
    assert!(
        relationships[0].cascade_delete,
        "the ON DELETE CASCADE clause decodes: {relationships:?}"
    );
    assert!(
        !relationships[0].cascade_update,
        "no ON UPDATE clause was declared: {relationships:?}"
    );
}
