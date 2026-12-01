//! The .ods writer (phase 110, step 110.2; roadmap §11).
//!
//! `spreadsheet-ods` behind the optional `ods-export` feature — the
//! `pdf-export` precedent: a default-feature core carries no zip stack,
//! and the shipped client roots enable the feature. The document is
//! built in memory and only then written, so a failure anywhere before
//! the save never leaves a partial file.
//!
//! Determinism (the export rule) needs a normalization pass: the
//! library emits the root elements' `xmlns` attributes and the
//! manifest's file entries from `HashMap` iteration order — same
//! document, different bytes on every run. So the document is written
//! **uncompressed** (the members are raw XML text), the two volatile
//! orderings are sorted deterministically — a pure permutation, the
//! member sizes stay identical — the zip timestamps are pinned to a
//! fixed stamp (the same date the xlsx writer uses), and every member's
//! CRC is recomputed. Same input, byte-identical file. The cell
//! contract is the shared spreadsheet one (the xlsx writer of step
//! 110.1); ODF defines no per-sheet row ceiling, so no capacity refusal
//! exists here.

use crate::export::ExportError;
#[cfg(not(feature = "ods-export"))]
use crate::export::ODS_FEATURE_MISSING;
#[cfg(feature = "ods-export")]
use crate::export::spreadsheet::{self, NativeCell};
use crate::schema::{FieldValue, TableDef};

/// Builds the document for `rows` of `table` in memory.
///
/// The header row carries the field names in storage order; one row per
/// record in storage order; the sheet name is the clamped table name.
#[cfg(feature = "ods-export")]
pub(crate) fn ods_bytes(
    table: &TableDef,
    rows: &[Vec<FieldValue>],
) -> Result<Vec<u8>, ExportError> {
    let mut book = spreadsheet_ods::WorkBook::new_empty();
    let mut sheet = spreadsheet_ods::Sheet::new(spreadsheet::sheet_name(&table.name));
    for (column, field) in table.fields.iter().enumerate() {
        sheet.set_value(0, coord(column)?, field.name.as_str());
    }
    for (index, row) in rows.iter().enumerate() {
        if row.len() != table.fields.len() {
            return Err(shape_error(index, row.len(), table.fields.len()));
        }
        let sheet_row = coord(index + 1)?;
        for (column, (field, value)) in table.fields.iter().zip(row).enumerate() {
            let cell = spreadsheet::native_cell(value, Some(&field.kind)).map_err(|reason| {
                ExportError::Unrepresentable(format!(
                    "row {}, field {:?}: {reason}",
                    index + 1,
                    field.name
                ))
            })?;
            let sheet_column = coord(column)?;
            match cell {
                NativeCell::Empty => {}
                NativeCell::Boolean(flag) => {
                    sheet.set_value(sheet_row, sheet_column, flag);
                }
                NativeCell::Number(number) => {
                    sheet.set_value(sheet_row, sheet_column, number);
                }
                NativeCell::Text(text) => {
                    sheet.set_value(sheet_row, sheet_column, text.as_str());
                }
            }
        }
    }
    book.push_sheet(sheet);
    let mut bytes = spreadsheet_ods::write_ods_buf_uncompressed(&mut book, Vec::new())
        .map_err(|error| ExportError::Write(format!("ods document: {error}")))?;
    normalize_document(&mut bytes)?;
    Ok(bytes)
}

/// A default-feature core ships without the writer; the shipped client
/// roots enable the feature, so this answers precisely instead.
#[cfg(not(feature = "ods-export"))]
pub(crate) fn ods_bytes(
    _table: &TableDef,
    _rows: &[Vec<FieldValue>],
) -> Result<Vec<u8>, ExportError> {
    Err(ExportError::Write(ODS_FEATURE_MISSING.to_owned()))
}

