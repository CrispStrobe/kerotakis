"""Offline foam comparisons. Run from repository root with python3 -m tools.oracle.foam."""
import argparse
import csv
from hashlib import sha256
import json
from math import exp, expm1, fsum, isfinite, pi, sqrt
from pathlib import Path
import re
from statistics import mean

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DATA = HERE / "approved"
# Each admitted digest covers both the schema and every measurement.
APPROVED = {
    "peroxide": ("10.30574/ijsra.2025.15.3.1807",
                 "3c033551c0dc412c3dafd97da0c5df1f02c0d5e1a59e07a20d8ca6c790dd9995"),
    "detergent": ("10.1007/s00397-026-01584-5",
                  "dd05b3dd334a214d00a45d23530998904cb080f7be242c9e9d519511ddea4ee3"),
}


def read(name, directory=DATA):
    if name not in APPROVED:
        raise ValueError("unreviewed dataset")
    raw = (directory / (name + ".csv")).read_bytes().replace(b"\r\n", b"\n")
    if sha256(raw).hexdigest() != APPROVED[name][1]:
        raise ValueError("review changed data and licence before admission")
    return list(csv.DictReader(raw.decode().splitlines()))


def height_error(row, cm):
    """Distance to reported range and membership (including strict censoring)."""
    if not isfinite(cm) or cm < 0:
        raise ValueError("invalid height")
    lo, hi = float(row["lower_cm"]), float(row["upper_cm"])
    return max(0, lo-cm, cm-hi), lo <= cm and (
        cm < hi if row["upper_exclusive"] == "yes" else cm <= hi)


def crossing(points, target_ml):
    """First upward crossing for a linear interpolant. No extrapolation."""
    if not points or not isfinite(target_ml) or target_ml <= 0:
        raise ValueError("invalid endpoint")
    last = -1
    for t, v in points:
        if not (isfinite(t) and isfinite(v) and t >= 0 and t > last and v >= 0):
            raise ValueError("invalid foam trace")
        last = t
    if points[0][1] >= target_ml:
        return points[0][0] if points[0][1] == target_ml else None
    for (a, x), (b, y) in zip(points, points[1:]):
        if x < target_ml <= y:
            return a + (b-a)*(target_ml-x)/(y-x)
    return None


def rmse(errors):
    return sqrt(mean(x*x for x in errors))


def oxygen_data():
    # Parse only the two literal arrays. Fail closed on a schema change.
    source = (ROOT / "web/app/src/lib/oxygenCurve.ts").read_text(encoding="utf-8")
    times = json.loads(re.search(r"export const times = (\[.*?\]);", source)[1])
    rows = re.findall(r"\{ mg: (\d+), ml: (\[.*?\]) \}", source)
    if len(times) != 12 or [m for m, _ in rows] != ["50", "100"]:
        raise ValueError("unexpected worksheet conditions")
    series = [(mg, list(zip(times, json.loads(values), strict=True))) for mg, values in rows]
    if sha256(json.dumps(series).encode()).hexdigest() != (
        "b1a622eba94a525327c6a777b0c4fd3c0b56e7dfd7b032ef349a34848f74b96d"
    ):
        raise ValueError("worksheet changed, review before rescoring")
    return series


def kinetic_fit(points, order):
    """Search positive rate on a fine log grid, independently of the app optimizer."""
    if order not in (1, 2) or len(points) < 3 or any(
        not (isfinite(t) and isfinite(v) and t > 0 and v >= 0) for t, v in points
    ) or any(a >= b or x > y for (a, x), (b, y) in zip(points, points[1:])):
        raise ValueError("invalid oxygen measurements")
    def fraction(x):
        return -expm1(-x) if order == 1 else x/(1+x)

    def cost(u):
        k = exp(u)
        basis = [fraction(t*k) for t, _ in points]
        amplitude = max(points[-1][1], fsum(b*v for b, (_, v) in zip(basis, points))
                        / fsum(b*b for b in basis))
        return fsum((amplitude*b-v)**2 for b, (_, v) in zip(basis, points)), amplitude

    u = min(range(-160, 21), key=lambda i: cost(i/10)[0])/10
    if u in (-16, 2):
        raise ValueError("unresolved rate")
    for digits in range(2, 9):
        u = min((u + i*10**-digits for i in range(-10, 11)), key=lambda z: cost(z)[0])
    amplitude, rate = cost(u)[1], exp(u)
    return rate, amplitude, lambda t: amplitude*fraction(t*rate)


