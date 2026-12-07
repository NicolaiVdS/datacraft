//! Table-level primary keys in the Jet writer (phase 150, step 150.1;
//! item H71).
//!
//! The domain `TableDef` carries the primary key as an ordered column
//! set. The writer emits one logical `PrimaryKey` index with the `0x01`
//! flag, the reader reports the key back, duplicate values are refused,
//! and compact/rename keep the key intact.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, SchemaChange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::jet::{Jet4TableReader, JetTableDef};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-jet-pk-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn keyed_table() -> TableDef {
    TableDef::new(
        "People",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("line", FieldKind::Number(NumericKind::Integer)),
            FieldDef::new("name", FieldKind::Text { max_len: 20 }),
        ],
    )
    .with_primary_key(["id"])
}

fn open_created() -> (Jet4Port, Scratch) {
    let path = scratch_path("create");
    let scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create Jet4");
    port.open(&path, None).expect("open");
    port.create_table(&keyed_table()).expect("create table");
    (port, scratch)
}

fn unique_error(error: &PortError) -> bool {
    error.to_string().contains("unique index")
}

fn primary_index(path: &std::path::Path, table: &str) -> datacraft_jet::jet::index::JetIndex {
    let bytes = std::fs::read(path).expect("read written file");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let entry = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == table)
        .expect("the table is catalogued");
    let page = entry.tdef_page.expect("catalog carries the TDEF page");
    let def = JetTableDef::decode(&bytes, page).expect("decode TDEF");
    def.indexes
        .into_iter()
        .find(|index| index.primary)
        .expect("a primary-key logical index is emitted")
}

#[test]
fn created_primary_key_reports_through_the_writer_and_reader() {
    let (mut port, scratch) = open_created();
    port.insert_row(
        "People",
        &[
            FieldValue::Integer(1),
            FieldValue::Integer(10),
            FieldValue::Text("ada".into()),
        ],
    )
    .expect("first row");
    let error = port
        .insert_row(
            "People",
            &[
                FieldValue::Integer(1),
                FieldValue::Integer(11),
                FieldValue::Text("grace".into()),
            ],
        )
        .expect_err("duplicate key");
    assert!(unique_error(&error), "{error:?}");

    // The raw TDEF carries the named primary flag.
    let index = primary_index(&scratch.0, "People");
    assert_eq!(index.name, "PrimaryKey");
    assert!(index.unique, "a primary key is unique");
    assert_eq!(index.columns, vec![0]);

    // The domain model reports the key after reopen.
    port.close();
    port.open(&scratch.0, None).expect("reopen");
    let table = port
        .tables()
        .into_iter()
        .find(|table| table.name == "People")
        .expect("table");
    assert_eq!(table.primary_key, ["id"]);
}

#[test]
fn composite_primary_keys_round_trip() {
    let path = scratch_path("composite");
    let _scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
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
    assert!(unique_error(&error), "{error:?}");
    port.insert_row(
        "Lines",
        &[
            FieldValue::Integer(1),
            FieldValue::Integer(2),
            FieldValue::Text("b".into()),
        ],
    )
    .expect("the second key column disambiguates");

    let index = primary_index(&path, "Lines");
    assert_eq!(index.name, "PrimaryKey");
    assert_eq!(index.columns, vec![0, 1]);
    port.close();
    port.open(&path, None).expect("reopen");
    let table = port.tables().into_iter().next().expect("table");
    assert_eq!(table.primary_key, ["order", "line"]);
}

#[test]
fn setting_the_key_on_an_existing_table_adds_the_logical_index() {
    let path = scratch_path("set");
    let _scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create");
    port.open(&path, None).expect("open");
    let table = TableDef::new(
        "People",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 20 }),
        ],
    );
    port.create_table(&table).expect("create table");
    for id in [1, 2] {
        port.insert_row(
            "People",
            &[
                FieldValue::Integer(id),
                FieldValue::Text(format!("row {id}")),
            ],
        )
        .expect("row");
    }
    port.alter_table(
        "People",
        SchemaChange::SetPrimaryKey {
            columns: vec!["id".into()],
        },
    )
    .expect("set the key");
    let index = primary_index(&path, "People");
    assert_eq!(index.name, "PrimaryKey");
    assert_eq!(index.columns, vec![0]);
    port.close();
    port.open(&path, None).expect("reopen");
    assert_eq!(port.tables()[0].primary_key, ["id"]);
    let error = port
        .insert_row(
            "People",
            &[FieldValue::Integer(1), FieldValue::Text("again".into())],
        )
        .expect_err("duplicate key");
    assert!(unique_error(&error), "{error:?}");
}

/// Writes the DAO acceptance scratch file when `DATACRAFT_DAO_SCRATCH`
/// names a path (Windows-local, ignored by default): the Windows oracle
/// then reports the key with `tools/dao-oracle/oracle.ps1 keys`.
#[test]
#[ignore = "writes a scratch file for the DAO oracle when DATACRAFT_DAO_SCRATCH is set"]
fn write_dao_scratch_database() {
    let Ok(path) = std::env::var("DATACRAFT_DAO_SCRATCH") else {
        return;
    };
    let path = PathBuf::from(path);
    let _ = std::fs::remove_file(&path);
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create Jet4");
    port.open(&path, None).expect("open");
    port.create_table(&keyed_table()).expect("create table");
    port.insert_row(
        "People",
        &[
            FieldValue::Integer(1),
            FieldValue::Integer(10),
            FieldValue::Text("ada".into()),
        ],
    )
    .expect("row");
    port.close();
}

#[test]
fn compact_and_rename_keep_the_primary_key() {
    let (mut port, scratch) = open_created();
    port.insert_row(
        "People",
        &[
            FieldValue::Integer(7),
            FieldValue::Integer(1),
            FieldValue::Text("ada".into()),
        ],
    )
    .expect("row");
    port.compact().expect("compact");
    let table = port.tables().into_iter().next().expect("table");
    assert_eq!(table.primary_key, ["id"], "compact keeps the key");
    port.alter_table(
        "People",
        SchemaChange::RenameField {
            field: "id".into(),
            new_name: "person".into(),
        },
    )
    .expect("rename the key column");
    port.compact().expect("compact after rename");
    port.close();
    port.open(&scratch.0, None).expect("reopen");
    let table = port.tables().into_iter().next().expect("table");
    assert_eq!(table.primary_key, ["person"]);
    let index = primary_index(&scratch.0, "People");
    assert_eq!(index.name, "PrimaryKey");
    assert!(index.primary);
}
