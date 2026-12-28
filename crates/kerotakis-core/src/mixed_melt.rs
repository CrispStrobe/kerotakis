//! A melted hydrate with other salts in it.
//!
//! Sodium acetate trihydrate melts at 58 °C; with table salt in it, below
//! that. No table of the mixture is needed for it. How much of each salt water
//! holds by itself is measured ([`crate::solubility`]), and so is the heat its
//! hydrate melts with. The two say what each crystal is worth against the
//! ions and the water, and how much harder those hold on to each other than
//! if they were only thinned out: one number for each salt
//! ([`stiffness`]). The solids are then those that make the Gibbs energy the
//! least ([`crate::least_energy`]).
//!
//! In a mixture each ion brings its share of the numbers of its salts
//! ([`Melt::brings`]), and a metal that water holds loosely takes the place of
//! water around one that it holds tightly ([`beside_each_other`]). Double
//! salts without a curve of their own are not known. How near this comes to
//! measured mixtures and solubilities: `tests/mixed_melts.rs` in
//! `kerotakis-phreeqc`.
//!
//! One salt alone belongs to [`crate::own_water`], brines below 0 °C to
//! [`crate::cold_brine`], and all weaker solutions to the aqueous engine.

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::constants::{GAS_CONSTANT, WATER_MOLAR_MASS_G_PER_MOL, WATER_MOLAR_MASS_KG_PER_MOL};
use crate::least_energy::{self, Offered, System};
use crate::ops::Event;
use crate::solubility::{self, Row};
use crate::species::{Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{Portion, ThermalMode, Vessel};

/// Moles that are no crystals and no liquid.
const TRACE: f64 = 1e-9;
/// With this much more water than the crystals have, the solution is the
/// aqueous engine's.
const NEAR: f64 = 1.5;
/// Of the crystals' water this much belongs to hydrates whose melt is known.
const OF_A_MELT: f64 = 0.3;
/// What may be there beside these salts, as a share of their ions.
const FOREIGN: f64 = 0.01;
/// From here up to its melting point a hydrate is worth what its heat of
/// melting says, K below it; colder, what its curve says. Chosen with three
/// measured mixtures in view, so no prediction of theirs.
const BY_THE_HEAT_K: f64 = 40.0;
/// Where the heat of melting is not known, a crystal goes from what its curve
/// says to what its own melt holds this far below its melting point, K.
const MELTING_SPAN_K: f64 = 0.5;
/// The bounds of a stiffness: ideal mixing, and what no solution whose vapour
/// was measured comes near.
const STIFFNESS: (f64, f64) = (0.0, -12.0);
/// Where the curve above the melting point is that of a drier hydrate which the
/// bench does not have, the dry salt stays dissolved up to this many times the
/// strength of the molten crystal.
const DRY_BESIDE: f64 = 1.5;
/// How far from the start a temperature is looked for, K.
const COLDEST_K: f64 = 200.0;
const HOTTER_BY_K: f64 = 150.0;

/// A crystal that these ions can make.
struct Crystal {
    row: &'static Row,
    key: &'static str,
    waters: f64,
    /// The dry form of a salt that has a hydrate.
    dried: bool,
    /// Whether the hydrate comes out, or stays dissolved for want of a crystal
    /// to grow on. Then the dry salt does not either while the hydrate should.
    seeded: bool,
}

/// What a crystal is worth in its own solution, and the heat of it.
struct Worth {
    row: &'static Row,
    waters: f64,
    dried: bool,
    seeded: bool,
    /// Whether the dry salt lies beside a melt as weak as the hydrate
    /// ([`crate::own_water`]).
    dry_fits: bool,
    /// Ideal mixing where nothing says better ([`Self::measured`]).
    stiffness: f64,
    measured: bool,
    /// A salt of three ions, such as an alum. Its solution is as stiff as its
    /// ions make it, like the melt it is weighed against, or the crystal would
    /// not be at rest in its own saturated solution. What its heat of melting
    /// says of a stiffness is then not asked; its curve decides.
    double: bool,
    /// What the cations of such a salt do to each other in its own solution.
    together: f64,
    /// Where the hydrate melts, K, and the heat of it, J/mol.
    melting: Option<(f64, f64)>,
    /// J for a mole that dissolves without limit.
    dissolving: f64,
    /// The same in a solution as strong as the molten hydrate.
    dissolving_strong: f64,
}

struct Melt {
    ions: Vec<(&'static str, f64)>,
    water: f64,
    crystals: Vec<Crystal>,
}

/// A melt with what it takes heat to find out.
struct Settling {
    melt: Melt,
    worth: Vec<Worth>,
    /// The stiffness that a mole of each ion brings, by its place.
    brings: Vec<f64>,
    /// What a mole of one ion beside a mole of another adds, by their places.
    beside: Vec<Vec<f64>>,
}

fn moles(vessel: &Vessel, key: &str, phase: Phase) -> f64 {
    let ours = |p: &&Portion| p.phase == phase && p.species.0 == key;
    vessel.contents.iter().filter(ours).map(|p| p.moles.0).sum()
}

/// Rows whose salt goes into solution as its ions and nothing else.
fn plain_rows() -> impl Iterator<Item = &'static Row> {
    let plain = |row: &&Row| {
        let of_a_base_or_acid = |ion: &str| matches!(ion, "OH-" | "H+") || !charged(ion);
        row.takes_up_water == 0.0 && !row.ions.iter().any(|(ion, _)| of_a_base_or_acid(ion))
    };
    solubility::rows_for_melts().filter(plain)
}

/// Whether these two stay dissolved though no curve says how much of them does:
/// salts of the alkali metals and of ammonium that the bench has no solid of.
fn stays_dissolved(cation: &str, anion: &str) -> bool {
    matches!(cation, "Na+" | "K+" | "Li+" | "NH4+") && !on_the_shelf(cation, anion)
}

/// Whether the bench has a solid made of just these two, with water or without.
fn on_the_shelf(cation: &str, anion: &str) -> bool {
    static PAIRS: OnceLock<HashSet<(String, String)>> = OnceLock::new();
    let pairs = PAIRS.get_or_init(|| {
        let pair = |data: &crate::species::SpeciesData| {
            let ions = crate::cryohydrate::ions_of_salt(data.key)?;
            let [(cation, _), (anion, _)] = &ions[..] else {
                return None;
            };
            Some((cation.0.clone(), anion.0.clone()))
        };
        let species = crate::species::all_species();
        species.into_iter().filter_map(pair).collect()
    });
    pairs.contains(&(cation.to_string(), anion.to_string()))
}

fn charged(ion: &str) -> bool {
    ion != crate::species::BASE_EQUIVALENTS && crate::electrolyte::charge_of(ion) != 0.0
}

/// The logarithm of the product of the activities of a salt's ions and of
/// `waters` of water, in a solution of `strength` moles of it to a mole of
/// water: the part that thinning out makes, and how much a stiffness of one
/// adds.
fn ln_product(row: &Row, waters: f64, strength: f64) -> (f64, f64) {
    let count: f64 = row.ions.iter().map(|(_, count)| count).sum();
    let all = 1.0 + strength * count;
    let of_water = 1.0 / all;
    let of_an_ion = |(_, count): &(String, f64)| count * (count * strength / all).ln();
    let thinned = row.ions.iter().map(of_an_ion).sum::<f64>() + waters * of_water.ln();
    let held = count * of_water.powi(2) + waters * (1.0 - of_water).powi(2);
    (thinned, held)
}

/// What two cations do to each other in a melt, by the stiffness that a mole
/// of each brings: the Gibbs energy of a mole of the melt has this times the
/// shares of the two in it, in RT.
///
/// A stiff solution is one whose salt holds on to water. In a melt the ion
/// that water holds loosely takes the place of water around the other, so the
/// two are worth as much to each other as their stiffnesses differ. Two salts
/// that are alike mix as if they were one. Nothing here is fitted: how much of
/// two chlorides or two nitrates one water holds says how good it is. No such
/// measurement was compared for two anions; they add nothing.
fn beside_each_other(one: f64, other: f64) -> f64 {
    -(one - other).abs()
}

/// Moles of the dry salt that a mole of water holds.
fn holds(row: &Row, kelvin: f64) -> f64 {
    row.grams_per_kg_at(kelvin) / 1000.0 * WATER_MOLAR_MASS_G_PER_MOL / row.dry_g_per_mol()
}

/// As much salt as the crystal has, to a mole of its water.
fn as_the_crystal(row: &Row) -> f64 {
    1.0 / solubility::crystal_water(&row.crystal)
}

/// How much salt the melt holds at the crystal's melting point.
fn holds_when_melted(row: &Row, dry_fits: bool) -> f64 {
    let read = holds(row, row.crystal_melts_at());
    let has_a_dry_form = solubility::crystal_water(&row.dissolves) <= 0.0;
    if dry_fits && has_a_dry_form {
        read.min(as_the_crystal(row))
    } else {
        as_the_crystal(row)
    }
}

/// How much harder the ions of a salt and water hold on to each other than if
/// they were only thinned out: the Gibbs energy of a mole of the solution has
/// this times the shares of the two in it, in RT. Zero is ideal mixing, less
/// than zero a solution that resists getting stronger.
///
/// A hydrate that melts says it twice over: from its melting point down, its
/// curve has to fall as its heat of melting demands. Other salts say it by the
/// vapour of their strong solutions. None where neither was measured.
fn stiffness(row: &Row, melting: Option<(f64, f64)>, dry_fits: bool) -> Option<f64> {
    let within = |found: f64| {
        let found = if found.is_finite() { found } else { 0.0 };
        found.clamp(STIFFNESS.1, STIFFNESS.0)
    };
    let waters = solubility::crystal_water(&row.crystal);
    if let Some((melts, heat)) = melting {
        let colder = melts - BY_THE_HEAT_K;
        let (weak, strong) = (holds(row, colder), holds_when_melted(row, dry_fits));
        let (weak, strong) = (
            ln_product(row, waters, weak),
            ln_product(row, waters, strong),
        );
        let falls = heat / GAS_CONSTANT * (1.0 / melts - 1.0 / colder);
        return Some(within((falls - (weak.0 - strong.0)) / (weak.1 - strong.1)));
    }
    let [(first, count), (second, _)] = &row.ions[..] else {
        return None;
    };
    let strength = holds(row, Kelvin::STANDARD.0);
    let charge = count * crate::electrolyte::charge_of(first);
    let (cation, anion) = if charge > 0.0 {
        (first, second)
    } else {
        (second, first)
    };
    let e = strength * charge.abs() / WATER_MOLAR_MASS_KG_PER_MOL;
    let ions: f64 = row.ions.iter().map(|(_, count)| count).sum();
    let of_water = 1.0 / (1.0 + strength * ions);
    crate::electrolyte::ln_water_activity(cation, anion, e)
        .map(|ln_water| within((ln_water - of_water.ln()) / (1.0 - of_water).powi(2)))
}

impl Worth {
    fn of(crystal: &Crystal) -> Option<Self> {
        let row = crystal.row;
        let dry_fits = crate::own_water::dry_salt_fits(row);
        let melting = crate::own_water::melts(&row.crystal)
            .then(|| crate::own_water::heat_of_melting(&row.crystal))
            .flatten();
        let heat_of = |key: &str| {
            crate::crystallisation::dissolution_enthalpy_kj(key).map(|heat| 1000.0 * heat)
        };
        let dissolving = heat_of(crystal.key)?;
        // The crystal melts into its strong solution, and that gives off the
        // rest on thinning out.
        let diluting = match melting {
            Some((_, heat)) => heat_of(&row.crystal)? - heat,
            None => 0.0,
        };
        let found = stiffness(row, melting, dry_fits);
        Some(Self {
            row,
            waters: crystal.waters,
            dried: crystal.dried,
            seeded: crystal.seeded,
            dry_fits,
            stiffness: found.unwrap_or(0.0),
            measured: found.is_some(),
            double: false,
            together: 0.0,
            melting,
            dissolving,
            dissolving_strong: dissolving - diluting,
        })
    }

    fn ln_product(&self, strength: f64) -> f64 {
        let (thinned, held) = ln_product(self.row, self.waters, strength);
        let count: f64 = self.row.ions.iter().map(|(_, count)| count).sum();
        let share = strength / (1.0 + strength * count);
        let beside = 2.0 * share - (count + self.waters) * share.powi(2);
        thinned + self.stiffness * held + self.together * beside
    }

    /// The product where the crystal is at rest; infinite where there is none.
    fn ln_k(&self, kelvin: f64) -> f64 {
        let row = self.row;
        let melts = row.crystal_melts_at();
        if !self.seeded && kelvin < melts {
            return f64::INFINITY;
        }
        let by_the_curve = |kelvin: f64| self.ln_product(holds(row, kelvin));
        if self.dried {
            let least = if self.dry_fits {
                0.0
            } else {
                DRY_BESIDE * as_the_crystal(row)
            };
            let by_the_curve = |kelvin: f64| self.ln_product(holds(row, kelvin).max(least));
            return if kelvin >= melts {
                // What gives out heat as it dissolves does not dissolve more
                // in a warmer melt. A curve that rises all the same is that of
                // a drier hydrate, which this solid stands for.
                let rises = by_the_curve(kelvin) > by_the_curve(melts);
                let stays = self.dry_fits && rises && self.dissolving_strong < 0.0;
                by_the_curve(if stays { melts } else { kelvin })
            } else if self.dry_fits {
                // Its curve begins there; colder, its heat says how it goes on.
                by_the_curve(melts)
                    - self.dissolving_strong / GAS_CONSTANT * (1.0 / kelvin - 1.0 / melts)
            } else {
                f64::INFINITY
            };
        }
        if kelvin >= melts {
            return f64::INFINITY;
        }
        if !melts.is_finite() {
            return by_the_curve(kelvin);
        }
        let melted = self.ln_product(holds_when_melted(row, self.dry_fits));
        if let Some((_, heat)) = self.melting.filter(|_| !self.double) {
            let by_the_heat =
                |kelvin: f64| melted - heat / GAS_CONSTANT * (1.0 / kelvin - 1.0 / melts);
            let from = melts - BY_THE_HEAT_K;
            return if kelvin >= from {
                by_the_heat(kelvin)
            } else {
                by_the_curve(kelvin) + by_the_heat(from) - by_the_curve(from)
            };
        }
        let starts = melts - MELTING_SPAN_K;
        if kelvin <= starts {
            return by_the_curve(kelvin);
        }
        let cold = by_the_curve(starts);
        cold + (melted - cold) * (kelvin - starts) / MELTING_SPAN_K
    }
}

impl Melt {
    /// The melt in this vessel, if a hydrate whose melt is known and other
    /// salts are all there is to it.
    fn of(vessel: &Vessel) -> Option<Self> {
        let mut ions: Vec<(&'static str, f64)> = Vec::new();
        let (mut water, mut foreign) = (0.0, 0.0);
        let mut add = |ion: &'static str, by: f64| match ions.iter_mut().find(|(k, _)| *k == ion) {
            Some((_, there)) => *there += by,
            None => ions.push((ion, by)),
        };
        let known = |key: &str| {
            let mut all = plain_rows().flat_map(|row| &row.ions);
            all.find(|(ion, _)| ion == key).map(|(ion, _)| ion.as_str())
        };
        let row_of = |key: &str| plain_rows().find(|r| r.crystal == key || r.dissolves == key);
        for p in vessel.contents.iter().filter(|p| p.moles.0 > 0.0) {
            let key = p.species.0.as_str();
            match p.phase {
                Phase::Gas => {}
                Phase::Liquid if key == "water" => water += p.moles.0,
                Phase::Solid | Phase::Aqueous if row_of(key).is_some() => {
                    water += solubility::crystal_water(key) * p.moles.0;
                    for (ion, count) in row_of(key).iter().flat_map(|row| &row.ions) {
                        add(ion, count * p.moles.0);
                    }
                }
                Phase::Aqueous if known(key).is_some() => add(known(key)?, p.moles.0),
                _ => foreign += p.moles.0,
            }
        }
        let all: f64 = ions.iter().map(|(_, moles)| moles).sum();
        // Where water split, one of these ions is no salt of its own but
        // what became of another: phosphate that took up a proton goes back as
        // its crystals form. That is the aqueous engine's.
        let split = moles(vessel, crate::species::BASE_EQUIVALENTS, Phase::Aqueous);
        if split.abs() > 0.1 * FOREIGN * all {
            return None;
        }
        // A pinch of an ion is no salt of its own.
        ions.retain(|(_, moles)| {
            let salt = *moles > 0.1 * FOREIGN * all;
            foreign += if salt { 0.0 } else { *moles };
            salt
        });
        if ions.len() < 3 || foreign > FOREIGN * all {
            return None;
        }
        // Each pair of ions has a curve, or a crystal could be missing.
        let is_cation = |ion: &str| crate::electrolyte::charge_of(ion) > 0.0;
        for (cation, _) in ions.iter().filter(|(ion, _)| is_cation(ion)) {
            for (anion, _) in ions.iter().filter(|(ion, _)| !is_cation(ion)) {
                let of_both = |row: &Row| {
                    row.ions.len() == 2
                        && row
                            .ions
                            .iter()
                            .all(|(ion, _)| ion == cation || ion == anion)
                };
                if !plain_rows().any(of_both) && !stays_dissolved(cation, anion) {
                    return None;
                }
            }
        }
        let there = |ion: &str| {
            ions.iter()
                .find(|(k, _)| *k == ion)
                .map_or(0.0, |(_, n)| *n)
        };
        let rows: Vec<&'static Row> = plain_rows()
            .filter(|row| row.ions.iter().all(|(ion, _)| there(ion) > 0.0))
            .collect();
        // The water that the crystals would take, the wettest first.
        let mut left = ions.clone();
        let (mut bound, mut melts) = (0.0, 0.0);
        let waters = |row: &Row| solubility::crystal_water(&row.crystal);
        let mut hydrates: Vec<_> = rows.iter().filter(|row| waters(row) > 0.0).collect();
        hydrates.sort_by(|a, b| waters(b).total_cmp(&waters(a)));
        for row in hydrates {
            let of = |ion: &str| left.iter().position(|(k, _)| *k == ion);
            let places: Vec<(usize, f64)> = row
                .ions
                .iter()
                .filter_map(|(ion, count)| Some((of(ion)?, *count)))
                .collect();
            let units = places
                .iter()
                .map(|(at, count)| left[*at].1 / count)
                .fold(f64::INFINITY, f64::min);
            bound += units * waters(row);
            if crate::own_water::melts(&row.crystal) {
                melts += units * waters(row);
            }
            for (at, count) in places {
                left[at].1 -= units * count;
            }
        }
        if water > NEAR * bound || melts <= OF_A_MELT * bound {
            return None;
        }
        let mut crystals = Vec::new();
        for row in rows {
            let seeded = !row.waits_for_a_seed || moles(vessel, &row.crystal, Phase::Solid) > TRACE;
            let mut offer = |key: &'static str, waters: f64, dried: bool| {
                crystals.push(Crystal {
                    row,
                    key,
                    waters,
                    dried,
                    seeded,
                });
            };
            offer(&row.crystal, waters(row), false);
            if waters(row) > 0.0 && solubility::crystal_water(&row.dissolves) <= 0.0 {
                offer(&row.dissolves, 0.0, true);
            }
        }
        Some(Self {
            ions,
            water,
            crystals,
        })
    }

    fn per_unit(&self, crystal: &Crystal) -> Vec<f64> {
        let count = |ion: &str| {
            let mut ions = crystal.row.ions.iter();
            ions.find(|(k, _)| k == ion)
                .map_or(0.0, |(_, count)| *count)
        };
        self.ions.iter().map(|(ion, _)| count(ion)).collect()
    }

    fn lying_in(&self, vessel: &Vessel) -> Vec<f64> {
        let there = |crystal: &Crystal| moles(vessel, crystal.key, Phase::Solid);
        self.crystals.iter().map(there).collect()
    }

    /// Water that is in no crystal.
    fn liquid(&self, crystals: &[f64]) -> f64 {
        let bound = self.crystals.iter().zip(crystals);
        self.water - bound.map(|(c, moles)| c.waters * moles).sum::<f64>()
    }

    fn vessel_with(&self, start: &Vessel, crystals: &[f64], kelvin: f64) -> Vessel {
        let mut vessel = start.clone();
        let mut shift = |key: &str, phase: Phase, by: f64| {
            let key = SpeciesId::new(key);
            if by > 0.0 {
                vessel.deposit(key, Moles(by), phase);
            } else if by < 0.0 {
                vessel.withdraw_phase(&key, Moles(-by), phase);
            }
        };
        let mut dissolves = vec![0.0; self.ions.len()];
        let mut water = 0.0;
        for ((crystal, to), from) in self.crystals.iter().zip(crystals).zip(self.lying_in(start)) {
            shift(crystal.key, Phase::Solid, to - from);
            water -= crystal.waters * (to - from);
            for (ion, count) in dissolves.iter_mut().zip(self.per_unit(crystal)) {
                *ion -= count * (to - from);
            }
        }
        shift("water", Phase::Liquid, water);
        for ((ion, _), by) in self.ions.iter().zip(dissolves) {
            shift(ion, Phase::Aqueous, by);
        }
        // Rounding leaves no drop behind.
        let grain = 10.0 * least_energy::TRACE * self.water;
        let wet = moles(&vessel, "water", Phase::Liquid) > grain;
        vessel.contents.retain(|p| match p.phase {
            Phase::Liquid => p.moles.0 > grain,
            Phase::Aqueous => p.moles.0 > if wet { 0.0 } else { grain },
            Phase::Solid => p.moles.0 > least_energy::TRACE * self.water,
            Phase::Gas => true,
        });
        vessel.temperature = Kelvin(kelvin);
        vessel.set_solution_heat(if wet {
            crate::hmix::settled_heat(&vessel).unwrap_or(start.solution_heat())
        } else {
            Default::default()
        });
        vessel
    }

    /// What is known of the salt of these two ions, by their places.
    fn salt_of(&self, i: usize, j: usize) -> Option<Worth> {
        let (a, b) = (self.ions[i].0, self.ions[j].0);
        let row = plain_rows().find(|row| {
            row.ions.len() == 2 && row.ions.iter().all(|(ion, _)| ion == a || ion == b)
        })?;
        Worth::of(&Crystal {
            row,
            key: &row.crystal,
            waters: 0.0,
            dried: false,
            seeded: true,
        })
    }

    /// What a mole of one ion beside a mole of another adds, by their places.
    /// Nothing where the stiffness of a salt is not known.
    fn beside(&self, brings: &[f64]) -> Vec<Vec<f64>> {
        let places = 0..self.ions.len();
        let charge = |i: usize| crate::electrolyte::charge_of(self.ions[i].0);
        let known = |i: usize| {
            let mut salts = places
                .clone()
                .filter(|j| charge(i) > 0.0 && charge(*j) < 0.0);
            salts.any(|j| self.salt_of(i, j).is_some_and(|salt| salt.measured))
        };
        let known: Vec<bool> = places.clone().map(known).collect();
        let of_two = |i: usize, j: usize| {
            let both = i != j && known[i] && known[j];
            if both {
                beside_each_other(brings[i], brings[j])
            } else {
                0.0
            }
        };
        let of_one = |i: usize| places.clone().map(|j| of_two(i, j)).collect();
        places.clone().map(of_one).collect()
    }

    /// What each ion brings of the stiffness of the salts here.
    ///
    /// For a mole of charge of a salt that is what its two ions bring
    /// together. Where each of several cations meets several anions that
    /// cannot be had for all of them; then it is so for the average over the
    /// melt, in which the salt there is most of counts most. A pair that
    /// nobody measured follows from the others.
    fn brings(&self) -> Vec<f64> {
        const ROUNDS: usize = 20;
        let count = self.ions.len();
        let charge = |i: usize| crate::electrolyte::charge_of(self.ions[i].0);
        let of_two = |i: usize, j: usize| {
            let ions = 1.0 / charge(i).abs() + 1.0 / charge(j).abs();
            Some(self.salt_of(i, j)?.stiffness * ions)
        };
        let is_salt = |i: usize, j: usize| charge(i) * charge(j) < 0.0;
        let measured: Vec<Vec<Option<f64>>> = (0..count)
            .map(|i| {
                let with = |j| is_salt(i, j).then(|| of_two(i, j)).flatten();
                (0..count).map(with).collect()
            })
            .collect();
        let moles_of_charge = |i: usize| self.ions[i].1 * charge(i).abs();
        let all: f64 = 0.5 * (0..count).map(moles_of_charge).sum::<f64>();
        let share = |i: usize| moles_of_charge(i) / all;
        let mut each = vec![0.0; count];
        for _ in 0..ROUNDS {
            let of_ion = |i: usize| -> f64 {
                let others = (0..count).filter(|j| is_salt(i, *j));
                let pair = |j: usize| measured[i][j].unwrap_or(each[i] + each[j]);
                others.map(|j| share(j) * pair(j)).sum()
            };
            let with_others: Vec<f64> = (0..count).map(of_ion).collect();
            let mean: f64 = 0.5 * (0..count).map(|i| share(i) * with_others[i]).sum::<f64>();
            each = with_others.iter().map(|with| with - 0.5 * mean).collect();
        }
        (0..count).map(|i| each[i] * charge(i).abs()).collect()
    }

    fn into_settling(self) -> Option<Settling> {
        let worth: Option<Vec<Worth>> = self.crystals.iter().map(Worth::of).collect();
        let mut worth = worth?;
        let brings = self.brings();
        let beside = self.beside(&brings);
        for (crystal, worth) in self.crystals.iter().zip(&mut worth) {
            if crystal.row.ions.len() > 2 {
                let counts = self.per_unit(crystal);
                let brought = counts.iter().zip(&brings).map(|(n, each)| n * each);
                worth.stiffness = brought.sum::<f64>() / counts.iter().sum::<f64>();
                worth.double = true;
                worth.together = 0.5
                    * between(&counts, &beside)
                        .iter()
                        .zip(&counts)
                        .map(|(others, count)| others * count)
                        .sum::<f64>();
            }
        }
        Some(Settling {
            worth,
            brings,
            beside,
            melt: self,
        })
    }
}

