//! Gas headspace boundary and gas-transfer execution on [`Bench`].

use super::*;

const COLLECTION_VOLUME_L: f64 = 0.030;

/// A passive collection tube displaces water at atmospheric pressure.
/// Limit the withdrawal before moving any layer, so gas that cannot fit
/// remains in its original compartment.
fn collection_fraction(src: &Vessel, dst: &Vessel, requested: f64) -> f64 {
    use crate::constants::{GAS_CONSTANT, STANDARD_ATMOSPHERE};
    use crate::gas_boundary::transferable_gas;
    use crate::nitrogen_oxides::association_deficit_for;
    let litres = match dst.headspace {
        Headspace::Open => COLLECTION_VOLUME_L,
        Headspace::Sealed { volume } => volume.0,
        Headspace::PressureControlled { .. } | Headspace::Swept { .. } => return requested,
    };
    let t = dst.temperature.0;
    let capacity = STANDARD_ATMOSPHERE * litres / (1000.0 * GAS_CONSTANT * t);
    let available: f64 = transferable_gas(src).map(|(_, n)| n).sum();
    let held: f64 = transferable_gas(dst).map(|(_, n)| n).sum();
    if available <= 0.0 {
        return 0.0;
    }
    let pool = |v: &Vessel, key: &str| -> f64 {
        transferable_gas(v)
            .filter(|(id, _)| id.0 == key)
            .map(|(_, n)| n)
            .sum()
    };
    let molecules = |f: f64| {
        held + f * available
            - association_deficit_for(t, litres, |key| pool(dst, key) + f * pool(src, key))
    };
    // A molecule count is monotone in each incoming pool even with
    // dimerisation. Use the linear solution when no such pool is arriving.
    let free = capacity - molecules(0.0);
    if free <= 0.0 {
        return 0.0;
    }
    if !crate::nitrogen_oxides::ASSOCIATING_GASES
        .iter()
        .any(|(key, _)| pool(src, key) > 0.0)
    {
        return requested.min(free / available);
    }
    if molecules(requested) <= capacity {
        return requested;
    }
    let (mut lo, mut hi) = (0.0, requested);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if molecules(mid) <= capacity {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Withdraw from bulk gas, dense layers and the gas in local regions.
/// Non-gas products and the untransferred fraction keep their locations.
fn withdraw_gas(
    src: &mut Vessel,
    fraction: f64,
    dense: bool,
) -> std::collections::BTreeMap<SpeciesId, f64> {
    let mut moved = std::collections::BTreeMap::new();
    let mut take = |species: &SpeciesId, moles: &mut Moles| {
        let n = moles.0 * fraction;
        if n > 0.0 {
            *moved.entry(species.clone()).or_default() += n;
            moles.0 -= n;
        }
    };
    for p in &mut src.contents {
        if p.phase == Phase::Gas
            && (!dense || crate::species::lookup(&p.species).is_some_and(|d| d.molar_mass > 33.0))
        {
            take(&p.species, &mut p.moles);
        }
    }
    src.contents
        .retain(|p| p.phase != Phase::Gas || p.moles.0 > 0.0);
    for layer in &mut src.dense_gas {
        take(&layer.species, &mut layer.moles);
    }
    src.dense_gas.retain(|layer| layer.moles.0 > 0.0);
    for region in &mut src.local_regions {
        if !region.exposes_gas() {
            continue;
        }
        for p in &mut region.products {
            if p.phase == Phase::Gas {
                take(&p.species, &mut p.moles);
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
    moved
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
                    let moved = withdraw_gas(self.vessel_mut(*from)?, fraction, *dense);
                    if moved.is_empty() {
                        return Ok(events);
                    }
                    let dst = self.vessel_mut(*to)?;
                    // A continuous sweep carries all arrivals out, including
                    // a poured layer. No headspace or dense inventory remains.
                    if matches!(dst.headspace, Headspace::Swept { .. }) {
                        for (species, n) in moved {
                            crate::gas_boundary::release(dst, species, Moles(n), &mut events);
                        }
                        return Ok(events);
                    }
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
                let gases = withdraw_gas(v, 1.0, false);
                v.headspace = Headspace::Swept {
                    pressure: *pressure,
                };
                v.refresh_pressure();
                events.push(Event::VesselSwept {
                    vessel: *vessel,
                    pressure: *pressure,
                });
                for (species, n) in gases {
                    crate::gas_boundary::release(v, species, Moles(n), &mut events);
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
