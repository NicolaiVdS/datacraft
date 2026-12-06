//! Index-tree edge paths (phase 113, step 113.1; item M140 follow-up).
//!
//! These contracts drive the real writer over freshly built trees and pin
//! the bookkeeping branches the ordinary split/drain tests never reach: a
//! leaf that leaves book and chain from the middle, a separator patch for a
//! leaf whose last key moved, a split below the chain head, and the sweep
//! that removes an emptied leaf.
//!
//! Every test proves the outcome on data: the rows read back through the
//! public port, the entry count across the leaves, and the book invariant
//! (one entry per leaf, its key equals the leaf's last key, entries
//! ascend).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::RowRange;
use datacraft_core::port::*;
use datacraft_core::schema::{FieldValue, IndexMode};
use datacraft_jet::StorageValue;
use datacraft_jet::jet::create::create_jet4_file;
use datacraft_jet::jet::index_pages::{
    InteriorPage, decode_interior, decode_leaf, physical_indexes, walk_leaves,
};
use datacraft_jet::jet::{Jet4Writer, JetColumn, JetTableDef, JetType};
use datacraft_jet::port_adapter::Jet4Port;

const PAGE: usize = 4096;
const SPLIT_ROWS: i64 = 700;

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

/// A brand-new file from the embedded engine template.
fn fresh_bytes(stem: &str) -> Vec<u8> {
    let path = scratch_path(stem);
    let _ = std::fs::remove_file(&path);
    create_jet4_file(&path, 46_000.0).expect("fresh file");
    let bytes = std::fs::read(&path).expect("readable");
    let _ = std::fs::remove_file(&path);
    bytes
}

fn page(bytes: &[u8], number: u32) -> &[u8] {
    let at = number as usize * PAGE;
    &bytes[at..at + PAGE]
}