/// Pins the container's volatile fields to fixed values (the module
/// docs record why): the zip DOS timestamps, the root elements'
/// attribute order, the manifest's entry order, and the CRCs that
/// cover the rewritten members.
///
/// The walk parses the container structure instead of blind pattern
/// matching — a payload could otherwise contain a header signature by
/// chance. Our own writer's output is the only input, so a malformed
/// structure is a loud failure, never a silent pass-through.
#[cfg(feature = "ods-export")]
fn normalize_document(bytes: &mut [u8]) -> Result<(), ExportError> {
    const LOCAL: [u8; 4] = [0x50, 0x4b, 0x03, 0x04];
    const CENTRAL: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
    const ZIP64_EOCD: [u8; 4] = [0x50, 0x4b, 0x06, 0x06];
    const ZIP64_LOCATOR: [u8; 4] = [0x50, 0x4b, 0x06, 0x07];
    const EOCD: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
    const PINNED_TIME: u16 = 0x0000; // 00:00:00
    const PINNED_DATE: u16 = 0x2821; // 2000-01-01 (the xlsx writer's stamp)

    let read_u16 = |bytes: &[u8], offset: usize| -> Result<u16, ExportError> {
        let slice = bytes
            .get(offset..offset + 2)
            .ok_or_else(|| ExportError::Write("ods document: truncated zip header".to_owned()))?;
        Ok(u16::from_le_bytes([slice[0], slice[1]]))
    };
    let read_u32 = |bytes: &[u8], offset: usize| -> Result<u32, ExportError> {
        let slice = bytes
            .get(offset..offset + 4)
            .ok_or_else(|| ExportError::Write("ods document: truncated zip header".to_owned()))?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    };
    let name_of = |bytes: &[u8], at: usize, len: usize| -> Result<String, ExportError> {
        bytes
            .get(at..at + len)
            .map(|raw| String::from_utf8_lossy(raw).into_owned())
            .ok_or_else(|| ExportError::Write("ods document: truncated zip name".to_owned()))
    };

    // Pass one over the local file headers: pin the timestamps, then
    // normalize the members the library emits in HashMap order. The
    // rewrites are pure permutations — member sizes stay identical, so
    // only the CRCs need refreshing afterwards.
    let mut members: Vec<(String, u32)> = Vec::new();
    let mut cursor = 0usize;
    while cursor + 4 <= bytes.len() && bytes[cursor..cursor + 4] == LOCAL {
        bytes[cursor + 10..cursor + 12].copy_from_slice(&PINNED_TIME.to_le_bytes());
        bytes[cursor + 12..cursor + 14].copy_from_slice(&PINNED_DATE.to_le_bytes());
        let name_length = read_u16(bytes, cursor + 26)? as usize;
        let extra_length = read_u16(bytes, cursor + 28)? as usize;
        let payload_length = read_u32(bytes, cursor + 18)? as usize;
        let name = name_of(bytes, cursor + 30, name_length)?;
        let payload = cursor + 30 + name_length;
        match name.as_str() {
            "meta.xml" | "settings.xml" | "styles.xml" | "content.xml" => {
                sort_root_attributes(&mut bytes[payload..payload + payload_length], &name)?;
            }
            "META-INF/manifest.xml" => {
                sort_manifest_entries(&mut bytes[payload..payload + payload_length])?;
            }
            _ => {}
        }
        let checksum = crc32(&bytes[payload..payload + payload_length]);
        bytes[cursor + 14..cursor + 18].copy_from_slice(&checksum.to_le_bytes());
        members.push((name, checksum));
        cursor = payload + payload_length + extra_length;
    }

    // Pass two over the central directory: pin the timestamps and
    // mirror every member's refreshed CRC (the local header carries it
    // at +14, the central copy at +16).
    let mut central = cursor;
    while central + 4 <= bytes.len() && bytes[central..central + 4] == CENTRAL {
        bytes[central + 12..central + 14].copy_from_slice(&PINNED_TIME.to_le_bytes());
        bytes[central + 14..central + 16].copy_from_slice(&PINNED_DATE.to_le_bytes());
        let name_length = read_u16(bytes, central + 28)? as usize;
        let extra_length = read_u16(bytes, central + 30)? as usize;
        let comment_length = read_u16(bytes, central + 32)? as usize;
        let name = name_of(bytes, central + 46, name_length)?;
        let checksum = members
            .iter()
            .find(|(member, _)| *member == name)
            .map(|(_, checksum)| *checksum)
            .ok_or_else(|| {
                ExportError::Write(format!("ods document: {name} has no local entry"))
            })?;
        bytes[central + 16..central + 20].copy_from_slice(&checksum.to_le_bytes());
        central += 46 + name_length + extra_length + comment_length;
    }
    cursor = central;

    // The trailing records carry no timestamps: the zip64 end marker
    // and locator (when present), then the end-of-central-directory
    // with its optional archive comment.
    if cursor + 4 <= bytes.len() && bytes[cursor..cursor + 4] == ZIP64_EOCD {
        let size = read_u32(bytes, cursor + 4)? as usize; // bytes after the 12-byte prefix
        cursor += 12 + size;
    }
    if cursor + 4 <= bytes.len() && bytes[cursor..cursor + 4] == ZIP64_LOCATOR {
        cursor += 20;
    }
    if cursor + 4 <= bytes.len() && bytes[cursor..cursor + 4] == EOCD {
        let comment = read_u16(bytes, cursor + 20)? as usize;
        cursor += 22 + comment;
    }
    if cursor != bytes.len() {
        return Err(ExportError::Write(format!(
            "ods document: unexpected zip structure — the walk stopped at {cursor} of {} bytes",
            bytes.len()
        )));
    }
    Ok(())
}