/// What all the others do to each ion, by their amounts.
fn between(amounts: &[f64], beside: &[Vec<f64>]) -> Vec<f64> {
    let of_ion = |with: &Vec<f64>| with.iter().zip(amounts).map(|(each, n)| each * n).sum();
    beside.iter().map(of_ion).collect()
}

impl Settling {
    fn of(vessel: &Vessel) -> Option<Self> {
        Melt::of(vessel)?.into_settling()
    }

    /// Logarithms of the activities of the ions and the water of a liquid.
    fn ln_active(&self, ions: &[f64], water: f64) -> (Vec<f64>, f64) {
        let dissolved: f64 = ions.iter().sum();
        let all = water + dissolved;
        let of_water = water / all;
        let ln = |moles: f64| (moles / all).max(1e-300).ln();
        let brought = ions.iter().zip(&self.brings);
        let held = brought.map(|(moles, each)| moles * each).sum::<f64>() / all;
        let shares: Vec<f64> = ions.iter().map(|moles| moles / all).collect();
        let others = between(&shares, &self.beside);
        let met = others
            .iter()
            .zip(&shares)
            .map(|(other, share)| other * share);
        let met = 0.5 * met.sum::<f64>();
        let ln_ions = ions.iter().zip(&self.brings).zip(&others);
        let ln_ions = ln_ions
            .map(|((moles, each), other)| ln(*moles) + of_water * (each - held) + other - met);
        (ln_ions.collect(), ln(water) + held * dissolved / all - met)
    }

