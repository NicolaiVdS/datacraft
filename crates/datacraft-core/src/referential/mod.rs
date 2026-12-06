//! Referential write parity (phase 104, step 104.2, item M137, roadmap
//! §13(a); phase 107, step 107.1, roadmap §13(b)).
//!
//! One rule, one source: the check decides whether a child row's values
//! reference an existing parent row for every declared relationship of
//! its table, and what a parent-row delete or key change does to the
//! rows referencing it. The Jet writer calls both before a byte is
//! written (SQLite's engine enforces its own foreign keys; these rules
//! give Jet the same visible outcome), and the write journal's preview
//! calls them so a batch containing a violation is refused before it
//! can apply.
//!
//! Semantics mirror SQL foreign keys: a `NULL` child value passes (the
//! relationship does not apply), and only the declared column pairs are
//! checked — composite keys beyond the first declared pair stay
//! unenforced (the documented §13(a) boundary, pinned with M137).

use std::collections::{BTreeMap, BTreeSet};

use crate::port::Relationship;
use crate::schema::{FieldValue, TableDef};

mod batch;

/// The parent tables a child table's writes must be checked against,
/// de-duplicated, in canonical (sorted) order.
pub fn parent_rows_needed(relationships: &[Relationship], child_table: &str) -> Vec<String> {
    let mut needed = BTreeSet::new();
    for relationship in relationships {
        if relationship.table.eq_ignore_ascii_case(child_table) {
            needed.insert(relationship.related_table.clone());
        }
    }
    needed.into_iter().collect()
}

/// The precise refusal reason when `values` orphans against a declared
/// relationship, or `None` when the row may write. `parents` carries the
/// referenced column's values — one entry per parent row, projected by
/// the caller from the parent table's definition — keyed by lower-cased
/// table name; a parent the caller did not materialize counts as absent
/// (nothing can reference it).
pub fn orphan_reason(
    relationships: &[Relationship],
    child: &TableDef,
    values: &[FieldValue],
    parents: &BTreeMap<String, Vec<Vec<FieldValue>>>,
) -> Option<String> {
    for relationship in relationships {
        if !relationship.table.eq_ignore_ascii_case(&child.name) {
            continue;
        }
        let Some(index) = child
            .fields
            .iter()
            .position(|field| field.name.eq_ignore_ascii_case(&relationship.column))
        else {
            continue;
        };
        let Some(value) = values.get(index) else {
            continue;
        };
        if value == &FieldValue::Null {
            continue;
        }
        let Some(rows) = parents.get(&relationship.related_table.to_lowercase()) else {
            return Some(orphan_text(relationship, value, child));
        };
        let referenced = rows
            .iter()
            .any(|row| row.first().is_some_and(|candidate| candidate == value));
        // A composite relationship is a group of column pairs over the
        // same two tables; each pair carries its own constraint row in
        // the catalog, so the per-pair check here is the declared
        // semantics (the M103 grouping pairs entries between the same
        // tables for navigation, not for enforcement).
        if !referenced {
            return Some(orphan_text(relationship, value, child));
        }
    }
    None
}

/// The precise, locatable refusal text (the port error detail and the
/// journal preview share it).
fn orphan_text(relationship: &Relationship, value: &FieldValue, child: &TableDef) -> String {
    format!(
        "write into {:?}: column {:?} = {} references {:?}.{:?} — no parent row carries that \
         value (roadmap §13(a))",
        child.name,
        relationship.column,
        datacraft_types::display_value_for(value, None),
        relationship.related_table,
        relationship.related_column,
    )
}

/// The rows of every table referencing one parent, projected to one
/// value per row, keyed by lower-cased child table (the projection the
/// outcome functions read).
pub(crate) type ChildRows = BTreeMap<String, Vec<Vec<FieldValue>>>;

/// The parent-side write decision (phase 107, step 107.1; roadmap
/// §13(b)): what a delete of — or a key change in — a parent row does
/// to the rows referencing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParentWriteOutcome {
    /// No child row binds to the affected key — the write is plain.
    Plain,
    /// Child rows bind and the relationship declares the cascade — the
    /// caller follows into the referencing rows.
    Cascade,
    /// Child rows bind without the cascade declaration — the write
    /// refuses with the locatable reason.
    Refused(String),
}

