//! Driver identity, declared capabilities and the session lifecycle
//! (phase 137, step 137.2; item M160; split from `port.rs`).

use super::{DatabaseFormat, DriverCapabilities, DriverId, DriverInfo, OpenedDatabase, PortError};

/// Identity, declared capabilities and the open/close lifecycle of one
/// driver. Every other capability surface hangs off the same session.
pub trait DriverPort {
    /// Stable identity of this driver (phase 30, item M17; ADR-7).
    /// Required (M22): a driver names itself — there is no default
    /// identity, so a driver that forgets its declaration does not
    /// compile instead of hiding behind `"generic"`.
    fn driver_id(&self) -> DriverId;
    /// Declarative capabilities of the open data source (phase 30, item
    /// M17; ADR-7) — per opened session, because they depend on runtime
    /// state. Required (M22): there is no default — the former
    /// optimistic `DriverCapabilities::full()` fallback made a forgetful
    /// driver *lie* about what it can do; now the compiler asks for the
    /// declaration. Start from [`DriverCapabilities::none`] or
    /// [`DriverCapabilities::full`] and state the deviations.
    fn capabilities(&self) -> DriverCapabilities;
    /// The source family this driver opens, when fixed for the driver
    /// (M23). The default is `None` — a single-purpose driver names its
    /// family; a multi-family driver (the Jet/ACE adapter) may too, with
    /// its primary family. The detecting composite reads this for its
    /// inventory's fallback entries.
    fn source_format(&self) -> Option<DatabaseFormat> {
        None
    }
    /// The driver inventory of this composition (M23): every driver it
    /// can open with id, fixed family and offline capability summary.
    /// The default is empty — a single-purpose port names itself via
    /// [`DriverPort::driver_id`]; the detecting composite reports its
    /// full registry so agents can pre-flight an open.
    fn driver_inventory(&self) -> Vec<DriverInfo> {
        Vec::new()
    }
    /// Opens the database at `path`; `password` is `None` for unprotected
    /// files (step 16.2, M5). Backends without passwords ignore it.
    fn open(
        &mut self,
        path: &std::path::Path,
        password: Option<&str>,
    ) -> Result<OpenedDatabase, PortError>;
    /// Closes the open database (idempotent).
    fn close(&mut self);
}
