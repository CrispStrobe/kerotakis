#!/usr/bin/env python3
"""Validate experiment audit records (docs/EXPERIMENT-PROTOCOL.md).

Stdlib only: implements the JSON Schema 2020-12 subset the schema uses
(type, enum, required, additionalProperties, properties, items, $ref,
pattern, minLength, minItems) plus the protocol's cross-field rules:
unique ids, verdicts refer to declared expectations, and every
ENGINE_DISCREPANCY / SCRIPT_DISCREPANCY / UNSUPPORTED has a gap.

    python3 tools/experiment-audit.py FILE.json [...]
    python3 tools/experiment-audit.py --self-test
"""
from __future__ import annotations
import argparse, hashlib, json, pathlib, re, sys, tomllib
from functools import cache

ROOT = pathlib.Path(__file__).resolve().parents[1]
SCHEMA = ROOT / "docs/schemas/experiment-audit.schema.json"
EXAMPLE = ROOT / "docs/schemas/experiment-audit.example.json"
NEEDS_GAP = {"ENGINE_DISCREPANCY", "SCRIPT_DISCREPANCY", "UNSUPPORTED"}
TYPES = {"object": dict, "array": list, "string": str, "integer": int,
         "number": (int, float), "null": type(None), "boolean": bool}


def _is(value, name):
    if name in ("integer", "number") and isinstance(value, bool):
        return False
    return isinstance(value, TYPES[name])


def check(node, schema, root, path, errors):
    if "$ref" in schema:
        ref = schema["$ref"]
        target = root
        for part in ref.lstrip("#/").split("/"):
            target = target[part]
        return check(node, target, root, path, errors)
    if "type" in schema:
        names = schema["type"] if isinstance(schema["type"], list) else [schema["type"]]
        if not any(_is(node, n) for n in names):
            errors.append(f"{path}: expected {'/'.join(names)}")
            return
    if "enum" in schema and node not in schema["enum"]:
        errors.append(f"{path}: {node!r} not in {schema['enum']}")
    if isinstance(node, str):
        if len(node) < schema.get("minLength", 0):
            errors.append(f"{path}: empty")
        if "pattern" in schema and not re.search(schema["pattern"], node):
            errors.append(f"{path}: {node!r} does not match {schema['pattern']}")
    if isinstance(node, list):
        if len(node) < schema.get("minItems", 0):
            errors.append(f"{path}: needs at least {schema['minItems']} items")
        if "items" in schema:
            for i, item in enumerate(node):
                check(item, schema["items"], root, f"{path}[{i}]", errors)
    if isinstance(node, dict):
        props = schema.get("properties", {})
        for key in schema.get("required", []):
            if key not in node:
                errors.append(f"{path}: missing {key}")
        for key, value in node.items():
            if key in props:
                check(value, props[key], root, f"{path}.{key}", errors)
            elif schema.get("additionalProperties") is False:
                errors.append(f"{path}: unknown field {key}")


@cache
def held_out():
    """Only independent cases whose expectations the Rust suite enforces.

    Bare ids retain their original cases.toml meaning. Two of them recur
    in independent.toml, so references to other corpora must be qualified.
    """
    eligible = set()
    for name in ("cases", "foundations", "independent"):
        with (ROOT / "tests" / "heldout" / f"{name}.toml").open("rb") as stream:
            for case in tomllib.load(stream)["case"]:
                if case["status"] == "holds":
                    eligible.add(f"{name}:{case['id']}")
                    if name == "cases":
                        eligible.add(case["id"])
    return eligible


def rules(records, errors):
    seen = set()
    for rec in records:
        rid = rec["id"]
        if rid in seen:
            errors.append(f"{rid}: duplicate id")
        seen.add(rid)
        kero = rec.get("kero", {})
        variants = kero.get("heldout") or []
        if kero.get("basis") == "predicted" and not variants:
            errors.append(f"{rid}: basis 'predicted' names no held-out variant that passed")
        for variant in variants:
            if variant not in held_out():
                errors.append(f"{rid}: ineligible held-out variant {variant!r}")
        declared = set()
        for expectation in rec["expectations"]:
            x = expectation["id"]
            if x in declared:
                errors.append(f"{rid}: duplicate expectation {x}")
            declared.add(x)
        linked = set()
        for gap in rec.get("gaps", []):
            x = gap.get("expectation")
            if x not in declared:
                errors.append(f"{rid}: gap for undeclared expectation {x}")
            linked.add(x)
        verdicts = rec.get("verdicts", [])
        if verdicts:
            for field in ("script", "binary", "run_log"):
                if not (kero.get(field) or "").strip():
                    errors.append(f"{rid}: verdicts require kero.{field}")
            if kero.get("exit") is None:
                errors.append(f"{rid}: verdicts require kero.exit")
        for v in verdicts:
            x = v["expectation"]
            if x not in declared:
                errors.append(f"{rid}: verdict for undeclared expectation {x}")
            if not v["evidence"].strip():
                errors.append(f"{rid}: {x} missing verdict evidence")
            if v["verdict"] in NEEDS_GAP and x not in linked:
                errors.append(f"{rid}: {x} is {v['verdict']} but no gap names it")


