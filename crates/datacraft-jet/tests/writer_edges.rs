//! Writer-boundary refusals (phase 116 coverage, item H63).
//!
//! `writer.rs` keeps its page/map helpers crate-private on purpose; these
//! tests drive the *reported* public boundary instead: a damaged TDEF chain
//! must be refused before any write session exists, and the TDEF's own
//! `used_pages` block head must answer precisely when it cannot be trusted.
//! Everything runs on private copies or in-memory bytes — the fixtures stay
//! immutable evidence.

use std::path::{Path, PathBuf};

use datacraft_core::port::PortError;
use datacraft_core::port::*;
use datacraft_jet::jet::Jet4TableReader;
use datacraft_jet::jet::writer::Jet4Writer;
use datacraft_jet::port_adapter::Jet4Port;

const PAGE: usize = 4096;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name)
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "datacraft-jet-writer-edges-{}-{name}",
        std::process::id()
    ))
}

/// The `Table2` TDEF head of the pinned Jet4 fixture (89 columns, chain
/// 30 → 708 — the widest definition the fixture carries).
fn table2_page(bytes: &[u8]) -> u32 {
    Jet4TableReader::new(bytes.to_vec())
        .expect("fixture parses")
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name == "Table2")
        .and_then(|entry| entry.tdef_page)
        .expect("Table2 has a TDEF page")
}

/// A TDEF chain that points at itself is refused at the read boundary: no
/// writer session is ever handed a definition whose block address loops.
/// The failed open also leaves the file byte-identical (opening must not
/// modify a database, ADR-1).
#[test]
fn a_cyclic_tdef_chain_is_refused_before_a_write_session_exists() {
    let mut bytes = std::fs::read(fixture("testV2000.mdb")).expect("fixture");
    let page = table2_page(&bytes);
    let base = page as usize * PAGE;
    bytes[base + 4..base + 8].copy_from_slice(&page.to_le_bytes()); // next = self
    let path = scratch("cycle.mdb");
    std::fs::write(&path, &bytes).expect("write the damaged copy");

    let mut port = Jet4Port::new();
    let error = port
        .open(&path, None)
        .expect_err("the loop is refused while decoding the definition");
    match error {
        PortError::OpenFailed { detail } => {
            assert!(
                detail.contains(&format!("revisits page {page}")),
                "{detail}"
            );
        }
        other => panic!("expected OpenFailed, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&path).expect("read back"),
        bytes,
        "a refused open must not touch the file"
    );
    let _ = std::fs::remove_file(&path);
}

/// A TDEF page whose fixed block header is implausible (here: block length
/// zero) cannot yield a usage map: the writer names the page and the field,
/// never deriving an allocation from garbage.
#[test]
fn a_tdef_without_a_plausible_block_is_refused_by_the_map_read() {
    let mut bytes = std::fs::read(fixture("testV2000.mdb")).expect("fixture");
    let page = table2_page(&bytes);
    let base = page as usize * PAGE;
    bytes[base + 8..base + 12].copy_from_slice(&0u32.to_le_bytes()); // tdef_len

    let writer = Jet4Writer::new(bytes).expect("the header still decodes");
    let error = writer
        .table_used_map(page)
        .expect_err("an implausible TDEF block has no usable map");
    let detail = error.to_string();
    assert!(detail.contains("no plausible block"), "{detail}");
    assert!(detail.contains(&format!("page {page}")), "{detail}");
}

/// The `used_pages` dword's high byte names an indirection map type; the
/// writer supports the observed type `0x00` only and refuses the rest with
/// the type in the sentence.
#[test]
fn an_indirected_usage_map_is_unsupported() {
    let mut bytes = std::fs::read(fixture("testV2000.mdb")).expect("fixture");
    let page = table2_page(&bytes);
    let used_at = page as usize * PAGE + 8 + 47; // TDEF block offset 47
    bytes[used_at..used_at + 4].copy_from_slice(&(0x01u32 << 24).to_le_bytes());

    let writer = Jet4Writer::new(bytes).expect("the header still decodes");
    let error = writer
        .table_used_map(page)
        .expect_err("type 0x01 indirection is not supported");
    assert!(error.to_string().contains("usage-map type 0x01"), "{error}");
}