/// The decision for deleting one parent row: `children` carries the rows
/// of every table referencing `parent`, projected to one value per row
/// (the referencing column of the table's first declared pair), keyed by
/// lower-cased child table — the same projection convention as
/// [`orphan_reason`]'s parent map. A parent key of `NULL` binds nothing
/// (SQL FK semantics).
pub fn delete_outcome(
    relationships: &[Relationship],
    parent: &TableDef,
    parent_values: &[FieldValue],
    children: &BTreeMap<String, Vec<Vec<FieldValue>>>,
) -> ParentWriteOutcome {
    let mut outcome = ParentWriteOutcome::Plain;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for relationship in relationships {
        if !relationship
            .related_table
            .eq_ignore_ascii_case(&parent.name)
        {
            continue;
        }
        // Composite pairs beyond the first stay unenforced (the §13(a)
        // boundary): one projection per child table.
        if !seen.insert(relationship.table.to_lowercase()) {
            continue;
        }
        let Some(rows) = children.get(&relationship.table.to_lowercase()) else {
            continue;
        };
        let Some(position) = parent.fields.iter().position(|field| {
            field
                .name
                .eq_ignore_ascii_case(&relationship.related_column)
        }) else {
            continue;
        };
        let Some(key) = parent_values.get(position) else {
            continue;
        };
        if key == &FieldValue::Null {
            continue;
        }
        let bound = rows.iter().filter(|row| row.first() == Some(key)).count();
        if bound == 0 {
            continue;
        }
        if relationship.cascade_delete {
            outcome = ParentWriteOutcome::Cascade;
        } else {
            return ParentWriteOutcome::Refused(format!(
                "delete of {:?} row: {bound} row(s) of {:?} reference column {:?} = {} — declare \
                 cascade delete to remove them together (roadmap §13(b))",
                parent.name,
                relationship.table,
                relationship.column,
                datacraft_types::display_value_for(key, None),
            ));
        }
    }
    outcome
}

/// The decision for changing one parent row's values: a referenced key
/// that stays put binds nothing; a changed one binds the child rows
/// carrying the old value.
pub fn update_outcome(
    relationships: &[Relationship],
    parent: &TableDef,
    before: &[FieldValue],
    after: &[FieldValue],
    children: &BTreeMap<String, Vec<Vec<FieldValue>>>,
) -> ParentWriteOutcome {
    let mut outcome = ParentWriteOutcome::Plain;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for relationship in relationships {
        if !relationship
            .related_table
            .eq_ignore_ascii_case(&parent.name)
        {
            continue;
        }
        if !seen.insert(relationship.table.to_lowercase()) {
            continue;
        }
        let Some(rows) = children.get(&relationship.table.to_lowercase()) else {
            continue;
        };
        let Some(position) = parent.fields.iter().position(|field| {
            field
                .name
                .eq_ignore_ascii_case(&relationship.related_column)
        }) else {
            continue;
        };
        let (Some(old), Some(new)) = (before.get(position), after.get(position)) else {
            continue;
        };
        if old == new || old == &FieldValue::Null {
            continue;
        }
        let bound = rows.iter().filter(|row| row.first() == Some(old)).count();
        if bound == 0 {
            continue;
        }
        if relationship.cascade_update {
            outcome = ParentWriteOutcome::Cascade;
        } else {
            return ParentWriteOutcome::Refused(format!(
                "update of {:?} row: {:?} = {} is referenced by {bound} row(s) of {:?} (column \
                 {:?}) while the key changes to {} — declare cascade update to follow the change \
                 (roadmap §13(b))",
                parent.name,
                relationship.related_column,
                datacraft_types::display_value_for(old, None),
                relationship.table,
                relationship.column,
                datacraft_types::display_value_for(new, None),
            ));
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{FieldDef, FieldKind, NumericKind};

    fn orders() -> TableDef {
        TableDef::new(
            "Orders",
            vec![FieldDef::new(
                "CustomerId",
                FieldKind::Number(NumericKind::LongInteger),
            )],
        )
    }

    fn relationship() -> Relationship {
        Relationship {
            table: "Orders".to_owned(),
            column: "CustomerId".to_owned(),
            related_table: "Customers".to_owned(),
            related_column: "Id".to_owned(),
            cascade_delete: false,
            cascade_update: false,
        }
    }

    #[test]
    fn the_reason_names_child_column_parent_and_value() {
        let parents = BTreeMap::from([("customers".to_owned(), Vec::new())]);
        let reason = orphan_reason(
            &[relationship()],
            &orders(),
            &[FieldValue::Integer(99)],
            &parents,
        )
        .expect("the orphan refuses");
        assert!(reason.contains("Orders"), "{reason}");
        assert!(reason.contains("CustomerId"), "{reason}");
        assert!(reason.contains("99"), "{reason}");
        assert!(reason.contains("Customers"), "{reason}");
    }

    #[test]
    fn a_missing_child_column_is_skipped_rather_than_guessed() {
        // A dangling relationship (the column was dropped) never refuses.
        let parents = BTreeMap::new();
        assert!(orphan_reason(&[relationship()], &orders(), &[], &parents).is_none());
    }
}
