//! SQLite relationship creation/deletion (step 32.3, item M16).
//!
//! SQLite cannot add a foreign key to an existing table, so the referencing
//! table is rebuilt inside one transaction (create with the FK clauses,
//! copy rows, drop, rename, recreate indexes) with `foreign_keys` disabled.
//! The parent column gets a unique index, the child column a plain index;
//! existing rows are checked for orphans before the rebuild.

use datacraft_core::port::{PortError, Relationship, RelationshipGroup};
use datacraft_core::schema::{IndexMode, TableDef};
use rusqlite::Connection;

use super::SqlitePort;
use super::mapping::{
    create_sql_named, no_database, primary_key, quote_ident, read_failed, read_only,
};

pub(super) fn create(port: &mut SqlitePort, relationship: &Relationship) -> Result<(), PortError> {
    let connection = port.conn.as_ref().ok_or_else(no_database)?;
    if !port.writable {
        return Err(read_only());
    }
    let definition = table(port, &relationship.table)?;
    let parent = table(port, &relationship.related_table)?;
    field(&definition, &relationship.column)?;
    field(&parent, &relationship.related_column)?;
    let mut fks = foreign_keys(connection, &definition)?;
    if fks.iter().any(|fk| fk.same_constraint(relationship)) {
        return Err(PortError::WriteFailed {
            detail: format!(
                "duplicate relationship {:?}.{:?} → {:?}.{:?}",
                relationship.table,
                relationship.column,
                relationship.related_table,
                relationship.related_column
            ),
        });
    }
    fks.push(relationship.clone());
    check_orphans(connection, relationship)?;
    rebuild(port, &definition, &fks)?;
    set_indexed(
        &mut port.tables,
        &relationship.related_table,
        &relationship.related_column,
        IndexMode::NoDuplicates,
    );
    set_indexed(
        &mut port.tables,
        &relationship.table,
        &relationship.column,
        IndexMode::DuplicatesOk,
    );
    Ok(())
}

pub(super) fn delete(port: &mut SqlitePort, relationship: &Relationship) -> Result<(), PortError> {
    let connection = port.conn.as_ref().ok_or_else(no_database)?;
    if !port.writable {
        return Err(read_only());
    }
    let definition = table(port, &relationship.table)?;
    let mut fks = foreign_keys(connection, &definition)?;
    let Some(position) = fks.iter().position(|fk| fk.same_constraint(relationship)) else {
        return Err(PortError::WriteFailed {
            detail: format!(
                "relationship {:?}.{:?} → {:?}.{:?} not found",
                relationship.table,
                relationship.column,
                relationship.related_table,
                relationship.related_column
            ),
        });
    };
    fks.remove(position);
    rebuild(port, &definition, &fks)
}

fn table(port: &SqlitePort, name: &str) -> Result<TableDef, PortError> {
    port.tables
        .iter()
        .find(|table| table.name.eq_ignore_ascii_case(name))
        .cloned()
        .ok_or_else(|| PortError::TableNotFound(name.to_owned()))
}

fn field(table: &TableDef, name: &str) -> Result<(), PortError> {
    if table
        .fields
        .iter()
        .any(|field| field.name.eq_ignore_ascii_case(name))
    {
        Ok(())
    } else {
        Err(PortError::Unsupported {
            reason: format!("field {name:?} not found in {:?}", table.name),
        })
    }
}

fn check_orphans(
    connection: &rusqlite::Connection,
    relationship: &Relationship,
) -> Result<(), PortError> {
    let sql = format!(
        "SELECT COUNT(*) FROM {child} c LEFT JOIN {parent} p ON c.{column} = p.{related} \
         WHERE c.{column} IS NOT NULL AND p.{related} IS NULL",
        child = quote_ident(&relationship.table),
        parent = quote_ident(&relationship.related_table),
        column = quote_ident(&relationship.column),
        related = quote_ident(&relationship.related_column),
    );
    let count: i64 = connection
        .query_row(&sql, [], |row| row.get(0))
        .map_err(|e| PortError::WriteFailed {
            detail: format!("checking existing relationship rows failed: {e}"),
        })?;
    if count > 0 {
        return Err(PortError::WriteFailed {
            detail: format!(
                "{count} existing row(s) of {:?} reference a missing {:?}.{:?} — the \
                 relationship cannot be created",
                relationship.table, relationship.related_table, relationship.related_column
            ),
        });
    }
    Ok(())
}

