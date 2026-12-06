//! Cross-format conversion through the composite (phase 109, step 109.1;
//! roadmap §19 stage 3).
//!
//! End to end over the real composition: a Jet4/ACE or SQLite source
//! opened through `DetectingPort` moves its schema, rows and
//! relationships into a fresh file of the other family; the source
//! stays byte-identical and the design sidecar follows the new name.

use std::path::{Path, PathBuf};

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, Relationship, RowRange};
use datacraft_core::schema::{
    AutoKind, FieldDef, FieldKind, FieldValue, IndexMode, NumericKind, SchemaDocument, TableDef,
};
use datacraft_storage::detecting::DetectingPort;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("datacraft-convert-{}-{name}", std::process::id()))
}

struct Scratch(Vec<PathBuf>);

impl Scratch {
    fn of(paths: Vec<PathBuf>) -> Self {
        for path in &paths {
            let _ = std::fs::remove_file(path);
        }
        Self(paths)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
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

/// Creates the scratch source database in `format` and opens it, ready
/// for schema and row commands.
fn create_and_open(core: &mut Core, path: &Path, format: DatabaseFormat) {
    let created = core.dispatch(Command::CreateDatabase {
        path: path.to_path_buf(),
        format,
    });
    expect_no_failure(&created, "creation");
    let opened = core.dispatch(Command::OpenDatabase {
        path: path.to_path_buf(),
        password: None,
        source: None,
    });
    assert!(
        matches!(opened.first(), Some(Event::DatabaseOpened { .. })),
        "{opened:?}"
    );
}

/// The two-table reference source: parent `Customers`, child `Orders`
/// with a declared relationship and engine-assigned AutoNumbers.
fn create_customers_and_orders(core: &mut Core) {
    let customers = TableDef::new(
        "Customers",
        vec![
            FieldDef::new("Id", FieldKind::AutoNumber(AutoKind::LongInteger)),
            FieldDef::new("Name", FieldKind::Text { max_len: 60 }),
        ],
    );
    let orders = TableDef::new(
        "Orders",
        vec![
            FieldDef::new("Id", FieldKind::AutoNumber(AutoKind::LongInteger)),
            FieldDef::new("CustomerId", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Item", FieldKind::Text { max_len: 40 }),
        ],
    );
    for definition in [&customers, &orders] {
        let created = core.dispatch(Command::CreateTable {
            definition: definition.clone(),
        });
        expect_no_failure(&created, "table creation");
    }
    let relationship = Relationship {
        table: "Orders".into(),
        column: "CustomerId".into(),
        related_table: "Customers".into(),
        related_column: "Id".into(),
        cascade_delete: false,
        cascade_update: false,
    };
    let linked = core.dispatch(Command::CreateRelationship {
        relationship: relationship.clone(),
    });
    expect_no_failure(&linked, "relationship creation");
}

/// Inserts the reference rows: two customers, three orders.
fn insert_reference_rows(core: &mut Core) {
    let rows = [
        ("Customers", vec![FieldValue::Null, text("Ada")]),
        ("Customers", vec![FieldValue::Null, text("Grace")]),
        ("Orders", vec![FieldValue::Null, int(1), text("frame")]),
        ("Orders", vec![FieldValue::Null, int(2), text("wheel")]),
        ("Orders", vec![FieldValue::Null, int(1), text("chain")]),
    ];
    for (table, values) in rows {
        let inserted = core.dispatch(Command::InsertRow {
            table: table.to_owned(),
            values: values.clone(),
        });
        expect_no_failure(&inserted, "row insert");
    }
}

fn text(value: &str) -> FieldValue {
    FieldValue::Text(value.to_owned())
}

fn int(value: i64) -> FieldValue {
    FieldValue::Integer(value)
}

fn reference_relationship() -> Relationship {
    Relationship {
        table: "Orders".into(),
        column: "CustomerId".into(),
        related_table: "Customers".into(),
        related_column: "Id".into(),
        cascade_delete: false,
        cascade_update: false,
    }
}

/// Opens `path` through a fresh composite and returns the port.
fn open_read_port(path: &Path) -> DetectingPort {
    let mut port = DetectingPort::new();
    port.open(path, None)
        .unwrap_or_else(|e| panic!("{} reopens: {e}", path.display()));
    port
}

fn full_rows(port: &DetectingPort, table: &str) -> Vec<Vec<FieldValue>> {
    port.read_rows(
        table,
        RowRange {
            start: 0,
            len: usize::MAX,
        },
    )
    .unwrap_or_else(|e| panic!("{table} reads back: {e}"))
}

#[test]
fn jet_to_sqlite_moves_schema_rows_and_relationships() {
    let source = scratch("jet-source.mdb");
    let target = scratch("sqlite-target.sqlite");
    let _guard = Scratch::of(vec![source.clone(), target.clone()]);

    let mut core = new_core();
    create_and_open(&mut core, &source, DatabaseFormat::Jet4);
    create_customers_and_orders(&mut core);
    insert_reference_rows(&mut core);

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(
        events,
        vec![Event::DatabaseConverted {
            path: target.clone(),
            format: DatabaseFormat::Sqlite,
        }],
        "{events:?}"
    );

    // The converted file carries the schema, the rows with their
    // preserved AutoNumber identities, and the relationship.
    let port = open_read_port(&target);
    assert_eq!(port.driver_id().as_str(), "sqlite");
    let names: Vec<String> = port.tables().iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, vec!["Customers".to_owned(), "Orders".to_owned()]);
    assert_eq!(
        full_rows(&port, "Customers"),
        vec![vec![int(1), text("Ada")], vec![int(2), text("Grace")],],
        "AutoNumber identities survive the conversion"
    );
    assert_eq!(
        full_rows(&port, "Orders"),
        vec![
            vec![int(1), int(1), text("frame")],
            vec![int(2), int(2), text("wheel")],
            vec![int(3), int(1), text("chain")],
        ]
    );
    let relationships = port.relationships().expect("relationships read back");
    assert_eq!(relationships.len(), 1, "{relationships:?}");
    assert!(relationships[0].same_constraint(&reference_relationship()));

    // The source stays byte-open and untouched: a fresh session still
    // opens it as Jet.
    let source_port = open_read_port(&source);
    assert_eq!(source_port.driver_id().as_str(), "jet");
    assert_eq!(
        full_rows(&source_port, "Customers").len(),
        2,
        "the source keeps its rows"
    );
}

#[test]
fn sqlite_to_jet4_moves_schema_rows_and_relationships() {
    let source = scratch("sqlite-source.sqlite");
    let target = scratch("jet-target.mdb");
    let _guard = Scratch::of(vec![source.clone(), target.clone()]);

    let mut core = new_core();
    create_and_open(&mut core, &source, DatabaseFormat::Sqlite);
    create_customers_and_orders(&mut core);
    insert_reference_rows(&mut core);

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Jet4,
    });
    assert_eq!(
        events,
        vec![Event::DatabaseConverted {
            path: target.clone(),
            format: DatabaseFormat::Jet4,
        }],
        "{events:?}"
    );

