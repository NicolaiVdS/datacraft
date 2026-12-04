//! Drift pin for the generated MCP reference page (M143).
//!
//! The method table is rebuilt from the transport's advertised set; a
//! difference fails the build.

use datacraft_core::transport::METHODS;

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
        "# MCP endpoint\n\n\
         Generated from the transport method set; do not edit by hand.\n\n\
         `datacraft-mcp` is a stdio JSON-RPC 2.0 endpoint. An agent spawns the process and \
         writes one request per line; the answer carries the same events and snapshot the \
         desktop window paints.\n\n\
         ## Transport\n\n\
         - One JSON object per line, both directions.\n\
         - `jsonrpc` must be `\"2.0\"`, and `method` and `id` are required.\n\
         - An unknown method answers error `-32601`; malformed params answer `-32602`.\n\n\
         ## Methods\n\n\
         | Method | Params | Result |\n| --- | --- | --- |\n",
    );
    for (method, params, result) in METHODS {
        out.push_str(&format!("| `{method}` | {params} | {result} |\n"));
    }
    out.push_str(
        "\n## Dispatch\n\n\
         `dispatch` takes one `Command` object as `params`, runs it on the bus and answers the \
         ordered `events` plus the post-state `snapshot`. The command vocabulary is the same one \
         the window and the CLI use; [the CLI page](cli.md) shows the shape.\n\n\
         ## One full example\n\n\
         ```json\n\
         {\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"version\"}\n\
         {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"name\":\"datacraft\",\"version\":\"<version>\"}}\n\
         ```\n\n\
         A dispatch request carries the command object:\n\n\
         ```json\n\
         {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"dispatch\",\"params\":{\"SetTableSort\":{\"table\":\"Bikes\",\"field\":\"Price\",\"order\":\"descending\"}}}\n\
         ```\n\n\
         The reply's `result.events` is the ordered event list and `result.snapshot` is the state \
         after the command; a refusal is a failed event with a stable code and an English reason.\n",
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
        committed,
        generated,
        "drift in {} — copy target/user-reference/{name} into docs/user/reference/{name}",
        path.display()
    );
}

#[test]
fn the_mcp_page_matches_the_method_set() {
    check("mcp.md", &page());
}
