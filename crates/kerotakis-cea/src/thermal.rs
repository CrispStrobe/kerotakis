//! The L2g bench solver: heating, decomposing and burning things.
//!
//! Where the aqueous engine owns solutions, this owns the dry, hot regime —
//! solids and gases exchanging with the vessel's atmosphere. It runs when
//! there is no liquid water to speak of and at least one species maps into
//! the NASA data.
//!
//! Two modelling choices, both deliberate and both visible to the user:
//!
//! * **The atmosphere is a reservoir, not inventory.** A vessel stands open
//!   in air: oxygen is available without being weighed in, and product
//!   gases leave. This mirrors the aqueous solver's escaping-gas phases,
//!   and it is what makes the problem well-posed — with no atmosphere,
//!   calcite below its decomposition point has no gas phase at all. Being a
//!   reservoir cuts one way only: the room may be warmed by what happens in
//!   the vessel, and may never pay for it. See
//!   [`crate::gibbs::OpenAtmosphere`].
//! * **Species map by composition, not by a hand-written table.** A solid
//!   `CaCO3` in the registry finds CEA's `CaCO3(cr)` because their formulas
//!   agree; nothing lists the pair.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use kerotakis_core::phrase::{Phrase, Slot};
use kerotakis_core::species::{self, Phase};
use kerotakis_core::{
    Equilibrator, Event, Kelvin, Moles, Portion, Provenance, SolveError, SpeciesId, ThermalMode,
    Vessel,
};

use crate::gibbs::{equilibrate_tp, CeaError, OpenAtmosphere};
use crate::nasa9::{db, Species};

/// Air, as mole fractions of the reservoir the vessel stands in.
const AIR: &[(&str, f64)] = &[("N2", 0.78), ("O2", 0.21)];

/// The balanced burn a liquid fuel announces once it has caught.
///
/// The composition and the energy both come out of the Gibbs solve; this
/// table only supplies the familiar written equation to put beside them,
/// because a reader recognises `2 CH₃OH + 3 O₂ → 2 CO₂ + 4 H₂O` and does
/// not recognise a mole table. A fuel earns a row here once its liquid
/// record actually burns in the solver — the row is a label, never the
/// reason anything happened.
const LIQUID_FUEL_COMBUSTION: &[(&str, &str)] = &[
    ("methanol", "2 CH₃OH(l) + 3 O₂(g) → 2 CO₂(g) + 4 H₂O(g)"),
    ("ethanol", "C₂H₅OH(l) + 3 O₂(g) → 2 CO₂(g) + 3 H₂O(g)"),
];

/// Below this temperature the thermal solver stands down and lets solids
/// be: equilibrium would oxidise every metal on the bench, and only
/// kinetics (L5) explains why the world is not like that.
pub const KINETIC_THRESHOLD_K: f64 = 500.0;

/// How much atmosphere participates, relative to the condensed matter in
/// the vessel. A beaker's headspace is small but never zero; this keeps the
/// oxygen supply generous enough not to be the limiting reagent by accident
/// while staying finite.
///
/// **This is a chemical control volume and nothing else.** It sizes two
/// things: how much oxygen a burn may draw on, and how much nitrogen is
/// there to dilute the gas phase. In a vessel held at a temperature the second
/// is why a carbonate gives way below its one-bar decomposition temperature:
/// the air carries the CO₂ off. Over a flame a charge that takes nothing from
/// the air stands under its own gas ([`Charge::under`]).
///
/// It is **not** a thermal mass the vessel owns. It used to act as one in
/// the adiabatic solve, which is how eight times the vessel's own moles of
/// air came to pay part of a calcination; [`crate::gibbs::OpenAtmosphere`]
/// is the rule that stops it. Enlarging or shrinking this number therefore
/// changes what the chemistry can reach and what the flame is diluted by,
/// and no longer changes who pays for an endothermic step.
const AIR_RATIO: f64 = 8.0;

/// The temperature the exhaust of an open burn is vented at, K.
///
/// The Gibbs solve answers the question the flame asks, and it answers it
/// correctly: at 2769 K a stoichiometric ethanol equilibrium really is
/// partly dissociated, and about a twelfth of the hydrogen really is loose
/// H₂ rather than water. That is the truth INSIDE the flame.
///
/// It was not the truth about what left the beaker. The products were
/// vented FROZEN at flame temperature — the transcript beside
/// `C₂H₅OH(l) + 3 O₂(g) → 2 CO₂(g) + 3 H₂O(g)` read "0.4677 mol water ↑,
/// 0.3425 mol carbon dioxide ↑, **0.0461 mol hydrogen ↑**", so the equation
/// the lab printed and the moles the lab counted disagreed with each other
/// by 9 % of the fuel's hydrogen. A plume does not stay at 2500 K on its
/// way to the ceiling: it cools within centimetres, the radicals recombine
/// long before anything could be collected, and what a bench catches over a
/// spirit burner is carbon dioxide and water.
///
/// So the gas half of the equilibrium is re-settled at this temperature
/// before it is vented. 1000 K is a flue temperature of the right order —
/// combustion exhaust leaves an open flame somewhere between a few hundred
/// K above ambient and about 1200 K — and, much more usefully, **the answer
/// does not depend on picking it exactly**: anywhere under about 1400 K a
/// C/H/O/N exhaust with the flame's own excess air leaves less than a
/// ten-thousandth of its hydrogen as H₂, so anything in the plausible flue
/// band gives the complete-combustion composition the printed equation
/// claims. `the_exhaust_temperature_hardly_matters` in
/// `tests/vented_products.rs` is that statement as a test rather than as a
/// promise.
///
/// **What this does NOT do** is book the recombination's heat. The energy
/// and the vessel's own temperature both stay the adiabatic flame's,
/// because that is what the flame was; the extra enthalpy released as the
/// exhaust cools leaves with the exhaust, which is exactly where it goes in
/// a room. A closed vessel would need that heat back, and a closed vessel
/// is not what this path models — see the module note on the atmosphere as
/// a reservoir.
const EXHAUST_K: f64 = 1000.0;

/// The composition the product gas has by the time it has left.
///
/// Takes the element budget of the GAS half of the flame equilibrium and
/// re-minimises it at [`EXHAUST_K`] over the gas half of the same pool. It
/// is the same solver, the same data and the same conserved elements — the
/// only thing that changes is the temperature the answer is asked at, so
/// nothing is created, destroyed or renamed on the way out.
///
/// `None` where there is no gas to vent; the caller falls back to the flame
/// composition where the re-solve does not converge, which keeps a
/// convergence failure from losing matter.
fn exhaust_composition(
    flame: &[(String, f64)],
    pool: &[&'static Species],
) -> Option<Vec<(String, f64)>> {
    let mut budget: BTreeMap<String, f64> = BTreeMap::new();
    let mut any_gas = false;
    for (name, moles) in flame {
        let Some(s) = db().get(name) else { continue };
        if !s.is_gas() || *moles <= 0.0 {
            continue;
        }
        any_gas = true;
        for (element, count) in &s.composition {
            *budget.entry(element.clone()).or_insert(0.0) += count * moles;
        }
    }
    if !any_gas {
        return None;
    }
    let gases: Vec<&'static Species> = pool.iter().copied().filter(|s| s.is_gas()).collect();
    equilibrate_tp(&budget, &gases, EXHAUST_K, 1.0)
        .ok()
        .map(|eq| eq.composition)
}

/// The registry row that names a CEA species, or a refusal.
///
/// The pool is built from nameable species, so a miss cannot normally
/// happen — but if it ever does, refuse rather than quietly lose matter.
fn registry_row(name: &str) -> Result<&'static species::SpeciesData, SolveError> {
    species::REGISTRY
        .iter()
        .find(|r| {
            cea_species(r.key).is_some_and(|mapped| {
                db().get(name).is_some_and(|product| {
                    mapped.composition == product.composition
                        && cea_identity_stem(&mapped.name) == cea_identity_stem(name)
                })
            })
        })
        .ok_or_else(|| {
            owned_thermal_error(
                Phrase::new(
                    "solver-reason.cea.registry-name-unknown",
                    "A CEA species has no matching name in the species registry: {name}.",
                    vec![("name".into(), Slot::text(name))],
                ),
                format!("the equilibrium contains {name}, which has no name in the registry"),
            )
        })
}

#[derive(Clone, Copy)]
enum CeaSolveContext {
    AdiabaticHp,
    IgnitionTpFallback,
    IsothermalTp,
}

enum CeaReasonKind {
    NoSpecies,
    DataOutOfRange,
    TemperatureNonfinite,
    NotConverged,
    EmptyBudget,
}

impl CeaSolveContext {
    fn reason_key(self, kind: CeaReasonKind) -> &'static str {
        match (self, kind) {
            (Self::AdiabaticHp, CeaReasonKind::NoSpecies) => {
                "solver-reason.cea.adiabatic-hp.no-species"
            }
            (Self::AdiabaticHp, CeaReasonKind::DataOutOfRange) => {
                "solver-reason.cea.adiabatic-hp.data-out-of-range"
            }
            (Self::AdiabaticHp, CeaReasonKind::TemperatureNonfinite) => {
                "solver-reason.cea.adiabatic-hp.temperature-nonfinite"
            }
            (Self::AdiabaticHp, CeaReasonKind::NotConverged) => {
                "solver-reason.cea.adiabatic-hp.not-converged"
            }
            (Self::AdiabaticHp, CeaReasonKind::EmptyBudget) => {
                "solver-reason.cea.adiabatic-hp.empty-budget"
            }
            (Self::IgnitionTpFallback, CeaReasonKind::NoSpecies) => {
                "solver-reason.cea.ignition-tp-fallback.no-species"
            }
            (Self::IgnitionTpFallback, CeaReasonKind::DataOutOfRange) => {
                "solver-reason.cea.ignition-tp-fallback.data-out-of-range"
            }
            (Self::IgnitionTpFallback, CeaReasonKind::TemperatureNonfinite) => {
                "solver-reason.cea.ignition-tp-fallback.temperature-nonfinite"
            }
            (Self::IgnitionTpFallback, CeaReasonKind::NotConverged) => {
                "solver-reason.cea.ignition-tp-fallback.not-converged"
            }
            (Self::IgnitionTpFallback, CeaReasonKind::EmptyBudget) => {
                "solver-reason.cea.ignition-tp-fallback.empty-budget"
            }
            (Self::IsothermalTp, CeaReasonKind::NoSpecies) => {
                "solver-reason.cea.isothermal-tp.no-species"
            }
            (Self::IsothermalTp, CeaReasonKind::DataOutOfRange) => {
                "solver-reason.cea.isothermal-tp.data-out-of-range"
            }
            (Self::IsothermalTp, CeaReasonKind::TemperatureNonfinite) => {
                "solver-reason.cea.isothermal-tp.temperature-nonfinite"
            }
            (Self::IsothermalTp, CeaReasonKind::NotConverged) => {
                "solver-reason.cea.isothermal-tp.not-converged"
            }
            (Self::IsothermalTp, CeaReasonKind::EmptyBudget) => {
                "solver-reason.cea.isothermal-tp.empty-budget"
            }
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::AdiabaticHp => "the adiabatic enthalpy-pressure solve",
            Self::IgnitionTpFallback => "the ignition-temperature fallback solve",
            Self::IsothermalTp => "the fixed-temperature solve",
        }
    }
}

enum CeaOwnedFailure<'a> {
    NoSpecies(CeaSolveContext),
    OutOfRange {
        context: CeaSolveContext,
        species: &'a str,
        temperature: f64,
    },
    OutOfRangeTemperatureNonfinite {
        context: CeaSolveContext,
        species: &'a str,
    },
    NotConverged {
        context: CeaSolveContext,
        iterations: usize,
    },
    EmptyBudget(CeaSolveContext),
}

impl CeaOwnedFailure<'_> {
    fn phrase(self) -> Phrase {
        match self {
            Self::NoSpecies(context) => Phrase::bare(
                context.reason_key(CeaReasonKind::NoSpecies),
                &format!(
                    "No CEA species represent the requested elements in {}.",
                    context.description()
                ),
            ),
            Self::OutOfRange {
                context,
                species,
                temperature,
            } => Phrase::new(
                context.reason_key(CeaReasonKind::DataOutOfRange),
                &format!(
                    "Thermodynamic data for the CEA species {{species}} are unavailable at {{temperature}} K in {}.",
                    context.description()
                ),
                vec![
                    ("species".into(), Slot::text(species)),
                    ("temperature".into(), Slot::number(temperature.to_string())),
                ],
            ),
            Self::OutOfRangeTemperatureNonfinite { context, species } => Phrase::new(
                context.reason_key(CeaReasonKind::TemperatureNonfinite),
                &format!(
                    "Thermodynamic data for CEA species {{species}} were requested at a nonfinite temperature in {}.",
                    context.description()
                ),
                vec![("species".into(), Slot::text(species))],
            ),
            Self::NotConverged {
                context,
                iterations,
            } => Phrase::new(
                context.reason_key(CeaReasonKind::NotConverged),
                &format!(
                    "The CEA equilibrium did not converge after {{iterations}} iterations in {}.",
                    context.description()
                ),
                vec![("iterations".into(), Slot::number(iterations.to_string()))],
            ),
            Self::EmptyBudget(context) => Phrase::bare(
                context.reason_key(CeaReasonKind::EmptyBudget),
                &format!("The element budget is empty in {}.", context.description()),
            ),
        }
    }
}

