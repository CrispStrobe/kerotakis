//! The pale solid of iron(II) with hexacyanoferrate(II).
//!
//! 2 Fe²⁺ + [Fe(CN)₆]⁴⁻ ⇌ Fe₂[Fe(CN)₆]↓, solved to its solubility product
//! after the solution has been solved, in both directions, so a very dilute
//! mixture stays clear and a diluted one gives solid back. Air then turns the
//! solid into Prussian blue through the rate row
//! `iron-two-ferrocyanide-air-oxidation`.
//!
//! What is thrown down from a potassium solution holds potassium as well
//! (K₂Fe[Fe(CN)₆]); only the simple salt is booked. Concentrations stand in
//! for activities.

use crate::ops::Event;
use crate::species::{Phase, SpeciesData, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

pub const KEY: &str = "iron_ii_ferrocyanide";
const IRON: &str = "Fe+2";
const IRON_THREE: &str = "Fe+3";
const FERROCYANIDE: &str = "Fe(CN)6-4";

/// log Ksp of Fe₂[Fe(CN)₆]. Estimate: no measured value was found. Its zinc,
/// copper, cadmium and lead counterparts M₂[Fe(CN)₆] lie between −15.7 and
/// −18.0 (zinc 2.1e-16, cadmium 4.2e-18 and lead 9.5e-19 in the solubility
/// table of D. Harvey, Analytical Chemistry 2.1, read as a search excerpt;
/// copper 1.3e-16 in this bench's own database slice). The most soluble of
/// them is taken.
pub const LOG_KSP: f64 = -15.7;

/// log Ksp of Fe₄[Fe(CN)₆]₃, the value of the solver's `Prussian_blue` phase
/// (3.3e-41, Dean's Analytical Chemistry Handbook, 2nd ed.).
const LOG_KSP_PRUSSIAN_BLUE: f64 = -40.48;

const TRACE: f64 = 1e-12;

fn held(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// Bring the solid and its two ions to the solubility product.
pub fn settle(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if held(vessel, "water", Phase::Liquid) <= TRACE {
        return false;
    }
    let traded = trade_for_iron_three(vessel, events);
    let iron = held(vessel, IRON, Phase::Aqueous);
    let anion = held(vessel, FERROCYANIDE, Phase::Aqueous);
    let solid = held(vessel, KEY, Phase::Solid);
    if solid <= TRACE && (iron <= TRACE || anion <= TRACE) {
        return traded;
    }
    let litres = vessel.solvent_volume().0;
    if litres <= 0.0 {
        return traded;
    }
    let ksp = 10f64.powf(LOG_KSP);
    let product = |x: f64| ((iron - 2.0 * x) / litres).powi(2) * (anion - x) / litres;
    // x mol of solid formed (negative: dissolved); the product falls with x.
    let (mut lo, mut hi) = (-solid, (iron / 2.0).min(anion));
    let x = if product(lo) <= ksp {
        lo
    } else {
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if product(mid) > ksp {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    };
    if x.abs() <= TRACE {
        return traded;
    }
    let (iron, anion, id) = (
        SpeciesId::new(IRON),
        SpeciesId::new(FERROCYANIDE),
        SpeciesId::new(KEY),
    );
    if x > 0.0 {
        vessel.withdraw_phase(&iron, Moles(2.0 * x), Phase::Aqueous);
        vessel.withdraw_phase(&anion, Moles(x), Phase::Aqueous);
        vessel.deposit(id.clone(), Moles(x), Phase::Solid);
        if x > crate::OBSERVABLE_MOLES {
            events.push(Event::Precipitated {
                vessel: vessel.id,
                species: id,
                moles: Moles(x),
                dry: false,
            });
        }
    } else {
        vessel.withdraw_phase(&id, Moles(-x), Phase::Solid);
        vessel.deposit(iron, Moles(-2.0 * x), Phase::Aqueous);
        vessel.deposit(anion, Moles(-x), Phase::Aqueous);
        if -x > crate::OBSERVABLE_MOLES {
            events.push(Event::Dissolved {
                vessel: vessel.id,
                species: id,
                moles: Moles(-x),
            });
        }
    }
    true
}

/// Iron(III) in the liquid takes the place of iron(II) in the solid,
/// 3 Fe₂[Fe(CN)₆] + 4 Fe³⁺ → Fe₄[Fe(CN)₆]₃ + 6 Fe²⁺, until the two
/// solubility products allow no more. The solver's own share of free Fe³⁺
/// among its hydroxo complexes is used and held fixed over the step. How far
/// this goes depends on the sixth and fourth powers of the ions and on the
/// estimated [`LOG_KSP`], so the extent is rough. Hexacyanoferrate(III) acts
/// on the solid only through the little iron(II) in solution.
fn trade_for_iron_three(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let solid = held(vessel, KEY, Phase::Solid);
    let ferric = held(vessel, IRON_THREE, Phase::Aqueous);
    let litres = vessel.solvent_volume().0;
    if solid <= TRACE || ferric <= TRACE || litres <= 0.0 {
        return false;
    }
    let free = vessel
        .solution
        .as_ref()
        .and_then(|s| s.species.iter().find(|sp| sp.name == IRON_THREE))
        .map_or(0.0, |sp| (sp.molality * litres / ferric).min(1.0));
    if free <= 0.0 {
        return false;
    }
    let ferrous = held(vessel, IRON, Phase::Aqueous);
    let log_k = 3.0 * LOG_KSP - LOG_KSP_PRUSSIAN_BLUE;
    // x mol of Prussian blue; the quotient rises with x.
    let runs = |x: f64| {
        let two = (ferrous + 6.0 * x) / litres;
        let three = free * (ferric - 4.0 * x) / litres;
        6.0 * two.log10() - 4.0 * three.log10() < log_k
    };
    let (mut lo, mut hi) = (0.0, (solid / 3.0).min(ferric / 4.0));
    if !runs(lo) {
        return false;
    }
    if runs(hi) {
        lo = hi;
    } else {
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if runs(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    if lo <= TRACE {
        return false;
    }
    vessel.withdraw_phase(&SpeciesId::new(KEY), Moles(3.0 * lo), Phase::Solid);
    vessel.withdraw_phase(&SpeciesId::new(IRON_THREE), Moles(4.0 * lo), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("Prussian_blue"), Moles(lo), Phase::Solid);
    vessel.deposit(SpeciesId::new(IRON), Moles(6.0 * lo), Phase::Aqueous);
    if lo > crate::OBSERVABLE_MOLES {
        events.push(Event::ReactionOccurred {
            vessel: vessel.id,
            equation: "3 Fe₂[Fe(CN)₆] + 4 Fe³⁺ → Fe₄[Fe(CN)₆]₃ + 6 Fe²⁺".to_string(),
        });
    }
    true
}

pub static SPECIES: &[SpeciesData] = &[SpeciesData {
    key: KEY,
    name: "iron(II) hexacyanoferrate(II)",
    formula: "Fe2[Fe(CN)6]",
    inchikey: "",
    molar_mass: 323.642,
    // Not priced, like Prussian blue: no reviewed heat capacity was found.
    heat_capacity: 0.0,
    heat_capacity_polys: &[],
    density: 1.8,
    standard_phase: Phase::Solid,
    appearance: Some("white"),
    flame_colour: None,
    colour: None,
    spectrum: None,
    dissolution_enthalpy_kj: None,
    dissolves_without_speciation: false,
    aqueous_solubility_g_per_100_ml: None,
    aqueous_solubility_g_per_100_ml_at_100c: None,
    forms_only_above_k: None,
    magnetic: false,
    transitions: None,
    electrical_resistivity: None,
    provenance: "iron(II) hexacyanoferrate(II), Fe2[Fe(CN)6], the pale precipitate that air turns to Prussian blue; molar mass from CIAAW 2021 atomic weights; density taken equal to this registry's Prussian blue (ESTIMATE); no heat capacity claimed; solubility product estimated from its zinc, copper, cadmium and lead counterparts",
}];

pub(crate) fn species_data(key: &str) -> Option<&'static SpeciesData> {
    SPECIES.iter().find(|species| species.key == key)
}
