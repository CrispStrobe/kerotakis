//! Physical, sensory, spill, magnet, ignition, and galvanic-cell operators on [`Bench`].

use super::*;

/// The ignition trial raises a spot to flame temperature without supplying
/// bulk heat. Vaporisation can involve solution state, headspace, carried
/// solutes and gas history together, so roll it back as one transaction.
/// A committed pressure rupture has its own hazard and venting ledger
/// even when no fuel burns. Preserve it and any subsequent flash.
pub(super) fn withdraw_spark(
    vessel: &mut Vessel,
    initial: &Vessel,
    events: &mut Vec<Event>,
) -> ApplyDisposition {
    let burst = events
        .iter()
        .any(|e| matches!(e, Event::Burst { vessel: id, .. } if *id == vessel.id));
    let vaporised = events.iter().any(|e| {
        matches!(e,
            Event::StateChanged { vessel: id, to: Phase::Gas, .. }
            | Event::VapourCarried { vessel: id, .. }
            | Event::Evaporated { vessel: id, .. }
            if *id == vessel.id
        )
    });
    let notice = |e: &Event| {
        matches!(e, Event::NotYetModeled { reason: Some(r), .. }
        if matches!(r.key.as_str(), "not-modeled.decomposition-unsourced" | "not-modeled.organic-salt-at-red-heat"))
    };
    let recheck = events.iter().any(notice);
    let disposition = if vaporised && !burst {
        // The absence and flame colour below must see the original sample.
        vessel.clone_from(initial);
        events.retain(|e| {
            matches!(
                e,
                Event::DidNotIgnite { .. }
                    | Event::BelowAutoignition { .. }
                    | Event::FlameStarved { .. }
                    | Event::SolverFailed { .. }
                    | Event::SafetyVeto { .. }
                    | Event::HazardWarning { .. }
            )
        });
        ApplyDisposition::Unchanged
    } else {
        // Preserve independent chemistry such as acid/carbonate fizz.
        vessel.temperature = initial.temperature;
        let refrozen = crate::phase_route::refreeze_flame_melts(vessel, events);
        vessel.refresh_pressure();
        events.retain(|e| {
            !notice(e)
                && !matches!(
                    e,
                    Event::Ignited { .. }
                        | Event::TemperatureChanged { .. }
                        | Event::ThermalEquilibrium { .. }
                )
        });
        events.extend(refrozen);
        ApplyDisposition::Reequilibrate
    };
    if recheck {
        events.extend(crate::salt_decomposition::unsourced_decompositions(vessel));
    }
    disposition
}

