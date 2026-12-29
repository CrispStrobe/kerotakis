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
use crate::ops::Event;
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{Vessel, VesselId};

/// How far below its melting point a hydrate begins to come out in part, K.
const MELTING_SPAN_K: f64 = 0.5;

const ZERO_CELSIUS_K: f64 = 273.15;
/// Moles that are too few to look for crystals in.
const TRACE: f64 = 1e-9;
/// How near the table a settled solution has to be.
const SETTLED: f64 = 1e-3;
/// How near it counts as saturated: neither dissolving nor crystallising.
/// Wider than a settled solution can be off, or the next look at it would
/// start correcting the last one's remainder, without end.
const AT_REST: f64 = 2.0 * SETTLED;
/// How much of `excess` moves when up to `band` of it counts as at rest.
///
/// All of it from twice the band on, and in between a share that begins at
/// nothing. With a jump there the heat of the crystals jumps too, and a
/// vessel can be left without a temperature at which its heat adds up.
fn past_rest(excess: f64, band: f64) -> f64 {
    if excess <= band {
        0.0
    } else {
        excess * (excess / band - 1.0).min(1.0)
    }
}

/// Rounds of correction before what there is has to do.
const ROUNDS: usize = 10;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    schema: u32,
    source: Vec<Source>,
    salt: Vec<Row>,
    /// Salts of the aqueous engine, for the melts it does not reach.
    beside: Vec<Row>,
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
    /// The drier crystals that take its place in the solution as it gets
    /// warmer: from how many Celsius on, and which.
    #[serde(default)]
    pub then: Vec<(f64, String)>,
    /// What it dissolves into, with the number of each in a formula unit.
    pub ions: Vec<(String, f64)>,
    #[serde(default)]
    pub waits_for_a_seed: bool,
    /// Moles of water that a mole of the dry salt becomes part of as it
    /// dissolves, beside its ions.
    #[serde(default)]
    pub takes_up_water: f64,
    /// Celsius and grams of the dry salt per kilogram of water.
    #[serde(default)]
    pub grams_per_kg: Vec<(f64, f64)>,
    /// The same from works that print moles of the dry salt per kilogram of
    /// water. A row has one of the two; this one is turned into the other.
    #[serde(default)]
    moles_per_kg: Vec<(f64, f64)>,
    pub source: String,
    /// A second work that fills a gap in the first.
    #[serde(default)]
    pub also_from: Option<String>,
    /// The work that names the crystals of `then`, where it is another.
    #[serde(default)]
    pub steps_from: Option<String>,
    /// The crystal, those that take its place, and the dry salt last where it
    /// is drier still: each with the temperature it lies in the solution to.
    #[serde(skip)]
    forms: Vec<Form>,
}

#[derive(Debug, Clone)]
struct Form {
    solid: String,
    until_k: f64,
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
        for row in file.salt.iter().chain(&file.beside) {
            for work in std::iter::once(&row.source)
                .chain(&row.also_from)
                .chain(&row.steps_from)
            {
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
        file.salt.extend(measured_curves());
        for row in file.salt.iter_mut().chain(&mut file.beside) {
            assert!(
                row.grams_per_kg.is_empty() != row.moles_per_kg.is_empty(),
                "{}: grams or moles",
                row.dissolves,
            );
            let dry = row.dry_g_per_mol();
            let grams = |&(celsius, moles): &(f64, f64)| (celsius, moles * dry);
            row.grams_per_kg.extend(row.moles_per_kg.iter().map(grams));
            row.reach_the_lowest_freezing_point();
            row.forms = row.lie_in_the_solution();
        }
        file
    })
}

/// The salts whose curves stand in [`crate::crystallisation`] with their
/// sources. Ammonium chloride is left to the brine database.
fn measured_curves() -> impl Iterator<Item = Row> {
    crate::crystallisation::CURVES
        .iter()
        .filter(|curve| curve.runtime_admitted && curve.salt != "NH4Cl")
        .map(|curve| Row {
            dissolves: curve.salt.to_string(),
            crystal: curve.salt.to_string(),
            ions: [curve.cation, curve.anion]
                .map(|(ion, count)| (ion.to_string(), count))
                .to_vec(),
            waits_for_a_seed: false,
            takes_up_water: 0.0,
            grams_per_kg: curve.points.iter().map(|(c, g)| (*c, 10.0 * g)).collect(),
            moles_per_kg: Vec::new(),
            source: curve.source.to_string(),
            also_from: None,
            steps_from: None,
            then: Vec::new(),
            forms: Vec::new(),
        })
}

/// The works the numbers were read from.
pub fn sources() -> &'static [Source] {
    &file().source
}

pub fn rows() -> &'static [Row] {
    &file().salt
}

/// All of them, and the salts whose solutions the aqueous engine keeps: for a
/// melt that is stronger than it reaches.
pub fn rows_for_melts() -> impl Iterator<Item = &'static Row> {
    rows().iter().chain(&file().beside)
}

/// The row for a solid, dry or with its crystal water.
pub fn row_for(solid: &str) -> Option<&'static Row> {
    rows().iter().find(|row| row.is_a_form(solid))
}

pub fn molecules() -> &'static [Molecule] {
    &file().molecule
}

