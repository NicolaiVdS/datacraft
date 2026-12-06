//! Native read-only SQL execution (phase 137, step 137.2; item M160;
//! split from `port.rs`).

use super::PortError;

/// A backend that can execute the user's SQL natively.
pub trait NativeSqlPort {
    /// Executes one read-only SQL statement natively against the open
    /// source (phase 98, step 98.1; item M129). The statement is the
    /// user's; writes stay on the command bus and answer precisely.
    /// Backends without a native engine answer `Unsupported` (the
    /// default) and keep `RunSql` on the shadow engine.
    fn run_native_sql(&self, sql: &str) -> Result<crate::sql_types::SqlResult, PortError> {
        let _ = sql;
        Err(PortError::Unsupported {
            reason: "native SQL execution is not supported by this backend".to_owned(),
        })
    }
}
