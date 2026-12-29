//! PHREEQC engine driver, coupled pe bisection, solve caching, and path comparisons.

use super::*;

impl PhreeqcEquilibrator {
    /// Install an outside solver. See [`SolveOutput`].
    pub fn set_hook(&mut self, hook: SolveHook) {
        self.hook = Some(hook);
    }

    /// Run one input and hand back the engine's two outputs.
    ///
    /// The single place the linked engine and an attached outside one are
    /// told apart, so everything above this — routing, the redox
    /// bisection, the caching — is written once and behaves identically in
    /// a terminal and in a browser tab.
    /// The instance an input runs on: one that redefines species gets the
    /// instance of exactly those redefinitions — see the field docs.
    #[cfg(feature = "engine")]
    pub(super) fn engine_for(
        &mut self,
        db_tag: &str,
        input: &str,
    ) -> Result<&mut Phreeqc, SolveError> {
        let definitions = species_redefinitions(input);
        if !definitions.is_empty() {
            let key = (db_tag.to_string(), definitions);
            let entry = match self.redefined.iter().position(|(held, _)| *held == key) {
                Some(index) => self.redefined.remove(index),
                None => {
                    let engine =
                        load_native_database(db_tag).map_err(|e| SolveError::NotConverged {
                            reason: Some(Box::new(
                                AqueousReason::PinnedInstanceLoadFailed.phrase(),
                            )),
                            solver: "phreeqc-aqueous".to_string(),
                            detail: format!("could not load a pinned engine instance: {e}"),
                        })?;
                    if self.redefined.len() >= REDEFINED_INSTANCES {
                        self.redefined.remove(0);
                    }
                    (key, engine)
                }
            };
            self.redefined.push(entry);
            Ok(&mut self.redefined.last_mut().expect("just pushed").1)
        } else if db_tag == "sit" {
            if self.sit.is_none() {
                self.sit =
                    Some(
                        load_native_database("sit").map_err(|e| SolveError::NotConverged {
                            reason: Some(Box::new(
                                AqueousReason::ComponentNamespaceUnavailable.phrase(),
                            )),
                            solver: "phreeqc-aqueous".to_string(),
                            detail: format!("could not load the sit.dat engine instance: {e}"),
                        })?,
                    );
            }
            Ok(self.sit.as_mut().expect("just created"))
        } else {
            Ok(match db_tag {
                "minteq.v4" => &mut self.organic,
                "pitzer" => &mut self.brine,
                _ => &mut self.inorganic,
            })
        }
    }

