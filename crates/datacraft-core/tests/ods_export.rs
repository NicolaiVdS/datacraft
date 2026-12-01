//! .ods table export contract (phase 110, step 110.2; roadmap §11).
//!
//! The same spreadsheet contract as the xlsx writer (phase 110, step
//! 110.1), rendered as an OpenDocument spreadsheet: the field names as
//! the header row, one row per record, numbers (integer, float,
//! currency, decimal) and booleans as native cells, dates/binary/GUID/
//! complex as the datasheet's text. The write is deterministic
//! (byte-identical re-export), an existing target is refused, failures
//! are precise, and every document is read back through calamine's Ods
//! reader — the independent reader, not the writer's own API.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use calamine::{Data, Reader, open_workbook_auto};
use datacraft_core::command::Command;
use datacraft_core::core::Core;
use datacraft_core::event::Event;
use datacraft_core::export::ExportFormat;
use datacraft_core::failure::FailureCode;
use datacraft_core::port::MockPort;
use datacraft_core::present::display_value;
use datacraft_core::schema::{BinaryKind, FieldDef, FieldKind, FieldValue, NumericKind, TableDef};

/// Every scalar family the export has to carry (the phase-99 fixture).
fn orders() -> TableDef {
    TableDef::new(
        "Orders",
        vec![
            FieldDef::new("Name", FieldKind::Text { max_len: 50 }),
            FieldDef::new("Qty", FieldKind::Number(NumericKind::LongInteger)),
            FieldDef::new("Ratio", FieldKind::Number(NumericKind::Double)),
            FieldDef::new("Active", FieldKind::Boolean { tri_state: false }),
            FieldDef::new("Price", FieldKind::Currency),
            FieldDef::new(
                "Amount",
                FieldKind::Number(NumericKind::Decimal {
                    precision: 10,
                    scale: 2,
                }),
            ),
            FieldDef::new("When", FieldKind::DateTime),
            FieldDef::new("Note", FieldKind::Memo),
            FieldDef::new("Blob", FieldKind::Binary(BinaryKind::OleObject)),
            FieldDef::new("Tag", FieldKind::Guid),
        ],
    )
}

fn orders_rows() -> Vec<Vec<FieldValue>> {
    vec![
        vec![
            FieldValue::Text("Ada, \"the\" first".into()),
            FieldValue::Integer(3),
            FieldValue::Float(1.5),
            FieldValue::Boolean(true),
            FieldValue::Currency(12_500),
            FieldValue::Decimal(2_550),
            FieldValue::DateTime(46_332.625),
            FieldValue::Null,
            FieldValue::Binary(vec![1, 2]),
            FieldValue::Guid([0xab; 16]),
        ],
        vec![
            FieldValue::Text("Bob".into()),
            FieldValue::Integer(0),
            FieldValue::Float(-0.25),
            FieldValue::Boolean(false),
            FieldValue::Currency(-100),
            FieldValue::Decimal(-5),
            FieldValue::DateTime(0.0),
            FieldValue::Text("note\nwith break".into()),
            FieldValue::Binary(Vec::new()),
            FieldValue::Guid([0; 16]),
        ],
    ]
}

fn ready_core(rows: Vec<Vec<FieldValue>>) -> Core {
    let mut port = MockPort::with_tables(vec![orders()]);
    port.with_row_data("Orders", rows);
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    core
}

fn scratch(stem: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-ods-export-{}-{n}-{stem}.ods",
        std::process::id()
    ))
}

/// Removes the exported file when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn export(core: &mut Core, path: &std::path::Path) -> Vec<Event> {
    core.dispatch(Command::ExportTable {
        table: "Orders".into(),
        format: ExportFormat::Ods,
        path: path.to_path_buf(),
    })
}

/// The first sheet's cell grid, read back through calamine.
fn sheet(path: &std::path::Path, name: &str) -> calamine::Range<Data> {
    let mut workbook = open_workbook_auto(path).expect("the document opens");
    assert_eq!(
        workbook.sheet_names().len(),
        1,
        "one sheet per exported table"
    );
    workbook
        .worksheet_range(name)
        .expect("the named sheet exists")
}

/// One cell as its string form; a missing cell counts as empty.
fn text_cell(sheet: &calamine::Range<Data>, row: usize, column: usize) -> String {
    match sheet.get((row, column)) {
        Some(Data::String(value)) => value.clone(),
        Some(Data::Empty) | None => String::new(),
        other => panic!("cell ({row},{column}) is text, got {other:?}"),
    }
}

/// One cell as its number; the document round trip keeps full precision.
fn number_cell(sheet: &calamine::Range<Data>, row: usize, column: usize) -> f64 {
    match sheet.get((row, column)) {
        Some(Data::Float(value)) => *value,
        other => panic!("cell ({row},{column}) is a number, got {other:?}"),
    }
}

