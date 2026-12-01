//! Foreign-key follow resolution — the remaining edge branches (step
//! 87.1, item M103). The primary contract lives in `fk_nav.rs`; this file
//! pins the branches it leaves open: grouped reverse targets (a driver
//! that carries constraint names answers the referenced-by side through
//! the groups, not the pair fallback), the error renderings, and the
//! refusals for a target outside the loaded catalog, an unloaded source
//! column, a missing target column and column kinds the criteria dialect
//! cannot express at all.

use datacraft_core::fk_nav::{
    FkCriteriaError, FkDirection, FkFollowTarget, follow_criteria, follow_targets,
};
use datacraft_core::port::{Relationship, RelationshipGroup};
use datacraft_core::schema::{AutoKind, FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

fn long() -> FieldKind {
    FieldKind::Number(NumericKind::LongInteger)
}

fn field(name: &str, kind: FieldKind) -> FieldDef {
    FieldDef::new(name, kind)
}

/// Orders(customer_id) references Customers(id); Bikes(id) carries the
/// inferred anchor.
fn shop_tables() -> Vec<TableDef> {
    vec![
        TableDef::new(
            "Orders",
            vec![
                field("id", long()),
                field("customer_id", long()),
                field("note", FieldKind::Text { max_len: 50 }),
            ],
        ),
        TableDef::new("Customers", vec![field("id", long())]),
        TableDef::new("Bikes", vec![field("id", long())]),
    ]
}

fn target(table: &str, pairs: [(&str, &str); 1]) -> FkFollowTarget {
    FkFollowTarget {
        direction: FkDirection::Inferred,
        table: table.to_owned(),
        pairs: pairs
            .iter()
            .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
            .collect(),
    }
}

/// The referenced-by side through constraint groups: a group whose
/// *related* table is this one and whose parent column is this column
/// lists the child table, with the pairs swapped back into
/// (this column, child column) order.
#[test]
fn grouped_reverse_targets_swap_the_pairs_back_to_the_child_order() {
    let groups = vec![RelationshipGroup {
        name: Some("fk_customer".to_owned()),
        table: "Orders".to_owned(),
        related_table: "Customers".to_owned(),
        pairs: vec![("customer_id".to_owned(), "id".to_owned())],
        cascade_delete: false,
        cascade_update: false,
    }];
    let relationships = vec![Relationship {
        table: "Orders".to_owned(),
        column: "customer_id".to_owned(),
        related_table: "Customers".to_owned(),
        related_column: "id".to_owned(),
        cascade_delete: false,
        cascade_update: false,
    }];

    let targets = follow_targets(
        "Customers",
        "id",
        &relationships,
        Some(&groups),
        &shop_tables(),
    );

    assert_eq!(targets.len(), 1, "one referencing child: {targets:?}");
    assert_eq!(targets[0].direction, FkDirection::Reverse);
    assert_eq!(targets[0].table, "Orders", "the child is the target");
    assert_eq!(
        targets[0].pairs,
        vec![("id".to_owned(), "customer_id".to_owned())],
        "the reverse pair maps this column onto the child's column"
    );
}

/// A NULL key renders the documented sentence and names the empty
/// column — the message the follow affordance shows.
#[test]
fn the_null_key_error_names_the_empty_column() {
    let error = FkCriteriaError::NullKey {
        column: "customer_id".to_owned(),
    };
    let message = error.to_string();
    assert!(
        message.contains("customer_id"),
        "the column is named: {message}"
    );
    assert!(
        message.contains("has no record to follow"),
        "the refusal is explained: {message}"
    );
}

/// A follow target whose table is not part of the loaded catalog refuses
/// instead of guessing a filter.
#[test]
fn a_target_table_outside_the_catalog_is_refused() {
    let values = vec![("customer_id".to_owned(), Some(FieldValue::Integer(7)))];
    let error = follow_criteria(
        &target("Ghosts", [("customer_id", "id")]),
        &values,
        &shop_tables(),
    )
    .expect_err("the target table is not loaded");
    match error {
        FkCriteriaError::Unsupported { column, detail } => {
            assert_eq!(column, "Ghosts");
            assert!(detail.contains("not loaded"), "{detail}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// A key pair whose source column carries no value refuses precisely —
/// an unloaded column is not a NULL key.
#[test]
fn an_unloaded_source_column_is_refused() {
    let error = follow_criteria(
        &target("Customers", [("customer_id", "id")]),
        &[("other".to_owned(), Some(FieldValue::Integer(1)))],
        &shop_tables(),
    )
    .expect_err("the column value is not loaded");
    match error {
        FkCriteriaError::Unsupported { column, detail } => {
            assert_eq!(column, "customer_id");
            assert!(detail.contains("not loaded"), "{detail}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// A target column the target table does not carry refuses and names
/// both the table and the column.
#[test]
fn a_missing_target_column_is_refused() {
    let values = vec![("customer_id".to_owned(), Some(FieldValue::Integer(1)))];
    let error = follow_criteria(
        &target("Customers", [("customer_id", "ghost")]),
        &values,
        &shop_tables(),
    )
    .expect_err("the target column does not exist");
    match error {
        FkCriteriaError::Unsupported { column, detail } => {
            assert_eq!(column, "ghost");
            assert!(
                detail.contains("Customers") && detail.contains("ghost"),
                "the table and the column are named: {detail}"
            );
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// Column kinds the criteria dialect cannot express refuse by kind, not
/// by value: GUID/binary/complex columns and replication ids have no
/// exact literal form at all.
#[test]
fn criteria_refuse_column_kinds_without_an_exact_literal() {
    let tables = vec![TableDef::new(
        "Targets",
        vec![
            field("guid_id", FieldKind::Guid),
            field("replica_id", FieldKind::AutoNumber(AutoKind::ReplicationId)),
            field("complex_id", FieldKind::Complex),
        ],
    )];
    let values = vec![("key".to_owned(), Some(FieldValue::Text("abc".to_owned())))];

    for (column, expected) in [
        ("guid_id", "GUID"),
        ("replica_id", "replication-id"),
        ("complex_id", "Complex"),
    ] {
        let error = follow_criteria(&target("Targets", [("key", column)]), &values, &tables)
            .expect_err("the kind cannot be encoded");
        let message = error.to_string();
        assert!(
            message.to_lowercase().contains(&expected.to_lowercase()),
            "{column}: the kind is named: {message}"
        );
    }
}
