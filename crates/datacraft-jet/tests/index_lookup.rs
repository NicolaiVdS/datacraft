//! Index-assisted equality lookup (phase 139, step 139.1; item M161).
//!
//! The physical index walk must answer exactly the rows the full scan
//! filters — including duplicate keys, NULL/no-index refusals and the
//! live-row mapping after deletions.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::schema::{
    FieldDef, FieldKind, FieldProperties, FieldValue, IndexMode, NumericKind, TableDef,
};
use datacraft_jet::port_adapter::Jet4Port;

fn scratch_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-index-lookup-{}-{n}-{stem}.mdb",
        std::process::id()
    ))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn indexed_table() -> TableDef {
    TableDef::new(
        "People",
        vec![
            FieldDef {
                name: "id".into(),
                kind: FieldKind::Number(NumericKind::LongInteger),
                properties: FieldProperties {
                    indexed: IndexMode::NoDuplicates,
                    ..FieldProperties::default()
                },
            },
            FieldDef {
                name: "name".into(),
                kind: FieldKind::Text { max_len: 20 },
                properties: FieldProperties {
                    indexed: IndexMode::DuplicatesOk,
                    ..FieldProperties::default()
                },
            },
            FieldDef::new("plain", FieldKind::Text { max_len: 20 }),
            FieldDef {
                name: "bucket".into(),
                kind: FieldKind::Number(NumericKind::LongInteger),
                properties: FieldProperties {
                    indexed: IndexMode::DuplicatesOk,
                    ..FieldProperties::default()
                },
            },
        ],
    )
}

fn opened() -> (Jet4Port, Scratch) {
    opened_with(40)
}

fn opened_with(rows: usize) -> (Jet4Port, Scratch) {
    let path = scratch_path("create");
    let scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create Jet4");
    port.open(&path, None).expect("open");
    port.create_table(&indexed_table()).expect("create table");
    for i in 0..rows {
        port.insert_row(
            "People",
            &[
                FieldValue::Integer(i as i64),
                FieldValue::Text(format!("name{}", i % 4)),
                FieldValue::Text("same".to_owned()),
                FieldValue::Integer((i % 4) as i64),
            ],
        )
        .expect("insert");
    }
    (port, scratch)
}

/// The same table with NULLs at the head of both indexed columns: NULL
/// entries sort first, so the first leaf of each index starts with the
/// `0x00` flag instead of a key (H69).
fn opened_with_nulls(rows: usize) -> (Jet4Port, Scratch) {
    let path = scratch_path("nulls");
    let scratch = Scratch(path.clone());
    let mut port = Jet4Port::new();
    port.create_database(&path, DatabaseFormat::Jet4)
        .expect("create Jet4");
    port.open(&path, None).expect("open");
    port.create_table(&indexed_table()).expect("create table");
    for i in 0..rows {
        let name = if i < 3 {
            FieldValue::Null
        } else {
            FieldValue::Text(format!("name{}", i % 4))
        };
        let bucket = if i < 3 {
            FieldValue::Null
        } else {
            FieldValue::Integer((i % 4) as i64)
        };
        port.insert_row(
            "People",
            &[
                FieldValue::Integer(i as i64),
                name,
                FieldValue::Text("same".to_owned()),
                bucket,
            ],
        )
        .expect("insert");
    }
    (port, scratch)
}

fn all_rows(port: &Jet4Port) -> Vec<Vec<FieldValue>> {
    port.read_rows(
        "People",
        RowRange {
            start: 0,
            len: usize::MAX,
        },
    )
    .expect("all rows")
}

fn scan_indices(rows: &[Vec<FieldValue>], column: usize, value: &FieldValue) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| &row[column] == value)
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn a_unique_integer_key_matches_the_full_scan() {
    let (port, _scratch) = opened();
    let rows = all_rows(&port);
    for key in [0_i64, 7, 17, 39] {
        let value = FieldValue::Integer(key);
        let lookup = port
            .lookup_index("People", "id", &value)
            .expect("lookup")
            .expect("the id index applies");
        assert_eq!(lookup, scan_indices(&rows, 0, &value), "id = {key}");
    }
}

#[test]
fn a_duplicate_text_key_matches_the_full_scan() {
    let (port, _scratch) = opened();
    let rows = all_rows(&port);
    for name in ["name0", "name1", "name3"] {
        let value = FieldValue::Text(name.to_owned());
        let lookup = port
            .lookup_index("People", "name", &value)
            .expect("lookup")
            .expect("the name index applies");
        assert_eq!(lookup, scan_indices(&rows, 1, &value), "name = {name}");
        assert!(lookup.len() >= 10, "the duplicates all come back");
    }
}

