//! Salvage scan (phase 112, step 112.2; roadmap §10).
//!
//! The ordinary reader is all-or-nothing: one damaged data page fails every
//! table (the 112.1 corpus pins that). The salvage scan is page-local — it
//! validates each page independently, records the defect at its page, and
//! keeps every readable row whose table definition decodes. It never writes:
//! the port layer turns the recovered rows into a new verified file.
//!
//! Discovery deliberately ignores usage maps (a damaged map must not hide
//! rows): data pages are found by their documented owner field, the catalog
//! by TDEF page 2, tables by their TDEF chain.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use datacraft_core::port::DatabaseFormat;
use datacraft_core::salvage::{MAX_ROW_FINDINGS, PageKind, SalvageReport, SalvagedTable};

use crate::error::StorageError;
use crate::jet::data_page::DataPage;
use crate::jet::index_pages::{decode_interior, decode_leaf};
use crate::jet::page::{
    PAGE_TYPE_DATA, PAGE_TYPE_INDEX_LEAF, PAGE_TYPE_INTERMEDIATE_INDEX, PAGE_TYPE_TDEF, page_type,
};
use crate::jet::reader::Jet4TableReader;
use crate::jet::row::{decode_row, decode_row_jet3};
use crate::jet::tdef::{JetColumn, JetTableDef};
use crate::types::{FormatVersion, StorageValue};

/// Observed usage-map page type (Access's type-1 form; DataCraft never
/// writes it).
const PAGE_TYPE_USAGE: u8 = 0x05;
/// Observed Access storage page kinds (never decoded).
const PAGE_TYPE_ACCESS_STORAGE: u8 = 0x08;
/// Observed Access long-value page kind (never decoded).
const PAGE_TYPE_ACCESS_LONG_VALUE: u8 = 0x09;
/// Deleted-record / overflow-target flag in a data-page offset.
const DELETED_FLAG: u16 = 0x8000;

/// One table whose definition decoded; rows are in page/slot order.
pub(crate) struct RecoveredTable {
    /// Columns in logical order (`column_id` ascending), ready for the
    /// writer's `create_table`.
    pub columns: Vec<JetColumn>,
    /// Decoded rows; every value is in `columns` order.
    pub rows: Vec<Vec<StorageValue>>,
}

/// The scan outcome: the wire report plus the rows the writer consumes.
pub(crate) struct Scan {
    /// Report with findings and per-table accounting.
    pub report: SalvageReport,
    /// Recovered tables in the same order as `report.tables`.
    pub tables: Vec<RecoveredTable>,
}

/// Validated data pages: the readable ones and the ones whose directory is
/// broken, both as `(page, owner)`.
struct PageScan {
    readable: Vec<(u32, u32)>,
    damaged: Vec<(u32, u32)>,
}

/// One table's identity for the recovery pass.
struct TableSpec<'a> {
    definition: &'a JetTableDef,
    tdef_page: u32,
    name: String,
    derived: bool,
}

/// Scans the reader's file without writing anything.
pub(crate) fn scan(reader: &Jet4TableReader, source: &Path, target: Option<&Path>) -> Scan {
    let format = core_format(reader.header.format);
    let mut report = SalvageReport::new(
        source.to_path_buf(),
        format,
        target.map(Path::to_path_buf),
        reader.header.page_count as u32,
    );
    let jet3 = reader.header.format == FormatVersion::Jet3;
    let pages = validate_pages(reader, jet3, &mut report);
    let names = catalog_names(reader, jet3, &pages.readable, &mut report);

    let mut tables = Vec::new();
    for (tdef_page, definition) in table_roots(reader, &mut report) {
        if definition.table_type != 0x4E {
            continue; // system table
        }
        let derived = !names.contains_key(&tdef_page);
        let name = names
            .get(&tdef_page)
            .cloned()
            .unwrap_or_else(|| format!("tdef_{tdef_page:04}"));
        if name.to_ascii_lowercase().starts_with("msys") {
            continue;
        }
        let order = logical_columns(&definition);
        let spec = TableSpec {
            definition: &definition,
            tdef_page,
            name,
            derived,
        };
        let (rows, table) = recover_table(reader, jet3, &pages, &spec);
        report.push_table(table);
        tables.push(RecoveredTable {
            columns: order,
            rows,
        });
    }
    Scan { report, tables }
}

