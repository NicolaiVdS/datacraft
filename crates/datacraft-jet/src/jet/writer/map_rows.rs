//! Usage-map relocation and TDEF pointer patches (phase 147 split; L30).

use crate::StorageError;
use crate::jet::data_page::DataPage;
use crate::jet::usage_map::{MapRef, UsageMap};
use crate::jet::writer::Jet4Writer;

impl Jet4Writer {
    /// Whether `map_ref` shares its data page with other rows (the table's
    /// usage page) — the condition for relocating a grown row.
    pub(crate) fn map_page_is_shared(&self, map_ref: MapRef) -> Result<bool, StorageError> {
        let page = self.header.page_slice(&self.file, map_ref.page)?;
        let decoded = DataPage::decode(page)?;
        Ok(decoded.records.len() > 1)
    }

    /// Moves one grown usage-map row onto a fresh data page owned by page
    /// 0 (the usage-page convention) and answers its new reference.
    pub(crate) fn relocate_map_row(&mut self, map: &UsageMap) -> Result<MapRef, StorageError> {
        let mut map = map.clone();
        map.shift_to_fit(self.map_bitmap_limit);
        let page = self.append_page()?;
        self.write_fresh_data_page(page, 0, &[map.encode_row()])?;
        Ok(MapRef { page, row: 0 })
    }

    /// Patches the TDEF `used_pages` dword (block offset 47) to `map_ref`.
    pub(crate) fn write_used_pages_ref(
        &mut self,
        tdef_page: u32,
        map_ref: MapRef,
    ) -> Result<(), StorageError> {
        self.check_map_ref(tdef_page, map_ref, "used_pages")?;
        let raw = map_ref.pack().to_le_bytes();
        self.write_tdef_block(tdef_page, 47, &raw)
    }

    /// Patches the TDEF `free_pages` dword (block offset 51) to `map_ref`.
    pub(crate) fn write_free_pages_ref(
        &mut self,
        tdef_page: u32,
        map_ref: MapRef,
    ) -> Result<(), StorageError> {
        self.check_map_ref(tdef_page, map_ref, "free_pages")?;
        let raw = map_ref.pack().to_le_bytes();
        self.write_tdef_block(tdef_page, 51, &raw)
    }

    /// A map reference may never point past the file's last page (a stale
    /// or mis-decoded pointer otherwise fails much later with a misleading
    /// "not a data page").
    pub(crate) fn check_map_ref(
        &self,
        tdef_page: u32,
        map_ref: MapRef,
        field: &str,
    ) -> Result<(), StorageError> {
        if map_ref.page >= self.header.page_count as u32 {
            return Err(StorageError::Corrupt {
                context: "usage map".into(),
                detail: format!(
                    "TDEF page {tdef_page} {field} points at page {} (row {}) beyond the \
                     {}-page file",
                    map_ref.page, map_ref.row, self.header.page_count
                ),
            });
        }
        Ok(())
    }
}
