//! Event-stream coalescing helpers for `Bench`.

use crate::ops::Event;
use crate::species::SpeciesId;
use crate::units::Moles;
use crate::vessel::VesselId;

/// A salt that cools its water as it dissolves is found to have dissolved a
/// little too much and gives that back within the same step. Nobody sees it
/// go and come: the step says what dissolved, or what came out, in the end.
pub(super) fn net_dissolving(events: &mut Vec<Event>) {
    let mut at = 0;
    while at < events.len() {
        let Event::Dissolved {
            vessel,
            species,
            moles,
        } = &events[at]
        else {
            at += 1;
            continue;
        };
        let back = events[at + 1..].iter().position(|event| {
            matches!(event, Event::Precipitated { vessel: v, species: s, dry: false, .. }
                if v == vessel && s == species)
        });
        let Some(back) = back.map(|offset| at + 1 + offset) else {
            at += 1;
            continue;
        };
        let dissolved = moles.0;
        let Event::Precipitated { moles, .. } = &mut events[back] else {
            unreachable!("just matched")
        };
        let net = dissolved - moles.0;
        moles.0 = -net;
        if net >= 0.0 {
            events.remove(back);
            if let Event::Dissolved { moles, .. } = &mut events[at] {
                moles.0 = net;
            }
            if net < crate::OBSERVABLE_MOLES {
                events.remove(at);
            }
        } else {
            events.remove(at);
        }
    }
}

/// Publish successive internal parcels as one signed external crossing per
/// vessel and species. Call only after their owners have validated and
/// committed every parcel: this changes the public account, never inventory,
/// receipts, retained headspace gas or the energy ledger.
pub(super) fn coalesce_external_gas_crossings(events: &mut Vec<Event>) {
    let mut out = Vec::with_capacity(events.len());
    let mut crossings: Vec<(VesselId, SpeciesId, f64, usize)> = Vec::new();
    for event in std::mem::take(events) {
        let crossing = match &event {
            Event::GasEvolved {
                vessel,
                species,
                moles,
            } => Some((*vessel, species.clone(), moles.0)),
            Event::GasAbsorbed {
                vessel,
                species,
                moles,
            } => Some((*vessel, species.clone(), -moles.0)),
            _ => None,
        };
        if let Some((vessel, species, signed)) = crossing {
            if let Some((_, _, total, _)) = crossings
                .iter_mut()
                .find(|(owner, gas, _, _)| *owner == vessel && *gas == species)
            {
                *total += signed;
                continue;
            }
            crossings.push((vessel, species, signed, out.len()));
        }
        out.push(event);
    }
    for (vessel, species, total, index) in crossings {
        out[index] = if total < 0.0 {
            Event::GasAbsorbed {
                vessel,
                species,
                moles: Moles(-total),
            }
        } else {
            Event::GasEvolved {
                vessel,
                species,
                moles: Moles(total),
            }
        };
    }
    // No observability cutoff: every genuine nonzero signed flux survives.
    out.retain(|event| {
        !matches!(event,
        Event::GasEvolved { moles, .. } | Event::GasAbsorbed { moles, .. }
            if moles.0 == 0.0)
    });
    *events = out;
}

/// The quantity a repeated event carries, and what makes two of them the
/// same claim about the same thing.
fn extensive_key(event: &Event) -> Option<(u8, VesselId, SpeciesId)> {
    match event {
        Event::GasEvolved {
            vessel, species, ..
        } => Some((0, *vessel, species.clone())),
        Event::GasContained {
            vessel, species, ..
        } => Some((1, *vessel, species.clone())),
        Event::Precipitated {
            vessel, species, ..
        } => Some((2, *vessel, species.clone())),
        Event::Consumed {
            vessel, species, ..
        } => Some((3, *vessel, species.clone())),
        _ => None,
    }
}

fn extensive_moles(event: &mut Event) -> Option<&mut Moles> {
    match event {
        Event::GasEvolved { moles, .. }
        | Event::GasContained { moles, .. }
        | Event::Precipitated { moles, .. }
        | Event::Consumed { moles, .. } => Some(moles),
        _ => None,
    }
}

