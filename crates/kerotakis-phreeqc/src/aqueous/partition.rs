//! Vessel-to-PHREEQC problem partitioning, phase competition, and supersaturation re-posing.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExternalGasKind {
    /// A boundary phase that starts outside the vessel (currently the
    /// atmospheric/swept sink used for outward transfer).
    Reservoir,
    /// A finite gas amount explicitly added through an external boundary.
    Dose,
}

#[derive(Clone)]
pub(super) struct ExternalGas {
    pub(super) phase: String,
    pub(super) species: String,
    pub(super) initial_moles: f64,
    pub(super) kind: ExternalGasKind,
}

/// Partition the vessel into a PHREEQC problem, or None if this vessel is
/// not an aqueous problem this mapper fully understands.
/// Re-express a hopelessly concentrated problem as solid plus brine.
///
/// PHREEQC speciates the `SOLUTION` block *before* it looks at
/// `EQUILIBRIUM_PHASES`, so a beaker whose salt cannot possibly all be
/// dissolved is asked an impossible question first and never reaches the
/// step that would precipitate it. Evaporating brine to 1 mL hands the
/// database 100 mol/kgw nominal and all three refuse it — even though the
/// state they are being asked about, mostly solid beside a saturated
/// brine, is comfortably inside pitzer's range.
///
/// The same equilibrium can be posed the other way round: put most of the
/// salt in as solid and let it dissolve to saturation. Same elements, same
/// answer, and a starting point the engine can actually speciate. The
/// probe that settled it: 0.1 mol of NaCl in 1 mL fails as totals and
/// solves as `Halite 0 9.46e-2` beside `Na 5.0`, returning I = 6.13 m.
///
/// Of the solids on offer, the one that brings the strongest solute lowest
/// goes first: soda is posed as a soda hydrate, not as baking soda beside
/// lye. A hydrate takes its water along.
///
/// Reached after a failure, and with a far lower `target` for an answer that
/// lies where the model was never fitted ([`FAR_BEYOND_THE_FIT`]).
pub(super) fn condense_supersaturated(problem: &Problem) -> Option<Problem> {
    /// Where to leave the solution, mol/kgw: high enough to stay saturated,
    /// low enough to speciate.
    const TARGET: f64 = 5.0;
    pose_as_solid(problem, TARGET)
}

/// Ionic strength, mol/kgw, past which an answer with no solid in it is
/// asked for a second time from the solid's side.
///
/// Activity coefficients carried this far past their fit can make a second,
/// false equilibrium: half a mole of slaked lime in 50 mL of boiling water
/// came out as a clear solution, because hydroxide at 12 mol/kg reads as
/// hardly active at all. PHREEQC starts from everything dissolved and stops
/// at the first equilibrium it meets. Starting from the solid it meets the
/// other one, and of two equilibria the one nearer the fit is believed. A
/// salt that really dissolves gives the same answer from both sides.
pub(super) const FAR_BEYOND_THE_FIT: f64 = 10.0;

/// Rewrite a selected-output row as if `added_kg` of its water were missing
/// and everything dissolved were `factor` times as strong. The osmotic
/// coefficient is held, so the logarithm of the water's activity grows with
/// the strength.
pub(super) fn strengthen(
    rows: &mut [Vec<String>],
    elements: &[String],
    factor: f64,
    added_kg: f64,
) -> Option<()> {
    let base = |name: &str| name.split('(').next().unwrap_or(name).to_string();
    let (head, values) = rows.split_first_mut()?;
    let row = values.last_mut()?;
    for (name, cell) in head.iter().zip(row.iter_mut()) {
        let scaled = |cell: &str| cell.trim().parse::<f64>().ok();
        let value = if name == "mass_H2O" {
            scaled(cell)? - added_kg
        } else if name == "mu"
            || name == "particle_molality"
            || name == "la_H2O"
            || name.starts_with("m_")
            || elements.iter().any(|element| base(element) == base(name))
        {
            scaled(cell)? * factor
        } else {
            continue;
        };
        *cell = format!("{value:.12e}");
    }
    Some(())
}

/// Move what the candidate solids could take of the dissolved totals into
/// them, until no total is above `target` mol/kgw.
pub(super) fn pose_as_solid(problem: &Problem, target: f64) -> Option<Problem> {
    if problem.kgw <= 0.0 {
        return None;
    }
    /// A hydrate may take at most this share of the water that is left, so
    /// that there is still a solution to speciate.
    const WATER_SHARE: f64 = 0.7;
    let strongest = |p: &Problem| p.totals.iter().map(|(_, n)| n / p.kgw).fold(0.0, f64::max);
    let mut out = problem.clone();
    while strongest(&out) > target * (1.0 + 1e-9) {
        let mut best: Option<Problem> = None;
        for index in 0..out.phases.len() {
            let Some(solid) = derived::phase_by_name(&out.phases[index].0) else {
                continue;
            };
            let water_kg = solid.waters.max(0.0) * WATER_MOLAR_MASS / 1000.0;
            // `have - take * coeff = target * (kgw - take * water)`, solved
            // for the element that reaches the target first.
            let take = solid
                .elements
                .iter()
                .map(|(element, coeff)| {
                    let have = out
                        .totals
                        .iter()
                        .find(|(e, _)| e == element)
                        .map_or(0.0, |(_, n)| *n);
                    let excess = (have - target * out.kgw).max(0.0);
                    let slope = coeff - target * water_kg;
                    if slope > 0.0 {
                        (excess / slope).min(0.95 * have / coeff)
                    } else {
                        0.95 * have / coeff
                    }
                })
                .fold(f64::INFINITY, f64::min);
            let take = if water_kg > 0.0 {
                take.min(WATER_SHARE * out.kgw / water_kg)
            } else {
                take
            };
            if !take.is_finite() || take <= 0.0 {
                continue;
            }
            let mut trial = out.clone();
            for (element, coeff) in &solid.elements {
                if let Some(entry) = trial.totals.iter_mut().find(|(e, _)| e == element) {
                    entry.1 -= take * coeff;
                }
            }
            trial.kgw -= take * water_kg;
            trial.phases[index].1 += take;
            if strongest(&trial) < strongest(best.as_ref().unwrap_or(&out)) * (1.0 - 1e-6) {
                best = Some(trial);
            }
        }
        match best {
            Some(better) => out = better,
            None => break,
        }
    }
    (out.kgw != problem.kgw || out.totals != problem.totals).then_some(out)
}

/// Below this much solvent, "mol per kilogram of water" is a ratio against
/// a residue rather than a statement about a solution.
///
/// One millilitre. It is the smallest volume the bench's own glassware
/// graduates, and it is deliberately the largest floor that disturbs
/// nothing already written down here: `condense_supersaturated`'s
/// documented probe is 0.1 mol of NaCl in exactly 1 mL, and that case has
/// to keep handing the router the same 100 mol/kgw it always did.
pub(super) const MIN_SOLVENT_KG: f64 = 1e-3;

/// What one solid phase could put into solution, in moles, capped by what
/// `kgw` of water could actually hold.
///
/// `None` where the registry has reviewed no aqueous solubility for the
/// solid this phase is booked as — the caller then keeps the old
/// pessimism for it. See [`potential_molality`] for why that asymmetry is
/// deliberate.
pub(super) fn saturation_moles(phase: &str, kgw: f64, temperature_k: f64) -> Option<f64> {
    let derived_phase = derived::phase_by_name(phase)?;
    let data = species::lookup_key(derived_phase.species)?;
    let g_per_100_ml = data.aqueous_solubility_at(temperature_k)?;
    if !(data.molar_mass.is_finite() && data.molar_mass > 0.0) {
        return None;
    }
    // g/100 mL → g/L → mol/L, read as mol/kgw. The two differ by the
    // solution's density, and a routing estimate that is already rounded
    // to "is this above 1 molal" does not need that correction.
    let saturation_molal = g_per_100_ml * 10.0 / data.molar_mass;
    Some(saturation_molal * kgw)
}

