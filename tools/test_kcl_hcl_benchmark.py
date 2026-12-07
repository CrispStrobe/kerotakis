import importlib.util
import math
from pathlib import Path
import unittest


SPEC = importlib.util.spec_from_file_location(
    "kcl_hcl_benchmark", Path(__file__).with_name("kcl-hcl-benchmark.py")
)
benchmark = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(benchmark)


class KclHclBenchmarkTest(unittest.TestCase):
    def test_recovers_all_measured_points(self):
        for temperature, rows in benchmark.SATURATION_MASS_PERCENT.items():
            previous = -1.0
            for acid_percent, salt_percent in rows:
                with self.subTest(temperature=temperature, hcl=acid_percent):
                    acid, salt = benchmark.solution_molalities(acid_percent, salt_percent)
                    self.assertGreater(acid, previous)
                    self.assertAlmostEqual(benchmark.saturation_molality(acid, temperature), salt)
                    previous = acid

    def test_interpolates_in_temperature_at_fixed_acid_molality(self):
        acid = 15.8
        cold = benchmark.saturation_molality(acid, 20)
        warm = benchmark.saturation_molality(acid, 40)
        at_25 = benchmark.saturation_molality(acid, 25)
        self.assertAlmostEqual(at_25, cold * 0.75 + warm * 0.25)
        self.assertAlmostEqual(at_25, 0.265, places=3)

    def test_compares_independent_measurements_without_refitting(self):
        report = benchmark.cross_check()
        observations = report["observations"]
        self.assertEqual(len(observations), 8)
        self.assertAlmostEqual(report["mean_absolute_relative_error_percent"], 2.495, places=2)
        self.assertAlmostEqual(report["maximum_absolute_relative_error_percent"], 5.532, places=2)
        self.assertLess(observations[0]["hcl_mol_per_kg_water"], 1.45)
        self.assertAlmostEqual(observations[-1]["temperature_c"], 40.96)
        self.assertLess(observations[-1]["relative_error_percent"], 0)

    def test_does_not_extrapolate_or_switch_to_another_isotherm(self):
        for acid, temperature in [(15.8, 41), (0, 19.9), (0, 60.1), (18.2, 20),
                                  (-1, 25), (math.nan, 25), (2, math.inf)]:
            with self.subTest(acid=acid, temperature=temperature):
                self.assertIsNone(benchmark.saturation_molality(acid, temperature))


if __name__ == "__main__":
    unittest.main()
