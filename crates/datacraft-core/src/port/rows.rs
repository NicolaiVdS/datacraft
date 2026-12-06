//! Windowed row reads (phase 137, step 137.2; item M160; split from
//! `port.rs`).

use super::{PortError, RowRange};
use crate::schema::FieldValue;

/// The read side of the row store.
pub trait RowReadPort {
    /// Reads a window of rows as domain values. A window starting at
    /// `row_count` is empty; anything beyond fails with
    /// [`PortError::OutOfRange`].
    fn read_rows(&self, table: &str, range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError>;
    /// Number of rows the table currently holds (phase 101, step 101.5;
    /// item M132): the datasheet sizes its window cache from this without
    /// reading a row. Backends without a cheap count answer
    /// [`PortError::Unsupported`] — the client then reads the whole table
    /// like before.
    fn row_count(&self, table: &str) -> Result<usize, PortError> {
        let _ = table;
        Err(PortError::Unsupported {
            reason: "this backend cannot count rows without reading them".to_owned(),
        })
    }
    /// Live-row indices whose `column` equals `value`, through a physical
    /// index when the source has one (phase 139, step 139.1; item M161).
    /// `None` means "no applicable index" — the caller falls back to the
    /// full scan, so a backend without an index never guesses.
    fn lookup_index(
        &self,
        table: &str,
        column: &str,
        value: &FieldValue,
    ) -> Result<Option<Vec<usize>>, PortError> {
        let _ = (table, column, value);
        Ok(None)
    }
    /// Live-row indices whose `column` lies in the inclusive `low..=high`
    /// range, through a physical index when the source has one (phase 139,
    /// step 139.1; item M161). `None` falls back to the scan; fixed-width
    /// key families are addressable, variable text stays on the scan path.
    fn lookup_range(
        &self,
        table: &str,
        column: &str,
        low: Option<&FieldValue>,
        high: Option<&FieldValue>,
    ) -> Result<Option<Vec<usize>>, PortError> {
        let _ = (table, column, low, high);
        Ok(None)
    }
    /// The rows whose `column` equals `value`, decoded through the index
    /// pointers (phase 139, step 139.2; item M161). `None` when no index
    /// applies; the caller then reads the full table.
    fn read_matching_rows(
        &self,
        table: &str,
        column: &str,
        value: &FieldValue,
    ) -> Result<Option<Vec<Vec<FieldValue>>>, PortError> {
        let _ = (table, column, value);
        Ok(None)
    }
    /// The rows whose `column` lies in the inclusive `low..=high` range,
    /// decoded through the index pointers (phase 144, step 144.2; item
    /// M164 — the join/filter pushdown). `None` falls back to the scan.
    fn read_range_rows(
        &self,
        table: &str,
        column: &str,
        low: Option<&FieldValue>,
        high: Option<&FieldValue>,
    ) -> Result<Option<Vec<Vec<FieldValue>>>, PortError> {
        let _ = (table, column, low, high);
        Ok(None)
    }
}
