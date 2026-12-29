//! Liquid-liquid extraction (`Extract`) on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_extract(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Extract {
            from,
            to,
            solvent,
            total_solvent,
            stages,
        } = op
        else {
            unreachable!("apply_extract called with non-Extract operator");
        };
        let mut events = Vec::new();
        if from == to {
            return Err(BenchError::SelfTransfer);
        }
        if !total_solvent.0.is_finite() || total_solvent.0 <= 0.0 || *stages == 0 {
            return Err(BenchError::NonPositiveAmount);
        }
        let solvent_data =
            species::lookup(solvent).ok_or_else(|| BenchError::UnknownSpecies(solvent.clone()))?;
        if solvent_data.standard_phase != Phase::Liquid {
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::not_modeled(
                *from,
                crate::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.not-an-extracting-solvent",
                    "{solvent} is not a liquid extracting solvent at room conditions",
                    vec![(
                        "solvent".to_string(),
                        Slot::term("species", solvent_data.name),
                    )],
                ),
            ));
            return Ok(events);
        }

        let water = SpeciesId::new("water");
        let source = self.vessel(*from)?.clone();
        self.validate_numeric_state()?;
        let pair = match crate::solve::try_layered_pair(&source) {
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
        if pair.is_some() {
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::ModelBoundary,
                            Phrase::bare(
                                "not-modeled.staged-extraction-needs-fresh-aqueous",
                                "fresh staged extraction requires one aqueous liquid phase at the start; drain an existing organic layer first",
                            ),
                        ));
            return Ok(events);
        }
        let water_moles: f64 = source
            .contents
            .iter()
            .filter(|portion| portion.species == water && portion.phase == Phase::Liquid)
            .map(|portion| portion.moles.0)
            .sum();
        let water_volume_l = species::lookup(&water)
            .and_then(|data| data.molar_volume_l_per_mol())
            .map(|volume| volume * water_moles)
            .unwrap_or(0.0);
        let organic_volume_l = solvent_data
            .molar_volume_l_per_mol()
            .map(|volume| volume * total_solvent.0)
            .unwrap_or(0.0);
        if water_volume_l <= 0.0 || organic_volume_l <= 0.0 {
            *disposition = ApplyDisposition::Unchanged;
            events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::NoSolution,
                            Phrase::bare(
                                "not-modeled.extraction-needs-water-and-solvent",
                                "liquid-liquid extraction needs a water phase and a liquid extracting solvent with a known molar volume",
                            ),
                        ));
            return Ok(events);
        }

        // Track dissolved and crystalline inventory separately.
        // A distribution coefficient acts on the first. A solid
        // can join only when the empirical row also carries a
        // reviewed aqueous solubility bound.
        //
        // A minor liquid-labelled component of this single liquid
        // phase is owned matter too (the layered-pair gate above
        // already refused a second liquid layer). A reviewed
        // water-miscible liquid such as ethanol is dissolved in the
        // aqueous phase whatever its label; any other liquid owner is
        // named as unsupported rather than silently left behind, the
        // defect that skipped the ester and ethanol of an
        // esterification mixture without a word.
        let mut inventory = std::collections::BTreeMap::<SpeciesId, (f64, f64)>::new();
        let mut unadmitted_liquids = std::collections::BTreeSet::<SpeciesId>::new();
        // Liquid-labelled owners of a partly miscible liquid: admitted
        // as dissolved below only when the whole owned amount is within
        // the reviewed dissolved bound for this much water.
        let mut partly_miscible = std::collections::BTreeMap::<SpeciesId, f64>::new();
        for portion in &source.contents {
            if portion.moles.0 > 0.0 && portion.species != water && portion.species != *solvent {
                let entry = inventory.entry(portion.species.clone()).or_default();
                if portion.phase == Phase::Aqueous {
                    entry.0 += portion.moles.0;
                } else if portion.phase == Phase::Solid {
                    entry.1 += portion.moles.0;
                } else if portion.phase == Phase::Liquid {
                    if crate::apparatus::is_water_miscible_liquid(&portion.species) {
                        entry.0 += portion.moles.0;
                    } else {
                        *partly_miscible.entry(portion.species.clone()).or_default() +=
                            portion.moles.0;
                    }
                }
            }
        }
        for (liquid, liquid_moles) in partly_miscible {
            let owned = inventory.get(&liquid).map(|e| e.0 + e.1).unwrap_or(0.0) + liquid_moles;
            match crate::apparatus::partly_miscible_dissolved_limit_mol(
                &liquid,
                water_moles,
                source.temperature.0,
            ) {
                Some(limit) if owned <= limit => {
                    inventory.entry(liquid).or_default().0 += liquid_moles;
                }
                _ => {
                    unadmitted_liquids.insert(liquid);
                }
            }
        }
        let mut splits = Vec::new();
        let mut outside = Vec::new();
        // SE-002: a small ion facing a hydrocarbon solvent is not a
        // missing coefficient. It stays in the water by a stated,
        // cited rule (`ion_partition`), and the extraction event
        // says so beside the solutes that did move.
        let mut retained = Vec::<crate::ops::RetainedSolute>::new();
        let dissolved_keys: Vec<SpeciesId> = inventory.keys().cloned().collect();
        for (solute, (aqueous_moles, solid_moles)) in inventory {
            if solid_moles <= 0.0
                && aqueous_moles > 0.0
                && crate::ion_partition::retained_in_aqueous(
                    &solute,
                    solvent,
                    dissolved_keys.iter(),
                )
            {
                retained.push(crate::ops::RetainedSolute {
                    class: crate::ion_partition::ion_class(&solute)
                        .unwrap_or("ion")
                        .to_string(),
                    species: solute,
                    moles: Moles(aqueous_moles),
                    rule: crate::ion_partition::RULE.to_string(),
                    provenance: crate::ion_partition::PROVENANCE.to_string(),
                });
                continue;
            }
            if unadmitted_liquids.contains(&solute) {
                // A separate or unreviewed liquid owner has no
                // admitted dissolved share; its partition is not
                // computed from the other labels of the same key.
                outside.push(solute);
                continue;
            }
            let empirical = crate::apparatus::partition_coefficient_row(&solute, solvent, &water);
            if let Some(row) = empirical {
                if crate::apparatus::partition_coefficient(
                    &solute,
                    solvent,
                    &water,
                    source.temperature.0,
                )
                .is_none()
                {
                    events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    Phrase::new(
                                        "not-modeled.water-distribution-coefficient-temperature",
                                        "the {solute} {solvent}/water distribution coefficient is only reviewed at {reviewed} K (tolerance +/- {tolerance} K); this vessel is at {actual} K",
                                        vec![("solute".to_string(), Slot::text(solute.0.clone())), ("solvent".to_string(), Slot::text(solvent.0.clone())), ("reviewed".to_string(), Slot::number(format!("{:.2}", row.reference_temperature_k))), ("tolerance".to_string(), Slot::number(format!("{:.2}", row.temperature_tolerance_k))), ("actual".to_string(), Slot::number(format!("{:.2}", source.temperature.0)))],
                                    ),
                                ));
                    continue;
                }
            }
            let prediction = match try_partition_k(&solute, solvent, &water, source.temperature.0) {
                Ok(Some(prediction)) => prediction,
                Err(error) => {
                    self.validate_numeric_state()?;
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::ModelBoundary,
                        liquid_partition_refusal(&solute, source.temperature.0, error),
                    ));
                    continue;
                }
                Ok(None) => {
                    if aqueous_moles > 0.0 || solid_moles > 0.0 {
                        outside.push(solute);
                    }
                    continue;
                }
            };
            let solubility = species::lookup(&solute).and_then(|data| {
                data.aqueous_solubility_at(source.temperature.0)
                    .map(|grams_per_100_ml| grams_per_100_ml * 10.0 / data.molar_mass)
            });
            let moles = if solid_moles > 0.0 {
                if solubility.is_none() {
                    outside.push(solute);
                    continue;
                }
                aqueous_moles + solid_moles
            } else {
                aqueous_moles
            };
            if moles <= 0.0 {
                continue;
            }
            // SP-011: a distribution coefficient holds for the
            // FREE neutral solute. Where the solute also forms an
            // aqueous-only complex with a dissolved ligand (I2 + I-
            // -> I3-), only the free share partitions and the
            // complex re-equilibrates after every stage.
            let complexation = crate::apparatus::aqueous_only_complex(&solute)
                .map(|row| (row, (row.ligand_moles)(&source)))
                .filter(|(_, ligand)| *ligand > 0.0);
            if let Some((row, ligand)) = complexation {
                if !row.covers(source.temperature.0) {
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::new(
                            "not-modeled.aqueous-complex-temperature",
                            "{solute} also forms {complex} with {ligand} in the water, and that association constant is only reviewed at {reviewed} K (tolerance +/- {tolerance} K); this vessel is at {actual} K, so the free {solute} that partitions is not computed",
                            vec![("solute".to_string(), Slot::text(solute.0.clone())), ("complex".to_string(), Slot::text(row.complex.to_string())), ("ligand".to_string(), Slot::text(row.ligand.to_string())), ("reviewed".to_string(), Slot::number(format!("{:.2}", row.reference_temperature_k))), ("tolerance".to_string(), Slot::number(format!("{:.2}", row.temperature_tolerance_k))), ("actual".to_string(), Slot::number(format!("{:.2}", source.temperature.0)))],
                        ),
                    ));
                    continue;
                }
                if solid_moles > 0.0 {
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::new(
                            "not-modeled.aqueous-complex-with-solid",
                            "undissolved {solute} beside {ligand}: a solid reservoir that also feeds the aqueous {complex} complex during extraction is not yet modelled",
                            vec![("solute".to_string(), Slot::text(solute.0.clone())), ("complex".to_string(), Slot::text(row.complex.to_string())), ("ligand".to_string(), Slot::text(row.ligand.to_string()))],
                        ),
                    ));
                    continue;
                }
                let single = crate::apparatus::extract_free_solute(
                    moles,
                    ligand,
                    water_volume_l,
                    organic_volume_l,
                    prediction.k_organic_over_aqueous,
                    row.association_k_at(source.temperature.0),
                    1,
                );
                let repeated = crate::apparatus::extract_free_solute(
                    moles,
                    ligand,
                    water_volume_l,
                    organic_volume_l / f64::from(*stages),
                    prediction.k_organic_over_aqueous,
                    row.association_k_at(source.temperature.0),
                    *stages as usize,
                );
                splits.push(ExtractionSplit {
                    species: solute,
                    extracted: Moles(repeated.organic_moles),
                    remaining: Moles(repeated.aqueous_moles),
                    partition_k: prediction.k_organic_over_aqueous,
                    single_stage_efficiency: single.efficiency,
                    staged_efficiency: repeated.efficiency,
                    model: format!(
                        "ideal equilibrium stages; fresh equal solvent portions; {}; only free {} partitions, aqueous-only {} with {} re-equilibrated after each stage",
                        prediction.model, row.solute, row.complex, row.ligand
                    ),
                    provenance: format!("{}; {}", prediction.provenance, row.source),
                });
                continue;
            }
            let forms = crate::layers::Undissociated::of(&source, &solute, &solvent.0);
            let (single, repeated) = if prediction.pairs_l_per_mol > 0.0 || !forms.is_all() {
                let saturated =
                    (solid_moles > 0.0).then(|| forms.concentration(aqueous_moles, water_volume_l));
                let shaken = |portion: f64, times: u32| {
                    forms.shaken_out(
                        moles,
                        water_volume_l,
                        portion,
                        prediction.k_organic_over_aqueous,
                        prediction.pairs_l_per_mol,
                        saturated,
                        times,
                    )
                };
                (
                    shaken(organic_volume_l, 1),
                    shaken(organic_volume_l / f64::from(*stages), *stages),
                )
            } else if solid_moles > 0.0 {
                let limit = solubility.expect("solid inventory was gated on solubility");
                let single = crate::apparatus::extract_repeated_with_aqueous_solubility(
                    moles,
                    water_volume_l,
                    organic_volume_l,
                    prediction.k_organic_over_aqueous,
                    limit,
                    1,
                );
                let repeated = crate::apparatus::extract_repeated_with_aqueous_solubility(
                    moles,
                    water_volume_l,
                    organic_volume_l / f64::from(*stages),
                    prediction.k_organic_over_aqueous,
                    limit,
                    *stages as usize,
                );
                let (Some(single), Some(repeated)) = (single, repeated) else {
                    events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    Phrase::new(
                                        "not-modeled.loading-exceeds-capacity",
                                        "the {solute} loading exceeds the reviewed water/{solvent} capacity implied by its {solubility} mol/L aqueous solubility at {temperature} K; a persistent solid/liquid/organic three-phase equilibrium is not yet modelled",
                                        vec![("solute".to_string(), Slot::text(solute.0.clone())), ("solvent".to_string(), Slot::text(solvent.0.clone())), ("solubility".to_string(), Slot::number(format!("{:.6}", limit))), ("temperature".to_string(), Slot::number(format!("{:.2}", source.temperature.0)))],
                                    ),
                                ));
                    continue;
                };
                (single, repeated)
            } else {
                (
                    crate::apparatus::extract(
                        moles,
                        water_volume_l,
                        organic_volume_l,
                        prediction.k_organic_over_aqueous,
                    ),
                    crate::apparatus::extract_repeated(
                        moles,
                        water_volume_l,
                        organic_volume_l / f64::from(*stages),
                        prediction.k_organic_over_aqueous,
                        *stages as usize,
                    ),
                )
            };
            splits.push(ExtractionSplit {
                species: solute,
                extracted: Moles(repeated.organic_moles),
                remaining: Moles(repeated.aqueous_moles),
                partition_k: prediction.k_organic_over_aqueous,
                single_stage_efficiency: single.efficiency,
                staged_efficiency: repeated.efficiency,
                model: format!(
                    "ideal equilibrium stages; fresh equal solvent portions; {}{}",
                    prediction.model,
                    if solid_moles > 0.0 {
                        "; crystalline reservoir replenishes water only to the reviewed saturation concentration"
                    } else {
                        ""
                    }
                ),
                provenance: prediction.provenance,
            });
        }
        if splits.is_empty() && (retained.is_empty() || !outside.is_empty() || !events.is_empty()) {
            if events.is_empty() || !outside.is_empty() {
                // Named rather than inlined: which of the two it is depends
                // on the vessel, and only one of them is a sentence.
                let solutes = if outside.is_empty() {
                    Slot::phrase(Phrase::bare(
                        "not-modeled.any-solute-here",
                        "any solute in this vessel",
                    ))
                } else {
                    Slot::texts(outside.iter().map(|species| species.0.as_str()))
                };
                events.push(Event::not_modeled(
                                *from,
                                crate::ops::NotModelledCause::NotParameterised,
                                Phrase::new(
                                    "not-modeled.no-distribution-coefficient",
                                    "no reviewed {solvent}/water distribution coefficient for {solutes}; no solvent was dispensed and the receiver is unchanged",
                                    vec![
                                        (
                                            "solvent".to_string(),
                                            Slot::text(solvent.0.clone()),
                                        ),
                                        ("solutes".to_string(), solutes),
                                    ],
                                ),
                            ));
            }
            *disposition = ApplyDisposition::Unchanged;
            return Ok(events);
        }
        if !outside.is_empty() {
            events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::NotParameterised,
                            Phrase::new(
                                "not-modeled.extraction-without-coefficient",
                                "the extraction moved the supported solutes, but has no reviewed {solvent}/water distribution coefficient for {solutes}",
                                vec![("solvent".to_string(), Slot::text(solvent.0.clone())), (
                                        "solutes".to_string(),
                                        Slot::texts(
                                            outside.iter().map(|species| species.0.as_str()),
                                        ),
                                    )],
                            ),
                        ));
        }

        let mut probe = source.clone();
        probe.deposit(solvent.clone(), *total_solvent, Phase::Liquid);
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
        if let Ok(existing) = self.vessel(*to) {
            let mut receiver_probe = existing.clone();
            receiver_probe.deposit(solvent.clone(), *total_solvent, Phase::Liquid);
            for split in &splits {
                receiver_probe.deposit(split.species.clone(), split.extracted, Phase::Aqueous);
            }
            match screen.assess(&receiver_probe) {
                SafetyVerdict::Allow => {}
                SafetyVerdict::Warn {
                    severity,
                    rule,
                    hazard,
                    real_world,
                } => {
                    if !events.iter().any(
                        |event| matches!(event, Event::HazardWarning { rule: seen, .. } if seen == &rule),
                    ) {
                        events.push(Event::HazardWarning {
                            severity,
                            rule,
                            hazard,
                            real_world,
                        });
                    }
                }
                SafetyVerdict::Veto { reason } => {
                    events.push(Event::SafetyVeto { reason });
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
            }
        }
        // Refusals above are atomic: a command that cannot be
        // computed must not leave behind even an empty receiver.
        // A broken target is not creatable, so detect that before
        // consuming stock; every other absent target can safely be
        // materialised after the stock draw succeeds.
        if !self.vessels.iter().any(|vessel| vessel.id == *to) && self.broken_vessels.contains(to) {
            return Err(BenchError::NoSuchVessel(*to));
        }
        if let Err(refusal) = self.stock.draw(&solvent.0, total_solvent.0) {
            events.push(stock_refusal_event(*from, &solvent.0, refusal));
            *disposition = ApplyDisposition::Unchanged;
            return Ok(events);
        }
        self.ensure_destination(*to, &mut events);

        let source_temperature = source.temperature;
        let contact_temperature = if matches!(source.thermal_mode, ThermalMode::Adiabatic) {
            adiabatic_mix_into(&source, Kelvin::STANDARD, |temperature| {
                portions_enthalpy(
                    [(solvent, total_solvent.0, Phase::Liquid)],
                    Kelvin::STANDARD.0,
                    temperature,
                )
            })
        } else {
            source_temperature
        };
        if (contact_temperature.0 - source_temperature.0).abs() > 1e-9 {
            events.push(Event::TemperatureChanged {
                vessel: *from,
                from: source_temperature,
                to: contact_temperature,
            });
        }
        {
            let src = self.vessel_mut(*from)?;
            src.temperature = contact_temperature;
            for split in &splits {
                src.withdraw(&split.species, Moles(split.extracted.0 + split.remaining.0));
                src.deposit(split.species.clone(), split.remaining, Phase::Aqueous);
            }
        }
        let incoming = std::iter::once((solvent, total_solvent.0, Phase::Liquid)).chain(
            splits
                .iter()
                .map(|split| (&split.species, split.extracted.0, Phase::Aqueous)),
        );
        let receiver_temperature = {
            let dst = self.vessel(*to)?;
            if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                adiabatic_mix_into(dst, contact_temperature, |temperature| {
                    portions_enthalpy(incoming.clone(), contact_temperature.0, temperature)
                })
            } else {
                dst.temperature
            }
        };
        {
            let dst = self.vessel_mut(*to)?;
            dst.temperature = receiver_temperature;
            dst.deposit_lot(
                solvent.clone(),
                *total_solvent,
                Phase::Liquid,
                Some("fresh extracting solvent".to_string()),
                None,
            );
            for split in &splits {
                dst.deposit(split.species.clone(), split.extracted, Phase::Aqueous);
            }
        }
        events.push(Event::Extracted {
            from: *from,
            to: *to,
            solvent: solvent.clone(),
            total_solvent: *total_solvent,
            stages: *stages,
            solutes: splits,
            retained,
        });
        Ok(events)
    }
}
