import json
from math import exp, pi
from pathlib import Path
import tempfile
import unittest

from tools.oracle import foam


class FoamChecks(unittest.TestCase):
    def test_admission(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            (path / "peroxide.csv").write_bytes(b"edited")
            for name in ("peroxide", "unlisted"):
                with self.assertRaises(ValueError):
                    foam.read(name, path)

    def test_approximate_and_censored_heights(self):
        carrot = foam.read("peroxide")[-1]
        self.assertEqual(foam.height_error(carrot, .49), (0, True))
        self.assertEqual(foam.height_error(carrot, .5), (0, False))
        self.assertEqual(foam.height_error(carrot, 1), (.5, False))
        self.assertTrue(foam.score_local([dict(sample="potato", predicted_height_cm=2)])[0]["within_bounds"])
        for x in (-1, float("nan")):
            with self.assertRaises(ValueError):
                foam.height_error(carrot, x)

    def test_first_crossing_only(self):
        trace = [[0, 0], [3, 6], [5, 1], [6, 8]]
        case = dict(trace_s_ml=trace, target_ml=4, observed_s=2.5)
        self.assertEqual(foam.score_local([case])[0]["error_s"], -.5)
        self.assertIsNone(foam.crossing(trace, 9))
        self.assertIsNone(foam.crossing(trace[1:], 4))
        with self.assertRaises(ValueError):
            foam.crossing(trace + [[6, 9]], 4)
        with self.assertRaises(ValueError):
            foam.score_local([dict(sample="potato", predicted_height_mm=20)])

    def test_fits_remain_blind_to_future(self):
        for _, series in foam.oxygen_data():
            original = foam.kinetics(series[:8], series[8:])
            changed = foam.kinetics(series[:8], [(150, 100)])
            for order in ("1", "2"):
                for key in ("rate_s_inv", "amplitude_ml", "deletion_range"):
                    self.assertEqual(original[order][key], changed[order][key])
                self.assertGreater(changed[order]["rmse_ml"], original[order]["rmse_ml"])
        times = (1, 4, 12, 21, 54)
        for order, curve in [(1, lambda t: 1-exp(-t*.1)), (2, lambda t: t/(10+t))]:
            k, a, _ = foam.kinetic_fit([(t, 25*curve(t)) for t in times], order)
            self.assertAlmostEqual(k, .1, places=7)
            self.assertAlmostEqual(a, 25, places=5)

    def test_draining(self):
        for power in (1, 1.5, 2):
            self.assertEqual(foam.drainage(0, power), 1)
            self.assertAlmostEqual(foam.drainage(1, power), .5)
            self.assertLess(foam.drainage(100, power), .01)
        self.assertLess(foam.drainage(4, 1), foam.drainage(4, 1.5))
        self.assertLess(foam.drainage(4, 1.5), foam.drainage(4, 2))

    def test_product_split_and_population(self):
        rows = [{k: v if k == "id" else float(v) for k, v in row.items()}
                for row in foam.read("detergent")]
        held, train = rows[0], rows[1:]
        pred = foam.detergent_fold(train, held)
        self.assertEqual(pred, foam.detergent_fold(train, dict(held, yield_Pa=0, r32_30_mm=99)))
        with self.assertRaises(ValueError):
            foam.detergent_fold(rows, held)
        self.assertLess(pred["count_final_ml"], pred["count_initial_ml"])
        self.assertAlmostEqual(pred["count_final_ml"]*4*pi*pred["radius_mm"]**3/3,
                               held["gas_fraction"]*1000)
        self.assertEqual(foam.population(1, .9, 25)[1], 50)

    def test_flow_limits(self):
        r, length, dp, mu = .01, .1, 400, .75
        reference = pi*r**4*dp/(8*mu*length)
        for yield_pa in (0, 5, 15, 20):
            # Buckingham–Reiner solution for a Bingham fluid.
            ratio = yield_pa/20
            exact = reference*(1-4*ratio/3+ratio**4/3)
            for sign in (-1, 1):
                q = foam.pipe_flow(r, length, sign*dp, yield_pa, mu, 1)
                self.assertAlmostEqual(sign*q/reference, exact/reference, delta=3e-6)
        self.assertEqual(foam.pipe_flow(r, length, dp, 21, mu, .7), 0)
        self.assertGreater(foam.pipe_flow(r, length, dp, 10, mu, .7),
                           foam.pipe_flow(r/2, length, dp, 10, mu, .7))

    def test_profile_convergence(self):
        cone = dict(profile=[[100, 0], [0, 10]], capacity_ml=100, height_cm=10)
        coarse, fine = [foam.geometry(cone, n) for n in (16, 512)]
        self.assertLess(abs(fine["area_cm2"]-30), abs(coarse["area_cm2"]-30)/900)
        self.assertAlmostEqual(fine["fills"][9], .125)

    def test_dashboard_and_regressions(self):
        data = foam.report()
        json.dumps(data, allow_nan=False)
        for path, content in foam.artifacts(data).items():
            self.assertEqual(path.read_text(encoding="utf-8"), content, path.name)
        self.assertEqual(len(data["regressions"]), 4)
        for row in data["regressions"]:
            self.assertTrue(row["within_limit"], row)
        data["detergent"]["rmse"]["yield_Pa"] = 2.
        self.assertFalse(all(row["within_limit"] for row in foam.reference_checks(data)))
