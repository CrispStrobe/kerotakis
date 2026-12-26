//! EXP-25 / EXP-31: a dissolved volatile reaches the headspace above it.
//!
//! # The gap this closes
//!
//! `add v1 NH3` puts *ammonia solution* in the vessel — a liquid portion,
//! because that is the registry's standard phase for household ammonia —
//! and the four gas tests read the headspace inventory. Nothing moved a
//! dissolved volatile into that inventory: only CO₂ had a gas/liquid
//! exchange, inside the aqueous tail, and only when water was present. So
//! a learner who sealed a jar, poured ammonia in and held damp litmus over
//! it was told the bench could not see (`gas_tests.rs` refused rather than
//! read a false negative), while `smell v1` on the same jar reported
//! "sharp, pungent ammonia". Two paths, one physical fact.
//!
//! # The model
//!
//! Henry's law, and nothing more. For a species with a reviewed
//! coefficient in [`crate::properties::HENRY_COEFFICIENTS`] (Sander 2015),
//! the amount in an owned headspace at equilibrium with the liquid is
//!
//! ```text
//! n_gas = n_total · (V_gas / RT) / (H · V_liq + V_gas / RT)
//! ```
//!
//! with `H` in mol/(L·atm) at the vessel's temperature, `V_liq` the
//! vessel's liquid volume and `V_gas` its headspace. The pass moves the
//! difference between that and what the headspace already holds — in
//! either direction, so a cooled jar takes its ammonia back — and refreshes
//! the pressure. It is a phase distribution, not a reaction: no bond is
//! made, `chemistry_applies` is false, and the aqueous tail still sees the
//! liquid.
//!
//! # What it deliberately does not do
//!
//! - **It does not touch species the registry carries as a gas.** O₂, N₂,
//!   H₂, Cl₂ and CO₂ arrive in the headspace when added, and their
//!   dissolution into water is PHREEQC's (CO₂ today, through the tail's
//!   own gas phase). A second opinion here would fight the first.
//! - **It books no heat.** Sander's temperature coefficient for ammonia is
//!   a desorption enthalpy of about 35 kJ/mol, and the registry represents
//!   ammonia solution as a portion of NH₃ whose mass and heat capacity are
//!   those of the ammonia alone — 0.17 g for 0.01 mol — not of the bottle
//!   of solution a learner actually pours. Priced against that, the jar
//!   would cool by hundreds of kelvin. The *amount* partitioned is robust
//!   to the representation — 0.01 mol in a 500 mL jar puts nearly all of
//!   the ammonia in the air as a portion of NH₃ with no water of its own
//!   to hold it, and about 16% as a 10% w/w solution, both unmistakable
//!   to litmus — the heat is not, so it is not claimed.
//! - **It is silent over an open vessel.** An infinite headspace has an
//!   equilibrium partial pressure but no inventory to read, and the
//!   reservoir exchange is the aqueous tail's.

use crate::ops::Event;
use crate::phrase::{Phrase, Slot};
use crate::properties::{henry_at_t, henry_lookup, HenryCoefficient};
use crate::solve::{Equilibrator, SolveError, SolverRouteKind};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

/// Gas constant in L·atm/(mol·K): CODATA 2018 R = 8.314 462 618 J/(mol·K)
/// over 101.325 J/(L·atm).
pub const R_LITRE_ATM: f64 = 0.082_057_366;

const CHRIS_STILL: &str = include_str!("../../../data/thermo/uscg-chris-still.tsv");

/// Which reviewed property set, if any, `distil` has for `key`: the
/// ethanol/water UNIFAC binary still, or a USCG CHRIS boiling-point and
/// latent-heat row. Without one, a liquid that [`crate::co_boiling`] knows
/// goes over by the properties it boils by, and any other is the typed
/// `not-modeled.no-reviewed-still-properties` refusal. Runtime half of
/// `docs/separation-coverage-20261109.json`.
pub fn still_property_basis(key: &str) -> Option<&'static str> {
    if key == "water" || key == "ethanol" {
        return Some("binary-unifac-still");
    }
    CHRIS_STILL
        .lines()
        .filter(|line| !line.starts_with('#'))
        .any(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            fields.len() == 5 && fields[0] == key
        })
        .then_some("uscg-chris-ideal-still")
}

