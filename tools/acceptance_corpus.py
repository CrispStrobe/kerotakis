#!/usr/bin/env python3
"""Live acceptance corpus: lint, run against an API, grade, report.

The corpus (data/acceptance/acceptance-corpus-v1.json) holds lab scripts with
REAL-WORLD expected outcomes, each with a tolerance and a source. The pass rate
per category is the bench's physical-correctness metric (target > 95 %).
Expectations follow the physics; they are never relaxed to match the engine.

    acceptance_corpus.py lint   [--corpus F] [SCRIPT.lab ...]
    acceptance_corpus.py run    --base URL --out DIR [--key-file F] [--only ID,...]
    acceptance_corpus.py local  --binary target/debug/kero --out DIR [--only ID,...]
    acceptance_corpus.py wall-probes --out FILE [--only ID,...]
    acceptance_corpus.py grade  --out DIR [--json REPORT.json] [--explain] [--diagnostics FILE]

`run` stores one raw response per experiment (DIR/<id>.raw.json) and never
re-sends an experiment whose raw file exists. `grade` is offline. The API key
is read from a JSON file ({"key": ...}) or the KEROTAKIS_API_KEY environment
variable; it is never printed.

Vessel numbering: `v1` exists at the start and each `new` adds the next one;
an expectation's `vessel: N` is the same N-th vessel (API vessel id N-1).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from collections import defaultdict
from pathlib import Path

if __package__:
    from .acceptance_corpus_graders import (
        GRADERS,
        MINERALS,
        _complete_solution,
        _events,
        _finite,
        _in,
        _moles,
        _net_change,
        _range,
        _selected_events,
        _selector_error,
        _solution_row,
        _valid_snapshots,
        _vessel_at,
        _words,
        dissolved_amounts,
        energy_budget,
        g_activity_cell,
        g_colour,
        g_copper_cell,
        g_decomposition_balance,
        g_event,
        g_flame,
        g_free_ion,
        g_gas,
        g_ph,
        g_reaction_balance,
        g_solution_balance,
        g_species,
        g_temperature,
        g_titration,
        g_voltage,
        reaction_extents,
        sampled_temperatures,
    )
else:
    from acceptance_corpus_graders import (  # type: ignore[import-not-found]
        GRADERS,
        MINERALS,
        _complete_solution,
        _events,
        _finite,
        _in,
        _moles,
        _net_change,
        _range,
        _selected_events,
        _selector_error,
        _solution_row,
        _valid_snapshots,
        _vessel_at,
        _words,
        dissolved_amounts,
        energy_budget,
        g_activity_cell,
        g_colour,
        g_copper_cell,
        g_decomposition_balance,
        g_event,
        g_flame,
        g_free_ion,
        g_gas,
        g_ph,
        g_reaction_balance,
        g_solution_balance,
        g_species,
        g_temperature,
        g_titration,
        g_voltage,
        reaction_extents,
        sampled_temperatures,
    )

ROOT = Path(__file__).resolve().parent.parent
CORPUS = ROOT / "data" / "acceptance" / "acceptance-corpus-v1.json"
API_APP = ROOT / "services" / "rest_api" / "app.py"

# ── lint ────────────────────────────────────────────────────────────────


def api_verbs(app: Path = API_APP) -> frozenset[str]:
    """The API command subset, read from the service's own VERBS literal."""
    text = app.read_text(encoding="utf-8")
    m = re.search(r'VERBS = frozenset\((.*?)\.split\(\)\)', text, re.S)
    if not m:
        raise SystemExit("cannot find VERBS in services/rest_api/app.py")
    words = "".join(re.findall(r'"([^"]*)"', m.group(1)))
    return frozenset(words.split())


def commands(script: str) -> list[str]:
    """Command lines as the API counts them (comments stripped)."""
    out = []
    for line in script.splitlines():
        cmd = re.split(r"(?<!\S)#", line, maxsplit=1)[0].strip()
        if cmd:
            out.append(cmd)
    return out


VESSEL = re.compile(r"^v(\d+)$")
# Arguments the API itself requires (services/rest_api/app.py rejects fewer).
MIN_ARGS = {"evaporate": 2}


