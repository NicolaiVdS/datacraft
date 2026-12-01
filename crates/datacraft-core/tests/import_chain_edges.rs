//! The Import File chain over real CSV sources (step 58.1, item M50;
//! phase 96, M127).
//!
//! These tests drive the public command chain end to end: a file on disk
//! is decoded through the shared CSV path (encoding, delimiter, inference),
//! previewed into state, then imported over the ordinary create/insert
//! handlers. Assertions read the snapshot, the events and the stored rows;
//! never the file layer twice. Scratch files are owned by the test and
//! removed by their guard.

use std::path::PathBuf;

use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::failure::FailureCode;
use datacraft_core::import::{CsvEncoding, MAX_TEXT_LEN, PREVIEW_ROWS};
use datacraft_core::port::{DriverCapabilities, MockPort, RowRange};
use datacraft_core::schema::{FieldDef, FieldKind, NumericKind, TableDef};

/// One test-owned scratch directory; the guard removes it on drop, so a
/// failing assertion still leaves no probe files behind.
struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "datacraft-import-chain-{}-{label}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        Self { dir }
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, bytes).expect("write the probe source");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn opened_core() -> Core {
    let mut port = MockPort::with_tables(vec![TableDef::new(
        "Customers",
        vec![FieldDef::new("name", FieldKind::Text { max_len: 50 })],
    )]);
    port.with_capabilities(DriverCapabilities::full());
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    core
}

fn code(events: &[Event]) -> FailureCode {
    events
        .iter()
        .find_map(|event| match event {
            Event::Failed { code, .. } => Some(*code),
            _ => None,
        })
        .expect("the command fails")
}

