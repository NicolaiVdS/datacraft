//! Cross-format conversion engine (phase 109, step 109.1; roadmap §19
//! stage 3).
//!
//! The composite is the only component that sees both driver families:
//! the open source session is read through the port trait, and the
//! fresh target file is written through a second, independent driver
//! instance — the same shape the compact path uses for its fresh file.
//! The source is never touched; a failed conversion removes the partial
//! target, so success means the converted file and failure means
//! nothing at the target path.
//!
//! Boundaries stated plainly: the conversion scope is Jet4/ACE and
//! SQLite (the dispatcher refuses the rest); declared single-column
//! field indexes ride the schema, while composite or engine-automatic
//! indexes stay inventory-only (a documented first cut, like the M78
//! and M89 precedents); verification proves structure and cardinality —
//! value fidelity is pinned by the conversion suites and the drivers'
//! port contracts.

use datacraft_core::port::{
    DatabaseFormat, PortError, Relationship, RowRange, SourceIndex, StoragePort,
};
use datacraft_core::schema::{FieldValue, IndexMode, TableDef};

use datacraft_jet::port_adapter::Jet4Port;
use datacraft_sqlite::SqlitePort;

/// One table's collected content in source order.
struct Collected {
    definition: TableDef,
    rows: Vec<Vec<FieldValue>>,
}

/// Converts the open database behind `session` into a new file of
/// `format` at `path`. The target must not exist; the caller (the
/// dispatch) refuses an existing path and broken sidecars before this
/// runs. Everything moves: tables, rows (with their preserved
/// AutoNumber identities), relationships and declared field indexes.
pub fn convert(
    session: &mut dyn StoragePort,
    path: &std::path::Path,
    format: DatabaseFormat,
) -> Result<(), PortError> {
    // Defensive second guard — the dispatcher refuses an existing path
    // first; this one keeps the engine safe for direct callers.
    if path.exists() {
        return Err(PortError::WriteFailed {
            detail: format!("{}: the target file already exists", path.display()),
        });
    }
    // Everything the fresh file must carry, read once through the
    // session (the compact pattern).
    let mut collected: Vec<Collected> = Vec::new();
    for definition in session.tables() {
        let rows = session.read_rows(
            &definition.name,
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )?;
        collected.push(Collected { definition, rows });
    }
    let mut relationships: Vec<Relationship> = session
        .relationships()?
        .into_iter()
        .filter(|relationship| {
            !relationship.table.starts_with("MSys")
                && !relationship.related_table.starts_with("MSys")
        })
        .collect();
    relationships.sort_by(|a, b| {
        (&a.table, &a.column, &a.related_table, &a.related_column).cmp(&(
            &b.table,
            &b.column,
            &b.related_table,
            &b.related_column,
        ))
    });
    if let Ok(indexes) = session.indexes() {
        merge_declared_indexes(&mut collected, &indexes);
    }

    // Write the fresh target through its own driver instance, then
    // prove it as a fresh reader. Any failure removes the partial file
    // (the handle closes first — Windows refuses to delete open files).
    let mut target = build_target(format)?;
    let outcome = write_target(target.as_mut(), path, format, &collected, &relationships)
        .and_then(|()| verify(path, format, &collected, &relationships));
    target.close();
    if outcome.is_err() {
        let _ = std::fs::remove_file(path);
    }
    outcome
}

/// Builds the target driver for `format` (the two creatable families;
/// everything else answers the composite's precise `Unsupported`).
fn build_target(format: DatabaseFormat) -> Result<Box<dyn StoragePort>, PortError> {
    match format {
        DatabaseFormat::Jet4 => Ok(Box::new(Jet4Port::new())),
        DatabaseFormat::Sqlite => Ok(Box::new(SqlitePort::new())),
        other => Err(PortError::Unsupported {
            reason: format!(
                "converting into a {other} target is not supported — create a Jet4 or \
                 SQLite database"
            ),
        }),
    }
}

/// Creates, opens and fills the target file. Rows go through
/// `restore_row`: the images already carry the engine-assigned
/// AutoNumber identities (U14 vocabulary). Relationships come last —
/// SQLite rebuilds the child table around the constraint, so the rows
/// must be in first.
fn write_target(
    target: &mut dyn StoragePort,
    path: &std::path::Path,
    format: DatabaseFormat,
    collected: &[Collected],
    relationships: &[Relationship],
) -> Result<(), PortError> {
    target.create_database(path, format)?;
    target.open(path, None)?;
    for table in collected {
        target.create_table(&table.definition)?;
        for row in &table.rows {
            target.restore_row(&table.definition.name, row)?;
        }
    }
    for relationship in relationships {
        target.create_relationship(relationship)?;
    }
    Ok(())
}

