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
FIGURES = "__figures__"
MARKER = re.compile(r"<<pb:(\d+)>>")
FIGURE = re.compile(r"<<fig:(\d+)>>(\S+)")
CAPTION = re.compile(r"<<caption:(\d+)>>")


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


def figure_commands(book: str, base_dir=None) -> list[dict]:
    """One picture plus a numbered caption per figure marker, in order."""
    figures = FIGURE.findall(book)
    captions = CAPTION.findall(book)
    ids = [int(number) for number, _ in figures]
    if len(ids) != len(set(ids)):
        raise HandbookFormatError("duplicate figure markers in the book source")
    if sorted(ids) != sorted(int(number) for number in captions):
        raise HandbookFormatError("figure and caption markers do not pair")

    commands: list[dict] = []
    for number, relative in sorted(figures, key=lambda pair: int(pair[0])):
        path = relative
        if base_dir is not None:
            path = str((Path(base_dir) / relative).resolve())
        commands.extend(
            [
                {"command": "edit.find", "params": {"text": f"<<fig:{number}>>"}},
                {"command": "select.paragraph"},
                {"command": "edit.cut"},
                {
                    "command": "insert.picture",
                    "params": {"path": path, "width": 480},
                },
                {
                    "command": "edit.find",
                    "params": {"text": f"<<caption:{number}>>"},
                },
                {"command": "select.paragraph"},
                {"command": "para.style", "params": {"style": "Caption"}},
                {
                    "command": "edit.replaceAll",
                    "params": {
                        "text": f"<<caption:{number}>>",
                        "with": f"Figure {number} - ",
                    },
                },
            ]
        )
    return commands


def build(template: dict, book: str, base_dir=None) -> dict:
    """The template with the page-break and figure commands expanded."""
    markers = MARKER.findall(book)
    if len(markers) != len(set(markers)):
        raise HandbookFormatError("duplicate page-break markers in the book source")
    figures = figure_commands(book, base_dir)

    commands: list[dict] = []
    replaced_breaks = False
    replaced_figures = False
    for entry in template.get("commands", []):
        command = entry.get("command")
        if command == PLACEHOLDER:
            replaced_breaks = True
            commands.extend(page_break_commands(markers))
        elif command == FIGURES:
            replaced_figures = True
            commands.extend(figures)
        else:
            commands.append(entry)
    if not replaced_breaks:
        raise HandbookFormatError("template lacks the __page_breaks__ placeholder")
    if not replaced_figures:
        raise HandbookFormatError("template lacks the __figures__ placeholder")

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
        script = build(template, book, base_dir=args.book.parent)
    except HandbookFormatError as error:
        print(error, file=sys.stderr)
        return 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(script, indent=2) + "\n", encoding="utf-8")
    print(f"format script: {args.out} ({len(MARKER.findall(book))} page breaks)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
