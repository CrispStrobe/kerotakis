//! Several volatile liquids in one open vessel boil together.
//!
//! Over a liquid each of its volatile parts holds the pressure `aᵢ Pᵢ(T)`,
//! `Pᵢ` that of the pure liquid and `aᵢ` its activity, and the liquid boils
//! where the sum reaches the pressure of the room. What leaves has the
//! composition of that vapour, so the pot changes as it boils and its boiling
//! point climbs with it (Rayleigh). From this one rule follow
//!
//! * the plateau of spirit and water that rises from 80 to 100 °C, with
//!   vapour richer in alcohol than the pot, up to the constant-boiling
//!   mixture;
//! * steam distillation: two layers do not dilute one another, both activities
//!   are one, and toluene comes over with water at 84 °C, below either
//!   boiling point.
//!
//! # Activities
//!
//! `aᵢ = γᵢ xᵢ` in one solution. For water and a liquid that does not mix
//! with it in every proportion, the two measured solubilities fix the two
//! constants of van Laar's equation: a liquid has the same activity in both
//! layers. Other coefficients are UNIFAC's when the group table spells every
//! liquid in the solution, brought to Henry's constants in much water
//! ([`crate::thin_solution`]), and one when it does not.
//!
//! In a vessel with two layers ([`crate::immiscible`]) the organic liquids
//! make one solution, the water and what mixes with it the other, and what
//! each layer takes up of the other lowers its activity as van Laar has it.
//! Salts and other dissolved matter lower the water's activity by what they
//! raise its boiling point.
//!
//! # Limits
//!
//! Vapour pressures are the bench's own ([`crate::dryness`]). Only an open
//! vessel is served. Acids that boil with water as measured are
//! [`crate::acid_vapour`]'s; a liquid without a boiling point stays behind.

use crate::ops::Event;
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{Headspace, ThermalMode, Vessel};

const SOLVENT: &str = "water";
const WATER_BOILS_K: f64 = 373.15;

/// Liquids that boil higher than this give next to no vapour beside water or
/// a common solvent, and the rules for a single liquid serve them.
const VOLATILE_BELOW_K: f64 = 460.0;

/// Below this a liquid is a trace that neither boils nor counts.
const TRACE: f64 = 1e-9;

/// The most that leaves in one step, as a share of what is there of any one
/// liquid, or of the whole.
const PART: f64 = 0.04;
/// Under this share of the liquid a component is let go in one step.
const LAST_OF_IT: f64 = 1e-5;
const STEPS: usize = 2000;

/// Overheating, K, that is not worth a step.
const STILL: f64 = 1e-3;

/// A liquid of the pot.
#[derive(Debug, Clone, PartialEq)]
pub struct Volatile {
    pub key: &'static str,
    pub moles: f64,
}

/// Where a pot boils and what leaves it: mole fractions of the vapour, in the
/// order of the liquids asked about.
#[derive(Debug, Clone, PartialEq)]
pub struct Boiling {
    pub kelvin: f64,
    pub vapour: Vec<f64>,
}

/// The liquids of a vessel that boil together.
pub fn volatiles(vessel: &Vessel) -> Vec<Volatile> {
    let mut found: Vec<Volatile> = Vec::new();
    for portion in &vessel.contents {
        if portion.phase != Phase::Liquid || portion.moles.0 <= TRACE {
            continue;
        }
        let Some(data) = species::lookup(&portion.species) else {
            continue;
        };
        if !boils_with_others(data.key) {
            continue;
        }
        match found.iter_mut().find(|v| v.key == data.key) {
            Some(known) => known.moles += portion.moles.0,
            None => found.push(Volatile {
                key: data.key,
                moles: portion.moles.0,
            }),
        }
    }
    found
}

fn boils_with_others(key: &str) -> bool {
    if key == SOLVENT || key == "Br2" {
        return true;
    }
    let measured_otherwise = crate::acid_vapour::acids()
        .iter()
        .any(|acid| acid.acid == key);
    let organic = species::lookup_key(key)
        .and_then(|data| crate::stoich::parse_formula(data.formula).ok())
        .is_some_and(|formula| formula.counts.contains_key("C"));
    organic
        && !measured_otherwise
        && crate::dryness::boiling_point_k(key).is_some_and(|k| k < VOLATILE_BELOW_K)
        && crate::phase_route::vaporisation_enthalpy(key).is_some()
}

