//! The datasheet's bounded row window (phase 101, step 101.5; item M132;
//! moved from `datacraft-ui` in phase 138, step 138.1; item T13).
//!
//! A large table is not read up front: the port's row count sizes the
//! virtual list, and only the windows around the visible rows are loaded
//! (each [`WINDOW_ROWS`] long). The arithmetic is pure state; the UI keeps
//! the I/O coordination (`App::ensure_row_windows`).

use std::collections::BTreeMap;

use crate::schema::FieldValue;

/// How many rows one window holds.
pub const WINDOW_ROWS: usize = 200;

/// Above this many rows the datasheet windows instead of loading all.
pub const WINDOW_THRESHOLD: usize = 1000;

/// The loaded windows of one table tab.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RowWindow {
    /// Rows the table holds (the port's count).
    pub total: usize,
    /// Window index → its rows.
    pub loaded: BTreeMap<usize, Vec<Vec<FieldValue>>>,
}

impl RowWindow {
    /// The window index a row belongs to.
    pub fn window_of(row: usize) -> usize {
        row / WINDOW_ROWS
    }

    /// One row's values, when its window is loaded.
    pub fn row(&self, row: usize) -> Option<&Vec<FieldValue>> {
        let index = Self::window_of(row);
        self.loaded
            .get(&index)
            .and_then(|rows| rows.get(row - index * WINDOW_ROWS))
    }

    /// Whether the window carrying `row` is loaded.
    pub fn has_row(&self, row: usize) -> bool {
        self.row(row).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(total: usize) -> RowWindow {
        RowWindow {
            total,
            ..RowWindow::default()
        }
    }

    #[test]
    fn window_indexes_follow_the_fixed_window_length() {
        assert_eq!(RowWindow::window_of(0), 0);
        assert_eq!(RowWindow::window_of(WINDOW_ROWS - 1), 0);
        assert_eq!(RowWindow::window_of(WINDOW_ROWS), 1);
        assert_eq!(RowWindow::window_of(WINDOW_ROWS * 3 + 7), 3);
    }

    #[test]
    fn a_row_resolves_inside_its_loaded_window_only() {
        let mut rows = window(450);
        rows.loaded.insert(1, vec![vec![FieldValue::Integer(200)]]);
        assert_eq!(
            rows.row(200),
            Some(&vec![FieldValue::Integer(200)]),
            "the first row of window 1"
        );
        assert!(rows.has_row(200));
        assert!(!rows.has_row(0), "window 0 is not loaded");
        assert!(!rows.has_row(201), "the window holds one row");
    }

    #[test]
    fn an_empty_window_reports_no_rows() {
        let rows = window(0);
        assert!(rows.row(0).is_none());
        assert!(!rows.has_row(0));
    }
}
