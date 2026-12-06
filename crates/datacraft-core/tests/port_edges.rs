//! Storage-port defaults that belong to the *sessionless* surfaces and
//! the error vocabulary (step 4.1, item H13; phase 24 coverage gate).
//! `port_defaults.rs` pins the optional writer surfaces; this file pins
//! the defaults a backend without those features falls back to — row
//! counting, compaction, native SQL and the native-view write path — each
//! of which answers a precise `Unsupported` instead of pretending, plus
//! the rendering of the port's error families.

use std::path::Path;

use datacraft_core::port::*;
use datacraft_core::schema::{FieldValue, TableDef};

/// The required trait methods only — every optional surface keeps its
/// documented default, so calling one proves the default.
struct MinimalPort;

impl datacraft_core::port::DriverPort for MinimalPort {
    fn driver_id(&self) -> DriverId {
        DriverId::new("minimal")
    }
    fn capabilities(&self) -> DriverCapabilities {
        DriverCapabilities::none()
    }
    fn open(&mut self, _path: &Path, _password: Option<&str>) -> Result<OpenedDatabase, PortError> {
        Err(PortError::Unsupported {
            reason: "minimal".to_owned(),
        })
    }
    fn close(&mut self) {}
}
impl datacraft_core::port::CatalogPort for MinimalPort {
    fn tables(&self) -> Vec<TableDef> {
        Vec::new()
    }
    fn relationships(&self) -> Result<Vec<Relationship>, PortError> {
        Ok(Vec::new())
    }
}
impl datacraft_core::port::RowReadPort for MinimalPort {
    fn read_rows(&self, _table: &str, _range: RowRange) -> Result<Vec<Vec<FieldValue>>, PortError> {
        Ok(Vec::new())
    }
}
impl datacraft_core::port::RowWritePort for MinimalPort {
    fn insert_row(&mut self, _table: &str, _values: &[FieldValue]) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "minimal".to_owned(),
        })
    }
    fn update_row(
        &mut self,
        _table: &str,
        _row: usize,
        _values: &[FieldValue],
    ) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "minimal".to_owned(),
        })
    }
    fn delete_row(&mut self, _table: &str, _row: usize) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "minimal".to_owned(),
        })
    }
}
impl datacraft_core::port::SchemaPort for MinimalPort {
    fn create_table(&mut self, _definition: &TableDef) -> Result<(), PortError> {
        Err(PortError::Unsupported {
            reason: "minimal".to_owned(),
        })
    }
    fn drop_table(&mut self, _name: &str) -> Result<String, PortError> {
        Err(PortError::Unsupported {
            reason: "minimal".to_owned(),
        })
    }
}

fn unsupported_reason(error: PortError) -> String {
    match error {
        PortError::Unsupported { reason } => reason,
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// A backend without a counting path, a compactor or a native engine
/// answers each surface with its own precise refusal — the client falls
/// back instead of reading an empty or wrong answer.
#[test]
fn a_minimal_port_refuses_the_sessionless_capabilities_precisely() {
    let mut port = MinimalPort;

    let reason = unsupported_reason(port.row_count("T").expect_err("no counting path"));
    assert!(reason.contains("count rows"), "{reason}");

    let reason = unsupported_reason(port.compact().expect_err("no compactor"));
    assert!(reason.contains("compacting"), "{reason}");

    let reason = unsupported_reason(
        port.run_native_sql("SELECT 1")
            .expect_err("no native engine"),
    );
    assert!(reason.contains("native SQL"), "{reason}");

    assert!(
        !port.supports_native_views(),
        "the default reports no native view engine"
    );
    let reason = unsupported_reason(
        port.create_native_view("v", "SELECT 1")
            .expect_err("no view engine"),
    );
    assert!(reason.contains("native views"), "{reason}");
    let reason = unsupported_reason(port.drop_native_view("v").expect_err("no view engine"));
    assert!(reason.contains("native views"), "{reason}");

    assert!(
        port.native_views().expect("empty inventory").is_empty(),
        "the default inventory is empty, not an error"
    );
}

/// The behind-the-rendering surface keeps the same refusals: a backend
/// that cannot alter a catalog says so per operation instead of writing
/// a half-changed schema.
#[test]
fn a_minimal_port_refuses_the_untouched_defaults_it_does_not_own() {
    let mut port = MinimalPort;
    // `restore_row` falls through to `insert_row` (the minimal port's
    // precise refusal), so undo restoration cannot silently succeed.
    let reason = unsupported_reason(
        port.restore_row("T", &[FieldValue::Null])
            .expect_err("restore delegates to the insert path"),
    );
    assert!(reason.contains("minimal"), "{reason}");
    // `create_database` for a format the port cannot write stays
    // unsupported with the format name in the answer.
    let reason = unsupported_reason(
        port.create_database(Path::new("new.mdb"), DatabaseFormat::Jet4)
            .expect_err("no database writer"),
    );
    assert!(reason.contains("creating database files"), "{reason}");
}

/// The path-based surfaces keep their documented refusals too: a backend
/// without a salvage scan or a cross-format writer answers precisely
/// instead of touching the file.
#[test]
fn a_minimal_port_refuses_salvage_and_conversion_precisely() {
    let mut port = MinimalPort;
    let reason = unsupported_reason(
        port.salvage(Path::new("damaged.mdb"), None)
            .expect_err("no salvage path"),
    );
    assert!(reason.contains("salvaging damaged files"), "{reason}");

    let reason = unsupported_reason(
        port.convert_to(Path::new("copy.sqlite"), DatabaseFormat::Sqlite)
            .expect_err("no conversion path"),
    );
    assert!(reason.contains("cross-format conversion"), "{reason}");
}

/// Every `PortError` family renders a locatable, user-renderable
/// message — the query failure keeps the engine's own detail.
#[test]
fn port_errors_render_their_detail() {
    let failed = PortError::QueryFailed {
        detail: "no such column: missing".to_owned(),
    };
    assert_eq!(
        failed.to_string(),
        "query failed: no such column: missing",
        "the engine detail survives the rendering"
    );

    let out_of_range = PortError::OutOfRange {
        table: "Orders".to_owned(),
        start: 9,
        len: 2,
        row_count: 3,
    };
    let message = out_of_range.to_string();
    assert!(message.contains("9+2"), "{message}");
    assert!(message.contains("\"Orders\""), "{message}");
    assert!(message.contains("3 rows"), "{message}");

    let open = PortError::OpenFailed {
        detail: "shop.mdb: not found".to_owned(),
    };
    assert_eq!(
        open.to_string(),
        "database open failed: shop.mdb: not found"
    );
}

impl datacraft_core::port::MaintenancePort for MinimalPort {}
impl datacraft_core::port::NativeSqlPort for MinimalPort {}
