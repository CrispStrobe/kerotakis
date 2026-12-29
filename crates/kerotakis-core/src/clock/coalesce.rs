//! Substep event coalescing for multi-substep ambient/kinetic waits.

use crate::ops::Event;

/// Fold the sub-steps' events into what one `wait` should say.
///
/// A hundred sub-steps of subliming dry ice is one thing that happened,
/// not a hundred. Amounts add, a state change is announced once per route
/// it took, and the provisional temperatures are dropped entirely: the
/// clock announces the temperature the vessel ENDS the wait at, once, and
/// `bench.rs` reconciles even that against whatever the solver stack does
/// afterwards.
pub(crate) fn coalesce_substep_events(scratch: Vec<Event>, events: &mut Vec<Event>) {
    let mut out: Vec<Event> = Vec::new();
    for event in scratch {
        match &event {
            Event::TemperatureChanged { .. } => continue,
            Event::GasEvolved {
                vessel,
                species,
                moles,
            } => {
                let (id, key, amount) = (*vessel, species.clone(), *moles);
                if let Some(Event::GasEvolved { moles: total, .. }) =
                    out.iter_mut().find(|candidate| {
                        matches!(candidate, Event::GasEvolved { vessel: v, species: s, .. }
                            if *v == id && *s == key)
                    })
                {
                    total.0 += amount.0;
                    continue;
                }
            }
            Event::GasContained {
                vessel,
                species,
                moles,
            } => {
                let (id, key, amount) = (*vessel, species.clone(), *moles);
                if let Some(Event::GasContained { moles: total, .. }) =
                    out.iter_mut().find(|candidate| {
                        matches!(candidate, Event::GasContained { vessel: v, species: s, .. }
                            if *v == id && *s == key)
                    })
                {
                    total.0 += amount.0;
                    continue;
                }
            }
            // A block of dry ice sublimes across every sub-step of a wait,
            // and the amount differs each time, so identical-words folding
            // let one wait say "changed state" five times. One transition,
            // one line, the moles summed.
            Event::StateChanged {
                vessel,
                species,
                from,
                to,
                kind,
                moles,
                ..
            } => {
                let (id, key, f, t, k, m) = (*vessel, species.clone(), *from, *to, *kind, *moles);
                if let Some(Event::StateChanged { moles: total, .. }) =
                    out.iter_mut().find(|candidate| {
                        matches!(candidate, Event::StateChanged { vessel: v, species: s, from: cf, to: ct, kind: ck, .. }
                            if *v == id && *s == key && *cf == f && *ct == t && *ck == k)
                    })
                {
                    *total = match (*total, m) {
                        (Some(a), Some(b)) => Some(crate::units::Moles(a.0 + b.0)),
                        (a, b) => a.or(b),
                    };
                    continue;
                }
            }
            // A melt that sets while it stands lets crystals out all along.
            Event::Precipitated { .. }
            | Event::Dissolved { .. }
            | Event::Hydrated { .. }
            | Event::MeltedInOwnWater { .. } => {
                if out.iter_mut().any(|told| adds_up(told, &event)) {
                    continue;
                }
            }
            // The boiling point climbs with the pressure; the highest is told.
            Event::BoilingPointRouted {
                vessel,
                species,
                boiling,
                route,
                ..
            } => {
                let (id, key, now, by) = (*vessel, species.clone(), *boiling, *route);
                if let Some(told) = out.iter_mut().find(|candidate| {
                    matches!(candidate, Event::BoilingPointRouted { vessel: v, species: s, route: r, .. }
                        if *v == id && *s == key && *r == by)
                }) {
                    if matches!(told, Event::BoilingPointRouted { boiling: old, .. } if old.0 < now.0) {
                        *told = event;
                    }
                    continue;
                }
            }
            other => {
                if out.contains(other) {
                    continue;
                }
            }
        }
        out.push(event);
    }
    crate::solubility::tell_once(&mut out);
    events.extend(out);
}

/// Adds the amount of `more` to `told` if it is the same solid in the same
/// vessel going the same way.
pub(crate) fn adds_up(told: &mut Event, more: &Event) -> bool {
    match (told, more) {
        (
            Event::Precipitated {
                vessel,
                species,
                moles,
                dry,
            },
            Event::Precipitated {
                vessel: there,
                species: same,
                moles: by,
                dry: as_dry,
            },
        ) if vessel == there && species == same && dry == as_dry => moles.0 += by.0,
        (
            Event::Dissolved {
                vessel,
                species,
                moles,
            },
            Event::Dissolved {
                vessel: there,
                species: same,
                moles: by,
            },
        )
        | (
            Event::GasEvolved {
                vessel,
                species,
                moles,
            },
            Event::GasEvolved {
                vessel: there,
                species: same,
                moles: by,
            },
        )
        | (
            Event::GasAbsorbed {
                vessel,
                species,
                moles,
            },
            Event::GasAbsorbed {
                vessel: there,
                species: same,
                moles: by,
            },
        ) if vessel == there && species == same => moles.0 += by.0,
        (
            Event::StateChanged {
                vessel,
                species,
                from,
                to,
                at,
                moles: Some(moles),
                ..
            },
            Event::StateChanged {
                vessel: there,
                species: same,
                from: out_of,
                to: into,
                at: point,
                moles: Some(by),
                ..
            },
        ) if vessel == there
            && species == same
            && (*from, *to) == (*out_of, *into)
            && (at.0 - point.0).abs() < 1e-6 =>
        {
            moles.0 += by.0;
        }
        (
            Event::Neutralised { vessel, moles },
            Event::Neutralised {
                vessel: there,
                moles: by,
            },
        ) if vessel == there => moles.0 += by.0,
        (
            Event::MeltedInOwnWater {
                vessel,
                hydrate,
                remaining,
                formula_units,
                water,
                ..
            },
            Event::MeltedInOwnWater {
                vessel: there,
                hydrate: same,
                remaining: left,
                formula_units: by,
                water: freed,
                ..
            },
        ) if vessel == there && hydrate == same && remaining == left => {
            formula_units.0 += by.0;
            water.0 += freed.0;
        }
        (
            Event::Hydrated {
                vessel,
                anhydrous,
                hydrate,
                formula_units,
                water,
            },
            Event::Hydrated {
                vessel: there,
                anhydrous: dry,
                hydrate: same,
                formula_units: units,
                water: by,
            },
        ) if vessel == there && anhydrous == dry && hydrate == same => {
            formula_units.0 += units.0;
            water.0 += by.0;
        }
        _ => return false,
    }
    true
}
