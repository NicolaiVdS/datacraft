//! Edge contracts of the sidecar view dispatch (core/views.rs).
//!
//! `views.rs` covers the happy path; this suite pins the refusals and the
//! native (SQLite-shaped) branches: the closed-database gate on every
//! action, non-SELECT statements, unknown names, the native apply/rollback
//! symmetry and tab cleanup on delete. The native port is a thin scripted
//! wrapper over `MockPort` so a test can fail one call and observe the
//! sidecar rollback.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::failure::FailureCode;
use datacraft_core::port::*;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, NumericKind, TableDef};
use datacraft_core::view::ViewCommand;
use datacraft_core::{ObjectId, ObjectKind};

/// What the scripted native view engine should do on the next call.
#[derive(Default)]
struct NativeRecorder {
    fail_create: Option<String>,
    fail_drop: Option<String>,
    calls: Vec<String>,
}

/// A `MockPort` that claims native views and records every call.
struct NativeViewPort {
    inner: MockPort,
    native: Rc<RefCell<NativeRecorder>>,
}

impl datacraft_core::port::DriverPort for NativeViewPort {
    fn driver_id(&self) -> DriverId {
        self.inner.driver_id()
    }
    fn capabilities(&self) -> DriverCapabilities {
        self.inner.capabilities()
    }
    fn open(
        &mut self,
        path: &std::path::Path,
        password: Option<&str>,
    ) -> Result<OpenedDatabase, PortError> {
        self.inner.open(path, password)
    }
    fn close(&mut self) {
        self.inner.close();
    }
}
impl datacraft_core::port::CatalogPort for NativeViewPort {
    fn tables(&self) -> Vec<TableDef> {
        self.inner.tables()
    }
    fn relationships(&self) -> Result<Vec<Relationship>, PortError> {
        self.inner.relationships()
    }
    fn native_views(&self) -> Result<Vec<NativeView>, PortError> {
        self.inner.native_views()
    }
}
impl datacraft_core::port::RowReadPort for NativeViewPort {
    fn read_rows(&self, table: &str, range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        self.inner.read_rows(table, range)
    }
}
impl datacraft_core::port::RowWritePort for NativeViewPort {
    fn insert_row(&mut self, table: &str, values: &[FieldValue]) -> Result<(), PortError> {
        self.inner.insert_row(table, values)
    }
    fn update_row(
        &mut self,
        table: &str,
        row: usize,
        values: &[FieldValue],
    ) -> Result<(), PortError> {
        self.inner.update_row(table, row, values)
    }
    fn delete_row(&mut self, table: &str, row: usize) -> Result<(), PortError> {
        self.inner.delete_row(table, row)
    }
}
impl datacraft_core::port::SchemaPort for NativeViewPort {
    fn create_table(&mut self, definition: &TableDef) -> Result<(), PortError> {
        self.inner.create_table(definition)
    }
    fn drop_table(&mut self, name: &str) -> Result<String, PortError> {
        self.inner.drop_table(name)
    }
    fn supports_native_views(&self) -> bool {
        true
    }
    fn create_native_view(&mut self, name: &str, sql: &str) -> Result<(), PortError> {
        let mut recorder = self.native.borrow_mut();
        recorder.calls.push(format!("create {name} {sql}"));
        match &recorder.fail_create {
            Some(reason) => Err(PortError::WriteFailed {
                detail: reason.clone(),
            }),
            None => Ok(()),
        }
    }
    fn drop_native_view(&mut self, name: &str) -> Result<(), PortError> {
        let mut recorder = self.native.borrow_mut();
        recorder.calls.push(format!("drop {name}"));
        match &recorder.fail_drop {
            Some(reason) => Err(PortError::WriteFailed {
                detail: reason.clone(),
            }),
            None => Ok(()),
        }
    }
}

fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![FieldDef::new(
            "Id",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    )
}

fn closed() -> Core {
    Core::new(Box::new(MockPort::new()))
}

fn view_command(core: &mut Core, action: ViewCommand) -> Vec<Event> {
    core.dispatch(Command::View(action))
}

fn create(core: &mut Core, name: &str, sql: &str) -> Vec<Event> {
    view_command(
        core,
        ViewCommand::Create {
            name: name.into(),
            sql: sql.into(),
        },
    )
}

