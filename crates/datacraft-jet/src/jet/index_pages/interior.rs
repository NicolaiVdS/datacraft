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

/// The interior entries' full key images, expanding the engine's
/// prefix-compressed short form (the first entry is full, later entries are
/// suffixes of the previous key). `None` when the page does not fit the
/// shape; the caller falls back to the full tree walk.
pub fn interior_full_entries(
    _page_no: u32,
    page: &[u8],
) -> Result<Option<Vec<Vec<u8>>>, StorageError> {
    if page.len() < crate::jet::index_pages::ENTRY_AREA_AT
        || page[0] != PAGE_TYPE_INTERMEDIATE_INDEX
    {
        return Ok(None);
    }
    let water = crate::jet::index_pages::ENTRY_AREA_AT;
    let area = page.len() - water;
    let bitmap = &page[crate::jet::index_pages::BITMAP_AT..water];
    let mut bits = Vec::new();
    for (byte_index, byte) in bitmap.iter().enumerate() {
        for bit in 0..8usize {
            if byte >> bit & 1 != 0 {
                bits.push(byte_index * 8 + bit);
            }
        }
    }
    let end = bits.last().copied().unwrap_or(0);
    let mut starts = Vec::with_capacity(bits.len());
    if !bits.is_empty() {
        starts.push(0);
        starts.extend_from_slice(&bits[..bits.len() - 1]);
    }
    let mut raw = Vec::with_capacity(starts.len());
    for (position, start) in starts.iter().enumerate() {
        let stop = starts.get(position + 1).copied().unwrap_or(end);
        if stop <= *start || stop > area {
            return Ok(None);
        }
        let Some(bytes) = page.get(water + start..water + stop) else {
            return Ok(None);
        };
        raw.push(bytes.to_vec());
    }
    Ok(crate::jet::index_pages::expanded_prefix_entries(&raw, 8))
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

/// Encodes an interior page (phase 106, step 106.4; item M139). Every
/// entry must be the full observed form (flag + key + pointer + child —
/// our writer never emits the engine's short form). An entry area that
/// does not fit answers `Unsupported` — the caller splits, never
/// truncates.
pub fn encode_interior(interior: &InteriorPage, page_size: usize) -> Result<Vec<u8>, StorageError> {
    if page_size < crate::jet::index_pages::ENTRY_AREA_AT {
        return Err(StorageError::Unsupported {
            reason: format!("a page of {page_size} bytes cannot hold an index interior"),
        });
    }
    let mut page = vec![0u8; page_size];
    page[0] = PAGE_TYPE_INTERMEDIATE_INDEX;
    page[1] = 0x01;
    page[4..8].copy_from_slice(&interior.parent.to_le_bytes());
    let mut bits: Vec<usize> = Vec::with_capacity(interior.entries.len());
    let mut at = crate::jet::index_pages::ENTRY_AREA_AT;
    for (position, entry) in interior.entries.iter().enumerate() {
        if position > 0 {
            bits.push(at - crate::jet::index_pages::ENTRY_AREA_AT);
        }
        // The entry image: flag + key bytes + `(page:u24 BE, row:u8)`
        // pointer + the child page as the trailing big-endian u32.
        let mut image = vec![entry.flag];
        if let Some(key) = &entry.key {
            image.extend_from_slice(key);
        }
        match &entry.pointer {
            Some(pointer) => {
                image.extend_from_slice(&pointer.page.to_be_bytes()[1..4]);
                image.push(pointer.row);
            }
            None => image.extend_from_slice(&[0u8; 7]),
        }
        image.extend_from_slice(&entry.child.to_be_bytes());
        let Some(slot) = page.get_mut(at..at + image.len()) else {
            return Err(StorageError::Unsupported {
                reason: format!(
                    "the index interior needs {} bytes but its entry area holds {} — the                      caller splits, never truncates",
                    at + image.len() - crate::jet::index_pages::ENTRY_AREA_AT,
                    page_size - crate::jet::index_pages::ENTRY_AREA_AT
                ),
            });
        };
        slot.copy_from_slice(&image);
        at += image.len();
    }
    if !interior.entries.is_empty() {
        bits.push(at - crate::jet::index_pages::ENTRY_AREA_AT);
    }
    for bit in bits {
        if bit / 8 >= crate::jet::index_pages::BITMAP_LEN {
            return Err(StorageError::Unsupported {
                reason: format!("index interior entry offset {bit} exceeds the bitmap range"),
            });
        }
        page[crate::jet::index_pages::BITMAP_AT + bit / 8] |= 1 << (bit % 8);
    }
    let free = (page_size - at) as u16;
    page[2..4].copy_from_slice(&free.to_le_bytes());
    Ok(page)
}

#[cfg(test)]
mod encode_tests {
    use super::*;

    /// The encoder produces the exact bytes the engine writes for a full
    /// entry (observed, 106.1): flag + key + pointer + child BE u32.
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
        assert_eq!(
            encoded[crate::jet::index_pages::BITMAP_AT + 13 / 8],
            1 << (13 % 8)
        );
        assert_eq!(
            4096 - (0x1E0 + 13) as u16,
            u16::from_le_bytes([encoded[2], encoded[3]])
        );
    }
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
mod tests;
