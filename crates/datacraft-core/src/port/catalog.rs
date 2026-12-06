//! Read-only catalog surfaces: tables, native objects and metadata
//! (phase 137, step 137.2; item M160; split from `port.rs`).

use super::{
    LinkedTable, NativeObject, NativeQuery, NativeView, PortError, Relationship, RelationshipGroup,
    SourceFacts, SourceIndex, SourceTrigger,
};
use crate::schema::TableDef;

/// Everything a driver can *report* about the open file without writing:
/// the table catalog, native views/indexes/triggers, links, native
/// Access objects, relationships, saved queries, macros and the VBA
/// project.
pub trait CatalogPort {
    /// Catalog of table definitions in storage order.
    fn tables(&self) -> Vec<TableDef>;
    /// Views that live in the opened file itself (phase 73, step 73.1;
    /// item M90) — read-only, never DataCraft's design layer. The default
    /// is empty: Jet/ACE and CSV carry none.
    fn native_views(&self) -> Result<Vec<NativeView>, PortError> {
        Ok(Vec::new())
    }
    /// Indexes that live in the opened file itself (phase 73, step 73.2;
    /// item M90) — read-only inventory. The default is empty.
    fn indexes(&self) -> Result<Vec<SourceIndex>, PortError> {
        Ok(Vec::new())
    }
    /// Triggers that live in the opened file itself (phase 73, step 73.2;
    /// item M90) — inventory only, never created or executed. The default
    /// is empty.
    fn triggers(&self) -> Result<Vec<SourceTrigger>, PortError> {
        Ok(Vec::new())
    }
    /// Driver facts and the file's own health verdict (phase 73, step
    /// 73.3; item M91). Read at open: the check is bounded and runs once.
    /// The default reports no facts and a healthy file.
    fn source_facts(&self) -> SourceFacts {
        SourceFacts::default()
    }
    /// Native Access forms/reports named by the catalog (phase 74, step
    /// 74.1; item M87) — read-only inventory, definitions never decoded.
    /// The default is empty.
    fn native_objects(&self) -> Result<Vec<NativeObject>, PortError> {
        Ok(Vec::new())
    }
    /// Linked tables of the opened file (phase 100, step 100.1; item
    /// M131; roadmap §9 stage 0) — read-only inventory, never resolved
    /// and never dialled. The default is empty: only a backend whose
    /// catalog records links reports any.
    fn linked_tables(&self) -> Result<Vec<LinkedTable>, PortError> {
        Ok(Vec::new())
    }
    /// Referential relationships of the open database.
    fn relationships(&self) -> Result<Vec<Relationship>, PortError>;

    /// Composite groupings of the declared relationships (step 87.1,
    /// item M103). The default is `None` — a driver that does not carry
    /// constraint names lets the follow resolution group entries between
    /// the same two tables instead (documented boundary).
    fn relationship_groups(&self) -> Option<Vec<RelationshipGroup>> {
        None
    }
    /// Native saved queries of the open database (step 15.3, M3).
    /// Backends without native queries return an empty list.
    fn native_queries(&self) -> Result<Vec<NativeQuery>, PortError> {
        Ok(Vec::new())
    }
    /// Named macros of the open database (step 17.1, L4). Backends without
    /// macros return an empty list; definitions are read-only.
    fn macros(&self) -> Result<Vec<crate::macro_def::MacroDef>, PortError> {
        Ok(Vec::new())
    }
    /// Extracted VBA project of the open database (step 17.2, L5).
    /// Backends without a decoded project return `None`; extraction errors
    /// are reported so the core can surface them without blocking the open.
    fn vba_project(&self) -> Result<Option<crate::vba::VbaProject>, PortError> {
        Ok(None)
    }
}
