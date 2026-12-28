//! What water does with a strong electrolyte dissolved in it, read from
//! measurements: how far its boiling point rises, how much heat dilution
//! gives off and how much it takes to warm the solution.
//!
//! The rows in `data/solutions/electrolyte-solutions-v1.toml` belong to one
//! cation and one anion each. A solution is described by the charge its ions
//! carry per kilogram of water, and a mixture reads every pair in it at the
//! whole solution's concentration, weighted by the share of charge the two
//! ions hold. So a mixed salt, a half-neutralised acid and a boiled-down brine
//! are all answered by the same rows, and no recipe is named anywhere.
//!
//! Two things are kept out of the pairs because they are not ions in the real
//! solution: the proton of a weak acid, which stays on its anion, and ammonium
//! beside hydroxide, which is ammonia.
//!
//! Dissolved molecules count as particles, one by one, except those whose
//! boiling points were measured: sugar.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::constants::{GAS_CONSTANT, WATER_MOLAR_MASS_KG_PER_MOL};
use crate::species::Phase;
use crate::states::{WATER_BOILING_K, WATER_H_VAP};
use crate::vessel::Vessel;

/// Joules in a thermochemical kilocalorie.
const J_PER_KCAL: f64 = 4184.0;

/// The pressure the vapour-lowering rows were taken at, mmHg.
const ATMOSPHERE_MMHG: f64 = 760.0;

/// Anions whose acid gives its proton to water completely. A proton beside
/// any other anion is counted as staying on it.
const STRONG_ACID_ANIONS: &[&str] = &[
    "Cl-", "Br-", "I-", "NO3-", "SO4-2", "ClO3-", "ClO4-", "SCN-", "MnO4-", "Cr2O7-2",
];

/// Share of the charge that must belong to measured pairs before the measured
/// boiling point stands for the solution.
const COVERED_SHARE: f64 = 0.9;

/// Below the first of these shares a model for all the ions says more than the
/// measured pairs among them; from the second on the measured pairs do, and
/// the rest of the charge is taken to act as they do. The ion model holds
/// carbonate's constants for 25 C, and beside bicarbonate at the boil it is
/// 20 K out where potash alone was measured.
const LEANS_ON_COVERED: (f64, f64) = (1.0 / 3.0, 2.0 / 3.0);

/// How far past its last measurement a row is extended, as a multiple of that
/// concentration; beyond it the value is held.
const EXTENSION: f64 = 2.0;

/// Points read off a printed equation for a heat capacity.
const EQUATION_STEPS: usize = 10;

/// Share of its concentration to either side over which a heat's slope is taken.
const SLOPE_STEP: f64 = 0.15;

const WATER_G: f64 = crate::constants::WATER_MOLAR_MASS_G_PER_MOL;

