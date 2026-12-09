//! In-place commit and rollback-journal contracts (phase 153, step 153.1;
//! item M171).
//!
//! Every test works on a private copy of a pinned fixture (fixtures are
//! immutable evidence, docs/TESTING.md §4). The journal format itself is
//! pinned by the unit contracts in `jet/journal/tests.rs`; these tests prove
//! the port commits through it and never leaves one behind on success.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_jet::port_adapter::Jet4Port;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

fn scratch_copy(name: &str, stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "datacraft-jet-journal-{}-{n}-{stem}.mdb",
        std::process::id()
    ));
    std::fs::copy(fixture(name), &path).expect("copy the fixture");
    path
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let mut journal = self.0.as_os_str().to_os_string();
        journal.push(".datacraft-journal");
        let _ = std::fs::remove_file(PathBuf::from(journal));
    }
}

fn journal(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".datacraft-journal");
    PathBuf::from(name)
}

fn sha(path: &Path) -> Vec<u8> {
    std::fs::read(path).expect("read the database")
}

fn opened(path: &Path) -> Jet4Port {
    let mut port = Jet4Port::new();
    port.open(path, None).expect("open the fixture copy");
    port
}

#[test]
fn a_clean_commit_leaves_no_journal_and_keeps_the_file_length() {
    let scratch = Scratch(scratch_copy("testV2000.mdb", "clean"));
    let before = sha(&scratch.0);
    let length = before.len();
    let mut port = opened(&scratch.0);
    let rows = port
        .read_rows("Table1", RowRange { start: 0, len: 10 })
        .expect("read rows");
    assert!(!rows.is_empty(), "the fixture carries rows");
    // A same-width update keeps the length and must not leave a journal or a
    // staging sibling behind.
    port.update_row("Table1", 0, &rows[0])
        .expect("update row 0");
    port.close();

    assert!(
        !journal(&scratch.0).exists(),
        "a clean commit unlinks its rollback journal"
    );
    assert_eq!(
        std::fs::metadata(&scratch.0).expect("metadata").len(),
        length as u64,
        "an in-place commit never rewrites or truncates the whole file"
    );
    let after = sha(&scratch.0);
    assert_ne!(before, after, "the update is persisted");
    let reopened = opened(&scratch.0);
    assert_eq!(
        reopened
            .read_rows("Table1", RowRange { start: 0, len: 10 })
            .expect("read after reopen")[0],
        rows[0]
    );
}