    pub(crate) fn run_raw(&mut self, db_tag: &str, input: &str) -> Result<SolveOutput, SolveError> {
        self.engine_calls += 1;
        let namespace = crate::native_namespace::database(db_tag).map_err(|detail| {
            SolveError::NotConverged {
                reason: Some(Box::new(
                    AqueousReason::ComponentNamespaceUnavailable.phrase(),
                )),
                solver: "phreeqc-component-isolation".into(),
                detail,
            }
        })?;
        let native_input = crate::native_namespace::input(namespace, input);
        #[cfg(feature = "engine")]
        {
            let engine = self.engine_for(db_tag, input)?;
            engine
                .run(RESET_NUMBERED_REACTANTS)
                .map_err(|e| SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::ReusedEngineResetFailed.phrase())),
                    solver: "phreeqc-aqueous".to_string(),
                    detail: format!("could not reset reused IPhreeqc state: {e}"),
                })?;
            let mut outcome = engine.run(&native_input);
            // `pH 7 charge` makes pH the charge-balancing unknown; 7 is only
            // Newton's starting estimate. A strongly hydrolysing salt (Na2S:
            // S2-/HS- at pH ~12.5) can leave that start outside the basin of
            // convergence for the initial solution. The answer is still set
            // by charge balance, so on that specific refusal retry the same
            // question from alkaline and then acidic starting estimates.
            // Converged inputs never reach this, so nothing else moves.
            let initial_refused = outcome.as_ref().is_err_and(|first| {
                first
                    .to_string()
                    .contains("Model failed to converge for initial solution")
            });
            if initial_refused && input.contains(INITIAL_PH_ESTIMATE_LINE) {
                for start in ALTERNATE_INITIAL_PH_LINES {
                    let retry = crate::native_namespace::input(
                        namespace,
                        &input.replacen(INITIAL_PH_ESTIMATE_LINE, start, 1),
                    );
                    engine
                        .run(RESET_NUMBERED_REACTANTS)
                        .map_err(|e| SolveError::NotConverged {
                            reason: Some(Box::new(AqueousReason::ReusedEngineResetFailed.phrase())),
                            solver: "phreeqc-aqueous".to_string(),
                            detail: format!("could not reset reused IPhreeqc state: {e}"),
                        })?;
                    if engine.run(&retry).is_ok() {
                        outcome = Ok(());
                        break;
                    }
                }
            }
            // Still refused: the same question in smaller Newton steps. The
            // equations and the convergence tolerance stay as they are, so an
            // answer found this way is the answer, only reached slower. In a
            // new instance, because failed attempts leave their guesses
            // behind and those can spoil the next one.
            if initial_refused && outcome.is_err() {
                let slower = load_native_database(db_tag).and_then(|mut fresh| {
                    fresh.run(SMALL_NEWTON_STEPS)?;
                    fresh.run(&native_input)?;
                    Ok(fresh)
                });
                if let Ok(fresh) = slower {
                    return Ok(SolveOutput {
                        pe_undetermined: false,
                        selected: crate::native_namespace::selected(
                            namespace,
                            fresh.selected_output(),
                        ),
                        report: crate::native_namespace::report(namespace, &fresh.output_string()),
                    });
                }
            }
            outcome.map_err(|e| {
                // The input is the whole question; when the engine refuses
                // it, being able to see it is the difference between a
                // diagnosis and a guess.
                if env_dump_input() {
                    eprintln!("--- PHREEQC input that failed ---\n{native_input}---");
                }
                SolveError::NotConverged {
                    reason: None,
                    solver: "phreeqc-aqueous".to_string(),
                    detail: e.to_string(),
                }
            })?;
            Ok(SolveOutput {
                pe_undetermined: false,
                selected: crate::native_namespace::selected(namespace, engine.selected_output()),
                report: crate::native_namespace::report(namespace, &engine.output_string()),
            })
        }
        #[cfg(not(feature = "engine"))]
        {
            let Some(hook) = self.hook.as_mut() else {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::CacheMiss.phrase())),
                    solver: "phreeqc-aqueous (cache-only build)".to_string(),
                    detail: "this state is not in the shipped results and there is no solver here to compute it".to_string(),
                });
            };
            let mut output = hook(db_tag, &native_input).map_err(|e| SolveError::NotConverged {
                reason: None,
                solver: "phreeqc-aqueous (external engine)".to_string(),
                detail: e,
            })?;
            output.selected = crate::native_namespace::selected(namespace, output.selected);
            output.report = crate::native_namespace::report(namespace, &output.report);
            Ok(output)
        }
    }

    /// Solve the vessel with its redox elements *coupled*: find the
    /// electron activity at which the electrons that went in are the
    /// electrons that come out.
    ///
    /// Naming an oxidation state pins that element in its own mass balance,
    /// so an oxidant and a reductant entered that way never react. Removing
    /// the tags lets them react but leaves pe undetermined — and pe is
    /// exactly what the electron budget fixes. Σ(oxidation × moles) rises
    /// monotonically with pe, so this is a bisection, and it is the same
    /// move `equilibrate_hp` makes when it bisects temperature to conserve
    /// enthalpy.
    pub(super) fn solve_coupled(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        coupling: &RedoxCoupling,
    ) -> Result<SolveOutput, SolveError> {
        // pe outside roughly −12..22 is past the stability field of water
        // at any pH, so nothing chemical lives there.
        // Bracketed by the stability field of water rather than by
        // arithmetic convenience. Above about pe 17 water itself is being
        // oxidised and chloride goes with it, which is where the solver
        // starts refusing — and a bracket that reaches into that region
        // lets a run of failures march the search into it.
        const FULL: (f64, f64) = (-10.0, WATER_OXIDATION_PE_CEILING);
        // The tolerance the balance is finally judged by.
        let residual_tol = 1e-9_f64.max(ELECTRON_BALANCE_SHARE * coupling.scale);
        // The precision a bracketed root is located to, which is a
        // different thing. Stopping the moment the verdict tolerance was
        // met (OPT-7) returned a root anywhere inside it, at a point that
        // depended on the search path — and the warm start moves the path
        // on every pass of the thermal fixed point. Iron(II) titrated with
        // permanganate in 1 mL steps then failed "coupled aqueous
        // temperature did not converge within 64 passes" at 17 mL: each
        // pass accepted an electron balance off by up to 1.4e-6 mol (1e-4
        // of the inventory), the reaction heat that carries moved T by
        // ~1e-4 K from pass to pass, and the 1e-6 K thermal tolerance could
        // never be met — no oscillation, just an inner solve far coarser
        // than the outer one it feeds. The same slack was also booked: the
        // next step's electron target was the previous answer's sum, so the
        // ledger drifted by the residual every addition. A root is
        // therefore located until the residual is negligible beside the
        // inventory (false position makes that a few evaluations), and the
        // verdict is still judged by `residual_tol`.
        let root_tol = 1e-15_f64.max(1e-11 * coupling.scale);
        // Above the water ceiling only when an oxidant the bench holds
        // kinetically inert toward water is what is in excess (see
        // `WATER_INERT_OXIDANTS`); otherwise the bracket is the
        // stability field of water, as before.
        let top = coupling
            .water_inert_ceiling
            .filter(|_| {
                // A gas may stand by if it takes no electrons here: carbon
                // dioxide from the room, not oxygen, whose reaction the
                // search above the ceiling holds.
                let inert = |phase: &str| !matches!(phase, "O2(g)" | "H2(g)");
                problem.gases.iter().all(|(phase, ..)| inert(phase))
                    && problem.external_gases.iter().all(|gas| inert(&gas.phase))
                    && !problem
                        .phases
                        .iter()
                        .any(|(name, ..)| name == ATMOSPHERIC_OXYGEN)
            })
            .unwrap_or(FULL.1);
        // Warm start (OPT-7): across the temperature fixed point's
        // iterations the pe root barely moves, so a narrow window around
        // the last *bracketed* answer usually contains it. The narrow pass
        // must prove itself by the same two standards as any other — root
        // seen from both sides, residual paid — and anything less falls
        // back to the full bracket, so refusals and undetermined-pe
        // verdicts are only ever pronounced on the full-bracket evidence
        // they were designed for.
        let search = match self.warm_pe.filter(|pe| pe - 0.75 < top) {
            Some(pe) => {
                let warm = self.bisect_pe(
                    vessel,
                    problem,
                    db_tag,
                    coupling,
                    (pe - 0.75).max(FULL.0),
                    (pe + 0.75).min(top),
                    root_tol,
                )?;
                let warm_residual = warm
                    .last_sum
                    .map_or(f64::INFINITY, |s| (s - coupling.target).abs());
                if warm.saw_below
                    && warm.saw_above
                    && !warm.unpoised
                    && warm_residual <= residual_tol
                {
                    warm
                } else {
                    self.bisect_pe(vessel, problem, db_tag, coupling, FULL.0, FULL.1, root_tol)?
                }
            }
            None => self.bisect_pe(vessel, problem, db_tag, coupling, FULL.0, FULL.1, root_tol)?,
        };
        // The balance's root lies above the water ceiling: every trial
        // found too few electrons on the oxidant side even at pe 17, which
        // is what an oxidant left over after the reductant ran out looks
        // like. Where that oxidant is kinetically inert toward water, its
        // excess stays oxidised and the root is a real, higher potential —
        // the purple of permanganate past the end point of a titration.
        // The search continues above the ceiling with water's own
        // oxidation held out of the solve (`build_input_at`).
        // Not where the balance is met already: with every element in its
        // highest or lowest state (chromate beside manganese(II)) nothing is
        // left over, and up there the search only made permanganate.
        let met = search.last_sum.is_some_and(|sum| {
            (sum - coupling.target).abs() <= ELECTRON_BALANCE_MET * coupling.scale
        });
        let search = if top > FULL.1 && search.saw_below && !search.saw_above && !met {
            let above = self.bisect_pe(vessel, problem, db_tag, coupling, FULL.1, top, root_tol)?;
            // Electrons a coupled element carries into a solid (iron(III)
            // hydroxide once an acid-starved flask's pH climbs) are part of
            // the balance (`solid_oxidation_delta`), so an above-ceiling root
            // is taken on the same books as any other.
            if above.best.is_some() {
                PeSearch {
                    saw_below: true,
                    ..above
                }
            } else {
                search
            }
        } else {
            search
        };
        let PeSearch {
            best,
            last_sum,
            saw_below,
            saw_above,
            unpoised,
            mid,
        } = search;
        // A narrowed bracket is not a struck balance. When the root lies
        // outside the water-stability window the interval simply collapses
        // onto an edge, and the last trial — an ordinary-looking
        // distribution — was being returned as though it were the answer.
        //
        // Excess oxidant is what does this. 0.0015 mol of permanganate
        // against 0.005 mol of iron(II) needs 0.0075 mol of electrons and
        // the iron can supply 0.005; the missing 0.0025 mol would have to
        // come from oxidising the water itself. (Chloride would go too, but
        // it is not what decides this: the same beaker made up with sulfuric
        // acid instead of hydrochloric is refused with an identical 2.500e-3
        // residual.) PHREEQC will do exactly
        // that, but the bench does not carry the oxygen it makes, so the
        // books came out 12% short while the beaker reported every last
        // manganese as Mn(II) — a colourless answer to the one titration
        // whose entire point is that the excess stays purple.
        //
        // Refusing here is the honest move and it costs nothing: the stack
        // carries on past a solver that declines, and the vessel is
        // reported as unmodelled rather than as solved.
        let residual = last_sum.map_or(f64::INFINITY, |sum| (sum - coupling.target).abs());
        if residual > residual_tol {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(if last_sum.is_some() {
                    AqueousReason::RedoxBalanceOutsideWater.phrase()
                } else {
                    AqueousReason::RedoxReadbackUnavailable.phrase()
                })),
                solver: "phreeqc-aqueous (redox)".to_string(),
                detail: format!(
                    "no electron activity in the stability field of water balances this \
                     beaker: {residual:.3e} mol of electron-equivalents are \
                     unaccounted for out of {:.3e}. An oxidant in excess of what \
                     the reductants can supply has to take its remaining electrons \
                     from the solvent itself, which this bench does not model",
                    coupling.scale,
                ),
            });
        }
        // The balance can be struck without pe being pinned by it.
        //
        // At exact equivalence both couple members are spent, so the sum is
        // flat in pe and approaches the target asymptotically instead of
        // crossing it: 1.699941e-2, 1.699992e-2, 1.699999e-2 against a
        // target of 1.7e-2, never once on the other side. The root is at
        // infinite pe — the last trace of iron(II) is only consumed in the
        // limit — so the search marches to the top of the bracket and the
        // residual there is a passing 1e-8.
        //
        // Reporting that as "pe 17.00 (+1.006 V)" would be publishing the
        // bracket ceiling as a measurement, which is the same fault the
        // residual check was added to remove, wearing a convergence as a
        // disguise. The distribution is right and is kept; the potential is
        // withheld, because at equivalence a redox potential genuinely is
        // undefined — that steepness is why the endpoint is detectable at
        // all.
        let rc = best.ok_or_else(|| SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::RedoxSearchDidNotConverge.phrase())),
            solver: "phreeqc-aqueous (redox)".to_string(),
            detail: "the electron balance did not converge".to_string(),
        })?;
        let mut out = Rc::unwrap_or_clone(rc);
        out.pe_undetermined = unpoised || !(saw_below && saw_above);
        if !out.pe_undetermined {
            // Only a genuinely bracketed root seeds the next warm start; an
            // asymptotic equivalence point has no pe worth starting from.
            self.warm_pe = Some(mid);
        }
        Ok(out)
    }

    /// One bisection pass of the electron-balance search over `[lo, hi]`.
    ///
    /// Returns what it saw and leaves the judging — was the balance
    /// struck, was the root bracketed — to `solve_coupled`, so the warm
    /// and full brackets are held to identical standards.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bisect_pe(
        &mut self,
        vessel: &Vessel,
        problem: &Problem,
        db_tag: &str,
        coupling: &RedoxCoupling,
        mut lo: f64,
        mut hi: f64,
        residual_tol: f64,
    ) -> Result<PeSearch, SolveError> {
        let mut best: Option<Rc<SolveOutput>> = None;
        let mut last_sum: Option<f64> = None;
        // Whether the residual was ever seen on both sides of zero. A
        // bisection that only ever approaches from one side never bracketed
        // a root: it walked to an edge, and the edge is not a measurement.
        let (mut saw_below, mut saw_above) = (false, false);
        let mut mid = 0.5 * (lo + hi);
        let mut interior_probe: u32 = 1;
        // Residuals (sum − target) at `lo` and `hi`, once a trial has been
        // seen there, for false position; and which side moved last, for
        // the Illinois weighting that stops one stale end from pinning it.
        let (mut r_lo, mut r_hi): (Option<f64>, Option<f64>) = (None, None);
        let mut last_side: Option<bool> = None;
        let mut unpoised = false;
        // Failed evaluations have no residual sign. Keep the valid bounds
        // unchanged and try dyadic interior points: midpoint, quarters,
        // eighths, sixteenths. Both sides of a numerical hole are explored.
        // Reset to the midpoint after each successful bound update. The
        // total evaluation budget and per-interval probe budget are bounded.
        for _ in 0..68 {
            let level = 31 - interior_probe.leading_zeros();
            let denominator = 1_u32 << (level + 1);
            let numerator = 2 * (interior_probe - (1_u32 << level)) + 1;
            let mut trial_pe = lo + (hi - lo) * numerator as f64 / denominator as f64;
            // Once the root is bracketed, the electron sum is a smooth
            // monotone function of pe and false position homes in on it in
            // a handful of evaluations where halving needs dozens. A
            // proposal hugging either end falls back to the midpoint, and
            // a failed evaluation always does (`interior_probe`).
            if let (1, Some(a), Some(b)) = (interior_probe, r_lo, r_hi) {
                if a < 0.0 && b > 0.0 {
                    let proposal = lo + (hi - lo) * (-a / (b - a));
                    let margin = 1e-3 * (hi - lo);
                    if proposal.is_finite() && proposal > lo + margin && proposal < hi - margin {
                        trial_pe = proposal;
                    }
                }
            }
            let input = build_input_at(vessel, problem, db_tag, Some((trial_pe, coupling)));
            let Ok(out) = self.run_trial(db_tag, &input) else {
                if interior_probe == 15 {
                    break;
                }
                interior_probe += 1;
                continue;
            };
            // The totals are per kg of the *solved* water (`mass_H2O`), which
            // the reaction itself changes: permanganate reduction makes
            // water and a precipitating hydroxide takes it, so converting
            // them with the input water mass mixes two bases in one sum.
            let solved_kgw = solved_water_kg(&out.selected).unwrap_or(problem.kgw);
            let Some(sum) =
                oxidation_sum(&out.selected, &coupling.columns, solved_kgw).and_then(|dissolved| {
                    solid_oxidation_delta(&out.selected, &problem.phases, &coupling.columns)
                        .map(|solid| dissolved + solid)
                })
            else {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::RedoxTotalsMissing.phrase())),
                    solver: "phreeqc-aqueous (redox)".to_string(),
                    detail: "the coupled run reported no oxidation-state totals".to_string(),
                });
            };
            mid = trial_pe;
            interior_probe = 1;
            if env_redox() {
                eprintln!("  pe={mid:.3} sum={sum:.6e} target={:.6e}", coupling.target);
            }
            // Where everything is already in its highest (or lowest) state, the
            // balance is met by a moderate pe and flat beyond it: its exact root
            // is at infinity, or set by traces. Chasing it ran to the ceiling,
            // where the engine makes oxygen by the mole per kilogram and no two
            // passes agree. Such a balance is met, and has no pe of its own.
            let off = (sum - coupling.target).abs();
            let steady =
                last_sum.is_some_and(|before| (sum - before).abs() <= 1e-9 * coupling.scale);
            unpoised = !holds_a_couple(&out.selected, &coupling.columns)
                && (off <= ELECTRON_BALANCE_MET * coupling.scale
                    || (steady && off <= ELECTRON_BALANCE_SHARE * coupling.scale));
            last_sum = Some(sum);
            best = Some(out);
            let residual = sum - coupling.target;
            let below = residual < 0.0;
            if below {
                saw_below = true;
                lo = mid;
                r_lo = Some(residual);
                if last_side == Some(true) {
                    r_hi = r_hi.map(|r| 0.5 * r);
                }
            } else {
                saw_above = true;
                hi = mid;
                r_hi = Some(residual);
                if last_side == Some(false) {
                    r_lo = r_lo.map(|r| 0.5 * r);
                }
            }
            last_side = Some(below);
            // Residual break: `residual_tol` is the root precision the
            // caller asked for (`solve_coupled`'s `root_tol`), much finer
            // than the tolerance the balance is judged by, so the answer
            // does not depend on where the search happened to start.
            if (sum - coupling.target).abs() <= residual_tol {
                break;
            }
            if unpoised {
                break;
            }
            if hi - lo < 1e-9 {
                break;
            }
        }
        Ok(PeSearch {
            best,
            last_sum,
            saw_below,
            saw_above,
            unpoised,
            mid,
        })
    }

    /// Whether this equilibrator can compute a state nobody pre-computed.
    pub fn can_solve(&self) -> bool {
        cfg!(feature = "engine") || self.hook.is_some()
    }
}

