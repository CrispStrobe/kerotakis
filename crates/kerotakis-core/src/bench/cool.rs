//! `Operator::Cool` execution on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_cool(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let Operator::Cool { vessel, energy } = op else {
            unreachable!("apply_cool called with non-Cool operator");
        };
        let mut events = Vec::new();
        if !energy.0.is_finite() || energy.0 < 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        let signed = -energy.0;
        let v = self.vessel_mut(*vessel)?;
        let cp = v.heat_capacity();
        if cp > 0.0 {
            let from = v.temperature;
            {
                // `from + signed/Cp` no longer: the heat a vessel can
                // give up between here and there is the area under its
                // own capacity, and `temperature_after` inverts that.
                // Below absolute zero the integral runs out first, so
                // the shortfall is measured against what the vessel
                // actually holds rather than against a rectangle.
                let holds = -v.energy_between(from.0, 0.0);
                let wanted = if -signed > holds {
                    // Asked for more than there is; the clamp below and
                    // the `NotYetModeled` note both key off this being
                    // negative, as they did.
                    -1.0
                } else {
                    v.temperature_after(signed)
                };
                // A vessel can only give up the heat it has. Clamping
                // at absolute zero and saying nothing let a request for
                // more be silently granted: two grams of magnesia at
                // 2769 °C, asked for 10 kJ it did not hold, came back
                // at exactly −273.15 °C as though that were an answer.
                //
                // No coolant is modelled — `cool` removes energy without
                // a reservoir to remove it into — so the only bound
                // available is the vessel's own heat content, and the
                // bench has to say when a request runs past it. That
                // this bound is absolute zero is itself the tell: long
                // before it the heat capacities have stopped describing
                // anything, because even a tabulated curve runs out of
                // table around 100-300 K and is held flat below it.
                // S6 (2026-11-28 sweep): a liquid solution whose
                // freezing the state equilibrator cannot place above
                // its own partial-freezing boundary (an out-of-range
                // or non-finite liquidus, or one at or below the
                // boundary) has no computed phase change to absorb
                // the dose there. Carrying the thermometer past the
                // boundary the bench itself announces produced a
                // KNO3 brine "colourless and clear" at -67.9 C. The
                // sensible arm therefore stops AT the boundary and
                // says how much of the dose was not removed. A
                // solution whose freezing IS owned above the
                // boundary keeps the existing path, where latent
                // heat pays the dose.
                // What the chilled solution can no longer hold crystallises,
                // and the crystals pay part of the dose.
                let crystals = if wanted > 0.0 {
                    let mut chilled = v.clone();
                    chilled.temperature = Kelvin(wanted);
                    let crystals = crate::hmix::let_crystals_out(&mut chilled);
                    if !crystals.is_empty() {
                        chilled.resolved.invalidate();
                        *v = chilled;
                    }
                    crystals
                } else {
                    Vec::new()
                };
                let (wanted, from_crystals) = if crystals.is_empty() {
                    (wanted, 0.0)
                } else {
                    let k = v.temperature.0;
                    (k, energy.0 + v.energy_between(from.0, k))
                };
                let boundary = crate::states::BRINE_MODEL_MIN_K;
                let stops_at_freezing_boundary = wanted < boundary && freezing_boundary_binds(v);
                let wanted = if stops_at_freezing_boundary {
                    wanted.max(from.0.min(boundary))
                } else {
                    wanted
                };
                // Halfway for now: what condenses or sets on the way warms it
                // again, and nothing else is to liquefy meanwhile. The rest is
                // `draw_remaining_cold`'s.
                let to = if wanted < 0.0 {
                    Kelvin(0.5 * from.0)
                } else {
                    Kelvin(wanted)
                };
                let moved = -v.energy_between(from.0, to.0);
                v.temperature = to;
                events.push(Event::TemperatureChanged {
                    vessel: *vessel,
                    from,
                    to,
                });
                events.extend(crystals.into_iter().map(|out| out.event(*vessel)));
                events.push(Event::EnergyTransferred {
                    vessel: *vessel,
                    heating: false,
                    requested_j: energy.0,
                    delivered_j: moved + from_crystals,
                    time_coupled: false,
                    // No coolant is modelled, so there is no cold body
                    // to name and no floor of its temperature to quote.
                    source: None,
                    ceiling_k: None,
                    // The rest of what crossed was paid by the crystals, not
                    // by the thermometer.
                    sensible_j: moved,
                    wall_capacity_j_per_k: None,
                    passes: 1,
                    capped: false,
                });
                brown_dry_lemon_mark(v, &mut events);
                if stops_at_freezing_boundary {
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::new(
                            "not-modeled.cooling-stopped-at-freezing-boundary",
                            "cooling stopped at the partial-freezing model boundary of \
     {temperature} °C: below it this solution needs salt crystallisation and a \
     solute-specific eutectic phase diagram, which are not modelled, so the \
     remaining {remaining} kJ of the {asked} kJ asked for were not removed",
                            vec![
                                (
                                    "temperature".to_string(),
                                    Slot::number(format!("{:.1}", Kelvin(boundary).to_celsius())),
                                ),
                                (
                                    "remaining".to_string(),
                                    Slot::number(format!(
                                        "{:.2}",
                                        ((energy.0 - moved - from_crystals) / 1000.0).max(0.0)
                                    )),
                                ),
                                (
                                    "asked".to_string(),
                                    Slot::number(format!("{:.2}", energy.0 / 1000.0)),
                                ),
                            ],
                        ),
                    ));
                }
                if wanted < 0.0 {
                    events.push(ran_out(*vessel, holds, energy.0));
                }
            }
        } else {
            events.push(Event::not_modeled(
                *vessel,
                crate::ops::NotModelledCause::NoSolver,
                Phrase::bare(
                    "not-modeled.cooling-an-empty-vessel",
                    "cooling an empty vessel (container heat capacity not modelled)",
                ),
            ));
        }
        Ok(events)
    }

    /// Take what is left of a cooling dose, pass by pass.
    ///
    /// `apply_cool` can only take the warmth the contents hold, down to
    /// absolute zero. What condenses, sets or freezes there gives up more than
    /// that and is warm again afterwards: steam three times what it holds.
    /// So the rest is asked of it again, until the dose is taken or a pass
    /// leaves nothing to take.
    pub(super) fn draw_remaining_cold(
        &mut self,
        id: VesselId,
        solver: &mut dyn Equilibrator,
        events: &mut Vec<Event>,
    ) {
        let short = |event: &Event| {
            matches!(event, Event::NotYetModeled { vessel, reason: Some(reason), .. }
                if *vessel == id && reason.key == RAN_OUT)
        };
        let Some(note) = events.iter().position(short) else {
            return;
        };
        let booked = |event: &Event| {
            matches!(event, Event::EnergyTransferred { vessel, heating: false, .. }
                if *vessel == id)
        };
        let Some(Event::EnergyTransferred {
            requested_j,
            delivered_j,
            ..
        }) = events.iter().find(|event| booked(event))
        else {
            return;
        };
        let (requested, mut taken) = (*requested_j, *delivered_j);
        let mut passes = 1u32;
        let mut capped = false;
        // How cold the last pass left it before the solvers had their turn.
        let mut chilled = events.iter().find_map(|event| match event {
            Event::TemperatureChanged { vessel, from, .. } if *vessel == id => Some(0.5 * from.0),
            _ => None,
        });
        while requested - taken > 1e-6 {
            let Ok(vessel) = self.vessel_mut(id) else {
                break;
            };
            let now = vessel.temperature;
            let holds = -vessel.energy_between(now.0, 0.0);
            if !holds.is_finite() || holds <= 1e-6 || freezing_boundary_binds(vessel) {
                break;
            }
            if passes >= HEAT_DELIVERY_PASSES {
                capped = true;
                break;
            }
            let gave_heat = chilled.is_some_and(|cold| now.0 > cold + 1e-6);
            let floor = if gave_heat { 0.5 * now.0 } else { 0.0 };
            let left = requested - taken;
            let down_to_the_floor = -vessel.energy_between(now.0, floor);
            let (to, chunk) = if left < down_to_the_floor {
                (vessel.temperature_after(-left).max(floor), left)
            } else {
                (floor, down_to_the_floor)
            };
            chilled = Some(to);
            vessel.temperature = Kelvin(to);
            vessel.solution = None;
            vessel.step_start = Some(crate::vessel::StepStart::capture(vessel));
            taken += chunk;
            passes += 1;
            if solver.applies(vessel) {
                match solver.equilibrate_further(vessel) {
                    Ok(more) => {
                        for event in more {
                            if !events.contains(&event)
                                && !events
                                    .iter_mut()
                                    .any(|told| crate::clock::adds_up(told, &event))
                            {
                                events.push(event);
                            }
                        }
                    }
                    Err(e) => events.push(Event::SolverFailed {
                        reason: e.owned_reason().cloned().map(Box::new),
                        vessel: id,
                        solver: solver.name().to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            vessel.step_start = None;
            vessel.refresh_pressure();
        }
        if requested - taken > 1e-6 {
            events[note] = ran_out(id, taken, requested);
        } else {
            events.remove(note);
        }
        if let Some(Event::EnergyTransferred {
            delivered_j,
            passes: reported,
            capped: hit_cap,
            ..
        }) = events.iter_mut().find(|event| booked(event))
        {
            *delivered_j = taken;
            *reported = passes;
            *hit_cap = capped;
        }
    }
}

const RAN_OUT: &str = "not-modeled.cooling-below-absolute-zero";

/// The contents had no more heat to give.
fn ran_out(vessel: VesselId, held_j: f64, asked_j: f64) -> Event {
    Event::not_modeled(
        vessel,
        crate::ops::NotModelledCause::ModelBoundary,
        Phrase::new(
            "not-modeled.cooling-below-absolute-zero",
            "this vessel had only {available} kJ to give up before absolute \
     zero, and {asked} kJ were asked of it. No coolant \
     is modelled here — nothing sets how cold the \
     surroundings are — so the rest simply could not \
     be removed. The heat a substance holds is \
     integrated over its own heat capacity where \
     the registry carries one, but below about \
     200 K even a tabulated curve has run out of \
     table and is held flat, so this floor is a \
     model boundary rather than a measurement",
            vec![
                (
                    "available".to_string(),
                    Slot::number(format!("{:.2}", held_j / 1000.0)),
                ),
                (
                    "asked".to_string(),
                    Slot::number(format!("{:.2}", asked_j / 1000.0)),
                ),
            ],
        ),
    )
}
