# MCP endpoint

Generated from the transport method set; do not edit by hand.

`datacraft-mcp` is a stdio JSON-RPC 2.0 endpoint. An agent spawns the process and writes one request per line; the answer carries the same events and snapshot the desktop window paints.

## Transport

- One JSON object per line, both directions.
- `jsonrpc` must be `"2.0"`, and `method` and `id` are required.
- An unknown method answers error `-32601`; malformed params answer `-32602`.

## Methods

| Method | Params | Result |
| --- | --- | --- |
| `dispatch` | one `Command` object | `{events, snapshot}` |
| `inspect` | none | the `inspect` snapshot |
| `version` | none | `{name, version}` |

## Dispatch

`dispatch` takes one `Command` object as `params`, runs it on the bus and answers the ordered `events` plus the post-state `snapshot`. The command vocabulary is the same one the window and the CLI use; [the CLI page](cli.md) shows the shape.

## One full example

```json
{"jsonrpc":"2.0","id":1,"method":"version"}
{"jsonrpc":"2.0","id":1,"result":{"name":"datacraft","version":"<version>"}}
```

A dispatch request carries the command object:

```json
{"jsonrpc":"2.0","id":2,"method":"dispatch","params":{"SetTableSort":{"table":"Bikes","field":"Price","order":"descending"}}}
```

The reply's `result.events` is the ordered event list and `result.snapshot` is the state after the command; a refusal is a failed event with a stable code and an English reason.