impl PhreeqcEquilibrator {
    #[cfg(feature = "engine")]
    pub fn new() -> Result<Self, PhreeqcError> {
        // Crystallisation on cooling is charged at the same dissolution
        // enthalpy this stack's heat balance uses (#867 `solid_route`).
        crate::enthalpy::register_crystallisation_pricer();
        let mut inorganic = load_native_database("wateq4f")?;
        let mut organic = load_native_database("minteq.v4")?;
        let mut brine = load_native_database("pitzer")?;
        // Asked once, of each dataset, rather than written down by us. A
        // dataset that declines to answer simply contributes no
        // neutralisation heat, which is the state the bench was in before.
        let mut neutralisation = std::collections::HashMap::new();
        for (tag, engine) in [
            ("wateq4f", &mut inorganic),
            ("minteq.v4", &mut organic),
            ("pitzer", &mut brine),
        ] {
            if let Some(dh) = neutralisation_enthalpy(engine) {
                neutralisation.insert(tag.to_string(), dh);
            }
        }
        Ok(PhreeqcEquilibrator {
            inorganic,
            organic,
            brine,
            redefined: Vec::new(),
            sit: None,
            cache: std::collections::HashMap::new(),
            cache_hits: 0,
            trial_cache: std::collections::HashMap::new(),
            trial_cache_hits: 0,
            solvent_activity_engine_calls: 0,
            solvent_activity_cache_hits: 0,
            warm_pe: None,
            engine_calls: 0,
            hook: None,
            neutralisation,
            last_heat_unpriced: None,
            last_heat_paid_elsewhere: false,
            unpriced_bound_refused: None,
        })
    }

