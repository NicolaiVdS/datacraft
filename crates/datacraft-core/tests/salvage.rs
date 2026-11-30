//! Salvage command contract (phase 112, step 112.2; roadmap §10).
//!
//! `SalvageDatabase` is path-based: it needs no open session (a damaged file
//! usually refuses the ordinary open), the source is read-only, and the
//! report locates every damaged page. The backend owns the scan; the mock
//! pins the bus shape.

use datacraft_core::command::{Command, SalvageRequest};
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::failure::FailureCode;
use datacraft_core::port::MockPort;
use datacraft_core::salvage::{PageKind, SalvageReport, SalvagedTable};

fn report() -> SalvageReport {
    let mut report = SalvageReport::new(
        std::path::PathBuf::from("broken.mdb"),
        datacraft_core::port::DatabaseFormat::Jet4,
        Some(std::path::PathBuf::from("rescued.mdb")),
        5,
    );
    report.push_finding(3, PageKind::Data, "record 1 offset beyond the page");
    report.push_table(SalvagedTable {
        name: "Items".into(),
        name_is_derived: false,
        tdef_page: 2,
        recovered_rows: 4,
        damaged_pages: vec![3],
        row_findings: Vec::new(),
        row_findings_truncated: false,
    });
    report
}

#[test]
fn a_salvage_run_needs_no_open_session_and_returns_the_report() {
    let mut port = MockPort::new();
    port.with_salvage_report(report());
    let mut core = Core::new(Box::new(port));

    let events = core.dispatch(Command::SalvageDatabase(SalvageRequest {
        path: "broken.mdb".into(),
        target: Some("rescued.mdb".into()),
    }));

    let [Event::DatabaseSalvaged(report)] = events.as_slice() else {
        panic!("expected one DatabaseSalvaged event, got {events:?}");
    };
    assert_eq!(report.source, std::path::PathBuf::from("broken.mdb"));
    assert_eq!(report.target, Some(std::path::PathBuf::from("rescued.mdb")));
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].page, 3);
    assert_eq!(report.findings[0].kind, PageKind::Data);
    assert_eq!(report.tables.len(), 1);
    assert_eq!(report.recovered_rows, 4);
    assert_eq!(report.pages_scanned, 5);
}

#[test]
fn a_report_only_run_carries_no_target() {
    let mut port = MockPort::new();
    port.with_salvage_report(SalvageReport::new(
        "broken.accdb".into(),
        datacraft_core::port::DatabaseFormat::Jet4,
        None,
        1,
    ));
    let mut core = Core::new(Box::new(port));

    let events = core.dispatch(Command::SalvageDatabase(SalvageRequest {
        path: "broken.accdb".into(),
        target: None,
    }));

    let [Event::DatabaseSalvaged(report)] = events.as_slice() else {
        panic!("expected one DatabaseSalvaged event, got {events:?}");
    };
    assert!(report.target.is_none());
    assert_eq!(report.recovered_rows, 0);
}

#[test]
fn a_backend_refusal_surfaces_as_a_port_failure() {
    let mut port = MockPort::new();
    port.with_salvage_failure("the source is not a database file");
    let mut core = Core::new(Box::new(port));

    let events = core.dispatch(Command::SalvageDatabase(SalvageRequest {
        path: "notes.txt".into(),
        target: None,
    }));

    let [Event::Failed { code, reason, .. }] = events.as_slice() else {
        panic!("expected one Failed event, got {events:?}");
    };
    assert_eq!(*code, FailureCode::Port);
    assert!(reason.contains("not a database file"), "{reason}");
}
