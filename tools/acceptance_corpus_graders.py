"""Expectation graders and observation extractors for the acceptance corpus.

Kept separate from `acceptance_corpus.py` so the CLI, runner, and directory
grading orchestration stay focused while every public and helper symbol is
re-exported from `acceptance_corpus`.
"""
from __future__ import annotations

import math
import re
import sys


def _selector_error(x: dict, count: int) -> str | None:
    step, vessel = x.get("at_command", count), x.get("vessel", 1)
    if type(step) is not int or not 1 <= step <= count:
        return "invalid command number"
    if type(vessel) is not int or vessel < 1:
        return "invalid vessel number"
    if "vessel" in x and x["type"] in ("voltage", "activity_cell", "copper_cell"):
        return "a cell measurement uses two vessels"
    return None


def _valid_snapshots(vessels) -> bool:
    if not isinstance(vessels, list):
        return False
    seen = set()
    for v in vessels:
        vid = v.get("id") if isinstance(v, dict) else None
        if type(vid) is not int or vid < 0 or vid in seen:
            return False
        seen.add(vid)
    return True


def _complete_solution(vessel):
    solution = (vessel or {}).get("solution")
    if isinstance(solution, dict) and solution.get("scope", "complete") == "complete":
        return solution
    return {}


def _vessel_at(body: dict, x: dict) -> dict | None:
    """The vessel's state after command `at_command` (default: the last).

    A step's bench may list only the vessels it touched, so walk back to the
    latest observation that shows this vessel."""
    obs = body["observations"]
    at = x.get("at_command")
    end = at if at is not None else len(obs)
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
    if not _finite(value):
        return False, "no value"
    lo, hi = _range(x)
    return lo <= value <= hi, f"{value:.4g} (want {lo:.4g}..{hi:.4g})"


def g_temperature(body, x):
    v = _vessel_at(body, x)
    t = (v or {}).get("temperature")
    return _in(x, t - 273.15 if _finite(t) and t >= 0 else None)


def g_ph(body, x):
    v = _vessel_at(body, x)
    ph = _complete_solution(v).get("ph")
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
            if not _finite(c.get("moles")) or c["moles"] < 0:
                raise ValueError("invalid inventory")
            total += c["moles"]
    return total


def _finite(value):
    return type(value) in (float, int) and -sys.float_info.max <= value <= sys.float_info.max


def _solution_row(solution, name):
    rows = solution.get("species")
    if not isinstance(rows, list):
        return {}
    matches = [r for r in rows if isinstance(r, dict) and r.get("name") == name]
    return matches[0] if len(matches) == 1 else {}


def dissolved_amounts(vessel: dict, names: list[str]) -> list[dict]:
    """Report each quantity independently. A missing trace is not zero."""
    solution = _complete_solution(vessel)
    solvent = solution.get("solvent_kg")
    amounts = []
    for name in names:
        row = _solution_row(solution, name)
        molality, activity = row.get("molality"), row.get("activity")
        amount = coefficient = None
        if not _finite(molality) or molality < 0:
            molality = None
        if not _finite(activity) or activity < 0:
            activity = None
        if molality is not None and _finite(solvent) and solvent > 0:
            value = float(solvent) * molality
            if _finite(value):
                amount = value
        # The solvent uses a different standard state.
        if name != "H2O" and molality and activity is not None:
            ratio = activity / molality
            if _finite(ratio):
                coefficient = ratio
        amounts.append({"species": name, "inventory_mol": _moles(vessel, [name], "aqueous"),
                        "solution_mol": amount, "molality": molality, "activity": activity,
                        "activity_coefficient": coefficient})
    return amounts


def reaction_extents(rows):
    """Keep parallel reaction clocks separate, including multiple substeps."""
    result = []
    for step, row in enumerate(rows, 1):
        for event in row["events"]:
            if event.get("event") != "reacted":
                continue
            mol, seconds = event.get("moles"), event.get("seconds")
            vessel, reaction = event.get("vessel"), event.get("reaction")
            if (type(vessel) is not int or vessel < 0 or not isinstance(reaction, str)
                    or not reaction or not _finite(mol) or mol < 0):
                continue
            seconds = seconds if _finite(seconds) and seconds > 0 else None
            rate = mol / seconds if seconds else None
            result.append({"command": step, "vessel": vessel + 1, "reaction": reaction,
                           "extent_mol": mol, "seconds": seconds,
                           "extent_mol_s": rate if _finite(rate) else None})
    return result