    /// A cache-only equilibrator: no engine, answers come from shipped
    /// results. This is the wasm/mobile path where a C++ library cannot be
    /// linked — and the honest failure mode is a stated cache miss, never a
    /// guess.
    #[cfg(not(feature = "engine"))]
    pub fn new() -> Result<Self, PhreeqcError> {
        // Crystallisation on cooling is charged at the same dissolution
        // enthalpy this stack's heat balance uses (#867 `solid_route`).
        crate::enthalpy::register_crystallisation_pricer();
        Ok(PhreeqcEquilibrator {
            cache: std::collections::HashMap::new(),
            cache_hits: 0,
            trial_cache: std::collections::HashMap::new(),
            trial_cache_hits: 0,
            solvent_activity_engine_calls: 0,
            solvent_activity_cache_hits: 0,
            warm_pe: None,
            engine_calls: 0,
            hook: None,
            neutralisation: std::collections::HashMap::new(),
            last_heat_unpriced: None,
            last_heat_paid_elsewhere: false,
            unpriced_bound_refused: None,
        })
    }

    /// Cache hits so far (content-addressed on the canonical PHREEQC input,
    /// which is a deterministic function of the vessel state).
    pub fn cache_hits(&self) -> usize {
        self.cache_hits
    }

    /// Raw engine invocations since construction. This is OPT-7's
    /// measurement: a coupled equilibration used to cost up to ~272 of
    /// these; the trial cache, the warm-started bracket and the residual
    /// break exist to shrink this number, and a test holds the budget.
    pub fn engine_calls(&self) -> usize {
        self.engine_calls
    }

