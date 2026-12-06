//! Clipboard glyphs (phase 141, step 141.2; item M155).
//!
//! Same 16 px house style as the other Home-tab marks: 1.2–1.5 px ink
//! strokes with one accent element, no image assets.

use eframe::egui;
use eframe::egui::{Color32, Rect, Stroke};

use super::{line, polyline};

/// Copy: two offset sheets, the back one accent-lined.
pub(super) fn copy(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let accent = Stroke::new(1.5, accent);
    polyline(
        painter,
        rect,
        &[(0.18, 0.14), (0.72, 0.14), (0.72, 0.62)],
        accent,
        false,
    );
    let ink = Stroke::new(1.3, ink);
    polyline(
        painter,
        rect,
        &[
            (0.30, 0.30),
            (0.86, 0.30),
            (0.86, 0.88),
            (0.30, 0.88),
            (0.30, 0.30),
        ],
        ink,
        false,
    );
}

/// Paste: a clipboard sheet with its clamp, an accent line marking content.
pub(super) fn paste(painter: &egui::Painter, rect: Rect, ink: Color32, accent: Color32) {
    let ink = Stroke::new(1.3, ink);
    polyline(
        painter,
        rect,
        &[
            (0.24, 0.22),
            (0.76, 0.22),
            (0.76, 0.88),
            (0.24, 0.88),
            (0.24, 0.22),
        ],
        ink,
        false,
    );
    polyline(
        painter,
        rect,
        &[
            (0.40, 0.12),
            (0.60, 0.12),
            (0.60, 0.26),
            (0.40, 0.26),
            (0.40, 0.12),
        ],
        ink,
        false,
    );
    let accent = Stroke::new(1.5, accent);
    line(painter, rect, (0.36, 0.46), (0.64, 0.46), accent);
    line(painter, rect, (0.36, 0.62), (0.64, 0.62), accent);
}