/// Element totals an activity route estimates its ionic strength from:
/// the dissolved totals plus what a supplied solid phase can put into
/// solution (capped at its registry solubility, as
/// [`potential_molality`] caps it). A soluble salt added as a solid is
/// posed as a finite phase with no dissolved total, so the totals alone
/// read 1.5 mol CoCl2 in a kilogram of water as I = 0 and the route never
/// fired.
pub(super) fn activity_route_totals(problem: &Problem, temperature_k: f64) -> Vec<(String, f64)> {
    let kgw = problem.kgw.max(MIN_SOLVENT_KG);
    let mut totals = problem.totals.clone();
    for (name, moles, _) in &problem.phases {
        if *moles <= 0.0 {
            continue;
        }
        let Some(phase) = derived::phase_by_name(name) else {
            continue;
        };
        let dissolvable =
            saturation_moles(name, kgw, temperature_k).map_or(*moles, |cap| moles.min(cap));
        for (element, coefficient) in &phase.elements {
            let n = coefficient * dissolvable;
            match totals.iter_mut().find(|(e, _)| e == element) {
                Some(entry) => entry.1 += n,
                None => totals.push((element.clone(), n)),
            }
        }
    }
    totals
}

/// A rough ceiling on the molality of the solution PHREEQC is about to be
/// handed: what is dissolved, plus what the solid phases could dissolve
/// (each formula unit taken as about two ions).
///
/// One number with two jobs. It SELECTS the dataset — above 1 mol/kgw the
/// Debye-Hückel datasets are out of their validity domain, so the router
/// reaches for pitzer, or, when pitzer cannot hold the chemistry, for the
/// `routing.activity-model-fallback` caveat — and it is also READ ALOUD to
/// the reader inside that caveat. Which is why it is computed once, here:
/// a bound applied to the printed copy alone would leave the sentence
/// agreeing with the reader and disagreeing with the engine, which is the
/// same defect one level down.
///
/// Two bounds, and each one is here because of a live transcript
/// (2026-09-18) in which a vessel that had boiled dry printed
/// *~71046.6 mol/kgw* one line above the solver's own *I = 0.0004
/// mol/kgw*. Two faults compounded to produce those eight orders of
/// magnitude:
///
/// * **The denominator was an evaporating solvent.** A beaker boiling dry
///   keeps its solid inventory and loses its water, so a fixed numerator
///   was divided by a residue — about a milligram of it. The solvent mass
///   is floored at [`MIN_SOLVENT_KG`].
///
///   *What that gives up:* below a millilitre of water this estimate now
///   UNDER-states concentration, so a genuinely two-molal microlitre
///   droplet would be routed to the default dataset rather than to
///   pitzer. That is the safer direction of the two — the fallback caveat
///   says of itself that it is not a validated concentrated-mixture
///   prediction — and a millilitre is small enough that the brines the
///   pitzer route exists for, which carry moles of salt rather than
///   millimoles, still clear 1.0 by orders of magnitude.
///
/// * **The numerator counted solids that will never dissolve.** Every
///   equilibrium phase contributed two ions per formula unit. That vessel
///   held chalk, whose own `Event::Inert` sentence three lines earlier
///   said it dissolves to 0.0013 g per 100 mL, "below anything a beaker
///   would show". Pessimism is defensible; two halves of one answer
///   contradicting each other is not. A phase now contributes at most
///   what the water present could hold, read from the SAME reviewed
///   solubility that composes that sentence, so the two cannot disagree
///   about the same solid again.
///
///   *What that gives up:* a solid for which the registry has reviewed NO
///   solubility is still counted in full, deliberately. That is what
///   keeps halite and sylvite routing a real brine to pitzer, which is
///   the case that route exists for, and it is the conservative reading
///   of "could dissolve". The price is that an insoluble solid the
///   registry has not reviewed — manganese dioxide and silver chloride
///   are both in that transcript — still inflates the estimate. Closing
///   that is registry data with a source behind it, not arithmetic here.
pub(super) fn potential_molality(problem: &Problem, temperature_k: f64) -> f64 {
    let kgw = problem.kgw.max(MIN_SOLVENT_KG);
    let dissolved: f64 = problem.totals.iter().map(|(_, n)| n).sum();
    let from_phases: f64 = problem
        .phases
        .iter()
        .map(|(name, moles, _)| {
            2.0 * saturation_moles(name, kgw, temperature_k).map_or(*moles, |cap| moles.min(cap))
        })
        .sum();
    // A mixed crystal is a reviewed assemblage of end members rather than
    // one registry solid, so there is no single solubility to cap it with
    // and it keeps the pessimistic reading.
    let from_solid_solutions: f64 = problem
        .solid_solutions
        .iter()
        .map(|solid_solution| 2.0 * solid_solution.total_moles().0)
        .sum();
    (dissolved + from_phases + from_solid_solutions) / kgw
}

/// Every derived candidate phase whose elements can reach solution, for a
/// beaker holding `elements`.
///
/// Split out of `partition` because the element set a candidate list is
/// derived over is not always one vessel's. Two solutions combined by
/// fraction make a beaker whose elements only meet on mixing, and the
/// solid that pair can grow — Halite, from an iron *chloride* poured into
/// a *sodium* hydroxide — is proposed by neither source list. The MIX
/// path derives over the merged set through the same rule rather than
/// unioning two answers to a different question.
pub(super) fn vessel_has_carbonate(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        matches!(
            p.species.0.as_str(),
            "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "CO3-2" | "HCO3-" | "CO2(aq)" | "CO2"
        ) && p.moles.0 > 0.0
    })
}

#[derive(Clone, Copy)]
pub(super) struct PhaseCompetition {
    pub(super) fe_citrate_protected: bool,
    pub(super) cu_citrate_protected: bool,
    pub(super) carbonate_copper: bool,
    pub(super) copper_peroxide_blue: bool,
}

pub(super) fn phase_competition(vessel: &Vessel) -> PhaseCompetition {
    let citrate_moles: f64 = vessel
        .contents
        .iter()
        .filter(|p| {
            p.species.0 == "citric_acid"
                || p.species.0 == "C6H5O7-3"
                || p.species.0.contains("Citrate")
                || p.species.0 == "malic_acid"
        })
        .map(|p| p.moles.0)
        .sum();
    let element_moles = |symbol: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter_map(|p| {
                let formula = kerotakis_core::species::lookup(&p.species)
                    .map(|d| d.formula)
                    .unwrap_or(p.species.0.as_str());
                let counts = kerotakis_core::stoich::parse_formula(formula).ok()?;
                counts.counts.get(symbol).map(|n| p.moles.0 * *n)
            })
            .sum()
    };
    let fe_moles = element_moles("Fe");
    let cu_moles = element_moles("Cu");
    let fe_citrate_protected =
        citrate_moles > 1e-9 && fe_moles > 0.0 && citrate_moles >= 0.5 * fe_moles;
    let cu_citrate_protected =
        citrate_moles > 1e-9 && cu_moles > 0.0 && citrate_moles >= 0.25 * cu_moles;
    PhaseCompetition {
        fe_citrate_protected,
        cu_citrate_protected,
        carbonate_copper: vessel_has_carbonate(vessel) && cu_moles > 0.0,
        copper_peroxide_blue: kerotakis_core::solution_optics::copper_peroxide_blue(vessel),
    }
}