#[derive(Debug, Deserialize)]
struct DataFile {
    source: Vec<Source>,
    boiling: Vec<BoilingRow>,
    vapour: Vec<VapourRow>,
    cool_vapour: Vec<CoolVapourRow>,
    acid_vapour: Vec<AcidVapourRow>,
    heat: Vec<HeatRow>,
    molecule_boiling: Vec<MoleculeRow>,
    heat_capacity: Vec<HeatCapacityRow>,
    density: Vec<DensityRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub citation: String,
    #[serde(rename = "use")]
    pub used_for: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoilingRow {
    formula: String,
    cation: String,
    anion: String,
    source: String,
    molar_mass: f64,
    #[serde(default)]
    crystal_water: f64,
    /// Grams of the crystals in 100 g of water, or…
    #[serde(default)]
    grams: Vec<f64>,
    /// …mass percent of the solute in the solution.
    #[serde(default)]
    percent: Vec<f64>,
    rise_k: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VapourRow {
    formula: String,
    cation: String,
    anion: String,
    source: String,
    molality: Vec<f64>,
    lowering_mmhg: Vec<f64>,
}

/// Vapour pressure over an acid of any strength, `log10 (p/mmHg) = a - b/T`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AcidVapourRow {
    acid: String,
    anions: Vec<String>,
    #[allow(dead_code)]
    source: String,
    #[allow(dead_code)]
    page: String,
    mass_percent: Vec<f64>,
    a: Vec<f64>,
    b: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CoolVapourRow {
    formula: String,
    cation: String,
    anion: String,
    source: String,
    #[allow(dead_code)]
    page: String,
    celsius: f64,
    molality: Vec<f64>,
    lowering_percent_per_molal: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeatRow {
    formula: String,
    cation: String,
    anion: String,
    source: String,
    /// Where the other points of the row are from.
    #[allow(dead_code)]
    #[serde(default)]
    also_from: Vec<String>,
    #[allow(dead_code)]
    page: String,
    infinite_kcal: f64,
    #[allow(dead_code)]
    #[serde(default)]
    neat_liquid_kcal: Option<f64>,
    waters: Vec<f64>,
    kcal: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MoleculeRow {
    key: String,
    source: String,
    molar_mass: f64,
    /// Grams in 100 g of water.
    grams: Vec<f64>,
    rise_k: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeatCapacityRow {
    formula: String,
    cation: String,
    anion: String,
    source: String,
    /// The same table's water at the same temperature.
    water_j_per_g: f64,
    /// Moles of water to a mole of the solute, or…
    #[serde(default)]
    waters: Vec<f64>,
    /// …mass percent of the solute, each with its…
    #[serde(default)]
    percent: Vec<f64>,
    /// …joules per gram of solution; or…
    #[serde(default)]
    j_per_g: Vec<f64>,
    /// …a printed equation in the mass percent, lowest power first, and the
    /// percentages it is given for.
    #[serde(default)]
    equation: Vec<f64>,
    #[serde(default)]
    range: Vec<f64>,
}

impl HeatCapacityRow {
    /// Moles of water to a mole of the solute, and joules per gram of the
    /// solution, strongest last.
    fn measured(&self, molar: f64) -> Vec<(f64, f64)> {
        let waters = |percent: f64| (100.0 / percent - 1.0) * molar / WATER_G;
        if let [from, to] = self.range[..] {
            return (0..=EQUATION_STEPS)
                .map(|i| {
                    let p = from + (to - from) * i as f64 / EQUATION_STEPS as f64;
                    let cp = self.equation.iter().rev().fold(0.0, |sum, c| sum * p + c);
                    (waters(p), cp)
                })
                .collect();
        }
        let strengths = if self.percent.is_empty() {
            self.waters.clone()
        } else {
            self.percent.iter().map(|p| waters(*p)).collect()
        };
        strengths.into_iter().zip(self.j_per_g.clone()).collect()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DensityRow {
    formula: String,
    cation: String,
    anion: String,
    source: String,
    #[allow(dead_code)]
    celsius: f64,
    /// Pure water at that temperature.
    water_g_per_ml: f64,
    #[serde(default)]
    crystal_water: f64,
    /// Mass percent of the solute with its crystal water.
    percent: Vec<f64>,
    g_per_ml: Vec<f64>,
}

/// Grams in as much of the salt of two ions as one formula unit holds.
fn molar_mass_of(cation: &str, anion: &str) -> f64 {
    let per_formula = equivalents_per_formula(cation, anion);
    [cation, anion]
        .into_iter()
        .map(|ion| {
            crate::species::lookup_key(ion).map_or(f64::NAN, |data| {
                data.molar_mass * per_formula / charge_of(ion).abs()
            })
        })
        .sum()
}

/// A measured molecule: `(mol per kg of water, −ln a(water) per mol/kg)`.
struct Molecule {
    key: String,
    #[cfg_attr(not(test), allow(dead_code))]
    source: String,
    points: Vec<(f64, f64)>,
}

/// A measured pair, in the variables the model runs on.
struct Pair {
    formula: String,
    cation: String,
    anion: String,
    #[cfg_attr(not(test), allow(dead_code))]
    source: String,
    /// `(equivalents per kg of water, value)`, ascending.
    points: Vec<(f64, f64)>,
}

struct Tables {
    sources: Vec<Source>,
    /// −ln a(water) per equivalent, near the normal boiling point.
    lowering: Vec<Pair>,
    /// The same near room temperature, with that temperature, K.
    cool: Vec<(f64, Pair)>,
    acids: Vec<AcidVapourRow>,
    /// Relative apparent enthalpy, J per equivalent.
    heat: Vec<Pair>,
    /// What an equivalent adds to the heat capacity of its water, J/K.
    capacity: Vec<Pair>,
    /// Millilitres an equivalent takes in the solution.
    volume: Vec<Pair>,
    molecules: Vec<Molecule>,
}

/// An acid that is all there is beside a vessel's water, from the pure acid down
/// to a thin solution of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LoneAcid {
    row: &'static AcidVapourRow,
    pub moles: f64,
}

/// Anything else that may be dissolved beside it, as a share of the acid.
const BESIDE_THE_ACID: f64 = 0.01;

impl LoneAcid {
    pub fn of(vessel: &Vessel) -> Option<Self> {
        tables().acids.iter().find_map(|row| {
            let (mut moles, mut protons, mut whole, mut other) = (0.0, 0.0, 0.0, 0.0);
            for portion in &vessel.contents {
                let (key, amount) = (portion.species.0.as_str(), portion.moles.0);
                match portion.phase {
                    Phase::Liquid | Phase::Aqueous if key == row.acid => whole += amount,
                    Phase::Aqueous if row.anions.iter().any(|a| a == key) => moles += amount,
                    Phase::Aqueous if key == "H+" => protons += amount,
                    Phase::Aqueous => other += amount,
                    Phase::Liquid if key != "water" => other += amount,
                    _ => {}
                }
            }
            let all = moles + whole;
            // A salt of the acid has too few protons.
            (all > 0.0 && other <= BESIDE_THE_ACID * all && protons >= 0.9 * moles)
                .then_some(Self { row, moles: all })
        })
    }

    /// ln of the activity of `water` moles beside it at `t_k`: between the measured
    /// strengths straight against the logarithm of the molality, below the thinnest
    /// straight against the molality, and beyond the strongest on as before.
    pub fn ln_water_activity(&self, water: f64, t_k: f64) -> f64 {
        let row = self.row;
        let molar = crate::species::lookup_key(&row.acid).map_or(0.0, |d| d.molar_mass);
        let kilograms = water.max(1e-12) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let m = self.moles / kilograms;
        let pure = crate::solve::water_saturation_kpa(t_k).unwrap_or(f64::NAN)
            / crate::dryness::ATMOSPHERE_KPA
            * ATMOSPHERE_MMHG;
        let strength = |i: usize| {
            let share = row.mass_percent[i] / 100.0;
            1000.0 * share / (1.0 - share) / molar
        };
        let ln = |i: usize| (row.a[i] - row.b[i] / t_k) * std::f64::consts::LN_10 - pure.ln();
        if m <= strength(0) {
            return (ln(0) * m / strength(0)).min(0.0);
        }
        let last = row.a.len() - 1;
        let above = (1..last).find(|&i| m <= strength(i)).unwrap_or(last);
        let (low, high) = (strength(above - 1).ln(), strength(above).ln());
        let share = (m.ln() - low) / (high - low);
        (ln(above - 1) + share * (ln(above) - ln(above - 1))).min(0.0)
    }
}

/// Charge written at the end of an ion's key.
pub fn charge_of(key: &str) -> f64 {
    if key == crate::species::BASE_EQUIVALENTS {
        return -1.0;
    }
    let body = key.trim_end_matches(|c: char| c.is_ascii_digit());
    let size = key[body.len()..].parse::<f64>().unwrap_or(1.0);
    match body.chars().last() {
        Some('+') => size,
        Some('-') => -size,
        _ => 0.0,
    }
}

/// Equivalents in one formula unit of the salt of these two ions.
fn equivalents_per_formula(cation: &str, anion: &str) -> f64 {
    let (a, b) = (charge_of(cation) as u32, charge_of(anion).abs() as u32);
    let gcd = |mut a: u32, mut b: u32| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a.max(1)
    };
    f64::from(a * b / gcd(a, b))
}

/// ln a(water) of a solution that boils `rise` above pure water: the inverse
/// of [`crate::states::boiling_point_from_activity`].
fn ln_activity_at_rise(rise: f64) -> f64 {
    WATER_H_VAP / GAS_CONSTANT * (1.0 / (WATER_BOILING_K + rise) - 1.0 / WATER_BOILING_K)
}

/// What an acid takes from the logarithm of the water's activity, per mole.
fn water_beside(acid: &crate::acid_vapour::Acid) -> Vec<(f64, f64)> {
    acid.points
        .iter()
        .map(|p| (p.molality, -p.ln_water_activity() / p.molality))
        .collect()
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let file: DataFile = toml::from_str(include_str!(
            "../../../data/solutions/electrolyte-solutions-v1.toml"
        ))
        .expect("data/solutions/electrolyte-solutions-v1.toml parses");
        let mut lowering = Vec::new();
        for row in &file.boiling {
            let per_formula = equivalents_per_formula(&row.cation, &row.anion);
            let concentration = |i: usize| {
                if row.grams.is_empty() {
                    let percent = row.percent[i];
                    return percent / row.molar_mass / ((100.0 - percent) / 1000.0);
                }
                let water_g = row.crystal_water * WATER_MOLAR_MASS_KG_PER_MOL * 1000.0;
                let moles = row.grams[i] / (row.molar_mass + water_g);
                moles / ((100.0 + moles * water_g) / 1000.0)
            };
            let points = row
                .rise_k
                .iter()
                .enumerate()
                .map(|(i, rise)| {
                    let e = concentration(i) * per_formula;
                    (e, -ln_activity_at_rise(*rise) / e)
                })
                .collect();
            lowering.push(Pair {
                formula: row.formula.clone(),
                cation: row.cation.clone(),
                anion: row.anion.clone(),
                source: row.source.clone(),
                points,
            });
        }
        // Beside an acid that leaves with it, the water's own share.
        for acid in crate::acid_vapour::acids() {
            if let Some(anion) = &acid.anion {
                lowering.push(Pair {
                    formula: acid.acid.clone(),
                    cation: "H+".to_string(),
                    anion: anion.clone(),
                    source: acid.source.clone(),
                    points: water_beside(acid),
                });
            }
        }
        for row in &file.vapour {
            let per_formula = equivalents_per_formula(&row.cation, &row.anion);
            let points = row
                .molality
                .iter()
                .zip(&row.lowering_mmhg)
                .map(|(m, lost)| {
                    let e = m * per_formula;
                    (e, -(1.0 - lost / ATMOSPHERE_MMHG).ln() / e)
                })
                .collect();
            lowering.push(Pair {
                formula: row.formula.clone(),
                cation: row.cation.clone(),
                anion: row.anion.clone(),
                source: row.source.clone(),
                points,
            });
        }
        let cool = file
            .cool_vapour
            .iter()
            .map(|row| {
                let per_formula = equivalents_per_formula(&row.cation, &row.anion);
                let points = row
                    .molality
                    .iter()
                    .zip(&row.lowering_percent_per_molal)
                    .map(|(m, percent)| {
                        let e = m * per_formula;
                        (e, -(-m * percent / 100.0).ln_1p() / e)
                    })
                    .collect();
                let pair = Pair {
                    formula: row.formula.clone(),
                    cation: row.cation.clone(),
                    anion: row.anion.clone(),
                    source: row.source.clone(),
                    points,
                };
                (row.celsius + 273.15, pair)
            })
            .collect();
        let heat = file
            .heat
            .iter()
            .map(|row| {
                let per_formula = equivalents_per_formula(&row.cation, &row.anion);
                let mut points: Vec<(f64, f64)> = row
                    .waters
                    .iter()
                    .zip(&row.kcal)
                    .map(|(n, h)| {
                        (
                            per_formula / (n * WATER_MOLAR_MASS_KG_PER_MOL),
                            (h - row.infinite_kcal) * J_PER_KCAL / per_formula,
                        )
                    })
                    .collect();
                points.sort_by(|a, b| a.0.total_cmp(&b.0));
                Pair {
                    formula: row.formula.clone(),
                    cation: row.cation.clone(),
                    anion: row.anion.clone(),
                    source: row.source.clone(),
                    points,
                }
            })
            .collect();
        let capacity = file
            .heat_capacity
            .iter()
            .map(|row| {
                let per_formula = equivalents_per_formula(&row.cation, &row.anion);
                let molar = molar_mass_of(&row.cation, &row.anion);
                let points = row
                    .measured(molar)
                    .into_iter()
                    .map(|(n, cp)| {
                        let water = n * WATER_MOLAR_MASS_KG_PER_MOL;
                        let solution = (water * 1000.0 + molar) * cp;
                        let extra = solution - water * 1000.0 * row.water_j_per_g;
                        (per_formula / water, extra / per_formula)
                    })
                    .collect();
                Pair {
                    formula: row.formula.clone(),
                    cation: row.cation.clone(),
                    anion: row.anion.clone(),
                    source: row.source.clone(),
                    points,
                }
            })
            .collect();
        let volume = file
            .density
            .iter()
            .map(|row| {
                let per_formula = equivalents_per_formula(&row.cation, &row.anion);
                let bound = row.crystal_water * WATER_G;
                let molar = molar_mass_of(&row.cation, &row.anion) + bound;
                let points = row
                    .percent
                    .iter()
                    .zip(&row.g_per_ml)
                    .map(|(percent, density)| {
                        let equivalents = percent / molar * per_formula;
                        let water = 100.0 - percent + percent / molar * bound;
                        let taken = 100.0 / density - water / row.water_g_per_ml;
                        (equivalents / (water / 1000.0), taken / equivalents)
                    })
                    .collect();
                Pair {
                    formula: row.formula.clone(),
                    cation: row.cation.clone(),
                    anion: row.anion.clone(),
                    source: row.source.clone(),
                    points,
                }
            })
            .collect();
        let molecules: Vec<Molecule> = file
            .molecule_boiling
            .iter()
            .map(|row| Molecule {
                key: row.key.clone(),
                source: row.source.clone(),
                points: row
                    .grams
                    .iter()
                    .zip(&row.rise_k)
                    .map(|(grams, rise)| {
                        let m = grams / row.molar_mass * 10.0;
                        (m, -ln_activity_at_rise(*rise) / m)
                    })
                    .collect(),
            })
            .collect();
        let whole = crate::acid_vapour::acids()
            .iter()
            .filter(|acid| acid.anion.is_none())
            .map(|acid| Molecule {
                key: acid.acid.clone(),
                source: acid.source.clone(),
                points: water_beside(acid),
            });
        let molecules = whole.chain(molecules).collect::<Vec<_>>();
        Tables {
            sources: file.source,
            lowering,
            cool,
            acids: file.acid_vapour,
            heat,
            capacity,
            volume,
            molecules,
        }
    })
}

/// Where the rows come from.
pub fn sources() -> &'static [Source] {
    &tables().sources
}

/// Straight-line reading of a row in a transformed concentration, held at both
/// ends.
fn read(points: &[(f64, f64)], at: f64, axis: impl Fn(f64) -> f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if at <= first.0 {
        return first.1;
    }
    if at >= last.0 {
        return last.1;
    }
    let upper = points.partition_point(|p| p.0 < at);
    let (a, b) = (points[upper - 1], points[upper]);
    a.1 + (b.1 - a.1) * (axis(at) - axis(a.0)) / (axis(b.0) - axis(a.0))
}

fn find<'a>(pairs: &'a [Pair], cation: &str, anion: &str) -> Option<&'a Pair> {
    pairs
        .iter()
        .find(|pair| pair.cation == cation && pair.anion == anion)
}

