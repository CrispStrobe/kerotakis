import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from tools import scientific_dashboard as dashboard


def sample_log():
    rows = ["MELT " + json.dumps(dict(mixture=[[str(i), 5]], found=25, measured=25,
                                     development=i < 3, near=True)) for i in range(8)]
    rows.extend(line.replace("MELT ", "ZINC ") for line in rows[:3])
    for i in range(37):
        errors = [-2, 1, 0] + ([0] if i < 16 else [])
        rows.append("SALT " + json.dumps(dict(id=str(i), errors=errors, trial=errors)))
    return "\n".join([*rows, "test result: ok. 8 passed; 0 failed"])


class DashboardTests(unittest.TestCase):
    def test_probes_are_bound_to_the_same_build_and_never_rescore_a_miss(self):
        source = dict(checkout="rev", binary_sha256="exe", cargo_lock_sha256="lock",
                      tracked_changes=False, corpus_sha256="original")
        originals = [dict(id="c01", status="fail"), dict(id="c16", status="not-run")]
        report = dict(local_source={**source, "corpus_sha256": "probe"}, run=2,
                      results=[dict(id=k + "_probe", title="<probe>", status="pass")
                               for k in ("c01", "c16")])
        with patch.object(dashboard.acceptance_corpus, "grade_dir", return_value=report):
            result = dashboard.classroom_probes(Path("."), source, originals)
            for key in ("binary_sha256", "cargo_lock_sha256", "checkout", "tracked_changes"):
                with self.assertRaises(ValueError):
                    dashboard.classroom_probes(Path("."), {**source, key: "different"}, originals)
            with self.assertRaises(ValueError):
                dashboard.classroom_probes(Path("."), None, originals)
        self.assertEqual([r["change"] for r in result["results"]], ["dose", "observable"])
        self.assertEqual([r["original_status"] for r in result["results"]], ["fail", "not-run"])
        self.assertEqual(originals[0]["status"], "fail")
        html = dashboard.render({"probes": result})
        self.assertIn("excluded from classroom totals", html)
        self.assertIn("&lt;probe&gt;", html)

    def test_sampled_temperatures_keep_command_numbers_and_sparse_vessels(self):
        rows = [{"bench": {"vessels": vessels}} for vessels in [
            [{"id": 0, "temperature": 300}, {"id": 1, "temperature": 310}],
            [{"id": 1, "temperature": 320}],
            [{"id": 1, "temperature": 305}, {"id": 2, "temperature": float("nan")}],
        ]]
        samples = dashboard.acceptance_corpus.sampled_temperatures(rows)
        self.assertEqual([s["vessel"] for s in samples], [1, 2])
        self.assertEqual(samples[0]["last"]["command"], 1)
        self.assertEqual(samples[1]["max"]["command"], 2)
        case = dict(id="x", title="sample", status="fail", checks=[], model_limits=[],
                    sampled_temperatures=samples)
        html = dashboard.render({"classroom": {}, "classroom_cases": [case]})
        self.assertIn("46.85 at #2", html)
        self.assertIn("31.85 at #3", html)

    def test_classroom_detail_keeps_limits_and_trace_amounts_visible(self):
        cases = [{"id": "a", "title": "<script>", "status": "fail",
                  "reaction_extents": [{"command": 2, "vessel": 1, "reaction": "<pathway>",
                                        "extent_mol": 2e-6, "seconds": 200, "extent_mol_s": 1e-8}],
                  "model_limits": ["<limit>"], "checks": [{"ok": False, "got": "<reading>",
                  "dissolved": [{"species": "Cu", "inventory_mol": 0.02, "solution_mol": 1e-12},
                                {"species": "M", "inventory_mol": 0.0, "solution_mol": None}]}]}]
        html = dashboard.render({"classroom": {}, "classroom_cases": cases})
        for phrase in ("1e-12", "Activity coefficient", "1e-08", "&lt;pathway&gt;", "unreported", "&lt;reading&gt;", "&lt;limit&gt;", "&lt;script&gt;"):
            self.assertIn(phrase, html)
        self.assertNotIn("<reading>", html)

    def test_drying_ramp_is_separate_from_equilibrium_and_historical_melts(self):
        def step(start, end, model, observed):
            return "DRYING " + json.dumps({"from": start, "to": end, "mbar": 12,
                                          "model_c": model, "onset_c": observed}) + "\n"

        first = step("CaCl2·2H2O", "CaCl2·H2O", 65, 81)
        second = step("CaCl2·H2O", "CaCl2", 115, 110)
        for incomplete in (first, second, first + first):
            with self.assertRaises(ValueError):
                dashboard.melts(incomplete + sample_log())
        report = dashboard.melts(first + second + sample_log())
        self.assertEqual(len(report["onsets"]), 8)
        self.assertEqual(report["drying"]["CaCl2·H2O → CaCl2"]["delta_K"], 5)
        self.assertIn("0.1 K/min", dashboard.render({"melts": report}))

    def test_pool_observations_and_keep_worst(self):
        rows = dashboard.melts(sample_log())
        self.assertAlmostEqual(rows["overall"]["rmse"], (37 * 5 / 127)**0.5)
        self.assertEqual(rows["systems"]["0"]["worst"], 2)

    def test_reject_partial_duplicate_or_invalid_metrics(self):
        log = sample_log()
        for bad in (log[log.index("\n"):], log + "\n" + log, log.replace("-2", "null"),
                    log.replace("ok.", "FAILED.")):
            with self.assertRaises(ValueError):
                dashboard.melts(bad)

    def test_frozen_batches_have_different_denominators(self):
        for folder, start, size in (("sixth-195-218", 195, 24), ("seventh-459-488", 459, 30)):
            cases = [{"id": f"{number}-example"} for number in range(start, start + size)]
            dashboard.check_inventory(folder, cases, None)
            for bad in (cases[:-1], cases[:-1] + cases[:1], cases + cases[:1]):
                with self.assertRaises(ValueError):
                    dashboard.check_inventory(folder, bad, None)

    def test_absence_does_not_count_as_success(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                dashboard.classroom(Path(directory))
            (Path(directory) / "e09.raw.json").write_text('{"status":500}', encoding="utf-8")
            groups, source = dashboard.classroom(Path(directory))
            self.assertIsNone(source)
            self.assertEqual(groups["acid-metal"]["http-error"], 1)
            self.assertTrue(all(g["pass"] == 0 for g in groups.values()))
            self.assertTrue(any(g["not-run"] > 0 for g in groups.values()))
            with self.assertRaises(ValueError):
                dashboard.variants("")

    def test_endpoint_and_balance_controls_share_the_original_failure(self):
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory) / "e04.raw.json").write_text('{"status":500}', encoding="utf-8")
            cases = []
            groups, _ = dashboard.classroom(Path(directory), details=cases)
            row = next(r for r in cases if r["id"] == "e04")
            self.assertEqual(row["status"], "http-error")
            for field in ("diagnostics", "endpoints"):
                self.assertEqual([d["status"] for d in row[field]], ["http-error"])
            html = dashboard.render({"classroom": groups, "classroom_cases": cases})
            for key in ("diagnostic_sha256", "endpoint_sha256"):
                self.assertIn(row[key], html)
            self.assertNotEqual(row["diagnostic_sha256"], row["endpoint_sha256"])

    def test_local_classroom_binding_and_escaping(self):
        source = {"checkout": "<local>", "binary_sha256": "a" * 64, "tracked_changes": False,
                  "cargo_lock_sha256": None, "corpus_sha256": "c" * 64}
        report = {"run": 1, "local_source": source, "results": [{"category": "x", "status": "pass"}]}
        fleet = {"commit": "<local>", "binary_sha256": "a" * 64}
        with patch.object(dashboard.acceptance_corpus, "grade_dir", return_value=report):
            groups, identity = dashboard.classroom(Path("."), fleet)
            for key in fleet:
                with self.assertRaises(ValueError):
                    dashboard.classroom(Path("."), {**fleet, key: "different"})
        html = dashboard.render({"classroom": groups, "classroom_source": identity})
        self.assertIn("&lt;local&gt;", html)
        self.assertIn("a" * 64, html)

    def test_unsupported_is_separate_and_html_escapes_text(self):
        demo = dashboard.read(dashboard.ROOT / "docs/schemas/experiment-audit.example.json")
        demo[0]["verdicts"][1]["verdict"] = "UNSUPPORTED"
        self.assertEqual(dashboard.audits(demo), {"MATCH": 1, "UNSUPPORTED": 1})
        html = dashboard.render({"classroom": {"<script>x": {"pass": 1}}})
        self.assertIn("&lt;script&gt;x", html)
        self.assertNotIn("<script>x", html)