def lint_script(script: str, verbs: frozenset[str]) -> list[str]:
    """Problems that make a script meaningless before it runs: an unknown
    verb, a vessel used before it is created, a created vessel never used."""
    problems = []
    declared = 1
    used: set[int] = set()
    for n, line in enumerate(commands(script), 1):
        words = line.split()
        verb = words[0]
        if verb not in verbs:
            problems.append(f"command {n}: unknown verb '{verb}'")
            continue
        if verb == "new":
            declared += 1
            continue
        need = MIN_ARGS.get(verb)
        if need and len(words) - 1 < need:
            problems.append(f"command {n}: `{verb}` needs {need} argument(s), e.g. "
                            f"`evaporate v1 1` (vessel and fraction)")
        for w in words[1:]:
            m = VESSEL.match(w)
            if m:
                v = int(m.group(1))
                if v < 1 or v > declared:
                    problems.append(f"command {n}: vessel v{v} is used before it is created "
                                    f"({declared} vessel(s) exist; add `new <label>`)")
                used.add(v)
    for v in range(2, declared + 1):
        if v not in used:
            problems.append(f"vessel v{v} is created by `new` but never used "
                            f"(the script probably meant v{v} where it wrote another vessel)")
    return problems


def lint_corpus(corpus: dict, verbs: frozenset[str]) -> list[str]:
    problems = []
    seen = set()
    for e in corpus["experiments"]:
        if e["id"] in seen:
            problems.append(f"{e['id']}: duplicate id")
        seen.add(e["id"])
        for p in lint_script(e["script"], verbs):
            problems.append(f"{e['id']}: {p}")
        count = len(commands(e["script"]))
        if not e.get("expect"):
            problems.append(f"{e['id']}: no expectations")
        for x in e.get("expect", []):
            if not x.get("source"):
                problems.append(f"{e['id']}: expectation {x.get('type')} has no source")
            if problem := _selector_error(x, count):
                problems.append(f"{e['id']}: {problem}")
            if x["type"] not in GRADERS:
                problems.append(f"{e['id']}: unknown expectation type {x['type']}")
    return problems

# ── grading ─────────────────────────────────────────────────────────────


def grade_one(exp: dict, raw: dict | None) -> dict:
    """Grade one experiment. It passes only if the run completed (exit 0) and
    every expectation holds."""
    if raw is None:
        return {"id": exp["id"], "status": "not-run", "checks": []}
    if not isinstance(raw, dict):
        return {"id": exp["id"], "status": "http-error", "detail": "invalid envelope", "checks": []}
    if raw.get("status") != 200:
        return {"id": exp["id"], "status": "http-error", "detail": f"HTTP {raw.get('status')}",
                "checks": []}
    try:
        body = json.loads(raw.get("body"))
        if not isinstance(body, dict):
            raise ValueError("invalid result")
    except (TypeError, ValueError):
        return {"id": exp["id"], "status": "http-error", "detail": "body is not a JSON object", "checks": []}
    if body.get("execution_status") != "completed" or body.get("exit_status") != 0 \
            or not body.get("observations"):
        detail = json.dumps(body.get("diagnostics") or body.get("execution_status"))[:300]
        return {"id": exp["id"], "status": "refused", "detail": detail, "checks": []}
    rows = body["observations"]
    if (not isinstance(rows, list) or
            ("script" in exp and len(rows) != len(commands(exp["script"]))) or
            any(not isinstance(row, dict) or not isinstance(row.get("events"), list)
                or not all(isinstance(event, dict) and
                           (event.get("vessel") is None or
                            (type(event["vessel"]) is int and event["vessel"] >= 0))
                           for event in row["events"])
                or not isinstance(row.get("bench"), dict)
                or not _valid_snapshots(row["bench"].get("vessels")) for row in rows)):
        return {"id": exp["id"], "status": "refused", "detail": "invalid or incomplete observations",
                "checks": []}
    if any(event.get("event") == "solver_failed" for event in _events(body)):
        return {"id": exp["id"], "status": "refused", "detail": "solver failed", "checks": []}
    for line, row in zip(commands(exp.get("script", "")), rows):
        words = line.split()
        if words[0] == "wall" and not any(
                e.get("event") == "wall_calibrated" and type(e.get("vessel")) is int
                and f"v{e['vessel'] + 1}" == words[1] for e in row["events"]):
            return {"id": exp["id"], "status": "refused", "detail": "missing wall calibration",
                    "checks": []}
    checks = []
    for x in exp["expect"]:
        amounts = []
        try:
            if problem := _selector_error(x, len(rows)):
                raise ValueError(problem)
            # Bound every grader, including event scans, to the same prefix.
            # Solver failures still invalidate the whole run above.
            window = {**body, "observations": rows[:x.get("at_command")]}
            ok, got = GRADERS[x["type"]](window, x)
            if (x["type"] == "species" and x.get("phase") == "aqueous") or x["type"] == "solution_balance":
                vessel = _vessel_at(body, x)
                if vessel and "contents" in vessel:
                    names = list(x["components"]) if x["type"] == "solution_balance" else x["species"]
                    amounts = dissolved_amounts(vessel, names)
        except (AttributeError, KeyError, IndexError, TypeError, ValueError, OverflowError) as err:
            ok, got = False, f"grader error: {err!r}"
        checks.append({"type": x["type"], "ok": bool(ok), "got": got})
        if amounts:
            checks[-1]["dissolved"] = amounts
    status = "pass" if checks and all(c["ok"] for c in checks) else "fail"
    boundaries = sorted({str(event.get("cause") or "unspecified") for event in _events(body)
                         if event.get("event") == "not_yet_modeled"})
    return {"id": exp["id"], "status": status, "checks": checks, "model_limits": boundaries,
            "reaction_extents": reaction_extents(rows),
            "sampled_temperatures": sampled_temperatures(rows), "energy_budget": energy_budget(rows)}


