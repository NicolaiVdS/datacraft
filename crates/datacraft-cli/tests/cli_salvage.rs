//! Salvage over the real CLI process (phase 112, step 112.3; roadmap §10).
//!
//! `exec` carries the path-based command: no `--db` session is needed (a
//! damaged file usually refuses the ordinary open), the JSON payload carries
//! the per-page report, and a target writes a new rescued file.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use assert_fs::TempDir;
use predicates::prelude::*;

fn bin() -> Command {
    Command::cargo_bin("datacraft-cli").expect("the CLI binary builds")
}

fn corpus(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("damage")
        .join(name)
}

#[test]
fn exec_salvage_answers_the_report_without_an_open_session() {
    let path = corpus("jet4LostPages.mdb");
    let command = format!(
        "{{\"SalvageDatabase\":{{\"path\":{:?},\"target\":null}}}}",
        path.to_str().expect("utf-8 path")
    );
    bin()
        .args(["exec", &command, "--json"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\"DatabaseSalvaged\""))
        .stdout(predicate::str::contains("\"findings\":"))
        .stdout(predicate::str::contains("\"page\":43"))
        .stdout(predicate::str::contains("\"tables\":"))
        .stdout(predicate::str::contains("\"recovered_rows\":"));
}

#[test]
fn exec_salvage_writes_the_rescued_copy() {
    let temp = TempDir::new().expect("temp dir");
    let target = temp.path().join("rescued.mdb");
    let source = corpus("aceLostCatalogEntry.accdb");
    let command = format!(
        "{{\"SalvageDatabase\":{{\"path\":{:?},\"target\":{:?}}}}}",
        source.to_str().expect("utf-8 path"),
        target.to_str().expect("utf-8 path")
    );
    bin()
        .args(["exec", &command, "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"target\""));
    assert!(target.exists(), "the rescued copy exists");
}

#[test]
fn exec_salvage_refuses_an_unknown_file_precisely() {
    let temp = TempDir::new().expect("temp dir");
    let source = temp.path().join("notes.txt");
    std::fs::write(&source, b"not a database").expect("write scratch");
    let command = format!(
        "{{\"SalvageDatabase\":{{\"path\":{:?},\"target\":null}}}}",
        source.to_str().expect("utf-8 path")
    );
    bin()
        .args(["exec", &command, "--json"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("\"DatabaseSalvaged\"").not())
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\"Failed\""));
}