fn set_sql(core: &mut Core, name: &str, sql: &str) -> Vec<Event> {
    view_command(
        core,
        ViewCommand::SetSql {
            name: name.into(),
            sql: sql.into(),
        },
    )
}

fn delete(core: &mut Core, name: &str) -> Vec<Event> {
    view_command(core, ViewCommand::Delete { name: name.into() })
}

fn failed_code(events: &[Event]) -> FailureCode {
    match events {
        [Event::Failed { code, .. }] => *code,
        other => panic!("expected a single Failed event, got {other:?}"),
    }
}

fn failed_reason(events: &[Event]) -> String {
    match events {
        [Event::Failed { reason, .. }] => reason.clone(),
        other => panic!("expected a single Failed event, got {other:?}"),
    }
}

fn opened_native() -> (Core, Rc<RefCell<NativeRecorder>>) {
    opened_native_with(MockPort::with_tables(vec![customers()]))
}

fn opened_native_with(inner: MockPort) -> (Core, Rc<RefCell<NativeRecorder>>) {
    let native = Rc::new(RefCell::new(NativeRecorder::default()));
    let port = NativeViewPort {
        inner,
        native: Rc::clone(&native),
    };
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: PathBuf::from("shop.sqlite"),
        password: None,
        source: None,
    });
    (core, native)
}

/// A file-owned view with one row, as the SQLite driver would report it.
fn adults_view() -> NativeView {
    NativeView {
        name: "adults".into(),
        sql: "CREATE VIEW adults AS SELECT Id FROM Customers".into(),
        fields: vec![FieldDef::new(
            "Id",
            FieldKind::Number(NumericKind::LongInteger),
        )],
    }
}

fn opened_plain() -> Core {
    let mut core = Core::new(Box::new(MockPort::with_tables(vec![customers()])));
    core.dispatch(Command::OpenDatabase {
        path: PathBuf::from("shop.mdb"),
        password: None,
        source: None,
    });
    core
}

fn views(core: &Core) -> Vec<datacraft_core::snapshot::ViewEntrySnapshot> {
    core.inspect().database.expect("open").views
}

#[test]
fn every_view_action_requires_an_open_database() {
    let mut core = closed();
    for events in [
        create(&mut core, "Active", "SELECT 1"),
        set_sql(&mut core, "Active", "SELECT 1"),
        delete(&mut core, "Active"),
    ] {
        assert_eq!(failed_code(&events), FailureCode::NoDatabase, "{events:?}");
        assert!(failed_reason(&events).contains("no database"));
    }
}

#[test]
fn set_sql_refuses_non_select_and_unknown_views() {
    let mut core = opened_plain();
    create(&mut core, "Active", "SELECT 1 AS one");
    let update = set_sql(&mut core, "Active", "UPDATE Customers SET Id = 2");
    assert_eq!(failed_code(&update), FailureCode::InvalidInput);
    assert!(failed_reason(&update).contains("SELECT"), "{update:?}");
    assert_eq!(
        views(&core)[0].sql,
        "SELECT 1 AS one",
        "the refusal leaves the definition untouched"
    );

    let unknown = set_sql(&mut core, "Ghost", "SELECT 1");
    assert_eq!(failed_code(&unknown), FailureCode::NotFound);
    assert!(failed_reason(&unknown).contains("Ghost"));
}

#[test]
fn delete_names_an_unknown_view() {
    let mut core = opened_plain();
    let events = delete(&mut core, "Ghost");
    assert_eq!(failed_code(&events), FailureCode::NotFound);
    assert!(failed_reason(&events).contains("Ghost"));
}

#[test]
fn a_foreign_view_result_reads_its_rows_and_names_unknown_views() {
    let mut inner = MockPort::with_tables(vec![customers()]);
    inner.with_native_views(vec![adults_view()]);
    inner.with_row_data(
        "adults",
        vec![vec![FieldValue::Integer(7)], vec![FieldValue::Integer(8)]],
    );
    let (core, _native) = opened_native_with(inner);
    let result = core.native_view_result("Adults").expect("the view reads");
    assert_eq!(result.columns, ["Id"]);
    assert_eq!(
        result.rows,
        vec![vec![FieldValue::Integer(7)], vec![FieldValue::Integer(8)]]
    );
    let error = core.native_view_result("Ghost").expect_err("unknown view");
    assert!(error.contains("Ghost"), "{error}");

    let mut inner = MockPort::with_tables(vec![customers()]);
    inner.with_native_views(vec![adults_view()]);
    inner.with_read_failure("row window refused");
    let (core, _native) = opened_native_with(inner);
    let error = core
        .native_view_result("adults")
        .expect_err("the read refusal travels");
    assert!(error.contains("row window refused"), "{error}");
}

