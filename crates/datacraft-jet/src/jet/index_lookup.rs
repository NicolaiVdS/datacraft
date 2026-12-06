//! Index-assisted equality lookup (phase 139, step 139.1; item M161; tree
//! descent and the engine's compressed entries phase 144, step 144.1; item
//! M164).
//!
//! The physical index B-trees store sort-ordered key images followed by the
//! data-page row pointer. An equality or a range on the first key column
//! reads the index instead of decoding every data row: the reader descends
//! from the root to the first candidate leaf (using each child's first full
//! key), walks the leaf chain until the key passes the target and expands
//! the engine's prefix-compressed entries first.
//!
//! The caller treats `None` as "no applicable physical index" and falls
//! back to the full scan — the seam never guesses.

use datacraft_core::schema::FieldValue;

use crate::error::StorageError;
use crate::jet::data_page::DataPage;
use crate::jet::index_pages::{
    KeyPart, PAGE_TYPE_INTERIOR, PAGE_TYPE_LEAF, decode_leaf, entry_pointer, interior_full_entries,
    key_image, physical_indexes, walk_leaves,
};
use crate::jet::page::{PAGE_TYPE_DATA, page_type};
use crate::jet::reader::Jet4TableReader;
use crate::jet::tdef::JetTableDef;

/// The key image of a domain value, when the lookup supports its family
/// (`None` = let the caller scan).
fn key_part(value: &FieldValue) -> Option<KeyPart<'_>> {
    match value {
        FieldValue::Null => Some(KeyPart::Null),
        FieldValue::Boolean(bit) => Some(KeyPart::Boolean(*bit)),
        FieldValue::Integer(value) => Some(KeyPart::Integer(*value)),
        FieldValue::Float(value) => Some(KeyPart::Double(*value)),
        FieldValue::Currency(value) => Some(KeyPart::Currency(*value)),
        FieldValue::DateTime(value) => Some(KeyPart::DateTime(*value)),
        FieldValue::Text(text) => Some(KeyPart::Text(text)),
        FieldValue::Guid(bytes) => Some(KeyPart::Guid(*bytes)),
        FieldValue::Decimal(_) | FieldValue::Binary(_) | FieldValue::Complex(_) => None,
    }
}

/// Rows whose first indexed column equals `value`, or `None` when no
/// physical index leads with that column (or the value family is not
/// supported by the lookup).
pub fn equality(
    reader: &Jet4TableReader,
    def: &JetTableDef,
    tdef_page: u32,
    column: &str,
    value: &FieldValue,
) -> Result<Option<Vec<usize>>, StorageError> {
    if reader.header().format == crate::types::FormatVersion::Jet3 {
        return Ok(None);
    }
    let Some(position) = def
        .columns
        .iter()
        .position(|entry| entry.name.eq_ignore_ascii_case(column))
    else {
        return Ok(None);
    };
    let column_id = def.columns[position].column_id;
    let Some(index) = physical_indexes(def)?
        .into_iter()
        .find(|index| index.columns.first() == Some(&column_id))
    else {
        return Ok(None);
    };
    if index.root_page == 0 {
        return Ok(None);
    }
    let Some(part) = key_part(value) else {
        return Ok(None);
    };
    let Some(payload) = key_image(&part)? else {
        // NULL components carry the flag byte alone.
        return Ok(None);
    };
    let mut expected = Vec::with_capacity(payload.len() + 1);
    expected.push(0x7F);
    expected.extend_from_slice(&payload);

    let mut pointers = Vec::new();
    for entry in matching_entries(reader, index.root_page, &expected)? {
        pointers.push(entry_pointer(&entry)?);
    }
    let rows = live_rows(reader, tdef_page, &pointers)?;
    Ok(Some(rows))
}

/// The live-row indices of `pointers`, resolved in one pass over the table's
/// data pages (the former per-pointer scan was O(entries x pages), which
/// made a 10 000-row duplicate key take minutes).
fn live_rows(
    reader: &Jet4TableReader,
    tdef_page: u32,
    pointers: &[crate::jet::index_pages::RowPointer],
) -> Result<Vec<usize>, StorageError> {
    let mut wanted: std::collections::BTreeMap<(u32, u8), usize> = pointers
        .iter()
        .enumerate()
        .map(|(position, pointer)| ((pointer.page, pointer.row), position))
        .collect();
    let mut resolved = vec![None; pointers.len()];
    let mut live = 0usize;
    for page_no in 1..=reader.header.page_count {
        if wanted.is_empty() {
            break;
        }
        let page_no = page_no as u32;
        let bytes = reader.header.page_slice(&reader.file, page_no)?;
        if page_type(bytes) != PAGE_TYPE_DATA {
            continue;
        }
        let decoded = DataPage::decode(bytes)?;
        if decoded.owner != tdef_page {
            continue;
        }
        for (slot, record) in decoded.records.iter().enumerate() {
            if record.2 & 0x8000 != 0 {
                continue;
            }
            if let Some(position) = wanted.remove(&(page_no, slot as u8)) {
                resolved[position] = Some(live);
            }
            live += 1;
        }
    }
    Ok(resolved.into_iter().flatten().collect())
}

