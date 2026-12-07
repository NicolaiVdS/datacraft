//! Report printing over the real CLI repl (phase 150, step 150.6;
//! ADR-11, item M178): the headless client gets the same rendered page
//! count and the temporary PDF path as the GUI.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::json;

fn bin() -> Command {
    Command::cargo_bin("datacraft-cli").expect("the CLI binary builds")
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("testV2000.mdb")
}

fn line(id: u32, command: serde_json::Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "dispatch", "params": command}).to_string() + "\n"
}

#[test]
fn the_repl_prints_a_report_to_its_temporary_pdf() {
    let input = [
        line(1, json!({"CreateReport": {"name": "Wire"}})),
        line(
            2,
            json!({"AddReportControl": {
                "report": "Wire",
                "control": {
                    "name": "Title",
                    "kind": {"type": "label", "value": {"text": "Wire Report"}},
                    "rect": {"x": 36.0, "y": 36.0, "width": 300.0, "height": 24.0}
                }
            }}),
        ),
        line(3, json!({"PrintReport": "Wire"})),
    ]
    .concat();
    let output = bin()
        .args(["repl", "--db", &fixture().to_string_lossy()])
        .write_stdin(input)
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("ReportPrinted"))
        .stdout(predicate::str::contains("datacraft-print-"))
        .get_output()
        .stdout
        .clone();

    // The temporary file the event named exists and is a PDF; remove it so
    // the scratch directory stays clean.
    let text = String::from_utf8_lossy(&output);
    let path = text
        .split("datacraft-print-")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .map(|name| format!("datacraft-print-{name}"))
        .expect("the event names the temporary file");
    let temp = std::env::temp_dir().join(path);
    let pdf = std::fs::read(&temp).expect("the temporary PDF exists");
    assert!(pdf.starts_with(b"%PDF-"), "a PDF header");
    assert!(
        String::from_utf8_lossy(&pdf).contains("/Count 1"),
        "one preview page"
    );
    let _ = std::fs::remove_file(&temp);
}
