#!/usr/bin/env python3
"""Summarise measured errors, frozen expectations and independent chemistry laws."""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from html import escape
import json
import math
from pathlib import Path
import re
import runpy
import tomllib

if __package__:
    from . import acceptance_corpus
else:
    import acceptance_corpus

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def errors(values):
    if not values or not all(type(v) in (float, int) and math.isfinite(v) for v in values):
        raise ValueError("missing or nonfinite observation")
    return {"n": len(values), "rmse": math.sqrt(math.fsum(v*v for v in values) / len(values)),
            "worst": max(map(abs, values))}


def require_success(log, suite):
    if "test result: FAILED" in log or not re.search(r"test result: ok\. [1-9]\d* passed; 0 failed", log):
        raise ValueError(f"missing successful {suite} test result")


def melts(log):
    require_success(log, "melt")
    onsets, published, salts = {}, {}, {}
    residuals, trial, drying = [], [], {}
    for line in log.splitlines():
        # libtest may prepend a test name when run on one thread.
        match = re.search(r"\b(MELT|ZINC|SALT|DRYING) (\{.*\})$", line)
        if not match:
            continue
        row = json.loads(match[2])
        if match[1] == "DRYING":
            key = row["from"] + " → " + row["to"]
            delta = row["model_c"] - row["onset_c"]
            if key in drying or not math.isfinite(delta) or row["mbar"] != 12:
                raise ValueError(f"inconsistent drying comparison: {key}")
            drying[key] = {**row, "delta_K": delta}
        elif match[1] in ("MELT", "ZINC"):
            target = published if match[1] == "ZINC" else onsets
            key = " + ".join(f"{n} g {k}" for k, n in row["mixture"])
            delta = row["found"] - row["measured"]
            if key in target or not math.isfinite(delta) or row["near"] is not (abs(delta) <= 3):
                raise ValueError(f"inconsistent onset: {key}")
            target[key] = {"delta_K": delta, "near": row["near"]}
            if target is onsets:
                target[key]["development"] = row["development"]
        else:
            key = row["id"]
            if key in salts or len(row["errors"]) != len(row["trial"]):
                raise ValueError(f"inconsistent system: {key}")
            salts[key] = {**errors(row["errors"]), "trial": errors(row["trial"])}
            residuals.extend(row["errors"])
            trial.extend(row["trial"])
    if (len(onsets), len(published), len(salts), len(residuals)) != (8, 3, 37, 127):
        raise ValueError("incomplete melt evidence")
    if drying and set(drying) != {"CaCl2·2H2O → CaCl2·H2O", "CaCl2·H2O → CaCl2"}:
        raise ValueError("incomplete drying evidence")
    return {"onsets": onsets, "published_zinc": published, "systems": salts,
            "overall": errors(residuals), "trial": errors(trial), "drying": drying}


def variants(log):
    require_success(log, "held-out")
    rows = {}
    for stem in ("cases", "foundations", "independent", "author"):
        with (ROOT / "tests" / "heldout" / f"{stem}.toml").open("rb") as stream:
            cases = tomllib.load(stream)["case"]
        counts = Counter(case["status"] for case in cases)
        expected = f"{stem}.toml: {counts['holds']} hold, {counts['known-gap']} known gaps"
        if log.count(expected) != 1:
            raise ValueError(f"missing or stale result for {stem}")
        rows[stem] = dict(counts)
    return rows


def check_inventory(folder, cases, spec):
    ids = [c["id"] for c in cases]
    if spec is None:
        # The two original batches identify a contiguous range in the folder name.
        _, first, last = folder.rsplit("-", 2)
        expected = set(range(int(first), int(last) + 1))
        actual = {int(key.split("-", 1)[0]) for key in ids}
    else:
        expected = {c["id"] for c in spec["cases"]}
        actual = set(ids)
    if actual != expected or len(ids) != len(expected):
        raise ValueError(f"case inventory mismatch: {folder}")


