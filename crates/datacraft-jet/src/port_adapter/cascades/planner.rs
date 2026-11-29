//! The cascade planner mechanics (phase 107, step 107.1; roadmap
//! §13(b)): read-only views over the current file state, the recursive
//! plan of affected rows, and its physical execution inside one writer
//! session.
//!
//! Planning works in storage space over a [`RowsSource`]: the port's
//! reader for the single-row commands (their execution state equals the
//! planning state) and a session reader over the writer's live bytes for
//! batch operations, whose operations apply sequentially — each one
//! plans against the state the previous ones produced.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use datacraft_core::port::{PortError, Relationship};
use datacraft_core::referential::{ParentWriteOutcome, delete_outcome, update_outcome};
use datacraft_core::schema::{FieldValue, TableDef};

use crate::error::StorageError;
use crate::jet::reader::Jet4TableReader;
use crate::jet::writer::Jet4Writer;
use crate::mapping::to_field_value;
use crate::types::{Row, StorageValue};

use super::super::{Jet4Port, map_open, no_database};

/// The rows of one table in storage space, with the column names in
/// storage order.
pub(in crate::port_adapter) struct TableRows {
    pub(in crate::port_adapter) page: u32,
    pub(in crate::port_adapter) names: Vec<String>,
    pub(in crate::port_adapter) rows: Vec<Row>,
}

/// A planning view over the current file state.
pub(in crate::port_adapter) trait RowsSource {
    fn table_rows(&self, table: &str) -> Result<Rc<TableRows>, PortError>;
}

/// The port's reader — the state every single-row command sees.
pub(in crate::port_adapter) struct PortSource<'a>(pub(in crate::port_adapter) &'a Jet4Port);

impl RowsSource for PortSource<'_> {
    fn table_rows(&self, table: &str) -> Result<Rc<TableRows>, PortError> {
        let port = self.0;
        let page = port.page_of(table)?;
        let reader = port.reader.as_ref().ok_or_else(no_database)?;
        let data = reader.open_table(table).map_err(|e| match e {
            crate::error::StorageError::TableNotFound(name) => PortError::TableNotFound(name),
            other => map_open(other),
        })?;
        Ok(Rc::new(TableRows {
            page,
            names: data
                .schema
                .columns
                .iter()
                .map(|column| column.name.clone())
                .collect(),
            rows: data.rows,
        }))
    }
}

/// A reader over the writer's live bytes — the state a batch operation
/// sees after the operations before it applied.
pub(in crate::port_adapter) struct SessionSource<'a>(
    pub(in crate::port_adapter) &'a Jet4TableReader,
);

impl RowsSource for SessionSource<'_> {
    fn table_rows(&self, table: &str) -> Result<Rc<TableRows>, PortError> {
        let reader = self.0;
        let page = reader
            .catalog()
            .map_err(map_open)?
            .into_iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(table))
            .and_then(|entry| entry.tdef_page)
            .ok_or_else(|| PortError::TableNotFound(table.to_owned()))?;
        let data = reader.open_table(table).map_err(map_open)?;
        Ok(Rc::new(TableRows {
            page,
            names: data
                .schema
                .columns
                .iter()
                .map(|column| column.name.clone())
                .collect(),
            rows: data.rows,
        }))
    }
}

/// The planned physical operations of one cascading write. Deletes group
/// per table (their indices descend at execution so the shifting rows
/// stay addressed correctly); updates carry their full new image.
#[derive(Default)]
pub(in crate::port_adapter) struct CascadePlan {
    pub(in crate::port_adapter) deletes: Vec<(u32, usize)>,
    pub(in crate::port_adapter) updates: Vec<(u32, usize, Vec<StorageValue>)>,
}

/// Plans cascades against a read-only view of the current state.
pub(in crate::port_adapter) struct Planner<'a> {
    source: &'a dyn RowsSource,
    relationships: &'a [Relationship],
    tables: Vec<TableDef>,
    cache: RefCell<HashMap<String, Rc<TableRows>>>,
    visited: Vec<(String, Row)>,
    pub(in crate::port_adapter) plan: CascadePlan,
}

impl<'a> Planner<'a> {
    pub(in crate::port_adapter) fn new(
        source: &'a dyn RowsSource,
        relationships: &'a [Relationship],
        tables: Vec<TableDef>,
    ) -> Self {
        Self {
            source,
            relationships,
            tables,
            cache: RefCell::new(HashMap::new()),
            visited: Vec::new(),
            plan: CascadePlan::default(),
        }
    }

    fn rows(&self, table: &str) -> Result<Rc<TableRows>, PortError> {
        let key = table.to_lowercase();
        if let Some(cached) = self.cache.borrow().get(&key) {
            return Ok(cached.clone());
        }
        let rows = self.source.table_rows(table)?;
        self.cache.borrow_mut().insert(key, rows.clone());
        Ok(rows)
    }

    fn position(names: &[String], column: &str) -> Option<usize> {
        names
            .iter()
            .position(|name| name.eq_ignore_ascii_case(column))
    }

    fn def_of(&self, table: &str) -> Option<&TableDef> {
        self.tables
            .iter()
            .find(|def| def.name.eq_ignore_ascii_case(table))
    }

