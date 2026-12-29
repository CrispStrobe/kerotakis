//! Canonical recharacterisation, secondary solvent-activity poses, and solve dispatch.

use super::*;

impl PhreeqcEquilibrator {
    /// Ask the settled state again, posed from the INVENTORY rather than
    /// from the operation that produced it.
    ///
    /// # The defect this exists for
    ///
    /// `solution.solvent_kg` was path-dependent. The same beaker — the
    /// corpus row `aq-023`, 100 mL of water, 0.01 mol of calcium chloride
    /// and 5 g of a carbonate laundry powder — read `0.0997010580` kg when
    /// the salt went in first and `0.0996909590` kg when the powder did.
    /// One part in 1e4, about 10 mg of water in 100 g. Every molality is
    /// per kg of that mass, so the residue propagates into
    /// `ionic_strength` and from there into every activity coefficient,
    /// every saturation index and the pH.
    ///
    /// Both numbers come from the same line of the same function, so this
    /// was never two sources disagreeing. It is one source asked two
    /// different questions:
    ///
    ///   * `partition` takes the solvent mass from the vessel's **water
    ///     portion**, and that portion is whatever the previous step's
    ///     [`crate::inventory::complete_basis`] wrote — the water implied
    ///     by conserved H and O once every solute is booked. That figure
    ///     is order-free: the two orderings agree on it to one part in
    ///     4e8, because conservation does not care what order matter
    ///     arrived in.
    ///   * `mass_H2O` is PHREEQC's own solvent mass, and it comes back
    ///     from the solve tracking the water the INPUT declared. The input
    ///     to the last operation's solve is the *intermediate* vessel plus
    ///     one reagent — and the intermediate vessels of the two orderings
    ///     are different solutions, holding different amounts of their
    ///     hydrogen and oxygen inside species rather than inside water.
    ///     So the last solve is handed the same final contents in two
    ///     different representations and answers each faithfully.
    ///
    /// PHREEQC's `mass_H2O` is not representation-invariant — `aqueous.rs`
    /// already says exactly that of the surface-complexation readback —
    /// and that is a fact about the solver, not a bug in it.
    ///
    /// # What "canonically" means here, decided explicitly
    ///
    /// A canonical pose is one built from **what the vessel holds**, never
    /// from what just happened to it:
    ///
    ///   1. the **settled contents**, after the readback and after
    ///      `complete_basis` has put the H/O residue back into water, acid
    ///      and base equivalents — the one representation of this state
    ///      that conservation pins;
    ///   2. through the ordinary [`partition`], which already sorts the
    ///      portions and accumulates **aggregated element totals**, so
    ///      feed order cannot reach the accumulation;
    ///   3. and then through the ordinary [`Self::setup_problem`] and
    ///      `build_input`, so the routing, the candidate phases and the
    ///      formatting are the ones every other solve gets.
    ///
    /// Two orderings of the same reagents therefore hand this pass the
    /// same contents, which produce the same `Problem`, which prints
    /// almost the same input string — and what survives into the text is
    /// worth being exact about, because it is what the invariance is
    /// actually worth. Measured on the `aq-023` chemistry, salt-first
    /// against powder-first:
    ///
    /// ```text
    ///                       solvent_kg     ionic strength   pH
    ///   before, salt   0.0997010580   0.2759516202   10.9521249278
    ///   before, powder 0.0996909590   0.2759782269   10.9521322284
    ///   after,  salt   0.0996939730   0.2759702852   10.9521300644
    ///   after,  powder 0.0996939730   0.2759702847   10.9521300643
    ///
    ///   apart, relative  solvent_kg   ionic strength   pH (absolute)
    ///   before             1.0129e-4       9.6418e-5       7.3007e-6
    ///   after             1.0023e-13       1.8361e-9       1.1000e-10
    /// ```
    ///
    /// The measurements above describe the historical nine-decimal input.
    /// Current inputs preserve solvent mass with sixteen scientific digits
    /// so the native total is the written molality times the same water
    /// mass used to calculate it. Cache keys include that full input. The
    /// canonical pose still derives from settled contents, and no displayed
    /// number is used as an inventory correction.
    ///
    /// # What it deliberately does NOT do
    ///
    /// It does not rebuild the vessel. Contents, phases, surfaces and
    /// temperature stay exactly as the operation left them; this pass
    /// refreshes reported solution fields and the measured free-ion and CO2
    /// pressure coordinates from the same numerical answer. It corrects
    /// the `SolutionCharacterized` event that carries pH and ionic strength.
    ///
    /// Overwriting `solvent_kg` with the vessel's own water inventory was
    /// the obvious alternative and is not available: molalities are per kg
    /// of the solver's `mass_H2O`, so substituting a different mass would
    /// leave `n = m × kg` false by exactly the discrepancy it repaired.
    /// The invariance has to come from what the solver is ASKED.
    ///
    /// # Cost
    ///
    /// One `dispatch_solve` per **equilibration**, not per pass of the
    /// thermal fixed point (which re-solves a clone up to eight times) and
    /// not per solver in the stack. It is placed here, after `settled`,
    /// for that reason. Some of those calls never reach the engine at all:
    /// a re-pose whose input the content-addressed cache already holds is
    /// answered from it.
    ///
    /// Measured on the two `aq-023` orderings, which are three
    /// equilibrations each (one of them the solvent-only opening water,
    /// which this pass declines): **8 engine calls became 9, and 6 became
    /// 8**. At most one more call per equilibration, which is what the
    /// ruling accepted, and sometimes none. `tests/order_invariance.rs`
    /// pins both the invariance and the ceiling.
    ///
    /// # When it declines
    ///
    /// A vessel with no solution, a solvent-only vessel (there is no
    /// engine call behind that answer to repeat) and any re-pose the
    /// engine refuses are all left exactly as they were. A refusal here
    /// must not turn a step that worked into a step that failed — but it
    /// does silently restore the path dependence, which is why the test
    /// asserts the invariance on the live path rather than trusting this
    /// branch never to be taken.
    pub(super) fn recharacterise_canonically(
        &mut self,
        vessel: &mut Vessel,
        events: &mut [Event],
    ) -> Result<(), SolveError> {
        let Some(scope) = vessel.solution.as_ref().map(|info| info.scope) else {
            return Ok(());
        };
        if scope == SolutionScope::SolventOnly {
            return Ok(());
        }
        let Ok(Some(setup)) = self.setup_problem(vessel, None) else {
            return Ok(());
        };
        if setup.problem.solvent_only {
            return Ok(());
        }
        // The route has to be the one the record already names.
        //
        // `setup_problem` picks the dataset from the problem it is handed,
        // and this one is built from the settled contents rather than from
        // the contents plus the reagent. The two agree in every case this
        // bench has, because a readback moves the totals by parts in 1e6
        // and the thresholds it crosses — an element the default dataset
        // lacks, a molality past 1 mol/kgw — are nowhere near that. If a
        // vessel ever does sit on one of those edges, reporting a pH from
        // one dataset beside a provenance naming another is worse than
        // reporting a path-dependent one, so this declines instead.
        let routed_file = format!("{}.dat", setup.db_tag);
        let same_route = vessel
            .solution
            .as_ref()
            .and_then(|info| info.provenance.as_ref())
            .is_some_and(|provenance| provenance.dataset.contains(&routed_file));
        if !same_route {
            return Ok(());
        }
        let Ok((cached, _)) = self.dispatch_solve(
            vessel,
            &setup.problem,
            setup.db_tag,
            &setup.input,
            setup.key,
        ) else {
            return Ok(());
        };
        let value = |column: &str| -> Option<f64> {
            let idx = cached.rows.first()?.iter().position(|h| h == column)?;
            cached.rows.last()?.get(idx)?.parse().ok()
        };
        let (Some(solvent_kg), Some(ph), Some(mu)) = (value("mass_H2O"), value("pH"), value("mu"))
        else {
            return Ok(());
        };
        // The auxiliary solvent diagnostics belong to the same pose as the
        // pH and ionic strength rewritten below. Left alone they keep the
        // value from the last `solve_once`, posed from "previous contents
        // + reagent", which is what made a zero-time addition and its
        // zero-time repeat disagree by 7.3e-5 in particle molality
        // (docs/zero-time-determinism-20261119.md). Re-ask the same
        // question of the settled contents; accept the answer only when it
        // comes from the same dataset and model the record already names,
        // so the routing prose stays true. Anything else (a decline, a
        // different model) leaves the field exactly as it was, like every
        // other decline in this pass.
        let refreshed_activity = match vessel
            .solution
            .as_ref()
            .and_then(|info| info.solvent_activity.as_ref())
        {
            Some(previous) => {
                let previous_route = (previous.dataset.clone(), previous.model.clone());
                let value_fn: &dyn Fn(&str) -> Option<f64> = &value;
                let answer = self.solvent_activity_second_opinion(
                    vessel,
                    &setup.problem,
                    setup.db_tag,
                    value_fn,
                    SecondaryFirstHint::Auto,
                    None,
                );
                answer.provenance.filter(|fresh| {
                    (fresh.dataset.clone(), fresh.model.clone()) == previous_route
                        && fresh.water_activity.is_finite()
                        && fresh.particle_molality.is_finite()
                        && fresh.ionic_strength.is_finite()
                })
            }
            None => None,
        };
        // The same rule decides here which pH is reported; it has already
        // been said on what it rests.
        let (ph, _) = Self::reading_in_range(
            vessel,
            setup.db_tag,
            &setup.problem.elements,
            &value,
            &cached.saturation,
            ph,
        );
        refresh_measured_coordinates(vessel, &cached.rows, &cached.speciation, solvent_kg)?;
        // As in a mixed solution: the next balance starts from all of this.
        vessel.bound_heat_j = Some(enthalpy::bound_heat_j(
            &cached.speciation,
            solvent_kg,
            setup.db_tag,
        ));
        let Some(info) = vessel.solution.as_mut() else {
            return Ok(());
        };
        if let Some(fresh) = refreshed_activity {
            info.solvent_activity = Some(fresh);
        }
        info.solvent_kg = Some(solvent_kg);
        info.particle_molality = value("particle_molality");
        info.ph = ph;
        info.ionic_strength = mu;
        info.species = cached.speciation.clone();
        // The event carries the same two numbers and must not disagree
        // with the field. Patched in place, exactly as the headspace
        // pressure below is patched once the final temperature is known.
        if let Some(Event::SolutionCharacterized {
            ph: said_ph,
            ionic_strength: said_mu,
            ..
        }) = events
            .iter_mut()
            .rev()
            .find(|event| matches!(event, Event::SolutionCharacterized { .. }))
        {
            *said_ph = ph;
            *said_mu = mu;
        }
        Ok(())
    }

