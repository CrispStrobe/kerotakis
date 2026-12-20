//! Reducing-sugar tests: Fehling/Benedict-type copper(II) reduction to red
//! copper(I) oxide, and the Tollens silver mirror.
//!
//! An aldose (and a ketose, which hot alkali isomerises to aldoses through
//! the Lobry de Bruyn–Alberda van Ekenstein enediol) reduces alkaline
//! copper(II) to Cu₂O and ammoniacal silver(I) to metallic silver. Sucrose
//! and starch carry no free anomeric carbon and do neither; that negative is
//! the half of the test a learner is usually asked to see, and here it
//! follows from the sugar list rather than from a rule about sucrose.
//!
//! WHAT IS CLAIMED: the qualitative outcome and an atom- and charge-balanced
//! limiting-reagent stoichiometry, two electrons per sugar. WHAT IS NOT: the
//! real oxidation of a sugar by hot alkaline copper is a mixture (sugar acids,
//! chain-cleavage acids, more than two Cu per sugar); this route books one
//! representative product, gluconic acid, held molecular rather than as the
//! gluconate the alkali would make of it. No rate law, no reaction heat and no
//! calibrated yield are claimed, and the onset temperature is an editorial
//! "hot water bath" threshold. Every firing says so through a typed
//! `NotYetModeled` event.
//!
//! Chemistry: the standard textbook equations of the Fehling, Benedict and
//! Tollens tests (e.g. Vogel's Textbook of Practical Organic Chemistry, 5th
//! ed., §9.6.3), balanced here against the registry formulas.

use crate::ops::{Event, NotModelledCause};
use crate::phrase::Phrase;
use crate::species::{Phase, SpeciesData, BASE_EQUIVALENTS};
use crate::units::Moles;
use crate::vessel::Vessel;
use crate::SpeciesId;

/// The booked oxidation product. Not in the reviewed registry: it exists
/// only so that the copper and silver this route reduces have somewhere to
/// put the electrons' partner atoms. See [`PRODUCT_SPECIES`].
pub const GLUCONIC_ACID: &str = "gluconic_acid";
/// Disaccharide acid product of maltose oxidation.
pub const MALTOBIONIC_ACID: &str = "maltobionic_acid";
/// Disaccharide acid product of lactose oxidation.
pub const LACTOBIONIC_ACID: &str = "lactobionic_acid";

/// Sugars with a free (or alkali-released) carbonyl that this route admits.
/// Maltose and lactose are reducing disaccharides booked to their own
/// maltobionic and lactobionic acids; glucose and fructose go to gluconic
/// acid.
const REDUCING_SUGARS: &[&str] = &["glucose", "fructose", "maltose", "lactose"];

/// Editorial onset: the test is run in a hot water bath. Not a rate law.
pub const ONSET_K: f64 = 333.15;

const TRACE: f64 = 1e-12;

