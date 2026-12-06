//! SQLite field-alteration edges (phase 108, step 108.1): every refusal
//! the native path answers precisely — no open database, a read-only
//! file, duplicate or invalid field names, absent fields and a table
//! changed behind the port — plus the exact diagnostics they carry.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, RowRange, SchemaChange};
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, NumericKind, TableDef,
};
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-alter-edges-{}-{n}-{stem}.sqlite",
        std::process::id()
    ))
}

/// Temp-file guard: restores the permissions it changed before deleting.
struct Scratch {
    path: PathBuf,
    original: Option<std::fs::Permissions>,
}

impl Scratch {
    fn new(stem: &str) -> Self {
        Self {
            path: scratch_path(stem),
            original: None,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    /// Marks the file read-only; `Drop` puts the permissions back.
    fn lock(mut self) -> Self {
        let original = std::fs::metadata(&self.path)
            .expect("metadata of the scratch file")
            .permissions();
        let mut locked = original.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&self.path, locked).expect("lock the scratch file");
        self.original = Some(original);
        self
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(original) = self.original.take() {
            let _ = std::fs::set_permissions(&self.path, original);
        }
        let _ = std::fs::remove_file(&self.path);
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

/// A populated database, closed again so the caller owns the file alone.
fn populated(stem: &str) -> Scratch {
    let file = Scratch::new(stem);
    let mut port = SqlitePort::new();
    port.create_database(file.path(), DatabaseFormat::Sqlite)
        .expect("create the scratch database");
    port.open(file.path(), None)
        .expect("open the scratch database");
    port.create_table(&notes_table()).expect("create the table");
    port.insert_row(
        "notes",
        &[FieldValue::Integer(1), FieldValue::Text("hello".into())],
    )
    .expect("seed a row");
    port.close();
    file
}

fn opened(file: &Scratch) -> SqlitePort {
    let mut port = SqlitePort::new();
    port.open(file.path(), None)
        .expect("open the scratch database");
    port
}

fn text_field(name: &str) -> FieldDef {
    FieldDef::new(name, FieldKind::Text { max_len: 20 })
}

#[test]
fn altering_without_an_open_database_reports_no_database() {
    let mut port = SqlitePort::new();
    let error = port
        .alter_table(
            "notes",
            SchemaChange::AddField {
                field: text_field("extra"),
            },
        )
        .expect_err("an unattached port has nothing to alter");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
    assert!(error.to_string().contains("no database is open"), "{error}");
}

#[test]
fn altering_a_read_only_file_refuses_precisely() {
    let file = populated("readonly").lock();
    let mut port = opened(&file);
    for change in [
        SchemaChange::AddField {
            field: text_field("extra"),
        },
        SchemaChange::RenameField {
            field: "body".to_owned(),
            new_name: "text".to_owned(),
        },
        SchemaChange::SetFieldProperties {
            field: "body".to_owned(),
            properties: FieldProperties::default(),
        },
    ] {
        let error = port
            .alter_table("notes", change.clone())
            .expect_err("a read-only file cannot be altered");
        assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
        assert!(error.to_string().contains("read-only"), "{error}");
    }
    // The file is untouched: the same shape and row after the refusals.
    let rows = port
        .read_rows("notes", RowRange { start: 0, len: 10 })
        .expect("read the rows");
    assert_eq!(rows[0].len(), 2, "{rows:?}");
}

#[test]
fn adding_a_field_whose_name_already_exists_refuses_precisely() {
    let file = populated("duplicate-add");
    let mut port = opened(&file);
    // Case-insensitive, like every other name comparison in the port.
    let error = port
        .alter_table(
            "notes",
            SchemaChange::AddField {
                field: text_field("BODY"),
            },
        )
        .expect_err("a duplicate column name is refused before the DDL");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("already has a field named"), "{detail}");
    let definition = port
        .tables()
        .into_iter()
        .find(|table| table.name == "notes")
        .expect("the table definition");
    assert_eq!(definition.fields.len(), 2, "{definition:?}");
}

#[test]
fn adding_a_field_with_an_invalid_name_refuses_precisely() {
    let file = populated("invalid-add");
    let mut port = opened(&file);
    let error = port
        .alter_table(
            "notes",
            SchemaChange::AddField {
                field: text_field("   "),
            },
        )
        .expect_err("a blank name fails the field validation");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("invalid field"), "{detail}");
    assert!(detail.contains("names must not be empty"), "{detail}");
}

#[test]
fn renaming_an_absent_field_refuses_precisely() {
    let file = populated("rename-absent");
    let mut port = opened(&file);
    let error = port
        .alter_table(
            "notes",
            SchemaChange::RenameField {
                field: "ghost".to_owned(),
                new_name: "text".to_owned(),
            },
        )
        .expect_err("only an existing field can be renamed");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("ghost"), "{detail}");
    assert!(detail.contains("not found"), "{detail}");
}

#[test]
fn renaming_onto_an_existing_field_name_refuses_precisely() {
    let file = populated("rename-collision");
    let mut port = opened(&file);
    let error = port
        .alter_table(
            "notes",
            SchemaChange::RenameField {
                field: "body".to_owned(),
                new_name: "ID".to_owned(),
            },
        )
        .expect_err("a rename must not create a duplicate column");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("already has a field named"), "{detail}");
    let definition = port
        .tables()
        .into_iter()
        .find(|table| table.name == "notes")
        .expect("the table definition");
    assert_eq!(definition.fields[1].name, "body", "{definition:?}");
}

#[test]
fn setting_the_properties_of_an_absent_field_refuses_precisely() {
    let file = populated("properties-absent");
    let mut port = opened(&file);
    let error = port
        .alter_table(
            "notes",
            SchemaChange::SetFieldProperties {
                field: "ghost".to_owned(),
                properties: FieldProperties::default(),
            },
        )
        .expect_err("only an existing field carries properties");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("ghost"), "{detail}");
    assert!(detail.contains("not found"), "{detail}");
}

#[test]
fn a_table_dropped_behind_the_port_reports_a_precise_write_failure() {
    let file = populated("external-drop");
    let mut port = opened(&file);
    // A second writer removes the table; the port's cached shape is stale
    // and its ALTER TABLE lands on nothing.
    {
        let other = rusqlite::Connection::open(file.path()).expect("second connection");
        other
            .execute_batch("DROP TABLE notes;")
            .expect("drop the table behind the port");
    }
    let error = port
        .alter_table(
            "notes",
            SchemaChange::AddField {
                field: text_field("extra"),
            },
        )
        .expect_err("the DDL fails on the missing table");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    let detail = error.to_string();
    assert!(detail.contains("ALTER TABLE ADD COLUMN"), "{detail}");
    assert!(detail.contains("notes"), "{detail}");
    // The cached definition did not grow a column the file never received.
    let definition = port
        .tables()
        .into_iter()
        .find(|table| table.name == "notes")
        .expect("the stale definition stays");
    assert_eq!(definition.fields.len(), 2, "{definition:?}");
}
