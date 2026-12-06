//! Deep index-tree paths (phase 113, step 113.1; item M140 follow-up).
//!
//! A third level only forms when the root interior itself overflows, so the
//! two-level contracts never reach an interior that splits *below* the root
//! or a book that must stay honest one level down. These tests grow a deep
//! tree with long text keys (the same shape `index_deep.rs` pins) and prove
//! the deeper bookkeeping on data: the root keeps addressing the tree while
//! a child interior splits, a middle leaf of a deep interior leaves the book
//! without orphaning its siblings, and the separators stay exact at both
//! levels.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, TableDef,
};
use datacraft_jet::StorageValue;
use datacraft_jet::jet::index_pages::{
    InteriorPage, decode_interior, decode_leaf, physical_indexes, walk_leaves,
};
use datacraft_jet::jet::{Jet4TableReader, Jet4Writer, JetTableDef};
use datacraft_jet::port_adapter::Jet4Port;

const PAGE: usize = 4096;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-tree-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn page(bytes: &[u8], number: u32) -> &[u8] {
    let at = number as usize * PAGE;
    &bytes[at..at + PAGE]
}

/// A table with one uniquely indexed text column, built through the port
/// (the schema shape the engine accepts), then handed over as raw bytes.
fn text_table(scratch: &Scratch, max_len: u16) -> (Vec<u8>, u32) {
    let mut port = Jet4Port::new();
    port.create_database(&scratch.0, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(&scratch.0, None)
        .expect("open the scratch database");
    port.create_table(&TableDef::new(
        "Codes",
        vec![FieldDef {
            name: "code".into(),
            kind: FieldKind::Text { max_len },
            properties: FieldProperties {
                indexed: IndexMode::NoDuplicates,
                ..FieldProperties::default()
            },
        }],
    ))
    .expect("create the text table");
    port.close();
    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let tdef = catalog_page(&bytes, "Codes");
    (bytes, tdef)
}

fn catalog_page(bytes: &[u8], name: &str) -> u32 {
    let reader = Jet4TableReader::new(bytes.to_vec()).expect("reopen for the catalog");
    reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(name) && entry.object_type == 1)
        .and_then(|entry| entry.tdef_page)
        .expect("the table is catalogued")
}

fn root_page(bytes: &[u8], tdef: u32) -> u32 {
    let def = JetTableDef::decode(bytes, tdef).expect("decode the TDEF");
    physical_indexes(&def).expect("physical indexes")[0].root_page
}

fn leaves(bytes: &[u8], tdef: u32) -> Vec<u32> {
    let root = root_page(bytes, tdef);
    let mut page_of = |page_no: u32| {
        let at = page_no as usize * PAGE;
        bytes
            .get(at..at + PAGE)
            .map(|slice| slice.to_vec())
            .ok_or_else(|| datacraft_jet::error::StorageError::Corrupt {
                context: "test walk".into(),
                detail: format!("page {page_no} is beyond the file"),
            })
    };
    walk_leaves(root, &mut page_of).expect("the tree walks")
}

fn leaf_entries(bytes: &[u8], leaf_page: u32) -> Vec<Vec<u8>> {
    decode_leaf(leaf_page, page(bytes, leaf_page))
        .expect("the leaf decodes")
        .entries
}

fn interior_of(bytes: &[u8], page_no: u32) -> InteriorPage {
    decode_interior(page_no, page(bytes, page_no)).expect("the interior decodes")
}

fn total_entries(bytes: &[u8], tdef: u32) -> usize {
    leaves(bytes, tdef)
        .into_iter()
        .map(|leaf| leaf_entries(bytes, leaf).len())
        .sum()
}

/// The tree depth of a root, following first children.
fn depth_of(bytes: &[u8], page_no: u32) -> usize {
    match page(bytes, page_no)[0] {
        0x04 => 1,
        0x03 => 1 + depth_of(bytes, interior_of(bytes, page_no).entries[0].child),
        other => panic!("page {page_no} carries type 0x{other:02x}"),
    }
}

