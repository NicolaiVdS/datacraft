//! Row read/write surface of the Jet port (moved from `port_adapter.rs`
//! for the file-size gate): `read_rows`, the single-row writes and the
//! atomic `write_row_ops` batch. The port's trait impl calls these as
//! thin wrappers — a trait impl cannot be split across modules, so the
//! bodies live here as free functions over the port.

use std::collections::HashMap;

use datacraft_core::port::{PortError, RowRange, RowWriteOp};
use datacraft_core::schema::{FieldDef, FieldValue, IndexMode};

use super::{Jet4Port, map_open, no_database, port_write};
use crate::jet::complex::{self, FlatRows};
use crate::jet::tdef::JetTableDef;
use crate::mapping::to_field_value;

/// One validated operation of a batch write (domain values mapped to the
/// storage vocabulary before any byte is written).
enum PreparedOp {
    Insert(Vec<crate::types::StorageValue>),
    Update {
        row: usize,
        values: Vec<crate::types::StorageValue>,
    },
    Delete {
        row: usize,
    },
}

pub(super) fn insert_row(
    port: &mut Jet4Port,
    table: &str,
    values: &[FieldValue],
) -> Result<(), PortError> {
    if port.reader.is_none() {
        return Err(no_database());
    }
    let Some(page) = port
        .pages
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(table))
        .map(|(_, page)| *page)
    else {
        return Err(PortError::TableNotFound(table.to_owned()));
    };
    let Some(def) = port
        .tables
        .iter()
        .find(|def| def.name.eq_ignore_ascii_case(table))
    else {
        return Err(PortError::TableNotFound(table.to_owned()));
    };
    check_unique(port, table, def, values, None)?;
    check_orphans(port, table, def, values)?;
    let stored = port_write::to_storage_values(&def.fields, values)?;
    port.with_writer(|writer| writer.insert_row(page, &stored))?;
    Ok(())
}

pub(super) fn read_rows(
    port: &Jet4Port,
    table: &str,
    range: RowRange,
) -> Result<Vec<Vec<FieldValue>>, PortError> {
    let reader = port.reader.as_ref().ok_or_else(|| PortError::Unsupported {
        reason: "no database is open".to_owned(),
    })?;
    let page = port.page_of(table)?;
    if port.complex.is_flat_page(page) {
        // Backing tables are an implementation detail, not user tables.
        return Err(PortError::TableNotFound(table.to_owned()));
    }
    let data = reader.open_table(table).map_err(|e| match e {
        crate::error::StorageError::TableNotFound(name) => PortError::TableNotFound(name),
        other => map_open(other),
    })?;
    let def = JetTableDef::decode(&reader.file, page).map_err(map_open)?;
    let (start, end) = datacraft_core::port::window_slice(table, range, data.rows.len())?;
    let mut flats: HashMap<u32, FlatRows> = HashMap::new();
    let mut rows = Vec::with_capacity(end - start);
    for row in &data.rows[start..end] {
        let mut values = Vec::with_capacity(row.len());
        for (column, value) in def.columns.iter().zip(row) {
            let Some(mapping) = port.complex.column(page, &column.name) else {
                values.push(to_field_value(value));
                continue;
            };
            if let std::collections::hash_map::Entry::Vacant(entry) = flats.entry(mapping.flat_tdef)
            {
                entry.insert(FlatRows::read(reader, mapping).map_err(map_open)?);
            }
            let flat = flats.get(&mapping.flat_tdef).expect("inserted above");
            values.push(complex::resolve_cell(value, flat).map_err(map_open)?);
        }
        rows.push(values);
    }
    Ok(rows)
}

pub(super) fn update_row(
    port: &mut Jet4Port,
    table: &str,
    row: usize,
    values: &[FieldValue],
) -> Result<(), PortError> {
    if port.reader.is_none() {
        return Err(no_database());
    }
    let page = port.page_of(table)?;
    let stored = {
        let definition = port.definition_of(table)?.clone();
        check_unique(port, table, &definition, values, Some(row))?;
        check_orphans(port, table, &definition, values)?;
        port_write::to_storage_values_for_update(&definition.fields, values)?
    };
    // §13(b): the write plans its declared cascades (or its precise
    // refusal) against the current state, then executes everything in
    // one atomic writer session.
    super::cascades::update_row(port, table, page, row, stored)
}

pub(super) fn delete_row(port: &mut Jet4Port, table: &str, row: usize) -> Result<(), PortError> {
    if port.reader.is_none() {
        return Err(no_database());
    }
    let page = port.page_of(table)?;
    // §13(b): the delete plans its declared cascades (or its precise
    // refusal) against the current state, then executes everything in
    // one atomic writer session.
    super::cascades::delete_row(port, table, page, row)
}

