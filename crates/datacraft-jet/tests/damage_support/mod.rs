//! Deterministic damage builders for the phase-112 corpus (step 112.1).
//!
//! Every mutation is the exact byte recipe documented in
//! `tools/fixture-build/damage.ps1` and `docs/FIXTURE-SOURCES.md`
//! ("Damage-model corpus"): a pure edit on a pinned pristine base fixture,
//! no Access, no third-party reader or writer, no timestamps touched. The
//! committed files under `fixtures/damage/` must equal these builders byte
//! for byte (`tests/damage_fixtures.rs`).
//!
//! The module is shared by two test binaries; each uses a different subset,
//! so dead-code analysis is suppressed for the unused builders on purpose.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Pinned Jet4 base (43 pages).
pub const JET4_BASE: &str = "queryTestV2000.mdb";
/// Pinned ACE base (109 pages).
pub const ACE_BASE: &str = "testV2010.accdb";
/// Pinned Jet3 base (58 pages of 2048 bytes).
pub const JET3_BASE: &str = "testV1997.mdb";
/// Raw owner field of long-value pages (`"LVAL"` bytes).
pub const LVAL_OWNER: u32 = 0x4C56_414C;
/// Page size of Jet4/ACE files.
pub const JET4_PAGE: usize = 4096;
/// Page size of Jet3 files.
pub const JET3_PAGE: usize = 2048;

/// Absolute path of a pinned fixture.
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

fn read_base(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).unwrap_or_else(|error| panic!("read base fixture {name}: {error}"))
}

fn page_type(bytes: &[u8], page: usize, page_size: usize) -> u8 {
    bytes[page * page_size]
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("2 bytes"))
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("4 bytes"))
}

fn set_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn set_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// A data page that stores user rows (owner is a user TDEF, not the catalog,
/// not page 0/1, not an LVAL page) and carries at least three rows.
fn first_user_data_page(bytes: &[u8], pages: usize) -> Option<usize> {
    (1..pages).find(|page| {
        let at = page * JET4_PAGE;
        page_type(bytes, *page, JET4_PAGE) == 0x01
            && !matches!(u32_at(bytes, at + 4), 0 | 1 | 2 | LVAL_OWNER)
            && u16_at(bytes, at + 0x0C) >= 3
    })
}

/// The first index leaf that does not belong to the catalog (page 2).
fn first_non_catalog_leaf(bytes: &[u8], pages: usize) -> Option<usize> {
    (1..pages).find(|page| {
        page_type(bytes, *page, JET4_PAGE) == 0x04 && u32_at(bytes, page * JET4_PAGE + 4) != 2
    })
}

/// The catalog's data page (owner 2) carrying at least three rows.
fn catalog_data_page(bytes: &[u8], pages: usize) -> Option<usize> {
    (1..pages).find(|page| {
        let at = page * JET4_PAGE;
        page_type(bytes, *page, JET4_PAGE) == 0x01
            && u32_at(bytes, at + 4) == 2
            && u16_at(bytes, at + 0x0C) >= 3
    })
}

/// The first user TDEF page beyond the catalog pages 2..5 that owns at
/// least one data page.
fn first_user_tdef_with_data(bytes: &[u8], pages: usize) -> Option<usize> {
    (6..pages).find(|page| {
        page_type(bytes, *page, JET4_PAGE) == 0x02
            && (1..pages).any(|other| {
                page_type(bytes, other, JET4_PAGE) == 0x01
                    && u32_at(bytes, other * JET4_PAGE + 4) as usize == *page
            })
    })
}

/// D3 alone: append a page carrying a type byte outside the observed set.
pub fn jet4_with_unknown_page() -> Vec<u8> {
    let mut bytes = read_base(JET4_BASE);
    let pages = bytes.len() / JET4_PAGE;
    bytes.extend(std::iter::repeat_n(0u8, JET4_PAGE));
    bytes[pages * JET4_PAGE] = 0x7F;
    bytes
}

