//! Measured vapours of acids that boil off with their water.
//!
//! Hydrochloric and nitric acid come apart in water, so no Henry coefficient
//! describes them: next to nothing leaves a weak solution, nearly pure acid a
//! strong one, and between the two stands a mixture that boils unchanged.
//! What is kept here is what was measured over the boiling acid: the water's
//! activity, and how many moles of acid stand beside a mole of steam.
//!
//! Beside other salts, the acid's vapour is that of its two ions. `Y / m²`
//! of the acid on its own is read at the ionic strength of the mixture and
//! multiplied with the two molalities there are. That carries the salt's own
//! push, which is why salt drives hydrogen chloride out of dilute acid.

use crate::constants::{GAS_CONSTANT, WATER_MOLAR_MASS_KG_PER_MOL};
use crate::states::{WATER_BOILING_K, WATER_H_VAP};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct DataFile {
    source: Vec<Source>,
    strong: Vec<StrongRow>,
    weak: Vec<WeakRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Source {
    pub id: String,
    pub citation: String,
    #[serde(rename = "use")]
    pub use_: String,
}

#[derive(Deserialize)]
struct StrongRow {
    acid: String,
    anion: String,
    source: String,
    molar_mass: f64,
    leaving_kj: f64,
    rows: Vec<Pressures>,
}

#[derive(Deserialize)]
struct Pressures {
    percent: f64,
    celsius: [f64; 2],
    water: [f64; 2],
    acid: [f64; 2],
}

#[derive(Deserialize)]
struct WeakRow {
    acid: String,
    source: String,
    leaving_kj: f64,
    celsius: Vec<f64>,
    liquid: Vec<f64>,
    vapour: Vec<f64>,
}

/// One solution at its boiling point under one atmosphere.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Boiling {
    /// Moles of acid to a kilogram of water.
    pub molality: f64,
    pub boiling_k: f64,
    /// Moles of acid beside a mole of steam.
    pub beside: f64,
    /// `d ln beside / d(1/T)`, K: from the two temperatures measured, or from
    /// the heat it takes to drive the acid out over the water's.
    pub steepness: f64,
}

impl Boiling {
    /// The water's share in what makes the solution boil where it does.
    pub fn ln_water_activity(&self) -> f64 {
        WATER_H_VAP / GAS_CONSTANT * (1.0 / self.boiling_k - 1.0 / WATER_BOILING_K)
            - self.beside.ln_1p()
    }
}

#[derive(Debug)]
pub(crate) struct Acid {
    /// Registry key of the acid.
    pub acid: String,
    /// The ion it leaves in water, where it comes apart.
    pub anion: Option<String>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub source: String,
    /// Heat it takes to drive a mole out of much water, J.
    pub leaving_j: f64,
    pub points: Vec<Boiling>,
}

#[cfg_attr(not(test), allow(dead_code))]
struct Tables {
    sources: Vec<Source>,
    acids: Vec<Acid>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let file: DataFile =
            toml::from_str(include_str!("../../../data/solutions/acid-vapour-v1.toml"))
                .expect("data/solutions/acid-vapour-v1.toml parses");
        let strong = file.strong.into_iter().map(|row| Acid {
            points: row
                .rows
                .iter()
                .map(|p| at_the_boil(p, row.molar_mass))
                .collect(),
            acid: row.acid,
            anion: Some(row.anion),
            source: row.source,
            leaving_j: row.leaving_kj * 1000.0,
        });
        let weak = file.weak.into_iter().map(|row| Acid {
            points: (0..row.liquid.len())
                .map(|i| {
                    let ratio = |percent: f64| percent / (100.0 - percent);
                    Boiling {
                        molality: ratio(row.liquid[i]) / WATER_MOLAR_MASS_KG_PER_MOL,
                        boiling_k: row.celsius[i] + 273.15,
                        beside: ratio(row.vapour[i]),
                        steepness: (WATER_H_VAP - row.leaving_kj * 1000.0) / GAS_CONSTANT,
                    }
                })
                .collect(),
            acid: row.acid,
            anion: None,
            source: row.source,
            leaving_j: row.leaving_kj * 1000.0,
        });
        Tables {
            acids: strong.chain(weak).collect(),
            sources: file.source,
        }
    })
}

/// Where the two pressures come to one atmosphere, by Clausius and Clapeyron
/// through the two columns.
fn at_the_boil(row: &Pressures, molar_mass: f64) -> Boiling {
    const ATMOSPHERE_MMHG: f64 = 760.0;
    let inverse = row.celsius.map(|c| 1.0 / (c + 273.15));
    let total = [0, 1].map(|i| (row.water[i] + row.acid[i]).ln());
    let along = (ATMOSPHERE_MMHG.ln() - total[0]) / (total[1] - total[0]);
    let ratio = [0, 1].map(|i| (row.acid[i] / row.water[i]).ln());
    Boiling {
        molality: row.percent / molar_mass / ((100.0 - row.percent) / 1000.0),
        boiling_k: 1.0 / (inverse[0] + along * (inverse[1] - inverse[0])),
        beside: (ratio[0] + along * (ratio[1] - ratio[0])).exp(),
        steepness: (ratio[1] - ratio[0]) / (inverse[1] - inverse[0]),
    }
}

