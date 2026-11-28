//! Interior-page contracts (phase 106, steps 106.2/106.4; item M139).

use super::*;
use crate::error::StorageError;
use crate::jet::index_pages::BITMAP_AT;
use crate::jet::index_pages::RowPointer;
use crate::jet::page::{PAGE_TYPE_INDEX_LEAF, PAGE_TYPE_INTERMEDIATE_INDEX};

/// Builds an interior page image: header, zero padding, the bitmap
/// and the entry area (the documented layout - 106.1's record).
fn interior_image(parent: u32, entries: &[Vec<u8>]) -> Vec<u8> {
    let mut page = vec![0u8; 4096];
    page[0] = PAGE_TYPE_INTERMEDIATE_INDEX;
    page[1] = 0x01;
    let area = 0x1E0 + entries.iter().map(|e| e.len()).sum::<usize>();
    let free = 4096 - area;
    page[2..4].copy_from_slice(&(free as u16).to_le_bytes());
    page[4..8].copy_from_slice(&parent.to_le_bytes());
    let mut at = 0usize;
    for (index, entry) in entries.iter().enumerate() {
        page[0x1E0 + at..0x1E0 + at + entry.len()].copy_from_slice(entry);
        if index > 0 {
            let bit = at;
            page[0x1B + bit / 8] |= 1 << (bit % 8);
        }
        at += entry.len();
    }
    // The bitmap carries the last entry's end as its final boundary
    // (the encoder and the engine write it).
    page[0x1B + at / 8] |= 1 << (at % 8);
    page
}

#[test]
fn a_full_entry_decodes_key_pointer_and_child() {
    // 0x7F + key(80 00 02 5a) + ptr(page 31, row 140) + child 32.
    let entry = [
        0x7F, 0x80, 0x00, 0x02, 0x5A, 0x00, 0x00, 0x1F, 0x8C, 0x00, 0x00, 0x00, 0x20,
    ];
    let page = interior_image(19, &[entry.to_vec()]);
    let decoded = decode_interior(21, &page).expect("decodes");
    assert_eq!(decoded.parent, 19);
    assert_eq!(decoded.entries.len(), 1);
    let entry = &decoded.entries[0];
    assert_eq!(entry.flag, 0x7F);
    assert_eq!(entry.key.as_deref(), Some(&[0x80, 0x00, 0x02, 0x5A][..]));
    assert_eq!(entry.pointer, Some(RowPointer { page: 31, row: 140 }));
    assert_eq!(entry.child, 32);
}

#[test]
fn the_engine_short_form_skips_the_undecoded_body() {
    // Observed len-11 shape: flag 0x00 + 7 body bytes + child 33.
    let entry = [
        0x00, 0x04, 0xB4, 0x00, 0x00, 0x28, 0x03, 0x00, 0x00, 0x00, 0x21,
    ];
    let page = interior_image(19, &[entry.to_vec()]);
    let decoded = decode_interior(21, &page).expect("decodes");
    let entry = &decoded.entries[0];
    assert_eq!(entry.flag, 0x00);
    assert_eq!(entry.key, None);
    assert_eq!(entry.pointer, None);
    assert_eq!(entry.child, 33);
}

#[test]
fn a_wrong_page_type_answers_a_precise_error() {
    let mut page = interior_image(19, &[]);
    page[0] = PAGE_TYPE_INDEX_LEAF;
    let error = decode_interior(21, &page).expect_err("the leaf type refuses");
    assert!(
        error.to_string().contains("not an interior page"),
        "{error}"
    );
}

#[test]
fn a_declared_free_mismatch_refuses() {
    let mut page = interior_image(19, &[]);
    page[2..4].copy_from_slice(&1234u16.to_le_bytes());
    let error = decode_interior(21, &page).expect_err("the mismatch refuses");
    assert!(error.to_string().contains("declares 1234"), "{error}");
}

#[test]
fn encode_writes_the_observed_full_entry() {
    let interior = InteriorPage {
        parent: 19,
        entries: vec![InteriorEntry {
            flag: 0x7F,
            key: Some(vec![0x80, 0x00, 0x02, 0x5A]),
            pointer: Some(RowPointer { page: 31, row: 140 }),
            child: 32,
        }],
    };
    let encoded = encode_interior(&interior, 4096).expect("encodes");
    assert_eq!(encoded[0], PAGE_TYPE_INTERMEDIATE_INDEX);
    let entry = &encoded[0x1E0..0x1E0 + 13];
    assert_eq!(
        entry,
        &[
            0x7F, 0x80, 0x00, 0x02, 0x5A, 0x00, 0x00, 0x1F, 0x8C, 0x00, 0x00, 0x00, 0x20
        ]
    );
    // The bitmap carries the entry's end boundary at byte offset 13.
    assert_eq!(encoded[BITMAP_AT + 13 / 8], 1 << (13 % 8));
    assert_eq!(
        4096 - (0x1E0 + 13) as u16,
        u16::from_le_bytes([encoded[2], encoded[3]])
    );
}

