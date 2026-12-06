//! Salvage reader contract (phase 112, step 112.2; roadmap §10).
//!
//! The corpus from 112.1 is the evidence for page-local findings: the
//! ordinary open of `jet4LostPages.mdb` fails on the first broken record
//! directory, while a salvage run still locates every damaged page, recovers
//! the readable rows, and never changes the source.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::salvage::PageKind;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_jet::jet::reader::Jet4TableReader;
use datacraft_jet::jet::{FileHeader, PAGE_TYPE_DATA};
use datacraft_jet::port_adapter::Jet4Port;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

/// A unique scratch path (the salvage target must not exist).
fn scratch(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-salvage-{}-{n}-{name}",
        std::process::id()
    ))
}

fn salvage(source: &Path, target: Option<&Path>) -> datacraft_core::salvage::SalvageReport {
    let mut port = Jet4Port::new();
    port.salvage(source, target)
        .unwrap_or_else(|error| panic!("salvage {source:?}: {error}"))
}

#[test]
fn a_report_only_run_locates_every_damaged_page_and_leaves_the_source_alone() {
    let source = fixture("damage/jet4LostPages.mdb");
    let before = std::fs::read(&source).expect("read the corpus");
    let report = salvage(&source, None);
    let after = std::fs::read(&source).expect("read the corpus again");
    assert_eq!(before, after, "the salvage run never changes the source");

    assert_eq!(report.format, DatabaseFormat::Jet4);
    assert_eq!(report.target, None);
    assert_eq!(report.pages_scanned, 44, "43 base pages plus D3's page");
    let pages: Vec<u32> = report.findings.iter().map(|finding| finding.page).collect();
    assert!(pages.contains(&43), "D3's unknown page: {pages:?}");
    assert!(pages.contains(&15), "D6's broken directory: {pages:?}");
    assert!(pages.contains(&9), "D8's broken leaf: {pages:?}");
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == PageKind::Unknown && finding.page == 43)
    );
    let names: Vec<&str> = report
        .tables
        .iter()
        .map(|table| table.name.as_str())
        .collect();
    assert!(
        names.contains(&"Table1"),
        "catalog names survive: {names:?}"
    );
    assert!(
        report.findings.iter().any(|finding| finding.page == 15
            && finding.reason.contains("not below the previous record end")),
        "the lost rows are located at their page: {:?}",
        report.findings
    );
}

#[test]
fn a_damaged_data_page_loses_only_its_own_rows() {
    let source = scratch("generated.mdb");
    let total = 700usize;
    let mut port = Jet4Port::new();
    port.create_database(&source, DatabaseFormat::Jet4)
        .expect("create");
    port.open(&source, None).expect("open");
    port.create_table(&TableDef::new(
        "Items",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 20 }),
        ],
    ))
    .expect("table");
    for row in 0..total {
        port.insert_row(
            "Items",
            &[
                FieldValue::Integer(row as i64),
                FieldValue::Text(format!("row {row}")),
            ],
        )
        .expect("row");
    }
    port.close();

    // Break the last data page's record directory (same defect as D6).
    let mut bytes = std::fs::read(&source).expect("read the generated file");
    let page_size = FileHeader::decode(&bytes, bytes.len() as u64)
        .expect("header")
        .page_size;
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let tdef_page = reader
        .scan_tdef_pages()
        .into_iter()
        .find(|page| {
            datacraft_jet::jet::JetTableDef::decode(&bytes, *page)
                .map(|def| def.table_type == 0x4E)
                .unwrap_or(false)
        })
        .expect("user TDEF");
    let broken = (1..bytes.len() / page_size)
        .rfind(|page| {
            bytes[page * page_size] == PAGE_TYPE_DATA
                && u32::from_le_bytes(
                    bytes[page * page_size + 4..page * page_size + 8]
                        .try_into()
                        .expect("4 bytes"),
                ) == tdef_page
        })
        .expect("a data page");
    bytes[broken * page_size + 0x0E + 2] = 0xFF;
    bytes[broken * page_size + 0x0E + 3] = 0x3F;
    std::fs::write(&source, &bytes).expect("write the damaged file");

    let report = salvage(&source, None);
    let table = report
        .tables
        .iter()
        .find(|table| table.name == "Items")
        .expect("the table is recovered");
    assert!(
        table.recovered_rows > 0 && table.recovered_rows < total,
        "readable pages keep their rows: {} of {total}",
        table.recovered_rows
    );
    assert!(table.damaged_pages.contains(&(broken as u32)));

    let target = scratch("rescued.mdb");
    let written = salvage(&source, Some(&target));
    let mut fresh = Jet4Port::new();
    fresh.open(&target, None).expect("the rescued file opens");
    let rows = fresh
        .read_rows(
            "Items",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("read the rescued rows");
    assert_eq!(rows.len(), written.recovered_rows);
    assert_eq!(rows.len(), table.recovered_rows, "same recovery both runs");
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row[0], FieldValue::Integer(index as i64));
    }
    let _ = std::fs::remove_file(&source);
    let _ = std::fs::remove_file(&target);
}

#[test]
fn the_ace_corpus_reports_the_catalog_and_tdef_defects() {
    let report = salvage(&fixture("damage/aceLostCatalogEntry.accdb"), None);
    assert_eq!(report.format, DatabaseFormat::Ace);
    let pages: Vec<u32> = report.findings.iter().map(|finding| finding.page).collect();
    assert!(pages.contains(&17), "D4's catalog directory: {pages:?}");
    assert!(pages.contains(&18), "D5's TDEF block: {pages:?}");
    assert!(
        !report.tables.is_empty(),
        "the readable tables are still recovered"
    );
}

#[test]
fn the_jet3_corpus_reports_the_cycle_and_refuses_to_write() {
    let source = fixture("damage/truncatedCyclic.mdb");
    let report = salvage(&source, None);
    assert_eq!(report.format, DatabaseFormat::Jet3);
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.page == 2 && finding.kind == PageKind::TableDefinition),
        "D10's cycle is located at page 2: {:?}",
        report.findings
    );
    let target = scratch("rescued.mdb");
    let mut port = Jet4Port::new();
    let error = port
        .salvage(&source, Some(&target))
        .expect_err("the Jet3 writer does not exist");
    assert!(error.to_string().contains("Jet3"), "{error}");
    assert!(!target.exists(), "no file is created on refusal");
}

#[test]
fn two_runs_produce_identical_bytes() {
    let source = fixture("damage/jet4LostPages.mdb");
    let first = scratch("first.mdb");
    let second = scratch("second.mdb");
    salvage(&source, Some(&first));
    salvage(&source, Some(&second));
    assert_eq!(
        std::fs::read(&first).expect("first"),
        std::fs::read(&second).expect("second"),
        "identical input bytes produce identical rescued bytes"
    );
    let _ = std::fs::remove_file(&first);
    let _ = std::fs::remove_file(&second);
}
