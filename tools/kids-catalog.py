#!/usr/bin/env python3
"""Validate and export the guided catalog: one row for every shipped lesson."""

import json
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
ALLOWED_STATUS = {"computed", "partial", "boundary", "declined", "unreachable"}
ALLOWED_SAFETY = {"home", "school"}
ALLOWED_PROGRESS = {"starter", "intermediate", "advanced"}
SAFETY_DETAIL_REQUIRED = {"K03", "K19", "K35", "K41", "K54", "K61", "K63", "K64", "K65", "K66", "K67", "K68", "K69", "K70", "K71", "K72", "K73", "K74", "K75", "K76", "K77",
                          "K78", "K79", "K80", "K82", "K83", "K84", "K86", "K87", "K88", "K89", "K90", "K91", "K92", "K93", "K96", "K97", "K98", "K99", "K100", "K101", "K102", "K103", "K104", "K105", "K106", "K107", "K108", "K109", "K110", "K112", "K113", "K114", "K115", "K116", "K118", "K119", "K120", "K122"}
STRUCTURED_PREVIEW_REQUIRED = {"K02", "K04", "K26", "K31", "K33"}
# Rows whose card must stand on authored detail rather than a bare field list.
# The five above additionally name an exact familiar kit; these four are
# mechanism lessons with no kit, so the kit check is asked separately.
AUTHORED_PREVIEW_REQUIRED = STRUCTURED_PREVIEW_REQUIRED | {"K74", "K75", "K76", "K77"}
KNOWN_KITS = {"balloon-kit", "candle-kit", "paper-chromatography-kit", "filter-funnel-kit", "magnet-kit"}
REQUIRED_KIT_BY_EXPERIMENT = {
    "K02": "balloon-kit", "K04": "candle-kit", "K26": "paper-chromatography-kit",
    "K31": "magnet-kit", "K33": "filter-funnel-kit",
}
EXPECTED_STATUS_COUNTS = {
    # K111 (the Lugol starch test) moved partial -> computed on 2026-09-17:
    # its blue-black was always computed, but the script asked `inspect` and
    # printed an inventory, so the colour never reached the reader. Three
    # `look` lines later it does, and the row is no longer partial. This
    # matrix is a gate on exactly that kind of change being deliberate.
    # K51 (the hand warmer) moved boundary -> computed on 2026-12-24: the
    # solubility table has sodium acetate, and a crystal dropped in sets it off.
    # The 1.0.1 app brought one more computed row with it.
    "computed": 112, "partial": 8, "boundary": 0, "declined": 2, "unreachable": 0,
}
# K78-K121 gave the 44 lessons that shipped unlisted a catalogue row (GUI-104).
# Every one of them is school-band unless the lesson is a kitchen-table
# activity, and every school-band row among them states its hazard and what to
# do about it, rather than leaving "school" to carry the whole message.
CATALOG_LAST_ID = 122