#[test]
fn a_column_without_an_index_answers_none() {
    let (port, _scratch) = opened();
    let lookup = port
        .lookup_index("People", "plain", &FieldValue::Text("same".to_owned()))
        .expect("lookup");
    assert!(lookup.is_none(), "the full scan stays the fallback");
}

#[test]
fn the_lookup_follows_the_live_row_order() {
    let (mut port, _scratch) = opened();
    port.delete_row("People", 5).expect("delete one row");
    let value = FieldValue::Integer(20);
    let lookup = port
        .lookup_index("People", "id", &value)
        .expect("lookup")
        .expect("index");
    assert_eq!(lookup, scan_indices(&all_rows(&port), 0, &value));
    assert_eq!(lookup, vec![19], "one deleted row shifts later indices");
}

#[test]
fn an_integer_range_matches_the_full_scan() {
    let (port, _scratch) = opened();
    let rows = all_rows(&port);
    let lookup = port
        .lookup_range(
            "People",
            "id",
            Some(&FieldValue::Integer(5)),
            Some(&FieldValue::Integer(9)),
        )
        .expect("lookup")
        .expect("the id index applies");
    let expected: Vec<usize> = (5..=9).collect();
    assert_eq!(lookup, expected, "the inclusive integer range");
    assert_eq!(
        lookup,
        rows.iter()
            .enumerate()
            .filter(
                |(_, row)| matches!(row[0], FieldValue::Integer(value) if (5..=9).contains(&value))
            )
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_matching_rows_decode_only_the_index_pointers() {
    let (port, _scratch) = opened();
    let rows = port
        .read_matching_rows("People", "id", &FieldValue::Integer(17))
        .expect("lookup")
        .expect("the id index applies");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][0], FieldValue::Integer(17));
    assert_eq!(rows[0][1], FieldValue::Text("name1".to_owned()));
}

#[test]
fn compact_keeps_the_index_usable() {
    let (mut port, _scratch) = opened();
    port.compact().expect("compact");
    let rows = all_rows(&port);
    for key in [0_i64, 17, 39] {
        let value = FieldValue::Integer(key);
        let lookup = port
            .lookup_index("People", "id", &value)
            .expect("lookup")
            .expect("the rebuilt index applies");
        assert_eq!(lookup, scan_indices(&rows, 0, &value), "id = {key}");
    }
    let matching = port
        .read_matching_rows("People", "name", &FieldValue::Text("name2".to_owned()))
        .expect("lookup")
        .expect("the rebuilt duplicate index applies");
    assert_eq!(matching.len(), 10);
}

#[test]
#[ignore = "research probe: needs DATACRAFT_BENCH_DB (an engine-written indexed .mdb)"]
fn engine_written_database_lookup_probe() {
    let Some(path) = std::env::var_os("DATACRAFT_BENCH_DB") else {
        panic!("set DATACRAFT_BENCH_DB");
    };
    let bytes = std::fs::read(&path).expect("read");
    let reader = datacraft_jet::jet::Jet4TableReader::new(bytes.clone()).expect("open");
    let entry = reader
        .catalog()
        .expect("catalog")
        .into_iter()
        .find(|entry| entry.name.eq_ignore_ascii_case("a"))
        .expect("table a");
    let tdef = entry.tdef_page.expect("tdef");
    let def = datacraft_jet::jet::JetTableDef::decode(&bytes, tdef).expect("tdef");
    let indexes = datacraft_jet::jet::index_pages::physical_indexes(&def).expect("indexes");
    println!(
        "table columns {} indexes {}",
        def.columns.len(),
        indexes.len()
    );
    for index in &indexes {
        println!("index columns {:?} root {}", index.columns, index.root_page);
    }
    let path = std::path::PathBuf::from(path);
    let mut port = Jet4Port::new();
    port.open(&path, None).expect("open port");
    let found = port
        .lookup_index("a", "idx", &FieldValue::Integer(42))
        .expect("lookup");
    println!("lookup rows {found:?}");
}

#[test]
fn a_null_leading_index_page_answers_value_equality() {
    let (port, _scratch) = opened_with_nulls(40);
    let rows = all_rows(&port);
    let value = FieldValue::Text("name2".to_owned());
    let found = port
        .lookup_index("People", "name", &value)
        .expect("lookup")
        .expect("the name index applies");
    let mut found = found;
    found.sort_unstable();
    let mut expected = scan_indices(&rows, 1, &value);
    expected.sort_unstable();
    assert_eq!(
        found, expected,
        "NULLs lead the leaf, the values still match"
    );
    let matching = port
        .read_matching_rows("People", "name", &value)
        .expect("lookup")
        .expect("the name index applies");
    assert_eq!(matching.len(), expected.len());
}