fn cea_solve_error(error: &CeaError, context: CeaSolveContext) -> SolveError {
    let reason = match error {
        CeaError::NoSpecies => CeaOwnedFailure::NoSpecies(context),
        CeaError::OutOfRange(species, temperature) if temperature.is_finite() => {
            CeaOwnedFailure::OutOfRange {
                context,
                species,
                temperature: *temperature,
            }
        }
        CeaError::OutOfRange(species, _) => {
            CeaOwnedFailure::OutOfRangeTemperatureNonfinite { context, species }
        }
        CeaError::NotConverged(iterations) => CeaOwnedFailure::NotConverged {
            context,
            iterations: *iterations,
        },
        CeaError::EmptyBudget => CeaOwnedFailure::EmptyBudget(context),
    };
    owned_thermal_error(reason.phrase(), error.to_string())
}

fn owned_thermal_error(reason: Phrase, detail: impl Into<String>) -> SolveError {
    SolveError::NotConverged {
        reason: Some(Box::new(reason)),
        solver: "cea-thermal".into(),
        detail: detail.into(),
    }
}

/// The iron oxides a burn can leave, with the equation each is reported by.
const IRON_OXIDE_BURNS: &[(&str, &str)] = &[
    ("Fe2O3", "4 Fe(s) + 3 O₂(g) → 2 Fe₂O₃(s)"),
    ("Fe3O4", "3 Fe(s) + 2 O₂(g) → Fe₃O₄(s)"),
];

/// Registry keys kept out of the equilibrium product pool.
///
/// The redox species (2026-11-25) joined the registry to switch on aqueous
/// redox and acid routes. Several have NASA records (NO, NO2, HNO3, Br2,
/// K2SO4, ...); admitting them changed burning-in-air flame temperatures
/// (codex lessons computed 2507 C against a reviewed 2566-2569 C) and broke
/// convergence of the zinc phase-feed controls. They stay out of the
/// combustion product pool until that is reviewed as its own lane.
// TODO(redox-species-20261125): admit NO/NO2 to combustion with a reviewed
// flame-temperature adjudication.
///
const CEA_WITHHELD: &[&str] = &["NO", "NO2", "HNO3", "Br2", "Cu(NO3)2", "KHSO4", "K2SO4"];

/// Registry keys the Gibbs route takes only as an oxidiser beside a fuel.
///
/// A metal nitrate or nitrite heated ON ITS OWN is owned by
/// `kerotakis_core::nitrate_decomposition`, which decomposes it from a
/// cited onset by cation class (2026-11-28 sweep, S2/S3): left to this
/// route, sodium nitrate went to its nitrite well below the 600 °C onset
/// Stern (1972) reports and then on to liquid sodium, with no oxygen booked.
/// Heated WITH a fuel (`kerotakis_core::combustion::holds_fuel`) it is the
/// oxidiser of a combustion, potassium nitrate and sugar, and that is this
/// route's: withholding the salt there too made the charge unmappable and
/// the mixture stopped burning at all (regression of #941).
///
/// Copper(II) sulfate joined (2026-12-01 sweep, D1) for the same reason:
/// heated alone through this route it became CuO + SO2 and the half mole of
/// O2 per formula unit was folded into the air reservoir and never reported.
/// `kerotakis_core::salt_decomposition` owns the salt heated on its own.
///
/// Magnesium sulfate followed (2026-12-28). Its gases were weighed against the
/// share of air in the vessel, so how hot a step ended went by how much gas it
/// made, and the next step began over fresh air and ended up to 60 K colder.
const CEA_FUEL_GATED: &[&str] = &[
    "NaNO3", "KNO3", "AgNO3", "Pb(NO3)2", "NaNO2", "KNO2", "CuSO4", "MgSO4",
];

/// Registry key → CEA species name, derived by matching chemical formulas.
fn mapping() -> &'static BTreeMap<&'static str, &'static str> {
    static MAP: OnceLock<BTreeMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = BTreeMap::new();
        for reg in species::REGISTRY {
            if CEA_WITHHELD.contains(&reg.key) {
                continue;
            }
            let Some(want) = formula_composition(reg.formula) else {
                continue;
            };
            let room_phase = reg.standard_phase;
            // Prefer the phase the registry says the substance is in, and
            // among equals the most stable form (lowest G at 298 K).
            let products = db()
                .species
                .values()
                .filter(|s| record_phase(s) == room_phase && s.composition == want)
                .min_by(|a, b| {
                    reference_distance(a)
                        .total_cmp(&reference_distance(b))
                        .then_with(|| reference_gibbs(a).total_cmp(&reference_gibbs(b)))
                });
            // CEA deliberately separates feed-only thermochemistry after
            // `END PRODUCTS`. The liquid alcohols — CH3OH(L), C2H5OH(L) —
            // live there: such a record may enter an energy balance, but
            // must never be invented as an equilibrium product. Prefer the
            // ordinary product set and consult that separate feed set only
            // when the requested room phase is absent.
            let reactants = db()
                .reactants
                .values()
                .filter(|s| record_phase(s) == room_phase && s.composition == want)
                .min_by(|a, b| {
                    reference_distance(a)
                        .total_cmp(&reference_distance(b))
                        .then_with(|| reference_gibbs(a).total_cmp(&reference_gibbs(b)))
                });
            let best = products.or(reactants);
            if let Some(s) = best {
                map.insert(reg.key, s.name.as_str());
            }
        }
        map
    })
}

/// CEA distinguishes liquids by record name, not by the numeric phase code:
/// nonzero codes also enumerate successive solid polymorphs.
fn record_phase(record: &Species) -> Phase {
    if record.is_gas() {
        Phase::Gas
    } else if record
        .name
        .split(',')
        .next()
        .is_some_and(|name| name.ends_with("(L)"))
    {
        Phase::Liquid
    } else {
        Phase::Solid
    }
}

/// Rank the room-phase identity only within its tabulated domain. Some solid
/// records start at 300 K; their lower endpoint is a safer identity anchor than
/// extrapolating a high-temperature liquid back to room temperature.
fn reference_temperature(record: &Species) -> Option<f64> {
    record
        .intervals
        .iter()
        .filter(|interval| interval.t_min <= interval.t_max)
        .map(|interval| 298.15_f64.clamp(interval.t_min, interval.t_max))
        .min_by(|a, b| (a - 298.15).abs().total_cmp(&(b - 298.15).abs()))
}

fn reference_distance(record: &Species) -> f64 {
    reference_temperature(record)
        .map(|t| (t - 298.15).abs())
        .unwrap_or(f64::MAX)
}

fn reference_gibbs(record: &Species) -> f64 {
    reference_temperature(record)
        .and_then(|t| record.g(t))
        .unwrap_or(f64::MAX)
}

fn in_record(record: &Species, temperature: f64) -> bool {
    record
        .intervals
        .iter()
        .any(|interval| temperature >= interval.t_min && temperature <= interval.t_max)
}

/// The registry identifies a substance; its actual portion determines the
/// thermochemical phase. Solid polymorphs compete only where their records
/// cover the input temperature. Never let a liquid pay a solid's feed energy.
fn feed_species(registry_key: &str, phase: Phase, temperature: f64) -> Option<&'static Species> {
    let anchor = cea_species(registry_key)?;
    db().species
        .values()
        .chain(db().reactants.values())
        .filter(|candidate| {
            candidate.composition == anchor.composition
                && cea_identity_stem(&candidate.name) == cea_identity_stem(&anchor.name)
                && record_phase(candidate) == phase
                && in_record(candidate, temperature)
        })
        .min_by(|a, b| {
            a.g(temperature)
                .unwrap_or(f64::MAX)
                .total_cmp(&b.g(temperature).unwrap_or(f64::MAX))
        })
        // Retain an identity for a typed, atomic out-of-range refusal. The
        // separate ignition feed continuation is checked explicitly below.
        .or(Some(anchor))
}

/// Reuse the solid heat-capacity model already charged by core heat():
/// the exact tabulated curve with held endpoints, or its constant fallback. This
/// is a model-limited superheated feed, not an extended NASA polynomial and
/// not an already melted feed. HP must still pay for any phase transition.
fn held_solid_feed(vessel: &Vessel, key: &str) -> Option<(&'static Species, f64, f64)> {
    let data = species::lookup_key(key)?;
    let Some(curve) = kerotakis_core::states::heat_capacity_curve(data, Phase::Solid) else {
        // Without a curve, heat() already uses the registry's constant Cp.
        // Carry that same sensible energy from a valid solid endpoint,
        // visibly model-limited, rather than extrapolating NASA coefficients
        // or silently throwing away the heat which the core charged.
        let record = cea_species(key)?;
        let (_, high) = record.t_range()?;
        let t = vessel.temperature.0;
        if record_phase(record) != Phase::Solid || !t.is_finite() || t <= high {
            return None;
        }
        let h =
            record.h(high)? + kerotakis_core::states::enthalpy_between(data, Phase::Solid, high, t);
        return h.is_finite().then_some((record, h, high));
    };
    if curve.phase != Phase::Solid {
        return None;
    }
    let interval = curve
        .intervals
        .iter()
        .filter(|i| i.t_min <= i.t_max)
        .max_by(|a, b| a.t_max.total_cmp(&b.t_max))?;
    let high = interval.t_max;
    let t = vessel.temperature.0;
    if t <= high || !t.is_finite() {
        return None;
    }
    let (name, _) = interval.reference.split_once(": ")?;
    let record = db().get(name)?;
    let anchor = cea_species(key)?;
    if record_phase(record) != Phase::Solid
        || record.composition != anchor.composition
        || !record.intervals.iter().any(|nasa| {
            interval.form == kerotakis_core::heat_capacity::CpForm::Nasa9
                && interval.t_min == nasa.t_min
                && interval.t_max == nasa.t_max
                && interval.coefficients.as_slice() == &nasa.coeffs[..7]
        })
    {
        return None;
    }
    let h = record.h(high)? + curve.enthalpy_between(high, t)?;
    h.is_finite().then_some((record, h, high))
}

/// The CEA species a registry key resolves to, if any. A fuel-gated
/// oxidiser ([`CEA_FUEL_GATED`]) resolves only through
/// [`cea_name_with_fuel`].
pub fn cea_name(registry_key: &str) -> Option<&'static str> {
    if CEA_FUEL_GATED.contains(&registry_key) {
        return None;
    }
    mapping().get(registry_key).copied()
}

/// [`cea_name`] for a charge that does (`fuel`) or does not hold a fuel.
pub fn cea_name_with_fuel(registry_key: &str, fuel: bool) -> Option<&'static str> {
    if fuel && CEA_FUEL_GATED.contains(&registry_key) {
        return mapping().get(registry_key).copied();
    }
    cea_name(registry_key)
}

/// Ungated: a fuel-gated oxidiser reaches this only as the feed of a charge
/// [`charge`] has already admitted with its fuel.
fn cea_species(registry_key: &str) -> Option<&'static Species> {
    let name = *mapping().get(registry_key)?;
    db().get(name).or_else(|| db().get_reactant(name))
}

/// The stated temperature domain of the open-air CEA route (formerly a clamp).
const CEA_ROUTE_MIN_K: f64 = 200.0;
const CEA_ROUTE_MAX_K: f64 = 6000.0;

fn enthalpy_within_record(species: &Species, temperature: f64) -> Option<f64> {
    if in_record(species, temperature) {
        return species.h(temperature);
    }
    // Preserve the explicit ignition-zone model for a feed-only liquid: the
    // zone is already vapour above the feed's upper bound. This is not a
    // continuation of its liquid polynomial or a licence for other phases.
    ignition_vapour(species, temperature)?.h(temperature)
}

fn ignition_vapour(species: &Species, temperature: f64) -> Option<&'static Species> {
    if db().get_reactant(&species.name).is_none()
        || record_phase(species) != Phase::Liquid
        || !species.t_range().is_some_and(|(_, hi)| temperature > hi)
    {
        return None;
    }
    db().species.values().find(|candidate| {
        candidate.is_gas()
            && candidate.composition == species.composition
            && cea_identity_stem(&candidate.name) == cea_identity_stem(&species.name)
            && in_record(candidate, temperature)
    })
}

#[cfg(test)]
fn outside_ranged_record(species: &Species, temperature: f64) -> bool {
    !in_record(species, temperature) && ignition_vapour(species, temperature).is_none()
}

fn cea_identity_stem(name: &str) -> &str {
    let name = name.split(',').next().unwrap_or(name);
    // Strip the final phase suffix, preserving parentheses in a chemical
    // formula: Cu(OH)2(cr) belongs to Cu(OH)2, never elemental Cu.
    if name.ends_with(')') {
        if let Some(index) = name.rfind('(') {
            return &name[..index];
        }
    }
    name
}

