//! Native field alterations (phase 108, steps 108.1/108.2; roadmap §19
//! stage 2): the dialect's own `ALTER TABLE` answers the two changes it
//! can — `ADD COLUMN` and `RENAME COLUMN`, no table rebuild — an
//! index-only property rewrite creates or drops the native index with
//! the duplicate guard, and everything else refuses precisely. The
//! cached table definitions update in step, so subsequent reads map the
//! new column shape immediately.

use datacraft_core::port::{PortError, SchemaChange};
use datacraft_core::schema::{FieldDef, FieldKind, IndexMode, TableDef};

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
        SchemaChange::SetFieldProperties { field, properties } => {
            set_field_properties(port, &definition, &field, properties)
        }
        SchemaChange::SetPrimaryKey { columns } => set_primary_key(port, &definition, columns),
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

/// Replaces the table-level primary key (H71). SQLite cannot add or drop a
/// key in place, so the table is rebuilt inside one transaction with the
/// new `PRIMARY KEY` clause; the foreign keys and declared indexes are
/// recreated by the same rebuild the relationship path uses. Existing rows
/// that are Null or duplicated in the key make the rebuild fail, and the
/// cached definition is only updated after a successful commit.
fn set_primary_key(
    port: &mut SqlitePort,
    definition: &TableDef,
    columns: Vec<String>,
) -> Result<(), PortError> {
    let mut next = definition.clone();
    next.primary_key = columns.clone();
    for field in &mut next.fields {
        if columns
            .iter()
            .any(|column| column.eq_ignore_ascii_case(&field.name))
        {
            field.properties.required = true;
        }
    }
    next.validate().map_err(|error| PortError::WriteFailed {
        detail: format!("invalid primary key on {:?}: {error}", definition.name),
    })?;
    let conn = port.conn.as_ref().ok_or_else(no_database)?;
    let fks = crate::relationships::foreign_keys(conn, definition)?;
    crate::relationships::rebuild(port, &next, &fks)?;
    if let Some(cached) = port
        .tables
        .iter_mut()
        .find(|t| t.name.eq_ignore_ascii_case(&definition.name))
    {
        cached.primary_key = next.primary_key.clone();
        for field in &mut cached.fields {
            if next
                .primary_key
                .iter()
                .any(|column| column.eq_ignore_ascii_case(&field.name))
            {
                field.properties.required = true;
            }
        }
    }
    Ok(())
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
        // The dialect rewrites the key DDL with the rename; the cached
        // primary key follows in step (H71).
        for column in &mut cached.primary_key {
            if column.eq_ignore_ascii_case(field) {
                *column = new_name.to_owned();
            }
        }
    }
    Ok(())
}

/// An index-only property rewrite creates or drops the native index
/// (phase 108, step 108.2; roadmap §19 stage 2 "index management").
/// The current physical index state — never the cached property —
/// decides what a change means, so externally created indexes behave
/// the same as DataCraft-created ones. Any rewrite beyond `indexed`
/// keeps the 108.1 refusal.
fn set_field_properties(
    port: &mut SqlitePort,
    definition: &TableDef,
    field: &str,
    properties: datacraft_core::schema::FieldProperties,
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
    // Beyond the index mode, nothing on SQLite is rewritable: the
    // storage shape is the declared type and the remaining properties
    // are DataCraft-side expressions.
    let mut old = definition.fields[index].properties.clone();
    let mut new = properties.clone();
    old.indexed = IndexMode::None;
    new.indexed = IndexMode::None;
    if old != new {
        return Err(PortError::Unsupported {
            reason: format!(
                "rewriting the properties of {:?}.{field:?} beyond its index is not supported \
                 on SQLite — the storage shape is the declared type; drop and recreate the table \
                 instead",
                definition.name
            ),
        });
    }
    let current = current_index_mode(port, &definition.name, &definition.fields[index].name)?;
    if properties.indexed == current {
        return Ok(());
    }
    match properties.indexed {
        IndexMode::None => {
            drop_column_indexes(port, &definition.name, &definition.fields[index].name)?
        }
        IndexMode::DuplicatesOk | IndexMode::NoDuplicates => {
            if properties.indexed == IndexMode::NoDuplicates {
                duplicate_guard(port, &definition.name, &definition.fields[index].name)?;
            }
            create_column_index(
                port,
                &definition.name,
                &definition.fields[index].name,
                properties.indexed == IndexMode::NoDuplicates,
            )?;
        }
    }
    // The cached definition carries the new index mode in step.
    if let Some(cached) = port
        .tables
        .iter_mut()
        .find(|t| t.name.eq_ignore_ascii_case(&definition.name))
    {
        cached.fields[index].properties.indexed = properties.indexed;
    }
    Ok(())
}

