//! Salvage for Jet/ACE (phase 112, step 112.2; roadmap §10).
//!
//! Reads the damaged file directly (never through the session), scans it
//! page-locally, and — when a target is given — writes the recovered rows
//! into a fresh file of the same family through the ordinary writer, verifies
//! that file against the recovered rows, and only then creates the target.
//! The source is never opened for writing.

use std::path::Path;

use datacraft_core::port::PortError;
use datacraft_core::salvage::SalvageReport;

use crate::jet::reader::Jet4TableReader;
use crate::jet::salvage::{RecoveredTable, scan};
use crate::jet::writer::Jet4Writer;
use crate::port_errors::{map_open, map_open_with_path, map_write};
use crate::types::FormatVersion;

use super::Jet4Port;

/// Salvages `path` read-only; `target` (when given) must not exist.
pub(crate) fn salvage(
    _port: &mut Jet4Port,
    path: &Path,
    target: Option<&Path>,
) -> Result<SalvageReport, PortError> {
    let bytes = std::fs::read(path).map_err(|error| PortError::OpenFailed {
        detail: format!("{}: {error}", path.display()),
    })?;
    let reader = Jet4TableReader::new(bytes).map_err(|error| map_open_with_path(error, path))?;
    let outcome = scan(&reader, path, target);
    if let Some(target) = target {
        write_output(&reader, &outcome.tables, &outcome.report, target)?;
    }
    Ok(outcome.report)
}

/// Builds the fresh file, proves it carries the recovered rows, then creates
/// the target (which must not exist).
fn write_output(
    source: &Jet4TableReader,
    tables: &[RecoveredTable],
    report: &SalvageReport,
    target: &Path,
) -> Result<(), PortError> {
    let template = match source.header.format {
        FormatVersion::Jet4 => crate::jet::create::fresh_bytes(),
        FormatVersion::Ace => crate::jet::create::ace_template_bytes(),
        FormatVersion::Jet3 => {
            return Err(PortError::Unsupported {
                reason: "salvaging a Jet3 source writes no file — the writer is Jet4/ACE; \
                         the report is still complete"
                    .to_owned(),
            });
        }
    };
    let Some(info) = source.header_info() else {
        return Err(PortError::Unsupported {
            reason: "the source's protection state could not be read — salvage refuses to \
                     write rather than guessing"
                .to_owned(),
        });
    };
    let mut writer = Jet4Writer::new(template).map_err(map_open)?;
    writer.set_catalog_date(info.creation_date);
    let mut written: Vec<(u32, &RecoveredTable)> = Vec::with_capacity(tables.len());
    for (table, table_report) in tables.iter().zip(&report.tables) {
        let page = writer
            .create_table(&table_report.name, &table.columns)
            .map_err(map_write)?;
        for row in &table.rows {
            writer.insert_row(page, row).map_err(map_write)?;
        }
        written.push((page, table));
    }

    // Prove the fresh file carries exactly the recovered rows before the
    // target exists: a failed verification creates no file at all.
    let bytes = writer.into_file();
    let fresh = Jet4TableReader::new(bytes.clone()).map_err(map_open)?;
    for (page, table) in &written {
        let data = fresh.read_table(*page).map_err(map_open)?;
        if data.rows != table.rows {
            return Err(mismatch(format!(
                "the fresh file's rows on page {page} differ from the recovered values"
            )));
        }
    }
    datacraft_core::atomic_write::write_new(target, &bytes).map_err(|error| {
        PortError::WriteFailed {
            detail: format!("{}: {error}", target.display()),
        }
    })
}

fn mismatch(detail: String) -> PortError {
    PortError::WriteFailed {
        detail: format!("salvage verification failed: {detail}"),
    }
}