    /// Bisection trials answered from the trial cache instead of the
    /// engine.
    pub fn trial_cache_hits(&self) -> usize {
        self.trial_cache_hits
    }

    /// Solvent-activity second opinions that reached the engine, and ones
    /// answered from the content-addressed cache.
    ///
    /// The pair is the measurement, not the first number alone. The lean
    /// problem this feature poses drops everything about a vessel that does
    /// not change its solution's composition, so two steps that differ only
    /// in how much undissolved solid is at the bottom ask the same solvent
    /// question and the second is free — and the ratio here is how anyone
    /// checks that claim instead of believing it.
    pub fn solvent_activity_solves(&self) -> (usize, usize) {
        (
            self.solvent_activity_engine_calls,
            self.solvent_activity_cache_hits,
        )
    }

    /// One bisection trial, answered from the trial cache when the exact
    /// same question was asked before. Only the coupled search comes
    /// through here: its trials are the repetitive traffic. The main
    /// content-addressed cache stays where it is — it caches *parsed*
    /// results one level up.
    pub(super) fn run_trial(
        &mut self,
        db_tag: &str,
        input: &str,
    ) -> Result<Rc<SolveOutput>, SolveError> {
        let key = (db_tag.to_string(), input.to_string());
        if let Some(hit) = self.trial_cache.get(&key) {
            self.trial_cache_hits += 1;
            return Ok(Rc::clone(hit));
        }
        let out = Rc::new(self.run_raw(db_tag, input)?);
        if self.trial_cache.len() >= 2048 {
            self.trial_cache.clear();
        }
        self.trial_cache.insert(key, Rc::clone(&out));
        Ok(out)
    }