pub(super) fn write_row_ops(
    port: &mut Jet4Port,
    table: &str,
    ops: &[datacraft_core::port::RowWriteOp],
) -> Result<(), PortError> {
    use super::cascades;

    if port.reader.is_none() {
        return Err(no_database());
    }
    let page = port.page_of(table)?;
    let definition = port.definition_of(table)?.clone();
    check_batch_unique(port, table, &definition, ops)?;
    // Validate and map every operation before a single byte is written.
    let mut prepared = Vec::with_capacity(ops.len());
    for op in ops {
        prepared.push(match op {
            datacraft_core::port::RowWriteOp::Insert(values) => {
                check_orphans(port, table, &definition, values)?;
                PreparedOp::Insert(port_write::to_storage_values(&definition.fields, values)?)
            }
            datacraft_core::port::RowWriteOp::Update { row, values } => {
                check_orphans(port, table, &definition, values)?;
                PreparedOp::Update {
                    row: *row,
                    values: port_write::to_storage_values_for_update(&definition.fields, values)?,
                }
            }
            datacraft_core::port::RowWriteOp::Delete { row } => PreparedOp::Delete { row: *row },
        });
    }
    // §13(b) context for the session: the declared relationships and the
    // table definitions (batch writes never change them). The reader's
    // page encryption rides along — the session reader builds over the
    // writer's decrypted bytes.
    let relationships = port.relationships()?;
    let tables = port.tables.clone();
    let encryption = {
        let reader = port.reader.as_ref().ok_or_else(no_database)?;
        reader.encryption().copied()
    };
    // One writer session: the file is persisted only when every
    // operation succeeded — the batch is atomic on this backend. Each
    // delete or key change plans its cascades against the live session
    // state (sequential semantics), and every insert/update re-checks
    // the §13(a) orphan rule against it: a parent a preceding operation
    // deleted can no longer be referenced.
    let session = cascades::SessionContext::new(encryption, &tables, &relationships);
    port.with_writer(|writer| {
        for op in &prepared {
            match op {
                PreparedOp::Insert(values) => {
                    if !relationships.is_empty() {
                        let field_values: Vec<FieldValue> =
                            values.iter().map(crate::mapping::to_field_value).collect();
                        if let Some(reason) =
                            session.orphan_reason(writer, &definition, &field_values)?
                        {
                            return Err(refusal(&definition.name, reason));
                        }
                    }
                    writer.insert_row(page, values)?;
                }
                PreparedOp::Update { row, values } => {
                    if !relationships.is_empty() {
                        let field_values: Vec<FieldValue> =
                            values.iter().map(crate::mapping::to_field_value).collect();
                        if let Some(reason) =
                            session.orphan_reason(writer, &definition, &field_values)?
                        {
                            return Err(refusal(&definition.name, reason));
                        }
                    }
                    if session.targets(table) {
                        let plan = session.update(writer, table, page, *row, values.clone())?;
                        cascades::execute(writer, &plan)?;
                    } else {
                        writer.update_row(page, *row, values)?;
                    }
                }
                PreparedOp::Delete { row } => {
                    if session.targets(table) {
                        let plan = session.delete(writer, table, page, *row)?;
                        cascades::execute(writer, &plan)?;
                    } else {
                        writer.delete_row(page, *row)?;
                    }
                }
            }
        }
        Ok(())
    })?;
    Ok(())
}

/// The session-internal refusal vocabulary (a schema violation naming
/// the addressed table) for the §13(a)/§13(b) live checks.
fn refusal(table: &str, reason: String) -> crate::error::StorageError {
    crate::error::StorageError::SchemaViolation {
        table: table.to_owned(),
        detail: reason,
    }
}

/// Referential write parity (phase 104, step 104.2; item M137; roadmap
/// §13(a)): a child row must reference an existing parent row for every
/// declared relationship. SQLite's engine enforces its own foreign keys;
/// this check gives the Jet writer the same visible outcome, from the
/// one shared rule (`datacraft_core::referential`). A `NULL` child value
/// passes (SQL FK semantics); a table without relationships never reads
/// a parent row.
pub(super) fn check_orphans(
    port: &Jet4Port,
    table: &str,
    definition: &datacraft_core::schema::TableDef,
    values: &[FieldValue],
) -> Result<(), PortError> {
    let relationships = port.relationships()?;
    if relationships.is_empty() {
        return Ok(());
    }
    let mut parents = std::collections::BTreeMap::new();
    for parent in datacraft_core::referential::parent_rows_needed(&relationships, table) {
        let Some(parent_def) = port
            .tables
            .iter()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&parent))
            .cloned()
        else {
            continue;
        };
        let rows = read_rows(
            port,
            &parent_def.name,
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )?;
        // Project the referenced column: the shared rule compares one
        // value per parent row.
        let referenced = relationships
            .iter()
            .find(|r| r.related_table.eq_ignore_ascii_case(&parent_def.name))
            .map(|r| r.related_column.clone());
        let position = referenced.as_deref().and_then(|column| {
            parent_def
                .fields
                .iter()
                .position(|field| field.name.eq_ignore_ascii_case(column))
        });
        let projected = rows
            .iter()
            .map(|row| {
                row.get(position.unwrap_or(0))
                    .cloned()
                    .into_iter()
                    .collect::<Vec<_>>()
            })
            .collect();
        parents.insert(parent.to_lowercase(), projected);
    }
    match datacraft_core::referential::orphan_reason(&relationships, definition, values, &parents) {
        Some(reason) => Err(PortError::WriteFailed { detail: reason }),
        None => Ok(()),
    }
}

