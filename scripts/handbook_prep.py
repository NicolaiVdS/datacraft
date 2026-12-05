#!/usr/bin/env python3
"""Handbook preprocessor (M154, step 133.1).

The Markdown tree under `docs/user/` is the truth; this script builds the
single book source the typesetter consumes:

* the cover title and edition, then a `<<toc>>` marker the formatting
  script replaces with the table of contents,
* the entry page as the "About this handbook" front matter,
* five parts as the only first-level headings, each page demoted one
  level (page title becomes a chapter),
* images rewritten to the `images/` copy next to the book source (the
  tree's images are copied there too),
* link targets stripped (the DOCX cannot follow repository links) while
  the link text stays,
* fenced code untouched.

The reading order lives here (single source); the PowerShell build calls
this script. Tests: `python scripts/tests/test_handbook_prep.py`.
"""

import argparse
import re
import shutil
import sys
from pathlib import Path

TITLE = "<<title>>"
SUBTITLE = "<<subtitle>>"
TOC = "<<toc>>"
PAGE_BREAK = "<<pb:{}>>"

FRONT_MATTER = "index.md"

PARTS = [
    (
        "Getting started",
        [
            "getting-started/install.md",
            "getting-started/first-steps.md",
            "getting-started/concepts.md",
            "getting-started/glossary.md",
        ],
    ),
    (
        "Tutorials",
        [
            "tutorials/first-table.md",
            "tutorials/query-and-filter.md",
            "tutorials/form-and-report.md",
            "tutorials/import-and-export.md",
            "tutorials/convert-and-compact.md",
        ],
    ),
    (
        "How-to",
        [
            "how-to/open-a-database.md",
            "how-to/edit-rows.md",
            "how-to/sort-filter-find.md",
            "how-to/design-a-table.md",
            "how-to/build-a-query.md",
            "how-to/design-a-form.md",
            "how-to/design-a-report.md",
            "how-to/import-and-export-tables.md",
            "how-to/relationships.md",
            "how-to/compact-and-salvage.md",
            "how-to/migrate-from-access.md",
            "how-to/customize.md",
        ],
    ),
    (
        "Reference",
        [
            "reference/ui-map.md",
            "reference/keyboard-shortcuts.md",
            "reference/dialogs-and-windows.md",
            "reference/data-types.md",
            "reference/expressions-and-criteria.md",
            "reference/cli.md",
            "reference/mcp.md",
            "reference/files-and-sidecar.md",
            "reference/limitations.md",
            "reference/errors.md",
        ],
    ),
    (
        "Explanation",
        [
            "explanation/clean-room-and-access.md",
            "explanation/sidecar-vs-native.md",
            "explanation/no-vba-execution.md",
            "explanation/one-command-one-action.md",
            "explanation/safety-and-privacy.md",
            "explanation/faq.md",
        ],
    ),
]

FENCE = re.compile(r"^\s*(```|~~~)")
HEADING = re.compile(r"^(#{1,3}) (.*)$")
IMAGE = re.compile(r"!\[([^\]]*)\]\((?:[^)]*/)?images/([^)]+)\)")
LINK = re.compile(r"(?<!!)\[([^\]]+)\]\([^)]+\)")

class HandbookError(Exception):
    """A page expected by the reading order is missing."""


def _read(source: Path, page: str) -> str:
    path = source / page
    if not path.is_file():
        raise HandbookError(f"handbook page missing: {page}")
    return path.read_text(encoding="utf-8")


def _demote(text: str, levels: int = 1) -> str:
    """Every heading one level deeper, outside fenced code."""
    lines: list[str] = []
    fenced = False
    for line in text.splitlines():
        if FENCE.match(line):
            fenced = not fenced
            lines.append(line)
            continue
        if not fenced:
            match = HEADING.match(line)
            if match:
                depth = min(6, len(match.group(1)) + levels)
                line = f"{'#' * depth} {match.group(2)}"
        lines.append(line)
    return "\n".join(lines)


def _rewrite(text: str, figures: list[str] | None = None) -> str:
    text = text.replace("\u2318", "Cmd+")
    if figures is not None:

        def replace(match: re.Match[str]) -> str:
            alt, name = match.group(1), match.group(2)
            figures.append(name)
            number = len(figures)
            return (
                f"\n\n<<fig:{number}>>images/{name}\n\n"
                f"<<caption:{number}>>{alt}\n\n"
            )

        text = IMAGE.sub(replace, text)
    else:
        text = IMAGE.sub(r"![\1](images/\2)", text)
    return LINK.sub(r"\1", text)


def _front_matter(text: str) -> str:
    text = _demote(text)
    return re.sub(r"^## .*$", "## About this handbook", text, count=1, flags=re.M)


def _mark(text: str, marker: int) -> str:
    """Prefix the first heading with its unique page-break marker."""
    lines = text.splitlines()
    fenced = False
    for index, line in enumerate(lines):
        if FENCE.match(line):
            fenced = not fenced
            continue
        if fenced:
            continue
        match = HEADING.match(line)
        if match:
            lines[index] = (
                f"{match.group(1)} {PAGE_BREAK.format(marker)}{match.group(2)}"
            )
            break
    return "\n".join(lines)


def combine(source: Path, parts=None, version: str = "0.0.0") -> str:
    """The single book source for the given tree and reading order."""
    source = Path(source)
    parts = PARTS if parts is None else parts
    counter = 0

    def marker() -> int:
        nonlocal counter
        counter += 1
        return counter

    figures: list[str] = []
    blocks = [
        f"{TITLE}DataCraft user handbook",
        f"{SUBTITLE}Edition {version} - English {TOC}",
        _mark(_rewrite(_front_matter(_read(source, FRONT_MATTER)), figures), marker()),
    ]
    for part, pages in parts:
        blocks.append(_mark(f"# {part}", marker()))
        for page in pages:
            blocks.append(
                _mark(_rewrite(_demote(_read(source, page)), figures), marker())
            )
    return "\n\n".join(blocks).rstrip() + "\n"


def workspace_version(root: Path) -> str:
    text = (root / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', text)
    return match.group(1) if match else "0.0.0"


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    root = Path(__file__).resolve().parents[1]
    parser.add_argument("--source", type=Path, default=root / "docs" / "user")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--version", default=None)
    args = parser.parse_args(argv)

    version = args.version or workspace_version(root)
    try:
        book = combine(args.source, PARTS, version)
    except HandbookError as error:
        print(error, file=sys.stderr)
        return 1

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(book, encoding="utf-8")
    images = args.source / "images"
    if images.is_dir():
        shutil.copytree(images, args.out.parent / "images", dirs_exist_ok=True)
    print(f"source: {args.out} (5 parts, {sum(len(pages) for _, pages in PARTS)} pages)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