/// Plan a non-binary cut before changing either vessel. `None` retains the
/// established ethanol/water activity-coefficient owner. Unknown liquid
/// components are refusals, never silently dropped from the volatile inventory.
pub fn additional_solvent_cut(
    vessel: &Vessel,
    take: kerotakis_thermo::vle::StillTake,
    stages: u32,
) -> Result<Option<(Vec<SpeciesId>, kerotakis_thermo::batch::BatchCut)>, Phrase> {
    use kerotakis_thermo::batch::{still_checked, ConstantLatent};
    // Validate individual condensed owners before selecting/coalescing this
    // route. A malformed additional solvent must not disappear into binary
    // fallback, while zero inactive coordinates do not select an ideal cut.
    let invalid_condensed_amount = vessel.contents.iter().any(|portion| {
        matches!(portion.phase, Phase::Liquid | Phase::Aqueous)
            && (!portion.moles.0.is_finite() || portion.moles.0 < 0.0)
    });
    if invalid_condensed_amount {
        let additional_route = vessel.contents.iter().any(|portion| {
            matches!(portion.phase, Phase::Liquid | Phase::Aqueous)
                && portion.moles.0 != 0.0
                && portion.species.0 != "water"
                && portion.species.0 != "ethanol"
                && (portion.phase == Phase::Liquid
                    || species::lookup(&portion.species).is_some_and(|data| {
                        matches!(data.standard_phase, Phase::Liquid | Phase::Gas)
                    })
                    || coefficient_for(&portion.species.0).is_some())
        });
        if additional_route {
            return Err(ideal_still_refusal_phrase(
                kerotakis_thermo::vle::StillError::InvalidInput,
            ));
        }
    }
    let mut inventory = std::collections::BTreeMap::<String, f64>::new();
    for p in &vessel.contents {
        if p.moles.0 <= 0.0 || !matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
            continue;
        }
        let data = species::lookup(&p.species).ok_or_else(|| {
            Phrase::new(
                "not-modeled.unregistered-condensed-species",
                "unregistered condensed species {key}",
                vec![("key".to_string(), Slot::text(p.species.0.clone()))],
            )
        })?;
        if p.phase == Phase::Liquid
            || matches!(data.standard_phase, Phase::Liquid | Phase::Gas)
            || coefficient_for(&p.species.0).is_some()
        {
            *inventory.entry(p.species.0.to_string()).or_default() += p.moles.0;
        }
    }
    if inventory
        .keys()
        .all(|key| key == "water" || key == "ethanol")
    {
        return Ok(None);
    }
    let mut ids = Vec::new();
    let mut amounts = Vec::new();
    let mut models = Vec::new();
    for (key, amount) in inventory {
        let existing = match key.as_str() {
            // The boiling point is the registry's own row, so there is one
            // value per substance: the still used to carry 351.45 K for
            // ethanol beside a different registry figure. Ethanol's 351.7 K
            // (78.5 C) is NBS Circular 500 (Rossini et al., 1952), Table
            // 23-16 — the same table and temperature the 38.58 kJ/mol latent
            // heat in `kerotakis_thermo::vle` is quoted at. Water's row is
            // the solvent model's 373.15 K. No registry boiling point means
            // no reviewed still property, and the typed refusal below.
            "water" | "ethanol" => species::lookup_key(&key)
                .and_then(|data| data.transitions)
                .and_then(|transitions| transitions.boiling_k)
                .map(|boiling_k| {
                    let latent = if key == "water" {
                        kerotakis_thermo::vle::WATER_HVAP_KJ_PER_MOL
                    } else {
                        kerotakis_thermo::vle::ETHANOL_HVAP_KJ_PER_MOL
                    };
                    (boiling_k, latent)
                }),
            _ => None,
        };
        let properties = existing.or_else(|| {
            CHRIS_STILL
                .lines().filter(|l| !l.starts_with('#')).find_map(|line| {
                    let fields: Vec<_> = line.split_whitespace().collect();
                    if fields.len() != 5 || fields[0] != key { return None; }
                    let boiling: f64 = fields[1].parse().ok()?;
                    let latent: f64 = fields[2].parse().ok()?;
                    let mass: f64 = fields[3].parse().ok()?;
                    Some((boiling, latent * mass / 1_000_000.0))
                })
        }).or_else(|| crate::co_boiling::still_properties(&key)).ok_or_else(|| Phrase::new(
            "not-modeled.no-reviewed-still-properties",
            "distillation needs reviewed vapour-pressure/latent-heat properties for {key}; no component was transferred",
            // A registry KEY, not a display name: it is what a reader
            // types back at the bench.
            vec![("key".to_string(), Slot::text(key.clone()))],
        ))?;
        ids.push(SpeciesId::new(&key));
        amounts.push(amount);
        models.push(ConstantLatent {
            boiling_k: properties.0,
            latent_kj_mol: properties.1,
            // An editorial approximation domain, NOT an Antoine fit or a
            // claim that constant latent heat is accurate to a set %. Water
            // beside ether boils 65 K below its own boiling point, and is
            // one part in twenty of that vapour.
            valid_k: (properties.0 - 80.0, properties.0 + 80.0),
        });
    }
    let keys: Vec<&'static str> = ids
        .iter()
        .filter_map(|id| species::lookup(id).map(|data| data.key))
        .collect();
    let solutes = crate::co_boiling::water_by_solutes(vessel);
    let activities = |amounts: &[f64], kelvin: f64| {
        let liquids: Vec<crate::co_boiling::Volatile> = keys
            .iter()
            .zip(amounts)
            .map(|(key, moles)| crate::co_boiling::Volatile { key, moles: *moles })
            .collect();
        crate::co_boiling::activities(&liquids, kelvin, solutes)
    };
    let cut = still_checked(
        &amounts,
        &models,
        &activities,
        take,
        stages,
        vessel.pressure.0 / 1000.0,
    )
    .map_err(ideal_still_refusal_phrase)?;
    Ok(Some((ids, cut)))
}

