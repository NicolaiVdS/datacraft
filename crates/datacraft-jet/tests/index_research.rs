//! Index B-tree research probe (phase 106, step 106.1; item M139).
//!
//! Black-box observation of engine-written index pages (the clean-room
//! rule: own observation of files the real engine wrote — the same rule
//! as the dao-oracle harness). The step-49.2 leaf module documents the
//! single-page leaf layout; this probe walks a **multi-page** tree in a
//! real engine-written file and dumps the interior-page structure the
//! FORMAT-JET record needs.
//!
//! Ignored by default: run with a DAO-written file (the dao-oracle
//! `bench.ps1 gen` pattern, size classes with multi-page indexes):
//!
//! ```bash
//! DATACRAFT_INDEX_RESEARCH_FILE=C:\temp\bench\n100k.mdb \
//!   cargo test -p datacraft-jet --test index_research -- --ignored --nocapture
//! ```

use datacraft_jet::jet::index_pages::{physical_indexes, walk_leaves};
use datacraft_jet::jet::{FileHeader, Jet4TableReader, JetTableDef};

/// The decode/walk pin against a real engine-written tree (the same
/// file the dump above reads): the walk answers every leaf in key
/// order and never loops.
#[test]
#[ignore = "research probe: needs DATACRAFT_INDEX_RESEARCH_FILE (an engine-written file)"]
fn the_engine_tree_walks_to_its_leaves() {
    let Some(path) = std::env::var_os("DATACRAFT_INDEX_RESEARCH_FILE") else {
        panic!("set DATACRAFT_INDEX_RESEARCH_FILE to an engine-written .mdb");
    };
    let bytes = std::fs::read(&path).expect("read the research file");
    let reader = Jet4TableReader::new(bytes.clone()).expect("open");
    let header: FileHeader = reader.header().clone();
    let page = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case("a") && entry.object_type == 1)
        .and_then(|entry| entry.tdef_page)
        .expect("the research table is in the catalog");
    let def = JetTableDef::decode(&bytes, page).expect("decode the TDEF");
    for index in physical_indexes(&def).expect("physical indexes") {
        let mut page_of = |page_no: u32| header.page_slice(&bytes, page_no).map(|p| p.to_vec());
        let leaves = walk_leaves(index.root_page, &mut page_of).expect("walks");
        assert!(
            leaves.len() > 1,
            "index {:?} spans {} leaves",
            index.columns,
            leaves.len()
        );
    }
}

#[test]
#[ignore = "research probe: needs DATACRAFT_INDEX_RESEARCH_FILE (an engine-written file)"]
fn dump_the_index_tree() {
    let Some(path) = std::env::var_os("DATACRAFT_INDEX_RESEARCH_FILE") else {
        panic!("set DATACRAFT_INDEX_RESEARCH_FILE to an engine-written .mdb");
    };
    let bytes = std::fs::read(&path).expect("read the research file");
    let reader = Jet4TableReader::new(bytes.clone()).expect("open");
    let header = reader.header().clone();

    let mut table_page = None;
    for entry in reader.catalog().expect("catalog") {
        println!(
            "catalog: name={:?} type={} tdef_page={:?}",
            entry.name, entry.object_type, entry.tdef_page
        );
        if entry.name.eq_ignore_ascii_case("a") && entry.object_type == 1 {
            table_page = entry.tdef_page;
        }
    }
    let page = table_page.expect("the research table 'a' is in the catalog");
    let def = JetTableDef::decode(&bytes, page).expect("decode the TDEF");
    let indexes = physical_indexes(&def).expect("physical indexes");
    println!(
        "table 'a' at TDEF page {page}: {} physical indexes",
        indexes.len()
    );

    for index in &indexes {
        println!(
            "=== index columns {:?} root {}",
            index.columns, index.root_page
        );
        walk(&header, &bytes, index.root_page, 0);
    }
}

fn walk(header: &datacraft_jet::jet::FileHeader, raw: &[u8], page_no: u32, depth: usize) {
    let page = header.page_slice(raw, page_no).expect("page");
    let indent = "  ".repeat(depth);
    let page_type = page[0];
    let free = u16::from_le_bytes([page[2], page[3]]) as usize;
    let parent = u32::from_le_bytes([page[4], page[5], page[6], page[7]]);
    let at8 = u32::from_le_bytes([page[8], page[9], page[10], page[11]]);
    let at12 = u32::from_le_bytes([page[12], page[13], page[14], page[15]]);
    let at16 = u32::from_le_bytes([page[16], page[17], page[18], page[19]]);
    let at20 = u32::from_le_bytes([page[20], page[21], page[22], page[23]]);
    println!(
        "{indent}page {page_no}: type=0x{page_type:02x} free={free} parent_tdef={parent} \
         qword@8={at8} qword@12={at12} header01={:02x} u32@0x10={at16} u32@0x14={at20}",
        page[1]
    );
    // The entry-start bitmap (leaf layout; the interior observation
    // answers whether it is shared).
    let mut starts = Vec::new();
    for (index, byte) in page[0x1B..0x1E0].iter().enumerate() {
        for bit in 0..8 {
            if byte & (1 << bit) != 0 {
                starts.push(0x1E0 + index * 8 + bit);
            }
        }
    }
    let entry_count = starts.len() + 1; // the first entry at 0x1E0 is implicit
    println!(
        "{indent}  bitmap set bits: {} (=> {} entries), first entries at 0x1E0",
        starts.len(),
        entry_count
    );
    match page_type {
        0x03 => walk_interior(header, raw, page, &starts, &indent, depth),
        0x04 => println!("{indent}  (leaf — layout documented in index_pages.rs)"),
        other => println!("{indent}  UNEXPECTED type 0x{other:02x}"),
    }
}

/// Interior entries: flag + separator key + `(page:u24 BE, row:u8)` data
/// pointer + the child page as a big-endian u32 (the observed parse —
/// children ascend within one interior page).
fn walk_interior(
    header: &datacraft_jet::jet::FileHeader,
    raw: &[u8],
    page: &[u8],
    starts: &[usize],
    indent: &str,
    depth: usize,
) {
    let mut bounds: Vec<(usize, usize)> = Vec::new();
    let mut begin = 0x1E0;
    for &end in starts {
        bounds.push((begin, end));
        begin = end;
    }
    if let Some(&last_end) = starts.last() {
        bounds.push((last_end, page.len()));
    }
    let shown = bounds.len().min(4);
    println!(
        "{indent}  interior entries: {} (showing the first {shown})",
        bounds.len()
    );
    let mut children = Vec::new();
    for (index, &(begin, end)) in bounds.iter().enumerate() {
        let entry = &page[begin..end];
        let head: Vec<String> = entry
            .iter()
            .take(10)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let child = if entry.len() >= 4 {
            u32::from_be_bytes([
                entry[entry.len() - 4],
                entry[entry.len() - 3],
                entry[entry.len() - 2],
                entry[entry.len() - 1],
            ])
        } else {
            0
        };
        children.push(child);
        if index < shown {
            println!(
                "{indent}    entry[{index}] @ 0x{begin:x} len={} flag={:02x} head=[{}] child={child}",
                entry.len(),
                entry[0],
                head.join(" ")
            );
        }
    }
    if depth < 3 {
        for child in children.iter().take(3) {
            if *child != 0 {
                walk(header, raw, *child, depth + 1);
            }
        }
    } else {
        println!("{indent}  (children not walked past depth 3)");
    }
}
