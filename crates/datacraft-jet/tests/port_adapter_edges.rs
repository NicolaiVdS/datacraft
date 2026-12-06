//! Port-adapter refusal and degradation edges (phase 116 coverage, item H63).
//!
//! The happy paths live in `port_adapter.rs`, `jet_capabilities.rs` and the
//! write suites; this file pins the answers a client sees when an operation
//! cannot be honoured: creation families the Jet writer does not own, writes
//! without a session, unknown tables, name collisions, a stale catalog
//! reference and a database whose VBA project cannot be extracted. Every
//! assertion is on data or an error value, never on a log line. Writes run on
//! private copies — the fixtures stay immutable evidence.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, SchemaChange};
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind};
use datacraft_jet::jet::Jet4TableReader;
use datacraft_jet::jet::access::AccessStorage;
use datacraft_jet::port_adapter::Jet4Port;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-jet-port-edges-{}-{n}-{stem}",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn scratch_copy(name: &str, stem: &str) -> Scratch {
    let path = scratch_path(stem);
    std::fs::copy(fixture(name), &path).expect("copy the fixture");
    Scratch(path)
}

fn add_field() -> SchemaChange {
    SchemaChange::AddField {
        field: FieldDef::new("probe", FieldKind::Number(NumericKind::LongInteger)),
    }
}

/// File creation is offered for Jet4 only (ADR-7); every other family is a
/// precise `Unsupported` that names the reason and leaves no file behind.
#[test]
fn create_database_refuses_every_family_the_jet_writer_does_not_own() {
    let mut port = Jet4Port::new();
    let cases = [
        (DatabaseFormat::Jet3, "Jet3"),
        (DatabaseFormat::Ace, "ACE"),
        (DatabaseFormat::Sqlite, "SQLite"),
        (DatabaseFormat::Csv, "CSV"),
        // `DatabaseFormat` is non_exhaustive: an unknown-to-this-build family
        // must still answer one precise sentence, never a wildcard guess.
        (DatabaseFormat::Excel, "Excel"),
    ];
    for (format, needle) in cases {
        let path = scratch_path("create-refusal.mdb");
        let error = port
            .create_database(&path, format)
            .expect_err("this family is not created by the Jet backend");
        assert!(!path.exists(), "{format:?} must not leave a file behind");
        let reason = match error {
            PortError::Unsupported { reason } => reason,
            other => panic!("{format:?} must answer Unsupported, got {other:?}"),
        };
        assert!(reason.contains(needle), "{format:?}: {reason}");
    }
}

/// A destination directory that does not exist surfaces as a write failure
/// that names the path — creation never fails silently.
#[test]
fn create_database_reports_a_missing_directory_as_a_write_failure() {
    let mut port = Jet4Port::new();
    let missing = scratch_path("missing-dir");
    let path = missing.join("created.mdb");
    let error = port
        .create_database(&path, DatabaseFormat::Jet4)
        .expect_err("a missing directory cannot hold the new file");
    assert!(!missing.exists(), "the writer never creates the directory");
    match error {
        PortError::WriteFailed { detail } => {
            assert!(detail.contains("created.mdb"), "{detail}");
        }
        other => panic!("expected WriteFailed, got {other:?}"),
    }
}

/// Schema edits need a session; without one the adapter answers the shared
/// "no database is open" refusal and an empty native-query inventory.
#[test]
fn schema_edits_without_a_session_answer_no_database() {
    let mut port = Jet4Port::new();
    let error = port
        .alter_table("Any", add_field())
        .expect_err("no session");
    assert!(
        matches!(&error, PortError::Unsupported { reason } if reason == "no database is open"),
        "{error:?}"
    );
    let error = port.rename_table("Any", "Other").expect_err("no session");
    assert!(
        matches!(&error, PortError::Unsupported { reason } if reason == "no database is open"),
        "{error:?}"
    );
    assert!(
        port.native_queries()
            .expect("inventory without a session")
            .is_empty(),
        "no reader means no native queries, not an error"
    );
}

/// An unknown table name is `TableNotFound` on both schema paths; the
/// catalog is not touched by the refusal.
#[test]
fn unknown_tables_are_not_found_on_alter_and_rename() {
    let scratch = scratch_copy("testV2000.mdb", "unknown.mdb");
    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("the copy opens");
    let before = port.tables();
    let error = port
        .alter_table("Ghost", add_field())
        .expect_err("unknown table");
    assert!(
        matches!(&error, PortError::TableNotFound(name) if name == "Ghost"),
        "{error:?}"
    );
    let error = port
        .rename_table("Ghost", "Other")
        .expect_err("unknown table");
    assert!(
        matches!(&error, PortError::TableNotFound(name) if name == "Ghost"),
        "{error:?}"
    );
    assert_eq!(port.tables(), before, "a refusal leaves the catalog intact");
}

