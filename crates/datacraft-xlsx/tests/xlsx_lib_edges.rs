//! Edge contracts of the Excel read driver surface (phase 96, item M127).
//!
//! The family matrix suite (`excel_driver.rs`) proves the typed values; this
//! suite pins the reachable public branches around them: the row-count
//! window over open and closed ports, the located open failure for a path
//! that is not there, and the precise family refusal for an ODF
//! spreadsheet — the reader must answer `Unsupported`, not a parse crash,
//! because ODF has its own later driver module (roadmap §8).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use datacraft_core::port::*;
use datacraft_core::port::{PortError, RowRange};
use datacraft_xlsx::ExcelPort;

fn fixture(extension: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(format!("excelFixture.{extension}"))
}

/// Unique scratch path per test process and call.
fn scratch_path(extension: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "datacraft-xlsx-edges-{}-{n}.{extension}",
        std::process::id()
    ))
}

/// Removes its file on drop, whatever the test outcome.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Counts the rows of a sheet by name and reports an unknown sheet
/// precisely — the window contract of `read_rows` without a window.
#[test]
fn row_count_names_known_sheets_and_refuses_unknown_ones() {
    let mut port = ExcelPort::new();
    assert!(
        matches!(port.row_count("Items"), Err(PortError::TableNotFound(_))),
        "an unattached port has no sheets"
    );
    port.open(&fixture("xlsx"), None).expect("opens");

    assert_eq!(port.row_count("Items").expect("Items"), 2);
    assert_eq!(port.row_count("Summary").expect("Summary"), 3);
    assert_eq!(
        port.row_count("items")
            .expect("case-insensitive sheet lookup"),
        2
    );

    let error = port.row_count("Missing").expect_err("unknown sheet");
    assert!(
        matches!(error, PortError::TableNotFound(ref name) if name == "Missing"),
        "{error:?}"
    );

    port.close();
    assert!(
        matches!(port.row_count("Items"), Err(PortError::TableNotFound(_))),
        "a closed port has no sheets left"
    );
}

/// A path with no workbook behind it answers a located `OpenFailed` and
/// leaves the port unattached.
#[test]
fn a_missing_workbook_reports_a_located_open_failure() {
    let path = scratch_path("xlsx");
    let mut port = ExcelPort::new();
    let error = port.open(&path, None).expect_err("no such workbook");
    match error {
        PortError::OpenFailed { detail } => {
            assert!(
                detail.contains(&path.display().to_string()),
                "the failure names the file: {detail}"
            );
        }
        other => panic!("expected OpenFailed, got {other:?}"),
    }
    assert!(port.path().is_none(), "a failed open attaches nothing");
    assert!(port.tables().is_empty());
}

/// An ODF spreadsheet opens in calamine's ODS reader and is then refused
/// by family name — the driver never reaches the sheet reader.
#[test]
fn an_ods_spreadsheet_is_refused_by_family() {
    let path = scratch_path("ods");
    let archive = ods_archive();
    std::fs::write(&path, &archive).expect("write generated ODS");
    let _scratch = Scratch(path.clone());

    let mut port = ExcelPort::new();
    let error = port.open(&path, None).expect_err("ODF is out of scope");
    match error {
        PortError::Unsupported { reason } => {
            assert!(reason.contains("ODF"), "{reason}");
            assert!(reason.contains("roadmap"), "{reason}");
            assert!(
                reason.contains(&path.display().to_string()),
                "the refusal names the file: {reason}"
            );
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
    assert!(port.path().is_none(), "a refused workbook attaches nothing");
    assert!(port.tables().is_empty());
    assert!(matches!(
        port.read_rows("Sheet1", RowRange { start: 0, len: 1 }),
        Err(PortError::TableNotFound(_))
    ));
}

// --- Minimal ODS archive -------------------------------------------------
//
// A stored-only zip (no compression, fixed 1980-01-01 timestamps) keeps the
// bytes deterministic without pulling a zip writer into the test. calamine
// dispatches on the `.ods` extension, checks the mimetype, the manifest for
// encryption and then parses `content.xml` — exactly the three parts below.

const ODS_MIMETYPE: &str = "application/vnd.oasis.opendocument.spreadsheet";

const ODS_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0">
<manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/>
</manifest:manifest>"#;

const ODS_CONTENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2">
<office:body><office:spreadsheet>
<table:table table:name="Sheet1">
<table:table-row><table:table-cell office:value-type="string"><text:p>Name</text:p></table:table-cell></table:table-row>
</table:table>
</office:spreadsheet></office:body>
</office:document-content>"#;

fn ods_archive() -> Vec<u8> {
    let mut zip = StoredZip::default();
    zip.add("mimetype", ODS_MIMETYPE.as_bytes());
    zip.add("META-INF/manifest.xml", ODS_MANIFEST.as_bytes());
    zip.add("content.xml", ODS_CONTENT.as_bytes());
    zip.finish()
}

/// A deterministic, uncompressed zip writer for the three ODS parts.
#[derive(Default)]
struct StoredZip {
    local: Vec<u8>,
    central: Vec<u8>,
    entries: u16,
}

impl StoredZip {
    fn add(&mut self, name: &str, data: &[u8]) {
        let offset = self.local.len() as u32;
        let crc = crc32(data);
        let (size, name_len) = (data.len() as u32, name.len() as u16);

        put_u32(&mut self.local, 0x0403_4b50);
        put_u16(&mut self.local, 20);
        put_u16(&mut self.local, 0);
        put_u16(&mut self.local, 0);
        put_u16(&mut self.local, 0);
        put_u16(&mut self.local, 0x21);
        put_u32(&mut self.local, crc);
        put_u32(&mut self.local, size);
        put_u32(&mut self.local, size);
        put_u16(&mut self.local, name_len);
        put_u16(&mut self.local, 0);
        self.local.extend_from_slice(name.as_bytes());
        self.local.extend_from_slice(data);

        put_u32(&mut self.central, 0x0201_4b50);
        put_u16(&mut self.central, 20);
        put_u16(&mut self.central, 20);
        put_u16(&mut self.central, 0);
        put_u16(&mut self.central, 0);
        put_u16(&mut self.central, 0);
        put_u16(&mut self.central, 0x21);
        put_u32(&mut self.central, crc);
        put_u32(&mut self.central, size);
        put_u32(&mut self.central, size);
        put_u16(&mut self.central, name_len);
        put_u16(&mut self.central, 0);
        put_u16(&mut self.central, 0);
        put_u16(&mut self.central, 0);
        put_u16(&mut self.central, 0);
        put_u32(&mut self.central, 0);
        put_u32(&mut self.central, offset);
        self.central.extend_from_slice(name.as_bytes());
        self.entries += 1;
    }

    fn finish(self) -> Vec<u8> {
        let central_offset = self.local.len() as u32;
        let central_size = self.central.len() as u32;
        let mut out = self.local;
        out.extend_from_slice(&self.central);
        put_u32(&mut out, 0x0605_4b50);
        put_u16(&mut out, 0);
        put_u16(&mut out, 0);
        put_u16(&mut out, self.entries);
        put_u16(&mut out, self.entries);
        put_u32(&mut out, central_size);
        put_u32(&mut out, central_offset);
        put_u16(&mut out, 0);
        out
    }
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
