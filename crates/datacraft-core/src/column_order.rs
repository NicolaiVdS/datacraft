//! The datasheet's column order (phase 101, step 101.4; item M132; moved
//! from `datacraft-ui` in phase 138, step 138.1; item T13).
//!
//! Display order is presentation state per table tab: a permutation of the
//! table's storage columns. The arithmetic is pure — the UI keeps the
//! per-tab map and the command glue.

/// The stored order as display → storage indices, or the identity when no
/// order is stored or it no longer fits the table (a schema change never
/// panics).
pub fn order(stored: Option<&[usize]>, len: usize) -> Vec<usize> {
    let identity = (0..len).collect::<Vec<usize>>();
    let Some(stored) = stored else {
        return identity;
    };
    if stored.len() != len || stored.iter().any(|index| *index >= len) {
        return identity;
    }
    stored.to_vec()
}

/// The storage column behind one display position (the edit paths'
/// mapping; falls back to the identity).
pub fn storage_column(stored: Option<&[usize]>, display: usize) -> usize {
    stored
        .and_then(|order| order.get(display).copied())
        .unwrap_or(display)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_order_is_the_identity() {
        assert_eq!(order(None, 3), vec![0, 1, 2]);
        assert_eq!(storage_column(None, 2), 2);
    }

    #[test]
    fn a_mismatched_or_out_of_range_order_falls_back_to_the_identity() {
        assert_eq!(order(Some(&[1, 0]), 3), vec![0, 1, 2]);
        assert_eq!(order(Some(&[0, 3, 2]), 3), vec![0, 1, 2]);
        assert_eq!(storage_column(Some(&[1, 0, 2]), 1), 0);
    }

    #[test]
    fn a_valid_order_is_returned_unchanged() {
        assert_eq!(order(Some(&[2, 0, 1]), 3), vec![2, 0, 1]);
        assert_eq!(storage_column(Some(&[2, 0, 1]), 0), 2);
        assert_eq!(storage_column(Some(&[2, 0, 1]), 5), 5, "identity fallback");
    }
}