pub(crate) fn rebuild(
    port: &mut SqlitePort,
    definition: &TableDef,
    fks: &[Relationship],
) -> Result<(), PortError> {
    let connection = port.conn.as_ref().ok_or_else(no_database)?;
    let temp = format!("{}__datacraft", definition.name);
    let create = create_sql_named(definition, &temp, fks)?;
    let columns = definition
        .fields
        .iter()
        .map(|field| quote_ident(&field.name))
        .collect::<Vec<_>>()
        .join(", ");
    let mut batch = String::new();
    batch.push_str("BEGIN;\n");
    batch.push_str(&create);
    batch.push_str(";\n");
    batch.push_str(&format!(
        "INSERT INTO {} ({columns}) SELECT {columns} FROM {};\n",
        quote_ident(&temp),
        quote_ident(&definition.name)
    ));
    batch.push_str(&format!(
        "DROP TABLE {};\nALTER TABLE {} RENAME TO {};\n",
        quote_ident(&definition.name),
        quote_ident(&temp),
        quote_ident(&definition.name)
    ));
    for field in &definition.fields {
        if field.properties.indexed == IndexMode::None {
            continue;
        }
        batch.push_str(&index_sql(
            definition,
            &field.name,
            field.properties.indexed,
        ));
    }
    for fk in fks {
        if fk.table.eq_ignore_ascii_case(&definition.name)
            && !definition
                .fields
                .iter()
                .any(|field| field.name.eq_ignore_ascii_case(&fk.column))
        {
            continue;
        }
        if fk.table.eq_ignore_ascii_case(&definition.name) {
            let indexed = definition
                .fields
                .iter()
                .find(|field| field.name.eq_ignore_ascii_case(&fk.column))
                .is_some_and(|field| field.properties.indexed != IndexMode::None);
            if !indexed {
                batch.push_str(&index_sql(definition, &fk.column, IndexMode::DuplicatesOk));
            }
        }
        batch.push_str(&format!(
            "CREATE UNIQUE INDEX IF NOT EXISTS {} ON {} ({});\n",
            quote_ident(&format!("uq_{}_{}", fk.related_table, fk.related_column)),
            quote_ident(&fk.related_table),
            quote_ident(&fk.related_column)
        ));
    }
    batch.push_str("COMMIT;");
    connection
        .execute_batch("PRAGMA foreign_keys=OFF;")
        .map_err(|e| PortError::WriteFailed {
            detail: format!("disabling foreign keys failed: {e}"),
        })?;
    let result = connection.execute_batch(&batch);
    let _ = connection.execute_batch("PRAGMA foreign_keys=ON;");
    if let Err(error) = result {
        let _ = connection.execute_batch("ROLLBACK;");
        return Err(PortError::WriteFailed {
            detail: format!(
                "rebuilding table {:?} for the relationship failed: {error}",
                definition.name
            ),
        });
    }
    Ok(())
}

fn index_sql(definition: &TableDef, column: &str, mode: IndexMode) -> String {
    let unique = if mode == IndexMode::NoDuplicates {
        "UNIQUE "
    } else {
        ""
    };
    format!(
        "CREATE {unique}INDEX {} ON {} ({});\n",
        quote_ident(&format!("idx_{}_{}", definition.name, column)),
        quote_ident(&definition.name),
        quote_ident(column)
    )
}

fn set_indexed(tables: &mut [TableDef], table: &str, column: &str, mode: IndexMode) {
    let Some(table) = tables
        .iter_mut()
        .find(|candidate| candidate.name.eq_ignore_ascii_case(table))
    else {
        return;
    };
    let Some(field) = table
        .fields
        .iter_mut()
        .find(|field| field.name.eq_ignore_ascii_case(column))
    else {
        return;
    };
    if field.properties.indexed == IndexMode::None || mode == IndexMode::NoDuplicates {
        field.properties.indexed = mode;
    }
}

