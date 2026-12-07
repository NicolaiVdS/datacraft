//! Storage port (step 4.1, item H13).
//!
//! The command core performs storage I/O only through this core-owned
//! trait: real Jet/ACE backends implement it (dependency direction
//! `storage → core`), headless tests use [`MockPort`]. No storage type
//! crosses into the core vocabulary.

use serde::{Deserialize, Serialize};

mod capabilities;
mod catalog;
mod driver;
mod family;
mod format;
mod maintenance;
mod native_sql;
mod native_view;
mod relationships;
mod rows;
mod schema;
mod source_objects;
mod write_op;
mod writes;

pub use capabilities::{DriverCapabilities, DriverId, DriverInfo, Support};
pub use catalog::CatalogPort;
pub use datacraft_query::native_query::{
    NativeJoin, NativeJoinKind, NativeOrder, NativeQuery, NativeQueryColumn, NativeQueryKind,
};
pub use driver::DriverPort;
pub use family::{DatabaseFamily, sniff_database_family};
pub use format::{DatabaseFormat, SqlDialect};
pub use maintenance::MaintenancePort;
pub use native_sql::NativeSqlPort;
pub use native_view::NativeView;
pub use relationships::{Relationship, RelationshipGroup};
pub use rows::RowReadPort;
pub use schema::SchemaPort;
pub use source_objects::{
    LinkKind, LinkedTable, NativeObject, NativeObjectKind, SourceFact, SourceFacts, SourceIndex,
    SourceTrigger,
};
pub use writes::RowWritePort;

/// Errors a storage backend reports through the port.
///
/// `#[non_exhaustive]` (M22, ADR-7): adding a variant is not a breaking
/// change for drivers or clients compiled against a published core —
/// out-of-crate consumers match with a wildcard arm.
#[derive(Debug)]
#[non_exhaustive]
pub enum PortError {
    /// Opening the database file failed.
    OpenFailed {
        /// Concrete, locatable detail.
        detail: String,
    },
    /// The requested table does not exist.
    TableNotFound(String),
    /// A write operation failed.
    WriteFailed {
        /// Concrete, locatable detail.
        detail: String,
    },
    /// The file is valid but uses a feature the backend does not support.
    Unsupported {
        /// What is unsupported and why.
        reason: String,
    },
    /// A row window starts beyond the table's rows.
    OutOfRange {
        /// Name of the table addressed.
        table: String,
        /// First requested row index.
        start: usize,
        /// Requested window length.
        len: usize,
        /// Actual row count of the table.
        row_count: usize,
    },
    /// The database is password-protected and no password was supplied.
    PasswordRequired {
        /// Filesystem path of the database.
        path: String,
    },
    /// The supplied password does not match the stored database password.
    WrongPassword {
        /// Filesystem path of the database.
        path: String,
    },
    /// A native SQL statement failed to parse or execute.
    QueryFailed {
        /// Concrete, locatable detail from the engine.
        detail: String,
    },
    /// A read failed on a damaged source (index page, row page) — a
    /// distinct class so callers never mistake corruption for "no data".
    ReadFailed {
        /// Concrete, locatable detail.
        detail: String,
    },
}

impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OpenFailed { detail } => write!(f, "database open failed: {detail}"),
            Self::TableNotFound(name) => write!(f, "table {name:?} not found"),
            Self::WriteFailed { detail } => write!(f, "write failed: {detail}"),
            Self::Unsupported { reason } => write!(f, "unsupported: {reason}"),
            Self::OutOfRange {
                table,
                start,
                len,
                row_count,
            } => write!(
                f,
                "row window {start}+{len} of {table:?} is out of range ({row_count} rows)"
            ),
            Self::PasswordRequired { path } => {
                write!(f, "{path}: the database is password-protected")
            }
            Self::WrongPassword { path } => {
                write!(f, "{path}: the database password is wrong")
            }
            Self::QueryFailed { detail } => write!(f, "query failed: {detail}"),
            Self::ReadFailed { detail } => write!(f, "read failed: {detail}"),
        }
    }
}

impl std::error::Error for PortError {}

/// Window selector for row reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowRange {
    /// Zero-based index of the first row to read.
    pub start: usize,
    /// Maximum number of rows to read.
    pub len: usize,
}

/// Metadata of a successfully opened database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenedDatabase {
    /// Database name (file stem).
    pub name: String,
    /// Binary format family.
    pub format: DatabaseFormat,
    /// A sibling Access lock file detected at open (step 53.1, item M59):
    /// the file NAME as data — Access may hold the database open, so the
    /// session opened read-only. Language stays UI-owned (ADR-4); clients
    /// localize the notice from this field. `None` = no lock file seen.
    pub lock_file: Option<String>,
}

/// The storage seam of the command core: the composition of the capability
/// sub-traits (phase 137, step 137.2; item M160). Implementors must be
/// deterministic and must not block indefinitely.
///
/// A driver implements the sub-traits it can serve; the default bodies of
/// the optional methods answer a precise `Unsupported`, exactly as the
/// former single trait did. The blanket implementation keeps every
/// `Box<dyn StoragePort>`, generic bound and driver registration unchanged.
pub trait StoragePort:
    DriverPort + CatalogPort + RowReadPort + RowWritePort + SchemaPort + MaintenancePort + NativeSqlPort
{
}

impl<T> StoragePort for T where
    T: DriverPort
        + CatalogPort
        + RowReadPort
        + RowWritePort
        + SchemaPort
        + MaintenancePort
        + NativeSqlPort
{
}

/// One schema change of an `alter_table` call (step 24.3, item M9).
///
/// `#[non_exhaustive]` (M32): new alter operations are additive for
/// out-of-crate drivers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SchemaChange {
    /// Appends one field (the new last column).
    AddField {
        /// Full definition of the new field.
        field: crate::schema::FieldDef,
    },
    /// Removes one field (name matched case-insensitively).
    DropField {
        /// Field name.
        field: String,
    },
    /// Renames one field; row data is untouched.
    RenameField {
        /// Current field name (case-insensitive).
        field: String,
        /// New name.
        new_name: String,
    },
    /// Replaces one field's properties (storage shape must not change).
    SetFieldProperties {
        /// Field name (case-insensitive).
        field: String,
        /// The new property set.
        properties: crate::schema::FieldProperties,
    },
    /// Replaces the table-level primary key with the given ordered column
    /// set (phase 150, step 150.2; item H71). The columns become required;
    /// an empty set removes the key.
    SetPrimaryKey {
        /// Key columns in key order (case-insensitive names).
        columns: Vec<String>,
    },
}

pub use write_op::{RowWriteOp, window_slice};

pub use crate::port_mock::MockPort;

#[cfg(test)]
mod tests;
