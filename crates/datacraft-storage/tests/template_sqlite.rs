//! SQLite template materialization through the composite (phase 109,
//! step 109.2).
//!
//! Every shipped template materializes into a real SQLite file through
//! the live port: creation, the template's tables and their rows land
//! in the new file, and a fresh session reads them back. RED state: the
//! command's explicit `format` field does not exist yet — the suite
//! fails to compile until it lands.

use std::path::PathBuf;

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::port::*;
use datacraft_core::port::{DatabaseFormat, RowRange};
use datacraft_core::schema::FieldValue;
use datacraft_storage::detecting::DetectingPort;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "datacraft-template-sqlite-{}-{name}",
        std::process::id()
    ))
}

struct Scratch(Vec<PathBuf>);

impl Scratch {
    fn of(paths: Vec<PathBuf>) -> Self {
        for path in &paths {
            let _ = std::fs::remove_file(path);
        }
        Self(paths)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[test]
fn contacts_materializes_into_a_real_sqlite_file() {
    let target = scratch("contacts.sqlite");
    let _guard = Scratch::of(vec![target.clone()]);

    let mut core = Core::new(Box::new(DetectingPort::new()));
    let events = core.dispatch(Command::CreateDatabaseFromTemplate {
        path: target.clone(),
        template: "contacts".into(),
        format: Some(DatabaseFormat::Sqlite),
    });
    assert_eq!(
        events,
        vec![Event::DatabaseCreated {
            path: target.clone(),
            format: DatabaseFormat::Sqlite,
        }],
        "{events:?}"
    );

    // A fresh session reads the materialized file back.
    let mut port = DetectingPort::new();
    port.open(&target, None)
        .unwrap_or_else(|e| panic!("the materialized file opens: {e}"));
    assert_eq!(port.driver_id().as_str(), "sqlite");
    let tables = port.tables();
    assert_eq!(tables.len(), 1, "{tables:?}");
    assert_eq!(tables[0].name, "Contacts");
    let rows = port
        .read_rows(
            "Contacts",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("the contacts read back");
    assert_eq!(rows.len(), 4, "{rows:?}");
    // The AutoNumber identities were engine-assigned 1..4.
    assert_eq!(rows[0].first(), Some(&FieldValue::Integer(1)));
    assert_eq!(rows[3].first(), Some(&FieldValue::Integer(4)));
    port.close();
}

#[test]
fn bike_shop_materializes_into_a_real_sqlite_file() {
    let target = scratch("bike-shop.sqlite");
    let _guard = Scratch::of(vec![target.clone()]);

    let mut core = Core::new(Box::new(DetectingPort::new()));
    let events = core.dispatch(Command::CreateDatabaseFromTemplate {
        path: target.clone(),
        template: "bike_shop".into(),
        format: Some(DatabaseFormat::Sqlite),
    });
    assert!(
        matches!(
            events.as_slice(),
            [Event::DatabaseCreated {
                format: DatabaseFormat::Sqlite,
                ..
            }]
        ),
        "{events:?}"
    );

    let mut port = DetectingPort::new();
    port.open(&target, None)
        .unwrap_or_else(|e| panic!("the materialized file opens: {e}"));
    let names: Vec<String> = port.tables().iter().map(|t| t.name.clone()).collect();
    assert_eq!(
        names,
        vec![
            "Bikes".to_owned(),
            "Customers".to_owned(),
            "ServiceOrders".to_owned()
        ],
        "the demo's three tables moved"
    );
    let orders = port
        .read_rows(
            "ServiceOrders",
            RowRange {
                start: 0,
                len: usize::MAX,
            },
        )
        .expect("the orders read back");
    assert_eq!(orders.len(), 3, "{orders:?}");
    port.close();
}
