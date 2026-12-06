//! Edge contracts of the Jet relationship adapter (port_adapter/relationships.rs).
//!
//! `jet_relationships` covers the ordinary create/list/delete path. This
//! suite builds the shapes that path never produces: a database whose
//! `MSysRelationships` table was dropped (the lazy re-create branch), a
//! table with missing or unknown columns, and rows with NULL cells (the
//! text/grbit fallbacks). Every case is staged by rewriting a scratch copy
//! of a freshly created file — no committed fixture is touched.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, Relationship};
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind, TableDef};
use datacraft_jet::jet::{
    FileHeader, Jet4TableReader, Jet4Writer, JetColumn, JetTableDef, JetType,
};
use datacraft_jet::port_adapter::Jet4Port;
use datacraft_jet::types::StorageValue;

const MSYS: &str = "MSysRelationships";

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-jet-rel-edges-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn relationship(column: &str) -> Relationship {
    Relationship {
        table: "Orders".into(),
        column: column.into(),
        related_table: "Customers".into(),
        related_column: "id".into(),
        cascade_delete: false,
        cascade_update: false,
    }
}

fn text_column(name: &str, id: u16) -> JetColumn {
    JetColumn::new(name, JetType::Text, 0x12, id, 0, 510)
}

fn integer_column(name: &str, id: u16) -> JetColumn {
    JetColumn::new(name, JetType::LongInt, 0x13, id, 0, 4)
}

/// A fresh file with the two user tables (no rows, no relationships).
fn prepared(stem: &str) -> Scratch {
    let scratch = Scratch(scratch_path(stem));
    let mut port = Jet4Port::new();
    port.create_database(&scratch.0, DatabaseFormat::Jet4)
        .expect("create the scratch database");
    port.open(&scratch.0, None)
        .expect("open the scratch database");
    port.create_table(&TableDef::new(
        "Customers",
        vec![FieldDef::new(
            "id",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    ))
    .expect("customers");
    port.create_table(&TableDef::new(
        "Orders",
        vec![FieldDef::new(
            "customer_id",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    ))
    .expect("orders");
    scratch
}

fn msys_page(writer: &Jet4Writer) -> u32 {
    Jet4TableReader::new(writer.file().to_vec())
        .expect("reader")
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(MSYS))
        .and_then(|entry| entry.tdef_page)
        .expect("the template ships MSysRelationships")
}

fn rewrite(path: &std::path::Path, change: impl FnOnce(&mut Jet4Writer)) {
    let bytes = std::fs::read(path).expect("read the scratch file");
    let mut writer = Jet4Writer::new(bytes).expect("writer");
    change(&mut writer);
    std::fs::write(path, writer.into_file()).expect("write the scratch file");
}

fn drop_msys(path: &std::path::Path) {
    rewrite(path, |writer| {
        let page = msys_page(writer);
        writer.drop_table(page).expect("drop MSysRelationships");
    });
}

fn open(path: &std::path::Path) -> Jet4Port {
    let mut port = Jet4Port::new();
    port.open(path, None).expect("open the scratch database");
    port
}

#[test]
fn a_database_without_the_relationships_table_reads_empty_and_recreates_it() {
    let scratch = prepared("missing-table");
    drop_msys(&scratch.0);
    let mut port = open(&scratch.0);

    assert_eq!(
        port.relationship_groups(),
        Some(Vec::new()),
        "no table means no constraints, not unknown"
    );
    assert!(
        port.relationships().expect("list").is_empty(),
        "the missing table reads as no relationships"
    );
    let error = port
        .delete_relationship(&relationship("customer_id"))
        .expect_err("nothing to delete");
    assert!(
        error.to_string().contains("no MSysRelationships"),
        "{error}"
    );

    port.create_relationship(&relationship("customer_id"))
        .expect("the lazy re-create accepts the first relationship");
    assert_eq!(
        port.relationships()
            .expect("list after create")
            .iter()
            .map(|entry| entry.column.as_str())
            .collect::<Vec<_>>(),
        ["customer_id"]
    );

    let reopened = open(&scratch.0);
    assert_eq!(
        reopened.relationships().expect("list after reopen").len(),
        1,
        "the re-created table and its row survive reopen"
    );
}

/// A row with NULL cells exercises every text/`grbit` fallback: the list
/// drops it, the group walk skips it, and a later row with a NULL `grbit`
/// keeps its names but defaults both cascade flags to false.
#[test]
fn rows_with_null_cells_are_skipped_and_default_their_flags() {
    let scratch = prepared("null-cells");
    let path = scratch.0.clone();
    rewrite(&path, |writer| {
        let page = msys_page(writer);
        let def = JetTableDef::decode(writer.file(), page).expect("definition");
        let width = def.columns.len();
        writer
            .insert_row(page, &vec![StorageValue::Null; width])
            .expect("insert an all-NULL row");
        let mut values = vec![StorageValue::Null; width];
        let mut set = |name: &str, value: StorageValue| {
            let index = def
                .columns
                .iter()
                .position(|column| column.name.eq_ignore_ascii_case(name))
                .expect("column exists");
            values[index] = value;
        };
        set("szRelationship", StorageValue::Text("ghost_rel".into()));
        set("ccolumn", StorageValue::Int(1));
        set("icolumn", StorageValue::Int(1));
        set("szObject", StorageValue::Text("Orders".into()));
        set("szColumn", StorageValue::Text("ghost".into()));
        set("szReferencedObject", StorageValue::Text("Customers".into()));
        set("szReferencedColumn", StorageValue::Text("id".into()));
        // grbit stays NULL: both flags default to false.
        writer
            .insert_row(page, &values)
            .expect("insert the named row");
    });

    let mut port = open(&path);
    let listed = port.relationships().expect("list");
    assert_eq!(
        listed
            .iter()
            .map(|entry| entry.column.as_str())
            .collect::<Vec<_>>(),
        ["ghost"],
        "the all-NULL row is skipped"
    );
    assert!(!listed[0].cascade_delete && !listed[0].cascade_update);

    let groups = port.relationship_groups().expect("groups");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name.as_deref(), Some("ghost_rel"));
    assert_eq!(groups[0].pairs, [("ghost".to_owned(), "id".to_owned())]);
    assert!(!groups[0].cascade_delete && !groups[0].cascade_update);

    port.delete_relationship(&relationship("ghost"))
        .expect("the NULL row does not block the delete");
    assert!(
        port.relationships().expect("list after delete").is_empty(),
        "only the named row matched"
    );
}

#[test]
fn a_missing_relationship_column_is_reported_precisely() {
    let scratch = prepared("missing-column");
    let path = scratch.0.clone();
    rewrite(&path, |writer| {
        let page = msys_page(writer);
        writer.drop_table(page).expect("drop MSysRelationships");
        writer
            .create_system_table(
                MSYS,
                &[
                    text_column("szObject", 0),
                    text_column("szColumn", 1),
                    text_column("szReferencedObject", 2),
                ],
            )
            .expect("create a table without szReferencedColumn");
    });

    let mut port = open(&path);
    let listed = port.relationships().expect_err("the list refuses");
    assert!(
        listed.to_string().contains("szReferencedColumn"),
        "{listed}"
    );
    let deleted = port
        .delete_relationship(&relationship("customer_id"))
        .expect_err("the delete refuses");
    assert!(
        deleted.to_string().contains("szReferencedColumn"),
        "{deleted}"
    );
    assert_eq!(
        port.relationship_groups(),
        None,
        "the group inventory answers unknown, not empty"
    );
}

/// A table with an extra column still accepts rows: the unknown column is
/// written as NULL (`msys_row`'s fallback) and the extra cell is ignored on
/// the way back.
#[test]
fn an_unknown_relationship_column_lands_as_null() {
    let scratch = prepared("extra-column");
    let path = scratch.0.clone();
    rewrite(&path, |writer| {
        let page = msys_page(writer);
        writer.drop_table(page).expect("drop MSysRelationships");
        writer
            .create_system_table(
                MSYS,
                &[
                    text_column("szRelationship", 0),
                    integer_column("grbit", 1),
                    integer_column("ccolumn", 2),
                    integer_column("icolumn", 3),
                    text_column("szObject", 4),
                    text_column("szColumn", 5),
                    text_column("szReferencedObject", 6),
                    text_column("szReferencedColumn", 7),
                    text_column("szExtra", 8),
                ],
            )
            .expect("create a table with an extra column");
    });

    let mut port = open(&path);
    port.create_relationship(&relationship("customer_id"))
        .expect("the extra column does not block the insert");
    let listed = port.relationships().expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].column, "customer_id");

    let reopened = open(&path);
    assert_eq!(
        reopened.relationships().expect("list after reopen").len(),
        1,
        "the row survives with a NULL extra cell"
    );
}

