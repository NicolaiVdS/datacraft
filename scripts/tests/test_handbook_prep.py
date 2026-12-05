"""Tests for the handbook preprocessor (M154, step 133.1)."""

import re
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import handbook_prep

PARTS = [
    ("Getting started", ["getting-started/install.md", "getting-started/first-steps.md"]),
    ("How-to", ["how-to/design-a-table.md"]),
]


def write(root: Path, relative: str, text: str) -> Path:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


def fixture(root: Path) -> None:
    write(root, "index.md", "# DataCraft user handbook\n\nIntro.\n\n## Who this is for\n")
    write(root, "getting-started/install.md", "# Install\n\n## Steps\n\nText.\n")
    write(root, "getting-started/first-steps.md", "# First steps\n\n## Before\n")
    write(
        root,
        "how-to/design-a-table.md",
        "# Design a table\n\n![The grid](images/table.png)\n\nSee [install](../getting-started/install.md).\n",
    )
    write(root, "images/table.png", "png")


class Combine(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        fixture(self.root)

    def tearDown(self):
        self.directory.cleanup()

    @staticmethod
    def clean(book: str) -> str:
        return re.sub(r"<<pb:\d+>>", "", book)

    def test_the_cover_and_contents_markers_lead_the_book(self):
        book = handbook_prep.combine(self.root, PARTS, "0.2.3")
        lines = [line for line in book.splitlines() if line.strip()]
        self.assertTrue(lines[0].startswith("<<title>>"), lines[:3])
        self.assertIn("0.2.3", lines[1])
        self.assertIn("<<toc>>", lines[1])

    def test_parts_become_the_only_first_level_headings(self):
        book = self.clean(handbook_prep.combine(self.root, PARTS, "0.2.3"))
        first_level = [line for line in book.splitlines() if line.startswith("# ")]
        self.assertEqual(
            first_level,
            ["# Getting started", "# How-to"],
            first_level,
        )

    def test_front_matter_becomes_the_about_chapter(self):
        book = self.clean(handbook_prep.combine(self.root, PARTS, "0.2.3"))
        self.assertIn("## About this handbook", book)
        self.assertIn("### Who this is for", book)

    def test_page_headings_demote_one_level(self):
        book = self.clean(handbook_prep.combine(self.root, PARTS, "0.2.3"))
        self.assertIn("## Install", book)
        self.assertIn("### Steps", book)
        self.assertIn("## First steps", book)

    def test_images_become_figure_and_caption_markers(self):
        book = handbook_prep.combine(self.root, PARTS, "0.2.3")
        self.assertIn("<<fig:1>>images/table.png", book)
        self.assertIn("<<caption:1>>The grid", book)

    def test_link_targets_are_stripped_but_the_text_stays(self):
        book = handbook_prep.combine(self.root, PARTS, "0.2.3")
        self.assertIn("See install.", book)
        self.assertNotIn("getting-started/install.md", book)

    def test_a_missing_page_names_the_file(self):
        with self.assertRaises(handbook_prep.HandbookError) as error:
            handbook_prep.combine(self.root, [("Part", ["gone.md"])], "0.2.3")
        self.assertIn("gone.md", str(error.exception))

    def test_fenced_code_is_not_demoted(self):
        write(
            self.root,
            "getting-started/install.md",
            "# Install\n\n```text\n# not a heading\n```\n",
        )
        book = handbook_prep.combine(self.root, PARTS, "0.2.3")
        self.assertIn("# not a heading", book)

    def test_the_command_glyph_becomes_plain_text(self):
        write(self.root, "getting-started/install.md", "# Install\n\n\u2318S\n")
        book = handbook_prep.combine(self.root, PARTS, "0.2.3")
        self.assertIn("Cmd+S", book)
        self.assertNotIn("\u2318", book)

    def test_every_part_and_chapter_heading_carries_a_unique_break_marker(self):
        book = handbook_prep.combine(self.root, PARTS, "0.2.3")
        markers = re.findall(r"<<pb:(\d+)>>", book)
        self.assertEqual(len(markers), len(set(markers)), markers)
        # Two parts, three pages and the front matter chapter.
        self.assertEqual(len(markers), 6, markers)
        self.assertIn("# <<pb:", book)
        self.assertIn("## <<pb:", book)
        for line in book.splitlines():
            if line.startswith("# ") or line.startswith("## "):
                self.assertIn("<<pb:", line, line)


class ShippedBook(unittest.TestCase):
    def test_the_real_tree_has_five_parts_and_thirtyeight_chapters(self):
        root = Path(__file__).resolve().parents[2] / "docs" / "user"
        book = handbook_prep.combine(root, handbook_prep.PARTS, "0.2.3")
        first_level = [line for line in book.splitlines() if line.startswith("# ")]
        self.assertEqual(len(first_level), 5, first_level)
        second_level = [line for line in book.splitlines() if line.startswith("## ")]
        self.assertEqual(len(second_level), 38, second_level[:5])
        self.assertEqual(book.count("<<fig:"), 10)


if __name__ == "__main__":
    unittest.main()
