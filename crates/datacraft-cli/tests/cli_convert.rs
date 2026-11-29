//! Conversion and template-format over the real CLI process (phase 109,
//! step 109.3): the binary reaches the new command vocabulary, reports
//! the events, and the machine-readable refusal codes surface on the
//! wire — same vocabulary, fourth client.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use assert_fs::TempDir;
use predicates::prelude::*;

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

/// A private copy of the pinned fixture (fixtures are immutable evidence).
fn scratch_copy() -> (TempDir, PathBuf) {
    let temp = TempDir::new().expect("temp dir");
    let path = temp.path().join("shop.mdb");
    std::fs::copy(fixture(), &path).expect("copy the fixture");
    (temp, path)
}

#[test]
fn converting_a_jet_source_over_the_cli_writes_a_sqlite_file() {
    let (temp, source) = scratch_copy();
    let target = temp.path().join("shop.sqlite");
    bin()
        .args([
            "exec",
            &format!(
                "{{\"ConvertDatabase\":{{\"path\":{},\"format\":\"sqlite\"}}}}",
                serde_json::to_string(target.to_str().expect("utf-8")).expect("json")
            ),
            "--db",
            source.to_str().expect("utf-8"),
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("DatabaseConverted"))
        .stdout(predicate::str::contains("\"sqlite\""))
        .stderr(predicate::str::is_empty());

    // The converted file reopens as a full SQLite database.
    bin()
        .args(["open", target.to_str().expect("utf-8"), "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"sqlite\""))
        .stdout(predicate::str::contains("\"sqlite\""));
}

#[test]
fn the_refusal_matrix_answers_machine_readable_codes() {
    let (temp, source) = scratch_copy();
    // Same-format target: the Save-as hint.
    bin()
        .args([
            "exec",
            &format!(
                "{{\"ConvertDatabase\":{{\"path\":{},\"format\":\"jet4\"}}}}",
                serde_json::to_string(temp.path().join("same.mdb").to_str().expect("utf-8"))
                    .expect("json")
            ),
            "--db",
            source.to_str().expect("utf-8"),
            "--json",
        ])
        .assert()
        .failure()
        .stdout(predicate::str::contains("\"invalid_input\""))
        .stdout(predicate::str::contains("save a copy"));
    // An existing target refuses before any storage work.
    let existing = temp.path().join("existing.sqlite");
    std::fs::write(&existing, b"stale").expect("the existing target exists");
    bin()
        .args([
            "exec",
            &format!(
                "{{\"ConvertDatabase\":{{\"path\":{},\"format\":\"sqlite\"}}}}",
                serde_json::to_string(existing.to_str().expect("utf-8")).expect("json")
            ),
            "--db",
            source.to_str().expect("utf-8"),
            "--json",
        ])
        .assert()
        .failure()
        .stdout(predicate::str::contains("\"invalid_input\""))
        .stdout(predicate::str::contains("already exists"));
}

#[test]
fn a_template_materializes_into_sqlite_over_the_cli() {
    let temp = TempDir::new().expect("temp dir");
    let target = temp.path().join("contacts.sqlite");
    bin()
        .args([
            "exec",
            &format!(
                "{{\"CreateDatabaseFromTemplate\":{{\"path\":{},\"template\":\"contacts\",\
                 \"format\":\"sqlite\"}}}}",
                serde_json::to_string(target.to_str().expect("utf-8")).expect("json")
            ),
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("DatabaseCreated"))
        .stdout(predicate::str::contains("\"sqlite\""))
        .stderr(predicate::str::is_empty());

    bin()
        .args(["open", target.to_str().expect("utf-8"), "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\":\"Contacts\""));
}
