//! Deep index shapes (phase 113, step 113.1; item M140).
//!
//! The two-level writer refuses an overfull interior. This contract forces
//! a third level with long text keys (an interior holds ~50 of them at 4096
//! bytes) and proves the generalized split: separators propagate upward, a
//! new root level forms on demand, and every row still reads back.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, TableDef,
};
use datacraft_jet::jet::Jet4TableReader;
use datacraft_jet::jet::index_pages::{physical_indexes, walk_leaves};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-deep-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn indexed_text_table() -> TableDef {
    TableDef::new(
        "Codes",
        vec![FieldDef {
            name: "code".into(),
            kind: FieldKind::Text { max_len: 80 },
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
    port.create_table(&indexed_text_table())
        .expect("create the table");
    port.close();
    let bytes = std::fs::read(&path).expect("read the file back");
    let reader = Jet4TableReader::new(bytes).expect("reopen for the catalog");
    let tdef = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case("Codes") && entry.object_type == 1)
        .and_then(|entry| entry.tdef_page)
        .expect("the table is catalogued");
    port.open(&path, None)
        .expect("reopen after the catalog read");
    (scratch, port, tdef)
}

/// The tree root page and the leaf page set (walks the whole tree).
fn tree(path: &PathBuf, tdef_page: u32) -> (u8, Vec<u32>) {
    let bytes = std::fs::read(path).expect("read the file back");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
    let header = reader.header().clone();
    let def = datacraft_jet::jet::JetTableDef::decode(&bytes, tdef_page).expect("TDEF");
    let index = &physical_indexes(&def).expect("physical indexes")[0];
    let root = header.page_slice(&bytes, index.root_page).expect("root");
    let root_type = root[0];
    let mut page_of = |page_no: u32| header.page_slice(&bytes, page_no).map(|p| p.to_vec());
    let leaves = walk_leaves(index.root_page, &mut page_of).expect("the tree walks");
    (root_type, leaves)
}

fn key(index: usize) -> FieldValue {
    FieldValue::Text(format!("{index:060}"))
}

const DEEP_ROWS: usize = 1_600;

#[test]
fn an_overflowing_interior_grows_a_third_level() {
    let (scratch, mut port, tdef) = opened("deep");
    for index in 0..DEEP_ROWS {
        port.insert_row("Codes", &[key(index)])
            .unwrap_or_else(|error| panic!("insert {index}: {error}"));
    }
    let (root_type, leaves) = tree(&scratch.0, tdef);
    assert_eq!(root_type, 0x03, "the root is an interior page");
    assert!(
        leaves.len() > 20,
        "{} leaves at {DEEP_ROWS} rows",
        leaves.len()
    );
    // A child of the root is itself an interior: the tree is three levels.
    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
    let header = reader.header().clone();
    let def = datacraft_jet::jet::JetTableDef::decode(&bytes, tdef).expect("TDEF");
    let index = &physical_indexes(&def).expect("physical indexes")[0];
    let root = header.page_slice(&bytes, index.root_page).expect("root");
    let interior = datacraft_jet::jet::index_pages::decode_interior(index.root_page, root)
        .expect("the root decodes");
    let child_types: Vec<u8> = interior
        .entries
        .iter()
        .map(|entry| header.page_slice(&bytes, entry.child).expect("child")[0])
        .collect();
    assert!(
        child_types.contains(&0x03),
        "a root child is an interior page: {child_types:?}"
    );

    port.close();
    port.open(&scratch.0, None).expect("reopen");
    let rows = port
        .read_rows(
            "Codes",
            RowRange {
                start: 0,
                len: DEEP_ROWS + 1,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), DEEP_ROWS, "every row survives the deep split");
    for (position, row) in rows.iter().enumerate() {
        assert_eq!(row[0], key(position), "row order stays key order");
    }
    // Uniqueness spans every level: a duplicate of a far key refuses.
    let error = port
        .insert_row("Codes", &[key(DEEP_ROWS / 2)])
        .expect_err("a duplicate key refuses across levels");
    assert!(error.to_string().contains("unique"), "{error}");
}

#[test]
fn deletes_and_updates_cross_the_deep_tree() {
    let (scratch, mut port, tdef) = opened("deep-delete");
    for index in 0..DEEP_ROWS {
        port.insert_row("Codes", &[key(index)]).expect("insert");
    }
    // Delete from the first, middle and last leaves (the tree walks them).
    for index in [DEEP_ROWS - 1, DEEP_ROWS / 2, 0] {
        port.delete_row("Codes", index)
            .expect("delete across the levels");
    }
    // An update that moves a row to a fresh key keeps one entry per row.
    port.update_row("Codes", 0, &[FieldValue::Text("zzzz".into())])
        .expect("update to a fresh key");
    let (_, leaves) = tree(&scratch.0, tdef);
    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
    let header = reader.header().clone();
    let mut total = 0usize;
    for leaf in leaves {
        let page = header.page_slice(&bytes, leaf).expect("leaf");
        total += datacraft_jet::jet::index_pages::decode_leaf(leaf, page)
            .expect("leaf decodes")
            .entries
            .len();
    }
    assert_eq!(total, DEEP_ROWS - 3, "one entry per surviving row");
}

/// The pages of one table's index tree (interior + leaf), by parent field.
fn index_pages(path: &PathBuf, tdef_page: u32) -> Vec<u32> {
    let bytes = std::fs::read(path).expect("read the file back");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reopen");
    let header = reader.header().clone();
    (1..header.page_count as u32)
        .filter(|page| {
            let slice = header.page_slice(&bytes, *page).expect("page");
            matches!(slice[0], 0x03 | 0x04)
                && u32::from_le_bytes([slice[4], slice[5], slice[6], slice[7]]) == tdef_page
        })
        .collect()
}

#[test]
fn compact_preserves_the_deep_tree() {
    let (scratch, mut port, tdef) = opened("deep-compact");
    for index in 0..DEEP_ROWS {
        port.insert_row("Codes", &[key(index)]).expect("insert");
    }
    port.compact().expect("compact the deep tree");
    port.close();
    port.open(&scratch.0, None).expect("reopen after compact");
    let rows = port
        .read_rows(
            "Codes",
            RowRange {
                start: 0,
                len: DEEP_ROWS + 1,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), DEEP_ROWS, "compact keeps every row");
    let (root_type, leaves) = tree(&scratch.0, tdef);
    assert_eq!(root_type, 0x03, "compact keeps the deep root");
    assert!(leaves.len() > 20, "{} leaves after compact", leaves.len());
}

#[test]
fn dropping_the_table_frees_every_index_level() {
    let (scratch, mut port, tdef) = opened("deep-drop");
    for index in 0..DEEP_ROWS {
        port.insert_row("Codes", &[key(index)]).expect("insert");
    }
    let pages = index_pages(&scratch.0, tdef);
    assert!(
        pages.len() > 20,
        "{} index pages before the drop",
        pages.len()
    );
    port.drop_table("Codes").expect("drop the deep table");
    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    for page in pages {
        let at = page as usize * 4096;
        assert!(
            bytes[at..at + 4096].iter().all(|byte| *byte == 0xFF),
            "page {page} is freed and overwritten"
        );
    }
}

#[test]
fn undo_restores_a_deep_index_entry() {
    use datacraft_core::command::Command;
    use datacraft_core::core::Core;
    use datacraft_core::event::Event;

    let (scratch, mut port, tdef) = opened("deep-undo");
    for index in 0..DEEP_ROWS {
        port.insert_row("Codes", &[key(index)]).expect("insert");
    }
    port.close();
    let mut core = Core::new(Box::new(Jet4Port::new()));
    let opened_events = core.dispatch(Command::OpenDatabase {
        path: scratch.0.clone(),
        password: None,
        source: None,
    });
    assert!(
        opened_events
            .iter()
            .any(|event| matches!(event, Event::DatabaseOpened { .. })),
        "{opened_events:?}"
    );
    let deleted = core.dispatch(Command::DeleteRow {
        table: "Codes".into(),
        row: DEEP_ROWS / 2,
    });
    assert!(
        !deleted
            .iter()
            .any(|event| matches!(event, Event::Failed { .. })),
        "{deleted:?}"
    );
    let undone = core.dispatch(Command::Undo);
    assert!(
        !undone
            .iter()
            .any(|event| matches!(event, Event::Failed { .. })),
        "{undone:?}"
    );
    drop(core);

    let mut reopened = Jet4Port::new();
    reopened.open(&scratch.0, None).expect("reopen");
    let rows = reopened
        .read_rows(
            "Codes",
            RowRange {
                start: 0,
                len: DEEP_ROWS + 1,
            },
        )
        .expect("read the rows");
    assert_eq!(rows.len(), DEEP_ROWS, "undo restores the deleted row");
    let (root_type, _) = tree(&scratch.0, tdef);
    assert_eq!(root_type, 0x03, "the tree stays deep after undo");
}