/// Sorts the root element's attributes lexicographically.
///
/// The library emits the document roots' `xmlns` attributes in
/// `HashMap` order; sorting them is a pure permutation of well-formed
/// `name="value"` pairs. Only the four document roots carry that
/// volatile region.
#[cfg(feature = "ods-export")]
fn sort_root_attributes(payload: &mut [u8], name: &str) -> Result<(), ExportError> {
    let text = std::str::from_utf8(payload)
        .map_err(|_| ExportError::Write(format!("ods document: {name} is not UTF-8")))?;
    let root_start = text
        .find("<office:document-")
        .ok_or_else(|| ExportError::Write(format!("ods document: {name} has no root element")))?;
    let attrs_start = text[root_start..]
        .find(' ')
        .map(|at| root_start + at + 1)
        .ok_or_else(|| {
            ExportError::Write(format!("ods document: {name} root has no attributes"))
        })?;
    // The root tag ends at the first '>' after its attributes; the
    // document declaration's `?>` sits before the root and must not
    // match.
    let attrs_end = attrs_start
        + text[attrs_start..].find('>').ok_or_else(|| {
            ExportError::Write(format!("ods document: {name} root is unterminated"))
        })?;
    let region = &text[attrs_start..attrs_end];
    let mut attributes = Vec::new();
    let mut cursor = 0usize;
    while cursor < region.len() {
        while region[cursor..].starts_with(' ') {
            cursor += 1;
        }
        let equals = region[cursor..].find('=').ok_or_else(|| {
            ExportError::Write(format!("ods document: {name} root attribute has no value"))
        })?;
        let attribute = &region[cursor..cursor + equals];
        let opens = region[cursor + equals..].starts_with("=\"");
        if !opens {
            return Err(ExportError::Write(format!(
                "ods document: {name} root attribute {attribute:?} is unquoted"
            )));
        }
        let value_start = cursor + equals + 2;
        let value_end = value_start
            + region[value_start..].find('"').ok_or_else(|| {
                ExportError::Write(format!(
                    "ods document: {name} root attribute {attribute:?} is unterminated"
                ))
            })?;
        attributes.push((
            attribute.to_owned(),
            region[value_start..value_end].to_owned(),
        ));
        cursor = value_end + 1;
    }
    attributes.sort();
    let sorted = attributes
        .iter()
        .map(|(attribute, value)| format!("{attribute}=\"{value}\""))
        .collect::<Vec<_>>()
        .join(" ");
    payload[attrs_start..attrs_end].copy_from_slice(sorted.as_bytes());
    Ok(())
}

