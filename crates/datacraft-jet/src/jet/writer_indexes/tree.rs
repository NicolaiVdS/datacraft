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
        // The engine's descent (verified against the dao-oracle trees):
        // every entry names its own leaf with that leaf's LAST key, and
        // the leaf holds the keys in (previous separator, own key]. The
        // child is the FIRST entry whose key is >= the sought key; a key
        // above every separator belongs in the last entry's leaf.
        let mut child = None;
        for entry in &interior.entries {
            let Some(separator) = entry.key.as_ref() else {
                continue;
            };
            if separator.as_slice() >= key {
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
        self.edit_leaf_page(tdef_page, index, child, page_size, edit)?;
        // The interior's entries are rebuilt from the leaves after every
        // edit — the authoritative book (entry = leaf's own last key,
        // ascending) holds regardless of which operation moved keys or
        // split pages. The two-level tree's leaf count stays small (one
        // entry per ~600 rows), so the rebuild is linear and cheap.
        self.rebuild_interior_from_leaves(tdef_page, index, page_size)
    }

    /// Rewrites the interior page from the leaves themselves: one entry
    /// per leaf, key = the leaf's own last entry's key (flag + key bytes,
    /// the pointer naming its row), entries ascending. The single-source
    /// book — every maintenance path funnels through here.
    fn rebuild_interior_from_leaves(
        &mut self,
        tdef_page: u32,
        index: &PhysicalIndex,
        page_size: usize,
    ) -> Result<(), StorageError> {
        // Collect the current children from the interior (the leaf set is
        // authoritative — a split already allocated its sibling page).
        let root_page = index.root_page;
        let interior = self.decode_interior_page(root_page, page_size)?;
        let mut children: Vec<u32> = interior.entries.iter().map(|e| e.child).collect();
        children.sort_unstable();
        children.dedup();
        if children.is_empty() {
            return Err(StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("interior page {} carries no children", root_page),
            });
        }
        let mut entries = Vec::with_capacity(children.len());
        for child in children {
            let base = self.header.page_offset(child)? as usize;
            let page =
                self.file
                    .get(base..base + page_size)
                    .ok_or_else(|| StorageError::Corrupt {
                        context: "index maintenance".into(),
                        detail: format!("leaf page {} is beyond the file", child),
                    })?;
            let leaf = index_pages::decode_leaf(child, page)?;
            let last = leaf
                .entries
                .last()
                .cloned()
                .ok_or_else(|| StorageError::Corrupt {
                    context: "index maintenance".into(),
                    detail: format!("leaf page {} carries no entries", child),
                })?;
            entries.push(index_pages::InteriorEntry {
                flag: 0x7F,
                key: Some(last[1..last.len() - 4].to_vec()),
                pointer: Some(index_pages::entry_pointer(&last)?),
                child,
            });
        }
        entries.sort_by(|a, b| a.key.cmp(&b.key));
        let rebuilt = index_pages::InteriorPage {
            parent: tdef_page,
            entries,
        };
        let encoded = index_pages::encode_interior(&rebuilt, page_size)?;
        let base = self.header.page_offset(root_page)? as usize;
        self.file[base..base + page_size].copy_from_slice(&encoded);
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
            // The chain head: the old root leaf's links die with the split
            // (a two-leaf chain restarts here).
            next_leaf: 0,
            prev_leaf: 0,
            entries: leaf.entries[..split_at].to_vec(),
        };
        let mut right = index_pages::LeafPage {
            parent: tdef_page,
            next_leaf: 0,
            prev_leaf: 0,
            entries: leaf.entries[split_at..].to_vec(),
        };
        left.entries.sort();
        // The engine's separator (106.1 observation): the LEFT leaf's
        // last key with its own (page, row) pointer — the interior
        // entry's bookmark names the row the separator key came from.
        let separator = left
            .entries
            .last()
            .cloned()
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: "the split produced an empty left leaf".to_owned(),
            })?;
        // Both leaves move to fresh pages — the root page itself becomes
        // the interior, so reusing it for the left leaf would lose the
        // tree (the root write overwrites the leaf bytes).
        let left_page = self.allocate_page(tdef_page)?;
        let right_page = self.allocate_page(tdef_page)?;
        // The new chain: left -> right (the old root leaf's links die
        // with the split).
        left.next_leaf = right_page;
        right.prev_leaf = left_page;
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
        // The entry image is [flag][key][page:3][row:1] — the key sits
        // between the flag and the trailing pointer.
        let key = separator[1..separator.len() - 4].to_vec();
        let interior = index_pages::InteriorPage {
            parent: tdef_page,
            // The engine's interior shape (verified): entry[i] names leaf
            // i with leaf i's OWN last key; the descent picks the first
            // entry whose key >= the sought key. Every leaf has exactly
            // one entry.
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
        _index: &PhysicalIndex,
        leaf_page: u32,
        leaf: index_pages::LeafPage,
        page_size: usize,
    ) -> Result<(), StorageError> {
        let split_at = leaf.entries.len() / 2;
        let left = index_pages::LeafPage {
            parent: tdef_page,
            next_leaf: 0,
            prev_leaf: 0,
            entries: leaf.entries[..split_at].to_vec(),
        };
        let right = index_pages::LeafPage {
            parent: tdef_page,
            next_leaf: 0,
            prev_leaf: 0,
            entries: leaf.entries[split_at..].to_vec(),
        };
        let right_page = self.allocate_page(tdef_page)?;
        // The sibling splices into the leaf chain between leaf_page and
        // its old successor (the links ride the leaf headers, phase 106,
        // step 106.5; item M139).
        let old_next = self.leaf_next_page(leaf_page, page_size)?;
        let mut left = left;
        let mut right = right;
        left.next_leaf = right_page;
        left.prev_leaf = self.leaf_prev_page(leaf_page, page_size)?;
        right.next_leaf = old_next;
        right.prev_leaf = leaf_page;
        // The old successor's prev pointer moves to the sibling.
        if old_next != 0 {
            let next_base = self.header.page_offset(old_next)? as usize;
            self.file[next_base + 20..next_base + 24].copy_from_slice(&right_page.to_le_bytes());
        }
        let left_encoded = index_pages::encode_leaf(&left, page_size)?;
        let right_encoded = index_pages::encode_leaf(&right, page_size)?;
        let left_base = self.header.page_offset(leaf_page)? as usize;
        self.file[left_base..left_base + page_size].copy_from_slice(&left_encoded);
        let right_base = self.header.page_offset(right_page)? as usize;
        self.file[right_base..right_base + page_size].copy_from_slice(&right_encoded);

        // The sibling is allocated and written; the interior's book is
        // rebuilt from the leaves by the caller (rebuild_interior_...).
        Ok(())
    }

    /// The next leaf's page number from a leaf header (0 = tail).
    fn leaf_next_page(&self, leaf_page: u32, page_size: usize) -> Result<u32, StorageError> {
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
    fn leaf_prev_page(&self, leaf_page: u32, page_size: usize) -> Result<u32, StorageError> {
        let base = self.header.page_offset(leaf_page)? as usize;
        let page = self
            .file
            .get(base..base + page_size)
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: format!("leaf page {} is beyond the file", leaf_page),
            })?;
        Ok(u32::from_le_bytes([page[20], page[21], page[22], page[23]]))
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
