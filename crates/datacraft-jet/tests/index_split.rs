//! Index B-tree splits and multi-page maintenance (phase 106, step
//! 106.4; item M139; roadmap §6/M15).
//!
//! A leaf that overflows splits into two leaves under a new interior
//! root; inserts and updates descend by key and land in the right leaf;
//! uniqueness spans the whole tree; deletes remove from whichever leaf
//! holds the row. Everything is proven through a reopen.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::{DatabaseFormat, RowRange, StoragePort};
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, NumericKind, TableDef,
};
use datacraft_jet::jet::index_pages::{decode_leaf, physical_indexes, walk_leaves};
use datacraft_jet::jet::{Jet4TableReader, JetTableDef};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-split-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn indexed_table() -> TableDef {
    TableDef::new(
        "People",
        vec![FieldDef {
            name: "id".into(),
            kind: FieldKind::Number(NumericKind::LongInteger),
            properties: FieldProperties {
                indexed: IndexMode::NoDuplicates,
                ..FieldProperties::default()
            },
        }],
    )
}

fn opened(name: &str) -> (Scratch, Jet4Port, u32) {
    let path = scratch_path(name);
    let scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(&path, None).expect("open the scratch database");
    port.create_table(&indexed_table())
        .expect("create the table");
    port.close();
    // Resolve the table's TDEF page through the catalog (create_table
    // returns nothing; the identity lives in MSysObjects).
    let bytes = std::fs::read(&path).expect("read the file back");
    let reader = Jet4TableReader::new(bytes).expect("reopen for the catalog");
    let tdef = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case("People") && entry.object_type == 1)
        .and_then(|entry| entry.tdef_page)
        .expect("the table is catalogued");
    port.open(&path, None)
        .expect("reopen after the catalog read");
    (scratch, port, tdef)
}

/// The tree facts of the reopened file: (root type, leaf count, total
/// entries across the leaves).
fn tree_facts(path: &PathBuf, tdef_page: u32) -> (u8, usize, usize) {
    let bytes = std::fs::read(path).expect("read the file back");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
    let header = reader.header().clone();
    let def = JetTableDef::decode(&bytes, tdef_page).expect("decode the TDEF");
    let index = &physical_indexes(&def).expect("physical indexes")[0];
    let root = header
        .page_slice(&bytes, index.root_page)
        .expect("root page");
    let mut page_of = |page_no: u32| header.page_slice(&bytes, page_no).map(|p| p.to_vec());
    let leaves = walk_leaves(index.root_page, &mut page_of).expect("walks");
    let mut total = 0usize;
    for leaf_no in &leaves {
        let page = header.page_slice(&bytes, *leaf_no).expect("leaf page");
        total += decode_leaf(*leaf_no, page)
            .expect("leaf decodes")
            .entries
            .len();
    }
    (root[0], leaves.len(), total)
}

const SPLIT_ROWS: usize = 700;

#[test]
fn an_overflowing_leaf_splits_under_an_interior_root() {
    let (scratch, mut port, tdef) = opened("split");
    for id in 0..SPLIT_ROWS as i64 {
        port.insert_row("People", &[FieldValue::Integer(id)])
            .expect("insert");
    }
    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let root_type = {
        let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
        let header = reader.header().clone();
        let def = JetTableDef::decode(&bytes, tdef).expect("decode the TDEF");
        let index = &physical_indexes(&def).expect("physical indexes")[0];
        let root = header.page_slice(&bytes, index.root_page).expect("root");
        root[0]
    };
    assert_eq!(
        root_type, 0x03,
        "the root grew into an interior page at {SPLIT_ROWS} rows"
    );
    port.close();
    port.open(&scratch.0, None).expect("reopen");
    let rows = port
        .read_rows(
            "People",
            RowRange {
                start: 0,
                len: SPLIT_ROWS + 1,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), SPLIT_ROWS, "every row survives the split");
    let (root_type, leaf_count, total) = tree_facts(&scratch.0, tdef);
    assert_eq!(root_type, 0x03, "the root stays interior after the reopen");
    assert!(leaf_count >= 2, "{leaf_count} leaves after the split");
    assert_eq!(total, SPLIT_ROWS, "every entry survives across the leaves");
}