    /// Ask `pitzer.dat` for the solvent's activity, and nothing else.
    ///
    /// **Why a second solve exists at all.** The router sends a solution to
    /// the ion-interaction dataset only when it is CONCENTRATED — above
    /// 1 mol/kgw, where the Debye-Hückel datasets are out of their validity
    /// domain for the chemistry. Below that the chemistry is fine on
    /// `wateq4f.dat` and the solvent's activity is not: PHREEQC does not
    /// model a_w on a Debye-Hückel database, it prints the hard-coded
    /// `1 - 0.017*Sum(m)` placeholder, which carries no information about
    /// what is dissolved. `states::SolventActivity` therefore declines it
    /// and Raoult's law stands in, which put a tenth-molal brine at
    /// -0.371 °C: a dissolved salt's whole effect on its solvent taken as
    /// a mole-fraction correction, with nothing in it about the salt. That
    /// is the same defect, in the same direction and for the same reason,
    /// as the one at one molal that 2026-09-11 fixed at the concentrated
    /// end. No measured value is quoted here or asserted anywhere in this
    /// feature's tests; `colligative_numbers.rs` says why, and PLAN.md
    /// records the world-facing anchor as still owed.
    ///
    /// So the gap is not in the chemistry and does not want the chemistry
    /// re-solved. It is one number, and this asks one dataset for it.
    ///
    /// **What is posed.** Element totals and the solvent mass, and nothing
    /// else: no phases, no gas phase, no surfaces, no exchangers, no solid
    /// solutions. That is deliberate in both directions. It is cheap — the
    /// engine has no phase assemblage to iterate against — and it is
    /// *cache-dense*, because the key is the input string and this input
    /// drops everything about the vessel that does not change the solution's
    /// composition. Two steps that differ only in how much undissolved
    /// solid is sitting at the bottom pose the same solvent question and
    /// the second is free.
    ///
    /// **When it is asked.** Only inside a band where the answer would both
    /// differ from Raoult's law and be trustworthy, and only where posing
    /// the lean problem cannot misrepresent the solution:
    ///
    /// 1. the chemistry did NOT route to `pitzer` — if it did, the `H2O`
    ///    row of that solve is already the activity and a second one would
    ///    be the same solve twice;
    /// 2. `pitzer.dat` carries every element, or it cannot answer;
    /// 3. no surfaces, exchangers or solid solutions, and no gas phase —
    ///    each of those takes ions out of (or puts them into) the solution,
    ///    so the totals handed to the lean problem would not be the
    ///    solution's;
    /// 4. no solid phase survived the main solve with a positive amount,
    ///    for the same reason: a saturated solution's dissolved totals are
    ///    not its input totals, and the lean problem has no phase to hold
    ///    the excess;
    /// 5. dissolved particles are at or above
    ///    [`SECOND_OPINION_MIN_MOLALITY`]. This preserves the previously
    ///    admitted band. Numerical water activity removes report rounding,
    ///    but is not evidence for widening the solvent model's domain.
    ///
    /// A failure is not an error: a dataset that cannot answer leaves
    /// `None`, the vessel keeps the ideal route it had before this existed,
    /// and nothing about the chemistry is disturbed.
    ///
    /// **That fallback is also the one thing to watch on the wasm side.** A
    /// cache-only build has no engine, so this solve is a cache lookup and
    /// nothing else; a key the shipped cache does not carry silently leaves
    /// the vessel on the ideal route while the native bench takes the
    /// ion-interaction one, and that is the 2026-08 native/wasm one-value
    /// hazard wearing a new coat. It does not bite, because the cache is
    /// generated by replaying the same lessons through this same code path
    /// (`kero prewarm`), so a vessel whose main solve is in the cache has
    /// its solvent question in there beside it — both keys are written by
    /// the same run. The invariant to keep is that pairing: anything that
    /// warms one key must warm the other, and "The two wasm halves,
    /// together" is the gate that would notice if it stopped.
    ///
    /// **How a reader tells which happened.** Two ways, and they answer
    /// different questions. `SolutionInfo::solvent_activity` is `Some` on
    /// exactly the vessels that cost two solves, and names the dataset the
    /// activity came from — which is not the dataset in `provenance` that
    /// the pH and the speciation came from. And `Provenance::routing`,
    /// which is rendered wherever provenance is, gains a sentence saying so
    /// in prose. A vessel that took one solve has neither.
    pub(super) fn solvent_activity_second_opinion(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        value: &dyn Fn(&str) -> Option<f64>,
        hint: SecondaryFirstHint,
        finite_uptake: Option<CertifiedFiniteCo2Uptake>,
    ) -> SecondaryResult {
        match Self::prepare_secondary(vessel, problem, db_tag, value, hint, finite_uptake) {
            PreparedSecondary::Resolved(result) => *result,
            PreparedSecondary::Question(question) => {
                if question.validate_input().is_err() {
                    return SecondaryResult::declined(SecondaryDisposition::Declined(
                        SecondaryDecline::InvalidResult,
                    ));
                }
                self.fulfil_secondary_question(&question)
            }
        }
    }

