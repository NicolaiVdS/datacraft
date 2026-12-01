//! Jet 3 (Access 97) TDEF decode edges (phase 116 coverage, item H63).
//!
//! The main Jet3 contract lives in `jet3.rs`; this file drives the decoder's
//! located corruption branches (truncated buffer, truncated descriptor
//! fields, truncated names, truncated fixed fields) and pins the chained-TDEF
//! decode on the two committed Jet3 fixtures. Every crafted block is built
//! from documented layout facts (`docs/FORMAT-JET.md` "Jet 3 (Access 97)"):
//! 2048-byte pages, a 35-byte block header, 18-byte descriptors, 1-byte name
//! lengths.

use std::path::{Path, PathBuf};

use datacraft_jet::StorageError;
use datacraft_jet::jet::Jet4TableReader;
use datacraft_jet::jet::tdef::JetTableDef;

const PAGE: usize = 2048;
const HEADER: usize = 35;
const DESCRIPTOR: usize = 18;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

/// Jet3 file shell: signature, product string, version dword 0, and the
/// page-0 header region RC4-encrypted with the fixed key (the shape every
/// real file stores — step 16.2 / M5).
fn shell(pages: usize) -> Vec<u8> {
    let mut file = vec![0u8; PAGE * (pages + 1)];
    file[0..4].copy_from_slice(&[0x00, 0x01, 0x00, 0x00]);
    file[4..20].copy_from_slice(b"Standard Jet DB\0");
    file[0x14..0x18].copy_from_slice(&0u32.to_le_bytes());
    let region = &mut file[0x18..0x18 + datacraft_jet::jet::crypto::JET3_HEADER_REGION];
    datacraft_jet::jet::crypto::rc4(&datacraft_jet::jet::crypto::HEADER_RC4_KEY, region);
    file
}

/// Writes a raw TDEF block into `page` (the block's own `tdef_len` field is
/// the decoder's only length authority).
fn write_block(file: &mut [u8], page: usize, block: &[u8]) {
    let base = page * PAGE;
    file[base] = 0x02;
    file[base + 1] = 0x01;
    file[base + 2..base + 4].copy_from_slice(b"VC");
    file[base + 8..base + 8 + block.len()].copy_from_slice(block);
}

/// The 35-byte Jet3 block header announcing `tdef_len` bytes and
/// `num_cols` columns with no real-index stubs.
fn block_header(tdef_len: usize, num_cols: u16) -> Vec<u8> {
    let mut block = vec![0u8; HEADER];
    block[0..4].copy_from_slice(&(tdef_len as u32).to_le_bytes());
    block[12] = 0x4E; // user table
    block[13..15].copy_from_slice(&num_cols.to_le_bytes()); // max_cols
    block[15..17].copy_from_slice(&0u16.to_le_bytes()); // num_var_cols
    block[17..19].copy_from_slice(&num_cols.to_le_bytes()); // num_cols
    block[23..27].copy_from_slice(&0u32.to_le_bytes()); // num_real_idx
    block
}

/// One 18-byte descriptor: valid type byte (`0x04` = LongInt), fixed flag,
/// and 4-byte width.
fn descriptor() -> Vec<u8> {
    let mut bytes = vec![0u8; DESCRIPTOR];
    bytes[0] = 0x04; // JetType::LongInt
    bytes[13] = 0x01; // FIXED
    bytes[16..18].copy_from_slice(&4u16.to_le_bytes()); // col_len
    bytes
}

fn decode(file: &[u8], page: u32) -> Result<JetTableDef, StorageError> {
    JetTableDef::decode_tdef(file, page)
}

/// A buffer too short for the file header is refused before any block is
/// read — the decoder never guesses a page size.
#[test]
fn a_buffer_shorter_than_the_file_header_is_refused() {
    let error = decode(&[0u8; 8], 1).expect_err("8 bytes cannot hold a header");
    assert!(matches!(error, StorageError::Corrupt { .. }), "{error:?}");
    assert!(
        error.to_string().contains("truncated"),
        "the header error names the truncation: {error}"
    );
}

