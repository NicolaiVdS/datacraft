//! Prefix-compressed index entries (phase 144, step 144.1; item M164).
//!
//! The engine stores every entry after the first as a key suffix; the
//! prefix comes from the previous full key. The writer emits full keys, so
//! the same expansion passes uncompressed pages through unchanged.

use super::KEY_FLAG;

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
    if first.first() != Some(&KEY_FLAG) || first.len() < 1 + pointer_len {
        return None;
    }
    if entries.iter().all(|entry| entry.first() == Some(&KEY_FLAG)) {
        return Some(entries.to_vec());
    }
    let mut previous = first[1..first.len() - pointer_len].to_vec();
    let mut expanded = Vec::with_capacity(entries.len());
    expanded.push(first.clone());
    for entry in &entries[1..] {
        if entry.len() <= pointer_len {
            return None;
        }
        let suffix = &entry[..entry.len() - pointer_len];
        if suffix.len() > previous.len() {
            return None;
        }
        let mut key = previous[..previous.len() - suffix.len()].to_vec();
        key.extend_from_slice(suffix);
        let mut full = Vec::with_capacity(1 + key.len() + pointer_len);
        full.push(KEY_FLAG);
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
