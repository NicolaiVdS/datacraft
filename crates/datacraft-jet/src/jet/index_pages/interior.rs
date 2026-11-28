//! Jet4 index interior pages (phase 106, step 106.2; item M139; roadmap
//! §6/M15).
//!
//! Layout facts observed on engine-written files (the FORMAT-JET record
//! "Index B-tree interior pages and splitting"): interior pages share
//! the leaf layout — the 0x1B-byte header shape, the entry-start bitmap
//! at `0x1B..0x1E0`, entries growing upward from `0x1E0`. An interior
//! entry is `[flag][key…]…[child page 4-byte BE]`: the child page number
//! is the trailing big-endian u32. The engine writes full len-13 entries
//! (`0x7F` + key + `(page:u24 BE, row:u8)` pointer + child) and a short
//! len-11 form (`0x00`/`0x03` + 7 body bytes + child) whose body parse
//! stays undecoded — every row lives in leaves, so a reader only needs
//! the child pointers and this decoder does not guess at the body.

use crate::error::StorageError;
use crate::jet::index_pages::RowPointer;
use crate::jet::page::PAGE_TYPE_INTERMEDIATE_INDEX;

/// The child page number of an interior entry: the trailing big-endian
/// u32 (observed; the shared fact of every entry shape).
fn child_of(entry: &[u8]) -> Option<u32> {
    if entry.len() < 4 {
        return None;
    }
    let last = entry.len() - 4;
    Some(u32::from_be_bytes([
        entry[last],
        entry[last + 1],
        entry[last + 2],
        entry[last + 3],
    ]))
}

/// One decoded interior entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteriorEntry {
    /// The flag byte (`0x7F` on a full-key entry; `0x00`/`0x03` observed
    /// on the engine's short form).
    pub flag: u8,
    /// The separator's sort-key bytes (the raw sorted image, comparable
    /// against leaf entry bytes); `None` on the engine's short form.
    pub key: Option<Vec<u8>>,
    /// The separator's data-page pointer when the entry carries one.
    pub pointer: Option<RowPointer>,
    /// The child page this entry opens.
    pub child: u32,
}

/// One decoded interior page: the child pointers plus the separators
/// the entries carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteriorPage {
    /// Owning table definition page.
    pub parent: u32,
    /// Entries in stored order.
    pub entries: Vec<InteriorEntry>,
}

/// Decodes an interior page.
pub fn decode_interior(page_no: u32, page: &[u8]) -> Result<InteriorPage, StorageError> {
    if page.len() < crate::jet::index_pages::ENTRY_AREA_AT {
        return Err(corrupt(
            "index interior",
            &format!("page {page_no} is shorter than the entry area"),
        ));
    }
    if page[0] != PAGE_TYPE_INTERMEDIATE_INDEX {
        return Err(corrupt(
            "index interior",
            &format!(
                "page {page_no} carries type 0x{:02x}, not an interior page",
                page[0]
            ),
        ));
    }
    let parent = u32::from_le_bytes(page[4..8].try_into().expect("4 bytes"));
    let bitmap = &page[crate::jet::index_pages::BITMAP_AT..crate::jet::index_pages::ENTRY_AREA_AT];
    let mut bits = Vec::new();
    for (byte_index, byte) in bitmap.iter().enumerate() {
        for bit in 0..8usize {
            if byte >> bit & 1 != 0 {
                bits.push(byte_index * 8 + bit);
            }
        }
    }
    let area = page.len() - crate::jet::index_pages::ENTRY_AREA_AT;
    if bits.last().is_some_and(|last| *last > area) {
        return Err(corrupt(
            "index interior",
            &format!("page {page_no} marks an entry end beyond the entry area"),
        ));
    }
    let declared_free = u16::from_le_bytes([page[2], page[3]]) as usize;
    let end = bits.last().copied().unwrap_or(0);
    let computed_free = page.len() - (crate::jet::index_pages::ENTRY_AREA_AT + end);
    if declared_free != computed_free {
        return Err(corrupt(
            "index interior",
            &format!(
                "page {page_no} declares {declared_free} free bytes but the entry area ends at {end}"
            ),
        ));
    }
    let mut starts = Vec::with_capacity(bits.len());
    if !bits.is_empty() {
        starts.push(0);
        starts.extend_from_slice(&bits[..bits.len() - 1]);
    }
    let mut entries = Vec::with_capacity(starts.len());
    for (position, start) in starts.iter().enumerate() {
        let stop = starts.get(position + 1).copied().unwrap_or(end);
        if stop <= *start || *start >= area {
            return Err(corrupt(
                "index interior",
                &format!("page {page_no} carries an empty or out-of-range entry at {start}"),
            ));
        }
        let Some(bytes) = page.get(
            crate::jet::index_pages::ENTRY_AREA_AT + start
                ..crate::jet::index_pages::ENTRY_AREA_AT + stop,
        ) else {
            return Err(corrupt(
                "index interior",
                &format!("page {page_no} carries a truncated entry at {start}"),
            ));
        };
        entries.push(decode_entry(page_no, *start, bytes)?);
    }
    Ok(InteriorPage { parent, entries })
}