pub static PRODUCT_SPECIES: &[SpeciesData] = &[SpeciesData {
    key: GLUCONIC_ACID,
    name: "gluconic acid",
    formula: "C6H12O7",
    inchikey: "",
    // C6H12O7 from CIAAW 2021 standard atomic weights.
    molar_mass: 196.155,
    // Not priced: a dissolved product of a route that claims no heat.
    heat_capacity: 0.0,
    heat_capacity_polys: &[],
    // Placeholder for dissolved-volume accounting only, as for the enzyme
    // catalysts; no pure-substance density is claimed.
    density: 1.35,
    standard_phase: Phase::Aqueous,
    appearance: Some("colourless"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: true,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: "D-gluconic acid, C6H12O7 (PubChem CID 10690); molar mass from CIAAW 2021 atomic weights. Booked only as the representative product of the qualitative reducing-sugar route; held molecular, not speciated, with no heat capacity or pure-phase density claim",
},
SpeciesData {
    key: MALTOBIONIC_ACID,
    name: "maltobionic acid",
    formula: "C12H22O12",
    inchikey: "",
    // C12H22O12 from CIAAW 2021 standard atomic weights (maltose + O).
    molar_mass: 358.296,
    heat_capacity: 0.0,
    heat_capacity_polys: &[],
    density: 1.40,
    standard_phase: Phase::Aqueous,
    appearance: Some("colourless"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: true,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: "maltobionic acid, C12H22O12: Kerotakis editorial representative two-electron oxidation product of maltose in the qualitative Fehling/Benedict reducing-sugar test; molar mass from IUPAC/CIAAW 2021 atomic weights. Booked molecular, not speciated or priced, with no heat capacity or pure-phase density claim; project-authored editorial bookkeeping, not a measured property dataset",
},
SpeciesData {
    key: LACTOBIONIC_ACID,
    name: "lactobionic acid",
    formula: "C12H22O12",
    inchikey: "",
    molar_mass: 358.296,
    heat_capacity: 0.0,
    heat_capacity_polys: &[],
    density: 1.40,
    standard_phase: Phase::Aqueous,
    appearance: Some("colourless"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: true,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: "lactobionic acid, C12H22O12: Kerotakis editorial representative two-electron oxidation product of lactose in the qualitative Fehling/Benedict reducing-sugar test; molar mass from IUPAC/CIAAW 2021 atomic weights. Booked molecular, not speciated or priced, with no heat capacity or pure-phase density claim; project-authored editorial bookkeeping, not a measured property dataset",
}];

pub(crate) fn species_data(key: &str) -> Option<&'static SpeciesData> {
    PRODUCT_SPECIES.iter().find(|species| species.key == key)
}

/// A solid this route put at the bottom of the tube: Cu₂O or silver in a
/// vessel that holds its booked oxidation product.
/// Whether the qualitative Fehling copper reduction has produced
/// copper(I) oxide alongside its booked sugar acid product.
pub fn copper_reduced_to_cuprous_oxide(vessel: &Vessel) -> bool {
    phase_moles(vessel, "Cu2O", Phase::Solid) > TRACE
        && (phase_moles(vessel, GLUCONIC_ACID, Phase::Aqueous) > TRACE
            || phase_moles(vessel, MALTOBIONIC_ACID, Phase::Aqueous) > TRACE
            || phase_moles(vessel, LACTOBIONIC_ACID, Phase::Aqueous) > TRACE)
}

pub fn produced_solid(vessel: &Vessel, species: &SpeciesId) -> bool {
    matches!(species.0.as_str(), "Cu2O" | "Ag")
        && vessel
            .contents
            .iter()
            .any(|p| p.species.0 == GLUCONIC_ACID && p.moles.0 > TRACE)
}

fn phase_moles(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn dissolved(vessel: &Vessel, key: &str) -> f64 {
    phase_moles(vessel, key, Phase::Aqueous) + phase_moles(vessel, key, Phase::Liquid)
}

/// Aqueous copper(II) species, including carbonate/hydroxo/citrate complexes
/// the aqueous solver may report instead of free Cu+2. The reducing-sugar
/// route operates on the total dissolved copper(II) pool, not only on the
/// free-ion alias.
fn aqueous_copper_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0.starts_with("Cu"))
        .map(|p| p.moles.0)
        .sum()
}

/// Withdraw mol of copper atoms from the aqueous Cu(II) pool, taking each
/// species in proportion only as needed until the requested amount is met.
fn withdraw_aqueous_copper(vessel: &mut Vessel, mut moles: f64) -> f64 {
    let mut keys: Vec<String> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0.starts_with("Cu"))
        .map(|p| p.species.0.clone())
        .collect();
    keys.sort();
    keys.dedup();
    let requested = moles;
    for key in keys {
        if moles <= TRACE {
            break;
        }
        let available: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == key)
            .map(|p| p.moles.0)
            .sum();
        let take = available.min(moles);
        if take <= TRACE {
            continue;
        }
        let got = vessel
            .withdraw_phase(&SpeciesId::new(key.as_str()), Moles(take), Phase::Aqueous)
            .0;
        moles -= got;
    }
    (requested - moles).max(0.0)
}

fn has_water(vessel: &Vessel) -> bool {
    phase_moles(vessel, "water", Phase::Liquid) > TRACE
}

