# Command-line client

Generated from the CLI usage and exit-code table; do not edit by hand.

`datacraft-cli` is the fourth client of the command bus: it opens a database, runs one command, or starts a JSON-RPC session. Successes go to stdout, failures and usage errors to stderr.

## Invocation

```text
usage: datacraft-cli (open <path> | exec <json> | repl) [--json] [--db <path>] [-p <password>]
```

## Verbs

| Verb | What it does |
| --- | --- |
| `open <path>` | Opens a database and prints the open events; `-p` supplies a password |
| `exec <json>` | Parses one `Command` object and dispatches it; `--db` opens a database first |
| `repl` | Starts the JSON-RPC line protocol on stdin/stdout; `--db` pre-opens a database |

## Flags

| Flag | Effect |
| --- | --- |
| `--json` | Prints one JSON object with `events` and `snapshot` instead of the debug event lines |
| `--db <path>` | Opens this database before `exec` or `repl` runs |
| `-p`, `--password <value>` | Supplies the database password for the open |
| `--version`, `-V` | Prints the version and exits without touching a database |

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | The command ran without a refusal |
| `1` | The invocation was malformed (missing path, invalid JSON, unknown verb) |
| `2` | The command reached the bus and was rejected |

## JSON output

`--json` prints one object:

```json
{"events": [...], "snapshot": {...}}
```

`events` is the ordered event list of the dispatch; `snapshot` is the post-state the window would paint. A refusal is an event with a stable failure code and an English reason.

## Examples

```text
datacraft-cli open "C:\samples\bike_shop.mdb" --json
datacraft-cli exec '{"SetTableSort":{"table":"Bikes","field":"Price","order":"descending"}}' --db bike_shop.mdb
datacraft-cli repl --db bike_shop.mdb
```