pub(super) fn phase_blocked(
    competition: PhaseCompetition,
    elements: &[(String, f64)],
    species_key: &str,
) -> bool {
    let has_fe = elements
        .iter()
        .any(|(el, _)| el.split('(').next().unwrap_or(el) == "Fe");
    let has_cu = elements
        .iter()
        .any(|(el, _)| el.split('(').next().unwrap_or(el) == "Cu");
    let has_s = elements
        .iter()
        .any(|(el, _)| el.split('(').next().unwrap_or(el) == "S");
    let is_cyanide_phase = species_key.to_ascii_lowercase().contains("prussian")
        || species_key.to_ascii_lowercase().contains("cyanide")
        || species_key.contains("Fe(CN)6")
        || elements
            .iter()
            .any(|(el, _)| el.to_ascii_lowercase().contains("cyanide"));
    (competition.fe_citrate_protected && has_fe && !is_cyanide_phase)
        || (competition.cu_citrate_protected && has_cu && !is_cyanide_phase)
        || (competition.carbonate_copper && has_cu && has_s)
        || (competition.copper_peroxide_blue && has_cu)
}

/// The sourced melting point of a hydrate row, if it has one.
pub(super) fn hydrate_melting_k(species: &str) -> Option<f64> {
    species::lookup_key(species)?.transitions?.melting_k
}

/// Whether a hydrate can crystallise now. Above its melting point a salt
/// hydrate gives up its water; the databases' van 't Hoff lines know nothing
/// of that and precipitated washing soda decahydrate at 90 °C.
pub(super) fn hydrate_can_form(vessel: &Vessel, species: &str) -> bool {
    hydrate_melting_k(species)
        .is_none_or(|limit| !vessel.hydrates_withheld && vessel.temperature.0 < limit - 1e-6)
}

/// Whether the vessel's aqueous problem offers a hydrate that could be
/// withheld.
pub(super) fn offers_meltable_hydrate(vessel: &Vessel) -> bool {
    partition(vessel).is_some_and(|problem| {
        problem.phases.iter().any(|(name, ..)| {
            derived::phase_by_name(name).is_some_and(|phase| {
                phase.waters > 0.0
                    && hydrate_melting_k(phase.species).is_some()
                    && hydrate_can_form(vessel, phase.species)
            })
        })
    })
}

/// A strong solution of nothing but salts of strong acids.
///
/// A drop of base in it would make a hydroxide, but there is none. In the
/// dilute solution the engine still finds one by itself where a metal ion
/// splits water. Past an ionic strength of about 2 the Davies equation, which
/// most metal ions here rest on, no longer says that ions screen each other:
/// its linear term takes over, at 13 mol/kg it makes nickel a million times
/// more active than it is, and nickel nitrate alone would drop nickel
/// hydroxide at pH 1. There no hydroxide is offered.
pub(super) fn is_strong_and_has_no_base(vessel: &Vessel) -> bool {
    /// Where 0.3·I has caught up with √I/(1+√I).
    const DAVIES_ENDS: f64 = 2.0;
    // More than water has of its own.
    if vessel.free_hydroxide > 1e-6 {
        return false;
    }
    let mut charges = 0.0;
    for portion in &vessel.contents {
        let key = portion.species.0.as_str();
        let of = |ion: &str| {
            species::lookup_key(ion)
                .and_then(|data| kerotakis_core::stoich::parse_formula(data.formula).ok())
                .map_or(0.0, |formula| formula.charge.powi(2))
        };
        match portion.phase {
            Phase::Gas => {}
            Phase::Aqueous if matches!(key, "O2" | "N2" | "CO2") => {}
            Phase::Aqueous if enthalpy::takes_up_no_acid(key) => {
                charges += portion.moles.0 * of(key);
            }
            Phase::Liquid if key == "water" => {}
            _ if portion.moles.0 <= TRACE => {}
            _ if enthalpy::is_salt_of_a_strong_acid(key) => {
                if let Some(row) = kerotakis_core::solubility::row_for(key) {
                    charges += row
                        .ions
                        .iter()
                        .map(|(ion, n)| portion.moles.0 * n * of(ion))
                        .sum::<f64>();
                }
            }
            _ => return false,
        }
    }
    let water_kg = water_moles(vessel) * kerotakis_core::constants::WATER_MOLAR_MASS_KG_PER_MOL;
    charges / 2.0 > DAVIES_ENDS * water_kg
}

/// Copper(II) and carbonate meeting in water give the basic carbonate,
/// Cu2(OH)2CO3, not the hydroxide: what the bench holds of carbonate is then
/// comparable with its copper, and not the little that water takes from air.
/// Copper hydroxide that is there already stays, as does copper that tartrate
/// holds.
pub(super) fn basic_copper_carbonate_forms(vessel: &Vessel) -> bool {
    let (mut copper, mut carbonate) = (0.0, 0.0);
    for portion in &vessel.contents {
        let key = portion.species.0.as_str();
        if matches!(key, "Cu(OH)2" | "CuO") && portion.phase == Phase::Solid
            || key.to_ascii_lowercase().contains("tartrate")
        {
            return false;
        }
        if portion.phase == Phase::Gas {
            continue;
        }
        let formula = species::lookup(&portion.species).map_or(key, |d| d.formula);
        let Ok(parsed) = kerotakis_core::stoich::parse_formula(formula) else {
            continue;
        };
        copper += portion.moles.0 * parsed.counts.get("Cu").copied().unwrap_or(0.0);
        carbonate += portion.moles.0
            * match key {
                "CO3-2" | "HCO3-" | "Na2CO3" | "NaHCO3" | "K2CO3" | "KHCO3" | "(NH4)2CO3"
                | "NH4HCO3" | "Cu2(OH)2CO3" => 1.0,
                _ => 0.0,
            };
    }
    copper > 0.0 && carbonate > 0.05 * copper
}

