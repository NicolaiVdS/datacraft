//! Path-based salvage delegation (phase 112, step 112.2; roadmap §10).
//!
//! Split from `detecting.rs` for the file-size gate. The built-in probe
//! builds the driver for the damaged file without opening a session;
//! registered fallbacks are asked when no built-in claims the path.

use std::path::Path;

use datacraft_core::port::PortError;
use datacraft_core::salvage::SalvageReport;

use super::{DetectingPort, probe};

/// Runs one salvage through the driver that claims `path`.
pub(super) fn salvage(
    port: &mut DetectingPort,
    path: &Path,
    target: Option<&Path>,
) -> Result<SalvageReport, PortError> {
    match probe(path) {
        Ok(mut driver) => driver.salvage(path, target),
        Err(error) => {
            let mut verdicts = Vec::new();
            for factory in &port.fallbacks {
                let mut fallback = factory();
                match fallback.salvage(path, target) {
                    Ok(report) => return Ok(report),
                    Err(fallback_error) => verdicts.push(format!(
                        "the {} driver declined it: {fallback_error}",
                        fallback.driver_id()
                    )),
                }
            }
            if verdicts.is_empty() {
                return Err(error);
            }
            Err(PortError::OpenFailed {
                detail: format!("{error} — {}", verdicts.join("; ")),
            })
        }
    }
}
