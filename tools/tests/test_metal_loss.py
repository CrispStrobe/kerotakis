"""Keep independent mass observations separate from acceptance and fitting."""
import json
import unittest

from tools import metal_loss as ml


class MetalLossTests(unittest.TestCase):
    def test_source_exclusions_and_conflicting_temperature(self):
        zinc, warm, *al = ml.cases()
        self.assertEqual([zinc["temperature_c"], warm["temperature_c"]], [25, 30])
        self.assertEqual(ml.measured(zinc), ml.measured(warm))
        self.assertNotEqual(ml.experiment(zinc)["script"], ml.experiment(warm)["script"])
        excluded = [(c["id"], t) for c in al for t, m in zip(c["minutes"], ml.measured(c)) if m is None]
        self.assertEqual(excluded, [("aluminium_table_2", 240)])

    def trial(self, case):
        exp = ml.experiment(case)
        rows = []
        for i, line in enumerate(exp["script"].splitlines()):
            events = []
            if i == 0:
                events.append(dict(event="wall_calibrated", vessel=0))
            if i == 2:
                events.append(dict(event="ground", species=case["metal"], solid_moles=1.0,
                                   surface_area_m2=case["area_cm2"] / 1e4, rate_coupled=True))
            minute = case["minutes"][len(rows) - len(exp["script"].splitlines())] if line.startswith("wait") else 0
            v = dict(id=0, elapsed_seconds=minute * 60, temperature=case["temperature_c"] + 273.15,
                     contents=[dict(species=case["metal"], phase="solid", moles=1.0 - minute / 1000)])
            rows.append(dict(bench=dict(vessels=[v]), events=events))
        return exp, rows

    def compare(self, exp, rows):
        raw = dict(status=200, body=json.dumps(dict(execution_status="completed", exit_status=0,
                                                   observations=rows)))
        return ml.compare(exp, raw)

    def test_area_units_and_endpoint_normalisation(self):
        cases = list(ml.cases())
        zinc = self.compare(*self.trial(cases[0]))
        self.assertAlmostEqual(zinc["samples"][0]["model"], 0.03 * 5712 / 9.6)
        alloy = self.compare(*self.trial(cases[3]))
        self.assertAlmostEqual(alloy["samples"][0]["model"], 0.2)
        self.assertNotIn("residual", alloy["samples"][3])
        self.assertEqual(alloy["samples"][-1]["model"], 1.0)

    def test_missing_and_off_protocol_readings_fail_closed(self):
        for fault in ("time", "temperature", "instant", "area", "solver", "missing"):
            exp, rows = self.trial(next(ml.cases()))
            v = rows[-1]["bench"]["vessels"][0]
            if fault == "time":
                v["elapsed_seconds"] -= 1
            elif fault == "temperature":
                v["temperature"] += 2
            elif fault == "instant":
                rows[-7]["bench"]["vessels"][0]["contents"][0]["moles"] = 0.99
            elif fault == "area":
                rows[2]["events"][0]["surface_area_m2"] *= 2
            elif fault == "solver":
                rows[-1]["events"].append(dict(event="solver_failed"))
            else:
                rows.pop()
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                self.compare(exp, rows)
