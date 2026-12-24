//! How much of a salt water holds, and what comes out when it holds too much.
//!
//! The figures are a table's, from 0 to 100 °C
//! (`data/solutions/solubility-v1.toml`), for the salts whose saturation the
//! equilibrium databases do not get right. Whoever dissolves a salt asks here
//! how much goes in; whoever has settled a new temperature or driven water off
//! asks here what the solution can no longer hold. A hydrate takes its water
//! out with it.
//!
//! Beside other salts the figure for pure water stands: the amount counted as
//! dissolved is what the solution's ions would make up, so a second salt with
//! the same ion does count, while the shift of the limit itself that a common
//! ion or a strong brine brings is not known here.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

const ZERO_CELSIUS_K: f64 = 273.15;
/// Moles that are too few to look for crystals in.
const TRACE: f64 = 1e-9;
/// How near the table a settled solution has to be.
const SETTLED: f64 = 1e-3;
/// How near it counts as saturated: neither dissolving nor crystallising.
/// Wider than a settled solution can be off, or the next look at it would
/// start correcting the last one's remainder, without end.
const AT_REST: f64 = 2.0 * SETTLED;
/// Rounds of correction before what there is has to do.
const ROUNDS: usize = 10;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    schema: u32,
    source: Vec<Source>,
    salt: Vec<Row>,
    molecule: Vec<Molecule>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub citation: String,
    pub url: String,
    pub licence: String,
}

/// One salt: the dry one it is counted as, and the crystal it comes out as.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub dissolves: String,
    pub crystal: String,
    /// What it dissolves into, with the number of each in a formula unit.
    pub ions: Vec<(String, f64)>,
    #[serde(default)]
    pub waits_for_a_seed: bool,
    /// Moles of water that a mole of the dry salt becomes part of as it
    /// dissolves, beside its ions.
    #[serde(default)]
    pub takes_up_water: f64,
    /// Celsius and grams of the dry salt per kilogram of water.
    pub grams_per_kg: Vec<(f64, f64)>,
    pub source: String,
    /// A second work that fills a gap in the first.
    #[serde(default)]
    pub also_from: Option<String>,
}

/// A solid that dissolves whole.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Molecule {
    pub dissolves: String,
    /// Its crystal is a phase of the aqueous engine's database, with a
    /// constant fitted to this curve, and what goes in or comes out is that
    /// engine's to say.
    #[serde(default)]
    pub held_by_the_engine: bool,
    /// Celsius and grams of the dry solid per kilogram of water.
    pub grams_per_kg: Vec<(f64, f64)>,
    pub source: String,
    #[serde(default)]
    pub also_from: Option<String>,
}

fn file() -> &'static DataFile {
    static FILE: OnceLock<DataFile> = OnceLock::new();
    FILE.get_or_init(|| {
        let mut file: DataFile =
            toml::from_str(include_str!("../../../data/solutions/solubility-v1.toml"))
                .expect("the solubility table parses");
        assert_eq!(file.schema, 1, "solubility schema");
        for row in &file.salt {
            for work in std::iter::once(&row.source).chain(&row.also_from) {
                assert!(
                    file.source.iter().any(|source| source.id == *work),
                    "{}: unknown source {work}",
                    row.dissolves,
                );
            }
        }
        for molecule in &file.molecule {
            for work in std::iter::once(&molecule.source).chain(&molecule.also_from) {
                assert!(
                    file.source.iter().any(|source| source.id == *work),
                    "{}: unknown source {work}",
                    molecule.dissolves,
                );
            }
        }
        for row in &mut file.salt {
            row.reach_the_lowest_freezing_point();
        }
        file
    })
}

/// The works the numbers were read from.
pub fn sources() -> &'static [Source] {
    &file().source
}

pub fn rows() -> &'static [Row] {
    &file().salt
}

/// The row for a solid, dry or with its crystal water.
pub fn row_for(solid: &str) -> Option<&'static Row> {
    rows()
        .iter()
        .find(|row| row.dissolves == solid || row.crystal == solid)
}

pub fn molecules() -> &'static [Molecule] {
    &file().molecule
}

/// Whether a solid dissolves whole and by its measured curve alone.
pub fn is_molecule(key: &str) -> bool {
    molecules()
        .iter()
        .any(|row| row.dissolves == key && !row.held_by_the_engine)
}