    /// Export the cache for shipping (PLAN.md: pre-warmed cache — every
    /// vessel state reachable in the curated lessons computed at build time,
    /// so guided content never waits for a solver, on any device).
    pub fn export_cache(&self) -> CacheData {
        let mut neutralisation_kj_per_mol: Vec<_> = self
            .neutralisation
            .iter()
            .map(|(database, enthalpy)| (database.clone(), *enthalpy))
            .collect();
        neutralisation_kj_per_mol.sort_by(|a, b| a.0.cmp(&b.0));
        CacheData {
            entries: self
                .cache
                .iter()
                .map(|(k, c)| CacheEntry {
                    key: k.clone(),
                    rows: c.rows.clone(),
                    species: c.speciation.clone(),
                    saturation: c.saturation.clone(),
                    redox_adjusted: c.redox_adjusted,
                    pe_undetermined: !c.pe_determined,
                    pe_authority: c.pe_authority,
                })
                .collect(),
            neutralisation_kj_per_mol,
        }
    }

    /// Load a pre-warmed cache. Entries already present are kept.
    pub fn import_cache(&mut self, data: CacheData) -> usize {
        let before = self.cache.len();
        for mut e in data.entries {
            // A serialized witness must agree with the old endpoint bit.
            // An absent witness is valid old JSON, but never proves pe.
            if (matches!(
                e.pe_authority,
                PeAuthority::CoupledRoot | PeAuthority::OpenOxygen
            ) && e.pe_undetermined)
                || (e.pe_authority == PeAuthority::CoupledUnpinned && !e.pe_undetermined)
            {
                continue;
            }
            // New canonical inputs demand numerical water activity on import
            // too. Legacy keys remain distinct and cannot answer these inputs.
            let numerical = e.key.lines().any(|line| line.trim() == "-activities H2O")
                || e.rows
                    .first()
                    .is_some_and(|header| header.iter().any(|name| name == "la_H2O"));
            if numerical && apply_numerical_water_activity(&mut e.species, &e.rows).is_err() {
                continue;
            }
            let census = e
                .key
                .lines()
                .any(|line| line.trim() == "-headings particle_molality")
                || e.rows
                    .first()
                    .is_some_and(|header| header.iter().any(|name| name == "particle_molality"));
            if census && numerical_particle_molality(&e.rows).is_err() {
                continue;
            }
            self.cache.entry(e.key).or_insert_with(|| {
                Rc::new(CachedSolve {
                    rows: e.rows,
                    speciation: e.species,
                    saturation: e.saturation,
                    redox_adjusted: e.redox_adjusted,
                    pe_determined: !e.pe_undetermined,
                    pe_authority: e.pe_authority,
                })
            });
        }
        for (database, enthalpy) in data.neutralisation_kj_per_mol {
            self.neutralisation.entry(database).or_insert(enthalpy);
        }
        self.cache.len() - before
    }