/// Element counts of a registry formula, ignoring charge and hydrate
/// notation (hydrates are not in the NASA condensed set).
fn formula_composition(formula: &str) -> Option<BTreeMap<String, f64>> {
    if formula.contains('·') || formula.contains(':') || formula.contains(['+', '-']) {
        return None;
    }
    let mut counts: BTreeMap<String, f64> = BTreeMap::new();
    let chars: Vec<char> = formula.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_uppercase() {
            return None;
        }
        let mut sym = chars[i].to_string();
        i += 1;
        while i < chars.len() && chars[i].is_ascii_lowercase() {
            sym.push(chars[i]);
            i += 1;
        }
        let mut digits = String::new();
        while i < chars.len() && chars[i].is_ascii_digit() {
            digits.push(chars[i]);
            i += 1;
        }
        let n: f64 = if digits.is_empty() {
            1.0
        } else {
            digits.parse().ok()?
        };
        *counts.entry(sym).or_insert(0.0) += n;
    }
    (!counts.is_empty()).then_some(counts)
}

/// Oxides this route reaches only through a compound of their metal.
///
/// Zinc oxide and corundum entered the registry (2026-11-20): zinc oxide so
/// that zinc carbonate has an oxide to decompose to, corundum as a reagent a
/// learner can put on the bench. Admitting
/// either as a product of EVERY hot charge would also open a route the solver
/// never had: a bare lump of zinc or a sheet of aluminium foil burning away
/// to oxide the moment it passes 500 K in room air. Whether a metal does that
/// is a question of oxidation kinetics — molten zinc and hot foil keep an
/// oxide skin and do not burn through, finely divided aluminium does — and
/// these records make no claim about it. So each such oxide is a candidate
/// product only when the charge already holds a compound of its metal (its
/// carbonate, hydroxide, or the oxide itself); for the bare metal alone the
/// pool is exactly what it was before these rows existed. Lead(II) oxide
/// joined (2026-11-30) as the residue of heated lead nitrate, under the same
/// rule: a bead of lead melting in air keeps its dross skin, and these rows
/// make no claim about how fast it oxidises.
const COMPOUND_ONLY_OXIDES: &[(&str, &str)] = &[("ZnO", "Zn"), ("Al2O3", "Al"), ("PbO", "Pb")];

/// The alkali metals. No thermal route may make one out of its salt.
const ALKALI_METALS: &[&str] = &["Li", "Na", "K", "Rb", "Cs"];

/// Element compositions of the [`COMPOUND_ONLY_OXIDES`] this charge may not
/// form, and of the alkali metals it may not make.
///
/// An alkali metal is withheld unless the charge already holds the metal
/// itself: reducing a sodium or potassium salt to the metal takes
/// electrolysis or a stronger reductant than anything a burner offers, and
/// the 2026-11-28 sweep caught this route turning hot sodium nitrite into
/// liquid sodium (S2). A lump of sodium burning in air still has its metal,
/// its vapour and its oxides to reach; only a charge without the metal loses
/// them. Pure-metal compositions (`Na`, `Na2`) are withheld; compounds are not.
fn withheld_oxides(mapped: &[(SpeciesId, f64)]) -> Vec<BTreeMap<String, f64>> {
    let mut withheld = withheld_compound_only_oxides(mapped);
    for metal in ALKALI_METALS {
        if mapped.iter().any(|(id, _)| id.0 == *metal) {
            continue;
        }
        for atoms in [1.0, 2.0] {
            withheld.push(BTreeMap::from([((*metal).to_string(), atoms)]));
        }
    }
    withheld
}

fn withheld_compound_only_oxides(mapped: &[(SpeciesId, f64)]) -> Vec<BTreeMap<String, f64>> {
    COMPOUND_ONLY_OXIDES
        .iter()
        .filter(|(_, metal)| {
            !mapped.iter().any(|(id, _)| {
                id.0 != *metal
                    && species::lookup_key(&id.0)
                        .and_then(|data| formula_composition(data.formula))
                        .is_some_and(|composition| composition.contains_key(*metal))
            })
        })
        .filter_map(|(oxide, _)| {
            species::lookup_key(oxide).and_then(|data| formula_composition(data.formula))
        })
        .collect()
}

/// The species a mixture of these elements may resolve into: exactly those
/// the registry can name, plus the atmosphere.
///
/// This is the honesty boundary made structural. The NASA data holds every
/// exotic carbide and nitride those elements could form; letting the
/// minimiser reach for one we cannot name would mean either dropping it
/// (losing mass) or showing the user a formula with no story attached.
/// Widening what the lab can discover is therefore a deliberate act:
/// name the substance in the registry, and the solver can find it.
/// Boiling point of the registry substance with this composition, K.
fn boiling_k(record: &Species) -> Option<f64> {
    species::REGISTRY
        .iter()
        .filter(|row| {
            cea_name(row.key)
                .and_then(|name| db().get(name))
                .is_some_and(|mapped| mapped.composition == record.composition)
        })
        .find_map(|row| row.transitions?.boiling_k)
}

/// Whether an element's vapour is made of this gas: sulfur and phosphorus
/// boil to larger molecules than the single atoms their formulas name.
fn is_the_vapour(gas: &Species) -> bool {
    let atoms: f64 = gas.composition.values().sum();
    !db().species.values().any(|other| {
        other.is_gas()
            && other.composition.keys().eq(gas.composition.keys())
            && gas.composition.len() == 1
            && other.composition.values().sum::<f64>() > atoms
    })
}

fn pool_for(elements: &[String], withheld: &[BTreeMap<String, f64>]) -> Vec<&'static Species> {
    let mut names: Vec<&'static str> = species::REGISTRY
        .iter()
        .filter_map(|r| cea_name(r.key))
        .collect();
    for (air, _) in AIR {
        names.push(air);
    }
    names.sort_unstable();
    names.dedup();
    let mut pool: Vec<&'static Species> = names
        .iter()
        .filter_map(|n| db().get(n))
        .filter(|s| {
            !s.composition.is_empty()
                && s.composition
                    .keys()
                    .all(|el| elements.iter().any(|e| e == el))
        })
        .collect();
    // Each registry key maps to one CEA record — the standard phase at
    // room temperature. The substance's other phases must be reachable
    // too, or the solver is structurally unable to boil or melt it: with
    // `water → H2O(L)` alone a hydrogen flame has no steam to make, and
    // the minimiser returns H2 and O2 sitting unreacted at 927 °C
    // labelled equilibrium (curiosity th-034); with `NaNO3 → NaNO3(a)`
    // alone, sodium above 500 K has no in-range condensed carrier and
    // leaves the vessel as an absurd nitrate vapour. Admit every
    // condensed record of identical composition (the (a)/(b)/(L) phase
    // families). The gas of that composition is admitted only when it is
    // unique — gas isomers share a composition without being phases of
    // anything — AND the condensed family's data ends below combustion
    // temperatures, so the vapour is the substance's only continuation.
    // Water qualifies (liquid record ends at 600 K); salt, magnesium and
    // iron do not (liquid records to 6000 K), which keeps burning
    // magnesium from venting itself as metal vapour and a salted flame
    // from inventing sodium chloride gas as an ignition.
    let siblings: Vec<&'static Species> = pool
        .iter()
        .flat_map(|mapped| {
            // The temperature where this substance's condensed data ends,
            // across its whole phase family. Water: 600 K. Salt, magnesium,
            // iron: their liquid records run to 6000 K.
            let condensed_top = db()
                .species
                .values()
                .filter(|s| !s.is_gas() && s.composition == mapped.composition)
                .filter_map(|s| s.t_range().map(|(_, hi)| hi))
                .fold(f64::NEG_INFINITY, f64::max);
            // The liquid record of iodine runs to 6000 K too, and iodine boils
            // at 457 K. Where the registry knows the boiling point, that counts.
            let boils = boiling_k(mapped).is_some_and(|k| k < 1000.0);
            db().species.values().filter(move |s| {
                s.composition == mapped.composition
                    && s.name != mapped.name
                    && (!s.is_gas()
                        || ((condensed_top < 1000.0 || (boils && is_the_vapour(s)))
                            && db()
                                .species
                                .values()
                                .filter(|o| o.is_gas() && o.composition == s.composition)
                                .count()
                                == 1))
            })
        })
        .collect();
    pool.extend(siblings);
    pool.retain(|s| !withheld.contains(&s.composition));
    pool.sort_by(|a, b| a.name.cmp(&b.name));
    pool.dedup_by(|a, b| a.name == b.name);
    pool
}

pub struct ThermalEquilibrator;

/// What the vessel offers the solver, and what it holds back.
#[derive(Clone)]
struct Charge {
    /// Element budget including the atmospheric reservoir.
    budget: BTreeMap<String, f64>,
    /// The atmosphere the vessel stands in, as species rather than
    /// elements: how much N2 and O2 was admitted. Both the reactants'
    /// enthalpy and the open-vessel rule that governs it need the amounts
    /// by name — see [`OpenAtmosphere`].
    air: BTreeMap<String, f64>,
    /// Registry species that mapped, with their amounts.
    mapped: Vec<(SpeciesId, f64)>,
    /// Phase-specific feed records, one per original portion (never coalesced).
    feeds: Vec<(&'static Species, f64, Option<f64>)>,
    /// At least one input came from CEA's feed-only section rather than its
    /// admissible equilibrium products (liquid methanol or ethanol).
    used_feed_thermo: bool,
    /// Core-owned, explicitly model-limited superheated solid feeds.
    solid_continuations: Vec<(SpeciesId, f64)>,
    /// Oxidiser salts with a decomposition row but no NASA record, beside a
    /// fuel and still below their cited onset: `(salt, onset K)`. Nothing is
    /// solved while one is held; see [`oxidiser_feeds`].
    held_oxidisers: Vec<(SpeciesId, f64)>,
}

/// An oxidiser salt beside a fuel, entered into the charge as the products
/// of its cited decomposition row.
///
/// Potassium chlorate has no record in NASA CEA's `thermo.inp`, so a charge
/// holding it and a fuel (sugar, sulfur, charcoal) used to decline outright:
/// the mixture did nothing at all, and an `ignite` showed only the potassium
/// flame colour (2026-12-01 follow-up to sweep D8). Heated alone the salt is
/// `kerotakis_core::salt_decomposition`'s; beside a fuel, past its cited
/// onset, its oxygen is what the fuel burns in. So any row of that table
/// whose salt has no NASA record enters this charge as its row's residues
/// and gases (each of which must have one), and the row's cited standard
/// reaction enthalpy prices the difference:
///
/// H(salt, T) = Σ n·H(product, T) − ΔH°r(298.15 K),
///
/// which assumes the reaction's ΔCp is zero, the same assumption the row
/// already makes when it decomposes the salt alone. The offset is carried
/// on the first residue's feed (one mole of KCl per mole of KClO3).
///
/// Returns `None` when this portion is not such a salt, its row does not
/// balance, or a product has no in-range record; `Some(Err(onset))` when it
/// is one but the vessel is below the onset that applies; otherwise the
/// feeds `(record, moles, enthalpy per mole)`.
#[allow(clippy::type_complexity)]
fn oxidiser_feeds(
    vessel: &Vessel,
    portion: &Portion,
) -> Option<Result<Vec<(&'static Species, f64, f64)>, f64>> {
    use kerotakis_core::salt_decomposition as salts;
    if !matches!(portion.phase, Phase::Solid | Phase::Liquid) {
        return None;
    }
    let row = salts::ROWS.iter().find(|r| r.salt == portion.species.0)?;
    if !salts::row_balances(row) {
        return None;
    }
    let onset = salts::onset_k(row, vessel)?;
    let t = vessel.temperature.0;
    if t < onset {
        return Some(Err(onset));
    }
    let mut feeds = Vec::new();
    for (index, (key, n)) in row.residues.iter().enumerate() {
        let record = [Phase::Solid, Phase::Liquid]
            .into_iter()
            .filter_map(|phase| feed_species(key, phase, t))
            .find(|s| in_record(s, t) && !s.is_gas())?;
        let mut h = enthalpy_within_record(record, t)?;
        if index == 0 {
            h -= row.heat_j_per_mol / n;
        }
        feeds.push((record, n * portion.moles.0, h));
    }
    if feeds.is_empty() {
        return None;
    }
    for (key, n) in row.gases {
        let record = feed_species(key, Phase::Gas, t).filter(|s| s.is_gas() && in_record(s, t))?;
        feeds.push((
            record,
            n * portion.moles.0,
            enthalpy_within_record(record, t)?,
        ));
    }
    Some(Ok(feeds))
}

/// An iodide of one metal and nothing else.
///
/// Air turns most of them into oxide and iodine if it is given time, and an
/// equilibrium gives it all the time there is: lead iodide went to its oxide
/// at 227 °C. On the bench the crystals melt first, at 412 °C, and it is the
/// melt that gives off violet vapour. No rate is known here, so the crystals
/// are left alone.
fn is_a_metal_iodide(key: &str) -> bool {
    species::lookup_key(key)
        .and_then(|data| formula_composition(data.formula))
        .is_some_and(|parts| {
            parts.len() == 2
                && parts.contains_key("I")
                && !["H", "C", "N", "O", "Cl", "Br"]
                    .iter()
                    .any(|other| parts.contains_key(*other))
        })
}

/// Whether the records here already call this solid a liquid while the bench,
/// which pays for its melting, still has it below its melting point. The two
/// sources differ by a few kelvins (calcium chloride 1048 and 1055 K); melted
/// here it would be melted twice.
fn waits_for_the_bench_to_melt_it(key: &str, t: f64) -> bool {
    /// Sources that agree better than this melt it at the same point.
    const APART_K: f64 = 0.5;
    let Some(melts) = species::lookup_key(key).and_then(|data| data.transitions?.melting_k) else {
        return false;
    };
    kerotakis_core::phase_route::fusion_enthalpy(key).is_some()
        && t <= melts + 1e-6
        && feed_species(key, Phase::Liquid, t).is_some_and(|record| {
            record_phase(record) == Phase::Liquid
                && in_record(record, t)
                && record
                    .t_range()
                    .is_some_and(|(low, _)| low < melts - APART_K)
        })
}

fn charge(vessel: &Vessel) -> Option<Charge> {
    // Liquid water means this is a solution: the aqueous engine owns it.
    let has_liquid_water = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid);
    if has_liquid_water {
        return None;
    }
    // Salts melting into one another stand below their own melting points,
    // where the records for the pure liquids do not reach.
    if kerotakis_core::melts::holds_a_mixed_melt(vessel) {
        return None;
    }
    // A metal and sulfur heated together, or the sulfide they made, are
    // `kerotakis_core::sulfide_synthesis`'s (D6, 2026-12-01 sweep): left to
    // this route the pair burnt to Fe3O4 and SO2 in room air and never met.
    if kerotakis_core::sulfide_synthesis::holds_synthesis_charge(vessel) {
        return None;
    }

