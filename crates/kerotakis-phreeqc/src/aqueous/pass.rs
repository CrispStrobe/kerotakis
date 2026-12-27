use super::*;

impl PhreeqcEquilibrator {
    /// One pass at the vessel's current temperature. Returns the reaction
    /// heat rather than applying it, so the caller can iterate temperature
    /// and composition to a common answer instead of reporting one solved
    /// before the other.
    pub(super) fn solve_once(
        &mut self,
        vessel: &mut Vessel,
        prior_physical_events: &[Event],
        owner: ComponentCertificate,
        hint: FirstPoseHint,
        auxiliary_policy: AuxiliaryPolicy,
    ) -> Result<AqueousPass, SolveError> {
        self.last_heat_unpriced = None;
        self.last_heat_paid_elsewhere = false;
        if hint.primary_route.is_some() {
            // A provisional answer on another database must not reuse an
            // electron-search guess from the abandoned model.
            self.warm_pe = None;
        }
        let Some(SolveSetup {
            problem,
            db_tag,
            routing,
            freed_phases,
            input,
            key,
        }) = self.setup_problem(vessel, hint.primary_route)?
        else {
            return Ok(AqueousPass {
                events: Vec::new(),
                heat_quote_j: 0.0,
                heat_mode: HeatMode::Inactive,
                component_certificate: ComponentCertificate::Uncertified,
                db_tag: "",
                reservoirs: Vec::new(),
                clock_co2_applied_mol: 0.0,
                h2s_parcel_applied_mol: 0.0,
                nh3_parcel_applied_mol: 0.0,
                secondary_disposition: SecondaryDisposition::Declined(
                    SecondaryDecline::Unsupported,
                ),
                pending_secondary: None,
            });
        };
        // Only the ordinary native owner may opt this reviewed open-reservoir
        // subset into canonical closure. MIX cannot inherit that authority.
        let reservoir_requested = reservoir_opaque_component_owner(vessel, &problem, owner);

        // The state this step starts from.
        //
        // Preferring the bench's `step_start` over this call's own opening
        // state is what makes the balance a property of the STEP rather
        // than of one solver. Solvers above the tail change what the vessel
        // holds: the curated `NaHCO3 + CH3COOH` row consumes the
        // bicarbonate and gives off the carbon dioxide itself, so a balance
        // beginning at the tail's call-start would price a step in which
        // the bicarbonate had never been there and the carbon simply
        // stopped existing.
        //
        // The fallback is the call-start, unchanged, for hosts that never
        // set the snapshot — the wasm bench and the cache-only path.
        let heat_kept = vessel.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
        let before_bound = match &vessel.step_start {
            Some(start) => start.bound_heat_j,
            None => vessel.bound_heat_j,
        };
        let (before_contents, before_oh, mut gas_out) = match &vessel.step_start {
            Some(start) => (
                start.contents.clone(),
                start.free_hydroxide,
                start
                    .gas_out
                    .iter()
                    .map(|(species, moles)| (species.0.clone(), moles.0))
                    .collect::<Vec<_>>(),
            ),
            None => (vessel.contents.clone(), vessel.free_hydroxide, Vec::new()),
        };

        let (cached, coupling_failed) =
            self.dispatch_solve(vessel, &problem, db_tag, &input, key)?;

        let value = |column: &str| -> Option<f64> {
            let idx = cached.rows.first()?.iter().position(|h| h == column)?;
            cached.rows.last()?.get(idx)?.parse().ok()
        };

        let (
            solvent_kgw_out,
            mut new_surfaces,
            new_exchanges,
            new_solid_solutions,
            mut new_ions,
            unnameable,
            protonation,
        ) = self.readback_raw_values(&problem, db_tag, &cached.rows, &value)?;

        if unnameable.iter().any(|(_, amount)| *amount > 1e-10) {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::ReadbackUnrepresented.phrase())),
                solver: "phreeqc-inventory".into(),
                detail: format!("cannot commit unrepresented elemental states: {unnameable:?}"),
            });
        }

        let (new_phases, new_gases, ph, mu, gas_components_certified) =
            Self::apply_balance_corrections(
                vessel,
                &problem,
                &cached.rows,
                &mut new_ions,
                &mut new_surfaces,
                &new_exchanges,
                &new_solid_solutions,
                &value,
                owner,
                reservoir_requested,
            )?;

        if gas_components_certified {
            certify_projected_protonation(&new_ions, &protonation)?;
        } else if problem.clock_co2_applied_mol != 0.0
            || problem.h2s_parcel_applied_mol != 0.0
            || problem.nh3_parcel_applied_mol != 0.0
        {
            return Err(canonical_closure_error(
                AqueousReason::ClockProjectionMissing,
                "clock CO2 parcel lacks a certified native component projection",
            ));
        }

        let (mut events, contents) = Self::rebuild_contents_and_events(
            vessel,
            &problem,
            &freed_phases,
            solvent_kgw_out,
            &new_ions,
            &new_phases,
            &new_gases,
            &new_solid_solutions,
            &protonation,
        );

        // Neutralisation: the heat of the reaction the engine cannot see.
        //
        // PHREEQC is handed element totals, so it cannot tell an acid just
        // added from one that was always there — and `H⁺ + OH⁻ → H₂O` never
        // appears as a reaction it reports. Its heat was simply missing:
        // 0.1 mol of hydrochloric acid neutralised by caustic soda left the
        // beaker 13.7 K below where a real one lands, silently, in the most
        // common thermochemistry experiment in school.
        //
        // The extent is recoverable from the solutes' net charge. A beaker
        // holding chloride and nothing else is holding exactly that much
        // free acid; one holding sodium is holding that much free base.
        // What cancels when the opposite arrives is the overlap of the two,
        // which is `(|A_before| + |ΔA| − |A_after|) / 2` — a quantity that
        // is zero for adding more of what is already there, and correct
        // when the sign flips straight past neutral (0.1 mol of acid met by
        // 0.2 mol of base still neutralises 0.1).
        let a_before = vessel.solute_charge;
        let a_after: f64 = contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && !species::is_acid_base_basis(&p.species.0))
            .filter_map(|p| {
                let d = species::lookup(&p.species)?;
                let f = kerotakis_core::stoich::parse_formula(d.formula).ok()?;
                Some(f.charge * p.moles.0)
            })
            .sum();
        let mut neutralised =
            0.5 * (a_before.abs() + (a_after - a_before).abs() - a_after.abs()).max(0.0);
        vessel.solute_charge = a_after;

        // But charge cancelling is not the same event as water forming, and
        // the enthalpy above belongs to the second one.
        //
        // A carbonate takes a proton too: `HCO₃⁻ + H⁺ → H₂O + CO₂↑`. The
        // charge arithmetic cannot tell that from `H⁺ + OH⁻ → H₂O`, because
        // in both a negative solute and an acid disappear together — so the
        // strong-acid-strong-base enthalpy was being claimed for it, at the
        // wrong magnitude and, once the gas leaving is counted, the wrong
        // SIGN. Vinegar poured onto dissolved baking soda came out WARMER,
        // and vinegar and baking soda is one of the few reactions a child
        // can put a hand on the beaker and feel: it gets cold.
        //
        // Every mole of CO₂ that left in this same step is a mole of acid
        // that went to a carbonate rather than to hydroxide. Discount it.
        // What remains is water-forming neutralisation and is charged at
        // the neutralisation enthalpy. What was discounted has an enthalpy
        // this lab does not hold, and goes uncharged rather than borrowing
        // the nearest number that happens to be in the file.
        //
        // Nothing is announced here, deliberately. The first version raised
        // a `NotYetModeled` naming the missing heat, and it fired on four
        // corpus rows that have no acid in them at all — opening a
        // carbonated bottle, sweeping CO₂ out of water. Carbonic acid
        // leaving as gas cancels charge exactly as a carbonate taking a
        // proton does, so this discount cannot tell a reaction from a
        // degassing, and a note that says "acid was taken by a carbonate"
        // would have been false on every one of them. Declining to charge
        // heat we do not have is right in both cases; describing why is
        // only right in one, and this site cannot tell which it is in.
        let carbonate_route: f64 = events
            .iter()
            .filter_map(|e| match e {
                Event::GasEvolved { species, moles, .. }
                | Event::GasContained { species, moles, .. }
                    if species.0 == "CO2" =>
                {
                    Some(moles.0)
                }
                _ => None,
            })
            .sum();
        let to_carbonate = neutralised.min(carbonate_route);
        neutralised -= to_carbonate;
        // A change in weak-acid speciation can cancel analytical charge
        // without consuming free hydroxide. In particular, a preceding
        // saponification has already spent its base. Bound the narration by
        // the hydroxide still measured here plus that supplied by actual
        // undissolved hydroxide reagents, not analytical H/O coordinates.
        let supplied_base: f64 = vessel
            .contents
            .iter()
            .map(|p| {
                enthalpy::DISSOCIATION
                    .iter()
                    .find(|(key, _)| *key == p.species.0)
                    .map(|(_, products)| {
                        products
                            .iter()
                            .filter(|(key, _)| *key == "OH-")
                            .map(|(_, coefficient)| coefficient * p.moles.0)
                            .sum::<f64>()
                    })
                    .unwrap_or(0.0)
            })
            .sum();
        let remaining_base = value("m_OH-")
            .map(|m| m * solvent_kgw_out)
            .unwrap_or_else(|| free_hydroxide_moles(Some(&cached.speciation), solvent_kgw_out));
        neutralised = neutralised
            .min((vessel.free_hydroxide.max(0.0) + supplied_base - remaining_base).max(0.0));
        // The extent has been computed here for a while to get the heat
        // right, and then discarded. It is a reaction that happened, so it
        // belongs in the ledger — and it is what the net ionic equation
        // `H⁺ + OH⁻ → H₂O` is derived from (GUI-092). The observability
        // floor is applied at the moment of telling, as everywhere else.
        if neutralised > 0.0 {
            events.push(Event::Neutralised {
                vessel: vessel.id,
                moles: Moles(neutralised),
            });
        }
        let before_inventory = vessel.clone();
        vessel.contents = contents;
        vessel.surfaces = new_surfaces;
        vessel.exchanges = new_exchanges;
        vessel.solid_solutions = new_solid_solutions;
        let reservoirs: Vec<&str> = problem
            .external_gases
            .iter()
            .filter(|g| matches!(g.kind, ExternalGasKind::Reservoir))
            .map(|g| g.species.as_str())
            .collect();
        let clock = crate::inventory::ClockCo2Boundary {
            vessel: vessel.id,
            applied_mol: problem.clock_co2_applied_mol,
            h2s_applied_mol: problem.h2s_parcel_applied_mol,
            nh3_applied_mol: problem.nh3_parcel_applied_mol,
        };
        crate::inventory::complete_basis(&before_inventory, vessel, &events, &reservoirs, clock)?;
        let mut certified_finite_uptake = None;
        if gas_components_certified {
            if reservoir_requested {
                crate::inventory::certify_reservoir_opaque_inventory(
                    &before_inventory,
                    vessel,
                    &events,
                    &reservoirs,
                )?;
            } else if finite_clock_co2_dose(&before_inventory, &problem, owner) {
                crate::inventory::certify_finite_clock_co2_inventory(
                    &before_inventory,
                    vessel,
                    &events,
                    &reservoirs,
                    clock,
                )?;
                // Both component projection and full physical/immutable-stock
                // certification succeeded. Only now may the solvent query use
                // this dose's actual post-uptake dissolved readback.
                let initial: f64 = before_inventory
                    .contents
                    .iter()
                    .filter(|p| p.phase == Phase::Gas && p.species.0 == "CO2")
                    .map(|p| p.moles.0)
                    .sum();
                certified_finite_uptake = Some(CertifiedFiniteCo2Uptake {
                    vessel: vessel.id,
                    initial_moles_bits: initial.to_bits(),
                    clock_applied_bits: problem.clock_co2_applied_mol.to_bits(),
                });
            } else {
                crate::inventory::certify_gas_aware_inventory(
                    &before_inventory,
                    vessel,
                    &events,
                    &reservoirs,
                    clock,
                )?;
            }
        }
        vessel.refresh_pressure();
        if vessel.owns_headspace_gas() && !problem.gases.is_empty() {
            events.push(Event::HeadspaceEquilibrated {
                vessel: vessel.id,
                pressure: vessel.pressure,
                total_moles: vessel.gas_moles(),
            });
        }

        // Reaction heat: curated dissolution enthalpies feed the energy
        // balance (PLAN.md). Dissolution of an endothermic salt cools the
        // vessel; precipitation releases the corresponding heat. v1 applies
        // the temperature change once rather than iterating solver ↔ T; the
        // shifts at teaching concentrations are small against the ~25–100 °C
        // range of the database.
        // Reaction heat is one state-function balance over everything that
        // moved — see `enthalpy`. It is computed at the BOTTOM of this
        // function, where the full event list exists: gas that has left the
        // liquid is priced as gas, and the gas events are not assembled
        // until the readback further down.
        //
        // Two separate charges used to live right here: the neutralisation
        // enthalpy, against an extent derived from how much the solutes'
        // net charge cancelled, and a dissolution enthalpy per `Dissolved`
        // and `Precipitated` event. They are now terms of one sum rather
        // than paths beside it, which is what stops them disagreeing —
        // `H+ + OH- -> H2O` is a hydroxide going to water in the inventory
        // and returns the same kJ/mol the engine used to be asked for.
        //
        // The charge-cancellation extent is still computed above, because
        // `Event::Neutralised` is the net ionic equation GUI-092 renders.
        // It no longer carries any heat.
        let mut q_joules = 0.0; // heat released into the vessel
        let mut heat_mode = HeatMode::Inactive;

        let idx = derived::index_for(db_tag);
        // pe is reported only when the beaker contains a redox couple the
        // user actually put there. Left to itself PHREEQC reports the value
        // it was handed — 4.0 by default — and printing that beside a
        // computed pH would dress an assumption as a measurement.
        //
        // Hydrogen and oxygen are excluded even though the database gives
        // them oxidation states, because they are in every aqueous solution
        // and their presence says nothing about whether anything is being
        // oxidised.
        //
        // KNOWN LIMITATION, stated rather than hidden: this is necessary
        // but not sufficient. A beaker of permanganate with nothing to
        // reduce it contains a redox-active element and still does not
        // *determine* an electron activity — PHREEQC will report its
        // default and we will show it. The engine annotates its report with
        // "Adjusted to redox equilibrium", which looked like the right
        // signal until it turned out to fire on the water couple in plain
        // brine as well. Until that is understood, a test that can be
        // explained is better than one that cannot: `redox_adjusted` is
        // parsed and cached, and is where the eventual fix will hook.
        let redox_constrained = problem.elements.iter().any(|el| {
            // Element totals are keyed by valence where one is known —
            // "Mn(7)" rather than "Mn" — while the redox set is canonical.
            let canonical = el.split('(').next().unwrap_or(el);
            canonical != "H" && canonical != "O" && idx.redox_elements.contains(canonical)
        });
        let _ = cached.redox_adjusted;

        // One number the dataset that answered the chemistry could not
        // supply. See `solvent_activity_second_opinion` for the band it is
        // asked in and what it costs.
        let (secondary, pending_secondary) = if auxiliary_policy == AuxiliaryPolicy::DeferReservoir
            && reservoir_requested
            && hint == FirstPoseHint::default()
        {
            match Self::prepare_secondary(
                vessel,
                &problem,
                db_tag,
                &value,
                hint.secondary,
                certified_finite_uptake,
            ) {
                PreparedSecondary::Resolved(result) => (*result, None),
                PreparedSecondary::Question(question) => (
                    SecondaryResult {
                        provenance: None,
                        disposition: SecondaryDisposition::Pending,
                    },
                    Some(question),
                ),
            }
        } else {
            (
                self.solvent_activity_second_opinion(
                    vessel,
                    &problem,
                    db_tag,
                    &value,
                    hint.secondary,
                    certified_finite_uptake,
                ),
                None,
            )
        };
        let solvent_activity = secondary.provenance;

        // An imported legacy raw answer can be reused for chemistry, but
        // its default `pe_undetermined=false` is not an electron witness.
        // The exact current input can still prove an open oxygen poise.
        // Coupled imports were recomputed by dispatch_solve above.
        let pe_authority = current_pe_authority(
            cached.pe_authority,
            redox_coupling(&problem, db_tag).is_some(),
            coupling_failed.is_some(),
            vessel,
            db_tag,
            &input,
        );

        Self::finalize_solution_info(
            vessel,
            &problem,
            db_tag,
            routing,
            solvent_activity,
            cached.speciation.clone(),
            &cached.saturation,
            coupling_failed,
            cached.pe_determined,
            pe_authority,
            redox_constrained,
            &value,
            &unnameable,
            ph,
            mu,
            &mut events,
        );

        // Gas that LEFT the liquid is no longer in `contents` and is
        // priced as gas on the after side. Gas still held in a headspace is
        // already a `Phase::Gas` portion, so only outward transfers are
        // collected here or it would be counted twice.
        // What the engine actually measured, carried forward for the next
        // step's balance. `solution` is wiped at the top of every step, so
        // without this the previous state's hydroxide is unrecoverable and
        // the only persistent record would be the solutes' net charge —
        // which is free base ONLY in a vessel of strong electrolytes. A
        // bicarbonate carries its charge excess as carbonate alkalinity and
        // a beaker handed a bare cation carries it as nothing; both read as
        // hydroxide, and both then invent a neutralisation at 55.81 kJ a
        // mole. One of them reached MINUS 27 K.
        refresh_measured_coordinates(vessel, &cached.rows, &cached.speciation, solvent_kgw_out)?;
        let measured_oh = vessel.free_hydroxide;
        let bound_after = enthalpy::bound_heat_j(&cached.speciation, solvent_kgw_out, db_tag);
        vessel.bound_heat_j = Some(bound_after);
        let bound_released = before_bound.map_or(0.0, |before| before - bound_after);
        // Written beside it and unused by this balance — H+ is a master
        // species and carries no enthalpy — but a gate above the tail has
        // no other way to read it once `solution` has been cleared. See
        // the field docs for why it is not `unspent_acidity`.
        // The final selected row also persists H+, OH- and the tiny CO2
        // molality that the rounded species report may not display. These
        // coordinates belong to the current native answer, including hits
        // in the content-addressed cache.
        if matches!(vessel.thermal_mode, ThermalMode::Adiabatic)
            && kerotakis_core::aqueous_continuation::whole_step_heat_available(vessel)
        {
            // Gas this solver gave off, added to whatever the solvers
            // above it already booked into the snapshot.
            for e in &events {
                if finite_clock_co2_dose(&before_inventory, &problem, owner)
                    && matches!(e, Event::GasAbsorbed { species, .. } if species.0 == "CO2")
                {
                    continue; // Internal uptake is already in the source enthalpy.
                }
                let (species, signed) = match e {
                    Event::GasEvolved { species, moles, .. } => (species, moles.0),
                    Event::GasAbsorbed { species, moles, .. } => (species, -moles.0),
                    _ => continue,
                };
                match gas_out.iter_mut().find(|(k, _)| *k == species.0) {
                    Some((_, n)) => *n += signed,
                    None => gas_out.push((species.0.clone(), signed)),
                }
            }
            // The clock parcel was already posed in SOLUTION totals, so it
            // is not among native gas events. The whole-step heat boundary
            // nevertheless owes this inlet/outlet exactly once.
            if problem.clock_co2_applied_mol != 0.0 {
                match gas_out.iter_mut().find(|(key, _)| key == "CO2") {
                    Some((_, amount)) => *amount -= problem.clock_co2_applied_mol,
                    None => gas_out.push(("CO2".into(), -problem.clock_co2_applied_mol)),
                }
            }
            if problem.h2s_parcel_applied_mol != 0.0 {
                match gas_out
                    .iter_mut()
                    .find(|(key, _)| key == "hydrogen_sulfide")
                {
                    Some((_, amount)) => *amount -= problem.h2s_parcel_applied_mol,
                    None => {
                        gas_out.push(("hydrogen_sulfide".into(), -problem.h2s_parcel_applied_mol))
                    }
                }
            }
            if problem.nh3_parcel_applied_mol != 0.0 {
                match gas_out.iter_mut().find(|(key, _)| key == "NH3") {
                    Some((_, amount)) => *amount -= problem.nh3_parcel_applied_mol,
                    None => gas_out.push(("NH3".into(), -problem.nh3_parcel_applied_mol)),
                }
            }
            // An unpriced mover whose worst-case heat would move this
            // vessel by less than the bench thermometer can resolve cannot
            // change any reading; a larger one refuses the step's heat.
            let tolerance_j =
                vessel.heat_capacity() * kerotakis_core::instrument::THERMOMETER_PRECISION_K;
            // Once another owner has charged heat in this step, a metal stays
            // unpriced here: pricing it would charge the same change again.
            let quote_heat = if vessel
                .step_start
                .as_ref()
                .is_none_or(|start| start.heat_paid.is_empty())
            {
                enthalpy::heat_quote_with_metals
            } else {
                enthalpy::heat_quote
            };
            let quoted = quote_heat(
                &before_contents,
                before_oh,
                &vessel.contents,
                measured_oh,
                &gas_out,
                db_tag,
            )
            .and_then(|quote| {
                if quote.unpriced_bound_j > tolerance_j {
                    if let Some(declined) = quote.unpriced {
                        self.unpriced_bound_refused = Some(declined);
                    }
                }
                match &self.unpriced_bound_refused {
                    Some(declined) => Err(declined.clone()),
                    None => Ok(quote.released_j),
                }
            });
            match quoted {
                Ok(j) => {
                    q_joules = (j + bound_released) * heat_kept;
                    heat_mode = HeatMode::Priced;
                }
                Err(unpriced) => {
                    // The balance could not price something that MOVED.
                    //
                    // This used to fall back to charging the registry's
                    // dissolution enthalpy per observed `Dissolved` /
                    // `Precipitated` event. That ledger is partial by
                    // construction — it exists only for steps the
                    // state-function balance could not close — and a
                    // partial ledger is not a smaller error, it can be the
                    // wrong SIGN: slaking quicklime on wateq4f charged the
                    // portlandite precipitation and not the lime it came
                    // from, and the beaker cooled for one of the most
                    // exothermic reactions on the bench.
                    //
                    // So the heat is refused for the whole step, and the
                    // thermal fixed point keeps the supplied temperature
                    // (`aqueous_temperature_target`) rather than letting a
                    // heat-capacity relabelling reconstruct a heat no one
                    // owns. The refusal is named once, after settling.
                    heat_mode = HeatMode::Unpriced;
                    q_joules = 0.0;
                    let _ = prior_physical_events;
                    // Was the decline only about a change an earlier owner
                    // in this step already priced (the displacement
                    // solver's metal + acid swap)? Re-quote the remainder:
                    // from the snapshot with those paid changes applied.
                    // Only a fully priced remainder clears the refusal; the
                    // heat mode — and so the temperature — is untouched.
                    //
                    // When the remainder still declines, the refusal names
                    // the remainder's own unpriced mover (G-D3): naming a
                    // mover the earlier owner already priced — copper
                    // plated by the displacement solver's Hess sum — told
                    // the reader the wrong species was missing.
                    let remainder = vessel.step_start.as_ref().and_then(|start| {
                        (!start.heat_paid.is_empty()).then(|| {
                            enthalpy::heat_quote_with_metals(
                                &start.contents_after_paid(),
                                before_oh,
                                &vessel.contents,
                                measured_oh,
                                &gas_out,
                                db_tag,
                            )
                        })
                    });
                    let (paid_elsewhere, reported) = match remainder {
                        Some(Ok(rest)) => match rest.unpriced {
                            None => (true, unpriced),
                            // What is left is too little for a thermometer.
                            _ if rest.unpriced_bound_j <= tolerance_j => (true, unpriced),
                            Some(rest_unpriced) => (false, rest_unpriced),
                        },
                        Some(Err(rest_unpriced)) => (false, rest_unpriced),
                        None => (false, unpriced),
                    };
                    self.last_heat_paid_elsewhere = paid_elsewhere;
                    self.last_heat_unpriced = Some(reported);
                }
            }
        }

        let component_certificate = if !gas_components_certified {
            ComponentCertificate::Uncertified
        } else if reservoir_requested {
            if !reservoir_opaque_component_owner(vessel, &problem, owner) {
                return Err(canonical_closure_error(
                    AqueousReason::ReservoirOwnerChanged,
                    "reservoir opaque aqueous owner changed after native readback",
                ));
            }
            if heat_mode == HeatMode::Priced && complete_reservoir_diagnostics(vessel) {
                ComponentCertificate::ReservoirWithOpaque
            } else {
                ComponentCertificate::Uncertified
            }
        } else if vessel.unresolved_materials.is_empty() {
            ComponentCertificate::Represented
        } else {
            ComponentCertificate::ClockWithOpaque
        };
        let mut pass = AqueousPass {
            events,
            heat_quote_j: q_joules,
            heat_mode,
            component_certificate,
            db_tag,
            reservoirs: reservoirs.into_iter().map(str::to_string).collect(),
            clock_co2_applied_mol: problem.clock_co2_applied_mol,
            h2s_parcel_applied_mol: problem.h2s_parcel_applied_mol,
            nh3_parcel_applied_mol: problem.nh3_parcel_applied_mol,
            secondary_disposition: secondary.disposition,
            pending_secondary,
        };
        if pass.pending_secondary.is_some() {
            let witness = AuxiliaryPoseWitness::capture(vessel, &pass);
            pass.pending_secondary
                .as_mut()
                .expect("present question")
                .witness = Some(witness);
            if component_certificate != ComponentCertificate::ReservoirWithOpaque {
                // An unpriced/incomplete first answer cannot retain private
                // deferred authority; preserve the ordinary eager schedule.
                pass = self.fulfil_aqueous_pass(vessel, pass)?;
            }
        }
        Ok(pass)
    }
}