/// Millilitres the ions of a vessel take beyond what `ion_ml`, the volume of a
/// mole of each, says of them. Ions are measured at modest strength; a strong
/// solution is weighed. Zero for pairs without a row, and fading out below the
/// weakest solution that was weighed. The clocks read a volume at every step,
/// so this goes over the contents without making a list of them.
pub(crate) fn volume_beyond_ions_ml(vessel: &Vessel, ion_ml: impl Fn(&str) -> f64) -> f64 {
    let ions =
        |sign: f64| {
            vessel.contents.iter().filter_map(move |portion| {
                let key = match portion.species.0.as_str() {
                    crate::species::BASE_EQUIVALENTS => "OH-",
                    key => key,
                };
                let charge = sign * charge_of(key);
                (portion.phase == Phase::Aqueous && charge > 0.0 && portion.moles.0 > 0.0)
                    .then_some((key, charge, portion.moles.0 * charge))
            })
        };
    let water: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid && p.species.0 == "water")
        .map(|p| p.moles.0 * WATER_MOLAR_MASS_KG_PER_MOL)
        .sum();
    let cations: f64 = ions(1.0).map(|ion| ion.2).sum();
    let anions: f64 = ions(-1.0).map(|ion| ion.2).sum();
    let equivalents = cations.min(anions);
    let e = equivalents / water;
    if !(e > 0.0 && e.is_finite()) {
        return 0.0;
    }
    let mut beyond = 0.0;
    for (cation, cation_charge, cation_eq) in ions(1.0) {
        for (anion, anion_charge, anion_eq) in ions(-1.0) {
            let share = (cation_eq / cations) * (anion_eq / anions);
            if share < TRACE_SHARE {
                continue;
            }
            let Some(pair) = find(&tables().volume, cation, anion) else {
                continue;
            };
            let of_the_ions = ion_ml(cation) / cation_charge + ion_ml(anion) / anion_charge;
            let weight = (e / pair.points[0].0).min(1.0);
            beyond += share * weight * (read(&pair.points, e, f64::sqrt) - of_the_ions);
        }
    }
    equivalents * beyond
}

