//! Gas headspace boundary and gas-transfer execution on [`Bench`].

use super::*;

const COLLECTION_VOLUME_L: f64 = 0.030;

/// Gas outside the bulk headspace that collect_gas can also pick up.
fn separate_gas_moles(v: &Vessel) -> f64 {
    v.dense_gas.iter().map(|layer| layer.moles.0).sum::<f64>()
        + v.local_regions
            .iter()
            .flat_map(|region| &region.products)
            .filter(|p| p.phase == Phase::Gas)
            .map(|p| p.moles.0)
            .sum::<f64>()
}

/// A passive collection tube displaces water at atmospheric pressure.
/// Limit the withdrawal before moving any layer, so gas that cannot fit
/// remains in its original compartment. Count incoming gas as monomers
/// (conservative for associating species).
fn collection_fraction(src: &Vessel, dst: &Vessel, requested: f64) -> f64 {
    use crate::constants::{GAS_CONSTANT, STANDARD_ATMOSPHERE};
    let available = src.gas_moles().0 + separate_gas_moles(src);
    if available <= 0.0 {
        return 0.0;
    }
    let litres = match dst.headspace {
        Headspace::Open => COLLECTION_VOLUME_L,
        Headspace::Sealed { volume } => volume.0,
        Headspace::PressureControlled { .. } | Headspace::Swept { .. } => return requested,
    };
    let t = dst.temperature.0;
    let capacity = STANDARD_ATMOSPHERE * litres / (1000.0 * GAS_CONSTANT * t);
    let held = dst.gas_molecules_in(t, litres) + separate_gas_moles(dst);
    requested.min((capacity - held).max(0.0) / available)
}