def kinetics(train, test):
    result = {"persistence_ml": rmse(train[-1][1]-v for _, v in test)}
    for order in (1, 2):
        k, a, predict = kinetic_fit(train, order)
        rates = [kinetic_fit(train[:i]+train[i+1:], order)[0] for i in range(len(train))]
        result[str(order)] = dict(rate_s_inv=k, amplitude_ml=a,
                                  deletion_range=[min(rates), max(rates)],
                                  rmse_ml=rmse(predict(t)-v for t, v in test))
    return result


def drainage(age, power):
    """Remaining liquid for dL/dt = -k L^p, t in half-drain times."""
    if power not in (1, 1.5, 2) or not isfinite(age) or age < 0:
        raise ValueError("invalid drainage regime")
    q = power-1
    if not q:
        return 2**(-age)
    return (1+(2**q-1)*age)**(-1/q)


def population(radius_mm, gas_fraction, sigma_mn_m):
    """Equivalent monodisperse bubbles per mL and spherical pressure jump."""
    if not all(isfinite(x) and x > 0 for x in (radius_mm, gas_fraction, sigma_mn_m)) or gas_fraction > 1:
        raise ValueError("invalid bubble population")
    return gas_fraction*1000/(4*pi*radius_mm**3/3), 2*sigma_mn_m/radius_mm


def pipe_flow(radius, length, pressure, yield_pa, consistency, index, cells=512):
    """m³/s for a straight circular neck in SI. Integrate shear rate by parts."""
    if not all(isfinite(x) and x > 0 for x in (radius, length, consistency, index)) or (
        not isfinite(pressure) or not isfinite(yield_pa) or yield_pa < 0 or cells < 1
    ):
        raise ValueError("invalid pipe")
    gradient = abs(pressure)/(2*length)
    if gradient*radius <= yield_pa:
        return 0.
    plug = yield_pa/gradient
    dr = (radius-plug)/cells
    def shell(r):
        return r*r*((gradient*r-yield_pa)/consistency)**(1/index)
    sign = 1 if pressure > 0 else -1
    return sign*pi*dr*fsum(shell(plug+(i+.5)*dr) for i in range(cells))


def detergent_fold(train, sample):
    """Fit on other products. Use only initial measurements from the test product."""
    if sample["id"] in {r["id"] for r in train}:
        raise ValueError("product leakage")
    def scale(row):
        return row["sigma_mN_m"]/row["r32_20_mm"]

    alpha = mean(r["yield_Pa"]/scale(r) for r in train)
    rate = mean((r["r32_30_mm"]**2-r["r32_20_mm"]**2)/10 for r in train)
    r0 = sample["r32_20_mm"]
    radius = sqrt(r0*r0+10*rate)
    n0, pressure = population(r0, sample["gas_fraction"], sample["sigma_mN_m"])
    n1, _ = population(radius, sample["gas_fraction"], sample["sigma_mN_m"])
    return dict(yield_Pa=alpha*scale(sample), baseline_Pa=mean(r["yield_Pa"] for r in train),
                alpha=alpha, rate_mm2_min=rate, radius_mm=radius, pressure_Pa=pressure,
                count_initial_ml=n0, count_final_ml=n1)


def detergents():
    rows = [{key: value if key == "id" else float(value) for key, value in r.items()}
            for r in read("detergent")]
    folds = {}
    for row in rows:
        key = row["id"]
        pred = detergent_fold([r for r in rows if r["id"] != key], row)
        folds[key] = dict(**pred, observed_Pa=row["yield_Pa"], observed_mm=row["r32_30_mm"],
                          baseline_mm=row["r32_20_mm"],
                          within_reported_band=abs(pred["yield_Pa"]-row["yield_Pa"]) <= row["yield_error_Pa"])
    errors = {key: rmse(r[key]-r["observed_"+key.split("_")[-1]] for r in folds.values())
              for key in ("yield_Pa", "baseline_Pa", "radius_mm", "baseline_mm")}
    return dict(products=folds, rmse=errors)


