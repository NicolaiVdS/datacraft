//! Schema creation and alteration, including native views and
//! relationships (phase 137, step 137.2; item M160; split from `port.rs`).

use super::{PortError, Relationship, SchemaChange};
use crate::schema::TableDef;

/// DDL surfaces: tables, native views and the declared relationships.
pub trait SchemaPort {
    /// Creates a table; errors on duplicate names.
    fn create_table(&mut self, definition: &TableDef) -> Result<(), PortError>;
    /// Drops a table; returns its canonical name.
    fn drop_table(&mut self, name: &str) -> Result<String, PortError>;
    /// Alters one table's schema (step 24.3, item M9). Backends that cannot
    /// rewrite their catalog answer a precise `Unsupported`.
    fn alter_table(&mut self, table: &str, change: SchemaChange) -> Result<(), PortError> {
        let _ = (table, change);
        Err(PortError::Unsupported {
            reason: "schema alteration is not supported by this backend".to_owned(),
        })
    }
    /// Renames one table in place (phase 72, item M81); rows, indexes and
    /// relationships follow the name. Gated on `alter_table` by the
    /// dispatcher; backends that cannot rewrite their catalog answer a
    /// precise `Unsupported` (the default).
    fn rename_table(&mut self, table: &str, new_name: &str) -> Result<String, PortError> {
        let _ = (table, new_name);
        Err(PortError::Unsupported {
            reason: "table renames are not supported by this backend".to_owned(),
        })
    }
    /// Whether the backend can apply sidecar views natively (step 71.3,
    /// item M93): SQLite compiles them to `CREATE VIEW`, while Jet/ACE/CSV
    /// rely on the shadow SQL engine and answer `false`.
    fn supports_native_views(&self) -> bool {
        false
    }
    /// Creates one native view in the open database (step 71.3, M93).
    /// Backends without a view engine answer a precise `Unsupported`.
    fn create_native_view(&mut self, name: &str, sql: &str) -> Result<(), PortError> {
        let _ = (name, sql);
        Err(PortError::Unsupported {
            reason: "native views are not supported by this backend".to_owned(),
        })
    }
    /// Drops one native view (step 71.3, M93).
    fn drop_native_view(&mut self, name: &str) -> Result<(), PortError> {
        let _ = name;
        Err(PortError::Unsupported {
            reason: "native views are not supported by this backend".to_owned(),
        })
    }
    /// Creates one referential relationship (step 32.3, item M16).
    /// Backends without a relationship write path answer a precise
    /// `Unsupported` (the default).
    fn create_relationship(&mut self, relationship: &Relationship) -> Result<(), PortError> {
        let _ = relationship;
        Err(PortError::Unsupported {
            reason: "creating relationships is not supported by this backend".to_owned(),
        })
    }
    /// Deletes one referential relationship (step 32.3, item M16).
    fn delete_relationship(&mut self, relationship: &Relationship) -> Result<(), PortError> {
        let _ = relationship;
        Err(PortError::Unsupported {
            reason: "deleting relationships is not supported by this backend".to_owned(),
        })
    }
}
