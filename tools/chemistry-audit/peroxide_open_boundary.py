"""Review the frozen peroxide waits against the open-vessel oxygen boundary."""
from __future__ import annotations

import math

import analyse_source_fleets as shared

CROSSINGS = {("gas_evolved", "O2"), ("gas_absorbed", "CO2")}
KEY = ("kinetics-boundaries", "v2b-kinetics-boundaries-peroxide-time")


def check(relation, records, composition):
    if (relation["assertion"] != "case-elements-conserved" or relation["before_op"] != "wait"
            or relation["elements"] != ["H", "O"] or composition["O2"] != {"O": 2}):
        raise ValueError("unexpected frozen peroxide relation or oxygen formula")
    evidence = {}
    for case in relation["cases"]:
        record = records[case]
        initial = shared._before(record, "wait")
        before = shared._elements(initial, composition, relation)
        after = shared._elements(record["final"], composition, relation)
        waits = [row for row in record["rows"] if row.get("operator", {}).get("op") == "wait"]
        if len(waits) != 1:
            raise ValueError("expected exactly one modeled wait")
        events = [event for event in waits[0].get("events", [])
                  if event["event"] in ("gas_evolved", "gas_absorbed")]
        # The bubbles take water along as vapour.
        vapour = [event for event in waits[0].get("events", []) if event["event"] == "vapour_carried"]
        for event in vapour:
            if (event["vessel"] != 0 or event["species"] != "water"
                    or type(event["moles"]) not in (int, float)
                    or not math.isfinite(event["moles"]) or event["moles"] <= 0):
                raise ValueError("unexpected vapour in the peroxide wait")
        water_out = math.fsum(event["moles"] for event in vapour)
        for event in events:
            # Oxygen leaves; the room's carbon dioxide may come in.
            if ((event["event"], event["species"]) not in CROSSINGS or event["vessel"] != 0
                    or type(event["moles"]) not in (int, float)
                    or not math.isfinite(event["moles"]) or event["moles"] <= 0):
                raise ValueError("unexpected gas crossing in the peroxide wait")
        oxygen_out = 2 * math.fsum(event["moles"] if event["event"] == "gas_evolved"
                                   else -event["moles"] for event in events)
        # Compare small changes, independent of the amount of solvent on the bench.
        delta = {element: before[element] - after[element] for element in before}
        passed = (oxygen_out > 0 and shared.close(delta["H"], 2 * water_out)
                  and shared.close(delta["O"], oxygen_out + water_out))
        evidence[case] = {"passed": passed, "boundary": "peroxide-open-oxygen-v1",
                          "before": before, "after": after, "oxygen_atoms_out_mol": oxygen_out,
                          "water_vapour_out_mol": water_out}
    return all(row["passed"] for row in evidence.values()), evidence


def self_test():
    def bench(water, peroxide):
        return {"vessels": [{"contents": [{"species": "water", "moles": water},
                                         {"species": "H2O2", "moles": peroxide}]}]}

    relation = {"assertion": "case-elements-conserved", "before_op": "wait",
                "elements": ["H", "O"], "cases": ["test"]}
    composition = {"water": {"H": 2, "O": 1}, "H2O2": {"H": 2, "O": 2}, "O2": {"O": 2}}
    before, after = bench(10, .01), bench(10.001, .009)
    vent = {"event": "gas_evolved", "vessel": 0, "species": "O2", "moles": .0005}

    def run(events, final=after):
        rows = [{"bench": before}, {"operator": {"op": "wait"}, "events": events, "bench": final}]
        return check(relation, {"test": {"rows": rows, "final": final}}, composition)[0]

    assert run([vent])
    air = {"event": "gas_absorbed", "vessel": 0, "species": "CO2", "moles": 1e-4}
    composition["CO2(aq)"] = {"C": 1, "O": 2}
    aired = bench(10.001, .009)
    aired["vessels"][0]["contents"].append({"species": "CO2(aq)", "moles": 1e-4})
    assert run([vent, air], aired)
    assert not run([vent], aired)
    steam = {"event": "vapour_carried", "vessel": 0, "species": "water", "moles": 1e-3}
    assert run([vent, steam], bench(10, .009))
    assert not run([vent, steam])
    assert not run([])
    assert not run([vent, vent])
    assert not run([vent], bench(10, .009))
    for mutation in ({"vessel": 1}, {"species": "H2"}, {"species": "CO2"}, {"moles": -1}):
        try:
            run([vent | mutation])
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted invalid oxygen boundary evidence: {mutation}")
