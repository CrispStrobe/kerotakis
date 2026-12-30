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

    def test_bad_selectors_and_ambiguous_snapshots_fail_closed(self):
        check = dict(type="temperature", value=35, tol=1)
        for key in ("at_command", "vessel"):
            for bad in [True, 1.0, 0, -1, None, 2]:
                result = ac.grade_one(dict(id="test", expect=[dict(check, **{key: bad})]), self.body())
                self.assertNotEqual(result["status"], "pass", (key, bad))
        for ids in [[0, 0], [False], [-1], [1.0], [None]]:
            vessels = [dict(id=i, temperature=308.15) for i in ids]
            raw = self.body(observations=[dict(bench=dict(vessels=vessels), events=[])])
            self.assertEqual(ac.grade_one(dict(id="test", expect=[check]), raw)["status"], "refused")

    def test_sparse_snapshots_and_event_windows(self):
        vessel = dict(id=0, contents=[dict(species="G", phase="gas", moles=1.0)], temperature=308.15)
        other = dict(id=1, contents=[dict(species="G", phase="gas", moles=3.0)])
        gas = dict(event="gas_evolved", vessel=0, species="G", moles=2.0)
        rows = [dict(events=[gas], bench=dict(vessels=[vessel])),
                dict(events=[dict(gas, vessel=1)], bench=dict(vessels=[other])),
                dict(events=[gas, dict(event="cell_voltage", volts=1.2),
                             dict(event="flame_test", colour="red"),
                             dict(event="titrated", endpoint_reached=True, total_volume=0.005)],
                     bench=dict(vessels=[dict(vessel, contents=[], temperature=311.15)]))]
        def grade(**check):
            exp = dict(id="test", expect=[dict(at_command=2, **check)])
            return ac.grade_one(exp, self.body(observations=rows))["status"]

        self.assertEqual(grade(type="temperature", value=35, tol=0.1), "pass")
        self.assertEqual(grade(type="gas", species="G", vessel=1, min_mol=3, max_mol=3), "pass")
        self.assertEqual(grade(type="gas", species="G", min_mol=8, max_mol=8), "pass")
        self.assertEqual(grade(type="event", vessel=2, event="gas_evolved"), "pass")
        self.assertEqual(grade(type="event", event="cell_voltage"), "fail")
        self.assertEqual(grade(type="voltage", value=1.2, tol=0.01), "fail")
        self.assertEqual(grade(type="flame_colour", any=["red"]), "fail")
        self.assertEqual(grade(type="titration_volume_ml", value=5, tol=0.1), "fail")

    def test_partial_solution_cannot_supply_a_free_ion_or_ph(self):
        solution = dict(scope="solvent_only", ph=7.1, solvent_kg=0.1,
                        species=[dict(name="M", molality=0.0)])
        vessel = dict(id=0, contents=[], solution=solution)
        raw = self.body(observations=[dict(events=[], bench=dict(vessels=[vessel]))])
        exp = dict(id="test", expect=[dict(type="ph", value=7.1, tol=0.1),
                                      dict(type="free_ion", ion="M", max_mol=0.0)])
        self.assertEqual([x["ok"] for x in ac.grade_one(exp, raw)["checks"]], [False, False])
        solution["scope"] = "complete"
        raw = self.body(observations=[dict(events=[], bench=dict(vessels=[vessel]))])
        self.assertEqual(ac.grade_one(exp, raw)["status"], "pass")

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
        details = list(ac.miss_details(result))
        self.assertIn("inventory 0.001 mol (graded), individual solution species 5e-14 mol", details[0])
        self.assertEqual(details[1:], ["Model notices: model-boundary"])
        # Missing, repeated or invalid measurements never imply zero free ions.
        for rows in [[], [{"name": "M+2", "molality": -1}],
                     [{"name": "M+2", "molality": 0}] * 2]:
            v["solution"]["species"] = rows
            self.assertIsNone(ac.dissolved_amounts(v, ["M+2"])[0]["solution_mol"])

        missing = ac.grade_one(exp, self.body(observations=[{"bench": {"vessels": [v]}, "events": []}]))
        self.assertIn("solution species unreported", next(ac.miss_details(missing)))

    def test_explanation_keeps_the_endpoint_and_wall_share_separate(self):
        exp = {"id": "test", "expect": [{"type": "temperature", "value": 36.0, "tol": 2.0}]}
        dose = {"event": "energy_transferred", "vessel": 0, "heating": True,
                "delivered_j": 5000, "sensible_j": 4000, "wall_capacity_j_per_k": 20}

        def row(temp, events):
            return {"bench": {"vessels": [{"id": 0, "temperature": temp}]}, "events": events}

        result = ac.grade_one(exp, self.body(observations=[
            row(298.15, []), row(309.15, [dose]), row(306.15, [])]))
        self.assertEqual(result["status"], "fail")
        before = json.dumps(result)
        samples, energy = ac.miss_details(result)
        self.assertIn("high 36.00 °C at #2, last 33.00 °C at #3", samples)
        self.assertIn("sensible heat 4000 J (wall share 220 J)", energy)
        self.assertEqual(json.dumps(result), before)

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


