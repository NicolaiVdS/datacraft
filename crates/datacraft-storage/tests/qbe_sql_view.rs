//! The rendered QBE SQL executes to the QBE rows on both dialects
//! (phase 150, step 150.4; item M179).

use std::path::{Path, PathBuf};

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::DatabaseFormat;
use datacraft_core::qbe::{QbeRow, QbeValue};
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_storage::detecting::DetectingPort;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("datacraft-qbe-sql-{}-{name}", std::process::id()))
}

struct Scratch(Vec<PathBuf>);

impl Drop for Scratch {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn no_failure(events: &[Event], context: &str) {
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Failed { .. })),
        "{context}: {events:?}"
    );
}

fn seeded(format: DatabaseFormat, path: &Path) -> Core {
    let mut core = Core::new(Box::new(DetectingPort::new()));
    no_failure(
        &core.dispatch(Command::CreateDatabase {
            path: path.to_path_buf(),
            format,
        }),
        "creation",
    );
    no_failure(
        &core.dispatch(Command::OpenDatabase {
            path: path.to_path_buf(),
            password: None,
            source: None,
        }),
        "open",
    );
    let table = TableDef::new(
        "Orders",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("item", FieldKind::Text { max_len: 30 }),
        ],
    );
    no_failure(
        &core.dispatch(Command::CreateTable { definition: table }),
        "table",
    );
    for (id, item) in [(1, "frame"), (2, "wheel"), (3, "chain")] {
        no_failure(
            &core.dispatch(Command::InsertRow {
                table: "Orders".into(),
                values: vec![
                    FieldValue::Integer(id),
                    FieldValue::Text(item.into()),
                ],
            }),
            "row",
        );
    }
    no_failure(
        &core.dispatch(Command::CreateQuery {
            name: "Big".into(),
        }),
        "query",
    );
    for (row, col, value) in [
        (QbeRow::Table, 0, QbeValue::Text("Orders".into())),
        (QbeRow::Field, 0, QbeValue::Text("id".into())),
        (QbeRow::Field, 1, QbeValue::Text("item".into())),
        (QbeRow::Criteria(0), 0, QbeValue::Text("> 1".into())),
        (QbeRow::Sort, 0, QbeValue::Text("descending".into())),
    ] {
        no_failure(
            &core.dispatch(Command::SetQbeCell {
                query: "Big".into(),
                row,
                col,
                value,
            }),
            "cell",
        );
    }
    core
}

fn assert_rendered_matches(format: DatabaseFormat, name: &str) {
    let path = scratch(name);
    let _scratch = Scratch(vec![path.clone()]);
    let mut core = seeded(format, &path);
    let (sql, dialect) = core.query_sql("Big").expect("the query renders");
    assert!(
        sql.starts_with("SELECT "),
        "the statement is a select: {sql}"
    );
    let expected_dialect = match format {
        DatabaseFormat::Sqlite => "SQLite (native)",
        _ => "shadow SQL",
    };
    assert_eq!(dialect, expected_dialect, "{sql}");
    no_failure(&core.dispatch(Command::RunSql { sql }), "run sql");
    let result = core.sql_result().expect("the SQL result is cached");
    let query = core.run_query("Big").expect("the QBE query runs");
    assert_eq!(result.columns, query.columns);
    assert_eq!(
        result.rows, query.rows,
        "the rendered SQL matches the QBE rows on {format:?}"
    );
    assert_eq!(result.rows.len(), 2, "criteria and sort are applied");
    assert_eq!(result.rows[0][0], FieldValue::Integer(3));
    assert_eq!(result.rows[0][1], FieldValue::Text("chain".into()));
}

#[test]
fn the_shadow_dialect_executes_to_the_qbe_rows() {
    assert_rendered_matches(DatabaseFormat::Jet4, "jet.mdb");
}

#[test]
fn the_native_sqlite_dialect_executes_to_the_qbe_rows() {
    assert_rendered_matches(DatabaseFormat::Sqlite, "native.sqlite");
}
