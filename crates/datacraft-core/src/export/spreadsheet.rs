//! Shared spreadsheet mapping (phase 110, step 110.1; roadmap §11).
//!
//! The rules both writers implement, kept crate-free so they are tested
//! (and covered) without the optional writer features:
//!
//! - **Cells stay native where the spreadsheet has a native type:**
//!   numbers (integer, float, currency, decimal under its declared
//!   scale) and booleans. Everything else — dates, binary, GUID, complex
//!   — carries the datasheet's text, the CSV contract (the module docs
//!   of [`crate::export`] record why typed date cells are not written).
//! - **The sheet name is the table name clamped to Excel's rules:** the
//!   five forbidden characters become `_`, the name truncates at 31
//!   characters. Deterministic in both formats.
//! - **Excel's single-sheet capacity is a precise refusal** ([`MAX_DATA_ROWS`]),
//!   not a silently broken workbook.

use crate::present::display_value_for;
use crate::schema::{FieldKind, FieldValue, NumericKind};

/// Excel's hard per-sheet row ceiling; the header row shares it, so one
/// data row fewer is exported. Only the xlsx writer enforces it — ODF
/// defines no per-sheet ceiling.
#[cfg(feature = "xlsx-export")]
pub(crate) const MAX_DATA_ROWS: usize = 1_048_575;

/// The seven characters Excel forbids inside a sheet name.
const FORBIDDEN: [char; 7] = ['\\', '/', '[', ']', ':', '*', '?'];

/// One spreadsheet cell in the writers' shared vocabulary: the mapping
/// from the domain values onto the native text/number/boolean/empty
/// forms, so both writers consume the same decision.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NativeCell {
    /// `Null` — nothing is written; the reader sees an empty cell.
    Empty,
    /// A boolean cell.
    Boolean(bool),
    /// A number cell (currency and decimals arrive under their scale).
    Number(f64),
    /// A text cell (text, memo, and every family the spreadsheet has no
    /// native type for — dates, binary, GUID, complex — as datasheet
    /// text).
    Text(String),
}

/// Maps one domain value onto its spreadsheet cell.
///
/// The only failure is a non-finite float: neither Excel nor ODF defines
/// `NaN`/`Infinity`, so the cell would be a silently broken workbook.
pub(crate) fn native_cell(
    value: &FieldValue,
    kind: Option<&FieldKind>,
) -> Result<NativeCell, String> {
    Ok(match value {
        FieldValue::Null => NativeCell::Empty,
        FieldValue::Boolean(flag) => NativeCell::Boolean(*flag),
        FieldValue::Integer(integer) => NativeCell::Number(*integer as f64),
        FieldValue::Float(float) if float.is_finite() => NativeCell::Number(*float),
        FieldValue::Float(float) => {
            return Err(format!("{float} is not a spreadsheet number"));
        }
        FieldValue::Currency(scaled) => NativeCell::Number(*scaled as f64 / 10_000.0),
        FieldValue::Decimal(scaled) => match kind {
            Some(FieldKind::Number(NumericKind::Decimal { scale, .. })) => {
                NativeCell::Number(*scaled as f64 / 10f64.powi(i32::from(*scale)))
            }
            // A decimal outside a decimal column has no scale context;
            // the raw text is the honest fallback (the JSON scalar rule).
            _ => NativeCell::Text(scaled.to_string()),
        },
        FieldValue::DateTime(_)
        | FieldValue::Text(_)
        | FieldValue::Binary(_)
        | FieldValue::Guid(_)
        | FieldValue::Complex(_) => NativeCell::Text(display_value_for(value, kind)),
    })
}

/// The sheet name for a table: forbidden characters become `_`, the name
/// truncates at Excel's 31-character ceiling.
pub(crate) fn sheet_name(table: &str) -> String {
    table
        .chars()
        .map(|character| {
            if FORBIDDEN.contains(&character) {
                '_'
            } else {
                character
            }
        })
        .take(31)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers stay native under their scale; text families keep the
    /// datasheet form.
    #[test]
    fn native_cells_cover_the_native_families() {
        let decimal = FieldKind::Number(NumericKind::Decimal {
            precision: 10,
            scale: 2,
        });
        assert_eq!(native_cell(&FieldValue::Null, None), Ok(NativeCell::Empty));
        assert_eq!(
            native_cell(&FieldValue::Boolean(true), None),
            Ok(NativeCell::Boolean(true))
        );
        assert_eq!(
            native_cell(&FieldValue::Integer(-3), None),
            Ok(NativeCell::Number(-3.0))
        );
        assert_eq!(
            native_cell(&FieldValue::Float(1.5), None),
            Ok(NativeCell::Number(1.5))
        );
        assert_eq!(
            native_cell(&FieldValue::Currency(12_500), None),
            Ok(NativeCell::Number(1.25))
        );
        assert_eq!(
            native_cell(&FieldValue::Decimal(2_550), Some(&decimal)),
            Ok(NativeCell::Number(25.5))
        );
    }

    /// A decimal outside a decimal column falls back to the raw text (no
    /// scale context to divide by).
    #[test]
    fn a_scaleless_decimal_falls_back_to_text() {
        assert_eq!(
            native_cell(&FieldValue::Decimal(2_550), None),
            Ok(NativeCell::Text("2550".into()))
        );
    }

    /// Dates, binary, GUID and complex cells carry the datasheet's text.
    #[test]
    fn the_text_families_keep_the_datasheet_form() {
        let date = FieldValue::DateTime(0.0);
        assert_eq!(
            native_cell(&date, Some(&FieldKind::DateTime)),
            Ok(NativeCell::Text("1899-12-30 00:00".into()))
        );
        assert_eq!(
            native_cell(&FieldValue::Binary(vec![1, 2]), None),
            Ok(NativeCell::Text("<binary: 2 bytes>".into()))
        );
        assert_eq!(
            native_cell(&FieldValue::Guid([0; 16]), Some(&FieldKind::Guid)),
            Ok(NativeCell::Text(
                "00000000-0000-0000-0000-000000000000".into()
            ))
        );
    }

    /// A non-finite float has no spreadsheet spelling; the field's name
    /// is added by the caller.
    #[test]
    fn a_non_finite_float_is_refused() {
        assert_eq!(
            native_cell(&FieldValue::Float(f64::NAN), None),
            Err("NaN is not a spreadsheet number".to_owned())
        );
        assert_eq!(
            native_cell(&FieldValue::Float(f64::INFINITY), None),
            Err("inf is not a spreadsheet number".to_owned())
        );
    }

    /// The sheet-name clamp: forbidden characters and Excel's
    /// 31-character ceiling.
    #[test]
    fn sheet_names_are_clamped_to_excels_rules() {
        assert_eq!(sheet_name("Orders"), "Orders");
        assert_eq!(sheet_name("Q1/q2"), "Q1_q2");
        assert_eq!(sheet_name("a[b]:c*d?e\\f"), "a_b__c_d_e_f");
        assert_eq!(
            sheet_name("Quarterly Report 2026 For The Whole Company"),
            "Quarterly Report 2026 For The W",
        );
    }

    /// Excel's capacity: the header shares the sheet's row ceiling.
    #[cfg(feature = "xlsx-export")]
    #[test]
    fn the_sheet_capacity_is_excels_row_ceiling() {
        assert_eq!(MAX_DATA_ROWS, 1_048_576 - 1);
    }
}