def laws(directory):
    """Use the same frozen manifests as run_fleets. Keep each kind separate."""
    fleet = runpy.run_path(str(HERE / "chemistry-audit/run_fleets.py"))
    paths = {directory / folder / "law-checks.json": None for _, folder, _ in fleet["FROZEN"]}
    for _, folder, _, _, manifest in fleet["SERIES"]:
        base = HERE / "chemistry-audit" / (manifest or folder)
        for file in base.glob("*.json"):
            spec = read(file)
            name = spec["family"]
            paths[directory / folder / name / f"{name}-law-checks.json"] = spec
    status = read(directory / "summary.json")
    if status["failed"] or status["families"] != len(paths) - len(fleet["FROZEN"]):
        raise ValueError("fleet incomplete or failed, inspect the raw results")
    if set(directory.rglob("*law-checks.json")) != set(paths):
        raise ValueError("fleet inventory differs from the frozen manifests")
    groups, notices, bindings = {}, {}, set()
    for path, spec in paths.items():
        report, raw = read(path), read(path.parent / "summary.json")
        identity = (raw["commit"], raw["binary_sha256"])
        if not re.fullmatch("[0-9a-f]{40}", identity[0]) or not re.fullmatch("[0-9a-f]{64}", identity[1]):
            raise ValueError(f"missing producer identity: {path}")
        bindings.add(identity)
        if (report.get("commit", identity[0]), report.get("binary_sha256", identity[1])) != identity:
            raise ValueError(f"law report and producer differ: {path}")
        checks = report["checks"]
        check_inventory(path.parent.name, raw["cases"], spec)
        if spec and len(checks) != len(spec["cases"]) + len(spec["relations"]):
            raise ValueError(f"manifest mismatch: {path}")
        if (not checks or report["unmet"] != 0
                or len(checks) != report["passed"] or not all(c["passed"] is True for c in checks)):
            raise ValueError(f"incomplete checks: {path}")
        name = path.parent.relative_to(directory).as_posix()
        groups[name] = dict(Counter(c["kind"] for c in checks))
        notices[name] = {event: sum(case["event_counts"].get(event, 0) > 0 for case in raw["cases"])
                         for event in ("not_yet_modeled", "solver_failed", "hazard_warning")}
        notices[name]["cases"] = len(raw["cases"])
    if len(bindings) != 1:
        raise ValueError("mixed fleet sources or binaries")
    commit, binary = bindings.pop()
    return {"commit": commit, "binary_sha256": binary, "families": groups, "notices": notices}


def audits(records):
    validator = runpy.run_path(str(HERE / "experiment-audit.py"))
    problems = validator["validate"](records, read(validator["SCHEMA"]))
    if problems:
        raise ValueError(problems)
    return dict(Counter(v["verdict"] for r in records for v in r.get("verdicts", [])))


def classroom(directory, fleet=None, *, details=None):
    corpus = read(acceptance_corpus.CORPUS)
    balances = read(acceptance_corpus.CORPUS.with_name("balance-probes-v1.json"))
    endpoints = read(acceptance_corpus.CORPUS.with_name("endpoint-probes-v1.json"))
    report = acceptance_corpus.grade_dir(corpus, directory, diagnostics=balances, endpoints=endpoints)
    if report["run"] == 0:
        raise ValueError("no classroom observations supplied")
    groups = defaultdict(Counter)
    for result in report["results"]:
        groups[result["category"]][result["status"]] += 1
    source = report["local_source"]
    if source and fleet and (source["checkout"] != fleet["commit"]
                             or source["binary_sha256"] != fleet["binary_sha256"]):
        raise ValueError("classroom and fleet use different checkouts or binaries")
    if details is not None:
        details.extend(report["results"])
    return dict(groups), source


def classroom_probes(directory, source, originals):
    """Compare separately graded runs on one identifiable, clean build."""
    corpus = read(acceptance_corpus.CORPUS.with_name("classroom-probes-v1.json"))
    report = acceptance_corpus.grade_dir(corpus, directory)
    other = report["local_source"]
    keys = ("checkout", "binary_sha256", "cargo_lock_sha256")
    if (not source or not other or source["tracked_changes"] is not False
            or other["tracked_changes"] is not False
            or any(not source[k] or source[k] != other[k] for k in keys)):
        raise ValueError("classroom probes require matching clean checkouts, binaries and locks")
    if not report["run"]:
        raise ValueError("no classroom probes supplied")
    parents = {r["id"]: r for r in originals}
    scripts = {r["id"]: r["script"] for r in read(acceptance_corpus.CORPUS)["experiments"]}
    probes = {r["id"]: r for r in corpus["experiments"]}
    for result in report["results"]:
        probe = probes[result["id"]]
        origin = probe["origin"]
        result["origin"] = origin
        result["original_status"] = parents[origin]["status"]
        result["change"] = ("observable" if scripts[origin] == probe["script"]
                            else "dose")
    return report


