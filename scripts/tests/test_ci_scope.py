"""Tests for the CI change-class selector (M152, step 132.1).

The selector decides whether a push or pull request may skip the heavy
Rust jobs and run the documentation gate only. Every case that is not
provably documentation must fall back to the full run.
"""

import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import ci_scope


class Classification(unittest.TestCase):
    """Single paths map to exactly one of the two change classes."""

    def test_the_documentation_tree_is_docs(self):
        for path in [
            "docs/PLAYBOOK.md",
            "docs/user/getting-started/first-steps.md",
            "docs/user/images/shell.png",
            "docs/archive/BACKLOG_ARCHIVE.p130.md",
        ]:
            self.assertEqual(ci_scope.classify(path), "docs", path)

    def test_root_markdown_and_the_licence_files_are_docs(self):
        for path in [
            "README.md",
            "CHANGELOG.md",
            "CONTRIBUTING.md",
            "LICENSE",
            "LICENSE-APACHE",
            "NOTICE",
        ]:
            self.assertEqual(ci_scope.classify(path), "docs", path)

    def test_an_asset_readme_is_docs(self):
        self.assertEqual(ci_scope.classify("assets/app-icon/README.md"), "docs")

    def test_windows_separators_are_normalized(self):
        self.assertEqual(ci_scope.classify("docs\\PLAYBOOK.md"), "docs")

    def test_everything_else_is_code(self):
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            ".github/workflows/ci.yml",
            "crates/datacraft-ui/src/app.rs",
            "scripts/ci_scope.py",
            "samples/bike_shop.mdb",
            "fixtures/testV2000.mdb",
            "assets/fonts/Inter-Regular.ttf",
            "NOTICE.txt",
            "docs",
        ]:
            self.assertEqual(ci_scope.classify(path), "code", path)


class Summary(unittest.TestCase):
    """The aggregate drives the CI gates."""

    def test_an_empty_change_list_stays_fail_safe(self):
        result = ci_scope.summarize([])
        self.assertTrue(result["has_code"])
        self.assertFalse(result["docs_only"])
        self.assertFalse(result["docs_changed"])

    def test_a_docs_only_push_turns_the_code_gates_off(self):
        result = ci_scope.summarize(["docs/PLAYBOOK.md", "README.md"])
        self.assertFalse(result["has_code"])
        self.assertTrue(result["docs_only"])
        self.assertTrue(result["docs_changed"])

    def test_a_code_change_keeps_the_full_run(self):
        result = ci_scope.summarize(["crates/datacraft-ui/src/app.rs"])
        self.assertTrue(result["has_code"])
        self.assertFalse(result["docs_only"])
        self.assertFalse(result["docs_changed"])

    def test_a_mixed_push_is_a_code_push_but_marks_docs_changed(self):
        result = ci_scope.summarize(
            ["crates/datacraft-core/src/core.rs", "docs/PLAYBOOK.md"]
        )
        self.assertTrue(result["has_code"])
        self.assertFalse(result["docs_only"])
        self.assertTrue(result["docs_changed"])

    def test_blank_lines_are_ignored(self):
        result = ci_scope.summarize(["", "docs/PLAYBOOK.md", "  "])
        self.assertTrue(result["docs_only"])


class GithubOutput(unittest.TestCase):
    """The CI step reads key=value lines from the output file."""

    def test_the_three_flags_are_written(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "github-output"
            code = ci_scope.main(
                ["ci-scope", "--github-output", str(output)],
                io.StringIO("docs/PLAYBOOK.md\n"),
            )
            self.assertEqual(code, 0)
            text = output.read_text(encoding="utf-8")
            self.assertIn("has_code=false", text)
            self.assertIn("docs_only=true", text)
            self.assertIn("docs_changed=true", text)

    def test_an_unknown_path_widens_to_the_full_run(self):
        result = ci_scope.summarize(["something/unexpected.bin"])
        self.assertTrue(result["has_code"])
        self.assertFalse(result["docs_only"])


if __name__ == "__main__":
    unittest.main()