/// Foreign keys of one table as port relationships (phase 107, step
/// 107.1): the `foreign_key_list` columns `on_update` (5) and
/// `on_delete` (6) carry the referential actions — `CASCADE` decodes as
/// the cascade flag, the other actions (`NO ACTION`, `RESTRICT`,
/// `SET NULL`, `SET DEFAULT`) decode as absent and stay a documented
/// boundary.
pub(crate) fn foreign_keys(
    conn: &Connection,
    table: &TableDef,
) -> Result<Vec<Relationship>, PortError> {
    let mut statement = conn
        .prepare(&format!(
            "PRAGMA foreign_key_list({})",
            quote_ident(&table.name)
        ))
        .map_err(|e| read_failed(&table.name, e))?;
    let mut rows = statement
        .query([])
        .map_err(|e| read_failed(&table.name, e))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| read_failed(&table.name, e))? {
        let related_table: String = row.get(2).map_err(|e| read_failed(&table.name, e))?;
        let column: String = row.get(3).map_err(|e| read_failed(&table.name, e))?;
        let target: Option<String> = row.get(4).map_err(|e| read_failed(&table.name, e))?;
        let on_update: String = row.get(5).unwrap_or_else(|_| "NO ACTION".to_owned());
        let on_delete: String = row.get(6).unwrap_or_else(|_| "NO ACTION".to_owned());
        let related_column = match target {
            Some(name) => name,
            None => primary_key(conn, &related_table)?.ok_or_else(|| PortError::Unsupported {
                reason: format!(
                    "foreign key {}.{} references {related_table} without a resolvable primary key",
                    table.name, column
                ),
            })?,
        };
        out.push(Relationship {
            table: table.name.clone(),
            column,
            related_table,
            related_column,
            cascade_delete: on_delete.eq_ignore_ascii_case("CASCADE"),
            cascade_update: on_update.eq_ignore_ascii_case("CASCADE"),
        });
    }
    Ok(out)
}

/// Composite groupings of one table's foreign keys (step 87.1, item
/// M103): the `foreign_key_list` rows sharing one constraint id form one
/// group, columns in `seq` order. SQLite names no constraints — `name`
/// stays `None`. The cascade flags come from the constraint's first
/// row (every row of one constraint carries the same actions).
pub(crate) fn foreign_key_groups(
    conn: &Connection,
    table: &TableDef,
) -> Result<Vec<RelationshipGroup>, PortError> {
    let mut statement = conn
        .prepare(&format!(
            "PRAGMA foreign_key_list({})",
            quote_ident(&table.name)
        ))
        .map_err(|e| read_failed(&table.name, e))?;
    let mut rows = statement
        .query([])
        .map_err(|e| read_failed(&table.name, e))?;
    let mut out: Vec<(i64, RelationshipGroup)> = Vec::new();
    while let Some(row) = rows.next().map_err(|e| read_failed(&table.name, e))? {
        let id: i64 = row.get(0).map_err(|e| read_failed(&table.name, e))?;
        let related_table: String = row.get(2).map_err(|e| read_failed(&table.name, e))?;
        let column: String = row.get(3).map_err(|e| read_failed(&table.name, e))?;
        let target: Option<String> = row.get(4).map_err(|e| read_failed(&table.name, e))?;
        let on_update: String = row.get(5).unwrap_or_else(|_| "NO ACTION".to_owned());
        let on_delete: String = row.get(6).unwrap_or_else(|_| "NO ACTION".to_owned());
        let related_column = match target {
            Some(name) => name,
            None => primary_key(conn, &related_table)?.ok_or_else(|| PortError::Unsupported {
                reason: format!(
                    "foreign key {}.{} references {related_table} without a resolvable primary key",
                    table.name, column
                ),
            })?,
        };
        if let Some((_, group)) = out.iter_mut().find(|(key, _)| *key == id) {
            group.pairs.push((column, related_column));
        } else {
            out.push((
                id,
                RelationshipGroup {
                    name: None,
                    table: table.name.clone(),
                    related_table,
                    pairs: vec![(column, related_column)],
                    cascade_delete: on_delete.eq_ignore_ascii_case("CASCADE"),
                    cascade_update: on_update.eq_ignore_ascii_case("CASCADE"),
                },
            ));
        }
    }
    Ok(out.into_iter().map(|(_, group)| group).collect())
}
