//! Solvent-only autoionisation, surface/exchange distribution, and trusted aqueous readback.

use super::*;

/// database without starting the native solver.
///
/// `phreeqc.dat` defines `H2O = OH- + H+` with the six-coefficient
/// temperature expression below. In a solvent-only problem electroneutrality
/// gives equal proton and hydroxide activities, so pH is exactly half pKw in
/// this ideal-dilute limit. A full engine call cannot add another degree of
/// freedom to that one-equation problem; it only makes routine water setup
/// hundreds of times more expensive.
pub(super) fn water_autoionisation_log_k(temperature_k: f64) -> Option<f64> {
    if !temperature_k.is_finite() || temperature_k <= 0.0 {
        return None;
    }
    // vendor/iphreeqc/database/phreeqc.dat, aqueous species, OH-.
    const A: [f64; 6] = [
        293.29227,
        0.1360833,
        -10576.913,
        -123.73158,
        0.0,
        -6.996455e-5,
    ];
    let t = temperature_k;
    let log_k = A[0] + A[1] * t + A[2] / t + A[3] * t.log10() + A[4] / (t * t) + A[5] * t * t;
    log_k.is_finite().then_some(log_k)
}

/// A homogeneous analytical component input is not necessarily a complete
/// physical reagent. The legacy adapter charge-balances its non-H/O totals
/// through pH; never describe that convention as supplied counterions.
// Reporting resolution of the existing canonical readback, in mol of charge.
// Finite native gas/element convergence leaves nanomole-scale residuals; a
// neutral gas leaving can retain that residual after most ions have gone.
// This allowance changes neither inventory nor conservation acceptance.
pub(super) const ANALYTICAL_CHARGE_READBACK_ALLOWANCE: f64 = 1e-8;

pub(super) fn analytical_charge_note(vessel: &Vessel) -> Option<Event> {
    // These models own fixed/interfacial charge outside the bulk ledger.
    // Their admission and countercharge remain with their reviewed routes.
    if !vessel.surfaces.is_empty()
        || !vessel.exchanges.is_empty()
        || !vessel.electrodes.is_empty()
        || !vessel.contents.iter().any(|portion| {
            portion.species.0 == "water" && portion.phase == Phase::Liquid && portion.moles.0 > 0.0
        })
    {
        return None;
    }
    let mut charge = 0.0;
    let mut absolute_charge = 0.0;
    for portion in &vessel.contents {
        let Some(formula) = species::lookup(&portion.species)
            .and_then(|data| kerotakis_core::stoich::parse_formula(data.formula).ok())
        else {
            continue;
        };
        let contribution = formula.charge * portion.moles.0;
        charge += contribution;
        absolute_charge += contribution.abs();
    }
    // Current ionic magnitude alone is not a numerical error budget: opening
    // carbonated water vents neutral CO2 while retaining its earlier native
    // element/readback residual. Do not call that an uncompensated user dose.
    // Bare H/O input refusal remains separate and has no dose floor.
    if charge.abs() <= ANALYTICAL_CHARGE_READBACK_ALLOWANCE + absolute_charge * 1e-7 {
        return None;
    }
    Some(Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.analytical-component-charge",
            "the supplied inventory has uncompensated ionic charge. This adapter interprets non-H/O element totals as an analytical component problem and adjusts pH to impose electroneutrality; H/O basis entries are conservation coordinates, not prescribed free-ion concentrations. A reported pH or speciation therefore describes that proton-compensated analytical problem, not a prediction for a complete physical mixture of these ions. Supply the actual counterions or use complete acid, base or salt reagents; no sodium, chloride or other counterion is inferred",
        ),
    ))
}

pub(super) fn has_solvent_only_basis(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|portion| {
        portion.phase == Phase::Aqueous
            && species::is_acid_base_basis(&portion.species.0)
            && portion.moles.0 > 0.0
    }) && partition(vessel).is_some_and(|problem| problem.solvent_only)
}

