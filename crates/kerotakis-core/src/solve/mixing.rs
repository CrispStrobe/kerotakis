//! Physical mixing equilibrator and immiscible-layer split helpers.

use super::saturation::{rephase_lots, undissolved_phase_of};
use super::*;

/// Physics pass: thermostatted vessels relax to their bath temperature.
///
/// Thermal mixing itself happens in the bench loop when matter enters at a
/// different temperature; by the time this runs, the vessel already has a
/// single well-defined T.
pub struct MixingEquilibrator;

/// The curated liquid–liquid pairs and the computed verdict: which two
/// layers, if any, this vessel's liquids separate into. Two liquids in
/// one vessel are not automatically one solution — the computed activity
/// decides, and where mixing would raise the Gibbs energy the bench
/// shows what a beaker shows. One source of truth for the solver (which
/// reports the layers) and the bench (whose `drain` verb taps them).
/// Growing the table is data work: a pair enters when its UNIFAC groups
/// are curated and the split is oracle-checked.
pub fn layered_pair(vessel: &Vessel) -> Option<(&'static str, &'static str)> {
    // Read-only callers omit an uncomputed split; operational callers use
    // try_layered_pair to distinguish refusal from a computed single phase.
    try_layered_pair(vessel).ok().flatten()
}

/// Preserve model admission errors before assigning a phase split.
pub fn try_layered_pair(
    vessel: &Vessel,
) -> Result<Option<(&'static str, &'static str)>, kerotakis_thermo::unifac::UnifacError> {
    Ok(crate::layers::try_layers(vessel)?.map(|pair| (pair.upper(), pair.lower())))
}

impl Equilibrator for MixingEquilibrator {
    fn name(&self) -> &'static str {
        "mixing-v0"
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = Vec::new();