/// A pair of ions with less of the charge than this has no say in the volume.
const TRACE_SHARE: f64 = 1e-6;

/// −ln a(water) of a row at concentration `e`, and whether that is inside the
/// measurements.
fn lowering_at(points: &[(f64, f64)], e: f64) -> (f64, bool) {
    let last = points[points.len() - 1].0;
    let e = e.min(last * EXTENSION);
    (read(points, e, |x| x) * e, e <= last * (1.0 + 1e-9))
}

/// Logarithm of the water's activity in a solution of this pair alone, `e`
/// equivalents in the kilogram, near its boiling point.
pub(crate) fn ln_water_activity(cation: &str, anion: &str, e: f64) -> Option<f64> {
    let pair = find(&tables().lowering, cation, anion)?;
    Some(-lowering_at(&pair.points, e).0)
}

/// Relative apparent enthalpy of one pair, J per equivalent. It goes to zero
/// with the square root of the concentration, so that is the axis.
fn pair_enthalpy(pair: &Pair, e: f64) -> f64 {
    let first = pair.points[0];
    if e < first.0 {
        return first.1 * (e / first.0).sqrt();
    }
    read(&pair.points, e, f64::sqrt)
}

/// The water's share of the heat of a solution of this pair, J per mole of water:
/// what a mole of it gives off on joining so much solution that the strength
/// stays, with the sign turned. Past the last measurement it is held.
fn water_enthalpy(pair: &Pair, e: f64) -> f64 {
    let e = e.min(pair.points[pair.points.len() - 1].0 / (1.0 + SLOPE_STEP));
    let step = SLOPE_STEP * e;
    let slope = (pair_enthalpy(pair, e + step) - pair_enthalpy(pair, e - step)) / (2.0 * step);
    -e * e * slope * WATER_MOLAR_MASS_KG_PER_MOL
}

/// A lowering of the water's activity (its logarithm, turned positive) read at the
/// boiling point, taken to `t_k` by the Gibbs-Helmholtz relation, with the
/// water's share of the heat of dilution in J/mol.
fn lowering_taken_to(t_k: f64, hot: f64, water_j: f64) -> f64 {
    let boils = 1.0 / (1.0 / WATER_BOILING_K - hot * GAS_CONSTANT / WATER_H_VAP);
    hot - water_j / GAS_CONSTANT * (1.0 / t_k - 1.0 / boils)
}

/// What a pair of `e` equivalents in the kilogram takes from the logarithm of the
/// water's activity at `t_k`. The heat of dilution, where it is known, takes the
/// value at the boiling point there. Where the vapour was also measured near room
/// temperature, that decides: what it says beyond the first fades towards the
/// boil and towards pure water, and stays the same past the strongest measured.
fn pair_lowering_at(boiling: &Pair, e: f64, t_k: f64) -> f64 {
    let heat = find(&tables().heat, &boiling.cation, &boiling.anion);
    let by_heat = |e: f64, t_k: f64| {
        let hot = lowering_at(&boiling.points, e).0;
        lowering_taken_to(t_k, hot, heat.map_or(0.0, |pair| water_enthalpy(pair, e)))
    };
    let there = by_heat(e, t_k);
    let cool = tables()
        .cool
        .iter()
        .find(|(_, pair)| pair.cation == boiling.cation && pair.anion == boiling.anion);
    let Some((cool_k, pair)) = cool else {
        return there;
    };
    let (first, last) = (pair.points[0].0, pair.points[pair.points.len() - 1].0);
    let at = e.clamp(first, last);
    let more = lowering_at(&pair.points, at).0 - by_heat(at, *cool_k);
    let share = (e / first).min(1.0);
    let way = (1.0 / t_k - 1.0 / WATER_BOILING_K) / (1.0 / cool_k - 1.0 / WATER_BOILING_K);
    there + more * share * way.clamp(0.0, 1.0)
}

/// Whether the heat of diluting this pair of ions was measured. Whatever the
/// two do to each other in a strong solution is then part of it.
pub fn heat_was_measured(cation: &str, anion: &str) -> bool {
    find(&tables().heat, cation, anion).is_some()
}

/// Whether that heat was measured in a solution of these ions as strong as
/// `waters` moles of water to a mole of the salt. In a double salt the pair
/// with most of the charge decides: potassium alum is aluminium sulfate with
/// a little potassium.
pub(crate) fn heat_reaches(ions: &[(String, f64)], waters: f64) -> bool {
    let of_sign = |sign: f64| {
        let charge = move |(ion, count): &(String, f64)| charge_of(ion) * sign * count;
        let ours: Vec<_> = ions.iter().filter(|ion| charge(ion) > 0.0).collect();
        let most = ours
            .iter()
            .max_by(|a, b| charge(a).total_cmp(&charge(b)))
            .map(|(ion, _)| ion.as_str());
        (most, ours.iter().map(|ion| charge(ion)).sum::<f64>())
    };
    let ((Some(cation), positive), (Some(anion), negative)) = (of_sign(1.0), of_sign(-1.0)) else {
        return false;
    };
    let strength = positive / (waters * WATER_MOLAR_MASS_KG_PER_MOL);
    (positive - negative).abs() < 1e-9
        && find(&tables().heat, cation, anion)
            .is_some_and(|pair| pair.points[pair.points.len() - 1].0 >= strength * (1.0 - 1e-6))
}

/// The two ions a dissolved strong electrolyte comes apart into, when the
/// data names it.
pub fn ions_of(formula: &str) -> Option<(&'static str, &'static str)> {
    let t = tables();
    t.heat
        .iter()
        .chain(&t.lowering)
        .find(|pair| pair.formula == formula)
        .map(|pair| (pair.cation.as_str(), pair.anion.as_str()))
}

