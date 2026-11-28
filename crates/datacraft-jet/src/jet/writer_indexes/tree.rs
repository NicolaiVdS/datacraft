//! Index B-tree maintenance (phase 106, step 106.4; item M139):
//! descend to the leaf holding the key, split overflowing leaves (root
//! and second level), patch separators, and the stale-pointer sweep.
//! Free functions over [`Jet4Writer`]; the mutation entry points stay
//! on the main module's impl.

use super::distinct_keys;
use crate::error::StorageError;
use crate::jet::index_pages::{self, PhysicalIndex, RowPointer, entry_pointer};
use crate::jet::writer::Jet4Writer;

impl Jet4Writer {
    pub(crate) fn edit_index_leaf(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        key: Option<&[u8]>,
        edit: impl FnOnce(&mut Vec<Vec<u8>>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let page_size = self.header.page_size;
        let root_page = index.root_page;
        let base = self.header.page_offset(root_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", root_page),
            })?;
        match page[0] {
            index_pages::PAGE_TYPE_LEAF => {
                self.edit_leaf_page(tdef_page, index, root_page, page_size, edit)
            }
            other if other == index_pages::index_pages_interior_type() => {
                let Some(key) = key else {
                    return Err(StorageError::Unsupported {
                        reason: format!(
                            "index root page {} is interior — this maintenance pass needs the \
                             entry key to find the leaf (roadmap M15)",
                            root_page
                        ),
                    });
                };
                self.edit_leaf_under_interior(tdef_page, index, key, page_size, edit)
            }
            other => Err(StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("index root page {} carries type 0x{other:02x}", root_page),
            }),
        }
    }

    /// The single-leaf path (the pre-106.4 shape): edit, sort, encode,
    /// update the statistics.
    fn edit_leaf_page(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        leaf_page: u32,
        page_size: usize,
        edit: impl FnOnce(&mut Vec<Vec<u8>>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let mut leaf = self.decode_leaf_page(leaf_page, tdef_page, page_size)?;
        edit(&mut leaf.entries)?;
        leaf.entries.sort();
        match index_pages::encode_leaf(&leaf, page_size) {
            Ok(encoded) => {
                let base = self.header.page_offset(leaf_page)? as usize;
                self.file[base..base + page_size].copy_from_slice(&encoded);
            }
            // The leaf overflowed: split into two leaves (phase 106,
            // step 106.4; item M139). A full root leaf grows the tree to
            // two levels; a leaf under the interior splits and its
            // sibling enters the interior's entry list (which refuses
            // precisely if the interior itself overflows — two levels
            // are this step's scope).
            Err(StorageError::Unsupported { .. }) if !leaf.entries.is_empty() => {
                if leaf_page == index.root_page {
                    self.split_leaf(tdef_page, index, leaf_page, leaf, page_size)?;
                } else {
                    self.split_leaf_under_interior(tdef_page, index, leaf_page, leaf, page_size)?;
                }
            }
            Err(error) => return Err(error),
        }

        let distinct = self.leaf_distinct(tdef_page, index, leaf_page)?;
        let stats = self.header.page_offset(tdef_page)? as usize + 8 + index.stats_offset;
        self.file[stats..stats + 4].copy_from_slice(&(distinct as u32).to_le_bytes());
        Ok(())
    }

    /// Descends the two-level tree to the leaf holding `key` (the last
    /// interior entry whose separator is <= the key), edits that leaf,
    /// splits on overflow and patches the separator that pointed at the
    /// split leaf.
    fn edit_leaf_under_interior(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        key: &[u8],
        page_size: usize,
        edit: impl FnOnce(&mut Vec<Vec<u8>>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let root_page = index.root_page;
        let interior = self.decode_interior_page(root_page, page_size)?;
        // Everything below the first separator belongs to the first
        // child; each later separator claims the keys at or above it.
        let mut child = interior
            .entries
            .first()
            .map(|entry| entry.child)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("interior page {} carries no entries", root_page),
            })?;
        for entry in &interior.entries {
            let Some(separator) = entry.key.as_ref() else {
                continue;
            };
            if separator.as_slice() <= key {
                child = entry.child;
            }
        }
        let old_first = self.leaf_first_entry(child, page_size)?;
        self.edit_leaf_page(tdef_page, index, child, page_size, edit)?;
        // The split changed the leaf's first entry: patch the separator
        // that points at it (a fresh sibling took the old first entry).
        let new_first = self.leaf_first_entry(child, page_size)?;
        if new_first != old_first {
            self.patch_interior_separator(root_page, child, new_first, old_first, page_size)?;
        }
        Ok(())
    }

    /// Splits a full leaf: half the entries move to a new sibling, an
    /// interior root replaces the leaf as the tree's root (two levels,
    /// the engine's shape at this scale).
    fn split_leaf(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        _leaf_page: u32,
        leaf: index_pages::LeafPage,
        page_size: usize,
    ) -> Result<(), StorageError> {
        let split_at = leaf.entries.len() / 2;
        let mut left = index_pages::LeafPage {
            parent: tdef_page,
            entries: leaf.entries[..split_at].to_vec(),
        };
        let right = index_pages::LeafPage {
            parent: tdef_page,
            entries: leaf.entries[split_at..].to_vec(),
        };
        left.entries.sort();
        let separator = right
            .entries
            .first()
            .cloned()
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: "the split produced an empty right leaf".to_owned(),
            })?;
        // Both leaves move to fresh pages — the root page itself becomes
        // the interior, so reusing it for the left leaf would lose the
        // tree (the root write overwrites the leaf bytes).
        let left_page = self.allocate_page(tdef_page)?;
        let right_page = self.allocate_page(tdef_page)?;
        let left_encoded = index_pages::encode_leaf(&left, page_size)?;
        let right_encoded = index_pages::encode_leaf(&right, page_size)?;
        let left_base = self.header.page_offset(left_page)? as usize;
        self.file[left_base..left_base + page_size].copy_from_slice(&left_encoded);
        let right_base = self.header.page_offset(right_page)? as usize;
        self.file[right_base..right_base + page_size].copy_from_slice(&right_encoded);

        // The root becomes an interior page opening both leaves. The
        // separator carries the right leaf's first entry's key image
        // (the engine's observed interior entry form, 106.1) with the
        // row pointer of the row the separator's key came from.
        let pointer = index_pages::entry_pointer(&separator)?;
        let key = separator[..separator.len() - 4].to_vec();
        let interior = index_pages::InteriorPage {
            parent: tdef_page,
            entries: vec![
                index_pages::InteriorEntry {
                    flag: 0x7F,
                    key: Some(key.clone()),
                    pointer: Some(pointer),
                    child: left_page,
                },
                index_pages::InteriorEntry {
                    flag: 0x7F,
                    key: Some(key),
                    pointer: Some(pointer),
                    child: right_page,
                },
            ],
        };
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        let root_base = self.header.page_offset(index.root_page)? as usize;
        self.file[root_base..root_base + page_size].copy_from_slice(&encoded);
        Ok(())
    }

    /// Removes the entry carrying `pointer` from the leaf the `key`
    /// descends to; answers whether an entry was removed.
    pub(crate) fn edit_index_leaf_found(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        key: &[u8],
        pointer: &RowPointer,
    ) -> Result<bool, StorageError> {
        let mut removed = false;
        self.edit_index_leaf(tdef_page, index, Some(key), |entries| {
            let mut kept = Vec::with_capacity(entries.len());
            for entry in entries.drain(..) {
                if entry_pointer(&entry)? == *pointer {
                    removed = true;
                    continue;
                }
                kept.push(entry);
            }
            *entries = kept;
            Ok(())
        })?;
        Ok(removed)
    }

    /// Sweeps every leaf of the tree directly and removes the entry
    /// carrying `pointer` (the stale-row-image fallback; the tree is two
    /// levels — the sweep touches the leaf bytes without a descent).
    pub(crate) fn remove_entry_everywhere(
        &mut self,
        _tdef_page: u32,
        index: &PhysicalIndex,
        pointer: &RowPointer,
    ) -> Result<(), StorageError> {
        let page_size = self.header.page_size;
        let mut page_of = |page_no: u32| {
            let base = self.header.page_offset(page_no)? as usize;
            self.file
                .get(base..base + page_size)
                .map(|page| page.to_vec())
                .ok_or_else(|| StorageError::Corrupt {
                    context: "index maintenance".into(),
                    detail: format!("page {} is beyond the file", page_no),
                })
        };
        let leaves = index_pages::walk_leaves(index.root_page, &mut page_of)?;
        for leaf_page in leaves {
            let base = self.header.page_offset(leaf_page)? as usize;
            let page = self
                .file
                .get(base..base + page_size)
                .ok_or_else(|| StorageError::Corrupt {
                    context: "index maintenance".into(),
                    detail: format!("leaf page {} is beyond the file", leaf_page),
                })?
                .to_vec();
            let mut leaf = index_pages::decode_leaf(leaf_page, &page)?;
            let before = leaf.entries.len();
            leaf.entries
                .retain(|entry| entry_pointer(entry).map(|p| p != *pointer).unwrap_or(true));
            if leaf.entries.len() == before {
                continue;
            }
            let encoded = index_pages::encode_leaf(&leaf, page_size)?;
            self.file[base..base + page_size].copy_from_slice(&encoded);
        }
        Ok(())
    }

    /// Splits a leaf that hangs under the interior: both halves move to
    /// fresh pages and the interior's entry for the old leaf becomes two
    /// entries (the left half keeps the child slot under the old
    /// separator's predecessor; the right half carries the new sibling
    /// under the left half's first entry as its separator). An interior
    /// that cannot hold the extra entry refuses precisely — a three-level
    /// tree is out of this step's scope.
    fn split_leaf_under_interior(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        leaf_page: u32,
        leaf: index_pages::LeafPage,
        page_size: usize,
    ) -> Result<(), StorageError> {
        let split_at = leaf.entries.len() / 2;
        let left = index_pages::LeafPage {
            parent: tdef_page,
            entries: leaf.entries[..split_at].to_vec(),
        };
        let right = index_pages::LeafPage {
            parent: tdef_page,
            entries: leaf.entries[split_at..].to_vec(),
        };
        let right_page = self.allocate_page(tdef_page)?;
        let left_encoded = index_pages::encode_leaf(&left, page_size)?;
        let right_encoded = index_pages::encode_leaf(&right, page_size)?;
        let left_base = self.header.page_offset(leaf_page)? as usize;
        self.file[left_base..left_base + page_size].copy_from_slice(&left_encoded);
        let right_base = self.header.page_offset(right_page)? as usize;
        self.file[right_base..right_base + page_size].copy_from_slice(&right_encoded);

        let root_page = index.root_page;
        let mut interior = self.decode_interior_page(root_page, page_size)?;
        let mut grown: Vec<index_pages::InteriorEntry> =
            Vec::with_capacity(interior.entries.len() + 1);
        for entry in interior.entries.drain(..) {
            if entry.child != leaf_page {
                grown.push(entry);
                continue;
            }
            // The left half keeps the child slot — its separator moves to
            // the left half's new first key (the old first key may have
            // landed in the right half). The sibling hangs under the
            // right half's first key.
            let left_separator =
                left.entries
                    .first()
                    .cloned()
                    .ok_or_else(|| StorageError::Corrupt {
                        context: "index maintenance".into(),
                        detail: "the split produced an empty left leaf".to_owned(),
                    })?;
            let left_pointer = index_pages::entry_pointer(&left_separator)?;
            let separator =
                right
                    .entries
                    .first()
                    .cloned()
                    .ok_or_else(|| StorageError::Corrupt {
                        context: "index maintenance".into(),
                        detail: "the split produced an empty right leaf".to_owned(),
                    })?;
            let pointer = index_pages::entry_pointer(&separator)?;
            grown.push(index_pages::InteriorEntry {
                flag: 0x7F,
                key: Some(left_separator[..left_separator.len() - 4].to_vec()),
                pointer: Some(left_pointer),
                child: leaf_page,
            });
            grown.push(index_pages::InteriorEntry {
                flag: 0x7F,
                key: Some(separator[..separator.len() - 4].to_vec()),
                pointer: Some(pointer),
                child: right_page,
            });
        }
        interior.entries = grown;
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        let root_base = self.header.page_offset(root_page)? as usize;
        self.file[root_base..root_base + page_size].copy_from_slice(&encoded);
        Ok(())
    }

    /// Patches the interior entry whose `old_first` separator pointed at
    /// `child`: the split moved the old first entry into the sibling, so
    /// the separator now carries the leaf's new first entry image.
    fn patch_interior_separator(
        &mut self,
        root_page: u32,
        child: u32,
        new_first: Vec<u8>,
        old_first: Vec<u8>,
        page_size: usize,
    ) -> Result<(), StorageError> {
        let base = self.header.page_offset(root_page)? as usize;
        let page = self.file[base..base + page_size].to_vec();
        let mut interior = index_pages::decode_interior(root_page, &page)?;
        for entry in &mut interior.entries {
            if entry.child != child {
                continue;
            }
            let pointer = index_pages::entry_pointer(&new_first)?;
            entry.key = Some(new_first[..new_first.len() - 4].to_vec());
            entry.pointer = Some(pointer);
            let _ = old_first;
        }
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        self.file[base..base + page_size].copy_from_slice(&encoded);
        Ok(())
    }

    /// The first entry image of a leaf (the split's separator source).
    /// The page's stored parent is the table definition; the check skips
    /// it here because the caller verified the leaf through the walk.
    fn leaf_first_entry(&self, leaf_page: u32, page_size: usize) -> Result<Vec<u8>, StorageError> {
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        let leaf = index_pages::decode_leaf(leaf_page, page)?;
        Ok(leaf.entries.first().cloned().unwrap_or_default())
    }

    /// The distinct-key count of one leaf, decoded fresh from the file.
    fn leaf_distinct(
        &self,
        _tdef_page: u32,
        index: &PhysicalIndex,
        leaf_page: u32,
    ) -> Result<usize, StorageError> {
        let page_size = self.header.page_size;
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        if page[0] == index_pages::PAGE_TYPE_LEAF {
            let leaf = index_pages::decode_leaf(leaf_page, page)?;
            Ok(distinct_keys(&leaf.entries))
        } else {
            // A multi-leaf tree counts across every leaf (the statistic
            // tracks the whole index's distinct keys).
            let root_page = index.root_page;
            let interior = self.decode_interior_page(root_page, page_size)?;
            let mut total = 0;
            for entry in &interior.entries {
                let base = self.header.page_offset(entry.child)? as usize;
                let page =
                    self.file
                        .get(base..base + page_size)
                        .ok_or_else(|| StorageError::Corrupt {
                            context: "index maintenance".into(),
                            detail: format!("leaf page {} is beyond the file", entry.child),
                        })?;
                let child = index_pages::decode_leaf(entry.child, page)?;
                total += distinct_keys(&child.entries);
            }
            Ok(total)
        }
    }

    /// Decodes a leaf page with its parent check.
    fn decode_leaf_page(
        &self,
        leaf_page: u32,
        tdef_page: u32,
        page_size: usize,
    ) -> Result<index_pages::LeafPage, StorageError> {
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        if page[0] != index_pages::PAGE_TYPE_LEAF {
            return Err(StorageError::Unsupported {
                reason: format!(
                    "index page {} is not a leaf — multi-page maintenance \
                     cannot descend through it",
                    leaf_page
                ),
            });
        }
        let leaf = index_pages::decode_leaf(leaf_page, page)?;
        if leaf.parent != tdef_page {
            return Err(StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!(
                    "leaf page {} belongs to table definition {} instead of {tdef_page}",
                    leaf_page, leaf.parent
                ),
            });
        }
        Ok(leaf)
    }

    /// Decodes an interior page from the file.
    fn decode_interior_page(
        &self,
        page_no: u32,
        page_size: usize,
    ) -> Result<index_pages::InteriorPage, StorageError> {
        let base = self.header.page_offset(page_no)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("interior page {} is beyond the file", page_no),
            })?;
        index_pages::decode_interior(page_no, page)
    }
}