def validate(document: dict, root: pathlib.Path = ROOT) -> list[dict]:
    if document.get("schema") != 1:
        raise ValueError("kids catalog schema must be 1")
    rows = document.get("experiments")
    if not isinstance(rows, list):
        raise ValueError("experiments must be an array")
    expected = [f"K{i:02d}" for i in range(1, CATALOG_LAST_ID + 1)]
    ids = [row.get("id") for row in rows]
    if ids != expected:
        raise ValueError(f"experiments must contain K01 through K{CATALOG_LAST_ID} exactly, in order")
    counts = {status: 0 for status in ALLOWED_STATUS}
    curiosity = root / "tests" / "coverage" / "curiosity-v1"
    manifest = tomllib.loads((curiosity / "manifest.toml").read_text(encoding="utf-8"))
    capability_ids = {
        prompt["id"]
        for shard in manifest["shards"]
        for prompt in tomllib.loads((curiosity / shard).read_text(encoding="utf-8"))["prompt"]
    }
    codex_ids = {
        reaction["id"]
        for source in (root / "codex").glob("*.toml")
        for reaction in tomllib.loads(source.read_text(encoding="utf-8")).get("reaction", [])
    }
    for row in rows:
        kid = row["id"]
        for field in ("title", "phenomenon"):
            if not isinstance(row.get(field), str) or not row[field].strip():
                raise ValueError(f"{kid}: {field} must be non-empty")
        status = row.get("status")
        if status not in ALLOWED_STATUS:
            raise ValueError(f"{kid}: invalid status {status!r}")
        counts[status] += 1
        if row.get("safety") not in ALLOWED_SAFETY:
            raise ValueError(f"{kid}: safety must be home or school")
        if row.get("progress") not in ALLOWED_PROGRESS:
            raise ValueError(f"{kid}: progress must be starter, intermediate, or advanced")
        if kid in SAFETY_DETAIL_REQUIRED:
            for field in ("safety_rationale", "safety_guidance"):
                if not isinstance(row.get(field), str) or not row[field].strip():
                    raise ValueError(f"{kid}: {field} must be non-empty")
        for field in ("topics", "ingredients", "apparatus"):
            values = row.get(field)
            if not isinstance(values, list) or not values or not all(isinstance(v, str) and v for v in values):
                raise ValueError(f"{kid}: {field} must be a non-empty string array")
        for field in ("procedure", "observations", "kits"):
            values = row.get(field)
            if values is not None and (not isinstance(values, list) or not values or not all(isinstance(v, str) and v.strip() for v in values)):
                raise ValueError(f"{kid}: {field} must be a non-empty string array")
        recipe = row.get("recipe")
        if recipe is not None:
            if not isinstance(recipe, list) or not recipe:
                raise ValueError(f"{kid}: recipe must be a non-empty array")
            for line in recipe:
                if not isinstance(line, dict) or line.get("ingredient") not in row["ingredients"] or not isinstance(line.get("quantity"), str) or not line["quantity"].strip():
                    raise ValueError(f"{kid}: recipe lines need a listed ingredient and quantity")
                if "preparation" in line and (not isinstance(line["preparation"], str) or not line["preparation"].strip()):
                    raise ValueError(f"{kid}: recipe preparation must be non-empty")
        if any(kit not in KNOWN_KITS for kit in row.get("kits", [])):
            raise ValueError(f"{kid}: kits must contain existing exact kit identifiers")
        if kid in AUTHORED_PREVIEW_REQUIRED and not all(row.get(field) for field in ("recipe", "procedure", "observations")):
            raise ValueError(f"{kid}: structured recipe, procedure and observations are required")
        if kid in STRUCTURED_PREVIEW_REQUIRED and not row.get("kits"):
            raise ValueError(f"{kid}: an exact familiar kit is required")
        if kid in REQUIRED_KIT_BY_EXPERIMENT and row.get("kits") != [REQUIRED_KIT_BY_EXPERIMENT[kid]]:
            raise ValueError(f"{kid}: expected exact familiar kit {REQUIRED_KIT_BY_EXPERIMENT[kid]}")
        if status in {"partial", "boundary", "declined", "unreachable"} and not row.get("boundary"):
            raise ValueError(f"{kid}: non-computed status requires a boundary")
        lesson = row.get("lesson")
        if lesson and (not re.fullmatch(r"[a-z0-9-]+\.lab", lesson) or not (root / "lessons" / lesson).is_file()):
            raise ValueError(f"{kid}: lesson link does not exist: {lesson}")
        quest = row.get("quest")
        if quest and (not re.fullmatch(r"[a-z0-9-]+", quest) or not (root / "quests" / f"{quest}.toml").is_file()):
            raise ValueError(f"{kid}: quest link does not exist: {quest}")
        if status in {"declined", "unreachable"} and (lesson or quest):
            raise ValueError(f"{kid}: {status} rows cannot carry a launch link")
        for field, known in (("capabilities", capability_ids), ("codex", codex_ids)):
            links = row.get(field, [])
            if not isinstance(links, list) or not all(isinstance(link, str) and link in known for link in links):
                raise ValueError(f"{kid}: {field} must contain existing exact identifiers")
    if counts != EXPECTED_STATUS_COUNTS:
        raise ValueError(f"status totals drifted from the audited matrix: {counts}")
    return rows


def add_translation(document: dict, translation: dict) -> dict:
    """Merge a complete locale file into export rows without changing English."""
    locale = translation.get("locale")
    if translation.get("schema") != document.get("schema") or locale != "de":
        raise ValueError("kids translation must use schema 1 and locale de")
    source_rows = document["experiments"]
    translated = translation.get("experiments")
    expected = [row["id"] for row in source_rows]
    if not isinstance(translated, list) or [row.get("id") for row in translated] != expected:
        raise ValueError(f"German catalog must contain the same K01 through K{CATALOG_LAST_ID} rows in order")
    by_id = {row["id"]: row for row in translated}
    for source in source_rows:
        target = by_id[source["id"]]
        required = ["title", "phenomenon"] + (["boundary"] if source.get("boundary") else [])
        required += [field for field in ("safety_rationale", "safety_guidance") if source.get(field)]
        if not source.get("boundary") and "boundary" in target:
            raise ValueError(f"{source['id']}: German boundary exists without an English boundary")
        for field in required:
            value = target.get(field)
            if not isinstance(value, str) or not value.strip():
                raise ValueError(f"{source['id']}: missing German {field}")
            source[f"{field}_{locale}"] = value
        for field in ("procedure", "observations"):
            if source.get(field):
                value = target.get(field)
                if not isinstance(value, list) or len(value) != len(source[field]) or not all(isinstance(v, str) and v.strip() for v in value):
                    raise ValueError(f"{source['id']}: German {field} must match the English item count")
                source[f"{field}_{locale}"] = value
        if source.get("recipe"):
            value = target.get("recipe")
            if not isinstance(value, list) or len(value) != len(source["recipe"]):
                raise ValueError(f"{source['id']}: German recipe must match the English item count")
            for original, translated_line in zip(source["recipe"], value):
                if not isinstance(translated_line, dict) or translated_line.get("ingredient") != original["ingredient"] or not isinstance(translated_line.get("quantity"), str) or not translated_line["quantity"].strip():
                    raise ValueError(f"{source['id']}: German recipe must preserve ingredients and translate quantities")
                if original.get("preparation") and (not isinstance(translated_line.get("preparation"), str) or not translated_line["preparation"].strip()):
                    raise ValueError(f"{source['id']}: German recipe must translate preparation")
            source[f"recipe_{locale}"] = value
    return document


def main() -> None:
    source = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/kids/experiments-v1.json"
    document = json.loads(source.read_text(encoding="utf-8"))
    validate(document)
    translation = source.with_name("experiments-de-v1.json")
    add_translation(document, json.loads(translation.read_text(encoding="utf-8")))
    if len(sys.argv) > 2:
        target = pathlib.Path(sys.argv[2])
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
    print(f"   {len(document['experiments'])} kids experiments validated")


if __name__ == "__main__":
    main()
