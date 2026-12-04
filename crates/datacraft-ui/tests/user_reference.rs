//! Drift pins for the generated handbook reference pages (M143).
//!
//! Each test rebuilds its page from the live source and compares it with
//! the committed markdown. A difference means the source or the page
//! changed without the other; the generated copy is written under
//! `target/user-reference/` so the fix is a copy away.

use datacraft_core::ribbon::{ActionState, RIBBON};
use datacraft_ui::{keys, tooltips};

fn repo_path(parts: &[&str]) -> std::path::PathBuf {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    for part in parts {
        path.push(part);
    }
    path
}

fn check(name: &str, generated: &str) {
    let artifact_dir = repo_path(&["target", "user-reference"]);
    std::fs::create_dir_all(&artifact_dir).expect("artifact directory");
    std::fs::write(artifact_dir.join(name), generated).expect("artifact");
    let path = repo_path(&["docs", "user", "reference", name]);
    let committed = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
        .replace("\r\n", "\n");
    assert_eq!(
        committed, generated,
        "drift in {} — copy target/user-reference/{name} into docs/user/reference/{name}",
        path.display()
    );
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn state_suffix(state: &ActionState) -> &'static str {
    match state {
        ActionState::Enabled => "",
        ActionState::DisabledIn { .. } => " (not yet available)",
        ActionState::Planned => " (planned)",
    }
}

fn action_rows(tab: &str, group: &str, actions: &[datacraft_core::ribbon::RibbonAction]) -> String {
    let mut out = String::from("| Button | Effect |\n| --- | --- |\n");
    for action in actions {
        let effect = tooltips::ribbon_tooltip(tab, group, action.id).unwrap_or("No tooltip.");
        out.push_str(&format!(
            "| {}{} | {} |\n",
            cell(action.label),
            state_suffix(&action.state),
            cell(effect)
        ));
    }
    out.push('\n');
    out
}

fn ui_map() -> String {
    let mut out = String::from(
        "# Ribbon map\n\n\
         Generated from the ribbon specification and its tooltips; do not edit by hand.\n\n\
         Every base tab, group and button is listed with the effect its tooltip states.\n\
         Contextual tabs appear after the base tabs while an object of their kind is active.\n\n",
    );
    for tab in &RIBBON.tabs {
        out.push_str(&format!("## {}\n\n", tab.label));
        if tab.groups.is_empty() {
            out.push_str(
                "The File tab opens the full-page backstage: Home, New, Open, Samples, Save, \
                 Info and Options.\n\n",
            );
            continue;
        }
        for group in &tab.groups {
            out.push_str(&format!("### {}\n\n", group.label));
            out.push_str(&action_rows(tab.id, group.id, &group.actions));
        }
    }
    out.push_str("## Contextual tabs\n\n");
    for contextual in &RIBBON.contextual_tabs {
        out.push_str(&format!("### {}\n\n", contextual.tab.label));
        for group in &contextual.tab.groups {
            out.push_str(&action_rows(
                contextual.tab.id,
                group.id,
                &group.actions,
            ));
        }
    }
    out.push_str("## Quick access toolbar\n\n");
    out.push_str("| Button | Effect |\n| --- | --- |\n");
    for action in &RIBBON.quick_access {
        let effect = tooltips::qat_tooltip(action.id).unwrap_or("No tooltip.");
        out.push_str(&format!(
            "| {}{} | {} |\n",
            cell(action.label),
            state_suffix(&action.state),
            cell(effect)
        ));
    }
    out
}

fn keyboard() -> String {
    let mut out = String::from(
        "# Keyboard shortcuts\n\n\
         Generated from the shortcut table; do not edit by hand.\n\n\
         The Windows/Linux and macOS columns come from the same platform-aware formatter the \
         interface uses. `F1` opens or closes the list; hold `Alt` for the ribbon key tips.\n\n\
         | Action | Windows/Linux | macOS |\n| --- | --- | --- |\n",
    );
    for (_, display, action) in keys::SHORTCUT_ROWS {
        out.push_str(&format!(
            "| {} | `{}` | `{}` |\n",
            cell(action),
            keys::shortcut_label_with(false, display),
            keys::shortcut_label_with(true, display)
        ));
    }
    out
}

#[test]
fn the_ribbon_map_matches_the_specification() {
    check("ui-map.md", &ui_map());
}

#[test]
fn the_keyboard_page_matches_the_shortcut_table() {
    check("keyboard-shortcuts.md", &keyboard());
}