    // Metal just won from its oxide is not handed straight back to the air.
    if vessel
        .step_start
        .as_ref()
        .is_some_and(|start| start.metal_made)
    {
        return None;
    }

    let mut budget: BTreeMap<String, f64> = BTreeMap::new();
    let mut mapped = Vec::new();
    let mut feeds = Vec::new();
    let mut solid_continuations = Vec::new();
    let mut condensed_moles = 0.0;
    let mut used_feed_thermo = false;
    let mut held_oxidisers = Vec::new();
    let fuel = kerotakis_core::combustion::holds_fuel(vessel);
    for p in &vessel.contents {
        if !fuel
            && p.phase == Phase::Solid
            && (is_a_metal_iodide(&p.species.0)
                || waits_for_the_bench_to_melt_it(&p.species.0, vessel.temperature.0))
        {
            return None;
        }
        let Some(cea) = cea_name_with_fuel(&p.species.0, fuel) else {
            match fuel.then(|| oxidiser_feeds(vessel, p)).flatten() {
                Some(Ok(products)) => {
                    for (s, moles, h) in products {
                        feeds.push((s, moles, Some(h)));
                        for (el, count) in &s.composition {
                            *budget.entry(el.clone()).or_insert(0.0) += count * moles;
                        }
                        if !s.is_gas() {
                            condensed_moles += moles;
                        }
                    }
                    mapped.push((p.species.clone(), p.moles.0));
                    continue;
                }
                Some(Err(onset)) => {
                    held_oxidisers.push((p.species.clone(), onset));
                    continue;
                }
                // Something here is outside the NASA data: decline.
                None => return None,
            }
        };
        used_feed_thermo |= db().get(cea).is_none() && db().get_reactant(cea).is_some();
        let s = feed_species(&p.species.0, p.phase, vessel.temperature.0)?;
        let enthalpy = if record_phase(s) == p.phase {
            enthalpy_within_record(s, vessel.temperature.0)
        } else {
            None
        };
        // An already paid core coexistence plateau has its own reviewed
        // fusion temperature and latent heat. It can differ slightly from
        // CEA's older temperature scale (Zn: 692.677 versus 692.730 K).
        // Reconstruct that owner's liquid enthalpy from an in-range solid
        // plus its sourced latent heat; never extend the liquid polynomial.
        let (s, enthalpy) = if enthalpy.is_none() && p.phase == Phase::Liquid {
            paid_plateau_liquid(vessel, &p.species.0)
                .map(|(solid, h)| (solid, Some(h)))
                .unwrap_or((s, None))
        } else {
            (s, enthalpy)
        };
        let (s, enthalpy) = if enthalpy.is_none() && p.phase == Phase::Solid {
            held_solid_feed(vessel, &p.species.0)
                .map(|(record, h, high)| {
                    solid_continuations.push((p.species.clone(), high));
                    (record, Some(h))
                })
                .unwrap_or((s, None))
        } else {
            (s, enthalpy)
        };
        feeds.push((s, p.moles.0, enthalpy));
        for (el, count) in &s.composition {
            *budget.entry(el.clone()).or_insert(0.0) += count * p.moles.0;
        }
        mapped.push((p.species.clone(), p.moles.0));
        if !s.is_gas() {
            condensed_moles += p.moles.0;
        }
    }
    if mapped.is_empty() {
        return None;
    }
    // A hot sealed atmosphere is a gas-law problem, not a combustion
    // equilibrium. Sending unchanged N2/O2/CO2 through the open-atmosphere
    // CEA route discarded every gas as exhaust, even though the headspace was
    // sealed. Stand down for this inert gas-only inventory; the bench's
    // pressure settlement retains it and applies P=nRT/V.
    if vessel.owns_headspace_gas()
        && condensed_moles == 0.0
        && mapped
            .iter()
            .all(|(id, _)| matches!(id.0.as_str(), "N2" | "O2" | "CO2"))
    {
        return None;
    }

    // The atmosphere the vessel stands in.
    // Keep the historical atmosphere floor for hot solids, but give an
    // organic fuel enough open-room oxygen to reach a fuel-lean flame. The
    // elemental oxygen demand for C/H/O matter is C + H/4 - O/2 mol O2;
    // a 20% margin avoids making the arbitrary teaching control volume the
    // limiting reagent.
    let stoich_o2 = budget.get("C").copied().unwrap_or(0.0)
        + budget.get("H").copied().unwrap_or(0.0) / 4.0
        - budget.get("O").copied().unwrap_or(0.0) / 2.0;
    let air_moles = ((condensed_moles.max(0.01)) * AIR_RATIO).max(stoich_o2.max(0.0) * 1.20 / 0.21);
    let mut air: BTreeMap<String, f64> = BTreeMap::new();
    for (name, fraction) in AIR {
        let Some(s) = db().get(name) else { continue };
        *air.entry(s.name.clone()).or_insert(0.0) += fraction * air_moles;
        for (el, count) in &s.composition {
            *budget.entry(el.clone()).or_insert(0.0) += count * fraction * air_moles;
        }
    }
    Some(Charge {
        budget,
        air,
        mapped,
        feeds,
        used_feed_thermo,
        solid_continuations,
        held_oxidisers,
    })
}

/// Bridge a liquid at the exact reviewed core fusion temperature, including
/// a pure liquid aliquot poured from a paid plateau. The liquid portion is
/// the owner's state; coexistence need not survive a phase-selective pour.
/// The added latent term is charged into HP, never granted to products.
fn paid_plateau_liquid(vessel: &Vessel, key: &str) -> Option<(&'static Species, f64)> {
    let melting = species::lookup_key(key)?.transitions?.melting_k?;
    if (vessel.temperature.0 - melting).abs() > 64.0 * f64::EPSILON * melting.abs()
        || !vessel
            .contents
            .iter()
            .any(|p| p.species.0 == key && p.phase == Phase::Liquid && p.moles.0 > 0.0)
    {
        return None;
    }
    let latent = kerotakis_core::phase_route::fusion_enthalpy(key)?;
    let solid = feed_species(key, Phase::Solid, melting)?;
    if record_phase(solid) != Phase::Solid || !in_record(solid, melting) {
        return None;
    }
    Some((solid, solid.h(melting)? + latent))
}

/// The core phase route has already spent the vessel's heat on sensible and
/// latent changes. A chemical solve with the same inventory cannot replace
/// those phase fractions with its preferred pure condensed phase.
fn chemical_inventory_unchanged(
    vessel: &Vessel,
    condensed: &[Portion],
    composition: &[(String, f64)],
    air: &BTreeMap<String, f64>,
) -> bool {
    // Owned gas and aqueous matter have additional partitioning/venting
    // contracts. Do not turn their settlement into a condensed-phase no-op.
    if vessel.contents.iter().any(|p| {
        !matches!(p.phase, Phase::Solid | Phase::Liquid)
            || !p.moles.0.is_finite()
            || p.moles.0 < 0.0
    }) {
        return false;
    }
    // Only hand back an existing, supported coexistence plateau. A species
    // without a core latent-heat route must not acquire a new permission to
    // remain an arbitrarily superheated solid through this guard.
    let has_plateau = vessel.contents.iter().any(|solid| {
        if solid.phase != Phase::Solid || solid.moles.0 <= 0.0 {
            return false;
        }
        let Some(melting) = species::lookup(&solid.species)
            .and_then(|data| data.transitions)
            .and_then(|transitions| transitions.melting_k)
        else {
            return false;
        };
        kerotakis_core::phase_route::fusion_enthalpy(&solid.species.0).is_some()
            && (vessel.temperature.0 - melting).abs() <= 64.0 * f64::EPSILON * melting.abs()
            && vessel.contents.iter().any(|liquid| {
                liquid.species == solid.species
                    && liquid.phase == Phase::Liquid
                    && liquid.moles.0 > 0.0
            })
    });
    let has_paid_liquid = vessel.contents.iter().any(|portion| {
        portion.phase == Phase::Liquid && paid_plateau_liquid(vessel, &portion.species.0).is_some()
    });
    if !has_plateau && !has_paid_liquid {
        return false;
    }
    let totals = |portions: &[Portion]| {
        let mut result = BTreeMap::new();
        for p in portions.iter().filter(|p| p.moles.0 > 0.0) {
            *result.entry(p.species.0.clone()).or_insert(0.0) += p.moles.0;
        }
        result
    };
    let same = |before: &BTreeMap<String, f64>, after: &BTreeMap<String, f64>| {
        before.len() == after.len()
            && before.iter().all(|(key, a)| {
                after.get(key).is_some_and(|b| {
                    a.is_finite()
                        && b.is_finite()
                        && (a - b).abs() <= 64.0 * f64::EPSILON * a.abs().max(b.abs())
                })
            })
    };
    if !same(&totals(&vessel.contents), &totals(condensed)) {
        return false;
    }
    let mut gases = BTreeMap::new();
    for (name, moles) in composition {
        let Some(species) = db().get(name) else {
            return false;
        };
        if species.is_gas() {
            gases.insert(name.clone(), *moles);
        }
    }
    // Check the actual solved atmosphere, not display-event thresholds: even
    // a new gas below the observable-event cutoff prevents this handoff.
    same(air, &gases)
}

