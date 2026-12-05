//! Source hygiene guard (step 136.1, item L81): no tracked Rust source may
//! carry a raw `0x00` byte. A literal NUL makes editors, diff tools and the
//! `read` tooling classify a `.rs` file as binary, which hides the text from
//! every reviewer even though the compiler accepts it. The language has the
//! `\0` escape for the same byte value, so the raw form has no use.

use std::fs;
use std::path::{Path, PathBuf};

/// Every Rust source file below the repository root, skipping the build
/// output and the git database (both hold binary blobs and are never
/// committed source).
fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read {dir:?}: {e}"));
    for entry in entries {
        let path = entry.expect("directory entry").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            if name != "target" && name != ".git" {
                rust_sources(&path, out);
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// The acceptance of L81: zero `.rs` files in the workspace contain a raw
/// NUL byte. The files that carried one are pinned by name in the failure
/// message so the fix stays local.
#[test]
fn no_rust_source_contains_a_raw_nul_byte() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let mut sources = Vec::new();
    rust_sources(&root, &mut sources);
    assert!(
        sources.len() > 100,
        "expected the workspace sources under {root:?}, found {}",
        sources.len()
    );

    let with_nul: Vec<PathBuf> = sources
        .into_iter()
        .filter(|path| {
            fs::read(path)
                .unwrap_or_else(|e| panic!("read {path:?}: {e}"))
                .contains(&0)
        })
        .map(|path| path.strip_prefix(&root).unwrap_or(&path).to_path_buf())
        .collect();

    assert!(
        with_nul.is_empty(),
        "raw NUL bytes make a .rs file binary; use the \\0 escape instead: {with_nul:?}"
    );
}
