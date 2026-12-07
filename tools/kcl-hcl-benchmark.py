#!/usr/bin/env python3
"""Evaluate KCl saturation in the ternary HCl–KCl–water system.

Read-only benchmark for future engine acceptance. The measurements are
solution mass percentages from Table B-4 of Noble, Shanks and Bauer (1985),
U.S. Bureau of Mines RI 8991, page 17. CDC identifies the report as public domain.
https://stacks.cdc.gov/view/cdc/10707
"""

from __future__ import annotations

import argparse
from bisect import bisect_left
from collections.abc import Mapping, Sequence
import json
import math
from statistics import mean


HCL_G_PER_MOL = 36.461
KCL_G_PER_MOL = 74.5513

# Each row is (mass percent HCl, mass percent KCl) in the saturated solution.
SATURATION_MASS_PERCENT = {
    20.0: (
        (0.0, 25.5), (2.8, 20.8), (6.0, 15.9), (9.6, 11.0), (12.8, 7.1),
        (16.7, 4.8), (21.5, 2.5), (23.8, 2.0), (25.7, 1.7), (27.8, 1.3),
        (29.7, 1.1), (31.5, 1.1), (33.7, 1.1), (35.7, 1.1), (38.2, 1.2),
        (39.1, 1.3),
    ),
    40.0: (
        (0.0, 28.4), (2.9, 23.9), (5.9, 19.2), (9.1, 14.3), (12.2, 10.7),
        (16.3, 6.7), (20.0, 4.3), (24.4, 2.7), (27.6, 2.2), (30.8, 1.7),
        (32.4, 1.6), (33.8, 1.6), (35.0, 1.5), (36.0, 1.6), (36.5, 1.7),
    ),
    60.0: (
        (0.0, 31.0), (2.5, 26.8), (5.2, 23.0), (8.2, 18.5), (10.9, 14.9),
        (14.1, 11.1), (16.9, 8.6), (19.5, 6.7), (21.8, 5.3), (24.1, 4.3),
        (26.5, 3.5), (30.4, 2.6),
    ),
}


# Potter & Clynne (1980), Table II, https://doi.org/10.1021/je60084a015.
# Unambiguous overlapping observations, in °C and mass percent in the
# saturated solution. These points are held out of the interpolator.
POTTER_CLYNNE_CHECKS = (
    (24.86, 4.02, 19.61), (58.75, 3.75, 24.97),
    (23.89, 8.70, 12.97), (39.51, 8.46, 15.43),
    (24.88, 13.88, 7.49), (53.92, 13.24, 11.71),
    (25.93, 19.21, 3.93), (40.96, 18.94, 5.29),
)


def solution_molalities(hcl_percent: float, kcl_percent: float) -> tuple[float, float]:
    water_kg = (100 - hcl_percent - kcl_percent) / 1000
    return hcl_percent / HCL_G_PER_MOL / water_kg, kcl_percent / KCL_G_PER_MOL / water_kg


def interpolate(points: list[tuple[float, float]], value: float) -> float | None:
    if not math.isfinite(value) or not points[0][0] <= value <= points[-1][0]:
        return None
    upper = bisect_left(points, value, key=lambda point: point[0])
    x1, y1 = points[upper]
    if x1 == value:
        return y1
    x0, y0 = points[upper - 1]
    return y0 + (y1 - y0) * (value - x0) / (x1 - x0)


def saturation_molality(
    hcl_molal: float,
    temperature_c: float,
    table: Mapping[float, Sequence[tuple[float, float]]] = SATURATION_MASS_PERCENT,
) -> float | None:
    temperatures = sorted(table)
    if not math.isfinite(temperature_c) or not temperatures[0] <= temperature_c <= temperatures[-1]:
        return None
    upper = bisect_left(temperatures, temperature_c)
    relevant = [temperatures[upper]]
    if temperature_c != temperatures[upper]:
        relevant.insert(0, temperatures[upper - 1])
    points = []
    for temperature in relevant:
        curve = [solution_molalities(*row) for row in table[temperature]]
        value = interpolate(curve, hcl_molal)
        if value is None:
            return None
        points.append((temperature, value))
    return interpolate(points, temperature_c)


def cross_check() -> dict:
    rows = []
    for temperature, hcl_percent, kcl_percent in POTTER_CLYNNE_CHECKS:
        acid, observed = solution_molalities(hcl_percent, kcl_percent)
        prediction = saturation_molality(acid, temperature)
        if prediction is None:
            raise ValueError(
                f"Potter–Clynne check outside interpolation domain: {acid:g} mol/kg at {temperature:g} °C"
            )
        rows.append({
            "temperature_c": temperature,
            "hcl_mol_per_kg_water": acid,
            "observed_kcl_mol_per_kg_water": observed,
            "interpolated_kcl_mol_per_kg_water": prediction,
            "relative_error_percent": 100 * (prediction - observed) / observed,
        })
    absolute_errors = [abs(row["relative_error_percent"]) for row in rows]
    return {
        "source": "Potter and Clynne (1980), Table II, DOI 10.1021/je60084a015",
        "mean_absolute_relative_error_percent": mean(absolute_errors),
        "maximum_absolute_relative_error_percent": max(absolute_errors),
        "observations": rows,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hcl-molal", type=float, help="HCl moles per kg water")
    parser.add_argument("--temperature-c", type=float)
    parser.add_argument("--kcl-molal", type=float, help="Total KCl moles per kg water")
    parser.add_argument(
        "--cross-check",
        action="store_true",
        help="Compare with independent Potter–Clynne measurements",
    )
    args = parser.parse_args()
    if args.cross_check:
        if any(value is not None for value in (args.hcl_molal, args.temperature_c, args.kcl_molal)):
            parser.error("--cross-check runs without point evaluation arguments")
        print(json.dumps(cross_check(), indent=2, allow_nan=False))
        return
    if args.hcl_molal is None or args.temperature_c is None:
        parser.error("point evaluation requires --hcl-molal and --temperature-c")
    if args.kcl_molal is not None and (not math.isfinite(args.kcl_molal) or args.kcl_molal < 0):
        parser.error("--kcl-molal must be finite and nonnegative")
    limit = saturation_molality(args.hcl_molal, args.temperature_c)
    report = {
        "source": "Noble, Shanks and Bauer (1985), RI 8991, Table B-4",
        "temperature_c": args.temperature_c if math.isfinite(args.temperature_c) else None,
        "hcl_mol_per_kg_water": args.hcl_molal if math.isfinite(args.hcl_molal) else None,
        "kcl_saturation_mol_per_kg_water": limit,
    }
    if limit is None:
        report["status"] = "outside-measured-domain"
    else:
        report["status"] = "interpolated-solubility"
        if args.kcl_molal is not None:
            report["kcl_total_mol_per_kg_water"] = args.kcl_molal
            report["kcl_above_saturation_mol_per_kg_water"] = max(0.0, args.kcl_molal - limit)
    print(json.dumps(report, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
