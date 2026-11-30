//! The xlsx writer (phase 110, step 110.1; roadmap §11).
//!
//! `rust_xlsxwriter` behind the optional `xlsx-export` feature — the
//! `pdf-export` precedent: a default-feature core carries no zip stack,
//! and the shipped client roots enable the feature. The workbook is
//! built in memory and only then written, so a failure anywhere before
//! the save never leaves a partial file.
//!
//! Determinism (the export rule): the library stamps the wall-clock
//! creation time into `docProps/core.xml` by default, so the metadata is
//! pinned to a fixed date — same input, byte-identical file.

use crate::export::ExportError;
#[cfg(not(feature = "xlsx-export"))]
use crate::export::XLSX_FEATURE_MISSING;
#[cfg(feature = "xlsx-export")]
use crate::export::spreadsheet::{self, NativeCell};
use crate::schema::{FieldValue, TableDef};

/// The fixed document-creation stamp (the deterministic-write rule; the
/// workbook metadata never carries the wall clock).
#[cfg(feature = "xlsx-export")]
const PINNED_CREATION: (u16, u8, u8) = (2000, 1, 1);

/// Builds the workbook for `rows` of `table` in memory.
///
/// The header row carries the field names in storage order; one row per
/// record in storage order; the sheet name is the clamped table name.
#[cfg(feature = "xlsx-export")]
pub(crate) fn xlsx_bytes(
    table: &TableDef,
    rows: &[Vec<FieldValue>],
) -> Result<Vec<u8>, ExportError> {
    if rows.len() > spreadsheet::MAX_DATA_ROWS {
        return Err(ExportError::Capacity(format!(
            "{}: {} rows exceed Excel's single-sheet capacity of {} data rows — \
             export the table in parts",
            table.name,
            rows.len(),
            spreadsheet::MAX_DATA_ROWS
        )));
    }
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let (year, month, day) = PINNED_CREATION;
    let creation = rust_xlsxwriter::ExcelDateTime::from_ymd(year, month, day)
        .map_err(|error| ExportError::Write(format!("workbook metadata: {error}")))?;
    workbook
        .set_properties(&rust_xlsxwriter::DocProperties::new().set_creation_datetime(&creation));
    let sheet = workbook.add_worksheet();
    let name = spreadsheet::sheet_name(&table.name);
    sheet
        .set_name(&name)
        .map_err(|error| ExportError::Write(format!("sheet name {name:?}: {error}")))?;
    for (column, field) in table.fields.iter().enumerate() {
        write_text(sheet, 0, column, &field.name)?;
    }
    for (index, row) in rows.iter().enumerate() {
        if row.len() != table.fields.len() {
            return Err(shape_error(index, row.len(), table.fields.len()));
        }
        let sheet_row = row_coord(index + 1)?;
        for (column, (field, value)) in table.fields.iter().zip(row).enumerate() {
            let cell = spreadsheet::native_cell(value, Some(&field.kind)).map_err(|reason| {
                ExportError::Unrepresentable(format!(
                    "row {}, field {:?}: {reason}",
                    index + 1,
                    field.name
                ))
            })?;
            let sheet_column = column_coord(column)?;
            match cell {
                NativeCell::Empty => {}
                NativeCell::Boolean(flag) => {
                    sheet
                        .write_boolean(sheet_row, sheet_column, flag)
                        .map_err(cell_error(index, column))
                        .map(|_| ())?;
                }
                NativeCell::Number(number) => {
                    sheet
                        .write_number(sheet_row, sheet_column, number)
                        .map_err(cell_error(index, column))
                        .map(|_| ())?;
                }
                NativeCell::Text(text) => write_text(sheet, index + 1, column, &text)?,
            }
        }
    }
    workbook
        .save_to_buffer()
        .map_err(|error| ExportError::Write(format!("xlsx document: {error}")))
}

/// A default-feature core ships without the writer; the shipped client
/// roots enable the feature, so this answers precisely instead.
#[cfg(not(feature = "xlsx-export"))]
pub(crate) fn xlsx_bytes(
    _table: &TableDef,
    _rows: &[Vec<FieldValue>],
) -> Result<Vec<u8>, ExportError> {
    Err(ExportError::Write(XLSX_FEATURE_MISSING.to_owned()))
}

/// One text cell (`row` 0 is the header row).
#[cfg(feature = "xlsx-export")]
fn write_text(
    sheet: &mut rust_xlsxwriter::Worksheet,
    row: usize,
    column: usize,
    text: &str,
) -> Result<(), ExportError> {
    sheet
        .write_string(row_coord(row)?, column_coord(column)?, text)
        .map_err(cell_error(row.saturating_sub(1), column))
        .map(|_| ())
}

/// A sheet row (the writer's `RowNum` is `u32`).
#[cfg(feature = "xlsx-export")]
fn row_coord(value: usize) -> Result<u32, ExportError> {
    u32::try_from(value).map_err(|_| ExportError::Write(format!("{value}: out of the sheet range")))
}

/// A sheet column (the writer's `ColNum` is `u16` — Excel's 16384-column
/// ceiling).
#[cfg(feature = "xlsx-export")]
fn column_coord(value: usize) -> Result<u16, ExportError> {
    u16::try_from(value).map_err(|_| {
        ExportError::Capacity(format!(
            "{value}: exceeds Excel's single-sheet column capacity"
        ))
    })
}

/// Contexts a cell write failure with its record and column (0-based,
/// the contract's coordinates).
#[cfg(feature = "xlsx-export")]
fn cell_error(index: usize, column: usize) -> impl Fn(rust_xlsxwriter::XlsxError) -> ExportError {
    move |error| ExportError::Write(format!("row {}, column {}: {error}", index + 1, column))
}

/// A row whose arity differs from the table's field count (the shared
/// phase-99 wording).
#[cfg(feature = "xlsx-export")]
fn shape_error(index: usize, found: usize, expected: usize) -> ExportError {
    ExportError::Shape(format!(
        "row {}: {found} values for {expected} fields",
        index + 1
    ))
}

#[cfg(all(test, feature = "xlsx-export"))]
mod tests {
    //! The writer's error paths (the document contracts run through the
    //! command bus in `tests/xlsx_export.rs`).

    use super::*;

    /// The sheet coordinates keep the writer's types honest: rows are
    /// `u32`, columns `u16` (Excel's 16384-column ceiling).
    #[test]
    fn coordinates_refuse_the_sheet_range() {
        assert!(row_coord(u32::MAX as usize + 1).is_err());
        assert_eq!(row_coord(7), Ok(7));
        assert!(column_coord(u16::MAX as usize + 1).is_err());
        assert_eq!(column_coord(16_383), Ok(16_383));
    }

    /// A ragged row is refused with the phase-99 wording before any
    /// workbook is built.
    #[test]
    fn a_ragged_row_is_refused_with_the_shared_wording() {
        let table = crate::schema::TableDef::new(
            "Orders",
            vec![crate::schema::FieldDef::new(
                "Name",
                crate::schema::FieldKind::Text { max_len: 5 },
            )],
        );
        let error = xlsx_bytes(
            &table,
            &[vec![
                FieldValue::Text("a".into()),
                FieldValue::Text("b".into()),
            ]],
        )
        .expect_err("ragged");
        assert!(
            matches!(&error, ExportError::Shape(reason) if reason.contains("2 values for 1 fields")),
            "{error}"
        );
    }
}