/// Whether the aqueous engine keeps the solubility of `key` itself.
pub fn held_by_the_engine(key: &str) -> bool {
    row_for(key).is_some()
        || molecules()
            .iter()
            .any(|row| row.dissolves == key && row.held_by_the_engine)
}

/// Grams of a dissolved molecule that 100 g of water hold.
pub fn molecule_g_per_100_g(key: &str, kelvin: f64) -> Option<f64> {
    let row = molecules().iter().find(|row| row.dissolves == key)?;
    molecule_grams_on(&row.grams_per_kg, key, kelvin).map(|grams| grams / 10.0)
}

/// Grams per kilogram of water on a molecule's curve through `points`.
fn molecule_grams_on(points: &[(f64, f64)], key: &str, kelvin: f64) -> Option<f64> {
    let per_mole = species::lookup_key(key)?.molar_mass / WATER_MOLAR_MASS_G_PER_MOL;
    let reading = |i: usize| {
        let (celsius, grams) = points[i];
        let ratio = grams / 1000.0 / per_mole;
        (celsius + ZERO_CELSIUS_K, ratio / (1.0 + ratio))
    };
    let x = mole_fraction_on(points.len(), reading, key, kelvin)?;
    Some(1000.0 * per_mole * x / (1.0 - x))
}

/// The coldest a solution of a molecule is looked up at: below it there is ice.
const COLDEST_K: f64 = 253.15;
/// Beyond this much solid there is no solution left to speak of.
const HARDLY_ANY_WATER: f64 = 0.98;
/// A solid that water holds this little of melts under the water, not into it.
const MIXES_WITH_WATER: f64 = 0.01;

/// The mole fraction of a molecular solid in its saturated solution, on a
/// curve through `n` readings of temperature and mole fraction.
///
/// ln x runs with 1/T, whose slope is the heat the solid takes up as it
/// dissolves. Below the first reading that slope is kept. Above the last one
/// the end of the curve is known too: at its melting point the solid is a
/// liquid itself, and x is 1. Of all curves that leave the last reading with
/// the slope they came with and arrive there, the plainest is taken.
pub(crate) fn mole_fraction_on(
    n: usize,
    reading: impl Fn(usize) -> (f64, f64),
    key: &str,
    kelvin: f64,
) -> Option<f64> {
    if n == 0 || !kelvin.is_finite() {
        return None;
    }
    let point = |i: usize| {
        let (t, x) = reading(i);
        (1.0 / t, x.ln())
    };
    if n == 1 {
        return Some(reading(0).1);
    }
    let u = 1.0 / kelvin.max(COLDEST_K);
    let above = (1..n - 1).find(|&i| point(i).0 <= u).unwrap_or(n - 1);
    let ((u0, y0), (u1, y1)) = (point(above - 1), point(above));
    let slope = (y1 - y0) / (u1 - u0);
    let mut y = y1 + slope * (u - u1);
    if u < u1 && reading(n - 1).1 >= MIXES_WITH_WATER {
        let melts = species::lookup_key(key)
            .and_then(|data| data.transitions)
            .filter(|at| at.sublimation_k.is_none())
            .and_then(|at| at.melting_k.or(at.decomposition_k))
            .map(|t| 1.0 / t)
            .filter(|melts| *melts < u1);
        if let Some(melts) = melts {
            if u <= melts {
                return Some(HARDLY_ANY_WATER);
            }
            let bend = (0.0 - y1 - slope * (melts - u1)) / (melts - u1).powi(2);
            y += bend * (u - u1).powi(2);
        }
    }
    Some(y.exp().min(HARDLY_ANY_WATER))
}

/// Moles of water in a formula unit of `solid`.
pub(crate) fn crystal_water(solid: &str) -> f64 {
    species::lookup_key(solid)
        .and_then(|data| data.formula.split_once('·'))
        .and_then(|(_, water)| water.strip_suffix("H2O"))
        .map_or(0.0, |count| count.parse().unwrap_or(1.0))
}