def _digest(record: dict) -> str:
    data = json.dumps(record, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(data.encode()).hexdigest()


def _file_hash(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def _local_source(corpus: dict, binary: Path) -> dict:
    # The checkout identifies the runner, not the build history of an
    # externally supplied executable. Identify the latter by its bytes.
    try:
        revision = subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "--verify", "HEAD"],
            text=True, stderr=subprocess.DEVNULL).strip()
        dirty = bool(subprocess.check_output(
            ["git", "-C", str(ROOT), "status", "--porcelain", "--untracked-files=no"],
            stderr=subprocess.DEVNULL))
    except (OSError, subprocess.CalledProcessError):
        revision = dirty = None
    lock = ROOT / "Cargo.lock"
    return {"schema": 1, "mode": "local", "checkout": revision, "tracked_changes": dirty,
            "binary_sha256": _file_hash(binary),
            "cargo_lock_sha256": _file_hash(lock) if lock.exists() else None,
            "corpus_sha256": _digest(corpus)}


def _write_once(path: Path, record: dict) -> None:
    with path.open("x", encoding="utf-8") as handle:
        json.dump(record, handle, indent=1)


def _read_result(path: Path, case: str, source: dict | None) -> dict:
    raw = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, dict):
        raise ValueError(f"{path.name} has an invalid envelope")
    if source is not None:
        if raw.get("case") != case or raw.get("source_sha256") != _digest(source):
            raise ValueError(f"{path.name} does not match the recorded local run")
    elif "source_sha256" in raw:
        raise ValueError(f"{path.name} is missing its local run manifest")
    return raw


def _selection(corpus: dict, only: set[str] | None) -> list[dict]:
    cases = corpus["experiments"]
    ids = {e["id"] for e in cases}
    if len({i.casefold() for i in ids}) != len(cases) or not all(re.fullmatch(r"[a-zA-Z0-9_-]+", i) for i in ids):
        raise ValueError("experiment ids must be unique and filename-safe")
    if only and not only <= ids:
        raise ValueError(f"unknown experiment ids: {sorted(only - ids)}")
    return [e for e in cases if not only or e["id"] in only]


def wall_probes(corpus: dict, only: set[str] | None = None) -> dict:
    """Independent, local sensitivity runs. Preserve each original observation
    point even when calibration adds a command before it."""
    probes = []
    for case in _selection(corpus, only):
        lines = commands(case["script"])
        if any(line.split()[0] in {"wall", "remove"} for line in lines):
            raise ValueError(f"{case['id']}: need uncalibrated, consecutively numbered vessels")
        if problems := lint_script(case["script"], api_verbs()):
            raise ValueError(f"{case['id']}: {problems}")
        vessel = 1
        script = ["wall v1 auto"]
        index = {}
        for step, line in enumerate(lines, 1):
            script.append(line)
            index[step] = len(script)
            if line.split()[0] == "new":
                vessel += 1
                script.append(f"wall v{vessel} auto")
        checks = []
        for original in case["expect"]:
            check = dict(original)
            if "at_command" in check:
                if check["at_command"] not in index:
                    raise ValueError(f"{case['id']}: invalid observation step")
                check["at_command"] = index[check["at_command"]]
            checks.append(check)
        probes.append({**case, "id": case["id"] + "_wall", "origin": case["id"],
                       "title": case["title"] + " (estimated wall capacity)",
                       "script": "\n".join(script) + "\n", "expect": checks})
    return {**corpus, "description": "Wall sensitivity probes only. Never pool with original grades.",
            "parent_sha256": _digest(corpus), "experiments": probes}


