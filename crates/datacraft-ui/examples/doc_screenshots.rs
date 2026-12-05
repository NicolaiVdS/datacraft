//! Handbook screenshot capture (M153, step 131.1).
//!
//! Renders the real shell through `egui_kittest` headlessly (wgpu with a
//! software-rasterizer preference, no window), on the shipped Bike Shop
//! sample, at a fixed size, light theme and English locale.
//!
//! ```text
//! cargo run -p datacraft-ui --features doc-screenshots \
//!   --example doc_screenshots -- update [--scenes shell]
//! cargo run -p datacraft-ui --features doc-screenshots \
//!   --example doc_screenshots -- check [--scenes shell]
//! ```
//!
//! `doc-screenshots.json` is the single source for the scene names, image
//! paths, owning pages and UI areas; the factory registry below implements
//! them, and a missing or extra name fails the run. `update` writes the
//! image, `check` compares the fresh render with the committed one through
//! the tolerant image snapshot (threshold from `kittest.toml`).

use std::path::PathBuf;
use std::process::ExitCode;

use datacraft_core::command::Command;
use datacraft_core::event::Event;
use datacraft_core::{ObjectId, ObjectKind};
use datacraft_ui::app::App;
use datacraft_ui::appearance::Appearance;
use datacraft_ui::settings::{LanguageSetting, Settings};
use eframe::egui;
use egui_kittest::{Harness, SnapshotOptions};
use serde::Deserialize;

const WIDTH: f32 = 1440.0;
const HEIGHT: f32 = 900.0;

#[derive(Deserialize)]
struct Catalogue {
    scenes: Vec<CatalogueScene>,
}

#[derive(Deserialize)]
struct CatalogueScene {
    name: String,
    image: String,
    #[serde(default)]
    #[allow(dead_code)]
    docs: String,
    #[serde(default)]
    #[allow(dead_code)]
    areas: Vec<String>,
}

fn repo(parts: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    for part in parts {
        path.push(part);
    }
    path
}

fn catalogue() -> Catalogue {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("doc-screenshots.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

/// The app every scene starts from: English, light, no settings file.
fn base_app() -> App {
    let mut app = App::new(Box::new(datacraft_storage::detecting::DetectingPort::new()));
    app.apply_settings(Settings {
        language: LanguageSetting::English,
        appearance: Appearance::Light,
        ..Settings::default()
    });
    app
}

fn open_sample(app: &mut App) {
    // Relative on purpose: the shell paints the open database's path in
    // some surfaces, and a committed screenshot must not carry a build
    // machine path (M153).
    std::env::set_current_dir(repo(&[])).expect("switch to the repository root");
    let events = app.dispatch(Command::OpenDatabase {
        path: PathBuf::from("samples/bike_shop.mdb"),
        password: None,
        source: None,
    });
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::DatabaseOpened { .. })),
        "the Bike Shop sample opens: {events:?}"
    );
    assert!(
        !app.snapshot()
            .database
            .as_ref()
            .expect("database open")
            .path
            .is_absolute(),
        "the scene opens a relative sample path"
    );
}

/// `shell` - Bike Shop open with the Bikes table in the datasheet.
fn shell() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    app.dispatch(Command::OpenObject(ObjectId::new(
        ObjectKind::Table,
        "Bikes",
    )));
    assert!(
        app.snapshot()
            .tabs
            .iter()
            .any(|tab| tab.object_name == "Bikes"),
        "the Bikes tab is open"
    );
    app
}

/// Every scene: name (catalogue key) and the app factory.
type Factory = fn() -> App;
const FACTORIES: &[(&str, Factory)] = &[("shell", shell)];

fn render(app: App) -> image::RgbaImage {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(WIDTH, HEIGHT))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .build_ui_state(
            |ui, app: &mut App| {
                datacraft_ui::theme::fonts::install(ui.ctx());
                datacraft_ui::theme::apply(ui.ctx());
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(app, ui, &mut frame);
            },
            app,
        );
    harness.run();
    harness.run();
    harness.render().expect("render the shell")
}

fn wanted(args: &[String]) -> Option<Vec<String>> {
    let index = args.iter().position(|arg| arg == "--scenes")?;
    Some(
        args.get(index + 1)
            .map(|value| {
                value
                    .split(',')
                    .map(|name| name.trim().to_owned())
                    .collect()
            })
            .unwrap_or_default(),
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map_or("check", String::as_str);
    let catalogue = catalogue();
    let wanted = wanted(&args);

    for (name, _) in FACTORIES {
        assert!(
            catalogue.scenes.iter().any(|scene| scene.name == *name),
            "scene {name} is missing from doc-screenshots.json"
        );
    }

    let mut failures = 0;
    let mut rendered = 0;
    for scene in &catalogue.scenes {
        if let Some(names) = &wanted
            && !names.iter().any(|name| name == &scene.name)
        {
            continue;
        }
        let Some(build) = FACTORIES
            .iter()
            .find(|(name, _)| *name == scene.name)
            .map(|(_, build)| *build)
        else {
            panic!("no factory for scene {}", scene.name);
        };
        let image = render(build());
        let path = repo(&[]).join(&scene.image);
        std::fs::create_dir_all(path.parent().expect("image parent")).expect("image directory");
        rendered += 1;
        if mode == "update" {
            image.save(&path).expect("write the image");
            println!("update {}: {}", scene.name, path.display());
            continue;
        }
        let directory = path.parent().expect("image parent");
        let options = SnapshotOptions::default().output_path(directory);
        if let Err(error) = egui_kittest::try_image_snapshot_options(&image, &scene.name, &options)
        {
            eprintln!("check {}: {error}", scene.name);
            failures += 1;
        } else {
            println!("check {}: ok", scene.name);
        }
    }
    assert!(rendered > 0, "no scene selected");
    if failures > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
