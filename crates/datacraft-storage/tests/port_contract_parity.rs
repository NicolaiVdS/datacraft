//! The write-parity contract pins (phase 107, step 107.1; phase 108,
//! step 108.3): cascades (§13(b)) and the stage-2 field/index writes
//! (roadmap §19) answer the same input with the same visible outcome on
//! both shipped write-capable drivers, over the shared
//! `tests/common` harness.

mod common;

use common::{Driver, contract_drivers};

use datacraft_core::port::RowRange;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

// --- cascade parity (phase 107, step 107.1; roadmap §13(b)) --------------

/// Seeds the referencing `Orders` table, one child row referencing the
/// parent key `1`, and the relationship with the given cascade flags.
fn with_child(driver: &mut Driver, cascade_delete: bool, cascade_update: bool) -> &mut Driver {
    driver
        .port
        .create_table(&TableDef::new(
            "Orders",
            vec![FieldDef::new(
                "CustomerId",
                FieldKind::Number(NumericKind::LongInteger),
            )],
        ))
        .expect("create the child table");
    driver
        .port
        .create_relationship(&datacraft_core::port::Relationship {
            table: "Orders".to_owned(),
            column: "CustomerId".to_owned(),
            related_table: "Customers".to_owned(),
            related_column: "Id".to_owned(),
            cascade_delete,
            cascade_update,
        })
        .expect("declare the relationship");
    driver
        .port
        .insert_row("Orders", &[FieldValue::Integer(1)])
        .expect("seed the child row");
    driver
}

#[test]
fn a_parent_delete_with_children_refuses_on_both_drivers_without_the_flag() {
    for mut driver in contract_drivers() {
        with_child(&mut driver, false, false);
        driver
            .port
            .delete_row("Customers", 0)
            .expect_err("both drivers refuse the orphaning delete");
        let parent = driver.read(RowRange { start: 0, len: 10 }).expect("read");
        assert_eq!(
            parent[0][0],
            FieldValue::Integer(1),
            "{}: the parent row survived",
            driver.name
        );
        let children = driver
            .port
            .read_rows("Orders", RowRange { start: 0, len: 10 })
            .expect("read the child table");
        assert_eq!(
            children.len(),
            1,
            "{}: the child row survived: {children:?}",
            driver.name
        );
    }
}

#[test]
fn a_cascading_delete_removes_children_on_both_drivers() {
    for mut driver in contract_drivers() {
        with_child(&mut driver, true, false);
        driver
            .port
            .delete_row("Customers", 0)
            .expect("both drivers cascade the delete");
        let children = driver
            .port
            .read_rows("Orders", RowRange { start: 0, len: 10 })
            .expect("read the child table");
        assert!(
            children.is_empty(),
            "{}: the child rows followed the parent: {children:?}",
            driver.name
        );
    }
}

#[test]
fn a_cascading_key_update_follows_on_both_drivers() {
    for mut driver in contract_drivers() {
        with_child(&mut driver, false, true);
        driver
            .port
            .update_row(
                "Customers",
                0,
                &[
                    FieldValue::Integer(9),
                    FieldValue::Text("Ada".into()),
                    FieldValue::Boolean(true),
                ],
            )
            .expect("both drivers cascade the key change");
        let children = driver
            .port
            .read_rows("Orders", RowRange { start: 0, len: 10 })
            .expect("read the child table");
        assert_eq!(
            children[0][0],
            FieldValue::Integer(9),
            "{}: the child key followed the parent: {children:?}",
            driver.name
        );
    }
}

#[test]
fn a_parent_key_change_with_children_refuses_on_both_drivers_without_the_flag() {
    for mut driver in contract_drivers() {
        with_child(&mut driver, false, false);
        driver
            .port
            .update_row(
                "Customers",
                0,
                &[
                    FieldValue::Integer(9),
                    FieldValue::Text("Ada".into()),
                    FieldValue::Boolean(true),
                ],
            )
            .expect_err("both drivers refuse the orphaning key change");
        let children = driver
            .port
            .read_rows("Orders", RowRange { start: 0, len: 10 })
            .expect("read the child table");
        assert_eq!(
            children[0][0],
            FieldValue::Integer(1),
            "{}: the child key stayed: {children:?}",
            driver.name
        );
    }
}