#[test]
fn an_interior_below_the_root_splits_without_moving_the_root() {
    let scratch = Scratch(scratch_path("deep-split"));
    let (bytes, tdef) = text_table(&scratch, 160);
    let mut writer = Jet4Writer::new(bytes).expect("fresh writer");
    const ROWS: usize = 1_500;
    for index in 0..ROWS {
        writer
            .insert_row(
                tdef,
                &[StorageValue::Text(format!("{index:06}{}", "x".repeat(120)))],
            )
            .unwrap_or_else(|error| panic!("insert {index}: {error}"));
    }
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let root = root_page(&bytes, tdef);
    let root_interior = interior_of(&bytes, root);
    assert_eq!(page(&bytes, root)[0], 0x03, "the root is interior");
    assert!(
        root_interior.entries.len() >= 3,
        "{} root entries: only an interior below the root adds one",
        root_interior.entries.len()
    );
    for entry in &root_interior.entries {
        assert_eq!(
            page(&bytes, entry.child)[0],
            0x03,
            "child {} is an interior page",
            entry.child
        );
    }
    assert_eq!(depth_of(&bytes, root), 3, "root, interiors, leaves");
    assert_eq!(total_entries(&bytes, tdef), ROWS, "one entry per row");

    // The rows read back through the port in key order.
    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("reopen");
    let rows = port
        .read_rows(
            "Codes",
            RowRange {
                start: 0,
                len: ROWS + 1,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), ROWS);
    for (position, row) in rows.iter().enumerate() {
        assert_eq!(
            row[0],
            FieldValue::Text(format!("{position:06}{}", "x".repeat(120))),
            "row order stays key order"
        );
    }
}

/// The three-level book: every root child is an interior whose entries name
/// non-empty leaves with that leaf's own last key; both levels ascend.
fn check_deep_book(bytes: &[u8], tdef: u32) {
    let root = interior_of(bytes, root_page(bytes, tdef));
    assert!(!root.entries.is_empty(), "the root has a book");
    let mut previous_leaf_key: Option<Vec<u8>> = None;
    for entry in &root.entries {
        assert_eq!(
            page(bytes, entry.child)[0],
            0x03,
            "child {} is an interior page",
            entry.child
        );
        let inner = interior_of(bytes, entry.child);
        assert!(!inner.entries.is_empty(), "an interior keeps children");
        for child in &inner.entries {
            let entries = leaf_entries(bytes, child.child);
            assert!(!entries.is_empty(), "leaf {} is non-empty", child.child);
            let last = entries.last().expect("checked non-empty").clone();
            let last_key = last[1..last.len() - 4].to_vec();
            assert_eq!(
                child.key.as_deref(),
                Some(last_key.as_slice()),
                "the interior names leaf {}'s last key",
                child.child
            );
            if let Some(previous) = &previous_leaf_key {
                assert!(
                    previous.as_slice() < last_key.as_slice(),
                    "the book ascends across the leaves"
                );
            }
            previous_leaf_key = Some(last_key);
        }
        let last_child = inner.entries.last().expect("checked non-empty");
        let entries = leaf_entries(bytes, last_child.child);
        let last = entries.last().expect("checked non-empty");
        assert_eq!(
            entry.key.as_deref(),
            Some(&last[1..last.len() - 4]),
            "the root names interior {}'s last key",
            entry.child
        );
    }
}

#[test]
fn the_last_leaf_of_a_deep_interior_leaves_the_interior_in_the_book() {
    let scratch = Scratch(scratch_path("deep-remove-last"));
    let (bytes, tdef) = text_table(&scratch, 160);
    let mut writer = Jet4Writer::new(bytes).expect("fresh writer");
    const ROWS: i64 = 1_500;
    for index in 0..ROWS {
        writer
            .insert_row(
                tdef,
                &[StorageValue::Text(format!("{index:06}{}", "x".repeat(120)))],
            )
            .unwrap_or_else(|error| panic!("insert {index}: {error}"));
    }
    let built = writer.file().to_vec();
    let root = root_page(&built, tdef);
    let root_book = interior_of(&built, root);
    assert!(root_book.entries.len() >= 2, "a deep root");
    let root_len = root_book.entries.len();
    // The second root child is an interior with several leaves; drain its
    // LAST leaf, so the interior's own separator moves but the interior keeps
    // its remaining children (item H64).
    let inner_page = root_book.entries[1].child;
    let inner = interior_of(&built, inner_page);
    assert!(inner.entries.len() >= 2, "{} children", inner.entries.len());
    let inner_len = inner.entries.len();
    let target = inner.entries[inner_len - 1].child;
    let target_size = leaf_entries(&built, target).len() as i64;
    let first_index: i64 = leaves(&built, tdef)
        .iter()
        .take_while(|leaf| **leaf != target)
        .map(|leaf| leaf_entries(&built, *leaf).len() as i64)
        .sum();
    for _ in 0..target_size {
        writer
            .delete_row(tdef, first_index as usize)
            .expect("drain the interior's last leaf");
    }
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let root_book = interior_of(&bytes, root);
    assert_eq!(
        root_book.entries.len(),
        root_len,
        "the surviving interior stays in the root's book"
    );
    let inner = interior_of(&bytes, inner_page);
    assert_eq!(
        inner.entries.len() + 1,
        inner_len,
        "only the emptied leaf left the interior's book"
    );
    check_deep_book(&bytes, tdef);

    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("reopen");
    let rows = port
        .read_rows(
            "Codes",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), (ROWS - target_size) as usize, "the rows stay");
    assert_eq!(
        total_entries(&bytes, tdef),
        rows.len(),
        "one entry per surviving row"
    );
}

