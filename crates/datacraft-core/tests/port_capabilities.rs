//! Capability sub-trait contract (step 137.2, item M160).
//!
//! The port is split into cohesive capability sub-traits. This test pins the
//! contract from the driver side: a read-only source implements the identity,
//! catalog, row-read, schema, maintenance and native-SQL surfaces and only
//! carries the three write defaults, while the composite `StoragePort` stays
//! usable as one object. Before the split the imports below do not resolve —
//! the compiler error is the RED evidence.

use std::path::Path;

use datacraft_core::port::{
    CatalogPort, DatabaseFormat, DriverCapabilities, DriverId, DriverPort, MaintenancePort,
    NativeSqlPort, OpenedDatabase, PortError, Relationship, RowRange, RowReadPort, RowWritePort,
    SchemaPort, StoragePort,
};
use datacraft_core::schema::{FieldValue, TableDef};

/// A source that only reads: it inherits the writable surfaces as precise
/// `Unsupported` answers instead of implementing a 42-method god trait.
#[derive(Default)]
struct ReadOnlyPort {
    tables: Vec<TableDef>,
}

impl DriverPort for ReadOnlyPort {
    fn driver_id(&self) -> DriverId {
        DriverId::new("read-only")
    }

    fn capabilities(&self) -> DriverCapabilities {
        DriverCapabilities::none()
    }

    fn open(&mut self, _path: &Path, _password: Option<&str>) -> Result<OpenedDatabase, PortError> {
        Ok(OpenedDatabase {
            name: "read-only".to_owned(),
            format: DatabaseFormat::Csv,
            lock_file: None,
        })
    }

    fn close(&mut self) {}
}

impl CatalogPort for ReadOnlyPort {
    fn tables(&self) -> Vec<TableDef> {
        self.tables.clone()
    }

    fn relationships(&self) -> Result<Vec<Relationship>, PortError> {
        Ok(Vec::new())
    }
}

impl RowReadPort for ReadOnlyPort {
    fn read_rows(&self, _table: &str, _range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        Ok(Vec::new())
    }
}

impl RowWritePort for ReadOnlyPort {
    fn insert_row(&mut self, _table: &str, _values: &[FieldValue]) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "read-only source".to_owned(),
        })
    }

    fn update_row(
        &mut self,
        _table: &str,
        _row: usize,
        _values: &[FieldValue],
    ) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "read-only source".to_owned(),
        })
    }

    fn delete_row(&mut self, _table: &str, _row: usize) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "read-only source".to_owned(),
        })
    }
}

impl SchemaPort for ReadOnlyPort {
    fn create_table(&mut self, _definition: &TableDef) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "read-only source".to_owned(),
        })
    }

    fn drop_table(&mut self, _name: &str) -> Result<String, PortError> {
        Err(PortError::Unsupported {
            reason: "read-only source".to_owned(),
        })
    }
}

impl MaintenancePort for ReadOnlyPort {}

impl NativeSqlPort for ReadOnlyPort {}

/// The composite trait accepts the capability composition through its
/// blanket implementation.
fn assert_storage_port<T: StoragePort>() {}

#[test]
fn a_read_only_driver_composes_into_the_storage_port() {
    assert_storage_port::<ReadOnlyPort>();

    let mut port: Box<dyn StoragePort> = Box::new(ReadOnlyPort::default());
    assert_eq!(port.driver_id().as_str(), "read-only");
    assert!(!port.capabilities().write_rows);
    assert!(port.close_or_read().is_ok());
}

/// Small extension through the object so the test also exercises a call on
/// the composite itself (method resolution through the supertraits).
trait CloseOrRead {
    fn close_or_read(&mut self) -> Result<usize, PortError>;
}

impl CloseOrRead for dyn StoragePort {
    fn close_or_read(&mut self) -> Result<usize, PortError> {
        self.close();
        self.read_rows("anything", RowRange { start: 0, len: 0 })
            .map(|rows| rows.len())
    }
}
