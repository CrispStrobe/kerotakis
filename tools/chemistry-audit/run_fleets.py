#!/usr/bin/env python3
"""Run every frozen chemistry fleet against one `kero` binary, in one process tree.

This used to be 33 hosted jobs of about 20 seconds each, nearly all of it
queueing and checkout. The steps, evidence and checks are unchanged. A failing
fleet does not stop the others; the exit code is 1 if any step failed.

  python3 tools/chemistry-audit/run_fleets.py --binary target/release/kero --out audit-evidence
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path("tools/chemistry-audit")
FROZEN = [("sixth", "sixth-195-218", "SIXTH-BATCH.md"), ("seventh", "seventh-459-488", "SEVENTH-BATCH.md")]
SERIES = [
    ("", "source-fleets", ["generate_source_fleets.py", "generate_source_manifests_b.py"], [], None),
    ("_2", "source-fleets-2",
     ["generate_source_fleets_2a.py", "generate_source_fleets_2b.py", "review_closed_carbon_contract.py"],
     ["source_fleets_2.py", "analyse_source_fleets_2.py", "analyse_source_fleets.py",
      "peroxide_open_boundary.py", "carbonate_closed_equilibrium.py", "review_closed_carbon_contract.py",
      "test_carbonate_closed_equilibrium.py", "generate_source_fleets_2a.py",
      "generate_source_fleets_2b.py", "SOURCE-FLEETS-2.md"], "source-fleets-2-reviewed-20261224"),
    ("_3", "source-fleets-3", ["generate_source_fleets_3.py"],
     ["source_fleets_3.py", "analyse_source_fleets_3.py", "generate_source_fleets_3.py",
      "SOURCE-FLEETS-3.md"], "source-fleets-3"),
]


def run(label, *command):
    result = subprocess.run([sys.executable, *map(str, command)], stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
    return label, result.returncode, result.stdout


def bind(target, names):
    lines = [f"{hashlib.sha256((HERE / n).read_bytes()).hexdigest()}  {HERE / n}\n" for n in names]
    target.write_text("".join(lines), encoding="utf-8")


def frozen(binary, out, name, folder, notes):
    target = out / folder
    steps = [run(f"{name} self-test", HERE / f"analyse_{name}.py", "--self-test"),
             run(f"{name} record", HERE / f"{name}_batch.py", "--binary", binary, "--out", target)]
    if target.is_dir():
        bind(target / "preflight-sha256.txt", [f"{name}_batch.py", f"analyse_{name}.py", notes])
    steps.append(run(f"{name} laws", HERE / f"analyse_{name}.py", target, "--out", target / "law-checks.json"))
    return steps


def family_steps(binary, out, suffix, folder, harness, manifest, family):
    target = out / folder / family
    steps = [run(f"{folder} {family} record", HERE / f"source_fleets{suffix}.py",
                 "--family", family, "--binary", binary, "--out", target)]
    if harness and target.is_dir():
        bind(target / "preflight-sha256.txt", [*harness, f"{manifest}/{family}.json"])
    steps.append(run(f"{folder} {family} laws", HERE / f"analyse_source_fleets{suffix}.py",
                     target, "--family", family, "--out", target / f"{family}-law-checks.json"))
    return steps


def families(suffix):
    sys.path.insert(0, str(HERE.resolve()))
    module = __import__(f"source_fleets{suffix}")
    manifests, _ = module.load_manifests()
    return [m["family"] for m in manifests]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=min(4, os.cpu_count() or 1))
    args = parser.parse_args()
    binary, out = args.binary.resolve(), args.out
    if out.exists() and any(out.iterdir()):
        parser.error(f"{out} is not empty; old evidence would be mixed with new")
    out.mkdir(parents=True, exist_ok=True)
    results, work, count = [], [], 0
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for name, folder, notes in FROZEN:
            work.append(pool.submit(frozen, binary, out, name, folder, notes))
        for suffix, folder, generators, harness, manifest in SERIES:
            results.append(run(f"{folder} validate", HERE / f"source_fleets{suffix}.py", "--validate"))
            results.append(run(f"{folder} self-test", HERE / f"analyse_source_fleets{suffix}.py", "--self-test"))
            results.extend(run(f"{folder} {g}", HERE / g, "--check") for g in generators)
            for family in families(suffix):
                count += 1
                work.append(pool.submit(family_steps, binary, out, suffix, folder, harness, manifest, family))
        for version, saved in (("v1", "carbonate-law-correction-20261112"),
                               ("v2", "carbonate-pair-revision-20261224")):
            results.append(run(f"closed carbonate law {version}",
                               HERE / "test_carbonate_closed_equilibrium.py",
                               f"audits/{saved}", "--law", version))
        for future in work:
            results.extend(future.result())
    for suffix, folder, *_ in SERIES:
        results.append(run(f"{folder} aggregate", HERE / f"aggregate_source_fleets{suffix}.py", out / folder))
    failed = [r for r in results if r[1]]
    for label, code, output in failed:
        print(f"\n=== FAILED ({code}): {label}\n{output[-6000:]}")
    summary = {"families": count, "steps": len(results), "failed": [r[0] for r in failed]}
    (out / "summary.json").write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(summary))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