/// Sorts the manifest's file entries lexicographically.
///
/// The library builds the manifest from a `HashMap`, so the entry
/// sequence changes per run; sorting the self-closing elements is a
/// pure permutation.
#[cfg(feature = "ods-export")]
fn sort_manifest_entries(payload: &mut [u8]) -> Result<(), ExportError> {
    let text = std::str::from_utf8(payload)
        .map_err(|_| ExportError::Write("ods document: the manifest is not UTF-8".to_owned()))?;
    let needle = "<manifest:file-entry ";
    let mut ranges = Vec::new();
    let mut entries = Vec::new();
    let mut search = 0usize;
    while let Some(at) = text[search..].find(needle) {
        let start = search + at;
        let end = start
            + text[start..].find("/>").ok_or_else(|| {
                ExportError::Write("ods document: a manifest entry is unterminated".to_owned())
            })?
            + 2;
        ranges.push((start, end));
        entries.push(text[start..end].to_owned());
        search = end;
    }
    if entries.is_empty() {
        return Err(ExportError::Write(
            "ods document: the manifest carries no entries".to_owned(),
        ));
    }
    let (first, _) = ranges[0];
    let (_, last) = ranges[ranges.len() - 1];
    entries.sort_unstable();
    payload[first..last].copy_from_slice(entries.concat().as_bytes());
    Ok(())
}

/// The zip CRC-32 (IEEE, reflected — the container's checksum).
#[cfg(feature = "ods-export")]
fn crc32(bytes: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut checksum = 0xFFFF_FFFFu32;
    for &byte in bytes {
        checksum ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (checksum & 1).wrapping_neg();
            checksum = (checksum >> 1) ^ (POLYNOMIAL & mask);
        }
    }
    !checksum
}

/// A row whose arity differs from the table's field count (the shared
/// phase-99 wording).
#[cfg(feature = "ods-export")]
fn shape_error(index: usize, found: usize, expected: usize) -> ExportError {
    ExportError::Shape(format!(
        "row {}: {found} values for {expected} fields",
        index + 1
    ))
}

/// A document coordinate (both rows and columns are `u32` in ODF).
#[cfg(feature = "ods-export")]
fn coord(value: usize) -> Result<u32, ExportError> {
    u32::try_from(value).map_err(|_| ExportError::Write(format!("{value}: out of the sheet range")))
}

#[cfg(all(test, feature = "ods-export"))]
mod tests {
    //! The normalization pass's error paths, exercised directly on
    //! synthetic buffers (the document contracts run through the command
    //! bus in `tests/ods_export.rs`).

    use super::*;

    /// A truncated buffer never passes silently: the walk stops short of
    /// the end and answers precisely.
    #[test]
    fn a_truncated_container_is_a_loud_failure() {
        let mut bytes = vec![0x50, 0x4b];
        let error = normalize_document(&mut bytes).expect_err("truncated");
        assert!(error.to_string().contains("walk stopped at 0 of 2 bytes"));
    }

    /// A payload without the root element names the member.
    #[test]
    fn a_rootless_member_names_the_file() {
        let mut payload = *b"<other/>";
        let error = sort_root_attributes(&mut payload, "meta.xml").expect_err("rootless");
        assert!(error.to_string().contains("meta.xml"), "{error}");
    }

    /// An unquoted root attribute is refused instead of reordered.
    #[test]
    fn an_unquoted_root_attribute_is_refused() {
        let mut payload = *b"<office:document-content xmlns:a=bad>";
        let error = sort_root_attributes(&mut payload, "content.xml").expect_err("unquoted");
        assert!(error.to_string().contains("unquoted"), "{error}");
    }

    /// An unterminated root attribute is refused.
    #[test]
    fn an_unterminated_root_attribute_is_refused() {
        let mut payload = *b"<office:document-content xmlns:a=\"unclosed>";
        let error = sort_root_attributes(&mut payload, "content.xml").expect_err("unterminated");
        assert!(error.to_string().contains("unterminated"), "{error}");
    }

    /// A manifest without entries names the defect.
    #[test]
    fn an_entryless_manifest_is_refused() {
        let mut payload = *b"<nothing/>";
        let error = sort_manifest_entries(&mut payload).expect_err("entryless");
        assert!(error.to_string().contains("no entries"), "{error}");
    }