/// The strongest index mode physically present on the column (a `CREATE
/// INDEX` origin — constraint indexes belong to the table's own DDL).
/// `None` when no named index covers exactly this column.
fn current_index_mode(
    port: &SqlitePort,
    table: &str,
    column: &str,
) -> Result<IndexMode, PortError> {
    let conn = port.conn.as_ref().ok_or_else(no_database)?;
    let mut statement = conn
        .prepare(&format!("PRAGMA index_list({})", quote_ident(table)))
        .map_err(|e| PortError::WriteFailed {
            detail: format!("reading the indexes of {table:?} failed: {e}"),
        })?;
    let mut rows = statement.query([]).map_err(|e| PortError::WriteFailed {
        detail: format!("reading the indexes of {table:?} failed: {e}"),
    })?;
    let mut mode = IndexMode::None;
    while let Some(row) = rows.next().map_err(|e| PortError::WriteFailed {
        detail: format!("reading the indexes of {table:?} failed: {e}"),
    })? {
        let name: String = row.get(1).map_err(|e| PortError::WriteFailed {
            detail: format!("reading the indexes of {table:?} failed: {e}"),
        })?;
        let unique: i64 = row.get(2).map_err(|e| PortError::WriteFailed {
            detail: format!("reading the indexes of {table:?} failed: {e}"),
        })?;
        let origin: String = row.get(3).unwrap_or_else(|_| "c".to_owned());
        if origin != "c" {
            continue;
        }
        if index_columns(conn, &name)?.eq_ignore_ascii_case(column) {
            if unique != 0 {
                return Ok(IndexMode::NoDuplicates);
            }
            mode = IndexMode::DuplicatesOk;
        }
    }
    Ok(mode)
}

/// The single column of a named index, or an empty string for a
/// multi-column index (which the per-column management ignores).
fn index_columns(conn: &rusqlite::Connection, index: &str) -> Result<String, PortError> {
    let mut statement = conn
        .prepare(&format!("PRAGMA index_info({})", quote_ident(index)))
        .map_err(|e| PortError::WriteFailed {
            detail: format!("reading the columns of index {index:?} failed: {e}"),
        })?;
    let mut rows = statement.query([]).map_err(|e| PortError::WriteFailed {
        detail: format!("reading the columns of index {index:?} failed: {e}"),
    })?;
    let mut columns = Vec::new();
    while let Some(row) = rows.next().map_err(|e| PortError::WriteFailed {
        detail: format!("reading the columns of index {index:?} failed: {e}"),
    })? {
        let name: Option<String> = row.get(2).map_err(|e| PortError::WriteFailed {
            detail: format!("reading the columns of index {index:?} failed: {e}"),
        })?;
        columns.push(name.unwrap_or_default());
    }
    if columns.len() == 1 {
        Ok(columns.remove(0))
    } else {
        Ok(String::new())
    }
}