/// Keep numerical refusal categories distinct from unsupported phase domains.
/// Literal keys keep every shipped catalogue covered by the composed-key gate.
fn ideal_still_refusal_phrase(error: kerotakis_thermo::vle::StillError) -> Phrase {
    use kerotakis_thermo::vle::StillError;
    match error {
        StillError::InvalidInput => Phrase::bare(
            "not-modeled.ideal-still-invalid-input",
            "the ideal-liquid still needs finite nonnegative stocks, valid properties, a valid cut, a supported stage count and positive pressure; no material was transferred",
        ),
        StillError::UnrepresentableRequest => Phrase::bare(
            "not-modeled.ideal-still-request-precision",
            "the requested ideal-liquid still cut or a required integration step is too small to retain at this inventory scale; no material was transferred",
        ),
        StillError::PhaseEvaluation => Phrase::bare(
            "not-modeled.ideal-still-phase-evaluation",
            "a pot or column-stage boiling calculation could not return a supported phase state; no material was transferred",
        ),
        StillError::UnrepresentableComposition => Phrase::bare(
            "not-modeled.ideal-still-composition-precision",
            "the ideal-liquid still cannot represent the phase composition without losing a positive component or overflowing its aggregate; no material was transferred",
        ),
        StillError::UnrepresentableCondensate => Phrase::bare(
            "not-modeled.ideal-still-condensate-precision",
            "a positive component cannot be retained in the accumulated condensate: at this cut and stage count the column strips one component from the pot below the precision the collected distillate can resolve; a smaller cut or fewer stages stays representable; no material was transferred",
        ),
        StillError::UnrepresentableResidue => Phrase::bare(
            "not-modeled.ideal-still-residue-precision",
            "a positive remaining component cannot be retained separately from the condensate; no material was transferred",
        ),
        StillError::UnrepresentableEnergy => Phrase::bare(
            "not-modeled.ideal-still-energy-precision",
            "the ideal-liquid still latent heat cannot be retained within numerical precision or range; no material was transferred",
        ),
        StillError::IntegrationLimit => Phrase::bare(
            "not-modeled.ideal-still-integration-limit",
            "the ideal-liquid still cut did not finish within the supported integration limit; no material was transferred",
        ),
        StillError::IncompleteCut => Phrase::bare(
            "not-modeled.ideal-still-incomplete-cut",
            "the retained ideal-liquid condensate does not match the requested cut; no material was transferred",
        ),
        _ => Phrase::bare(
            "not-modeled.ideal-still-unsupported-boundary",
            "the ideal-liquid still encountered an unsupported model or numerical boundary; no material was transferred",
        ),
    }
}

/// Below this the ledger is not moved at all; between this and
/// `OBSERVABLE_MOLES` it is moved without an event.
const TRACE: f64 = 1e-12;

/// One species' equilibrium split between liquid and headspace.
#[derive(Debug, Clone, PartialEq)]
pub struct Partition {
    pub species: SpeciesId,
    /// Phase the condensed share is held in (the existing portion's phase,
    /// or `Aqueous` beside water and `Liquid` otherwise).
    pub condensed_phase: Phase,
    pub total: f64,
    pub gas_now: f64,
    pub gas_at_equilibrium: f64,
    /// Henry's constant at the vessel temperature, mol/(L·atm).
    pub henry_mol_per_l_atm: f64,
    /// Equilibrium partial pressure, Pa.
    pub partial_pressure_pa: f64,
    pub source: &'static str,
}

impl Partition {
    /// Positive: moles that must leave the liquid; negative: moles that
    /// must return to it.
    pub fn shortfall(&self) -> f64 {
        self.gas_at_equilibrium - self.gas_now
    }
}

/// The reviewed coefficient for a species this pass may partition: one
/// the registry does NOT carry as a gas, matched on key or on formula
/// with the `(aq)` suffix removed.
pub fn coefficient_for(key: &str) -> Option<&'static HenryCoefficient> {
    let data = species::lookup_key(key)?;
    if data.standard_phase == Phase::Gas
        || species::REGISTRY.iter().any(|gas| {
            gas.standard_phase == Phase::Gas && gas.formula == data.formula.trim_end_matches("(aq)")
        })
    {
        // A dissolved analytical alias of a native gas belongs to the same
        // aqueous/gas solver. Partitioning it here would create a second gas
        // identity and double-own the Henry equilibrium.
        return None;
    }
    henry_lookup(key).or_else(|| henry_lookup(data.formula.trim_end_matches("(aq)")))
}

