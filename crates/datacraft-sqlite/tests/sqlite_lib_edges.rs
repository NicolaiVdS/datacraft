//! Edge contracts of the SQLite port surface (step 13.1, item H35).
//!
//! `sqlite_port.rs` proves the happy read/write path; this suite pins the
//! reachable refusal and failure branches of the port itself: the native
//! view surface on a read-only file and when SQLite rejects the statement,
//! the live-catalog failures of `drop_table`/`rename_table`, the precise
//! read-only and not-found answers, and the duplicate-name refusal.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::PortError;
use datacraft_core::port::*;
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-edges-{}-{n}-{stem}.sqlite",
        std::process::id()
    ))
}

/// Removes its file on drop; clears the Windows read-only attribute first so
/// the delete succeeds.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Ok(metadata) = std::fs::metadata(&self.0) {
            let mut permissions = metadata.permissions();
            if permissions.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                permissions.set_readonly(false);
                let _ = std::fs::set_permissions(&self.0, permissions);
            }
        }
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Scratch {
    fn make_read_only(&self) {
        let mut permissions = std::fs::metadata(&self.0)
            .expect("scratch metadata")
            .permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&self.0, permissions).expect("make the file read-only");
    }
}

fn database(stem: &str, schema: &str) -> Scratch {
    let path = scratch_path(stem);
    let _ = std::fs::remove_file(&path);
    let conn = rusqlite::Connection::open(&path).expect("create scratch database");
    conn.execute_batch(schema)
        .expect("populate scratch database");
    Scratch(path)
}

fn open(path: &Path) -> SqlitePort {
    let mut port = SqlitePort::new();
    port.open(path, None).expect("open scratch database");
    port
}

