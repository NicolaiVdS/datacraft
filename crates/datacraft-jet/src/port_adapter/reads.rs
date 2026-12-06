//! The row-read surface of the Jet4 port (phase 139, step 139.2; item
//! M161; split from `port_adapter.rs` to keep the file below the size gate).

use datacraft_core::port::{PortError, RowRange};
use datacraft_core::schema::FieldValue;

use super::{Jet4Port, map_open, no_database, rows};

impl datacraft_core::port::RowReadPort for Jet4Port {
    fn read_rows(&self, table: &str, range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        rows::read_rows(self, table, range)
    }

    /// The TDEF's own row counter (phase 101, step 101.5; item M132) — the
    /// engine maintains it, so a count never reads a row. A stale counter
    /// only overstates the scrollbar; a window past the end reads empty.
    fn row_count(&self, table: &str) -> Result<usize, PortError> {
        let page = self
            .pages
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(table))
            .map(|(_, page)| *page)
            .ok_or_else(|| PortError::TableNotFound(table.to_owned()))?;
        let reader = self.reader.as_ref().ok_or_else(no_database)?;
        let def = crate::jet::tdef::JetTableDef::decode(&reader.file, page).map_err(map_open)?;
        Ok(def.num_rows as usize)
    }

    /// Equality through the physical index when one leads with `column`
    /// (phase 139, step 139.1; item M161); `None` falls back to the scan.
    fn lookup_index(
        &self,
        table: &str,
        column: &str,
        value: &FieldValue,
    ) -> Result<Option<Vec<usize>>, PortError> {
        let page = self.page_of(table)?;
        let reader = self.reader.as_ref().ok_or_else(no_database)?;
        let def = crate::jet::tdef::JetTableDef::decode(&reader.file, page).map_err(map_open)?;
        crate::jet::index_lookup::equality(reader, &def, page, column, value).map_err(map_open)
    }

    fn lookup_range(
        &self,
        table: &str,
        column: &str,
        low: Option<&FieldValue>,
        high: Option<&FieldValue>,
    ) -> Result<Option<Vec<usize>>, PortError> {
        let page = self.page_of(table)?;
        let reader = self.reader.as_ref().ok_or_else(no_database)?;
        let def = crate::jet::tdef::JetTableDef::decode(&reader.file, page).map_err(map_open)?;
        crate::jet::index_lookup::range(reader, &def, page, column, low, high).map_err(map_open)
    }

    fn read_matching_rows(
        &self,
        table: &str,
        column: &str,
        value: &FieldValue,
    ) -> Result<Option<Vec<Vec<FieldValue>>>, PortError> {
        let page = self.page_of(table)?;
        let reader = self.reader.as_ref().ok_or_else(no_database)?;
        let def = crate::jet::tdef::JetTableDef::decode(&reader.file, page).map_err(map_open)?;
        crate::jet::index_lookup::equality_rows(reader, &def, column, value).map_err(map_open)
    }

    fn read_range_rows(
        &self,
        table: &str,
        column: &str,
        low: Option<&FieldValue>,
        high: Option<&FieldValue>,
    ) -> Result<Option<Vec<Vec<FieldValue>>>, PortError> {
        let page = self.page_of(table)?;
        let reader = self.reader.as_ref().ok_or_else(no_database)?;
        let def = crate::jet::tdef::JetTableDef::decode(&reader.file, page).map_err(map_open)?;
        crate::jet::index_lookup::range_rows(reader, &def, column, low, high).map_err(map_open)
    }
}