impl Row {
    /// Where ice and the salt crystallise together the solution is saturated,
    /// so the measured point belongs to this curve as well.
    fn reach_the_lowest_freezing_point(&mut self) {
        let lowest = crate::cryohydrate::CRYOHYDRATES
            .iter()
            .find(|point| point.salt == self.crystal);
        if let Some(point) = lowest {
            let celsius = point.kelvin - ZERO_CELSIUS_K;
            if self.grams_per_kg.first().is_some_and(|(t, _)| celsius < *t) {
                let grams = point.molality * self.dry_g_per_mol();
                self.grams_per_kg.insert(0, (celsius, grams));
            }
        }
    }

    /// Grams of the dry salt in a kilogram of water, at the nearest measured
    /// temperature outside the measured range.
    ///
    /// An acid that is booked by its ions is a molecule in its crystal, so its
    /// curve is a molecule's.
    pub fn grams_per_kg_at(&self, kelvin: f64) -> f64 {
        let points = &self.grams_per_kg;
        if self.ions.iter().any(|(ion, _)| ion == "H+") {
            if let Some(grams) = molecule_grams_on(points, &self.dissolves, kelvin) {
                return grams;
            }
        }
        let celsius = (kelvin - ZERO_CELSIUS_K).clamp(points[0].0, points[points.len() - 1].0);
        let above = points
            .iter()
            .position(|(t, _)| *t >= celsius)
            .unwrap_or(points.len() - 1)
            .max(1);
        let ((t0, g0), (t1, g1)) = (points[above - 1], points[above]);
        g0 * (g1 / g0).powf((celsius - t0) / (t1 - t0))
    }

    pub fn dry_g_per_mol(&self) -> f64 {
        species::lookup_key(&self.dissolves).map_or(f64::NAN, |data| {
            data.molar_mass - crystal_water(&self.dissolves) * WATER_MOLAR_MASS_G_PER_MOL
        })
    }

    /// Moles of the salt that the ions in solution make up.
    pub fn dissolved_moles(&self, vessel: &Vessel) -> f64 {
        self.ions
            .iter()
            .map(|(ion, count)| in_solution(vessel, ion) / count)
            .fold(f64::INFINITY, f64::min)
    }

    /// Moles of `solid`, a form of this salt, that can still go in (positive)
    /// or have to come out (negative) for the solution to be just saturated.
    /// The water a hydrate brings or takes is part of the reckoning.
    fn moles_to_saturation(&self, vessel: &Vessel, solid: &str) -> f64 {
        let holds =
            vessel.crystal_limits.of(self) * self.grams_per_kg_at(vessel.temperature.0) / 1000.0;
        let dry = self.dry_g_per_mol();
        let brings = crystal_water(solid) * WATER_MOLAR_MASS_G_PER_MOL;
        let dissolved = self.dissolved_moles(vessel);
        // The table counts all the water that is not the crystal's.
        let taken = dissolved * self.takes_up_water * WATER_MOLAR_MASS_G_PER_MOL;
        let short = holds * (water_g(vessel) + taken) - dissolved * dry;
        let per_mole = dry - holds * brings;
        if per_mole <= 0.0 {
            // The crystal brings enough water to dissolve itself.
            return if short >= 0.0 {
                f64::INFINITY
            } else {
                f64::NEG_INFINITY
            };
        }
        short / per_mole
    }
}

fn in_solution(vessel: &Vessel, ion: &str) -> f64 {
    let booked: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.species.0 == ion)
        .map(|p| p.moles.0)
        .sum();
    if ion == "OH-" {
        booked + vessel.free_hydroxide
    } else {
        booked
    }
}

fn water_g(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && p.species.0 == "water")
        .map(|p| p.moles.0 * WATER_MOLAR_MASS_G_PER_MOL)
        .sum()
}

/// Moles of a solid that the water has no room for, `None` for a solid that
/// is not in the table.
pub fn undissolvable_moles(vessel: &Vessel, solid: &str) -> Option<f64> {
    let row = row_for(solid)?;
    let there: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.species.0 == solid)
        .map(|p| p.moles.0)
        .sum();
    // Beside ice and its own saturated solution the salt rests.
    if crate::cryohydrate::holds_solid(vessel, solid) {
        return Some(there);
    }
    let room = row.moles_to_saturation(vessel, solid).max(0.0);
    if room < AT_REST * row.dissolved_moles(vessel) {
        return Some(there);
    }
    Some((there - room).max(0.0))
}

