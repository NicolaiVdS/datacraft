//! Datasheet equality filters through the physical index (phase 139, step
//! 139.2; item M161): the display order must equal the ordinary view
//! order while the candidates come from the index lookup.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::port::RowRange;
use datacraft_core::port::*;
use datacraft_core::qbe::SortOrder;
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, NumericKind, TableDef,
};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-datasheet-index-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn table() -> TableDef {
    TableDef::new(
        "People",
        vec![
            FieldDef {
                name: "id".into(),
                kind: FieldKind::Number(NumericKind::LongInteger),
                properties: FieldProperties {
                    indexed: IndexMode::NoDuplicates,
                    ..FieldProperties::default()
                },
            },
            FieldDef {
                name: "name".into(),
                kind: FieldKind::Text { max_len: 20 },
                properties: FieldProperties {
                    indexed: IndexMode::DuplicatesOk,
                    ..FieldProperties::default()
                },
            },
        ],
    )
}

fn opened() -> (Core, Scratch) {
    let path = scratch_path("create");
    let scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create Jet4");
    port.open(&path, None).expect("open");
    port.create_table(&table()).expect("create table");
    for i in 0..40 {
        port.insert_row(
            "People",
            &[
                FieldValue::Integer(i),
                FieldValue::Text(format!("name{}", i % 4)),
            ],
        )
        .expect("insert");
    }
    drop(port);
    let mut core = Core::new(Box::new(Jet4Port::new()));
    core.dispatch(Command::OpenDatabase {
        path,
        password: None,
        source: None,
    });
    (core, scratch)
}

fn order_with(
    core: &Core,
    criteria: &str,
    sort: Option<(&str, SortOrder)>,
) -> (Vec<usize>, Vec<usize>) {
    let definition = core.table_definition("People").expect("table").clone();
    let rows = core
        .read_rows(
            "People",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("rows");
    let mut filters = BTreeMap::new();
    filters.insert("id".to_owned(), criteria.to_owned());
    let values = BTreeMap::new();
    let indexed = core
        .datasheet_order(&definition, &rows, sort, &filters, &values)
        .expect("indexed order");
    let scanned =
        datacraft_core::table_view::view_order(&definition, &rows, sort, &filters, &values)
            .expect("scan order");
    (indexed, scanned)
}

#[test]
fn an_equality_filter_matches_the_scan_order() {
    let (core, _scratch) = opened();
    let (indexed, scanned) = order_with(&core, "=17", None);
    assert_eq!(indexed, scanned);
    assert_eq!(indexed, vec![17]);
}

#[test]
fn a_sorted_equality_filter_matches_the_scan_order() {
    let (core, _scratch) = opened();
    let (indexed, scanned) = order_with(&core, "=17", Some(("id", SortOrder::Descending)));
    assert_eq!(indexed, scanned);
    assert_eq!(indexed, vec![17]);
}

#[test]
fn a_non_equality_filter_stays_on_the_scan_path() {
    let (core, _scratch) = opened();
    let (indexed, scanned) = order_with(&core, ">17", None);
    assert_eq!(indexed, scanned);
    assert_eq!(indexed.len(), 22);
}
