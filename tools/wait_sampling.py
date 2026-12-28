"""Replay classroom timing controls without grading modified scripts."""
import argparse
import csv
import json
import math
from pathlib import Path
import re
import sys

if __package__:
    from . import acceptance_corpus as ac
else:
    import acceptance_corpus as ac


CASES = ("c04", "d17", "e09", "e18")
COUNTS = (1, 2, 5, 10, 20, 30)


def controls(original):
    scripts = {e["id"]: e["script"] for e in original["experiments"]}
    tests = []
    for case in CASES:
        script = scripts[case]
        waits = re.findall(r"^wait (.+)$", script, re.MULTILINE)
        if len(waits) != 1 or not re.fullmatch(r"[1-9]\d*min", waits[0]):
            raise ValueError(f"{case}: expected one whole-minute wait")
        seconds = int(waits[0][:-3]) * 60
        for count in COUNTS:
            interval, remainder = divmod(seconds, count)
            if remainder:
                raise ValueError("non-integral sampling interval")
            replacement = "\n".join([f"wait {interval}s"] * count)
            tests.append({"id": f"{case}_{count}", "count": count, "interval": interval,
                          "script": script if count == 1 else re.sub(
                              r"^wait .+$", replacement, script, flags=re.MULTILINE)})
    return {"description": "Unscored wait subdivision controls", "experiments": tests}


def readings(test, body):
    if body.get("execution_status") != "completed":
        raise ValueError(f"{test['id']}: incomplete run")
    observations = body["observations"]
    waits = [o for o in observations if o["operator"]["op"] == "wait"]
    if len(waits) != test["count"]:
        raise ValueError("missing or extra wait")
    evaporated = {}
    hydrogen = 0.0
    for i, o in enumerate(waits, 1):
        v = next(v for v in o["bench"]["vessels"] if v["id"] == 0)
        scene = next(v for v in o["scene"]["vessels"] if v["id"] == 0)
        if (o["operator"]["seconds"] != test["interval"]
                or not math.isclose(v["elapsed_seconds"], i * test["interval"], abs_tol=1e-6)):
            raise ValueError("wrong sample time")
        for event in o["events"]:
            if event.get("vessel") != 0:
                continue
            if event["event"] == "vapour_carried" and event["path"] == "surface":
                key = event["species"]
                evaporated[key] = evaporated.get(key, 0) + event["moles"]
            if event["event"] == "gas_evolved" and event["species"] == "H2":
                hydrogen += event["moles"]
        yield dict(case=test["id"], sample=i, seconds=v["elapsed_seconds"],
                   celsius=v["temperature"] - 273.15, ph=(v["solution"] or {}).get("ph"),
                   liquid_ml=1000 * scene["liquid"]["volume_l"],
                   ethanol_liquid_umol=1e6 * ac._moles(v, ["ethanol"], "liquid"),
                   ethanol_evaporated_umol=1e6 * evaporated.get("ethanol", 0),
                   water_evaporated_umol=1e6 * evaporated.get("water", 0),
                   cr3_aqueous_umol=1e6 * ac._moles(v, ["Cr+3"], "aqueous"),
                   h2_escaped_during_wait_umol=1e6 * hydrogen,
                   h2_held_umol=1e6 * ac._moles(v, ["H2"], "gas"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    corpus = controls(json.loads(ac.CORPUS.read_text(encoding="utf-8")))
    ac.run_local(corpus, args.binary, args.out, None, 2)
    manifest = json.loads((args.out / "local-run.json").read_text(encoding="utf-8"))
    rows = []
    for test in corpus["experiments"]:
        case = test["id"]
        raw = ac._read_result(args.out / f"{case}.raw.json", case, manifest)
        rows.extend(readings(test, json.loads(raw["body"])))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]))
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