    let port = open_read_port(&target);
    assert_eq!(port.driver_id().as_str(), "jet");
    let names: Vec<String> = port.tables().iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, vec!["Customers".to_owned(), "Orders".to_owned()]);
    assert_eq!(
        full_rows(&port, "Customers"),
        vec![vec![int(1), text("Ada")], vec![int(2), text("Grace")],],
        "AutoNumber identities survive into the Jet target"
    );
    assert_eq!(full_rows(&port, "Orders").len(), 3);
    let relationships = port.relationships().expect("relationships read back");
    assert_eq!(relationships.len(), 1, "{relationships:?}");
    assert!(relationships[0].same_constraint(&reference_relationship()));
}

#[test]
fn the_sidecar_follows_the_name_at_the_file_level() {
    let source = scratch("sidecar-source.mdb");
    let target = scratch("sidecar-target.sqlite");
    let source_sidecar = source.with_extension("datacraft");
    let target_sidecar = target.with_extension("datacraft");
    let _guard = Scratch::of(vec![
        source.clone(),
        target.clone(),
        source_sidecar.clone(),
        target_sidecar.clone(),
    ]);

    let mut core = new_core();
    create_and_open(&mut core, &source, DatabaseFormat::Jet4);
    let created = core.dispatch(Command::CreateReport {
        name: "Weekly".into(),
    });
    expect_no_failure(&created, "report creation");
    let saved = core.dispatch(Command::SaveDesignDocument {
        path: source_sidecar.clone(),
    });
    expect_no_failure(&saved, "sidecar save");
    let before = std::fs::read(&source_sidecar).expect("the source sidecar exists");

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    expect_no_failure(&events, "conversion");

    assert_eq!(
        std::fs::read(&source_sidecar).expect("the source sidecar survives"),
        before,
        "the source sidecar stays byte-identical"
    );
    let json =
        std::fs::read_to_string(&target_sidecar).expect("the sidecar followed the converted name");
    let document =
        SchemaDocument::from_json(&json).expect("the followed sidecar is a valid document");
    let expected_stem = target
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .expect("the target has a stem");
    assert_eq!(document.database_name, expected_stem);
    assert_eq!(document.reports.len(), 1, "the report design travelled");

    // The converted file auto-loads its followed sidecar.
    let mut reopened = new_core();
    let opened = reopened.dispatch(Command::OpenDatabase {
        path: target.clone(),
        password: None,
        source: None,
    });
    assert!(matches!(opened.first(), Some(Event::DatabaseOpened { .. })));
    let database = reopened.inspect().database.expect("open");
    assert_eq!(database.sidecar_error, None, "the followed sidecar loads");
    assert_eq!(database.reports.len(), 1, "the report design came back");
}