/// Decodes one interior entry image.
fn decode_entry(page_no: u32, at: usize, bytes: &[u8]) -> Result<InteriorEntry, StorageError> {
    let corrupt_entry = |detail: String| corrupt("index interior", &detail);
    let flag = bytes[0];
    let Some(child) = child_of(bytes) else {
        return Err(corrupt_entry(format!(
            "page {page_no} carries a {} byte entry at {at} (shorter than a child pointer)",
            bytes.len()
        )));
    };
    // The body between the flag and the child pointer: a full entry
    // carries a key plus a `(page:u24 BE, row:u8)` pointer (8 bytes);
    // the engine's short form (7 bytes) stays undecoded by design.
    let body = &bytes[1..bytes.len() - 4];
    if body.len() < 8 {
        return Ok(InteriorEntry {
            flag,
            key: None,
            pointer: None,
            child,
        });
    }
    let key = body[..body.len() - 4].to_vec();
    let pointer_bytes = &body[body.len() - 4..];
    let pointer = RowPointer {
        page: u32::from_be_bytes([0, pointer_bytes[0], pointer_bytes[1], pointer_bytes[2]]),
        row: pointer_bytes[3],
    };
    Ok(InteriorEntry {
        flag,
        key: Some(key),
        pointer: Some(pointer),
        child,
    })
}

/// Walks an index B-tree: every leaf page number in key order. The page
/// accessor abstracts over the raw file (a corrupt tree answers a
/// precise error; a cycle or depth beyond eight refuses rather than
/// looping).
pub fn walk_leaves(
    root: u32,
    page_of: &mut dyn FnMut(u32) -> Result<Vec<u8>, StorageError>,
) -> Result<Vec<u32>, StorageError> {
    walk_inner(root, page_of, 0)
}

fn walk_inner(
    page_no: u32,
    page_of: &mut dyn FnMut(u32) -> Result<Vec<u8>, StorageError>,
    depth: usize,
) -> Result<Vec<u32>, StorageError> {
    if depth > 8 {
        return Err(unsupported(format!(
            "the index tree under page {page_no} is deeper than eight levels"
        )));
    }
    let page = page_of(page_no)?;
    match page.first().copied() {
        Some(PAGE_TYPE_INTERMEDIATE_INDEX) => {
            let interior = decode_interior(page_no, &page)
                .map_err(|error| unsupported(format!("walking page {page_no} failed: {error}")))?;
            let mut leaves = Vec::new();
            for entry in &interior.entries {
                leaves.extend(walk_inner(entry.child, page_of, depth + 1)?);
            }
            Ok(leaves)
        }
        Some(crate::jet::page::PAGE_TYPE_INDEX_LEAF) => Ok(vec![page_no]),
        Some(other) => Err(unsupported(format!(
            "page {page_no} under an index root carries type 0x{other:02x}"
        ))),
        None => Err(unsupported(format!(
            "page {page_no} under an index root is empty"
        ))),
    }
}

fn corrupt(context: &str, detail: &str) -> StorageError {
    StorageError::Corrupt {
        context: context.to_owned(),
        detail: detail.to_owned(),
    }
}

fn unsupported(reason: String) -> StorageError {
    StorageError::Unsupported { reason }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::StorageError;
    use crate::jet::index_pages::RowPointer;
    use crate::jet::page::{PAGE_TYPE_INDEX_LEAF, PAGE_TYPE_INTERMEDIATE_INDEX};

    /// Builds an interior page image: header, zero padding, the bitmap
    /// and the entry area (the documented layout — 106.1's record).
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
}