impl Equilibrator for ThermalEquilibrator {
    fn name(&self) -> &'static str {
        "cea-thermal"
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        // Equilibrium is not the whole story. At room temperature a
        // magnesium ribbon is thermodynamically desperate to become oxide
        // and simply does not, because an oxide skin protects it — that is
        // kinetics, and it belongs to L5. Below this threshold the lab
        // leaves solids alone, which is also what a user sees on a bench.
        vessel.temperature.0 >= KINETIC_THRESHOLD_K && charge(vessel).is_some()
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let Some(charge) = charge(vessel) else {
            return Ok(Vec::new());
        };
        // BRD-041: equilibrium would burn methane and air the moment they
        // were warm. A real mixture below its autoignition temperature sits
        // there until a spark, and `ignite` IS the spark — it takes the
        // vessel to 1200 K, above every tabulated autoignition point. So a
        // warm, unsparked fuel is answered by name rather than burned, and
        // the slow clock's mechanism packs own whatever happens with time.
        let unsparked = kerotakis_core::combustion::unsparked_fuels(vessel);
        if !unsparked.is_empty() {
            return Ok(unsparked
                .into_iter()
                .map(|(fuel, autoignition_k)| Event::BelowAutoignition {
                    vessel: vessel.id,
                    fuel,
                    autoignition: kerotakis_core::Kelvin(autoignition_k),
                    temperature: vessel.temperature,
                })
                .collect());
        }
        // An oxidiser beside a fuel below its cited decomposition onset: the
        // lab holds no reviewed ignition temperature for the mixture, so it
        // burns nothing and says which datum is missing.
        if let Some((salt, onset)) = charge.held_oxidisers.first() {
            return Ok(vec![Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::NoReviewedDatum,
                Phrase::new(
                    "not-modeled.oxidiser-below-onset",
                    "{species} beside a fuel at {temperature} K: below its cited {onset} K decomposition onset the lab has no reviewed ignition temperature for the mixture, so nothing is burned and the contents are left as they are",
                    vec![
                        ("species".into(), Slot::text(salt.0.clone())),
                        ("temperature".into(), Slot::number(format!("{:.1}", vessel.temperature.0))),
                        ("onset".into(), Slot::number(format!("{onset:.1}"))),
                    ],
                ),
            )]);
        }
        // This route admits a room-air reservoir and vents its gaseous
        // products. A finite or swept boundary cannot borrow that reservoir:
        // doing so discards owned oxygen/nitrogen and even sealed products.
        // Leave the charge untouched until a boundary-specific energy and
        // matter balance is supported.
        if !matches!(vessel.headspace, kerotakis_core::vessel::Headspace::Open) {
            return Ok(vec![Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::BoundaryMismatch,
                Phrase::bare(
                    "not-modeled.cea-open-atmosphere-required",
                    "the open-air thermal equilibrium route does not add further equilibrium for this sealed, pressure-controlled or swept boundary; independently represented reactions and phase changes already booked are retained",
                ),
            )]);
        }
        let elements: Vec<String> = charge.budget.keys().cloned().collect();
        let mut pool = pool_for(&elements, &withheld_oxides(&charge.mapped));
        if charge.used_feed_thermo {
            let feed_stems = charge
                .mapped
                .iter()
                .filter_map(|(id, _)| {
                    let name = *mapping().get(id.0.as_str())?;
                    db().get_reactant(name)
                        .is_some()
                        .then(|| cea_identity_stem(name))
                })
                .collect::<Vec<_>>();
            pool.extend(
                ["CO2", "H2O", "H2", "O2", "N2"]
                    .into_iter()
                    .filter_map(|name| db().get(name)),
            );
            pool.extend(db().species.values().filter(|candidate| {
                candidate.is_gas()
                    && feed_stems
                        .iter()
                        .any(|stem| *stem == cea_identity_stem(&candidate.name))
            }));
            pool.sort_by(|a, b| a.name.cmp(&b.name));
            pool.dedup_by(|a, b| a.name == b.name);
            // A flame calculation needs the feed's vapour plus the small,
            // stable C/H/O/N gas set. The general dry-solid pool also
            // contains every named hydrocarbon with those elements; offering
            // unrelated isomers makes the minimisation ill-conditioned and
            // would let burning ethanol turn into hexane merely because both
            // names exist in the shelf registry.
            pool.retain(|species| {
                species.is_gas()
                    && (matches!(species.name.as_str(), "CO2" | "H2O" | "H2" | "O2" | "N2")
                        || feed_stems
                            .iter()
                            .any(|stem| *stem == cea_identity_stem(&species.name)))
            });
        }
        // Refuse, before any mutation, a vessel outside the route's stated
        // 200-6000 K domain instead of booking its charge at a clamped
        // temperature (unbooked or invented sensible heat).
        let t = vessel.temperature.0;
        if !(CEA_ROUTE_MIN_K..=CEA_ROUTE_MAX_K).contains(&t) {
            return Ok(vec![Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.cea-temperature-range",
                    "the thermochemical equilibrium route's temperature domain ({low}-{high} K): this vessel is at {temperature} K, so the equilibrium is refused rather than evaluated at a clamped temperature; its inventory is retained",
                    vec![
                        ("low".into(), Slot::number(format!("{CEA_ROUTE_MIN_K:.0}"))),
                        ("high".into(), Slot::number(format!("{CEA_ROUTE_MAX_K:.0}"))),
                        ("temperature".into(), Slot::number(format!("{t:.1}"))),
                    ],
                ),
            )]);
        }
        let context = if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
            CeaSolveContext::AdiabaticHp
        } else {
            CeaSolveContext::IsothermalTp
        };
        if let Some(outside) = charge
            .feeds
            .iter()
            .find(|(_, _, enthalpy)| enthalpy.is_none())
            .map(|(s, _, _)| *s)
        {
            return Err(cea_solve_error(
                &CeaError::OutOfRange(outside.name.clone(), t),
                context,
            ));
        }

        // Enthalpy the vessel and its share of the atmosphere carry into
        // the problem.
        let h_before: f64 = charge
            .feeds
            .iter()
            .map(|(_, moles, enthalpy)| {
                // Every feed was validated above; missing energy must never
                // silently disappear through a filter_map.
                enthalpy.expect("validated feed enthalpy") * moles
            })
            .sum::<f64>()
            + air_enthalpy(&charge, t);

        // An adiabatic vessel conserves enthalpy, so the products *and*
        // the temperature come out of one solve. Dividing a reaction's ΔH
        // by the vessel's own heat capacity would be wrong by orders of
        // magnitude here: a gram of burning magnesium heats the air around
        // it, not just the speck of oxide it leaves behind.
        if std::env::var("KERO_CEA_DEBUG").is_ok() {
            eprintln!(
                "CHARGE t={t:.1} budget={:?} mapped={:?} h_before={h_before:.4e} feed={}",
                charge.budget, charge.mapped, charge.used_feed_thermo
            );
        }
        // The vessel stands open. Its atmosphere is in the budget because
        // the chemistry needs it there — the oxygen a burn consumes, and
        // the nitrogen whose partial pressure sets where a carbonate gives
        // way — but it is the room's heat, not the vessel's. Carrying it
        // here lets the adiabatic search refuse to spend it.
        let atmosphere = OpenAtmosphere {
            admitted: charge.air.clone(),
            inlet_k: t,
            // A match lights a spot: what is solved then is the flame, and the
            // crucible has not come to its temperature.
            wall_j_per_k: if vessel.ignition {
                0.0
            } else {
                vessel.wall_heat_capacity()
            },
        };
        let adiabatic = matches!(vessel.thermal_mode, ThermalMode::Adiabatic);
        // A paid core plateau may require a phase fraction which a TP
        // minimizer cannot determine from temperature alone. Check the
        // chemical handoff before HP attempts to bisect that latent gap.
        // Only an unchanged inventory AND unchanged actual atmosphere can
        // return to core ownership; oxidation still proceeds through HP.
        if adiabatic
            && vessel.contents.iter().any(|portion| {
                portion.phase == Phase::Liquid
                    && paid_plateau_liquid(vessel, &portion.species.0).is_some()
            })
        {
            if let Ok(probe) = equilibrate_tp(&charge.budget, &pool, t, 1.0) {
                let mut condensed = Vec::new();
                for (name, moles) in &probe.composition {
                    let Some(record) = db().get(name) else {
                        continue;
                    };
                    if record.is_gas() || *moles <= 1e-12 {
                        continue;
                    }
                    condensed.push(Portion {
                        species: SpeciesId::new(registry_row(name)?.key),
                        moles: Moles(*moles),
                        phase: record_phase(record),
                    });
                }
                if chemical_inventory_unchanged(vessel, &condensed, &probe.composition, &charge.air)
                {
                    return Ok(Vec::new());
                }
            }
        }
        let (eq, feed_tp_fallback) = if adiabatic {
            match crate::gibbs::equilibrate_hp_open(
                &charge.budget,
                &pool,
                h_before,
                1.0,
                Some(&atmosphere),
            ) {
                Ok(eq) => (eq, false),
                // HP is the preferred flame calculation. The first liquid-
                // fuel slice retains a deterministic TP fallback at the
                // explicit ignition-zone temperature because CEA's
                // feed-only condensed record can leave the HP iteration
                // without a feasible initial temperature bracket. The event
                // provenance says which route was used.
                Err(_) if charge.used_feed_thermo => (
                    equilibrate_tp(&charge.budget, &pool, t, 1.0)
                        .map_err(|e| cea_solve_error(&e, CeaSolveContext::IgnitionTpFallback))?,
                    true,
                ),
                Err(e) => return Err(cea_solve_error(&e, CeaSolveContext::AdiabaticHp)),
            }
        } else {
            (
                equilibrate_tp(&charge.budget, &pool, t, 1.0)
                    .map_err(|e| cea_solve_error(&e, CeaSolveContext::IsothermalTp))?,
                false,
            )
        };
        // Over a flame the gas a solid gives off pushes the air aside. It leaves
        // in bulk once its own pressure is the room's, as steam does at the
        // boil: chalk near 900 °C, not where its carbon dioxide would reach a
        // hundredth of that in an air that keeps coming.
        let mut charge = charge;
        let mut h_before = h_before;
        let mut eq = eq;
        let mut under_own_gas = false;
        if adiabatic
            && !vessel.ignition
            && !charge.used_feed_thermo
            && !kerotakis_core::combustion::holds_fuel(vessel)
        {
            if let Some(own) = gas_the_air_has_no_part_in(&charge, &eq.composition) {
                let still = charge.under(own);
                let still_before = h_before - air_enthalpy(&charge, t) + air_enthalpy(&still, t);
                let around = OpenAtmosphere {
                    admitted: still.air.clone(),
                    ..atmosphere.clone()
                };
                if let Ok(settled) = crate::gibbs::equilibrate_hp_open(
                    &still.budget,
                    &pool,
                    still_before,
                    1.0,
                    Some(&around),
                ) {
                    // Below that temperature the solid keeps its gas.
                    if !still
                        .air
                        .iter()
                        .any(|(gas, held)| moles_in(&settled.composition, gas) > *held)
                    {
                        return Ok(Vec::new());
                    }
                    under_own_gas = true;
                    charge = still;
                    h_before = still_before;
                    eq = settled;
                    close_the_balance(&charge.budget, &charge.air, &mut eq.composition);
                }
            }
        }
        let t_final = eq.temperature;

        // Put the products back at the ignition temperature and compare
        // their enthalpy with the reactants'. The difference is the chemical
        // energy the adiabatic solve converted into sensible heat. This uses
        // the same NASA-9 records and exact equilibrium composition as the
        // flame-temperature solve; it is not inferred from a UI animation.
        let products_at_initial_t: f64 = eq
            .composition
            .iter()
            .filter_map(|(name, moles)| db().get(name)?.h(t).map(|h| h * moles))
            .sum();
        let reaction_energy_j = (h_before - products_at_initial_t).max(0.0);
        let mut dataset_sources = eq.sources.clone();
        dataset_sources.extend(
            charge
                .feeds
                .iter()
                .map(|(feed, _, _)| format!("{}: {}", feed.name, feed.reference)),
        );
        dataset_sources.sort();
        dataset_sources.dedup();

        // Map the result back: condensed species become vessel contents,
        // product gases leave, atmospheric gases return to the reservoir.
        //
        // The two halves are read at two different temperatures on purpose.
        // What STAYS in the vessel is at the flame's own equilibrium,
        // because that is the state the vessel is in. What LEAVES is read
        // at [`EXHAUST_K`], because a plume is not a flame and the frozen
        // dissociation products of one are not what comes off the other.
        let mut events = charge.solid_continuations.iter().map(|(id, high)| {
            Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.cea-solid-feed-cp-continuation",
                    "The solid {species} feed is at {temperature} K above its {high} K thermochemical range; its existing core endpoint-held heat-capacity model carries the sensible energy into this solve. This is a model-limited superheated feed, not validated thermochemistry outside the tabulated range.",
                    vec![
                        ("species".into(), Slot::text(id.0.clone())),
                        ("high".into(), Slot::number(high.to_string())),
                        ("temperature".into(), Slot::number(t.to_string())),
                    ],
                ),
            )
        }).collect::<Vec<_>>();
        let mut contents: Vec<Portion> = Vec::new();
        for (name, moles) in &eq.composition {
            let Some(s) = db().get(name) else { continue };
            if s.is_gas() || *moles <= 1e-12 {
                continue;
            }
            let reg = registry_row(name)?;
            contents.push(Portion {
                species: SpeciesId::new(reg.key),
                moles: Moles(*moles),
                // CEA distinguishes condensed phases in the record identity;
                // the room-temperature registry phase is not the solved phase.
                phase: if record_phase(s) == Phase::Liquid {
                    Phase::Liquid
                } else {
                    Phase::Solid
                },
            });
        }
        if adiabatic
            && chemical_inventory_unchanged(vessel, &contents, &eq.composition, &charge.air)
        {
            return Ok(Vec::new());
        }
        let vented = if under_own_gas {
            // The traces it splits into while hot are whole again when it
            // leaves.
            let gas = || eq.composition.iter().filter(|(name, _)| is_gas(name));
            let mut whole: Vec<_> = gas()
                .filter(|(name, _)| charge.air.contains_key(name))
                .cloned()
                .collect();
            close_the_balance(&elements_in(gas()), &charge.air, &mut whole);
            whole
        } else {
            exhaust_composition(&eq.composition, &pool).unwrap_or_else(|| {
                // The re-solve did not converge. Say what the flame said rather
                // than say nothing; the printed equation and these moles may
                // then disagree, which is the old behaviour and is at least not
                // a loss of matter.
                eq.composition.clone()
            })
        };
        for (name, moles) in &vented {
            let Some(s) = db().get(name) else { continue };
            if !s.is_gas() {
                continue;
            }
            // Air that stayed air is the reservoir's business; only what
            // the charge itself added to it was evolved. Skipping the whole
            // air species hid the oxygen a decomposition releases: copper
            // sulfate reported CuO + SO2 and an O atom per formula unit went
            // unreported (2026-12-01 sweep, D1).
            let evolved = moles - charge.air.get(name).copied().unwrap_or(0.0);
            if evolved < kerotakis_core::OBSERVABLE_MOLES {
                continue;
            }
            let reg = registry_row(name)?;
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new(reg.key),
                moles: Moles(evolved),
            });
        }

        // Report what changed among the solids.
        //
        // A solid that appears where there is no liquid is not a
        // precipitate and did not make anything go cloudy — magnesium
        // burnt in an empty beaker leaves an ash. The flag travels with
        // the event so the renderer can say "left behind" rather than
        // "came out of solution"; the event itself is unchanged, so a
        // quest claiming `precipitated:MgO` still matches.
        let dry = vessel.liquid_volume().0 <= 0.0
            && !contents.iter().any(|p| {
                matches!(p.phase, Phase::Liquid | Phase::Aqueous)
                    && p.moles.0 > kerotakis_core::OBSERVABLE_MOLES
            });
        for portion in &contents {
            let before = vessel.moles_of(&portion.species).0;
            let delta = portion.moles.0 - before;
            if delta >= kerotakis_core::OBSERVABLE_MOLES {
                events.push(Event::Precipitated {
                    vessel: vessel.id,
                    species: portion.species.clone(),
                    moles: Moles(delta),
                    dry,
                });
            }
        }
        // Per species and over every condensed phase it is in, not per
        // portion and solids only.
        //
        // `after` always summed the whole species; `before` read ONE portion
        // and only if that portion happened to be solid. A ribbon of
        // magnesium that a spark has taken past its 923 K melting point is a
        // liquid portion by the time the minimisation sees it, so it burned,
        // precipitated its oxide, and was never reported consumed — the
        // `Precipitated` loop above has no such guard, which is exactly the
        // asymmetry `kero codex lint` caught: six entries kept
        // `precipitated:MgO` and lost `consumed:Mg`.
        //
        // `combustion.rs` fixed the same defect on the core path and left
        // the reason: "Taking it from `Phase::Solid` alone would have burned
        // the diesel without consuming it, and the ledger would have carried
        // it forever." A fuel that burned has left the vessel whatever phase
        // was holding it.
        //
        // Gases are excluded because they have their own events above
        // (`GasEvolved`), not because they cannot be consumed.
        for (index, p) in vessel.contents.iter().enumerate() {
            if p.phase == Phase::Gas {
                continue;
            }
            // One event per species: skip if an earlier condensed portion of
            // the same species has already been counted.
            if vessel.contents[..index]
                .iter()
                .any(|c| c.species == p.species && c.phase != Phase::Gas)
            {
                continue;
            }
            let before: f64 = vessel
                .contents
                .iter()
                .filter(|c| c.species == p.species && c.phase != Phase::Gas)
                .map(|c| c.moles.0)
                .sum();
            let after: f64 = contents
                .iter()
                .filter(|c| c.species == p.species)
                .map(|c| c.moles.0)
                .sum();
            if before - after >= kerotakis_core::OBSERVABLE_MOLES {
                events.push(Event::Consumed {
                    vessel: vessel.id,
                    species: p.species.clone(),
                    moles: Moles(before - after),
                    remaining: Some(Moles(after)),
                });
            }
        }

        let burning_fuel = (!events.is_empty())
            .then(|| {
                LIQUID_FUEL_COMBUSTION.iter().find(|(key, _)| {
                    charge
                        .mapped
                        .iter()
                        .any(|(species, amount)| species.0 == *key && *amount > 1e-12)
                })
            })
            .flatten();
        if let Some((_, equation)) = burning_fuel {
            events.push(Event::ReactionOccurred {
                vessel: vessel.id,
                equation: equation.to_string(),
            });
        }
        // Burning iron names each oxide the minimisation actually left:
        // hematite in plenty of oxygen, magnetite where the oxygen ran short
        // or the flame sat on the hematite/magnetite boundary, both where
        // the lever rule mixed them.
        if !events.is_empty()
            && charge
                .mapped
                .iter()
                .any(|(species, amount)| species.0 == "Fe" && *amount > 1e-12)
        {
            for (oxide, equation) in IRON_OXIDE_BURNS {
                if contents
                    .iter()
                    .any(|portion| portion.species.0 == *oxide && portion.moles.0 > 1e-12)
                {
                    events.push(Event::ReactionOccurred {
                        vessel: vessel.id,
                        equation: equation.to_string(),
                    });
                }
            }
        }

        let changed = !events.is_empty();
        // Asked before the assignment, because it is a claim about what the
        // burn LEFT: a vessel that had something in it and now has nothing.
        let holds_nothing = contents.is_empty() && !vessel.contents.is_empty();
        vessel.contents = contents;

        // The temperature the adiabatic solve found.
        if changed && adiabatic && (t_final - vessel.temperature.0).abs() > 1.0 {
            let from = vessel.temperature;
            vessel.temperature = Kelvin(t_final);
            events.push(Event::TemperatureChanged {
                vessel: vessel.id,
                from,
                to: Kelvin(t_final),
            });
        }

        if changed {
            events.push(Event::ThermalEquilibrium {
                vessel: vessel.id,
                temperature: Kelvin(t_final),
                reaction_energy_j: (reaction_energy_j > 1.0).then_some(reaction_energy_j),
                holds_nothing,
                provenance: Provenance::new(
                    "Gibbs minimisation (Kerotakis)",
                    // A name, and nothing but a name.
                    "NASA CEA thermo.inp",
                    // `NASA-9` is the polynomial set's name and stays put;
                    // the rest is a sentence, and the fallback adds a
                    // second one. Nested rather than flattened so the
                    // German for "NASA-9 polynomials, ideal gas + pure
                    // condensed phases" is written once and the fallback
                    // clause wraps it.
                    {
                        let base = Phrase::new(
                            "provenance.model.nasa9-polynomials",
                            "{name} polynomials, ideal gas + pure condensed phases",
                            vec![(
                                "name".to_string(),
                                Slot::text("NASA-9"),
                            )],
                        );
                        if feed_tp_fallback {
                            Phrase::new(
                                "provenance.model.with-feed-tp-fallback",
                                "{model}; TP liquid-feed fallback at the explicit ignition-zone temperature",
                                vec![(
                                    "model".to_string(),
                                    Slot::phrase(base),
                                )],
                            )
                        } else {
                            base
                        }
                    },
                    dataset_sources,
                    if feed_tp_fallback {
                        Phrase::bare(
                            "routing.cea-feed-tp-fallback",
                            "liquid fuel used CEA's separate feed thermochemistry; HP did not bracket, so composition was solved at the explicit ignition-zone temperature and the reaction energy remains reported separately",
                        )
                    } else {
                        Phrase::bare(
                            "routing.dry-solids-and-gases",
                            "chosen because this vessel is dry solids and gases, which the aqueous engine does not model",
                        )
                    },
                ),
            });
        }
        Ok(events)
    }
}

