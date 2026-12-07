//! Record-source resolution for forms and reports (phase 150, step 150.3;
//! item M177).
//!
//! A record source resolves against tables first, then sidecar QBE
//! queries, then native saved queries. The resolved definition carries the
//! query's projected columns with the source field kinds, so the binding
//! whitelist, the designer palette and the runtime read the same schema.
//! Query-sourced records are read-only: every write to the source answers
//! a precise refusal instead of reaching the port.

use crate::core::Core;
use crate::port::RowRange;
use crate::schema::{FieldDef, FieldKind, TableDef};
use crate::state::DatabaseState;

/// Resolves `name` into a record-source definition.
pub(crate) fn definition(db: &DatabaseState, name: &str) -> Option<TableDef> {
    definition_from_parts(&db.tables, &db.queries, &db.native_queries, name)
}

/// Resolves `name` from borrowed catalog slices — the shape a caller can
/// pass while another part of the database is mutably borrowed.
pub(crate) fn definition_from_parts(
    tables: &[TableDef],
    queries: &[crate::qbe::QueryDef],
    native_queries: &[crate::port::NativeQuery],
    name: &str,
) -> Option<TableDef> {
    if let Some(table) = tables
        .iter()
        .find(|table| table.name.eq_ignore_ascii_case(name))
    {
        return Some(table.clone());
    }
    if let Some(query) = queries
        .iter()
        .find(|query| query.name.eq_ignore_ascii_case(name))
    {
        return Some(qbe_definition(tables, query));
    }
    native_queries
        .iter()
        .find(|query| query.name.eq_ignore_ascii_case(name))
        .map(|query| native_definition(tables, query))
}

/// Whether `name` is a query rather than a table (the read-only case).
pub(crate) fn is_query(db: &DatabaseState, name: &str) -> bool {
    if db
        .tables
        .iter()
        .any(|table| table.name.eq_ignore_ascii_case(name))
    {
        return false;
    }
    db.queries
        .iter()
        .any(|query| query.name.eq_ignore_ascii_case(name))
        || db
            .native_queries
            .iter()
            .any(|query| query.name.eq_ignore_ascii_case(name))
}

/// Every assignable record-source name: tables, sidecar queries and
/// native saved queries in their own orders.
pub(crate) fn names(db: &DatabaseState) -> Vec<String> {
    let mut names: Vec<String> = db.tables.iter().map(|table| table.name.clone()).collect();
    names.extend(db.queries.iter().map(|query| query.name.clone()));
    names.extend(db.native_queries.iter().map(|query| query.name.clone()));
    names
}

/// The QBE query's projected columns with their source kinds.
fn qbe_definition(tables: &[TableDef], query: &crate::qbe::QueryDef) -> TableDef {
    let source = tables
        .iter()
        .find(|table| table.name.eq_ignore_ascii_case(&query.table));
    let fields = query
        .fields
        .iter()
        .filter(|field| field.shown)
        .map(|field| {
            let kind = source
                .and_then(|table| {
                    table
                        .fields
                        .iter()
                        .find(|candidate| candidate.name.eq_ignore_ascii_case(&field.name))
                })
                .map_or(FieldKind::Text { max_len: 255 }, |source| source.kind);
            FieldDef::new(&field.name, kind)
        })
        .collect();
    TableDef::new(&query.name, fields)
}

/// The native query's declared columns; computed expressions keep the
/// text fallback because their result type is not in the decoded subset.
fn native_definition(tables: &[TableDef], query: &crate::port::NativeQuery) -> TableDef {
    let fields = query
        .columns
        .iter()
        .filter_map(|column| {
            let name = column.field.clone().or_else(|| column.expression.clone())?;
            let kind = column
                .table
                .as_deref()
                .and_then(|table| {
                    tables
                        .iter()
                        .find(|candidate| candidate.name.eq_ignore_ascii_case(table))
                })
                .and_then(|table| {
                    table
                        .fields
                        .iter()
                        .find(|candidate| candidate.name.eq_ignore_ascii_case(&name))
                })
                .map_or(FieldKind::Text { max_len: 255 }, |source| source.kind);
            Some(FieldDef::new(name, kind))
        })
        .collect();
    TableDef::new(&query.name, fields)
}

impl Core {
    /// The record-source definition behind `name` (table, QBE query or
    /// native query); `None` for an unknown name.
    pub fn record_source_definition(&self, name: &str) -> Option<TableDef> {
        definition(self.state.database.as_ref()?, name)
    }

    /// Every assignable record-source name (designer palette ordering).
    pub fn record_source_names(&self) -> Vec<String> {
        self.state.database.as_ref().map(names).unwrap_or_default()
    }

    /// Whether `name` resolves to a query (the read-only case).
    pub fn record_source_read_only(&self, name: &str) -> bool {
        self.state
            .database
            .as_ref()
            .is_some_and(|db| is_query(db, name))
    }

    /// The rows behind a record source: the port rows of a table, or the
    /// query engine's result for a query.
    pub fn record_source_rows(
        &self,
        name: &str,
    ) -> Result<Vec<Vec<crate::schema::FieldValue>>, String> {
        let Some(db) = self.state.database.as_ref() else {
            return Err("no database is open".to_owned());
        };
        if let Some(table) = db
            .tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(name))
        {
            return self
                .port
                .read_rows(
                    &table.name,
                    RowRange {
                        start: 0,
                        len: usize::MAX,
                    },
                )
                .map_err(|error| error.to_string());
        }
        if is_query(db, name) {
            return self.run_query(name).map(|result| result.rows);
        }
        Err(format!("record source {name:?} not found"))
    }

    /// The precise write refusal for a query-sourced record, if `name` is
    /// one; `None` for a table or an unknown name.
    pub(crate) fn query_source_refusal(&self, name: &str) -> Option<String> {
        let db = self.state.database.as_ref()?;
        is_query(db, name).then(|| {
            format!(
                "the record source {name:?} is a query — query-sourced forms and reports are \
                 read-only; edit the underlying table"
            )
        })
    }
}
