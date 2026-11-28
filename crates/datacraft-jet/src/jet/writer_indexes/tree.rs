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
        // The statistic dword tracks the index's distinct-key count. An
        // edit inside ONE leaf moves the whole-index distinct count by
        // exactly this leaf's delta (other leaves are untouched), so the
        // count is maintained incrementally — never a tree walk per edit
        // (phase 106, step 106.5; item M139).
        let distinct_before = distinct_keys(&leaf.entries);
        edit(&mut leaf.entries)?;
        leaf.entries.sort();
        let distinct_after = distinct_keys(&leaf.entries);
        let delta = distinct_after as i64 - distinct_before as i64;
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
            // are this step's scope). A split moves entries but adds
            // none globally: the delta stays exact.
            Err(StorageError::Unsupported { .. }) if !leaf.entries.is_empty() => {
                if leaf_page == index.root_page {
                    self.split_leaf(tdef_page, index, leaf_page, leaf, page_size)?;
                } else {
                    self.split_leaf_under_interior(tdef_page, index, leaf_page, leaf, page_size)?;
                }
            }
            Err(error) => return Err(error),
        }

        let stats = self.header.page_offset(tdef_page)? as usize + 8 + index.stats_offset;
        let current =
            u32::from_le_bytes(self.file[stats..stats + 4].try_into().expect("4 bytes")) as i64;
        let updated = (current + delta).max(0) as u32;
        self.file[stats..stats + 4].copy_from_slice(&updated.to_le_bytes());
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
        // The engine's descent (verified against the dao-oracle trees):
        // every entry names its own leaf with that leaf's LAST key, and
        // the leaf holds the keys in (previous separator, own key]. The
        // child is the FIRST entry whose key is >= the sought key; a key
        // above every separator belongs in the last entry's leaf.
        let mut child = None;
        // The sought image leads with its flag byte; the separators carry
        // the bare key. Compare key against key — comparing the raw image
        // answers "first entry" for every key (the flag byte 0x7F sorts
        // below every biased key byte; the 2026-11-28 invariant failure
        // came from exactly this).
        let sought = if key.len() > 1 { &key[1..] } else { key };
        for entry in &interior.entries {
            let Some(separator) = entry.key.as_ref() else {
                continue;
            };
            if separator.as_slice() >= sought {
                child = Some(entry.child);
                break;
            }
        }
        let child = child
            .or_else(|| interior.entries.last().map(|entry| entry.child))
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("interior page {} carries no usable entries", root_page),
            })?;
        // The pre-edit last key decides the interior book: the entry
        // names the leaf's own last key, so only a moved boundary key
        // (or an emptied leaf) touches the interior. One entry patch —
        // never a tree walk (the per-insert cost stays at one leaf).
        let old_last = self.leaf_last_entry(child, page_size)?;
        self.edit_leaf_page(tdef_page, index, child, page_size, edit)?;
        let new_last = self.leaf_last_entry(child, page_size)?;
        if new_last.is_empty() {
            // The edit emptied the leaf: it leaves the interior and the
            // chain (the page stays allocated; compact reclaims it).
            return self.remove_leaf_from_tree(tdef_page, root_page, child, page_size);
        }
        if new_last != old_last {
            self.patch_interior_separator(root_page, child, new_last, old_last, page_size)?;
        }
        Ok(())
    }

    /// The last entry image of a leaf (the engine's separator source:
    /// the entry naming this leaf carries exactly this image's key and
    /// pointer).
    fn leaf_last_entry(&self, leaf_page: u32, page_size: usize) -> Result<Vec<u8>, StorageError> {
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        let leaf = index_pages::decode_leaf(leaf_page, page)?;
        Ok(leaf.entries.last().cloned().unwrap_or_default())
    }

    /// Patches the interior entry pointing at `child`: under the engine
    /// convention the entry carries the leaf's LAST key (its row is the
    /// bookmark), so a moved boundary key rewrites that one entry.
    fn patch_interior_separator(
        &mut self,
        root_page: u32,
        child: u32,
        new_last: Vec<u8>,
        _old_last: Vec<u8>,
        page_size: usize,
    ) -> Result<(), StorageError> {
        let base = self.header.page_offset(root_page)? as usize;
        let page = self.file[base..base + page_size].to_vec();
        let mut interior = index_pages::decode_interior(root_page, &page)?;
        for entry in &mut interior.entries {
            if entry.child != child {
                continue;
            }
            let pointer = index_pages::entry_pointer(&new_last)?;
            entry.flag = 0x7F;
            entry.key = Some(new_last[1..new_last.len() - 4].to_vec());
            entry.pointer = Some(pointer);
        }
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        self.file[base..base + page_size].copy_from_slice(&encoded);
        Ok(())
    }

    /// Removes an emptied leaf from the interior's book and the leaf
    /// chain. An interior left with no entries resets the root to the
    /// fresh single-empty-leaf shape (creation's shape).
    fn remove_leaf_from_tree(
        &mut self,
        tdef_page: u32,
        root_page: u32,
        child: u32,
        page_size: usize,
    ) -> Result<(), StorageError> {
        let base = self.header.page_offset(root_page)? as usize;
        let page = self.file[base..base + page_size].to_vec();
        let mut interior = index_pages::decode_interior(root_page, &page)?;
        interior.entries.retain(|entry| entry.child != child);
        let prev = self.leaf_prev_page(child, page_size)?;
        let next = self.leaf_next_page(child, page_size)?;
        if prev != 0 {
            let prev_base = self.header.page_offset(prev)? as usize;
            self.file[prev_base + 16..prev_base + 20].copy_from_slice(&next.to_le_bytes());
        }
        if next != 0 {
            let next_base = self.header.page_offset(next)? as usize;
            self.file[next_base + 12..next_base + 16].copy_from_slice(&prev.to_le_bytes());
        }
        if interior.entries.is_empty() {
            // Every leaf emptied: reset the root to the fresh shape.
            let fresh = index_pages::encode_leaf(
                &index_pages::LeafPage {
                    parent: tdef_page,
                    next_leaf: 0,
                    prev_leaf: 0,
                    entries: Vec::new(),
                },
                page_size,
            )?;
            self.file[base..base + page_size].copy_from_slice(&fresh);
            return Ok(());
        }
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        self.file[base..base + page_size].copy_from_slice(&encoded);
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
    /// The interior book and the statistics follow each swept leaf: a
    /// moved boundary key patches its separator, an emptied leaf leaves
    /// the book and the chain, and the distinct-key delta lands in the
    /// statistic (the same contract the descent path keeps).
    pub(crate) fn remove_entry_everywhere(
        &mut self,
        tdef_page: u32,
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
        let mut delta = 0i64;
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
            let before_last = leaf.entries.last().cloned();
            let before_distinct = distinct_keys(&leaf.entries);
            leaf.entries
                .retain(|entry| entry_pointer(entry).map(|p| p != *pointer).unwrap_or(true));
            if leaf.entries.len() == before {
                continue;
            }
            delta += distinct_keys(&leaf.entries) as i64 - before_distinct as i64;
            let emptied = leaf.entries.is_empty();
            let encoded = index_pages::encode_leaf(&leaf, page_size)?;
            self.file[base..base + page_size].copy_from_slice(&encoded);
            if index.root_page == leaf_page {
                continue;
            }
            if emptied {
                self.remove_leaf_from_tree(tdef_page, index.root_page, leaf_page, page_size)?;
            } else if leaf.entries.last() != before_last.as_ref() {
                let new_last = leaf.entries.last().cloned().expect("checked non-empty");
                self.patch_interior_separator(
                    index.root_page,
                    leaf_page,
                    new_last,
                    before_last.unwrap_or_default(),
                    page_size,
                )?;
            }
        }
        if delta != 0 {
            let stats = self.header.page_offset(tdef_page)? as usize + 8 + index.stats_offset;
            let current =
                u32::from_le_bytes(self.file[stats..stats + 4].try_into().expect("4 bytes")) as i64;
            let updated = (current + delta).max(0) as u32;
            self.file[stats..stats + 4].copy_from_slice(&updated.to_le_bytes());
        }
        Ok(())
    }

    /// The next leaf's page number from a leaf header (0 = tail).
    pub(super) fn leaf_next_page(
        &self,
        leaf_page: u32,
        page_size: usize,
    ) -> Result<u32, StorageError> {
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        Ok(u32::from_le_bytes([page[16], page[17], page[18], page[19]]))
    }

    /// The previous leaf's page number from a leaf header (0 = head).
    pub(super) fn leaf_prev_page(
        &self,
        leaf_page: u32,
        page_size: usize,
    ) -> Result<u32, StorageError> {
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        Ok(u32::from_le_bytes([page[12], page[13], page[14], page[15]]))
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
    pub(super) fn decode_interior_page(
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
