//! The expenses starter template (phase 150, step 150.7; item L88).
//!
//! A small-business expense tracker: an `Expenses` table plus the
//! `Categories` lookup, joined by one referential relationship with
//! integrity in both creatable families.

use std::path::{Path, PathBuf};

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::schema::FieldValue;
use datacraft_storage::detecting::DetectingPort;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("datacraft-expenses-{}-{name}", std::process::id()))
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

fn materialize(format: DatabaseFormat, suffix: &str) {
    let path = scratch(suffix);
    let _scratch = Scratch(vec![path.clone()]);
    let mut core = Core::new(Box::new(DetectingPort::new()));
    no_failure(
        &core.dispatch(Command::CreateDatabaseFromTemplate {
            path: path.clone(),
            template: "expenses".into(),
            format: Some(format),
        }),
        "template creation",
    );
    let mut port = DetectingPort::new();
    port.open(&path, None).expect("the fresh file opens");
    let names: Vec<String> = port.tables().into_iter().map(|table| table.name).collect();
    assert!(names.iter().any(|name| name == "Expenses"), "{names:?}");
    assert!(names.iter().any(|name| name == "Categories"), "{names:?}");
    let categories = port
        .read_rows("Categories", RowRange { start: 0, len: 100 })
        .expect("categories");
    assert_eq!(categories.len(), 5, "the lookup is seeded");
    let expenses = port
        .read_rows("Expenses", RowRange { start: 0, len: 100 })
        .expect("expenses");
    assert_eq!(expenses.len(), 6, "the expense rows are seeded");

    let relationships = port.relationships().expect("relationships");
    let relationship = relationships
        .iter()
        .find(|relationship| relationship.table == "Expenses")
        .expect("the lookup relationship exists");
    assert_eq!(relationship.column, "CategoryId");
    assert_eq!(relationship.related_table, "Categories");
    assert_eq!(relationship.related_column, "Id");

    // Referential integrity: an orphan category is refused.
    let error = port
        .insert_row(
            "Expenses",
            &[
                FieldValue::Null,
                FieldValue::DateTime(46_000.0),
                FieldValue::Integer(99),
                FieldValue::Text("orphan".into()),
                FieldValue::Currency(100_000),
                FieldValue::Null,
            ],
        )
        .expect_err("an orphan category is refused");
    assert!(
        error.to_string().to_lowercase().contains("orphan")
            || error.to_string().to_lowercase().contains("parent")
            || error.to_string().to_lowercase().contains("referenc")
            || error.to_string().to_lowercase().contains("foreign key"),
        "{error}"
    );
    let _ = Path::new(&path);
}

#[test]
fn the_expenses_template_materializes_into_jet4() {
    materialize(DatabaseFormat::Jet4, "jet.mdb");
}

#[test]
fn the_expenses_template_materializes_into_sqlite() {
    materialize(DatabaseFormat::Sqlite, "sqlite.sqlite");
}
