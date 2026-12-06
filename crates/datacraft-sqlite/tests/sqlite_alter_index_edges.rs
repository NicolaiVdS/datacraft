//! SQLite index-only property rewrites (phase 108, step 108.2): the
//! physical index state — not the cached property — decides what a change
//! means, so a multi-column index never stands for a column and an
//! already-present physical index never blocks the requested mode.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::SchemaChange;
use datacraft_core::port::*;
use datacraft_core::schema::{FieldProperties, FieldValue, IndexMode};
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-index-edges-{}-{n}-{stem}.sqlite",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A database written by a raw connection: constraint indexes and
/// multi-column indexes need DDL the domain vocabulary cannot express.
fn fixture(stem: &str, schema: &str) -> Scratch {
    let path = scratch_path(stem);
    let _ = std::fs::remove_file(&path);
    let conn = rusqlite::Connection::open(&path).expect("create the scratch database");
    conn.execute_batch(schema).expect("populate the schema");
    drop(conn);
    Scratch(path)
}

fn opened(file: &Scratch) -> SqlitePort {
    let mut port = SqlitePort::new();
    port.open(&file.0, None).expect("open the scratch database");
    port
}

/// Index objects on `table` as `(name, unique)` in creation order.
fn index_objects(path: &Path, table: &str) -> Vec<(String, bool)> {
    let conn = rusqlite::Connection::open(path).expect("sqlite connection");
    let mut statement = conn
        .prepare("SELECT name, \"unique\" FROM pragma_index_list(?) ORDER BY seq")
        .expect("prepare");
    let rows = statement
        .query_map([table], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? != 0))
        })
        .expect("query");
    rows.map(Result::unwrap).collect()
}

/// Named (DataCraft-created or explicit) indexes, automatic ones excluded.
fn named_indexes(path: &Path, table: &str) -> Vec<String> {
    index_objects(path, table)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| !name.starts_with("sqlite_autoindex_"))
        .collect()
}

fn set_indexed(indexed: IndexMode) -> SchemaChange {
    SchemaChange::SetFieldProperties {
        field: "body".to_owned(),
        properties: FieldProperties {
            indexed,
            ..FieldProperties::default()
        },
    }
}

#[test]
fn a_multi_column_index_does_not_stand_for_the_column() {
    let file = fixture(
        "composite",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT, extra TEXT);
         CREATE INDEX idx_pair ON notes (body, extra);",
    );
    let mut port = opened(&file);
    port.alter_table("notes", set_indexed(IndexMode::DuplicatesOk))
        .expect("a composite index never counts as the single-column index");
    assert_eq!(
        named_indexes(&file.0, "notes"),
        ["idx_notes_body", "idx_pair"],
        "the single-column index is created next to the composite one"
    );
    // The physical index now answers `DuplicatesOk`: the same rewrite is a
    // no-op and creates nothing.
    port.alter_table("notes", set_indexed(IndexMode::DuplicatesOk))
        .expect("an unchanged index mode stays a no-op");
    assert_eq!(
        named_indexes(&file.0, "notes"),
        ["idx_notes_body", "idx_pair"]
    );
    // A plain index allows duplicate values.
    for (id, body) in [(5, "same"), (6, "same")] {
        port.insert_row(
            "notes",
            &[
                FieldValue::Integer(id),
                FieldValue::Text(body.into()),
                FieldValue::Null,
            ],
        )
        .expect("a plain index allows duplicates");
    }
}

#[test]
fn removing_the_column_index_keeps_the_constraint_indexes() {
    let file = fixture(
        "drop",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT UNIQUE, extra TEXT);
         CREATE INDEX idx_notes_extra ON notes (extra);
         INSERT INTO notes (body, extra) VALUES ('shared', 'x');",
    );
    let mut port = opened(&file);
    port.alter_table(
        "notes",
        SchemaChange::SetFieldProperties {
            field: "extra".to_owned(),
            properties: FieldProperties::default(),
        },
    )
    .expect("the named index on extra drops");
    let objects = index_objects(&file.0, "notes");
    let named: Vec<&str> = objects
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !name.starts_with("sqlite_autoindex_"))
        .collect();
    assert!(named.is_empty(), "{objects:?}");
    assert_eq!(
        objects
            .iter()
            .filter(|(name, _)| name.starts_with("sqlite_autoindex_"))
            .count(),
        1,
        "the UNIQUE constraint index belongs to the table and stays: {objects:?}"
    );
    let error = port
        .insert_row(
            "notes",
            &[
                FieldValue::Integer(2),
                FieldValue::Text("shared".into()),
                FieldValue::Text("y".into()),
            ],
        )
        .expect_err("the constraint index still enforces uniqueness");
    assert!(
        error.to_string().to_uppercase().contains("UNIQUE"),
        "{error:?}"
    );
}