class BalanceTests(unittest.TestCase):
    def test_endpoint_controls_keep_the_original_measurements(self):
        corpus = json.loads(ac.CORPUS.with_name("endpoint-probes-v1.json").read_text(encoding="utf-8"))
        self.assertEqual(ac.lint_corpus(corpus, ac.api_verbs()), [])
        parents = {e["id"]: e for e in json.loads(ac.CORPUS.read_text(encoding="utf-8"))["experiments"]}
        self.assertEqual(len(corpus["experiments"]), 8)
        for probe in corpus["experiments"]:
            self.assertNotIn(probe["id"], parents)
            self.assertEqual(probe["script"], parents[probe["origin"]]["script"])
            self.assertTrue(all("at_command" in x for x in probe["expect"]))

    def test_decomposition_uses_net_change_and_requires_active_conversion(self):
        def row(feed, residue, gas, events):
            contents = [dict(phase=phase, species=name, moles=n) for name, phase, n in
                        [("A", "solid", feed), ("B", "solid", residue), ("G", "gas", gas)]]
            return dict(bench=dict(vessels=[dict(id=0, contents=contents)]), events=events)

        release = dict(event="gas_evolved", vessel=0, species="G", moles=0.25)
        before = row(2.0, 0.1, 0.2, [release])
        after = row(1.0, 1.1, 0.45, [release, dict(release, vessel=1)])
        check = dict(type="decomposition_balance", at_command=2, feed="A", tol_mol=1e-10,
                     products=[dict(species="B", phase="solid", per_mol=1.0),
                               dict(species="G", phase="gas", per_mol=0.5)])

        def verdict(last, **changes):
            raw = GradeTests().body(observations=[before, last])
            return ac.grade_one(dict(id="test", expect=[dict(check, **changes)]), raw)["status"]

        self.assertEqual(verdict(after), "pass")
        self.assertEqual(verdict(before), "fail")
        self.assertEqual(verdict(row(1.0, 1.1, 0.45, [release, release])), "fail")
        self.assertEqual(verdict(row(1.0, 1.0, 0.45, [release])), "fail")
        self.assertEqual(verdict(after, tol_mol=-1.0), "fail")
        self.assertEqual(verdict(after, products=[]), "fail")
        self.assertEqual(verdict(after, products=check["products"] * 2), "fail")
        self.assertEqual(verdict(after, at_command=1), "fail")

    def test_followups_keep_the_parent_script_and_use_supported_commands(self):
        corpus = json.loads(ac.CORPUS.with_name("balance-probes-v1.json").read_text(encoding="utf-8"))
        self.assertEqual(ac.lint_corpus(corpus, ac.api_verbs()), [])
        parents = {e["id"]: e for e in json.loads(ac.CORPUS.read_text(encoding="utf-8"))["experiments"]}
        self.assertEqual(len(corpus["experiments"]), 7)
        for e in corpus["experiments"]:
            self.assertNotIn(e["id"], parents)
            self.assertEqual(e["script"], parents[e["origin"]]["script"])

    def test_regrading_preserves_failure_and_refuses_a_different_script(self):
        exp = dict(id="x", category="lab", title="test", script="look v1",
                   expect=[dict(type="event", event="absent")])
        probe = dict(exp, id="probe", origin="x", expect=[dict(type="event", event="observed")])
        corpus, diagnostics = dict(experiments=[exp]), dict(experiments=[probe])
        with tempfile.TemporaryDirectory() as d:
            raw = GradeTests().body()
            ac._write_once(Path(d) / "x.raw.json", raw)
            endpoints = dict(experiments=[dict(probe, id="sample")])
            report = ac.grade_dir(corpus, Path(d), diagnostics=diagnostics, endpoints=endpoints)
            row = report["results"][0]
            self.assertEqual(row["endpoint_sha256"], ac._digest(endpoints))
            self.assertEqual([x["id"] for x in row["endpoints"]], ["sample"])
            self.assertEqual([x["id"] for x in row["diagnostics"]], ["probe"])
            endpoints["experiments"][0]["script"] = "look v2"
            with self.assertRaises(ValueError):
                ac.grade_dir(corpus, Path(d), diagnostics=diagnostics, endpoints=endpoints)
            self.assertEqual((report["passed"], report["run"]), (0, 1))
            self.assertEqual(report["results"][0]["diagnostics"][0]["status"], "pass")
            self.assertEqual(report["results"][0]["diagnostic_sha256"], ac._digest(diagnostics))
            probe["script"] = "look v2"
            with self.assertRaises(ValueError):
                ac.grade_dir(corpus, Path(d), diagnostics=diagnostics)

    def test_multinuclear_component_and_independent_activity(self):
        rows = [dict(name="M", molality=0.02, activity=0.005), dict(name="M2L", molality=0.04)]
        v = dict(id=0, contents=[dict(species="M", moles=0.01, phase="aqueous")],
                 solution=dict(solvent_kg=0.1, species=rows))
        body = dict(observations=[dict(bench=dict(vessels=[v]), events=[])])
        x = dict(carriers={"M": 1}, components={"M": 1, "M2L": 2}, relative_tol=1e-6)
        self.assertTrue(ac.g_solution_balance(body, x)[0])
        m, complexed = ac.dissolved_amounts(v, ["M", "M2L"])
        self.assertEqual(m["activity_coefficient"], 0.25)
        self.assertIsNone(complexed["activity"])
        self.assertFalse(ac.g_solution_balance(body, dict(x, components={"M": 1}))[0])
        for bad in [rows[:1], rows + rows, [rows[0], dict(name="M2L", molality=float("nan"))]]:
            v["solution"]["species"] = bad
            self.assertFalse(ac.g_solution_balance(body, x)[0])

    def test_gas_balance_uses_net_transfer_and_only_one_step_and_vessel(self):
        def row(mol, events):
            gas = dict(species="G", phase="gas", moles=mol)
            return dict(bench=dict(vessels=[dict(id=0, contents=[gas])]), events=events)

        a = dict(event="reacted", reaction="A", moles=0.1, seconds=10, vessel=0)
        b = dict(a, reaction="B", seconds=0)
        vent = dict(event="gas_evolved", species="G", moles=0.3, vessel=0)
        events = [a, a, b, dict(a, vessel=1), vent, dict(vent, event="gas_absorbed", moles=0.1),
                  dict(vent, event="gas_produced")]
        body = dict(observations=[row(0.1, [vent]), row(0.2, events)])
        x = dict(at_command=2, species="G", phase="gas", coefficients={"A": 2, "B": -1}, tol_mol=1e-12)
        self.assertTrue(ac.g_reaction_balance(body, x)[0])
        extents = ac.reaction_extents(body["observations"])
        self.assertEqual(extents[0]["extent_mol_s"], 0.01)
        self.assertIsNone(extents[2]["extent_mol_s"])
        self.assertFalse(ac.g_reaction_balance(body, dict(x, coefficients={"A": 2}))[0])
        self.assertFalse(ac.g_reaction_balance(body, dict(x, coefficients={"A": 1.5, "C": 1}))[0])
        self.assertFalse(ac.g_reaction_balance(body, dict(x, at_command=1))[0])
        vent["moles"] = 0.31
        self.assertFalse(ac.g_reaction_balance(body, x)[0])
        vent["moles"] = 0.3
        body["observations"][0]["bench"]["vessels"].clear()
        self.assertFalse(ac.g_reaction_balance(body, x)[0])

    def test_monovalent_cell_rejects_bad_electron_count_or_ambiguous_activity(self):
        rows = [dict(name="Ag+", activity=0.1)]
        vessels = [dict(id=0, temperature=298.15, solution=dict(species=rows)),
                   dict(id=1, temperature=298.15, solution=dict(species=[dict(name="Ag+", activity=1)]))]
        event = dict(event="cell_voltage", standard_volts=0, volts=0.05915935, anode=0, cathode=1)
        body = dict(observations=[dict(bench=dict(vessels=vessels), events=[event])])
        x = dict(ion="Ag+", electrons=1, tol=1e-7)
        self.assertTrue(ac.g_activity_cell(body, x)[0])
        for count in [0, True, 2]:
            self.assertFalse(ac.g_activity_cell(body, dict(x, electrons=count))[0])
        rows.extend(rows)
        self.assertFalse(ac.g_activity_cell(body, x)[0])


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
                         "wall_j": 200, "contents_j": 2900, "capacity_j_per_k": 20}])
        for heating in (True, False):
            event = dict(dose, heating=heating, wall_capacity_j_per_k=21.25)
            item = ac.energy_budget([row(300, []), row(310, [event])])[0]
            self.assertEqual(item["wall_j"], 212.5 if heating else -212.5)
            self.assertEqual(item["wall_j"] + item["contents_j"] + item["other_j"], 5000)
        for bad in (True, -1, None, float("inf")):
            item = ac.energy_budget([row(300, []), row(310, [dict(dose, wall_capacity_j_per_k=bad)])])[0]
            self.assertNotIn("wall_j", item)
        self.assertNotIn("wall_j", ac.energy_budget(rows[1:])[0])
        gap = {"bench": {"vessels": []}, "events": []}
        self.assertNotIn("wall_j", ac.energy_budget([rows[0], gap, rows[1]])[0])
        self.assertEqual(ac.energy_budget([row(300, [dict(dose, vessel=False)])]), [])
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
