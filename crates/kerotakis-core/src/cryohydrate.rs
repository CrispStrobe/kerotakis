//! The lowest temperature of a salt solution: where ice and the salt
//! crystallise together.
//!
//! Cooling a solution freezes out ice and concentrates the rest, until the
//! salt is saturated as well. From there on both solids form side by side and
//! the temperature stands still until no liquid is left. A salt that cools the
//! water while it dissolves stops there too: a cold pack makes some ice and
//! leaves some salt.
//!
//! Each salt has its own point, so the points are data. Salts without a row
//! keep the general boundary of the freezing model, and so does a salt whose
//! heat of solution nothing here prices.

use crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
use crate::phase_route::Solute;
use crate::species::{Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::Vessel;

/// Where one solute and ice are both in equilibrium with the solution.
#[derive(Debug, Clone, Copy)]
pub struct Cryohydrate {
    /// The crystal that forms beside the ice; a hydrate takes its water along.
    pub salt: &'static str,
    pub kelvin: f64,
    /// Dry solute in the liquid there, mol per kg of water.
    pub molality: f64,
    pub source: &'static str,
}

const MARION: &str = "Linke 1965, in G. M. Marion et al., Icarus 2012, 220, 932";
const SEIDELL: &str = "A. Seidell, Solubilities, 2nd ed., New York 1919";
const ICT: &str = "International Critical Tables, vol. IV, New York 1928, pp. 254-263";

const DEF: &str = "diesel exhaust fluid, ISO 22241 strength, as its makers state it";

const fn row(salt: &'static str, kelvin: f64, molality: f64, source: &'static str) -> Cryohydrate {
    Cryohydrate {
        salt,
        kelvin,
        molality,
        source,
    }
}

/// The International Critical Tables print the strength at the lowest point
/// and the lowering for each mol/kg of it.
const fn ict(salt: &'static str, molality: f64, lowering_per_molal: f64) -> Cryohydrate {
    row(salt, 273.15 - molality * lowering_per_molal, molality, ICT)
}

const WORKED_OUT: &str = "where the solubility, run on below 0 C, meets the freezing point by \
     Debye and Hueckel's law";

/// For salts that dissolve so little that the law still holds where ice and
/// crystals meet, and that nobody seems to have measured there. The same sum
/// gives back the measured points of such salts; a test does both.
const fn worked_out(salt: &'static str, molality: f64, lowering: f64) -> Cryohydrate {
    row(salt, 273.15 - lowering, molality, WORKED_OUT)
}

pub const CRYOHYDRATES: &[Cryohydrate] = &[
    row("NH4Cl", 257.79, 4.58, MARION),
    row("NH4NO3", 256.35, 9.20, MARION),
    row("(NH4)2SO4", 254.15, 5.00, MARION),
    // -11 C, 24.6 g per 100 g of water, read to the degree.
    row("KCl", 262.15, 3.300, SEIDELL),
    // Jones 1908: -2.8 C, 11.62 g per 100 g of water.
    row("KNO3", 270.35, 1.149, SEIDELL),
    // -11.35 C, 54.54 g per 100 g of water.
    row("K2CrO4", 261.80, 2.809, SEIDELL),
    // Smith and Eastlack 1916, p. 40: 47.3 g per 100 g of water.
    row("NH4Br", 256.15, 4.829, SEIDELL),
    // P. 373: 11.2 g in 100 g of the solution.
    row("LiOH", 255.15, 5.267, SEIDELL),
    // Parravano and Fornaini 1907, p. 672: 9.34 g in 100 g of the solution.
    row("Na2S·9H2O", 263.15, 1.320, SEIDELL),
    // Koppel and Cahn 1908, p. 551: 19.43 g in 100 g of the solution.
    row("K2C2O4·H2O", 267.27, 1.451, SEIDELL),
    worked_out("Ag2SO4", 0.019, 0.09),
    worked_out("KClO4", 0.052, 0.18),
    worked_out("Na3PO4·12H2O", 0.091, 0.43),
    worked_out("KIO3", 0.216, 0.72),
    worked_out("(NH4)2C2O4·H2O", 0.174, 0.74),
    worked_out("KClO3", 0.261, 0.87),
    worked_out("Na2C2O4", 0.208, 0.88),
    worked_out("Li2CO3", 0.209, 0.89),
    ict("NH4SCN", 9.38, 2.69),
    ict("Pb(NO3)2", 1.061, 2.4),
    ict("Pb(CH3COO)2·3H2O", 0.674, 2.08),
    ict("ZnSO4·7H2O", 2.314, 2.83),
    ict("Zn(NO3)2·6H2O", 3.43, 8.45),
    ict("chalcanthite", 0.846, 1.692),
    ict("Cu(NO3)2·3H2O", 3.0, 8.0),
    ict("AgNO3", 5.24, 1.393),
    ict("FeSO4·7H2O", 0.983, 1.856),
    ict("CoCl2·6H2O", 2.43, 9.26),
    ict("cobalt_nitrate_hexahydrate", 3.57, 7.29),
    ict("NiSO4·6H2O", 1.676, 2.48),
    ict("Ni(NO3)2·6H2O", 3.46, 7.8),
    ict("Al2(SO4)3·18H2O", 0.878, 4.56),
    ict("H3BO3", 0.376, 2.02),
    ict("MgCl2·12H2O", 2.94, 11.4),
    ict("MgSO4·11H2O", 1.636, 2.38),
    ict("Mg(NO3)2·6H2O", 3.57, 8.1),
    ict("CaCl2·6H2O", 4.325, 11.79),
    ict("Ca(NO3)2·4H2O", 4.578, 6.27),
    ict("Sr(OH)2·8H2O", 0.0371, 2.7),
    ict("SrCl2·6H2O", 2.24, 8.35),
    ict("Sr(NO3)2", 1.533, 3.78),
    ict("Ba(OH)2·8H2O", 0.098, 5.1),
    ict("BaCl2·2H2O", 1.346, 5.57),
    ict("Ba(NO3)2", 0.214, 3.74),
    ict("NaCl·2H2O", 5.2, 4.061),
    ict("NaBr", 6.56, 4.27),
    ict("NaI", 4.27, 7.4),
    ict("Na2SO3", 0.992, 3.54),
    ict("Na2SO4·10H2O", 0.282, 3.89),
    ict("Na2S2O3·5H2O", 2.71, 4.05),
    ict("NaNO2", 9.54, 1.62),
    ict("NaNO3", 7.35, 2.375),
    ict("Na2HPO4·12H2O", 0.104, 4.53),
    ict("Na2CO3·10H2O", 0.595, 3.53),
    ict("NaCH3COO·3H2O", 3.7, 4.86),
    ict("KBr", 3.836, 3.285),
    ict("KI", 6.58, 3.5),
    ict("K2SO4", 0.402, 3.79),
    ict("KNO2", 29.92, 1.056),
    ict("K2CO3·1.5H2O", 4.74, 7.7),
    ict("KSCN", 10.4, 3.0),
    ict("KMnO4", 0.19, 3.05),
    ict("K4Fe(CN)6", 0.363, 4.52),
    ict("K2Cr2O7", 0.153, 4.12),
    ict("citric_acid", 4.7, 2.6),
    // The tables end before the crystals come; their course is run on to where
    // it meets the solubility, which is run on below 0 C as it was going.
    ict("sucrose", 4.80, 2.86),
    ict("glucose", 2.54, 2.00),
    ict("tartaric_acid", 6.53, 2.52),
    ict("NaHCO3", 0.79, 2.95),
    ict("KHCO3", 2.02, 2.68),
    // 32.5 % by weight, the mixture sold for diesel exhausts because it is the
    // last to freeze: 12 F.
    row("urea", 262.04, 8.02, DEF),
];

/// Share of something else beside the solute that is not counted.
const FOREIGN: f64 = 0.02;

fn water(vessel: &Vessel, phase: Phase) -> f64 {
    amount(vessel, "water", phase)
}

fn amount(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn priced(row: &Cryohydrate) -> bool {
    crate::crystallisation::dissolution_enthalpy_kj(row.salt).is_some()
}

/// Waters one mole of the crystal takes out of the solution. Less than it
/// binds where the ions had taken some up themselves, and then negative for a
/// dry salt: C2O4-2 is booked as oxalic acid and two OH-.
fn waters(row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> f64 {
    let taken = if is_booked_otherwise(ions) {
        table(row).map_or(0.0, |known| known.takes_up_water)
    } else {
        0.0
    };
    crate::solubility::crystal_water(row.salt) - taken - hydrolysis(row, ions).0
}

/// Salt per mole of the water in the vessel at the lowest point. The measured
/// strength counts the water that the ions took up.
fn ratio(row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> f64 {
    let measured = row.molality * WATER_MOLAR_MASS_KG_PER_MOL;
    let taken = crate::solubility::crystal_water(row.salt) - waters(row, ions);
    measured / (1.0 - measured * taken)
}

/// What the solubilities know of this salt.
fn table(row: &Cryohydrate) -> Option<&'static crate::solubility::Row> {
    crate::solubility::rows()
        .iter()
        .find(|known| known.is_a_form(row.salt))
}

fn is_booked_otherwise(ions: &[(SpeciesId, f64)]) -> bool {
    let base = |(ion, _): &(SpeciesId, f64)| ion.0 == crate::species::BASE_EQUIVALENTS;
    ions.iter().any(base)
}

/// Anions of a formula unit that stand in the solution as their acid beside
/// hydroxide, S-2 + H2O = HS- + OH-, and the heat that takes, J.
fn hydrolysis(row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> (f64, f64) {
    let known = table(row).map_or(&[][..], |known| &known.ions[..]);
    let split = known.iter().filter_map(|(ion, count)| {
        let acid = crate::solubility::conjugate_acid(ion)?;
        let there = ions.iter().any(|(there, _)| there.0 == acid);
        there.then(|| (*count, count * splitting_j(ion, acid).unwrap_or(0.0)))
    });
    split.fold((0.0, 0.0), |sum, each| (sum.0 + each.0, sum.1 + each.1))
}

/// Heat of taking a proton from water, J per mole of the anion.
fn splitting_j(ion: &str, acid: &str) -> Option<f64> {
    let made = [(acid, 1.0), ("OH-", 1.0), (ion, -1.0)];
    crate::crystallisation::solution_enthalpy_kj(&made, -1.0).map(|kj| 1000.0 * kj)
}

/// Heat of a mole of the crystal going into solution at 25 C as `ions`, J.
fn dissolving_j(row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> Option<f64> {
    let whole = crate::crystallisation::dissolution_enthalpy_kj(row.salt)?;
    Some(1000.0 * whole + hydrolysis(row, ions).1)
}

/// A formula without its crystal water.
fn dry(salt: &str) -> Option<&'static str> {
    let formula = crate::species::lookup_key(salt)?.formula;
    Some(formula.split_once('·').map_or(formula, |(dry, _)| dry))
}

/// The two ions a salt comes apart into, with the number of each in a formula
/// unit: carbonate as carbonate, whatever the water then makes of it.
pub fn ions_of_salt(salt: &str) -> Option<Vec<(SpeciesId, f64)>> {
    dry(salt).and_then(Solute::dissociated)
}

/// What the crystals of a row go into solution as: ions, or the molecule.
fn ions_of(row: &Cryohydrate) -> Vec<(SpeciesId, f64)> {
    let booked = || table(row).map(|known| as_booked(known, None));
    booked()
        .filter(|ions| is_booked_otherwise(ions))
        .or_else(|| ions_of_salt(row.salt))
        .or_else(booked)
        .unwrap_or_else(|| vec![(SpeciesId::new(row.salt), 1.0)])
}

/// The ions of a salt as the inventory keeps them: hydroxide as base, and an
/// anion that `vessel` holds only as its acid as that and base.
fn as_booked(known: &crate::solubility::Row, vessel: Option<&Vessel>) -> Vec<(SpeciesId, f64)> {
    let mut ions: Vec<(SpeciesId, f64)> = Vec::new();
    let mut add = |key: &str, count: f64| match ions.iter_mut().find(|(ion, _)| ion.0 == key) {
        Some((_, there)) => *there += count,
        None => ions.push((SpeciesId::new(key), count)),
    };
    for (ion, count) in &known.ions {
        let held = |key: &str| vessel.map_or(0.0, |v| amount(v, key, Phase::Aqueous));
        let acid = crate::solubility::conjugate_acid(ion);
        match acid.filter(|acid| held(acid) > held(ion)) {
            _ if ion == "OH-" => add(crate::species::BASE_EQUIVALENTS, *count),
            Some(acid) => {
                add(acid, *count);
                add(crate::species::BASE_EQUIVALENTS, *count);
            }
            None => add(ion, *count),
        }
    }
    ions
}

/// The solute as its row of solubilities has it: a salt of three ions, an acid
/// taken apart, or an anion kept as its acid and base.
fn as_the_table_has_it(vessel: &Vessel, row: &Cryohydrate) -> Option<Solute> {
    let ions = as_booked(table(row)?, Some(vessel));
    let held = |key: &str| amount(vessel, key, Phase::Aqueous);
    let units = ions
        .iter()
        .map(|(ion, count)| held(&ion.0) / count)
        .fold(f64::INFINITY, f64::min);
    let dissolved: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum();
    let own: f64 = ions.iter().map(|(_, count)| count * units).sum();
    (units.is_finite() && units > 0.0 && dissolved - own <= FOREIGN * own)
        .then_some(Solute { units, ions })
}

/// What the solution holds of a row's solute, if it holds nothing else: the
/// ions of a salt, or the molecule itself.
fn solute(vessel: &Vessel, row: &Cryohydrate) -> Option<Solute> {
    let salt = dry(row.salt)?;
    Solute::of_formula(vessel, salt, 0.0)
        .or_else(|| {
            // Undivided where no engine takes it apart; a hydrate then dissolves
            // as its salt.
            let whole = |key: &&str| amount(vessel, key, Phase::Aqueous) > 0.0;
            let key = [row.salt, salt].into_iter().find(whole)?;
            let units = amount(vessel, key, Phase::Aqueous);
            let dissolved: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Aqueous)
                .map(|p| p.moles.0)
                .sum();
            (dissolved - units <= FOREIGN * units).then(|| Solute {
                units,
                ions: vec![(SpeciesId::new(key), 1.0)],
            })
        })
        .or_else(|| as_the_table_has_it(vessel, row))
}

/// The row of the only solute in this solution, and what it holds of it.
fn of(vessel: &Vessel) -> Option<(&'static Cryohydrate, Solute)> {
    CRYOHYDRATES.iter().find_map(|row| {
        let solute = solute(vessel, row)?;
        (solute.units > 0.0 && priced(row)).then_some((row, solute))
    })
}

/// The row of a salt mixed with nothing but ice.
fn frozen(vessel: &Vessel) -> Option<&'static Cryohydrate> {
    let row = CRYOHYDRATES
        .iter()
        .find(|row| amount(vessel, row.salt, Phase::Solid) > 0.0 && priced(row))?;
    let foreign: f64 = vessel
        .contents
        .iter()
        .filter(|p| {
            !(p.phase == Phase::Solid && (p.species.0 == "water" || p.species.0 == row.salt))
        })
        .map(|p| p.moles.0)
        .sum();
    (foreign <= 1e-5 * amount(vessel, row.salt, Phase::Solid)).then_some(row)
}

/// Whether this is a solution of one salt that has frozen altogether.
pub fn is_frozen_solid(vessel: &Vessel) -> bool {
    water(vessel, Phase::Solid) > 0.0 && frozen(vessel).is_some()
}

/// The temperature this solution cannot go below while any of it is liquid.
pub fn floor_k(vessel: &Vessel) -> Option<f64> {
    if water(vessel, Phase::Liquid) <= 0.0 {
        return None;
    }
    of(vessel).map(|(row, _)| row.kelvin)
}

/// What the freezing of this solution goes by: the activity of its water with
/// `particles` of them per kilogram, as a speciation or Raoult's law has it,
/// led to what is measured. That is a whole freezing curve or the lowest point
/// alone, or neither. Returns the particle molality the activity then goes
/// with.
pub fn guide(
    vessel: &Vessel,
    activity: crate::states::SolventActivity,
    particles: f64,
) -> (crate::states::SolventActivity, f64) {
    let liquid = water(vessel, Phase::Liquid) * WATER_MOLAR_MASS_KG_PER_MOL;
    if liquid <= 0.0 {
        return (activity, particles);
    }
    let lowest = of(vessel);
    let (activity, particles) = if let Some((curve, molality)) = crate::freezing_curve::of(vessel) {
        (crate::states::SolventActivity::along(curve), molality)
    } else {
        let mingled = crate::freezing_curve::mingled(vessel);
        // Dissolved, but no speciation has counted it: each ion is one.
        let uncounted = lowest.as_ref().filter(|_| particles <= 0.0);
        let more = uncounted.map_or(0.0, |(row, solute)| {
            solute.units * ions_of(row).iter().map(|(_, n)| n).sum::<f64>() / liquid
        }) + mingled;
        (activity.with_unspeciated(particles, more), particles + more)
    };
    let activity = lowest.map_or(activity, |(row, solute)| {
        let there = ratio(row, &solute.ions) / WATER_MOLAR_MASS_KG_PER_MOL;
        let more = there * liquid / solute.units;
        activity.freezing_down_to(particles, more, row.kelvin)
    });
    (activity, particles)
}

/// The salt that stands beside ice and solution at their common point, to
/// within `kelvin`. There the measured point answers: a solubility and a
/// freezing point calculated apart from each other would each move it their
/// own way.
fn standing(vessel: &Vessel, kelvin: f64) -> Option<&'static str> {
    let liquid = water(vessel, Phase::Liquid);
    if liquid <= 0.0 {
        return None;
    }
    let (row, solute) = of(vessel)?;
    let molality = solute.units / (liquid * WATER_MOLAR_MASS_KG_PER_MOL);
    let there = ratio(row, &solute.ions) / WATER_MOLAR_MASS_KG_PER_MOL;
    let saturated = water(vessel, Phase::Solid) > 0.0 || molality > 0.999 * there;
    let there = saturated && (vessel.temperature.0 - row.kelvin).abs() < kelvin;
    (there && amount(vessel, row.salt, Phase::Solid) > 0.0).then_some(row.salt)
}

/// Whether ice, salt and solution are at rest.
pub fn settled(vessel: &Vessel) -> bool {
    standing(vessel, 1e-4).is_some()
}

/// Whether solid salt beside this solution stays solid while the solution is
/// speciated. A heat within that step moves the temperature, the less liquid
/// there is the more; where there is ice, the ice answers it, not the salt
/// alone.
pub fn holds_solid(vessel: &Vessel, salt: &str) -> bool {
    let answers = if water(vessel, Phase::Solid) > 0.0 {
        f64::INFINITY
    } else {
        0.05
    };
    standing(vessel, answers) == Some(salt)
}

/// What froze or crystallised; negative what melted or dissolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settled {
    pub salt: &'static str,
    pub floor_k: f64,
    pub ice_mol: f64,
    pub salt_mol: f64,
}

