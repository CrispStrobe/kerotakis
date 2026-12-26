//! Reagent addition, dilution, water-dipping, and discard execution on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_add(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Add {
                vessel,
                species: sid,
                moles,
                at,
            } => {
                if !moles.0.is_finite() {
                    events.push(stock_refusal_event(
                        *vessel,
                        &sid.0,
                        crate::stock::StockRefusal::InvalidRequest { requested: moles.0 },
                    ));
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
                if moles.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let data =
                    species::lookup(sid).ok_or_else(|| BenchError::UnknownSpecies(sid.clone()))?;

                // A reagent arrives at the room's temperature unless the
                // learner said otherwise — or unless it is a condensed gas,
                // which arrives at its own sublimation or boiling point,
                // because dry ice at 25 °C is not a thing a bottle can hold.
                let t_in = at.unwrap_or_else(|| {
                    crate::phase_route::arrives_at_k(&sid.0).map_or(Kelvin::STANDARD, Kelvin)
                });
                // And it arrives in the phase its own melting point gives at
                // that temperature, not the 25 °C `standard_phase`: cetane
                // poured at 10 °C is a solid (see `stocked_phase`).
                let arriving = crate::phase_route::stocked_phase(data, t_in.0);

                // L0 runs against the prospective state, before mutation.
                let mut probe = self.vessel(*vessel)?.clone();
                probe.deposit(sid.clone(), *moles, arriving);
                match screen.assess(&probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // BRD-002: the bottle is drawn only once the safety screen
                // has let the operation through — a vetoed dispense must
                // not cost the shelf anything, because it never happened.
                if let Err(refusal) = self.stock.draw(&sid.0, moles.0) {
                    events.push(stock_refusal_event(*vessel, &sid.0, refusal));
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }

                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, t_in, |t| {
                        portions_enthalpy([(sid, moles.0, arriving)], t_in.0, t)
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: v.id,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                v.deposit_lot(
                    sid.clone(),
                    *moles,
                    arriving,
                    Some("reagent bottle".to_string()),
                    None,
                );
                // An acid the registry gives no heat of dissolving is taken as
                // arriving dissolved, at the strength it has in this water, so
                // it brings the heat it still holds there.
                if arriving == Phase::Liquid && data.dissolution_enthalpy_kj.is_none() {
                    v.excess_enthalpy_j +=
                        crate::electrolyte::joining_enthalpy_j(v, &sid.0, moles.0);
                }
                let total_after = v.moles_of(sid);
                events.push(Event::Added {
                    vessel: *vessel,
                    species: sid.clone(),
                    moles: *moles,
                    total_after: Some(total_after),
                });
                // A dose of a soluble gas (SO2, H2S) poured into an open
                // vessel has no headspace to wait in: it dissolves up to its
                // bubble threshold and the rest escapes, exactly as the same
                // gas made by a rate law does (C1 sulfur lane, 2026-11-24).
                if arriving == Phase::Gas
                    && crate::volatility::OPEN_BOUNDARY_UPTAKE.contains(&sid.0.as_str())
                {
                    events.extend(crate::volatility::settle_open_vessel_dose(
                        v,
                        &[(sid.clone(), moles.0)],
                    ));
                }
            }
            _ => unreachable!("apply_add called with non-Add operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_add_solution(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::AddSolution {
                vessel,
                solute,
                solute_moles,
                water_moles,
                label,
                density_basis,
                at,
            } => {
                if !solute_moles.0.is_finite()
                    || !water_moles.0.is_finite()
                    || solute_moles.0 <= 0.0
                    || water_moles.0 < 0.0
                {
                    return Err(BenchError::NonPositiveAmount);
                }
                let water = SpeciesId::new("water");
                let mut portions = vec![(solute.clone(), *solute_moles)];
                if water_moles.0 > 0.0 {
                    portions.push((water.clone(), *water_moles));
                }
                let mut portions = portions
                    .into_iter()
                    .map(|(sid, moles)| {
                        let data = species::lookup(&sid)
                            .ok_or_else(|| BenchError::UnknownSpecies(sid.clone()))?;
                        Ok((sid, data.standard_phase, moles))
                    })
                    .collect::<Result<Vec<_>, BenchError>>()?;
                let held_j = crate::hmix::as_bottled(&mut portions);
                // It is called a solution, so the solute is in it dissolved, and
                // a salt has come apart.
                if water_moles.0 > 0.0 && portions[0].1 == Phase::Solid {
                    portions[0].1 = Phase::Aqueous;
                }
                let mut in_bottle = portions.clone();
                let apart = species::lookup(solute)
                    .filter(|_| water_moles.0 > 0.0)
                    .and_then(|data| crate::solution_stock::as_ions(data, solute_moles.0));
                if let Some((ions, crystal_water)) = apart {
                    in_bottle[1].2 .0 += crystal_water.0;
                    let ions = ions
                        .into_iter()
                        .map(|(ion, moles)| (ion, Phase::Aqueous, moles));
                    in_bottle.splice(..1, ions);
                }

                // One bottle: the screen sees the solute with its water,
                // exactly as a reviewed material recipe is screened.
                let before = self.vessel(*vessel)?.clone();
                let mut probe = before.clone();
                for (sid, phase, moles) in &portions {
                    probe.deposit(sid.clone(), *moles, *phase);
                }
                match screen.assess_pour(&before, &probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // Draw both bottles or neither.
                let mut stock = self.stock.clone();
                for (sid, _, moles) in &portions {
                    if let Err(refusal) = stock.draw(&sid.0, moles.0) {
                        events.push(stock_refusal_event(*vessel, &sid.0, refusal));
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }
                self.stock = stock;

                let t_in = at.unwrap_or(Kelvin::STANDARD);
                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, t_in, |t| {
                        portions_enthalpy(
                            in_bottle
                                .iter()
                                .map(|(sid, phase, moles)| (sid, moles.0, *phase)),
                            t_in.0,
                            t,
                        )
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: v.id,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                // What the bottled solution still holds at its own strength
                // comes out as the vessel's water dilutes it.
                v.excess_enthalpy_j += held_j;
                for (sid, phase, moles) in &in_bottle {
                    v.deposit_lot(
                        sid.clone(),
                        *moles,
                        *phase,
                        Some(format!("{label} {} solution", solute.0)),
                        None,
                    );
                }
                for (sid, _, moles) in &portions {
                    let total_after = v.moles_of(sid);
                    events.push(Event::Added {
                        vessel: *vessel,
                        species: sid.clone(),
                        moles: *moles,
                        total_after: Some(total_after),
                    });
                }
                events.push(Event::SolutionAdded {
                    vessel: *vessel,
                    solute: solute.clone(),
                    label: label.clone(),
                    solute_moles: *solute_moles,
                    water_moles: *water_moles,
                    density_basis: density_basis.clone(),
                });
            }
            _ => unreachable!("apply_add_solution called with non-AddSolution operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_discard(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Discard { vessel } => {
                // A closed boundary is holding an atmosphere of its own.
                // Tipping it into the bin would make that gas vanish with
                // no line saying where it went, so the refusal names the
                // one move that fixes it.
                let source = self.vessel(*vessel)?;
                if matches!(
                    source.headspace,
                    Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
                ) {
                    return Err(BenchError::VesselSealed(*vessel));
                }

                // The ledger is read before anything moves, so a refusal
                // costs nothing and the line cannot describe a state that
                // never existed.
                let mut discarded: Vec<DiscardedPortion> = source
                    .contents
                    .iter()
                    .filter(|portion| portion.phase != Phase::Gas)
                    .filter(|portion| portion.moles.0 > 1e-15)
                    .map(|portion| DiscardedPortion {
                        species: portion.species.clone(),
                        moles: portion.moles,
                        phase: portion.phase,
                    })
                    .collect();
                // Largest first, ties broken by name: a total order, because
                // the same discard has to print the same way on the desktop
                // and in the browser.
                discarded.sort_by(|a, b| {
                    b.moles
                        .0
                        .partial_cmp(&a.moles.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| a.species.0.cmp(&b.species.0))
                });
                let mut materials: Vec<String> = source
                    .unresolved_materials
                    .iter()
                    .filter(|portion| portion.amount > 1e-15)
                    .map(|portion| portion.material.clone())
                    .collect();
                materials.sort();
                materials.dedup();
                let moles_total = Moles(discarded.iter().map(|portion| portion.moles.0).sum());
                let mass_before = source.mass().0;

                if self.move_to_spill(
                    *vessel,
                    &SpillDestination::Waste,
                    1.0,
                    SpillKind::Discarded,
                    screen,
                    &mut events,
                )? {
                    // Weighed as a difference, so whatever the vessel holds
                    // that this move does not take — a sorbent bed, a lump
                    // of chalk, an exchanger's load — cannot be counted as
                    // thrown away.
                    let grams_total = mass_before - self.vessel(*vessel)?.mass().0;

                    // The headspace above what was tipped away goes to the
                    // room, exactly as it does when a vessel is opened. The
                    // boundary itself is untouched: an open vessel stays
                    // open, and a swept one keeps its carrier gas.
                    let v = self.vessel_mut(*vessel)?;
                    let gases = vent_headspace(v);
                    v.refresh_pressure();
                    for (species, moles) in gases {
                        events.push(Event::GasEvolved {
                            vessel: *vessel,
                            species,
                            moles,
                        });
                    }

                    events.push(Event::Discarded {
                        vessel: *vessel,
                        into: SpillDestination::Waste,
                        moles_total,
                        grams_total,
                        species: discarded,
                        materials,
                    });
                } else {
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
            }
            _ => unreachable!("apply_discard called with non-Discard operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_dip_in_water(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::DipInWater { vessel, water } => {
                if vessel == water {
                    return Err(BenchError::SelfTransfer);
                }
                let atm = crate::units::Pascal::ATMOSPHERIC.0;
                let water_liquid = self.vessel(*water)?.liquid_volume().0;
                if water_liquid <= 1e-9 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let (headspace_volume, pressure_before, removable_gas, gas_total) = {
                    let target = self.vessel(*vessel)?;
                    let volume = match target.headspace {
                        crate::vessel::Headspace::Sealed { volume } => volume.0,
                        _ => return Err(BenchError::NonPositiveAmount),
                    };
                    let soluble = ["HCl", "NH3", "SO2", "H2S"];
                    let mut removable = Vec::new();
                    let mut total = 0.0;
                    for p in &target.contents {
                        if p.phase != Phase::Gas || p.moles.0 <= 0.0 {
                            continue;
                        }
                        total += p.moles.0;
                        if soluble.contains(&p.species.0.as_str()) {
                            removable.push((p.species.clone(), p.moles.0));
                        }
                    }
                    (volume, target.pressure.0, removable, total)
                };
                let absorbed: f64 = removable_gas.iter().map(|(_, n)| *n).sum();
                let remaining_fraction = if gas_total > 0.0 {
                    ((gas_total - absorbed) / gas_total).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let pressure_after = pressure_before * remaining_fraction;
                let deficit = if pressure_after > 0.0 {
                    (1.0 - pressure_after / atm).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let target_capacity = headspace_volume * 0.95;
                let drawn_litres = (headspace_volume * deficit)
                    .min(water_liquid * 0.90)
                    .min(target_capacity)
                    .max(0.0);
                if drawn_litres <= 1e-9 && absorbed <= 1e-12 {
                    return Ok(events);
                }
                // Move the proportionally mixed basin liquid into the tube.
                let fraction = (drawn_litres / water_liquid).clamp(0.0, 1.0);
                let src_portions = self.vessel(*water)?.contents.clone();
                let mut moved_liquid: Vec<(SpeciesId, Moles, Phase)> = Vec::new();
                {
                    let src = self.vessel_mut(*water)?;
                    for portion in src_portions {
                        if !matches!(portion.phase, Phase::Liquid | Phase::Aqueous)
                            || portion.moles.0 <= 0.0
                        {
                            continue;
                        }
                        let take = portion.moles.0 * fraction;
                        if take > 0.0 {
                            src.withdraw_phase(&portion.species, Moles(take), portion.phase);
                            moved_liquid.push((portion.species, Moles(take), portion.phase));
                        }
                    }
                }
                let target = self.vessel_mut(*vessel)?;
                for (species, moles, phase) in moved_liquid {
                    target.deposit(species, moles, phase);
                }
                for (species, moles) in &removable_gas {
                    target.withdraw_phase(species, Moles(*moles), Phase::Gas);
                    target.deposit(species.clone(), Moles(*moles), Phase::Aqueous);
                }
                target.contents.retain(|p| p.moles.0 > 1e-15);
                let new_volume = (headspace_volume - drawn_litres).max(1e-5);
                target.headspace = crate::vessel::Headspace::Sealed {
                    volume: crate::units::Liters(new_volume),
                };
                target.geometry.orientation = crate::apparatus_geometry::Orientation::Inverted;
                target.geometry.submersion = Some(crate::apparatus_geometry::Submersion {
                    basin: true,
                    mouth_depth_m: 0.05,
                    basin_water_liters: water_liquid - drawn_litres,
                });
                target.geometry.water_column_rises += 1.0;
                target.geometry.water_column_has_risen = true;
                target.refresh_pressure();
                let hiss = absorbed > crate::OBSERVABLE_MOLES;
                for (species, moles) in &removable_gas {
                    events.push(Event::GasAbsorbed {
                        vessel: *vessel,
                        species: species.clone(),
                        moles: Moles(*moles),
                    });
                }
                events.push(Event::Dipped {
                    vessel: *vessel,
                    water: *water,
                    litres: drawn_litres,
                    hiss,
                });
            }
            _ => unreachable!("apply_dip_in_water called with non-DipInWater operator"),
        }
        Ok(events)
    }

    pub(super) fn apply_dilute(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        match op {
            Operator::Dilute { vessel, volume } => {
                let water = SpeciesId::new("water");
                let data = species::lookup(&water)
                    .ok_or_else(|| BenchError::UnknownSpecies(water.clone()))?;
                let moles = data.moles_from_liters(*volume);
                if moles.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, Kelvin::STANDARD, |t| {
                        portions_enthalpy([(&water, moles.0, Phase::Liquid)], Kelvin::STANDARD.0, t)
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *vessel,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                v.deposit(water, moles, data.standard_phase);
                events.push(Event::Diluted {
                    vessel: *vessel,
                    volume: *volume,
                    moles,
                });
            }
            _ => unreachable!("apply_dilute called with non-Dilute operator"),
        }
        Ok(events)
    }
}