/// Fields carrying a `NoDuplicates` index.
fn unique_columns(definition: &datacraft_core::schema::TableDef) -> Vec<(usize, &FieldDef)> {
    definition
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.properties.indexed == IndexMode::NoDuplicates)
        .collect()
}

/// Column positions of the table-level primary key in key order (H71).
fn key_columns(definition: &datacraft_core::schema::TableDef) -> Vec<usize> {
    definition
        .primary_key
        .iter()
        .filter_map(|name| {
            definition
                .fields
                .iter()
                .position(|field| field.name.eq_ignore_ascii_case(name))
        })
        .collect()
}

/// Rejects a candidate row whose non-null primary-key tuple already exists
/// (the table-level key, composite included; H71).
fn check_row_against_key(
    definition: &datacraft_core::schema::TableDef,
    key: &[usize],
    candidate: &[FieldValue],
    existing: &[FieldValue],
) -> Result<(), PortError> {
    if key.is_empty() {
        return Ok(());
    }
    let mut same = true;
    for column in key {
        let new = candidate.get(*column).unwrap_or(&FieldValue::Null);
        let old = existing.get(*column).unwrap_or(&FieldValue::Null);
        if matches!(new, FieldValue::Null) || matches!(old, FieldValue::Null) || new != old {
            same = false;
            break;
        }
    }
    if same {
        let values: Vec<&FieldValue> = key
            .iter()
            .map(|column| candidate.get(*column).unwrap_or(&FieldValue::Null))
            .collect();
        return Err(PortError::WriteFailed {
            detail: format!(
                "table {:?}: the primary key values {values:?} violate the primary key \
                 (unique index)",
                definition.name
            ),
        });
    }
    Ok(())
}

/// Rejects a non-null duplicate value on any unique index. `skip` ignores
/// the row being updated; NULLs never collide (Access `Ignore Nulls`).
fn check_unique(
    port: &Jet4Port,
    table: &str,
    definition: &datacraft_core::schema::TableDef,
    values: &[FieldValue],
    skip: Option<usize>,
) -> Result<(), PortError> {
    let unique = unique_columns(definition);
    let key = key_columns(definition);
    if unique.is_empty() && key.is_empty() {
        return Ok(());
    }
    let rows = read_rows(
        port,
        table,
        RowRange {
            start: 0,
            len: usize::MAX,
        },
    )?;
    for (row_index, row) in rows.iter().enumerate() {
        if skip == Some(row_index) {
            continue;
        }
        check_row_against(definition, &unique, values, row)?;
        check_row_against_key(definition, &key, values, row)?;
    }
    Ok(())
}

fn check_row_against(
    definition: &datacraft_core::schema::TableDef,
    unique: &[(usize, &FieldDef)],
    candidate: &[FieldValue],
    existing: &[FieldValue],
) -> Result<(), PortError> {
    for (column, field) in unique {
        let new = candidate.get(*column).unwrap_or(&FieldValue::Null);
        let old = existing.get(*column).unwrap_or(&FieldValue::Null);
        if !matches!(new, FieldValue::Null) && !matches!(old, FieldValue::Null) && new == old {
            return Err(PortError::WriteFailed {
                detail: format!(
                    "table {:?}: value {:?} violates the unique index on field {:?}",
                    definition.name, new, field.name
                ),
            });
        }
    }
    Ok(())
}

/// Simulates the batch over the current rows and rejects any duplicate a
/// single operation would introduce (the batch is atomic on this backend).
fn check_batch_unique(
    port: &Jet4Port,
    table: &str,
    definition: &datacraft_core::schema::TableDef,
    ops: &[RowWriteOp],
) -> Result<(), PortError> {
    let unique = unique_columns(definition);
    let key = key_columns(definition);
    if unique.is_empty() && key.is_empty() {
        return Ok(());
    }
    let mut rows = read_rows(
        port,
        table,
        RowRange {
            start: 0,
            len: usize::MAX,
        },
    )?;
    for op in ops {
        match op {
            RowWriteOp::Insert(values) => {
                for row in &rows {
                    check_row_against(definition, &unique, values, row)?;
                    check_row_against_key(definition, &key, values, row)?;
                }
                rows.push(values.clone());
            }
            RowWriteOp::Update { row, values } => {
                for (index, existing) in rows.iter().enumerate() {
                    if index == *row {
                        continue;
                    }
                    check_row_against(definition, &unique, values, existing)?;
                    check_row_against_key(definition, &key, values, existing)?;
                }
                if let Some(slot) = rows.get_mut(*row) {
                    *slot = values.clone();
                }
            }
            RowWriteOp::Delete { row } => {
                if *row < rows.len() {
                    rows.remove(*row);
                }
            }
        }
    }
    Ok(())
}

use datacraft_core::port::*;