def g_solution_balance(body, x):
    """Compare two explicit descriptions of the same dissolved component.

    Count its multiplicity in each carrier and solution species. The solver
    reports a rounded subset, so the corpus must specify a relative tolerance.
    """
    vessel = _vessel_at(body, x)
    if not vessel or not isinstance(vessel.get("contents"), list):
        return False, "missing inventory"
    carriers, species, tol = x["carriers"], x["components"], x["relative_tol"]
    if (not _finite(tol) or not 0 <= tol < 1
            or any(not isinstance(group, dict) or not group or
                   any(type(n) is not int or n <= 0 for n in group.values())
                   for group in (carriers, species))):
        return False, "invalid component definition"
    inventory = 0.0
    for name, count in carriers.items():
        values = [c["moles"] for c in vessel["contents"]
                  if c["species"] == name and c["phase"] == "aqueous"]
        if not values or any(not _finite(m) or m < 0 for m in values):
            return False, f"{name} missing or invalid carrier"
        inventory += sum(values) * count
    readings = dissolved_amounts(vessel, list(species))
    if any(r["solution_mol"] is None for r in readings):
        return False, "missing or ambiguous solution component"
    reported = sum(r["solution_mol"] * species[r["species"]] for r in readings)
    if inventory <= 0 or not _finite(inventory) or not _finite(reported):
        return False, "invalid component totals"
    error = (reported - inventory) / inventory
    major = max(readings, key=lambda r: r["solution_mol"] * species[r["species"]])
    return (abs(error) <= tol,
            f"inventory {inventory:.6g} mol, reported {reported:.6g} mol, "
            f"difference {error:.4%}, largest species {major['species']} {major['solution_mol']:.6g} mol")


def _net_change(body, step, vid, name, phase):
    """Count inventory change and signed external transfers once at this step."""
    before, after = body["observations"][step - 2:step]
    snapshots = []
    for row in (before, after):
        matches = [v for v in row["bench"]["vessels"] if v["id"] == vid]
        if len(matches) != 1 or not isinstance(matches[0].get("contents"), list):
            raise ValueError("missing or ambiguous vessel snapshot")
        snapshots.append(matches[0])
    amounts = []
    for v in snapshots:
        values = [c["moles"] for c in v["contents"] if c["species"] == name and c["phase"] == phase]
        if any(not _finite(m) or m < 0 for m in values):
            raise ValueError("invalid inventory")
        amounts.append(sum(values))
    observed = amounts[1] - amounts[0]
    for e in after["events"]:
        if e.get("vessel") != vid:
            continue
        kind = e.get("event")
        if phase == "gas" and e.get("species") == name and kind in ("gas_evolved", "gas_absorbed"):
            mol = e.get("moles")
            if not _finite(mol) or mol < 0:
                raise ValueError("invalid gas transfer")
            observed += mol if kind == "gas_evolved" else -mol
    return observed


def g_decomposition_balance(body, x):
    """Compare measured net product formation with independent solid feed loss."""
    step, vid = x["at_command"], x.get("vessel", 1) - 1
    feed, tol, products = x["feed"], x["tol_mol"], x["products"]
    if (type(step) is not int or not 2 <= step <= len(body["observations"])
            or not _finite(tol) or tol < 0 or not products):
        return False, "invalid decomposition definition"
    consumed = -_net_change(body, step, vid, feed, "solid")
    if not _finite(consumed) or consumed <= tol:
        return False, "no measurable feed loss"
    seen = set()
    readings = [f"{feed} consumed {consumed:.6g} mol"]
    ok = True
    for product in products:
        name, phase, ratio = product["species"], product["phase"], product["per_mol"]
        if (phase not in ("solid", "gas") or name == feed or (name, phase) in seen
                or not _finite(ratio) or ratio <= 0):
            return False, "invalid product definition"
        seen.add((name, phase))
        observed = _net_change(body, step, vid, name, phase)
        residual = observed - consumed * ratio
        readings.append(f"{name} {phase} net {observed:.6g} mol, residual {residual:.3g} mol")
        ok &= observed > 0 and _finite(residual) and abs(residual) <= tol
    return ok, ", ".join(readings)


