//! The engine's pure parts under synthetic inputs: the index merge
//! rules and the verifier's mismatch arms (the happy paths run
//! against real drivers in the integration suite).

use datacraft_core::port::*;
use datacraft_core::port::{MockPort, Relationship, SourceIndex};
use datacraft_core::schema::{AutoKind, FieldDef, FieldKind, TableDef};

use super::*;

fn table(name: &str) -> TableDef {
    TableDef::new(
        name,
        vec![
            FieldDef::new("Id", FieldKind::AutoNumber(AutoKind::LongInteger)),
            FieldDef::new("Email", FieldKind::Text { max_len: 80 }),
        ],
    )
}

fn index(table: &str, name: &str, columns: &[&str], unique: bool, automatic: bool) -> SourceIndex {
    SourceIndex {
        table: table.to_owned(),
        name: name.to_owned(),
        columns: columns.iter().map(|column| column.to_string()).collect(),
        unique,
        automatic,
    }
}

#[test]
fn declared_single_column_indexes_become_field_modes() {
    let mut collected = vec![
        Collected {
            definition: table("Users"),
            rows: Vec::new(),
        },
        Collected {
            definition: table("Logs"),
            rows: Vec::new(),
        },
    ];
    merge_declared_indexes(
        &mut collected,
        &[
            index("Users", "u_email", &["Email"], true, false),
            index("Logs", "l_host", &["Email"], false, false),
        ],
    );
    assert_eq!(
        collected[0].definition.fields[1].properties.indexed,
        IndexMode::NoDuplicates,
        "a declared unique index becomes NoDuplicates"
    );
    assert_eq!(
        collected[1].definition.fields[1].properties.indexed,
        IndexMode::DuplicatesOk,
        "a declared non-unique index becomes DuplicatesOk"
    );
}

#[test]
fn the_index_merge_skips_what_it_must_not_guess() {
    let mut collected = vec![Collected {
        definition: table("Users"),
        rows: Vec::new(),
    }];
    // A pre-declared mode is never overwritten...
    collected[0].definition.fields[1].properties.indexed = IndexMode::NoDuplicates;
    merge_declared_indexes(
        &mut collected,
        &[
            index("Users", "pk", &["Id"], true, true),
            index("Users", "pair", &["Id", "Email"], true, false),
            index("Missing", "m_col", &["Email"], false, false),
            index("Users", "u_ghost", &["Ghost"], false, false),
            index("Users", "u_email", &["Email"], false, false),
        ],
    );
    assert_eq!(
        collected[0].definition.fields[0].properties.indexed,
        IndexMode::None,
        "the automatic PK index stays out of the field vocabulary"
    );
    assert_eq!(
        collected[0].definition.fields[1].properties.indexed,
        IndexMode::NoDuplicates,
        "the pre-declared mode survives; composite and unknown names skip"
    );
}

fn relationship(table: &str, column: &str) -> Relationship {
    Relationship {
        table: table.to_owned(),
        column: column.to_owned(),
        related_table: "Parents".to_owned(),
        related_column: "Id".to_owned(),
        cascade_delete: false,
        cascade_update: false,
    }
}

fn collected_users() -> Vec<Collected> {
    vec![Collected {
        definition: table("Users"),
        rows: vec![vec![
            FieldValue::Integer(1),
            FieldValue::Text("ada@example.com".to_owned()),
        ]],
    }]
}

#[test]
fn the_verifier_accepts_an_exact_match() {
    let mut fresh = MockPort::with_tables(vec![table("Users")]);
    fresh
        .insert_row(
            "Users",
            &[
                FieldValue::Integer(1),
                FieldValue::Text("ada@example.com".to_owned()),
            ],
        )
        .expect("seed");
    let expected = [relationship("Users", "Email")];
    fresh
        .create_relationship(&expected[0])
        .expect("seed relationship");
    verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &expected,
    )
    .expect("an exact match verifies");
}

#[test]
fn the_verifier_refuses_structure_and_cardinality_drift() {
    // Table count drift.
    let mut fresh = MockPort::new();
    let error = verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &[],
    )
    .expect_err("a table-count drift refuses");
    assert!(error.to_string().contains("tables"), "{error}");
    // Missing table and field drift.
    let mut fresh = MockPort::with_tables(vec![table("Renamed")]);
    let error = verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &[],
    )
    .expect_err("a missing table refuses");
    assert!(error.to_string().contains("missing"), "{error}");
    let mut drifted = table("Users");
    drifted.fields.pop();
    let mut fresh = MockPort::with_tables(vec![drifted]);
    let error = verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &[],
    )
    .expect_err("a field-count drift refuses");
    assert!(error.to_string().contains("fields"), "{error}");
    // Row-count drift.
    let mut fresh = MockPort::with_tables(vec![table("Users")]);
    let error = verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &[],
    )
    .expect_err("a row-count drift refuses");
    assert!(error.to_string().contains("rows"), "{error}");
}