/// Drops every named index covering exactly the column (constraint
/// indexes have `sqlite_autoindex_*` names and belong to the table's
/// own DDL — they stay).
fn drop_column_indexes(port: &SqlitePort, table: &str, column: &str) -> Result<(), PortError> {
    let conn = port.conn.as_ref().ok_or_else(no_database)?;
    let mut statement = conn
        .prepare(&format!("PRAGMA index_list({})", quote_ident(table)))
        .map_err(|e| PortError::WriteFailed {
            detail: format!("reading the indexes of {table:?} failed: {e}"),
        })?;
    let mut rows = statement.query([]).map_err(|e| PortError::WriteFailed {
        detail: format!("reading the indexes of {table:?} failed: {e}"),
    })?;
    let mut names: Vec<String> = Vec::new();
    while let Some(row) = rows.next().map_err(|e| PortError::WriteFailed {
        detail: format!("reading the indexes of {table:?} failed: {e}"),
    })? {
        let name: String = row.get(1).map_err(|e| PortError::WriteFailed {
            detail: format!("reading the indexes of {table:?} failed: {e}"),
        })?;
        let origin: String = row.get(3).unwrap_or_else(|_| "c".to_owned());
        if origin != "c" {
            continue;
        }
        if index_columns(conn, &name)?.eq_ignore_ascii_case(column) {
            names.push(name);
        }
    }
    drop(rows);
    drop(statement);
    for name in names {
        conn.execute(&format!("DROP INDEX {}", quote_ident(&name)), [])
            .map_err(|e| PortError::WriteFailed {
                detail: format!("DROP INDEX {name:?} on {table:?} failed: {e}"),
            })?;
    }
    Ok(())
}

/// Refuses a unique index over a column whose existing values carry a
/// duplicate, naming the column and the number of rows involved.
fn duplicate_guard(port: &SqlitePort, table: &str, column: &str) -> Result<(), PortError> {
    let conn = port.conn.as_ref().ok_or_else(no_database)?;
    let sql = format!(
        "SELECT COUNT(*) FROM {} WHERE {} IN (SELECT {} FROM {} WHERE {} IS NOT NULL \
         GROUP BY {} HAVING COUNT(*) > 1)",
        quote_ident(table),
        quote_ident(column),
        quote_ident(column),
        quote_ident(table),
        quote_ident(column),
        quote_ident(column)
    );
    let duplicates: i64 =
        conn.query_row(&sql, [], |row| row.get(0))
            .map_err(|e| PortError::WriteFailed {
                detail: format!("checking duplicates on {table:?}.{column:?} failed: {e}"),
            })?;
    if duplicates > 0 {
        return Err(PortError::WriteFailed {
            detail: format!(
                "{duplicates} row(s) carry duplicate values in {table:?}.{column:?} — a unique \
                 index cannot be created; remove the duplicates or index without the \
                 uniqueness rule"
            ),
        });
    }
    Ok(())
}

/// Creates the named index over the column, in the M15 naming so the
/// relationship rebuild's indexes and these stay one family.
fn create_column_index(
    port: &SqlitePort,
    table: &str,
    column: &str,
    unique: bool,
) -> Result<(), PortError> {
    let conn = port.conn.as_ref().ok_or_else(no_database)?;
    let unique_keyword = if unique { "UNIQUE " } else { "" };
    let name = quote_ident(&format!("idx_{table}_{column}"));
    // The name is stable per column, so a mode change must replace the
    // existing object - `CREATE ... IF NOT EXISTS` would silently keep the
    // old uniqueness while the cached definition reports the new one
    // (defect found by the phase-116 coverage tests).
    conn.execute(&format!("DROP INDEX IF EXISTS {name}"), [])
        .map_err(|e| PortError::WriteFailed {
            detail: format!("DROP INDEX on {table:?}.{column:?} failed: {e}"),
        })?;
    let sql = format!(
        "CREATE {unique_keyword}INDEX {name} ON {} ({})",
        quote_ident(table),
        quote_ident(column)
    );
    conn.execute(&sql, []).map_err(|e| PortError::WriteFailed {
        detail: format!("CREATE INDEX on {table:?}.{column:?} failed: {e}"),
    })?;
    Ok(())
}