def geometry(spec, cells=128):
    """Midpoint disk stacks using the original drawing stations, bottom to rim."""
    profile = spec["profile"]
    span = profile[0][0]-profile[-1][0]
    def volume(fraction):
        total = 0
        for (y, a), (z, b) in zip(profile, profile[1:]):
            if y <= z or min(a, b) < 0:
                raise ValueError("invalid profile")
            length = min(y-z, max(0, span*fraction - (profile[0][0]-y)))
            step = length/cells
            total += step*fsum((a+(b-a)*step*(i+.5)/(y-z))**2 for i in range(cells))
        return total

    whole = volume(1)
    area = spec["capacity_ml"]/spec["height_cm"]*span*profile[-1][1]**2/whole
    return dict(area_cm2=area, fills=[volume(j/20)/whole for j in range(1, 20)])


def score_local(observations):
    """Compare local predictions with published bounds or a paired timed endpoint."""
    bounds = {r["sample"]: r for r in read("peroxide")}
    scores = []
    if not isinstance(observations, list) or not observations:
        raise ValueError("expected a nonempty JSON array")
    for row in observations:
        if set(row) == {"sample", "predicted_height_cm"}:
            error, hit = height_error(bounds[row["sample"]], row["predicted_height_cm"])
            scores.append(dict(sample=row["sample"], distance_cm=error, within_bounds=hit))
        elif set(row) == {"trace_s_ml", "target_ml", "observed_s"}:
            observed = row["observed_s"]
            if not isfinite(observed) or observed < 0:
                raise ValueError("invalid observed time")
            predicted = crossing(row["trace_s_ml"], row["target_ml"])
            scores.append(dict(predicted_s=predicted,
                               error_s=None if predicted is None else predicted-observed))
        else:
            raise ValueError("unrecognised endpoint or units")
    return scores


def reference_checks(data):
    """Thresholds guard reproducibility, never confer experimental validation."""
    metrics = (
        ("oxygen", "worksheet time split", "50 mg second-order RMSE", "mL",
         data["oxygen"]["50"]["2"]["rmse_ml"], .244),
        ("oxygen", "worksheet time split", "100 mg persistence RMSE", "mL",
         data["oxygen"]["100"]["persistence_ml"], 0),
        ("detergent", "held-out product", "yield RMSE", "Pa",
         data["detergent"]["rmse"]["yield_Pa"], 1.588),
        ("detergent", "held-out product", "radius RMSE", "mm",
         data["detergent"]["rmse"]["radius_mm"], .0515),
    )
    return [dict(source=source, evidence=evidence, metric=metric, unit=unit,
                 value=value, maximum=limit, within_limit=0 <= value <= limit)
            for source, evidence, metric, unit, value, limit in metrics]


def report():
    glasses = json.loads((ROOT / "web/glassware.json").read_text(encoding="utf-8"))
    data = {
        "sources": {key: dict(doi=doi, sha256=digest, licence="CC-BY-4.0")
                    for key, (doi, digest) in APPROVED.items()},
        "worksheet_url": "https://hwcchem.pages.dev/class/F570.pdf",
        "height_bounds_cm": read("peroxide"),
        "oxygen": {m: kinetics(rows[:8], rows[8:]) for m, rows in oxygen_data()},
        "detergent": detergents(),
        "models": {
            "remaining_at_four_half_times": {str(p): drainage(4, p) for p in (1, 1.5, 2)},
            "neck_ml_s": {str(dp): pipe_flow(.007, .04, dp, 10, 1, .7)*1e6
                          for dp in (100, 150, 200)},
            "glass": {key: geometry(spec, 512) for key, spec in glasses.items()},
        },
    }
    data["regressions"] = reference_checks(data)
    return data


