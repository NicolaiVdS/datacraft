//! Index narrowing for native-query sources (phase 139, step 139.2; item
//! M161).
//!
//! One `AND`-ed criterion can narrow a source table before execution: an
//! exact equality on a plain field maps to the port's index lookup. The
//! narrowed rows are still filtered by the expression engine, so a
//! mis-parse can only cost the optimization, never correctness — but the
//! parser is deliberately strict and answers `None` outside the exact
//! `<field> = <literal>` shape.

use crate::query_criteria::{Predicate, parse_predicate};
use crate::schema::{FieldValue, TableDef};

/// The plain field and value of an exact equality criterion, when the
/// criterion is `<field> = <literal>` (optionally table-qualified).
pub(crate) fn simple_equality(
    criteria: &str,
    table: &TableDef,
    table_name: &str,
) -> Option<(String, FieldValue)> {
    let (left, right) = criteria.split_once('=')?;
    let left = left.trim();
    // `<=`, `>=`, `<>` / `!=` are not equalities.
    if left.ends_with(['<', '>', '!']) || right.trim_start().starts_with('=') {
        return None;
    }
    let (qualifier, field_token) = match left.rsplit_once('.') {
        Some((qualifier, field)) => (Some(qualifier.trim().trim_matches(['[', ']'])), field),
        None => (None, left),
    };
    if let Some(qualifier) = qualifier
        && !qualifier.eq_ignore_ascii_case(table_name)
    {
        return None;
    }
    let field_name = field_token.trim().trim_matches(['[', ']']);
    let field = table
        .fields
        .iter()
        .find(|field| field.name.eq_ignore_ascii_case(field_name))?;
    let predicate = parse_predicate(&format!("={}", right.trim()), field_name, field).ok()?;
    match predicate {
        Predicate::Equal(value) => Some((field.name.clone(), value)),
        _ => None,
    }
}

/// The `WHERE` tail of a simple single-table `SELECT`, when one exists
/// (phase 139, step 139.2; item M161). Joins, subqueries and `OR` stay on
/// the full materialization path.
#[cfg(feature = "sql-engine")]
pub(crate) fn where_equality(sql: &str) -> Option<&str> {
    let lower = sql.to_lowercase();
    let at = lower.find(" where ")?;
    let tail = sql[at + " where ".len()..].trim().trim_end_matches(';');
    if lower.contains(" join ") || lower.contains(" union ") {
        return None;
    }
    if [" or ", " select "]
        .iter()
        .any(|needle| tail.to_lowercase().contains(needle))
    {
        return None;
    }
    Some(tail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{FieldDef, FieldKind, NumericKind};

    fn table() -> TableDef {
        TableDef::new(
            "People",
            vec![
                FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
                FieldDef::new("name", FieldKind::Text { max_len: 20 }),
            ],
        )
    }

    #[test]
    fn plain_and_qualified_equalities_are_recognized() {
        let table = table();
        assert_eq!(
            simple_equality("[id] = 17", &table, "People"),
            Some(("id".to_owned(), FieldValue::Integer(17)))
        );
        assert_eq!(
            simple_equality("[People].[id]=17", &table, "People"),
            Some(("id".to_owned(), FieldValue::Integer(17)))
        );
        assert_eq!(
            simple_equality("[name] = \"Ada\"", &table, "People"),
            Some(("name".to_owned(), FieldValue::Text("Ada".to_owned())))
        );
    }

    #[cfg(feature = "sql-engine")]
    #[test]
    fn only_simple_single_table_wheres_narrow() {
        assert_eq!(
            where_equality("SELECT * FROM a WHERE idx = 42;"),
            Some("idx = 42")
        );
        assert_eq!(
            where_equality("select * from a where a.idx = 42"),
            Some("a.idx = 42")
        );
        assert!(where_equality("SELECT * FROM a JOIN b ON a.id = b.id WHERE a.idx = 42").is_none());
        assert!(where_equality("SELECT * FROM a WHERE idx = 42 OR idx = 7").is_none());
        assert!(where_equality("SELECT * FROM a").is_none());
    }

    #[test]
    fn other_operators_and_foreign_tables_stay_on_the_scan_path() {
        let table = table();
        assert!(simple_equality("[id] > 17", &table, "People").is_none());
        assert!(simple_equality("[id] <= 17", &table, "People").is_none());
        assert!(simple_equality("[Orders].[id] = 17", &table, "People").is_none());
        assert!(simple_equality("[missing] = 17", &table, "People").is_none());
    }
}