impl Bench {
    pub(super) fn apply_spill_ops(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Spill {
                from,
                destination,
                fraction,
                replay_seed,
            } => {
                if !fraction.is_finite() || !(0.0..=1.0).contains(fraction) {
                    return Err(BenchError::BadFraction);
                }
                if *fraction == 0.0 {
                    return Ok(events);
                }
                if self.is_broken(*from) {
                    return Err(BenchError::BrokenVessel(*from));
                }
                self.move_to_spill(
                    *from,
                    destination,
                    *fraction,
                    SpillKind::Poured,
                    screen,
                    &mut events,
                )?;
                events.push(Event::SpillCreated {
                    destination: destination.clone(),
                    source: *from,
                    fraction: *fraction,
                    replay_seed: *replay_seed,
                });
            }
            Operator::Impact {
                vessel,
                impulse_ns,
                destination_if_broken,
                replay_seed,
            } => {
                if !impulse_ns.is_finite() || *impulse_ns < 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                if self.is_broken(*vessel) {
                    return Err(BenchError::BrokenVessel(*vessel));
                }
                let kind = self.vessel(*vessel)?.label.as_str();
                let threshold = impact_threshold_ns(kind);
                if *impulse_ns < threshold {
                    events.push(Event::CollisionWithstood {
                        vessel: *vessel,
                        impulse_ns: *impulse_ns,
                        replay_seed: *replay_seed,
                    });
                } else {
                    self.move_to_spill(
                        *vessel,
                        destination_if_broken,
                        1.0,
                        SpillKind::Broken,
                        screen,
                        &mut events,
                    )?;
                    self.broken_vessels.push(*vessel);
                    events.push(Event::ContainerBroken {
                        vessel: *vessel,
                        destination: destination_if_broken.clone(),
                        impulse_ns: *impulse_ns,
                        replay_seed: *replay_seed,
                    });
                    events.push(Event::SpillCreated {
                        destination: destination_if_broken.clone(),
                        source: *vessel,
                        fraction: 1.0,
                        replay_seed: *replay_seed,
                    });
                }
            }
            Operator::RecoverSpill {
                destination,
                to,
                fraction,
            } => {
                if !fraction.is_finite() || !(0.0..=1.0).contains(fraction) {
                    return Err(BenchError::BadFraction);
                }
                if *fraction == 0.0 {
                    return Ok(events);
                }
                if self.is_broken(*to) {
                    return Err(BenchError::BrokenVessel(*to));
                }
                if self.recover_spill(destination, *to, *fraction, screen, &mut events)? {
                    events.push(Event::SpillRecovered {
                        destination: destination.clone(),
                        to: *to,
                        fraction: *fraction,
                    });
                } else {
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
            }
            _ => unreachable!("apply_spill_ops called with non-spill operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_magnet_and_ignite(
        &mut self,
        op: &Operator,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Magnet { from, to } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                let (magnetic_solids, remained_ids) = {
                    let src = self.vessel(*from)?;
                    let mag: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| {
                            p.phase == Phase::Solid
                                && species::lookup(&p.species).is_some_and(|d| d.magnetic)
                        })
                        .map(|p| (p.species.clone(), p.moles, p.phase))
                        .collect();
                    let rem: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| {
                            p.phase == Phase::Solid
                                && !species::lookup(&p.species).is_some_and(|d| d.magnetic)
                        })
                        .map(|p| p.species.clone())
                        .collect();
                    (mag, rem)
                };
                if magnetic_solids.is_empty() {
                    events.push(Event::MagnetSeparated {
                        from: *from,
                        to: *to,
                        attracted: vec![],
                        remained: remained_ids,
                    });
                } else {
                    let src = self.vessel_mut(*from)?;
                    src.contents.retain(|p| {
                        !(p.phase == Phase::Solid
                            && species::lookup(&p.species).is_some_and(|d| d.magnetic))
                    });
                    let dst = self.vessel_mut(*to)?;
                    let attracted_ids: Vec<_> =
                        magnetic_solids.iter().map(|(s, _, _)| s.clone()).collect();
                    for (s, n, phase) in magnetic_solids {
                        dst.deposit(s, n, phase);
                    }
                    events.push(Event::MagnetSeparated {
                        from: *from,
                        to: *to,
                        attracted: attracted_ids,
                        remained: remained_ids,
                    });
                }
            }
            Operator::Ignite { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                if v.label == "tea_light"
                    && v.contents
                        .iter()
                        .any(|p| matches!(p.species.0.as_str(), "paraffin" | "candle_wax" | "wax"))
                {
                    v.flame_burning = true;
                }
                if v.is_empty() {
                    // Nothing there is nothing to describe: no candidate,
                    // no gas to take an oxygen fraction of, no gap to any
                    // temperature. `NoFuel` with every reading absent is
                    // the honest shape of an empty beaker.
                    events.push(Event::DidNotIgnite {
                        vessel: *vessel,
                        reason: crate::ops::DidNotIgniteReason::NoFuel,
                        fuel: None,
                        fuel_moles: None,
                        oxygen_fraction: None,
                        gap_k: None,
                    });
                } else if crate::flame::is_flame_test_sample(&v.contents) {
                    // A salt in a flame is a flame test, not a combustion:
                    // nothing here can burn, so no solver is asked whether
                    // it does (AN-001: NaBr went through the thermal solver
                    // and came back "not converged, no fuel"). The cations
                    // colour the flame and the vessel is left as it was.
                    let (lit, refused) = crate::flame::flame_events(*vessel, &v.contents);
                    events.extend(lit);
                    events.extend(refused);
                    *disposition = ApplyDisposition::Unchanged;
                } else if let Some(refused) =
                    crate::flash_point::refusal(v).or_else(|| combustion::metal_will_not_burn(v))
                {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(refused);
                } else if let Some(flame) = combustion::flame_at_spark(v) {
                    // The spark resolved where it is held — in the
                    // headspace gas, on a candle over water, on magnesium
                    // in a closed jar — without raising the whole vessel
                    // to flame temperature (`combustion::flame_at_spark`).
                    if !flame.iter().any(|e| matches!(e, Event::Ignited { .. })) {
                        *disposition = ApplyDisposition::Unchanged;
                    }
                    events.extend(flame);
                } else {
                    // A match brings a small volume to flame temperature.
                    // Whether anything catches is for the solvers to say;
                    // if nothing does, `step_with` puts the spark back out.
                    let from = v.temperature;
                    if from.0 < IGNITION_K {
                        v.temperature = Kelvin(IGNITION_K);
                    }
                    v.ignition = true;
                    v.lit_from = Some(from);
                    let flame = v
                        .contents
                        .iter()
                        .filter_map(|p| species::lookup(&p.species))
                        .find_map(|d| d.flame_colour)
                        .map(str::to_string);
                    events.push(Event::Ignited {
                        vessel: *vessel,
                        flame,
                        energy_j: None,
                    });
                }
            }
            _ => unreachable!("apply_magnet_and_ignite called with non-magnet/ignite operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_cell_and_grind(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Cell { a, b }
            | Operator::Voltmeter {
                positive: a,
                negative: b,
            } => {
                if a == b {
                    return Err(BenchError::SelfTransfer);
                }
                let (va, vb) = (self.vessel(*a)?, self.vessel(*b)?);
                match crate::displacement::cell(va, vb) {
                    Ok(cell) => {
                        let (anode, cathode) = if cell.anode_is_first {
                            (*a, *b)
                        } else {
                            (*b, *a)
                        };
                        if matches!(op, Operator::Voltmeter { .. }) {
                            events.push(Event::VoltmeterRead {
                                positive: *a,
                                negative: *b,
                                volts: if cell.anode_is_first {
                                    -cell.volts
                                } else {
                                    cell.volts
                                },
                            });
                        }
                        events.push(Event::CellVoltage {
                            anode,
                            cathode,
                            volts: cell.volts,
                            standard_volts: cell.standard_volts,
                            notation: cell.notation(),
                            equation: cell.equation(),
                        });
                    }
                    Err(why) => {
                        // A valid equal-potential pair has a signed zero reading.
                        // Keep the legacy cell refusal and every electrode guard.
                        let equal_electrodes = matches!(op, Operator::Voltmeter { .. })
                            && matches!((crate::displacement::open_circuit_electrode(va), crate::displacement::open_circuit_electrode(vb)),
                            (Some(ea), Some(eb)) if (ea.volts - eb.volts).abs() < 1e-12);
                        if equal_electrodes {
                            events.push(Event::VoltmeterRead {
                                positive: *a,
                                negative: *b,
                                volts: 0.0,
                            });
                        } else if let Some(cell) =
                            crate::displacement::acid_zinc_copper_cell(va, vb)
                        {
                            let (anode, cathode) = if cell.anode_is_first {
                                (*a, *b)
                            } else {
                                (*b, *a)
                            };
                            if matches!(op, Operator::Voltmeter { .. }) {
                                events.push(Event::VoltmeterRead {
                                    positive: *a,
                                    negative: *b,
                                    volts: if cell.anode_is_first {
                                        -cell.volts
                                    } else {
                                        cell.volts
                                    },
                                });
                            }
                            events.push(Event::AcidMetalCellVoltage {
                                anode,
                                cathode,
                                volts: cell.volts,
                                ph: cell.ph,
                            });
                        } else {
                            events.push(Event::NoCell { a: *a, b: *b, why });
                        }
                    }
                }
            }
            Operator::Grind {
                vessel,
                species,
                diameter_um,
            } => {
                if !diameter_um.is_finite() || *diameter_um <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let data = species::lookup(species)
                    .ok_or_else(|| BenchError::UnknownSpecies(species.clone()))?;
                let v = self.vessel_mut(*vessel)?;
                let solid_moles = Moles(
                    v.contents
                        .iter()
                        .filter(|portion| {
                            portion.species == *species && portion.phase == Phase::Solid
                        })
                        .map(|portion| portion.moles.0)
                        .sum(),
                );
                if solid_moles.0 <= 0.0 {
                    return Err(BenchError::SolidNotPresent {
                        vessel: *vessel,
                        species: species.clone(),
                    });
                }

                let volume_m3 = solid_moles.0 * data.molar_mass / data.density * 1e-6;
                let surface_area_m2 = 6.0 * volume_m3 / (*diameter_um * 1e-6);
                if !surface_area_m2.is_finite() || surface_area_m2 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let metal = crate::potential_redox::attacks_metal(&species.0)
                    || crate::kinetics::acid_dissolution_row(&species.0).is_some();
                if metal {
                    crate::metal_attack::update_lots(v, &species.0);
                }
                let mut tracked = 0.0;
                for lot in &mut v.lots {
                    if lot.species == *species && lot.phase == Phase::Solid && lot.moles.0 > 0.0 {
                        lot.particle_size_um = Some(*diameter_um);
                        lot.piece = Default::default();
                        tracked += lot.moles.0;
                    }
                }
                // Deposited metal can coexist with a weighed lot. Grinding
                // also sizes the part that has no lot (including old saves).
                if tracked == 0.0 || (metal && tracked < solid_moles.0 * (1.0 - 1e-12)) {
                    let has_liquid = v.liquid_volume().0 > 0.0;
                    v.lots.push(MaterialLot {
                        species: species.clone(),
                        moles: Moles(solid_moles.0 - tracked),
                        phase: Phase::Solid,
                        added_at: v.elapsed_seconds,
                        hydrated_at: None,
                        source: Some("legacy vessel state".to_string()),
                        particle_size_um: Some(*diameter_um),
                        piece: Default::default(),
                        suspended_fraction: Some(if has_liquid { 1.0 } else { 0.0 }),
                        heat_denatured: false,
                    });
                }
                v.resolved.invalidate();
                events.push(Event::Ground {
                    vessel: *vessel,
                    species: species.clone(),
                    diameter_um: *diameter_um,
                    solid_moles,
                    surface_area_m2,
                    rate_coupled: crate::kinetics::is_surface_catalyst(species)
                        || metal
                        || (crate::mineral_rate::lookup(&species.0).is_some()
                            && *diameter_um > crate::mineral_rate::FINE_POWDER_UM),
                });
            }
            _ => unreachable!("apply_cell_and_grind called with non-cell/grind operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_physical_and_sensory(
        &mut self,
        op: &Operator,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Irradiate {
                vessel,
                wavelength_nm,
                irradiance_w_m2,
            } => {
                let v = self.vessel(*vessel)?;
                events.push(Event::Irradiated {
                    vessel: *vessel,
                    wavelength_nm: *wavelength_nm,
                    irradiance_w_m2: *irradiance_w_m2,
                    photolysis_coupled: false,
                });
                // BRD-014.S05: a named material with a UV-attenuation
                // role answers a UV wavelength with the fraction it lets
                // through; everything else is as silent as before.
                for reading in crate::uv::attenuate(v, *wavelength_nm) {
                    events.push(Event::UvAttenuated {
                        vessel: *vessel,
                        material: reading.material,
                        wavelength_nm: reading.wavelength_nm,
                        band: reading.band.as_str().to_string(),
                        transmitted_fraction: reading.transmitted_fraction,
                        mechanism: reading.mechanism,
                    });
                }
            }
            Operator::Particles { vessel } => {
                let v = self.vessel(*vessel)?;
                events.push(Event::ParticlesCounted {
                    vessel: *vessel,
                    census: crate::particles::census(v, 30),
                });
            }
            Operator::Smell { vessel } => {
                let v = self.vessel(*vessel)?;
                let noticed = crate::senses::waft(v);
                for o in &noticed {
                    if o.hazardous {
                        events.push(Event::HazardWarning {
                            severity: crate::solve::Severity::Caution,
                            rule: "hazardous-vapour".to_string(),
                            hazard: o.vapour_hazard(),
                            real_world: "on a real bench this one is never \
                                     smelled directly — fume hood, waft \
                                     only, and some not even then"
                                .to_string(),
                        });
                    }
                }
                events.push(Event::Smelled {
                    vessel: *vessel,
                    notes: noticed
                        .iter()
                        .map(|o| (SpeciesId::new(o.species), o.description.to_string()))
                        .collect(),
                });
            }
            Operator::Taste { vessel } => {
                let v = self.vessel(*vessel)?;
                let notes = crate::sensory::taste(v)
                    .into_iter()
                    .map(str::to_string)
                    .collect::<Vec<_>>();
                events.push(Event::Tasted {
                    vessel: *vessel,
                    notes,
                });
            }
            Operator::Feel { vessel } => {
                let v = self.vessel(*vessel)?;
                let notes = crate::sensory::feel(v)
                    .into_iter()
                    .map(str::to_string)
                    .collect::<Vec<_>>();
                events.push(Event::Felt {
                    vessel: *vessel,
                    notes,
                });
            }
            Operator::SkimFoam { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                let removed = v.foam.volume_liters;
                v.foam.trapped_gas_liters = 0.0;
                v.foam.volume_liters = 0.0;
                v.foam.peak_volume_liters = 0.0;
                v.foam.removed_with_spoon = true;
                events.push(Event::FoamRemoved {
                    vessel: *vessel,
                    volume_liters: removed,
                });
            }
            Operator::WipeSurface { from, to, fraction } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                if !fraction.is_finite() || *fraction < 0.0 || *fraction > 1.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let f = *fraction;
                let mut moved: Vec<(SpeciesId, Moles)> = Vec::new();
                {
                    let src = self.vessel_mut(*from)?;
                    for zone in &mut src.electrode_zones {
                        for portion in &mut zone.products {
                            if portion.phase != Phase::Solid || portion.moles.0 <= 0.0 {
                                continue;
                            }
                            let take = portion.moles.0 * f;
                            if take > 0.0 {
                                portion.moles = Moles(portion.moles.0 - take);
                                moved.push((portion.species.clone(), Moles(take)));
                            }
                        }
                        zone.products.retain(|portion| portion.moles.0 > 1e-15);
                    }
                }
                if !moved.is_empty() {
                    let dst = self.vessel_mut(*to)?;
                    for (species, moles) in moved {
                        dst.deposit(species.clone(), moles, Phase::Solid);
                        events.push(Event::Wiped {
                            from: *from,
                            to: *to,
                            species,
                            moles,
                        });
                    }
                }
            }
            Operator::BurnSpoon { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                let sulfur: f64 = v
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == "S" && p.phase == Phase::Solid)
                    .map(|p| p.moles.0)
                    .sum();
                let oxygen: f64 = v
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == "O2" && p.phase == Phase::Gas)
                    .map(|p| p.moles.0)
                    .sum();
                let extent = sulfur.min(oxygen);
                if extent <= crate::OBSERVABLE_MOLES {
                    return Err(BenchError::NonPositiveAmount);
                }
                v.withdraw_phase(&SpeciesId::new("S"), Moles(extent), Phase::Solid);
                v.withdraw_phase(&SpeciesId::new("O2"), Moles(extent), Phase::Gas);
                v.deposit(SpeciesId::new("SO2"), Moles(extent), Phase::Gas);
                v.contents.retain(|p| p.moles.0 > 1e-15);
                v.refresh_pressure();
                v.geometry.last_ignition = Some(crate::apparatus_geometry::IgnitionRecord {
                    fuel: "sulfur".to_string(),
                    flame: crate::apparatus_geometry::FlameKind::SulfurAir,
                });
                events.push(Event::ReactionOccurred {
                vessel: *vessel,
                equation: "S + O₂ → SO₂↑ (sulfur burns in the suspended spoon inside the covered jar over the water)".to_string(),
            });
            }
            _ => unreachable!("apply_physical_and_sensory called with unsupported operator"),
        }
        Ok(events)
    }
}