/// One non-canonical copper(II) basic solid the route can reduce, described
/// by its formula stoichiometry: Cu_a C_b H_h O_o with
/// o = a + 2b + h/2 (hydroxide/oxide/carbonate/hydroxycarbonate family).
/// Reducing one formula unit books a/2 Cu2O, b CO2 and h/2 H2O.
struct CopperHydroxySolid {
    key: String,
    formula: String,
    moles: f64,
    copper: f64,
    carbon: f64,
    hydrogen: f64,
}

fn copper_hydroxy_solids(vessel: &Vessel) -> Vec<CopperHydroxySolid> {
    let mut totals: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    for p in &vessel.contents {
        if p.phase != Phase::Solid || p.moles.0 <= TRACE {
            continue;
        }
        let key = p.species.0.as_str();
        if key == "Cu" || key == "Cu2O" || key == "Cu(OH)2" || key == "CuO" {
            continue;
        }
        if !key.starts_with("Cu") {
            continue;
        }
        *totals.entry(key.to_string()).or_default() += p.moles.0;
    }
    totals
        .into_iter()
        .filter_map(|(key, moles)| {
            let data = crate::species::lookup_key(&key)?;
            let f = crate::stoich::parse_formula(data.formula).ok()?;
            if f.counts
                .keys()
                .any(|el| !matches!(el.as_str(), "Cu" | "C" | "H" | "O"))
                || (f.charge != 0.0)
            {
                return None;
            }
            let cu = f.counts.get("Cu").copied().unwrap_or(0.0);
            let c = f.counts.get("C").copied().unwrap_or(0.0);
            let h = f.counts.get("H").copied().unwrap_or(0.0);
            let o = f.counts.get("O").copied().unwrap_or(0.0);
            if cu <= 0.0 || (o - (cu + 2.0 * c + h / 2.0)).abs() > 1e-9 {
                return None;
            }
            Some(CopperHydroxySolid {
                key,
                formula: data.formula.to_string(),
                moles,
                copper: cu,
                carbon: c,
                hydrogen: h,
            })
        })
        .collect()
}

/// Hydroxide-bearing medium with no unspent acid: the base the copper test
/// needs. Booked as the analytical basis term after a solve, or as the
/// literal strong base before one.
pub(crate) fn alkaline(vessel: &Vessel) -> bool {
    if crate::displacement::unspent_acidity(vessel) <= TRACE
        && ["base_equivalents", "OH-", "NaOH", "KOH"]
            .iter()
            .any(|key| dissolved(vessel, key) > TRACE)
    {
        return true;
    }
    // A citrate-complexed copper(II) Fehling/Benedict medium buffered by
    // carbonate/bicarbonate still reduces a reducing sugar on heating even
    // when the sugar hydrolysate carried enough weak organic acid to leave
    // the measured pH mildly acidic (about 5.5-6): the bicarbonate/citrate
    // buffer supplies the acid neutralisation as reduction proceeds. This
    // is a bounded teaching allowance for the qualitative test, not a
    // claim that acidic copper(II) citrate is a calibrated redox couple.
    buffered_citrate_copper(vessel)
}

fn buffered_citrate_copper(vessel: &Vessel) -> bool {
    if !has_water(vessel) || sugar_moles(vessel) <= TRACE {
        return false;
    }
    let has_copper = aqueous_copper_moles(vessel) > TRACE
        || phase_moles(vessel, "Cu(OH)2", Phase::Solid) > TRACE
        || phase_moles(vessel, "CuO", Phase::Solid) > TRACE
        || !copper_hydroxy_solids(vessel).is_empty();
    let has_citrate = vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > TRACE
            && (p.species.0 == "C6H5O7-3"
                || p.species.0 == "citrate"
                || p.species.0 == "citric_acid"
                || p.species.0.contains("Citrate"))
    });
    let has_carbonate_buffer = dissolved(vessel, "HCO3-") + dissolved(vessel, "CO3-2") > TRACE;
    has_copper && has_citrate && has_carbonate_buffer
}

fn base_moles(vessel: &Vessel) -> f64 {
    dissolved(vessel, BASE_EQUIVALENTS) + dissolved(vessel, "OH-")
}

fn sugar_moles(vessel: &Vessel) -> f64 {
    REDUCING_SUGARS.iter().map(|s| dissolved(vessel, s)).sum()
}