#[test]
fn an_appending_commit_grows_the_file_and_leaves_no_journal() {
    let scratch = Scratch(scratch_copy("testV2000.mdb", "append"));
    let length = std::fs::metadata(&scratch.0).expect("metadata").len();
    let mut port = opened(&scratch.0);
    let before = port
        .read_rows(
            "Table1",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read rows");
    port.insert_row(
        "Table1",
        &[
            datacraft_core::schema::FieldValue::Text("journal".into()),
            datacraft_core::schema::FieldValue::Text("row".into()),
            datacraft_core::schema::FieldValue::Integer(21),
            datacraft_core::schema::FieldValue::Integer(22),
            datacraft_core::schema::FieldValue::Integer(23),
            datacraft_core::schema::FieldValue::Float(4.5),
            datacraft_core::schema::FieldValue::DateTime(45_001.0),
            datacraft_core::schema::FieldValue::Currency(12_501),
            datacraft_core::schema::FieldValue::Boolean(true),
        ],
    )
    .expect("insert");
    port.close();
    assert!(!journal(&scratch.0).exists());
    assert!(
        std::fs::metadata(&scratch.0).expect("metadata").len() >= length,
        "the commit never shrinks the file"
    );
    let reopened = opened(&scratch.0);
    assert_eq!(
        reopened
            .read_rows(
                "Table1",
                RowRange {
                    start: 0,
                    len: usize::MAX
                }
            )
            .expect("read after reopen")
            .len(),
        before.len() + 1
    );
}

#[test]
fn a_foreign_journal_is_refused_at_open_and_never_mutates_the_file() {
    let scratch = Scratch(scratch_copy("testV2000.mdb", "foreign"));
    let before = sha(&scratch.0);
    std::fs::write(journal(&scratch.0), b"not a DataCraft journal").expect("bogus journal");
    let mut port = Jet4Port::new();
    let error = port.open(&scratch.0, None).expect_err("refused");
    let detail = match error {
        PortError::OpenFailed { detail } => detail,
        other => panic!("a foreign journal is an open failure: {other:?}"),
    };
    assert!(detail.contains("rollback journal"), "{detail}");
    assert_eq!(sha(&scratch.0), before, "the database is untouched");
    assert!(journal(&scratch.0).exists(), "the foreign journal stays");
}

#[test]
fn an_encrypted_database_commits_per_page_and_reopens() {
    let scratch = Scratch(scratch_copy("passwordV2000.mdb", "encrypted"));
    let mut port = Jet4Port::new();
    port.open(&scratch.0, Some("password"))
        .expect("open protected");
    let table = port.tables()[0].name.clone();
    let rows = port
        .read_rows(&table, RowRange { start: 0, len: 10 })
        .expect("read protected rows");
    assert!(!rows.is_empty(), "the protected fixture carries rows");
    port.update_row(&table, 0, &rows[0])
        .expect("write through the per-page cipher");
    port.close();
    assert!(!journal(&scratch.0).exists());

    let mut reopened = Jet4Port::new();
    reopened
        .open(&scratch.0, Some("password"))
        .expect("reopen protected");
    assert_eq!(
        reopened
            .read_rows(&table, RowRange { start: 0, len: 10 })
            .expect("read after reopen")[0],
        rows[0],
        "every page decrypts after the in-place commit"
    );
}

#[test]
#[ignore = "writes the DAO acceptance scratch file when DATACRAFT_DAO_SCRATCH is set"]
fn write_dao_scratch_database() {
    let Ok(path) = std::env::var("DATACRAFT_DAO_SCRATCH") else {
        eprintln!("skipped: DATACRAFT_DAO_SCRATCH is not set");
        return;
    };
    let path = PathBuf::from(path);
    if path.exists() {
        std::fs::remove_file(&path).expect("remove the previous scratch file");
    }
    std::fs::copy(fixture("testV2000.mdb"), &path).expect("copy the fixture");
    let mut port = opened(&path);
    let rows = port
        .read_rows(
            "Table1",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read rows");
    port.update_row("Table1", 0, &rows[0])
        .expect("update row 0");
    port.insert_row(
        "Table1",
        &[
            datacraft_core::schema::FieldValue::Text("dao".into()),
            datacraft_core::schema::FieldValue::Text("acceptance".into()),
            datacraft_core::schema::FieldValue::Integer(31),
            datacraft_core::schema::FieldValue::Integer(32),
            datacraft_core::schema::FieldValue::Integer(33),
            datacraft_core::schema::FieldValue::Float(4.5),
            datacraft_core::schema::FieldValue::DateTime(45_002.0),
            datacraft_core::schema::FieldValue::Currency(12_502),
            datacraft_core::schema::FieldValue::Boolean(true),
        ],
    )
    .expect("insert");
    port.close();
    eprintln!("wrote {}", path.display());
}

#[test]
fn the_locked_session_refuses_before_any_journal_is_considered() {
    let scratch = Scratch(scratch_copy("testV2000.mdb", "locked"));
    let lock = scratch.0.with_extension("ldb");
    std::fs::write(&lock, b"Access lock").expect("lock file");
    let mut port = opened(&scratch.0);
    let table = port.tables()[0].name.clone();
    let rows = port
        .read_rows(&table, RowRange { start: 0, len: 1 })
        .expect("read rows");
    let error = port
        .update_row(&table, 0, &rows[0])
        .expect_err("a locked session is read-only");
    assert!(matches!(error, PortError::Unsupported { .. }), "{error:?}");
    assert!(!journal(&scratch.0).exists());
    let _ = std::fs::remove_file(lock);
}