fn moles_in(composition: &[(String, f64)], name: &str) -> f64 {
    composition
        .iter()
        .find(|(held, _)| held == name)
        .map_or(0.0, |(_, moles)| *moles)
}

fn is_gas(name: &str) -> bool {
    db().get(name).is_some_and(|record| record.is_gas())
}

fn elements_in<'a>(composition: impl Iterator<Item = &'a (String, f64)>) -> BTreeMap<String, f64> {
    let mut held = BTreeMap::new();
    for (name, moles) in composition {
        for (element, count) in db().get(name).into_iter().flat_map(|r| &r.composition) {
            *held.entry(element.clone()).or_insert(0.0) += count * moles;
        }
    }
    held
}

/// Give each gas the vessel stands under the moles its own element leaves for
/// it: the minimiser closes its balances to a few parts in a billion of all
/// the gas there is, and there is far more of it than the charge gave off.
fn close_the_balance(
    budget: &BTreeMap<String, f64>,
    around: &BTreeMap<String, f64>,
    composition: &mut [(String, f64)],
) {
    for gas in around.keys() {
        let Some(record) = db().get(gas) else {
            continue;
        };
        let own = record.composition.iter().find(|(element, _)| {
            !around.keys().any(|other| {
                other != gas
                    && db()
                        .get(other)
                        .is_some_and(|r| r.composition.iter().any(|(held, _)| held == *element))
            })
        });
        let Some((element, count)) = own else {
            continue;
        };
        let elsewhere = elements_in(composition.iter().filter(|(name, _)| name != gas))
            .get(element)
            .copied()
            .unwrap_or(0.0);
        let whole = budget.get(element).copied().unwrap_or(0.0);
        if let Some((_, moles)) = composition.iter_mut().find(|(name, _)| name == gas) {
            *moles = (whole - elsewhere).max(0.0) / count;
        }
    }
}

/// The gas a charge gives off while it takes nothing from the air and gives
/// it no oxygen, as shares of one mole. How far an oxide keeps its oxygen is
/// a matter of the oxygen in the air, so those charges stay under it.
fn gas_the_air_has_no_part_in(
    charge: &Charge,
    composition: &[(String, f64)],
) -> Option<BTreeMap<String, f64>> {
    /// The share that may go into traces, such as nitric oxide.
    const TRACE: f64 = 1e-3;
    if charge
        .air
        .iter()
        .any(|(gas, moles)| (moles_in(composition, gas) - moles).abs() > moles * TRACE)
    {
        return None;
    }
    let given: Vec<(&String, f64)> = composition
        .iter()
        .filter(|(name, _)| !charge.air.contains_key(name) && is_gas(name))
        .map(|(name, moles)| (name, *moles))
        .collect();
    let total: f64 = given.iter().map(|(_, moles)| moles).sum();
    if total <= kerotakis_core::OBSERVABLE_MOLES {
        return None;
    }
    let kept: Vec<_> = given
        .into_iter()
        .filter(|(_, moles)| *moles > total * TRACE)
        .collect();
    let total: f64 = kept.iter().map(|(_, moles)| moles).sum();
    Some(
        kept.into_iter()
            .map(|(name, moles)| (name.clone(), moles / total))
            .collect(),
    )
}

impl Charge {
    /// The same charge with as much of another gas over it as there was air.
    ///
    /// A breath of the air stays in it: over carbon dioxide alone the balances
    /// of carbon and of oxygen would be the same equation twice.
    fn under(&self, gas: BTreeMap<String, f64>) -> Charge {
        const BREATH: f64 = 0.01;
        let mut still = self.clone();
        let room: f64 = self.air.values().sum();
        let mut change = |name: &str, moles: f64| {
            for (element, count) in db().get(name).into_iter().flat_map(|r| &r.composition) {
                *still.budget.entry(element.clone()).or_insert(0.0) += count * moles;
            }
        };
        let mut around: BTreeMap<String, f64> = gas
            .into_iter()
            .map(|(name, share)| (name, share * room * (1.0 - BREATH)))
            .collect();
        for (name, moles) in &self.air {
            around.insert(name.clone(), moles * BREATH);
        }
        for (name, moles) in &self.air {
            change(name, -moles);
        }
        for (name, moles) in &around {
            change(name, *moles);
        }
        still.air = around;
        still
    }
}

fn air_enthalpy(charge: &Charge, t: f64) -> f64 {
    // The air that entered the problem, valued at the vessel's own
    // temperature. Whether it may still be worth that much once the solve
    // lands is `OpenAtmosphere`'s question, not this one's: what stays air
    // has its sensible change taken back out of the balance wherever it
    // would be paying for the chemistry rather than being warmed by it.
    charge
        .air
        .iter()
        .filter_map(|(name, moles)| Some(db().get(name)?.h(t)? * moles))
        .sum()
}

#[cfg(test)]
mod phase_handoff_tests {
    use super::*;

    #[test]
    fn unchanged_means_chemical_amounts_and_actual_atmosphere_not_visible_events() {
        let mut vessel = Vessel::new(kerotakis_core::VesselId(0), "beaker");
        vessel.deposit(SpeciesId::new("Zn"), Moles(0.075), Phase::Solid);
        vessel.deposit(SpeciesId::new("Zn"), Moles(0.025), Phase::Liquid);
        vessel.temperature = Kelvin(
            species::lookup_key("Zn")
                .unwrap()
                .transitions
                .unwrap()
                .melting_k
                .unwrap(),
        );
        let condensed = vec![Portion {
            species: SpeciesId::new("Zn"),
            moles: Moles(0.1),
            phase: Phase::Liquid,
        }];
        let air = BTreeMap::from([("N2".to_string(), 0.624), ("O2".to_string(), 0.168)]);
        let composition = vec![("N2".to_string(), 0.624), ("O2".to_string(), 0.168)];
        assert!(chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &composition,
            &air
        ));

        let mut away_from_plateau = vessel.clone();
        away_from_plateau.temperature.0 += 1.0;
        assert!(!chemical_inventory_unchanged(
            &away_from_plateau,
            &condensed,
            &composition,
            &air
        ));

        let mut consumed_oxygen = composition.clone();
        consumed_oxygen[1].1 -= 1e-7;
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &consumed_oxygen,
            &air
        ));
        let mut trace_product = composition.clone();
        trace_product.push(("NO2".to_string(), 1e-7));
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &trace_product,
            &air
        ));
        let mut consumed_zinc = condensed.clone();
        consumed_zinc[0].moles.0 -= 1e-9;
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &consumed_zinc,
            &composition,
            &air
        ));

        vessel.deposit(SpeciesId::new("O2"), Moles(1e-7), Phase::Gas);
        assert!(!chemical_inventory_unchanged(
            &vessel,
            &condensed,
            &composition,
            &air
        ));
    }
}

#[cfg(test)]
mod owned_failure_reason_tests {
    use super::*;

