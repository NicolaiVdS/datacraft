//! The writer plumbing of the Jet4 port (the proactive L30 split of
//! `port_adapter.rs`): table identity lookups and the single writer
//! choke point every write path funnels through — including the Access
//! lock-file guard (step 53.1, item M59) and the crash-safe in-place page
//! commit with its temporary rollback journal (phase 153, step 153.1;
//! item M171).

use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use datacraft_core::port::PortError;
use datacraft_core::schema::TableDef;

use crate::error::StorageError;
use crate::jet::complex::ComplexCatalog;
use crate::jet::crypto::PageEncryption;
use crate::jet::header::FileHeader;
use crate::jet::journal;
use crate::jet::reader::Jet4TableReader;
use crate::jet::writer::Jet4Writer;
use crate::port_errors::{map_open, map_write, no_database};

use super::Jet4Port;

/// One page whose content the writer changed.
struct DirtyPage {
    page: u32,
    /// Pre-image (decrypted); `None` for a page appended by this commit.
    before: Option<Vec<u8>>,
    /// Final decrypted content.
    after: Vec<u8>,
}

impl Jet4Port {
    /// TDEF page of a catalogued table (the writer's identity).
    pub(super) fn page_of(&self, table: &str) -> Result<u32, PortError> {
        self.pages
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(table))
            .map(|(_, page)| *page)
            .ok_or_else(|| PortError::TableNotFound(table.to_owned()))
    }

    /// Domain definition of a catalogued table.
    pub(super) fn definition_of(&self, table: &str) -> Result<&TableDef, PortError> {
        self.tables
            .iter()
            .find(|definition| definition.name.eq_ignore_ascii_case(table))
            .ok_or_else(|| PortError::TableNotFound(table.to_owned()))
    }

    /// Runs one schema-affecting writer operation: the catalog inventory is
    /// re-read after the commit. A failed operation leaves the file and the
    /// in-memory state untouched. A locked session (a sibling Access lock
    /// file) answers the precise read-only refusal before any writer work
    /// starts (step 53.1, item M59).
    pub(super) fn with_writer<T>(
        &mut self,
        op: impl FnOnce(&mut Jet4Writer) -> Result<T, StorageError>,
    ) -> Result<T, PortError> {
        self.write_session(op, true)
    }

    /// Runs one row-only writer operation (insert/update/delete/cascade).
    /// The table inventory cannot change, so the catalog and the table
    /// definitions stay in memory instead of being re-read — the derived
    /// per-table caches live on the fresh reader and are therefore
    /// invalidated (phase 153, step 153.2; item M172).
    pub(super) fn with_row_writer<T>(
        &mut self,
        op: impl FnOnce(&mut Jet4Writer) -> Result<T, StorageError>,
    ) -> Result<T, PortError> {
        self.write_session(op, false)
    }

    fn write_session<T>(
        &mut self,
        op: impl FnOnce(&mut Jet4Writer) -> Result<T, StorageError>,
        refresh_catalog: bool,
    ) -> Result<T, PortError> {
        if self.lock_file.is_some() {
            return Err(self.locked_error());
        }
        let path = self.path.clone().ok_or_else(no_database)?;
        let (bytes, encryption, header_info) = {
            let reader = self.reader.as_ref().ok_or_else(no_database)?;
            (
                reader.materialize().map_err(map_write)?,
                reader.encryption().copied(),
                reader.header_info().cloned(),
            )
        };
        let mut writer = Jet4Writer::new(bytes).map_err(map_write)?;
        let out = op(&mut writer).map_err(map_write)?;
        writer.advance_tail_counter().map_err(map_write)?;
        let decrypted = writer.into_file();
        {
            let reader = self.reader.as_ref().ok_or_else(no_database)?;
            persist_in_place(&path, reader, &decrypted, encryption.as_ref())?;
        }
        // The writer works on decrypted bytes; the new reader is built from
        // the same image (no second whole-file materialization), so page
        // encryption and the page-0 facts ride along unchanged.
        let reader = Jet4TableReader::from_decrypted_keeping(decrypted, encryption, header_info)
            .map_err(map_open)?;
        if refresh_catalog {
            let complex = ComplexCatalog::read(&reader).map_err(map_open)?;
            let entries = super::collect_tables(&reader, &complex)?;
            self.tables = entries.iter().map(|(def, _)| def.clone()).collect();
            self.pages = entries
                .into_iter()
                .map(|(def, page)| (def.name, page))
                .collect();
            self.complex = complex;
        }
        self.reader = Some(reader);
        Ok(out)
    }
}

