//! SQLite primary-key mapping (phase 150, step 150.1; item H71).
//!
//! `PRAGMA table_info.pk` becomes the domain table-level primary key,
//! `CREATE TABLE` emits it back, duplicate keys are refused, and the
//! relationship rebuild and a column rename keep the key intact.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, Relationship, SchemaChange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-pk-{}-{n}-{stem}.sqlite",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn open_created() -> (SqlitePort, Scratch) {
    let path = scratch_path("create");
    let scratch = Scratch(path.clone());
    let mut port = SqlitePort::new();
    port.create_database(&path, DatabaseFormat::Sqlite)
        .expect("create SQLite");
    port.open(&path, None).expect("open");
    let parent = TableDef::new(
        "People",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 20 }),
        ],
    )
    .with_primary_key(["id"]);
    port.create_table(&parent).expect("create keyed table");
    (port, scratch)
}

fn pk_ordinals(path: &std::path::Path, table: &str) -> Vec<(String, i64)> {
    let conn = rusqlite::Connection::open(path).expect("open raw");
    let mut statement = conn
        .prepare(&format!("PRAGMA table_info(\"{table}\")"))
        .expect("pragma");
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(1)?, row.get::<_, i64>(5)?))
        })
        .expect("query");
    rows.map(|row| row.expect("row"))
        .filter(|(_, pk)| *pk > 0)
        .collect()
}

#[test]
fn created_primary_key_is_emitted_and_read_back() {
    let (mut port, scratch) = open_created();
    assert_eq!(port.tables()[0].primary_key, ["id"]);
    assert_eq!(
        pk_ordinals(&scratch.0, "People"),
        vec![("id".to_owned(), 1)]
    );

    port.insert_row(
        "People",
        &[FieldValue::Integer(1), FieldValue::Text("ada".into())],
    )
    .expect("first row");
    let error = port
        .insert_row(
            "People",
            &[FieldValue::Integer(1), FieldValue::Text("grace".into())],
        )
        .expect_err("duplicate key");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");

    port.close();
    port.open(&scratch.0, None).expect("reopen");
    assert_eq!(port.tables()[0].primary_key, ["id"]);
}

#[test]
fn composite_primary_keys_keep_their_ordinal_order() {
    let path = scratch_path("composite");
    let _scratch = Scratch(path.clone());
    let mut port = SqlitePort::new();
    port.create_database(&path, DatabaseFormat::Sqlite)
        .expect("create");
    port.open(&path, None).expect("open");
    let table = TableDef::new(
        "Lines",
        vec![
            FieldDef::new("order", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("line", FieldKind::Number(NumericKind::Integer)),
            FieldDef::new("item", FieldKind::Text { max_len: 20 }),
        ],
    )
    .with_primary_key(["order", "line"]);
    port.create_table(&table).expect("create table");
    assert_eq!(
        pk_ordinals(&path, "Lines"),
        vec![("order".to_owned(), 1), ("line".to_owned(), 2)]
    );
    port.insert_row(
        "Lines",
        &[
            FieldValue::Integer(1),
            FieldValue::Integer(1),
            FieldValue::Text("a".into()),
        ],
    )
    .expect("first row");
    let error = port
        .insert_row(
            "Lines",
            &[
                FieldValue::Integer(1),
                FieldValue::Integer(1),
                FieldValue::Text("b".into()),
            ],
        )
        .expect_err("duplicate composite key");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    port.close();
    port.open(&path, None).expect("reopen");
    assert_eq!(port.tables()[0].primary_key, ["order", "line"]);
}

#[test]
fn setting_the_key_rebuilds_the_table_and_refuses_duplicates() {
    let path = scratch_path("set");
    let _scratch = Scratch(path.clone());
    let mut port = SqlitePort::new();
    port.create_database(&path, DatabaseFormat::Sqlite)
        .expect("create");
    port.open(&path, None).expect("open");
    let table = TableDef::new(
        "Codes",
        vec![
            FieldDef::new("code", FieldKind::Text { max_len: 10 }),
            FieldDef::new("label", FieldKind::Text { max_len: 30 }),
        ],
    );
    port.create_table(&table).expect("create table");
    for (code, label) in [("a", "alpha"), ("b", "beta")] {
        port.insert_row(
            "Codes",
            &[
                FieldValue::Text(code.into()),
                FieldValue::Text(label.into()),
            ],
        )
        .expect("row");
    }
    port.alter_table(
        "Codes",
        SchemaChange::SetPrimaryKey {
            columns: vec!["code".into()],
        },
    )
    .expect("set the key");
    assert_eq!(
        pk_ordinals(&path, "Codes"),
        vec![("code".to_owned(), 1)]
    );
    let error = port
        .insert_row(
            "Codes",
            &[
                FieldValue::Text("a".into()),
                FieldValue::Text("again".into()),
            ],
        )
        .expect_err("duplicate key");
    assert!(
        matches!(error, PortError::WriteFailed { .. }),
        "{error:?}"
    );

    // A key over existing duplicates refuses instead of rebuilding.
    let duplicate = TableDef::new(
        "Raw",
        vec![FieldDef::new(
            "n",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    );
    port.create_table(&duplicate).expect("raw table");
    for n in [1, 1] {
        port.insert_row("Raw", &[FieldValue::Integer(n)])
            .expect("duplicate row before the key");
    }
    let error = port
        .alter_table(
            "Raw",
            SchemaChange::SetPrimaryKey {
                columns: vec!["n".into()],
            },
        )
        .expect_err("duplicates block the key");
    assert!(
        matches!(error, PortError::WriteFailed { .. }),
        "{error:?}"
    );
    assert!(
        port.tables()
            .into_iter()
            .find(|table| table.name == "Raw")
            .expect("raw")
            .primary_key
            .is_empty(),
        "the failed rebuild leaves no key"
    );
}

#[test]
fn relationship_rebuild_and_rename_keep_the_primary_key() {
    let (mut port, scratch) = open_created();
    let child = TableDef::new(
        "Visits",
        vec![
            FieldDef::new("visitor", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("day", FieldKind::DateTime),
        ],
    );
    port.create_table(&child).expect("child table");
    port.insert_row(
        "People",
        &[FieldValue::Integer(1), FieldValue::Text("ada".into())],
    )
    .expect("parent row");
    port.insert_row("Visits", &[FieldValue::Integer(1), FieldValue::Null])
        .expect("child row");
    port.create_relationship(&Relationship {
        table: "Visits".into(),
        column: "visitor".into(),
        related_table: "People".into(),
        related_column: "id".into(),
        cascade_delete: false,
        cascade_update: false,
    })
    .expect("relationship");
    assert_eq!(
        port.tables()
            .into_iter()
            .find(|table| table.name == "People")
            .expect("parent")
            .primary_key,
        ["id"],
        "the rebuild preserves the parent key"
    );
    assert_eq!(
        pk_ordinals(&scratch.0, "People"),
        vec![("id".to_owned(), 1)]
    );

    port.alter_table(
        "People",
        SchemaChange::RenameField {
            field: "id".into(),
            new_name: "person".into(),
        },
    )
    .expect("rename the key column");
    assert_eq!(
        port.tables()
            .into_iter()
            .find(|table| table.name == "People")
            .expect("parent")
            .primary_key,
        ["person"]
    );
    port.close();
    port.open(&scratch.0, None).expect("reopen");
    assert_eq!(
        pk_ordinals(&scratch.0, "People"),
        vec![("person".to_owned(), 1)]
    );
}