fn core_format(format: FormatVersion) -> DatabaseFormat {
    match format {
        FormatVersion::Jet3 => DatabaseFormat::Jet3,
        FormatVersion::Jet4 => DatabaseFormat::Jet4,
        FormatVersion::Ace => DatabaseFormat::Ace,
    }
}

/// Validates every non-header page and returns the readable data pages plus
/// the damaged ones, both as `(page, owner)` (the owner is read from the page
/// header even when the directory is broken, so the loss stays attributable).
fn validate_pages(reader: &Jet4TableReader, jet3: bool, report: &mut SalvageReport) -> PageScan {
    let mut readable = Vec::new();
    let mut damaged = Vec::new();
    for page_no in 1..reader.header.page_count as u32 {
        let Ok(page) = reader.header.page_slice(&reader.file, page_no) else {
            report.push_finding(page_no, PageKind::Unknown, "page beyond the file");
            continue;
        };
        match page_type(page) {
            PAGE_TYPE_DATA => match decode_data_page(page, jet3) {
                Ok(decoded) => readable.push((page_no, decoded.owner)),
                Err(error) => {
                    let owner = u32::from_le_bytes([page[4], page[5], page[6], page[7]]);
                    damaged.push((page_no, owner));
                    report.push_finding(page_no, PageKind::Data, error.to_string());
                }
            },
            PAGE_TYPE_TDEF => {} // the chain walk reports its own defects
            PAGE_TYPE_INDEX_LEAF => {
                if let Err(error) = decode_leaf(page_no, page) {
                    report.push_finding(page_no, PageKind::IndexLeaf, error.to_string());
                }
            }
            PAGE_TYPE_INTERMEDIATE_INDEX => {
                if let Err(error) = decode_interior(page_no, page) {
                    report.push_finding(page_no, PageKind::IndexInterior, error.to_string());
                }
            }
            PAGE_TYPE_USAGE => {}
            PAGE_TYPE_ACCESS_STORAGE | PAGE_TYPE_ACCESS_LONG_VALUE => {}
            0x00 => {}
            other => report.push_finding(
                page_no,
                PageKind::Unknown,
                format!("unknown page type 0x{other:02x}"),
            ),
        }
    }
    PageScan { readable, damaged }
}

fn decode_data_page(page: &[u8], jet3: bool) -> Result<DataPage, StorageError> {
    if jet3 {
        DataPage::decode_jet3(page)
    } else {
        DataPage::decode(page)
    }
}

/// Maps TDEF page -> table name from the readable catalog rows (page 2).
fn catalog_names(
    reader: &Jet4TableReader,
    jet3: bool,
    data_pages: &[(u32, u32)],
    report: &mut SalvageReport,
) -> HashMap<u32, String> {
    let mut names = HashMap::new();
    let Ok(definition) = JetTableDef::decode(&reader.file, 2) else {
        return names; // reported by `table_roots` on the same page
    };
    let order = logical_columns(&definition);
    let position = |column: &str| order.iter().position(|c| c.name == column);
    let (Some(id_at), Some(name_at), Some(type_at)) =
        (position("Id"), position("Name"), position("Type"))
    else {
        return names;
    };
    for (page_no, owner) in data_pages {
        if *owner != 2 {
            continue;
        }
        let Ok(page) = reader.header.page_slice(&reader.file, *page_no) else {
            continue;
        };
        let Ok(decoded) = decode_data_page(page, jet3) else {
            continue;
        };
        for slot in 0..decoded.records.len() {
            if decoded.records[slot].2 & DELETED_FLAG != 0 {
                continue;
            }
            let row = reader
                .resolve_record(page, &decoded, slot, 0, jet3)
                .and_then(|record| decode_record(record, &definition, reader, jet3));
            match row {
                Ok(row) => {
                    let (
                        Some(StorageValue::Int(id)),
                        Some(StorageValue::Text(name)),
                        Some(StorageValue::Int(kind)),
                    ) = (row.get(id_at), row.get(name_at), row.get(type_at))
                    else {
                        continue;
                    };
                    if *kind == 1 && *id >= 0 {
                        names.insert(*id as u32, name.clone());
                    }
                }
                Err(error) => report.push_finding(
                    *page_no,
                    PageKind::Data,
                    format!("catalog row {slot}: {error}"),
                ),
            }
        }
    }
    names
}

