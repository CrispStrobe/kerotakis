import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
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

    def test_inventory_and_reported_free_ion_are_distinct(self):
        exp = {"id": "test", "expect": [{"type": "species", "phase": "aqueous",
               "species": ["M+2"], "max_mol": 0.0001}]}
        v = {"id": 0, "contents": [{"species": "M+2", "phase": "aqueous", "moles": 0.001}],
             "solution": {"solvent_kg": 0.05, "species": [{"name": "M+2", "molality": 1e-12},
                                                         {"name": "ML", "molality": 0.02}]}}
        event = {"event": "not_yet_modeled", "cause": "model-boundary"}
        raw = self.body(observations=[{"bench": {"vessels": [v]}, "events": [event, event]}])
        result = ac.grade_one(exp, raw)
        self.assertEqual(result["status"], "fail")
        self.assertEqual(result["model_limits"], ["model-boundary"])
        amounts = result["checks"][0]["dissolved"][0]
        self.assertEqual(amounts["inventory_mol"], 0.001)
        self.assertEqual(amounts["solution_mol"], 5e-14)
        # Missing, repeated or invalid measurements never imply zero free ions.
        for rows in [[], [{"name": "M+2", "molality": -1}],
                     [{"name": "M+2", "molality": 0}] * 2]:
            v["solution"]["species"] = rows
            self.assertIsNone(ac.dissolved_amounts(v, ["M+2"])[0]["solution_mol"])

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

    def test_incomplete_or_invalid_observations_cannot_pass(self):
        exp = {"id": "x", "script": "look v1", "expect": [{"type": "event", "event": "observed"}]}
        row = json.loads(self.body()["body"])["observations"][0]
        for invalid in [None, [], [None], [row, row], [dict(row, events=[None])],
                        [dict(row, events=row["events"] + [{"event": "solver_failed"}])]]:
            with self.subTest(invalid=invalid):
                self.assertEqual(ac.grade_one(exp, self.body(observations=invalid))["status"], "refused")
        for raw in [[], {"status": 200}, {"status": 200, "body": "null"}]:
            self.assertEqual(ac.grade_one(exp, raw)["status"], "http-error")
        exp["expect"] = [{"type": "species", "species": ["AgCl"], "vessel": 2, "max_mol": 0}]
        self.assertEqual(ac.grade_one(exp, self.body())["status"], "fail")
        exp["expect"] = [{"type": "temperature", "at_command": 2, "value": 35, "tol": 1}]
        self.assertEqual(ac.grade_one(exp, self.body())["status"], "fail")


class LocalRunTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        self.out = root / "results"
        self.binary = root / "kero"
        self.binary.write_bytes(b"engine")
        self.lock = root / "Cargo.lock"
        self.lock.write_bytes(b"lock")
        self.corpus = {"experiments": [
            {"id": key, "category": "example", "title": key, "script": "look v1",
             "expect": [{"type": "event", "event": "observed", "source": "test"}]}
            for key in ("first", "second")]}
        self.first = self.out / "first.raw.json"
        row = json.dumps({"events": [{"event": "observed"}], "bench": {"vessels": []}})
        self.success = subprocess.CompletedProcess([], 0, stdout=row, stderr="")
        for patcher in (patch.object(ac, "ROOT", root),
                        patch.object(subprocess, "check_output",
                                     side_effect=lambda cmd, **kw: "abc" if "rev-parse" in cmd else b"")):
            patcher.start()
            self.addCleanup(patcher.stop)

    def simulate(self, *outputs, only=None):
        with patch.object(subprocess, "run", side_effect=outputs) as execute:
            ac.run_local(self.corpus, self.binary, self.out, only, 1)
            self.assertEqual(execute.call_count, len(outputs))

    def test_resume_preserves_first_failure_and_records_binary_and_lock(self):
        self.simulate(subprocess.CompletedProcess([], 1, stdout="", stderr="first error"), only={"first"})
        original = self.first.read_bytes()
        self.simulate(self.success)
        self.simulate()
        self.assertEqual(self.first.read_bytes(), original)
        report = ac.grade_dir(self.corpus, self.out)
        self.assertEqual((report["revision"], report["passed"], report["run"]), ("abc", 1, 2))
        self.assertIn("first error", report["results"][0]["detail"])
        self.assertEqual(report["local_source"]["binary_sha256"], hashlib.sha256(b"engine").hexdigest())
        self.assertEqual(report["local_source"]["cargo_lock_sha256"], hashlib.sha256(b"lock").hexdigest())
        with self.assertRaises(ValueError):
            ac.run(self.corpus, "unused", self.out, "unused", None, 0)

    def test_invalid_output_and_timeout_retain_diagnostics(self):
        self.simulate(subprocess.CompletedProcess([], 0, stdout="bad json", stderr="original"),
                      subprocess.TimeoutExpired([], 300, output=b"partial", stderr=b"original"))
        for case, stdout in [("first", "bad json"), ("second", "partial")]:
            raw = json.loads((self.out / f"{case}.raw.json").read_text(encoding="utf-8"))
            body = json.loads(raw["body"])
            self.assertEqual((body["stdout"], body["stderr"]), (stdout, "original"))
        self.assertEqual([r["status"] for r in ac.grade_dir(self.corpus, self.out)["results"]],
                         ["refused", "refused"])

    def test_reject_changed_inputs(self):
        self.simulate(self.success, only={"first"})
        for path in (self.lock, self.binary):
            original = path.read_bytes()
            path.write_bytes(b"changed")
            with self.assertRaises(ValueError):
                self.simulate()
            path.write_bytes(original)
        self.corpus["experiments"][0]["script"] = "look v2"
        with self.assertRaises(ValueError):
            self.simulate()
        with self.assertRaises(ValueError):
            ac.grade_dir(self.corpus, self.out)

    def test_reject_misfiled_results_and_missing_manifest(self):
        self.simulate(self.success, only={"first"})
        (self.out / "second.raw.json").write_bytes(self.first.read_bytes())
        with self.assertRaises(ValueError):
            ac.grade_dir(self.corpus, self.out)
        with self.assertRaises(ValueError):
            self.simulate()
        (self.out / "local-run.json").unlink()
        with self.assertRaises(ValueError):
            ac.grade_dir(self.corpus, self.out)
        with self.assertRaises(ValueError):
            self.simulate()

    def test_legacy_and_deployed_evidence_is_read_only_for_local_runs(self):
        self.out.mkdir()
        self.first.write_text('{"status":500}', encoding="utf-8")
        self.assertEqual(ac.grade_dir(self.corpus, self.out)["run"], 1)
        with self.assertRaises(ValueError):
            self.simulate()
        (self.out / "health.json").write_text('{"revision":"server"}', encoding="utf-8")
        self.assertEqual(ac.grade_dir(self.corpus, self.out)["revision"], "server")
        with self.assertRaises(ValueError):
            self.simulate()

    def test_invalid_selection_fails_before_writing(self):
        with self.assertRaises(ValueError):
            self.simulate(only={"missing"})
        for bad in ["../escape", "second", "SECOND"]:
            self.corpus["experiments"][0]["id"] = bad
            with self.assertRaises(ValueError):
                self.simulate()
        self.assertFalse(self.out.exists())