def g_reaction_balance(body, x):
    """Check a single closed inventory or net gas release over one command.

    Coefficients are signed moles of the named species per mole of reaction
    extent. Use an explicit pathway list, never infer stoichiometry from text.
    """
    step = x["at_command"]
    vid = x.get("vessel", 1) - 1
    weights = x["coefficients"]
    tol = x["tol_mol"]
    if (type(step) is not int or not 2 <= step <= len(body["observations"])
            or type(vid) is not int or vid < 0 or not weights
            or not _finite(tol) or tol < 0 or not isinstance(weights, dict)
            or any(not _finite(w) or w == 0 for w in weights.values())):
        return False, "invalid balance definition"
    name, phase = x["species"], x["phase"]
    try:
        observed = _net_change(body, step, vid, name, phase)
    except ValueError as exc:
        return False, str(exc)
    after = body["observations"][step - 1]
    terms = {}
    for e in after["events"]:
        if e.get("vessel") != vid:
            continue
        kind = e.get("event")
        if kind == "reacted" and e.get("reaction") in weights:
            reaction = e["reaction"]
            mol = e.get("moles")
            if not _finite(mol) or mol < 0:
                return False, "invalid reaction extent"
            terms[reaction] = terms.get(reaction, 0.0) + mol * weights[reaction]
    if terms.keys() != weights.keys() or not all(terms.values()):
        return False, "missing or inactive reaction pathway"
    predicted = sum(terms.values())
    residual = observed - predicted
    detail = ", ".join(f"{key} {value:.6g}" for key, value in terms.items())
    return (_finite(residual) and abs(residual) <= tol,
            f"{name} {phase} net {observed:.6g} mol, predicted {predicted:.6g} mol "
            f"({detail}), residual {residual:.3g} mol")


def g_free_ion(body, x):
    reading, = dissolved_amounts(_vessel_at(body, x) or {}, [x["ion"]])
    mol = reading["solution_mol"]
    if mol is None:
        return False, f"{x['ion']} free amount unreported"
    return (0 <= mol <= x["max_mol"],
            f"{x['ion']} free {mol:.5g} mol, inventory {reading['inventory_mol']:.5g} mol")


def g_copper_cell(body, x):
    return g_activity_cell(body, {**x, "ion": "Cu+2", "electrons": 2})


def g_activity_cell(body, x):
    """Check internal Nernst consistency for a metal-ion concentration cell.

    The pure metal has unit activity. Each half-cell can have a different temperature.
    The model holds the standard potential fixed for this pair.
    """
    ion, electrons = x["ion"], x["electrons"]
    if (type(electrons) is not int or electrons <= 0 or not isinstance(ion, str) or not ion
            or not _finite(x["tol"]) or x["tol"] < 0):
        return False, "invalid concentration cell definition"
    cells = [(i, e) for i, row in enumerate(body["observations"], 1)
             for e in row["events"] if e.get("event") == "cell_voltage"]
    if len(cells) != 1:
        return False, "expected one cell measurement"
    at, event = cells[0]
    terms = []
    for side in ("anode", "cathode"):
        if type(event.get(side)) is not int or event[side] < 0:
            return False, f"invalid {side}"
        vessel = _vessel_at(body, {"at_command": at, "vessel": event[side] + 1})
        if not vessel:
            return False, f"missing {side}"
        solution = _complete_solution(vessel)
        if not solution:
            return False, f"missing {side} solution"
        t, a = vessel.get("temperature"), _solution_row(solution, ion).get("activity")
        if any(not _finite(n) or n <= 0 for n in (t, a)):
            return False, f"invalid {side} temperature or activity"
        terms.append(8.314462618 * t * math.log(a) / (electrons * 96485.33212))
    want = terms[1] - terms[0]
    actual = event["volts"]
    ok = (event["anode"] != event["cathode"] and event["standard_volts"] == 0
          and _finite(actual) and _finite(want) and want > 0 and abs(actual - want) <= x["tol"])
    return ok, f"observed {actual:.7g} V, from reported {ion} activities {want:.7g} V"


def g_species(body, x):
    v = _vessel_at(body, x)
    if v is None or not isinstance(v.get("contents"), list):
        return False, "no vessel contents"
    mol = _moles(v, x["species"], x.get("phase", "any"))
    if x.get("phase", "any") in ("any", "gas"):
        # A product that left as gas (open vessel, burst seal) was still made.
        vid = x.get("vessel", 1) - 1
        mol += sum(e.get("moles", 0.0) for e in _events(body, x.get("at_command"))
                   if e.get("event") == "gas_evolved" and e.get("vessel") == vid
                   and e.get("species") in x["species"])
    lo, hi = x.get("min_mol", float("-inf")), x.get("max_mol", float("inf"))
    return lo <= mol <= hi, f"{'/'.join(x['species'])} {x.get('phase')} {mol:.4g} mol (want {lo:.4g}..{hi:.4g})"


def _selected_events(body, x):
    for event in _events(body, x.get("at_command")):
        if "vessel" not in x or (type(event.get("vessel")) is int
                                 and event["vessel"] == x["vessel"] - 1):
            yield event


