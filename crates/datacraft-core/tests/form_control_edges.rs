//! Edge contracts of the placed-control handlers (forms/controls.rs).
//!
//! The happy paths live in `control_content`, `form_control_data` and
//! `control_order`; this suite pins the refusal branches: no open
//! database, unknown form/control, the per-kind content slots, the
//! subform whitelist, the combo display-field gate (table and query
//! sources) and the empty filter criteria. Every test asserts on state or
//! a precise reason, never on a UI detail.

use std::path::PathBuf;

use datacraft_core::canvas::Rect;
use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::failure::FailureCode;
use datacraft_core::form::{ButtonAction, ControlData, ControlDef, ControlKind, SetControlData};
use datacraft_core::port::MockPort;
use datacraft_core::qbe::{QbeRow, QbeValue};
use datacraft_core::schema::{FieldDef, FieldKind, TableDef};

fn customers() -> TableDef {
    TableDef::new(
        "Customers",
        vec![
            FieldDef::new("name", FieldKind::Text { max_len: 50 }),
            FieldDef::new("active", FieldKind::Boolean { tri_state: false }),
        ],
    )
}

fn control(name: &str, kind: ControlKind, y: f32) -> ControlDef {
    ControlDef {
        name: name.into(),
        kind,
        rect: Rect {
            x: 8.0,
            y,
            width: 120.0,
            height: 24.0,
        },
        properties: datacraft_core::form::ControlProperties::default(),
    }
}

fn opened() -> Core {
    let mut core = Core::new(Box::new(MockPort::with_tables(vec![customers()])));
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

fn add(core: &mut Core, control: ControlDef) {
    let events = core.dispatch(Command::AddFormControl {
        form: "Card".into(),
        control,
    });
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Failed { .. })),
        "{events:?}"
    );
}

fn set_content(core: &mut Core, control: &str, value: &str) -> Vec<Event> {
    core.dispatch(Command::SetFormControlContent {
        form: "Card".into(),
        control: control.into(),
        value: value.into(),
    })
}

fn set_data(core: &mut Core, control: &str, data: ControlData) -> Vec<Event> {
    core.dispatch(Command::SetFormControlData(SetControlData {
        form: "Card".into(),
        control: control.into(),
        data,
    }))
}