/// Proves the fresh file carries exactly the collected schema,
/// cardinality and relationships before the caller reports success.
fn verify(
    path: &std::path::Path,
    format: DatabaseFormat,
    collected: &[Collected],
    relationships: &[Relationship],
) -> Result<(), PortError> {
    let mut fresh = build_target(format)?;
    let result = verify_port(fresh.as_mut(), path, collected, relationships);
    fresh.close();
    result
}

fn verify_port(
    fresh: &mut dyn StoragePort,
    path: &std::path::Path,
    collected: &[Collected],
    relationships: &[Relationship],
) -> Result<(), PortError> {
    fresh.open(path, None)?;
    let tables = fresh.tables();
    if tables.len() != collected.len() {
        return Err(mismatch(format!(
            "the fresh file carries {} tables, the source {}",
            tables.len(),
            collected.len()
        )));
    }
    for expected in collected {
        let Some(actual) = tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(&expected.definition.name))
        else {
            return Err(mismatch(format!(
                "table {:?} is missing from the fresh file",
                expected.definition.name
            )));
        };
        if actual.fields.len() != expected.definition.fields.len() {
            return Err(mismatch(format!(
                "table {:?} carries {} fields, the source {}",
                actual.name,
                actual.fields.len(),
                expected.definition.fields.len()
            )));
        }
        let actual_key: Vec<String> = actual
            .primary_key
            .iter()
            .map(|column| column.to_lowercase())
            .collect();
        let expected_key: Vec<String> = expected
            .definition
            .primary_key
            .iter()
            .map(|column| column.to_lowercase())
            .collect();
        // SQLite materializes an AutoNumber as `INTEGER PRIMARY KEY`, so a
        // source without an explicit key gains that one key on the target
        // (the storage requirement of the dialect); everything else must
        // match exactly.
        let implicit_autonumber = expected_key.is_empty()
            && actual.primary_key.len() == 1
            && expected.definition.fields.iter().any(|field| {
                matches!(field.kind, datacraft_core::schema::FieldKind::AutoNumber(_))
                    && field.name.eq_ignore_ascii_case(&actual.primary_key[0])
            });
        if actual_key != expected_key && !implicit_autonumber {
            return Err(mismatch(format!(
                "table {:?} carries the primary key {actual_key:?}, the source {expected_key:?}",
                actual.name
            )));
        }
        let rows = fresh.read_rows(
            &expected.definition.name,
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )?;
        if rows.len() != expected.rows.len() {
            return Err(mismatch(format!(
                "table {:?} carries {} rows, the source {}",
                actual.name,
                rows.len(),
                expected.rows.len()
            )));
        }
    }
    let written: Vec<Relationship> = fresh
        .relationships()?
        .into_iter()
        .filter(|relationship| {
            !relationship.table.starts_with("MSys")
                && !relationship.related_table.starts_with("MSys")
        })
        .collect();
    if written.len() != relationships.len() {
        return Err(mismatch(format!(
            "the fresh file carries {} relationships, the source {}",
            written.len(),
            relationships.len()
        )));
    }
    for expected in relationships {
        if !written
            .iter()
            .any(|candidate| candidate.same_constraint(expected))
        {
            return Err(mismatch(format!(
                "the relationship {:?}.{} -> {:?}.{} is missing from the fresh file",
                expected.table, expected.column, expected.related_table, expected.related_column
            )));
        }
    }
    Ok(())
}

/// Declared single-column indexes from the inventory become field index
/// modes (M15 vocabulary) on the target definitions. Engine-automatic
/// indexes (`sqlite_autoindex` — PRIMARY KEY and UNIQUE constraints)
/// and composite indexes are skipped: they mirror schema constraints,
/// not field-level declarations, and the first cut keeps inventory-only
/// instead of guessing.
fn merge_declared_indexes(collected: &mut [Collected], indexes: &[SourceIndex]) {
    for index in indexes {
        if index.automatic || index.columns.len() != 1 {
            continue;
        }
        let Some(table) = collected
            .iter_mut()
            .find(|table| table.definition.name.eq_ignore_ascii_case(&index.table))
        else {
            continue;
        };
        let Some(field) = table
            .definition
            .fields
            .iter_mut()
            .find(|field| field.name.eq_ignore_ascii_case(&index.columns[0]))
        else {
            continue;
        };
        if field.properties.indexed != IndexMode::None {
            continue;
        }
        field.properties.indexed = if index.unique {
            IndexMode::NoDuplicates
        } else {
            IndexMode::DuplicatesOk
        };
    }
}

fn mismatch(detail: String) -> PortError {
    PortError::WriteFailed {
        detail: format!("conversion verification failed: {detail}"),
    }
}

#[cfg(test)]
mod tests;
