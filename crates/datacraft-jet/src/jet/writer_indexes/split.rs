//! Leaf split paths (phase 106, step 106.4; item M139): the root
//! split and the split under an interior page. The edit/descent/book
//! machinery lives in the sibling `tree` module; the splits ride the
//! same `Jet4Writer` impl.

use crate::error::StorageError;
use crate::jet::index_pages::{self, PhysicalIndex};
use crate::jet::writer::Jet4Writer;

impl Jet4Writer {
    /// Splits a full leaf: half the entries move to a new sibling, an
    /// interior root replaces the leaf as the tree's root (two levels,
    /// the engine's shape at this scale).
    pub(super) fn split_leaf(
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
        // The engine's interior book (verified on the dao-oracle trees):
        // entry[i] names leaf i with leaf i's OWN last key — the row is
        // the bookmark, and the descent picks the first entry whose key
        // is >= the sought key.
        let left_separator = left
            .entries
            .last()
            .cloned()
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: "the split produced an empty left leaf".to_owned(),
            })?;
        let right_separator =
            right
                .entries
                .last()
                .cloned()
                .ok_or_else(|| StorageError::Corrupt {
                    context: "index maintenance".into(),
                    detail: "the split produced an empty right leaf".to_owned(),
                })?;
        // Both leaves move to fresh pages — the root page itself becomes
        // the interior, so reusing it for the left leaf would lose the
        // tree (the root write overwrites the leaf bytes). Index pages
        // join the index's own usage row (2026-11-28 differential).
        let left_page = self.allocate_index_page(tdef_page, index.root_page)?;
        let right_page = self.allocate_index_page(tdef_page, index.root_page)?;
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

        // The root becomes an interior page: one entry per leaf, each
        // naming its leaf with its own last key.
        let left_key = left_separator[1..left_separator.len() - 4].to_vec();
        let left_pointer = index_pages::entry_pointer(&left_separator)?;
        let right_key = right_separator[1..right_separator.len() - 4].to_vec();
        let right_pointer = index_pages::entry_pointer(&right_separator)?;
        let interior = index_pages::InteriorPage {
            parent: tdef_page,
            entries: vec![
                index_pages::InteriorEntry {
                    flag: 0x7F,
                    key: Some(left_key),
                    pointer: Some(left_pointer),
                    child: left_page,
                },
                index_pages::InteriorEntry {
                    flag: 0x7F,
                    key: Some(right_key),
                    pointer: Some(right_pointer),
                    child: right_page,
                },
            ],
        };
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        let root_base = self.header.page_offset(index.root_page)? as usize;
        self.file[root_base..root_base + page_size].copy_from_slice(&encoded);
        Ok(())
    }
    /// Splits a leaf that hangs under the interior: both halves move to
    /// fresh pages and the interior's entry for the old leaf becomes two
    /// entries (the left half keeps the child slot under the old
    /// separator's predecessor; the right half carries the new sibling
    /// under the left half's first entry as its separator). An interior
    /// that cannot hold the extra entry refuses precisely — a three-level
    /// tree is out of this step's scope.
    pub(super) fn split_leaf_under_interior(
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
        // The sibling joins the index's own usage row (2026-11-28
        // differential: index pages are owned separately from the table's
        // data map).
        let right_page = self.allocate_index_page(tdef_page, index.root_page)?;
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
            self.file[next_base + 12..next_base + 16].copy_from_slice(&right_page.to_le_bytes());
        }
        let left_encoded = index_pages::encode_leaf(&left, page_size)?;
        let right_encoded = index_pages::encode_leaf(&right, page_size)?;
        let left_base = self.header.page_offset(leaf_page)? as usize;
        self.file[left_base..left_base + page_size].copy_from_slice(&left_encoded);
        let right_base = self.header.page_offset(right_page)? as usize;
        self.file[right_base..right_base + page_size].copy_from_slice(&right_encoded);

        // The interior's book updates in place: the old entry (naming
        // leaf_page with its previous last key) moves to the left half's
        // new last key, and the sibling's entry (its own last key)
        // inserts right after it. An interior that cannot hold the extra
        // entry refuses precisely — a three-level tree is out of this
        // step's scope.
        let root_page = index.root_page;
        let mut interior = self.decode_interior_page(root_page, page_size)?;
        let left_separator = left
            .entries
            .last()
            .cloned()
            .ok_or_else(|| StorageError::Corrupt {
                context: "index maintenance".into(),
                detail: "the split produced an empty left leaf".to_owned(),
            })?;
        let left_pointer = index_pages::entry_pointer(&left_separator)?;
        let right_separator =
            right
                .entries
                .last()
                .cloned()
                .ok_or_else(|| StorageError::Corrupt {
                    context: "index maintenance".into(),
                    detail: "the split produced an empty right leaf".to_owned(),
                })?;
        let right_pointer = index_pages::entry_pointer(&right_separator)?;
        let mut grown: Vec<index_pages::InteriorEntry> =
            Vec::with_capacity(interior.entries.len() + 1);
        for entry in interior.entries.drain(..) {
            if entry.child != leaf_page {
                grown.push(entry);
                continue;
            }
            grown.push(index_pages::InteriorEntry {
                flag: 0x7F,
                key: Some(left_separator[1..left_separator.len() - 4].to_vec()),
                pointer: Some(left_pointer),
                child: leaf_page,
            });
            grown.push(index_pages::InteriorEntry {
                flag: 0x7F,
                key: Some(right_separator[1..right_separator.len() - 4].to_vec()),
                pointer: Some(right_pointer),
                child: right_page,
            });
        }
        interior.entries = grown;
        let encoded = index_pages::encode_interior(&interior, page_size)?;
        let root_base = self.header.page_offset(root_page)? as usize;
        self.file[root_base..root_base + page_size].copy_from_slice(&encoded);
        Ok(())
    }
}