/// TDEF chain heads that decode, with their definitions; defects are
/// reported per page.
fn table_roots(reader: &Jet4TableReader, report: &mut SalvageReport) -> Vec<(u32, JetTableDef)> {
    let pages = reader.scan_tdef_pages();
    let mut continuations = HashSet::new();
    for page_no in &pages {
        let Ok(page) = reader.header.page_slice(&reader.file, *page_no) else {
            continue;
        };
        let next = u32::from_le_bytes([page[4], page[5], page[6], page[7]]);
        if next != 0 && next != *page_no {
            continuations.insert(next);
        }
    }
    let mut roots = Vec::new();
    for page_no in pages {
        if continuations.contains(&page_no) {
            continue;
        }
        match JetTableDef::decode(&reader.file, page_no) {
            Ok(definition) => roots.push((page_no, definition)),
            Err(error) => {
                report.push_finding(page_no, PageKind::TableDefinition, error.to_string())
            }
        }
    }
    roots
}

fn logical_columns(definition: &JetTableDef) -> Vec<JetColumn> {
    let mut columns = definition.columns.clone();
    columns.sort_by_key(|column| column.column_id);
    columns
}

fn recover_table(
    reader: &Jet4TableReader,
    jet3: bool,
    pages: &PageScan,
    spec: &TableSpec<'_>,
) -> (Vec<Vec<StorageValue>>, SalvagedTable) {
    let mut rows = Vec::new();
    let mut damaged_pages: Vec<u32> = pages
        .damaged
        .iter()
        .filter(|(_, owner)| *owner == spec.tdef_page)
        .map(|(page, _)| *page)
        .collect();
    let mut row_findings = Vec::new();
    let mut truncated = false;
    for (page_no, owner) in &pages.readable {
        if *owner != spec.tdef_page {
            continue;
        }
        let Ok(page) = reader.header.page_slice(&reader.file, *page_no) else {
            continue;
        };
        let Ok(decoded) = decode_data_page(page, jet3) else {
            damaged_pages.push(*page_no);
            continue;
        };
        for slot in 0..decoded.records.len() {
            let raw = decoded.records[slot].2;
            if raw & DELETED_FLAG != 0 {
                continue;
            }
            let record = reader.resolve_record(page, &decoded, slot, 0, jet3);
            let decoded_row =
                record.and_then(|record| decode_record(record, spec.definition, reader, jet3));
            match decoded_row {
                Ok(row) => rows.push(row),
                Err(error) => {
                    if row_findings.len() < MAX_ROW_FINDINGS {
                        row_findings.push(datacraft_core::salvage::RowFinding {
                            page: *page_no,
                            row: slot as u16,
                            reason: error.to_string(),
                        });
                    } else {
                        truncated = true;
                    }
                }
            }
        }
    }
    let recovered = rows.len();
    (
        rows,
        SalvagedTable {
            name: spec.name.clone(),
            name_is_derived: spec.derived,
            tdef_page: spec.tdef_page,
            recovered_rows: recovered,
            damaged_pages,
            row_findings,
            row_findings_truncated: truncated,
        },
    )
}

fn decode_record(
    record: &[u8],
    definition: &JetTableDef,
    reader: &Jet4TableReader,
    jet3: bool,
) -> Result<Vec<StorageValue>, StorageError> {
    if jet3 {
        decode_row_jet3(record, definition, &reader.file, reader.header.page_size)
    } else {
        decode_row(record, definition, &reader.file, reader.header.page_size)
    }
}