    /// Moles of each crystal at rest at this temperature.
    fn at(&self, kelvin: f64) -> Vec<f64> {
        let ln_active = |ions: &[f64], water: f64| self.ln_active(ions, water);
        let crystals = self.melt.crystals.iter().zip(&self.worth);
        let solids = crystals.map(|(crystal, worth)| Offered {
            ions: self.melt.per_unit(crystal),
            waters: crystal.waters,
            ln_k: worth.ln_k(kelvin),
        });
        let system = System {
            ions: self.melt.ions.iter().map(|(_, moles)| *moles).collect(),
            water: self.melt.water,
            solids: solids.collect(),
            ln_active: &ln_active,
        };
        system.settled()
    }

    /// Heat against liquid water and dissolved ions at 25 °C, J.
    fn enthalpy_j(&self, vessel: &Vessel) -> f64 {
        let lying = self.melt.lying_in(vessel);
        let bound = self.worth.iter().zip(lying);
        let bound: f64 = bound.map(|(worth, moles)| worth.dissolving * moles).sum();
        vessel.energy_between(Kelvin::STANDARD.0, vessel.temperature.0) + vessel.excess_enthalpy_j
            - bound
    }
}

/// Whether anything of such a melt is liquid at this temperature, or lies wet
/// in the vessel now. Dry crystals side by side are left alone.
fn is_wet(vessel: &Vessel, kelvin: f64) -> bool {
    let Some(melt) = Melt::of(vessel) else {
        return false;
    };
    if moles(vessel, "water", Phase::Liquid) > TRACE {
        return true;
    }
    let settling = melt.into_settling();
    settling.is_some_and(|s| s.melt.liquid(&s.at(kelvin)) > 1e-6 * s.melt.water)
}

