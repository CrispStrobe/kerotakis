use super::*;

impl PhreeqcEquilibrator {
    pub(super) fn setup_problem(
        &self,
        vessel: &Vessel,
        forced_route: Option<&'static str>,
    ) -> Result<Option<SolveSetup>, SolveError> {
        let partitioned = partition(vessel);
        validate_clock_boundary(vessel, partitioned.as_ref())?;
        let Some(mut problem) = partitioned else {
            return Ok(None);
        };

        // Route by validity domain: minteq.v4 when its extended chemistry
        // is needed — organics (it alone has acetate), the two couples
        // `databases::minteq_v4()` borrows into it (lactate and
        // hypochlorite), or phosphate (wateq4f
        // lacks the free H3PO4 species, so the first proton would come out
        // artificially strong); pitzer for concentrated major-ion brines
        // (the ion-interaction model is built for them: halite saturates at
        // the textbook 6.13 mol/kgw where wateq4f gives 6.50); wateq4f
        // otherwise. The strength is asked first: neither dataset for
        // dilute water holds at several mol/kg, whatever it defines.
        // Silver ammines (and every other metal-ligand family enumerated
        // in `ligand_routing`) are a separate ligand capability: Ag and
        // N(-3) exist in wateq4f, but their complexes are present only in
        // minteq. That selection follows the domain choice below.
        // "Extended": any element wateq4f does not know (derived — e.g.
        // Acetate), plus phosphate as a documented exception (wateq4f has
        // the P element but no free H3PO4 species).
        let needs_extended = problem
            .elements
            .iter()
            .any(|e| !derived::index_for("wateq4f").has_element(e) || e == "P");
        let potential_molality = potential_molality(&problem, vessel.temperature.0);
        let pitzer_capable = problem
            .elements
            .iter()
            .all(|el| derived::index_for("pitzer").has_element(el))
            // The brines keep the states of a metal apart; what could react
            // belongs to a dataset that has the reaction.
            && !["wateq4f", "minteq.v4"]
                .iter()
                .any(|tag| redox_coupling(&problem, tag).is_some())
            // Two states of one metal set the potential between them.
            && FAST_REDOX
                .iter()
                .all(|base| held_states(&phase_inclusive_totals(&problem), base).len() < 2)
            && !crate::activity_range::lacks_a_pair(
                &activity_route_totals(&problem, vessel.temperature.0),
                problem.kgw,
            );
        let ligand_route = crate::ligand_routing::select(&problem.elements);
        if forced_route.is_none() {
            if let Some(refusal) = ligand_route_refusal(&ligand_route, self.name()) {
                return Err(refusal);
            }
        }
        let (mut db_tag, mut routing) = if potential_molality > 1.0
            && pitzer_capable
            && problem.surfaces.is_empty()
            && problem.exchanges.is_empty()
            && problem.solid_solutions.is_empty()
        {
            (
                "pitzer",
                concentrated_routing(&problem, potential_molality, vessel.temperature.0),
            )
        } else if needs_extended {
            (
                "minteq.v4",
                Phrase::bare(
                    "routing.extended-chemistry",
                    "chosen because the problem needs chemistry the default dataset lacks (organic ligands, the borrowed hypochlorite couple, or free phosphoric acid)",
                ),
            )
        } else {
            (
                "wateq4f",
                Phrase::bare(
                    "routing.default-inorganic",
                    "the default inorganic aqueous dataset",
                ),
            )
        };
        // Metal-ligand capability: a route-deciding family present in the
        // vessel overrides the domain choice above when that choice lacks
        // it (silver ammines, nickel/cobalt/iron/mercury ammines, cyanide,
        // citrate, EDTA ...). Where the domain route already defines every
        // present family its phrase is kept.
        if let crate::ligand_routing::LigandRoute::Route { db, pairs } = &ligand_route {
            // The brines have the complexes of a little metal too.
            let brine_has_them = db_tag == "pitzer"
                && pairs.iter().all(|(metal, ligand)| {
                    crate::ligand_routing::routes_defining(metal, ligand).contains(&"pitzer")
                });
            if *db != db_tag && !brine_has_them {
                db_tag = *db;
                routing = ligand_routing_phrase(db, pairs);
            }
        }
        // Activity-model routes (table: `activity_routes`): a reviewed
        // metal-ligand family at high ionic strength whose complexes and
        // consistent activity model exist only in another dataset —
        // concentrated cobalt chloride needs sit.dat's CoCl3- / CoCl4-2 and
        // its SIT coefficients. Only where no specific ligand decided the
        // route, and never for the interface/solid-solution ledgers, which
        // are validated on their own datasets.
        if forced_route.is_none()
            && matches!(
                ligand_route,
                crate::ligand_routing::LigandRoute::Unconstrained
            )
            && problem.surfaces.is_empty()
            && problem.exchanges.is_empty()
            && problem.solid_solutions.is_empty()
        {
            let route_totals = activity_route_totals(&problem, vessel.temperature.0);
            if let Some(route) =
                crate::activity_routes::select(&problem.elements, &route_totals, problem.kgw)
            {
                crate::activity_routes::apply_aliases(
                    route,
                    &mut problem.elements,
                    &mut problem.totals,
                );
                let ionic_strength = crate::activity_routes::estimated_ionic_strength(
                    route.db,
                    &activity_route_totals(&problem, vessel.temperature.0),
                    problem.kgw,
                );
                db_tag = route.db;
                routing = Phrase::new(
                    "routing.specific-ion-interaction",
                    "chosen because {metal}-{ligand} at an estimated ionic strength of ~{ionic_strength} mol/kgw (from the input totals, not a measured value) needs the complexes and specific-ion-interaction activity model that {dataset} defines",
                    vec![
                        ("metal".to_string(), Slot::text(route.metal)),
                        ("ligand".to_string(), Slot::text(route.ligand)),
                        (
                            "ionic_strength".to_string(),
                            Slot::number(format!("{ionic_strength:.1}")),
                        ),
                        (
                            "dataset".to_string(),
                            Slot::text(format!("{}.dat", route.db)),
                        ),
                    ],
                );
            }
        }
        if let Some(requested) = forced_route {
            let transition_is_reviewed = replay_route_reviewed(requested)
                && (db_tag == requested || replay_transition_reviewed(db_tag, requested));
            // A replay onto an activity-route database poses the booked
            // totals under that database's element names, exactly as the
            // ordinary route does.
            if let Some(route) = crate::activity_routes::route_for_db(requested) {
                if transition_is_reviewed {
                    crate::activity_routes::apply_aliases(
                        route,
                        &mut problem.elements,
                        &mut problem.totals,
                    );
                }
            }
            let target = derived::index_for(requested);
            let original_is_representable = problem
                .elements
                .iter()
                .all(|element| target.has_element(element))
                && problem
                    .phases
                    .iter()
                    .filter(|(_, moles, _)| *moles > 0.0)
                    .all(|(phase, _, _)| posed_phase(phase, requested).is_some())
                && problem
                    .gases
                    .iter()
                    .all(|(phase, _, _)| target.has_phase(phase))
                && problem
                    .external_gases
                    .iter()
                    .all(|gas| target.has_phase(&gas.phase));
            if !transition_is_reviewed
                || !original_is_representable
                || (needs_extended
                    && requested != "minteq.v4"
                    && !(requested == "pitzer" && pitzer_capable))
                || needs_silver_ammine(&problem.elements)
                || ligand_route.blocks(requested)
                || !problem.surfaces.is_empty()
                || !problem.exchanges.is_empty()
                || !problem.solid_solutions.is_empty()
                || !vessel.unresolved_materials.is_empty()
                || !vessel.material_objects.is_empty()
                || !vessel.adsorbed.is_empty()
                || !vessel.electrodes.is_empty()
            {
                return Err(canonical_closure_error(
                    AqueousReason::ReplayRepresentationUnsupported,
                    "replay route cannot represent the original analytical and phase owners",
                ));
            }
            // A model that keeps the step (`solve_at_temperature_using`) gives
            // the final answer, and says why it was chosen.
            if requested == "pitzer" && potential_molality > 1.0 {
                routing = concentrated_routing(&problem, potential_molality, vessel.temperature.0);
            } else if requested == "wateq4f" {
                routing = Phrase::bare(
                    "routing.default-inorganic",
                    "the default inorganic aqueous dataset",
                );
            } else if requested != db_tag {
                routing = Phrase::bare(
                    "routing.provisional-model-replay",
                    "provisional model replay from the original material input; final routing is verified by a fresh ordinary aqueous pose",
                );
            }
            db_tag = requested;
        }
        let activity_model = derived::index_for(db_tag).activity_model;
        if potential_molality > 1.0
            && db_tag != "pitzer"
            && activity_model == crate::dbindex::ActivityModel::Sit
        {
            // The SIT route is CHOSEN for this load, not a fallback from
            // Pitzer, and its domain is not Debye-Hueckel's 1 mol/kgw: say
            // what actually limits it — pairwise coefficients fitted per
            // ion pair, reliable to the route row's ceiling.
            let ceiling = crate::activity_routes::route_for_db(db_tag)
                .map_or(f64::NAN, |route| route.max_ionic_strength);
            routing = Phrase::new(
                "routing.specific-ion-interaction-load",
                "{routing}; the input has a potentially concentrated solute load (~{molality} mol/kgw, not a measured ionic strength), solved with the specific-ion-interaction model, whose interaction coefficients are fitted per ion pair; ion pairs the dataset does not list carry no specific interaction, so this is not a validated concentrated-mixture prediction",
                vec![
                    ("routing".to_string(), Slot::phrase(routing)),
                    (
                        "molality".to_string(),
                        Slot::number(format!("{potential_molality:.1}")),
                    ),
                ],
            );
            let posed: Vec<&str> = problem
                .phases
                .iter()
                .map(|(name, _, _)| name.as_str())
                .collect();
            if !posed.is_empty() {
                routing = Phrase::new(
                    "routing.crystallisation-specific-ion-interaction-domain",
                    "{routing}. Saturation and crystallisation of {phases} at this load rest on the specific-ion-interaction model (SIT, reliable to about I = {ionic_strength} mol/kgw where its ion-pair coefficients are measured), so those phase amounts are not a validated prediction",
                    vec![
                        ("routing".to_string(), Slot::phrase(routing)),
                        ("phases".to_string(), Slot::text(posed.join(", "))),
                        (
                            "ionic_strength".to_string(),
                            Slot::number(format!("{ceiling:.1}")),
                        ),
                    ],
                );
            }
        } else if potential_molality > 1.0 && db_tag != "pitzer" {
            // The caveat is a clause AROUND the choice, not a string glued
            // after it: a language that puts the qualification first can
            // write "{routing}" wherever it wants in its own template.
            routing = Phrase::new(
                "routing.activity-model-fallback",
                "{routing}; the input has a potentially concentrated solute load (~{molality} mol/kgw, not a measured ionic strength), but the Pitzer route cannot represent all requested chemistry. This activity-model fallback is not a validated concentrated-mixture prediction",
                vec![
                    ("routing".to_string(), Slot::phrase(routing)),
                    (
                        "molality".to_string(),
                        Slot::number(format!("{potential_molality:.1}")),
                    ),
                ],
            );
            // Saturation and crystallisation of a posed phase at this load
            // are outside the Debye-Hueckel route's activity domain: the
            // hosted validation of b720949 put minteq.v4 Halite at -40%
            // against measurement. Say so as a typed clause rather than
            // let the phase amounts read as a validated prediction.
            let posed: Vec<&str> = problem
                .phases
                .iter()
                .map(|(name, _, _)| name.as_str())
                .collect();
            if !posed.is_empty() {
                routing = Phrase::new(
                    "routing.crystallisation-outside-activity-domain",
                    "{routing}. Saturation and crystallisation of {phases} at this load lie outside this route's validated activity domain (Debye-Hueckel, up to 1 mol/kgw), so those phase amounts are not a validated prediction",
                    vec![
                        ("routing".to_string(), Slot::phrase(routing)),
                        ("phases".to_string(), Slot::text(posed.join(", "))),
                    ],
                );
            }
        }
        // Validity ceiling of an activity route (row data): above it the
        // routed model is an extrapolation. Kept, and said.
        if let Some(route) = crate::activity_routes::route_for_db(db_tag) {
            let estimated = crate::activity_routes::estimated_ionic_strength(
                route.db,
                &activity_route_totals(&problem, vessel.temperature.0),
                problem.kgw,
            );
            if crate::activity_routes::above_validity_ceiling(route, estimated) {
                routing = activity_route_ceiling_caveat(routing, route, estimated);
            }
        }
        if !problem.surfaces.is_empty() {
            if potential_molality > 1.0 && db_tag != "minteq.v4" {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::ActivityModelUnavailable.phrase())),
                    solver: self.name().to_string(),
                    detail: "no approved dataset currently covers both concentrated-solution activity and typed zinc HFO adsorption".to_string(),
                });
            }
            let untracked = if db_tag == "minteq.v4" {
                UNTRACKED_HFO_MINTEQ_ELEMENTS
            } else {
                UNTRACKED_HFO_WATEQ_ELEMENTS
            };
            let mut unsupported: Vec<&str> = problem
                .elements
                .iter()
                .map(|element| element.split('(').next().unwrap_or(element))
                .filter(|element| untracked.contains(element))
                .collect();
            unsupported.sort_unstable();
            unsupported.dedup();
            if !unsupported.is_empty() {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::InterfaceLedgerUnsupported.phrase())),
                    solver: self.name().to_string(),
                    detail: format!(
                        "the {db_tag} HFO model can adsorb {}, but this version cannot yet retain those complexes on its typed interface ledger",
                        unsupported.join(", ")
                    ),
                });
            }
        }
        if !problem.exchanges.is_empty() {
            if db_tag != "wateq4f" || potential_molality > 1.0 {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::DiluteExchangeDomain.phrase())),
                    solver: self.name().to_string(),
                    detail: "typed cation exchange is currently validated only for dilute inorganic water through wateq4f.dat"
                        .to_string(),
                });
            }
            let mut unsupported: Vec<&str> = problem
                .elements
                .iter()
                .map(|element| element.split('(').next().unwrap_or(element))
                .filter(|element| UNTRACKED_EXCHANGE_ELEMENTS.contains(element))
                .collect();
            unsupported.sort_unstable();
            unsupported.dedup();
            if !unsupported.is_empty() {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::InterfaceLedgerUnsupported.phrase())),
                    solver: self.name().to_string(),
                    detail: format!(
                        "the wateq4f exchanger can bind {}, but this version retains only H, Na, Ca and Mg on its typed exchanger ledger",
                        unsupported.join(", ")
                    ),
                });
            }
        }
        if !problem.solid_solutions.is_empty() {
            if db_tag != "wateq4f" || potential_molality > 1.0 {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::DiluteCrystalDomain.phrase())),
                    solver: self.name().to_string(),
                    detail: "typed aragonite-strontianite solid solution is currently validated only for dilute inorganic water through wateq4f.dat"
                        .to_string(),
                });
            }
            for component in SolidSolutionComponent::ALL {
                let phase = phreeqc_solid_solution_component(component);
                if !derived::index_for(db_tag).has_phase(phase) {
                    return Err(SolveError::NotConverged {
                        reason: Some(Box::new(
                            AqueousReason::SolidSolutionPhaseUnavailable.phrase(),
                        )),
                        solver: self.name().to_string(),
                        detail: format!(
                            "the routed database does not define the reviewed solid-solution end member {phase}"
                        ),
                    });
                }
            }
        }
        // Phases the routed database does not define must not reach the
        // input. Zero-amount candidates are dropped; a solid-backed
        // anhydrous phase (e.g. solid KCl on the wateq4f route — Sylvite is
        // pitzer-only) dissolves into element totals instead, i.e. is
        // treated as freely soluble in that database's domain. A hydrate
        // is freed the same way, its crystal water credited to the solvent.
        let idx = derived::index_for(db_tag);
        // Every gas posed to the solve must be defined on the routed
        // database, natively or through the consistency-checked import in
        // `gas_phases::reconcile`. Silently dropping a component would leave
        // a stale headspace beside a seemingly complete acid/base
        // equilibrium, so refuse before mutation instead of borrowing
        // unreviewed phase data (docs/gas-phase-coverage-20261027.md).
        if let Some((phase, ..)) = problem
            .gases
            .iter()
            .find(|(phase, ..)| !idx.has_phase(phase))
        {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(AqueousReason::GasPhaseUnavailable.phrase())),
                solver: self.name().to_string(),
                detail: format!(
                    "finite gas/liquid equilibrium requires {phase}, which the routed {db_tag} database does not define and no reviewed vendored database could supply consistently; this headspace is not modeled"
                ),
            });
        }
        problem.gases.retain(|(phase, ..)| idx.has_phase(phase));
        let mut freed: Vec<(String, f64)> = Vec::new();
        // What was freed, as phases rather than loose elements — the heat
        // is owed to the *substance* that dissolved, not to its atoms.
        let mut freed_phases: Vec<(String, f64)> = Vec::new();
        // A soluble sorbate feed must have the same canonical input on its
        // first and later surface solves. Presenting ZnSO4 first as a finite
        // equilibrium phase but later as aqueous Zn/S totals changed HFO
        // occupancy by about eight percent on an otherwise no-op stir. Fold
        // this reviewed soluble reagent into totals up front, retain the
        // zero-amount phase so precipitation remains possible, and retain
        // the phase identity separately for its dissolution event/enthalpy.
        if !problem.surfaces.is_empty() {
            for (name, moles, _) in &mut problem.phases {
                if *moles <= 0.0 {
                    continue;
                }
                let Some(phase) = derived::phase_by_name(name) else {
                    continue;
                };
                if phase.species != "ZnSO4" {
                    continue;
                }
                for (element, coefficient) in &phase.elements {
                    freed.push((element.clone(), coefficient * *moles));
                }
                freed_phases.push((name.clone(), *moles));
                *moles = 0.0;
            }
        }
        let coupled_now =
            redox_coupling_totals(&phase_inclusive_totals(&problem), db_tag).is_some();
        let mut freed_water_kg = 0.0;
        problem.phases.retain_mut(|(name, moles, _)| {
            if idx.has_phase(name) {
                return true;
            }
            // A reviewed alternate/foreign phase bounds supplied solid just as
            // it bounds a zero-inventory precipitation candidate. Freeing it
            // first made successive solves alternate solid and dissolved stock.
            // Preserve the coupled-redox and typed-surface admission domains.
            if *moles > 0.0 && !coupled_now && problem.surfaces.is_empty() {
                if let Some(posed) = posed_phase(name, db_tag).map(str::to_string) {
                    *name = posed;
                    return true;
                }
            }
            if *moles > 0.0 {
                if let Some(p) = derived::phase_by_name(name) {
                    // A hydrate is freed exactly like an anhydrous salt,
                    // and its waters of crystallisation join the solvent.
                    //
                    // It used to be KEPT "so the engine errors honestly",
                    // but no error ever came: `build_input` poses only what
                    // `posed_phase` can name and silently skips the rest. So
                    // bischofite (MgCl2·6H2O, a phase only pitzer.dat
                    // writes) entered a wateq4f solve as nothing at all —
                    // its Mg and Cl were in neither the totals nor any
                    // phase, the readback found the phase at zero, called
                    // that a dissolution, and every atom of it was gone
                    // from the vessel on the next step.
                    for (el, c) in &p.elements {
                        freed.push((el.clone(), *c * *moles));
                    }
                    freed_water_kg += p.waters * *moles * WATER_MOLAR_MASS / 1000.0;
                    freed_phases.push((name.clone(), *moles));
                    return false;
                }
                return true;
            }
            // A zero-amount candidate whose species the routed database
            // holds under a different polymorph name (the global dedupe
            // keeps one name per species across databases) is renamed to
            // that database's polymorph, not dropped — otherwise a
            // precipitate like Fe(OH)3 is silently impossible on any route
            // whose database spells it differently.
            // A coupled or surface-bearing solve keeps the native-only
            // phase set it was validated with. Coupled: a translated or
            // injected phase would let a coupled element precipitate
            // mid-bisect, and the electron budget is summed over
            // *dissolved* states — with mass in a solid, that budget can
            // never close and the coupling dies. Surfaces: the typed HFO
            // ledger carries dissolved and bound inventories only, and a
            // newly precipitable hydroxide put 6.1e-6 mol of zinc in a
            // third pool the transport ledger does not have.
            if coupled_now || !problem.surfaces.is_empty() {
                return false;
            }
            // Translated to the routed database's polymorph, or kept under
            // its own name if it is a reviewed foreign phase the input will
            // define; anything else is dropped. `posed_phase` is the whole
            // rule, and the MIX builder now applies the same one.
            match posed_phase(name, db_tag).map(str::to_string) {
                Some(posed) => {
                    *name = posed;
                    true
                }
                None => false,
            }
        });
        problem.external_gases.retain(|exchange| {
            problem
                .phases
                .iter()
                .any(|(phase, ..)| phase == &exchange.phase)
        });
        problem.kgw += freed_water_kg;
        // Nothing with an amount may reach `build_input` unposable: it
        // would be skipped there, and whatever it held would vanish.
        if let Some((name, ..)) = problem
            .phases
            .iter()
            .find(|(name, moles, _)| *moles > 0.0 && posed_phase(name, db_tag).is_none())
        {
            return Err(SolveError::NotConverged {
                reason: None,
                solver: self.name().to_string(),
                detail: format!(
                    "supplied solid phase {name} cannot be posed on the routed {db_tag} database and could not be dissolved into its element totals"
                ),
            });
        }
        for (el, n) in freed {
            if let Some(entry) = problem.totals.iter_mut().find(|(e, _)| *e == el) {
                entry.1 += n;
            } else {
                problem.totals.push((el, n));
            }
        }
        // A solid the routed database cannot pose was freed above under the
        // booking's element names (CoCl2 frees `Co(2)`), after the route's
        // aliases were applied. Re-apply them so sit.dat is posed `Co`,
        // which it defines, and never the `Co(2)` it does not.
        if let Some(route) = crate::activity_routes::route_for_db(db_tag) {
            crate::activity_routes::apply_aliases(
                route,
                &mut problem.elements,
                &mut problem.totals,
            );
        }
        let input = build_input(vessel, &problem, db_tag);
        // Old caches predate independent native N/S balances and the reviewed
        // ligand slice. They must miss, never masquerade as current chemistry.
        let database_hash = crate::native_namespace::fingerprint(db_tag).map_err(|detail| {
            SolveError::NotConverged {
                reason: Some(Box::new(
                    AqueousReason::ComponentFingerprintUnavailable.phrase(),
                )),
                solver: "phreeqc-component-isolation".into(),
                detail,
            }
        })?;
        let key = format!("#aqueous-isolated-v1:{db_tag}:{database_hash}\n{input}");

        Ok(Some(SolveSetup {
            problem,
            db_tag,
            routing,
            freed_phases,
            input,
            key,
        }))
    }
}