/// A rename whose target only differs in case from an existing table is a
/// duplicate: refused before the writer runs, with the catalog unchanged.
#[test]
fn rename_to_an_existing_table_name_is_refused() {
    let scratch = scratch_copy("testV2000.mdb", "duplicate.mdb");
    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("the copy opens");
    let before = port.tables();
    assert!(
        before.iter().any(|table| table.name == "Table2"),
        "the fixture carries the collision target: {:?}",
        before.iter().map(|t| &t.name).collect::<Vec<_>>()
    );
    let error = port
        .rename_table("Table1", "table2")
        .expect_err("the target exists case-insensitively");
    match error {
        PortError::WriteFailed { detail } => {
            assert!(detail.contains("duplicate"), "{detail}");
        }
        other => panic!("expected WriteFailed, got {other:?}"),
    }
    assert_eq!(port.tables(), before, "the refused rename changed nothing");
}

/// A catalog row whose `Id` no longer resolves to a TDEF page is a stale
/// reference: the table is skipped, the rest of the database still opens.
#[test]
fn a_table_with_a_stale_tdef_reference_is_skipped_but_the_rest_opens() {
    let mut bytes = std::fs::read(fixture("testV2000.mdb")).expect("fixture");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let page = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == "Table2")
        .and_then(|entry| entry.tdef_page)
        .expect("Table2 has a TDEF page");
    // Flip the page-type byte: the scan no longer sees a TDEF, so the
    // catalog row keeps a name but loses its addressable definition.
    bytes[page as usize * 4096] = 0x00;
    let scratch = Scratch(scratch_path("stale.mdb"));
    std::fs::write(&scratch.0, &bytes).expect("write the damaged copy");

    let mut port = Jet4Port::new();
    port.open(&scratch.0, None)
        .expect("a stale catalog row is skipped, not fatal");
    let names: Vec<String> = port.tables().into_iter().map(|t| t.name).collect();
    assert!(!names.contains(&"Table2".to_owned()), "{names:?}");
    for survivor in ["Table1", "Table3", "Table4"] {
        assert!(names.contains(&survivor.to_owned()), "{names:?}");
    }
    assert!(
        matches!(
            port.row_count("Table2"),
            Err(PortError::TableNotFound(name)) if name == "Table2"
        ),
        "the stale table is not addressable"
    );
}

/// A VBA project that cannot be extracted degrades: the database still
/// opens, the project call answers a precise `Unsupported`, and the macro
/// inventory keeps working. Fixture: the ACE template's `dir` stream.
#[test]
fn a_broken_vba_project_does_not_block_the_open() {
    let mut bytes = std::fs::read(fixture("testV2007.accdb")).expect("fixture");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let storage = AccessStorage::read(&reader)
        .expect("storage tree decodes")
        .expect("the ACE template carries a storage tree");
    let dir = vba_dir_stream(&storage);
    let at = bytes
        .windows(32)
        .position(|window| window == &dir[..32])
        .expect("the dir stream bytes are stored verbatim in the file");
    bytes[at..at + 4].fill(0);
    let scratch = Scratch(scratch_path("broken-vba.accdb"));
    std::fs::write(&scratch.0, &bytes).expect("write the damaged copy");

    let mut port = Jet4Port::new();
    port.open(&scratch.0, None)
        .expect("the extraction failure must not block the open");
    let error = port
        .vba_project()
        .expect_err("the damaged container cannot decode");
    match error {
        PortError::Unsupported { reason } => {
            assert!(reason.contains("VBA compressed container"), "{reason}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
    port.macros().expect("the macro inventory still reads");
    assert!(!port.tables().is_empty(), "the catalog still reads");
}

/// The compressed `dir` stream of the VBA project (child of the `VBA`
/// storage, below any `VBAProject` storage).
fn vba_dir_stream(storage: &AccessStorage) -> Vec<u8> {
    let vba = storage.entry("VBA").expect("VBA storage");
    let mut pending = vec![vba.id];
    while let Some(id) = pending.pop() {
        for child in storage.children(id) {
            if child.entry_type == AccessStorage::TYPE_STORAGE {
                pending.push(child.id);
            } else if child.name.eq_ignore_ascii_case("dir") {
                return child.data.clone();
            }
        }
    }
    panic!("the fixture's VBA project has no dir stream");
}
