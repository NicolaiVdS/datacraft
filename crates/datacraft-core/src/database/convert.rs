//! Cross-format conversion dispatch (phase 109, step 109.1; roadmap
//! §19 stage 3) — split from `database.rs` to keep every file under the
//! size gate.
//!
//! The dispatcher owns the policy (scope, target sanity, sidecar
//! pre-flight); the port owns the move itself. The design sidecar is
//! core-owned (ADR-1), so the "sidecar follows the name" rule lives
//! here: after a successful conversion the source's document is written
//! under the converted name with its `database_name` rewritten, and a
//! failed follow rolls the converted file back — success means the file
//! set, failure means none of it.

use crate::core::failed;
use crate::event::Event;
use crate::failure::FailureCode;
use crate::port::DatabaseFormat;

impl crate::core::Core {
    /// Converts the open database into a new file of `format` (phase
    /// 109, step 109.1). The source stays untouched and open; the
    /// converted file stays closed until an `OpenDatabase` command.
    pub(crate) fn convert_database(
        &mut self,
        path: std::path::PathBuf,
        format: DatabaseFormat,
    ) -> Vec<Event> {
        let Some(db) = self.state.database.as_ref() else {
            return failed(
                FailureCode::NoDatabase,
                "no database is open — open a database first",
            );
        };
        // Conversion scope (roadmap §19 stage 3): the Jet4/ACE and
        // SQLite families. Jet3 and CSV sources answer a precise
        // Unsupported instead of converting by accident.
        if !matches!(
            db.format,
            DatabaseFormat::Jet4 | DatabaseFormat::Ace | DatabaseFormat::Sqlite
        ) {
            let source = db.format;
            return failed(
                FailureCode::Unsupported,
                format!(
                    "converting a {source} source is outside the conversion scope \
                     (Jet4/ACE and SQLite)"
                ),
            );
        }
        // Same-family copies run through the established save-as path.
        if format == db.format {
            return failed(
                FailureCode::InvalidInput,
                format!(
                    "the source is already {format} — save a copy \
                     (SaveDatabaseAs) instead of converting it onto itself"
                ),
            );
        }
        // The creatable targets are the two creatable families; ACE
        // keeps its existing cannot-create boundary.
        if !matches!(format, DatabaseFormat::Jet4 | DatabaseFormat::Sqlite) {
            return failed(
                FailureCode::Unsupported,
                format!(
                    "converting into a {format} target is not supported — \
                     create a Jet4 or SQLite database"
                ),
            );
        }
        // The same suffix/format agreement as plain creation (step 75.3,
        // item L43), answered before any storage work.
        if let Some(foreign) = format.creation_suffix_conflict(&path) {
            return failed(
                FailureCode::InvalidInput,
                format!(
                    "the path {} ends in .{foreign}, which does not match the chosen \
                     format {format} — rename the file or choose the matching format",
                    path.display()
                ),
            );
        }
        if path.exists() {
            return failed(
                FailureCode::InvalidInput,
                format!(
                    "the target file {} already exists — conversion writes a new \
                     file; choose another path",
                    path.display()
                ),
            );
        }
        // The follow rewrites the document's database name from the
        // target stem — a stemless path has no converted name.
        let Some(target_stem) = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
        else {
            return failed(
                FailureCode::InvalidInput,
                format!(
                    "the target path {} has no file name — conversion needs a \
                     file name to follow",
                    path.display()
                ),
            );
        };
        // Sidecar pre-flight (ADR-1): the designs follow the name, so a
        // source document that cannot follow refuses the conversion
        // upfront — silently dropping designs would be data loss.
        let source_sidecar = match super::sidecar::read_sidecar(&db.path, &db.name) {
            Ok(document) => document,
            Err(reason) => {
                return failed(
                    FailureCode::DesignDocument,
                    format!(
                        "the source sidecar cannot follow the conversion: {reason} — \
                         fix or remove it first"
                    ),
                );
            }
        };
        if let Err(error) = self.port.convert_to(&path, format) {
            return failed(FailureCode::Port, error.to_string());
        }
        // The follow: the document keeps its designs and takes the
        // converted name. A failed write rolls the converted file back,
        // so a `Failed` answer never leaves half a file set behind.
        if let Some(mut document) = source_sidecar {
            document.database_name = target_stem;
            if let Err(error) = document.save(&path.with_extension("datacraft")) {
                let _ = std::fs::remove_file(&path);
                return failed(
                    FailureCode::Io,
                    format!(
                        "the sidecar follow failed and the converted file was removed: {error}"
                    ),
                );
            }
        }
        vec![Event::DatabaseConverted { path, format }]
    }
}
