//! Primary keys survive cross-format conversion (phase 150, step 150.1;
//! item H71).
//!
//! `ConvertDatabase` reads the source `TableDef` (including its ordered
//! primary key) through the port and materializes it in the fresh target:
//! SQLite's `PRAGMA table_info.pk` and the Jet logical `PrimaryKey` flag
//! both carry it across.

use std::path::{Path, PathBuf};

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::jet::{Jet4TableReader, JetTableDef};
use datacraft_jet::port_adapter::Jet4Port;
use datacraft_sqlite::SqlitePort;
use datacraft_storage::detecting::DetectingPort;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "datacraft-convert-pk-{}-{name}",
        std::process::id()
    ))
}

struct Scratch(Vec<PathBuf>);

impl Drop for Scratch {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn new_core() -> Core {
    Core::new(Box::new(DetectingPort::new()))
}

fn expect_no_failure(events: &[Event], context: &str) {
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Failed { .. })),
        "{context}: {events:?}"
    );
}

fn keyed_table() -> TableDef {
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("number", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("line", FieldKind::Number(NumericKind::Integer)),
            FieldDef::new("item", FieldKind::Text { max_len: 30 }),
        ],
    )
    .with_primary_key(["number", "line"])
}

fn create_source(core: &mut Core, path: &Path, format: DatabaseFormat) {
    expect_no_failure(
        &core.dispatch(Command::CreateDatabase {
            path: path.to_path_buf(),
            format,
        }),
        "creation",
    );
    expect_no_failure(
        &core.dispatch(Command::OpenDatabase {
            path: path.to_path_buf(),
            password: None,
            source: None,
        }),
        "open",
    );
    expect_no_failure(
        &core.dispatch(Command::CreateTable {
            definition: keyed_table(),
        }),
        "table creation",
    );
    expect_no_failure(
        &core.dispatch(Command::InsertRow {
            table: "Orders".into(),
            values: vec![
                FieldValue::Integer(10),
                FieldValue::Integer(1),
                FieldValue::Text("bolt".into()),
            ],
        }),
        "row insert",
    );
}

fn convert(core: &mut Core, path: &Path, format: DatabaseFormat) {
    expect_no_failure(
        &core.dispatch(Command::ConvertDatabase {
            path: path.to_path_buf(),
            format,
        }),
        "conversion",
    );
}

#[test]
fn jet_to_sqlite_keeps_the_composite_primary_key() {
    let source = scratch("source.mdb");
    let target = scratch("target.sqlite");
    let _scratch = Scratch(vec![source.clone(), target.clone()]);
    let mut core = new_core();
    create_source(&mut core, &source, DatabaseFormat::Jet4);
    convert(&mut core, &target, DatabaseFormat::Sqlite);

    let mut sqlite = SqlitePort::new();
    sqlite.open(&target, None).expect("open converted target");
    let table = sqlite
        .tables()
        .into_iter()
        .find(|table| table.name == "Orders")
        .expect("table");
    assert_eq!(table.primary_key, ["number", "line"]);
    let rows = sqlite
        .read_rows(
            "Orders",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("rows");
    assert_eq!(rows.len(), 1);
}

#[test]
fn sqlite_to_jet_emits_the_primary_flag() {
    let source = scratch("source.sqlite");
    let target = scratch("target.mdb");
    let _scratch = Scratch(vec![source.clone(), target.clone()]);
    let mut core = new_core();
    create_source(&mut core, &source, DatabaseFormat::Sqlite);
    convert(&mut core, &target, DatabaseFormat::Jet4);

    let bytes = std::fs::read(&target).expect("read converted Jet file");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let entry = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == "Orders")
        .expect("catalogued table");
    let def = JetTableDef::decode(&bytes, entry.tdef_page.expect("TDEF page")).expect("decode");
    let primary = def
        .indexes
        .iter()
        .find(|index| index.primary)
        .expect("the logical primary flag is emitted");
    assert!(primary.unique);
    assert_eq!(primary.columns, vec![0, 1]);

    let mut jet = Jet4Port::new();
    jet.open(&target, None).expect("open converted target");
    let table = jet
        .tables()
        .into_iter()
        .find(|table| table.name == "Orders")
        .expect("table");
    assert_eq!(table.primary_key, ["number", "line"]);
}