pub(super) fn characterize_solvent_only(vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
    let Some(log_k) = water_autoionisation_log_k(vessel.temperature.0) else {
        return Err(SolveError::NotConverged {
            reason: Some(Box::new(AqueousReason::WaterRelationUndefined.phrase())),
            solver: "water-autoionisation".to_string(),
            detail: format!(
                "the water-dissociation relation is undefined at {:.6} K",
                vessel.temperature.0
            ),
        });
    };
    let ph = -0.5 * log_k;
    let activity = 10.0_f64.powf(-ph);
    let solvent_kg = partition(vessel).map(|problem| problem.kgw);

    // The provenance, composed before the record it goes into, because a
    // reader has to be told about it and the telling is an event.
    //
    // This path answers WITHOUT invoking IPhreeqc — it evaluates the
    // vendored water-dissociation relation directly — so its engine, its
    // dataset and its model are all different from the ones a solve
    // reports. That is exactly the kind of thing the routing line exists
    // to say, and until now it was written into `vessel.solution` and
    // never announced: the drawer reads `event.provenance`, and no event
    // carried this one. Ruled in by the owner on 2026-09-18.
    let provenance = Provenance::new(
        "Kerotakis analytic equilibrium evaluator",
        // "vendored USGS" is two English words in front of a file
        // name, and LV1 used to announce them AS the dataset, because
        // `dataset_file` could only take the first token. The name is
        // in the slot now, so the register that wants the file gets
        // `phreeqc.dat` and the register that wants the sentence gets
        // it in German.
        Phrase::new(
            "provenance.dataset.vendored-usgs",
            "vendored USGS {file}",
            vec![(
                Provenance::DATASET_FILE_SLOT.to_string(),
                Slot::text("phreeqc.dat"),
            )],
        ),
        Phrase::new(
            "provenance.model.water-autoionisation",
            "ideal-dilute water autoionisation ({engine} six-coefficient log K relation)",
            vec![("engine".to_string(), Slot::text("PHREEQC"))],
        ),
        vec!["USGS PHREEQC thermodynamic database".to_string()],
        Phrase::bare(
            "routing.solvent-relation-only",
            "no represented acid, base, salt, surface, exchanger, gas transfer, or reactive aqueous solute; evaluated the solvent relation without invoking IPhreeqc, while preserving all spectator inventory",
        ),
    );
    // Fire-on-change, the same rule and the same implementation the direct
    // solve uses. **Solvent-only characterisation is MOST
    // characterisations**, and this is what keeps that from becoming a
    // line on every step: a beaker of water is routed here every time the
    // stack runs, and the answer is the same every time, so it is said
    // once — when this vessel first becomes a solvent the lab has
    // characterised, and again only if it ever leaves this path and comes
    // back.
    let mut events = Vec::new();
    announce_routing(vessel, &provenance, &mut events);
    vessel.free_proton = activity * solvent_kg.unwrap_or(0.0);
    vessel.free_hydroxide = activity * solvent_kg.unwrap_or(0.0);
    vessel.bound_heat_j = Some(0.0);
    vessel.activity_range_refusal = None;
    // Measured, not assumed: this path is only for water without carbon, so
    // the room's carbon dioxide has its full driving force.
    vessel.co2_partial_pressure_atm = Some(0.0);
    vessel.solution = Some(SolutionInfo {
        solvent_activity: None,
        scope: SolutionScope::SolventOnly,
        solvent_kg,
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph,
        // For equal monovalent H+ and OH-, I = 1/2 (m + m) = m.
        ionic_strength: activity,
        species: vec![
            SpeciesDetail {
                name: "H+".to_string(),
                molality: activity,
                activity,
            },
            SpeciesDetail {
                name: "OH-".to_string(),
                molality: activity,
                activity,
            },
        ],
        provenance: Some(provenance),
    });
    vessel.refresh_pressure();
    // This is support state, not a reaction result. The ordinary honesty
    // rung runs after us and retains ownership of any spectator
    // diagnostics.
    //
    // **The list used to be empty, and the reason it could not stay
    // empty.** A `Provenance` was written into the vessel here and no
    // event carried it, so a beaker of plain water held a claim about
    // which relation answered it that no reader could reach. The routing
    // announcement is the only thing in this list and it fires on CHANGE.
    //
    // The old comment said an empty list is what stops coverage filing
    // routine water setup as a computed answer, and that was true while
    // the route's `event_count` was the raw length of this vector. It is
    // `solve::answer_event_count` now — a routing announcement says WHERE
    // an answer came from and is not one — so the property survives the
    // line: `chemistry_applies` stays false for a solvent-only vessel, and
    // the count this contributes stays zero.
    Ok(events)
}

/// Split the pooled PHREEQC surface result back across identical physical
/// interfaces in proportion to the capacity each contributed. The solver
/// sees one thermodynamic HFO assemblage; the vessel keeps ownership and
/// finite capacity on each named interface.
pub(super) fn distribute_surface_occupancy(
    surfaces: &mut [SurfaceSites],
    site: SurfaceSiteKind,
    sorbate: SurfaceSorbate,
    total_moles: f64,
) {
    let total_capacity: f64 = surfaces
        .iter()
        .map(|surface| surface.capacity(site).0)
        .sum();
    if total_capacity <= 0.0 || total_moles <= TRACE {
        return;
    }
    for surface in surfaces {
        let share = total_moles * surface.capacity(site).0 / total_capacity;
        if share > TRACE {
            surface.occupancy.push(SurfaceOccupancy {
                site,
                sorbate,
                moles: Moles(share),
            });
        }
    }
}

