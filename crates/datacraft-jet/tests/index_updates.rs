//! Multi-index row updates (phase 149, step 149.4; item H70).
//!
//! An updated row must leave every physical index in sync: the changed
//! index swaps its old key for the new one, an untouched index keeps its
//! bytes, and no index loses the freshly written entry of another.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, NumericKind, TableDef,
};
use datacraft_jet::jet::index_pages::{decode_leaf, physical_indexes};
use datacraft_jet::jet::{Jet4TableReader, JetTableDef};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-updates-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn indexed(number: NumericKind, mode: IndexMode) -> FieldDef {
    FieldDef {
        name: String::new(),
        kind: FieldKind::Number(number),
        properties: FieldProperties {
            indexed: mode,
            ..FieldProperties::default()
        },
    }
}

fn pairs_table() -> TableDef {
    let mut a = indexed(NumericKind::LongInteger, IndexMode::NoDuplicates);
    a.name = "a".into();
    let mut b = indexed(NumericKind::LongInteger, IndexMode::DuplicatesOk);
    b.name = "b".into();
    TableDef::new(
        "Pairs",
        vec![
            a,
            b,
            FieldDef::new("note", FieldKind::Text { max_len: 20 }),
        ],
    )
}

fn opened() -> (Jet4Port, Scratch) {
    let path = scratch("create");
    let scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create Jet4");
    port.open(&path, None).expect("open");
    port.create_table(&pairs_table()).expect("create table");
    for (a, b, note) in [(10, 100, "row0"), (20, 200, "row1"), (30, 300, "row2")] {
        port.insert_row(
            "Pairs",
            &[
                FieldValue::Integer(a),
                FieldValue::Integer(b),
                FieldValue::Text(note.to_owned()),
            ],
        )
        .expect("insert");
    }
    (port, scratch)
}

fn found(port: &Jet4Port, column: &str, value: i64) -> Vec<usize> {
    port.lookup_index("Pairs", column, &FieldValue::Integer(value))
        .expect("lookup")
        .expect("the index applies")
}

/// The physical index leaves' entries, in index order (a, then b).
fn index_entries(path: &Path) -> Vec<Vec<Vec<u8>>> {
    let bytes = std::fs::read(path).expect("readable");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let entry = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == "Pairs")
        .expect("table");
    let def = JetTableDef::decode(&bytes, entry.tdef_page.expect("tdef")).expect("decode");
    physical_indexes(&def)
        .expect("physical indexes")
        .iter()
        .map(|index| {
            let page = reader
                .header()
                .page_slice(&bytes, index.root_page)
                .expect("root page");
            decode_leaf(index.root_page, page).expect("leaf").entries
        })
        .collect()
}

#[test]
fn updating_both_indexed_columns_keeps_every_index_current() {
    let (mut port, scratch) = opened();
    port.update_row(
        "Pairs",
        0,
        &[
            FieldValue::Integer(40),
            FieldValue::Integer(400),
            FieldValue::Text("row0".to_owned()),
        ],
    )
    .expect("update");
    assert_eq!(found(&port, "a", 40), vec![0], "the new a key resolves");
    assert_eq!(found(&port, "b", 400), vec![0], "the new b key resolves");
    assert!(found(&port, "a", 10).is_empty(), "the old a key is gone");
    assert!(found(&port, "b", 100).is_empty(), "the old b key is gone");
    let rows = port
        .read_rows(
            "Pairs",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("rows");
    assert_eq!(rows[0][0], FieldValue::Integer(40));
    assert_eq!(rows[0][1], FieldValue::Integer(400));
    drop(scratch);
}

#[test]
fn updating_one_indexed_column_leaves_the_other_index_byte_identical() {
    let (mut port, scratch) = opened();
    let before = index_entries(&scratch.0);
    port.update_row(
        "Pairs",
        1,
        &[
            FieldValue::Integer(21),
            FieldValue::Integer(200),
            FieldValue::Text("row1".to_owned()),
        ],
    )
    .expect("update a only");
    let after = index_entries(&scratch.0);
    assert_ne!(before[0], after[0], "the a index swapped its key");
    assert_eq!(before[1], after[1], "the untouched b index keeps its bytes");
    assert_eq!(found(&port, "a", 21), vec![1]);
    assert_eq!(found(&port, "b", 200), vec![1], "b still resolves the row");
    assert!(found(&port, "a", 20).is_empty());
    drop(scratch);
}

#[test]
fn a_note_only_update_touches_no_index_leaf() {
    let (mut port, scratch) = opened();
    let before = index_entries(&scratch.0);
    port.update_row(
        "Pairs",
        2,
        &[
            FieldValue::Integer(30),
            FieldValue::Integer(300),
            FieldValue::Text("changed".to_owned()),
        ],
    )
    .expect("update the note");
    let after = index_entries(&scratch.0);
    assert_eq!(before, after, "unchanged keys leave every index untouched");
    assert_eq!(found(&port, "a", 30), vec![2]);
    assert_eq!(found(&port, "b", 300), vec![2]);
    drop(scratch);
}