/// Withdraw `moles` of reducing sugar, glucose/fructose first, and return
/// the split as (monosaccharide, maltose, lactose) oxidised.
fn withdraw_sugar_split(vessel: &mut Vessel, mut moles: f64) -> (f64, f64, f64) {
    let mut mono = 0.0;
    let mut maltose = 0.0;
    let mut lactose = 0.0;
    for sugar in REDUCING_SUGARS {
        if moles <= 0.0 {
            break;
        }
        let id = SpeciesId::new(sugar);
        for phase in [Phase::Aqueous, Phase::Liquid] {
            let take = vessel.withdraw_phase(&id, Moles(moles), phase).0;
            match *sugar {
                "maltose" => maltose += take,
                "lactose" => lactose += take,
                _ => mono += take,
            }
            moles -= take;
        }
    }
    (mono, maltose, lactose)
}

/// Deposit the booked oxidation product(s) for the sugar actually consumed.
fn deposit_oxidised(vessel: &mut Vessel, mono: f64, maltose: f64, lactose: f64) {
    if mono > TRACE {
        vessel.deposit(SpeciesId::new(GLUCONIC_ACID), Moles(mono), Phase::Aqueous);
    }
    if maltose > TRACE {
        vessel.deposit(
            SpeciesId::new(MALTOBIONIC_ACID),
            Moles(maltose),
            Phase::Aqueous,
        );
    }
    if lactose > TRACE {
        vessel.deposit(
            SpeciesId::new(LACTOBIONIC_ACID),
            Moles(lactose),
            Phase::Aqueous,
        );
    }
}

/// Moles of copper(II) held as a clear, soluble sugar–copper(II) complex
/// in alkaline solution before warming. Honey and fruit juices keep copper
/// blue-green instead of throwing down pale-blue Cu(OH)2 immediately; this
/// bounded observable hides that solid until the reducing-sugar route fires.
/// It is a qualitative classroom surrogate, not a formation constant.
pub fn complex_moles(vessel: &Vessel) -> f64 {
    if !alkaline(vessel) || sugar_moles(vessel) <= 1e-4 {
        return 0.0;
    }
    let hydroxide = phase_moles(vessel, "Cu(OH)2", Phase::Solid);
    let copper = hydroxide + phase_moles(vessel, "Cu+2", Phase::Aqueous);
    if copper <= TRACE {
        return 0.0;
    }
    copper
}

/// Whether the soluble sugar–copper complex has taken the Cu(OH)2 solid
/// back into solution for the visual observation.
pub fn covers_solid(vessel: &Vessel, species: &crate::SpeciesId) -> bool {
    species.0 == "Cu(OH)2" && complex_moles(vessel) > TRACE
}

fn complexation_applies(vessel: &Vessel) -> bool {
    alkaline(vessel)
        && sugar_moles(vessel) > 1e-4
        && phase_moles(vessel, "Cu(OH)2", Phase::Solid) > TRACE
}

/// Move alkaline sugar-complexed copper(II) out of the solid Cu(OH)2
/// reservoir into the dissolved copper pool. The sugar ligand is held as a
/// bounded classroom complexation rule: it does not claim a stability
/// constant, but it keeps the inventory consistent with the observed clear
/// green/blue solution and leaves the copper available to the reducing-sugar
/// endpoint on warming.
pub fn complex_alkaline_copper(vessel: &mut Vessel) -> Vec<Event> {
    if !complexation_applies(vessel) {
        return Vec::new();
    }
    let copper = phase_moles(vessel, "Cu(OH)2", Phase::Solid);
    if copper <= TRACE {
        return Vec::new();
    }
    vessel.withdraw_phase(&SpeciesId::new("Cu(OH)2"), Moles(copper), Phase::Solid);
    vessel.deposit(SpeciesId::new("Cu+2"), Moles(copper), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("OH-"), Moles(2.0 * copper), Phase::Aqueous);
    vec![Event::ReactionOccurred {
        vessel: vessel.id,
        equation: "Cu(OH)₂(s) + sugar ⇌ dissolved Cu(II)–sugar complex + 2 OH⁻".to_string(),
    }]
}