fn bool_cell(sheet: &calamine::Range<Data>, row: usize, column: usize) -> bool {
    match sheet.get((row, column)) {
        Some(Data::Bool(value)) => *value,
        other => panic!("cell ({row},{column}) is a boolean, got {other:?}"),
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{actual} is not {expected}"
    );
}

#[test]
fn ods_carries_a_header_row_and_native_cells() {
    let mut core = ready_core(orders_rows());
    let file = Scratch(scratch("cells"));
    match export(&mut core, &file.0).as_slice() {
        [
            Event::TableExported {
                table,
                format,
                path,
                rows,
            },
        ] => {
            assert_eq!(table, "Orders");
            assert_eq!(*format, ExportFormat::Ods);
            assert_eq!(path, &file.0);
            assert_eq!(*rows, 2);
        }
        other => panic!("expected one export event, got {other:?}"),
    }
    let grid = sheet(&file.0, "Orders");
    let header: Vec<String> = (0..10).map(|column| text_cell(&grid, 0, column)).collect();
    assert_eq!(
        header,
        [
            "Name", "Qty", "Ratio", "Active", "Price", "Amount", "When", "Note", "Blob", "Tag"
        ],
        "the header carries the field names in storage order"
    );
    assert_eq!(text_cell(&grid, 1, 0), "Ada, \"the\" first");
    assert_close(number_cell(&grid, 1, 1), 3.0);
    assert_close(number_cell(&grid, 1, 2), 1.5);
    assert!(bool_cell(&grid, 1, 3));
    assert_close(number_cell(&grid, 1, 4), 1.25); // currency scales by 10^-4
    assert_close(number_cell(&grid, 1, 5), 25.5); // decimal scales by 10^-2
    assert_eq!(
        text_cell(&grid, 1, 7),
        "",
        "null is an empty cell, not text"
    );
    assert_close(number_cell(&grid, 2, 1), 0.0);
    assert_close(number_cell(&grid, 2, 2), -0.25);
    assert!(!bool_cell(&grid, 2, 3));
    assert_close(number_cell(&grid, 2, 4), -0.01);
    assert_close(number_cell(&grid, 2, 5), -0.05);
    assert_eq!(text_cell(&grid, 2, 7), "note\nwith break");
}

#[test]
fn ods_dates_binary_and_guids_carry_the_datasheet_text() {
    let mut core = ready_core(orders_rows());
    let file = Scratch(scratch("text-families"));
    export(&mut core, &file.0);
    let grid = sheet(&file.0, "Orders");
    let expected_date = display_value(&FieldValue::DateTime(46_332.625));
    assert_eq!(
        text_cell(&grid, 1, 6),
        expected_date,
        "the OLE date renders like the datasheet"
    );
    assert_eq!(text_cell(&grid, 2, 6), "1899-12-30 00:00");
    assert_eq!(text_cell(&grid, 1, 8), "<binary: 2 bytes>");
    assert_eq!(text_cell(&grid, 2, 8), "<binary: 0 bytes>");
    assert_eq!(
        text_cell(&grid, 1, 9),
        "abababab-abab-abab-abab-abababababab"
    );
    assert_eq!(
        text_cell(&grid, 2, 9),
        "00000000-0000-0000-0000-000000000000"
    );
}

#[test]
fn re_exporting_the_same_input_is_byte_identical() {
    let mut core = ready_core(orders_rows());
    let first = Scratch(std::env::temp_dir().join("dc-ods-a.ods"));
    let second = Scratch(std::env::temp_dir().join("dc-ods-b.ods"));
    export(&mut core, &first.0);
    export(&mut core, &second.0);
    std::fs::copy(&first.0, std::env::temp_dir().join("dc-ods-keep-a.ods")).ok();
    std::fs::copy(&second.0, std::env::temp_dir().join("dc-ods-keep-b.ods")).ok();
    assert_eq!(
        std::fs::read(&first.0).expect("first"),
        std::fs::read(&second.0).expect("second"),
        "no timestamps, stable field and row order"
    );
}

