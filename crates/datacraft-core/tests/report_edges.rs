//! Report design reducers — the edge branches (step 10.4, item H31;
//! phase 24 coverage gate). The primary canvas contract lives in
//! `report_design.rs`; this file pins the arms it leaves open: the
//! content reducer for every control kind that carries content (label,
//! button caption, bound field — including the clear — and the embedded
//! subform), the binding whitelist's dangling-source and unknown-field
//! refusals, and the "no database" / unknown-object answers of the
//! reducers that had no refusal test yet.

use std::path::PathBuf;

use datacraft_core::canvas::Rect;
use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::form::{ControlDef, ControlKind, ControlProperties};
use datacraft_core::port::MockPort;
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind, TableDef};

fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("id", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("name", FieldKind::Text { max_len: 50 }),
            FieldDef::new("active", FieldKind::Boolean { tri_state: false }),
        ],
    )
}

fn opened(tables: Vec<TableDef>) -> Core {
    let mut core = Core::new(Box::new(MockPort::with_tables(tables)));
    core.dispatch(Command::OpenDatabase {
        path: PathBuf::from("shop.mdb"),
        password: None,
        source: None,
    });
    core.dispatch(Command::CreateReport {
        name: "Weekly".into(),
    });
    core
}

fn control(name: &str, kind: ControlKind) -> ControlDef {
    ControlDef {
        name: name.into(),
        kind,
        rect: Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 24.0,
        },
        properties: ControlProperties::default(),
    }
}

fn reason(events: &[Event]) -> String {
    match events {
        [Event::Failed { reason, .. }] => reason.clone(),
        other => panic!("expected a single Failed event, got {other:?}"),
    }
}

fn place(core: &mut Core, name: &str, kind: ControlKind) {
    let events = core.dispatch(Command::AddReportControl {
        report: "Weekly".into(),
        control: control(name, kind),
    });
    assert!(
        matches!(events.as_slice(), [Event::ReportControlAdded { .. }]),
        "the control is placed: {events:?}"
    );
}

/// The content reducer refuses without an open database before it looks
/// at any name.
#[test]
fn report_content_without_a_database_is_refused() {
    let mut core = Core::new(Box::new(MockPort::new()));
    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "title".into(),
        value: "Sales".into(),
    });
    assert!(reason(&events).contains("no database"), "{events:?}");
}

/// Grouping refuses without an open database — the ungrouping case
/// included, which would otherwise be a silent no-op.
#[test]
fn report_grouping_without_a_database_is_refused() {
    let mut core = Core::new(Box::new(MockPort::new()));
    let events = core.dispatch(Command::SetReportGrouping {
        report: "Weekly".into(),
        group_by: None,
    });
    assert!(reason(&events).contains("no database"), "{events:?}");
}

/// The content reducer names the report and the control it cannot find.
#[test]
fn report_content_names_the_missing_report_and_control() {
    let mut core = opened(vec![customers()]);
    place(
        &mut core,
        "title",
        ControlKind::Label { text: "old".into() },
    );

    let events = core.dispatch(Command::SetReportControlContent {
        report: "Ghost".into(),
        control: "title".into(),
        value: "Sales".into(),
    });
    assert!(
        reason(&events).contains("report \"Ghost\" not found"),
        "{events:?}"
    );

    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "ghost".into(),
        value: "Sales".into(),
    });
    assert!(
        reason(&events).contains("control \"ghost\" not found"),
        "{events:?}"
    );
}

/// Moving a control inside a report that does not exist names the report.
#[test]
fn moving_a_control_in_an_unknown_report_is_refused() {
    let mut core = opened(vec![customers()]);
    let events = core.dispatch(Command::SetReportControlRect {
        report: "Ghost".into(),
        control: "title".into(),
        rect: Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        },
    });
    assert!(
        reason(&events).contains("report \"Ghost\" not found"),
        "{events:?}"
    );
}

/// Deleting a control inside a report that does not exist names the
/// report.
#[test]
fn deleting_a_control_in_an_unknown_report_is_refused() {
    let mut core = opened(vec![customers()]);
    let events = core.dispatch(Command::DeleteReportControl {
        report: "Ghost".into(),
        control: "title".into(),
    });
    assert!(
        reason(&events).contains("report \"Ghost\" not found"),
        "{events:?}"
    );
}

/// A control placed after its source table was dropped is refused: the
/// binding whitelist cannot validate the field without the table.
#[test]
fn a_binding_after_its_source_was_dropped_names_the_table() {
    let mut core = opened(vec![customers()]);
    core.dispatch(Command::SetReportSource {
        report: "Weekly".into(),
        table: "Customers".into(),
    });
    core.dispatch(Command::DropTable {
        table: "Customers".into(),
    });

    let events = core.dispatch(Command::AddReportControl {
        report: "Weekly".into(),
        control: control(
            "nameBox",
            ControlKind::TextBox {
                bound_field: Some("name".into()),
            },
        ),
    });
    let message = reason(&events);
    assert!(message.contains("source table"), "{message}");
    assert!(message.contains("not found"), "{message}");
}

