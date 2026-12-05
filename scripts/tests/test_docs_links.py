"""Tests for the documentation link checker (M152, step 132.2)."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import docs_links


def write(root: Path, relative: str, text: str) -> Path:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


class RelativeLinks(unittest.TestCase):
    """Files and anchors inside the documentation tree."""

    def test_a_valid_relative_link_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "See [b](b.md).\n")
            write(root, "docs/b.md", "# B\n")
            self.assertEqual(docs_links.check(root), [])

    def test_a_missing_file_is_reported_with_its_line(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "line one\nSee [gone](gone.md).\n")
            findings = docs_links.check(root)
            self.assertEqual(len(findings), 1, findings)
            self.assertIn("docs/a.md:2", findings[0])
            self.assertIn("gone.md", findings[0])

    def test_an_existing_anchor_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "[jump](b.md#the-second-part)\n")
            write(root, "docs/b.md", "# The second part\n")
            self.assertEqual(docs_links.check(root), [])

    def test_a_missing_anchor_is_reported(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "[jump](b.md#nowhere)\n")
            write(root, "docs/b.md", "# Elsewhere\n")
            findings = docs_links.check(root)
            self.assertEqual(len(findings), 1, findings)
            self.assertIn("nowhere", findings[0])

    def test_duplicate_headings_get_numbered_anchors(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "[second](b.md#setup-1)\n")
            write(root, "docs/b.md", "## Setup\n\ntext\n\n## Setup\n")
            self.assertEqual(docs_links.check(root), [])

    def test_a_directory_link_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "[crates](../crates)\n")
            (root / "crates").mkdir()
            self.assertEqual(docs_links.check(root), [])

    def test_a_repository_root_link_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "[readme](/README.md)\n")
            write(root, "README.md", "# Readme\n")
            self.assertEqual(docs_links.check(root), [])


class IgnoredTargets(unittest.TestCase):
    """Targets that are not repository files."""

    def test_external_urls_are_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "README.md", "[upstream](https://example.com/x)\n")
            self.assertEqual(docs_links.check(root), [])

    def test_a_link_inside_a_fenced_block_is_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "```\n[not a link](gone.md)\n```\n")
            self.assertEqual(docs_links.check(root), [])

    def test_a_link_inside_inline_code_is_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "The pattern `[x](gone.md)` is shown.\n")
            self.assertEqual(docs_links.check(root), [])

    def test_archives_are_not_scanned(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/archive/x.md", "[old](gone.md)\n")
            self.assertEqual(docs_links.check(root), [])


class Images(unittest.TestCase):
    """Image targets must exist as files."""

    def test_an_existing_image_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "![shell](images/shell.png)\n")
            write(root, "docs/images/shell.png", "png")
            self.assertEqual(docs_links.check(root), [])

    def test_a_missing_image_is_reported(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, "docs/a.md", "![shell](images/shell.png)\n")
            findings = docs_links.check(root)
            self.assertEqual(len(findings), 1, findings)
            self.assertIn("shell.png", findings[0])


if __name__ == "__main__":
    unittest.main()
