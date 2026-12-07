//! QBE-to-SQL renderer (phase 150, step 150.4; item M179).

use datacraft_query::qbe::{QbeField, QueryDef, SortOrder};
use datacraft_query::qbe_sql::{QbeSqlDialect, render};
use datacraft_types::{FieldDef, FieldKind, NumericKind, TableDef};

fn orders() -> TableDef {
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("item", FieldKind::Text { max_len: 40 }),
        ],
    )
}

fn field(name: &str, shown: bool, sort: SortOrder, criteria: &[&str]) -> QbeField {
    QbeField {
        name: name.into(),
        shown,
        sort,
        criteria: criteria.iter().map(|c| (*c).to_owned()).collect(),
    }
}

#[test]
fn a_query_renders_projection_criteria_and_sort() {
    let query = QueryDef {
        name: "Big".into(),
        table: "Orders".into(),
        fields: vec![
            field("id", true, SortOrder::Descending, &["> 1"]),
            field("item", true, SortOrder::None, &[]),
        ],
    };
    let sql = render(&query, &orders(), QbeSqlDialect::Shadow).expect("renders");
    assert_eq!(
        sql,
        "SELECT \"id\", \"item\" FROM \"Orders\" WHERE (\"id\" > 1) ORDER BY \"id\" DESC"
    );
    assert_eq!(QbeSqlDialect::Shadow.label(), "shadow SQL");
    assert_eq!(QbeSqlDialect::Native.label(), "SQLite (native)");
}

#[test]
fn hostile_identifiers_stay_quoted() {
    let table = TableDef::new(
        "we\"ird table",
        vec![FieldDef::new("a b", FieldKind::Text { max_len: 5 })],
    );
    let query = QueryDef {
        name: "Q".into(),
        table: "we\"ird table".into(),
        fields: vec![field("a b", true, SortOrder::None, &["x"])],
    };
    let sql = render(&query, &table, QbeSqlDialect::Native).expect("renders");
    assert!(sql.contains("\"we\"\"ird table\""), "{sql}");
    assert!(sql.contains("\"a b\""), "{sql}");
    assert!(sql.contains("'x'"), "{sql}");
}

#[test]
fn or_groups_and_currency_differ_per_dialect() {
    let table = TableDef::new(
        "Money",
        vec![
            FieldDef::new("amount", FieldKind::Currency),
            FieldDef::new("note", FieldKind::Text { max_len: 10 }),
        ],
    );
    let query = QueryDef {
        name: "M".into(),
        table: "Money".into(),
        fields: vec![
            field("amount", true, SortOrder::None, &["= 1.23", "= 4.56"]),
            field("note", true, SortOrder::None, &[]),
        ],
    };
    let shadow = render(&query, &table, QbeSqlDialect::Shadow).expect("shadow");
    assert!(shadow.contains("1.23"), "{shadow}");
    assert!(shadow.contains(" OR "), "{shadow}");
    let native = render(&query, &table, QbeSqlDialect::Native).expect("native");
    assert!(native.contains("12300"), "{native}");
}

#[test]
fn unexpressible_queries_refuse_precisely() {
    let query = QueryDef {
        name: "Q".into(),
        table: "Orders".into(),
        fields: vec![field("item", true, SortOrder::None, &["Like \"#12\""])],
    };
    let error = render(&query, &orders(), QbeSqlDialect::Shadow).expect_err("# pattern");
    assert!(error.contains('#'), "{error}");

    let unknown = QueryDef {
        name: "Q".into(),
        table: "Orders".into(),
        fields: vec![field("missing", true, SortOrder::None, &[])],
    };
    let error = render(&unknown, &orders(), QbeSqlDialect::Shadow).expect_err("unknown field");
    assert!(error.contains("missing"), "{error}");
}
