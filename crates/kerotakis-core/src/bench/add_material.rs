//! `Operator::AddMaterial` execution on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_add_material(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::AddMaterial {
            vessel,
            material: material_name,
            recipe_id,
            recipe_version,
            total_amount,
            basis,
            sample_seed,
            at,
        } = op
        else {
            unreachable!("apply_add_material called with non-AddMaterial operator");
        };
        let mut events = Vec::new();
        if !total_amount.is_finite() || *total_amount <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        let current = material::lookup(material_name, None)
            .ok_or_else(|| BenchError::UnknownMaterial(material_name.clone()))?;
        let recipe = material::lookup_versioned(recipe_id, *recipe_version)
            .ok_or(BenchError::MaterialRecipeMismatch)?;
        if current.id != recipe.id
            || current.canonical_key != recipe.canonical_key
            || recipe.basis != *basis
        {
            return Err(BenchError::MaterialRecipeMismatch);
        }
        let expansion = recipe
            .expand(*total_amount, *sample_seed)
            .ok_or(BenchError::NonPositiveAmount)?;
        let components = expansion
            .components
            .iter()
            .map(|component| {
                let sid = SpeciesId::new(&component.species_id);
                let data =
                    species::lookup(&sid).ok_or_else(|| BenchError::UnknownSpecies(sid.clone()))?;
                let moles = material_amount_to_moles(&recipe, component.amount, data);
                Ok((sid, data.standard_phase, component.amount, moles))
            })
            .collect::<Result<Vec<_>, BenchError>>()?;
        let mut components = components;
        let mut held_j = 0.0;
        if matches!(
            recipe.physical_form,
            kerotakis_data::MaterialPhysicalForm::HomogeneousLiquid
        ) {
            let mut bottled: Vec<_> = components
                .iter()
                .map(|(sid, phase, _, moles)| (sid.clone(), *phase, *moles))
                .collect();
            held_j = crate::hmix::as_bottled(&mut bottled);
            for (component, (_, phase, _)) in components.iter_mut().zip(bottled) {
                component.1 = phase;
            }
        }

        // Assess the fully expanded prospective mixture once. This
        // avoids allowing a hazardous combination merely because its
        // ingredients happened to be deposited one at a time.
        //
        // KID-3: the screen is told what the vessel held *before*
        // the pour, so it can tell a mixture the learner made from
        // the contents of one reviewed bottle. Lugol's iodine ships
        // iodine and iodide together; screening them against each
        // other raised a "can detonate" banner on a starch test.
        let before = self.vessel(*vessel)?.clone();
        let mut probe = before.clone();
        for (sid, phase, _, moles) in &components {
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

        // The recipe's own basis amount is what the bottle is
        // counted in, so a 5% vinegar bottle empties in millilitres
        // poured — not in moles of acetic acid, which is a number
        // nobody reads off a label.
        let stock_key = material::revision_key(&recipe);
        if let Err(refusal) = self.stock.draw(&stock_key, *total_amount) {
            events.push(stock_refusal_event(*vessel, &stock_key, refusal));
            *disposition = ApplyDisposition::Unchanged;
            return Ok(events);
        }

        let t_in = at.unwrap_or(Kelvin::STANDARD);
        let v = self.vessel_mut(*vessel)?;
        crate::dry_reactions::note_hot_contact(v);
        if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
            let t_new = adiabatic_mix_into(v, t_in, |t| {
                portions_enthalpy(
                    components.iter().filter_map(|(sid, _, _, moles)| {
                        species::lookup(sid).map(|data| (sid, moles.0, data.standard_phase))
                    }),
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
        let coherent = recipe
            .roles
            .iter()
            .any(|role| matches!(role, MaterialRole::CoherentObject));
        if coherent {
            v.material_objects.push(MaterialObject {
                material: recipe.canonical_key.clone(),
                recipe_id: recipe_id.clone(),
                recipe_version: *recipe_version,
                mass_g: *total_amount,
                components: components
                    .iter()
                    .map(|(species, _, _, moles)| ObjectComponent {
                        species: species.clone(),
                        moles: *moles,
                    })
                    .collect(),
                state: MaterialObjectState::default(),
            });
            // A freshly cut fruit surface in contact with water
            // releases part of its fruit acid into the liquid even
            // while the tissue remains a coherent object. This is a
            // bounded teaching extraction (half the acid moves to
            // the immediate liquid), not a transport solver.
            let has_free_water = v.contents.iter().any(|p| {
                matches!(p.phase, Phase::Aqueous | Phase::Liquid)
                    && matches!(p.species.0.as_str(), "water" | "H2O")
                    && p.moles.0 > 1e-6
            });
            if has_free_water {
                let mut transfers: Vec<(SpeciesId, Moles)> = Vec::new();
                for object in &mut v.material_objects {
                    let Some(object_recipe) =
                        material::lookup_versioned(&object.recipe_id, object.recipe_version)
                    else {
                        continue;
                    };
                    if !object_recipe
                        .roles
                        .iter()
                        .any(|role| matches!(role, MaterialRole::BrowningSurface))
                    {
                        continue;
                    }
                    for component in &mut object.components {
                        if matches!(component.species.0.as_str(), "malic_acid" | "citric_acid")
                            && component.moles.0 > 1e-9
                        {
                            let release = component.moles.0 * 0.5;
                            component.moles = Moles(component.moles.0 - release);
                            if let Some(data) = species::lookup(&component.species) {
                                object.mass_g =
                                    (object.mass_g - release * data.molar_mass).max(0.0);
                            }
                            transfers.push((component.species.clone(), Moles(release)));
                        }
                    }
                }
                for (sid, moles) in transfers {
                    let phase = species::lookup(&sid)
                        .map(|data| data.standard_phase)
                        .unwrap_or(Phase::Liquid);
                    v.deposit(sid, moles, phase);
                }
            }
        } else {
            let (lump_um, piece) = match &recipe.physical_form {
                kerotakis_data::MaterialPhysicalForm::CompositeObject {
                    geometry: Some(geometry),
                } => (
                    geometry.characteristic_length_m.map(|m| m * 1e6),
                    geometry.piece,
                ),
                _ => Default::default(),
            };
            v.excess_enthalpy_j += held_j;
            for (sid, phase, _, moles) in &components {
                v.deposit_lot(
                    sid.clone(),
                    *moles,
                    *phase,
                    Some(format!("material recipe {recipe_id}")),
                    // The rate models read a grain of a mineral or a metal.
                    (*phase == Phase::Solid
                        && (crate::mineral_rate::lookup(&sid.0).is_some()
                            || crate::potential_redox::attacks_metal(&sid.0)
                            || crate::kinetics::acid_dissolution_row(&sid.0).is_some()))
                    .then_some(lump_um)
                    .flatten(),
                );
                if let Some(lot) = v.lots.last_mut() {
                    if lot.particle_size_um.is_some() {
                        lot.piece = piece;
                    }
                }
            }
        }
        if !coherent && expansion.unresolved_amount > 0.0 {
            v.unresolved_materials.push(UnresolvedMaterialPortion {
                material: material_name.clone(),
                recipe_id: recipe_id.clone(),
                recipe_version: *recipe_version,
                basis: *basis,
                amount: expansion.unresolved_amount,
                protein_denatured_fraction: 0.0,
                protein_extracted_fraction: 0.0,
                enzyme_hydrolysis: None,
            });
        }
        events.push(Event::MaterialAdded {
            vessel: *vessel,
            material: material_name.clone(),
            recipe_id: recipe_id.clone(),
            recipe_version: *recipe_version,
            total_amount: *total_amount,
            basis: *basis,
            sample_seed: *sample_seed,
            components: components
                .iter()
                .map(|(species, _, basis_amount, moles)| MaterialComponentAdded {
                    species: species.clone(),
                    basis_amount: *basis_amount,
                    moles: *moles,
                })
                .collect(),
            unresolved_amount: expansion.unresolved_amount,
        });
        if let Some(spread) = crate::surface_spread::after_material_added(v, &recipe) {
            let material = v
                .surface_particles
                .as_ref()
                .map(|particles| particles.material.clone())
                .unwrap_or_else(|| "floating particles".to_string());
            events.push(Event::SurfaceSpread {
                vessel: *vessel,
                material,
                from_cleared_fraction: spread.from_cleared_fraction,
                to_cleared_fraction: spread.to_cleared_fraction,
                coverage_fraction: spread.coverage_fraction,
            });
        }
        let colour_components = components
            .iter()
            .map(|(species, _, _, moles)| (species.clone(), *moles))
            .collect::<Vec<_>>();
        if let Some(spread) =
            crate::surface_colour::after_material_added(v, &recipe, &colour_components)
        {
            events.push(Event::SurfaceColourSpread {
                vessel: *vessel,
                from_spread_fraction: spread.from_spread_fraction,
                to_spread_fraction: spread.to_spread_fraction,
                spot_count: spread.spot_count,
            });
        }
        precipitate_declared_soap(v, &recipe, &mut events);
        recognize_lemon_paper_mark(v, &mut events);
        Ok(events)
    }
}
