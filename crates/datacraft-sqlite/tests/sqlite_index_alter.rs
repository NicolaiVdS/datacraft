//! Index create/drop management (phase 108, step 108.2; roadmap §19
//! stage 2): an index-only property change runs natively — `CREATE
//! [UNIQUE] INDEX` / `DROP INDEX` — with the duplicate guard, while any
//! other property rewrite keeps the precise §108.1 refusal. The
//! atomic-batch half of the step is the delivered H61 state (85.3),
//! already pinned by sqlite_journal.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, RowRange, SchemaChange};
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, NumericKind, TableDef,
};
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-idx-alter-{}-{n}-{stem}.sqlite",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn notes_table() -> TableDef {
    TableDef::new(
        "notes",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("body", FieldKind::Text { max_len: 50 }),
        ],
    )
}

/// A fresh database with one table and two seeded rows.
fn opened() -> (Scratch, SqlitePort) {
    let file = Scratch(scratch_path("db"));
    let mut port = SqlitePort::new();
    port.create_database(&file.0, DatabaseFormat::Sqlite)
        .expect("create the scratch database");
    port.open(&file.0, None).expect("open the scratch database");
    port.create_table(&notes_table()).expect("create the table");
    for body in ["first", "second"] {
        port.insert_row(
            "notes",
            &[FieldValue::Integer(1), FieldValue::Text(body.into())],
        )
        .expect("seed a row");
    }
    (file, port)
}

fn properties_with_indexed(indexed: IndexMode) -> FieldProperties {
    FieldProperties {
        indexed,
        ..FieldProperties::default()
    }
}

/// The named (non-auto) indexes on the table, from `sqlite_master`.
fn named_indexes(path: &std::path::Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(path).expect("sqlite connection");
    let mut statement = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='notes' \
             AND name NOT LIKE 'sqlite_autoindex_%'",
        )
        .expect("prepare");
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .expect("query");
    rows.map(Result::unwrap).collect()
}

#[test]
fn an_indexed_property_change_creates_the_index_natively() {
    let (file, mut port) = opened();
    port.alter_table(
        "notes",
        SchemaChange::SetFieldProperties {
            field: "body".to_owned(),
            properties: properties_with_indexed(IndexMode::NoDuplicates),
        },
    )
    .expect("the unique index creates natively");
    // The engine enforces it immediately.
    let error = port
        .insert_row(
            "notes",
            &[FieldValue::Integer(2), FieldValue::Text("first".into())],
        )
        .expect_err("a duplicate value violates the new unique index");
    assert!(
        error.to_string().to_uppercase().contains("UNIQUE"),
        "{error:?}"
    );
    // Visible in the file and persisted across reopen.
    assert_eq!(
        named_indexes(&file.0).len(),
        1,
        "{:?}",
        named_indexes(&file.0)
    );
    drop(port);
    let mut reopened = SqlitePort::new();
    reopened.open(&file.0, None).expect("reopen");
    let error = reopened
        .insert_row(
            "notes",
            &[FieldValue::Integer(3), FieldValue::Text("first".into())],
        )
        .expect_err("uniqueness survives the reopen");
    assert!(
        error.to_string().to_uppercase().contains("UNIQUE"),
        "{error:?}"
    );
}

#[test]
fn a_duplicates_ok_index_creates_natively() {
    let (file, mut port) = opened();
    port.alter_table(
        "notes",
        SchemaChange::SetFieldProperties {
            field: "body".to_owned(),
            properties: properties_with_indexed(IndexMode::DuplicatesOk),
        },
    )
    .expect("the plain index creates natively");
    // Duplicates stay allowed.
    port.insert_row(
        "notes",
        &[FieldValue::Integer(3), FieldValue::Text("first".into())],
    )
    .expect("a plain index allows duplicates");
    assert_eq!(named_indexes(&file.0).len(), 1);
}

#[test]
fn a_unique_index_refuses_on_duplicate_values_and_writes_nothing() {
    let (file, mut port) = opened();
    // A third row makes 'first' a duplicate value.
    port.insert_row(
        "notes",
        &[FieldValue::Integer(3), FieldValue::Text("first".into())],
    )
    .expect("seed the duplicate pair");
    let error = port
        .alter_table(
            "notes",
            SchemaChange::SetFieldProperties {
                field: "body".to_owned(),
                properties: properties_with_indexed(IndexMode::NoDuplicates),
            },
        )
        .expect_err("the duplicate guard refuses");
    let detail = error.to_string();
    assert!(
        detail.contains("2"),
        "the refusal names the count: {detail}"
    );
    assert!(
        detail.contains("body"),
        "the refusal names the column: {detail}"
    );
    // Nothing was created.
    assert!(
        named_indexes(&file.0).is_empty(),
        "{:?}",
        named_indexes(&file.0)
    );
}

#[test]
fn removing_the_index_drops_it_natively() {
    let (file, mut port) = opened();
    port.alter_table(
        "notes",
        SchemaChange::SetFieldProperties {
            field: "body".to_owned(),
            properties: properties_with_indexed(IndexMode::DuplicatesOk),
        },
    )
    .expect("create the index first");
    assert_eq!(named_indexes(&file.0).len(), 1);

    port.alter_table(
        "notes",
        SchemaChange::SetFieldProperties {
            field: "body".to_owned(),
            properties: properties_with_indexed(IndexMode::None),
        },
    )
    .expect("the index drops natively");
    assert!(
        named_indexes(&file.0).is_empty(),
        "{:?}",
        named_indexes(&file.0)
    );
    // Persisted: duplicates would even be allowed without the engine's
    // index — the row count read stays the observable.
    let rows = port
        .read_rows("notes", RowRange { start: 0, len: 10 })
        .expect("read the rows");
    assert_eq!(rows.len(), 2);
    // Persisted across reopen: still no named index.
    drop(port);
    assert!(named_indexes(&file.0).is_empty());
}

#[test]
fn the_same_index_mode_is_a_no_op() {
    let (file, mut port) = opened();
    port.alter_table(
        "notes",
        SchemaChange::SetFieldProperties {
            field: "body".to_owned(),
            properties: FieldProperties::default(),
        },
    )
    .expect("None → None stays a no-op");
    assert!(named_indexes(&file.0).is_empty());
}

#[test]
fn a_non_index_property_rewrite_still_refuses_precisely() {
    let (_file, mut port) = opened();
    let properties = FieldProperties {
        required: true,
        ..FieldProperties::default()
    };
    let error = port
        .alter_table(
            "notes",
            SchemaChange::SetFieldProperties {
                field: "body".to_owned(),
                properties,
            },
        )
        .expect_err("a property rewrite beyond indexing refuses");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
}
