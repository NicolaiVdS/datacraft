//! Relationship-canvas geometry (phase 128, item L65).
//!
//! The UI turns the snapshot into [`TableShape`]s; this module owns the
//! deterministic default layout, the persisted-position override, the hit
//! test and the edge anchors. Paint code only draws the returned numbers.

use std::collections::BTreeMap;

/// Fixed node width in canvas points.
pub const NODE_WIDTH: f32 = 220.0;
/// Header height of one table box (the table name).
pub const HEADER_HEIGHT: f32 = 28.0;
/// Height of one field row.
pub const FIELD_HEIGHT: f32 = 18.0;
/// Bottom padding of a box.
pub const NODE_PADDING: f32 = 8.0;
/// Gap between boxes.
pub const NODE_GAP: f32 = 36.0;
/// Default boxes per row.
pub const PER_ROW: usize = 3;

/// The key role a field plays in the diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRole {
    /// Not a relationship key.
    None,
    /// The referenced (parent) side.
    Primary,
    /// The referencing (child) side.
    Foreign,
    /// Both sides (a self-reference or a key used both ways).
    Both,
}

/// One field row of a table box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldShape {
    /// Field name.
    pub name: String,
    /// Key marker.
    pub key: KeyRole,
}

/// One table box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableShape {
    /// Table name.
    pub name: String,
    /// Fields in storage order.
    pub fields: Vec<FieldShape>,
}

/// An unscaled box position and size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// The height a table box needs for its header and fields.
pub fn node_size(table: &TableShape) -> (f32, f32) {
    let height = HEADER_HEIGHT + table.fields.len() as f32 * FIELD_HEIGHT + NODE_PADDING;
    (NODE_WIDTH, height)
}

/// Positions every table: a persisted position wins, the rest fill a
/// three-column grid whose rows follow the tallest box.
pub fn default_layout(
    tables: &[TableShape],
    positions: &BTreeMap<String, (f32, f32)>,
) -> Vec<NodeRect> {
    let rows = tables.len().div_ceil(PER_ROW).max(1);
    let mut row_heights = vec![0.0_f32; rows];
    for (index, table) in tables.iter().enumerate() {
        let row = index / PER_ROW;
        let (_, height) = node_size(table);
        row_heights[row] = row_heights[row].max(height);
    }
    let mut row_tops = vec![0.0_f32; rows];
    let mut top = 0.0_f32;
    for (row, height) in row_heights.iter().enumerate() {
        row_tops[row] = top;
        top += height + NODE_GAP;
    }
    tables
        .iter()
        .enumerate()
        .map(|(index, table)| {
            let (width, height) = node_size(table);
            let auto = (
                (index % PER_ROW) as f32 * (NODE_WIDTH + NODE_GAP),
                row_tops[index / PER_ROW],
            );
            let (x, y) = positions.get(&table.name).copied().unwrap_or(auto);
            NodeRect {
                x,
                y,
                width,
                height,
            }
        })
        .collect()
}

/// The box containing `(x, y)`, if any.
pub fn hit_test(nodes: &[NodeRect], x: f32, y: f32) -> Option<usize> {
    nodes.iter().position(|node| {
        x >= node.x && x <= node.x + node.width && y >= node.y && y <= node.y + node.height
    })
}

/// The two edge points facing each other: `(parent_edge, child_edge)`.
pub fn edge_anchors(parent: &NodeRect, child: &NodeRect) -> ((f32, f32), (f32, f32)) {
    let parent_center = (
        parent.x + parent.width / 2.0,
        parent.y + parent.height / 2.0,
    );
    let child_center = (child.x + child.width / 2.0, child.y + child.height / 2.0);
    let dx = child_center.0 - parent_center.0;
    let dy = child_center.1 - parent_center.1;
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            (
                (parent.x + parent.width, parent_center.1),
                (child.x, child_center.1),
            )
        } else {
            (
                (parent.x, parent_center.1),
                (child.x + child.width, child_center.1),
            )
        }
    } else if dy >= 0.0 {
        (
            (parent_center.0, parent.y + parent.height),
            (child_center.0, child.y),
        )
    } else {
        (
            (parent_center.0, parent.y),
            (child_center.0, child.y + child.height),
        )
    }
}
