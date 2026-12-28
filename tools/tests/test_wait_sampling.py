"""Numerical controls must never change or regrade the classroom corpus."""
import copy
import json
import re
import unittest

from tools import wait_sampling as sampling


class SamplingTests(unittest.TestCase):
    def test_only_wait_changes(self):
        original = json.loads(sampling.ac.CORPUS.read_text(encoding="utf-8"))
        before = copy.deepcopy(original)
        scripts = {e["id"]: e["script"] for e in original["experiments"]}
        tests = sampling.controls(original)["experiments"]
        self.assertEqual(original, before)
        self.assertEqual(len({t["id"] for t in tests}), 24)
        for t in tests:
            source = scripts[t["id"].split("_")[0]]
            self.assertEqual(set(t), {"id", "count", "interval", "script"})
            if t["count"] == 1:
                self.assertEqual(t["script"], source)
            total = int(re.search(r"^wait (\d+)min$", source, re.M)[1]) * 60
            self.assertEqual(t["count"] * t["interval"], total)
            strip = lambda script: re.sub(r"^wait .*\n", "", script, flags=re.M)
            self.assertEqual(strip(source), strip(t["script"]))

    def test_rejects_bad_clock_or_refusal(self):
        test = {"id": "test", "count": 1, "interval": 60}
        step = {"operator": {"op": "wait", "seconds": 60},
                "bench": {"vessels": [{"id": 0, "elapsed_seconds": 55}]},
                "scene": {"vessels": [{"id": 0}]}}
        for status, observations in [("refused", []), ("completed", []), ("completed", [step])]:
            with self.assertRaises(ValueError):
                list(sampling.readings(test, {"execution_status": status, "observations": observations}))

    def test_liquid_and_escaped_are_separate(self):
        test = {"id": "test", "count": 2, "interval": 60}
        vapour = dict(event="vapour_carried", path="surface", vessel=0, species="ethanol", moles=.001)
        step = dict(operator=dict(op="wait", seconds=60),
                    scene=dict(vessels=[dict(id=0, liquid=dict(volume_l=.05))]),
                    events=[vapour, dict(vapour, vessel=1), dict(vapour, path="boiling")])
        observations = [dict(step, bench=dict(vessels=[dict(
            id=0, elapsed_seconds=s, temperature=298.15, solution=None,
            contents=[dict(phase="liquid", species="ethanol", moles=.004)])])) for s in (60, 120)]
        rows = list(sampling.readings(test, dict(execution_status="completed", observations=observations)))
        self.assertEqual([r["ethanol_evaporated_umol"] for r in rows], [1000, 2000])
        self.assertEqual(rows[-1]["ethanol_liquid_umol"], 4000)
        self.assertIsNone(rows[-1]["ph"])