/// The leaf accessor over a synthetic two-level tree: an interior
/// root opening two hand-built leaves.
fn two_level_tree() -> impl FnMut(u32) -> Result<Vec<u8>, StorageError> {
    let leaf_entry = |key_high: u8| {
        let mut entry = vec![0x7F, key_high, 0x00, 0x00, 0x01];
        entry.extend_from_slice(&[0x00, 0x00, 0x05, 0x07]);
        entry
    };
    let leaf = |entries: &[Vec<u8>]| {
        let mut page = vec![0u8; 4096];
        page[0] = PAGE_TYPE_INDEX_LEAF;
        page[1] = 0x01;
        let area = 0x1E0 + entries.iter().map(|e| e.len()).sum::<usize>();
        page[2..4].copy_from_slice(&((4096 - area) as u16).to_le_bytes());
        page[4..8].copy_from_slice(&19u32.to_le_bytes());
        let mut at = 0usize;
        for (index, entry) in entries.iter().enumerate() {
            page[0x1E0 + at..0x1E0 + at + entry.len()].copy_from_slice(entry);
            if index > 0 {
                page[0x1B + at / 8] |= 1 << (at % 8);
            }
            at += entry.len();
        }
        page
    };
    let left = leaf(&[leaf_entry(0x80), leaf_entry(0x81)]);
    let right = leaf(&[leaf_entry(0x82), leaf_entry(0x83)]);
    let separator = [0x7F, 0x80, 0x00, 0x00, 0x02, 0x00, 0x00, 0x05, 0x08];
    let mut root_entry = separator.to_vec();
    root_entry.extend_from_slice(&33u32.to_be_bytes());
    // The synthetic file holds four pages: the root at 1 opens the
    // leaves at 2 and 3.
    let root = interior_image(
        19,
        &[
            {
                let mut first = separator.to_vec();
                first.truncate(5);
                first.extend_from_slice(&[0x00, 0x00, 0x05, 0x07]);
                let mut with_child = first;
                with_child.extend_from_slice(&2u32.to_be_bytes());
                with_child
            },
            {
                let mut second = root_entry.clone();
                let child_at = second.len() - 4;
                second[child_at..child_at + 4].copy_from_slice(&3u32.to_be_bytes());
                second
            },
        ],
    );
    let raw = {
        let mut bytes = vec![0u8; 4096];
        bytes.extend_from_slice(&root); // root at page 1
        bytes.extend_from_slice(&left); // page 2
        bytes.extend_from_slice(&right); // page 3
        bytes
    };
    move |page_no: u32| -> Result<Vec<u8>, StorageError> {
        let start = page_no as usize * 4096;
        raw.get(start..start + 4096)
            .map(|page| page.to_vec())
            .ok_or_else(|| StorageError::Unsupported {
                reason: format!("page {page_no} is beyond the file"),
            })
    }
}

#[test]
fn the_walk_answers_the_leaves_in_key_order() {
    let mut accessor = two_level_tree();
    let leaves = walk_leaves(1, &mut accessor).expect("walks");
    assert_eq!(leaves, vec![2, 3]);
}

#[test]
fn a_cycle_refuses_instead_of_looping() {
    // The tree opens onto itself: page 1's child is page 1.
    let mut root = vec![0u8; 4096];
    root[0] = PAGE_TYPE_INTERMEDIATE_INDEX;
    let entry = [0x7F, 0x80, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01];
    root[0x1E0..0x1E0 + entry.len()].copy_from_slice(&entry);
    root[2..4].copy_from_slice(&((4096 - 0x1E0 - entry.len()) as u16).to_le_bytes());
    root[0x1B + entry.len() / 8] |= 1 << (entry.len() % 8);
    let mut accessor = move |page_no: u32| -> Result<Vec<u8>, StorageError> {
        if page_no == 1 {
            Ok(root.clone())
        } else {
            Err(StorageError::Unsupported {
                reason: format!("page {page_no} beyond the file"),
            })
        }
    };
    let error = walk_leaves(1, &mut accessor).expect_err("the cycle refuses");
    assert!(error.to_string().contains("deeper than eight"), "{error}");
}