impl Bench {
    pub(super) fn apply_gas_boundary(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Seal {
                vessel,
                headspace_volume,
            } => {
                if headspace_volume.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                let previous = v.headspace;
                let source_pressure = v.pressure;
                v.headspace = Headspace::Sealed {
                    volume: *headspace_volume,
                };
                // A dense-gas layer already occupying part of the vessel
                // displaces the room air that can enter when it is sealed:
                // trap room air only in the free volume above the dense gas.
                let dense_total: f64 = v.dense_gas.iter().map(|l| l.moles.0).sum();
                let dense_volume_l = if dense_total > 0.0 {
                    let r = 8_314.462_618;
                    let t = v.temperature.0.max(1.0);
                    dense_total * r * t / source_pressure.0.max(1.0)
                } else {
                    0.0
                };
                let free_volume = (headspace_volume.0 - dense_volume_l).max(0.0);
                let trapped = trap_boundary_gas(v, previous, Liters(free_volume), source_pressure);
                if !v.dense_gas.is_empty() {
                    let dense = std::mem::take(&mut v.dense_gas);
                    for layer in dense {
                        v.deposit(layer.species, layer.moles, Phase::Gas);
                    }
                }
                v.refresh_pressure();
                events.push(Event::VesselSealed {
                    vessel: *vessel,
                    headspace_volume: *headspace_volume,
                    trapped_air: trapped,
                });
            }
            Operator::SetClosure { vessel, closure } => {
                let v = self.vessel_mut(*vessel)?;
                v.closure = *closure;
                events.push(Event::VesselSealed {
                    vessel: *vessel,
                    headspace_volume: v.headspace_volume().unwrap_or(Liters(0.0)),
                    trapped_air: Moles(0.0),
                });
                // A closure is a physical state; the look/test report its
                // effect. Replacing the event with no extra chemistry is
                // deliberate: a stopper fitted to an open vessel has not
                // sealed gas yet until `seal` is used.
            }
            Operator::TransferGas {
                from,
                to,
                fraction,
                dense,
            } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                if !fraction.is_finite() || *fraction < 0.0 || *fraction > 1.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                // Tipping pours a gas down only when the mixture as a whole is
                // heavier than air; its heavy trace does not sort itself out.
                let sinks =
                    !*dense || crate::kit_apparatus::gas_heavier_than_air(self.vessel(*from)?);
                if *fraction > 0.0 && !sinks {
                    events.push(Event::not_modeled(
                    *from,
                    crate::ops::NotModelledCause::ModelBoundary,
                    Phrase::bare(
                        "not-modeled.gas-does-not-pour-down",
                        "the gas here is no heavier than air, so it does not flow down into the other vessel when this one is tipped",
                    ),
                ));
                }
                if *fraction > 0.0 && sinks {
                    let receiver = self.vessel(*to)?;
                    let fraction = if !*dense && receiver.label == "collection_tube" {
                        collection_fraction(self.vessel(*from)?, receiver, *fraction)
                    } else {
                        *fraction
                    };
                    if fraction == 0.0 {
                        return Ok(events);
                    }
                    let src = self.vessel_mut(*from)?;
                    let mut moved: std::collections::BTreeMap<SpeciesId, f64> =
                        std::collections::BTreeMap::new();
                    for p in src.contents.iter_mut() {
                        if p.phase == Phase::Gas {
                            if *dense
                                && !crate::species::lookup(&p.species)
                                    .is_some_and(|d| d.molar_mass > 33.0)
                            {
                                // Pouring a dense gas transfers the heavy
                                // fraction (CO2/SO2/Cl2/HCl), leaving room-air
                                // nitrogen and oxygen behind in the source.
                                continue;
                            }
                            let take = p.moles.0 * fraction;
                            if take > 0.0 {
                                *moved.entry(p.species.clone()).or_default() += take;
                                p.moles = Moles(p.moles.0 - take);
                            }
                        }
                    }
                    src.contents
                        .retain(|p| p.phase != Phase::Gas || p.moles.0 > 0.0);
                    for layer in src.dense_gas.iter_mut() {
                        let take = layer.moles.0 * fraction;
                        if take > 0.0 {
                            *moved.entry(layer.species.clone()).or_default() += take;
                            layer.moles = Moles(layer.moles.0 - take);
                        }
                    }
                    src.dense_gas.retain(|layer| layer.moles.0 > 0.0);
                    // Gas held locally at a heated delivery mouth is moved
                    // with the ordinary headspace gas.
                    for region in &mut src.local_regions {
                        for portion in &mut region.products {
                            if portion.phase == Phase::Gas {
                                let take = portion.moles.0 * fraction;
                                if take > 0.0 {
                                    *moved.entry(portion.species.clone()).or_default() += take;
                                    portion.moles = Moles(portion.moles.0 - take);
                                }
                            }
                        }
                        region
                            .products
                            .retain(|p| p.phase != Phase::Gas || p.moles.0 > 0.0);
                    }
                    src.local_regions.retain(|region| {
                        !region.products.is_empty()
                            || region.ttl_s > 0.0
                            || region.kind != crate::locality::RegionKind::MouthGas
                    });
                    src.refresh_pressure();
                    let dst = self.vessel_mut(*to)?;
                    if moved.keys().any(|species| species.0 == "HCl") {
                        dst.geometry.received_gas_fog = Some("HCl".to_string());
                    }
                    if *dense {
                        for (species, moles) in moved {
                            if let Some(existing) =
                                dst.dense_gas.iter_mut().find(|l| l.species == species)
                            {
                                existing.moles = Moles(existing.moles.0 + moles);
                            } else {
                                dst.dense_gas.push(crate::vessel::DenseGasLayer {
                                    species: species.clone(),
                                    moles: Moles(moles),
                                });
                            }
                            if dst.flame_burning
                                && (species.0 == "CO2" || species.0 == "N2")
                                && moles > crate::kit_apparatus::DENSE_LAYER_MIN_MOLES
                            {
                                dst.flame_burning = false;
                            }
                        }
                    } else {
                        let volume = match dst.label.as_str() {
                            "collection_tube" => COLLECTION_VOLUME_L,
                            "gas_jar" => 0.150,
                            _ => 0.100,
                        };
                        if matches!(dst.headspace, Headspace::Open) {
                            dst.headspace = Headspace::Sealed {
                                volume: Liters(volume),
                            };
                        }
                        for (species, moles) in moved {
                            dst.deposit(species, Moles(moles), Phase::Gas);
                        }
                        dst.refresh_pressure();
                    }
                }
            }
            Operator::Regulate {
                vessel,
                pressure,
                initial_volume,
            } => {
                if pressure.0 <= 0.0 || initial_volume.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                let previous = v.headspace;
                v.headspace = Headspace::PressureControlled {
                    pressure: *pressure,
                    volume: *initial_volume,
                };
                let trapped = trap_boundary_gas(v, previous, *initial_volume, *pressure);
                v.refresh_pressure();
                events.push(Event::VesselPressureControlled {
                    vessel: *vessel,
                    pressure: *pressure,
                    initial_volume: *initial_volume,
                    trapped_gas: trapped,
                });
            }
            Operator::Sweep { vessel, pressure } => {
                if pressure.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                let gases = vent_headspace(v);
                v.headspace = Headspace::Swept {
                    pressure: *pressure,
                };
                v.refresh_pressure();
                events.push(Event::VesselSwept {
                    vessel: *vessel,
                    pressure: *pressure,
                });
                for (species, moles) in gases {
                    events.push(Event::GasEvolved {
                        vessel: *vessel,
                        species,
                        moles,
                    });
                }
            }
            Operator::Open { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                let release_to_flame =
                    v.closure != crate::vessel::MouthClosure::Open && v.label == "collection_tube";
                v.closure = crate::vessel::MouthClosure::Open;
                if release_to_flame {
                    // Removing the stopper from a water-sealed collection
                    // tube exposes the mouth to a flame: the gas is still
                    // there for the immediate pop/blue-flame test.
                    v.refresh_pressure();
                    events.push(Event::VesselOpened { vessel: *vessel });
                } else {
                    let gases = vent_headspace(v);
                    v.headspace = Headspace::Open;
                    v.refresh_pressure();
                    events.push(Event::VesselOpened { vessel: *vessel });
                    for (species, moles) in gases {
                        events.push(Event::GasEvolved {
                            vessel: *vessel,
                            species,
                            moles,
                        });
                    }
                }
            }
            _ => unreachable!("apply_gas_boundary called with non-gas operator"),
        }
        Ok(events)
    }
}
