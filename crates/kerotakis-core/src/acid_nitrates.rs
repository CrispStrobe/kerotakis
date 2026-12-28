//! Nitrates whose metal holds water faster than nitric acid: iron(III),
//! aluminium, chromium(III), copper(II).
//!
//! No dry salt comes of them. The crystals melt in their own water, and what
//! goes on heating is water and nitric acid side by side, until the oxide is
//! left, or of copper the basic nitrate. A crystal in a crucible is a row of
//! [`crate::salt_decomposition::ROWS`]. This module does the same for the melt
//! and for a solution that is boiled down: the metal keeps the water that its
//! acid and its solid need, half a mole for each hydrogen in them, and at the
//! temperature of the row the acid leaves.
//!
//! What is claimed: the oxide, the nitric acid and the water, at one
//! temperature. What is not: the basic salts on the way, and that some of the
//! acid leaves as nitrogen oxides (of aluminium nitrate, 16 per cent of the
//! nitrogen; Adams and Romans, Bureau of Mines RI 9146, 1987).

use crate::ops::Event;
use crate::roasting::{self, Roast};
use crate::salt_decomposition::{self, Row};
use crate::species::{Phase, SpeciesId, BASE_EQUIVALENTS};
use crate::units::Moles;
use crate::vessel::{Headspace, Vessel};

const NITRATE: &str = "NO3-";
const TRACE: f64 = 1e-9;
/// What else may be dissolved beside a mole of the metal.
const FOREIGN: f64 = 0.01;

/// The metals, by the crystal whose row they follow, and the heat its
/// dissolving takes up, kJ/mol: NBS tables (1982). They have none for chromium,
/// which stands halfway between the other two (Estimate).
const METALS: &[(&str, &str, f64)] = &[
    ("Cu+2", "Cu(NO3)2·3H2O", 14.4),
    ("Fe+3", "Fe(NO3)3·9H2O", 49.3),
    ("Al+3", "Al(NO3)3·9H2O", 38.6),
    ("Cr+3", "Cr(NO3)3·9H2O", 44.0),
];

/// Nitrates for each metal: as many as its charge.
fn nitrates(ion: &str) -> f64 {
    if ion.ends_with('3') {
        3.0
    } else {
        2.0
    }
}

/// A solution of one of them and of nothing else.
struct Melt {
    ion: &'static str,
    row: &'static Row,
    dissolves_j: f64,
    metal: f64,
    nitrate: f64,
    /// Nitric acid that a mole of the metal gives off, and the water it keeps
    /// for that, both when no acid has left before.
    acid: f64,
    keeps: f64,
    /// Base that stands for acid which has left already.
    base: f64,
    water: f64,
}

impl Melt {
    fn of(vessel: &Vessel) -> Option<Self> {
        if !matches!(vessel.headspace, Headspace::Open) {
            return None;
        }
        let there = |key: &str, phase: Phase| -> f64 {
            let ours = vessel
                .contents
                .iter()
                .filter(|p| p.phase == phase && p.species.0 == key);
            ours.map(|p| p.moles.0).sum()
        };
        let (ion, crystal, dissolves_kj) = METALS
            .iter()
            .find(|(ion, ..)| there(ion, Phase::Aqueous) > TRACE)?;
        let row = salt_decomposition::row_for(crystal)?;
        let metal = there(ion, Phase::Aqueous);
        let nitrate = there(NITRATE, Phase::Aqueous);
        let base = there(BASE_EQUIVALENTS, Phase::Aqueous);
        let dissolved = vessel.contents.iter().filter(|p| p.phase == Phase::Aqueous);
        let all: f64 = dissolved.map(|p| p.moles.0).sum();
        let foreign = all - metal - nitrate - base;
        let gas = |key: &str| -> f64 {
            let ours = row.gases.iter().filter(|(gas, _)| *gas == key);
            ours.map(|(_, n)| n).sum()
        };
        let acid = gas("HNO3");
        let open = (nitrate + base - nitrates(ion) * metal).abs();
        (acid * metal > base + TRACE && foreign.max(open) <= FOREIGN * metal).then(|| Self {
            ion,
            row,
            dissolves_j: 1000.0 * dissolves_kj,
            metal,
            nitrate,
            acid,
            keeps: crate::solubility::crystal_water(crystal) - gas("water"),
            base,
            water: there("water", Phase::Liquid),
        })
    }

