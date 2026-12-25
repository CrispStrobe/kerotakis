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
                let to = Kelvin(wanted.max(0.0));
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
                    let could_pay = holds / 1000.0;
                    events.push(Event::not_modeled(
                        *vessel,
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
                                    Slot::number(format!("{:.2}", could_pay)),
                                ),
                                (
                                    "asked".to_string(),
                                    Slot::number(format!("{:.2}", energy.0 / 1000.0)),
                                ),
                            ],
                        ),
                    ));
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
}