/// A corrupt `MSysRelationships` definition does not block the open (the
/// catalog row is intact); the read answers a precise open failure instead
/// of silently reporting "no relationships".
#[test]
fn a_corrupt_relationship_definition_reports_a_read_failure() {
    let scratch = prepared("corrupt-msys");
    let path = scratch.0.clone();
    let bytes = std::fs::read(&path).expect("read the scratch file");
    let page = Jet4TableReader::new(bytes.clone())
        .expect("reader")
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(MSYS))
        .and_then(|entry| entry.tdef_page)
        .expect("the template ships MSysRelationships");
    let header = FileHeader::decode(&bytes, bytes.len() as u64).expect("header");
    let at = header.page_offset(page).expect("page offset") as usize;
    let mut broken = bytes;
    broken[at..at + header.page_size].fill(0xFF);
    // Keep the page type marker so the catalog still resolves the table;
    // everything the TDEF decoder needs is gone.
    broken[at] = datacraft_jet::jet::PAGE_TYPE_TDEF;
    std::fs::write(&path, broken).expect("write the scratch file");

    let port = open(&path);
    let error = port
        .relationships()
        .expect_err("the corrupt definition refuses to list");
    assert!(
        matches!(error, datacraft_core::port::PortError::OpenFailed { .. }),
        "the TDEF decode failure travels as a precise open failure: {error:?}"
    );
    assert_eq!(
        port.relationship_groups(),
        None,
        "the corrupt definition is unknown, not empty"
    );
}

#[test]
fn an_unopened_port_reports_no_relationship_inventory() {
    let port = Jet4Port::new();
    assert_eq!(
        port.relationship_groups(),
        None,
        "no database means unknown, not empty"
    );
}