/// D6 alone: make the second record offset of a user data page point beyond
/// the page, so the directory ordering check fails.
pub fn jet4_with_broken_directory() -> Vec<u8> {
    let mut bytes = read_base(JET4_BASE);
    let pages = bytes.len() / JET4_PAGE;
    let data = first_user_data_page(&bytes, pages).expect("user data page");
    set_u16(&mut bytes, data * JET4_PAGE + 0x0E + 2, 0x3FFF);
    bytes
}

/// D8 alone: mark an entry end beyond the entry area in a non-catalog leaf.
pub fn jet4_with_broken_leaf() -> Vec<u8> {
    let mut bytes = read_base(JET4_BASE);
    let pages = bytes.len() / JET4_PAGE;
    let leaf = first_non_catalog_leaf(&bytes, pages).expect("non-catalog leaf");
    bytes[leaf * JET4_PAGE + 0x1DF] = 0x80;
    bytes
}

/// D9 alone: flip page 0's allocation bit in the global usage map (page 1,
/// slot 0: [type 0x00][start_page u32][bitmap]; set = free/absent).
pub fn jet4_with_map_bit_flip() -> Vec<u8> {
    let mut bytes = read_base(JET4_BASE);
    let map_at = JET4_PAGE;
    let start = (u16_at(&bytes, map_at + 0x0E) & 0x1FFF) as usize;
    assert_eq!(bytes[map_at + start], 0x00, "page 1 slot 0 is the map row");
    bytes[map_at + start + 5] ^= 0x01;
    bytes
}

/// D4 alone: break the catalog's record directory (owner 2).
pub fn ace_with_broken_catalog() -> Vec<u8> {
    let mut bytes = read_base(ACE_BASE);
    let pages = bytes.len() / JET4_PAGE;
    let catalog = catalog_data_page(&bytes, pages).expect("catalog data page");
    set_u16(&mut bytes, catalog * JET4_PAGE + 0x0E + 2, 0x3FFF);
    bytes
}

/// D5 alone: break a user table's TDEF block.
pub fn ace_with_broken_tdef() -> Vec<u8> {
    let mut bytes = read_base(ACE_BASE);
    let pages = bytes.len() / JET4_PAGE;
    let tdef = first_user_tdef_with_data(&bytes, pages).expect("user TDEF page");
    set_u32(&mut bytes, tdef * JET4_PAGE + 8, u32::MAX);
    bytes
}

/// Jet4 corpus (`jet4LostPages.mdb`): D3 unknown page type, D6 broken
/// record directory, D8 broken leaf bitmap, D9 inconsistent usage map.
pub fn jet4_lost_pages() -> Vec<u8> {
    let mut bytes = jet4_with_unknown_page();
    let pages = bytes.len() / JET4_PAGE - 1;
    let data = first_user_data_page(&bytes, pages).expect("user data page");
    set_u16(&mut bytes, data * JET4_PAGE + 0x0E + 2, 0x3FFF);
    let leaf = first_non_catalog_leaf(&bytes, pages).expect("non-catalog leaf");
    bytes[leaf * JET4_PAGE + 0x1DF] = 0x80;
    let map_at = JET4_PAGE;
    let start = (u16_at(&bytes, map_at + 0x0E) & 0x1FFF) as usize;
    assert_eq!(bytes[map_at + start], 0x00, "page 1 slot 0 is the map row");
    bytes[map_at + start + 5] ^= 0x01;
    bytes
}

/// ACE corpus (`aceLostCatalogEntry.accdb`): D4 broken catalog row
/// directory and D5 broken TDEF block.
pub fn ace_lost_catalog() -> Vec<u8> {
    let mut bytes = ace_with_broken_catalog();
    let pages = bytes.len() / JET4_PAGE;
    let tdef = first_user_tdef_with_data(&bytes, pages).expect("user TDEF page");
    set_u32(&mut bytes, tdef * JET4_PAGE + 8, u32::MAX);
    bytes
}

/// Jet3 corpus (`truncatedCyclic.mdb`): D2 tail truncation to 54 of 58
/// pages and D10 a TDEF chain pointer that names its own page.
pub fn jet3_truncated_cyclic() -> Vec<u8> {
    let mut bytes = read_base(JET3_BASE);
    bytes.truncate(54 * JET3_PAGE);
    set_u32(&mut bytes, 2 * JET3_PAGE + 4, 2);
    bytes
}
