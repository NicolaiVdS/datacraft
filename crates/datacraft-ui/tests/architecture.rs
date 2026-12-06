//! UI architecture guards (phase 138, step 138.2; item M159).
//!
//! The acceptance of M159 is structural, so it is pinned mechanically: the
//! crate carries no `too_many_arguments` suppression and the `App` root
//! delegates its presentation state to the cohesive sub-states.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_ui_crate_carries_no_too_many_arguments_suppression() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sources = Vec::new();
    rust_sources(&src, &mut sources);
    let offenders: Vec<String> = sources
        .into_iter()
        .filter(|path| {
            fs::read_to_string(path)
                .expect("read source")
                .contains("allow(clippy::too_many_arguments)")
        })
        .map(|path| {
            path.strip_prefix(&src)
                .unwrap_or(&path)
                .display()
                .to_string()
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "bundle parameters into a context struct instead: {offenders:?}"
    );
}

#[test]
fn the_ui_root_carries_at_most_35_flat_modules() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let flat = fs::read_dir(&src)
        .expect("src")
        .filter_map(|entry| {
            let path = entry.expect("entry").path();
            (path.extension().and_then(|e| e.to_str()) == Some("rs")).then_some(path)
        })
        .count();
    assert!(
        flat <= 35,
        "the crate root keeps {flat} flat .rs files; group cohesive domains into subdirectories"
    );
}

#[test]
fn the_app_root_delegates_to_the_cohesive_sub_states() {
    let state = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("app")
        .join("state.rs");
    let text = fs::read_to_string(state).expect("state.rs");
    for name in [
        "ShellUiState",
        "DatasheetUiState",
        "DesignerUiState",
        "ToolWindowsUiState",
        "DialogUiState",
    ] {
        assert!(
            text.contains(&format!("pub struct {name}")),
            "missing sub-state {name}"
        );
    }
    // The root carries the core, the snapshot and the first sub-state; the
    // later groups hang off the chained Deref targets.
    let app = text
        .split("pub struct App {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("App body");
    let fields = app
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            trimmed.ends_with(',')
                && !trimmed.starts_with("///")
                && !trimmed.starts_with("pub struct")
        })
        .count();
    assert!(fields <= 3, "App keeps {fields} top-level fields");
}