/// Every partition the vessel's owned headspace asks for, in content order.
pub fn partitions(vessel: &Vessel) -> Vec<Partition> {
    if !vessel.owns_headspace_gas() {
        return Vec::new();
    }
    let Some(v_gas) = vessel.headspace_volume().map(|v| v.0).filter(|v| *v > 0.0) else {
        return Vec::new();
    };
    let t = vessel.temperature.0;
    if t <= 0.0 {
        return Vec::new();
    }
    let gas_capacity = v_gas / (R_LITRE_ATM * t);
    let v_liq = vessel.solvent_volume().0;
    let water_present = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0);

    let mut out: Vec<Partition> = Vec::new();
    for p in &vessel.contents {
        if p.phase == Phase::Solid || out.iter().any(|q| q.species == p.species) {
            continue;
        }
        let Some(coeff) = coefficient_for(&p.species.0) else {
            continue;
        };
        let mut condensed = 0.0;
        let mut gas = 0.0;
        let mut condensed_phase = None;
        for q in vessel.contents.iter().filter(|q| q.species == p.species) {
            match q.phase {
                Phase::Gas => gas += q.moles.0,
                Phase::Liquid | Phase::Aqueous => {
                    condensed += q.moles.0;
                    condensed_phase.get_or_insert(q.phase);
                }
                Phase::Solid => {}
            }
        }
        let total = condensed + gas;
        if total <= 0.0 {
            continue;
        }
        let condensed_phase = condensed_phase.unwrap_or(if water_present {
            Phase::Aqueous
        } else {
            Phase::Liquid
        });
        let h = henry_at_t(coeff, t).value;
        // The liquid volume is not a constant when the volatile IS the
        // liquid: the registry's ammonia solution is a portion of NH₃ whose
        // volume follows its own moles, so every mole that leaves for the
        // headspace shrinks the liquid that holds the rest, and the
        // closed-form split is not self-consistent. Solve the fixed point
        // instead: n_gas such that n_gas = n_total · C / (H · V_liq(n_gas) + C),
        // where V_liq counts the other liquids plus what of this species is
        // still held as a liquid. An aqueous share adds no volume (the
        // solvent's is already counted), so there V_liq is constant and the
        // bisection lands on the closed form.
        let molar_volume = species::lookup_key(&p.species.0)
            .map(|d| d.liters_from_moles(Moles(1.0)).0 * vessel.liquid_expansion())
            .unwrap_or(0.0);
        let own_liquid_now: f64 = vessel
            .contents
            .iter()
            .filter(|q| q.species == p.species && q.phase == Phase::Liquid)
            .map(|q| q.moles.0 * molar_volume)
            .sum();
        let v_other = (v_liq - own_liquid_now).max(0.0);
        let v_liq_at = |n_gas: f64| -> f64 {
            if condensed_phase == Phase::Liquid {
                v_other + (total - n_gas) * molar_volume
            } else {
                v_other
            }
        };
        let residual =
            |n_gas: f64| n_gas - total * gas_capacity / (h * v_liq_at(n_gas) + gas_capacity);
        // residual(0) < 0 and residual(total) >= 0, so a root is bracketed.
        let (mut lo, mut hi) = (0.0_f64, total);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if residual(mid) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
            if hi - lo <= f64::EPSILON * total {
                break;
            }
        }
        let gas_at_equilibrium = 0.5 * (lo + hi);
        out.push(Partition {
            species: p.species.clone(),
            condensed_phase,
            total,
            gas_now: gas,
            gas_at_equilibrium,
            henry_mol_per_l_atm: h,
            partial_pressure_pa: gas_at_equilibrium / gas_capacity * 101_325.0,
            source: coeff.provenance,
        });
    }
    out
}

/// Move each partition to its equilibrium and say so. Returns the events;
/// the vessel's pressure is refreshed when anything moved.
pub fn settle(vessel: &mut Vessel) -> Vec<Event> {
    let mut events = Vec::new();
    let mut moved = false;
    for part in partitions(vessel) {
        let delta = part.shortfall();
        if delta.abs() <= TRACE {
            continue;
        }
        if delta > 0.0 {
            // Liquid first, then aqueous: whichever the species is held as.
            let mut left = delta;
            for phase in [Phase::Liquid, Phase::Aqueous] {
                if left <= 0.0 {
                    break;
                }
                left -= vessel.withdraw_phase(&part.species, Moles(left), phase).0;
            }
            vessel.deposit(part.species.clone(), Moles(delta - left), Phase::Gas);
        } else {
            let back = vessel
                .withdraw_phase(&part.species, Moles(-delta), Phase::Gas)
                .0;
            vessel.deposit(part.species.clone(), Moles(back), part.condensed_phase);
        }
        moved = true;
        if delta.abs() >= crate::OBSERVABLE_MOLES {
            events.push(Event::HeadspacePartitioned {
                vessel: vessel.id,
                species: part.species.clone(),
                to_gas: delta > 0.0,
                moles: Moles(delta.abs()),
                gas_fraction: part.gas_at_equilibrium / part.total,
                partial_pressure_pa: part.partial_pressure_pa,
                henry_mol_per_l_atm: part.henry_mol_per_l_atm,
                source: part.source.to_string(),
            });
        }
    }
    if moved {
        vessel.refresh_pressure();
    }
    events
}

