//! The UI print seam (phase 150, step 150.6; ADR-11, item M178).

use std::sync::{Arc, Mutex};

use datacraft_core::command::Command;
use datacraft_core::event::Event;
use datacraft_core::form::{ControlDef, ControlKind};
use datacraft_core::pdf::PrintJob;
use datacraft_core::port::MockPort;
use datacraft_core::schema::{FieldDef, FieldKind, FieldValue, TableDef};
use datacraft_ui::app::App;
use datacraft_ui::print_host::PrintHost;

#[derive(Default)]
struct Recorder(Arc<Mutex<Option<PrintJob>>>);

impl PrintHost for Recorder {
    fn submit(&self, job: &PrintJob) -> Result<(), String> {
        *self.0.lock().expect("lock") = Some(job.clone());
        Ok(())
    }
}

fn report_app() -> App {
    let table = TableDef::new(
        "Customers",
        vec![FieldDef::new("Name", FieldKind::Text { max_len: 30 })],
    );
    let mut port = MockPort::with_tables(vec![table]);
    port.with_row_data(
        "Customers",
        vec![
            vec![FieldValue::Text("Ada".into())],
            vec![FieldValue::Text("Grace".into())],
        ],
    );
    let mut app = App::new(Box::new(port));
    app.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    app.dispatch(Command::CreateReport {
        name: "List".into(),
    });
    app.dispatch(Command::SetReportSource {
        report: "List".into(),
        table: "Customers".into(),
    });
    app.dispatch(Command::AddReportControl {
        report: "List".into(),
        control: ControlDef {
            name: "Name".into(),
            kind: ControlKind::TextBox {
                bound_field: Some("Name".into()),
            },
            rect: datacraft_core::canvas::Rect {
                x: 36.0,
                y: 36.0,
                width: 200.0,
                height: 24.0,
            },
            properties: datacraft_core::form::ControlProperties::default(),
        },
    });
    app
}

#[test]
fn the_host_receives_the_rendered_job_with_the_preview_page_count() {
    let recorder = Recorder::default();
    let seen = recorder.0.clone();
    let mut app = report_app();
    app.set_print_host(Box::new(recorder));
    let events = app.print_report("List");
    let job = match events
        .iter()
        .find(|event| matches!(event, Event::ReportPrinted(_)))
    {
        Some(Event::ReportPrinted(job)) => job.clone(),
        other => panic!("expected one print event, got {other:?}"),
    };
    assert_eq!(job.pages, 2, "one page per source record");
    assert_eq!(
        seen.lock().expect("lock").as_ref().map(|job| job.pages),
        Some(2),
        "the host received the same job"
    );
    let _ = std::fs::remove_file(&job.path);
}

#[test]
fn a_headless_app_keeps_the_event_but_has_no_host() {
    let mut app = report_app();
    assert!(!app.print_host_available());
    let events = app.print_report("List");
    let job = match events
        .iter()
        .find(|event| matches!(event, Event::ReportPrinted(_)))
    {
        Some(Event::ReportPrinted(job)) => job.clone(),
        other => panic!("expected one print event, got {other:?}"),
    };
    assert_eq!(job.pages, 2);
    let _ = std::fs::remove_file(&job.path);
}