/// Whether a solid dissolves whole and by its measured curve alone.
pub fn is_molecule(key: &str) -> bool {
    match molecules().iter().find(|row| row.dissolves == key) {
        Some(row) => !row.held_by_the_engine,
        None => {
            row_for(key).is_none()
                && crate::organic_solid_solubility::g_per_100_ml(key, 293.15).is_some()
        }
    }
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
/// The hottest a curve of a salt is carried on to, C.
const HOTTEST_C: f64 = 150.0;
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
pub fn crystal_water(solid: &str) -> f64 {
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

    fn lie_in_the_solution(&self) -> Vec<Form> {
        let mut forms: Vec<Form> = std::iter::once(&self.crystal)
            .chain(self.then.iter().map(|(_, drier)| drier))
            .map(|solid| Form {
                solid: solid.clone(),
                until_k: self.melts_k(solid),
            })
            .collect();
        for (form, (celsius, _)) in forms.iter_mut().zip(&self.then) {
            form.until_k = celsius + ZERO_CELSIUS_K;
        }
        let driest = &forms[forms.len() - 1].solid;
        if self.has_a_dry_form() && crystal_water(&self.dissolves) < crystal_water(driest) {
            forms.push(Form {
                solid: self.dissolves.clone(),
                until_k: f64::INFINITY,
            });
        }
        forms
    }

    /// Whether the salt without water comes out of its solution. It does not
    /// where the crystal gives off acid before it is dry.
    pub(crate) fn has_a_dry_form(&self) -> bool {
        crystal_water(&self.dissolves) <= 0.0
            && !crate::acid_nitrates::gives_off_acid(&self.crystal)
    }

    /// Whether this is the salt, dry or with any of its crystal waters.
    pub fn is_a_form(&self, solid: &str) -> bool {
        self.dissolves == solid
            || self.crystal == solid
            || self.then.iter().any(|(_, drier)| drier == solid)
    }

    /// Where the hydrate melts: at its melting point, or where the saturated
    /// solution has no more water for the salt than the crystal has, whichever
    /// is reached first.
    fn melts_k(&self, hydrate: &str) -> f64 {
        let brings = crystal_water(hydrate) * WATER_MOLAR_MASS_G_PER_MOL;
        if brings <= 0.0 {
            return f64::INFINITY;
        }
        let melts = species::lookup_key(hydrate)
            .and_then(|data| data.transitions?.melting_k)
            .unwrap_or(f64::INFINITY);
        let as_wet = 1000.0 * self.dry_g_per_mol() / brings;
        let enough = |kelvin: f64| self.grams_per_kg_at(kelvin) >= as_wet;
        (0..=HOTTEST_C as u32)
            .map(|celsius| f64::from(celsius) + ZERO_CELSIUS_K)
            .find(|kelvin| enough(*kelvin))
            .map_or(f64::INFINITY, |kelvin| {
                // Between that degree and the one before.
                let (mut low, mut high) = (kelvin - 1.0, kelvin);
                for _ in 0..40 {
                    let middle = 0.5 * (low + high);
                    if enough(middle) {
                        high = middle;
                    } else {
                        low = middle;
                    }
                }
                high
            })
            .min(melts)
    }

    /// Where the crystal melts in its own water, K; infinite where it has none
    /// or keeps it.
    pub fn crystal_melts_at(&self) -> f64 {
        self.forms[0].until_k
    }

    /// The temperature of the last reading, K.
    pub(crate) fn read_to_k(&self) -> f64 {
        self.grams_per_kg[self.grams_per_kg.len() - 1].0 + ZERO_CELSIUS_K
    }

    /// What crystallises at `kelvin`: the hydrate up to where it melts, the
    /// drier solid that is on the shelf above that, or nothing.
    fn crystal_at(&self, kelvin: f64) -> Option<&str> {
        let here = self.form_at(kelvin)?;
        Some(&self.forms[here].solid)
    }

    fn form_at(&self, kelvin: f64) -> Option<usize> {
        self.forms.iter().position(|form| kelvin < form.until_k)
    }

    /// The share of a hydrate that crystallises at `kelvin`. A solution that
    /// its crystals warm to their melting point rests there with part of them
    /// out; [`MELTING_SPAN_K`] below it is where that part is found.
    pub(crate) fn share_out(&self, kelvin: f64) -> f64 {
        self.form_at(kelvin).map_or(1.0, |here| {
            ((self.forms[here].until_k - kelvin) / MELTING_SPAN_K).min(1.0)
        })
    }

    /// The crystals of this salt, from the wettest to the driest.
    pub(crate) fn solids(&self) -> impl Iterator<Item = &str> {
        self.forms.iter().map(|form| form.solid.as_str())
    }

    /// Moles of each of [`Self::solids`] that lie at rest at `kelvin` where
    /// there are `salt` moles of the salt and `water` of water in all; the rest
    /// is dissolved. Beside a solution lies the one crystal that belongs to the
    /// temperature. Where the water does not reach for that, it is shared by
    /// two neighbours and no solution is left.
    pub(crate) fn at_rest(&self, salt: f64, water: f64, kelvin: f64) -> Vec<f64> {
        let holds = self.grams_per_kg_at(kelvin) / 1000.0 * WATER_MOLAR_MASS_G_PER_MOL
            / self.dry_g_per_mol();
        let waters: Vec<f64> = self.solids().map(crystal_water).collect();
        let from = |here: usize| {
            let mut lies = vec![0.0; waters.len()];
            let over = salt - holds * water;
            if here >= waters.len() || over <= 0.0 {
                return lies;
            }
            if water >= waters[here] * salt {
                let gains = 1.0 - holds * waters[here];
                lies[here] = if gains > 0.0 {
                    (over / gains).min(salt)
                } else {
                    salt
                };
                return lies;
            }
            let split = (here + 1..waters.len()).find(|drier| waters[*drier] * salt <= water);
            if let Some(drier) = split {
                let wet = (water - waters[drier] * salt) / (waters[drier - 1] - waters[drier]);
                lies[drier - 1] = wet;
                lies[drier] = salt - wet;
            }
            lies
        };
        let Some(here) = self.form_at(kelvin) else {
            return vec![0.0; waters.len()];
        };
        let share = self.share_out(kelvin);
        let mut lies = from(here);
        if share < 1.0 {
            for (lies, next) in lies.iter_mut().zip(from(here + 1)) {
                *lies = share * *lies + (1.0 - share) * next;
            }
        }
        lies
    }

    /// Grams of the dry salt in a kilogram of water. Colder than measured the
    /// first reading stands. Hotter, ln s runs on with 1/T at the slope the
    /// curve ended with, or at that of the whole curve if it is gentler.
    ///
    /// That slope is a hydrate's. A salt that has hydrates gives off heat as
    /// it dissolves dry, so once the last of them has given way it dissolves
    /// no better for being hotter: the curve runs level from there.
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
        let last = points[points.len() - 1];
        let celsius = (kelvin - ZERO_CELSIUS_K).max(points[0].0);
        if celsius > last.0 {
            let per_k = |t: f64| 1.0 / (t + ZERO_CELSIUS_K);
            let slope = |from: (f64, f64)| (last.1 / from.1).ln() / (per_k(from.0) - per_k(last.0));
            let end = slope(points[points.len() - 2]);
            let runs_on = end.min(slope(points[0]).max(0.0));
            let dry_from = match self.forms.as_slice() {
                [.., hydrate, _] => hydrate.until_k - ZERO_CELSIUS_K,
                _ => f64::INFINITY,
            };
            let kelvin_inverse = per_k(celsius.min(HOTTEST_C).min(dry_from).max(last.0));
            return last.1 * (runs_on * (per_k(last.0) - kelvin_inverse)).exp();
        }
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

    /// Grams of the dry salt in a kilogram of water beside `solid`, one of its
    /// two forms. Without a crystal of the hydrate to begin with, a salt that
    /// waits for one dissolves as far as its dry solid does: by the readings
    /// above the melting point of the hydrate, carried on into the cold.
    fn grams_beside(&self, vessel: &Vessel, solid: &str) -> f64 {
        let kelvin = vessel.temperature.0;
        let of_the_dry_salt = self.waits_for_a_seed
            && solid == self.dissolves
            && kelvin < self.crystal_melts_at()
            && !holds(vessel, &self.crystal);
        if !of_the_dry_salt {
            return self.grams_per_kg_at(kelvin);
        }
        let above = |reading: &&(f64, f64)| reading.0 + ZERO_CELSIUS_K >= self.crystal_melts_at();
        let mut dry = self.grams_per_kg.iter().filter(above);
        let (Some((t0, g0)), Some((t1, g1))) = (dry.next(), dry.next()) else {
            return f64::INFINITY;
        };
        g0 * (g1 / g0).powf((kelvin - ZERO_CELSIUS_K - t0) / (t1 - t0))
    }

    /// Whether the crystals this salt comes out as have something to grow on,
    /// or need nothing.
    fn can_begin(&self, vessel: &Vessel) -> bool {
        !self.waits_for_a_seed
            || self
                .crystal_at(vessel.temperature.0)
                .is_some_and(|crystal| holds(vessel, crystal))
    }

    /// Moles of the salt that the ions in solution make up.
    pub fn dissolved_moles(&self, vessel: &Vessel) -> f64 {
        self.ions
            .iter()
            .map(|(ion, count)| {
                let all = in_solution(vessel, ion)
                    + hydrolysed(vessel, ion)
                    + split_by_water(vessel, ion);
                (all - from_its_base(vessel, ion)).max(0.0) / count
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Grams of water that went into the ions of what is dissolved. The table
    /// counts it as water: sulfide stands there as HS- and OH-.
    pub fn water_in_the_ions_g(&self, vessel: &Vessel) -> f64 {
        let split: f64 = self
            .ions
            .iter()
            .filter(|(ion, _)| ion != "OH-")
            .map(|(ion, _)| hydrolysed(vessel, ion) + split_by_water(vessel, ion))
            .sum();
        (self.dissolved_moles(vessel) * self.takes_up_water + split) * WATER_MOLAR_MASS_G_PER_MOL
    }

    /// Moles of the dry salt that the water there now holds, beside `solid`.
    fn held_by_the_water(&self, vessel: &Vessel, solid: &str) -> f64 {
        let holds = vessel.crystal_limits.of(self) * self.grams_beside(vessel, solid) / 1000.0;
        holds * (water_g(vessel) + self.water_in_the_ions_g(vessel)) / self.dry_g_per_mol()
    }

    /// Moles of `solid`, a form of this salt, that can still go in (positive)
    /// or have to come out (negative) for the solution to be just saturated.
    /// The water a hydrate brings or takes is part of the reckoning.
    fn moles_to_saturation(&self, vessel: &Vessel, solid: &str) -> f64 {
        let holds = vessel.crystal_limits.of(self) * self.grams_beside(vessel, solid) / 1000.0;
        if holds.is_infinite() {
            return f64::INFINITY;
        }
        let dry = self.dry_g_per_mol();
        let brings = crystal_water(solid) * WATER_MOLAR_MASS_G_PER_MOL;
        let dissolved = self.dissolved_moles(vessel);
        // The table counts all the water that is not the crystal's.
        let taken = self.water_in_the_ions_g(vessel);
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

fn solid_moles(vessel: &Vessel, solid: &str) -> f64 {
    let of_it = |p: &&crate::vessel::Portion| p.phase == Phase::Solid && p.species.0 == solid;
    let moles = vessel.contents.iter().filter(of_it).map(|p| p.moles.0);
    moles.sum()
}

fn holds(vessel: &Vessel, solid: &str) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.phase == Phase::Solid && p.moles.0 > TRACE && p.species.0 == solid)
}

/// Says which crystals a solution has too much for and nothing to begin on.
pub fn waiting_for_a_seed(vessel: &Vessel) -> Vec<Event> {
    if water_g(vessel) <= 0.0 {
        return Vec::new();
    }
    rows()
        .iter()
        .filter(|row| !row.can_begin(vessel))
        .filter_map(|row| {
            let crystal = row.crystal_at(vessel.temperature.0)?;
            let dissolved = row.dissolved_moles(vessel);
            let excess = -row.moles_to_saturation(vessel, crystal);
            (dissolved > TRACE && excess > 0.01 * dissolved).then(|| Event::Supersaturated {
                vessel: vessel.id,
                species: SpeciesId::new(crystal),
                dissolved: Moles(dissolved),
                capacity: Moles(row.held_by_the_water(vessel, crystal)),
            })
        })
        .collect()
}

/// One step tells once what became of a solid: what came out and went back in
/// before the solution was at rest is not told.
pub fn tell_once(events: &mut Vec<Event>) {
    let forms = |row: &'static Row| {
        let lie_there = row.forms.iter().map(|form| &form.solid);
        lie_there.chain([&row.dissolves])
    };
    for solid in rows().iter().flat_map(forms) {
        let came_out = |event: &Event| match event {
            Event::Precipitated { species, moles, .. } if species.0 == *solid => Some(moles.0),
            Event::Dissolved { species, moles, .. } if species.0 == *solid => Some(-moles.0),
            _ => None,
        };
        let told: Vec<f64> = events.iter().filter_map(came_out).collect();
        if !(told.iter().any(|moles| *moles > 0.0) && told.iter().any(|moles| *moles < 0.0)) {
            continue;
        }
        let net: f64 = told.iter().sum();
        let mut left = Some(Moles(net.abs())).filter(|moles| moles.0 > TRACE);
        events.retain_mut(|event| {
            if !came_out(event).is_some_and(|moles| moles * net > 0.0) {
                return came_out(event).is_none();
            }
            if let (Event::Precipitated { moles, .. } | Event::Dissolved { moles, .. }, Some(net)) =
                (event, left.take())
            {
                *moles = net;
                return true;
            }
            false
        });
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
        booked + vessel.free_hydroxide + paired_hydroxide(vessel)
    } else {
        booked
    }
}

/// Hydroxide that stands paired with the metal of a strong base, as BaOH+: in
/// the inventory as base, but not free. A pair has one to each metal ion.
fn paired_hydroxide(vessel: &Vessel) -> f64 {
    const PAIR: [&str; 3] = ["Ca+2", "Sr+2", "Ba+2"];
    let metal: f64 = PAIR.iter().map(|ion| in_solution(vessel, ion)).sum();
    let base = in_solution(vessel, species::BASE_EQUIVALENTS);
    (base - vessel.free_hydroxide).clamp(0.0, metal)
}

/// The ion of which water makes two out of this one, Cr2O7-2 + H2O = 2 HCrO4-,
/// for the anions of the table.
pub(crate) fn half_with_water(ion: &str) -> Option<&'static str> {
    static HALVES: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    HALVES
        .get_or_init(|| {
            let mut found: Vec<(&'static str, &'static str)> = Vec::new();
            for (ion, _) in rows().iter().flat_map(|row| &row.ions) {
                let whole = species::lookup_key(ion)
                    .and_then(|data| crate::stoich::parse_formula(data.formula).ok());
                let Some(whole) = whole.filter(|whole| whole.charge <= -2.0) else {
                    continue;
                };
                let mut wanted = whole.counts.clone();
                *wanted.entry("H".to_string()).or_insert(0.0) += 2.0;
                *wanted.entry("O".to_string()).or_insert(0.0) += 1.0;
                wanted.values_mut().for_each(|count| *count /= 2.0);
                let known = species::all_species();
                let half = known.iter().find(|data| {
                    data.standard_phase == Phase::Aqueous
                        && crate::stoich::parse_formula(data.formula).is_ok_and(|half| {
                            2.0 * half.charge == whole.charge && half.counts == wanted
                        })
                });
                found.extend(half.map(|half| (ion.as_str(), half.key)));
            }
            found
        })
        .iter()
        .find(|(whole, _)| *whole == ion)
        .map(|(_, half)| *half)
}

/// Moles of `ion` that stand in the solution as two halves. They crystallise
/// as the ion: a dichromate solution is a fifth hydrogen chromate.
fn split_by_water(vessel: &Vessel, ion: &str) -> f64 {
    half_with_water(ion).map_or(0.0, |half| in_solution(vessel, half) / 2.0)
}

/// The acid an anion turns into by taking a proton from water, for the anions
/// of the table. Hydroxide itself has none.
pub(crate) fn conjugate_acid(ion: &str) -> Option<&'static str> {
    static ACIDS: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    ACIDS
        .get_or_init(|| {
            let formula = |key: &str| {
                let data = species::lookup_key(key)?;
                crate::stoich::parse_formula(data.formula).ok()
            };
            let known = species::all_species();
            let mut found: Vec<(&'static str, &'static str)> = Vec::new();
            for (ion, _) in rows().iter().flat_map(|row| &row.ions) {
                if ion == "OH-" || found.iter().any(|(known, _)| known == ion) {
                    continue;
                }
                let Some(base) = formula(ion).filter(|base| base.charge < 0.0) else {
                    continue;
                };
                let mut wanted = base.counts.clone();
                *wanted.entry("H".to_string()).or_insert(0.0) += 1.0;
                let acid = known.iter().find(|data| {
                    data.standard_phase == Phase::Aqueous
                        && crate::stoich::parse_formula(data.formula).is_ok_and(|acid| {
                            acid.charge == base.charge + 1.0 && acid.counts == wanted
                        })
                });
                found.extend(acid.map(|acid| (ion.as_str(), acid.key)));
            }
            found
        })
        .iter()
        .find(|(base, _)| *base == ion)
        .map(|(_, acid)| *acid)
}

/// Moles of `ion` that stand in the solution as its acid beside the hydroxide
/// they made, PO4-3 + H2O = HPO4-2 + OH-. They crystallise as the ion.
fn hydrolysed(vessel: &Vessel, ion: &str) -> f64 {
    conjugate_acid(ion).map_or(0.0, |acid| {
        in_solution(vessel, acid).min(in_solution(vessel, species::BASE_EQUIVALENTS))
    })
}

/// Moles of `ion` that water made of the base of another salt. Hydrogen
/// phosphate beside as much hydroxide is trisodium phosphate, not disodium.
fn from_its_base(vessel: &Vessel, ion: &str) -> f64 {
    rows()
        .iter()
        .flat_map(|row| &row.ions)
        .find(|(base, _)| conjugate_acid(base) == Some(ion))
        .map_or(0.0, |(base, _)| hydrolysed(vessel, base))
}

/// The hydroxide a solver has measured is in the inventory as base
/// equivalents, and goes with them.
fn withdraw_hydroxide(vessel: &mut Vessel, moles: f64) {
    let base = moles.min(vessel.free_hydroxide + paired_hydroxide(vessel));
    vessel.free_hydroxide = (vessel.free_hydroxide - base).max(0.0);
    for (key, moles) in [(species::BASE_EQUIVALENTS, base), ("OH-", moles - base)] {
        vessel.withdraw_phase(&SpeciesId::new(key), Moles(moles), Phase::Aqueous);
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
    let there = solid_moles(vessel, solid);
    // Beside ice and its own saturated solution the salt rests.
    if crate::cryohydrate::holds_solid(vessel, solid) {
        return Some(there);
    }
    // Each form brings its own water. Its saturation amount is measured
    // against the same starting solution, so subtract each drier form's
    // share of that original capacity, never a share of the remainder.
    let mut remaining = 1.0;
    let its = row.forms.iter().position(|form| form.solid == solid);
    for drier in its.map_or(&[][..], |its| &row.forms[its + 1..]) {
        let moles = solid_moles(vessel, &drier.solid);
        if moles > 0.0 {
            let whole = row.moles_to_saturation(vessel, &drier.solid);
            if moles >= whole {
                return Some(there);
            }
            remaining -= moles / whole;
            if remaining <= 0.0 {
                return Some(there);
            }
        }
    }
    let room = remaining * row.moles_to_saturation(vessel, solid).max(0.0);
    let room = past_rest(room, AT_REST * row.dissolved_moles(vessel));
    Some((there - room).max(0.0))
}

/// Whether some of this solid lies in a solution that could hold more of it.
pub fn has_room_for_more(vessel: &Vessel, solid: &str) -> bool {
    holds(vessel, solid)
        && undissolvable_moles(vessel, solid).is_some_and(|stays| {
            let there: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Solid && p.species.0 == solid)
                .map(|p| p.moles.0)
                .sum();
            stays < there
        })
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
        Phase::Solid => row.is_a_form(&p.species.0),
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

/// Crystals that have come out of a solution: the solid and how much of it,
/// less than nothing for a dry salt that has turned into its hydrate.
#[derive(Debug, Clone, PartialEq)]
pub struct Crystals {
    pub solid: SpeciesId,
    pub moles: Moles,
}

impl Crystals {
    pub fn event(self, vessel: VesselId) -> Event {
        let (species, moles) = (self.solid, self.moles.0);
        if moles < 0.0 {
            return Event::Dissolved {
                vessel,
                species,
                moles: Moles(-moles),
            };
        }
        Event::Precipitated {
            vessel,
            species,
            moles: Moles(moles),
            dry: false,
        }
    }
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
            let of_it = |out: &Crystals| row.is_a_form(&out.solid.0);
            let partly_out = row.share_out(settled.temperature.0) < 1.0;
            if partly_out || !crystals.iter().chain(&more).any(of_it) {
                continue;
            }
            let solubility = row.grams_per_kg_at(settled.temperature.0) / 1000.0;
            let dissolved = row.dissolved_moles(settled);
            let taken = row.water_in_the_ions_g(settled);
            let strength = dissolved * row.dry_g_per_mol() / (water + taken);
            let off = strength / solubility;
            if (off - 1.0).abs() < SETTLED || !off.is_finite() || off <= 0.0 {
                continue;
            }
            // The last crystal may have melted and then dissolved completely.
            // Its undersaturated solution places no constraint on the curve.
            // Treating it as saturated raises the limit in the next, colder
            // thermal trial and can prevent the seed from growing there.
            if off < 1.0 && !row.forms.iter().any(|form| holds(settled, &form.solid)) {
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
        let wanted = moles * count;
        if ion == "OH-" {
            withdraw_hydroxide(vessel, wanted);
            continue;
        }
        let missing = (wanted - in_solution(vessel, ion)).clamp(0.0, hydrolysed(vessel, ion));
        if let Some(acid) = conjugate_acid(ion).filter(|_| missing > 0.0) {
            vessel.withdraw_phase(&SpeciesId::new(acid), Moles(missing), Phase::Aqueous);
            let base = SpeciesId::new(species::BASE_EQUIVALENTS);
            vessel.withdraw_phase(&base, Moles(missing), Phase::Aqueous);
            vessel.free_hydroxide = (vessel.free_hydroxide - missing).max(0.0);
            vessel.deposit(SpeciesId::new("water"), Moles(missing), Phase::Liquid);
        }
        let split =
            (wanted - missing - in_solution(vessel, ion)).clamp(0.0, split_by_water(vessel, ion));
        if let Some(half) = half_with_water(ion).filter(|_| split > 0.0) {
            vessel.withdraw_phase(&SpeciesId::new(half), Moles(2.0 * split), Phase::Aqueous);
            vessel.deposit(SpeciesId::new("water"), Moles(split), Phase::Liquid);
        }
        vessel.withdraw_phase(
            &SpeciesId::new(ion),
            Moles(wanted - missing - split),
            Phase::Aqueous,
        );
    }
    let water = SpeciesId::new("water");
    vessel.withdraw_phase(&water, Moles(moles * crystal_water(solid)), Phase::Liquid);
    if row.takes_up_water > 0.0 {
        vessel.deposit(water, Moles(moles * row.takes_up_water), Phase::Liquid);
    }
    let solid = SpeciesId::new(solid);
    vessel.deposit(solid.clone(), Moles(moles), Phase::Solid);
    book(out, solid, moles);
}

fn book(out: &mut Vec<Crystals>, solid: SpeciesId, moles: f64) {
    match out.iter_mut().find(|known| known.solid == solid) {
        Some(known) => known.moles.0 += moles,
        None => out.push(Crystals {
            solid,
            moles: Moles(moles),
        }),
    }
}

/// Whatever form of the salt lies in the solution becomes the one that the
/// solution would let out at this temperature.
fn become_what_lies_here(vessel: &mut Vessel, row: &Row, out: &mut Vec<Crystals>) {
    let kelvin = vessel.temperature.0;
    let Some(here) = row.form_at(kelvin) else {
        return;
    };
    for wetter in 0..here {
        // The one next to it goes over a little above its limit, bit by bit.
        let stays = if wetter + 1 == here {
            1.0 - (kelvin - row.forms[wetter].until_k) / MELTING_SPAN_K
        } else {
            0.0
        };
        let (wetter, drier) = (&row.forms[wetter].solid, &row.forms[here].solid);
        give_up_crystal_water(vessel, wetter, drier, stays.max(0.0), out);
    }
    for drier in here + 1..row.forms.len() {
        take_up_crystal_water(vessel, row, drier, here, out);
    }
}

/// A dry salt under its own saturated solution becomes the hydrate that the
/// solution would let out, as far as there is water for it.
fn take_up_crystal_water(
    vessel: &mut Vessel,
    row: &Row,
    drier: usize,
    here: usize,
    out: &mut Vec<Crystals>,
) {
    let (drier, hydrate) = (&row.forms[drier].solid, &row.forms[here].solid);
    let binds = crystal_water(hydrate) - crystal_water(drier);
    let there = solid_moles(vessel, drier);
    let at_rest = TRACE.max(AT_REST * (there + solid_moles(vessel, hydrate)));
    if there <= TRACE || !row.can_begin(vessel) || crate::cryohydrate::holds_solid(vessel, hydrate)
    {
        return;
    }
    // As if it had dissolved: what is then too much crystallises.
    let holds = vessel.crystal_limits.of(row) * row.grams_per_kg_at(vessel.temperature.0) / 1000.0;
    let brings = crystal_water(hydrate) * WATER_MOLAR_MASS_G_PER_MOL;
    let left = there - row.moles_to_saturation(vessel, drier).max(0.0);
    let own = row.dry_g_per_mol() + holds * crystal_water(drier) * WATER_MOLAR_MASS_G_PER_MOL;
    let stays_dry = row.dry_g_per_mol() - holds * brings;
    if stays_dry <= 0.0 {
        return;
    }
    let becomes = left * own / stays_dry;
    let water_for = 0.999 * water_g(vessel) / WATER_MOLAR_MASS_G_PER_MOL / binds;
    let moles = becomes.min(there).min(water_for) * row.share_out(vessel.temperature.0);
    // A last remainder that turns whole leaves nothing to look at again.
    if moles <= at_rest && moles < there {
        return;
    }
    let water = SpeciesId::new("water");
    vessel.withdraw_phase(&water, Moles(moles * binds), Phase::Liquid);
    turn(vessel, drier, hydrate, moles, out);
}

/// The other way round: a hydrate that lies in a solution warmer than its
/// limit becomes the drier solid that the solution would let out there, and
/// its water joins the rest. That takes heat, so the vessel rests there until
/// all of it has turned, [`MELTING_SPAN_K`] further up.
fn give_up_crystal_water(
    vessel: &mut Vessel,
    hydrate: &str,
    drier: &str,
    stays: f64,
    out: &mut Vec<Crystals>,
) {
    let there = solid_moles(vessel, hydrate);
    let all = there + solid_moles(vessel, drier);
    let moles = there - stays * all;
    if moles <= TRACE.max(AT_REST * all) {
        return;
    }
    let gives = crystal_water(hydrate) - crystal_water(drier);
    let water = SpeciesId::new("water");
    vessel.deposit(water, Moles(moles * gives), Phase::Liquid);
    turn(vessel, hydrate, drier, moles, out);
}

/// Two crystals of a salt that lie in one solution are neighbours: where there
/// is one between them, they turn into it, and the water of the wetter pays
/// for the drier. `here` is the wettest form there can be.
fn share_the_water(vessel: &mut Vessel, row: &Row, here: usize, out: &mut Vec<Crystals>) {
    let forms = row.forms.get(here..).unwrap_or_default();
    for wet in 0..forms.len() {
        for dry in (wet + 2..forms.len()).rev() {
            for between in wet + 1..dry {
                let [wet, between, dry] = [wet, between, dry].map(|at| forms[at].solid.as_str());
                let waters = [wet, between, dry].map(crystal_water);
                let (gives, takes) = (waters[0] - waters[1], waters[1] - waters[2]);
                let shares =
                    (solid_moles(vessel, wet) * gives).min(solid_moles(vessel, dry) * takes);
                if shares > TRACE {
                    turn(vessel, wet, between, shares / gives, out);
                    turn(vessel, dry, between, shares / takes, out);
                }
            }
        }
    }
}

/// One solid for another, mole for mole. Its water is the caller's.
fn turn(vessel: &mut Vessel, from: &str, to: &str, moles: f64, out: &mut Vec<Crystals>) {
    let (from, to) = (SpeciesId::new(from), SpeciesId::new(to));
    vessel.withdraw_phase(&from, Moles(moles), Phase::Solid);
    vessel.deposit(to.clone(), Moles(moles), Phase::Solid);
    book(out, from, -moles);
    book(out, to, moles);
}

/// Where a drier crystal takes the place of this one in the solution, K, if
/// that was measured.
pub(crate) fn gives_way_at(solid: &str) -> Option<f64> {
    let row = row_for(solid)?;
    let its = row.forms.iter().position(|form| form.solid == solid)?;
    let (celsius, _) = row.then.get(its)?;
    Some(celsius + ZERO_CELSIUS_K)
}

/// Whether this crystal, lying in water, becomes a drier one at its melting
/// point instead of melting ([`give_up_crystal_water`]).
pub(crate) fn dries_in_water(vessel: &Vessel, solid: &str) -> bool {
    let dries = |row: &Row| {
        let its = row.forms.iter().position(|form| form.solid == solid);
        its.is_some_and(|its| its + 1 < row.forms.len() && row.forms[its].until_k.is_finite())
    };
    water_g(vessel) > 0.0 && rows().iter().any(dries)
}

/// Whether a settled solution is past a measured limit: what has just
/// dissolved can make crystals with what was there. A hydrate that is partly
/// out at its melting point is at rest.
pub fn holds_too_much(vessel: &Vessel) -> bool {
    let mut probe = vessel.clone();
    probe.crystal_limits = Limits::default();
    crystallise(&mut probe).iter().any(|out| {
        row_for(&out.solid.0).is_some_and(|row| row.share_out(vessel.temperature.0) >= 1.0)
    })
}

/// Let everything crystallise that the water can no longer hold at the
/// vessel's temperature, salt by salt, the one furthest past its limit first.
/// Matter only; the heat is the caller's.
pub fn crystallise(vessel: &mut Vessel) -> Vec<Crystals> {
    crystallise_by(vessel, &rows().iter().collect::<Vec<_>>())
}

/// The same by the measured curves alone, also of the salts whose solutions
/// the aqueous engine keeps: for a reading where no engine is at hand.
pub(crate) fn crystallise_by_the_curves(vessel: &mut Vessel) -> Vec<Crystals> {
    crystallise_by(vessel, &rows_for_melts().collect::<Vec<_>>())
}

fn crystallise_by(vessel: &mut Vessel, rows: &[&'static Row]) -> Vec<Crystals> {
    let mut out: Vec<Crystals> = Vec::new();
    if water_g(vessel) <= 0.0 {
        return out;
    }
    for row in rows {
        become_what_lies_here(vessel, row, &mut out);
    }
    let mut loose: Vec<Crystals> = Vec::new();
    // A solution only just past the band lets out a share of it all. Taken
    // here and not salt by salt below: crystals that drink water push the
    // other salts, and a share each would end anywhere in the band.
    let mut as_it_was: Option<(Vessel, f64)> = None;
    let mut partly_out: Vec<&str> = Vec::new();
    for round in 0..rows.len() {
        let worst = rows
            .iter()
            .copied()
            .filter(|row| !partly_out.contains(&row.dissolves.as_str()))
            .filter(|row| row.can_begin(vessel))
            .filter_map(|row| {
                let crystal = row.crystal_at(vessel.temperature.0)?;
                let dissolved = row.dissolved_moles(vessel);
                if dissolved <= TRACE || crate::cryohydrate::holds_solid(vessel, crystal) {
                    return None;
                }
                // Of all the crystals there could be, those that are out count.
                let share = row.share_out(vessel.temperature.0);
                let all = -row.moles_to_saturation(vessel, crystal);
                let excess = all * share - solid_moles(vessel, crystal) * (1.0 - share);
                (excess > TRACE.max(AT_REST * dissolved))
                    .then(|| (row, excess.min(dissolved), dissolved, crystal))
            })
            .max_by(|a, b| (a.1 / a.2).total_cmp(&(b.1 / b.2)));
        let Some((row, excess, dissolved, crystal)) = worst else {
            break;
        };
        if round == 0 {
            let share = past_rest(excess, TRACE.max(AT_REST * dissolved)) / excess;
            as_it_was = (share < 1.0).then(|| (vessel.clone(), share));
        }
        if row.share_out(vessel.temperature.0) < 1.0 {
            partly_out.push(&row.dissolves);
        }
        // Not more than the water that has to go along.
        let water = 0.999 * water_g(vessel) / WATER_MOLAR_MASS_G_PER_MOL;
        let along = crystal_water(crystal);
        if excess * along <= water {
            come_out(vessel, row, crystal, excess, &mut loose);
            continue;
        }
        // The crystals drink the solution dry, all but a last drop. The water
        // goes to them and to the next drier ones, as far as it reaches.
        let holds = vessel.crystal_limits.of(row) * row.grams_per_kg_at(vessel.temperature.0)
            / 1000.0
            * 0.001
            * water_g(vessel);
        let salt = row.dissolved_moles(vessel) - holds / row.dry_g_per_mol();
        let its = row.forms.iter().position(|form| form.solid == crystal);
        let (mut wet, mut waters) = (crystal, along);
        let mut shared = None;
        for form in row.forms.iter().skip(its.map_or(usize::MAX, |its| its + 1)) {
            let fewer = crystal_water(&form.solid);
            let of_the_wet = (water - fewer * salt) / (waters - fewer);
            if of_the_wet >= 0.0 {
                shared = Some((of_the_wet.min(salt), form.solid.as_str()));
                break;
            }
            (wet, waters) = (form.solid.as_str(), fewer);
        }
        match shared {
            Some((of_the_wet, drier)) => {
                come_out(vessel, row, wet, of_the_wet, &mut loose);
                come_out(vessel, row, drier, salt - of_the_wet, &mut loose);
                share_the_water(vessel, row, its.unwrap_or(0), &mut loose);
            }
            // The shelf has nothing drier.
            None => {
                come_out(vessel, row, wet, water / waters, &mut loose);
                break;
            }
        }
    }
    // Crystals that turned into others are taken as they are.
    let only_out = loose.iter().all(|all| all.moles.0 > 0.0);
    if let Some((before, share)) = as_it_was.filter(|_| only_out) {
        *vessel = before;
        for all in std::mem::take(&mut loose) {
            if let Some(row) = rows.iter().find(|row| row.is_a_form(&all.solid.0)) {
                let moles = all.moles.0 * share;
                come_out(vessel, row, &all.solid.0, moles, &mut loose);
            }
        }
    }
    for some in loose {
        book(&mut out, some.solid, some.moles.0);
    }
    out
}

#[cfg(test)]
mod tests {
    /// At rest within the band, all of it well past it, and no jump between.
    #[test]
    fn what_moves_past_the_resting_band_begins_at_nothing() {
        let band = 2e-3;
        assert_eq!(past_rest(band, band), 0.0);
        assert!(past_rest(1.001 * band, band) < 0.002 * band);
        assert_eq!(past_rest(2.0 * band, band), 2.0 * band);
        assert_eq!(past_rest(1.0, band), 1.0);
        // The first crystal in pure water: nothing is dissolved yet.
        assert_eq!(past_rest(1.0, 0.0), 1.0);
        // What is left over rests.
        for tenth in 11..20 {
            let excess = 0.1 * f64::from(tenth) * band;
            let left = excess - past_rest(excess, band);
            assert!((0.0..=band).contains(&left), "{left}");
        }
    }

    /// Only where the registry has the half; sulfate has none.
    #[test]
    fn water_splits_dichromate_and_nothing_else_of_the_table() {
        let split: Vec<_> = rows()
            .iter()
            .flat_map(|row| &row.ions)
            .filter_map(|(ion, _)| half_with_water(ion).map(|half| (ion.as_str(), half)))
            .collect();
        assert_eq!(split, [("Cr2O7-2", "HCrO4-")]);
    }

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
            for form in &row.forms {
                let solid = &form.solid;
                let crystal =
                    species::lookup_key(solid).unwrap_or_else(|| panic!("{solid} unknown"));
                let water = crystal_water(solid) * WATER_MOLAR_MASS_G_PER_MOL;
                assert!(
                    (crystal.molar_mass - water - dry).abs() < 0.05,
                    "{name} is not {solid} without its water",
                );
            }
            for pair in row.forms.windows(2) {
                let [wetter, drier] = [&pair[0], &pair[1]].map(|form| crystal_water(&form.solid));
                assert!(drier < wetter, "{name}: {drier} waters after {wetter}");
                assert!(pair[1].until_k >= pair[0].until_k, "{name}: transitions");
            }
            for (celsius, solid) in &row.then {
                let read = row.grams_per_kg.iter().any(|(at, _)| at == celsius);
                assert!(read, "{solid}: no solubility where it takes over");
            }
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

    /// With too little water for the crystal it would let out, a solution
    /// leaves two neighbours, and no dry salt as long as the drier one can hold
    /// all the water there is.
    #[test]
    fn scarce_water_is_shared_by_neighbouring_crystals() {
        for (dry_salt, expected) in [
            (
                0.0,
                [
                    ("cobalt_nitrate_hexahydrate", 1.0 / 3.0),
                    ("Co(NO3)2·3H2O", 2.0 / 3.0),
                ],
            ),
            (0.5, [("Co(NO3)2·3H2O", 4.0 / 3.0), ("Co(NO3)2", 1.0 / 6.0)]),
        ] {
            let mut vessel = solution(&[("Co+2", 1.0), ("NO3-", 2.0)], 20.0);
            let water = SpeciesId::new("water");
            let there = water_g(&vessel) / WATER_MOLAR_MASS_G_PER_MOL;
            vessel.withdraw_phase(&water, Moles(there - 4.0), Phase::Liquid);
            vessel.deposit(SpeciesId::new("Co(NO3)2"), Moles(dry_salt), Phase::Solid);
            crystallise(&mut vessel);
            for (solid, moles) in expected {
                let got = solid_moles(&vessel, solid);
                assert!((got - moles).abs() < 0.01, "{dry_salt} {solid}: {got}");
            }
        }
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
            (grams / water - 0.2442).abs() < 1e-3,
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

    /// The readings of copper(II) nitrate end at 80 C. International Critical
    /// Tables vol. IV has 13.28 mol/kg at 100 C, which is not in the table.
    #[test]
    fn a_curve_runs_on_past_its_last_reading() {
        let row = row_for("Cu(NO3)2").unwrap();
        let moles =
            |celsius: f64| row.grams_per_kg_at(ZERO_CELSIUS_K + celsius) / row.dry_g_per_mol();
        assert!((moles(100.0) / 13.28 - 1.0).abs() < 0.1, "{}", moles(100.0));
        assert_eq!(moles(HOTTEST_C), moles(HOTTEST_C + 50.0));
    }

    /// Most of the phosphate of a trisodium phosphate solution can be hydrogen
    /// phosphate and hydroxide, and the crystals take both back.
    #[test]
    fn a_salt_of_a_weak_acid_is_counted_with_what_water_made_of_it() {
        let mut vessel = solution(
            &[
                ("Na+", 0.6),
                ("PO4-3", 0.05),
                ("HPO4-2", 0.15),
                (species::BASE_EQUIVALENTS, 0.15),
            ],
            20.0,
        );
        let row = row_for("Na3PO4").unwrap();
        assert!((row.dissolved_moles(&vessel) - 0.2).abs() < 1e-9);
        // Hydrogen phosphate can find sodium for crystals of its own.
        let out: f64 = crystallise(&mut vessel).iter().map(|c| c.moles.0).sum();
        let of = |ion: &str| in_solution(&vessel, ion);
        assert!((of("PO4-3") + of("HPO4-2") + out - 0.2).abs() < 1e-9);
        let charge = of("Na+") - 3.0 * of("PO4-3") - 2.0 * of("HPO4-2");
        assert!((charge - of(species::BASE_EQUIVALENTS)).abs() < 1e-9);
        assert!(of("HPO4-2") < 0.15 && out > 0.05, "{out}");
    }

    /// Green vitriol loses its water in steps: seven, four, one, and takes it
    /// up again. The other forms are gone, or as much of them is left as the
    /// solution has room for.
    #[test]
    fn a_salt_goes_through_all_its_crystals() {
        let mut vessel = solution(&[("Fe+2", 0.1), ("SO4-2", 0.1)], 25.0);
        vessel.deposit(SpeciesId::new("FeSO4·7H2O"), Moles(1.0), Phase::Solid);
        for (celsius, lies_there) in [
            (50.0, "FeSO4·7H2O"),
            (60.0, "FeSO4·4H2O"),
            (80.0, "FeSO4·H2O"),
            (60.0, "FeSO4·4H2O"),
            (80.0, "FeSO4·H2O"),
            (25.0, "FeSO4·7H2O"),
        ] {
            vessel.temperature = Kelvin(ZERO_CELSIUS_K + celsius);
            crystallise(&mut vessel);
            for form in &row_for("FeSO4").unwrap().forms {
                let stays = undissolvable_moles(&vessel, &form.solid).unwrap() > 1e-2;
                let should = form.solid == lies_there;
                assert_eq!(stays, should, "{celsius}: {:?}", vessel.contents);
            }
        }
        let salt = dissolved_and_solid(&vessel, "FeSO4");
        assert!((salt - 1.1).abs() < 1e-9, "{salt}");
    }

    fn dissolved_and_solid(vessel: &Vessel, salt: &str) -> f64 {
        let row = row_for(salt).unwrap();
        let solids = row
            .forms
            .iter()
            .map(|form| solid_moles(vessel, &form.solid));
        row.dissolved_moles(vessel) + solids.sum::<f64>()
    }

    /// At 20 °C the table gives 2.88 mol MgSO4 per kg of water. Count
    /// the water each crystal releases independently of the allocation.
    #[test]
    fn several_hydrates_share_one_saturation_limit() {
        for (initial, dry, mono, hexa, saturated) in [
            (0.0, 0.07, 0.08, 0.5, true),
            (0.1, 0.10, 0.12, 0.5, true),
            (0.1, 0.03, 0.04, 0.05, false),
        ] {
            let mut vessel = solution(&[("Mg+2", initial), ("SO4-2", initial)], 20.0);
            let solids = [("MgSO4·6H2O", hexa), ("MgSO4·H2O", mono), ("MgSO4", dry)];
            for (key, moles) in solids {
                vessel.deposit(SpeciesId::new(key), Moles(moles), Phase::Solid);
            }
            let [six, one, bare] = solids.map(|(key, moles)| {
                let stays = undissolvable_moles(&vessel, key).unwrap();
                assert!((0.0..=moles).contains(&stays));
                moles - stays
            });
            assert_eq!(bare, dry);
            let water_kg = 0.1 + (one + 6.0 * six) * WATER_MOLAR_MASS_G_PER_MOL / 1000.0;
            let molality = (initial + bare + one + six) / water_kg;
            if saturated {
                assert!((molality - 2.88).abs() < 1e-9, "{molality} mol/kg");
                if one < mono {
                    assert_eq!(six, 0.0);
                }
            } else {
                assert_eq!((one, six), (mono, hexa));
                assert!(molality < 2.88);
            }
        }
    }

    /// At the transition the dry salt and the crystal lie in one solution.
    /// Together they fill what room it has, once.
    #[test]
    fn both_forms_of_a_salt_share_one_room() {
        let with = |dry: f64| {
            let mut vessel = solution(&[("Li+", 2.9), ("Cl-", 2.9)], 98.2);
            vessel.deposit(SpeciesId::new("LiCl"), Moles(dry), Phase::Solid);
            vessel.deposit(SpeciesId::new("LiCl·H2O"), Moles(1.0), Phase::Solid);
            let goes =
                |key: &str| solid_moles(&vessel, key) - undissolvable_moles(&vessel, key).unwrap();
            (goes("LiCl"), goes("LiCl·H2O"))
        };
        let (none, all) = with(0.0);
        assert!(none == 0.0 && all > 0.1, "{all}");
        let (dry, rest) = with(0.05);
        assert!((dry - 0.05).abs() < 1e-9 && rest > 0.0 && rest < all);
        let (dry, rest) = with(1.0);
        assert!(dry > 0.05 && dry < all && rest == 0.0, "{dry} {rest}");
    }

    /// A hydrate in a solution warmer than its melting point becomes the dry
    /// salt and sets its water free, once and with nothing lost; right above
    /// the melting point only a share of it does.
    #[test]
    fn a_wet_hydrate_gives_up_its_water_where_it_would_melt() {
        let at = |celsius: f64| {
            let mut vessel = solution(&[("Li+", 0.1), ("Cl-", 0.1)], celsius);
            vessel.deposit(SpeciesId::new("LiCl·H2O"), Moles(1.0), Phase::Solid);
            crystallise(&mut vessel);
            let [wet, dry] = ["LiCl·H2O", "LiCl"].map(|key| solid_moles(&vessel, key));
            (vessel, wet, dry)
        };
        let (mut hot, wet, dry) = at(110.0);
        assert!(wet < 1e-9 && (dry - 1.0).abs() < 1e-9, "{wet} {dry}");
        assert!((water_g(&hot) - 100.0 - WATER_MOLAR_MASS_G_PER_MOL).abs() < 1e-6);
        assert!(crystallise(&mut hot).is_empty());

        let (_, wet, dry) = at(98.25);
        assert!((dry - 0.5).abs() < 0.02, "{wet} {dry}");

        let (_, wet, dry) = at(97.9);
        assert!(wet == 1.0 && dry == 0.0, "{wet} {dry}");
    }

    /// Cobalt vitriol goes over at 40.7 C. Hotter, the crystal with six waters
    /// comes out; colder, that one turns into the vitriol; and right at the
    /// transition part of it is out.
    #[test]
    fn a_hydrate_comes_out_only_below_its_melting_point() {
        let ions = [("Co+2", 0.6), ("SO4-2", 0.6)];
        let mut hot = solution(&ions, 70.0);
        let crystals = crystallise(&mut hot);
        assert_eq!(crystals.len(), 1);
        assert_eq!(crystals[0].solid.0, "CoSO4·6H2O");

        hot.temperature = Kelvin(ZERO_CELSIUS_K + 20.0);
        let turned = crystallise(&mut hot);
        let drier = solid_moles(&hot, "CoSO4·6H2O");
        assert!(drier < 1e-9, "{:?}", hot.contents);
        assert!(turned[0].moles.0 < 0.0, "{turned:?}");
        let vitriol = turned.iter().find(|c| c.solid.0 == "CoSO4·7H2O").unwrap();
        let left = row_for("CoSO4").unwrap().dissolved_moles(&hot);
        assert!((vitriol.moles.0 + left - 0.6).abs() < 1e-9);

        let out = |below: f64| {
            let mut vessel = solution(&ions, 0.0);
            vessel.temperature = Kelvin(ZERO_CELSIUS_K + 40.7 - below);
            crystallise(&mut vessel)
                .iter()
                .map(|c| c.moles.0)
                .sum::<f64>()
        };
        assert!(out(0.1) > 0.0 && out(0.1) < 0.3 * out(1.0));
    }

    #[test]
    fn a_dilute_solution_and_dry_salts_are_left_alone() {
        let mut dilute = solution(&[("K+", 0.01), ("ClO3-", 0.01)], 25.0);
        assert!(crystallise(&mut dilute).is_empty());
        let mut dry = Vessel::new(VesselId(0), "beaker");
        dry.deposit(SpeciesId::new("KClO3"), Moles(0.1), Phase::Solid);
        assert!(crystallise(&mut dry).is_empty());
    }

    /// What the last heat of a boil leaves: 47 mol/kg of charge, which no
    /// water holds.
    #[test]
    fn the_curves_take_the_salt_out_of_a_solution_that_cannot_be() {
        for (salt, ion, crystal) in [("Na2SO4", "SO4-2", "Na2SO4"), ("Na2CO3", "CO3-2", "Na2CO3")] {
            let mut vessel = Vessel::new(crate::VesselId(0), "last drop");
            vessel.temperature = Kelvin(379.0);
            vessel.deposit(SpeciesId::new("water"), Moles(0.0035), Phase::Liquid);
            vessel.deposit(SpeciesId::new("Na+"), Moles(0.003), Phase::Aqueous);
            vessel.deposit(SpeciesId::new(ion), Moles(0.0015), Phase::Aqueous);
            let out = crystallise_by_the_curves(&mut vessel);
            assert_eq!(out.len(), 1, "{salt}: {out:?}");
            assert_eq!(out[0].solid.0, crystal);
            assert!(out[0].moles.0 > 0.0012, "{salt}: {out:?}");
        }
    }

    #[test]
    fn a_fully_dissolved_seed_cannot_set_the_saturation_limit() {
        let hot = solution(&[("Na+", 1.1), ("CH3COO-", 1.1)], 77.0);
        let mut changed = Vec::new();
        book(&mut changed, SpeciesId::new("NaCH3COO·3H2O"), -0.0007);
        book(&mut changed, SpeciesId::new("NaOAc"), 0.0007);
        let mut limits = Limits::default();
        assert!(!limits.correct(&hot, &changed));
        assert_eq!(limits, Limits::default());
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