def render(data):
    parts = ['''<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Kerotakis · Chemistry evidence</title>
<style>body{font:16px/1.5 system-ui;margin:auto;max-width:62rem;padding:1rem;color:#153746}
h2{margin-top:2rem}section{overflow:auto}table{width:100%;border-collapse:collapse}
th,td{text-align:right;padding:.45rem;font-variant-numeric:tabular-nums}
th:first-child,td:first-child{text-align:left}tr:nth-child(even){background:#eff7f7}
pre{white-space:pre-wrap;overflow-wrap:anywhere}input{font:inherit;padding:.45rem}</style>
<h1>Chemistry evidence</h1>
<p>Only supplied evidence is shown. A known gap, refusal or unsupported case earns no credit.
Regression checks and experimental accuracy are reported separately.</p>
<label>Filter rows <input type="search" id="filter"></label>''']

    def table(title, header, rows):
        parts.append(f"<h2>{escape(title)}</h2><section><table><thead><tr>")
        parts.extend(f"<th>{escape(h)}</th>" for h in header)
        parts.append("</tr></thead><tbody>")
        for row in rows:
            parts.append("<tr>")
            for value in row:
                text = f"{value:.3f}" if isinstance(value, float) else str(value)
                parts.append(f"<td>{escape(text)}</td>")
            parts.append("</tr>")
        parts.append("</tbody></table></section>")

    def counts(title, groups, labels):
        table(title, ["Group", *labels], ([k, *(r.get(c, 0) for c in labels)]
                                         for k, r in sorted(groups.items())))

    if m := data.get("melts"):
        table("Onset temperature", ["Mixture", "Use", "Calculated − observed (K)", "Within 3 K"],
              ([k, "development" if r["development"] else "later comparison", r["delta_K"],
                "yes" if r["near"] else "gap"] for k, r in m["onsets"].items()))
        table("Published zinc mixtures · separate comparison", ["Mixture", "Calculated − observed (K)", "Within 3 K"],
              ([k, r["delta_K"], "yes" if r["near"] else "gap"] for k, r in m["published_zinc"].items()))
        if m.get("drying"):
            table("CaCl₂ at 12 mbar · equilibrium estimate and observed heating onset",
                  ["Step", "Model (°C)", "Ramp at 0.1 K/min (°C)", "Difference (K)"],
                  ([k, r["model_c"], r["onset_c"], r["delta_K"]] for k, r in m["drying"].items()))
        rows = sorted(m["systems"].items(), key=lambda item: -item[1]["worst"])
        rows.insert(0, ("All", {**m["overall"], "trial": m["trial"]}))
        table("Log activity product errors", ["Ions, °C, precipitating cation", "n", "RMS", "Worst |error|",
                                             "Research trial RMS", "Trial worst"],
              ([k, r["n"], r["rmse"], r["worst"], r["trial"]["rmse"], r["trial"]["worst"]] for k, r in rows))
    if "variants" in data:
        counts("Variants · author cases are regression controls", data["variants"], ["holds", "known-gap"])
    if probes := data.get("probes"):
        table("Diagnostic probes (excluded from classroom totals)",
              ["Case", "Original", "Change", "Probe", "Result", "Readings"],
              ([r["origin"], r["original_status"], r["change"], r["title"], r["status"],
                r.get("detail") or " · ".join(c["got"] for c in r.get("checks", []))]
               for r in probes["results"]))
        parts.append("<pre>Probe corpus SHA-256 " +
                     escape(probes["local_source"]["corpus_sha256"]) + "</pre>")
    samples = [(r["id"], t) for r in data.get("classroom_cases", []) if r["status"] == "fail"
               for t in r.get("sampled_temperatures", [])]
    samples.extend((r["id"], t) for r in data.get("probes", {}).get("results", [])
                   for t in r.get("sampled_temperatures", []))
    if samples:
        table("Misses and probes · sampled °C by command",
              ["Case", "Vessel", "Lowest", "Highest", "Last seen"],
              ([case, f"v{t['vessel']}", *(f"{t[key]['celsius']:.2f} at #{t[key]['command']}"
                                       for key in ("min", "max", "last"))]
               for case, t in samples))
    if "classroom" in data:
        counts("Classroom expectations", data["classroom"], ["pass", "fail", "refused", "http-error", "not-run"])
        if source := data.get("classroom_source"):
            lines = [f"Runner checkout {source['checkout'] or 'unknown'}",
                     f"Tracked changes {source['tracked_changes']}",
                     f"Binary SHA-256 {source['binary_sha256']}",
                     f"Cargo.lock SHA-256 {source['cargo_lock_sha256'] or 'unavailable'}",
                     f"Corpus SHA-256 {source['corpus_sha256']}"]
            parts.append("<pre>" + escape("\n".join(lines)) + "</pre>")
        if cases := data.get("classroom_cases"):
            gaps = [r for r in cases if r["status"] not in ("pass", "not-run")]
            if gaps:
                table("Classroom misses", ["Case", "Experiment", "Status", "Observed and expected"],
                      ([r["id"], r["title"], r["status"],
                        r.get("detail") or " · ".join(c["got"] for c in r["checks"] if not c["ok"])]
                       for r in gaps))
            for field, stamp, label, title in (
                    ("diagnostics", "diagnostic_sha256", "Balance", "Internal balances"),
                    ("endpoints", "endpoint_sha256", "Endpoint", "Retrospective endpoint controls")):
                rows = [(r, probe) for r in cases for probe in r.get(field, [])]
                if not rows:
                    continue
                table(f"{title} (excluded from classroom totals)",
                      ["Case", "Original", "Diagnostic", "Result", "Readings"],
                      ([r["id"], r["status"], probe["id"], probe["status"],
                        probe.get("detail") or " · ".join(c["got"] for c in probe["checks"])]
                       for r, probe in rows))
                parts.append(f"<pre>{label} corpus SHA-256 " +
                             escape(rows[0][0][stamp]) + "</pre>")
            amounts = [(r, item) for r in cases for check in r["checks"] for item in check.get("dissolved", [])]
            if amounts:
                def number(value):
                    return "unreported" if value is None else f"{value:.5g}"

                table("Dissolved amounts", ["Case", "Species", "Inventory (mol)", "Solution species (mol)",
                                            "Molality (mol/kg)", "Activity", "Activity coefficient"],
                      ([r["id"], item["species"], number(item["inventory_mol"]), number(item["solution_mol"]),
                        number(item.get("molality")), number(item.get("activity")),
                        number(item.get("activity_coefficient"))] for r, item in amounts))
                parts.append("<p>Inventory may include material bound in complexes. Solution amounts use "
                             "molality and solvent mass. Only the original inventory check contributes "
                             "to the grade.</p>")
            extents = [(r["id"], e) for r in gaps for e in r.get("reaction_extents", [])]
            if extents:
                table("Reaction pathways in classroom misses",
                      ["Case", "Command", "Vessel", "Reaction", "Extent (mol)", "Time (s)", "Mean rate (mol/s)"],
                      ([case, e["command"], f"v{e['vessel']}", e["reaction"], f"{e['extent_mol']:.6g}",
                        e["seconds"] if e["seconds"] is not None else "unreported",
                        "unreported" if e["extent_mol_s"] is None else f"{e['extent_mol_s']:.6g}"]
                       for case, e in extents))
                parts.append("<p>Each rate uses the duration of its reaction event. Parallel reactions "
                             "can share the same interval. Multiply extent by the stoichiometric "
                             "coefficient to obtain the amount consumed or produced.</p>")
            limited = [r for r in cases if r.get("model_limits")]
            if limited:
                table("Cases with model limits", ["Case", "Experiment", "Expectation", "Reported limits"],
                      ([r["id"], r["title"], r["status"], ", ".join(r["model_limits"])] for r in limited))
    if "audit" in data:
        table("Audit verdicts", ["Classification", "Count"], sorted(data["audit"].items()))
    if fleet := data.get("fleet"):
        groups = fleet["families"]
        counts("Fleet checks passed, by kind", groups, sorted(set().union(*groups.values())))
        counts("Cases with notices", fleet["notices"],
               ["cases", "not_yet_modeled", "solver_failed", "hazard_warning"])
        parts.append("<pre>" + escape(fleet["commit"] + "\n" + fleet["binary_sha256"]) + "</pre>")
    parts.append('''<script>document.querySelector("#filter").oninput = e => {
      for (const row of document.querySelectorAll("tbody tr"))
        row.hidden = !row.textContent.toLowerCase().includes(e.target.value.toLowerCase());
    };</script></html>''')
    return "\n".join(parts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("melts", "variants", "fleet", "classroom", "probes", "audit"):
        parser.add_argument("--" + key, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    data = {}
    for key, parse in (("melts", melts), ("variants", variants)):
        if path := getattr(args, key):
            data[key] = parse(path.read_text(encoding="utf-8"))
            data[key + "_log_sha256"] = sha256(path.read_bytes()).hexdigest()
    if args.fleet:
        data["fleet"] = laws(args.fleet)
    if args.classroom:
        data["classroom_cases"] = []
        data["classroom"], source = classroom(args.classroom, data.get("fleet"), details=data["classroom_cases"])
        if source:
            data["classroom_source"] = source
    if args.probes:
        if not args.classroom:
            parser.error("--probes requires --classroom")
        data["probes"] = classroom_probes(args.probes, source, data["classroom_cases"])
    if args.audit:
        data["audit"] = audits(read(args.audit))
    if not data:
        parser.error("supply at least one evidence source")
    args.out.mkdir(parents=True, exist_ok=False)
    (args.out / "index.html").write_text(render(data), encoding="utf-8")
    (args.out / "report.json").write_text(json.dumps(data, indent=2, allow_nan=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
