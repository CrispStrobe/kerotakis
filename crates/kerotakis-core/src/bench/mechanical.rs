//! Mechanical bench operators (`Stir`, `Filter`, `Centrifuge`) on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_stir(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let Operator::Stir {
            vessel,
            rpm,
            seconds,
        } = op
        else {
            unreachable!("apply_stir called with non-Stir operator");
        };
        let mut events = Vec::new();
        if !rpm.is_finite() || !seconds.is_finite() || *rpm <= 0.0 || *seconds <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        let v = self.vessel(*vessel)?;
        // A 25 mm bar is the default bench-scale stir bar. The
        // delivered linear speed is physical state, not an animation
        // preset: clients and future transport models consume it.
        let bar_length_m = STIR_BAR_LENGTH_M;
        let tip_speed_m_s = stir_bar_tip_speed_m_s(*rpm);
        let resuspended_fraction = (1.0 - (-tip_speed_m_s * seconds / 0.3).exp()).clamp(0.0, 1.0);
        let solid_portions = v
            .contents
            .iter()
            .filter(|portion| {
                portion.phase == Phase::Solid
                    && !crate::displacement::is_elemental_metal(&portion.species.0)
            })
            .cloned()
            .collect::<Vec<_>>();
        let rate_coupled = solid_portions
            .iter()
            .any(|portion| crate::kinetics::is_surface_catalyst(&portion.species));
        let elapsed_seconds = v.elapsed_seconds;
        let has_liquid = v.liquid_volume().0 > 0.0;
        let vessel_id = v.id;
        let v = self.vessel_mut(*vessel)?;
        let mixed_surface_colours = crate::surface_colour::homogenize(v);
        if has_liquid {
            for portion in solid_portions {
                let mut found = false;
                for lot in &mut v.lots {
                    if lot.species == portion.species && lot.phase == Phase::Solid {
                        lot.suspended_fraction = Some(
                            lot.suspended_fraction
                                .unwrap_or(0.0)
                                .max(resuspended_fraction),
                        );
                        found = true;
                    }
                }
                if !found {
                    v.lots.push(MaterialLot {
                        species: portion.species,
                        moles: portion.moles,
                        phase: Phase::Solid,
                        added_at: elapsed_seconds,
                        hydrated_at: None,
                        source: Some("legacy vessel state".to_string()),
                        particle_size_um: None,
                        piece: Default::default(),
                        suspended_fraction: Some(resuspended_fraction),
                        heat_denatured: false,
                    });
                }
            }
            v.resolved.invalidate();
        }
        events.push(Event::Stirred {
            vessel: vessel_id,
            rpm: *rpm,
            seconds: *seconds,
            bar_length_m,
            tip_speed_m_s,
            resuspended_fraction,
            rate_coupled,
        });
        // KID-13: a suspension dense enough to argue back. Reported
        // here because it is a property of the mixture under *this*
        // stir — the same mixture at rest is a liquid, which is the
        // whole of what oobleck has to teach.
        if let Some(thick) = self
            .vessel(*vessel)
            .ok()
            .and_then(|v| crate::rheology::observe(v, tip_speed_m_s))
        {
            events.push(Event::Thickened {
                vessel: vessel_id,
                solid: SpeciesId::new(thick.solid),
                strength: thick.strength,
                solid_mass_fraction: thick.solid_mass_fraction,
                tip_speed_m_s: thick.tip_speed_m_s,
                sheared_hard: thick.sheared_hard,
            });
        }
        if mixed_surface_colours > 0 {
            events.push(Event::SurfaceColourMixed {
                vessel: vessel_id,
                spot_count: mixed_surface_colours,
            });
        }
        // Stirring is a timed bench operation, not a decorative
        // gesture. Let the selected vessel's slow chemistry run for
        // the delivered duration after the solid has been lifted
        // into suspension. Gravity settling is deliberately disabled
        // while the bar is turning.
        let vessel = self.vessel_mut(*vessel)?;
        let luminol = vessel
            .unresolved_materials
            .iter()
            .any(|p| p.recipe_id.contains("luminol") || p.material.contains("luminol"))
            || vessel.contents.iter().any(|p| p.species.0 == "luminol");
        let dark_copper = vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
        });
        if luminol && dark_copper && *rpm > 50.0 && *seconds > 0.0 {
            vessel.thermal_state.luminol_copper_stirred = true;
        }
        advance_vessel_time(
            vessel,
            *seconds,
            false,
            crate::kinetics::KineticContext {
                mixing_tip_speed_m_s: tip_speed_m_s,
            },
            &mut events,
        )?;
        let before = crate::emulsion::observe(vessel)
            .map(|observation| observation.dispersed_fraction)
            .unwrap_or(0.0);
        if let Some(emulsion) = crate::emulsion::after_stir(vessel, resuspended_fraction) {
            if emulsion.dispersed_fraction > before + 1e-9 {
                events.push(Event::EmulsionChanged {
                    vessel: vessel.id,
                    material: emulsion.material,
                    from_dispersed_fraction: before,
                    to_dispersed_fraction: emulsion.dispersed_fraction,
                    dispersed_volume_l: emulsion.dispersed_volume_l,
                    half_life_seconds: emulsion.half_life_seconds,
                });
            }
        }
        // Mechanical air entrainment is for shaking a surfactant
        // solution with no reaction gas; when the same stir makes
        // gas, the gas-driven foam model owns the dose response.
        let gas_event_this_step = events.iter().any(|event| {
            matches!(
                event,
                Event::GasProduced { .. } | Event::GasEvolved { .. } | Event::GasContained { .. }
            )
        });
        if !gas_event_this_step {
            if let Some(foam) = crate::foam::agitate_air(vessel, *seconds) {
                events.push(Event::FoamChanged {
                    vessel: vessel.id,
                    trapped_gas_liters: foam.trapped_gas_liters,
                    volume_liters: foam.volume_liters,
                    height_cm: foam.height_cm,
                    overflow_liters: foam.overflow_liters,
                    half_life_seconds: foam.half_life_seconds,
                });
            }
        }
        Ok(events)
    }

    pub(super) fn apply_filter(
        &mut self,
        op: &Operator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let Operator::Filter { from, to } = op else {
            unreachable!("apply_filter called with non-Filter operator");
        };
        let mut events = Vec::new();
        if from == to {
            return Err(BenchError::SelfTransfer);
        }
        let separated = self
            .vessel_mut(*from)
            .ok()
            .and_then(crate::biopolymer::separate_curds_and_whey);
        if let Some(sep) = &separated {
            events.push(Event::ReactionOccurred {
                vessel: *from,
                equation: format!(
                    "milk curds separate as retained casein ({:.3} g) and whey carrying dissolved lactose ({:.3} g)",
                    sep.casein_mass_g, sep.lactose_mass_g
                ),
            });
        }
        // Everything liquid + dissolved would move; probe the target.
        let (would_move, t_from) = {
            let src = self.vessel(*from)?;
            let moved: Vec<_> = src
                .contents
                .iter()
                .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                .map(|p| (p.species.clone(), p.moles, p.phase))
                .collect();
            (moved, src.temperature)
        };
        let created_destination = !self.vessels.iter().any(|vessel| vessel.id == *to);
        self.ensure_destination(*to, &mut events);
        let mut probe = self.vessel(*to)?.clone();
        for (s, n, phase) in &would_move {
            probe.deposit(s.clone(), *n, *phase);
        }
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
                if created_destination {
                    self.vessels.retain(|vessel| vessel.id != *to);
                    events.retain(
                        |event| !matches!(event, Event::VesselCreated { vessel } if *vessel == *to),
                    );
                }
                events.push(Event::SafetyVeto { reason });
                *disposition = ApplyDisposition::Unchanged;
                return Ok(events);
            }
        }

        // A full filtration pour also destroys localized surface-drop
        // geometry on both sides; dye conservation remains in the
        // resolved portions transferred below.
        for id in [*from, *to] {
            let count = crate::surface_colour::homogenize(self.vessel_mut(id)?);
            if count > 0 {
                events.push(Event::SurfaceColourMixed {
                    vessel: id,
                    spot_count: count,
                });
            }
        }

        let src = self.vessel_mut(*from)?;
        let aqueous_snapshot = AqueousTransferSnapshot::take(src, 1.0)?;
        // Filtration is the bench's liquid/solid separation step:
        // water-extractable protein in meat and similar materials
        // leaches into the filtrate while the solid remains.
        crate::protein::extract_into_liquid(src);
        let dissolved_protein = src.dissolved_protein_g;
        let dissolved_protein_denatured = src.dissolved_protein_denatured_fraction;
        let dissolved_protein_share = if src.dissolved_protein_g > 0.0 {
            1.0
        } else {
            0.0
        };
        src.dissolved_protein_g = 0.0;
        src.dissolved_protein_denatured_fraction = 0.0;
        // Filtering selects only liquid/aqueous matter. Gas is not
        // a filtrate or an implicit exhaust; preserve its owner.
        src.contents
            .retain(|p| !matches!(p.phase, Phase::Liquid | Phase::Aqueous));
        let dst = self.vessel_mut(*to)?;
        if dissolved_protein_share > 0.0 {
            dst.dissolved_protein_g += dissolved_protein;
            if dissolved_protein > 0.0 {
                dst.dissolved_protein_denatured_fraction = dissolved_protein_denatured;
            }
        }
        if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
            let settled = adiabatic_mix_into(dst, t_from, |t| {
                portions_enthalpy(would_move.iter().map(|(s, n, p)| (s, n.0, *p)), t_from.0, t)
            });
            dst.temperature = settled;
        }
        for (s, n, phase) in would_move {
            dst.deposit(s, n, phase);
        }
        if let Some(aqueous_snapshot) = aqueous_snapshot {
            aqueous_snapshot.deposit(dst)?;
        }
        events.push(Event::Filtered {
            from: *from,
            to: *to,
        });
        Ok(events)
    }

    pub(super) fn apply_centrifuge(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let Operator::Centrifuge {
            vessel,
            rpm,
            seconds,
            rotor_radius_m,
            counterbalance_g,
        } = op
        else {
            unreachable!("apply_centrifuge called with non-Centrifuge operator");
        };
        let mut events = Vec::new();
        let v = self.vessel(*vessel)?;
        if *rpm < 0.0 || *seconds < 0.0 || *rotor_radius_m <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        let sample_mass_g = v.mass().0;
        let counterbalance_g = counterbalance_g.unwrap_or(sample_mass_g);
        let imbalance_g = (sample_mass_g - counterbalance_g).abs();
        if imbalance_g > 0.10 {
            return Err(BenchError::CentrifugeImbalance {
                sample_g: sample_mass_g,
                counterbalance_g,
                imbalance_g,
            });
        }
        let liquid_volume_l = v.liquid_volume().0;
        if liquid_volume_l <= 0.0 {
            return Err(BenchError::CentrifugeUnavailable(
                "a liquid medium is required".to_string(),
            ));
        }
        let fluid_density_kg_m3 =
            1000.0 * crate::buoyancy::liquid_density_g_per_ml(v).unwrap_or(1.0);
        let viscosity_cp = crate::properties::water_viscosity_cp(v.temperature.0)
            .map_err(BenchError::CentrifugeUnavailable)?
            .value;
        let dynamic_viscosity_pa_s = viscosity_cp / 1000.0;
        let mut separations = Vec::new();
        let mut rcf = 0.0;
        for portion in v
            .contents
            .iter()
            .filter(|portion| portion.is_physical_solid())
        {
            let data = species::lookup(&portion.species)
                .ok_or_else(|| BenchError::UnknownSpecies(portion.species.clone()))?;
            let diameter = v
                .lots
                .iter()
                .rev()
                .find(|lot| lot.species == portion.species && lot.phase == Phase::Solid)
                .and_then(|lot| lot.particle_size_um);
            let particle_size_assumed = diameter.is_none();
            let particle_diameter_um = diameter.unwrap_or(100.0);
            let result = crate::centrifuge::run(crate::centrifuge::CentrifugeInput {
                rpm: *rpm,
                seconds: *seconds,
                rotor_radius_m: *rotor_radius_m,
                tube_path_m: 0.04,
                particle_diameter_m: particle_diameter_um * 1e-6,
                particle_density_kg_m3: data.density * 1000.0,
                fluid_density_kg_m3,
                dynamic_viscosity_pa_s,
            })
            .map_err(|error| BenchError::CentrifugeUnavailable(error.to_string()))?;
            rcf = result.rcf;
            separations.push(CentrifugeSeparation {
                species: portion.species.clone(),
                particle_diameter_um,
                particle_size_assumed,
                particle_density_kg_m3: data.density * 1000.0,
                terminal_speed_m_s: result.terminal_speed_m_s,
                distance_m: result.distance_m,
                separated_fraction: result.separated_fraction,
                direction: result.direction,
            });
        }
        if separations.is_empty() {
            return Err(BenchError::CentrifugeUnavailable(
                "no solid particles are present".to_string(),
            ));
        }
        let v = self.vessel_mut(*vessel)?;
        for separation in &separations {
            let remaining = 1.0 - separation.separated_fraction;
            let mut found = false;
            for lot in &mut v.lots {
                if lot.species == separation.species && lot.phase == Phase::Solid {
                    lot.suspended_fraction =
                        Some(lot.suspended_fraction.unwrap_or(1.0) * remaining);
                    found = true;
                }
            }
            if !found {
                let moles = v.moles_of(&separation.species);
                v.lots.push(MaterialLot {
                    species: separation.species.clone(),
                    moles,
                    phase: Phase::Solid,
                    added_at: v.elapsed_seconds,
                    hydrated_at: None,
                    source: Some("solver-created solid".to_string()),
                    particle_size_um: Some(separation.particle_diameter_um),
                    piece: Default::default(),
                    suspended_fraction: Some(remaining),
                    heat_denatured: false,
                });
            }
        }
        v.resolved.invalidate();
        events.push(Event::Centrifuged {
            vessel: *vessel,
            rpm: *rpm,
            seconds: *seconds,
            rotor_radius_m: *rotor_radius_m,
            rcf,
            sample_mass_g,
            counterbalance_g,
            imbalance_g,
            fluid_density_kg_m3,
            dynamic_viscosity_pa_s,
            separations,
            state_coupled: true,
        });
        Ok(events)
    }
}
