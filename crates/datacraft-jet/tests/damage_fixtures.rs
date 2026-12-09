//! The committed damage-model corpus (phase 112, step 112.1).
//!
//! `fixtures/damage/` is pinned in `fixtures/manifest` (CI verifies the
//! sha256 set offline). These tests prove that the committed bytes are
//! exactly the documented recipe (`damage_support`, which mirrors
//! `tools/fixture-build/damage.ps1`) and that the corpus opens through the
//! real port — the damage stays structural, not a broken container.

mod damage_support;

use datacraft_core::port::*;
use datacraft_jet::jet::reader::Jet4TableReader;
use datacraft_jet::port_adapter::Jet4Port;

use damage_support::{
    JET3_PAGE, JET4_PAGE, ace_lost_catalog, jet3_truncated_cyclic, jet4_lost_pages,
};

fn committed(name: &str) -> Vec<u8> {
    std::fs::read(damage_support::fixture(&format!("damage/{name}")))
        .unwrap_or_else(|error| panic!("read committed corpus file {name}: {error}"))
}

#[test]
fn the_committed_corpus_is_exactly_the_recipes() {
    assert_eq!(committed("jet4LostPages.mdb"), jet4_lost_pages());
    assert_eq!(committed("aceLostCatalogEntry.accdb"), ace_lost_catalog());
    assert_eq!(committed("truncatedCyclic.mdb"), jet3_truncated_cyclic());
}

#[test]
fn the_jet4_corpus_opens_and_localises_its_damage() {
    let bytes = committed("jet4LostPages.mdb");
    assert_eq!(bytes.len() % JET4_PAGE, 0, "whole pages only");
    let path = std::env::temp_dir().join(format!(
        "datacraft-damage-corpus-{}.mdb",
        std::process::id()
    ));
    std::fs::write(&path, &bytes).expect("stage the corpus file");
    let mut port = Jet4Port::new();
    port.open(&path, None)
        .expect("the intact header and catalog still open");
    // Every user table reads: the corpus damage sits on pages the ordinary
    // path no longer walks (152.3, M174) — the ordinary open stays usable.
    for table in port.tables() {
        port.read_rows(
            &table.name,
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .unwrap_or_else(|error| panic!("{}: {error}", table.name));
    }
    // The damage is still observed where it belongs: the salvage scan.
    let report = port
        .salvage(&path, None)
        .expect("the salvage reader walks every page");
    assert!(
        !report.findings.is_empty(),
        "salvage names the damaged pages"
    );
    // The container itself stays decodable: the salvage entry (112.2) can
    // start from the raw reader instead of the ordinary open path.
    let reader = Jet4TableReader::new(bytes).expect("the header and page count decode");
    assert_eq!(
        reader.header().page_count,
        44,
        "43 base pages plus D3's page"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_ace_corpus_still_carries_a_readable_header_and_tdef() {
    let bytes = committed("aceLostCatalogEntry.accdb");
    let reader = Jet4TableReader::new(bytes).expect("the container stays valid");
    assert!(
        reader.header().page_count > 100,
        "the full page set is present"
    );
}

#[test]
fn the_jet3_corpus_is_truncated_but_still_a_whole_page_file() {
    let bytes = committed("truncatedCyclic.mdb");
    assert_eq!(bytes.len(), 54 * JET3_PAGE);
    let header = datacraft_jet::jet::FileHeader::decode(&bytes, bytes.len() as u64)
        .expect("the header survives the truncation");
    assert_eq!(header.page_count, 54);
}