/// Dissolve what the water has room for in a solution of this one salt, by the
/// table alone. Returns the salt, the moles that went in (none, where it is
/// dissolved or saturated already) and the dissolved
/// particles per kilogram of water there are then. `None`, with nothing
/// changed, where the table does not know the salt or more is in the vessel.
pub fn dissolve_by_table(vessel: &mut Vessel) -> Option<(SpeciesId, Moles, f64)> {
    let row = rows().iter().find(|row| {
        row.dissolved_moles(vessel) > TRACE
            || vessel.contents.iter().any(|p| {
                p.phase == Phase::Solid && p.moles.0 > TRACE && p.species.0 == row.dissolves
            })
    })?;
    let own = |p: &crate::vessel::Portion| match p.phase {
        Phase::Liquid => p.species.0 == "water",
        Phase::Solid => p.species.0 == row.dissolves || p.species.0 == row.crystal,
        Phase::Aqueous => row.ions.iter().any(|(ion, _)| *ion == p.species.0),
        Phase::Gas => true,
    };
    let there: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.species.0 == row.dissolves)
        .map(|p| p.moles.0)
        .sum();
    let foreign: f64 = vessel
        .contents
        .iter()
        .filter(|p| !own(p))
        .map(|p| p.moles.0)
        .sum();
    // A solution of the salt has a little hydrolysed.
    if foreign > 0.01 * (there + row.dissolved_moles(vessel)) {
        return None;
    }
    let goes_in = there - undissolvable_moles(vessel, &row.dissolves)?;
    let salt = SpeciesId::new(&row.dissolves);
    vessel.withdraw_phase(&salt, Moles(goes_in), Phase::Solid);
    for (ion, count) in &row.ions {
        vessel.deposit(SpeciesId::new(ion), Moles(goes_in * count), Phase::Aqueous);
    }
    let water = SpeciesId::new("water");
    vessel.deposit(
        water.clone(),
        Moles(goes_in * crystal_water(&row.dissolves)),
        Phase::Liquid,
    );
    vessel.withdraw_phase(&water, Moles(goes_in * row.takes_up_water), Phase::Liquid);
    let ions: f64 = row
        .ions
        .iter()
        .map(|(ion, _)| in_solution(vessel, ion))
        .sum();
    Some((salt, Moles(goes_in), ions / (water_g(vessel) / 1000.0)))
}

/// Crystals that have come out of a solution: the solid and how much of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Crystals {
    pub solid: SpeciesId,
    pub moles: Moles,
}

/// Factors on the measured limits, by the salt.
///
/// A salt of a weak acid is not all its own ion: sulfite is part hydrogen
/// sulfite, and how much changes when half of it has crystallised. A solver
/// that lets the crystals out first and the ions settle afterwards corrects
/// the limit until the settled solution is at the measured one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Limits {
    factors: Vec<(&'static str, f64)>,
    rounds: usize,
}

impl Limits {
    fn of(&self, row: &Row) -> f64 {
        self.factors
            .iter()
            .find(|(salt, _)| *salt == row.dissolves)
            .map_or(1.0, |(_, factor)| *factor)
    }

    /// Compare the settled solution with the table. Whether another round is
    /// needed.
    pub fn correct(&mut self, settled: &Vessel, crystals: &[Crystals]) -> bool {
        let mut measured = settled.clone();
        measured.crystal_limits = Limits::default();
        let more = crystallise(&mut measured);
        // The last drop under crystals that drank the rest.
        let bound: f64 = crystals
            .iter()
            .map(|out| out.moles.0 * crystal_water(&out.solid.0) * WATER_MOLAR_MASS_G_PER_MOL)
            .sum();
        let water = water_g(settled);
        if water < 0.01 * (water + bound) || self.rounds >= ROUNDS {
            return false;
        }
        let mut again = false;
        for row in rows() {
            let of_it = |out: &Crystals| out.solid.0 == row.crystal || out.solid.0 == row.dissolves;
            if !crystals.iter().chain(&more).any(of_it) {
                continue;
            }
            let holds = row.grams_per_kg_at(settled.temperature.0) / 1000.0;
            let dissolved = row.dissolved_moles(settled);
            let taken = dissolved * row.takes_up_water * WATER_MOLAR_MASS_G_PER_MOL;
            let strength = dissolved * row.dry_g_per_mol() / (water + taken);
            let off = strength / holds;
            if (off - 1.0).abs() < SETTLED || !off.is_finite() || off <= 0.0 {
                continue;
            }
            let factor = (self.of(row) / off).clamp(0.2, 5.0);
            self.factors.retain(|(salt, _)| *salt != row.dissolves);
            self.factors.push((&row.dissolves, factor));
            again = true;
        }
        self.rounds += usize::from(again);
        again
    }
}