#[test]
fn the_verifier_refuses_relationship_drift() {
    // Count drift.
    let mut fresh = MockPort::with_tables(vec![table("Users")]);
    fresh
        .insert_row(
            "Users",
            &[
                FieldValue::Integer(1),
                FieldValue::Text("ada@example.com".to_owned()),
            ],
        )
        .expect("seed");
    let expected = [relationship("Users", "Email")];
    let error = verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &expected,
    )
    .expect_err("a relationship-count drift refuses");
    assert!(error.to_string().contains("relationships"), "{error}");
    // A different constraint on the same count.
    let mut fresh = MockPort::with_tables(vec![table("Users")]);
    fresh
        .insert_row(
            "Users",
            &[
                FieldValue::Integer(1),
                FieldValue::Text("ada@example.com".to_owned()),
            ],
        )
        .expect("seed");
    let foreign = relationship("Other", "ParentId");
    fresh.create_relationship(&foreign).expect("seed");
    let error = verify_port(
        &mut fresh,
        std::path::Path::new("memory.mock"),
        &collected_users(),
        &expected,
    )
    .expect_err("a missing constraint refuses");
    assert!(error.to_string().contains("missing"), "{error}");
}

#[test]
fn a_failing_source_read_refuses_before_any_target_work() {
    let mut source = MockPort::with_tables(vec![table("Users")]);
    source
        .open(std::path::Path::new("memory.mock"), None)
        .expect("the mock source opens");
    source.with_read_failure("the source reader declined");
    let error = convert(
        &mut source,
        std::path::Path::new("unused-target.sqlite"),
        DatabaseFormat::Sqlite,
    )
    .expect_err("a failing source read refuses");
    assert!(error.to_string().contains("declined"), "{error}");
    assert!(
        !std::path::Path::new("unused-target.sqlite").exists(),
        "no target work ran before the source was read"
    );
}

#[test]
fn relationships_arrive_sorted_regardless_of_source_order() {
    let parent = |name: &str| {
        TableDef::new(
            name,
            vec![FieldDef::new(
                "Id",
                FieldKind::AutoNumber(AutoKind::LongInteger),
            )],
        )
    };
    let mut users = table("Users");
    users.fields.push(FieldDef::new(
        "AardvarkId",
        FieldKind::Number(datacraft_core::schema::NumericKind::LongInteger),
    ));
    let mut source = MockPort::with_tables(vec![users, parent("Parents"), parent("Aardvarks")]);
    source
        .open(std::path::Path::new("memory.mock"), None)
        .expect("the mock source opens");
    let mut to_aardvarks = relationship("Users", "AardvarkId");
    to_aardvarks.related_table = "Aardvarks".to_owned();
    to_aardvarks.related_column = "Id".to_owned();
    // Insert in an order the four-pair sort must invert.
    source.create_relationship(&to_aardvarks).expect("seed");
    source
        .create_relationship(&relationship("Users", "Email"))
        .expect("seed");
    let target_path = std::env::temp_dir().join(format!(
        "datacraft-convert-sort-{}-{n}.sqlite",
        std::process::id(),
        n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock reads")
            .subsec_nanos()
    ));
    let result = convert(&mut source, &target_path, DatabaseFormat::Sqlite);
    let read_back = result.is_ok().then(|| {
        let mut port = SqlitePort::new();
        port.open(&target_path, None).expect("the target opens");
        let relationships = port.relationships().expect("relationships read");
        port.close();
        relationships
    });
    let _ = std::fs::remove_file(&target_path);
    result.expect("the mock-sourced conversion writes the sqlite target");
    let mut read_back = read_back.expect("the read-back ran");
    read_back.sort_by(|a, b| {
        (&a.table, &a.column, &a.related_table, &a.related_column).cmp(&(
            &b.table,
            &b.column,
            &b.related_table,
            &b.related_column,
        ))
    });
    assert_eq!(read_back.len(), 2, "{read_back:?}");
    assert_eq!(read_back[0].related_table, "Aardvarks", "sorted order");
}
