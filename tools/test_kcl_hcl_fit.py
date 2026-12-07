import importlib.util
from pathlib import Path
import unittest


SPEC = importlib.util.spec_from_file_location("kcl_hcl_fit", Path(__file__).with_name("kcl-hcl-fit.py"))
fit = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(fit)


class KclHclFitTest(unittest.TestCase):
    def setUp(self):
        self.training, self.held_out = fit.split_measurements()
        self.model = fit.fit(self.training)

    def test_splits_interior_rows_without_overlap(self):
        training_points = {
            (t, *fit.benchmark.solution_molalities(a, s))
            for t, rows in self.training.items()
            for a, s in rows
        }
        self.assertEqual(len(training_points), 31)
        self.assertEqual(len(self.held_out), 12)
        self.assertTrue(training_points.isdisjoint(self.held_out))

    def test_preserves_water_anchors_and_inverts_the_apparent_product(self):
        for temperature, rows in self.training.items():
            salt = fit.benchmark.solution_molalities(*rows[0])[1]
            estimates = fit.predictions(temperature, 0, self.training, self.model)
            for estimate in estimates.values():
                self.assertAlmostEqual(salt, estimate)
        product = 7.3
        acid = 15.8
        salt = fit.salt_from_product(acid, product)
        self.assertAlmostEqual(salt * (acid + salt), product)

    def test_reports_outside_domain_without_extrapolation(self):
        report = fit.compare([(25, 17.227, 0.333)], self.training, self.model)
        self.assertEqual((report["in_domain"], report["outside_domain"]), (0, 1))
        self.assertIsNone(report["observations"][0]["predictions"])

    def test_keeps_the_high_acid_comparison_visible(self):
        report = fit.compare(self.held_out, self.training, self.model)
        self.assertEqual(report["high_acid_count"], 6)
        for key, expected in (("training_interpolation", 2.32), ("concentration_product_fit", 4.07)):
            actual = report["high_acid_error"][key]["mean_absolute_relative_error_percent"]
            self.assertAlmostEqual(actual, expected, places=2)


if __name__ == "__main__":
    unittest.main()