/// Take `moles` of a salt out of the solution as `solid`.
fn come_out(vessel: &mut Vessel, row: &Row, solid: &str, moles: f64, out: &mut Vec<Crystals>) {
    if moles <= 0.0 {
        return;
    }
    for (ion, count) in &row.ions {
        let mut wanted = moles * count;
        if ion == "OH-" {
            let free = vessel.free_hydroxide.min(wanted);
            vessel.free_hydroxide -= free;
            wanted -= free;
        }
        vessel.withdraw_phase(&SpeciesId::new(ion), Moles(wanted), Phase::Aqueous);
    }
    let water = SpeciesId::new("water");
    vessel.withdraw_phase(&water, Moles(moles * crystal_water(solid)), Phase::Liquid);
    if row.takes_up_water > 0.0 {
        vessel.deposit(water, Moles(moles * row.takes_up_water), Phase::Liquid);
    }
    let solid = SpeciesId::new(solid);
    vessel.deposit(solid.clone(), Moles(moles), Phase::Solid);
    match out.iter_mut().find(|known| known.solid == solid) {
        Some(known) => known.moles.0 += moles,
        None => out.push(Crystals {
            solid,
            moles: Moles(moles),
        }),
    }
}

/// Let everything crystallise that the water can no longer hold at the
/// vessel's temperature, salt by salt, the one furthest past its limit first.
/// Matter only; the heat is the caller's.
pub fn crystallise(vessel: &mut Vessel) -> Vec<Crystals> {
    let mut out: Vec<Crystals> = Vec::new();
    if water_g(vessel) <= 0.0 {
        return out;
    }
    for _ in 0..rows().len() {
        let worst = rows()
            .iter()
            .filter(|row| {
                !row.waits_for_a_seed
                    || vessel.contents.iter().any(|p| {
                        p.phase == Phase::Solid
                            && p.moles.0 > 0.0
                            && (p.species.0 == row.crystal || p.species.0 == row.dissolves)
                    })
            })
            .filter_map(|row| {
                let dissolved = row.dissolved_moles(vessel);
                if dissolved <= TRACE || crate::cryohydrate::holds_solid(vessel, &row.crystal) {
                    return None;
                }
                let excess = -row.moles_to_saturation(vessel, &row.crystal);
                (excess > TRACE.max(AT_REST * dissolved))
                    .then(|| (row, excess.min(dissolved), dissolved))
            })
            .max_by(|a, b| (a.1 / a.2).total_cmp(&(b.1 / b.2)));
        let Some((row, excess, _)) = worst else {
            break;
        };
        // Not more than the water that has to go along.
        let along = crystal_water(&row.crystal);
        let there_is_water_for = if along > 0.0 {
            0.999 * water_g(vessel) / WATER_MOLAR_MASS_G_PER_MOL / along
        } else {
            f64::INFINITY
        };
        come_out(
            vessel,
            row,
            &row.crystal,
            excess.min(there_is_water_for),
            &mut out,
        );
        if excess > there_is_water_for {
            // The crystals have drunk the solution dry. What the last drop
            // cannot hold is left without water, where the shelf has the dry
            // salt.
            if crystal_water(&row.dissolves) > 0.0 {
                break;
            }
            let holds = vessel.crystal_limits.of(row) * row.grams_per_kg_at(vessel.temperature.0)
                / 1000.0
                * water_g(vessel);
            let dry = row.dissolved_moles(vessel) - holds / row.dry_g_per_mol();
            come_out(vessel, row, &row.dissolves, dry, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Handbook figures the curves were not made from.
    #[test]
    fn molecules_follow_their_curves_between_and_beyond_the_readings() {
        // Borax: 3.17 g in 100 g at 25 C is the CRC Handbook's.
        let borax = row_for("Na2B4O7").unwrap().grams_per_kg_at(298.15);
        assert!((borax - 31.7).abs() < 0.3, "{borax}");
        for (key, celsius, handbook, off) in [
            ("urea", 0.0, 67.0, 0.03),
            ("urea", 20.0, 107.9, 0.02),
            ("urea", 100.0, 733.0, 0.20),
            ("glucose", 25.0, 103.0, 0.03),
            ("H2C2O4", 25.0, 11.8, 0.05),
            ("I2", 0.0, 0.0162, 0.05),
            ("fructose", 25.0, 404.0, 0.02),
        ] {
            let got = molecule_g_per_100_g(key, celsius + ZERO_CELSIUS_K).unwrap();
            assert!(
                (got / handbook - 1.0).abs() < off,
                "{key} at {celsius}: {got}"
            );
        }
        assert!(molecule_g_per_100_g("NaCl", 298.15).is_none());
        let citric = row_for("citric_acid").unwrap();
        for (celsius, handbook, off) in [(20.0, 1450.0, 0.03), (100.0, 5250.0, 0.15)] {
            let got = citric.grams_per_kg_at(celsius + ZERO_CELSIUS_K);
            assert!((got / handbook - 1.0).abs() < off, "{celsius}: {got}");
        }
    }

    #[test]
    fn hotter_water_holds_more_of_every_molecule() {
        for row in molecules() {
            let at = |c: f64| molecule_g_per_100_g(&row.dissolves, c + ZERO_CELSIUS_K).unwrap();
            for c in -10..140 {
                let (cooler, warmer) = (at(f64::from(c)), at(f64::from(c) + 1.0));
                assert!(warmer >= cooler, "{} at {c}", row.dissolves);
                assert!(warmer < cooler * 1.25 || c > 90, "{} at {c}", row.dissolves);
            }
            for (c, grams) in &row.grams_per_kg {
                assert!(
                    (at(*c) * 10.0 / grams - 1.0).abs() < 1e-6,
                    "{} at {c}",
                    row.dissolves
                );
            }
        }
    }

    use crate::units::Kelvin;
    use crate::vessel::VesselId;

    #[test]
    fn every_row_is_sound() {
        for row in rows() {
            let name = &row.dissolves;
            assert!(row.grams_per_kg.len() > 1, "{name}");
            for pair in row.grams_per_kg.windows(2) {
                assert!(pair[1].0 > pair[0].0, "{name}: temperatures");
                assert!(pair[0].1 > 0.0 && pair[1].1 > 0.0, "{name}: grams");
            }
            assert!(species::lookup_key(name).is_some(), "{name} unknown");
            assert!(
                crystal_water(name) == 0.0 || *name == row.crystal,
                "{name} is neither dry nor the crystal"
            );
            let dry = row.dry_g_per_mol();
            let crystal = species::lookup_key(&row.crystal)
                .unwrap_or_else(|| panic!("{} unknown", row.crystal));
            let water = crystal_water(&row.crystal) * WATER_MOLAR_MASS_G_PER_MOL;
            assert!(
                (crystal.molar_mass - water - dry).abs() < 0.05,
                "{name} is not {} without its water",
                row.crystal
            );
            let ions: f64 = row
                .ions
                .iter()
                .map(|(ion, count)| {
                    let data = species::lookup_key(ion).unwrap_or_else(|| panic!("{ion} unknown"));
                    data.molar_mass * count
                })
                .sum();
            let taken_up = row.takes_up_water * WATER_MOLAR_MASS_G_PER_MOL;
            assert!((ions - taken_up - dry).abs() < 0.05, "{name}: {ions}");
        }
    }

    fn solution(ions: &[(&str, f64)], celsius: f64) -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "beaker");
        vessel.temperature = Kelvin(ZERO_CELSIUS_K + celsius);
        vessel.deposit(
            SpeciesId::new("water"),
            Moles(100.0 / WATER_MOLAR_MASS_G_PER_MOL),
            Phase::Liquid,
        );
        for (ion, moles) in ions {
            vessel.deposit(SpeciesId::new(ion), Moles(*moles), Phase::Aqueous);
        }
        vessel
    }

    #[test]
    fn what_stays_dissolved_is_what_the_table_says() {
        let mut vessel = solution(&[("K+", 0.2), ("Cr2O7-2", 0.1)], 20.0);
        let row = row_for("K2Cr2O7").unwrap();
        let crystals = crystallise(&mut vessel);
        assert_eq!(crystals.len(), 1);
        let left = row.dissolved_moles(&vessel) * row.dry_g_per_mol();
        assert!((left - 13.1).abs() < 1e-3, "{left} g in 100 g water");
        assert!(crystallise(&mut vessel).is_empty(), "nothing more to come");
    }

    /// 12 mol of water go with every mole of the crystals; there are 11.
    /// More of the salt than any equations reach still dissolves as measured,
    /// and only where nothing else is there to react.
    #[test]
    fn one_salt_dissolves_by_the_table_alone() {
        let mut vessel = solution(&[], 80.0);
        let dry = species::lookup_key("FeCl3").unwrap().molar_mass;
        vessel.deposit(SpeciesId::new("FeCl3"), Moles(439.0 / dry), Phase::Solid);
        let mut other = vessel.clone();
        let (salt, moles, particles) = dissolve_by_table(&mut vessel).unwrap();
        assert_eq!(salt.0, "FeCl3");
        assert!((moles.0 - 439.0 / dry).abs() < 1e-9);
        let water = water_g(&vessel) / 1000.0;
        assert!((particles - 4.0 * moles.0 / water).abs() < 1e-6);
        assert!((in_solution(&vessel, "Cl-") - 3.0 * moles.0).abs() < 1e-9);
        other.deposit(SpeciesId::new("NaOH"), Moles(1.0), Phase::Solid);
        assert!(dissolve_by_table(&mut other).is_none());
    }

    #[test]
    fn crystals_that_need_more_water_than_there_is_leave_dry_salt() {
        let mut vessel = solution(&[("Na+", 1.0), ("HPO4-2", 0.5)], 20.0);
        let crystals = crystallise(&mut vessel);
        let of = |solid: &str| {
            crystals
                .iter()
                .find(|c| c.solid.0 == solid)
                .map_or(0.0, |c| c.moles.0)
        };
        let (wet, dry) = (of("Na2HPO4·12H2O"), of("Na2HPO4"));
        assert!((wet - 0.4621).abs() < 1e-3, "{wet}");
        assert!((dry - 0.0379).abs() < 1e-3, "{dry}");
        let row = row_for("Na2HPO4").unwrap();
        let strength = row.dissolved_moles(&vessel) * row.dry_g_per_mol() / water_g(&vessel);
        assert!((strength - 0.093).abs() < 1e-4, "{strength} g/g");
        assert!(crystallise(&mut vessel).is_empty(), "nothing more to come");
    }

    #[test]
    fn a_hydrate_takes_its_water_along() {
        let mut vessel = solution(&[("Cu+2", 0.24), ("SO4-2", 0.24)], 30.0);
        let crystals = crystallise(&mut vessel);
        assert_eq!(crystals[0].solid.0, "chalcanthite");
        let grams = row_for("CuSO4").unwrap().dissolved_moles(&vessel) * 159.6;
        let water = water_g(&vessel);
        assert!(water < 99.0, "{water}");
        assert!(
            (grams / water - 0.255).abs() < 1e-3,
            "{grams} g in {water} g"
        );
    }

    #[test]
    fn iron_vitriol_and_soda_are_least_soluble_at_the_ends() {
        let grams = |celsius: f64| {
            row_for("FeSO4")
                .unwrap()
                .grams_per_kg_at(ZERO_CELSIUS_K + celsius)
        };
        assert!(grams(65.0) > grams(20.0) && grams(65.0) > grams(90.0));
    }

    #[test]
    fn a_dilute_solution_and_dry_salts_are_left_alone() {
        let mut dilute = solution(&[("K+", 0.01), ("ClO3-", 0.01)], 25.0);
        assert!(crystallise(&mut dilute).is_empty());
        let mut dry = Vessel::new(VesselId(0), "beaker");
        dry.deposit(SpeciesId::new("KClO3"), Moles(0.1), Phase::Solid);
        assert!(crystallise(&mut dry).is_empty());
    }

    #[test]
    fn thiosulfate_waits_for_a_seed() {
        let ions = [("Na+", 1.4), ("S2O3-2", 0.7)];
        let mut clear = solution(&ions, 20.0);
        assert!(crystallise(&mut clear).is_empty());
        clear.deposit(SpeciesId::new("Na2S2O3·5H2O"), Moles(1e-4), Phase::Solid);
        assert!(crystallise(&mut clear)[0].moles.0 > 0.1);
    }
}
