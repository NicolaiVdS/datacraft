//! Reporting group (phase 137, step 137.3; item L78): the report design
//! document, its aggregates, bands and print preview, plus the design
//! dispatch. The crate root re-exports the modules under their historical
//! names, so `crate::report_bands`, the sidecar and the clients keep their
//! paths.

pub mod aggregates;
pub mod bands;
pub mod preview;
pub mod report;
pub(crate) mod reports;
mod source;