#[test]
fn native_views_apply_on_create_change_and_delete() {
    let (mut core, native) = opened_native();
    let events = create(&mut core, "Active", "SELECT 1 AS one");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ViewCreated { .. })),
        "{events:?}"
    );
    let events = set_sql(&mut core, "active", " SELECT 2 AS two ");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ViewChanged { .. })),
        "{events:?}"
    );
    assert_eq!(views(&core)[0].sql, "SELECT 2 AS two");
    let events = delete(&mut core, "ACTIVE");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ViewDeleted { .. })),
        "{events:?}"
    );
    assert!(views(&core).is_empty());
    assert_eq!(
        native.borrow().calls,
        [
            "create Active SELECT 1 AS one",
            "drop Active",
            "create Active SELECT 2 AS two",
            "drop Active",
        ]
    );
}

#[test]
fn a_failing_native_create_rolls_the_sidecar_back() {
    let (mut core, native) = opened_native();
    native.borrow_mut().fail_create = Some("the engine refused the view".into());
    let events = create(&mut core, "Broken", "SELECT 1");
    assert_eq!(failed_code(&events), FailureCode::Port);
    assert!(failed_reason(&events).contains("refused"), "{events:?}");
    assert!(
        views(&core).is_empty(),
        "the sidecar entry is rolled back: {:?}",
        views(&core)
    );
}

#[test]
fn a_failing_native_apply_restores_the_previous_definition() {
    let (mut core, native) = opened_native();
    create(&mut core, "Active", "SELECT 1 AS one");
    native.borrow_mut().calls.clear();

    // The drop fails: the sidecar keeps the old SQL and the old native
    // definition is put back best effort.
    native.borrow_mut().fail_drop = Some("drop refused".into());
    let events = set_sql(&mut core, "Active", "SELECT 2 AS two");
    assert_eq!(failed_code(&events), FailureCode::Port);
    assert_eq!(views(&core)[0].sql, "SELECT 1 AS one");
    assert_eq!(
        native.borrow().calls,
        ["drop Active", "create Active SELECT 1 AS one"]
    );

    // The re-create fails: same rollback through the create leg.
    native.borrow_mut().fail_drop = None;
    native.borrow_mut().fail_create = Some("create refused".into());
    native.borrow_mut().calls.clear();
    let events = set_sql(&mut core, "Active", "SELECT 3 AS three");
    assert_eq!(failed_code(&events), FailureCode::Port);
    assert_eq!(views(&core)[0].sql, "SELECT 1 AS one");
    assert_eq!(
        native.borrow().calls,
        [
            "drop Active",
            "create Active SELECT 3 AS three",
            "create Active SELECT 1 AS one",
        ]
    );
}

#[test]
fn a_failing_native_drop_keeps_the_view_and_its_tab() {
    let (mut core, native) = opened_native();
    create(&mut core, "Active", "SELECT 1 AS one");
    core.dispatch(Command::OpenObject(ObjectId::new(
        ObjectKind::View,
        "Active",
    )));
    assert_eq!(core.inspect().tabs.len(), 1, "a view tab is open");

    native.borrow_mut().fail_drop = Some("drop refused".into());
    let events = delete(&mut core, "Active");
    assert_eq!(failed_code(&events), FailureCode::Port);
    assert_eq!(views(&core).len(), 1, "the sidecar keeps the view");
    assert_eq!(core.inspect().tabs.len(), 1, "the tab stays open");

    native.borrow_mut().fail_drop = None;
    let events = delete(&mut core, "Active");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::TabClosed { .. })),
        "the dependent tab closes: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ViewDeleted { .. })),
        "{events:?}"
    );
    assert!(views(&core).is_empty());
    assert!(core.inspect().tabs.is_empty());
}

impl datacraft_core::port::MaintenancePort for NativeViewPort {}
impl datacraft_core::port::NativeSqlPort for NativeViewPort {}