def check_files(records, directory, binary):
    """Check a local evidence bundle without executing or publishing it."""
    errors = []
    root = directory.resolve(strict=True)
    with binary.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    for rec in records:
        if not rec.get("verdicts"):
            continue
        kero = rec["kero"]
        for field in ("script", "run_log"):
            path = (root / kero[field]).resolve()
            if not path.is_relative_to(root) or not path.is_file() or not path.stat().st_size:
                errors.append(f"{rec['id']}: missing, empty or external {field}")
        if not kero["binary"].lower().endswith("sha256:" + digest):
            errors.append(f"{rec['id']}: binary SHA-256 differs")
    return errors


def validate(records, schema):
    errors: list[str] = []
    check(records, schema, schema, "$", errors)
    if not errors:
        rules(records, errors)
    return errors


def summary(records):
    """Support alone says the script showed the expected thing. Report what it
    rests on beside it, and count records that never said."""
    counts: dict[str, int] = {}
    for rec in records:
        kero = rec.get("kero", {})
        basis = kero.get("basis") or "basis not stated"
        key = f"{kero.get('support')} / {basis}"
        counts[key] = counts.get(key, 0) + 1
    return ", ".join(f"{k}: {n}" for k, n in sorted(counts.items()))


def self_test(schema):
    example = json.loads(EXAMPLE.read_text(encoding="utf-8"))
    assert validate(example, schema) == [], validate(example, schema)
    bad = json.loads(json.dumps(example))
    bad[0]["gaps"] = []
    assert any("no gap" in e for e in validate(bad, schema))
    bad = json.loads(json.dumps(example))
    bad[0]["verdicts"][0]["verdict"] = "PASS"
    assert any("not in" in e for e in validate(bad, schema))
    bad = json.loads(json.dumps(example))
    bad[0]["verdicts"][0]["expectation"] = "X9"
    assert any("undeclared" in e for e in validate(bad, schema))
    bad = json.loads(json.dumps(example))
    bad[0]["kero"]["basis"] = "predicted"
    bad[0]["kero"].pop("heldout", None)
    assert any("no held-out variant" in e for e in validate(bad, schema))
    for variant in ("some-variant", "author:steam-condenses-in-a-cooled-flask", ""):
        bad[0]["kero"]["heldout"] = [variant]
        assert any("ineligible" in e for e in validate(bad, schema))
    bad[0]["kero"]["heldout"] = ["iron-anode-bicarbonate", "independent:titrate-potash-into-nitric"]
    assert validate(bad, schema) == []
    assert "predicted: 1" in summary(bad)
    bad = json.loads(json.dumps(example))
    bad[0]["manual_text"] = "copied"
    assert any("unknown field" in e for e in validate(bad, schema))
    bad = example + example
    assert any("duplicate" in e for e in validate(bad, schema))
    for field in ("script", "binary", "run_log", "exit"):
        bad = json.loads(json.dumps(example))
        del bad[0]["kero"][field]
        assert any(f"kero.{field}" in e for e in validate(bad, schema))
    bad = json.loads(json.dumps(example))
    bad[0]["verdicts"][0]["verdict"] = "UNSUPPORTED"
    assert any("X1 is UNSUPPORTED" in e for e in validate(bad, schema))
    del bad[0]["gaps"][0]["expectation"]
    assert validate(bad, schema)
    bad = json.loads(json.dumps(example))
    bad[0]["expectations"].append(bad[0]["expectations"][0])
    assert any("duplicate expectation" in e for e in validate(bad, schema))
    bad[0]["expectations"] = None
    assert any("expected array" in e for e in validate(bad, schema))
    outline = [{k: v for k, v in example[0].items() if k not in ("kero", "verdicts", "gaps")}]
    assert validate(outline, schema) == []
    import tempfile
    with tempfile.TemporaryDirectory() as temp:
        root = pathlib.Path(temp)
        record = json.loads(json.dumps(example))
        kero = record[0]["kero"]
        for field in ("script", "run_log"):
            path = root / kero[field]
            path.parent.mkdir()
            path.write_bytes(b"fixture")
        binary = root / "kero"
        binary.write_bytes(b"test")
        assert any("SHA-256 differs" in e for e in check_files(record, root, binary))
        kero["binary"] = "demo+sha256:" + hashlib.sha256(b"test").hexdigest()
        assert check_files(record, root, binary) == []
        path.write_bytes(b"")
        assert any("run_log" in e for e in check_files(record, root, binary))
        kero["script"] = str(EXAMPLE)
        assert any("script" in e for e in check_files(record, root, binary))
    print("experiment-audit self-test: ok")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("files", nargs="*", type=pathlib.Path)
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--evidence-root", type=pathlib.Path)
    ap.add_argument("--binary", type=pathlib.Path)
    args = ap.parse_args(argv)
    if bool(args.evidence_root) != bool(args.binary) or (args.binary and not args.files):
        ap.error("supply both --evidence-root and --binary with at least one record file")
    schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
    if args.self_test or not args.files:
        self_test(schema)
    status = 0
    for path in args.files:
        records = json.loads(path.read_text(encoding="utf-8"))
        errors = validate(records, schema)
        if not errors and args.evidence_root:
            errors.extend(check_files(records, args.evidence_root, args.binary))
        for e in errors:
            print(f"{path}: {e}")
        status |= bool(errors)
        if not errors:
            print(f"{path}: {summary(records)}")
    return status


if __name__ == "__main__":
    sys.exit(main())
