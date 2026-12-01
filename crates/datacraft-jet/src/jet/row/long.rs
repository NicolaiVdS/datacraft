//! The external long-value probe (split from `row.rs` for the 500-line gate).
//!
//! A row is safe to rewrite only while every memo/OLE value stays inline:
//! an external LVAL form would be orphaned by an in-place update, so the
//! writer asks this probe before it touches a row.

use crate::error::StorageError;
use crate::jet::tdef::{JetTableDef, JetType};

use super::RowLayout;

/// Whether any memo/OLE column of `row` points at an external long-value
/// storage form (single LVAL record or chain) instead of the inline form
/// the writer emits. Updating such a row would orphan the LVAL pages, so
/// the writer refuses it precisely.
pub(crate) fn has_external_long_value(row: &[u8], def: &JetTableDef) -> Result<bool, StorageError> {
    // A table without a memo/OLE column cannot point at an external long
    // value, and its rows carry no variable tail for the layout parse
    // (`encode_row`'s all-fixed rule): ask the definition first, otherwise
    // the parser reads `var_len`/`eod` out of the fixed bytes.
    let has_long_column = def
        .columns
        .iter()
        .any(|col| !col.is_fixed() && matches!(col.data_type, JetType::Memo | JetType::Ole));
    if !has_long_column {
        return Ok(false);
    }
    let layout = RowLayout::parse(row, false)?;
    for col in &def.columns {
        if col.is_fixed() || !matches!(col.data_type, JetType::Memo | JetType::Ole) {
            continue;
        }
        let index = usize::from(col.var_index.unwrap_or(0));
        if index >= layout.var_len {
            continue;
        }
        let (start, end) = (layout.var_start(row, index), layout.var_end(row, index));
        if end <= start {
            continue; // NULL (empty slot)
        }
        if end > row.len() {
            return Ok(true); // hostile var table: never rewrite it blindly
        }
        if end - start < 4 {
            return Ok(true); // malformed payload: never rewrite it blindly
        }
        let flags =
            u32::from_le_bytes([row[start], row[start + 1], row[start + 2], row[start + 3]])
                & 0xC000_0000;
        if flags != 0x8000_0000 {
            return Ok(true);
        }
    }
    Ok(false)
}