/// The solver-stack face of [`settle`].
#[derive(Debug, Default, Clone, Copy)]
pub struct HeadspacePartitionEquilibrator;

impl Equilibrator for HeadspacePartitionEquilibrator {
    fn name(&self) -> &'static str {
        "headspace-partition"
    }

    fn route_kind(&self) -> SolverRouteKind {
        // A closed-form law evaluated on a reviewed coefficient is a
        // computation, as CEA's minimisation over NASA polynomials is; the
        // coefficient's provenance travels in the event. Calling it curated
        // would let this side-observation outrank the aqueous engine's
        // computed answer in the corpus classifier — th-092, "can ammonia
        // gas dissolve into water?", is answered by PHREEQC, and the 0.7%
        // that Henry's law puts in the headspace is a footnote to it.
        SolverRouteKind::Computed
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        partitions(vessel)
            .iter()
            .any(|p| p.shortfall().abs() > TRACE)
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        // A phase distribution makes no bond. Claiming chemistry here would
        // route a beaker away from the aqueous solver that should see it.
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        Ok(settle(vessel))
    }
}

/// Gases that a kinetic product in an OPEN vessel takes up into the liquid
/// below its bubble threshold, rather than losing to the room.
///
/// Sulfur dioxide is the case (H6): thiosulfate + acid made 2.9 mmol of
/// SO2 that sat in an open beaker as a Gas portion — neither escaping nor
/// dissolving, although SO2 is very soluble (about 1.2 mol per litre of
/// water per atmosphere). Its dissolved form has an aqueous owner: the
/// S(IV) pool in `sulfur_iv.rs` and the SO2/HSO3- acid pair in
/// `displacement.rs` both read `SO2` held as Aqueous.
///
/// The other tabulated gases are deliberately NOT here: their open-vessel
/// owner is chosen in [`crate::gas_boundary::open_owner`] — Cl₂ to the
/// chlorine-water pool, CO₂ to the carbonate tail, and the sparingly
/// soluble rest (O₂ from peroxide, H₂, N₂) out through the boundary.
///
/// Hydrogen sulfide joined on 2026-11-24 (C1 sulfur lane): a dose of the gas
/// bubbled into a beaker of copper or lead salt solution sat as a Gas
/// portion beside the liquid, so it neither lowered the pH nor met the metal
/// ion. Its dissolved neutral share has an aqueous owner too, the reduced
/// sulfur split's basis key `H2S(aq)` (see [`dissolved_key`]).
pub const OPEN_BOUNDARY_UPTAKE: &[&str] = &["SO2", "hydrogen_sulfide"];

/// The Henry-table formula and the aqueous inventory key of a gas in
/// [`OPEN_BOUNDARY_UPTAKE`]. Sulfur dioxide keeps its key when dissolved;
/// hydrogen sulfide's dissolved share books under the basis key `H2S(aq)`,
/// never under the gas key, which has no aqueous role (`derived.rs`).
pub fn dissolved_key(gas: &str) -> (&str, &str) {
    match gas {
        "hydrogen_sulfide" => ("H2S", "H2S(aq)"),
        other => (other, other),
    }
}

/// The gas a dissolved share is of: the way back from [`dissolved_key`].
pub fn gas_of_dissolved(key: &str) -> &str {
    OPEN_BOUNDARY_UPTAKE
        .iter()
        .find(|gas| dissolved_key(gas).1 == key)
        .copied()
        .unwrap_or(key)
}

/// H6: send the gas a curated rate law just made in an open vessel through
/// the open boundary.
///
/// `made` lists each gas product and the moles of it this interval wrote as
/// a Gas portion. Over an [`crate::vessel::Headspace::Open`] vessel nothing
/// owns a headspace inventory, so a Gas portion left there is neither in
/// the room nor in the liquid. Each parcel is resolved here:
///
/// * a gas in [`OPEN_BOUNDARY_UPTAKE`] with a reviewed Henry coefficient,
///   over liquid, dissolves up to its bubble threshold — the amount the
///   liquid holds under bubbles of that gas, `H(T) · V_liq · p`
///   ([`crate::gas_boundary::bubble_pressure_atm`]), less what is already dissolved — because below that threshold no
///   bubble can form. Only the excess escapes; with no liquid water, all
///   of it escapes;
/// * chlorine goes to the chlorine-water pool ([`crate::chlorine`]), CO₂
///   stays with the carbonate tail, and every other gas — sparingly soluble
///   with no aqueous owner, O₂ from peroxide among them — leaves as bubbles
///   (see [`crate::gas_boundary`]).
///
/// Escape is reported as [`Event::GasEvolved`], the same event the open
/// boundary uses everywhere else; dissolution is a phase relabel of the
/// same moles, so atoms are conserved exactly either way. Sealed, swept
/// and pressure-controlled vessels are untouched: their boundary already
/// owns the gas.
pub fn settle_open_vessel_gas(vessel: &mut Vessel, made: &[(SpeciesId, f64)]) -> Vec<Event> {
    settle_with(vessel, made, |_, _| 0.0)
}

