//! Range lookups over the physical index (phase 147 split; L30).

use datacraft_core::schema::FieldValue;

use crate::StorageError;
use crate::jet::data_page::DataPage;
use crate::jet::index_pages::{decode_leaf, entry_pointer, key_image, physical_indexes};
use crate::jet::reader::Jet4TableReader;
use crate::jet::tdef::JetTableDef;

use super::{key_part, key_width, live_rows, start_leaf};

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
    let Some(width) = low
        .as_ref()
        .map(Vec::len)
        .or_else(|| high.as_ref().map(Vec::len))
    else {
        // Two open bounds cannot narrow anything: the caller falls back to
        // the full scan (M169).
        return Ok(None);
    };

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
    let Some(width) = low
        .as_ref()
        .map(Vec::len)
        .or_else(|| high.as_ref().map(Vec::len))
    else {
        // Two open bounds cannot narrow anything: the caller falls back to
        // the full scan (M169).
        return Ok(None);
    };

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