/// The hostile-input refusals (the decode/encode error arms; the
/// 106.2/106.4 contracts pin the happy paths, these pin the guards).
mod hostile {
    use super::*;

    #[test]
    fn a_page_shorter_than_the_entry_area_refuses() {
        let error = decode_interior(21, &[0u8; 16]).expect_err("too short");
        assert!(
            error.to_string().contains("shorter than the entry area"),
            "{error}"
        );
    }

    #[test]
    fn an_entry_end_beyond_the_area_refuses() {
        // Start from a valid one-entry image, then push its end bit past
        // the entry area (the free-space dword follows the bitmap).
        let entry = [
            0x7F, 0x80, 0x00, 0x02, 0x5A, 0x00, 0x00, 0x1F, 0x8C, 0x00, 0x00, 0x00, 0x20,
        ];
        let mut page = interior_image(19, &[entry.to_vec()]);
        // Clear the valid end bit and set one just past the area.
        let area = 4096 - 0x1E0;
        let valid_bit = 13;
        page[0x1B + valid_bit / 8] &= !(1 << (valid_bit % 8));
        let lies = area + 4;
        page[0x1B + lies / 8] |= 1 << (lies % 8);
        // Keep the free-space dword consistent so the end-boundary check
        // is the one that fires (the lie moves the end, so recompute it;
        // the lie is tiny — 4 bytes past the area — so the subtract stays
        // in range and the check sees a consistent lie).
        let end = 0x1E0 + lies;
        let free = (4096usize).saturating_sub(end);
        page[2..4].copy_from_slice(&(free as u16).to_le_bytes());
        let error = decode_interior(21, &page).expect_err("the bit lies");
        assert!(
            error.to_string().contains("beyond the entry area"),
            "{error}"
        );
    }

    #[test]
    fn an_entry_shorter_than_a_child_pointer_refuses() {
        let entry = [0x7F, 0x80]; // flag + one key byte, no child
        let page = interior_image(19, &[entry.to_vec()]);
        let error = decode_interior(21, &page).expect_err("no child");
        assert!(
            error.to_string().contains("shorter than a child pointer"),
            "{error}"
        );
    }

    #[test]
    fn an_encode_that_cannot_hold_the_entries_refuses() {
        let interior = InteriorPage {
            parent: 19,
            entries: vec![InteriorEntry {
                flag: 0x7F,
                key: Some(vec![0x80]),
                pointer: Some(RowPointer { page: 1, row: 1 }),
                child: 2,
            }],
        };
        let error = encode_interior(&interior, 32).expect_err("the page is tiny");
        assert!(
            error.to_string().contains("cannot hold an index interior"),
            "{error}"
        );
    }

    #[test]
    fn an_entry_image_past_the_entry_area_refuses() {
        let interior = InteriorPage {
            parent: 19,
            entries: vec![InteriorEntry {
                flag: 0x7F,
                key: Some(vec![0x80; 6000]),
                pointer: Some(RowPointer { page: 1, row: 1 }),
                child: 2,
            }],
        };
        let error = encode_interior(&interior, 4096).expect_err("the entry overflows");
        assert!(
            error.to_string().contains("splits, never truncates"),
            "{error}"
        );
    }

    #[test]
    fn the_walk_refuses_wrong_types_and_empty_pages() {
        // A data page under an index root.
        let raw = {
            let mut page = vec![0u8; 4096];
            page[0] = 0x01; // data page type
            let mut bytes = vec![0u8; 4096];
            bytes.extend_from_slice(&page);
            bytes
        };
        let mut accessor = move |page_no: u32| -> Result<Vec<u8>, StorageError> {
            raw.get(page_no as usize * 4096..(page_no as usize + 1) * 4096)
                .map(|page| page.to_vec())
                .ok_or_else(|| StorageError::Unsupported {
                    reason: format!("page {page_no} is beyond the file"),
                })
        };
        let error = walk_leaves(1, &mut accessor).expect_err("a data page refuses");
        assert!(error.to_string().contains("carries type 0x01"), "{error}");

        // A page past the file.
        let error = walk_leaves(9, &mut accessor).expect_err("empty page");
        assert!(error.to_string().contains("beyond the file"), "{error}");
    }
}
