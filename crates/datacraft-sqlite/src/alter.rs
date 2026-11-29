//! Native field alterations (phase 108, step 108.1; roadmap §19 stage
//! 2): the dialect's own `ALTER TABLE` answers the two changes it can —
//! `ADD COLUMN` and `RENAME COLUMN`, no table rebuild — and everything
//! else refuses precisely. The cached table definitions update in step,
//! so subsequent reads map the new column shape immediately.

use datacraft_core::port::{PortError, SchemaChange};
use datacraft_core::schema::{FieldDef, FieldKind, TableDef};

use crate::SqlitePort;
use crate::mapping::{no_database, quote_ident, read_only, sql_type};

/// Applies one schema change natively (the trait entry).
pub(super) fn alter_table(
    port: &mut SqlitePort,
    table: &str,
    change: SchemaChange,
) -> Result<(), PortError> {
    if port.conn.is_none() {
        return Err(no_database());
    }
    if !port.writable {
        return Err(read_only());
    }
    port.reject_view(table)?;
    let definition = definition_of(port, table)?;
    match change {
        SchemaChange::AddField { field } => {
            add_column(port, &definition, field)?;
            Ok(())
        }
        SchemaChange::RenameField { field, new_name } => {
            rename_column(port, &definition, &field, &new_name)
        }
        SchemaChange::DropField { field } => Err(PortError::Unsupported {
            reason: format!(
                "dropping the column {field:?} of {definition:?} is not supported on SQLite — \
                 the dialect's DROP COLUMN would leave the declared indexes and foreign keys \
                 unreviewed; drop and recreate the table instead"
            ),
        }),
        SchemaChange::SetFieldProperties { .. } => Err(PortError::Unsupported {
            reason: format!(
                "rewriting field properties of {definition:?} is not supported on SQLite — \
                 the storage shape is the declared type; drop and recreate the table instead"
            ),
        }),
        // non_exhaustive: a future vocabulary variant refuses here until
        // the dialect gains a native answer.
        _ => Err(PortError::Unsupported {
            reason: format!("the schema change is not supported on {definition:?} by this backend"),
        }),
    }
}

fn definition_of(port: &SqlitePort, table: &str) -> Result<TableDef, PortError> {
    port.tables
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(table))
        .cloned()
        .ok_or_else(|| PortError::TableNotFound(table.to_owned()))
}

/// Runs one DDL statement over the connection — the connection borrow is
/// scoped so the cached definitions can mutate right after.
fn execute_ddl(port: &SqlitePort, sql: String, table: &str, verb: &str) -> Result<(), PortError> {
    let conn = port.conn.as_ref().ok_or_else(no_database)?;
    conn.execute(&sql, []).map_err(|e| PortError::WriteFailed {
        detail: format!("{verb} on {table:?} failed: {e}"),
    })?;
    Ok(())
}

fn add_column(
    port: &mut SqlitePort,
    definition: &TableDef,
    field: FieldDef,
) -> Result<(), PortError> {
    if definition
        .fields
        .iter()
        .any(|existing| existing.name.eq_ignore_ascii_case(&field.name))
    {
        return Err(PortError::WriteFailed {
            detail: format!(
                "table {:?} already has a field named {:?}",
                definition.name, field.name
            ),
        });
    }
    field.validate().map_err(|e| PortError::WriteFailed {
        detail: format!("invalid field {:?}: {e}", field.name),
    })?;
    // The dialect appends the column to existing rows: a required field
    // cannot satisfy them (DataCraft keeps defaults as insert-time
    // expressions, not DDL literals), and a primary key column cannot be
    // added to an existing table at all.
    if field.properties.required {
        return Err(PortError::Unsupported {
            reason: format!(
                "the required field {:?} cannot be added to {:?} on SQLite — ADD COLUMN gives \
                 existing rows no value; add the field without the required rule",
                field.name, definition.name
            ),
        });
    }
    if matches!(field.kind, FieldKind::AutoNumber(_)) {
        return Err(PortError::Unsupported {
            reason: format!(
                "the AutoNumber field {:?} cannot be added to {:?} on SQLite — an AUTOINCREMENT \
                 column needs the table's own creation; recreate the table",
                field.name, definition.name
            ),
        });
    }
    let column_type = sql_type(&field.kind)?;
    execute_ddl(
        port,
        format!(
            "ALTER TABLE {} ADD COLUMN {} {}",
            quote_ident(&definition.name),
            quote_ident(&field.name),
            column_type
        ),
        &definition.name,
        "ALTER TABLE ADD COLUMN",
    )?;
    // The cached definition grows the appended column in step.
    if let Some(cached) = port
        .tables
        .iter_mut()
        .find(|t| t.name.eq_ignore_ascii_case(&definition.name))
    {
        cached.fields.push(field);
    }
    Ok(())
}

fn rename_column(
    port: &mut SqlitePort,
    definition: &TableDef,
    field: &str,
    new_name: &str,
) -> Result<(), PortError> {
    let Some(index) = definition
        .fields
        .iter()
        .position(|existing| existing.name.eq_ignore_ascii_case(field))
    else {
        return Err(PortError::WriteFailed {
            detail: format!("field {field:?} not found in {:?}", definition.name),
        });
    };
    if definition
        .fields
        .iter()
        .enumerate()
        .any(|(i, existing)| i != index && existing.name.eq_ignore_ascii_case(new_name))
    {
        return Err(PortError::WriteFailed {
            detail: format!(
                "table {:?} already has a field named {new_name:?}",
                definition.name
            ),
        });
    }
    execute_ddl(
        port,
        format!(
            "ALTER TABLE {} RENAME COLUMN {} TO {}",
            quote_ident(&definition.name),
            quote_ident(&definition.fields[index].name),
            quote_ident(new_name),
        ),
        &definition.name,
        "ALTER TABLE RENAME COLUMN",
    )?;
    // The dialect rewrites the column's references (foreign keys, index
    // definitions follow the rename); the cached definition renames in
    // step.
    if let Some(cached) = port
        .tables
        .iter_mut()
        .find(|t| t.name.eq_ignore_ascii_case(&definition.name))
    {
        cached.fields[index].name = new_name.to_owned();
    }
    Ok(())
}