/// The native-view surface answers the read-only refusal on a file that
/// opened without write access, and the file stays untouched.
#[test]
fn the_native_view_surface_refuses_on_a_read_only_file() {
    let scratch = database(
        "views-ro",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);",
    );
    scratch.make_read_only();
    let mut port = open(&scratch.0);
    assert!(!port.capabilities().write_rows, "no write capability");

    let create = port
        .create_native_view("AllNotes", "SELECT * FROM notes")
        .expect_err("read-only create");
    match &create {
        PortError::Unsupported { reason } => assert!(reason.contains("read-only"), "{reason}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }

    let drop = port
        .drop_native_view("AllNotes")
        .expect_err("read-only drop");
    match &drop {
        PortError::Unsupported { reason } => assert!(reason.contains("read-only"), "{reason}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }

    assert!(
        port.native_views().expect("views").is_empty(),
        "no view inventory change"
    );
    assert_eq!(port.tables().len(), 1);
}

/// A native view statement SQLite itself rejects answers `WriteFailed`
/// with the engine's reason; the inventory stays authoritative.
#[test]
fn a_native_view_rejected_by_sqlite_answers_a_write_failure() {
    let scratch = database(
        "views-error",
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);",
    );
    let mut port = open(&scratch.0);

    // A view created outside the port after `open` — the port's inventory
    // cannot know it, so the native create collides in the engine.
    let other = rusqlite::Connection::open(&scratch.0).expect("second connection");
    other
        .execute_batch("CREATE VIEW taken AS SELECT 1;")
        .expect("external view");
    let create = port
        .create_native_view("taken", "SELECT 1")
        .expect_err("duplicate native view");
    match &create {
        PortError::WriteFailed { detail } => assert!(detail.contains("exists"), "{detail}"),
        other => panic!("expected WriteFailed, got {other:?}"),
    }

    // Dropping a view name that is a table: SQLite refuses the statement.
    let drop = port
        .drop_native_view("notes")
        .expect_err("a table is not a view");
    match &drop {
        PortError::WriteFailed { detail } => {
            assert!(detail.contains("DROP TABLE"), "{detail}");
        }
        other => panic!("expected WriteFailed, got {other:?}"),
    }

    // The port still applies a valid view afterwards.
    port.create_native_view("kept", "SELECT id FROM notes")
        .expect("valid view");
    let names: Vec<String> = port
        .native_views()
        .expect("views")
        .into_iter()
        .map(|view| view.name)
        .collect();
    assert_eq!(names, ["taken", "kept"], "creation order, engine truth");
}

/// `drop_table` and `rename_table` report the live-catalog failure when the
/// table vanished behind the port's cached inventory.
#[test]
fn drop_and_rename_report_a_catalog_that_moved_underneath() {
    let scratch = database(
        "catalog",
        "CREATE TABLE vanished (id INTEGER PRIMARY KEY);
         CREATE TABLE renamed (id INTEGER PRIMARY KEY);
         CREATE TABLE survivor (id INTEGER PRIMARY KEY);",
    );
    let mut port = open(&scratch.0);

    let other = rusqlite::Connection::open(&scratch.0).expect("second connection");
    other
        .execute_batch("DROP TABLE vanished; DROP TABLE renamed;")
        .expect("external drop");

    let drop = port.drop_table("vanished").expect_err("already dropped");
    match &drop {
        PortError::WriteFailed { detail } => {
            assert!(detail.contains("dropping table"), "{detail}");
            assert!(detail.contains("no such table"), "{detail}");
        }
        other => panic!("expected WriteFailed, got {other:?}"),
    }

    let rename = port
        .rename_table("renamed", "renamed2")
        .expect_err("already dropped");
    match &rename {
        PortError::WriteFailed { detail } => {
            assert!(detail.contains("renaming table"), "{detail}");
            assert!(detail.contains("no such table"), "{detail}");
        }
        other => panic!("expected WriteFailed, got {other:?}"),
    }

    // The untouched table still drops through the same cached catalog.
    assert_eq!(port.drop_table("survivor").expect("drop"), "survivor");
    assert_eq!(
        port.tables()
            .into_iter()
            .map(|table| table.name)
            .collect::<Vec<_>>(),
        ["vanished", "renamed"],
        "only a successful drop leaves the inventory"
    );
}

/// A read-only file refuses table drops and renames precisely and reports
/// the disabled write capabilities.
#[test]
fn a_read_only_file_refuses_drops_and_renames_precisely() {
    let scratch = database(
        "readonly-ddl",
        "CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT);
         CREATE TABLE orders (id INTEGER PRIMARY KEY);",
    );
    scratch.make_read_only();
    let mut port = open(&scratch.0);
    let caps = port.capabilities();
    assert!(!caps.write_rows, "rows");
    assert!(!caps.create_table, "create");
    assert!(!caps.drop_table, "drop");
    assert!(!caps.alter_table, "alter");
    assert!(!caps.rename_table, "rename");
    assert_eq!(port.tables().len(), 2, "reads still work");

    let drop = port.drop_table("customers").expect_err("read-only drop");
    match &drop {
        PortError::Unsupported { reason } => assert!(reason.contains("read-only"), "{reason}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }

    let rename = port
        .rename_table("orders", "purchases")
        .expect_err("read-only rename");
    match &rename {
        PortError::Unsupported { reason } => assert!(reason.contains("read-only"), "{reason}"),
        other => panic!("expected Unsupported, got {other:?}"),
    }

    assert_eq!(
        port.tables()
            .into_iter()
            .map(|table| table.name)
            .collect::<Vec<_>>(),
        ["customers", "orders"],
        "the inventory is unchanged"
    );
}

/// `rename_table` names the missing source and refuses a name another table
/// already owns; a free name still renames.
#[test]
fn rename_names_missing_and_duplicate_tables() {
    let scratch = database(
        "rename-edges",
        "CREATE TABLE alpha (id INTEGER PRIMARY KEY);
         CREATE TABLE beta (id INTEGER PRIMARY KEY);",
    );
    let mut port = open(&scratch.0);

    let missing = port
        .rename_table("gamma", "delta")
        .expect_err("no such table");
    assert!(
        matches!(missing, PortError::TableNotFound(ref name) if name == "gamma"),
        "{missing:?}"
    );

    let duplicate = port
        .rename_table("alpha", "beta")
        .expect_err("duplicate name");
    match &duplicate {
        PortError::WriteFailed { detail } => assert!(detail.contains("duplicate"), "{detail}"),
        other => panic!("expected WriteFailed, got {other:?}"),
    }

    assert_eq!(
        port.rename_table("alpha", "gamma").expect("free name"),
        "gamma"
    );
    let names: Vec<String> = port.tables().into_iter().map(|table| table.name).collect();
    assert_eq!(names, ["gamma", "beta"], "the inventory follows the rename");
}
