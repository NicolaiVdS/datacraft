//! The composite's row read/write forwarding (phase 147 split; L30).

use datacraft_core::port::{PortError, RowRange, RowWriteOp};
use datacraft_core::schema::FieldValue;

use super::{DetectingPort, no_database};

impl datacraft_core::port::RowReadPort for DetectingPort {
    fn read_rows(&self, table: &str, range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        self.session
            .as_ref()
            .ok_or_else(no_database)?
            .read_rows(table, range)
    }

    /// Row count of the session (phase 101, step 101.5; M132) — forwarded
    /// like every other session surface (F17).
    fn row_count(&self, table: &str) -> Result<usize, PortError> {
        self.session
            .as_ref()
            .ok_or_else(no_database)?
            .row_count(table)
    }

    /// The physical-index seam (phase 144, step 144.2; item M164): the
    /// composite must forward every read surface, not only the scans — the
    /// index lookups and the join/filter pushdown would otherwise silently
    /// fall back to full materialization in every composed client.
    fn lookup_index(
        &self,
        table: &str,
        column: &str,
        value: &FieldValue,
    ) -> Result<Option<Vec<usize>>, PortError> {
        self.session
            .as_ref()
            .ok_or_else(no_database)?
            .lookup_index(table, column, value)
    }

    fn lookup_range(
        &self,
        table: &str,
        column: &str,
        low: Option<&FieldValue>,
        high: Option<&FieldValue>,
    ) -> Result<Option<Vec<usize>>, PortError> {
        self.session
            .as_ref()
            .ok_or_else(no_database)?
            .lookup_range(table, column, low, high)
    }

    fn read_matching_rows(
        &self,
        table: &str,
        column: &str,
        value: &FieldValue,
    ) -> Result<Option<Vec<Vec<FieldValue>>>, PortError> {
        self.session
            .as_ref()
            .ok_or_else(no_database)?
            .read_matching_rows(table, column, value)
    }

    fn read_range_rows(
        &self,
        table: &str,
        column: &str,
        low: Option<&FieldValue>,
        high: Option<&FieldValue>,
    ) -> Result<Option<Vec<Vec<FieldValue>>>, PortError> {
        self.session
            .as_ref()
            .ok_or_else(no_database)?
            .read_range_rows(table, column, low, high)
    }
}
impl datacraft_core::port::RowWritePort for DetectingPort {
    fn write_row_ops(&mut self, table: &str, ops: &[RowWriteOp]) -> Result<(), PortError> {
        self.session
            .as_mut()
            .ok_or_else(no_database)?
            .write_row_ops(table, ops)
    }

    fn insert_row(&mut self, table: &str, values: &[FieldValue]) -> Result<(), PortError> {
        self.session
            .as_mut()
            .ok_or_else(no_database)?
            .insert_row(table, values)
    }

    fn restore_row(&mut self, table: &str, values: &[FieldValue]) -> Result<(), PortError> {
        self.session
            .as_mut()
            .ok_or_else(no_database)?
            .restore_row(table, values)
    }

    fn update_row(
        &mut self,
        table: &str,
        row: usize,
        values: &[FieldValue],
    ) -> Result<(), PortError> {
        self.session
            .as_mut()
            .ok_or_else(no_database)?
            .update_row(table, row, values)
    }

    fn delete_row(&mut self, table: &str, row: usize) -> Result<(), PortError> {
        self.session
            .as_mut()
            .ok_or_else(no_database)?
            .delete_row(table, row)
    }
}
