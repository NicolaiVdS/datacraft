//! Salvage over the real MCP process (phase 112, step 112.3; roadmap §10).
//!
//! The path-based command needs no open session: one `dispatch` line carries
//! `SalvageDatabase`, the reply carries the report event, and the target file
//! is the same verified format the CLI and GUI produce.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use assert_fs::TempDir;
use predicates::prelude::*;
use serde_json::json;

fn bin() -> Command {
    Command::cargo_bin("datacraft-mcp").expect("the MCP binary builds")
}

fn corpus(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("damage")
        .join(name)
}

fn line(id: u32, method: &str, params: Option<serde_json::Value>) -> String {
    let value = match params {
        Some(params) => json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
        None => json!({"jsonrpc": "2.0", "id": id, "method": method}),
    };
    value.to_string() + "\n"
}

#[test]
fn dispatch_salvage_answers_the_report_without_an_open_session() {
    let path = corpus("jet4LostPages.mdb").to_string_lossy().into_owned();
    let input = [
        line(
            1,
            "dispatch",
            Some(json!({"SalvageDatabase": {"path": path, "target": null}})),
        ),
        line(2, "inspect", None),
    ]
    .concat();
    bin()
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("DatabaseSalvaged"))
        .stdout(predicate::str::contains("\"findings\""))
        .stdout(predicate::str::contains("\"page\":43"))
        .stdout(predicate::str::contains("\"database\":null"))
        .stderr(predicate::str::is_empty());
}

#[test]
fn dispatch_salvage_writes_the_rescued_copy() {
    let temp = TempDir::new().expect("temp dir");
    let target = temp.path().join("rescued.mdb");
    let source = corpus("jet4LostPages.mdb");
    let input = [line(
        1,
        "dispatch",
        Some(json!({"SalvageDatabase": {
            "path": source.to_string_lossy(),
            "target": target.to_string_lossy(),
        }})),
    )]
    .concat();
    bin()
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("DatabaseSalvaged"))
        .stdout(predicate::str::contains("\"target\""));
    assert!(target.exists(), "the rescued copy exists");
}
