//! Handbook screenshot capture (M153, step 131.2).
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

use datacraft_core::canvas::Rect;
use datacraft_core::command::Command;
use datacraft_core::event::Event;
use datacraft_core::form::{ControlDef, ControlKind, ControlProperties};
use datacraft_core::port::Relationship;
use datacraft_core::qbe::SortOrder;
use datacraft_core::state::TabMode;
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

/// Opens a repository-relative database; relative on purpose, because the
/// shell paints the open path in some surfaces and a committed screenshot
/// must not carry a build-machine path.
fn open_relative(app: &mut App, path: &str) {
    std::env::set_current_dir(repo(&[])).expect("switch to the repository root");
    let events = app.dispatch(Command::OpenDatabase {
        path: PathBuf::from(path),
        password: None,
        source: None,
    });
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::DatabaseOpened { .. })),
        "{path} opens: {events:?}"
    );
    assert!(
        !app.snapshot()
            .database
            .as_ref()
            .expect("database open")
            .path
            .is_absolute(),
        "the scene opens a relative path"
    );
}

fn open_sample(app: &mut App) {
    open_relative(app, "samples/bike_shop.mdb");
}

fn open_table(app: &mut App, table: &str) {
    app.dispatch(Command::OpenObject(ObjectId::new(ObjectKind::Table, table)));
}

fn open_in_mode(app: &mut App, kind: ObjectKind, name: &str, mode: TabMode) {
    app.dispatch(Command::OpenObjectInMode {
        object: ObjectId::new(kind, name),
        mode,
    });
}

fn control(name: &str, kind: ControlKind, x: f32, y: f32, width: f32, height: f32) -> ControlDef {
    ControlDef {
        name: name.to_owned(),
        kind,
        rect: Rect {
            x,
            y,
            width,
            height,
        },
        properties: ControlProperties::default(),
    }
}

/// `backstage` - the New page of the start screen, no database open.
fn backstage() -> App {
    let mut app = base_app();
    app.backstage_page = datacraft_ui::backstage::BackstagePage::New;
    app
}

/// `shell` - Bike Shop open with the Bikes table in the datasheet.
fn shell() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    open_table(&mut app, "Bikes");
    assert!(
        app.snapshot()
            .tabs
            .iter()
            .any(|tab| tab.object_name == "Bikes"),
        "the Bikes tab is open"
    );
    app
}

/// `table-design` - the Bikes table in design view.
fn table_design() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    open_in_mode(&mut app, ObjectKind::Table, "Bikes", TabMode::Design);
    assert_eq!(app.snapshot().tabs[0].mode, TabMode::Design);
    app
}

/// `query-design` - the shipped query in the QBE grid.
fn query_design() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    open_in_mode(
        &mut app,
        ObjectKind::Query,
        "Expensive bikes",
        TabMode::Design,
    );
    assert_eq!(app.snapshot().tabs[0].mode, TabMode::Design);
    app
}

/// `sort-filter` - the Bikes datasheet sorted by price and filtered.
fn sort_filter() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    open_table(&mut app, "Bikes");
    app.dispatch(Command::SetTableSort {
        table: "Bikes".to_owned(),
        field: "Price".to_owned(),
        order: SortOrder::Descending,
    });
    app.dispatch(Command::SetTableFilter {
        table: "Bikes".to_owned(),
        field: "FrameSize".to_owned(),
        criteria: Some("L".to_owned()),
    });
    assert!(app.last_error().is_none(), "the sort and filter apply");
    app
}

/// `form-design` - the shipped Bike Finder form on the designer canvas.
fn form_design() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    open_in_mode(&mut app, ObjectKind::Form, "Bike Finder", TabMode::Design);
    assert_eq!(app.snapshot().tabs[0].mode, TabMode::Design);
    app
}

/// `form-runtime` - the Bike Finder form editing records.
fn form_runtime() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    open_in_mode(
        &mut app,
        ObjectKind::Form,
        "Bike Finder",
        TabMode::Datasheet,
    );
    assert_eq!(app.snapshot().tabs[0].mode, TabMode::Datasheet);
    app
}

