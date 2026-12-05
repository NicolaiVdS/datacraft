#!/usr/bin/env python3
"""Change-class selector for CI (M152, step 132.1).

Classifies the files changed by a push or pull request into **docs** (the
handbook and the project documentation) and **code** (everything else).
The heavy Rust jobs run for code; documentation pushes run the docs gate
only.

The selector is deliberately fail-safe:

* an empty change list is a code change (a rerun or a broken diff must
  never turn the code gates off),
* every path outside the documented allowlist is code,
* only the documentation tree, root-level Markdown, the licence files and
  an asset README count as documentation.

Reads the changed paths from stdin (one per line). `--github-output FILE`
writes the three flags as `key=value` lines for `$GITHUB_OUTPUT`; without
it the result is printed as JSON. `--explain` prints each path with its
class to stderr for the CI log.

Tests: `python scripts/tests/test_ci_scope.py`.
"""

import argparse
import json
import sys

DOCS_PREFIX = "docs/"
ASSET_README = "/README.md"
LICENSE_FILES = {"LICENSE", "NOTICE"}
LICENSE_PREFIX = "LICENSE-"


def _normalize(path: str) -> str:
    """One comparison form: no surrounding space, forward slashes, no `./`."""
    path = path.strip().replace("\\", "/")
    while path.startswith("./"):
        path = path[2:]
    return path


def classify(path: str) -> str:
    """`"docs"` or `"code"` for one repository-relative path."""
    path = _normalize(path)
    if path.startswith(DOCS_PREFIX):
        return "docs"
    if "/" not in path and path.endswith(".md"):
        return "docs"
    if path in LICENSE_FILES or path.startswith(LICENSE_PREFIX):
        return "docs"
    if path.startswith("assets/") and path.endswith(ASSET_README):
        return "docs"
    return "code"


def summarize(paths) -> dict:
    """The three flags the workflow gates on."""
    files = [normalized for normalized in map(_normalize, paths) if normalized]
    if not files:
        return {"has_code": True, "docs_changed": False, "docs_only": False}
    kinds = [classify(path) for path in files]
    has_code = "code" in kinds
    return {
        "has_code": has_code,
        "docs_changed": "docs" in kinds,
        "docs_only": not has_code,
    }


def main(argv=None, stdin=None) -> int:
    """Reads the changed paths, writes the flags, returns the exit code."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--github-output",
        metavar="FILE",
        help="write key=value lines for $GITHUB_OUTPUT instead of JSON",
    )
    parser.add_argument(
        "--explain",
        action="store_true",
        help="print every path with its change class to stderr",
    )
    args = parser.parse_args(argv)

    source = stdin if stdin is not None else sys.stdin
    lines = source.read().splitlines()
    result = summarize(lines)

    if args.explain:
        for line in lines:
            path = _normalize(line)
            if path:
                print(f"{classify(path):4} {path}", file=sys.stderr)

    if args.github_output:
        with open(args.github_output, "w", encoding="utf-8") as handle:
            for key, value in result.items():
                handle.write(f"{key}={'true' if value else 'false'}\n")
    else:
        print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