/// Return a site-reaction water transfer to the physical interfaces that
/// supplied those pooled sites. Positive values are water released into the
/// solution and therefore mass removed from the interface reference state.
pub(super) fn distribute_surface_water_release(
    surfaces: &mut [SurfaceSites],
    site: SurfaceSiteKind,
    total_moles: f64,
) {
    let total_capacity: f64 = surfaces
        .iter()
        .map(|surface| surface.capacity(site).0)
        .sum();
    if total_capacity <= 0.0 || total_moles <= TRACE {
        return;
    }
    for surface in surfaces {
        surface.water_release.0 += total_moles * surface.capacity(site).0 / total_capacity;
    }
}

/// Return one pooled exchanger complex to each named physical exchanger in
/// proportion to the charge-equivalent capacity it contributed.
pub(super) fn distribute_exchange_occupancy(
    exchanges: &mut [ExchangeSites],
    ion: ExchangeIon,
    total_moles: f64,
) {
    let total_capacity: f64 = exchanges.iter().map(|exchange| exchange.capacity.0).sum();
    if total_capacity <= 0.0 || total_moles <= TRACE {
        return;
    }
    for exchange in exchanges {
        let share = total_moles * exchange.capacity.0 / total_capacity;
        if share > TRACE {
            exchange.occupancy.push(ExchangeOccupancy {
                ion,
                moles: Moles(share),
            });
        }
    }
}

pub(super) fn phreeqc_exchange_species(ion: ExchangeIon) -> &'static str {
    match ion {
        ExchangeIon::Hydrogen => "HX",
        ExchangeIon::Sodium => "NaX",
        ExchangeIon::Calcium => "CaX2",
        ExchangeIon::Magnesium => "MgX2",
    }
}

pub(super) fn phreeqc_solid_solution_component(component: SolidSolutionComponent) -> &'static str {
    match component {
        SolidSolutionComponent::CalciumCarbonate => "Aragonite",
        SolidSolutionComponent::StrontiumCarbonate => "Strontianite",
    }
}

pub(super) fn solid_solution_component_elements(
    component: SolidSolutionComponent,
) -> &'static [&'static str] {
    match component {
        SolidSolutionComponent::CalciumCarbonate => &["Ca", "C"],
        SolidSolutionComponent::StrontiumCarbonate => &["Sr", "C"],
    }
}

impl kerotakis_core::aqueous_continuation::TrustedAqueousReadback for PhreeqcEquilibrator {
    fn characterize_optional_current(
        &mut self,
        vessel: &mut Vessel,
    ) -> Result<
        (
            Vec<Event>,
            Option<kerotakis_core::aqueous_continuation::CurrentAqueousAnswer>,
        ),
        SolveError,
    > {
        let input = vessel.clone();
        let mut candidate = input.clone();
        candidate.solution = None;
        candidate.resolved.invalidate();
        candidate.free_proton = 0.0;
        candidate.free_hydroxide = 0.0;
        candidate.bound_heat_j = None;
        let events = self.equilibrate(&mut candidate)?;
        let answer = if candidate
            .solution
            .as_ref()
            .is_some_and(|s| s.scope == kerotakis_core::vessel::SolutionScope::Complete)
        {
            Some(
                kerotakis_core::aqueous_continuation::CurrentAqueousAnswer::attest_computed(
                    &input, &candidate,
                )?,
            )
        } else {
            None
        };
        *vessel = candidate;
        Ok((events, answer))
    }

    fn characterize_current(
        &mut self,
        vessel: &mut Vessel,
    ) -> Result<
        (
            Vec<Event>,
            kerotakis_core::aqueous_continuation::CurrentAqueousAnswer,
        ),
        SolveError,
    > {
        // Concrete native/hook/cache adapter: no generic Equilibrator may
        // manufacture a freshness receipt by restoring an old SolutionInfo.
        let input = vessel.clone();
        let mut candidate = input.clone();
        candidate.solution = None;
        candidate.resolved.invalidate();
        candidate.free_proton = 0.0;
        candidate.free_hydroxide = 0.0;
        candidate.bound_heat_j = None;
        let events = self.equilibrate(&mut candidate)?;
        let receipt = kerotakis_core::aqueous_continuation::CurrentAqueousAnswer::attest_computed(
            &input, &candidate,
        )?;
        *vessel = candidate;
        Ok((events, receipt))
    }
}
