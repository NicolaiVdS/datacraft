//! Long-value (memo/OLE) resolution (step 2.3, item H6).
//!
//! Reference: `docs/FORMAT-JET.md` ("Memo / OLE"). Inline values are handled
//! by [`crate::jet::row::decode_row`]; this module resolves single LVAL
//! records (`0x40000000`) and record chains (`0x00000000`).

use crate::error::StorageError;
use crate::jet::data_page::DataPage;
use crate::jet::page::PAGE_TYPE_DATA;
use crate::jet::page::page_type;

/// Whole-file wrapper of [`resolve_pages`] for callers that hold the bytes
/// (tests). New code passes a page source instead.
pub fn resolve(
    file: &[u8],
    page_size: usize,
    length_and_flags: u32,
    record_pointer: u32,
    jet3: bool,
) -> Result<Vec<u8>, StorageError> {
    let pages = crate::jet::pages::SlicePages::with_page_size(file, page_size);
    resolve_pages(&pages, length_and_flags, record_pointer, jet3)
}

/// Resolves a memo/OLE value given its 12-byte header fields.
///
/// `length_and_flags` is the first u32 of the header (length in the low 30
/// bits, storage form in the two top bits), `record_pointer` the second u32
/// (`(page << 8) | row`).
pub(crate) fn resolve_pages(
    pages: &dyn crate::jet::pages::PageSource,
    length_and_flags: u32,
    record_pointer: u32,
    jet3: bool,
) -> Result<Vec<u8>, StorageError> {
    let header = pages.header();
    let file_bytes = header.page_count * header.page_size;
    let total_len = (length_and_flags & 0x3FFF_FFFF) as usize;
    match length_and_flags & 0xC000_0000 {
        0x8000_0000 => Err(StorageError::Corrupt {
            context: "LVAL".into(),
            detail: "inline memo reached the resolver — the row decoder handles inline data".into(),
        }),
        0x4000_0000 => {
            let (page, row) = split_pointer(record_pointer)?;
            let data = read_record(pages, page, row, jet3)?;
            Ok(take_exact(&data, total_len)?)
        }
        _ => {
            // Chain of type-2 records: [next pointer u32][data], 0 ends it.
            // The declared length is untrusted: never reserve more than the
            // input file itself can back (M26).
            let mut out = Vec::with_capacity(total_len.min(file_bytes));
            let mut pointer = record_pointer;
            let mut visited = std::collections::HashSet::new();
            loop {
                if !visited.insert(pointer) {
                    return Err(StorageError::Corrupt {
                        context: "LVAL chain".into(),
                        detail: format!("chain revisits record {pointer:#010x}"),
                    });
                }
                let (page, row) = split_pointer(pointer)?;
                let record = read_record(pages, page, row, jet3)?;
                if record.len() < 4 {
                    return Err(StorageError::Corrupt {
                        context: "LVAL chain".into(),
                        detail: format!(
                            "record at {pointer:#010x} is shorter than its next pointer"
                        ),
                    });
                }
                let next = u32::from_le_bytes([record[0], record[1], record[2], record[3]]);
                out.extend_from_slice(&record[4..]);
                if out.len() > total_len {
                    return Err(StorageError::Corrupt {
                        context: "LVAL chain".into(),
                        detail: format!("chain exceeds declared memo length {total_len}"),
                    });
                }
                if next == 0 || out.len() >= total_len {
                    break;
                }
                pointer = next;
            }
            if out.len() < total_len {
                return Err(StorageError::Corrupt {
                    context: "LVAL chain".into(),
                    detail: format!(
                        "chain ended after {} of declared memo length {total_len} bytes",
                        out.len()
                    ),
                });
            }
            Ok(take_exact(&out, total_len)?)
        }
    }
}

fn split_pointer(pointer: u32) -> Result<(u32, u16), StorageError> {
    let page = pointer >> 8;
    let row = (pointer & 0xFF) as u16;
    if page == 0 {
        return Err(StorageError::Corrupt {
            context: "LVAL chain".into(),
            detail: "record pointer names page 0 (the header page)".into(),
        });
    }
    Ok((page, row))
}

fn read_record(
    pages: &dyn crate::jet::pages::PageSource,
    page: u32,
    row: u16,
    jet3: bool,
) -> Result<Vec<u8>, StorageError> {
    let page_bytes = pages.page(page)?;
    if page_type(&page_bytes) != PAGE_TYPE_DATA {
        return Err(StorageError::Corrupt {
            context: "LVAL chain".into(),
            detail: format!("page {page} is not a data page"),
        });
    }
    let decoded = if jet3 {
        DataPage::decode_jet3(&page_bytes)?
    } else {
        DataPage::decode(&page_bytes)?
    };
    let slot = decoded.records.get(row as usize);
    match slot {
        Some((start, end, _)) => {
            page_bytes
                .get(*start..*end)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| StorageError::Corrupt {
                    context: "LVAL chain".into(),
                    detail: format!(
                        "LVAL page {page} record {row} spans {start}..{end} beyond the page \
                     ({} bytes)",
                        page_bytes.len()
                    ),
                })
        }
        None => Err(StorageError::Corrupt {
            context: "LVAL chain".into(),
            detail: format!(
                "LVAL page {page} has no usable record {row} (holds {} slots)",
                decoded.records.len()
            ),
        }),
    }
}

fn take_exact(data: &[u8], len: usize) -> Result<Vec<u8>, StorageError> {
    if data.len() < len {
        return Err(StorageError::Corrupt {
            context: "LVAL".into(),
            detail: format!("record holds {} bytes, memo declares {len}", data.len()),
        });
    }
    Ok(data[..len].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// H62: a type-2 chain record that is exactly a self-referencing next
    /// pointer (no data) used to loop forever — the walk now names the repeat.
    #[test]
    fn a_self_referencing_chain_is_refused_instead_of_looping() {
        let page_size = 4096usize;
        let mut file = vec![0u8; page_size * 2];
        let page = page_size;
        file[page] = PAGE_TYPE_DATA;
        file[page + 4..page + 8].copy_from_slice(b"LVAL");
        file[page + 12..page + 14].copy_from_slice(&1u16.to_le_bytes());
        let start = page_size - 4; // a record of exactly the next pointer
        file[page + 14..page + 16].copy_from_slice(&(start as u16).to_le_bytes());
        file[page + start..page + start + 4].copy_from_slice(&0x0000_0100u32.to_le_bytes());

        let pages = crate::jet::pages::SlicePages::with_page_size(&file, page_size);
        let error = resolve_pages(&pages, 16, 0x0000_0100, false)
            .expect_err("a self-referencing chain cannot terminate");
        assert!(
            error.to_string().contains("revisits record"),
            "the error names the repeat: {error}"
        );
    }
}