    pub(super) fn prepare_secondary(
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        value: &dyn Fn(&str) -> Option<f64>,
        hint: SecondaryFirstHint,
        finite_uptake: Option<CertifiedFiniteCo2Uptake>,
    ) -> PreparedSecondary {
        const SECOND: &str = "pitzer";
        // `KERO_TRACE_SOLVENT_ACTIVITY=1` says which of the gates below
        // turned a vessel away, in the same spirit as `KERO_DUMP_INPUT`.
        // Every gate here is a silent `None`, and a silent `None` that is
        // one gate too wide looks exactly like a feature that does not
        // work: the first version of this declined every OPEN beaker on a
        // condition that read as "no gas boundary", which is most of this
        // bench, and nothing said so.
        let decline = |disposition: SecondaryDisposition, reason: &str| -> PreparedSecondary {
            if std::env::var("KERO_TRACE_SOLVENT_ACTIVITY").is_ok() {
                eprintln!("solvent-activity second opinion declined: {reason}");
            }
            PreparedSecondary::Resolved(Box::new(SecondaryResult::declined(disposition)))
        };
        if hint == SecondaryFirstHint::Skip {
            return PreparedSecondary::Resolved(Box::new(SecondaryResult::declined(
                SecondaryDisposition::SkippedForReplay,
            )));
        }
        if db_tag == SECOND {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::AlreadyPrimary),
                "the chemistry already routed to pitzer, so its own H2O row is the activity",
            );
        }
        if !problem.surfaces.is_empty()
            || !problem.exchanges.is_empty()
            || !problem.solid_solutions.is_empty()
            || !problem.gases.is_empty()
        {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "a surface, exchanger, solid solution or finite gas headspace owns part of this composition",
            );
        }
        // An external gas RESERVOIR is not a reason to decline, and reading
        // it as one is what made the first version of this feature fire on
        // almost nothing. `partition` gives every OPEN vessel an
        // atmospheric reservoir — `O2(g)` unconditionally, because its
        // element requirement outside H and O is empty and therefore
        // vacuously met — so "no external gases" meant "not an open
        // beaker", which is most of this bench. The reservoir is a phase
        // offered holding ZERO moles: PHREEQC can precipitate into it and
        // cannot dissolve from it, so it can only take matter OUT, and
        // anything it took out shows up as a positive amount in the phase
        // check below. Uptake from the room does not come through it at
        // all — `GasExchangeClock` sizes that and `partition` has already
        // put it in the element totals this lean problem is posed from.
        //
        // An unowned DOSE remains unsupported: stripping its phase could
        // delete matter. A certified finite CO2 uptake is different: its
        // physical source, vent and clock already closed above, and the lean
        // question below is rebuilt from actual solved dissolved totals.
        // This admits no other dose and changes no selector-reentry guard.
        if problem
            .external_gases
            .iter()
            .any(|gas| !matches!(gas.kind, ExternalGasKind::Reservoir))
            && !finite_uptake.is_some_and(|witness| witness.matches(vessel, problem))
        {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "an external gas DOSE is carried as a phase, not as a total",
            );
        }
        // What is dissolved decides, not what is listed: a rounding residue of
        // copper moves no water activity, and it comes and goes between passes.
        let elements: Vec<String> = problem
            .elements
            .iter()
            .filter(|el| {
                value(el).is_none_or(|molality| {
                    !(0.0..SECOND_OPINION_TRACE_MOLALITY).contains(&molality)
                })
            })
            .cloned()
            .collect();
        let brine = derived::index_for(SECOND);
        if !elements.iter().all(|el| brine.has_element(el)) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "pitzer.dat cannot express every element here",
            );
        }
        // A phase that came out of the solve holding matter is a phase the
        // lean problem has nowhere to put. For a mineral that means the
        // solution is saturated against it and its dissolved totals are not
        // its input totals; for an atmospheric reservoir it means gas left
        // the liquid within the step. Either way the lean problem, which
        // has no phases at all, would be posed from totals that are not the
        // solution's — so it is not asked.
        // The lean problem is posed from the solution AS SOLVED, not from
        // the problem as posed, and that distinction is the whole of why
        // the first three versions of this declined a plain beaker of
        // brine. `partition` does not put a dissolving SOLID in `totals`:
        // sodium chloride added to water arrives as a `Halite` phase
        // carrying its moles, and `totals` for that beaker is empty. A
        // lean problem built by clearing `phases` therefore threw the
        // entire solute away and asked pitzer for the activity of pure
        // water, which is below any floor and was declined as too dilute —
        // a correct-looking refusal for a completely wrong reason.
        //
        // The selected output already carries the right numbers.
        // `build_input` asks for `-totals` over every element, so
        // `value(el)` is that element's DISSOLVED total in mol/kgw after
        // the solve: the salt that went into solution is in it, the solid
        // still sitting at the bottom is not, and the room's uptake is
        // already folded in. Posing from those is both correct and more
        // general than posing from the input — a saturated solution's
        // dissolved totals are its solved totals, so no phase list is
        // needed to hold the excess and none of this has to decline a
        // solution merely for having a solid in the beaker.
        let solved_kgw = value("mass_H2O").unwrap_or(problem.kgw);
        if !(solved_kgw.is_finite() && solved_kgw > 0.0) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                "no solvent mass",
            );
        }
        // A valence-tagged element would need `build_input`'s own merge to
        // be repeated here, and every such problem is a redox one that the
        // gate below declines anyway. Declining early keeps one rule.
        if elements.iter().any(|el| el.contains('(')) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "a valence-tagged element belongs to a redox problem",
            );
        }
        let mut dissolved: Vec<(String, f64)> = Vec::new();
        for el in &elements {
            match value(el) {
                Some(molality) => {
                    if !molality.is_finite() || molality < 0.0 {
                        return decline(
                            SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                            &format!("negative or nonfinite dissolved total read back for {el}"),
                        );
                    }
                    if molality > 0.0 {
                        dissolved.push((el.clone(), molality * solved_kgw));
                    }
                }
                // An element with no readback column would be silently
                // dropped from the lean problem, which is matter quietly
                // disappearing — the one thing this engine keeps having to
                // root out. Decline instead.
                None => {
                    return decline(
                        SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                        &format!("no dissolved total read back for {el}"),
                    );
                }
            }
        }
        // It has the element, and still no value for the pair: what it says
        // of such a mixture is no better than what it would be asked about.
        if crate::activity_range::lacks_a_pair(&dissolved, solved_kgw) {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "pitzer.dat lacks the interaction of a pair dissolved here",
            );
        }
        let posed: f64 = dissolved.iter().map(|(_, n)| n).sum::<f64>() / solved_kgw;
        if !posed.is_finite() {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                "nonfinite dissolved element total molality",
            );
        }
        let mut lean = problem.clone();
        lean.totals = dissolved;
        lean.elements = elements;
        lean.kgw = solved_kgw;
        lean.phases.clear();
        lean.gases.clear();
        lean.external_gases.clear();
        lean.surfaces.clear();
        lean.exchanges.clear();
        lean.solid_solutions.clear();
        // A coupled solve bisects for pe and is the most expensive shape this
        // engine has. It is also not what is being asked for: the question is
        // the solvent's activity, and a beaker whose electron budget needs
        // solving can keep the route it had. Declining here is what keeps the
        // worst case of this feature one ordinary solve rather than a search.
        if redox_coupling(&lean, SECOND).is_some() {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "the lean problem would be redox-coupled",
            );
        }

        let input = build_input(vessel, &lean, SECOND);
        let Ok(database_hash) = crate::native_namespace::fingerprint(SECOND) else {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
                "pitzer.dat has no fingerprint",
            );
        };
        // Classify the floor only after every non-native capability gate.
        // A typed floor witness must mean the lean question would otherwise
        // be admissible, rather than hiding an unsupported redox owner.
        if posed < SECOND_OPINION_MIN_MOLALITY && hint != SecondaryFirstHint::Probe {
            return decline(
                SecondaryDisposition::BelowInputFloor,
                "dissolved element totals are below the molality floor",
            );
        }
        let key = format!("#solvent-activity-v1:{SECOND}:{database_hash}\n{input}");
        PreparedSecondary::Question(Box::new(ExactAuxiliaryQuestion {
            pose: vessel.clone(),
            problem: lean,
            database: SECOND,
            database_fingerprint: database_hash.to_string(),
            input,
            key,
            witness: None,
        }))
    }

    pub(super) fn fulfil_secondary_question(
        &mut self,
        question: &ExactAuxiliaryQuestion,
    ) -> SecondaryResult {
        const SECOND: &str = "pitzer";
        let vessel = &question.pose;
        let lean = &question.problem;
        let input = &question.input;
        let key = question.key.clone();
        let brine = derived::index_for(SECOND);
        let decline = |disposition: SecondaryDisposition, reason: &str| -> SecondaryResult {
            if std::env::var("KERO_TRACE_SOLVENT_ACTIVITY").is_ok() {
                eprintln!("solvent-activity second opinion declined: {reason}");
            }
            SecondaryResult::declined(disposition)
        };
        let engine_before = self.engine_calls;
        let cached = match self.dispatch_solve(vessel, lean, SECOND, input, key) {
            Ok((cached, _)) => cached,
            Err(error) => {
                return decline(
                    SecondaryDisposition::Declined(SecondaryDecline::EngineFailure),
                    &format!("the second solve refused: {error}"),
                );
            }
        };
        if self.engine_calls > engine_before {
            self.solvent_activity_engine_calls += 1;
        } else {
            self.solvent_activity_cache_hits += 1;
        }

        let Some(water) = cached.speciation.iter().find(|sp| sp.name == "H2O") else {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                "the second speciation reported no H2O row",
            );
        };
        let Ok(particle_molality) = numerical_particle_molality(&cached.rows) else {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::MissingReadback),
                "the second solve reported no numerical particle census",
            );
        };
        if !particle_molality.is_finite() || particle_molality < SECOND_OPINION_MIN_MOLALITY {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::BelowOutputParticleFloor),
                "the second speciation reported too few particles",
            );
        }
        let ionic_strength = match secondary_ionic_strength(&cached.rows) {
            Ok(mu) => mu,
            Err(reason) => {
                return decline(
                    SecondaryDisposition::Declined(reason),
                    "the second solve reported missing, negative or nonfinite ionic strength",
                );
            }
        };
        // The same plausibility gate `SolventActivity::from_speciation`
        // applies, applied here too so a useless answer is not recorded as
        // provenance. An activity that fails it would leave the vessel on
        // the ideal route regardless, and a `Some` that meant "ideal" would
        // be the most misleading thing this field could hold.
        if kerotakis_core::states::SolventActivity::from_speciation(
            water.activity,
            particle_molality,
            ionic_strength,
        )
        .osmotic_coefficient
        .is_none()
        {
            return decline(
                SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                &format!(
                    "the activity is not one an osmotic model produced: a_w = {} at {particle_molality} mol/kgw",
                    water.activity
                ),
            );
        }

        let dataset = dataset_phrase(SECOND);
        let model = brine.activity_model.phrase();
        SecondaryResult {
            provenance: Some(kerotakis_core::vessel::SolventActivityProvenance {
                dataset: dataset.render(Locale::EN),
                model: model.render(Locale::EN),
                dataset_phrase: Some(dataset),
                model_phrase: Some(model),
                water_activity: water.activity,
                particle_molality,
                ionic_strength,
            }),
            disposition: SecondaryDisposition::Accepted,
        }
    }

    pub(super) fn fulfil_aqueous_pass(
        &mut self,
        vessel: &mut Vessel,
        pass: AqueousPass,
    ) -> Result<AqueousPass, SolveError> {
        if !pass.has_pending_secondary()? {
            return Err(canonical_closure_error(
                AqueousReason::QuestionMissing,
                "no queued auxiliary question to fulfil",
            ));
        }
        let question = pass.pending_secondary.as_ref().expect("checked question");
        question.validate_pose(vessel, &pass)?;
        let result = self.fulfil_secondary_question(question);
        Self::complete_secondary_result(vessel, pass, result)
    }

    pub(super) fn complete_secondary_result(
        vessel: &mut Vessel,
        mut pass: AqueousPass,
        result: SecondaryResult,
    ) -> Result<AqueousPass, SolveError> {
        if !pass.has_pending_secondary()? {
            return Err(canonical_closure_error(
                AqueousReason::QuestionMissing,
                "no queued auxiliary question to fulfil",
            ));
        }
        pass.pending_secondary
            .as_ref()
            .expect("checked question")
            .validate_pose(vessel, &pass)?;
        let question = pass.pending_secondary.take().expect("checked question");
        if result.disposition == SecondaryDisposition::Pending
            || (result.disposition == SecondaryDisposition::Accepted) != result.provenance.is_some()
        {
            return Err(canonical_closure_error(
                AqueousReason::AuxiliaryResultAuthority,
                "native auxiliary answer remained pending",
            ));
        }
        let info = vessel.solution.as_mut().ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::PrimarySolutionMissing,
                "queued auxiliary pose lost its primary solution",
            )
        })?;
        let mut provenance = info.provenance.clone().ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::PrimaryProvenanceMissing,
                "queued auxiliary pose lost its primary provenance",
            )
        })?;
        let routing = provenance.routing_phrase.clone().ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::PrimaryRoutingMissing,
                "queued primary routing lacks its native recipe",
            )
        })?;
        provenance.say_routing(secondary_routing(routing, result.provenance.as_ref()));
        info.solvent_activity = result.provenance;
        info.provenance = Some(provenance.clone());
        // The pending explanation was private. Recompose exactly the eager
        // announcement against its original routing history, before acceptance.
        pass.events
            .retain(|event| !matches!(event, Event::SolutionRouted { .. }));
        vessel.aqueous_routing_said = question.pose.aqueous_routing_said.clone();
        announce_routing(vessel, &provenance, &mut pass.events);
        pass.secondary_disposition = result.disposition;
        Ok(pass)
    }

    pub(super) fn dispatch_solve(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        input: &str,
        key: String,
    ) -> Result<(Rc<CachedSolve>, Option<String>), SolveError> {
        // Content-addressed cache: database + input string is a
        // deterministic canonicalisation of (species set, amounts, T) — same
        // state, same answer, no engine call.
        let mut coupling_failed: Option<String> = None;
        let coupling = redox_coupling(problem, db_tag);
        let coupled_problem = coupling.is_some();
        // A legacy imported cache has no proof that its pe came from a
        // bracketed electron root. Recompute that one result rather than
        // treating the old default `pe_undetermined=false` as a witness.
        let cached = if let Some(hit) = self.cache.get(&key).filter(|hit| {
            !coupled_problem
                || matches!(
                    hit.pe_authority,
                    PeAuthority::CoupledRoot | PeAuthority::CoupledUnpinned
                )
        }) {
            self.cache_hits += 1;
            Rc::clone(hit)
        } else {
            // Redox elements that equilibrate on a bench timescale are
            // coupled and pe is solved for; everything else keeps the
            // oxidation state it was added in. Which is which is curated —
            // see FAST_REDOX — because it is a claim about rates.
            // `KERO_DUMP_INPUT=1` shows the input only when the engine
            // refuses it; `=all` shows every one. A wrong answer the engine
            // was perfectly happy to give needs the same view as a refused
            // one — diffing two of these is what found the missing
            // dissolution enthalpy below.
            if env_dump_input_all() {
                eprintln!("--- PHREEQC input ---\n{input}---");
            }
            let mut carried = 1.0;
            let (out, pe_authority) = match coupling {
                Some(coupling) => match self.solve_coupled(vessel, problem, db_tag, &coupling) {
                    Ok(out) => {
                        let authority = if out.pe_undetermined || coupling.held_only {
                            PeAuthority::CoupledUnpinned
                        } else {
                            PeAuthority::CoupledRoot
                        };
                        (out, authority)
                    }
                    // A coupled solve can fail where an uncoupled one
                    // succeeds, and the reason is chemistry rather than
                    // arithmetic: iron(II) oxidised near neutral pH wants
                    // to be iron(III), which is insoluble there, and no
                    // iron hydroxide is in our registry for it to become.
                    // Falling back keeps the rest of the answer — pH,
                    // speciation, everything not about electrons — and the
                    // failure is said out loud rather than swallowed.
                    Err(e) => {
                        coupling_failed = Some(e.to_string());
                        (self.run_raw(db_tag, input)?, PeAuthority::Unwitnessed)
                    }
                },
                None => match self.run_raw(db_tag, input) {
                    Ok(out) => match self.pose_from_the_solid_side(vessel, problem, db_tag, &out) {
                        Some(answer) => answer,
                        None => (out, open_oxygen_pe_authority(vessel, db_tag, input)),
                    },
                    // A refusal may be about how the question was posed
                    // rather than about the chemistry. Ask it the other way
                    // round — most of the salt as solid, dissolving to
                    // saturation — before accepting the failure.
                    //
                    // Read back against the *original* problem, so the
                    // precipitation the vessel is told about is measured
                    // from the solid it actually had, not from the solid we
                    // invented to make the question answerable.
                    // With no solid to take the excess, the strongest
                    // solution it does answer stands in.
                    Err(e) => {
                        let from_solid = condense_supersaturated(problem).and_then(|recast| {
                            let input = build_input(vessel, &recast, db_tag);
                            let out = self.run_raw(db_tag, &input).ok()?;
                            Some((out, open_oxygen_pe_authority(vessel, db_tag, &input)))
                        });
                        match from_solid {
                            Some(answer) => answer,
                            None => {
                                let (out, authority, factor) = self
                                    .pose_from_within_reach(vessel, problem, db_tag)
                                    .ok_or(e)?;
                                carried = factor;
                                (out, authority)
                            }
                        }
                    }
                },
            };
            let mut speciation = numerical_species_distribution(&out.report, &out.selected)?;
            if carried != 1.0 {
                for species in speciation.iter_mut().filter(|s| s.name != "H2O") {
                    species.molality *= carried;
                    species.activity *= carried;
                }
            }
            let cached = Rc::new(CachedSolve {
                pe_determined: !out.pe_undetermined && pe_authority != PeAuthority::CoupledUnpinned,
                pe_authority,
                rows: out.selected,
                speciation,
                saturation: parse_saturation_indices(&out.report),
                redox_adjusted: out.report.contains("Adjusted to redox equilibrium"),
            });
            if self.cache.len() >= 10_000 {
                self.cache.clear(); // simple bound; refine when profiling says so
            }
            // A failed coupled root has a real warning on this route. Do
            // not cache its raw fallback without that warning and let a
            // later hit silently turn the fallback into a coupled success.
            if coupling_failed.is_none() {
                self.cache.insert(key, Rc::clone(&cached));
            }
            cached
        };
        Ok((cached, coupling_failed))
    }

    /// A solution too strong for the engine to converge on: the answer for
    /// the same solute in more water, carried back to the water there is, and
    /// the factor by which everything dissolved is stronger than in it.
    ///
    /// How the solute divides between its species changes little out here,
    /// where hardly any water is left free. Boiling point and heat of
    /// dilution are read off measurements elsewhere (`electrolyte.rs`), and
    /// `activity_range` withdraws the pH. Not for anything that may leave as
    /// a solid or a gas: added water would keep it in solution. A trace of a
    /// gas from the air does not count where, as strong as it is, it would
    /// still not come out.
    pub(super) fn pose_from_within_reach(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
    ) -> Option<(SolveOutput, PeAuthority, f64)> {
        let of_the_air = |(name, moles, _): &(String, f64, f64)| {
            *moles <= 0.0 && problem.external_gases.iter().any(|gas| gas.phase == *name)
        };
        if problem.kgw <= 0.0
            || !problem.phases.iter().all(of_the_air)
            || !problem.gases.is_empty()
            || !problem.surfaces.is_empty()
            || !problem.exchanges.is_empty()
            || !problem.solid_solutions.is_empty()
        {
            return None;
        }
        let strongest = problem.totals.iter().map(|(_, n)| *n).fold(0.0, f64::max) / problem.kgw;
        for reach in [20.0, 16.0, 12.0, 8.0] {
            if reach >= strongest {
                continue;
            }
            let factor = strongest / reach;
            let mut weaker = problem.clone();
            weaker.kgw *= factor;
            let input = build_input(vessel, &weaker, db_tag);
            let Ok(mut out) = self.run_raw(db_tag, &input) else {
                continue;
            };
            // What a gas is made of in solution may be two ions, and each is
            // stronger by the factor.
            let saturation = parse_saturation_indices(&out.report);
            let stays = |(name, _, target): &(String, f64, f64)| {
                saturation
                    .iter()
                    .find(|(phase, _)| phase == name)
                    .is_none_or(|(_, index)| index + 2.0 * factor.log10() < *target)
            };
            if !weaker.phases.iter().all(stays) {
                return None;
            }
            strengthen(
                &mut out.selected,
                &problem.elements,
                factor,
                weaker.kgw - problem.kgw,
            )?;
            let authority = open_oxygen_pe_authority(vessel, db_tag, &input);
            return Some((out, authority, factor));
        }
        None
    }

    /// A second opinion on an answer far beyond the model's fit, started from
    /// the solid. `None` when the first answer stands.
    pub(super) fn pose_from_the_solid_side(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        first: &SolveOutput,
    ) -> Option<(SolveOutput, PeAuthority)> {
        let strength = secondary_ionic_strength(&first.selected).ok()?;
        if strength <= FAR_BEYOND_THE_FIT {
            return None;
        }
        let recast = pose_as_solid(problem, 0.1)?;
        let input = build_input(vessel, &recast, db_tag);
        let second = self.run_raw(db_tag, &input).ok()?;
        let nearer = secondary_ionic_strength(&second.selected).ok()? < 0.99 * strength;
        nearer.then(|| {
            let authority = open_oxygen_pe_authority(vessel, db_tag, &input);
            (second, authority)
        })
    }
}