class FollowupTests(unittest.TestCase):
    def test_followups_are_sourced_and_separate(self):
        probes = json.loads(ac.CORPUS.with_name("classroom-probes-v1.json").read_text(encoding="utf-8"))
        originals = {x["id"]: x for x in json.loads(ac.CORPUS.read_text(encoding="utf-8"))["experiments"]}
        self.assertEqual(ac.lint_corpus(probes, ac.api_verbs()), [])
        self.assertEqual(len(probes["experiments"]), 8)
        for probe in probes["experiments"]:
            self.assertNotIn(probe["id"], originals)
            parent = originals[probe["origin"]]
            if probe["origin"] in ("e04", "c16"):
                self.assertEqual(probe["script"], parent["script"])
            else:
                self.assertNotEqual(probe["script"], parent["script"])
                for before, after in zip(parent["expect"], probe["expect"], strict=True):
                    self.assertEqual(before | {"source": ""}, after | {"source": ""})

    def test_unreported_free_ion_is_not_zero(self):
        vessel = {"id": 0, "contents": [{"species": "Pb+2", "phase": "aqueous", "moles": 0.001}]}
        body = {"observations": [{"bench": {"vessels": [vessel]}}]}
        x = {"ion": "Pb+2", "max_mol": 0.0001}
        for data in (None, {}, {"species": None}, {"species": [], "solvent_kg": 0.05}):
            vessel["solution"] = data
            self.assertFalse(ac.g_free_ion(body, x)[0])
        vessel["solution"] = {"species": [{"name": "Pb+2", "molality": 0.001}], "solvent_kg": 0.05}
        self.assertTrue(ac.g_free_ion(body, x)[0])
        self.assertFalse(ac.g_species(body, dict(x, species=["Pb+2"], phase="aqueous"))[0])

    def test_activity_check_uses_both_temperatures_and_the_measured_polarity(self):
        vessels = [{"id": i, "temperature": t, "solution": {"species": [{"name": "Cu+2", "activity": a}]}}
                   for i, t, a in [(0, 314.385, 0.07467), (1, 298.318, 0.003885)]]
        cell = dict(event="cell_voltage", standard_volts=0, volts=0.0361983, anode=1, cathode=0)
        body = {"observations": [dict(events=[cell], bench=dict(vessels=vessels))]}
        check = {"tol": 1e-5}
        self.assertTrue(ac.g_copper_cell(body, check)[0])
        cell["volts"] = 0.059
        self.assertFalse(ac.g_copper_cell(body, check)[0])
        cell.update(anode=0, cathode=1, volts=-0.0361983)
        self.assertFalse(ac.g_copper_cell(body, check)[0])


class WallProbeTests(unittest.TestCase):
    def test_sensitivity_keeps_original_observation_and_source(self):
        exp = {"id": "test", "title": "two", "script": "add v1 water 10mL\n# line\nnew tube\nadd v2 water 5mL",
               "expect": [{"at_command": 1, "source": "a"}, {"at_command": 3, "source": "b"}]}
        parent = {"experiments": [exp]}
        digest = ac._digest(parent)
        probes = ac.wall_probes(parent)
        self.assertEqual(ac._digest(parent), digest)
        self.assertEqual(probes["parent_sha256"], digest)
        child = probes["experiments"][0]
        self.assertEqual(child["id"], "test_wall")
        self.assertEqual(child["expect"], [{"at_command": 2, "source": "a"}, {"at_command": 5, "source": "b"}])
        self.assertEqual(ac.commands(child["script"])[3], "wall v2 auto")
        with self.assertRaises(ValueError):
            ac.wall_probes(probes)


    def test_energy_budget_uses_final_inventory_sign_and_keeps_wall_inside_sensible(self):
        def row(t, events):
            return {"bench": {"vessels": [{"id": 0, "temperature": t, "calibrated_wall_j_per_k": 20}]},
                    "events": events}

        dose = {"event": "energy_transferred", "vessel": 0, "delivered_j": 5000,
                "sensible_j": 3100, "heating": False}
        rows = [row(300, []), row(290, [dose, dict(dose, vessel=1)])]
        self.assertEqual(ac.energy_budget(rows), [{"command": 2, "vessel": 1, "heating": False,
                         "delivered_j": 5000, "sensible_j": 3100, "other_j": 1900,
                         "wall_j": 200, "capacity_j_per_k": 20}])
        self.assertNotIn("wall_j", ac.energy_budget(rows[1:])[0])
        self.assertEqual(ac.energy_budget([row(300, [dose, dose])]), [])
        self.assertEqual(ac.energy_budget([row(300, [dict(dose, sensible_j=None)])]), [])

    def test_probe_refuses_missing_calibration(self):
        exp = {"id": "test", "script": "wall v1 auto", "expect": [{"type": "temperature", "min": 0}]}
        body = {"execution_status": "completed", "exit_status": 0, "observations": [
                {"bench": {"vessels": [{"id": 0, "temperature": 300}]}, "events": []}]}
        report = ac.grade_one(exp, {"status": 200, "body": json.dumps(body)})
        self.assertEqual(report["status"], "refused")


if __name__ == "__main__":
    unittest.main()