/// Grouping after the source table was dropped names the vanished
/// source instead of filtering on nothing.
#[test]
fn grouping_after_its_source_was_dropped_names_the_table() {
    let mut core = opened(vec![customers()]);
    core.dispatch(Command::SetReportSource {
        report: "Weekly".into(),
        table: "Customers".into(),
    });
    core.dispatch(Command::DropTable {
        table: "Customers".into(),
    });

    let events = core.dispatch(Command::SetReportGrouping {
        report: "Weekly".into(),
        group_by: Some("name".into()),
    });
    let message = reason(&events);
    assert!(message.contains("source table"), "{message}");
    assert!(message.contains("not found"), "{message}");
}

/// A bound field the source table does not carry is refused at
/// placement time, naming the field.
#[test]
fn an_unknown_bound_field_is_refused_at_placement() {
    let mut core = opened(vec![customers()]);
    core.dispatch(Command::SetReportSource {
        report: "Weekly".into(),
        table: "Customers".into(),
    });
    let events = core.dispatch(Command::AddReportControl {
        report: "Weekly".into(),
        control: control(
            "ghostBox",
            ControlKind::TextBox {
                bound_field: Some("ghost".into()),
            },
        ),
    });
    let message = reason(&events);
    assert!(message.contains("field \"ghost\" not found"), "{message}");
}

/// A check box binding is validated on placement and cleared through the
/// content reducer; a button caption is content in the same sense.
#[test]
fn checkbox_bindings_and_button_captions_are_content() {
    let mut core = opened(vec![customers()]);
    core.dispatch(Command::SetReportSource {
        report: "Weekly".into(),
        table: "Customers".into(),
    });
    place(
        &mut core,
        "flag",
        ControlKind::CheckBox {
            bound_field: Some("active".into()),
        },
    );
    place(
        &mut core,
        "go",
        ControlKind::Button {
            caption: "Go".into(),
            action: None,
        },
    );

    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "flag".into(),
        value: "  ".into(),
    });
    assert!(
        matches!(events.as_slice(), [Event::ReportControlContentSet { .. }]),
        "{events:?}"
    );
    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "go".into(),
        value: "Print".into(),
    });
    assert!(
        matches!(events.as_slice(), [Event::ReportControlContentSet { .. }]),
        "{events:?}"
    );

    let report = &core.inspect().database.unwrap().reports[0];
    match &report.controls[0].kind {
        ControlKind::CheckBox { bound_field } => {
            assert_eq!(*bound_field, None, "the empty value clears the binding");
        }
        other => panic!("expected a check box, got {other:?}"),
    }
    match &report.controls[1].kind {
        ControlKind::Button { caption, .. } => {
            assert_eq!(caption, "Print", "the caption carries the content");
        }
        other => panic!("expected a button, got {other:?}"),
    }
}

/// A combo box binding follows the same content rule as a text box.
#[test]
fn a_combobox_binding_is_content() {
    let mut core = opened(vec![customers()]);
    core.dispatch(Command::SetReportSource {
        report: "Weekly".into(),
        table: "Customers".into(),
    });
    place(
        &mut core,
        "pick",
        ControlKind::ComboBox {
            bound_field: Some("name".into()),
            row_source: String::new(),
            display_field: String::new(),
        },
    );
    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "pick".into(),
        value: "id".into(),
    });
    assert!(
        matches!(events.as_slice(), [Event::ReportControlContentSet { .. }]),
        "{events:?}"
    );
    let report = &core.inspect().database.unwrap().reports[0];
    match &report.controls[0].kind {
        ControlKind::ComboBox { bound_field, .. } => {
            assert_eq!(*bound_field, Some("id".to_owned()));
        }
        other => panic!("expected a combo box, got {other:?}"),
    }
}

/// An embedded subform must name an existing form: an empty value and an
/// unknown name are both refused, a known form is stored trimmed.
#[test]
fn a_subform_content_must_name_an_existing_form() {
    let mut core = opened(vec![customers()]);
    place(
        &mut core,
        "sub",
        ControlKind::SubForm {
            form: String::new(),
        },
    );

    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "sub".into(),
        value: "   ".into(),
    });
    let message = reason(&events);
    assert!(message.contains("subform"), "{message}");
    assert!(message.contains("not found"), "{message}");

    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "sub".into(),
        value: "Ghost".into(),
    });
    assert!(reason(&events).contains("Ghost"), "{events:?}");

    core.dispatch(Command::CreateForm {
        name: "Detail".into(),
    });
    let events = core.dispatch(Command::SetReportControlContent {
        report: "Weekly".into(),
        control: "sub".into(),
        value: "  Detail  ".into(),
    });
    assert!(
        matches!(events.as_slice(), [Event::ReportControlContentSet { .. }]),
        "{events:?}"
    );
    let report = &core.inspect().database.unwrap().reports[0];
    match &report.controls[0].kind {
        ControlKind::SubForm { form } => {
            assert_eq!(form, "Detail", "the embedded form is stored trimmed");
        }
        other => panic!("expected a subform, got {other:?}"),
    }
}
