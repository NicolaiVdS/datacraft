//! Index-tree descent and sweep edge paths (phase 113, step 113.1;
//! item M140 follow-up).
//!
//! The writer's tree maintenance reads the book back from the file on every
//! operation, so a book the engine's short entry form or a damaged page
//! shapes must be handled precisely instead of being guessed at. These
//! contracts patch one page of a real tree and drive the ordinary writer
//! API over it: the descent skips a key-less separator, refuses an empty
//! interior, refuses an unknown page type and stops at the depth bound; the
//! stale-pointer sweep refuses a tree that revisits a page or carries an
//! unknown page; the upward removal stops on a key-less last entry.
//!
//! Every patch is applied to bytes the real writer built; the assertions are
//! the resulting rows, the book and the precise refusal.

use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::schema::IndexMode;
use datacraft_jet::StorageValue;
use datacraft_jet::jet::create::create_jet4_file;
use datacraft_jet::jet::index_pages::{
    InteriorEntry, InteriorPage, RowPointer, decode_interior, decode_leaf, encode_interior,
    physical_indexes, walk_leaves,
};
use datacraft_jet::jet::{Jet4Writer, JetColumn, JetTableDef, JetType};

const PAGE: usize = 4096;
const ROWS: i64 = 700;
/// The first key the tree carries (a gap below leaves room for a smaller
/// key that must stay unique).
const FIRST_KEY: i64 = 1_000;

fn page(bytes: &[u8], number: u32) -> &[u8] {
    let at = number as usize * PAGE;
    &bytes[at..at + PAGE]
}

fn fresh_bytes() -> Vec<u8> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "datacraft-index-paths-{}-{n}.mdb",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    create_jet4_file(&path, 46_000.0).expect("fresh file");
    let bytes = std::fs::read(&path).expect("readable");
    let _ = std::fs::remove_file(&path);
    bytes
}

fn root_page(bytes: &[u8], tdef: u32) -> u32 {
    let def = JetTableDef::decode(bytes, tdef).expect("decode the TDEF");
    physical_indexes(&def).expect("physical indexes")[0].root_page
}

fn leaves(bytes: &[u8], tdef: u32) -> Vec<u32> {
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
    walk_leaves(root_page(bytes, tdef), &mut page_of).expect("the tree walks")
}

fn leaf_entry_count(bytes: &[u8], leaf_page: u32) -> usize {
    decode_leaf(leaf_page, page(bytes, leaf_page))
        .expect("the leaf decodes")
        .entries
        .len()
}

fn total_entries(bytes: &[u8], tdef: u32) -> usize {
    leaves(bytes, tdef)
        .into_iter()
        .map(|leaf| leaf_entry_count(bytes, leaf))
        .sum()
}

/// A fresh database with one uniquely indexed LongInt table grown to a
/// multi-leaf tree, handed back as the in-memory writer.
fn tree_with() -> (Jet4Writer, u32) {
    let mut writer = Jet4Writer::new(fresh_bytes()).expect("fresh writer");
    let mut column = JetColumn::new("id", JetType::LongInt, 0x03, 0, 0, 4);
    column.indexed = IndexMode::NoDuplicates;
    let tdef = writer
        .create_table("People", &[column])
        .expect("create the indexed table");
    for id in FIRST_KEY..FIRST_KEY + ROWS {
        writer
            .insert_row(tdef, &[StorageValue::Int(id)])
            .unwrap_or_else(|error| panic!("insert {id}: {error}"));
    }
    (writer, tdef)
}

/// Overwrites one page in place.
fn patch(bytes: &mut [u8], page_no: u32, encoded: &[u8]) {
    let at = page_no as usize * PAGE;
    bytes[at..at + PAGE].copy_from_slice(encoded);
}

/// The interior page as it stands, for the tests that only reshape the book.
fn interior(bytes: &[u8], page_no: u32) -> InteriorPage {
    decode_interior(page_no, page(bytes, page_no)).expect("the interior decodes")
}

fn long_key(value: i64) -> Vec<u8> {
    let encoded = ((value as i32 as u32) ^ 0x8000_0000).to_be_bytes();
    let mut key = vec![0x7F];
    key.extend_from_slice(&encoded);
    key
}

