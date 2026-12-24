#!/usr/bin/env python3
"""Live acceptance corpus: lint, run against an API, grade, report.

The corpus (data/acceptance/acceptance-corpus-v1.json) holds lab scripts with
REAL-WORLD expected outcomes, each with a tolerance and a source. The pass rate
per category is the bench's physical-correctness metric (target > 95 %).
Expectations follow the physics; they are never relaxed to match the engine.

    acceptance_corpus.py lint   [--corpus F] [SCRIPT.lab ...]
    acceptance_corpus.py run    --base URL --out DIR [--key-file F] [--only ID,...]
    acceptance_corpus.py local  --binary target/debug/kero --out DIR [--only ID,...]
    acceptance_corpus.py grade  --out DIR [--json REPORT.json]

`run` stores one raw response per experiment (DIR/<id>.raw.json) and never
re-sends an experiment whose raw file exists. `grade` is offline. The API key
is read from a JSON file ({"key": ...}) or the KEROTAKIS_API_KEY environment
variable; it is never printed.

Vessel numbering: `v1` exists at the start and each `new` adds the next one;
an expectation's `vessel: N` is the same N-th vessel (API vessel id N-1).
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from collections import defaultdict
from pathlib import Path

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
        if not e.get("expect"):
            problems.append(f"{e['id']}: no expectations")
        for x in e.get("expect", []):
            if not x.get("source"):
                problems.append(f"{e['id']}: expectation {x.get('type')} has no source")
            if x["type"] not in GRADERS:
                problems.append(f"{e['id']}: unknown expectation type {x['type']}")
    return problems

# ── grading ─────────────────────────────────────────────────────────────


def _vessel_at(body: dict, x: dict) -> dict | None:
    """The vessel's state after command `at_command` (default: the last).

    A step's bench may list only the vessels it touched, so walk back to the
    latest observation that shows this vessel."""
    obs = body["observations"]
    at = x.get("at_command")
    end = min(at, len(obs)) if at else len(obs)
    n = x.get("vessel", 1)
    for o in reversed(obs[:end]):
        for v in o["bench"]["vessels"]:
            if v["id"] == n - 1:
                return v
    return None


def _events(body: dict, upto: int | None = None):
    obs = body["observations"]
    for o in obs[:upto] if upto else obs:
        yield from o.get("events", [])


def _range(x: dict) -> tuple[float, float]:
    if "value" in x:
        return x["value"] - x["tol"], x["value"] + x["tol"]
    return x.get("min", float("-inf")), x.get("max", float("inf"))


def _in(x: dict, value: float | None) -> tuple[bool, str]:
    if value is None:
        return False, "no value"
    lo, hi = _range(x)
    return lo <= value <= hi, f"{value:.4g} (want {lo:.4g}..{hi:.4g})"


def g_temperature(body, x):
    v = _vessel_at(body, x)
    return _in(x, None if v is None else v["temperature"] - 273.15)


def g_ph(body, x):
    v = _vessel_at(body, x)
    ph = ((v or {}).get("solution") or {}).get("ph")
    return _in(x, ph)


# Mineral names in the corpus and the registry key of the same solid.
MINERALS = {"whewellite": "CaC2O4·H2O"}


def _moles(vessel: dict | None, names: list[str], phase: str) -> float:
    if vessel is None:
        return 0.0
    names = names + [MINERALS[n] for n in names if n in MINERALS]
    total = 0.0
    for c in vessel.get("contents", []):
        if c["species"] in names and (phase == "any" or c["phase"] == phase):
            total += c["moles"]
    return total


def g_species(body, x):
    v = _vessel_at(body, x)
    mol = _moles(v, x["species"], x.get("phase", "any"))
    if x.get("phase", "any") in ("any", "gas"):
        # A product that left as gas (open vessel, burst seal) was still made.
        vid = x.get("vessel", 1) - 1
        mol += sum(e.get("moles", 0.0) for e in _events(body, x.get("at_command"))
                   if e.get("event") == "gas_evolved" and e.get("vessel") == vid
                   and e.get("species") in x["species"])
    lo, hi = x.get("min_mol", float("-inf")), x.get("max_mol", float("inf"))
    return lo <= mol <= hi, f"{'/'.join(x['species'])} {x.get('phase')} {mol:.4g} mol (want {lo:.4g}..{hi:.4g})"


def g_gas(body, x):
    """Gas that left (gas_evolved) plus gas still held in any vessel."""
    sp = x["species"]
    left = sum(e.get("moles", 0.0) for e in _events(body)
               if e.get("event") == "gas_evolved" and e.get("species") == sp)
    last: dict[int, dict] = {}
    for o in body["observations"]:
        for v in o["bench"]["vessels"]:
            last[v["id"]] = v
    held = sum(_moles(v, [sp], "gas") for v in last.values())
    mol = left + held
    lo, hi = x.get("min_mol", float("-inf")), x.get("max_mol", float("inf"))
    return lo <= mol <= hi, f"{sp} gas {mol:.4g} mol (left {left:.3g}, held {held:.3g}; want {lo:.4g}..{hi:.4g})"


def _words(appearance) -> str:
    if isinstance(appearance, dict):
        return str(appearance.get("words") or "")
    return ""


def g_colour(body, x):
    vid = x.get("vessel", 1) - 1
    upto = x.get("at_command")
    texts = [_words(e.get("appearance")).lower() for e in _events(body, upto)
             if e.get("event") == "observed" and e.get("vessel") == vid]
    if not texts:
        return False, "no `look` observation of that vessel"
    last = texts[-1]
    ok = any(re.search(r"\b" + re.escape(w.lower()), last) for w in x["any"])
    return ok, f"'{last[:120]}' (want any of {x['any']})"


def g_voltage(body, x):
    vs = [e["volts"] for e in _events(body) if e.get("event") == "cell_voltage"]
    return _in(x, vs[-1] if vs else None)


def g_titration(body, x):
    vs = [e["total_volume"] * 1000.0 for e in _events(body)
          if e.get("event") == "titrated" and e.get("endpoint_reached")]
    return _in(x, vs[-1] if vs else None)


def g_flame(body, x):
    cs = [str(e.get("colour", "")).lower() for e in _events(body) if e.get("event") == "flame_test"]
    if not cs:
        return False, "no flame_test event"
    return any(w in cs[-1] for w in x["any"]), f"flame '{cs[-1]}' (want any of {x['any']})"


def g_event(body, x):
    n = sum(1 for e in _events(body) if e.get("event") == x["event"])
    return n > 0, f"{n} '{x['event']}' event(s)"


GRADERS = {
    "temperature": g_temperature, "ph": g_ph, "species": g_species, "gas": g_gas,
    "colour": g_colour, "voltage": g_voltage, "titration_volume_ml": g_titration,
    "flame_colour": g_flame, "event": g_event,
}


def grade_one(exp: dict, raw: dict | None) -> dict:
    """Grade one experiment. It passes only if the run completed (exit 0) and
    every expectation holds."""
    if raw is None:
        return {"id": exp["id"], "status": "not-run", "checks": []}
    if raw.get("status") != 200:
        return {"id": exp["id"], "status": "http-error", "detail": f"HTTP {raw.get('status')}",
                "checks": []}
    try:
        body = json.loads(raw["body"])
    except (TypeError, ValueError):
        return {"id": exp["id"], "status": "http-error", "detail": "body is not JSON", "checks": []}
    if body.get("execution_status") != "completed" or body.get("exit_status") != 0 \
            or not body.get("observations"):
        detail = json.dumps(body.get("diagnostics") or body.get("execution_status"))[:300]
        return {"id": exp["id"], "status": "refused", "detail": detail, "checks": []}
    checks = []
    for x in exp["expect"]:
        try:
            ok, got = GRADERS[x["type"]](body, x)
        except (KeyError, IndexError, TypeError) as err:
            ok, got = False, f"grader error: {err!r}"
        checks.append({"type": x["type"], "ok": bool(ok), "got": got})
    status = "pass" if all(c["ok"] for c in checks) else "fail"
    return {"id": exp["id"], "status": status, "checks": checks}


def grade_dir(corpus: dict, out: Path) -> dict:
    results = []
    for exp in corpus["experiments"]:
        f = out / f"{exp['id']}.raw.json"
        raw = json.loads(f.read_text(encoding="utf-8")) if f.exists() else None
        r = grade_one(exp, raw)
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
    meta = {}
    h = out / "health.json"
    if h.exists():
        meta = json.loads(h.read_text(encoding="utf-8"))
    return {"revision": meta.get("revision"), "experiments": len(results), "run": run,
            "passed": passed, "pass_rate": passed / run if run else None,
            "per_category": {k: {"passed": v[0], "run": v[1]} for k, v in sorted(per.items())},
            "results": results}


def print_report(rep: dict) -> None:
    print(f"revision {rep['revision']}: {rep['passed']}/{rep['run']} pass "
          f"({100 * (rep['pass_rate'] or 0):.1f} %), {rep['experiments']} in corpus")
    for k, v in rep["per_category"].items():
        print(f"  {k:24s} {v['passed']:3d}/{v['run']:<3d}")
    for r in rep["results"]:
        if r["status"] != "pass":
            bad = [c["got"] for c in r["checks"] if not c["ok"]]
            print(f"  {r['status']:9s} {r['id']:5s} {r['title'][:50]:50s} "
                  f"{r.get('detail') or '; '.join(bad)}"[:240])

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
    base = base.rstrip("/")
    health = json.load(urllib.request.urlopen(base + "/api/health", timeout=60))
    if not (out / "health.json").exists():
        (out / "health.json").write_text(json.dumps(health, indent=1), encoding="utf-8")
    elif json.loads((out / "health.json").read_text(encoding="utf-8"))["revision"] != health["revision"]:
        raise SystemExit("this output directory belongs to another deployed revision")
    for exp in corpus["experiments"]:
        if only and exp["id"] not in only:
            continue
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
        f.write_text(json.dumps({"status": st, "seconds": time.time() - t, "body": b}),
                     encoding="utf-8")
        print(exp["id"], st, round(time.time() - t, 1), flush=True)
        time.sleep(pause)


def run_local(corpus: dict, binary: Path, out: Path, only: set[str] | None, jobs: int) -> None:
    """Run the corpus through a `kero` binary, in the shape the API answers."""
    import subprocess
    import tempfile
    from concurrent.futures import ThreadPoolExecutor

    out.mkdir(parents=True, exist_ok=True)
    binary = binary.resolve(strict=True)

    def one(exp: dict) -> None:
        with tempfile.TemporaryDirectory() as d:
            lab = Path(d) / "input.lab"
            lab.write_text(exp["script"], encoding="utf-8")
            r = subprocess.run([str(binary), "run", str(lab), "--json"], capture_output=True,
                               text=True, timeout=300, check=False)
        body = {"execution_status": "completed" if r.returncode == 0 else "refused",
                "exit_status": r.returncode, "diagnostics": r.stderr,
                "observations": [json.loads(line) for line in r.stdout.splitlines()]}
        (out / f"{exp['id']}.raw.json").write_text(
            json.dumps({"status": 200, "body": json.dumps(body)}), encoding="utf-8")

    with ThreadPoolExecutor(jobs) as pool:
        list(pool.map(one, [e for e in corpus["experiments"] if not only or e["id"] in only]))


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
    pg = sub.add_parser("grade")
    pg.add_argument("--out", required=True)
    pg.add_argument("--json")
    a = p.parse_args(argv)
    corpus = json.loads(Path(a.corpus).read_text(encoding="utf-8"))
    verbs = api_verbs()
    if a.cmd == "lint":
        if a.scripts:
            problems = [f"{s}: {x}" for s in a.scripts
                        for x in lint_script(Path(s).read_text(encoding="utf-8"), verbs)]
        else:
            problems = lint_corpus(corpus, verbs)
        for x in problems:
            print(x)
        return 1 if problems else 0
    if a.cmd == "run":
        problems = lint_corpus(corpus, verbs)
        if problems:
            print("\n".join(problems))
            return 1
        run(corpus, a.base, Path(a.out), _key(a.key_file),
            set(a.only.split(",")) if a.only else None, a.pause)
        return 0
    if a.cmd == "local":
        run_local(corpus, Path(a.binary), Path(a.out),
                  set(a.only.split(",")) if a.only else None, a.jobs)
        return 0
    rep = grade_dir(corpus, Path(a.out))
    print_report(rep)
    if a.json:
        Path(a.json).write_text(json.dumps(rep, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
