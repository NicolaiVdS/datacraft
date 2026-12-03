//! `RunSql` without the optional shadow SQL engine (item L70).
//!
//! A build that does not enable `sql-engine` lacks the feature, so the
//! command must answer `Unsupported` — the statement is not malformed, the
//! engine is not part of this build. The feature-enabled contract lives in
//! `sql_command.rs` (`required-features = ["sql-engine"]`).
#![cfg(not(feature = "sql-engine"))]

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::failure::FailureCode;
use datacraft_core::port::MockPort;
use datacraft_core::schema::{FieldDef, FieldKind, TableDef};

fn core() -> Core {
    let port = MockPort::with_tables(vec![TableDef::new(
        "customers",
        vec![FieldDef::new("name", FieldKind::Text { max_len: 40 })],
    )]);
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "memory.mock".into(),
        password: None,
        source: None,
    });
    core
}

#[test]
fn run_sql_without_the_shadow_engine_reports_unsupported() {
    let mut core = core();
    let events = core.dispatch(Command::RunSql {
        sql: "SELECT name FROM customers".into(),
    });
    match &events[0] {
        Event::Failed { code, reason, .. } => {
            assert_eq!(*code, FailureCode::Unsupported, "{reason}");
            assert!(reason.contains("sql-engine"), "{reason}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(
        core.sql_result().is_none(),
        "a refusal clears the cached result"
    );
}
