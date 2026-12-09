//! Index-backed uniqueness and orphan validation for the Jet4 port
//! (phase 153, step 153.2; item M172).
//!
//! The former checks read the whole table once per batch operation and the
//! whole parent table once per row. This module keeps the same contract but
//! chooses the cheap path: a single-row check probes the physical index that
//! leads with the column, a batch builds its key sets from one table read and
//! then simulates the operations with hash lookups, and the orphan check for
//! a batch materializes each parent table once.

mod keys;

use std::collections::{BTreeMap, BTreeSet};

use datacraft_core::port::{CatalogPort, PortError, RowRange, RowReadPort, RowWriteOp};
use datacraft_core::schema::{FieldValue, TableDef};

use super::Jet4Port;
use super::rows::read_rows;
use keys::{
    KeySets, check_row_against, check_row_against_key, duplicate_error, key_columns,
    primary_key_error, unique_columns,
};

/// Probes the physical index that leads with `column`. A source whose index
/// cannot be decoded answers `None` here (the validate path then falls back
/// to the authoritative full scan); read queries keep their own, stricter
/// error contract (M170).
fn probe_index(
    port: &Jet4Port,
    table: &str,
    column: &str,
    value: &FieldValue,
) -> Option<Vec<usize>> {
    match port.lookup_index(table, column, value) {
        Ok(Some(rows)) => Some(rows),
        Ok(None) | Err(_) => None,
    }
}