def grade_dir(corpus: dict, out: Path, *, diagnostics: dict | None = None,
              endpoints: dict | None = None) -> dict:
    manifest = out / "local-run.json"
    h = out / "health.json"
    if manifest.exists() and h.exists():
        raise ValueError("local and deployed observations cannot share a directory")
    source = json.loads(manifest.read_text(encoding="utf-8")) if manifest.exists() else None
    if manifest.exists() and (
            not isinstance(source, dict) or source.get("schema") != 1 or source.get("mode") != "local"
            or "checkout" not in source or "cargo_lock_sha256" not in source or "tracked_changes" not in source
            or not re.fullmatch("[0-9a-f]{64}", str(source.get("binary_sha256")))
            or source.get("corpus_sha256") != _digest(corpus)):
        raise ValueError("local run manifest does not match the corpus")
    # Apply independent checks to the exact same bytes without substituting
    # their forecasts or source identity for those of the original run.
    by_parent = defaultdict(list)
    scripts = {e["id"]: e["script"] for e in corpus["experiments"]}
    for field, stamp, probes in (("diagnostics", "diagnostic_sha256", diagnostics),
                                 ("endpoints", "endpoint_sha256", endpoints)):
        if probes is None:
            continue
        digest = _digest(probes)
        for probe in _selection(probes, None):
            if probe["origin"] not in scripts or probe["script"] != scripts[probe["origin"]]:
                raise ValueError(f"{probe['id']} needs a separate replay for its changed script")
            by_parent[probe["origin"]].append((field, stamp, digest, probe))
    results = []
    for exp in _selection(corpus, None):
        f = out / f"{exp['id']}.raw.json"
        raw = _read_result(f, exp["id"], source) if f.exists() else None
        r = grade_one(exp, raw)
        if raw is not None:
            for field, stamp, digest, probe in by_parent.get(exp["id"], ()):
                r[stamp] = digest
                r.setdefault(field, []).append(grade_one(probe, raw))
        r["category"] = exp["category"]
        r["title"] = exp["title"]
        results.append(r)
    per = defaultdict(lambda: [0, 0])
    for r in results:
        if r["status"] == "not-run":
            continue
        per[r["category"]][1] += 1
        per[r["category"]][0] += r["status"] == "pass"
    run = sum(v[1] for v in per.values())
    passed = sum(v[0] for v in per.values())
    meta = json.loads(h.read_text(encoding="utf-8")) if h.exists() else {}
    revision = source["checkout"] if source else meta.get("revision")
    return {"revision": revision, "local_source": source, "experiments": len(results), "run": run,
            "passed": passed, "pass_rate": passed / run if run else None,
            "per_category": {k: {"passed": v[0], "run": v[1]} for k, v in sorted(per.items())},
            "results": results}


def miss_details(result: dict):
    """Describe the recorded quantities without regrading or picking a new endpoint."""
    for check in result["checks"]:
        if check["ok"] or check["type"] != "species":
            continue
        for item in check.get("dissolved", []):
            value = item["solution_mol"]
            amount = "unreported" if value is None else f"{value:.6g} mol"
            yield (f"{item['species']} inventory {item['inventory_mol']:.6g} mol (graded), "
                   f"individual solution species {amount}")
    for sample in result.get("sampled_temperatures", []):
        if sample["min"]["celsius"] == sample["max"]["celsius"]:
            yield f"v{sample['vessel']} samples all at {sample['last']['celsius']:.2f} °C"
            continue
        readings = ", ".join(f"{label} {sample[key]['celsius']:.2f} °C at #{sample[key]['command']}"
                             for key, label in (("min", "low"), ("max", "high"), ("last", "last")))
        yield f"v{sample['vessel']} samples: {readings}"
    for dose in result.get("energy_budget", []):
        direction = "heating" if dose["heating"] else "cooling"
        wall = f"{dose['wall_j']:.5g} J" if "wall_j" in dose else "unreported"
        yield (f"v{dose['vessel']} #{dose['command']} {direction} {dose['delivered_j']:.5g} J, "
               f"sensible heat {dose['sensible_j']:.5g} J (wall share {wall})")
    for step in result.get("reaction_extents", []):
        yield (f"v{step['vessel']} #{step['command']} {step['reaction']} "
               f"extent {step['extent_mol']:.6g} mol")
    if result.get("model_limits"):
        yield "Model notices: " + ", ".join(result["model_limits"])


