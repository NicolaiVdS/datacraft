//! Salvage dispatch (phase 112, step 112.2; roadmap §10).
//!
//! Salvage is a path-based command: it needs no open session (a damaged file
//! usually cannot be opened normally) and never touches the source. The
//! backend owns the scan; the core only carries the report and the failure.

use crate::core::failed;
use crate::event::Event;
use crate::failure::FailureCode;

impl crate::core::Core {
    /// Dispatches one salvage run. The source path is read-only; `target`
    /// (when given) is a new verified file.
    pub(crate) fn salvage_database(
        &mut self,
        request: crate::command::SalvageRequest,
    ) -> Vec<Event> {
        match self.port.salvage(&request.path, request.target.as_deref()) {
            Ok(report) => vec![Event::DatabaseSalvaged(report)],
            Err(error) => failed(FailureCode::Port, error.to_string()),
        }
    }
}
