//! Phase 127 (127.2): the Access parity shortcuts through the real shell.
//!
//! F11 toggles the navigation pane; Ctrl+N and Ctrl+O land on the
//! backstage New and Open pages. Assertions stay on the app state
//! (`UiStateSnapshot` / the backstage page), never on pixels.

use datacraft_core::port::MockPort;
use datacraft_ui::app::App;
use datacraft_ui::backstage::BackstagePage;
use eframe::egui;
use egui_kittest::Harness;

fn app() -> App {
    App::new(Box::new(MockPort::with_tables(Vec::new())))
}

fn harness(app: App) -> Harness<'static, App> {
    Harness::new_ui_state(
        move |ui, app: &mut App| {
            datacraft_ui::theme::fonts::install(ui.ctx());
            datacraft_ui::theme::apply(ui.ctx());
            let mut frame = eframe::Frame::_new_kittest();
            eframe::App::ui(app, ui, &mut frame);
        },
        app,
    )
}

#[test]
fn f11_toggles_the_navigation_pane() {
    let mut harness = harness(app());
    assert!(harness.state().snapshot().nav_pane_visible);

    harness.key_down(egui::Key::F11);
    harness.run();
    assert!(!harness.state().snapshot().nav_pane_visible);

    harness.key_down(egui::Key::F11);
    harness.run();
    assert!(harness.state().snapshot().nav_pane_visible);
}

#[test]
fn ctrl_n_opens_the_new_backstage_page() {
    let mut harness = harness(app());
    harness.key_down_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();

    assert_eq!(harness.state().active_ribbon_tab, "file");
    assert_eq!(harness.state().backstage_page, BackstagePage::New);
}

#[test]
fn ctrl_o_opens_the_open_backstage_page() {
    let mut harness = harness(app());
    harness.key_down_modifiers(egui::Modifiers::COMMAND, egui::Key::O);
    harness.run();

    assert_eq!(harness.state().active_ribbon_tab, "file");
    assert_eq!(harness.state().backstage_page, BackstagePage::Open);
}
