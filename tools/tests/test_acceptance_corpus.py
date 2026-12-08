import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import acceptance_corpus as ac  # noqa: E402


class LintTests(unittest.TestCase):
    verbs = ac.api_verbs()

    def test_corpus_is_clean_and_every_expectation_is_sourced(self):
        corpus = json.loads(ac.CORPUS.read_text(encoding="utf-8"))
        self.assertEqual(ac.lint_corpus(corpus, self.verbs), [])
        self.assertGreaterEqual(len(corpus["experiments"]), 140)

    def test_vessel_used_before_new_is_rejected(self):
        problems = ac.lint_script("add v1 water 50mL\nadd v2 water 50mL\n", self.verbs)
        self.assertTrue(any("v2 is used before it is created" in p for p in problems))

    def test_created_vessel_never_used_is_rejected(self):
        problems = ac.lint_script("new crucible\nadd v1 Mg 0.01mol\nignite v1\n", self.verbs)
        self.assertTrue(any("never used" in p for p in problems))

    def test_unknown_verb_is_rejected_and_comments_are_ignored(self):
        self.assertTrue(ac.lint_script("boil v1  # no such verb\n", self.verbs))
        self.assertEqual(ac.lint_script("#@title x\nadd v1 water 5mL # v9 in a comment\n", self.verbs), [])


class GradeTests(unittest.TestCase):
    def body(self, **kw):
        vessel = {"id": 0, "temperature": 308.15, "solution": {"ph": 7.1},
                  "contents": [{"species": "AgCl", "phase": "solid", "moles": 0.001}]}
        events = [{"event": "gas_evolved", "species": "CO2", "moles": 0.004},
                  {"event": "observed", "vessel": 0, "appearance": {"words": "The liquid is blue and clear."}}]
        b = {"execution_status": "completed", "exit_status": 0,
             "observations": [{"events": events, "bench": {"vessels": [vessel]}}]}
        b.update(kw)
        return {"status": 200, "body": json.dumps(b)}

    def test_pass_and_fail(self):
        exp = {"id": "x", "expect": [
            {"type": "temperature", "vessel": 1, "value": 35.0, "tol": 0.5, "source": "s"},
            {"type": "ph", "vessel": 1, "value": 7.0, "tol": 0.3, "source": "s"},
            {"type": "species", "phase": "solid", "species": ["AgCl"], "vessel": 1, "min_mol": 9e-4, "source": "s"},
            {"type": "gas", "species": "CO2", "min_mol": 0.003, "source": "s"},
            {"type": "colour", "vessel": 1, "any": ["blue"], "source": "s"}]}
        self.assertEqual(ac.grade_one(exp, self.body())["status"], "pass")
        exp["expect"].append({"type": "colour", "vessel": 1, "any": ["red"], "source": "s"})
        self.assertEqual(ac.grade_one(exp, self.body())["status"], "fail")

    def test_refusal_is_not_a_pass(self):
        exp = {"id": "x", "expect": [{"type": "event", "event": "observed", "source": "s"}]}
        r = ac.grade_one(exp, self.body(execution_status="refused", exit_status=1))
        self.assertEqual(r["status"], "refused")


if __name__ == "__main__":
    unittest.main()
