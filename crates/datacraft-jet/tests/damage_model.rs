//! Damage-model matrix (phase 112, step 112.1; roadmap §10).
//!
//! Level 1 characterization: the mutations are deterministic byte recipes on
//! pinned pristine fixtures; these tests pin **today's** behaviour, not the
//! salvage policy (112.2 decides what is recovered and reported). D7 (broken
//! memo/LVAL chain) is deliberately absent until H62 bounds the chain walk —
//! the current resolver can loop forever on a zero-data self-reference.

mod damage_support;

use std::path::PathBuf;

use datacraft_core::port::*;
use datacraft_jet::jet::FileHeader;
use datacraft_jet::jet::index_pages::decode_leaf;
use datacraft_jet::jet::reader::Jet4TableReader;
use datacraft_jet::jet::tdef::JetTableDef;
use datacraft_jet::port_adapter::Jet4Port;

use damage_support::{
    JET3_PAGE, JET4_PAGE, ace_with_broken_catalog, ace_with_broken_tdef, jet3_truncated_cyclic,
    jet4_with_broken_directory, jet4_with_broken_leaf, jet4_with_map_bit_flip,
    jet4_with_unknown_page,
};

/// A private file the port can open (fixtures are immutable evidence).
fn scratch(bytes: &[u8], name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "datacraft-damage-model-{}-{name}",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("write scratch copy");
    path
}

#[test]
fn d1_header_damage_is_refused_without_guessing() {
    let truncated = Jet4TableReader::new(vec![0u8; 16]).expect_err("16 bytes cannot hold a header");
    assert!(
        truncated.to_string().contains("truncated"),
        "the header error names the truncation: {truncated}"
    );
    let mut flipped = vec![0u8; 0x18];
    flipped[..4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
    let error = Jet4TableReader::new(flipped).expect_err("flipped magic is refused");
    assert!(
        error.to_string().contains("magic bytes mismatch"),
        "the header error names the magic: {error}"
    );
}

#[test]
fn d2_a_page_boundary_truncation_is_silent_today() {
    let bytes = jet3_truncated_cyclic();
    assert_eq!(bytes.len(), 54 * JET3_PAGE, "the tail pages are gone");
    let header = FileHeader::decode(&bytes, bytes.len() as u64).expect("the header survives");
    assert_eq!(header.page_count, 54);
    // The reader accepts the shortened file: no error names the lost pages.
    Jet4TableReader::new(bytes).expect("today the shortened file still opens");
}

#[test]
fn d3_an_unknown_page_type_is_reported_by_the_health_scan() {
    let bytes = jet4_with_unknown_page();
    let path = scratch(&bytes, "d3.mdb");
    let mut port = Jet4Port::new();
    port.open(&path, None)
        .expect("catalog and data pages stay readable");
    let health = port.source_facts().health.expect("the page scan names it");
    assert!(
        health.contains("page 43"),
        "the finding names the page: {health}"
    );
    assert!(
        health.contains("0x7f"),
        "the finding names the byte: {health}"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn d6_one_broken_record_directory_stays_with_its_table() {
    let bytes = jet4_with_broken_directory();
    let reader = Jet4TableReader::new(bytes).expect("the header stays valid");
    let owner = reader
        .read_table(3)
        .expect_err("the damaged page carries the intended table");
    assert!(
        owner
            .to_string()
            .contains("not below the previous record end"),
        "the directory error is precise about the slot: {owner}"
    );
    let other = reader
        .read_table(4)
        .expect("a healthy table keeps its rows (damage stays local)");
    assert!(
        !other.rows.is_empty(),
        "the unrelated table still decodes its records"
    );
}

#[test]
fn d8_a_broken_leaf_bitmap_is_refused_precisely() {
    let bytes = jet4_with_broken_leaf();
    let leaf = &bytes[9 * JET4_PAGE..10 * JET4_PAGE];
    let error = decode_leaf(9, leaf).expect_err("the marked end exceeds the entry area");
    assert!(
        error.to_string().contains("page 9"),
        "the leaf error names the page: {error}"
    );
    assert!(
        error.to_string().contains("beyond the entry area"),
        "the leaf error names the defect: {error}"
    );
}

#[test]
fn d9_a_usage_map_bit_flip_is_invisible_today() {
    let pristine = std::fs::read(damage_support::fixture(damage_support::JET4_BASE))
        .expect("read the pristine base");
    let bytes = jet4_with_map_bit_flip();
    let offset = JET4_PAGE
        + (u16::from_le_bytes([bytes[JET4_PAGE + 0x0E], bytes[JET4_PAGE + 0x0F]]) & 0x1FFF)
            as usize
        + 5;
    assert_ne!(bytes[offset], pristine[offset], "the map bit is flipped");
    let path = scratch(&bytes, "d9.mdb");
    let mut port = Jet4Port::new();
    port.open(&path, None).expect("the file still opens");
    assert_eq!(
        port.source_facts().health,
        None,
        "no current check consults the usage map, so the defect stays invisible"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn d4_a_broken_catalog_directory_stays_with_the_catalog() {
    let bytes = ace_with_broken_catalog();
    let reader = Jet4TableReader::new(bytes).expect("the header stays valid");
    let error = reader
        .read_table(2)
        .expect_err("the catalog rows are damaged");
    assert!(
        error
            .to_string()
            .contains("not below the previous record end"),
        "the catalog error is precise about the slot: {error}"
    );
    let user = reader
        .read_table(3)
        .expect("a user table no longer walks the catalog's pages");
    assert!(
        !user.rows.is_empty(),
        "the unrelated table still decodes its records"
    );
}

#[test]
fn d5_a_broken_tdef_block_is_refused_precisely() {
    let bytes = ace_with_broken_tdef();
    let error = JetTableDef::decode(&bytes, 18).expect_err("tdef_len exceeds the page");
    assert!(
        error.to_string().contains("tdef_len"),
        "the TDEF error names the field: {error}"
    );
    assert!(
        error.to_string().contains("exceeds the chained block size"),
        "the TDEF error names the bound: {error}"
    );
}

#[test]
fn d10_a_tdef_chain_cycle_is_refused() {
    let bytes = jet3_truncated_cyclic();
    let error = JetTableDef::decode(&bytes, 2).expect_err("page 2 chains to itself");
    assert!(
        error.to_string().contains("revisits page 2"),
        "the cycle error names the repeated page: {error}"
    );
}