#[test]
fn a_key_less_separator_is_skipped_and_the_fallback_takes_the_tail() {
    let (writer, tdef) = tree_with();
    let mut bytes = writer.into_file();
    let root = root_page(&bytes, tdef);
    let mut book = interior(&bytes, root);
    assert!(
        book.entries.len() >= 3,
        "{} book entries",
        book.entries.len()
    );
    // The engine's short entry form carries no separator key: it must not
    // decide the descent.
    book.entries[0].key = None;
    book.entries[0].pointer = None;
    patch(
        &mut bytes,
        root,
        &encode_interior(&book, PAGE).expect("re-encode the book"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let tail = FIRST_KEY + ROWS * 2;
    writer
        .insert_row(tdef, &[StorageValue::Int(tail)])
        .expect("the row lands above every separator");
    let bytes = writer.file().to_vec();

    assert_eq!(total_entries(&bytes, tdef), ROWS as usize + 1);
    let leaf_pages = leaves(&bytes, tdef);
    let last = *leaf_pages.last().expect("the tree has leaves");
    let entries = decode_leaf(last, page(&bytes, last))
        .expect("tail leaf")
        .entries;
    let last_entry = entries.last().expect("non-empty");
    assert_eq!(
        &last_entry[..last_entry.len() - 4],
        long_key(tail).as_slice(),
        "the key-less separator was skipped and the fallback named the tail leaf"
    );
    let book = interior(&bytes, root);
    assert_eq!(book.entries[0].key, None, "the short entry stays intact");
    assert_eq!(book.entries.last().expect("non-empty").child, last);
}

#[test]
fn a_root_interior_without_entries_refuses_the_descent() {
    let (writer, tdef) = tree_with();
    let mut bytes = writer.into_file();
    let root = root_page(&bytes, tdef);
    let empty = InteriorPage {
        parent: tdef,
        entries: Vec::new(),
    };
    patch(
        &mut bytes,
        root,
        &encode_interior(&empty, PAGE).expect("encode an empty book"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let error = writer
        .insert_row(tdef, &[StorageValue::Int(1)])
        .expect_err("an empty interior names no child");
    assert!(
        error.to_string().contains("no usable entries"),
        "the refusal names the cause: {error}"
    );
}

#[test]
fn a_child_page_of_unknown_type_refuses_the_descent() {
    let (writer, tdef) = tree_with();
    let mut bytes = writer.into_file();
    let head = leaves(&bytes, tdef)[0];
    bytes[head as usize * PAGE] = 0x05;

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let error = writer
        .insert_row(tdef, &[StorageValue::Int(FIRST_KEY - 1)])
        .expect_err("the descent cannot pass an unknown page");
    let message = error.to_string();
    assert!(message.contains("carries type 0x05"), "{message}");
    assert!(message.contains(&head.to_string()), "{message}");
}

#[test]
fn a_tree_that_points_back_at_its_root_stops_at_the_depth_bound() {
    let (writer, tdef) = tree_with();
    let mut bytes = writer.into_file();
    let root = root_page(&bytes, tdef);
    let mut book = interior(&bytes, root);
    let mut entry: InteriorEntry = book.entries[0].clone();
    entry.child = root;
    book.entries = vec![entry];
    patch(
        &mut bytes,
        root,
        &encode_interior(&book, PAGE).expect("encode the loop"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let error = writer
        .insert_row(tdef, &[StorageValue::Int(1)])
        .expect_err("a looping tree never reaches a leaf");
    assert!(
        error.to_string().contains("deeper than 8"),
        "the descent stops at the bound: {error}"
    );
}

/// A tree whose book names the head leaf plus `spare`: the descent takes the
/// head leaf (so the sweep runs) while the walk visits `spare` too.
fn tree_with_spare() -> (Vec<u8>, u32, u32, u32) {
    let (mut writer, tdef) = tree_with();
    let spare = writer.allocate_page(tdef).expect("a spare page");
    let bytes = writer.into_file();
    let head = leaves(&bytes, tdef)[0];
    (bytes, tdef, head, spare)
}

#[test]
fn the_stale_sweep_refuses_a_tree_that_revisits_a_page() {
    let (bytes, tdef, head, spare) = tree_with_spare();
    let root = root_page(&bytes, tdef);
    let mut bytes = bytes;
    // The spare page is an interior whose single child is the root: the
    // descent ignores it (the head leaf answers first), the sweep walks it.
    let loop_book = InteriorPage {
        parent: tdef,
        entries: vec![InteriorEntry {
            flag: 0x7F,
            key: Some(vec![0x7F, 0xFF, 0xFF, 0xFF, 0xFF]),
            pointer: Some(RowPointer { page: 0, row: 0 }),
            child: root,
        }],
    };
    patch(
        &mut bytes,
        spare,
        &encode_interior(&loop_book, PAGE).expect("encode the loop"),
    );
    let mut book = interior(&bytes, root);
    book.entries.truncate(2);
    book.entries[0].child = head;
    book.entries[1].child = spare;
    // A separator wider than every real key routes the updated row's OLD
    // key into the head leaf while its entry sits in the tail leaf — the
    // per-index removal misses and the stale-pointer sweep runs (H70).
    book.entries[0].key = Some(vec![0xFF; 4]);
    patch(
        &mut bytes,
        root,
        &encode_interior(&book, PAGE).expect("re-encode the book"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let error = writer
        .update_row(tdef, ROWS as usize - 1, &[StorageValue::Int(1)])
        .expect_err("the sweep refuses the revisiting tree");
    assert!(
        error.to_string().contains("revisits page"),
        "the refusal names the cycle: {error}"
    );
}

#[test]
fn the_stale_sweep_stops_on_a_chain_deeper_than_the_bound() {
    let (mut writer, tdef) = tree_with();
    let mut chain: Vec<u32> = Vec::new();
    for _ in 0..9 {
        chain.push(writer.allocate_page(tdef).expect("a chain page"));
    }
    let bytes = writer.into_file();
    let root = root_page(&bytes, tdef);
    let head = leaves(&bytes, tdef)[1];
    let mut bytes = bytes;
    // A straight interior chain, nine pages long, hanging off the book's
    // second entry: the descent never takes it, the sweep walks into it.
    for (position, page_no) in chain.iter().enumerate() {
        let child = chain.get(position + 1).copied().unwrap_or(head);
        let book = InteriorPage {
            parent: tdef,
            entries: vec![InteriorEntry {
                flag: 0x7F,
                key: Some(vec![0x7F, 0xFF, 0xFF, 0xFF, 0xFF]),
                pointer: Some(RowPointer { page: 0, row: 0 }),
                child,
            }],
        };
        patch(
            &mut bytes,
            *page_no,
            &encode_interior(&book, PAGE).expect("encode the chain link"),
        );
    }
    let mut book = interior(&bytes, root);
    book.entries.truncate(2);
    book.entries[0].child = head;
    book.entries[1].child = chain[0];
    patch(
        &mut bytes,
        root,
        &encode_interior(&book, PAGE).expect("re-encode the book"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let error = writer
        .update_row(tdef, ROWS as usize - 1, &[StorageValue::Int(1)])
        .expect_err("the sweep stops at the depth bound");
    assert!(
        error.to_string().contains("deeper than 8"),
        "the walk stops at the bound: {error}"
    );
}

#[test]
fn the_stale_sweep_reports_a_child_page_of_unknown_type() {
    let (bytes, tdef, head, spare) = tree_with_spare();
    let root = root_page(&bytes, tdef);
    let mut bytes = bytes;
    bytes[spare as usize * PAGE] = 0x05;
    let mut book = interior(&bytes, root);
    book.entries.truncate(2);
    book.entries[0].child = head;
    book.entries[1].child = spare;
    patch(
        &mut bytes,
        root,
        &encode_interior(&book, PAGE).expect("re-encode the book"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    let error = writer
        .update_row(tdef, ROWS as usize - 1, &[StorageValue::Int(1)])
        .expect_err("the sweep cannot pass an unknown page");
    let message = error.to_string();
    assert!(message.contains("carries type 0x05"), "{message}");
    assert!(message.contains(&spare.to_string()), "{message}");
}

#[test]
fn the_upward_removal_stops_on_a_key_less_last_entry() {
    let (writer, tdef) = tree_with();
    let mut bytes = writer.into_file();
    let root = root_page(&bytes, tdef);
    let leaf_pages = leaves(&bytes, tdef);
    let doomed = leaf_pages[1];
    let doomed_size = leaf_entry_count(&bytes, doomed);
    let head_size = leaf_entry_count(&bytes, leaf_pages[0]);
    let mut book = interior(&bytes, root);
    assert!(
        book.entries.len() >= 3,
        "{} book entries",
        book.entries.len()
    );
    // The book's first entry loses its separator (the engine's short form);
    // the second names the leaf that empties.
    book.entries[0].key = None;
    book.entries[0].pointer = None;
    book.entries.truncate(2);
    book.entries[1].child = doomed;
    patch(
        &mut bytes,
        root,
        &encode_interior(&book, PAGE).expect("re-encode the book"),
    );

    let mut writer = Jet4Writer::new(bytes).expect("reopen");
    for _ in 0..doomed_size {
        // The doomed leaf's rows sit right after the head leaf.
        writer
            .delete_row(tdef, leaf_entry_count(writer.file(), leaf_pages[0]))
            .expect("drain the doomed leaf");
    }
    let bytes = writer.file().to_vec();
    let book = interior(&bytes, root);
    assert_eq!(book.entries.len(), 1, "the emptied child left the book");
    assert_eq!(book.entries[0].key, None, "the short entry survives");
    assert_eq!(
        leaves(&bytes, tdef),
        vec![leaf_pages[0]],
        "only the head leaf is book-kept"
    );
    assert_eq!(
        leaf_entry_count(&bytes, leaf_pages[0]),
        head_size,
        "the head leaf is untouched by the removal"
    );
}
