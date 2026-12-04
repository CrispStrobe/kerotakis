"""WS-A: the bulk reagent JSON, its locale blocks and the tier report are
regenerated from their sources, and every entry carries a tier."""
import pathlib
import subprocess
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]


class RegistryBulkTests(unittest.TestCase):
    def run_tool(self, name):
        return subprocess.run(
            [sys.executable, "-I", str(ROOT / "tools" / name), "--check"],
            capture_output=True, text=True, encoding="utf-8",
        )

    def test_bulk_outputs_are_current(self):
        r = self.run_tool("registry_bulk.py")
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)

    def test_every_entry_has_a_tier_and_the_report_is_current(self):
        r = self.run_tool("registry_tier_report.py")
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)

    def test_molar_mass_arithmetic(self):
        sys.path.insert(0, str(ROOT / "tools"))
        import registry_bulk as rb
        self.assertAlmostEqual(rb.molar_mass("CuSO4·5H2O"), 249.681, places=2)
        self.assertAlmostEqual(rb.molar_mass("(NH4)2Fe(SO4)2·6H2O"), 392.13, places=1)


if __name__ == "__main__":
    unittest.main()
