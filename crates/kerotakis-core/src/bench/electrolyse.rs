//! `Operator::Electrolyse` execution on [`Bench`].

use super::*;

impl Bench {
    pub(super) fn apply_electrolyse(&mut self, op: &Operator) -> Result<Vec<Event>, BenchError> {
        let Operator::Electrolyse {
            vessel,
            amps,
            seconds,
        } = op
        else {
            unreachable!("apply_electrolyse called with non-Electrolyse operator");
        };
        let mut events = Vec::new();
        if *amps <= 0.0 || *seconds <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        // Generic paper-wick cell and state-driven multi-electrode
        // / sacrificial-anode bulk cell. Dilute solvent-only cases
        // without those states keep the existing routes below.
        {
            let v = self.vessel(*vessel)?;
            if crate::paper::is_paper(v) {
                let electrons = *amps * *seconds / crate::displacement::FARADAY;
                require_electrolysis_water(v, electrons)?;
                let mut local = Vec::new();
                let v = self.vessel_mut(*vessel)?;
                crate::electrochem::electrolyse_paper(v, *amps, *seconds, &mut local);
                events.extend(local);
                return Ok(events);
            }
            let old_half_cell = crate::displacement::electrolyse(v, *amps, *seconds).is_some()
                && !crate::electrochem::half_cell_metal_is_anode(v, *amps);
            let generic_bulk = crate::electrochem::has_multiple_electrode_metals(v)
                || (!old_half_cell
                    && (crate::electrochem::wants_bulk_cell(v)
                        || crate::electrochem::halide_is_transport_starved(v, *amps)));
            if generic_bulk {
                let electrons = *amps * *seconds / crate::displacement::FARADAY;
                require_electrolysis_water(v, electrons)?;
                let mut local = Vec::new();
                let v = self.vessel_mut(*vessel)?;
                crate::electrochem::electrolyse_bulk(v, *amps, *seconds, &mut local);
                events.extend(local);
                return Ok(events);
            }
        }
        let v = self.vessel(*vessel)?;
        match crate::displacement::electrolyse(v, *amps, *seconds) {
            Some(run) => {
                require_electrolysis_water(v, run.electrons / 2.0)?;
                // The counter-electrode's half-reaction, named
                // before the event rather than only booked after
                // it: an inert anode splits water,
                // 2 H₂O → O₂ + 4 H⁺ + 4 e⁻, so a quarter of an
                // electron's worth of oxygen leaves for every
                // electron the cathode spends. Carried on the
                // event so a renderer can size each end of the
                // cell by what actually comes off it.
                //
                // Note which electron count this is: the WHOLE
                // current's, not the plated metal's. The anode does
                // not know the beaker ran out of copper, and the
                // hydrogen below is what makes those two agree.
                let oxygen = Moles(run.electrons / 4.0);
                let anode_evolves = oxygen.0 > crate::OBSERVABLE_MOLES;
                // What the metal did not take. 2 H₂O + 2 e⁻ → H₂ +
                // 2 OH⁻: in this undivided cell that hydroxide meets
                // the anode's acid and gives the water back, so the
                // only new thing leaving the beaker is the gas.
                let hydrogen = Moles(run.hydrogen_moles);
                let cathode_co_evolves = hydrogen.0 > crate::OBSERVABLE_MOLES;
                if run.moles > crate::OBSERVABLE_MOLES {
                    let (species, moles) = (run.species.clone(), Moles(run.moles));
                    let taken = (run.ion.clone(), Moles(run.moles * run.ion_per_metal));
                    let v = self.vessel_mut(*vessel)?;
                    v.deposit(species.clone(), moles, Phase::Solid);
                    v.withdraw_phase(&taken.0, taken.1, Phase::Aqueous);
                    // Oxygen evolution supplies one proton per
                    // electron, but cathodic hydrogen cancels its
                    // share. Only the metal's electron share remains
                    // acidic. Book it as matter before speciation;
                    // a pH charge-balance adjustment cannot restore
                    // missing hydrogen atoms or formal charge.
                    v.deposit(
                        SpeciesId::new("H+"),
                        Moles(run.electrons_to_metal),
                        Phase::Aqueous,
                    );
                    events.push(Event::Electrolysed {
                        vessel: *vessel,
                        species: species.clone(),
                        amps: *amps,
                        seconds: *seconds,
                        coulombs: run.coulombs,
                        electrons: Moles(run.electrons),
                        moles,
                        grams: run.grams,
                        per_ion: run.per_ion,
                        anode_species: anode_evolves.then(|| SpeciesId::new("O2")),
                        anode_moles: anode_evolves.then_some(oxygen),
                        cathode_species: Some(species),
                        cathode_moles: Some(moles),
                        current_efficiency: run.current_efficiency,
                    });
                    // This route uses an inert anode: water supplies
                    // oxygen and the net acid booked above. A copper
                    // anode replacing the plated ions is a different
                    // electrorefining model and is not inferred here.
                    if anode_evolves {
                        let v = self.vessel_mut(*vessel)?;
                        v.withdraw_phase(
                            &SpeciesId::new("water"),
                            Moles(oxygen.0 * 2.0),
                            Phase::Liquid,
                        );
                        let oxygen_id = SpeciesId::new("O2");
                        if v.retain_gas(oxygen_id.clone(), oxygen) {
                            events.push(Event::GasContained {
                                vessel: *vessel,
                                species: oxygen_id,
                                moles: oxygen,
                            });
                        } else {
                            events.push(Event::GasEvolved {
                                vessel: *vessel,
                                species: oxygen_id,
                                moles: oxygen,
                            });
                        }
                    }
                }
                // The charge asked for more than the beaker had.
                //
                // This used to be a refusal: the bench said the
                // rest of the charge "went nowhere". Nowhere is not
                // a place a coulomb can go. The supply of ion is
                // not what limits a galvanostat — the current is
                // held, so once the copper is gone the cathode
                // reduces the only other thing in reach, which is
                // water. Booking it is what closes the electron
                // ledger the anode above already opened at the full
                // current, and it is why the mass on the electrode
                // stops rising while the cell keeps running.
                if cathode_co_evolves {
                    let v = self.vessel_mut(*vessel)?;
                    let hydrogen_id = SpeciesId::new("H2");
                    if v.retain_gas(hydrogen_id.clone(), hydrogen) {
                        events.push(Event::GasContained {
                            vessel: *vessel,
                            species: hydrogen_id,
                            moles: hydrogen,
                        });
                    } else {
                        events.push(Event::GasEvolved {
                            vessel: *vessel,
                            species: hydrogen_id,
                            moles: hydrogen,
                        });
                    }
                }
            }
            // No metal half-cell is not the same as nothing to
            // electrolyse. Brine needs no metal at all — carbon
            // rods, hydrogen at one and chlorine at the other — and
            // the refusal below was accurate about the model and
            // wrong about the chemistry.
            None => match crate::displacement::electrolyse_solvent(
                self.vessel(*vessel)?,
                *amps,
                *seconds,
            ) {
                Some(run) => {
                    require_electrolysis_water(self.vessel(*vessel)?, run.water_spent)?;
                    let v = self.vessel_mut(*vessel)?;
                    if run.water_spent > crate::OBSERVABLE_MOLES {
                        v.withdraw_phase(
                            &SpeciesId::new("water"),
                            Moles(run.water_spent),
                            Phase::Liquid,
                        );
                    }
                    // Cathode.
                    if run.cathode_moles > crate::OBSERVABLE_MOLES {
                        if run.cathode_plates {
                            v.deposit(run.cathode.clone(), Moles(run.cathode_moles), Phase::Solid);
                            if let Some((ion, taken)) = &run.cathode_ion {
                                v.withdraw_phase(ion, Moles(*taken), Phase::Aqueous);
                            }
                            events.push(electrolysed_run(*vessel, *amps, *seconds, &run));
                            // The plating ion ran out part-way and
                            // the current did not. Same half-reaction
                            // the no-metal branch below uses, and
                            // booking it here is what makes the
                            // cathode's electrons add up to the
                            // anode's.
                            let co = Moles(run.cathode_hydrogen_moles);
                            if co.0 > crate::OBSERVABLE_MOLES {
                                let h2 = SpeciesId::new("H2");
                                if v.retain_gas(h2.clone(), co) {
                                    events.push(Event::GasContained {
                                        vessel: *vessel,
                                        species: h2,
                                        moles: co,
                                    });
                                } else {
                                    events.push(Event::GasEvolved {
                                        vessel: *vessel,
                                        species: h2,
                                        moles: co,
                                    });
                                }
                            }
                        } else {
                            let m = Moles(run.cathode_moles);
                            // The cell that splits water reported
                            // nothing at all before this: the two
                            // gases left as `gas_evolved` and the
                            // run that made them — the charge, the
                            // electrons, Faraday's chain — was
                            // never spoken. The lesson this bench
                            // ships for it is called "two gases, in
                            // a two-to-one ratio", and the ratio
                            // was the one thing not on the wire.
                            events.push(electrolysed_run(*vessel, *amps, *seconds, &run));
                            if v.retain_gas(run.cathode.clone(), m) {
                                events.push(Event::GasContained {
                                    vessel: *vessel,
                                    species: run.cathode.clone(),
                                    moles: m,
                                });
                            } else {
                                events.push(Event::GasEvolved {
                                    vessel: *vessel,
                                    species: run.cathode.clone(),
                                    moles: m,
                                });
                            }
                        }
                    }
                    // The caustic soda the chloralkali cell is FOR.
                    if run.hydroxide_made > crate::OBSERVABLE_MOLES {
                        v.deposit(
                            SpeciesId::new("OH-"),
                            Moles(run.hydroxide_made),
                            Phase::Aqueous,
                        );
                    }
                    if run.protons_made > crate::OBSERVABLE_MOLES {
                        v.deposit(
                            SpeciesId::new("H+"),
                            Moles(run.protons_made),
                            Phase::Aqueous,
                        );
                    }
                    // Anode: the halide it oxidised, if any.
                    if let Some((ion, spent)) = &run.anion_spent {
                        if *spent > crate::OBSERVABLE_MOLES {
                            v.withdraw_phase(ion, Moles(*spent), Phase::Aqueous);
                        }
                    }
                    // Iodine and bromine stay in the solution they
                    // colour (D2, 2026-12-01 sweep); the Electrolysed
                    // event above already names them and their moles.
                    if run.anode_moles > crate::OBSERVABLE_MOLES && run.anode_phase != Phase::Gas {
                        v.deposit(run.anode.clone(), Moles(run.anode_moles), run.anode_phase);
                    } else if run.anode_moles > crate::OBSERVABLE_MOLES {
                        let m = Moles(run.anode_moles);
                        if v.retain_gas(run.anode.clone(), m) {
                            events.push(Event::GasContained {
                                vessel: *vessel,
                                species: run.anode.clone(),
                                moles: m,
                            });
                        } else {
                            events.push(Event::GasEvolved {
                                vessel: *vessel,
                                species: run.anode.clone(),
                                moles: m,
                            });
                        }
                    }
                }
                None => {
                    let v = self.vessel(*vessel)?;
                    let has_water = v.contents.iter().any(|p| {
                        p.species.0 == "water"
                            && p.phase == Phase::Liquid
                            && p.moles.0 > crate::OBSERVABLE_MOLES
                    });
                    // One half of this is a sentence this file
                    // writes, so it is keyed by its place. The
                    // other is built elsewhere and arrives as
                    // data, so it is a term looked up by value —
                    // which at least lets a catalogue reach it.
                    let why = if has_water {
                        Slot::phrase(Phrase::bare(
                            "not-modeled.electrolysis-needs-an-electrolyte",
                            "the solvent-electrolysis model requires a dissolved supporting electrolyte; pure water has finite but very low conductivity, and the voltage, electrode spacing and overpotentials needed to sustain the requested current are not modelled",
                        ))
                    } else {
                        Slot::term("electrolysis-gap", crate::displacement::why_no_electrode(v))
                    };
                    events.push(Event::not_modeled(
                        *vessel,
                        if has_water {
                            crate::ops::NotModelledCause::ModelBoundary
                        } else {
                            crate::ops::NotModelledCause::NothingToActOn
                        },
                        Phrase::new(
                            "not-modeled.nothing-to-electrolyse",
                            "nothing here can be electrolysed: {why}",
                            vec![("why".to_string(), why)],
                        ),
                    ));
                }
            },
        }
        Ok(events)
    }
}
