//! Physical index root emission (phase 106, step 106.3; item M139).
//!
//! A created table with indexed columns carries a physical index leaf
//! root per index (root page in the TDEF's physical block, the leaf
//! written and owned by the table) — the state every engine-written
//! file is born in (an empty leaf is engine-blessed: fresh-template
//! page 12 is exactly that). Schema alters preserve the emitted roots.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::SchemaChange;
use datacraft_core::schema::IndexMode;
use datacraft_jet::jet::create::create_jet4_file;
use datacraft_jet::jet::index_pages::{decode_leaf, physical_indexes};
use datacraft_jet::jet::{Jet4TableReader, Jet4Writer, JetColumn, JetTableDef, JetType};

const PAGE: usize = 4096;

fn scratch(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-emit-{}-{n}-{name}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// One column with a fixed offset of 4 (the id convention) — indexed as
/// requested.
fn column(name: &str, column_id: u16, indexed: IndexMode) -> JetColumn {
    let mut column = JetColumn::new(name, JetType::LongInt, 0x07, column_id, 0, 4);
    column.indexed = indexed;
    column
}

/// A fresh file with one created table; answers the file bytes and the
/// table's TDEF page.
fn built_with(name: &str, columns: &[JetColumn]) -> (Scratch, Vec<u8>, u32) {
    let path = scratch(name);
    create_jet4_file(&path, 46_000.0).expect("fresh file");
    let bytes = std::fs::read(&path).expect("readable");
    let _ = std::fs::remove_file(&path);
    let mut writer = Jet4Writer::new(bytes).expect("writer");
    let tdef = writer.create_table("People", columns).expect("create");
    (Scratch(path), writer.into_file(), tdef)
}

fn roots_of(bytes: &[u8], tdef_page: u32) -> Vec<(u32, usize)> {
    let reader = Jet4TableReader::new(bytes.to_vec()).expect("reopen");
    let header = reader.header().clone();
    let def = JetTableDef::decode(bytes, tdef_page).expect("decode the TDEF");
    let indexes = physical_indexes(&def).expect("physical indexes");
    let mut roots = Vec::new();
    for index in indexes {
        // The emitted root decodes as a leaf owned by the table.
        let page = header
            .page_slice(bytes, index.root_page)
            .expect("root page");
        let leaf = decode_leaf(index.root_page, page).expect("the root is a leaf");
        assert_eq!(leaf.parent, tdef_page, "the leaf belongs to the table");
        assert!(
            leaf.entries.is_empty(),
            "a fresh root carries no entries yet: {:?}",
            leaf.entries
        );
        roots.push((index.root_page, page.len()));
    }
    roots
}

#[test]
fn creating_an_indexed_table_emits_physical_leaf_roots() {
    let (_scratch, bytes, tdef) = built_with(
        "emit",
        &[
            column("id", 0, IndexMode::NoDuplicates),
            {
                let mut name = JetColumn::new("name", JetType::Text, 0x02, 1, 0, 80);
                name.indexed = IndexMode::DuplicatesOk;
                name
            },
            column("score", 2, IndexMode::NoDuplicates),
        ],
    );
    let roots = roots_of(&bytes, tdef);
    assert_eq!(roots.len(), 3, "one root per indexed field: {roots:?}");
    let pages: Vec<u32> = roots.iter().map(|(page, _)| *page).collect();
    let unique = {
        let mut sorted = pages.clone();
        sorted.sort_unstable();
        sorted.dedup();
        sorted.len()
    };
    assert_eq!(unique, 3, "each index owns its own leaf page");
    let _ = scratch;
}

#[test]
fn a_table_without_indexes_stays_without_roots() {
    let (_scratch, bytes, tdef) = built_with(
        "plain",
        &[JetColumn::new("name", JetType::Text, 0x02, 1, 0, 80)],
    );
    let def = JetTableDef::decode(&bytes, tdef).expect("decode the TDEF");
    let indexes = physical_indexes(&def).expect("physical indexes");
    assert!(
        indexes.is_empty(),
        "no indexed columns, no physical indexes: {indexes:?}"
    );
}

#[test]
fn an_alter_preserves_the_emitted_roots() {
    let (_scratch, bytes, tdef) = built_with("alter", &[column("id", 0, IndexMode::NoDuplicates)]);
    let before = roots_of(&bytes, tdef);
    assert_eq!(before.len(), 1, "one indexed field emits one root");

    let mut writer = Jet4Writer::new(bytes).expect("writer");
    writer
        .alter_table(
            tdef,
            &SchemaChange::AddField {
                field: datacraft_core::schema::FieldDef::new(
                    "extra",
                    datacraft_core::schema::FieldKind::Text { max_len: 40 },
                ),
            },
        )
        .expect("alter the table");
    let after = roots_of(&writer.into_file(), tdef);
    assert_eq!(after, before, "the alter keeps the emitted root");
    let _ = PAGE;
}
