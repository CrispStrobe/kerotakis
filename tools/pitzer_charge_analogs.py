"""Median Pitzer coefficients by charge type, and how well they stand in for a salt's own.

The numbers of `crates/kerotakis-phreeqc/src/charge_analogs.rs`. Input is the
property database of pyEQL (`pyeql_db.json`, LGPL), which tabulates May et al.,
J. Chem. Eng. Data 2011, 56, 5066. Each salt is predicted from the medians of
the others of its type and compared with its own mean activity coefficient.

Usage: python -I tools/pitzer_charge_analogs.py pyeql_db.json
"""

import collections
import json
import math
import re
import statistics
import sys

DEBYE_HUCKEL = 0.3915
B = 1.2
ANIONS = {
    "Cl": 1, "Br": 1, "I": 1, "F": 1, "NO3": 1, "ClO4": 1, "ClO3": 1, "BrO3": 1,
    "SCN": 1, "OH": 1, "NO2": 1, "HCOO": 1, "HCO3": 1, "H2PO4": 1, "SO4": 2,
    "CO3": 2, "HPO4": 2, "S2O3": 2, "CrO4": 2, "PO4": 3,
}  # fmt: skip
REORDERED = {"H4IN": "NH4I", "H4BrN": "NH4Br"}


def ions(formula):
    """(cations, anions, cation charge, anion charge) of a salt, or None."""
    formula = formula.replace("(aq)", "")
    formula = REORDERED.get(formula, formula)
    match = re.match(r"^(\(NH4\)|NH4|[A-Z][a-z]?)(\d?)(.*)$", formula)
    if not match:
        return None
    cations, anion, anions = int(match[2] or 1), match[3], 1
    if group := re.match(r"^\((.*)\)(\d)$", anion):
        anion, anions = group[1], int(group[2])
    elif halide := re.match(r"^(Cl|Br|I|F)(\d?)$", anion):
        anion, anions = halide[1], int(halide[2] or 1)
    charge = ANIONS.get(anion)
    if not charge or anions * charge % cations:
        return None
    return cations, anions, anions * charge // cations, charge


def ln_gamma(salt, values, molality):
    cations, anions, plus, minus = salt
    total = cations + anions
    root = math.sqrt(0.5 * molality * (cations * plus**2 + anions * minus**2))
    x = 2 * root
    electric = -DEBYE_HUCKEL * (root / (1 + B * root) + 2 / B * math.log(1 + B * root))
    second = 2 * values[0] + 2 * values[1] / x**2 * (1 - (1 + x - x * x / 2) * math.exp(-x))
    third = 1.5 * values[2]
    return (
        plus * minus * electric
        + molality * 2 * cations * anions / total * second
        + molality**2 * 2 * (cations * anions) ** 1.5 / total * third
    )


def medians(salts):
    return [statistics.median(values[i] for _, _, values, _ in salts) for i in range(3)]


def main():
    with open(sys.argv[1], encoding="utf-8") as handle:
        rows = json.load(handle)
    types = collections.defaultdict(dict)
    for row in rows:
        own = (row.get("model_parameters") or {}).get("activity_pitzer") or {}
        salt = ions(row["formula"])
        if not own.get("Beta0") or not salt or salt[2:] == (2, 2):
            continue
        b0, b1, c0, limit = (
            float(own[key]["value"].split()[0]) for key in ("Beta0", "Beta1", "Cphi", "Max_C")
        )
        types[salt[2:]].setdefault(row["formula"], (row["formula"], salt, (b0, b1, c0), limit))
    for kind, found in sorted(types.items()):
        salts = list(found.values())
        print(kind, len(salts), "salts, B0 B1 C0:", [round(v, 4) for v in medians(salts)])
        for molality in (0.5, 1, 3):
            with_median, with_none = [], []
            for name, salt, values, limit in salts:
                others = [other for other in salts if other[0] != name]
                if limit < molality or len(others) < 2:
                    continue
                truth = ln_gamma(salt, values, molality)
                for errors, guess in ((with_median, medians(others)), (with_none, (0, 0, 0))):
                    errors.append(abs(ln_gamma(salt, guess, molality) - truth) / math.log(10))
            if with_median:
                print(
                    f"  {molality} mol/kg, {len(with_median)} salts: misses log10 by"
                    f" {statistics.median(with_median):.2f} (worst {max(with_median):.2f}),"
                    f" with none {statistics.median(with_none):.2f} (worst {max(with_none):.2f})"
                )


if __name__ == "__main__":
    main()