/// Every acid with a measured vapour.
pub(crate) fn acids() -> &'static [Acid] {
    &tables().acids
}

impl Acid {
    /// The reading of `value` at a molality, held at both ends.
    fn read(&self, molality: f64, value: impl Fn(&Boiling) -> f64) -> f64 {
        let points = &self.points;
        let upper = points.partition_point(|p| p.molality < molality);
        if upper == 0 || upper == points.len() {
            return value(&points[upper.min(points.len() - 1)]);
        }
        let (a, b) = (&points[upper - 1], &points[upper]);
        let along = (molality - a.molality) / (b.molality - a.molality);
        value(a) + along * (value(b) - value(a))
    }

    /// Moles of the acid beside a mole of steam, over a solution with
    /// `hydrogen` and `anion` mol/kg of its ions and an ionic strength of
    /// `strength`.
    pub fn beside_of_ions(&self, hydrogen: f64, anion: f64, strength: f64) -> f64 {
        let per_square = self.read(strength, |p| (p.beside / p.molality.powi(2)).ln());
        // Nothing here knows a solution stronger than the last one measured.
        let strongest = self.points.last().map_or(f64::INFINITY, |p| p.molality);
        let within = (strongest / strength).min(1.0);
        per_square.exp() * hydrogen.max(0.0) * anion.max(0.0) * within * within
    }

    /// What is left of the acid beside its steam where the liquid is at `k`
    /// and not at the boil, read at the same strength. Good to a fifth at room
    /// temperature: 22 % hydrochloric acid at 30 C comes out at 1.2 mmHg where
    /// 1.02 is tabulated.
    pub fn colder(&self, molality: f64, k: f64) -> f64 {
        self.read(molality, |p| p.steepness * (1.0 / k - 1.0 / p.boiling_k))
            .exp()
    }

    /// The same over `molality` of an acid that stays whole.
    pub fn beside_of_molecules(&self, molality: f64) -> f64 {
        self.read(molality, |p| p.beside / p.molality) * molality
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acid(key: &str) -> &'static Acid {
        acids().iter().find(|a| a.acid == key).unwrap()
    }

    #[test]
    fn every_row_names_its_source_and_climbs() {
        for acid in acids() {
            assert!(tables().sources.iter().any(|s| s.id == acid.source));
            assert!(crate::species::lookup_key(&acid.acid).is_some());
            for pair in acid.points.windows(2) {
                assert!(pair[0].molality < pair[1].molality, "{}", acid.acid);
                assert!(pair[0].beside < pair[1].beside, "{}", acid.acid);
                assert!(pair[1].ln_water_activity() < pair[0].ln_water_activity());
            }
        }
        assert!(tables()
            .sources
            .iter()
            .all(|s| !s.citation.is_empty() && !s.use_.is_empty()));
    }

    /// Where the vapour has the composition of the liquid, it boils unchanged.
    fn constant_boiling(key: &str) -> (f64, f64) {
        let acid = acid(key);
        let excess =
            |m: f64| acid.beside_of_ions(m, m, m) / (m * WATER_MOLAR_MASS_KG_PER_MOL) - 1.0;
        let (mut low, mut high) = (acid.points[0].molality, 60.0);
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            if excess(middle) < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        (low, acid.read(low, |p| p.boiling_k) - 273.15)
    }

    #[test]
    fn the_constant_boiling_acids_are_where_the_handbooks_have_them() {
        // 20.2 % at 108.6 °C, and 68 % at 120.5 to 122 °C.
        let (m, celsius) = constant_boiling("HCl");
        let percent = 100.0 * m * 36.461 / (1000.0 + m * 36.461);
        assert!((percent - 20.2).abs() < 0.4, "{percent}");
        assert!((celsius - 108.6).abs() < 0.8, "{celsius}");
        let (m, celsius) = constant_boiling("HNO3");
        let percent = 100.0 * m * 63.012 / (1000.0 + m * 63.012);
        assert!((percent - 68.0).abs() < 1.0, "{percent}");
        assert!((celsius - 121.5).abs() < 1.0, "{celsius}");
    }

    #[test]
    fn vinegar_gives_off_less_acid_than_it_holds() {
        // Ten in a hundred molecules of the liquid, 6.3 of the vapour.
        let acetic = acid("CH3COOH");
        let m = 10.0 / 90.0 / WATER_MOLAR_MASS_KG_PER_MOL;
        assert!((acetic.beside_of_molecules(m) - 6.3 / 93.7).abs() < 1e-9);
        assert!(acetic.beside_of_molecules(0.8) < 0.8 * WATER_MOLAR_MASS_KG_PER_MOL);
    }
}
