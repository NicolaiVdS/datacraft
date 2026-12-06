//! SQLite native field alterations (phase 108, step 108.1; roadmap §19
//! stage 2): `ADD COLUMN` and `RENAME COLUMN` run natively through the
//! dialect's own `ALTER TABLE` — no table rebuild — and persist across
//! reopen. Every change the dialect cannot answer (a drop, a property
//! rewrite, a required or AutoNumber add) refuses precisely, so the
//! capability flag can honestly report the surface.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{PortError, RowRange, SchemaChange};
use datacraft_core::schema::{
    AutoKind, FieldDef, FieldKind, FieldProperties, FieldValue, NumericKind, TableDef,
};
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-alter-{}-{n}-{stem}.sqlite",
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

/// A fresh database with one table and one seeded row.
fn opened() -> (Scratch, SqlitePort) {
    let file = Scratch(scratch_path("db"));
    let mut port = SqlitePort::new();
    port.create_database(&file.0, datacraft_core::port::DatabaseFormat::Sqlite)
        .expect("create the scratch database");
    port.open(&file.0, None).expect("open the scratch database");
    port.create_table(&notes_table()).expect("create the table");
    port.insert_row(
        "notes",
        &[FieldValue::Integer(1), FieldValue::Text("hello".into())],
    )
    .expect("seed a row");
    (file, port)
}

fn field(name: &str, kind: FieldKind, properties: FieldProperties) -> FieldDef {
    FieldDef {
        name: name.to_owned(),
        kind,
        properties,
    }
}

#[test]
fn an_add_field_appends_the_column_natively_and_persists() {
    let (file, mut port) = opened();
    port.alter_table(
        "notes",
        SchemaChange::AddField {
            field: field(
                "extra",
                FieldKind::Text { max_len: 30 },
                FieldProperties::default(),
            ),
        },
    )
    .expect("the native ADD COLUMN succeeds");
    // The definition carries the appended field; the seeded row reads
    // Null in it.
    let def = port
        .tables()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case("notes"))
        .expect("the table definition");
    assert_eq!(def.fields.len(), 3, "{def:?}");
    assert_eq!(def.fields[2].name, "extra");
    let rows = port
        .read_rows("notes", RowRange { start: 0, len: 10 })
        .expect("read the rows");
    assert_eq!(rows[0][2], FieldValue::Null, "{rows:?}");
    // Persisted across reopen.
    let path = file.0.clone();
    drop(port);
    let mut port = SqlitePort::new();
    port.open(&path, None).expect("reopen");
    let rows = port
        .read_rows("notes", RowRange { start: 0, len: 10 })
        .expect("read the rows after reopen");
    assert_eq!(rows[0].len(), 3, "the column persisted: {rows:?}");
}

#[test]
fn a_required_add_field_refuses_precisely() {
    // Existing rows read what ADD COLUMN gives them — a NOT NULL column
    // without a storage default cannot satisfy them, and DataCraft keeps
    // defaults as insert-time expressions, not DDL literals.
    let (_file, mut port) = opened();
    let properties = FieldProperties {
        required: true,
        ..FieldProperties::default()
    };
    let error = port
        .alter_table(
            "notes",
            SchemaChange::AddField {
                field: field("extra", FieldKind::Text { max_len: 30 }, properties),
            },
        )
        .expect_err("a required add must refuse");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("required"), "{detail}");
}

#[test]
fn an_autonumber_add_field_refuses_precisely() {
    // SQLite cannot add a primary key column to an existing table.
    let (_file, mut port) = opened();
    let error = port
        .alter_table(
            "notes",
            SchemaChange::AddField {
                field: field(
                    "counter",
                    FieldKind::AutoNumber(AutoKind::LongInteger),
                    FieldProperties::default(),
                ),
            },
        )
        .expect_err("an AutoNumber add must refuse");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
}

#[test]
fn a_rename_field_rewrites_the_column_in_place() {
    let (file, mut port) = opened();
    port.alter_table(
        "notes",
        SchemaChange::RenameField {
            field: "body".to_owned(),
            new_name: "text".to_owned(),
        },
    )
    .expect("the native RENAME COLUMN succeeds");
    let rows = port
        .read_rows("notes", RowRange { start: 0, len: 10 })
        .expect("read the rows");
    assert_eq!(
        rows[0][1],
        FieldValue::Text("hello".into()),
        "the data survives the rename: {rows:?}"
    );
    // Persisted across reopen.
    let path = file.0.clone();
    drop(port);
    let mut port = SqlitePort::new();
    port.open(&path, None).expect("reopen");
    let def = port
        .tables()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case("notes"))
        .expect("the table definition");
    assert_eq!(def.fields[1].name, "text", "{def:?}");
}

#[test]
fn a_drop_field_and_a_property_rewrite_refuse_precisely() {
    let (_file, mut port) = opened();
    let error = port
        .alter_table(
            "notes",
            SchemaChange::DropField {
                field: "body".to_owned(),
            },
        )
        .expect_err("a drop must refuse");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
    // An index-only change with the same mode is a no-op (108.2); a
    // rewrite beyond the index still refuses.
    let error = port
        .alter_table(
            "notes",
            SchemaChange::SetFieldProperties {
                field: "body".to_owned(),
                properties: FieldProperties {
                    required: true,
                    ..FieldProperties::default()
                },
            },
        )
        .expect_err("a property rewrite beyond the index must refuse");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
}

#[test]
fn the_writable_capability_reports_the_alter_surface() {
    let (_file, port) = opened();
    let caps = port.capabilities();
    assert!(
        caps.alter_table,
        "SQLite alters fields natively now — the flag is honest"
    );
    assert_eq!(
        caps.alter_table, caps.create_table,
        "alter rides the write session state"
    );
}