/// Heat one mole of the salt gives back when it crystallises at the lowest
/// point, J: its heat of solution at 25 C and what solid and solute, with the
/// water the crystal binds, differ by in warming from there.
fn heat_of_crystal(row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> Option<f64> {
    let warming = |key: &SpeciesId, phase| {
        crate::species::lookup(key).map_or(0.0, |data| {
            crate::states::enthalpy_between(data, phase, row.kelvin, Kelvin::STANDARD.0)
        })
    };
    let solute: f64 = ions
        .iter()
        .map(|(ion, count)| count * warming(ion, Phase::Aqueous))
        .sum::<f64>()
        + waters(row, ions) * warming(&SpeciesId::new("water"), Phase::Liquid);
    let dissolving = dissolving_j(row, ions)?;
    Some(dissolving + warming(&SpeciesId::new(row.salt), Phase::Solid) - solute)
}

/// What the last liquid holds of the salt in another form goes into the
/// crystals too: an acid's ion with the hydrogen it took from the water, and
/// the carbonate and carbon dioxide that hydrogencarbonate turns into. Returns
/// the heat this gives back, J.
fn gather_the_rest(
    vessel: &mut Vessel,
    row: &Cryohydrate,
    solute: &Solute,
    crystal: f64,
    fusion: f64,
) -> f64 {
    let [(metal, metals), (anion, anions)] = &solute.ions[..] else {
        return 0.0;
    };
    if water(vessel, Phase::Liquid) > 0.0 {
        return 0.0;
    }
    let formula =
        |key: &str| crate::stoich::parse_formula(crate::species::lookup_key(key)?.formula).ok();
    let Some(bare) = formula(&anion.0) else {
        return 0.0;
    };
    let mut protonated = bare.counts.clone();
    *protonated.entry("H".to_string()).or_default() += 1.0;
    let with_hydrogen = vessel.contents.iter().find(|p| {
        p.phase == Phase::Aqueous
            && formula(&p.species.0)
                .is_some_and(|f| f.counts == protonated && f.charge == bare.charge + 1.0)
    });
    // Two forms, the anions and the water one of each makes. OH- is booked as
    // base.
    let (one, other, made, wet) = if anion.0 == "HCO3-" {
        ("CO2(aq)".to_string(), "CO3-2", 2.0, -1.0)
    } else if let Some(acid) = with_hydrogen {
        (acid.species.0.clone(), "OH-", 1.0, 1.0)
    } else {
        return 0.0;
    };
    let booked = if other == "OH-" {
        crate::species::BASE_EQUIVALENTS
    } else {
        other
    };
    let kj = |key: &str, phase| crate::formation::enthalpy_kj(key, phase);
    let (Some(a), Some(b), Some(ion), Some(w)) = (
        kj(&one, Phase::Aqueous),
        kj(other, Phase::Aqueous),
        kj(&anion.0, Phase::Aqueous),
        kj("water", Phase::Liquid),
    ) else {
        return 0.0;
    };
    let units = made / anions;
    let moles = amount(vessel, &one, Phase::Aqueous)
        .min(amount(vessel, booked, Phase::Aqueous))
        .min(amount(vessel, &metal.0, Phase::Aqueous) / (units * metals));
    // Water made, less what the crystals bind.
    let ice = wet - units * waters(row, &solute.ions);
    if moles <= 0.0 || -ice * moles > water(vessel, Phase::Solid) {
        return 0.0;
    }
    for (key, each) in [(&one[..], 1.0), (booked, 1.0), (&metal.0, units * metals)] {
        vessel.withdraw_phase(&SpeciesId::new(key), Moles(each * moles), Phase::Aqueous);
    }
    let solvent = SpeciesId::new("water");
    if ice < 0.0 {
        vessel.withdraw_phase(&solvent, Moles(-ice * moles), Phase::Solid);
    } else {
        vessel.deposit(solvent, Moles(ice * moles), Phase::Solid);
    }
    vessel.deposit(SpeciesId::new(row.salt), Moles(units * moles), Phase::Solid);
    moles * (1000.0 * (a + b - made * ion - wet * w) + units * crystal + ice * fusion)
}

/// What the last liquid leaves of the ions of the table goes into the crystals
/// as well: an anion that water had left whole beside its acid and base, S-2
/// beside HS- and OH-, or had made two of, Cr2O7-2 + H2O = 2 HCrO4-. Returns
/// the heat this gives back, J.
fn gather_the_whole(vessel: &mut Vessel, row: &Cryohydrate, fusion: f64) -> f64 {
    let heat = crate::crystallisation::dissolution_enthalpy_kj(row.salt);
    let (Some(known), Some(heat)) = (table(row), heat) else {
        return 0.0;
    };
    if water(vessel, Phase::Liquid) > 0.0 {
        return 0.0;
    }
    let solvent = SpeciesId::new("water");
    let mut released = 0.0;
    for (ion, _) in &known.ions {
        let Some(half) = crate::solubility::half_with_water(ion) else {
            continue;
        };
        let pairs = amount(vessel, half, Phase::Aqueous) / 2.0;
        let made = [(ion.as_str(), 1.0), (half, -2.0)];
        let joining = crate::crystallisation::solution_enthalpy_kj(&made, 1.0);
        if let Some(joining) = joining.filter(|_| pairs > 0.0) {
            vessel.withdraw_phase(&SpeciesId::new(half), Moles(2.0 * pairs), Phase::Aqueous);
            vessel.deposit(SpeciesId::new(ion), Moles(pairs), Phase::Aqueous);
            vessel.deposit(solvent.clone(), Moles(pairs), Phase::Solid);
            released += pairs * (fusion - 1000.0 * joining);
        }
    }
    let units = known
        .ions
        .iter()
        .map(|(ion, count)| amount(vessel, ion, Phase::Aqueous) / count)
        .fold(f64::INFINITY, f64::min);
    let ice = units * crate::solubility::crystal_water(row.salt);
    if units > 0.0 && ice <= water(vessel, Phase::Solid) {
        for (ion, count) in &known.ions {
            vessel.withdraw_phase(&SpeciesId::new(ion), Moles(units * count), Phase::Aqueous);
        }
        vessel.withdraw_phase(&solvent, Moles(ice), Phase::Solid);
        vessel.deposit(SpeciesId::new(row.salt), Moles(units), Phase::Solid);
        released += 1000.0 * units * heat - ice * fusion;
    }
    released
}

/// Moles that freeze or crystallise, and whether something was used up on the
/// way, so that the temperature moves on past the point.
struct Extent {
    ice: f64,
    salt: f64,
    used_up: bool,
}

/// Bring a solution of one salt back to its lowest point: from below, paid for
/// by the ice and the salt that crystallise; from above, where there is still
/// ice beside solid salt, by both going into solution. `freezes_at` gives the
/// freezing point after so many moles of ice; where that is above the lowest
/// point there is no salt to come and ordinary freezing answers.
pub fn settle(vessel: &mut Vessel, freezes_at: impl Fn(f64) -> f64) -> Option<Settled> {
    let liquid = water(vessel, Phase::Liquid);
    let (row, solute) = if liquid > 0.0 {
        of(vessel)?
    } else {
        let row = frozen(vessel)?;
        (
            row,
            Solute {
                units: 0.0,
                ions: ions_of(row),
            },
        )
    };
    let fusion = crate::water_fusion::enthalpy_down_to(row.kelvin, row.kelvin)?;
    let crystal = heat_of_crystal(row, &solute.ions)?;
    // Heats at 25 C, the zero of what warming a vessel takes.
    let standard = Kelvin::STANDARD.0;
    let warmed = |v: &Vessel| v.energy_between(standard, v.temperature.0) + v.excess_enthalpy_j;
    let warming = |phase| {
        crate::species::lookup_key("water").map_or(0.0, |data| {
            crate::states::enthalpy_between(data, phase, row.kelvin, standard)
        })
    };
    let melting = fusion + warming(Phase::Liquid) - warming(Phase::Solid);
    let dissolving = dissolving_j(row, &solute.ions)?;

    // What crystallising has to give back; negative: what there is to spend.
    let mut owed = vessel.energy_between(vessel.temperature.0, row.kelvin);
    let before = warmed(vessel);
    let accuracy = 1e-9 * owed.abs();
    // The heat of a crystal is that of its ions in much water. A strong
    // solution takes a little less to warm, and the balance is with that one.
    const ROUNDS: usize = 12;
    let mut done = None;
    let mut previous: Option<(f64, f64)> = None;
    for _ in 0..ROUNDS {
        let extent = extent(vessel, row, &solute, [fusion, crystal], owed, &freezes_at)?;
        let mut trial = vessel.clone();
        let gathered = crystallise(&mut trial, row, &solute, &extent, [melting, dissolving]);
        trial.temperature = Kelvin(row.kelvin);
        // What a strong solution holds back goes off with the salt.
        if let Some(heat) = crate::hmix::settled_heat(&trial) {
            trial.set_solution_heat(heat);
        }
        let released = extent.ice * melting + extent.salt * dissolving + gathered;
        let too_much = before + released - warmed(&trial);
        let used_up = extent.used_up;
        let together = extent.ice > 0.0 && extent.salt > 0.0;
        done = Some((trial, extent, too_much));
        if used_up || too_much.abs() <= accuracy {
            break;
        }
        // While ice and crystals grow together the remaining solution
        // has fixed strength. Its share of the heat changes with its
        // amount. Use two such trials to estimate the slope instead of
        // assuming each extra joule of latent heat closes a joule of gap.
        // Fall back to the original correction if the slope is ill
        // conditioned or would change the step by more than a factor of two.
        let slope = previous
            .filter(|_| together)
            .map(|(x, y)| (too_much - y) / (owed - x))
            .filter(|s| (0.5..=2.0).contains(s))
            .unwrap_or(1.0);
        previous = together.then_some((owed, too_much));
        owed -= too_much / slope;
    }
    let (mut trial, extent, rest) = done?;
    // One of them was used up; the rest of the heat goes past the point.
    if extent.used_up {
        trial.temperature = Kelvin(trial.temperature_after_from(row.kelvin, rest).max(0.0));
    }
    *vessel = trial;
    Some(Settled {
        salt: row.salt,
        floor_k: row.kelvin,
        ice_mol: extent.ice,
        salt_mol: extent.salt,
    })
}

/// How much ice and salt it takes to give back `owed`, with the heats of ice
/// and of the crystals at the lowest point.
fn extent(
    vessel: &Vessel,
    row: &Cryohydrate,
    solute: &Solute,
    [fusion, crystal]: [f64; 2],
    owed: f64,
    freezes_at: &impl Fn(f64) -> f64,
) -> Option<Extent> {
    let liquid = water(vessel, Phase::Liquid);
    let ice_there = water(vessel, Phase::Solid);
    let salt_there = amount(vessel, row.salt, Phase::Solid);
    // Salt per mole of water in the last liquid, and per mole of ice that
    // forms beside the crystals.
    let ratio = ratio(row, &solute.ions);
    let binds = waters(row, &solute.ions);
    let free = 1.0 - ratio * binds;
    if free <= 0.0 {
        return None;
    }
    let beside = ratio / free;
    // What a mole of ice and the crystals beside it give back together.
    let both = fusion + beside * crystal;
    if !(owed != 0.0 && fusion > 0.0 && both > 0.0) {
        return None;
    }
    let (ice, salt) = if owed < 0.0 {
        let melts = (-owed / both).min(ice_there).min(salt_there / beside);
        if melts <= 0.0 {
            return None;
        }
        (-melts, -beside * melts)
    } else {
        if liquid <= 0.0 {
            return None;
        }
        // salt - x = ratio * (liquid - ice - binds * x), and
        // ice * fusion + x * crystal = owed.
        let surplus = (solute.units - ratio * liquid) / free;
        let ice_first = (-surplus / beside).max(0.0);
        if owed <= ice_first * fusion {
            let ice = owed / fusion;
            if freezes_at(ice) > row.kelvin {
                return None;
            }
            (ice, 0.0)
        } else if owed <= surplus.max(0.0) * crystal {
            (0.0, owed / crystal)
        } else {
            let ice = (owed - surplus * crystal) / both;
            (ice, surplus + beside * ice)
        }
    };
    // No more crystals than there is salt, and water to go into them.
    let salt = salt.clamp(-salt_there, solute.units);
    let salt = if binds > 0.0 {
        salt.min(liquid / binds)
    } else {
        salt
    };
    let ice = ice.min(liquid - binds * salt.max(0.0));
    // The last drop: no rounding is left liquid.
    let last = |amount: f64, of: f64| {
        if (of - amount).abs() < 1e-9 * of {
            of
        } else {
            amount
        }
    };
    let salt = if ice > 0.0 {
        last(salt, solute.units)
    } else {
        salt
    };
    let ice = last(ice, liquid - binds * salt.max(0.0));
    let left = owed - ice * fusion - salt * crystal;
    Some(Extent {
        ice,
        salt,
        used_up: left.abs() > 1e-9 * owed.abs(),
    })
}

/// Water into the crystals, or back out of them.
fn take_water(vessel: &mut Vessel, moles: f64) {
    let solvent = SpeciesId::new("water");
    if moles > 0.0 {
        vessel.withdraw_phase(&solvent, Moles(moles), Phase::Liquid);
    } else if moles < 0.0 {
        vessel.deposit(solvent, Moles(-moles), Phase::Liquid);
    }
}

/// The speciation of a solution of one salt holds for each mole of it: what was
/// read as free hydroxide or acid, and the heat bound in its ions, goes and
/// comes with the salt. Where nothing was dissolved yet, the base of the
/// crystals is all free. Returns the bound heat that is set free, J.
fn keep_the_readings(vessel: &mut Vessel, base_before: f64, units: f64, before: f64) -> f64 {
    let share = if before > 0.0 {
        units.max(0.0) / before
    } else {
        0.0
    };
    if base_before > 0.0 {
        vessel.free_hydroxide *= share;
    } else {
        vessel.free_hydroxide = amount(vessel, crate::species::BASE_EQUIVALENTS, Phase::Aqueous);
    }
    vessel.free_proton *= share;
    let bound = vessel.bound_heat_j.unwrap_or(0.0);
    vessel.bound_heat_j = vessel.bound_heat_j.map(|heat| heat * share);
    bound * (1.0 - share)
}

/// Move the matter. Returns the heat of what else went into the crystals, with
/// the heats of melting and dissolving at 25 C, J.
fn crystallise(
    vessel: &mut Vessel,
    row: &Cryohydrate,
    solute: &Solute,
    extent: &Extent,
    [melting, dissolving]: [f64; 2],
) -> f64 {
    let (ice, salt) = (extent.ice, extent.salt);
    let binds = waters(row, &solute.ions);
    let liquid = water(vessel, Phase::Liquid);
    let solvent = SpeciesId::new("water");
    let crystals = SpeciesId::new(row.salt);
    let ions = solute.ions.iter();
    let base_before = amount(vessel, crate::species::BASE_EQUIVALENTS, Phase::Aqueous);
    let whole_before = solute.units;
    if salt < 0.0 {
        vessel.withdraw_phase(&crystals, Moles(-salt), Phase::Solid);
        take_water(vessel, salt * binds);
        for (ion, count) in ions {
            vessel.deposit(ion.clone(), Moles(-salt * count), Phase::Aqueous);
        }
    } else {
        vessel.deposit(crystals, Moles(salt), Phase::Solid);
        take_water(vessel, salt * binds);
        for (ion, count) in ions {
            vessel.withdraw_phase(ion, Moles(salt * count), Phase::Aqueous);
        }
    }
    let unbound = keep_the_readings(vessel, base_before, whole_before - salt, whole_before);
    // The heat of solution of a salt booked as acid and base was measured down
    // to the ions it has, with the binding in it.
    let unbound = if is_booked_otherwise(&solute.ions) {
        0.0
    } else {
        unbound
    };
    let (from, to) = if ice < 0.0 {
        (Phase::Solid, Phase::Liquid)
    } else {
        (Phase::Liquid, Phase::Solid)
    };
    vessel.withdraw_phase(&solvent, Moles(ice.abs()), from);
    vessel.deposit(solvent, Moles(ice.abs()), to);
    vessel
        .contents
        .retain(|p| p.phase == Phase::Solid || p.moles.0 > 1e-12 * liquid);
    gather_the_rest(vessel, row, solute, dissolving, melting)
        + gather_the_whole(vessel, row, melting)
        + unbound
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vessel::VesselId;

    fn vessel(portions: &[(&str, f64, Phase)], t_k: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        for (key, moles, phase) in portions {
            v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
        }
        v.temperature = Kelvin(t_k);
        v
    }

    /// Enthalpy above the elements in solution at 25 C, J.
    fn enthalpy(v: &Vessel, row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> f64 {
        let fusion = crate::water_fusion::enthalpy_down_to(row.kelvin, row.kelvin).unwrap();
        v.energy_between(row.kelvin, v.temperature.0) + v.solution_heat().at(row.kelvin)
            - water(v, Phase::Solid) * fusion
            - amount(v, row.salt, Phase::Solid) * heat_of_crystal(row, ions).unwrap()
    }

    #[test]
    fn every_row_is_a_known_salt_with_a_sane_point() {
        for row in CRYOHYDRATES {
            assert!(
                crate::species::lookup_key(row.salt).is_some(),
                "{}",
                row.salt
            );
            assert!((205.0..273.1).contains(&row.kelvin), "{}", row.salt);
            // Crystals that bind all the water leave none to freeze.
            let bound = row.molality
                * WATER_MOLAR_MASS_KG_PER_MOL
                * crate::solubility::crystal_water(row.salt);
            assert!((0.0..0.9).contains(&bound), "{}: {bound}", row.salt);
        }
    }

    /// A crystal goes into the water as exactly what it is made of.
    #[test]
    fn every_crystal_comes_apart_into_what_it_holds() {
        let holds = |key: &str| {
            let hydroxide = key == crate::species::BASE_EQUIVALENTS;
            let formula = crate::species::lookup_key(if hydroxide { "OH-" } else { key })
                .unwrap()
                .formula;
            crate::stoich::parse_formula(formula).unwrap()
        };
        for row in CRYOHYDRATES {
            let ions = ions_of(row);
            let mut left = holds(row.salt).counts;
            let mut charge = 0.0;
            let water = SpeciesId::new("water");
            let parts = ions.iter().map(|(ion, count)| (ion, *count));
            for (part, count) in parts.chain([(&water, waters(row, &ions))]) {
                let part = holds(&part.0);
                charge += count * part.charge;
                for (element, atoms) in part.counts {
                    *left.entry(element).or_default() -= count * atoms;
                }
            }
            assert!(charge.abs() < 1e-9, "{}: charge {charge}", row.salt);
            let whole = left.values().all(|atoms| atoms.abs() < 1e-9);
            assert!(whole, "{}: {left:?} in {ions:?}", row.salt);
        }
    }

    /// Where the solubility, run on below 0 C on a logarithmic scale, meets
    /// the freezing point: K and mol/kg. Osmotic coefficient by Debye and
    /// Hueckel at 0 C, without a term of its own for any salt.
    fn where_they_meet(row: &Cryohydrate) -> Option<(f64, f64)> {
        const LN_10_A_AT_0_C: f64 = 1.129;
        const LOWERING_PER_MOLAL: f64 = 1.86;
        let known = table(row)?;
        let mut ions: Vec<(f64, f64)> = known
            .ions
            .iter()
            .filter(|(ion, _)| ion != crate::species::BASE_EQUIVALENTS)
            .map(|(ion, count)| {
                let formula = crate::species::lookup_key(ion)?.formula;
                Some((*count, crate::stoich::parse_formula(formula).ok()?.charge))
            })
            .collect::<Option<_>>()?;
        // An anion booked as its acid and base is one ion with that charge.
        let base = known
            .ions
            .iter()
            .find(|(ion, _)| ion == crate::species::BASE_EQUIVALENTS);
        if let Some((_, base)) = base {
            ions.retain(|(_, charge)| *charge != 0.0);
            ions.push((1.0, -base));
        }
        let number: f64 = ions.iter().map(|(count, _)| count).sum();
        let strength: f64 = 0.5 * ions.iter().map(|(n, z)| n * z * z).sum::<f64>();
        let most = |sign: f64| ions.iter().map(|(_, z)| sign * z).fold(0.0, f64::max);
        let (first, second) = (known.grams_per_kg[0], known.grams_per_kg[1]);
        let holds = |celsius: f64| {
            let steps = (celsius - first.0) / (second.0 - first.0);
            first.1 * (second.1 / first.1).powf(steps) / known.dry_g_per_mol()
        };
        let mut celsius = 0.0;
        for _ in 0..200 {
            let molality = holds(celsius);
            let root = (strength * molality).sqrt();
            let sigma = 3.0 / root.powi(3) * (1.0 + root - 1.0 / (1.0 + root) - 2.0 * root.ln_1p());
            let osmotic = 1.0 - LN_10_A_AT_0_C / 3.0 * most(1.0) * most(-1.0) * root * sigma;
            celsius = 0.5 * (celsius - LOWERING_PER_MOLAL * number * osmotic * molality);
        }
        Some((273.15 + celsius, holds(celsius)))
    }

    /// The points nobody measured are this sum, and where somebody did, the
    /// same sum comes near: the solutions are thin enough for the law.
    #[test]
    fn the_points_worked_out_are_that_sum_and_it_gives_back_measured_ones() {
        let (mut out, mut measured) = (0, 0);
        for row in CRYOHYDRATES {
            let Some((kelvin, molality)) = where_they_meet(row) else {
                assert_ne!(row.source, WORKED_OUT, "{}", row.salt);
                continue;
            };
            let off = (kelvin - row.kelvin).abs();
            if row.source == WORKED_OUT {
                out += 1;
                assert!(off < 0.011, "{}: {kelvin}", row.salt);
                let off = (molality - row.molality).abs();
                assert!(off < 0.0011, "{}: {molality} mol/kg", row.salt);
            } else if row.kelvin > 273.15 - 1.0 && crate::solubility::crystal_water(row.salt) < 9.0
            {
                measured += 1;
                assert!(off < 0.15, "{}: {kelvin}", row.salt);
            }
        }
        assert_eq!(out, 8);
        assert!(measured >= 3, "{measured}");
    }

    /// 5 g of ammonium nitrate in 5 mL of water: it stops at the measured
    /// point, and warming it by the same heat gives the solution back.
    #[test]
    fn an_overcooled_solution_returns_to_its_point_and_back() {
        let salt = 5.0 / 80.043;
        let start = [
            ("water", 0.27754, Phase::Liquid),
            ("NH4+", salt, Phase::Aqueous),
            ("NO3-", salt, Phase::Aqueous),
        ];
        let row = &CRYOHYDRATES[1];
        assert_eq!(row.salt, "NH4NO3");
        let mut v = vessel(&start, 222.0);
        v.set_solution_heat(crate::hmix::settled_heat(&v).unwrap());
        let ions = of(&v).unwrap().1.ions;
        let before = enthalpy(&v, row, &ions);
        let done = settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
        assert!(done.ice_mol > 0.0 && done.salt_mol > 0.0);
        assert_eq!(v.temperature.0, row.kelvin);
        assert!((enthalpy(&v, row, &ions) - before).abs() < 1e-6);
        assert!(settled(&v) && holds_solid(&v, "NH4NO3"));
        let left = amount(&v, "NH4+", Phase::Aqueous);
        let molality = left / (water(&v, Phase::Liquid) * WATER_MOLAR_MASS_KG_PER_MOL);
        assert!((molality - row.molality).abs() < 1e-9, "{molality}");

        let gained = v.temperature_after(1500.0);
        v.temperature = Kelvin(gained);
        let warm = enthalpy(&v, row, &ions);
        settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
        assert!((enthalpy(&v, row, &ions) - warm).abs() < 1e-6);
        assert!(v.temperature.0 >= row.kelvin);
    }

    /// Ice and dry salt, both at -2 C, make a freezing mixture.
    #[test]
    fn ice_and_dry_salt_cool_each_other() {
        let portions = [("water", 5.0, Phase::Solid), ("NH4Cl", 0.3, Phase::Solid)];
        let mut v = vessel(&portions, 271.0);
        let done = settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
        assert!(done.ice_mol < 0.0 && done.salt_mol < 0.0);
        assert!((v.temperature.0 - CRYOHYDRATES[0].kelvin).abs() < 1e-9);
        // A second salt goes lower still: left to the general model.
        let mut other = vessel(&portions, 271.0);
        other.deposit(SpeciesId::new("NaCl"), Moles(0.3), Phase::Solid);
        assert!(settle(&mut other, |_| f64::NEG_INFINITY).is_none());
    }

    /// Well above the lowest point only ice forms, and that is not this
    /// module's business.
    #[test]
    fn a_dilute_solution_is_left_to_ordinary_freezing() {
        let mut v = vessel(
            &[
                ("water", 5.0, Phase::Liquid),
                ("K+", 0.01, Phase::Aqueous),
                ("Cl-", 0.01, Phase::Aqueous),
            ],
            261.0,
        );
        assert!(settle(&mut v, |_| 272.0).is_none());
        assert_eq!(v.temperature.0, 261.0);
    }
}