    /// Water that becomes part of the acid and of the solid; less for each base
    /// that is there in place of a nitrate.
    fn needs(&self) -> f64 {
        (self.keeps * self.metal - self.base).max(0.0)
    }
}

/// Moles of water in this vessel that do not boil away, because they leave as
/// nitric acid.
pub(crate) fn water_held(vessel: &Vessel) -> f64 {
    Melt::of(vessel).map_or(0.0, |melt| melt.needs().min(melt.water))
}

/// Whether all the water there is belongs to the acid.
pub(crate) fn is_boiled_down(vessel: &Vessel) -> bool {
    Melt::of(vessel).is_some_and(|melt| melt.needs() > TRACE && melt.water <= 1.001 * melt.needs())
}

/// The dissolved particles per kilogram of water and the temperature at which
/// the acid leaves, K, of a melt with no more water than its crystal has. No
/// database reaches as far. One of them had the acid of the chromium melt boil
/// away at 96 C.
pub fn beyond_the_databases(vessel: &Vessel) -> Option<(f64, f64)> {
    let melt = Melt::of(vessel)?;
    let waters = crate::solubility::crystal_water(melt.row.salt);
    let hot = vessel.temperature.0 > crate::phase_route::melts_at(melt.row.salt)?;
    let few = melt.water > TRACE && melt.water <= (1.0 + 1e-6) * waters * melt.metal;
    let kg = melt.water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
    let onset = salt_decomposition::onset_k(melt.row, vessel)?;
    (hot && few).then_some(((melt.metal + melt.nitrate) / kg, onset))
}

/// Heat to take the melt apart, J per mole of the metal: that of the crystal
/// without dissolving it and without boiling off the water it had beyond.
fn heat_j(melt: &Melt, water_made: f64) -> Option<f64> {
    let steam = (crate::formation::STEAM_ENTHALPY_KJ
        - crate::formation::enthalpy_kj("water", Phase::Liquid)?)
        * 1000.0;
    let boiled: f64 = melt
        .row
        .gases
        .iter()
        .filter(|(key, _)| *key == "water")
        .map(|(_, n)| n)
        .sum();
    // Each acid that left before took its share of the heat with it.
    let left = 1.0 - melt.base / melt.metal / melt.acid;
    Some(left * (melt.row.heat_j_per_mol - melt.dissolves_j - boiled * steam) + water_made * steam)
}

/// Let the acid go from a melt that is hot enough and has no water left to
/// boil. Whether anything happened.
fn part(vessel: &Vessel) -> Option<(Vessel, Vec<Event>)> {
    let melt = Melt::of(vessel)?;
    let onset_k = salt_decomposition::onset_k(melt.row, vessel)?;
    if vessel.temperature.0 < onset_k || !is_boiled_down(vessel) {
        return None;
    }
    let per = |moles: f64| moles / melt.metal;
    let water = melt.keeps - per(melt.base);
    let made = (-water).max(0.0);
    let gases = [("HNO3", melt.acid - per(melt.base)), ("water", made)];
    let beside = [
        (NITRATE, Phase::Aqueous, -per(melt.nitrate)),
        (BASE_EQUIVALENTS, Phase::Aqueous, -per(melt.base)),
        ("water", Phase::Liquid, -water.max(0.0)),
    ];
    // What the strong solution holds beyond a thin one goes with it.
    let mut vessel = vessel.clone();
    vessel.fold_solution_heat();
    let vessel = &vessel;
    let held_j = vessel.excess_enthalpy_j;
    let roast = Roast {
        salt: melt.ion,
        beside: &beside,
        residues: melt.row.residues,
        gases: &gases,
        onset_k,
        heat_j_per_mol: heat_j(&melt, made)? - per(held_j),
    };
    let end = roasting::outcome(vessel, &roast, melt.metal);
    if end.moles <= TRACE * melt.metal {
        return None;
    }
    let mut after = vessel.clone();
    let mut events = Vec::new();
    let taken = roasting::swap(&mut after, &roast, end.moles);
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: equation(&melt),
    });
    for (key, n) in melt.row.residues {
        events.push(Event::Precipitated {
            vessel: vessel.id,
            species: SpeciesId::new(key),
            moles: Moles(taken * n),
            dry: true,
        });
    }
    for (key, n) in gases {
        if taken * n > TRACE {
            events.push(Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new(key),
                moles: Moles(taken * n),
            });
        }
    }
    after.contents.retain(|p| p.moles.0 > TRACE * melt.metal);
    after.set_solution_heat(crate::hmix::SolutionHeat {
        held_j: held_j * (1.0 - per(taken)).max(0.0),
        capacity_j_per_k: 0.0,
    });
    after.invalidate_aqueous_diagnostics();
    roasting::settle(&mut after, &mut events, end.kelvin);
    Some((after, events))
}

