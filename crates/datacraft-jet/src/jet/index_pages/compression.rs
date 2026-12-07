//! Prefix-compressed index entries (phase 144, step 144.1; item M164).
//!
//! The engine stores every entry after the first as a key suffix; the
//! prefix comes from the previous full key. The writer emits full keys, so
//! the same expansion passes uncompressed pages through unchanged. NULL
//! entries (`0x00`, no key bytes) sort first and may lead a page; an
//! identical consecutive key is stored as a zero-byte suffix (phase 149,
//! step 149.3; item H69).

use super::{KEY_FLAG, NULL_FLAG};

/// Rebuilds the full entry images of a prefix-compressed index page (the
/// engine's short form): the first entry is full (`[0x7F][key][pointer…]`)
/// and every later entry stores only the key suffix that differs; the
/// prefix comes from the previous full key. Uncompressed pages (every
/// entry starts with the key flag) pass through unchanged.
///
/// `pointer_len` is the trailing non-key part (4 on a leaf, 8 on an
/// interior: data pointer plus child page). `None` means the page does not
/// fit either shape; callers fall back to the full tree walk, never to a
/// guess.
pub(crate) fn expanded_prefix_entries(
    entries: &[Vec<u8>],
    pointer_len: usize,
) -> Option<Vec<Vec<u8>>> {
    let first = entries.first()?;
    let null_head = first.first() == Some(&NULL_FLAG);
    if null_head {
        // A NULL key carries its flag alone; a longer `0x00` entry is the
        // engine's undecoded short form, never a NULL key.
        if first.len() != 1 + pointer_len {
            return None;
        }
    } else if first.first() != Some(&KEY_FLAG) || first.len() < 1 + pointer_len {
        return None;
    }
    // The writer's full-key form: every entry carries its own flag (NULLs
    // add no key bytes). Pages that also carry NULLs still pass through.
    let plain = entries.iter().all(|entry| match entry.first() {
        Some(&KEY_FLAG) => entry.len() >= 1 + pointer_len,
        Some(&NULL_FLAG) => entry.len() == 1 + pointer_len,
        _ => false,
    });
    if plain {
        return Some(entries.to_vec());
    }
    let mut previous = if null_head {
        Vec::new()
    } else {
        first[1..first.len() - pointer_len].to_vec()
    };
    let mut expanded = Vec::with_capacity(entries.len());
    expanded.push(first.clone());
    for entry in &entries[1..] {
        if entry.len() < pointer_len {
            return None;
        }
        // A zero-byte suffix repeats the previous key (an identical
        // consecutive key, H69); anything longer must be a suffix of it.
        let suffix_len = entry.len() - pointer_len;
        if suffix_len > previous.len() {
            return None;
        }
        let suffix = &entry[..suffix_len];
        let mut key = previous[..previous.len() - suffix_len].to_vec();
        key.extend_from_slice(suffix);
        let mut full = Vec::with_capacity(1 + key.len() + pointer_len);
        full.push(if key.is_empty() { NULL_FLAG } else { KEY_FLAG });
        full.extend_from_slice(&key);
        full.extend_from_slice(&entry[entry.len() - pointer_len..]);
        previous = key;
        expanded.push(full);
    }
    Some(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pointer(page: u8) -> [u8; 4] {
        [0, 0, 0x1c, page]
    }

    /// Full-key pages (the writer's form) pass through unchanged.
    #[test]
    fn full_key_entries_pass_through() {
        let mut first = vec![0x7F, 0x80, 0x00, 0x00, 0x01];
        first.extend_from_slice(&pointer(0));
        let mut second = vec![0x7F, 0x80, 0x00, 0x00, 0x02];
        second.extend_from_slice(&pointer(1));
        let entries = vec![first.clone(), second.clone()];
        assert_eq!(expanded_prefix_entries(&entries, 4), Some(entries));
    }

    /// The engine's suffix form rebuilds every key from the previous one.
    #[test]
    fn suffix_entries_expand_against_the_previous_key() {
        let mut first = vec![0x7F, 0x80, 0x00, 0x00, 0x01];
        first.extend_from_slice(&pointer(0));
        let mut third = vec![0x02, 0x5a];
        third.extend_from_slice(&pointer(3));
        // entry 2: suffix "02" of the first key -> 80 00 00 02
        let mut second = vec![0x02];
        second.extend_from_slice(&pointer(1));
        let expanded = expanded_prefix_entries(&[first.clone(), second, third], 4)
            .expect("the suffix form expands");
        assert_eq!(&expanded[1][..5], &[0x7F, 0x80, 0x00, 0x00, 0x02]);
        assert_eq!(&expanded[2][..5], &[0x7F, 0x80, 0x00, 0x02, 0x5a]);
    }

    /// Uncompressed pages may carry NULL entries (`0x00` flag, no key)
    /// anywhere — including first, where they sort. They pass through.
    #[test]
    fn null_entries_pass_through_an_uncompressed_page() {
        let mut head = vec![0x00];
        head.extend_from_slice(&pointer(0));
        let mut keyed = vec![0x7F, 0x80, 0x00, 0x00, 0x01];
        keyed.extend_from_slice(&pointer(1));
        let mut tail = vec![0x00];
        tail.extend_from_slice(&pointer(2));
        let entries = vec![head, keyed, tail];
        assert_eq!(
            expanded_prefix_entries(&entries, 4),
            Some(entries.clone()),
            "the caller gets the writer's full-key form back unchanged"
        );
    }

    /// A compressed page whose head is NULL: every later identical key is a
    /// zero-byte suffix, so the page is just pointers after the first entry.
    #[test]
    fn a_compressed_null_head_expands_zero_byte_suffixes() {
        let mut first = vec![0x00];
        first.extend_from_slice(&pointer(0));
        let page = vec![first, pointer(1).to_vec(), pointer(2).to_vec()];
        let expanded = expanded_prefix_entries(&page, 4).expect("the NULL head expands");
        assert_eq!(expanded.len(), 3);
        for (position, entry) in expanded.iter().enumerate() {
            assert_eq!(entry[0], 0x00, "a NULL key keeps the NULL flag");
            assert_eq!(entry.len(), 5);
            assert_eq!(&entry[1..], &pointer(position as u8));
        }
    }

    /// An identical consecutive key is stored without suffix bytes; the
    /// expanded key is the previous one, the pointer still differs.
    #[test]
    fn an_identical_consecutive_key_expands_from_a_zero_byte_suffix() {
        let mut first = vec![0x7F, 0x80, 0x00, 0x00, 0x01];
        first.extend_from_slice(&pointer(0));
        let duplicate = pointer(1).to_vec();
        let expanded = expanded_prefix_entries(&[first.clone(), duplicate], 4)
            .expect("a zero-byte suffix is a duplicate key");
        assert_eq!(&expanded[1][..5], &first[..5]);
        assert_eq!(&expanded[1][5..], &pointer(1));
    }

    /// A suffix longer than the previous key is not a shape to guess about.
    #[test]
    fn an_impossible_suffix_answers_none() {
        let mut first = vec![0x7F, 0x80];
        first.extend_from_slice(&pointer(0));
        let mut too_long = vec![0x01, 0x02, 0x03, 0x04, 0x05];
        too_long.extend_from_slice(&pointer(1));
        assert_eq!(
            expanded_prefix_entries(&[first, too_long], 4),
            None,
            "the caller falls back to the full tree walk"
        );
    }
}
