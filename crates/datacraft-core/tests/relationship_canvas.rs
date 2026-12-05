//! Core geometry of the relationship canvas (phase 128, L65).
//!
//! The UI converts the snapshot into these shapes; the layout, hit test
//! and edge anchors stay here so paint code only renders numbers.

use std::collections::BTreeMap;

use datacraft_core::relationship_canvas::{
    KeyRole, NodeRect, TableShape, default_layout, edge_anchors, hit_test, node_size,
};

fn field(name: &str) -> datacraft_core::relationship_canvas::FieldShape {
    datacraft_core::relationship_canvas::FieldShape {
        name: name.to_owned(),
        key: KeyRole::None,
    }
}

fn tables() -> Vec<TableShape> {
    vec![
        TableShape {
            name: "Bikes".to_owned(),
            fields: vec![field("Id"), field("Model")],
        },
        TableShape {
            name: "Customers".to_owned(),
            fields: vec![field("Id"), field("Name")],
        },
        TableShape {
            name: "ServiceOrders".to_owned(),
            fields: vec![field("Id"), field("BikeId"), field("CustomerId")],
        },
        TableShape {
            name: "Parts".to_owned(),
            fields: vec![field("Id")],
        },
    ]
}

#[test]
fn the_default_layout_is_a_deterministic_grid() {
    let nodes = default_layout(&tables(), &BTreeMap::new());
    assert_eq!(nodes.len(), 4);
    assert_eq!(
        nodes[0],
        NodeRect {
            x: 0.0,
            y: 0.0,
            ..nodes[0]
        }
    );
    assert_eq!(nodes[1].y, nodes[0].y, "the first three share a row");
    assert!(
        nodes[3].y > nodes[0].y,
        "the fourth wraps below the tallest first-row box"
    );
    let (width, height) = node_size(&tables()[2]);
    assert!(
        height > node_size(&tables()[3]).1,
        "more fields, taller box"
    );
    assert!(width > 0.0);
}

#[test]
fn a_persisted_position_wins_and_missing_tables_keep_the_grid() {
    let mut positions = BTreeMap::new();
    positions.insert("Bikes".to_owned(), (300.0, 120.0));
    let nodes = default_layout(&tables(), &positions);
    assert_eq!((nodes[0].x, nodes[0].y), (300.0, 120.0));
    assert_eq!(nodes[1].y, 0.0, "the unpersisted table keeps its slot");
}

#[test]
fn hit_test_finds_the_box_and_nothing_outside() {
    let nodes = default_layout(&tables(), &BTreeMap::new());
    let (width, height) = node_size(&tables()[0]);
    assert_eq!(hit_test(&nodes, 10.0, 10.0), Some(0));
    assert_eq!(hit_test(&nodes, width + 1.0, height + 1.0), None);
}

#[test]
fn edge_anchors_leave_the_facing_sides() {
    let left = NodeRect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 40.0,
    };
    let right = NodeRect {
        x: 300.0,
        y: 0.0,
        width: 100.0,
        height: 40.0,
    };
    let ((ax, ay), (bx, by)) = edge_anchors(&left, &right);
    assert_eq!(ax, 100.0, "the left box leaves its right edge");
    assert_eq!(bx, 300.0, "the right box leaves its left edge");
    assert_eq!((ay, by), (20.0, 20.0));
}