/// Post-aqueous rung for the sugar complexation step. It runs after the
/// aqueous readback, like adsorption, so the freshly formed dissolved Cu(II)
/// complex is not immediately reprecipitated by a stale aqueous pass.
#[derive(Debug, Default, Clone, Copy)]
pub struct SugarComplexEquilibrator;

impl crate::solve::Equilibrator for SugarComplexEquilibrator {
    fn name(&self) -> &'static str {
        "sugar-copper-complex"
    }

    fn route_kind(&self) -> crate::solve::SolverRouteKind {
        crate::solve::SolverRouteKind::Computed
    }

    fn applies(&self, vessel: &Vessel) -> bool {
        complexation_applies(vessel)
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, crate::solve::SolveError> {
        Ok(complex_alkaline_copper(vessel))
    }
}

/// Whether either test can fire in this vessel now.
pub fn fires(vessel: &Vessel) -> bool {
    if vessel.temperature.0 < ONSET_K || !has_water(vessel) || sugar_moles(vessel) <= TRACE {
        return false;
    }
    copper_extent(vessel) > TRACE || silver_extent(vessel) > TRACE
}

fn copper_extent(vessel: &Vessel) -> f64 {
    if !alkaline(vessel) {
        return 0.0;
    }
    let solid = phase_moles(vessel, "Cu(OH)2", Phase::Solid)
        + phase_moles(vessel, "CuO", Phase::Solid)
        + copper_hydroxy_solids(vessel)
            .iter()
            .map(|s| s.moles * s.copper)
            .sum::<f64>();
    let base_limit = if buffered_citrate_copper(vessel) && base_moles(vessel) <= TRACE {
        f64::INFINITY
    } else {
        base_moles(vessel) / 2.0
    };
    let aqueous = aqueous_copper_moles(vessel).min(2.0 * base_limit);
    sugar_moles(vessel).min((solid + aqueous) / 2.0)
}

fn silver_extent(vessel: &Vessel) -> f64 {
    let silver = phase_moles(vessel, "Ag+", Phase::Aqueous);
    let ammonia = dissolved(vessel, "NH3");
    sugar_moles(vessel).min(silver / 2.0).min(ammonia / 2.0)
}

fn boundary_note(vessel: &Vessel) -> Event {
    Event::not_modeled(
        vessel.id,
        NotModelledCause::ModelBoundary,
        Phrase::bare(
            "not-modeled.reducing-sugar-qualitative",
            "this reducing-sugar test is a qualitative curated route, not calibrated: the sugar is booked as oxidised to gluconic acid, held molecular rather than as gluconate, although the real product is a mixture; the onset is an editorial hot-water-bath threshold, and no rate, no reaction heat and no measured yield are claimed",
        ),
    )
}

