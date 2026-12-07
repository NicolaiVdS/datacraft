//! Report record-source assignment (phase 150, step 150.3; item M177),
//! kept out of `reports.rs` for the file-size gate.

use crate::core::failed;
use crate::event::Event;
use crate::failure::FailureCode;

use super::reports::bound_field;

impl crate::core::Core {
    /// Assigns the record source (table or query; whitelist +
    /// re-validation of bindings).
    pub(crate) fn set_report_source(&mut self, report: &str, table: &str) -> Vec<Event> {
        let Some(db) = self.state.database.as_mut() else {
            return failed(
                FailureCode::NoDatabase,
                "no database is open — open a database first",
            );
        };
        let Some(source) = crate::record_source::definition_from_parts(
            &db.tables,
            &db.queries,
            &db.native_queries,
            table,
        ) else {
            return failed(
                FailureCode::NotFound,
                format!("record source {table:?} not found"),
            );
        };
        let canonical = source.name.clone();
        let Some(def) = db
            .reports
            .iter_mut()
            .find(|r| r.name.to_lowercase() == report.to_lowercase())
        else {
            return failed(
                FailureCode::NotFound,
                format!("report {report:?} not found"),
            );
        };
        for control in &def.controls {
            if let Some(bound) = bound_field(control)
                && !bound.starts_with('=')
                && !source
                    .fields
                    .iter()
                    .any(|f| f.name.to_lowercase() == bound.to_lowercase())
            {
                return failed(
                    FailureCode::NotFound,
                    format!(
                        "field {bound:?} not found in {:?} — rebind the control first",
                        canonical
                    ),
                );
            }
        }
        def.source = canonical.clone();
        vec![Event::ReportSourceSet {
            report: def.name.clone(),
            table: canonical,
        }]
    }
}
