//! ConvertDatabase command contract (phase 109, step 109.1; roadmap
//! §19 stage 3).
//!
//! Cross-format conversion is one bus command like every user-visible
//! action: the open source's schema, rows and relationships move into a
//! new file of the requested family, the design sidecar follows the new
//! name, and the source stays untouched and open. RED state:
//! `Command::ConvertDatabase` and `Event::DatabaseConverted` do not
//! exist yet — the suite fails to compile until the command lands.

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::failure::FailureCode;
use datacraft_core::port::{DatabaseFormat, MockPort};
use datacraft_core::schema::SchemaDocument;

fn scratch(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "datacraft-core-convert-{}-{name}",
        std::process::id()
    ))
}

struct Scratch(Vec<std::path::PathBuf>);

impl Scratch {
    fn of(paths: Vec<std::path::PathBuf>) -> Self {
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

/// Extracts the failure code of the first `Failed` event.
fn failure_of(events: &[Event]) -> FailureCode {
    events
        .iter()
        .find_map(|event| match event {
            Event::Failed { code, .. } => Some(*code),
            _ => None,
        })
        .expect("the dispatch answers a Failed event")
}

/// The failure reason of the first `Failed` event.
fn failure_reason(events: &[Event]) -> String {
    events
        .iter()
        .find_map(|event| match event {
            Event::Failed { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .expect("the dispatch answers a Failed event")
}

fn opened_core(port: MockPort, source: &std::path::Path) -> Core {
    let mut core = Core::new(Box::new(port));
    let events = core.dispatch(Command::OpenDatabase {
        path: source.to_path_buf(),
        password: None,
        source: None,
    });
    assert!(
        matches!(events.first(), Some(Event::DatabaseOpened { .. })),
        "{events:?}"
    );
    core
}

#[test]
fn conversion_requires_an_open_database() {
    let mut core = Core::new(Box::new(MockPort::new()));
    let events = core.dispatch(Command::ConvertDatabase {
        path: scratch("target.sqlite"),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(failure_of(&events), FailureCode::NoDatabase);
}

#[test]
fn converting_to_the_open_format_answers_the_save_as_hint() {
    let source = scratch("already-jet4.mdb");
    let _guard = Scratch::of(vec![source.clone()]);
    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: scratch("target.mdb"),
        format: DatabaseFormat::Jet4,
    });
    assert_eq!(failure_of(&events), FailureCode::InvalidInput, "{events:?}");
    let reason = failure_reason(&events);
    assert!(
        reason.contains("save a copy"),
        "the refusal names the same-format alternative: {reason}"
    );
}

#[test]
fn csv_and_jet3_sources_are_outside_the_conversion_scope() {
    for (format, target) in [
        (DatabaseFormat::Csv, DatabaseFormat::Jet4),
        (DatabaseFormat::Jet3, DatabaseFormat::Sqlite),
    ] {
        let source = scratch("scope-source.mock");
        let _guard = Scratch::of(vec![source.clone()]);
        let mut port = MockPort::new();
        port.with_reported_format(format);
        let mut core = opened_core(port, &source);
        let events = core.dispatch(Command::ConvertDatabase {
            path: scratch("scope-target.file"),
            format: target,
        });
        assert_eq!(failure_of(&events), FailureCode::Unsupported, "{events:?}");
    }
}

#[test]
fn an_existing_target_file_refuses_before_the_port_runs() {
    let source = scratch("exists-source.mdb");
    let target = scratch("exists-target.sqlite");
    let _guard = Scratch::of(vec![source.clone(), target.clone()]);
    std::fs::write(&target, b"stale bytes").expect("the stale target exists");
    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(failure_of(&events), FailureCode::InvalidInput, "{events:?}");
}

#[test]
fn target_suffix_conflicts_answer_before_the_port() {
    let source = scratch("suffix-source.mdb");
    let _guard = Scratch::of(vec![source.clone()]);
    let mut core = opened_core(MockPort::new(), &source);
    // A SQLite target carrying the other family's extension conflicts;
    // a Jet4 target with `.accdb` would be refused as same-format
    // before the suffix is even judged.
    let events = core.dispatch(Command::ConvertDatabase {
        path: scratch("suffix-target.mdb"),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(failure_of(&events), FailureCode::InvalidInput, "{events:?}");
    let reason = failure_reason(&events);
    assert!(
        reason.contains("rename the file"),
        "the refusal names the way out: {reason}"
    );
}

#[test]
fn a_stemless_target_refuses_before_the_port() {
    let source = scratch("stemless-source.mdb");
    let _guard = Scratch::of(vec![source.clone()]);
    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: std::path::PathBuf::new(),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(failure_of(&events), FailureCode::InvalidInput, "{events:?}");
    let reason = failure_reason(&events);
    assert!(
        reason.contains("file name"),
        "the refusal names the missing name: {reason}"
    );
}

#[test]
fn a_broken_source_sidecar_refuses_upfront() {
    let source = scratch("broken-sidecar.mdb");
    let sidecar = source.with_extension("datacraft");
    let _guard = Scratch::of(vec![source.clone(), sidecar.clone()]);
    std::fs::write(&sidecar, b"not json at all").expect("the broken sidecar exists");
    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: scratch("broken-target.sqlite"),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(
        failure_of(&events),
        FailureCode::DesignDocument,
        "{events:?}"
    );
}

#[test]
fn the_sidecar_follows_the_converted_name() {
    let source = scratch("follow-source.mdb");
    let target = scratch("follow-target.sqlite");
    let source_sidecar = source.with_extension("datacraft");
    let target_sidecar = target.with_extension("datacraft");
    let _guard = Scratch::of(vec![
        source.clone(),
        target.clone(),
        source_sidecar.clone(),
        target_sidecar.clone(),
    ]);
    let mut core = opened_core(MockPort::new(), &source);
    core.dispatch(Command::CreateReport {
        name: "Weekly".into(),
    });
    let saved = core.dispatch(Command::SaveDesignDocument {
        path: source_sidecar.clone(),
    });
    assert!(
        !saved
            .iter()
            .any(|event| matches!(event, Event::Failed { .. })),
        "{saved:?}"
    );
    let before = std::fs::read(&source_sidecar).expect("the source sidecar exists");

    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(
        events,
        vec![Event::DatabaseConverted {
            path: target.clone(),
            format: DatabaseFormat::Sqlite,
        }],
        "{events:?}"
    );
    // The source sidecar is untouched; the target sidecar carries the
    // designs under the converted name.
    assert_eq!(
        std::fs::read(&source_sidecar).expect("the source sidecar survives"),
        before,
        "the source sidecar stays byte-identical"
    );
    let followed =
        std::fs::read_to_string(&target_sidecar).expect("the sidecar followed the converted name");
    let document =
        SchemaDocument::from_json(&followed).expect("the followed sidecar is a valid document");
    let expected_stem = target
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .expect("the target has a stem");
    assert_eq!(document.database_name, expected_stem);
    assert_eq!(document.reports.len(), 1, "the designs travelled");
}

#[test]
fn without_a_source_sidecar_the_target_carries_none() {
    let source = scratch("bare-source.mdb");
    let target = scratch("bare-target.sqlite");
    let target_sidecar = target.with_extension("datacraft");
    let _guard = Scratch::of(vec![source.clone(), target.clone(), target_sidecar.clone()]);
    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    assert!(
        matches!(events.as_slice(), [Event::DatabaseConverted { .. }]),
        "{events:?}"
    );
    assert!(
        !target_sidecar.exists(),
        "no source sidecar means no followed sidecar"
    );
}

#[test]
fn a_port_refusal_answers_failed_and_follows_nothing() {
    let source = scratch("port-fail-source.mdb");
    let target = scratch("port-fail-target.sqlite");
    let target_sidecar = target.with_extension("datacraft");
    let source_sidecar = source.with_extension("datacraft");
    let _guard = Scratch::of(vec![
        source.clone(),
        target.clone(),
        source_sidecar.clone(),
        target_sidecar.clone(),
    ]);
    let source_stem = source
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .expect("the source has a stem");
    SchemaDocument::new(source_stem)
        .save(&source_sidecar)
        .expect("the sidecar saves");
    let mut port = MockPort::new();
    port.with_convert_failure("the target driver declined");
    let mut core = opened_core(port, &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(failure_of(&events), FailureCode::Port, "{events:?}");
    assert!(
        !target_sidecar.exists(),
        "a failed conversion follows no sidecar"
    );
}

#[test]
fn an_ace_target_answers_the_creation_boundary() {
    let source = scratch("ace-target-source.mdb");
    let _guard = Scratch::of(vec![source.clone()]);
    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: scratch("ace-target.accdb"),
        format: DatabaseFormat::Ace,
    });
    assert_eq!(failure_of(&events), FailureCode::Unsupported, "{events:?}");
    let reason = failure_reason(&events);
    assert!(
        reason.contains("Jet4 or SQLite"),
        "the refusal names the creatable families: {reason}"
    );
}

#[test]
fn a_failed_sidecar_follow_rolls_the_target_back() {
    let source = scratch("rollback-source.mdb");
    let target = scratch("rollback-target.sqlite");
    let target_sidecar = target.with_extension("datacraft");
    let source_sidecar = source.with_extension("datacraft");
    let _guard = Scratch::of(vec![source.clone(), target.clone(), source_sidecar.clone()]);
    SchemaDocument::new(
        source
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .expect("the source has a stem"),
    )
    .save(&source_sidecar)
    .expect("the sidecar saves");
    // The follow cannot write: the sibling sidecar path is a directory.
    std::fs::create_dir(&target_sidecar).expect("the blocking directory exists");

    let mut core = opened_core(MockPort::new(), &source);
    let events = core.dispatch(Command::ConvertDatabase {
        path: target.clone(),
        format: DatabaseFormat::Sqlite,
    });
    assert_eq!(failure_of(&events), FailureCode::Io, "{events:?}");
    let reason = failure_reason(&events);
    assert!(
        reason.contains("removed"),
        "the answer reports the rollback: {reason}"
    );
    assert!(
        !target.exists(),
        "the failed follow removes the converted file"
    );
    std::fs::remove_dir(&target_sidecar).expect("the blocking directory cleans up");
}