/// Whether the state of this vessel is the one [`settle`] gives.
pub(crate) fn owns(vessel: &Vessel) -> bool {
    is_wet(vessel, vessel.temperature.0)
}

/// Whether crystals form or melt here between two temperatures.
pub(crate) fn changes_between(vessel: &Vessel, from: f64, to: f64) -> bool {
    is_wet(vessel, from.max(to))
}

/// Whether how much of this solid lies in the vessel is settled here.
pub(crate) fn settles(vessel: &Vessel, key: &str) -> bool {
    let ours = |melt: Melt| melt.crystals.iter().any(|crystal| crystal.key == key);
    Melt::of(vessel).is_some_and(ours) && owns(vessel)
}

/// Dissolved particles in a kilogram of its water.
pub(crate) fn particles_per_kg(vessel: &Vessel) -> Option<f64> {
    let water = moles(vessel, "water", Phase::Liquid);
    let melt = Melt::of(vessel).filter(|_| water > TRACE)?;
    let ions = melt.ions.iter();
    let dissolved: f64 = ions
        .map(|(ion, _)| moles(vessel, ion, Phase::Aqueous))
        .sum();
    Some(dissolved / (water * WATER_MOLAR_MASS_KG_PER_MOL))
}

/// Bring the melt to the state that belongs to its heat, or in a bath to its
/// temperature. Whether anything changed.
pub(crate) fn settle(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    let from = vessel.temperature;
    if !owns(vessel) {
        return false;
    }
    let before = vessel.clone();
    // Salt that went in undivided still owes the heat of dissolving.
    let undivided = |p: &Portion| {
        p.phase == Phase::Aqueous
            && plain_rows().any(|r| [&r.crystal, &r.dissolves].contains(&&p.species.0))
    };
    let owing: Vec<Portion> = vessel
        .contents
        .iter()
        .filter(|p| undivided(p))
        .cloned()
        .collect();
    for portion in owing {
        vessel.withdraw_phase(&portion.species, portion.moles, Phase::Aqueous);
        vessel.deposit(portion.species, portion.moles, Phase::Solid);
    }
    let Some(settling) = Settling::of(vessel) else {
        *vessel = before;
        return false;
    };
    let melt = &settling.melt;
    let mut settled = if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
        let stays = melt.vessel_with(vessel, &settling.at(from.0), from.0);
        let heat = crate::own_water::after_the_room(
            vessel,
            settling.enthalpy_j(vessel),
            settling.enthalpy_j(&stays),
        );
        let over = |crystals: &Vec<f64>, kelvin: f64| {
            settling.enthalpy_j(&melt.vessel_with(vessel, crystals, kelvin)) - heat
        };
        let within = (COLDEST_K, from.0 + HOTTER_BY_K);
        let (crystals, kelvin) = least_energy::at_the_heat(within, |k| settling.at(k), over);
        melt.vessel_with(vessel, &crystals, kelvin)
    } else {
        melt.vessel_with(vessel, &settling.at(from.0), from.0)
    };
    let to = settled.temperature;
    let still = 1e-6 * melt.water;
    let changes: Vec<f64> = melt
        .lying_in(&settled)
        .iter()
        .zip(melt.lying_in(&before))
        .map(|(after, before)| after - before)
        .collect();
    if (to.0 - from.0).abs() < 1e-6 && changes.iter().all(|by| by.abs() < still) {
        *vessel = before;
        return false;
    }
    settled.invalidate_aqueous_diagnostics();
    if let Some(start) = settled.step_start.as_mut() {
        start.rebase(&before.contents, &settled.contents);
    }
    let id = vessel.id;
    for (crystal, by) in melt.crystals.iter().zip(changes) {
        let species = SpeciesId::new(crystal.key);
        let moles = Moles(by.abs());
        if by.abs() < still.max(crate::OBSERVABLE_MOLES) {
            continue;
        }
        events.push(if by > 0.0 {
            Event::Precipitated {
                vessel: id,
                species,
                moles,
                dry: false,
            }
        } else if crystal.waters > 0.0 && to.0 > crystal.row.crystal_melts_at() - 20.0 {
            Event::MeltedInOwnWater {
                vessel: id,
                hydrate: species,
                remaining: SpeciesId::new("water"),
                formula_units: moles,
                water: Moles(moles.0 * crystal.waters),
                at: Kelvin(to.0.min(crystal.row.crystal_melts_at())),
            }
        } else {
            Event::Dissolved {
                vessel: id,
                species,
                moles,
            }
        });
    }
    if (to.0 - from.0).abs() > 0.01 {
        events.push(Event::TemperatureChanged {
            vessel: id,
            from,
            to,
        });
    }
    settled.refresh_pressure();
    *vessel = settled;
    true
}