/// A small report over Bikes: a title and the two bound fields.
fn bike_report(app: &mut App) {
    app.dispatch(Command::CreateReport {
        name: "Price list".to_owned(),
    });
    app.dispatch(Command::SetReportSource {
        report: "Price list".to_owned(),
        table: "Bikes".to_owned(),
    });
    for (name, kind, x, y, width, height) in [
        (
            "Title",
            ControlKind::Label {
                text: "Bikes".to_owned(),
            },
            16.0,
            16.0,
            200.0,
            24.0,
        ),
        (
            "Model",
            ControlKind::TextBox {
                bound_field: Some("Model".to_owned()),
            },
            16.0,
            56.0,
            240.0,
            24.0,
        ),
        (
            "Price",
            ControlKind::TextBox {
                bound_field: Some("Price".to_owned()),
            },
            16.0,
            96.0,
            120.0,
            24.0,
        ),
    ] {
        app.dispatch(Command::AddReportControl {
            report: "Price list".to_owned(),
            control: control(name, kind, x, y, width, height),
        });
    }
}

/// `report-design` - the report on the designer canvas.
fn report_design() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    bike_report(&mut app);
    open_in_mode(&mut app, ObjectKind::Report, "Price list", TabMode::Design);
    assert_eq!(app.snapshot().tabs[0].mode, TabMode::Design);
    app
}

/// `report-preview` - the report in the paginated print preview.
fn report_preview() -> App {
    let mut app = base_app();
    open_sample(&mut app);
    bike_report(&mut app);
    open_in_mode(
        &mut app,
        ObjectKind::Report,
        "Price list",
        TabMode::Datasheet,
    );
    assert_eq!(app.snapshot().tabs[0].mode, TabMode::Datasheet);
    app
}

/// `relationships` - the mapper over two declared relationships.
fn relationships() -> App {
    std::env::set_current_dir(repo(&[])).expect("switch to the repository root");
    let directory = repo(&["target", "doc-screenshots"]);
    std::fs::create_dir_all(&directory).expect("screenshot scratch directory");
    let copy = directory.join("bike_shop.mdb");
    std::fs::copy(repo(&["samples", "bike_shop.mdb"]), &copy).expect("copy the sample");
    let mut app = base_app();
    open_relative(&mut app, "target/doc-screenshots/bike_shop.mdb");
    for (column, related_table, related_column) in
        [("BikeId", "Bikes", "Id"), ("CustomerId", "Customers", "Id")]
    {
        app.dispatch(Command::CreateRelationship {
            relationship: Relationship {
                table: "ServiceOrders".to_owned(),
                column: column.to_owned(),
                related_table: related_table.to_owned(),
                related_column: related_column.to_owned(),
                cascade_delete: false,
                cascade_update: false,
            },
        });
    }
    app.dispatch(Command::ToggleRelationshipMapper);
    assert_eq!(
        app.snapshot()
            .database
            .as_ref()
            .expect("database open")
            .relationships
            .len(),
        2,
        "both relationships exist"
    );
    app
}

/// Every scene: name (catalogue key) and the app factory.
type Factory = fn() -> App;
const FACTORIES: &[(&str, Factory)] = &[
    ("backstage", backstage),
    ("shell", shell),
    ("table-design", table_design),
    ("query-design", query_design),
    ("sort-filter", sort_filter),
    ("form-design", form_design),
    ("form-runtime", form_runtime),
    ("report-design", report_design),
    ("report-preview", report_preview),
    ("relationships", relationships),
];

fn render(app: App) -> image::RgbaImage {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(WIDTH, HEIGHT))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        // The capture is not a widget test: the designer grids paint
        // unlabelled inputs, which the accessibility check would reject.
        .with_accessibility_check(false)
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
    Some(args.get(index + 1).map_or_else(Vec::new, |value| {
        value
            .split(',')
            .map(|name| name.trim().to_owned())
            .collect()
    }))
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