fn failed_reason(events: &[Event]) -> String {
    events
        .iter()
        .find_map(|event| match event {
            Event::Failed { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .expect("the command fails")
}

fn rows(core: &Core, table: &str) -> Vec<Vec<datacraft_core::schema::FieldValue>> {
    core.read_rows(
        table,
        RowRange {
            start: 0,
            len: usize::MAX,
        },
    )
    .expect("the table reads")
}

/// A Windows-1252 semicolon export previews with the detected dialect,
/// inferred kinds, the file-stem table name and the documented row cap;
/// the source file is only read.
#[test]
fn preview_reports_dialect_kinds_and_the_capped_row_window() {
    let scratch = Scratch::new("preview");
    let mut bytes = b"id;name;day\n1;g\xe4r;2026-01-01\n".to_vec();
    for day in 2..=10 {
        bytes.extend_from_slice(format!("{day};name{day};2026-01-{day:02}\n").as_bytes());
    }
    let source = scratch.write("sales.csv", &bytes);
    let before = std::fs::read(&source).expect("read the source");

    let mut core = opened_core();
    assert!(
        core.dispatch(Command::PreviewImportFile {
            source: source.clone(),
        })
        .is_empty(),
        "a successful preview is state, not an event"
    );

    let preview = core
        .inspect()
        .import_preview
        .expect("the preview lands in state");
    assert_eq!(preview.table, "sales", "the file stem names the table");
    assert_eq!(preview.total_rows, 10);
    assert_eq!(
        preview.rows.len(),
        PREVIEW_ROWS,
        "the preview carries the cap, not the import size"
    );
    assert_eq!(preview.rows[0][1], "gär", "the 1252 byte decoded");
    assert_eq!(preview.fields.len(), 3);
    assert!(matches!(
        preview.fields[0].kind,
        FieldKind::Number(NumericKind::LongInteger)
    ));
    assert!(matches!(
        preview.fields[1].kind,
        FieldKind::Text {
            max_len: MAX_TEXT_LEN
        }
    ));
    assert!(matches!(preview.fields[2].kind, FieldKind::DateTime));

    let dialect = preview.dialect.expect("the CSV path reports a dialect");
    assert_eq!(dialect.encoding, CsvEncoding::Windows1252);
    assert_eq!(dialect.delimiter, b';');
    assert_eq!(
        std::fs::read(&source).expect("read the source again"),
        before,
        "previewing never writes the source"
    );
}

/// A full import creates the table and fills it over the ordinary insert
/// path, then closes the window and drops the preview.
#[test]
fn import_creates_fills_and_closes_the_preview() {
    let scratch = Scratch::new("import");
    let preview_source = scratch.write("preview.csv", b"name\nLena\n");
    let source = scratch.write("imported.csv", b"id,name\n1,Lena\n2,Mika\n");

    let mut core = opened_core();
    core.dispatch(Command::PreviewImportFile {
        source: preview_source,
    });
    assert!(
        core.inspect().import_preview.is_some(),
        "the preview is open"
    );
    core.dispatch(Command::ToggleImportWindow);
    assert!(
        core.inspect().import_window_open,
        "the window is open before the import"
    );

    let events = core.dispatch(Command::ImportFile {
        source,
        table: "Imported".into(),
    });
    assert_eq!(
        events,
        vec![
            Event::TableCreated {
                table: "Imported".into()
            },
            Event::RowInserted {
                table: "Imported".into()
            },
            Event::RowInserted {
                table: "Imported".into()
            },
        ]
    );
    assert_eq!(
        rows(&core, "Imported"),
        vec![
            vec![
                datacraft_core::schema::FieldValue::Integer(1),
                datacraft_core::schema::FieldValue::Text("Lena".into())
            ],
            vec![
                datacraft_core::schema::FieldValue::Integer(2),
                datacraft_core::schema::FieldValue::Text("Mika".into())
            ],
        ]
    );
    assert!(!core.inspect().import_window_open, "a full import closes");
    assert!(core.inspect().import_preview.is_none(), "the preview drops");
}

/// A target name that already exists fails at the create step, before any
/// source row is inserted.
#[test]
fn an_existing_target_table_stops_the_chain_before_the_rows() {
    let scratch = Scratch::new("duplicate");
    let source = scratch.write("people.csv", b"id,name\n1,Lena\n2,Mika\n");
    let mut core = opened_core();

    let events = core.dispatch(Command::ImportFile {
        source,
        table: "Customers".into(),
    });
    assert_eq!(code(&events), FailureCode::Duplicate);
    assert!(failed_reason(&events).contains("Customers"));
    assert!(
        rows(&core, "Customers").is_empty(),
        "a refused create inserts nothing"
    );
}

/// A cell that passes the inference scan but does not fit the inferred
/// kind stops the chain with a precise row-and-field reason; the rows
/// before it stay (Access-like import semantics).
#[test]
fn a_row_that_fails_coercion_names_the_row_and_keeps_earlier_rows() {
    let scratch = Scratch::new("coercion");
    // All three cells are digit-only, so the column infers LongInteger;
    // the middle value overflows i64 and fails the row coercion.
    let source = scratch.write("amounts.csv", b"amount\n5\n99999999999999999999\n7\n");
    let mut core = opened_core();

    let events = core.dispatch(Command::ImportFile {
        source,
        table: "Amounts".into(),
    });
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, Event::TableCreated { .. }))
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, Event::RowInserted { .. }))
            .count(),
        1,
        "only the row before the failure lands"
    );
    let reason = failed_reason(&events);
    assert_eq!(code(&events), FailureCode::InvalidInput);
    assert!(reason.contains("row 2"), "{reason}");
    assert!(reason.contains("\"amount\""), "{reason}");
    assert!(reason.contains("integer"), "{reason}");

    assert_eq!(
        rows(&core, "Amounts"),
        vec![vec![datacraft_core::schema::FieldValue::Integer(5)]]
    );
    assert_eq!(
        core.inspect()
            .database
            .expect("the database stays open")
            .tables
            .iter()
            .find(|table| table.name == "Amounts")
            .expect("the created table stays")
            .fields
            .len(),
        1
    );
}
