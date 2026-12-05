//! Sort, filter, find and record glyphs (phase 135, step 135.2; item M155).
//!
//! The Home tab's data-work groups need their own marks; the shapes follow
//! the existing 16 px house style (1.2 px ink strokes, one accent element).

use super::{line, polyline, pt, rect_stroke};
use eframe::egui;
use eframe::egui::{Color32, Rect, Stroke};

/// Ascending: three bars, shortest first, with an accent arrow upward.
pub(super) fn sort_ascending(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let stroke = Stroke::new(1.4, ink);
    for (y, x0) in [(0.70, 0.10), (0.46, 0.28), (0.22, 0.46)] {
        line(painter, rect, (x0, y), (0.10, y), stroke);
        line(painter, rect, (x0, y - 0.08), (x0, y + 0.08), stroke);
    }
    let accent = Stroke::new(1.6, accent);
    line(painter, rect, (0.78, 0.82), (0.78, 0.22), accent);
    polyline(
        painter,
        rect,
        &[(0.66, 0.34), (0.78, 0.20), (0.90, 0.34)],
        accent,
        false,
    );
}

/// Descending: the ascending shape mirrored.
pub(super) fn sort_descending(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let stroke = Stroke::new(1.4, ink);
    for (y, x0) in [(0.30, 0.10), (0.54, 0.28), (0.78, 0.46)] {
        line(painter, rect, (x0, y), (0.10, y), stroke);
        line(painter, rect, (x0, y - 0.08), (x0, y + 0.08), stroke);
    }
    let accent = Stroke::new(1.6, accent);
    line(painter, rect, (0.78, 0.20), (0.78, 0.80), accent);
    polyline(
        painter,
        rect,
        &[(0.66, 0.68), (0.78, 0.82), (0.90, 0.68)],
        accent,
        false,
    );
}

/// Remove sort: the bars with an accent cross.
pub(super) fn remove_sort(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let stroke = Stroke::new(1.4, ink);
    for (y, x0) in [(0.24, 0.10), (0.48, 0.28), (0.72, 0.46)] {
        line(painter, rect, (0.10, y), (x0, y), stroke);
    }
    let accent = Stroke::new(1.6, accent);
    line(painter, rect, (0.66, 0.62), (0.92, 0.88), accent);
    line(painter, rect, (0.92, 0.62), (0.66, 0.88), accent);
}

/// Filter: a funnel with the accent throat.
pub(super) fn filter(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    polyline(
        painter,
        rect,
        &[
            (0.08, 0.16),
            (0.92, 0.16),
            (0.60, 0.52),
            (0.60, 0.86),
            (0.40, 0.92),
            (0.40, 0.52),
        ],
        Stroke::new(1.2, ink),
        true,
    );
    line(
        painter,
        rect,
        (0.40, 0.52),
        (0.60, 0.52),
        Stroke::new(1.6, accent),
    );
}

/// Clear filters: the funnel with an accent cross.
pub(super) fn clear_filters(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    polyline(
        painter,
        rect,
        &[
            (0.08, 0.16),
            (0.68, 0.16),
            (0.48, 0.40),
            (0.48, 0.66),
            (0.34, 0.71),
            (0.34, 0.40),
        ],
        Stroke::new(1.2, ink),
        true,
    );
    let accent = Stroke::new(1.6, accent);
    line(painter, rect, (0.62, 0.62), (0.92, 0.92), accent);
    line(painter, rect, (0.92, 0.62), (0.62, 0.92), accent);
}

/// Delete record: a row with an accent minus.
pub(super) fn delete_record(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let stroke = Stroke::new(1.2, ink);
    for y in [0.26, 0.50, 0.74] {
        let row = Rect::from_min_max(pt(rect, 0.08, y - 0.06), pt(rect, 0.62, y + 0.06));
        rect_stroke(painter, row, stroke);
    }
    let accent = Stroke::new(1.8, accent);
    line(painter, rect, (0.66, 0.58), (0.94, 0.58), accent);
}

/// Find: a magnifier with the accent lens rim.
pub(super) fn find(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let center = pt(rect, 0.42, 0.42);
    let radius = rect.width() * 0.28;
    painter.circle_stroke(center, radius, Stroke::new(1.2, ink));
    painter.circle_stroke(center, radius * 0.55, Stroke::new(1.2, accent));
    line(
        painter,
        rect,
        (0.62, 0.62),
        (0.92, 0.92),
        Stroke::new(1.8, ink),
    );
}