/// [`settle_open_vessel_gas`] for a gas led into the liquid. A metal or a base
/// there takes it out of each bubble, so more goes in than plain water holds.
/// How much, the aqueous solver knows: it gets what all other matter could bind
/// at most, two moles for one, and lets what is left bubble off.
pub fn settle_open_vessel_dose(vessel: &mut Vessel, made: &[(SpeciesId, f64)]) -> Vec<Event> {
    settle_with(vessel, made, |vessel, gas| {
        if !BUBBLES_FROM_THE_SOLVER.contains(&gas) {
            return 0.0;
        }
        let own = dissolved_key(gas).1;
        let others: f64 = vessel
            .contents
            .iter()
            .filter(|p| {
                p.phase != Phase::Gas
                    && p.species.0 != "water"
                    && p.species.0 != own
                    && p.moles.0 > 0.0
            })
            .map(|p| p.moles.0)
            .sum();
        2.0 * others
    })
}

/// Gases the aqueous solver lets out of an open vessel above their threshold.
/// Sulfur dioxide is not one: no dataset row takes it back out of the liquid.
const BUBBLES_FROM_THE_SOLVER: [&str; 1] = ["hydrogen_sulfide"];

fn settle_with(
    vessel: &mut Vessel,
    made: &[(SpeciesId, f64)],
    bound: impl Fn(&Vessel, &str) -> f64,
) -> Vec<Event> {
    let mut events = Vec::new();
    if !matches!(vessel.headspace, crate::vessel::Headspace::Open) {
        return events;
    }
    let mut merged: Vec<(SpeciesId, f64)> = Vec::new();
    for (species, moles) in made {
        if !(moles.is_finite() && *moles > 0.0) {
            continue;
        }
        match merged.iter_mut().find(|(s, _)| s == species) {
            Some((_, m)) => *m += moles,
            None => merged.push((species.clone(), *moles)),
        }
    }
    let water_present = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0);
    let v_liq = vessel.solvent_volume().0;
    let bubble_atm = crate::gas_boundary::bubble_pressure_atm(vessel);
    for (species, moles) in merged {
        // One boundary (`gas_boundary`): the gas, not the rate law that
        // made it, decides where it goes.
        match crate::gas_boundary::open_owner(&species.0) {
            crate::gas_boundary::OpenOwner::HenryUptake => {}
            crate::gas_boundary::OpenOwner::CarbonateTail => continue,
            crate::gas_boundary::OpenOwner::ChlorinePool => {
                let held = crate::chlorine::chlorine_pool(vessel);
                let parcel = moles.min(held);
                if parcel <= 0.0 {
                    continue;
                }
                // Hand the parcel to the chlorine-water owner exactly as a
                // curated row would: it keeps what the liquid holds at one
                // atmosphere and evolves the rest.
                let taken = crate::chlorine::take_chlorine(vessel, parcel);
                crate::chlorine::emit_chlorine(vessel, taken, &mut events);
                continue;
            }
            crate::gas_boundary::OpenOwner::Escapes => {
                let taken = vessel.withdraw_phase(&species, Moles(moles), Phase::Gas).0;
                if taken > 0.0 {
                    events.push(Event::GasEvolved {
                        vessel: vessel.id,
                        species,
                        moles: Moles(taken),
                    });
                }
                continue;
            }
        }
        let held: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == species && p.phase == Phase::Gas)
            .map(|p| p.moles.0)
            .sum();
        let parcel = moles.min(held);
        if parcel <= 0.0 {
            continue;
        }
        let (formula, aqueous) = dissolved_key(&species.0);
        let aqueous = SpeciesId::new(aqueous);
        let mut dissolve = 0.0;
        if water_present && v_liq > 0.0 {
            if let Some(coeff) = henry_lookup(formula) {
                let h = henry_at_t(coeff, vessel.temperature.0).value;
                let dissolved: f64 = vessel
                    .contents
                    .iter()
                    .filter(|p| p.species == aqueous && p.phase == Phase::Aqueous)
                    .map(|p| p.moles.0)
                    .sum();
                dissolve = (h * v_liq * bubble_atm + bound(vessel, &species.0) - dissolved)
                    .clamp(0.0, parcel);
            }
        }
        let taken = vessel.withdraw_phase(&species, Moles(parcel), Phase::Gas).0;
        let dissolve = dissolve.min(taken);
        if dissolve > 0.0 {
            vessel.deposit(aqueous, Moles(dissolve), Phase::Aqueous);
            // A gas warms the water it dissolves in, by the slope of its own
            // solubility with temperature.
            if let Some(coeff) = henry_lookup(formula) {
                vessel.excess_enthalpy_j +=
                    dissolve * coeff.c_kelvin * crate::constants::GAS_CONSTANT;
            }
        }
        let escaped = taken - dissolve;
        if escaped > 0.0 {
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species,
                moles: Moles(escaped),
            });
        }
    }
    if !events.is_empty() {
        vessel.refresh_pressure();
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{Kelvin, Liters};
    use crate::vessel::{Headspace, VesselId};

    fn sealed_jar(headspace_l: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "jar");
        v.headspace = Headspace::Sealed {
            volume: Liters(headspace_l),
        };
        v
    }

    #[test]
    fn only_species_the_registry_does_not_carry_as_gas_qualify() {
        assert!(
            coefficient_for("NH3").is_some(),
            "ammonia solution partitions"
        );
        for gas in ["CO2", "CO2(aq)", "O2", "N2", "H2"] {
            assert!(
                coefficient_for(gas).is_none(),
                "{gas} arrives as a gas and is PHREEQC's to dissolve"
            );
        }
        assert!(coefficient_for("water").is_none());
        assert!(coefficient_for("NaCl").is_none());
    }

    #[test]
    fn ammonia_in_a_sealed_jar_reaches_the_headspace() {
        let mut v = sealed_jar(0.5);
        v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Liquid);
        let parts = partitions(&v);
        assert_eq!(parts.len(), 1);
        let p = &parts[0];
        // 0.5 L / (0.082057 × 298.15) = 0.02044 mol/atm of headspace. The
        // liquid is the ammonia itself — 0.17 g at 0.898 g/mL is 0.190 mL,
        // × 57 mol/(L·atm) = 0.0108 mol/atm when all of it is still there,
        // and less as it leaves — so the fixed point sits far above the
        // 65.7% the closed form gives at the starting volume.
        let frac = p.gas_at_equilibrium / p.total;
        assert!(frac > 0.9 && frac < 1.0, "gas share {frac}");
        // Self-consistent: the share is the closed form AT the liquid volume
        // that share leaves behind.
        let r = crate::volatility::R_LITRE_ATM * v.temperature.0;
        let c = 0.5 / r;
        let v_liq_left = (p.total - p.gas_at_equilibrium) * 17.031 / 0.898 / 1000.0;
        let closed = p.total * c / (p.henry_mol_per_l_atm * v_liq_left + c);
        assert!(
            (closed - p.gas_at_equilibrium).abs() < 1e-9,
            "{closed} vs {}",
            p.gas_at_equilibrium
        );
        let events = settle(&mut v);
        assert_eq!(events.len(), 1);
        let gas: f64 = v
            .contents
            .iter()
            .filter(|q| q.phase == Phase::Gas && q.species.0 == "NH3")
            .map(|q| q.moles.0)
            .sum();
        assert!((gas - p.gas_at_equilibrium).abs() < 1e-12);
        let total: f64 = v
            .contents
            .iter()
            .filter(|q| q.species.0 == "NH3")
            .map(|q| q.moles.0)
            .sum();
        assert!((total - 0.01).abs() < 1e-12, "nothing created or lost");
        // Second pass: already at equilibrium, nothing to do.
        assert!(settle(&mut v).is_empty());
        assert!(!HeadspacePartitionEquilibrator.applies(&v));
    }

    #[test]
    fn water_holds_ammonia_back() {
        let mut v = sealed_jar(0.5);
        v.deposit(SpeciesId::new("water"), Moles(27.75), Phase::Liquid); // 0.5 L
        v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Aqueous);
        let p = &partitions(&v)[0];
        // 57 × 0.5 = 28.5 mol/atm of water against 0.0204 of air.
        let frac = p.gas_at_equilibrium / p.total;
        assert!(frac < 1e-3, "dilute ammonia mostly stays dissolved: {frac}");
        assert!(frac > 1e-4, "but not entirely: {frac}");
        assert_eq!(p.condensed_phase, Phase::Aqueous);
    }

    #[test]
    fn a_cooled_jar_takes_its_ammonia_back() {
        let mut v = sealed_jar(0.5);
        v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Liquid);
        settle(&mut v);
        let warm_gas = partitions(&v)[0].gas_now;
        v.temperature = Kelvin(278.15);
        let events = settle(&mut v);
        assert!(matches!(
            events.as_slice(),
            [Event::HeadspacePartitioned { to_gas: false, .. }]
        ));
        let cold_gas = partitions(&v)[0].gas_now;
        assert!(cold_gas < warm_gas, "{cold_gas} < {warm_gas}");
        let liquid: f64 = v
            .contents
            .iter()
            .filter(|q| q.phase == Phase::Liquid && q.species.0 == "NH3")
            .map(|q| q.moles.0)
            .sum();
        assert!(liquid > 0.0, "it went back into the liquid it came from");
    }

    #[test]
    fn an_open_vessel_is_left_alone() {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Liquid);
        assert!(partitions(&v).is_empty());
        assert!(settle(&mut v).is_empty());
    }

    fn open_water_beaker() -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
        v
    }

    #[test]
    fn h6_open_vessel_sulfur_dioxide_dissolves_below_its_bubble_threshold() {
        let mut v = open_water_beaker();
        v.deposit(SpeciesId::new("SO2"), Moles(0.003), Phase::Gas);
        let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("SO2"), 0.003)]);
        assert!(events.is_empty(), "{events:?}");
        let aq: f64 = v
            .contents
            .iter()
            .filter(|p| p.species.0 == "SO2" && p.phase == Phase::Aqueous)
            .map(|p| p.moles.0)
            .sum();
        assert!((aq - 0.003).abs() < 1e-15);
        assert!(!v.contents.iter().any(|p| p.phase == Phase::Gas));
    }

    #[test]
    fn h6_only_the_excess_over_the_threshold_escapes() {
        let mut v = open_water_beaker();
        let litres = v.solvent_volume().0;
        let capacity = henry_at_t(henry_lookup("SO2").unwrap(), v.temperature.0).value
            * litres
            * crate::gas_boundary::bubble_pressure_atm(&v);
        let made = capacity + 0.05;
        v.deposit(SpeciesId::new("SO2"), Moles(made), Phase::Gas);
        let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("SO2"), made)]);
        let escaped: f64 = events
            .iter()
            .map(|e| match e {
                Event::GasEvolved { moles, .. } => moles.0,
                _ => 0.0,
            })
            .sum();
        assert!((escaped - 0.05).abs() < 1e-9, "{escaped}");
        let total: f64 = v
            .contents
            .iter()
            .filter(|p| p.species.0 == "SO2")
            .map(|p| p.moles.0)
            .sum();
        assert!((total - capacity).abs() < 1e-9);
    }

    #[test]
    fn h6_sparingly_soluble_gases_escape_carbon_dioxide_is_the_tails_and_dry_vessels_vent() {
        // O2's Henry constant is 1.3e-3 mol/(L atm) (Sander 2015) and it has
        // no aqueous owner here: made over an open beaker, it leaves whole.
        let mut v = open_water_beaker();
        v.deposit(SpeciesId::new("O2"), Moles(0.001), Phase::Gas);
        let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("O2"), 0.001)]);
        assert!(matches!(
            events.as_slice(),
            [Event::GasEvolved { moles, .. }] if (moles.0 - 0.001).abs() < 1e-15
        ));
        assert!(!v.contents.iter().any(|p| p.species.0 == "O2"));
        // CO2 is owned by the carbonate tail's exchange with the room.
        v.deposit(SpeciesId::new("CO2"), Moles(0.001), Phase::Gas);
        assert!(settle_open_vessel_gas(&mut v, &[(SpeciesId::new("CO2"), 0.001)]).is_empty());

        let mut dry = Vessel::new(VesselId(0), "crucible");
        dry.deposit(SpeciesId::new("SO2"), Moles(0.002), Phase::Gas);
        let events = settle_open_vessel_gas(&mut dry, &[(SpeciesId::new("SO2"), 0.002)]);
        assert_eq!(events.len(), 1);
        assert!(dry.contents.is_empty());
    }

    #[test]
    fn h6_a_closed_boundary_keeps_what_it_makes() {
        let mut v = open_water_beaker();
        v.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(0.5),
        };
        v.deposit(SpeciesId::new("SO2"), Moles(0.003), Phase::Gas);
        let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("SO2"), 0.003)]);
        assert!(events.is_empty());
        assert!(v
            .contents
            .iter()
            .any(|p| p.species.0 == "SO2" && p.phase == Phase::Gas));
    }

    #[test]
    fn hydrogen_sulfide_dissolves_as_its_basis_key_up_to_the_bubble_threshold() {
        // 100 mL holds 0.1013 mol/(L atm) x 0.1 L = 10.1 mmol at one
        // atmosphere: a 2 mmol dose dissolves whole, as H2S(aq).
        let mut v = open_water_beaker();
        v.deposit(SpeciesId::new("hydrogen_sulfide"), Moles(0.002), Phase::Gas);
        let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("hydrogen_sulfide"), 0.002)]);
        assert!(events.is_empty(), "{events:?}");
        let aq: f64 = v
            .contents
            .iter()
            .filter(|p| p.species.0 == "H2S(aq)" && p.phase == Phase::Aqueous)
            .map(|p| p.moles.0)
            .sum();
        assert!((aq - 0.002).abs() < 1e-12, "{aq}");
        assert!(!v.contents.iter().any(|p| p.species.0 == "hydrogen_sulfide"));
        // Far above the threshold only the excess escapes, as the gas key.
        let mut v = open_water_beaker();
        let litres = v.solvent_volume().0;
        let capacity = henry_at_t(henry_lookup("H2S").unwrap(), v.temperature.0).value
            * litres
            * crate::gas_boundary::bubble_pressure_atm(&v);
        v.deposit(
            SpeciesId::new("hydrogen_sulfide"),
            Moles(3.0 * capacity),
            Phase::Gas,
        );
        let events = settle_open_vessel_gas(
            &mut v,
            &[(SpeciesId::new("hydrogen_sulfide"), 3.0 * capacity)],
        );
        let escaped: f64 = events
            .iter()
            .map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == "hydrogen_sulfide" => {
                    moles.0
                }
                _ => 0.0,
            })
            .sum();
        assert!(
            (escaped - 2.0 * capacity).abs() < 1e-9 * capacity,
            "{escaped} vs {capacity}"
        );
    }
}