    /// How many results are cached.
    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    #[cfg(feature = "engine")]
    /// Answer the same question from **every** dataset that can express it,
    /// so the paths can be compared rather than one being asserted
    /// (PLAN.md: offer different paths, be open about where each came from).
    ///
    /// Datasets that lack an element or a phase the problem needs are
    /// reported as such rather than silently skipped — a dataset declining
    /// to answer is itself information.
    pub fn compare_paths(&mut self, vessel: &Vessel) -> Vec<PathResult> {
        let Some(problem) = partition(vessel) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for db_tag in derived::DB_TAGS {
            let idx = derived::index_for(db_tag);
            let missing: Vec<String> = problem
                .elements
                .iter()
                .filter(|el| !idx.has_element(el))
                .cloned()
                .collect();
            if !missing.is_empty() {
                out.push(PathResult::new(
                    db_tag,
                    idx.activity_model,
                    PathOutcome::CannotExpress {
                        missing_elements: missing,
                    },
                ));
                continue;
            }
            let scoped = match comparison_problem(&problem, db_tag) {
                Ok(scoped) => scoped,
                Err(missing_phases) => {
                    out.push(PathResult::new(
                        db_tag,
                        idx.activity_model,
                        PathOutcome::CannotExpressPhases { missing_phases },
                    ));
                    continue;
                }
            };
            let input = build_input(vessel, &scoped, db_tag);
            let engine = match self.engine_for(db_tag, &input) {
                Ok(engine) => engine,
                Err(e) => {
                    out.push(PathResult::new(
                        db_tag,
                        idx.activity_model,
                        PathOutcome::Failed {
                            detail: e.to_string(),
                        },
                    ));
                    continue;
                }
            };
            let outcome = match engine
                .run(RESET_NUMBERED_REACTANTS)
                .and_then(|()| engine.run(&input))
            {
                Err(e) => PathOutcome::Failed {
                    detail: e.to_string(),
                },
                Ok(()) => {
                    let rows = engine.selected_output();
                    let value = |col: &str| -> Option<f64> {
                        let i = rows.first()?.iter().position(|h| h == col)?;
                        rows.last()?.get(i)?.parse().ok()
                    };
                    match (value("pH"), value("mu")) {
                        (Some(ph), Some(mu)) => PathOutcome::Solved {
                            ph,
                            ionic_strength: mu,
                            phases: scoped
                                .phases
                                .iter()
                                .filter_map(|(name, ..)| value(name).map(|m| (name.clone(), m)))
                                .collect(),
                        },
                        _ => PathOutcome::Failed {
                            detail: "expected columns missing from the result".to_string(),
                        },
                    }
                }
            };
            out.push(PathResult::new(db_tag, idx.activity_model, outcome));
        }
        out
    }
}

