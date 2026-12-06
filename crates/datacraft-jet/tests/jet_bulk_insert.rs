//! Bulk row insertion (phase 140, step 140.4; item M162).
//!
//! The bulk path must produce the same file content as row-by-row inserts
//! and answer the exact `(page, slot)` pointer of every row (the bottom-up
//! index build consumes them), while writing each page once.

use datacraft_core::port::{DatabaseFormat, MaintenancePort};
use datacraft_jet::StorageValue;
use datacraft_jet::jet::data_page::DataPage;
use datacraft_jet::jet::tdef::flags;
use datacraft_jet::jet::{Jet4TableReader, Jet4Writer, JetColumn, JetTableDef, JetType};
use datacraft_jet::port_adapter::Jet4Port;

const PAGE_SIZE: usize = 4096;

fn fresh_writer(stem: &str) -> Jet4Writer {
    let path = std::env::temp_dir().join(format!(
        "datacraft-bulk-insert-{}-{stem}.mdb",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create the template");
    drop(port);
    let bytes = std::fs::read(&path).expect("read the fresh file");
    let _ = std::fs::remove_file(&path);
    Jet4Writer::new(bytes).expect("writer opens")
}

#[test]
fn bulk_insert_round_trips_every_row_and_answers_its_pointer() {
    let mut writer = fresh_writer("rows");
    let tdef = writer
        .create_table(
            "Bulk",
            &[
                JetColumn::new("Id", JetType::LongInt, 0x03, 0, 0, 4),
                JetColumn::new("Val", JetType::Text, 0x02, 1, 0, 20),
            ],
        )
        .expect("create table");
    let mut rows: Vec<Vec<StorageValue>> = (0..1_000)
        .map(|i| {
            vec![
                StorageValue::Int(i),
                StorageValue::Text(format!("value {i}")),
            ]
        })
        .collect();
    let pointers = writer
        .insert_rows_bulk(tdef, &mut rows)
        .expect("bulk insert");
    assert_eq!(pointers.len(), rows.len(), "one pointer per row");

    let file = writer.into_file();
    let reader = Jet4TableReader::new(file.clone()).expect("reader opens");
    let table = reader.read_table(tdef).expect("read back");
    assert_eq!(table.rows, rows, "the stored values equal the input");
    let def = JetTableDef::decode(&file, tdef).expect("tdef");
    assert_eq!(def.num_rows, 1_000, "the TDEF row counter counts the batch");

    let mut last_page = 0;
    for &(page, slot) in &pointers {
        assert!(page >= last_page, "pages are filled front to back");
        last_page = page;
        let start = page as usize * PAGE_SIZE;
        let decoded = DataPage::decode(&file[start..start + PAGE_SIZE]).expect("page decodes");
        assert_eq!(decoded.owner, tdef, "the page is owned by the table");
        assert!(slot < decoded.records.len(), "the slot exists on the page");
    }
}

#[test]
fn bulk_insert_assigns_and_advances_the_autonumber_seed() {
    let mut writer = fresh_writer("autonumber");
    let tdef = writer
        .create_table(
            "Ids",
            &[
                JetColumn::new("Id", JetType::LongInt, flags::AUTONUMBER, 0, 0, 4),
                JetColumn::new("Val", JetType::Text, 0x02, 1, 0, 20),
            ],
        )
        .expect("create table");
    let mut rows = vec![
        vec![StorageValue::Null, StorageValue::Text("a".into())],
        vec![StorageValue::Null, StorageValue::Text("b".into())],
        vec![StorageValue::Int(50), StorageValue::Text("c".into())],
        vec![StorageValue::Null, StorageValue::Text("d".into())],
    ];
    writer
        .insert_rows_bulk(tdef, &mut rows)
        .expect("bulk insert");
    assert_eq!(rows[0][0], StorageValue::Int(1));
    assert_eq!(rows[1][0], StorageValue::Int(2));
    assert_eq!(rows[2][0], StorageValue::Int(50));
    assert_eq!(rows[3][0], StorageValue::Int(51));

    let file = writer.into_file();
    let def = JetTableDef::decode(&file, tdef).expect("tdef");
    assert_eq!(def.autonumber, 51, "the seed names the last assigned value");
    let table = Jet4TableReader::new(file)
        .expect("reader opens")
        .read_table(tdef)
        .expect("read back");
    assert_eq!(table.rows, rows, "the assigned values are stored");
}
