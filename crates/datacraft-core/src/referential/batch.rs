//! The referential rule applied at the command level (phase 104, step
//! 104.2, item M137, §13(a); phase 107, step 107.1, §13(b)): the write
//! journal's preview refuses a violating batch before it can apply, and
//! the single-row write paths learn whether their write cascaded — the
//! undo history's barrier signal.

use std::collections::{BTreeMap, BTreeSet};

use super::ParentWriteOutcome;
use super::{ChildRows, delete_outcome, orphan_reason, parent_rows_needed, update_outcome};
use crate::schema::{FieldValue, TableDef};

impl crate::core::Core {
    /// The shared referential rule over a whole batch (phase 104, step
    /// 104.2, item M137, §13(a); phase 107, step 107.1, §13(b)):
    /// `Some(reason)` when any insert or update orphans against a
    /// declared relationship, or when a delete or key change would
    /// orphan the rows referencing this table without a cascade
    /// declaration. The parent and child rows are materialized through
    /// the port, only for the tables a declared relationship touches; a
    /// dangling relationship (its counterpart table is gone) cannot be
    /// satisfied and answers the per-row refusal.
    pub(crate) fn orphan_batch_reason(
        &self,
        def: &TableDef,
        ops: &[crate::journal::WriteOp],
    ) -> Option<String> {
        let db = self.state.database.as_ref()?;
        let relationships = &db.relationships;
        if relationships.is_empty() {
            return None;
        }
        let mut parents: BTreeMap<String, Vec<Vec<FieldValue>>> = BTreeMap::new();
        for parent in parent_rows_needed(relationships, &def.name) {
            let Some(parent_def) = db
                .tables
                .iter()
                .find(|table| table.name.eq_ignore_ascii_case(&parent))
                .cloned()
            else {
                continue;
            };
            let rows = self
                .port
                .read_rows(
                    &parent_def.name,
                    crate::port::RowRange {
                        start: 0,
                        len: usize::MAX,
                    },
                )
                .unwrap_or_default();
            // Project the referenced column: the rule compares one value
            // per parent row. Composite pairs beyond the first declared
            // column stay unenforced (the documented §13(a) boundary —
            // composite keys are rare and the M103 grouping is a
            // navigation concept).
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
        // §13(b) state, built lazily: the referencing children and this
        // table's current rows (the delete/update ops address rows by
        // their pre-batch index).
        let mut children: Option<ChildRows> = None;
        let mut rows: Option<Vec<Vec<FieldValue>>> = None;
        for op in ops {
            match op {
                crate::journal::WriteOp::Insert { values } => {
                    if let Some(reason) = orphan_reason(relationships, def, values, &parents) {
                        return Some(reason);
                    }
                }
                crate::journal::WriteOp::Update { row, values } => {
                    if let Some(reason) = orphan_reason(relationships, def, values, &parents) {
                        return Some(reason);
                    }
                    if children.is_none() {
                        let (_, built) = self.referencing_children(&def.name)?;
                        children = Some(built);
                        rows = Some(
                            self.port
                                .read_rows(
                                    &def.name,
                                    crate::port::RowRange {
                                        start: 0,
                                        len: usize::MAX,
                                    },
                                )
                                .unwrap_or_default(),
                        );
                    }
                    let current = rows.as_ref().and_then(|rows| rows.get(*row))?;
                    let children = children.as_ref().expect("built above");
                    if let ParentWriteOutcome::Refused(reason) =
                        update_outcome(relationships, def, current, values, children)
                    {
                        return Some(reason);
                    }
                }
                crate::journal::WriteOp::Delete { row } => {
                    if children.is_none() {
                        let (_, built) = self.referencing_children(&def.name)?;
                        children = Some(built);
                        rows = Some(
                            self.port
                                .read_rows(
                                    &def.name,
                                    crate::port::RowRange {
                                        start: 0,
                                        len: usize::MAX,
                                    },
                                )
                                .unwrap_or_default(),
                        );
                    }
                    let current = rows.as_ref().and_then(|rows| rows.get(*row))?;
                    let children = children.as_ref().expect("built above");
                    if let ParentWriteOutcome::Refused(reason) =
                        delete_outcome(relationships, def, current, children)
                    {
                        return Some(reason);
                    }
                }
            }
        }
        None
    }

    /// The rows of every table referencing `parent_table`, projected to
    /// one value per row (the referencing column of the table's first
    /// declared pair) — the projection [`delete_outcome`] and
    /// [`update_outcome`] read — together with the parent's own
    /// definition. `None` without an open database or a known table.
    pub(crate) fn referencing_children(&self, parent_table: &str) -> Option<(TableDef, ChildRows)> {
        let db = self.state.database.as_ref()?;
        let relationships = &db.relationships;
        let def = db
            .tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(parent_table))?
            .clone();
        let child_names: BTreeSet<String> = relationships
            .iter()
            .filter(|r| r.related_table.eq_ignore_ascii_case(parent_table))
            .map(|r| r.table.clone())
            .collect();
        let mut children: ChildRows = BTreeMap::new();
        for child in child_names {
            let Some(pair) = relationships.iter().find(|r| {
                r.table.eq_ignore_ascii_case(&child)
                    && r.related_table.eq_ignore_ascii_case(parent_table)
            }) else {
                continue;
            };
            let Some(child_def) = db
                .tables
                .iter()
                .find(|table| table.name.eq_ignore_ascii_case(&child))
            else {
                continue;
            };
            let Some(position) = child_def
                .fields
                .iter()
                .position(|field| field.name.eq_ignore_ascii_case(&pair.column))
            else {
                continue;
            };
            let rows = self
                .port
                .read_rows(
                    &child_def.name,
                    crate::port::RowRange {
                        start: 0,
                        len: usize::MAX,
                    },
                )
                .unwrap_or_default();
            children.insert(
                child.to_lowercase(),
                rows.iter()
                    .map(|row| row.get(position).cloned().into_iter().collect::<Vec<_>>())
                    .collect(),
            );
        }
        Some((def, children))
    }

    /// Whether deleting this row would cascade into referencing child
    /// rows (§13(b)): cascading writes remove rows the single-row undo
    /// entry cannot restore, so the caller treats them as a history
    /// barrier instead of recording one.
    pub(crate) fn delete_will_cascade(&self, table: &str, values: &[FieldValue]) -> bool {
        let Some((def, children)) = self.referencing_children(table) else {
            return false;
        };
        let relationships = &self
            .state
            .database
            .as_ref()
            .expect("referencing_children checked the database")
            .relationships;
        matches!(
            delete_outcome(relationships, &def, values, &children),
            ParentWriteOutcome::Cascade
        )
    }

    /// Whether updating this row would cascade a key change into
    /// referencing child rows (§13(b)) — the same history barrier rule
    /// as [`delete_will_cascade`].
    pub(crate) fn update_will_cascade(
        &self,
        table: &str,
        before: &[FieldValue],
        after: &[FieldValue],
    ) -> bool {
        let Some((def, children)) = self.referencing_children(table) else {
            return false;
        };
        let relationships = &self
            .state
            .database
            .as_ref()
            .expect("referencing_children checked the database")
            .relationships;
        matches!(
            update_outcome(relationships, &def, before, after, &children),
            ParentWriteOutcome::Cascade
        )
    }
}
