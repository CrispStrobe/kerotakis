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
        mass, ion = {"Zn": (65.38, "Zn+2"), "Al": (26.982, "Al+3")}[case["metal"]]
        initial = case["mass_g"] / mass
        times = iter(case["minutes"])
        for i, line in enumerate(exp["script"].splitlines()):
            events = []
            if i == 0:
                events.append(dict(event="wall_calibrated", vessel=0))
            if i == 2:
                events.append(dict(event="ground", vessel=0, species=case["metal"], solid_moles=initial,
                                   surface_area_m2=case["area_cm2"] / 1e4, rate_coupled=True))
            minute = next(times) if line.startswith("wait") else 0
            dissolved = initial * minute / 1000
            contents = []
            if i:
                contents.append(dict(species=case["metal"], phase="solid", moles=initial - dissolved))
            if dissolved:
                contents.append(dict(species=ion, phase="aqueous", moles=dissolved))
            v = dict(id=0, elapsed_seconds=minute * 60, temperature=case["temperature_c"] + 273.15,
                     contents=contents)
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

    def test_wrong_starting_mass_even_when_all_snapshots_balance(self):
        for case in ml.cases():
            exp, rows = self.trial(case)
            rows[2]["events"][0]["solid_moles"] *= 2
            for row in rows:
                for portion in row["bench"]["vessels"][0]["contents"]:
                    portion["moles"] *= 2
            with self.subTest(case=case["id"]), self.assertRaisesRegex(ValueError, "specified mass"):
                self.compare(exp, rows)

    def test_each_sample_requires_a_valid_metal_inventory(self):
        for fault in ("empty", "no solid", "no ion", "wrong ion", "wrong phase", "unbalanced", "nonfinite"):
            exp, rows = self.trial(next(ml.cases()))
            contents = rows[-1 if fault == "empty" else -2]["bench"]["vessels"][0]["contents"]
            if fault == "empty":
                contents.clear()
            elif fault == "no solid":
                contents.pop(0)
            elif fault == "no ion":
                contents.pop()
            elif fault == "wrong ion":
                contents[1]["species"] = "Al+3"
            elif fault == "wrong phase":
                contents[1]["phase"] = "solid"
            elif fault == "unbalanced":
                contents[1]["moles"] *= 0.9
            else:
                contents[1]["moles"] = float("nan")
            with self.subTest(fault=fault), self.assertRaisesRegex(ValueError, "metal"):
                self.compare(exp, rows)

    def test_acid_capacity_bounds_balanced_loss(self):
        for case in ml.cases():
            exp, rows = self.trial(case)
            solid, ion = rows[-1]["bench"]["vessels"][0]["contents"]
            initial = rows[2]["events"][0]["solid_moles"]
            capacity = 0.05 if case["metal"] == "Zn" else 0.1 / 3
            solid["moles"], ion["moles"] = initial - capacity, capacity
            self.compare(exp, rows)
            solid["moles"] -= 1e-5
            ion["moles"] += 1e-5
            with self.subTest(case=case["id"]), self.assertRaisesRegex(ValueError, "acid capacity"):
                self.compare(exp, rows)

    def test_missing_and_off_protocol_readings_fail_closed(self):
        for fault in ("time", "temperature", "instant", "area", "solver", "missing"):
            exp, rows = self.trial(next(ml.cases()))
            v = rows[-1]["bench"]["vessels"][0]
            if fault == "time":
                v["elapsed_seconds"] -= 1
            elif fault == "temperature":
                v["temperature"] += 2
            elif fault == "instant":
                contents = rows[-7]["bench"]["vessels"][0]["contents"]
                contents[0]["moles"] -= 1e-5
                contents.append(dict(species="Zn+2", phase="aqueous", moles=1e-5))
            elif fault == "area":
                rows[2]["events"][0]["surface_area_m2"] *= 2
            elif fault == "solver":
                rows[-1]["events"].append(dict(event="solver_failed"))
            else:
                rows.pop()
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                self.compare(exp, rows)
