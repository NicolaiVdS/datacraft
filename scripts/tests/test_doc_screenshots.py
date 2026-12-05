"""Tests for the screenshot area selector (M153, step 131.1)."""

import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import doc_screenshots

CATALOGUE = {
    "scenes": [
        {
            "name": "shell",
            "image": "docs/user/images/shell.png",
            "areas": ["chrome", "datasheet"],
        },
        {
            "name": "form",
            "image": "docs/user/images/form.png",
            "areas": ["form"],
        },
    ],
    "areas": {
        "chrome": ["crates/datacraft-ui/src/shell.rs"],
        "datasheet": ["crates/datacraft-ui/src/datasheet/**"],
        "form": ["crates/datacraft-ui/src/form_design/**"],
    },
    "full": ["samples/**", "docs/user/images/**", "Cargo.lock"],
}


class Globs(unittest.TestCase):
    """`**` crosses directories, `*` stays inside one."""

    def test_double_star_crosses_directories(self):
        self.assertTrue(
            doc_screenshots.matches(
                "crates/datacraft-ui/src/datasheet/grid.rs",
                "crates/datacraft-ui/src/datasheet/**",
            )
        )

    def test_a_directory_glob_does_not_swallow_the_sibling_file(self):
        self.assertFalse(
            doc_screenshots.matches(
                "crates/datacraft-ui/src/datasheet.rs",
                "crates/datacraft-ui/src/datasheet/**",
            )
        )

    def test_a_single_star_stays_in_one_segment(self):
        self.assertTrue(doc_screenshots.matches("samples/bike_shop.mdb", "samples/**"))
        self.assertFalse(doc_screenshots.matches("samples/deep/x.mdb", "samples/*.mdb"))


class Affected(unittest.TestCase):
    """The CI maps changed files onto the scenes they can alter."""

    def test_a_datasheet_change_only_checks_the_shell(self):
        result = doc_screenshots.affected(
            ["crates/datacraft-ui/src/datasheet/grid.rs"], CATALOGUE
        )
        self.assertTrue(result["run"])
        self.assertFalse(result["full"])
        self.assertEqual(result["scenes"], ["shell"])

    def test_a_chrome_change_only_checks_the_shell(self):
        result = doc_screenshots.affected(
            ["crates/datacraft-ui/src/shell.rs"], CATALOGUE
        )
        self.assertEqual(result["scenes"], ["shell"])

    def test_a_form_change_only_checks_the_form_scene(self):
        result = doc_screenshots.affected(
            ["crates/datacraft-ui/src/form_design/canvas.rs"], CATALOGUE
        )
        self.assertEqual(result["scenes"], ["form"])

    def test_an_unmapped_ui_file_widens_to_every_scene(self):
        result = doc_screenshots.affected(
            ["crates/datacraft-ui/src/new_surface.rs"], CATALOGUE
        )
        self.assertTrue(result["run"])
        self.assertTrue(result["full"])
        self.assertEqual(result["scenes"], ["shell", "form"])

    def test_a_sample_change_widens_to_every_scene(self):
        result = doc_screenshots.affected(["samples/bike_shop.mdb"], CATALOGUE)
        self.assertTrue(result["full"])
        self.assertEqual(result["scenes"], ["shell", "form"])

    def test_an_image_change_widens_to_every_scene(self):
        result = doc_screenshots.affected(
            ["docs/user/images/shell.png"], CATALOGUE
        )
        self.assertTrue(result["full"])

    def test_a_docs_change_runs_nothing(self):
        result = doc_screenshots.affected(["docs/user/index.md"], CATALOGUE)
        self.assertFalse(result["run"])
        self.assertEqual(result["scenes"], [])

    def test_a_core_change_runs_nothing(self):
        result = doc_screenshots.affected(
            ["crates/datacraft-core/src/core.rs"], CATALOGUE
        )
        self.assertFalse(result["run"])

    def test_an_empty_change_list_runs_nothing(self):
        self.assertFalse(doc_screenshots.affected([], CATALOGUE)["run"])

    def test_all_forces_every_scene(self):
        result = doc_screenshots.affected([], CATALOGUE, force_all=True)
        self.assertTrue(result["run"])
        self.assertTrue(result["full"])
        self.assertEqual(result["scenes"], ["shell", "form"])


class ShippedCatalogue(unittest.TestCase):
    """The committed catalogue stays consistent with the tree."""

    def setUp(self):
        self.root = Path(__file__).resolve().parents[2]
        self.catalogue = doc_screenshots.load_catalogue(self.root)

    def test_scene_names_are_unique(self):
        names = [scene["name"] for scene in self.catalogue["scenes"]]
        self.assertEqual(len(names), len(set(names)), names)

    def test_every_image_lives_under_the_handbook_images(self):
        for scene in self.catalogue["scenes"]:
            self.assertTrue(
                scene["image"].startswith("docs/user/images/"), scene["image"]
            )

    def test_every_owning_page_exists(self):
        for scene in self.catalogue["scenes"]:
            self.assertTrue((self.root / scene["docs"]).is_file(), scene["docs"])

    def test_every_area_has_a_glob_and_every_scene_an_area(self):
        areas = self.catalogue["areas"]
        for scene in self.catalogue["scenes"]:
            self.assertTrue(scene["areas"], scene["name"])
            for area in scene["areas"]:
                self.assertIn(area, areas, scene["name"])

    def test_every_area_glob_matches_a_source_file(self):
        root = self.root / "crates/datacraft-ui/src"
        files = [
            path.relative_to(self.root).as_posix()
            for path in root.rglob("*")
            if path.is_file()
        ]
        for area, globs in self.catalogue["areas"].items():
            for glob in globs:
                self.assertTrue(
                    any(doc_screenshots.matches(path, glob) for path in files),
                    f"stale glob in area {area}: {glob}",
                )


class GithubOutput(unittest.TestCase):
    """The workflow reads key=value lines."""

    def test_the_flags_are_written(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "github-output"
            code = doc_screenshots.main(
                ["affected", "--github-output", str(output)],
                io.StringIO("crates/datacraft-ui/src/datasheet/grid.rs\n"),
                CATALOGUE,
            )
            self.assertEqual(code, 0)
            text = output.read_text(encoding="utf-8")
            self.assertIn("run=true", text)
            self.assertIn("full=false", text)
            self.assertIn("scenes=shell", text)

    def test_a_docs_only_change_reports_no_run(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "github-output"
            doc_screenshots.main(
                ["affected", "--github-output", str(output)],
                io.StringIO("docs/user/index.md\n"),
                CATALOGUE,
            )
            self.assertIn("run=false", output.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
