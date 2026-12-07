//! The relationship canvas (phase 128, L65): fields, key markers,
//! crow's-foot cardinality, zoom/pan, drag positions and edge deletion.
//! Geometry comes from `datacraft_core::relationship_canvas`; this module
//! only paints and turns gestures into the existing bus commands.

use std::collections::BTreeMap;

use eframe::egui;

use datacraft_core::availability::DisabledReason;
use datacraft_core::port::Relationship;
use datacraft_core::relationship_canvas::{self, FieldShape, KeyRole, NodeRect, TableShape};
use datacraft_core::snapshot::DatabaseSnapshot;

use crate::app::App;
use crate::availability::reason_text;
use crate::i18n::t;

/// One relationship edge resolved to its two table boxes.
struct Edge {
    relationship: Relationship,
    child: usize,
    parent: usize,
    one_to_one: bool,
}

/// Renders the canvas and dispatches its intents through the collected
/// delete slot; create starts the ordinary form with the clicked table.
pub(super) fn canvas_ui(
    app: &mut App,
    db: &DatabaseSnapshot,
    ui: &mut egui::Ui,
    create_reason: Option<DisabledReason>,
    delete_reason: Option<DisabledReason>,
    delete: &mut Option<Relationship>,
) {
    let tables = table_shapes(db);
    if tables.is_empty() {
        ui.weak(t("This database has no tables."));
        return;
    }
    let edges = edges(db, &tables);
    let key = db.path.display().to_string();
    let mut positions = app.relationship_positions(&key);
    let mut nodes = relationship_canvas::default_layout(&tables, &positions);
    let zoom = app.relationship_zoom();
    let scale = |node: &NodeRect| {
        egui::Rect::from_min_size(
            egui::pos2(node.x * zoom, node.y * zoom),
            egui::vec2(node.width * zoom, node.height * zoom),
        )
    };

    let mut bounds = egui::Rect::NOTHING;
    for node in &nodes {
        bounds = bounds.union(scale(node));
    }
    let size = egui::vec2(
        (bounds.width() + 48.0).max(360.0),
        (bounds.height() + 48.0).max(220.0),
    );
    let (canvas_rect, _) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let origin = canvas_rect.min.to_vec2();
    let painter = ui.painter_at(canvas_rect);
    let stroke = ui.visuals().widgets.noninteractive.fg_stroke;
    let accent = ui.visuals().selection.bg_fill;

    // Edges first, under the boxes.
    for (index, edge) in edges.iter().enumerate() {
        let (parent_anchor, child_anchor) =
            relationship_canvas::edge_anchors(&nodes[edge.parent], &nodes[edge.child]);
        let parent = egui::pos2(parent_anchor.0 * zoom, parent_anchor.1 * zoom) + origin;
        let child = egui::pos2(child_anchor.0 * zoom, child_anchor.1 * zoom) + origin;
        painter.line_segment([parent, child], stroke);
        paint_cardinality(&painter, parent, child, edge.one_to_one, stroke);

        // A right-click on the edge midpoint offers the delete command.
        let midpoint = parent + (child - parent) * 0.5;
        let hit = egui::Rect::from_center_size(midpoint, egui::vec2(22.0, 22.0));
        let response = ui.interact(
            hit,
            ui.scope_id().with(("rel.edge", index)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Button,
                true,
                t("Delete relationship"),
            )
        });
        response.context_menu(|ui| {
            let enabled = delete_reason.is_none();
            if ui
                .add_enabled(enabled, egui::Button::new(t("Delete relationship")))
                .clicked()
            {
                *delete = Some(edge.relationship.clone());
                ui.close();
            }
            if let Some(reason) = delete_reason {
                ui.weak(reason_text(&reason));
            }
        });
    }

    // Boxes last: drag moves, click selects for the summary's create flow.
    for (index, table) in tables.iter().enumerate() {
        let rect = scale(&nodes[index]).translate(origin);
        let response = ui.interact(
            rect,
            ui.scope_id().with(("rel.node", index)),
            egui::Sense::click_and_drag(),
        );
        if response.dragged() {
            let delta = response.drag_delta() / zoom;
            let current = positions
                .get(&table.name)
                .copied()
                .unwrap_or((nodes[index].x, nodes[index].y));
            let moved = (current.0 + delta.x, current.1 + delta.y);
            positions.insert(table.name.clone(), moved);
            nodes[index].x = moved.0;
            nodes[index].y = moved.1;
            // Keep the in-memory map current across frames; the file is
            // written once on release.
            app.set_relationship_positions(key.clone(), positions.clone());
        }
        if response.drag_stopped() {
            app.set_relationship_positions(key.clone(), positions.clone());
            let _ = app.persist_settings();
        }
        if response.clicked() {
            app.set_relationship_selected(Some(table.name.clone()));
        }
        let accessible = format!(
            "{}: {}",
            table.name,
            table
                .fields
                .iter()
                .map(|field| {
                    let marker = key_marker(field.key);
                    if marker.is_empty() {
                        field.name.clone()
                    } else {
                        format!("{marker} {}", field.name)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, accessible.clone())
        });
        response.context_menu(|ui| {
            let enabled = create_reason.is_none();
            if ui
                .add_enabled(enabled, egui::Button::new(t("New Relationship")))
                .clicked()
            {
                app.designer.relationship_draft =
                    Some(super::draft_from_table(&db.tables, &table.name));
                ui.close();
            }
            if let Some(reason) = create_reason {
                ui.weak(reason_text(&reason));
            }
        });

        let rect = scale(&nodes[index]).translate(origin);
        painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
        painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
        if app.relationship_selected() == Some(table.name.as_str()) {
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(2.0, accent),
                egui::StrokeKind::Inside,
            );
        }
        let font = egui::TextStyle::Body.resolve(ui.style());
        let small = egui::TextStyle::Small.resolve(ui.style());
        painter.text(
            rect.left_top() + egui::vec2(6.0 * zoom, 6.0 * zoom),
            egui::Align2::LEFT_TOP,
            &table.name,
            font,
            stroke.color,
        );
        for (row, field) in table.fields.iter().enumerate() {
            let y = rect.top()
                + (relationship_canvas::HEADER_HEIGHT
                    + row as f32 * relationship_canvas::FIELD_HEIGHT)
                    * zoom;
            let marker = key_marker(field.key);
            let mut x = rect.left() + 8.0 * zoom;
            if !marker.is_empty() {
                painter.text(
                    egui::pos2(x, y),
                    egui::Align2::LEFT_TOP,
                    marker,
                    small.clone(),
                    accent,
                );
                x += 30.0 * zoom;
            }
            painter.text(
                egui::pos2(x, y),
                egui::Align2::LEFT_TOP,
                &field.name,
                small.clone(),
                stroke.color,
            );
        }
    }
}

