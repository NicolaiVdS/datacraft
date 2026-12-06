//! The picky fallback driver (step 137.2, item M160; split out of
//! `detecting_edges.rs` to keep the file below the size gate).

use std::path::Path;

use datacraft_core::port::*;
use datacraft_core::schema::{FieldValue, TableDef};

/// A fallback driver that declines every open unless the path carries the
/// marker suffix — the composite must not care which driver answers.
pub(super) struct PickyFallback;

impl datacraft_core::port::DriverPort for PickyFallback {
    fn driver_id(&self) -> DriverId {
        DriverId::new("picky")
    }
    fn source_format(&self) -> Option<DatabaseFormat> {
        Some(DatabaseFormat::Csv)
    }
    fn capabilities(&self) -> DriverCapabilities {
        let mut caps = DriverCapabilities::none();
        caps.read_tables = true;
        caps.create_database = true;
        caps
    }
    fn open(&mut self, path: &Path, _password: Option<&str>) -> Result<OpenedDatabase, PortError> {
        if path.extension().is_some_and(|ext| ext == "picky") {
            return Ok(OpenedDatabase {
                name: path
                    .file_stem()
                    .map_or_else(|| "picky".to_owned(), |s| s.to_string_lossy().into_owned()),
                format: DatabaseFormat::Csv,
                lock_file: None,
            });
        }
        Err(PortError::OpenFailed {
            detail: format!("{}: not a picky source", path.display()),
        })
    }
    fn close(&mut self) {}
}

impl datacraft_core::port::CatalogPort for PickyFallback {
    fn tables(&self) -> Vec<TableDef> {
        Vec::new()
    }
    fn relationships(&self) -> Result<Vec<Relationship>, PortError> {
        Ok(Vec::new())
    }
}

impl datacraft_core::port::RowReadPort for PickyFallback {
    fn read_rows(&self, _table: &str, _range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        Ok(Vec::new())
    }
}

impl datacraft_core::port::RowWritePort for PickyFallback {
    fn insert_row(&mut self, _table: &str, _values: &[FieldValue]) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "picky".to_owned(),
        })
    }
    fn update_row(
        &mut self,
        _table: &str,
        _row: usize,
        _values: &[FieldValue],
    ) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "picky".to_owned(),
        })
    }
    fn delete_row(&mut self, _table: &str, _row: usize) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "picky".to_owned(),
        })
    }
}

impl datacraft_core::port::SchemaPort for PickyFallback {
    fn create_table(&mut self, _definition: &TableDef) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "picky".to_owned(),
        })
    }
    fn drop_table(&mut self, _name: &str) -> Result<String, PortError> {
        Err(PortError::Unsupported {
            reason: "picky".to_owned(),
        })
    }
}

impl datacraft_core::port::MaintenancePort for PickyFallback {
    fn create_database(&mut self, path: &Path, _format: DatabaseFormat) -> Result<(), PortError> {
        std::fs::create_dir_all(path).map_err(|e| PortError::WriteFailed {
            detail: format!("{}: {e}", path.display()),
        })
    }
}
