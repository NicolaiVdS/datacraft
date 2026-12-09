//! Crash-safe rollback journal for in-place page commits (phase 153, step
//! 153.1; item M171).
//!
//! A write session no longer replaces the whole database. It records the
//! on-disk pre-image of every page it changes in `<database>.datacraft-journal`,
//! flushes that journal, writes the changed pages in place, flushes the
//! database and finally unlinks the journal — the unlink is the commit
//! point. An interrupted commit leaves a matching journal behind; the next
//! open restores the pre-images, truncates the file to its original length
//! and removes the journal before any page is read.
//!
//! Journal layout (all integers little-endian):
//!
//! ```text
//! 0x00  8   magic "DCRJRNL1"
//! 0x08  2   format version (1)
//! 0x0A  4   page size
//! 0x0E  8   original file length in bytes
//! 0x16  8   page-0 fingerprint (tail counter word zeroed)
//! 0x1E  4   pre-image count
//! 0x22  …   entries: u32 page number + page-size raw on-disk bytes
//! end   8   FNV-1a checksum over every preceding byte
//! ```
//!
//! A journal is written to a sibling temporary file, flushed and renamed,
//! so the name never refers to a torn header. A journal whose magic,
//! checksum, geometry or page-0 fingerprint does not match the database is
//! refused precisely and never applied: a foreign journal must not mutate
//! the file it happens to sit beside.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::error::StorageError;

/// Journal file suffix appended to the database path.
pub(crate) const JOURNAL_SUFFIX: &str = ".datacraft-journal";
/// Journal magic (8 bytes).
const MAGIC: &[u8; 8] = b"DCRJRNL1";
/// Journal format version.
const VERSION: u16 = 1;
/// Page-0 offset of the tail counter word (the only page-0 word a commit
/// changes; it is excluded from the fingerprint).
const TAIL_COUNTER_AT: usize = 0xE02;
/// Fixed header length before the entries.
const HEADER_LEN: usize = 0x22;
/// Checksum length.
const CHECKSUM_LEN: usize = 8;

/// A parsed journal.
#[derive(Debug)]
pub(crate) struct Journal {
    /// Page size of the database the journal belongs to.
    pub(crate) page_size: u32,
    /// File length before the interrupted commit.
    pub(crate) original_len: u64,
    /// Stable page-0 fingerprint (see [`fingerprint`]).
    pub(crate) fingerprint: u64,
    /// Raw on-disk pre-image of every changed page.
    pub(crate) pages: Vec<(u32, Vec<u8>)>,
}

/// Path of the rollback journal beside `database`.
pub(crate) fn journal_path(database: &Path) -> PathBuf {
    let mut path = database.as_os_str().to_os_string();
    path.push(JOURNAL_SUFFIX);
    PathBuf::from(path)
}

/// FNV-1a over one page, with the mutable tail counter word excluded.
pub(crate) fn fingerprint(page_zero: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (index, byte) in page_zero.iter().enumerate() {
        let value = if (TAIL_COUNTER_AT..TAIL_COUNTER_AT + 2).contains(&index) {
            0
        } else {
            *byte
        };
        hash ^= u64::from(value);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// Writes a complete journal for `pages` and flushes it before returning.
///
/// The caller must have read the pre-images from the live file. An
/// existing journal is refused: it belongs to an interrupted commit that
/// has not been recovered yet.
pub(crate) fn write(
    database: &Path,
    page_size: u32,
    original_len: u64,
    page_zero_fingerprint: u64,
    pages: &[(u32, Vec<u8>)],
) -> Result<(), StorageError> {
    let path = journal_path(database);
    if path.exists() {
        return Err(corrupt(format!(
            "{} is already present — recover or remove it before writing",
            path.display()
        )));
    }
    let bytes = encode(page_size, original_len, page_zero_fingerprint, pages)?;
    let temp = temporary_path(&path);
    let _ = std::fs::remove_file(&temp);
    let write_result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, &path)
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp);
        return Err(StorageError::Io(error));
    }
    Ok(())
}

/// Restores a matching journal and removes it. `false` means no journal
/// existed; a mismatched journal is a precise refusal and leaves both files
/// untouched.
pub(crate) fn recover(database: &Path) -> Result<bool, StorageError> {
    let path = journal_path(database);
    if !path.exists() {
        return Ok(false);
    }
    let journal = read(&path)?;
    let mut disk = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(database)
        .map_err(StorageError::Io)?;
    let current_len = disk.metadata().map_err(StorageError::Io)?.len();
    if current_len < u64::from(journal.page_size) {
        return Err(mismatch(format!(
            "{} holds {current_len} bytes, shorter than one {} byte page",
            database.display(),
            journal.page_size
        )));
    }
    let mut page_zero = vec![0u8; journal.page_size as usize];
    disk.seek(SeekFrom::Start(0)).map_err(StorageError::Io)?;
    disk.read_exact(&mut page_zero).map_err(StorageError::Io)?;
    let current = fingerprint(&page_zero);
    if current != journal.fingerprint {
        return Err(mismatch(format!(
            "the journal fingerprint {:#018x} does not match the database's \
             page-0 fingerprint {current:#018x}",
            journal.fingerprint
        )));
    }
    if current_len < journal.original_len {
        return Err(mismatch(format!(
            "the database is {current_len} bytes, shorter than the journal's \
             original length {}",
            journal.original_len
        )));
    }
    for (page, image) in &journal.pages {
        let offset = u64::from(*page) * u64::from(journal.page_size);
        disk.seek(SeekFrom::Start(offset))
            .map_err(StorageError::Io)?;
        disk.write_all(image).map_err(StorageError::Io)?;
    }
    disk.set_len(journal.original_len)
        .map_err(StorageError::Io)?;
    disk.sync_all().map_err(StorageError::Io)?;
    drop(disk);
    std::fs::remove_file(&path).map_err(StorageError::Io)?;
    Ok(true)
}

