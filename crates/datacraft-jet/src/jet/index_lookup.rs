//! Index-assisted equality lookup (phase 139, step 139.1; item M161).
//!
//! The physical index B-trees written by the engine (phases 106/113) store
//! the sort-ordered key image followed by the data-page row pointer. An
//! equality on the first key column can therefore read the index leaves
//! instead of decoding every data row: this module walks the tree, matches
//! the encoded key prefix and maps the pointer back to the datasheet's
//! live-row index.
//!
//! The caller treats `None` as "no applicable physical index" and falls
//! back to the full scan — the seam never guesses.

use datacraft_core::schema::FieldValue;

use crate::error::StorageError;
use crate::jet::data_page::DataPage;
use crate::jet::index_pages::{
    KeyPart, decode_leaf, entry_pointer, key_image, physical_indexes, walk_leaves,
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

/// The live-row index of a data-page pointer: every non-deleted record
/// before it in the same table, in page/record order (the order
/// [`Jet4TableReader::read_table`] uses).
fn live_row(
    reader: &Jet4TableReader,
    tdef_page: u32,
    page: u32,
    row: usize,
) -> Result<usize, StorageError> {
    let mut count = 0;
    for page_no in 1..=page {
        let bytes = reader.header.page_slice(&reader.file, page_no)?;
        if page_type(bytes) != PAGE_TYPE_DATA {
            continue;
        }
        let decoded = DataPage::decode(bytes)?;
        if decoded.owner != tdef_page {
            continue;
        }
        let limit = if page_no == page {
            row.min(decoded.records.len())
        } else {
            decoded.records.len()
        };
        count += decoded.records[..limit]
            .iter()
            .filter(|record| record.2 & 0x8000 == 0)
            .count();
    }
    Ok(count)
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

    let mut rows = Vec::new();
    for entry in matching_entries(reader, index.root_page, &expected)? {
        let pointer = entry_pointer(&entry)?;
        rows.push(live_row(
            reader,
            tdef_page,
            pointer.page,
            pointer.row as usize,
        )?);
    }
    Ok(Some(rows))
}

/// The entries whose first key component equals `expected`, read from the
/// descent leaf forward along the leaf chain and stopped at the first
/// larger key.
fn matching_entries(
    reader: &Jet4TableReader,
    root: u32,
    expected: &[u8],
) -> Result<Vec<Vec<u8>>, StorageError> {
    let target = &expected[1..];
    let mut page_of = |page_no: u32| {
        reader
            .header
            .page_slice(&reader.file, page_no)
            .map(|bytes| bytes.to_vec())
    };
    let mut entries = Vec::new();
    for leaf_no in walk_leaves(root, &mut page_of)? {
        let page = reader.header.page_slice(&reader.file, leaf_no)?;
        let leaf = decode_leaf(leaf_no, page)?;
        for entry in leaf.entries {
            let key = &entry[1..entry.len() - 4];
            if key > target {
                return Ok(entries);
            }
            if entry.starts_with(expected) {
                entries.push(entry);
            }
        }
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

    let mut page_of = |page_no: u32| {
        reader
            .header
            .page_slice(&reader.file, page_no)
            .map(|bytes| bytes.to_vec())
    };
    let mut rows = Vec::new();
    for leaf_no in walk_leaves(index.root_page, &mut page_of)? {
        let page = reader.header.page_slice(&reader.file, leaf_no)?;
        let leaf = decode_leaf(leaf_no, page)?;
        for entry in leaf.entries {
            if entry.first() != Some(&0x7F) || entry.len() < 1 + width {
                continue;
            }
            let key = &entry[1..1 + width];
            let above = low.as_ref().is_none_or(|bound| key >= bound.as_slice());
            let below = high.as_ref().is_none_or(|bound| key <= bound.as_slice());
            if above && below {
                let pointer = entry_pointer(&entry)?;
                rows.push(live_row(
                    reader,
                    tdef_page,
                    pointer.page,
                    pointer.row as usize,
                )?);
            }
        }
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