#[test]
fn tri_state_boolean_nulls_refuse_the_jet_target_and_leave_no_file() {
    let source = scratch("tri-state-source.sqlite");
    let target = scratch("tri-state-target.mdb");
    let _guard = Scratch::of(vec![source.clone(), target.clone()]);

    let mut core = new_core();
    create_and_open(&mut core, &source, DatabaseFormat::Sqlite);
    let definition = TableDef::new(
        "Flags",
        vec![
            FieldDef::new("Id", FieldKind::AutoNumber(AutoKind::LongInteger)),
            FieldDef::new("Flag", FieldKind::Boolean { tri_state: true }),
        ],
    );
    let created = core.dispatch(Command::CreateTable {
        definition: definition.clone(),
    });
    expect_no_failure(&created, "table creation");
    let inserted = core.dispatch(Command::InsertRow {
        table: "Flags".into(),
        values: vec![FieldValue::Null, FieldValue::Null],
    });
    expect_no_failure(&inserted, "tri-state NULL insert");

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Jet4,
    });
    let failed = events
        .iter()
        .find_map(|event| match event {
            Event::Failed { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .expect("the tri-state NULL refuses the Jet target");
    assert!(failed.contains("Flag"), "the refusal locates the column");
    assert!(!target.exists(), "no partial target survives a failure");
}

#[test]
fn field_indexes_ride_the_conversion_into_sqlite() {
    let source = scratch("indexed-source.mdb");
    let target = scratch("indexed-target.sqlite");
    let _guard = Scratch::of(vec![source.clone(), target.clone()]);

    let mut core = new_core();
    create_and_open(&mut core, &source, DatabaseFormat::Jet4);
    let mut email = FieldDef::new("Email", FieldKind::Text { max_len: 80 });
    email.properties.indexed = IndexMode::NoDuplicates;
    let definition = TableDef::new(
        "Subscribers",
        vec![
            FieldDef::new("Id", FieldKind::AutoNumber(AutoKind::LongInteger)),
            email,
        ],
    );
    let created = core.dispatch(Command::CreateTable { definition });
    expect_no_failure(&created, "table creation");

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    expect_no_failure(&events, "conversion");

    let port = open_read_port(&target);
    let indexes = port.indexes().expect("indexes read back");
    let travelled = indexes
        .iter()
        .any(|index| index.columns == vec!["Email".to_owned()] && index.unique && !index.automatic);
    assert!(
        travelled,
        "the declared unique index travelled: {indexes:?}"
    );
}

#[test]
fn jet_fixture_sources_convert_read_only() {
    let source = fixture("testV2000.mdb");
    let target = scratch("fixture-target.sqlite");
    let _guard = Scratch::of(vec![target.clone()]);
    let before = std::fs::read(&source).expect("the pinned fixture exists");

    let mut core = new_core();
    let opened = core.dispatch(Command::OpenDatabase {
        path: source.clone(),
        password: None,
        source: None,
    });
    assert!(matches!(opened.first(), Some(Event::DatabaseOpened { .. })));
    let source_tables = core.inspect().database.expect("open").tables.clone();

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    expect_no_failure(&events, "fixture conversion");

    // The pinned fixture stays byte-identical.
    assert_eq!(
        std::fs::read(&source).expect("the fixture survives"),
        before,
        "conversion never touches the source bytes"
    );

    // Every source table moved with its row count.
    let port = open_read_port(&target);
    for expected in &source_tables {
        let source_rows = {
            let mut source_port = DetectingPort::new();
            source_port
                .open(&source, None)
                .unwrap_or_else(|e| panic!("fixture reopens: {e}"));
            full_rows(&source_port, &expected.name)
        };
        let converted_rows = full_rows(&port, &expected.name);
        assert_eq!(
            converted_rows.len(),
            source_rows.len(),
            "table {:?} keeps its row count",
            expected.name
        );
    }
}

#[test]
fn the_composite_refuses_unsupported_targets_and_existing_paths() {
    let source = scratch("composite-refuse.mdb");
    let existing = scratch("already-there.sqlite");
    let _guard = Scratch::of(vec![source.clone(), existing.clone()]);
    std::fs::write(&existing, b"stale").expect("the existing target exists");
    // Creation runs on the composite itself, independent of any command
    // core; the refusals need only the open session.
    let mut port = DetectingPort::new();
    port.create_database(&source, DatabaseFormat::Jet4)
        .expect("the scratch source creates");
    port.open(&source, None)
        .unwrap_or_else(|e| panic!("source opens: {e}"));

    // The defensive existing-path guard.
    let error = port
        .convert_to(&existing, DatabaseFormat::Sqlite)
        .expect_err("an existing target refuses");
    assert!(error.to_string().contains("already exists"), "{error}");
    // An uncreatable target family answers the precise boundary.
    let error = port
        .convert_to(&scratch("into-csv.file"), DatabaseFormat::Csv)
        .expect_err("a CSV target refuses");
    assert!(error.to_string().contains("not supported"), "{error}");
    port.close();

    // The single-family backends answer the trait default: conversion
    // lives on the composite, never inside one driver.
    let mut jet = datacraft_jet::port_adapter::Jet4Port::new();
    jet.open(&source, None)
        .unwrap_or_else(|e| panic!("jet opens: {e}"));
    let error = jet
        .convert_to(&scratch("from-jet.file"), DatabaseFormat::Sqlite)
        .expect_err("a single-family backend refuses");
    assert!(
        error.to_string().contains("not supported by this backend"),
        "{error}"
    );
}
