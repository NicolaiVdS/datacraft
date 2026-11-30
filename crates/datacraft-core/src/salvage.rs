//! Salvage report vocabulary (phase 112, step 112.2; roadmap §10).
//!
//! A salvage run is read-only on the source: it scans every page, records
//! what is damaged with the page number that carries the defect, recovers
//! every readable row whose schema is decodable, and optionally writes the
//! recovered content into a brand-new verified file. The report is the
//! honest half of the promise — a file that cannot be opened normally still
//! tells the user exactly which pages are gone.
//!
//! Lists are bounded (`MAX_FINDINGS`, `MAX_ROW_FINDINGS`) so a systematically
//! damaged file cannot produce an unbounded report; `truncated` says so.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Upper bound of page findings in one report.
pub const MAX_FINDINGS: usize = 200;
/// Upper bound of row findings per table in one report.
pub const MAX_ROW_FINDINGS: usize = 20;

/// The page kinds the salvage scan distinguishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageKind {
    /// Data page (table rows, LVAL records, usage-map rows).
    Data,
    /// Table-definition page (including chain continuations).
    TableDefinition,
    /// Intermediate index page.
    IndexInterior,
    /// Index leaf page.
    IndexLeaf,
    /// Usage-map page (type `0x05`; not used by the observed writers).
    UsageMap,
    /// Access storage page (`0x08`/`0x09`), never decoded.
    AccessStorage,
    /// Unused page.
    Unused,
    /// Type byte outside the observed set.
    Unknown,
}

/// One defect, located at the page that carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageFinding {
    /// Page number the defect lives on.
    pub page: u32,
    /// Page kind as the type byte declared it.
    pub kind: PageKind,
    /// Precise, locatable reason (the format error text).
    pub reason: String,
}

/// One row that could not be decoded; the rest of the page stays usable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowFinding {
    /// Data page of the row.
    pub page: u32,
    /// Slot on that page.
    pub row: u16,
    /// Precise reason (the row decoder's error text).
    pub reason: String,
}

/// One table's salvage outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalvagedTable {
    /// Catalog name, or `tdef_NNNN` when the catalog row is unreadable.
    pub name: String,
    /// True when the name is the derived `tdef_NNNN` label.
    pub name_is_derived: bool,
    /// TDEF page that roots the table.
    pub tdef_page: u32,
    /// Rows recovered from readable pages.
    pub recovered_rows: usize,
    /// Data pages whose record directory could not be decoded.
    pub damaged_pages: Vec<u32>,
    /// Rows lost inside readable pages (bounded).
    pub row_findings: Vec<RowFinding>,
    /// True when `row_findings` hit [`MAX_ROW_FINDINGS`].
    pub row_findings_truncated: bool,
}

/// The full outcome of one salvage run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalvageReport {
    /// Source file, read-only.
    pub source: PathBuf,
    /// Format family the source declared.
    pub format: crate::port::DatabaseFormat,
    /// New verified file the rows were written to, when requested.
    pub target: Option<PathBuf>,
    /// Pages the scan walked (including page 0).
    pub pages_scanned: u32,
    /// Page-level defects (bounded, `truncated` says when).
    pub findings: Vec<PageFinding>,
    /// True when `findings` hit [`MAX_FINDINGS`].
    pub findings_truncated: bool,
    /// Recovered tables in catalog/TDEF order.
    pub tables: Vec<SalvagedTable>,
    /// Sum of every table's `recovered_rows`.
    pub recovered_rows: usize,
}

impl SalvageReport {
    /// A report with the source header facts already known.
    pub fn new(
        source: PathBuf,
        format: crate::port::DatabaseFormat,
        target: Option<PathBuf>,
        pages_scanned: u32,
    ) -> Self {
        Self {
            source,
            format,
            target,
            pages_scanned,
            findings: Vec::new(),
            findings_truncated: false,
            tables: Vec::new(),
            recovered_rows: 0,
        }
    }

    /// Adds one page finding while the bound allows it.
    pub fn push_finding(&mut self, page: u32, kind: PageKind, reason: impl Into<String>) {
        if self.findings.len() >= MAX_FINDINGS {
            self.findings_truncated = true;
            return;
        }
        self.findings.push(PageFinding {
            page,
            kind,
            reason: reason.into(),
        });
    }

    /// Adds a table and accounts its recovered rows.
    pub fn push_table(&mut self, table: SalvagedTable) {
        self.recovered_rows += table.recovered_rows;
        self.tables.push(table);
    }

    /// Total row findings across all tables (bounded per table).
    pub fn row_finding_count(&self) -> usize {
        self.tables
            .iter()
            .map(|table| table.row_findings.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> SalvageReport {
        SalvageReport::new(
            PathBuf::from("broken.mdb"),
            crate::port::DatabaseFormat::Jet4,
            None,
            4,
        )
    }

    #[test]
    fn findings_are_bounded_and_the_flag_says_so() {
        let mut report = report();
        for page in 0..(MAX_FINDINGS as u32 + 7) {
            report.push_finding(page, PageKind::Unknown, "unknown page type");
        }
        assert_eq!(report.findings.len(), MAX_FINDINGS);
        assert!(report.findings_truncated);
        assert_eq!(report.findings[0].page, 0);
    }

    #[test]
    fn tables_account_their_recovered_rows() {
        let mut report = report();
        assert_eq!(report.recovered_rows, 0);
        report.push_table(SalvagedTable {
            name: "Items".into(),
            name_is_derived: false,
            tdef_page: 3,
            recovered_rows: 7,
            damaged_pages: vec![9],
            row_findings: Vec::new(),
            row_findings_truncated: false,
        });
        report.push_table(SalvagedTable {
            name: "tdef_0004".into(),
            name_is_derived: true,
            tdef_page: 4,
            recovered_rows: 2,
            damaged_pages: Vec::new(),
            row_findings: Vec::new(),
            row_findings_truncated: false,
        });
        assert_eq!(report.recovered_rows, 9);
        assert_eq!(report.tables.len(), 2);
        assert_eq!(report.row_finding_count(), 0);
    }
}