def print_report(rep: dict, *, explain: bool = False) -> None:
    if source := rep.get("local_source"):
        if source["tracked_changes"]:
            print("runner has tracked changes")
        print(f"local binary SHA-256 {source['binary_sha256']}")
    label = "runner checkout" if rep.get("local_source") else "revision"
    print(f"{label} {rep['revision'] or 'unknown'}: {rep['passed']}/{rep['run']} pass "
          f"({100 * (rep['pass_rate'] or 0):.1f} %), {rep['experiments']} in corpus")
    for k, v in rep["per_category"].items():
        print(f"  {k:24s} {v['passed']:3d}/{v['run']:<3d}")
    for r in rep["results"]:
        if r["status"] != "pass":
            bad = [c["got"] for c in r["checks"] if not c["ok"]]
            print(f"  {r['status']:9s} {r['id']:5s} {r['title'][:50]:50s} "
                  f"{r.get('detail') or '; '.join(bad)}"[:240])
            if explain and r["status"] == "fail":
                for line in miss_details(r):
                    print(f"    {line}")
        for probe in r.get("diagnostics", []):
            print(f"  {r['id']} diagnostic {probe['id']} ({probe['status']}, excluded from totals)")
            for check in probe["checks"]:
                print(f"    {check['got']}")

# ── run ─────────────────────────────────────────────────────────────────


def _key(path: str | None) -> str:
    if path:
        return json.loads(Path(path).read_text(encoding="utf-8"))["key"]
    key = os.environ.get("KEROTAKIS_API_KEY")
    if not key:
        raise SystemExit("no API key: pass --key-file or set KEROTAKIS_API_KEY")
    return key


def run(corpus: dict, base: str, out: Path, key: str, only: set[str] | None, pause: float) -> None:
    out.mkdir(parents=True, exist_ok=True)
    selected = _selection(corpus, only)
    if (out / "local-run.json").exists() or (
            not (out / "health.json").exists() and any(out.glob("*.raw.json"))):
        raise ValueError("refusing to mix deployed runs with local or unbound evidence")
    base = base.rstrip("/")
    health = json.load(urllib.request.urlopen(base + "/api/health", timeout=60))
    if not (out / "health.json").exists():
        _write_once(out / "health.json", health)
    elif json.loads((out / "health.json").read_text(encoding="utf-8"))["revision"] != health["revision"]:
        raise SystemExit("this output directory belongs to another deployed revision")
    for exp in selected:
        f = out / f"{exp['id']}.raw.json"
        if f.exists():
            continue
        req = urllib.request.Request(
            base + "/api/run", data=json.dumps({"script": exp["script"]}).encode(),
            headers={"Content-Type": "application/json", "Authorization": "Bearer " + key},
            method="POST")
        t = time.time()
        try:
            with urllib.request.urlopen(req, timeout=300) as r:
                st, b = r.status, r.read().decode()
        except urllib.error.HTTPError as e:
            st, b = e.code, e.read().decode()
        except Exception as e:  # network failure is recorded, not retried
            st, b = None, repr(e)
        _write_once(f, {"status": st, "seconds": time.time() - t, "body": b})
        print(exp["id"], st, round(time.time() - t, 1), flush=True)
        time.sleep(pause)


