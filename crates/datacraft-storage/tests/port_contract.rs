//! The port-level read/write contract, exercised by the real write-capable
//! drivers (step 31.1, item M21): whatever holds for one shipped driver must
//! hold for every other — the successor of the Phase-2 `engine_boundary`
//! suite, which asserted the same rules against the retired in-memory
//! reference backend. The cascade and stage-2 write-parity pins live in
//! `port_contract_parity.rs` over the same harness (`tests/common`).
//!
//! The assertions here pin the window semantics of `read_rows` (shared
//! `window_slice`), the unknown-table naming and the arity rejection on
//! **both** Jet4 and SQLite. Sequential batch semantics and update/delete
//! out-of-range errors are pinned per driver (`jet_row_writes`,
//! `sqlite_row_writes`); the error-display precision lives beside its type
//! (`src/error.rs`, `core::port::PortError` arms).

mod common;

use common::contract_drivers;

use datacraft_core::port::{PortError, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

#[test]
fn both_drivers_read_identical_windows_with_nulls() {
    for driver in contract_drivers() {
        let rows = driver
            .read(RowRange { start: 1, len: 2 })
            .unwrap_or_else(|e| panic!("{}: read window: {e}", driver.name));
        assert_eq!(rows.len(), 2, "{}: window length", driver.name);
        assert_eq!(
            rows[0][1],
            FieldValue::Null,
            "{}: null passes through",
            driver.name
        );
        assert_eq!(
            rows[1][1],
            FieldValue::Text("Grace".into()),
            "{}: text passes through",
            driver.name
        );
        let all = driver
            .read(RowRange { start: 0, len: 10 })
            .unwrap_or_else(|e| panic!("{}: full read: {e}", driver.name));
        assert_eq!(
            all.len(),
            3,
            "{}: oversized window clamps to the count",
            driver.name
        );
    }
}

#[test]
fn a_window_starting_at_row_count_is_empty_on_both_drivers() {
    for driver in contract_drivers() {
        let rows = driver
            .read(RowRange { start: 3, len: 5 })
            .unwrap_or_else(|e| panic!("{}: tail window: {e}", driver.name));
        assert!(rows.is_empty(), "{}: tail window is empty", driver.name);
    }
}

#[test]
fn a_window_beyond_row_count_is_a_precise_error_on_both_drivers() {
    for driver in contract_drivers() {
        let error = driver
            .read(RowRange { start: 5, len: 2 })
            .expect_err(&format!(
                "{}: a window beyond the count must fail",
                driver.name
            ));
        assert!(
            matches!(
                &error,
                PortError::OutOfRange { table, start, len, row_count }
                    if table == "Customers" && *start == 5 && *len == 2 && *row_count == 3
            ),
            "{}: unexpected error: {error:?}",
            driver.name
        );
    }
}

#[test]
fn reads_from_an_unknown_table_name_the_table_on_both_drivers() {
    for driver in contract_drivers() {
        let error = driver
            .port
            .read_rows("Missing", RowRange { start: 0, len: 1 })
            .expect_err("unknown tables must fail");
        assert!(
            matches!(&error, PortError::TableNotFound(t) if t == "Missing"),
            "{}: unexpected error: {error:?}",
            driver.name
        );
        assert!(
            error.to_string().contains("Missing"),
            "{}: the display names the table: {}",
            driver.name,
            error
        );
    }
}

#[test]
fn wrong_arity_inserts_are_rejected_on_both_drivers() {
    for mut driver in contract_drivers() {
        let error = driver
            .port
            .insert_row("Customers", &[FieldValue::Integer(9)])
            .expect_err("wrong arity must fail");
        let detail = error.to_string();
        assert!(
            detail.contains("1") && detail.contains("3"),
            "{}: the error names both counts: {detail}",
            driver.name
        );
    }
}

/// Referential write parity (phase 104, step 104.2; item M137; roadmap
/// §13(a)): an orphan child insert refuses on **both** shipped drivers —
/// SQLite through its enforced foreign key, Jet through the writer's
/// declared-relationship check — and a referenced value writes on both.
/// The visible outcome is identical; the reason text stays driver-shaped
/// (both name the refused constraint class).
#[test]
fn an_orphan_child_insert_is_refused_on_both_drivers() {
    for mut driver in contract_drivers() {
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
                cascade_delete: false,
                cascade_update: false,
            })
            .expect("declare the relationship");

        let orphan = driver
            .port
            .insert_row("Orders", &[FieldValue::Integer(99)])
            .expect_err("an orphan insert must fail on every driver");
        assert!(
            !orphan.to_string().is_empty(),
            "{}: the refusal carries a reason",
            driver.name
        );
        let rows = driver
            .port
            .read_rows("Orders", RowRange { start: 0, len: 10 })
            .expect("read the child table");
        assert!(
            rows.is_empty(),
            "{}: the orphan never wrote: {rows:?}",
            driver.name
        );

        driver
            .port
            .insert_row("Orders", &[FieldValue::Integer(1)])
            .expect("a referenced value writes on every driver");
    }
}
