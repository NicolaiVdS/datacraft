#!/usr/bin/env python3
"""Handbook format-script generator (M154, step 133.2).

WordCraft 0.20.1 does not honour a page break set on a *style* (measured);
the direct paragraph toggle works. The preprocessor therefore marks every
part and chapter heading with a unique `<<pb:N>>`, and this generator
expands the committed template (`docs/handbook/format.template.json`) into
the script the build runs: four commands per marker (find, select the
paragraph, page break before, remove the marker), in book order.

The template's `{"command": "__page_breaks__"}` placeholder is replaced
in place; a template without it, or a duplicated marker, is refused.

Tests: `python scripts/tests/test_handbook_format.py`.
"""

import argparse
import json
import re
import sys
from pathlib import Path

PLACEHOLDER = "__page_breaks__"
MARKER = re.compile(r"<<pb:(\d+)>>")


class HandbookFormatError(Exception):
    """The template or the marker set is inconsistent."""


def page_break_commands(markers) -> list[dict]:
    commands: list[dict] = []
    for marker in markers:
        text = f"<<pb:{marker}>>"
        commands.extend(
            [
                {"command": "edit.find", "params": {"text": text}},
                {"command": "select.paragraph"},
                {"command": "para.pageBreakBefore"},
                {"command": "edit.replaceAll", "params": {"text": text, "with": ""}},
            ]
        )
    return commands


def build(template: dict, book: str) -> dict:
    """The template with the page-break commands expanded in place."""
    markers = MARKER.findall(book)
    if len(markers) != len(set(markers)):
        raise HandbookFormatError("duplicate page-break markers in the book source")

    commands: list[dict] = []
    replaced = False
    for entry in template.get("commands", []):
        if entry.get("command") == PLACEHOLDER:
            replaced = True
            commands.extend(page_break_commands(markers))
        else:
            commands.append(entry)
    if not replaced:
        raise HandbookFormatError("template lacks the __page_breaks__ placeholder")

    script: dict = {"commands": commands}
    if "comment" in template:
        script["comment"] = template["comment"]
    return script


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    root = Path(__file__).resolve().parents[1]
    parser.add_argument(
        "--template",
        type=Path,
        default=root / "docs" / "handbook" / "format.template.json",
    )
    parser.add_argument("--book", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)

    template = json.loads(args.template.read_text(encoding="utf-8"))
    book = args.book.read_text(encoding="utf-8")
    try:
        script = build(template, book)
    except HandbookFormatError as error:
        print(error, file=sys.stderr)
        return 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(script, indent=2) + "\n", encoding="utf-8")
    print(f"format script: {args.out} ({len(MARKER.findall(book))} page breaks)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