/// Boiling point, K, and heat of vaporisation, kJ/mol, of a liquid a still
/// can carry over with others.
pub(crate) fn still_properties(key: &str) -> Option<(f64, f64)> {
    let boils = boils_with_others(key).then(|| crate::dryness::boiling_point_k(key))??;
    Some((boils, latent_j(key) / 1000.0))
}

/// Van Laar's constants, of the organic liquid and of water.
#[derive(Debug, Clone, Copy)]
struct VanLaar {
    organic: f64,
    water: f64,
}

impl VanLaar {
    /// From the mole fraction of the organic liquid in water saturated with
    /// it and in itself saturated with water: its activity is the same in
    /// both, and so is that of water.
    fn from_solubilities(in_water: f64, in_itself: f64) -> Option<Self> {
        let (poor, rich) = (in_water / (1.0 - in_water), in_itself / (1.0 - in_itself));
        let organic = (in_itself / in_water).ln();
        let water = ((1.0 - in_water) / (1.0 - in_itself)).ln();
        let ratio = ((poor + rich) * organic / water - 2.0)
            / (poor + rich - 2.0 * poor * rich * organic / water);
        let constant = organic / ((1.0 + ratio * poor).powi(-2) - (1.0 + ratio * rich).powi(-2));
        let out = Self {
            organic: constant,
            water: constant / ratio,
        };
        (out.organic.is_finite() && out.organic > 0.0 && out.water.is_finite() && out.water > 0.0)
            .then_some(out)
    }

    fn of(key: &str, kelvin: f64) -> Option<Self> {
        let (in_water, in_itself) = solubilities(key, kelvin)?;
        Self::from_solubilities(in_water, in_itself)
    }

    /// Activities of the organic liquid and of water at this mole fraction of
    /// the first.
    fn activities(self, organic: f64) -> (f64, f64) {
        let water = 1.0 - organic;
        let (a, b) = (self.organic * organic, self.water * water);
        let (of_organic, of_water) = (
            self.organic * (b / (a + b)).powi(2),
            self.water * (a / (a + b)).powi(2),
        );
        (organic * of_organic.exp(), water * of_water.exp())
    }
}

/// Mole fraction of a liquid in water saturated with it, and in itself
/// saturated with water.
fn solubilities(key: &str, kelvin: f64) -> Option<(f64, f64)> {
    let row = crate::immiscible::row_for(key)?;
    let mass = species::lookup_key(key)?.molar_mass;
    let fraction = |grams: f64| {
        let organic = grams / mass;
        organic / (organic + (1.0 - grams) / crate::constants::WATER_MOLAR_MASS_G_PER_MOL)
    };
    Some((
        fraction(row.in_water_at(kelvin)),
        fraction(1.0 - row.water_in_at(kelvin)),
    ))
}

/// What each keeps of its activity in two layers of water and this liquid:
/// the liquid, then the water.
fn beside_each_other(key: &str, kelvin: f64) -> (f64, f64) {
    let Some((in_water, _)) = solubilities(key, kelvin) else {
        return (1.0, 1.0);
    };
    match VanLaar::of(key, kelvin) {
        Some(van_laar) => van_laar.activities(in_water),
        // How much water it takes up was not measured, or is nothing.
        None => (1.0, 1.0 - in_water),
    }
}

/// `ln γ` at infinite dilution, taken as the same for both, of a liquid pair
/// that the group table cannot spell: `ln γ₁ = A x₂²`.
///
/// From the share of aniline that water takes out of a thin solution, over
/// what it takes up of aniline alone (3.55 g in 100 g at 25 °C): 0.0135 g in
/// 100 cc beside 0.1312 in benzene (Farmer and Warth 1904), 0.21 beside 1.68 in
/// toluene (Riedel 1906), 0.334 beside 5.40 in ether (Vaubel 1903), all in
/// A. Seidell, Solubilities, 2nd ed. (1919), pp. 75-77.
const MEASURED_PAIRS: &[(&str, &str, f64)] = &[
    ("aniline", "benzene", 1.09),
    ("aniline", "toluene", 1.09),
    ("aniline", "diethyl_ether", 0.46),
];