// --- write parity stage 2 (phase 108, step 108.3; roadmap §19) -----------

/// The stage-2 write capabilities are honest on both writable drivers:
/// field alterations, table renames and atomic batches all report Yes,
/// and the matching port calls answer.
#[test]
fn the_stage_two_write_capabilities_are_honest_on_both_drivers() {
    for driver in contract_drivers() {
        let caps = driver.port.capabilities();
        assert!(
            caps.alter_table,
            "{}: field alterations are supported",
            driver.name
        );
        assert!(
            caps.rename_table,
            "{}: table renames are supported",
            driver.name
        );
        assert!(
            caps.atomic_batch,
            "{}: batches apply in one transaction/session",
            driver.name
        );
    }
}

/// ADD COLUMN and RENAME COLUMN answer with the same visible outcome on
/// both backends: the schema grows/renames in place and the seeded rows
/// survive, reading Null in the appended column.
#[test]
fn an_add_field_and_a_rename_field_answer_identically_on_both_drivers() {
    for mut driver in contract_drivers() {
        driver
            .port
            .alter_table(
                "Customers",
                datacraft_core::port::SchemaChange::AddField {
                    field: FieldDef::new("note", FieldKind::Text { max_len: 30 }),
                },
            )
            .expect("both drivers add the field natively");
        let rows = driver.read(RowRange { start: 0, len: 10 }).expect("read");
        assert_eq!(
            rows.iter().filter(|row| row.len() == 4).count(),
            3,
            "{}: every row carries the appended column",
            driver.name
        );
        driver
            .port
            .alter_table(
                "Customers",
                datacraft_core::port::SchemaChange::RenameField {
                    field: "note".to_owned(),
                    new_name: "remark".to_owned(),
                },
            )
            .expect("both drivers rename the field in place");
        let tables = driver.port.tables();
        let def = tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case("Customers"))
            .expect("the renamed table");
        assert!(
            def.fields.iter().any(|f| f.name == "remark"),
            "{}: the rename reached the schema: {def:?}",
            driver.name
        );
    }
}

/// An index-only property change enforces uniqueness on both backends —
/// the Jet writer's physical index pages and SQLite's native DDL answer
/// the same input with the same outcome (§ same input → same visible
/// outcome) — and removing the index releases the rule again.
#[test]
fn an_index_only_property_change_enforces_uniqueness_on_both_drivers() {
    use datacraft_core::port::SchemaChange;
    use datacraft_core::schema::{FieldProperties, IndexMode};
    for mut driver in contract_drivers() {
        driver
            .port
            .alter_table(
                "Customers",
                SchemaChange::SetFieldProperties {
                    field: "Name".to_owned(),
                    properties: FieldProperties {
                        indexed: IndexMode::NoDuplicates,
                        ..FieldProperties::default()
                    },
                },
            )
            .expect("both drivers create the unique index");
        let duplicate = driver
            .port
            .update_row(
                "Customers",
                2,
                &[
                    FieldValue::Integer(3),
                    FieldValue::Text("Ada".into()),
                    FieldValue::Boolean(true),
                ],
            )
            .expect_err("the duplicate value violates the index on every driver");
        assert!(
            !duplicate.to_string().is_empty(),
            "{}: the refusal carries a reason",
            driver.name
        );
        driver
            .port
            .alter_table(
                "Customers",
                SchemaChange::SetFieldProperties {
                    field: "Name".to_owned(),
                    properties: FieldProperties {
                        indexed: IndexMode::None,
                        ..FieldProperties::default()
                    },
                },
            )
            .expect("both drivers drop the index");
        driver
            .port
            .update_row(
                "Customers",
                2,
                &[
                    FieldValue::Integer(3),
                    FieldValue::Text("Ada".into()),
                    FieldValue::Boolean(true),
                ],
            )
            .expect("the released rule allows the value again");
    }
}