/// The two ions of a salt with the number of each in a formula unit.
pub(crate) fn counted(ions: (&'static str, &'static str)) -> [(&'static str, f64); 2] {
    let per_formula = equivalents_per_formula(ions.0, ions.1);
    [ions.0, ions.1].map(|ion| (ion, per_formula / charge_of(ion).abs()))
}

/// Two ions with their number, the strongest solution, and the source.
type WeighedSalt = ([(&'static str, f64); 2], f64, &'static str);

/// The ions of a salt whose solutions were weighed, with the number of each in
/// a formula unit, the strongest of those solutions in moles per kilogram of
/// water, and the work they were read from.
pub(crate) fn weighed_salt(formula: &str) -> Option<WeighedSalt> {
    let pair = tables()
        .volume
        .iter()
        .find(|pair| pair.formula == formula)?;
    let per_formula = equivalents_per_formula(&pair.cation, &pair.anion);
    let strongest = pair.points[pair.points.len() - 1].0 / per_formula;
    Some((
        counted((&pair.cation, &pair.anion)),
        strongest,
        &pair.source,
    ))
}

/// Heat a solution of `moles` of this electrolyte in `water` moles of water
/// still holds back against infinite dilution, J. Zero for a solute without
/// a row.
pub fn stock_enthalpy_j(formula: &str, moles: f64, water: f64) -> f64 {
    let Some(pair) = tables().heat.iter().find(|pair| pair.formula == formula) else {
        return 0.0;
    };
    if !(moles > 0.0 && water > 0.0) {
        return 0.0;
    }
    let equivalents = moles * equivalents_per_formula(&pair.cation, &pair.anion);
    equivalents * pair_enthalpy(pair, equivalents / (water * WATER_MOLAR_MASS_KG_PER_MOL))
}

/// Heat that `moles` of this acid bring along when they join a vessel already
/// dissolved, at the strength they then have in it, J. Two halves bring what
/// the whole does.
pub fn joining_enthalpy_j(vessel: &Vessel, formula: &str, moles: f64) -> f64 {
    let Some(pair) = tables().heat.iter().find(|pair| pair.formula == formula) else {
        return 0.0;
    };
    let dissolved = |key: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous && p.species.0 == key)
            .map(|p| p.moles.0)
            .sum()
    };
    let halfway = if pair.anion == "SO4-2" {
        dissolved("HSO4-")
    } else {
        0.0
    };
    let charge = charge_of(&pair.anion).abs();
    let equivalents = (dissolved(&pair.cation) + 2.0 * halfway)
        .min(charge * dissolved(&pair.anion) + 2.0 * halfway);
    let there = equivalents / equivalents_per_formula(&pair.cation, &pair.anion);
    let water = vessel.moles_of(&crate::SpeciesId::new("water")).0;
    stock_enthalpy_j(formula, there + moles, water) - stock_enthalpy_j(formula, there, water)
}

/// What is dissolved, by the charge it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Solutes {
    cations: Vec<(String, f64)>,
    anions: Vec<(String, f64)>,
    /// Dissolved molecules that carry no charge, mol.
    neutral: f64,
    /// Those of them with boiling points of their own.
    molecules: Vec<(String, f64)>,
    /// Liquid water, mol.
    water: f64,
}

/// A boiling-point reading at one concentration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub ln_water_activity: f64,
    /// Inside the measured concentrations of every pair that was read.
    pub measured: bool,
}

impl Solutes {
    /// The dissolved matter of a vessel's water, or `None` without water or
    /// without anything in it that was measured or carries a charge.
    pub fn of(vessel: &Vessel) -> Option<Self> {
        let mut out = Self {
            cations: Vec::new(),
            anions: Vec::new(),
            neutral: 0.0,
            molecules: Vec::new(),
            water: 0.0,
        };
        let add = |list: &mut Vec<(String, f64)>, key: &str, amount: f64| match list
            .iter_mut()
            .find(|(k, _)| k == key)
        {
            Some(entry) => entry.1 += amount,
            None => list.push((key.to_string(), amount)),
        };
        for portion in &vessel.contents {
            let moles = portion.moles.0;
            if moles <= 0.0 {
                continue;
            }
            if portion.species.0 == "water" {
                if portion.phase == Phase::Liquid {
                    out.water += moles;
                }
                continue;
            }
            if portion.phase != Phase::Aqueous {
                continue;
            }
            let key = portion.species.0.as_str();
            let charge = charge_of(key);
            if charge > 0.0 {
                add(&mut out.cations, key, moles * charge);
            } else if charge < 0.0 {
                let key = if key == crate::species::BASE_EQUIVALENTS {
                    "OH-"
                } else {
                    key
                };
                add(&mut out.anions, key, -moles * charge);
            } else if tables().molecules.iter().any(|row| row.key == key) {
                add(&mut out.molecules, key, moles);
            } else {
                out.neutral += moles;
            }
        }
        let ionic = !out.cations.is_empty() && !out.anions.is_empty();
        if out.water <= 0.0 || (!ionic && out.molecules.is_empty()) {
            return None;
        }
        // Weak acids keep their proton, and ammonium beside hydroxide is
        // ammonia: neither is a pair of ions in the solution.
        let weak: Vec<String> = out
            .anions
            .iter()
            .map(|(key, _)| key.clone())
            .filter(|key| key != "OH-" && !STRONG_ACID_ANIONS.contains(&key.as_str()))
            .collect();
        for anion in weak {
            out.combine("H+", &anion);
        }
        out.combine("H+", "OH-");
        out.combine("NH4+", "OH-");
        Some(out)
    }

    fn combine(&mut self, cation: &str, anion: &str) {
        let Some(c) = self.cations.iter().position(|(k, _)| k == cation) else {
            return;
        };
        let Some(a) = self.anions.iter().position(|(k, _)| k == anion) else {
            return;
        };
        let bound = self.cations[c].1.min(self.anions[a].1);
        self.cations[c].1 -= bound;
        self.anions[a].1 -= bound;
        if !(cation == "H+" && anion == "OH-") {
            self.neutral += bound / charge_of(anion).abs();
        }
    }

    /// Liquid water, mol.
    pub fn water(&self) -> f64 {
        self.water
    }

    /// Whether there are ions in it.
    pub fn has_ions(&self) -> bool {
        self.totals().2 > 0.0
    }

    /// Measured molecules per kg, were `water` moles of the water left.
    pub fn molecules_per_kg(&self, water: f64) -> f64 {
        let moles: f64 = self.molecules.iter().map(|(_, moles)| moles).sum();
        moles / (water.max(1e-12) * WATER_MOLAR_MASS_KG_PER_MOL)
    }

    fn totals(&self) -> (f64, f64, f64) {
        let cations: f64 = self.cations.iter().map(|c| c.1).sum();
        let anions: f64 = self.anions.iter().map(|a| a.1).sum();
        (cations, anions, cations.min(anions))
    }

    /// Every pair of ions with its share of the charge.
    fn pairs(&self) -> impl Iterator<Item = (&str, &str, f64)> {
        let (cations, anions, _) = self.totals();
        self.cations.iter().flat_map(move |(c, ec)| {
            self.anions.iter().filter_map(move |(a, ea)| {
                let share = (ec / cations) * (ea / anions);
                (share > 0.0).then_some((c.as_str(), a.as_str(), share))
            })
        })
    }

    /// Take `moles` of a dissolved form out of the solution.
    pub(crate) fn less(&mut self, key: &str, moles: f64) {
        let lists = [&mut self.cations, &mut self.anions, &mut self.molecules];
        let charge = charge_of(key).abs();
        let amount = if charge > 0.0 { moles * charge } else { moles };
        if let Some((_, there)) = lists.into_iter().flatten().find(|(at, _)| at == key) {
            *there = (*there - amount).max(0.0);
        } else if charge == 0.0 {
            self.neutral = (self.neutral - moles).max(0.0);
        }
    }

    /// Charge of one sign per kg, were `water` moles of the water left.
    pub fn equivalents_per_kg(&self, water: f64) -> f64 {
        self.totals().2 / (water.max(1e-12) * WATER_MOLAR_MASS_KG_PER_MOL)
    }