/// Activity coefficients from [`MEASURED_PAIRS`]; a pair without a row counts
/// as ideal. `None` where no pair here has one.
fn by_measured_pairs(liquid: &[(&'static str, f64)]) -> Option<Vec<f64>> {
    let total: f64 = liquid.iter().map(|(_, n)| n).sum();
    let constant = |a: &str, b: &str| {
        MEASURED_PAIRS
            .iter()
            .find(|(c, d, _)| (*c == a && *d == b) || (*c == b && *d == a))
            .map(|(.., constant)| *constant)
    };
    let sum_with = |a: &str| -> f64 {
        liquid
            .iter()
            .map(|(b, n)| constant(a, b).unwrap_or(0.0) * n / total)
            .sum()
    };
    let all: f64 = liquid.iter().map(|(a, n)| sum_with(a) * n / total).sum();
    (all > 0.0).then(|| {
        liquid
            .iter()
            .map(|(a, _)| (sum_with(a) - 0.5 * all).exp())
            .collect()
    })
}

/// Activity of a liquid in the organic layer, next to that of the liquid
/// alone beside water. What the ledger has of it as dissolved counts as
/// belonging there: the layer would take it. One where nothing else is in it.
pub fn activity_in_its_layer(vessel: &Vessel, key: &str) -> f64 {
    let mut layer: Vec<(&'static str, f64)> = Vec::new();
    for portion in &vessel.contents {
        let Some(row) = crate::immiscible::row_for(&portion.species.0) else {
            continue;
        };
        let counts = portion.phase == Phase::Liquid
            || (portion.phase == Phase::Aqueous && row.dissolved_is_booked_apart);
        if !counts || portion.moles.0 <= 0.0 {
            continue;
        }
        match layer.iter_mut().find(|(k, _)| *k == row.key) {
            Some((_, moles)) => *moles += portion.moles.0,
            None => layer.push((row.key.as_str(), portion.moles.0)),
        }
    }
    if layer.len() < 2 {
        return 1.0;
    }
    in_one_solution(&layer, vessel.temperature.0)
        .into_iter()
        .zip(&layer)
        .find(|(_, (k, _))| *k == key)
        .map_or(1.0, |(activity, _)| activity.min(1.0))
}

/// Activities in one solution of these liquids.
fn in_one_solution(liquid: &[(&'static str, f64)], kelvin: f64) -> Vec<f64> {
    let total: f64 = liquid.iter().map(|(_, n)| n).sum();
    if let [(a, n), (b, m)] = liquid {
        let (other, organic, water_first) = match (*a, *b) {
            (SOLVENT, other) => (other, m / total, true),
            (other, SOLVENT) => (other, n / total, false),
            _ => ("", 0.0, false),
        };
        if let Some(van_laar) = VanLaar::of(other, kelvin) {
            let (organic, water) = van_laar.activities(organic);
            return if water_first {
                vec![water, organic]
            } else {
                vec![organic, water]
            };
        }
    }
    let ideal = || vec![1.0; liquid.len()];
    let gamma = if liquid.len() > 1 {
        crate::flash_point::activity_coefficients(liquid, kelvin)
            .or_else(|| by_measured_pairs(liquid))
            .unwrap_or_else(ideal)
    } else {
        ideal()
    };
    liquid
        .iter()
        .zip(gamma)
        .map(|((_, n), gamma)| gamma * n / total)
        .collect()
}

/// Activities over a pot of these liquids, in their order. `water_by_solutes`
/// is what dissolved matter leaves of the water's.
pub fn activities(liquids: &[Volatile], kelvin: f64, water_by_solutes: f64) -> Vec<f64> {
    let amounts: Vec<(&'static str, f64)> = liquids.iter().map(|v| (v.key, v.moles)).collect();
    let layer = crate::immiscible::organic_layer(&amounts, kelvin).unwrap_or_default();
    let of_the_layer = |key: &str| layer.iter().any(|organic| organic.key == key);
    let mut out = vec![0.0; liquids.len()];
    for organic in [true, false] {
        let part: Vec<usize> = (0..liquids.len())
            .filter(|&i| of_the_layer(liquids[i].key) == organic)
            .collect();
        let solution: Vec<(&'static str, f64)> = part.iter().map(|&i| amounts[i]).collect();
        for (&i, activity) in part.iter().zip(in_one_solution(&solution, kelvin)) {
            out[i] = activity;
        }
    }
    let all: f64 = layer.iter().map(|organic| organic.moles).sum();
    for organic in &layer {
        let (itself, water) = beside_each_other(organic.key, kelvin);
        for (activity, liquid) in out.iter_mut().zip(liquids) {
            if liquid.key == organic.key {
                *activity *= itself;
            } else if liquid.key == SOLVENT {
                *activity *= water.powf(organic.moles / all);
            }
        }
    }
    for (activity, liquid) in out.iter_mut().zip(liquids) {
        if liquid.key == SOLVENT {
            *activity *= water_by_solutes;
        }
        *activity = activity.min(1.0);
    }
    out
}

/// Where these liquids boil together under `pressure_kpa`.
pub fn boiling(liquids: &[Volatile], pressure_kpa: f64, water_by_solutes: f64) -> Option<Boiling> {
    let pressures = |kelvin: f64| -> Option<Vec<f64>> {
        activities(liquids, kelvin, water_by_solutes)
            .into_iter()
            .zip(liquids)
            .map(|(a, v)| Some(a * crate::dryness::pure_vapour_pressure_kpa(v.key, kelvin)?))
            .collect()
    };
    let (mut low, mut high) = (180.0, VOLATILE_BELOW_K + 60.0);
    if pressures(high)?.iter().sum::<f64>() < pressure_kpa {
        return None;
    }
    while high - low > 1e-6 {
        let middle = 0.5 * (low + high);
        if pressures(middle)?.iter().sum::<f64>() < pressure_kpa {
            low = middle;
        } else {
            high = middle;
        }
    }
    let at = pressures(high)?;
    let sum: f64 = at.iter().sum();
    Some(Boiling {
        kelvin: high,
        vapour: at.into_iter().map(|p| p / sum).collect(),
    })
}

/// What dissolved matter leaves of the water's activity, read off the boiling
/// point it gives the water.
pub(crate) fn water_by_solutes(vessel: &Vessel) -> f64 {
    let pressure = |k| crate::dryness::pure_vapour_pressure_kpa(SOLVENT, k);
    crate::solve::open_water_boils_at(vessel)
        .filter(|k| *k > WATER_BOILS_K)
        .and_then(|k| Some(pressure(WATER_BOILS_K)? / pressure(k)?))
        .unwrap_or(1.0)
}

/// Whether the liquids here boil by the rule of this module rather than each
/// at a boiling point of its own.
pub(crate) fn boil_together(vessel: &Vessel) -> bool {
    matches!(vessel.headspace, Headspace::Open) && volatiles(vessel).len() > 1
}

/// Heat, J, it takes to turn a mole of the liquid into vapour.
pub(crate) fn latent_j(key: &str) -> f64 {
    crate::dryness::heat_of_vaporisation_j(key).unwrap_or(0.0)
}

/// Boil the liquids of an overheated open vessel off together until its heat
/// is spent, with `pool` joules besides. Returns whether anything left.
pub(crate) fn settle(vessel: &mut Vessel, pool: &mut f64, events: &mut Vec<Event>) -> bool {
    if !boil_together(vessel) || !matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
        return false;
    }
    let pressure_kpa = vessel.pressure.0 / 1000.0;
    let solutes = water_by_solutes(vessel);
    let start = vessel.temperature;
    let mut left: Vec<(&'static str, f64, f64)> = Vec::new();
    for _ in 0..STEPS {
        let liquids = volatiles(vessel);
        if liquids.len() < 2 {
            break;
        }
        let Some(boil) = boiling(&liquids, pressure_kpa, solutes) else {
            break;
        };
        let now = vessel.temperature.0;
        if now <= boil.kelvin + STILL && *pool <= 0.0 {
            break;
        }
        let heat = if now >= boil.kelvin {
            vessel.energy_between(boil.kelvin, now)
        } else {
            -vessel.energy_between(now, boil.kelvin)
        } + *pool;
        if heat <= 0.0 {
            break;
        }
        let latent: f64 = liquids
            .iter()
            .zip(&boil.vapour)
            .map(|(v, y)| y * latent_j(v.key))
            .sum();
        let total: f64 = liquids.iter().map(|v| v.moles).sum();
        // No more in one step than leaves the composition nearly as it was.
        let mut steam = (heat / latent).min(PART * total);
        for (v, y) in liquids.iter().zip(&boil.vapour) {
            if *y > 0.0 && v.moles > LAST_OF_IT * total {
                steam = steam.min(4.0 * PART * v.moles / y);
            }
        }
        *pool = 0.0;
        let mut spent = 0.0;
        for (v, y) in liquids.iter().zip(&boil.vapour) {
            let gone = (steam * y).min(v.moles);
            if gone <= 0.0 {
                continue;
            }
            crate::phase_route::withdraw_phase(vessel, &SpeciesId::new(v.key), Phase::Liquid, gone);
            spent += gone * latent_j(v.key);
            match left.iter_mut().find(|(key, ..)| *key == v.key) {
                Some((_, moles, _)) => *moles += gone,
                None => left.push((v.key, gone, boil.kelvin)),
            }
        }
        // The heat the liquids gave on mixing is wanted back as they part.
        spent -= crate::hmix::excess_taken_from(vessel);
        if vessel.heat_capacity() <= 0.0 {
            break;
        }
        vessel.temperature = Kelvin(
            vessel
                .temperature_after_from(boil.kelvin, heat - spent)
                .max(0.0),
        );
    }
    if left.is_empty() {
        return false;
    }
    vessel.refresh_pressure();
    for (key, moles, first) in left {
        let id = SpeciesId::new(key);
        if key == SOLVENT {
            crate::solve::book_open_steam(vessel, Moles(moles), first, 0.0, events);
            continue;
        }
        events.push(Event::state_changed(
            vessel.id,
            id.clone(),
            Phase::Liquid,
            Phase::Gas,
            Kelvin(first),
            0.0,
            Moles(moles),
        ));
        let vapour = SpeciesId::new(crate::phase_route::sublimation_product(key));
        crate::phase_route::release_gas(vessel, vapour, Moles(moles), events);
    }
    if (vessel.temperature.0 - start.0).abs() > 1e-9 {
        events.push(Event::TemperatureChanged {
            vessel: vessel.id,
            from: start,
            to: vessel.temperature,
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM_KPA: f64 = 101.325;

    fn pot(liquids: &[(&'static str, f64)]) -> Vec<Volatile> {
        liquids
            .iter()
            .map(|&(key, moles)| Volatile { key, moles })
            .collect()
    }

    /// The lowest boil of a pair over all proportions: °C, and mole per cent
    /// of water in the vapour there.
    fn lowest(key: &'static str) -> (f64, f64) {
        (1..200)
            .map(|i| {
                let water = f64::from(i) / 200.0;
                let boil =
                    boiling(&pot(&[("water", water), (key, 1.0 - water)]), ROOM_KPA, 1.0).unwrap();
                (boil.kelvin - 273.15, 100.0 * boil.vapour[0])
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    }

    /// The mixtures of water that boil unchanged, from the International
    /// Critical Tables, vol. III (1928), p. 318, after Lecat (1918): °C, and
    /// mole per cent of water. Nothing in the model was fitted to them. For
    /// toluene the table has 44.4 % of water, which must be the toluene: the
    /// vapour pressure of water at 84 °C alone makes 55 %.
    const LECAT: [(&str, f64, f64); 11] = [
        ("ethanol", 78.15, 10.57),
        ("propan_1_ol", 87.72, 56.83),
        ("isopropanol", 80.37, 31.46),
        ("tert_butanol", 79.91, 35.41),
        ("butan_1_ol", 92.25, 71.0),
        ("butan_2_ol", 88.5, 66.0),
        ("butanone", 73.45, 33.0),
        ("ethyl_acetate", 70.4, 24.0),
        ("diethyl_ether", 34.15, 5.0),
        ("benzene", 69.25, 29.6),
        ("toluene", 84.1, 55.6),
    ];

    #[test]
    fn mixtures_of_water_boil_lowest_where_lecat_found_it() {
        let mut off = 0.0;
        for (key, celsius, water) in LECAT {
            let (t, y) = lowest(key);
            assert!((t - celsius).abs() < 2.3, "{key}: {t} °C");
            assert!((y - water).abs() < 10.0, "{key}: {y} % of water");
            off += (t - celsius).abs() / LECAT.len() as f64;
        }
        assert!(off < 0.9, "{off} K off on average");
    }

    /// Van Laar's equation gives back the solubilities it was made from: the
    /// same activities in both layers.
    #[test]
    fn each_liquid_is_as_active_in_one_layer_as_in_the_other() {
        for row in crate::immiscible::liquids() {
            let Some(van_laar) = VanLaar::of(&row.key, 298.15) else {
                continue;
            };
            let (in_water, in_itself) = solubilities(&row.key, 298.15).unwrap();
            let (a, b) = (
                van_laar.activities(in_water),
                van_laar.activities(in_itself),
            );
            assert!((a.0 / b.0 - 1.0).abs() < 1e-6, "{}: {a:?} {b:?}", row.key);
            assert!((a.1 / b.1 - 1.0).abs() < 1e-6, "{}: {a:?} {b:?}", row.key);
            assert!(a.0 <= 1.0 && a.1 <= 1.0, "{}: {a:?}", row.key);
        }
    }

    /// Boiled in the open, spirit loses its alcohol first and the pot gets
    /// hotter as it does; toluene and water go over side by side at one
    /// temperature.
    #[test]
    fn a_pot_boils_along_its_own_curve() {
        let vessel = |liquids: &[(&str, f64)], celsius: f64| {
            let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
            for (key, moles) in liquids {
                vessel.deposit(SpeciesId::new(key), Moles(*moles), Phase::Liquid);
            }
            // Mixed long ago.
            crate::hmix::excess_taken_from(&mut vessel);
            vessel.temperature = Kelvin(celsius + 273.15);
            vessel
        };
        let left = |vessel: &Vessel, key: &str| vessel.moles_of(&SpeciesId::new(key)).0;
        let mut last = 0.0;
        for overheated in [100.0, 150.0, 200.0, 300.0] {
            let mut spirit = vessel(&[("water", 3.0), ("ethanol", 1.0)], overheated);
            let held = spirit.energy_between(298.15, spirit.temperature.0);
            assert!(settle(&mut spirit, &mut 0.0, &mut Vec::new()));
            let celsius = spirit.temperature.to_celsius();
            assert!(celsius > last + 0.1 && celsius < 100.0, "{celsius}");
            last = celsius;
            let (water, ethanol) = (left(&spirit, "water"), left(&spirit, "ethanol"));
            assert!(ethanol / water < 1.0 / 3.0, "{ethanol} in {water}");
            // What left took its latent heat, and the warmth it had, along.
            let spent = held - spirit.energy_between(298.15, spirit.temperature.0);
            let latent = (1.0 - ethanol) * latent_j("ethanol") + (3.0 - water) * latent_j(SOLVENT);
            assert!(spent > latent, "{spent} J for {latent}");
            assert!(spent < 1.2 * latent, "{spent} J for {latent}");
        }
        let mut oil = vessel(&[("water", 3.0), ("toluene", 1.0)], 150.0);
        settle(&mut oil, &mut 0.0, &mut Vec::new());
        let gone = (3.0 - left(&oil, "water"), 1.0 - left(&oil, "toluene"));
        // Lecat: 84.1 °C, 55.6 of water to 44.4.
        let celsius = oil.temperature.to_celsius();
        assert!((celsius - 84.1).abs() < 0.3, "{celsius}");
        assert!((gone.0 / gone.1 - 1.25).abs() < 0.05, "{gone:?}");
    }
}
