//! Source and tracking hygiene guards.
//!
//! Step 136.1 (item L81): no tracked Rust source may carry a raw `0x00`
//! byte. A literal NUL makes editors, diff tools and the `read` tooling
//! classify a `.rs` file as binary, which hides the text from every reviewer
//! even though the compiler accepts it. The language has the `\0` escape for
//! the same byte value, so the raw form has no use.
//!
//! Step 136.2 (item M158): a `⛔` step must cite an open backlog item as its
//! blocker. The status file alone cannot notice when that item is archived,
//! because the table row stays ⛔ while the item disappears from the open
//! backlog.

use std::collections::BTreeSet;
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

/// The blocked rows of the progress table as `(step, text)` pairs.
fn blocked_steps(progress: &str) -> Vec<(String, String)> {
    progress
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let status = cells.iter().rev().find(|cell| !cell.is_empty())?;
            if *status != "⛔" || cells.len() < 5 {
                return None;
            }
            let step = cells[1];
            let text = cells[2];
            if step.is_empty() || step == "#" {
                return None;
            }
            Some((step.to_string(), text.to_string()))
        })
        .collect()
}

/// The ids of the open backlog items (`### [ ] M158 — …`).
fn open_item_ids(backlog: &str) -> BTreeSet<String> {
    backlog
        .lines()
        .filter_map(|line| line.strip_prefix("### [ ] "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

/// Item ids cited in a step text (`M78`, `L81`, `H63`). The ids are exactly
/// one ASCII letter followed by digits, so a plain scan avoids a regex
/// dependency.
fn cited_item_ids(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut ids = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_uppercase() {
            i += 1;
        }
        let after_letters = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if after_letters > start && i > after_letters {
            ids.push(&text[start..i]);
        } else if i == start {
            i += 1;
        }
    }
    ids
}

/// Parser contracts on synthetic text (no filesystem dependency).
#[test]
fn the_status_guard_parsers_read_the_table_and_headings() {
    let progress = "\
| # | Step | Status |
|---|---|---|
| 68.6 | Chrome (M78) | ⛔ |
| 69.1 | Other | ✅ |
";
    assert_eq!(
        blocked_steps(progress),
        vec![("68.6".to_string(), "Chrome (M78)".to_string())]
    );
    let backlog = "\
### [ ] M160 — A title — 🟡
### [ ] L81 — Another — 🟢
";
    assert_eq!(
        open_item_ids(backlog),
        BTreeSet::from(["M160".to_string(), "L81".to_string()])
    );
    assert_eq!(cited_item_ids("Chrome (M78)"), vec!["M78"]);
    assert_eq!(cited_item_ids("no id here"), Vec::<&str>::new());
}

/// The acceptance of M158: every blocked step cites an open backlog item.
/// A stale `⛔` whose item was archived fails with both ids named.
#[test]
fn no_blocked_step_cites_a_closed_backlog_item() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let progress = fs::read_to_string(root.join("PROGRESS.md")).expect("PROGRESS.md");
    let backlog = fs::read_to_string(root.join("BACKLOG.md")).expect("BACKLOG.md");
    let open = open_item_ids(&backlog);

    let stale: Vec<String> = blocked_steps(&progress)
        .into_iter()
        .filter_map(|(step, text)| {
            let cited = cited_item_ids(&text);
            if cited.iter().any(|id| open.contains(*id)) {
                None
            } else {
                Some(format!(
                    "{step} ({text}) cites no open item, cited: {cited:?}"
                ))
            }
        })
        .collect();

    assert!(
        stale.is_empty(),
        "a ⛔ step needs an open backlog item as its blocker: {stale:#?}"
    );
}

/// The M163 acceptance: the `App` root and its five sub-states own direct
/// fields; no `Deref`/`DerefMut` impl may reintroduce the flat transition
/// namespace that blocked split borrows.
#[test]
fn the_app_state_carries_no_deref_shim() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let state = fs::read_to_string(root.join("crates/datacraft-ui/src/app/state.rs"))
        .expect("app/state.rs");

    for name in [
        "App",
        "ShellUiState",
        "DatasheetUiState",
        "DesignerUiState",
        "ToolWindowsUiState",
        "DialogUiState",
    ] {
        for op in ["Deref", "DerefMut"] {
            let needle = format!("impl std::ops::{op} for {name}");
            assert!(
                !state.contains(&needle),
                "{name} must not carry a {op} shim (M163)"
            );
        }
    }
    for field in [
        "    pub shell: ShellUiState,",
        "    pub datasheet: DatasheetUiState,",
        "    pub designer: DesignerUiState,",
        "    pub tools: ToolWindowsUiState,",
        "    pub dialogs: DialogUiState,",
    ] {
        assert!(
            state.contains(field),
            "App must own the sub-state directly: {field:?}"
        );
    }
}