/// Oracle probe (item H64): writes the three-level table after draining the
/// last leaf of the second root interior, so `tools/dao-oracle/oracle.ps1`
/// can open it. `DATACRAFT_INDEX_PROBE_FILE` names the target path (run with
/// `--ignored`, the research-probe pattern).
#[test]
#[ignore = "probe: writes a deep delete file for the DAO oracle (DATACRAFT_INDEX_PROBE_FILE)"]
fn write_the_deep_delete_probe() {
    let path = std::env::var("DATACRAFT_INDEX_PROBE_FILE")
        .expect("set DATACRAFT_INDEX_PROBE_FILE to the probe target path");
    let scratch = Scratch(scratch_path("deep-delete-probe"));
    let (bytes, tdef) = text_table(&scratch, 160);
    let mut writer = Jet4Writer::new(bytes).expect("fresh writer");
    const ROWS: i64 = 1_500;
    for index in 0..ROWS {
        writer
            .insert_row(
                tdef,
                &[StorageValue::Text(format!("{index:06}{}", "x".repeat(120)))],
            )
            .unwrap_or_else(|error| panic!("insert {index}: {error}"));
    }
    let built = writer.file().to_vec();
    let root_book = interior_of(&built, root_page(&built, tdef));
    let inner = interior_of(&built, root_book.entries[1].child);
    let target = inner.entries[inner.entries.len() - 1].child;
    let target_size = leaf_entries(&built, target).len() as i64;
    let first_index: i64 = leaves(&built, tdef)
        .iter()
        .take_while(|leaf| **leaf != target)
        .map(|leaf| leaf_entries(&built, *leaf).len() as i64)
        .sum();
    for _ in 0..target_size {
        writer
            .delete_row(tdef, first_index as usize)
            .expect("drain the interior's last leaf");
    }
    std::fs::write(&path, writer.into_file()).expect("write the probe file");
}

#[test]
fn a_middle_leaf_of_a_deep_interior_leaves_the_book() {
    let scratch = Scratch(scratch_path("deep-remove"));
    let (bytes, tdef) = text_table(&scratch, 160);
    let mut writer = Jet4Writer::new(bytes).expect("fresh writer");
    const ROWS: i64 = 1_500;
    for index in 0..ROWS {
        writer
            .insert_row(
                tdef,
                &[StorageValue::Text(format!("{index:06}{}", "x".repeat(120)))],
            )
            .unwrap_or_else(|error| panic!("insert {index}: {error}"));
    }
    let built = writer.file().to_vec();
    let root = root_page(&built, tdef);
    let root_book = interior_of(&built, root);
    assert!(root_book.entries.len() >= 2, "a deep root");
    // The second root child is an interior with several leaves; drain one of
    // its middle children (never its last one).
    let inner_page = root_book.entries[1].child;
    let inner = interior_of(&built, inner_page);
    assert!(inner.entries.len() >= 3, "{} children", inner.entries.len());
    let inner_len = inner.entries.len();
    let target = inner.entries[1].child;
    let target_size = leaf_entries(&built, target).len() as i64;
    // Rows are inserted in key order, so the target leaf's rows start after
    // every leaf the book names before it.
    let first_index: i64 = leaves(&built, tdef)
        .iter()
        .take_while(|leaf| **leaf != target)
        .map(|leaf| leaf_entries(&built, *leaf).len() as i64)
        .sum();
    for _ in 0..target_size {
        writer
            .delete_row(tdef, first_index as usize)
            .expect("drain the middle leaf");
    }
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let root_book = interior_of(&bytes, root);
    assert!(
        root_book
            .entries
            .iter()
            .any(|entry| entry.child == inner_page),
        "the interior stays in the root's book"
    );
    let inner = interior_of(&bytes, inner_page);
    assert!(
        !inner.entries.iter().any(|entry| entry.child == target),
        "the emptied leaf left the interior's book"
    );
    assert_eq!(inner.entries.len() + 1, inner_len);
    check_deep_book(&bytes, tdef);

    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("reopen");
    let rows = port
        .read_rows(
            "Codes",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), (ROWS - target_size) as usize, "the rows stay");
    assert_eq!(
        total_entries(&bytes, tdef),
        rows.len(),
        "one entry per surviving row"
    );
}
