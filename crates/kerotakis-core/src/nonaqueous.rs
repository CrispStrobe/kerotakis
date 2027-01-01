//! CAP-23, rung 1: computed answers for the single-solvent organic
//! bench. Every wired solution model assumed water; a beaker of
//! ethanol full of salts drew a wall of "not yet modelled". But
//! "sodium chloride is practically insoluble in ethanol" is not a
//! model gap — it is chemistry with a handbook value, and "zinc does
//! not react with dry ethanol at bench conditions" is knowledge, not
//! an apology. The legacy numerical table now has withdrawn provenance:
//! every affected pair reports a model boundary, including liquid residues.
//! Retained numerical behavior is provisional, not a validated prediction.
//!
//! Model boundary, stated once and carried in every event: dissolved
//! amounts in an organic solvent are undissociated solute held at the
//! curated solubility limit. No speciation, no activity model, no
//! electrical conductivity claim — those need an electrolyte theory
//! for the solvent, which this deliberately is not. Mixtures of two
//! organic solvents, and water present in any amount, are outside
//! this rung: the honesty pass keeps those.

use crate::i18n::Locale;
use crate::ops::Event;
use crate::phrase::{Phrase, Slot};
use crate::solve::{Equilibrator, SolveError};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

/// Solvents this rung understands: one of these as the only liquid,
/// with no water anywhere, makes the vessel a single-solvent organic
/// bench.
pub const KNOWN_SOLVENTS: &[&str] = &["ethanol", "hexane", "ethyl_acetate", "propanone", "CH3COOH"];

/// Curated solubility of a solid in an organic solvent near room
/// temperature, g of solute per 100 mL of solvent. `0.0` renders as
/// "practically insoluble". Values are general-reference magnitudes, good
/// to the first digit; the point is the verdict and its order of
/// magnitude, and the provenance says exactly that.
///
/// ## Sixty-five legacy source lines were withdrawn on 2026-09-13
///
/// All sixty-five of these rows cited "CRC Handbook, 97th ed." as the
/// source of the number. PLAN.md's provenance audit puts that handbook on
/// the commercial row, and the project's rule for an avoid-row source is
/// that the claim stops and the prose stays as commentary. So the citation
/// is gone from every row and the magnitude it carried is kept, prefixed
/// by a statement that nothing supports it.
///
/// This is the same withdrawal the phase route's latent heats took, and it
/// is here for the same two reasons.
///
/// The first is that these were live claims, not historical notes: the
/// `source` field exists so that a bench which prints a solubility verdict
/// can print the book behind it, and the book it named is one the project
/// may not ship from.
///
/// The numbers remain as explicitly provisional legacy behavior, with a
/// machine-readable withdrawal status and a model boundary at each consumer.
/// Missing rows no longer imply unlimited solid dissolution in `curated`:
/// only already-liquid inventory is available without a solubility cap.
/// Replacing or disabling the remaining legacy values requires a separately
/// reviewed phase-ownership contract and compatible primary measurements.
///
/// No open replacement was found. The IUPAC-NIST Solubility Data Series
/// is published in J. Phys. Chem. Ref. Data and is copyrighted; PubChem's
/// experimental solubilities for these salts cite the same handbook, so
/// routing through PubChem would launder the problem rather than fix it.
/// What a row here needs is its own primary measurement with a DOI, in the
/// shape `literature/hartley-campbell-iodine-water` uses in the registry —
/// which is, appropriately, a 1908 solubility measurement.
mod tables;
pub use tables::{OrganicSolubility, SolubilityProvenance, INERT_IN_SOLVENT, ORGANIC_SOLUBILITY};

