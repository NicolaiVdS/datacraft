//! SQLite relationship edges (step 32.3 / 87.1, item M16/M103): a foreign
//! key that names no target column and whose parent carries no primary key
//! cannot resolve, so the flat listing answers precisely and the grouping
//! answer degrades instead of blocking the open.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::StoragePort;
use datacraft_sqlite::SqlitePort;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-sqlite-rel-edges-{}-{n}-{stem}.sqlite",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn an_unresolvable_foreign_key_degrades_the_grouping_answer() {
    let path = scratch_path("unresolved");
    let _ = std::fs::remove_file(&path);
    let conn = rusqlite::Connection::open(&path).expect("create the scratch database");
    conn.execute_batch(
        "CREATE TABLE orphans (x INTEGER);
         CREATE TABLE loose (y INTEGER REFERENCES orphans);",
    )
    .expect("populate the unresolved key");
    drop(conn);
    let _scratch = Scratch(path.clone());

    let mut port = SqlitePort::new();
    port.open(&path, None)
        .expect("an unresolvable key still opens the database");
    // The catalog is read; only the key resolution fails.
    let tables: Vec<String> = port.tables().into_iter().map(|table| table.name).collect();
    assert_eq!(tables, ["orphans", "loose"], "{tables:?}");

    let error = port
        .relationships()
        .expect_err("the unresolved key must be reported");
    let detail = error.to_string();
    assert!(
        detail.contains("without a resolvable primary key"),
        "{detail}"
    );
    assert!(detail.contains("loose.y"), "the key is named: {detail}");

    // The composite grouping is optional state: an unresolvable key
    // answers `None` instead of failing the whole inspection.
    assert_eq!(
        port.relationship_groups(),
        None,
        "the grouping answer degrades to None"
    );
}
