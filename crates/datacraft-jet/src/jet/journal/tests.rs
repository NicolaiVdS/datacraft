//! Rollback-journal contracts (phase 153, step 153.1; item M171).

use super::*;

const PAGE: usize = 4096;

/// A four-page synthetic database with the engine's non-zero tail.
fn database(pages: usize, seed: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; pages * PAGE];
    bytes[..4].copy_from_slice(&[0x00, 0x01, 0x00, 0x00]);
    bytes[4..20].copy_from_slice(b"Standard Jet DB\0");
    bytes[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
    for index in 0..256 {
        bytes[0xE00 + index * 2..0xE02 + index * 2].copy_from_slice(&0x0100u16.to_le_bytes());
    }
    for page in 1..pages {
        bytes[page * PAGE] = seed.wrapping_add(page as u8);
    }
    bytes
}

fn temp_database(name: &str, bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "datacraft-journal-{}-{name}.mdb",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("write the synthetic database");
    let _ = std::fs::remove_file(journal_path(&path));
    path
}

fn page_image(bytes: &[u8], page: u32) -> Vec<u8> {
    let start = page as usize * PAGE;
    bytes[start..start + PAGE].to_vec()
}

#[test]
fn a_journal_round_trips_its_header_and_preimages() {
    let original = database(4, 10);
    let path = temp_database("roundtrip", &original);
    let print = fingerprint(&original[..PAGE]);
    let pages = vec![(1, page_image(&original, 1)), (2, page_image(&original, 2))];
    write(&path, PAGE as u32, original.len() as u64, print, &pages).expect("write");
    let decoded = read(&journal_path(&path)).expect("read");
    assert_eq!(decoded.page_size, PAGE as u32);
    assert_eq!(decoded.original_len, original.len() as u64);
    assert_eq!(decoded.fingerprint, print);
    assert_eq!(decoded.pages, pages);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(journal_path(&path));
}

#[test]
fn recovery_restores_preimages_and_truncates_appended_pages() {
    let original = database(4, 20);
    let mut damaged = original.clone();
    damaged[PAGE] = 0xEE;
    damaged[2 * PAGE + 8] = 0xDD;
    damaged.extend(vec![0xAA; PAGE]);
    let path = temp_database("recover", &damaged);
    let print = fingerprint(&original[..PAGE]);
    let pages = vec![(1, page_image(&original, 1)), (2, page_image(&original, 2))];
    write(&path, PAGE as u32, original.len() as u64, print, &pages).expect("write");

    assert!(recover(&path).expect("recover"), "a journal was restored");
    let restored = std::fs::read(&path).expect("read restored");
    assert_eq!(restored, original, "every pre-image and the length return");
    assert!(
        !journal_path(&path).exists(),
        "the journal is removed as the commit point"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_database_without_a_journal_is_untouched() {
    let original = database(4, 30);
    let path = temp_database("clean", &original);
    assert!(!recover(&path).expect("no journal"));
    assert_eq!(std::fs::read(&path).expect("read"), original);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_foreign_fingerprint_is_refused_without_mutating_the_database() {
    let original = database(4, 40);
    let mut damaged = database(4, 41);
    damaged[0x100] ^= 0xFF;
    let path = temp_database("foreign", &damaged);
    let pages = vec![(1, page_image(&original, 1))];
    write(
        &path,
        PAGE as u32,
        original.len() as u64,
        fingerprint(&original[..PAGE]),
        &pages,
    )
    .expect("write");
    let error = recover(&path).expect_err("a foreign journal is refused");
    let text = error.to_string();
    assert!(text.contains("fingerprint"), "{text}");
    assert_eq!(
        std::fs::read(&path).expect("read"),
        damaged,
        "a refused journal never mutates the database"
    );
    assert!(journal_path(&path).exists(), "the foreign journal stays");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(journal_path(&path));
}

#[test]
fn a_torn_journal_is_refused() {
    let original = database(4, 50);
    let path = temp_database("torn", &original);
    let pages = vec![(1, page_image(&original, 1))];
    write(
        &path,
        PAGE as u32,
        original.len() as u64,
        fingerprint(&original[..PAGE]),
        &pages,
    )
    .expect("write");
    let journal = journal_path(&path);
    let mut bytes = std::fs::read(&journal).expect("read journal");
    bytes.truncate(bytes.len() - 100);
    std::fs::write(&journal, &bytes).expect("torn journal");
    let error = recover(&path).expect_err("a torn journal is refused");
    assert!(error.to_string().contains("header implies"), "{error}");
    assert_eq!(std::fs::read(&path).expect("read"), original);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&journal);
}

#[test]
fn a_flipped_preimage_byte_fails_the_checksum() {
    let original = database(4, 60);
    let path = temp_database("checksum", &original);
    let pages = vec![(1, page_image(&original, 1))];
    write(
        &path,
        PAGE as u32,
        original.len() as u64,
        fingerprint(&original[..PAGE]),
        &pages,
    )
    .expect("write");
    let journal = journal_path(&path);
    let mut bytes = std::fs::read(&journal).expect("read journal");
    bytes[HEADER_LEN + 4] ^= 0xFF;
    std::fs::write(&journal, &bytes).expect("faulted journal");
    let error = recover(&path).expect_err("a checksum fault is refused");
    assert!(error.to_string().contains("checksum"), "{error}");
    assert_eq!(std::fs::read(&path).expect("read"), original);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&journal);
}

#[test]
fn the_tail_counter_does_not_change_the_fingerprint() {
    let original = database(3, 70);
    let mut advanced = original.clone();
    let word = u16::from_le_bytes([advanced[TAIL_COUNTER_AT], advanced[TAIL_COUNTER_AT + 1]]);
    advanced[TAIL_COUNTER_AT..TAIL_COUNTER_AT + 2]
        .copy_from_slice(&word.wrapping_add(7).to_le_bytes());
    assert_eq!(
        fingerprint(&original[..PAGE]),
        fingerprint(&advanced[..PAGE]),
        "the commit counter word is outside the fingerprint"
    );
    advanced[0x100] ^= 0xFF;
    assert_ne!(
        fingerprint(&original[..PAGE]),
        fingerprint(&advanced[..PAGE]),
        "a real page-0 change moves the fingerprint"
    );
}

#[test]
fn a_second_journal_is_refused_until_the_first_is_recovered() {
    let original = database(4, 80);
    let path = temp_database("double", &original);
    let pages = vec![(1, page_image(&original, 1))];
    let print = fingerprint(&original[..PAGE]);
    write(&path, PAGE as u32, original.len() as u64, print, &pages).expect("first");
    let error = write(&path, PAGE as u32, original.len() as u64, print, &pages)
        .expect_err("a second journal is refused");
    assert!(error.to_string().contains("already present"), "{error}");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(journal_path(&path));
}
