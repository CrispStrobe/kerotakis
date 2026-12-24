//! What room a dissolved ion takes: its partial molar volume at 25 °C. The table
//! has the gases and weak acids that dissolve as whole molecules as well.
//!
//! `V = V0 + z²/2 · A √I / (1 + B a √I) + s I^p`, the model PHREEQC uses for the
//! density of a solution, with its parameters (`tools/ion_volumes.py`). A small
//! highly charged ion pulls the water round it together, so its volume can be
//! negative. Used at every temperature of the bench; the change with it is a few
//! cm³/mol.

mod table;

use std::collections::HashMap;
use std::sync::OnceLock;

pub use table::ION_VOLUMES;

use crate::species::{self, Phase};
use crate::vessel::Vessel;

#[derive(Debug, Clone, Copy)]
pub struct IonVolume {
    pub ion: &'static str,
    pub charge: i8,
    /// cm³/mol at infinite dilution.
    pub at_zero: f64,
    /// Ion size in the Debye-Hückel term, Å; zero takes the limiting law.
    pub radius: f64,
    pub slope: f64,
    pub power: f64,
}

/// Debye-Hückel slope of the volume at 25 °C, cm³ kg^½ mol^-3/2
/// (`calc_dielectrics`; Pitzer, Peiper and Busey 1984 give 1.87).
const SLOPE: f64 = 1.87;
/// Debye length parameter at 25 °C, Å⁻¹ (kg/mol)^½.
const B: f64 = 0.3286;

impl IonVolume {
    /// cm³/mol at an ionic strength in mol/kg of water.
    pub fn at(&self, ionic_strength: f64) -> f64 {
        let root = ionic_strength.max(0.0).sqrt();
        let square = f64::from(self.charge).powi(2);
        let electric = 0.5 * square * SLOPE * root / (1.0 + self.radius * B * root);
        self.at_zero + electric + self.slope * ionic_strength.max(0.0).powf(self.power)
    }
}

pub fn of(ion: &str) -> Option<&'static IonVolume> {
    ION_VOLUMES
        .binary_search_by(|row| row.ion.cmp(ion))
        .ok()
        .map(|index| &ION_VOLUMES[index])
}

/// Room the anion of a weak acid takes that has no row, mL/mol: that of the
/// acid itself, whose crystal or liquid was weighed. Its hydrogen counts for
/// nothing here, as it does in the rows above.
pub(crate) fn of_the_acid(anion: &str) -> Option<f64> {
    static ACIDS: OnceLock<HashMap<&'static str, f64>> = OnceLock::new();
    ACIDS
        .get_or_init(|| {
            let parse =
                |data: &species::SpeciesData| crate::stoich::parse_formula(data.formula).ok();
            let weighed: Vec<_> = species::registry()
                .iter()
                .filter(|data| {
                    matches!(data.standard_phase, Phase::Solid | Phase::Liquid)
                        && data.density > 0.0
                })
                .filter_map(|data| Some((parse(data).filter(|f| f.charge == 0.0)?, data)))
                .collect();
            species::registry()
                .iter()
                .filter(|data| data.standard_phase == Phase::Aqueous && of(data.key).is_none())
                .filter_map(|data| {
                    let mut acid = parse(data).filter(|f| f.charge < 0.0)?;
                    acid.counts.get("C")?;
                    *acid.counts.entry("H".to_string()).or_insert(0.0) -= acid.charge;
                    let (_, whole) = weighed.iter().find(|(f, _)| f.counts == acid.counts)?;
                    Some((data.key, whole.molar_mass / whole.density))
                })
                .collect()
        })
        .get(anion)
        .copied()
}

/// Highest ionic strength used in the terms above: past it the powers run
/// away from the data they were fitted to.
const FITTED_TO: f64 = 6.0;

/// Ionic strength of the vessel's dissolved ions, mol/kg of water.
pub(crate) fn ionic_strength(vessel: &Vessel) -> f64 {
    let mut water_kg = 0.0;
    let mut sum = 0.0;
    for portion in &vessel.contents {
        match portion.phase {
            crate::species::Phase::Liquid if portion.species.0 == "water" => {
                water_kg += portion.moles.0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            }
            crate::species::Phase::Aqueous => {
                let charge = f64::from(crate::conductivity::ion_charge(&portion.species.0));
                sum += 0.5 * portion.moles.0 * charge * charge;
            }
            _ => {}
        }
    }
    if water_kg > 0.0 {
        (sum / water_kg).min(FITTED_TO)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sorted_and_the_ends_match_the_textbook() {
        assert!(ION_VOLUMES.windows(2).all(|pair| pair[0].ion < pair[1].ion));
        // Conventional volumes at infinite dilution, Millero (1971).
        for (ion, textbook) in [("Na+", -1.2), ("K+", 9.0), ("Cl-", 17.8), ("Br-", 24.7)] {
            let ours = of(ion).unwrap().at(0.0);
            assert!((ours - textbook).abs() < 0.5, "{ion}: {ours}");
        }
    }
}
