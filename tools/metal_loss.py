#!/usr/bin/env python3
"""Compare published uninhibited metal mass losses with native sensitivity runs.

    python3 tools/metal_loss.py --binary target/release/kero --out NEW_DIRECTORY

No fitting or physical pass marks. Observations and assumptions are included
in the manifest digest by acceptance_corpus. Keep raw runs for regrading.
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

if __package__:
    from . import acceptance_corpus as ac
else:
    import acceptance_corpus as ac

# Pure-metal molar masses (g/mol) from the engine registry and the charge
# of the dissolved ion in these two acid displacement controls.
METALS = {"Zn": (65.38, 2), "Al": (26.982, 3)}
ACID_PROTONS = {"H2SO4": 2, "HCl": 1}
DOSE_L = 0.1
MOLE_TOL = 1e-12

# Fouda, Nazeer & Saber, J. Korean Chem. Soc. 58 (2014), Fig. 1, blank.
# Approximate graph readings. The caption and text give 25 C, methods 30 C.
# 20 x 20 x 2 mm. All faces exposed is a modelling assumption.
ZINC = dict(doi="10.5012/jkcs.2014.58.2.160", source="Fig. 1, graphical estimates",
            metal="Zn", acid="H2SO4", molar=0.5, density=7.14, area_cm2=9.6,
            mass_g=0.8 * 7.14, minutes=[30, 60, 90, 120, 150, 180],
            observed_mg_cm2=[5.0, 5.9, 6.8, 7.7, 8.5, 9.5],
            limit="Conflicting temperatures, exposure area inferred, equivalent grains replace a sheet")

# Fayomi, Fayomi & Elemike, Data in Brief 19 (2018), CC BY 4.0,
# doi:10.1016/j.dib.2018.04.007. Uninhibited A6063 controls only.
# Table, temperature C, initial g, final g, reported cumulative loss g.
# Preserve the inconsistent Table 2 entry so it can be flagged on every run.
ALUMINIUM = [
    (1, 30, 0.9724, [0.9559, 0.8343, 0.6980, 0.6450, 0.6346], [0.0165, 0.1381, 0.2744, 0.3274, 0.3378]),
    (2, 30, 0.9958, [0.9644, 0.8249, 0.7287, 0.6831, 0.6641], [0.0314, 0.1709, 0.2671, 0.3119, 0.3317]),
    (8, 40, 1.0247, [0.7822, 0.6438, 0.6077, 0.5828, 0.5699], [0.2425, 0.3809, 0.4170, 0.4419, 0.4548]),
    (9, 40, 1.0501, [0.8224, 0.7141, 0.6381, 0.6171, 0.6070], [0.2277, 0.3360, 0.4120, 0.4330, 0.4431]),
]


def cases():
    for t in (25, 30):
        yield dict(ZINC, id=f"zinc_{t}", temperature_c=t)
    for table, t, mass, final, lost in ALUMINIUM:
        yield dict(id=f"aluminium_table_{table}", doi="10.1016/j.dib.2018.04.007",
                   source=f"Table {table}", temperature_c=t, metal="Al", acid="HCl",
                   molar=1, density=2.70, area_cm2=12, mass_g=mass, final_g=final, lost_g=lost,
                   minutes=[60, 120, 180, 240, 300],
                   limit="Shape only. Alloy vs pure Al, coupon dimensions disagree with mass, blank volume assumed")


def experiment(case):
    # A large numerical heat reservoir holds the simulated temperature near
    # the specified set point. These are simulator inputs, not apparatus data.
    metal, mass = case["metal"], case["mass_g"]
    diameter_um = 6e4 * mass / (case["density"] * case["area_cm2"])
    lines = ["wall v1 1000000J/K", f"add v1 {metal} {mass:.8f}g",
             f"grind v1 {metal} {diameter_um:.8f}um", "add v1 water 100mL"]
    delta = case["temperature_c"] - 25
    if delta:
        lines.append(f"{'heat' if delta > 0 else 'cool'} v1 {abs(delta) * 1000}kJ")
    lines.append(f"add v1 {case['acid']} {case['molar'] * DOSE_L:.6f}mol")
    last = 0
    for minute in case["minutes"]:
        if minute <= last:
            raise ValueError("measurement times must increase")
        lines.append(f"wait {minute - last}min")
        last = minute
    return dict(id=case["id"], script="\n".join(lines), reference=case,
                expect=[dict(type="event", event="ground", source="geometry control")])


def measured(case):
    if "observed_mg_cm2" in case:
        return case["observed_mg_cm2"]
    # Each mass is printed to 0.0001 g. Three rounding errors can add.
    return [loss if abs(case["mass_g"] - final - loss) <= 0.000150001 else None
            for final, loss in zip(case["final_g"], case["lost_g"], strict=True)]


def metal_inventory(vessel, metal, charge):
    # Native contents hold analytical totals. Counting solution speciation
    # as well would book the same dissolved metal twice.
    ion = f"{metal}+{charge}"
    pools = {metal: "solid", ion: "aqueous"}
    amounts = {metal: 0.0, ion: 0.0}
    for portion in vessel["contents"]:
        name = portion["species"]
        if not name.startswith(tuple(METALS)):
            continue
        if name not in pools or portion["phase"] != pools[name]:
            raise ValueError("unexpected metal species or phase")
        n = portion["moles"]
        if type(n) not in (int, float) or not math.isfinite(n) or n < 0:
            raise ValueError("invalid metal reading")
        amounts[name] += n
    return amounts[metal], amounts[ion]


def compare(exp, raw):
    case = exp["reference"]
    grade = ac.grade_one(exp, raw)
    if grade["status"] != "pass":
        raise ValueError(f"{exp['id']}: incomplete or invalid run")
    rows = json.loads(raw["body"])["observations"]
    ground, = [e for e in rows[2]["events"] if e["event"] == "ground" and e["species"] == case["metal"]]
    if ground["vessel"] != 0 or ground["rate_coupled"] is not True or not math.isclose(
            ground["surface_area_m2"] * 1e4, case["area_cm2"], rel_tol=1e-5):
        raise ValueError("initial simulated area differs from the comparison geometry")
    molar_mass, charge = METALS[case["metal"]]
    initial = ground["solid_moles"]
    if not math.isclose(initial, case["mass_g"] / molar_mass, rel_tol=0, abs_tol=MOLE_TOL):
        raise ValueError("starting metal inventory differs from the specified mass")
    # Each metal atom consumes one acid proton per unit of ionic charge.
    capacity = case["molar"] * DOSE_L * ACID_PROTONS[case["acid"]] / charge
    samples = []
    previous = initial
    measured_values = measured(case)
    # Include the baseline after acid addition. Immediate consumption must
    # not be hidden by restarting the measurement clock after contact.
    snapshots = rows[-len(case["minutes"]) - 1:]
    for row, minute in zip(snapshots, [0, *case["minutes"]], strict=True):
        v, = [v for v in row["bench"]["vessels"] if v["id"] == 0]
        temp = v["temperature"] - 273.15
        if not math.isclose(v["elapsed_seconds"], 60 * minute, abs_tol=1e-6) or not abs(temp - case["temperature_c"]) <= 0.1:
            raise ValueError("time or temperature outside comparison protocol")
        remaining, dissolved = metal_inventory(v, case["metal"], charge)
        if not math.isclose(remaining + dissolved, initial, rel_tol=0, abs_tol=MOLE_TOL):
            raise ValueError("solid and aqueous metal do not balance")
        if dissolved > capacity + MOLE_TOL:
            raise ValueError("metal loss exceeds the acid capacity")
        if remaining > previous + MOLE_TOL or (not minute and dissolved > MOLE_TOL):
            raise ValueError("metal inventory changed outside the measured interval")
        previous = remaining
        if minute:
            samples.append(dict(minutes=minute, celsius=temp, loss_g=case["mass_g"] * (1 - remaining / initial)))
    absolute = "observed_mg_cm2" in case
    if not absolute and (not measured_values[-1] or samples[-1]["loss_g"] <= 0):
        raise ValueError("cannot normalise without two positive endpoints")
    for point, obs in zip(samples, measured_values, strict=True):
        point["model"] = (1000 * point["loss_g"] / case["area_cm2"] if absolute else
                          point["loss_g"] / samples[-1]["loss_g"])
        if obs is None:
            point["excluded"] = "printed mass difference disagrees with reported loss"
        else:
            point["observed"] = obs if absolute else obs / measured_values[-1]
            point["residual"] = point["model"] - point["observed"]
    return dict(reference=case, units="mg/cm2" if absolute else "fraction of endpoint loss",
                samples=samples, model_limits=grade["model_limits"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    corpus = dict(experiments=[experiment(c) for c in cases()])
    ac.run_local(corpus, args.binary, args.out, None, 1)
    source = json.loads((args.out / "local-run.json").read_text(encoding="utf-8"))
    results = []
    for exp in corpus["experiments"]:
        raw = ac._read_result(args.out / (exp["id"] + ".raw.json"), exp["id"], source)
        results.append(compare(exp, raw))
    ac._write_once(args.out / "comparison.json", dict(source=source, series=results,
                   scope="Sensitivity comparisons only. Excluded from acceptance totals and fitting."))


if __name__ == "__main__":
    main()