    #[test]
    fn typed_cea_failures_keep_context_reason_and_original_error_display() {
        let cases = [
            (
                CeaError::NoSpecies,
                CeaSolveContext::AdiabaticHp,
                "solver-reason.cea.adiabatic-hp.no-species",
            ),
            (
                CeaError::OutOfRange("private-CEA-species".into(), 1234.5),
                CeaSolveContext::IgnitionTpFallback,
                "solver-reason.cea.ignition-tp-fallback.data-out-of-range",
            ),
            (
                CeaError::OutOfRange("private-CEA-species".into(), f64::INFINITY),
                CeaSolveContext::IsothermalTp,
                "solver-reason.cea.isothermal-tp.temperature-nonfinite",
            ),
            (
                CeaError::NotConverged(17),
                CeaSolveContext::AdiabaticHp,
                "solver-reason.cea.adiabatic-hp.not-converged",
            ),
            (
                CeaError::EmptyBudget,
                CeaSolveContext::IsothermalTp,
                "solver-reason.cea.isothermal-tp.empty-budget",
            ),
        ];

        for (raw, context, key) in cases {
            let old_detail = raw.to_string();
            let error = cea_solve_error(&raw, context);
            assert_eq!(
                error.to_string(),
                format!("cea-thermal could not solve this state: {old_detail}")
            );
            assert_eq!(
                error.owned_reason().map(|reason| reason.key.as_str()),
                Some(key)
            );
        }
    }

    /// The bench says "no reviewed products" of a solid past its decomposition
    /// point unless it knows a route. This engine is one for every solid it
    /// has data for, and for no other.
    #[test]
    fn the_solids_this_engine_takes_apart_are_known_to_the_bench() {
        use kerotakis_core::salt_decomposition::{has_decomposition_route, BY_THE_THERMAL_ENGINE};
        for key in BY_THE_THERMAL_ENGINE {
            assert!(cea_name(key).is_some(), "{key}: no data here");
        }
        let missing: Vec<&str> = species::REGISTRY
            .iter()
            .filter(|s| s.standard_phase == Phase::Solid && cea_name(s.key).is_some())
            .filter(|s| s.transitions.is_some_and(|t| t.decomposition_k.is_some()))
            .filter(|s| !has_decomposition_route(s.key))
            .map(|s| s.key)
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn unknown_registry_name_has_owned_reason_and_unchanged_technical_detail() {
        let error = registry_row("unregistered-CEA-label").unwrap_err();
        assert_eq!(
            error.to_string(),
            "cea-thermal could not solve this state: the equilibrium contains unregistered-CEA-label, which has no name in the registry"
        );
        let reason = error.owned_reason().unwrap();
        assert_eq!(reason.key, "solver-reason.cea.registry-name-unknown");
        assert_eq!(
            reason.slots,
            vec![("name".into(), Slot::text("unregistered-CEA-label"))]
        );

        let detail = match &error {
            SolveError::NotConverged { detail, .. } => detail.clone(),
        };
        let event = Event::SolverFailed {
            vessel: kerotakis_core::VesselId(0),
            solver: "cea-thermal".into(),
            detail: detail.clone(),
            reason: error.owned_reason().cloned().map(Box::new),
        };
        for locale in [
            kerotakis_core::i18n::Locale::parse("de"),
            kerotakis_core::i18n::Locale::parse("fr"),
        ] {
            let phrase = reason.render(locale);
            let transcript = kerotakis_core::render::render_event_in(
                &event,
                kerotakis_core::render::Register::LV3,
                locale,
            );
            println!(
                "OWNED-UNKNOWN-REGISTRY-GUARD [{}] {transcript}",
                locale.code()
            );
            assert_ne!(
                phrase, reason.en,
                "the {locale:?} catalogue entry must be translated"
            );
            assert!(transcript.contains(&phrase));
            assert!(transcript.contains(&detail));
            assert!(transcript.contains("unregistered-CEA-label"));
        }
    }
}

#[cfg(test)]
mod record_domain_tests {
    use super::*;

    #[test]
    fn ranged_condensed_records_refuse_outside_and_admit_their_boundaries() {
        let mut checked = 0;
        for s in db().species.values().filter(|s| !s.is_gas()) {
            let valid: Vec<_> = s.intervals.iter().filter(|i| i.t_min <= i.t_max).collect();
            let Some(low) = valid.iter().map(|i| i.t_min).min_by(f64::total_cmp) else {
                continue;
            };
            let high = valid
                .iter()
                .map(|i| i.t_max)
                .max_by(f64::total_cmp)
                .unwrap();
            // Membership is the union of real intervals; CEA also carries
            // inverted reference-marker intervals (for example Ca(a)).
            for interval in valid {
                for t in [
                    interval.t_min,
                    interval.t_max,
                    0.5 * (interval.t_min + interval.t_max),
                ] {
                    assert!(!outside_ranged_record(s, t), "{} at {t}", s.name);
                }
            }
            assert!(outside_ranged_record(s, low - 1.0), "{} below", s.name);
            assert!(outside_ranged_record(s, high + 100.0), "{} above", s.name);
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn gas_feed_records_also_require_in_range_thermochemistry() {
        for s in db().species.values().filter(|s| s.is_gas()).take(20) {
            if let Some((low, high)) = s.t_range() {
                assert!(outside_ranged_record(s, high + 100.0), "{}", s.name);
                assert!(outside_ranged_record(s, low - 1.0), "{}", s.name);
            }
        }
    }
}

#[cfg(test)]
mod phase_feed_tests {
    use super::*;

    fn sample(key: &str, t: f64, phase: Phase, n: f64) -> Vessel {
        let mut vessel = Vessel::new(kerotakis_core::VesselId(0), "beaker");
        vessel.temperature = Kelvin(t);
        vessel.thermal_mode = ThermalMode::Thermostatted(Kelvin(t));
        vessel.deposit(SpeciesId::new(key), Moles(n), phase);
        vessel
    }

    #[test]
    fn formula_parentheses_and_comma_qualified_liquids_keep_their_identity() {
        assert_eq!(cea_identity_stem("Cu(OH)2(cr)"), "Cu(OH)2");
        assert_eq!(cea_identity_stem("Cu(cr)"), "Cu");
        assert_eq!(registry_row("Cu(cr)").unwrap().key, "Cu");
        assert_eq!(registry_row("Cu(L)").unwrap().key, "Cu");
        assert_eq!(registry_row("Cu(OH)2(cr)").unwrap().key, "Cu(OH)2");
        let propylene = db().get_reactant("C3H6(L),propyle").unwrap();
        assert_eq!(record_phase(propylene), Phase::Liquid);
        assert_eq!(cea_name("PP"), None, "a repeat unit is not liquid monomer");
        for product in db().species.values() {
            if let Ok(row) = registry_row(&product.name) {
                assert_eq!(
                    cea_species(row.key).unwrap().composition,
                    product.composition
                );
            }
        }
    }

    #[test]
    fn cuprite_has_named_phases_and_a_consistent_fusion_ledger() {
        assert_eq!(cea_name("Cu2O"), Some("Cu2O(cr)"));
        let solid = db().get("Cu2O(cr)").unwrap();
        let liquid = db().get("Cu2O(L)").unwrap();
        assert_eq!(registry_row(&solid.name).unwrap().key, "Cu2O");
        assert_eq!(registry_row(&liquid.name).unwrap().key, "Cu2O");
        let melting = species::lookup_key("Cu2O")
            .unwrap()
            .transitions
            .unwrap()
            .melting_k
            .unwrap();
        assert_eq!(melting, 1516.7);
        assert!((liquid.g(melting).unwrap() - solid.g(melting).unwrap()).abs() < 0.001);
        let latent = kerotakis_core::phase_route::fusion_enthalpy("Cu2O").unwrap();
        assert!((liquid.h(melting).unwrap() - solid.h(melting).unwrap() - latent).abs() < 1e-6);
        let data = species::lookup_key("Cu2O").unwrap();
        // The independently published JANAF room-temperature Cp is about
        // 62.5 J/mol/K; core uses the NASA300 K endpoint, visibly bounded.
        assert!(
            (kerotakis_core::states::heat_capacity_at(data, Phase::Solid, 300.0) - 62.7).abs()
                < 0.2
        );
        assert!(outside_ranged_record(solid, 1516.71));
        assert!(outside_ranged_record(liquid, 1516.69));
    }

    #[test]
    fn copper_oxidation_closes_energy_below_the_cupric_oxide_data_edge() {
        // Frozen th-042 failure: 1 g Cu and 0.1 mol O2 at the ignition
        // zone. Without registry Cu2O, HP jumps at CuO's 1400 K data edge
        // from ~6288 to ~8800 J around its ~6912 J target. Naming the
        // actual lower oxide must solve in-range, never relax that ledger.
        let copper = 1.0 / 63.546;
        let mut vessel = sample("Cu", 1200.0, Phase::Solid, copper);
        vessel.deposit(SpeciesId::new("O2"), Moles(0.1), Phase::Gas);
        vessel.thermal_mode = ThermalMode::Adiabatic;
        let charge = charge(&vessel).unwrap();
        let target = charge
            .feeds
            .iter()
            .map(|(_, n, h)| n * h.unwrap())
            .sum::<f64>()
            + air_enthalpy(&charge, 1200.0);
        let pool = pool_for(
            &charge.budget.keys().cloned().collect::<Vec<_>>(),
            &withheld_oxides(&charge.mapped),
        );
        assert!(pool.iter().any(|s| s.name == "Cu2O(cr)"));
        assert!(pool.iter().any(|s| s.name == "Cu2O(L)"));
        let atmosphere = OpenAtmosphere {
            admitted: charge.air.clone(),
            inlet_k: 1200.0,
            wall_j_per_k: 0.0,
        };
        let eq = crate::gibbs::equilibrate_hp_open(
            &charge.budget,
            &pool,
            target,
            1.0,
            Some(&atmosphere),
        )
        .expect("the in-range lower oxide must close the original HP target");
        assert!((1300.0..1400.0).contains(&eq.temperature), "{eq:?}");
        assert!(eq.moles_of("Cu2O(cr)") > 0.99 * copper / 2.0, "{eq:?}");
        let air_credit = charge
            .air
            .iter()
            .map(|(name, n)| {
                let gas = db().get(name).unwrap();
                n.min(eq.moles_of(name)) * (gas.h(eq.temperature).unwrap() - gas.h(1200.0).unwrap())
            })
            .sum::<f64>()
            .min(0.0);
        assert!((eq.enthalpy - air_credit - target).abs() <= 1.0 + target.abs() * 1e-8);
        for (element, expected) in &charge.budget {
            let actual = eq
                .composition
                .iter()
                .map(|(name, n)| {
                    db().get(name)
                        .unwrap()
                        .composition
                        .get(element)
                        .copied()
                        .unwrap_or(0.0)
                        * n
                })
                .sum::<f64>();
            assert!(
                (actual - expected).abs() < 1e-10,
                "{element}: {actual} vs {expected}"
            );
        }
        let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ThermalEquilibrium { .. })));
        let retained_copper = vessel
            .contents
            .iter()
            .map(|p| {
                let data = species::lookup(&p.species).expect("named product");
                let formula = kerotakis_core::stoich::parse_formula(data.formula).unwrap();
                p.moles.0 * formula.counts.get("Cu").copied().unwrap_or(0.0)
            })
            .sum::<f64>();
        assert!((retained_copper - copper).abs() < 1e-10);
        assert!(vessel.moles_of(&SpeciesId::new("Cu2O")).0 > 0.99 * copper / 2.0);
    }

    #[test]
    fn constant_cp_hot_solid_feed_keeps_the_core_sensible_energy() {
        let t = 1773.15;
        let vessel = sample("I2", t, Phase::Solid, 0.1);
        let charge = charge(&vessel).unwrap();
        let (record, n, h) = charge.feeds[0];
        let high = record.t_range().unwrap().1;
        assert_eq!(
            charge.solid_continuations,
            vec![(SpeciesId::new("I2"), high)]
        );
        assert!(
            (n * (h.unwrap() - record.h(high).unwrap()) - vessel.energy_between(high, t)).abs()
                < 1e-9
        );
        assert!(enthalpy_within_record(record, t).is_none());
    }

    #[test]
    fn silica_feed_uses_supported_solid_polymorphs_and_actual_liquid_phase() {
        assert_eq!(cea_name("SiO2"), Some("SiO2(a-qz)"));
        for (t, phase, name) in [
            (500.0, Phase::Solid, "SiO2(a-qz)"),
            (847.99, Phase::Solid, "SiO2(a-qz)"),
            (848.01, Phase::Solid, "SiO2(b-qz)"),
            (1199.99, Phase::Solid, "SiO2(b-qz)"),
            (1200.01, Phase::Solid, "SiO2(b-crt)"),
            (1773.15, Phase::Solid, "SiO2(b-crt)"),
            (1995.99, Phase::Solid, "SiO2(b-crt)"),
            (1996.01, Phase::Liquid, "SiO2(L)"),
            (2100.0, Phase::Liquid, "SiO2(L)"),
        ] {
            let mut vessel = sample("SiO2", t, phase, 0.1);
            let charge = charge(&vessel).unwrap();
            assert_eq!(charge.feeds[0].0.name, name);
            assert!(charge.feeds[0].2.unwrap().is_finite());
            ThermalEquilibrator
                .equilibrate(&mut vessel)
                .unwrap_or_else(|error| panic!("{name} at {t}: {error}"));
            assert!((vessel.moles_of(&SpeciesId::new("SiO2")).0 - 0.1).abs() < 1e-10);
            assert!(vessel.contents.iter().all(|p| p.phase == phase));
            assert_eq!(vessel.temperature.0, t);
        }
    }

