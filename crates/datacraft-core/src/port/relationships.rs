//! The referential-integrity vocabulary (step 32.3, item M16; phase 107,
//! step 107.1, roadmap §13(b)): one relationship between two tables and
//! the composite grouping of the constraint view.
//!
//! The cascade flags (phase 107, step 107.1) map one-to-one onto the
//! backends' declaration mechanisms: Jet's `MSysRelationships` `grbit`
//! bits and SQLite's `ON DELETE CASCADE` / `ON UPDATE CASCADE` clauses.

use serde::{Deserialize, Serialize};

/// One referential-integrity relationship between two tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relationship {
    /// Table holding the referencing column.
    pub table: String,
    /// Referencing column.
    pub column: String,
    /// Referenced (one-side) table.
    pub related_table: String,
    /// Referenced column.
    pub related_column: String,
    /// Deleting a parent row also deletes the referencing child rows
    /// (Jet `grbit` bit `0x1000`, SQLite `ON DELETE CASCADE`).
    #[serde(default)]
    pub cascade_delete: bool,
    /// Changing a referenced parent key follows into the child rows
    /// (Jet `grbit` bit `0x0100`, SQLite `ON UPDATE CASCADE`).
    #[serde(default)]
    pub cascade_update: bool,
}

impl Relationship {
    /// Identity of the constraint — the four name pairs, independent of
    /// the cascade flags. A duplicate check must compare this, never
    /// full equality: a flag difference would otherwise stack a second
    /// constraint on the same column pair.
    pub fn same_constraint(&self, other: &Relationship) -> bool {
        self.table.eq_ignore_ascii_case(&other.table)
            && self.column.eq_ignore_ascii_case(&other.column)
            && self
                .related_table
                .eq_ignore_ascii_case(&other.related_table)
            && self
                .related_column
                .eq_ignore_ascii_case(&other.related_column)
    }
}

/// Composite grouping of declared relationships (step 87.1, item M103):
/// one entry per constraint — a composite key lists more than one column
/// pair. Jet reports the `MSysRelationships` constraint name, SQLite the
/// `foreign_key_list` constraint id; a driver without constraint names
/// answers `None` from [`CatalogPort::relationship_groups`](super::CatalogPort::relationship_groups) and
/// the follow resolution pairs entries between the same two tables
/// instead (documented boundary, pinned in the fk_nav suite).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipGroup {
    /// Constraint name when the source carries one.
    pub name: Option<String>,
    /// Table holding the referencing columns (child).
    pub table: String,
    /// Referenced (one-side) table (parent).
    pub related_table: String,
    /// Column pairs in key order: (child column, parent column).
    pub pairs: Vec<(String, String)>,
    /// The constraint's cascade-delete declaration (all pairs of one
    /// constraint carry the same declaration).
    #[serde(default)]
    pub cascade_delete: bool,
    /// The constraint's cascade-update declaration.
    #[serde(default)]
    pub cascade_update: bool,
}