        if let ThermalMode::Thermostatted(bath) = vessel.thermal_mode {
            if (vessel.temperature.0 - bath.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from: vessel.temperature,
                    to: bath,
                });
                vessel.temperature = bath;
            }
        }

        let pair = match try_layered_pair(vessel) {
            Ok(pair) => pair,
            Err(error) => {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    crate::bench::liquid_partition_refusal(
                        &SpeciesId::new("hexane"),
                        vessel.temperature.0,
                        error,
                    ),
                ));
                return Ok(events);
            }
        };
        let told = std::mem::replace(&mut vessel.layers_said, pair);
        let still_there = |key: &str| {
            vessel
                .contents
                .iter()
                .any(|p| p.phase == Phase::Liquid && p.species.0 == key && p.moles.0 > 1e-6)
        };
        if let (Some((upper, lower)), None) = (told, pair) {
            // A layer that was drained or boiled off has not mixed.
            if still_there(upper) && still_there(lower) {
                events.push(Event::LayersUnited {
                    vessel: vessel.id,
                    upper: SpeciesId::new(upper),
                    lower: SpeciesId::new(lower),
                });
            }
        }
        if let Some((upper, lower)) = pair.filter(|_| told != pair) {
            events.push(Event::LayersFormed {
                vessel: vessel.id,
                upper: SpeciesId::new(upper),
                lower: SpeciesId::new(lower),
            });
        }
        if vessel
            .contents
            .iter()
            .any(|portion| portion.species.0 == "water" && portion.phase == Phase::Liquid)
        {
            for layer in crate::material::immiscible_liquid_layers(vessel) {
                events.push(Event::MaterialLayersFormed {
                    vessel: vessel.id,
                    upper_material: layer.material,
                    lower: SpeciesId::new("water"),
                });
            }
        }

        // A homogeneous catalyst cannot simultaneously be the concentration
        // in a liquid rate law and a pile of sediment. Move declared
        // solution-catalyst inventory into the aqueous phase as soon as there
        // is water to hold it: melting potassium iodide is a liquid too, and
        // does not dissolve the crystals still in it. This is a phase
        // bookkeeping statement, not a claim that the reduced core engine
        // resolves its individual ions.
        let wet = vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0);
        if wet {
            let dissolved = vessel
                .contents
                .iter()
                .filter(|portion| {
                    portion.phase == Phase::Solid
                        && crate::kinetics::is_solution_catalyst(&portion.species)
                })
                .map(|portion| {
                    let moles = crate::crystallisation::certainly_dissolvable_moles(
                        vessel,
                        &portion.species.0,
                        portion.moles.0,
                    );
                    (portion.species.clone(), Moles(moles))
                })
                .filter(|(_, moles)| moles.0 > 0.0)
                .collect::<Vec<_>>();
            for (species, moles) in dissolved {
                vessel.withdraw_phase(&species, moles, Phase::Solid);
                vessel.deposit(species.clone(), moles, Phase::Aqueous);
                for lot in vessel
                    .lots
                    .iter_mut()
                    .filter(|lot| lot.species == species && lot.phase == Phase::Solid)
                {
                    lot.phase = Phase::Aqueous;
                    lot.suspended_fraction = None;
                }
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species,
                    moles,
                });
            }
            if !events.is_empty() {
                vessel.resolved.invalidate();
            }
        }

        let iodine = crate::starch_iodine::iodine_to_dissolve(vessel);
        if iodine.0 > 0.0 {
            let species = SpeciesId::new("I2");
            vessel.withdraw_phase(&species, iodine, Phase::Solid);
            vessel.deposit(species.clone(), iodine, Phase::Aqueous);
            rephase_lots(vessel, &species, iodine);
            events.push(Event::Dissolved {
                vessel: vessel.id,
                species,
                moles: iodine,
            });
            vessel.resolved.invalidate();
        }

        // Neutral molecular solids with an explicit reviewed room-temperature
        // limit dissolve only up to that finite capacity. This changes phase
        // bookkeeping but makes no pH, ionic-strength, or activity claim.
        //
        for move_ in saturation_moves(vessel) {
            match move_ {
                SaturationMove::Dissolve(solute, moles) => {
                    vessel.withdraw_phase(&solute, moles, undissolved_phase_of(&solute));
                    vessel.deposit(solute.clone(), moles, Phase::Aqueous);
                    rephase_lots(vessel, &solute, moles);
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: solute,
                        moles,
                    });
                    vessel.resolved.invalidate();
                }
                SaturationMove::Separate(solute, moles) => {
                    vessel.withdraw_phase(&solute, moles, Phase::Aqueous);
                    vessel.deposit(solute, moles, Phase::Liquid);
                    vessel.resolved.invalidate();
                }
                SaturationMove::Crystallise(solute, moles) => {
                    if let Some(curve) = crate::crystallisation::curve_for(&solute.0) {
                        let (plan, withdrawn) =
                            crate::crystallisation::withdrawal_plan(vessel, curve, moles.0);
                        for (species, phase, amount) in plan {
                            vessel.withdraw_phase(&species, Moles(amount), phase);
                        }
                        vessel.deposit(solute.clone(), Moles(withdrawn), Phase::Solid);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles: Moles(withdrawn),
                            dry: false,
                        });
                    } else {
                        vessel.withdraw_phase(&solute, moles, Phase::Aqueous);
                        vessel.deposit(solute.clone(), moles, Phase::Solid);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles,
                            // A solubility limit is a property of a solution,
                            // so this route is wet by construction.
                            dry: false,
                        });
                    }
                    vessel.resolved.invalidate();
                }
                SaturationMove::Supersaturated {
                    species,
                    dissolved,
                    capacity,
                } => events.push(Event::Supersaturated {
                    vessel: vessel.id,
                    species,
                    dissolved,
                    capacity,
                }),
            }
        }
        events.extend(crate::layers::announce(vessel, false));
        Ok(events)
    }

    /// ARCH-012: native delta — no clone needed for thermostat check.
    fn equilibrate_delta(
        &mut self,
        vessel: &Vessel,
    ) -> Result<(crate::delta::StateDelta, Vec<Event>), SolveError> {
        use crate::delta::{StateDelta, ThermalDelta};

        let mut delta = StateDelta::new("mixing-v0");
        let mut events = Vec::new();

        if let ThermalMode::Thermostatted(bath) = vessel.thermal_mode {
            if (vessel.temperature.0 - bath.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from: vessel.temperature,
                    to: bath,
                });
                delta = delta.with_thermal(ThermalDelta::SetTemperature(bath));
            }
        }

        if vessel.liquid_volume().0 > 0.0 {
            for portion in vessel.contents.iter().filter(|portion| {
                portion.phase == Phase::Solid
                    && crate::kinetics::is_solution_catalyst(&portion.species)
            }) {
                let moles = crate::crystallisation::certainly_dissolvable_moles(
                    vessel,
                    &portion.species.0,
                    portion.moles.0,
                );
                if moles <= 0.0 {
                    continue;
                }
                delta = delta
                    .with_moles(portion.species.clone(), Phase::Solid, -moles)
                    .with_moles(portion.species.clone(), Phase::Aqueous, moles);
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species: portion.species.clone(),
                    moles: Moles(moles),
                });
            }
        }
        let iodine = crate::starch_iodine::iodine_to_dissolve(vessel);
        if iodine.0 > 0.0 {
            let species = SpeciesId::new("I2");
            delta = delta
                .with_moles(species.clone(), Phase::Solid, -iodine.0)
                .with_moles(species.clone(), Phase::Aqueous, iodine.0);
            events.push(Event::Dissolved {
                vessel: vessel.id,
                species,
                moles: iodine,
            });
        }
        for move_ in saturation_moves(vessel) {
            match move_ {
                SaturationMove::Dissolve(solute, moles) => {
                    delta = delta
                        .with_moles(solute.clone(), undissolved_phase_of(&solute), -moles.0)
                        .with_moles(solute.clone(), Phase::Aqueous, moles.0);
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: solute,
                        moles,
                    });
                }
                SaturationMove::Separate(solute, moles) => {
                    delta = delta
                        .with_moles(solute.clone(), Phase::Aqueous, -moles.0)
                        .with_moles(solute, Phase::Liquid, moles.0);
                }
                SaturationMove::Crystallise(solute, moles) => {
                    if let Some(curve) = crate::crystallisation::curve_for(&solute.0) {
                        let (plan, withdrawn) =
                            crate::crystallisation::withdrawal_plan(vessel, curve, moles.0);
                        for (species, phase, amount) in plan {
                            delta = delta.with_moles(species, phase, -amount);
                        }
                        delta = delta.with_moles(solute.clone(), Phase::Solid, withdrawn);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles: Moles(withdrawn),
                            dry: false,
                        });
                    } else {
                        delta = delta
                            .with_moles(solute.clone(), Phase::Aqueous, -moles.0)
                            .with_moles(solute.clone(), Phase::Solid, moles.0);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles,
                            // A solubility limit is a property of a solution,
                            // so this route is wet by construction.
                            dry: false,
                        });
                    }
                }
                SaturationMove::Supersaturated {
                    species,
                    dissolved,
                    capacity,
                } => events.push(Event::Supersaturated {
                    vessel: vessel.id,
                    species,
                    dissolved,
                    capacity,
                }),
            }
        }
        Ok((delta, events))
    }
}
