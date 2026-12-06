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
}