#[test]
fn a_unique_column_index_makes_the_same_rewrite_a_no_op() {
    // The physical index answers `NoDuplicates` once created, so the
    // repeated rewrite must not create a second index or fail.
    let file = fixture(
        "idempotent",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT, extra TEXT);
         INSERT INTO notes (body) VALUES ('one'), ('two');",
    );
    let mut port = opened(&file);
    for _ in 0..2 {
        port.alter_table("notes", set_indexed(IndexMode::NoDuplicates))
            .expect("the mode is created once and then reported as present");
    }
    let objects = index_objects(&file.0, "notes");
    assert_eq!(
        objects,
        [("idx_notes_body".to_owned(), true)],
        "{objects:?}"
    );
    let error = port
        .insert_row(
            "notes",
            &[
                FieldValue::Integer(3),
                FieldValue::Text("one".into()),
                FieldValue::Null,
            ],
        )
        .expect_err("the unique index still rejects the duplicate");
    assert!(
        error.to_string().to_uppercase().contains("UNIQUE"),
        "{error:?}"
    );
}

#[test]
fn a_plain_index_created_elsewhere_does_not_block_the_unique_upgrade() {
    // The physical state decides: `body` already carries a plain index,
    // so the `NoDuplicates` rewrite must add its own unique index rather
    // than treat the mode as already present.
    let file = fixture(
        "upgrade",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT, extra TEXT);
         CREATE INDEX idx_legacy_body ON notes (body);
         INSERT INTO notes (body) VALUES ('one'), ('two');",
    );
    let mut port = opened(&file);
    port.alter_table("notes", set_indexed(IndexMode::NoDuplicates))
        .expect("the unique index is created next to the plain one");
    let objects = index_objects(&file.0, "notes");
    let unique = objects
        .iter()
        .find(|(name, _)| name == "idx_notes_body")
        .expect("the DataCraft-named unique index");
    assert!(unique.1, "the created index is unique: {objects:?}");
    let error = port
        .insert_row(
            "notes",
            &[
                FieldValue::Integer(3),
                FieldValue::Text("one".into()),
                FieldValue::Null,
            ],
        )
        .expect_err("the unique index now rejects the duplicate");
    assert!(
        error.to_string().to_uppercase().contains("UNIQUE"),
        "{error:?}"
    );
}

#[test]
fn a_constraint_index_is_never_counted_or_dropped() {
    // A UNIQUE column carries an automatic constraint index (`sqlite_autoindex_*`);
    // it belongs to the table's own DDL and must never stand for the managed
    // column index or be dropped when the property is cleared.
    let file = fixture(
        "constraint",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT UNIQUE);",
    );
    let mut port = opened(&file);
    port.alter_table("notes", set_indexed(IndexMode::None))
        .expect("clearing the property is a no-op over a constraint index");
    assert!(
        named_indexes(&file.0, "notes").is_empty(),
        "no managed index is created or removed"
    );
    for (id, body) in [(1, "same"), (2, "same")] {
        let inserted = port.insert_row(
            "notes",
            &[FieldValue::Integer(id), FieldValue::Text(body.into())],
        );
        assert_eq!(
            inserted.is_ok(),
            id == 1,
            "the UNIQUE constraint still rejects the duplicate"
        );
    }
}

#[test]
fn changing_the_uniqueness_replaces_the_index() {
    // The index name is stable per column: an upgrade to NoDuplicates and a
    // downgrade back to DuplicatesOk must recreate the object, never keep the
    // old uniqueness behind the same name.
    let file = fixture(
        "upgrade",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);",
    );
    let mut port = opened(&file);
    port.insert_row(
        "notes",
        &[FieldValue::Integer(1), FieldValue::Text("a".into())],
    )
    .expect("seed a row");
    port.alter_table("notes", set_indexed(IndexMode::DuplicatesOk))
        .expect("create the plain index");
    port.alter_table("notes", set_indexed(IndexMode::NoDuplicates))
        .expect("upgrade to a unique index");
    assert!(
        port.insert_row(
            "notes",
            &[FieldValue::Integer(2), FieldValue::Text("a".into())]
        )
        .is_err(),
        "the upgraded index enforces uniqueness"
    );
    port.alter_table("notes", set_indexed(IndexMode::DuplicatesOk))
        .expect("downgrade to a plain index");
    port.insert_row(
        "notes",
        &[FieldValue::Integer(3), FieldValue::Text("a".into())],
    )
    .expect("the downgraded index allows duplicates again");
}