/// Fold the repeats a chunked heat delivery leaves behind into one account
/// of the step.
///
/// Offering the dose in passes is a numerical device, not a sequence of
/// separate experiments. The crucible does not evolve carbon dioxide eight
/// times; it evolves it once, over the while the burner holds it at the
/// decomposition temperature. So the extensive quantities are summed into
/// their first appearance, a qualitative claim made twice is made once,
/// only the last thermal equilibrium survives (it is the one describing the
/// vessel as it ended, and it carries the chemical energy of all of them),
/// and the temperature is left to the reconciliation pass at the end of
/// `step_with`, which knows where the vessel actually finished. Without
/// this a learner reads eight temperature swings and eight bubble events
/// for one turn of the gas tap.
pub(super) fn coalesce_heat_passes(id: VesselId, events: &mut Vec<Event>) {
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    let mut announced_temperature = false;
    for event in std::mem::take(events) {
        // Extensive quantities fold into their first appearance.
        let key = extensive_key(&event);
        if let Some(key) = key {
            if let Some(slot) = out
                .iter_mut()
                .find(|candidate| extensive_key(candidate).is_some_and(|found| found == key))
            {
                let mut event = event;
                let add = extensive_moles(&mut event).map(|m| m.0).unwrap_or(0.0);
                // What is left after the LAST pass is what is left.
                let left = match &event {
                    Event::Consumed { remaining, .. } => *remaining,
                    _ => None,
                };
                if let Some(total) = extensive_moles(slot) {
                    total.0 += add;
                }
                if let (Event::Consumed { remaining, .. }, Some(left)) = (&mut *slot, left) {
                    *remaining = Some(left);
                }
                continue;
            }
        }
        // A crystal dries once, over the whole dose.
        if let Event::Dehydrated {
            vessel,
            hydrate,
            formula_units,
            water,
            ..
        } = &event
        {
            let same = out.iter_mut().find_map(|seen| match seen {
                Event::Dehydrated {
                    vessel: v,
                    hydrate: h,
                    formula_units: units,
                    water: lost,
                    ..
                } if v == vessel && h == hydrate => Some((units, lost)),
                _ => None,
            });
            if let Some((units, lost)) = same {
                units.0 += formula_units.0;
                lost.0 += water.0;
                continue;
            }
        }
        match &event {
            // One temperature announcement per heated vessel; the
            // reconciliation pass rewrites its `to` to the settled value.
            Event::TemperatureChanged { vessel, .. } if *vessel == id => {
                if announced_temperature {
                    continue;
                }
                announced_temperature = true;
            }
            // One equilibrium, carrying the chemical energy of every pass.
            Event::ThermalEquilibrium {
                vessel,
                temperature,
                reaction_energy_j,
                holds_nothing,
                provenance,
            } if *vessel == id => {
                if let Some(slot) = out.iter_mut().find(|candidate| {
                    matches!(candidate, Event::ThermalEquilibrium { vessel: seen, .. }
                        if *seen == id)
                }) {
                    if let Event::ThermalEquilibrium {
                        temperature: settled,
                        reaction_energy_j: total,
                        holds_nothing: emptied,
                        provenance: source,
                        ..
                    } = slot
                    {
                        *settled = *temperature;
                        *total = match (*total, *reaction_energy_j) {
                            (Some(a), Some(b)) => Some(a + b),
                            (a, b) => a.or(b),
                        };
                        // Whether the vessel is empty is a fact about how
                        // it ENDS, like the temperature beside it, so the
                        // last pass's answer is the step's: a dose that
                        // burned the last of the fuel on its fourth pass
                        // leaves an empty vessel however full it was on
                        // the first.
                        *emptied = *holds_nothing;
                        *source = provenance.clone();
                    }
                    continue;
                }
            }
            _ => {}
        }
        // Anything else said twice in identical words was said once.
        if out.contains(&event) {
            continue;
        }
        out.push(event);
    }
    *events = out;
}
