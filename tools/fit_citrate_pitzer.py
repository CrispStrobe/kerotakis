#!/usr/bin/env python3
"""Pitzer coefficients of the citrates of sodium and potassium at 25 C.

Reads data/thermo/citrate-water-activity.csv: isopiestic water activities from
the NIST ThermoML archive (the source column is the paper's DOI). Fits beta0
and Cphi by least squares on the water activity. beta1 decides only below
about 0.5 mol/kg: potassium citrate was measured there and fits it too; the
others take the value usual for their charges, and Cphi is left at zero where
it does not improve the fit.

Prints the values written in `complexation::ADDED_ANIONS_PITZER`; --check
fails when they differ.

The acid molecule is not ideal either. Its lambda with itself and with the ions
come from the rows with citric acid beside sodium chloride, nitrate and sulfate;
that with chloride is zero by convention, and the salts' own coefficients are
those of the dataset. The two nitrate and chloride series give 0.072 and 0.076
for the acid with itself. The 106 rows with citric acid beside sodium citrate
are fitted by nothing: the test
`citric_acid_beside_salts_matches_measured_water_activities` holds the engine
against them.
"""
import csv
import math
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "data/thermo/citrate-water-activity.csv"
RUST = ROOT / "crates/kerotakis-phreeqc/src/complexation.rs"
DEBYE = 0.3915
WATER_KG_PER_MOL = 0.0180153
# salt: cation, anion, charge of the anion, beta1 (None: fitted), fit Cphi
SALTS = {
    "K3Citrate": ("K+", "Citrate-3", 3, None, True),
    "Na3Citrate": ("Na+", "Citrate-3", 3, 5.4, True),
    "Na2HCitrate": ("Na+", "H(Citrate)-2", 2, 1.2, False),
    "NaH2Citrate": ("Na+", "H2(Citrate)-", 1, 0.05, False),
}

# salt beside citric acid: charge of the anion, beta0, beta1, Cphi, name of the
# anion. Chloride and sulfate from pitzer.dat, nitrate from the added block.
BESIDE = {
    "NaCl": (1, 0.07534, 0.2769, 0.00148, "Cl-"),
    "NaNO3": (1, 0.003614, 0.2062, -0.0000518, "NO3-"),
    "Na2SO4": (2, 0.0273, 0.956, 0.003418, "SO4-2"),
}


def fit_acid(points):
    """lambda of the acid with itself, Na+, NO3- and SO4-2 (Cl- is zero)."""
    columns, wanted = [], []
    for salt, m, acid, activity in points:
        z, b0, b1, c, _ = BESIDE[salt]
        ions = z + 1
        root = math.sqrt(0.5 * m * (z + z * z))
        osmotic = 1 - z * DEBYE * root / (1 + 1.2 * root)
        osmotic += m * 2 * z / ions * (b0 + b1 * math.exp(-2 * root))
        osmotic += m * m * 2 * z**1.5 / ions * c
        ideal = -WATER_KG_PER_MOL * (ions * m * osmotic + acid)
        columns.append([
            0.5 * acid * acid,
            acid * m * z,
            acid * m if salt == "NaNO3" else 0.0,
            acid * m if salt == "Na2SO4" else 0.0,
        ])
        wanted.append((ideal - math.log(activity)) / (2 * WATER_KG_PER_MOL))
    found, *_ = np.linalg.lstsq(np.array(columns), np.array(wanted), rcond=None)
    error = np.array(columns) @ found - np.array(wanted)
    return found, float(np.abs(error).max()) * 2 * WATER_KG_PER_MOL


def fit(points, z, beta1, with_c):
    ions = z + 1
    columns, wanted, weight = [], [], []
    for m, activity in points:
        root = math.sqrt(0.5 * m * (z + z * z))
        osmotic = -math.log(activity) / (WATER_KG_PER_MOL * ions * m)
        k = 2 * z / ions
        columns.append([m * k, m * k * math.exp(-2 * root), m * m * 2 * z**1.5 / ions])
        wanted.append(osmotic - 1 + z * DEBYE * root / (1 + 1.2 * root))
        # An equal error in the activity weighs on the osmotic coefficient as 1/m.
        weight.append(min(m, 1.0))
    a, y, w = np.array(columns), np.array(wanted), np.array(weight)
    use = [0] + ([1] if beta1 is None else []) + ([2] if with_c else [])
    if beta1 is not None:
        y = y - beta1 * a[:, 1]
    found, *_ = np.linalg.lstsq(a[:, use] * w[:, None], y * w, rcond=None)
    out = [0.0, beta1 or 0.0, 0.0]
    for column, value in zip(use, found):
        out[column] = float(value)
    return out


def written(cation, anion):
    text = RUST.read_text(encoding="utf-8").split("ADDED_ANIONS_PITZER", 1)[1]
    out = []
    for start, stop in (("-B0", "-B1"), ("-B1", "-C0"), ("-C0", "-THETA")):
        block = text.split(start, 1)[1].split(stop, 1)[0]
        row = re.search(re.escape(cation) + r"\s+" + re.escape(anion) + r"\s+(\S+)", block)
        out.append(float(row.group(1)) if row else 0.0)
    return out


def written_lambda(ion):
    text = RUST.read_text(encoding="utf-8").split("ADDED_ANIONS_PITZER", 1)[1]
    block = text.split("-LAMBDA", 1)[1].split('";', 1)[0]
    row = re.search(r"H3\(Citrate\)\s+" + re.escape(ion) + r"\s+(\S+)", block)
    return float(row.group(1)) if row else math.nan


def main():
    points = {}
    beside = []
    with DATA.open(newline="") as handle:
        for row in csv.DictReader(handle):
            if float(row["citric_acid"]) == 0:
                points.setdefault(row["salt"], []).append(
                    (float(row["molality"]), float(row["water_activity"]))
                )
            elif row["salt"] in BESIDE:
                beside.append(
                    (row["salt"],)
                    + tuple(float(row[k]) for k in ("molality", "citric_acid", "water_activity"))
                )
    wrong = False
    for salt, (cation, anion, z, beta1, with_c) in SALTS.items():
        found = fit(points[salt], z, beta1, with_c)
        now = written(cation, anion)
        same = all(abs(a - b) < 1e-4 for a, b in zip(found, now))
        wrong |= not same
        print(salt, *(f"{x:.4f}" for x in found), "" if same else f"written: {now}")
    found, most = fit_acid(beside)
    print(f"H3(Citrate) beside salts: largest error in the activity {most:.4f}")
    for ion, value in zip(("H3(Citrate)", "Na+", "NO3-", "SO4-2"), found):
        now = written_lambda(ion)
        same = abs(now - value) < 1e-4
        wrong |= not same
        print(f"  lambda with {ion} {value:.4f}", "" if same else f"written: {now}")
    if "--check" in sys.argv and wrong:
        sys.exit("the written coefficients are not those of the fit")


if __name__ == "__main__":
    main()
