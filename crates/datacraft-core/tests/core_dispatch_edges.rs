//! Dispatch edges of the core reducer (step 4.1, item H13).
//!
//! The happy paths live in `command_bus` and `form_filter`; this suite
//! pins the toggles that carry no payload and the defensive branches of
//! `form_filter_rows`. Every assertion reads state, the returned indices
//! or the precise reason - never a rendering detail.

use std::path::PathBuf;

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
#[cfg(any(not(feature = "pdf-export"), not(feature = "sql-engine")))]
use datacraft_core::failure::FailureCode;
use datacraft_core::form::FormFilter;
use datacraft_core::port::MockPort;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

fn rows() -> Vec<Vec<FieldValue>> {
    vec![
        vec![FieldValue::Integer(1), FieldValue::Text("Lena".into())],
        vec![FieldValue::Integer(2), FieldValue::Text("Mika".into())],
        vec![FieldValue::Integer(3), FieldValue::Text("Lars".into())],
    ]
}

fn opened_core() -> Core {
    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![
            FieldDef::new("Id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Name", FieldKind::Text { max_len: 50 }),
        ],
    )]);
    port.with_row_data("Customers", rows());
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: PathBuf::from("shop.mdb"),
        password: None,
        source: None,
    });
    core.dispatch(Command::CreateForm {
        name: "Card".into(),
    });
    core.dispatch(Command::SetFormSource {
        form: "Card".into(),
        table: "Customers".into(),
    });
    core
}

fn set_filter(core: &mut Core, criteria: &str) {
    core.dispatch(Command::SetFormFilter(FormFilter {
        form: "Card".into(),
        criteria: Some(criteria.into()),
    }));
}

#[cfg(any(not(feature = "pdf-export"), not(feature = "sql-engine")))]
fn code(events: &[Event]) -> FailureCode {
    events
        .iter()
        .find_map(|event| match event {
            Event::Failed { code, .. } => Some(*code),
            _ => None,
        })
        .expect("the command fails")
}

/// The payload-free window toggles flip only their own flag; the import
/// toggle reports state rather than an event.
#[test]
fn window_toggles_flip_only_their_own_state() {
    let mut core = Core::new(Box::new(MockPort::new()));
    assert!(
        core.dispatch(Command::ToggleImportWindow).is_empty(),
        "the import window has no event vocabulary"
    );
    assert!(core.inspect().import_window_open);
    assert!(!core.inspect().expression_window_open);

    assert_eq!(
        core.dispatch(Command::ToggleExpressionWindow),
        vec![Event::ExpressionWindowToggled { open: true }]
    );
    assert!(core.inspect().expression_window_open);
    assert!(
        core.inspect().import_window_open,
        "the expression toggle leaves the import flag alone"
    );

    assert!(core.dispatch(Command::ToggleImportWindow).is_empty());
    assert!(!core.inspect().import_window_open);
    assert_eq!(
        core.dispatch(Command::ToggleExpressionWindow),
        vec![Event::ExpressionWindowToggled { open: false }]
    );

    assert_eq!(
        core.dispatch(Command::ToggleSqlWindow),
        vec![Event::SqlWindowToggled { open: true }]
    );
    assert!(core.inspect().sql_window_open);
    assert_eq!(
        core.dispatch(Command::ToggleSqlWindow),
        vec![Event::SqlWindowToggled { open: false }]
    );
    assert!(!core.inspect().sql_window_open);
}

/// Without a filter, every row index is visible and no expression runs.
#[test]
fn a_form_without_a_filter_keeps_every_row_index() {
    let core = opened_core();
    assert_eq!(core.form_filter("Card"), None);
    assert_eq!(
        core.form_filter_rows("Card", &rows()).expect("no filter"),
        vec![0, 1, 2]
    );
}

/// A form whose source table vanished answers the precise source error
/// instead of filtering against a missing definition.
#[test]
fn a_missing_source_table_is_named_by_the_filter_evaluation() {
    let mut core = opened_core();
    set_filter(&mut core, "[Name] Like 'L*'");
    assert_eq!(
        core.dispatch(Command::DropTable {
            table: "Customers".into(),
        }),
        vec![Event::TableDropped {
            table: "Customers".into()
        }]
    );

    let error = core
        .form_filter_rows("Card", &rows())
        .expect_err("the source is gone");
    assert!(error.contains("source table"), "{error}");
    assert!(error.contains("Customers"), "{error}");
}

/// A syntactically valid criterion that evaluates to a number is not a
/// predicate: the row set is refused with the concrete value.
#[test]
fn a_non_logical_filter_result_is_refused_precisely() {
    let mut core = opened_core();
    set_filter(&mut core, "1+1");

    let error = core
        .form_filter_rows("Card", &rows())
        .expect_err("a number is not a logical value");
    assert!(error.contains("not a logical value"), "{error}");
    assert!(error.contains("Integer(2)"), "{error}");
}

/// A runtime failure inside a parsed criterion keeps the criterion and the
/// inner reason in the message.
#[test]
fn a_runtime_filter_error_keeps_the_criterion_and_reason() {
    let mut core = opened_core();
    set_filter(&mut core, "1/0 = 1");

    let error = core
        .form_filter_rows("Card", &rows())
        .expect_err("division by zero propagates");
    assert!(error.contains("filter"), "{error}");
    assert!(error.contains("1/0 = 1"), "{error}");
    assert!(error.contains("division by zero"), "{error}");
}

/// Without the `sql-engine` feature the shadow path still answers the
/// RunSql command with a precise build refusal instead of a silent no-op.
#[cfg(not(feature = "sql-engine"))]
#[test]
fn run_sql_without_the_shadow_engine_refuses_precisely() {
    let mut core = opened_core();
    let events = core.dispatch(Command::RunSql {
        sql: "SELECT 1".into(),
    });
    assert!(
        matches!(events.as_slice(), [Event::Failed { .. }]),
        "{events:?}"
    );
    let reason = events
        .iter()
        .find_map(|event| match event {
            Event::Failed { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .expect("the command fails");
    assert!(reason.contains("sql-engine"), "{reason}");
    assert!(reason.contains("not part of this build"), "{reason}");
}

/// Without the `pdf-export` feature an existing report still answers the
/// export command with the writer's build refusal.
#[cfg(not(feature = "pdf-export"))]
#[test]
fn pdf_export_without_the_writer_refuses_precisely() {
    let mut core = opened_core();
    core.dispatch(Command::CreateReport {
        name: "Invoice".into(),
    });
    let target = std::env::temp_dir().join(format!(
        "datacraft-core-dispatch-pdf-{}.pdf",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&target);
    let events = core.dispatch(Command::ExportReportPdf {
        report: "Invoice".into(),
        path: target.clone(),
    });
    assert_eq!(code(&events), FailureCode::Unsupported);
    let reason = events
        .iter()
        .find_map(|event| match event {
            Event::Failed { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .expect("the command fails");
    assert!(reason.contains("PDF writer"), "{reason}");
    assert!(!target.exists(), "a refused export creates no target file");
}