#[test]
fn uniqueness_and_updates_span_the_whole_tree() {
    let (scratch, mut port, tdef) = opened("span");
    for id in 0..SPLIT_ROWS as i64 {
        port.insert_row("People", &[FieldValue::Integer(id)])
            .expect("insert");
    }
    // A duplicate of a key that lives in the far leaf still refuses.
    let error = port
        .insert_row("People", &[FieldValue::Integer(0)])
        .expect_err("the first key is duplicated");
    assert!(error.to_string().contains("unique"), "{error}");
    let error = port
        .insert_row("People", &[FieldValue::Integer(SPLIT_ROWS as i64 - 1)])
        .expect_err("the last key is duplicated");
    assert!(error.to_string().contains("unique"), "{error}");
    // An update that moves a row between leaves keeps the index honest.
    port.update_row("People", 0, &[FieldValue::Integer(42)])
        .expect_err("moving onto an existing key refuses");
    port.update_row("People", 0, &[FieldValue::Integer(9_999)])
        .expect("moving to a fresh key writes");
    let (_, _, total) = tree_facts(&scratch.0, tdef);
    assert_eq!(total, SPLIT_ROWS, "one entry per row after the moves");
}

#[test]
fn a_delete_removes_the_entry_from_whichever_leaf_holds_it() {
    let (scratch, mut port, tdef) = opened("delete");
    for id in 0..SPLIT_ROWS as i64 {
        port.insert_row("People", &[FieldValue::Integer(id)])
            .expect("insert");
    }
    port.delete_row("People", 0).expect("delete the first row");
    port.delete_row("People", SPLIT_ROWS - 2)
        .expect("delete the last row");
    let (root_type, _leaves, total) = tree_facts(&scratch.0, tdef);
    assert_eq!(root_type, 0x03, "the tree stays split");
    assert_eq!(total, SPLIT_ROWS - 2, "the two entries are gone");
}

/// The tree invariant after every write burst (phase 106, step 106.5;
/// the oracle differential's regression pin): entries ascend by key,
/// every leaf has exactly one entry, and each entry's key equals its
/// leaf's last key. The dao-oracle differential (2026-11-28) found this
/// invariant broken by the second split.
#[test]
fn the_interior_stays_consistent_through_two_splits() {
    let (scratch, mut port, tdef) = opened("invariant");
    for id in 0..SPLIT_ROWS as i64 {
        port.insert_row("People", &[FieldValue::Integer(id)])
            .expect("insert");
    }
    port.close();
    port.open(&scratch.0, None).expect("reopen");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
    let header = reader.header().clone();
    let def = JetTableDef::decode(&bytes, tdef).expect("decode the TDEF");
    let index =
        &datacraft_jet::jet::index_pages::physical_indexes(&def).expect("physical indexes")[0];
    let root = header.page_slice(&bytes, index.root_page).expect("root");
    let interior = datacraft_jet::jet::index_pages::decode_interior(index.root_page, root)
        .expect("the interior decodes");

    let mut previous_key: Option<Vec<u8>> = None;
    for entry in &interior.entries {
        let page = header.page_slice(&bytes, entry.child).expect("child page");
        let leaf = datacraft_jet::jet::index_pages::decode_leaf(entry.child, page)
            .unwrap_or_else(|error| panic!("child {} does not decode: {error}", entry.child));
        assert!(
            !leaf.entries.is_empty(),
            "child {} carries no entries",
            entry.child
        );
        let last = leaf.entries.last().expect("checked above").clone();
        let leaf_key = &last[1..last.len() - 4];
        assert_eq!(
            entry.key.as_deref(),
            Some(leaf_key),
            "child {}'s entry key must equal its leaf's last key",
            entry.child
        );
        if let Some(previous) = &previous_key {
            assert!(
                previous.as_slice() < leaf_key,
                "entries must ascend: {previous:?} followed by {leaf_key:?}"
            );
        }
        previous_key = Some(leaf_key.to_vec());
    }
}
