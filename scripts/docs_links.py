#!/usr/bin/env python3
"""Documentation link and anchor checker (M152, step 132.2).

The handbook claims that its links resolve and that CI checks them
(`docs/USER-DOCS.md` §8.9); until now no check existed. This script walks
every open Markdown page, ignores fenced code and inline code spans, and
verifies that

* every relative target (file, directory or image) exists,
* every `#anchor` resolves to a heading slug of the target page,
* no target escapes the repository.

External URLs and the append-only `docs/archive/` are not checked.
Tests: `python scripts/tests/test_docs_links.py`.
"""

import argparse
import re
import sys
from pathlib import Path
from urllib.parse import unquote

EXCLUDED_DIRS = {"target", ".git", ".zcode"}
EXCLUDED_PREFIXES = ("docs/archive/",)
SCHEME = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*:")
LINK = re.compile(r"!?\[[^\]]*\]\(\s*([^)]*?)\s*\)")
HEADING = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
INLINE_CODE = re.compile(r"`[^`]*`")


def documentation_files(root: Path):
    """Every open Markdown page, in a stable order."""
    for path in sorted(root.rglob("*.md")):
        relative = path.relative_to(root).as_posix()
        if set(path.relative_to(root).parts) & EXCLUDED_DIRS:
            continue
        if relative.startswith(EXCLUDED_PREFIXES):
            continue
        yield path


def _slug(text: str) -> str:
    text = re.sub(r"<[^>]+>", "", text).strip().lower()
    text = re.sub(r"[^\w\- ]", "", text, flags=re.UNICODE)
    return text.replace(" ", "-")


def heading_slugs(text: str) -> set[str]:
    """GitHub-style slugs, numbered when a heading repeats."""
    slugs: set[str] = set()
    seen: dict[str, int] = {}
    fenced = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith(("```", "~~~")):
            fenced = not fenced
            continue
        if fenced:
            continue
        match = HEADING.match(line)
        if not match:
            continue
        base = _slug(match.group(2))
        count = seen.get(base, 0)
        seen[base] = count + 1
        slugs.add(base if count == 0 else f"{base}-{count}")
    return slugs


def _targets(text: str):
    """(line number, target) for every inline link outside code."""
    fenced = False
    for number, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if stripped.startswith(("```", "~~~")):
            fenced = not fenced
            continue
        if fenced:
            continue
        for match in LINK.finditer(INLINE_CODE.sub("", line)):
            inside = match.group(1).strip()
            if not inside:
                continue
            if inside.startswith("<"):
                target = inside[1:].split(">", 1)[0]
            else:
                target = inside.split(None, 1)[0]
            yield number, target


def _resolved(root: Path, page: Path, target: str) -> Path:
    if target.startswith("/"):
        return (root / target.lstrip("/")).resolve()
    return (page.parent / target).resolve()


def check(root: Path) -> list[str]:
    """Every finding as `path:line: target - reason`."""
    root = root.resolve()
    findings: list[str] = []
    for page in documentation_files(root):
        relative = page.relative_to(root).as_posix()
        text = page.read_text(encoding="utf-8")
        for number, target in _targets(text):
            if SCHEME.match(target):
                continue
            path_part, _, anchor = target.partition("#")
            if path_part:
                path_part = unquote(path_part.split("?", 1)[0])
                resolved = _resolved(root, page, path_part)
            else:
                resolved = page.resolve()

            if not resolved.is_relative_to(root):
                findings.append(f"{relative}:{number}: {target} - outside the repository")
                continue
            if not resolved.exists():
                findings.append(f"{relative}:{number}: {target} - missing file")
                continue
            if anchor and resolved.suffix == ".md":
                anchor = unquote(anchor)
                slugs = heading_slugs(resolved.read_text(encoding="utf-8"))
                if anchor not in slugs:
                    findings.append(f"{relative}:{number}: {target} - missing anchor")
    return findings


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parents[1],
        help="repository root (default: the parent of scripts/)",
    )
    args = parser.parse_args(argv)

    findings = check(args.root)
    for finding in findings:
        print(finding)
    if findings:
        print(f"docs links: {len(findings)} finding(s)", file=sys.stderr)
        return 1
    pages = sum(1 for _ in documentation_files(args.root.resolve()))
    print(f"docs links ok: {pages} pages")
    return 0


if __name__ == "__main__":
    sys.exit(main())
