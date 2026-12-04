//! Drift pin for the generated CLI reference page (M143).
//!
//! The page is rebuilt from the usage string and the exit-code enum; a
//! difference fails the build. The generated copy is written under
//! `target/user-reference/` for the fix.

use datacraft_cli::{Outcome, USAGE};

fn repo_path(parts: &[&str]) -> std::path::PathBuf {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    for part in parts {
        path.push(part);
    }
    path
}

fn page() -> String {
    let mut out = String::from(
        "# Command-line client\n\n\
         Generated from the CLI usage and exit-code table; do not edit by hand.\n\n\
         `datacraft-cli` is the fourth client of the command bus: it opens a database, runs one \
         command, or starts a JSON-RPC session. Successes go to stdout, failures and usage \
         errors to stderr.\n\n\
         ## Invocation\n\n```text\n",
    );
    out.push_str(USAGE);
    out.push_str(
        "\n```\n\n\
         ## Verbs\n\n\
         | Verb | What it does |\n| --- | --- |\n\
         | `open <path>` | Opens a database and prints the open events; `-p` supplies a password |\n\
         | `exec <json>` | Parses one `Command` object and dispatches it; `--db` opens a database first |\n\
         | `repl` | Starts the JSON-RPC line protocol on stdin/stdout; `--db` pre-opens a database |\n\n\
         ## Flags\n\n\
         | Flag | Effect |\n| --- | --- |\n\
         | `--json` | Prints one JSON object with `events` and `snapshot` instead of the debug event lines |\n\
         | `--db <path>` | Opens this database before `exec` or `repl` runs |\n\
         | `-p`, `--password <value>` | Supplies the database password for the open |\n\
         | `--version`, `-V` | Prints the version and exits without touching a database |\n\n\
         ## Exit codes\n\n\
         | Code | Meaning |\n| --- | --- |\n",
    );
    out.push_str(&format!(
        "| `{}` | The command ran; the bus may still have reported a refusal inside the events |\n",
        Outcome::Ok.code()
    ));
    out.push_str(&format!(
        "| `{}` | The invocation was malformed (missing path, invalid JSON, unknown verb) |\n",
        Outcome::UsageError.code()
    ));
    out.push_str(&format!(
        "| `{}` | The command reached the bus and was rejected |\n\n",
        Outcome::CommandFailed.code()
    ));
    out.push_str(
        "## JSON output\n\n\
         `--json` prints one object:\n\n\
         ```json\n{\"events\": [...], \"snapshot\": {...}}\n```\n\n\
         `events` is the ordered event list of the dispatch; `snapshot` is the post-state the \
         window would paint. A refusal is an event with a stable failure code and an English \
         reason.\n\n\
         ## Examples\n\n\
         ```text\n\
         datacraft-cli open \"C:\\samples\\bike_shop.mdb\" --json\n\
         datacraft-cli exec '{\"SetTableSort\":{\"table\":\"Bikes\",\"field\":\"Price\",\"order\":\"descending\"}}' --db bike_shop.mdb\n\
         datacraft-cli repl --db bike_shop.mdb\n\
         ```\n",
    );
    out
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

#[test]
fn the_cli_page_matches_the_usage_and_exit_codes() {
    check("cli.md", &page());
}