pub(super) fn append_candidate_phases(
    vessel: &Vessel,
    elements: &[String],
    phases: &mut Vec<(String, f64, f64)>,
) {
    // Every derived candidate phase whose elements can reach solution can
    // precipitate, amount 0 if no solid exists yet.
    //
    // Whether a redox conversion is available: two or more FAST_REDOX
    // elements means the coupled pe solve owns electron transfers between
    // them (mirrors `redox_coupling`); a lone one keeps the state it was
    // added in.
    let redox_partnered = {
        let mut bases: Vec<&str> = elements
            .iter()
            .map(|e| e.split('(').next().unwrap_or(e))
            .filter(|b| FAST_REDOX.contains(b))
            .collect();
        bases.sort_unstable();
        bases.dedup();
        bases.len() >= 2
    };
    // Solution-conditioned phase competition: a strong chelator keeps a
    // transition metal in solution, and carbonate-rich copper solutions
    // precipitate the blue hydroxide/carbonate rather than the green basic
    // sulfate patina. These are bounded selectivity rules on which solids
    // are OFFERED to the equilibrium solver; the solver still computes the
    // aqueous speciation and the amount of any allowed solid.
    // Something in the vessel that takes up acid.
    let base_present = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid | Phase::Solid)
            && matches!(
                p.species.0.as_str(),
                "OH-"
                    | "CO3-2"
                    | "HCO3-"
                    | "base_equivalents"
                    | "NaOH"
                    | "KOH"
                    | "Ca(OH)2"
                    | "Na2CO3"
                    | "NaHCO3"
            )
            && p.moles.0 > 0.0
    });
    let competition = phase_competition(vessel);
    let no_hydroxides = is_strong_and_has_no_base(vessel);
    let basic_carbonate = basic_copper_carbonate_forms(vessel);
    for cand in derived::candidate_phases() {
        if no_hydroxides && enthalpy::is_basic_solid(cand.species) {
            continue;
        }
        // Crystals with a measured curve have come out already
        // (`solubility::crystallise`).
        if kerotakis_core::solubility::row_for(cand.species).is_some() {
            continue;
        }
        // Basic copper(II) hydroxy-sulfates are slow-forming green patina
        // solids (the registry's own antlerite/brochantite/langite row says
        // they are the phases a cooling copper sulfate solution is
        // supersaturated against). Equilibrium supersaturation alone does
        // not nucleate the patina in a stirred bench-time copper sulfate
        // solution; it is therefore not offered as an instantaneous
        // precipitation candidate. An explicit solid portion still
        // participates through its own Mineral role.
        // Malachite likewise: it is the stable copper(II) solid in contact
        // with air, but fresh copper hydroxide does not turn into it in a
        // lesson. Copper meeting carbonate that was put in the water comes
        // down as the basic carbonate at once.
        // Basic copper nitrate is made by heating the nitrate; a solution of it
        // is a little past that limit on paper and stays clear.
        if matches!(
            cand.species,
            "antlerite" | "brochantite" | "langite" | "Cu2(OH)3NO3"
        ) || (cand.species == "Cu2(OH)2CO3" && !basic_carbonate)
        {
            continue;
        }
        // Nor does a mineral that a bench only has as rock.
        if kerotakis_core::mineral_rate::never_precipitates(cand.species) {
            continue;
        }
        // A solid already present as an inert redox spectator must not be
        // re-offered as a zero-amount precipitation candidate: its own
        // valence pool is held out of the solve, and offering the phase
        // again would let the conflicting dissolved pool precipitate onto
        // it and destabilise the equilibrium problem.
        if vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > TRACE
                && p.species.0 == cand.species
                && spectator_redox_solid(vessel, &p.species.0)
        }) {
            continue;
        }
        // Copper(II) oxide is made from the hydroxide, by a base and warmth.
        // A hot solution of a copper salt alone is a little past its limit on
        // paper and stays clear on the bench.
        if cand.species == "CuO"
            && !base_present
            && !vessel.contents.iter().any(|p| {
                p.phase == Phase::Solid && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
            })
        {
            continue;
        }
        // Ferric hydroxide is not stable in strongly acidic solution; the
        // aqueous solver already keeps iron(III) dissolved there, and
        // offering the hydroxide as a zero-amount candidate in dilute
        // iron(III) sulfate after hexacyanoferrate dosing precipitated a
        // speck of Fe(OH)3 that no bench at that pH shows.
        if cand.species == "Fe(OH)3" {
            let acidic_ferric_sulfate = vessel.contents.iter().any(|p| {
                p.species.0 == "Fe+3" && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            }) && vessel.contents.iter().any(|p| {
                p.species.0 == "SO4-2" && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            });
            if acidic_ferric_sulfate && !base_present
                || vessel
                    .solution
                    .as_ref()
                    .is_some_and(|s| s.ph.is_finite() && s.ph < 3.5)
            {
                continue;
            }
        }
        if phase_blocked(competition, &cand.elements, cand.species) {
            continue;
        }
        // A mixed crystal and a pure phase cannot both own the same mineral
        // formula in this first slice. PHREEQC's documented example poses
        // CaCO3 through the aragonite end member; allowing the normal
        // calcite candidate beside it would silently move calcium carbonate
        // out of the typed solid-solution ledger.
        let owned_by_solid_solution = vessel.solid_solutions.iter().any(|solid_solution| {
            solid_solution
                .components
                .iter()
                .any(|component| component.component.species().0 == cand.species)
        });
        if owned_by_solid_solution {
            continue;
        }
        // The typed HFO surface model books zinc as dissolved or bound —
        // its transport ledger and the PHREEQC oracle it is verified
        // against model sorption only. Zinc hydroxide (a candidate since
        // EXP-30) precipitating mid-column put 6.1e-6 mol of zinc in a
        // third pool that ledger does not carry. A reviewed scope
        // statement, not chemistry: the surface lessons run where the
        // hydroxide barely matters, and a surface-plus-precipitation
        // model would need its own review.
        if !vessel.surfaces.is_empty() && cand.species == "Zn(OH)2" {
            continue;
        }
        // Compare *base* elements. Once a dissolved species carries its
        // oxidation state — copper(II) is "Cu(2)", not "Cu" — a phase whose
        // elements are written plainly stops matching, and copper hydroxide
        // silently left the candidate list: 0.01 mol of Cu(2+) sat at
        // pH 9.9 in a solution that cannot exist.
        let all_present = cand.elements.iter().all(|(el, _)| {
            let want = el.split('(').next().unwrap_or(el);
            elements
                .iter()
                .any(|e| e.split('(').next().unwrap_or(e) == want)
        });
        // An element added in one oxidation state does not reach a phase
        // that holds it in another unless a redox partner is present — an
        // uncoupled element keeps its state (see FAST_REDOX), and posing a
        // ferric solid against ferrous totals invites PHREEQC's reaction
        // step to run the very conversion that curation stood down: iron(II)
        // plus lye precipitated iron(III) hydroxide with no oxidant in the
        // beaker.
        let state_reachable = cand.elements.iter().all(|(el, _)| {
            let base = el.split('(').next().unwrap_or(el);
            let Some(cand_state) = tagged_state(el) else {
                return true;
            };
            if redox_partnered && FAST_REDOX.contains(&base) {
                return true;
            }
            elements
                .iter()
                .filter(|e| e.split('(').next().unwrap_or(e) == base)
                .any(|e| match tagged_state(e) {
                    Some(s) => s == cand_state,
                    // A bare key books at a curated charge ("when we say
                    // iron, we mean iron(II)"); undeterminable states stay
                    // permissive rather than silently veto a phase.
                    None => derived::booking_ion(base)
                        .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
                        .map(|f| f.charge as i32 == cand_state)
                        .unwrap_or(true),
                })
        });
        let listed = phases.iter().any(|(name, ..)| name == &cand.name);
        // A phase with a kinetic barrier is withheld below its threshold.
        // Equilibrium alone would hand back the *stable* copper solid,
        // tenorite, and a beaker of copper sulfate and lye visibly gives
        // the metastable blue hydroxide instead. Which phase is reachable
        // is a statement about rates, so it lives in the registry as data
        // rather than as a branch in this solver.
        let peroxide_oxidant = cand.species == "CuO"
            && vessel.contents.iter().any(|p| {
                p.species.0 == "H2O2"
                    && p.moles.0 > 1e-6
                    && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            });
        let reachable = peroxide_oxidant
            || (basic_carbonate && cand.species == "Cu2(OH)2CO3")
            || species::lookup_key(cand.species)
                .and_then(|d| d.forms_only_above_k)
                .is_none_or(|floor| vessel.temperature.0 >= floor);
        let reachable = reachable
            && !kerotakis_core::phase_route::crystallises_with_water(
                cand.species,
                vessel.temperature.0,
            );
        let below_melting = cand.waters <= 0.0 || hydrate_can_form(vessel, cand.species);
        if all_present && state_reachable && !listed && reachable && below_melting {
            phases.push((cand.name.clone(), 0.0, 0.0));
        }
    }
}

/// Element coverage alone cannot express ligand coverage: wateq4f knows
/// both Ag and N(-3), but lacks silver ammines. Nitrate N(5) is not ammonia.
/// The silver case is now one row of the generic table in
/// `ligand_routing`; this predicate keeps its original routing phrase.
pub(super) fn needs_silver_ammine(elements: &[String]) -> bool {
    elements.iter().any(|element| element == "Ag")
        && elements.iter().any(|element| element == "N(-3)")
}

/// The routing phrase for a metal-ligand route that overrides the default.
pub(super) fn ligand_routing_phrase(db_tag: &str, pairs: &[(String, String)]) -> Phrase {
    if pairs.len() == 1 && pairs[0].0 == "Ag" && pairs[0].1 == "N(-3)" {
        return Phrase::bare(
            "routing.silver-ammine",
            "chosen because silver and reduced nitrogen require the silver-ammonia complexes present in minteq.v4.dat (NIST46.4 entries 204901 and 204902); elemental coverage in the default dataset does not include these ligand species",
        );
    }
    let families = pairs
        .iter()
        .map(|(metal, ligand)| {
            let family = crate::ligand_routing::ligand_family(ligand).unwrap_or(ligand.as_str());
            format!("{metal}-{family}")
        })
        .collect::<Vec<_>>()
        .join(", ");
    Phrase::new(
        "routing.metal-ligand-complexes",
        "chosen because {dataset} is the routed dataset that defines the metal-ligand complexes present ({families}); elemental coverage alone does not include these ligand species",
        vec![
            ("dataset".to_string(), Slot::text(format!("{db_tag}.dat"))),
            ("families".to_string(), Slot::text(families)),
        ],
    )
}

