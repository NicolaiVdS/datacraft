//! The shared cross-driver harness (the L30 split of the contract
//! suite): one seeded `Customers` table per driver, both shipped
//! write-capable backends behind the same port trait.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, PortError, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::port_adapter::Jet4Port;
use datacraft_sqlite::SqlitePort;

/// Unique scratch path per test process and call.
pub(crate) fn scratch_path(stem: &str, extension: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-port-contract-{}-{n}-{stem}.{extension}",
        std::process::id()
    ))
}

/// Removes its file when the test ends, whatever the outcome.
pub(crate) struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The three-column reference table shared by every driver below.
pub(crate) fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("Id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Name", FieldKind::Text { max_len: 60 }),
            FieldDef::new("Active", FieldKind::Boolean { tri_state: true }),
        ],
    )
}

/// The reference rows: the fixed `Id` and the variable `Name` columns each
/// carry a NULL. The tri-state Boolean NULL is deliberately absent — the Jet
/// writer cannot encode it yet (M24: a Bool column's value *is* its null-mask
/// bit, so a NULL answers a precise `Unsupported`); SQLite accepts it, and a
/// shared contract must not assert what one shipped driver cannot store.
pub(crate) fn customers_rows() -> Vec<Vec<FieldValue>> {
    vec![
        vec![
            FieldValue::Integer(1),
            FieldValue::Text("Ada".into()),
            FieldValue::Boolean(true),
        ],
        vec![
            FieldValue::Null,
            FieldValue::Null,
            FieldValue::Boolean(false),
        ],
        vec![
            FieldValue::Integer(3),
            FieldValue::Text("Grace".into()),
            FieldValue::Boolean(false),
        ],
    ]
}

/// One seeded driver session (fresh database, `Customers` with three rows).
pub(crate) struct Driver {
    pub(crate) name: &'static str,
    pub(crate) port: Box<dyn StoragePort>,
    pub(crate) _file: Scratch,
}

impl Driver {
    /// Jet4: create → open → seed through the real port.
    pub(crate) fn jet() -> Self {
        let _file = Scratch(scratch_path("jet", "mdb"));
        let mut port = Jet4Port::new();
        port.create_database(&_file.0, DatabaseFormat::Jet4)
            .expect("create the Jet4 scratch file");
        port.open(&_file.0, None)
            .expect("open the Jet4 scratch file");
        Self::seed("jet", Box::new(port), _file)
    }

    /// SQLite: create → open → seed through the real port.
    pub(crate) fn sqlite() -> Self {
        let _file = Scratch(scratch_path("sqlite", "sqlite"));
        let mut port = SqlitePort::new();
        port.create_database(&_file.0, DatabaseFormat::Sqlite)
            .expect("create the SQLite scratch file");
        port.open(&_file.0, None)
            .expect("open the SQLite scratch file");
        Self::seed("sqlite", Box::new(port), _file)
    }

    pub(crate) fn seed(name: &'static str, mut port: Box<dyn StoragePort>, file: Scratch) -> Self {
        port.create_table(&customers())
            .expect("create the reference table");
        for row in customers_rows() {
            port.insert_row("Customers", &row)
                .expect("insert a reference row");
        }
        Self {
            name,
            port,
            _file: file,
        }
    }

    pub(crate) fn read(&self, range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        self.port.read_rows("Customers", range)
    }
}

/// Both shipped write-capable drivers expose the identical read contract.
pub(crate) fn contract_drivers() -> Vec<Driver> {
    vec![Driver::jet(), Driver::sqlite()]
}
