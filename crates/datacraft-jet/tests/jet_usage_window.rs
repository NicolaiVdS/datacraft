//! Usage-map window growth (phase 140, step 140.1; item H65).
//!
//! A table's page bitmaps grow with its page count. Several rows sharing
//! one 4 KB usage page eventually stop fitting, so a grown map row moves
//! onto its own usage page and the TDEF dword follows it. The old page
//! keeps its (now stale) rows, so every earlier `(page, row)` reference
//! stays decodable.

use datacraft_core::port::{DatabaseFormat, MaintenancePort};
use datacraft_jet::jet::data_page::DataPage;
use datacraft_jet::jet::{Jet4Writer, JetColumn, JetType};
use datacraft_jet::port_adapter::Jet4Port;

const PAGE_SIZE: usize = 4096;

fn page(bytes: &[u8], page_no: u32) -> &[u8] {
    let start = page_no as usize * PAGE_SIZE;
    &bytes[start..start + PAGE_SIZE]
}

#[test]
fn a_grown_map_row_moves_onto_its_own_usage_page() {
    let path =
        std::env::temp_dir().join(format!("datacraft-usage-window-{}.mdb", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create the template");
    drop(port);
    let bytes = std::fs::read(&path).expect("read the fresh file");
    let _ = std::fs::remove_file(&path);

    let mut writer = Jet4Writer::new(bytes).expect("writer opens");
    let tdef = writer
        .create_table(
            "Wide",
            &[JetColumn::new("Id", JetType::LongInt, 0x03, 0, 0, 4)],
        )
        .expect("create table");
    let (shared, map) = writer.table_used_map(tdef).expect("used map");
    assert_eq!(
        map.bitmap.len(),
        64,
        "a fresh table starts with the 512-page window"
    );

    // 4 200 pages push the bitmap past the 4 KB page's single-row budget.
    const PAGES: u32 = 4_200;
    for _ in 0..PAGES {
        writer.allocate_page(tdef).expect("allocate");
    }

    let (moved, map) = writer.table_used_map(tdef).expect("used map after growth");
    assert_eq!(moved.row, 0, "the row keeps its slot index");
    assert_ne!(
        moved.page, shared.page,
        "the grown row moved off the shared usage page"
    );
    assert_eq!(
        map.marked_pages().count(),
        PAGES as usize,
        "the moved row still carries every allocated page"
    );

    let file = writer.into_file();
    let old = DataPage::decode(page(&file, shared.page)).expect("the old page still decodes");
    assert_eq!(
        old.records.len(),
        2,
        "the old usage page keeps its stale used and live free rows"
    );
    let fresh = DataPage::decode(page(&file, moved.page)).expect("the new page decodes");
    assert_eq!(fresh.owner, 0, "usage-map rows live in pages owned by 0");
    assert_eq!(fresh.records.len(), 1, "the grown row owns the page");
}

/// A table past the one-page bitmap ceiling keeps a sliding window instead
/// of failing (phase 145, item M165): the used map shifts and still marks
/// the latest page.
#[test]
fn a_map_row_past_one_page_shifts_its_window() {
    let path = std::env::temp_dir().join(format!(
        "datacraft-usage-window-shift-{}.mdb",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create the template");
    drop(port);
    let bytes = std::fs::read(&path).expect("read the fresh file");
    let _ = std::fs::remove_file(&path);
    let mut writer = Jet4Writer::new(bytes).expect("writer opens");
    let tdef = writer
        .create_table(
            "Wide",
            &[JetColumn::new("Id", JetType::LongInt, 0x03, 0, 0, 4)],
        )
        .expect("create table");
    let mut last = 0;
    for _ in 0..33_000 {
        last = writer.allocate_page(tdef).expect("allocate");
    }
    let (_, map) = writer.table_used_map(tdef).expect("used map");
    assert!(
        map.start_page > 0,
        "the window shifted past the single-page ceiling"
    );
    assert!(map.covers(last), "the window reaches the last page");
    assert!(map.owns(last), "the last allocation stays marked");
    assert!(
        map.bitmap.len() <= 4_075,
        "the row fits one 4 KB page: {} bytes",
        map.bitmap.len()
    );

    // A table created after the window shifted must still get a written
    // usage page (the 2.6M compact failure, item H66): its first insert
    // reads the used map through the TDEF ref.
    let mut column = JetColumn::new("Id", JetType::LongInt, 0x03, 0, 0, 4);
    column.indexed = datacraft_core::schema::IndexMode::NoDuplicates;
    let late = writer.create_table("Late", &[column]).expect("late table");
    writer
        .insert_row(late, &[datacraft_jet::StorageValue::Int(1)])
        .expect("late insert reads the usage page");
}
