use super::*;

impl PhreeqcEquilibrator {
    #[allow(clippy::type_complexity)]
    pub(super) fn readback_raw_values(
        &self,
        problem: &Problem,
        db_tag: &str,
        rows: &[Vec<String>],
        value: &dyn Fn(&str) -> Option<f64>,
    ) -> Result<
        (
            f64,
            Vec<SurfaceSites>,
            Vec<ExchangeSites>,
            Vec<SolidSolution>,
            Vec<(String, f64)>,
            Vec<(String, f64)>,
            BTreeMap<String, Vec<(&'static str, f64)>>,
        ),
        SolveError,
    > {
        // Read back: element totals (mol/kgw) and phase amounts (mol).
        // Molalities are per kg of *equilibrated* water (mass_H2O), which
        // differs slightly from the input water mass through speciation.
        let kgw_out = value("mass_H2O").ok_or_else(|| missing(rows, "mass_H2O"))?;
        if !problem.solid_solutions.is_empty() {
            if !kgw_out.is_finite() || kgw_out <= 0.0 {
                return Err(crystal_balance_error(
                    CrystalReason::SolventMassInvalid,
                    "invalid aqueous solvent mass",
                ));
            }
            let states = valence_totals(problem, db_tag);
            for column in problem.elements.iter().chain(&states) {
                let base = column.split('(').next().unwrap_or(column);
                if !["Ca", "Sr", "C"].contains(&base) {
                    continue;
                }
                for name in [column.as_str(), base] {
                    let raw = value(name).ok_or_else(|| missing(rows, name))?;
                    checked_crystal_sum(&[raw], &format!("raw selected {name}"))?;
                    checked_crystal_sum(&[raw * kgw_out], &format!("aqueous {name}"))?;
                }
            }
        }
        let mut solvent_kgw_out = kgw_out;
        let mut new_surfaces = problem.surfaces.clone();
        if !new_surfaces.is_empty() {
            let strong =
                value("m_Hfo_sOZn+").ok_or_else(|| missing(rows, "m_Hfo_sOZn+"))? * kgw_out;
            let weak = value("m_Hfo_wOZn+").ok_or_else(|| missing(rows, "m_Hfo_wOZn+"))? * kgw_out;
            // The reviewed HFO datasets also bind the sulfate
            // counterion used by the zinc-sulfate lesson. Both weak-site
            // complexes contain one sulfate and occupy one site; failing to
            // round-trip them made sulfur (and its mass) disappear from the
            // vessel after every equilibrium pass.
            let weak_sulfate_water =
                value("m_Hfo_wSO4-").ok_or_else(|| missing(rows, "m_Hfo_wSO4-"))? * kgw_out;
            let weak_sulfate_hydroxyl =
                value("m_Hfo_wOHSO4-2").ok_or_else(|| missing(rows, "m_Hfo_wOHSO4-2"))? * kgw_out;
            let weak_sulfate = weak_sulfate_water + weak_sulfate_hydroxyl;
            // MINTEQ additionally defines the equivalent strong-site pair.
            let (strong_sulfate, strong_sulfate_water) = if db_tag == "minteq.v4" {
                let water =
                    value("m_Hfo_sSO4-").ok_or_else(|| missing(rows, "m_Hfo_sSO4-"))? * kgw_out;
                let hydroxyl = value("m_Hfo_sOHSO4-2")
                    .ok_or_else(|| missing(rows, "m_Hfo_sOHSO4-2"))?
                    * kgw_out;
                (water + hydroxyl, water)
            } else {
                (0.0, 0.0)
            };
            for surface in &mut new_surfaces {
                surface.occupancy.clear();
                surface.water_release = Moles(0.0);
            }
            distribute_surface_occupancy(
                &mut new_surfaces,
                SurfaceSiteKind::Strong,
                SurfaceSorbate::Zinc,
                strong,
            );
            distribute_surface_occupancy(
                &mut new_surfaces,
                SurfaceSiteKind::Weak,
                SurfaceSorbate::Zinc,
                weak,
            );
            distribute_surface_occupancy(
                &mut new_surfaces,
                SurfaceSiteKind::Strong,
                SurfaceSorbate::Sulfate,
                strong_sulfate,
            );
            distribute_surface_occupancy(
                &mut new_surfaces,
                SurfaceSiteKind::Weak,
                SurfaceSorbate::Sulfate,
                weak_sulfate,
            );
            // Surface complex amounts are the authoritative *surface*
            // transfer. `mass_H2O` is not representation-invariant here: a
            // first solve fed by an amount-limited ZnSO4 phase includes this
            // water, while the identical state rebuilt from aqueous totals
            // does not. Booking the named ligand-exchange complexes against
            // the neutral input reference makes both paths converge to the
            // same typed interface and solvent ledgers.
            let modeled_water = strong_sulfate_water + weak_sulfate_water;
            if modeled_water > TRACE {
                distribute_surface_water_release(
                    &mut new_surfaces,
                    SurfaceSiteKind::Strong,
                    strong_sulfate_water,
                );
                distribute_surface_water_release(
                    &mut new_surfaces,
                    SurfaceSiteKind::Weak,
                    weak_sulfate_water,
                );
                solvent_kgw_out = problem.kgw + modeled_water * WATER_MOLAR_MASS / 1000.0;
            }
        }
        let mut new_exchanges = problem.exchanges.clone();
        if !new_exchanges.is_empty() {
            for exchange in &mut new_exchanges {
                exchange.occupancy.clear();
            }
            for ion in [
                ExchangeIon::Hydrogen,
                ExchangeIon::Sodium,
                ExchangeIon::Calcium,
                ExchangeIon::Magnesium,
            ] {
                let column = format!("m_{}", phreeqc_exchange_species(ion));
                let moles = value(&column).ok_or_else(|| missing(rows, &column))? * kgw_out;
                distribute_exchange_occupancy(&mut new_exchanges, ion, moles);
            }
            if let Some(exchange) = new_exchanges
                .iter()
                .find(|exchange| !exchange.has_valid_capacity())
            {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::ExchangeReadbackInvalid.phrase())),
                    solver: self.name().to_string(),
                    detail: format!(
                        "PHREEQC returned exchange occupancy inconsistent with finite capacity for '{}'",
                        exchange.label
                    ),
                });
            }
        }
        let mut new_solid_solutions = problem.solid_solutions.clone();
        if let Some(solid_solution) = new_solid_solutions.first_mut() {
            for amount in &mut solid_solution.components {
                let phase = phreeqc_solid_solution_component(amount.component);
                let column = format!("s_{phase}");
                let raw = value(&column).ok_or_else(|| missing(rows, &column))?;
                if !raw.is_finite() || raw < 0.0 {
                    return Err(SolveError::NotConverged {
                        reason: Some(Box::new(AqueousReason::ComponentReadbackInvalid.phrase())),
                        solver: self.name().to_string(),
                        detail: format!(
                            "PHREEQC returned an invalid finite nonnegative component amount for '{column}': {raw}"
                        ),
                    });
                }
                amount.moles = Moles(raw);
            }
            if !solid_solution.has_valid_state() {
                return Err(SolveError::NotConverged {
                    reason: Some(Box::new(AqueousReason::ComponentReadbackInvalid.phrase())),
                    solver: self.name().to_string(),
                    detail: format!(
                        "PHREEQC returned an invalid component inventory for solid solution '{}'",
                        solid_solution.label
                    ),
                });
            }
        }
        let mut new_ions: Vec<(String, f64)> = Vec::new();
        let mut unnameable: Vec<(String, f64)> = Vec::new();
        if env_readback() {
            eprintln!("readback: kgw_out={kgw_out:.12e}");
            if let (Some(h), Some(r)) = (rows.first(), rows.last()) {
                for (name, v) in h.iter().zip(r.iter()) {
                    if !name.is_empty() {
                        eprintln!("   {name:<12} {v}");
                    }
                }
            }
            eprintln!("   elements={:?}", problem.elements);
        }
        // A coupled element no longer sits in the one oxidation state it
        // was added in — that is the point — so reading back only the state
        // it came in as *loses the rest*. Permanganate in brine settles at
        // 96% Mn(VII), 3% Mn(VI), 1% Mn(II), and reading the Mn(7) column
        // alone quietly discarded 4% of the manganese on every step. Each
        // state is booked as its own ion; a state with no name in the
        // registry is reported rather than dropped.
        // Not only the *coupled* elements: PHREEQC equilibrates an
        // element's own oxidation states against pe whether or not it may
        // trade electrons with anything else, so permanganate alone in
        // brine still settles at 96/3/1 across Mn(VII), Mn(VI) and Mn(II).
        // Every redox element present therefore has to be read state by
        // state.
        let coupled: Vec<String> = valence_totals(problem, db_tag);
        let coupled_bases: Vec<&str> = coupled.iter().filter_map(|c| c.split('(').next()).collect();
        for el in &problem.elements {
            let base = el.split('(').next().unwrap_or(el);
            if coupled_bases.contains(&base) {
                continue; // handled per oxidation state below
            }
            let molality =
                checked_component_readback(el, value(el).ok_or_else(|| missing(rows, el))?)?;
            // An element with no ion in the registry cannot be booked back:
            // report it, so the caller refuses the solve and the vessel
            // keeps what it held.
            if derived::booking_ion(el).is_some() {
                new_ions.push((el.clone(), molality * kgw_out));
            } else {
                unnameable.push((el.clone(), molality * kgw_out));
            }
        }
        // Conservation by construction: the element's own total is
        // authoritative and its oxidation states only decide how to name
        // it. Booking the states directly made their rounding the vessel's
        // arithmetic, and the error compounded on every step — nitrogen
        // drifted 0.25% each time the beaker was touched.
        let bases: std::collections::BTreeSet<&str> = coupled_bases.iter().copied().collect();
        // A posed held split was solved state by state with nothing to trade
        // electrons with, so its own columns are the answer. The posed
        // proportion is not: a solid takes matter out of ONE of the states.
        let held = held_redox_split(&problem.totals, db_tag);
        let solved_split = held_split_isolation_block(&held, db_tag).is_some();
        for base in bases {
            let split: Vec<(&String, f64)> = coupled
                .iter()
                .filter(|c| c.split('(').next() == Some(base))
                .filter_map(|c| value(c).map(|m| checked_component_readback(c, m).map(|m| (c, m))))
                .collect::<Result<_, _>>()?;
            let sum: f64 = split.iter().map(|(_, m)| m).sum();
            let total = checked_component_readback(base, value(base).unwrap_or(sum))? * kgw_out;
            if total <= TRACE {
                continue;
            }
            // An uncoupled element keeps the oxidation state it was added
            // in — the FAST_REDOX law — but PHREEQC's reaction step still
            // redistributes a trace across states against pe. Booking that
            // trace made it real: iron(II) sulfate alone in water read back
            // a sliver of iron(III), the next solve saw iron(III) present
            // and admitted a ferric phase for it, and the ferric solid then
            // pulled the whole inventory across — lye precipitated
            // iron(III) hydroxide from a ferrous salt with no oxidant in
            // the beaker. With no redox partner, the dissolved total goes
            // back to the vessel in the state distribution it went in as.
            // N/S are independently conserved by the native component
            // problem. Reassigning those totals here would erase legitimate
            // mixed-state feeds entering through a mineral or MIX.
            if FAST_REDOX.contains(&base)
                && redox_coupling(problem, db_tag).is_none_or(|coupling| coupling.held_only)
                && !(solved_split && held.posed.iter().any(|b| b == base))
            {
                let inputs: Vec<(&String, f64)> = problem
                    .totals
                    .iter()
                    .filter(|(k, _)| k.split('(').next().unwrap_or(k) == base)
                    .map(|(k, n)| (k, *n))
                    .collect();
                let total_in: f64 = inputs.iter().map(|(_, n)| n).sum();
                if total_in > 0.0 {
                    for (key, n_in) in inputs {
                        let moles = total * n_in / total_in;
                        if moles <= TRACE {
                            continue;
                        }
                        if derived::booking_ion(key).is_some() {
                            new_ions.push((key.clone(), moles));
                        } else {
                            unnameable.push((key.clone(), moles));
                        }
                    }
                    continue;
                }
            }
            // An element can be redox-active and still have no *tagged*
            // state carrying anything: the databases name carbon(IV) as
            // plain "C", so bicarbonate's only tagged state is C(−IV) and
            // it is empty. Skipping on a zero split threw the carbon away —
            // every carbonate solution lost all of it. With nothing to
            // distribute, the element is simply booked as itself.
            if sum <= 0.0 {
                match derived::booking_ion(base) {
                    Some(_) => new_ions.push((base.to_string(), total)),
                    None => unnameable.push((base.to_string(), total)),
                }
                continue;
            }
            // The posed states of this element, for `frozen_state` below.
            let inputs: Vec<(&String, f64)> = problem
                .totals
                .iter()
                .filter(|(k, _)| k.split('(').next().unwrap_or(k) == base)
                .map(|(k, n)| (k, *n))
                .collect();
            let mut frozen = 0.0;
            for (column, molality) in split {
                let moles = total * molality / sum;
                if moles <= TRACE {
                    continue;
                }
                if let Some(reason) = frozen_state(base, column, &inputs) {
                    if env_readback() {
                        eprintln!("   frozen {column} {moles:.6e} mol: {reason:?}");
                    }
                    frozen += moles;
                    continue;
                }
                // A specific oxidation state may have no name of its own
                // while the element does: carbon(IV)'s master is CO3(2−),
                // which this registry does not carry because it names
                // dissolved carbonate as bicarbonate at teaching pH. The
                // fallback is guarded — only for a state that *is*
                // essentially the whole element — so a trace of manganese
                // (VI) can never be quietly relabelled as manganese(II).
                // Without it, every carbonate solution lost all of its
                // carbon.
                let dominant = molality / sum > 0.99;
                let named = derived::booking_ion(column).is_some();
                if named {
                    new_ions.push((column.clone(), moles));
                } else if dominant && derived::booking_ion(base).is_some() {
                    new_ions.push((base.to_string(), moles));
                } else {
                    unnameable.push((column.clone(), moles));
                }
            }
            // A frozen share goes back to the states the element was posed
            // in, in their posed proportion — exactly as the uncoupled
            // FAST_REDOX branch above does for the whole element.
            if frozen > 0.0 {
                let total_in: f64 = inputs.iter().map(|(_, n)| n).sum();
                for (key, n_in) in &inputs {
                    let moles = frozen * n_in / total_in;
                    if moles <= 0.0 {
                        continue;
                    }
                    if derived::booking_ion(key).is_none() {
                        unnameable.push(((*key).clone(), moles));
                    } else if let Some(entry) = new_ions.iter_mut().find(|(k, _)| k == *key) {
                        entry.1 += moles;
                    } else {
                        new_ions.push(((*key).clone(), moles));
                    }
                }
            }
        }
        // How each protonation-split state divides between the registry
        // species that carry it, from the molalities the solve returned.
        // Empty is the honest default and the safe one: a state with no
        // columns (pitzer knows no nitrogen) falls through to its single
        // booking ion exactly as before.
        let mut protonation: BTreeMap<String, Vec<(&'static str, f64)>> = BTreeMap::new();
        for (el, _) in &new_ions {
            let Some(split) = derived::protonation_split(el) else {
                continue;
            };
            let mut weights: Vec<(&'static str, f64)> = split
                .iter()
                .filter_map(|(species, key)| {
                    let column = format!("m_{species}");
                    derived::native_spellings(species)
                        .filter_map(|name| value(&format!("m_{name}")))
                        .reduce(|a, b| a + b)
                        .map(|m| {
                            // Weighted by the atoms of the state's element each
                            // species carries, so a share is a share of the
                            // ELEMENT total: dichromate is two chromium(VI)
                            // (2026-11-26). The booking divides by the same
                            // count, so every existing one-atom split is
                            // unchanged.
                            checked_component_readback(&column, m)
                                .map(|m| (*key, m * split_atoms(key, el)))
                        })
                })
                .collect::<Result<_, _>>()?;
            // All or nothing. A partial split would divide the total by a
            // denominator missing one of its terms, which is not a
            // rounding error — it is the whole of the missing species
            // silently reassigned to the one that was found.
            if weights.len() != split.len() {
                continue;
            }
            // What an organic layer holds is the molecule.
            for (form, (species, _)) in weights.iter_mut().zip(split) {
                let Some((single, pair)) = derived::in_an_organic_layer(species) else {
                    continue;
                };
                for (name, molecules) in [(single, 1.0), (pair, 2.0)] {
                    if let Some(m) = value(&format!("m_{name}")) {
                        form.1 += molecules * checked_component_readback(&name, m)?;
                    }
                }
            }
            // What sits in ion pairs belongs to the form it was made from,
            // not to whichever form has most of itself left free.
            for pair in ion_pairs::holding(db_tag, el) {
                let Some(m) = value(&format!("m_{}", pair.name)) else {
                    continue;
                };
                let m = checked_component_readback(&pair.name, m)?;
                for (held, count) in &pair.holds {
                    if let Some(form) = weights.iter_mut().find(|(key, _)| key == held) {
                        form.1 += m * count * split_atoms(held, el);
                    }
                }
            }
            let sum: f64 = weights.iter().map(|(_, m)| m).sum();
            checked_component_readback(el, sum)?;
            if sum <= 0.0 {
                continue;
            }
            protonation.insert(
                el.clone(),
                weights.into_iter().map(|(k, m)| (k, m / sum)).collect(),
            );
        }
        Ok((
            solvent_kgw_out,
            new_surfaces,
            new_exchanges,
            new_solid_solutions,
            new_ions,
            unnameable,
            protonation,
        ))
    }

    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    pub(super) fn apply_balance_corrections(
        vessel: &Vessel,
        problem: &Problem,
        rows: &[Vec<String>],
        new_ions: &mut Vec<(String, f64)>,
        new_surfaces: &mut [SurfaceSites],
        new_exchanges: &[ExchangeSites],
        new_solid_solutions: &[SolidSolution],
        value: &dyn Fn(&str) -> Option<f64>,
        owner: ComponentCertificate,
        reservoir_requested: bool,
    ) -> Result<
        (
            Vec<(String, f64)>,
            Vec<(String, String, f64)>,
            f64,
            f64,
            bool,
        ),
        SolveError,
    > {
        // PHREEQC selected totals are not consistent about whether a
        // SURFACE contribution is included: the first zinc solve reports
        // dissolved Zn, while a repeated solve can report the full
        // analytical Zn total alongside non-zero Hfo_*OZn columns. The
        // material balance is unambiguous. Bound typed inventory is owned by
        // the interface, so aqueous readback cannot exceed analytical input
        // minus that bound amount. `min` preserves any still-lower dissolved
        // result caused by precipitation.
        for sorbate in [SurfaceSorbate::Zinc, SurfaceSorbate::Sulfate] {
            let Some(DerivedRole::Dissolves(elements)) = derived::role(&sorbate.species().0) else {
                continue;
            };
            let mut bound: f64 = new_surfaces
                .iter()
                .map(|surface| surface.bound(sorbate).0)
                .sum();
            if bound <= 0.0 {
                continue;
            }
            for (element, coefficient) in elements {
                let base = element.split('(').next().unwrap_or(element);
                // Analytical inventory can enter either as a SOLUTION
                // total or as an amount-limited EQUILIBRIUM_PHASE.  The
                // latter is the normal first pass for a registry solid such
                // as ZnSO4; looking only at `problem.totals` therefore made
                // its ceiling zero and discarded all dissolved zinc.
                let solution_inventory: f64 = problem
                    .totals
                    .iter()
                    .filter(|(candidate, _)| {
                        candidate.split('(').next().unwrap_or(candidate) == base
                    })
                    .map(|(_, moles)| moles)
                    .sum();
                let phase_inventory: f64 = problem
                    .phases
                    .iter()
                    .filter_map(|(phase, moles, _)| {
                        let derived = derived::phase_by_name(phase)?;
                        let in_phase: f64 = derived
                            .elements
                            .iter()
                            .filter(|(candidate, _)| {
                                candidate.split('(').next().unwrap_or(candidate) == base
                            })
                            .map(|(_, phase_coefficient)| phase_coefficient)
                            .sum();
                        Some(moles * in_phase)
                    })
                    .sum();
                let analytical = solution_inventory + phase_inventory;
                // Selected surface-species molalities can exceed the
                // analytical sorbate available at low loading. Capping only
                // the aqueous side still creates matter because the typed
                // interface owns that impossible excess. Scale this
                // sorbate's occupancy to the hard material ceiling first;
                // sulfate ligand exchange carries its released-water ledger
                // with the same complexes.
                let maximum_bound = (analytical / coefficient).max(0.0);
                if bound > maximum_bound && bound > 0.0 {
                    let scale = maximum_bound / bound;
                    for surface in new_surfaces.iter_mut() {
                        for entry in &mut surface.occupancy {
                            if entry.sorbate == sorbate {
                                entry.moles = Moles(entry.moles.0 * scale);
                            }
                        }
                        if sorbate == SurfaceSorbate::Sulfate {
                            surface.water_release = Moles(surface.water_release.0 * scale);
                        }
                    }
                    bound = maximum_bound;
                }
                let ceiling = (analytical - bound * coefficient).max(0.0);
                // Redox-active elements may be returned as several tagged
                // entries. Cap their aggregate, not every entry separately,
                // or each oxidation state could independently retain the
                // full ceiling.
                let aqueous: f64 = new_ions
                    .iter()
                    .filter(|(candidate, _)| {
                        candidate.split('(').next().unwrap_or(candidate) == base
                    })
                    .map(|(_, moles)| moles)
                    .sum();
                if aqueous > ceiling && aqueous > 0.0 {
                    let scale = ceiling / aqueous;
                    for (candidate, moles) in new_ions.iter_mut() {
                        if candidate.split('(').next().unwrap_or(candidate) == base {
                            *moles *= scale;
                        }
                    }
                }
            }
        }
        // Some selected-output paths include exchange-bound cations in an
        // analytical total while others report solution only. The typed
        // exchanger owns its complexes, so cap the aqueous ledger to the
        // incoming solution-plus-exchanger inventory minus the new bound
        // amount. This makes both representations converge to one material
        // balance and prevents a no-op stir from duplicating cations.
        if !problem.exchanges.is_empty() {
            for ion in [
                ExchangeIon::Sodium,
                ExchangeIon::Calcium,
                ExchangeIon::Magnesium,
            ] {
                let Some(DerivedRole::Dissolves(elements)) = derived::role(&ion.species().0) else {
                    continue;
                };
                let initial_bound: f64 = problem
                    .exchanges
                    .iter()
                    .map(|exchange| exchange.bound(ion).0)
                    .sum();
                let final_bound: f64 = new_exchanges
                    .iter()
                    .map(|exchange| exchange.bound(ion).0)
                    .sum();
                for (element, coefficient) in elements {
                    let base = element.split('(').next().unwrap_or(element);
                    let solution_inventory: f64 = problem
                        .totals
                        .iter()
                        .filter(|(candidate, _)| {
                            candidate.split('(').next().unwrap_or(candidate) == base
                        })
                        .map(|(_, moles)| moles)
                        .sum();
                    let phase_inventory: f64 = problem
                        .phases
                        .iter()
                        .filter_map(|(phase, moles, _)| {
                            let derived = derived::phase_by_name(phase)?;
                            let in_phase: f64 = derived
                                .elements
                                .iter()
                                .filter(|(candidate, _)| {
                                    candidate.split('(').next().unwrap_or(candidate) == base
                                })
                                .map(|(_, phase_coefficient)| phase_coefficient)
                                .sum();
                            Some(moles * in_phase)
                        })
                        .sum();
                    let ceiling =
                        (solution_inventory + initial_bound * coefficient + phase_inventory
                            - final_bound * coefficient)
                            .max(0.0);
                    let aqueous: f64 = new_ions
                        .iter()
                        .filter(|(candidate, _)| {
                            candidate.split('(').next().unwrap_or(candidate) == base
                        })
                        .map(|(_, moles)| moles)
                        .sum();
                    if aqueous > ceiling && aqueous > 0.0 {
                        let scale = ceiling / aqueous;
                        for (candidate, moles) in new_ions.iter_mut() {
                            if candidate.split('(').next().unwrap_or(candidate) == base {
                                *moles *= scale;
                            }
                        }
                    }
                }
            }
        }
        if !problem.solid_solutions.is_empty() {
            *new_ions = checked_crystal_reconciliation(
                vessel,
                problem,
                rows,
                new_ions,
                new_solid_solutions,
                value,
            )?;
        }
        let mut new_phases: Vec<(String, f64)> = Vec::new();
        for (phase, ..) in &problem.phases {
            let moles = value(phase).ok_or_else(|| missing(rows, phase))?;
            new_phases.push((phase.clone(), moles));
        }
        let mut new_gases: Vec<(String, String, f64)> = Vec::new();
        for (phase, species, _) in &problem.gases {
            let column = format!("g_{phase}");
            let moles = value(&column).ok_or_else(|| missing(rows, &column))?;
            if !moles.is_finite() || moles < 0.0 {
                return Err(component_projection_error(
                    ProjectionReason::GasColumnInvalid,
                    format!("invalid raw finite gas column {column}: {moles}"),
                ));
            }
            new_gases.push((phase.clone(), species.clone(), moles));
        }

        // In a homogeneous closed solution, analytical element totals are
        // conserved coordinates, not solver observations. Reusing PHREEQC's
        // rounded readback as the next step's input introduced a few parts in
        // 1e9 of artificial charge imbalance. Near neutral pH that is enough
        // to remember whether acid or base arrived first. Project only tiny
        // readback residuals back onto the exact input totals; any larger
        // discrepancy remains visible, and phase/interface/gas ownership uses
        // the explicit balance paths above instead of this simple projection.
        let homogeneous = problem.surfaces.is_empty()
            && problem.exchanges.is_empty()
            && problem.solid_solutions.is_empty()
            && problem.gases.is_empty()
            && problem.external_gases.is_empty()
            && new_phases.iter().all(|(_, amount)| *amount <= TRACE);
        if homogeneous {
            let mut targets = BTreeMap::<String, f64>::new();
            for (element, amount) in &problem.totals {
                *targets
                    .entry(element.split('(').next().unwrap_or(element).to_string())
                    .or_default() += amount;
            }
            for (element, target) in targets {
                let current: f64 = new_ions
                    .iter()
                    .filter(|(candidate, _)| {
                        candidate.split('(').next().unwrap_or(candidate) == element
                    })
                    .map(|(_, amount)| amount)
                    .sum();
                let tolerance = 1e-14_f64.max(target.abs() * 1e-7);
                if current > 0.0 && (current - target).abs() <= tolerance {
                    let scale = target / current;
                    for (candidate, amount) in new_ions.iter_mut() {
                        if candidate.split('(').next().unwrap_or(candidate) == element {
                            *amount *= scale;
                        }
                    }
                }
            }
        }
        let gas_components_certified = project_gas_aware_components(
            vessel,
            problem,
            new_ions,
            &mut new_phases,
            &new_gases,
            owner,
            reservoir_requested,
        )?;
        let ph = value("pH").ok_or_else(|| missing(rows, "pH"))?;
        let mu = value("mu").ok_or_else(|| missing(rows, "mu"))?;
        Ok((new_phases, new_gases, ph, mu, gas_components_certified))
    }
}