    /// How much of the positive charge is hydrogen ion.
    pub fn acid_share(&self) -> f64 {
        let all: f64 = self.cations.iter().map(|(_, eq)| eq).sum();
        let acid = self.cations.iter().find(|(key, _)| key == "H+");
        acid.map_or(0.0, |(_, eq)| eq / all.max(f64::MIN_POSITIVE))
    }

    /// Ionic strength with every ion free, were `water` moles left.
    pub fn ionic_strength(&self, water: f64) -> f64 {
        let sum: f64 = self
            .cations
            .iter()
            .chain(&self.anions)
            .map(|(key, eq)| eq * charge_of(key).abs())
            .sum();
        0.5 * sum / (water.max(1e-12) * WATER_MOLAR_MASS_KG_PER_MOL)
    }

    /// The water's activity near its boiling point with `water` moles of it
    /// left, or `None` when too much of the charge belongs to pairs nobody
    /// here has measured.
    pub fn boiling_activity(&self, water: f64) -> Option<Reading> {
        let (reading, covered) = self.boiling_reading(water)?;
        (covered >= COVERED_SHARE).then_some(reading)
    }

    /// The same from whatever pairs were measured, and how far it is to be
    /// taken over a model of all the ions, 0 to 1.
    pub(crate) fn boiling_lean(&self, water: f64) -> Option<(Reading, f64)> {
        let (mut reading, covered) = self.boiling_reading(water)?;
        reading.measured &= covered >= COVERED_SHARE;
        let (from, to) = LEANS_ON_COVERED;
        let lean = ((covered - from) / (to - from)).clamp(0.0, 1.0);
        (lean > 0.0).then_some((reading, lean))
    }

    /// The reading from the measured pairs, and their share of the charge.
    fn boiling_reading(&self, water: f64) -> Option<(Reading, f64)> {
        let e = self.equivalents_per_kg(water);
        let m = self.molecules_per_kg(water);
        if !(e > 0.0 || m > 0.0) {
            return None;
        }
        let (mut covered, mut lowering, mut measured) = (0.0, 0.0, true);
        for (cation, anion, share) in self.pairs() {
            let Some(pair) = find(&tables().lowering, cation, anion) else {
                continue;
            };
            let (value, inside) = lowering_at(&pair.points, e);
            covered += share;
            lowering += share * value;
            measured &= inside || share < 1.0 - COVERED_SHARE;
        }
        if e > 0.0 {
            if covered <= 0.0 {
                return None;
            }
            lowering /= covered;
        } else {
            covered = 1.0;
        }
        let of_molecules: f64 = self.molecules.iter().map(|(_, moles)| moles).sum();
        for (key, moles) in &self.molecules {
            if let Some(row) = tables().molecules.iter().find(|row| row.key == *key) {
                let (value, inside) = lowering_at(&row.points, m);
                lowering += moles / of_molecules * value;
                measured &= inside;
            }
        }
        // Raoult's law whole, not its first term: with the last of the water
        // going, a trace of anything outnumbers it.
        let diluted = (self.neutral / water.max(1e-12)).ln_1p();
        let reading = Reading {
            ln_water_activity: -lowering - diluted,
            measured,
        };
        Some((reading, covered))
    }

    /// The water's activity at `t_k`, pair by pair from the boiling point to there
    /// ([`pair_lowering_at`]).
    pub fn activity_at(&self, water: f64, t_k: f64) -> Option<Reading> {
        let mut reading = self.boiling_activity(water)?;
        let e = self.equivalents_per_kg(water);
        if !(e > 0.0 && t_k > 0.0) {
            return Some(reading);
        }
        let (mut covered, mut change) = (0.0, 0.0);
        for (cation, anion, share) in self.pairs() {
            let Some(pair) = find(&tables().lowering, cation, anion) else {
                continue;
            };
            covered += share;
            change += share * (pair_lowering_at(pair, e, t_k) - lowering_at(&pair.points, e).0);
        }
        // Water over a solution never presses more than over itself.
        reading.ln_water_activity = (reading.ln_water_activity - change / covered).min(0.0);
        Some(reading)
    }

    /// What the ions add to the heat capacity of the water they are in, J/K.
    /// Little and often less than nothing: around an ion water is held fast.
    /// Zero for pairs without a row.
    pub fn heat_capacity_j_per_k(&self, water: f64) -> f64 {
        let e = self.equivalents_per_kg(water);
        if !(e > 0.0 && e.is_finite()) {
            return 0.0;
        }
        let per_equivalent: f64 = self
            .pairs()
            .filter_map(|(cation, anion, share)| {
                let pair = find(&tables().capacity, cation, anion)?;
                Some(share * read(&pair.points, e, f64::sqrt))
            })
            .sum();
        self.totals().2 * per_equivalent
    }

    /// Whether the solutions of this ion with all it is dissolved beside have
    /// been weighed.
    pub fn weighed(&self, ion: &str) -> bool {
        self.pairs()
            .filter(|(cation, anion, _)| *cation == ion || *anion == ion)
            .all(|(cation, anion, _)| find(&tables().volume, cation, anion).is_some())
    }

    /// What this solution holds beyond its parts, with `water` moles of its
    /// water left.
    pub fn heat_with(&self, water: f64) -> crate::hmix::SolutionHeat {
        crate::hmix::SolutionHeat {
            held_j: self.relative_enthalpy_j(water),
            capacity_j_per_k: self.heat_capacity_j_per_k(water),
        }
    }

    /// Whether the heats of diluting all its ions were measured.
    pub fn heat_was_measured(&self) -> bool {
        self.pairs()
            .all(|(cation, anion, _)| heat_was_measured(cation, anion))
    }

    /// Heat this solution would still give off on diluting it without limit,
    /// J, were `water` moles of its water left.
    pub fn relative_enthalpy_j(&self, water: f64) -> f64 {
        let e = self.equivalents_per_kg(water);
        if !(e > 0.0 && e.is_finite()) {
            return 0.0;
        }
        let per_equivalent: f64 = self
            .pairs()
            .filter_map(|(cation, anion, share)| {
                let pair = find(&tables().heat, cation, anion)?;
                Some(share * pair_enthalpy(pair, e))
            })
            .sum();
        self.totals().2 * per_equivalent
    }
}

/// Alkali of more equivalents per kg than this is not followed: the heats
/// end at 18.5.
const ALKALI_TO: f64 = 16.0;

/// Between these, °C, a heat measured near 25 °C carries a boiling point
/// back to the temperature of the bench.
const ALKALI_C: std::ops::RangeInclusive<f64> = 0.0..=50.0;