/// A comparison may omit unavailable zero-inventory precipitation candidates.
/// Positive supplied solids must use the same reviewed phase admission as the
/// direct solver, or the dataset must decline to compare this inventory.
#[cfg(any(feature = "engine", test))]
pub(super) fn comparison_problem(problem: &Problem, db_tag: &str) -> Result<Problem, Vec<String>> {
    let mut scoped = problem.clone();
    scoped.phases.clear();
    let mut missing = Vec::new();
    // Preserve the direct solver's native-only domain for coupled redox and
    // typed surfaces. Comparison must not introduce an untracked solid pool.
    let native_only = redox_coupling_totals(&phase_inclusive_totals(problem), db_tag).is_some()
        || !problem.surfaces.is_empty();
    for (name, moles, si) in &problem.phases {
        let admitted = if native_only {
            derived::index_for(db_tag)
                .has_phase(name)
                .then_some(name.as_str())
        } else {
            posed_phase(name, db_tag)
        };
        if let Some(posed) = admitted {
            scoped.phases.push((posed.to_string(), *moles, *si));
        } else if *moles > 0.0 {
            missing.push(name.clone());
        }
    }
    if missing.is_empty() {
        Ok(scoped)
    } else {
        missing.sort();
        missing.dedup();
        Err(missing)
    }
}
