#!/usr/bin/env python3
"""Screenshot area selector for the handbook (M153, step 131.1).

`crates/datacraft-ui/doc-screenshots.json` maps every scene to the UI
areas it shows and to the globs that define those areas. This selector
turns the changed files of a pull request into the scenes worth
re-rendering:

* a change inside a known area selects the scenes that show it,
* any other file under `crates/datacraft-ui/src/` selects **every**
  scene (fail-safe: a new module is never silently ignored),
* the catalogue's `full` globs (samples, fonts, lockfile, the capture
  itself, the images) select every scene,
* everything else (docs, core, storage) selects nothing.

`--all` forces every scene; the screenshots workflow uses it on `main`
pushes, on dispatch and when the diff cannot be computed.

Input: changed paths on stdin, one per line.
Output: `run=true|false` and `scenes=<comma list>` (for `$GITHUB_OUTPUT`),
or JSON without `--github-output`.
Tests: `python scripts/tests/test_doc_screenshots.py`.
"""

import argparse
import json
import re
import sys
from pathlib import Path

CATALOGUE = Path("crates/datacraft-ui/doc-screenshots.json")
UI_SOURCE = "crates/datacraft-ui/src/"


def _normalize(path: str) -> str:
    path = path.strip().replace("\\", "/")
    while path.startswith("./"):
        path = path[2:]
    return path


def _regex(pattern: str) -> re.Pattern[str]:
    out: list[str] = []
    index = 0
    while index < len(pattern):
        char = pattern[index]
        if char == "*":
            if pattern[index : index + 2] == "**":
                out.append(".*")
                index += 2
                continue
            out.append("[^/]*")
        elif char == "?":
            out.append("[^/]")
        else:
            out.append(re.escape(char))
        index += 1
    return re.compile("^" + "".join(out) + "$")


def matches(path: str, pattern: str) -> bool:
    """`**` crosses directory separators, `*` and `?` stay inside one."""
    return _regex(pattern).match(_normalize(path)) is not None


def load_catalogue(root: Path) -> dict:
    return json.loads((root / CATALOGUE).read_text(encoding="utf-8"))


def affected(changed, catalogue: dict, force_all: bool = False) -> dict:
    """The scenes a change set can alter, plus the full-run flags."""
    names = [scene["name"] for scene in catalogue["scenes"]]
    paths = [path for path in map(_normalize, changed) if path]

    if force_all:
        return {"run": True, "full": True, "scenes": names}
    if any(matches(path, glob) for path in paths for glob in catalogue.get("full", [])):
        return {"run": True, "full": True, "scenes": names}

    areas = catalogue["areas"]
    selected: set[str] = set()
    widen = False
    for path in paths:
        hits = [
            area
            for area, globs in areas.items()
            if any(matches(path, glob) for glob in globs)
        ]
        if hits:
            for scene in catalogue["scenes"]:
                if set(scene["areas"]) & set(hits):
                    selected.add(scene["name"])
        elif path.startswith(UI_SOURCE):
            widen = True

    if widen:
        return {"run": True, "full": True, "scenes": names}
    if not selected:
        return {"run": False, "full": False, "scenes": []}
    return {
        "run": True,
        "full": False,
        "scenes": [name for name in names if name in selected],
    }


def main(argv=None, stdin=None, catalogue=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["affected", "list"], nargs="?", default="affected")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--github-output", metavar="FILE")
    parser.add_argument("--all", action="store_true", help="force every scene")
    args = parser.parse_args(argv)

    loaded = catalogue if catalogue is not None else load_catalogue(args.root)
    if args.mode == "list":
        print("\n".join(scene["name"] for scene in loaded["scenes"]))
        return 0

    source = stdin if stdin is not None else sys.stdin
    result = affected(source.read().splitlines(), loaded, force_all=args.all)

    if args.github_output:
        with open(args.github_output, "w", encoding="utf-8") as handle:
            handle.write(f"run={'true' if result['run'] else 'false'}\n")
            handle.write(f"full={'true' if result['full'] else 'false'}\n")
            handle.write(f"scenes={','.join(result['scenes'])}\n")
    else:
        print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