/// How much higher the pH of a caustic alkali of `to` equivalents per kg of
/// water is than that of the same one of `from`, at `t_k`.
///
/// Its boiling points say how active the water is, the heat of dilution takes
/// that from the boiling point to `t_k`, and by the Gibbs-Duhem relation
/// `ln γ = φ − 1 + ∫(φ − 1) d ln m` the water gives away the alkali. The pH
/// rises with the activity of the hydroxide and with the loss of the water's.
///
/// `None` where the alkali has not both rows, or beyond them.
pub fn alkali_ph_rise(cation: &str, from: f64, to: f64, t_k: f64) -> Option<f64> {
    let boiling = find(&tables().lowering, cation, "OH-")?;
    let heat = find(&tables().heat, cation, "OH-")?;
    let (first, last) = (boiling.points.first()?.0, boiling.points.last()?.0);
    let measured = from >= first && from <= to && to <= last.min(ALKALI_TO);
    if !measured || !ALKALI_C.contains(&(t_k - 273.15)) {
        return None;
    }
    // −ln a(water) at `t_k`.
    let lowering = |e: f64| {
        let hot = lowering_at(&boiling.points, e).0;
        lowering_taken_to(t_k, hot, water_enthalpy(heat, e))
    };
    let osmotic = |e: f64| lowering(e) / (2.0 * e * WATER_MOLAR_MASS_KG_PER_MOL);
    const STEPS: usize = 400;
    let width = (to / from).ln() / STEPS as f64;
    let along: f64 = (0..STEPS)
        .map(|i| (osmotic(from * ((i as f64 + 0.5) * width).exp()) - 1.0) * width)
        .sum();
    let coefficient = osmotic(to) - osmotic(from) + along;
    let hydroxide = coefficient + (to / from).ln();
    Some((hydroxide + lowering(to) - lowering(from)) / std::f64::consts::LN_10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Moles, SpeciesId, VesselId};

    fn vessel(ions: &[(&str, f64)], water: f64) -> Vessel {
        let mut vessel = Vessel::new(VesselId(1), "beaker");
        vessel.deposit(SpeciesId::new("water"), Moles(water), Phase::Liquid);
        for (key, moles) in ions {
            vessel.deposit(SpeciesId::new(key), Moles(*moles), Phase::Aqueous);
        }
        vessel
    }

    fn solution(ions: &[(&str, f64)], water: f64) -> Solutes {
        Solutes::of(&vessel(ions, water)).expect("a solution")
    }

    fn boil_c(solutes: &Solutes) -> f64 {
        let reading = solutes.boiling_activity(solutes.water()).expect("covered");
        crate::states::boiling_point_from_activity(reading.ln_water_activity.exp()) - 273.15
    }

    #[test]
    fn every_row_is_ordered_named_and_physical() {
        let mut known: Vec<&str> = sources().iter().map(|s| s.id.as_str()).collect();
        // Over a volatile acid the water's activity is read off its vapour.
        known.extend(
            crate::acid_vapour::acids()
                .iter()
                .map(|a| a.source.as_str()),
        );
        let t = tables();
        let cool = t.cool.iter().map(|(_, pair)| pair);
        let rows = t
            .lowering
            .iter()
            .chain(cool)
            .chain(&t.heat)
            .chain(&t.capacity);
        for pair in rows.chain(&t.volume) {
            assert!(known.contains(&pair.source.as_str()), "{}", pair.formula);
            assert!(charge_of(&pair.cation) > 0.0 && charge_of(&pair.anion) < 0.0);
            assert!(
                pair.points.windows(2).all(|w| w[0].0 < w[1].0),
                "{} is not ascending",
                pair.formula
            );
        }
        for row in &t.acids {
            assert!(t.sources.iter().any(|s| s.id == row.source));
            assert!(row.a.len() == row.mass_percent.len() && row.b.len() == row.a.len());
            assert!(row.mass_percent.windows(2).all(|w| w[0] < w[1]));
            // Stronger acid holds its water faster, cold and hot.
            for t_k in [283.15, 298.15, 373.15] {
                let p: Vec<f64> = (0..row.a.len())
                    .map(|i| row.a[i] - row.b[i] / t_k)
                    .collect();
                assert!(p.windows(2).all(|w| w[1] < w[0]), "{t_k}: {p:?}");
            }
        }
        for row in &t.molecules {
            assert!(known.contains(&row.source.as_str()), "{}", row.key);
            assert!(
                row.points.windows(2).all(|w| w[0].0 < w[1].0),
                "{}",
                row.key
            );
        }
        for pair in &t.capacity {
            // The acetates, with a methyl group each, hold the most: to 190.
            let sane = |cp: f64| cp.is_finite() && cp.abs() < 200.0;
            assert!(pair.points.iter().all(|p| sane(p.1)), "{}", pair.formula);
        }
        for pair in &t.volume {
            // Less than nothing only where a small ion pulls the water in.
            let sane = |ml: f64| ml.is_finite() && (-5.0..55.0).contains(&ml);
            assert!(pair.points.iter().all(|p| sane(p.1)), "{}", pair.formula);
        }
        for pair in &t.lowering {
            assert!(pair.points.iter().all(|p| p.1 > 0.0), "{}", pair.formula);
            // More salt never lets the water boil sooner.
            let whole: Vec<f64> = pair.points.iter().map(|p| p.0 * p.1).collect();
            assert!(whole.windows(2).all(|w| w[0] < w[1]), "{}", pair.formula);
        }
        for (list, what) in [
            (&t.lowering, "boiling"),
            (&t.heat, "heat"),
            (&t.capacity, "heat capacity"),
            (&t.volume, "density"),
        ] {
            let mut seen = std::collections::BTreeSet::new();
            for pair in list {
                assert!(
                    seen.insert((&pair.cation, &pair.anion)),
                    "{what} {} twice",
                    pair.formula
                );
            }
        }
    }

    #[test]
    fn a_measured_row_reads_back_its_own_temperature() {
        // 40.7 g of salt in 100 g of water boils 8.8 K high (Gerlach).
        let n = 40.7 / 58.44;
        let brine = solution(&[("Na+", n), ("Cl-", n)], 100.0 / WATER_G);
        assert!((boil_c(&brine) - 108.8).abs() < 0.05, "{}", boil_c(&brine));
        // Half sulfuric acid by weight boils at 123 C.
        let n = 50.0 / 98.08;
        let acid = solution(&[("H+", 2.0 * n), ("SO4-2", n)], 50.0 / WATER_G);
        assert!((boil_c(&acid) - 123.0).abs() < 0.1, "{}", boil_c(&acid));
    }

    #[test]
    fn a_syrup_boils_where_it_was_measured() {
        // 400 g of sugar in 100 g of water: 9.44 K up.
        let mut syrup = Vessel::new(VesselId(1), "beaker");
        syrup.deposit(
            SpeciesId::new("water"),
            Moles(100.0 / WATER_G),
            Phase::Liquid,
        );
        syrup.deposit(
            SpeciesId::new("sucrose"),
            Moles(400.0 / 342.297),
            Phase::Aqueous,
        );
        let syrup = Solutes::of(&syrup).expect("measured");
        assert!(!syrup.has_ions());
        assert_eq!(syrup.heat_capacity_j_per_k(syrup.water()), 0.0);
        assert!((boil_c(&syrup) - 109.44).abs() < 0.02, "{}", boil_c(&syrup));
    }

    /// Half its weight of caustic soda: the solution takes 3.27 J to warm a
    /// gram by a kelvin, water alone would leave it at 2.09.
    #[test]
    fn warming_a_lye_costs_what_was_measured() {
        let n = 1.0;
        let lye = solution(&[("Na+", n), ("OH-", n)], 2.5);
        let grams = 40.0 + 2.5 * WATER_G;
        let whole = 2.5 * WATER_G * 4.182 + lye.heat_capacity_j_per_k(lye.water());
        assert!((whole / grams - 3.275).abs() < 0.003, "{}", whole / grams);
        // From a printed equation: 45 % ammonium nitrate, 2.451 J/(g K).
        let n = 45.0 / 80.043;
        let water = 55.0 / WATER_G;
        let pack = solution(&[("NH4+", n), ("NO3-", n)], water);
        let whole = 55.0 * 4.179 + pack.heat_capacity_j_per_k(water);
        assert!((whole / 100.0 - 2.451).abs() < 0.01, "{}", whole / 100.0);
        // A little salt makes water cheaper to warm.
        let brine = solution(&[("Na+", 0.5), ("Cl-", 0.5)], 55.508);
        assert!(brine.heat_capacity_j_per_k(brine.water()) < 0.0);
    }

    /// Whatever is said of the single ions, a strong solution weighs what was
    /// weighed: 40 % potash 1.417 g/mL at 15 C.
    #[test]
    fn a_strong_solution_takes_the_room_that_was_measured() {
        let n = 40.0 / 138.205;
        let water = 60.0 / WATER_G;
        let salt = [("K+", 2.0 * n), ("CO3-2", n)];
        let ions = |ion: &str| if ion == "K+" { 9.0 } else { -4.0 };
        let taken = 14.0 * n + volume_beyond_ions_ml(&vessel(&salt, water), ions);
        let density = 100.0 / (60.0 / 0.99910 + taken);
        assert!((density - 1.417).abs() < 1e-3, "{density}");
        // A thin one is left to its ions.
        let beyond = volume_beyond_ions_ml(&vessel(&salt, 1e5 * water), ions);
        assert!(beyond.abs() < 1e-3, "{beyond}");
        assert!(
            solution(&salt, water).weighed("K+")
                && !solution(&[("K+", 1.0), ("F-", 1.0)], 50.0).weighed("F-")
        );
    }

    #[test]
    fn stronger_lye_is_always_more_alkaline() {
        for cation in ["Na+", "K+"] {
            let mut last = 0.0;
            for e in [7.0, 8.0, 10.0, 12.0, 14.0, 16.0] {
                let rise = alkali_ph_rise(cation, 6.0, e, 298.15).expect("measured");
                assert!(rise > last, "{cation} {e}: {rise} after {last}");
                last = rise;
            }
            assert!((1.5..2.5).contains(&last), "{cation}: {last}");
        }
        // Lithium hydroxide was not measured this strong, nor caustic soda.
        assert_eq!(alkali_ph_rise("Li+", 4.0, 5.0, 298.15), None);
        assert_eq!(alkali_ph_rise("Na+", 6.0, 20.0, 298.15), None);
        assert_eq!(alkali_ph_rise("Na+", 6.0, 8.0, 380.0), None);
    }

    #[test]
    fn a_mixture_lies_between_its_salts_and_ignores_the_order() {
        let water = 55.508;
        let one = boil_c(&solution(&[("Na+", 4.0), ("Cl-", 4.0)], water));
        let other = boil_c(&solution(&[("K+", 4.0), ("Cl-", 4.0)], water));
        let ab = [("Na+", 2.0), ("K+", 2.0), ("Cl-", 4.0)];
        let ba = [("Cl-", 4.0), ("K+", 2.0), ("Na+", 2.0)];
        let mixed = boil_c(&solution(&ab, water));
        assert!((mixed - boil_c(&solution(&ba, water))).abs() < 1e-9);
        assert!(mixed > one.min(other) && mixed < one.max(other));
    }

    #[test]
    fn dilution_heat_is_the_table_and_vanishes_with_dilution() {
        // Sulfuric acid in 5 moles of water: -207.78 against -216.90 kcal.
        let acid = solution(&[("H+", 2.0), ("SO4-2", 1.0)], 5.0);
        let held = acid.relative_enthalpy_j(5.0);
        assert!((held - 9.12 * J_PER_KCAL).abs() < 60.0, "{held}");
        assert!((stock_enthalpy_j("H2SO4", 1.0, 5.0) - held).abs() < 1e-6);
        assert!(acid.relative_enthalpy_j(1e9) < 0.02 * held);
        // Twice as much of the same solution holds twice the heat.
        let twice = solution(&[("H+", 4.0), ("SO4-2", 2.0)], 10.0);
        assert!((twice.relative_enthalpy_j(10.0) - 2.0 * held).abs() < 1e-6);
    }

    #[test]
    fn weak_acids_and_ammonia_are_not_read_as_ions() {
        let vinegar = solution(&[("H+", 1.0), ("CH3COO-", 1.0)], 55.508);
        assert_eq!(vinegar.relative_enthalpy_j(55.508), 0.0);
        assert!(vinegar.boiling_activity(55.508).is_none());
        let ammonia = solution(&[("NH4+", 1.0), ("OH-", 1.0)], 55.508);
        assert_eq!(ammonia.relative_enthalpy_j(55.508), 0.0);
    }

    #[test]
    fn an_unmeasured_salt_is_not_answered() {
        let chromium = solution(&[("Cr+3", 1.0), ("Cl-", 3.0)], 55.508);
        assert!(chromium.boiling_activity(55.508).is_none());
        assert_eq!(chromium.relative_enthalpy_j(55.508), 0.0);
        // Copper sulfate has a heat of dilution, but no boiling point.
        let copper = solution(&[("Cu+2", 1.0), ("SO4-2", 1.0)], 55.508);
        assert!(copper.boiling_activity(55.508).is_none());
        let held = 4184.0 * (201.51 - 200.0);
        assert!((copper.relative_enthalpy_j(55.508) - held).abs() < 0.02 * held);
    }

    /// Potash was measured, potassium bicarbonate was not.
    #[test]
    fn measured_pairs_speak_for_the_rest_as_their_share_grows() {
        let lean = |carbonate: f64| {
            let ions = [
                ("K+", 1.0),
                ("CO3-2", carbonate / 2.0),
                ("HCO3-", 1.0 - carbonate),
            ];
            let mixed = solution(&ions, 5.0);
            assert_eq!(mixed.boiling_activity(5.0).is_some(), carbonate >= 0.9);
            mixed.boiling_lean(5.0)
        };
        assert!(lean(0.3).is_none());
        let (half, share) = lean(0.5).unwrap();
        assert!(!half.measured && (share - 0.5).abs() < 1e-9, "{share}");
        assert_eq!(lean(0.7).unwrap().1, 1.0);
        let (whole, share) = lean(1.0).unwrap();
        assert!(whole.measured && share == 1.0);
        assert!((half.ln_water_activity - whole.ln_water_activity).abs() < 1e-9);
    }

    #[test]
    fn far_past_the_last_measurement_the_reading_is_held_and_says_so() {
        let brine = solution(&[("K+", 1.0), ("Cl-", 1.0)], 1.0);
        let near = brine.boiling_activity(1.0).unwrap();
        let far = brine.boiling_activity(1e-6).unwrap();
        assert!(!near.measured && !far.measured);
        assert!(far.ln_water_activity.is_finite());
        assert!((near.ln_water_activity - far.ln_water_activity).abs() < 1e-9);
    }
}
