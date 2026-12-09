//! Row read/write surface of the Jet port (moved from `port_adapter.rs`
//! for the file-size gate): `read_rows`, the single-row writes and the
//! atomic `write_row_ops` batch. The port's trait impl calls these as
//! thin wrappers — a trait impl cannot be split across modules, so the
//! bodies live here as free functions over the port.

use std::collections::HashMap;

use datacraft_core::port::{CatalogPort, PortError, RowRange};
use datacraft_core::schema::FieldValue;

use super::{Jet4Port, map_open, no_database, port_write, rows_validation};
use crate::jet::complex::{self, FlatRows};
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
    rows_validation::check_unique(port, table, def, values, None)?;
    rows_validation::check_orphans(port, table, def, values)?;
    let stored = port_write::to_storage_values(&def.fields, values)?;
    port.with_row_writer(|writer| writer.insert_row(page, &stored))?;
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
    let total = reader.table_row_count(page).map_err(map_open)?;
    let (start, end) = datacraft_core::port::window_slice(table, range, total)?;
    let data = reader
        .read_table_window(page, start..end)
        .map_err(map_open)?;
    let def = reader.table_def(page).map_err(map_open)?;
    let mut flats: HashMap<u32, FlatRows> = HashMap::new();
    let mut rows = Vec::with_capacity(data.rows.len());
    for row in &data.rows {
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
        rows_validation::check_unique(port, table, &definition, values, Some(row))?;
        rows_validation::check_orphans(port, table, &definition, values)?;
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
    rows_validation::check_batch_unique(port, table, &definition, ops)?;
    // Validate and map every operation before a single byte is written.
    let mut orphan_cache = rows_validation::OrphanCache::default();
    let mut prepared = Vec::with_capacity(ops.len());
    for op in ops {
        prepared.push(match op {
            datacraft_core::port::RowWriteOp::Insert(values) => {
                rows_validation::check_orphans_cached(
                    port,
                    table,
                    &definition,
                    values,
                    &mut orphan_cache,
                )?;
                PreparedOp::Insert(port_write::to_storage_values(&definition.fields, values)?)
            }
            datacraft_core::port::RowWriteOp::Update { row, values } => {
                rows_validation::check_orphans_cached(
                    port,
                    table,
                    &definition,
                    values,
                    &mut orphan_cache,
                )?;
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
    port.with_row_writer(|writer| {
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
