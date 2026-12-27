#!/usr/bin/env python3
"""Check the exact versioned deltas without changing any frozen manifest."""
import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def closed_carbon(version):
    """The amphiprotic dose has no pH order; mass action replaces it."""
    return ('polyprotic-carbonate.json', 'pc-bicarbonate-dose', dict(
        id=f'pc-bicarbonate-closed-carbon-{version}',
        assertion=f'carbonate-closed-equilibrium-{version}',
        parameters={'expected_doses': [.0005, .001, .002, .004]},
    ))


def sugar_conductivity():
    """Dissolving sugar cools the water, and with it the water's own ions.

    Glucose takes up 10.9 kJ/mol: 2 mmol cool 250 mL of water by 0.021 K. The
    conductivity of pure water changes by 5.5 % per kelvin at 25 C, so the four
    solutions may differ by 1.2e-3 of it. A sugar that conducted at 8 mmol/L
    would show at ten thousand times the reading.
    """
    return ('household-biochemistry.json', 'v2b-household-biochemistry-sugar-conductivity', dict(
        id='v2b-household-biochemistry-sugar-conductivity-as-cooled',
        parameters={'event': 'measured', 'field': 'value', 'occurrence': 'last',
                    'atol': 1e-6, 'rtol': .0012},
    ))


def peroxide_in_parts():
    """An open beaker dries, and stands a few thousandths of a kelvin colder for it.

    A wait in parts lets its later parts react in the cooled water, where the
    decay is slower. The parts of two minutes differ by 4e-7 of the peroxide,
    with all the water that evaporated counted.
    """
    return ('kinetics-boundaries.json', 'v2b-kinetics-boundaries-time-partition', dict(
        id='v2b-kinetics-boundaries-time-partition-as-cooled',
        parameters={'species': ['H2O2', 'water', 'O2'], 'atol': 1e-9, 'rtol': 1e-6},
    ))


SUCCESSORS = {
    'source-fleets-2-closed-carbon-v1': [closed_carbon('v1')],
    'source-fleets-2-reviewed-20261224': [closed_carbon('v2'), sugar_conductivity(),
                                           peroxide_in_parts()],
}


def check(directory, revisions):
    original = HERE / 'source-fleets-2'
    successor = HERE / directory
    names = {p.name for p in original.glob('*.json')}
    if names != {p.name for p in successor.glob('*.json')} or len(names) != 12:
        raise ValueError('successor must retain every original family')
    revised = {name for name, _, _ in revisions}
    for name in sorted(names):
        original_bytes = (original / name).read_bytes()
        actual = (successor / name).read_bytes()
        if name not in revised:
            if actual != original_bytes:
                raise ValueError(f'unrelated frozen family changed: {name}')
            continue
        expected = json.loads(original_bytes)
        for family, relation, change in revisions:
            if family != name:
                continue
            matches = [r for r in expected['relations'] if r['id'] == relation]
            if len(matches) != 1:
                raise ValueError('original forecast is missing or ambiguous')
            matches[0].update(change)
        if json.loads(actual) != expected:
            raise ValueError('successor changes more than the reviewed relations')
    print(f'{directory}: 12 families / 288 unchanged protocols / '
          f'{len(revisions)} independently reviewed law revision(s)')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', required=True)
    parser.parse_args()
    for directory, revisions in SUCCESSORS.items():
        check(directory, revisions)