    /// The projected children map the shared outcome functions read: one
    /// value per child row (the referencing column of the table's first
    /// declared pair toward `parent_table`), keyed by lower-cased table.
    fn children_map(
        &self,
        parent_table: &str,
    ) -> Result<BTreeMap<String, Vec<Vec<FieldValue>>>, PortError> {
        let mut children = BTreeMap::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for relationship in self
            .relationships
            .iter()
            .filter(|r| r.related_table.eq_ignore_ascii_case(parent_table))
        {
            if !seen.insert(relationship.table.to_lowercase()) {
                continue;
            }
            let child = self.rows(&relationship.table)?;
            let Some(position) = Self::position(&child.names, &relationship.column) else {
                continue;
            };
            children.insert(
                relationship.table.to_lowercase(),
                child
                    .rows
                    .iter()
                    .map(|row| {
                        row.get(position)
                            .map(to_field_value)
                            .into_iter()
                            .collect::<Vec<_>>()
                    })
                    .collect(),
            );
        }
        Ok(children)
    }

    /// Plans the delete of one parent row: refuse on bound children
    /// without the flag, collect the bound children (recursively) with.
    pub(in crate::port_adapter) fn plan_delete(
        &mut self,
        table: &str,
        image: &Row,
    ) -> Result<(), PortError> {
        let visited_key = (table.to_lowercase(), image.clone());
        if self.visited.contains(&visited_key) {
            return Ok(());
        }
        self.visited.push(visited_key);
        let rows = self.rows(table)?;
        let children = self.children_map(table)?;
        let Some(def) = self.def_of(table) else {
            return Ok(());
        };
        let values: Vec<FieldValue> = image.iter().map(to_field_value).collect();
        match delete_outcome(self.relationships, def, &values, &children) {
            ParentWriteOutcome::Plain => return Ok(()),
            ParentWriteOutcome::Refused(reason) => {
                return Err(PortError::WriteFailed { detail: reason });
            }
            ParentWriteOutcome::Cascade => {}
        }
        for relationship in self
            .relationships
            .iter()
            .filter(|r| r.related_table.eq_ignore_ascii_case(table))
        {
            let child = self.rows(&relationship.table)?;
            let (Some(key_pos), Some(child_pos)) = (
                Self::position(&rows.names, &relationship.related_column),
                Self::position(&child.names, &relationship.column),
            ) else {
                continue;
            };
            let Some(key) = image.get(key_pos) else {
                continue;
            };
            if key == &StorageValue::Null {
                continue;
            }
            let page = child.page;
            let matches: Vec<(usize, Row)> = child
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.get(child_pos) == Some(key))
                .map(|(index, row)| (index, row.clone()))
                .collect();
            for (index, child_image) in matches {
                self.plan.deletes.push((page, index));
                self.plan_delete(&relationship.table, &child_image)?;
            }
        }
        Ok(())
    }

    /// Plans the update of one parent row: a referenced key that stays
    /// put binds nothing; a changed one follows into the bound children
    /// (recursively) or refuses.
    pub(in crate::port_adapter) fn plan_update(
        &mut self,
        table: &str,
        before: &Row,
        after: &Row,
    ) -> Result<(), PortError> {
        let rows = self.rows(table)?;
        let children = self.children_map(table)?;
        let Some(def) = self.def_of(table) else {
            return Ok(());
        };
        let (before_values, after_values): (Vec<FieldValue>, Vec<FieldValue>) = (
            before.iter().map(to_field_value).collect(),
            after.iter().map(to_field_value).collect(),
        );
        match update_outcome(
            self.relationships,
            def,
            &before_values,
            &after_values,
            &children,
        ) {
            ParentWriteOutcome::Plain => return Ok(()),
            ParentWriteOutcome::Refused(reason) => {
                return Err(PortError::WriteFailed { detail: reason });
            }
            ParentWriteOutcome::Cascade => {}
        }
        for relationship in self
            .relationships
            .iter()
            .filter(|r| r.related_table.eq_ignore_ascii_case(table))
        {
            let child = self.rows(&relationship.table)?;
            let (Some(old_pos), Some(child_pos)) = (
                Self::position(&rows.names, &relationship.related_column),
                Self::position(&child.names, &relationship.column),
            ) else {
                continue;
            };
            let (Some(old), Some(new)) = (before.get(old_pos), after.get(old_pos)) else {
                continue;
            };
            if old == new || old == &StorageValue::Null {
                continue;
            }
            let page = child.page;
            let matches: Vec<(usize, Row)> = child
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.get(child_pos) == Some(old))
                .map(|(index, row)| (index, row.clone()))
                .collect();
            for (index, child_before) in matches {
                let mut child_after = child_before.clone();
                child_after[child_pos] = new.clone();
                self.plan.updates.push((page, index, child_after.clone()));
                let visited_key = (relationship.table.to_lowercase(), child_before.clone());
                if self.visited.contains(&visited_key) {
                    continue;
                }
                self.visited.push(visited_key);
                self.plan_update(&relationship.table, &child_before, &child_after)?;
            }
        }
        Ok(())
    }
}

/// Executes a plan inside the writer session: deletes per table in
/// descending index order (planned indices stay valid as rows vanish
/// above them), updates in plan order (they never shift indices).
pub(in crate::port_adapter) fn execute(
    writer: &mut Jet4Writer,
    plan: &CascadePlan,
) -> Result<(), StorageError> {
    let mut by_page: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (page, row) in &plan.deletes {
        by_page.entry(*page).or_default().push(*row);
    }
    for (page, rows) in by_page {
        let mut rows = rows;
        rows.sort_unstable_by(|a, b| b.cmp(a));
        rows.dedup();
        for row in rows {
            writer.delete_row(page, row)?;
        }
    }
    for (page, row, values) in &plan.updates {
        writer.update_row(*page, *row, values)?;
    }
    Ok(())
}