def render(data):
    lines = [
        "# Foam oracle dashboard", "",
        "Generated with `python3 -m tools.oracle.foam --write`. "
        "[Evidence, rights and exclusions](../tools/oracle/approved/README.md) · "
        "[Methods and checks](../tools/oracle/README.md#foam-comparisons)", "",
        "## Peroxide", "",
        "Oxygen worksheet, 8 training and 4 later readings per mass. Errors are "
        "RMSE in mL. Rate ranges omit one training point at a time.", "",
        "| MnO₂ (mg) | First order | Second order | Last value | First-order k (1/s) | Deletion range (1/s) |",
        "|---|---|---|---|---|---|",
    ]
    for mg, result in data["oxygen"].items():
        first, second = result["1"], result["2"]
        lo, hi = first["deletion_range"]
        lines.append(f"| {mg} | {first['rmse_ml']:.3f} | {second['rmse_ml']:.3f} | "
                     f"{result['persistence_ml']:.3f} | {first['rate_s_inv']:.5f} | {lo:.5f}–{hi:.5f} |")
    lines += ["", "Five approximate foam heights at about 60 s are available as "
              "bounds only. No matched tissue-specific forecast. No peroxide "
              "foam calibration or time-to-volume score.", "",
              "## Detergents", "",
              "Leave one product out. Each row uses the other three products "
              "to predict yield stress and 30-minute radius from initial properties.", "",
              "| Held out | Yield observed / predicted (Pa) | Within published ± | Radius observed / predicted (mm) |",
              "|---|---|---|---|"]
    for key, row in data["detergent"]["products"].items():
        lines.append(f"| {key} | {row['observed_Pa']:.1f} / {row['yield_Pa']:.2f} | "
                     f"{'yes' if row['within_reported_band'] else 'no'} | "
                     f"{row['observed_mm']:.4f} / {row['radius_mm']:.4f} |")
    e = data["detergent"]["rmse"]
    lines += ["", f"Yield RMSE {e['yield_Pa']:.3f} Pa against {e['baseline_Pa']:.3f} Pa "
              f"for the training mean. Radius RMSE {e['radius_mm']:.4f} mm against "
              f"{e['baseline_mm']:.4f} mm for persistence. Four products from one "
              "study give a transfer diagnostic, with no external replication.", "",
              "## Numerical checks", "",
              "These are model predictions. No experimental accuracy implied.", ""]
    models = data["models"]
    for p, fraction in models["remaining_at_four_half_times"].items():
        lines.append(f"- Liquid remaining after four half-drain times for p = {p} is {fraction:.2%}.")
    for dp, flow in models["neck_ml_s"].items():
        lines.append(f"- Example neck at {dp} Pa differential passes {flow:.3f} mL/s.")
    lines.append(f"- {len(models['glass'])} profiles with 19 internal heights each, "
                 "plus opening areas, have independent disk-integration targets.")
    return "\n".join(lines)+"\n"


def artifacts(data):
    glass = {kind: dict(area_cm2=round(row["area_cm2"], 10),
                        fills=[round(f, 10) for f in row["fills"]])
             for kind, row in data["models"]["glass"].items()}
    expected = dict(glass=glass, liquid_ratio=data["models"]["remaining_at_four_half_times"]["1"],
                    rates={m: round(row["1"]["rate_s_inv"], 9) for m, row in data["oxygen"].items()})
    return {ROOT / "docs/FOAM-ORACLES.md": render(data),
            DATA / "geometry-kinetics.json": json.dumps(expected, indent=2,
                allow_nan=False) + "\n"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--write", action="store_true")
    modes.add_argument("--check", action="store_true")
    modes.add_argument("--score", type=Path, help="local endpoint comparisons only")
    args = parser.parse_args()
    if args.score:
        print(json.dumps(score_local(json.loads(args.score.read_text(encoding="utf-8"))),
                         indent=2, allow_nan=False))
        raise SystemExit(0)
    data = report()
    if args.check and not all(row["within_limit"] for row in data["regressions"]):
        raise SystemExit("oracle regression threshold exceeded")
    if args.write or args.check:
        for path, content in artifacts(data).items():
            if args.write:
                path.write_text(content, encoding="utf-8")
            elif path.read_text(encoding="utf-8") != content:
                raise SystemExit(f"stale oracle output: {path.name}")
    else:
        print(json.dumps(data, indent=2, allow_nan=False))
