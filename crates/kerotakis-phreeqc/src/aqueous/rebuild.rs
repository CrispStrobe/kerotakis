use super::*;

impl PhreeqcEquilibrator {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rebuild_contents_and_events(
        vessel: &Vessel,
        problem: &Problem,
        freed_phases: &[(String, f64)],
        solvent_kgw_out: f64,
        new_ions: &[(String, f64)],
        new_phases: &[(String, f64)],
        new_gases: &[(String, String, f64)],
        new_solid_solutions: &[SolidSolution],
        protonation: &BTreeMap<String, Vec<(&'static str, f64)>>,
    ) -> (Vec<Event>, Vec<Portion>) {
        // Rebuild the vessel inventory: water stays; solutes are replaced by
        // the computed state.

        let mut events = Vec::new();
        let mut contents = Vec::new();
        for p in &vessel.contents {
            if p.phase == Phase::Gas
                && problem
                    .external_gases
                    .iter()
                    .any(|exchange| exchange.species == p.species.0)
            {
                // This portion was a finite dose through an external
                // boundary. The equilibrium delta below decides how much
                // entered the condensed inventory and how much vented.
                continue;
            }
            // Held crystals of a curve salt were never handed to the
            // solver (`partition`), so they pass through unchanged.
            let held = held_moles(vessel, p);
            if held >= p.moles.0 {
                contents.push(p.clone());
                continue;
            }
            if p.phase == Phase::Solid
                && p.species.0 == "Prussian_blue"
                && !vessel_has_carbonate(vessel)
            {
                contents.push(p.clone());
                continue;
            }
            if p.phase == Phase::Solid && spectator_redox_solid(vessel, &p.species.0) {
                contents.push(p.clone());
                continue;
            }
            if held > 0.0 {
                contents.push(Portion {
                    species: p.species.clone(),
                    moles: Moles(held),
                    phase: Phase::Solid,
                });
            }
            match derived::role(&p.species.0) {
                // The solvent is rebuilt on the *equilibrated* water mass,
                // not left at what went in. Speciation consumes and
                // releases water — hydration, hydrolysis — so `mass_H2O`
                // differs from the water poured in, and every dissolved
                // amount below is `molality × mass_H2O`. Keeping the old
                // water beside the new ions made the vessel inconsistent
                // with itself, and the error *compounded*: nitrogen grew
                // 0.25% per step, 0.010000 → 0.010025 → 0.010072, for as
                // long as the beaker was touched.
                Some(DerivedRole::Solvent) if p.phase == Phase::Liquid => contents.push(Portion {
                    species: p.species.clone(),
                    moles: Moles(solvent_kgw_out * 1000.0 / WATER_MOLAR_MASS),
                    phase: Phase::Liquid,
                }),
                // Solid water is pure ice owned by the phase ledger, not
                // PHREEQC's solution solvent. Preserve it byte-for-byte.
                Some(DerivedRole::Solvent) => contents.push(p.clone()),
                // Matter this engine does not model passes through
                // untouched. The rebuild replaces the vessel's contents
                // with the computed state, so anything without a role used
                // to be *destroyed* here — not ignored, deleted. It was
                // invisible only because an unmodelled species also made
                // `partition` decline, so the solver never ran at all.
                None => {
                    if p.phase == Phase::Gas
                        && problem
                            .gases
                            .iter()
                            .any(|(_, species, _)| species == &p.species.0)
                    {
                        continue;
                    }
                    // Freely soluble but unspeciated: it goes into
                    // solution, and that is the whole claim.
                    let dissolves = species::lookup(&p.species).is_some_and(|d| {
                        d.dissolves_without_speciation
                            && d.aqueous_solubility_g_per_100_ml.is_none()
                    });
                    if dissolves && p.phase == Phase::Solid {
                        contents.push(Portion {
                            species: p.species.clone(),
                            moles: p.moles,
                            phase: Phase::Aqueous,
                        });
                    } else {
                        contents.push(p.clone());
                    }
                }
                // A headspace share of a solute this problem never took —
                // the partition step skips gas portions outside its own
                // gas list, so their moles are in neither the totals nor
                // `new_gases`. Ammonia that Henry's law moved into the
                // headspace (`kerotakis_core::volatility`) is the live
                // case; dropping it here destroyed nitrogen.
                Some(_)
                    if p.phase == Phase::Gas
                        && !problem
                            .gases
                            .iter()
                            .any(|(_, species, _)| species == &p.species.0) =>
                {
                    contents.push(p.clone())
                }
                Some(_) => {}
            }
        }
        // Moles of an *element* are not moles of the ion that carries it
        // unless the ion holds exactly one atom of it. Nitrogen booked as
        // N2 counted twice, so a beaker of silver nitrate gained a quarter
        // of a percent of nitrogen every time it was touched — the element
        // total went in as a molecule count and came back out as an atom
        // count.
        let atoms_per_ion = |ion: &str, base: &str| -> f64 {
            species::lookup_key(ion)
                .and_then(|d| kerotakis_core::stoich::parse_formula(d.formula).ok())
                .and_then(|f| f.counts.get(base).copied())
                .filter(|n| *n > 0.0)
                .unwrap_or(1.0)
        };
        for (el, moles) in new_ions {
            if *moles > TRACE {
                let base = el.split('(').next().unwrap_or(el);
                // A state whose registry name is a protonation question is
                // booked as the species the solve found, in the proportions
                // it found them. Reduced nitrogen is the case: one number
                // came back, and ammonia-or-ammonium is not something that
                // number knows. The element total stays authoritative — the
                // fractions only decide how to name it — so this cannot
                // create or destroy nitrogen however the split falls.
                if let Some(split) = protonation.get(el) {
                    for (ion, fraction) in split {
                        let share = *moles * fraction;
                        // The solved element total stays authoritative even
                        // when one canonical protonation share is below TRACE.
                        if !share.is_finite() || share <= 0.0 {
                            continue;
                        }
                        contents.push(Portion {
                            species: SpeciesId::new(ion),
                            moles: Moles(share / atoms_per_ion(ion, base)),
                            phase: Phase::Aqueous,
                        });
                    }
                    continue;
                }
                let ion = derived::booking_ion(el).expect("booking ion covered by tests");
                contents.push(Portion {
                    species: SpeciesId::new(ion),
                    moles: Moles(*moles / atoms_per_ion(ion, base)),
                    phase: Phase::Aqueous,
                });
            }
        }
        for (_, species, moles) in new_gases {
            if *moles > TRACE {
                contents.push(Portion {
                    species: SpeciesId::new(species),
                    moles: Moles(*moles),
                    phase: Phase::Gas,
                });
            }
            let before = vessel
                .contents
                .iter()
                .filter(|portion| portion.phase == Phase::Gas && portion.species.0 == *species)
                .map(|portion| portion.moles.0)
                .sum::<f64>();
            let formed = *moles - before;
            if formed > TRACE {
                events.push(Event::GasContained {
                    vessel: vessel.id,
                    species: SpeciesId::new(species),
                    moles: Moles(formed),
                });
            }
        }
        for (phase, moles) in new_phases {
            if let Some(dp) = derived::phase_by_name(phase) {
                let (species, waters) = (dp.species, dp.waters);
                // Baseline is the phase's INPUT amount, not the vessel's
                // solids: a freely-soluble solid (e.g. KCl) contributes to
                // the totals, not the phase, and comparing against vessel
                // solids double-counted its dissolution (and its heat).
                let before = problem
                    .phases
                    .iter()
                    .find(|(name, ..)| name == phase)
                    .map(|(_, m, _)| *m)
                    .unwrap_or(0.0);
                // Crystals and melt of one substance both dissolve, and what is
                // left of them stays what it is: melting costs heat, and
                // the phase route pays it.
                let lies = |phase| -> f64 {
                    vessel
                        .contents
                        .iter()
                        .filter(|p| p.species.0 == species && p.phase == phase)
                        .map(|p| p.moles.0)
                        .sum()
                };
                let new = derived::undissolved_phase(species, vessel.temperature.0);
                let (solid, melt) = if derived::is_liquid_beside_its_solution(species) {
                    (lies(Phase::Solid), lies(Phase::Liquid))
                } else {
                    (0.0, 0.0)
                };
                let mut parts = vec![(new, *moles)];
                if solid + melt > TRACE {
                    let left = moles.min(solid + melt) / (solid + melt);
                    // What comes out joins what lies there. To choose by the
                    // temperature would let the heat of melting come and go
                    // between two guesses at it.
                    let more = (moles - solid - melt).max(0.0);
                    let (crystal, liquid) = if melt > TRACE {
                        (0.0, more)
                    } else {
                        (more, 0.0)
                    };
                    parts = vec![
                        (Phase::Solid, left * solid + crystal),
                        (Phase::Liquid, left * melt + liquid),
                    ];
                }
                for (phase, moles) in parts {
                    if moles <= TRACE {
                        continue;
                    }
                    let formed = Portion {
                        species: SpeciesId::new(species),
                        moles: Moles(moles),
                        phase,
                    };
                    // Some of it can have stood by while the rest was solved.
                    match contents
                        .iter_mut()
                        .find(|p| p.species == formed.species && p.phase == formed.phase)
                    {
                        Some(there) => there.moles.0 += formed.moles.0,
                        None => contents.push(formed),
                    }
                }
                // Bookkeeping keeps every trace; observation does not.
                let delta = moles - before;
                if delta >= kerotakis_core::OBSERVABLE_MOLES {
                    events.push(Event::Precipitated {
                        vessel: vessel.id,
                        species: SpeciesId::new(species),
                        moles: Moles(delta),
                        dry: false,
                    });
                } else if delta <= -kerotakis_core::OBSERVABLE_MOLES {
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: SpeciesId::new(species),
                        moles: Moles(-delta),
                    });
                }
                // Waters of crystallisation move between the liquid and the
                // solid (gypsum: 2 H2O per formula unit) — and PHREEQC has
                // already moved them. `mass_H2O` is the water left *after*
                // the crystal took its share, and the solvent is rebuilt
                // from it, so subtracting them again here bound four waters
                // per formula instead of two. The chemistry is unchanged;
                // it is now counted once.
                let _ = waters;
            } else if let Some(exchange) = problem
                .external_gases
                .iter()
                .find(|exchange| exchange.phase == *phase)
            {
                match exchange.kind {
                    ExternalGasKind::Reservoir => {
                        let transferred = *moles - exchange.initial_moles;
                        if transferred > TRACE {
                            events.push(Event::GasEvolved {
                                vessel: vessel.id,
                                species: SpeciesId::new(&exchange.species),
                                moles: Moles(transferred),
                            });
                        } else if transferred < -TRACE {
                            events.push(Event::GasAbsorbed {
                                vessel: vessel.id,
                                species: SpeciesId::new(&exchange.species),
                                moles: Moles(-transferred),
                            });
                        }
                    }
                    ExternalGasKind::Dose => {
                        events.push(Event::not_modeled(
                            vessel.id,
                            kerotakis_core::ops::NotModelledCause::RateNotModelled,
                            Phrase::new(
                                "not-modeled.finite-gas-dose",
                                "{species} finite gas dose: uptake is an instantaneous equilibrium calculation, not a mass-transfer rate. After the dose, only explicitly configured atmospheric species exchange with an external reservoir; no new reservoir is inferred from the dose. Waiting time does not parameterise degassing",
                                vec![(
                                    "species".to_string(),
                                    Slot::term("species", exchange.species.clone()),
                                )],
                            ),
                        ));
                        let absorbed = exchange.initial_moles - moles;
                        if absorbed > TRACE {
                            events.push(Event::GasAbsorbed {
                                vessel: vessel.id,
                                species: SpeciesId::new(&exchange.species),
                                moles: Moles(absorbed),
                            });
                        }
                        // Whatever remains from the finite dose is outside
                        // the vessel after it has bubbled through. If the
                        // solution produced additional gas, it is included
                        // in this same outward amount.
                        if *moles > TRACE {
                            events.push(Event::GasEvolved {
                                vessel: vessel.id,
                                species: SpeciesId::new(&exchange.species),
                                moles: Moles(*moles),
                            });
                        }
                    }
                }
            }
        }
        // Reduced sulfur at an external boundary: the native namespace keeps
        // S(-2) a separate conserved component, so the room's O2 does not
        // turn it into sulfate inside a step (its slow kinetics are not
        // modelled at all). What is above saturation bubbles off here; the
        // rest leaves with the film clock over timed steps.
        if matches!(vessel.headspace, Headspace::Open | Headspace::Swept { .. })
            && problem
                .totals
                .iter()
                .any(|(element, amount)| element == "S(-2)" && *amount > 0.0)
        {
            events.push(Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::RateNotModelled,
                Phrase::bare(
                    "not-modeled.sulfide-open-air",
                    "Dissolved sulfide is held as sulfide: its oxidation by air is slow on bench time scales (hours to days) and its rate is not modelled, so none is converted here. Dissolved hydrogen sulfide leaves over time through the still surface; that rate is an upper bound, not a calibrated one",
                ),
            ));
        }
        for solid_solution in new_solid_solutions {
            let before = problem
                .solid_solutions
                .iter()
                .find(|candidate| candidate.label == solid_solution.label);
            for amount in &solid_solution.components {
                let initial = before
                    .map(|candidate| candidate.moles_of(amount.component).0)
                    .unwrap_or(0.0);
                let delta = amount.moles.0 - initial;
                if delta >= kerotakis_core::OBSERVABLE_MOLES {
                    events.push(Event::Precipitated {
                        vessel: vessel.id,
                        species: amount.component.species(),
                        moles: Moles(delta),
                        dry: false,
                    });
                } else if delta <= -kerotakis_core::OBSERVABLE_MOLES {
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: amount.component.species(),
                        moles: Moles(-delta),
                    });
                }
            }
        }
        // A phase the routed database does not define was dissolved into
        // element totals above. The chemistry was right either way, but the
        // *event* was never recorded — and the dissolution enthalpy rides on
        // the event, so the vessel silently skipped the heat whenever the
        // router happened to pick a database lacking that mineral.
        //
        // Sylvite is pitzer-only, and the router chooses by ionic strength,
        // so potassium chloride cooled the beaker only once something else
        // had already made the solution concentrated enough to route there.
        // Dissolving KCl and then NaCl ended 0.82 K warmer than the same two
        // salts in the other order: enthalpy had stopped being a state
        // function. That temperature gap was also the whole of the
        // order-dependent pH we chased for two sessions — equalising the
        // temperature drops the pH difference from 1.36e-2 to 2.8e-10.
        //
        // Recorded whatever the size, as with the escaping gas above:
        // `Event::is_observable` decides what is shown, but the energy
        // balance must see all of it.
        for (phase, moles) in freed_phases {
            if *moles > TRACE {
                if let Some(dp) = derived::phase_by_name(phase) {
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: SpeciesId::new(dp.species),
                        moles: Moles(*moles),
                    });
                }
            }
        }
        // Freely-soluble solids (no mineral phase) dissolved entirely.
        for p in &vessel.contents {
            let dissolved = p.moles.0 - held_moles(vessel, p);
            let posed_dissolved = match derived::role(&p.species.0) {
                Some(DerivedRole::Dissolves(_)) => true,
                Some(DerivedRole::Mineral { elements, .. }) => {
                    !spectator_redox_solid(vessel, &p.species.0)
                        && mineral_enters_totals(vessel, &p.species.0, elements)
                }
                _ => false,
            };
            if p.phase == Phase::Solid && posed_dissolved && dissolved > 0.0 {
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species: p.species.clone(),
                    moles: Moles(dissolved),
                });
            }
        }
        (events, contents)
    }

    /// The pH to report, given what the activity model was fitted for, and
    /// what to say about it. Sets or clears the vessel's refusal.
    pub(super) fn reading_in_range(
        vessel: &mut Vessel,
        db_tag: &str,
        elements: &[String],
        value: &dyn Fn(&str) -> Option<f64>,
        saturation: &[(String, f64)],
        ph: f64,
    ) -> (f64, Option<Event>) {
        use crate::activity_range::{alkali_ph, breach, Conditions};
        vessel.activity_range_refusal = None;
        let conditions = Conditions {
            temperature_c: vessel.temperature.0 - 273.15,
            saturation,
        };
        let breach = match db_tag {
            "pitzer" => breach(elements, value, conditions),
            _ => None,
        };
        let Some(breach) = breach else {
            return (ph, None);
        };
        match alkali_ph(&breach, elements, value, ph, vessel.temperature.0) {
            Some(ph) => {
                let note = Event::not_modeled(
                    vessel.id,
                    kerotakis_core::ops::NotModelledCause::ModelBoundary,
                    breach.measured_phrase(),
                );
                (ph, Some(note))
            }
            None => {
                vessel.activity_range_refusal = Some(breach.phrase());
                (ph, None)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn finalize_solution_info(
        vessel: &mut Vessel,
        problem: &Problem,
        db_tag: &str,
        routing: Phrase,
        solvent_activity: Option<kerotakis_core::vessel::SolventActivityProvenance>,
        speciation: Vec<SpeciesDetail>,
        saturation: &[(String, f64)],
        coupling_failed: Option<String>,
        pe_determined: bool,
        pe_authority: PeAuthority,
        redox_constrained: bool,
        value: &dyn Fn(&str) -> Option<f64>,
        unnameable: &[(String, f64)],
        ph: f64,
        mu: f64,
        events: &mut Vec<Event>,
    ) {
        let idx = derived::index_for(db_tag);
        let mut redox = redox_distribution(problem, db_tag, value);
        // Say what the input does to redox, because it is load-bearing and
        // otherwise invisible. Naming an oxidation state in a PHREEQC
        // solution *decouples* that element: it gets its own mass balance
        // and exchanges electrons with nothing. That is how this bench can
        // show permanganate and iron(II) sitting in one beaker — a solution
        // that cannot exist. Each state is right; their coexistence is not,
        // and the difference has to be visible rather than inferred.
        let redox_note = match (&coupling_failed, redox.len()) {
            (Some(why), _) => Some(Phrase::new(
                "routing.redox-not-coupled",
                "the redox elements here could not be coupled, so each is shown in the oxidation state it was added in and they have not reacted with each other — {why}",
                // The solver's own diagnostic travels in a text slot, as
                // it does in the event one screen above: the frame around
                // it is what a catalogue translates.
                vec![("why".to_string(), Slot::text(why.clone()))],
            )),
            (None, n) if n > 1 && redox_coupling(problem, db_tag).is_none() => {
                // Coupled elements are settled by the electron balance;
                // this note is for the ones deliberately left pinned.
                Some(Phrase::bare(
                    "routing.slow-couples-held-as-added",
                    "some elements here keep the oxidation state they were added in: only the couples that equilibrate on a bench timescale exchange electrons, and the slow ones — sulfate, nitrate, carbonate — are held as added",
                ))
            }
            _ => None,
        };
        // Say it in the stream, not only in `explain`.
        //
        // A beaker whose coupling stood down shows its elements in the
        // states they were added in — permanganate still purple, iron still
        // iron(II) — which is a perfectly ordinary-looking answer. The
        // reason it is not one lives in the routing, and a reader has to
        // think to ask for `explain` to find it. Whoever is most likely to
        // be misled is exactly whoever does not know to ask.
        //
        // The state itself was already honest; the discoverability was
        // asymmetric. Same precedent as a flame held to ethanol reporting
        // that no solver looked, rather than reporting that nothing
        // happened.
        if let Some(why) = &coupling_failed {
            events.push(Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::NoSolver,
                Phrase::new(
                    "not-modeled.redox-coupling-stood-down",
                    "these elements have not reacted with each other — they are shown in \
                     the oxidation states they were added in, which is not what the beaker \
                     would do: {why}",
                    // The solver's own diagnostic, not a sentence written
                    // for a learner: it travels in a text slot and the
                    // frame around it is what a catalogue translates.
                    vec![("why".to_string(), Slot::text(why.clone()))],
                ),
            ));
        }

        // A fast element the ledger holds in several states that could not
        // be posed from that split (`held_redox_split`): its speciation was
        // solved against atmospheric oxygen, so the reported state split,
        // pe and the species list may differ from the reacted inventory.
        // Said, typed, rather than published as the beaker.
        let held = held_redox_split(&problem.totals, db_tag);
        if !held.refused.is_empty() {
            events.push(Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.redox-split-not-respeciated",
                    "the oxidation-state split of {element} shown with this solution is not solved \
                     from the reacted inventory: the routed database cannot pose each of its held \
                     states, or another redox element in the beaker would exchange electrons with \
                     it at that potential. The inventory keeps the split the reactions produced; \
                     the reported speciation and potential do not describe it",
                    vec![(
                        "element".to_string(),
                        Slot::text(held.refused.join(", ")),
                    )],
                ),
            ));
        }

        redox.sort_by(|a, b| {
            a.element
                .cmp(&b.element)
                .then(b.molality.total_cmp(&a.molality))
        });

        events.extend(reference_complex_boundary(vessel, &speciation));
        events.extend(silver_ammine_inventory_boundary(vessel, &speciation));
        events.extend(reactive_gas_boundary(vessel, problem));
        events.extend(sulfur_dioxide_headspace_boundary(vessel, problem));
        // A pe nothing constrains is not a small pe, it is a number the
        // solver happened to leave behind.
        //
        // `redox_constrained` asks whether any element in the problem COULD
        // carry more than one oxidation state in this dataset, and carbon
        // can — so bicarbonate and hydrochloric acid satisfied it, and the
        // contract published a pe for a beaker that holds no couple at all.
        // Measured on `th-100` (water, NaHCO3, HCl, sealed): swapping the
        // two reagents leaves pH agreeing to four decimals, ionic strength
        // to six and the gauge to a part in a million, and moves pe from
        // 12.780243 to -0.055944 — about 760 mV of nothing.
        //
        // A redox row alone is only a reported valence inventory: the
        // sealed ammonia case has one N(-3) row while native pe wanders
        // between otherwise identical physical states. The input/solve
        // branch must also witness an electron potential. FeCl3 in an open
        // vessel retains its actually posed atmospheric O2 boundary; a
        // paid, bracketed Fe/Mn electron balance has its own authority.
        // An imported cache's old default boolean cannot create either.
        let pe_constrained =
            redox_constrained && pe_determined && pe_authority.publishes_pe() && !redox.is_empty();
        // The whole routing line, composed before the record is built.
        //
        // Three clauses, each of them optional, each of them a sentence in
        // its own right: why this dataset, what redox did, and whether a
        // second dataset was asked for the solvent's activity. They used
        // to be a `format!` and two `push_str`s, which is a finished
        // English paragraph on a field a reader reads.
        let routing = match redox_note {
            None => routing,
            Some(note) => Phrase::new(
                "routing.with-redox-note",
                "{routing}. {note}",
                vec![
                    ("routing".to_string(), Slot::phrase(routing)),
                    ("note".to_string(), Slot::phrase(note)),
                ],
            ),
        };
        // Said in prose as well as in the field, because `routing` is what
        // is rendered beside the numbers and "two datasets answered this
        // beaker" is exactly the kind of thing a reader should not have to
        // infer.
        let routing = secondary_routing(routing, solvent_activity.as_ref());
        let provenance = Provenance::new(
            "PHREEQC (IPhreeqc, USGS)",
            dataset_phrase(db_tag),
            idx.activity_model.phrase(),
            dataset_sources(db_tag),
            routing,
        );
        // Which dataset answers this beaker, said once, when it changes.
        //
        // The provenance a learner would most want was the one the web
        // could not reach: the drawer reads `event.provenance`, and until
        // `Event::SolutionRouted` the only event carrying one was the
        // combustion `ThermalEquilibrium`. This is the aqueous half, on
        // the wire.
        //
        // **On CHANGE, and that is the whole of the design.** This
        // function runs far more often than a reader wants a line — three
        // commands of `aq-023` reach it five times, because the thermal
        // fixed point above re-solves a clone of the vessel until the
        // temperature settles. An event per characterisation would bury
        // the log and tell nobody anything. The news is never *the solver
        // ran*; it is *the answer to this beaker now comes from somewhere
        // else* — the ionic strength went past where the default dataset
        // is reliable and the Pitzer file took over, or a second dataset
        // was asked for the solvent's activity, or the redox couples
        // stood down. Those are the moments, and between them the
        // sentence stands and says nothing.
        //
        // The rule itself now lives in `announce_routing`, because two
        // other paths write a provenance and had to obey it: see there for
        // what is compared and why it is held on the vessel.
        announce_routing(vessel, &provenance, events);
        // The Pitzer parameters are fitted per electrolyte to a stated
        // molality; past it the answer is an extrapolation and the honesty
        // pass withdraws it (`activity_range`). Recorded on every
        // characterisation, so a later dilute answer clears it.
        let (ph, beyond) =
            Self::reading_in_range(vessel, db_tag, &problem.elements, value, saturation, ph);
        let info = SolutionInfo {
            scope: Default::default(),
            solvent_kg: value("mass_H2O"),
            particle_molality: value("particle_molality"),
            redox,
            pe: pe_constrained.then(|| value("pe")).flatten(),
            ph,
            ionic_strength: mu,
            species: speciation,
            provenance: Some(provenance),
            solvent_activity,
        };
        let changed = vessel
            .solution
            .as_ref()
            .map(|prev| (prev.ph - ph).abs() > 0.01 || (prev.ionic_strength - mu).abs() > 1e-4)
            .unwrap_or(true);
        vessel.solution = Some(info);
        // An answer outside the activity model's stated range is not put on
        // the wire as a pH; the honesty pass states the refusal instead.
        if changed && vessel.activity_range_refusal.is_none() {
            events.push(Event::SolutionCharacterized {
                vessel: vessel.id,
                ph,
                ionic_strength: mu,
            });
            events.extend(beyond);
        }

        // Matter the readback could not name. It is a small fraction of a
        // minor oxidation state, and losing it silently is exactly the kind
        // of quiet subtraction this engine keeps having to root out.
        for (column, moles) in unnameable {
            events.push(Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::PhaseNotInRegistry,
                Phrase::new(
                    "not-modeled.unnameable-oxidation-state",
                    "{moles} mol settled as {column}, an oxidation state this lab has no name for — it is not in the vessel's inventory, so there is slightly less of that element in the glass than went in",
                    vec![
                        ("moles".to_string(), Slot::number(format!("{moles:.3e}"))),
                        // A PHREEQC valence column — `Mn(7)` — is
                        // notation, and the reader traces it back to a
                        // database rather than reading it as a word.
                        ("column".to_string(), Slot::text(column.clone())),
                    ],
                ),
            ));
        }

        let offered: Vec<&str> = problem.phases.iter().map(|(p, ..)| p.as_str()).collect();
        events.extend(crate::phase_diagnostics::events(
            vessel.id,
            vessel.temperature.0,
            db_tag,
            saturation,
            &offered,
            SUPERSATURATION_REPORTING_SI,
            pe_constrained,
        ));
    }
}