/// A table with one uniquely indexed LongInt column.
fn integer_table(writer: &mut Jet4Writer) -> u32 {
    let mut column = JetColumn::new("id", JetType::LongInt, 0x03, 0, 0, 4);
    column.indexed = IndexMode::NoDuplicates;
    writer
        .create_table("People", &[column])
        .expect("create the indexed table")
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

/// The LongInt key of one leaf entry (flag + 4 flipped big-endian bytes).
fn integer_key(entry: &[u8]) -> i64 {
    let raw = u32::from_be_bytes([entry[1], entry[2], entry[3], entry[4]]);
    i64::from((raw ^ 0x8000_0000) as i32)
}

fn leaf_last_ids(bytes: &[u8], tdef: u32) -> Vec<i64> {
    leaves(bytes, tdef)
        .into_iter()
        .map(|leaf| {
            let entries = leaf_entries(bytes, leaf);
            let last = entries.last().expect("a non-empty leaf").clone();
            integer_key(&last)
        })
        .collect()
}

fn total_entries(bytes: &[u8], tdef: u32) -> usize {
    leaves(bytes, tdef)
        .into_iter()
        .map(|leaf| leaf_entries(bytes, leaf).len())
        .sum()
}

/// The two-level book: root entries and leaves agree and ascend.
fn check_book(bytes: &[u8], tdef: u32) {
    let root = interior_of(bytes, root_page(bytes, tdef));
    let leaf_pages = leaves(bytes, tdef);
    assert_eq!(
        root.entries.len(),
        leaf_pages.len(),
        "one book entry per leaf"
    );
    for (position, entry) in root.entries.iter().enumerate() {
        assert_eq!(
            entry.child, leaf_pages[position],
            "the book names the leaves in order"
        );
        let entries = leaf_entries(bytes, leaf_pages[position]);
        let last = entries.last().expect("a non-empty leaf").clone();
        assert_eq!(
            entry.key.as_deref(),
            Some(&last[1..last.len() - 4]),
            "the book separator equals leaf {}'s last key",
            leaf_pages[position]
        );
        if position > 0 {
            let previous = leaf_entries(bytes, leaf_pages[position - 1]);
            let previous_last = previous.last().expect("non-empty").clone();
            assert!(
                previous_last[1..previous_last.len() - 4] < last[1..last.len() - 4],
                "the book ascends at position {position}"
            );
        }
    }
}

/// The table's values in storage order, read through the public port.
fn integers_via_port(scratch: &Scratch) -> Vec<i64> {
    let mut port = Jet4Port::new();
    port.open(&scratch.0, None).expect("reopen the file");
    let rows = port
        .read_rows(
            "People",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read the rows");
    rows.into_iter()
        .map(|row| match &row[0] {
            FieldValue::Integer(value) => *value,
            other => panic!("unexpected value {other:?}"),
        })
        .collect()
}

fn insert_range(writer: &mut Jet4Writer, tdef: u32, from: i64, to: i64) {
    for id in from..to {
        writer
            .insert_row(tdef, &[StorageValue::Int(id)])
            .unwrap_or_else(|error| panic!("insert {id}: {error}"));
    }
}

#[test]
fn emptying_the_first_leaf_unlinks_it_from_both_sides() {
    let scratch = Scratch(scratch_path("first-leaf"));
    let mut writer = Jet4Writer::new(fresh_bytes("first-leaf")).expect("fresh writer");
    let tdef = integer_table(&mut writer);
    insert_range(&mut writer, tdef, 0, SPLIT_ROWS);
    let before = writer.file().to_vec();
    let leaf_pages = leaves(&before, tdef);
    assert!(leaf_pages.len() >= 3, "{} leaves", leaf_pages.len());
    let ids = leaf_last_ids(&before, tdef);
    let first_size = (ids[0] + 1) as usize;
    let leaf_count = leaf_pages.len();

    // Delete the whole first leaf: always the first live row.
    for _ in 0..first_size {
        writer.delete_row(tdef, 0).expect("drain the first leaf");
    }
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let remaining = integers_via_port(&scratch);
    assert_eq!(remaining.len(), SPLIT_ROWS as usize - first_size);
    assert_eq!(remaining[0], ids[0] + 1, "the first surviving row leads");
    assert_eq!(total_entries(&bytes, tdef), remaining.len());
    check_book(&bytes, tdef);

    // The chain lost its head: the new first leaf carries prev 0 and its
    // successor points back at it.
    let leaf_pages = leaves(&bytes, tdef);
    assert_eq!(leaf_pages.len(), leaf_count - 1, "the emptied leaf is gone");
    let head = decode_leaf(leaf_pages[0], page(&bytes, leaf_pages[0])).expect("head leaf");
    assert_eq!(head.prev_leaf, 0, "the successor became the chain head");
    assert_eq!(head.next_leaf, leaf_pages[1], "the chain is relinked");
    let next = decode_leaf(leaf_pages[1], page(&bytes, leaf_pages[1])).expect("second leaf");
    assert_eq!(next.prev_leaf, leaf_pages[0]);
}

#[test]
fn a_moved_last_key_patches_the_separator_that_names_the_leaf() {
    let scratch = Scratch(scratch_path("patch"));
    let mut writer = Jet4Writer::new(fresh_bytes("patch")).expect("fresh writer");
    let tdef = integer_table(&mut writer);
    insert_range(&mut writer, tdef, 0, SPLIT_ROWS);
    let before = writer.file().to_vec();
    let ids = leaf_last_ids(&before, tdef);
    assert!(ids.len() >= 3, "{} leaves", ids.len());
    let middle_last = ids[1];
    let moved_to = SPLIT_ROWS + 100;

    // The row carrying the middle leaf's last key moves to a far key: the
    // descent for the new key lands in the tail leaf, so the sweep removes
    // the stale entry and the middle leaf's last key moves down.
    writer
        .update_row(tdef, middle_last as usize, &[StorageValue::Int(moved_to)])
        .expect("move the row");
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let remaining = integers_via_port(&scratch);
    assert_eq!(remaining.len(), SPLIT_ROWS as usize, "one entry per row");
    assert_eq!(
        remaining[middle_last as usize], moved_to,
        "the moved row carries the new key"
    );
    assert_eq!(total_entries(&bytes, tdef), SPLIT_ROWS as usize);
    check_book(&bytes, tdef);
    let middle = leaves(&bytes, tdef)[1];
    let middle_entries = leaf_entries(&bytes, middle);
    let last = middle_entries
        .last()
        .expect("the middle leaf keeps entries");
    assert_eq!(
        integer_key(last),
        middle_last - 1,
        "the middle leaf's last key moved down"
    );
}

#[test]
fn a_split_below_the_chain_head_keeps_the_leaf_links() {
    let scratch = Scratch(scratch_path("descending"));
    let mut writer = Jet4Writer::new(fresh_bytes("descending")).expect("fresh writer");
    let tdef = integer_table(&mut writer);
    // Descending inserts split the head leaf every time, so the split has
    // to splice a sibling into the middle of the leaf chain.
    for id in (0..SPLIT_ROWS).rev() {
        writer
            .insert_row(tdef, &[StorageValue::Int(id)])
            .unwrap_or_else(|error| panic!("insert {id}: {error}"));
    }
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let leaf_pages = leaves(&bytes, tdef);
    assert!(leaf_pages.len() >= 3, "{} leaves", leaf_pages.len());
    let remaining = integers_via_port(&scratch);
    assert_eq!(remaining.len(), SPLIT_ROWS as usize);
    let mut sorted = remaining.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        (0..SPLIT_ROWS).collect::<Vec<_>>(),
        "every row survives the head splits"
    );
    assert_eq!(total_entries(&bytes, tdef), remaining.len());
    check_book(&bytes, tdef);

    // The chain follows the book: every leaf names its neighbours.
    for (position, page_no) in leaf_pages.iter().enumerate() {
        let leaf = decode_leaf(*page_no, page(&bytes, *page_no)).expect("leaf decodes");
        let expected_prev = if position == 0 {
            0
        } else {
            leaf_pages[position - 1]
        };
        let expected_next = leaf_pages.get(position + 1).copied().unwrap_or(0);
        assert_eq!(leaf.prev_leaf, expected_prev, "leaf {page_no} prev link");
        assert_eq!(leaf.next_leaf, expected_next, "leaf {page_no} next link");
    }
}

#[test]
fn the_stale_sweep_removes_a_leaf_it_empties() {
    let scratch = Scratch(scratch_path("sweep"));
    let mut writer = Jet4Writer::new(fresh_bytes("sweep")).expect("fresh writer");
    let tdef = integer_table(&mut writer);
    insert_range(&mut writer, tdef, 0, SPLIT_ROWS);
    let before = writer.file().to_vec();
    let ids = leaf_last_ids(&before, tdef);
    assert!(ids.len() >= 3, "{} leaves", ids.len());
    let middle_first = ids[0] + 1;
    let middle_last = ids[1];
    assert!(middle_last > middle_first + 1, "the middle leaf has a book");

    // Drain the middle leaf down to its last entry (always the first row
    // of the leaf, which sits right after the head leaf).
    for _ in 0..(middle_last - middle_first) {
        writer
            .delete_row(tdef, middle_first as usize)
            .expect("drain the middle leaf");
    }
    let drained = writer.file().to_vec();
    assert_eq!(
        leaf_entries(&drained, leaves(&drained, tdef)[1]).len(),
        1,
        "the middle leaf holds one entry"
    );
    // Move that entry to a far key: the descent cannot find it, the sweep
    // empties the leaf and it leaves book and chain.
    writer
        .update_row(
            tdef,
            middle_first as usize,
            &[StorageValue::Int(SPLIT_ROWS + 100)],
        )
        .expect("move the last middle entry");
    std::fs::write(&scratch.0, writer.into_file()).expect("write the maintained file");

    let bytes = std::fs::read(&scratch.0).expect("read the file back");
    let remaining = integers_via_port(&scratch);
    assert_eq!(
        remaining.len(),
        SPLIT_ROWS as usize - (middle_last - middle_first) as usize
    );
    assert_eq!(total_entries(&bytes, tdef), remaining.len());
    check_book(&bytes, tdef);
    assert_eq!(
        leaves(&bytes, tdef).len(),
        ids.len() - 1,
        "the emptied leaf is gone"
    );
}