/// Single-row uniqueness check: probe the physical index that leads with
/// the column, fall back to one scan only when no index applies.
pub(super) fn check_unique(
    port: &Jet4Port,
    table: &str,
    definition: &TableDef,
    values: &[FieldValue],
    skip: Option<usize>,
) -> Result<(), PortError> {
    let unique = unique_columns(definition);
    let key = key_columns(definition);
    if unique.is_empty() && key.is_empty() {
        return Ok(());
    }
    let mut fallback = false;
    for (column, field) in &unique {
        let new = values.get(*column).unwrap_or(&FieldValue::Null);
        if matches!(new, FieldValue::Null) {
            continue;
        }
        match probe_index(port, table, &field.name, new) {
            Some(rows) => {
                if rows.iter().any(|row| Some(*row) != skip) {
                    return Err(duplicate_error(definition, field, new));
                }
            }
            None => fallback = true,
        }
    }
    if key.len() == 1 {
        let column = key[0];
        let new = values.get(column).unwrap_or(&FieldValue::Null);
        if !matches!(new, FieldValue::Null) {
            match probe_index(port, table, &definition.fields[column].name, new) {
                Some(rows) => {
                    if rows.iter().any(|row| Some(*row) != skip) {
                        return Err(primary_key_error(definition, &key, values));
                    }
                }
                None => fallback = true,
            }
        }
    } else if !key.is_empty() {
        fallback = true;
    }
    if !fallback {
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

/// Batch uniqueness: one table read, then O(1) hash checks per operation
/// while the batch-local state follows inserts, updates and deletes.
pub(super) fn check_batch_unique(
    port: &Jet4Port,
    table: &str,
    definition: &TableDef,
    ops: &[RowWriteOp],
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
    let mut sets = KeySets::build(definition, &rows);
    for op in ops {
        match op {
            RowWriteOp::Insert(values) => {
                sets.check(definition, values)?;
                sets.insert(values);
            }
            RowWriteOp::Update { row, values } => {
                if let Some(old) = rows.get(*row) {
                    sets.remove(old);
                }
                sets.check(definition, values)?;
                sets.insert(values);
            }
            RowWriteOp::Delete { row } => {
                if let Some(old) = rows.get(*row) {
                    sets.remove(old);
                }
            }
        }
    }
    Ok(())
}

/// Cache of the parent values one batch needs, keyed by lower-cased table
/// name; each parent is read once per batch.
#[derive(Default)]
pub(super) struct OrphanCache {
    parents: BTreeMap<String, Vec<Vec<FieldValue>>>,
    loaded: BTreeSet<String>,
}

/// Single-row orphan check: probe the parent index for the referenced
/// value, falling back to one parent read only when no index applies.
pub(super) fn check_orphans(
    port: &Jet4Port,
    table: &str,
    definition: &TableDef,
    values: &[FieldValue],
) -> Result<(), PortError> {
    let relationships = port.relationships()?;
    if relationships.is_empty() {
        return Ok(());
    }
    let mut parents: BTreeMap<String, Vec<Vec<FieldValue>>> = BTreeMap::new();
    for relationship in &relationships {
        if !relationship.table.eq_ignore_ascii_case(table) {
            continue;
        }
        let Some(index) = definition
            .fields
            .iter()
            .position(|field| field.name.eq_ignore_ascii_case(&relationship.column))
        else {
            continue;
        };
        let Some(value) = values.get(index) else {
            continue;
        };
        if matches!(value, FieldValue::Null) {
            continue;
        }
        let key = relationship.related_table.to_lowercase();
        if !parents.contains_key(&key) {
            parents.insert(key.clone(), Vec::new());
        }
        let Some(parent_def) = port.tables.iter().find(|candidate| {
            candidate
                .name
                .eq_ignore_ascii_case(&relationship.related_table)
        }) else {
            continue;
        };
        match probe_index(port, &parent_def.name, &relationship.related_column, value) {
            Some(rows) => {
                if !rows.is_empty() {
                    parents
                        .get_mut(&key)
                        .expect("inserted above")
                        .push(vec![value.clone()]);
                }
            }
            None => {
                // No index leads with the referenced column: read the parent
                // once and project every value (the pre-153 fallback).
                let all = read_rows(
                    port,
                    &parent_def.name,
                    RowRange {
                        start: 0,
                        len: usize::MAX,
                    },
                )?;
                let position = parent_def
                    .fields
                    .iter()
                    .position(|field| {
                        field
                            .name
                            .eq_ignore_ascii_case(&relationship.related_column)
                    })
                    .unwrap_or(0);
                let slot = parents.get_mut(&key).expect("inserted above");
                *slot = all
                    .iter()
                    .map(|row| row.get(position).cloned().into_iter().collect::<Vec<_>>())
                    .collect();
            }
        }
    }
    match datacraft_core::referential::orphan_reason(&relationships, definition, values, &parents) {
        Some(reason) => Err(PortError::WriteFailed { detail: reason }),
        None => Ok(()),
    }
}

/// Batch orphan check: each parent table is materialized once and reused
/// for every operation of the batch.
pub(super) fn check_orphans_cached(
    port: &Jet4Port,
    table: &str,
    definition: &TableDef,
    values: &[FieldValue],
    cache: &mut OrphanCache,
) -> Result<(), PortError> {
    let relationships = port.relationships()?;
    if relationships.is_empty() {
        return Ok(());
    }
    for parent in datacraft_core::referential::parent_rows_needed(&relationships, table) {
        let key = parent.to_lowercase();
        if cache.loaded.contains(&key) {
            continue;
        }
        let Some(parent_def) = port
            .tables
            .iter()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&parent))
        else {
            continue;
        };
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
        let rows = read_rows(
            port,
            &parent_def.name,
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )?;
        let projected = rows
            .iter()
            .map(|row| {
                row.get(position.unwrap_or(0))
                    .cloned()
                    .into_iter()
                    .collect::<Vec<_>>()
            })
            .collect();
        cache.parents.insert(key.clone(), projected);
        cache.loaded.insert(key);
    }
    match datacraft_core::referential::orphan_reason(
        &relationships,
        definition,
        values,
        &cache.parents,
    ) {
        Some(reason) => Err(PortError::WriteFailed { detail: reason }),
        None => Ok(()),
    }
}
