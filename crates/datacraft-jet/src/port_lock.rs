//! Access lock-file detection (step 53.1, item M59; step 156.1, item H73).
//!
//! A sibling `.ldb` or `.laccdb` means Access may hold the database open;
//! the session opens read-only. Access names the lock file after the
//! database **format**, not the extension (2026-12-11 observation: the
//! Jet4 file `field.accdb` got `field.ldb`), so both names are
//! checked whatever the extension. Detection is existence-only — the lock
//! protocol's contents are clean-room-unclear and out of scope. DataCraft
//! never creates or deletes lock files.

use std::path::{Path, PathBuf};

/// The lock file beside `path`, when one exists.
pub(crate) fn detect_lock_file(path: &Path) -> Option<PathBuf> {
    ["ldb", "laccdb"]
        .into_iter()
        .map(|extension| path.with_extension(extension))
        .find(|lock| lock.exists())
}