/// A typed refusal for a present metal-ligand family that no route defines
/// (or no single route defines together with every element).
pub(super) fn ligand_route_refusal(
    route: &crate::ligand_routing::LigandRoute,
    solver: &str,
) -> Option<SolveError> {
    use crate::ligand_routing::LigandRoute;
    let (reason, pairs, what) = match route {
        LigandRoute::Undefined { pairs } => (
            AqueousReason::MetalLigandComplexesUndefined,
            pairs,
            "no routed aqueous database defines",
        ),
        LigandRoute::Conflict { pairs } => (
            AqueousReason::MetalLigandRoutesConflict,
            pairs,
            "no single routed aqueous database defines, together with every element,",
        ),
        _ => return None,
    };
    let listed = pairs
        .iter()
        .map(|(metal, ligand)| format!("{metal}/{ligand}"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(SolveError::NotConverged {
        reason: Some(Box::new(reason.phrase())),
        solver: solver.to_string(),
        detail: format!(
            "{what} the metal-ligand complexes of {listed}; speciation without them is not modeled"
        ),
    })
}

/// A solid whose mineral elements hold an uncoupled fast-redox element in an
/// oxidation state different from the dissolved/aqueous state is kept as an
/// inert spectator rather than posed to equilibrium. Posing it would let the
/// fixed-pe solve transfer electrons between the solid and dissolved pools
/// without a conserved electron/charge ledger, changing the beaker's charge.
///
/// A split held in solution in several states INCLUDING the solid's own is
/// posed with nothing to trade electrons with (`held_split_isolation_block`),
/// so there the solid can only exchange its own state and does take part:
/// iron(III) made beside iron(III) hydroxide goes on precipitating.
pub(super) fn spectator_redox_solid(vessel: &Vessel, species_key: &str) -> bool {
    let Some(DerivedRole::Mineral { elements, .. }) = derived::role(species_key) else {
        return false;
    };
    let mut mineral_states: Vec<(&str, i32)> = Vec::new();
    for (element, _) in elements {
        let base = redox_base(element);
        if FAST_REDOX.contains(&base) {
            if let Some(state) = tagged_state(element) {
                mineral_states.push((base, state));
            }
        }
    }
    if mineral_states.is_empty() {
        return false;
    }
    let mut dissolved_states: BTreeMap<&str, BTreeSet<i32>> = BTreeMap::new();
    let redox_elements = &derived::index_for("wateq4f").redox_elements;
    let mut other_redox = false;
    for portion in &vessel.contents {
        if portion.moles.0 <= TRACE || !matches!(portion.phase, Phase::Aqueous | Phase::Liquid) {
            continue;
        }
        let Some(role) = derived::role(&portion.species.0) else {
            continue;
        };
        let elements = match role {
            DerivedRole::Dissolves(elements) => elements,
            DerivedRole::Mineral { elements, .. } => elements,
            DerivedRole::Solvent => continue,
        };
        for (element, _) in elements {
            let base = redox_base(element);
            if !FAST_REDOX.contains(&base) {
                other_redox |= redox_elements.contains(base)
                    && !matches!(base, "H" | "O")
                    && !RESPECIATION_SAFE_PARTNERS.contains(&base);
                continue;
            }
            let state = tagged_state(element).or_else(|| {
                derived::booking_ion(base)
                    .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
                    .map(|formula| formula.charge as i32)
            });
            if let Some(state) = state {
                dissolved_states.entry(base).or_default().insert(state);
            }
        }
    }
    let isolated = !other_redox && dissolved_states.len() == 1;
    mineral_states.iter().any(|(base, state)| {
        dissolved_states.get(base).is_some_and(|states| {
            let complete = states.len() == posable_fast_redox_states("wateq4f", base).len();
            !states.is_empty()
                && (!states.contains(state) || (states.len() > 1 && !(isolated && complete)))
        })
    })
}

/// Whether the brine model decides how much of this salt a mixture holds: it
/// has the salt's crystal and every element dissolved beside it. A curve
/// measured in pure water would stop ammonium chloride that lime uses up.
pub(super) fn brine_model_owns(vessel: &Vessel, key: &str) -> bool {
    let brine = derived::index_for("pitzer");
    if kerotakis_core::crystallisation::alone_in_solution(vessel, key)
        || !matches!(derived::role(key), Some(DerivedRole::Mineral { phase, .. }) if brine.has_phase(phase))
    {
        return false;
    }
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > kerotakis_core::OBSERVABLE_MOLES)
        .all(|p| match derived::role(&p.species.0) {
            Some(DerivedRole::Dissolves(elements) | DerivedRole::Mineral { elements, .. }) => {
                elements
                    .iter()
                    .all(|(element, _)| brine.has_element(element))
            }
            _ => true,
        })
}

/// Moles of a solid portion the aqueous engine must leave on the bottom:
/// all of it when the solution is already saturated with that curve salt
/// (`crystallisation::holds_solid`), what exceeds its measured
/// solubility at this trial temperature
/// (`crystallisation::dissolvable_moles`), whatever lies there as lumps that
/// dissolve over time (`mineral_rate::held_moles`), and what exceeds a bulk
/// salt's sourced solubility (`derived::undissolvable_moles`).
pub(super) fn held_moles(vessel: &Vessel, p: &Portion) -> f64 {
    if p.phase != Phase::Solid {
        return 0.0;
    }
    if is_a_dry_hydrate(vessel, &p.species.0) {
        return p.moles.0;
    }
    if kerotakis_core::crystallisation::holds_solid(vessel, &p.species.0)
        || derived::bounded_by_saturation_ledger(&p.species.0)
    {
        return p.moles.0;
    }
    let beyond_curve = if brine_model_owns(vessel, &p.species.0) {
        0.0
    } else {
        kerotakis_core::crystallisation::dissolvable_moles(vessel, &p.species.0, p.moles.0)
            .map_or(0.0, |x| (p.moles.0 - x).max(0.0))
    };
    beyond_curve
        .max(kerotakis_core::mineral_rate::held_moles(
            vessel,
            &p.species.0,
        ))
        .max(derived::undissolvable_moles(vessel, &p.species.0))
        .min(p.moles.0)
}

/// Whether this crystal lies there with nothing but other forms of its salt:
/// then it does not dissolve in the water that is part of it. Where it melts
/// in that water, `phase_route` has made the liquid already.
fn is_a_dry_hydrate(vessel: &Vessel, key: &str) -> bool {
    let salt_of = |key: &str| {
        let formula = species::lookup_key(key)?.formula;
        Some(kerotakis_core::phase_route::split_hydrate(formula).map_or(formula, |(salt, _)| salt))
    };
    derived::crystal_water(key) > 0.0
        && vessel
            .contents
            .iter()
            .filter(|p| p.moles.0 > TRACE && p.phase != Phase::Gas)
            .all(|p| p.phase == Phase::Solid && salt_of(&p.species.0) == salt_of(key))
}

/// Whether a liquid portion of this lies beside the solution rather than in it.
pub(super) fn is_undissolved(vessel: &Vessel, key: &str) -> bool {
    derived::undissolved_phase(key, vessel.temperature.0) == Phase::Liquid
}

/// A solid the databases know as a mineral, handed to them as dissolved: its
/// limit is the measured solubility, or the solution does not offer it.
pub(super) fn mineral_enters_totals(
    vessel: &Vessel,
    species: &str,
    elements: &[(String, f64)],
) -> bool {
    kerotakis_core::solubility::row_for(species).is_some()
        || phase_blocked(phase_competition(vessel), elements, species)
}

pub(super) fn partition(vessel: &Vessel) -> Option<Problem> {
    let mut kgw = 0.0;
    let mut totals: Vec<(String, f64)> = Vec::new();
    let mut phases: Vec<(String, f64, f64)> = Vec::new();
    let mut gases: Vec<(String, String, f64)> = Vec::new();
    let mut external_gases: Vec<ExternalGas> = Vec::new();
    let mut solutes = 0;
    let mut clock_co2_applied_mol = 0.0;
    let mut h2s_parcel_applied_mol = 0.0;
    let mut nh3_parcel_applied_mol = 0.0;

    let mut add_total = |el: &str, moles: f64| {
        if let Some(entry) = totals.iter_mut().find(|(e, _)| e == el) {
            entry.1 += moles;
        } else {
            totals.push((el.to_string(), moles));
        }
    };

    let mut elements: Vec<String> = Vec::new();
    let mut note_element = |el: &str| {
        if !elements.iter().any(|e| e == el) {
            elements.push(el.to_string());
        }
    };

    // Equivalent inventories must pose byte-identical nonlinear problems.
    // Vessel contents retain learner feed order, which is meaningful for the
    // narrative but not for an equilibrium state function. Accumulating and
    // emitting in that order changed PHREEQC's iteration path at trace scale.
    let mut contents: Vec<_> = vessel.contents.iter().collect();
    contents.sort_by(|a, b| {
        a.species
            .0
            .cmp(&b.species.0)
            .then_with(|| a.phase.cmp(&b.phase))
            .then_with(|| a.moles.0.total_cmp(&b.moles.0))
    });
    for p in contents {
        if p.phase == Phase::Gas {
            // Explicit gas boundaries are handled before analytical solutes.
            if let Some(volume) = vessel.headspace_volume() {
                // A freshly sealed jar of ordinary room air is the control
                // against which exhaled-breath CO2 is compared: its trace
                // atmospheric CO2 fraction (~400 ppm) stays as inert
                // headspace inventory at zero time rather than instantly
                // acidifying an unbuffered neutral indicator. Added or
                // biologically/chemically produced CO2 raises the fraction
                // above this bounded editorial threshold and dissolves
                // normally, as does CO2 in any vessel carrying a carbonate,
                // bicarbonate or acid solute.
                if p.species.0 == "CO2"
                    && matches!(
                        vessel.headspace,
                        kerotakis_core::vessel::Headspace::Sealed { .. }
                            | kerotakis_core::vessel::Headspace::PressureControlled { .. }
                    )
                {
                    let total_gas: f64 = vessel
                        .contents
                        .iter()
                        .filter(|q| q.phase == Phase::Gas)
                        .map(|q| q.moles.0)
                        .sum();
                    let trace_room_air = total_gas > 0.0 && p.moles.0 / total_gas <= 0.001;
                    let has_reactive_carbon = vessel.contents.iter().any(|q| {
                        matches!(
                            q.species.0.as_str(),
                            "Na2CO3"
                                | "K2CO3"
                                | "NaHCO3"
                                | "KHCO3"
                                | "CaCO3"
                                | "CO3-2"
                                | "HCO3-"
                                | "CO2(aq)"
                                | "H2CO3"
                                | "CH3COOH"
                                | "CH3COO-"
                        )
                    });
                    let has_solid = vessel
                        .contents
                        .iter()
                        .any(|q| q.phase == Phase::Solid && q.moles.0 > 0.0);
                    let has_solute = vessel.contents.iter().any(|q| {
                        q.phase != Phase::Gas && q.species.0 != "water" && q.moles.0 > 1e-12
                    }) || !vessel.unresolved_materials.is_empty()
                        || !vessel.material_objects.is_empty();
                    if trace_room_air && !has_reactive_carbon && !has_solid && has_solute {
                        continue;
                    }
                }
                // Only gases whose liquid exchange this adapter explicitly
                // supports enter PHREEQC. Nitrogen and oxygen are retained
                // as inert pressure/mass inventory: unrestricted equilibrium
                // turns room air into nitrate, a thermodynamic endpoint that
                // is kinetically impossible on a bench. Reviewed reactive
                // gases use the database's own dissolution equilibrium.
                let gas_phase = if p.species.0 == "NH3" {
                    Some("NH3(g)")
                } else {
                    derived::finite_headspace_gases()
                        .find(|(_, species)| *species == p.species.0)
                        .map(|(phase, _)| *phase)
                };
                let Some(phase) = gas_phase else {
                    continue;
                };
                // This is a conversion into PHREEQC's input convention,
                // not the lab's physical gas constant. Its native initializer
                // divides PV by R_LITER_ATM=0.0820597 (global_structures.h).
                // Using CODATA here silently changes supplied gas moles.
                const NATIVE_R_LITRE_ATM: f64 = 0.082_059_7;
                // A registry display formula may include a phase suffix
                // (NH3(aq)); it is not a native database phase identifier.
                // Use the reviewed capability mapping for supplied gas just
                // as we do for an initially empty gas component below.
                let partial_pressure =
                    p.moles.0 * NATIVE_R_LITRE_ATM * vessel.temperature.0 / volume.0;
                gases.push((phase.to_string(), p.species.0.clone(), partial_pressure));
                if p.species.0 == "NH3" {
                    // Gas and aqueous ammonia share reduced nitrogen. Bare
                    // N would admit nitrate/redox conversion of the dose.
                    note_element("N(-3)");
                } else if let Some(formula) = derived::gas_component_elements(phase) {
                    // SO2(g) notes `Sulfite`, never bare S (see helper).
                    for element in formula.keys() {
                        note_element(element);
                    }
                }
                solutes += 1;
            } else if let Some((phase, species)) = EQUILIBRIUM_GASES
                .iter()
                .find(|(_, species)| *species == p.species.0)
            {
                // A gas explicitly added to an external boundary is a
                // finite dose passing through the liquid. It sets the
                // pressure of its bubbles while it is available; whatever remains then vents.
                match external_gases
                    .iter_mut()
                    .find(|exchange| exchange.phase == *phase)
                {
                    Some(exchange) => exchange.initial_moles += p.moles.0,
                    None => external_gases.push(ExternalGas {
                        phase: phase.to_string(),
                        species: species.to_string(),
                        initial_moles: p.moles.0,
                        kind: ExternalGasKind::Dose,
                    }),
                }
                let gas_formula = phase.trim_end_matches("(g)");
                if let Some(formula) = crate::dbindex::parse_formula(gas_formula) {
                    for element in formula
                        .keys()
                        .filter(|element| *element != "H" && *element != "O")
                    {
                        note_element(element);
                    }
                }
                solutes += 1;
            }
            continue;
        }
        // A species this engine cannot place must not take the rest of the
        // vessel down with it. Bailing out here meant that adding one salt
        // PHREEQC has never heard of — thiosulfate, say — silently withdrew
        // the pH of the acid sitting beside it, and the vessel simply
        // stopped having a solution at all. The honesty pass names the
        // unmodelled substance; the acid still gets its answer.
        // Crystals of a curve salt deposited onto an already saturated
        // solution belong to the crystallisation ledger
        // (`kerotakis_core::crystallisation`); entering them as a freely
        // dissolving solid would undo the crystallisation on this step.
        // Crystals the cooling of their own dissolution leaves undissolved
        // stay on the bottom too: only the dissolvable amount is entered.
        let held = held_moles(vessel, p);
        if held >= p.moles.0 {
            continue;
        }
        let entered = p.moles.0 - held;
        let Some(role) = derived::role(&p.species.0) else {
            continue;
        };
        match role {
            // Ice is a separate, pure compartment. Only liquid solvent
            // defines the solution mass and its molalities.
            DerivedRole::Solvent if p.phase == Phase::Liquid => {
                kgw += p.moles.0 * WATER_MOLAR_MASS / 1000.0
            }
            DerivedRole::Solvent => {}
            DerivedRole::Dissolves(_) if species::is_acid_base_basis(&p.species.0) => {}
            DerivedRole::Dissolves(els) => {
                solutes += 1;
                for (el, coeff) in els {
                    add_total(el, entered * coeff);
                    note_element(el);
                }
                // Crystals bring their water along.
                if p.phase == Phase::Solid {
                    kgw +=
                        derived::crystal_water(&p.species.0) * entered * WATER_MOLAR_MASS / 1000.0;
                }
            }
            DerivedRole::Mineral {
                phase,
                elements: els,
            } => {
                solutes += 1;
                if p.phase == Phase::Solid && spectator_redox_solid(vessel, &p.species.0) {
                    continue;
                }
                if p.phase == Phase::Solid
                    && p.species.0 == "Prussian_blue"
                    && !vessel_has_carbonate(vessel)
                {
                    // A raw Prussian blue precipitate is kinetically
                    // persistent in acid citrate/ferrocyanide solution;
                    // carbonate is the condition that lets it dissolve.
                    // Keep the solid unposed rather than re-dissolving it
                    // into the citrate complex, and do not note its
                    // ferrocyanide element as an aqueous component (that
                    // would route the remaining solution through minteq's
                    // extended chemistry for no dissolved ferrocyanide).
                    continue;
                }
                for (el, _) in els {
                    note_element(el);
                }
                if p.phase == Phase::Solid
                    || (p.phase == Phase::Liquid && is_undissolved(vessel, &p.species.0))
                {
                    if mineral_enters_totals(vessel, &p.species.0, els) {
                        // The solution conditions do not offer this solid;
                        // let its conserved elements re-equilibrate into
                        // the aqueous totals instead of keeping the phase.
                        for (el, coeff) in els {
                            add_total(el, entered * coeff);
                        }
                        let waters = derived::phase_by_name(phase).map_or(0.0, |p| p.waters);
                        kgw += waters * entered * WATER_MOLAR_MASS / 1000.0;
                    } else if let Some(entry) = phases.iter_mut().find(|(name, ..)| name == phase) {
                        entry.1 += entered;
                    } else {
                        phases.push((phase.clone(), entered, 0.0));
                    }
                } else {
                    for (el, coeff) in els {
                        add_total(el, p.moles.0 * coeff);
                    }
                }
            }
        }
    }

    for surface in &vessel.surfaces {
        solutes += 1;
        // SURFACE is reconstructed from its neutral Hfo_*OH reference on
        // every PHREEQC pass. Return water previously released by ligand
        // exchange to that interface reference before solving again, just
        // as the bound sorbates below are returned to the element totals.
        kgw -= surface.water_release.0 * WATER_MOLAR_MASS / 1000.0;
        for occupied in &surface.occupancy {
            let sorbate = occupied.sorbate.species();
            let Some(DerivedRole::Dissolves(els)) = derived::role(&sorbate.0) else {
                continue;
            };
            for (el, coeff) in els {
                add_total(el, occupied.moles.0 * coeff);
                note_element(el);
            }
        }
    }

    for exchange in &vessel.exchanges {
        solutes += 1;
        // Unlike a SURFACE, an EXCHANGE assemblage can be reconstructed from
        // its bound complexes directly (`NaX`, `CaX2`, ...). Do not return
        // these cations to SOLUTION totals as well or they would be counted
        // twice. They are still noted so dissolved readback and candidate
        // phases include every material element the exchanger can release.
        for occupied in &exchange.occupancy {
            if occupied.ion == ExchangeIon::Hydrogen {
                continue;
            }
            let ion = occupied.ion.species();
            let Some(DerivedRole::Dissolves(els)) = derived::role(&ion.0) else {
                continue;
            };
            for (element, _) in els {
                note_element(element);
            }
        }
    }

    for solid_solution in &vessel.solid_solutions {
        solutes += 1;
        // SOLID_SOLUTIONS owns these formula units directly. Do not also
        // return them to SOLUTION totals or a pure EQUILIBRIUM_PHASE.
        for component in &solid_solution.components {
            for element in solid_solution_component_elements(component.component) {
                note_element(element);
            }
        }
    }

    // EXP-57: the carbon the gas-exchange clock decided crossed the
    // surface this step, applied to the ELEMENT TOTALS.
    //
    // The totals are the one representation both halves of this adapter
    // already agree on: the input writes them into `SOLUTION`, and the
    // readback books every dissolved element back through
    // `derived::booking_ion`. Carbon that arrived from the room is
    // therefore speciated and KEPT, with no new machinery on either side.
    //
    // Both of the more obvious routes were tried first and both failed
    // silently, which is why they are written down:
    //
    //   * A PHREEQC `REACTION` block. The engine accepted it and speciated
    //     it correctly, and the readback then dropped every atom — that
    //     rebuild walks the vessel's input PORTIONS, so an element with no
    //     portion of its own has nowhere to be booked. Measured: a beaker
    //     of hydroxide took up 7.6e-4 mol over thirty simulated days,
    //     announced every parcel, and came back holding water and sodium.
    //     The events and the vessel disagreed, and the vessel is what the
    //     next step reads.
    //   * Depositing a `CO2` portion into the ledger. `role("CO2")` is
    //     deliberately `None` — carbon dioxide is a GAS to this bench, not
    //     a dissolved solute — so the portion contributed nothing to the
    //     totals and never reached the engine at all.
    //
    // Outward transfer is clamped to the carbon actually present: a
    // solution cannot give back more than it holds, and an element total
    // driven negative is not a small error underneath PHREEQC.
    if clock_co2_bookable(vessel) {
        let carbon_now: f64 = totals
            .iter()
            .filter(|(el, _)| el == "C" || el.starts_with("C("))
            .map(|(_, moles)| *moles)
            .sum();
        let applied = vessel.pending_co2_transfer_mol.max(-carbon_now);
        clock_co2_applied_mol = applied;
        if applied != 0.0 {
            match totals.iter_mut().find(|(el, _)| el == "C") {
                Some(entry) => entry.1 += applied,
                None => totals.push(("C".to_string(), applied)),
            }
            if !elements.iter().any(|e| e == "C") {
                elements.push("C".to_string());
            }
            // A beaker of plain water holds no solutes at all, and the
            // refusal below would decline to solve it — so carbon the room
            // is delivering has to count as one, or the vessel that needs
            // this most is the one vessel that never gets a solve.
            solutes += 1;
        }
    }

    // The reduced-sulfur sibling of the clock parcel: hydrogen sulfide the
    // bounded acid/sulfide endpoint decided left the open beaker, applied to
    // the S(-2) element total exactly as the carbon parcel is applied to C.
    // H2S is neutral, so the charge-balanced pose re-speciates what is left
    // without inventing a proton; the H basis follows the announced gas.
    // Outward only, clamped to the reduced sulfur present (the clamp makes
    // `validate_clock_boundary` refuse rather than spend a partial parcel).
    if vessel.pending_h2s_transfer_mol != 0.0 {
        let sulfide_now: f64 = totals
            .iter()
            .filter(|(el, _)| el == "S(-2)")
            .map(|(_, moles)| *moles)
            .sum();
        let outward = vessel.pending_h2s_transfer_mol.min(0.0);
        let applied = outward.max(-sulfide_now);
        h2s_parcel_applied_mol = applied;
        if applied != 0.0 {
            if let Some(entry) = totals.iter_mut().find(|(el, _)| el == "S(-2)") {
                entry.1 += applied;
            }
        }
    }

    // The ammonia sibling: neutral NH3 the open-boundary film clock moved
    // out of the beaker, applied to the N(-3) total. Neutral, so the pose
    // re-speciates the rest without inventing a proton. Outward only and
    // clamped to the ammonia nitrogen present; a clamp makes
    // `validate_clock_boundary` refuse rather than spend a partial parcel.
    // Like the CO2 parcel, a sub-floor amount stays parked until enough
    // has crossed to be worth posing (and announcing).
    if vessel.pending_nh3_transfer_mol.abs() > kerotakis_core::clock::CO2_TRANSFER_FLOOR_MOL {
        let ammonia_now: f64 = totals
            .iter()
            .filter(|(el, _)| el == "N(-3)")
            .map(|(_, moles)| *moles)
            .sum();
        let outward = vessel.pending_nh3_transfer_mol.min(0.0);
        let applied = outward.max(-ammonia_now);
        nh3_parcel_applied_mol = applied;
        if applied != 0.0 {
            if let Some(entry) = totals.iter_mut().find(|(el, _)| el == "N(-3)") {
                entry.1 += applied;
            }
        }
    }

    // Unrepresented acids and ionic solutes must never inherit pure water's
    // pH. Neutral spectators may: they do not contribute to the acid/base
    // balance, and the solvent's autoionisation is still a real solution
    // state. `Problem::solvent_only` keeps that deliberately partial solve
    // from rebuilding or silencing the unrepresented material.
    if kgw <= 0.0
        || (solutes == 0 && (holds_unspeciated_acid(vessel) || holds_unspeciated_solute(vessel)))
    {
        return None;
    }
    let solvent_only = solutes == 0;
    append_candidate_phases(vessel, &elements, &mut phases);
    if vessel.owns_headspace_gas() {
        // A finite headspace must admit gases that can form from the
        // solution even when none was initially present.
        for (phase, species) in derived::finite_headspace_gases() {
            let required = derived::gas_component_elements(phase).unwrap_or_default();
            let all_present = required.keys().all(|el| elements.iter().any(|e| e == el));
            if all_present && !gases.iter().any(|(name, ..)| name == phase) {
                gases.push((phase.to_string(), species.to_string(), 0.0));
            }
        }
        // Couple finite NH3 to the SAME native solve as NH3/NH4+
        // protonation. Core Henry partitioning runs before this aqueous
        // tail and remains the fallback without a native wet solver; it
        // cannot determine acid trapping on its own. This capability is
        // finite-only: it introduces no open/swept ammonia reservoir.
        if elements.iter().any(|element| element == "N(-3)")
            && !gases.iter().any(|(_, species, _)| species == "NH3")
        {
            gases.push(("NH3(g)".to_string(), "NH3".to_string(), 0.0));
        }
    } else {
        // Explicit finite doses are admitted by the reviewed gas capability,
        // not by atmospheric abundance. Each is capped by supplied moles;
        // no persistent reservoir is created for an absent atmospheric gas.
        // A dose goes through the liquid as bubbles.
        for exchange in &external_gases {
            phases.push((
                exchange.phase.clone(),
                exchange.initial_moles,
                effervescence_log_partial_pressure(vessel),
            ));
        }
        // Reservoir boundaries do not own a gas inventory. An open vessel
        // sees room-air partial pressures; an inert nitrogen sweep drives
        // volatile products toward a near-zero partial pressure.
        let target = match vessel.headspace {
            // A zero-time dose (titration increment) has no time for
            // diffusive exchange with room air: only gas above the bubble
            // threshold (`effervescence_log_partial_pressure`) leaves.
            // See `Vessel::zero_time_dose`.
            Headspace::Open if vessel.zero_time_dose => {
                Some(effervescence_log_partial_pressure(vessel))
            }
            Headspace::Open => None,
            Headspace::Swept { .. } => Some(SWEPT_LOG_PARTIAL_PRESSURE),
            _ => unreachable!("finite gas boundaries handled above"),
        };
        for (phase, species, target_si) in ATMOSPHERIC {
            if let Some(exchange) = external_gases
                .iter()
                .find(|exchange| exchange.phase == *phase)
            {
                let _ = exchange; // the finite dose was added above
                continue;
            }
            // The CO2 clock owns both directions of finite-time film
            // transfer. Its signed parcel entered the analytical totals
            // above; offering a room-air sink here would discharge it a
            // second time. Bubbles remain a separate pressure boundary.
            let phase_target = if *phase == "CO2(g)"
                && vessel.co2_film_boundary
                && matches!(vessel.headspace, Headspace::Open)
            {
                effervescence_log_partial_pressure(vessel)
            } else {
                target.unwrap_or(*target_si)
            };
            // Gas formulas name bare elements; a gated row (H2S(g) needs
            // S(-2), not sulfate's S(6)) keys on the booked valence tag.
            let all_present = derived::atmospheric_row_applies(phase, &elements)
                // No clock owns hydrogen sulfide. On a timed open step the
                // -12 sink would be an infinite-time strip (alkaline Na2S
                // would lose essentially all its sulfide in one Wait), so a
                // gated row only acts where its target is not that sink:
                // zero-time effervescence and the inert sweep.
                && (derived::atmospheric_gate(phase).is_none() || target.is_some());
            let listed = phases.iter().any(|(name, ..)| name == phase);
            // EXP-57: the gate STAYS, and the reason is worth recording
            // because the task that led here asked for it to go.
            //
            // This phase carries zero moles, so PHREEQC can only ever take
            // carbon OUT through it — and carbon that is not dissolved
            // cannot be removed. Offering it to a vessel with no carbon
            // buys nothing and costs a great deal: `SOLUTION` is posed with
            // `pH 7 charge`, so pH is the charge-balancing variable, and
            // handing it a carbon reservoir to balance against moved 0.1 M
            // ammonium chloride from pH 5.2 to 3.54 and lost nitrogen
            // across the ammonia/ammonium split.
            //
            // What the gate was blocking was UPTAKE, and uptake no longer
            // comes through this phase at all: `GasExchangeClock` sizes it
            // and `partition` adds it to the element totals above. The
            // clock asks no question about carbon being present — a
            // solution holding none simply has the largest driving force
            // there is — so the beaker of hydroxide is answered without
            // touching this.
            if all_present && !listed {
                phases.push((phase.to_string(), 0.0, phase_target));
                external_gases.push(ExternalGas {
                    phase: phase.to_string(),
                    species: species.to_string(),
                    initial_moles: 0.0,
                    kind: ExternalGasKind::Reservoir,
                });
            }
        }
    }
    // A liquid that shares its layer with others goes on dissolving to its
    // activity there only.
    for (name, _, target_si) in &mut phases {
        let Some(phase) = derived::phase_by_name(name) else {
            continue;
        };
        if kerotakis_core::immiscible::row_for(phase.species).is_some() {
            let activity = kerotakis_core::co_boiling::activity_in_its_layer(vessel, phase.species);
            *target_si += activity.max(1e-9).log10();
        }
    }
    totals.sort_by(|a, b| a.0.cmp(&b.0));
    phases.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| a.2.total_cmp(&b.2))
    });
    gases.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.total_cmp(&b.2))
    });
    external_gases.sort_by(|a, b| {
        a.phase
            .cmp(&b.phase)
            .then_with(|| a.species.cmp(&b.species))
            .then_with(|| a.initial_moles.total_cmp(&b.initial_moles))
    });
    elements.sort();

    Some(Problem {
        kgw,
        solvent_only,
        clock_co2_applied_mol,
        h2s_parcel_applied_mol,
        nh3_parcel_applied_mol,
        totals,
        phases,
        gases,
        external_gases,
        surfaces: vessel.surfaces.clone(),
        exchanges: vessel.exchanges.clone(),
        solid_solutions: vessel.solid_solutions.clone(),
        elements,
    })
}