/// The first full key image of the subtree under `page_no` (the first entry
/// of a page is never prefix-compressed), or `None` when the page does not
/// expose it.
fn first_key_of(reader: &Jet4TableReader, page_no: u32) -> Result<Option<Vec<u8>>, StorageError> {
    let page = reader.header.page_slice(&reader.file, page_no)?;
    match page.first().copied() {
        Some(PAGE_TYPE_LEAF) => {
            let leaf = decode_leaf(page_no, page)?;
            let Some(full) = leaf.expanded_entries() else {
                return Ok(None);
            };
            let Some(first) = full.first() else {
                return Ok(None);
            };
            if first.len() < 5 {
                return Ok(None);
            }
            Ok(Some(first[1..first.len() - 4].to_vec()))
        }
        Some(PAGE_TYPE_INTERIOR) => {
            let Some(full) = interior_full_entries(page_no, page)? else {
                return Ok(None);
            };
            let Some(first) = full.first() else {
                return Ok(None);
            };
            if first.len() < 9 {
                return Ok(None);
            }
            Ok(Some(first[1..first.len() - 8].to_vec()))
        }
        _ => Ok(None),
    }
}

/// Descends from `root` to the leaf that can hold `target`, choosing the
/// last child whose *first* key is `<= target`. Reading one page per child
/// keeps the navigation exact without relying on the compressed separator
/// form (the engine compresses interior suffixes against the previous key).
/// `None` when a page does not expose its first key — the caller then walks
/// the whole leaf chain (correct, just slower).
fn descend(
    reader: &Jet4TableReader,
    root: u32,
    target: &[u8],
) -> Result<Option<u32>, StorageError> {
    let mut page_no = root;
    for _ in 0..=8 {
        let page = reader.header.page_slice(&reader.file, page_no)?;
        match page.first().copied() {
            Some(PAGE_TYPE_LEAF) => return Ok(Some(page_no)),
            Some(PAGE_TYPE_INTERIOR) => {
                let interior = crate::jet::index_pages::decode_interior(page_no, page)?;
                let Some(first_child) = interior.entries.first() else {
                    return Ok(None);
                };
                let mut chosen = first_child.child;
                for entry in &interior.entries {
                    let Some(first) = first_key_of(reader, entry.child)? else {
                        return Ok(None);
                    };
                    if first.as_slice() <= target {
                        chosen = entry.child;
                    } else {
                        break;
                    }
                }
                page_no = chosen;
            }
            _ => return Ok(None),
        }
    }
    Ok(None)
}

/// The leaf to start an index scan at: the descended leaf, or the first leaf
/// of the tree when the interior separators are not decodable.
fn start_leaf(
    reader: &Jet4TableReader,
    root: u32,
    target: &[u8],
) -> Result<Option<u32>, StorageError> {
    if let Some(leaf) = descend(reader, root, target)? {
        return Ok(Some(leaf));
    }
    let mut page_of = |page_no: u32| {
        reader
            .header
            .page_slice(&reader.file, page_no)
            .map(|bytes| bytes.to_vec())
    };
    Ok(walk_leaves(root, &mut page_of)?.first().copied())
}

/// The entries whose first key component equals `expected`, read from the
/// descended leaf forward along the leaf chain and stopped at the first
/// larger key. Entry keys are expanded first: engine-written pages carry
/// suffixes of the previous full key (prefix compression).
fn matching_entries(
    reader: &Jet4TableReader,
    root: u32,
    expected: &[u8],
) -> Result<Vec<Vec<u8>>, StorageError> {
    let target = &expected[1..];
    let Some(mut leaf_no) = start_leaf(reader, root, target)? else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::new();
    while leaf_no != 0 {
        let page = reader.header.page_slice(&reader.file, leaf_no)?;
        let leaf = decode_leaf(leaf_no, page)?;
        let Some(full) = leaf.expanded_entries() else {
            return Err(StorageError::Corrupt {
                context: "index lookup".into(),
                detail: format!(
                    "leaf {leaf_no} does not carry decodable index entries \
                     (neither full keys nor the engine's suffix form)"
                ),
            });
        };
        for entry in full {
            if entry.len() < 5 {
                return Err(StorageError::Corrupt {
                    context: "index lookup".into(),
                    detail: format!("leaf {leaf_no} carries a {} byte entry", entry.len()),
                });
            }
            let key = &entry[1..entry.len() - 4];
            if key > target {
                return Ok(entries);
            }
            if entry.starts_with(expected) {
                entries.push(entry);
            }
        }
        leaf_no = leaf.next_leaf;
    }
    Ok(entries)
}