fn combo_source(core: &mut Core, control: &str, source: &str, field: &str) -> Vec<Event> {
    set_data(
        core,
        control,
        ControlData::ComboSource {
            row_source: source.into(),
            display_field: field.into(),
        },
    )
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

fn kind(core: &Core, control: &str) -> ControlKind {
    core.inspect()
        .database
        .expect("database")
        .forms
        .iter()
        .find(|form| form.name == "Card")
        .expect("form")
        .controls
        .iter()
        .find(|placed| placed.name == control)
        .expect("control")
        .kind
        .clone()
}

#[test]
fn content_and_data_commands_require_an_open_database() {
    let mut core = Core::new(Box::new(MockPort::new()));
    let content = core.dispatch(Command::SetFormControlContent {
        form: "Card".into(),
        control: "C1".into(),
        value: "x".into(),
    });
    assert_eq!(failed_code(&content), FailureCode::NoDatabase);
    assert!(failed_reason(&content).contains("no database"));
    let data = core.dispatch(Command::SetFormControlData(SetControlData {
        form: "Card".into(),
        control: "C1".into(),
        data: ControlData::ComboSource {
            row_source: "Customers".into(),
            display_field: "name".into(),
        },
    }));
    assert_eq!(failed_code(&data), FailureCode::NoDatabase);
}

#[test]
fn content_edits_name_unknown_forms_and_controls() {
    let mut core = opened();
    add(
        &mut core,
        control("C1", ControlKind::Label { text: "x".into() }, 8.0),
    );
    let form = core.dispatch(Command::SetFormControlContent {
        form: "Ghost".into(),
        control: "C1".into(),
        value: "x".into(),
    });
    assert_eq!(failed_code(&form), FailureCode::NotFound);
    assert!(failed_reason(&form).to_lowercase().contains("ghost"));
    let control = set_content(&mut core, "ghost", "x");
    assert_eq!(failed_code(&control), FailureCode::NotFound);
    assert!(failed_reason(&control).to_lowercase().contains("ghost"));
}

#[test]
fn every_control_kind_keeps_its_content_slot() {
    let mut core = opened();
    add(
        &mut core,
        control("L", ControlKind::Label { text: "old".into() }, 8.0),
    );
    add(
        &mut core,
        control(
            "B",
            ControlKind::Button {
                caption: "old".into(),
                action: None,
            },
            40.0,
        ),
    );
    add(
        &mut core,
        control("K", ControlKind::CheckBox { bound_field: None }, 72.0),
    );
    add(
        &mut core,
        control(
            "Q",
            ControlKind::ComboBox {
                bound_field: None,
                row_source: String::new(),
                display_field: String::new(),
            },
            104.0,
        ),
    );
    core.dispatch(Command::CreateForm {
        name: "Target".into(),
    });
    add(
        &mut core,
        control(
            "S",
            ControlKind::SubForm {
                form: String::new(),
            },
            136.0,
        ),
    );

    for (name, value) in [("L", "Hello"), ("B", "Run"), ("K", "active"), ("Q", "name")] {
        let events = set_content(&mut core, name, value);
        assert_eq!(
            events,
            vec![Event::ControlContentSet {
                form: "Card".into(),
                control: name.into(),
            }],
            "{name}"
        );
    }
    assert!(matches!(
        kind(&core, "L"),
        ControlKind::Label { text } if text == "Hello"
    ));
    assert!(matches!(
        kind(&core, "B"),
        ControlKind::Button { caption, .. } if caption == "Run"
    ));
    assert!(matches!(
        kind(&core, "K"),
        ControlKind::CheckBox { bound_field: Some(field) } if field == "active"
    ));
    assert!(matches!(
        kind(&core, "Q"),
        ControlKind::ComboBox { bound_field: Some(field), .. } if field == "name"
    ));

    let events = set_content(&mut core, "S", "Target");
    assert_eq!(
        events,
        vec![Event::ControlContentSet {
            form: "Card".into(),
            control: "S".into(),
        }]
    );
    assert!(matches!(
        kind(&core, "S"),
        ControlKind::SubForm { form } if form == "Target"
    ));
}

#[test]
fn a_subform_content_must_name_an_existing_form() {
    let mut core = opened();
    add(
        &mut core,
        control(
            "S",
            ControlKind::SubForm {
                form: String::new(),
            },
            8.0,
        ),
    );
    let empty = set_content(&mut core, "S", "   ");
    assert_eq!(failed_code(&empty), FailureCode::InvalidInput);
    assert!(failed_reason(&empty).contains("subform"));
    let unknown = set_content(&mut core, "S", "Ghost");
    assert_eq!(failed_code(&unknown), FailureCode::InvalidInput);
    assert!(failed_reason(&unknown).contains("Ghost"));
    assert!(matches!(
        kind(&core, "S"),
        ControlKind::SubForm { form } if form.is_empty()
    ));
}

fn pick(core: &mut Core, name: &str) {
    add(
        core,
        control(
            name,
            ControlKind::ComboBox {
                bound_field: None,
                row_source: String::new(),
                display_field: String::new(),
            },
            8.0,
        ),
    );
}

#[test]
fn a_combo_source_needs_a_display_field() {
    let mut core = opened();
    pick(&mut core, "Pick");
    let table = combo_source(&mut core, "Pick", "Customers", "  ");
    assert_eq!(failed_code(&table), FailureCode::InvalidInput);
    assert!(failed_reason(&table).contains("display field"), "{table:?}");
    // A non-table source takes the query branch; the empty field is
    // refused before the query is resolved.
    let query = combo_source(&mut core, "Pick", "Missing", "");
    assert_eq!(failed_code(&query), FailureCode::InvalidInput);
    assert!(failed_reason(&query).contains("display field"));
}

#[test]
fn a_saved_query_is_a_valid_combo_source() {
    let mut core = opened();
    pick(&mut core, "Pick");
    core.dispatch(Command::CreateQuery {
        name: "Pick".into(),
    });
    for (row, value) in [
        (QbeRow::Table, QbeValue::Text("Customers".into())),
        (QbeRow::Field, QbeValue::Text("name".into())),
    ] {
        core.dispatch(Command::SetQbeCell {
            query: "Pick".into(),
            row,
            col: 0,
            value,
        });
    }
    let events = combo_source(&mut core, "Pick", "pick", "name");
    assert_eq!(
        events,
        vec![Event::ControlDataSet {
            form: "Card".into(),
            control: "Pick".into(),
        }]
    );
    match kind(&core, "Pick") {
        ControlKind::ComboBox {
            row_source,
            display_field,
            ..
        } => {
            assert_eq!(row_source, "Pick", "the query name is canonical");
            assert_eq!(display_field, "name");
        }
        other => panic!("expected a combo box, got {other:?}"),
    }

    let unknown = combo_source(&mut core, "Pick", "Pick", "ghost");
    assert_eq!(failed_code(&unknown), FailureCode::InvalidInput);
    assert!(failed_reason(&unknown).contains("ghost"));
}

#[test]
fn a_query_that_fails_to_run_rejects_the_source() {
    let mut core = opened();
    pick(&mut core, "Pick");
    // A saved query without a source table resolves by name but cannot
    // execute — the engine's reason travels unchanged into the refusal.
    core.dispatch(Command::CreateQuery {
        name: "Pick".into(),
    });
    let events = combo_source(&mut core, "Pick", "Pick", "name");
    assert_eq!(failed_code(&events), FailureCode::InvalidInput);
    assert!(failed_reason(&events).contains("source table"));
    assert!(matches!(
        kind(&core, "Pick"),
        ControlKind::ComboBox { row_source, .. } if row_source.is_empty()
    ));
}

#[test]
fn control_data_edits_name_unknown_forms_and_controls() {
    let mut core = opened();
    let form = core.dispatch(Command::SetFormControlData(SetControlData {
        form: "Ghost".into(),
        control: "Pick".into(),
        data: ControlData::ComboSource {
            row_source: "Customers".into(),
            display_field: "name".into(),
        },
    }));
    assert_eq!(failed_code(&form), FailureCode::NotFound);
    assert!(failed_reason(&form).to_lowercase().contains("ghost"));
    let unknown = combo_source(&mut core, "ghost", "Customers", "name");
    assert_eq!(failed_code(&unknown), FailureCode::NotFound);
    assert!(failed_reason(&unknown).to_lowercase().contains("ghost"));
}

#[test]
fn a_filter_button_needs_criteria() {
    let mut core = opened();
    add(
        &mut core,
        control(
            "Go",
            ControlKind::Button {
                caption: "Go".into(),
                action: None,
            },
            8.0,
        ),
    );
    let events = set_data(
        &mut core,
        "Go",
        ControlData::Button {
            action: Some(ButtonAction::ApplyFilter {
                criteria: "   ".into(),
            }),
        },
    );
    assert_eq!(failed_code(&events), FailureCode::InvalidInput);
    assert!(failed_reason(&events).contains("criteria"));
    assert!(matches!(
        kind(&core, "Go"),
        ControlKind::Button { action: None, .. }
    ));
}