    #[test]
    fn silica_phase_mismatch_refuses_atomically_instead_of_extrapolating() {
        for (t, phase) in [(1773.15, Phase::Liquid), (299.0, Phase::Solid)] {
            let mut vessel = sample("SiO2", t, phase, 0.1);
            let before = format!("{vessel:?}");
            let error = ThermalEquilibrator.equilibrate(&mut vessel).unwrap_err();
            assert_eq!(
                error.owned_reason().unwrap().key,
                "solver-reason.cea.isothermal-tp.data-out-of-range"
            );
            assert_eq!(format!("{vessel:?}"), before);
        }
    }

    #[test]
    fn paid_zinc_mixture_carries_its_latent_energy_and_retains_its_fractions() {
        let t = species::lookup_key("Zn")
            .unwrap()
            .transitions
            .unwrap()
            .melting_k
            .unwrap();
        let latent = kerotakis_core::phase_route::fusion_enthalpy("Zn").unwrap();
        let mut energies = Vec::new();
        for liquid in [0.025, 0.075] {
            let mut vessel = sample("Zn", t, Phase::Solid, 0.1 - liquid);
            vessel.deposit(SpeciesId::new("Zn"), Moles(liquid), Phase::Liquid);
            vessel.thermal_mode = ThermalMode::Adiabatic;
            let charge = charge(&vessel).unwrap();
            let h = charge
                .feeds
                .iter()
                .map(|(_, n, h)| n * h.unwrap())
                .sum::<f64>();
            // The only difference between these equal-mass samples is the
            // independently reviewed core latent heat already paid by heat().
            let expected = 0.1 * db().get("Zn(cr)").unwrap().h(t).unwrap() + liquid * latent;
            assert!((h - expected).abs() < 1e-9);
            energies.push(h);
            let before = format!("{vessel:?}");
            let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
            assert!(events.is_empty(), "paid phase handoff: {events:?}");
            assert_eq!(format!("{vessel:?}"), before);
        }
        assert!((energies[1] - energies[0] - 0.05 * latent).abs() < 1e-9);
    }

    #[test]
    fn plateau_bridge_accepts_transferred_liquid_only_at_exact_reviewed_temperature() {
        let t = species::lookup_key("Zn")
            .unwrap()
            .transitions
            .unwrap()
            .melting_k
            .unwrap();
        let mut liquid = sample("Zn", t, Phase::Liquid, 0.1);
        let (solid, h) = paid_plateau_liquid(&liquid, "Zn").unwrap();
        let latent = kerotakis_core::phase_route::fusion_enthalpy("Zn").unwrap();
        assert_eq!(h, solid.h(t).unwrap() + latent);
        liquid.thermal_mode = ThermalMode::Adiabatic;
        let before = format!("{liquid:?}");
        assert!(ThermalEquilibrator
            .equilibrate(&mut liquid)
            .unwrap()
            .is_empty());
        assert_eq!(format!("{liquid:?}"), before);
        liquid.deposit(SpeciesId::new("Zn"), Moles(0.1), Phase::Solid);
        assert!(paid_plateau_liquid(&liquid, "Zn").is_some());
        liquid.temperature.0 -= 0.001;
        assert!(paid_plateau_liquid(&liquid, "Zn").is_none());
        assert!(ThermalEquilibrator.equilibrate(&mut liquid).is_err());
    }

    /// Between the two sources' melting points the bench, which pays for the
    /// melting, decides; elsewhere the records do.
    #[test]
    fn a_solid_is_not_melted_twice() {
        for (key, melts, apart) in [("CaCl2", 1055.0, 7.0), ("KI", 958.0, 4.0)] {
            let at = |t| charge(&sample(key, t, Phase::Solid, 0.1)).is_some();
            assert!(!at(melts - 0.5 * apart), "{key}");
            assert!(!at(melts), "{key}");
            assert_eq!(at(melts - 2.0 * apart), key == "CaCl2", "{key}");
        }
    }

    #[test]
    fn superheated_solid_feed_preserves_core_energy_and_reports_its_limit() {
        for (key, high, t) in [("Mg", 923.0, 1200.0), ("CaCO3", 1603.0, 2200.0)] {
            let mut vessel = sample(key, t, Phase::Solid, 0.1);
            let charge = charge(&vessel).unwrap();
            assert_eq!(
                charge.solid_continuations,
                vec![(SpeciesId::new(key), high)]
            );
            let feed = charge.feeds[0];
            let at_endpoint = 0.1 * feed.0.h(high).unwrap();
            let sensible = vessel.energy_between(high, t);
            assert!(sensible > 100.0, "a lost sensible term must be detectable");
            assert!((0.1 * feed.2.unwrap() - at_endpoint - sensible).abs() < 1e-8);
            // The reverse core operation returns exactly the same energy.
            assert!((vessel.energy_between(t, high) + sensible).abs() < 1e-8);
            let expected_cp = 0.1 * feed.0.cp(high).unwrap();
            assert!((sensible - expected_cp * (t - high)).abs() < 1e-8);

            vessel.thermal_mode = ThermalMode::Adiabatic;
            let target = 0.1 * feed.2.unwrap() + air_enthalpy(&charge, t);
            let pool = pool_for(
                &charge.budget.keys().cloned().collect::<Vec<_>>(),
                &withheld_oxides(&charge.mapped),
            );
            let atmosphere = OpenAtmosphere {
                admitted: charge.air.clone(),
                inlet_k: t,
                wall_j_per_k: 0.0,
            };
            let eq = crate::gibbs::equilibrate_hp_open(
                &charge.budget,
                &pool,
                target,
                1.0,
                Some(&atmosphere),
            )
            .unwrap();
            let air_change = charge
                .air
                .iter()
                .map(|(name, n)| {
                    let gas = db().get(name).unwrap();
                    eq.moles_of(name).min(*n) * (gas.h(eq.temperature).unwrap() - gas.h(t).unwrap())
                })
                .sum::<f64>()
                .min(0.0);
            // Preserve the independent 20 J energy bound, well below the
            // missing sensible term. HP must refine its temperature bracket
            // until the actual open-air energy residual also converges.
            assert!(
                (eq.enthalpy - air_change - target).abs() < 20.0,
                "{key}: target={target}, solved={}, air credit={air_change}",
                eq.enthalpy
            );
            for (element, expected) in &charge.budget {
                let actual = eq
                    .composition
                    .iter()
                    .map(|(name, n)| {
                        db().get(name)
                            .unwrap()
                            .composition
                            .get(element)
                            .copied()
                            .unwrap_or(0.0)
                            * n
                    })
                    .sum::<f64>();
                assert!((actual - expected).abs() < 1e-8, "{key}: {element}");
            }
            let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
            assert!(
                events.iter().any(|event| matches!(event,
                Event::NotYetModeled { reason: Some(detail), .. }
                    if detail.key == "not-modeled.cea-solid-feed-cp-continuation")),
                "the superheated feed must remain visibly model-limited: {events:?}"
            );
        }
    }

    #[test]
    fn feed_records_without_polynomials_cannot_silently_lose_their_energy() {
        let point = db()
            .reactants
            .values()
            .find(|s| s.intervals.is_empty())
            .unwrap();
        assert!(enthalpy_within_record(point, 1200.0).is_none());
        assert!(outside_ranged_record(point, 1200.0));
        // The reviewed ignition continuation still uses a real, in-range
        // vapour record and never evaluates the liquid at flame temperature.
        let methanol = db().get_reactant("CH3OH(L)").unwrap();
        assert_eq!(
            enthalpy_within_record(methanol, 1200.0),
            db().get("CH3OH").unwrap().h(1200.0)
        );
        assert!(enthalpy_within_record(methanol, 100.0).is_none());
    }
}

#[cfg(test)]
mod alkali_metal_guard_tests {
    use super::*;

    fn pool_has_metal(mapped: &[(SpeciesId, f64)], metal: &str) -> bool {
        let elements: Vec<String> = ["Na", "K", "N", "O", "Cl"]
            .iter()
            .map(|e| e.to_string())
            .collect();
        pool_for(&elements, &withheld_oxides(mapped))
            .iter()
            .any(|s| s.composition.keys().all(|el| el == metal))
    }

    #[test]
    fn a_salt_alone_cannot_reach_its_alkali_metal() {
        // S2 (2026-11-28): hot sodium nitrite became liquid sodium. With no
        // metal in the charge, no pure sodium or potassium record is a
        // candidate product, in any phase.
        let salt = [(SpeciesId::new("NaCl"), 0.01)];
        assert!(!pool_has_metal(&salt, "Na"));
        assert!(!pool_has_metal(&salt, "K"));
    }

    #[test]
    fn the_metal_itself_keeps_its_phases() {
        // A lump of sodium still has its own records to melt and burn through.
        let metal = [(SpeciesId::new("Na"), 0.01)];
        assert!(pool_has_metal(&metal, "Na"));
        assert!(!pool_has_metal(&metal, "K"));
    }

    #[test]
    fn nitrates_and_nitrites_are_owned_by_the_core_route() {
        for key in [
            "NaNO3", "KNO3", "NaNO2", "KNO2", "AgNO3", "Pb(NO3)2", "Cu(NO3)2",
        ] {
            assert!(
                cea_name(key).is_none(),
                "{key} still maps into the Gibbs route"
            );
        }
    }
}

#[cfg(test)]
mod fuel_gated_oxidiser_tests {
    use super::*;

    #[test]
    fn a_nitrate_maps_only_beside_a_fuel() {
        for key in CEA_FUEL_GATED {
            assert!(cea_name_with_fuel(key, false).is_none(), "{key} alone");
        }
        assert!(cea_name_with_fuel("KNO3", true).is_some());
        assert!(cea_name_with_fuel("NaNO3", true).is_some());
        // An unconditionally withheld key stays out even with a fuel.
        assert!(cea_name_with_fuel("Cu(NO3)2", true).is_none());
    }

    #[test]
    fn sugar_and_charcoal_count_as_fuel_and_salt_does_not() {
        use kerotakis_core::combustion::is_fuel;
        assert!(is_fuel("sucrose"));
        assert!(is_fuel("C"));
        assert!(!is_fuel("KNO3"));
        assert!(!is_fuel("NaCl"));
    }
}

#[cfg(test)]
mod oxidiser_beside_fuel_tests {
    use super::*;
    use kerotakis_core::VesselId;

    fn charcoal_and_chlorate(t: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "crucible");
        v.deposit(SpeciesId::new("KClO3"), Moles(0.01), Phase::Solid);
        v.deposit(SpeciesId::new("C"), Moles(0.015), Phase::Solid);
        v.temperature = Kelvin(t);
        v
    }

    #[test]
    fn chlorate_has_no_nasa_record_of_its_own() {
        // The premise: if CEA ever gains KClO3 the substitution is moot.
        assert!(cea_name_with_fuel("KClO3", true).is_none());
    }

    #[test]
    fn above_its_onset_chlorate_enters_as_its_cited_products() {
        let t = 1200.0;
        let vessel = charcoal_and_chlorate(t);
        let charge = charge(&vessel).expect("the charge is admitted");
        assert!(charge.held_oxidisers.is_empty());
        for el in ["K", "Cl"] {
            assert!(charge.budget.get(el).copied().unwrap_or(0.0) > 0.0, "{el}");
        }
        // One mole of KCl per mole of KClO3, carrying the cited -45.41 kJ
        // back as +45.41 kJ of feed enthalpy, plus 3/2 O2 at T.
        let kcl = charge
            .feeds
            .iter()
            .find(|(s, _, _)| s.name.starts_with("KCL("))
            .expect("KCl feed");
        assert!((kcl.1 - 0.01).abs() < 1e-15);
        let bare = enthalpy_within_record(kcl.0, t).unwrap();
        assert!((kcl.2.unwrap() - bare - 45_410.0).abs() < 1e-6);
        let o2: f64 = charge
            .feeds
            .iter()
            .filter(|(s, _, _)| s.name == "O2")
            .map(|(_, n, _)| n)
            .sum();
        assert!((o2 - 0.015).abs() < 1e-15, "{o2}");
        assert!(charge.mapped.iter().any(|(id, _)| id.0 == "KClO3"));
    }

    #[test]
    fn below_its_onset_the_route_names_the_missing_datum() {
        // 600 K: above the CEA route's 500 K threshold, below 480 °C.
        let mut vessel = charcoal_and_chlorate(600.0);
        let before = vessel.contents.clone();
        let charge = charge(&vessel).expect("held, not declined");
        assert_eq!(charge.held_oxidisers.len(), 1);
        assert!(ThermalEquilibrator.applies(&vessel));
        let events = ThermalEquilibrator.equilibrate(&mut vessel).unwrap();
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::NotYetModeled { reason: Some(r), .. }
                    if r.key == "not-modeled.oxidiser-below-onset"
            )),
            "{events:?}"
        );
        assert_eq!(vessel.contents, before);
    }

    #[test]
    fn chlorate_alone_still_belongs_to_the_decomposition_table() {
        let mut v = Vessel::new(VesselId(0), "crucible");
        v.deposit(SpeciesId::new("KClO3"), Moles(0.01), Phase::Solid);
        v.temperature = Kelvin(1200.0);
        assert!(charge(&v).is_none());
    }
}