/// A descriptor cut inside its fixed fields is located by block offset.
#[test]
fn a_descriptor_truncated_before_its_flags_is_located() {
    let mut file = shell(1);
    let mut block = block_header(HEADER + 11, 1);
    block.extend_from_slice(&[0x04; 11]);
    write_block(&mut file, 1, &block);
    let error = decode(&file, 1).expect_err("the flags byte is missing");
    let detail = match error {
        StorageError::Corrupt { detail, .. } => detail,
        other => panic!("expected Corrupt, got {other:?}"),
    };
    assert!(detail.contains("truncated column flags"), "{detail}");
}

/// A block that ends exactly after its descriptors has no name-length byte:
/// the name section reports the truncation at that offset.
#[test]
fn a_block_ending_after_the_descriptors_lacks_a_name_length() {
    let mut file = shell(1);
    let mut block = block_header(HEADER + DESCRIPTOR, 1);
    block.extend_from_slice(&descriptor());
    write_block(&mut file, 1, &block);
    let error = decode(&file, 1).expect_err("the name length is missing");
    let detail = match error {
        StorageError::Corrupt { detail, .. } => detail,
        other => panic!("expected Corrupt, got {other:?}"),
    };
    assert!(detail.contains("truncated name length"), "{detail}");
}

/// A name length wider than the remaining block is refused, not clamped.
#[test]
fn a_name_length_past_the_block_is_located() {
    let mut file = shell(1);
    let mut block = block_header(HEADER + DESCRIPTOR + 3, 1);
    block.extend_from_slice(&descriptor());
    block.push(0x14); // announces 20 bytes
    block.extend_from_slice(b"AB"); // only two are present
    write_block(&mut file, 1, &block);
    let error = decode(&file, 1).expect_err("the name runs past the block");
    let detail = match error {
        StorageError::Corrupt { detail, .. } => detail,
        other => panic!("expected Corrupt, got {other:?}"),
    };
    assert!(detail.contains("truncated column name"), "{detail}");
}

/// A fixed u16 field cut before its width is located by name and offset
/// (`col_num` starts one byte after the type byte).
#[test]
fn a_fixed_field_truncated_before_its_width_is_located() {
    let mut file = shell(1);
    let mut block = block_header(HEADER + 1, 1);
    block.push(0x04); // valid type byte, descriptor ends here
    write_block(&mut file, 1, &block);
    let error = decode(&file, 1).expect_err("col_num is cut");
    let detail = match error {
        StorageError::Corrupt { detail, .. } => detail,
        other => panic!("expected Corrupt, got {other:?}"),
    };
    assert!(detail.contains("truncated col_num"), "{detail}");
    assert!(detail.contains("offset 36"), "{detail}");
}

/// The 1997 fixture's `Table2` spans two TDEF pages (34 chains to 44): the
/// concatenated block decodes all 89 user columns.
#[test]
fn the_1997_fixture_chained_tdef_decodes_every_column() {
    let bytes = std::fs::read(fixture("testV1997.mdb")).expect("fixture");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let page = table_page(&reader, "Table2");
    assert_eq!(page, 34, "the pinned fixture's TDEF head");
    let def = JetTableDef::decode(&bytes, page).expect("chained TDEF decodes");
    assert_eq!(def.columns.len(), 89, "every descriptor of both pages");
    assert_eq!(def.columns[0].name, "column1");
    assert_eq!(def.table_type, 0x4E);
    let data = reader
        .read_table(page)
        .expect("rows read through the chain");
    assert_eq!(data.schema.columns.len(), 89);
}

/// The second 1997 fixture carries a wider chained definition
/// (`MSP_PROJECTS`: 74 columns over pages 29 → 56).
#[test]
fn the_second_1997_fixture_chained_tdef_decodes() {
    let bytes = std::fs::read(fixture("test2V1997.mdb")).expect("fixture");
    let reader = Jet4TableReader::new(bytes.clone()).expect("reader");
    let page = table_page(&reader, "MSP_PROJECTS");
    assert_eq!(page, 29, "the pinned fixture's TDEF head");
    let def = JetTableDef::decode(&bytes, page).expect("chained TDEF decodes");
    assert_eq!(def.columns.len(), 74);
    assert_eq!(
        reader.read_table(page).expect("rows").schema.columns.len(),
        74
    );
}

/// TDEF page of a named table from the Jet3 catalog (names attach through
/// the `Id`/TDEF-page match).
fn table_page(reader: &Jet4TableReader, name: &str) -> u32 {
    reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == name)
        .and_then(|entry| entry.tdef_page)
        .unwrap_or_else(|| panic!("{name} has a TDEF page"))
}