/// The single organic solvent of a water-free vessel, if there is
/// exactly one and it is on the known list.
pub fn single_organic_solvent(vessel: &Vessel) -> Option<&'static str> {
    let mut found: Option<&'static str> = None;
    for p in &vessel.contents {
        match p.phase {
            Phase::Aqueous => return None,
            Phase::Liquid => {
                if p.species.0 == "water" {
                    return None;
                }
                // A dissolved liquid solute (e.g. previously dissolved
                // NaOH) must not be mistaken for a second solvent; only
                // known solvents count.
                if let Some(s) = KNOWN_SOLVENTS.iter().find(|s| **s == p.species.0.as_str()) {
                    match found {
                        None => found = Some(s),
                        Some(prev) if prev == *s => {}
                        Some(_) => return None,
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// How a registry liquid relates to the aqueous model's medium admission.
///
/// Declared, never inferred from spelling: every registry species whose
/// standard phase is liquid must appear in [`REGISTRY_LIQUID_MEDIA`]
/// (`tests/nonaqueous_routing.rs` enumerates the registry and fails on a new
/// unclassified liquid). Several registry "liquids" are the dissolved solute
/// of an aqueous reagent bottle (hydrochloric acid, ammonia solution,
/// bleach): their own water arrives as `water`, so they are solutes, not a
/// competing matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiquidMedium {
    /// The aqueous solvent itself.
    Water,
    /// An organic liquid that competes with water as the solvent. Counted
    /// whatever its miscibility: no validated two-liquid activity/partition
    /// model exists, so a majority of it refuses rather than solves only
    /// the water layer.
    Organic,
    /// Liquid hydrogen peroxide (#839).
    Peroxide,
    /// A concentrated mineral acid liquid (sulfuric, phosphoric).
    MineralAcid,
    /// A neat molecular strong acid (hydrogen chloride, hydrogen iodide).
    /// Its bottle normally arrives with its own water; neat, it is counted
    /// in the acid term exactly like a concentrated sulfuric or phosphoric
    /// acid once any water is present, so a little reaction water cannot
    /// admit it as a solution (see `matrix_moles`).
    StrongAcid,
    /// The solute of an aqueous reagent bottle; not a matrix.
    AqueousReagentSolute,
    /// Not a solvent matrix at bench conditions (a cryogen boils off).
    NotAMatrix,
}

/// Every registry liquid, classified. Order is irrelevant.
pub const REGISTRY_LIQUID_MEDIA: &[(&str, LiquidMedium)] = &[
    ("water", LiquidMedium::Water),
    ("ethanol", LiquidMedium::Organic),
    ("hexane", LiquidMedium::Organic),
    ("ethyl_acetate", LiquidMedium::Organic),
    ("propanone", LiquidMedium::Organic),
    ("CH3COOH", LiquidMedium::Organic),
    ("methanol", LiquidMedium::Organic),
    ("isopropanol", LiquidMedium::Organic),
    ("tert_butanol", LiquidMedium::Organic),
    ("lactic_acid", LiquidMedium::Organic),
    ("bromoethane", LiquidMedium::Organic),
    ("tert_butyl_bromide", LiquidMedium::Organic),
    ("dodecane", LiquidMedium::Organic),
    ("hexadecane", LiquidMedium::Organic),
    ("H2O2", LiquidMedium::Peroxide),
    ("H2SO4", LiquidMedium::MineralAcid),
    ("H3PO4", LiquidMedium::MineralAcid),
    ("HCl", LiquidMedium::StrongAcid),
    ("HI", LiquidMedium::StrongAcid),
    // Pure nitric acid (2026-11-25): a neat molecular strong acid, counted
    // in the acid term like HCl and HI.
    ("HNO3", LiquidMedium::StrongAcid),
    // Liquid bromine: a non-aqueous molecular liquid that competes with
    // water as the solvent exactly as the organic liquids do.
    ("Br2", LiquidMedium::Organic),
    // Caramel is the molten sucrose intermediate; like any organic melt it
    // competes with water as a solvent rather than counting as water.
    ("caramel", LiquidMedium::Organic),
    ("NH3", LiquidMedium::AqueousReagentSolute),
    ("NaOCl", LiquidMedium::AqueousReagentSolute),
    ("liquid_nitrogen", LiquidMedium::NotAMatrix),
];

pub fn liquid_medium(key: &str) -> Option<LiquidMedium> {
    REGISTRY_LIQUID_MEDIA
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, m)| *m)
        // WS-A: a bulk-imported liquid declares its class in its data row.
        .or_else(|| crate::precision::bulk_organic_liquid(key).then_some(LiquidMedium::Organic))
}

/// Owned liquid/aqueous moles of each matrix class.
fn matrix_moles(vessel: &Vessel) -> (f64, f64, f64, f64) {
    let (mut water, mut organic, mut peroxide, mut acid) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut strong = 0.0f64;
    for p in &vessel.contents {
        if !matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
            continue;
        }
        let key = p.species.0.as_str();
        // KNOWN_SOLVENTS stays authoritative for the organic rung even if a
        // pack ever loads one without a registry liquid row.
        let medium = liquid_medium(key).or_else(|| {
            KNOWN_SOLVENTS
                .contains(&key)
                .then_some(LiquidMedium::Organic)
        });
        match medium {
            Some(LiquidMedium::Water) => water += p.moles.0,
            Some(LiquidMedium::Organic) => organic += p.moles.0,
            Some(LiquidMedium::Peroxide) => peroxide += p.moles.0,
            Some(LiquidMedium::MineralAcid) => acid += p.moles.0,
            Some(LiquidMedium::StrongAcid) => strong += p.moles.0,
            _ => {}
        }
    }
    // A neat strong acid with no water at all is a bottle on its way into a
    // solution (acid poured before the water) and keeps its old silence;
    // once ANY water is present it competes as an acid matrix, so a little
    // reaction water cannot admit ~3 mol of HCl as an aqueous solution.
    if water > 0.0 {
        acid += strong;
    }
    (water, organic, peroxide, acid)
}

/// The mole fraction of water among the liquids that could act as a
/// solvent, when an organic liquid, liquid peroxide or concentrated mineral
/// acid matrix is present (see [`LiquidMedium`]). Peroxide and mineral acids
/// are counted for aqueous-model admission only, without adding them to the
/// organic solubility tables. `None` when no competing matrix is present;
/// a dry peroxide or acid has fraction zero.
///
/// CAP-23 rung 3, routing half: an aqueous activity model describes a
/// solution IN WATER. Below [`AQUEOUS_WATER_FRACTION_FLOOR`] the liquid
/// is chiefly the organic, water is the minority guest, and asking the
/// aqueous engine anyway produced divergence dressed as a crash
/// (curiosity th-057: permanganate in ethanol, whose curated oxidation
/// leaves a trace of by-product water). The Born-corrected mixed-solvent
/// log K remains declined until someone brings data worth trusting.
pub fn water_fraction_among_solvents(vessel: &Vessel) -> Option<f64> {
    let (water, organic, peroxide, acid) = matrix_moles(vessel);
    ((organic > 0.0 && water > 0.0) || peroxide > 0.0 || acid > 0.0)
        .then_some(water / (water + organic + peroxide + acid))
}

/// Below this water mole fraction the aqueous engine is not asked: the
/// mixture is not admitted as a water-majority solvent. The shipped
/// aqueous activity models do not validate that competing liquid matrix. An editorial teaching
/// boundary, stated wherever it acts.
pub const AQUEOUS_WATER_FRACTION_FLOOR: f64 = 0.5;

/// Kept for callers of the #839 name; see [`non_water_matrix_boundary`].
pub fn peroxide_medium_boundary(vessel: &mut Vessel) -> Option<Event> {
    non_water_matrix_boundary(vessel)
}

/// Withdraw aqueous diagnostics over a peroxide- or mineral-acid-rich
/// matrix. This is an admission boundary using the existing editorial
/// water-majority floor, not a fitted activity model. Matter and
/// independently represented kinetics remain untouched. Both the direct
/// aqueous entry point and the honesty tail use it, including previously
/// complete readings. Organic majorities keep their own
/// `not-modeled.mostly-organic-solvent` honesty route.
pub fn non_water_matrix_boundary(vessel: &mut Vessel) -> Option<Event> {
    let (_, _, peroxide, acid) = matrix_moles(vessel);
    if (peroxide <= 0.0 && acid <= 0.0)
        || water_fraction_among_solvents(vessel).is_none_or(|x| x >= AQUEOUS_WATER_FRACTION_FLOOR)
    {
        return None;
    }
    let reason = if peroxide > 0.0 {
        Phrase::bare(
            "not-modeled.peroxide-rich-medium",
            "this peroxide-containing liquid is below the aqueous model's editorial water-majority admission boundary. A trace of water produced by a reaction does not establish an aqueous solvent. No validated activity model for this peroxide-rich medium is available: aqueous pH, ionic strength and speciation are withdrawn, the inventory is retained, and independently represented reaction progress is not a complete prediction for the mixture",
        )
    } else {
        let water = water_fraction_among_solvents(vessel).unwrap_or(0.0);
        Phrase::new(
            "not-modeled.concentrated-acid-medium",
            "this concentrated mineral acid is below the aqueous model's editorial water-majority admission boundary (water is {percent}% of the liquid). No validated activity model for a concentrated-acid medium is available: aqueous pH, ionic strength and speciation are withdrawn and the inventory is retained",
            vec![(
                "percent".to_string(),
                Slot::number(format!("{:.0}", water * 100.0)),
            )],
        )
    };
    vessel.solution = None;
    vessel.free_proton = 0.0;
    vessel.free_hydroxide = 0.0;
    vessel.bound_heat_j = None;
    vessel.resolved.invalidate();
    Some(Event::not_modeled(
        vessel.id,
        crate::ops::NotModelledCause::ModelBoundary,
        reason,
    ))
}

/// THE shared aqueous admission predicate (non-mutating): the liquid is a
/// water-majority solvent by [`water_fraction_among_solvents`], or holds no
/// competing matrix at all. Every aqueous route asks this one function.
pub fn aqueous_model_admits(vessel: &Vessel) -> bool {
    water_fraction_among_solvents(vessel).is_none_or(|x| x >= AQUEOUS_WATER_FRACTION_FLOOR)
}

/// The mutating half of [`aqueous_model_admits`] for routes that must speak
/// the refusal; see [`non_water_matrix_boundary`].
pub fn aqueous_admission_boundary(vessel: &mut Vessel) -> Option<Event> {
    non_water_matrix_boundary(vessel)
}

/// True when this rung has a computed verdict for the pair — the
/// honesty pass consults this so a spoken answer is not followed by an
/// apology for the same solid.
pub fn verdict_exists(species: &SpeciesId, solvent: &str) -> bool {
    ORGANIC_SOLUBILITY
        .iter()
        .any(|r| r.solute == species.0 && r.solvent == solvent)
        || INERT_IN_SOLVENT
            .iter()
            .any(|(m, s, _)| *m == species.0 && *s == solvent)
}

/// Report unvalidated numerical support before any consumer can use or consume
/// the solute. Liquid residues matter too: a dissolved label is not provenance.
/// This does not replace the legacy values with unlimited dissolution or claim
/// that their phase partition, reaction extent or yield has been validated.
pub(crate) fn solubility_boundaries(vessel: &Vessel, solvent: &str) -> Vec<Event> {
    ORGANIC_SOLUBILITY
        .iter()
        .filter(|row| {
            row.solvent == solvent
                && row.provenance != SolubilityProvenance::Measured
                && vessel.contents.iter().any(|portion| {
                    portion.species.0 == row.solute
                        && matches!(portion.phase, Phase::Solid | Phase::Liquid)
                        && portion.moles.0 > 0.0
                })
        })
        .map(|row| {
            let (key, english) = match row.provenance {
                SolubilityProvenance::Withdrawn => (
                    "not-modeled.withdrawn-organic-solubility",
                    "{solute} in {solvent}: the legacy solubility value has withdrawn provenance and no supported replacement. No dissolution is booked from that withdrawn value; quantities or yields that depend on that dissolution remain provisional and are not validated predictions. Independent heterogeneous routes that consume the solid directly are not made provisional by this row; organic electrolyte speciation and activities are not modeled",
                ),
                SolubilityProvenance::EditorialEstimate => (
                    "not-modeled.editorial-organic-solubility",
                    "{solute} in {solvent}: the solubility value is an editorial teaching estimate, not a measured numerical limit. Reported dissolved amounts, phase partition and dependent reaction yields are provisional, not validated predictions",
                ),
                SolubilityProvenance::Measured => unreachable!("filtered above"),
            };
            Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    key,
                    english,
                    vec![
                        ("solute".into(), Slot::text(row.solute)),
                        ("solvent".into(), Slot::text(solvent)),
                    ],
                ),
            )
        })
        .collect()
}