/// Apply both tests to completion of the limiting reagent. Returns whether
/// anything reacted.
pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !fires(vessel) {
        return false;
    }
    let mut reacted = false;

    // Copper(II), solids first: hydroxide, then the oxide hot alkali makes
    // of it, then dissolved (e.g. citrate- or tartrate-held) Cu²⁺.
    let mut left = copper_extent(vessel);
    if left > TRACE {
        reacted = true;
        for (source, water_out, equation) in [
            (
                "Cu(OH)2",
                2.0,
                "C₆H₁₂O₆ + 2 Cu(OH)₂ → C₆H₁₂O₇ + Cu₂O↓ + 2 H₂O",
            ),
            ("CuO", 0.0, "C₆H₁₂O₆ + 2 CuO → C₆H₁₂O₇ + Cu₂O↓"),
        ] {
            let x = left.min(phase_moles(vessel, source, Phase::Solid) / 2.0);
            if x <= TRACE {
                continue;
            }
            let (mono, maltose, lactose) = withdraw_sugar_split(vessel, x);
            vessel.withdraw_phase(&SpeciesId::new(source), Moles(2.0 * x), Phase::Solid);
            deposit_oxidised(vessel, mono, maltose, lactose);
            vessel.deposit(SpeciesId::new("Cu2O"), Moles(x), Phase::Solid);
            if water_out > 0.0 {
                vessel.deposit(SpeciesId::new("water"), Moles(water_out * x), Phase::Liquid);
            }
            events.push(Event::ReactionOccurred {
                vessel: vessel.id,
                equation: equation.to_string(),
            });
            left -= x;
        }
        // Any remaining basic copper(II) solid in the Cu_a C_b H_h O_o
        // family (hydroxide/oxide/carbonate/hydroxycarbonate) is reduced by
        // the same formula-derived two-electron sugar oxidation, releasing
        // its carbonate as CO2 and its hydroxyl fraction as water.
        for solid in copper_hydroxy_solids(vessel) {
            let available = solid.moles * solid.copper / 2.0;
            let x = left.min(available);
            if x <= TRACE {
                continue;
            }
            let consumed = 2.0 * x / solid.copper;
            let (mono, maltose, lactose) = withdraw_sugar_split(vessel, x);
            vessel.withdraw_phase(
                &SpeciesId::new(solid.key.as_str()),
                Moles(consumed),
                Phase::Solid,
            );
            deposit_oxidised(vessel, mono, maltose, lactose);
            vessel.deposit(SpeciesId::new("Cu2O"), Moles(x), Phase::Solid);
            let co2 = consumed * solid.carbon;
            if co2 > TRACE {
                crate::gas_boundary::release(vessel, SpeciesId::new("CO2"), Moles(co2), events);
            }
            let water_out = consumed * solid.hydrogen / 2.0;
            if water_out > TRACE {
                vessel.deposit(SpeciesId::new("water"), Moles(water_out), Phase::Liquid);
            }
            let equation = if solid.key == "Cu2(OH)2CO3" {
                "Cu₂(OH)₂CO₃ + C₆H₁₂O₆ → C₆H₁₂O₇ + Cu₂O↓ + CO₂↑ + H₂O".to_string()
            } else {
                format!(
                    "basic copper(II) solid {} + C₆H₁₂O₆ → gluconic acid + Cu₂O↓ + CO₂↑ + H₂O",
                    solid.formula
                )
            };
            events.push(Event::ReactionOccurred {
                vessel: vessel.id,
                equation,
            });
            left -= x;
        }
        let buffered = buffered_citrate_copper(vessel);
        let base_limit = if buffered && base_moles(vessel) <= TRACE {
            f64::INFINITY
        } else {
            base_moles(vessel) / 4.0
        };
        let x = left.min(aqueous_copper_moles(vessel) / 2.0).min(base_limit);
        if x > TRACE {
            let (mono, maltose, lactose) = withdraw_sugar_split(vessel, x);
            withdraw_aqueous_copper(vessel, 2.0 * x);
            let mut missing_base = 4.0 * x;
            for key in [BASE_EQUIVALENTS, "OH-"] {
                if missing_base <= TRACE {
                    break;
                }
                for phase in [Phase::Aqueous, Phase::Liquid] {
                    missing_base -= vessel
                        .withdraw_phase(&SpeciesId::new(key), Moles(missing_base), phase)
                        .0;
                }
            }
            deposit_oxidised(vessel, mono, maltose, lactose);
            vessel.deposit(SpeciesId::new("Cu2O"), Moles(x), Phase::Solid);
            if missing_base > TRACE {
                // The buffered acidic form releases protons instead of
                // consuming hydroxide: S + 2 Cu2+ + 2 H2O -> P + Cu2O + 4 H+.
                vessel.deposit(SpeciesId::new("H+"), Moles(missing_base), Phase::Aqueous);
                let net_water = 2.0 * x - missing_base;
                if net_water >= 0.0 {
                    vessel.deposit(SpeciesId::new("water"), Moles(net_water), Phase::Liquid);
                } else {
                    vessel.withdraw_phase(
                        &SpeciesId::new("water"),
                        Moles(-net_water),
                        Phase::Liquid,
                    );
                }
                events.push(Event::ReactionOccurred {
                    vessel: vessel.id,
                    equation: "C₆H₁₂O₆ + 2 Cu²⁺ + 2 H₂O → C₆H₁₂O₇ + Cu₂O↓ + 4 H⁺".to_string(),
                });
            } else {
                vessel.deposit(SpeciesId::new("water"), Moles(2.0 * x), Phase::Liquid);
                events.push(Event::ReactionOccurred {
                    vessel: vessel.id,
                    equation: "C₆H₁₂O₆ + 2 Cu²⁺ + 4 OH⁻ → C₆H₁₂O₇ + Cu₂O↓ + 2 H₂O".to_string(),
                });
            }
        }
    }

    // Tollens: ammoniacal silver(I) to a silver mirror. The ammonia takes
    // the protons the oxidation releases.
    let x = silver_extent(vessel);
    if x > TRACE {
        reacted = true;
        let (mono, maltose, lactose) = withdraw_sugar_split(vessel, x);
        vessel.withdraw_phase(&SpeciesId::new("Ag+"), Moles(2.0 * x), Phase::Aqueous);
        let mut nh3 = 2.0 * x;
        for phase in [Phase::Aqueous, Phase::Liquid] {
            nh3 -= vessel
                .withdraw_phase(&SpeciesId::new("NH3"), Moles(nh3), phase)
                .0;
        }
        vessel.withdraw_phase(&SpeciesId::new("water"), Moles(x), Phase::Liquid);
        deposit_oxidised(vessel, mono, maltose, lactose);
        vessel.deposit(SpeciesId::new("Ag"), Moles(2.0 * x), Phase::Solid);
        vessel.deposit(SpeciesId::new("NH4+"), Moles(2.0 * x), Phase::Aqueous);
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: "C₆H₁₂O₆ + 2 Ag⁺ + 2 NH₃ + H₂O → C₆H₁₂O₇ + 2 Ag↓ + 2 NH₄⁺".to_string(),
        });
    }

    if reacted {
        events.push(boundary_note(vessel));
    }
    reacted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VesselId;

    fn hot(mut vessel: Vessel) -> Vessel {
        vessel.temperature = crate::units::Kelvin(363.15);
        vessel
    }

    fn fehling(sugar: &str) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "test tube");
        v.deposit(SpeciesId::new("water"), Moles(0.5), Phase::Liquid);
        v.deposit(SpeciesId::new(sugar), Moles(0.001), Phase::Aqueous);
        v.deposit(SpeciesId::new("Cu(OH)2"), Moles(0.0005), Phase::Solid);
        v.deposit(SpeciesId::new("Na+"), Moles(0.003), Phase::Aqueous);
        v.deposit(
            SpeciesId::new(BASE_EQUIVALENTS),
            Moles(0.002),
            Phase::Aqueous,
        );
        v.deposit(SpeciesId::new("SO4-2"), Moles(0.0005), Phase::Aqueous);
        hot(v)
    }

    #[test]
    fn glucose_and_fructose_reduce_copper_to_cuprous_oxide() {
        for sugar in ["glucose", "fructose"] {
            let mut v = fehling(sugar);
            let mut events = Vec::new();
            assert!(apply(&mut v, &mut events), "{sugar}");
            assert!((phase_moles(&v, "Cu2O", Phase::Solid) - 0.00025).abs() < 1e-12);
            assert!(phase_moles(&v, "Cu(OH)2", Phase::Solid) < 1e-12);
            assert!(events
                .iter()
                .any(|e| matches!(e, Event::NotYetModeled { .. })));
        }
    }

    #[test]
    fn sucrose_and_starch_are_negative_but_maltose_is_reducing() {
        for sugar in ["sucrose", "starch"] {
            let mut v = fehling("glucose");
            v.contents.retain(|p| p.species.0 != "glucose");
            v.deposit(SpeciesId::new(sugar), Moles(0.001), Phase::Aqueous);
            let mut events = Vec::new();
            assert!(!apply(&mut v, &mut events), "{sugar}");
            assert_eq!(phase_moles(&v, "Cu2O", Phase::Solid), 0.0);
        }
        let mut v = fehling("glucose");
        v.contents.retain(|p| p.species.0 != "glucose");
        v.deposit(SpeciesId::new("maltose"), Moles(0.0005), Phase::Aqueous);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events), "maltose must reduce Fehling");
        assert!(phase_moles(&v, MALTOBIONIC_ACID, Phase::Aqueous) > 0.0);
        assert!(phase_moles(&v, "Cu2O", Phase::Solid) > 0.0);
    }

    #[test]
    fn cold_or_acidic_copper_does_not_react() {
        let mut cold = fehling("glucose");
        cold.temperature = crate::units::Kelvin(298.15);
        assert!(!fires(&cold));
        let mut neutral = fehling("glucose");
        neutral.contents.retain(|p| p.species.0 != BASE_EQUIVALENTS);
        assert!(!fires(&neutral));
    }

    #[test]
    fn dissolved_copper_draws_base_and_conserves_charge() {
        let mut v = fehling("glucose");
        v.contents.retain(|p| p.species.0 != "Cu(OH)2");
        v.deposit(SpeciesId::new("Cu+2"), Moles(0.0005), Phase::Aqueous);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        assert!((phase_moles(&v, "Cu2O", Phase::Solid) - 0.00025).abs() < 1e-12);
        assert!((phase_moles(&v, BASE_EQUIVALENTS, Phase::Aqueous) - 0.001).abs() < 1e-12);
    }

    #[test]
    fn tollens_mirror_needs_ammonia_and_a_reducing_sugar() {
        let tollens = |sugar: &str, nh3: f64| {
            let mut v = Vessel::new(VesselId(0), "test tube");
            v.deposit(SpeciesId::new("water"), Moles(0.15), Phase::Liquid);
            v.deposit(SpeciesId::new("Ag+"), Moles(0.0003), Phase::Aqueous);
            v.deposit(SpeciesId::new("NO3-"), Moles(0.0003), Phase::Aqueous);
            if nh3 > 0.0 {
                v.deposit(SpeciesId::new("NH3"), Moles(nh3), Phase::Aqueous);
            }
            v.deposit(SpeciesId::new(sugar), Moles(0.0005), Phase::Aqueous);
            hot(v)
        };
        let mut v = tollens("glucose", 0.002);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        assert!((phase_moles(&v, "Ag", Phase::Solid) - 0.0003).abs() < 1e-12);
        assert!((phase_moles(&v, "NH4+", Phase::Aqueous) - 0.0003).abs() < 1e-12);
        assert!(!fires(&tollens("sucrose", 0.002)));
        assert!(!fires(&tollens("glucose", 0.0)));
    }

    #[test]
    fn carbonate_held_copper_reduces_to_cuprous_oxide() {
        // Malachite is the copper(II) reservoir left after carbonate addition
        // to a copper(II) solution; it must still enter the reducing-sugar
        // route rather than starving the test.
        let mut v = fehling("glucose");
        v.contents.retain(|p| p.species.0 != "Cu(OH)2");
        v.deposit(SpeciesId::new("Cu2(OH)2CO3"), Moles(0.00025), Phase::Solid);
        v.deposit(SpeciesId::new("Cu(CO3)2-2"), Moles(0.0005), Phase::Aqueous);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        assert!(phase_moles(&v, "Cu2(OH)2CO3", Phase::Solid) < 1e-12);
        assert!(aqueous_copper_moles(&v) < 1e-12);
        assert!((phase_moles(&v, "Cu2O", Phase::Solid) - 0.0005).abs() < 1e-12);
    }

    #[test]
    fn alkaline_sugar_moves_cuoh2_to_dissolved_copper_and_base() {
        let mut v = fehling("glucose");
        v.temperature = crate::units::Kelvin(298.15);
        let events = complex_alkaline_copper(&mut v);
        assert!(!events.is_empty());
        assert!(phase_moles(&v, "Cu(OH)2", Phase::Solid) < 1e-12);
        assert!((aqueous_copper_moles(&v) - 0.0005).abs() < 1e-12);
        assert!((phase_moles(&v, "OH-", Phase::Aqueous) - 0.001).abs() < 1e-12);
    }

    #[test]
    fn product_formula_balances_the_written_equations() {
        let data = species_data(GLUCONIC_ACID).unwrap();
        assert_eq!(data.formula, "C6H12O7");
        let glucose = crate::species::lookup_key("glucose").unwrap().molar_mass;
        let o = 15.999;
        assert!((data.molar_mass - (glucose + o)).abs() < 0.01);
    }
}