#[test]
fn an_existing_target_is_refused_and_left_alone() {
    let mut core = ready_core(orders_rows());
    let file = Scratch(scratch("existing"));
    std::fs::write(&file.0, b"foreign bytes").expect("seed the target");
    match export(&mut core, &file.0).as_slice() {
        [Event::Failed { code, reason }] => {
            assert_eq!(code, &FailureCode::Io);
            assert!(reason.contains("already exists"), "{reason}");
        }
        other => panic!("expected a precise refusal, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&file.0).expect("target"),
        b"foreign bytes",
        "the foreign file is untouched"
    );
}

#[test]
fn a_non_finite_float_is_refused_precisely() {
    let mut rows = orders_rows();
    rows[0][2] = FieldValue::Float(f64::NAN);
    let mut core = ready_core(rows);
    let file = Scratch(scratch("nan"));
    match export(&mut core, &file.0).as_slice() {
        [Event::Failed { code, reason }] => {
            assert_eq!(code, &FailureCode::Unsupported);
            assert!(reason.contains("Ratio"), "the field is named: {reason}");
        }
        other => panic!("expected an Unsupported failure, got {other:?}"),
    }
    assert!(!file.0.exists(), "no partial document is written");
}

#[test]
fn an_empty_table_exports_a_header_and_no_rows() {
    let mut core = ready_core(Vec::new());
    let file = Scratch(scratch("empty"));
    export(&mut core, &file.0);
    let grid = sheet(&file.0, "Orders");
    let header: Vec<String> = (0..10).map(|column| text_cell(&grid, 0, column)).collect();
    assert_eq!(header[0], "Name");
    assert_eq!(header[9], "Tag");
    assert_eq!(grid.height(), 1, "only the header row exists");
}

#[test]
fn the_sheet_name_is_the_clamped_table_name() {
    // The shared spreadsheet clamp: forbidden characters and the
    // 31-character ceiling, identical to the xlsx writer's.
    let table = TableDef::new(
        "Q1/q2",
        vec![FieldDef::new("Name", FieldKind::Text { max_len: 50 })],
    );
    let mut port = MockPort::with_tables(vec![table]);
    port.with_row_data("Q1/q2", vec![vec![FieldValue::Text("cell".into())]]);
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    let file = Scratch(scratch("illegal"));
    let events = core.dispatch(Command::ExportTable {
        table: "Q1/q2".into(),
        format: ExportFormat::Ods,
        path: file.0.clone(),
    });
    assert!(
        matches!(events.as_slice(), [Event::TableExported { .. }]),
        "the export succeeds: {events:?}"
    );
    let grid = sheet(&file.0, "Q1_q2");
    assert_eq!(text_cell(&grid, 1, 0), "cell");

    let long = TableDef::new(
        "Quarterly Report 2026 For The Whole Company",
        vec![FieldDef::new("Name", FieldKind::Text { max_len: 50 })],
    );
    let mut port = MockPort::with_tables(vec![long]);
    port.with_row_data(
        "Quarterly Report 2026 For The Whole Company",
        vec![vec![FieldValue::Text("cell".into())]],
    );
    let mut core = Core::new(Box::new(port));
    core.dispatch(Command::OpenDatabase {
        path: "shop.mdb".into(),
        password: None,
        source: None,
    });
    let file = Scratch(scratch("long"));
    core.dispatch(Command::ExportTable {
        table: "Quarterly Report 2026 For The Whole Company".into(),
        format: ExportFormat::Ods,
        path: file.0.clone(),
    });
    let workbook = open_workbook_auto(&file.0).expect("the document opens");
    let names = workbook.sheet_names();
    assert_eq!(names.len(), 1);
    assert_eq!(
        names[0].len(),
        31,
        "the shared sheet-name ceiling: {:?}",
        names[0]
    );
    assert!(
        names[0].starts_with("Quarterly Report 2026 For The"),
        "the prefix survives the truncation: {:?}",
        names[0]
    );
}

/// A row whose arity differs from the table's field count is a shape
/// failure: no document is written at all (the port invariant broke).
#[test]
fn a_ragged_row_is_refused_before_a_document_exists() {
    let table = TableDef::new(
        "Orders",
        vec![FieldDef::new("Name", FieldKind::Text { max_len: 50 })],
    );
    let rows = vec![vec![
        FieldValue::Text("first".into()),
        FieldValue::Text("surplus".into()),
    ]];
    let file = Scratch(scratch("ragged"));
    let error = datacraft_core::export::export_table(&table, &rows, ExportFormat::Ods, &file.0)
        .expect_err("a ragged row is a shape failure");
    assert!(
        error.to_string().contains("row 1: 2 values for 1 fields"),
        "{error}"
    );
    assert!(!file.0.exists(), "no partial document is written");
}

#[test]
fn the_command_round_trips_through_its_wire_form() {
    let command = Command::ExportTable {
        table: "Orders".into(),
        format: ExportFormat::Ods,
        path: PathBuf::from("out.ods"),
    };
    let wire = serde_json::to_value(&command).expect("serialises");
    assert_eq!(
        wire,
        serde_json::json!({
            "ExportTable": {"table": "Orders", "format": "ods", "path": "out.ods"}
        })
    );
    let parsed: Command = serde_json::from_value(wire).expect("deserialises");
    assert!(matches!(
        parsed,
        Command::ExportTable {
            format: ExportFormat::Ods,
            ..
        }
    ));
}
