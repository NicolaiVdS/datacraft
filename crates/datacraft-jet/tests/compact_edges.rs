//! Compact edge paths (phase 95, step 95.2; item M126 follow-up).
//!
//! Compact refuses precisely instead of writing over a file it cannot
//! rebuild: a locked session never writes, a password/protection state it
//! cannot read is a refusal, and a read-only target is not replaced. The
//! verification step also sorts the relationship inventory before it
//! compares, so a database with several relationships must come back with
//! exactly the same set.
//!
//! Every refusal asserts the untouched source bytes; the successful case
//! asserts the rows and the relationship set through the public port.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, Relationship, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::port_adapter::Jet4Port;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

fn scratch_path(stem: &str, extension: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-compact-edges-{}-{n}-{stem}.{extension}",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn copy_of(name: &str, stem: &str) -> Scratch {
    let path = scratch_path(stem, name.rsplit('.').next().unwrap_or("mdb"));
    std::fs::copy(fixture(name), &path).expect("copy the fixture");
    Scratch(path)
}

fn long_int(name: &str) -> FieldDef {
    FieldDef::new(name, FieldKind::Number(NumericKind::LongInteger))
}

fn relationship(table: &str, column: &str, related: &str, related_column: &str) -> Relationship {
    Relationship {
        table: table.into(),
        column: column.into(),
        related_table: related.into(),
        related_column: related_column.into(),
        cascade_delete: false,
        cascade_update: false,
    }
}

/// A Jet4 database with four tables and three relationships, linked across
/// them so the sorted inventory has something to order.
fn linked_database(path: &Path) {
    let mut port = Jet4Port::new();
    port.create_database(path, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(path, None).expect("open the scratch database");
    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        port.create_table(&TableDef::new(name, vec![long_int("id"), long_int("link")]))
            .expect("create the table");
    }
    port.insert_row("Alpha", &[FieldValue::Integer(1), FieldValue::Integer(0)])
        .expect("alpha row");
    port.insert_row("Beta", &[FieldValue::Integer(1), FieldValue::Integer(1)])
        .expect("beta row");
    for (table, related) in [("Beta", "Alpha"), ("Gamma", "Alpha"), ("Delta", "Beta")] {
        port.create_relationship(&relationship(table, "link", related, "id"))
            .expect("create the relationship");
    }
}

fn table_names(port: &Jet4Port) -> Vec<String> {
    port.tables().into_iter().map(|table| table.name).collect()
}

#[test]
fn compact_sorts_and_keeps_every_relationship() {
    let scratch = Scratch(scratch_path("linked", "mdb"));
    linked_database(&scratch.0);

    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("open before compact");
    let before = port.relationships().expect("relationships before");
    assert_eq!(before.len(), 3, "three relationships to order");
    port.compact().expect("compact a linked database");
    let after = port.relationships().expect("relationships after");

    let sorted = |mut inventory: Vec<Relationship>| {
        inventory.sort_by(|a, b| {
            (&a.table, &a.column, &a.related_table, &a.related_column).cmp(&(
                &b.table,
                &b.column,
                &b.related_table,
                &b.related_column,
            ))
        });
        inventory
    };
    assert_eq!(
        after,
        sorted(after.clone()),
        "the rebuilt file stores the inventory in sorted order"
    );
    assert_eq!(
        sorted(after),
        sorted(before),
        "the relationship set survives compact"
    );
    let mut names = table_names(&port);
    names.sort();
    assert_eq!(
        names,
        vec!["Alpha", "Beta", "Delta", "Gamma"],
        "every table survives"
    );
    port.close();

    // The swapped file is a real file: rows read back through a fresh session.
    let mut reopened = Jet4Port::new();
    reopened
        .open(&scratch.0, None)
        .expect("reopen the compacted file");
    let beta = reopened
        .read_rows(
            "Beta",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read Beta");
    assert_eq!(beta.len(), 1, "the row survives");
    assert_eq!(beta[0][1], FieldValue::Integer(1), "the link stays");
}

#[test]
fn compact_refuses_a_session_with_an_access_lock_file() {
    let scratch = copy_of("testV2000.mdb", "locked");
    let lock = scratch.0.with_extension("ldb");
    std::fs::write(&lock, b"lock").expect("write the lock file");
    let mut port = Jet4Port::new();
    let opened = port.open(&scratch.0, None).expect("open with a lock file");
    assert!(
        opened.lock_file.is_some(),
        "the session reports the lock: {opened:?}"
    );
    let before = std::fs::read(&scratch.0).expect("bytes");

    let error = port.compact().expect_err("a locked session never writes");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
    let message = error.to_string();
    assert!(message.contains("lock file"), "{message}");
    assert_eq!(
        std::fs::read(&scratch.0).expect("bytes"),
        before,
        "the refusal leaves the file untouched"
    );
    let _ = std::fs::remove_file(&lock);
}

#[test]
fn compact_reports_a_read_only_target_and_keeps_it() {
    let scratch = copy_of("testV2000.mdb", "readonly");
    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("open the copy");
    let before = std::fs::read(&scratch.0).expect("bytes");
    let original = std::fs::metadata(&scratch.0)
        .expect("metadata")
        .permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&scratch.0, read_only).expect("mark the file read-only");

    let error = port
        .compact()
        .expect_err("a read-only target is not replaced");
    assert!(matches!(error, PortError::WriteFailed { .. }), "{error:?}");
    assert!(
        error.to_string().to_ascii_lowercase().contains("read-only"),
        "{error}"
    );

    std::fs::set_permissions(&scratch.0, original).expect("restore the permissions");
    assert_eq!(
        std::fs::read(&scratch.0).expect("bytes"),
        before,
        "the staged file never replaced the source"
    );
}