/// How stiff the solution of a salt is ([`stiffness`]) by the heat its hydrate
/// melts with, and by the vapour of its solutions.
pub fn stiffness_by_both(crystal: &str) -> Option<(f64, f64)> {
    let row = plain_rows().find(|row| row.crystal == crystal)?;
    let dry_fits = crate::own_water::dry_salt_fits(row);
    let melting = crate::own_water::heat_of_melting(crystal)?;
    let by_the_heat = stiffness(row, Some(melting), dry_fits);
    Some((by_the_heat?, stiffness(row, None, dry_fits)?))
}

/// Logarithms of the activities of these ions, by their moles, and of the
/// water they are in, as the melts here have them.
pub fn ln_activities(ions: &[(&'static str, f64)], water: f64) -> Option<(Vec<f64>, f64)> {
    let melt = Melt {
        ions: ions.to_vec(),
        water,
        crystals: Vec::new(),
    };
    let moles: Vec<f64> = ions.iter().map(|(_, moles)| *moles).collect();
    Some(melt.into_settling()?.ln_active(&moles, water))
}

/// The heat, J, and the share of liquid water in a dry mixture of these moles,
/// at rest at each of these temperatures.
pub fn heat_held(mixture: &[(&str, f64)], kelvins: &[f64]) -> Option<Vec<(f64, f64)>> {
    let mut vessel = Vessel::new(crate::VesselId(0), "crucible");
    for (key, moles) in mixture {
        vessel.deposit(SpeciesId::new(key), Moles(*moles), Phase::Solid);
    }
    let settling = Settling::of(&vessel)?;
    let held = |kelvin: &f64| {
        let crystals = settling.at(*kelvin);
        let settled = settling.melt.vessel_with(&vessel, &crystals, *kelvin);
        let wet = settling.melt.liquid(&crystals) / settling.melt.water;
        (settling.enthalpy_j(&settled), wet)
    };
    Some(kelvins.iter().map(held).collect())
}