/// Persists `decrypted` at `path` page by page: journal the pre-images of
/// the changed pages, flush, write only those pages, flush, unlink the
/// journal as the commit point. Pages appended by the commit need no
/// pre-image — recovery truncates to the original length.
fn persist_in_place(
    path: &Path,
    reader: &Jet4TableReader,
    decrypted: &[u8],
    encryption: Option<&PageEncryption>,
) -> Result<(), PortError> {
    let header = reader.header().clone();
    let dirty = changed_pages(reader, decrypted).map_err(map_write)?;
    if dirty.is_empty() {
        return Ok(());
    }
    let original_len = (header.page_count * header.page_size) as u64;
    let preimages = journal_preimages(&dirty, &header, encryption).map_err(map_write)?;
    let page_zero =
        page_zero_preimage(decrypted, &header, encryption, &preimages).map_err(map_write)?;
    journal::write(
        path,
        header.page_size as u32,
        original_len,
        journal::fingerprint(&page_zero),
        &preimages,
    )
    .map_err(map_write)?;
    let write_result = write_pages(path, &dirty, &header, encryption);
    if let Err(error) = write_result {
        // Roll back through the same recovery path a crash would take; the
        // journal stays if even that fails, so the next open still restores.
        let _ = journal::recover(path);
        return Err(map_write(error));
    }
    std::fs::remove_file(journal::journal_path(path))
        .map_err(StorageError::Io)
        .map_err(map_write)?;
    Ok(())
}

/// Compares every page of `decrypted` with the reader's pre-commit image.
fn changed_pages(
    reader: &Jet4TableReader,
    decrypted: &[u8],
) -> Result<Vec<DirtyPage>, StorageError> {
    let header = reader.header();
    let page_size = header.page_size;
    let original_pages = header.page_count;
    let final_pages = decrypted.len() / page_size;
    let mut pages = Vec::new();
    for page in 0..final_pages as u32 {
        let start = page as usize * page_size;
        let after = &decrypted[start..start + page_size];
        if (page as usize) < original_pages {
            let before = reader.page(page)?;
            if before.as_ref() != after {
                pages.push(DirtyPage {
                    page,
                    before: Some(before.to_vec()),
                    after: after.to_vec(),
                });
            }
        } else {
            pages.push(DirtyPage {
                page,
                before: None,
                after: after.to_vec(),
            });
        }
    }
    Ok(pages)
}

/// On-disk pre-images of the pages that existed before the commit.
fn journal_preimages(
    dirty: &[DirtyPage],
    header: &FileHeader,
    encryption: Option<&PageEncryption>,
) -> Result<Vec<(u32, Vec<u8>)>, StorageError> {
    let mut preimages = Vec::new();
    for entry in dirty {
        let Some(before) = &entry.before else {
            continue;
        };
        let mut raw = before.clone();
        crate::jet::crypto::encrypt_page(entry.page, &mut raw, header, encryption)?;
        preimages.push((entry.page, raw));
    }
    Ok(preimages)
}

/// The raw page-0 image the fingerprint is computed over (it cannot change
/// between the pre-image and the final image except for the tail word,
/// which the fingerprint excludes).
fn page_zero_preimage(
    decrypted: &[u8],
    header: &FileHeader,
    encryption: Option<&PageEncryption>,
    preimages: &[(u32, Vec<u8>)],
) -> Result<Vec<u8>, StorageError> {
    if let Some((_, raw)) = preimages.iter().find(|(page, _)| *page == 0) {
        return Ok(raw.clone());
    }
    let mut raw = decrypted[..header.page_size].to_vec();
    crate::jet::crypto::encrypt_page(0, &mut raw, header, encryption)?;
    Ok(raw)
}

/// Writes the final images of the changed pages in place and flushes them.
fn write_pages(
    path: &Path,
    dirty: &[DirtyPage],
    header: &FileHeader,
    encryption: Option<&PageEncryption>,
) -> Result<(), StorageError> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(StorageError::Io)?;
    for entry in dirty {
        let mut raw = entry.after.clone();
        crate::jet::crypto::encrypt_page(entry.page, &mut raw, header, encryption)?;
        let offset = u64::from(entry.page) * u64::from(header.page_size as u32);
        file.seek(SeekFrom::Start(offset))
            .map_err(StorageError::Io)?;
        file.write_all(&raw).map_err(StorageError::Io)?;
    }
    file.sync_all().map_err(StorageError::Io)
}