#[test]
fn a_null_leading_index_page_answers_ranges() {
    let (port, _scratch) = opened_with_nulls(40);
    let rows = all_rows(&port);
    let low = FieldValue::Integer(0);
    let high = FieldValue::Integer(1);
    let found = port
        .lookup_range("People", "bucket", Some(&low), Some(&high))
        .expect("lookup")
        .expect("the bucket index applies");
    let mut found = found;
    found.sort_unstable();
    let mut expected: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| matches!(row[3], FieldValue::Integer(value) if (0..=1).contains(&value)))
        .map(|(index, _)| index)
        .collect();
    expected.sort_unstable();
    assert_eq!(found, expected, "bucket in 0..=1 skips the NULL head");
    let range_rows = port
        .read_range_rows("People", "bucket", Some(&low), Some(&high))
        .expect("lookup")
        .expect("the bucket index applies");
    assert_eq!(range_rows.len(), expected.len());
}

/// The duplicate contracts over a multi-level tree: a duplicate key that
/// begins at a leaf's tail and continues in the next leaf must never lose
/// the earlier rows (H67).
fn assert_duplicate_lookups_match(port: &Jet4Port) {
    let rows = all_rows(port);
    for name in ["name0", "name1", "name2", "name3"] {
        let value = FieldValue::Text(name.to_owned());
        let found = port
            .lookup_index("People", "name", &value)
            .expect("lookup")
            .expect("the name index applies");
        let mut found = found;
        found.sort_unstable();
        let mut expected = scan_indices(&rows, 1, &value);
        expected.sort_unstable();
        assert_eq!(found, expected, "name = {name}");
        let matching = port
            .read_matching_rows("People", "name", &value)
            .expect("lookup")
            .expect("the name index applies");
        assert_eq!(
            matching.len(),
            expected.len(),
            "name = {name} loses no rows"
        );
        assert!(matching.iter().all(|row| row[1] == value));
    }
    for bucket in [0_i64, 1, 2, 3] {
        let value = FieldValue::Integer(bucket);
        let found = port
            .lookup_index("People", "bucket", &value)
            .expect("lookup")
            .expect("the bucket index applies");
        let mut found = found;
        found.sort_unstable();
        let mut expected = scan_indices(&rows, 3, &value);
        expected.sort_unstable();
        assert_eq!(found, expected, "bucket = {bucket}");
    }
    let low = FieldValue::Integer(0);
    let high = FieldValue::Integer(1);
    let found = port
        .lookup_range("People", "bucket", Some(&low), Some(&high))
        .expect("lookup")
        .expect("the bucket index applies");
    let mut found = found;
    found.sort_unstable();
    let mut expected: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| matches!(row[3], FieldValue::Integer(value) if (0..=1).contains(&value)))
        .map(|(index, _)| index)
        .collect();
    expected.sort_unstable();
    assert_eq!(found, expected, "bucket in 0..=1");
}

#[test]
fn duplicate_keys_spanning_leaf_boundaries_match_the_full_scan() {
    let (port, _scratch) = opened_with(1_200);
    assert_duplicate_lookups_match(&port);
}

#[test]
fn compacted_duplicate_keys_spanning_leaf_boundaries_match_the_full_scan() {
    let (mut port, _scratch) = opened_with(1_200);
    port.compact().expect("compact");
    assert_duplicate_lookups_match(&port);
}

#[test]
fn the_bottom_up_build_survives_a_multi_level_tree() {
    let (mut port, _scratch) = opened_with(1_200);
    port.compact().expect("compact");
    let rows = all_rows(&port);
    for key in [0_i64, 17, 599, 1_199] {
        let value = FieldValue::Integer(key);
        let lookup = port
            .lookup_index("People", "id", &value)
            .expect("lookup")
            .expect("the rebuilt multi-level index applies");
        assert_eq!(lookup, scan_indices(&rows, 0, &value), "id = {key}");
    }
    let range = port
        .lookup_range(
            "People",
            "id",
            Some(&FieldValue::Integer(500)),
            Some(&FieldValue::Integer(510)),
        )
        .expect("lookup")
        .expect("range");
    assert_eq!(range, (500..=510).collect::<Vec<_>>());
}

#[test]
fn an_unbounded_range_answers_none_instead_of_panicking() {
    let (port, _scratch) = opened_with(3);
    assert_eq!(
        port.lookup_range("People", "id", None, None)
            .expect("no panic on two open bounds"),
        None,
        "two open bounds mean the index cannot narrow anything"
    );
    assert_eq!(
        port.read_range_rows("People", "id", None, None)
            .expect("no panic on two open bounds"),
        None
    );
}