/// Parses and validates one journal file.
pub(crate) fn read(path: &Path) -> Result<Journal, StorageError> {
    let bytes = std::fs::read(path).map_err(StorageError::Io)?;
    decode(&bytes)
}

fn encode(
    page_size: u32,
    original_len: u64,
    page_zero_fingerprint: u64,
    pages: &[(u32, Vec<u8>)],
) -> Result<Vec<u8>, StorageError> {
    if page_size == 0 || !original_len.is_multiple_of(u64::from(page_size)) {
        return Err(corrupt(format!(
            "invalid journal geometry: page size {page_size}, original length {original_len}"
        )));
    }
    for (page, image) in pages {
        if image.len() != page_size as usize {
            return Err(corrupt(format!(
                "pre-image of page {page} is {} bytes, expected {page_size}",
                image.len()
            )));
        }
        if u64::from(*page) * u64::from(page_size) >= original_len {
            return Err(corrupt(format!(
                "pre-image of page {page} lies beyond the original file length"
            )));
        }
    }
    let count = u32::try_from(pages.len())
        .map_err(|_| corrupt("the journal pre-image count does not fit u32".to_owned()))?;
    let mut out =
        Vec::with_capacity(HEADER_LEN + pages.len() * (4 + page_size as usize) + CHECKSUM_LEN);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&page_size.to_le_bytes());
    out.extend_from_slice(&original_len.to_le_bytes());
    out.extend_from_slice(&page_zero_fingerprint.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    for (page, image) in pages {
        out.extend_from_slice(&page.to_le_bytes());
        out.extend_from_slice(image);
    }
    let checksum = fnv1a(&out);
    out.extend_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

fn decode(bytes: &[u8]) -> Result<Journal, StorageError> {
    if bytes.len() < HEADER_LEN + CHECKSUM_LEN {
        return Err(corrupt("the journal is shorter than its header".to_owned()));
    }
    if &bytes[..MAGIC.len()] != MAGIC {
        return Err(corrupt("the journal magic does not match".to_owned()));
    }
    let version = u16::from_le_bytes(bytes[8..10].try_into().expect("2 bytes"));
    if version != VERSION {
        return Err(corrupt(format!(
            "unsupported journal version {version} (this build writes {VERSION})"
        )));
    }
    let page_size = u32::from_le_bytes(bytes[10..14].try_into().expect("4 bytes"));
    let original_len = u64::from_le_bytes(bytes[14..22].try_into().expect("8 bytes"));
    let fingerprint = u64::from_le_bytes(bytes[22..30].try_into().expect("8 bytes"));
    let count = u32::from_le_bytes(bytes[30..34].try_into().expect("4 bytes"));
    if page_size == 0 || !original_len.is_multiple_of(u64::from(page_size)) {
        return Err(corrupt(format!(
            "invalid journal geometry: page size {page_size}, original length {original_len}"
        )));
    }
    let entry_len = 4usize
        .checked_add(page_size as usize)
        .ok_or_else(|| corrupt("the journal page size overflows".to_owned()))?;
    let expected = HEADER_LEN
        .checked_add(
            (count as usize)
                .checked_mul(entry_len)
                .ok_or_else(|| corrupt("the journal pre-image count overflows".to_owned()))?,
        )
        .and_then(|len| len.checked_add(CHECKSUM_LEN))
        .ok_or_else(|| corrupt("the journal length overflows".to_owned()))?;
    if bytes.len() != expected {
        return Err(corrupt(format!(
            "the journal is {} bytes, its header implies {expected}",
            bytes.len()
        )));
    }
    let body = &bytes[..bytes.len() - CHECKSUM_LEN];
    let stored = u64::from_le_bytes(
        bytes[bytes.len() - CHECKSUM_LEN..]
            .try_into()
            .expect("8 bytes"),
    );
    if fnv1a(body) != stored {
        return Err(corrupt("the journal checksum does not match".to_owned()));
    }
    let mut pages = Vec::with_capacity(count as usize);
    let mut at = HEADER_LEN;
    for _ in 0..count {
        let page = u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
        at += 4;
        let image = bytes[at..at + page_size as usize].to_vec();
        at += page_size as usize;
        if u64::from(page) * u64::from(page_size) >= original_len {
            return Err(corrupt(format!(
                "the journal pre-image of page {page} lies beyond the original file length"
            )));
        }
        pages.push((page, image));
    }
    Ok(Journal {
        page_size,
        original_len,
        fingerprint,
        pages,
    })
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(".tmp");
    PathBuf::from(temp)
}

fn corrupt(detail: String) -> StorageError {
    StorageError::Corrupt {
        context: "rollback journal".into(),
        detail,
    }
}

fn mismatch(detail: String) -> StorageError {
    StorageError::Corrupt {
        context: "rollback journal".into(),
        detail: format!("refusing to apply the journal: {detail}"),
    }
}

#[cfg(test)]
mod tests;
