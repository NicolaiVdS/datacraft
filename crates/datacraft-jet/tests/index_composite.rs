//! Leading-column lookups over a composite physical index (phase 149, step
//! 149.2; item H68).
//!
//! The port cannot create a multi-column index yet (the domain schema has
//! one `IndexMode` per field), but engine-written files carry them — the
//! catalog's `ParentIdName` is the everyday case. This test widens a created
//! single-column physical index into `(a, b)` by patching its block, so the
//! writer emits real composite entries and the read path is pinned against
//! the full scan.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::schema::{FieldValue, IndexMode};
use datacraft_jet::jet::create::create_jet4_file;
use datacraft_jet::jet::index_pages::physical_indexes;
use datacraft_jet::jet::{Jet4TableReader, Jet4Writer, JetColumn, JetTableDef, JetType};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-composite-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A fresh file whose one column `a` is indexed, then widened into the
/// composite `(a, b)` by naming `b` in the physical block's second slot.
fn composite_file() -> (Scratch, PathBuf) {
    let path = scratch("build");
    let _ = std::fs::remove_file(&path);
    create_jet4_file(&path, 46_000.0).expect("fresh file");
    let bytes = std::fs::read(&path).expect("readable");
    let mut writer = Jet4Writer::new(bytes).expect("writer");
    let mut a = JetColumn::new("a", JetType::LongInt, 0x03, 0, 0, 4);
    a.indexed = IndexMode::NoDuplicates;
    let b = JetColumn::new("b", JetType::LongInt, 0x03, 1, 0, 4);
    let tdef = writer
        .create_table("Pairs", &[a, b])
        .expect("create the table");

    let header = Jet4TableReader::new(writer.file().to_vec())
        .expect("reader")
        .header()
        .clone();
    let def = JetTableDef::decode(writer.file(), tdef).expect("decode the TDEF");
    let section = header.page_offset(tdef).expect("offset") as usize + 8 + def.index_section_at;
    let mut bytes = writer.into_file();
    // Physical block slot 1: the second key column plus its ascending flag.
    bytes[section + 7..section + 9].copy_from_slice(&1u16.to_le_bytes());
    bytes[section + 9] = 1;
    std::fs::write(&path, &bytes).expect("write the patched file");
    (Scratch(path.clone()), path)
}

fn open() -> (Jet4Port, Scratch) {
    let (scratch, path) = composite_file();
    let mut port = Jet4Port::new();
    port.open(&path, None).expect("open the patched file");
    port.insert_row("Pairs", &[FieldValue::Integer(10), FieldValue::Integer(1)])
        .expect("insert 10/1");
    port.insert_row("Pairs", &[FieldValue::Integer(20), FieldValue::Integer(2)])
        .expect("insert 20/2");
    port.insert_row("Pairs", &[FieldValue::Integer(30), FieldValue::Integer(3)])
        .expect("insert 30/3");
    (port, scratch)
}

#[test]
fn the_patched_index_is_composite() {
    let (scratch, path) = composite_file();
    let bytes = std::fs::read(&path).expect("readable");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let entry = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == "Pairs")
        .expect("table");
    let def = JetTableDef::decode(&bytes, entry.tdef_page.expect("tdef")).expect("decode");
    let indexes = physical_indexes(&def).expect("physical indexes");
    assert_eq!(indexes.len(), 1);
    assert_eq!(indexes[0].columns, vec![0, 1], "(a, b)");
    drop(scratch);
}

#[test]
fn leading_column_equality_matches_the_full_scan() {
    let (port, _scratch) = open();
    let rows = port
        .read_rows(
            "Pairs",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("all rows");
    for (position, key) in [10_i64, 20, 30].into_iter().enumerate() {
        let value = FieldValue::Integer(key);
        let lookup = port
            .lookup_index("Pairs", "a", &value)
            .expect("lookup")
            .expect("the composite index leads with a");
        assert_eq!(lookup, vec![position], "a = {key}");
        let matching = port
            .read_matching_rows("Pairs", "a", &value)
            .expect("lookup")
            .expect("the composite index leads with a");
        assert_eq!(matching.len(), 1, "a = {key}");
        assert_eq!(matching[0][0], value);
        assert_eq!(matching[0], rows[position], "a = {key}");
    }
    let missing = port
        .lookup_index("Pairs", "a", &FieldValue::Integer(99))
        .expect("lookup")
        .expect("the index applies");
    assert!(missing.is_empty(), "no row carries a = 99");
}

#[test]
fn a_column_that_does_not_lead_the_index_still_scans() {
    let (port, _scratch) = open();
    let lookup = port
        .lookup_index("Pairs", "b", &FieldValue::Integer(2))
        .expect("lookup");
    assert!(
        lookup.is_none(),
        "b is only the second key component; the caller scans"
    );
}