/// The fixed byte width of a sort-ordered key component, when the lookup
/// can address it (variable text keys stay on the scan path).
fn key_width(part: &KeyPart<'_>) -> Option<usize> {
    match part {
        KeyPart::Boolean(_) | KeyPart::Byte(_) => Some(1),
        KeyPart::SmallInteger(_) => Some(2),
        KeyPart::Integer(_) | KeyPart::Single(_) => Some(4),
        KeyPart::Currency(_) | KeyPart::Double(_) | KeyPart::DateTime(_) => Some(8),
        KeyPart::Guid(_) => Some(18),
        KeyPart::Null | KeyPart::Text(_) => None,
    }
}

/// Rows whose first indexed column lies in the inclusive `low..=high`
/// range, or `None` when no physical index applies or a bound is not a
/// fixed-width family. An absent bound is open on that side.
pub fn range(
    reader: &Jet4TableReader,
    def: &JetTableDef,
    tdef_page: u32,
    column: &str,
    low: Option<&FieldValue>,
    high: Option<&FieldValue>,
) -> Result<Option<Vec<usize>>, StorageError> {
    if reader.header().format == crate::types::FormatVersion::Jet3 {
        return Ok(None);
    }
    let Some(position) = def
        .columns
        .iter()
        .position(|entry| entry.name.eq_ignore_ascii_case(column))
    else {
        return Ok(None);
    };
    let column_id = def.columns[position].column_id;
    let Some(index) = physical_indexes(def)?
        .into_iter()
        .find(|index| index.columns.first() == Some(&column_id))
    else {
        return Ok(None);
    };
    if index.root_page == 0 {
        return Ok(None);
    }
    let encode = |value: &FieldValue| -> Option<Vec<u8>> {
        let part = key_part(value)?;
        key_width(&part)?;
        key_image(&part).ok()?
    };
    let low = match low {
        Some(value) => match encode(value) {
            Some(bytes) => Some(bytes),
            None => return Ok(None),
        },
        None => None,
    };
    let high = match high {
        Some(value) => match encode(value) {
            Some(bytes) => Some(bytes),
            None => return Ok(None),
        },
        None => None,
    };
    let width = low
        .as_ref()
        .map(Vec::len)
        .or_else(|| high.as_ref().map(Vec::len))
        .expect("a range needs at least one bound");

    let target = low.as_deref().unwrap_or(&[]);
    let Some(mut leaf_no) = start_leaf(reader, index.root_page, target)? else {
        return Ok(Some(Vec::new()));
    };
    let mut pointers = Vec::new();
    while leaf_no != 0 {
        let page = reader.header.page_slice(&reader.file, leaf_no)?;
        let leaf = decode_leaf(leaf_no, page)?;
        let Some(full) = leaf.expanded_entries() else {
            return Err(StorageError::Corrupt {
                context: "index lookup".into(),
                detail: format!("leaf {leaf_no} does not carry decodable index entries"),
            });
        };
        for entry in full {
            if entry.first() != Some(&0x7F) || entry.len() < 1 + width {
                continue;
            }
            let key = &entry[1..1 + width];
            if high.as_ref().is_some_and(|bound| key > bound.as_slice()) {
                return Ok(Some(live_rows(reader, tdef_page, &pointers)?));
            }
            let above = low.as_ref().is_none_or(|bound| key >= bound.as_slice());
            if above {
                pointers.push(entry_pointer(&entry)?);
            }
        }
        leaf_no = leaf.next_leaf;
    }
    Ok(Some(live_rows(reader, tdef_page, &pointers)?))
}