/// Applies curated organic-solvent verdicts: dissolution to the
/// handbook limit, and computed inertness. Sits between the curated
/// reactions and the aqueous engine in every stack.
pub struct NonAqueousEquilibrator;

impl Equilibrator for NonAqueousEquilibrator {
    fn name(&self) -> &'static str {
        "nonaqueous-curated"
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        let Some(solvent) = single_organic_solvent(vessel) else {
            return false;
        };
        vessel.contents.iter().any(|p| {
            p.moles.0 > 0.0
                && matches!(p.phase, Phase::Solid | Phase::Liquid)
                && verdict_exists(&p.species, solvent)
        })
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = Vec::new();
        let Some(solvent) = single_organic_solvent(vessel) else {
            return Ok(events);
        };
        events.extend(solubility_boundaries(vessel, solvent));
        let solvent_id = SpeciesId::new(solvent);
        let solvent_data =
            species::lookup(&solvent_id).expect("known solvents are registry species");
        let solvent_moles: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == solvent_id && p.phase == Phase::Liquid)
            .map(|p| p.moles.0)
            .sum();
        let solvent_ml = solvent_moles * solvent_data.molar_mass / solvent_data.density;

        // Collect verdicts first; mutate after (no aliasing games).
        let mut dissolutions: Vec<(SpeciesId, Moles, Moles)> = Vec::new();
        let mut inerts: Vec<(SpeciesId, &'static str)> = Vec::new();
        for p in &vessel.contents {
            if p.phase != Phase::Solid || p.moles.0 <= 0.0 {
                continue;
            }
            if let Some(row) = ORGANIC_SOLUBILITY
                .iter()
                .find(|r| r.solute == p.species.0 && r.solvent == solvent)
            {
                let data = species::lookup(&p.species);
                let limit_mol = match data {
                    Some(d) => row.g_per_100ml * (solvent_ml / 100.0) / d.molar_mass,
                    None => 0.0,
                };
                // Already-dissolved portion counts against the limit.
                let already: f64 = vessel
                    .contents
                    .iter()
                    .filter(|q| {
                        q.species == p.species && matches!(q.phase, Phase::Liquid | Phase::Aqueous)
                    })
                    .map(|q| q.moles.0)
                    .sum();
                let room = (limit_mol - already).max(0.0);
                let dissolve = p.moles.0.min(room);
                // A species already settled at its limit was verdicted on
                // a previous pass; repeating "0.0000 mol dissolved" every
                // step is noise. (A fully insoluble solid has no dissolved
                // marker to remember, so its verdict does repeat — the
                // price of statelessness, and the honest default.)
                if dissolve <= 0.0 && already > 0.0 {
                    continue;
                }
                dissolutions.push((
                    p.species.clone(),
                    Moles(dissolve),
                    Moles(p.moles.0 - dissolve),
                ));
            } else if let Some((_, _, why)) = INERT_IN_SOLVENT
                .iter()
                .find(|(m, s, _)| *m == p.species.0 && *s == solvent)
            {
                inerts.push((p.species.clone(), *why));
            }
        }

        // Enthalpy, not temperature, is what survives the relabelling —
        // the same rule `kerotakis-phreeqc`'s aqueous tail already keeps
        // across speciation, kept here across dissolution.
        //
        // Calling a solid "dissolved" moves it from its own Cp(T) curve to
        // the flat registry constant, because a species that owns only a
        // solid curve has none for the liquid phase and
        // `states::heat_capacity_curve` falls back to the number. Curve and
        // constant agree at the reference temperature and nowhere else, so
        // relabelling at a fixed temperature silently rewrote the vessel's
        // enthalpy: sodium chloride into warm ethanol lost
        // 4.3e-5 J per (K above 298.15 K) squared, no matter how much salt
        // was poured, because only the handbook limit ever dissolves. That
        // is 0.0157 J on a 46 K beaker and it is what made
        // `conservation::energy_is_conserved` flaky.
        //
        // Dissolution in this rung carries no heat of solution — the curated
        // rows are solubilities, not enthalpies — so the vessel's enthalpy is
        // exactly what it was and the temperature is whatever the new
        // mixture's heat capacity says it is. The shift is real but tiny:
        // 1.5e-5 K in the case above, because the two Cp models differ in
        // the third decimal, not the first.
        let t_ref = crate::units::Kelvin::STANDARD.0;
        let held = vessel.enthalpy().0;
        let relabelled = dissolutions.iter().any(|(_, dissolve, _)| dissolve.0 > 0.0);

        for (species_id, dissolve, remaining) in dissolutions {
            if dissolve.0 > 0.0 {
                // A measured solute is booked as dissolved, the tag it also
                // has in water, so a second liquid can take its share.
                let booked = if ORGANIC_SOLUBILITY.iter().any(|row| {
                    row.solute == species_id.0
                        && row.solvent == solvent
                        && row.provenance == SolubilityProvenance::Measured
                }) {
                    Phase::Aqueous
                } else {
                    Phase::Liquid
                };
                vessel.withdraw_phase(&species_id, dissolve, Phase::Solid);
                vessel.deposit(species_id.clone(), dissolve, booked);
            }
            events.push(Event::DissolvedInSolvent {
                vessel: vessel.id,
                species: species_id,
                solvent: solvent_id.clone(),
                dissolved: dissolve,
                undissolved: remaining,
            });
        }
        // A vessel held at a bath temperature is held; only an adiabatic one
        // moves with its own contents.
        if relabelled
            && matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic)
            && vessel.heat_capacity() > 0.0
        {
            vessel.temperature = crate::units::Kelvin(vessel.temperature_after_from(t_ref, held));
        }

        for (species_id, why) in inerts {
            // I18N-8: keyed by the ROW of INERT_IN_SOLVENT rather than by
            // the English sentence in it. The verdict is curated prose
            // with no holes, so the key has to name a place or a reword
            // orphans every translation of it — and the place a curated
            // verdict lives is the pair it was written about.
            let reason = Phrase::new(
                &format!("inert-in-solvent.{}-{}", species_id.0, solvent),
                why,
                Vec::new(),
            );
            events.push(Event::InertInSolvent {
                vessel: vessel.id,
                species: species_id,
                solvent: solvent_id.clone(),
                why: reason.render(Locale::EN),
                reason: Some(reason),
            });
        }
        Ok(events)
    }
}

#[cfg(test)]
mod provenance_tests;
