#!/usr/bin/env python3
import importlib.util
import pathlib
import re
import unittest

HERE = pathlib.Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("ci_validated_tree", HERE / "ci_validated_tree.py")
CI = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CI)

COMMIT = {"sha": "m", "commit": {"tree": {"sha": "T"}}}
PULL = {"merged_at": "x", "merge_commit_sha": "m", "base": {"ref": "main"}, "head": {"sha": "h"}}
GREEN = [{"id": i, "name": n, "conclusion": "success"} for i, n in enumerate(sorted(CI.REQUIRED | CI.ALSO))]


class ValidatedTree(unittest.TestCase):
    def ask(self, pulls=(PULL,), tree="T", checks=GREEN):
        return CI.validated(COMMIT, pulls, lambda _: tree, lambda _: checks)

    def test_the_same_tree_with_green_checks_is_validated(self):
        self.assertEqual(self.ask(), "h")

    def test_every_doubt_runs_everything(self):
        self.assertIsNone(self.ask(pulls=[]))
        self.assertIsNone(self.ask(tree="other"))
        self.assertIsNone(self.ask(checks=[]))
        for change in ({"merged_at": None}, {"merge_commit_sha": "z"}, {"base": {"ref": "dev"}}):
            self.assertIsNone(self.ask(pulls=[{**PULL, **change}]))
        for skip in range(len(GREEN)):
            self.assertIsNone(self.ask(checks=GREEN[:skip] + GREEN[skip + 1:]))
            for conclusion in ("failure", "cancelled", "skipped", None):
                rerun = {**GREEN[skip], "id": 99, "conclusion": conclusion}
                self.assertIsNone(self.ask(checks=[rerun, *GREEN]))

    def test_the_names_are_the_workflow_s(self):
        text = (HERE.parent / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        names = set(re.findall(r"^    name: (.+)$", text, re.M))
        for name in CI.REQUIRED | CI.ALSO:
            self.assertIn(re.sub(r" \((ubuntu|macos)-latest\)$", "", name), names)


if __name__ == "__main__":
    unittest.main()