/// The matching rows themselves for an inclusive range bound, decoded from
/// the index pointers (the join/filter pushdown; phase 144, step 144.2).
pub fn range_rows(
    reader: &Jet4TableReader,
    def: &JetTableDef,
    column: &str,
    low: Option<&FieldValue>,
    high: Option<&FieldValue>,
) -> Result<Option<Vec<Vec<FieldValue>>>, StorageError> {
    if reader.header().format == crate::types::FormatVersion::Jet3 {
        return Ok(None);
    }
    let Some(position) = def
        .columns
        .iter()
        .position(|entry| entry.name.eq_ignore_ascii_case(column))
    else {
        return Ok(None);
    };
    let column_id = def.columns[position].column_id;
    let Some(index) = physical_indexes(def)?
        .into_iter()
        .find(|index| index.columns.first() == Some(&column_id))
    else {
        return Ok(None);
    };
    if index.root_page == 0 {
        return Ok(None);
    }
    let encode = |value: &FieldValue| -> Option<Vec<u8>> {
        let part = key_part(value)?;
        key_width(&part)?;
        key_image(&part).ok()?
    };
    let low = match low {
        Some(value) => match encode(value) {
            Some(bytes) => Some(bytes),
            None => return Ok(None),
        },
        None => None,
    };
    let high = match high {
        Some(value) => match encode(value) {
            Some(bytes) => Some(bytes),
            None => return Ok(None),
        },
        None => None,
    };
    let width = low
        .as_ref()
        .map(Vec::len)
        .or_else(|| high.as_ref().map(Vec::len))
        .expect("a range needs at least one bound");

    let target = low.as_deref().unwrap_or(&[]);
    let Some(mut leaf_no) = start_leaf(reader, index.root_page, target)? else {
        return Ok(Some(Vec::new()));
    };
    let mut rows = Vec::new();
    while leaf_no != 0 {
        let page = reader.header.page_slice(&reader.file, leaf_no)?;
        let leaf = decode_leaf(leaf_no, page)?;
        let Some(full) = leaf.expanded_entries() else {
            return Err(StorageError::Corrupt {
                context: "index lookup".into(),
                detail: format!("leaf {leaf_no} does not carry decodable index entries"),
            });
        };
        for entry in full {
            if entry.first() != Some(&0x7F) || entry.len() < 1 + width {
                continue;
            }
            let key = &entry[1..1 + width];
            if high.as_ref().is_some_and(|bound| key > bound.as_slice()) {
                return Ok(Some(rows));
            }
            if low.as_ref().is_none_or(|bound| key >= bound.as_slice()) {
                let pointer = entry_pointer(&entry)?;
                let data = reader.header.page_slice(&reader.file, pointer.page)?;
                let decoded = DataPage::decode(data)?;
                let record =
                    reader.resolve_record(data, &decoded, pointer.row as usize, 0, false)?;
                let values = crate::jet::row::decode_row(
                    record,
                    def,
                    &reader.file,
                    reader.header.page_size,
                )?;
                rows.push(values.iter().map(crate::mapping::to_field_value).collect());
            }
        }
        leaf_no = leaf.next_leaf;
    }
    Ok(Some(rows))
}

/// The matching rows themselves, decoded from the index pointers (phase
/// 139, step 139.2; item M161). Only the pointed data records are
/// resolved — the rest of the table stays undecoded.
pub fn equality_rows(
    reader: &Jet4TableReader,
    def: &JetTableDef,
    column: &str,
    value: &FieldValue,
) -> Result<Option<Vec<Vec<FieldValue>>>, StorageError> {
    if reader.header().format == crate::types::FormatVersion::Jet3 {
        return Ok(None);
    }
    let Some(position) = def
        .columns
        .iter()
        .position(|entry| entry.name.eq_ignore_ascii_case(column))
    else {
        return Ok(None);
    };
    let column_id = def.columns[position].column_id;
    let Some(index) = physical_indexes(def)?
        .into_iter()
        .find(|index| index.columns.first() == Some(&column_id))
    else {
        return Ok(None);
    };
    if index.root_page == 0 {
        return Ok(None);
    }
    let Some(part) = key_part(value) else {
        return Ok(None);
    };
    let Some(payload) = key_image(&part)? else {
        return Ok(None);
    };
    let mut expected = Vec::with_capacity(payload.len() + 1);
    expected.push(0x7F);
    expected.extend_from_slice(&payload);

    let mut rows = Vec::new();
    for entry in matching_entries(reader, index.root_page, &expected)? {
        let pointer = entry_pointer(&entry)?;
        let data = reader.header.page_slice(&reader.file, pointer.page)?;
        let decoded = DataPage::decode(data)?;
        let record = reader.resolve_record(data, &decoded, pointer.row as usize, 0, false)?;
        let values =
            crate::jet::row::decode_row(record, def, &reader.file, reader.header.page_size)?;
        rows.push(values.iter().map(crate::mapping::to_field_value).collect());
    }
    Ok(Some(rows))
}