    /// An unterminated manifest entry is refused.
    #[test]
    fn an_unterminated_manifest_entry_is_refused() {
        let mut payload = *b"<manifest:file-entry open";
        let error = sort_manifest_entries(&mut payload).expect_err("unterminated");
        assert!(error.to_string().contains("unterminated"), "{error}");
    }

    /// A root element without any attribute has nothing to reorder.
    #[test]
    fn a_root_without_attributes_is_refused() {
        let mut payload = *b"<office:document-content>";
        let error = sort_root_attributes(&mut payload, "styles.xml").expect_err("no attributes");
        assert!(error.to_string().contains("no attributes"), "{error}");
    }

    /// A root tag that never closes is refused instead of half-sorted.
    #[test]
    fn an_unterminated_root_is_refused() {
        let mut payload = *b"<office:document-content xmlns:a=\"v";
        let error = sort_root_attributes(&mut payload, "content.xml").expect_err("unterminated");
        assert!(error.to_string().contains("unterminated"), "{error}");
    }

    /// A bare attribute name inside the root (no `=`) is refused.
    #[test]
    fn a_root_attribute_without_a_value_is_refused() {
        let mut payload = *b"<office:document-content a=\"1\" b>";
        let error = sort_root_attributes(&mut payload, "content.xml").expect_err("no value");
        assert!(
            error.to_string().contains("attribute has no value"),
            "{error}"
        );
    }

    /// A local file header for `name` with `len` zero payload bytes.
    fn local_entry(name: &[u8], len: usize) -> Vec<u8> {
        let mut header = vec![0u8; 30];
        header[0..4].copy_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        header[18..22].copy_from_slice(&(len as u32).to_le_bytes());
        header[26..28].copy_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(name);
        header.resize(header.len() + len, 0);
        header
    }

    /// A central-directory entry for `name` (the 46-byte fixed part).
    fn central_entry(name: &[u8]) -> Vec<u8> {
        let mut header = vec![0u8; 46];
        header[0..4].copy_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        header[28..30].copy_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(name);
        header
    }

    /// A central entry the local pass never saw has no refreshed CRC to
    /// mirror: the walk names the member and stops loudly.
    #[test]
    fn a_central_entry_without_a_local_member_is_refused() {
        let mut bytes = local_entry(b"data.bin", 0);
        bytes.extend(central_entry(b"meta.xml"));
        let error = normalize_document(&mut bytes).expect_err("orphan central entry");
        let message = error.to_string();
        assert!(message.contains("meta.xml"), "{message}");
        assert!(message.contains("no local entry"), "{message}");
    }

    /// The zip64 end marker and locator (when a writer emits them) are
    /// walked by their recorded sizes and never rewritten.
    #[test]
    fn zip64_trailers_are_walked_by_their_recorded_sizes() {
        // End marker whose "size after the prefix" is the rest of it.
        let mut marker = vec![0x50, 0x4b, 0x06, 0x06];
        marker.extend_from_slice(&0u32.to_le_bytes());
        marker.extend_from_slice(&[0u8; 4]);
        normalize_document(&mut marker).expect("a bare zip64 end marker");

        // Marker (size 0) followed by the 20-byte locator record.
        let mut locator = vec![0x50, 0x4b, 0x06, 0x06];
        locator.extend_from_slice(&0u32.to_le_bytes());
        locator.extend_from_slice(&[0u8; 4]);
        locator.extend_from_slice(&[0x50, 0x4b, 0x06, 0x07]);
        locator.extend_from_slice(&[0u8; 16]);
        normalize_document(&mut locator).expect("a zip64 locator");
    }

    /// The coordinates keep the writer's `u32` bounds honest.
    #[test]
    fn coordinates_refuse_the_document_range() {
        assert!(coord(u32::MAX as usize + 1).is_err());
        assert_eq!(coord(7), Ok(7));
    }

    /// The CRC-32 over the IEEE test vector ("123456789" is 0xCBF43926)
    /// — the checksum the container headers carry.
    #[test]
    fn crc32_matches_the_ieee_test_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }
}
