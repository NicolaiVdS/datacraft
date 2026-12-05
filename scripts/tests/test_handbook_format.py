"""Tests for the handbook format-script generator (M154, step 133.2)."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import handbook_format

TEMPLATE = {
    "commands": [
        {"command": "styles.modify", "params": {"style": "Heading1"}},
        {"command": "__page_breaks__"},
        {"command": "__figures__"},
        {"command": "references.toc", "params": {"levels": 2}},
    ]
}


class Build(unittest.TestCase):
    def test_every_marker_becomes_a_page_break_on_its_paragraph(self):
        script = handbook_format.build(TEMPLATE, "## <<pb:1>>One\n\n# <<pb:2>>Two\n")
        commands = script["commands"]
        self.assertEqual(commands[0]["command"], "styles.modify")
        self.assertEqual(
            [entry["command"] for entry in commands[1:9]],
            [
                "edit.find",
                "select.paragraph",
                "para.pageBreakBefore",
                "edit.replaceAll",
                "edit.find",
                "select.paragraph",
                "para.pageBreakBefore",
                "edit.replaceAll",
            ],
        )
        self.assertEqual(commands[1]["params"]["text"], "<<pb:1>>")
        self.assertEqual(commands[5]["params"]["text"], "<<pb:2>>")
        self.assertEqual(commands[-1]["command"], "references.toc")

    def test_the_placeholder_is_removed(self):
        script = handbook_format.build(TEMPLATE, "## <<pb:1>>One\n")
        commands = [entry["command"] for entry in script["commands"]]
        self.assertNotIn("__page_breaks__", commands)
        self.assertNotIn("__figures__", commands)

    def test_a_figure_becomes_a_picture_and_a_numbered_caption(self):
        script = handbook_format.build(
            TEMPLATE,
            "## <<pb:1>>One\n\n<<fig:1>>images/shell.png\n\n<<caption:1>>The shell\n",
        )
        commands = script["commands"]
        picture = [entry for entry in commands if entry["command"] == "insert.picture"]
        self.assertTrue(
            picture[0]["params"]["path"].endswith("images/shell.png"),
            picture[0]["params"]["path"],
        )
        self.assertEqual(picture[0]["params"]["width"], 480)
        caption = [
            entry
            for entry in commands
            if entry["command"] == "para.style"
            and entry.get("params", {}).get("style") == "Caption"
        ]
        self.assertEqual(len(caption), 1, commands)
        number = [
            entry
            for entry in commands
            if entry["command"] == "edit.replaceAll"
            and entry["params"]["text"] == "<<caption:1>>"
        ]
        self.assertEqual(number[0]["params"]["with"], "Figure 1 - ")

    def test_a_figure_without_its_caption_is_refused(self):
        with self.assertRaises(handbook_format.HandbookFormatError):
            handbook_format.build(TEMPLATE, "<<fig:1>>images/x.png\n")

    def test_a_duplicate_marker_is_refused(self):
        with self.assertRaises(handbook_format.HandbookFormatError):
            handbook_format.build(TEMPLATE, "## <<pb:1>>A\n\n## <<pb:1>>B\n")

    def test_a_book_without_markers_still_builds(self):
        script = handbook_format.build(TEMPLATE, "# Plain\n")
        self.assertEqual(
            [entry["command"] for entry in script["commands"]],
            ["styles.modify", "references.toc"],
        )

    def test_a_template_without_the_placeholder_is_refused(self):
        with self.assertRaises(handbook_format.HandbookFormatError):
            handbook_format.build({"commands": []}, "## <<pb:1>>A\n")


if __name__ == "__main__":
    unittest.main()
