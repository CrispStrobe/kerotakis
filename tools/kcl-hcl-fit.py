#!/usr/bin/env python3
"""Fit and evaluate a reduced KCl saturation model using NumPy.

The fitted concentration product combines observable salt effects in the
ternary solution. It provides no individual ion activities or enthalpy.
"""

from __future__ import annotations

import argparse
import csv
from importlib.util import module_from_spec, spec_from_file_location
import json
import math
from pathlib import Path
from statistics import mean

import numpy as np


SPEC = spec_from_file_location("kcl_hcl_benchmark", Path(__file__).with_name("kcl-hcl-benchmark.py"))
assert SPEC is not None and SPEC.loader is not None
benchmark = module_from_spec(SPEC)
SPEC.loader.exec_module(benchmark)


def split_measurements():
    training = {}
    held_out = []
    for temperature, rows in benchmark.SATURATION_MASS_PERCENT.items():
        training[temperature] = []
        for index, row in enumerate(rows, start=1):
            if index % 3 == 0 and index < len(rows):
                acid, salt = benchmark.solution_molalities(*row)
                held_out.append((temperature, acid, salt))
            else:
                training[temperature].append(row)
    return training, held_out


def features(acid, temperature):
    x = acid / 10
    t = (temperature - 40) / 20
    return (x, x**2, x**3, x * t)


def fit(training):
    water_products = []
    design = []
    response = []
    for temperature, rows in sorted(training.items()):
        water_salt = benchmark.solution_molalities(*rows[0])[1]
        log_water_product = 2 * math.log(water_salt)
        water_products.append((temperature, log_water_product))
        for row in rows[1:]:
            acid, salt = benchmark.solution_molalities(*row)
            design.append(features(acid, temperature))
            response.append(math.log(salt * (acid + salt)) - log_water_product)
    coefficients, _, rank, _ = np.linalg.lstsq(design, response, rcond=None)
    if rank != len(coefficients):
        raise ValueError("the training data cannot identify all fitted coefficients")
    return coefficients, water_products


def salt_from_product(acid, product):
    return 2 * product / (math.hypot(acid, 2 * math.sqrt(product)) + acid)


def predictions(temperature, acid, training, model):
    baseline = benchmark.saturation_molality(acid, temperature, training)
    if baseline is None:
        return None
    coefficients, water_products = model
    log_water_product = benchmark.interpolate(water_products, temperature)
    correction = np.dot(coefficients, features(acid, temperature))
    return {
        "common_ion_only": salt_from_product(acid, math.exp(log_water_product)),
        "training_interpolation": baseline,
        "concentration_product_fit": salt_from_product(acid, math.exp(log_water_product + correction)),
    }


def compare(observations, training, model):
    rows = []
    for temperature, acid, salt in observations:
        estimates = predictions(temperature, acid, training, model)
        rows.append({
            "temperature_c": temperature,
            "hcl_mol_per_kg_water": acid,
            "observed_kcl_mol_per_kg_water": salt,
            "predictions": estimates,
            "relative_error_percent": {
                key: 100 * (value - salt) / salt for key, value in estimates.items()
            } if estimates else None,
        })
    in_domain = [row for row in rows if row["predictions"] is not None]

    def error_summary(samples):
        if not samples:
            return {}
        return {
            key: {
                "mean_absolute_relative_error_percent": mean(
                    abs(row["relative_error_percent"][key]) for row in samples
                ),
                "maximum_absolute_relative_error_percent": max(
                    abs(row["relative_error_percent"][key]) for row in samples
                ),
            }
            for key in samples[0]["predictions"]
        }

    high_acid = [row for row in in_domain if row["hcl_mol_per_kg_water"] > 8]
    return {
        "in_domain": len(in_domain),
        "outside_domain": len(rows) - len(in_domain),
        "error": error_summary(in_domain),
        "high_acid_count": len(high_acid),
        "high_acid_error": error_summary(high_acid),
        "observations": rows,
    }


def reference_measurements(path):
    with path.open(encoding="utf-8", newline="") as stream:
        for index, row in enumerate(csv.DictReader(stream), start=2):
            try:
                temperature, acid, salt = (
                    float(row[key]) for key in ("temperature_c", "hcl_molal", "kcl_molal")
                )
                if not all(map(math.isfinite, (temperature, acid, salt))) or acid < 0 or salt <= 0:
                    raise ValueError
            except (KeyError, TypeError, ValueError):
                raise ValueError(
                    f"{path}:{index}: expected finite temperature, nonnegative HCl and positive KCl"
                ) from None
            yield temperature, acid, salt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--reference-csv",
        type=Path,
        help="Additional observations with temperature_c,hcl_molal,kcl_molal columns",
    )
    args = parser.parse_args()
    training, test_data = split_measurements()
    model = fit(training)
    potter = [(t, *benchmark.solution_molalities(a, s)) for t, a, s in benchmark.POTTER_CLYNNE_CHECKS]
    report = {
        "training_count": sum(map(len, training.values())),
        "coefficients": dict(zip(("acid", "acid_squared", "acid_cubed", "acid_temperature"), model[0])),
        "bureau_held_out": compare(test_data, training, model),
        "potter_clynne": compare(potter, training, model),
        "bench_case_25_c": predictions(25, 15.8006, training, model),
    }
    if args.reference_csv is not None:
        report["additional_reference"] = compare(reference_measurements(args.reference_csv), training, model)
    print(json.dumps(report, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
