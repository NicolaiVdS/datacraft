//! Conversion and template-format over the real MCP process (phase 109,
//! step 109.3): the endpoint reaches the new command vocabulary and the
//! agents read the machine-readable events — same vocabulary, wire
//! parity with GUI and CLI.

use std::path::{Path, PathBuf};

use assert_cmd::Command as CliCommand;
use datacraft_core::command::Command;
use datacraft_core::port::DatabaseFormat;
use predicates::prelude::*;
use serde_json::json;

fn bin() -> CliCommand {
    CliCommand::cargo_bin("datacraft-mcp").expect("the MCP binary builds")
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("testV2000.mdb")
}

fn dispatch(id: u32, command: Command) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "dispatch",
        "params": serde_json::to_value(command).expect("command json"),
    })
    .to_string()
        + "\n"
}

#[test]
fn the_endpoint_converts_a_jet_source_and_opens_the_target() {
    let temp = assert_fs::TempDir::new().expect("temp dir");
    let source = temp.path().join("shop.mdb");
    std::fs::copy(fixture(), &source).expect("copy the fixture");
    let target = temp.path().join("shop.sqlite");
    let input = [
        dispatch(
            1,
            Command::OpenDatabase {
                path: source.clone(),
                password: None,
                source: None,
            },
        ),
        dispatch(
            2,
            Command::ConvertDatabase {
                path: target.clone(),
                format: DatabaseFormat::Sqlite,
            },
        ),
        dispatch(3, Command::CloseDatabase),
        dispatch(
            4,
            Command::OpenDatabase {
                path: target.clone(),
                password: None,
                source: None,
            },
        ),
        json!({"jsonrpc": "2.0", "id": 5, "method": "inspect"}).to_string() + "\n",
    ]
    .concat();

    bin()
        .write_stdin(input.as_bytes())
        .assert()
        .success()
        .stdout(predicate::str::contains("DatabaseConverted"))
        // The reopened target reports the SQLite family and driver.
        .stdout(predicate::str::contains("\"format\":\"sqlite\""))
        .stdout(predicate::str::contains("\"driver\":\"sqlite\""));
}

#[test]
fn the_endpoint_materializes_a_template_into_sqlite() {
    let temp = assert_fs::TempDir::new().expect("temp dir");
    let target = temp.path().join("contacts.sqlite");
    let input = [
        dispatch(
            1,
            Command::CreateDatabaseFromTemplate {
                path: target.clone(),
                template: "contacts".into(),
                format: Some(DatabaseFormat::Sqlite),
            },
        ),
        dispatch(
            2,
            Command::OpenDatabase {
                path: target.clone(),
                password: None,
                source: None,
            },
        ),
        json!({"jsonrpc": "2.0", "id": 3, "method": "inspect"}).to_string() + "\n",
    ]
    .concat();

    bin()
        .write_stdin(input.as_bytes())
        .assert()
        .success()
        .stdout(predicate::str::contains("DatabaseCreated"))
        .stdout(predicate::str::contains("Contacts"));
}
