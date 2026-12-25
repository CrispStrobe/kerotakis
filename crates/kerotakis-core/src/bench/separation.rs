//! Phase-separation operators (`Evaporate`, `Distil`, `Drain`) on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_evaporate(
        &mut self,
        op: &Operator,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Evaporate { vessel, fraction } = op else {
            unreachable!("apply_evaporate called with non-Evaporate operator");
        };
        let mut events = Vec::new();
        if !(0.0..=1.0).contains(fraction) {
            return Err(BenchError::BadFraction);
        }
        let v = self.vessel_mut(*vessel)?;
        let water = SpeciesId::new("water");
        // Only liquid water evaporates here; ice and vapour are not debited.
        let present = Moles(
            v.contents
                .iter()
                .filter(|p| p.species == water && p.phase == Phase::Liquid)
                .map(|p| p.moles.0)
                .sum(),
        );
        if present.0 <= 0.0 {
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::not_modeled(
                *vessel,
                crate::ops::NotModelledCause::NothingToActOn,
                Phrase::bare(
                    "not-modeled.nothing-to-evaporate",
                    "nothing to evaporate — no water in the vessel",
                ),
            ));
        } else {
            let leaving = Moles(present.0 * fraction);
            // On the hotplate it boils, whatever the thermometer says.
            let carried = crate::solve::carried_by_steam(v, leaving.0);
            let removed = v.withdraw_phase(&water, leaving, Phase::Liquid);
            events.extend(carried.leave(v));
            if *fraction >= 1.0 {
                // Nor does what the gases gave back stay behind.
                let crumb = v.moles_of(&water);
                v.withdraw_phase(&water, crumb, Phase::Liquid);
            }
            // The hotplate also pays for parting the water from what
            // is dissolved in it.
            crate::hmix::excess_taken_from(v);
            events.push(Event::Evaporated {
                vessel: *vessel,
                moles: removed,
            });
            // Taking the last of the solvent leaves dissolved
            // matter with nothing to be dissolved in.
            //
            // The mass is right and the chemistry is not: 0.1 mol of
            // chloride ion, labelled Aqueous, in a beaker holding no
            // water. Nothing catches it either, because with no
            // solvent left no aqueous solver applies — so unlike
            // evaporating to 99%, where all three databases refuse
            // the 100 mol/kgw brine out loud, the impossible state
            // arrives in silence.
            //
            // The bench cannot fix it by crystallising, because
            // which solids form is not decidable from the ions
            // alone: sodium, potassium, chloride and nitrate in one
            // beaker can dry to more than one set of salts, and
            // guessing one would be inventing a result. So it says
            // what it is holding and what it cannot decide.
            // A liquid at least as ready to leave as the water has
            // gone with it; what is left liquid is involatile.
            if v.moles_of(&water).0 <= 0.0 {
                crate::dryness::release_volatile_liquids(v, &mut events);
            }
            let dry =
                v.moles_of(&water).0 <= 0.0 && !v.contents.iter().any(|p| p.phase == Phase::Liquid);
            if dry {
                if let Some(mark) = v.lemon_paper_mark.as_mut() {
                    if !mark.dry {
                        mark.dry = true;
                        events.push(Event::LemonPaperDried { vessel: *vessel });
                    }
                }
            }
            // Said from here, and not from the honesty pass, and
            // the reason is evidence rather than tidiness. "There
            // is no water and something is still filed as
            // dissolved" looks like a stranded solution and is
            // not always one: a kneaded dough holds its water in
            // the flour matrix and pours NONE into the beaker, so
            // a fermentation product filed aqueous beside it
            // would trip that test with nothing wrong. What makes
            // the claim safe is knowing the water LEFT, and only
            // the two places that removed it know that. This is
            // one of them; `solve::StateEquilibrator`'s boiling
            // branch is the other, and it says the same sentence.
            //
            // Since 2026-11-24 (C1 audit) the residue a dry dish CAN
            // only form is booked first (`dryness`): a common-ion
            // residue is decidable, and a molecular solute is its
            // own solid. What is left after that is the genuinely
            // undecidable part, and only that is named stranded.
            let stranded: Vec<&str> = if dry {
                let residue = crate::dryness::crystallise_to_dryness(v);
                events.extend(residue.events);
                events.extend(crate::dryness::residue_heat_capacity_event(v));
                residue.stranded
            } else {
                Vec::new()
            };
            if dry && !stranded.is_empty() {
                events.push(Event::not_modeled(
                    *vessel,
                    crate::ops::NotModelledCause::NoSolver,
                    crate::solve::stranded_solutes(&stranded),
                ));
            }
            // No energy is charged for the vaporisation, and that
            // is decided rather than forgotten: `evaporate` means
            // the dish is on a hotplate, and the ~40.7 kJ/mol comes
            // from outside the ledger as it does in the lab.
            // Charging for it without modelling the burner would
            // have a beaker freeze itself dry, which is further
            // from the truth than saying nothing. The consequence,
            // written up in PLAN's known gaps: the thermometer
            // after this operator is not a claim.
            //
            // While water is left, other liquids would co-evaporate
            // by relative volatility, which is `distil`'s job; say
            // so. Once it has gone the volatile ones went above, and
            // an involatile one is simply still there.
            let other_liquids: Vec<&str> = v
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Liquid && p.species != water)
                .filter_map(|p| species::lookup(&p.species).map(|d| d.name))
                .collect();
            if v.moles_of(&water).0 > 0.0 && !other_liquids.is_empty() {
                events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::NoSolver,
                                Phrase::new(
                                    "not-modeled.co-evaporation",
                                    "co-evaporation of {liquids} needs vapour-liquid equilibrium — that is `distil`'s job; only the water was removed",
                                    vec![(
                                        "liquids".to_string(),
                                        Slot::terms("species", other_liquids),
                                    )],
                                ),
                            ));
            }
        }
        Ok(events)
    }

    pub(super) fn apply_distil(
        &mut self,
        op: &Operator,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Distil {
            from,
            to,
            fraction,
            energy,
            stages,
        } = op
        else {
            unreachable!("apply_distil called with non-Distil operator");
        };
        let mut events = Vec::new();
        let take = match (fraction, energy) {
            (Some(f), None) => {
                if !(0.0..=1.0).contains(f) {
                    return Err(BenchError::BadFraction);
                }
                kerotakis_thermo::vle::StillTake::Fraction(*f)
            }
            (None, Some(e)) => {
                if e.0 < 0.0 {
                    return Err(BenchError::BadFraction);
                }
                kerotakis_thermo::vle::StillTake::EnergyKj(e.0 / 1000.0)
            }
            // Exactly one way of asking; both or neither is a
            // malformed request, not a chemistry question.
            _ => return Err(BenchError::BadFraction),
        };
        if from == to {
            return Err(BenchError::SelfTransfer);
        }
        self.vessel(*to)?; // the receiver must exist before the boil
        let water = SpeciesId::new("water");
        let ethanol = SpeciesId::new("ethanol");
        let src = self.vessel_mut(*from)?;
        match crate::volatility::additional_solvent_cut(src, take, *stages) {
            Err(reason) => {
                *disposition = ApplyDisposition::Unchanged;
                events.push(Event::not_modeled(
                    *from,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
                return Ok(events);
            }
            Ok(Some((ids, cut))) => {
                let t_from = src.temperature;
                let mut components = Vec::new();
                for (id, amount) in ids.into_iter().zip(cut.overhead) {
                    let liquid = src.withdraw_phase(&id, Moles(amount), Phase::Liquid);
                    let aqueous = src.withdraw_phase(
                        &id,
                        Moles((amount - liquid.0).max(0.0)),
                        Phase::Aqueous,
                    );
                    components.push((id, Moles(liquid.0 + aqueous.0)));
                }
                // The burner pays for parting them.
                crate::hmix::excess_taken_from(src);
                let dst = self.vessel_mut(*to)?;
                dst.excess_enthalpy_j +=
                    crate::hmix::condensed_together(components.iter().map(|(id, n)| (id, n.0)));
                if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                    // The condensate is priced along each component's
                    // own Cp(T), the same way the receiver charges its
                    // own contents. A flat `n · Cp` for the incoming
                    // side against an integrated one for the vessel is
                    // exactly the mismatch #509 removed everywhere else.
                    let t_new = adiabatic_mix_into(dst, t_from, |t| {
                        portions_enthalpy(
                            components.iter().map(|(id, n)| (id, n.0, Phase::Liquid)),
                            t_from.0,
                            t,
                        )
                    });
                    if (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *to,
                            from: dst.temperature,
                            to: t_new,
                        });
                    }
                    dst.temperature = t_new;
                }
                for (id, n) in &components {
                    if n.0 > 0.0 {
                        dst.deposit(id.clone(), *n, Phase::Liquid);
                    }
                }
                let amount_of = |key: &SpeciesId| {
                    components
                        .iter()
                        .find(|(id, _)| id == key)
                        .map(|(_, n)| *n)
                        .unwrap_or(Moles(0.0))
                };
                events.push(Event::Distilled {
                    from: *from, to: *to, water: amount_of(&water), ethanol: amount_of(&ethanol),
                    components,
                    model: "Rayleigh batch cut. Activities from measured mutual solubilities (van Laar) for water and a liquid that does not mix with it, from the UNIFAC group model otherwise, and ideal where neither applies; azeotropes and two boiling layers follow from them. Vapour pressures by Clausius-Clapeyron with a constant latent heat within 80 K of every normal boiling point; USCG CHRIS June 1999 fields 9.2/9.3/9.12 for methanol and 2-propanol. Dissolved solids without registered volatility stay behind and lower the vapour pressure of the water. Stages are ideal, at total reflux: an upper bound for a column. Reported energy counts only withdrawn condensate latent heat, excluding reflux/reboiler circulation and sensible heating. Sensible condensate mixing uses the source temperature.".to_string(),
                    at: Kelvin(cut.t_start_k), ended: Kelvin(cut.t_end_k),
                    stages: *stages, energy_kj: cut.energy_kj, azeotropic: false,
                });
                return Ok(events);
            }
            Ok(None) => {}
        }
        // Ethanol counts in either label: with water present the
        // aqueous pass files it as dissolved (it has no derived
        // role, so it dissolves without speciation), and alone it
        // is a liquid. Both are the same volatile matter.
        let w: f64 = src
            .contents
            .iter()
            .filter(|p| p.species == water && p.phase == Phase::Liquid)
            .map(|p| p.moles.0)
            .sum();
        let e: f64 = src
            .contents
            .iter()
            .filter(|p| {
                p.species == ethanol && (p.phase == Phase::Liquid || p.phase == Phase::Aqueous)
            })
            .map(|p| p.moles.0)
            .sum();
        let volatile = w + e;
        if volatile <= 0.0 {
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::not_modeled(
                *from,
                crate::ops::NotModelledCause::NotParameterised,
                Phrase::bare(
                    "not-modeled.distil-without-water-or-ethanol",
                    "distillation of a vessel in which no liquid can boil off",
                ),
            ));
        } else {
            let pressure_kpa = src.pressure.0 / 1000.0;
            match kerotakis_thermo::vle::ethanol_water_still_checked(
                w,
                e,
                take,
                *stages,
                pressure_kpa,
            ) {
                Err(error) => {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::ModelBoundary,
                        binary_still_refusal_phrase(error),
                    ));
                    return Ok(events);
                }
                Ok(cut) => {
                    // The Rayleigh cut: vapour composition follows
                    // the pot as it drifts, through `stages` ideal
                    // stages at total reflux — the honest upper
                    // bound a real column cannot beat. The energy
                    // number is the latent heat the burner paid
                    // and the condenser dumped; it never touches
                    // the vessel ledger, and the event says so.
                    let removed_e = src.withdraw_phases(
                        &ethanol,
                        Moles(cut.ethanol_over),
                        &[Phase::Liquid, Phase::Aqueous],
                    );
                    let removed_w =
                        src.withdraw_phase(&water, Moles(cut.water_over), Phase::Liquid);
                    let at = Kelvin(cut.t_start_c + 273.15);
                    let ended = Kelvin(cut.t_end_c + 273.15);
                    let energy_kj = cut.energy_kj;
                    let azeotropic = cut.azeotrope_limited;
                    // The condensate carries the source's sensible
                    // enthalpy into the receiver (adiabatic mixing,
                    // the decant rule): the boil's latent and
                    // sensible surplus came from the burner and is
                    // externally powered, so the ledger must not
                    // invent it. `at` reports where it boiled, not
                    // what the receiver's thermometer reads.
                    let t_from = src.temperature;
                    crate::hmix::excess_taken_from(src);
                    let dst = self.vessel_mut(*to)?;
                    dst.excess_enthalpy_j += crate::hmix::condensed_together(
                        [(&water, removed_w.0), (&ethanol, removed_e.0)].into_iter(),
                    );
                    if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                        // The distillate arrives as liquid, which is
                        // what it condenses to in the receiver.
                        let t_new = adiabatic_mix_into(dst, t_from, |t| {
                            portions_enthalpy(
                                [
                                    (&water, removed_w.0, Phase::Liquid),
                                    (&ethanol, removed_e.0, Phase::Liquid),
                                ],
                                t_from.0,
                                t,
                            )
                        });
                        if (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                            events.push(Event::TemperatureChanged {
                                vessel: *to,
                                from: dst.temperature,
                                to: t_new,
                            });
                        }
                        dst.temperature = t_new;
                    }
                    if removed_w.0 > 0.0 {
                        dst.deposit(water.clone(), removed_w, Phase::Liquid);
                    }
                    if removed_e.0 > 0.0 {
                        dst.deposit(ethanol.clone(), removed_e, Phase::Liquid);
                    }
                    // Like `evaporate`, the still is externally
                    // powered: the latent heat is billed on the
                    // event, not the ledger, and the thermometer
                    // after this operator is not a claim (PLAN,
                    // known gaps).
                    events.push(Event::Distilled {
                        from: *from,
                        to: *to,
                        water: removed_w,
                        ethanol: removed_e,
                        components: vec![(water, removed_w), (ethanol, removed_e)],
                        model: String::new(),
                        at,
                        ended,
                        stages: *stages,
                        energy_kj,
                        azeotropic,
                    });
                }
            }
        }
        Ok(events)
    }

    pub(super) fn apply_drain(
        &mut self,
        op: &Operator,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Drain { from, to } = op else {
            unreachable!("apply_drain called with non-Drain operator");
        };
        let mut events = Vec::new();
        if from == to {
            return Err(BenchError::SelfTransfer);
        }
        let source = self.vessel(*from)?.clone();
        self.validate_numeric_state()?;
        let pair = match crate::layers::try_layers(&source) {
            Ok(pair) => pair,
            Err(error) => {
                events.push(Event::not_modeled(
                    *from,
                    crate::ops::NotModelledCause::ModelBoundary,
                    liquid_partition_refusal(
                        &SpeciesId::new("hexane"),
                        source.temperature.0,
                        error,
                    ),
                ));
                *disposition = ApplyDisposition::Unchanged;
                return Ok(events);
            }
        };
        let Some(pair) = pair else {
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::not_modeled(
                *from,
                crate::ops::NotModelledCause::NothingToActOn,
                Phrase::bare(
                    "not-modeled.drain-a-single-phase-liquid",
                    "draining a single-phase liquid — the funnel only separates \
                       what the thermodynamics has already split into layers",
                ),
            ));
            return Ok(events);
        };
        let lower_id = SpeciesId::new(pair.lower());
        let organic_id = SpeciesId::new(pair.organic);
        let water_id = SpeciesId::new("water");
        // The lower layer takes its solvent and everything dissolved
        // in it: ions and most solutes go where the water goes, an
        // organic liquid divides by its solubility, and a neutral
        // solute with a distribution coefficient by that. Solids
        // stay behind: a stopcock passes liquid, and a solid sitting
        // in the funnel is a filtration question, not a separation
        // one.
        let lower_of = |aqueous: f64| {
            if pair.organic_on_top {
                aqueous
            } else {
                1.0 - aqueous
            }
        };
        let t_k = source.temperature.0;
        let mut partitioned: Vec<(SpeciesId, f64)> = Vec::new();
        let mut moved: Vec<(SpeciesId, Moles, Phase)> = Vec::new();
        for p in &source.contents {
            let is_solvent = p.phase == Phase::Liquid
                && (p.species == water_id || pair.is_organic(&p.species.0));
            let dissolved = matches!(p.phase, Phase::Aqueous | Phase::Liquid);
            if is_solvent {
                let f = lower_of(pair.aqueous_share_of_liquid(&p.species.0));
                if f > 0.0 {
                    moved.push((p.species.clone(), Moles(p.moles.0 * f), p.phase));
                }
            } else if dissolved {
                if let Some(row) =
                    crate::apparatus::partition_coefficient_row(&p.species, &organic_id, &water_id)
                {
                    if crate::apparatus::partition_coefficient(
                        &p.species,
                        &organic_id,
                        &water_id,
                        t_k,
                    )
                    .is_none()
                    {
                        events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::ModelBoundary,
                            coefficient_temperature_refusal(row, t_k),
                        ));
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }
                match crate::layers::share_between(
                    &source,
                    &pair,
                    &p.species,
                    crate::layers::dissolved_moles(&source, &p.species.0).max(p.moles.0),
                ) {
                    Err(error) => {
                        self.validate_numeric_state()?;
                        events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::ModelBoundary,
                            liquid_partition_refusal(&p.species, t_k, error),
                        ));
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                    Ok(Some(share)) => {
                        let f = share.fraction_lower(&pair);
                        moved.push((p.species.clone(), Moles(p.moles.0 * f), p.phase));
                        if !partitioned.iter().any(|(s, _)| *s == p.species) {
                            partitioned.push((p.species.clone(), f));
                        }
                    }
                    Ok(None) if pair.organic_on_top => {
                        moved.push((p.species.clone(), p.moles, p.phase))
                    }
                    Ok(None) => {}
                }
            }
        }
        self.ensure_destination(*to, &mut events);
        self.vessel(*to)?;
        let solvent_moles = moved
            .iter()
            .filter(|(s, ..)| *s == lower_id)
            .map(|(_, m, _)| m.0)
            .sum::<f64>();
        let excess_moved = {
            let src = self.vessel_mut(*from)?;
            for (spec, m, phase) in &moved {
                src.withdraw_phase(spec, *m, *phase);
            }
            crate::hmix::excess_taken_from(src)
        };
        let t_from = source.temperature;
        let dst = self.vessel_mut(*to)?;
        if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
            let t_new = adiabatic_mix_into(dst, t_from, |t| {
                portions_enthalpy(moved.iter().map(|(s, n, p)| (s, n.0, *p)), t_from.0, t)
            });
            if !moved.is_empty() && (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: *to,
                    from: dst.temperature,
                    to: t_new,
                });
            }
            dst.temperature = t_new;
        }
        for (spec, m, phase) in moved {
            dst.deposit(spec, m, phase);
        }
        dst.excess_enthalpy_j += excess_moved;
        for (species, f) in partitioned {
            events.push(Event::Partitioned {
                vessel: *from,
                species,
                fraction_lower: f,
            });
        }
        events.push(Event::Drained {
            from: *from,
            to: *to,
            solvent: lower_id,
            moles: Moles(solvent_moles),
        });
        Ok(events)
    }
}