def run_local(corpus: dict, binary: Path, out: Path, only: set[str] | None, jobs: int) -> None:
    """Run the corpus through a `kero` binary, in the shape the API answers."""
    import tempfile
    from concurrent.futures import ThreadPoolExecutor

    selected = _selection(corpus, only)
    binary = binary.resolve(strict=True)
    original = binary.stat()
    source = _local_source(corpus, binary)
    out.mkdir(parents=True, exist_ok=True)
    manifest = out / "local-run.json"
    if (out / "health.json").exists():
        raise ValueError("refusing to mix local and deployed observations")
    if manifest.exists():
        if json.loads(manifest.read_text(encoding="utf-8")) != source:
            raise ValueError("local source, binary, lock or corpus changed; use a fresh directory")
    elif any(out.glob("*.raw.json")):
        raise ValueError("existing observations have no manifest; use a fresh directory")
    else:
        _write_once(manifest, source)
    binding = _digest(source)

    def one(exp: dict) -> None:
        path = out / f"{exp['id']}.raw.json"
        if path.exists():
            _read_result(path, exp["id"], source)
            return
        with tempfile.TemporaryDirectory() as d:
            lab = Path(d) / "input.lab"
            lab.write_text(exp["script"], encoding="utf-8")
            try:
                r = subprocess.run([str(binary), "run", str(lab), "--json"], capture_output=True,
                                   text=True, errors="replace", timeout=300, check=False)
            except subprocess.TimeoutExpired as error:
                body = {"execution_status": "refused", "exit_status": None,
                        "diagnostics": "TimeoutExpired", "observations": [],
                        "stdout": (error.stdout or b"").decode(errors="replace"),
                        "stderr": (error.stderr or b"").decode(errors="replace")}
            else:
                body = {"execution_status": "completed" if r.returncode == 0 else "refused",
                        "exit_status": r.returncode, "diagnostics": r.stderr}
                try:
                    body["observations"] = [json.loads(line) for line in r.stdout.splitlines()]
                except json.JSONDecodeError:
                    body.update(execution_status="refused", observations=[], diagnostics="JSONDecodeError",
                                stdout=r.stdout, stderr=r.stderr)
        now = binary.stat()
        if now.st_ino != original.st_ino or now.st_mtime_ns != original.st_mtime_ns:
            raise ValueError("binary changed during the local run")
        _write_once(path, {"case": exp["id"], "source_sha256": binding,
                           "status": 200, "body": json.dumps(body)})

    with ThreadPoolExecutor(jobs) as pool:
        list(pool.map(one, selected))


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--corpus", default=str(CORPUS))
    sub = p.add_subparsers(dest="cmd", required=True)
    pl = sub.add_parser("lint")
    pl.add_argument("scripts", nargs="*")
    pr = sub.add_parser("run")
    pr.add_argument("--base", required=True)
    pr.add_argument("--out", required=True)
    pr.add_argument("--key-file")
    pr.add_argument("--only")
    pr.add_argument("--pause", type=float, default=1.0)
    pb = sub.add_parser("local")
    pb.add_argument("--binary", required=True)
    pb.add_argument("--out", required=True)
    pb.add_argument("--only")
    pb.add_argument("--jobs", type=int, default=4)
    pw = sub.add_parser("wall-probes")
    pw.add_argument("--out", required=True)
    pw.add_argument("--only")
    pg = sub.add_parser("grade")
    pg.add_argument("--out", required=True)
    pg.add_argument("--json")
    pg.add_argument("--diagnostics", type=Path, help="check a separate corpus against identical scripts")
    pg.add_argument("--explain", action="store_true",
                    help="show observations behind each miss without changing any grade")
    a = p.parse_args(argv)
    corpus = json.loads(Path(a.corpus).read_text(encoding="utf-8"))
    verbs = api_verbs()
    if a.cmd == "wall-probes":
        probes = wall_probes(corpus, set(a.only.split(",")) if a.only else None)
        _write_once(Path(a.out), probes)
        return 0
    if a.cmd == "lint":
        if a.scripts:
            problems = [f"{s}: {x}" for s in a.scripts
                        for x in lint_script(Path(s).read_text(encoding="utf-8"), verbs)]
        else:
            problems = lint_corpus(corpus, verbs)
        for x in problems:
            print(x)
        return 1 if problems else 0
    if a.cmd in ("run", "local"):
        problems = lint_corpus(corpus, verbs)
        if problems:
            print("\n".join(problems))
            return 1
    if a.cmd == "run":
        run(corpus, a.base, Path(a.out), _key(a.key_file),
            set(a.only.split(",")) if a.only else None, a.pause)
        return 0
    if a.cmd == "local":
        run_local(corpus, Path(a.binary), Path(a.out),
                  set(a.only.split(",")) if a.only else None, a.jobs)
        return 0
    diagnostics = None
    if a.diagnostics:
        diagnostics = json.loads(a.diagnostics.read_text(encoding="utf-8"))
        if problems := lint_corpus(diagnostics, verbs):
            p.error("\n".join(problems))
    rep = grade_dir(corpus, Path(a.out), diagnostics=diagnostics)
    print_report(rep, explain=a.explain)
    if a.json:
        Path(a.json).write_text(json.dumps(rep, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