fn equation(melt: &Melt) -> String {
    let sub = |key: &str| {
        let formula = crate::species::lookup_key(key).map_or(key, |data| data.formula);
        crate::ionic::subscript(formula)
    };
    let salt = melt.row.salt.split('·').next().unwrap_or(melt.row.salt);
    let oxide = melt.row.residues.first().map_or("", |(key, _)| key);
    format!(
        "2 {} + {} H₂O →Δ {} + {} HNO₃↑",
        crate::ionic::subscript(salt),
        2.0 * melt.keeps,
        sub(oxide),
        2.0 * melt.acid
    )
}

/// Whether this crystal loses acid with its last water.
pub(crate) fn gives_off_acid(crystal: &str) -> bool {
    METALS.iter().any(|(_, key, _)| *key == crystal)
}

/// Whether this crystal is a melt before it comes apart.
pub(crate) fn melts_first(vessel: &Vessel, crystal: &str) -> bool {
    matches!(vessel.headspace, Headspace::Open) && gives_off_acid(crystal)
}

/// Melt crystals that [`crate::own_water`] cannot melt, for want of the heat of
/// their melt: here that is the heat of dissolving them.
fn melt(vessel: &Vessel) -> Option<(Vessel, Vec<Event>)> {
    METALS.iter().find_map(|(ion, crystal, dissolves_kj)| {
        let there =
            |p: &&crate::vessel::Portion| p.phase == Phase::Solid && p.species.0 == *crystal;
        let moles: f64 = vessel
            .contents
            .iter()
            .filter(there)
            .map(|p| p.moles.0)
            .sum();
        let melts = crate::phase_route::melts_at(crystal)?;
        let hot = vessel.temperature.0 > melts;
        if moles <= TRACE
            || !hot
            || crate::own_water::melts(crystal)
            || !melts_first(vessel, crystal)
        {
            return None;
        }
        let waters = crate::solubility::crystal_water(crystal);
        let roast = Roast {
            salt: crystal,
            beside: &[
                (ion, Phase::Aqueous, 1.0),
                (NITRATE, Phase::Aqueous, nitrates(ion)),
                ("water", Phase::Liquid, waters),
            ],
            residues: &[],
            gases: &[],
            onset_k: melts,
            heat_j_per_mol: 1000.0 * dissolves_kj,
        };
        let end = roasting::outcome(vessel, &roast, moles);
        if end.moles <= TRACE * moles {
            return None;
        }
        let mut after = vessel.clone();
        let taken = roasting::swap(&mut after, &roast, end.moles);
        after.invalidate_aqueous_diagnostics();
        let mut events = vec![Event::MeltedInOwnWater {
            vessel: vessel.id,
            hydrate: SpeciesId::new(crystal),
            remaining: SpeciesId::new("water"),
            formula_units: Moles(taken),
            water: Moles(taken * waters),
            at: crate::units::Kelvin(melts),
        }];
        roasting::settle(&mut after, &mut events, end.kelvin);
        Some((after, events))
    })
}

/// Whether [`apply`] would do anything.
pub fn fires(vessel: &Vessel) -> bool {
    melt(vessel).or_else(|| part(vessel)).is_some()
}

/// Melt the crystals, or let the acid go from the melt. Whether anything
/// happened.
pub fn apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let Some((after, said)) = melt(vessel).or_else(|| part(vessel)) else {
        return false;
    };
    *vessel = after;
    events.extend(said);
    true
}