def g_gas(body, x):
    """Escaped and retained gas, optionally scoped to one vessel."""
    sp = x["species"]
    escaped = [e.get("moles") for e in _selected_events(body, x)
               if e.get("event") == "gas_evolved" and e.get("species") == sp]
    if any(not _finite(m) or m < 0 for m in escaped):
        return False, "invalid gas transfer"
    left = sum(escaped)
    last: dict[int, dict] = {}
    for o in body["observations"][:x.get("at_command")]:
        for v in o["bench"]["vessels"]:
            if "vessel" not in x or v["id"] == x["vessel"] - 1:
                last[v["id"]] = v
    if not last or any(not isinstance(v.get("contents"), list) for v in last.values()):
        return False, "missing gas inventory"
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
    vs = [e["volts"] for e in _selected_events(body, x) if e.get("event") == "cell_voltage"]
    return _in(x, vs[-1] if vs else None)


def g_titration(body, x):
    vs = [e["total_volume"] * 1000.0 for e in _selected_events(body, x)
          if e.get("event") == "titrated" and e.get("endpoint_reached")]
    return _in(x, vs[-1] if vs else None)


def g_flame(body, x):
    cs = [str(e.get("colour", "")).lower() for e in _selected_events(body, x) if e.get("event") == "flame_test"]
    if not cs:
        return False, "no flame_test event"
    return any(w in cs[-1] for w in x["any"]), f"flame '{cs[-1]}' (want any of {x['any']})"


def g_event(body, x):
    n = sum(1 for e in _selected_events(body, x) if e.get("event") == x["event"])
    return n > 0, f"{n} '{x['event']}' event(s)"


GRADERS = {
    "temperature": g_temperature, "ph": g_ph, "species": g_species, "gas": g_gas,
    "colour": g_colour, "voltage": g_voltage, "titration_volume_ml": g_titration,
    "flame_colour": g_flame, "event": g_event,
    "decomposition_balance": g_decomposition_balance,
    "solution_balance": g_solution_balance,
    "activity_cell": g_activity_cell, "reaction_balance": g_reaction_balance,
    "free_ion": g_free_ion, "copper_cell": g_copper_cell,
}


def sampled_temperatures(rows):
    """Report snapshots separately from scoring. A step may omit untouched vessels."""
    by_vessel = {}
    for step, row in enumerate(rows, start=1):
        for v in row["bench"]["vessels"]:
            if not isinstance(v, dict):
                continue
            index, kelvin = v.get("id"), v.get("temperature")
            if (type(index) is not int or index < 0 or type(kelvin) not in (int, float)
                    or not 0 <= kelvin < math.inf):
                continue
            sample = {"command": step, "celsius": kelvin - 273.15}
            values = by_vessel.setdefault(index, {"vessel": index + 1, "min": sample, "max": sample})
            if sample["celsius"] < values["min"]["celsius"]:
                values["min"] = sample
            if sample["celsius"] > values["max"]["celsius"]:
                values["max"] = sample
            values["last"] = sample
    return list(by_vessel.values())


def energy_budget(rows: list[dict]) -> list[dict]:
    """Report heat for the final inventory, with the wall as a subset.
    The residual can include escaping matter and reaction heat, not just ice."""
    previous = {}
    budget = []
    for step, row in enumerate(rows, 1):
        # A dose can use only the immediately preceding observation.
        current = {}
        for v in row["bench"]["vessels"]:
            if not isinstance(v, dict) or type(v.get("id")) is not int:
                continue
            index = v["id"]
            start = previous.pop(index, None)
            end = v.get("temperature")
            if type(end) not in (int, float) or not 0 <= end < math.inf:
                continue
            current[index] = (end, v.get("label"))
            doses = [e for e in row["events"]
                     if e.get("event") == "energy_transferred" and type(e.get("vessel")) is int
                     and e["vessel"] == index]
            if len(doses) != 1:
                continue
            dose = doses[0]
            heating = dose.get("heating")
            delivered, sensible = dose.get("delivered_j"), dose.get("sensible_j")
            if type(heating) is not bool or not all(type(x) in (float, int) and math.isfinite(x)
                                                  for x in (delivered, sensible)):
                continue
            entry = {"command": step, "vessel": index + 1, "heating": heating,
                     "delivered_j": delivered, "sensible_j": sensible, "other_j": delivered - sensible}
            capacity = dose.get("wall_capacity_j_per_k", v.get("calibrated_wall_j_per_k"))
            if (start and start[1] == v.get("label") and type(capacity) in (float, int)
                    and 0 <= capacity < math.inf):
                wall = capacity * (end - start[0]) * (1 if heating else -1)
                if math.isfinite(wall) and math.isfinite(sensible - wall):
                    entry.update(wall_j=wall, contents_j=sensible - wall, capacity_j_per_k=capacity)
            if math.isfinite(entry["other_j"]):
                budget.append(entry)
        previous = current
    return budget
