//! The port-level read/write contract, exercised by the real write-capable
//! drivers (step 31.1, item M21): whatever holds for one shipped driver must
//! hold for every other — the successor of the Phase-2 `engine_boundary`
//! suite, which asserted the same rules against the retired in-memory
//! reference backend.
//!
//! The assertions here pin the window semantics of `read_rows` (shared
//! `window_slice`), the unknown-table naming and the arity rejection on
//! **both** Jet4 and SQLite. Sequential batch semantics and update/delete
//! out-of-range errors are pinned per driver (`jet_row_writes`,
//! `sqlite_row_writes`); the error-display precision lives beside its type
//! (`src/error.rs`, `core::port::PortError` arms).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::{DatabaseFormat, PortError, RowRange, StoragePort};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::port_adapter::Jet4Port;
use datacraft_sqlite::SqlitePort;

/// Unique scratch path per test process and call.
fn scratch_path(stem: &str, extension: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-port-contract-{}-{n}-{stem}.{extension}",
        std::process::id()
    ))
}

/// Removes its file when the test ends, whatever the outcome.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The three-column reference table shared by every driver below.
fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("Id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Name", FieldKind::Text { max_len: 60 }),
            FieldDef::new("Active", FieldKind::Boolean { tri_state: true }),
        ],
    )
}

/// The reference rows: the fixed `Id` and the variable `Name` columns each
/// carry a NULL. The tri-state Boolean NULL is deliberately absent — the Jet
/// writer cannot encode it yet (M24: a Bool column's value *is* its null-mask
/// bit, so a NULL answers a precise `Unsupported`); SQLite accepts it, and a
/// shared contract must not assert what one shipped driver cannot store.
fn customers_rows() -> Vec<Vec<FieldValue>> {
    vec![
        vec![
            FieldValue::Integer(1),
            FieldValue::Text("Ada".into()),
            FieldValue::Boolean(true),
        ],
        vec![
            FieldValue::Null,
            FieldValue::Null,
            FieldValue::Boolean(false),
        ],
        vec![
            FieldValue::Integer(3),
            FieldValue::Text("Grace".into()),
            FieldValue::Boolean(false),
        ],
    ]
}

/// One seeded driver session (fresh database, `Customers` with three rows).
struct Driver {
    name: &'static str,
    port: Box<dyn StoragePort>,
    _file: Scratch,
}

impl Driver {
    /// Jet4: create → open → seed through the real port.
    fn jet() -> Self {
        let _file = Scratch(scratch_path("jet", "mdb"));
        let mut port = Jet4Port::new();
        port.create_database(&_file.0, DatabaseFormat::Jet4)
            .expect("create the Jet4 scratch file");
        port.open(&_file.0, None)
            .expect("open the Jet4 scratch file");
        Self::seed("jet", Box::new(port), _file)
    }

    /// SQLite: create → open → seed through the real port.
    fn sqlite() -> Self {
        let _file = Scratch(scratch_path("sqlite", "sqlite"));
        let mut port = SqlitePort::new();
        port.create_database(&_file.0, DatabaseFormat::Sqlite)
            .expect("create the SQLite scratch file");
        port.open(&_file.0, None)
            .expect("open the SQLite scratch file");
        Self::seed("sqlite", Box::new(port), _file)
    }

    fn seed(name: &'static str, mut port: Box<dyn StoragePort>, file: Scratch) -> Self {
        port.create_table(&customers())
            .expect("create the reference table");
        for row in customers_rows() {
            port.insert_row("Customers", &row)
                .expect("insert a reference row");
        }
        Self {
            name,
            port,
            _file: file,
        }
    }

    fn read(&self, range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        self.port.read_rows("Customers", range)
    }
}

/// Both shipped write-capable drivers expose the identical read contract.
fn contract_drivers() -> Vec<Driver> {
    vec![Driver::jet(), Driver::sqlite()]
}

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
    for mut driver in contract_drivers() {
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