/// Builds the table shapes, deriving key roles from the declared primary
/// keys and the relationships.
fn table_shapes(db: &DatabaseSnapshot) -> Vec<TableShape> {
    let mut keys: BTreeMap<(String, String), KeyRole> = BTreeMap::new();
    // The physical/sidecar primary key is the primary role (H71); the
    // relationship parent stays primary for sources without one.
    for table in &db.tables {
        for column in &table.primary_key {
            merge_key(&mut keys, (&table.name, column), KeyRole::Primary);
        }
    }
    for relationship in &db.relationships {
        merge_key(
            &mut keys,
            (&relationship.related_table, &relationship.related_column),
            KeyRole::Primary,
        );
        merge_key(
            &mut keys,
            (&relationship.table, &relationship.column),
            KeyRole::Foreign,
        );
    }
    db.tables
        .iter()
        .map(|table| TableShape {
            name: table.name.clone(),
            fields: table
                .fields
                .iter()
                .map(|field| FieldShape {
                    name: field.name.clone(),
                    key: keys
                        .get(&(table.name.to_lowercase(), field.name.to_lowercase()))
                        .copied()
                        .unwrap_or(KeyRole::None),
                })
                .collect(),
        })
        .collect()
}

fn merge_key(
    keys: &mut BTreeMap<(String, String), KeyRole>,
    (table, field): (&str, &str),
    role: KeyRole,
) {
    let entry = keys
        .entry((table.to_lowercase(), field.to_lowercase()))
        .or_insert(KeyRole::None);
    *entry = match (*entry, role) {
        (KeyRole::None, role) => role,
        (KeyRole::Both, _) | (_, KeyRole::Both) => KeyRole::Both,
        (left, right) if left == right => left,
        _ => KeyRole::Both,
    };
}

/// Resolves each relationship to its boxes and its cardinality. A unique
/// child index makes it one-to-one; otherwise the parent side is one and
/// the child side many.
fn edges(db: &DatabaseSnapshot, tables: &[TableShape]) -> Vec<Edge> {
    let index_of = |name: &str| {
        tables
            .iter()
            .position(|table| table.name.eq_ignore_ascii_case(name))
    };
    db.relationships
        .iter()
        .filter_map(|relationship| {
            let child = index_of(&relationship.table)?;
            let parent = index_of(&relationship.related_table)?;
            let one_to_one = db.indexes.iter().any(|index| {
                index.table.eq_ignore_ascii_case(&relationship.table)
                    && index.unique
                    && index.columns.len() == 1
                    && index.columns[0].eq_ignore_ascii_case(&relationship.column)
            }) || db
                .tables
                .iter()
                .find(|table| table.name.eq_ignore_ascii_case(&relationship.table))
                .is_some_and(|table| {
                    table
                        .primary_key
                        .iter()
                        .any(|column| column.eq_ignore_ascii_case(&relationship.column))
                });
            Some(Edge {
                relationship: relationship.clone(),
                child,
                parent,
                one_to_one,
            })
        })
        .collect()
}

/// `PK`, `FK` or both, in the UI language.
fn key_marker(role: KeyRole) -> String {
    match role {
        KeyRole::None => String::new(),
        KeyRole::Primary => t("PK").to_owned(),
        KeyRole::Foreign => t("FK").to_owned(),
        KeyRole::Both => format!("{} {}", t("PK"), t("FK")),
    }
}

/// Draws the cardinality notation at the two anchors: a bar at the parent,
/// a crow's foot at the child for one-to-many, bars at both for one-to-one.
fn paint_cardinality(
    painter: &egui::Painter,
    parent: egui::Pos2,
    child: egui::Pos2,
    one_to_one: bool,
    stroke: egui::Stroke,
) {
    let direction = child - parent;
    let length = direction.length();
    if length <= f32::EPSILON {
        return;
    }
    let unit = direction / length;
    let perpendicular = egui::vec2(-unit.y, unit.x);
    let bar = |at: egui::Pos2| {
        painter.line_segment([at - perpendicular * 6.0, at + perpendicular * 6.0], stroke);
    };
    bar(parent);
    if one_to_one {
        bar(child);
    } else {
        let back = child - unit * 9.0;
        for offset in [-6.0, 0.0, 6.0] {
            painter.line_segment([child, back + perpendicular * offset], stroke);
        }
    }
}
